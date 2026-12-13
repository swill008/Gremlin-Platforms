// SPDX-License-Identifier: GPL-3.0-only

//! Parity with Python `gremlin/device_helpers.py` `AxisChangeSignificanceTracker` with
//! `record_crossings=True` (the Macro recorder's only use; J3 checklist item 3). Golden:
//! `test/golden_files/parity2_expected.json` (`make_parity2_expected.py` runs the Python
//! class with a fake clock; the tracker is made at time 0).
//!
//! Not covered: `record_crossings=False` (no Rust twin; the recorder always records them).

use super::*;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    all["significance"]["trackers"].clone()
}

#[test]
fn every_tracker_script_gives_the_python_answers() {
    for script in golden().as_array().unwrap() {
        let name = script["name"].as_str().unwrap();
        let mut tracker = Tracker {
            last_time: 0.0,
            last_value: script["initial"].as_f64().unwrap(),
            min_change: script["min_change"].as_f64().unwrap(),
            min_interval: script["min_interval"].as_f64().unwrap(),
        };
        for step in script["steps"].as_array().unwrap() {
            assert_eq!(
                tracker
                    .is_significant(step["value"].as_f64().unwrap(), step["t"].as_f64().unwrap()),
                step["expect"].as_bool().unwrap(),
                "{name}: {step}"
            );
        }
    }
}
