// SPDX-License-Identifier: GPL-3.0-only

//! Forgetting a device over fakes: every case of
//! `test/golden_files/device_forget_expected.json` (made by the frozen old program module,
//! saved answers, kept by hand) must give the same calls in the same order,
//! with the same History entry. Plus the pure list rules and a failing port.

use std::sync::Mutex;

use serde_json::{json, Map, Value as Json};

use super::*;
use crate::device_aliases::id_upper;
use crate::error::GremlinError;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/device_forget_expected.json");
const ALIASES: &str = "devices/display/aliases";

struct FakePort {
    config: Mutex<Map<String, Json>>,
    calibration: Json,
    events: Mutex<Vec<Json>>,
    fail_at: Option<&'static str>,
}

impl FakePort {
    fn log(&self, event: Json) {
        self.events.lock().unwrap().push(event);
    }

    fn check(&self, call: &'static str) -> Result<()> {
        if self.fail_at == Some(call) {
            // UNLOGGED: a fake hook raising whatever exception the old program's hook raised.
            return Err(GremlinError::Gremlin(crate::error::ErrorText::unlogged(
                format!("{call} raised"),
            )));
        }
        Ok(())
    }
}

fn text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

impl ForgetPort for FakePort {
    fn card_key(&self, name: &str) -> Result<String> {
        self.log(json!(["store", "card_key", name]));
        let slug = name
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        Ok(if slug.is_empty() {
            "device".to_owned()
        } else {
            slug
        })
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        self.log(json!(["cfg", "exists", text(key)]));
        Ok(self.config.lock().unwrap().contains_key(&text(key)))
    }

    fn value(&self, key: &Key) -> Result<Json> {
        self.log(json!(["cfg", "value", text(key)]));
        self.check("value")?;
        self.config
            .lock()
            .unwrap()
            .get(&text(key))
            .cloned()
            // UNLOGGED: a setting missing in a fake world, not a GremlinError.
            .ok_or_else(|| GremlinError::Gremlin(crate::error::ErrorText::unlogged("not found")))
    }

    fn entries(&self, section: &str, group: &str) -> Result<Vec<String>> {
        self.log(json!(["cfg", "entries", section, group, false]));
        if section == "calibration" {
            if let Some(axes) = self.calibration.get(group).and_then(Json::as_object) {
                return Ok(axes.keys().cloned().collect());
            }
        }
        Ok(Vec::new())
    }

    fn set(&self, key: &Key, value: &Json) -> Result<()> {
        self.log(json!(["cfg", "set", text(key), value]));
        self.check("set")?;
        self.config.lock().unwrap().insert(text(key), value.clone());
        Ok(())
    }

    fn alias_rows(&self) -> Result<Json> {
        self.log(json!(["alias", "ensure"]));
        self.log(json!(["cfg", "value", ALIASES]));
        Ok(self.config.lock().unwrap()[ALIASES].clone())
    }

    fn alias_forget(&self, device_id: &str) -> Result<bool> {
        let rows = self.config.lock().unwrap()[ALIASES]
            .as_array()
            .unwrap()
            .clone();
        let mut kept = Vec::new();
        let mut dropped = Vec::new();
        for row in &rows {
            let key = row[0].as_str().unwrap_or_default();
            match id_upper(key) {
                None => kept.push(row.clone()),
                Some(uid) if uid == device_id => dropped.push(json!(uid)),
                Some(_) => kept.push(row.clone()),
            }
        }
        self.log(json!(["alias", "forget", dropped]));
        if kept.len() == rows.len() {
            return Ok(false);
        }
        self.config
            .lock()
            .unwrap()
            .insert(ALIASES.to_owned(), Json::Array(kept));
        Ok(true)
    }

    fn history_title(&self, keys: &[String]) -> Result<String> {
        self.log(json!(["title", keys]));
        Ok(format!("Settings: {}", keys.join(", ")))
    }

    fn history_record(
        &self,
        title: &str,
        keys: &[String],
        before: &Map<String, Json>,
        after: &Map<String, Json>,
    ) -> Result<()> {
        self.log(json!(["history", "settings", title, {"keys": keys}, before, after]));
        Ok(())
    }

    fn config_changed(&self) -> Result<()> {
        self.log(json!(["notice", "configChanged"]));
        Ok(())
    }
}

fn port_of(case: &Json, fail_at: Option<&'static str>) -> FakePort {
    let mut config = case["config"].as_object().unwrap().clone();
    config.insert(ALIASES.to_owned(), case["aliases"].clone());
    if let Some(devices) = case["calibration"].as_object() {
        for (device, axes) in devices {
            for (axis, value) in axes.as_object().unwrap() {
                config.insert(format!("calibration/{device}/{axis}"), value.clone());
            }
        }
    }
    FakePort {
        config: Mutex::new(config),
        calibration: case["calibration"].clone(),
        events: Mutex::default(),
        fail_at,
    }
}

#[test]
fn every_case_gives_the_calls_the_frozen_python_made() {
    let golden: Vec<Json> = serde_json::from_str(GOLDEN).unwrap();
    assert!(golden.len() >= 8);
    for case in &golden {
        let name = case["name"].as_str().unwrap();
        let port = port_of(case, None);
        let device = case["device"].as_str().unwrap();
        let guid = case["guid"].as_str().unwrap();
        port.log(json!(["op", "forget_device", device, guid]));
        forget_device(&port, device, guid).unwrap();
        let after = Json::Object(port.config.lock().unwrap().clone());
        port.log(json!(["after", after]));
        let got = port.events.lock().unwrap().clone();
        let want = case["events"].as_array().unwrap();
        for (index, (have, expected)) in got.iter().zip(want).enumerate() {
            assert_eq!(have, expected, "{name}: event {index}");
        }
        assert_eq!(got.len(), want.len(), "{name}: number of events");
    }
}

#[test]
fn a_failing_call_stops_the_steps_after_it_as_the_exception_did() {
    let golden: Vec<Json> = serde_json::from_str(GOLDEN).unwrap();
    let case = &golden[0];
    let port = port_of(case, Some("set"));
    let failed = forget_device(&port, "Stick A", "ABCDEF01-2345-6789-ABCD-EF0123456789");
    assert!(failed.is_err());
    let events = port.events.lock().unwrap();
    assert!(events.iter().all(|e| e[0] != "history" && e[0] != "notice"));
    assert!(events.iter().any(|e| e[0] == "cfg" && e[1] == "set"));
}

#[test]
fn the_list_rules_match_the_python_ones() {
    assert_eq!(without("a, b ,c,,a", "a"), "b,c");
    assert_eq!(without("", "a"), "");
    assert_eq!(without_size("a=1x1, b=2x2 ,,c", "b"), "a=1x1,c");
    assert_eq!(without_size("a = 1x1,b=2", "a"), "b=2");
    assert_eq!(without_stacked("a+b|c+d|a+x|e", "a"), "c+d");
    assert_eq!(without_stacked("a+b+c", "a"), "b+c");
    assert_eq!(
        device_id(" {abcdef01-2345-6789-abcd-ef0123456789} "),
        "ABCDEF01-2345-6789-ABCD-EF0123456789"
    );
    assert_eq!(device_id("nope"), "");
    assert!(py_equal(&json!([1, 0.0, true]), &json!([true, 0, 1.0])));
    assert!(!py_equal(&json!([1]), &json!([1, 2])));
    assert!(!py_equal(&json!("1"), &json!(1)));
}
