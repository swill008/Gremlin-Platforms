// SPDX-License-Identifier: GPL-3.0-only

//! trace.log's writer: the stop at quit, Clear Log that never waits on the window's thread,
//! and the file numbers before tracing was first on.

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin_trace_io_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A thread list of the test's own, so its quit stops only this test's writer.
fn own_threads() -> &'static Registry {
    Box::leak(Box::new(Registry::new()))
}

/// Waits (bounded) until `ready()`.
fn until(what: &str, ready: impl Fn() -> bool) {
    let clock = SystemClock;
    let deadline = clock.monotonic() + Duration::from_secs(10);
    while !ready() {
        assert!(clock.monotonic() < deadline, "timed out waiting for {what}");
        clock.sleep(Duration::from_millis(5));
    }
}

/// 13 S124 / the program's thread rules: at quit the writer writes what was queued, closes
/// trace.log and ends well inside the quit's thread wait (2 s). Fails on the old code: the
/// writer had no stop and ended only when every sender was gone, which the program's tracer
/// never lets happen, so every quit after tracing waited the full 2 s and named it.
#[test]
fn a_quit_with_lines_queued_writes_them_and_ends_within_the_bound() {
    let dir = temp_dir("quit");
    let threads = own_threads();
    let t = Tracer::new(Arc::new(SystemClock), Some(dir.clone())).with_threads(threads);
    t.set_enabled(true);
    t.file_sync();
    let queue = t.file_queue().expect("a writer");
    let held = lock(&queue.hold);
    for i in 0..1000 {
        t.event(&format!("queued line {i}"));
    }
    // The quit asks every thread to stop: the writer still has the lines queued.
    assert_eq!(
        threads.shutdown(Duration::ZERO),
        ["Gremlin-Platforms: trace file"]
    );
    drop(held);
    let began = SystemClock.monotonic();
    let left = threads.shutdown(Duration::from_secs(2));
    assert!(left.is_empty(), "still running: {left:?}");
    assert!(SystemClock.monotonic() - began < STOP_LIMIT);
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    for i in [0, 500, 999] {
        assert!(text.contains(&format!("queued line {i}")), "line {i} lost");
    }
    // After the quit nothing waits on the stopped writer: a flush answers at once, and Clear
    // Log empties the file on a thread of its own.
    let began = SystemClock.monotonic();
    t.file_sync();
    assert!(SystemClock.monotonic() - began < Duration::from_secs(1));
    assert_eq!(t.clear_file(), Ok(()));
    assert_eq!(std::fs::read(dir.join(FILE_NAME)).unwrap().len(), 0);
    assert!(threads.shutdown(Duration::from_secs(2)).is_empty());
}

/// 01 S149 (5) / the thread rules: Clear Log on the window's thread returns at once even when
/// a slow disk keeps the queue full, and its result comes back when the writer has done it
/// (the lines queued before the click written first, then the file emptied). Fails on the old
/// code: the Clear job was a blocking send into the full queue, and the answer was awaited on
/// the caller's thread for up to 5 s.
#[test]
fn clear_log_returns_at_once_with_the_queue_full_and_its_result_comes_back() {
    let dir = temp_dir("clear_full");
    let threads = own_threads();
    let t = Tracer::new(Arc::new(SystemClock), Some(dir.clone())).with_threads(threads);
    t.set_enabled(true);
    t.file_sync();
    let queue = t.file_queue().expect("a writer");
    let held = lock(&queue.hold);
    // One line the writer takes (and waits on), then a full queue, then some it drops.
    for i in 0..QUEUE + 10 {
        t.event(&format!("before the clear {i}"));
    }
    let result: Arc<Mutex<Option<Result<(), String>>>> = Arc::default();
    let answer = Arc::clone(&result);
    let (returned, wait) = sync_channel(1);
    let caller = t.clone();
    threads
        .start(
            "test window thread",
            move || {
                caller.clear_file_then(move |r| *lock(&answer) = Some(r));
                let _ = returned.send(());
            },
            None,
        )
        .unwrap();
    let at_once = wait.recv_timeout(Duration::from_secs(1)).is_ok();
    let early = lock(&result).is_some();
    drop(held);
    assert!(at_once, "Clear Log waited for the writer");
    assert!(!early, "a result before the writer did it");
    until("the clear's result", || lock(&result).is_some());
    assert_eq!(lock(&result).take(), Some(Ok(())));
    t.file_sync();
    let text = std::fs::read_to_string(dir.join(FILE_NAME)).unwrap();
    assert!(!text.contains("before the clear"), "{text}");
    assert!(text.contains("Trace file cleared"), "{text}");
    let lines = t.lines();
    assert!(lines
        .iter()
        .all(|l| !l.detail.starts_with("before the clear")));
    assert!(lines.iter().any(|l| l.detail == "Trace file cleared"));
    assert!(threads.shutdown(Duration::from_secs(2)).is_empty());
}

/// 01 S149: the Trace tab shows trace.log and trace.log.1 from the last run before tracing is
/// first turned on, read with a metadata call off the asker's thread; neither file is opened
/// or made, and no writer starts. Fails on the old code: with no writer every number was
/// empty.
#[test]
fn before_tracing_is_on_the_tab_gets_both_files_numbers_without_a_writer() {
    let dir = temp_dir("facts_before");
    std::fs::write(dir.join(FILE_NAME), "x".repeat(1234)).unwrap();
    std::fs::write(dir.join("trace.log.1"), "y".repeat(77)).unwrap();
    let threads = own_threads();
    let clock = crate::clock::VirtualClock::new(UNIX_EPOCH, Duration::ZERO);
    let t = Tracer::new(Arc::new(clock.clone()), Some(dir.clone())).with_threads(threads);
    let want = FileFacts {
        size: 1234,
        main_is_file: true,
        older_is_file: true,
        older_size: Some(77),
    };
    until("the files' numbers", || t.file_facts() == want);
    assert!(t.state().file.is_none(), "no writer before tracing is on");
    // The files changed outside: read again once a second at most, not on every ask.
    std::fs::remove_file(dir.join("trace.log.1")).unwrap();
    until("the read to end", || threads.running().is_empty());
    assert_eq!(t.file_facts(), want, "not read again within the second");
    clock.step(FACTS_AGAIN);
    until("the numbers read again", || !t.file_facts().older_is_file);
    assert_eq!(t.file_facts().older_size, None);
    // Clear Log with no writer: emptied on a thread of its own, the numbers follow.
    assert_eq!(t.clear_file(), Ok(()));
    until("the cleared size", || t.file_facts().size == 0);
    assert!(t.state().file.is_none());
    assert_eq!(std::fs::read(dir.join(FILE_NAME)).unwrap().len(), 0);
    // A folder with no trace.log: Clear Log makes none (01 S149: none before tracing is on).
    let empty = temp_dir("facts_none");
    let t = Tracer::new(Arc::new(SystemClock), Some(empty.clone())).with_threads(threads);
    assert_eq!(t.clear_file(), Ok(()));
    assert!(!empty.join(FILE_NAME).exists());
    until("the reads to end", || threads.running().is_empty());
}
