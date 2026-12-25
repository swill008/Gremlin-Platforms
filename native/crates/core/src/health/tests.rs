// SPDX-License-Identifier: GPL-3.0-only

//! Health tests. The first group covers the four rules over
//! rows, the counts); the second runs `test/golden_files/profile/actions_all.xml` through
//! the row builder and compares every row's findings, the texts and `broken_count` with
//! what the old program computed (saved answers, kept by hand, in
//! `testdata/expected.json`).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Map, Value};

use super::*;
use crate::event::{InputType, UUID_LOGICAL_DEVICE, UUID_VIRTUAL};
use crate::wiring::LogicalControl;

const GUID: &str = "{4DCB3090-97EC-11EB-8003-444553540000}";
const GONE: &str = "{11111111-2222-3333-4444-555555555555}";

// ---- A fake of what the program knows now --------------------------------------------------

/// A vJoy as the fake knows it: listed, its claim, the driver's ids by bucket.
type VjoyFake = (bool, Claim, BTreeMap<&'static str, BTreeSet<u32>>);

#[derive(Default)]
pub(in crate::health) struct Fake {
    unplugged: HashSet<String>,
    vjoy: BTreeMap<u32, VjoyFake>,
    xbox_count: u32,
    xbox_available: bool,
    /// Xbox Setup's Xbox output switch is off.
    xbox_output_off: bool,
    osc_targets: Vec<String>,
    osc_enabled: bool,
    osc_inputs: Vec<crate::osc_rows::OscInput>,
    controls: Vec<LogicalControl>,
    key_names: BTreeMap<String, String>,
    /// The one naming rule's live answers (alias, connected, module), by guid key.
    names: BTreeMap<String, String>,
    /// The open profile's stored names, by guid key (the rule's step after `held`).
    open_stored: BTreeMap<String, String>,
}

impl Facts for Fake {
    fn plugged(&self, guid: &str, _name: &str) -> bool {
        !self.unplugged.contains(&guid_key(guid))
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        let key = guid_key(guid);
        match self.names.get(&key) {
            Some(live) if !live.is_empty() => live.clone(),
            _ if !held.is_empty() => held.to_owned(),
            _ => self.open_stored.get(&key).cloned().unwrap_or_default(),
        }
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
    fn xbox_output_on(&self) -> bool {
        !self.xbox_output_off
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

pub(in crate::health) fn fake_from(spec: &Value) -> Fake {
    let mut fake = Fake {
        xbox_count: u32::try_from(spec["xbox"]["count"].as_u64().unwrap()).unwrap(),
        xbox_available: spec["xbox"]["available"].as_bool().unwrap(),
        osc_enabled: spec["osc"]["enabled"].as_bool().unwrap(),
        osc_targets: spec["osc"]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap().to_owned())
            .collect(),
        osc_inputs: crate::osc_rows::load_inputs(&spec["osc"]["inputs"]).rows,
        unplugged: spec["unplugged"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| guid_key(g.as_str().unwrap()))
            .collect(),
        key_names: spec["key_names"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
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
            [("axes", "axes"), ("buttons", "buttons"), ("hats", "hats")]
                .iter()
                .map(|(k, n)| (*k, numbers(&v["driver"][*n])))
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

// ---- Rows by hand --------------------------------------------------

fn row(input_id: i64) -> Row {
    let target = Target::Vjoy(1, "button".to_owned(), input_id);
    Row {
        source: "open".to_owned(),
        source_name: "Hornet".to_owned(),
        source_path: "C:/p/Hornet.xml".to_owned(),
        device_guid: GUID.to_owned(),
        device_name: "Stick".to_owned(),
        mode: "Default".to_owned(),
        input_type: "button".to_owned(),
        input_id: input_id.to_string(),
        binding_index: 0,
        action_tag: "map-to-vjoy".to_owned(),
        path: vec!["Map to vJoy".to_owned()],
        inherited_from: String::new(),
        targets: vec![display(&target, &Fake::default(), &Profile::default())],
        target_keys: vec![target.clone()],
        references: vec![Reference::sends(target)],
        unlinked: None,
    }
}

fn row_to(input_id: i64, control: i64) -> Row {
    let target = Target::Vjoy(1, "button".to_owned(), control);
    Row {
        targets: vec![display(&target, &Fake::default(), &Profile::default())],
        target_keys: vec![target.clone()],
        references: vec![Reference::sends(target)],
        ..row(input_id)
    }
}

fn gone_facts() -> Fake {
    Fake {
        unplugged: [guid_key(GONE)].into_iter().collect(),
        ..Fake::default()
    }
}

fn checks(rows: &[Row], found: &[RowFindings], index: usize) -> Vec<&'static str> {
    let _ = rows;
    found
        .iter()
        .find(|f| f.index == index)
        .map(|f| f.findings.iter().map(|x| x.check).collect())
        .unwrap_or_default()
}

/// Tables cover every check
#[test]
fn tables_cover_every_check() {
    for check in CHECKS {
        assert!(
            !label(check).is_empty() && !fix(check).is_empty(),
            "{check}"
        );
    }
    assert_eq!(label("notFound"), "Binding output not found");
    // The loop check follows the five row checks (01 S197, S269); the box checks come last
    // (16 S5, 04 S46, 04 S111).
    assert_eq!(CHECKS.len(), 10);
    assert_eq!(CHECKS[5], "loop");
}

/// Not found takes the reference reason
#[test]
fn not_found_takes_the_reference_reason() {
    let why = "vJoy 9 isn't set up.";
    let mut gone = row(1);
    gone.references = vec![Reference {
        why: why.to_owned(),
        ..Reference::sends(Target::Vjoy(9, "button".to_owned(), 1))
    }];
    let mut flagged = row(2);
    flagged.references = vec![Reference {
        not_found: true,
        ..Reference::sends(Target::Vjoy(9, "button".to_owned(), 2))
    }];
    let rows = [gone, flagged, row(3)];
    let found = compute(&rows, &gone_facts());
    let first = &found.iter().find(|f| f.index == 0).unwrap().findings;
    assert_eq!(
        first,
        &[Finding {
            check: "notFound",
            why: why.to_owned(),
            fix: fix("notFound")
        }]
    );
    assert!(first[0].fix.contains("Tools › Drivers"));
    assert_eq!(checks(&rows, &found, 1), ["notFound"]);
    assert!(!found.iter().find(|f| f.index == 1).unwrap().findings[0]
        .why
        .is_empty());
    assert!(checks(&rows, &found, 2).is_empty());
}

/// Used twice same output same mode same source
#[test]
fn used_twice_same_output_same_mode_same_source() {
    let a = row_to(1, 5);
    let b = row_to(2, 5);
    let other_mode = Row {
        mode: "Taxi".to_owned(),
        ..row_to(3, 5)
    };
    let other_file = Row {
        source_path: "C:/p/Viper.xml".to_owned(),
        ..row_to(4, 5)
    };
    // The same input twice (two actions of one binding) is not two inputs.
    let same_a = row_to(6, 7);
    let same_b = Row {
        path: vec!["Other".to_owned()],
        ..row_to(6, 7)
    };
    let rows = [a, b, other_mode, other_file, same_a, same_b];
    let found = compute(&rows, &Fake::default());
    assert_eq!(checks(&rows, &found, 0), ["usedTwice"]);
    assert_eq!(checks(&rows, &found, 1), ["usedTwice"]);
    assert!(found[0].findings[0]
        .why
        .contains("2 inputs send to vJoy 1 Button 5"));
    assert_eq!(
        found[0].findings[0].why,
        "2 inputs send to vJoy 1 Button 5 in the Default mode."
    );
    for i in 2..6 {
        assert!(checks(&rows, &found, i).is_empty(), "row {i}");
    }
}

/// No bindings and not plugged
#[test]
fn no_bindings_and_not_plugged() {
    let empty = Row {
        action_tag: String::new(),
        references: Vec::new(),
        ..row(1)
    };
    let unplugged = Row {
        device_guid: GONE.to_owned(),
        device_name: "Throttle".to_owned(),
        ..row(2)
    };
    let library = Row {
        device_guid: GONE.to_owned(),
        source: "library".to_owned(),
        ..row(3)
    };
    let rows = [empty, unplugged, library];
    let found = compute(&rows, &gone_facts());
    assert_eq!(checks(&rows, &found, 0), ["noBindings"]);
    assert_eq!(checks(&rows, &found, 1), ["notPlugged"]);
    assert_eq!(found[1].findings[0].why, "Throttle isn't plugged in.");
    assert!(checks(&rows, &found, 2).is_empty());
}

/// Findings are in check order
#[test]
fn findings_are_in_check_order() {
    let target = Target::Vjoy(9, "button".to_owned(), 1);
    let mut first = Row {
        device_guid: GONE.to_owned(),
        targets: vec![display(&target, &Fake::default(), &Profile::default())],
        target_keys: vec![target.clone()],
        ..row(1)
    };
    first.references = vec![Reference {
        why: "gone".to_owned(),
        ..Reference::sends(target.clone())
    }];
    let twin = Row {
        references: vec![Reference::sends(target)],
        ..Row {
            input_id: "2".to_owned(),
            ..first.clone()
        }
    };
    let rows = [twin, first];
    let found = compute(&rows, &gone_facts());
    assert_eq!(
        checks(&rows, &found, 1),
        ["notFound", "usedTwice", "notPlugged"]
    );
}

/// Counts broken count and findings
#[test]
fn counts_and_broken_count() {
    let gone = Reference {
        why: "gone".to_owned(),
        ..Reference::sends(Target::Vjoy(9, "button".to_owned(), 1))
    };
    let mut r1 = row(1);
    r1.references = vec![gone.clone()];
    r1.target_keys = vec![gone.target.clone()];
    r1.targets = vec![display(&gone.target, &Fake::default(), &Profile::default())];
    let mut r2 = r1.clone();
    r2.source = "profile".to_owned();
    r2.input_id = "2".to_owned();
    let r3 = Row {
        action_tag: String::new(),
        references: Vec::new(),
        target_keys: Vec::new(),
        targets: Vec::new(),
        ..row(3)
    };
    let rows = [r1, r2, r3, row(4)];
    let found = compute(&rows, &Fake::default());
    let total = counts(&rows, &found);
    assert_eq!(total["notFound"], 2);
    assert_eq!(total["usedTwice"], 0);
    assert_eq!(total["noBindings"], 1);
    assert_eq!(total["notPlugged"], 0);
    assert_eq!(broken_count(&rows), 1, "the open profile only");
    assert_eq!(checks(&rows, &found, 3), Vec::<&str>::new());
}

/// 01 S208: a program that waits to be linked is its own check, with the words of the
/// picture; it is no fault: not in the toolbar's number, and no other check sees it.
#[test]
fn a_program_waiting_to_be_linked_is_its_own_check() {
    let waiting = Unlinked {
        kind: "program",
        path: "<user>\\tools\\hello.exe".to_owned(),
        arguments: "--quiet --demo".to_owned(),
    };
    let linked = Row {
        action_tag: "run-command".to_owned(),
        input_id: "20".to_owned(),
        references: Vec::new(),
        target_keys: Vec::new(),
        targets: Vec::new(),
        unlinked: Some(waiting.clone()),
        ..row(20)
    };
    let rows = [linked, row(4)];
    let found = compute(&rows, &Fake::default());
    assert_eq!(checks(&rows, &found, 0), ["notLinked"]);
    assert_eq!(
        found[0].findings[0].why,
        "Button 20 starts a program that came with a device file. It isn't linked to a program on this PC, so the button does nothing."
    );
    assert_eq!(found[0].findings[0].fix, "You don't have to link it.");
    assert_eq!(counts(&rows, &found)["notLinked"], 1);
    assert_eq!(broken_count(&rows), 0);
    assert_eq!(
        link_detail(&waiting),
        "<user>\\tools\\hello.exe --quiet --demo"
    );
    assert_eq!(label("notLinked"), "Not linked");
}

#[test]
fn rows_of_marks_a_run_command_and_a_load_profile_that_wait_for_a_link() {
    let text = "<profile version=\"17\"><inputs>\
        <input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>20</input-id>\
        <binding id=\"r\"><behavior>button</behavior><connect id=\"c1\" to=\"a\"/></binding></input></inputs><library>\
        <action id=\"a\" type=\"run-command\"><property type=\"string\"><name>executable</name><value>&lt;unlinked&gt;C:\\t\\hello.exe</value></property>\
        <property type=\"string\"><name>arguments</name><value>--quiet</value></property></action></library>\
        <modes><mode>Default</mode></modes></profile>";
    let profile = crate::profile_xml::read(text).unwrap();
    let rows = rows_of(&profile, "open", "p", "", &Fake::default());
    let link = rows[0].unlinked.clone().expect("waits for a link");
    assert_eq!(link.kind, "program");
    assert_eq!(link.arguments, "--quiet");
    assert!(rows[0].references.is_empty(), "no missing-file reference");
}

#[test]
fn ranges_read_as_runs() {
    assert_eq!(ranges(&[1, 2, 3, 25, 30, 31, 32]), "1–3, 25, 30–32");
    assert_eq!(ranges(&[]), "");
}

// ---- Texts against the old program ----------------------------------------------------------------

/// the old output module's cant send words and the other cant_send texts, as the old program words
/// them for the case in each line.
#[test]
fn the_cant_send_texts() {
    let mut fake = Fake::default();
    let claim = Claim::read(
        serde_json::json!({"claim": {"buttons": [1, 2, 3], "axes": [1], "hats": [], "friendly": {"button:2": "Fire"}}})
            .as_object()
            .unwrap(),
    );
    let driver = [
        ("axes", BTreeSet::from([1, 2])),
        ("buttons", (1..=5).collect()),
        ("hats", BTreeSet::from([1])),
    ]
    .into_iter()
    .collect();
    fake.vjoy.insert(1, (true, claim, driver));
    assert_eq!(vjoy_cant_send(&fake, 1, Kind::Button, 3), None);
    assert_eq!(
        vjoy_cant_send(&fake, 1, Kind::Button, 4).as_deref(),
        Some("vJoy 1's Button 4 is not Found (vJoy 1 has Buttons 1–3).")
    );
    assert_eq!(
        vjoy_cant_send(&fake, 1, Kind::Hat, 1).as_deref(),
        Some("vJoy 1's Hat 1 is not Found (vJoy 1 has no Hats).")
    );
    assert_eq!(
        vjoy_cant_send(&fake, 1, Kind::Axis, 2).as_deref(),
        Some("vJoy 1's Y Axis is not Found (vJoy 1 has Axes 1).")
    );
    assert_eq!(
        vjoy_cant_send(&fake, 7, Kind::Button, 1).as_deref(),
        Some("vJoy 7 is not Found.")
    );
    fake.xbox_count = 1;
    assert_eq!(
        xbox_cant_send(&fake, 2).as_deref(),
        Some("Xbox 360 2 is off in Xbox Setup (pad 1 on).")
    );
    fake.xbox_count = 3;
    assert_eq!(
        xbox_cant_send(&fake, 4).as_deref(),
        Some("Xbox 360 4 is off in Xbox Setup (pads 1-3 on).")
    );
    assert_eq!(
        xbox_cant_send(&fake, 1).as_deref(),
        Some("Xbox 360 Controller is not Found.")
    );
    assert_eq!(
        osc_cant_send(&fake, "x", "Mixer").as_deref(),
        Some("OSC target Mixer is not Found.")
    );
    assert_eq!(
        osc_cant_send(&fake, "x", "").as_deref(),
        Some("OSC target x is not Found.")
    );
    assert_eq!(
        osc_cant_send(&fake, "reply", "").as_deref(),
        Some("OSC output is Off.")
    );
}

// 05, 03 S161: while Xbox output is off every Map to Xbox says "Xbox output is Off.", before
// the count check, and counts as Binding output not found, as OSC off does. Fails on old
// code: the switch wasn't asked, so pad 1 could be sent to and pad 3 said "off in Xbox Setup".
#[test]
fn a_map_to_xbox_says_xbox_output_is_off() {
    let mut fake = Fake {
        xbox_count: 2,
        xbox_available: true,
        ..Fake::default()
    };
    assert_eq!(xbox_cant_send(&fake, 1), None);
    fake.xbox_output_off = true;
    for pad in [1, 2, 3] {
        assert_eq!(
            xbox_cant_send(&fake, pad).as_deref(),
            Some("Xbox output is Off."),
            "pad {pad}"
        );
    }
    // Pad 1 (no xbox-device-id).
    let action =
        crate::profile_xml::parse_element(r#"<action id="x" type="map-to-xbox"/>"#).unwrap();
    let references = declared(&action, &fake, None);
    assert_eq!(references.len(), 1);
    assert!(references[0].missing());
    assert_eq!(references[0].why, "Xbox output is Off.");
    let mut sends = row(1);
    sends.action_tag = "map-to-xbox".to_owned();
    sends.target_keys = vec![references[0].target.clone()];
    sends.references = references;
    let rows = [sends];
    let found = compute(&rows, &fake);
    assert_eq!(checks(&rows, &found, 0), ["notFound"]);
    assert_eq!(found[0].findings[0].why, "Xbox output is Off.");
    assert_eq!(counts(&rows, &found)["notFound"], 1);
}

// ---- The real profile against the old program ----------------------------------------------------

pub(in crate::health) const PROFILE: &str =
    include_str!("../../../../../test/golden_files/profile/actions_all.xml");
pub(in crate::health) const MACRO_OSC_PROFILE: &str = include_str!("testdata/macro_osc.xml");
pub(in crate::health) const EXPECTED: &str = include_str!("testdata/expected.json");

/// Every row of `actions_all.xml` (actions, macro steps, conditions, inherited copies) in
/// three situations: its findings and texts, and the Health count, are what the old program
/// computes (the old compute module over `search_index.profile_rows`). The converted file has
/// one more row in each mode, the Map to Mouse the converter copied for its second place (16
/// S307), given by this program (U1 a); every other row is the old program's.
#[test]
fn rows_findings_and_count_match_the_saved_answers() {
    let expected: Value = serde_json::from_str(EXPECTED).unwrap();
    for (name, scenario) in expected.as_object().unwrap() {
        let fake = fake_from(&scenario["spec"]);
        let (text, stem) = match scenario["spec"]["profile"].as_str() {
            Some("macro_osc.xml") => (MACRO_OSC_PROFILE, "macro_osc"),
            None => (PROFILE, "actions_all"),
            Some(other) => panic!("{name}: unknown profile {other}"),
        };
        let profile = crate::profile_xml::read(text.trim_start_matches('\u{feff}')).unwrap();
        let rows = rows_of(&profile, "open", stem, "", &fake);
        let found = compute(&rows, &fake);
        let want = scenario["rows"].as_array().unwrap();
        // Compare by the identity of the row, in order.
        assert_eq!(rows.len(), want.len(), "{name}: row count");
        for (i, (row, want)) in rows.iter().zip(want).enumerate() {
            let at = format!(
                "{name} row {i} ({} {} {})",
                row.action_tag, row.input_type, row.input_id
            );
            assert_eq!(row.action_tag, want["action_tag"].as_str().unwrap(), "{at}");
            assert_eq!(row.mode, want["mode"].as_str().unwrap(), "{at}");
            assert_eq!(
                row.inherited_from,
                want["inherited_from"].as_str().unwrap(),
                "{at}"
            );
            assert_eq!(row.input_id, want["input_id"].as_str().unwrap(), "{at}");
            let ours: Vec<(String, String)> = found
                .iter()
                .find(|f| f.index == i)
                .map(|f| {
                    f.findings
                        .iter()
                        .map(|x| (x.check.to_owned(), x.why.clone()))
                        .collect()
                })
                .unwrap_or_default();
            let theirs: Vec<(String, String)> = want["findings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| {
                    (
                        f[0].as_str().unwrap().to_owned(),
                        f[1].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            assert_eq!(ours, theirs, "{at}");
        }
        assert_eq!(
            broken_count(&rows),
            usize::try_from(scenario["broken_count"].as_u64().unwrap()).unwrap(),
            "{name}: broken_count"
        );
    }
}

// ---- one naming rule (02 S151, gap NAMES-ONE-PATH) ---------------------------------------

/// A target's text names its device by the rule's answer, built-ins by their own names.
/// Old code: a device the facts did not name showed its undashed guid key; now the
/// rule's last step, "Unnamed device" (D-GG5-ANSWERS).
#[test]
fn a_target_names_its_device_by_the_one_rule() {
    let key = guid_key(GONE);
    let target = Target::Input(key.clone(), "button".to_owned(), "3".to_owned());
    let bare = Fake::default();
    assert_eq!(
        display(&target, &bare, &Profile::default()),
        "Unnamed device Button 3"
    );
    let mut named = Fake::default();
    named.names.insert(key, "Left Throttle".to_owned());
    assert_eq!(
        display(&target, &named, &Profile::default()),
        "Left Throttle Button 3"
    );
    let logical = Target::Input(
        guid_key(UUID_LOGICAL_DEVICE),
        "button".to_owned(),
        "1".to_owned(),
    );
    assert_eq!(
        display(&logical, &named, &Profile::default()),
        "Logical Device Button 1"
    );
}

/// A row's device name is the rule's answer alone: the profile's stored name is a step
/// inside the rule (facts, given as `held`), not a second path here. Old code: an empty
/// name read "This device isn't plugged in." (now "Unnamed device", so the text never says "This
/// device").
#[test]
fn a_row_takes_its_device_name_from_the_one_rule_only() {
    let mut profile =
        crate::profile_xml::read(MACRO_OSC_PROFILE.trim_start_matches('\u{feff}')).unwrap();
    profile.devices.clear();
    let mut fake = Fake::default();
    let rows = rows_of(&profile, "open", "macro_osc", "", &fake);
    let first = rows.first().expect("a row");
    assert_eq!(first.device_name, crate::modules::UNNAMED_DEVICE);
    fake.names
        .insert(guid_key(&first.device_guid), "The User's Name".to_owned());
    let rows = rows_of(&profile, "open", "macro_osc", "", &fake);
    assert_eq!(rows[0].device_name, "The User's Name");
    fake.unplugged.insert(guid_key(&rows[0].device_guid));
    let found = compute(&rows, &fake);
    assert!(found
        .iter()
        .flat_map(|f| &f.findings)
        .filter(|f| f.check == "notPlugged")
        .all(|f| f.why == "The User's Name isn't plugged in."));
}

/// 10a: the rule's stored-name step reads the profile that HOLDS the binding first, then
/// the open profile's. A closed profile's rows name its device as that profile stored it
/// ("Stick"), not as the open profile did. Old code: `references::device_name` and
/// `Facts::device_name` had no holding profile, so the facts could only answer the open
/// profile's stored name ("Open Name").
#[test]
fn a_closed_profiles_stored_name_wins_over_the_open_profiles() {
    let profile =
        crate::profile_xml::read(MACRO_OSC_PROFILE.trim_start_matches('\u{feff}')).unwrap();
    let stored = &profile.devices[0];
    assert_eq!(stored.device_name, "Stick");
    let key = guid_key(&stored.device_id);
    let mut fake = Fake::default();
    fake.open_stored.insert(key.clone(), "Open Name".to_owned());
    let rows = rows_of(&profile, "library", "macro_osc", "", &fake);
    let row = rows
        .iter()
        .find(|r| guid_key(&r.device_guid) == key)
        .expect("a row of the stored device");
    assert_eq!(row.device_name, "Stick");
    // Any guid form finds the holding profile's entry; no holding profile: the open one's.
    let upper = format!("{{{}}}", stored.device_id.to_uppercase());
    assert_eq!(
        crate::references::device_name(&fake, &upper, Some(&profile)),
        "Stick"
    );
    assert_eq!(
        crate::references::device_name(&fake, &stored.device_id, None),
        "Open Name"
    );
    // A user's name (a live step) still comes before any stored name.
    fake.names.insert(key, "Left Throttle".to_owned());
    assert_eq!(
        crate::references::device_name(&fake, &stored.device_id, Some(&profile)),
        "Left Throttle"
    );
}

/// 11a: "Virtual button" is a built-in name next to Keyboard, OSC and Logical Device, in
/// any guid form, before the facts are asked. Old code: no `builtin_name`, and
/// `references::device_name` named the virtual button by the facts (here "Wrong"), or by
/// its id.
#[test]
fn built_in_inputs_are_named_by_the_one_list() {
    let mut fake = Fake::default();
    fake.names
        .insert(guid_key(UUID_VIRTUAL), "Wrong".to_owned());
    for (guid, name) in [
        (crate::event::UUID_KEYBOARD, "Keyboard"),
        (UUID_VIRTUAL, "Virtual button"),
        (crate::modules::UUID_OSC, "OSC"),
        (UUID_LOGICAL_DEVICE, "Logical Device"),
    ] {
        assert_eq!(crate::references::builtin_name(guid), Some(name));
        let braced = format!("{{{}}}", guid.to_uppercase());
        assert_eq!(crate::references::builtin_name(&braced), Some(name));
        assert_eq!(crate::references::device_name(&fake, guid, None), name);
    }
    assert_eq!(crate::references::builtin_name(GONE), None);
}
