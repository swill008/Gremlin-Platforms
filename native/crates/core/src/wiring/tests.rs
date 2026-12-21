// SPDX-License-Identifier: GPL-3.0-only

//! Wiring tests: shared helpers and the parts below.

use std::cell::RefCell;

use crate::error::Result;
use crate::event::{Event, HatDirection, InputId, InputType, InputValue, Value};
use crate::profile_xml::{read, Element, Profile};
use crate::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, BuildContext, Request,
    Requests, Wiring,
};
use crate::{mode_notice, trace};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// The new modes of drained mode-change records.
fn modes_of(changes: Vec<mode_notice::ModeChange>) -> Vec<String> {
    changes.into_iter().map(|c| c.mode).collect()
}

thread_local! {
    static SEEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// The input the Trace tab holds as current each time a recorder runs.
    static SEEN_INPUT: RefCell<Vec<Option<(trace::DeviceKey, trace::Kind, u32)>>> =
        const { RefCell::new(Vec::new()) };
}

fn seen_input() -> Vec<Option<(trace::DeviceKey, trace::Kind, u32)>> {
    SEEN_INPUT.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

fn seen() -> Vec<String> {
    SEEN.with(|s| std::mem::take(&mut *s.borrow_mut()))
}

/// Records "label value mode-type" for every value its activation lets through.
struct Recorder {
    label: String,
    activation: Activation,
    always: bool,
}

impl Action for Recorder {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        let text = match value.current {
            InputValue::Axis(v) => format!("{v}"),
            InputValue::Button(p) => format!("{p}"),
            InputValue::Hat(d) => d.name().to_owned(),
        };
        let line = format!("{} {text} {:?}", self.label, value.mode_type());
        SEEN.with(|s| s.borrow_mut().push(line));
        SEEN_INPUT.with(|s| s.borrow_mut().push(trace::current_input()));
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }

    fn always_execute(&self) -> bool {
        self.always
    }
}

fn build_recorder(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Recorder {
        label: property_text(e, "label").unwrap_or_default(),
        activation: Activation::from_element(e)?,
        always: property_text(e, "always").as_deref() == Some("True"),
    })))
}

fn build_unfinished(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(None)
}

/// Doubles the value for the actions after it.
struct Doubler;

impl Action for Doubler {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if let InputValue::Axis(v) = value.current {
            value.current = InputValue::Axis(v * 2.0);
        }
        true
    }
}

fn build_doubler(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Doubler)))
}

/// Asks for a switch to its mode on press (a stand-in for Change Mode).
struct Switcher {
    mode: String,
    requests: Requests,
}

impl Action for Switcher {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) {
            self.requests.push(Request::SwitchMode(self.mode.clone()));
        }
        true
    }
}

fn build_switcher(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Switcher {
        mode: property_text(e, "mode").unwrap_or_default(),
        requests: ctx.requests(),
    })))
}

fn factory() -> ActionFactory {
    let mut f = ActionFactory::new();
    f.register("recorder", build_recorder);
    f.register("unfinished", build_unfinished);
    f.register("doubler", build_doubler);
    f.register("switcher", build_switcher);
    f
}

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action of `tag` with these properties.
fn action(id: &str, tag: &str, props: &[(&str, &str)]) -> String {
    let body: String = props.iter().map(|(n, v)| prop(n, v)).collect();
    format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>")
}

fn recorder(id: &str, label: &str, activation: &str) -> String {
    action(
        id,
        "recorder",
        &[("label", label), ("activation-mode", activation)],
    )
}

fn root(id: &str, children: &[&str]) -> String {
    let ids: String = children
        .iter()
        .map(|c| format!("<action-id>{c}</action-id>"))
        .collect();
    format!(
        "<action id=\"{id}\" type=\"root\"><actions>{ids}</actions>{}</action>",
        prop("activation-mode", "disallowed")
    )
}

/// One input: (type, mode, id, root id, virtual-button XML or "").
type In<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

fn profile(inputs: &[In<'_>], library: &[String], modes: &str) -> Profile {
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    for (kind, mode, id, root, vb) in inputs {
        let behavior = if vb.is_empty() { kind } else { &"button" };
        xml.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id><action-configuration>\
             <root-action>{root}</root-action><behavior>{behavior}</behavior>{vb}\
             </action-configuration></input>"
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library {
        xml.push_str(a);
    }
    xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
    read(&xml).unwrap()
}

fn wiring(p: &Profile, mode: &str) -> Wiring {
    let mut w = Wiring::build(p, &factory()).unwrap();
    w.start(mode);
    w
}

fn button(id: u32, pressed: bool) -> Event {
    Event::new(
        InputType::JoystickButton,
        InputId::Index(id),
        STICK,
        InputValue::Button(pressed),
    )
}

fn axis(id: u32, v: f64) -> Event {
    Event::new(
        InputType::JoystickAxis,
        InputId::Index(id),
        STICK,
        InputValue::Axis(v),
    )
}

fn hat(id: u32, d: HatDirection) -> Event {
    Event::new(
        InputType::JoystickHat,
        InputId::Index(id),
        STICK,
        InputValue::Hat(d),
    )
}

const MODES: &str = "<mode>Default</mode><mode parent=\"Default\">Child</mode>\
                     <mode parent=\"Child\">Grandchild</mode><mode>Other</mode>";

/// Button 1: "parent" in Default, "own" in Child. Button 2: "base" in Default only.
fn two_mode_profile() -> Profile {
    profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Child", "1", "r2", ""),
            ("button", "Default", "2", "r3", ""),
        ],
        &[
            root("r1", &["a1"]),
            root("r2", &["a2"]),
            root("r3", &["a3"]),
            recorder("a1", "parent", "both"),
            recorder("a2", "own", "both"),
            recorder("a3", "base", "both"),
        ],
        MODES,
    )
}

mod build;
mod context;
mod dispatch;
mod logical;
mod modes;
mod monitor;
mod run_timers;
mod state;
mod virtual_buttons;
