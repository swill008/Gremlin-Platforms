// SPDX-License-Identifier: GPL-3.0-only

//! The binding edits against what the old program's binding edit module does on the same
//! profile: `testdata/expected.json.gz` (every edit kind, each refusal, an undo after each)
//! is saved answers, kept by hand; the profile, the text
//! of each refusal, the unsaved flag and the notices sent must match exactly after every
//! step.

use std::cell::Cell;
use std::collections::HashMap;

use serde_json::Value;

use super::*;
use crate::profile_model::LoadContext;

const IN_XML: &str = include_str!("testdata/in.xml");
const EXPECTED_GZ: &[u8] = include_bytes!("testdata/expected.json.gz");

/// The golden file: gzip of the JSON (each step holds the whole profile XML).
fn expected() -> Value {
    let mut raw = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(EXPECTED_GZ), &mut raw).unwrap();
    serde_json::from_slice(&raw).unwrap()
}

const STICK: &str = "7e1d2c3b-0000-11eb-8003-444553540000";

struct TestEnv {
    locked: Cell<bool>,
    notices: Cell<u64>,
    targets: HashMap<String, Vec<Target>>,
    labels: HashMap<String, String>,
    internal: HashMap<String, String>,
}

impl EditEnv for TestEnv {
    fn editing_locked(&self) -> bool {
        self.locked.get()
    }

    fn targets(&self, action: &Element) -> Vec<Target> {
        let id = action.attribute("id").unwrap_or_default();
        self.targets.get(id).cloned().unwrap_or_default()
    }

    fn input_label(&self, input_type: InputType, input_id: &InputId) -> String {
        self.labels
            .get(&format!("{}:{}", input_type.name(), input_id.table_key()))
            .cloned()
            .unwrap_or_else(|| panic!("no label for {} {input_id}", input_type.name()))
    }

    fn internal_name(&self, uid: &str) -> Option<String> {
        self.internal.get(uid).cloned()
    }

    fn actions_changed(&self) {
        self.notices.set(self.notices.get() + 1);
    }
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_owned()
}

fn row_of(value: &Value) -> RowRef {
    RowRef {
        device_guid: text(value, "device_guid"),
        mode: text(value, "mode"),
        inherited_from: text(value, "inherited_from"),
        input_type: InputType::from_name(value["input_type"].as_str().unwrap_or("invalid")).ok(),
        input_id: id_of(&value["input_id"]),
        binding_index: usize::try_from(value["binding_index"].as_u64().unwrap_or_default())
            .unwrap_or_default(),
        path: value["path"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|p| p.as_str().unwrap_or_default().to_owned())
                    .collect()
            })
            .unwrap_or_default(),
        action_tag: text(value, "action_tag"),
        target_keys: targets_of(&value["target_keys"]),
        source: text(value, "source"),
        action_name: text(value, "action_name"),
        input_label: text(value, "input_label"),
        custom_name: text(value, "custom_name"),
        file: String::new(),
    }
}

/// A number, a key (`{"scan", "extended"}`) or text.
fn id_of(value: &Value) -> InputId {
    if let Some(n) = value.as_i64() {
        InputId::Number(n)
    } else if let Some(text) = value.as_str() {
        InputId::from_text(text)
    } else if value.is_null() {
        InputId::default()
    } else {
        InputId::Key {
            scan: value["scan"].as_i64().unwrap(),
            extended: value["extended"].as_bool().unwrap(),
        }
    }
}

fn targets_of(value: &Value) -> Vec<Target> {
    value
        .as_array()
        .map(|all| {
            all.iter()
                .map(|t| {
                    t.as_array()
                        .map(|parts| {
                            parts
                                .iter()
                                .map(|p| p.as_str().unwrap_or_default().to_owned())
                                .collect()
                        })
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default()
}

fn env_of(doc: &Value) -> TestEnv {
    let targets = doc["targets"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(id, t)| (id.clone(), targets_of(t)))
        .collect();
    let labels = doc["labels"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    let internal = doc["internal"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    TestEnv {
        locked: Cell::new(false),
        notices: Cell::new(0),
        targets,
        labels,
        internal,
    }
}

fn fresh() -> ProfileModel {
    let mut model = ProfileModel::load(IN_XML, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    model
}

/// Runs one case; every step's profile text, flags and answers must be the old program's.
fn run_case(doc: &Value, case: &Value) {
    let name = text(case, "name");
    let env = env_of(doc);
    let mut model = fresh();
    let mut records: Vec<Option<Undo>> = Vec::new();
    for (n, step) in case["steps"].as_array().unwrap().iter().enumerate() {
        let want = &step["result"];
        let at = format!("{name} step {n} ({})", text(step, "op"));
        let row = row_of(&step["row"]);
        let mut answer_text: Option<String> = None;
        let mut error: Option<String> = None;
        let mut record: Option<Undo> = None;
        match step["op"].as_str().unwrap() {
            "lock" => env.locked.set(step["on"].as_bool().unwrap()),
            "describe" => answer_text = Some(describe(&row, Some(&model), &env)),
            "device_name" => {
                answer_text = Some(device_name(
                    step["guid"].as_str().unwrap(),
                    Some(&model),
                    &env,
                ));
            }
            "remove" => match remove_binding(&mut model, &env, &row) {
                Ok(r) => record = Some(r),
                Err(e) => error = Some(e.0),
            },
            "change" => {
                match change_vjoy_target(
                    &mut model,
                    &env,
                    &row,
                    step["vjoy"].as_i64().unwrap(),
                    step["kind"].as_str().unwrap(),
                    step["control"].as_i64().unwrap(),
                ) {
                    Ok(r) => record = Some(r),
                    Err(e) => error = Some(e.0),
                }
            }
            "undo" => {
                let of = usize::try_from(step["of"].as_u64().unwrap()).unwrap();
                let mut taken = records[of].take().expect("a record to undo");
                if let Err(e) = undo(&mut model, &env, &mut taken) {
                    error = Some(e.0);
                }
                records[of] = Some(taken);
            }
            other => panic!("unknown op {other}"),
        }
        if let Some(ok) = want["ok"].as_bool() {
            assert_eq!(error.is_none(), ok, "{at}: answer {error:?}");
        }
        if let Some(message) = want["error"].as_str() {
            assert_eq!(error.as_deref(), Some(message), "{at}: refusal text");
        }
        if let Some(kind) = want["kind"].as_str() {
            assert_eq!(record.as_ref().map(|r| r.kind.name()), Some(kind), "{at}");
        }
        if let (Some(want_text), Some(r)) = (want["text"].as_str(), &record) {
            assert_eq!(r.text, want_text, "{at}: the Undo text");
        }
        if let (Some(want_text), Some(got)) = (want["text"].as_str(), &answer_text) {
            assert_eq!(got, want_text, "{at}: the text");
        }
        assert_eq!(model.xml_text(), text(want, "xml"), "{at}: the profile");
        assert_eq!(
            model.has_unsaved_changes(),
            want["unsaved"].as_bool().unwrap(),
            "{at}: unsaved"
        );
        assert_eq!(
            env.notices.get(),
            want["notices"].as_u64().unwrap(),
            "{at}: notices"
        );
        records.push(record);
    }
}

#[test]
fn every_case_matches_python() {
    let doc: Value = expected();
    let cases = doc["cases"].as_array().unwrap();
    assert!(
        cases.len() > 120,
        "the golden file has {} cases",
        cases.len()
    );
    for case in cases {
        run_case(&doc, case);
    }
}

#[test]
fn refusal_texts_are_python_s_byte_for_byte() {
    let env = TestEnv {
        locked: Cell::new(false),
        notices: Cell::new(0),
        targets: HashMap::new(),
        labels: HashMap::new(),
        internal: HashMap::new(),
    };
    let mut model = fresh();
    let row = RowRef {
        device_guid: STICK.into(),
        mode: "Default".into(),
        input_type: Some(InputType::JoystickButton),
        input_id: InputId::Number(1),
        action_tag: "map-to-vjoy".into(),
        source: "library".into(),
        ..RowRef::default()
    };
    let error = remove_binding(&mut model, &env, &row).unwrap_err();
    assert_eq!(
        error.0,
        "A Device Library setup can't be changed from Search."
    );
    let error = change_vjoy_target(&mut model, &env, &RowRef::default(), 1, "key", 1).unwrap_err();
    assert_eq!(
        error.0,
        "A vJoy output is an axis, a button or a hat, not 'key'."
    );
}

#[test]
fn a_change_of_target_writes_the_settings_of_the_new_type() {
    let doc: Value = expected();
    let env = env_of(&doc);
    let mut model = fresh();
    let row = row_of(
        doc["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["target_keys"] == serde_json::json!([["vjoy", "1", "button", "5"]]))
            .unwrap(),
    );
    let record = change_vjoy_target(&mut model, &env, &row, 2, "axis", 4).unwrap();
    assert_eq!(record.kind, UndoKind::Target);
    let xml = model.xml_text();
    assert!(xml.contains("axis-mode") && xml.contains("axis-scaling"));
}

#[test]
fn a_replaced_action_forgets_the_settings_of_the_types_it_left() {
    let doc: Value = expected();
    let env = env_of(&doc);
    let row = row_of(
        doc["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["target_keys"] == serde_json::json!([["vjoy", "1", "button", "60"]]))
            .unwrap(),
    );
    let find = |m: &ProfileModel| {
        m.library()
            .iter()
            .find(|a| {
                a.attribute("type") == Some("map-to-vjoy")
                    && a.elements()
                        .any(|p| p.child("value").and_then(Element::text).as_deref() == Some("60"))
            })
            .and_then(|a| a.attribute("id"))
            .unwrap()
            .to_owned()
    };
    let inverted = |m: &ProfileModel, id: &str| {
        let action = m.action(id).unwrap();
        action
            .elements()
            .find(|p| p.child("name").and_then(Element::text).as_deref() == Some("button-inverted"))
            .and_then(|p| p.child("value"))
            .and_then(Element::text)
    };
    for replace in [false, true] {
        let mut model = fresh();
        let id = find(&model);
        change_vjoy_target(&mut model, &env, &row, 1, "axis", 2).unwrap();
        if replace {
            // Another object under the same id (a History restore, an import).
            let same = model.action(&id).unwrap().clone();
            model.add_action(same);
        }
        let mut again = row.clone();
        again.target_keys = Vec::new();
        change_vjoy_target(&mut model, &env, &again, 1, "button", 60).unwrap();
        let want = if replace { "False" } else { "True" };
        assert_eq!(
            inverted(&model, &id).as_deref(),
            Some(want),
            "replace {replace}"
        );
    }
}

/// 01 S208: Link… writes the picked path into the row's own Run Command (the one whose path
/// is the row's `file`, not the first of the input) and Undo puts the old text back. Fails
/// on the old code: there was no `link_file`.
#[test]
fn link_file_writes_the_path_into_the_right_action_and_undoes() {
    let prop = |name: &str, value: &str| {
        format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
    };
    let run = |id: &str, exe: &str| {
        format!(
            "<action id=\"{id}\" type=\"run-command\">{}{}</action>",
            prop("executable", exe),
            prop("arguments", "--quiet")
        )
    };
    let xml = format!(
        "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>20</input-id>\
         <action-configuration><root-action>r</root-action><behavior>button</behavior>\
         </action-configuration></input></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library>{}{}\
         <action id=\"r\" type=\"root\"><actions><action-id>a1</action-id>\
         <action-id>a2</action-id></actions></action></library>\
         <modes><mode>Default</mode></modes></profile>",
        run("a1", "&lt;unlinked&gt;C:\\a.exe"),
        run("a2", "&lt;unlinked&gt;C:\\b.exe"),
    );
    let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).unwrap();
    model.mark_clean();
    let env = TestEnv {
        locked: Cell::new(false),
        notices: Cell::new(0),
        targets: HashMap::new(),
        labels: HashMap::new(),
        internal: HashMap::new(),
    };
    let row = RowRef {
        device_guid: STICK.into(),
        mode: "Default".into(),
        input_type: Some(InputType::JoystickButton),
        input_id: InputId::Number(20),
        action_tag: "run-command".into(),
        source: "open".into(),
        input_label: "Button 20".into(),
        file: "<unlinked>C:\\b.exe".into(),
        ..RowRef::default()
    };
    let exe =
        |model: &ProfileModel, id: &str| property_value(model.action(id).unwrap(), "executable");
    let mut record = link_file(&mut model, &env, &row, "C:\\here\\b.exe").unwrap();
    assert_eq!(exe(&model, "a2").as_deref(), Some("C:\\here\\b.exe"));
    assert_eq!(exe(&model, "a1").as_deref(), Some("<unlinked>C:\\a.exe"));
    assert!(model.has_unsaved_changes());
    assert_eq!(env.notices.get(), 1);
    undo(&mut model, &env, &mut record).unwrap();
    assert_eq!(exe(&model, "a2").as_deref(), Some("<unlinked>C:\\b.exe"));
    // Nothing to link, and nothing else to link.
    let error = link_file(&mut model, &env, &row, " ").unwrap_err();
    assert_eq!(error.0, "Choose the file to link.");
    let other = RowRef {
        action_tag: "map-to-vjoy".into(),
        file: String::new(),
        ..row
    };
    assert!(link_file(&mut model, &env, &other, "C:\\x.exe").is_err());
}

/// An env that gives a device's names with padding and inner double spaces.
struct PaddedNames {
    alias: String,
    internal: Option<String>,
}

impl EditEnv for PaddedNames {
    fn editing_locked(&self) -> bool {
        false
    }
    fn targets(&self, _action: &Element) -> Vec<Target> {
        Vec::new()
    }
    fn input_label(&self, _input_type: InputType, _input_id: &InputId) -> String {
        String::new()
    }
    fn internal_name(&self, _uid: &str) -> Option<String> {
        self.internal.clone()
    }
    fn alias_name(&self, _uid: &str) -> String {
        self.alias.clone()
    }
}

/// 02 S151: `device_name` trims and squeezes inner spaces, for the user's name and for an
/// internal device's name alike. Fails on the old code: the internal name came back untouched
/// and the others were only trimmed at the ends ("My  Stick" kept its two spaces).
#[test]
fn device_name_squeezes_inner_spaces_under_the_naming_rule() {
    let alias = PaddedNames {
        alias: " My  Stick ".to_owned(),
        internal: None,
    };
    assert_eq!(device_name(STICK, None, &alias), "My Stick");
    let internal = PaddedNames {
        alias: String::new(),
        internal: Some("  Logical   device ".to_owned()),
    };
    assert_eq!(device_name(STICK, None, &internal), "Logical device");
}
