// SPDX-License-Identifier: GPL-3.0-only

//! Finding a stick's module folder by id and by name.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::{doc, stick, temp_folder, write_module, STICK};
use crate::event::{InputId, InputType, UUID_KEYBOARD, UUID_LOGICAL_DEVICE};
use crate::modules::files::numbered;
use crate::modules::{
    find_device_dir, fits_stick, folder_name_for, guid_key, known_controls, numbered_folder_name,
    read_folders, read_modules, stored_guid_key, Claim, ConnectedDevice, DeviceContext, DeviceDir,
    FolderEntry, GateSources, InputGate, InputModules, Kind, KnownControls, ID_FILE, MODULE_FILE,
    UUID_OSC, UUID_XBOX_TAB,
};

pub(super) fn entry(name: &str, id: &str) -> FolderEntry {
    FolderEntry {
        path: PathBuf::from(name),
        name: name.to_owned(),
        id: id.to_owned(),
        shown: String::new(),
    }
}

/// Fails on the old code: `numbered_folder_name` did not exist, so a stick whose folder is
/// "Pilot (2)" because another device has "Pilot" kept the plain name (02 S13).
#[test]
fn a_numbered_folder_names_its_stick_only_when_another_device_has_the_plain_name() {
    let one = "7E570001-0001-7E57-7E57-000000000001";
    let two = "7E570002-0002-7E57-7E57-000000000002";
    let both = [entry("Pilot", one), entry("Pilot (2)", two)];
    assert_eq!(
        numbered_folder_name(&both, two, "Pilot").as_deref(),
        Some("Pilot (2)")
    );
    // The first stick, and a stick with no folder, keep their names.
    assert_eq!(numbered_folder_name(&both, one, "Pilot"), None);
    assert_eq!(
        numbered_folder_name(&both, "7E57FFFF-0000-0000-0000-000000000000", "Pilot"),
        None
    );
    // Alone (02 S15): nothing else has the plain name, so the stick is not renamed here
    // (its stored twin name stays, 02 S16).
    assert_eq!(numbered_folder_name(&both[1..], two, "Pilot"), None);
    // A driver name that itself ends in "(2)", and an alias: not numbered again.
    let own = [entry("Gadget", one), entry("Gadget (2)", two)];
    assert_eq!(numbered_folder_name(&own, two, "Gadget (2)"), None);
    assert_eq!(numbered_folder_name(&both, two, "Throttle"), None);
    // Two folders already numbered keep their numbers.
    let three = [entry("Pilot", one), entry("Pilot (3)", two)];
    assert_eq!(
        numbered_folder_name(&three, two, "Pilot").as_deref(),
        Some("Pilot (3)")
    );
}

// runtime._bind_live_physical: a connected stick found by its folder's name when its id
// is new; none found, nothing passes.
#[test]
fn a_stick_with_a_new_id_finds_its_folder_by_name() {
    let folder = temp_folder("by-name");
    write_module(
        &folder,
        "Test Stick",
        json!({"device": "Test Stick", "claim": {"buttons": [2]}}),
        None,
    );
    let modules = read_modules(&folder);
    let gate = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![stick()],
            ..GateSources::default()
        },
    );
    assert!(gate.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
    let other = InputGate::build(
        &modules,
        &GateSources {
            sticks: vec![ConnectedDevice {
                guid: STICK.into(),
                name: "Other".into(),
            }],
            ..GateSources::default()
        },
    );
    assert!(!other.allows(STICK, InputType::JoystickButton, &InputId::Index(2)));
    let _ = fs::remove_dir_all(&folder);
}

// ---- Device folder lookup (store.device_dir) ----

pub(super) const OTHER: &str = "11111111-a8f5-11f1-8003-444553540000";

pub(super) fn put_folder(base: &Path, folder: &str, id: &str, shown: &str, module: Option<Value>) {
    let dir = base.join(folder);
    fs::create_dir_all(&dir).unwrap();
    if !id.is_empty() {
        fs::write(
            dir.join(ID_FILE),
            json!({"format": 1, "id": id, "name": shown}).to_string(),
        )
        .unwrap();
    }
    if let Some(module) = module {
        fs::write(dir.join(MODULE_FILE), module.to_string()).unwrap();
    }
}

pub(super) fn dir_name(found: DeviceDir<'_>) -> String {
    match found {
        DeviceDir::Existing(f) => f.name.clone(),
        DeviceDir::New(name) => format!("(new) {name}"),
    }
}

pub(super) fn connected(name: &str, guid: &str) -> ConnectedDevice {
    ConnectedDevice {
        guid: guid.to_owned(),
        name: name.to_owned(),
    }
}

/// Stores a stick's real numbers in a folder's id file, as the program does.
pub(super) fn store_controls(
    base: &Path,
    folder: &str,
    id: &str,
    shown: &str,
    counts: (u64, u64, u64),
) {
    fs::write(
        base.join(folder).join(ID_FILE),
        json!({"format": 1, "id": id, "name": shown,
               "controls": {"buttons": counts.0, "axes": counts.1, "hats": counts.2}})
        .to_string(),
    )
    .unwrap();
}

pub(super) fn dir_for(base: &Path, ctx: &DeviceContext, name: &str, guid: &str) -> String {
    dir_name(find_device_dir(&read_folders(base), ctx, name, guid))
}

/// 03 S151: the controls of a stick that isn't plugged in, from its folder. The stored axis
/// ids win; without them the list is whole only when no other axes are possible; with no
/// numbers at all it is what the module file selects and names, never more.
#[test]
fn an_unplugged_sticks_controls_come_from_its_folder() {
    let base = temp_folder("known");
    let a = stored_guid_key(STICK);
    let doc = json!({"device": "Stick", "claim": {"buttons": [1, 4], "axes": [1, 7],
                     "hats": [], "friendly": {"button:9": "Eject"}}});
    put_folder(&base, "Stick", &a, "Stick", Some(doc));
    let folder = base.join("Stick");
    let only = known_controls(&folder);
    assert_eq!(
        (only.axes, only.buttons, only.hats, only.complete),
        (vec![1, 7], vec![1, 4, 9], vec![], false)
    );
    // Three axes, two selected: which the third is isn't known.
    store_controls(&base, "Stick", &a, "Stick", (12, 3, 1));
    let part = known_controls(&folder);
    assert_eq!((part.axes, part.complete), (vec![1, 7], false));
    assert_eq!((part.buttons.len(), part.hats), (12, vec![1]));
    // As many as are selected, or all eight: no doubt.
    store_controls(&base, "Stick", &a, "Stick", (12, 2, 1));
    assert_eq!(
        known_controls(&folder),
        KnownControls::full(vec![1, 7], 12, 1)
    );
    store_controls(&base, "Stick", &a, "Stick", (12, 8, 1));
    assert_eq!(
        known_controls(&folder),
        KnownControls::full((1..=8).collect(), 12, 1)
    );
    // Stored ids.
    fs::write(
        folder.join(ID_FILE),
        json!({"format": 1, "id": a, "name": "Stick", "controls":
               {"buttons": 12, "axes": 3, "hats": 1, "axisIds": [1, 2, 7]}})
        .to_string(),
    )
    .unwrap();
    assert_eq!(
        known_controls(&folder),
        KnownControls::full(vec![1, 2, 7], 12, 1)
    );
    // A selected or named control the stored numbers leave out is listed all the same.
    store_controls(&base, "Stick", &a, "Stick", (3, 8, 1));
    assert_eq!(known_controls(&folder).buttons, vec![1, 2, 3, 4, 9]);
}

/// 03 S150: an edit of a stick that isn't plugged in never goes to the folder of a connected
/// stick of the same name: by the numbered name its windows use, and by the plain name with
/// its twin name kept.
#[test]
fn an_unplugged_twins_folder_is_never_the_connected_twins() {
    let base = temp_folder("dir-off-twin");
    let here = stored_guid_key(STICK);
    let away = stored_guid_key(OTHER);
    let doc = || Some(json!({"device": "Pilot", "claim": {"buttons": [1]}}));
    put_folder(&base, "Pilot", &here, "Pilot", doc());
    put_folder(&base, "Pilot (2)", &away, "Pilot (2)", doc());
    let mut ctx = DeviceContext {
        sticks: vec![connected("Pilot", &here)],
        ..DeviceContext::default()
    };
    assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
    let folders = read_folders(&base);
    assert_eq!(
        numbered_folder_name(&folders, &away, "Pilot").as_deref(),
        Some("Pilot (2)")
    );
    ctx.twins.insert(away.clone(), "Pilot (2)".into());
    assert_eq!(dir_for(&base, &ctx, "Pilot (2)", &away), "Pilot (2)");
    assert_eq!(dir_for(&base, &ctx, "Pilot", &away), "Pilot (2)");
}

/// GC-MODULES-2-1 (list 10, 03 S109), through `find_device_dir`: a stick with a new id takes
/// a folder by its name only when the folder's own stick is unplugged and its real numbers
/// of buttons, axes and hats are the same; a folder that stored none is refused only for a
/// control it claims or names that the stick doesn't have.
#[test]
fn a_folder_of_another_stick_is_taken_by_name_only_when_it_fits() {
    let base = temp_folder("dir-fits");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    // The leftover folder of a 64-button stick, with its numbers stored.
    let big =
        json!({"device": "Test Stick", "claim": {"buttons": [1, 64], "axes": [1], "hats": []}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(big));
    store_controls(&base, "Test Stick", &a, "Test Stick", (64, 6, 2));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &new)],
        ..DeviceContext::default()
    };
    // A new 4-button stick of the same name: not its folder.
    ctx.counts.insert(guid_key(&new), (4, 1, 0));
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &new),
        "(new) Test Stick (2)"
    );
    // A new 64-button stick: the same numbers take the folder.
    ctx.counts.insert(guid_key(&new), (64, 6, 2));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
    // The folder's own stick plugged in: never taken, whatever the numbers.
    ctx.sticks.push(connected("Test Stick", &a));
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &new),
        "(new) Test Stick (2)"
    );
}

/// The same stick comes back with a new id and the user had cleared controls in its
/// module file: its numbers are the stored ones, so it keeps its folder.
#[test]
fn a_stick_with_a_new_id_and_unticked_controls_keeps_its_folder() {
    let base = temp_folder("dir-unticked");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    let few =
        json!({"device": "Test Stick", "claim": {"buttons": [1, 2], "axes": [1], "hats": []}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(few));
    store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &new)],
        ..DeviceContext::default()
    };
    ctx.counts.insert(guid_key(&new), (12, 4, 1));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &new), "Test Stick");
}

/// Two identical sticks plugged in: the second one doesn't take the first one's folder.
#[test]
fn two_identical_sticks_each_get_their_own_folder() {
    let base = temp_folder("dir-identical");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "Test Stick", &a, "Test Stick", None);
    store_controls(&base, "Test Stick", &a, "Test Stick", (12, 4, 1));
    let mut ctx = DeviceContext {
        sticks: vec![connected("Test Stick", &a), connected("Test Stick", &b)],
        ..DeviceContext::default()
    };
    ctx.counts.insert(guid_key(&a), (12, 4, 1));
    ctx.counts.insert(guid_key(&b), (12, 4, 1));
    assert_eq!(dir_for(&base, &ctx, "Test Stick", &a), "Test Stick");
    assert_eq!(
        dir_for(&base, &ctx, "Test Stick", &b),
        "(new) Test Stick (2)"
    );
}

/// A folder that stored no numbers: it fits unless it claims or names a control the stick
/// doesn't have; one with no id of its own always fits; a stick whose numbers aren't known
/// can't contradict.
#[test]
fn a_folder_without_stored_numbers_is_refused_only_for_a_missing_control() {
    let base = temp_folder("dir-claims");
    let a = stored_guid_key(STICK);
    let new = stored_guid_key(OTHER);
    let claim = json!({"device": "Test Stick", "claim": {"buttons": [1, 64]}});
    put_folder(&base, "Test Stick", &a, "Test Stick", Some(claim));
    put_folder(
        &base,
        "Named",
        &stored_guid_key(UUID_OSC),
        "Named",
        Some(json!({"claim": {"friendly": {"hat:2": "Top"}}})),
    );
    put_folder(&base, "Idless", "", "Idless", None);
    let folders = read_folders(&base);
    let by = |name: &str| folders.iter().find(|f| f.name == name).unwrap();
    let mut ctx = DeviceContext::default();
    ctx.counts.insert(guid_key(&new), (4, 1, 1));
    assert!(
        !fits_stick(by("Test Stick"), &ctx, &new),
        "claims Button 64"
    );
    assert!(!fits_stick(by("Named"), &ctx, &new), "names Hat 2");
    assert!(fits_stick(by("Idless"), &ctx, &new));
    ctx.counts.insert(guid_key(&new), (64, 1, 2));
    assert!(fits_stick(by("Test Stick"), &ctx, &new));
    assert!(fits_stick(by("Named"), &ctx, &new));
    assert!(fits_stick(
        by("Test Stick"),
        &DeviceContext::default(),
        &new
    ));
}

// A renamed device finds its folder by id; a stale id does not pull in another device's
// folder; no id match falls back to the shown name; a folder of the name holding another id
// is not taken.
#[test]
fn a_devices_folder_is_found_by_its_id_then_its_name() {
    let base = temp_folder("dir-first");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "VKB EVO OT L", &a, "VKB EVO OT L", None);
    let folders = read_folders(&base);
    let none = DeviceContext::default();
    // Saved under the old name; Windows now reports a new name.
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "VKBsim Gladiator EVO OT L",
            &a
        )),
        "VKB EVO OT L"
    );
    fs::remove_dir_all(base.join("VKB EVO OT L")).unwrap();

    // Stick A's folder still holds the name Windows gave it before (so the id match is
    // not the device's "own": its name differs, as after a Windows rename).
    put_folder(&base, "Stick A", &a, "Old Stick A", None);
    put_folder(&base, "Stick B", &b, "Stick B", None);
    let folders = read_folders(&base);
    let both = DeviceContext {
        sticks: vec![connected("Stick A", &a), connected("Stick B", &b)],
        ..DeviceContext::default()
    };
    // Stick B passed with Stick A's id: Stick B keeps its own folder.
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Stick B", &a)),
        "Stick B"
    );
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Stick A", &a)),
        "Stick A"
    );
    // No id: the folder named after the device.
    assert_eq!(
        dir_name(find_device_dir(&folders, &none, "Stick A", "")),
        "Stick A"
    );
    // A device with no folder yet: the name it would get, not made (S54).
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "New Stick",
            "22222222-a8f5-11f1-8003-444553540000"
        )),
        "(new) New Stick"
    );
    // S132: same shown name, another id -> "<name> (2)".
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &none,
            "Stick A",
            "22222222-a8f5-11f1-8003-444553540000"
        )),
        "(new) Stick A (2)"
    );
    // The stale-id filter: another id while a device of this name is connected is
    // dropped, so the folder named after the device is used.
    let only_a = DeviceContext {
        sticks: vec![connected("Stick A", &a)],
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(
            &folders,
            &only_a,
            "Stick A",
            "99999999-0000-0000-0000-000000000000"
        )),
        "Stick A"
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn twins_find_their_own_folders() {
    let base = temp_folder("dir-twins");
    let a = stored_guid_key(STICK);
    let b = stored_guid_key(OTHER);
    put_folder(&base, "Test Stick", &a, "Test Stick", None);
    put_folder(&base, "Test Stick (2)", &b, "Test Stick (2)", None);
    let folders = read_folders(&base);
    let twins = HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]);
    let both = DeviceContext {
        sticks: vec![
            connected("Test Stick", &STICK.to_uppercase()),
            connected("Test Stick", &b),
        ],
        twins: twins.clone(),
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Test Stick", &a)),
        "Test Stick"
    );
    assert_eq!(
        dir_name(find_device_dir(&folders, &both, "Test Stick", &b)),
        "Test Stick (2)"
    );
    assert_eq!(both.shown_name_of("Test Stick", &b), "Test Stick (2)");
    // The unplugged twin finds its own folder, never the other's (10 S41).
    let one_left = DeviceContext {
        sticks: vec![connected("Test Stick", &a)],
        twins,
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &one_left, "Test Stick", &b)),
        "Test Stick (2)"
    );
    // The twin name only counts while its base name still matches (02 S16).
    let renamed = DeviceContext {
        sticks: vec![connected("Other Name", &b)],
        twins: HashMap::from([(b.clone(), "Test Stick (2)".to_owned())]),
        ..DeviceContext::default()
    };
    assert_eq!(renamed.shown_name_of("Other Name", &b), "Other Name");
    let _ = fs::remove_dir_all(&base);
}

// A scan after an outside name change syncs the folder:
// a folder named after the device's alias is used while it holds no id.
#[test]
fn an_alias_names_the_devices_folder() {
    let base = temp_folder("dir-alias");
    let a = stored_guid_key(STICK);
    put_folder(&base, "Renamed Outside", "", "", None);
    let folders = read_folders(&base);
    let plain = DeviceContext {
        sticks: vec![connected("Test Stick", &a)],
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_name(find_device_dir(&folders, &plain, "Test Stick", &a)),
        "(new) Test Stick"
    );
    let aliased = DeviceContext {
        aliases: HashMap::from([(STICK.to_owned(), " Renamed Outside ".to_owned())]),
        ..plain
    };
    assert_eq!(aliased.shown_name_of("Test Stick", &a), "Renamed Outside");
    assert_eq!(
        dir_name(find_device_dir(&folders, &aliased, "Test Stick", &a)),
        "Renamed Outside"
    );
    let _ = fs::remove_dir_all(&base);
}

// Device folders (id_key / shown_name_of): the built-ins have fixed ids and names.
#[test]
fn built_in_devices_have_fixed_ids_and_names() {
    let ctx = DeviceContext::default();
    assert_eq!(ctx.id_key("Keyboard", ""), stored_guid_key(UUID_KEYBOARD));
    assert_eq!(ctx.id_key("osc", ""), stored_guid_key(UUID_OSC));
    assert_eq!(
        ctx.id_key("Logical Device", ""),
        stored_guid_key(UUID_LOGICAL_DEVICE)
    );
    assert_eq!(ctx.id_key("vJoy 1", ""), "name:vjoy_1");
    assert_eq!(
        ctx.id_key("Xbox 360 Controller", ""),
        stored_guid_key(UUID_XBOX_TAB)
    );
    assert_eq!(ctx.id_key("Test Stick", STICK), stored_guid_key(STICK));
    assert_eq!(ctx.id_key("Test Stick", ""), "name:test_stick");
    assert_eq!(ctx.shown_name_of("keyboard", ""), "Keyboard");
    assert_eq!(ctx.shown_name_of("vJoy 2", ""), "vJoy 2");
    assert_eq!(folder_name_for("CON"), "CON_");
    assert_eq!(folder_name_for("Cache"), "Cache_");
    assert_eq!(folder_name_for("a:b."), "a_b_");
    assert_eq!(numbered("Stick", 2), "Stick (2)");
}

// The gate and the curves find a stick's module through the same lookup.
#[test]
fn the_gate_uses_twin_names_and_aliases() {
    let base = temp_folder("gate-lookup");
    let a = stored_guid_key(STICK);
    put_folder(
        &base,
        "Pilot Stick",
        &a,
        "Pilot Stick",
        Some(json!({"device": "Pilot Stick", "boundGuidLocal": a,
                    "claim": {"buttons": [4]}, "calibration": {"1": [0, 10, 10, 100, true]}})),
    );
    let sources = GateSources {
        sticks: vec![connected("Test Stick", STICK)],
        aliases: HashMap::from([(a.clone(), "Pilot Stick".to_owned())]),
        ..GateSources::default()
    };
    let modules = InputModules::new();
    modules.reload(&base, &sources, None);
    assert!(modules.allows(STICK, InputType::JoystickButton, &InputId::Index(4)));
    assert_eq!(modules.calibrate(STICK, 1, 100), 1.0);
    let _ = fs::remove_dir_all(&base);
}

// claim.claim_friendly: OSC's names are by input uid.
#[test]
fn osc_names_are_by_input_uid() {
    let osc = Claim::read(&doc(json!({"claim": {"buttons": [1],
        "friendly": {"osc:u-1": " Fire ", "button:1": "Wrong"}}})));
    let uid_of = |kind: Kind, id: u32| (kind == Kind::Button && id == 1).then(|| "u-1".to_owned());
    assert_eq!(osc.friendly_with(Kind::Button, 1, &uid_of), "Fire");
    assert_eq!(osc.friendly_with(Kind::Button, 2, &uid_of), "");
    assert_eq!(osc.friendly(Kind::Button, 1), "");
    let plain = Claim::read(&doc(json!({"claim": {"friendly": {"axis:2": " Roll "}}})));
    assert_eq!(plain.friendly_with(Kind::Axis, 2, &uid_of), "Roll");
    assert_eq!(plain.friendly(Kind::Axis, 2), "Roll");
}

/// 03 S94 (the id in each folder's id file does the file bindings' job): a folder the user
/// renamed in Explorer is still the device's by its id; the name it was made with, the name
/// Windows reports and the new folder name all stay out of the lookup when the id matches.
/// It stands where `test_store_folders::test_lookup_by_id_after_the_folder_was_renamed` stood
/// (that Python test went with the Python tree). Fails on any code that finds a folder by its
/// directory name first: "My Renamed Folder" does not match "Stick A", so the lookup would
/// answer "(new) Stick A".
#[test]
fn a_folder_the_user_renamed_is_still_found_by_the_sticks_id() {
    let base = temp_folder("dir-renamed");
    let a = stored_guid_key(STICK);
    put_folder(&base, "Stick A", &a, "Stick A", None);
    let none = DeviceContext::default();
    assert_eq!(
        dir_for(&base, &none, "Stick A", &a),
        "Stick A",
        "before the rename"
    );
    fs::rename(base.join("Stick A"), base.join("My Renamed Folder")).unwrap();
    // The id file went with the folder; the stick is asked for by its old name and its id.
    assert_eq!(
        dir_for(&base, &none, "Stick A", &a),
        "My Renamed Folder",
        "by id, after the folder was renamed"
    );
    // Windows reports yet another name: still the same folder.
    assert_eq!(
        dir_for(&base, &none, "Stick A (renamed in Windows)", &a),
        "My Renamed Folder"
    );
    // A stick plugged in under its id finds it too.
    let plugged = DeviceContext {
        sticks: vec![connected("Stick A", &a)],
        ..DeviceContext::default()
    };
    assert_eq!(
        dir_for(&base, &plugged, "Stick A", &a),
        "My Renamed Folder"
    );
    let _ = fs::remove_dir_all(&base);
}
