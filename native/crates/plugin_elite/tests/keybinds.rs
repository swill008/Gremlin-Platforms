// SPDX-License-Identifier: GPL-3.0-only
//! Shared keybinds (S22-S27, U7): the store, their hardware, theirs -> mine, Compare,
//! recommendations, "already used", and the write plans of Rebind in Elite and Make Active.
//! Fake folders only, inside the test folder; nothing here writes to Elite (the plans are bytes).
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

mod common;

use common::{call, command, result, started, with_game, STANDARD};
use elite_dangerous::dispatch::Plugin;
use elite_dangerous::store::{from_b64, sha256_hex};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// The user's devices as the host's `devices()` gives them.
fn my_devices() -> Value {
    json!([
        {"guid": "G-VKB", "name": "My Gladiator", "vid": "231D", "pid": "0200"},
        {"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A"},
        {"guid": "V-1", "name": "vJoy Device", "vid": "1234", "pid": "BEAD", "isVjoy": true, "vjoyId": 1}
    ])
}

/// A plugin over the standard Bindings folder plus a fake game, with Alex's keybinds imported
/// from a file outside the Bindings folder. Returns (plugin, Bindings folder, data folder, id).
fn imported(test: &str) -> (Plugin, PathBuf, PathBuf, String) {
    let (mut p, bindings, data) = started(test, &STANDARD);
    with_game(&mut p, &bindings, &[]);
    let downloads = bindings.parent().unwrap().join("Downloads");
    fs::create_dir_all(&downloads).unwrap();
    let file = downloads.join("Alex.binds");
    fs::copy(common::fixture("Alex.binds"), &file).unwrap();
    let reply = call(
        &mut p,
        "import_keybinds",
        json!({"path": file.to_string_lossy(), "from": "Alex", "date": "2026-12-19",
               "devices": my_devices()}),
    );
    let id = result(&reply)["id"].as_str().unwrap().to_string();
    (p, bindings, data, id)
}

fn device<'a>(hw: &'a Value, key: &str) -> &'a Value {
    hw["devices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["key"] == json!(key))
        .unwrap_or_else(|| panic!("no device {key} in {hw}"))
}

fn ship(p: &mut Plugin, id: &str) -> Value {
    let reply = call(
        p,
        "list_commands",
        json!({"area": "ship", "keybinds": id, "devices": my_devices()}),
    );
    result(&reply).clone()
}

// Fails on the old code: there is no `import_keybinds` / `keybinds` method (unknown_method).
#[test]
fn an_import_is_kept_byte_for_byte_and_listed_beside_the_games_own() {
    let (mut p, bindings, data) = started("kb_import", &STANDARD);
    // A BOM and CRLF line endings must survive the copy exactly.
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend(
        fs::read_to_string(common::fixture("Alex.binds"))
            .unwrap()
            .replace('\n', "\r\n")
            .as_bytes(),
    );
    let file = bindings.parent().unwrap().join("Alex shared.binds");
    fs::write(&file, &bytes).unwrap();
    let reply = call(
        &mut p,
        "import_keybinds",
        json!({"path": file.to_string_lossy(), "from": "Alex", "note": "mining", "date": "2026-12-19"}),
    );
    let r = result(&reply);
    assert_eq!(r["name"], json!("Alex Mining"), "the file's PresetName");
    let id = r["id"].as_str().unwrap().to_string();
    let kept = data.join("keybinds").join(format!("{id}.binds"));
    assert_eq!(fs::read(&kept).unwrap(), bytes, "kept byte for byte");
    assert!(data.join("keybinds").join("index.json").is_file());

    let reply = call(&mut p, "keybinds", json!({}));
    let k = result(&reply);
    assert_eq!(k["active"], json!("game"));
    let items = k["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["source"], json!("game"));
    assert_eq!(items[0]["name"], json!("Your keybinds (Custom, Sample2)"));
    assert_eq!(items[0]["active"], json!(true));
    assert_eq!(items[1]["id"], json!(id));
    assert_eq!(items[1]["source"], json!("imported"));
    assert_eq!(items[1]["from"], json!("Alex"));
    assert_eq!(items[1]["date"], json!("2026-12-19"));
    assert_eq!(items[1]["note"], json!("mining"));
    assert_eq!(items[1]["active"], json!(false));

    // Not an Elite file, and a file outside the test folder: refused.
    let junk = bindings.parent().unwrap().join("junk.binds");
    fs::write(&junk, "<Root><Nothing/></Root>").unwrap();
    let reply = call(
        &mut p,
        "import_keybinds",
        json!({"path": junk.to_string_lossy()}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_file"));
    let outside = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/Alex.binds");
    let reply = call(
        &mut p,
        "import_keybinds",
        json!({"path": outside.to_string_lossy()}),
    );
    assert_eq!(reply["error"]["code"], json!("refused"));
}

// Fails on the old code: no `rename_keybinds` / `delete_keybinds`.
#[test]
fn imported_keybinds_can_be_renamed_and_deleted_but_the_games_own_cannot() {
    let (mut p, _, data, id) = imported("kb_rename");
    let reply = call(
        &mut p,
        "rename_keybinds",
        json!({"id": id, "name": "Mining layout"}),
    );
    assert_eq!(result(&reply)["name"], json!("Mining layout"));
    let reply = call(&mut p, "rename_keybinds", json!({"id": id, "name": "  "}));
    assert_eq!(reply["ok"], json!(false));
    let reply = call(&mut p, "delete_keybinds", json!({"id": "game"}));
    assert_eq!(reply["error"]["code"], json!("refused"));
    result(&call(&mut p, "delete_keybinds", json!({"id": id})));
    assert!(!data.join("keybinds").join(format!("{id}.binds")).exists());
    let reply = call(&mut p, "keybinds", json!({}));
    assert_eq!(result(&reply)["items"].as_array().unwrap().len(), 1);
    let reply = call(
        &mut p,
        "list_commands",
        json!({"area": "ship", "keybinds": id}),
    );
    assert_eq!(reply["error"]["code"], json!("no_keybinds"));
}

// Fails on the old code: no `hardware` method; the plugin knows nothing of VID/PID or
// DeviceMappings.xml.
#[test]
fn their_hardware_lists_each_device_with_its_commands_and_picks_the_same_model() {
    let (mut p, _, _, id) = imported("kb_hardware");
    let reply = call(
        &mut p,
        "hardware",
        json!({"keybinds": id, "devices": my_devices()}),
    );
    let hw = result(&reply);
    assert_eq!(hw["devices"].as_array().unwrap().len(), 4);
    let kb = device(hw, "Keyboard:0");
    assert_eq!(kb["kind"], json!("keyboard"));
    assert_eq!(kb["commands"], json!(3));
    assert_eq!(
        kb["target"],
        json!({"same": true}),
        "the keyboard needs no swap"
    );
    assert_eq!(kb["isDefault"], json!(true));
    let vkb = device(hw, "231D0200:0");
    assert_eq!(vkb["kind"], json!("stick"));
    assert_eq!(
        (vkb["vid"].clone(), vkb["pid"].clone()),
        (json!("231D"), json!("0200"))
    );
    assert_eq!(vkb["commands"], json!(2));
    assert_eq!(vkb["target"]["guid"], json!("G-VKB"), "same model chosen");
    assert_eq!(vkb["default"]["guid"], json!("G-VKB"));
    assert_eq!(vkb["isDefault"], json!(true));
    assert_eq!(
        vkb["perArea"],
        json!({"general": 0, "ship": 2, "srv": 0, "on-foot": 0}),
        "commands counted per area"
    );
    let wart = device(hw, "ThrustMasterWarthogJoystick:0");
    assert_eq!(
        wart["vid"],
        json!("044F"),
        "from the game's DeviceMappings.xml"
    );
    assert_eq!(wart["pid"], json!("0402"));
    assert_eq!(
        wart["target"],
        json!({"empty": true}),
        "no Warthog here: Nothing"
    );
    assert_eq!(wart["default"], json!({"empty": true}));
    assert_eq!(wart["isDefault"], json!(true));
    let vjoy = device(hw, "vJoy:0");
    assert_eq!(vjoy["kind"], json!("vjoy"));
    assert_eq!(
        vjoy["target"],
        json!({"same": true}),
        "their vJoy stays vJoy"
    );

    // Elite's own keybinds list their devices too (the same rows).
    let reply = call(&mut p, "hardware", json!({"keybinds": "game"}));
    assert!(device(result(&reply), "Keyboard:0")["commands"].is_u64());
}

// Fails on the old code: no `set_hardware`, and `list_commands` rows have no theirs/mine/mineFrom
// and take no `keybinds`.
#[test]
fn the_swap_is_global_and_rows_show_theirs_and_mine() {
    let (mut p, _, data, id) = imported("kb_swap");
    let reply = call(
        &mut p,
        "set_hardware",
        json!({"keybinds": id, "key": "ThrustMasterWarthogJoystick:0",
               "swap": {"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A"},
               "devices": my_devices()}),
    );
    let hw = result(&reply);
    assert_eq!(
        device(hw, "ThrustMasterWarthogJoystick:0")["target"]["guid"],
        json!("G-T16")
    );
    assert_eq!(
        device(hw, "ThrustMasterWarthogJoystick:0")["isDefault"],
        json!(false),
        "chosen, not the default (Nothing)"
    );
    assert!(data
        .join("keybinds")
        .join(format!("{id}.hardware.json"))
        .is_file());

    let list = ship(&mut p, &id);
    let hat = command(&list, "CycleNextTarget");
    assert_eq!(
        hat["theirs"],
        json!("Thrust Master Warthog Joystick Hat 1 north")
    );
    assert_eq!(hat["mine"], json!("Hat 1 north on My T.16000M"));
    assert_eq!(hat["mineFrom"], json!("swap"));
    let axis = command(&list, "YawAxisRaw");
    assert_eq!(
        axis["mine"],
        json!("Axis 1 on My T.16000M"),
        "every command of the device"
    );
    let scoop = command(&list, "ToggleCargoScoop");
    assert_eq!(scoop["theirs"], json!("Device 231D 0200 Button 5"));
    assert_eq!(
        scoop["mine"],
        json!("Button 5 on My Gladiator"),
        "same model, automatic"
    );
    assert_eq!(command(&list, "LandingGearToggle")["mine"], json!("G"));
    assert_eq!(
        command(&list, "FireChaffLauncher")["mine"],
        json!("vJoy 1 Button 3")
    );

    // "Nothing: leave these empty".
    let reply = call(
        &mut p,
        "set_hardware",
        json!({"keybinds": id, "key": "231D0200:0", "swap": {"empty": true}}),
    );
    result(&reply);
    let list = ship(&mut p, &id);
    assert_eq!(
        command(&list, "ToggleCargoScoop")["mineFrom"],
        json!("empty")
    );
    assert_eq!(command(&list, "ToggleCargoScoop")["mine"], json!(""));
    // YawLeftButton keeps its keyboard secondary.
    assert_eq!(command(&list, "YawLeftButton")["mine"], json!("A"));

    // A command the user mapped keeps its control.
    let reply = call(
        &mut p,
        "list_commands",
        json!({"area": "ship", "keybinds": id, "linked": [
            {"link": {"plugin": "elite-dangerous", "command": "ToggleCargoScoop"},
             "input": {"device": "G-VKB", "kind": "button", "id": 9}}]}),
    );
    let row = command(result(&reply), "ToggleCargoScoop").clone();
    assert_eq!(
        (row["mine"].clone(), row["mineFrom"].clone()),
        (json!("Button 9"), json!("you"))
    );

    // The keyboard can't be swapped; Elite's own rows have no theirs/mine.
    let reply = call(
        &mut p,
        "set_hardware",
        json!({"keybinds": id, "key": "Keyboard:0", "swap": {"empty": true}}),
    );
    assert_eq!(reply["error"]["code"], json!("refused"));
    let reply = call(&mut p, "list_commands", json!({"area": "ship"}));
    assert_eq!(
        command(result(&reply), "LandingGearToggle")["theirs"],
        Value::Null
    );
}

// Fails on the old code: `areas`, `find`, `make_binding` and `changes` ignore `keybinds` and read
// only the active keybinds.
#[test]
fn every_reading_method_takes_the_keybinds_including_on_foot() {
    let (mut p, _, _, id) = imported("kb_reading");
    let reply = call(&mut p, "areas", json!({"keybinds": id}));
    let areas = result(&reply).as_array().unwrap().clone();
    assert_eq!(areas[1]["file"], json!("Alex Mining"));
    assert_eq!(areas[1]["count"], json!(6));
    assert_eq!(areas[3]["id"], json!("on-foot"));
    assert_eq!(
        areas[3]["count"],
        json!(1),
        "On Foot is read from their file"
    );
    let reply = call(
        &mut p,
        "list_commands",
        json!({"area": "on-foot", "keybinds": id}),
    );
    assert_eq!(
        command(result(&reply), "HumanoidForwardButton")["mine"],
        json!("W")
    );

    let reply = call(&mut p, "find", json!({"text": "cargo", "keybinds": id}));
    assert_eq!(
        result(&reply)["matches"][0]["id"],
        json!("ToggleCargoScoop")
    );
    let reply = call(&mut p, "find", json!({"text": "cargo"}));
    assert_eq!(
        result(&reply)["matches"][0]["id"],
        json!("ToggleCargoScoop"),
        "the active keybinds too"
    );

    let input = json!({"device": "G-1", "kind": "button", "id": 3});
    let reply = call(
        &mut p,
        "make_binding",
        json!({"area": "ship", "command": "LandingGearToggle", "input": input, "keybinds": id}),
    );
    assert_eq!(
        result(&reply)["actions"],
        json!([{"type": "map-to-keyboard", "keys": [{"scanCode": 34, "extended": false}]}]),
        "G in their keybinds, not Left Control + L"
    );

    let linked = json!([{"link": {"plugin": "elite-dangerous", "command": "LandingGearToggle"},
        "input": input, "mode": "Default",
        "actions": [{"type": "map-to-keyboard", "keys": [
            {"scanCode": 29, "extended": false}, {"scanCode": 38, "extended": false}]}]}]);
    let reply = call(&mut p, "changes", json!({"linked": linked}));
    assert!(result(&reply)["changed"].as_array().unwrap().is_empty());
    let reply = call(&mut p, "changes", json!({"linked": linked, "keybinds": id}));
    let changed = result(&reply)["changed"].as_array().unwrap().clone();
    assert_eq!(
        changed.len(),
        1,
        "Make Active's 'what changes in the open profile'"
    );
    assert_eq!(changed[0]["now"], json!("Map to Keyboard: G"));
}

// Fails on the old code: no `compare` method.
#[test]
fn compare_answers_in_the_librarys_diff_shape() {
    let (mut p, _, _, id) = imported("kb_compare");
    let reply = call(
        &mut p,
        "compare",
        json!({"left": "game", "right": id, "area": "ship", "onlyDifferent": true}),
    );
    let c = result(&reply);
    let rows: Vec<&Value> = c["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["rows"].as_array().unwrap().iter())
        .collect();
    let gear = rows
        .iter()
        .find(|r| r["name"] == json!("Landing Gear"))
        .unwrap();
    assert_eq!(gear["left"], json!("Left Control + L"));
    assert_eq!(gear["right"], json!("G"));
    assert_eq!(gear["change"], json!("changed"));
    let scoop = rows
        .iter()
        .find(|r| r["name"] == json!("Cargo Scoop"))
        .unwrap();
    assert_eq!(scoop["change"], json!("added"), "not bound on the left");
    let gone = rows
        .iter()
        .find(|r| r["name"] == json!("Engine Boost"))
        .unwrap();
    assert_eq!(gone["change"], json!("removed"));
    assert!(
        rows.iter().all(|r| r["change"] != json!("same")),
        "only what's different"
    );
    assert!(c["sections"][0]["title"].is_string());
    assert_eq!(
        c["counts"]["changed"],
        json!(rows
            .iter()
            .filter(|r| r["change"] == json!("changed"))
            .count())
    );
    let reply = call(
        &mut p,
        "compare",
        json!({"left": "game", "right": id, "area": "ship", "onlyDifferent": false}),
    );
    assert!(result(&reply)["counts"]["same"].as_u64().is_some());
}

// Fails on the old code: no `recommend` method.
#[test]
fn recommendations_count_linked_facts_for_the_chosen_stick_and_say_how() {
    let (mut p, _, _) = started("kb_recommend", &STANDARD);
    let fact = |source: &str, name: &str, device: &str, id: u64, link: Value, stamp: &str| {
        json!({"source": source, "sourceName": name, "stamp": stamp, "mode": "Default",
               "device": device, "deviceName": "x", "input": {"kind": "button", "id": id},
               "link": link, "outputs": [{"type": "key", "scan": 38, "extended": false}]})
    };
    let link = json!("elite-dangerous:LandingGearToggle");
    let facts = json!([
        fact("profile", "Combat", "G-VKB", 12, link.clone(), "2026-12-10"),
        fact(
            "library",
            "Gladiator",
            "G-VKB",
            12,
            json!({"plugin": "elite-dangerous", "command": "LandingGearToggle"}),
            "2026-12-01"
        ),
        fact("profile", "Mining", "G-VKB", 7, link.clone(), "2026-12-15"),
        fact("profile", "Other stick", "G-OTHER", 3, link, "2026-12-18"),
    ]);
    let reply = call(
        &mut p,
        "recommend",
        json!({"command": "LandingGearToggle", "stick": {"guid": "G-VKB"}, "facts": facts,
               "taken": [{"command": "YawLeftButton", "input": {"kind": "button", "id": 7}}]}),
    );
    let items = result(&reply)["items"].as_array().unwrap().clone();
    assert_eq!(items.len(), 2, "only the chosen stick");
    assert_eq!(
        items[0]["text"],
        json!("Button 12"),
        "most often found first"
    );
    assert_eq!(items[0]["count"], json!(2));
    assert_eq!(items[0]["newest"], json!("2026-12-10"));
    let how = items[0]["how"].as_str().unwrap();
    assert!(
        how.contains("Combat (profile)") && how.contains("Gladiator (Library configuration)"),
        "{how}"
    );
    assert_eq!(items[1]["usedIn"], json!("Ship"), "taken by Yaw Left");

    // No linked fact: worked out from what the command sends (L with Left Control in Custom).
    let unlinked = json!([{"source": "profile", "sourceName": "Old", "device": "G-VKB",
        "input": {"kind": "button", "id": 4}, "link": null,
        "outputs": [{"type": "key", "scan": 38, "extended": false}, {"type": "key", "scan": 29, "extended": false}]}]);
    let reply = call(
        &mut p,
        "recommend",
        json!({"command": "LandingGearToggle", "stick": {"guid": "G-VKB"}, "facts": unlinked}),
    );
    let items = result(&reply)["items"].as_array().unwrap().clone();
    assert_eq!(items[0]["text"], json!("Button 4"));
    assert!(items[0]["how"]
        .as_str()
        .unwrap()
        .contains("Worked out from the keys it sends"));
}

// Fails on the old code: no `in_use` method.
#[test]
fn a_control_already_used_names_the_command_and_its_area() {
    let (mut p, _, _, id) = imported("kb_in_use");
    // Map to Control on a General command would send vJoy 1 Button 5: Yaw Left has it in Ship.
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5},
               "area": "general", "command": "UIFocus"}),
    );
    let used = result(&reply)["used"].as_array().unwrap().clone();
    assert_eq!(used.len(), 1);
    assert_eq!(used[0]["command"], json!("YawLeftButton"));
    assert_eq!(used[0]["name"], json!("Yaw Left"));
    assert_eq!(used[0]["area"], json!("Ship"));
    assert_eq!(used[0]["control"], json!("vJoy 1 Button 5"));
    // The command itself does not count.
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": {"type": "map-to-vjoy", "vjoy": 1, "kind": "button", "id": 5},
               "area": "ship", "command": "YawLeftButton"}),
    );
    assert!(result(&reply)["used"].as_array().unwrap().is_empty());
    // Rebind: the pressed key G is Landing Gear in their keybinds; a key nobody uses is free.
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": {"kind": "key", "id": 34, "extended": false}, "area": "ship",
               "command": "UseBoostJuice", "keybinds": id}),
    );
    assert_eq!(result(&reply)["used"][0]["name"], json!("Landing Gear"));
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": {"kind": "key", "id": 45, "extended": false}, "area": "ship", "keybinds": id}),
    );
    assert!(result(&reply)["used"].as_array().unwrap().is_empty());
    // A stick button by its VID and PID.
    let reply = call(
        &mut p,
        "in_use",
        json!({"control": {"kind": "button", "id": 5, "vid": "231D", "pid": "0200", "device": "G-VKB"},
               "area": "ship", "keybinds": id}),
    );
    assert_eq!(result(&reply)["used"][0]["name"], json!("Cargo Scoop"));
}

// Fails on the old code: no `make_active_plan`; nothing wrote a plan for the host.
#[test]
fn make_active_plans_an_added_file_with_its_own_name_then_the_switch() {
    let (mut p, bindings, _, id) = imported("kb_make_active");
    result(&call(
        &mut p,
        "set_hardware",
        json!({"keybinds": id, "key": "ThrustMasterWarthogJoystick:0",
               "swap": {"guid": "G-T16", "name": "My T.16000M", "vid": "044F", "pid": "B10A"}}),
    ));
    let start_before = fs::read(bindings.join("StartPreset.4.start")).unwrap();
    let reply = call(
        &mut p,
        "make_active_plan",
        json!({"keybinds": id, "name": "Alex Mining", "devices": my_devices()}),
    );
    let plan = result(&reply).clone();
    let files = plan["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    // The added file first: the source file's version (Odyssey 4.2), never over an existing one.
    let added = &files[0];
    assert_eq!(
        added["path"],
        json!(bindings.join("Alex Mining.4.2.binds").to_string_lossy())
    );
    assert_eq!(added["create"], json!(true));
    assert_eq!(added["expectHash"], json!(""));
    let bytes = from_b64(added["bytes_b64"].as_str().unwrap()).unwrap();
    assert_eq!(added["newHash"], json!(sha256_hex(&bytes)));
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains("PresetName=\"Alex Mining\""));
    assert!(text.contains("MajorVersion=\"4\" MinorVersion=\"2\""));
    assert!(
        text.contains("<!-- an imported file"),
        "the rest of the file kept"
    );
    assert!(
        text.contains("Device=\"044FB10A\""),
        "their Warthog became the user's T.16000M: {text}"
    );
    assert!(!text.contains("ThrustMasterWarthogJoystick"), "{text}");
    assert!(
        text.contains("Device=\"231D0200\" Key=\"Joy_5\""),
        "the same model stays"
    );
    assert!(
        text.contains("Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_3\""),
        "their vJoy stays"
    );
    let parsed = elite_dangerous::binds::parse(&text).unwrap();
    assert_eq!(parsed.preset_name, "Alex Mining");
    // The switch last: all four areas, Odyssey's four lines, the file's own line endings.
    let start = &files[1];
    assert_eq!(
        start["path"],
        json!(bindings.join("StartPreset.4.start").to_string_lossy())
    );
    assert_eq!(start["create"], json!(false));
    assert_eq!(start["expectHash"], json!(sha256_hex(&start_before)));
    let lines = String::from_utf8(from_b64(start["bytes_b64"].as_str().unwrap()).unwrap()).unwrap();
    assert_eq!(
        lines,
        "Alex Mining\r\nAlex Mining\r\nAlex Mining\r\nAlex Mining"
    );
    assert_eq!(plan["name"], json!("Alex Mining"));
    assert!(plan["label"].as_str().unwrap().contains("Alex Mining"));
    assert_eq!(
        fs::read(bindings.join("StartPreset.4.start")).unwrap(),
        start_before,
        "the plan writes nothing"
    );

    // Before the host wrote it, "made active as" can't be recorded.
    let reply = call(
        &mut p,
        "made_active",
        json!({"keybinds": id, "name": "Alex Mining"}),
    );
    assert_eq!(reply["error"]["code"], json!("not_written"));
    // After the host wrote it, these keybinds are Active once the window says it was written.
    for f in files {
        fs::write(
            f["path"].as_str().unwrap(),
            from_b64(f["bytes_b64"].as_str().unwrap()).unwrap(),
        )
        .unwrap();
    }
    let reply = call(&mut p, "keybinds", json!({}));
    assert_eq!(
        result(&reply)["active"],
        json!("game"),
        "the plan alone records nothing"
    );
    let reply = call(
        &mut p,
        "made_active",
        json!({"keybinds": id, "name": "Alex Mining"}),
    );
    assert_eq!(result(&reply)["recorded"], json!(true));
    let reply = call(&mut p, "keybinds", json!({}));
    assert_eq!(result(&reply)["active"], json!(id));
    // A second time: the name is taken, so it gets a number.
    let reply = call(
        &mut p,
        "make_active_plan",
        json!({"keybinds": id, "name": "Alex Mining"}),
    );
    assert_eq!(result(&reply)["name"], json!("Alex Mining 2"));
    let reply = call(
        &mut p,
        "make_active_plan",
        json!({"keybinds": id, "name": "..\\evil"}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_name"));
    let reply = call(
        &mut p,
        "make_active_plan",
        json!({"keybinds": "game", "name": "x"}),
    );
    assert_eq!(reply["error"]["code"], json!("refused"));
}

// Fails on the old code: no `rebind_plan` / `verify` methods.
#[test]
fn rebind_plans_one_slot_and_verify_reads_it_back() {
    let (mut p, bindings, _, id) = imported("kb_rebind");
    let path = bindings.join("Custom.4.2.binds");
    let before = fs::read(&path).unwrap();
    let g = json!({"kind": "key", "id": 34, "extended": false});
    let reply = call(
        &mut p,
        "rebind_plan",
        json!({"command": "LandingGearToggle", "slot": "primary", "control": g}),
    );
    let plan = result(&reply).clone();
    let file = &plan["files"][0];
    assert_eq!(file["path"], json!(path.to_string_lossy()));
    assert_eq!(file["expectHash"], json!(sha256_hex(&before)));
    let new = from_b64(file["bytes_b64"].as_str().unwrap()).unwrap();
    let text = String::from_utf8(new.clone()).unwrap();
    assert!(text.contains("Key=\"Key_G\""));
    assert!(
        text.contains("<!-- a vJoy button on the first vJoy device"),
        "the rest kept"
    );
    assert_eq!(plan["label"], json!("Rebind Landing Gear in Elite"));
    assert_eq!(fs::read(&path).unwrap(), before, "the plan writes nothing");

    // Verify: what is on disk against what was meant to be written.
    let b64 = file["bytes_b64"].clone();
    let reply = call(
        &mut p,
        "verify",
        json!({"path": path.to_string_lossy(), "bytes_b64": b64}),
    );
    assert_eq!(result(&reply)["ok"], json!(false), "not written yet");
    fs::write(&path, &new).unwrap();
    let reply = call(
        &mut p,
        "verify",
        json!({"path": path.to_string_lossy(), "bytes_b64": b64,
               "command": "LandingGearToggle", "slot": "primary", "control": g}),
    );
    assert_eq!(result(&reply)["ok"], json!(true), "{reply}");
    let reply = call(
        &mut p,
        "verify",
        json!({"path": common::fixture("Custom.4.2.binds").to_string_lossy(), "bytes_b64": b64}),
    );
    assert_eq!(
        reply["error"]["code"],
        json!("refused"),
        "only Elite's Bindings folder"
    );

    // Only the keybinds Elite uses now; a bad slot name is refused.
    let reply = call(
        &mut p,
        "rebind_plan",
        json!({"command": "LandingGearToggle", "slot": "primary", "control": g, "keybinds": id}),
    );
    assert_eq!(reply["error"]["code"], json!("refused"));
    let reply = call(
        &mut p,
        "rebind_plan",
        json!({"command": "LandingGearToggle", "slot": "third", "control": g}),
    );
    assert_eq!(reply["error"]["code"], json!("bad_request"));
}
