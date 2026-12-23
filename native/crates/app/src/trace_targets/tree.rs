// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's device tree (01 S146 (3), S185): the plugged-in sticks and, below them, the
//! unplugged devices that still have trace settings. Every name goes through the one naming
//! rule (02 S151) and is never empty; the tool tip's "last seen" comes from the device history.

use std::collections::HashSet;
use std::path::Path;

use gremlin_core::modules::UNNAMED_DEVICE;
use gremlin_core::pytext;
use gremlin_core::trace::{parse_uuid, uuid_text, DeviceKey, Tracer};
use serde_json::Value;

/// One row of the device tree, plugged in or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeDevice {
    /// The id, `str(uuid)` lower case.
    pub uid: String,
    /// The one shown name: never empty.
    pub name: String,
    pub connected: bool,
    /// The last time the device history saw it, "YYYY-MM-DD HH:MM" (local); none when the
    /// history has no line for it. Only given for a device that is not plugged in.
    pub last_seen: Option<String>,
}

/// The name for a device by the one rule: what `name_of` says, trimmed; "Unnamed device" when
/// that is empty (02 S151).
pub(crate) fn rule_name(name: &str) -> String {
    let name = name.trim();
    if name.is_empty() {
        UNNAMED_DEVICE.to_owned()
    } else {
        name.to_owned()
    }
}

/// The devices with trace settings that are not in `connected`, named by `name_of`, sorted by
/// name. `history` is the device history's lines (oldest first), `offset_of` the local zone's
/// offset at a Unix time in seconds.
pub(crate) fn unplugged_devices(
    settings: &[DeviceKey],
    connected: &HashSet<DeviceKey>,
    name_of: &dyn Fn(&str) -> String,
    history: &[Value],
    offset_of: &dyn Fn(i64) -> Option<i32>,
) -> Vec<TreeDevice> {
    let mut out: Vec<TreeDevice> = settings
        .iter()
        .filter(|key| !connected.contains(key))
        .map(|key| {
            let uid = uuid_text(*key);
            TreeDevice {
                name: rule_name(&name_of(&uid)),
                last_seen: last_seen(history, *key, offset_of),
                uid,
                connected: false,
            }
        })
        .collect();
    out.sort_by_key(|d| pytext::casefold(&d.name));
    out
}

/// The time of the newest history line for `key`, as local "YYYY-MM-DD HH:MM".
fn last_seen(
    history: &[Value],
    key: DeviceKey,
    offset_of: &dyn Fn(i64) -> Option<i32>,
) -> Option<String> {
    let time = history
        .iter()
        .rev()
        .find(|line| line.get("ids").and_then(Value::as_str).and_then(parse_uuid) == Some(key))?
        .get("time")?
        .as_str()?;
    local_minutes(time, offset_of)
}

/// "2026-12-16T17:25:48Z" (UTC) as local "2026-12-16 17:25".
fn local_minutes(time: &str, offset_of: &dyn Fn(i64) -> Option<i32>) -> Option<String> {
    let number = |range: std::ops::Range<usize>| time.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (number(11..13)?, number(14..16)?, number(17..19)?);
    // days_from_civil.
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let utc = days * 86_400 + hour * 3600 + minute * 60 + second;
    let local = utc + i64::from(offset_of(utc).unwrap_or(0));
    let text = crate::shell::ctl_calls::iso_utc(u64::try_from(local).ok()?);
    Some(text.get(..16)?.replace('T', " "))
}

/// Every device of the tree: `plugged` as (id, name) pairs sorted by name, then the unplugged
/// devices that still have trace settings (a device with every setting cleared is not listed).
/// `name_of` is the one naming rule's answer for an id (`Engine::device_shown_name`); the
/// device history is read from the tracer's own logs folder, only when an unplugged device
/// needs its last-seen time.
pub(crate) fn tree_devices(
    tracer: &Tracer,
    plugged: Vec<(String, String)>,
    name_of: &dyn Fn(&str) -> String,
) -> Vec<TreeDevice> {
    let connected: HashSet<DeviceKey> = plugged
        .iter()
        .filter_map(|(uid, _)| parse_uuid(uid))
        .collect();
    let mut out: Vec<TreeDevice> = plugged
        .into_iter()
        .map(|(uid, name)| TreeDevice {
            name: rule_name(&name),
            uid,
            connected: true,
            last_seen: None,
        })
        .collect();
    let settings = tracer.settings_devices();
    if settings.iter().any(|key| !connected.contains(key)) {
        let history = tracer
            .file_path()
            .and_then(|file| file.parent().map(Path::to_path_buf))
            .map(|logs| crate::device_history::read(&logs).0)
            .unwrap_or_default();
        let offset_of = |at: i64| gremlin_os_win::process_paths::local_offset(at);
        out.extend(unplugged_devices(
            &settings, &connected, name_of, &history, &offset_of,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const GONE: DeviceKey = 0x2e86_81b0_a954_11f1_8001_4445_5354_0000;
    const OTHER: DeviceKey = 0x1111_1111_2222_3333_4444_5555_5555_5555;

    fn line(ids: &str, time: &str) -> Value {
        json!({"time": time, "change": "arrived", "name": "x", "ids": ids})
    }

    /// 01 S146 (3): an unplugged device with settings is listed with a name that is never
    /// empty (02 S151: "Unnamed device" at the end of the rule) and its last time in the
    /// history. The old code listed none and `trace.controls` answered `name: null`.
    #[test]
    fn an_unplugged_device_is_named_by_the_rule_and_has_a_last_seen_time() {
        let history = vec![
            line(
                "2E8681B0-A954-11F1-8001-444553540000",
                "2026-12-16T17:25:48Z",
            ),
            line(
                "11111111-2222-3333-4444-555555555555",
                "2026-12-17T01:02:03Z",
            ),
            line(
                "2E8681B0-A954-11F1-8001-444553540000",
                "2026-12-18T09:30:59Z",
            ),
        ];
        let name_of = |uid: &str| {
            if uid == uuid_text(OTHER) {
                "  VKB   Stick ".to_owned()
            } else {
                String::new()
            }
        };
        let plus_one_hour = |_: i64| Some(3600);
        let found = unplugged_devices(
            &[GONE, OTHER],
            &HashSet::new(),
            &name_of,
            &history,
            &plus_one_hour,
        );
        assert_eq!(found.len(), 2);
        let by = |uid: DeviceKey| found.iter().find(|d| d.uid == uuid_text(uid)).unwrap();
        assert_eq!(by(GONE).name, "Unnamed device");
        assert_eq!(by(GONE).last_seen.as_deref(), Some("2026-12-18 10:30"));
        assert!(!by(GONE).connected);
        assert_eq!(by(OTHER).last_seen.as_deref(), Some("2026-12-17 02:02"));
        // A device that is plugged in is not in the unplugged list; one with no history line
        // has no time.
        let none = unplugged_devices(
            &[GONE],
            &HashSet::from([GONE]),
            &name_of,
            &history,
            &plus_one_hour,
        );
        assert!(none.is_empty());
        let no_line = unplugged_devices(&[GONE], &HashSet::new(), &name_of, &[], &plus_one_hour);
        assert_eq!(no_line[0].last_seen, None);
    }
}
