// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's device tree (01 S146 (3), S185): the plugged-in sticks and, below them, the
//! unplugged devices that still have trace settings. Every name goes through the one naming
//! rule (02 S151) and is never empty; the tool tip's "last seen" comes from the device history,
//! else from when the Device Library saw the device, read only for a device that joins the set
//! of unplugged devices ([`LastSeen`]).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use gremlin_core::modules::UNNAMED_DEVICE;
use gremlin_core::pytext;
use gremlin_core::sync::lock;
use gremlin_core::trace::{parse_uuid, uuid_text, DeviceKey, Tracer};
use gremlin_ui::trace_window::Device;

use super::LibrarySeen;
use serde_json::Value;

/// Each unplugged device's last-seen time ("YYYY-MM-DD HH:MM", local), by its key.
pub(crate) type Times = HashMap<DeviceKey, Option<String>>;

/// Tells the Trace tab its list can be built again (the last-seen times arrived).
pub(crate) type Ready = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Held {
    times: Mutex<Times>,
    /// Devices being read now.
    pending: Mutex<HashSet<DeviceKey>>,
    ready: Mutex<Option<Ready>>,
}

/// The last-seen times of the unplugged devices, each kept while its device stays in the set of
/// unplugged devices with trace settings. Every list build (each click, every change hook) asks.
/// A read starts only when a device joins the set: at the first build that lists it, when a
/// stick with trace settings is unplugged, or when a device not plugged in gains a setting
/// through `trace.set`. It covers the joining devices only, with one read of device-history.log
/// and at most one of the Device Library, and runs on its own thread, never on the thread that
/// builds the list (the window's, for the Trace tab): the list shows the device without its
/// time at first, and the `ready` callback tells the tab to build it again when the time has
/// arrived. A device that leaves the set (plugged in, or its last setting cleared) and an empty
/// set read nothing; a click on the tab cannot add a device to the set, so a click reads no
/// file.
#[derive(Default)]
pub(crate) struct LastSeen {
    held: Arc<Held>,
}

impl LastSeen {
    /// What to call when a read has finished (the Trace tab builds its list again).
    pub(crate) fn on_ready(&self, ready: Ready) {
        *lock(&self.held.ready) = Some(ready);
    }

    /// The times held for `unplugged`; `read` runs on a thread of its own, only for the keys
    /// neither held nor being read, and not at all when every key is one of those (an empty
    /// set included). A key being read has no time yet.
    pub(crate) fn of(
        &self,
        unplugged: &[DeviceKey],
        read: impl FnOnce(&[DeviceKey]) -> Times + Send + 'static,
    ) -> Times {
        let (times, joined) = {
            let mut held = lock(&self.held.times);
            held.retain(|key, _| unplugged.contains(key));
            let mut pending = lock(&self.held.pending);
            let joined: Vec<DeviceKey> = unplugged
                .iter()
                .copied()
                .filter(|key| !held.contains_key(key) && !pending.contains(key))
                .collect();
            pending.extend(joined.iter().copied());
            (held.clone(), joined)
        };
        if joined.is_empty() {
            return times;
        }
        let shared = Arc::clone(&self.held);
        let keys = joined.clone();
        let started = gremlin_core::threads::start(
            "trace last seen",
            move || {
                // No lock is held while the files are read.
                let found = read(&keys);
                {
                    let mut held = lock(&shared.times);
                    for key in &keys {
                        held.insert(*key, found.get(key).cloned().flatten());
                    }
                    lock(&shared.pending).retain(|key| !keys.contains(key));
                }
                let ready = lock(&shared.ready).clone();
                if let Some(ready) = ready {
                    ready();
                }
            },
            None,
        );
        if started.is_err() {
            lock(&self.held.pending).retain(|key| !joined.contains(key));
        }
        times
    }

    /// Waits (bounded) until no read is running (tests).
    #[cfg(test)]
    pub(crate) fn idle(&self) {
        for _ in 0..500 {
            if lock(&self.held.pending).is_empty() {
                return;
            }
            gremlin_core::clock::Clock::sleep(
                &gremlin_core::clock::SystemClock,
                std::time::Duration::from_millis(10),
            );
        }
        panic!("the last-seen read did not finish");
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
/// Library saw it (`library`: one time per uid asked, in their order, "YYYY-MM-DDTHH:MM:SS"
/// local; the device of tour T24 is known only there). Both as local "YYYY-MM-DD HH:MM". The
/// Library is asked once, for the keys the history has no line for, and not when it has one
/// for every key.
pub(crate) fn last_seen_times(
    keys: &[DeviceKey],
    history: &[Value],
    offset_of: &dyn Fn(i64) -> Option<i32>,
    library: &dyn Fn(&[String]) -> Vec<Option<String>>,
) -> Times {
    let mut times: Times = keys
        .iter()
        .map(|key| (*key, last_seen(history, *key, offset_of)))
        .collect();
    let unseen: Vec<DeviceKey> = keys
        .iter()
        .copied()
        .filter(|key| times.get(key).is_some_and(Option::is_none))
        .collect();
    if unseen.is_empty() {
        return times;
    }
    let uids: Vec<String> = unseen.iter().map(|key| uuid_text(*key)).collect();
    for (key, time) in unseen.into_iter().zip(library(&uids)) {
        let minutes = time.and_then(|time| time.get(..16).map(|m| m.replace('T', " ")));
        times.insert(key, minutes);
    }
    times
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
/// folder) and asks `library` (when the Device Library saw the uids) only for a device that
/// joins the set of unplugged devices, and reads nothing when no device is unplugged.
pub(crate) fn tree_devices(
    tracer: &Tracer,
    plugged: Vec<Device>,
    name_of: &dyn Fn(&str) -> String,
    seen: &LastSeen,
    library: &LibrarySeen,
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
    let tracer = tracer.clone();
    let library = Arc::clone(library);
    let times = seen.of(&unplugged, move |keys| {
        let history = tracer
            .file_path()
            .and_then(|file| file.parent().map(Path::to_path_buf))
            .map(|logs| crate::device_history::read(&logs).0)
            .unwrap_or_default();
        let offset_of = |at: i64| gremlin_os_win::process_paths::local_offset(at);
        last_seen_times(keys, &history, &offset_of, &*library)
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

    /// A Device Library that never saw any of the uids.
    fn no_library(uids: &[String]) -> Vec<Option<String>> {
        vec![None; uids.len()]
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
        let times = last_seen_times(&[GONE, OTHER], &history, &plus_one_hour, &no_library);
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
        let no_line = last_seen_times(&[GONE], &[], &plus_one_hour, &no_library);
        assert_eq!(no_line[&GONE], None);
    }

    /// Review finding 11 (01 S146 (3), tour T24): the motivating device has no device history
    /// line; only the Device Library's seen list knows it, so the tool tip takes that time. A
    /// history line still comes first. Does not compile on the old code (no `last_seen_times`):
    /// the time came from the device history only, and that device had none.
    #[test]
    fn the_last_seen_time_falls_back_to_when_the_library_saw_the_device() {
        let library = |uids: &[String]| -> Vec<Option<String>> {
            uids.iter()
                .map(|uid| (*uid == uuid_text(GONE)).then(|| "2026-12-16T17:25:48".to_owned()))
                .collect()
        };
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

    /// Review finding 10 and nit 2: every list build (each click, every change hook) asks for
    /// the last-seen times. They are read only for a device that joins the set of unplugged
    /// devices, with one Library call for all of them; a device leaving the set (a click that
    /// clears its last setting, or a plug) and an empty set read nothing. The old `LastSeen`
    /// read again for the whole set whenever it changed (the shrink and the empty set below
    /// called `read`), and asked the Library once per key (it does not compile here: the
    /// Library source took one uid).
    #[test]
    fn the_last_seen_times_are_read_only_for_a_device_that_joins_the_set() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;
        let tracer = Tracer::new(std::sync::Arc::new(gremlin_core::clock::SystemClock), None);
        tracer.set_device(GONE, true);
        let seen = LastSeen::default();
        let readied = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&readied);
        seen.on_ready(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
        }));
        let asked: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
        let log = Arc::clone(&asked);
        let library: LibrarySeen = Arc::new(move |uids: &[String]| {
            log.lock().unwrap().push(uids.to_vec());
            vec![Some("2026-12-16T17:25:48".to_owned()); uids.len()]
        });
        let build = || tree_devices(&tracer, Vec::new(), &|_| String::new(), &seen, &library);
        // The first build shows the device at once, without its time: the read is on its own
        // thread, and the tab is told when it is done.
        assert_eq!(build()[0].last_seen, None);
        seen.idle();
        assert_eq!(readied.load(Ordering::SeqCst), 1);
        let first = build();
        assert_eq!(first[0].last_seen.as_deref(), Some("2026-12-16 17:25"));
        for _ in 0..3 {
            assert_eq!(build(), first);
        }
        assert_eq!(*asked.lock().unwrap(), [vec![uuid_text(GONE)]]);
        // Another device not plugged in joins: only it is read, once.
        tracer.set_oos(OTHER, true);
        assert_eq!(build().len(), 2);
        seen.idle();
        assert_eq!(
            *asked.lock().unwrap(),
            [vec![uuid_text(GONE)], vec![uuid_text(OTHER)]]
        );
        // Two join at once: one Library call for both.
        let fresh = LastSeen::default();
        let both = tree_devices(&tracer, Vec::new(), &|_| String::new(), &fresh, &library);
        assert_eq!(both.len(), 2);
        fresh.idle();
        assert_eq!(asked.lock().unwrap().len(), 3);
        assert_eq!(asked.lock().unwrap()[2].len(), 2);
        // A device leaves the set (its last setting cleared): nothing is read.
        let reads = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let held = seen.of(&[OTHER], move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            Times::new()
        });
        assert_eq!(reads.load(Ordering::SeqCst), 0, "the set only shrank");
        assert_eq!(held[&OTHER].as_deref(), Some("2026-12-16 17:25"));
        // Every setting cleared: nothing left to read for, and no read.
        let counted = Arc::clone(&reads);
        let none = seen.of(&[], move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            Times::new()
        });
        assert!(none.is_empty());
        assert_eq!(
            reads.load(Ordering::SeqCst),
            0,
            "an empty set reads no file"
        );
        tracer.set_device(GONE, false);
        tracer.set_oos(OTHER, false);
        assert!(build().is_empty());
        assert_eq!(asked.lock().unwrap().len(), 3);
        // A device that left and comes back is read again (it was seen in between).
        let counted = Arc::clone(&reads);
        seen.of(&[GONE], move |keys| {
            counted.fetch_add(1, Ordering::SeqCst);
            keys.iter().map(|k| (*k, None)).collect()
        });
        seen.idle();
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert_eq!(seen.of(&[GONE], |_| Times::new())[&GONE], None);
    }
}
