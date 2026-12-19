// SPDX-License-Identifier: GPL-3.0-only
//! The key-name table (S21): one check per name against DirectInput's codes.
#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use elite_dangerous::keys::{self, Key, KeyLookup};

fn plain(scan: u8) -> KeyLookup {
    KeyLookup::Key(Key {
        scan,
        extended: false,
    })
}
fn ext(scan: u8) -> KeyLookup {
    KeyLookup::Key(Key {
        scan,
        extended: true,
    })
}

#[test]
fn every_name_has_the_scan_code_directinput_gives_it() {
    let expected: &[(&str, KeyLookup)] = &[
        ("Key_Escape", plain(0x01)),
        ("Key_1", plain(0x02)),
        ("Key_0", plain(0x0B)),
        ("Key_Minus", plain(0x0C)),
        ("Key_Equals", plain(0x0D)),
        ("Key_Backspace", plain(0x0E)),
        ("Key_Tab", plain(0x0F)),
        ("Key_LeftBracket", plain(0x1A)),
        ("Key_RightBracket", plain(0x1B)),
        ("Key_Enter", plain(0x1C)),
        ("Key_LeftControl", plain(0x1D)),
        ("Key_SemiColon", plain(0x27)),
        ("Key_Apostrophe", plain(0x28)),
        ("Key_Grave", plain(0x29)),
        ("Key_LeftShift", plain(0x2A)),
        ("Key_BackSlash", plain(0x2B)),
        ("Key_Comma", plain(0x33)),
        ("Key_Period", plain(0x34)),
        ("Key_Slash", plain(0x35)),
        ("Key_RightShift", plain(0x36)),
        ("Key_Numpad_Multiply", plain(0x37)),
        ("Key_LeftAlt", plain(0x38)),
        ("Key_Space", plain(0x39)),
        ("Key_CapsLock", plain(0x3A)),
        ("Key_F1", plain(0x3B)),
        ("Key_F10", plain(0x44)),
        ("Key_NumLock", plain(0x45)),
        ("Key_ScrollLock", plain(0x46)),
        ("Key_Numpad_7", plain(0x47)),
        ("Key_Numpad_8", plain(0x48)),
        ("Key_Numpad_9", plain(0x49)),
        ("Key_Numpad_Subtract", plain(0x4A)),
        ("Key_Numpad_4", plain(0x4B)),
        ("Key_Numpad_5", plain(0x4C)),
        ("Key_Numpad_6", plain(0x4D)),
        ("Key_Numpad_Add", plain(0x4E)),
        ("Key_Numpad_1", plain(0x4F)),
        ("Key_Numpad_2", plain(0x50)),
        ("Key_Numpad_3", plain(0x51)),
        ("Key_Numpad_0", plain(0x52)),
        ("Key_Numpad_Decimal", plain(0x53)),
        ("Key_OEM_102", plain(0x56)),
        ("Key_F11", plain(0x57)),
        ("Key_F12", plain(0x58)),
        ("Key_F13", plain(0x64)),
        ("Key_F14", plain(0x65)),
        ("Key_F15", plain(0x66)),
        ("Key_Numpad_Equals", ext(0x0D)),
        ("Key_Numpad_Enter", ext(0x1C)),
        ("Key_RightControl", ext(0x1D)),
        ("Key_Numpad_Comma", ext(0x33)),
        ("Key_Numpad_Divide", ext(0x35)),
        ("Key_SYSRQ", ext(0x37)),
        ("Key_RightAlt", ext(0x38)),
        ("Key_Pause", ext(0x45)),
        ("Key_Home", ext(0x47)),
        ("Key_UpArrow", ext(0x48)),
        ("Key_PageUp", ext(0x49)),
        ("Key_LeftArrow", ext(0x4B)),
        ("Key_RightArrow", ext(0x4D)),
        ("Key_End", ext(0x4F)),
        ("Key_DownArrow", ext(0x50)),
        ("Key_PageDown", ext(0x51)),
        ("Key_Insert", ext(0x52)),
        ("Key_Delete", ext(0x53)),
        ("Key_LeftWin", ext(0x5B)),
        ("Key_RightWin", ext(0x5C)),
        ("Key_Apps", ext(0x5D)),
    ];
    for (name, want) in expected {
        assert_eq!(keys::lookup(name), *want, "{name}");
    }
    // Letters sit on the QWERTY rows' scan codes.
    for (row, first) in [
        ("QWERTYUIOP", 0x10u8),
        ("ASDFGHJKL", 0x1E),
        ("ZXCVBNM", 0x2C),
    ] {
        for (i, c) in row.chars().enumerate() {
            let scan = first + u8::try_from(i).unwrap();
            assert_eq!(keys::lookup(&format!("Key_{c}")), plain(scan), "Key_{c}");
        }
    }
    // The digit row 1..9.
    for n in 1..=9u8 {
        assert_eq!(
            keys::lookup(&format!("Key_{n}")),
            plain(0x01 + n),
            "Key_{n}"
        );
    }
    // Function keys F1..F10.
    for n in 1..=10u8 {
        assert_eq!(
            keys::lookup(&format!("Key_F{n}")),
            plain(0x3A + n),
            "Key_F{n}"
        );
    }
}

#[test]
fn the_table_has_no_duplicates_and_every_entry_resolves() {
    let entries = keys::entries();
    assert!(
        entries.len() > 140,
        "the whole Help.txt list: {}",
        entries.len()
    );
    for (i, e) in entries.iter().enumerate() {
        assert!(
            !entries[..i]
                .iter()
                .any(|o| o.name.eq_ignore_ascii_case(&e.name)),
            "{} twice",
            e.name
        );
        match &e.reason {
            None => {
                let dik = e.dik.unwrap();
                assert_eq!(
                    keys::lookup(&e.name),
                    KeyLookup::Key(keys::key_from_dik(dik)),
                    "{}",
                    e.name
                );
                assert!(
                    !entries[..i]
                        .iter()
                        .any(|o| o.reason.is_none() && o.dik == e.dik),
                    "{} shares a code",
                    e.name
                );
            }
            Some(reason) => {
                assert!(!reason.is_empty(), "{} needs a reason", e.name);
                assert_eq!(
                    keys::lookup(&e.name),
                    KeyLookup::NoCounterpart(reason.clone())
                );
            }
        }
    }
}

#[test]
fn names_with_no_counterpart_are_listed_as_such() {
    for name in [
        "Key_Kana",
        "Key_Mute",
        "Key_WebHome",
        "Key_GreenModifier",
        "Key_OrangeModifier",
        "Key_Power",
    ] {
        assert!(
            matches!(keys::lookup(name), KeyLookup::NoCounterpart(_)),
            "{name}"
        );
    }
    assert_eq!(keys::lookup("Key_NotAKey"), KeyLookup::Unknown);
}

#[test]
fn shown_names_read_well() {
    assert_eq!(keys::display_name("Key_L"), "L");
    assert_eq!(keys::display_name("Key_LeftControl"), "Left Control");
    assert_eq!(keys::display_name("Key_Numpad_0"), "Numpad 0");
    assert_eq!(
        keys::name_of_scan(0x1D, true).as_deref(),
        Some("Right Control")
    );
    assert_eq!(keys::name_of_scan(0x26, false).as_deref(), Some("L"));
}
