// SPDX-License-Identifier: GPL-3.0-only

//! Fakes the pages' golden tests share: a layout store and profile that behave as the fakes behind
//! `control_layout/testdata/golden.json` did, and log every call in the same words; the profile's
//! one Undo list (3.5) as a small fake ([`FakeUndo`]) that puts the fake inputs and Logical Device
//! links back, and plays page layouts as a place's long-lived backend does (B1): it writes the
//! layout into the saved layout (the fake's own store, or a test backend's [`RestoreHook`]) and
//! sends the place's redraw notice.

use std::cell::RefCell;
use std::rc::Rc;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::refusal::PROFILE_RUNNING;
use gremlin_core::profile_model::{CreateEnv, PagePart, Refusal, StepKind, StepPlace, UndoOutcome};
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::control_layout::{
    input_type_value, parent_key, ControlLayout, Event, InputKey, InputScan, Item, Leaf, Page,
    PageError, ProfileAccess, ProfileEdits, Res, Row, RowPicture, UndoState,
};
use super::logical_layout::uuid_text;
use super::page_restore::RedrawNotice;
use crate::action_editors::offered::{OfferedKind, OfferedKinds};

mod page_profile;

/// The program's table of box kinds, installed as the program installs it
/// (`gremlin_actions::register_all` starts with `registry::install()`). Every ui test that builds
/// a profile model or reads kinds calls it first. Core's table is empty until one is installed
/// (core is not built for its own tests here), and the first install stays for the whole test
/// process: a test that skipped it saw an empty table only when no other test had installed
/// one yet, so its result depended on the order the tests ran in. The app's tests call
/// `test_registry::ensure_registry`, the same one line.
pub(crate) fn ensure_registry() {
    gremlin_actions::registry::install();
}

/// A hook that runs once inside the next `emit_store_changed`.
pub(crate) type EmitHook = Rc<RefCell<Option<Box<dyn FnMut()>>>>;

pub(crate) type Log = Rc<RefCell<Vec<String>>>;

/// A test backend's held names, shared with its once-registered restore (B1).
pub(crate) type PendingNames = Rc<RefCell<Option<Vec<(String, String)>>>>;

pub(crate) const GUID: &str = "G-1";

pub(crate) fn word(kind: InputType) -> Option<&'static str> {
    match kind {
        InputType::JoystickButton => Some("button"),
        InputType::JoystickAxis => Some("axis"),
        InputType::JoystickHat => Some("hat"),
        _ => None,
    }
}

pub(crate) fn kind_of(word: &str) -> InputType {
    match word {
        "key" => InputType::Keyboard,
        "button" => InputType::JoystickButton,
        "axis" => InputType::JoystickAxis,
        _ => InputType::JoystickHat,
    }
}

/// Arguments joined by commas, `None` as `-`.
pub(crate) fn fmt(args: &[Option<String>]) -> String {
    args.iter()
        .map(|a| a.clone().unwrap_or_else(|| "-".into()))
        .collect::<Vec<_>>()
        .join(",")
}

pub(crate) fn s(v: &str) -> Option<String> {
    Some(v.to_owned())
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FIn {
    pub(crate) device: String,
    pub(crate) kind: InputType,
    pub(crate) id: i64,
    pub(crate) mode: String,
    pub(crate) seqs: Vec<Value>,
    pub(crate) scan: Value,
}

#[derive(Default, Clone)]
pub(crate) struct State {
    pub(crate) locked: bool,
    /// The scan reads from the bindings, so an input with none reports nothing (the random
    /// walks set it; the golden's fake keeps its fixed data).
    pub(crate) strict_library: bool,
}

pub(crate) struct FakePage {
    pub(crate) guid: String,
    pub(crate) sc: Value,
    pub(crate) log: Log,
    pub(crate) groups: Vec<String>,
    pub(crate) items: Vec<Value>,
    pub(crate) inputs: Vec<FIn>,
    pub(crate) modes: Vec<String>,
    pub(crate) profile: bool,
    pub(crate) live: Vec<String>,
    pub(crate) state: State,
    /// The profile's Map to Logical Device writers (the Logical page's links).
    pub(crate) links: Vec<Value>,
    pub(crate) next_action: i64,
    /// The place this page's steps carry when the fake is the page itself.
    pub(crate) place: StepPlace,
    /// The profile's one Undo list.
    pub(crate) undo: FakeUndo,
    /// The place's redraw notice, the fake backend's (B1).
    pub(crate) redraw: RedrawNotice,
    /// Where the fake backend writes a page layout the list puts back: `None`, the fake page's
    /// own store; a test backend (Device Bindings, Keyboard, OSC) sets its own saved layout.
    pub(crate) restore_hook: RestoreHook,
    /// Runs once inside the next `emit_store_changed` (a test's re-entrant program event).
    pub(crate) on_emit: EmitHook,
    /// The program's facts `build_facts` hands a build (None: the page asks none).
    pub(crate) facts: Option<std::sync::Arc<dyn gremlin_core::usages::UsageFacts + Send + Sync>>,
    /// How often the rows asked `build_facts`, and the address of the answers each
    /// `scan_in` was given, in order (one set of answers per build is the rule).
    pub(crate) build_facts_calls: std::cell::Cell<usize>,
    /// How many times a build asked for its rows' scans and leaves (`details_of`).
    pub(crate) details_of_calls: std::cell::Cell<usize>,
    /// How many times a build asked for its rows' leaves in one call (`leaves_of`).
    pub(crate) leaves_of_calls: std::cell::Cell<usize>,
    /// For each `leaves_of`, whether the rows' step ("list.bindings_rows") was running.
    pub(crate) leaves_of_in_rows_step: RefCell<Vec<bool>>,
    pub(crate) scan_in_facts: RefCell<Vec<usize>>,
    /// What the next Redo leaves for `take_note` (the program's put-back note), and what waits unread.
    pub(crate) redo_note: Option<String>,
    pub(crate) note: RefCell<Option<String>>,
}

impl FakePage {
    /// The scan `details_of` answers over the build's answers (their address noted).
    pub(crate) fn scan_in(
        &self,
        real: Option<&InputKey>,
        facts: &dyn gremlin_core::usages::UsageFacts,
    ) -> InputScan {
        let at = std::ptr::from_ref(facts).cast::<()>() as usize;
        self.scan_in_facts.borrow_mut().push(at);
        self.scan(real)
    }
    /// The scan the setup holds for the input.
    pub(crate) fn scan(&self, real: Option<&InputKey>) -> InputScan {
        let mut scan = InputScan::default();
        let Some(at) = real.and_then(|k| self.input_pos(k)) else {
            return scan;
        };
        if self.state.strict_library && self.inputs[at].seqs.is_empty() {
            // The scan is read from the actions: none, nothing to report.
            return scan;
        }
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
    pub(crate) fn new(sc: &Value, log: Log) -> Self {
        let guid = sc
            .get("guid")
            .and_then(Value::as_str)
            .unwrap_or(GUID)
            .to_owned();
        let inputs = sc["inputs"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| FIn {
                        device: guid.clone(),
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
            guid,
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
            links: sc["links"].as_array().cloned().unwrap_or_default(),
            next_action: 100,
            place: StepPlace::DeviceBindings,
            undo: FakeUndo::default(),
            redraw: RedrawNotice::new(),
            restore_hook: Rc::default(),
            on_emit: Rc::default(),
            facts: None,
            build_facts_calls: std::cell::Cell::new(0),
            details_of_calls: std::cell::Cell::new(0),
            leaves_of_calls: std::cell::Cell::new(0),
            leaves_of_in_rows_step: RefCell::new(Vec::new()),
            scan_in_facts: RefCell::new(Vec::new()),
            redo_note: None,
            note: RefCell::new(None),
        }
    }

    pub(crate) fn put(&self, line: String) {
        self.log.borrow_mut().push(line);
    }

    /// A raised `GremlinError`: the message is logged when the error is made, and its text
    /// is the message's repr.
    pub(crate) fn gremlin(&self, message: &str) -> PageError {
        self.put(format!("log|error|{message}"));
        PageError::Refused(gremlin_core::py_repr::str_repr(message))
    }

    fn ident(item: &Value) -> String {
        format!("{}-{}", item["kind"].as_str().unwrap(), item["id"])
    }

    fn pos(&self, ident: &str) -> Result<usize, PageError> {
        self.items
            .iter()
            .position(|i| Self::ident(i) == ident)
            .ok_or_else(|| PageError::NotFound(gremlin_core::py_repr::str_repr(ident)))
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
            code: None,
        }
    }

    pub(crate) fn input_pos(&self, key: &InputKey) -> Option<usize> {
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

    fn side(&self) -> FakeSide {
        FakeSide {
            inputs: self.inputs.clone(),
            links: self.links.clone(),
        }
    }
}

/// What a profile step of the fake puts back: its inputs and its Logical Device links.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FakeSide {
    inputs: Vec<FIn>,
    links: Vec<Value>,
}

// TEMP (TMP-1244): removed at to-do 259: when the pages' tests run over the real profile backend.
impl FakeSide {
    /// The side without what is in `mode`: its inputs and its links there.
    fn without_mode(&self, mode: &str) -> Self {
        Self {
            inputs: self
                .inputs
                .iter()
                .filter(|i| i.mode != mode)
                .cloned()
                .collect(),
            links: self
                .links
                .iter()
                .filter(|l| l["mode"] != mode)
                .cloned()
                .collect(),
        }
    }
}

pub(crate) struct FakeStep {
    pub(crate) label: String,
    pub(crate) place: StepPlace,
    page: Option<PagePart>,
    profile: Option<(FakeSide, FakeSide)>,
    passes_lock: bool,
}

impl FakeStep {
    fn label_in(&self, shown_in: StepPlace) -> String {
        if self.place == shown_in {
            self.label.clone()
        } else {
            format!("{} ({})", self.label, self.place.words())
        }
    }
}

/// The profile's one Undo list as the fake keeps it: the real list's rules (50 steps, a new
/// step clears Redo, page steps played through the place's restore, the edit lock, the
/// settings dialog greying Undo).
#[derive(Default)]
pub(crate) struct FakeUndo {
    pub(crate) undo: Vec<FakeStep>,
    pub(crate) redo: Vec<FakeStep>,
    just_undid: bool,
    /// A settings dialog is open (16 S84).
    pub(crate) settings_open: bool,
    /// How many steps were ever pushed (the walks tell a new step by it).
    pub(crate) pushed: usize,
}

impl FakeUndo {
    /// After `mode` was deleted, as the one list does it (16 S91; core `forget_mode_steps`) at
    /// the fake's grain (its steps hold whole inputs and links, no boxes): a step's page part
    /// goes when it names the mode, its profile part loses the inputs and links in the mode
    /// and goes when nothing else of it changed, and a step left with no part goes. When the
    /// newest Redo step goes, "Undone: …" no longer names it.
    // TEMP (TMP-1244): removed at to-do 259: when the pages' tests run over the real profile backend.
    fn forget_mode(&mut self, mode: &str) {
        let without = |mut step: FakeStep| {
            step.page = step.page.filter(|p| !p.modes.iter().any(|m| m == mode));
            step.profile = step.profile.and_then(|(before, after)| {
                let (before, after) = (before.without_mode(mode), after.without_mode(mode));
                (before != after).then_some((before, after))
            });
            (step.page.is_some() || step.profile.is_some()).then_some(step)
        };
        let newest_redo = self.redo.len();
        self.undo = std::mem::take(&mut self.undo)
            .into_iter()
            .filter_map(without)
            .collect();
        let mut redo = Vec::new();
        for (at, step) in std::mem::take(&mut self.redo).into_iter().enumerate() {
            match without(step) {
                Some(step) => redo.push(step),
                None if at + 1 == newest_redo => self.just_undid = false,
                None => {}
            }
        }
        self.redo = redo;
    }

    fn push(&mut self, step: FakeStep) {
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.just_undid = false;
        self.pushed += 1;
    }
}

/// A test backend's saved-layout writer (B1): what the place's once-registered restore does.
pub(crate) type RestoreHook = Rc<RefCell<Option<Box<dyn FnMut(&Value)>>>>;

/// A Logical Device link record's link (the profile's Map to Logical Device writer).
pub(crate) fn kind_by_name(name: &str) -> InputType {
    match name {
        "key" => InputType::Keyboard,
        other => kind_of(other),
    }
}

pub(crate) fn name_of_value(v: i64) -> &'static str {
    match v {
        1 => "key",
        2 => "axis",
        3 => "button",
        _ => "hat",
    }
}

/// The old program's `json.dumps(sort_keys=True, separators=(",", ":"))`.
pub(crate) fn canon(v: &Value) -> String {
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

fn link_matches(link: &Value, record: &Value) -> bool {
    uuid_text(link["device_id"].as_str().unwrap()) == uuid_text(record["guid"].as_str().unwrap())
        && input_type_value(kind_by_name(link["kind"].as_str().unwrap()))
            == record["src_type"].as_i64().unwrap()
        && link["id"] == record["src_id"]
        && link["mode"] == record["mode"]
        && input_type_value(kind_by_name(link["for_kind"].as_str().unwrap()))
            == record["logical_type"].as_i64().unwrap()
        && link["for_id"] == record["logical_id"]
}

/// The edits of one step of the fake, over its inputs and links, logged in the old words.
pub(crate) struct FakeEdits<'a>(pub(crate) &'a mut FakePage);

impl ProfileEdits for FakeEdits<'_> {
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey> {
        ProfileAccess::find_input(&*self.0, guid, kind, id, mode)
    }
    fn start_count(&self, real: &InputKey) -> usize {
        ProfileAccess::start_count(&*self.0, real)
    }
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Result<InputKey, Refusal> {
        let page = &mut *self.0;
        page.put(format!(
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
        if page.input_pos(&key).is_none() {
            page.inputs.push(FIn {
                device: guid.into(),
                kind,
                id,
                mode: mode.into(),
                seqs: Vec::new(),
                scan: json!({}),
            });
        }
        Ok(key)
    }
    fn drop_inputs(&mut self, keys: &[InputKey]) -> Result<(), Refusal> {
        let page = &mut *self.0;
        page.put(format!("profile.drop_inputs({})", keys.len()));
        for k in keys {
            if let Some(at) = page.input_pos(k) {
                page.inputs.remove(at);
            }
        }
        Ok(())
    }
    fn drop_control(&mut self, guid: &str, kind: InputType, id: i64) -> Result<(), Refusal> {
        self.0.put("profile.inputs".into());
        let doomed: Vec<InputKey> = self
            .0
            .inputs
            .iter()
            .filter(|i| i.device == guid && i.kind == kind && i.id == id)
            .map(FakePage::key_of)
            .collect();
        if doomed.is_empty() {
            return Ok(());
        }
        self.drop_inputs(&doomed)
    }
    fn remove_starts(&mut self, real: &InputKey) -> Result<usize, Refusal> {
        let page = &mut *self.0;
        let Some(at) = page.input_pos(real) else {
            return Ok(0);
        };
        let count = page.inputs[at].seqs.len();
        page.inputs[at].seqs.clear();
        for _ in 0..count {
            page.put("lib.release".into());
        }
        Ok(count)
    }
    fn insert_item(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
        tag: &str,
        env: &CreateEnv,
    ) -> Result<String, Refusal> {
        if strs(&self.0.sc["refuse_insert"]).iter().any(|t| t == tag) {
            return Err(Refusal(format!(
                "Not connected: {tag} doesn't take what arrives."
            )));
        }
        let key = self.create_input(guid, kind, id, mode)?;
        let page = &mut *self.0;
        let vjoy = env
            .vjoy_first
            .map_or_else(|| "-".to_owned(), |(n, _)| n.to_string());
        page.put(format!("profile.insert_item({tag},vjoy={vjoy})"));
        page.next_action += 1;
        let id = format!("box-{}", page.next_action);
        let at = page.input_pos(&key).expect("just made");
        if page.inputs[at].seqs.is_empty() {
            page.inputs[at]
                .seqs
                .push(json!({"label": "Binding", "dest": "", "leaves": []}));
        }
        let leaves = page.inputs[at].seqs[0]["leaves"]
            .as_array_mut()
            .expect("a binding's leaves");
        leaves.push(json!([tag, tag, ""]));
        Ok(id)
    }
    fn detach_logical_links(&mut self, kind: InputType, id: i64) -> Result<(), Refusal> {
        let page = &mut *self.0;
        page.put(format!(
            "detach_links({})",
            fmt(&[word(kind).map(str::to_owned), Some(id.to_string())])
        ));
        page.links.retain(|l| {
            !(kind_by_name(l["for_kind"].as_str().unwrap()) == kind
                && l["for_id"].as_i64() == Some(id))
        });
        Ok(())
    }
    fn add_logical_link(&mut self, records: &[Value], _env: &CreateEnv) -> Result<(), Refusal> {
        let page = &mut *self.0;
        for record in records {
            page.put(format!("add_link({})", canon(record)));
            let guid = record["guid"].as_str().unwrap();
            if strs(&page.sc["add_fails"]).iter().any(|g| g == guid) {
                continue;
            }
            page.next_action += 1;
            page.links.push(json!({
                "for_kind": name_of_value(record["logical_type"].as_i64().unwrap()),
                "for_id": record["logical_id"],
                "device_id": uuid_text(guid).unwrap(),
                "kind": name_of_value(record["src_type"].as_i64().unwrap()),
                "id": record["src_id"],
                "mode": record["mode"],
                "action_id": format!("new-{}", page.next_action),
                "axis_mode": record.get("axis_mode").cloned().unwrap_or(json!("absolute")),
                "scale": record.get("scale").cloned().unwrap_or(json!(1.0)),
                "invert": record.get("invert").cloned().unwrap_or(json!(false)),
            }));
        }
        Ok(())
    }
    fn remove_logical_link(&mut self, records: &[Value], _env: &CreateEnv) -> Result<(), Refusal> {
        let page = &mut *self.0;
        for record in records {
            page.put(format!("remove_link({})", canon(record)));
            if let Some(at) = page.links.iter().position(|l| link_matches(l, record)) {
                page.links.remove(at);
            }
        }
        Ok(())
    }
}

pub(crate) fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_str().unwrap().to_owned()).collect())
        .unwrap_or_default()
}

pub(crate) fn event_line(e: &Event) -> String {
    match e {
        Event::RevisionChanged => "revisionChanged".into(),
        Event::GroupsChanged => "groupsChanged".into(),
        Event::SelectionChanged => "selectionChanged".into(),
        Event::DataChanged(a, b) => format!("dataChanged({a},{b})"),
        Event::RowsRemoved(a, b) => format!("rowsRemoved({a},{b})"),
        Event::RowsInserted(a, b) => format!("rowsInserted({a},{b})"),
        Event::Notify(t, x) => format!("notify|{t}|{x}"),
        Event::Log(level, text) => format!("log|{level}|{text}"),
    }
}

impl Page for FakePage {
    fn event(&self, event: &Event) {
        self.put(event_line(event));
    }
    fn step_place(&self) -> StepPlace {
        self.place
    }
    fn device_guid(&self) -> String {
        self.guid.clone()
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        format!("{}-{id}", word(kind).unwrap_or("button"))
    }
    fn emit_store_changed(&mut self) {
        self.put("emit_store_changed".into());
        let hook = self.on_emit.borrow_mut().take();
        if let Some(mut hook) = hook {
            hook();
        }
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
            return Err(PageError::NotFound(gremlin_core::py_repr::str_repr(old)));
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
            return Err(PageError::NotFound("group is not in the list".into()));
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
    fn extra_rows(&mut self, item: &Item, base: &Row, _mode: &str) -> Vec<Row> {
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
    fn parent_subtitle(&self, _item: &Item, extra: &[Row], _mode: &str) -> String {
        extra.first().map(|r| r.title.clone()).unwrap_or_default()
    }
    fn parent_fields(&mut self, item: &Item, extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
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
    fn can_remove(&self, item: &Item, _mode: &str) -> bool {
        !strs(&self.sc["claimed"]).contains(&item.identifier)
    }
}

impl ProfileAccess for FakePage {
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
    fn leaves(&self, real: Option<&InputKey>) -> Vec<Leaf> {
        real.and_then(|k| self.input_pos(k))
            .map(|at| Self::leaves_of(&self.inputs[at].seqs))
            .unwrap_or_default()
    }
    fn leaves_of(
        &self,
        reals: &[Option<InputKey>],
        _facts: Option<&dyn gremlin_core::usages::UsageFacts>,
    ) -> Vec<Vec<Leaf>> {
        self.leaves_of_calls.set(self.leaves_of_calls.get() + 1);
        self.leaves_of_in_rows_step
            .borrow_mut()
            .push(gremlin_core::trace_response::is_open("list.bindings_rows"));
        reals
            .iter()
            .map(|real| self.leaves(real.as_ref()))
            .collect()
    }
    fn build_facts(
        &self,
    ) -> Option<std::sync::Arc<dyn gremlin_core::usages::UsageFacts + Send + Sync>> {
        self.build_facts_calls.set(self.build_facts_calls.get() + 1);
        self.facts.clone()
    }
    fn start_count(&self, real: &InputKey) -> usize {
        self.input_pos(real)
            .map_or(0, |at| self.inputs[at].seqs.len())
    }
    fn device_inputs(&self) -> Vec<InputKey> {
        self.put("profile.inputs".into());
        self.inputs.iter().map(Self::key_of).collect()
    }

    fn control_text(&self, kind: InputType, id: i64) -> String {
        format!("{} {id}", kind.name())
    }
    /// The rows' small paths from core, over the fake's inputs as a real profile (16 S116-S122):
    /// `SummaryView::row_paths` as `backends/layout_profile/paths.rs` asks it. The hover lists
    /// the same bindings by their starts.
    fn paths_of(&self, guid: &str, rows: &[(InputType, i64)], mode: &str) -> Vec<RowPicture> {
        ensure_registry();
        let profile = page_profile::profile_of(&self.inputs, &self.modes);
        let facts = page_profile::PageFacts::of(&self.inputs);
        let view = gremlin_core::binding_summary::SummaryView::of(&profile);
        rows.iter()
            .map(|(kind, id)| {
                let paths = view.row_paths(&facts, None, guid, kind.name(), &id.to_string(), mode);
                let starts: Vec<Value> = paths
                    .all
                    .iter()
                    .map(|p| json!({"start": p.start}))
                    .collect();
                RowPicture {
                    paths: serde_json::to_value(&paths).unwrap_or(Value::Null),
                    hover: json!({"bindings": starts}),
                }
            })
            .collect()
    }
    /// Each row's scan and leaves as `scan_in` (or `scan`) and `leaves` answer them, found by the
    /// fake's own lookup (no logged `find`), and counted in `details_of_calls`.
    fn details_of(
        &self,
        guid: &str,
        rows: &[(InputType, i64)],
        mode: &str,
        facts: Option<&dyn gremlin_core::usages::UsageFacts>,
    ) -> Vec<(InputScan, Vec<Leaf>)> {
        self.details_of_calls.set(self.details_of_calls.get() + 1);
        rows.iter()
            .map(|(kind, id)| {
                let key = InputKey {
                    device: guid.into(),
                    kind: *kind,
                    id: *id,
                    mode: mode.into(),
                };
                let real = self.input_pos(&key).map(|_| key);
                let scan = match facts {
                    Some(facts) => self.scan_in(real.as_ref(), facts),
                    None => self.scan(real.as_ref()),
                };
                (scan, self.leaves(real.as_ref()))
            })
            .collect()
    }
    fn offered(&self, _guid: &str, kind: InputType, _id: i64, _mode: &str) -> OfferedKinds {
        let (tag, name) = match kind {
            InputType::JoystickAxis => ("response-curve", "Response Curve"),
            _ => ("tempo", "Tempo"),
        };
        OfferedKinds {
            quick: vec![OfferedKind {
                tag: tag.into(),
                name: name.into(),
            }],
            groups: Vec::new(),
        }
    }
    /// The first binding's Treat as: the setup's `passed` by "<type>:<id>:<mode>" (a type
    /// name), else the control's own type.
    fn passed_type(&self, _guid: &str, kind: InputType, id: i64, mode: &str) -> InputType {
        self.sc["passed"][format!("{}:{id}:{mode}", kind.name())]
            .as_str()
            .and_then(|name| InputType::from_name(name).ok())
            .unwrap_or(kind)
    }
    /// The program's facts for a new box, read before the step: the setup's `vjoy_first`.
    fn new_box_env(
        &self,
        _guid: &str,
        _kind: InputType,
        _id: i64,
        _mode: &str,
        tag: &str,
    ) -> CreateEnv {
        self.put(format!("profile.new_box_env({tag})"));
        CreateEnv {
            vjoy_first: self.sc["vjoy_first"].as_i64().map(|n| (n, Some(1))),
            ..CreateEnv::default()
        }
    }

    fn edit_step(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        page: Option<PagePart>,
        edit: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
    ) -> Res<()> {
        if self.state.locked && kind != StepKind::Move {
            return Err(PageError::Refused(PROFILE_RUNNING.into()));
        }
        let before = self.side();
        if let Err(refusal) = edit(&mut FakeEdits(&mut *self)) {
            self.inputs = before.inputs;
            self.links = before.links;
            return Err(PageError::Refused(refusal.0));
        }
        let after = self.side();
        let profile = (before != after).then_some((before, after));
        if profile.is_none() && page.is_none() {
            return Ok(());
        }
        self.undo.push(FakeStep {
            label: label.to_owned(),
            place,
            page,
            profile,
            passes_lock: kind == StepKind::Move,
        });
        Ok(())
    }
    fn push_page_step(&mut self, place: StepPlace, label: &str, part: PagePart, passes_lock: bool) {
        if part.before == part.after {
            return;
        }
        self.undo.push(FakeStep {
            label: label.to_owned(),
            place,
            page: Some(part),
            profile: None,
            passes_lock,
        });
    }
    fn redraw_notice(&self) -> Option<RedrawNotice> {
        Some(self.redraw.clone())
    }
    fn undo(&mut self) -> Res<Option<UndoOutcome>> {
        self.play(true)
    }
    fn redo(&mut self) -> Res<Option<UndoOutcome>> {
        if let Some(note) = self.redo_note.clone() {
            *self.note.borrow_mut() = Some(note);
        }
        self.play(false)
    }
    fn take_note(&self) -> Option<String> {
        self.note.borrow_mut().take()
    }
    fn undo_state(&self, shown_in: StepPlace) -> UndoState {
        let list = &self.undo;
        let can = |step: Option<&FakeStep>| {
            !list.settings_open && step.is_some_and(|s| s.passes_lock || !self.state.locked)
        };
        let last_change = match (list.just_undid, list.redo.last(), list.undo.last()) {
            (true, Some(step), _) => Some(format!("Undone: {}", step.label_in(shown_in))),
            (_, _, Some(step)) => Some(format!("Last change: {}", step.label_in(shown_in))),
            _ => None,
        };
        UndoState {
            can_undo: can(list.undo.last()),
            can_redo: can(list.redo.last()),
            undo_label: list.undo.last().map(|s| s.label_in(shown_in)),
            redo_label: list.redo.last().map(|s| s.label_in(shown_in)),
            last_change,
            settings_open: list.settings_open,
        }
    }
    /// As the real list: the place's page steps (of `device`'s layout) go, and a step that
    /// changed the profile and that layout together keeps only its profile part.
    fn forget_page_steps(&mut self, place: StepPlace, device: Option<&str>) {
        let of_device = |p: &PagePart| device.is_none() || p.device.as_deref() == device;
        let keep = |s: &FakeStep| {
            !(s.place == place && s.profile.is_none() && s.page.as_ref().is_some_and(of_device))
        };
        let list = &mut self.undo;
        if list.redo.last().is_some_and(|s| !keep(s)) {
            list.just_undid = false;
        }
        list.undo.retain(keep);
        list.redo.retain(keep);
        let steps = list.undo.iter_mut().chain(list.redo.iter_mut());
        for step in steps.filter(|s| s.place == place) {
            step.page.take_if(|part| of_device(part));
        }
    }
}

impl FakePage {
    /// A mode deleted in the profile, as the program's profile model deletes it before the
    /// pages hear of it (core `ProfileModel::delete_mode`): the mode, its inputs and its
    /// Logical Device links go, and the one list forgets what of its steps names the mode.
    pub(crate) fn delete_mode(&mut self, mode: &str) {
        self.modes.retain(|m| m != mode);
        self.inputs.retain(|i| i.mode != mode);
        self.links.retain(|l| l["mode"] != mode);
        self.undo.forget_mode(mode);
    }

    /// The program's wiring when this fake answers a real backend's profile questions (B1): the
    /// list plays a page step through the place's backend restore, which the program keeps on
    /// the profile questions before it installs the backend (app `layout_pages/install.rs`,
    /// `<backend>::keep_restore`).
    pub(crate) fn keep_backend_restore(&self, make: &crate::backends::layout_profile::MakeRestore) {
        let mut restore = make();
        *self.restore_hook.borrow_mut() = Some(Box::new(move |layout: &Value| restore(layout)));
    }

    /// Plays the newest Undo (`back`) or Redo step as the real list does.
    fn play(&mut self, back: bool) -> Res<Option<UndoOutcome>> {
        if self.undo.settings_open {
            return Ok(None);
        }
        let newest = if back {
            self.undo.undo.last()
        } else {
            self.undo.redo.last()
        };
        let Some(passes) = newest.map(|s| s.passes_lock) else {
            return Ok(None);
        };
        if self.state.locked && !passes {
            return Err(PageError::Refused(PROFILE_RUNNING.into()));
        }
        let step = if back {
            self.undo.undo.pop()
        } else {
            self.undo.redo.pop()
        }
        .expect("a newest step");
        if let Some(page) = &step.page {
            // The place's backend: the layout goes into its saved layout, then the notice.
            let layout = if back { &page.before } else { &page.after };
            let hook = self.restore_hook.borrow_mut().take();
            match hook {
                Some(mut write) => {
                    write(layout);
                    *self.restore_hook.borrow_mut() = Some(write);
                }
                None => self.restore_memento(layout)?,
            }
            self.redraw.notify();
        }
        if let Some((before, after)) = &step.profile {
            let side = if back { before } else { after };
            self.inputs.clone_from(&side.inputs);
            self.links.clone_from(&side.links);
        }
        let outcome = match (&step.page, &step.profile) {
            (Some(_), None) => UndoOutcome::Page { place: step.place },
            _ => UndoOutcome::Model,
        };
        if back {
            self.undo.redo.push(step);
        } else {
            self.undo.undo.push(step);
        }
        self.undo.just_undid = back;
        Ok(Some(outcome))
    }
}

/// The scripted slots every page shares (the engine's own); `None`: not one of them.
pub(crate) fn run_engine_op<P: Page>(
    m: &mut ControlLayout<P>,
    name: &str,
    args: &[Value],
) -> Option<Res<Value>> {
    let a = |i: usize| args[i].as_str().unwrap().to_owned();
    let b = |i: usize| args[i].as_bool().unwrap();
    let list = |i: usize| strs(&args[i]);
    let unit = |r: Res<()>| r.map(|()| Value::Null);
    Some(match name {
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
        "undo" => unit(m.undo()),
        "redo" => unit(m.redo()),
        "editInFlow" => Ok(json!(m.edit_in_flow(args[0].as_u64().unwrap() as usize))),
        "insertKinds" => Ok(json!(m.insert_kinds(args[0].as_u64().unwrap() as usize))),
        "rowInput" => Ok(json!(m.row_input(args[0].as_u64().unwrap() as usize))),
        "insertItem" => Ok(json!(
            m.insert_item(args[0].as_u64().unwrap() as usize, &a(1))
        )),
        _ => return None,
    })
}

/// Compares a step's event lines with the golden's and names the first line that differs.
pub(crate) fn assert_events(at: &str, got: &[String], want: &Value) {
    let want: Vec<String> = want
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| v.as_str().unwrap_or("?").to_owned())
                .collect()
        })
        .unwrap_or_default();
    if got == want.as_slice() {
        return;
    }
    let n = got
        .iter()
        .zip(want.iter())
        .take_while(|(a, b)| a == b)
        .count();
    panic!(
        "{at}: events differ at line {n}
  rust:   {:?}
  python: {:?}
  (rust has {} lines, python {})",
        got.get(n),
        want.get(n),
        got.len(),
        want.len()
    );
}

/// The page replays' check (the user's answer 3 a): every recorded value is compared with the
/// program's, or, with `GOLDEN_WRITE=1`, replaced by it, and the file is written back by
/// [`Golden::finish`] (the one regeneration at the VM check, read with U1 a)'s diff rule).
pub(crate) struct Golden {
    pub(crate) data: Value,
    path: &'static str,
    write: bool,
}

impl Golden {
    /// `text` is the file's content (`include_str!`), `path` the same file from the crate's
    /// folder (`concat!(env!("CARGO_MANIFEST_DIR"), "/src/...")`).
    pub(crate) fn new(text: &str, path: &'static str) -> Self {
        Self {
            data: serde_json::from_str(text).unwrap(),
            path,
            write: std::env::var("GOLDEN_WRITE").is_ok_and(|v| v == "1"),
        }
    }

    /// The scenarios as recorded (a copy: the checks write into [`Golden::data`]).
    pub(crate) fn scenarios(&self) -> Vec<Value> {
        self.data["scenarios"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    fn step(&mut self, scenario: usize, step: usize) -> &mut Value {
        &mut self.data["scenarios"][scenario]["steps"][step]
    }

    /// A step's return value or raise.
    pub(crate) fn result(&mut self, at: &str, scenario: usize, step: usize, got: &Res<Value>) {
        let write = self.write;
        let want = self.step(scenario, step);
        if write {
            let object = want.as_object_mut().expect("a step");
            match got {
                Ok(v) => {
                    object.shift_remove("raised");
                    object.insert("ret".into(), v.clone());
                }
                Err(e) => {
                    object.shift_remove("ret");
                    object.insert("raised".into(), json!(e.to_string()));
                }
            }
            return;
        }
        match (got, want.get("raised")) {
            (Ok(v), None) => assert_eq!(*v, want["ret"], "{at}: return"),
            (Err(e), Some(r)) => assert_eq!(e.to_string(), r.as_str().unwrap(), "{at}"),
            (a, b) => panic!("{at}: got {a:?}, golden raised {b:?}"),
        }
    }

    /// A step's event lines.
    pub(crate) fn events(&mut self, at: &str, scenario: usize, step: usize, got: &[String]) {
        let write = self.write;
        let want = &mut self.step(scenario, step)["events"];
        if write {
            *want = json!(got);
        } else {
            assert_events(at, got, want);
        }
    }

    /// A step's field (`props`), whole.
    pub(crate) fn field(&mut self, at: &str, scenario: usize, step: usize, name: &str, got: Value) {
        let write = self.write;
        let want = &mut self.step(scenario, step)[name];
        if write {
            *want = got;
        } else {
            assert_eq!(got, *want, "{at}: {name}");
        }
    }

    /// A step's rows; "same" when they are the rows before the step (`last`).
    pub(crate) fn rows(
        &mut self,
        at: &str,
        scenario: usize,
        step: usize,
        got: &Value,
        last: &Value,
    ) {
        let write = self.write;
        let want = &mut self.step(scenario, step)["rows"];
        if write {
            *want = if got == last {
                json!("same")
            } else {
                got.clone()
            };
            return;
        }
        let expected = if *want == "same" { last } else { &*want };
        assert_eq!(got, expected, "{at}: rows");
    }

    /// A scenario's own field (its final `data()`).
    pub(crate) fn scenario_field(&mut self, at: &str, scenario: usize, name: &str, got: Value) {
        let write = self.write;
        let want = &mut self.data["scenarios"][scenario][name];
        if write {
            *want = got;
        } else {
            assert_eq!(got, *want, "{at}: {name}");
        }
    }

    /// With `GOLDEN_WRITE=1`, writes the program's values back into the file.
    pub(crate) fn finish(&self) {
        if self.write {
            let text = serde_json::to_string(&self.data).unwrap() + "\n";
            std::fs::write(self.path, text).unwrap();
        }
    }
}
