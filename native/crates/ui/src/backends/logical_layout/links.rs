// SPDX-License-Identifier: GPL-3.0-only

//! The `Map to Logical Device` links in the open profile's bindings (Python
//! `_LogicalPageBackend._links_for`, `links_for`, `_link_record`, `_add_link`, `_remove_link`,
//! `detach_links`, `_action_by_id` and the writers' settings), over [`ProfileModel`].
//!
//! A link's control is the one its saved uid names now (a uid the Logical Device lacks keeps
//! the saved type and number), as Python's `_from_xml` read it. A link's action XML is what
//! Python's `to_xml(True)` writes (`ActionRules::write`), so an Undo puts back exactly the
//! action that was taken out, under a new id.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::profile_model::actions::et_tostring;
use gremlin_core::profile_model::{
    normalize_uuid, CreateEnv, InputKey as ProfileKey, ItemRef, ProfileModel, WriteCtx, WriteEnv,
    Written,
};
use gremlin_core::profile_xml::{parse_element, py_bool, Binding, Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::wiring::property_text;
use serde_json::{json, Map, Value};

use super::{is_osc, LogicalLinks};
use crate::binding_pages::control_layout::{Raise, Res};
use crate::binding_pages::logical_layout::{LinkSource, SrcId};

const TAG: &str = "map-to-logical-device";
/// The Root action's list (Python's selector "children").
const ROOT_LIST: &str = "actions";

/// The open profile, for the links (`ProfileHost::with_open`; `None` with no profile).
pub trait ProfileModels {
    /// Calls `f` once with the open profile.
    fn with_profile(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>));
}

/// OSC's rows as an Assign Hardware link names an OSC input (`osc_persist`).
pub trait OscRefs {
    /// `resolve_osc_reference(uid, type, number)`: the input's current (type, number) and
    /// uid; `None` when OSC's file lacks it (never re-targeted by number).
    fn resolve(
        &self,
        uid: Option<&str>,
        kind: InputType,
        id: i64,
    ) -> Option<(InputType, i64, String)>;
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

fn kind_of_text(text: &str) -> InputType {
    InputType::from_name(text).unwrap_or(InputType::Invalid)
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

/// A found link: the input, its binding's Root and the action.
#[derive(Clone, Debug)]
struct Found {
    key: ProfileKey,
    root: String,
    action: String,
}

/// What a link's action says (Python's object state after `_from_xml`).
struct LinkState {
    kind: InputType,
    id: i64,
    axis_mode: String,
    /// `axis_scaling` (1.0 when not an axis link).
    scaling: f64,
    inverted: bool,
}

/// The rows' answers for [`ActionRules::write`]: a uid's control now, a control's uid.
struct RowsEnv<'a>(&'a LogicalDeviceRows);

impl WriteEnv for RowsEnv<'_> {
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.0
            .identifier_of_uid(uid)
            .map(|i| (i.kind.name().to_owned(), i.id))
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.0.uid_of(InputType::from_name(kind).ok()?, number)
    }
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

/// The element without the white space a pretty file put between its children (Python
/// writes a virtual button from its values, with none).
fn compact(element: &Element) -> Element {
    let mut out = element.clone();
    let has_elements = out.elements().next().is_some();
    out.children = out
        .children
        .iter()
        .filter_map(|n| match n {
            Node::Element(e) => Some(Node::Element(compact(e))),
            Node::Text(t) if has_elements && t.trim().is_empty() => None,
            other => Some(other.clone()),
        })
        .collect();
    out
}

/// The profile's links, for the Logical Device page.
pub struct ProfileLinks {
    profile: Rc<dyn ProfileModels>,
    rows: Arc<LogicalDeviceRows>,
    osc: Rc<dyn OscRefs>,
    /// The last `links_for` answer (`self._links`).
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

    /// The control a link's action writes, as `_from_xml` resolved it.
    fn state(&self, action: &Element) -> Option<LinkState> {
        let saved_id: i64 = property_text(action, "logical-input-id")?
            .trim()
            .parse()
            .ok()?;
        let saved_type =
            InputType::from_name(&property_text(action, "logical-input-type")?).ok()?;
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

    /// `_links_for(kind, id)`: every input but the Logical Device's own, each binding, each
    /// `Map to Logical Device` in its Root that writes this control.
    fn find(&self, model: &ProfileModel, kind: InputType, id: i64) -> Vec<Found> {
        let logical = normalize_uuid(gremlin_core::event::UUID_LOGICAL_DEVICE);
        let mut found = Vec::new();
        for input in model.inputs() {
            if normalize_uuid(&input.device_id) == logical {
                continue;
            }
            let key = ProfileKey::of(input);
            for binding in &input.bindings {
                let Some(kids) = model.container(&binding.root_action, ROOT_LIST) else {
                    continue;
                };
                for kid in kids {
                    let Some(action) = model.action(&kid) else {
                        continue;
                    };
                    if action.attribute("type") != Some(TAG) {
                        continue;
                    }
                    if self
                        .state(action)
                        .is_some_and(|s| s.kind == kind && s.id == id)
                    {
                        found.push(Found {
                            key: key.clone(),
                            root: binding.root_action.clone(),
                            action: kid,
                        });
                    }
                }
            }
        }
        found
    }

    fn src_id(key: &ProfileKey) -> SrcId {
        if key.input_type == InputType::Keyboard {
            SrcId::Key(key.input_id & 0xFF, key.input_id >> 8 == 1)
        } else {
            SrcId::Num(key.input_id)
        }
    }

    /// `_link_record(item, action, op, binding)`, through `_record_out`.
    fn record(&self, model: &ProfileModel, found: &Found, op: &str) -> Value {
        let mut out = Map::new();
        let action = model.action(&found.action);
        let state = action.and_then(|a| self.state(a));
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
        if let Some(s) = &state {
            out.insert("logical_type".into(), json!(type_value(s.kind)));
            out.insert("logical_id".into(), json!(s.id));
            out.insert("axis_mode".into(), json!(s.axis_mode));
            let scale = if s.scaling == 0.0 { 1.0 } else { s.scaling };
            out.insert("scale".into(), json!(scale));
            out.insert("invert".into(), json!(s.inverted));
        }
        let input = model.input(key);
        if is_osc(&key.device_id) {
            let uid = input
                .and_then(|i| i.osc_uid.clone())
                .filter(|u| !u.is_empty())
                .or_else(|| self.osc.uid_of(key.input_type, key.input_id));
            out.insert("osc_uid".into(), json!(uid));
        }
        let place = input.and_then(|i| {
            i.bindings
                .iter()
                .position(|b| b.root_action == found.root)
                .map(|n| (n, &i.bindings[n]))
        });
        if let (Some((index, binding)), Some(kids)) =
            (place, model.container(&found.root, ROOT_LIST))
        {
            out.insert("binding_index".into(), json!(index));
            out.insert(
                "behavior".into(),
                json!(type_value(kind_of_text(&binding.behavior))),
            );
            out.insert("alone".into(), json!(kids.len() == 1));
            out.insert(
                "child_index".into(),
                json!(kids
                    .iter()
                    .position(|k| *k == found.action)
                    .unwrap_or(kids.len())),
            );
            if let Some(button) = &binding.virtual_button {
                out.insert(
                    "virtual_button".into(),
                    json!(et_tostring(&compact(button))),
                );
            }
            if let Some(action) = action {
                out.insert("action".into(), json!(self.action_text(model, action)));
            }
        }
        Value::Object(out)
    }

    /// `ElementTree.tostring(action.to_xml(True))`.
    fn action_text(&self, model: &ProfileModel, action: &Element) -> String {
        match self.written(model, action) {
            Some(node) => et_tostring(&node),
            None => et_tostring(&compact(action)),
        }
    }

    /// Python's `to_xml()` of the action as it loads (`ActionRules::write`); `None`: no rules
    /// or Python couldn't load it.
    fn written(&self, model: &ProfileModel, action: &Element) -> Option<Element> {
        let rules = model.rules()?;
        let has = |id: &str| model.action(id).is_some();
        let env = RowsEnv(&self.rows);
        let ctx = WriteCtx {
            has_action: &has,
            env: &env,
        };
        match rules.write(&compact(action), &ctx) {
            Written::Node(node) => Some(node),
            _ => None,
        }
    }

    /// Takes one link's action out of its Root; the Root's binding goes too when that was its
    /// last action (`detach_links` / `_remove_link`).
    fn take_out(model: &mut ProfileModel, key: &ProfileKey, root: &str, index: usize) {
        let Ok(child) = model.remove_action(root, ROOT_LIST, index) else {
            return;
        };
        model.release(&[child]);
        if model
            .container(root, ROOT_LIST)
            .is_some_and(|kids| kids.is_empty())
        {
            let place = model
                .input(key)
                .and_then(|i| i.bindings.iter().position(|b| b.root_action == root));
            if let Some(place) = place {
                let _ = model.remove_binding(key, place);
            }
            model.release(&[root.to_owned()]);
        }
    }

    /// The input a record names (`uuid.UUID(guid)`, the OSC input by its uid); `None` where
    /// Python gave up.
    fn record_key(&self, record: &Value) -> Option<(ProfileKey, Option<String>)> {
        let guid = record["guid"]
            .as_str()
            .map_or_else(|| record["guid"].to_string(), str::to_owned);
        if !is_uuid(&guid) {
            return None;
        }
        let mut kind = type_of_value(&record["src_type"])?;
        let mut id = match &record["src_id"] {
            Value::Array(pair) => {
                let scan = pair.first()?.as_i64()?;
                let ext = pair.get(1).and_then(Value::as_bool).unwrap_or(false);
                i64::from(ext) << 8 | scan
            }
            other => other.as_i64()?,
        };
        let mut osc_uid = None;
        if is_osc(&guid) {
            let uid = record["osc_uid"].as_str().filter(|u| !u.is_empty());
            let (k, i, u) = self.osc.resolve(uid, kind, id)?;
            (kind, id, osc_uid) = (k, i, Some(u));
        }
        let mode = record["mode"]
            .as_str()
            .map_or_else(|| record["mode"].to_string(), str::to_owned);
        Some((ProfileKey::new(&guid, kind, id, &mode), osc_uid))
    }

    /// The new link's action: the record's own XML under the new id when it has one and it
    /// loads, else the created action set to the record's control and settings.
    fn link_action(
        &self,
        model: &ProfileModel,
        created: &Element,
        record: &Value,
        kind: InputType,
        id: i64,
    ) -> Element {
        let id_text = created.attribute("id").unwrap_or_default().to_owned();
        if let Some(text) = record["action"].as_str().filter(|t| !t.is_empty()) {
            if let Ok(mut node) = parse_element(text) {
                node.set_attribute("id", &id_text);
                if let Some(written) = self.written(model, &node) {
                    return written;
                }
            }
        }
        let mut node = Element::new("action");
        node.set_attribute("id", &id_text);
        node.set_attribute("type", TAG);
        let prop = gremlin_core::profile_model::actions::property;
        node.children.push(Node::Element(prop(
            "int",
            "logical-input-id",
            &id.to_string(),
        )));
        node.children.push(Node::Element(prop(
            "input_type",
            "logical-input-type",
            kind.name(),
        )));
        if let Some(uid) = self.rows.uid_of(kind, id) {
            node.children
                .push(Node::Element(prop("string", "logical-input-uid", &uid)));
        }
        if kind == InputType::JoystickAxis {
            let mode = record["axis_mode"].as_str().unwrap_or("absolute");
            let scale = record.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
            node.children.push(Node::Element(prop(
                "axis_mode",
                "axis-mode",
                &gremlin_core::pytext::lower(mode),
            )));
            node.children.push(Node::Element(prop(
                "float",
                "axis-scaling",
                &float_repr(scale),
            )));
        }
        if kind == InputType::JoystickButton {
            let invert = record
                .get("invert")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            node.children.push(Node::Element(prop(
                "bool",
                "button-inverted",
                py_bool(invert),
            )));
        }
        // The label and activation mode the new action was made with.
        for name in ["action-label", "activation-mode"] {
            if let Some(p) = created.elements().find(|p| {
                p.tag == "property"
                    && p.child("name").and_then(Element::text).as_deref() == Some(name)
            }) {
                node.children.push(Node::Element(p.clone()));
            }
        }
        node
    }

    fn add(&self, model: &mut ProfileModel, record: &Value) -> bool {
        // An OSC input takes its uid at once (Python's `item.osc_uid = osc_uid`).
        let Some((key, osc_uid)) = self.record_key(record) else {
            return false;
        };
        let src_type = key.input_type;
        model.get_or_create_input(&key);
        if let Some(uid) = osc_uid.filter(|u| !u.is_empty()) {
            model.set_input_osc_uid(&key, &uid);
        }
        let Some(logical_type) = type_of_value(&record["logical_type"]) else {
            return false;
        };
        let Some(logical_id) = record["logical_id"].as_i64() else {
            return false;
        };
        if self
            .find(model, logical_type, logical_id)
            .iter()
            .any(|f| f.key == key)
        {
            return false;
        }
        let index = record["binding_index"].as_i64();
        let mut behavior = type_of_value(&record["behavior"]).unwrap_or(src_type);
        let virtual_button = record["virtual_button"]
            .as_str()
            .filter(|_| {
                behavior == InputType::JoystickButton
                    && matches!(src_type, InputType::JoystickAxis | InputType::JoystickHat)
            })
            .and_then(|text| parse_element(text).ok());
        if behavior != src_type && virtual_button.is_none() {
            behavior = src_type;
        }
        let bindings: Vec<Binding> = model
            .input(&key)
            .map(|i| i.bindings.clone())
            .unwrap_or_default();
        let alone = record["alone"].as_bool().unwrap_or(false);
        let existing = index
            .and_then(|i| usize::try_from(i).ok())
            .filter(|i| !alone && *i < bindings.len())
            .filter(|i| kind_of_text(&bindings[*i].behavior) == behavior)
            .map(|i| bindings[i].root_action.clone());
        let Some(made) = model.create_action(
            TAG,
            behavior,
            Some(&ItemRef::Input(key.clone())),
            true,
            &CreateEnv::default(),
        ) else {
            return false;
        };
        let Some(created) = model.action(&made).cloned() else {
            return false;
        };
        let action = self.link_action(model, &created, record, logical_type, logical_id);
        model.add_action(action);
        match existing {
            Some(root) => {
                let kids = model.container(&root, ROOT_LIST).unwrap_or_default();
                let at = record["child_index"].as_i64().map_or(kids.len(), |i| {
                    usize::try_from(i.max(0)).unwrap_or(0).min(kids.len())
                });
                let _ = model.insert_action(&root, ROOT_LIST, Some(at), &made);
            }
            None => {
                let root = model.add_binding(&key);
                let count = model.input(&key).map_or(0, |i| i.bindings.len());
                let last = count.saturating_sub(1);
                let _ = model.remove_binding(&key, last);
                let place =
                    index.map_or(last, |i| usize::try_from(i.max(0)).unwrap_or(0).min(last));
                let _ = model.insert_binding(
                    &key,
                    place,
                    Binding {
                        root_action: root.clone(),
                        behavior: behavior.name().to_owned(),
                        virtual_button,
                    },
                );
                let _ = model.insert_action(&root, ROOT_LIST, None, &made);
            }
        }
        true
    }

    fn remove(&self, model: &mut ProfileModel, record: &Value) -> bool {
        let Some((key, _)) = self.record_key(record) else {
            return false;
        };
        let Some(input) = model.input(&key) else {
            return false;
        };
        let (Some(logical_type), Some(logical_id)) = (
            type_of_value(&record["logical_type"]),
            record["logical_id"].as_i64(),
        ) else {
            return false;
        };
        let roots: Vec<String> = input
            .bindings
            .iter()
            .map(|b| b.root_action.clone())
            .collect();
        for root in roots {
            let Some(kids) = model.container(&root, ROOT_LIST) else {
                continue;
            };
            for index in (0..kids.len()).rev() {
                let Some(action) = model.action(&kids[index]) else {
                    continue;
                };
                if action.attribute("type") != Some(TAG) {
                    continue;
                }
                if self
                    .state(action)
                    .is_some_and(|s| s.kind == logical_type && s.id == logical_id)
                {
                    Self::take_out(model, &key, &root, index);
                    return true;
                }
            }
        }
        false
    }

    /// `_action_by_id(id)`: the action, else `None` (a GremlinError logged for an id the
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

    /// One setting of a link's action; nothing when the action lacks it (Python set an
    /// attribute its XML never writes).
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
            let rows = found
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

    fn add_link(&mut self, record: &Value) -> bool {
        with(&*self.profile, |model| {
            model.is_some_and(|m| self.add(m, record))
        })
    }

    fn remove_link(&mut self, record: &Value) -> bool {
        with(&*self.profile, |model| {
            model.is_some_and(|m| self.remove(m, record))
        })
    }

    fn detach_links(&mut self, kind: InputType, id: i64) -> Vec<Value> {
        with(&*self.profile, |model| {
            let Some(model) = model else {
                return Vec::new();
            };
            let mut records = Vec::new();
            for found in self.find(model, kind, id) {
                records.push(self.record(model, &found, "remove"));
                let Some(kids) = model.container(&found.root, ROOT_LIST) else {
                    continue;
                };
                if let Some(index) = kids.iter().position(|k| *k == found.action) {
                    Self::take_out(model, &found.key, &found.root, index);
                }
            }
            records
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
            return Err(Raise::new("GremlinError", &made.to_string()));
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
