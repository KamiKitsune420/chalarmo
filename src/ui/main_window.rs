//! The main window: the alarm list, the File menu (New Alarm = Ctrl+N), the
//! context menu (Start / Pause / Stop / Edit / Delete), a one-second scheduler
//! that fires due alarms, and a system-tray icon.
//!
//! Run state (Running / Paused / Stopped, plus a paused alarm's next-fire time
//! and any snooze deadline) is persisted into each `.alrm` file, so it survives
//! restarts:
//!   * Closing for real while alarms run -> prompt Stop all / Pause all.
//!   * On reopen, a paused alarm whose trigger hasn't passed resumes itself;
//!     ones whose time slipped by are offered a Restart.
//!   * Closing the window (X) just hides to the tray; the app keeps running.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Receiver;

use chrono::{Duration, Local, NaiveDate, NaiveDateTime};
use wxdragon::bitmap::Bitmap;
use wxdragon::prelude::*;
use wxdragon::timer::Timer;
use wxdragon::widgets::{TaskBarIcon, TaskBarIconType};

use crate::alarm::{Alarm, Repeat, RuntimeState, State};
use crate::settings::Settings;
use crate::updater::UpdateInfo;
use crate::{alarm, scheduler, sounds};

use super::alarm_dialog;

#[cfg(feature = "speech")]
use crate::speech;

// Menu / context-menu command ids.
const ID_NEW: i32 = 1001;
const ID_EXIT: i32 = 1002;
const ID_START: i32 = 1010;
const ID_STOP: i32 = 1011;
const ID_PAUSE: i32 = 1012;
const ID_EDIT: i32 = 1014;
const ID_DELETE: i32 = 1013;
const ID_TRAY_OPEN: i32 = 1020;
const ID_TRAY_QUIT: i32 = 1021;
const ID_SETTINGS: i32 = 1030;

const SNOOZE_MINUTES: i64 = 5;

/// One row in the list: file, definition, run state, last fire date (so a
/// repeat fires once per day), a pending snooze deadline, and — when paused —
/// the next fire time captured at pause (to detect a missed trigger on reopen).
struct Entry {
    path: PathBuf,
    alarm: Alarm,
    state: State,
    last_fired: Option<NaiveDate>,
    snooze_until: Option<NaiveDateTime>,
    pause_target: Option<NaiveDateTime>,
}

impl Entry {
    fn runtime(&self) -> RuntimeState {
        RuntimeState {
            state: self.state,
            pause_target: self.pause_target,
            snooze_until: self.snooze_until,
        }
    }
}

struct AppState {
    dir: PathBuf,
    entries: Vec<Entry>,
    /// True while an alarm dialog is ringing, so the timer doesn't re-fire.
    firing: bool,
    settings: Settings,
    /// Background update check; polled by the timer. Consumed once.
    update_rx: Option<Receiver<Option<UpdateInfo>>>,
    update_shown: bool,
}

impl AppState {
    fn running(&self) -> usize {
        self.entries.iter().filter(|e| e.state == State::Running).count()
    }
}

/// What the user chose on the ringing dialog.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RingOutcome {
    Snooze,
    Stop,
    Pause,
}

/// Run the GUI event loop. `initial` is what was loaded from disk, with state.
pub fn run(
    dir: PathBuf,
    initial: Vec<(PathBuf, Alarm, RuntimeState)>,
    settings: Settings,
    update_rx: Option<Receiver<Option<UpdateInfo>>>,
) {
    let _ = wxdragon::main(move |_| {
        SystemOptions::set_option_by_int("msw.no-manifest-check", 1);

        let frame = Frame::builder()
            .with_title("chalarmo")
            .with_size(Size::new(600, 420))
            .build();
        let panel = Panel::builder(&frame).build();

        let list = ListCtrl::builder(&panel)
            .with_style(ListCtrlStyle::Report)
            .build();
        list.insert_column(0, "Name", ListColumnFormat::Left, 200);
        list.insert_column(1, "Time", ListColumnFormat::Left, 130);
        list.insert_column(2, "Repeat", ListColumnFormat::Left, 150);
        list.insert_column(3, "State", ListColumnFormat::Left, 110);
        list.set_accessibility_label("Alarms");

        // Apply reopen logic: resume paused alarms whose trigger is still ahead;
        // collect the ones whose trigger slipped past while closed.
        let now = Local::now().naive_local();
        let mut expired: Vec<usize> = Vec::new();
        let entries: Vec<Entry> = initial
            .into_iter()
            .enumerate()
            .map(|(idx, (path, alarm, rt))| {
                let mut state = rt.state;
                let mut pause_target = rt.pause_target;
                let mut snooze_until = rt.snooze_until;
                if matches!(snooze_until, Some(su) if su <= now) {
                    snooze_until = None; // stale snooze
                }
                if state == State::Paused {
                    match pause_target {
                        Some(t) if now < t => {
                            state = State::Running; // trigger still ahead -> resume
                            pause_target = None;
                        }
                        Some(_) => expired.push(idx), // trigger passed while paused
                        None => {}
                    }
                }
                Entry {
                    path,
                    alarm,
                    state,
                    last_fired: None,
                    snooze_until,
                    pause_target,
                }
            })
            .collect();

        let state = Rc::new(RefCell::new(AppState {
            dir,
            entries,
            firing: false,
            settings,
            update_rx,
            update_shown: false,
        }));
        refresh(&list, &state.borrow());

        let sizer = BoxSizer::builder(Orientation::Vertical).build();
        sizer.add(&list, 1, SizerFlag::Expand | SizerFlag::All, 5);
        panel.set_sizer(sizer, true);

        // --- System-tray icon ------------------------------------------------
        let icon = Rc::new(make_tray_icon());
        let taskbar = Rc::new(
            TaskBarIcon::builder()
                .with_icon_type(TaskBarIconType::Default)
                .build(),
        );
        let mut tray_menu = Menu::builder()
            .append_item(ID_TRAY_OPEN, "Open chalarmo", "Show the window")
            .append_separator()
            .append_item(ID_TRAY_QUIT, "Quit", "Exit chalarmo")
            .build();
        taskbar.set_popup_menu(&mut tray_menu);
        set_tray(&taskbar, &icon, &state.borrow());

        {
            let frame = frame;
            taskbar.on_menu(move |e| match e.get_id() {
                ID_TRAY_OPEN => {
                    frame.show(true);
                }
                ID_TRAY_QUIT => {
                    frame.close(true);
                }
                _ => {}
            });
        }
        {
            let frame = frame;
            taskbar.on_left_double_click(move |_| {
                frame.show(true);
            });
        }

        // --- Menu bar: File > New Alarm (Ctrl+N), Exit -----------------------
        // Note: no Alt+F4 accelerator on Exit, so Alt+F4 is a normal window
        // close that obeys the close-to-tray setting (default: hide to tray).
        let file_menu = Menu::builder()
            .append_item(ID_NEW, "&New Alarm\tCtrl+N", "Create a new alarm")
            .append_item(ID_SETTINGS, "&Settings...", "Change chalarmo settings")
            .append_separator()
            .append_item(ID_EXIT, "E&xit", "Exit chalarmo")
            .build();
        let menu_bar = MenuBar::builder().append(file_menu, "&File").build();
        frame.set_menu_bar(menu_bar);

        {
            let frame = frame;
            let list = list;
            let state = state.clone();
            let taskbar = taskbar.clone();
            let icon = icon.clone();
            frame.on_menu_selected(move |e| match e.get_id() {
                ID_NEW => {
                    let dir = state.borrow().dir.clone();
                    if let Some((path, alarm)) = alarm_dialog::show(&frame, &dir, None) {
                        {
                            let mut s = state.borrow_mut();
                            s.entries.push(Entry {
                                path,
                                alarm,
                                state: State::Running,
                                last_fired: None,
                                snooze_until: None,
                                pause_target: None,
                            });
                            if let Some(e) = s.entries.last() {
                                persist(e); // record run state alongside the definition
                            }
                        }
                        refresh(&list, &state.borrow());
                        set_tray(&taskbar, &icon, &state.borrow());
                    }
                }
                ID_SETTINGS => {
                    let current = state.borrow().settings;
                    if let Some(updated) = show_settings_dialog(&frame, current) {
                        let mut s = state.borrow_mut();
                        s.settings = updated;
                        s.settings.save();
                    }
                }
                ID_EXIT => frame.close(true),
                _ => {}
            });
        }

        // --- Context menu: Start / Pause / Stop / Edit / Delete --------------
        {
            let panel = panel;
            let list = list;
            let frame = frame;
            let state = state.clone();
            let taskbar = taskbar.clone();
            let icon = icon.clone();
            panel.on_context_menu(move |ev| {
                let sel = list.get_first_selected_item();
                if sel < 0 {
                    return;
                }
                let mut menu = Menu::builder()
                    .append_item(ID_START, "Start", "Arm this alarm")
                    .append_item(ID_PAUSE, "Pause", "Pause this alarm")
                    .append_item(ID_STOP, "Stop", "Disarm this alarm")
                    .append_separator()
                    .append_item(ID_EDIT, "Edit...", "Edit this alarm")
                    .append_item(ID_DELETE, "Delete", "Delete this alarm")
                    .build();
                {
                    let list = list;
                    let frame = frame;
                    let state = state.clone();
                    let taskbar = taskbar.clone();
                    let icon = icon.clone();
                    menu.on_selected(move |me| {
                        let idx = list.get_first_selected_item();
                        if idx < 0 {
                            return;
                        }
                        let i = idx as usize;
                        match me.get_id() {
                            ID_START => set_state(&list, &state, &taskbar, &icon, i, State::Running, "started"),
                            ID_PAUSE => set_state(&list, &state, &taskbar, &icon, i, State::Paused, "paused"),
                            ID_STOP => set_state(&list, &state, &taskbar, &icon, i, State::Stopped, "stopped"),
                            ID_EDIT => edit(&frame, &list, &state, &taskbar, &icon, i),
                            ID_DELETE => delete(&list, &state, &taskbar, &icon, i),
                            _ => {}
                        }
                    });
                }
                let pos = ev.get_context_position();
                panel.popup_menu(&mut menu, pos);
                menu.destroy_menu();
            });
        }

        // --- One-second scheduler --------------------------------------------
        let timer: &'static mut Timer<Frame> = Box::leak(Box::new(Timer::new(&frame)));
        {
            let list = list;
            let frame = frame;
            let state = state.clone();
            let taskbar = taskbar.clone();
            let icon = icon.clone();
            timer.on_tick(move |_| {
                tick(&frame, &list, &state, &taskbar, &icon);
            });
        }
        timer.start(1000, false);

        // --- Close: X hides to tray; a real exit prompts if alarms run -------
        {
            let frame = frame;
            let state = state.clone();
            let taskbar = taskbar.clone();
            frame.on_close(move |evt| {
                let close_to_tray = state.borrow().settings.close_to_tray;
                if let wxdragon::WindowEventData::General(event) = &evt {
                    if event.can_veto() && close_to_tray {
                        frame.show(false); // hide to tray (default for X / Alt+F4)
                        event.veto();
                        return;
                    }
                }
                // Real termination: decide what happens to running alarms.
                let running: Vec<usize> = {
                    let s = state.borrow();
                    s.entries
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| e.state == State::Running)
                        .map(|(i, _)| i)
                        .collect()
                };
                if !running.is_empty() {
                    let msg = format!(
                        "Warning! You have {} alarm(s) running.\n\nchalarmo is about to \
                         close, so they won't go off. What would you like to do?",
                        running.len()
                    );
                    // 0 = Stop all, 1 = Pause all (default).
                    let choice = prompt_choice(
                        &frame,
                        "Alarms running",
                        &msg,
                        &[
                            ("Stop all", "Stop all alarms"),
                            ("Pause all", "Pause all alarms"),
                        ],
                        1,
                    );
                    let now = Local::now().naive_local();
                    let mut s = state.borrow_mut();
                    for i in running {
                        if let Some(e) = s.entries.get_mut(i) {
                            e.snooze_until = None;
                            if choice == 0 {
                                e.state = State::Stopped;
                                e.pause_target = None;
                            } else {
                                e.state = State::Paused;
                                e.pause_target = scheduler::next_fire_after(&e.alarm, now);
                            }
                            persist(e);
                        }
                    }
                }
                taskbar.remove_icon();
            });
        }

        frame.show(true);
        frame.centre();

        // Persist the reopen decisions (resumed alarms), then handle any that
        // expired while paused.
        {
            let s = state.borrow();
            for e in &s.entries {
                persist(e);
            }
        }
        if !expired.is_empty() {
            let msg = format!(
                "Warning! {} paused alarm(s) passed their alarm time while chalarmo \
                 was closed.\n\nRestart them? They'll come back at their next \
                 scheduled time (e.g. tomorrow).",
                expired.len()
            );
            // 0 = Restart, 1 = Leave off (default).
            let restart = prompt_choice(
                &frame,
                "Paused alarms expired",
                &msg,
                &[("Restart", "Restart alarms"), ("Leave off", "Leave alarms off")],
                1,
            ) == 0;
            {
                let mut s = state.borrow_mut();
                for idx in &expired {
                    if let Some(e) = s.entries.get_mut(*idx) {
                        e.state = if restart { State::Running } else { State::Stopped };
                        e.pause_target = None;
                        persist(e);
                    }
                }
            }
            refresh(&list, &state.borrow());
            set_tray(&taskbar, &icon, &state.borrow());
        }
    });
}

/// One scheduler tick: refresh snooze countdowns, then fire the first due alarm.
fn tick(
    frame: &Frame,
    list: &ListCtrl,
    state: &Rc<RefCell<AppState>>,
    taskbar: &TaskBarIcon,
    icon: &Bitmap,
) {
    update_states(list, &state.borrow()); // live snooze countdowns

    // Show the update window once, when the background check reports a newer
    // release.
    let update = {
        let mut s = state.borrow_mut();
        if s.update_shown {
            None
        } else {
            match s.update_rx.as_ref().map(|rx| rx.try_recv()) {
                Some(Ok(info)) => {
                    s.update_shown = true;
                    info
                }
                Some(Err(std::sync::mpsc::TryRecvError::Disconnected)) => {
                    s.update_shown = true;
                    None
                }
                _ => None, // still waiting, or no check running
            }
        }
    };
    if let Some(info) = update {
        show_update_dialog(frame, &info);
    }

    let due = {
        let s = state.borrow();
        if s.firing {
            return;
        }
        let now = Local::now().naive_local();
        s.entries.iter().enumerate().find_map(|(i, e)| {
            if e.state != State::Running {
                return None;
            }
            let fires = match e.snooze_until {
                Some(su) => scheduler::snooze_due(su, now),
                None => scheduler::is_due(&e.alarm, now, e.last_fired),
            };
            if fires {
                Some((
                    i,
                    e.alarm.name.clone(),
                    e.alarm.time_label(),
                    e.alarm.sound.clone(),
                    matches!(e.alarm.repeat, Repeat::Once),
                ))
            } else {
                None
            }
        })
    };
    let Some((idx, name, time, sound, once)) = due else {
        return;
    };

    {
        let mut s = state.borrow_mut();
        s.firing = true;
        if let Some(e) = s.entries.get_mut(idx) {
            e.last_fired = Some(Local::now().date_naive());
            e.snooze_until = None;
        }
    }

    let _ring = sounds::ring(&sound);
    #[cfg(feature = "speech")]
    speech::announce(&format!("Alarm: {name}"), true);

    let outcome = show_ringing_dialog(frame, &name, &time);
    drop(_ring);

    {
        let mut s = state.borrow_mut();
        s.firing = false;
        if let Some(e) = s.entries.get_mut(idx) {
            match outcome {
                RingOutcome::Snooze => {
                    e.snooze_until =
                        Some(Local::now().naive_local() + Duration::minutes(SNOOZE_MINUTES));
                }
                RingOutcome::Stop => {
                    e.snooze_until = None;
                    if once {
                        e.state = State::Stopped;
                    }
                }
                RingOutcome::Pause => {
                    e.snooze_until = None;
                    e.state = State::Paused;
                    e.pause_target =
                        scheduler::next_fire_after(&e.alarm, Local::now().naive_local());
                }
            }
            persist(e);
        }
    }
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
}

/// Show the ringing alarm dialog in the foreground, with Snooze / Stop / Pause.
fn show_ringing_dialog(frame: &Frame, name: &str, time: &str) -> RingOutcome {
    frame.show(true);
    if frame.is_iconized() {
        frame.iconize(false);
    }
    frame.request_user_attention(UserAttentionFlag::Error);

    let dlg = Dialog::builder(frame, "Alarm")
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::StayOnTop)
        .with_size(360, 190)
        .build();
    let p = Panel::builder(&dlg).build();
    let col = BoxSizer::builder(Orientation::Vertical).build();
    let msg = StaticText::builder(&p)
        .with_label(&format!("\u{23f0} {name}\n{time}"))
        .build();
    col.add(&msg, 0, SizerFlag::All, 14);

    let outcome = Rc::new(RefCell::new(RingOutcome::Stop));
    let row = BoxSizer::builder(Orientation::Horizontal).build();
    for (label, acc, choice) in [
        ("Snooze", "Snooze alarm for 5 minutes", RingOutcome::Snooze),
        ("Stop", "Stop alarm", RingOutcome::Stop),
        ("Pause", "Pause alarm until started again", RingOutcome::Pause),
    ] {
        let btn = Button::builder(&p).with_label(label).build();
        btn.set_accessibility_label(acc);
        let outcome = outcome.clone();
        let dlg = dlg;
        btn.on_click(move |_| {
            *outcome.borrow_mut() = choice;
            dlg.end_modal(wxdragon::id::ID_OK);
        });
        row.add(&btn, 1, SizerFlag::Expand | SizerFlag::All, 6);
    }
    col.add_sizer(&row, 0, SizerFlag::Expand | SizerFlag::All, 8);
    p.set_sizer(col, true);

    dlg.show_modal();
    dlg.destroy();
    let result = *outcome.borrow();
    result
}

/// A modal warning with a row of labelled buttons. Returns the index of the
/// button pressed, or `default_index` if the dialog is closed another way.
fn prompt_choice(
    parent: &Frame,
    title: &str,
    message: &str,
    buttons: &[(&str, &str)],
    default_index: usize,
) -> usize {
    let dlg = Dialog::builder(parent, title)
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::StayOnTop)
        .with_size(440, 200)
        .build();
    let p = Panel::builder(&dlg).build();
    let col = BoxSizer::builder(Orientation::Vertical).build();
    let msg = StaticText::builder(&p).with_label(message).build();
    col.add(&msg, 1, SizerFlag::Expand | SizerFlag::All, 14);

    let choice = Rc::new(RefCell::new(default_index));
    let row = BoxSizer::builder(Orientation::Horizontal).build();
    for (idx, &(label, acc)) in buttons.iter().enumerate() {
        let btn = Button::builder(&p).with_label(label).build();
        btn.set_accessibility_label(acc);
        let choice = choice.clone();
        let dlg = dlg;
        btn.on_click(move |_| {
            *choice.borrow_mut() = idx;
            dlg.end_modal(wxdragon::id::ID_OK);
        });
        row.add(&btn, 1, SizerFlag::Expand | SizerFlag::All, 6);
    }
    col.add_sizer(&row, 0, SizerFlag::Expand | SizerFlag::All, 8);
    p.set_sizer(col, true);

    dlg.show_modal();
    dlg.destroy();
    let result = *choice.borrow();
    result
}

/// The "a new update is ready" window: version info, read-only release notes,
/// and a Download button that opens the release in the browser.
fn show_update_dialog(frame: &Frame, info: &UpdateInfo) {
    let dlg = Dialog::builder(frame, "Update available")
        .with_style(DialogStyle::DefaultDialogStyle | DialogStyle::ResizeBorder)
        .with_size(480, 380)
        .build();
    let p = Panel::builder(&dlg).build();
    let col = BoxSizer::builder(Orientation::Vertical).build();

    let head = StaticText::builder(&p)
        .with_label(&format!(
            "A new update is ready to be downloaded!\n\nYour version: {}\nNewest version: {}",
            info.current, info.latest
        ))
        .build();
    col.add(&head, 0, SizerFlag::All, 12);

    let notes = TextCtrl::builder(&p)
        .with_style(TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly)
        .build();
    notes.set_value(&info.notes);
    notes.set_accessibility_label("Release notes");
    col.add(&notes, 1, SizerFlag::Expand | SizerFlag::All, 10);

    let row = BoxSizer::builder(Orientation::Horizontal).build();
    let download = Button::builder(&p).with_label("Download").build();
    download.set_accessibility_label("Download update");
    {
        let url = info.url.clone();
        let dlg = dlg;
        download.on_click(move |_| {
            if !url.is_empty() {
                let _ = std::process::Command::new("explorer").arg(&url).spawn();
            }
            dlg.end_modal(wxdragon::id::ID_OK);
        });
    }
    let close = Button::builder(&p).with_label("Close").build();
    close.set_accessibility_label("Close");
    {
        let dlg = dlg;
        close.on_click(move |_| {
            dlg.end_modal(wxdragon::id::ID_OK);
        });
    }
    row.add(&download, 1, SizerFlag::Expand | SizerFlag::All, 6);
    row.add(&close, 1, SizerFlag::Expand | SizerFlag::All, 6);
    col.add_sizer(&row, 0, SizerFlag::Expand | SizerFlag::All, 8);

    p.set_sizer(col, true);
    dlg.show_modal();
    dlg.destroy();
}

/// The Settings dialog. Returns the updated settings if the user clicks OK.
fn show_settings_dialog(frame: &Frame, current: Settings) -> Option<Settings> {
    let dlg = Dialog::builder(frame, "Settings").with_size(420, 220).build();
    let p = Panel::builder(&dlg).build();
    let col = BoxSizer::builder(Orientation::Vertical).build();

    let tray = Rc::new(RefCell::new(current.close_to_tray));
    let tray_cb = CheckBox::builder(&p)
        .with_label("Minimize to tray when closing (otherwise exit)")
        .build();
    tray_cb.set_value(current.close_to_tray);
    tray_cb.set_accessibility_label("Minimize to tray when closing");
    {
        let tray = tray.clone();
        tray_cb.on_toggled(move |e| *tray.borrow_mut() = e.is_checked());
    }
    col.add(&tray_cb, 0, SizerFlag::All, 10);

    let updates = Rc::new(RefCell::new(current.check_updates));
    let upd_cb = CheckBox::builder(&p)
        .with_label("Check for updates at startup")
        .build();
    upd_cb.set_value(current.check_updates);
    upd_cb.set_accessibility_label("Check for updates at startup");
    {
        let updates = updates.clone();
        upd_cb.on_toggled(move |e| *updates.borrow_mut() = e.is_checked());
    }
    col.add(&upd_cb, 0, SizerFlag::All, 10);

    let result: Rc<RefCell<Option<Settings>>> = Rc::new(RefCell::new(None));
    let row = BoxSizer::builder(Orientation::Horizontal).build();
    let ok = Button::builder(&p).with_label("OK").build();
    ok.set_accessibility_label("Save settings");
    {
        let result = result.clone();
        let dlg = dlg;
        ok.on_click(move |_| {
            *result.borrow_mut() = Some(Settings {
                close_to_tray: *tray.borrow(),
                check_updates: *updates.borrow(),
            });
            dlg.end_modal(wxdragon::id::ID_OK);
        });
    }
    let cancel = Button::builder(&p).with_label("Cancel").build();
    cancel.set_accessibility_label("Cancel");
    {
        let dlg = dlg;
        cancel.on_click(move |_| {
            dlg.end_modal(wxdragon::id::ID_OK);
        });
    }
    row.add(&ok, 1, SizerFlag::Expand | SizerFlag::All, 6);
    row.add(&cancel, 1, SizerFlag::Expand | SizerFlag::All, 6);
    col.add_sizer(&row, 0, SizerFlag::Expand | SizerFlag::All, 8);

    p.set_sizer(col, true);
    dlg.show_modal();
    dlg.destroy();
    let out = result.borrow_mut().take();
    out
}

/// Rebuild all rows from state.
fn refresh(list: &ListCtrl, state: &AppState) {
    let now = Local::now().naive_local();
    list.delete_all_items();
    for (row, entry) in state.entries.iter().enumerate() {
        let r = row as i64;
        list.insert_item(r, &entry.alarm.name, None);
        list.set_item_text_by_column(r, 1, &entry.alarm.time_label());
        list.set_item_text_by_column(r, 2, &entry.alarm.repeat_label());
        list.set_item_text_by_column(r, 3, &display_state(entry, now));
    }
}

/// Update only the State column (cheap, no rebuild) so snooze countdowns tick.
fn update_states(list: &ListCtrl, state: &AppState) {
    let now = Local::now().naive_local();
    for (row, entry) in state.entries.iter().enumerate() {
        list.set_item_text_by_column(row as i64, 3, &display_state(entry, now));
    }
}

/// Text for the State column, including a live snooze countdown.
fn display_state(entry: &Entry, now: NaiveDateTime) -> String {
    match entry.state {
        State::Running => match entry.snooze_until {
            Some(su) => {
                let secs = (su - now).num_seconds().max(0);
                format!("Snoozed {}:{:02}", secs / 60, secs % 60)
            }
            None => "Running".to_string(),
        },
        State::Paused => "Paused".to_string(),
        State::Stopped => "Stopped".to_string(),
    }
}

/// Update the tray icon tooltip with the running count.
fn set_tray(taskbar: &TaskBarIcon, icon: &Bitmap, state: &AppState) {
    let n = state.running();
    let word = if n == 1 { "alarm" } else { "alarms" };
    taskbar.set_icon(icon, &format!("chalarmo, {n} {word} running"));
}

/// Persist an entry's definition + run state to its `.alrm` file.
fn persist(entry: &Entry) {
    let _ = alarm::write_entry(&entry.path, &entry.alarm, &entry.runtime());
}

fn set_state(
    list: &ListCtrl,
    state: &Rc<RefCell<AppState>>,
    taskbar: &TaskBarIcon,
    icon: &Bitmap,
    i: usize,
    new: State,
    verb: &str,
) {
    let name = {
        let mut s = state.borrow_mut();
        let Some(entry) = s.entries.get_mut(i) else {
            return;
        };
        entry.state = new;
        let now = Local::now().naive_local();
        match new {
            State::Running => {
                entry.pause_target = None;
                entry.snooze_until = None;
            }
            State::Paused => {
                entry.pause_target = scheduler::next_fire_after(&entry.alarm, now);
                entry.snooze_until = None;
            }
            State::Stopped => {
                entry.pause_target = None;
                entry.snooze_until = None;
            }
        }
        persist(entry);
        entry.alarm.name.clone()
    };
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
    #[cfg(feature = "speech")]
    speech::announce(&format!("{name} {verb}"), true);
    let _ = (name, verb);
}

fn edit(
    frame: &Frame,
    list: &ListCtrl,
    state: &Rc<RefCell<AppState>>,
    taskbar: &TaskBarIcon,
    icon: &Bitmap,
    i: usize,
) {
    let Some((path, alarm, dir)) = ({
        let s = state.borrow();
        s.entries
            .get(i)
            .map(|e| (e.path.clone(), e.alarm.clone(), s.dir.clone()))
    }) else {
        return;
    };

    if let Some((new_path, new_alarm)) = alarm_dialog::show(frame, &dir, Some((&path, &alarm))) {
        let mut s = state.borrow_mut();
        if let Some(e) = s.entries.get_mut(i) {
            e.alarm = new_alarm;
            e.path = new_path;
            e.last_fired = None; // let the edited alarm fire fresh
            e.snooze_until = None;
            persist(e);
        }
    }
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
}

fn delete(
    list: &ListCtrl,
    state: &Rc<RefCell<AppState>>,
    taskbar: &TaskBarIcon,
    icon: &Bitmap,
    i: usize,
) {
    let name = {
        let mut s = state.borrow_mut();
        if i >= s.entries.len() {
            return;
        }
        let entry = s.entries.remove(i);
        let _ = std::fs::remove_file(&entry.path);
        entry.alarm.name
    };
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
    #[cfg(feature = "speech")]
    speech::announce(&format!("{name} deleted"), true);
    let _ = name;
}

/// Build a 32x32 RGBA tray icon: a small teal clock face with two hands.
fn make_tray_icon() -> Bitmap {
    const W: i32 = 32;
    const H: i32 = 32;
    let mut data = vec![0u8; (W * H * 4) as usize];
    let put = |data: &mut [u8], x: i32, y: i32, c: [u8; 4]| {
        if x >= 0 && x < W && y >= 0 && y < H {
            let i = ((y * W + x) * 4) as usize;
            data[i] = c[0];
            data[i + 1] = c[1];
            data[i + 2] = c[2];
            data[i + 3] = c[3];
        }
    };
    let (cx, cy) = (15.5f32, 15.5f32);
    for y in 0..H {
        for x in 0..W {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 14.0 {
                let c = if dist >= 12.0 {
                    [255, 255, 255, 255]
                } else {
                    [43, 176, 160, 255]
                };
                put(&mut data, x, y, c);
            }
        }
    }
    let hand = [25, 45, 45, 255];
    for y in 7..=16 {
        put(&mut data, 15, y, hand);
        put(&mut data, 16, y, hand);
    }
    for x in 16..=23 {
        put(&mut data, x, 15, hand);
        put(&mut data, x, 16, hand);
    }
    Bitmap::from_rgba(&data, W as u32, H as u32)
        .or_else(|| Bitmap::new(16, 16))
        .expect("failed to build tray icon bitmap")
}
