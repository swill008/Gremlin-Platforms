// SPDX-License-Identifier: GPL-3.0-only

//! The usages and references owners against the old program: every row `gremlin.usages.iter_usages`
//! gives and every `usages.find` answer, over the profile fixtures and the program's
//! state faked as the saved answers do (`testdata/expected.json`, kept by hand).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use serde_json::{Map, Value};

use super::*;
use crate::event::InputType;
use crate::modules::{Claim, Kind};
use crate::wiring::{LogicalControl, LogicalDevice};

const EXPECTED: &str = include_str!("testdata/expected.json");

type VjoyFake = (bool, Claim, BTreeMap<&'static str, BTreeSet<u32>>);

#[derive(Default)]
pub(crate) struct Fake {
    unplugged: HashSet<String>,
    vjoy: BTreeMap<u32, VjoyFake>,
    vjoy_names: BTreeMap<u32, String>,
    xbox_count: u32,
    xbox_available: bool,
    osc_targets: Vec<String>,
    osc_enabled: bool,
    osc_inputs: Vec<crate::osc_rows::OscInput>,
    controls: Vec<LogicalControl>,
    key_names: BTreeMap<String, String>,
    device_names: BTreeMap<String, String>,
}

impl Facts for Fake {
    fn plugged(&self, guid: &str, _name: &str) -> bool {
        !self.unplugged.contains(&guid_key(guid))
    }
    fn device_name(&self, guid: &str, _held: &str) -> String {
        self.device_names
            .get(&guid_key(guid))
            .cloned()
            .unwrap_or_default()
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.vjoy.get(&vjoy_id).is_none_or(|(listed, _, _)| !listed)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.vjoy
            .get(&vjoy_id)
            .map(|v| v.1.clone())
            .unwrap_or_default()
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        let bucket = match kind {
            Kind::Axis => "axes",
            Kind::Hat => "hats",
            _ => "buttons",
        };
        self.vjoy
            .get(&vjoy_id)
            .and_then(|v| v.2.get(bucket).cloned())
            .unwrap_or_default()
    }
    fn xbox_pad_count(&self) -> u32 {
        self.xbox_count
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        if pad == 1 {
            "Xbox 360 Controller".to_owned()
        } else {
            format!("Xbox 360 {pad}")
        }
    }
    fn xbox_available(&self) -> bool {
        self.xbox_available
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.osc_targets.clone()
    }
    fn osc_output_enabled(&self) -> bool {
        self.osc_enabled
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.osc_inputs
            .iter()
            .find(|r| r.uid_text() == Some(uid))
            .map(|r| (r.input_type, r.id))
    }
    fn file_accessible(&self, _path: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(self.controls.clone())
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        let key = format!("{scan_code},{}", if extended { "True" } else { "False" });
        self.key_names.get(&key).cloned().unwrap_or_default()
    }
}

impl UsageFacts for Fake {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.vjoy_names.get(&vjoy_id).cloned().unwrap_or_default()
    }
}

fn numbers(value: &Value) -> BTreeSet<u32> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect()
        })
        .unwrap_or_default()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_owned())
        .collect()
}

pub(crate) fn fake_from(spec: &Value, key_names: &Value) -> Fake {
    let mut fake = Fake {
        xbox_count: u32::try_from(spec["xbox"]["count"].as_u64().unwrap()).unwrap(),
        xbox_available: spec["xbox"]["available"].as_bool().unwrap(),
        osc_enabled: spec["osc"]["enabled"].as_bool().unwrap(),
        osc_targets: strings(&spec["osc"]["targets"]),
        osc_inputs: crate::osc_rows::load_inputs(&spec["osc"]["inputs"]).rows,
        unplugged: strings(&spec["unplugged"])
            .iter()
            .map(|g| guid_key(g))
            .collect(),
        key_names: key_names
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect(),
        device_names: spec["device_names"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect(),
        vjoy_names: spec["vjoy_names"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.parse().unwrap(), v.as_str().unwrap().to_owned()))
            .collect(),
        ..Fake::default()
    };
    for (id, v) in spec["vjoy"].as_object().unwrap() {
        let listed = v["listed"].as_bool().unwrap();
        let mut doc = Map::new();
        doc.insert(
            "claim".to_owned(),
            v.get("claim").cloned().unwrap_or(Value::Null),
        );
        let driver: BTreeMap<&'static str, BTreeSet<u32>> = if listed {
            ["axes", "buttons", "hats"]
                .iter()
                .map(|k| (*k, numbers(&v["driver"][*k])))
                .collect()
        } else {
            BTreeMap::new()
        };
        fake.vjoy
            .insert(id.parse().unwrap(), (listed, Claim::read(&doc), driver));
    }
    for c in spec["logical"].as_array().unwrap() {
        fake.controls.push(LogicalControl {
            input_type: InputType::from_name(c["type"].as_str().unwrap()).unwrap(),
            id: u32::try_from(c["id"].as_u64().unwrap()).unwrap(),
            uid: c["uid"].as_str().unwrap().to_owned(),
        });
    }
    fake
}

pub(crate) fn repo_file(relative: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "..", relative]
        .iter()
        .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn query_from(q: &Value) -> Query {
    let text = |name: &str| q[name].as_str().unwrap_or("").to_owned();
    Query {
        kind: text("kind"),
        device_guid: text("device_guid"),
        input_type: q["input_type"].as_i64().map(|n| match n {
            1 => InputType::Keyboard,
            2 => InputType::JoystickAxis,
            3 => InputType::JoystickButton,
            4 => InputType::JoystickHat,
            5 => InputType::Mouse,
            6 => InputType::VirtualButton,
            _ => InputType::Invalid,
        }),
        input_id: match &q["input_id"] {
            Value::Null => None,
            Value::Number(n) => Some(IdKey::Num(n.as_i64().unwrap())),
            Value::Array(a) => Some(IdKey::Key(a[0].as_i64().unwrap(), a[1].as_bool().unwrap())),
            Value::String(t) => Some(IdKey::Text(t.clone())),
            other => panic!("query id {other}"),
        },
        output: text("output"),
        output_id: q["output_id"].as_i64().unwrap_or(0),
        output_key: text("output_key"),
        mode: text("mode"),
        action_tag: text("action_tag"),
    }
}

#[test]
fn rows_and_finds_match_python() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    assert!(expected["skipped"].as_array().unwrap().is_empty());
    let mut rows = 0;
    let mut finds = 0;
    for run in expected["runs"].as_array().unwrap() {
        let name = format!("{} / {}", run["profile"], run["scenario"]);
        let spec = &expected["scenarios"][run["scenario"].as_str().unwrap()];
        let fake = fake_from(spec, &expected["key_names"]);
        let text = repo_file(run["profile"].as_str().unwrap());
        let profile = crate::profile_xml::read(&text).unwrap();
        let got = iter_usages(&profile, &fake);
        let want = run["refs"].as_array().unwrap();
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert_eq!(g.target.to_value(), w["target"], "{name}: ref {i} target");
            assert_eq!(g.usage.to_value(), w["usage"], "{name}: ref {i} usage");
        }
        assert_eq!(got.len(), want.len(), "{name}: number of refs");
        rows += got.len();
        for found in run["finds"].as_array().unwrap() {
            let query = query_from(&found["query"]);
            let got: Vec<Value> = find(&profile, &fake, &query)
                .iter()
                .map(Usage::to_value)
                .collect();
            let want = found["usages"].as_array().unwrap();
            for (i, (g, w)) in got.iter().zip(want).enumerate() {
                assert_eq!(g, w, "{name}: find {} row {i}", found["query"]);
            }
            assert_eq!(got.len(), want.len(), "{name}: find {}", found["query"]);
            finds += 1;
        }
    }
    assert!(rows > 600 && finds > 100, "{rows} rows, {finds} finds");
}

#[test]
fn path_keys_read_as_python_does() {
    assert_eq!(refs::path_key(""), "");
    assert_eq!(
        refs::path_key("C:/Users/Nobody/Profiles/../Other.gremlin"),
        "c:\\users\\nobody\\other.gremlin"
    );
    assert_eq!(refs::path_key("C:\\A\\.\\B\\\\C"), "c:\\a\\b\\c");
    assert_eq!(refs::path_key("c:\\"), "c:\\");
    assert_eq!(
        refs::path_key("\\\\Server\\Share\\X\\..\\Y"),
        "\\\\server\\share\\y"
    );
}

/// `MapToXboxData._from_xml` (action_plugins/map_to_xbox/__init__.py, `_read_xml_property`
/// then `XboxTarget.from_string`, falling back to `_default_target(self.behavior_type)`):
/// a file's action is built as a button action, so every missing, empty, unknown or
/// wrong-typed target reads as A whatever the binding is (the golden rows of
/// `usages_xbox_default.xml` show the same through `iter_usages`).
#[test]
fn xbox_target_defaults_to_a_and_normalises_a_good_one() {
    let action = |property: &str| {
        crate::profile_xml::parse_element(&format!(
            r#"<action id="x" type="map-to-xbox">{property}</action>"#
        ))
        .unwrap()
    };
    let string = |value: &str| {
        format!(
            r#"<property type="string"><name>xbox-target</name><value>{value}</value></property>"#
        )
    };
    assert_eq!(actions::xbox_target_of(&action("")), "a");
    assert_eq!(actions::xbox_target_of(&action(&string(""))), "a");
    assert_eq!(actions::xbox_target_of(&action(&string("xb"))), "a");
    assert_eq!(actions::xbox_target_of(&action(&string("dpad up"))), "a");
    assert_eq!(
        actions::xbox_target_of(&action(
            r#"<property type="int"><name>xbox-target</name><value>dpad</value></property>"#
        )),
        "a"
    );
    assert_eq!(
        actions::xbox_target_of(&action(&string(" Left-Stick-X "))),
        "left_stick_x"
    );
    assert_eq!(actions::xbox_target_of(&action(&string("DPAD"))), "dpad");
}

/// 05 S184, 01 S208: a Run Command or Load Profile that waits to be linked shows its file
/// name (never the mark) in the Bindings text and in Search, says what it waits for, and
/// declares no missing file. Fails on the old code: the text showed `<unlinked>...`, a Load
/// Profile declared a missing profile.
#[test]
fn a_file_waiting_for_a_link_shows_its_name_and_is_no_missing_file() {
    let text = "<profile version=\"16\"><inputs>\
        <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
        <action-configuration><root-action>r</root-action><behavior>button</behavior></action-configuration></input></inputs><library>\
        <action id=\"a\" type=\"run-command\"><property type=\"string\"><name>executable</name><value>&lt;unlinked&gt;C:\\t\\hello.exe</value></property>\
        <property type=\"string\"><name>arguments</name><value>--quiet</value></property></action>\
        <action id=\"p\" type=\"load-profile\"><property type=\"string\"><name>load-profile</name><value>&lt;user&gt;\\flying.xml</value></property></action>\
        <action id=\"r\" type=\"root\"><actions><action-id>a</action-id><action-id>p</action-id></actions></action></library>\
        <modes><mode>Default</mode></modes></profile>";
    let profile = crate::profile_xml::read(text).unwrap();
    let uses = iter_usages(&profile, &Fake::default());
    let acts: Vec<&Ref> = uses
        .iter()
        .filter(|r| r.usage.role == "uses-action")
        .collect();
    assert_eq!(acts.len(), 2);
    assert_eq!(acts[0].usage.text, "Run Command: hello.exe");
    assert_eq!(acts[0].usage.texts, ["C:\\t\\hello.exe", "--quiet"]);
    let waiting = acts[0].usage.unlinked.clone().unwrap();
    assert_eq!(waiting.kind, "program");
    assert_eq!(waiting.path, "<unlinked>C:\\t\\hello.exe");
    assert_eq!(acts[1].usage.text, "Load Profile: flying.xml");
    assert_eq!(acts[1].usage.unlinked.clone().unwrap().kind, "profile");
    assert!(
        !uses.iter().any(|r| r.usage.role == "loads-profile"),
        "no missing-file reference"
    );
}
