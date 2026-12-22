// SPDX-License-Identifier: GPL-3.0-only

//! The Windows error extract (01 S239, 13 S158): on request, a short fixed list of Windows
//! Event Log entries from the last [`DAYS`] days, and the names and dates of crash dump files.
//! Nothing runs until someone asks (`env.events`, or the Save Diagnostics part), nothing is
//! kept, and nothing is hooked.
//!
//! What is taken is one table (`rules`): this program's crashes and hangs, "display driver
//! stopped responding", HID and game devices and the vJoy, HidHide and ViGEmBus services
//! (setting 41 a: not every USB device), Windows Update installs and blue screens. Each entry is
//! cut to time, source, number, level and a short text; the caller's `scrub` replaces the user
//! name, computer name and paths, and device instance serials become `<serial>` here. At most
//! `limit` entries, newest first.
//!
//! [`EventSource`] is the one place that touches Windows (`source`); the reading, the
//! rules and the scrub are plain functions over text, tested with a fake source.

mod iso;
mod rules;
mod source;

#[cfg(test)]
mod tests;

pub use iso::{format as iso_time, parse as parse_iso};
pub use source::WindowsLog;

/// The days read by default (01 S239).
pub const DAYS: u32 = 7;
/// The most entries answered (01 S239).
pub const LIMIT: usize = 200;
/// The longest text of one entry, in characters.
pub const TEXT_MAX: usize = 200;
/// What replaces a device instance serial (setting 41).
pub const SERIAL: &str = "<serial>";
/// What replaces the computer name.
pub const COMPUTER: &str = "<computer name>";
/// The most events looked at in one channel (the rules' events only; a bound, not a limit).
pub const EXAMINE_MAX: usize = 2000;

/// One entry of the extract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventEntry {
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub time: String,
    pub source: String,
    pub id: u32,
    /// `critical`, `error`, `warning` or `information`.
    pub level: String,
    pub text: String,
}

/// Where the events come from: Windows, or a fake in the tests.
pub trait EventSource {
    /// The rendered XML of the events of `channel` that match `xpath`, newest first, at most
    /// `max` of them.
    fn events(&self, channel: &str, xpath: &str, max: usize) -> Result<Vec<String>, String>;
    /// Crash dump files (name, modified time in seconds since 1970) modified at or after
    /// `since_secs`. Names only; never the contents.
    fn dump_files(&self, since_secs: i64) -> Vec<(String, i64)>;
}

/// `text` cut to [`TEXT_MAX`] characters.
fn cut(text: &str) -> String {
    if text.chars().count() <= TEXT_MAX {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(TEXT_MAX - 3).collect();
    out.push_str("...");
    out
}

/// Whether a character may be part of a device instance path.
fn ends_token(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | ')' | ']' | '<' | '>')
}

/// `text` with the serial part of every device instance path (`BUS\HARDWARE_ID\instance`)
/// replaced by `<serial>`: the third part, whatever the bus. Drive paths (`C:\...`) and paths
/// starting with a backslash are not instance paths.
pub fn scrub_serials(text: &str) -> String {
    let mut out = String::new();
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        out.push_str(&serial_token(token));
        token.clear();
    };
    for c in text.chars() {
        if ends_token(c) {
            flush(&mut token, &mut out);
            out.push(c);
        } else {
            token.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

fn serial_token(token: &str) -> String {
    let mut parts = token.splitn(3, '\\');
    let (Some(bus), Some(hardware), Some(_instance)) = (parts.next(), parts.next(), parts.next())
    else {
        return token.to_owned();
    };
    let bus_ok = (2..=12).contains(&bus.len())
        && bus
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if bus_ok && !hardware.is_empty() {
        format!("{bus}\\{hardware}\\{SERIAL}")
    } else {
        token.to_owned()
    }
}

/// `text` with the computer name replaced by `<computer name>`, wherever it stands as a whole
/// word (case ignored). An empty name replaces nothing.
pub fn scrub_computer(text: &str, name: &str) -> String {
    let name: Vec<char> = name.trim().chars().collect();
    if name.is_empty() {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let end = i + name.len();
        let hit = end <= chars.len()
            && chars[i..end]
                .iter()
                .zip(&name)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
            && (i == 0 || !word(chars[i - 1]))
            && chars.get(end).is_none_or(|c| !word(*c));
        if hit {
            out.push_str(COMPUTER);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn entry(raw: &rules::Raw, scrub: &dyn Fn(&str) -> String) -> EventEntry {
    EventEntry {
        time: raw.time.clone(),
        source: scrub(&raw.provider),
        id: raw.id,
        level: rules::level_name(raw.level).to_owned(),
        text: cut(&scrub(&scrub_serials(&raw.text))),
    }
}

/// The extract of the last `days` days from `source` at `now_secs` (seconds since 1970):
/// at most `limit` entries, newest first. An error only when no channel could be read.
pub fn read_from(
    source: &dyn EventSource,
    now_secs: i64,
    days: u32,
    limit: usize,
    scrub: &dyn Fn(&str) -> String,
) -> Result<Vec<EventEntry>, String> {
    let since = now_secs - i64::from(days) * 86_400;
    let since_text = iso::format(since);
    let mut entries = Vec::new();
    let mut errors = Vec::new();
    let mut read = 0;
    for channel in rules::CHANNELS {
        match source.events(channel, &rules::xpath(channel, since), EXAMINE_MAX) {
            Ok(list) => {
                read += 1;
                for raw in list.iter().filter_map(|xml| rules::parse(xml)) {
                    if raw.time >= since_text && rules::wanted(channel, &raw) {
                        entries.push(entry(&raw, scrub));
                    }
                }
            }
            Err(error) => errors.push(format!("{channel}: {error}")),
        }
    }
    if read == 0 {
        return Err(errors.join("; "));
    }
    for (name, modified) in source.dump_files(since) {
        entries.push(EventEntry {
            time: iso::format(modified),
            source: "Crash dump file".to_owned(),
            id: 0,
            level: "information".to_owned(),
            text: cut(&scrub(&name)),
        });
    }
    entries.sort_by(|a, b| b.time.cmp(&a.time));
    entries.truncate(limit);
    Ok(entries)
}

/// The extract from the real Windows Event Log now.
pub fn read(
    days: u32,
    limit: usize,
    scrub: &dyn Fn(&str) -> String,
) -> Result<Vec<EventEntry>, String> {
    let now = gremlin_core::clock::program()
        .now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    read_from(&WindowsLog, now, days, limit, scrub)
}

/// The text of the Save Diagnostics part "Windows errors": a heading line, then one line per
/// entry (time, level, source, number, text), or `none` when there are none.
pub fn part_text(entries: &[EventEntry]) -> String {
    let mut out = format!(
        "Windows errors: {} entries from the last {DAYS} days (times are UTC)\n",
        entries.len()
    );
    if entries.is_empty() {
        out.push_str("none\n");
    }
    for e in entries {
        out.push_str(&format!(
            "{}  {}  {} {}  {}\n",
            e.time, e.level, e.source, e.id, e.text
        ));
    }
    out
}
