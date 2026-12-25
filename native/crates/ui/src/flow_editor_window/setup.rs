// SPDX-License-Identifier: GPL-3.0-only

//! The Setup panel (16 S62, S63; 13 S169): the tree of every device with its controls, the
//! Keyboard's bound keys (USER 11 a), the Logical Device, the modes and the outputs, with the
//! filters **All**, **Bound** and **No actions** and the Find box; and the one reading of a
//! control's text (R5): `"<InputType::name()> <profile file id>"`, a key's id `extended << 8 |
//! scan code`, the device its `normalize_uuid` guid.

use std::collections::HashSet;

use gremlin_core::device_class::{DeviceKind, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use gremlin_core::device_match::{self, Candidate};
use gremlin_core::event::{InputId, InputType};
use gremlin_core::flow::Hidden; // V-CORE-SAVE (view contract 2.2)
use gremlin_core::health::Facts;
use gremlin_core::modules;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel};
use gremlin_core::profile_xml::Profile;
use gremlin_core::pytext;
use gremlin_core::references::{input_label, input_to_ui_string, IdKey};
use gremlin_core::usages::UsageFacts;
use serde_json::{json, Value};

use crate::backends::flow_editor::{SetupControl, SetupSource};
use crate::backends::hardware_layout::{ControlNames, NamedControl};
use crate::binding_pages::keyboard_layout::DEVICE_NAME as KEYBOARD_DEVICE_NAME;

/// The Setup tree's filters (13 S169: `all`, `bound`, `notBound`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Bound,
    NotBound,
}

impl Filter {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "all" => Some(Self::All),
            "bound" => Some(Self::Bound),
            "notBound" => Some(Self::NotBound),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Bound => "bound",
            Self::NotBound => "notBound",
        }
    }
}

/// What the Setup panel shows.
#[derive(Clone, Debug, Default)]
pub struct SetupState {
    pub filter: Filter,
    pub find: String,
    /// The selected row's id.
    pub selected: String,
}

/// R5: a control's text read back: its type and its profile file id.
pub fn parse_control(text: &str) -> Option<(InputType, i64)> {
    let (word, id) = text.trim().rsplit_once(' ')?;
    let kind = InputType::from_name(word.trim()).ok()?;
    if kind == InputType::Invalid {
        return None;
    }
    Some((kind, id.trim().parse().ok()?))
}

/// R5: a control's text.
pub fn control_text(kind: InputType, id: i64) -> String {
    format!("{} {id}", kind.name())
}

/// A control as it is shown, by the one rule the forms use (`EditorWorld::input_label`, the
/// lead's choice, 21:59): `references::input_label` ("Button 3", "X Axis", a key's name), for
/// the Setup tree, the status bar, the titles, Fits and `show_control`'s match by name alike;
/// "Key 30" for a key the keyboard layout has no name for. `device` is not part of the rule.
pub fn control_label(facts: &dyn Facts, _device: &str, kind: InputType, id: i64) -> String {
    let key = if kind == InputType::Keyboard {
        IdKey::Key(id & 0xFF, (id >> 8) & 1 == 1)
    } else {
        IdKey::Num(id)
    };
    match input_to_ui_string(facts, kind, &key) {
        Some(label) => label,
        None if kind == InputType::Keyboard => format!("Key {id}"),
        None => input_label(facts, kind, &key),
    }
}

/// A device's shown name by the one rule (02 S151); the Keyboard and the Logical Device by
/// their own names.
pub fn device_name(facts: &dyn Facts, guid: &str, held: &str) -> String {
    let guid = normalize_uuid(guid);
    if guid == UUID_KEYBOARD {
        return "Keyboard".to_owned();
    }
    if guid == UUID_LOGICAL_DEVICE {
        return "Logical Device".to_owned();
    }
    let name = facts.device_name(&guid, held);
    if !name.trim().is_empty() {
        name
    } else if !held.trim().is_empty() {
        held.to_owned()
    } else {
        guid
    }
}

/// The name the profile keeps for a device ("" when none).
pub fn held_name(profile: &Profile, guid: &str) -> String {
    let guid = normalize_uuid(guid);
    profile
        .devices
        .iter()
        .find(|d| normalize_uuid(&d.device_id) == guid)
        .map(|d| d.device_name.clone())
        .unwrap_or_default()
}

/// The controls of the profile that have a binding: (device, control text).
pub fn bound_controls(profile: &Profile) -> HashSet<(String, String)> {
    profile
        .inputs
        .iter()
        .filter(|input| !input.bindings.is_empty())
        .filter_map(|input| {
            let kind = InputType::from_name(&input.input_type).ok()?;
            let id = input.input_id.trim().parse().ok()?;
            Some((normalize_uuid(&input.device_id), control_text(kind, id)))
        })
        .collect()
}

/// One device's controls as the tree lists them.
pub struct TreeDevice {
    pub guid: String,
    pub name: String,
    pub plugged: bool,
    pub controls: Vec<SetupControl>,
    /// The Keyboard: only its bound keys are listed, and never under No actions.
    pub keyboard: bool,
}

/// Every device of the tree: the program's devices, then the profile's devices that aren't
/// plugged in (their bound controls), then the Keyboard's bound keys (USER 11 a). A device
/// lists only the controls its input module claims (03 S13, 16 S62: `source.gate`, the input
/// gate's own check); a bound control the module doesn't claim is not listed, as the Device
/// Bindings page lists claimed controls only.
pub fn tree_devices(
    source: &SetupSource,
    model: &ProfileModel,
    facts: &dyn Facts,
) -> Vec<TreeDevice> {
    let profile = model.document();
    let mut out: Vec<TreeDevice> = source
        .devices
        .iter()
        .map(|d| TreeDevice {
            guid: normalize_uuid(&d.guid),
            name: d.name.clone(),
            plugged: d.plugged,
            controls: d
                .controls
                .iter()
                .filter(|c| claimed(source, &d.guid, c.input_type, c.index))
                .cloned()
                .collect(),
            keyboard: false,
        })
        .collect();
    let mut keys = Vec::new();
    for input in profile.inputs.iter().filter(|i| !i.bindings.is_empty()) {
        let guid = normalize_uuid(&input.device_id);
        let (Ok(kind), Ok(id)) = (
            InputType::from_name(&input.input_type),
            input.input_id.trim().parse::<i64>(),
        ) else {
            continue;
        };
        if guid == UUID_LOGICAL_DEVICE {
            continue;
        }
        let control = SetupControl {
            input_type: kind,
            index: u32::try_from(id).unwrap_or(0),
            label: control_label(facts, &guid, kind, id),
        };
        if guid != UUID_KEYBOARD && !claimed(source, &guid, kind, control.index) {
            continue;
        }
        if guid == UUID_KEYBOARD {
            if !keys.iter().any(|k: &SetupControl| k.index == control.index) {
                keys.push(control);
            }
            continue;
        }
        let at = match out.iter().position(|d| d.guid == guid) {
            Some(at) => at,
            None => {
                out.push(TreeDevice {
                    name: device_name(facts, &guid, &held_name(profile, &guid)),
                    guid,
                    plugged: false,
                    controls: Vec::new(),
                    keyboard: false,
                });
                out.len() - 1
            }
        };
        let device = &mut out[at];
        if !device
            .controls
            .iter()
            .any(|c| c.input_type == kind && c.index == control.index)
        {
            device.controls.push(control);
        }
    }
    keys.sort_by_key(|k| k.index);
    out.push(TreeDevice {
        guid: UUID_KEYBOARD.to_owned(),
        name: "Keyboard".to_owned(),
        plugged: true,
        controls: keys,
        keyboard: true,
    });
    out
}

/// Whether the device's input module claims the control (03 S13).
fn claimed(source: &SetupSource, guid: &str, kind: InputType, index: u32) -> bool {
    source.gate.allows(guid, kind, &InputId::Index(index))
}

fn kind_word(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "axis",
        InputType::JoystickHat => "hat",
        InputType::Keyboard => "key",
        _ => "button",
    }
}

/// The group a control is listed under, with the order of the groups.
fn group_of(kind: InputType) -> (usize, &'static str) {
    match kind {
        InputType::JoystickAxis => (0, "Axes"),
        InputType::JoystickButton => (1, "Buttons"),
        InputType::JoystickHat => (2, "Hats"),
        InputType::Keyboard => (3, "Keys"),
        _ => (4, "Other"),
    }
}

pub(super) fn matches(find: &str, texts: &[&str]) -> bool {
    let find = pytext::casefold(find.trim());
    find.is_empty() || texts.iter().any(|t| pytext::casefold(t).contains(&find))
}

/// Whether the view hides the device as a whole (devices compared with `normalize_uuid`).
fn hidden_device(hidden: &Hidden, guid: &str) -> bool {
    let guid = normalize_uuid(guid);
    hidden.devices.iter().any(|d| normalize_uuid(d) == guid)
}

/// Whether the Overview shows a control: its device and the control itself are both checked.
fn control_on(hidden: &Hidden, guid: &str, control: &str) -> bool {
    let guid = normalize_uuid(guid);
    !hidden_device(hidden, &guid)
        && !hidden
            .controls
            .iter()
            .any(|(d, c)| normalize_uuid(d) == guid && c == control)
}

/// A tri-state check from the number of checked parts among `total` (nothing to check: on).
fn tri(on: usize, total: usize) -> &'static str {
    if total == 0 || on == total {
        "on"
    } else if on == 0 {
        "off"
    } else {
        "some"
    }
}

/// A device's check, worked out from all its controls (16 S62; view contract 2.6).
fn device_check(hidden: &Hidden, guid: &str, controls: &[SetupControl]) -> &'static str {
    if hidden_device(hidden, guid) {
        return "off";
    }
    let on = controls
        .iter()
        .filter(|c| {
            control_on(
                hidden,
                guid,
                &control_text(c.input_type, i64::from(c.index)),
            )
        })
        .count();
    tri(on, controls.len())
}

/// The Unbound group's checks (view contract 2.6): each mode group gets `"id":
/// "unbound-mode/<mode>"` and a check, the group a tri-state check.
fn unbound_checks(unbound: &mut Value, hidden: &Hidden) {
    let mut on = 0;
    let modes = unbound["modes"]
        .as_array_mut()
        .map(std::mem::take)
        .unwrap_or_default();
    let modes: Vec<Value> = modes
        .into_iter()
        .map(|mut m| {
            let name = m["mode"].as_str().unwrap_or_default().to_owned();
            let shown = !hidden.unbound && !hidden.unbound_modes.contains(&name);
            on += usize::from(shown);
            m["id"] = json!(format!("unbound-mode/{name}"));
            m["check"] = json!(if shown { "on" } else { "off" });
            m
        })
        .collect();
    unbound["check"] = json!(if hidden.unbound {
        "off"
    } else {
        tri(on, modes.len())
    });
    unbound["modes"] = json!(modes);
}

/// A device's (or the Logical Device's) groups of rows, after the filter and Find.
#[allow(
    clippy::too_many_arguments,
    reason = "one device's tree, as the panel reads it"
)]
fn groups(
    state: &SetupState,
    guid: &str,
    device_name: &str,
    controls: &[SetupControl],
    keyboard: bool,
    bound: &HashSet<(String, String)>,
    renamed: &HashSet<String>,
    checks: Option<&Hidden>,
) -> Vec<Value> {
    let mut rows: Vec<(usize, &'static str, Value)> = Vec::new();
    for c in controls {
        let control = control_text(c.input_type, i64::from(c.index));
        let is_bound = keyboard || bound.contains(&(guid.to_owned(), control.clone()));
        let shown = match state.filter {
            Filter::All => true,
            Filter::Bound => is_bound,
            Filter::NotBound => !is_bound && !keyboard,
        };
        if !shown || !matches(&state.find, &[&c.label, &control, device_name]) {
            continue;
        }
        let (order, title) = group_of(c.input_type);
        rows.push((
            order,
            title,
            json!({
                "id": format!("{guid}/{control}"),
                "device": guid,
                "control": control,
                "label": c.label,
                "bound": is_bound,
                "nameable": owned_control(guid, device_name, c.input_type, i64::from(c.index), &c.label).is_some(),
                "renamed": renamed.contains(&control),
                "kind": kind_word(c.input_type),
                "index": c.index,
            }),
        ));
    }
    rows.sort_by_key(|(order, _, row)| (*order, row["index"].as_u64().unwrap_or(0)));
    let mut out: Vec<Value> = Vec::new();
    let mut at = 0;
    while at < rows.len() {
        let title = rows[at].1;
        let mut group: Vec<Value> = rows[at..]
            .iter()
            .take_while(|(_, t, _)| *t == title)
            .map(|(_, _, row)| row.clone())
            .collect();
        at += group.len();
        let mut one = json!({"title": format!("{title} ({})", group.len())});
        if let Some(hidden) = checks {
            for row in &mut group {
                let on = control_on(hidden, guid, row["control"].as_str().unwrap_or_default());
                row["check"] = json!(if on { "on" } else { "off" });
            }
            // The group's check is worked out from all its controls, not only the listed ones.
            let all: Vec<bool> = controls
                .iter()
                .filter(|c| group_of(c.input_type).1 == title)
                .map(|c| {
                    control_on(
                        hidden,
                        guid,
                        &control_text(c.input_type, i64::from(c.index)),
                    )
                })
                .collect();
            one["id"] = json!(format!("{guid}#{title}"));
            one["check"] = json!(if hidden_device(hidden, guid) {
                "off"
            } else {
                tri(all.iter().filter(|on| **on).count(), all.len())
            });
        }
        one["rows"] = json!(group);
        out.push(one);
    }
    out
}

/// `setup_json` (2.1).
pub fn setup_json(
    state: &SetupState,
    source: &SetupSource,
    model: &ProfileModel,
    facts: &dyn UsageFacts,
    own: Option<&ControlNames>,
    checks: Option<&Hidden>,
) -> Value {
    let profile = model.document();
    let bound = bound_controls(profile);
    let devices: Vec<Value> = tree_devices(source, model, facts)
        .iter()
        .filter_map(|d| {
            let (controls, renamed) = with_own_names(own, &d.guid, &d.name, &d.controls);
            let groups = groups(
                state, &d.guid, &d.name, &controls, d.keyboard, &bound, &renamed, checks,
            );
            (!groups.is_empty()).then(|| {
                let mut device = json!({
                    "id": format!("{}/", d.guid),
                    "device": d.guid,
                    "name": d.name,
                    "plugged": d.plugged,
                    "groups": groups,
                });
                if let Some(hidden) = checks {
                    device["check"] = json!(device_check(hidden, &d.guid, &d.controls));
                }
                device
            })
        })
        .collect();
    let logical_name = "Logical Device";
    let mut logical = json!({
        "id": format!("{UUID_LOGICAL_DEVICE}/"),
        "name": logical_name,
        "groups": groups(
            state,
            UUID_LOGICAL_DEVICE,
            logical_name,
            &source.logical,
            false,
            &bound,
            &HashSet::new(),
            checks,
        ),
    });
    if let Some(hidden) = checks {
        logical["check"] = json!(device_check(hidden, UUID_LOGICAL_DEVICE, &source.logical));
    }
    let modes: Vec<Value> = model
        .mode_list()
        .iter()
        .filter(|m| matches(&state.find, &[&m.name]))
        .map(|m| {
            let mut row = json!({
                "id": format!("mode/{}", m.name),
                "name": m.name,
                "label": mode_heading(model, &m.name),
            });
            if let Some(hidden) = checks {
                let on = !hidden.modes.contains(&m.name);
                row["check"] = json!(if on { "on" } else { "off" });
            }
            row
        })
        .collect();
    let outputs: Vec<Value> = source
        .outputs
        .iter()
        .filter(|o| matches(&state.find, &[&o.name, &o.id]))
        .map(|o| json!({"id": format!("output/{}", o.id), "name": o.name}))
        .collect();
    let mut tree = json!({
        "filter": state.filter.name(),
        "find": state.find,
        "selected": state.selected,
        "devices": devices,
        "logical": logical,
        "modes": modes,
        "outputs": outputs,
        "overview": checks.is_some(),
    });
    if let Some(hidden) = checks {
        // The Modes heading's check: from all the profile's modes, not only those Find lists.
        let all = model.mode_list();
        let on = all
            .iter()
            .filter(|m| !hidden.modes.contains(&m.name))
            .count();
        tree["modesCheck"] = json!(tri(on, all.len()));
    }
    // The Unbound group (64 a, 70 a): drawn last, after Outputs; left out when nothing is unbound.
    if let Some(unbound) = super::unbound::group_json(model, facts, &state.find) {
        let mut unbound = unbound;
        if let Some(hidden) = checks {
            unbound_checks(&mut unbound, hidden);
        }
        tree["unbound"] = unbound;
    }
    tree
}

/// What `show_control` found for a device and a control (R5's text or its shown name).
pub enum Lookup {
    /// The device's id and the control's text.
    One(String, String),
    Missing(String),
    Several(String),
}

/// `show_control`'s look-up (13 S124, S162): the device's id and the control text when `device`
/// (an id, or a shown name by the one device match, `device_match::find`) and `control` name
/// one control, else the sentence and its code.
pub fn find_control(
    source: &SetupSource,
    model: &ProfileModel,
    facts: &dyn Facts,
    device: &str,
    control: &str,
) -> Lookup {
    let devices = tree_devices(source, model, facts);
    let mut candidates: Vec<Candidate> = devices
        .iter()
        .map(|d| Candidate::new(&d.guid, &[&d.name]))
        .collect();
    for kind in [DeviceKind::Keyboard, DeviceKind::LogicalDevice] {
        let (Some(guid), name) = (kind.fixed_id(), kind.display_name()) else {
            continue;
        };
        if !candidates.iter().any(|c| c.guid == guid) {
            candidates.push(Candidate::new(guid, &[name]));
        }
    }
    let matched = device_match::find(&candidates, device);
    let guid = match &matched {
        device_match::Found::One(guid) => guid.clone(),
        // An id nothing here lists (an unplugged stick the profile binds) still names its
        // controls the old way; a name no device has is the missing device.
        device_match::Found::Missing if device_match::is_id(device) => normalize_uuid(device),
        other => {
            let (text, code) = device_match::refusal(other, device.trim())
                .unwrap_or_else(|| (format!("No device called '{device}'."), "not_found"));
            return if code == "bad_args" {
                Lookup::Several(text)
            } else {
                Lookup::Missing(text)
            };
        }
    };
    let found = devices.iter().find(|d| d.guid == guid);
    let name = found.map_or_else(
        || device_name(facts, &guid, &held_name(model.document(), &guid)),
        |d| d.name.clone(),
    );
    let not_found = || Lookup::Missing(format!("No control {control} on {name}."));
    if let Some((kind, id)) = parse_control(control) {
        let text = control_text(kind, id);
        let listed = found.is_some_and(|d| {
            d.controls
                .iter()
                .any(|c| c.input_type == kind && i64::from(c.index) == id)
        });
        let logical = guid == UUID_LOGICAL_DEVICE;
        // Every key can be shown (the tree lists only the bound ones, USER 11 a).
        if listed || guid == UUID_KEYBOARD || logical {
            return Lookup::One(guid, text);
        }
        return not_found();
    }
    let Some(device) = found else {
        return not_found();
    };
    let wanted = pytext::casefold(control.trim());
    let named: Vec<&SetupControl> = device
        .controls
        .iter()
        .filter(|c| pytext::casefold(c.label.trim()) == wanted)
        .collect();
    match named.as_slice() {
        [] => not_found(),
        [one] => Lookup::One(guid, control_text(one.input_type, i64::from(one.index))),
        several => {
            let texts: Vec<String> = several
                .iter()
                .map(|c| control_text(c.input_type, i64::from(c.index)))
                .collect();
            Lookup::Several(format!(
                "{} controls on {name} are called {control}: {}.",
                several.len(),
                texts.join(", ")
            ))
        }
    }
}

/// A mode row's label in the Setup tree (16 S69's words): "Mode <name>", or "Mode <name> ·
/// inherits from <parent>".
pub fn mode_heading(model: &ProfileModel, mode: &str) -> String {
    match super::chart::mode_parent(model, mode) {
        Some(parent) => format!("Mode {mode} · inherits from {parent}"),
        None => format!("Mode {mode}"),
    }
}

/// LG19: a control as the one owner of names knows it (`names`: a joystick's button, axis or
/// hat, or a Keyboard key); None for anything the owner keeps no name for. `device_name` is the
/// name the device is shown by, `system` the control's system name ("Button 3").
pub fn owned_control(
    device: &str,
    device_name: &str,
    kind: InputType,
    id: i64,
    system: &str,
) -> Option<NamedControl> {
    let guid = normalize_uuid(device);
    let (guid, device_name, key) = match kind {
        InputType::JoystickButton | InputType::JoystickAxis | InputType::JoystickHat
            if guid != UUID_KEYBOARD
                && guid != UUID_LOGICAL_DEVICE
                && guid != normalize_uuid(modules::UUID_OSC)
                && !guid.is_empty() =>
        {
            (
                guid,
                device_name.to_owned(),
                format!("{}:{id}", kind_word(kind)),
            )
        }
        InputType::Keyboard => {
            // The profile's key id is `extended << 8 | scan code`; the owner's is the claim's.
            let key = modules::key_id(u32::try_from(id & 0xFF).unwrap_or(0), (id >> 8) & 1 == 1);
            (
                UUID_KEYBOARD.to_owned(),
                KEYBOARD_DEVICE_NAME.to_owned(),
                format!("key:{key}"),
            )
        }
        _ => return None,
    };
    Some(NamedControl {
        guid,
        key,
        device_name,
        system: system.to_owned(),
    })
}

/// The Setup tree's controls with the name the person gave each laid over its system name, and
/// which ones are renamed (their control text).
fn with_own_names(
    own: Option<&ControlNames>,
    guid: &str,
    device_name: &str,
    controls: &[SetupControl],
) -> (Vec<SetupControl>, HashSet<String>) {
    let mut renamed = HashSet::new();
    let Some(own) = own else {
        return (controls.to_vec(), renamed);
    };
    let named = controls
        .iter()
        .map(|c| {
            let mut c = c.clone();
            let found = owned_control(
                guid,
                device_name,
                c.input_type,
                i64::from(c.index),
                &c.label,
            )
            .map(|n| own.name(&n))
            .filter(|n| !n.is_empty());
            if let Some(name) = found {
                renamed.insert(control_text(c.input_type, i64::from(c.index)));
                c.label = name;
            }
            c
        })
        .collect();
    (named, renamed)
}
