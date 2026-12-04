//! Filesystem locations chalarmo uses.
//!
//! On launch the program ensures an `alarms` folder exists next to the
//! executable, where every alarm is stored as a `.alrm` file. Keeping it beside
//! the exe makes chalarmo portable: copy the folder anywhere and the alarms
//! travel with it.

use std::io;
use std::path::PathBuf;

/// The directory the executable lives in (falls back to the current directory).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The directory that holds `.alrm` files: `<exe dir>/alarms`.
pub fn alarms_dir() -> PathBuf {
    exe_dir().join("alarms")
}

/// The settings file: `<exe dir>/settings.cfg`.
pub fn settings_path() -> PathBuf {
    exe_dir().join("settings.cfg")
}

/// Create the alarms directory if it does not already exist, and return it.
pub fn ensure_alarms_dir() -> io::Result<PathBuf> {
    let dir = alarms_dir();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
