// SPDX-License-Identifier: GPL-3.0-only

//! Change Mode: Switch, Cycle, Previous, Unwind and Temporary mode changes, asked of the
//! wiring through [`Requests`].

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, Activation, BuildContext, Request,
    Requests, SharedModeSequence,
};

/// `ChangeType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChangeType {
    Switch,
    Cycle,
    Previous,
    Unwind,
    Temporary,
}

impl ChangeType {
    /// `ChangeType.lookup` (action_plugins/change_mode/__init__.py:47): unknown means Switch.
    fn lookup(text: &str) -> Self {
        match text {
            "Cycle" => Self::Cycle,
            "Previous" => Self::Previous,
            "Unwind" => Self::Unwind,
            "Temporary" => Self::Temporary,
            _ => Self::Switch,
        }
    }
}

/// `ChangeModeFunctor`.
struct ChangeMode {
    change_type: ChangeType,
    target_modes: Vec<String>,
    activation: Activation,
    requests: Requests,
    /// A Cycle's own position (`self._mode_sequence`, :69-71).
    sequence: SharedModeSequence,
    /// A Temporary change pressed and not yet released.
    in_temporary: bool,
}

impl Action for ChangeMode {
    /// `ChangeModeFunctor.__call__` (:81).
    fn process(&mut self, _event: &Event, value: &mut Value, _ctx: &mut ActionContext<'_>) -> bool {
        let temporary = self.change_type == ChangeType::Temporary;
        let pressed = match value.current {
            InputValue::Button(p) => p,
            InputValue::Axis(v) => v != 0.0,
            InputValue::Hat(d) => d != gremlin_core::event::HatDirection::Center,
        };
        // From another mode only a Temporary change's release comes (06 S38).
        if value.mode_type() == ModeType::Foreign && !(temporary && !pressed) {
            return false;
        }
        if !self.activation.should_execute(value, false) && !temporary {
            return false;
        }
        // No mode to go to: nothing to do.
        if matches!(
            self.change_type,
            ChangeType::Switch | ChangeType::Cycle | ChangeType::Temporary
        ) && self.target_modes.is_empty()
        {
            return false;
        }
        match self.change_type {
            ChangeType::Switch => {
                self.requests
                    .push(Request::SwitchMode(self.target_modes[0].clone()));
            }
            ChangeType::Previous => self.requests.push(Request::PreviousMode),
            ChangeType::Cycle => self.requests.push(Request::Cycle(self.sequence.clone())),
            ChangeType::Unwind => self.requests.push(Request::UnwindMode),
            ChangeType::Temporary => {
                if pressed {
                    self.requests
                        .push(Request::TemporaryMode(self.target_modes[0].clone()));
                    self.in_temporary = true;
                } else if self.in_temporary {
                    // Unwinds only while the current mode is this temporary target
                    // (`_release_temporary_mode`, :133).
                    self.in_temporary = false;
                    self.requests
                        .push(Request::ReleaseTemporary(self.target_modes[0].clone()));
                }
            }
        }
        true
    }

    /// True while a Temporary change waits for its release (06 S38).
    fn waits_for_end(&self) -> bool {
        self.in_temporary
    }
}

/// Every `target-mode` at or below `element` (Python `node.iter("target-mode")`, :219).
fn collect_targets(element: &Element, out: &mut Vec<String>) -> Result<()> {
    if element.tag == "target-mode" {
        out.push(property_text(element, "name").ok_or_else(|| {
            GremlinError::Profile("A property named 'name' is missing.".to_owned())
        })?);
    }
    for child in element.elements() {
        collect_targets(child, out)?;
    }
    Ok(())
}

/// What Change Mode's warnings read (`user_feedback`, :241): whether its type needs a target
/// mode (Switch, Temporary, Cycle) and its target modes; None when the data can't be read.
pub(crate) fn feedback_data(element: &Element) -> Option<(bool, Vec<String>)> {
    let change_type = ChangeType::lookup(&property_text(element, "change-type")?);
    let mut targets = Vec::new();
    collect_targets(element, &mut targets).ok()?;
    let needs_target = matches!(
        change_type,
        ChangeType::Switch | ChangeType::Temporary | ChangeType::Cycle
    );
    Some((needs_target, targets))
}

/// `ChangeModeData._from_xml` (:213): "change-type" (required), the `target-mode` nodes,
/// and the base class's "activation-mode" (base_classes.py:265).
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let change_type = property_text(element, "change-type").ok_or_else(|| {
        GremlinError::Profile("A property named 'change-type' is missing.".to_owned())
    })?;
    let mut target_modes = Vec::new();
    collect_targets(element, &mut target_modes)?;
    Ok(Some(Box::new(ChangeMode {
        change_type: ChangeType::lookup(&change_type),
        sequence: SharedModeSequence::new(target_modes.clone()),
        target_modes,
        activation,
        requests: ctx.requests(),
        in_temporary: false,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("change-mode", build);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::event::{InputId, InputType};
    use gremlin_core::profile_xml::read;
    use gremlin_core::wiring::Wiring;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn prop(name: &str, value: &str) -> String {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    }

    /// A change-mode library action: `targets` are its target-mode names.
    fn change(id: &str, kind: &str, activation: &str, targets: &[&str]) -> String {
        let t: String = targets
            .iter()
            .map(|n| format!("<target-mode>{}</target-mode>", prop("name", n)))
            .collect();
        format!(
            "<action id=\"{id}\" type=\"change-mode\">{}{t}{}</action>",
            prop("change-type", kind),
            prop("activation-mode", activation)
        )
    }

    fn root(id: &str, child: &str) -> String {
        format!(
            "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id></actions>{}</action>",
            prop("activation-mode", "disallowed")
        )
    }

    /// Mirrors test/behaviour/profiles/modes.xml: Default, Parent, Child 1 / Child 2 /
    /// Child Child 1 below Parent, and the top-level Independant.
    const MODES: &str = "<mode>Default</mode><mode>Independant</mode>\
        <mode parent=\"Default\">Parent</mode>\
        <mode parent=\"Parent\">Child 1</mode><mode parent=\"Parent\">Child 2</mode>\
        <mode parent=\"Child 1\">Child Child 1</mode>";

    /// A wiring where each (button, library xml) binding is in every mode listed.
    fn wiring_of(buttons: &[(u32, String, &str)], modes: &[&str]) -> Wiring {
        let mut xml = String::from("<profile version=\"16\"><inputs>");
        let mut library = String::new();
        for (n, (button, action, id)) in buttons.iter().enumerate() {
            for mode in modes {
                xml.push_str(&format!(
                    "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                     <mode>{mode}</mode><input-id>{button}</input-id><action-configuration>\
                     <root-action>r{n}</root-action><behavior>button</behavior>\
                     </action-configuration></input>"
                ));
            }
            library.push_str(action);
            library.push_str(&root(&format!("r{n}"), id));
        }
        xml.push_str(&format!(
            "</inputs><library>{library}</library><modes>{MODES}</modes></profile>"
        ));
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        let mut w = Wiring::build(&profile, &factory).unwrap();
        w.start("Default");
        w.drain_mode_changes();
        w
    }

    fn ev(button: u32, pressed: bool) -> Event {
        Event::new(
            InputType::JoystickButton,
            InputId::Index(button),
            STICK,
            InputValue::Button(pressed),
        )
    }

    fn tap(w: &mut Wiring, button: u32) {
        w.process_event(ev(button, true));
        w.process_event(ev(button, false));
    }

    const ALL: [&str; 6] = [
        "Default",
        "Parent",
        "Child 1",
        "Child 2",
        "Child Child 1",
        "Independant",
    ];

    fn switch(id: &str, target: &str) -> (String, String) {
        (change(id, "Switch", "press", &[target]), id.to_owned())
    }

    /// Mirrors test_modes.py `test_simple`: Switch, then Unwind back up.
    #[test]
    fn switch_then_unwind() {
        let (s, sid) = switch("s", "Parent");
        let u = change("u", "Unwind", "press", &[]);
        let mut w = wiring_of(&[(1, s, &sid), (2, u, "u")], &ALL);
        tap(&mut w, 1);
        assert_eq!(w.current_mode(), "Parent");
        tap(&mut w, 2);
        assert_eq!(w.current_mode(), "Default");
        // No action in a mode without history.
        tap(&mut w, 2);
        assert_eq!(w.current_mode(), "Default");
    }

    /// Mirrors test_change_mode.py `test_a_change_runs_on_the_press_only`.
    #[test]
    fn a_change_runs_on_the_press_only() {
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        w.process_event(ev(1, true));
        assert_eq!(w.current_mode(), "Parent");
        w.process_event(ev(1, false));
        assert_eq!(w.current_mode(), "Parent");
        assert_eq!(w.drain_mode_changes(), ["Parent"]);
    }

    /// Mirrors test_change_mode.py `test_switch_to_the_current_mode_changes_nothing`.
    #[test]
    fn switch_to_the_current_mode_changes_nothing() {
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        tap(&mut w, 1);
        w.drain_mode_changes();
        tap(&mut w, 1);
        assert_eq!(w.current_mode(), "Parent");
    }

    /// Mirrors test_modes.py `test_cycling` and test_change_mode.py
    /// `test_cycle_starts_at_the_first_mode_when_the_current_is_not_in_it`.
    #[test]
    fn cycle_starts_at_the_first_mode_and_wraps() {
        let c = change("c", "Cycle", "press", &["Parent", "Independant"]);
        let mut w = wiring_of(&[(2, c, "c")], &ALL);
        assert_eq!(w.current_mode(), "Default");
        for name in ["Parent", "Independant", "Parent", "Independant"] {
            tap(&mut w, 2);
            assert_eq!(w.current_mode(), name);
        }
    }

    /// `ModeSequence.next(current, known)`: a mode the profile lacks is stepped over.
    #[test]
    fn cycle_steps_over_a_mode_the_profile_lacks() {
        let c = change("c", "Cycle", "press", &["Parent", "Gone", "Independant"]);
        let mut w = wiring_of(&[(2, c, "c")], &ALL);
        for name in ["Parent", "Independant", "Parent"] {
            tap(&mut w, 2);
            assert_eq!(w.current_mode(), name);
        }
    }

    /// Mirrors test_modes.py `test_previous`: Previous swaps the top two modes.
    #[test]
    fn previous_swaps_the_top_two_modes() {
        let (s, sid) = switch("s", "Parent");
        let p = change("p", "Previous", "press", &[]);
        let mut w = wiring_of(&[(1, s, &sid), (2, p, "p")], &ALL);
        tap(&mut w, 1);
        assert_eq!(w.current_mode(), "Parent");
        for _ in 0..3 {
            tap(&mut w, 2);
            assert_eq!(w.current_mode(), "Default");
            tap(&mut w, 2);
            assert_eq!(w.current_mode(), "Parent");
        }
    }

    /// Mirrors test_modes.py `test_temporary_no_inheritance`: the mode lasts while held.
    #[test]
    fn temporary_lasts_while_held() {
        let t = change("t", "Temporary", "both", &["Independant"]);
        let mut w = wiring_of(&[(2, t, "t")], &ALL);
        w.process_event(ev(2, true));
        assert_eq!(w.current_mode(), "Independant");
        // 06 S38: the pending press waits for its release.
        w.process_event(ev(2, false));
        assert_eq!(w.current_mode(), "Default");
    }

    /// Mirrors test_modes.py `test_temporary_inheritance`: the hold button is bound in
    /// Parent and the temporary mode is below it.
    #[test]
    fn temporary_from_a_child_mode_returns_to_it() {
        let (s, sid) = switch("s", "Parent");
        let t = change("t", "Temporary", "both", &["Child Child 1"]);
        let mut w = wiring_of(&[(1, s, &sid), (4, t, "t")], &ALL);
        tap(&mut w, 1);
        w.process_event(ev(4, true));
        assert_eq!(w.current_mode(), "Child Child 1");
        w.process_event(ev(4, false));
        assert_eq!(w.current_mode(), "Parent");
    }

    /// Mirrors test_change_mode.py
    /// `test_a_button_held_over_a_mode_change_is_released_in_its_press_mode`: the button
    /// is bound only in Default, so in Independant the release reaches the press mode's
    /// binding as Foreign (06 S38) and still ends the temporary mode.
    #[test]
    fn a_foreign_release_still_ends_a_temporary_mode() {
        let t = change("t", "Temporary", "both", &["Independant"]);
        let mut w = wiring_of(&[(2, t, "t")], &["Default"]);
        w.process_event(ev(2, true));
        assert_eq!(w.current_mode(), "Independant");
        w.process_event(ev(2, false));
        assert_eq!(w.current_mode(), "Default");
    }

    /// `_release_temporary_mode` unwinds only from its own temporary mode: a Switch made
    /// while the Temporary button is held stays after the release.
    #[test]
    fn a_temporary_release_leaves_a_mode_changed_meanwhile() {
        let t = change("t", "Temporary", "both", &["Independant"]);
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(2, t, "t"), (1, s, &sid)], &ALL);
        w.process_event(ev(2, true));
        assert_eq!(w.current_mode(), "Independant");
        tap(&mut w, 1);
        assert_eq!(w.current_mode(), "Parent");
        w.process_event(ev(2, false));
        assert_eq!(w.current_mode(), "Parent");
        assert_eq!(w.drain_mode_changes(), ["Independant", "Parent"]);
    }

    /// A release never starts a Switch.
    #[test]
    fn switch_ignores_a_release() {
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        w.process_event(ev(1, false));
        assert_eq!(w.current_mode(), "Default");
    }

    #[test]
    fn switch_cycle_and_temporary_without_a_target_do_nothing() {
        for kind in ["Switch", "Cycle", "Temporary"] {
            let a = change("a", kind, "both", &[]);
            let mut w = wiring_of(&[(1, a, "a")], &ALL);
            tap(&mut w, 1);
            assert_eq!(w.current_mode(), "Default");
            assert!(w.drain_mode_changes().is_empty());
        }
    }

    #[test]
    fn an_unknown_change_type_means_switch() {
        assert_eq!(ChangeType::lookup("Teleport"), ChangeType::Switch);
        assert_eq!(ChangeType::lookup("Cycle"), ChangeType::Cycle);
    }

    #[test]
    fn a_missing_change_type_fails_the_build() {
        let a = format!(
            "<action id=\"a\" type=\"change-mode\">{}</action>",
            prop("activation-mode", "press")
        );
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
             <action-configuration><root-action>r</root-action><behavior>button</behavior>\
             </action-configuration></input></inputs><library>{a}{}</library>\
             <modes>{MODES}</modes></profile>",
            root("r", "a")
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        assert!(Wiring::build(&profile, &factory).is_err());
    }
}
