//! The alarm data model and its on-disk `.alrm` file format.
//!
//! An `.alrm` file is a small, human-readable `key = value` text file (no
//! external serialization crate needed, and you can eyeball/edit one by hand):
//!
//! ```text
//! name = Morning
//! hour = 7
//! minute = 30
//! second = 0
//! meridiem = AM
//! sound = builtin:alrm01
//! repeat = daily
//! ```
//!
//! `sound` is one of:
//!   builtin:alrm01 | builtin:alrm02 | system:<path> | custom:<path>
//! `repeat` is one of:
//!   once | daily | days:Mon,Tue,Wed,Thu,Fri,Sat,Sun

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Meridiem {
    Am,
    Pm,
}

impl Meridiem {
    pub fn as_str(&self) -> &'static str {
        match self {
            Meridiem::Am => "AM",
            Meridiem::Pm => "PM",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "AM" => Some(Meridiem::Am),
            "PM" => Some(Meridiem::Pm),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weekday {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
        Weekday::Sat,
        Weekday::Sun,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Weekday::Mon => "Mon",
            Weekday::Tue => "Tue",
            Weekday::Wed => "Wed",
            Weekday::Thu => "Thu",
            Weekday::Fri => "Fri",
            Weekday::Sat => "Sat",
            Weekday::Sun => "Sun",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Weekday::ALL
            .into_iter()
            .find(|d| d.as_str().eq_ignore_ascii_case(s.trim()))
    }

    /// Full name, for accessible labels ("Monday", …).
    pub fn full(&self) -> &'static str {
        match self {
            Weekday::Mon => "Monday",
            Weekday::Tue => "Tuesday",
            Weekday::Wed => "Wednesday",
            Weekday::Thu => "Thursday",
            Weekday::Fri => "Friday",
            Weekday::Sat => "Saturday",
            Weekday::Sun => "Sunday",
        }
    }
}

/// How often an alarm repeats.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Repeat {
    /// Fires once, then is done.
    Once,
    /// Fires every day.
    Daily,
    /// Fires on specific days of the week.
    Days(Vec<Weekday>),
}

/// Which sound an alarm plays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sound {
    /// One of the two sounds embedded in the exe (`alrm01` / `alrm02`).
    Builtin(String),
    /// An operating-system sound file (e.g. from `C:\Windows\Media`).
    System(PathBuf),
    /// A file the user picked themselves.
    Custom(PathBuf),
}

impl Sound {
    fn encode(&self) -> String {
        match self {
            Sound::Builtin(id) => format!("builtin:{id}"),
            Sound::System(p) => format!("system:{}", p.display()),
            Sound::Custom(p) => format!("custom:{}", p.display()),
        }
    }
    fn parse(s: &str) -> Option<Self> {
        let (tag, rest) = s.split_once(':')?;
        match tag.trim() {
            "builtin" => Some(Sound::Builtin(rest.trim().to_string())),
            "system" => Some(Sound::System(PathBuf::from(rest.trim()))),
            "custom" => Some(Sound::Custom(PathBuf::from(rest.trim()))),
            _ => None,
        }
    }
}

/// Runtime state of an alarm (persisted in the `.alrm` file).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Stopped,
    Running,
    Paused,
}

impl State {
    pub fn as_str(&self) -> &'static str {
        match self {
            State::Stopped => "stopped",
            State::Running => "running",
            State::Paused => "paused",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "stopped" => Some(State::Stopped),
            "running" => Some(State::Running),
            "paused" => Some(State::Paused),
            _ => None,
        }
    }
}

/// The persisted runtime state that travels with an alarm: whether it is armed,
/// the next fire time captured when it was paused (so a reopen can tell whether
/// the trigger has passed), and any pending snooze deadline.
#[derive(Clone)]
pub struct RuntimeState {
    pub state: State,
    pub pause_target: Option<NaiveDateTime>,
    pub snooze_until: Option<NaiveDateTime>,
}

impl Default for RuntimeState {
    fn default() -> Self {
        // A `.alrm` with no state lines (e.g. a brand-new one) is armed.
        RuntimeState {
            state: State::Running,
            pause_target: None,
            snooze_until: None,
        }
    }
}

const DT_FMT: &str = "%Y-%m-%dT%H:%M:%S";

fn parse_dt(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s.trim(), DT_FMT).ok()
}

impl RuntimeState {
    /// Parse the runtime-state lines from a `.alrm` file (defaults when absent).
    pub fn from_file_string(text: &str) -> Self {
        let mut rt = RuntimeState::default();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                match k.trim() {
                    "state" => {
                        if let Some(s) = State::parse(v) {
                            rt.state = s;
                        }
                    }
                    "pause_target" => rt.pause_target = parse_dt(v),
                    "snooze_until" => rt.snooze_until = parse_dt(v),
                    _ => {}
                }
            }
        }
        rt
    }

    fn to_lines(&self) -> String {
        let mut s = format!("state = {}\n", self.state.as_str());
        if let Some(t) = self.pause_target {
            s.push_str(&format!("pause_target = {}\n", t.format(DT_FMT)));
        }
        if let Some(t) = self.snooze_until {
            s.push_str(&format!("snooze_until = {}\n", t.format(DT_FMT)));
        }
        s
    }
}

/// Write an alarm plus its runtime state to `path`, overwriting it.
pub fn write_entry(path: &Path, alarm: &Alarm, rt: &RuntimeState) -> io::Result<()> {
    let mut s = alarm.to_file_string();
    s.push_str(&rt.to_lines());
    std::fs::write(path, s)
}

/// A single configured alarm.
#[derive(Clone, Debug)]
pub struct Alarm {
    pub name: String,
    pub hour: u8,   // 1..=12
    pub minute: u8, // 0..=59
    pub second: u8, // 0..=59
    pub meridiem: Meridiem,
    pub sound: Sound,
    pub repeat: Repeat,
}

impl Alarm {
    /// Serialize to the `.alrm` text format.
    pub fn to_file_string(&self) -> String {
        let repeat = match &self.repeat {
            Repeat::Once => "once".to_string(),
            Repeat::Daily => "daily".to_string(),
            Repeat::Days(days) => {
                let list = days
                    .iter()
                    .map(|d| d.as_str())
                    .collect::<Vec<_>>()
                    .join(",");
                format!("days:{list}")
            }
        };
        format!(
            "name = {}\nhour = {}\nminute = {}\nsecond = {}\nmeridiem = {}\nsound = {}\nrepeat = {}\n",
            self.name,
            self.hour,
            self.minute,
            self.second,
            self.meridiem.as_str(),
            self.sound.encode(),
            repeat,
        )
    }

    /// Parse the `.alrm` text format.
    pub fn from_file_string(text: &str) -> Result<Self, AlarmParseError> {
        let mut name = None;
        let mut hour = None;
        let mut minute = None;
        let mut second = None;
        let mut meridiem = None;
        let mut sound = None;
        let mut repeat = None;

        for (lineno, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or(AlarmParseError::BadLine(lineno + 1))?;
            let key = key.trim();
            let value = value.trim();
            match key {
                "name" => name = Some(value.to_string()),
                "hour" => hour = Some(parse_num(value, 1, 12, "hour")?),
                "minute" => minute = Some(parse_num(value, 0, 59, "minute")?),
                "second" => second = Some(parse_num(value, 0, 59, "second")?),
                "meridiem" => {
                    meridiem = Some(Meridiem::parse(value).ok_or_else(|| {
                        AlarmParseError::BadValue("meridiem", value.to_string())
                    })?)
                }
                "sound" => {
                    sound = Some(
                        Sound::parse(value)
                            .ok_or_else(|| AlarmParseError::BadValue("sound", value.to_string()))?,
                    )
                }
                "repeat" => repeat = Some(parse_repeat(value)?),
                _ => {} // ignore unknown keys for forward-compatibility
            }
        }

        Ok(Alarm {
            name: name.ok_or(AlarmParseError::Missing("name"))?,
            hour: hour.ok_or(AlarmParseError::Missing("hour"))?,
            minute: minute.ok_or(AlarmParseError::Missing("minute"))?,
            second: second.ok_or(AlarmParseError::Missing("second"))?,
            meridiem: meridiem.ok_or(AlarmParseError::Missing("meridiem"))?,
            sound: sound.ok_or(AlarmParseError::Missing("sound"))?,
            repeat: repeat.ok_or(AlarmParseError::Missing("repeat"))?,
        })
    }

    /// Human-readable time, e.g. "7:30:05 AM".
    pub fn time_label(&self) -> String {
        format!(
            "{}:{:02}:{:02} {}",
            self.hour,
            self.minute,
            self.second,
            self.meridiem.as_str()
        )
    }

    /// Human-readable repeat description.
    pub fn repeat_label(&self) -> String {
        match &self.repeat {
            Repeat::Once => "Once".to_string(),
            Repeat::Daily => "Daily".to_string(),
            Repeat::Days(days) => days
                .iter()
                .map(|d| d.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    /// A safe filename stem derived from the alarm name (invalid chars -> '_').
    pub fn file_stem(&self) -> String {
        let cleaned: String = self
            .name
            .chars()
            .map(|c| if is_filename_safe(c) { c } else { '_' })
            .collect();
        let cleaned = cleaned.trim().trim_matches('.').to_string();
        if cleaned.is_empty() {
            "alarm".to_string()
        } else {
            cleaned
        }
    }
}

fn is_filename_safe(c: char) -> bool {
    !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') && !c.is_control()
}

fn parse_num(s: &str, lo: u8, hi: u8, field: &'static str) -> Result<u8, AlarmParseError> {
    let n: u8 = s
        .parse()
        .map_err(|_| AlarmParseError::BadValue(field, s.to_string()))?;
    if n < lo || n > hi {
        return Err(AlarmParseError::BadValue(field, s.to_string()));
    }
    Ok(n)
}

fn parse_repeat(value: &str) -> Result<Repeat, AlarmParseError> {
    match value {
        "once" => Ok(Repeat::Once),
        "daily" => Ok(Repeat::Daily),
        other => {
            if let Some(list) = other.strip_prefix("days:") {
                let mut days = Vec::new();
                for part in list.split(',') {
                    let part = part.trim();
                    if part.is_empty() {
                        continue;
                    }
                    days.push(
                        Weekday::parse(part)
                            .ok_or_else(|| AlarmParseError::BadValue("repeat", part.to_string()))?,
                    );
                }
                Ok(Repeat::Days(days))
            } else {
                Err(AlarmParseError::BadValue("repeat", other.to_string()))
            }
        }
    }
}

#[derive(Debug)]
pub enum AlarmParseError {
    BadLine(usize),
    BadValue(&'static str, String),
    Missing(&'static str),
}

impl fmt::Display for AlarmParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AlarmParseError::BadLine(n) => write!(f, "malformed line {n}"),
            AlarmParseError::BadValue(k, v) => write!(f, "bad value for `{k}`: {v:?}"),
            AlarmParseError::Missing(k) => write!(f, "missing required field `{k}`"),
        }
    }
}

impl std::error::Error for AlarmParseError {}

/// Load every `.alrm` file in a directory, each with its runtime state. Files
/// that fail to parse are skipped and returned separately so the UI can report
/// them without aborting load.
#[allow(clippy::type_complexity)]
pub fn load_dir(
    dir: &Path,
) -> io::Result<(Vec<(PathBuf, Alarm, RuntimeState)>, Vec<(PathBuf, String)>)> {
    let mut ok = Vec::new();
    let mut errs = Vec::new();
    if !dir.exists() {
        return Ok((ok, errs));
    }
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("alrm") {
            continue;
        }
        match std::fs::read_to_string(&path) {
            Ok(text) => match Alarm::from_file_string(&text) {
                Ok(alarm) => {
                    let rt = RuntimeState::from_file_string(&text);
                    ok.push((path, alarm, rt));
                }
                Err(e) => errs.push((path, e.to_string())),
            },
            Err(e) => errs.push((path, e.to_string())),
        }
    }
    Ok((ok, errs))
}

/// Write an alarm to `<dir>/<stem>.alrm`, avoiding clobbering an existing file
/// by appending ` (2)`, ` (3)`, … to the stem. Returns the path written.
pub fn save_new(dir: &Path, alarm: &Alarm) -> io::Result<PathBuf> {
    let stem = alarm.file_stem();
    let mut candidate = dir.join(format!("{stem}.alrm"));
    let mut n = 2;
    while candidate.exists() {
        candidate = dir.join(format!("{stem} ({n}).alrm"));
        n += 1;
    }
    std::fs::write(&candidate, alarm.to_file_string())?;
    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let a = Alarm {
            name: "Morning".into(),
            hour: 7,
            minute: 30,
            second: 5,
            meridiem: Meridiem::Am,
            sound: Sound::Builtin("alrm01".into()),
            repeat: Repeat::Days(vec![Weekday::Mon, Weekday::Wed, Weekday::Fri]),
        };
        let text = a.to_file_string();
        let b = Alarm::from_file_string(&text).unwrap();
        assert_eq!(a.name, b.name);
        assert_eq!(a.hour, b.hour);
        assert_eq!(a.second, b.second);
        assert_eq!(a.repeat, b.repeat);
        assert_eq!(a.sound, b.sound);
    }

    #[test]
    fn rejects_out_of_range_hour() {
        let text = "name = x\nhour = 13\nminute = 0\nsecond = 0\nmeridiem = AM\nsound = builtin:alrm01\nrepeat = once\n";
        assert!(Alarm::from_file_string(text).is_err());
    }
}
