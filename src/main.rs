//! chalarmo — a small, fast app for setting up and managing alarms.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alarm;
mod audio;
mod clock;
mod paths;
mod scheduler;
mod settings;
mod sounds;
mod ui;
mod updater;
#[cfg(feature = "speech")]
mod speech;

/// Add `<exe dir>/libs` to the DLL search path so PRISM's (delay-loaded) DLLs
/// can ship in a `libs/` folder. The exe's own directory is always searched
/// too, so a dev build with the DLLs beside the exe still works.
#[cfg(all(feature = "speech", target_os = "windows"))]
fn add_libs_to_dll_path() {
    use std::os::windows::ffi::OsStrExt;
    extern "system" {
        fn SetDllDirectoryW(path: *const u16) -> i32;
    }
    let dir = paths::exe_dir().join("libs");
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        SetDllDirectoryW(wide.as_ptr());
    }
}

fn main() {
    #[cfg(all(feature = "speech", target_os = "windows"))]
    add_libs_to_dll_path();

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

    let settings = settings::Settings::load();
    // Kick off the update check in the background if enabled.
    let update_rx = if settings.check_updates {
        Some(updater::spawn_check())
    } else {
        None
    };

    // Hand off to the GUI event loop.
    ui::run(alarms_dir, loaded, settings, update_rx);
}
