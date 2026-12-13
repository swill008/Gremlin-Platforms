// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy selector's rules against the Python program's `OutputModuleDevices`
//! (`test/golden_files/output_module_devices_expected.json`, made by
//! `make_output_module_devices_expected.py`): every step's signals, in order, and every
//! property.

use std::sync::Mutex;

use serde_json::{json, Map, Value};

use super::*;

const GOLDEN: &str =
    include_str!("../../../../../test/golden_files/output_module_devices_expected.json");

/// The world as the golden writes it: modules with their claim and the driver's ids
/// (`null`: the driver doesn't list the device).
struct World {
    modules: Mutex<Vec<Value>>,
    osc: Map<String, Value>,
}

impl OutputDevicesPort for World {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        let mut list: Vec<OutputModuleInfo> = self
            .modules
            .lock()
            .unwrap()
            .iter()
            .map(|m| {
                let mut doc = Map::new();
                doc.insert("claim".into(), m["claim"].clone());
                OutputModuleInfo {
                    vjoy_id: u32::try_from(m["vjoy_id"].as_u64().unwrap()).unwrap(),
                    name: m["name"].as_str().unwrap().to_owned(),
                    claim: Claim::read(&doc),
                }
            })
            .collect();
        list.sort_by_key(|m| m.vjoy_id);
        list
    }

    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        let bucket = match kind {
            Kind::Axis => "axes",
            Kind::Button => "buttons",
            Kind::Hat => "hats",
            Kind::Key => return BTreeSet::new(),
        };
        self.modules
            .lock()
            .unwrap()
            .iter()
            .find(|m| m["vjoy_id"].as_u64() == Some(u64::from(vjoy_id)))
            .and_then(|m| m["driver"][bucket].as_array())
            .map(|ids| {
                ids.iter()
                    .map(|i| u32::try_from(i.as_u64().unwrap()).unwrap())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn osc_uid(&self, kind: Kind, number: u32) -> Option<String> {
        self.osc
            .get(&format!("{}:{number}", kind.name()))
            .and_then(Value::as_str)
            .map(str::to_owned)
    }
}

fn events_json(events: &[Event]) -> Value {
    Value::Array(
        events
            .iter()
            .map(|event| match event {
                Event::ChoicesChanged => json!(["choicesChanged", []]),
                Event::ValidTypesChanged => json!(["validTypesChanged", []]),
                Event::CurrentSelectionChanged(v, t, i) => {
                    json!(["currentSelectionChanged", [v, t, i]])
                }
                Event::CurrentValuesChanged(v, i) => json!(["currentValuesChanged", [v, i]]),
            })
            .collect(),
    )
}

fn props_json(devices: &OutputDevices) -> Value {
    json!({
        "vjoyDevices": devices.vjoy_devices(),
        "inputChoices": devices.input_choices(),
        "validTypes": devices.valid_types(),
        "hasValidVJoyDevices": devices.has_valid(),
        "currentUnclaimed": devices.current_unclaimed(),
        "currentReason": devices.current_reason(),
    })
}

#[test]
fn every_step_sends_and_answers_as_python_does() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let osc = golden["osc_uids"].as_object().unwrap().clone();
    let mut steps_run = 0;
    for world in golden["worlds"].as_array().unwrap() {
        let name = world["name"].as_str().unwrap();
        let port = Arc::new(World {
            modules: Mutex::new(world["modules"].as_array().unwrap().clone()),
            osc: osc.clone(),
        });
        let mut devices = OutputDevices::new(port.clone());
        for (n, step) in world["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}, step {n} ({})", step["call"]);
            let args = step["args"].as_array().cloned().unwrap_or_default();
            let result: Result<Vec<Event>, String> = match step["call"].as_str().unwrap() {
                "validTypes" => {
                    let names: Vec<String> = args[0]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect();
                    devices.set_valid_types(&names)
                }
                "setInitialState" => devices.set_initial_state(
                    args[0].as_i64().unwrap(),
                    args[1].as_str().unwrap(),
                    args[2].as_i64().unwrap(),
                ),
                "setState" => {
                    Ok(devices.set_state(args[0].as_str().unwrap(), args[1].as_str().unwrap()))
                }
                "world" => {
                    *port.modules.lock().unwrap() = step["modules"].as_array().unwrap().clone();
                    Ok(devices.update_choices())
                }
                other => panic!("{at}: unknown call {other}"),
            };
            let (events, error) = match result {
                Ok(events) => (events, String::new()),
                Err(error) => (Vec::new(), error),
            };
            assert_eq!(events_json(&events), step["signals"], "{at}: signals");
            // `str(GremlinError)` is the text in quotes (a `KeyError` subclass).
            let wanted = step["error"].as_str().unwrap().trim_matches('\'');
            assert_eq!(error, wanted, "{at}: error");
            assert_eq!(props_json(&devices), step["props"], "{at}: properties");
            steps_run += 1;
        }
    }
    assert!(steps_run >= 44, "the golden has its steps");
}
