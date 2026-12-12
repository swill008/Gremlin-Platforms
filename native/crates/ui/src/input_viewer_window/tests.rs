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
    viewer_rows: Mutex<Vec<ViewerRow>>,
    shape: Mutex<Option<claimed::DeviceShape>>,
    claim: Mutex<Option<Vec<(String, i64, String)>>>,
    live_dev: Mutex<Option<live_state::LiveDevice>>,
    resolve: Mutex<HashMap<String, i64>>,
    held: Mutex<bool>,
    hat_state: Mutex<Vec<live_state::StateEntry>>,
    runtime: Mutex<bool>,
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
    fn viewer_device_rows(&self) -> Vec<ViewerRow> {
        self.viewer_rows.lock().unwrap().clone()
    }
    fn plugged_in(&self, _guid: &str, _name: &str) -> bool {
        true
    }
    fn read_device(&self, _guid: &str) -> Option<claimed::DeviceShape> {
        self.shape.lock().unwrap().clone()
    }
    fn claim_rows(&self, _device_name: &str, _guid: &str) -> Option<Vec<(String, i64, String)>> {
        self.claim.lock().unwrap().clone()
    }
    fn description(&self, _guid: &str, kind: &str, hw_id: i64, mode: &str) -> String {
        // The golden fixture's item: none for button 3.
        if kind == "button" && hw_id == 3 {
            String::new()
        } else {
            format!("desc:{kind}{hw_id}@{mode}")
        }
    }
    fn live_device(&self, _guid: &str, _incoming: &str) -> Option<live_state::LiveDevice> {
        self.live_dev.lock().unwrap().clone()
    }
    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64 {
        self.resolve
            .lock()
            .unwrap()
            .get(&format!("{device_name}|{guid}"))
            .copied()
            .unwrap_or(0)
    }
    fn vjoy_held(&self, _vjoy_id: i64) -> bool {
        *self.held.lock().unwrap()
    }
    fn vjoy_hat_state(&self, _vjoy_id: i64) -> Vec<live_state::StateEntry> {
        self.hat_state.lock().unwrap().clone()
    }
    fn runtime_active(&self) -> bool {
        *self.runtime.lock().unwrap()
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

#[test]
fn the_editor_device_list_is_python_s_order() {
    let g = golden();
    for (name, case) in g["viewer"].as_object().unwrap() {
        let fake = Fake::default();
        *fake.viewer_rows.lock().unwrap() = case["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| ViewerRow {
                guid: s(&v["guid"]),
                name: s(&v["name"]),
                pair_label: s(&v["pairLabel"]),
                mapped: v["mapped"].as_bool().unwrap(),
            })
            .collect();
        let mut list = ViewerList::default();
        list.set(ViewerList::read(&fake));
        let expected = case["expected"].as_array().unwrap();
        assert_eq!(list.row_count(), expected.len(), "{name}");
        for (row, want) in expected.iter().enumerate() {
            for (i, role) in VIEWER_ROLES.iter().enumerate() {
                let cell = list.data(row, USER_ROLE + 1 + i as i32).unwrap();
                match cell {
                    Cell::Text(t) => assert_eq!(t, s(&want[*role]), "{name} {row} {role}"),
                    Cell::Bool(b) => assert_eq!(b, want[*role].as_bool().unwrap()),
                    Cell::Int(_) => panic!("no integers"),
                }
            }
        }
    }
}

fn claimed_notes(notes: &[claimed::Note]) -> Vec<&'static str> {
    notes
        .iter()
        .map(|n| match n {
            claimed::Note::Reset => "reset",
            claimed::Note::Count => "count",
            claimed::Note::Guid => "guid",
            claimed::Note::DeviceName => "deviceName",
            claimed::Note::Data => "data",
        })
        .collect()
}

fn shape_of(v: &Value) -> Option<claimed::DeviceShape> {
    if v.is_null() {
        return None;
    }
    Some(claimed::DeviceShape {
        axis_ids: v["axis_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect(),
        axis_count: v["axis_count"].as_i64().unwrap(),
        button_count: v["button_count"].as_i64().unwrap(),
        hat_count: v["hat_count"].as_i64().unwrap(),
    })
}

#[test]
fn the_claimed_list_follows_python_step_by_step() {
    let g = golden();
    for (name, steps) in g["claimed"].as_object().unwrap() {
        let fake = Fake::default();
        let mut list = claimed::ClaimedList::default();
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} ({})", s(&step["op"]));
            *fake.shape.lock().unwrap() = shape_of(&step["device_shape"]);
            *fake.claim.lock().unwrap() = step["claim_rows"].as_array().map(|rows| {
                rows.iter()
                    .map(|r| (s(&r[0]), r[1].as_i64().unwrap(), s(&r[2])))
                    .collect()
            });
            let notes = match step["op"].as_str().unwrap() {
                "world" => Vec::new(),
                "guid" => list.set_guid(&fake, &s(&step["value"])),
                "name" => list.set_device_name(&fake, &s(&step["value"])),
                "mode" => list.set_mode(&fake, &s(&step["value"])),
                "devlist" => list.device_list_changed(&fake),
                "item" => list.refresh_one(),
                "reload" => list.reload(&fake),
                other => panic!("unknown step {other}"),
            };
            let after = &step["after"];
            let want: Vec<String> = after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(claimed_notes(&notes), want, "{at}: signals");
            let rows = after["rows"].as_array().unwrap();
            assert_eq!(list.count(), rows.len(), "{at}: count");
            assert_eq!(
                list.count() as i64,
                after["count"].as_i64().unwrap(),
                "{at}"
            );
            for (i, row) in rows.iter().enumerate() {
                let i64i = i as i64;
                assert_eq!(list.kind_at(i64i), s(&row["kind"]), "{at} {i}");
                assert_eq!(
                    list.hw_id_at(i64i),
                    row["hwId"].as_i64().unwrap(),
                    "{at} {i}"
                );
                assert_eq!(
                    list.device_index_at(i64i),
                    row["deviceIndex"].as_i64().unwrap(),
                    "{at} {i}"
                );
                assert_eq!(list.name_at(i64i), s(&row["name"]), "{at} {i}");
                let text = |role| match list.data(&fake, i, role).unwrap() {
                    Cell::Text(t) => t,
                    other => panic!("{other:?}"),
                };
                assert_eq!(
                    text(claimed::ROLE_DESCRIPTION),
                    s(&row["description"]),
                    "{at} {i}"
                );
                assert_eq!(text(claimed::ROLE_NAME), s(&row["roleName"]), "{at} {i}");
                assert_eq!(text(claimed::ROLE_KIND), s(&row["roleKind"]), "{at} {i}");
                assert_eq!(
                    list.data(&fake, i, claimed::ROLE_HW_ID),
                    Some(Cell::Int(row["roleHw"].as_i64().unwrap())),
                    "{at} {i}"
                );
            }
            let outside = after["outside"].as_array().unwrap();
            assert_eq!(
                list.device_index_at(-1),
                outside[0].as_i64().unwrap(),
                "{at}"
            );
            assert_eq!(list.kind_at(99), s(&outside[1]), "{at}");
            assert_eq!(list.hw_id_at(99), outside[2].as_i64().unwrap(), "{at}");
            assert_eq!(list.name_at(-5), s(&outside[3]), "{at}");
            assert_eq!(list.data(&fake, rows.len(), claimed::ROLE_NAME), None);
        }
    }
}

#[test]
fn uuids_are_extracted_as_python_does() {
    let g = golden();
    for (text, want) in g["extract_uuid"].as_object().unwrap() {
        assert_eq!(live_state::extract_uuid(text), s(want), "{text:?}");
    }
}

fn live_notes(notes: &[live_state::Note]) -> Vec<&'static str> {
    use live_state::Note::*;
    notes
        .iter()
        .filter_map(|n| match n {
            Guid => Some("guid"),
            DeviceName => Some("deviceName"),
            LiveWhileActive => Some("liveWhileActive"),
            Stamp => Some("stamp"),
            Locked => Some("locked"),
            Driven => Some("driven"),
            StartFlush | PollStart | PollStop => None,
        })
        .collect()
}

fn live_device_of(v: &Value) -> live_state::LiveDevice {
    live_state::LiveDevice {
        axis_count: v["axis_count"].as_i64().unwrap(),
        axis_ids: v["axis_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect(),
        lookup: v["lookup"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
            .collect(),
        button_count: v["button_count"].as_i64().unwrap(),
        hat_count: v["hat_count"].as_i64().unwrap(),
        uuid: s(&v["uuid"]),
    }
}

#[test]
fn the_live_state_follows_python_step_by_step() {
    use live_state::{Kind as EKind, LiveEvent as LEvent, LiveState, Note};
    let g = golden();
    for (name, steps) in g["live_state"].as_object().unwrap() {
        let fake = Fake::default();
        let mut live = LiveState::new(&fake);
        let mut flush_on = false;
        let mut poll_on = false;
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let op = s(&step["op"]);
            let at = format!("{name} step {n} ({op})");
            let notes = match op.as_str() {
                "start" => {
                    assert_eq!(
                        live.locked(&fake),
                        step["locked"].as_bool().unwrap(),
                        "{at}"
                    );
                    Vec::new()
                }
                "world" => {
                    *fake.running.lock().unwrap() = step["running"].as_bool().unwrap();
                    *fake.held.lock().unwrap() = step["held"].as_bool().unwrap();
                    *fake.runtime.lock().unwrap() = step["runtime"].as_bool().unwrap();
                    *fake.resolve.lock().unwrap() = step["resolve"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.as_i64().unwrap()))
                        .collect();
                    *fake.hat_state.lock().unwrap() = step["state"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|e| live_state::StateEntry {
                            kind: s(&e[0]),
                            id: e[1].as_i64().unwrap(),
                            value: e[2].as_f64().unwrap(),
                            hat: (e[3].as_i64().unwrap(), e[4].as_i64().unwrap()),
                            present: true,
                        })
                        .collect();
                    Vec::new()
                }
                "set_guid" => {
                    *fake.live_dev.lock().unwrap() = step.get("device").map(live_device_of);
                    live.set_guid(&fake, &s(&step["value"]))
                }
                "set_name" => live.set_device_name(&fake, &s(&step["value"])),
                "set_live" => live.set_live_while_active(&fake, step["value"].as_bool().unwrap()),
                "set_locked" => live.set_locked(&fake, step["value"].as_bool().unwrap()),
                "event" => {
                    let e = &step["event"];
                    let kind = match e[2].as_str().unwrap() {
                        "axis" => EKind::Axis,
                        "button" => EKind::Button,
                        "hat" => EKind::Hat,
                        _ => EKind::Other,
                    };
                    live.on_event(
                        &fake,
                        &LEvent {
                            device_key: s(&e[0]),
                            device_uuid: s(&e[1]),
                            kind,
                            identifier: e[3].as_i64(),
                            value: e[4].as_f64(),
                            pressed: e[5].as_bool().unwrap(),
                            hat: (e[6].as_i64().unwrap(), e[7].as_i64().unwrap()),
                        },
                    )
                }
                "flush" => live.flush_axes(&fake),
                "poll" => live.poll_output(&fake),
                "devlist" => {
                    *fake.live_dev.lock().unwrap() = step.get("device").map(live_device_of);
                    live.device_list_changed(&fake)
                }
                "run" => live.notify_locked(&fake),
                other => panic!("unknown step {other}"),
            };
            if op == "flush" {
                flush_on = false;
            }
            for note in &notes {
                match note {
                    Note::StartFlush => {
                        assert!(!flush_on, "{at}: the step started twice");
                        flush_on = true;
                    }
                    Note::PollStart => poll_on = true,
                    Note::PollStop => poll_on = false,
                    _ => {}
                }
            }
            let after = &step["after"];
            let want: Vec<String> = after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(live_notes(&notes), want, "{at}: signals");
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
            assert_eq!(
                i64::from(live.stamp()),
                after["stamp"].as_i64().unwrap(),
                "{at}: stamp"
            );
            assert_eq!(
                live.locked(&fake),
                after["locked"].as_bool().unwrap(),
                "{at}: locked"
            );
            assert_eq!(
                live.driven(),
                after["driven"].as_bool().unwrap(),
                "{at}: driven"
            );
            assert_eq!(live.guid(), s(&after["guid"]), "{at}: guid");
            assert_eq!(live.device_name(), s(&after["device_name"]), "{at}: name");
            assert_eq!(
                live.live_while_active(),
                after["live"].as_bool().unwrap(),
                "{at}"
            );
            for (k, index) in (-1i64..14).enumerate() {
                assert_eq!(
                    live.kind_at(index),
                    s(&after["kinds"][k]),
                    "{at}: kind {index}"
                );
                assert_eq!(
                    live.value_at(index),
                    after["values"][k].as_f64().unwrap(),
                    "{at}: value {index}"
                );
                assert_eq!(
                    live.hat_x_at(index),
                    after["hat_x"][k].as_i64().unwrap(),
                    "{at}"
                );
                assert_eq!(
                    live.hat_y_at(index),
                    after["hat_y"][k].as_i64().unwrap(),
                    "{at}"
                );
            }
        }
    }
}
