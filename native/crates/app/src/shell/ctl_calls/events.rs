// SPDX-License-Identifier: GPL-3.0-only

//! `events.tail` (13, control API batch 1): what happened in the program, numbered, for a
//! script to follow. One owner: the ring here, filled by the notice hub's topics (every
//! [`Topic`], by its Python signal name: the QML signals and the program events of
//! [`Topic::EVENTS`], 13 S62: the Run's starts and stops, devices plugged and unplugged,
//! windows opened and closed, and the plugin events) and by `log.mark`. The marker idiom is `qt.log`'s
//! (13 S54): each event has a number; `next` is the marker to pass back, `first` the oldest
//! kept.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::notices::{Delivery, Notice, NoticeHub, Topic};
use gremlin_core::sync::lock;
use serde_json::{json, Map, Value};

/// The most events kept; the oldest go first.
pub(crate) const RING_SIZE: usize = 5_000;
/// The most events one answer gives unless `limit` says fewer.
pub(crate) const DEFAULT_LIMIT: usize = 500;

struct Entry {
    n: usize,
    at: Duration,
    kind: String,
    data: Value,
}

#[derive(Default)]
struct State {
    /// The number of the oldest event kept.
    first: usize,
    entries: VecDeque<Entry>,
}

/// The ring of events. Its lock is a leaf: nothing is called while it is held.
pub(crate) struct Events {
    state: Mutex<State>,
    clock: Arc<dyn Clock>,
    cap: usize,
}

impl Events {
    pub(crate) fn new(clock: Arc<dyn Clock>, cap: usize) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(State::default()),
            clock,
            cap: cap.max(1),
        })
    }

    /// Adds one event `{kind, data}`.
    pub(crate) fn push(&self, kind: &str, data: Value) {
        let at = self.clock.monotonic();
        let mut s = lock(&self.state);
        let n = s.first + s.entries.len();
        s.entries.push_back(Entry {
            n,
            at,
            kind: kind.to_owned(),
            data,
        });
        if s.entries.len() > self.cap {
            s.entries.pop_front();
            s.first += 1;
        }
    }

    /// `{events, next, first}`: the events from marker `after` on (only `kinds` when given),
    /// at most `limit`. When `limit` cuts the list, `next` is the marker after the last one
    /// given, so nothing is skipped.
    pub(crate) fn since(&self, after: usize, kinds: Option<&[String]>, limit: usize) -> Value {
        let s = lock(&self.state);
        let end = s.first + s.entries.len();
        let from = after.clamp(s.first, end) - s.first;
        let mut events = Vec::new();
        let mut next = end;
        for entry in s.entries.iter().skip(from) {
            if events.len() >= limit {
                next = entry.n;
                break;
            }
            if kinds.is_some_and(|k| !k.contains(&entry.kind)) {
                continue;
            }
            events.push(json!({
                "n": entry.n,
                "t_ms": u64::try_from(entry.at.as_millis()).unwrap_or(u64::MAX),
                "kind": entry.kind,
                "data": entry.data,
            }));
        }
        json!({"events": events, "next": next, "first": s.first})
    }

    /// Follows every notice topic and program event (on the sending thread, so the order is
    /// the senders').
    pub(crate) fn follow(self: &Arc<Self>, hub: &Arc<dyn NoticeHub>) {
        for topic in Topic::ALL.into_iter().chain(Topic::EVENTS) {
            let ring = Arc::downgrade(self);
            let _id = hub.subscribe(
                topic,
                Delivery::Direct,
                Arc::new(move |notice: &Notice| {
                    if let Some(ring) = ring.upgrade() {
                        ring.push(notice.topic().python_name(), notice_data(notice));
                    }
                }),
            );
        }
    }
}

/// A notice's arguments as JSON (null for a plain one).
fn notice_data(notice: &Notice) -> Value {
    match notice {
        Notice::Plain(_) => Value::Null,
        Notice::InputItemChanged(i) | Notice::SetInputIndex(i) => json!(i),
        Notice::ModeRenamed { old, new } => json!({"old": old, "new": new}),
        Notice::ModeDeleted(text) | Notice::OpenOscModuleSetupAt(text) => json!(text),
        Notice::GoToBinding(text) => {
            serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.clone()))
        }
        Notice::ShowError { message, details } => json!({"message": message, "details": details}),
        Notice::ShowNotification { title, text } => json!({"title": title, "text": text}),
        Notice::Event { data, .. } => {
            serde_json::from_str(data).unwrap_or_else(|_| Value::String(data.clone()))
        }
    }
}

/// Sends a program event (13 S62) on the hub: `data` is its JSON object.
pub(crate) fn send_event(hub: &dyn NoticeHub, topic: Topic, data: &Value) {
    hub.send(
        Notice::Event {
            topic,
            data: data.to_string(),
        },
        gremlin_core::notices::Origin::Rust,
    );
}

/// Devices plugged and unplugged (13 S62): each device-list change is compared with the
/// list before it.
pub(crate) struct DeviceWatch {
    /// guid to name.
    known: Mutex<BTreeMap<String, String>>,
}

impl DeviceWatch {
    pub(crate) fn new(now: Vec<(String, String)>) -> Self {
        Self {
            known: Mutex::new(now.into_iter().collect()),
        }
    }

    /// Sends `devicePlugged` / `deviceUnplugged` `{guid, name}` for what changed since the
    /// last list (no lock held while sending).
    pub(crate) fn changed(&self, hub: &dyn NoticeHub, now: Vec<(String, String)>) {
        let now: BTreeMap<String, String> = now.into_iter().collect();
        let before = std::mem::replace(&mut *lock(&self.known), now.clone());
        for (guid, name) in &before {
            if !now.contains_key(guid) {
                send_event(
                    hub,
                    Topic::DeviceUnplugged,
                    &json!({"guid": guid, "name": name}),
                );
            }
        }
        for (guid, name) in &now {
            if !before.contains_key(guid) {
                send_event(
                    hub,
                    Topic::DevicePlugged,
                    &json!({"guid": guid, "name": name}),
                );
            }
        }
    }
}

/// Windows opened and closed (13 S62): each look at the shown windows is compared with the
/// one before it.
#[derive(Default)]
pub(crate) struct WindowWatch {
    /// The shown windows: address to title.
    shown: Mutex<BTreeMap<usize, String>>,
}

impl WindowWatch {
    /// Sends `windowOpened` / `windowClosed` `{title}` for the windows shown now (address,
    /// title) against the last look (no lock held while sending).
    pub(crate) fn look(&self, hub: &dyn NoticeHub, now: Vec<(usize, String)>) {
        let now: BTreeMap<usize, String> = now.into_iter().collect();
        let before = std::mem::replace(&mut *lock(&self.shown), now.clone());
        for (ptr, title) in &before {
            if !now.contains_key(ptr) {
                send_event(hub, Topic::WindowClosed, &json!({ "title": title }));
            }
        }
        for (ptr, title) in &now {
            if !before.contains_key(ptr) {
                send_event(hub, Topic::WindowOpened, &json!({ "title": title }));
            }
        }
    }
}

/// `events.tail`'s arguments to an answer.
pub(crate) fn tail(events: &Events, args: &Map<String, Value>) -> Value {
    let after = args
        .get("after")
        .and_then(Value::as_u64)
        .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
    let kinds: Option<Vec<String>> = args.get("kinds").and_then(Value::as_array).map(|list| {
        list.iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    });
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(DEFAULT_LIMIT, |n| {
            usize::try_from(n).unwrap_or(DEFAULT_LIMIT)
        });
    events.since(after, kinds.as_deref(), limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::SystemClock;

    // Fails on the old code: there was no events ring (no `events.tail`).
    #[test]
    fn the_ring_keeps_numbers_drops_the_oldest_and_filters_by_kind() {
        let ring = Events::new(Arc::new(SystemClock), 3);
        for n in 0..5 {
            ring.push(if n % 2 == 0 { "a" } else { "b" }, json!(n));
        }
        let all = ring.since(0, None, 100);
        assert_eq!(all["first"], 2);
        assert_eq!(all["next"], 5);
        let data: Vec<Value> = all["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["data"].clone())
            .collect();
        assert_eq!(data, vec![json!(2), json!(3), json!(4)]);
        let only_a = ring.since(0, Some(&["a".to_owned()]), 100);
        assert_eq!(only_a["events"].as_array().unwrap().len(), 2);
        assert_eq!(ring.since(5, None, 100)["events"], json!([]));
        // A limit gives a marker that continues where it stopped.
        let cut = ring.since(0, None, 1);
        assert_eq!(cut["events"][0]["n"], 2);
        assert_eq!(cut["next"], 3);
        assert_eq!(ring.since(3, None, 100)["events"][0]["n"], 3);
    }

    #[test]
    fn notices_carry_their_arguments() {
        assert_eq!(
            notice_data(&Notice::ModeRenamed {
                old: "a".into(),
                new: "b".into()
            }),
            json!({"old": "a", "new": "b"})
        );
        assert_eq!(
            notice_data(&Notice::Plain(Topic::ProfileChanged)),
            Value::Null
        );
        assert_eq!(
            notice_data(&Notice::GoToBinding(r#"{"mode": "m"}"#.into())),
            json!({"mode": "m"})
        );
    }

    // Fails on the old code (S62): the ring followed only the QML signals' topics, so the
    // Run's starts and stops, devices, windows and the plugin events never reached it.
    #[test]
    fn the_ring_keeps_the_program_events() {
        use gremlin_core::notices::hub::Hub;
        use gremlin_core::notices::MainThread;
        struct Here;
        impl MainThread for Here {
            fn is_main(&self) -> bool {
                true
            }
            fn post(&self, job: Box<dyn FnOnce() + Send>) {
                job();
            }
        }
        let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::new(Here)));
        let ring = Events::new(Arc::new(SystemClock), 100);
        ring.follow(&hub);
        for topic in Topic::EVENTS {
            send_event(hub.as_ref(), topic, &json!({"id": topic.python_name()}));
        }
        let got = ring.since(0, None, 100);
        let kinds: Vec<&str> = got["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        let wanted: Vec<&str> = Topic::EVENTS.iter().map(|t| t.python_name()).collect();
        assert_eq!(kinds, wanted);
        assert_eq!(got["events"][0]["data"], json!({"id": "runStarted"}));
        // Devices and windows: only what changed is told.
        let devices = DeviceWatch::new(vec![("A".into(), "Stick".into())]);
        devices.changed(hub.as_ref(), vec![("B".into(), "Pedals".into())]);
        let windows = WindowWatch::default();
        windows.look(hub.as_ref(), vec![(1, "Main".into())]);
        windows.look(
            hub.as_ref(),
            vec![(1, "Main".into()), (2, "History".into())],
        );
        windows.look(hub.as_ref(), vec![(1, "Main".into())]);
        let after = got["next"].as_u64().unwrap() as usize;
        let more: Vec<Value> = ring.since(after, None, 100)["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| json!([e["kind"], e["data"]]))
            .collect();
        assert_eq!(
            more,
            vec![
                json!(["deviceUnplugged", {"guid": "A", "name": "Stick"}]),
                json!(["devicePlugged", {"guid": "B", "name": "Pedals"}]),
                json!(["windowOpened", {"title": "Main"}]),
                json!(["windowOpened", {"title": "History"}]),
                json!(["windowClosed", {"title": "History"}]),
            ]
        );
    }
}
