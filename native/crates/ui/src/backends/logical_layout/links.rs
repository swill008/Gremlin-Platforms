// SPDX-License-Identifier: GPL-3.0-only

//! The `Map to Logical Device` links in the open profile's bindings (the page's `links_for`,
//! `link_record`, action by id and the writers' settings), over [`ProfileModel`], and the free
//! functions that edit them inside the caller's one step: [`add_logical_links`],
//! [`remove_logical_links`] and, for the Delete of a Logical Device control,
//! [`detach_logical_links`].
//!
//! A link is a `Map to Logical Device` box a hardware control's starts reach (16 S134). Assign
//! Hardware adds one box, connected from the control's first start after that start's other
//! connections (the start is made when the control has none), and removes one box with its
//! connections, the boxes after it staying (16 S9). The functions make no step of their own: the
//! caller (the page's `edit_step`) holds the gesture's one step on the profile's Undo list.
//! A link's control is the one its saved uid names now (a uid the Logical Device lacks keeps the
//! saved type and number).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::flow::{FlowGraph, OUT};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::profile_model::{
    normalize_uuid, CreateEnv, InputKey as ProfileKey, ProfileModel, Refusal,
};
use gremlin_core::profile_xml::{py_bool, Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::wiring::property_text;
use serde_json::{json, Map, Value};

use super::{is_osc, LogicalLinks};
use crate::action_editor_backend::installed;
use crate::binding_pages::control_layout::{PageError, Res};
use crate::binding_pages::logical_layout::{LinkSource, SrcId};

const TAG: &str = "map-to-logical-device";

/// The open profile, for the links (`ProfileHost::with_open`; `None` with no profile).
pub trait ProfileModels {
    /// Calls `f` once with the open profile.
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>));
}

/// OSC's rows as an Assign Hardware link names an OSC input (`osc_persist`).
pub trait OscRefs {
    /// `osc_rows().uid_of(type, number)`.
    fn uid_of(&self, kind: InputType, id: i64) -> Option<String>;
}

/// `f` over the open profile; the default when the holder never called back.
fn with<R: Default>(
    profile: &dyn ProfileModels,
    f: impl FnOnce(Option<&mut ProfileModel>) -> R,
) -> R {
    let mut f = Some(f);
    let mut out = None;
    profile.with_profile(&mut |model| {
        if let Some(f) = f.take() {
            out = Some(f(model));
        }
    });
    out.unwrap_or_default()
}

/// `InputType.value`.
fn type_value(kind: InputType) -> i64 {
    match kind {
        InputType::Keyboard => 1,
        InputType::JoystickAxis => 2,
        InputType::JoystickButton => 3,
        InputType::JoystickHat => 4,
        InputType::Mouse => 5,
        InputType::VirtualButton => 6,
        InputType::Invalid => 7,
    }
}

fn type_of_value(value: &Value) -> Option<InputType> {
    Some(match value.as_i64()? {
        1 => InputType::Keyboard,
        2 => InputType::JoystickAxis,
        3 => InputType::JoystickButton,
        4 => InputType::JoystickHat,
        5 => InputType::Mouse,
        6 => InputType::VirtualButton,
        _ => return None,
    })
}

/// `uuid.UUID(text)` accepts it.
fn is_uuid(text: &str) -> bool {
    let n = normalize_uuid(text);
    n.len() == 36
        && n.chars().enumerate().all(|(i, c)| {
            if [8, 13, 18, 23].contains(&i) {
                c == '-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

/// A found link: the hardware input, the start of it whose connections reach the box, and the box.
#[derive(Clone, Debug)]
struct Found {
    key: ProfileKey,
    start: String,
    action: String,
}

/// What a link's box says.
struct LinkState {
    kind: InputType,
    id: i64,
    axis_mode: String,
    /// `axis_scaling` (1.0 when not an axis link).
    scaling: f64,
    inverted: bool,
}

/// The control a `Map to Logical Device` box names in its settings, as saved (its uid not read).
fn saved_control(action: &Element) -> Option<(InputType, i64)> {
    let id: i64 = property_text(action, "logical-input-id")?
        .trim()
        .parse()
        .ok()?;
    let kind = InputType::from_name(&property_text(action, "logical-input-type")?).ok()?;
    Some((kind, id))
}

/// The Logical Device's controls with their uids (`LayoutWorld::logical_uids`).
pub(crate) type Uids<'a> = &'a [(InputType, i64, String)];

/// The control a `Map to Logical Device` box names: the one its `logical-input-uid` names when
/// the Logical Device has it (the box follows a renumbered control), else its saved type and
/// number.
fn named_control(action: &Element, uids: Uids<'_>) -> Option<(InputType, i64)> {
    let by_uid = property_text(action, "logical-input-uid")
        .filter(|u| !u.is_empty())
        .and_then(|uid| {
            uids.iter()
                .find(|(_, _, u)| *u == uid)
                .map(|(kind, id, _)| (*kind, *id))
        });
    by_uid.or_else(|| saved_control(action))
}

/// `<property>`'s value set in place; false when the action has no such property.
fn set_property(action: &mut Element, name: &str, value: &str) -> bool {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag != "property" || p.child("name").and_then(Element::text).as_deref() != Some(name) {
            continue;
        }
        for v in &mut p.children {
            if let Node::Element(v) = v {
                if v.tag == "value" {
                    v.set_text(value);
                    return true;
                }
            }
        }
    }
    false
}

/// Every `Map to Logical Device` box that `wanted` accepts and a start of a hardware input
/// reaches (the Logical Device's own inputs are left out: a control that writes itself or another
/// would loop), in profile order, each box once per input.
fn linked(model: &ProfileModel, wanted: &dyn Fn(&Element) -> bool) -> Vec<Found> {
    let logical = normalize_uuid(gremlin_core::event::UUID_LOGICAL_DEVICE);
    let graph = FlowGraph::of(model.document());
    let mut found: Vec<Found> = Vec::new();
    for input in model.inputs() {
        if normalize_uuid(&input.device_id) == logical {
            continue;
        }
        let key = ProfileKey::of(input);
        for binding in &input.bindings {
            for reached in graph.reach(&[binding.id.as_str()]) {
                let Some(action) = model.action(&reached) else {
                    continue;
                };
                if action.attribute("type") != Some(TAG) || !wanted(action) {
                    continue;
                }
                if found.iter().any(|f| f.key == key && f.action == reached) {
                    continue;
                }
                found.push(Found {
                    key: key.clone(),
                    start: binding.id.clone(),
                    action: reached,
                });
            }
        }
    }
    found
}

/// Delete of a Logical Device control (09 S26): every `Map to Logical Device` box a hardware
/// start reaches that writes this control (the one its uid names) is deleted with its
/// connections; the boxes after it stay (16 S9). The caller makes it one step ([`ProfileModel::
/// record_step`], or the page's `edit_step`).
pub(crate) fn detach_logical_links(
    model: &mut ProfileModel,
    kind: InputType,
    id: i64,
    uids: Uids<'_>,
) -> Result<(), Refusal> {
    let mut doomed: Vec<String> = linked(model, &|a| named_control(a, uids) == Some((kind, id)))
        .into_iter()
        .map(|f| f.action)
        .collect();
    doomed.sort();
    doomed.dedup();
    if doomed.is_empty() {
        return Ok(());
    }
    let doomed: Vec<&str> = doomed.iter().map(String::as_str).collect();
    model.delete_boxes(&doomed, &[])
}

/// The input and OSC uid a record names (`uuid.UUID(guid)`); `None` for a bad guid, type or id.
fn record_key(record: &Value) -> Option<(ProfileKey, Option<String>)> {
    let guid = record["guid"]
        .as_str()
        .map_or_else(|| record["guid"].to_string(), str::to_owned);
    if !is_uuid(&guid) {
        return None;
    }
    let kind = type_of_value(&record["src_type"])?;
    let id = match &record["src_id"] {
        Value::Array(pair) => {
            let scan = pair.first()?.as_i64()?;
            let ext = pair.get(1).and_then(Value::as_bool).unwrap_or(false);
            i64::from(ext) << 8 | scan
        }
        other => other.as_i64()?,
    };
    let osc_uid = if is_osc(&guid) {
        record["osc_uid"]
            .as_str()
            .filter(|u| !u.is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    let mode = record["mode"]
        .as_str()
        .map_or_else(|| record["mode"].to_string(), str::to_owned);
    Some((ProfileKey::new(&guid, kind, id, &mode), osc_uid))
}

/// The Logical Device control a record writes.
fn record_control(record: &Value) -> Option<(InputType, i64)> {
    Some((
        type_of_value(&record["logical_type"])?,
        record["logical_id"].as_i64()?,
    ))
}

/// The settings of a new link's box: the record's control (its uid from `uid_of`) and its axis or
/// button settings, with the label and activation mode the box was made with.
fn link_settings(
    created: &Element,
    record: &Value,
    (kind, id): (InputType, i64),
    uids: Uids<'_>,
) -> Element {
    let mut node = Element::new("action");
    node.set_attribute("type", TAG);
    let prop = gremlin_core::profile_model::actions::property;
    let mut push = |p: Element| node.children.push(Node::Element(p));
    push(prop("int", "logical-input-id", &id.to_string()));
    push(prop("input_type", "logical-input-type", kind.name()));
    let uid = uids
        .iter()
        .find(|(k, i, _)| *k == kind && *i == id)
        .map(|(_, _, uid)| uid.clone());
    if let Some(uid) = uid {
        push(prop("string", "logical-input-uid", &uid));
    }
    if kind == InputType::JoystickAxis {
        let mode = record["axis_mode"].as_str().unwrap_or("absolute");
        let scale = record.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
        push(prop(
            "axis_mode",
            "axis-mode",
            &gremlin_core::pytext::lower(mode),
        ));
        push(prop("float", "axis-scaling", &float_repr(scale)));
    }
    if kind == InputType::JoystickButton {
        let invert = record
            .get("invert")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        push(prop("bool", "button-inverted", py_bool(invert)));
    }
    for name in ["action-label", "activation-mode"] {
        if let Some(p) = created.elements().find(|p| {
            p.tag == "property" && p.child("name").and_then(Element::text).as_deref() == Some(name)
        }) {
            push(p.clone());
        }
    }
    node
}

/// Assign Hardware (16 S134): for each record, a Map to Logical Device box connected from the
/// hardware control's first start after that start's other connections, the start made when the
/// control has none; a control already linked in the record's mode is left as it is. A record
/// that names no input or control is skipped. `env` was read before the profile's lock (R7);
/// `uids` are the Logical Device's controls with their uids, read before the lock. Makes no step: the caller's `edit_step` does.
pub(crate) fn add_logical_links(
    model: &mut ProfileModel,
    records: &[Value],
    env: &CreateEnv,
    uids: Uids<'_>,
) -> Result<(), Refusal> {
    let editor = installed();
    for record in records {
        let (Some((key, osc_uid)), Some(control)) = (record_key(record), record_control(record))
        else {
            continue;
        };
        let wanted = |a: &Element| named_control(a, uids) == Some(control);
        if linked(model, &wanted).iter().any(|f| f.key == key) {
            continue;
        }
        // An OSC input takes its uid at once.
        model.get_or_create_input(&key);
        if let Some(uid) = osc_uid {
            model.set_input_osc_uid(&key, &uid);
        }
        let start = match model.starts_of(&key).into_iter().next() {
            Some(start) => start,
            None => model.add_start(&key, key.input_type)?,
        };
        let (made, _) = model.add_box_after(&start, OUT, TAG, env)?;
        let created = model
            .action(&made)
            .cloned()
            .unwrap_or_else(|| Element::new("action"));
        model.set_box_settings(&made, &link_settings(&created, record, control, uids))?;
        if let Some(editor) = &editor {
            editor.start_new_box(model, &made);
        }
    }
    Ok(())
}

/// Assign Hardware turned off: for each record, the box of its link and its connections go, the
/// boxes after it stay (16 S9). Of several links from the input to the control, the last one of
/// the first start that has one. A record with no such link is skipped. The control is matched
/// by the one its box's uid names. Makes no step.
pub(crate) fn remove_logical_links(
    model: &mut ProfileModel,
    records: &[Value],
    uids: Uids<'_>,
) -> Result<(), Refusal> {
    for record in records {
        let (Some((key, _)), Some(control)) = (record_key(record), record_control(record)) else {
            continue;
        };
        let mut mine = linked(model, &|a| named_control(a, uids) == Some(control));
        mine.retain(|f| f.key == key);
        let Some(start) = mine.first().map(|f| f.start.clone()) else {
            continue;
        };
        let Some(last) = mine.iter().rev().find(|f| f.start == start) else {
            continue;
        };
        model.delete_boxes(&[last.action.as_str()], &[])?;
    }
    Ok(())
}

/// The profile's links, for the Logical Device page.
pub struct ProfileLinks {
    profile: Rc<dyn ProfileModels>,
    rows: Arc<LogicalDeviceRows>,
    osc: Rc<dyn OscRefs>,
    /// The last `links_for` answer.
    held: RefCell<Vec<Found>>,
}

impl ProfileLinks {
    pub fn new(
        profile: Rc<dyn ProfileModels>,
        rows: Arc<LogicalDeviceRows>,
        osc: Rc<dyn OscRefs>,
    ) -> Self {
        Self {
            profile,
            rows,
            osc,
            held: RefCell::default(),
        }
    }

    /// The control a link's box writes, as the XML reader resolved it.
    fn state(&self, action: &Element) -> Option<LinkState> {
        let (saved_type, saved_id) = saved_control(action)?;
        let uid = property_text(action, "logical-input-uid").unwrap_or_default();
        let (ident, _) = self
            .rows
            .resolve_reference(Some(&uid), Some(saved_type), Some(saved_id));
        let (kind, id) = ident.map_or((saved_type, saved_id), |i| (i.kind, i.id));
        let mut state = LinkState {
            kind,
            id,
            axis_mode: "absolute".into(),
            scaling: 1.0,
            inverted: false,
        };
        if kind == InputType::JoystickAxis {
            state.axis_mode = property_text(action, "axis-mode")
                .map_or_else(|| "absolute".into(), |m| gremlin_core::pytext::lower(&m));
            state.scaling = property_text(action, "axis-scaling")
                .and_then(|s| gremlin_core::pyfloat::python_float(&s))
                .unwrap_or(1.0);
        }
        if kind == InputType::JoystickButton {
            state.inverted = property_text(action, "button-inverted")
                .is_some_and(|b| gremlin_core::pytext::lower(b.trim()) == "true");
        }
        Some(state)
    }

    /// Every `Map to Logical Device` box a hardware input's start reaches that writes this control.
    fn find(&self, model: &ProfileModel, kind: InputType, id: i64) -> Vec<Found> {
        linked(model, &|action| {
            self.state(action)
                .is_some_and(|s| s.kind == kind && s.id == id)
        })
    }

    fn src_id(key: &ProfileKey) -> SrcId {
        if key.input_type == InputType::Keyboard {
            SrcId::Key(key.input_id & 0xFF, key.input_id >> 8 == 1)
        } else {
            SrcId::Num(key.input_id)
        }
    }

    /// The link record of one writer for the page (`op` "remove" is what Remove takes).
    fn record(&self, model: &ProfileModel, found: &Found, op: &str) -> Value {
        let mut out = Map::new();
        let key = &found.key;
        out.insert("op".into(), json!(op));
        out.insert("guid".into(), json!(normalize_uuid(&key.device_id)));
        out.insert("src_type".into(), json!(type_value(key.input_type)));
        out.insert(
            "src_id".into(),
            match Self::src_id(key) {
                SrcId::Num(n) => json!(n),
                SrcId::Key(scan, ext) => json!([scan, ext]),
            },
        );
        out.insert("mode".into(), json!(key.mode));
        if let Some(s) = model.action(&found.action).and_then(|a| self.state(a)) {
            out.insert("logical_type".into(), json!(type_value(s.kind)));
            out.insert("logical_id".into(), json!(s.id));
            out.insert("axis_mode".into(), json!(s.axis_mode));
            let scale = if s.scaling == 0.0 { 1.0 } else { s.scaling };
            out.insert("scale".into(), json!(scale));
            out.insert("invert".into(), json!(s.inverted));
        }
        if is_osc(&key.device_id) {
            let uid = model
                .input(key)
                .and_then(|i| i.osc_uid.clone())
                .filter(|u| !u.is_empty())
                .or_else(|| self.osc.uid_of(key.input_type, key.input_id));
            out.insert("osc_uid".into(), json!(uid));
        }
        Value::Object(out)
    }

    /// The action, else `None` (a GremlinError logged for an id the
    /// library lacks).
    fn action_id(model: &ProfileModel, id: &str) -> Option<String> {
        if id.is_empty() || !is_uuid(id) {
            return None;
        }
        let wanted = normalize_uuid(id);
        let found = model
            .library()
            .iter()
            .filter_map(|a| a.attribute("id"))
            .find(|a| normalize_uuid(a) == wanted)
            .map(str::to_owned);
        if found.is_none() {
            gremlin_core::osc_rows::RowError::new(format!(
                "Invalid key for library action: {wanted}"
            ));
        }
        found
    }

    /// One setting of a link's action; nothing when the action lacks it (an attribute its XML never writes).
    fn set(&self, id: &str, name: &str, value: &str) {
        with(&*self.profile, |model| {
            let Some(model) = model else { return };
            if let Some(found) = Self::action_id(model, id) {
                model.edit_action(&found, |a| set_property(a, name, value));
            }
        });
    }
}

impl LogicalLinks for ProfileLinks {
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource> {
        with(&*self.profile, |model| {
            let Some(model) = model else {
                self.held.borrow_mut().clear();
                return Vec::new();
            };
            let found = self.find(model, kind, id);
            let rows: Vec<LinkSource> = found
                .iter()
                .enumerate()
                .filter_map(|(handle, f)| {
                    let state = self.state(model.action(&f.action)?)?;
                    Some(LinkSource {
                        handle,
                        device_id: normalize_uuid(&f.key.device_id),
                        kind: f.key.input_type,
                        id: Self::src_id(&f.key),
                        mode: f.key.mode.clone(),
                        action_id: normalize_uuid(&f.action),
                        axis_mode: if kind == InputType::JoystickAxis {
                            state.axis_mode
                        } else {
                            String::new()
                        },
                        axis_scaling: state.scaling,
                        button_inverted: state.inverted,
                    })
                })
                .collect();
            *self.held.borrow_mut() = found;
            rows
        })
    }

    fn link_record(&self, handle: usize, op: &str) -> Value {
        let found = self.held.borrow().get(handle).cloned();
        let Some(found) = found else {
            return Value::Null;
        };
        with(&*self.profile, |model| {
            model.map_or(Value::Null, |m| self.record(m, &found, op))
        })
    }

    fn action_exists(&self, id: &str) -> bool {
        with(&*self.profile, |model| {
            model.is_some_and(|m| Self::action_id(m, id).is_some())
        })
    }

    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        let found = with(&*self.profile, |model| {
            model.and_then(|m| Self::action_id(m, id))
        });
        if found.is_none() {
            return Ok(());
        }
        let mode = gremlin_core::pytext::lower(mode);
        if mode != "absolute" && mode != "relative" {
            let made =
                gremlin_core::osc_rows::RowError::new("Invalid AxisMode in lookup".to_owned());
            return Err(PageError::Refused(made.to_string()));
        }
        self.set(id, "axis-mode", &mode);
        Ok(())
    }

    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.set(id, "axis-scaling", &float_repr(scale));
    }

    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.set(id, "button-inverted", py_bool(inverted));
    }
}
