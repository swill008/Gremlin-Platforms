// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's `gremlin.common.input_to_ui_string` for the inputs that need no key
//! table (axes, buttons, hats, ...). A keyboard key's name comes from the layout, not tested here.

use std::collections::BTreeSet;

use crate::event::InputType;
use crate::health::Facts;
use crate::modules::{Claim, Kind};
use crate::references::{input_to_ui_string, IdKey};
use crate::wiring::LogicalDevice;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity_helpers_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("parity_helpers_expected.json"))
        .expect("valid JSON")
}

struct NoFacts;

impl Facts for NoFacts {
    fn plugged(&self, _: &str, _: &str) -> bool {
        false
    }
    fn device_name(&self, _: &str, _: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        0
    }
    fn xbox_pad_label(&self, _: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

#[test]
fn input_to_ui_string_is_what_python_wrote() {
    let golden = golden();
    let rows = golden["ui_string"].as_array().expect("ui_string");
    assert!(rows.len() > 20);
    for row in rows {
        let kind = InputType::from_name(row["type"].as_str().expect("type")).expect("type name");
        let id = IdKey::Num(row["id"].as_i64().expect("id"));
        assert_eq!(
            input_to_ui_string(&NoFacts, kind, &id).as_deref(),
            row["text"].as_str(),
            "{row}"
        );
    }
}
