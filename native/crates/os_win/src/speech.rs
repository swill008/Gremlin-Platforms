// SPDX-License-Identifier: GPL-3.0-only

//! The speech service of the Text to Speech action (stage J1 group C; RUST-HOST-TRAITS).
//!
//! Python: `gremlin/tts.py` `TTSManager`: a queue of requests and one engine (Qt's `winrt`
//! text to speech), both kept on the main thread (06 S105): the input thread hands each
//! request over with `main_call` and never waits. [`SpeechHost`] is `TTSManager` line for
//! line over three seams: [`MainThread`] (`threads.main_call`), [`SpeechEngine`] (the
//! `QTextToSpeech` object and its `stateChanged` signal) and [`EngineFactory`]
//! (`QTextToSpeech("winrt")`, `availableEngines()`). [`winrt::WinrtFactory`] is the real
//! engine (Windows `SpeechSynthesizer`, played through rodio); tests put fakes behind the
//! seams, so nothing is synthesised or spoken.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::output::{SpeechQueueMode, SpeechRequest, SpeechService};
use gremlin_core::sync::lock;

pub mod winrt;

#[cfg(test)]
mod tests;

/// Runs a job on the main thread, later (Python `threads.main_call`, which the input
/// thread never waits for).
pub trait MainThread: Send + Sync {
    fn post(&self, job: Box<dyn FnOnce() + Send>);
}

/// One speech engine (Python `QTextToSpeech`). Only the main thread calls it (through the
/// jobs posted to [`MainThread`]).
pub trait SpeechEngine: Send {
    /// The voices' names, in the engine's order (`availableVoices()`).
    fn voices(&self) -> Vec<String>;
    /// Uses the voice with this name; false when there is none (the caller looks first).
    fn set_voice(&mut self, name: &str) -> bool;
    /// The engine's state is `Error` (`QTextToSpeech.State.Error`).
    fn failed(&self) -> bool;
    /// The engine's state is `Ready` (nothing is being spoken).
    fn is_ready(&self) -> bool;
    /// Stops the speech (`stop()`). True when that moved the engine to Ready from another
    /// state: Qt emits `stateChanged(Ready)` inside `stop()`, so the caller runs the
    /// signal's handler (`_on_state_changed`) before `stop()` returns to its own code.
    fn stop(&mut self) -> bool;
    /// `setRate`, `setVolume`, `setPitch` and `say` (Qt's ranges: rate and pitch -1..1,
    /// volume 0..1).
    fn say(&mut self, text: &str, rate: f64, volume: f64, pitch: f64);
}

/// Makes engines (Python `QTextToSpeech("winrt")`).
pub trait EngineFactory: Send + Sync {
    /// The `winrt` engine is among `QTextToSpeech.availableEngines()`.
    fn engine_listed(&self) -> bool;
    /// A new engine on the system's default voice. `on_ready` is called, from any thread,
    /// when speech ends on its own (the `stateChanged(Ready)` signal outside `stop()`).
    fn create(
        &self,
        on_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Box<dyn SpeechEngine>, String>;
}

/// The engine of an engine that could not be made (Python keeps the `QTextToSpeech` object
/// in its `Error` state): it never says anything.
struct DeadEngine;

impl SpeechEngine for DeadEngine {
    fn voices(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_voice(&mut self, _name: &str) -> bool {
        false
    }
    fn failed(&self) -> bool {
        true
    }
    fn is_ready(&self) -> bool {
        false
    }
    fn stop(&mut self) -> bool {
        false
    }
    fn say(&mut self, _text: &str, _rate: f64, _volume: f64, _pitch: f64) {}
}

struct State {
    queue: VecDeque<SpeechRequest>,
    engine: Option<Box<dyn SpeechEngine>>,
    /// The configured voice (`action/text-to-speech/voice`; "" is the system voice).
    voice: String,
    /// None until checked; then true when Windows speech can't be used.
    unavailable: Option<bool>,
}

struct Inner {
    main: Arc<dyn MainThread>,
    factory: Arc<dyn EngineFactory>,
    state: Mutex<State>,
    /// True between `start` and `stop` (a Run): speech asked for with no Run on is ignored
    /// (06 Q8).
    running: AtomicBool,
    /// Where a warning goes: the "system" log.
    warn: Box<dyn Fn(&str) + Send + Sync>,
    me: Weak<Inner>,
}

/// The real [`SpeechService`]: a cheap handle, so the runtime keeps one to call `start`,
/// `stop` and `close` and hands another to the outputs.
#[derive(Clone)]
pub struct SpeechHost {
    inner: Arc<Inner>,
}

impl SpeechHost {
    /// Speech through Windows' own engine; `voice` is the saved voice name.
    pub fn new(main: Arc<dyn MainThread>, voice: &str) -> Self {
        Self::with_parts(
            main,
            Arc::new(winrt::WinrtFactory),
            voice,
            Box::new(|text| log::warn!(target: "system", "{text}")),
        )
    }

    /// Speech over another engine and another place for its warnings (tests).
    pub fn with_parts(
        main: Arc<dyn MainThread>,
        factory: Arc<dyn EngineFactory>,
        voice: &str,
        warn: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        let inner = Arc::new_cyclic(|me| Inner {
            main,
            factory,
            state: Mutex::new(State {
                queue: VecDeque::new(),
                engine: None,
                voice: voice.to_owned(),
                unavailable: None,
            }),
            running: AtomicBool::new(false),
            warn,
            me: me.clone(),
        });
        Self { inner }
    }

    /// A Run starts: speech is taken from now until `stop` (`TTSManager.start`). From any
    /// thread; the engine is made on the main thread, where it lives.
    pub fn start(&self) {
        self.inner.running.store(true, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        self.inner
            .main
            .post(Box::new(move || inner.prepare_engine()));
    }

    /// The Run ends: the queue is cleared and speech stopped on the main thread; speech asked
    /// for after this is ignored at once (`TTSManager.stop`).
    pub fn stop(&self) {
        self.inner.running.store(false, Ordering::SeqCst);
        let inner = Arc::clone(&self.inner);
        self.inner.main.post(Box::new(move || inner.stop_now()));
    }

    /// Releases the engine at program exit (`TTSManager.close`). Main thread only; safe to
    /// call twice or with no engine.
    pub fn close(&self) {
        self.inner.running.store(false, Ordering::SeqCst);
        self.inner.stop_now();
        let engine = lock(&self.inner.state).engine.take();
        drop(engine);
    }

    /// Makes the engine if there is none, with no Run needed: Options lists the voices
    /// (`TTSManager.prepare_engine`). Main thread.
    pub fn prepare_engine(&self) {
        self.inner.prepare_engine();
    }

    /// False when Windows speech can't be used: nothing will be said (`speech_available`).
    /// The first time it is found missing, one warning goes to the log.
    pub fn speech_available(&self) -> bool {
        self.inner.speech_available()
    }

    /// The voices' names; empty before the engine exists (`available_voices`). Main thread.
    pub fn available_voices(&self) -> Vec<String> {
        lock(&self.inner.state)
            .engine
            .as_ref()
            .map(|engine| engine.voices())
            .unwrap_or_default()
    }
}

impl Inner {
    fn prepare_engine(&self) {
        let mut state = lock(&self.state);
        if state.engine.is_some() {
            return;
        }
        let me = self.me.clone();
        let main = Arc::clone(&self.main);
        let on_ready: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            // The engine's `stateChanged(Ready)` reaches the main thread as a job.
            if let Some(inner) = me.upgrade() {
                main.post(Box::new(move || inner.speak_next_now(false)));
            }
        });
        let mut engine = match self.factory.create(on_ready) {
            Ok(engine) => engine,
            Err(_) => Box::new(DeadEngine),
        };
        if !state.voice.is_empty() {
            let wanted = state.voice.clone();
            if engine.voices().contains(&wanted) {
                engine.set_voice(&wanted);
            }
        }
        let failed = engine.failed();
        state.engine = Some(engine);
        if failed {
            self.mark_unavailable(&mut state);
        }
        drop(state);
        self.speech_available();
    }

    fn speech_available(&self) -> bool {
        let mut state = lock(&self.state);
        if state.unavailable.is_none() {
            if self.factory.engine_listed() {
                state.unavailable = Some(false);
            } else {
                self.mark_unavailable(&mut state);
            }
        }
        state.unavailable != Some(true)
    }

    fn mark_unavailable(&self, state: &mut State) {
        if state.unavailable == Some(true) {
            return;
        }
        state.unavailable = Some(true);
        (self.warn)("Windows speech is not available: Text to Speech actions say nothing.");
    }

    fn stop_now(&self) {
        let mut state = lock(&self.state);
        state.queue.clear();
        let signalled = state.engine.as_mut().is_some_and(|engine| engine.stop());
        if signalled {
            self.speak_next(&mut state, false);
        }
    }

    /// `TTSManager._enqueue_now`, run on the main thread.
    fn enqueue_now(&self, request: SpeechRequest, mode: SpeechQueueMode) {
        if !self.running.load(Ordering::SeqCst) {
            return; // stopped while it was on its way
        }
        let mut state = lock(&self.state);
        let mut force = false;
        match mode {
            SpeechQueueMode::QueueBack => state.queue.push_back(request),
            SpeechQueueMode::QueueFront => state.queue.push_front(request),
            SpeechQueueMode::Interrupt => {
                let signalled = state.engine.as_mut().is_some_and(|engine| engine.stop());
                if signalled {
                    self.speak_next(&mut state, false);
                }
                state.queue.push_front(request);
                force = true;
            }
        }
        self.speak_next(&mut state, force);
    }

    fn speak_next_now(&self, force: bool) {
        let mut state = lock(&self.state);
        self.speak_next(&mut state, force);
    }

    /// `TTSManager._speak_next`: pops and speaks the next queued item.
    fn speak_next(&self, state: &mut State, force: bool) {
        if state.queue.is_empty() {
            return;
        }
        let Some(engine) = state.engine.as_mut() else {
            return;
        };
        if !engine.is_ready() && !force {
            return;
        }
        let Some(request) = state.queue.pop_front() else {
            return;
        };
        engine.say(&request.text, request.rate, request.volume, request.pitch);
    }

    /// `TTSManager.update_voice`, run on the main thread: this voice from now on, or the
    /// system's default when it is not installed.
    fn update_voice(&self, name: &str) {
        let mut state = lock(&self.state);
        state.voice = name.to_owned();
        let Some(engine) = state.engine.as_mut() else {
            return;
        };
        if engine.voices().iter().any(|voice| voice == name) && engine.set_voice(name) {
            return;
        }
        // No "back to default" in the engine: a new one starts with it (and applies the saved
        // voice, if installed).
        // The old engine's stop() still reaches its signal handler (Python disconnects it
        // after the stop), which speaks the next queued request on it.
        let signalled = engine.stop();
        if signalled {
            self.speak_next(&mut state, false);
        }
        state.engine = None;
        drop(state);
        self.prepare_engine();
        self.speak_next_now(false);
    }
}

impl SpeechService for SpeechHost {
    fn set_voice(&mut self, name: &str) {
        let inner = Arc::clone(&self.inner);
        let name = name.to_owned();
        self.inner
            .main
            .post(Box::new(move || inner.update_voice(&name)));
    }

    /// `TTSManager.enqueue`: with no Run on nothing is said; otherwise the request goes to the
    /// main thread (09 R10) and this returns at once.
    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        if !self.inner.running.load(Ordering::SeqCst) {
            return;
        }
        let inner = Arc::clone(&self.inner);
        self.inner
            .main
            .post(Box::new(move || inner.enqueue_now(request, mode)));
    }
}
