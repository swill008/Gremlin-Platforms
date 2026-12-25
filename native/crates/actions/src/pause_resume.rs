// SPDX-License-Identifier: GPL-3.0-only

//! Pause and Resume: pauses, resumes or toggles the processing of all other bindings.

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, BuildContext, Request,
    Requests,
};

/// `PauseResumeType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Pause,
    Resume,
    Toggle,
}

impl Operation {
    /// `PauseResumeType.lookup`: an unknown
    /// name warns and means Pause.
    fn lookup(text: &str) -> Self {
        match text {
            "Pause" => Self::Pause,
            "Resume" => Self::Resume,
            "Toggle" => Self::Toggle,
            other => {
                log::warn!(
                    target: "system",
                    "Pause and Resume: unknown operation '{other}', using Pause"
                );
                Self::Pause
            }
        }
    }
}

/// The action's functor.
struct PauseResume {
    operation: Operation,
    activation: Activation,
    requests: Requests,
}

impl Action for PauseResume {
    fn process(&mut self, _event: &Event, value: &mut Value, _ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        self.requests.push(match self.operation {
            Operation::Pause => Request::Pause,
            Operation::Resume => Request::Resume,
            Operation::Toggle => Request::ToggleActive,
        });
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: "activation-mode" (base
/// activation mode) and "operation", both required properties.
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let operation = property_text(element, "operation").ok_or_else(|| {
        GremlinError::profile("A property named 'operation' is missing.".to_owned())
    })?;
    Ok(Some(Box::new(PauseResume {
        operation: Operation::lookup(&operation),
        activation,
        requests: ctx.requests(),
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("pause-resume", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "pause-resume",
        name: "Pause and Resume",
        short_name: "Pause",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: true,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Pauses or resumes the running profile.",
        form: "action_plugins/pause_resume/PauseResumeAction.qml",
        icon: "\u{f4c4}",
        modes: None,
        box_values: &[BoxValue {
            key: "operation",
            label: "Operation",
            line: 1,
            editor: ValueEditor::List,
            shared: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType, InputValue};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A pause-resume action in the library plus its root.
    fn lib(id: &str, operation: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"pause-resume\">{}{}</action>",
            prop("operation", operation),
            prop("activation-mode", "press")
        )
    }

    /// A binding start whose one connection goes to the box `child` (16 S1).
    fn start(id: &str, child: &str) -> String {
        format!(
            "<binding id=\"{id}\"><behavior>button</behavior><connect id=\"c-{id}\" to=\"{child}\"/></binding>"
        )
    }

    /// Buttons 1, 2, 3: pause, resume, toggle. Button 4: a probe that counts calls.
    fn wiring() -> Wiring {
        let mut xml = String::from("<profile version=\"17\"><inputs>");
        for (id, (r, child)) in [
            (1, ("r1", "a1")),
            (2, ("r2", "a2")),
            (3, ("r3", "a3")),
            (4, ("r4", "probe")),
        ] {
            xml.push_str(&format!(
                "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                 <mode>Default</mode><input-id>{id}</input-id>{}</input>",
                start(r, child)
            ));
        }
        xml.push_str("</inputs><library>");
        for a in [
            lib("a1", "Pause"),
            lib("a2", "Resume"),
            lib("a3", "Toggle"),
            "<action id=\"probe\" type=\"probe\"></action>".to_owned(),
        ] {
            xml.push_str(&a);
        }
        xml.push_str("</library><modes><mode>Default</mode></modes></profile>");
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        factory.register("probe", build_probe);
        let mut w = Wiring::build(&profile, &factory).unwrap();
        w.start("Default");
        w
    }

    thread_local! {
        static HITS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    struct Probe;
    impl Action for Probe {
        fn process(&mut self, _e: &Event, _v: &mut Value, _c: &mut ActionContext<'_>) -> bool {
            HITS.with(|h| h.set(h.get() + 1));
            true
        }
    }

    fn build_probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Probe)))
    }

    fn press(w: &mut Wiring, id: u32) {
        let e = |p| {
            Event::new(
                InputType::JoystickButton,
                InputId::Index(id),
                STICK,
                InputValue::Button(p),
            )
        };
        w.process_event(e(true));
        w.process_event(e(false));
    }

    /// The probe: a press of button 4 reaches
    /// its action only while the program is not paused.
    fn paused(w: &mut Wiring) -> bool {
        HITS.with(|h| h.set(0));
        press(w, 4);
        HITS.with(|h| h.get()) == 0
    }

    /// Pause resume.
    #[test]
    fn pause_then_resume() {
        let mut w = wiring();
        assert!(!paused(&mut w));
        press(&mut w, 1);
        assert!(!w.is_active());
        assert!(paused(&mut w));
        press(&mut w, 2);
        assert!(!paused(&mut w));
    }

    /// Pause resume repeat: Pause twice stays paused.
    #[test]
    fn pause_twice_stays_paused() {
        let mut w = wiring();
        press(&mut w, 1);
        assert!(paused(&mut w));
        press(&mut w, 1);
        assert!(paused(&mut w));
        press(&mut w, 2);
        assert!(!paused(&mut w));
    }

    /// Toggle.
    #[test]
    fn toggle_flips_each_press() {
        let mut w = wiring();
        assert!(!paused(&mut w));
        for expected in [true, false, true, false] {
            press(&mut w, 3);
            assert_eq!(paused(&mut w), expected);
        }
    }

    #[test]
    fn only_the_press_acts_and_it_runs_while_paused() {
        let mut w = wiring();
        w.process_event(Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            STICK,
            InputValue::Button(false),
        ));
        assert!(w.is_active());
        press(&mut w, 1);
        // The paused program still runs Pause / Resume (the registry's `runs_while_paused`, 16 S49).
        press(&mut w, 2);
        assert!(w.is_active());
    }

    /// 16 S49: Pause and Resume and Load Profile are the only kinds that run while the profile is paused; the fact is
    /// the registry's flag, no longer a method of each run object.
    #[test]
    fn only_pause_and_load_profile_run_while_paused() {
        let kinds: Vec<&str> = crate::registry::declarations()
            .iter()
            .filter(|d| d.runs_while_paused)
            .map(|d| d.tag)
            .collect();
        assert_eq!(kinds, ["load-profile", "pause-resume"]);
    }

    #[test]
    fn an_unknown_operation_means_pause() {
        assert_eq!(Operation::lookup("Nap"), Operation::Pause);
        assert_eq!(Operation::lookup("Toggle"), Operation::Toggle);
    }

    #[test]
    fn a_missing_operation_fails_the_build() {
        let xml = format!(
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>{}</input></inputs>\
             <library><action id=\"a\" type=\"pause-resume\">{}</action></library>\
             <modes><mode>Default</mode></modes></profile>",
            start("r", "a"),
            prop("activation-mode", "press"),
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        assert!(crate::testkit::strict(Wiring::build(&profile, &factory)).is_err());
    }
}
