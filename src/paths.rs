//! Filesystem locations chalarmo uses.
//!
//! On launch the program ensures an `alarms` folder exists next to the
//! executable, where every alarm is stored as a `.alrm` file. Keeping it beside
//! the exe makes chalarmo portable: copy the folder anywhere and the alarms
//! travel with it.

use std::io;
use std::path::PathBuf;

/// The directory that holds `.alrm` files: `<exe dir>/alarms`.
///
/// Falls back to `./alarms` in the current working directory if the executable
/// path cannot be determined.
pub fn alarms_dir() -> PathBuf {
    let base = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("alarms")
}

/// Create the alarms directory if it does not already exist, and return it.
pub fn ensure_alarms_dir() -> io::Result<PathBuf> {
    let dir = alarms_dir();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}
