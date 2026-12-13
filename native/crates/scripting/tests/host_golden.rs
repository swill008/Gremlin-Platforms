// SPDX-License-Identifier: GPL-3.0-only

//! The script host's answers against what today's Python answers
//! (`test/golden_files/script_host_parts.json`, made by `make_script_host_parts.py`): the
//! `MouseButton` and `AxisMode` lookups and their error texts, `MouseButtonAction`'s check,
//! `OscRow`'s derived fields and `JoystickDecorator`'s fields for good and bad guids.
//! The script only builds plain objects, plus the thread of one macro run the app plays
//! (`isinstance`, `name`, `daemon`, `is_alive`, `join`, `start`).

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use gremlin_scripting::{
    LogicalInput, LogicalInputs, LogicalState, ScriptApp, ScriptHost, ScriptServices, ScriptValue,
};

/// The Logical Device the golden's generator made: button 3 "Fire" (pressed), axis 2 in group
/// Wing (0.25) and hat 1 (centred). The script changes it by calling `MacroManager().stop()`
/// (see `App`).
#[derive(Default)]
struct Controls {
    rows: Mutex<Vec<LogicalInput>>,
}

impl Controls {
    fn new() -> Self {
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
        Self {
            rows: Mutex::new(vec![axis, button, hat]),
        }
    }

    fn locked(&self) -> MutexGuard<'_, Vec<LogicalInput>> {
        self.rows
            .lock()
            .unwrap_or_else(|e| panic!("the controls' lock is poisoned: {e}"))
    }

    fn all(&self) -> Vec<LogicalInput> {
        self.locked().clone()
    }

    /// The generator's three steps, one per `stop()`: new values, the button's names, then the
    /// button deleted.
    fn step(&self, step: usize) {
        let mut rows = self.locked();
        match step {
            0 => {
                for row in rows.iter_mut() {
                    row.state = match row.input_type.as_str() {
                        "JoystickButton" => LogicalState::Button(false),
                        "JoystickAxis" => LogicalState::Axis(-0.5),
                        _ => LogicalState::Hat(0, 1),
                    };
                }
            }
            1 => {
                let Some(button) = rows.iter_mut().find(|c| c.uid == "b3uid") else {
                    panic!("the golden's button is gone before its rename");
                };
                button.label = "Trigger".to_owned();
                button.user_label = "Pull".to_owned();
                button.group = "Left".to_owned();
                button.hide_system = true;
            }
            _ => rows.retain(|c| c.uid != "b3uid"),
        }
    }
}

impl LogicalInputs for Controls {
    fn by_uid(&self, uid: &str) -> Option<LogicalInput> {
        self.all().into_iter().find(|c| c.uid == uid)
    }
    fn by_identifier(&self, input_type: &str, input_id: i64) -> Option<LogicalInput> {
        self.all()
            .into_iter()
            .find(|c| c.input_type == input_type && c.input_id == input_id)
    }
    fn first_or_create(&self, types: &[String]) -> Option<LogicalInput> {
        self.all()
            .into_iter()
            .find(|c| types.contains(&c.input_type))
    }
}

/// Plays macro run 7. The first three `MacroManager().stop()` calls of the script change the
/// Logical Device (the live-control steps); the fourth ends run 7.
struct App {
    stops: AtomicUsize,
    controls: Arc<Controls>,
}

impl ScriptApp for App {
    fn stop_all_macros(&self) {
        let stop = self.stops.fetch_add(1, Ordering::SeqCst);
        if stop < 3 {
            self.controls.step(stop);
        }
    }

    fn playing_macros(&self) -> Vec<u64> {
        if self.stops.load(Ordering::SeqCst) > 3 {
            Vec::new()
        } else {
            vec![7]
        }
    }
}

/// The saved values the generator's "saved" cases hand the host, by variable name: each
/// case's "resolved" uid, type and number.
fn saved_values(golden: &serde_json::Value) -> HashMap<String, ScriptValue> {
    let Some(cases) = golden["logical"]["saved"].as_object() else {
        panic!("the golden has no logical.saved cases");
    };
    cases
        .iter()
        .map(|(name, case)| {
            let resolved = &case["resolved"];
            let (Some(uid), Some(input_type), Some(input_id)) = (
                resolved[0].as_str(),
                resolved[1].as_str(),
                resolved[2].as_i64(),
            ) else {
                panic!("the golden's resolved values of {name} are not uid, type, number");
            };
            (
                name.clone(),
                ScriptValue::Logical {
                    uid: uid.to_owned(),
                    input_type: input_type.to_owned(),
                    input_id,
                },
            )
        })
        .collect()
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
    let golden: serde_json::Value = serde_json::from_str(&golden_text).unwrap();
    let controls = Arc::new(Controls::new());
    let services = ScriptServices {
        app: Arc::new(App {
            stops: AtomicUsize::new(0),
            controls: Arc::clone(&controls),
        }),
        logical_inputs: controls,
        saved_values: saved_values(&golden),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&path, &[], services).unwrap();
    std::fs::remove_file(&path).ok();
    // Each key where the host's answer differs from Python's; none.
    assert_eq!(host.global_repr("differences").unwrap(), "[]");
}
