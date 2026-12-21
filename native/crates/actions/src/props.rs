// SPDX-License-Identifier: GPL-3.0-only

//! Typed `<property>` reading for the output actions: a missing property, a missing value, a missing or wrong
//! `type` and an unparsable value are profile errors.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{HatDirection, InputValue};
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::python_float;

pub fn find<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    element
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
}

/// The value text up to the conversion (None for an empty value).
fn value_of(element: &Element, name: &str, types: &[&str]) -> Result<Option<String>> {
    let property = find(element, name)
        .ok_or_else(|| GremlinError::profile(format!("A property named '{name}' is missing.")))?;
    let value = property.child("value").ok_or_else(|| {
        GremlinError::profile(format!("Value element of property '{name}' is missing"))
    })?;
    let kind = property.attribute("type").ok_or_else(|| {
        GremlinError::profile("Property element is missing the 'type' attribute.".to_owned())
    })?;
    // The type text is lower-cased; a type it doesn't know is an error.
    let found = type_noun(&kind.to_lowercase())
        .ok_or_else(|| GremlinError::gremlin("Invalid PropertyType in lookup".to_owned()))?;
    if !types.iter().any(|t| type_noun(t) == Some(found)) {
        let expected: Vec<&str> = types.iter().filter_map(|t| type_noun(t)).collect();
        return Err(wrong_type(name, found, &expected));
    }
    Ok(value.text().filter(|t| !t.is_empty()))
}

/// A property type as a noun phrase for the texts shown to the user (None: not a property type).
fn type_noun(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "string" => "text",
        "int" => "a whole number",
        "float" => "a decimal number",
        "bool" => "a yes-or-no value",
        "axis_value" => "an axis value",
        "int_range" => "a whole-number range",
        "float_range" => "a decimal range",
        "axis_range" => "an axis range",
        "input_type" => "an input type",
        "keyboard_key" => "a keyboard key",
        "mouse_input" => "a mouse input",
        "uuid" => "an id",
        "axis_mode" => "an axis mode",
        "hat_direction" => "a hat direction",
        "list" => "a list",
        "selection" => "a selection",
        "activation-mode" => "an activation mode",
        "point2d" => "a point",
        "plugin_variable_type" => "a variable type",
        "path" => "a file path",
        "dict" => "a set of named values",
        _ => return None,
    })
}

/// What a value should have been, after "isn't".
fn should_be(kind: &str) -> &'static str {
    match kind {
        "bool" => "yes or no",
        "input_type" => "a known input type",
        "axis_mode" => "a known axis mode",
        "curve_type" => "a known curve type",
        "upper_lower" => "'upper' or 'lower'",
        "uuid" => "a valid id",
        other => type_noun(other).unwrap_or("a valid value"),
    }
}

/// The one owner of the words for a damaged saved setting (user 2026-12-21, 26 a): a value of the
/// property `name` that doesn't read as `kind` (a property type's name, or `upper_lower`), or is
/// empty (None or "").
pub(crate) fn bad_value(name: &str, text: Option<&str>, kind: &str) -> GremlinError {
    GremlinError::profile(match text.filter(|t| !t.is_empty()) {
        None => format!("The saved value of '{name}' is empty."),
        Some(t) => format!(
            "The saved value '{t}' of '{name}' isn't {}.",
            should_be(kind)
        ),
    })
}

/// A property saved as another type than the action reads (`expected`: noun phrases).
fn wrong_type(name: &str, found: &str, expected: &[&str]) -> GremlinError {
    GremlinError::profile(format!(
        "The saved value of '{name}' is {found}, but {} was expected.",
        expected.join(" or ")
    ))
}

/// The sentence of a problem text without its closing full stop, for a text that goes on with
/// another sentence.
pub fn without_stop(text: &str) -> &str {
    text.trim_end().trim_end_matches('.')
}

/// The warning for a Macro step that can't be read: `why` is the error's sentence.
pub fn unreadable_step(kind: &str, why: &str) -> String {
    format!(
        "This {kind} step can't be read: {}. The program kept it as it was, and it does nothing.",
        without_stop(why)
    )
}

/// A String: an empty value is "".
pub fn read_string(element: &Element, name: &str) -> Result<String> {
    Ok(value_of(element, name, &["string"])?.unwrap_or_default())
}

/// An Int (`int(text)`).
pub fn read_int(element: &Element, name: &str) -> Result<i64> {
    let text = value_of(element, name, &["int"])?;
    text.as_deref()
        .and_then(|t| t.trim().parse().ok())
        .ok_or_else(|| bad_value(name, text.as_deref(), "int"))
}

/// A Float (`float(text)`).
pub fn read_float(element: &Element, name: &str) -> Result<f64> {
    let text = value_of(element, name, &["float"])?;
    text.as_deref()
        .and_then(python_float)
        .ok_or_else(|| bad_value(name, text.as_deref(), "float"))
}

/// A Bool (parsed, False when it fails): an empty value is False.
pub fn read_bool(element: &Element, name: &str) -> Result<bool> {
    let text = value_of(element, name, &["bool"])?;
    let Some(t) = text.as_deref() else {
        return Ok(false);
    };
    if !t.is_empty() && t.chars().all(char::is_numeric) {
        return match t {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(bad_value(name, text.as_deref(), "bool")),
        };
    }
    match t.to_lowercase().as_str() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(bad_value(name, text.as_deref(), "bool")),
    }
}

/// A property of one of the given types as text (`input_type`, `axis_mode`, ...).
pub fn read_named(element: &Element, name: &str, kind: &str) -> Result<String> {
    let text = value_of(element, name, &[kind])?;
    text.ok_or_else(|| bad_value(name, None, kind))
}

/// Truthiness of `value.current`: an enum member (a hat, centred too) is true. The one owner for
/// an `InputValue`; Tempo's own (a centred hat is false) differs on purpose.
pub(crate) fn truthy(value: InputValue) -> bool {
    match value {
        InputValue::Button(pressed) => pressed,
        InputValue::Axis(v) => v != 0.0,
        InputValue::Hat(_) => true,
    }
}

/// An off-centre hat is pressed (as Map to Xbox reads it).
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

    use gremlin_core::clock::VirtualClock;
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

    /// What each `test-probe` saw: (its id, the event was a press, DisableAutoRelease passed
    /// down). Shared by every test; filter by id.
    pub static PROBED: Mutex<Vec<(String, bool, bool)>> = Mutex::new(Vec::new());

    struct Probe(String);

    impl Action for Probe {
        fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
            lock(&PROBED).push((
                self.0.clone(),
                super::truthy(value.current),
                ctx.has_property(ActionProperty::DisableAutoRelease),
            ));
            true
        }
    }

    fn build_probe(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Probe(
            e.attribute("id").unwrap_or("").to_owned(),
        ))))
    }

    /// Registers `test-probe` (records what it is called with in [`PROBED`]).
    pub fn register_probe(factory: &mut ActionFactory) {
        factory.register("test-probe", build_probe);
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
        factory.set_key_layout(std::sync::Arc::new(crate::testkit::FakeKeyLayout));
        register(&mut factory);
        factory
    }

    /// A started wiring writing to a recorder (no Run timers).
    pub fn recorded(p: &Profile, register: fn(&mut ActionFactory)) -> (Wiring, Recorder) {
        let (outputs, rec) = Outputs::recording();
        // The output module's read-back is the recorder's (`output.vjoy_value`).
        let mut f = factory(register);
        f.set_vjoy_reader(std::sync::Arc::new(rec.clone()));
        let mut w = Wiring::build(p, &f).unwrap();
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
            assert!(
                self.thread.wait_idle(LONG),
                "the input thread never went idle"
            );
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

#[cfg(test)]
mod tests {
    use super::testkit::*;
    use gremlin_core::wiring::ActionFactory;

    /// A guard that the shared rule's answers stay the same as the removed Macro copy gave
    /// (not a proof of the merge: it can't fail on the old code); Tempo's differs only on a
    /// centred hat.
    #[test]
    fn truthy_matches_the_removed_macro_copy() {
        use gremlin_core::event::{HatDirection, InputValue};
        assert!(super::truthy(InputValue::Button(true)));
        assert!(!super::truthy(InputValue::Button(false)));
        assert!(super::truthy(InputValue::Axis(-0.5)));
        assert!(!super::truthy(InputValue::Axis(0.0)));
        assert!(super::truthy(InputValue::Hat(HatDirection::Center)));
        assert!(super::truthy(InputValue::Hat(HatDirection::North)));
        assert!(!crate::tempo::truthy(InputValue::Hat(HatDirection::Center)));
    }

    fn register_all(factory: &mut ActionFactory) {
        crate::tempo::register(factory);
        crate::double_tap::register(factory);
        register_holder(factory);
        register_probe(factory);
    }

    /// RUST-PROPS-ONLY-DAR, a pulse: the release closure keeps
    /// the `properties` of the call that made it. A Tempo's short pulse under a parent that
    /// passes DisableAutoRelease releases with it still passed down.
    #[test]
    fn a_pulse_release_keeps_the_properties_of_its_press() {
        let tempo = format!(
            "<action id=\"t\" type=\"tempo\">{}{}{}{}<short-actions><action-id>pr_pulse</action-id>             </short-actions><long-actions></long-actions></action>",
            prop("threshold", "float", "0.5"),
            prop("activate-on", "string", "release"),
            prop("activation-mode", "activation-mode", "both"),
            ""
        );
        let p = profile(
            &[("button", "1", "r")],
            &[
                root("r", "h"),
                holder("h", &["t"]),
                tempo,
                action("pr_pulse", "test-probe", &[]),
            ],
        );
        let live = Live::new(&p, register_all);
        live.send(button(1, true));
        live.send(button(1, false));
        live.advance(200);
        let seen: Vec<(bool, bool)> = super::testkit::PROBED
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, _, _)| id == "pr_pulse")
            .map(|(_, press, dar)| (*press, *dar))
            .collect();
        // The press and its release, both under DisableAutoRelease.
        assert_eq!(seen, [(true, true), (false, true)]);
    }

    /// RUST-PROPS-ONLY-DAR, Double Tap: its single pulse comes from the timeout, which
    /// runs with no properties, so the pulse and its
    /// release carry no properties even under a parent that passes DisableAutoRelease.
    #[test]
    fn a_double_tap_pulse_carries_no_properties_from_its_timeout() {
        let tap = format!(
            "<action id=\"d\" type=\"double-tap\">{}{}{}<single-actions><action-id>dt_pulse</action-id></single-actions><double-actions></double-actions></action>",
            prop("threshold", "float", "0.2"),
            prop("activate-on", "string", "exclusive"),
            prop("activation-mode", "activation-mode", "both"),
        );
        let p = profile(
            &[("button", "1", "r")],
            &[
                root("r", "h"),
                holder("h", &["d"]),
                tap,
                action("dt_pulse", "test-probe", &[]),
            ],
        );
        let live = Live::new(&p, register_all);
        live.send(button(1, true));
        live.send(button(1, false));
        live.advance(400);
        let seen: Vec<(bool, bool)> = super::testkit::PROBED
            .lock()
            .unwrap()
            .iter()
            .filter(|(id, _, _)| id == "dt_pulse")
            .map(|(_, press, dar)| (*press, *dar))
            .collect();
        assert_eq!(seen, [(true, false), (false, false)]);
    }
}

#[cfg(test)]
mod type_text_tests {
    use super::*;
    use gremlin_core::profile_xml::parse_element;

    fn err(xml: &str, call: fn(&Element, &str) -> Result<String>) -> String {
        call(&parse_element(xml).unwrap(), "p")
            .unwrap_err()
            .to_string()
    }

    fn int_as_text(e: &Element, n: &str) -> Result<String> {
        read_int(e, n).map(|v| v.to_string())
    }

    fn bool_as_text(e: &Element, n: &str) -> Result<String> {
        read_bool(e, n).map(|v| v.to_string())
    }

    fn named_as_text(e: &Element, n: &str) -> Result<String> {
        read_named(e, n, "input_type")
    }

    // A damaged saved setting is described in plain words (user 2026-12-21, 26 a).
    #[test]
    fn property_errors_are_plain_sentences() {
        let p = |t: &str, v: &str| {
            format!("<a><property type=\"{t}\"><name>p</name><value>{v}</value></property></a>")
        };
        assert_eq!(
            err(&p("bool", "Maybe"), bool_as_text),
            "The saved value 'Maybe' of 'p' isn't yes or no."
        );
        assert_eq!(
            err(&p("int", "x"), int_as_text),
            "The saved value 'x' of 'p' isn't a whole number."
        );
        assert_eq!(
            err(&p("int", ""), int_as_text),
            "The saved value of 'p' is empty."
        );
        assert_eq!(
            err(&p("float", "1"), int_as_text),
            "The saved value of 'p' is a decimal number, but a whole number was expected."
        );
        // The type text is lower-cased first; an unknown one is a GremlinError.
        assert_eq!(
            err(&p("INT", "x"), int_as_text),
            "The saved value 'x' of 'p' isn't a whole number."
        );
        assert_eq!(
            err(&p("nonsense", "1"), named_as_text),
            "Invalid PropertyType in lookup"
        );
        assert_eq!(
            err(&p("string", ""), named_as_text),
            "The saved value of 'p' is text, but an input type was expected."
        );
    }

    /// The words for each kind, and several expected kinds joined with " or ".
    #[test]
    fn the_kind_words_cover_every_kind_the_actions_read() {
        let words = |kind: &str| bad_value("n", Some("v"), kind).to_string();
        for (kind, tail) in [
            ("float", "a decimal number"),
            ("input_type", "a known input type"),
            ("axis_mode", "a known axis mode"),
            ("hat_direction", "a hat direction"),
            ("upper_lower", "'upper' or 'lower'"),
            ("point2d", "a point"),
        ] {
            assert_eq!(
                words(kind),
                format!("The saved value 'v' of 'n' isn't {tail}.")
            );
        }
        assert_eq!(
            wrong_type("n", "text", &["an input type", "a whole number"]).to_string(),
            "The saved value of 'n' is text, but an input type or a whole number was expected."
        );
        assert_eq!(
            unreadable_step("vjoy", "The saved value of 'n' is empty.").as_str(),
            "This vjoy step can't be read: The saved value of 'n' is empty. The program kept it as it was, and it does nothing."
        );
    }

    /// No Python words reach the user, whatever the kind or the call site.
    #[test]
    fn shown_property_texts_have_no_python_words() {
        let kinds = [
            "string",
            "int",
            "float",
            "bool",
            "axis_value",
            "int_range",
            "float_range",
            "axis_range",
            "input_type",
            "keyboard_key",
            "mouse_input",
            "uuid",
            "axis_mode",
            "hat_direction",
            "list",
            "selection",
            "activation-mode",
            "point2d",
            "plugin_variable_type",
            "path",
            "dict",
            "upper_lower",
            "unknown-kind",
        ];
        for kind in kinds {
            for text in [Some("abc"), None] {
                let shown = bad_value("n", text, kind).to_string();
                assert!(!shown.contains("PropertyType"), "{shown}");
                assert!(!shown.contains("Failed parsing"), "{shown}");
                let step = unreadable_step("key", &shown);
                assert!(!step.contains("PropertyType") && !step.contains("Failed parsing"));
                assert!(
                    !step.contains(".."),
                    "one full stop between sentences: {step}"
                );
            }
        }
        for found in kinds {
            if let Some(noun) = type_noun(found) {
                let shown = wrong_type("n", noun, &["an input type"]).to_string();
                assert!(!shown.contains("PropertyType") && !shown.contains("Failed parsing"));
            }
        }
    }

    /// ERR-G3, D-14-ERRORS-LOG-WHEN-MADE: a missing property is a `ProfileError` that
    /// is logged once when made; a Rust-only plumbing error (a missing slot) logs nothing. The slot assertion fails
    /// on the ERR-STEP0 code (that site logged then); the property assertion fails on a
    /// copy of the line written by hand next to the constructor (none exists in G3) and on
    /// the pre-ERR-STEP0 code (which logged nothing when made).
    #[test]
    fn a_missing_property_logs_one_error_line_and_plumbing_none() {
        use crate::test_log::{capture_logs, logged};
        capture_logs();
        let element =
            gremlin_core::profile_xml::parse_element("<action id=\"a\" type=\"x\"></action>")
                .unwrap();
        let told = |text: &str| {
            logged()
                .iter()
                .filter(|l| l.starts_with("ERROR ") && l.contains(text))
                .count()
        };

        let err = crate::props::read_string(&element, "errg3-unique-property").unwrap_err();
        assert_eq!(
            err.to_string(),
            "A property named 'errg3-unique-property' is missing."
        );
        assert_eq!(told("errg3-unique-property"), 1);

        let err = crate::split_axis::list_ids(&element, "errg3-unique-slot").unwrap_err();
        assert_eq!(err.to_string(), "Missing 'errg3-unique-slot' node");
        assert_eq!(told("errg3-unique-slot"), 0);
    }
}
