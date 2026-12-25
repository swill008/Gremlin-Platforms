// SPDX-License-Identifier: GPL-3.0-only

//! LG19 (the user 2026-12-25: "so this wuld need one owner."): Configure Module's names are the
//! one owner's. Old code: the window kept its own copy of a name (`set_friendly` wrote only its
//! rows), showed only its file's names, and a Save of the module file dropped the unsaved ones
//! ("The layout changed elsewhere..."); none of this compiles there (no `driver_input_names`).

use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
use gremlin_core::modules::Claim;
use serde_json::{json, Value};

use super::{hand_over, joins, overlay, with_waiting};
use crate::backends::hardware_layout::{ControlNames, NamedControl};
use crate::backends::held_test_files::MemFiles;
use crate::binding_pages::page_restore::RedrawNotice;
use crate::driver_input_window::{
    apply_claim, hardware_rows, text_or_empty, DeviceInfo, Input, SaveParams,
};

const G: &str = "{11111111-1111-4111-8111-111111111111}";

struct Rig {
    files: Arc<MemFiles>,
    held: Arc<HeldLayouts>,
    names: ControlNames,
}

fn rig() -> Rig {
    let files = Arc::new(MemFiles::default());
    files.write_text(
        G,
        &json!({"name": "Stick", "claim": {"buttons": [1, 3], "friendly": {"button:1": "Trigger"}}})
            .to_string(),
    );
    let (hub, _main) = crate::backends::test_support::hub();
    let held = Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub));
    let names = ControlNames::new(Arc::clone(&held), RedrawNotice::new());
    Rig { files, held, names }
}

fn button3() -> NamedControl {
    NamedControl {
        guid: G.to_owned(),
        key: "button:3".to_owned(),
        device_name: "Stick".to_owned(),
        system: "Button 3".to_owned(),
    }
}

/// Configure Module opened on the stick as `Home` opens it: the file's claim with the owner's
/// waiting names laid over it.
fn open(rig: &Rig) -> Input {
    let doc = rig.files.doc(G, "Stick").unwrap_or_default();
    let mut claim = Claim::read(&doc);
    overlay(&mut claim, &rig.held.waiting_names(G));
    let mut input = Input::new();
    input.begin_load(G, "Stick");
    input.set_rows(hardware_rows(&DeviceInfo::full(Vec::new(), 3, 0), &claim));
    input.take_effects();
    input
}

fn index_of(input: &Input, button: i64) -> i64 {
    input
        .rows
        .iter()
        .position(|r| r.kind == "button" && r.hw_id == button)
        .map(|i| i as i64)
        .expect("the row")
}

fn shown(input: &Input, button: i64) -> String {
    text_or_empty(&input.rows[index_of(input, button) as usize].friendly)
}

/// A rename on the map is what Configure Module shows when it opens, before anything is saved.
#[test]
fn configure_module_shows_a_name_waiting_from_the_map() {
    let rig = rig();
    assert_eq!(shown(&open(&rig), 3), "", "the file has no name for it");
    let _step = rig.names.rename(&button3(), "Fire").unwrap();
    let input = open(&rig);
    assert_eq!(shown(&input, 3), "Fire");
    assert_eq!(shown(&input, 1), "Trigger", "the file's own names stay");
    assert!(joins(&input));
}

/// A rename in Configure Module is the owner's at once: the map's reading of the control (the
/// owner's `name`) and Device Bindings' (`friendly_name_for`) have it before any Save.
#[test]
fn a_configure_module_rename_is_the_maps_at_once() {
    let rig = rig();
    let mut input = open(&rig);
    let at = index_of(&input, 3);
    input.set_friendly(at, "Fire");
    hand_over(&mut input, &*rig.held);
    assert_eq!(rig.names.name(&button3()), "Fire");
    assert_eq!(rig.held.friendly_name_for(G, "button:3", "Stick"), "Fire");
    assert!(rig.held.has_pending(), "unsaved until File > Save Profile");
    // A name already handed over is not handed over again.
    assert!(input.take_name_changes().is_empty());
}

/// The window's Undo (and Redo) of a rename goes through the owner too.
#[test]
fn the_windows_undo_puts_the_old_name_back_with_the_owner() {
    let rig = rig();
    let mut input = open(&rig);
    let at = index_of(&input, 3);
    input.set_friendly(at, "Fire");
    hand_over(&mut input, &*rig.held);
    input.undo();
    hand_over(&mut input, &*rig.held);
    assert_eq!(rig.names.name(&button3()), "");
    assert!(
        !rig.held.has_pending(),
        "back to the file's: nothing is waiting"
    );
    input.redo();
    hand_over(&mut input, &*rig.held);
    assert_eq!(rig.names.name(&button3()), "Fire");
    // Undo of a name the file had: it waits to be removed, then the Undo takes that back.
    let one = index_of(&input, 1);
    input.set_friendly(one, "");
    hand_over(&mut input, &*rig.held);
    assert_eq!(
        rig.names.name(&NamedControl {
            key: "button:1".into(),
            system: "Button 1".into(),
            ..button3()
        }),
        ""
    );
    input.undo();
    hand_over(&mut input, &*rig.held);
    assert_eq!(
        rig.held.friendly_name_for(G, "button:1", "Stick"),
        "Trigger"
    );
}

/// A Configure Module Save writes the waiting names (the map's rename the window never touched
/// too) with its own settings, and the write of the module file drops none of them.
#[test]
fn a_configure_module_save_keeps_and_writes_the_waiting_names() {
    let rig = rig();
    let _step = rig.names.rename(&button3(), "Fire").unwrap();
    let mut input = open(&rig);
    // The person selects Button 2 (a setting of the window's own) and saves.
    let two = index_of(&input, 2);
    input.set_claimed(two, true);
    let save = with_waiting(input.save_input(), &rig.held.waiting_names(G));
    assert!(
        save.edited
            .iter()
            .any(|(k, n)| k == "button:3" && n == "Fire"),
        "{:?}",
        save.edited
    );

    // The store's write, as `update_path` runs it: the held parts before, the file written, the
    // held changes whose file changed under them told.
    let path = rig.files.path(G, "Stick").unwrap();
    let before = rig.held.held_parts_of(&path);
    let mut doc = rig.files.doc(G, "Stick").unwrap();
    let params = SaveParams {
        name: "Stick".into(),
        direction: String::new(),
        guid: G.into(),
        connected: true,
        keyboard: false,
        photo: String::new(),
        remove_image: false,
    };
    apply_claim(&mut doc, &save, &params, &mut |_, _| {}, &|s| s.to_owned());
    let text = Value::Object(doc.clone()).to_string();
    rig.files.write_text(G, &text);
    rig.held.drop_replaced(&before, Some(&text));

    assert_eq!(
        doc["claim"]["friendly"]["button:3"], "Fire",
        "written with the Save"
    );
    assert_eq!(
        rig.held.friendly_name_for(G, "button:3", "Stick"),
        "Fire",
        "the write of the file drops no waiting name"
    );
    rig.held.names_written(G);
    assert!(
        !rig.held.has_pending(),
        "written: nothing waits for File > Save Profile"
    );
}

/// OSC and the Xbox output keep their names in their own files: they do not join.
#[test]
fn only_a_stick_or_the_keyboard_joins() {
    let mut input = Input::new();
    input.begin_load(G, "Stick");
    assert!(joins(&input));
    input.begin_load(gremlin_core::modules::UUID_OSC, "OSC");
    assert!(!joins(&input));
    input.begin_load("", "Stick");
    assert!(!joins(&input));
}
