// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page against saved answers of the old program's `LogicalLayoutModel`
//! (golden.json, saved answers, the pane's props trimmed by the user's answer 3 a): writer rows,
//! Assign Hardware, links and their Undo on the one list, the writers' axis settings, adding
//! inputs and the live tint, step by step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::input_type_value;
use crate::binding_pages::testkit::*;

mod race;
mod walk;

struct Fake {
    base: FakePage,
    sc: Value,
    follow: Rc<Cell<FollowState>>,
    log: Log,
}

fn guid_key(text: &str) -> String {
    text.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "")
        .to_lowercase()
}

impl Fake {
    fn new(sc: &Value, log: Log) -> Self {
        let mut base = FakePage::new(sc, log.clone());
        base.place = gremlin_core::profile_model::StepPlace::LogicalDevice;
        Self {
            base,
            sc: sc.clone(),
            follow: Rc::new(Cell::new(FollowState {
                input_highlighting: true,
                suspended: false,
                runtime_active: false,
            })),
            log,
        }
    }

    fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }

    fn source(&self, handle: usize) -> LinkSource {
        let l = &self.base.links[handle];
        LinkSource {
            handle,
            device_id: uuid_text(l["device_id"].as_str().unwrap()).unwrap(),
            kind: kind_by_name(l["kind"].as_str().unwrap()),
            id: match l["id"].as_array() {
                Some(a) => SrcId::Key(a[0].as_i64().unwrap(), a[1].as_bool().unwrap()),
                None => SrcId::Num(l["id"].as_i64().unwrap()),
            },
            mode: l["mode"].as_str().unwrap().into(),
            action_id: l["action_id"].as_str().unwrap().into(),
            axis_mode: l["axis_mode"].as_str().unwrap().into(),
            axis_scaling: l["scale"].as_f64().unwrap(),
            button_inverted: l["invert"].as_bool().unwrap(),
        }
    }
}

impl ProfileAccess for Fake {
    forward_profile!(base);
}

impl Page for Fake {
    forward_page!(base);
}

impl LogicalBackend for Fake {
    fn hooks(&self) -> Rc<dyn LogicalHooks> {
        Rc::new(FakeHooks {
            log: self.log.clone(),
            follow: self.follow.clone(),
        })
    }
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource> {
        (0..self.base.links.len())
            .filter(|i| {
                let l = &self.base.links[*i];
                kind_by_name(l["for_kind"].as_str().unwrap()) == kind
                    && l["for_id"].as_i64() == Some(id)
            })
            .map(|i| self.source(i))
            .collect()
    }
    fn link_record(&self, source: &LinkSource, op: &str) -> Value {
        let l = &self.base.links[source.handle];
        let scale = l["scale"].as_f64().unwrap();
        json!({
            "op": op,
            "guid": source.device_id,
            "src_type": input_type_value(source.kind),
            "src_id": match &source.id { SrcId::Num(n) => json!(n), SrcId::Key(s, e) => json!([s, e]) },
            "mode": source.mode,
            "logical_type": input_type_value(kind_by_name(l["for_kind"].as_str().unwrap())),
            "logical_id": l["for_id"],
            "axis_mode": l["axis_mode"],
            "scale": if scale == 0.0 { 1.0 } else { scale },
            "invert": l["invert"],
        })
    }
    fn device_name(&self, guid: &str) -> String {
        if guid == self.keyboard_guid() {
            return "Keyboard".into();
        }
        self.sc["devices"]
            .as_object()
            .and_then(|d| d.get(guid))
            .and_then(Value::as_str)
            .filter(|n| !n.is_empty())
            .unwrap_or("Device")
            .to_owned()
    }
    fn key_name(&self, scan: i64, extended: bool) -> Option<String> {
        self.sc["keys"].as_array()?.iter().find_map(|k| {
            (k["scan"].as_i64() == Some(scan) && k["ext"].as_bool() == Some(extended))
                .then(|| k["name"].as_str().unwrap().to_owned())
        })
    }
    fn action_exists(&self, id: &str) -> bool {
        self.base.links.iter().any(|l| l["action_id"] == id)
    }
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        let lower = pytext::lower(mode);
        if lower != "absolute" && lower != "relative" {
            return Err(self.base.gremlin("Invalid AxisMode in lookup"));
        }
        self.put(format!("action.axis_mode={lower}"));
        let at = self
            .base
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.base.links[at]["axis_mode"] = json!(lower);
        Ok(())
    }
    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.put(format!("action.axis_scaling={scale:?}"));
        let at = self
            .base
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.base.links[at]["scale"] = json!(scale);
    }
    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.put(format!(
            "action.button_inverted={}",
            if inverted { "True" } else { "False" }
        ));
        let at = self
            .base
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.base.links[at]["invert"] = json!(inverted);
    }
    fn create_many(
        &mut self,
        kind: InputType,
        count: i64,
        group: &str,
        user_name: &str,
    ) -> Res<()> {
        self.put(format!(
            "store.create_many({})",
            fmt(&[
                word(kind).map(str::to_owned),
                Some(count.to_string()),
                Some(group.to_owned()),
                Some(user_name.to_owned()),
            ])
        ));
        if count > 50 {
            return Err(self.base.gremlin("Too many"));
        }
        let Some(w) = word(kind) else {
            let name = match kind {
                InputType::Keyboard => "Keyboard",
                InputType::VirtualButton => "VirtualButton",
                _ => "Invalid",
            };
            return Err(PageError::NotFound(format!(
                "input type {name} ({})",
                input_type_value(kind)
            )));
        };
        let top = self
            .base
            .items
            .iter()
            .filter(|i| i["kind"] == w)
            .map(|i| i["id"].as_i64().unwrap())
            .max()
            .unwrap_or(0);
        for n in 0..count {
            let name = format!("{}{} {}", w[..1].to_uppercase(), &w[1..], top + 1 + n);
            self.base.items.push(json!({
                "kind": w, "id": top + 1 + n, "group": group, "system_name": name,
                "second_name": user_name, "label": "", "row_title": name, "choice_label": name,
            }));
            if !group.is_empty() && !self.base.groups.iter().any(|g| g == group) {
                self.base.groups.push(group.to_owned());
            }
        }
        Ok(())
    }
    fn assign_modules(&self) -> Vec<AssignModule> {
        self.sc["modules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                let claim = &m["claim"];
                let mut ids: Vec<(String, Vec<i64>)> = Vec::new();
                if let Some(o) = claim.get("ids").and_then(Value::as_object) {
                    for (k, v) in o {
                        let mut list: Vec<i64> = v
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|x| x.as_i64().unwrap())
                            .collect();
                        list.sort_unstable();
                        ids.push((k.clone(), list));
                    }
                }
                let mut friendly = Vec::new();
                if let Some(o) = claim.get("friendly").and_then(Value::as_object) {
                    for (k, v) in o {
                        let (kind, id) = k.split_once(':').unwrap();
                        friendly.push((
                            kind.to_owned(),
                            id.parse().unwrap(),
                            v.as_str().unwrap().to_owned(),
                        ));
                    }
                }
                AssignModule {
                    name: m["name"].as_str().unwrap().into(),
                    guid: m["guid"].as_str().unwrap().into(),
                    bus: m["bus"].as_str().unwrap().into(),
                    claim: Claim { ids, friendly },
                }
            })
            .collect()
    }
    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        self.sc["keys"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|k| KeyInfo {
                        scan_code: k["scan"].as_i64().unwrap(),
                        is_extended: k["ext"].as_bool().unwrap(),
                        name: k["name"].as_str().unwrap().into(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn osc_rows(&self) -> Vec<OscRow> {
        self.sc["osc"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|r| OscRow {
                        input_type: kind_by_name(r["kind"].as_str().unwrap()),
                        input_id: r["id"].as_i64().unwrap(),
                        label: r["label"].as_str().unwrap().into(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String> {
        match id {
            SrcId::Num(n) => Some(format!("uid-{}-{n}", word(kind).unwrap_or("?"))),
            SrcId::Key(..) => None,
        }
    }
    fn is_osc(&self, guid: &str) -> bool {
        guid_key(guid) == guid_key(self.sc["osc_guid"].as_str().unwrap())
    }
    fn keyboard_guid(&self) -> String {
        uuid_text(self.sc["keyboard_guid"].as_str().unwrap()).unwrap()
    }
}

struct FakeHooks {
    log: Log,
    follow: Rc<Cell<FollowState>>,
}

impl LogicalHooks for FakeHooks {
    fn logical_event(&self, event: &LogicalEvent) {
        self.log.borrow_mut().push(match event {
            LogicalEvent::StampChanged => "stampChanged".into(),
            LogicalEvent::FollowInput(k) => format!("followInput|{k}"),
            LogicalEvent::AxisTimerStarted => "timer:start".into(),
        });
    }
    fn follow_state(&self) -> FollowState {
        self.follow.get()
    }
}

type Model = ControlLayout<LogicalPage<Fake>>;

fn golden() -> Golden {
    Golden::new(
        include_str!("testdata/golden.json"),
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/binding_pages/logical_layout/testdata/golden.json"
        ),
    )
}

fn input_event(e: &Value, device: &str) -> InputEvent {
    InputEvent {
        same_device: guid_key(e["guid"].as_str().unwrap()) == guid_key(device),
        event_type: kind_by_name(e["type"].as_str().unwrap()),
        identifier: e["id"].as_i64().unwrap(),
        axis_value: e.get("value").and_then(Value::as_f64),
        is_pressed: e.get("pressed").and_then(Value::as_bool).unwrap_or(false),
        hat_centered: matches!(
            e.get("hat").and_then(Value::as_str),
            None | Some("none" | "center")
        ),
        synthetic: e.get("synthetic").and_then(Value::as_bool).unwrap_or(false),
    }
}

fn run_op(m: &mut Model, op: &Value) -> Res<Value> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    match name {
        "set_state" => {
            let st = &op["state"];
            let b = &mut m.page.b.base.state;
            if let Some(v) = st.get("locked").and_then(Value::as_bool) {
                b.locked = v;
            }
            Ok(Value::Null)
        }
        "set_follow" => {
            let st = &op["state"];
            let mut f = m.page.b.follow.get();
            if let Some(v) = st.get("on").and_then(Value::as_bool) {
                f.input_highlighting = v;
            }
            if let Some(v) = st.get("suspended").and_then(Value::as_bool) {
                f.suspended = v;
            }
            if let Some(v) = st.get("runtime").and_then(Value::as_bool) {
                f.runtime_active = v;
            }
            m.page.b.follow.set(f);
            Ok(Value::Null)
        }
        "event" => {
            let event = input_event(&op["event"], &m.page.device_guid());
            m.page.on_input(&event);
            Ok(Value::Null)
        }
        "reentrant" => {
            // An input event reaches the page inside its own write (the program's
            // logicalDeviceModified is emitted there); it is handled at once.
            let event = input_event(&op["event"], &m.page.device_guid());
            let handle = m.page.handle();
            *m.page.b.base.on_emit.borrow_mut() = Some(Box::new(move || handle.on_input(&event)));
            let result = run_op(m, &op["then"]);
            *m.page.b.base.on_emit.borrow_mut() = None;
            result
        }
        "timer_fired" => {
            m.page.axis_timer_fired();
            Ok(Value::Null)
        }
        "addMany" => m
            .add_many(&a(0), args[1].as_i64().unwrap(), &a(2), &a(3))
            .map(|()| Value::Null),
        "setAxisMode" => m.set_axis_mode(&a(0), &a(1)).map(|()| Value::Null),
        "setAxisScale" => {
            m.set_axis_scale(&a(0), args[1].as_f64().unwrap());
            Ok(Value::Null)
        }
        "setInverted" => {
            m.set_inverted(&a(0), args[1].as_bool().unwrap());
            Ok(Value::Null)
        }
        "hardware" => Ok(m.hardware(&a(0), &a(1))),
        "setLinks" => m
            .set_links(&a(0), &strs(&args[1]), args[2].as_bool().unwrap())
            .map(|()| Value::Null),
        "mode_renamed" => {
            m.on_mode_renamed(&a(0), &a(1));
            Ok(Value::Null)
        }
        "profile_changed" => {
            m.on_profile();
            Ok(Value::Null)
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
    let live: Vec<Value> = (-1..=m.page.live_len() as i64)
        .map(|i| json!([m.page.kind_at(i), m.page.value_at(i)]))
        .collect();
    json!({
        "canUndo": m.can_undo(), "canRedo": m.can_redo(), "lastChange": m.last_change(),
        "undone": m.undone(), "undoTip": m.undo_tip(), "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(), "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(), "groups": m.groups(), "mode": m.mode(),
        "selected": m.selected(), "keys": keys,
        "rowCount": m.row_count(), "stamp": m.page.stamp(), "live": live,
        "timer": m.page.axis_timer_active(),
    })
}

#[test]
fn the_logical_page_matches_the_saved_answers_step_by_step() {
    let mut g = golden();
    let mut steps_run = 0;
    for (si, sc) in g.scenarios().iter().enumerate() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(LogicalPage::new(Fake::new(&sc["setup"], log.clone())));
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
        steps_run > 100,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn helpers() {
    assert_eq!(control_key("g", "key", 28, 1), "g|key|28|1");
    assert_eq!(
        uuid_text("{ABCDEF00-0000-0000-0000-000000000001}").as_deref(),
        Some("abcdef00-0000-0000-0000-000000000001")
    );
    assert_eq!(uuid_text("not-a-uuid"), None);
    assert_eq!(capitalize("vIRTUAL"), "Virtual");
}

/// The set_links scenario's setup (golden.json): its Logical Device has no Button 77.
fn set_links_page() -> Model {
    let all: Value = serde_json::from_str(include_str!("testdata/golden.json")).unwrap();
    let sc = all["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "set_links")
        .unwrap();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let mut m = ControlLayout::new(LogicalPage::new(Fake::new(&sc["setup"], log)));
    m.rebuild();
    m
}

/// Assign Hardware to a control that is not on the page: a link that is made is one Undo step
/// with the control's name; one that changes nothing pushes no step. Fails on f4bceb0e3: the
/// step had an empty name ("Undo ", "Last change: ").
#[test]
fn assign_hardware_to_a_control_not_on_the_page_names_its_step() {
    let mut m = set_links_page();
    assert!(m.item_for("parent:button:77").is_none());
    let pushed = m.page.b.base.undo.pushed;
    let nothing = ["bad".to_owned()];
    m.set_links("parent:button:77", &nothing, true).unwrap();
    assert_eq!(
        m.page.b.base.undo.pushed, pushed,
        "nothing changed: no step"
    );
    let key = ["11111111-1111-1111-1111-111111111111|button|1|0".to_owned()];
    m.set_links("parent:button:77", &key, true).unwrap();
    assert_eq!(
        m.page.b.base.undo.pushed,
        pushed + 1,
        "the link is one step"
    );
    assert_eq!(m.undo_tip(), "Undo Assign Hardware to Button 77");
    assert_eq!(m.last_change(), "Last change: Assign Hardware to Button 77");
    m.undo().unwrap();
    assert_eq!(m.undone(), "Undone: Assign Hardware to Button 77");
    assert_eq!(m.redo_tip(), "Redo Assign Hardware to Button 77");
}
