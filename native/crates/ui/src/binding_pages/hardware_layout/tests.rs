// SPDX-License-Identifier: GPL-3.0-only

//! The Device Bindings page against saved answers of the old program's `HardwareLayoutModel` and its store
//! (golden.json, saved answers, trimmed of the action pane by the user's answer 3 a): the device
//! and its claimed inputs, the layout, the Type and Output filters, Delete actions…, the
//! announcements, step by step.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::keyboard_layout::KeyLayout;
use crate::binding_pages::testkit::strs;
use crate::binding_pages::testkit::{event_line, run_engine_op, FakePage, Golden, Log};

mod walk;

const DEV: &str = "11111111-1111-1111-1111-111111111111";

struct HFake {
    base: FakePage,
    sc: Value,
    pending_layout: Option<KeyLayout>,
    pending_names: Option<Vec<(String, String)>>,
    log: Log,
}

fn read_layout(v: &Value) -> KeyLayout {
    KeyLayout {
        groups: strs(&v["groups"]),
        order: strs(&v["order"]),
        group_of: v["group_of"]
            .as_object()
            .map(|o| {
                o.iter()
                    .map(|(k, n)| (k.clone(), n.as_str().unwrap().to_owned()))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

impl HFake {
    fn new(sc: &Value, log: Log) -> Self {
        let mut fake_sc = sc.clone();
        fake_sc["guid"] = json!(DEV);
        Self {
            base: FakePage::new(&fake_sc, log.clone()),
            sc: sc.clone(),
            pending_layout: None,
            pending_names: None,
            log,
        }
    }
    fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }
}

impl HardwareEnv for HFake {
    fn device_info(&self, guid: &str) -> Option<DeviceInfo> {
        let d = self.sc["devices"].get(guid)?;
        Some(DeviceInfo {
            axis_indices: d["axes"]
                .as_array()?
                .iter()
                .map(|x| x.as_i64().unwrap())
                .collect(),
            axis_count: d["axis_count"].as_i64()?,
            button_count: d["button_count"].as_i64()?,
            hat_count: d["hat_count"].as_i64()?,
        })
    }
    fn device_uuid(&self, _guid: &str) -> Option<String> {
        None
    }
    fn claim(&self, _guid: &str, device_name: &str) -> Claim {
        // By id only (no name): the old program looks for a folder holding the id, and there is none.
        if device_name.is_empty() {
            return Claim::default();
        }
        let doc = &self.sc["doc"];
        let mut ids: Vec<(String, Vec<i64>)> = Vec::new();
        if let Some(o) = doc["ids"].as_object() {
            for (k, v) in o {
                let mut l: Vec<i64> = v
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_i64().unwrap())
                    .collect();
                l.sort_unstable();
                ids.push((k.clone(), l));
            }
        }
        let mut friendly = Vec::new();
        if let Some(o) = doc["friendly"].as_object() {
            for (k, v) in o {
                let (kind, id) = k.split_once(':').unwrap();
                friendly.push((
                    kind.to_owned(),
                    id.parse().unwrap(),
                    v.as_str().unwrap().to_owned(),
                ));
            }
        }
        Claim { ids, friendly }
    }
    fn mapping_name(&self, _guid: &str, kind: &str, hid: i64) -> Option<String> {
        self.sc["mapping"]
            .get(format!("{kind}:{hid}"))?
            .as_str()
            .map(str::to_owned)
    }
    fn plain_name(&self, kind: &str, hid: i64) -> String {
        let mut c = kind.chars();
        let cap = c.next().unwrap().to_uppercase().collect::<String>() + c.as_str();
        format!("{cap} {hid}")
    }
    fn layout_for(&self, _guid: &str, _device_name: &str) -> KeyLayout {
        self.pending_layout
            .clone()
            .unwrap_or_else(|| read_layout(&self.sc["layout"]))
    }
    fn pending_names(&self, _guid: &str) -> Option<Vec<(String, String)>> {
        self.pending_names.clone()
    }
    fn set_pending(
        &mut self,
        guid: &str,
        layout: &KeyLayout,
        names: &[(String, String)],
        device_name: &str,
    ) {
        self.pending_layout = Some(layout.clone());
        self.pending_names = Some(names.to_vec());
        let pairs =
            |p: &[(String, String)]| Value::Array(p.iter().map(|(k, v)| json!([k, v])).collect());
        let doc = json!({
            "groups": layout.groups, "order": layout.order,
            "group_of": pairs(&layout.group_of), "names": pairs(names),
        });
        self.put(format!("set_pending({guid},{device_name},{doc})"));
    }
}

impl ProfileAccess for HFake {
    forward_profile!(base);
}

impl HardwareBackend for HFake {
    fn event(&self, event: &Event) {
        self.put(event_line(event));
    }
    fn hardware_event(&self, event: &HardwareEvent) {
        self.put(match event {
            HardwareEvent::FiltersChanged => "filtersChanged".into(),
            HardwareEvent::DeviceChanged => "deviceChanged".into(),
            HardwareEvent::InputItemChanged(i) => format!("inputItemChanged|{i}"),
        });
    }
    fn item_note(&self, real: Option<&InputKey>, indices: Option<&[usize]>) -> String {
        let Some(at) = real.and_then(|k| self.base.input_pos(k)) else {
            return String::new();
        };
        let mut notes: Vec<String> = Vec::new();
        for (i, b) in self.base.inputs[at].seqs.iter().enumerate() {
            if indices.is_some_and(|ix| !ix.contains(&i)) {
                continue;
            }
            if let Some(n) = b
                .get("note")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
            {
                if !notes.iter().any(|x| x == n) {
                    notes.push(n.to_owned());
                }
            }
        }
        notes.join(", ")
    }
    fn sequence_leaves(&self, real: &InputKey, index: usize) -> Vec<Leaf> {
        let Some(at) = self.base.input_pos(real) else {
            return Vec::new();
        };
        self.base.inputs[at].seqs[index]["leaves"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|l| {
                        (
                            l[0].as_str().unwrap().into(),
                            l[1].as_str().unwrap().into(),
                            l[2].as_str().unwrap().into(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn type_filter_names(&self) -> Vec<String> {
        [
            "All types",
            "Map to vJoy",
            "Map to Keyboard",
            "Map to Mouse",
            "Map to Xbox",
            "Macro",
            "Change Mode",
            "Other",
        ]
        .map(String::from)
        .to_vec()
    }
}

type Model = ControlLayout<HardwarePage<HFake>>;

fn golden() -> Golden {
    Golden::new(
        include_str!("testdata/golden.json"),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/binding_pages/hardware_layout/testdata/golden.json"
        ),
    )
}

fn run_op(m: &mut Model, op: &Value) -> Res<Value> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    let unit = Ok(Value::Null);
    match name {
        "setDevice" => {
            m.set_device(&a(0), &a(1));
            unit
        }
        "setActionFilters" => {
            m.set_action_filters(&a(0), &a(1));
            unit
        }
        "reload" => {
            m.reload();
            unit
        }
        "pending" => {
            m.on_pending(&a(0), &a(1));
            unit
        }
        "pending_external" => {
            m.page.b.pending_layout = Some(read_layout(&op["layout"]));
            m.page.b.pending_names = op["names"].as_object().map(|o| {
                o.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                    .collect()
            });
            m.on_pending("replaced", &a(0));
            unit
        }
        "writing_pending" => {
            m.page.store.writing = true;
            m.on_pending("replaced", "");
            m.page.store.writing = false;
            unit
        }
        "devices_changed" => {
            m.on_devices_changed();
            unit
        }
        "input_changed" => {
            m.on_input_changed();
            unit
        }
        "cant_send" => {
            m.on_cant_send();
            unit
        }
        "canDelete" => Ok(json!(m.can_delete(&a(0)))),
        "deleteActions" => m.delete_actions(&a(0)).map(|v| json!(v)),
        "keyForDeviceIndex" => Ok(json!(m.key_for_device_index(args[0].as_i64().unwrap()))),
        "set_state" => {
            if let Some(v) = op["state"].get("locked").and_then(Value::as_bool) {
                m.page.b.base.state.locked = v;
            }
            unit
        }
        "mode_deleted" => {
            m.on_mode_deleted(&a(0));
            unit
        }
        "mode_renamed" => {
            m.on_mode_renamed(&a(0), &a(1));
            unit
        }
        other => run_engine_op(m, other, &args).unwrap_or_else(|| panic!("unknown op {other}")),
    }
}

fn row_json(m: &Model, row: &Row) -> Value {
    let mut map = serde_json::Map::new();
    for name in m.role_names() {
        if let Some(v) = row.get(&name) {
            map.insert(name, v);
        }
    }
    Value::Object(map)
}

fn props(m: &Model) -> Value {
    let keys: Vec<String> = (-1..=m.row_count() as i64).map(|i| m.key_at(i)).collect();
    json!({
        "canUndo": m.can_undo(), "canRedo": m.can_redo(), "lastChange": m.last_change(),
        "undone": m.undone(), "undoTip": m.undo_tip(), "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(), "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(), "groups": m.groups(), "mode": m.mode(),
        "selected": m.selected(), "keys": keys,
        "rowCount": m.row_count(),
        "actionType": m.page.action_type(), "destChoices": m.page.dest_choices(),
        "typeFilterKeys": TYPE_FILTERS.map(|(k, _)| k).to_vec(),
        "typeFilterNames": m.page.b.type_filter_names(),
        "guid": m.page.store.guid, "deviceName": m.page.store.device_name,
    })
}

#[test]
fn matches_the_python_device_bindings_page_step_by_step() {
    let mut g = golden();
    let mut steps_run = 0;
    for (si, sc) in g.scenarios().iter().enumerate() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&sc["setup"], log.clone())));
        m.rebuild();
        log.borrow_mut().clear();
        let mut last = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
        for (n, step) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} {}", step["op"]);
            log.borrow_mut().clear();
            let result = run_op(&mut m, &step["op"]);
            g.result(&at, si, n, &result);
            let events: Vec<String> = log.borrow().clone();
            g.events(&at, si, n, &events);
            log.borrow_mut().clear();
            g.field(&at, si, n, "props", props(&m));
            log.borrow_mut().clear();
            let rows = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
            g.rows(&at, si, n, &rows, &last);
            last = rows;
            steps_run += 1;
        }
    }
    g.finish();
    assert!(
        steps_run > 90,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn device_index_and_texts() {
    let d = DeviceInfo {
        axis_indices: vec![1, 2, 4],
        axis_count: 3,
        button_count: 6,
        hat_count: 1,
    };
    assert_eq!(device_index(&d, "axis", 4), 2);
    assert_eq!(device_index(&d, "axis", 3), -1);
    assert_eq!(device_index(&d, "button", 1), 3);
    assert_eq!(device_index(&d, "button", 7), -1);
    assert_eq!(device_index(&d, "hat", 1), 9);
    assert_eq!(device_index(&d, "hat", 2), -1);
    assert_eq!(input_key("button", 5), "button:5");
}

/// 05 S37, S127 and the user's answer 8 a): switching the device keeps the one Undo list, and
/// Undo of a layout step made on another device puts that device's own held layout back while
/// the shown device stays. Fails on today's code: `setDevice` dropped every step, and a restore
/// of another device's layout did nothing.
#[test]
fn switching_device_keeps_the_list() {
    let setup = golden().data["scenarios"][1]["setup"].clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&setup, log.clone())));
    m.set_device(DEV, "Stick A");
    m.add_group("Grip").unwrap();
    assert!(m.can_undo());
    let other = "22222222-2222-2222-2222-222222222222";
    m.set_device(other, "Stick B");
    assert!(m.can_undo(), "the device switch kept the step");
    assert_eq!(m.undo_tip(), "Undo New Group Grip");
    log.borrow_mut().clear();
    m.undo().unwrap();
    let lines: Vec<String> = log.borrow().clone();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with(&format!("set_pending({DEV},Stick A,"))),
        "Stick A's own held layout was written: {lines:?}"
    );
    assert_eq!(m.page.store.guid, other, "the shown device stayed");
    let held = m.page.b.pending_layout.clone().unwrap();
    assert!(!held.groups.contains(&"Grip".to_owned()), "{held:?}");
}
