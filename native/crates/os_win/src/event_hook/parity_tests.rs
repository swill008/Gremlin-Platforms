// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's (J3 checklist item 3). Golden:
//! `test/golden_files/parity2_expected.json` (saved answers, kept by hand, taken from the old program's own
//! `_keyboard_event` and `_mouse_event` on real `KBDLLHOOKSTRUCT` / `MSLLHOOKSTRUCT` memory
//! and records the event each call hands to its callbacks).
//!
//! Not covered: installing a hook, the message loop, the re-hook timer and the late-key
//! decision (`GetTickCount() - msg.time > SLOW_KEY_MS`, inline in the hook callback), and
//! `KeyEvent.__str__` (no Rust twin). They need the OS.

use windows::Win32::UI::WindowsAndMessaging::KBDLLHOOKSTRUCT_FLAGS;

use super::*;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    all["event_hook"].clone()
}

#[test]
fn the_constants_are_python_s() {
    let g = golden();
    assert_eq!(OWN_KEY_MARK as u64, g["own_key_mark"].as_u64().unwrap());
    assert_eq!(u64::from(SLOW_KEY_MS), g["slow_key_ms"].as_u64().unwrap());
    assert_eq!(
        u64::from(REHOOK_EVERY_MS),
        g["rehook_every_ms"].as_u64().unwrap()
    );
    assert_eq!(u64::from(WM_REHOOK), g["wm_rehook"].as_u64().unwrap());
}

/// Every key call the old program made: the event it built (scan code masked to a byte, extended and
/// injected from the flags, own only when injected with the mark, pressed for the two
/// key-down messages), or none (negative code, scan code 0, AltGr's control key 541).
#[test]
fn key_events_match_python_for_every_call() {
    let rows = golden()["keys"].as_array().unwrap().clone();
    assert!(rows.len() > 100, "{} rows", rows.len());
    for row in &rows {
        let msg = KBDLLHOOKSTRUCT {
            vkCode: 0,
            scanCode: row["scan"].as_u64().unwrap() as u32,
            flags: KBDLLHOOKSTRUCT_FLAGS(row["flags"].as_u64().unwrap() as u32),
            time: 0,
            dwExtraInfo: row["extra"].as_u64().unwrap() as usize,
        };
        let got = key_event(
            row["n_code"].as_i64().unwrap() as i32,
            row["w_param"].as_u64().unwrap() as u32,
            &msg,
        );
        let want = &row["event"];
        if want.is_null() {
            assert_eq!(got, None, "{row}");
            continue;
        }
        let got = got.unwrap_or_else(|| panic!("no event for {row}"));
        assert_eq!(
            u64::from(got.scan_code),
            want["scan_code"].as_u64().unwrap(),
            "{row}"
        );
        assert_eq!(
            got.is_extended,
            want["is_extended"].as_bool().unwrap(),
            "{row}"
        );
        assert_eq!(
            got.is_pressed,
            want["is_pressed"].as_bool().unwrap(),
            "{row}"
        );
        assert_eq!(
            got.is_injected,
            want["is_injected"].as_bool().unwrap(),
            "{row}"
        );
        assert_eq!(got.is_own, want["is_own"].as_bool().unwrap(), "{row}");
    }
}

/// Every mouse call the old program made: none for a move or a code other than 0; otherwise the
/// button (left, right, middle, back and forward by the high word's bits, wheel up and down
/// only for exactly 120 and 65416 in the high word, else no name) and pressed (true unless
/// the message is a button-up).
#[test]
fn mouse_events_match_python_for_every_call() {
    let rows = golden()["mouse"].as_array().unwrap().clone();
    assert!(rows.len() > 100, "{} rows", rows.len());
    for row in &rows {
        let msg = MSLLHOOKSTRUCT {
            mouseData: row["mouse_data"].as_u64().unwrap() as u32,
            ..Default::default()
        };
        let got = mouse_event(
            row["n_code"].as_i64().unwrap() as i32,
            row["w_param"].as_u64().unwrap() as u32,
            &msg,
        );
        let want = &row["event"];
        if want.is_null() {
            assert_eq!(got, None, "{row}");
            continue;
        }
        let got = got.unwrap_or_else(|| panic!("no event for {row}"));
        let button = got.button.map(|b| b as i64);
        assert_eq!(button, want["button"].as_i64(), "{row}");
        assert_eq!(
            got.is_pressed,
            want["is_pressed"].as_bool().unwrap(),
            "{row}"
        );
    }
}
