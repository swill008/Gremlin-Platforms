// SPDX-License-Identifier: GPL-3.0-only

//! The engine against the real Python `ControlLayoutModel` (golden.json, made by
//! `testdata/gen_golden.py`): every scripted step must give the same return value or raise,
//! the same signals, notifications, log lines and backend calls in the same order, and the
//! same properties and rows.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};

use super::*;

type Log = Rc<RefCell<Vec<String>>>;

const GUID: &str = "G-1";

fn word(kind: InputType) -> Option<&'static str> {
    match kind {
        InputType::JoystickButton => Some("button"),
        InputType::JoystickAxis => Some("axis"),
        InputType::JoystickHat => Some("hat"),
        _ => None,
    }
}

fn kind_of(word: &str) -> InputType {
    match word {
        "button" => InputType::JoystickButton,
        "axis" => InputType::JoystickAxis,
        _ => InputType::JoystickHat,
    }
}

/// Python's `fmt`: arguments joined by commas, `None` as `-`.
fn fmt(args: &[Option<String>]) -> String {
    args.iter()
        .map(|a| a.clone().unwrap_or_else(|| "-".into()))
        .collect::<Vec<_>>()
        .join(",")
}

fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

#[derive(Debug, Clone)]
struct FIn {
    device: String,
    kind: InputType,
    id: i64,
    mode: String,
    seqs: Vec<Value>,
    scan: Value,
}

#[derive(Default, Clone)]
struct State {
    locked: bool,
    waits: bool,
    outdated: bool,
}

struct FakePage {
    sc: Value,
    log: Log,
    groups: Vec<String>,
    items: Vec<Value>,
    inputs: Vec<FIn>,
    modes: Vec<String>,
    profile: bool,
    live: Vec<String>,
    state: State,
    draft: Option<FIn>,
}

impl FakePage {
    fn new(sc: &Value, log: Log) -> Self {
        let inputs = sc["inputs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| FIn {
                        device: GUID.into(),
                        kind: kind_of(d["kind"].as_str().unwrap()),
                        id: d["id"].as_i64().unwrap(),
                        mode: d["mode"].as_str().unwrap().into(),
                        seqs: d["sequences"].as_array().cloned().unwrap_or_default(),
                        scan: d.get("scan").cloned().unwrap_or(json!({})),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            sc: sc.clone(),
            log,
            groups: strs(&sc["groups"]),
            items: sc["items"].as_array().cloned().unwrap_or_default(),
            inputs,
            modes: sc.get("modes").map_or_else(|| vec!["Default".into()], strs),
            profile: sc
                .get("profile")
                .is_none_or(|p| p.as_bool().unwrap_or(true)),
            live: Vec::new(),
            state: State::default(),
            draft: None,
        }
    }

    fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }

    /// A raised `GremlinError`: Python logs the message when the error is made, and its text
    /// is the message's repr.
    fn gremlin(&self, message: &str) -> Raise {
        self.put(format!("log|error|{message}"));
        Raise::new("GremlinError", &gremlin_core::py_repr::str_repr(message))
    }

    fn ident(item: &Value) -> String {
        format!("{}-{}", item["kind"].as_str().unwrap(), item["id"])
    }

    fn pos(&self, ident: &str) -> Result<usize, Raise> {
        self.items
            .iter()
            .position(|i| Self::ident(i) == ident)
            .ok_or_else(|| Raise::new("KeyError", &gremlin_core::py_repr::str_repr(ident)))
    }

    fn item_of(d: &Value) -> Item {
        Item {
            kind: kind_of(d["kind"].as_str().unwrap()),
            id: d["id"].as_i64().unwrap(),
            identifier: Self::ident(d),
            group: d
                .get("group")
                .and_then(Value::as_str)
                .filter(|g| !g.is_empty())
                .map(str::to_owned),
            system_name: d["system_name"].as_str().unwrap().into(),
            second_name: d
                .get("second_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            label: d.get("label").and_then(Value::as_str).unwrap_or("").into(),
            row_title: d["row_title"].as_str().unwrap().into(),
            choice_label: d["choice_label"].as_str().unwrap().into(),
            hide_system: d.get("hide_system").and_then(Value::as_bool),
        }
    }

    fn input_pos(&self, key: &InputKey) -> Option<usize> {
        self.inputs.iter().position(|i| {
            i.device == key.device && i.kind == key.kind && i.id == key.id && i.mode == key.mode
        })
    }

    fn key_of(i: &FIn) -> InputKey {
        InputKey {
            device: i.device.clone(),
            kind: i.kind,
            id: i.id,
            mode: i.mode.clone(),
        }
    }

    fn snapshot_of(i: &FIn) -> Value {
        let mut snap = json!({"sequences": i.seqs, "scan": i.scan});
        if i.seqs.iter().any(|b| b["label"] == "Damaged") {
            snap["damaged"] = json!(true);
        }
        snap
    }

    fn leaves_of(seqs: &[Value]) -> Vec<Leaf> {
        let mut out = Vec::new();
        for b in seqs {
            for l in b["leaves"].as_array().cloned().unwrap_or_default() {
                out.push((
                    l[0].as_str().unwrap().into(),
                    l[1].as_str().unwrap().into(),
                    l[2].as_str().unwrap().into(),
                ));
            }
        }
        out
    }

    fn info(draft: &FIn, whole: bool) -> DraftInfo {
        DraftInfo {
            whole,
            sequences: draft.seqs.len(),
            fingerprint: Value::Array(draft.seqs.clone()).to_string(),
            mode: draft.mode.clone(),
        }
    }
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

fn event_line(e: &Event) -> String {
    match e {
        Event::RevisionChanged => "revisionChanged".into(),
        Event::GroupsChanged => "groupsChanged".into(),
        Event::SelectionChanged => "selectionChanged".into(),
        Event::PaneModelChanged => "paneModelChanged".into(),
        Event::PaneLost => "paneLost".into(),
        Event::DataChanged(a, b) => format!("dataChanged({a},{b})"),
        Event::RowsRemoved(a, b) => format!("rowsRemoved({a},{b})"),
        Event::RowsInserted(a, b) => format!("rowsInserted({a},{b})"),
        Event::Notify(t, x) => format!("notify|{t}|{x}"),
        Event::ActionsChanged => "actionsChanged".into(),
        Event::Log(level, text) => format!("log|{level}|{text}"),
        Event::PaneModelCreated => "paneModel:create".into(),
        Event::PaneModelDeleted => "paneModel:delete".into(),
    }
}

impl Page for FakePage {
    fn event(&mut self, event: &Event) {
        self.put(event_line(event));
    }
    fn device_guid(&self) -> String {
        GUID.into()
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        format!("{}-{id}", word(kind).unwrap_or("button"))
    }
    fn emit_store_changed(&mut self) {
        self.put("emit_store_changed".into());
    }

    fn memento(&self) -> Value {
        json!({"groups": self.groups, "items": self.items})
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.put("store.restore".into());
        self.groups = strs(&m["groups"]);
        self.items = m["items"].as_array().cloned().unwrap_or_default();
        Ok(())
    }
    fn group_names(&self) -> Vec<String> {
        self.groups.clone()
    }
    fn ordered(&self) -> Vec<Item> {
        self.items.iter().map(Self::item_of).collect()
    }
    fn exists(&self, ident: &str) -> bool {
        self.items.iter().any(|i| Self::ident(i) == ident)
    }
    fn item(&self, ident: &str) -> Option<Item> {
        self.items
            .iter()
            .find(|i| Self::ident(i) == ident)
            .map(Self::item_of)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.put(format!("store.ensure_group({name})"));
        if name.is_empty() {
            return Err(self.gremlin("Give the group a name"));
        }
        if !self.groups.iter().any(|g| g == name) {
            self.groups.push(name.into());
        }
        Ok(())
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.put(format!("store.rename_group({old},{new})"));
        let Some(at) = self.groups.iter().position(|g| g == old) else {
            return Err(Raise::new(
                "KeyError",
                &gremlin_core::py_repr::str_repr(old),
            ));
        };
        if new.is_empty() || (self.groups.iter().any(|g| g == new) && new != old) {
            return Err(self.gremlin(&format!("A group named {new} already exists")));
        }
        self.groups[at] = new.into();
        for i in &mut self.items {
            if i.get("group").and_then(Value::as_str) == Some(old) {
                i["group"] = json!(new);
            }
        }
        Ok(())
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.put(format!("store.delete_group({name})"));
        self.groups.retain(|g| g != name);
        for i in &mut self.items {
            if i.get("group").and_then(Value::as_str) == Some(name) {
                i["group"] = json!("");
            }
        }
        Ok(())
    }
    fn place(&mut self, ident: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.put(format!(
            "store.place({})",
            fmt(&[
                s(ident),
                group.map(str::to_owned),
                before.map(str::to_owned)
            ])
        ));
        let at = self.pos(ident)?;
        let mut item = self.items.remove(at);
        item["group"] = json!(group.unwrap_or(""));
        let mut to = self.items.len();
        if let Some(b) = before {
            if let Some(n) = self.items.iter().position(|i| Self::ident(i) == b) {
                to = n;
            }
        }
        self.items.insert(to, item);
        Ok(())
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.put(format!(
            "store.move_group_before({})",
            fmt(&[s(name), before.map(str::to_owned)])
        ));
        let Some(at) = self.groups.iter().position(|g| g == name) else {
            return Err(Raise::new("ValueError", "list.remove(x): x not in list"));
        };
        self.groups.remove(at);
        let to = before
            .and_then(|b| self.groups.iter().position(|g| g == b))
            .unwrap_or(self.groups.len());
        self.groups.insert(to, name.into());
        Ok(())
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.put(format!("store.sort_within({how})"));
        let key = |i: &Value| {
            let name = i["system_name"].as_str().unwrap();
            let second = i.get("second_name").and_then(Value::as_str).unwrap_or("");
            pytext::casefold(if how == "system" || second.is_empty() {
                name
            } else {
                second
            })
        };
        self.items.sort_by_key(key);
        Ok(())
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.put("store.sort_groups".into());
        self.groups.sort_by_key(|g| pytext::casefold(g));
        Ok(())
    }
    fn set_user_label(&mut self, ident: &str, text: &str) -> Res<()> {
        self.put(format!("store.set_user_label({ident},{text})"));
        let at = self.pos(ident)?;
        self.items[at]["second_name"] = json!(text);
        Ok(())
    }
    fn delete(&mut self, ident: &str) -> Res<()> {
        self.put(format!("store.delete({ident})"));
        let at = self.pos(ident)?;
        self.items.remove(at);
        Ok(())
    }
    fn set_hide_system(&mut self, ident: &str, hide: bool) {
        self.put(format!(
            "store.hide_system={}",
            fmt(&[s(ident), s(if hide { "True" } else { "False" })])
        ));
        if let Ok(at) = self.pos(ident) {
            self.items[at]["hide_system"] = json!(hide);
        }
    }

    fn extra_defaults(&self) -> Vec<(String, Value)> {
        vec![("liveIndex".into(), json!(-1))]
    }
    fn extra_rows(&mut self, item: &Item, base: &Row) -> Vec<Row> {
        let writers = self.sc["writers"][item.identifier.as_str()]
            .as_array()
            .cloned()
            .unwrap_or_default();
        writers
            .iter()
            .map(|w| {
                let mut r = base.clone();
                r.row_kind = "writer".into();
                r.key = format!("writer:{}", w["id"].as_str().unwrap());
                r.title = w["title"].as_str().unwrap().into();
                r.parent_key = parent_key(item.kind, item.id);
                r.writer_id = w["id"].as_str().unwrap().into();
                r.axis_mode = w.get("mode").and_then(Value::as_str).unwrap_or("").into();
                r.axis_scale = w.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
                r.inverted = w.get("inverted").and_then(Value::as_bool).unwrap_or(false);
                r
            })
            .collect()
    }
    fn parent_subtitle(&self, _item: &Item, extra: &[Row]) -> String {
        extra.first().map(|r| r.title.clone()).unwrap_or_default()
    }
    fn parent_fields(&mut self, item: &Item, extra: &[Row]) -> Vec<(String, Value)> {
        let lead = extra.first();
        if !self.live.contains(&item.identifier) {
            self.live.push(item.identifier.clone());
        }
        let index = self
            .live
            .iter()
            .position(|k| *k == item.identifier)
            .unwrap();
        vec![
            ("liveIndex".into(), json!(index)),
            ("writerId".into(), json!(lead.map_or("", |l| &l.writer_id))),
            ("axisMode".into(), json!(lead.map_or("", |l| &l.axis_mode))),
            (
                "axisScale".into(),
                json!(lead.map_or(1.0, |l| l.axis_scale)),
            ),
            ("inverted".into(), json!(lead.is_some_and(|l| l.inverted))),
            (
                "canInvert".into(),
                json!(lead.is_some() && item.kind == InputType::JoystickButton),
            ),
            ("extraWriters".into(), json!(extra.len().saturating_sub(1))),
        ]
    }
    fn rows_before_actions(&mut self, _item: &Item, extra: &[Row]) -> Vec<Row> {
        extra.iter().skip(1).cloned().collect()
    }
    fn rows_after_actions(&mut self, item: &Item, _extra: &[Row]) -> Vec<Row> {
        if !strs(&self.sc["after"]).contains(&item.identifier) {
            return Vec::new();
        }
        let mut r = Row::new(&self.extra_defaults());
        r.row_kind = "feedback".into();
        r.key = format!("feedback:{}", item.identifier);
        r.title = format!("Feedback {}", item.identifier);
        vec![r]
    }
    fn rows_at_end(&mut self, base: &Row) -> Vec<Row> {
        self.sc["end"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|n| {
                let mut r = base.clone();
                r.row_kind = "loose".into();
                r.key = format!("loose:{n}");
                r.title = format!("Loose {n}");
                r
            })
            .collect()
    }
    fn can_remove(&self, item: &Item) -> bool {
        !strs(&self.sc["claimed"]).contains(&item.identifier)
    }
    fn undo_waits(&self) -> bool {
        self.state.waits
    }
    fn play_link(&mut self, link: &Link, forward: bool) -> Res<()> {
        self.put(format!(
            "play_link({},{})",
            link.op,
            if forward { "True" } else { "False" }
        ));
        Ok(())
    }

    fn has_profile(&self) -> bool {
        self.profile
    }
    fn editing_locked(&self) -> bool {
        self.state.locked
    }
    fn mode_names(&self) -> Vec<String> {
        self.put("profile.mode_names".into());
        self.modes.clone()
    }
    fn device_bound_modes(&self) -> Vec<String> {
        self.put("profile.inputs".into());
        self.inputs
            .iter()
            .filter(|i| !i.seqs.is_empty())
            .map(|i| i.mode.clone())
            .collect()
    }
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey> {
        self.put(format!(
            "profile.get_input_item({})",
            fmt(&[
                s(guid),
                word(kind).map(str::to_owned),
                Some(id.to_string()),
                s(mode),
                s("find")
            ])
        ));
        let key = InputKey {
            device: guid.into(),
            kind,
            id,
            mode: mode.into(),
        };
        self.input_pos(&key).map(|_| key)
    }
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Option<InputKey> {
        self.put(format!(
            "profile.get_input_item({})",
            fmt(&[
                s(guid),
                word(kind).map(str::to_owned),
                Some(id.to_string()),
                s(mode),
                s("create")
            ])
        ));
        let key = InputKey {
            device: guid.into(),
            kind,
            id,
            mode: mode.into(),
        };
        if self.input_pos(&key).is_none() {
            self.inputs.push(FIn {
                device: guid.into(),
                kind,
                id,
                mode: mode.into(),
                seqs: Vec::new(),
                scan: json!({}),
            });
        }
        Some(key)
    }
    fn sequences(&self, real: Option<&InputKey>) -> Vec<(usize, String, String)> {
        let Some(at) = real.and_then(|k| self.input_pos(k)) else {
            return Vec::new();
        };
        self.inputs[at]
            .seqs
            .iter()
            .enumerate()
            .map(|(i, b)| {
                (
                    i,
                    b["label"].as_str().unwrap().into(),
                    b["dest"].as_str().unwrap().into(),
                )
            })
            .collect()
    }
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf> {
        real.and_then(|k| self.input_pos(k))
            .map(|at| Self::leaves_of(&self.inputs[at].seqs))
            .unwrap_or_default()
    }
    fn scan(&self, real: Option<&InputKey>) -> InputScan {
        let mut scan = InputScan::default();
        let Some(at) = real.and_then(|k| self.input_pos(k)) else {
            return scan;
        };
        let s = &self.inputs[at].scan;
        if let Some(cant) = s.get("cant").and_then(Value::as_object) {
            for (k, v) in cant {
                scan.cant
                    .insert(k.parse().unwrap(), v.as_str().unwrap().into());
            }
        }
        scan.not_found = s.get("not_found").and_then(Value::as_i64).unwrap_or(0);
        scan.devices = s.get("devices").map(strs).unwrap_or_default();
        scan.condition = s.get("condition").and_then(Value::as_bool).unwrap_or(false);
        scan
    }
    fn sequence_count(&self, real: &InputKey) -> usize {
        self.input_pos(real)
            .map_or(0, |at| self.inputs[at].seqs.len())
    }
    fn snapshot(&self, real: &InputKey) -> Option<Value> {
        self.input_pos(real)
            .map(|at| Self::snapshot_of(&self.inputs[at]))
    }
    fn restore_input(&mut self, key: &InputKey, side: &Option<Value>, check_only: bool) -> Res<()> {
        self.put(format!(
            "lib.restore({})",
            fmt(&[
                s(&key.device),
                word(key.kind).map(str::to_owned),
                Some(key.id.to_string()),
                s(&key.mode),
                s(if check_only { "check" } else { "do" }),
                s(if side.is_none() { "none" } else { "copy" }),
            ])
        ));
        if side
            .as_ref()
            .is_some_and(|v| v.get("damaged").and_then(Value::as_bool) == Some(true))
        {
            self.put("log|error|damaged copy".into());
            return Err(Raise::new(
                "ProfileError",
                &gremlin_core::py_repr::str_repr("damaged copy"),
            ));
        }
        if check_only {
            return Ok(());
        }
        let at = match self.input_pos(key) {
            Some(at) => at,
            None => {
                if side.is_none() {
                    return Ok(());
                }
                self.inputs.push(FIn {
                    device: key.device.clone(),
                    kind: key.kind,
                    id: key.id,
                    mode: key.mode.clone(),
                    seqs: Vec::new(),
                    scan: json!({}),
                });
                self.inputs.len() - 1
            }
        };
        match side {
            None => self.inputs[at].seqs.clear(),
            Some(v) => {
                self.inputs[at].seqs = v["sequences"].as_array().cloned().unwrap_or_default();
                self.inputs[at].scan = v["scan"].clone();
            }
        }
        Ok(())
    }
    fn remove_binding(&mut self, real: &InputKey, index: usize) -> Res<()> {
        if let Some(at) = self.input_pos(real) {
            self.inputs[at].seqs.remove(index);
        }
        self.put("lib.release".into());
        Ok(())
    }
    fn device_inputs(&self) -> Vec<InputKey> {
        self.put("profile.inputs".into());
        self.inputs.iter().map(Self::key_of).collect()
    }
    fn drop_inputs(&mut self, keys: &[InputKey]) {
        self.put(format!("profile.drop_inputs({})", keys.len()));
        for k in keys {
            if let Some(at) = self.input_pos(k) {
                self.inputs.remove(at);
            }
        }
    }

    fn draft_open(
        &mut self,
        real: Option<&InputKey>,
        seq: Option<usize>,
        key: &InputKey,
        blank: bool,
    ) -> Res<DraftInfo> {
        self.put(format!(
            "lib.draft({})",
            fmt(&[
                real.map(|_| "real".to_owned()),
                seq.map(|n| n.to_string()),
                word(key.kind).map(str::to_owned),
                s(if blank { "blank" } else { "copy" }),
            ])
        ));
        let seqs = if blank {
            vec![json!({"label": "New action", "dest": "", "leaves": []})]
        } else {
            match real.and_then(|k| self.input_pos(k)) {
                None => Vec::new(),
                Some(at) => match seq {
                    None => self.inputs[at].seqs.clone(),
                    Some(n) => vec![self.inputs[at].seqs[n].clone()],
                },
            }
        };
        let shadow = FIn {
            device: GUID.into(),
            kind: InputType::JoystickButton,
            id: 0,
            mode: key.mode.clone(),
            seqs,
            scan: json!({}),
        };
        let info = Self::info(&shadow, seq.is_none() && !blank);
        self.draft = Some(shadow);
        Ok(info)
    }
    fn draft_reopen(&mut self, real: &InputKey, only: Option<usize>) -> Res<DraftInfo> {
        self.put(format!(
            "lib.draft({})",
            fmt(&[s("real"), only.map(|n| n.to_string()), None, s("copy"),])
        ));
        let at = self.input_pos(real).expect("the pane's input exists");
        let seqs = match only {
            None => self.inputs[at].seqs.clone(),
            Some(n) => vec![self.inputs[at].seqs[n].clone()],
        };
        let shadow = FIn {
            device: GUID.into(),
            kind: InputType::JoystickButton,
            id: 0,
            mode: real.mode.clone(),
            seqs,
            scan: json!({}),
        };
        let info = Self::info(&shadow, only.is_none());
        self.draft = Some(shadow);
        Ok(info)
    }
    fn draft_state(&self) -> Option<(usize, String)> {
        self.draft
            .as_ref()
            .map(|d| (d.seqs.len(), Value::Array(d.seqs.clone()).to_string()))
    }
    fn draft_commit(&mut self, real: &InputKey, place: Option<i64>) -> Res<i64> {
        self.put(format!(
            "lib.commit({})",
            fmt(&[place.map(|n| n.to_string())])
        ));
        if self.state.outdated {
            self.put("log|error|outdated".into());
            return Err(Raise::new("DraftOutdated", "'outdated'"));
        }
        let new: Vec<Value> = self
            .draft
            .as_ref()
            .map(|d| d.seqs.clone())
            .unwrap_or_default();
        let at = self.input_pos(real).expect("the pane's input exists");
        match place {
            None => {
                self.inputs[at].seqs = new;
                Ok(0)
            }
            Some(-1) => {
                self.inputs[at].seqs.push(
                    new.first()
                        .cloned()
                        .unwrap_or(json!({"label": "Action", "dest": "", "leaves": []})),
                );
                Ok(self.inputs[at].seqs.len() as i64 - 1)
            }
            Some(n) => {
                let first = new
                    .first()
                    .cloned()
                    .ok_or_else(|| Raise::new("IndexError", "list index out of range"))?;
                self.inputs[at].seqs[n as usize] = first;
                Ok(n)
            }
        }
    }
    fn draft_discard(&mut self) {
        self.put("lib.discard".into());
    }
}

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn run_op(m: &mut ControlLayout<FakePage>, op: &Value) -> Result<Value, Raise> {
    let name = op["op"].as_str().unwrap();
    let args: Vec<Value> = op
        .get("args")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    let b = |i: usize| args[i].as_bool().unwrap();
    let list = |i: usize| strs(&args[i]);
    let unit = |r: Res<()>| r.map(|()| Value::Null);
    match name {
        "repeat" => {
            for n in 0..op["n"].as_u64().unwrap() {
                let sub_args: Vec<Value> = args
                    .iter()
                    .map(|v| match v.as_str() {
                        Some(t) => json!(t.replace("{i}", &n.to_string())),
                        None => v.clone(),
                    })
                    .collect();
                let sub = json!({"op": op["call"], "args": sub_args});
                run_op(m, &sub)?;
            }
            Ok(Value::Null)
        }
        "set_state" => {
            let st = &op["state"];
            if let Some(v) = st.get("locked").and_then(Value::as_bool) {
                m.page.state.locked = v;
            }
            if let Some(v) = st.get("waits").and_then(Value::as_bool) {
                m.page.state.waits = v;
            }
            if let Some(v) = st.get("outdated").and_then(Value::as_bool) {
                m.page.state.outdated = v;
            }
            Ok(Value::Null)
        }
        "draft_append" => {
            m.page.draft.as_mut().unwrap().seqs.push(op["seq"].clone());
            Ok(Value::Null)
        }
        "draft_clear" => {
            m.page.draft.as_mut().unwrap().seqs.clear();
            Ok(Value::Null)
        }
        "set_input" => {
            let key = InputKey {
                device: GUID.into(),
                kind: kind_of(op["kind"].as_str().unwrap()),
                id: op["id"].as_i64().unwrap(),
                mode: op["mode"].as_str().unwrap().into(),
            };
            let at = m.page.input_pos(&key).unwrap();
            m.page.inputs[at].seqs.push(op["seq"].clone());
            Ok(Value::Null)
        }
        "poke_store" => {
            m.page.items.push(op["item"].clone());
            m.on_external();
            Ok(Value::Null)
        }
        "profile_changed" => {
            m.on_profile();
            Ok(Value::Null)
        }
        "mode_renamed" => {
            m.on_mode_renamed(&a(0), &a(1));
            Ok(Value::Null)
        }
        "mode_deleted" => {
            m.on_mode_deleted(&a(0));
            Ok(Value::Null)
        }
        "cant_send" => {
            m.on_cant_send();
            Ok(Value::Null)
        }
        "external" => {
            m.on_external();
            Ok(Value::Null)
        }
        "reloaded" => {
            m.on_reloaded();
            Ok(Value::Null)
        }
        "drop_steps" => {
            m.drop_steps();
            Ok(Value::Null)
        }
        "writing_external" => {
            m.writing = true;
            m.on_external();
            m.writing = false;
            Ok(Value::Null)
        }
        "keyAt" => Ok(json!(m.key_at(args[0].as_i64().unwrap()))),
        "findQuery" => Ok(m.find_query(&a(0))),
        "setFilter" => {
            m.set_filter(&a(0), &a(1), b(2), b(3), b(4));
            Ok(Value::Null)
        }
        "setCantSendOnly" => {
            m.set_cant_send_only(b(0));
            Ok(Value::Null)
        }
        "setMode" => {
            m.set_mode(&a(0));
            Ok(Value::Null)
        }
        "setSelection" => {
            m.set_selection(&list(0));
            Ok(Value::Null)
        }
        "hidesSystem" => Ok(json!(m.hides_system(&a(0)))),
        "addGroup" => unit(m.add_group(&a(0))),
        "renameGroup" => unit(m.rename_group(&a(0), &a(1))),
        "removeGroup" => unit(m.remove_group(&a(0))),
        "setUserName" => unit(m.set_user_name(&a(0), &a(1))),
        "setRowLabel" => unit(m.set_row_label(&a(0), &a(1), b(2))),
        "moveSelected" => unit(m.move_selected(&a(0))),
        "moveRow" => unit(m.move_row(&a(0), &a(1))),
        "moveParent" => unit(m.move_parent(&a(0), &a(1), &a(2))),
        "sortBySystem" => unit(m.sort_by_system()),
        "sortByName" => unit(m.sort_by_name()),
        "sortGroupNames" => unit(m.sort_group_names()),
        "moveGroupUp" => unit(m.move_group_up(&a(0))),
        "moveGroupDown" => unit(m.move_group_down(&a(0))),
        "deleteParents" => unit(m.delete_parents(&list(0))),
        "deleteAction" => m
            .delete_action(&a(0), args[1].as_i64().unwrap())
            .map(|v| json!(v)),
        "undo" => unit(m.undo()),
        "redo" => unit(m.redo()),
        "beginPane" => m
            .begin_pane(&a(0), args[1].as_i64().unwrap())
            .map(|v| json!(v)),
        "beginNewAction" => m.begin_new_action(&a(0)).map(|v| json!(v)),
        "paneDirty" => Ok(json!(m.pane_dirty())),
        "commitPane" => m.commit_pane().map(|v| json!(v)),
        "discardPane" => {
            m.discard_pane();
            Ok(Value::Null)
        }
        "endPane" => {
            m.end_pane();
            Ok(Value::Null)
        }
        other => panic!("unknown op {other}"),
    }
}

fn props(m: &ControlLayout<FakePage>) -> Value {
    let keys: Vec<String> = (-1..=m.row_count() as i64).map(|i| m.key_at(i)).collect();
    json!({
        "canUndo": m.can_undo(),
        "canRedo": m.can_redo(),
        "lastChange": m.last_change(),
        "undone": m.undone(),
        "undoTip": m.undo_tip(),
        "redoTip": m.redo_tip(),
        "selectionLabel": m.selection_label(),
        "parentCount": m.parent_count(),
        "parentTitles": m.parent_titles(),
        "groups": m.groups(),
        "mode": m.mode(),
        "selected": m.selected(),
        "paneDirty": m.pane_dirty(),
        "keys": keys,
        "rowCount": m.row_count(),
    })
}

fn row_json(m: &ControlLayout<FakePage>, row: &Row) -> Value {
    let mut map = serde_json::Map::new();
    for name in m.role_names() {
        map.insert(
            name.clone(),
            row.get(&name).expect("every role has a value"),
        );
    }
    Value::Object(map)
}

#[test]
fn matches_the_python_model_step_by_step() {
    let g = golden();
    let mut steps_run = 0;
    for sc in g["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let log: Log = Rc::new(RefCell::new(Vec::new()));
        let mut m = ControlLayout::new(FakePage::new(&sc["setup"], log.clone()));
        m.rebuild();
        log.borrow_mut().clear();
        let mut last = Value::Array(m.rows().iter().map(|r| row_json(&m, r)).collect());
        for (n, step) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name} step {n} {}", step["op"]);
            log.borrow_mut().clear();
            let result = run_op(&mut m, &step["op"]);
            match (&result, step.get("raised")) {
                (Ok(v), None) => assert_eq!(*v, step["ret"], "{at}: return"),
                (Err(e), Some(r)) => {
                    assert_eq!(
                        format!("{}: {}", e.kind, e.message),
                        r.as_str().unwrap(),
                        "{at}"
                    )
                }
                (a, b) => panic!("{at}: got {a:?}, golden raised {b:?}"),
            }
            let events: Vec<Value> = log.borrow().iter().map(|l| json!(l)).collect();
            assert_eq!(Value::Array(events), step["events"], "{at}: events");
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
        // data() for every row and role, including the ones that don't exist.
        let mut data = Vec::new();
        let names = m.role_names();
        for r in -1..=m.row_count() as i64 {
            for i in -1..=names.len() as i32 {
                data.push(m.data(r, USER_ROLE + 1 + i).unwrap_or(Value::Null));
            }
        }
        assert_eq!(Value::Array(data), sc["data"], "{name}: data()");
    }
    assert!(
        steps_run > 200,
        "the golden file holds the steps ({steps_run})"
    );
}

#[test]
fn text_helpers() {
    assert_eq!(count_text(0, 0, 0), "Empty");
    assert_eq!(count_text(1, 2, 3), "1 button · 2 axes · 3 hats");
    assert_eq!(
        parse_parent("parent:hat:3"),
        Some((InputType::JoystickHat, 3))
    );
    assert_eq!(parse_parent("hat:3:4"), None);
    assert_eq!(py_int(" +1_0 "), Some(10));
    assert_eq!(py_int("1__0"), None);
    assert_eq!(py_int("\u{0663}"), Some(3));
    assert_eq!(py_int(""), None);
    assert_eq!(py_int("-"), None);
    let mut cant = BTreeMap::new();
    cant.insert(1, "a\nb".to_owned());
    cant.insert(0, "b\nc".to_owned());
    assert_eq!(parent_cant_text(&cant), "b\nc\na");
}
