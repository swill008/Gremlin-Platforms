// SPDX-License-Identifier: GPL-3.0-only

//! Unbound items in the editor (16 S62, S63, S106; the user, 2026-12-25, 64 a, 69 a, 70 a): the
//! option Show Unbound Items, the Setup tree's Unbound group and Show on Map. Each runs the
//! editor's real rules over the profile's real model. Old code: there was no such option, group
//! or call, so every test here fails on it.

use std::sync::Arc;

use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::tests::parsed;
use super::tests_values::{editor, env as values_env, profile, Env, STICK};
use super::unbound::SHOW_UNBOUND;
use super::{FlowEditor, View};

/// The editors' profile (Buttons 1-6, every box reached) with: `lone`, a box in no binding;
/// `head` into `tail`, a flow with no control; a Wait loop `w1` <-> `w2` no binding enters; and
/// Button 3's free control box.
fn env() -> Arc<Env> {
    let vjoy = |id: &str, to: &str| {
        let connect = if to.is_empty() {
            String::new()
        } else {
            format!(r#"<connect id="{id}-{to}" point="out" to="{to}"/>"#)
        };
        format!(r#"<action id="{id}" type="map-to-vjoy">{connect}</action>"#)
    };
    let wait = |id: &str, to: &str| {
        format!(
            r#"<action id="{id}" type="wait"><connect id="{id}-{to}" point="out" to="{to}"/></action>"#
        )
    };
    let extra = [
        r#"<action id="lone" type="map-to-vjoy"><lane mode="Combat"/></action>"#.to_owned(),
        vjoy("head", "tail"),
        vjoy("tail", ""),
        wait("w1", "w2"),
        wait("w2", "w1"),
    ]
    .concat();
    let free = format!(
        r#"<place device="{STICK}" input-type="button" input-id="3" mode="Default" x="700" y="64"/>"#
    );
    let xml = profile()
        .replace("</library>", &format!("{extra}</library>"))
        .replace("</inputs>", &format!("{free}</inputs>"));
    let env = values_env();
    env.with(|m| {
        let mut model = ProfileModel::load(&xml, None, &LoadContext::default()).expect("loads");
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        *m = model;
    });
    env
}

fn rows(ed: &FlowEditor, mode: &str) -> Vec<Value> {
    let tree = parsed(&ed.setup_json());
    tree["unbound"]["modes"]
        .as_array()
        .and_then(|modes| modes.iter().find(|m| m["mode"] == mode))
        .and_then(|m| m["rows"].as_array().cloned())
        .unwrap_or_default()
}

/// 69 a: Show Unbound Items is the program's setting `flow-editor-show-unbound`, on by default
/// and in `optionsJson`; `setOption` keeps it, true or false only.
#[test]
fn show_unbound_items_is_an_options_setting_on_by_default() {
    let env = values_env();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.options_json())[SHOW_UNBOUND], true);
    assert!(ed.show_unbound());
    assert_eq!(ed.set_option(SHOW_UNBOUND, "false"), "");
    assert_eq!(parsed(&ed.options_json())[SHOW_UNBOUND], false);
    assert!(!ed.show_unbound());
    let refused = ed.set_option(SHOW_UNBOUND, r#""yes""#);
    assert!(
        refused.contains("flow-editor-show-unbound is true or false."),
        "{refused}"
    );
    assert!(!ed.show_unbound(), "a refused value changes nothing");
}

/// 64 a, 70 a: the Setup tree has an Unbound group, left out when nothing is unbound.
#[test]
fn the_setup_tree_has_no_unbound_group_when_nothing_is_unbound() {
    let env = values_env();
    let ed = editor(&env);
    assert!(parsed(&ed.setup_json()).get("unbound").is_none());
}

/// 64 a, 70 a: the group lists each flow (a connected group of unbound boxes) as one row named
/// by its first box and its box count, a lone box as a row, the loop with no way in as one flow
/// and each free control box as a control row, under the mode they live in, with the counts in
/// the titles.
#[test]
fn the_unbound_group_lists_every_unbound_item_by_mode() {
    let env = env();
    let ed = editor(&env);
    let tree = parsed(&ed.setup_json());
    let group = &tree["unbound"];
    assert_eq!(group["title"], "Unbound (4)");
    let titles: Vec<&Value> = group["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| &m["title"])
        .collect();
    assert_eq!(titles, ["Default (3)", "Combat (1)"]);
    let default = rows(&ed, "Default");
    let kinds: Vec<(&str, &str)> = default
        .iter()
        .map(|r| (r["id"].as_str().unwrap(), r["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("unbound/head", "flow"),
            ("unbound/w1", "flow"),
            (
                "unbound/free/11111111-1111-4111-8111-111111111111/button/3/Default",
                "control"
            )
        ]
    );
    assert_eq!(default[0]["boxes"], serde_json::json!(["head", "tail"]));
    assert!(
        default[0]["name"].as_str().unwrap().ends_with(" (2 boxes)"),
        "{}",
        default[0]["name"]
    );
    assert_eq!(default[1]["boxes"], serde_json::json!(["w1", "w2"]));
    let combat = rows(&ed, "Combat");
    assert_eq!(combat.len(), 1);
    assert_eq!(combat[0]["id"], "unbound/lone");
    assert_eq!(combat[0]["kind"], "box");
    assert!(!combat[0]["name"].as_str().unwrap().contains("boxes"));
}

/// 70 a: Find narrows the Unbound group like the rest of the tree.
#[test]
fn find_narrows_the_unbound_group() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.setup_filter("all", "Button 3"), "");
    let tree = parsed(&ed.setup_json());
    assert_eq!(tree["unbound"]["title"], "Unbound (1)");
    assert_eq!(ed.setup_filter("all", "no such thing"), "");
    assert!(parsed(&ed.setup_json()).get("unbound").is_none());
}

/// 70 a: a click on an Unbound row selects the group's boxes, head first, and picks the row.
#[test]
fn show_on_map_selects_the_boxes_of_the_row() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.show_unbound_item("unbound/head"), "");
    assert_eq!(ed.selection().boxes, ["head", "tail"]);
    assert_eq!(parsed(&ed.setup_json())["selected"], "unbound/head");
    // A box's own id names its group too.
    assert_eq!(ed.show_unbound_item("w2"), "");
    assert_eq!(ed.selection().boxes, ["w1", "w2"]);
}

/// Question 4 a: the view of one control with Show Unbound Items off doesn't draw the item, so
/// the map switches to Show Everything, then selects it.
#[test]
fn show_on_map_switches_to_show_everything_when_the_view_does_not_draw_the_item() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.set_option(SHOW_UNBOUND, "false"), "");
    assert_eq!(ed.show_control(STICK, "button 1", "Default"), "");
    assert!(matches!(ed.view(), View::Control { .. }));
    assert_eq!(ed.show_unbound_item("unbound/lone"), "");
    assert!(matches!(ed.view(), View::Everything));
    assert_eq!(ed.selection().boxes, ["lone"]);
}

/// An unbound free control box shows its control (the Setup row of its control).
#[test]
fn show_on_map_shows_the_control_of_a_free_control_box() {
    let env = env();
    let mut ed = editor(&env);
    let id = "unbound/free/11111111-1111-4111-8111-111111111111/button/3/Default";
    assert_eq!(ed.show_unbound_item(id), "");
    match ed.view() {
        View::Control { control, .. } => assert_eq!(control, "button 3"),
        other => panic!("{other:?}"),
    }
}

/// 69 a (R3): an id that names no unbound item is refused in plain words; a box a binding
/// reaches is no unbound item.
#[test]
fn show_on_map_refuses_what_is_not_unbound() {
    let env = env();
    let mut ed = editor(&env);
    for id in ["unbound/nothing", "osc1"] {
        let said = ed.show_unbound_item(id);
        assert!(
            said.contains(&format!("No unbound item is called {id}.")),
            "{said}"
        );
    }
}
