//! chalarmo — a small, fast app for setting up and managing alarms.

mod audio;
#[cfg(feature = "speech")]
mod speech;

fn main() {
    // The default alarm tone is baked into the executable at compile time,
    // so chalarmo ships as a single self-contained binary (see `audio`).
    println!("chalarmo starting… (embedded default alarm: {} bytes)", audio::DEFAULT_ALARM.len());

    #[cfg(feature = "speech")]
    speech::announce("chalarmo ready", true);

    // TODO: build the wxDragon main window here:
    //   - a time picker to set an alarm
    //   - a list of configured alarms (add / edit / remove)
    //   - a background timer that fires alarms and plays `audio::DEFAULT_ALARM`
    //   - system-tray icon so it keeps running in the background
    // GUI wiring comes next, against wxDragon's widget API.
}
