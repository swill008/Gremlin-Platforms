// SPDX-License-Identifier: GPL-3.0-only

//! The usages and references owners against the old program: every row the old iter usages module
//! gives and every `usages.find` answer, over the profile fixtures and the program's
//! state faked as the saved answers do (`testdata/expected.json`, kept by hand). The rows the
//! conversion changed were given again by this program and checked to differ only in the layout
//! (U1 a), as the Search index's are; the rows of an input whose binding reached nothing are gone
//! with it (04 S68).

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
fn rows_and_finds_match_the_saved_answers() {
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

/// `MapToXboxData._from_xml` (action_plugins/map_to_xbox/__init__.py, read xml property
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
    let text = "<profile version=\"17\"><inputs>\
        <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
        <binding id=\"r\"><behavior>button</behavior><connect id=\"k1\" to=\"a\"/><connect id=\"k2\" to=\"p\"/></binding></input></inputs><library>\
        <action id=\"a\" type=\"run-command\"><property type=\"string\"><name>executable</name><value>&lt;unlinked&gt;C:\\t\\hello.exe</value></property>\
        <property type=\"string\"><name>arguments</name><value>--quiet</value></property></action>\
        <action id=\"p\" type=\"load-profile\"><property type=\"string\"><name>load-profile</name><value>&lt;user&gt;\\flying.xml</value></property></action>\
        </library>\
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

/// A fake that counts how often each question is asked.
struct Counting {
    inner: Fake,
    asked: std::cell::RefCell<BTreeMap<String, usize>>,
}

impl Counting {
    fn new(inner: Fake) -> Self {
        Self {
            inner,
            asked: Default::default(),
        }
    }
    fn note(&self, question: String) {
        *self.asked.borrow_mut().entry(question).or_default() += 1;
    }
    fn most(&self) -> usize {
        self.asked.borrow().values().copied().max().unwrap_or(0)
    }
}

impl Facts for Counting {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.note(format!("plugged {guid}"));
        self.inner.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.note(format!("name {guid} {held}"));
        self.inner.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.note(format!("off {vjoy_id}"));
        self.inner.vjoy_off(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.note(format!("claim {vjoy_id}"));
        self.inner.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.note(format!("driver {vjoy_id} {}", kind.name()));
        self.inner.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.note("pad count".to_owned());
        self.inner.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.note(format!("pad label {pad}"));
        self.inner.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.note("xbox available".to_owned());
        self.inner.xbox_available()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.note("osc targets".to_owned());
        self.inner.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.note("osc enabled".to_owned());
        self.inner.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.note(format!("osc input {uid}"));
        self.inner.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.note(format!("file {path}"));
        self.inner.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        self.note("logical".to_owned());
        self.inner.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.note(format!("key {scan_code} {extended}"));
        self.inner.key_name(scan_code, extended)
    }
}

impl UsageFacts for Counting {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.note(format!("module name {vjoy_id}"));
        self.inner.vjoy_module_name(vjoy_id)
    }
}

/// One batch over a device's inputs gives the rows `item_usages_alone` gives per input and
/// asks each question of the program once; a second batch asks afresh (so it sees a change).
/// Fails on the old code: the per-input call has no snapshot, so a device's name or a vJoy's
/// claim is asked again for every input (the `old` count below is above one), and
/// `item_usages_for` did not exist.
#[test]
fn one_batch_asks_each_question_once_and_matches_per_input() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut old_most = 0;
    let mut checked = 0;
    for run in expected["runs"].as_array().unwrap() {
        let spec = &expected["scenarios"][run["scenario"].as_str().unwrap()];
        let text = repo_file(run["profile"].as_str().unwrap());
        let profile = crate::profile_xml::read(&text).unwrap();
        let items: Vec<&Input> = profile.inputs.iter().collect();

        let old = Counting::new(fake_from(spec, &expected["key_names"]));
        let alone: Vec<Vec<Ref>> = items
            .iter()
            .map(|i| item_usages_alone(&profile, &old, i))
            .collect();
        old_most = old_most.max(old.most());

        let new = Counting::new(fake_from(spec, &expected["key_names"]));
        let batch = item_usages_for(&profile, &new, &items);
        assert_eq!(batch.len(), alone.len(), "{}", run["profile"]);
        for (b, a) in batch.iter().zip(&alone) {
            let b: Vec<Value> = b.iter().map(|r| r.usage.to_value()).collect();
            let a: Vec<Value> = a.iter().map(|r| r.usage.to_value()).collect();
            assert_eq!(b, a, "{}", run["profile"]);
            checked += b.len();
        }
        // plugged / file questions are not cached by the snapshot (they are asked per
        // action); every other question is asked once.
        let repeated: Vec<_> = new
            .asked
            .borrow()
            .iter()
            .filter(|(q, n)| **n > 1 && !q.starts_with("plugged") && !q.starts_with("file"))
            .map(|(q, n)| format!("{q} x{n}"))
            .collect();
        assert!(repeated.is_empty(), "{}: {repeated:?}", run["profile"]);

        // A second batch asks again: the snapshot is gone, so a change shows.
        let before = new.asked.borrow().len();
        item_usages_for(&profile, &new, &items);
        if before > 0 {
            assert!(new.most() >= 2, "the second batch asked nothing afresh");
        }
    }
    assert!(checked > 600, "{checked} rows");
    assert!(
        old_most > 1,
        "the per-input path asks a question more than once"
    );
}

/// The slice of a profile `slice_for_uses` hands out gives the same rows as the whole profile
/// for the inputs it was cut for, and holds fewer inputs and library actions than the whole.
/// Fails on the old code: there was no slice (the app copied the whole document per read).
#[test]
fn a_slice_for_one_device_reads_the_same_uses_as_the_whole_profile() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    let mut smaller = false;
    let mut rows = 0;
    for run in expected["runs"].as_array().unwrap() {
        let spec = &expected["scenarios"][run["scenario"].as_str().unwrap()];
        let fake = fake_from(spec, &expected["key_names"]);
        let text = repo_file(run["profile"].as_str().unwrap());
        let profile = crate::profile_xml::read(&text).unwrap();
        let devices: BTreeSet<String> =
            profile.inputs.iter().map(|i| i.device_id.clone()).collect();
        for device in devices {
            let keep = |i: &Input| i.device_id == device;
            let slice = slice_for_uses(&profile, &keep);
            let whole_items: Vec<&Input> = profile.inputs.iter().filter(|i| keep(i)).collect();
            let slice_items: Vec<&Input> = slice.inputs.iter().collect();
            let want = item_usages_for(&profile, &fake, &whole_items);
            let got = item_usages_for(&slice, &fake, &slice_items);
            assert_eq!(got.len(), want.len(), "{}: {device}", run["profile"]);
            for (g, w) in got.iter().zip(&want) {
                let g: Vec<Value> = g.iter().map(|r| r.usage.to_value()).collect();
                let w: Vec<Value> = w.iter().map(|r| r.usage.to_value()).collect();
                assert_eq!(g, w, "{}: {device}", run["profile"]);
                rows += g.len();
            }
            smaller |= slice.inputs.len() < profile.inputs.len()
                || slice.library.len() < profile.library.len();
        }
    }
    assert!(rows > 300, "{rows} rows");
    assert!(smaller, "the slice leaves something out");
}

const LOOPED: &str = "<profile version=\"17\"><inputs>\
    <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
    <binding id=\"s\"><behavior>button</behavior><connect id=\"k1\" to=\"t\"/></binding></input></inputs><library>\
    <action id=\"t\" type=\"tempo\"><connect id=\"k2\" point=\"short\" to=\"d\"/><connect id=\"k3\" point=\"long\" to=\"d\"/></action>\
    <action id=\"d\" type=\"smart-toggle\"><connect id=\"k4\" point=\"out\" to=\"t\"/><connect id=\"k5\" point=\"out\" to=\"m\"/></action>\
    <action id=\"m\" type=\"map-to-keyboard\"/></library>\
    <modes><mode>Default</mode></modes></profile>";

/// 16 S27, 06 S200: Search's binding text and the uses of a looped file finish and count each box
/// once (Tempo and Smart Toggle loop, and the Tempo has two connections into one box). Fails on the
/// old code: `leaf_actions` had no seen-set, and the layout is the old one.
#[test]
fn a_looped_file_gives_its_text_and_uses_with_each_box_once() {
    let profile = crate::profile_xml::read(LOOPED).unwrap();
    let uses = iter_usages(&profile, &Fake::default());
    let acts: Vec<&str> = uses
        .iter()
        .filter(|r| r.usage.role == "uses-action")
        .map(|r| r.usage.action_tag.as_str())
        .collect();
    assert_eq!(acts, ["tempo", "smart-toggle", "map-to-keyboard"]);
    let reads = uses.iter().find(|r| r.usage.role == "reads-input").unwrap();
    assert_eq!(reads.usage.text, "Map to Keyboard: Keyboard");
    let boxes: Vec<&str> = reached_boxes(&profile, "s")
        .iter()
        .filter_map(|b| b.attribute("id"))
        .collect();
    assert_eq!(boxes, ["t", "d", "m"]);
    // The route a press takes to the keyboard box: through the Tempo and the Smart Toggle.
    let last = uses
        .iter()
        .rfind(|r| r.usage.role == "uses-action")
        .unwrap();
    assert_eq!(
        last.usage.path,
        ["Tempo", "Smart Toggle", "Map to Keyboard"]
    );
}

/// Every kind the binding text steps through is a registered kind: a renamed or removed kind
/// would otherwise leave a dead name in the list.
#[test]
fn every_routing_kind_is_a_registered_kind() {
    for tag in WRAPPERS {
        assert!(crate::action_registry::get(tag).is_some(), "{tag}");
    }
}

/// The binding text names the boxes that act and not the ones that only route: a Tempo whose short
/// goes to a Map to Keyboard reads as the Map to Keyboard alone.
#[test]
fn the_binding_text_leaves_out_the_routing_boxes() {
    let text = "<profile version=\"17\"><inputs>\
        <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
        <binding id=\"s\"><behavior>button</behavior><connect id=\"k1\" to=\"t\"/></binding></input></inputs><library>\
        <action id=\"t\" type=\"tempo\"><connect id=\"k2\" point=\"short\" to=\"m\"/></action>\
        <action id=\"m\" type=\"map-to-keyboard\"/></library>\
        <modes><mode>Default</mode></modes></profile>";
    let profile = crate::profile_xml::read(text).unwrap();
    let uses = iter_usages(&profile, &Fake::default());
    let reads = uses.iter().find(|r| r.usage.role == "reads-input").unwrap();
    assert_eq!(reads.usage.text, "Map to Keyboard: Keyboard");
    let mut out = Vec::new();
    collect_leaves(
        &Fake::default(),
        &FlowGraph::of(&profile),
        &profile,
        &["s"],
        &mut out,
    );
    assert_eq!(out.len(), 1, "{out:?}");
}
