// SPDX-License-Identifier: GPL-3.0-only

//! The page fake's inputs as a real version 17 profile, and the program's facts its can't-send
//! cases need, so the rows' small paths come from core (`SummaryView::row_paths`, 16 S116-S122)
//! as `backends/layout_profile/paths.rs` asks for them, not from a copy in the fake.
//!
//! Each binding of the fake (`sequences[i]`) is a `<binding>` connected to one box per leaf, in
//! the leaf order; a leaf `[tag, label, dest]` is a box of the kind `tag` whose settings make the
//! program name it `dest` (a Map to vJoy's device and control, a Map to Keyboard's keys, a
//! Change Mode's mode, a Speech text, a Map to Mouse button). A setup's `scan.cant` names the
//! vJoy devices an input can't send to ("No vJoy 2"): its Map to vJoy controls on those devices
//! are the ones the facts don't list.

use std::collections::BTreeSet;

use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_xml::{read, Profile};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;
use serde_json::Value;

use super::FIn;

/// The keys the setups name, with their scan codes (none is extended).
const KEYS: [(&str, u32); 3] = [("A", 30), ("B", 48), ("C", 46)];

/// What a vJoy driver has: 8 axes, 128 buttons, 4 hats (vJoy's most).
const VJOY_AXES: u32 = 8;
const VJOY_BUTTONS: u32 = 128;
const VJOY_HATS: u32 = 4;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn property(kind: &str, name: &str, value: &str) -> String {
    format!(
        "<property type=\"{kind}\"><name>{name}</name><value>{}</value></property>",
        escape(value)
    )
}

/// `vJoy <device> <Button|Axis|Hat> <control>`.
fn vjoy_target(dest: &str) -> Option<(u32, Kind, u32)> {
    let mut words = dest.split(' ');
    if words.next() != Some("vJoy") {
        return None;
    }
    let device = words.next()?.parse().ok()?;
    let kind = match words.next()? {
        "Button" => Kind::Button,
        "Axis" => Kind::Axis,
        "Hat" => Kind::Hat,
        _ => return None,
    };
    let control = words.next()?.parse().ok()?;
    words.next().is_none().then_some((device, kind, control))
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::Axis => "axis",
        Kind::Hat => "hat",
        _ => "button",
    }
}

/// The box of one leaf: its kind and the settings that make the program name it `dest`.
fn box_xml(id: &str, tag: &str, dest: &str) -> String {
    let settings = match tag {
        "map-to-vjoy" => vjoy_target(dest).map_or_else(String::new, |(device, kind, control)| {
            [
                property("int", "vjoy-device-id", &device.to_string()),
                property("int", "vjoy-input-id", &control.to_string()),
                property("input_type", "vjoy-input-type", kind_word(kind)),
            ]
            .concat()
        }),
        "map-to-keyboard" => dest
            .split(" + ")
            .filter_map(|name| KEYS.iter().find(|(key, _)| *key == name))
            .map(|(_, scan)| {
                format!(
                    "<input>{}{}</input>",
                    property("int", "scan-code", &scan.to_string()),
                    property("bool", "is-extended", "False")
                )
            })
            .collect(),
        "change-mode" => format!(
            "{}<target-mode>{}</target-mode>",
            property("string", "change-type", "Switch"),
            property("string", "name", dest)
        ),
        "text-to-speech" => property("string", "text", dest),
        "map-to-mouse" if dest != "Motion" => [
            property("string", "mode", "Button"),
            property("string", "button", dest),
        ]
        .concat(),
        _ => String::new(),
    };
    format!(
        "<action id=\"{}\" type=\"{}\">{settings}</action>",
        escape(id),
        escape(tag)
    )
}

/// A binding's id: the control, its mode and its place among the control's bindings, so the
/// same binding keeps its id from one step to the next.
fn binding_id(input: &FIn, at: usize) -> String {
    format!(
        "{}-{}-{}-{}",
        input.kind.name(),
        input.id,
        input.mode,
        at + 1
    )
}

fn leaves(binding: &Value) -> Vec<(String, String)> {
    binding["leaves"]
        .as_array()
        .map(|leaves| {
            leaves
                .iter()
                .map(|l| {
                    (
                        l[0].as_str().unwrap_or("").to_owned(),
                        l[2].as_str().unwrap_or("").to_owned(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The fake's inputs as a version 17 profile, read by the program's reader.
pub(crate) fn profile_of(inputs: &[FIn], modes: &[String]) -> Profile {
    let mut text_inputs = String::new();
    let mut library = String::new();
    for input in inputs {
        let behavior = match input.kind {
            InputType::JoystickAxis => "axis",
            InputType::JoystickHat => "hat",
            _ => "button",
        };
        let mut bindings = String::new();
        for (at, binding) in input.seqs.iter().enumerate() {
            let id = binding_id(input, at);
            let mut connects = String::new();
            for (n, (tag, dest)) in leaves(binding).iter().enumerate() {
                let box_id = format!("{id}.{}", n + 1);
                connects.push_str(&format!(
                    "<connect id=\"{}\" to=\"{}\"/>",
                    escape(&format!("{box_id}-in")),
                    escape(&box_id)
                ));
                library.push_str(&box_xml(&box_id, tag, dest));
            }
            bindings.push_str(&format!(
                "<binding id=\"{}\"><behavior>{behavior}</behavior>{connects}</binding>",
                escape(&id)
            ));
        }
        text_inputs.push_str(&format!(
            "<input><device-id>{}</device-id><input-type>{}</input-type><mode>{}</mode>\
             <input-id>{}</input-id>{bindings}</input>",
            escape(&input.device),
            input.kind.name(),
            escape(&input.mode),
            input.id
        ));
    }
    let mut names: Vec<&str> = modes.iter().map(String::as_str).collect();
    for input in inputs {
        if !names.contains(&input.mode.as_str()) {
            names.push(&input.mode);
        }
    }
    let modes: String = names
        .iter()
        .map(|m| format!("<mode>{}</mode>", escape(m)))
        .collect();
    let text = format!(
        "<profile version=\"17\"><inputs>{text_inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode></settings><library>{library}</library>\
         <modes>{modes}</modes><scripts/><devices/></profile>"
    );
    read(&text).unwrap_or_else(|e| panic!("the fake's profile reads: {e:?}\n{text}"))
}

/// The program's facts for the fake's rows: every vJoy is there with all its controls, but the
/// Map to vJoy controls of an input whose `scan.cant` names their device ("No vJoy 2").
pub(crate) struct PageFacts {
    missing: BTreeSet<(u32, Kind, u32)>,
}

impl PageFacts {
    pub(crate) fn of(inputs: &[FIn]) -> Self {
        let mut missing = BTreeSet::new();
        for input in inputs {
            let Some(cant) = input.scan.get("cant").and_then(Value::as_object) else {
                continue;
            };
            let texts: Vec<&str> = cant.values().filter_map(Value::as_str).collect();
            for binding in &input.seqs {
                for (tag, dest) in leaves(binding) {
                    let Some((device, kind, control)) =
                        vjoy_target(&dest).filter(|_| tag == "map-to-vjoy")
                    else {
                        continue;
                    };
                    // "vJoy 2" names vJoy 2, not vJoy 20.
                    let named = format!("vJoy {device}");
                    let says = |t: &&str| {
                        t.match_indices(&named).any(|(at, _)| {
                            !t[at + named.len()..].starts_with(|c: char| c.is_ascii_digit())
                        })
                    };
                    if texts.iter().any(says) {
                        missing.insert((device, kind, control));
                    }
                }
            }
        }
        Self { missing }
    }

    fn ids(&self, vjoy: u32, kind: Kind) -> BTreeSet<u32> {
        let most = match kind {
            Kind::Axis => VJOY_AXES,
            Kind::Hat => VJOY_HATS,
            Kind::Button => VJOY_BUTTONS,
            Kind::Key => 0,
        };
        (1..=most)
            .filter(|c| !self.missing.contains(&(vjoy, kind, *c)))
            .collect()
    }
}

impl Facts for PageFacts {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str, held: &str) -> String {
        held.to_owned()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, vjoy: u32) -> Claim {
        Claim {
            buttons: self.ids(vjoy, Kind::Button),
            axes: self.ids(vjoy, Kind::Axis),
            hats: self.ids(vjoy, Kind::Hat),
            ..Claim::default()
        }
    }
    fn vjoy_driver_ids(&self, vjoy: u32, kind: Kind) -> BTreeSet<u32> {
        self.ids(vjoy, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        KEYS.iter()
            .find(|(_, scan)| *scan == scan_code && !extended)
            .map_or_else(String::new, |(name, _)| (*name).to_owned())
    }
}

impl UsageFacts for PageFacts {}
