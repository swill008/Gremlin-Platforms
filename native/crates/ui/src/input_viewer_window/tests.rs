// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's rules against what the real Python models answered (`testdata/golden.json`,
//! written by `testdata/gen_golden.py` from `frozen_module_pairing.py` and `frozen_pair_live.py`
//! over fakes), and the rules Python's tests pinned.

use super::*;
use serde_json::Value;
use std::sync::Mutex;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn golden() -> Value {
    serde_json::from_str(GOLDEN).unwrap()
}

type State = (String, i64, f64);

/// A fake backend whose answers the test sets.
#[derive(Default)]
struct Fake {
    devices: Mutex<Vec<DeviceRow>>,
    mapped: Mutex<Vec<MappedRow>>,
    hardware: Mutex<Option<String>>,
    watched: Mutex<Vec<(String, i64)>>,
    running: Mutex<bool>,
    state: Mutex<HashMap<i64, Vec<State>>>,
    mapped_calls: Mutex<Vec<(String, String, Kind)>>,
}

impl ViewerBackend for Fake {
    fn device_rows(&self) -> Vec<DeviceRow> {
        self.devices.lock().unwrap().clone()
    }
    fn mapped_rows(&self, guid: &str, device_name: &str, kind: Kind) -> Vec<MappedRow> {
        self.mapped_calls
            .lock()
            .unwrap()
            .push((guid.into(), device_name.into(), kind));
        self.mapped.lock().unwrap().clone()
    }
    fn hardware_key(&self, _guid: &str) -> Option<String> {
        self.hardware.lock().unwrap().clone()
    }
    fn watched_vjoy(&self, _guid: &str) -> Vec<(String, i64)> {
        self.watched.lock().unwrap().clone()
    }
    fn gremlin_running(&self) -> bool {
        *self.running.lock().unwrap()
    }
    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)> {
        self.state
            .lock()
            .unwrap()
            .get(&vjoy_id)
            .cloned()
            .unwrap_or_default()
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap().to_string()
}

fn device_row(v: &Value) -> DeviceRow {
    DeviceRow {
        guid: s(&v["guid"]),
        name: s(&v["name"]),
        device_name: s(&v["deviceName"]),
        pair_label: s(&v["pairLabel"]),
        dest_empty: v["destEmpty"].as_bool().unwrap(),
    }
}

fn mapped_row(v: &Value) -> MappedRow {
    MappedRow {
        identifier: v["identifier"].as_i64().unwrap(),
        label: s(&v["label"]),
        vjoy_id: v["vjoyId"].as_i64().unwrap(),
        vjoy_input: v["vjoyInput"].as_i64().unwrap(),
        vjoy_label: s(&v["vjoyLabel"]),
        vjoy_guid: s(&v["vjoyGuid"]),
        dest_claimed: v["destClaimed"].as_bool().unwrap(),
    }
}

#[test]
fn guid_keys_are_python_s() {
    let g = golden();
    for (text, key) in g["guid_keys"].as_object().unwrap() {
        assert_eq!(guid_key(text), s(key), "guid_key of {text:?}");
    }
}

#[test]
fn the_device_list_is_python_s_order_and_cells() {
    let g = golden();
    for (name, case) in g["devices"].as_object().unwrap() {
        let fake = Fake::default();
        *fake.devices.lock().unwrap() = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(device_row)
            .collect();
        let mut list = DeviceList::default();
        list.set(DeviceList::read(&fake));
        let expected = case["expected"].as_array().unwrap();
        assert_eq!(list.row_count(), expected.len(), "{name}");
        for (row, want) in expected.iter().enumerate() {
            for (i, role) in DEVICE_ROLES.iter().enumerate() {
                let id = USER_ROLE + 1 + i as i32;
                let cell = list.data(row, id).unwrap();
                let w = &want[*role];
                match cell {
                    Cell::Text(t) => assert_eq!(t, s(w), "{name} row {row} {role}"),
                    Cell::Bool(b) => assert_eq!(b, w.as_bool().unwrap(), "{name} row {row} {role}"),
                    Cell::Int(_) => panic!("no integer roles"),
                }
            }
        }
    }
}

#[test]
fn the_mapped_lists_are_python_s_order_and_cells() {
    let g = golden();
    for (name, case) in g["mapped"].as_object().unwrap() {
        let fake = Fake::default();
        *fake.mapped.lock().unwrap() = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(mapped_row)
            .collect();
        let kind = if case["kind"] == "axis" {
            Kind::Axis
        } else {
            Kind::Button
        };
        let mut list = MappedList::new(kind);
        list.set_guid("{src}");
        list.set_device_name("Src");
        list.set(list.read(&fake));
        let expected = case["expected"].as_array().unwrap();
        assert_eq!(list.row_count(), expected.len(), "{name}");
        for (row, want) in expected.iter().enumerate() {
            for (i, role) in MAPPED_ROLES.iter().enumerate() {
                let id = USER_ROLE + 1 + i as i32;
                let cell = list.data(row, id).unwrap();
                let w = &want[*role];
                match cell {
                    Cell::Text(t) => assert_eq!(t, s(w), "{name} row {row} {role}"),
                    Cell::Bool(b) => assert_eq!(b, w.as_bool().unwrap(), "{name} row {row} {role}"),
                    Cell::Int(n) => assert_eq!(n, w.as_i64().unwrap(), "{name} row {row} {role}"),
                }
            }
        }
    }
}

#[test]
fn a_mapped_list_without_a_guid_or_a_name_is_empty_and_asks_nobody() {
    let fake = Fake::default();
    *fake.mapped.lock().unwrap() = vec![MappedRow {
        identifier: 1,
        label: "x".into(),
        vjoy_id: 1,
        vjoy_input: 1,
        vjoy_label: "y".into(),
        vjoy_guid: "z".into(),
        dest_claimed: true,
    }];
    let mut list = MappedList::new(Kind::Axis);
    assert!(list.read(&fake).is_empty());
    assert!(list.set_guid("{g}"));
    assert!(list.read(&fake).is_empty());
    assert!(list.set_device_name("Dev"));
    assert_eq!(list.read(&fake).len(), 1);
    // Setting the same text again changes nothing (Python returned early).
    assert!(!list.set_guid("{g}"));
    assert!(!list.set_device_name("Dev"));
    assert_eq!(
        fake.mapped_calls.lock().unwrap().as_slice(),
        &[("{g}".to_string(), "Dev".to_string(), Kind::Axis)]
    );
}

#[test]
fn sorting_is_stable_for_equal_keys() {
    let mk = |guid: &str, name: &str| DeviceRow {
        guid: guid.into(),
        name: name.into(),
        device_name: name.into(),
        pair_label: String::new(),
        dest_empty: false,
    };
    let fake = Fake::default();
    *fake.devices.lock().unwrap() = vec![mk("1", "B"), mk("2", "b"), mk("3", "a"), mk("4", "B")];
    let order: Vec<String> = DeviceList::read(&fake)
        .into_iter()
        .map(|r| r.guid)
        .collect();
    assert_eq!(order, ["3", "1", "2", "4"]);
}

#[test]
fn an_unknown_row_or_role_is_nothing() {
    let list = DeviceList::default();
    assert_eq!(list.data(0, USER_ROLE + 1), None);
    let mut mapped = MappedList::new(Kind::Button);
    mapped.set(vec![MappedRow {
        identifier: 4,
        label: "4".into(),
        vjoy_id: 1,
        vjoy_input: 2,
        vjoy_label: "l".into(),
        vjoy_guid: "g".into(),
        dest_claimed: false,
    }]);
    assert_eq!(mapped.data(0, USER_ROLE), None);
    assert_eq!(mapped.data(0, USER_ROLE + 8), None);
    assert_eq!(mapped.data(1, USER_ROLE + 1), None);
    assert_eq!(mapped.data(0, USER_ROLE + 1), Some(Cell::Int(4)));
    assert_eq!(role_id(&MAPPED_ROLES, "destClaimed"), Some(USER_ROLE + 7));
    assert_eq!(role_id(&DEVICE_ROLES, "nope"), None);
}

/// The golden event, as the Rust rules take it.
fn live_event(v: &Value) -> LiveEvent {
    let hat = v["hat"].as_array().unwrap();
    let hat_value = match hat[0].as_str().unwrap() {
        "pair" => HatValue::Pair(Some((hat[1].as_f64().unwrap(), hat[2].as_f64().unwrap()))),
        "pair_bad" => HatValue::Pair(None),
        "neutral" => HatValue::Single { neutral: true },
        _ => HatValue::Single { neutral: false },
    };
    LiveEvent {
        device_key: s(&v["device_key"]),
        kind: match v["kind"].as_str().unwrap() {
            "axis" => EventKind::Axis,
            "button" => EventKind::Button,
            "hat" => EventKind::Hat,
            _ => EventKind::Other,
        },
        identifier: v["identifier"].as_i64(),
        value: v["value"].as_f64(),
        pressed: v["pressed"].as_bool(),
        hat: (v["kind"] == "hat").then_some(hat_value),
    }
}

fn emitted(fx: &Effects) -> Vec<&'static str> {
    let mut out = Vec::new();
    if fx.stamp {
        out.push("stamp");
    }
    if fx.axis {
        out.push("axis");
    }
    if fx.button {
        out.push("button");
    }
    if fx.hat {
        out.push("hat");
    }
    out
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

#[test]
fn the_live_values_follow_python_step_by_step() {
    let g = golden();
    let probes = &g["probes"];
    let ints = |k: &str| -> Vec<i64> {
        probes[k]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect()
    };
    let (axis_ids, button_ids, hat_ids) = (ints("axis"), ints("button"), ints("hat"));
    let vjoy: Vec<(String, i64)> = probes["vjoy"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (s(&p[0]), p[1].as_i64().unwrap()))
        .collect();
    for (name, steps) in g["pair_live"].as_object().unwrap() {
        let fake = Fake::default();
        let mut live = PairLive::new();
        // What a started flush timer and poll timer are, as the model keeps them.
        let mut flush_on = false;
        let mut poll_on = false;
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} ({})", s(&step["op"]));
            let after = &step["after"];
            let fx = match step["op"].as_str().unwrap() {
                "world" => {
                    *fake.running.lock().unwrap() = step["running"].as_bool().unwrap();
                    let mut state = HashMap::new();
                    for (vid, items) in step["state"].as_object().unwrap() {
                        let rows: Vec<(String, i64, f64)> = items
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|i| (s(&i[0]), i[1].as_i64().unwrap(), i[2].as_f64().unwrap()))
                            .collect();
                        state.insert(vid.parse::<i64>().unwrap(), rows);
                    }
                    *fake.state.lock().unwrap() = state;
                    Effects::default()
                }
                "set_guid" => {
                    *fake.hardware.lock().unwrap() = step["hardware"].as_str().map(String::from);
                    *fake.watched.lock().unwrap() = watched_of(after);
                    live.set_guid(&fake, &s(&step["guid"]))
                }
                "refresh" => {
                    *fake.watched.lock().unwrap() = watched_of(after);
                    live.refresh_vjoy_ids(&fake)
                }
                "poll" => live.poll_vjoy(&fake),
                "flush" => {
                    flush_on = false;
                    live.flush()
                }
                "event" => live.on_event(&live_event(&step["event"])),
                other => panic!("unknown step {other}"),
            };
            if fx.start_flush {
                assert!(!flush_on, "{at}: a second start of the running step");
                flush_on = true;
            }
            match fx.poll {
                Poll::Start => poll_on = true,
                Poll::Stop => poll_on = false,
                Poll::Keep => {}
            }
            let want_emitted: Vec<String> =
                after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(emitted(&fx), want_emitted, "{at}: signals");
            assert_eq!(
                flush_on,
                after["flush"].as_bool().unwrap(),
                "{at}: flush timer"
            );
            assert_eq!(
                poll_on,
                after["poll"].as_bool().unwrap(),
                "{at}: poll timer"
            );
            let stamps = after["stamps"].as_array().unwrap();
            assert_eq!(
                [
                    live.stamp(),
                    live.axis_stamp(),
                    live.button_stamp(),
                    live.hat_stamp()
                ]
                .map(i64::from)
                .to_vec(),
                stamps
                    .iter()
                    .map(|x| x.as_i64().unwrap())
                    .collect::<Vec<_>>(),
                "{at}: stamps"
            );
            assert_eq!(
                axis_ids
                    .iter()
                    .map(|i| live.axis_value(*i))
                    .collect::<Vec<_>>(),
                floats(&after["axis"]),
                "{at}: axes"
            );
            assert_eq!(
                button_ids
                    .iter()
                    .map(|i| live.button_value(*i))
                    .collect::<Vec<_>>(),
                floats(&after["button"]),
                "{at}: buttons"
            );
            assert_eq!(
                hat_ids
                    .iter()
                    .map(|i| live.hat_value(*i))
                    .collect::<Vec<_>>(),
                floats(&after["hat"]),
                "{at}: hats"
            );
            assert_eq!(
                vjoy.iter()
                    .map(|(g, i)| live.vjoy_axis_value(g, *i))
                    .collect::<Vec<_>>(),
                floats(&after["vj_axis"]),
                "{at}: vJoy axes"
            );
            assert_eq!(
                vjoy.iter()
                    .map(|(g, i)| live.vjoy_button_value(g, *i))
                    .collect::<Vec<_>>(),
                floats(&after["vj_button"]),
                "{at}: vJoy buttons"
            );
        }
    }
}

fn watched_of(after: &Value) -> Vec<(String, i64)> {
    after["watched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (s(&p[0]), p[1].as_i64().unwrap()))
        .collect()
}

#[test]
fn an_empty_guid_asks_for_no_vjoy_devices() {
    let fake = Fake::default();
    *fake.watched.lock().unwrap() = vec![("k".into(), 1)];
    let mut live = PairLive::new();
    let fx = live.set_guid(&fake, "");
    assert_eq!(fx.poll, Poll::Stop);
    assert!(fx.stamp);
    let fx = live.set_guid(&fake, "{x}");
    assert_eq!(fx.poll, Poll::Start);
    // Already polling: nothing to start again.
    assert_eq!(live.refresh_vjoy_ids(&fake).poll, Poll::Keep);
}

#[test]
fn a_hat_event_without_a_pair_of_numbers_lights_the_hat() {
    let fake = Fake::default();
    *fake.hardware.lock().unwrap() = Some("abc".into());
    let mut live = PairLive::new();
    live.set_guid(&fake, "abc");
    let hat = |value| LiveEvent {
        device_key: "abc".into(),
        kind: EventKind::Hat,
        identifier: Some(1),
        value: None,
        pressed: None,
        hat: Some(value),
    };
    assert!(
        live.on_event(&hat(HatValue::Pair(Some((0.0, f64::NAN)))))
            .hat
    );
    assert_eq!(live.hat_value(1), 1.0);
    live.on_event(&hat(HatValue::Pair(Some((0.0, 0.0)))));
    assert_eq!(live.hat_value(1), 0.0);
    live.on_event(&hat(HatValue::Pair(None)));
    assert_eq!(live.hat_value(1), 1.0);
}
