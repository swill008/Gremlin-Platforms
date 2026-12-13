// SPDX-License-Identifier: GPL-3.0-only

//! The script host's answers against what today's Python answers
//! (`test/golden_files/script_host_parts.json`, made by `make_script_host_parts.py`): the
//! `MouseButton` and `AxisMode` lookups and their error texts, `MouseButtonAction`'s check,
//! `OscRow`'s derived fields and `JoystickDecorator`'s fields for good and bad guids.
//! The script only builds plain objects, plus the thread of one macro run the app plays
//! (`isinstance`, `name`, `daemon`, `is_alive`, `join`, `start`).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_scripting::{
    LogicalInput, LogicalInputs, LogicalState, ScriptApp, ScriptHost, ScriptServices,
};

/// Plays macro run 7 until the script's `MacroManager().stop()`.
#[derive(Default)]
struct App {
    stopped: AtomicBool,
}

impl ScriptApp for App {
    fn stop_all_macros(&self) {
        self.stopped.store(true, Ordering::SeqCst);
    }

    fn playing_macros(&self) -> Vec<u64> {
        if self.stopped.load(Ordering::SeqCst) {
            Vec::new()
        } else {
            vec![7]
        }
    }
}

/// The Logical Device the golden's generator made: button 3 "Fire" (pressed), axis 2 in group
/// Wing (0.25) and hat 1 (centred).
struct Controls;

impl Controls {
    fn all() -> Vec<LogicalInput> {
        let control = |uid: &str, input_type: &str, id: i64, label: &str, state| LogicalInput {
            uid: uid.to_owned(),
            input_type: input_type.to_owned(),
            input_id: id,
            label: label.to_owned(),
            user_label: String::new(),
            group: String::new(),
            hide_system: false,
            state,
        };
        let mut button = control(
            "b3uid",
            "JoystickButton",
            3,
            "Button 3",
            LogicalState::Button(true),
        );
        button.user_label = "Fire".to_owned();
        let mut axis = control(
            "a2uid",
            "JoystickAxis",
            2,
            "Axis 2",
            LogicalState::Axis(0.25),
        );
        axis.group = "Wing".to_owned();
        let hat = control("h1uid", "JoystickHat", 1, "Hat 1", LogicalState::Hat(0, 0));
        // `inputs_of_type`'s order: type name, then label.
        vec![axis, button, hat]
    }
}

impl LogicalInputs for Controls {
    fn by_uid(&self, uid: &str) -> Option<LogicalInput> {
        Self::all().into_iter().find(|c| c.uid == uid)
    }
    fn by_identifier(&self, input_type: &str, input_id: i64) -> Option<LogicalInput> {
        Self::all()
            .into_iter()
            .find(|c| c.input_type == input_type && c.input_id == input_id)
    }
    fn first_or_create(&self, types: &[String]) -> Option<LogicalInput> {
        Self::all()
            .into_iter()
            .find(|c| types.contains(&c.input_type))
    }
}

#[test]
fn the_host_answers_as_python_does_for_the_enums_rows_and_decorators() {
    let golden_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/script_host_parts.json");
    let golden_text = std::fs::read_to_string(golden_path).unwrap();
    let body = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("host_golden_body.py"),
    )
    .unwrap();
    // The golden's text goes in as a Python string literal.
    let literal = serde_json::to_string(&golden_text).unwrap();
    let source = format!("GOLDEN_TEXT = {literal}\n{body}");
    let path = std::env::temp_dir().join("script_host_golden_check.py");
    std::fs::write(&path, source).unwrap();
    let services = ScriptServices {
        app: Arc::new(App::default()),
        logical_inputs: Arc::new(Controls),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&path, &[], services).unwrap();
    std::fs::remove_file(&path).ok();
    // Each key where the host's answer differs from Python's; none.
    assert_eq!(host.global_repr("differences").unwrap(), "[]");
}
