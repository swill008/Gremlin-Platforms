// SPDX-License-Identifier: GPL-3.0-only

//! LG19 (the user 2026-12-25: "it should show the the system name unless its been renamed, then
//! the custom name." / "so this wuld need one owner."): Rename… and Clear Name on the map go
//! through the one owner of a control's name, the one Device Bindings' Rename sets. Old code: the
//! editor had no Rename, no `control_names` in its env and no owner to read a name from; none of
//! these compile there.

use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::modules::Claim;
use serde_json::{json, Value};

use super::control_names::CANT_NAME;
use super::tests::{editor, fake, parsed, Fake, STICK};
use super::FlowEditor;
use crate::backends::hardware_layout::ControlNames;
use crate::backends::held_test_files::MemFiles;
use crate::binding_pages::page_restore::RedrawNotice;
use crate::driver_input_names::overlay;
use crate::driver_input_window::{hardware_rows, text_or_empty, DeviceInfo};

/// The stick's module file in memory and the one owner over it, given to the editor's env.
fn owner(env: &Fake) -> (Arc<MemFiles>, Arc<HeldLayouts>) {
    let files = Arc::new(MemFiles::default());
    files.write_text(
        STICK,
        &json!({"name": "Stick", "claim": {"buttons": [1, 2, 3], "axes": [1]}}).to_string(),
    );
    let (hub, _main) = crate::backends::test_support::hub();
    let held = Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub));
    *env.names.lock().unwrap() = Some(Arc::new(ControlNames::new(
        Arc::clone(&held),
        RedrawNotice::new(),
    )));
    (files, held)
}

fn start(ed: &FlowEditor, id: &str) -> Value {
    parsed(&ed.chart_json())["bindings"]
        .as_array()
        .and_then(|all| all.iter().find(|b| b["start"] == id).cloned())
        .unwrap_or_else(|| panic!("no binding {id}"))
}

/// What Configure Module shows for Button 1 of the stick, from the module file and the owner's
/// waiting names (the window's `load`).
fn module_setup_name(files: &MemFiles, held: &HeldLayouts) -> String {
    let doc = files.doc(STICK, "Stick").unwrap_or_default();
    let mut claim = Claim::read(&doc);
    overlay(&mut claim, &held.waiting_names(STICK));
    let rows = hardware_rows(&DeviceInfo::full(Vec::new(), 3, 0), &claim);
    let row = rows
        .iter()
        .find(|r| r.kind == "button" && r.hw_id == 1)
        .unwrap();
    text_or_empty(&row.friendly)
}

/// A rename on the map is Device Bindings' name and Configure Module's at once (no Save yet), the
/// control box's title is the custom name with its system name on the line under it, its chip
/// shows the title, and it is one step on the Undo list.
#[test]
fn a_rename_on_the_map_is_the_one_names_everywhere_at_once() {
    let env = fake();
    let (files, held) = owner(&env);
    let mut ed = editor(&env);
    let plain = start(&ed, "s1");
    assert_eq!(plain["control"]["label"], "Button 1");
    assert!(plain["control"].get("renamed").is_none());

    assert_eq!(ed.rename_control(STICK, "button 1", "  Fire "), "");
    // Device Bindings reads the name from the same owner; Configure Module shows it when opened.
    assert_eq!(held.friendly_name_for(STICK, "button:1", "Stick"), "Fire");
    assert_eq!(module_setup_name(&files, &held), "Fire");
    assert!(held.has_pending(), "unsaved until File > Save Profile");
    // The map: the title is the custom name, the system name goes on the small line, the chip
    // shows the title.
    let renamed = start(&ed, "s1");
    assert_eq!(renamed["control"]["label"], "Fire");
    assert_eq!(renamed["control"]["system_label"], "Button 1");
    assert_eq!(renamed["control"]["renamed"], true);
    assert_eq!(renamed["chip"], "Fire");
    assert_eq!(ed.control_name(STICK, "button 1"), "Fire");
    // One Undo step on the profile's list, named by the system name.
    assert_eq!(ed.undo_text(), "Undo Rename Button 1 (Device Bindings)");
}

/// Undo of the map's rename puts the old name back with the owner, Redo plays it again.
#[test]
fn undo_of_a_rename_puts_the_old_name_back() {
    let env = fake();
    let (_files, held) = owner(&env);
    let mut ed = editor(&env);
    assert_eq!(ed.rename_control(STICK, "button 1", "Fire"), "");
    assert_eq!(ed.undo(), "");
    assert_eq!(held.friendly_name_for(STICK, "button:1", "Stick"), "");
    assert_eq!(start(&ed, "s1")["control"]["label"], "Button 1");
    assert_eq!(ed.redo(), "");
    assert_eq!(held.friendly_name_for(STICK, "button:1", "Stick"), "Fire");
    assert_eq!(start(&ed, "s1")["control"]["label"], "Fire");
}

/// Clear Name, a blank name and the system name all end with the system name shown again, as
/// Device Bindings' Rename does; the same name makes no step.
#[test]
fn clear_name_shows_the_system_name_again() {
    let env = fake();
    let (_files, held) = owner(&env);
    let mut ed = editor(&env);
    assert_eq!(ed.rename_control(STICK, "button 1", "Fire"), "");
    assert_eq!(
        ed.rename_control(STICK, "button 1", "Fire"),
        "",
        "same name: no step"
    );
    assert_eq!(ed.clear_control_name(STICK, "button 1"), "");
    assert_eq!(held.friendly_name_for(STICK, "button:1", "Stick"), "");
    let back = start(&ed, "s1");
    assert_eq!(back["control"]["label"], "Button 1");
    assert!(back["control"].get("renamed").is_none());
    assert_eq!(ed.undo_text(), "Undo Rename Button 1 (Device Bindings)");
    assert_eq!(
        ed.rename_control(STICK, "button 1", "Button 1"),
        "",
        "the system name is no name"
    );
    assert_eq!(held.friendly_name_for(STICK, "button:1", "Stick"), "");
}

/// A name another window set (Device Bindings, Keyboard or Configure Module hand it to the same
/// owner) is drawn when the chart is made again.
#[test]
fn a_name_another_window_set_is_drawn() {
    let env = fake();
    let (_files, held) = owner(&env);
    let mut ed = editor(&env);
    assert_eq!(start(&ed, "s2")["control"]["label"], "X Axis");
    held.set_pending_name(STICK, "axis:1", "Throttle", "Stick");
    ed.refresh();
    let axis = start(&ed, "s2");
    assert_eq!(axis["control"]["label"], "Throttle");
    assert_eq!(axis["control"]["system_label"], "X Axis");
}

/// The Setup tree's row shows the name and says it is renamed (Clear Name is offered only then);
/// a control the owner keeps no name for is not offered a name.
#[test]
fn the_setup_row_shows_the_name_and_says_it_is_renamed() {
    let env = fake();
    let (_files, _held) = owner(&env);
    let mut ed = editor(&env);
    assert_eq!(ed.rename_control(STICK, "button 2", "Hat Fire"), "");
    let setup = parsed(&ed.setup_json());
    let rows: Vec<&Value> = setup["devices"][0]["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .collect();
    let two = rows.iter().find(|r| r["control"] == "button 2").unwrap();
    assert_eq!(two["label"], "Hat Fire");
    assert_eq!(two["renamed"], true);
    assert_eq!(two["nameable"], true);
    let one = rows.iter().find(|r| r["control"] == "button 1").unwrap();
    assert_eq!(one["label"], "Button 1");
    assert_eq!(one["renamed"], false);
}

/// With no owner of names (a program that has not installed the binding pages) or for a control
/// it keeps none for, Rename says so and changes nothing.
#[test]
fn a_control_with_no_owner_of_names_is_refused() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.rename_control(STICK, "button 1", "Fire"), CANT_NAME);
    let (_files, _held) = owner(&env);
    assert_eq!(
        ed.rename_control("f0af472f-8e17-493b-a1eb-7333ee8543f2", "button 1", "Fire"),
        CANT_NAME,
        "the Logical Device's controls are not named here"
    );
    assert_eq!(ed.undo_text(), "Undo");
}
