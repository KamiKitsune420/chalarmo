//! The "create alarm" window (opened with Ctrl+N from the main window).
//!
//! Layout, top to bottom: name field, hour / minute / second / AM-PM pickers
//! (defaulting to the current time), the alarm-sound list (previewed as you move
//! through it), a "select a custom alarm sound" button, a Daily checkbox and
//! seven day-of-week checkboxes, and finally the Create button.
//!
//! On Create: the `.alrm` file is written, the "set" sound plays, and (with the
//! `speech` feature) "created successfully!" is spoken.
//!
//! NOTE: widget state is mirrored into `Rc<RefCell<..>>` cells via each
//! control's change event, so Create reads plain values rather than relying on
//! getters whose exact names vary across wxDragon versions. Risky/unverified
//! wxDragon calls are marked `UNVERIFIED` — to be confirmed at first build.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use wxdragon::prelude::*;

use crate::alarm::{Alarm, Meridiem, Repeat, Sound, Weekday};
use crate::{alarm, audio, clock, sounds};

#[cfg(feature = "speech")]
use crate::speech;

/// Keeps a preview playback alive; replaced each time a new sound is previewed
/// (dropping the old handle stops it).
type PreviewHandle = Rc<RefCell<Option<(rodio::OutputStream, rodio::Sink)>>>;

/// Show the modal create-alarm dialog. Returns the saved `(path, alarm)` if the
/// user created one, or `None` if they cancelled/closed.
pub fn show(parent: &Frame, dir: &Path) -> Option<(PathBuf, Alarm)> {
    let dialog = Dialog::builder(parent, "Create Alarm")
        .with_size(400, 560)
        .build();
    let panel = Panel::builder(&dialog).build();

    let now = clock::now();
    let sizer = BoxSizer::builder(Orientation::Vertical).build();

    // --- Name -------------------------------------------------------------
    add_label(&panel, &sizer, "Name (optional):");
    let name_ctrl = TextCtrl::builder(&panel).build();
    name_ctrl.set_accessibility_label("Alarm name"); // UNVERIFIED method name
    sizer.add(&name_ctrl, 0, SizerFlag::Expand | SizerFlag::All, 5);

    // --- Hour / Minute / Second / AM-PM ----------------------------------
    let hour = Rc::new(RefCell::new(now.hour12));
    add_label(&panel, &sizer, "Hour:");
    let hour_choice = Choice::builder(&panel)
        .with_choices((1..=12).map(|h| h.to_string()).collect())
        .build();
    hour_choice.set_selection((now.hour12 as i32) - 1);
    hour_choice.set_accessibility_label("Hour");
    {
        let hour = hour.clone();
        hour_choice.on_selection_changed(move |e| {
            if let Some(i) = e.get_selection() {
                *hour.borrow_mut() = (i as u8) + 1;
            }
        });
    }
    sizer.add(&hour_choice, 0, SizerFlag::Expand | SizerFlag::All, 5);

    let minute = Rc::new(RefCell::new(now.minute));
    add_label(&panel, &sizer, "Minute:");
    let minute_choice = Choice::builder(&panel)
        .with_choices((0..=59).map(|m| format!("{m:02}")).collect())
        .build();
    minute_choice.set_selection(now.minute as i32);
    minute_choice.set_accessibility_label("Minute");
    {
        let minute = minute.clone();
        minute_choice.on_selection_changed(move |e| {
            if let Some(i) = e.get_selection() {
                *minute.borrow_mut() = i as u8;
            }
        });
    }
    sizer.add(&minute_choice, 0, SizerFlag::Expand | SizerFlag::All, 5);

    // The part no one else has: a per-second picker.
    let second = Rc::new(RefCell::new(now.second));
    add_label(&panel, &sizer, "Second:");
    let second_choice = Choice::builder(&panel)
        .with_choices((0..=59).map(|s| format!("{s:02}")).collect())
        .build();
    second_choice.set_selection(now.second as i32);
    second_choice.set_accessibility_label("Second");
    {
        let second = second.clone();
        second_choice.on_selection_changed(move |e| {
            if let Some(i) = e.get_selection() {
                *second.borrow_mut() = i as u8;
            }
        });
    }
    sizer.add(&second_choice, 0, SizerFlag::Expand | SizerFlag::All, 5);

    let pm = Rc::new(RefCell::new(now.pm));
    add_label(&panel, &sizer, "AM / PM:");
    let ampm_choice = Choice::builder(&panel)
        .with_choices(vec!["AM".to_string(), "PM".to_string()])
        .build();
    ampm_choice.set_selection(if now.pm { 1 } else { 0 });
    ampm_choice.set_accessibility_label("AM or PM");
    {
        let pm = pm.clone();
        ampm_choice.on_selection_changed(move |e| {
            if let Some(i) = e.get_selection() {
                *pm.borrow_mut() = i == 1;
            }
        });
    }
    sizer.add(&ampm_choice, 0, SizerFlag::Expand | SizerFlag::All, 5);

    // --- Sound (previewed on selection) ----------------------------------
    let choices = Rc::new(sounds::list_choices());
    let selected_sound = Rc::new(RefCell::new(choices[0].sound.clone()));
    let preview: PreviewHandle = Rc::new(RefCell::new(None));

    add_label(&panel, &sizer, "Alarm sound:");
    let sound_choice = Choice::builder(&panel)
        .with_choices(choices.iter().map(|c| c.label.clone()).collect())
        .build();
    sound_choice.set_selection(0);
    sound_choice.set_accessibility_label("Alarm sound");
    {
        let choices = choices.clone();
        let selected_sound = selected_sound.clone();
        let preview = preview.clone();
        sound_choice.on_selection_changed(move |e| {
            if let Some(i) = e.get_selection() {
                if let Some(choice) = choices.get(i as usize) {
                    *selected_sound.borrow_mut() = choice.sound.clone();
                    // Play it so the user can hear it as they move through.
                    *preview.borrow_mut() = sounds::preview(&choice.sound).ok();
                }
            }
        });
    }
    sizer.add(&sound_choice, 0, SizerFlag::Expand | SizerFlag::All, 5);

    // --- Custom sound button ---------------------------------------------
    let custom_btn = Button::builder(&panel)
        .with_label("Select a custom alarm sound...")
        .build();
    custom_btn.set_accessibility_label("Select a custom alarm sound");
    {
        let selected_sound = selected_sound.clone();
        let preview = preview.clone();
        let dialog = dialog; // Copy handle
        custom_btn.on_click(move |_| {
            let fd = FileDialog::builder(&dialog)
                .with_message("Choose a custom alarm sound")
                .with_style(FileDialogStyle::Open | FileDialogStyle::FileMustExist)
                .with_wildcard(
                    "Audio files|*.wav;*.ogg;*.mp3;*.flac|All files (*.*)|*.*",
                )
                .build();
            if fd.show_modal() == wxdragon::id::ID_OK {
                if let Some(p) = fd.get_path() {
                    let snd = Sound::Custom(PathBuf::from(p));
                    *preview.borrow_mut() = sounds::preview(&snd).ok();
                    *selected_sound.borrow_mut() = snd;
                }
            }
        });
    }
    sizer.add(&custom_btn, 0, SizerFlag::Expand | SizerFlag::All, 5);

    // --- Repeat: Daily + per-day ------------------------------------------
    let daily = Rc::new(RefCell::new(false));
    let daily_cb = CheckBox::builder(&panel).with_label("Daily").build();
    daily_cb.set_accessibility_label("Repeat daily");
    {
        let daily = daily.clone();
        daily_cb.on_toggled(move |e| *daily.borrow_mut() = e.is_checked());
    }
    sizer.add(&daily_cb, 0, SizerFlag::All, 5);

    add_label(&panel, &sizer, "Or specific days:");
    let days: Vec<Rc<RefCell<bool>>> =
        Weekday::ALL.iter().map(|_| Rc::new(RefCell::new(false))).collect();
    let days_row = BoxSizer::builder(Orientation::Horizontal).build();
    for (idx, wd) in Weekday::ALL.iter().enumerate() {
        let cb = CheckBox::builder(&panel).with_label(wd.as_str()).build();
        cb.set_accessibility_label(&format!("Repeat on {}", wd.full()));
        let flag = days[idx].clone();
        cb.on_toggled(move |e| *flag.borrow_mut() = e.is_checked());
        days_row.add(&cb, 0, SizerFlag::All, 3);
    }
    sizer.add_sizer(&days_row, 0, SizerFlag::All, 2);

    // --- Create button ----------------------------------------------------
    let result: Rc<RefCell<Option<(PathBuf, Alarm)>>> = Rc::new(RefCell::new(None));
    let create_btn = Button::builder(&panel).with_label("Create Alarm").build();
    create_btn.set_accessibility_label("Create alarm");
    {
        let dir = dir.to_path_buf();
        let result = result.clone();
        let dialog = dialog;
        create_btn.on_click(move |_| {
            let hour = *hour.borrow();
            let minute = *minute.borrow();
            let second = *second.borrow();
            let meridiem = if *pm.borrow() { Meridiem::Pm } else { Meridiem::Am };

            // Auto-name a blank alarm.
            let raw = name_ctrl.get_value();
            let name = if raw.trim().is_empty() {
                format!("Alarm {hour}:{minute:02} {}", meridiem.as_str())
            } else {
                raw.trim().to_string()
            };

            let repeat = if *daily.borrow() {
                Repeat::Daily
            } else {
                let chosen: Vec<Weekday> = Weekday::ALL
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *days[*i].borrow())
                    .map(|(_, wd)| *wd)
                    .collect();
                if chosen.is_empty() {
                    Repeat::Once
                } else {
                    Repeat::Days(chosen)
                }
            };

            let new_alarm = Alarm {
                name,
                hour,
                minute,
                second,
                meridiem,
                sound: selected_sound.borrow().clone(),
                repeat,
            };

            match alarm::save_new(&dir, &new_alarm) {
                Ok(path) => {
                    // Play the "set" sound to completion, then announce.
                    let _ = audio::play_blocking(audio::SET);
                    #[cfg(feature = "speech")]
                    speech::announce("created successfully!", true);
                    *result.borrow_mut() = Some((path, new_alarm));
                    dialog.end_modal(wxdragon::id::ID_OK);
                }
                Err(_) => {
                    let _ = audio::play(audio::ERROR);
                    #[cfg(feature = "speech")]
                    speech::announce("could not create the alarm", true);
                }
            }
        });
    }
    sizer.add(&create_btn, 0, SizerFlag::Expand | SizerFlag::All, 8);

    panel.set_sizer(sizer, true);

    dialog.show_modal();
    let out = result.borrow_mut().take();
    dialog.destroy();
    out
}

/// Add a left-aligned caption above a control.
fn add_label(panel: &Panel, sizer: &BoxSizer, text: &str) {
    let label = StaticText::builder(panel).with_label(text).build();
    sizer.add(&label, 0, SizerFlag::All, 3);
}
