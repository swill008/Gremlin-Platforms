// SPDX-License-Identifier: GPL-3.0-only

//! Text to speech over fakes: the golden `speech_expected.json` is today's `TTSManager` run
//! over a fake Qt engine (Windows voices chosen); the Voice Settings tests below it put fake
//! Piper engines beside it. Nothing is synthesised or spoken here.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use gremlin_core::output::{SpeechQueueMode, SpeechRequest, SpeechService};
use gremlin_core::sync::{lock, Event};
use gremlin_core::voice::{EngineId, Utterance, VoiceInfo, VoiceSettings, TEST_SAMPLE};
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
    /// "" for the Windows engine (the golden's lines), "piper " for the Piper one.
    prefix: String,
    voices: Vec<String>,
    can_speak: Arc<Mutex<Result<(), String>>>,
    speaking: AtomicBool,
    hooks: EngineHooks,
    threads: Mutex<Vec<ThreadId>>,
    says: AtomicUsize,
    said: Mutex<Vec<Utterance>>,
}

struct FakeEngine(Arc<EngineCtl>, EngineId);

fn info(id: &str) -> VoiceInfo {
    VoiceInfo {
        id: id.to_owned(),
        name: id.to_owned(),
        detail: String::new(),
        language: String::new(),
        needs_download: false,
        download_bytes: 0,
    }
}

impl SpeechEngine for FakeEngine {
    fn id(&self) -> EngineId {
        self.1
    }
    fn voices(&self) -> Vec<VoiceInfo> {
        self.0.voices.iter().map(|v| info(v)).collect()
    }
    fn set_voice(&mut self, name: &str) -> bool {
        if !self.0.prefix.is_empty() && !self.0.voices.iter().any(|v| v == name) {
            return false;
        }
        note(&self.0.log, format!("{}voice {name}", self.0.prefix));
        true
    }
    fn can_speak(&self) -> Result<(), String> {
        lock(&self.0.can_speak).clone()
    }
    fn failed(&self) -> bool {
        false
    }
    fn is_ready(&self) -> bool {
        !self.0.speaking.load(Ordering::SeqCst)
    }
    fn stop(&mut self) -> bool {
        lock(&self.0.threads).push(thread::current().id());
        note(&self.0.log, format!("{}stop", self.0.prefix));
        self.0.speaking.swap(false, Ordering::SeqCst)
    }
    fn say(&mut self, utterance: &Utterance) {
        lock(&self.0.threads).push(thread::current().id());
        self.0.says.fetch_add(1, Ordering::SeqCst);
        let p = utterance.prosody;
        note(
            &self.0.log,
            format!(
                "{}say {} {:?} {:?} {:?}",
                self.0.prefix, utterance.text, p.action_rate, p.action_volume, p.pitch
            ),
        );
        lock(&self.0.said).push(utterance.clone());
        self.0.speaking.store(true, Ordering::SeqCst);
    }
}

struct FakeFactory {
    id: EngineId,
    log: Log,
    listed: bool,
    voices: Vec<String>,
    can_speak: Arc<Mutex<Result<(), String>>>,
    engines: Mutex<Vec<Arc<EngineCtl>>>,
}

impl FakeFactory {
    fn new(id: EngineId, log: &Log, listed: bool, voices: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            id,
            log: Arc::clone(log),
            listed,
            voices: voices.iter().map(|v| (*v).to_owned()).collect(),
            can_speak: Arc::new(Mutex::new(Ok(()))),
            engines: Mutex::new(Vec::new()),
        })
    }

    fn prefix(&self) -> String {
        if self.id == EngineId::Windows {
            String::new()
        } else {
            format!("{} ", self.id.key())
        }
    }
}

impl EngineFactory for FakeFactory {
    fn id(&self) -> EngineId {
        self.id
    }
    fn engine_listed(&self) -> bool {
        self.listed
    }
    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String> {
        note(&self.log, format!("{}engine new", self.prefix()));
        let ctl = Arc::new(EngineCtl {
            log: Arc::clone(&self.log),
            prefix: self.prefix(),
            voices: self.voices.clone(),
            can_speak: Arc::clone(&self.can_speak),
            speaking: AtomicBool::new(false),
            hooks,
            threads: Mutex::new(Vec::new()),
            says: AtomicUsize::new(0),
            said: Mutex::new(Vec::new()),
        });
        lock(&self.engines).push(Arc::clone(&ctl));
        Ok(Box::new(FakeEngine(ctl, self.id)))
    }
}

/// Windows and Piper fakes (Kokoro and Microsoft online answer with the Piper fake: these
/// tests choose only Windows or Piper).
struct FakeSet {
    windows: Arc<FakeFactory>,
    piper: Arc<FakeFactory>,
}

impl EngineSet for FakeSet {
    fn factory(&self, engine: EngineId) -> Arc<dyn EngineFactory> {
        match engine {
            EngineId::Windows => Arc::clone(&self.windows) as Arc<dyn EngineFactory>,
            _ => Arc::clone(&self.piper) as Arc<dyn EngineFactory>,
        }
    }
}

struct Rig {
    host: SpeechHost,
    main: Arc<FakeMain>,
    log: Log,
    warnings: Log,
    factory: Arc<FakeFactory>,
    piper: Arc<FakeFactory>,
    settings: Mutex<VoiceSettings>,
}

impl Rig {
    fn new(voice: &str, listed: bool) -> Self {
        Self::with_settings(
            VoiceSettings {
                voice: voice.to_owned(),
                ..VoiceSettings::default()
            },
            listed,
        )
    }

    fn with_settings(settings: VoiceSettings, listed: bool) -> Self {
        let main = Arc::new(FakeMain::default());
        let log: Log = Arc::default();
        let warnings: Log = Arc::default();
        let factory = FakeFactory::new(EngineId::Windows, &log, listed, &["Anna", "Bob"]);
        let piper = FakeFactory::new(
            EngineId::Piper,
            &log,
            true,
            &["en_US-joe-medium", "en_GB-alba-medium"],
        );
        let set = Arc::new(FakeSet {
            windows: Arc::clone(&factory),
            piper: Arc::clone(&piper),
        });
        let sink = Arc::clone(&warnings);
        let host = SpeechHost::with_parts(
            Arc::clone(&main) as Arc<dyn MainThread>,
            set as Arc<dyn EngineSet>,
            settings.clone(),
            Box::new(move |text| note(&sink, text)),
        );
        Self {
            host,
            main,
            log,
            warnings,
            factory,
            piper,
            settings: Mutex::new(settings),
        }
    }

    /// Voice Settings change (the Options panel's `settings_changed`).
    fn apply(&self, change: impl FnOnce(&mut VoiceSettings)) {
        let settings = {
            let mut s = lock(&self.settings);
            change(&mut s);
            s.clone()
        };
        let mut host = self.host.clone();
        host.set_voice_settings(settings);
        self.main.run();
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

    /// The saved Windows voice changes (was `set_voice`).
    fn set_voice(&self, name: &str) {
        self.apply(|s| s.voice = name.to_owned());
    }

    /// The current engine's speech ends on its own.
    fn end(&self, engine: usize) {
        let ctl = Arc::clone(&lock(&self.factory.engines)[engine]);
        note(&self.log, "end");
        ctl.speaking.store(false, Ordering::SeqCst);
        (ctl.hooks.on_ready)();
        self.main.run();
    }

    fn voices_text(&self) -> String {
        let names: Vec<String> = self
            .host
            .voices(EngineId::Windows)
            .into_iter()
            .map(|v| v.id)
            .collect();
        format!("voices {}", names.join(","))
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

/// Runs scenario `name` and compares the engine calls and warnings with the old program's.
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

/// The old program's quirk, kept: the stop's Ready signal speaks the next queued request (B), and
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

// ---- Voice Settings (09 S58, S59, S187-S189; contract section 3) ---------------------------
// Each test below fails on the old code: the host had one Windows factory and no engine
// choice, master, fallback or Test voice (`with_parts` took a factory and a voice name).

fn piper_settings(voice: &str) -> VoiceSettings {
    VoiceSettings {
        engine: EngineId::Piper,
        voice: voice.to_owned(),
        ..VoiceSettings::default()
    }
}

fn piper_ctl(rig: &Rig) -> Arc<EngineCtl> {
    Arc::clone(lock(&rig.piper.engines).last().expect("a Piper engine"))
}

fn windows_ctl(rig: &Rig) -> Arc<EngineCtl> {
    Arc::clone(lock(&rig.factory.engines).last().expect("a Windows engine"))
}

type Results = Arc<Mutex<Vec<Result<(), String>>>>;

fn recorder() -> (Results, TestDone) {
    let results: Results = Arc::default();
    let sink = Arc::clone(&results);
    (results, Arc::new(move |r| lock(&sink).push(r)))
}

/// S58, S187: the chosen engine speaks every phrase with the action's numbers and the
/// master Speed and Volume; the Windows engine is made (the fallback) but says nothing.
#[test]
fn the_chosen_engine_speaks_with_the_master() {
    let rig = Rig::with_settings(
        VoiceSettings {
            speed: 1.5,
            volume_percent: 50,
            ..piper_settings("en_GB-alba-medium")
        },
        true,
    );
    rig.start();
    rig.say_with("A", 0.5, 0.8, 0.25, QueueBack);
    assert_eq!(
        *lock(&rig.log),
        vec![
            "engine new",
            "piper engine new",
            "piper voice en_GB-alba-medium",
            "piper say A 0.5 0.8 0.25",
        ]
    );
    let said = lock(&piper_ctl(&rig).said).clone();
    assert_eq!(said[0].prosody.master_speed, 1.5);
    assert!((said[0].prosody.volume() - 0.4).abs() < 1e-12);
    assert_eq!(windows_ctl(&rig).says.load(Ordering::SeqCst), 0);
    assert!(lock(&rig.warnings).is_empty());
}

/// S59, S186: a saved voice the engine does not offer: the engine's default speaks.
#[test]
fn a_saved_voice_the_engine_lacks_means_its_default() {
    let rig = Rig::with_settings(piper_settings("en_US-gone-medium"), true);
    rig.start();
    assert!(lock(&rig.log).contains(&"piper voice en_US-joe-medium".to_owned()));
}

/// S58, S187: changed while running, from the next phrase: a new master, then a new
/// engine (Windows again) and back.
#[test]
fn changes_apply_from_the_next_phrase() {
    let rig = Rig::with_settings(piper_settings(""), true);
    rig.start();
    rig.apply(|s| {
        *s = VoiceSettings {
            speed: 2.0,
            ..piper_settings("")
        }
    });
    rig.say("A", Interrupt);
    assert_eq!(lock(&piper_ctl(&rig).said)[0].prosody.master_speed, 2.0);
    rig.apply(|s| s.engine = EngineId::Windows);
    rig.say("B", Interrupt);
    assert!(lock(&rig.log).contains(&"say B 0.0 1.0 0.0".to_owned()));
    rig.apply(|s| s.engine = EngineId::Piper);
    rig.say("C", Interrupt);
    assert_eq!(lock(&rig.piper.engines).len(), 2, "a new Piper engine");
    assert!(lock(&rig.log).contains(&"piper say C 0.0 1.0 0.0".to_owned()));
}

/// S189: the chosen engine cannot speak: a Windows voice says the phrase, one warning per
/// (engine, reason), and the reason is kept for the note line.
#[test]
fn an_engine_that_cannot_speak_falls_back_to_windows_and_warns_once() {
    let rig = Rig::with_settings(piper_settings(""), true);
    *lock(&rig.piper.can_speak) = Err("the voice is not downloaded".into());
    rig.start();
    rig.say("A", Interrupt);
    rig.say("B", Interrupt);
    *lock(&rig.piper.can_speak) = Err("the runtime did not load".into());
    rig.say("C", Interrupt);
    let windows = lock(&windows_ctl(&rig).said).clone();
    let texts: Vec<_> = windows.iter().map(|u| u.text.as_str()).collect();
    assert_eq!(texts, ["A", "B", "C"]);
    assert_eq!(piper_ctl(&rig).says.load(Ordering::SeqCst), 0);
    assert_eq!(
        *lock(&rig.warnings),
        vec![
            "Piper (offline, download) cannot speak: the voice is not downloaded; using a Windows voice.",
            "Piper (offline, download) cannot speak: the runtime did not load; using a Windows voice.",
        ]
    );
    assert_eq!(
        rig.host.last_fallback().as_deref(),
        Some("the runtime did not load; using a Windows voice")
    );
    rig.apply(|s| s.voice = "en_GB-alba-medium".into());
    assert_eq!(rig.host.last_fallback(), None, "cleared by a new voice");
}

/// S189: a phrase the engine fails to make (on its own thread) is said by a Windows voice.
#[test]
fn a_failed_phrase_is_said_by_windows() {
    let rig = Rig::with_settings(piper_settings(""), true);
    rig.start();
    rig.say("A", QueueBack);
    let ctl = piper_ctl(&rig);
    let utterance = lock(&ctl.said)[0].clone();
    (ctl.hooks.on_failed)(utterance, "model error".into());
    rig.main.run();
    assert_eq!(lock(&windows_ctl(&rig).said)[0].text, "A");
    assert_eq!(lock(&rig.warnings).len(), 1);
}

/// S188: Test voice speaks the sample with no Run, with the master only; it reports Ok when
/// the sound ends; pressing Stop ends it too.
#[test]
fn test_voice_speaks_the_sample_without_a_run() {
    let rig = Rig::with_settings(
        VoiceSettings {
            speed: 1.25,
            ..piper_settings("")
        },
        true,
    );
    let (results, done) = recorder();
    rig.host.test_voice(done);
    assert!(rig.host.is_testing());
    rig.main.run();
    let ctl = piper_ctl(&rig);
    let said = lock(&ctl.said).clone();
    assert_eq!(said.len(), 1);
    assert_eq!(said[0].text, TEST_SAMPLE);
    assert_eq!(said[0].prosody.action_rate, 0.0);
    assert_eq!(said[0].prosody.master_speed, 1.25);
    assert!(lock(&results).is_empty());
    ctl.speaking.store(false, Ordering::SeqCst);
    (ctl.hooks.on_ready)();
    rig.main.run();
    assert_eq!(*lock(&results), vec![Ok(())]);
    assert!(!rig.host.is_testing());

    let (results, done) = recorder();
    rig.host.test_voice(done);
    rig.main.run();
    rig.host.stop_test();
    assert_eq!(*lock(&results), vec![Ok(())]);
    assert!(!rig.host.is_testing());
}

/// S188: when the engine cannot speak, Test voice reports the reason and nothing is said
/// (no fallback, nothing downloaded).
#[test]
fn test_voice_reports_why_it_cannot_speak() {
    let rig = Rig::with_settings(piper_settings(""), true);
    *lock(&rig.piper.can_speak) = Err("the voice needs a download".into());
    let (results, done) = recorder();
    rig.host.test_voice(done);
    rig.main.run();
    assert_eq!(
        *lock(&results),
        vec![Err("the voice needs a download".to_owned())]
    );
    assert_eq!(windows_ctl(&rig).says.load(Ordering::SeqCst), 0);
    assert_eq!(piper_ctl(&rig).says.load(Ordering::SeqCst), 0);
    assert!(lock(&rig.warnings).is_empty());
}

/// The panel lists another engine's voices without choosing it.
#[test]
fn voices_of_an_engine_not_chosen_are_listed() {
    let rig = Rig::new("", true);
    let ids: Vec<String> = rig
        .host
        .voices(EngineId::Piper)
        .into_iter()
        .map(|v| v.id)
        .collect();
    assert_eq!(ids, ["en_US-joe-medium", "en_GB-alba-medium"]);
}
