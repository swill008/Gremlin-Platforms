// SPDX-License-Identifier: GPL-3.0-only

//! The real ports refuse while real mode is off (GUARD-FIX, incident 2026-12-12). Each call
//! is chosen so that even a missing guard does nothing on the PC (a missing program, a zero
//! mouse move, a reserved address), and each answer tells a refusal from a real try.

use std::sync::Arc;
use std::time::Duration;

use gremlin_core::real_mode::{self, REFUSED_TEXT};
use gremlin_core::screen_saver::disabler::{DisablerSeams, LaunchError};
use gremlin_core::screen_saver::WindowsApi;

use crate::launcher::{ProcessApi, WinApi as LaunchApi};
use crate::screen_saver_win::{RealDisablerSeams, WinApi as SaverApi};

const MISSING: &str = "C:\\gremlin-guard-test-missing\\no-such-program.exe";

#[test]
fn real_mode_is_off_in_tests() {
    assert!(!real_mode::enabled());
    assert!(real_mode::refused());
}

#[test]
fn starting_a_program_refuses() {
    // A real try at a missing program answers ERROR_FILE_NOT_FOUND / PATH_NOT_FOUND, not 5.
    assert_eq!(LaunchApi.create_process(MISSING, ""), Err(5));
    assert!(!LaunchApi.shell_runas(MISSING, "", ""));
}

#[test]
fn the_elevated_device_helper_launch_refuses() {
    let seams = RealDisablerSeams::default();
    match seams.launch(MISSING, "") {
        Err(LaunchError::Failed(text)) => assert_eq!(text, REFUSED_TEXT),
        Err(LaunchError::Refused) => panic!("reached the elevation prompt"),
        Ok(_) => panic!("the helper started"),
    }
}

#[test]
fn the_screen_saver_and_display_off_refuse() {
    let api = SaverApi::new();
    assert_eq!(
        api.start_screen_saver(MISSING),
        Err(REFUSED_TEXT.to_owned())
    );
    assert_eq!(api.power_off_displays(), Err(REFUSED_TEXT.to_owned()));
}

#[test]
fn send_input_sends_nothing() {
    // A zero mouse move: Windows would take 1 record.
    assert_eq!(
        crate::sendinput::send_input(&[crate::sendinput::motion_input(0, 0)]),
        0
    );
}

#[test]
fn the_network_beyond_loopback_refuses() {
    let client = crate::http::HttpClient::new(false, Arc::new(crate::http::SystemProxySource));
    // 192.0.2.1 is reserved for documentation (TEST-NET-1): never a real host.
    let answer = client.fetch("http://192.0.2.1/", Duration::from_millis(200));
    assert_eq!(answer, Err(REFUSED_TEXT.to_owned()));
}
