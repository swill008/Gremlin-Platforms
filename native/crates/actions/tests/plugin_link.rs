// SPDX-License-Identifier: GPL-3.0-only

//! The link "this binding is command X of plugin Y" (15-plugins S10): the root action's
//! string property `plugin-command` (`<plugin id>:<command id>`) is kept on every road a
//! binding travels: Save and Load, Undo, Export and Import Device, the Device Library's
//! Copy, Swap, and configurations (built, then made active).
//!
//! The export, Copy and configurations all write the root through the root action's write hook
//! (`gremlin_actions::gmap_write`), which rebuilt the root from its known parts and so dropped
//! the property. Save, Load, Undo and Swap keep an unknown property already: their tests guard
//! that it stays so.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::Path;
use std::sync::Arc;

use gremlin_core::device_zip::{collect_wires, OscResolved, WireEnv};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::{
    InputKey, LoadContext, ProfileModel, WriteCtx, WriteEnv, Written,
};
use gremlin_core::profile_xml::parse_element;
use serde_json::Value;

const GUID_A: &str = "11111111-2222-3333-4444-555555555555";
const GUID_B: &str = "66666666-7777-8888-9999-000000000000";
const LINK: &str = "elite-dangerous:LandingGearToggle";
const ROOT: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const KEYS: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";

/// The link as the profile text holds it, with no spaces (compared after the white space of
/// the text is taken out).
const LINK_TEXT: &str =
    "<propertytype=\"string\"><name>plugin-command</name><value>elite-dangerous:LandingGearToggle</value></property>";

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

fn has_link(text: &str) -> bool {
    squeezed(text).contains(LINK_TEXT)
}

fn link_count(text: &str) -> usize {
    squeezed(text).matches(LINK_TEXT).count()
}

/// A profile with one button of stick A bound to Left Control + L (`link`: the root's link
/// property, as the Plugins window writes it), and no binding on stick B.
fn profile_text(link: Option<&str>, bound: bool) -> String {
    let link = link.map_or(String::new(), |value| {
        format!(
            "<property type=\"string\"><name>plugin-command</name><value>{value}</value></property>"
        )
    });
    let (inputs, library) = if bound {
        (
            format!(
                "<inputs><input><device-id>{GUID_A}</device-id><input-type>button</input-type>\
<mode>Default</mode><input-id>5</input-id><action-configuration><root-action>{ROOT}</root-action>\
<behavior>button</behavior></action-configuration></input></inputs>"
            ),
            format!(
                "<library><action id=\"{ROOT}\" type=\"root\"><actions><action-id>{KEYS}</action-id></actions>\
{link}<property type=\"string\"><name>action-label</name><value>Landing Gear</value></property>\
<property type=\"activation-mode\"><name>activation-mode</name><value>disallowed</value></property></action>\
<action id=\"{KEYS}\" type=\"map-to-keyboard\">\
<input><property type=\"int\"><name>scan-code</name><value>29</value></property>\
<property type=\"bool\"><name>is-extended</name><value>False</value></property></input>\
<input><property type=\"int\"><name>scan-code</name><value>38</value></property>\
<property type=\"bool\"><name>is-extended</name><value>False</value></property></input>\
<property type=\"string\"><name>action-label</name><value>Map to Keyboard</value></property>\
<property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property></action></library>"
            ),
        )
    } else {
        ("<inputs/>".to_owned(), "<library/>".to_owned())
    };
    format!(
        "<profile version=\"14\">{inputs}\
<settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
{library}<modes><mode>Default</mode></modes><devices/></profile>"
    )
}

fn context() -> LoadContext {
    LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    }
}

fn load(text: &str) -> ProfileModel {
    ProfileModel::load(text, None, &context()).unwrap()
}

fn key_a() -> InputKey {
    InputKey::new(GUID_A, InputType::JoystickButton, 5, "Default")
}

/// Nothing outside the profile: the wires need no vJoy, Logical Device or OSC here.
struct NoWires;

impl WireEnv for NoWires {
    fn vjoy_module_name(&self, _: i64) -> String {
        String::new()
    }
    fn vjoy_allows(&self, _: i64, _: &str, _: i64) -> bool {
        false
    }
    fn logical_uid_of(&self, _: &str, _: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _: Option<&str>, _: &str, _: i64) -> OscResolved {
        OscResolved::default()
    }
    fn osc_rows(&self) -> Vec<Value> {
        Vec::new()
    }
}

/// The wires of stick A as strings: (input blocks of every mode, action blocks).
fn wires_of(model: &ProfileModel) -> (Vec<String>, Vec<String>) {
    let wires = collect_wires(model, GUID_A, None, &NoWires);
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let inputs = wires["modes"]
        .as_array()
        .map(|modes| modes.iter().flat_map(|m| strings(&m["inputs"])).collect())
        .unwrap_or_default();
    (inputs, strings(&wires["actions"]))
}

/// Save writes the link and Load reads it back (guard: an unknown property was kept before, and
/// the new root rule must not make the root unfinished, which a Save would drop).
#[test]
fn save_and_load_keep_the_link() {
    let mut model = load(&profile_text(Some(LINK), true));
    let mut written = Vec::new();
    model
        .save(
            Path::new("link-test.xml"),
            |_| None,
            |_, bytes| {
                written = bytes.to_vec();
                Ok(())
            },
        )
        .unwrap();
    let saved = String::from_utf8(written).unwrap();
    assert!(has_link(&saved), "saved text: {saved}");
    let again = load(saved.trim_start_matches('\u{feff}'));
    assert!(has_link(&again.xml_text()));
    // A binding with no link still has none.
    let plain = load(&profile_text(None, true));
    assert!(!squeezed(&plain.xml_text()).contains("plugin-command"));
}

/// Undo restores an input from its snapshot (guard).
#[test]
fn an_undo_snapshot_keeps_the_link() {
    let mut model = load(&profile_text(Some(LINK), true));
    let snapshot = model.input_snapshot(&key_a()).unwrap();
    assert!(snapshot.actions.iter().any(|a| has_link(a)));
    // The user changes the control (removes the binding), then Undo puts the snapshot back.
    model.put_input(&key_a(), None, false).unwrap();
    assert!(!has_link(&model.xml_text()));
    model.put_input(&key_a(), Some(&snapshot), false).unwrap();
    assert!(has_link(&model.xml_text()));
}

/// Export Device writes the root with the link, and Import Device (the pack's inputs and
/// actions added to a profile) brings it back.
#[test]
fn export_and_import_device_keep_the_link() {
    let source = load(&profile_text(Some(LINK), true));
    let (inputs, actions) = wires_of(&source);
    assert!(
        actions.iter().any(|a| has_link(a)),
        "the exported root: {actions:?}"
    );
    let mut target = load(&profile_text(None, false));
    target.add_inputs(GUID_B, &inputs, &actions, false).unwrap();
    assert_eq!(link_count(&target.xml_text()), 1);
}

/// The Device Library's Copy: stick A's bindings are built as a pack and added to stick B
/// of the same profile, the actions given new ids (they are in the library already).
#[test]
fn library_copy_keeps_the_link() {
    let mut model = load(&profile_text(Some(LINK), true));
    let (inputs, actions) = wires_of(&model);
    model.add_inputs(GUID_B, &inputs, &actions, true).unwrap();
    assert_eq!(
        link_count(&model.xml_text()),
        2,
        "both sticks have the link"
    );
}

/// Swap with Another Stick works on the profile itself.
#[test]
fn swap_keeps_the_link() {
    let mut model = load(&profile_text(Some(LINK), true));
    model.swap_devices(GUID_A, GUID_B, None).unwrap();
    assert!(has_link(&model.xml_text()));
}

/// A configuration is a pack kept in the Library (its wires go through `wires.json`); Make
/// Active adds it to the stick again after the stick's own bindings are cleared.
#[test]
fn a_configuration_built_and_made_active_keeps_the_link() {
    let source = load(&profile_text(Some(LINK), true));
    let wires = collect_wires(&source, GUID_A, None, &NoWires);
    // The pack file holds the wires as text; read them back as Make Active does.
    let stored = serde_json::to_string(&wires).unwrap();
    let back: Value = serde_json::from_str(&stored).unwrap();
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let inputs: Vec<String> = back["modes"]
        .as_array()
        .map(|m| m.iter().flat_map(|mode| strings(&mode["inputs"])).collect())
        .unwrap_or_default();
    let actions = strings(&back["actions"]);
    assert!(actions.iter().any(|a| has_link(a)), "the stored pack");
    let mut stick = load(&profile_text(Some(LINK), true));
    stick.put_input(&key_a(), None, false).unwrap();
    stick.add_inputs(GUID_A, &inputs, &actions, true).unwrap();
    assert!(has_link(&stick.xml_text()));
}

/// Nothing outside the action to read.
struct NoOutside;
impl WriteEnv for NoOutside {}

fn written_root(link_property: &str) -> Written {
    let text = format!(
        "<action id=\"{ROOT}\" type=\"root\"><actions><action-id>{KEYS}</action-id></actions>\
{link_property}<property type=\"string\"><name>action-label</name><value>Root</value></property>\
<property type=\"activation-mode\"><name>activation-mode</name><value>disallowed</value></property></action>"
    );
    let action = parse_element(&text).unwrap();
    let has_action = |_: &str| true;
    let ctx = WriteCtx {
        has_action: &has_action,
        env: &NoOutside,
    };
    gremlin_actions::validity::rules().write(&action, &ctx)
}

/// The root's write hook keeps the link, before the label and mode that every action ends with.
#[test]
fn the_root_writer_carries_the_link() {
    let link = format!(
        "<property type=\"string\"><name>plugin-command</name><value>{LINK}</value></property>"
    );
    let Written::Node(node) = written_root(&link) else {
        panic!("the root is written");
    };
    let text = squeezed(&gremlin_core::profile_model::actions::et_tostring(&node));
    let at_link = text.find(LINK_TEXT).expect("the link is written");
    let at_label = text.find("<name>action-label</name>").unwrap();
    assert!(at_link < at_label, "{text}");
    assert_eq!(text.matches("plugin-command").count(), 1);
}

/// With no link the root is written as before; a link that is not a string or is empty is left
/// out, and the root is still written (the link is neutral data and never costs the binding).
#[test]
fn a_root_without_a_usable_link_is_written_as_before() {
    for property in [
        "",
        "<property type=\"string\"><name>plugin-command</name><value></value></property>",
        "<property type=\"int\"><name>plugin-command</name><value>3</value></property>",
    ] {
        let Written::Node(node) = written_root(property) else {
            panic!("the root is written for {property:?}");
        };
        let text = gremlin_core::profile_model::actions::et_tostring(&node);
        assert!(!text.contains("plugin-command"), "{property:?}: {text}");
    }
}
