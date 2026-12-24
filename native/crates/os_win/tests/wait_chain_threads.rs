// SPDX-License-Identifier: GPL-3.0-only

//! Wait-chain reads (`stall_report::wait_chain_block`) from several threads at once: two Save
//! Diagnostics "Running now" reads overlap when the window is closed and opened again (01
//! S254), and the watchdog's report (01 S113) or `program.stacks` (13 S154) can run beside
//! them.
//!
//! Its own test binary, so its reads are the first of the process. Windows' wait-chain set-up
//! (advapi32, run by OpenThreadWaitChainSession until its two calibrations have both worked)
//! empties its table of open sessions each time it runs. On the old code a second thread's
//! set-up dropped a session another thread had open; that thread's GetThreadWaitChain failed
//! and its CloseThreadWaitChainSession wrote through a null pointer (address 0x14), and the
//! whole test process died with 0xC0000005, the crash the VM showed on 2026-12-23. That crash of
//! this test process is the old code's failure.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers outside #[test] functions"
)]

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Barrier};
use std::time::Duration;

use gremlin_core::sync::Event;
use gremlin_os_win::stall_report::{
    current_thread_id, process_thread_ids, sample_native_stack, thread_name, wait_chain_block,
    ExportCache,
};

/// The most any one test waits for its readers.
const WAIT: Duration = Duration::from_secs(60);
const READERS: usize = 8;
const ROUNDS: usize = 30;

/// A thread that waits on an event until `stop` is set; its id.
fn sleeper(stop: &Arc<Event>) -> u32 {
    let (tx, rx) = channel();
    let stop = Arc::clone(stop);
    std::thread::Builder::new()
        .name("wait-chain-sleeper".to_owned())
        .spawn(move || {
            tx.send(current_thread_id()).unwrap();
            stop.wait_timeout(WAIT);
        })
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap()
}

/// Starts `count` threads that wait at one barrier and then run `work`; each sends what it read.
fn readers<F>(count: usize, work: F) -> Receiver<Vec<String>>
where
    F: Fn(usize) -> Vec<String> + Send + Sync + 'static,
{
    let (tx, rx) = channel();
    let start = Arc::new(Barrier::new(count));
    let work = Arc::new(work);
    for n in 0..count {
        let (tx, start, work) = (tx.clone(), Arc::clone(&start), Arc::clone(&work));
        std::thread::Builder::new()
            .name(format!("wait-chain-reader-{n}"))
            .spawn(move || {
                start.wait();
                let _ = tx.send(work(n));
            })
            .unwrap();
    }
    rx
}

/// Every reader's texts, or a failure naming how many readers never answered (a hang).
fn gather(rx: &Receiver<Vec<String>>, count: usize) -> Vec<String> {
    let mut all = Vec::new();
    for answered in 0..count {
        match rx.recv_timeout(WAIT) {
            Ok(texts) => all.extend(texts),
            Err(_) => panic!("{} of {count} readers never answered", count - answered),
        }
    }
    all
}

#[test]
fn many_threads_reading_one_wait_chain_at_once_each_get_the_chain() {
    let stop = Arc::new(Event::new());
    let target = sleeper(&stop);
    let names = HashMap::from([(target, "sleeper".to_owned())]);
    let rx = readers(READERS, move |_| {
        (0..ROUNDS)
            .map(|_| wait_chain_block(target, &names))
            .collect()
    });
    let texts = gather(&rx, READERS);
    stop.set();
    assert_eq!(texts.len(), READERS * ROUNDS);
    // A live thread of this process always has a chain; on the old code a session another
    // thread's set-up dropped failed here, if the close after it did not crash first.
    for text in &texts {
        assert!(
            text.starts_with("Main thread wait chain (Windows):\n"),
            "{text}"
        );
    }
}

#[test]
fn threads_that_end_while_their_chain_is_read_give_a_chain_or_not_available() {
    let rx = readers(READERS, |_| {
        let mut texts = Vec::new();
        for _ in 0..ROUNDS {
            let (tx, rx) = channel();
            let ending = std::thread::Builder::new()
                .name("wait-chain-ending".to_owned())
                .spawn(move || {
                    let _ = tx.send(current_thread_id());
                })
                .unwrap();
            let id = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            // Read while it ends, then after it has ended (its id may already be reused).
            texts.push(wait_chain_block(id, &HashMap::new()));
            let _ = ending.join();
            texts.push(wait_chain_block(id, &HashMap::new()));
        }
        texts
    });
    let texts = gather(&rx, READERS);
    assert_eq!(texts.len(), READERS * ROUNDS * 2);
    for text in &texts {
        assert!(
            text.starts_with("Main thread wait chain (Windows):\n")
                || text.starts_with("Main thread wait chain: not available ("),
            "{text}"
        );
    }
}

/// One Save Diagnostics "Running now" read as `dump_calls::WindowsSource` makes it: a stack
/// sample of every other thread (each suspended for a moment), then each one's wait chain.
fn running_now() -> Vec<String> {
    let me = current_thread_id();
    let mut cache = ExportCache::new();
    let ids: Vec<u32> = process_thread_ids()
        .into_iter()
        .filter(|id| *id != me)
        .collect();
    let mut names = HashMap::new();
    for id in &ids {
        if let Some(name) = thread_name(*id) {
            names.insert(*id, name);
        }
        let _ = sample_native_stack(*id, &mut cache);
    }
    ids.iter().map(|id| wait_chain_block(*id, &names)).collect()
}

#[test]
fn two_running_now_reads_at_once_sample_and_read_every_thread() {
    let stop = Arc::new(Event::new());
    let _target = sleeper(&stop);
    let rx = readers(2, |_| (0..5).flat_map(|_| running_now()).collect());
    let texts = gather(&rx, 2);
    stop.set();
    assert!(!texts.is_empty());
    for text in &texts {
        assert!(text.starts_with("Main thread wait chain"), "{text}");
    }
}
