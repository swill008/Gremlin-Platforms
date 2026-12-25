// SPDX-License-Identifier: GPL-3.0-only

//! Load Profile: a press asks for another profile file to be Run (05 Load Profile, 06 S16,
//! S105). The action only asks ([`Request::LoadProfile`]); the app does the hand-off on
//! the main thread: the unsaved-edits check, the missing-file notice, then Stop, open and
//! Run.

use gremlin_core::error::Result;
use gremlin_core::event::{Event, Value};
use gremlin_core::file_refs;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::{
    Action, ActionContext, ActionFactory, Activation, BuildContext, Request,
};

use crate::props::read_string;

/// The action's functor.
struct LoadProfile {
    activation: Activation,
    path: String,
}

impl Action for LoadProfile {
    /// Runs the action for one event.
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if !self.activation.should_execute(value, false) {
            return false;
        }
        // 05 S184: a profile that waits to be linked does nothing, quietly.
        if self.path.is_empty() {
            return false;
        }
        ctx.request(Request::LoadProfile(self.path.clone()));
        true
    }

    fn waits_for_end(&self) -> bool {
        self.activation.awaiting_end()
    }
}

/// The data read from XML: "load-profile" (required). With no file chosen the
/// feedback is an error, so the action is unfinished and left out; a file missing
/// now is only a warning, kept, and found missing at the hand-off.
fn build(element: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let activation = Activation::from_element(element)?;
    let path = read_string(element, "load-profile")?;
    if path.is_empty() {
        return Ok(None);
    }
    let path = if file_refs::is_unlinked(&path) {
        String::new()
    } else {
        path
    };
    Ok(Some(Box::new(LoadProfile { activation, path })))
}

pub fn register(factory: &mut ActionFactory) {
    factory.register("load-profile", build);
}

/// The registry's facts about this kind (16 S47-S50).
pub fn declaration() -> gremlin_core::action_registry::ActionDeclaration {
    use gremlin_core::action_registry::{
        ActionDeclaration, BoxValue, Heading, Points, ValueEditor,
    };
    use gremlin_core::event::InputType;
    ActionDeclaration {
        tag: "load-profile",
        name: "Load Profile",
        short_name: "Load",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton, InputType::Keyboard],
        points: Points::None,
        point_type: None,
        changes_value: false,
        runs_while_paused: true,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "Loads another profile.",
        form: "action_plugins/load_profile/LoadProfileAction.qml",
        icon: "\u{f37b}",
        modes: None,
        box_values: &[BoxValue {
            key: "profile",
            label: "Profile filename",
            line: 1,
            editor: ValueEditor::Card,
            shared: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::*;
    use gremlin_core::output::VJoyWrite;
    use gremlin_core::wiring::{LogicalDevice, Wiring};

    fn load(id: &str, path: &str, activation: &str) -> String {
        action(
            id,
            "load-profile",
            &format!(
                "{}{}",
                prop("string", "load-profile", path),
                prop("activation-mode", "activation-mode", activation)
            ),
        )
    }

    /// test/behaviour/profiles/amore_load_profile.xml: button 1 maps vJoy 1, button 2
    /// loads the other profile.
    fn setup(path: &str) -> (Wiring, gremlin_core::output::Recorder) {
        let p = profile(
            &[(STICK, "button", "1", "r1"), (STICK, "button", "2", "r2")],
            &[
                probe("m1", 1, "both"),
                load("lp", path, "press"),
                root("r1", &["m1"]),
                root("r2", &["lp"]),
            ],
        );
        wiring(&p, &factory(&[register]), LogicalDevice::default())
    }

    #[test]
    fn the_profile_before_the_switch_maps_its_own_buttons() {
        let (mut w, rec) = setup("b.xml");
        w.process_event(button(STICK, 1, true));
        w.process_event(button(STICK, 1, false));
        assert_eq!(
            writes(&rec),
            [VJoyWrite::Button(1, true), VJoyWrite::Button(1, false)]
        );
        assert!(w.take_profile_loads().is_empty());
    }

    #[test]
    fn a_press_asks_for_the_other_profile_and_the_release_does_not() {
        let (mut w, _) = setup("C:/profiles/amore_load_profile_b.xml");
        w.process_event(button(STICK, 2, true));
        assert_eq!(
            w.take_profile_loads(),
            ["C:/profiles/amore_load_profile_b.xml"]
        );
        w.process_event(button(STICK, 2, false));
        assert!(w.take_profile_loads().is_empty());
    }

    #[test]
    fn a_missing_file_is_still_asked_for_the_app_checks_it() {
        // test_a_missing_file_leaves_the_profile_running: the notice and the running
        // profile are the app's hand-off; the action asks either way.
        let (mut w, _) = setup("C:/nowhere/no_such_profile.xml");
        w.process_event(button(STICK, 2, true));
        assert_eq!(w.take_profile_loads(), ["C:/nowhere/no_such_profile.xml"]);
    }

    #[test]
    fn it_works_while_paused_and_stop_drops_an_untaken_request() {
        let (mut w, _) = setup("b.xml");
        w.set_active(false);
        w.process_event(button(STICK, 2, true));
        w.stop();
        assert!(w.take_profile_loads().is_empty());
        w.start("Default");
        w.set_active(false);
        w.process_event(button(STICK, 2, false));
        w.process_event(button(STICK, 2, true));
        assert_eq!(w.take_profile_loads(), ["b.xml"]);
    }

    /// 05 S184: a profile that waits to be linked is never asked for, on press or release.
    #[test]
    fn an_unlinked_profile_asks_for_nothing() {
        for path in ["<unlinked>C:/p/b.xml", "<profiles>\\b.xml"] {
            let (mut w, _) = setup(&path.replace('<', "&lt;").replace('>', "&gt;"));
            w.process_event(button(STICK, 2, true));
            w.process_event(button(STICK, 2, false));
            assert!(w.take_profile_loads().is_empty(), "{path}");
        }
    }

    #[test]
    fn no_file_chosen_is_unfinished_and_left_out() {
        let (mut w, _) = setup("");
        w.process_event(button(STICK, 2, true));
        assert!(w.take_profile_loads().is_empty());
    }
}
