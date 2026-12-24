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
use crate::binding_pages::testkit::{
    event_line, run_engine_op, FakePage, Golden, Log, PendingNames,
};

mod walk;

const DEV: &str = "11111111-1111-1111-1111-111111111111";

struct HFake {
    base: FakePage,
    sc: Value,
    /// The held layout and names (shared with the fake backend's restore, B1).
    pending_layout: Rc<RefCell<Option<KeyLayout>>>,
    pending_names: PendingNames,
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

/// The line `set_pending` logs.
fn pending_line(
    guid: &str,
    device_name: &str,
    layout: &KeyLayout,
    names: &[(String, String)],
) -> String {
    let pairs =
        |p: &[(String, String)]| Value::Array(p.iter().map(|(k, v)| json!([k, v])).collect());
    let doc = json!({
        "groups": layout.groups, "order": layout.order,
        "group_of": pairs(&layout.group_of), "names": pairs(names),
    });
    format!("set_pending({guid},{device_name},{doc})")
}

impl HFake {
    fn new(sc: &Value, log: Log) -> Self {
        let mut fake_sc = sc.clone();
        fake_sc["guid"] = json!(DEV);
        let base = FakePage::new(&fake_sc, log.clone());
        let pending_layout: Rc<RefCell<Option<KeyLayout>>> = Rc::default();
        let pending_names: PendingNames = Rc::default();
        // The backend's once-registered restore (B1): the step's device's held layout.
        let (layout, names, lines) = (pending_layout.clone(), pending_names.clone(), log.clone());
        *base.restore_hook.borrow_mut() = Some(Box::new(move |memo: &Value| {
            if let Some(w) = held_of_memento(memo) {
                lines
                    .borrow_mut()
                    .push(pending_line(&w.guid, &w.device_name, &w.layout, &w.names));
                *layout.borrow_mut() = Some(w.layout);
                *names.borrow_mut() = Some(w.names);
            }
        }));
        Self {
            base,
            sc: sc.clone(),
            pending_layout,
            pending_names,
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
    fn has_module(&self, _guid: &str, device_name: &str) -> bool {
        // The file `claim` reads: found by its name, as there.
        !device_name.is_empty() && self.sc.get("doc").is_some()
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
            .borrow()
            .clone()
            .unwrap_or_else(|| read_layout(&self.sc["layout"]))
    }
    fn pending_names(&self, _guid: &str) -> Option<Vec<(String, String)>> {
        self.pending_names.borrow().clone()
    }
    fn set_pending(
        &mut self,
        guid: &str,
        layout: &KeyLayout,
        names: &[(String, String)],
        device_name: &str,
    ) {
        *self.pending_layout.borrow_mut() = Some(layout.clone());
        *self.pending_names.borrow_mut() = Some(names.to_vec());
        self.put(pending_line(guid, device_name, layout, names));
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
            *m.page.b.pending_layout.borrow_mut() = Some(read_layout(&op["layout"]));
            *m.page.b.pending_names.borrow_mut() = op["names"].as_object().map(|o| {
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
            // The profile model deletes the mode first; the page only hears the notice.
            m.page.b.base.delete_mode(&a(0));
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
fn the_device_bindings_page_matches_the_saved_answers_step_by_step() {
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
        steps_run > 110,
        "the golden file holds the steps ({steps_run})"
    );
}

/// F1 probe (job 69 checkpoint C, the lead's call): in the recorded run
/// delete_actions_pane_and_announce, step 16 deletes the mode Default; the steps of the one Undo
/// list whose parts named it go (16 S91: "a step left with no part goes"), so the Undo at steps
/// 20 and 21 must not put "Delete actions of Fire" / "... of Trigger" back into the deleted mode.
/// Fails today (the fix goes to the Undo writer, at the one list's prune).
#[test]
fn a_deleted_mode_s_undo_steps_do_not_play_back_into_it() {
    let g = golden();
    let sc = g
        .scenarios()
        .into_iter()
        .find(|s| s["name"] == "delete_actions_pane_and_announce")
        .expect("the recorded run");
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&sc["setup"], log.clone())));
    m.rebuild();
    let steps = sc["steps"].as_array().unwrap();
    assert_eq!(
        steps[16]["op"],
        serde_json::json!({"op": "mode_deleted", "args": ["Default"]})
    );
    for (n, step) in steps.iter().enumerate().take(22) {
        let _ = run_op(&mut m, &step["op"]);
        if n == 20 || n == 21 {
            let undone = props(&m)["undone"].as_str().unwrap_or_default().to_owned();
            assert!(!undone.contains("Delete actions of"), "step {n}: {undone}");
        }
    }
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
    let held = m.page.b.pending_layout.borrow().clone().unwrap();
    assert!(!held.groups.contains(&"Grip".to_owned()), "{held:?}");
}

/// B1 (16 S88, 8 a): a layout step undone while its page is unloaded (another tab shown) is
/// not lost. The place's backend writes it into the device's held layout, and the page reads it
/// when it loads again; a Redo on the new page brings the change back. Fails on today's code:
/// the restore was the old page's mailbox, which nothing read once that page was gone.
#[test]
fn an_undo_after_the_page_unloaded_is_read_when_it_loads() {
    let setup = golden().data["scenarios"][1]["setup"].clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&setup, log)));
    m.set_device(DEV, "Stick A");
    m.add_group("Grip").unwrap();
    assert!(m.page.group_names().contains(&"Grip".to_owned()));
    // The tab closes: the page goes, its backend (the open profile's) stays.
    let ControlLayout { page, .. } = m;
    let HardwarePage { mut b, .. } = page;
    // Ctrl+Z in the Binding Flow Editor while the page is gone.
    b.base.undo().unwrap();
    // The tab opens again: a new page over the same backend.
    let mut again = ControlLayout::new(HardwarePage::new(b));
    again.set_device(DEV, "Stick A");
    assert!(
        !again.page.group_names().contains(&"Grip".to_owned()),
        "the Undo made while the page was gone shows"
    );
    assert_eq!(again.redo_tip(), "Redo New Group Grip");
    again.redo().unwrap();
    assert!(again.page.group_names().contains(&"Grip".to_owned()));
}

/// S1, 06 S83 and 8 a): a Discard of one device's held layout forgets that device's page steps
/// and keeps the other devices', whichever device is shown. Fails on today's code: a Discard of
/// a device that is not shown forgot nothing, and one of the shown device forgot every device's.
#[test]
fn a_discard_forgets_only_that_devices_steps() {
    let setup = golden().data["scenarios"][1]["setup"].clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&setup, log)));
    m.set_device(DEV, "Stick A");
    m.add_group("Grip").unwrap();
    let other = "22222222-2222-2222-2222-222222222222";
    m.set_device(other, "Stick B");
    m.add_group("Throttle").unwrap();
    assert_eq!(m.page.b.base.undo.undo.len(), 2);
    // Stick A's held layout is discarded while Stick B is shown.
    m.on_pending("discarded", &DEV.to_uppercase());
    let left: Vec<String> = m
        .page
        .b
        .base
        .undo
        .undo
        .iter()
        .map(|s| s.label.clone())
        .collect();
    assert_eq!(left, ["New Group Throttle"], "only Stick A's step went");
}

/// A deleted mode takes the Undo steps that name it (16 S91): two "Delete actions of …" steps
/// in Default, then Default is deleted; Undo has nothing to take back and plays nothing into
/// the deleted mode. Fails on f4bceb0e3: the fake's list kept both steps, and #20/#21 of
/// golden.json's delete_actions_pane_and_announce played them back (c-regen-pages-check F1).
#[test]
fn a_deleted_mode_takes_its_undo_steps_with_it() {
    let setup = golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "delete_actions_pane_and_announce")
        .unwrap()["setup"]
        .clone();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&setup, log)));
    m.rebuild();
    let op = |text: &str| -> Value { serde_json::from_str(text).unwrap() };
    run_op(
        &mut m,
        &op(&format!(
            r#"{{"op":"setDevice","args":["{DEV}","Stick A"]}}"#
        )),
    )
    .unwrap();
    assert!(m.delete_actions("parent:button:2").unwrap());
    assert!(m.delete_actions("parent:button:1").unwrap());
    m.undo().unwrap();
    assert!(m.can_undo() && m.can_redo());
    run_op(&mut m, &op(r#"{"op":"mode_deleted","args":["Default"]}"#)).unwrap();
    assert!(!m.can_undo() && !m.can_redo(), "{:?}", m.undo_tip());
    assert_eq!(
        (m.undo_tip(), m.redo_tip(), m.undone()),
        (String::new(), String::new(), String::new())
    );
    let modes = |m: &Model| {
        m.page
            .b
            .base
            .inputs
            .iter()
            .map(|i| i.mode.clone())
            .collect::<Vec<_>>()
    };
    let before = modes(&m);
    m.undo().unwrap();
    m.redo().unwrap();
    assert_eq!(modes(&m), before);
    assert!(!before.iter().any(|mode| mode == "Default"), "{before:?}");
}

// -- no device shown (the lead, checkpoint C, D1 follow-up) -----------------------------------

/// The null id the main window shows on Device Bindings when Home has no card.
const NULL_DEVICE: &str = "00000000-0000-0000-0000-000000000000";
const PLUG_IN: &str = "Plug in a device to change its layout.";

fn edits_setup() -> Value {
    golden().data["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "edits_and_undo")
        .unwrap()["setup"]
        .clone()
}

/// While the page shows no known device, a layout edit is refused at the page model: it makes
/// no Undo step and holds no layout. Fails before: New Group made a step and held a layout for
/// the null device (a Save then dropped it: "its module file is gone").
#[test]
fn a_layout_edit_with_no_device_makes_no_step_and_holds_no_layout() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&edits_setup(), log.clone())));
    m.set_device(NULL_DEVICE, "");
    let groups = m.page.group_names();
    let refused = |r: Result<(), PageError>| match r {
        Err(PageError::Refused(text)) => text == PLUG_IN,
        _ => false,
    };
    assert!(refused(m.add_group("Panel")), "New Group");
    assert!(refused(m.sort_by_name()), "sort");
    assert!(refused(m.sort_group_names()), "sort the groups");
    if let Some(first) = groups.first().cloned() {
        // Rename Group shows its refusal as a notification, as it does any refused name.
        m.rename_group(&first, "Mine").unwrap();
        let told = format!("notify|Rename Group|{PLUG_IN}");
        assert!(log.borrow().contains(&told), "rename a group");
        assert!(refused(m.move_group_down(&first)), "move a group");
    }
    assert!(!m.can_undo(), "no Undo step");
    assert!(m.page.b.pending_layout.borrow().is_none(), "no layout held");
    assert_eq!(m.page.group_names(), groups);
    // The page's device shown: the same edit is one step and holds the layout.
    m.set_device(DEV, "Stick A");
    m.add_group("Panel").unwrap();
    assert!(m.can_undo());
    assert!(m.page.b.pending_layout.borrow().is_some());
}

/// A Qt sink that keeps nothing (the driver's signals are not what this test reads).
struct Quiet;

impl crate::binding_pages::qt_base::QtSink for Quiet {
    fn begin_insert_rows(&mut self, _: usize, _: usize) {}
    fn end_insert_rows(&mut self) {}
    fn begin_remove_rows(&mut self, _: usize, _: usize) {}
    fn end_remove_rows(&mut self) {}
    fn data_changed(&mut self, _: usize, _: usize) {}
    fn begin_reset(&mut self) {}
    fn end_reset(&mut self) {}
    fn signal(&mut self, _: crate::binding_pages::qt_base::BaseSignal) {}
    fn page_signal(&mut self, _: &str) {}
    fn notify(&mut self, _: &str, _: &str) {}
}

/// The control API's page calls reach the page model through the same slots as the rows'
/// menus (`bindings.group.add` runs `addGroup`, the order actions run the sorts), so the same
/// gate refuses them, and the page says why with the same sentence (what the greyed controls
/// and the API's refusal show).
#[test]
fn the_control_api_s_page_calls_are_refused_with_the_same_sentence() {
    use crate::binding_pages::qt_base::{BaseCall, Driver, EventQueue, LayoutDriver};
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&edits_setup(), log)));
    m.set_device(NULL_DEVICE, "");
    let d = Driver::new(m, EventQueue::new());
    let mut sink = Quiet;
    for call in [
        BaseCall::AddGroup("Panel".into()),
        BaseCall::SortByName,
        BaseCall::SortBySystem,
        BaseCall::SortGroupNames,
        BaseCall::MoveSelected("Panel".into()),
    ] {
        d.call(call, &mut sink);
    }
    let (can_undo, held, why) = d
        .read(|e| {
            (
                e.can_undo(),
                e.page.b.pending_layout.borrow().is_some(),
                e.layout_off_reason(),
            )
        })
        .unwrap();
    assert!(!can_undo && !held);
    assert_eq!(why, PLUG_IN);
    // With a device shown, nothing is greyed.
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&edits_setup(), log)));
    m.set_device(DEV, "Stick A");
    assert_eq!(m.layout_off_reason(), "");
}

/// Fails on 3077d2ab6: `before_rebuild` (the Output choices' `leaves_of`) ran before the "Build the
/// Device Bindings rows" step began, so the figure left out what it costs. Now the step runs
/// around it.
#[test]
fn the_rows_step_covers_the_output_choices_leaves() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&edits_setup(), log)));
    m.set_device(DEV, "Stick A");
    m.page.b.base.leaves_of_in_rows_step.borrow_mut().clear();
    m.rebuild();
    let inside = m.page.b.base.leaves_of_in_rows_step.borrow().clone();
    assert_eq!(inside, vec![true], "the one leaves_of runs inside the step");
    assert!(
        !gremlin_core::trace_response::is_open("list.bindings_rows"),
        "the step ends with the build"
    );
}

/// Does not compile on the old code (the fake has no `leaves_of` counter there; before ROWS-PERF
/// `before_rebuild` asked `leaves` once per row): the Output choices of a build come from ONE
/// `leaves_of` call for every row, so the real profile walks its connections once, not once
/// per row.
#[test]
fn a_build_asks_the_output_choices_in_one_leaves_call() {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(HardwarePage::new(HFake::new(&edits_setup(), log)));
    m.set_device(DEV, "Stick A");
    assert!(
        m.page.store.ordered().len() >= 2,
        "the scenario has several rows"
    );
    m.page.b.base.leaves_of_calls.set(0);
    m.rebuild();
    assert_eq!(
        m.page.b.base.leaves_of_calls.get(),
        1,
        "one ask for every row's leaves"
    );
    m.rebuild();
    assert_eq!(
        m.page.b.base.leaves_of_calls.get(),
        2,
        "the next build asks afresh"
    );
}
