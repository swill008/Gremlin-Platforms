// SPDX-License-Identifier: GPL-3.0-only

//! Small made-up device files: what one holds in words, and what differs between two. The two
//! sides of a comparison have other ids, another key order and another number spelling, so a
//! row always comes from the change the test makes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use super::*;
use crate::device_pack::NoWorld;
use crate::device_zip::tests::{profile, Env, BRACED, LEFT};
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;
use crate::usages::tests::{fake_from, Fake};

const LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;
const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// vJoy 1 and 2 with eight buttons, two axes and a hat, and the key 30 called "A".
pub(super) fn facts() -> Fake {
    let vjoy = json!({
        "listed": true,
        "claim": {"buttons": [1, 2, 3, 4, 5, 6, 7, 8], "axes": [1, 2], "hats": [1]},
        "driver": {"buttons": [1, 2, 3, 4, 5, 6, 7, 8], "axes": [1, 2], "hats": [1]},
    });
    let spec = json!({
        "xbox": {"count": 1, "available": true},
        "osc": {"enabled": true, "targets": ["here"], "inputs": []},
        "unplugged": [],
        "device_names": {},
        "vjoy_names": {},
        "vjoy": {"1": vjoy, "2": vjoy},
        "logical": [],
    });
    fake_from(&spec, &json!({"30,False": "A"}))
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    let value = value.replace('&', "&amp;").replace('<', "&lt;");
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// An action: its type and what is in it.
type Act = (&'static str, String);

fn vjoy(device: i64, kind: &str, number: i64) -> Act {
    let inside = prop("int", "vjoy-device-id", &device.to_string())
        + &prop("input_type", "vjoy-input-type", kind)
        + &prop("int", "vjoy-input-id", &number.to_string());
    ("map-to-vjoy", inside)
}

fn curve(curvature: i64) -> Act {
    let inside = prop("string", "shape", "center")
        + &prop("int", "curvature", &curvature.to_string())
        + &prop("int", "output-range", "100");
    ("axis-sensitivity", inside)
}

/// A Precision Condition (05 S157): held, the stick's button 3 picks the curve on the true
/// point. In a binding's acts its next two are its curves, Normal then Precision.
fn precision_condition() -> Act {
    let comparator = prop("string", "comparator-type", "pressed")
        + &prop("bool", "is-pressed", "True")
        + &prop("string", "test", "pressed");
    let button = prop("uuid", "device-guid", OWN)
        + &prop("input_type", "input-type", "button")
        + &prop("int", "input-id", "3");
    let test = prop("string", "condition-type", "joystick")
        + &format!("<comparator>{comparator}</comparator><input>{button}</input>");
    let inside =
        prop("string", "logical-operator", "all") + &format!("<condition>{test}</condition>");
    ("condition", inside)
}

/// Marks an action that connects from the binding's start, a later connection of it, though
/// boxes come before it.
const BESIDE: &str = "<!--beside-->";

fn beside(act: Act) -> Act {
    (act.0, format!("{BESIDE}{}", act.1))
}

fn run(path: &str) -> Act {
    ("run-command", prop("string", "executable", path))
}

fn sound(path: &str) -> Act {
    ("play-sound", prop("string", "filename", path))
}

/// A bound input: mode, kind, number, the actions of its one binding.
#[derive(Clone)]
struct Bind(&'static str, &'static str, i64, Vec<Act>);

/// A configuration to write as a device file.
#[derive(Clone)]
struct Setup {
    module: Value,
    binds: Vec<Bind>,
    tree: Value,
    pictures: Vec<(&'static str, &'static [u8])>,
    sounds: Vec<(&'static str, &'static [u8])>,
}

fn setup() -> Setup {
    Setup {
        module: json!({
            "kind": "control.hardware",
            "device": "Left stick",
            "claim": {
                "buttons": [1, 2, 3],
                "axes": [1],
                "hats": [1],
                "friendly": {"button:1": "Trigger", "button:2": "Pinky"},
            },
            "calibration": {"1": [0, 100, 110, 65535, false]},
            "ui": {"viewPct": 1.5, "print": {"paper": "A4"}},
            "nodes": [
                {"id": "n0", "kind": "draw", "shape": "image", "plane": "background",
                 "src": "pictures/photo.png"},
                {"id": "n1", "kind": "btn", "hwId": 1, "friendly": "Button 1", "label": "",
                 "chipFx": 0.5, "color": "red"},
                {"id": "n2", "kind": "btn", "hwId": 3, "friendly": "Button 3", "chipFx": 0.25},
                {"id": "n3", "kind": "axis", "hwId": 1, "friendly": "Slider", "chipFx": 0.75,
                 "to": "n1"},
            ],
        }),
        binds: vec![
            Bind("Default", "button", 1, vec![vjoy(1, "button", 1)]),
            Bind(
                "Default",
                "button",
                2,
                vec![vjoy(1, "button", 2), run("C:\\Tools\\hello.exe")],
            ),
            Bind("Default", "axis", 1, vec![curve(40), vjoy(1, "axis", 1)]),
            Bind("Landing", "hat", 1, vec![vjoy(2, "hat", 1)]),
        ],
        tree: json!({"Default": "", "Landing": "Default"}),
        pictures: vec![("photo.png", b"the stick")],
        sounds: Vec::new(),
    }
}

/// `value` with its keys the other way round and its whole numbers as floats.
fn respelled(value: &Value) -> Value {
    match value {
        Value::Object(map) => map
            .iter()
            .rev()
            .map(|(key, item)| {
                let item = if key == "calibration" {
                    respelled_numbers(item)
                } else {
                    respelled(item)
                };
                (key.clone(), item)
            })
            .collect::<serde_json::Map<String, Value>>()
            .into(),
        Value::Array(items) => items.iter().map(respelled).collect(),
        other => other.clone(),
    }
}

fn respelled_numbers(value: &Value) -> Value {
    match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, item)| (key.clone(), respelled_numbers(item)))
            .collect::<serde_json::Map<String, Value>>()
            .into(),
        Value::Array(items) => items.iter().map(respelled_numbers).collect(),
        Value::Number(n) => json!(n.as_f64()),
        other => other.clone(),
    }
}

impl Setup {
    /// `bindings/wires.json`, the action ids from `seed` on. A second file (`seed` over 0) has
    /// its actions the other way round and Default without a name.
    fn wires(&self, seed: usize) -> Value {
        let mut next = seed;
        let mut id = || {
            next += 1;
            let text = format!("33333333-3333-4333-8333-{next:012}");
            if seed == 0 {
                text
            } else {
                text.to_uppercase()
            }
        };
        let mut modes: Vec<(String, Vec<String>)> = Vec::new();
        let mut actions: Vec<String> = Vec::new();
        for Bind(mode, kind, number, acts) in &self.binds {
            let start = id();
            // The start's connections, and each box's: a curve passes its value on, so the
            // boxes after it connect from its out point (16 S17), as the update makes them. A
            // Condition's next two acts are its curves, on its false and its true point; the
            // boxes after them connect from both (05 S80a).
            let mut from_start = String::new();
            let mut boxes: Vec<(String, &str, String, String)> = Vec::new();
            // The boxes the next act connects from (none: the start).
            let mut from: Vec<usize> = Vec::new();
            // A Condition's place and its points still without a curve.
            let mut condition: Option<(usize, Vec<&str>)> = None;
            for (tag, inside) in acts {
                let own = id();
                // A box `beside` connects from the start, whatever came before it.
                let (beside, inside) = match inside.strip_prefix(BESIDE) {
                    Some(rest) => (true, rest.to_owned()),
                    None => (false, inside.clone()),
                };
                let inside = if seed == 0 {
                    inside
                } else {
                    inside.replace("<value>40</value>", "<value>+40</value>")
                };
                let link = |n: usize, point: &str| {
                    let cid = if n == 0 {
                        format!("c-{own}")
                    } else {
                        format!("c{n}-{own}")
                    };
                    format!("<connect id=\"{cid}\" point=\"{point}\" to=\"{own}\"/>")
                };
                let slot = condition
                    .as_mut()
                    .and_then(|(at, points)| points.pop().map(|point| (*at, point)));
                match slot {
                    Some((at, point)) => {
                        boxes[at].3.push_str(&link(0, point));
                        from.push(boxes.len());
                    }
                    None if from.is_empty() || beside => {
                        from_start.push_str(&format!("<connect id=\"c-{own}\" to=\"{own}\"/>"));
                    }
                    None => {
                        for (n, at) in from.iter().enumerate() {
                            boxes[*at].3.push_str(&link(n, "out"));
                        }
                    }
                }
                match (slot, *tag) {
                    (Some(_), _) => {
                        if condition
                            .as_ref()
                            .is_some_and(|(_, points)| points.is_empty())
                        {
                            condition = None;
                        }
                    }
                    (None, "condition") => {
                        condition = Some((boxes.len(), vec!["true", "false"]));
                        from.clear();
                    }
                    (None, "axis-sensitivity" | "response-curve") => from = vec![boxes.len()],
                    _ => {}
                }
                boxes.push((own, *tag, inside, String::new()));
            }
            for (own, tag, inside, connects) in boxes {
                actions.push(format!(
                    "<action id=\"{own}\" type=\"{tag}\">{inside}{connects}</action>"
                ));
            }
            let block = format!(
                "<input><device-id>{OWN}</device-id><input-type>{kind}</input-type>\
                 <mode>{mode}</mode><input-id>{number}</input-id><binding id=\"{start}\">\
                 <behavior>{kind}</behavior>{from_start}</binding></input>"
            );
            match modes.iter_mut().find(|(name, _)| name == mode) {
                Some((_, blocks)) => blocks.push(block),
                None => modes.push(((*mode).to_owned(), vec![block])),
            }
        }
        if seed > 0 {
            actions.reverse();
            modes.reverse();
        }
        let modes: Vec<Value> = modes
            .into_iter()
            .map(|(name, inputs)| {
                let name = if seed > 0 && name == DEFAULT {
                    String::new()
                } else {
                    name
                };
                // The stored sentences are the other PC's: never read.
                let lines: Vec<String> = inputs.iter().map(|_| format!("from {seed}")).collect();
                json!({"name": name, "lines": lines, "inputs": inputs})
            })
            .collect();
        json!({"modes": modes, "actions": actions, "tree": self.tree})
    }

    fn module(&self, seed: usize) -> Value {
        if seed == 0 {
            return self.module.clone();
        }
        let text = respelled(&self.module).to_string();
        let mut module: Value = serde_json::from_str(&text.replace("\"n", "\"other-n")).unwrap();
        // "nodes" is a key, not an id.
        let nodes = module.as_object_mut().unwrap().shift_remove("other-nodes");
        if let Some(nodes) = nodes {
            module["nodes"] = nodes;
        }
        module["ui"]["viewPct"] = json!(9);
        module["boundName"] = json!("Other name");
        module
    }

    fn bytes(&self, seed: usize) -> Vec<u8> {
        let mut members: Vec<(String, Vec<u8>)> = vec![
            ("gmap.json".into(), LABEL.into()),
            ("module.json".into(), self.module(seed).to_string().into()),
            (
                "bindings/wires.json".into(),
                self.wires(seed).to_string().into(),
            ),
        ];
        let pictures = self.pictures.iter();
        members.extend(pictures.map(|(name, data)| (format!("pictures/{name}"), data.to_vec())));
        let sounds = self.sounds.iter();
        members.extend(sounds.map(|(name, data)| (format!("sounds/{name}"), data.to_vec())));
        PackMembers { members }.write().unwrap()
    }

    fn read(&self, seed: usize) -> Contents {
        Contents::read(&self.bytes(seed), &facts()).unwrap()
    }
}

/// The rows that differ, as (section, name, left, right, change).
fn differences(left: &Setup, right: &Setup) -> Vec<[String; 5]> {
    let diff = compare(&left.read(0), &right.read(500));
    let mut out = Vec::new();
    for section in &diff.sections {
        for row in section.rows.iter().filter(|r| r.change != "same") {
            out.push([
                section.title.clone(),
                row.name.clone(),
                row.left.clone(),
                row.right.clone(),
                row.change.to_owned(),
            ]);
        }
    }
    out
}

fn expect(left: &Setup, right: &Setup, want: &[[&str; 5]]) {
    let want: Vec<[String; 5]> = want.iter().map(|row| row.map(str::to_owned)).collect();
    assert_eq!(differences(left, right), want);
}

fn ready(_: &Need) -> NeedState {
    NeedState::Ready
}

#[test]
fn a_configuration_says_what_it_holds() {
    let json = setup().read(0).json(&ready);
    assert_eq!(
        json["holds"],
        json!([
            {"label": "Setup (claims, friendly names)", "detail": "2 names"},
            {"label": "Device Map and background image", "detail": "3 controls"},
            {"label": "Calibration", "detail": "1 axis"},
            {"label": "Bindings", "detail": "2 modes \u{b7} 4 actions"},
        ])
    );
    assert_eq!(
        json["sends"],
        json!([{"name": "vJoy 1", "inputs": 3}, {"name": "vJoy 2", "inputs": 1}])
    );
    assert_eq!(
        json["needs"],
        json!([
            {"text": "vJoy 1 and vJoy 2", "state": "ready"},
            {"text": "Program: hello.exe", "state": "ready"},
        ])
    );
    assert_eq!(json["hasMap"], json!(true));
}

#[test]
fn the_bindings_are_in_the_words_of_device_bindings() {
    let json = setup().read(0).json(&ready);
    assert_eq!(
        json["bindings"],
        json!([
            {"mode": "Default", "inputs": 3, "rows": [
                {"input": "Button 1", "friendly": "Trigger", "action": "Map to vJoy",
                 "output": "vJoy 1 \u{b7} Button 1", "more": []},
                {"input": "Button 2", "friendly": "Pinky", "action": "Map to vJoy",
                 "output": "vJoy 1 \u{b7} Button 2",
                 "more": [{"action": "Run Command", "output": "hello.exe"}]},
                {"input": "X Axis", "friendly": "",
                 "action": "Map to vJoy \u{b7} Sensitivity",
                 "output": "vJoy 1 \u{b7} X Axis", "more": []},
            ]},
            {"mode": "Landing", "inputs": 1, "rows": [
                {"input": "Hat 1", "friendly": "", "action": "Map to vJoy",
                 "output": "vJoy 2 \u{b7} Hat 1", "more": []},
            ]},
        ])
    );
}

#[test]
fn a_program_that_waits_to_be_linked_says_so() {
    let mut one = setup();
    one.binds = vec![Bind(
        "Default",
        "button",
        1,
        vec![run("<unlinked>C:\\x\\a.exe")],
    )];
    let read = one.read(0);
    let json = read.json(&|need| need_state(need, &facts(), &NoWorld));
    let row = &json["bindings"][0]["rows"][0];
    assert_eq!(row["output"], json!("a.exe \u{b7} not linked"));
    assert_eq!(
        json["needs"],
        json!([{"text": "Program: a.exe", "state": "unlinked"}])
    );
}

#[test]
fn what_it_needs_is_looked_up_on_this_pc() {
    let state = |need: Need| need_state(&need, &facts(), &NoWorld);
    let target = |id: &str, brought| Need::OscTarget {
        id: id.to_owned(),
        name: String::new(),
        brought,
    };
    assert_eq!(state(Need::Vjoy(1)), NeedState::Ready);
    assert_eq!(state(Need::Xbox(1)), NeedState::Ready);
    assert_eq!(state(Need::Xbox(2)), NeedState::Missing);
    assert_eq!(state(Need::Program("notepad.exe".into())), NeedState::Ready);
    // The fake has no file.
    assert_eq!(
        state(Need::Program("C:\\a\\b.exe".into())),
        NeedState::Missing
    );
    assert_eq!(
        state(Need::Profile("<unlinked>C:\\a.xml".into())),
        NeedState::Unlinked
    );
    assert_eq!(state(Need::Sound("C:\\a.wav".into())), NeedState::Missing);
    assert_eq!(state(target("here", false)), NeedState::Ready);
    assert_eq!(state(target("gone", true)), NeedState::Ready);
    assert_eq!(state(target("gone", false)), NeedState::Missing);
    let logical = Need::Logical {
        uid: String::new(),
        kind: "button".into(),
        number: 3,
    };
    assert_eq!(state(logical), NeedState::Missing);
}

use crate::health::Facts;

/// [`facts`] with Xbox output off (03 S161).
struct XboxOff(Fake);

impl Facts for XboxOff {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.0.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.0.vjoy_off(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> crate::modules::Claim {
        self.0.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: crate::modules::Kind) -> BTreeSet<u32> {
        self.0.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.0.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.0.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.0.xbox_available()
    }
    fn xbox_output_on(&self) -> bool {
        false
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.0.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.0.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.0.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.0.file_accessible(path)
    }
    fn logical(&self) -> crate::wiring::LogicalDevice {
        self.0.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.0.key_name(scan_code, extended)
    }
}

impl UsageFacts for XboxOff {}

/// Device Library: "needs Xbox n" isn't met while Xbox output is off (03 S161). Fails on the
/// old code: the check read only the driver and the pad count.
#[test]
fn a_needed_xbox_pad_is_missing_while_xbox_output_is_off() {
    assert_eq!(
        need_state(&Need::Xbox(1), &facts(), &NoWorld),
        NeedState::Ready
    );
    assert_eq!(
        need_state(&Need::Xbox(1), &XboxOff(facts()), &NoWorld),
        NeedState::Missing
    );
}

#[test]
fn a_sound_in_the_file_is_held_not_needed() {
    let mut one = setup();
    let path = "<device>\\sounds\\beep.wav";
    one.binds = vec![Bind("Default", "button", 1, vec![sound(path)])];
    let needs = |one: &Setup| one.read(0).json(&ready)["needs"].clone();
    assert_eq!(
        needs(&one),
        json!([{"text": "Sound: beep.wav", "state": "ready"}])
    );
    one.sounds = vec![("beep.wav", b"beep")];
    assert_eq!(needs(&one), json!([]));
    let json = one.read(0).json(&ready);
    let holds = json["holds"].as_array().unwrap();
    assert_eq!(
        holds.last(),
        Some(&json!({"label": "Sounds", "detail": "1"}))
    );
}

/// Ids, key order, number spelling, the order of the actions and the modes, Default without a
/// name, the stored sentences and how the map was last viewed are no difference (pack.md 5).
#[test]
fn the_same_configuration_in_another_file_is_the_same() {
    let (left, right) = (setup().read(0), setup().read(500));
    let diff = compare(&left, &right);
    let changed: Vec<&DiffRow> = diff
        .sections
        .iter()
        .flat_map(|s| &s.rows)
        .filter(|r| r.change != "same")
        .collect();
    assert_eq!(changed, Vec::<&DiffRow>::new());
    assert_eq!(diff.counts, Counts::default());
    assert_eq!(diff.same, ["Everything is the same."]);
    // The rows that are the same are listed too.
    assert_eq!(diff.sections[0].title, "Bindings \u{b7} Default mode");
    assert_eq!(diff.sections[0].rows.len(), 3);
    // One digest for both.
    let doc = |value: Value| value.as_object().unwrap().clone();
    let own = guid_hex(OWN).unwrap();
    assert_eq!(
        bindings_digest(&doc(setup().wires(0)), &own),
        bindings_digest(&doc(setup().wires(500)), &own)
    );
    assert_eq!(
        module_text(&doc(setup().module(0))),
        module_text(&doc(setup().module(500)))
    );
}

#[test]
fn each_changed_binding_is_one_row() {
    let left = setup();
    let mut right = setup();
    right.binds[0].3 = vec![vjoy(1, "button", 5)];
    right.binds[3].3 = vec![vjoy(1, "hat", 1)];
    right.binds.remove(1);
    right
        .binds
        .push(Bind("Default", "button", 3, vec![run("C:\\x\\b.exe")]));
    expect(
        &left,
        &right,
        &[
            [
                "Bindings \u{b7} Default mode",
                "Button 1 \u{b7} Trigger",
                "vJoy 1 \u{b7} Button 1",
                "vJoy 1 \u{b7} Button 5",
                "changed",
            ],
            [
                "Bindings \u{b7} Default mode",
                "Button 2 \u{b7} Pinky",
                "vJoy 1 \u{b7} Button 2, Run Command \u{b7} hello.exe",
                "\u{2014}",
                "removed",
            ],
            [
                "Bindings \u{b7} Default mode",
                "Button 3",
                "\u{2014}",
                "Run Command \u{b7} b.exe",
                "added",
            ],
            [
                "Bindings \u{b7} Landing mode",
                "Hat 1",
                "vJoy 2 \u{b7} Hat 1",
                "vJoy 1 \u{b7} Hat 1",
                "changed",
            ],
        ],
    );
    let diff = compare(&left.read(0), &right.read(500)).json();
    assert_eq!(
        diff["counts"],
        json!({"bindings": {"changed": 2, "added": 1, "removed": 1},
               "curves": 0, "names": 0, "map": 0, "calibration": 0})
    );
    assert_eq!(
        diff["same"],
        json!(["The sensitivity, setup, Device Map and calibration are the same."])
    );
}

/// A change the words don't show is still a change.
#[test]
fn a_binding_that_differs_inside_says_different() {
    let left = setup();
    let mut right = setup();
    right.binds[0].3[0].1 += &prop("bool", "axis-inverted", "True");
    expect(
        &left,
        &right,
        &[[
            "Bindings \u{b7} Default mode",
            "Button 1 \u{b7} Trigger",
            "vJoy 1 \u{b7} Button 1",
            "vJoy 1 \u{b7} Button 1 (different)",
            "changed",
        ]],
    );
}

#[test]
fn a_changed_curve_is_a_sensitivity_row_only() {
    let left = setup();
    let mut right = setup();
    right.binds[2].3[0] = curve(80);
    expect(
        &left,
        &right,
        &[["Sensitivity", "X Axis", "Gentle", "Very gentle", "changed"]],
    );
    // No curve and a linear one are the same.
    right.binds[2].3.remove(0);
    expect(
        &left,
        &right,
        &[["Sensitivity", "X Axis", "Gentle", "Linear", "changed"]],
    );
    let mut linear = setup();
    linear.binds[2].3[0] = curve(0);
    expect(&linear, &right, &[]);
}

/// A box beside a curve (a later connection of the start) gets the value as it came, so a
/// Linear curve there is not no curve (10 S79, 16 S17): only the curve changes, only its row.
/// Old code: a Linear curve read as no curve in the binding, so the box beside it made a
/// Bindings row too.
#[test]
fn a_curve_set_to_linear_with_a_box_beside_it_is_a_sensitivity_row_only() {
    let with = |curvature: i64| {
        let mut one = setup();
        one.binds[2].3 = vec![
            curve(curvature),
            vjoy(1, "axis", 1),
            beside(run("C:\\Tools\\hello.exe")),
        ];
        one
    };
    let rows = differences(&with(40), &with(0));
    assert_eq!(titles(&rows), ["Sensitivity"], "{rows:?}");
}

/// What a curve passes on is part of the binding, not of the curve (10 S79): a changed output
/// after a curve is a Bindings row, and the curve itself still has no row.
#[test]
fn a_changed_output_after_a_curve_is_a_bindings_row() {
    let left = setup();
    let mut right = setup();
    right.binds[2].3[1] = vjoy(1, "axis", 2);
    let rows = differences(&left, &right);
    assert!(
        rows.iter().any(|row| row[0].starts_with("Bindings")),
        "no Bindings row: {rows:?}"
    );
    assert!(
        rows.iter().all(|row| row[0] != "Sensitivity"),
        "the curve did not change: {rows:?}"
    );
}

/// The section titles of the rows that differ.
fn titles(rows: &[[String; 5]]) -> Vec<&str> {
    rows.iter().map(|row| row[0].as_str()).collect()
}

/// A Precision Condition and both its curves are the Sensitivity row; what the curves send to
/// is the binding's (05 S157, 10 S79). Old code: the Condition was left out of the binding with
/// what follows it, so a changed output after the curves was a Sensitivity row only.
#[test]
fn a_precision_condition_is_the_sensitivity_and_what_follows_it_the_binding() {
    let precise = |precision: Act, output: Act| {
        let mut one = setup();
        one.binds[2].3 = vec![precision_condition(), curve(40), precision, output];
        one
    };
    let left = precise(curve(80), vjoy(1, "axis", 1));
    let changed_curve = differences(&left, &precise(curve(0), vjoy(1, "axis", 1)));
    assert_eq!(titles(&changed_curve), ["Sensitivity"], "{changed_curve:?}");
    // Both curves send to one output: the same binding as one curve sending to it.
    let added = differences(&setup(), &left);
    assert_eq!(titles(&added), ["Sensitivity"], "{added:?}");
    let changed_output = differences(&left, &precise(curve(80), vjoy(1, "axis", 2)));
    assert_eq!(
        titles(&changed_output),
        ["Bindings \u{b7} Default mode"],
        "{changed_output:?}"
    );
}

#[test]
fn names_claims_map_and_calibration_each_have_their_row() {
    let left = setup();
    let change = |edit: &dyn Fn(&mut Value)| {
        let mut right = setup();
        edit(&mut right.module);
        right
    };
    expect(
        &left,
        &change(&|m| m["claim"]["friendly"]["button:2"] = json!("Little finger")),
        &[[
            "Setup",
            "Name of Button 2",
            "Pinky",
            "Little finger",
            "changed",
        ]],
    );
    expect(
        &left,
        &change(&|m| m["claim"]["buttons"] = json!([3, 1])),
        &[[
            "Setup",
            "Selected controls",
            "Button 1, Button 2, Button 3, X Axis and Hat 1",
            "Button 1, Button 3, X Axis and Hat 1",
            "changed",
        ]],
    );
    expect(
        &left,
        &change(&|m| m["nodes"][1]["chipFx"] = json!(0.125)),
        &[["Device Map", "Button 1", "On the map", "Moved", "changed"]],
    );
    expect(
        &left,
        &change(&|m| m["nodes"][3]["friendly"] = json!("Throttle")),
        &[["Device Map", "X Axis", "Slider", "Throttle", "changed"]],
    );
    expect(
        &left,
        &change(&|m| m["nodes"][1]["color"] = json!("blue")),
        &[[
            "Device Map",
            "Button 1",
            "On the map",
            "On the map (different)",
            "changed",
        ]],
    );
    expect(
        &left,
        &change(&|m| {
            m["nodes"].as_array_mut().unwrap().remove(2);
        }),
        &[[
            "Device Map",
            "Button 3",
            "On the map",
            "\u{2014}",
            "removed",
        ]],
    );
    expect(
        &left,
        &change(&|m| m["calibration"]["1"] = json!([0, 100, 110, 65535, true])),
        &[[
            "Calibration",
            "X Axis",
            "0 to 65535",
            "0 to 65535, inverted",
            "changed",
        ]],
    );
    expect(
        &left,
        &change(&|m| m["future"] = json!({"a": 1})),
        &[["Setup", "Other settings", "\u{2014}", "Set", "added"]],
    );
}

/// A picture is compared by its bytes, not by its name.
#[test]
fn a_renamed_picture_is_the_same_and_a_changed_one_is_not() {
    let left = setup();
    let mut right = setup();
    right.module["nodes"][0]["src"] = json!("pictures/photo (2).png");
    right.pictures = vec![("photo (2).png", b"the stick")];
    expect(&left, &right, &[]);
    right.pictures = vec![("photo (2).png", b"another stick")];
    expect(
        &left,
        &right,
        &[[
            "Device Map",
            "Background image",
            "On the map",
            "On the map (different)",
            "changed",
        ]],
    );
}

#[test]
fn a_renamed_sound_is_the_same_and_a_changed_one_is_not() {
    let with = |file: &'static str, data: &'static [u8]| {
        let mut one = setup();
        let path = format!("<device>\\sounds\\{file}");
        one.binds = vec![Bind("Default", "button", 1, vec![sound(&path)])];
        one.sounds = vec![(file, data)];
        one
    };
    expect(&with("a.wav", b"beep"), &with("a (2).wav", b"beep"), &[]);
    expect(
        &with("a.wav", b"beep"),
        &with("a.wav", b"horn"),
        &[[
            "Bindings \u{b7} Default mode",
            "Button 1 \u{b7} Trigger",
            "Play Sound \u{b7} a.wav",
            "Play Sound \u{b7} a.wav (different)",
            "changed",
        ]],
    );
}

/// What the map's labels say: the control and what it does.
fn does(map: &MapDoc) -> Vec<(&str, &str)> {
    let labels = map.labels.iter();
    labels.map(|l| (&*l.input, &*l.output)).collect()
}

/// 10 S79: the map is drawn as it is stored, and what each control does stands beside it.
/// Old code: the words went into the map's own chips, and its circles grew with them.
#[test]
fn the_map_stays_as_stored_and_its_labels_say_what_each_control_does() {
    let mut one = setup();
    one.binds
        .push(Bind("Landing", "button", 1, vec![vjoy(2, "button", 8)]));
    // Nothing in it: the parent mode's binding stays.
    one.binds.push(Bind("Landing", "axis", 1, Vec::new()));
    let read = one.read(0);
    let map = read.map("", "does");
    assert_eq!(map.nodes, one.module["nodes"]);
    assert_eq!(
        does(&map),
        [
            ("Button 1", "vJoy 1 \u{b7} Button 1"),
            ("Button 3", ""),
            ("X Axis", "vJoy 1 \u{b7} X Axis"),
        ]
    );
    let names: Vec<&str> = map.labels.iter().map(|l| &*l.name).collect();
    assert_eq!(names, ["Trigger", "", ""]);
    assert_eq!(
        map.pictures,
        vec![("photo.png".to_owned(), b"the stick".to_vec())]
    );
    assert_eq!(
        does(&read.map("Landing", "does")),
        [
            ("Button 1", "vJoy 2 \u{b7} Button 8"),
            ("Button 3", ""),
            ("X Axis", "vJoy 1 \u{b7} X Axis"),
        ]
    );
    let plain = read.map("Default", "names");
    assert_eq!((plain.nodes, plain.labels), (map.nodes, Vec::new()));
}

/// A label points at the control's hotspot, at the chip when that is hidden or missing, and
/// at its own place in a group; a control that is on the map twice has one label.
#[test]
fn a_label_knows_its_controls_place() {
    let mut one = setup();
    one.module["nodes"] = json!([
        {"id": "a", "kind": "btn", "hwId": 1, "hotFx": 0.125, "hotFy": 0.25, "chipFx": 0.5, "chipFy": 0.5},
        {"id": "b", "kind": "btn", "hwId": 1, "hotFx": 0.75, "hotFy": 0.75},
        {"id": "c", "kind": "btn", "hwId": 2, "hotFx": 0.125, "hotFy": 0.25, "hotHidden": true,
         "chipFx": 0.5, "chipFy": 0.625},
        {"id": "g", "kind": "group", "chipFx": 0.25, "chipFy": 0.5, "members": [
            {"kind": "hat", "hwId": 1},
            {"kind": "btn", "hwId": 3, "ox": 0.125, "oy": 0.25},
        ]},
    ]);
    let map = one.read(0).map("", "does");
    let places: Vec<(&str, f64, f64)> =
        map.labels.iter().map(|l| (&*l.input, l.fx, l.fy)).collect();
    assert_eq!(
        places,
        [
            ("Button 1", 0.125, 0.25),
            ("Button 2", 0.5, 0.625),
            ("Hat 1", 0.25, 0.5),
            ("Button 3", 0.375, 0.75),
        ]
    );
}

/// A box connected to itself (a file from somebody else: a loop without a Wait box) is read
/// once, not followed forever (06 S200).
#[test]
fn a_loop_of_boxes_is_read_once() {
    let mut one = setup();
    let itself = "<connect id=\"loop\" point=\"1\" to=\"33333333-3333-4333-8333-000000000002\"/>";
    one.binds = vec![Bind(
        "Default",
        "button",
        1,
        vec![("chain", itself.to_owned())],
    )];
    assert_eq!(one.read(0).rows.len(), 1);
}

#[test]
fn the_digests_of_a_stick_follow_its_bindings_and_its_module_file() {
    let env = Env::new();
    let (module, bindings) = stick_digests(&env, LEFT, BRACED, Some(&profile()));
    assert!(!module.is_empty() && !bindings.is_empty());
    let load = |text: &str| ProfileModel::load(text, None, &LoadContext::default()).unwrap();
    let text = include_str!("../device_zip/testdata/profile.xml");
    // Another id for the same action.
    let moved = text.replace(
        "80117ee9-6113-4d79-95a9-3e9ff5112d89",
        "80117ee9-6113-4d79-95a9-3e9ff5112d8a",
    );
    assert_ne!(moved, text);
    assert_eq!(
        stick_digests(&env, LEFT, BRACED, Some(&load(&moved))),
        (module.clone(), bindings.clone())
    );
    // Another mode for one input.
    let edited = text.replacen("<mode>Flight</mode>", "<mode>Default</mode>", 1);
    let (same, other) = stick_digests(&env, LEFT, BRACED, Some(&load(&edited)));
    assert_eq!(same, module);
    assert_ne!(other, bindings);
    // No profile, and a module file that can't be read.
    assert_eq!(
        stick_digests(&env, LEFT, BRACED, None),
        (module.clone(), String::new())
    );
    *env.damage.borrow_mut() = Some("not valid JSON".to_owned());
    assert_ne!(stick_digests(&env, LEFT, BRACED, None).0, module);
}

/// 10 LIB-PICTURE-NAME (S82): a picture replaced under the same name changes the stick's
/// module digest, so "edited since saved" sees the changed picture.
#[test]
fn a_picture_replaced_under_the_same_name_changes_the_module_digest() {
    let env = Env::new();
    let (before, _) = stick_digests(&env, LEFT, BRACED, None);
    *env.photo.borrow_mut() = Some(b"another picture".to_vec());
    let (after, _) = stick_digests(&env, LEFT, BRACED, None);
    assert_ne!(after, before);
}

/// Post-C batch 1, F1-F3 on a Library file (a device file's wires read as a profile): two
/// starts with one id (H1's damage, in two modes' input blocks) are both read, the second with
/// a fresh id, so the box the first reaches is still a box a binding reaches; the lead's line
/// goes to the log (the Library has no notice of its own). Old code: both starts kept one id.
#[test]
fn a_library_file_with_two_starts_of_one_id_reads_both() {
    let stick = "11111111-1111-4111-8111-111111111111";
    let start = "aaaaaaaa-0000-4000-8000-000000000001";
    let input = |n: u32| {
        format!(
            "<input><device-id>{stick}</device-id><input-type>button</input-type><mode>Default\
             </mode><input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"c{n}\" to=\"lib-{n}\"/></binding></input>"
        )
    };
    let wires: Doc = serde_json::from_value(serde_json::json!({
        "actions": (31..=32).map(|n| format!("<action id=\"lib-{n}\" type=\"zz\"/>")).collect::<Vec<_>>(),
        "modes": [
            {"name": "Default", "inputs": [input(31)]},
            {"name": "Combat", "inputs": [input(32)]},
        ],
    }))
    .unwrap();
    let bound = bound_inputs(&wires);
    let starts: Vec<&str> = bound
        .profile
        .inputs
        .iter()
        .map(|i| i.bindings[0].id.as_str())
        .collect();
    assert_eq!(starts[0], start);
    assert_ne!(starts[1], start);
    let graph = crate::flow::FlowGraph::of(&bound.profile);
    for n in 31..=32 {
        assert_eq!(
            graph.starts_reaching(&format!("lib-{n}")).len(),
            1,
            "lib-{n}"
        );
    }
    let line = "1 box or connection had the same id as another; it was given a new id and kept: \
                Button 32 (Combat).";
    assert!(crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains(line)));
}
