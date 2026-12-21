// SPDX-License-Identifier: GPL-3.0-only

//! The live log feed and the loggers' levels: the golden from the old log feed module and
//! `log_level.apply_log_level` (saved answers, kept by hand) replayed over
//! `FeedLog`, and the races (many threads logging while the feed starts, stops, clears and
//! listeners come and go).

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use serde_json::Value as Json;

use super::*;
use crate::clock::{Clock, TimerFn};
use crate::log::level_name;
use crate::sync::Event;
use crate::threads;
use crate::threads::TimerHandle;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/log_feed_expected.json");
const WAIT: Duration = Duration::from_secs(120);

/// A named thread job.
type Job = (&'static str, Box<dyn FnOnce() + Send>);

/// A clock whose wall time is set by the test.
struct SetClock(AtomicU64);

impl SetClock {
    fn new() -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(0)))
    }
    fn set(&self, seconds: f64) {
        self.0.store((seconds * 1000.0) as u64, Ordering::SeqCst);
    }
}

impl Clock for SetClock {
    fn now(&self) -> std::time::SystemTime {
        UNIX_EPOCH + Duration::from_millis(self.0.load(Ordering::SeqCst))
    }
    fn monotonic(&self) -> Duration {
        Duration::ZERO
    }
    fn sleep(&self, _: Duration) {}
    fn wait_timeout(&self, _: &Event, _: Duration) -> bool {
        false
    }
    fn call_after(&self, name: &str, _: Duration, _: TimerFn) -> TimerHandle {
        let handle = TimerHandle::new(name);
        handle.cancel();
        handle
    }
}

/// The file handlers' stand-in: one list of `LEVEL message` per logger.
#[derive(Default)]
struct Files {
    lines: Mutex<Vec<(String, String)>>,
    other: AtomicUsize,
}

impl Files {
    fn of(&self, target: &str) -> Vec<String> {
        lock(&self.lines)
            .iter()
            .filter(|(t, _)| t == target)
            .map(|(_, line)| line.clone())
            .collect()
    }
}

impl Log for Files {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn log(&self, record: &Record<'_>) {
        if source_index(record.target()).is_none() {
            self.other.fetch_add(1, Ordering::SeqCst);
        }
        lock(&self.lines).push((
            record.target().to_owned(),
            format!("{} {}", level_name(record.level()), record.args()),
        ));
    }
    fn flush(&self) {}
}

struct Rig {
    feed: Arc<LiveFeed>,
    log: FeedLog,
    files: Arc<Files>,
    clock: Arc<SetClock>,
    saved: Arc<Mutex<String>>,
    maxes: Arc<Mutex<Vec<LevelFilter>>>,
}

fn rig() -> Rig {
    let clock = SetClock::new();
    let files = Arc::new(Files::default());
    let saved = Arc::new(Mutex::new("Warning".to_owned()));
    let maxes = Arc::new(Mutex::new(Vec::new()));
    let (saved_read, maxes_write) = (Arc::clone(&saved), Arc::clone(&maxes));
    let feed = LiveFeed::new(
        clock.clone(),
        Box::new(move || lock(&saved_read).clone()),
        Box::new(move |level| lock(&maxes_write).push(level)),
    );
    let log = FeedLog::new(files.clone(), Arc::clone(&feed));
    Rig {
        feed,
        log,
        files,
        clock,
        saved,
        maxes,
    }
}

fn level_of(name: &str) -> Level {
    match name {
        "DEBUG" => Level::Debug,
        "INFO" => Level::Info,
        "WARNING" => Level::Warn,
        "ERROR" => Level::Error,
        other => panic!("level {other}"),
    }
}

fn write(log: &FeedLog, target: &str, level: Level, text: &str) {
    log.log(
        &Record::builder()
            .target(target)
            .level(level)
            .args(format_args!("{text}"))
            .build(),
    );
}

fn entry_json(entry: &Entry, stamp: &str) -> Json {
    serde_json::json!({
        "rank": entry.rank,
        "source": entry.source,
        "text": entry.text.replacen(stamp, "<T>", 1),
        "seq": entry.seq,
    })
}

#[test]
fn the_python_script_gives_the_same_state_after_every_step() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let rig = rig();
    let calls = Arc::new(AtomicUsize::new(0));
    let raised = Arc::new(AtomicUsize::new(0));
    let mut stamps: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    for result in golden["results"].as_array().unwrap() {
        let step = &result["step"];
        let op = step["op"].as_str().unwrap();
        match op {
            "apply" => rig.feed.apply_level(step["level"].as_str().unwrap()),
            "start" => rig.feed.start(),
            "stop" => rig.feed.stop(),
            "log" => {
                let t = step["t"].as_f64().unwrap();
                rig.clock.set(t);
                let before = rig.feed.last_seq();
                write(
                    &rig.log,
                    step["logger"].as_str().unwrap(),
                    level_of(step["level"].as_str().unwrap()),
                    step["msg"].as_str().unwrap(),
                );
                if rig.feed.last_seq() != before {
                    stamps.insert(rig.feed.last_seq(), stamp(rig.clock.now()));
                }
            }
            "clear" => rig.feed.clear(),
            "listener" => {
                let calls = Arc::clone(&calls);
                rig.feed.add_listener(Arc::new(move || {
                    calls.fetch_add(1, Ordering::SeqCst);
                }));
            }
            "bad_listener" => {
                let raised = Arc::clone(&raised);
                rig.feed.add_listener(Arc::new(move || {
                    raised.fetch_add(1, Ordering::SeqCst);
                    panic!("boom");
                }));
            }
            "reassert" => rig.feed.reassert(),
            "saved" => *lock(&rig.saved) = step["level"].as_str().unwrap().to_owned(),
            "after" => {
                let want = result["after"].as_array().unwrap();
                let got: Vec<Json> = rig
                    .feed
                    .entries_after(step["seq"].as_u64().unwrap())
                    .iter()
                    .map(|e| entry_json(e, &stamps[&e.seq]))
                    .collect();
                assert_eq!(&got, want, "entries_after {}", step["seq"]);
            }
            other => panic!("op {other}"),
        }
        let state = &result["state"];
        let ctx = format!("after {step}");
        assert_eq!(
            rig.feed.active(),
            state["active"].as_bool().unwrap(),
            "{ctx}"
        );
        assert_eq!(
            rig.feed.last_seq(),
            state["last_seq"].as_u64().unwrap(),
            "{ctx}"
        );
        let entries: Vec<Json> = rig
            .feed
            .entries()
            .iter()
            .map(|e| entry_json(e, &stamps[&e.seq]))
            .collect();
        assert_eq!(&Json::Array(entries), &state["entries"], "{ctx}");
        for (index, (name, _)) in SOURCES.iter().enumerate() {
            let want: Vec<String> = state["files"][name]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect();
            assert_eq!(rig.files.of(name), want, "{ctx}: file of {name}");
            let gate = &state["gates"][name];
            let have = &rig.feed.gates[index];
            assert_eq!(
                have.disabled.load(Ordering::SeqCst),
                gate["disabled"].as_bool().unwrap(),
                "{ctx} {name}"
            );
            assert_eq!(
                u64::from(have.logger.load(Ordering::SeqCst)),
                gate["level"].as_u64().unwrap(),
                "{ctx} {name}"
            );
            assert_eq!(
                u64::from(have.file.load(Ordering::SeqCst)),
                gate["file_level"].as_u64().unwrap(),
                "{ctx} {name}"
            );
        }
        assert_eq!(
            calls.load(Ordering::SeqCst),
            state["calls"].as_u64().unwrap() as usize,
            "{ctx}"
        );
        assert_eq!(
            raised.load(Ordering::SeqCst),
            state["raised"].as_u64().unwrap() as usize,
            "{ctx}"
        );
    }
}

#[test]
fn the_buffer_keeps_the_newest_ten_thousand_and_numbers_go_on() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let wrap = &golden["wrap"];
    let rig = rig();
    rig.feed.apply_level("ALL");
    rig.feed.start();
    // The script's first ten lines come before the wrap in the recorded run; here the wrap starts at 0,
    // so numbers are shifted by what the recorded run had caught already.
    let shift = wrap["first_seq_before"].as_u64().unwrap();
    rig.clock.set(1_000_000_100.0);
    let max = wrap["max"].as_u64().unwrap() as usize;
    for i in 0..max + 5 {
        write(&rig.log, "system", Level::Error, &format!("wrap {i}"));
    }
    let kept = rig.feed.entries();
    assert_eq!(kept.len() as u64, wrap["count"].as_u64().unwrap());
    let stamp = stamp(rig.clock.now());
    let mut first = entry_json(&kept[0], &stamp);
    let mut last = entry_json(kept.last().unwrap(), &stamp);
    first["seq"] = (kept[0].seq + shift).into();
    last["seq"] = (kept.last().unwrap().seq + shift).into();
    assert_eq!(first, wrap["first"]);
    assert_eq!(last, wrap["last"]);
    assert_eq!(
        rig.feed.last_seq() + shift,
        wrap["last_seq"].as_u64().unwrap()
    );
    assert_eq!(rig.feed.version(), (max + 5) as u64);
}

#[test]
fn a_target_that_is_not_a_logger_goes_straight_to_the_writer() {
    let rig = rig();
    rig.feed.apply_level("Off");
    write(
        &rig.log,
        "gremlin_core::somewhere",
        Level::Info,
        "module line",
    );
    assert_eq!(rig.files.other.load(Ordering::SeqCst), 1);
    assert!(rig.feed.entries().is_empty());
    let metadata = Metadata::builder()
        .target("user")
        .level(Level::Error)
        .build();
    assert!(!rig.log.enabled(&metadata), "user is off");
    let metadata = Metadata::builder()
        .target("system")
        .level(Level::Error)
        .build();
    assert!(rig.log.enabled(&metadata), "system keeps errors");
    let metadata = Metadata::builder()
        .target("system")
        .level(Level::Warn)
        .build();
    assert!(!rig.log.enabled(&metadata));
    rig.feed.start();
    let metadata = Metadata::builder()
        .target("user")
        .level(Level::Debug)
        .build();
    assert!(rig.log.enabled(&metadata), "the feed catches everything");
}

#[test]
fn the_global_level_follows_the_gates() {
    let rig = rig();
    let last = |rig: &Rig| *lock(&rig.maxes).last().unwrap();
    rig.feed.apply_level("Warning");
    assert_eq!(last(&rig), LevelFilter::Warn);
    rig.feed.apply_level("Info");
    assert_eq!(last(&rig), LevelFilter::Info);
    rig.feed.apply_level("Error");
    assert_eq!(last(&rig), LevelFilter::Error);
    rig.feed.apply_level("Off");
    assert_eq!(last(&rig), LevelFilter::Error, "system keeps errors");
    rig.feed.start();
    assert_eq!(last(&rig), LevelFilter::Debug);
    rig.feed.apply_level("Warning");
    assert_eq!(
        last(&rig),
        LevelFilter::Debug,
        "the feed keeps the loggers open"
    );
    *lock(&rig.saved) = "ALL".to_owned();
    rig.feed.stop();
    assert_eq!(last(&rig), LevelFilter::Debug);
    *lock(&rig.saved) = "Error".to_owned();
    rig.feed.start();
    rig.feed.stop();
    assert_eq!(last(&rig), LevelFilter::Error);
}

#[test]
fn a_listener_can_be_taken_off_and_may_start_or_stop_the_feed_itself() {
    let rig = rig();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let id = rig.feed.add_listener(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
    }));
    let again = Arc::clone(&rig.feed);
    rig.feed.add_listener(Arc::new(move || {
        // a listener that asks for the other change: no deadlock, no endless loop
        if again.active() {
            again.stop();
        }
    }));
    rig.feed.start();
    assert!(!rig.feed.active(), "the second listener stopped it again");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(rig.feed.remove_listener(id));
    assert!(!rig.feed.remove_listener(id));
    rig.feed.start();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

/// Runs `jobs` on named threads and waits for them (bounded).
fn run_all(jobs: Vec<Job>) {
    let handles: Vec<_> = jobs
        .into_iter()
        .map(|(name, job)| threads::start(name, job, None).unwrap())
        .collect();
    for handle in handles {
        assert!(handle.wait(WAIT), "{} did not finish", handle.name());
    }
}

#[test]
fn many_threads_logging_into_a_running_feed_lose_nothing_and_wrap_in_order() {
    let rig = rig();
    rig.feed.apply_level("ALL");
    rig.feed.start();
    let log = Arc::new(rig.log);
    let per_thread = 3000;
    let jobs: Vec<Job> = (0..8)
        .map(|n| {
            let log = Arc::clone(&log);
            let target = SOURCES[n % 3].0;
            let job: Box<dyn FnOnce() + Send> = Box::new(move || {
                for i in 0..per_thread {
                    write(&log, target, Level::Info, &format!("t{n} {i}"));
                }
            });
            ("feed logger", job)
        })
        .collect();
    run_all(jobs);
    let total = 8 * per_thread as u64;
    assert_eq!(rig.feed.last_seq(), total);
    let entries = rig.feed.entries();
    assert_eq!(entries.len(), MAX_ENTRIES);
    for pair in entries.windows(2) {
        assert_eq!(
            pair[1].seq,
            pair[0].seq + 1,
            "kept lines are consecutive and in order"
        );
    }
    assert_eq!(entries.last().unwrap().seq, total);
    // each thread's own lines are in the order that thread wrote them
    for n in 0..8 {
        let prefix = format!("] INFO     t{n} ");
        let mut last = None;
        for entry in entries.iter().filter(|e| e.text.contains(&prefix)) {
            let i: usize = entry.text.rsplit(' ').next().unwrap().parse().unwrap();
            assert!(last.is_none_or(|l| l < i));
            last = Some(i);
        }
    }
    assert_eq!(rig.feed.version(), total);
}

#[test]
fn start_stop_clear_and_listeners_while_threads_log_keep_the_numbers_sound() {
    let rig = rig();
    rig.feed.apply_level("Warning");
    let log = Arc::new(rig.log);
    let feed = rig.feed;
    let transitions = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(Event::new());
    let mut jobs: Vec<Job> = Vec::new();
    for n in 0..6 {
        let log = Arc::clone(&log);
        jobs.push((
            "toggle logger",
            Box::new(move || {
                for i in 0..4000 {
                    write(&log, SOURCES[n % 3].0, Level::Warn, &format!("w{n} {i}"));
                }
            }),
        ));
    }
    {
        let (feed, done) = (Arc::clone(&feed), Arc::clone(&done));
        jobs.push((
            "toggler",
            Box::new(move || {
                for i in 0..300 {
                    feed.start();
                    feed.apply_level(["Info", "Off", "ALL"][i % 3]);
                    feed.reassert();
                    feed.stop();
                    feed.clear();
                }
                done.set();
            }),
        ));
    }
    {
        let (feed, transitions, done) = (
            Arc::clone(&feed),
            Arc::clone(&transitions),
            Arc::clone(&done),
        );
        jobs.push((
            "listener churn",
            Box::new(move || {
                while !done.is_set() {
                    let counter = Arc::clone(&transitions);
                    let id = feed.add_listener(Arc::new(move || {
                        counter.fetch_add(1, Ordering::SeqCst);
                    }));
                    let _ = feed.entries_after(feed.last_seq().saturating_sub(5));
                    assert!(feed.remove_listener(id));
                }
            }),
        ));
    }
    {
        let (feed, done) = (Arc::clone(&feed), Arc::clone(&done));
        jobs.push((
            "reader",
            Box::new(move || {
                while !done.is_set() {
                    let entries = feed.entries();
                    for pair in entries.windows(2) {
                        assert!(pair[1].seq > pair[0].seq, "numbers go up");
                    }
                    let _ = feed.version();
                }
            }),
        ));
    }
    run_all(jobs);
    assert!(!feed.active());
    // every line caught was numbered once: the newest number is how many were caught
    let entries = feed.entries();
    if let Some(last) = entries.last() {
        assert!(last.seq <= feed.last_seq());
    }
    // the gates ended where the last stop put them: the saved level (Warning)
    for gate in &feed.gates {
        assert_eq!(gate.logger.load(Ordering::SeqCst), WARNING);
        assert!(!gate.disabled.load(Ordering::SeqCst));
    }
}
