//! Audio playback for alarm and UI sounds.
//!
//! The sounds that ship with chalarmo are embedded directly into the
//! executable with `include_bytes!`. The bytes live in the binary's read-only
//! data, so there are no external sound files to install or lose — the single
//! `.exe` is enough.

use std::io::Cursor;

/// Built-in alarm sound #1.
pub const ALARM_01: &[u8] = include_bytes!("../assets/sounds/alrm01.wav");
/// Built-in alarm sound #2.
pub const ALARM_02: &[u8] = include_bytes!("../assets/sounds/alrm02.wav");
/// Played when an alarm is successfully created ("set").
pub const SET: &[u8] = include_bytes!("../assets/sounds/alrmset.wav");
/// Played on an error.
pub const ERROR: &[u8] = include_bytes!("../assets/sounds/error.wav");

/// Play embedded sound bytes, returning a handle that keeps playback alive;
/// drop it to stop. (Scaffold — verify against the pinned `rodio` version.)
#[allow(dead_code)]
pub fn play(bytes: &'static [u8]) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    sink.append(rodio::Decoder::new(Cursor::new(bytes))?);
    Ok((stream, sink))
}

/// Play embedded sound bytes on an endless loop (for a ringing alarm). Returns
/// a handle; drop it to stop the ringing.
#[allow(dead_code)]
pub fn play_looping(
    bytes: &'static [u8],
) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    use rodio::Source;
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    // `buffered()` makes the decoded source Clone-able, which `repeat_infinite`
    // needs (a raw Decoder is not Clone).
    let source = rodio::Decoder::new(Cursor::new(bytes))?
        .buffered()
        .repeat_infinite();
    sink.append(source);
    Ok((stream, sink))
}

/// Play a file on an endless loop (for a ringing alarm). Drop the handle to stop.
#[allow(dead_code)]
pub fn play_file_looping(
    path: &std::path::Path,
) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    use rodio::Source;
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    let source = rodio::Decoder::new(file)?.buffered().repeat_infinite();
    sink.append(source);
    Ok((stream, sink))
}

/// Play embedded sound bytes and block until finished. Used for short
/// confirmation sounds (e.g. the "set" sound) that should complete before the
/// next step. (Scaffold — verify against the pinned `rodio` version.)
#[allow(dead_code)]
pub fn play_blocking(bytes: &'static [u8]) -> Result<(), Box<dyn std::error::Error>> {
    let (_stream, sink) = play(bytes)?;
    sink.sleep_until_end();
    Ok(())
}

/// Play a sound from a file on disk (e.g. a Windows system sound or a custom
/// sound the user picked). (Scaffold — verify against the pinned `rodio` version.)
#[allow(dead_code)]
pub fn play_file(path: &std::path::Path) -> Result<(rodio::OutputStream, rodio::Sink), Box<dyn std::error::Error>> {
    let (stream, handle) = rodio::OutputStream::try_default()?;
    let sink = rodio::Sink::try_new(&handle)?;
    let file = std::io::BufReader::new(std::fs::File::open(path)?);
    sink.append(rodio::Decoder::new(file)?);
    Ok((stream, sink))
}
