//! The main window: a list of alarms, a File menu (New Alarm = Ctrl+N), and a
//! context menu (Applications key or right-click) to Start / Stop / Pause /
//! Delete the selected alarm.
//!
//! NOTE: some wxDragon calls here are marked `UNVERIFIED` and will be confirmed
//! at first build (e.g. `ListCtrl::delete_all_items`, attaching `on_context_menu`
//! to the panel).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use wxdragon::prelude::*;

use crate::alarm::{Alarm, State};
use crate::{alarm, audio};

use super::alarm_dialog;

#[cfg(feature = "speech")]
use crate::speech;

// Menu / context-menu command ids (arbitrary stable values).
const ID_NEW: i32 = 1001;
const ID_EXIT: i32 = 1002;
const ID_START: i32 = 1010;
const ID_STOP: i32 = 1011;
const ID_PAUSE: i32 = 1012;
const ID_DELETE: i32 = 1013;

/// One row in the list: the file it lives in, its data, and runtime state.
struct Entry {
    path: PathBuf,
    alarm: Alarm,
    state: State,
}

struct AppState {
    dir: PathBuf,
    entries: Vec<Entry>,
}

/// Run the GUI event loop. `initial` is whatever was already on disk.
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
                    state: State::Stopped,
                })
                .collect(),
        }));
        refresh(&list, &state.borrow());

        // Layout
        let sizer = BoxSizer::builder(Orientation::Vertical).build();
        sizer.add(&list, 1, SizerFlag::Expand | SizerFlag::All, 5);
        panel.set_sizer(sizer, true);

        // Menu bar: File > New Alarm (Ctrl+N), Exit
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
            frame.on_menu_selected(move |e| match e.get_id() {
                ID_NEW => {
                    let dir = state.borrow().dir.clone();
                    if let Some((path, alarm)) = alarm_dialog::show(&frame, &dir) {
                        state.borrow_mut().entries.push(Entry {
                            path,
                            alarm,
                            state: State::Stopped,
                        });
                        refresh(&list, &state.borrow());
                    }
                }
                ID_EXIT => frame.close(true),
                _ => {}
            });
        }

        // Context menu on the alarm list (fires on right-click and the
        // Applications/Menu key). Attached to the panel (verified surface).
        {
            let panel = panel;
            let list = list;
            let state = state.clone();
            panel.on_context_menu(move |ev| {
                let sel = list.get_first_selected_item();
                if sel < 0 {
                    return; // nothing selected -> no menu
                }
                let mut menu = Menu::builder()
                    .append_item(ID_START, "Start", "Start this alarm")
                    .append_item(ID_STOP, "Stop", "Stop this alarm")
                    .append_item(ID_PAUSE, "Pause", "Pause this alarm")
                    .append_separator()
                    .append_item(ID_DELETE, "Delete", "Delete this alarm")
                    .build();

                {
                    let list = list;
                    let state = state.clone();
                    menu.on_selected(move |me| {
                        let idx = list.get_first_selected_item();
                        if idx < 0 {
                            return;
                        }
                        let i = idx as usize;
                        match me.get_id() {
                            ID_START => set_state(&list, &state, i, State::Running, "started"),
                            ID_STOP => set_state(&list, &state, i, State::Stopped, "stopped"),
                            ID_PAUSE => set_state(&list, &state, i, State::Paused, "paused"),
                            ID_DELETE => delete(&list, &state, i),
                            _ => {}
                        }
                    });
                }

                let pos = ev.get_context_position();
                panel.popup_menu(&mut menu, pos);
                menu.destroy_menu();
            });
        }

        frame.show(true);
        frame.centre();
    });
}

/// Rebuild all rows from state.
fn refresh(list: &ListCtrl, state: &AppState) {
    list.delete_all_items(); // UNVERIFIED method name
    for (row, entry) in state.entries.iter().enumerate() {
        let r = row as i64;
        list.insert_item(r, &entry.alarm.name, None);
        list.set_item_text_by_column(r, 1, &entry.alarm.time_label());
        list.set_item_text_by_column(r, 2, &entry.alarm.repeat_label());
        list.set_item_text_by_column(r, 3, state_label(entry.state));
    }
}

fn set_state(list: &ListCtrl, state: &Rc<RefCell<AppState>>, i: usize, new: State, verb: &str) {
    let name = {
        let mut s = state.borrow_mut();
        let Some(entry) = s.entries.get_mut(i) else {
            return;
        };
        entry.state = new;
        entry.alarm.name.clone()
    };
    refresh(list, &state.borrow());
    #[cfg(feature = "speech")]
    speech::announce(&format!("{name} {verb}"), true);
    let _ = (name, verb); // used only with the speech feature
}

fn delete(list: &ListCtrl, state: &Rc<RefCell<AppState>>, i: usize) {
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
    let _ = audio::play(audio::SET);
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
