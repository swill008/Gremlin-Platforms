// SPDX-License-Identifier: GPL-3.0-only

//! The output kinds' values (contract 3.2, 3.6): Map to vJoy (device, output), Map to Xbox (pad, target), Map to
//! Mouse (mode, button, speeds). Their words are the row chips' (`action_destination`), split into parts; the vJoy
//! list's states are the card's claim cut (`output_devices::claimed_ids`, 05 S118) and Health's Used twice rule
//! (`health::used_twice`, read through `ValueFacts::in_use`, 6.2), so the grey row, Health's list and hint 3 agree.

use std::collections::{BTreeSet, HashSet};

use serde_json::{json, Value};

use gremlin_core::action_registry::BoxValue;
use gremlin_core::binding_summary::action_destination;
use gremlin_core::dest_text::NOT_CLAIMED;
use gremlin_core::event::InputType;
use gremlin_core::health::{self, control_label, Row, Target};
use gremlin_core::modules::{kind_of, Kind};
use gremlin_core::output_devices::{claimed_ids, DriverIds};
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::profile_xml::Element;
use gremlin_core::references::{self, IdKey};

use super::super::{CallCx, RustEditorBackend};
use super::{table, Choice, ChoiceState, Seg, ValueFacts, JOINER};
use crate::editor_error::EditorError;

/// A Map to vJoy's target: device, input type (a key drives a button, as `vjoy_dest` reads it) and control.
fn vjoy_target(action: &Element) -> (i64, InputType, i64) {
    let int = |key: &str| {
        table::read("map-to-vjoy", key, action)
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
    };
    let input_type = table::read("map-to-vjoy", "vjoy_input_type", action)
        .and_then(|v| v.as_str().and_then(|s| InputType::from_name(s).ok()))
        .map_or(InputType::JoystickButton, |t| {
            if t == InputType::Keyboard {
                InputType::JoystickButton
            } else {
                t
            }
        });
    (int("device"), input_type, int("output"))
}

/// The device's words as the row chips name it: its output module's name, else "vJoy N".
fn device_words(facts: &ValueFacts, device: i64) -> String {
    let name = u32::try_from(device)
        .map(|id| facts.usage().vjoy_module_name(id))
        .unwrap_or_default();
    if name.is_empty() {
        format!("vJoy {device}")
    } else {
        name
    }
}

/// A destination's two parts at the row chips' joiner.
fn split(dest: &str) -> (String, String) {
    match dest.split_once(JOINER) {
        Some((first, rest)) => (first.to_owned(), rest.to_owned()),
        None => (dest.to_owned(), String::new()),
    }
}

fn value<'a>(values: &'a [BoxValue], key: &str) -> Option<&'a BoxValue> {
    values.iter().find(|v| v.key == key)
}

pub(super) fn segments(values: &[BoxValue], action: &Element, facts: &ValueFacts) -> Vec<Seg> {
    let tag = action.attribute("type").unwrap_or_default();
    let f = facts.usage();
    let mut out = Vec::new();
    let mut push = |key: &str, text: String, red: bool| {
        if let (Some(v), false) = (value(values, key), text.is_empty()) {
            out.push(Seg::of(v, text).red(red));
        }
    };
    match tag {
        "map-to-vjoy" => {
            let (device, input_type, id) = vjoy_target(action);
            let Some(kind) = kind_of(input_type) else {
                return Vec::new();
            };
            if health::vjoy_cant_send(f, device, kind, id).is_some() {
                // The chips write "⚠ vJoy 1 Button 9"; the box marks the output part red instead.
                let claim = u32::try_from(device)
                    .map(|d| f.vjoy_claim(d))
                    .unwrap_or_default();
                push("device", format!("vJoy {device}"), false);
                push(
                    "output",
                    control_label(&claim, Some(kind), id, &|_, _| None),
                    true,
                );
            } else {
                let (first, rest) = split(&action_destination(f, action, JOINER));
                push("device", first, false);
                push("output", rest, false);
            }
        }
        "map-to-xbox" => {
            let pad = table::read(tag, "pad", action)
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            let (first, rest) = split(&action_destination(f, action, JOINER));
            push("pad", first, health::xbox_cant_send(f, pad).is_some());
            push("target", rest, false);
        }
        _ => {
            // Map to Mouse: the mode, then the button or the speeds (only what applies now).
            for v in values {
                if let Some(seg) = table::segment(v, action, facts) {
                    let seg = if v.key == "button" {
                        // The chips' words for the button ("WheelUp").
                        let dest = action_destination(f, action, JOINER);
                        Seg::of(v, dest)
                    } else {
                        seg
                    };
                    out.push(seg);
                }
            }
        }
    }
    out
}

/// The driver's ids of one device by kind, or None when the driver doesn't list it (turned off, or no ids of any
/// kind): the card's own `available` rule.
fn driver_of(facts: &ValueFacts, device: u32) -> Option<DriverIds> {
    let f = facts.usage();
    if f.vjoy_off(device) {
        return None;
    }
    let ids = DriverIds {
        axes: f.vjoy_driver_ids(device, Kind::Axis),
        buttons: f.vjoy_driver_ids(device, Kind::Button),
        hats: f.vjoy_driver_ids(device, Kind::Hat),
    };
    let listed = !(ids.axes.is_empty() && ids.buttons.is_empty() && ids.hats.is_empty());
    listed.then_some(ids)
}

fn ids_of(ids: &DriverIds, kind: Kind) -> BTreeSet<u32> {
    match kind {
        Kind::Axis => ids.axes.clone(),
        Kind::Hat => ids.hats.clone(),
        _ => ids.buttons.clone(),
    }
}

/// A control as the record names it: "<device> · <control>" ("Test Stick · Button 3"; round 3 ruling 3).
fn control_words(facts: &ValueFacts, row: &Row) -> String {
    let input_type = InputType::from_name(&row.input_type).unwrap_or(InputType::JoystickButton);
    let id = row
        .input_id
        .parse::<i64>()
        .map_or_else(|_| IdKey::Text(row.input_id.clone()), IdKey::Num);
    let control = references::input_label(facts.usage(), input_type, &id);
    format!("{}{JOINER}{control}", row.device_name)
}

fn control_key(row: &Row) -> (String, String, String) {
    (
        gremlin_core::modules::guid_key(&row.device_guid),
        row.input_type.clone(),
        row.input_id.clone(),
    )
}

/// The other controls that send to `target` in a mode this box runs in (inheritance counted: the rows hold a copy
/// in each child mode that runs the binding), each once, in row order. Health's Used twice groups are the rule's one
/// owner; this only reads them (6.2).
/// A vJoy output as Health's Used twice names it (`health::declared`'s shape: the type by name).
fn used_target(device: i64, input_type: InputType, id: i64) -> Target {
    Target::Vjoy(
        device,
        references::type_name(references::type_number(input_type)),
        id,
    )
}

pub(super) fn used_by(facts: &ValueFacts, box_id: &str, target: &Target) -> Vec<String> {
    let id = normalize_uuid(box_id);
    let own: Vec<&Row> = facts
        .rows
        .iter()
        .filter(|r| r.path.first().is_some_and(|p| normalize_uuid(p) == id))
        .collect();
    let modes: HashSet<&str> = own.iter().map(|r| r.mode.as_str()).collect();
    let controls: HashSet<(String, String, String)> = own.iter().map(|r| control_key(r)).collect();
    let mut names: Vec<String> = Vec::new();
    for group in facts
        .in_use
        .iter()
        .filter(|g| g.target == *target && modes.contains(g.mode.as_str()))
    {
        for row in group.rows.iter().filter_map(|&i| facts.rows.get(i)) {
            if controls.contains(&control_key(row)) {
                continue;
            }
            let name = control_words(facts, row);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// Several names as hint 3's note joins them (S263): ", " and the last with " and ".
pub(super) fn and_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The quick list of a vJoy device's outputs for the box's kind (3.6): every id the driver gives, else the module's
/// claimed ids, in number order, and the box's own output where it is; each Normal, Used or NotClaimed.
fn vjoy_outputs(cx: &CallCx<'_>, facts: &ValueFacts) -> Result<Vec<Choice>, EditorError> {
    let (device, input_type, current) = cx.with_settings(|_, a| Ok(vjoy_target(a)))?;
    let kind = kind_of(input_type).unwrap_or(Kind::Button);
    let Ok(dev) = u32::try_from(device) else {
        return Ok(Vec::new());
    };
    let f = facts.usage();
    let claim = f.vjoy_claim(dev);
    let driver = driver_of(facts, dev);
    let claimed = claimed_ids(&claim, driver.as_ref(), kind);
    let mut listed = match &driver {
        Some(ids) => ids_of(ids, kind),
        None => claimed.clone(),
    };
    if let Ok(own) = u32::try_from(current) {
        if own > 0 {
            listed.insert(own);
        }
    }
    let type_word = match kind {
        Kind::Axis => "Axis",
        Kind::Hat => "Hat",
        _ => "Button",
    };
    Ok(listed
        .into_iter()
        .map(|n| {
            let id = i64::from(n);
            let text = control_label(&claim, Some(kind), id, &|_, _| None);
            let mut choice = Choice::normal(json!(id), text, id == current);
            // "vJoy 1 Button 2": the tooltips name the output by its number (3.6).
            let named = format!("vJoy {device} {type_word} {id}");
            if !claimed.contains(&n) {
                choice.state = ChoiceState::NotClaimed;
                choice.note = NOT_CLAIMED.to_owned();
                choice.tip = not_claimed_tip(&named);
            } else {
                let users = used_by(
                    facts,
                    &cx.record.action,
                    &used_target(device, input_type, id),
                );
                if !users.is_empty() {
                    let who = and_list(&users);
                    choice.state = ChoiceState::Used;
                    choice.note = format!("used by {who}");
                    choice.tip =
                        format!("{named} is used by {who}. Two controls may overwrite each other.");
                }
            }
            choice
        })
        .collect())
}

/// The tooltip of an output the module doesn't claim (16 S328).
fn not_claimed_tip(named: &str) -> String {
    format!("{named} isn't claimed. Claim it in Output Module Setup first.")
}

pub(super) fn choices(
    cx: &CallCx<'_>,
    value: &BoxValue,
    facts: &ValueFacts,
) -> Result<Vec<Choice>, EditorError> {
    match (cx.record.tag.as_str(), value.key) {
        ("map-to-vjoy", "device") => {
            let (device, _, _) = cx.with_settings(|_, a| Ok(vjoy_target(a)))?;
            let mut ids = facts.vjoy_devices.clone();
            if let Ok(own) = u32::try_from(device) {
                if own > 0 && !ids.contains(&own) {
                    ids.push(own);
                    ids.sort_unstable();
                }
            }
            Ok(ids
                .into_iter()
                .map(|id| {
                    let id = i64::from(id);
                    Choice::normal(json!(id), device_words(facts, id), id == device)
                })
                .collect())
        }
        ("map-to-vjoy", _) => vjoy_outputs(cx, facts),
        ("map-to-xbox", "pad") => {
            let now = cx.with_settings(|_, a| {
                Ok(table::read("map-to-xbox", "pad", a).and_then(|v| v.as_i64()))
            })?;
            Ok(cx
                .backend
                .xbox()?
                .pad_choices(cx)?
                .into_iter()
                .map(|(pad, label)| Choice::normal(json!(pad), label, Some(pad) == now))
                .collect())
        }
        _ => {
            let calls = cx.backend.xbox()?;
            let now = calls.target(cx)?;
            Ok(calls
                .target_choices(cx)?
                .into_iter()
                .map(|(stored, label)| Choice::normal(json!(stored), label, stored == now))
                .collect())
        }
    }
}

/// One output value into the draft. A vJoy output the module doesn't claim is refused with its tooltip's sentence
/// (answer 6; question 1 a: the settings window keeps listing the claimed outputs only, as today).
pub(super) fn write(
    backend: &RustEditorBackend,
    cx: &CallCx<'_>,
    value: &BoxValue,
    to: &Value,
    facts: &ValueFacts,
) -> Result<(), EditorError> {
    match (cx.record.tag.as_str(), value.key) {
        ("map-to-vjoy", "output") => {
            let id = to
                .as_i64()
                .ok_or_else(|| EditorError::BadValue(format!("{to} is not an output number")))?;
            // The list's own states decide, so the box and its list never disagree.
            let row = vjoy_outputs(cx, facts)?
                .into_iter()
                .find(|c| c.value == json!(id));
            match row {
                Some(c) if c.state == ChoiceState::NotClaimed => Err(EditorError::Refused(c.tip)),
                Some(_) => table::write(backend, cx, value, &json!(id)),
                None => Err(EditorError::BadValue(format!(
                    "{id} is not an output of this vJoy device"
                ))),
            }
        }
        ("map-to-xbox", "target") => {
            let text = to
                .as_str()
                .ok_or_else(|| EditorError::BadValue(format!("{to} is not an Xbox target")))?;
            backend.xbox()?.set_target(cx, text).map(|_| ())
        }
        _ => table::write(backend, cx, value, to),
    }
}
