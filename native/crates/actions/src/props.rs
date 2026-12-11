// SPDX-License-Identifier: GPL-3.0-only

//! Typed `<property>` reading for the output actions, as Python's `util.read_property`
//! (gremlin/util.py:502-587): a missing property, a missing value, a missing or wrong
//! `type` and an unparsable value are profile errors.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{HatDirection, InputValue};
use gremlin_core::profile_xml::{parse_py_float, Element};

fn find<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

/// `_process_property` up to the conversion: the value text (None for an empty value).
fn value_of(element: &Element, name: &str, types: &[&str]) -> Result<Option<String>> {
    let property = find(element, name)
        .ok_or_else(|| GremlinError::Profile(format!("A property named '{name}' is missing.")))?;
    let value = property.child("value").ok_or_else(|| {
        GremlinError::Profile(format!("Value element of property '{name}' is missing"))
    })?;
    let kind = property.attribute("type").ok_or_else(|| {
        GremlinError::Profile("Property element is missing the 'type' attribute.".to_owned())
    })?;
    if !types.contains(&kind) {
        return Err(GremlinError::Profile(format!(
            "Property type mismatch, got '{kind}' expected one of: [{}]",
            types.join(", ")
        )));
    }
    Ok(value.text().filter(|t| !t.is_empty()))
}

fn failed(text: &Option<String>, kind: &str) -> GremlinError {
    GremlinError::Profile(format!(
        "Failed parsing property value '{}' which should be of type '{kind}",
        text.as_deref().unwrap_or("None")
    ))
}

/// `PropertyType.String`: an empty value is "".
pub(crate) fn read_string(element: &Element, name: &str) -> Result<String> {
    Ok(value_of(element, name, &["string"])?.unwrap_or_default())
}

/// `PropertyType.Int` (`int(text)`).
pub(crate) fn read_int(element: &Element, name: &str) -> Result<i64> {
    let text = value_of(element, name, &["int"])?;
    text.as_deref()
        .and_then(|t| t.trim().parse().ok())
        .ok_or_else(|| failed(&text, "int"))
}

/// `PropertyType.Float` (`float(text)`).
pub(crate) fn read_float(element: &Element, name: &str) -> Result<f64> {
    let text = value_of(element, name, &["float"])?;
    text.as_deref()
        .and_then(parse_py_float)
        .ok_or_else(|| failed(&text, "float"))
}

/// `PropertyType.Bool` (`util.parse_bool(text, False)`): an empty value is False.
pub(crate) fn read_bool(element: &Element, name: &str) -> Result<bool> {
    let text = value_of(element, name, &["bool"])?;
    let Some(t) = text.as_deref() else {
        return Ok(false);
    };
    if !t.is_empty() && t.chars().all(char::is_numeric) {
        return match t {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(failed(&text, "bool")),
        };
    }
    match t.to_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(failed(&text, "bool")),
    }
}

/// A property of one of the given types as text (`input_type`, `axis_mode`, ...).
pub(crate) fn read_named(element: &Element, name: &str, kind: &str) -> Result<String> {
    let text = value_of(element, name, &[kind])?;
    text.ok_or_else(|| failed(&None, kind))
}

/// Python truthiness of `value.current`: an enum member (a hat, centred too) is true.
pub(crate) fn truthy(value: InputValue) -> bool {
    match value {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(_) => true,
    }
}

/// An off-centre hat is pressed (map_to_xbox `_is_pressed`).
pub(crate) fn hat_pressed(value: InputValue) -> bool {
    match value {
        InputValue::Hat(direction) => direction != HatDirection::Center,
        other => truthy(other),
    }
}

/// Shared by the output actions' tests: small inline profiles, a recording wiring, and the
/// wiring on a started input thread under a virtual clock (Run timers).
#[cfg(test)]
pub(crate) mod testkit {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
    use gremlin_core::error::Result;
    use gremlin_core::event::Value;
    use gremlin_core::event::{Event, HatDirection, InputId, InputType, InputValue};
    use gremlin_core::input_thread::InputThread;
    use gremlin_core::output::{Outputs, Recorder};
    use gremlin_core::profile_xml::Element;
    use gremlin_core::profile_xml::{read, Profile};
    use gremlin_core::sync::lock;
    use gremlin_core::wiring::{
        action_ids, Action, ActionContext, ActionFactory, ActionProperty, ActionSequence,
        BuildContext, Wiring,
    };

    pub const STICK: &str = "11111111-1111-4111-8111-111111111111";
    const LONG: Duration = Duration::from_secs(5);

    pub fn prop(name: &str, kind: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A library action with `activation-mode` both.
    pub fn action(id: &str, tag: &str, props: &[(&str, &str, &str)]) -> String {
        let body: String = props.iter().map(|(n, k, v)| prop(n, k, v)).collect();
        format!(
            "<action id=\"{id}\" type=\"{tag}\">{body}{}</action>",
            prop("activation-mode", "activation-mode", "both")
        )
    }

    pub fn root(id: &str, child: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id></actions>{}</action>",
            prop("activation-mode", "activation-mode", "disallowed")
        )
    }

    /// Modes Default and Other.
    pub const MODES: &str = "<mode>Default</mode><mode>Other</mode>";

    /// Inputs `(type, id, root id)` and the library, on device [`STICK`].
    pub fn profile(inputs: &[(&str, &str, &str)], library: &[String]) -> Profile {
        profile_with_modes(inputs, library, MODES)
    }

    /// [`profile`] with these `<mode>` elements; the inputs are in Default.
    pub fn profile_with_modes(
        inputs: &[(&str, &str, &str)],
        library: &[String],
        modes: &str,
    ) -> Profile {
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        for (kind, id, root) in inputs {
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
                 <mode>Default</mode><input-id>{id}</input-id><action-configuration>\
                 <root-action>{root}</root-action><behavior>{kind}</behavior>\
                 </action-configuration></input>"
            ));
        }
        xml.push_str("</inputs><library>");
        library.iter().for_each(|a| xml.push_str(a));
        xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
        read(&xml).unwrap()
    }

    /// A `test-holder` action: its children run with DisableAutoRelease passed down (as
    /// under Smart Toggle).
    pub fn holder(id: &str, children: &[&str]) -> String {
        let ids: String = children
            .iter()
            .map(|c| format!("<action-id>{c}</action-id>"))
            .collect();
        format!(
            "<action id=\"{id}\" type=\"test-holder\"><actions>{ids}</actions>{}</action>",
            prop("activation-mode", "activation-mode", "disallowed")
        )
    }

    struct Holder(ActionSequence);

    impl Action for Holder {
        fn process(
            &mut self,
            event: &Event,
            value: &mut Value,
            ctx: &mut ActionContext<'_>,
        ) -> bool {
            ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
                self.0.process(event, value, ctx)
            })
        }

        fn waits_for_end(&self) -> bool {
            self.0.waits_for_end()
        }
    }

    fn build_holder(e: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        let ids = e.child("actions").map(action_ids).unwrap_or_default();
        Ok(Some(Box::new(Holder(ActionSequence::new(
            ctx.build_ids(&ids)?,
        )))))
    }

    /// Registers `test-holder`.
    pub fn register_holder(factory: &mut ActionFactory) {
        factory.register("test-holder", build_holder);
    }

    /// One action with its root, on one input.
    pub fn single(kind: &str, input: &str, tag: &str, props: &[(&str, &str, &str)]) -> Profile {
        profile(
            &[(kind, input, "r")],
            &[root("r", "a"), action("a", tag, props)],
        )
    }

    pub fn factory(register: fn(&mut ActionFactory)) -> ActionFactory {
        let mut factory = ActionFactory::new();
        register(&mut factory);
        factory
    }

    /// A started wiring writing to a recorder (no Run timers).
    pub fn recorded(p: &Profile, register: fn(&mut ActionFactory)) -> (Wiring, Recorder) {
        let mut w = Wiring::build(p, &factory(register)).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        (w, rec)
    }

    pub fn button(id: u32, pressed: bool) -> Event {
        Event::new(
            InputType::JoystickButton,
            InputId::Index(id),
            STICK,
            InputValue::Button(pressed),
        )
    }

    pub fn axis(id: u32, value: f64) -> Event {
        Event::new(
            InputType::JoystickAxis,
            InputId::Index(id),
            STICK,
            InputValue::Axis(value),
        )
    }

    pub fn hat(id: u32, direction: HatDirection) -> Event {
        Event::new(
            InputType::JoystickHat,
            InputId::Index(id),
            STICK,
            InputValue::Hat(direction),
        )
    }

    /// The wiring on a started input thread under a virtual clock, its Run timers there.
    pub struct Live {
        pub wiring: Arc<Mutex<Wiring>>,
        pub clock: VirtualClock,
        pub rec: Recorder,
        thread: InputThread<u32>,
    }

    impl Live {
        pub fn new(p: &Profile, register: fn(&mut ActionFactory)) -> Self {
            let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
            let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
            thread.start().unwrap();
            let (w, rec) = recorded(p, register);
            let scope = w.run_scope().clone();
            let wiring = Arc::new(Mutex::new(w));
            scope.set_host(Arc::new(thread.clone()));
            let weak = Arc::downgrade(&wiring);
            scope.set_runner(Arc::new(move || {
                if let Some(w) = weak.upgrade() {
                    lock(&w).run_due_timers();
                }
            }));
            let live = Self {
                wiring,
                clock,
                rec,
                thread,
            };
            live.until_sleeping();
            live
        }

        fn until_sleeping(&self) {
            let real = SystemClock;
            let end = real.monotonic() + LONG;
            while self.clock.sleeping() < 1 {
                assert!(real.monotonic() < end, "the input thread never slept");
                real.sleep(Duration::from_millis(1));
            }
        }

        pub fn send(&self, event: Event) {
            lock(&self.wiring).process_event(event);
        }

        /// Moves the virtual clock on by `ms`, in 10 ms steps.
        pub fn advance(&self, ms: u64) {
            for _ in 0..ms / 10 {
                self.clock.step(Duration::from_millis(10));
            }
        }

        pub fn stop(&self) {
            lock(&self.wiring).stop();
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            let _ = self.thread.stop(LONG);
        }
    }
}
