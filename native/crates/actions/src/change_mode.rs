// SPDX-License-Identifier: GPL-3.0-only

//! Change Mode: Switch, Cycle, Previous, Unwind and Temporary mode changes, asked of the
//! wiring through [`Requests`].

use gremlin_core::error::{GremlinError, Result};
use gremlin_core::event::{Event, InputValue, ModeType, Value};
use gremlin_core::mode_notice::{self, ModeCause};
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
    /// Unknown means Switch.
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

/// The action's functor.
struct ChangeMode {
    change_type: ChangeType,
    target_modes: Vec<String>,
    activation: Activation,
    requests: Requests,
    /// A Cycle's own position (its mode sequence).
    sequence: SharedModeSequence,
    /// A Temporary change pressed and not yet released.
    in_temporary: bool,
    /// The cause its mode changes carry (04 S101): the bound input and the label the user
    /// gave the action. None outside a binding.
    cause: Option<ModeCause>,
}

impl ChangeMode {
    /// Asks for `request`, naming this action's input as the cause first.
    fn ask(&self, request: Request) {
        if let Some(cause) = &self.cause {
            self.requests.push(Request::Cause(cause.clone()));
        }
        self.requests.push(request);
    }
}

impl Action for ChangeMode {
    /// Runs the action for one event.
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
            ChangeType::Switch => self.ask(Request::SwitchMode(self.target_modes[0].clone())),
            ChangeType::Previous => self.ask(Request::PreviousMode),
            ChangeType::Cycle => self.ask(Request::Cycle(self.sequence.clone())),
            ChangeType::Unwind => self.ask(Request::UnwindMode),
            ChangeType::Temporary => {
                if pressed {
                    self.ask(Request::TemporaryMode(self.target_modes[0].clone()));
                    self.in_temporary = true;
                } else if self.in_temporary {
                    // Unwinds only while the current mode is this temporary target
                    // (the temporary-mode release); the release names its button.
                    self.in_temporary = false;
                    self.ask(Request::ReleaseTemporary(self.target_modes[0].clone()));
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

/// Every `target-mode` at or below `element` (a depth-first walk).
fn collect_targets(element: &Element, out: &mut Vec<String>) -> Result<()> {
    if element.tag == "target-mode" {
        out.push(property_text(element, "name").ok_or_else(|| {
            GremlinError::profile("A property named 'name' is missing.".to_owned())
        })?);
    }
    for child in element.elements() {
        collect_targets(child, out)?;
    }
    Ok(())
}

/// The modes a Change Mode box's settings name: its target modes, in file order (the registry's
/// `modes`, 16 S91; 04 S46). A target with no name names none.
pub(crate) fn target_modes(element: &Element) -> Vec<String> {
    fn walk(element: &Element, out: &mut Vec<String>) {
        if element.tag == "target-mode" {
            out.extend(property_text(element, "name"));
        }
        for child in element.elements() {
            walk(child, out);
        }
    }
    let mut out = Vec::new();
    walk(element, &mut out);
    out
}

/// What Change Mode's warnings read: whether its type needs a target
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

/// The modes a Change Mode box names that `known` (the profile's modes) doesn't hold, each once,
/// in file order; empty for any other kind of box. Health, the box's mark and the box's own
/// warning all read this one rule (04 S46).
pub fn missing_modes(element: &Element, known: &[String]) -> Vec<String> {
    if element.attribute("type") != Some("change-mode") {
        return Vec::new();
    }
    let mut missing: Vec<String> = Vec::new();
    for mode in target_modes(element) {
        if !known.contains(&mode) && !missing.contains(&mode) {
            missing.push(mode);
        }
    }
    missing
}

/// A Change Mode whose type needs a target mode (Switch, Temporary, Cycle) and has none: it is
/// kept and saved, does nothing, and Health lists it (04 S46). Not unfinished.
pub fn has_no_mode(element: &Element) -> bool {
    element.attribute("type") == Some("change-mode")
        && feedback_data(element).is_some_and(|(needs, targets)| needs && targets.is_empty())
}

/// The data read from XML: "change-type" (required), the `target-mode` nodes,
/// and the base class's "activation-mode".
fn build(element: &Element, ctx: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let change_type = property_text(element, "change-type").ok_or_else(|| {
        GremlinError::profile("A property named 'change-type' is missing.".to_owned())
    })?;
    let mut target_modes = Vec::new();
    collect_targets(element, &mut target_modes)?;
    let cause = ctx
        .input_names()
        .map(|(device_id, device, input)| ModeCause::Input {
            device_id: device_id.to_owned(),
            device: device.to_owned(),
            input: input.to_owned(),
            action_label: mode_notice::renamed_label(
                property_text(element, "action-label").as_deref(),
            ),
        });
    Ok(Some(Box::new(ChangeMode {
        change_type: ChangeType::lookup(&change_type),
        sequence: SharedModeSequence::new(target_modes.clone()),
        target_modes,
        activation,
        requests: ctx.requests(),
        in_temporary: false,
        cause,
    })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("change-mode", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, SharedItem, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "change-mode",
        name: "Change Mode",
        short_name: "Mode",
        heading: Heading::LogicAndTiming,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: true,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Switches the profile to another mode.",
        form: "action_plugins/change_mode/ChangeModeAction.qml",
        icon: "\u{f544}",
        modes: Some(target_modes),
        box_values: &[
            BoxValue {
                key: "change_type",
                label: "Change type",
                line: 1,
                editor: ValueEditor::List,
                shared: None,
            },
            BoxValue {
                key: "target",
                label: "Mode",
                line: 1,
                editor: ValueEditor::List,
                shared: Some(SharedItem::Mode),
            },
        ],
    }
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

    /// A binding start whose one connection goes to the box `child` (16 S1).
    fn start(id: &str, child: &str) -> String {
        format!(
            "<binding id=\"{id}\"><behavior>button</behavior><connect id=\"c-{id}\" to=\"{child}\"/></binding>"
        )
    }

    /// The modes of the old behaviour profile: Default, Parent, Child 1 / Child 2 /
    /// Child Child 1 below Parent, and the top-level Independant.
    const MODES: &str = "<mode>Default</mode><mode>Independant</mode>\
        <mode parent=\"Default\">Parent</mode>\
        <mode parent=\"Parent\">Child 1</mode><mode parent=\"Parent\">Child 2</mode>\
        <mode parent=\"Child 1\">Child Child 1</mode>";

    /// A wiring where each (button, library xml) binding is in every mode listed.
    fn wiring_of(buttons: &[(u32, String, &str)], modes: &[&str]) -> Wiring {
        let mut xml = String::from("<profile version=\"17\"><inputs>");
        let mut library = String::new();
        for (n, (button, action, id)) in buttons.iter().enumerate() {
            // One start per mode's input, all connected to the one box (a box shared by two controls, 16 S10).
            for (k, mode) in modes.iter().enumerate() {
                xml.push_str(&format!(
                    "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
                     <mode>{mode}</mode><input-id>{button}</input-id>{}</input>",
                    start(&format!("r{n}-{k}"), id)
                ));
            }
            library.push_str(action);
        }
        xml.push_str(&format!(
            "</inputs><library>{library}</library><modes>{MODES}</modes>\
             <devices><device><device-id>{STICK}</device-id>\
             <device-name>EVO R</device-name></device></devices></profile>"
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

    /// `change` on press with the user's own `label` for the action (on press, as
    /// `switch`: a Switch on both would switch again, to the same mode, on the release).
    fn labelled(id: &str, kind: &str, targets: &[&str], label: &str) -> String {
        change(id, kind, "press", targets).replacen(
            "</action>",
            &format!("{}</action>", prop("action-label", label)),
            1,
        )
    }

    /// The new modes of drained mode-change records.
    fn modes_of(changes: Vec<mode_notice::ModeChange>) -> Vec<String> {
        changes.into_iter().map(|c| c.mode).collect()
    }

    fn pressed(device: &str, input: &str, label: Option<&str>) -> Option<ModeCause> {
        Some(ModeCause::Input {
            device_id: STICK.to_owned(),
            device: device.to_owned(),
            input: input.to_owned(),
            action_label: label.map(str::to_owned),
        })
    }

    /// The pill's name for a device when the user has not renamed it: the profile's own.
    fn profile_name(_id: &str, profile: &str) -> String {
        profile.to_owned()
    }

    fn switch(id: &str, target: &str) -> (String, String) {
        (change(id, "Switch", "press", &[target]), id.to_owned())
    }

    /// Switch, then Unwind back up.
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

    /// A change runs on the press only.
    #[test]
    fn a_change_runs_on_the_press_only() {
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        w.process_event(ev(1, true));
        assert_eq!(w.current_mode(), "Parent");
        w.process_event(ev(1, false));
        assert_eq!(w.current_mode(), "Parent");
        assert_eq!(modes_of(w.drain_mode_changes()), ["Parent"]);
    }

    /// 04 S101 (user 2026-12-20): a Switch on press and release makes one record, not two.
    /// On the old code the release switched to the mode it was already in and made a second
    /// record ("Parent" twice).
    #[test]
    fn a_switch_on_both_makes_one_record() {
        let s = change("s", "Switch", "both", &["Parent"]);
        let mut w = wiring_of(&[(1, s, "s")], &ALL);
        w.drain_mode_changes();
        w.process_event(ev(1, true));
        w.process_event(ev(1, false));
        assert_eq!(modes_of(w.drain_mode_changes()), ["Parent"]);
    }

    /// 04 S101: a Switch to the mode the program is in makes no record (old code: one).
    #[test]
    fn a_switch_to_the_current_mode_makes_no_record() {
        let (s, sid) = switch("s", "Default");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        w.drain_mode_changes();
        w.process_event(ev(1, true));
        assert!(w.drain_mode_changes().is_empty());
    }

    /// Switch to the current mode changes nothing.
    #[test]
    fn switch_to_the_current_mode_changes_nothing() {
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(1, s, &sid)], &ALL);
        tap(&mut w, 1);
        w.drain_mode_changes();
        tap(&mut w, 1);
        assert_eq!(w.current_mode(), "Parent");
    }

    /// Cycling, and a cycle that starts at the first mode when the current one is not in it.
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

    /// Previous swaps the top two modes.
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

    /// The mode lasts while held.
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

    /// The hold button is bound in Parent and the temporary mode is below it.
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

    /// A button held over a mode change is released in its press mode: the button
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

    /// The temporary-mode release unwinds only from its own temporary mode: a Switch made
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
        assert_eq!(modes_of(w.drain_mode_changes()), ["Independant", "Parent"]);
    }

    /// 04 S101, S102: a Switch's record names the pressed input, and the action's label
    /// only when the user renamed it.
    #[test]
    fn a_switch_record_names_its_input_and_a_renamed_label() {
        let boost = labelled("b", "Switch", &["Parent"], "Boost");
        let plain = labelled("p", "Switch", &["Independant"], "Change Mode");
        let mut w = wiring_of(&[(5, boost, "b"), (6, plain, "p")], &ALL);
        tap(&mut w, 5);
        let changes = w.drain_mode_changes();
        assert_eq!(changes.len(), 1);
        let c = &changes[0];
        assert_eq!(
            (c.previous.as_str(), c.mode.as_str(), c.held),
            ("Default", "Parent", false)
        );
        assert_eq!(c.cause, pressed("EVO R", "Button 5", Some("Boost")));
        assert_eq!(
            mode_notice::pill_text(c, &profile_name).as_deref(),
            Some("Default → Parent · Boost (EVO R Button 5)")
        );
        tap(&mut w, 6);
        let c = w.drain_mode_changes().remove(0);
        assert_eq!(c.cause, pressed("EVO R", "Button 6", None));
        assert_eq!(
            mode_notice::pill_text(&c, &profile_name).as_deref(),
            Some("Parent → Independant · EVO R Button 6")
        );
    }

    /// 04 S101, S102: a Temporary press is held; its release names the released button.
    #[test]
    fn a_temporary_record_is_held_and_its_release_names_the_button() {
        let t = change("t", "Temporary", "both", &["Independant"]);
        let mut w = wiring_of(&[(2, t, "t")], &ALL);
        w.process_event(ev(2, true));
        let press = w.drain_mode_changes().remove(0);
        assert!(press.held);
        assert_eq!(press.cause, pressed("EVO R", "Button 2", None));
        assert_eq!(
            mode_notice::header_text(Some(press.mode.as_str()), press.held),
            "Mode: Independant (held)"
        );
        w.process_event(ev(2, false));
        let release = w.drain_mode_changes().remove(0);
        assert_eq!(
            (release.previous.as_str(), release.mode.as_str()),
            ("Independant", "Default")
        );
        assert!(!release.held);
        assert_eq!(
            mode_notice::pill_text(&release, &profile_name).as_deref(),
            Some("Independant → Default · EVO R Button 2")
        );
        assert_eq!(
            mode_notice::header_text(Some(release.mode.as_str()), release.held),
            "Mode: Default"
        );
    }

    /// 04 S102: a Switch made while a Temporary button is held is not held, and the later
    /// release makes no record, so the header stays on the mode the program is in.
    #[test]
    fn a_switch_while_a_temporary_is_held_is_not_held() {
        let t = change("t", "Temporary", "both", &["Independant"]);
        let (s, sid) = switch("s", "Parent");
        let mut w = wiring_of(&[(2, t, "t"), (1, s, &sid)], &ALL);
        w.process_event(ev(2, true));
        tap(&mut w, 1);
        w.process_event(ev(2, false));
        let changes = w.drain_mode_changes();
        assert_eq!(modes_of(changes.clone()), ["Independant", "Parent"]);
        let last = changes.last().unwrap();
        assert_eq!(w.current_mode(), last.mode);
        assert_eq!(
            mode_notice::header_text(Some(last.mode.as_str()), last.held),
            "Mode: Parent"
        );
    }

    /// 04 S102: two Temporary modes released out of order. The first release changes
    /// nothing (its mode is not on top); the second goes back to the first temporary mode,
    /// still held, and the header shows the mode the runtime is really in.
    #[test]
    fn two_temporary_modes_released_out_of_order() {
        let a = change("a", "Temporary", "both", &["Independant"]);
        let b = change("b", "Temporary", "both", &["Parent"]);
        let mut w = wiring_of(&[(2, a, "a"), (3, b, "b")], &ALL);
        w.process_event(ev(2, true));
        w.process_event(ev(3, true));
        assert_eq!(modes_of(w.drain_mode_changes()), ["Independant", "Parent"]);
        w.process_event(ev(2, false));
        assert_eq!(w.current_mode(), "Parent");
        assert!(w.drain_mode_changes().is_empty());
        w.process_event(ev(3, false));
        let changes = w.drain_mode_changes();
        assert_eq!(changes.len(), 1);
        let c = &changes[0];
        assert_eq!(w.current_mode(), c.mode);
        assert_eq!(
            (c.previous.as_str(), c.mode.as_str(), c.held),
            ("Parent", "Independant", true)
        );
        assert_eq!(c.cause, pressed("EVO R", "Button 3", None));
        assert_eq!(
            mode_notice::header_text(Some(w.current_mode()), c.held),
            "Mode: Independant (held)"
        );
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
            "<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>{}</input></inputs>\
             <library>{a}</library><modes>{MODES}</modes></profile>",
            start("r", "a")
        );
        let profile = read(&xml).unwrap();
        let mut factory = ActionFactory::new();
        register(&mut factory);
        assert!(crate::testkit::strict(Wiring::build(&profile, &factory)).is_err());
    }
}
