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
    /// Guids of devices that are not plugged in.
    unplugged: Mutex<Vec<String>>,
    /// What `axis_positions` knows.
    positions: Mutex<Vec<(i64, f64)>>,
    /// The output module's quick taps, handed out once.
    taps: Mutex<Vec<(String, i64)>>,
    /// What `not_claimed` answers, and the vJoy numbers `claim_not_claimed` was asked for.
    unclaimed: Mutex<Vec<gremlin_core::bound_unclaimed::Unclaimed>>,
    claim_calls: Mutex<Vec<i64>>,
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
    fn plugged_in(&self, guid: &str, _name: &str) -> bool {
        !self.unplugged.lock().unwrap().iter().any(|g| g == guid)
    }
    fn axis_positions(&self, _guid: &str) -> Vec<(i64, f64)> {
        self.positions.lock().unwrap().clone()
    }
    fn read_device(&self, _owner: u64, _guid: &str) -> Option<claimed::DeviceShape> {
        self.shape.lock().unwrap().clone()
    }
    fn claim_rows(
        &self,
        _owner: u64,
        _device_name: &str,
        _guid: &str,
    ) -> Option<Vec<(String, i64, String)>> {
        self.claim.lock().unwrap().clone()
    }
    fn description(&self, _owner: u64, _guid: &str, kind: &str, hw_id: i64, mode: &str) -> String {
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
    fn vjoy_taps(&self, _vjoy_id: i64) -> Vec<(String, i64)> {
        std::mem::take(&mut *self.taps.lock().unwrap())
    }
    fn runtime_active(&self) -> bool {
        *self.runtime.lock().unwrap()
    }
    fn assert_main(&self, _what: &str) -> Option<String> {
        None
    }
    fn not_claimed(&self, _vjoy_id: i64) -> Vec<gremlin_core::bound_unclaimed::Unclaimed> {
        self.unclaimed.lock().unwrap().clone()
    }
    fn claim_not_claimed(&self, vjoy_id: i64) -> bool {
        self.claim_calls.lock().unwrap().push(vjoy_id);
        // The claim merge wrote them: nothing is unclaimed after it.
        self.unclaimed.lock().unwrap().clear();
        true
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
        ..MappedRow::default()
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
            // Python's seven roles; the mode roles (03 S154-S157) have their own tests.
            for (i, role) in MAPPED_ROLES.iter().enumerate().take(7) {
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
        ..MappedRow::default()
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
        ..MappedRow::default()
    }]);
    assert_eq!(mapped.data(0, USER_ROLE), None);
    assert_eq!(
        mapped.data(0, USER_ROLE + 1 + MAPPED_ROLES.len() as i32),
        None
    );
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

fn floats(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap())
        .collect()
}

const PAIR_SIGNALS: [(Note, &str); 4] = [
    (Note::Stamp, "stamp"),
    (Note::Axis, "axis"),
    (Note::Button, "button"),
    (Note::Hat, "hat"),
];

/// What a reader sees at the moment of a signal (the generator's `at_pair`).
fn at_pair(st: &Mutex<PairLive>, axis: &[i64], button: &[i64], vjoy: &[(String, i64)]) -> Value {
    let s = st.lock().unwrap();
    serde_json::json!([
        s.stamp(),
        s.axis_stamp(),
        s.button_stamp(),
        s.hat_stamp(),
        axis.iter().map(|i| s.axis_value(*i)).collect::<Vec<_>>(),
        button
            .iter()
            .map(|i| s.button_value(*i))
            .collect::<Vec<_>>(),
        vjoy.iter()
            .map(|(g, i)| s.vjoy_axis_value(g, *i))
            .collect::<Vec<_>>(),
        vjoy.iter()
            .map(|(g, i)| s.vjoy_button_value(g, *i))
            .collect::<Vec<_>>(),
    ])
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
        let st = Mutex::new(PairLive::default());
        // What a started flush timer and poll timer are, as the model keeps them.
        let flush_on = std::cell::Cell::new(false);
        let poll_on = std::cell::Cell::new(false);
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} ({})", s(&step["op"]));
            let after = &step["after"];
            let mut seen: Vec<(&'static str, Value)> = Vec::new();
            let mut emit = |note: Note| match note {
                Note::StartFlush => {
                    assert!(!flush_on.get(), "{at}: a second start of the running step");
                    flush_on.set(true);
                }
                Note::PollStart => poll_on.set(true),
                Note::PollStop => poll_on.set(false),
                _ => {
                    let word = PAIR_SIGNALS.iter().find(|(n, _)| *n == note).unwrap().1;
                    seen.push((word, at_pair(&st, &axis_ids, &button_ids, &vjoy)));
                }
            };
            match step["op"].as_str().unwrap() {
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
                }
                "set_guid" => {
                    *fake.hardware.lock().unwrap() = step["hardware"].as_str().map(String::from);
                    *fake.watched.lock().unwrap() = watched_of(after);
                    pair_set_guid(&st, &fake, &s(&step["guid"]), &mut emit);
                }
                "refresh" => {
                    *fake.watched.lock().unwrap() = watched_of(after);
                    pair_refresh_vjoy_ids(&st, &fake, &mut emit);
                }
                "poll" => pair_poll_vjoy(&st, &fake, &mut emit),
                "flush" => {
                    flush_on.set(false);
                    pair_flush(&st, &mut emit);
                }
                "event" => pair_on_event(&st, &live_event(&step["event"]), &mut emit),
                other => panic!("unknown step {other}"),
            }
            let want: Vec<String> = after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(
                seen.iter()
                    .map(|(w, _)| (*w).to_string())
                    .collect::<Vec<_>>(),
                want,
                "{at}: signals"
            );
            for ((_, state), want_at) in seen.iter().zip(after["at"].as_array().unwrap()) {
                assert_eq!(
                    state, &want_at[1],
                    "{at}: what a reader sees at {}",
                    want_at[0]
                );
            }
            assert_eq!(
                flush_on.get(),
                after["flush"].as_bool().unwrap(),
                "{at}: flush timer"
            );
            assert_eq!(
                poll_on.get(),
                after["poll"].as_bool().unwrap(),
                "{at}: poll timer"
            );
            let live = st.lock().unwrap();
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
    let st = Mutex::new(PairLive::default());
    let mut notes = Vec::new();
    pair_set_guid(&st, &fake, "", &mut |n| notes.push(n));
    assert_eq!(notes, [Note::PollStop, Note::Stamp]);
    notes.clear();
    pair_set_guid(&st, &fake, "{x}", &mut |n| notes.push(n));
    assert_eq!(notes, [Note::PollStart, Note::Stamp]);
    // Already polling: nothing to start again.
    notes.clear();
    pair_refresh_vjoy_ids(&st, &fake, &mut |n| notes.push(n));
    assert!(notes.is_empty());
}

#[test]
fn a_hat_event_without_a_pair_of_numbers_lights_the_hat() {
    let fake = Fake::default();
    *fake.hardware.lock().unwrap() = Some("abc".into());
    let st = Mutex::new(PairLive::default());
    pair_set_guid(&st, &fake, "abc", &mut |_| {});
    let hat = |value| LiveEvent {
        device_key: "abc".into(),
        kind: EventKind::Hat,
        identifier: Some(1),
        value: None,
        pressed: None,
        hat: Some(value),
    };
    let mut notes = Vec::new();
    pair_on_event(&st, &hat(HatValue::Pair(Some((0.0, f64::NAN)))), &mut |n| {
        notes.push(n)
    });
    assert_eq!(notes, [Note::Hat]);
    assert_eq!(st.lock().unwrap().hat_value(1), 1.0);
    pair_on_event(&st, &hat(HatValue::Pair(Some((0.0, 0.0)))), &mut |_| {});
    assert_eq!(st.lock().unwrap().hat_value(1), 0.0);
    pair_on_event(&st, &hat(HatValue::Pair(None)), &mut |_| {});
    assert_eq!(st.lock().unwrap().hat_value(1), 1.0);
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
                connected: true,
            })
            .collect();
        let mut list = ViewerList::default();
        list.set(ViewerList::read(&fake));
        let expected = case["expected"].as_array().unwrap();
        assert_eq!(list.row_count(), expected.len(), "{name}");
        for (row, want) in expected.iter().enumerate() {
            for (i, role) in VIEWER_ROLES.iter().enumerate() {
                // The golden is the old Python's: it has no "connected" or "label" (07 S5,
                // D-OFFLINE-EDIT); `a_device_that_is_not_plugged_in_ends_the_list` covers them.
                if want.get(*role).is_none() {
                    continue;
                }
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

/// 07 S5 (D-OFFLINE-EDIT): a device that isn't plugged in ends the list, wired or not, and its
/// label ends in " (Not connected)" while its name stays its own. Fails on the old code: rows
/// had no such state and sorted by wires first.
#[test]
fn a_device_that_is_not_plugged_in_ends_the_list() {
    let row = |name: &str, mapped: bool, connected: bool| ViewerRow {
        guid: name.to_lowercase(),
        name: name.to_owned(),
        pair_label: String::new(),
        mapped,
        connected,
    };
    let fake = Fake::default();
    *fake.viewer_rows.lock().unwrap() = vec![
        row("Alpha", true, false),
        row("Zulu", false, true),
        row("Mike", true, true),
    ];
    let mut list = ViewerList::default();
    list.set(ViewerList::read(&fake));
    let names: Vec<String> = list.rows().iter().map(|r| r.name.clone()).collect();
    assert_eq!(names, ["Mike", "Zulu", "Alpha"]);
    let label = |i: usize| match list.data(i, USER_ROLE + 1 + 5).unwrap() {
        Cell::Text(t) => t,
        _ => panic!("the label is text"),
    };
    assert_eq!(label(0), "Mike");
    assert_eq!(label(2), "Alpha (Not connected)");
}

fn claimed_word(note: claimed::Note) -> &'static str {
    match note {
        claimed::Note::BeginReset => "aboutToReset",
        claimed::Note::EndReset => "reset",
        claimed::Note::Count => "count",
        claimed::Note::Guid => "guid",
        claimed::Note::DeviceName => "deviceName",
        claimed::Note::Data => "data",
    }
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
        let st = Mutex::new(claimed::ClaimedList::new(1));
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} ({})", s(&step["op"]));
            *fake.shape.lock().unwrap() = shape_of(&step["device_shape"]);
            *fake.claim.lock().unwrap() = step["claim_rows"].as_array().map(|rows| {
                rows.iter()
                    .map(|r| (s(&r[0]), r[1].as_i64().unwrap(), s(&r[2])))
                    .collect()
            });
            let mut seen: Vec<(&'static str, Value)> = Vec::new();
            let mut emit = |note: claimed::Note| {
                let l = st.lock().unwrap();
                seen.push((
                    claimed_word(note),
                    serde_json::json!([l.count(), l.guid(), l.device_name()]),
                ));
            };
            match step["op"].as_str().unwrap() {
                "world" => {}
                "guid" => claimed::set_guid(&st, &fake, &s(&step["value"]), &mut emit),
                "name" => claimed::set_device_name(&st, &fake, &s(&step["value"]), &mut emit),
                "mode" => claimed::set_mode(&st, &fake, &s(&step["value"]), &mut emit),
                "devlist" => claimed::device_list_changed(&st, &fake, &mut emit),
                "item" => claimed::refresh_one(&st, &mut emit),
                "reload" => claimed::reload(&st, &fake, &mut emit),
                other => panic!("unknown step {other}"),
            }
            let after = &step["after"];
            let want: Vec<String> = after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(
                seen.iter()
                    .map(|(w, _)| (*w).to_string())
                    .collect::<Vec<_>>(),
                want,
                "{at}: signals"
            );
            for ((_, state), want_at) in seen.iter().zip(after["at"].as_array().unwrap()) {
                let want_state = serde_json::json!([want_at[1], want_at[2], want_at[3]]);
                assert_eq!(
                    state, &want_state,
                    "{at}: what a reader sees at {}",
                    want_at[0]
                );
            }
            let list = st.lock().unwrap();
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

fn live_word(note: live_state::Note) -> Option<&'static str> {
    use live_state::Note::*;
    match note {
        Guid => Some("guid"),
        DeviceName => Some("deviceName"),
        LiveWhileActive => Some("liveWhileActive"),
        Stamp => Some("stamp"),
        Locked => Some("locked"),
        Driven => Some("driven"),
        StartFlush | PollStart | PollStop => None,
    }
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
    use live_state::{Kind as EKind, LiveEvent as LEvent, LiveState, Note, Number};
    let g = golden();
    for (name, steps) in g["live_state"].as_object().unwrap() {
        let fake = Fake::default();
        let st = Mutex::new(LiveState::default());
        live_state::start(&st, &fake);
        let flush_on = std::cell::Cell::new(false);
        let poll_on = std::cell::Cell::new(false);
        for (n, step) in steps.as_array().unwrap().iter().enumerate() {
            let op = s(&step["op"]);
            let at = format!("{name} step {n} ({op})");
            let mut seen: Vec<(&'static str, Value)> = Vec::new();
            let mut raised: Option<String> = None;
            let mut emit = |note: Note| match note {
                Note::StartFlush => {
                    assert!(!flush_on.get(), "{at}: the step started twice");
                    flush_on.set(true);
                }
                Note::PollStart => poll_on.set(true),
                Note::PollStop => poll_on.set(false),
                other => {
                    let l = st.lock().unwrap();
                    seen.push((
                        live_word(other).unwrap(),
                        serde_json::json!([
                            l.guid(),
                            l.stamp(),
                            l.driven(),
                            (0..8).map(|i| l.value_at(i)).collect::<Vec<_>>(),
                            // Whether the poll timer is on is the test's flag.
                        ]),
                    ));
                }
            };
            match op.as_str() {
                "start" => {
                    assert_eq!(
                        live_state::locked(&st, &fake),
                        step["locked"].as_bool().unwrap(),
                        "{at}"
                    );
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
                }
                "set_guid" => {
                    *fake.live_dev.lock().unwrap() = step.get("device").map(live_device_of);
                    live_state::set_guid(&st, &fake, &s(&step["value"]), &mut emit);
                }
                "set_name" => {
                    live_state::set_device_name(&st, &fake, &s(&step["value"]), &mut emit)
                }
                "set_live" => live_state::set_live_while_active(
                    &st,
                    &fake,
                    step["value"].as_bool().unwrap(),
                    &mut emit,
                ),
                "set_locked" => {
                    live_state::set_locked(&st, &fake, step["value"].as_bool().unwrap(), &mut emit)
                }
                "event" => {
                    let e = &step["event"];
                    let kind = match e[2].as_str().unwrap() {
                        "axis" => EKind::Axis,
                        "button" => EKind::Button,
                        "hat" => EKind::Hat,
                        _ => EKind::Other,
                    };
                    let number = match e[4].as_str().unwrap() {
                        "float" => Number::Float(e[5].as_f64().unwrap()),
                        "error" => Number::Error(s(&e[6])),
                        _ => Number::Int(e[3].as_i64().unwrap_or(0)),
                    };
                    let ev = LEvent {
                        device_key: s(&e[0]),
                        device_uuid: s(&e[1]),
                        kind,
                        identifier: e[3].as_i64(),
                        number,
                        value: e[7].as_f64(),
                        pressed: e[8].as_bool().unwrap(),
                        hat: (e[9].as_i64().unwrap(), e[10].as_i64().unwrap()),
                    };
                    raised = live_state::on_event(&st, &fake, &ev, &mut emit).err();
                }
                "flush" => {
                    flush_on.set(false);
                    live_state::flush_axes(&st, &fake, &mut emit);
                }
                "poll" => live_state::poll_output(&st, &fake, &mut emit),
                "devlist" => {
                    *fake.live_dev.lock().unwrap() = step.get("device").map(live_device_of);
                    live_state::device_list_changed(&st, &fake, &mut emit);
                }
                "run" => live_state::notify_locked(&st, &fake, &mut emit),
                other => panic!("unknown step {other}"),
            }
            assert_eq!(
                raised.as_deref(),
                step["raised"].as_str(),
                "{at}: what Python raised"
            );
            let after = &step["after"];
            let want: Vec<String> = after["emitted"].as_array().unwrap().iter().map(s).collect();
            assert_eq!(
                seen.iter()
                    .map(|(w, _)| (*w).to_string())
                    .collect::<Vec<_>>(),
                want,
                "{at}: signals"
            );
            let no_signals = Vec::new();
            let at_list = after["at"].as_array().unwrap_or(&no_signals);
            for ((_, state), want_at) in seen.iter().zip(at_list) {
                let want_state =
                    serde_json::json!([want_at[1], want_at[2], want_at[3], want_at[4]]);
                assert_eq!(
                    state, &want_state,
                    "{at}: what a reader sees at {}",
                    want_at[0]
                );
            }
            assert_eq!(
                flush_on.get(),
                after["flush"].as_bool().unwrap(),
                "{at}: flush timer"
            );
            assert_eq!(
                poll_on.get(),
                after["poll"].as_bool().unwrap(),
                "{at}: poll timer"
            );
            let locked = live_state::locked(&st, &fake);
            let live = st.lock().unwrap();
            assert_eq!(
                i64::from(live.stamp()),
                after["stamp"].as_i64().unwrap(),
                "{at}: stamp"
            );
            assert_eq!(locked, after["locked"].as_bool().unwrap(), "{at}: locked");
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

/// 21: only connected devices have a card, and a stick that goes and comes back is in the same
/// place (the order follows the name). The old list showed every source with wires.
#[test]
fn only_connected_devices_have_a_card_and_a_returning_one_keeps_its_place() {
    let mk = |guid: &str, name: &str| DeviceRow {
        guid: guid.into(),
        name: name.into(),
        device_name: name.into(),
        pair_label: String::new(),
        dest_empty: false,
    };
    let fake = Fake::default();
    *fake.devices.lock().unwrap() =
        vec![mk("1", "Stick B"), mk("2", "Stick A"), mk("3", "Stick C")];
    let order = |fake: &Fake| -> Vec<String> {
        DeviceList::read(fake).into_iter().map(|r| r.guid).collect()
    };
    assert_eq!(order(&fake), ["2", "1", "3"]);
    *fake.unplugged.lock().unwrap() = vec!["1".to_owned()];
    assert_eq!(order(&fake), ["2", "3"]);
    fake.unplugged.lock().unwrap().clear();
    assert_eq!(order(&fake), ["2", "1", "3"]);
}

/// 21: a card's bars start at the stick's real position, not at centre. The old set-guid
/// forgot every value and only an event could fill it.
#[test]
fn a_card_starts_at_the_sticks_real_position() {
    let fake = Fake::default();
    *fake.hardware.lock().unwrap() = Some("abc".into());
    *fake.positions.lock().unwrap() = vec![(1, 0.75), (2, -1.0)];
    let st = Mutex::new(PairLive::default());
    pair_set_guid(&st, &fake, "abc", &mut |_| {});
    assert_eq!(st.lock().unwrap().axis_value(1), 0.75);
    assert_eq!(st.lock().unwrap().axis_value(2), -1.0);
    assert_eq!(st.lock().unwrap().axis_value(3), 0.0);
}

// ---- 03 S153, S156, S157 (to-do 211, VIEWER-COMPLAINT) ------------------------------------

fn running_fake_watching(vjoy: i64) -> (Fake, Mutex<PairLive>) {
    let fake = Fake::default();
    *fake.running.lock().unwrap() = true;
    *fake.hardware.lock().unwrap() = Some("stick".into());
    *fake.watched.lock().unwrap() = vec![("vjoykey".into(), vjoy)];
    let st = Mutex::new(PairLive::default());
    pair_set_guid(&st, &fake, "{stick}", &mut |_| {});
    (fake, st)
}

/// 03 S153: a press and release between two polls still reaches the chip. Old code: the
/// poll read only the held state, so a tap was never seen (and `vjoy_taps` didn't exist).
#[test]
fn a_quick_tap_between_two_polls_lights_its_button_for_one_poll() {
    let (fake, st) = running_fake_watching(2);
    *fake.taps.lock().unwrap() = vec![("button".into(), 30)];
    let mut notes = Vec::new();
    pair_poll_vjoy(&st, &fake, &mut |n| notes.push(n));
    assert_eq!(st.lock().unwrap().vjoy_button_value("vjoykey", 30), 1.0);
    assert!(notes.contains(&Note::Button));
    // The next poll has no tap: the chip goes dark (after the card's 100 ms hold).
    pair_poll_vjoy(&st, &fake, &mut |_| {});
    assert_eq!(st.lock().unwrap().vjoy_button_value("vjoykey", 30), 0.0);
}

/// 03 S156 with S153: a hat tap lights its vJoy hat without a direction; a held hat keeps its
/// own. Old code: the poll read no hats at all.
#[test]
fn the_poll_reads_each_vjoy_hats_direction_and_a_hat_tap() {
    let (fake, st) = running_fake_watching(3);
    *fake.hat_state.lock().unwrap() = vec![live_state::StateEntry {
        kind: "hat".into(),
        id: 1,
        value: 0.0,
        hat: (1, 1),
        present: true,
    }];
    let mut notes = Vec::new();
    pair_poll_vjoy(&st, &fake, &mut |n| notes.push(n));
    assert_eq!(
        st.lock().unwrap().vjoy_hat_direction("vjoykey", 1),
        hat_code(1, 1)
    );
    assert!(notes.contains(&Note::Hat));
    *fake.hat_state.lock().unwrap() = Vec::new();
    *fake.taps.lock().unwrap() = vec![("hat".into(), 2)];
    pair_poll_vjoy(&st, &fake, &mut |_| {});
    let live = st.lock().unwrap();
    assert_eq!(live.vjoy_hat_direction("vjoykey", 2), HAT_ON);
    assert_eq!(live.vjoy_hat_direction("vjoykey", 1), 0.0);
}

/// 03 S156: the hats row shows the stick hat's own direction. Old code kept only on / off.
#[test]
fn a_stick_hats_direction_is_kept_for_the_hats_row() {
    let (_fake, st) = running_fake_watching(1);
    let hat = |value| LiveEvent {
        device_key: "stick".into(),
        kind: EventKind::Hat,
        identifier: Some(1),
        value: None,
        pressed: None,
        hat: Some(value),
    };
    pair_on_event(&st, &hat(HatValue::Pair(Some((-1.0, 0.0)))), &mut |_| {});
    assert_eq!(st.lock().unwrap().hat_direction(1), hat_code(-1, 0));
    assert_eq!(
        st.lock().unwrap().hat_value(1),
        1.0,
        "hat_value keeps its on / off"
    );
    pair_on_event(&st, &hat(HatValue::Pair(Some((0.0, 0.0)))), &mut |_| {});
    assert_eq!(st.lock().unwrap().hat_direction(1), 0.0);
    pair_on_event(&st, &hat(HatValue::Pair(None)), &mut |_| {});
    assert_eq!(st.lock().unwrap().hat_direction(1), HAT_ON);
}

/// Every direction has its own code, and centre is 0.
#[test]
fn each_hat_direction_has_its_own_code() {
    let mut seen = std::collections::HashSet::new();
    for x in -1..=1 {
        for y in -1..=1 {
            let code = hat_code(x, y);
            if x == 0 && y == 0 {
                assert_eq!(code, 0.0);
            } else {
                assert!(code > 0.0 && code != HAT_ON);
                assert!(seen.insert(code as i64));
            }
        }
    }
}

/// 03 S156, S157: the axis model holds the axis rows (a stick's own axes, then a button that
/// sends to an axis) and then the hat rows; the new roles reach QML. Old code: no
/// `section` / `outKind` / `partner` / `dimmed` roles, rows sorted by input only.
#[test]
fn the_axis_model_orders_axes_then_buttons_on_axes_then_hats_with_their_roles() {
    let fake = Fake::default();
    let row = |section: &str, in_type, identifier, out_kind: &str, partner: &str| MappedRow {
        identifier,
        label: format!("{identifier}"),
        section: section.into(),
        in_type,
        out_kind: out_kind.into(),
        partner: partner.into(),
        ..MappedRow::default()
    };
    *fake.mapped.lock().unwrap() = vec![
        row("hat", 4, 1, "hat", "H1"),
        row("axis", 3, 7, "axis", "S2"),
        row("axis", 2, 2, "axis", "Y"),
        row("axis", 2, 1, "", "\u{2014}"),
    ];
    let mut list = MappedList::new(Kind::Axis);
    list.set_guid("{g}");
    list.set_device_name("Stick");
    let rows = list.read(&fake);
    let order: Vec<(String, i64)> = rows
        .iter()
        .map(|r| (r.section.clone(), r.identifier))
        .collect();
    assert_eq!(
        order,
        vec![
            ("axis".into(), 1),
            ("axis".into(), 2),
            ("axis".into(), 7),
            ("hat".into(), 1)
        ]
    );
    list.set(rows);
    let role = |name| role_id(&MAPPED_ROLES, name).unwrap();
    assert_eq!(list.data(2, role("partner")), Some(Cell::Text("S2".into())));
    assert_eq!(
        list.data(2, role("outKind")),
        Some(Cell::Text("axis".into()))
    );
    assert_eq!(list.data(2, role("inType")), Some(Cell::Int(3)));
    assert_eq!(
        list.data(3, role("section")),
        Some(Cell::Text("hat".into()))
    );
    assert_eq!(list.data(0, role("dimmed")), Some(Cell::Bool(false)));
    assert_eq!(list.data(0, role("otherVjoy")), Some(Cell::Bool(false)));
    assert_eq!(list.data(0, role("outVjoy")), Some(Cell::Int(0)));
}

/// 03 S158: a vJoy's reload fills the not-claimed rows from the backend by its vJoy number;
/// Claim runs the one claim step for that number and reads the list again. Fails on the old
/// code: `reload` never read `not_claimed` and there was no `claim_not_claimed` step.
#[test]
fn reload_fills_the_not_claimed_rows_and_claim_empties_them() {
    use gremlin_core::bound_unclaimed::Unclaimed;
    let fake = Fake::default();
    fake.resolve
        .lock()
        .unwrap()
        .insert("vJoy Device 2|G".into(), 2);
    *fake.unclaimed.lock().unwrap() = vec![Unclaimed {
        kind: gremlin_core::modules::Kind::Button,
        index: 5,
        sent_by: vec!["Stick button 1 (Default)".into()],
    }];
    let st = Mutex::new(claimed::ClaimedList::new(1));
    st.lock()
        .unwrap()
        .set_identity_for_test("G", "vJoy Device 2");
    let mut sink = |_n: claimed::Note| {};
    claimed::reload(&st, &fake, &mut sink);
    assert_eq!(st.lock().unwrap().not_claimed().len(), 1);
    assert_eq!(st.lock().unwrap().not_claimed()[0].label, "Button 5");
    assert!(claimed::claim_not_claimed(&st, &fake, &mut sink));
    assert_eq!(*fake.claim_calls.lock().unwrap(), vec![2]);
    assert!(st.lock().unwrap().not_claimed().is_empty());
}

/// A device that is no vJoy (number 0) has no not-claimed rows and Claim asks nobody.
#[test]
fn a_device_that_is_no_vjoy_has_no_not_claimed_rows() {
    let fake = Fake::default();
    let st = Mutex::new(claimed::ClaimedList::new(1));
    st.lock().unwrap().set_identity_for_test("G", "Stick");
    let mut sink = |_n: claimed::Note| {};
    claimed::reload(&st, &fake, &mut sink);
    assert!(st.lock().unwrap().not_claimed().is_empty());
    assert!(!claimed::claim_not_claimed(&st, &fake, &mut sink));
    assert!(fake.claim_calls.lock().unwrap().is_empty());
}
