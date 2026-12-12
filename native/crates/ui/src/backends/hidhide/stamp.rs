// SPDX-License-Identifier: GPL-3.0-only

//! `datetime.fromisoformat` (Python 3.13) for the texts the Input Tester writes
//! (`isoformat`) and the other forms 3.13 reads: the date as `YYYY-MM-DD` or `YYYYMMDD`, a
//! one-character separator, a time as `HH`, `HH:MM`, `HH:MM:SS`, `HH:MM:SS.f...` or the same
//! without colons, and a zone as `Z`, `+HH`, `+HH:MM`, `+HHMM` or with seconds. Week dates
//! (`2026-W50-1`) are not read here: Python reads them, this answers "not a date".

use gremlin_os_win::process_paths::LocalTime;

/// A parsed text: the local time and whether it carried a zone (an aware `datetime`, which
/// Python cannot compare with a naive one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub time: LocalTime,
    pub aware: bool,
}

fn digits(text: &[u8], from: usize, count: usize) -> Option<u32> {
    let part = text.get(from..from + count)?;
    if !part.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(part).ok()?.parse().ok()
}

fn leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if leap(year) => 29,
        _ => 28,
    }
}

/// The time part (without the zone): (hour, minute, second, microsecond).
fn time_part(text: &[u8]) -> Option<(u32, u32, u32, u32)> {
    let extended = text.get(2) == Some(&b':');
    let hour = digits(text, 0, 2)?;
    let mut at = 2;
    let (mut minute, mut second, mut micro) = (0, 0, 0);
    if text.len() > at {
        at = if extended { at + 1 } else { at };
        minute = digits(text, at, 2)?;
        at += 2;
        if text.len() > at {
            if extended && text.get(at) != Some(&b':') {
                return None;
            }
            at += usize::from(extended);
            second = digits(text, at, 2)?;
            at += 2;
            if text.len() > at {
                if !matches!(text.get(at), Some(b'.' | b',')) {
                    return None;
                }
                let frac = &text[at + 1..];
                if frac.is_empty() || !frac.iter().all(u8::is_ascii_digit) {
                    return None;
                }
                let mut value = 0u32;
                for i in 0..6 {
                    value = value * 10 + frac.get(i).map_or(0, |d| u32::from(d - b'0'));
                }
                micro = value;
                at = text.len();
            }
        }
    }
    (at == text.len() && hour < 24 && minute < 60 && second < 60)
        .then_some((hour, minute, second, micro))
}

/// `datetime.fromisoformat(text)`; `None` where Python raises `ValueError`.
pub fn parse_isoformat(text: &str) -> Option<Stamp> {
    if !text.is_ascii() {
        return None;
    }
    let bytes = text.as_bytes();
    let (year, month, day, date_len) = if bytes.get(4) == Some(&b'-') {
        if bytes.get(7) != Some(&b'-') {
            return None;
        }
        (
            digits(bytes, 0, 4)?,
            digits(bytes, 5, 2)?,
            digits(bytes, 8, 2)?,
            10,
        )
    } else {
        (
            digits(bytes, 0, 4)?,
            digits(bytes, 4, 2)?,
            digits(bytes, 6, 2)?,
            8,
        )
    };
    let year = i32::try_from(year).ok()?;
    if year < 1 || !(1..=12).contains(&month) || day < 1 || day > days_in(year, month) {
        return None;
    }
    let mut hms = (0, 0, 0, 0);
    let mut aware = false;
    if bytes.len() > date_len {
        // One separator character, then the time.
        let rest = &bytes[date_len + 1..];
        if rest.is_empty() {
            return None;
        }
        let zone_at = rest
            .iter()
            .position(|c| matches!(c, b'Z' | b'z' | b'+' | b'-'));
        let (time, zone) = match zone_at {
            Some(i) => (&rest[..i], Some(&rest[i..])),
            None => (rest, None),
        };
        hms = time_part(time)?;
        if let Some(zone) = zone {
            aware = true;
            if !matches!(zone, b"Z" | b"z") {
                let tail = &zone[1..];
                let extended = tail.get(2) == Some(&b':');
                let offset_ok = match (tail.len(), extended) {
                    (2, false) | (4, false) => tail.iter().all(u8::is_ascii_digit),
                    (5, true) | (8, true) => {
                        digits(tail, 0, 2).is_some()
                            && digits(tail, 3, 2).is_some()
                            && (tail.len() == 5
                                || (tail.get(5) == Some(&b':') && digits(tail, 6, 2).is_some()))
                    }
                    (6, false) => tail.iter().all(u8::is_ascii_digit),
                    _ => false,
                };
                // Python also reads `+HH:MM:SS.ffffff`; the hours must stay below 24.
                if !offset_ok || digits(tail, 0, 2)? >= 24 {
                    return None;
                }
            }
        }
    }
    Some(Stamp {
        time: LocalTime {
            year,
            month,
            day,
            hour: hms.0,
            minute: hms.1,
            second: hms.2,
            microsecond: hms.3,
        },
        aware,
    })
}
