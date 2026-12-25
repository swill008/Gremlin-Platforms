// SPDX-License-Identifier: GPL-3.0-only

//! The Overview's ticks in the Setup JSON (16 S62, S63; the user, 2026-12-25, 89-99 a; view
//! contract 2.6). Each test reads the real `setup::setup_json` over the editor's real model.
//! Old code: `setup_json` took no `ticks` and wrote no `overview`, `tick`, group `id` or
//! `unbound-mode/<mode>` id, so every test here fails on it (they do not even compile).

use std::sync::Arc;

use gremlin_core::event::InputType;
use gremlin_core::flow::Hidden;
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::setup::{self, control_text};
use super::tests::{editor, fake_from, gate_claiming, parsed, PROFILE, STICK};
use super::tests_values::{editor as values_editor, env as values_env, profile};
use super::FlowEditor;
use crate::backends::flow_editor::{SetupControl, SetupDevice, SetupSource};

fn ctl(kind: InputType, index: u32) -> SetupControl {
    SetupControl {
        input_type: kind,
        index,
        label: format!("{} {index}", kind.name()),
    }
}

/// A stick of 2 axes, 3 buttons and 1 hat, all claimed.
fn source() -> SetupSource {
    let all: Vec<SetupControl> = (1..=2)
        .map(|n| ctl(InputType::JoystickAxis, n))
        .chain((1..=3).map(|n| ctl(InputType::JoystickButton, n)))
        .chain([ctl(InputType::JoystickHat, 1)])
        .collect();
    SetupSource {
        gate: gate_claiming(STICK, &all),
        devices: vec![SetupDevice {
            guid: STICK.to_owned(),
            name: "Stick".to_owned(),
            plugged: true,
            controls: all,
        }],
        logical: Vec::new(),
        outputs: Vec::new(),
    }
}

fn tree(ed: &FlowEditor, ticks: Option<&Hidden>) -> Value {
    let source = ed.env().setup_source();
    let known = ed.known();
    ed.read(|m| setup::setup_json(&ed.setup, &source, m, known.facts(), None, ticks))
        .expect("tree")
}

fn stick(tree: &Value) -> &Value {
    tree["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["device"] == STICK)
        .expect("the stick")
}

fn group<'a>(tree: &'a Value, word: &str) -> &'a Value {
    stick(tree)["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == format!("{STICK}#{word}"))
        .unwrap_or_else(|| panic!("group {word}"))
}

fn ed() -> FlowEditor {
    let env = fake_from(PROFILE, source(), None);
    editor(&env)
}

fn button(n: i64) -> (String, String) {
    (STICK.to_owned(), control_text(InputType::JoystickButton, n))
}

/// Without ticks (a control view) the tree has `"overview": false` and no tick or group id.
#[test]
fn a_view_other_than_the_overview_has_no_ticks() {
    let ed = ed();
    let tree = tree(&ed, None);
    assert_eq!(tree["overview"], false);
    assert!(tree.get("modesTick").is_none());
    assert!(stick(&tree).get("tick").is_none());
    let rows = &stick(&tree)["groups"][0]["rows"][0];
    assert!(rows.get("tick").is_none());
    assert!(stick(&tree)["groups"][0].get("id").is_none());
}

/// Nothing hidden: everything is on, in every tree part; groups carry `<uuid>#<Word>` ids.
#[test]
fn nothing_hidden_ticks_everything_on() {
    let ed = ed();
    let tree = tree(&ed, Some(&Hidden::default()));
    assert_eq!(tree["overview"], true);
    assert_eq!(tree["modesTick"], "on");
    assert_eq!(stick(&tree)["tick"], "on");
    for word in ["Axes", "Buttons", "Hats"] {
        assert_eq!(group(&tree, word)["tick"], "on", "{word}");
    }
    let rows = group(&tree, "Buttons")["rows"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r["tick"] == "on"));
    assert!(tree["modes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["tick"] == "on"));
}

/// One unticked control makes its group and its device `some`, the control `off`; the other
/// groups stay `on`.
#[test]
fn one_unticked_control_makes_its_group_and_device_partly_ticked() {
    let ed = ed();
    let hidden = Hidden {
        controls: vec![button(2)],
        ..Hidden::default()
    };
    let tree = tree(&ed, Some(&hidden));
    assert_eq!(stick(&tree)["tick"], "some");
    assert_eq!(group(&tree, "Buttons")["tick"], "some");
    assert_eq!(group(&tree, "Axes")["tick"], "on");
    let ticks: Vec<&str> = group(&tree, "Buttons")["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["tick"].as_str().unwrap())
        .collect();
    assert_eq!(ticks, ["on", "off", "on"]);
}

/// All of a group's controls unticked: the group is `off`, the device `some`; an unticked device
/// is `off` with every group and control `off` (the filter hides them all).
#[test]
fn a_whole_group_off_and_a_whole_device_off() {
    let ed = ed();
    let hidden = Hidden {
        controls: (1..=3).map(button).collect(),
        ..Hidden::default()
    };
    let tree1 = tree(&ed, Some(&hidden));
    assert_eq!(group(&tree1, "Buttons")["tick"], "off");
    assert_eq!(stick(&tree1)["tick"], "some");
    let hidden = Hidden {
        devices: vec![STICK.to_uppercase()],
        ..Hidden::default()
    };
    let tree2 = tree(&ed, Some(&hidden));
    assert_eq!(
        stick(&tree2)["tick"],
        "off",
        "device ids compare by normalize_uuid"
    );
    assert_eq!(group(&tree2, "Axes")["tick"], "off");
    assert!(group(&tree2, "Hats")["rows"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["tick"] == "off"));
}

/// A group's tick is worked out from all its controls, not only the ones Find lists.
#[test]
fn a_groups_tick_ignores_the_find_box() {
    let mut ed = ed();
    let hidden = Hidden {
        controls: vec![button(2)],
        ..Hidden::default()
    };
    ed.setup.find = "Button 1".to_owned();
    let tree = tree(&ed, Some(&hidden));
    let buttons = group(&tree, "Buttons");
    assert_eq!(buttons["rows"].as_array().unwrap().len(), 1);
    assert_eq!(buttons["tick"], "some");
}

/// Modes: each row `on`/`off`, the Modes heading `modesTick` on, some or off.
#[test]
fn mode_rows_and_the_modes_heading_are_ticked() {
    let ed = ed();
    let one = Hidden {
        modes: vec!["Combat".to_owned()],
        ..Hidden::default()
    };
    let tree1 = tree(&ed, Some(&one));
    assert_eq!(tree1["modesTick"], "some");
    let ticks: Vec<(&str, &str)> = tree1["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["id"].as_str().unwrap(), m["tick"].as_str().unwrap()))
        .collect();
    assert_eq!(ticks, [("mode/Default", "on"), ("mode/Combat", "off")]);
    let both = Hidden {
        modes: vec!["Default".to_owned(), "Combat".to_owned()],
        ..Hidden::default()
    };
    assert_eq!(tree(&ed, Some(&both))["modesTick"], "off");
}

/// The Unbound group: its mode groups get `unbound-mode/<mode>` ids and ticks, the group a
/// tri-state tick, and its rows (`unbound/<box>`) have no tick.
#[test]
fn the_unbound_group_and_its_mode_groups_are_ticked() {
    let env = values_env();
    let extra = concat!(
        r#"<action id="lone" type="map-to-vjoy"><lane mode="Combat"/></action>"#,
        r#"<action id="alone" type="map-to-vjoy"><lane mode="Default"/></action>"#
    );
    let xml = profile().replace("</library>", &format!("{extra}</library>"));
    env.with(|m| {
        let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).expect("loads");
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        *m = model;
    });
    let ed = values_editor(&env);
    let on = tree(&ed, Some(&Hidden::default()));
    assert_eq!(on["unbound"]["tick"], "on");
    let modes = on["unbound"]["modes"].as_array().unwrap();
    assert_eq!(modes[0]["id"], "unbound-mode/Default");
    assert_eq!(modes[1]["id"], "unbound-mode/Combat");
    assert!(modes.iter().all(|m| m["tick"] == "on"));
    assert!(modes[0]["rows"][0].get("tick").is_none());
    let some = tree(
        &ed,
        Some(&Hidden {
            unbound_modes: vec!["Combat".to_owned()],
            ..Hidden::default()
        }),
    );
    assert_eq!(some["unbound"]["tick"], "some");
    assert_eq!(some["unbound"]["modes"][1]["tick"], "off");
    let off = tree(
        &ed,
        Some(&Hidden {
            unbound: true,
            ..Hidden::default()
        }),
    );
    assert_eq!(off["unbound"]["tick"], "off");
    assert!(off["unbound"]["modes"]
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["tick"] == "off"));
    assert!(tree(&ed, None)["unbound"].get("tick").is_none());
}

/// Keep `parsed` used for the shared helpers' sake.
#[test]
fn the_public_json_still_parses_without_ticks() {
    let ed = ed();
    assert_eq!(parsed(&ed.setup_json())["devices"][0]["device"], STICK);
}
