// SPDX-License-Identifier: GPL-3.0-only

//! 16 S5 over the damaged-file study's cases (findings/q3-damaged-files.md, "the D3 pattern
//! in 27 other kinds"): a box of a known kind whose settings can't be read is kept exactly as
//! written, with its id, when the wires are saved (a Device Pack, a Library configuration, an
//! autosave), and Health lists it when its SETTINGS are what can't be read. Each case is one of
//! the study's smallest files, put on a binding. Fails on the old code: the write hook's None
//! dropped every one of them as an unfinished box ("1 unfinished action ...").
//! A temporary probe over all 125 of the study's export_drop-hook cases (26 kinds) found each
//! one kept as written and none left out (findings/cdiag-d3b.md).

use std::sync::Arc;

use gremlin_core::device_zip::{collect_wires_report, OscResolved, WireEnv};
use gremlin_core::health::boxes::box_lines_of;
use gremlin_core::profile_model::{actions::et_tostring, LoadContext, ProfileModel};
use serde_json::Value;

/// A program with nothing outside the profile.
struct Nothing;

impl WireEnv for Nothing {
    fn vjoy_module_name(&self, _vjoy: i64) -> String {
        String::new()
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
        Vec::new()
    }
}

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// The box `action` (with id `id`) on button 1's binding, read with the program's rules.
fn on_a_binding(id: &str, action: &str) -> ProfileModel {
    let xml = format!(
        "<?xml version=\"1.0\" ?>\n<profile version=\"17\"><inputs><input><device-id>{STICK}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"aaaaaaaa-0000-4000-8000-000000000001\"><behavior>button</behavior>\
         <connect id=\"cccccccc-0000-4000-8000-000000000001\" to=\"{id}\"/></binding></input></inputs>\
         <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
         <library>{action}</library><modes><mode>Default</mode></modes></profile>"
    );
    let ctx = LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    };
    ProfileModel::load(&xml, None, &ctx).unwrap_or_else(|e| panic!("the profile opens: {e}"))
}

/// The wires keep the box exactly as the profile holds it, with `id`, and leave nothing out;
/// the profile's own save keeps it too. Answers whether Health lists it.
fn kept_as_written(id: &str, action: &str) -> bool {
    let model = on_a_binding(id, action);
    let held = et_tostring(&model.library()[0]);
    let got = collect_wires_report(&model, STICK, None, &Nothing);
    assert!(got.left_out.is_empty(), "{id}: {:?}", got.left_out);
    let blocks: Vec<&str> = got.wires["actions"]
        .as_array()
        .unwrap_or_else(|| panic!("{id}: the wires have no actions list"))
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(blocks, [held.as_str()], "{id}: kept exactly as written");
    assert!(held.contains(&format!("id=\"{id}\"")), "{held}");
    assert_eq!(
        got.wires["modes"][0]["inputs"].as_array().map(Vec::len),
        Some(1)
    );
    assert!(model.xml_text().contains(&format!("<action id=\"{id}\"")));
    !box_lines_of(model.document(), model.rules(), &|_| false, &|_| Vec::new()).is_empty()
}

/// export_drop-hook_condition-050 and _macro-083: a Condition and a Macro with no settings at
/// all, and H11: a Description without its description. Their settings can't be read, so
/// Health lists them.
#[test]
fn boxes_of_other_kinds_whose_settings_cant_be_read_are_kept_and_listed() {
    let cases = [
        (
            "ac905a47-9ad3-4b65-b702-fbae1d133609",
            "<action id=\"ac905a47-9ad3-4b65-b702-fbae1d133609\" type=\"condition\"/>",
        ),
        (
            "e2d99c23-c5ca-5272-a446-ace247fd98f4",
            "<action id=\"e2d99c23-c5ca-5272-a446-ace247fd98f4\" type=\"macro\"/>",
        ),
        (
            "bbbbbbbb-0000-4000-8000-00000000000a",
            "<action id=\"bbbbbbbb-0000-4000-8000-00000000000a\" type=\"description\">\
             <property type=\"string\"><name>action-label</name><value>Description</value></property>\
             <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property></action>",
        ),
    ];
    for (id, action) in cases {
        assert!(kept_as_written(id, action), "{id}: listed in Health");
    }
}

/// export_drop-hook_description-058's id: a box whose only fault is an id that isn't a UUID is
/// kept with that id as written. Its settings read, so Health doesn't list it (the Run takes
/// any id).
#[test]
fn a_box_whose_id_is_not_a_uuid_is_kept_with_its_id() {
    let action = "<action id=\"not-a-uuid\" type=\"description\">\
         <property type=\"string\"><name>description</name><value>Note</value></property>\
         <property type=\"string\"><name>action-label</name><value>Description</value></property>\
         <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property></action>";
    assert!(!kept_as_written("not-a-uuid", action), "not listed");
}
