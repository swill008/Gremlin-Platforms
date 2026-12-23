// SPDX-License-Identifier: GPL-3.0-only

//! What Home's cards ask of the program, over the test-mode runtime (G6, TMP-319): the vJoy
//! "in use elsewhere" answer, the claimed values and the last-change rule, the typing check,
//! the saved divider and the last-line direction rule.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::PathBuf;

use gremlin_core::modules::Claim;
use gremlin_ui::backends::hardware_host::RustHardwareHost;
use gremlin_ui::backends::hidhide::PlacementSplits;
use gremlin_ui::backends::modules::ModulesWorld;
use gremlin_ui::window_placement::BackendStore;

use super::*;
use crate::program_screens::tests::{world, World};
use crate::program_screens::{install_device_names, install_hardware, install_owners, DeviceNames};
use crate::search_health;

struct Parts {
    w: World,
    profile: Arc<ProfileHost>,
    names: DeviceNames,
    owners: Arc<ProgramOwners>,
    hardware: Arc<RustHardwareHost>,
}

fn parts(tag: &str) -> Parts {
    let w = world(tag);
    let slot = search_health::ProfileOwnersSlot::default();
    let profile = search_health::install_program(
        &w.runtime,
        &w.config,
        &w.notices,
        Some(&w.folders),
        &w.clock,
        &slot,
    )
    .expect("the open profile");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let names = install_device_names(&w.runtime, &w.config, &w.notices, &profile, &root)
        .expect("the device names");
    // As the program does (shell/program.rs): the profile's naming rule reads the aliases.
    assert!(slot.set_aliases(Arc::clone(&names.aliases)));
    let owners = install_owners(&w.runtime, &w.notices, &profile).expect("the owners");
    let hardware = install_hardware(
        &w.runtime, &w.notices, &profile, &owners, &w.clock, &w.folders, &root, true,
    )
    .expect("the hardware host");
    Parts {
        w,
        profile,
        names,
        owners,
        hardware,
    }
}

/// A world with its own placement over the program's settings (as `install_modules` builds it).
fn make(p: &Parts, typing: bool) -> ProgramModulesWorld {
    let placement = crate::main_window::AppPlacement {
        config: Arc::clone(&p.w.config),
        main_window: Arc::default(),
    };
    ProgramModulesWorld::new(
        p.w.runtime.engine().expect("engine"),
        Arc::clone(p.w.runtime.devices().expect("devices")),
        Arc::clone(&p.profile),
        Arc::clone(&p.names.aliases),
        Arc::clone(&p.owners),
        Arc::clone(&p.w.notices),
        Arc::clone(p.w.runtime.activity().expect("activity")),
        Arc::clone(&p.hardware),
        p.w.dir.clone(),
        Seams {
            splits: Arc::new(PlacementSplits(Arc::new(BackendStore(Arc::new(placement))))),
            typing: Arc::new(move || typing),
        },
    )
}

/// Fails on old code: the divider was kept in the world's own memory, so a world built later
/// (the next start) read the default again.
#[test]
fn the_home_divider_is_kept_in_the_programs_settings() {
    let p = parts("split");
    assert_eq!(make(&p, false).split_ratio(0.5), 0.5);
    make(&p, false).save_split(0.37).unwrap();
    assert_eq!(make(&p, false).split_ratio(0.5), 0.37);
    p.w.finish();
}

/// Fails on old code: `typing_in_a_text_box` answered false whatever the window held.
#[test]
fn typing_in_a_text_box_asks_the_window_side() {
    let p = parts("typing");
    assert!(make(&p, true).typing_in_a_text_box());
    assert!(!make(&p, false).typing_in_a_text_box());
    p.w.finish();
}

/// Fails on old code: `last_from_hid` answered false for every direction, so an input card
/// never used the module events for its last line.
#[test]
fn only_an_output_card_never_reads_the_hardware_for_its_last_line() {
    let p = parts("direction");
    let w = make(&p, false);
    for direction in ["source", "", "Source", "both"] {
        assert!(w.last_from_hid(direction), "{direction:?}");
    }
    for direction in ["dest", "target", "output", " Output "] {
        assert!(!w.last_from_hid(direction), "{direction:?}");
    }
    p.w.finish();
}

/// Fails on old code: `vjoy_in_use_elsewhere` answered false, so "vJoy in use by another
/// program" never showed on a vJoy card.
#[test]
fn a_vjoy_another_program_holds_shows_on_its_card() {
    let p = parts("elsewhere");
    let w = make(&p, false);
    assert!(!w.vjoy_in_use_elsewhere(1));
    p.w.runtime
        .engine()
        .expect("engine")
        .test_fakes()
        .vjoy
        .set_busy(1, true);
    assert!(w.vjoy_in_use_elsewhere(1));
    // Not a vJoy number: no.
    assert!(!w.vjoy_in_use_elsewhere(-1));
    assert!(!w.vjoy_in_use_elsewhere(0));
    p.w.finish();
}

/// Fails on old code: `vjoy_state` answered null and `dest_last_change` none, so the line of
/// the last output change stayed empty. Nothing is held outside a Run, so the state is empty
/// (a viewer never opens a device); the snapshot's text is the triples `dest_poll` keeps.
#[test]
fn the_output_state_and_its_last_change_travel_as_triples() {
    let p = parts("state");
    let w = make(&p, false);
    let claim = Claim {
        buttons: [1].into(),
        axes: [1].into(),
        ..Claim::default()
    };
    assert_eq!(w.vjoy_state(1, &claim), json!([]));
    let before = state_json(&[(Kind::Axis, 1, 0.0), (Kind::Button, 1, 0.0)]);
    assert_eq!(before, json!([["axis", 1, 0.0], ["button", 1, 0.0]]));
    let after = state_json(&[(Kind::Axis, 1, 0.0), (Kind::Button, 1, 1.0)]);
    assert_eq!(
        w.dest_last_change(&before, &after),
        Some(("button".to_owned(), 1))
    );
    // `dest_poll` gives `{}` for no earlier snapshot: no change.
    assert_eq!(w.dest_last_change(&json!({}), &after), None);
    assert_eq!(w.dest_last_change(&after, &json!([])), None);
    p.w.finish();
}

// ---- GAP-IMPORT: Import from, Undo, Delete File, Delete Device and Start Fresh ------------------

use gremlin_core::device_pack::PackStore;
use gremlin_core::event::InputType;
use gremlin_core::profile_model::InputKey;
use serde_json::json;

use gremlin_ui::device_map::delete::DeleteEnv;

use crate::library_wiring::ProgramLibrary;
use crate::modules_world::store_calls::{DeleteWorld, StoreParts};
use crate::program_screens::{install_history_library, HistoryLibraryParts};

/// Home's world with the Device Library installed and the store slots wired to it, and the
/// fake stick every test acts on: (its name, its id).
fn homed(tag: &str) -> (Parts, ProgramLibrary, ProgramModulesWorld, String, String) {
    let p = parts(tag);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let history = p.w.runtime.history().expect("History");
    let library = install_history_library(HistoryLibraryParts {
        runtime: &p.w.runtime,
        config: &p.w.config,
        notices: &p.w.notices,
        folders: &p.w.folders,
        clock: &p.w.clock,
        profile: Arc::clone(&p.profile),
        aliases: Arc::clone(&p.names.aliases),
        owners: Arc::clone(&p.owners),
        install_root: &root,
        version: "1.2.3",
        modules: p.w.dir.join("modules"),
        test_mode: true,
    })
    .expect("the library");
    let world = make(&p, false).with_store(StoreParts::new(
        Arc::clone(&library.store),
        Arc::clone(&library.host),
        Arc::clone(&history.history),
    ));
    let (name, guid) = library.store.live_names().remove(0);
    // The stick's folder holds its id, as the store writes it (rules check MODULES-NO-ID).
    let id_file = module_path(&library, &name, &guid).with_file_name("device.json");
    std::fs::create_dir_all(id_file.parent().unwrap()).unwrap();
    std::fs::write(
        &id_file,
        json!({ "id": gremlin_core::modules::stored_guid_key(&guid) }).to_string(),
    )
    .unwrap();
    (p, library, world, name, guid)
}

fn module_path(library: &ProgramLibrary, name: &str, guid: &str) -> PathBuf {
    PackStore::module_file(&*library.store, name, guid)
}

fn put_module(path: &std::path::Path, doc: &Value) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, doc.to_string()).unwrap();
    // A device folder holds its id too (rules check MODULES-NO-ID): the folder's own name.
    let id_file = path.with_file_name("device.json");
    if !id_file.exists() {
        let id = path
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy();
        std::fs::write(id_file, json!({ "id": id }).to_string()).unwrap();
    }
}

fn text(value: Value) -> String {
    value.as_str().expect("the slot answers text").to_owned()
}

/// Fails on old code: every store slot answered null, so the list of folders to import from
/// was empty, Import said nothing, and Undo never existed.
#[test]
fn import_from_copies_another_devices_file_and_undo_puts_things_back() {
    let (p, library, world, name, guid) = homed("import");
    let other =
        p.w.dir
            .join("modules")
            .join("Other Pad")
            .join("module.json");
    put_module(
        &other,
        &json!({"kind": "control.hardware", "device": "Other Pad", "claim": {}, "nodes": []}),
    );
    let choices = world.store_call("module_file_names", &[&name, &guid]);
    assert!(
        choices.as_array().unwrap().contains(&json!("Other Pad")),
        "{choices:?}"
    );
    let said = text(world.store_call("import_module_file", &[&name, &guid, "Other Pad", "source"]));
    assert!(said.starts_with("Imported into "), "{said}");
    assert!(
        said.contains("The chosen file was left where it was."),
        "{said}"
    );
    let dest = module_path(&library, &name, &guid);
    let written: Value = serde_json::from_slice(&std::fs::read(&dest).unwrap()).unwrap();
    assert_eq!(written["device"], json!(name));
    assert!(other.is_file(), "the chosen file stays");
    assert_eq!(
        world.store_call("import_can_undo", &[&name, &guid]),
        json!(true)
    );
    assert_eq!(
        text(world.store_call("undo_last_import", &[&name, &guid])),
        "Undone. The new module file was removed."
    );
    assert!(!dest.exists());
    assert_eq!(
        world.store_call("import_can_undo", &[&name, &guid]),
        json!(false)
    );
    // Keeping an import (OK in its notice) drops its Undo.
    world.store_call("import_module_file", &[&name, &guid, "Other Pad", "source"]);
    assert_eq!(world.store_call("import_can_undo", &["", ""]), json!(true));
    world.store_call("drop_import_undo", &[&name, &guid]);
    assert_eq!(world.store_call("import_can_undo", &["", ""]), json!(false));
    p.w.finish();
}

/// Fails on old code: the refusals were never said (the answer was null, an empty message).
#[test]
fn import_from_says_why_it_cannot() {
    let (p, _library, world, name, guid) = homed("import-refuse");
    let said = text(world.store_call(
        "import_module_file",
        &[&name, &guid, "No such folder", "source"],
    ));
    assert_eq!(said, "That file couldn't be read.");
    put_module(
        &p.w.dir.join("modules").join("Not Mine").join("module.json"),
        &json!({"kind": "something else"}),
    );
    let said = text(world.store_call("import_module_file", &[&name, &guid, "Not Mine", "source"]));
    assert_eq!(said, "That file isn't a module file.");
    assert_eq!(
        text(world.store_call("undo_last_import", &[&name, &guid])),
        "There's nothing to undo."
    );
    p.w.finish();
}

/// Fails on old code: the preview was null, so the Delete Device dialog had nothing to show.
#[test]
fn delete_preview_tells_what_delete_device_will_do() {
    let (p, library, world, name, guid) = homed("preview");
    let preview = |world: &ProgramModulesWorld| -> Value {
        serde_json::from_str(&text(world.store_call("delete_preview", &[&name, &guid]))).unwrap()
    };
    let before = preview(&world);
    assert_eq!(before["name"], json!(name));
    assert_eq!(before["running"], json!(false));
    assert_eq!(before["canPack"], json!(false));
    assert_eq!(
        before["listed"],
        json!(true),
        "a plugged-in stick stays listed"
    );
    assert_eq!(before["keepModule"], json!(false));
    put_module(
        &module_path(&library, &name, &guid),
        &json!({"kind": "control.hardware", "device": name}),
    );
    assert_eq!(preview(&world)["canPack"], json!(true));
    p.w.finish();
}

/// Whether the Library holds an automatic copy.
fn autosave_kept(library: &ProgramLibrary) -> bool {
    library
        .host
        .library()
        .devices()
        .iter()
        .flat_map(|row| row.setups.iter())
        .any(|setup| setup.origin == "autosave")
}

/// Fails on old code: Delete File and Delete Device answered null, so nothing said why the
/// automatic copy failed. A damaged Library list refuses both (the old program's autosave), and
/// nothing is deleted.
#[test]
fn a_damaged_library_list_refuses_both_deletes_and_deletes_nothing() {
    let (p, library, world, name, guid) = homed("delete-refused");
    let path = module_path(&library, &name, &guid);
    put_module(&path, &json!({"kind": "control.hardware", "device": name}));
    std::fs::write(p.w.folders.library_dir().join("library.json"), "{ broken").unwrap();
    let said = text(world.store_call("delete_module_file", &[&name, &guid]));
    assert!(
        said.starts_with("The module file wasn't deleted. The autosave couldn't be kept"),
        "{said}"
    );
    let answer: Value =
        serde_json::from_str(&text(world.store_call("delete_device", &[&name, &guid]))).unwrap();
    assert_eq!(answer["ok"], json!(false));
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .starts_with("The device wasn't deleted. The autosave couldn't be kept"),
        "{answer}"
    );
    assert!(
        path.is_file(),
        "nothing is deleted when the copy can't be kept"
    );
    p.w.finish();
}

/// Fails on old code: Delete File answered null (no message, and nothing was kept or deleted).
/// The automatic copy comes first: the file goes only when the copy was kept.
#[test]
fn delete_file_keeps_an_automatic_copy_first_and_leaves_the_pictures() {
    let (p, library, world, name, guid) = homed("delete-file");
    let path = module_path(&library, &name, &guid);
    put_module(&path, &json!({"kind": "control.hardware", "device": name}));
    let picture = path.parent().unwrap().join("pictures").join("keep.png");
    put_module(&picture, &json!({}));
    // The stick has a module file, so the automatic copy is made over it and is kept.
    assert_eq!(
        text(world.store_call("delete_module_file", &[&name, &guid])),
        ""
    );
    assert!(!path.exists(), "the module file is deleted");
    assert!(picture.is_file(), "the pictures stay (03 Q14)");
    assert!(autosave_kept(&library), "an autosave is in the Library");
    p.w.finish();
}

/// Fails on old code: Delete Device answered null, so the dialog read nothing and the device
/// stayed whatever the user chose.
#[test]
fn delete_device_removes_the_folder_after_the_automatic_copy() {
    let (p, library, world, name, guid) = homed("delete-device");
    let path = module_path(&library, &name, &guid);
    put_module(&path, &json!({"kind": "control.hardware", "device": name}));
    let folder = path.parent().unwrap().to_path_buf();
    let answer: Value =
        serde_json::from_str(&text(world.store_call("delete_device", &[&name, &guid]))).unwrap();
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert!(!folder.exists(), "the device's whole folder goes");
    assert!(autosave_kept(&library), "an autosave is in the Library");
    assert_eq!(answer["autosaved"], json!(true));
    assert_eq!(answer["listed"], json!(true));
    assert_eq!(
        answer["stub"],
        json!(true),
        "a plugged-in stick keeps a card"
    );
    assert_eq!(answer["profileSaved"], json!(true));
    // An empty name is refused at once.
    let none: Value =
        serde_json::from_str(&text(world.store_call("delete_device", &["  ", ""]))).unwrap();
    assert_eq!(none, json!({"ok": false, "error": "Choose a device."}));
    p.w.finish();
}

/// Fails on old code: the dialog, the notice and the History group said the module/driver name
/// of a renamed stick; they say the user's name (the one naming rule, 02 S151).
#[test]
fn delete_device_says_the_users_name_for_a_renamed_stick() {
    let (p, library, world, name, guid) = homed("delete-alias");
    let key = gremlin_core::modules::stored_guid_key(&guid);
    p.names.aliases.set_alias(&key, "Ace Stick").unwrap();
    let preview: Value =
        serde_json::from_str(&text(world.store_call("delete_preview", &[&name, &guid]))).unwrap();
    assert_eq!(preview["name"], json!("Ace Stick"), "{preview}");
    let parts = world.store.as_ref().expect("the store");
    assert_eq!(
        DeleteWorld::new(&world, parts).shown_name(&guid, &name),
        "Ace Stick"
    );
    let path = module_path(&library, &name, &guid);
    put_module(&path, &json!({"kind": "control.hardware", "device": name}));
    let answer: Value =
        serde_json::from_str(&text(world.store_call("delete_device", &[&name, &guid]))).unwrap();
    assert_eq!(answer["ok"], json!(true), "{answer}");
    assert_eq!(answer["name"], json!("Ace Stick"), "{answer}");
    let history = p.w.runtime.history().expect("History");
    for entry in history.history.entries(Some("modules")) {
        if let Some(title) = entry.get("title").and_then(Value::as_str) {
            if title.starts_with("Deleted ") {
                assert_eq!(title, "Deleted Ace Stick");
            }
        }
    }
    p.w.finish();
}

/// Fails on old code: there was no drop profile wires, so a deleted device's wires stayed
/// in the open profile. The device's inputs leave, and an input with no actions leaves on
/// every device (prune empty inputs); the profile is left unsaved.
#[test]
fn delete_device_takes_the_devices_wires_out_of_the_open_profile() {
    let (p, library, world, name, guid) = homed("drop-wires");
    let uid = gremlin_core::device_pack::parse_guid(&guid).expect("the fake stick's id");
    let own = InputKey::new(&uid, InputType::JoystickButton, 1, "Default");
    let other = InputKey::new(
        "11111111-2222-3333-4444-555555555555",
        InputType::JoystickButton,
        2,
        "Default",
    );
    p.profile.with_open(|m| {
        m.get_or_create_input(&own);
        m.get_or_create_input(&other);
    });
    let parts = world.store.as_ref().expect("the store parts");
    DeleteWorld::new(&world, parts).drop_profile_wires(&name, &guid);
    p.profile.with_open(|m| {
        assert!(m.input(&own).is_none(), "the device's input left");
        assert!(m.input(&other).is_none(), "an input with no actions left");
        // The device's key is removed itself: no empty group stays (not only its inputs).
        assert!(
            !m.device_order().contains(&uid.as_str()),
            "the device's group left the profile"
        );
        assert!(
            !m.device_order()
                .contains(&"11111111-2222-3333-4444-555555555555"),
            "a group left empty by the prune leaves too"
        );
    });
    drop(library);
    p.w.finish();
}

/// Fails on old code: Start Fresh answered null (no copy, and the damaged file stayed).
#[test]
fn start_fresh_sets_a_damaged_file_aside_and_leaves_a_good_one() {
    let (p, library, world, name, guid) = homed("fresh");
    let path = module_path(&library, &name, &guid);
    put_module(&path, &json!({"kind": "control.hardware", "device": name}));
    assert_eq!(text(world.store_call("start_fresh", &[&name, &guid])), "");
    assert!(path.is_file(), "a good file stays");
    std::fs::write(&path, "{ broken").unwrap();
    let copy = text(world.store_call("start_fresh", &[&name, &guid]));
    assert!(copy.contains("module.json.bad-"), "{copy}");
    assert!(!path.exists(), "the damaged file moved");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "{ broken");
    p.w.finish();
}

/// D-OFFLINE-EDIT (03 S151). Fails on the old code: `device_info` read only the plugged-in
/// list, so an unplugged stick opened Module Setup with no rows at all.
#[test]
fn an_unplugged_stick_lists_what_its_folder_keeps() {
    let p = parts("offline-info");
    let folder = p.w.dir.join("modules").join("Old Stick");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("device.json"),
        r#"{"format": 1, "id": "AAAAAAAA-0000-4000-8000-000000000001", "name": "Old Stick",
            "controls": {"buttons": 4, "axes": 3, "hats": 1, "axisIds": [1, 2, 6]}}"#,
    )
    .unwrap();
    std::fs::write(
        folder.join("module.json"),
        r#"{"kind": "control.hardware", "device": "Old Stick",
            "claim": {"buttons": [2], "axes": [2], "hats": [], "keys": [], "friendly": {}}}"#,
    )
    .unwrap();
    let w = make(&p, false);
    let info = w
        .device_info("{AAAAAAAA-0000-4000-8000-000000000001}", "Old Stick")
        .expect("a device with a module");
    // Every axis it has, selected or not, with the gap in their numbers.
    assert_eq!(info.axis_ids, vec![1, 2, 6]);
    assert_eq!(info.button_ids, vec![1, 2, 3, 4]);
    assert_eq!(info.hat_ids, vec![1]);
    assert!(info.complete);
    // A device that is neither plugged in nor set up here has no list.
    assert!(w
        .device_info("{BBBBBBBB-0000-4000-8000-000000000002}", "Never Seen")
        .is_none());
    p.w.finish();
}

/// Fails on the old code: `wires`, `cant_send_bindings` and `vjoy_uses` each copied the open
/// profile and walked its usages (three copies and three walks for one card build, and
/// `vjoy_uses` asked `wires` on top). The world now has one walk (`usage_report`) and the
/// three answers come from it. A source scan, like the other guards: the world's code has one
/// usage walk, one copy of the profile, and the other two answers do not walk.
#[test]
fn the_cards_world_walks_the_usages_once_per_report() {
    let source = include_str!("../modules_world.rs");
    let code = source.split("#[cfg(test)]").next().unwrap_or(source);
    assert_eq!(code.matches("iter_usages(").count(), 1, "one usage walk");
    assert_eq!(
        code.matches(".with_open(").count(),
        1,
        "one copy of the profile"
    );
    assert_eq!(
        code.matches("main_health::cant_send_bindings(").count(),
        0,
        "can't-send comes from the walk's refs"
    );
    for answer in ["fn wires(", "fn cant_send_bindings(", "fn vjoy_uses("] {
        let at = code.find(answer).expect(answer);
        let body: String = code[at..].lines().take(4).collect::<Vec<_>>().join("\n");
        assert!(body.contains("self.usage_report("), "{answer}: {body}");
    }
}
