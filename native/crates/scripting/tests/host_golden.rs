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

use gremlin_scripting::{ScriptApp, ScriptHost, ScriptServices};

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
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&path, &[], services).unwrap();
    std::fs::remove_file(&path).ok();
    // Each key where the host's answer differs from Python's; none.
    assert_eq!(host.global_repr("differences").unwrap(), "[]");
}
