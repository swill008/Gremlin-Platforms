// SPDX-License-Identifier: GPL-3.0-only

//! The Export fixes of D-XI-FIXES (08 S117-S133) in the `.gmap` build: images, unfinished
//! actions, outputs and OSC rows named by any action, Send OSC targets, key names, a locked
//! module file, the reader's guards. Each test says why the old code fails it.

use std::sync::Arc;

use serde_json::{json, Value};

use super::tests::{Env, BRACED, LEFT};
use super::*;
use crate::profile_model::{ActionRules, LoadContext, ProfileModel};

const STICK: &str = "22222222-3333-4444-5555-666666666666";
const CHILD: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
const SECOND_CHILD: &str = "dddddddd-dddd-dddd-dddd-dddddddddddd";
const THIRD_CHILD: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";

/// A profile with these inputs and library boxes (XML text of each): each input has one binding
/// start (id `5000000n-…`), with one connection (id `c000000n-…`) to the box named, if any.
fn small(inputs: &[(&str, &str, Option<&str>)], library: &[String]) -> ProfileModel {
    let inputs: String = inputs
        .iter()
        .enumerate()
        .map(|(n, (kind, number, first))| {
            let connect = first
                .map(|to| {
                    format!("<connect id=\"c{n:07}-0000-4000-8000-000000000000\" to=\"{to}\"/>")
                })
                .unwrap_or_default();
            format!(
                "<input><device-id>{STICK}</device-id><input-type>{kind}</input-type>\
                 <mode>Default</mode><input-id>{number}</input-id>\
                 <binding id=\"5{n:07}-0000-4000-8000-000000000000\"><behavior>button</behavior>\
                 {connect}</binding></input>"
            )
        })
        .collect();
    let text = format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs>\
         <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
         <library>{}</library><modes><mode>Default</mode></modes><devices/></profile>",
        library.concat()
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap()
}

/// What the wires read outside the profile: every vJoy has a module, one OSC row and one Send
/// OSC target exist.
struct Outside;

impl WireEnv for Outside {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        format!("vJoy {vjoy}")
    }
    fn vjoy_allows(&self, _vjoy: i64, _kind: &str, _number: i64) -> bool {
        true
    }
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved::default()
    }
    fn osc_rows(&self) -> Vec<Value> {
        vec![
            json!({"uid": "osc-row-9", "type": "button", "id": 2, "label": "fire"}),
            json!({"uid": "osc-row-1", "type": "button", "id": 1, "label": "other"}),
        ]
    }
    fn osc_target(&self, id: &str) -> Option<OscTargetInfo> {
        (id == "t-1").then(|| OscTargetInfo {
            id: "t-1".into(),
            name: "Lighting PC".into(),
            host: "192.168.1.5".into(),
            port: 9000,
        })
    }
}

fn members_text(members: &Members, name: &str) -> String {
    let (_, bytes) = members.iter().find(|(n, _)| n == name).unwrap();
    String::from_utf8(bytes.clone()).unwrap()
}

// ---- images (23, 24 of the report: A2-3, A2-4) ----

#[test]
fn an_image_outside_the_devices_folder_is_copied_into_the_file() {
    // Old code left the module's own path in the file and packed nothing: the image was gone
    // on the other PC and Export said "Wrote".
    let env = Env::new();
    *env.outside.borrow_mut() = Some(("C:/outside/skip.png".to_owned(), b"OUTSIDE".to_vec()));
    let (members, left_out) =
        gmap_members_report(&env, LEFT, BRACED, None, &GmapOptions::default()).unwrap();
    let packed = members
        .iter()
        .find(|(n, _)| n == "pictures/skip.png")
        .expect("the image is in the file");
    assert_eq!(packed.1, b"OUTSIDE");
    let module = members_text(&members, MODULE_JSON);
    assert!(module.contains("\"pictures/skip.png\""), "{module}");
    assert!(!module.contains("C:/outside"), "{module}");
    assert!(left_out.is_empty(), "{left_out:?}");
}

#[test]
fn an_image_that_cannot_be_read_is_said() {
    // Old code skipped it without a word (and had no way to report one).
    let (_, left_out) =
        gmap_members_report(&Env::new(), LEFT, BRACED, None, &GmapOptions::default()).unwrap();
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert!(left_out[0].contains("skip.png"), "{left_out:?}");
    assert!(left_out[0].contains("couldn't be read"), "{left_out:?}");
    assert!(!left_out[0].contains("photo.png"), "{left_out:?}");
}

#[test]
fn picture_names_are_free_and_never_a_windows_device() {
    // A2-7: old code let "NUL.png" through.
    let taken = vec![("a.png".to_owned(), Vec::new())];
    assert_eq!(free_picture_name("b.png", &taken), "b.png");
    assert_eq!(free_picture_name("A.png", &taken), "A (2).png");
    assert_eq!(safe_picture_file("NUL.png"), "_NUL.png");
    assert_eq!(safe_picture_file("a:b.png"), "a_b.png");
    assert_eq!(crate::stores::pack_safe_member("pictures/NUL.png"), "");
    assert_eq!(crate::stores::pack_safe_member("pictures/com1.png"), "");
    assert_eq!(
        crate::stores::pack_safe_member("pictures/map.png"),
        "map.png"
    );
}

// ---- unfinished actions (22: A5-6) ----

/// Rules under which every box of this kind is unfinished (its rule finds an error), so a
/// save of the wires leaves it out (08 S124). A box whose settings can't be read is kept
/// instead (16 S5: device_zip tests, `a_box_whose_settings_cant_be_read_...`).
fn dropping(tag: &str, name: &'static str) -> Arc<ActionRules> {
    let mut rules = ActionRules::new();
    rules.register(tag, name, |_| vec!["Not finished.".to_owned()]);
    rules.register_writer(tag, |a, _| Some(a.clone()));
    Arc::new(rules)
}

fn drop_vjoy_rules() -> Arc<ActionRules> {
    dropping("map-to-vjoy", "Map to vJoy")
}

#[test]
fn unfinished_actions_are_said_and_an_input_with_none_written_is_left_out() {
    // Old code kept the input (so an import replaced a working wire with an empty one) and
    // said nothing.
    let library = [
        format!("<action id=\"{CHILD}\" type=\"map-to-vjoy\"></action>"),
        format!("<action id=\"{SECOND_CHILD}\" type=\"play-sound\"></action>"),
    ];
    let mut model = small(
        &[
            ("button", "1", Some(CHILD)),
            ("button", "2", Some(SECOND_CHILD)),
        ],
        &library,
    );
    model.set_rules(Some(drop_vjoy_rules()));
    let got = collect_wires_report(&model, STICK, None, &Outside);
    let lines = got.wires["modes"][0]["lines"].as_array().unwrap().clone();
    assert_eq!(lines, vec![json!("Button 2")]);
    assert_eq!(got.left_out.len(), 2, "{:?}", got.left_out);
    assert_eq!(
        got.left_out[0],
        "1 unfinished action (Map to vJoy on Button 1)"
    );
    assert_eq!(
        got.left_out[1],
        "1 control with no finished action (Button 1)"
    );
}

/// 08 S124: a box reached only through an unfinished box is left out too and counted; one that
/// another control still reaches is written, without the connection from the box left out. Old
/// code: the walk followed lists, so the boxes behind a Tempo's `<connect>`s were never reached.
#[test]
fn a_box_reached_only_through_an_unfinished_box_is_left_out_and_counted() {
    let library = [
        format!(
            "<action id=\"{CHILD}\" type=\"tempo\">\
             <connect id=\"c1000000-0000-4000-8000-000000000000\" point=\"short\" to=\"{SECOND_CHILD}\"/>\
             <connect id=\"c2000000-0000-4000-8000-000000000000\" point=\"long\" to=\"{THIRD_CHILD}\"/>\
             </action>"
        ),
        format!("<action id=\"{SECOND_CHILD}\" type=\"description\"></action>"),
        format!("<action id=\"{THIRD_CHILD}\" type=\"description\"></action>"),
    ];
    let mut model = small(
        &[
            ("button", "1", Some(CHILD)),
            ("button", "2", Some(THIRD_CHILD)),
        ],
        &library,
    );
    model.set_rules(Some(dropping("tempo", "Tempo")));
    let got = collect_wires_report(&model, STICK, None, &Outside);
    assert_eq!(
        got.left_out,
        vec![
            "1 unfinished action (Tempo on Button 1)".to_owned(),
            "1 action after an unfinished action (Description on Button 1)".to_owned(),
            "1 control with no finished action (Button 1)".to_owned(),
        ]
    );
    let actions: Vec<&str> = got.wires["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(actions.len(), 1, "{actions:?}");
    assert!(actions[0].contains(THIRD_CHILD), "{actions:?}");
    let inputs = got.wires["modes"][0]["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 1, "{inputs:?}");
    assert!(inputs[0]
        .as_str()
        .unwrap()
        .contains(&format!("to=\"{THIRD_CHILD}\"")));
}

/// 08 S148, 16 S97: the wires carry each box once with its place and its connections, grouped
/// by point in the kind's point order (a Tempo's short before its long), and the inputs' blocks
/// carry their binding starts with their connections; a box two connections reach (a join) is
/// written once. Old code: the walk followed lists, so no box after the start was written.
#[test]
fn the_wires_carry_boxes_connections_and_places() {
    let library = [
        format!(
            "<action id=\"{CHILD}\" type=\"tempo\"><place x=\"40\" y=\"120\"/>\
             <connect id=\"c2000000-0000-4000-8000-000000000000\" point=\"long\" to=\"{THIRD_CHILD}\"/>\
             <connect id=\"c1000000-0000-4000-8000-000000000000\" point=\"short\" to=\"{SECOND_CHILD}\"/>\
             </action>"
        ),
        format!(
            "<action id=\"{SECOND_CHILD}\" type=\"description\"><place x=\"220\" y=\"80\"/></action>"
        ),
        format!("<action id=\"{THIRD_CHILD}\" type=\"description\"></action>"),
    ];
    let model = small(
        &[
            ("button", "1", Some(CHILD)),
            ("button", "2", Some(THIRD_CHILD)),
        ],
        &library,
    );
    let got = collect_wires_report(&model, STICK, None, &Outside);
    assert!(got.left_out.is_empty(), "{:?}", got.left_out);
    let actions: Vec<&str> = got.wires["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(actions.len(), 3, "{actions:?}");
    assert!(actions[0].contains(CHILD), "{actions:?}");
    let tempo = actions[0];
    let place = tempo
        .find("<place x=\"40\" y=\"120\" />")
        .expect("its place");
    let short = tempo.find("point=\"short\"").expect("the short connection");
    let long = tempo.find("point=\"long\"").expect("the long connection");
    assert!(place < short && short < long, "{tempo}");
    assert!(
        actions[1].contains("<place x=\"220\" y=\"80\" />"),
        "{actions:?}"
    );
    let inputs = got.wires["modes"][0]["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 2);
    let first = inputs[0].as_str().unwrap();
    assert!(
        first.contains(&format!(
            "<binding id=\"50000000-0000-4000-8000-000000000000\"><behavior>button</behavior>\
             <connect id=\"c0000000-0000-4000-8000-000000000000\" to=\"{CHILD}\" /></binding>"
        )),
        "{first}"
    );
}

// ---- named controls (G11) ----

#[test]
fn a_key_and_a_mouse_input_are_named_never_control_n() {
    // Old code wrote "Control 30" and "Control 1".
    let model = small(&[("key", "30", None), ("mouse", "1", None)], &[]);
    let wires = collect_wires(&model, STICK, None, &Outside);
    let lines = wires["modes"][0]["lines"].as_array().unwrap().clone();
    assert_eq!(lines, vec![json!("Key 30"), json!("Mouse Left")]);
}

// ---- outputs, OSC rows and Send OSC targets named by any action (17, 20, 21) ----

fn macro_with(step: &str) -> Vec<String> {
    vec![format!(
        "<action id=\"{CHILD}\" type=\"macro\">{step}</action>"
    )]
}

#[test]
fn a_macro_vjoy_step_puts_its_output_in_the_list() {
    // Old code listed outputs from Map to vJoy only: vJoy 3 had no module in the file.
    // (Needs `pack_refs::refs_of` from the merge.)
    let step = "<macro-action type=\"vjoy\"><property type=\"int\"><name>vjoy-id</name>\
                <value>3</value></property><property type=\"input_type\"><name>input-type</name>\
                <value>button</value></property><property type=\"int\"><name>input-id</name>\
                <value>7</value></property><property type=\"bool\"><name>value</name>\
                <value>True</value></property></macro-action>";
    let model = small(&[("button", "1", Some(CHILD))], &macro_with(step));
    let wires = collect_wires(&model, STICK, None, &Outside);
    assert_eq!(wires["outputs"], json!(["vJoy 3"]));
}

#[test]
fn an_osc_step_of_a_macro_brings_its_osc_row() {
    // Old code looked at the input blocks only: the row was not in the file.
    // (Needs `pack_refs::refs_of` from the merge.)
    let step = "<macro-action type=\"osc\" uid=\"osc-row-9\"><property type=\"input_type\">\
                <name>input-type</name><value>button</value></property><property type=\"bool\">\
                <name>value</name><value>True</value></property></macro-action>";
    let model = small(&[("button", "1", Some(CHILD))], &macro_with(step));
    let wires = collect_wires(&model, STICK, None, &Outside);
    let rows = wires["osc"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["uid"], "osc-row-9");
}

fn send_osc(target: &str, name: &str) -> Vec<String> {
    vec![format!(
        "<action id=\"{CHILD}\" type=\"send-osc\"><property type=\"string\"><name>target</name>\
         <value>{target}</value></property><property type=\"string\"><name>target-name</name>\
         <value>{name}</value></property></action>"
    )]
}

#[test]
fn a_send_osc_target_travels_with_its_name_host_and_port() {
    // Old code carried the target's id only, which means nothing on another PC.
    // (Needs `pack_refs::refs_of` from the merge.)
    let model = small(
        &[("button", "1", Some(CHILD))],
        &send_osc("t-1", "Lighting PC"),
    );
    let wires = collect_wires(&model, STICK, None, &Outside);
    assert_eq!(
        wires["oscTargets"],
        json!([{"id": "t-1", "name": "Lighting PC", "host": "192.168.1.5", "port": 9000}])
    );
}

#[test]
fn a_send_osc_target_osc_does_not_have_is_said() {
    let model = small(
        &[("button", "1", Some(CHILD))],
        &send_osc("t-gone", "Old PC"),
    );
    let got = collect_wires_report(&model, STICK, None, &Outside);
    assert!(got.wires.get("oscTargets").is_none());
    assert_eq!(
        got.left_out,
        vec!["1 Send OSC target that OSC doesn't have (Old PC)".to_owned()]
    );
}

#[test]
fn the_chosen_modes_keep_the_osc_rows_and_targets_their_actions_use() {
    // Old code looked at the input blocks only, so a row a Macro uses was dropped, and the
    // targets were never filtered.
    let block = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>A</mode>\
         <input-id>1</input-id><binding id=\"50000000-0000-4000-8000-000000000000\">\
         <behavior>button</behavior><connect id=\"c0000000-0000-4000-8000-000000000000\" to=\"{CHILD}\"/>\
         </binding></input>"
    );
    let wires = json!({
        "modes": [{"name": "A", "lines": ["Button 1"], "inputs": [block]}],
        "actions": [
            format!("<action id=\"{CHILD}\" type=\"macro\"><macro-action type=\"osc\" uid=\"osc-row-9\"></macro-action>\
                     <property type=\"string\"><name>target</name><value>t-1</value></property></action>"),
        ],
        "outputs": [],
        "tree": {"A": ""},
        "osc": [{"uid": "osc-row-9"}, {"uid": "osc-row-1"}],
        "oscTargets": [{"id": "t-1", "name": "a"}, {"id": "t-2", "name": "b"}],
    });
    let kept = only_modes(&wires, Some(&["A".to_owned()]));
    assert_eq!(kept["osc"], json!([{"uid": "osc-row-9"}]));
    assert_eq!(kept["oscTargets"], json!([{"id": "t-1", "name": "a"}]));
}

// ---- a locked module file (G14) ----

#[test]
fn a_module_file_that_is_only_locked_is_not_called_damaged() {
    // Old code said "damaged" and pointed to Start Fresh, which would replace a healthy file.
    let env = Env::new();
    *env.damage.borrow_mut() = Some("it can't be read (access was refused)".to_owned());
    env.busy.set(true);
    let why = gmap_members(&env, LEFT, BRACED, None, &GmapOptions::default()).unwrap_err();
    assert!(why.contains("can't be read right now"), "{why}");
    assert!(!why.contains("Start Fresh"), "{why}");
    // A file that really is damaged still says so.
    *env.damage.borrow_mut() = Some("it is not valid JSON (line 1)".to_owned());
    env.busy.set(false);
    let why = gmap_members(&env, LEFT, BRACED, None, &GmapOptions::default()).unwrap_err();
    assert!(why.contains("Start Fresh"), "{why}");
}

// ---- the readers' guards (G16: A2-6, A2-14) ----

#[test]
fn a_percent_before_a_multibyte_letter_does_not_end_the_program() {
    // Old code sliced the text inside the letter and panicked.
    let path = crate::module_pictures::local_path("file:///C:/a%1\u{e9}.png");
    assert!(path.to_string_lossy().contains("a%1\u{e9}.png"), "{path:?}");
    // "%+1" is not a byte.
    let plus = crate::module_pictures::local_path("file:///C:/a%+1.png");
    assert!(plus.to_string_lossy().contains("a%+1.png"), "{plus:?}");
}

#[test]
fn a_file_nested_too_deeply_is_refused_with_a_reason() {
    // Old code parsed it (the nesting limit is 2998 levels) and everything that walks it after
    // could end the program.
    let deep = format!("{{\"nodes\": {}{}}}", "[".repeat(150), "]".repeat(150));
    let zip = crate::stores::PackMembers {
        members: vec![
            (GMAP_JSON.to_owned(), b"{}".to_vec()),
            (MODULE_JSON.to_owned(), deep.into_bytes()),
        ],
    }
    .write()
    .unwrap();
    let why = crate::stores::read_pack_problem(&zip).expect("refused");
    assert!(why.contains("nested too deeply"), "{why}");
}
