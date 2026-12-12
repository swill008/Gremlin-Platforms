// SPDX-License-Identifier: GPL-3.0-only

//! Local wall-clock times as Python's naive `datetime` values: microseconds since
//! 1970-01-01 00:00:00 read as local time ([`LocalMicros`]). The tester compares and
//! prints times only in local time (its log lines, `expected.json`'s `written` and
//! `hidhide_changed_at`), as the Python tester does.

use std::sync::Arc;
use std::time::SystemTime;

use gremlin_core::clock::Clock;
use time::{OffsetDateTime, UtcOffset};

/// A naive local date and time, in microseconds from 1970-01-01 00:00:00.
pub type LocalMicros = i64;

/// Where "now" and the local UTC offset come from (real or fixed in tests).
pub type NowFn = Arc<dyn Fn() -> LocalMicros + Send + Sync>;

const DAY: i64 = 86_400 * 1_000_000;

/// Days from 1970-01-01 of a civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date of a day count from 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `(hour, minute, second, microsecond)` of the time of day.
pub fn time_of_day(t: LocalMicros) -> (i64, i64, i64, i64) {
    let in_day = t.rem_euclid(DAY);
    let secs = in_day / 1_000_000;
    (secs / 3600, secs / 60 % 60, secs % 60, in_day % 1_000_000)
}

/// `HH:MM:SS.mmm` (Python `"%H:%M:%S." + microsecond // 1000`).
pub fn stamp_ms(t: LocalMicros) -> String {
    let (h, m, s, us) = time_of_day(t);
    format!("{h:02}:{m:02}:{s:02}.{:03}", us / 1000)
}

/// `HH:MM:SS`.
pub fn hms(t: LocalMicros) -> String {
    let (h, m, s, _) = time_of_day(t);
    format!("{h:02}:{m:02}:{s:02}")
}

/// `HH:MM`.
pub fn hm(t: LocalMicros) -> String {
    let (h, m, _, _) = time_of_day(t);
    format!("{h:02}:{m:02}")
}

/// `YYYY-MM-DDTHH:MM:SS` (Python `isoformat(timespec="seconds")`).
pub fn iso_seconds(t: LocalMicros) -> String {
    let (y, mo, d) = civil_from_days(t.div_euclid(DAY));
    let (h, m, s, _) = time_of_day(t);
    format!("{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}")
}

/// Builds a local time from civil parts (tests and the parser).
pub fn from_parts(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, us: i64) -> LocalMicros {
    days_from_civil(y, mo, d) * DAY + ((h * 60 + mi) * 60 + s) * 1_000_000 + us
}

fn digits(text: &str, n: usize) -> Option<(i64, &str)> {
    let head = text.get(..n)?;
    if !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((head.parse().ok()?, &text[n..]))
}

/// Python `datetime.fromisoformat` for what the program writes and Python 3.11+ accepts
/// most often: `YYYY-MM-DD`, then optionally `T` or a space and `HH[:MM[:SS[.f]]]`, then
/// optionally `Z` or `+HH[:MM[:SS]]`. A time with an offset is changed to local time with
/// `offset_at_utc` (seconds east of UTC at that UTC second); one without is taken as
/// local. `None` where Python raises `ValueError`.
pub fn parse_iso(text: &str, offset_at_utc: &dyn Fn(i64) -> i64) -> Option<LocalMicros> {
    let (y, rest) = digits(text, 4)?;
    let rest = rest.strip_prefix('-')?;
    let (mo, rest) = digits(rest, 2)?;
    let rest = rest.strip_prefix('-')?;
    let (d, rest) = digits(rest, 2)?;
    if !(1..=12).contains(&mo) || d < 1 || y < 1 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let month_days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if d > month_days[(mo - 1) as usize] {
        return None;
    }
    let (mut h, mut mi, mut s, mut us) = (0, 0, 0, 0);
    let mut offset: Option<i64> = None;
    if !rest.is_empty() {
        let mut rest = rest.strip_prefix(['T', ' '])?;
        let (hh, r) = digits(rest, 2)?;
        h = hh;
        rest = r;
        if let Some(r) = rest.strip_prefix(':') {
            let (mm, r) = digits(r, 2)?;
            mi = mm;
            rest = r;
            if let Some(r) = rest.strip_prefix(':') {
                let (ss, r) = digits(r, 2)?;
                s = ss;
                rest = r;
                if let Some(r) = rest.strip_prefix(['.', ',']) {
                    let n = r.bytes().take_while(u8::is_ascii_digit).count();
                    if n == 0 {
                        return None;
                    }
                    let frac: String = r[..n].chars().take(6).collect();
                    us = format!("{frac:0<6}").parse().ok()?;
                    rest = &r[n..];
                }
            }
        }
        if !rest.is_empty() {
            if rest == "Z" || rest == "z" {
                offset = Some(0);
            } else {
                let sign = match rest.as_bytes().first()? {
                    b'+' => 1,
                    b'-' => -1,
                    _ => return None,
                };
                let r = &rest[1..];
                let (oh, r) = digits(r, 2)?;
                let (mut om, mut os) = (0, 0);
                let mut r = r;
                if let Some(x) = r.strip_prefix(':') {
                    let (m2, x) = digits(x, 2)?;
                    om = m2;
                    r = x;
                    if let Some(x) = r.strip_prefix(':') {
                        let (s2, x) = digits(x, 2)?;
                        os = s2;
                        r = x;
                    }
                }
                if !r.is_empty() {
                    return None;
                }
                offset = Some(sign * (oh * 3600 + om * 60 + os));
            }
        }
        if h > 23 || mi > 59 || s > 59 {
            return None;
        }
    }
    let naive = from_parts(y, mo, d, h, mi, s, us);
    match offset {
        None => Some(naive),
        Some(off) => {
            let utc = naive - off * 1_000_000;
            let local_off = offset_at_utc(utc.div_euclid(1_000_000));
            Some(utc + local_off * 1_000_000)
        }
    }
}

/// Seconds east of UTC at a UTC second, in this PC's local time zone (0 when unknown).
pub fn system_offset_at(utc_secs: i64) -> i64 {
    OffsetDateTime::from_unix_timestamp(utc_secs)
        .ok()
        .and_then(|utc| UtcOffset::local_offset_at(utc).ok())
        .map_or(0, |offset| i64::from(offset.whole_seconds()))
}

/// Local naive time of a wall-clock instant.
pub fn local_of(time: SystemTime) -> LocalMicros {
    let micros = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_micros()).unwrap_or(i64::MAX),
        Err(e) => -i64::try_from(e.duration().as_micros()).unwrap_or(i64::MAX),
    };
    micros + system_offset_at(micros.div_euclid(1_000_000)) * 1_000_000
}

/// The program's "now" over a clock (the system clock, or a virtual one in tests).
pub fn now_fn(clock: Arc<dyn Clock>) -> NowFn {
    Arc::new(move || local_of(clock.now()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(_: i64) -> i64 {
        0
    }

    #[test]
    fn civil_round_trip() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2026, 12, 11), (1969, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
    }

    #[test]
    fn formats() {
        let t = from_parts(2026, 12, 11, 9, 5, 7, 123_456);
        assert_eq!(stamp_ms(t), "09:05:07.123");
        assert_eq!(hms(t), "09:05:07");
        assert_eq!(hm(t), "09:05");
        assert_eq!(iso_seconds(t), "2026-12-11T09:05:07");
    }

    #[test]
    fn parse_naive_and_aware() {
        assert_eq!(
            parse_iso("2026-12-11T09:05:07", &utc),
            Some(from_parts(2026, 12, 11, 9, 5, 7, 0))
        );
        assert_eq!(
            parse_iso("2026-12-11 09:05:07.5", &utc),
            Some(from_parts(2026, 12, 11, 9, 5, 7, 500_000))
        );
        assert_eq!(
            parse_iso("2026-12-11", &utc),
            Some(from_parts(2026, 12, 11, 0, 0, 0, 0))
        );
        // 10:00 at +02:00 is 08:00 UTC; local zone here is UTC+1.
        assert_eq!(
            parse_iso("2026-12-11T10:00:00+02:00", &|_| 3600),
            Some(from_parts(2026, 12, 11, 9, 0, 0, 0))
        );
        assert_eq!(
            parse_iso("2026-12-11T10:00:00Z", &|_| 3600),
            Some(from_parts(2026, 12, 11, 11, 0, 0, 0))
        );
    }

    #[test]
    fn parse_refuses_bad_text() {
        for bad in [
            "",
            "yesterday",
            "2026-13-01",
            "2026-02-30",
            "2026-12-11T25:00",
            "2026-12-11X",
        ] {
            assert_eq!(parse_iso(bad, &utc), None, "{bad}");
        }
    }
}
