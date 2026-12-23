// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's device tree (01 S146 (3), S185): the plugged-in sticks and, below them, the
//! unplugged devices that still have trace settings. Every name goes through the one naming
//! rule (02 S151) and is never empty; the tool tip's "last seen" comes from the device history,
//! else from when the Device Library saw the device, read again only when the set of unplugged
//! devices changes ([`LastSeen`]).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Mutex;

use gremlin_core::modules::UNNAMED_DEVICE;
use gremlin_core::pytext;
use gremlin_core::sync::lock;
use gremlin_core::trace::{parse_uuid, uuid_text, DeviceKey, Tracer};
use gremlin_ui::trace_window::Device;
use serde_json::Value;

/// Each unplugged device's last-seen time ("YYYY-MM-DD HH:MM", local), by its key.
pub(crate) type Times = HashMap<DeviceKey, Option<String>>;

/// The last-seen times of the unplugged devices, kept for the set they were read for: every
/// list build (each click, every change hook) asks, and the device history and the Library are
/// read again only when the set of unplugged devices changes, so a click reads no file on the
/// window's thread.
#[derive(Default)]
pub(crate) struct LastSeen {
    held: Mutex<(Vec<DeviceKey>, Times)>,
}

impl LastSeen {
    /// The times of `unplugged` (the keys in the tracer's order); `read` runs only when the set
    /// is not the one read last.
    pub(crate) fn of(
        &self,
        unplugged: &[DeviceKey],
        read: impl FnOnce(&[DeviceKey]) -> Times,
    ) -> Times {
        let mut held = lock(&self.held);
        if held.0 != unplugged {
            *held = (unplugged.to_vec(), read(unplugged));
        }
        held.1.clone()
    }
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
/// name; no controls are known for them (`connected: false`, `last_seen` from `times`).
pub(crate) fn unplugged_devices(
    settings: &[DeviceKey],
    connected: &HashSet<DeviceKey>,
    name_of: &dyn Fn(&str) -> String,
    times: &Times,
) -> Vec<Device> {
    let mut out: Vec<Device> = settings
        .iter()
        .filter(|key| !connected.contains(key))
        .map(|key| {
            let uid = uuid_text(*key);
            Device {
                name: rule_name(&name_of(&uid)),
                last_seen: times.get(key).cloned().flatten(),
                uid,
                axes: Vec::new(),
                buttons: 0,
                hats: 0,
                connected: false,
            }
        })
        .collect();
    out.sort_by_key(|d| pytext::casefold(&d.name));
    out
}

/// When each of `keys` was last seen: the newest device history line for it (`history`, oldest
/// first; `offset_of` the local zone's offset at a Unix time in seconds), else when the Device
/// Library saw it (`library`: its time for a uid, "YYYY-MM-DDTHH:MM:SS" local; the device of
/// tour T24 is known only there). Both as local "YYYY-MM-DD HH:MM".
pub(crate) fn last_seen_times(
    keys: &[DeviceKey],
    history: &[Value],
    offset_of: &dyn Fn(i64) -> Option<i32>,
    library: &dyn Fn(&str) -> Option<String>,
) -> Times {
    keys.iter()
        .map(|key| {
            let seen = last_seen(history, *key, offset_of).or_else(|| {
                library(&uuid_text(*key))
                    .and_then(|time| time.get(..16).map(|minutes| minutes.replace('T', " ")))
            });
            (*key, seen)
        })
        .collect()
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

/// Every device of the tree (the Trace tab's list and `trace.controls`): `plugged` in its
/// order (sorted by name), each named by the one rule and marked plugged in, then the unplugged
/// devices that still have trace settings (a device with every setting cleared is not listed).
/// `name_of` is the one naming rule's answer for an id (`Engine::device_shown_name`). The
/// last-seen times come from `seen`, which reads the device history (in the tracer's own logs
/// folder) and `library` (when the Device Library saw a uid) only when the set of unplugged
/// devices changes.
pub(crate) fn tree_devices(
    tracer: &Tracer,
    plugged: Vec<Device>,
    name_of: &dyn Fn(&str) -> String,
    seen: &LastSeen,
    library: &dyn Fn(&str) -> Option<String>,
) -> Vec<Device> {
    let connected: HashSet<DeviceKey> = plugged.iter().filter_map(|d| parse_uuid(&d.uid)).collect();
    let mut out: Vec<Device> = plugged
        .into_iter()
        .map(|d| Device {
            name: rule_name(&d.name),
            connected: true,
            last_seen: None,
            ..d
        })
        .collect();
    let settings = tracer.settings_devices();
    let unplugged: Vec<DeviceKey> = settings
        .iter()
        .copied()
        .filter(|key| !connected.contains(key))
        .collect();
    let times = seen.of(&unplugged, |keys| {
        let history = tracer
            .file_path()
            .and_then(|file| file.parent().map(Path::to_path_buf))
            .map(|logs| crate::device_history::read(&logs).0)
            .unwrap_or_default();
        let offset_of = |at: i64| gremlin_os_win::process_paths::local_offset(at);
        last_seen_times(keys, &history, &offset_of, library)
    });
    out.extend(unplugged_devices(&settings, &connected, name_of, &times));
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
        let times = last_seen_times(&[GONE, OTHER], &history, &plus_one_hour, &|_| None);
        let found = unplugged_devices(&[GONE, OTHER], &HashSet::new(), &name_of, &times);
        assert_eq!(found.len(), 2);
        let by = |uid: DeviceKey| found.iter().find(|d| d.uid == uuid_text(uid)).unwrap();
        assert_eq!(by(GONE).name, "Unnamed device");
        assert_eq!(by(GONE).last_seen.as_deref(), Some("2026-12-18 10:30"));
        assert!(!by(GONE).connected);
        assert_eq!(by(OTHER).last_seen.as_deref(), Some("2026-12-17 02:02"));
        // A device that is plugged in is not in the unplugged list; one with no history line
        // has no time.
        let none = unplugged_devices(&[GONE], &HashSet::from([GONE]), &name_of, &times);
        assert!(none.is_empty());
        let no_line = last_seen_times(&[GONE], &[], &plus_one_hour, &|_| None);
        assert_eq!(no_line[&GONE], None);
    }

    /// Review finding 11 (01 S146 (3), tour T24): the motivating device has no device history
    /// line; only the Device Library's seen list knows it, so the tool tip takes that time. A
    /// history line still comes first. Does not compile on the old code (no `last_seen_times`):
    /// the time came from the device history only, and that device had none.
    #[test]
    fn the_last_seen_time_falls_back_to_when_the_library_saw_the_device() {
        let library =
            |uid: &str| (uid == uuid_text(GONE)).then(|| "2026-12-16T17:25:48".to_owned());
        let utc = |_: i64| Some(0);
        let times = last_seen_times(&[GONE, OTHER], &[], &utc, &library);
        assert_eq!(times[&GONE].as_deref(), Some("2026-12-16 17:25"));
        assert_eq!(times[&OTHER], None);
        let history = vec![line(
            "2E8681B0-A954-11F1-8001-444553540000",
            "2026-12-18T09:30:59Z",
        )];
        let times = last_seen_times(&[GONE], &history, &utc, &library);
        assert_eq!(times[&GONE].as_deref(), Some("2026-12-18 09:30"));
    }

    /// Review finding 10: every list build (each click, every change hook) asked for the
    /// last-seen times, and each read and parsed device-history.log on the window's thread.
    /// Now they are read once per set of unplugged devices. Does not compile on the old code
    /// (no `LastSeen`): `tree_devices` read the history at every build.
    #[test]
    fn the_last_seen_times_are_read_once_per_set_of_unplugged_devices() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let tracer = Tracer::new(std::sync::Arc::new(gremlin_core::clock::SystemClock), None);
        tracer.set_device(GONE, true);
        let seen = LastSeen::default();
        let reads = AtomicUsize::new(0);
        let library = |_: &str| {
            reads.fetch_add(1, Ordering::SeqCst);
            Some("2026-12-16T17:25:48".to_owned())
        };
        let build = || tree_devices(&tracer, Vec::new(), &|_| String::new(), &seen, &library);
        let first = build();
        assert_eq!(first[0].last_seen.as_deref(), Some("2026-12-16 17:25"));
        for _ in 0..3 {
            assert_eq!(build(), first);
        }
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        // Another device not plugged in: the set changed, so the times are read again.
        tracer.set_oos(OTHER, true);
        assert_eq!(build().len(), 2);
        assert_eq!(reads.load(Ordering::SeqCst), 3);
        // Every setting cleared: nothing left to read for.
        tracer.set_device(GONE, false);
        tracer.set_oos(OTHER, false);
        assert!(build().is_empty());
        assert_eq!(reads.load(Ordering::SeqCst), 3);
    }
}
