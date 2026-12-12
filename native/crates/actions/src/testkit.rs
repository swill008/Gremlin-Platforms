// SPDX-License-Identifier: GPL-3.0-only

//! Test helpers for the container and Logical Device ports: inline profiles, and a probe
//! action that writes its value to a vJoy 1 output as a plain Map to vJoy does.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputId, InputType, InputValue, Value};
use gremlin_core::keys::KeyLayout;
use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
use gremlin_core::profile_xml::{read, Element, Profile};
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, BuildContext, LogicalDevice,
    Wiring,
};

/// The Test Stick of test/behaviour/profiles.
pub const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

pub fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action of `tag`; `body` is its inner XML.
pub fn action(id: &str, tag: &str, body: &str) -> String {
    format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
}

pub fn ids(tag: &str, children: &[&str]) -> String {
    let inner: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    format!("<{tag}>{inner}</{tag}>")
}

pub fn root(id: &str, children: &[&str]) -> String {
    action(
        id,
        "root",
        &format!(
            "{}{}",
            ids("actions", children),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    )
}

/// A probe writing vJoy 1 input `output` with `activation`.
pub fn probe(id: &str, output: u32, activation: &str) -> String {
    action(
        id,
        "probe",
        &format!(
            "{}{}",
            prop("int", "output", &output.to_string()),
            prop("activation-mode", "activation-mode", activation)
        ),
    )
}

/// One binding: (device, input type, input id, root id), in mode Default.
pub type In<'a> = (&'a str, &'a str, &'a str, &'a str);

pub fn profile(inputs: &[In<'_>], library: &[String]) -> Profile {
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    for (device, kind, id, root) in inputs {
        xml.push_str(&format!(
            "<input><device-id>{device}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{id}</input-id><action-configuration>\
             <root-action>{root}</root-action><behavior>{kind}</behavior>\
             </action-configuration></input>"
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library {
        xml.push_str(a);
    }
    xml.push_str("</library><modes><mode>Default</mode><mode>Other</mode></modes></profile>");
    read(&xml).unwrap()
}

/// Writes the value it gets to vJoy 1 input `output` (button, axis or hat by the value).
struct Probe {
    output: u32,
    activation: Activation,
}

impl Action for Probe {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        let write = match value.current {
            InputValue::Button(p) => VJoyWrite::Button(self.output, p),
            InputValue::Axis(v) => VJoyWrite::Axis(self.output, v),
            InputValue::Hat(d) => VJoyWrite::Hat(self.output, d),
        };
        ctx.outputs.write_vjoy(1, write);
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

fn build_probe(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Probe {
        output: property_text(element, "output").unwrap().parse().unwrap(),
        activation: Activation::from_element(element)?,
    })))
}

/// A keyboard layout for tests: every scan code is a key whose virtual code is
/// `FAKE_VK_BASE + the value`, except the unknown scan code `UNKNOWN_SCAN` (and 0).
pub struct FakeKeyLayout;

/// Added to a scan code (`0xE000 | scan` for an extended key) by [`FakeKeyLayout`].
pub const FAKE_VK_BASE: u32 = 0x1000;
/// The one scan code [`FakeKeyLayout`] has no key for.
pub const UNKNOWN_SCAN: u32 = 0x7F;

impl KeyLayout for FakeKeyLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        if value & 0xFF == UNKNOWN_SCAN || value == 0 {
            0xFF
        } else {
            FAKE_VK_BASE + value
        }
    }
    fn virtual_to_scan(&self, _: u32) -> u32 {
        0
    }
    fn vk_key_scan(&self, _: char) -> i16 {
        -1
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        Some(format!("k{virtual_code:x}"))
    }
}

/// A factory with the probe and the given action registrations.
pub fn factory(registers: &[fn(&mut ActionFactory)]) -> ActionFactory {
    let mut f = ActionFactory::new();
    f.register("probe", build_probe);
    for register in registers {
        register(&mut f);
    }
    f
}

/// A started wiring writing to a recorder.
pub fn wiring(p: &Profile, f: &ActionFactory, logical: LogicalDevice) -> (Wiring, Recorder) {
    let mut w = Wiring::build_with_logical_device(p, f, logical).unwrap();
    let (outputs, rec) = Outputs::recording();
    w.set_outputs(outputs);
    w.start("Default");
    w.drain_mode_changes();
    (w, rec)
}

/// The vJoy writes since the last call.
pub fn writes(rec: &Recorder) -> Vec<VJoyWrite> {
    rec.take()
        .into_iter()
        .filter_map(|w| match w {
            Write::VJoy(_, v) => Some(v),
            _ => None,
        })
        .collect()
}

pub fn button(device: &str, id: u32, pressed: bool) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(id),
        device,
        InputValue::Button(pressed),
    )
}

pub fn axis(device: &str, id: u32, v: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(id),
        device,
        InputValue::Axis(v),
    )
}

pub fn hat(device: &str, id: u32, d: gremlin_core::event::HatDirection) -> Event {
    Event::new(
        InputType::JoystickHat,
        InputId::Index(id),
        device,
        InputValue::Hat(d),
    )
}
