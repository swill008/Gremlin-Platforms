// SPDX-License-Identifier: GPL-3.0-only

//! The edit lock over the Run's scope against `gremlin.binding_summary.editing_locked`
//! (`test/golden_files/make_edit_lock_expected.py`), and the lock read while Runs start and
//! stop on other threads.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use serde_json::Value;

use super::*;

const GOLDEN: &str = include_str!("../../../../../../test/golden_files/edit_lock_expected.json");

fn backend(run: &RunScope, owner: usize) -> RustEditLockBackend {
    RustEditLockBackend::new(run.clone(), Arc::new(move || owner))
}

#[test]
fn every_run_script_locks_as_the_python_rule_does() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let scripts = golden.as_object().unwrap();
    assert!(scripts.len() >= 6);
    for (name, script) in scripts {
        let run = RunScope::new();
        let lock = backend(&run, 0);
        let mut seen = vec![lock.locked()];
        for step in script["steps"].as_array().unwrap() {
            match step.as_str().unwrap() {
                "begin" => {
                    run.begin();
                }
                "stop" => {
                    run.stop();
                }
                other => panic!("{name}: unknown step {other}"),
            }
            seen.push(lock.locked());
        }
        let expected: Vec<bool> = script["locked"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_bool().unwrap())
            .collect();
        assert_eq!(seen, expected, "{name}");
    }
}

#[test]
fn the_owner_is_what_the_app_gave_and_zero_before_it_exists() {
    let run = RunScope::new();
    let early = Arc::new(AtomicUsize::new(0));
    let seen = early.clone();
    let lock = RustEditLockBackend::new(run, Arc::new(move || seen.load(Ordering::SeqCst)));
    assert_eq!(lock.owner(), 0);
    early.store(0x1234, Ordering::SeqCst);
    assert_eq!(lock.owner(), 0x1234);
}

#[test]
fn installing_again_replaces_the_first_backend() {
    let run = RunScope::new();
    install(Arc::new(backend(&run, 1)));
    assert_eq!(super::backend().unwrap().owner(), 1);
    install(Arc::new(backend(&run, 2)));
    assert_eq!(super::backend().unwrap().owner(), 2);
}

#[test]
fn a_run_starting_and_stopping_on_another_thread_is_always_read_whole() {
    let run = RunScope::new();
    let lock = Arc::new(backend(&run, 0));
    let done = Arc::new(AtomicBool::new(false));
    let writer = {
        let run = run.clone();
        let done = done.clone();
        thread::spawn(move || {
            for _ in 0..2000 {
                run.begin();
                run.stop();
            }
            done.store(true, Ordering::SeqCst);
        })
    };
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let lock = lock.clone();
            let done = done.clone();
            thread::spawn(move || {
                let mut reads = 0u32;
                while !done.load(Ordering::SeqCst) {
                    let _ = lock.locked();
                    reads += 1;
                }
                reads
            })
        })
        .collect();
    writer.join().unwrap();
    for reader in readers {
        reader.join().unwrap();
    }
    assert!(!lock.locked());
}
