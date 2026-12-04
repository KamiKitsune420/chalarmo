//! Deciding when an alarm should fire. Pure logic (no GUI), so it is unit-tested
//! directly; the GUI drives it from a 1-second timer.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Weekday as CWeekday};

use crate::alarm::{Alarm, Meridiem, Repeat, Weekday};

/// The alarm's time of day as a 24-hour `NaiveTime`.
fn target_time(a: &Alarm) -> NaiveTime {
    let mut h = (a.hour % 12) as u32; // 12 -> 0
    if a.meridiem == Meridiem::Pm {
        h += 12; // 12 PM -> 12, 1-11 PM -> 13-23
    }
    NaiveTime::from_hms_opt(h, a.minute as u32, a.second as u32).unwrap_or_default()
}

fn chrono_to_weekday(wd: CWeekday) -> Weekday {
    match wd {
        CWeekday::Mon => Weekday::Mon,
        CWeekday::Tue => Weekday::Tue,
        CWeekday::Wed => Weekday::Wed,
        CWeekday::Thu => Weekday::Thu,
        CWeekday::Fri => Weekday::Fri,
        CWeekday::Sat => Weekday::Sat,
        CWeekday::Sun => Weekday::Sun,
    }
}

/// Does `alarm` apply on the given weekday?
fn applies_today(alarm: &Alarm, wd: CWeekday) -> bool {
    match &alarm.repeat {
        Repeat::Once | Repeat::Daily => true,
        Repeat::Days(days) => {
            let today = chrono_to_weekday(wd);
            days.iter().any(|d| *d == today)
        }
    }
}

/// How wide a window (ms) after the target time still counts as "fire now".
/// The timer samples roughly once a second and is not aligned to the wall
/// clock, so a strict equality check could miss the exact second. A 2-second
/// window catches it; the per-day `last_fired` guard prevents a double fire.
const FIRE_WINDOW_MS: i64 = 2000;

/// Should this alarm fire at `now`, given the last date it already fired?
///
/// Fires when: today matches the repeat rule, the alarm has not already fired
/// today, and `now` is within `FIRE_WINDOW_MS` after the target time.
pub fn is_due(alarm: &Alarm, now: NaiveDateTime, last_fired: Option<NaiveDate>) -> bool {
    if last_fired == Some(now.date()) {
        return false;
    }
    if !applies_today(alarm, now.weekday()) {
        return false;
    }
    let diff = now
        .time()
        .signed_duration_since(target_time(alarm))
        .num_milliseconds();
    (0..FIRE_WINDOW_MS).contains(&diff)
}

/// Has a snooze deadline arrived? (Same catch window as a scheduled fire.)
pub fn snooze_due(snooze_until: NaiveDateTime, now: NaiveDateTime) -> bool {
    let diff = now.signed_duration_since(snooze_until).num_milliseconds();
    (0..FIRE_WINDOW_MS).contains(&diff)
}

/// The next date-time at or after `from` when this alarm would fire, scanning up
/// to a week ahead. Used to record a paused alarm's upcoming trigger so a reopen
/// can tell whether it has slipped past.
pub fn next_fire_after(alarm: &Alarm, from: NaiveDateTime) -> Option<NaiveDateTime> {
    let target = target_time(alarm);
    for add in 0..8 {
        let date = from.date() + Duration::days(add);
        let dt = date.and_time(target);
        if dt >= from && applies_today(alarm, date.weekday()) {
            return Some(dt);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alarm::{Sound, State};

    fn alarm(hour: u8, minute: u8, second: u8, meridiem: Meridiem, repeat: Repeat) -> Alarm {
        let _ = State::Running;
        Alarm {
            name: "t".into(),
            hour,
            minute,
            second,
            meridiem,
            sound: Sound::Builtin("alrm01".into()),
            repeat,
        }
    }

    fn dt(y: i32, m: u32, d: u32, h: u32, mi: u32, s: u32, ms: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_milli_opt(h, mi, s, ms)
            .unwrap()
    }

    #[test]
    fn fires_at_exact_time_and_within_window() {
        let a = alarm(7, 30, 0, Meridiem::Am, Repeat::Daily);
        assert!(is_due(&a, dt(2026, 12, 7, 7, 30, 0, 0), None));
        assert!(is_due(&a, dt(2026, 12, 7, 7, 30, 1, 500), None)); // 1.5s late
        assert!(!is_due(&a, dt(2026, 12, 7, 7, 30, 2, 0), None)); // 2s -> outside
        assert!(!is_due(&a, dt(2026, 12, 7, 7, 31, 0, 0), None)); // a minute later
    }

    #[test]
    fn pm_conversion() {
        let a = alarm(12, 0, 0, Meridiem::Pm, Repeat::Daily); // noon
        assert!(is_due(&a, dt(2026, 12, 7, 12, 0, 0, 0), None));
        let midnight = alarm(12, 0, 0, Meridiem::Am, Repeat::Daily); // 00:00
        assert!(is_due(&midnight, dt(2026, 12, 7, 0, 0, 0, 0), None));
    }

    #[test]
    fn not_twice_in_one_day() {
        let a = alarm(7, 30, 0, Meridiem::Am, Repeat::Daily);
        let now = dt(2026, 12, 7, 7, 30, 0, 0);
        assert!(!is_due(&a, now, Some(now.date())));
    }

    #[test]
    fn next_fire_today_or_tomorrow() {
        let a = alarm(7, 30, 0, Meridiem::Am, Repeat::Daily);
        // Before the time today -> fires today.
        let before = dt(2026, 12, 7, 6, 0, 0, 0);
        assert_eq!(
            next_fire_after(&a, before).unwrap(),
            dt(2026, 12, 7, 7, 30, 0, 0)
        );
        // After the time today -> fires tomorrow.
        let after = dt(2026, 12, 7, 8, 0, 0, 0);
        assert_eq!(
            next_fire_after(&a, after).unwrap(),
            dt(2026, 12, 8, 7, 30, 0, 0)
        );
    }

    #[test]
    fn specific_days() {
        let now = dt(2026, 12, 7, 7, 30, 0, 0);
        let today = chrono_to_weekday(now.weekday());
        let other = if today == Weekday::Sun { Weekday::Mon } else { Weekday::Sun };
        assert!(is_due(
            &alarm(7, 30, 0, Meridiem::Am, Repeat::Days(vec![today])),
            now,
            None
        ));
        assert!(!is_due(
            &alarm(7, 30, 0, Meridiem::Am, Repeat::Days(vec![other])),
            now,
            None
        ));
    }
}
