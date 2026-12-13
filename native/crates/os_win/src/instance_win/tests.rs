// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/shell_expected.json` (made by today's Python and
//! PySide6's `QLockFile`: `make_shell_expected.py`). The lock tests use real lock files in a
//! temporary folder and processes this test starts; nothing here shows a box or touches
//! another program's process.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/shell_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn temp_folder(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("gremlin_instance_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// `try_lock` on a virtual clock: the sleeps between tries are stepped from here (bounded).
fn try_lock_stepping(path: &Path) -> (Option<InstanceLock>, Duration) {
    let clock = VirtualClock::starting_now();
    let (sender, receiver) = mpsc::channel();
    let path = path.to_owned();
    let worker_clock = clock.clone();
    let worker = std::thread::Builder::new()
        .name("lock-test".to_owned())
        .spawn(move || {
            let _ = sender.send(InstanceLock::try_lock(&path, LOCK_WAIT, &worker_clock));
        })
        .unwrap();
    let real = SystemClock;
    let started = real.monotonic();
    let lock = loop {
        if let Ok(result) = receiver.try_recv() {
            break result;
        }
        assert!(
            real.monotonic() - started < Duration::from_secs(20),
            "try_lock did not finish"
        );
        if clock.sleeping() > 0 {
            clock.step(Duration::from_millis(100));
        } else {
            real.sleep(Duration::from_millis(2));
        }
    };
    worker.join().unwrap();
    (lock, clock.elapsed())
}

#[test]
fn the_lock_file_has_qts_content_and_is_exclusive() {
    let g = golden();
    let folder = temp_folder("lock");
    let path = folder.join("gremlin.lock");
    let (first, _) = try_lock_stepping(&path);
    let first = first.expect("the first lock");
    assert!(g["lock"]["first_locks"].as_bool().unwrap());
    let text = std::fs::read_to_string(&path).unwrap();
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines[0], std::process::id().to_string());
    assert_eq!(lines[1], own_app_name());
    // pid, program, machine name, machine id, an empty boot id, then the end (Qt's content).
    assert_eq!(lines[2], std::env::var("COMPUTERNAME").unwrap());
    assert_eq!(lines[3], machine_guid());
    assert!(!lines[3].is_empty());
    assert_eq!((lines[4], lines.len()), ("", 6));
    assert!(g["lock"]["host_line_is_computername"].as_bool().unwrap());
    assert!(g["lock"]["id_line_is_machine_guid"].as_bool().unwrap());
    assert!(g["lock"]["boot_line_is_empty"].as_bool().unwrap());
    assert!(g["lock"]["ends_with_one_newline_after_boot"]
        .as_bool()
        .unwrap());
    let info = read_lock_info(&path).unwrap();
    assert_eq!(info.pid, std::process::id());
    assert_eq!(lock_owner_pid(&path), Some(std::process::id()));

    // A second try while it is held waits Qt's 100 ms on the clock and fails.
    let (second, waited) = try_lock_stepping(&path);
    assert_eq!(
        second.is_some(),
        g["lock"]["second_locks_while_held"].as_bool().unwrap()
    );
    assert!(g["lock"]["second_waited_at_least_100ms"].as_bool().unwrap());
    assert!(waited >= LOCK_WAIT, "{waited:?}");

    // Unlocking removes the file; a new lock can be taken.
    first.unlock();
    assert_eq!(
        !path.exists(),
        g["lock"]["file_removed_by_unlock"].as_bool().unwrap()
    );
    let (third, _) = try_lock_stepping(&path);
    assert!(third.is_some());
    drop(third);
    assert!(!path.exists(), "dropping unlocks");
    let _ = std::fs::remove_dir_all(&folder);
}

fn set_age(path: &Path, seconds: u64) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(SystemClock.now() - Duration::from_secs(seconds))
        .unwrap();
}

#[test]
fn a_left_over_lock_file_is_taken_or_respected_as_qt_does() {
    let g = golden();
    let own_pid = std::process::id();
    let name = own_app_name();
    let host = host_name();
    let guid = machine_guid();
    // (golden name, content, age in seconds)
    let cases: Vec<(&str, String, u64)> = vec![
        ("dead pid", format!("999999\n{name}\n{host}\n\n"), 0),
        (
            "live pid, same name, fresh",
            format!("{own_pid}\n{name}\n{host}\n\n"),
            0,
        ),
        (
            "live pid, same name, old",
            format!("{own_pid}\n{name}\n{host}\n\n"),
            60,
        ),
        (
            "live pid, other name",
            format!("{own_pid}\nsome other program\n{host}\n\n"),
            0,
        ),
        (
            "live pid, empty name",
            format!("{own_pid}\n\n{host}\n\n"),
            0,
        ),
        (
            "dead pid, other host",
            format!("999999\n{name}\nanother-pc\n\n"),
            0,
        ),
        (
            "live pid, other host, fresh",
            format!("{own_pid}\nother\nanother-pc\n\n"),
            0,
        ),
        (
            "live pid, other host, old",
            format!("{own_pid}\nother\nanother-pc\n\n"),
            60,
        ),
        (
            "live pid, same name, own machine id",
            format!("{own_pid}\n{name}\n{host}\n{guid}\n\n"),
            0,
        ),
        (
            "live pid, same name, other machine id, fresh",
            format!("{own_pid}\n{name}\n{host}\nnot-this-machine\n\n"),
            0,
        ),
        (
            "dead pid, other machine id, fresh",
            format!("999999\n{name}\n{host}\nnot-this-machine\n\n"),
            0,
        ),
        (
            "live pid, same name, a boot id",
            format!("{own_pid}\n{name}\n{host}\n{guid}\nsome-boot\n"),
            0,
        ),
        ("not a lock file, fresh", "junk".to_owned(), 0),
        ("not a lock file, old", "junk".to_owned(), 60),
    ];
    let wanted = g["lock"]["leftover"].as_object().unwrap();
    assert_eq!(cases.len(), wanted.len());
    for (case, content, age) in cases {
        let folder = temp_folder("leftover");
        let path = folder.join("gremlin.lock");
        std::fs::write(&path, content).unwrap();
        if age > 0 {
            set_age(&path, age);
        }
        let (lock, _) = try_lock_stepping(&path);
        assert_eq!(lock.is_some(), wanted[case].as_bool().unwrap(), "{case}");
        drop(lock);
        let _ = std::fs::remove_dir_all(&folder);
    }
    assert_eq!(
        g["lock"]["stale_time_ms"].as_u64().unwrap(),
        STALE_LOCK.as_millis() as u64
    );
    assert_eq!(
        g["lock"]["wait_ms"].as_u64().unwrap(),
        LOCK_WAIT.as_millis() as u64
    );
}

#[test]
fn a_lock_in_a_missing_folder_is_refused_without_waiting() {
    let folder = temp_folder("missing");
    let clock = VirtualClock::starting_now();
    let lock = InstanceLock::try_lock(&folder.join("no").join("gremlin.lock"), LOCK_WAIT, &clock);
    assert!(lock.is_none());
    assert_eq!(
        clock.elapsed(),
        Duration::ZERO,
        "an unknown error does not wait"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn lock_info_reads_the_first_lines_and_refuses_what_is_not_a_lock() {
    let folder = temp_folder("info");
    let path = folder.join("x.lock");
    std::fs::write(&path, "123\r\nName\r\nhost\r\n").unwrap();
    assert_eq!(
        read_lock_info(&path),
        Some(LockInfo {
            pid: 123,
            app_name: "Name".to_owned(),
            host_name: "host".to_owned(),
            host_id: String::new(),
            boot_id: String::new(),
        })
    );
    for bad in ["", "junk", "0\nx\ny\n", "-4\nx\n", "12x\n"] {
        std::fs::write(&path, bad).unwrap();
        assert_eq!(read_lock_info(&path), None, "{bad:?}");
    }
    assert_eq!(lock_owner_pid(&folder.join("missing.lock")), None);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_process_tree_is_this_process_and_its_parent() {
    let tree = this_process_tree();
    let own = std::process::id();
    assert!(tree.contains(&own));
    let parents = process_parents();
    let parent = parents[&own];
    assert!(tree.contains(&parent));
    assert_eq!(tree.len(), if parent == own { 1 } else { 2 });
}

#[test]
fn the_image_name_is_the_programs_file_name_in_lower_case() {
    let exe = std::env::current_exe().unwrap();
    let want = exe.file_name().unwrap().to_string_lossy().to_lowercase();
    assert_eq!(process_image_name(std::process::id()), want);
    assert_eq!(process_image_name(0), "");
    assert_eq!(process_image_name(999_999), "");
}

#[test]
fn the_command_line_query_and_its_answer_read_as_python_did() {
    let g = golden();
    let c = &g["command_line"];
    let args: Vec<String> = c["args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(command_line_query(), args);
    assert_eq!(c["timeout"].as_u64().unwrap(), COMMAND_LINE_LIMIT.as_secs());
    assert_eq!(
        c["creationflags"].as_u64().unwrap(),
        u64::from(CREATE_NO_WINDOW)
    );
    for case in c["parse"].as_array().unwrap() {
        let wanted: BTreeSet<u32> = case["pids"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| u32::try_from(v.as_u64().unwrap()).ok())
            .collect();
        assert_eq!(parse_pids(case["stdout"].as_str().unwrap()), wanted);
    }
}

#[test]
fn a_command_runs_with_no_window_and_its_output_is_read() {
    let out = run_bounded_unchecked(
        &["cmd".to_owned(), "/c".to_owned(), "echo 4242".to_owned()],
        Duration::from_secs(20),
        &SystemClock,
    );
    assert_eq!(out.unwrap().trim(), "4242");
    assert_eq!(
        run_bounded_unchecked(
            &["no-such-program-gremlin".to_owned()],
            Duration::from_secs(1),
            &SystemClock
        ),
        None
    );
}

#[test]
fn a_command_that_takes_too_long_is_ended() {
    let started = SystemClock.monotonic();
    let out = run_bounded_unchecked(
        &[
            "ping".to_owned(),
            "-n".to_owned(),
            "30".to_owned(),
            "127.0.0.1".to_owned(),
        ],
        Duration::from_millis(300),
        &SystemClock,
    );
    assert_eq!(out, None);
    assert!(SystemClock.monotonic() - started < Duration::from_secs(10));
}

#[test]
fn another_process_is_ended_and_this_ones_tree_is_not() {
    let mut child = Command::new("ping")
        .args(["-n", "60", "127.0.0.1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let clock = VirtualClock::starting_now();
    let own = std::process::id();
    let child_id = child.id();
    let worker_clock = clock.clone();
    let worker = std::thread::spawn(move || terminate_unchecked(&[own, child_id], &worker_clock));
    // The call waits 0.4 s on the clock at the end.
    let real = SystemClock;
    let started = real.monotonic();
    while !worker.is_finished() {
        assert!(
            real.monotonic() - started < Duration::from_secs(20),
            "stuck"
        );
        if clock.sleeping() > 0 {
            clock.step(AFTER_TERMINATE);
        } else {
            real.sleep(Duration::from_millis(2));
        }
    }
    worker.join().unwrap();
    let mut status = None;
    for _ in 0..200 {
        status = child.try_wait().unwrap();
        if status.is_some() {
            break;
        }
        real.sleep(Duration::from_millis(25));
    }
    assert_eq!(
        status.and_then(|s| s.code()),
        Some(1),
        "ended with exit code 1"
    );
    assert!(clock.elapsed() >= AFTER_TERMINATE);
    // This test is still running: its own id was skipped.
    assert!(crate::process::process_alive(own));
}

#[test]
fn windows_with_the_programs_name_are_listed_only_for_other_copies() {
    // Read-only: lists the windows on this PC whose title has "Gremlin-Platforms" and whose
    // process the callback accepts; refusing every process finds none.
    let protected = this_process_tree();
    assert!(gremlin_windows(&protected, &mut |_| false).is_empty());
    // A callback that accepts is asked only about other processes.
    let mut asked = Vec::new();
    let _ = gremlin_windows(&protected, &mut |pid| {
        asked.push(pid);
        true
    });
    assert!(asked.iter().all(|pid| !protected.contains(pid)));
}
