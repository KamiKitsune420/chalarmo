//! chalarmo — a small, fast app for setting up and managing alarms.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alarm;
mod audio;
mod clock;
mod paths;
mod scheduler;
mod sounds;
mod ui;
#[cfg(feature = "speech")]
mod speech;

fn main() {
    // On launch, ensure the `alarms` folder exists next to the exe; every
    // alarm is stored there as a `.alrm` file.
    let alarms_dir = match paths::ensure_alarms_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("could not create alarms folder: {e}");
            std::process::exit(1);
        }
    };

    // Load any alarms already on disk; skip (and report) any that fail to parse.
    let (loaded, errors) = alarm::load_dir(&alarms_dir).unwrap_or_default();
    for (path, why) in &errors {
        eprintln!("skipped {}: {}", path.display(), why);
    }

    // Hand off to the GUI event loop.
    ui::run(alarms_dir, loaded);
}
