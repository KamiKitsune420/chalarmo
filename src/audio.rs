//! Audio playback for alarm sounds.
//!
//! Sounds that ship with chalarmo are embedded directly into the executable
//! with `include_bytes!`. The bytes live in the binary's read-only data, so
//! there are no external sound files to install, lose, or ship in a folder —
//! the single `.exe` is enough.
//!
//! To add another built-in sound: drop the file in `assets/sounds/` and add a
//! `pub const` here with another `include_bytes!`.

use std::io::Cursor;

/// The default alarm tone, baked into the exe at compile time.
pub const DEFAULT_ALARM: &[u8] = include_bytes!("../assets/sounds/default_alarm.wav");

/// Play an embedded sound (WAV/OGG/FLAC/MP3) by decoding it from memory.
///
/// Returns a handle that keeps the audio alive; drop it to stop playback.
/// NOTE: scaffold — verify against the `rodio` version pinned in Cargo.toml
/// before relying on it (rodio's `OutputStream`/`Sink` API shifts across
/// releases).
#[allow(dead_code)]
pub fn play(bytes: &'static [u8]) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    sink.append(rodio::Decoder::new(Cursor::new(bytes))?);
    Ok((stream, sink))
}
