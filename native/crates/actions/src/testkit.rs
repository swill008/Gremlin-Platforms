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

/// A Run build as the readers' tests read it. A box whose settings can't be read is left out of
/// the Run and the rest runs (16 S5); these tests are about the box's reader, so that box's
/// reader error is the answer here, as the build's own error was before.
pub fn strict(built: Result<Wiring>) -> Result<Wiring> {
    let w = built?;
    match w
        .left_out()
        .iter()
        .find(|l| l.why == gremlin_core::wiring::LeftOutWhy::Unreadable)
    {
        Some(l) => Err(gremlin_core::error::GremlinError::profile(l.detail.clone())),
        None => Ok(w),
    }
}

/// The Test Stick of test/behaviour/profiles.
pub const STICK: &str = "7e570001-0001-7e57-7e57-000000000001";

pub fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action of `tag`; `body` is its inner XML.
pub fn action(id: &str, tag: &str, body: &str) -> String {
    format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
}

/// The connections leaving `point` of the box `from`, to `to` in order (version 17: `<connect id point to>`).
/// A box's settings come first in its XML, then these (3.1). Ids are `c-<from>-<point>-<n>`.
pub fn connects(from: &str, point: &str, to: &[&str]) -> String {
    to.iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "<connect id=\"c-{from}-{point}-{}\" point=\"{point}\" to=\"{t}\"/>",
                i + 1
            )
        })
        .collect()
}

/// A binding start with these boxes after it (its one point, `out`, so no `point` attribute). It stands in the
/// library list a [`profile`] is given: the input that names `id` takes it as its `<binding>`
/// (see [`binding_xml`]), the rest is the library.
pub fn root(id: &str, children: &[&str]) -> String {
    let inner: String = children
        .iter()
        .enumerate()
        .map(|(i, t)| format!("<connect id=\"c-{id}-{}\" to=\"{t}\"/>", i + 1))
        .collect();
    format!("<binding id=\"{id}\">{inner}</binding>")
}

/// True for a start made by [`root`].
pub fn is_start(library_item: &str) -> bool {
    library_item.starts_with("<binding ")
}

/// The `<binding>` of an input: the start `root` found in `library` with `head` (Treat as, virtual button) after its
/// opening tag. A second input naming the same `root` gets its own start id (`<root>~2`) and connection ids, as a
/// profile's start ids are unique. `used` holds the roots already taken. A name with no start is a start with no
/// connections.
pub fn binding_xml(library: &[String], root: &str, head: &str, used: &mut Vec<String>) -> String {
    let open = format!("<binding id=\"{root}\">");
    let found = library.iter().find(|s| s.starts_with(&open));
    let times = used.iter().filter(|u| u.as_str() == root).count();
    used.push(root.to_owned());
    let id = if times == 0 {
        root.to_owned()
    } else {
        format!("{root}~{}", times + 1)
    };
    let body = found.map_or("</binding>", |s| &s[open.len()..]);
    let body = body.replace(&format!("c-{root}-"), &format!("c-{id}-"));
    format!("<binding id=\"{id}\">{head}{body}")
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

/// One binding: (device, input type, input id, start id), in mode Default.
pub type In<'a> = (&'a str, &'a str, &'a str, &'a str);

pub fn profile(inputs: &[In<'_>], library: &[String]) -> Profile {
    let mut xml = String::from("<profile version=\"17\"><inputs>");
    let mut used = Vec::new();
    for (device, kind, id, root) in inputs {
        let head = format!("<behavior>{kind}</behavior>");
        xml.push_str(&format!(
            "<input><device-id>{device}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{id}</input-id>{}</input>",
            binding_xml(library, root, &head, &mut used)
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library.iter().filter(|a| !is_start(a)) {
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

/// OSC's rows and playback for tests: rows
/// are `(uid, type, number)`; every call is kept in `calls`.
#[derive(Default)]
pub struct FakeOsc {
    pub rows: std::sync::Mutex<Vec<(String, InputType, u32)>>,
    pub calls: std::sync::Mutex<Vec<String>>,
}

impl FakeOsc {
    pub fn with_rows(rows: &[(&str, InputType, u32)]) -> std::sync::Arc<Self> {
        let fake = Self::default();
        *fake.rows.lock().unwrap() = rows
            .iter()
            .map(|(uid, kind, id)| ((*uid).to_owned(), *kind, *id))
            .collect();
        std::sync::Arc::new(fake)
    }

    pub fn calls(&self) -> Vec<String> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }

    /// Renumbers an input (OSC's file changed under a saved reference).
    pub fn renumber(&self, uid: &str, id: u32) {
        for row in self.rows.lock().unwrap().iter_mut() {
            if row.0 == uid {
                row.2 = id;
            }
        }
    }

    pub fn remove(&self, uid: &str) {
        self.rows.lock().unwrap().retain(|r| r.0 != uid);
    }
}

impl gremlin_core::output::OscRuntime for FakeOsc {
    fn identifier_of_uid(&self, uid: &str) -> Option<(InputType, u32)> {
        let rows = self.rows.lock().unwrap();
        rows.iter().find(|r| r.0 == uid).map(|r| (r.1, r.2))
    }

    fn uid_of_number(&self, input_type: InputType, id: u32) -> Option<String> {
        let rows = self.rows.lock().unwrap();
        rows.iter()
            .find(|r| r.1 == input_type && r.2 == id)
            .map(|r| r.0.clone())
    }

    fn play_step(&self, uid: Option<&str>, value: f64) -> bool {
        let row = uid.and_then(|u| self.identifier_of_uid(u).map(|i| (u, i)));
        let line = match row {
            None => format!("missing {}", uid.unwrap_or("(none chosen)")),
            Some((u, (InputType::JoystickAxis, _))) => format!("axis {u} {value}"),
            Some((u, _)) => format!("button {u} {}", value != 0.0),
        };
        self.calls.lock().unwrap().push(line);
        row.is_some()
    }

    fn condition_missing(&self, uid: Option<&str>) {
        self.calls
            .lock()
            .unwrap()
            .push(format!("condition-missing {}", uid.unwrap_or("None")));
    }
}
