// SPDX-License-Identifier: GPL-3.0-only

//! The host and the real launcher over a temporary folder: the tester is looked for beside
//! the program, a missing one answers the "not built" text, and the real launcher refuses to
//! start anything under a test run.

use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_os_win::input_tester_link::{HidRow, HidhideRead, Stick, Vjoy, NOT_BUILT};

use super::*;

/// A PC with nothing to read.
struct NoSources;

impl Sources for NoSources {
    fn hidhide_managed(&self) -> Result<bool, String> {
        Ok(false)
    }
    fn driver_state(&self) -> Result<Option<HidhideRead>, String> {
        Ok(None)
    }
    fn watch_state(&self) -> Option<HidhideRead> {
        None
    }
    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        Ok(None)
    }
    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        Ok(None)
    }
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        Ok(None)
    }
    fn game_paths(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn hid_rows(&self) -> Result<Vec<HidRow>, String> {
        Ok(Vec::new())
    }
    fn stick_rows(&self, _: &Stick, _: &[HidRow]) -> Result<Vec<HidRow>, String> {
        Ok(Vec::new())
    }
    fn physical_devices(&self) -> Result<Vec<Option<Stick>>, String> {
        Ok(Vec::new())
    }
    fn vjoy_devices(&self) -> Result<Vec<Option<Vjoy>>, String> {
        Ok(Vec::new())
    }
    fn device_name(&self, _: &str) -> Result<String, String> {
        Err("none".to_owned())
    }
    fn target_texts(&self, _: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn plugged_xbox_pads(&self) -> Result<Vec<i64>, String> {
        Ok(Vec::new())
    }
    fn xbox_module_pads(&self) -> Vec<i64> {
        Vec::new()
    }
    fn xbox_slot(&self, _: i64) -> Result<Option<i64>, String> {
        Ok(None)
    }
}

fn ports() -> HostPorts {
    HostPorts {
        setup_fingerprint: Box::new(String::new),
        device_change: Box::new(|_| Ok(())),
        result_traced: Box::new(|_| {}),
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tl-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("program")).expect("program folder");
    std::fs::create_dir_all(dir.join("data")).expect("data folder");
    dir
}

fn clock() -> Arc<VirtualClock> {
    Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
        Duration::ZERO,
    ))
}

#[test]
fn the_tester_is_looked_for_beside_the_program() {
    let dir = folder("beside");
    let host = AppHost::new(
        &dir.join("program"),
        &dir.join("user"),
        &dir.join("data"),
        clock(),
        ports(),
    );
    assert_eq!(
        host.tester_exe(),
        dir.join("program").join(TESTER_EXE).display().to_string()
    );
    assert_eq!(host.user_folder(), dir.join("user").display().to_string());
    assert_eq!(host.data_folder(), dir.join("data").display().to_string());
    let link = tester_link(host, Arc::new(NoSources), clock(), false);
    assert!(!link.built());
    assert_eq!(link.launch(false), NOT_BUILT);
    assert!(
        !link.expected_file().exists(),
        "nothing is written when it isn't built"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_real_launcher_starts_nothing_under_test() {
    let dir = folder("refuses");
    std::fs::write(dir.join("program").join(TESTER_EXE), b"not a program").expect("exe");
    let host = AppHost::new(
        &dir.join("program"),
        &dir.join("user"),
        &dir.join("data"),
        clock(),
        ports(),
    );
    let link = tester_link(host, Arc::new(NoSources), clock(), false);
    assert!(link.built());
    let answer = link.launch(false);
    assert!(
        answer.starts_with("The Input Tester couldn't start: "),
        "{answer}"
    );
    assert!(!link.running());
    // expected.json was written before the start was asked
    assert!(link.expected_file().is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

// Test mode: the same built tester, but the launcher starts nothing and answers no error (the
// real launcher's refusal came up as a blocking message in the window audit, K3).
#[test]
fn test_mode_starts_nothing_and_answers_no_error() {
    let dir = folder("test_mode");
    std::fs::write(dir.join("program").join(TESTER_EXE), b"not a program").expect("exe");
    let host = AppHost::new(
        &dir.join("program"),
        &dir.join("user"),
        &dir.join("data"),
        clock(),
        ports(),
    );
    let link = tester_link(host, Arc::new(NoSources), clock(), true);
    assert!(link.built());
    assert_eq!(link.launch(false), "");
    assert!(!link.running());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_local_time_follows_the_program_clock() {
    let dir = folder("time");
    let host = AppHost::new(
        &dir.join("program"),
        &dir.join("user"),
        &dir.join("data"),
        clock(),
        ports(),
    );
    let now = host.local_now();
    let expected = unix_to_local(1_800_000_000, 0, &local_offset).expect("in range");
    assert_eq!(now, expected);
    assert_eq!(now.year, 2027);
    let _ = std::fs::remove_dir_all(&dir);
}
