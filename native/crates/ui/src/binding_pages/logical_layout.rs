// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page's rules (05 S131, S142; moved from `gremlin/ui/logical_layout.py`,
//! `LogicalLayoutModel`): writer rows, the Assign Hardware list and its links, adding inputs,
//! the writers' axis settings, the live tint and follow. The shared rows, filters, Undo and pane
//! are [`ControlLayout`]; this page is a [`Page`] over a [`LogicalBackend`].
//!
//! No Qt. What stays with the backend (the Logical Device's own file, the profile's actions and
//! their XML, the devices, the claims, the OSC rows and the keyboard table) comes through
//! [`LogicalBackend`]; the rules here only decide what to ask, in which order, and what text
//! and rows come out. Python's per-link primitives (`_add_link`, `_remove_link`, `_link_record`,
//! `_detach_links`) are backend calls: they edit `Map to Logical Device` actions inside the
//! profile's bindings, which the profile owner (stage G/J) holds.

use std::cell::RefCell;
use std::rc::Rc;

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Value};

use super::control_layout::{
    group_key, input_type_value, invalid_type_log, kind_word, parent_key, parse_parent_with,
    py_int, take_own_items, type_of_name, ControlLayout, Item, Link, Page, ProfileAccess, Raise,
    Res, Row,
};
use super::live_follow::{follows, FollowState, LiveInputs};

/// An input's number as the profile holds it (`item.input_id`): a joystick number, or a key as
/// (scan code, extended).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SrcId {
    Num(i64),
    Key(i64, bool),
}

impl SrcId {
    /// Python's `str(item.input_id)`.
    fn text(&self) -> String {
        match self {
            Self::Num(n) => n.to_string(),
            Self::Key(scan, ext) => {
                format!("({scan}, {})", if *ext { "True" } else { "False" })
            }
        }
    }
}

/// A `Map to Logical Device` action that writes a logical input (Python's `(item, binding,
/// action)` triple from `_links_for`).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkSource {
    /// What the backend needs to find this action again (`_link_record`).
    pub handle: usize,
    pub device_id: String,
    pub kind: InputType,
    pub id: SrcId,
    pub mode: String,
    pub action_id: String,
    /// `AxisMode.to_string(action.axis_mode)`.
    pub axis_mode: String,
    pub axis_scaling: f64,
    pub button_inverted: bool,
}

/// A source that Assign Hardware lists (`_assign_input_modules`).
#[derive(Debug, Clone, PartialEq)]
pub struct AssignModule {
    pub name: String,
    pub guid: String,
    /// `"hid"`, `"keyboard"`, `"osc"` or `"vjoy-input"`.
    pub bus: String,
    pub claim: Claim,
}

/// A module's claim as the list reads it (`claim_ids` and `claim_friendly`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Claim {
    /// Claimed ids by kind word (`button`, `axis`, `hat`, `key`), sorted.
    pub ids: Vec<(String, Vec<i64>)>,
    /// The user's names, `(kind word, id, name)`; `""` is no name.
    pub friendly: Vec<(String, i64, String)>,
}

impl Claim {
    pub fn ids_of(&self, kind: &str) -> Vec<i64> {
        self.ids
            .iter()
            .find(|(k, _)| k == kind)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    }
    pub fn friendly_of(&self, kind: &str, id: i64) -> String {
        self.friendly
            .iter()
            .find(|(k, i, _)| k == kind && *i == id)
            .map(|(_, _, n)| n.clone())
            .unwrap_or_default()
    }
}

/// A key of the keyboard table (`keyboard.g_name_to_key.values()`).
#[derive(Debug, Clone, PartialEq)]
pub struct KeyInfo {
    pub scan_code: i64,
    pub is_extended: bool,
    pub name: String,
}

/// An OSC input (`osc_rows().rows()`).
#[derive(Debug, Clone, PartialEq)]
pub struct OscRow {
    pub input_type: InputType,
    pub input_id: i64,
    pub label: String,
}

/// What the page tells the outside besides the shared engine's [`Event`]s.
#[derive(Debug, Clone, PartialEq)]
pub enum LogicalEvent {
    /// `stampChanged`.
    StampChanged,
    /// `followInput(parentKey)`.
    FollowInput(String),
    /// The 33 ms axis timer was started (single shot).
    AxisTimerStarted,
}

/// What the Logical page needs from the program.
pub trait LogicalBackend: Page {
    /// What an input event's handling needs, independent of the engine borrow.
    fn hooks(&self) -> Rc<dyn LogicalHooks>;
    /// `_links_for`: the writers of a logical input, profile order.
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource>;
    /// `_link_record(item, action, op, binding)`; `src_id` of a key is a two-item list.
    fn link_record(&self, source: &LinkSource, op: &str) -> Value;
    /// `_add_link(record) is not None`.
    fn add_link(&mut self, record: &Value) -> bool;
    /// `_remove_link(record)`.
    fn remove_link(&mut self, record: &Value) -> bool;
    /// `_detach_links(kind, id)`: the `"remove"` records of what it took out.
    fn detach_links(&mut self, kind: InputType, id: i64) -> Vec<Value>;
    /// `_device_name`.
    fn device_name(&self, guid: &str) -> String;
    /// `keyboard.key_from_code(scan, extended).name`; `None` where Python raises.
    fn key_name(&self, scan: i64, extended: bool) -> Option<String>;
    /// `_action_by_id(id) is not None` for a non-empty id with a profile.
    fn action_exists(&self, id: &str) -> bool;
    /// `action.axis_mode = AxisMode.to_enum(mode)`; `GremlinError` for an unknown mode.
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()>;
    fn set_axis_scaling(&mut self, id: &str, scale: f64);
    fn set_button_inverted(&mut self, id: &str, inverted: bool);
    /// `LogicalDevice.create_many(kind, count, group, user_name)`.
    fn create_many(&mut self, kind: InputType, count: i64, group: &str, user_name: &str)
        -> Res<()>;
    fn assign_modules(&self) -> Vec<AssignModule>;
    fn keyboard_keys(&self) -> Vec<KeyInfo>;
    fn osc_rows(&self) -> Vec<OscRow>;
    /// `_osc_uid_of`.
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String>;
    /// `guid_key(guid) == guid_key(OSC_GUID)`.
    fn is_osc(&self, guid: &str) -> bool;
    fn keyboard_guid(&self) -> String;
}

/// An input event as the live tint reads it (`_on_input`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputEvent {
    /// The event came from this page's device (`guid_key` equal).
    pub same_device: bool,
    pub event_type: InputType,
    pub identifier: i64,
    /// `float(event.value or 0.0)` for an axis; `None` where Python's `float()` raises.
    pub axis_value: Option<f64>,
    pub is_pressed: bool,
    /// A hat's value is `None` or `(0, 0)`.
    pub hat_centered: bool,
    pub synthetic: bool,
}

fn live_kind(kind: InputType) -> Option<&'static str> {
    match kind {
        InputType::JoystickAxis => Some("axis"),
        InputType::JoystickButton => Some("button"),
        InputType::JoystickHat => Some("hat"),
        _ => None,
    }
}

/// `_live_value`: an axis -1..1, a button or a hat away from centre 1.0, else 0.0.
// Python's `max(-1.0, min(1.0, v))` turns NaN into 1.0; `f64::clamp` would keep NaN.
#[allow(clippy::manual_clamp)]
pub fn live_value(event: &InputEvent) -> f64 {
    match event.event_type {
        InputType::JoystickAxis => event.axis_value.map_or(0.0, |v| (v.min(1.0)).max(-1.0)),
        InputType::JoystickButton => f64::from(u8::from(event.is_pressed)),
        _ => {
            if event.hat_centered {
                0.0
            } else {
                1.0
            }
        }
    }
}

/// What the page tells the outside and asks of the program while an input event is handled
/// (cloned out of the backend so a handle needs no engine borrow).
pub trait LogicalHooks {
    fn logical_event(&self, event: &LogicalEvent);
    /// The options and run state `follows` reads.
    fn follow_state(&self) -> FollowState;
}

#[derive(Default)]
struct LiveState {
    live: LiveInputs<(InputType, i64)>,
    stamp: i64,
    axis_timer: bool,
}

/// The live tint, the stamp and the axis timer's flag, outside the engine: an input event is
/// handled at once even while a step of the engine runs (Python's `_on_input` ran at once too,
/// and saw the half-written page). Its signals go into the page's queue in place, so they
/// reach Qt in order with the step's own.
#[derive(Clone)]
pub struct InputHandle {
    state: Rc<RefCell<LiveState>>,
    hooks: Rc<dyn LogicalHooks>,
}

impl InputHandle {
    fn new(hooks: Rc<dyn LogicalHooks>) -> Self {
        Self {
            state: Rc::default(),
            hooks,
        }
    }

    /// How many inputs the live tint knows (`len(_live._keys)`).
    pub fn live_len(&self) -> usize {
        self.state.borrow().live.len()
    }
    /// The axis timer is running.
    pub fn axis_timer_active(&self) -> bool {
        self.state.borrow().axis_timer
    }
    /// The live value of an input (0.0 before any event).
    pub fn live_value_of(&self, kind: InputType, id: i64) -> f64 {
        self.state.borrow().live.value_of(&(kind, id))
    }
    /// `stamp`.
    pub fn stamp(&self) -> i64 {
        self.state.borrow().stamp
    }
    /// `kindAt`.
    pub fn kind_at(&self, index: i64) -> String {
        self.state.borrow().live.kind_at(index)
    }
    /// `valueAt`.
    pub fn value_at(&self, index: i64) -> f64 {
        self.state.borrow().live.value_at(index)
    }
    fn index(&self, key: &(InputType, i64), kind: &str) -> i64 {
        self.state.borrow_mut().live.index(key, kind)
    }

    /// `_bump`.
    pub fn bump(&self) {
        self.state.borrow_mut().stamp += 1;
        self.hooks.logical_event(&LogicalEvent::StampChanged);
    }

    /// The axis timer ran out (`QTimer.timeout` to `_bump`).
    pub fn axis_timer_fired(&self) {
        self.state.borrow_mut().axis_timer = false;
        self.bump();
    }

    /// `_on_input`: the live tint of one event.
    pub fn on_input(&self, event: &InputEvent) {
        if !event.same_device {
            return;
        }
        let Some(kind) = live_kind(event.event_type) else {
            return;
        };
        let key = (event.event_type, event.identifier);
        let (was, start_timer) = {
            let mut state = self.state.borrow_mut();
            if !state.live.known(&key) {
                return;
            }
            let was = state.live.value_of(&key);
            let value = live_value(event);
            state.live.set(&key, kind, value);
            let start = kind == "axis" && !state.axis_timer;
            if start {
                state.axis_timer = true;
            }
            (was, start)
        };
        if kind == "axis" {
            if start_timer {
                self.hooks.logical_event(&LogicalEvent::AxisTimerStarted);
            }
            return;
        }
        self.bump();
        let value = live_value(event);
        if follows(kind, value, was, event.synthetic, self.hooks.follow_state()) {
            self.hooks
                .logical_event(&LogicalEvent::FollowInput(parent_key(
                    event.event_type,
                    event.identifier,
                )));
        }
    }
}

/// The page: the backend plus the live tint.
pub struct LogicalPage<B: LogicalBackend> {
    pub b: B,
    handle: InputHandle,
}

impl<B: LogicalBackend> LogicalPage<B> {
    pub fn new(b: B) -> Self {
        let handle = InputHandle::new(b.hooks());
        Self { b, handle }
    }

    /// The live tint's handle (usable while the engine is borrowed).
    pub fn handle(&self) -> InputHandle {
        self.handle.clone()
    }
    pub fn live_len(&self) -> usize {
        self.handle.live_len()
    }
    pub fn axis_timer_active(&self) -> bool {
        self.handle.axis_timer_active()
    }
    pub fn live_value_of(&self, kind: InputType, id: i64) -> f64 {
        self.handle.live_value_of(kind, id)
    }
    pub fn stamp(&self) -> i64 {
        self.handle.stamp()
    }
    pub fn kind_at(&self, index: i64) -> String {
        self.handle.kind_at(index)
    }
    pub fn value_at(&self, index: i64) -> f64 {
        self.handle.value_at(index)
    }
    pub fn bump(&mut self) {
        self.handle.bump();
    }
    pub fn axis_timer_fired(&mut self) {
        self.handle.axis_timer_fired();
    }
    pub fn on_input(&mut self, event: &InputEvent) {
        self.handle.on_input(event);
    }

    fn control_name(&self, source: &LinkSource) -> String {
        if source.kind == InputType::Keyboard {
            if let SrcId::Key(scan, ext) = source.id {
                return self
                    .b
                    .key_name(scan, ext)
                    .unwrap_or_else(|| "Key".to_owned());
            }
        }
        let word = kind_word(source.kind);
        let mut chars = word.chars();
        let capital: String = chars
            .next()
            .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
            .unwrap_or_default();
        format!("{capital} {}", source.id.text())
    }

    /// `_writer_rows`.
    fn writer_rows(&self, item: &Item, mode: &str) -> Vec<Row> {
        let key = parent_key(item.kind, item.id);
        let group = group_key(item.group.as_deref());
        let present = [
            "rowKind",
            "key",
            "title",
            "subtitle",
            "parentKey",
            "groupKey",
            "groupName",
            "systemName",
            "userName",
            "writerId",
            "axisMode",
            "axisScale",
            "inverted",
            "sequenceIndex",
            "canInvert",
            "childCount",
            "extraWriters",
        ];
        let extra = Page::extra_defaults(self);
        self.b
            .links_for(item.kind, item.id)
            .into_iter()
            .map(|source| {
                let source_mode = source.mode.clone();
                let mode_bit = if source_mode == mode {
                    String::new()
                } else {
                    format!(" · {source_mode}")
                };
                let mut row = Row::only(&extra, &present);
                row.row_kind = "writer".into();
                row.key = format!("writer:{}", source.action_id);
                row.title = format!(
                    "Written by {} · {}{mode_bit}",
                    self.b.device_name(&source.device_id),
                    self.control_name(&source)
                );
                row.parent_key = key.clone();
                row.group_key = group.clone();
                row.group_name = item.group_str().to_owned();
                row.system_name = item.system_name.clone();
                row.writer_id = source.action_id.clone();
                row.axis_mode = if item.kind == InputType::JoystickAxis {
                    source.axis_mode.clone()
                } else {
                    String::new()
                };
                row.axis_scale = if source.axis_scaling == 0.0 {
                    1.0
                } else {
                    source.axis_scaling
                };
                row.inverted = source.button_inverted;
                row.can_invert = item.kind == InputType::JoystickButton;
                row
            })
            .collect()
    }
}

impl<B: LogicalBackend> ProfileAccess for LogicalPage<B> {
    forward_profile!(b);
}

impl<B: LogicalBackend> Page for LogicalPage<B> {
    forward_page!(b);

    // The Logical page's own hooks.
    fn extra_defaults(&self) -> Vec<(String, Value)> {
        vec![("liveIndex".into(), json!(-1))]
    }
    fn extra_rows(&mut self, item: &Item, _base: &Row, mode: &str) -> Vec<Row> {
        self.writer_rows(item, mode)
    }
    fn parent_subtitle(&self, _item: &Item, extra: &[Row], _mode: &str) -> String {
        extra.first().map(|r| r.title.clone()).unwrap_or_default()
    }
    fn parent_fields(&mut self, item: &Item, extra: &[Row], _mode: &str) -> Vec<(String, Value)> {
        let lead = extra.first();
        let kind = live_kind(item.kind).unwrap_or("");
        let index = self.handle.index(&(item.kind, item.id), kind);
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
    fn delete_parent(&mut self, item: &Item, _mode: &str) -> Res<Vec<Link>> {
        let mut links: Vec<Link> = self
            .b
            .detach_links(item.kind, item.id)
            .into_iter()
            .map(|record| record_link(&record))
            .collect();
        links.extend(take_own_items(&mut self.b, item.kind, item.id));
        self.b.delete(&item.identifier)?;
        Ok(links)
    }
    fn play_link(&mut self, link: &Link, forward: bool) -> Res<()> {
        // Undo of an add removes it; Undo of a remove adds it back.
        if link.op != "add" && link.op != "remove" {
            return Ok(());
        }
        let mut record = link.data.clone();
        if let Some(mode) = &link.mode {
            record["mode"] = json!(mode);
        }
        if (link.op == "add") == forward {
            self.b.add_link(&record);
        } else {
            self.b.remove_link(&record);
        }
        Ok(())
    }
}

/// An Undo link record from a backend record (its `op` and `mode`).
fn record_link(record: &Value) -> Link {
    Link {
        op: record["op"].as_str().unwrap_or("").to_owned(),
        key: None,
        before: None,
        after: None,
        mode: record
            .get("mode")
            .and_then(Value::as_str)
            .map(str::to_owned),
        data: record.clone(),
    }
}

/// `_control_key`.
pub fn control_key(guid: &str, kind: &str, input_id: i64, extended: i64) -> String {
    format!("{guid}|{kind}|{input_id}|{extended}")
}

/// A hardware control from `hardware()`'s key (`_parse_control`).
#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub guid: String,
    pub kind: InputType,
    pub id: SrcId,
}

/// `_parse_control`; `on_invalid` is called where `InputType.to_enum` logs its error.
pub fn parse_control(key: &str, on_invalid: impl FnOnce()) -> Option<Control> {
    let parts: Vec<&str> = key.split('|').collect();
    if parts.len() != 4 {
        return None;
    }
    let (guid, kind, raw_id, raw_ext) = (parts[0], parts[1], parts[2], parts[3]);
    if kind == "key" {
        let scan = py_int(raw_id)?;
        let ext = py_int(raw_ext)?;
        return Some(Control {
            guid: guid.to_owned(),
            kind: InputType::Keyboard,
            id: SrcId::Key(scan, ext != 0),
        });
    }
    let Some(kind) = type_of_name(kind) else {
        on_invalid();
        return None;
    };
    Some(Control {
        guid: guid.to_owned(),
        kind,
        id: SrcId::Num(py_int(raw_id)?),
    })
}

/// Python's `uuid.UUID(text)` text, `None` where it raises `ValueError`.
pub fn uuid_text(text: &str) -> Option<String> {
    let t = text.replace("urn:", "").replace("uuid:", "");
    let t = t.trim_matches(|c| c == '{' || c == '}').replace('-', "");
    if t.len() == 32 && t.chars().all(|c| c.is_ascii_hexdigit()) {
        let h = t.to_ascii_lowercase();
        Some(format!(
            "{}-{}-{}-{}-{}",
            &h[0..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..32]
        ))
    } else {
        None
    }
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + &pytext::lower(chars.as_str()),
    }
}

impl<B: LogicalBackend> ControlLayout<LogicalPage<B>> {
    /// `addMany`.
    pub fn add_many(
        &mut self,
        type_name: &str,
        count: i64,
        group: &str,
        user_name: &str,
    ) -> Res<()> {
        let Some(kind) = type_of_name(type_name) else {
            self.page.event(&invalid_type_log());
            return Err(Raise::new("GremlinError", "'Invalid type in lookup'"));
        };
        let word = if count == 1 {
            capitalize(type_name)
        } else {
            match pytext::lower(type_name).as_str() {
                "axis" => "Axes".to_owned(),
                "button" => "Buttons".to_owned(),
                "hat" => "Hats".to_owned(),
                _ => capitalize(type_name) + "s",
            }
        };
        let label = if count == 1 {
            format!("Add {word}")
        } else {
            format!("Add {count} {word}")
        };
        let (g, u) = (group.to_owned(), user_name.to_owned());
        self.apply(&label, |page| {
            page.b.create_many(kind, count, &g, &u)?;
            Ok(vec![])
        })?;
        Ok(())
    }

    fn action_by_id(&self, id: &str) -> bool {
        self.page.has_profile() && !id.is_empty() && self.page.b.action_exists(id)
    }

    /// `setAxisMode`.
    pub fn set_axis_mode(&mut self, writer_id: &str, mode: &str) -> Res<()> {
        if !self.action_by_id(writer_id) || self.refused() {
            return Ok(());
        }
        match self.page.b.set_axis_mode(writer_id, mode) {
            Ok(()) => {}
            Err(e) if e.kind == "GremlinError" => return Ok(()),
            Err(e) => return Err(e),
        }
        self.rebuild();
        Ok(())
    }

    /// `setAxisScale`.
    pub fn set_axis_scale(&mut self, writer_id: &str, scale: f64) {
        if !self.action_by_id(writer_id) || self.refused() {
            return;
        }
        self.page.b.set_axis_scaling(writer_id, scale);
        self.rebuild();
    }

    /// `setInverted`.
    pub fn set_inverted(&mut self, writer_id: &str, inverted: bool) {
        if !self.action_by_id(writer_id) || self.refused() {
            return;
        }
        self.page.b.set_button_inverted(writer_id, inverted);
        self.rebuild();
    }

    /// `_linked_now`.
    fn linked_now(
        &self,
        logical_kind: InputType,
        logical_id: i64,
        guid: &str,
        src_type: InputType,
        src_id: &SrcId,
    ) -> bool {
        self.page
            .b
            .links_for(logical_kind, logical_id)
            .iter()
            .any(|s| {
                s.device_id == guid
                    && s.kind == src_type
                    && s.id == *src_id
                    && s.mode == self.mode()
            })
    }

    /// `hardware(parent_key, search)`: the Assign Hardware list.
    pub fn hardware(&self, parent: &str, search: &str) -> Value {
        let Some((logical_kind, logical_id)) = parse_parent_with(parent, || {
            self.page.b.event(&invalid_type_log());
        }) else {
            return json!([]);
        };
        let needle = pytext::lower(pytext::strip(search));
        let word = kind_word(logical_kind);
        let mut devices: Vec<Value> = Vec::new();
        for module in self.page.b.assign_modules() {
            let claim = &module.claim;
            let mut controls: Vec<(String, Value)> = Vec::new();
            let module_lower = pytext::lower(&module.name);
            match module.bus.as_str() {
                "keyboard" => {
                    if logical_kind != InputType::JoystickButton {
                        continue;
                    }
                    let saved = claim.ids_of("key");
                    let kb = self.page.b.keyboard_guid();
                    for key in self.page.b.keyboard_keys() {
                        let hid = (key.scan_code & 0xFFFF) | (i64::from(key.is_extended) << 16);
                        if !saved.contains(&hid) && !saved.contains(&key.scan_code) {
                            continue;
                        }
                        let friendly = claim.friendly_of("key", hid);
                        let label = if friendly.is_empty() {
                            key.name.clone()
                        } else {
                            friendly
                        };
                        let lowered = pytext::lower(&label);
                        if !needle.is_empty()
                            && !lowered.contains(&needle)
                            && !module_lower.contains(&needle)
                        {
                            continue;
                        }
                        let src_id = SrcId::Key(key.scan_code, key.is_extended);
                        controls.push((
                            lowered,
                            json!({
                                "key": control_key(&kb, "key", key.scan_code, i64::from(key.is_extended)),
                                "label": label,
                                "on": self.linked_now(logical_kind, logical_id, &kb, InputType::Keyboard, &src_id),
                            }),
                        ));
                    }
                    // `controls.sort(key=label.lower())`, stable.
                    controls.sort_by(|a, b| a.0.cmp(&b.0));
                }
                "osc" => {
                    let guid = uuid_text(&module.guid).unwrap_or_else(|| module.guid.clone());
                    let mut rows = self.page.b.osc_rows();
                    rows.sort_by_key(|r| r.input_id);
                    for row in rows {
                        if row.input_type != logical_kind {
                            continue;
                        }
                        let label = row.label.clone();
                        if !needle.is_empty()
                            && !pytext::lower(&format!("{label} {}", module.name)).contains(&needle)
                        {
                            continue;
                        }
                        controls.push((
                            String::new(),
                            json!({
                                "key": control_key(&module.guid, word, row.input_id, 0),
                                "label": label,
                                "on": self.linked_now(logical_kind, logical_id, &guid, row.input_type, &SrcId::Num(row.input_id)),
                            }),
                        ));
                    }
                }
                _ => {
                    for number in claim.ids_of(word) {
                        let friendly = claim.friendly_of(word, number);
                        let label = if friendly.is_empty() {
                            format!("{} {number}", capitalize(word))
                        } else {
                            friendly
                        };
                        if !needle.is_empty()
                            && !pytext::lower(&label).contains(&needle)
                            && !module_lower.contains(&needle)
                        {
                            continue;
                        }
                        let guid = uuid_text(&module.guid).unwrap_or_else(|| module.guid.clone());
                        controls.push((
                            String::new(),
                            json!({
                                "key": control_key(&module.guid, word, number, 0),
                                "label": label,
                                "on": self.linked_now(logical_kind, logical_id, &guid, logical_kind, &SrcId::Num(number)),
                            }),
                        ));
                    }
                }
            }
            if !controls.is_empty() || needle.is_empty() {
                devices.push(json!({
                    "name": module.name,
                    "controls": controls.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
                }));
            }
        }
        Value::Array(devices)
    }

    /// `setLinks`: turn hardware controls on or off for a logical input.
    pub fn set_links(&mut self, parent: &str, control_keys: &[String], on: bool) -> Res<()> {
        let Some((logical_kind, logical_id)) = parse_parent_with(parent, || {
            self.page.b.event(&invalid_type_log());
        }) else {
            return Ok(());
        };
        let label = match self.item_for(parent) {
            Some(owner) => format!("Assign Hardware to {}", owner.choice_label),
            None => String::new(),
        };
        let mode = self.mode().to_owned();
        let keys = control_keys.to_vec();
        self.apply(&label, |page| {
            let mut delta: Vec<Link> = Vec::new();
            for control_key in &keys {
                let b = &page.b;
                let Some(spec) = parse_control(control_key, || {
                    b.event(&invalid_type_log());
                }) else {
                    continue;
                };
                let src_json = match &spec.id {
                    SrcId::Num(n) => json!(n),
                    SrcId::Key(scan, ext) => json!([scan, ext]),
                };
                let mut record = json!({
                    "guid": spec.guid,
                    "src_type": input_type_value(spec.kind),
                    "src_id": src_json,
                    "mode": mode,
                    "logical_type": input_type_value(logical_kind),
                    "logical_id": logical_id,
                    "axis_mode": "absolute",
                    "scale": 1.0,
                    "invert": false,
                });
                if b.is_osc(&spec.guid) {
                    record["osc_uid"] = match b.osc_uid_of(spec.kind, &spec.id) {
                        Some(uid) => json!(uid),
                        None => Value::Null,
                    };
                }
                let Some(guid_obj) = uuid_text(&spec.guid) else {
                    return Err(Raise::new(
                        "ValueError",
                        "badly formed hexadecimal UUID string",
                    ));
                };
                let linked = page.b.links_for(logical_kind, logical_id).iter().any(|s| {
                    s.device_id == guid_obj
                        && s.kind == spec.kind
                        && s.id == spec.id
                        && s.mode == mode
                });
                if on && !linked {
                    record["op"] = json!("add");
                    if page.b.add_link(&record) {
                        delta.push(record_link(&record));
                    }
                } else if !on && linked {
                    record["op"] = json!("remove");
                    // Capture the current axis settings before the link is removed.
                    for source in page.b.links_for(logical_kind, logical_id) {
                        if source.device_id == spec.guid
                            && source.kind == spec.kind
                            && source.id == spec.id
                            && source.mode == mode
                        {
                            record = page.b.link_record(&source, "remove");
                            break;
                        }
                    }
                    if page.b.remove_link(&record) {
                        delta.push(record_link(&record));
                    }
                }
            }
            Ok(delta)
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
