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

/// Records "label value mode-type" for every value its activation lets through. A leaf: nothing leaves it.
struct Recorder {
    label: String,
    activation: Activation,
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
}

fn build_recorder(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Recorder {
        label: property_text(e, "label").unwrap_or_default(),
        activation: Activation::from_element(e)?,
    })))
}

fn build_unfinished(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(None)
}

/// A known kind whose settings can't be read: its build fails, as a box's reader fails on a
/// missing property (16 S5).
fn build_unreadable(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Err(crate::error::GremlinError::profile(
        "A property named 'button-inverted' is missing",
    ))
}

/// Doubles the value for the boxes after it (its one point, `out`).
struct Doubler;

impl Action for Doubler {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if let InputValue::Axis(v) = value.current {
            value.current = InputValue::Axis(v * 2.0);
        }
        ctx.emit("out", event, value);
        true
    }
}

fn build_doubler(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Doubler)))
}

/// Asks for a switch to its mode on press (a stand-in for Change Mode); the boxes after it (its point `out`) run.
struct Switcher {
    mode: String,
    requests: Requests,
}

impl Action for Switcher {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) {
            self.requests.push(Request::SwitchMode(self.mode.clone()));
        }
        ctx.emit("out", event, value);
        true
    }
}

fn build_switcher(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Switcher {
        mode: property_text(e, "mode").unwrap_or_default(),
        requests: ctx.requests(),
    })))
}

/// Records "label value" for every arrival, then passes it on along its point `point` ("out"
/// unless set): a box between others, to see the order of a walk.
struct Echo {
    label: String,
    point: String,
}

impl Action for Echo {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let text = match value.current {
            InputValue::Axis(v) => format!("{v}"),
            InputValue::Button(p) => format!("{p}"),
            InputValue::Hat(d) => d.name().to_owned(),
        };
        SEEN.with(|s| s.borrow_mut().push(format!("{} {text}", self.label)));
        ctx.emit(&self.point, event, value);
        true
    }
}

fn build_echo(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Echo {
        label: property_text(e, "label").unwrap_or_default(),
        point: property_text(e, "point").unwrap_or_else(|| "out".to_owned()),
    })))
}

/// Counts the presses that reach it, whichever connection brings them: one memory (16 S10).
struct Counter(u32);

impl Action for Counter {
    fn process(&mut self, _: &Event, value: &mut Value, _: &mut ActionContext<'_>) -> bool {
        if value.current != InputValue::Button(true) {
            return false;
        }
        self.0 += 1;
        SEEN.with(|s| s.borrow_mut().push(format!("count {}", self.0)));
        true
    }
}

fn build_counter(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Counter(0))))
}

fn factory() -> ActionFactory {
    let mut f = ActionFactory::new();
    f.register("recorder", build_recorder);
    f.register("unfinished", build_unfinished);
    f.register("unreadable", build_unreadable);
    f.register("doubler", build_doubler);
    f.register("switcher", build_switcher);
    f.register("echo", build_echo);
    f.register("counter", build_counter);
    // A recorder of a kind the registry says runs while paused (16 S49).
    f.register("pause-resume", build_recorder);
    f
}

/// A box (from [`action`] or [`recorder`]) with these connections after its settings.
fn linked(boxed: String, connects: &str) -> String {
    let body = boxed.strip_suffix("</action>").unwrap_or(&boxed);
    format!("{body}{connects}</action>")
}

/// An [`Echo`] box labelled `label` with its `out` connections to `to`.
fn echo(id: &str, label: &str, to: &[&str]) -> String {
    linked(
        action(id, "echo", &[("label", label)]),
        &connects(id, "out", to),
    )
}

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action of `tag` with these properties (no connections; add [`connects`] after the settings).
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

/// The connections leaving `point` of the box `from`, to `to` in order (version 17: `<connect id point to>`).
/// A box's settings come first in its XML, then these. Ids are `c-<from>-<point>-<n>`.
fn connects(from: &str, point: &str, to: &[&str]) -> String {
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
/// library list a [`profile`] is given: the input that names `id` takes it as its `<binding>`; the rest is the
/// library.
fn root(id: &str, children: &[&str]) -> String {
    let inner: String = children
        .iter()
        .enumerate()
        .map(|(i, t)| format!("<connect id=\"c-{id}-{}\" to=\"{t}\"/>", i + 1))
        .collect();
    format!("<binding id=\"{id}\">{inner}</binding>")
}

fn is_start(library_item: &str) -> bool {
    library_item.starts_with("<binding ")
}

/// The `<binding>` of an input: the start `root` found in `library` with `head` (Treat as, virtual button) after its
/// opening tag. A second input naming the same `root` gets its own start id (`<root>~2`) and connection ids, as a
/// profile's start ids are unique. `used` holds the roots already taken. A name with no start is a start with no
/// connections.
fn binding_xml(library: &[String], root: &str, head: &str, used: &mut Vec<String>) -> String {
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

/// One input: (type, mode, id, root id, virtual-button XML or "").
type In<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

fn profile(inputs: &[In<'_>], library: &[String], modes: &str) -> Profile {
    let mut xml = String::from("<profile version=\"17\"><inputs>");
    let mut used = Vec::new();
    for (kind, mode, id, root, vb) in inputs {
        let behavior = if vb.is_empty() { kind } else { &"button" };
        let head = format!("<behavior>{behavior}</behavior>{vb}");
        xml.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
             <mode>{mode}</mode><input-id>{id}</input-id>{}</input>",
            binding_xml(library, root, &head, &mut used)
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library.iter().filter(|a| !is_start(a)) {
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
mod graph;
mod logical;
mod loops;
mod modes;
mod monitor;
mod order;
mod pause_path;
mod run_timers;
mod state;
mod virtual_buttons;
