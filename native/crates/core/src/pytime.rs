// SPDX-License-Identifier: GPL-3.0-only

//! Python 3.13's `datetime.fromisoformat(text)`: every form it accepts (`YYYY-MM-DD`,
//! `YYYYMMDD`, ISO week dates `YYYY-Www[-D]` and `YYYYWww[D]`, any one character between date
//! and time, `HH[:MM[:SS[.f+]]]` with `.` or `,`, a zone `Z`, `+HH[:MM[:SS[.f+]]]`) with the
//! same refusals and results. Digits are ASCII only (the C implementation Python uses).
//! The golden cases in `ui/src/screen_saver_window/testdata` were made from the real
//! function over a systematic and a random set of strings.

/// A parsed date and time; `tz_offset_us` is `None` for a naive result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    pub microsecond: u32,
    /// The UTC offset in microseconds (strictly inside one day).
    pub tz_offset_us: Option<i64>,
}

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn days_before_year(year: i32) -> i64 {
    let y = i64::from(year) - 1;
    y * 365 + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400)
}

fn days_before_month(year: i32, month: u32) -> i64 {
    (1..month).map(|m| i64::from(days_in_month(year, m))).sum()
}

fn ymd_to_ord(year: i32, month: u32, day: u32) -> i64 {
    days_before_year(year) + days_before_month(year, month) + i64::from(day)
}

/// Python `_ord2ymd`.
fn ord_to_ymd(ordinal: i64) -> (i32, u32, u32) {
    let n = ordinal - 1;
    let (n400, n) = (n.div_euclid(146_097), n.rem_euclid(146_097));
    let (n100, n) = (n / 36_524, n % 36_524);
    let (n4, n) = (n / 1461, n % 1461);
    let (n1, n) = (n / 365, n % 365);
    let year = (n400 * 400 + 1 + n100 * 100 + n4 * 4 + n1) as i32;
    if n1 == 4 || n100 == 4 {
        return (year - 1, 12, 31);
    }
    let mut month = (n + 50) >> 5;
    let mut preceding = days_before_month(year, month as u32);
    if preceding > n {
        month -= 1;
        preceding -= i64::from(days_in_month(year, month as u32));
    }
    let day = n - preceding + 1;
    (year, month as u32, day as u32)
}

fn isoweek1_monday(year: i32) -> i64 {
    let first = ymd_to_ord(year, 1, 1);
    let first_weekday = (first + 6) % 7;
    let monday = first - first_weekday;
    if first_weekday > 3 {
        monday + 7
    } else {
        monday
    }
}

fn isoweek_to_gregorian(year: i32, week: u32, day: u32) -> Option<(i32, u32, u32)> {
    if !(1..=9999).contains(&year) {
        return None;
    }
    if !(1..53).contains(&week) {
        let long_year = week == 53 && {
            let first_weekday = ymd_to_ord(year, 1, 1) % 7;
            first_weekday == 4 || (first_weekday == 3 && is_leap(year))
        };
        if !long_year {
            return None;
        }
    }
    if !(1..8).contains(&day) {
        return None;
    }
    let ordinal = isoweek1_monday(year) + i64::from((week - 1) * 7 + (day - 1));
    Some(ord_to_ymd(ordinal))
}

/// `n` ASCII digits at `at`, as a number.
fn digits(t: &[char], at: usize, n: usize) -> Option<u32> {
    let part = t.get(at..at + n)?;
    let mut value = 0u32;
    for c in part {
        value = value * 10 + c.to_digit(10).filter(|_| c.is_ascii_digit())?;
    }
    Some(value)
}

/// `_find_isoformat_datetime_separator`: the index of the character between date and time.
fn separator_index(t: &[char]) -> Option<usize> {
    let len = t.len();
    if len == 7 {
        return Some(7);
    }
    if t[4] == '-' {
        if t[5] == 'W' {
            if len > 8 && t[8] == '-' {
                if len == 9 {
                    return None;
                }
                if len > 10 && t[10].is_ascii_digit() {
                    return Some(8);
                }
                return Some(10);
            }
            return Some(8);
        }
        return Some(10);
    }
    if t[4] == 'W' {
        let mut idx = 7;
        while idx < len && t[idx].is_ascii_digit() {
            idx += 1;
        }
        if idx < 9 {
            return Some(idx);
        }
        return Some(if idx % 2 == 0 { 7 } else { 8 });
    }
    Some(8)
}

fn parse_date(t: &[char]) -> Option<(i32, u32, u32)> {
    if ![7, 8, 10].contains(&t.len()) {
        return None;
    }
    let year = digits(t, 0, 4)? as i32;
    let has_sep = t[4] == '-';
    let mut pos = 4 + usize::from(has_sep);
    if t.get(pos) == Some(&'W') {
        pos += 1;
        let week = digits(t, pos, 2)?;
        pos += 2;
        let mut day = 1;
        if t.len() > pos {
            if (t[pos] == '-') != has_sep {
                return None;
            }
            pos += usize::from(has_sep);
            day = digits(t, pos, 1)?;
        }
        return isoweek_to_gregorian(year, week, day);
    }
    let month = digits(t, pos, 2)?;
    pos += 2;
    if (t.get(pos) == Some(&'-')) != has_sep {
        return None;
    }
    pos += usize::from(has_sep);
    let day = digits(t, pos, 2)?;
    Some((year, month, day))
}

/// The C `parse_hh_mm_ss_ff`: `[hour, minute, second, microsecond]` and whether a stray
/// character was swallowed at the end (one char after hour, minute or second, or digits
/// beyond six followed by a non-digit). A stray character is an error unless a zone follows
/// the time.
fn parse_hms(t: &[char]) -> Option<([u32; 4], bool)> {
    let len = t.len();
    let mut comps = [0u32; 4];
    let (mut p, mut has_sep, mut junk) = (0, false, false);
    let mut frac = None;
    #[allow(clippy::needless_range_loop)] // i also picks the separator rules
    for i in 0..3 {
        comps[i] = digits(t, p, 2)?;
        p += 2;
        if p >= len {
            break;
        }
        let c = t[p];
        p += 1;
        if i == 0 {
            has_sep = c == ':';
        }
        if c == '.' || c == ',' {
            frac = Some(p);
            break;
        }
        if p >= len && c.is_ascii() {
            junk = true;
            break;
        }
        if i == 2 {
            // the digits right after the seconds are the fraction (after a ':' with separators)
            if !has_sep {
                frac = Some(p - 1);
            } else if c == ':' {
                frac = Some(p);
            } else {
                return None;
            }
            break;
        }
        if !has_sep {
            p -= 1;
        } else if c != ':' {
            return None;
        }
    }
    if let Some(f) = frac {
        let to_parse = (len - f).min(6);
        if to_parse == 0 {
            return None;
        }
        let mut micro = digits(t, f, to_parse)?;
        if to_parse < 6 {
            micro *= [100_000, 10_000, 1000, 100, 10][to_parse - 1];
        }
        comps[3] = micro;
        let mut end = f + to_parse;
        while end < len && t[end].is_ascii_digit() {
            end += 1;
        }
        junk = end < len;
    }
    Some((comps, junk))
}

/// `_parse_isoformat_time`: the time and the zone offset in microseconds.
fn parse_time(t: &[char]) -> Option<([u32; 4], Option<i64>)> {
    if t.len() < 2 {
        return None;
    }
    let tz_at = t.iter().position(|c| matches!(c, 'Z' | '+' | '-'));
    let (time, junk) = parse_hms(&t[..tz_at.unwrap_or(t.len())])?;
    let Some(at) = tz_at else {
        return if junk { None } else { Some((time, None)) };
    };
    if t[at] == 'Z' {
        return if at + 1 == t.len() {
            Some((time, Some(0)))
        } else {
            None
        };
    }
    let (c, zone_junk) = parse_hms(&t[at + 1..])?;
    if zone_junk {
        return None;
    }
    let sign: i64 = if t[at] == '-' { -1 } else { 1 };
    let offset = sign
        * ((i64::from(c[0]) * 3600 + i64::from(c[1]) * 60 + i64::from(c[2])) * 1_000_000
            + i64::from(c[3]));
    if offset.abs() >= 86_400_000_000 {
        return None;
    }
    Some((time, Some(offset)))
}

/// `datetime.fromisoformat(text)`; `None` where Python raises `ValueError`.
pub fn datetime_fromisoformat(text: &str) -> Option<DateTime> {
    let t: Vec<char> = text.chars().collect();
    if t.len() < 7 {
        return None;
    }
    let sep = separator_index(&t)?;
    let (year, month, day) = parse_date(&t[..sep.min(t.len())])?;
    let rest: &[char] = t.get(sep + 1..).unwrap_or(&[]);
    let (time, tz) = if t.len() <= sep {
        ([0; 4], None)
    } else {
        parse_time(rest)?
    };
    if !(1..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || time[0] > 23
        || time[1] > 59
        || time[2] > 59
    {
        return None;
    }
    Some(DateTime {
        year,
        month,
        day,
        hour: time[0],
        minute: time[1],
        second: time[2],
        microsecond: time[3],
        tz_offset_us: tz,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_forms() {
        let d = datetime_fromisoformat("2026-12-11T14:20:05.5+01:00").unwrap();
        assert_eq!(
            (d.year, d.month, d.day, d.hour, d.minute, d.second),
            (2026, 12, 11, 14, 20, 5)
        );
        assert_eq!(d.microsecond, 500_000);
        assert_eq!(d.tz_offset_us, Some(3_600_000_000));
        assert!(datetime_fromisoformat("garbage").is_none());
        assert_eq!(datetime_fromisoformat("2026-W01-1").unwrap().day, 29);
    }
}
