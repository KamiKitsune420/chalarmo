//! Local wall-clock time, decomposed into the 12-hour fields the create-alarm
//! window defaults to.

use chrono::{Local, Timelike};

pub struct Now {
    pub hour12: u8, // 1..=12
    pub minute: u8, // 0..=59
    pub second: u8, // 0..=59
    pub pm: bool,
}

/// The current local time.
pub fn now() -> Now {
    let t = Local::now();
    let h24 = t.hour();
    let pm = h24 >= 12;
    let mut hour12 = (h24 % 12) as u8;
    if hour12 == 0 {
        hour12 = 12;
    }
    Now {
        hour12,
        minute: t.minute() as u8,
        second: t.second() as u8,
        pm,
    }
}
