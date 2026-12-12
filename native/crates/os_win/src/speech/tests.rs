// SPDX-License-Identifier: GPL-3.0-only

//! Text to speech over fakes: the golden `speech_expected.json` is today's `TTSManager` run
//! over a fake Qt engine; nothing is synthesised or spoken here.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use gremlin_core::output::{SpeechQueueMode, SpeechRequest, SpeechService};
use gremlin_core::sync::{lock, Event};
use serde_json::Value;

use super::*;

type Log = Arc<Mutex<Vec<String>>>;

fn note(log: &Log, text: impl Into<String>) {
    lock(log).push(text.into());
}

/// The main thread: jobs wait until the test runs them on its own thread.
#[derive(Default)]
struct FakeMain {
    jobs: Mutex<VecDeque<Box<dyn FnOnce() + Send>>>,
}

impl FakeMain {
    fn run(&self) {
        loop {
            let job = lock(&self.jobs).pop_front();
            match job {
                Some(job) => job(),
                None => return,
            }
        }
    }
}

impl MainThread for FakeMain {
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.jobs).push_back(job);
    }
}

/// What a fake engine shares with the test.
struct EngineCtl {
    log: Log,
    speaking: AtomicBool,
    on_ready: Arc<dyn Fn() + Send + Sync>,
    threads: Mutex<Vec<ThreadId>>,
    says: AtomicUsize,
}

struct FakeEngine(Arc<EngineCtl>);

impl SpeechEngine for FakeEngine {
    fn voices(&self) -> Vec<String> {
        vec!["Anna".into(), "Bob".into()]
    }
    fn set_voice(&mut self, name: &str) -> bool {
        note(&self.0.log, format!("voice {name}"));
        true
    }
    fn failed(&self) -> bool {
        false
    }
    fn is_ready(&self) -> bool {
        !self.0.speaking.load(Ordering::SeqCst)
    }
    fn stop(&mut self) -> bool {
        lock(&self.0.threads).push(thread::current().id());
        note(&self.0.log, "stop");
        self.0.speaking.swap(false, Ordering::SeqCst)
    }
    fn say(&mut self, text: &str, rate: f64, volume: f64, pitch: f64) {
        lock(&self.0.threads).push(thread::current().id());
        self.0.says.fetch_add(1, Ordering::SeqCst);
        note(
            &self.0.log,
            format!("say {text} {rate:?} {volume:?} {pitch:?}"),
        );
        self.0.speaking.store(true, Ordering::SeqCst);
    }
}

struct FakeFactory {
    log: Log,
    listed: bool,
    engines: Mutex<Vec<Arc<EngineCtl>>>,
}

impl EngineFactory for FakeFactory {
    fn engine_listed(&self) -> bool {
        self.listed
    }
    fn create(
        &self,
        on_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Box<dyn SpeechEngine>, String> {
        note(&self.log, "engine new");
        let ctl = Arc::new(EngineCtl {
            log: Arc::clone(&self.log),
            speaking: AtomicBool::new(false),
            on_ready,
            threads: Mutex::new(Vec::new()),
            says: AtomicUsize::new(0),
        });
        lock(&self.engines).push(Arc::clone(&ctl));
        Ok(Box::new(FakeEngine(ctl)))
    }
}

struct Rig {
    host: SpeechHost,
    main: Arc<FakeMain>,
    log: Log,
    warnings: Log,
    factory: Arc<FakeFactory>,
}

impl Rig {
    fn new(voice: &str, listed: bool) -> Self {
        let main = Arc::new(FakeMain::default());
        let log: Log = Arc::default();
        let warnings: Log = Arc::default();
        let factory = Arc::new(FakeFactory {
            log: Arc::clone(&log),
            listed,
            engines: Mutex::new(Vec::new()),
        });
        let sink = Arc::clone(&warnings);
        let host = SpeechHost::with_parts(
            Arc::clone(&main) as Arc<dyn MainThread>,
            Arc::clone(&factory) as Arc<dyn EngineFactory>,
            voice,
            Box::new(move |text| note(&sink, text)),
        );
        Self {
            host,
            main,
            log,
            warnings,
            factory,
        }
    }

    fn start(&self) {
        self.host.start();
        self.main.run();
    }

    fn stop(&self) {
        self.host.stop();
        self.main.run();
    }

    fn say(&self, text: &str, mode: SpeechQueueMode) {
        self.say_with(text, 0.0, 1.0, 0.0, mode);
    }

    fn say_with(&self, text: &str, rate: f64, volume: f64, pitch: f64, mode: SpeechQueueMode) {
        let mut host = self.host.clone();
        host.speak(
            SpeechRequest {
                text: text.into(),
                rate,
                volume,
                pitch,
            },
            mode,
        );
        self.main.run();
    }

    fn set_voice(&self, name: &str) {
        let mut host = self.host.clone();
        host.set_voice(name);
        self.main.run();
    }

    /// The current engine's speech ends on its own.
    fn end(&self, engine: usize) {
        let ctl = Arc::clone(&lock(&self.factory.engines)[engine]);
        note(&self.log, "end");
        ctl.speaking.store(false, Ordering::SeqCst);
        (ctl.on_ready)();
        self.main.run();
    }

    fn voices_text(&self) -> String {
        format!("voices {}", self.host.available_voices().join(","))
    }
}

fn golden(name: &str) -> (Value, String, bool) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/speech_expected.json");
    let all: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).expect("json");
    let one = all[name].clone();
    let voice = one["voice"].as_str().expect("voice").to_owned();
    let listed = one["engine_listed"].as_bool().expect("listed");
    (one, voice, listed)
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|v| v.as_str().expect("text").to_owned())
        .collect()
}

/// Runs scenario `name` and compares the engine calls and warnings with Python's.
fn check(name: &str, body: impl FnOnce(&Rig)) {
    let (want, voice, listed) = golden(name);
    let rig = Rig::new(&voice, listed);
    body(&rig);
    assert_eq!(*lock(&rig.log), texts(&want["log"]), "{name}: engine calls");
    assert_eq!(
        *lock(&rig.warnings),
        texts(&want["warnings"]),
        "{name}: warnings"
    );
}

use SpeechQueueMode::{Interrupt, QueueBack, QueueFront};

#[test]
fn queue_back_speaks_in_order() {
    check("queue_back", |r| {
        r.start();
        for text in ["A", "B", "C"] {
            r.say(text, QueueBack);
        }
        r.end(0);
        r.end(0);
    });
}

#[test]
fn queue_front_goes_next() {
    check("queue_front", |r| {
        r.start();
        r.say("A", QueueBack);
        r.say("B", QueueBack);
        r.say("C", QueueFront);
        r.end(0);
        r.end(0);
    });
}

#[test]
fn interrupt_with_an_empty_queue_stops_and_speaks_with_its_own_numbers() {
    check("interrupt_empty_queue", |r| {
        r.start();
        r.say_with("A", 0.5, 0.8, -0.25, QueueBack);
        r.say_with("X", -1.0, 0.0, 1.0, Interrupt);
    });
}

/// Python's quirk, kept: the stop's Ready signal speaks the next queued request (B), and
/// the interrupt then speaks over it.
#[test]
fn interrupt_with_a_queue_says_the_queued_request_first() {
    check("interrupt_with_queue", |r| {
        r.start();
        r.say("A", QueueBack);
        r.say("B", QueueBack);
        r.say("X", Interrupt);
        r.end(0);
    });
}

#[test]
fn stop_clears_the_queue_and_later_requests_are_dropped() {
    check("stop_clears", |r| {
        r.start();
        r.say("A", QueueBack);
        r.say("B", QueueBack);
        r.stop();
        r.say("C", QueueBack);
        r.end(0);
    });
}

#[test]
fn requests_outside_a_run_are_dropped() {
    check("outside_a_run", |r| {
        r.say("A", QueueBack);
        r.start();
        r.stop();
        r.say("B", QueueBack);
        r.start();
        r.say("C", QueueBack);
    });
}

#[test]
fn the_saved_voice_is_set_and_an_unknown_one_means_a_new_default_engine() {
    check("voice_saved_and_changed", |r| {
        r.start();
        note(&r.log, r.voices_text());
        r.set_voice("Anna");
        r.say("A", QueueBack);
        r.say("B", QueueBack);
        r.set_voice("Nope");
        note(
            &r.log,
            format!("after-default {}", lock(&r.factory.engines).len()),
        );
    });
}

#[test]
fn voices_are_listed_once_the_engine_is_prepared_without_a_run() {
    check("voices_before_start", |r| {
        note(&r.log, r.voices_text());
        r.host.prepare_engine();
        note(&r.log, r.voices_text());
        r.set_voice("Anna");
    });
}

#[test]
fn missing_windows_speech_warns_once() {
    check("unavailable", |r| {
        note(
            &r.log,
            if r.host.speech_available() {
                "available yes"
            } else {
                "available no"
            },
        );
        note(
            &r.log,
            if r.host.speech_available() {
                "available yes"
            } else {
                "available no"
            },
        );
        r.start();
    });
}

#[test]
fn close_stops_and_drops_the_engine_so_later_requests_do_nothing() {
    check("close_then_enqueue", |r| {
        r.start();
        r.say("A", QueueBack);
        r.host.close();
        r.say("B", QueueBack);
    });
}

/// 06 S105: the engine is only touched by jobs on the main thread; the thread that asks
/// returns at once and never runs it.
#[test]
fn the_engine_is_only_touched_on_the_main_thread() {
    let rig = Rig::new("", true);
    rig.start();
    let asking = {
        let mut host = rig.host.clone();
        thread::spawn(move || {
            host.speak(
                SpeechRequest {
                    text: "hi".into(),
                    rate: 0.0,
                    volume: 1.0,
                    pitch: 0.0,
                },
                QueueBack,
            );
            thread::current().id()
        })
        .join()
        .expect("asking thread")
    };
    assert_eq!(
        rig.factory
            .engines
            .lock()
            .map(|e| e[0].says.load(Ordering::SeqCst))
            .unwrap_or(9),
        0,
        "not spoken before the main thread runs it"
    );
    rig.main.run();
    let ctl = Arc::clone(&lock(&rig.factory.engines)[0]);
    assert_eq!(ctl.says.load(Ordering::SeqCst), 1);
    let calls = lock(&ctl.threads).clone();
    assert!(!calls.is_empty());
    assert!(calls
        .iter()
        .all(|id| *id == thread::current().id() && *id != asking));
}

/// Stop while speaking, requests arriving from other threads meanwhile: nothing hangs, and
/// after the last stop nothing more is said.
#[test]
fn stop_while_requests_arrive_leaves_nothing_speaking() {
    let rig = Arc::new(Rig::new("", true));
    let quit = Arc::new(Event::new());
    let main_loop = {
        let rig = Arc::clone(&rig);
        let quit = Arc::clone(&quit);
        thread::spawn(move || {
            while !quit.is_set() {
                rig.main.run();
                quit.wait_timeout(Duration::from_millis(1));
            }
            rig.main.run();
        })
    };
    let askers: Vec<_> = (0..3)
        .map(|n| {
            let rig = Arc::clone(&rig);
            thread::spawn(move || {
                let mut host = rig.host.clone();
                for i in 0..200 {
                    host.speak(
                        SpeechRequest {
                            text: format!("{n}-{i}"),
                            rate: 0.0,
                            volume: 1.0,
                            pitch: 0.0,
                        },
                        if i % 7 == 0 { Interrupt } else { QueueBack },
                    );
                }
            })
        })
        .collect();
    let toggler = {
        let rig = Arc::clone(&rig);
        thread::spawn(move || {
            for _ in 0..50 {
                rig.host.start();
                rig.host.stop();
            }
            rig.host.start();
        })
    };
    for handle in askers {
        handle.join().expect("asker");
    }
    toggler.join().expect("toggler");
    rig.host.stop();
    let end = Event::new();
    end.wait_timeout(Duration::from_millis(50));
    quit.set();
    main_loop.join().expect("main loop");
    let before = lock(&rig.log).len();
    let mut host = rig.host.clone();
    host.speak(
        SpeechRequest {
            text: "late".into(),
            rate: 0.0,
            volume: 1.0,
            pitch: 0.0,
        },
        QueueBack,
    );
    rig.main.run();
    assert_eq!(
        lock(&rig.log).len(),
        before,
        "a request after the last stop is dropped"
    );
}
