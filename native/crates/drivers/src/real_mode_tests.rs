// SPDX-License-Identifier: GPL-3.0-only

//! The real driver ports refuse while real mode is off (GUARD-FIX, incident 2026-12-12).

use crate::hidhide::Control;

#[test]
fn the_hidhide_driver_is_not_opened() {
    assert!(gremlin_core::real_mode::refused());
    // A real try answers the open (read-only) or ERROR_FILE_NOT_FOUND, never 5.
    match crate::hidhide::win::WinControl.open() {
        Err(code) => assert_eq!(code, 5),
        Ok(_) => panic!("the HidHide driver was opened"),
    }
}

#[test]
fn the_xinput_dll_is_not_loaded() {
    assert!(gremlin_core::real_mode::refused());
    // Every Windows install has xinput1_4.dll, so an unguarded load would be `Some`.
    let reader = crate::tester_probe::XInputReader::load();
    assert!(!reader.is_loaded());
    assert!(reader.state(1).is_none());
}
