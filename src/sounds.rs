//! The list of alarm sounds offered in the "create alarm" window.
//!
//! The list is: the two sounds that ship inside the exe, followed by the
//! operating system's own sound files (scanned at runtime, so we don't hardcode
//! names that differ between OS versions). The custom-sound button adds a
//! `Sound::Custom` on top of these.

use crate::alarm::Sound;
use crate::audio;
use std::path::{Path, PathBuf};

/// One entry in the sound combobox.
pub struct SoundChoice {
    /// What the user sees in the combobox.
    pub label: String,
    /// What gets stored in the `.alrm` file.
    pub sound: Sound,
}

/// Build the full choice list: built-ins first, then system sounds.
pub fn list_choices() -> Vec<SoundChoice> {
    let mut choices = Vec::new();

    // The two built-in alarms embedded in the exe.
    choices.push(SoundChoice {
        label: "Built-in: Alarm 1".to_string(),
        sound: Sound::Builtin("alrm01".to_string()),
    });
    choices.push(SoundChoice {
        label: "Built-in: Alarm 2".to_string(),
        sound: Sound::Builtin("alrm02".to_string()),
    });

    // The OS's own sounds.
    for path in system_sound_files() {
        let label = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(|s| format!("System: {s}"))
            .unwrap_or_else(|| format!("System: {}", path.display()));
        choices.push(SoundChoice {
            label,
            sound: Sound::System(path),
        });
    }

    choices
}

/// Resolve a stored `Sound` to the bytes of a built-in, so it can be played
/// from memory. Returns `None` for file-backed sounds (play those with a path).
pub fn builtin_bytes(sound: &Sound) -> Option<&'static [u8]> {
    match sound {
        Sound::Builtin(id) if id == "alrm01" => Some(audio::ALARM_01),
        Sound::Builtin(id) if id == "alrm02" => Some(audio::ALARM_02),
        _ => None,
    }
}

/// Preview a sound (used when the user moves through the combobox). Returns a
/// playback handle to keep alive, or an error if it could not be played.
pub fn preview(
    sound: &Sound,
) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    match sound {
        Sound::Builtin(_) => {
            let bytes = builtin_bytes(sound).ok_or("unknown built-in sound")?;
            audio::play(bytes)
        }
        Sound::System(p) | Sound::Custom(p) => audio::play_file(p),
    }
}

/// Ring a sound on an endless loop (a firing alarm). Drop the handle to stop.
pub fn ring(
    sound: &Sound,
) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    match sound {
        Sound::Builtin(_) => {
            let bytes = builtin_bytes(sound).ok_or("unknown built-in sound")?;
            audio::play_looping(bytes)
        }
        Sound::System(p) | Sound::Custom(p) => audio::play_file_looping(p),
    }
}

/// Scan the operating system's standard sound directory for playable files.
fn system_sound_files() -> Vec<PathBuf> {
    let mut out = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let dir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"))
            .join("Media");
        collect(&dir, &["wav"], &mut out);
    }

    #[cfg(target_os = "macos")]
    {
        collect(
            Path::new("/System/Library/Sounds"),
            &["aiff", "aif"],
            &mut out,
        );
    }

    #[cfg(target_os = "linux")]
    {
        // freedesktop sound theme (Ubuntu/GNOME ship .oga here).
        collect(
            Path::new("/usr/share/sounds/freedesktop/stereo"),
            &["oga", "ogg", "wav"],
            &mut out,
        );
    }

    out.sort();
    out
}

/// Append files in `dir` whose extension is in `exts` to `out`.
fn collect(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ext_ok = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)))
            .unwrap_or(false);
        if ext_ok {
            out.push(path);
        }
    }
}
