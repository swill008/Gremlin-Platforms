// SPDX-License-Identifier: GPL-3.0-only

//! 01 S235 / 13 S145: the process's threads with their Windows ids, names and processor time.
//! Each test fails on the old code: the module did not exist (it does not compile there).

#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use super::*;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[test]
fn the_calling_thread_is_listed_with_its_own_id_and_name() {
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("thread-times-test".to_owned())
        .spawn(move || {
            let me = current_thread_id();
            tx.send(me).unwrap();
            // Stay alive until the reader is done.
            std::thread::sleep(Duration::from_millis(500));
        })
        .unwrap();
    let me = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let listed = process_threads();
    let mine = listed
        .iter()
        .find(|t| t.os_id == me)
        .expect("the worker is in the list");
    assert_eq!(mine.name.as_deref(), Some("thread-times-test"));
    assert!(mine.cpu_s >= 0.0);
    assert!(listed.len() >= 2, "the test thread and this one at least");
    worker.join().unwrap();
}

#[test]
fn a_busy_thread_uses_more_processor_time_than_a_sleeping_one() {
    let (tx, rx) = mpsc::channel();
    let spin_tx = tx.clone();
    let spinner = std::thread::Builder::new()
        .name("thread-times-spin".to_owned())
        .spawn(move || {
            spin_tx.send(("spin", current_thread_id())).unwrap();
            let began = Instant::now();
            let mut x = 0u64;
            while began.elapsed() < Duration::from_millis(700) {
                x = x.wrapping_add(std::hint::black_box(1));
            }
            std::hint::black_box(x);
        })
        .unwrap();
    let sleeper = std::thread::Builder::new()
        .name("thread-times-sleep".to_owned())
        .spawn(move || {
            tx.send(("sleep", current_thread_id())).unwrap();
            std::thread::sleep(Duration::from_millis(700));
        })
        .unwrap();
    let mut ids = std::collections::HashMap::new();
    for _ in 0..2 {
        let (which, id) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        ids.insert(which, id);
    }
    std::thread::sleep(Duration::from_millis(300));
    let listed = process_threads();
    let cpu = |which: &str| {
        listed
            .iter()
            .find(|t| t.os_id == ids[which])
            .map(|t| t.cpu_s)
            .unwrap()
    };
    assert!(cpu("spin") > cpu("sleep") + 0.05, "{listed:?}");
    spinner.join().unwrap();
    sleeper.join().unwrap();
}
