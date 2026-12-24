// SPDX-License-Identifier: GPL-3.0-only

//! The Auto Mapping Tool's mapper (`gremlin_core::auto_mapping::generate`) against the old program's
//! `AutoMappingTool.generate_module_mappings` (`tests/testdata/auto_mapping.json`, saved answers, kept by
//! hand): the same result line, the same Map to vJoy actions, the same inputs
//! (with their numbers of actions) and the same claims written, for each case. The model is the
//! real one with the real action rules; the lists, the driver and the plugged-in devices are the
//! case's data.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use gremlin_actions::validity::rules;
use gremlin_core::auto_mapping::{
    generate, generate_recorded, DestRow, Limits, MapperWorld, Options, SourceRow,
};
use gremlin_core::event::InputType;
use gremlin_core::flow::{settings_of, FlowGraph, Lane, OUT};
use gremlin_core::modules::Claim;
use gremlin_core::profile_model::{
    CreateEnv, InputKey, LoadContext, ProfileModel, EDIT_REFUSED_TEXT,
};
use gremlin_core::profile_xml::{Element, Node};
use serde_json::Value;

/// The old program's closing note; 08 S97 (D-08-AUTOMAP-ONE-STEP) drops it from the Rust result line.
const PYTHON_NOT_SAVED_NOTE: &str = " The new actions are in the open profile and not saved yet. \
Use File › Save Profile to keep them, or load the profile again to undo.";
const GOLDEN: &str = include_str!("testdata/auto_mapping.json");
const EMPTY: &str = "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
     <macro-default-delay>0.05</macro-default-delay></settings>\
     <modes><mode>Default</mode><mode>Flight</mode><mode>Other</mode></modes></profile>";

fn new_model() -> ProfileModel {
    let ctx = LoadContext {
        rules: Some(Arc::new(rules())),
        ..LoadContext::default()
    };
    ProfileModel::load(EMPTY, None, &ctx).unwrap()
}

fn input_type(name: &str) -> InputType {
    InputType::from_name(name).unwrap()
}

fn claim_of(value: &Value) -> Claim {
    let ids = |key: &str| -> BTreeSet<u32> {
        value[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| u32::try_from(n.as_u64().unwrap()).unwrap())
            .collect()
    };
    Claim {
        buttons: ids("buttons"),
        axes: ids("axes"),
        hats: ids("hats"),
        friendly: value["friendly"].as_object().cloned().unwrap_or_default(),
        ..Claim::default()
    }
}

/// A case's lists, driver and devices; `written` records each claim the mapper writes.
struct World {
    case: Value,
    written: RefCell<Vec<Value>>,
}

impl World {
    fn flag(&self, key: &str) -> bool {
        self.case.get(key).and_then(Value::as_bool).unwrap_or(true)
    }
}

impl MapperWorld for World {
    fn input_modules(&self) -> Vec<SourceRow> {
        self.case["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| SourceRow {
                slug: s["slug"].as_str().unwrap().into(),
                name: s["name"].as_str().unwrap().into(),
                guid: s["guid"].as_str().unwrap().into(),
                folder_id: String::new(),
                dir: s["dir"].as_str().unwrap().into(),
                claim: claim_of(&s["claim"]),
            })
            .collect()
    }

    fn output_modules(&self) -> Vec<DestRow> {
        self.case["dests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| DestRow {
                slug: d["slug"].as_str().unwrap().into(),
                name: d["name"].as_str().unwrap().into(),
                path: format!("M/{}/module.json", d["slug"].as_str().unwrap()).into(),
                vjoy_id: u32::try_from(d["vjoyId"].as_u64().unwrap()).unwrap(),
                claim: claim_of(&d["claim"]),
            })
            .collect()
    }

    fn devices_in_folder(&self, dir: &Path) -> Vec<String> {
        let wanted = dir.to_string_lossy().replace('\\', "/");
        self.case["sources"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["dir"].as_str() == Some(wanted.as_str()))
            .flat_map(|s| s["folder_devices"].as_array().unwrap().clone())
            .map(|d| d.as_str().unwrap().to_owned())
            .collect()
    }

    fn vjoy_limits(&self, vjoy_id: u32) -> Option<Limits> {
        let entry = self.case["limits"]
            .get(vjoy_id.to_string())
            .cloned()
            .unwrap_or_else(|| serde_json::json!({"axes": [], "buttons": [], "hats": []}));
        if entry.is_null() {
            return None;
        }
        let ids = |key: &str| -> BTreeSet<u32> {
            entry[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| u32::try_from(n.as_u64().unwrap()).unwrap())
                .collect()
        };
        Some(Limits {
            axes: ids("axes"),
            buttons: ids("buttons"),
            hats: ids("hats"),
        })
    }

    fn write_claim(&self, dest: &DestRow, merged: &Claim) -> bool {
        if !self.flag("write_ok") {
            return false;
        }
        let list = |ids: &BTreeSet<u32>| Value::from(ids.iter().copied().collect::<Vec<_>>());
        self.written.borrow_mut().push(serde_json::json!({
            "slug": dest.slug,
            "buttons": list(&merged.buttons),
            "axes": list(&merged.axes),
            "hats": list(&merged.hats),
        }));
        true
    }

    fn create_env(&self, _behavior: InputType) -> CreateEnv {
        CreateEnv {
            vjoy_first: self.flag("can_create").then_some((1, Some(1))),
            ..CreateEnv::default()
        }
    }
}

fn set_value(action: &mut Element, name: &str, text: &str) {
    for node in &mut action.children {
        let Node::Element(p) = node else { continue };
        if p.tag == "property" && p.child("name").and_then(Element::text).as_deref() == Some(name) {
            for inner in &mut p.children {
                if let Node::Element(v) = inner {
                    if v.tag == "value" {
                        v.set_text(text);
                    }
                }
            }
        }
    }
}

fn property(action: &Element, name: &str) -> String {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default()
}

/// An input that already sends to a vJoy output (the case's `existing`).
fn add_existing(model: &mut ProfileModel, ex: &Value) {
    let key = InputKey::new(
        ex["device"].as_str().unwrap(),
        input_type(ex["type"].as_str().unwrap()),
        ex["id"].as_i64().unwrap(),
        ex["mode"].as_str().unwrap(),
    );
    let vjoy = ex["vjoy"].as_array().unwrap();
    let env = CreateEnv {
        vjoy_first: Some((1, Some(1))),
        ..CreateEnv::default()
    };
    let lane = Lane {
        mode: key.mode.clone(),
        binding: None,
    };
    let made = model
        .add_box("map-to-vjoy", key.input_type, lane, None, &env)
        .unwrap();
    let mut settings = settings_of(model.action(&made).unwrap());
    set_value(&mut settings, "vjoy-device-id", &vjoy[0].to_string());
    set_value(&mut settings, "vjoy-input-type", vjoy[1].as_str().unwrap());
    set_value(&mut settings, "vjoy-input-id", &vjoy[2].to_string());
    model.set_box_settings(&made, &settings).unwrap();
    let start = model.add_start(&key, key.input_type).unwrap();
    model.connect(&start, OUT, &made).unwrap();
}

/// Every Map to vJoy action an input has: (device, type, id, mode, vJoy, vJoy type, vJoy input).
fn sends(model: &ProfileModel) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let graph = FlowGraph::of(model.document());
    for input in model.inputs() {
        let starts: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
        for child in graph.reach(&starts) {
            let Some(action) = model.action(&child) else {
                continue;
            };
            if action.attribute("type") != Some("map-to-vjoy") {
                continue;
            }
            found.insert(
                Value::Array(vec![
                    Value::from(input.device_id.clone()),
                    Value::from(input.input_type.clone()),
                    Value::from(input.input_id.parse::<i64>().unwrap()),
                    Value::from(input.mode.clone()),
                    Value::from(property(action, "vjoy-device-id").parse::<i64>().unwrap()),
                    Value::from(property(action, "vjoy-input-type")),
                    Value::from(property(action, "vjoy-input-id").parse::<i64>().unwrap()),
                ])
                .to_string(),
            );
        }
    }
    found
}

fn options_of(case: &Value) -> Options {
    let o = &case["options"];
    let flag = |key: &str| o.get(key).and_then(Value::as_bool).unwrap_or(false);
    Options {
        mode: o["mode"].as_str().unwrap_or("Default").to_owned(),
        repeat_vjoy_inputs: flag("repeat_vjoy_inputs"),
        overwrite_used_inputs: flag("overwrite_used_inputs"),
        claim_outputs: flag("claim_outputs"),
        toolbar_mode: o
            .get("toolbar_mode")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
    }
}

fn slugs(list: &Value) -> Vec<String> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

/// Every case: the mapper answers the old program's result line and leaves the profile with the same
/// inputs, the same Map to vJoy actions and the same claims written. Fails on the old code: the
/// mapper did not exist in Rust (`AppTools::run_mapper` raised a TODO).
#[test]
fn the_mapper_matches_the_python_mapper_case_by_case() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() >= 15, "the golden holds the cases");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let expected = &case["expected"];
        let mut model = new_model();
        for ex in case
            .get("existing")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            add_existing(&mut model, ex);
        }
        let before = sends(&model);
        let world = World {
            case: case.clone(),
            written: RefCell::new(Vec::new()),
        };
        let report = generate(
            &mut model,
            &world,
            &slugs(&case["select"][0]),
            &slugs(&case["select"][1]),
            &options_of(case),
        )
        .unwrap();
        // The old program says "Made 1 actions" and "1 inputs kept their actions"; the Rust report words
        // one of each in the singular (full check 2026-12-14), so the golden is read the same way.
        let python_line = expected["report"]
            .as_str()
            .unwrap()
            .replace("Made 1 actions", "Made 1 action")
            .replace("1 inputs kept their actions", "1 input kept its actions")
            .replace(PYTHON_NOT_SAVED_NOTE, "");
        assert_eq!(report, python_line, "{name}: the result line");
        // The actions made: those now sending that were not before (an overwritten one that is
        // made again is in both).
        let made: BTreeSet<String> = expected["created"]
            .as_array()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect();
        let after = sends(&model);
        let new: BTreeSet<String> = after.difference(&before).cloned().collect();
        let remade: BTreeSet<String> = made.intersection(&before).cloned().collect();
        let python_new: BTreeSet<String> = made.difference(&remade).cloned().collect();
        assert_eq!(new, python_new, "{name}: the actions made");
        // Each input and how many actions it has now (an empty input is made where an output
        // is skipped, as in the old program).
        let mut inputs: Vec<Value> = model
            .inputs()
            .map(|i| {
                serde_json::json!([
                    i.device_id,
                    i.input_type,
                    i.input_id.parse::<i64>().unwrap(),
                    i.mode,
                    i.bindings.len()
                ])
            })
            .collect();
        inputs.sort_by_key(ToString::to_string);
        let mut want: Vec<Value> = expected["after"].as_array().unwrap().clone();
        want.sort_by_key(ToString::to_string);
        assert_eq!(inputs, want, "{name}: the inputs and their actions");
        assert_eq!(
            Value::from(world.written.borrow().clone()),
            expected["written"],
            "{name}: the claims written"
        );
    }
}

/// While a Run is going the mapper changes nothing and answers the edit lock's text (04 S49).
/// Fails on the old code: no mapper, so no lock to honour.
#[test]
fn a_running_profile_is_not_changed() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let case = golden["cases"][0].clone();
    let mut model = new_model();
    model.set_edit_lock(Some(Box::new(|| true)));
    let world = World {
        case: case.clone(),
        written: RefCell::new(Vec::new()),
    };
    let answer = generate(
        &mut model,
        &world,
        &slugs(&case["select"][0]),
        &slugs(&case["select"][1]),
        &options_of(&case),
    );
    assert_eq!(answer, Err(EDIT_REFUSED_TEXT.to_owned()));
    assert_eq!(model.inputs().count(), 0, "no input was made");
    assert!(world.written.borrow().is_empty(), "no claim was written");
}

/// A world whose vJoy outputs have no output module yet; the module is made when a run needs it.
struct Bare<'a> {
    inner: &'a World,
    made: RefCell<Vec<u32>>,
}

impl MapperWorld for Bare<'_> {
    fn input_modules(&self) -> Vec<SourceRow> {
        self.inner.input_modules()
    }
    fn output_modules(&self) -> Vec<DestRow> {
        self.inner
            .output_modules()
            .into_iter()
            .map(|d| DestRow {
                path: std::path::PathBuf::new(),
                claim: Claim::default(),
                ..d
            })
            .collect()
    }
    fn devices_in_folder(&self, dir: &Path) -> Vec<String> {
        self.inner.devices_in_folder(dir)
    }
    fn vjoy_limits(&self, vjoy_id: u32) -> Option<Limits> {
        self.inner.vjoy_limits(vjoy_id)
    }
    fn write_claim(&self, dest: &DestRow, merged: &Claim) -> bool {
        assert!(dest.has_module(), "a claim goes only into a made module");
        self.inner.write_claim(dest, merged)
    }
    fn make_output_module(&self, dest: &DestRow) -> Option<DestRow> {
        self.made.borrow_mut().push(dest.vjoy_id);
        Some(DestRow {
            path: format!("M/{}/module.json", dest.slug).into(),
            ..dest.clone()
        })
    }
    fn create_env(&self, behavior: InputType) -> CreateEnv {
        self.inner.create_env(behavior)
    }
}

/// 03 S119 / 08 S140: generating onto a vJoy with no output module makes the module first,
/// puts the claims "Also claim the matching outputs" adds into it, and the run's record holds
/// every input it made, before (none) and after. Fails on the old code: no `has_module`, no
/// `make_output_module`, no `generate_recorded`.
#[test]
fn a_vjoy_with_no_module_gets_its_module_and_the_run_is_recorded() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let case = golden["cases"][0].clone();
    let world = World {
        case: case.clone(),
        written: RefCell::new(Vec::new()),
    };
    let bare = Bare {
        inner: &world,
        made: RefCell::new(Vec::new()),
    };
    let mut model = new_model();
    let options = Options {
        claim_outputs: true,
        ..options_of(&case)
    };
    let (line, record) = generate_recorded(
        &mut model,
        &bare,
        &slugs(&case["select"][0]),
        &slugs(&case["select"][1]),
        &options,
    )
    .unwrap();
    assert!(!bare.made.borrow().is_empty(), "the module was made first");
    assert!(
        !world.written.borrow().is_empty(),
        "the claims went into it"
    );
    assert!(record.created > 0, "{line}");
    assert_eq!(record.inputs.len(), record.created);
    assert!(record
        .inputs
        .iter()
        .all(|t| t.before.is_none() && t.after.is_some()));
    assert_eq!(
        record.title(),
        format!(
            "Auto Mapping Tool: made {} {} in {}",
            record.created,
            if record.created == 1 {
                "action"
            } else {
                "actions"
            },
            options.mode
        )
    );
    assert!(!line.contains("not saved yet"), "{line}");
}

/// 08 S90, 16 S4: each made binding is a start with one connection to its Map to vJoy box, the box
/// has no place and no lane (a connected box needs none). Fails on the old code: a binding was a
/// root action holding the box in a list, so no start had a connection.
#[test]
fn a_made_binding_is_a_start_with_a_connection() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let case = golden["cases"][0].clone();
    let world = World {
        case: case.clone(),
        written: RefCell::new(Vec::new()),
    };
    let mut model = new_model();
    generate(
        &mut model,
        &world,
        &slugs(&case["select"][0]),
        &slugs(&case["select"][1]),
        &options_of(&case),
    )
    .unwrap();
    let mut starts = 0;
    for input in model.inputs() {
        for binding in &input.bindings {
            starts += 1;
            assert_eq!(binding.connections.len(), 1, "{}", input.input_id);
            let to = &binding.connections[0].to;
            let made = model.action(to).unwrap();
            assert_eq!(made.attribute("type"), Some("map-to-vjoy"));
            assert!(gremlin_core::flow::place_of(made).is_none());
            assert!(gremlin_core::flow::lane_of(made).is_none());
        }
    }
    assert!(starts > 0, "the case makes bindings");
}
