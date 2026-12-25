// SPDX-License-Identifier: GPL-3.0-only

//! The View dropdown (LG18 89 a-99 a; the View contract 2.4): the Overview and its ticks, the
//! control and device views, each keeping its zoom, pan and selection in the profile's model
//! without marking it changed, a Setup click that only selects, and another profile's views.
//! Each runs the editor's real rules over the profile's real model. Old code: there was no
//! Overview, no view list and no `open_view`/`switch_view`/`close_view`/`tick`/`views_json`, a
//! Setup click switched the map, and nothing was kept per view, so every test here fails on it.

use std::collections::HashSet;

use gremlin_core::flow::{Hidden, ViewKind, ViewRecord, Views};
use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::tests::{editor, fake, parsed, PROFILE, STICK};
use super::views::{tick_rows, Parts};
use super::{FlowEditor, View};

fn views(ed: &FlowEditor) -> Value {
    parsed(&ed.views_json())
}

fn ids(ed: &FlowEditor) -> Vec<String> {
    views(ed)["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_owned())
        .collect()
}

fn drawn(ed: &FlowEditor) -> HashSet<String> {
    ed.with_chart(|c| c.drawn.clone()).unwrap()
}

fn button(n: u32) -> String {
    format!("{STICK}/button {n}")
}

fn hidden(ed: &FlowEditor) -> Hidden {
    match ed.view() {
        View::Overview { hidden } => hidden.clone(),
        View::Control { .. } => panic!("the Overview is not shown"),
    }
}

#[test]
fn a_new_window_shows_the_overview_and_the_dropdown_lists_only_it() {
    let env = fake();
    let ed = editor(&env);
    assert!(ed.view().is_everything());
    let v = views(&ed);
    assert_eq!(v["current"], "overview");
    assert_eq!(v["views"][0]["name"], "Overview");
    assert_eq!(v["views"][0]["kind"], "overview");
    assert_eq!(v["views"][0]["closable"], false);
    assert_eq!(ids(&ed), ["overview"]);
}

#[test]
fn each_view_keeps_its_own_zoom_pan_and_selection() {
    let env = fake();
    let mut ed = editor(&env);
    ed.set_zoom(150);
    assert_eq!(ed.select_box("t1", false), "");
    assert_eq!(ed.open_view(&button(1), (10, 20)), "");
    assert_eq!(ids(&ed), ["overview".to_owned(), button(1)]);
    assert_eq!(views(&ed)["current"], button(1));
    assert_eq!(views(&ed)["views"][1]["name"], "Button 1");
    assert_eq!(views(&ed)["views"][1]["closable"], true);
    // A new view starts at 100% with nothing selected (16 S102).
    assert_eq!(ed.zoom_percent(), 100);
    assert!(ed.selection().boxes.is_empty());
    ed.set_zoom(250);
    ed.keep_pan((-5, 7));
    let serial = views(&ed)["serial"].as_u64().unwrap();

    assert_eq!(ed.switch_view("overview", (-5, 7)), "");
    assert!(ed.view().is_everything());
    assert_eq!(ed.zoom_percent(), 150);
    assert_eq!(ed.selection().boxes, ["t1"]);
    let v = views(&ed);
    assert_eq!(
        (v["panX"].as_i64(), v["panY"].as_i64()),
        (Some(10), Some(20))
    );
    assert!(v["serial"].as_u64().unwrap() > serial);

    assert_eq!(ed.switch_view(&button(1), (3, 4)), "");
    assert_eq!(ed.zoom_percent(), 250);
    let v = views(&ed);
    assert_eq!(
        (v["panX"].as_i64(), v["panY"].as_i64()),
        (Some(-5), Some(7))
    );
    // What the model holds is what the window shows (one owner, contract 2.4).
    let kept = env.with_model(|m| m.views().clone());
    assert_eq!(kept.current, 1);
    assert_eq!(kept.list[0].pan, (3, 4));
    assert_eq!(kept.list[0].select, ["t1"]);
    assert_eq!(
        ed.switch_view("nowhere", (0, 0)),
        "No open view is called nowhere."
    );
}

#[test]
fn views_ticks_zoom_and_pan_never_mark_the_profile_changed_or_make_an_undo_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.open_view(&format!("{STICK}/"), (0, 0)), "");
    ed.set_zoom(300);
    ed.keep_pan((40, 50));
    assert_eq!(ed.tick(&button(2), "off"), "");
    assert_eq!(ed.switch_view("overview", (1, 1)), "");
    assert!(!env.with_model(ProfileModel::has_unsaved_changes));
    assert!(!env.with_model(ProfileModel::looks_unsaved));
    assert!(!ed.can_undo());
    assert!(!env.with_model(|m| m.views().is_default()));
}

#[test]
fn closing_the_shown_view_shows_the_overview_and_the_overview_cannot_close() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.open_view(&button(1), (0, 0)), "");
    assert_eq!(ed.open_view(&format!("{STICK}/"), (0, 0)), "");
    // An open view is switched to, not added again.
    assert_eq!(ed.open_view(&button(1), (0, 0)), "");
    assert_eq!(ids(&ed).len(), 3);
    assert_eq!(ed.close_view("overview"), "The Overview can't be closed.");
    assert_eq!(ed.close_view(&format!("{STICK}/")), "");
    assert_eq!(views(&ed)["current"], button(1));
    assert_eq!(ed.close_view(&button(1)), "");
    assert!(ed.view().is_everything());
    assert_eq!(ids(&ed), ["overview"]);
    assert_eq!(
        ed.close_view(&button(1)),
        format!("No open view is called {}.", button(1))
    );
    assert_eq!(ed.open_view("mode/Default", (0, 0)), "No row mode/Default.");
}

#[test]
fn a_setup_click_selects_and_finds_the_control_without_switching_the_map() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.setup_select(&button(1)), "");
    assert!(ed.view().is_everything());
    assert_eq!(ids(&ed), ["overview"]);
    assert_eq!(ed.selection().boxes, ["s1"]);
    assert_eq!(parsed(&ed.found_json())["control"], "button 1");
    // A device row selects only.
    assert_eq!(ed.setup_select(&format!("{STICK}/")), "");
    assert!(ed.view().is_everything());
    assert_eq!(ed.selection().boxes, ["s1"]);
}

#[test]
fn show_control_opens_its_view_and_show_everything_ticks_everything_and_keeps_the_views() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.tick(&format!("{STICK}/"), "off"), "");
    assert!(!ed.view().is_everything());
    assert_eq!(ed.show_control(STICK, "button 1", ""), "");
    assert!(matches!(ed.view(), View::Control { control, .. } if control == "button 1"));
    assert_eq!(ids(&ed), ["overview".to_owned(), button(1)]);
    assert_eq!(ed.show_everything(), "");
    assert!(ed.view().is_everything());
    assert_eq!(ids(&ed), ["overview".to_owned(), button(1)]);
}

#[test]
fn unticked_parts_leave_the_overview_and_the_status_bar_says_so() {
    let env = fake();
    let mut ed = editor(&env);
    assert!(drawn(&ed).contains("s1"));
    assert_eq!(ed.tick(&button(1), "off"), "");
    assert_eq!(
        hidden(&ed).controls,
        [(STICK.to_owned(), "button 1".to_owned())]
    );
    assert!(!drawn(&ed).contains("s1"));
    assert!(drawn(&ed).contains("s2"));
    assert_eq!(
        parsed(&ed.status_json())["shown"],
        "Showing: Overview (1 device, 2 modes, 2 bindings)"
    );
    // A tick from a control view changes the Overview only.
    assert_eq!(ed.open_view(&button(2), (0, 0)), "");
    assert_eq!(ed.tick("modes", "off"), "");
    assert!(matches!(ed.view(), View::Control { .. }));
    assert_eq!(ed.switch_view("overview", (0, 0)), "");
    assert_eq!(hidden(&ed).modes, ["Default", "Combat"]);
    assert_eq!(
        parsed(&ed.status_json())["shown"],
        "Showing: nothing ticked"
    );
    assert_eq!(ed.tick("modes", ""), "");
    assert!(hidden(&ed).modes.is_empty());
    assert_eq!(ed.tick("nothing", "on"), "No row nothing.");
}

#[test]
fn a_tick_on_a_row_expands_to_its_controls() {
    let parts = Parts {
        devices: vec![(
            STICK.to_owned(),
            vec![
                ("Axes", "axis 1".to_owned()),
                ("Buttons", "button 1".to_owned()),
                ("Buttons", "button 2".to_owned()),
            ],
        )],
        modes: vec!["Default".to_owned(), "Combat".to_owned()],
    };
    let none = Hidden::default();
    // A group off hides every control in it, whatever Find shows.
    let h = tick_rows(&none, &format!("{STICK}#Buttons"), Some(false), &parts).unwrap();
    assert_eq!(h.controls.len(), 2);
    // A control on in a hidden device shows the device with only that control.
    let off = tick_rows(&none, &format!("{STICK}/"), None, &parts).unwrap();
    assert_eq!(off.devices, [STICK]);
    let one = tick_rows(&off, &button(2), Some(true), &parts).unwrap();
    assert!(one.devices.is_empty());
    let mut rest = one.controls.clone();
    rest.sort();
    assert_eq!(
        rest,
        [
            (STICK.to_owned(), "axis 1".to_owned()),
            (STICK.to_owned(), "button 1".to_owned())
        ]
    );
    // A partly ticked device toggles on.
    let on = tick_rows(&one, &format!("{STICK}/"), None, &parts).unwrap();
    assert_eq!(on, none);
    let unbound = tick_rows(&none, "unbound", None, &parts).unwrap();
    assert!(unbound.unbound);
    let group = tick_rows(&none, "unbound-mode/Combat", Some(false), &parts).unwrap();
    assert_eq!(group.unbound_modes, ["Combat"]);
    assert!(tick_rows(&none, "mode/Nowhere", None, &parts).is_none());
    assert!(tick_rows(&none, &button(9), None, &parts).is_none());
}

#[test]
fn another_profile_opened_shows_its_own_current_view() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.open_view(&button(1), (0, 0)), "");
    let serial = views(&ed)["serial"].as_u64().unwrap();
    env.with_model(|m| {
        let mut other = ProfileModel::load(PROFILE, None, &LoadContext::default()).unwrap();
        let mut kept = Views::default();
        kept.list.push(ViewRecord {
            kind: ViewKind::Device {
                device: STICK.to_owned(),
            },
            zoom: 80,
            pan: (7, 9),
            select: Vec::new(),
        });
        kept.current = 1;
        other.set_views(kept);
        *m = other;
    });
    ed.on_notice(&Notice::Plain(Topic::ProfileChanged));
    assert!(matches!(ed.view(), View::Control { control, .. } if control.is_empty()));
    assert_eq!(ed.zoom_percent(), 80);
    let v = views(&ed);
    assert_eq!((v["panX"].as_i64(), v["panY"].as_i64()), (Some(7), Some(9)));
    assert!(v["serial"].as_u64().unwrap() > serial);
    assert_eq!(ids(&ed), ["overview".to_owned(), format!("{STICK}/")]);
}

#[test]
fn switch_the_map_opens_the_moved_controls_view_at_the_end_of_the_dropdown() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.open_view(&format!("{STICK}/"), (0, 0)), "");
    assert_eq!(ed.switch_view("overview", (0, 0)), "");
    assert_eq!(ed.tick(&button(2), "off"), "");
    ed.press_found(STICK, "button 2");
    assert_eq!(parsed(&ed.found_json())["switched"], true);
    assert_eq!(
        ids(&ed),
        ["overview".to_owned(), format!("{STICK}/"), button(2)]
    );
    assert_eq!(views(&ed)["current"], button(2));
}
