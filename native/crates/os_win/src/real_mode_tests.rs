// SPDX-License-Identifier: GPL-3.0-only

//! The real ports refuse while real mode is off (GUARD-FIX, incident 2026-12-12). Each call
//! is chosen so that even a missing guard does nothing on the PC (a missing program, a zero
//! mouse move, a reserved address), and each answer tells a refusal from a real try.

use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::real_mode::{self, REFUSED_TEXT};
use gremlin_core::screen_saver::disabler::{DisablerSeams, LaunchError};
use gremlin_core::screen_saver::WindowsApi;

use crate::launcher::{ProcessApi, WinApi as LaunchApi};
use crate::osc_net::OscShared;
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

#[test]
fn run_bounded_starts_nothing() {
    // Even a missing guard would only run `cmd /c echo` (harmless); a refusal is None.
    let command = ["cmd".to_owned(), "/c".to_owned(), "echo x".to_owned()];
    assert_eq!(
        crate::instance_win::run_bounded(&command, Duration::from_secs(5), &SystemClock),
        None
    );
}

#[test]
fn ending_other_programs_is_refused() {
    // A pid no process has: a missing guard would only fail to open it, then wait on the
    // virtual clock; a refusal returns before the wait, so the clock stays put.
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO);
    crate::instance_win::terminate_processes(&[u32::MAX], &clock);
    assert_eq!(clock.monotonic(), Duration::ZERO);
}

#[test]
fn the_osc_listener_refuses_a_host_beyond_loopback() {
    // 192.0.2.1 is TEST-NET-1: even a missing guard could not bind it (a different error).
    let error = crate::osc_net::OscListener::start("192.0.2.1", 0, OscShared::new())
        .err()
        .map(|e| e.to_string());
    assert_eq!(error.as_deref(), Some(REFUSED_TEXT));
    // Loopback with an OS-picked port is what tests use, and it still works.
    assert!(crate::osc_net::OscListener::start("127.0.0.1", 0, OscShared::new()).is_ok());
}

#[test]
fn loopback_hosts_are_told_from_the_rest() {
    use crate::osc_net::is_loopback_host;
    for yes in ["127.0.0.1", "localhost", "LOCALHOST", " ::1 ", "127.5.5.5"] {
        assert!(is_loopback_host(yes), "{yes}");
    }
    for no in ["0.0.0.0", "", "192.168.1.5", "example.com", "::"] {
        assert!(!is_loopback_host(no), "{no}");
    }
}

#[test]
fn the_local_address_list_does_not_ask_the_network() {
    use crate::osc_discovery::mdns::SystemHost;
    use crate::osc_discovery::HostInfo;
    assert_eq!(
        SystemHost.local_ipv4_addresses(),
        vec!["127.0.0.1".to_owned(), "0.0.0.0".to_owned()]
    );
}

#[test]
fn the_foreground_watcher_reads_nothing() {
    // FG-WATCH: an unguarded port would answer this test's own program path.
    use gremlin_core::process_monitor::ForegroundSource;
    let port = crate::foreground_watch::WinForeground;
    assert_eq!(port.foreground_pid(), 0);
    assert_eq!(port.image_path(std::process::id()), "");
}
