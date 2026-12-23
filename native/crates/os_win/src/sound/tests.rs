// SPDX-License-Identifier: GPL-3.0-only

//! The sound player over fakes: the golden `sound_expected.json` is today's `AudioPlayer`
//! run over a fake `AudioSample`; nothing is decoded or played here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use gremlin_core::output::{PlaybackMode, SoundPlayer, SoundRequest};
use gremlin_core::sync::{lock, Event};
use serde_json::Value;

use super::*;

type Log = Arc<Mutex<Vec<String>>>;
/// Runs on the playback thread when a sample's device has closed (the race test).
type CloseHook = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;
/// Runs at the start of a sample's cancel, on the thread that cancels, with the sample's name
/// (the race test).
type CancelHook = Arc<Mutex<Option<Arc<dyn Fn(&str) + Send + Sync>>>>;

/// How long the race test holds the stop at its cancel of `b`: on the old code the playback
/// thread, already woken by the stop, closes `b` in a few milliseconds.
const HOLD: Duration = Duration::from_millis(500);

fn note(log: &Log, text: impl Into<String>) {
    lock(log).push(text.into());
}

/// Waits up to `limit` for `text` in the log; true if it came.
fn wait_up_to(log: &Log, text: &str, limit: Duration) -> bool {
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + limit;
    let tick = Event::new();
    loop {
        if lock(log).iter().any(|line| line == text) {
            return true;
        }
        if clock.monotonic() >= deadline {
            return false;
        }
        tick.wait_timeout(Duration::from_millis(5));
    }
}

struct FakeSample {
    name: String,
    log: Log,
    done: Event,
    closed: AtomicBool,
    on_close: CloseHook,
    on_cancel: CancelHook,
}

impl Sample for FakeSample {
    fn start(&self) -> Result<(), String> {
        note(&self.log, format!("start {}", self.name));
        Ok(())
    }
    fn cancel(&self) {
        let hook = lock(&self.on_cancel).clone();
        if let Some(hook) = hook {
            hook(&self.name);
        }
        note(&self.log, format!("cancel {}", self.name));
        self.done.set();
    }
    fn is_done(&self) -> bool {
        self.done.is_set()
    }
    fn wait_done(&self, timeout: Duration) -> bool {
        self.done.wait_timeout(timeout)
    }
    fn close(&self) {
        if !self.closed.swap(true, Ordering::SeqCst) {
            note(&self.log, format!("close {}", self.name));
            let hook = lock(&self.on_close).clone();
            if let Some(hook) = hook {
                hook();
            }
        }
    }
    /// Like the real close, it cancels a sound still playing. A sound already cancelled is
    /// not cancelled again: the golden's one `cancel` per sound came from the Stop, but the
    /// playback thread may take the list before the Stop does (a loaded CI runner), and then
    /// this cancel is the one that stops it.
    fn close_within(&self, timeout: Duration) {
        if !self.is_done() {
            self.cancel();
        }
        self.wait_done(timeout);
        self.close();
    }
}

#[derive(Default)]
struct FakeBackend {
    log: Log,
    samples: Mutex<HashMap<String, Arc<FakeSample>>>,
    /// Sounds end by themselves at once (the race test).
    instant: bool,
    on_close: CloseHook,
    on_cancel: CancelHook,
}

impl FakeBackend {
    fn finish(&self, name: &str) {
        lock(&self.samples)[name].done.set();
    }
}

impl SoundBackend for FakeBackend {
    fn open(&self, file: &str, volume: i32) -> Result<Arc<dyn Sample>, String> {
        if file.starts_with("bad") {
            return Err("boom".into());
        }
        note(&self.log, format!("open {file} {volume}"));
        let sample = Arc::new(FakeSample {
            name: file.to_owned(),
            log: Arc::clone(&self.log),
            done: Event::new(),
            closed: AtomicBool::new(false),
            on_close: Arc::clone(&self.on_close),
            on_cancel: Arc::clone(&self.on_cancel),
        });
        if self.instant {
            sample.done.set();
        }
        lock(&self.samples).insert(file.to_owned(), Arc::clone(&sample));
        Ok(sample)
    }
}

struct Rig {
    host: SoundHost,
    backend: Arc<FakeBackend>,
    warnings: Log,
}

impl Rig {
    fn new(mode: PlaybackMode, instant: bool) -> Self {
        let backend = Arc::new(FakeBackend {
            instant,
            ..FakeBackend::default()
        });
        let warnings: Log = Arc::default();
        let sink = Arc::clone(&warnings);
        let host = SoundHost::with_warn(
            Arc::clone(&backend) as Arc<dyn SoundBackend>,
            mode,
            Box::new(move |text| note(&sink, text)),
        );
        Self {
            host,
            backend,
            warnings,
        }
    }

    fn enqueue(&self, file: &str, volume: i32) {
        let mut host = self.host.clone();
        assert_eq!(
            host.play(SoundRequest {
                file: file.into(),
                volume
            }),
            Ok(())
        );
    }

    fn wait_for(&self, text: &str) {
        if !wait_up_to(&self.backend.log, text, Duration::from_secs(5)) {
            panic!(
                "timed out waiting for {text:?}; log {:?}",
                lock(&self.backend.log)
            );
        }
    }

    fn pause(&self, ms: u64) {
        Event::new().wait_timeout(Duration::from_millis(ms));
    }
}

fn golden() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../test/golden_files/sound_expected.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).expect("json")
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .expect("array")
        .iter()
        .map(|v| v.as_str().expect("text").to_owned())
        .collect()
}

fn check(name: &str, body: impl FnOnce(&Rig)) {
    let want = golden()["scenarios"][name].clone();
    let mode = PlaybackMode::from_name(want["mode"].as_str().expect("mode")).expect("known mode");
    let rig = Rig::new(mode, false);
    body(&rig);
    assert_eq!(
        *lock(&rig.backend.log),
        texts(&want["log"]),
        "{name}: calls"
    );
    assert_eq!(
        *lock(&rig.warnings),
        texts(&want["warnings"]),
        "{name}: warnings"
    );
}

#[test]
fn sequential_waits_for_the_sound_before() {
    check("sequential", |r| {
        r.host.start();
        r.enqueue("a", 80);
        r.enqueue("b", 50);
        r.wait_for("start a");
        r.pause(200);
        let early = lock(&r.backend.log).iter().any(|l| l == "open b 50");
        note(
            &r.backend.log,
            if early {
                "check: b opened early"
            } else {
                "check: b not opened yet"
            },
        );
        r.backend.finish("a");
        r.wait_for("start b");
        r.backend.finish("b");
        r.wait_for("close b");
        r.host.stop();
    });
}

#[test]
fn interrupt_cancels_the_sound_playing() {
    check("interrupt", |r| {
        r.host.start();
        r.enqueue("a", 100);
        r.wait_for("start a");
        r.enqueue("b", 100);
        r.wait_for("start b");
        r.wait_for("close a");
        r.host.stop();
    });
}

/// A stop that arrives while an interrupted sound's device is closing must not cancel that
/// sound again. The stop is made at that very moment, from the close itself. It failed on
/// the code that logged the close while the sound was still listed as playing: the stop
/// cancelled `a` a second time (seen once in four runs of the test above).
#[test]
fn a_stop_while_an_interrupted_sound_closes_does_not_cancel_it_again() {
    let rig = Rig::new(PlaybackMode::Interrupt, false);
    let inner = Arc::clone(&rig.host.inner);
    let stop_at_close: Arc<dyn Fn() + Send + Sync> = Arc::new(move || inner.ask_to_stop());
    rig.host.start();
    rig.enqueue("a", 100);
    rig.wait_for("start a");
    *lock(&rig.backend.on_close) = Some(stop_at_close);
    rig.enqueue("b", 100);
    rig.wait_for("close b");
    *lock(&rig.backend.on_close) = None;
    rig.host.stop();
    let want = golden()["scenarios"]["interrupt"]["log"].clone();
    assert_eq!(*lock(&rig.backend.log), texts(&want));
}

/// A stop that has read the list of playing sounds must not cancel the last sound, `b`, after
/// the playback thread has closed its device. The stop is held at the start of its cancel of
/// `b` until `b` has closed (at most `HOLD`). It failed on the code that let the list go before
/// cancelling: the playback thread, woken by the stop, cancelled and closed `b` meanwhile and
/// the stop then cancelled it again (the extra "cancel b" at the end, seen in two loaded full
/// runs of `interrupt_cancels_the_sound_playing`).
#[test]
fn a_stop_does_not_cancel_the_last_sound_again_after_its_device_closed() {
    let rig = Rig::new(PlaybackMode::Interrupt, false);
    rig.host.start();
    rig.enqueue("a", 100);
    rig.wait_for("start a");
    rig.enqueue("b", 100);
    rig.wait_for("start b");
    rig.wait_for("close a");
    let stopper = thread::current().id();
    let log = Arc::clone(&rig.backend.log);
    let hold_the_stop: Arc<dyn Fn(&str) + Send + Sync> = Arc::new(move |name| {
        if name == "b" && thread::current().id() == stopper {
            wait_up_to(&log, "close b", HOLD);
        }
    });
    *lock(&rig.backend.on_cancel) = Some(hold_the_stop);
    rig.host.stop();
    *lock(&rig.backend.on_cancel) = None;
    let want = golden()["scenarios"]["interrupt"]["log"].clone();
    assert_eq!(*lock(&rig.backend.log), texts(&want));
}

#[test]
fn overlap_plays_in_parallel() {
    check("overlap", |r| {
        r.host.start();
        r.enqueue("a", 100);
        r.enqueue("b", 30);
        r.wait_for("start a");
        r.wait_for("start b");
        // One at a time: two sounds that end together close in the order the playback
        // thread happens to see them done, so the golden's order needs a to end first.
        r.backend.finish("a");
        r.wait_for("close a");
        r.backend.finish("b");
        r.wait_for("close b");
        r.host.stop();
    });
}

#[test]
fn stop_drops_the_queue_and_cancels_what_plays() {
    check("stop_clears", |r| {
        r.host.start();
        r.enqueue("a", 100);
        r.enqueue("b", 100);
        r.enqueue("c", 100);
        r.wait_for("start a");
        r.host.stop();
        r.pause(100);
    });
}

#[test]
fn nothing_plays_with_no_run_now_or_at_the_next_run() {
    check("outside_a_run", |r| {
        r.enqueue("a", 100);
        r.host.start();
        r.pause(100);
        r.host.stop();
        r.enqueue("b", 100);
        r.host.start();
        r.pause(100);
        r.host.stop();
    });
}

#[test]
fn a_file_that_cannot_be_opened_is_warned_about_once_and_the_next_still_plays() {
    check("unreadable", |r| {
        r.host.start();
        r.enqueue("bad1", 100);
        r.enqueue("ok", 100);
        r.enqueue("bad1", 100);
        r.wait_for("start ok");
        r.backend.finish("ok");
        r.wait_for("close ok");
        r.pause(100);
        r.host.stop();
    });
}

#[test]
fn the_mode_option_changes_what_the_next_sound_does() {
    let rig = Rig::new(PlaybackMode::Overlap, false);
    let mut host = rig.host.clone();
    host.set_playback_mode(PlaybackMode::Interrupt);
    rig.host.start();
    rig.enqueue("a", 100);
    rig.wait_for("start a");
    rig.enqueue("b", 100);
    rig.wait_for("start b");
    rig.wait_for("cancel a");
    rig.host.stop();
}

/// The text the old program's `decode_file` raises, for the files the rodio backend cannot decode
/// (the open fails before any device is touched).
#[test]
fn decode_failures_read_like_miniaudios() {
    let want = golden()["decode_errors"].clone();
    let dir = std::env::temp_dir().join(format!("gremlin_sound_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let junk = dir.join("junk.wav");
    let empty = dir.join("empty.wav");
    let missing = dir.join("missing.wav");
    std::fs::write(&junk, "junk").expect("junk");
    std::fs::write(&empty, b"").expect("empty");
    for (name, path) in [("junk", &junk), ("empty", &empty), ("missing", &missing)] {
        let file = path.to_string_lossy().into_owned();
        let Err(text) = RodioBackend.open(&file, 100) else {
            panic!("{name} opened");
        };
        let expected = want[name]["text"]
            .as_str()
            .expect("text")
            .replace("<PATH>", &file);
        assert_eq!(text, expected, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sounds asked for from several threads while Runs start and stop and the sounds end by
/// themselves: nothing hangs or panics, and every device that was opened is closed.
#[test]
fn play_while_runs_start_and_stop_closes_every_device() {
    let rig = Arc::new(Rig::new(PlaybackMode::Overlap, true));
    let askers: Vec<_> = (0..3)
        .map(|n| {
            let rig = Arc::clone(&rig);
            thread::spawn(move || {
                for i in 0..100 {
                    rig.enqueue(&format!("s{n}-{i}"), 50);
                }
            })
        })
        .collect();
    let toggler = {
        let rig = Arc::clone(&rig);
        thread::spawn(move || {
            for _ in 0..30 {
                rig.host.start();
                rig.pause(2);
                rig.host.stop();
            }
        })
    };
    for handle in askers {
        handle.join().expect("asker");
    }
    toggler.join().expect("toggler");
    rig.host.stop();
    let log = lock(&rig.backend.log).clone();
    let opened = log.iter().filter(|l| l.starts_with("open ")).count();
    let closed = log.iter().filter(|l| l.starts_with("close ")).count();
    assert_eq!(opened, closed, "{opened} opened, {closed} closed");
}
