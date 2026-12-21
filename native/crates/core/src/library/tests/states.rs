// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the Library's device states (connected, deleted, set up) as the list shows them.

use super::*;

/// Imported as the file says it, with no stick chosen.
fn import(fx: &Fx, file: &str, data: &[u8]) -> LibResult {
    let look = fx.lib.look_at_pack(file, "file", data).unwrap();
    let texts = ImportTexts {
        name: look.name,
        made_by: look.made_by,
        description: look.description,
        onto: None,
    };
    fx.lib.import_pack(file, "file", data, &texts)
}

#[test]
fn twin_sticks_one_unplugged_only_the_plugged_one_is_connected() {
    let f = fx();
    f.plug("Twin Stick", TWIN_1);
    f.add_records(vec![json!({
        "key": "dev-twin2", "name": "Twin Stick", "ownName": "Twin Stick",
        "guid": TWIN_2, "kind": "setup", "seen": "", "setups": []})]);
    let rows = f.lib.devices();
    let by = |g: &str| {
        rows.iter()
            .find(|r| stored_guid_key(&r.guid) == stored_guid_key(g))
            .unwrap()
            .clone()
    };
    assert_eq!(by(TWIN_1).state, "connected");
    assert_eq!(by(TWIN_1).seen, "now");
    let gone = by(TWIN_2);
    assert_eq!(gone.state, "not_connected");
    // Remove is refused only for the plugged-in twin.
    let refused = f.lib.remove_device(&by(TWIN_1).key);
    assert!(
        !refused.ok && refused.error.contains("plugged in"),
        "{}",
        refused.error
    );
    assert!(!f.lib.removal_plan(&gone.key).removal.unwrap().connected);
    assert!(f.lib.remove_device(&gone.key).ok);
    assert!(f
        .lib
        .devices()
        .iter()
        .all(|r| stored_guid_key(&r.guid) != stored_guid_key(TWIN_2)));
    // A twin with another id: the short id tells them apart in names.
    f.add_records(vec![
        json!({"key": "dev-twin3", "name": "Twin Stick", "guid": TWIN_2, "kind": "setup"}),
    ]);
    assert_eq!(f.lib.shown("Twin Stick", TWIN_1), "Twin Stick [EEEEEEEE]");
    assert_eq!(f.lib.shown("Stick A", ""), "Stick A");
}

#[test]
fn a_name_with_double_spaces_is_connected_by_its_id() {
    let f = fx();
    f.module("Saitek  X52  Pro", GUID);
    f.plug("Saitek  X52  Pro", GUID);
    let row = f.first();
    assert_eq!(row.state, "connected");
    assert_eq!(row.module, "Saitek  X52  Pro");
    assert!(f.lib.removal_plan(&row.key).removal.unwrap().connected);
    // Unplugged: Not connected, same name.
    f.unplug_all();
    assert_eq!(f.first().state, "not_connected");
}

#[test]
fn a_pack_device_not_on_this_pc_stays_not_connected() {
    let f = fx();
    f.plug("Twin Stick", TWIN_1);
    f.add_records(vec![
        json!({"key": "dev-pack", "name": "Twin Stick", "ownName": "Twin Stick",
               "guid": "", "kind": "pack", "seen": "", "setups": []}),
        json!({"key": "dev-foreign", "name": "Twin Stick", "ownName": "Twin Stick",
               "guid": "{FFFFFFFF-0000-0000-0000-000000000000}", "kind": "pack",
               "seen": "", "setups": []}),
    ]);
    let rows = f.lib.devices();
    let state = |k: &str| rows.iter().find(|r| r.key == k).unwrap().state.clone();
    assert_eq!(state("dev-pack"), "not_connected");
    assert_eq!(state("dev-foreign"), "not_connected");
    let plugged = rows
        .iter()
        .find(|r| stored_guid_key(&r.guid) == stored_guid_key(TWIN_1))
        .unwrap();
    assert_eq!(plugged.state, "connected");
    assert!(plugged.key != "dev-pack" && plugged.key != "dev-foreign");
    assert!(!f.lib.removal_plan("dev-pack").removal.unwrap().connected);
}

/// S70. Old code: the record kept no id, so two people's files fell together, and the
/// user's own stick of that name took the record over once it was set up.
#[test]
fn device_files_of_two_people_and_the_users_own_stick_stay_apart() {
    let f = fx();
    let mut records = Vec::new();
    for (file, id) in [
        ("no id.gmap", "name:stick_a"),
        ("sam.gmap", TWIN_1),
        ("kim.gmap", TWIN_2),
    ] {
        let out = import(&f, file, &device_file(id));
        assert!(out.ok, "{}", out.error);
        records.push(out.device);
    }
    f.module(NAME, GUID);
    f.plug(NAME, GUID);
    let rows = f.lib.devices();
    let ids: Vec<(String, usize)> = rows
        .iter()
        .filter(|r| r.name == NAME)
        .map(|r| (stored_guid_key(&r.guid), r.setups.len()))
        .collect();
    assert_eq!(ids.len(), 4, "{ids:?}");
    for guid in [TWIN_1, TWIN_2] {
        assert!(ids.contains(&(stored_guid_key(guid), 1)), "{ids:?}");
    }
    assert!(ids.contains(&(stored_guid_key(GUID), 0)), "{ids:?}");
    assert_eq!(f.row(&records[0]).state, "not_connected");
    // Saving the own stick's setup makes its own record.
    let saved = save(&f, "Mine");
    assert_eq!(
        stored_guid_key(&f.row(&saved.device).guid),
        stored_guid_key(GUID)
    );
    // A file of a stick that is here goes under it.
    let out = import(&f, "mine.gmap", &device_file(GUID));
    assert_eq!(out.device, saved.device);
}

/// S70. Once the stick itself is here, its id finds the record.
#[test]
fn a_device_files_device_becomes_connected_by_its_id() {
    let f = fx();
    let out = import(&f, "sam.gmap", &device_file(TWIN_1));
    assert_eq!(f.row(&out.device).state, "not_connected");
    f.plug("Stick A (Sam)", TWIN_1);
    let row = f.row(&out.device);
    assert_eq!((row.state.as_str(), row.setups.len()), ("connected", 1));
}

#[test]
fn a_deleted_stick_shows_as_deleted() {
    let f = fx();
    f.module(NAME, GUID);
    let out = f.lib.keep_setups(
        NAME,
        GUID,
        &[draft("stick deleted", "autosave", false, "stick deleted")],
        true,
        "Autosave: stick deleted",
    );
    assert!(out.ok, "{}", out.error);
    // Its module file goes: the list says Deleted.
    lock(&f.env).set_up.clear();
    let row = f.first();
    assert_eq!(row.state, "deleted");
    assert_eq!(row.setups.len(), 1);
    assert_eq!(row.setups[0].reason, "stick deleted");
}

#[test]
fn internal_inputs_are_always_listed_after_the_devices() {
    let f = fx();
    {
        let mut s = lock(&f.env);
        s.internal = vec![InternalInput {
            guid: "kbd-guid".into(),
            name: "Keyboard".into(),
            kind: "keyboard".into(),
        }];
        s.built_in = vec!["{KBD-GUID}".into()];
    }
    f.plug("Stick A", GUID);
    let rows = f.lib.devices();
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].built_in && rows[1].built_in);
    assert_eq!(rows[1].state, "builtin");
    assert_eq!(rows[1].name, "Keyboard");
    assert_eq!(rows[1].guid, "{KBD-GUID}");
    // Listing is display only: nothing was written.
    assert!(f.lib.fs.read(LIST_NAME).unwrap().is_none());
    // Never offered Remove from Library.
    let out = f.lib.remove_device(&rows[1].key);
    assert!(
        !out.ok && out.error.contains("internal input"),
        "{}",
        out.error
    );
    assert_eq!(
        built_in_refusal("", "X"),
        "This is an internal input, so X isn't available for it."
    );
}
