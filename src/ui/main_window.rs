//! The main window: a list of alarms, a File menu (New Alarm = Ctrl+N), a
//! context menu (Applications key / right-click) to Start / Stop / Pause /
//! Delete, a one-second scheduler that fires due alarms, and a system-tray icon.
//!
//! Closing the window (the X button) hides to the tray instead of exiting; the
//! tray tooltip reads "chalarmo, N alarms running". Quitting for real is done
//! from the tray menu.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use chrono::{Duration, Local, NaiveDate, NaiveDateTime};
use wxdragon::bitmap::Bitmap;
use wxdragon::prelude::*;
use wxdragon::timer::Timer;
use wxdragon::widgets::{TaskBarIcon, TaskBarIconType};

use crate::alarm::{Alarm, Repeat, State};
use crate::{scheduler, sounds};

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

/// One row in the list: the file it lives in, its data, runtime state, the last
/// date it fired (so a repeating alarm fires once per day), and an optional
/// snooze deadline (set when the user snoozes a ringing alarm).
struct Entry {
    path: PathBuf,
    alarm: Alarm,
    state: State,
    last_fired: Option<NaiveDate>,
    snooze_until: Option<NaiveDateTime>,
}

/// How long a snooze lasts.
const SNOOZE_MINUTES: i64 = 5;

/// What the user chose on the ringing dialog.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RingOutcome {
    /// Silence now, re-ring in `SNOOZE_MINUTES`.
    Snooze,
    /// Silence; the alarm keeps its normal schedule (one-shot disarms).
    Stop,
    /// Silence and turn the alarm off (Paused) until Start.
    Pause,
}

struct AppState {
    dir: PathBuf,
    entries: Vec<Entry>,
    /// True while an alarm dialog is ringing, so the timer doesn't re-fire.
    firing: bool,
}

impl AppState {
    fn running(&self) -> usize {
        self.entries.iter().filter(|e| e.state == State::Running).count()
    }
}

/// Run the GUI event loop. `initial` is whatever was already on disk; loaded
/// alarms start armed (Running).
pub fn run(dir: PathBuf, initial: Vec<(PathBuf, Alarm)>) {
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
        list.insert_column(2, "Repeat", ListColumnFormat::Left, 160);
        list.insert_column(3, "State", ListColumnFormat::Left, 90);
        list.set_accessibility_label("Alarms");

        let state = Rc::new(RefCell::new(AppState {
            dir,
            entries: initial
                .into_iter()
                .map(|(path, alarm)| Entry {
                    path,
                    alarm,
                    state: State::Running,
                    last_fired: None,
                    snooze_until: None,
                })
                .collect(),
            firing: false,
        }));
        refresh(&list, &state.borrow());

        let sizer = BoxSizer::builder(Orientation::Vertical).build();
        sizer.add(&list, 1, SizerFlag::Expand | SizerFlag::All, 5);
        panel.set_sizer(sizer, true);

        // --- System-tray icon ------------------------------------------------
        let icon = Rc::new(make_tray_icon());
        // TaskBarIcon is not Clone, so share it through an Rc.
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
                    frame.close(true); // forced -> not vetoable -> real exit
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
        let file_menu = Menu::builder()
            .append_item(ID_NEW, "&New Alarm\tCtrl+N", "Create a new alarm")
            .append_separator()
            .append_item(ID_EXIT, "E&xit\tAlt+F4", "Exit chalarmo")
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
                        state.borrow_mut().entries.push(Entry {
                            path,
                            alarm,
                            state: State::Running, // a new alarm is armed
                            last_fired: None,
                            snooze_until: None,
                        });
                        refresh(&list, &state.borrow());
                        set_tray(&taskbar, &icon, &state.borrow());
                    }
                }
                ID_EXIT => frame.close(true),
                _ => {}
            });
        }

        // --- Context menu: Start / Stop / Pause / Delete ---------------------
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
                    .append_item(ID_STOP, "Stop", "Disarm this alarm")
                    .append_item(ID_PAUSE, "Pause", "Pause this alarm")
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
                            ID_STOP => set_state(&list, &state, &taskbar, &icon, i, State::Stopped, "stopped"),
                            ID_PAUSE => set_state(&list, &state, &taskbar, &icon, i, State::Paused, "paused"),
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

        // --- Close to tray instead of exiting --------------------------------
        {
            let frame = frame;
            let taskbar = taskbar.clone();
            frame.on_close(move |evt| {
                if let wxdragon::WindowEventData::General(event) = &evt {
                    if event.can_veto() {
                        frame.show(false); // hide to tray
                        event.veto();
                        return;
                    }
                }
                // Forced close (tray Quit / Alt+F4 handled as exit): really leave.
                taskbar.remove_icon();
            });
        }

        frame.show(true);
        frame.centre();
    });
}

/// One scheduler tick: fire the first due armed alarm, if any.
fn tick(
    frame: &Frame,
    list: &ListCtrl,
    state: &Rc<RefCell<AppState>>,
    taskbar: &TaskBarIcon,
    icon: &Bitmap,
) {
    // Find a due alarm without holding the borrow across the modal dialog.
    // A pending snooze takes priority over the normal schedule.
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

    // Mark firing; record today's date and consume any pending snooze.
    {
        let mut s = state.borrow_mut();
        s.firing = true;
        if let Some(e) = s.entries.get_mut(idx) {
            e.last_fired = Some(Local::now().date_naive());
            e.snooze_until = None;
        }
    }

    // Ring the sound on a loop; the handle stops it when dropped.
    let _ring = sounds::ring(&sound);
    #[cfg(feature = "speech")]
    speech::announce(&format!("Alarm: {name}"), true);

    let outcome = show_ringing_dialog(frame, &name, &time);
    drop(_ring); // stop ringing

    // Apply the outcome.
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
                        e.state = State::Stopped; // one-shot is done
                    }
                    // repeating alarms stay Running for their next scheduled time
                }
                RingOutcome::Pause => {
                    e.snooze_until = None;
                    e.state = State::Paused; // off until the user starts it again
                }
            }
        }
    }
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
}

/// Show the ringing alarm dialog in the foreground, with Snooze / Stop / Pause.
/// Returns the chosen outcome (defaults to Stop if the window is just closed).
fn show_ringing_dialog(frame: &Frame, name: &str, time: &str) -> RingOutcome {
    // Pull the window to the front even if minimised, in the tray, or behind
    // another app, and flash the taskbar entry.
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

/// Rebuild all rows from state.
fn refresh(list: &ListCtrl, state: &AppState) {
    list.delete_all_items();
    for (row, entry) in state.entries.iter().enumerate() {
        let r = row as i64;
        list.insert_item(r, &entry.alarm.name, None);
        list.set_item_text_by_column(r, 1, &entry.alarm.time_label());
        list.set_item_text_by_column(r, 2, &entry.alarm.repeat_label());
        list.set_item_text_by_column(r, 3, state_label(entry.state));
    }
}

/// Update the tray icon tooltip with the running count.
fn set_tray(taskbar: &TaskBarIcon, icon: &Bitmap, state: &AppState) {
    let n = state.running();
    let word = if n == 1 { "alarm" } else { "alarms" };
    taskbar.set_icon(icon, &format!("chalarmo, {n} {word} running"));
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
    // Clone out what the dialog needs; hold no borrow across the modal.
    let Some((path, alarm, dir)) = ({
        let s = state.borrow();
        s.entries
            .get(i)
            .map(|e| (e.path.clone(), e.alarm.clone(), s.dir.clone()))
    }) else {
        return;
    };

    if let Some((new_path, new_alarm)) =
        alarm_dialog::show(frame, &dir, Some((&path, &alarm)))
    {
        let mut s = state.borrow_mut();
        if let Some(e) = s.entries.get_mut(i) {
            e.alarm = new_alarm;
            e.path = new_path;
            e.last_fired = None; // let the edited alarm fire fresh
            e.snooze_until = None;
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
        let _ = std::fs::remove_file(&entry.path); // best-effort
        entry.alarm.name
    };
    refresh(list, &state.borrow());
    set_tray(taskbar, icon, &state.borrow());
    #[cfg(feature = "speech")]
    speech::announce(&format!("{name} deleted"), true);
    let _ = name;
}

fn state_label(state: State) -> &'static str {
    match state {
        State::Stopped => "Stopped",
        State::Running => "Running",
        State::Paused => "Paused",
    }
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
                    [255, 255, 255, 255] // white rim
                } else {
                    [43, 176, 160, 255] // teal face
                };
                put(&mut data, x, y, c);
            }
        }
    }
    // Hands (dark): minute pointing up, hour pointing right.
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
