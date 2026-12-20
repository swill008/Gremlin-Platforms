// SPDX-License-Identifier: GPL-3.0-only
//! Rebind in Elite (S27): exact-text changes to a keybinds file and a heard control in Elite's
//! words. Every test works on copies of the fixtures inside the test folder, never on a real
//! Elite folder.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use elite_dangerous::binds;
use elite_dangerous::control_text::{from_heard, ControlText, DeviceId, Part};
use elite_dangerous::keys::{self, KeyLookup};
use elite_dangerous::patch::{
    name_ok, set_preset_name, set_slot, set_slots, start_preset_lines, verify, verify_change,
    verify_changes, Change, Expect, PatchError, Slot,
};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

/// A copy of a fixture in this test's own folder, read back as bytes.
fn copy_of(test: &str, fixture: &str) -> Vec<u8> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("elite-patch-tests")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(fixture);
    let to = dir.join(fixture);
    fs::copy(from, &to).unwrap();
    fs::read(to).unwrap()
}

fn custom(test: &str) -> Vec<u8> {
    copy_of(test, "Custom.4.2.binds")
}

fn text(device: &str, index: Option<u32>, key: &str) -> ControlText {
    ControlText {
        device: device.to_string(),
        device_index: index,
        key: key.to_string(),
        modifiers: Vec::new(),
    }
}

fn part(device: &str, index: Option<u32>, key: &str) -> Part {
    Part {
        device: device.to_string(),
        device_index: index,
        key: key.to_string(),
    }
}

fn s(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// The original with exactly one snippet replaced: what a correct patch gives.
fn replaced(original: &[u8], old: &str, new: &str) -> Vec<u8> {
    let o = s(original);
    assert_eq!(o.matches(old).count(), 1, "the snippet is unique: {old}");
    o.replacen(old, new, 1).into_bytes()
}

fn expect(command: &str, slot: Slot, t: &ControlText) -> Expect {
    Expect {
        command: command.to_string(),
        slot,
        text: t.clone(),
    }
}

/// The fixture with LF and tab indent (one tab per two spaces).
fn tabs_lf(original: &[u8]) -> Vec<u8> {
    s(original)
        .replace("\r\n", "\n")
        .lines()
        .map(|l| {
            let n = l.len() - l.trim_start_matches(' ').len();
            format!("{}{}", "\t".repeat(n / 2), &l[n..])
        })
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes()
}

// Old code: there is no `patch` module (Rebind in Elite didn't exist); every test below fails
// to compile, and each proves the behaviour named in its name.

#[test]
fn a_key_change_leaves_every_other_byte_as_it_was() {
    let raw = custom("key_change");
    let want = text("Keyboard", None, "Key_K");
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_K\" />",
    );
    assert_eq!(s(&out), s(&expected));
    assert!(verify(&out, &expect("UseBoostJuice", Slot::Primary, &want)));
}

#[test]
fn a_bom_and_crlf_are_kept() {
    let mut raw = b"\xEF\xBB\xBF".to_vec();
    raw.extend(custom("bom_crlf"));
    let want = ControlText {
        modifiers: vec![part("Keyboard", None, "Key_LeftShift")],
        ..text("Keyboard", None, "Key_K")
    };
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &want).unwrap();
    assert!(out.starts_with(b"\xEF\xBB\xBF<?xml"), "the BOM stays first");
    let body = s(&out[3..]);
    assert_eq!(
        body.matches('\n').count(),
        body.matches("\r\n").count(),
        "every line ends in CRLF, the new lines too"
    );
    assert!(verify(&out, &expect("UseBoostJuice", Slot::Primary, &want)));
    assert!(verify_change(
        &raw,
        &out,
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
}

#[test]
fn a_key_to_vjoy_adds_device_index_and_back_removes_it() {
    let raw = custom("device_index");
    let vjoy = text("vJoy", Some(1), "Joy_3");
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &vjoy).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"vJoy\" DeviceIndex=\"1\" Key=\"Joy_3\" />",
    );
    assert_eq!(s(&out), s(&expected));

    let key = text("Keyboard", None, "Key_A");
    let out = set_slot(&raw, "YawLeftButton", Slot::Primary, &key).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_5\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_A\" />",
    );
    assert_eq!(s(&out), s(&expected));
}

#[test]
fn a_modifier_is_added_in_the_files_own_indent() {
    let raw = custom("modifier_add");
    let want = ControlText {
        modifiers: vec![part("Keyboard", None, "Key_LeftShift")],
        ..text("Keyboard", None, "Key_RightControl")
    };
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\">\r\n      <Modifier Device=\"Keyboard\" Key=\"Key_LeftShift\" />\r\n    </Primary>",
    );
    assert_eq!(s(&out), s(&expected));
}

#[test]
fn a_modifier_is_removed_and_the_slot_closes_on_one_line() {
    let raw = custom("modifier_remove");
    let want = text("Keyboard", None, "Key_L");
    let out = set_slot(&raw, "LandingGearToggle", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_L\">\r\n      <Modifier Device=\"Keyboard\" Key=\"Key_LeftControl\" />\r\n    </Primary>",
        "<Primary Device=\"Keyboard\" Key=\"Key_L\" />",
    );
    assert_eq!(s(&out), s(&expected));
}

#[test]
fn modifiers_are_replaced_in_the_existing_childrens_indent() {
    let raw = custom("modifier_change");
    let want = ControlText {
        modifiers: vec![
            part("Keyboard", None, "Key_LeftShift"),
            part("vJoy", Some(0), "Joy_2"),
        ],
        ..text("Keyboard", None, "Key_K")
    };
    let out = set_slot(&raw, "LandingGearToggle", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_L\">\r\n      <Modifier Device=\"Keyboard\" Key=\"Key_LeftControl\" />\r\n    </Primary>",
        "<Primary Device=\"Keyboard\" Key=\"Key_K\">\r\n      <Modifier Device=\"Keyboard\" Key=\"Key_LeftShift\" />\r\n      <Modifier Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_2\" />\r\n    </Primary>",
    );
    assert_eq!(s(&out), s(&expected));
}

#[test]
fn a_tab_indented_lf_file_gets_tabs_and_lf() {
    let raw = tabs_lf(&custom("tabs_lf"));
    let want = ControlText {
        modifiers: vec![part("Keyboard", None, "Key_LeftShift")],
        ..text("Keyboard", None, "Key_RightControl")
    };
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\">\n\t\t\t<Modifier Device=\"Keyboard\" Key=\"Key_LeftShift\" />\n\t\t</Primary>",
    );
    assert_eq!(s(&out), s(&expected));
    assert!(!s(&out).contains('\r'));
}

#[test]
fn a_slot_is_cleared_the_way_elite_writes_it() {
    let raw = custom("clear");
    let none = ControlText::none();
    let out = set_slot(&raw, "YawLeftButton", Slot::Secondary, &none).unwrap();
    let expected = replaced(
        &raw,
        "<Secondary Device=\"Keyboard\" Key=\"Key_A\" />",
        "<Secondary Device=\"{NoDevice}\" Key=\"\" />",
    );
    assert_eq!(s(&out), s(&expected));

    // With a modifier and a DeviceIndex: both go.
    let out = set_slot(&raw, "HyperSuperCombination", Slot::Primary, &none).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_7\">\r\n      <Modifier Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_2\" />\r\n    </Primary>",
        "<Primary Device=\"{NoDevice}\" Key=\"\" />",
    );
    assert_eq!(s(&out), s(&expected));
    let file = binds::parse(&s(&out)).unwrap();
    let cmd = file
        .commands
        .iter()
        .find(|c| c.id == "HyperSuperCombination")
        .unwrap();
    assert_eq!(cmd.primary, None, "the reader sees an empty slot");
}

#[test]
fn an_axis_binding_changes_and_its_settings_stay() {
    let raw = custom("binding");
    let want = text("vJoy", Some(1), "Joy_YAxis");
    let out = set_slot(&raw, "YawAxisRaw", Slot::Binding, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Binding Device=\"vJoy\" DeviceIndex=\"0\" Key=\"Joy_XAxis\" />",
        "<Binding Device=\"vJoy\" DeviceIndex=\"1\" Key=\"Joy_YAxis\" />",
    );
    assert_eq!(s(&out), s(&expected));
}

#[test]
fn the_first_of_a_duplicated_command_changes_and_the_second_stays() {
    let raw = custom("duplicate");
    let want = text("Mouse", None, "Mouse_4");
    let out = set_slot(&raw, "MouseGUI", Slot::Primary, &want).unwrap();
    let expected = replaced(
        &raw,
        "<Primary Device=\"Mouse\" Key=\"Mouse_2\" />",
        "<Primary Device=\"Mouse\" Key=\"Mouse_4\" />",
    );
    assert_eq!(s(&out), s(&expected));
    assert!(s(&out).contains("<Primary Device=\"Mouse\" Key=\"Mouse_3\" />"));
}

#[test]
fn unknown_shapes_and_bad_text_are_refused() {
    let raw = custom("refusals");
    let key = text("Keyboard", None, "Key_K");
    let o = s(&raw);

    assert_eq!(
        set_slot(&raw, "NoSuchCommand", Slot::Primary, &key),
        Err(PatchError::NoCommand("NoSuchCommand".to_string()))
    );
    // A setting is not a command.
    assert!(matches!(
        set_slot(&raw, "MouseSensitivity", Slot::Primary, &key),
        Err(PatchError::NoCommand(_))
    ));
    // A button command has no Binding.
    assert!(matches!(
        set_slot(&raw, "UseBoostJuice", Slot::Binding, &key),
        Err(PatchError::NoSlot { .. })
    ));
    // An attribute this module doesn't know (BindForge refuses it too).
    let hold = o.replacen(
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" Hold=\"1\" />",
        1,
    );
    assert!(matches!(
        set_slot(hold.as_bytes(), "UseBoostJuice", Slot::Primary, &key),
        Err(PatchError::UnknownShape(_))
    ));
    // A comment inside the slot.
    let comment = o.replacen(
        "<Modifier Device=\"Keyboard\" Key=\"Key_LeftControl\" />",
        "<Modifier Device=\"Keyboard\" Key=\"Key_LeftControl\" /><!-- mine -->",
        1,
    );
    assert!(matches!(
        set_slot(comment.as_bytes(), "LandingGearToggle", Slot::Primary, &key),
        Err(PatchError::UnknownShape(_))
    ));
    // A child that isn't a Modifier.
    let child = o.replacen(
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\" />",
        "<Primary Device=\"Keyboard\" Key=\"Key_RightControl\"><Hold Value=\"1\" /></Primary>",
        1,
    );
    assert!(matches!(
        set_slot(child.as_bytes(), "UseBoostJuice", Slot::Primary, &key),
        Err(PatchError::UnknownShape(_))
    ));
    // Text that would need escaping.
    for bad in ["Key_\"", "Key_&amp", "Key_<", "Key_\n"] {
        assert!(matches!(
            set_slot(
                &raw,
                "UseBoostJuice",
                Slot::Primary,
                &text("Keyboard", None, bad)
            ),
            Err(PatchError::BadText(_))
        ));
    }
    // An empty key on a device.
    assert!(matches!(
        set_slot(
            &raw,
            "UseBoostJuice",
            Slot::Primary,
            &text("Keyboard", None, "")
        ),
        Err(PatchError::BadText(_))
    ));
    // More modifiers than Elite keeps.
    let four = ControlText {
        modifiers: (1..=4)
            .map(|n| part("vJoy", Some(0), &format!("Joy_{n}")))
            .collect(),
        ..key.clone()
    };
    assert!(matches!(
        set_slot(&raw, "UseBoostJuice", Slot::Primary, &four),
        Err(PatchError::BadText(_))
    ));
    // A DTD (entity expansion) and a file that isn't UTF-8.
    let dtd = copy_of("refusals_dtd", "dtd.binds");
    assert!(matches!(
        set_slot(&dtd, "UseBoostJuice", Slot::Primary, &key),
        Err(PatchError::NotXml(_))
    ));
    let mut latin = raw.clone();
    latin.extend_from_slice(b"<!-- \xE9 -->");
    assert_eq!(
        set_slot(&latin, "UseBoostJuice", Slot::Primary, &key),
        Err(PatchError::NotUtf8)
    );
}

#[test]
fn verify_reads_the_slot_back_exactly() {
    let raw = custom("verify");
    let want = text("vJoy", Some(1), "Joy_3");
    let out = set_slot(&raw, "UseBoostJuice", Slot::Primary, &want).unwrap();
    assert!(verify(&out, &expect("UseBoostJuice", Slot::Primary, &want)));
    assert!(verify_change(
        &raw,
        &out,
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
    // Another key, another index, no index, another slot: all false.
    for wrong in [
        text("vJoy", Some(1), "Joy_4"),
        text("vJoy", Some(0), "Joy_3"),
        text("vJoy", None, "Joy_3"),
    ] {
        assert!(!verify(
            &out,
            &expect("UseBoostJuice", Slot::Primary, &wrong)
        ));
    }
    assert!(!verify(
        &out,
        &expect("UseBoostJuice", Slot::Secondary, &want)
    ));
    // The unchanged file does not read as the change.
    assert!(!verify(
        &raw,
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
    // A change outside the slot is caught by verify_change.
    let elsewhere = s(&out).replacen(
        "a key in the extended range",
        "a key in the extended RANGE",
        1,
    );
    assert!(verify(
        elsewhere.as_bytes(),
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
    assert!(!verify_change(
        &raw,
        elsewhere.as_bytes(),
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
    // A file cut short is not a read-back.
    assert!(!verify(
        &out[..out.len() / 2],
        &expect("UseBoostJuice", Slot::Primary, &want)
    ));
}

#[test]
fn the_preset_name_changes_and_nothing_else() {
    let raw = custom("preset_name");
    let out = set_preset_name(&raw, "Mining Layout").unwrap();
    let expected = replaced(
        &raw,
        "PresetName=\"Custom\"",
        "PresetName=\"Mining Layout\"",
    );
    assert_eq!(s(&out), s(&expected));
    let long = "x".repeat(101);
    for bad in [
        "",
        "..",
        "a/b",
        "a\\b",
        "C:",
        "a\"b",
        " lead",
        long.as_str(),
    ] {
        assert!(
            matches!(set_preset_name(&raw, bad), Err(PatchError::BadText(_))),
            "refused: {bad:?}"
        );
    }
}

#[test]
fn start_preset_changes_only_the_chosen_lines() {
    let raw = copy_of("start_preset", "StartPreset.4.start");
    assert_eq!(raw, b"Custom\r\nCustom\r\nCustom\r\nSample2\r\n");
    let out = start_preset_lines(&raw, [None, Some("Mining"), None, None]).unwrap();
    assert_eq!(
        out, b"Custom\r\nMining\r\nCustom\r\nSample2",
        "CRLF kept, no line ending after the last line"
    );

    // The user's file form: LF, no line ending at the end, 38 bytes.
    let lf = b"KeyboardMouseOnly\nCustom\nCustom\nCustom".to_vec();
    assert_eq!(lf.len(), 38);
    let out =
        start_preset_lines(&lf, [Some("Mining"), Some("Mining"), Some("Mining"), None]).unwrap();
    assert_eq!(out, b"Mining\nMining\nMining\nCustom");
    assert_eq!(
        start_preset_lines(&lf, [None; 4]).unwrap(),
        lf,
        "nothing chosen, nothing changed"
    );

    // A BOM is kept.
    let bom = b"\xEF\xBB\xBFA\nB\nC\nD".to_vec();
    assert_eq!(
        start_preset_lines(&bom, [None, None, None, Some("E")]).unwrap(),
        b"\xEF\xBB\xBFA\nB\nC\nE"
    );

    assert!(matches!(
        start_preset_lines(&raw, [Some("a/b"), None, None, None]),
        Err(PatchError::BadText(_))
    ));
    assert!(matches!(
        start_preset_lines(b"A\nB\nC\nD\nE", [None; 4]),
        Err(PatchError::UnknownShape(_))
    ));
    assert!(matches!(
        start_preset_lines(b"A\nB", [None; 4]),
        Err(PatchError::UnknownShape(_))
    ));
}

#[test]
fn every_key_name_comes_back_from_its_scan_code() {
    for entry in keys::entries().iter().filter(|e| e.reason.is_none()) {
        let KeyLookup::Key(k) = keys::lookup(&entry.name) else {
            panic!("{} is a key", entry.name);
        };
        assert_eq!(
            keys::elite_name_of_scan(k.scan, k.extended),
            Some(entry.name.as_str())
        );
    }
    // A key with no counterpart (a Japanese key) is never given.
    assert_eq!(keys::elite_name_of_scan(0x70, false), None);
}

#[test]
fn a_heard_key_with_modifiers_is_keyboard_text() {
    let heard = json!({
        "device": "kbd", "kind": "key", "id": 0x26, "extended": false,
        "modifiers": [{"device": "kbd", "kind": "key", "id": 0x1D, "extended": true}]
    });
    let t = from_heard(&heard, &[]).unwrap();
    assert_eq!(
        t,
        ControlText {
            modifiers: vec![part("Keyboard", None, "Key_RightControl")],
            ..text("Keyboard", None, "Key_L")
        }
    );
    // The listener's identifier form [scan, extended] reads the same.
    let t = from_heard(&json!({"kind": "key", "identifier": [0x1D, 1]}), &[]).unwrap();
    assert_eq!(t, text("Keyboard", None, "Key_RightControl"));
    // More than three held controls.
    let many: Vec<_> = (2..=5).map(|id| json!({"kind": "key", "id": id})).collect();
    assert!(from_heard(&json!({"kind": "key", "id": 0x26, "modifiers": many}), &[]).is_err());
}

#[test]
fn a_heard_mouse_button_is_mouse_text_and_the_wheel_is_refused() {
    let t = from_heard(&json!({"kind": "mouse", "id": 1}), &[]).unwrap();
    assert_eq!(t, text("Mouse", None, "Mouse_1"), "the fixture's form");
    assert!(from_heard(&json!({"kind": "mouse", "id": 10}), &[]).is_err());
}

#[test]
fn a_heard_vjoy_control_is_vjoy_with_its_device_index() {
    // Default order: vJoy 2 is Elite's device index 1 (vjoy_order.rs).
    let button = json!({"device": "v2", "kind": "button", "id": 5, "isVjoy": true, "vjoyId": 2});
    assert_eq!(
        from_heard(&button, &[]).unwrap(),
        text("vJoy", Some(1), "Joy_5")
    );
    // The confirmed order wins.
    let devices = [DeviceId {
        guid: "v2".to_string(),
        device_index: Some(0),
        ..DeviceId::default()
    }];
    assert_eq!(
        from_heard(&button, &devices).unwrap(),
        text("vJoy", Some(0), "Joy_5")
    );
    let hat = json!({"device": "v2", "kind": "hat", "id": 1, "direction": "north", "isVjoy": true, "vjoyId": 2});
    assert_eq!(
        from_heard(&hat, &[]).unwrap(),
        text("vJoy", Some(1), "Joy_POV1Up"),
        "the fixture's CycleNextTarget form"
    );
    let diagonal =
        json!({"kind": "hat", "id": 1, "direction": "north-east", "isVjoy": true, "vjoyId": 2});
    assert!(from_heard(&diagonal, &[]).is_err());
    let half = json!({"kind": "axis", "id": 4, "half": "pos", "isVjoy": true, "vjoyId": 1});
    assert_eq!(
        from_heard(&half, &[]).unwrap(),
        text("vJoy", Some(0), "Pos_Joy_RXAxis"),
        "the fixture's SetSpeedZero form"
    );
    let axis = json!({"kind": "axis", "id": 1, "isVjoy": true, "vjoyId": 1});
    assert_eq!(
        from_heard(&axis, &[]).unwrap(),
        text("vJoy", Some(0), "Joy_XAxis"),
        "the fixture's YawAxisRaw form"
    );
}

#[test]
fn a_heard_stick_is_its_vendor_and_product_ids() {
    let stick = DeviceId {
        guid: "s1".to_string(),
        vid: 0x231D,
        pid: 0x0200,
        ..DeviceId::default()
    };
    let heard = json!({"device": "s1", "kind": "button", "id": 3, "isVjoy": false});
    assert_eq!(
        from_heard(&heard, std::slice::from_ref(&stick)).unwrap(),
        text("231D0200", None, "Joy_3")
    );
    // The ids in the heard JSON when the device list doesn't have it.
    let bare = json!({"device": "x", "kind": "button", "id": 3, "vid": 0x231D, "pid": 0x0200});
    assert_eq!(
        from_heard(&bare, &[]).unwrap(),
        text("231D0200", None, "Joy_3")
    );
    // The name the user's own file already gives it.
    let named = DeviceId {
        elite_name: Some("ThrustMasterWarthogJoystick".to_string()),
        ..stick.clone()
    };
    assert_eq!(
        from_heard(&heard, &[named]).unwrap(),
        text("ThrustMasterWarthogJoystick", None, "Joy_3"),
        "the fixture's FireChaffLauncher form"
    );
    // Two of one model: refused until the order is known, then DeviceIndex.
    let twin = DeviceId {
        guid: "s2".to_string(),
        ..stick.clone()
    };
    assert!(from_heard(&heard, &[stick.clone(), twin.clone()]).is_err());
    let first = DeviceId {
        device_index: Some(0),
        ..stick
    };
    let second = DeviceId {
        device_index: Some(1),
        ..twin
    };
    let heard2 = json!({"device": "s2", "kind": "button", "id": 3});
    assert_eq!(
        from_heard(&heard2, &[first, second]).unwrap(),
        text("231D0200", Some(1), "Joy_3")
    );
    // No ids at all.
    assert!(from_heard(&json!({"device": "?", "kind": "button", "id": 3}), &[]).is_err());
}

#[test]
fn a_heard_control_written_reads_back_through_the_plugins_reader() {
    let raw = custom("heard_round_trip");
    let heard = json!({"device": "v1", "kind": "button", "id": 9, "isVjoy": true, "vjoyId": 1,
        "modifiers": [{"kind": "key", "id": 0x2A}]});
    let t = from_heard(&heard, &[]).unwrap();
    let out = set_slot(&raw, "ToggleCargoScoop", Slot::Primary, &t).unwrap();
    let file = binds::parse(&s(&out)).unwrap();
    let cmd = file
        .commands
        .iter()
        .find(|c| c.id == "ToggleCargoScoop")
        .unwrap();
    let slot = cmd.primary.as_ref().unwrap();
    assert_eq!(slot.control.device, "vJoy");
    assert_eq!(slot.control.device_index, 0);
    assert_eq!(slot.control.key, "Joy_9");
    assert_eq!(slot.modifiers.len(), 1);
    assert_eq!(slot.modifiers[0].key, "Key_LeftShift");
}

// M15/Q7. Fails on the old code: there is no `set_slots` (each slot was changed by re-reading the
// whole file, about seven reads per slot). Many slots at once give the same bytes as one by one.
#[test]
fn many_slots_against_one_read_give_the_same_bytes_as_one_by_one() {
    let raw = custom("many_slots");
    let mut with_mod = text("vJoy", Some(1), "Joy_12");
    with_mod.modifiers = vec![part("Keyboard", None, "Key_LeftShift")];
    let changes = vec![
        Change {
            command: "YawLeftButton".into(),
            slot: Slot::Primary,
            text: text("Keyboard", None, "Key_Q"),
        },
        Change {
            command: "YawLeftButton".into(),
            slot: Slot::Secondary,
            text: ControlText::none(),
        },
        Change {
            command: "LandingGearToggle".into(),
            slot: Slot::Primary,
            text: text("vJoy", Some(0), "Joy_2"),
        },
        Change {
            command: "UseBoostJuice".into(),
            slot: Slot::Primary,
            text: with_mod,
        },
        Change {
            command: "YawAxisRaw".into(),
            slot: Slot::Binding,
            text: text("vJoy", Some(1), "Joy_YAxis"),
        },
        Change {
            command: "FireChaffLauncher".into(),
            slot: Slot::Primary,
            text: text("044FB10A", None, "Joy_3"),
        },
    ];
    let mut one_by_one = raw.clone();
    for c in &changes {
        one_by_one = set_slot(&one_by_one, &c.command, c.slot, &c.text).unwrap();
    }
    let at_once = set_slots(&raw, &changes).unwrap();
    assert_eq!(s(&at_once), s(&one_by_one));
    let expects: Vec<Expect> = changes
        .iter()
        .map(|c| expect(&c.command, c.slot, &c.text))
        .collect();
    assert!(verify_changes(&raw, &at_once, &expects));
    // A change outside the named slots is caught.
    let tampered = replaced(&at_once, "Key=\"Key_Mute\"", "Key=\"Key_M\"");
    assert!(!verify_changes(&raw, &tampered, &expects));
    // The same slot twice is refused.
    let twice = vec![changes[0].clone(), changes[0].clone()];
    assert!(matches!(
        set_slots(&raw, &twice),
        Err(PatchError::UnknownShape(_))
    ));
}

// Low. Fails on the old code: `* ? |`, Windows' device names and a trailing dot were taken as
// preset names, so Make Active planned a file Windows can't make (or makes as a device).
#[test]
fn preset_names_refuse_what_windows_cant_take_as_a_file_name() {
    for bad in [
        "a*b",
        "a?b",
        "a|b",
        "a<b",
        "a>b",
        "CON",
        "con",
        "Nul",
        "PRN",
        "AUX",
        "COM1",
        "com9",
        "LPT1",
        "lpt9",
        "CON.layout",
        "COM1 .x",
        "Mining.",
        "Mining ",
    ] {
        assert!(!name_ok(bad), "refused: {bad:?}");
    }
    for good in [
        "Mining Layout",
        "Console",
        "COM10",
        "LPT",
        "Com 1",
        "Nullsec",
        "v2.1",
    ] {
        assert!(name_ok(good), "taken: {good:?}");
    }
}
