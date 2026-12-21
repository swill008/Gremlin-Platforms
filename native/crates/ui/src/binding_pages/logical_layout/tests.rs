// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page against saved answers of the old Python `LogicalLayoutModel` (golden.json, saved answers, kept by hand): writer rows, Assign Hardware, links and their Undo, the writers'
//! axis settings, adding inputs and the live tint, step by step.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::{input_type_value, Event as CEvent, USER_ROLE};
use crate::binding_pages::testkit::*;

mod race;
mod walk;

struct Fake {
    base: FakePage,
    sc: Value,
    links: Vec<Value>,
    next_action: i64,
    follow: Rc<Cell<FollowState>>,
    log: Log,
}

/// Python's `json.dumps(sort_keys=True, separators=(",", ":"))`.
fn canon(v: &Value) -> String {
    fn sorted(v: &Value) -> Value {
        match v {
            Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.sort();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), sorted(&m[k])))
                        .collect(),
                )
            }
            Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
            other => other.clone(),
        }
    }
    sorted(v).to_string()
}

fn guid_key(text: &str) -> String {
    text.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "")
        .to_lowercase()
}

fn kind_by_name(name: &str) -> InputType {
    match name {
        "key" => InputType::Keyboard,
        other => kind_of(other),
    }
}

fn name_of_value(v: i64) -> &'static str {
    match v {
        1 => "key",
        2 => "axis",
        3 => "button",
        _ => "hat",
    }
}

impl Fake {
    fn new(sc: &Value, log: Log) -> Self {
        Self {
            base: FakePage::new(sc, log.clone()),
            sc: sc.clone(),
            links: sc["links"].as_array().cloned().unwrap_or_default(),
            next_action: 100,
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
        let l = &self.links[handle];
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

    fn matches(&self, link: &Value, record: &Value) -> bool {
        uuid_text(link["device_id"].as_str().unwrap())
            == uuid_text(record["guid"].as_str().unwrap())
            && input_type_value(kind_by_name(link["kind"].as_str().unwrap()))
                == record["src_type"].as_i64().unwrap()
            && link["id"] == record["src_id"]
            && link["mode"] == record["mode"]
            && input_type_value(kind_by_name(link["for_kind"].as_str().unwrap()))
                == record["logical_type"].as_i64().unwrap()
            && link["for_id"] == record["logical_id"]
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
        (0..self.links.len())
            .filter(|i| {
                let l = &self.links[*i];
                kind_by_name(l["for_kind"].as_str().unwrap()) == kind
                    && l["for_id"].as_i64() == Some(id)
            })
            .map(|i| self.source(i))
            .collect()
    }
    fn link_record(&self, source: &LinkSource, op: &str) -> Value {
        let l = &self.links[source.handle];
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
    fn add_link(&mut self, record: &Value) -> bool {
        self.put(format!("add_link({})", canon(record)));
        let guid = record["guid"].as_str().unwrap();
        if self.sc["add_fails"]
            .as_array()
            .is_some_and(|f| f.iter().any(|g| g.as_str() == Some(guid)))
        {
            return false;
        }
        self.next_action += 1;
        self.links.push(json!({
            "for_kind": name_of_value(record["logical_type"].as_i64().unwrap()),
            "for_id": record["logical_id"],
            "device_id": uuid_text(guid).unwrap(),
            "kind": name_of_value(record["src_type"].as_i64().unwrap()),
            "id": record["src_id"],
            "mode": record["mode"],
            "action_id": format!("new-{}", self.next_action),
            "axis_mode": record.get("axis_mode").cloned().unwrap_or(json!("absolute")),
            "scale": record.get("scale").cloned().unwrap_or(json!(1.0)),
            "invert": record.get("invert").cloned().unwrap_or(json!(false)),
        }));
        true
    }
    fn remove_link(&mut self, record: &Value) -> bool {
        self.put(format!("remove_link({})", canon(record)));
        match self.links.iter().position(|l| self.matches(l, record)) {
            Some(at) => {
                self.links.remove(at);
                true
            }
            None => false,
        }
    }
    fn detach_links(&mut self, kind: InputType, id: i64) -> Vec<Value> {
        self.put(format!(
            "detach_links({})",
            fmt(&[word(kind).map(str::to_owned), Some(id.to_string())])
        ));
        let mut records = Vec::new();
        for source in self.links_for(kind, id) {
            records.push(self.link_record(&source, "remove"));
        }
        let doomed: Vec<String> = self
            .links_for(kind, id)
            .into_iter()
            .map(|s| s.action_id)
            .collect();
        self.links
            .retain(|l| !doomed.contains(&l["action_id"].as_str().unwrap().to_owned()));
        records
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
        self.links.iter().any(|l| l["action_id"] == id)
    }
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        let lower = pytext::lower(mode);
        if lower != "absolute" && lower != "relative" {
            return Err(self.base.gremlin("Invalid AxisMode in lookup"));
        }
        self.put(format!("action.axis_mode={lower}"));
        let at = self
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.links[at]["axis_mode"] = json!(lower);
        Ok(())
    }
    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.put(format!("action.axis_scaling={scale:?}"));
        let at = self
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.links[at]["scale"] = json!(scale);
    }
    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.put(format!(
            "action.button_inverted={}",
            if inverted { "True" } else { "False" }
        ));
        let at = self
            .links
            .iter()
            .position(|l| l["action_id"] == id)
            .unwrap();
        self.links[at]["invert"] = json!(inverted);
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
            return Err(Raise::new(
                "KeyError",
                &format!("<InputType.{name}: {}>", input_type_value(kind)),
            ));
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

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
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
        "selected": m.selected(), "paneDirty": m.pane_dirty(), "keys": keys,
        "rowCount": m.row_count(), "stamp": m.page.stamp(), "live": live,
        "timer": m.page.axis_timer_active(),
    })
}

#[test]
fn matches_the_python_logical_page_step_by_step() {
    let g = golden();
    let mut steps_run = 0;
    for sc in g["scenarios"].as_array().unwrap() {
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
            match (&result, step.get("raised")) {
                (Ok(v), None) => assert_eq!(*v, step["ret"], "{at}: return"),
                (Err(e), Some(r)) => assert_eq!(
                    format!("{}: {}", e.kind, e.message),
                    r.as_str().unwrap(),
                    "{at}"
                ),
                (a, b) => panic!("{at}: got {a:?}, golden raised {b:?}"),
            }
            let events: Vec<String> = log.borrow().clone();
            assert_events(&at, &events, &step["events"]);
            log.borrow_mut().clear();
            assert_eq!(props(&m), step["props"], "{at}: properties");
            log.borrow_mut().clear();
            let rows = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
            let expected = if step["rows"] == "same" {
                last.clone()
            } else {
                step["rows"].clone()
            };
            assert_eq!(rows, expected, "{at}: rows");
            last = rows;
            steps_run += 1;
        }
    }
    assert!(
        steps_run > 100,
        "the golden file holds the steps ({steps_run})"
    );
    let _ = (USER_ROLE, CEvent::PaneLost);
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
