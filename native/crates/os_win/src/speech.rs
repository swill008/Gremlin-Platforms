// SPDX-License-Identifier: GPL-3.0-only

//! The speech service of the Text to Speech action (stage J1 group C; RUST-HOST-TRAITS) and
//! the engine choice of Voice Settings (09 S58, S59, S181-S193; contract
//! `claude/plans/voice-settings-contract.md` section 3).
//!
//! Python: `gremlin/tts.py` `TTSManager`: a queue of requests and one engine, both kept on
//! the main thread (06 S105): the input thread hands each request over with `main_call` and
//! never waits. [`SpeechHost`] keeps `TTSManager`'s queue line for line over three seams:
//! [`MainThread`] (`threads.main_call`), [`SpeechEngine`] (one engine) and [`EngineSet`]
//! (every engine's [`EngineFactory`]). The Windows engine ([`winrt::WinrtFactory`]) is always
//! made: it speaks when Windows voices are chosen and is the fallback when the chosen engine
//! cannot speak (S189). Tests put fakes behind the seams, so nothing is synthesised or
//! spoken.

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::output::{SpeechQueueMode, SpeechRequest, SpeechService};
use gremlin_core::sync::lock;
use gremlin_core::voice::{
    default_voice, EngineId, Prosody, Utterance, VoiceInfo, VoiceSettings, TEST_SAMPLE,
};

pub mod audio_out;
pub mod edge;
pub mod kokoro;
pub mod neural;
pub mod piper;
pub mod winrt;

#[cfg(test)]
mod tests;

/// Runs a job on the main thread, later (Python `threads.main_call`, which the input
/// thread never waits for).
pub trait MainThread: Send + Sync {
    fn post(&self, job: Box<dyn FnOnce() + Send>);
}

/// One speech engine. Only the main thread calls it (through the jobs posted to
/// [`MainThread`]).
pub trait SpeechEngine: Send {
    fn id(&self) -> EngineId;
    /// The engine's voices (Windows: installed, every language; others: their list).
    fn voices(&self) -> Vec<VoiceInfo>;
    /// Uses this voice id; false when the engine has no such voice (caller then uses default).
    fn set_voice(&mut self, voice_id: &str) -> bool;
    /// Ok when a phrase can be spoken now (files there, runtime loads, not offline). Cheap:
    /// file sizes and markers only, no hashing; may load the runtime the first time.
    fn can_speak(&self) -> Result<(), String>;
    /// The engine's state is `Error` (`QTextToSpeech.State.Error`).
    fn failed(&self) -> bool;
    /// The engine's state is `Ready` (nothing is being spoken).
    fn is_ready(&self) -> bool;
    /// Stops the speech (`stop()`). True when that moved the engine to Ready from another
    /// state: Qt emits `stateChanged(Ready)` inside `stop()`, so the caller runs the
    /// signal's handler (`_on_state_changed`) before `stop()` returns to its own code.
    fn stop(&mut self) -> bool;
    /// Returns at once; synthesis and playback run on the engine's own program thread.
    fn say(&mut self, utterance: &Utterance);
}

/// What an engine tells the host, from any thread.
#[derive(Clone)]
pub struct EngineHooks {
    /// Speech ended on its own (the `stateChanged(Ready)` signal outside `stop()`).
    pub on_ready: Arc<dyn Fn() + Send + Sync>,
    /// The phrase could not be made (model error, Microsoft error): the host speaks it with
    /// the Windows engine and warns once per (engine, reason) (S189).
    pub on_failed: Arc<dyn Fn(Utterance, String) + Send + Sync>,
}

impl EngineHooks {
    /// Hooks that do nothing (an engine made only to list its voices).
    pub fn none() -> Self {
        Self {
            on_ready: Arc::new(|| {}),
            on_failed: Arc::new(|_, _| {}),
        }
    }
}

/// Makes one engine's speech engines.
pub trait EngineFactory: Send + Sync {
    fn id(&self) -> EngineId;
    /// The engine can be used on this PC (Windows: `QTextToSpeech.availableEngines()` lists
    /// `winrt`).
    fn engine_listed(&self) -> bool;
    /// A new engine on the engine's default voice.
    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String>;
}

/// Every engine's factory (the app builds the real set; tests a fake set).
pub trait EngineSet: Send + Sync {
    fn factory(&self, engine: EngineId) -> Arc<dyn EngineFactory>;
}

/// What Test voice reports: `Ok` when it ended or was stopped, `Err(reason)` when it could
/// not speak.
pub type TestDone = Arc<dyn Fn(Result<(), String>) + Send + Sync>;

/// The engine of an engine that could not be made (Python keeps the `QTextToSpeech` object
/// in its `Error` state): it never says anything.
struct DeadEngine(EngineId);

impl SpeechEngine for DeadEngine {
    fn id(&self) -> EngineId {
        self.0
    }
    fn voices(&self) -> Vec<VoiceInfo> {
        Vec::new()
    }
    fn set_voice(&mut self, _voice_id: &str) -> bool {
        false
    }
    fn can_speak(&self) -> Result<(), String> {
        Err("the engine could not be started".to_owned())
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
    fn say(&mut self, _utterance: &Utterance) {}
}

struct State {
    queue: VecDeque<SpeechRequest>,
    /// Voice Settings (engine, voice, Speed, Volume).
    settings: VoiceSettings,
    /// The Windows engine: speaks Windows voices and every fallback.
    windows: Option<Box<dyn SpeechEngine>>,
    /// The chosen engine when it is not Windows.
    chosen: Option<Box<dyn SpeechEngine>>,
    /// Why the chosen engine could not be made.
    chosen_error: Option<String>,
    /// None until checked; then true when Windows speech can't be used.
    unavailable: Option<bool>,
    /// The (engine, reason) pairs already warned about (S189: one warning per cause).
    warned: HashSet<(EngineId, String)>,
    /// The last fallback's reason, for the panel's note line.
    last_fallback: Option<String>,
    /// A running Test voice's report.
    testing: Option<TestDone>,
}

impl State {
    /// The Windows engine's voice: the saved one while Windows voices are chosen, else the
    /// system's default ("").
    fn windows_voice(&self) -> &str {
        if self.settings.engine == EngineId::Windows {
            &self.settings.voice
        } else {
            ""
        }
    }

    /// Stops every engine; true when one of them signalled Ready.
    fn stop_all(&mut self) -> bool {
        let windows = self.windows.as_mut().is_some_and(|engine| engine.stop());
        let chosen = self.chosen.as_mut().is_some_and(|engine| engine.stop());
        windows || chosen
    }

    /// Every engine that could speak is Ready (nothing is being spoken).
    fn ready(&self) -> bool {
        let target = self.settings.engine;
        let windows = self.windows.as_ref().is_some_and(|engine| {
            engine.is_ready() || (engine.failed() && target != EngineId::Windows)
        });
        let chosen = self
            .chosen
            .as_ref()
            .is_none_or(|engine| engine.failed() || engine.is_ready());
        windows && chosen
    }

    /// Ok when the chosen engine can speak now.
    fn chosen_can_speak(&self) -> Result<(), String> {
        match (&self.chosen, &self.chosen_error) {
            (Some(engine), _) => engine.can_speak(),
            (None, Some(error)) => Err(error.clone()),
            (None, None) => Err("the engine is not started".to_owned()),
        }
    }
}

struct Inner {
    main: Arc<dyn MainThread>,
    engines: Arc<dyn EngineSet>,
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
    /// Speech over these engines with the saved Voice Settings; warnings go to the "system"
    /// log.
    pub fn new(
        main: Arc<dyn MainThread>,
        engines: Arc<dyn EngineSet>,
        settings: VoiceSettings,
    ) -> Self {
        Self::with_parts(
            main,
            engines,
            settings,
            Box::new(|text| log::warn!(target: "system", "{text}")),
        )
    }

    /// Speech with another place for its warnings (tests).
    pub fn with_parts(
        main: Arc<dyn MainThread>,
        engines: Arc<dyn EngineSet>,
        settings: VoiceSettings,
        warn: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        let inner = Arc::new_cyclic(|me| Inner {
            main,
            engines,
            state: Mutex::new(State {
                queue: VecDeque::new(),
                settings,
                windows: None,
                chosen: None,
                chosen_error: None,
                unavailable: None,
                warned: HashSet::new(),
                last_fallback: None,
                testing: None,
            }),
            running: AtomicBool::new(false),
            warn,
            me: me.clone(),
        });
        Self { inner }
    }

    /// A Run starts: speech is taken from now until `stop` (`TTSManager.start`). From any
    /// thread; the engines are made on the main thread, where they live.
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

    /// Releases the engines at program exit (`TTSManager.close`). Main thread only; safe to
    /// call twice or with no engine.
    pub fn close(&self) {
        self.inner.running.store(false, Ordering::SeqCst);
        self.inner.stop_now();
        let (windows, chosen) = {
            let mut state = lock(&self.inner.state);
            (state.windows.take(), state.chosen.take())
        };
        drop(windows);
        drop(chosen);
    }

    /// Makes the chosen engine and the Windows engine if missing, with no Run needed:
    /// Options lists the voices (`TTSManager.prepare_engine`). Main thread.
    pub fn prepare_engine(&self) {
        self.inner.prepare_engine();
    }

    /// False when Windows speech can't be used (`speech_available`). The first time it is
    /// found missing, one warning goes to the log.
    pub fn speech_available(&self) -> bool {
        self.inner.speech_available()
    }

    /// Voice Settings changed (any of engine, voice, speed, volume): from the next phrase.
    /// From any thread; applied on the main thread.
    pub fn apply_settings(&self, settings: VoiceSettings) {
        let inner = Arc::clone(&self.inner);
        self.inner
            .main
            .post(Box::new(move || inner.update_settings(settings)));
    }

    /// An engine's voices, for the Options panel. Windows: the installed voices once the
    /// engine exists (empty before `prepare_engine`); another engine: the chosen engine's
    /// list, or a list from an engine made only for it. Main thread.
    pub fn voices(&self, engine: EngineId) -> Vec<VoiceInfo> {
        {
            let state = lock(&self.inner.state);
            if engine == EngineId::Windows {
                return state
                    .windows
                    .as_ref()
                    .map(|e| e.voices())
                    .unwrap_or_default();
            }
            if let Some(chosen) = state.chosen.as_ref().filter(|e| e.id() == engine) {
                return chosen.voices();
            }
        }
        self.inner
            .engines
            .factory(engine)
            .create(EngineHooks::none())
            .map(|e| e.voices())
            .unwrap_or_default()
    }

    /// Test voice (S188): speaks [`TEST_SAMPLE`] with [`Prosody::test`], with or without a Run,
    /// as an Interrupt; `done(Ok)` when it ends or is stopped, `done(Err(reason))` when it
    /// cannot speak (no fallback for the test). A test already running ends (`done(Ok)`).
    pub fn test_voice(&self, done: TestDone) {
        let before = lock(&self.inner.state).testing.replace(done);
        if let Some(before) = before {
            before(Ok(()));
        }
        let inner = Arc::clone(&self.inner);
        self.inner.main.post(Box::new(move || inner.test_now()));
    }

    /// Stops a running Test voice (`done(Ok)`); nothing when none runs. Main thread.
    pub fn stop_test(&self) {
        let done = {
            let mut state = lock(&self.inner.state);
            let done = state.testing.take();
            if done.is_some() && state.stop_all() {
                self.inner.speak_next(&mut state, false);
            }
            done
        };
        if let Some(done) = done {
            done(Ok(()));
        }
    }

    /// Stops and drops this engine's speech engine (a Test voice ends, a phrase being made is
    /// dropped), so its files can be removed (S185); it is made again for the next phrase.
    /// Main thread.
    pub fn release(&self, engine: EngineId) {
        let (done, released) = {
            let mut state = lock(&self.inner.state);
            if !state.chosen.as_ref().is_some_and(|e| e.id() == engine) {
                return;
            }
            let done = state.testing.take();
            let released = state.chosen.take();
            state.chosen_error = None;
            (done, released)
        };
        if let Some(mut released) = released {
            released.stop();
        }
        if let Some(done) = done {
            done(Ok(()));
        }
    }

    pub fn is_testing(&self) -> bool {
        lock(&self.inner.state).testing.is_some()
    }

    /// Why the last phrase was spoken by a Windows voice ("<reason>; using a Windows voice"),
    /// for the panel's note line; cleared when the engine or voice changes.
    pub fn last_fallback(&self) -> Option<String> {
        lock(&self.inner.state).last_fallback.clone()
    }
}

impl Inner {
    /// The hooks of one engine: its Ready and its failures reach the main thread as jobs.
    fn hooks(&self, engine: EngineId) -> EngineHooks {
        let (me, main) = (self.me.clone(), Arc::clone(&self.main));
        let on_ready: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(inner) = me.upgrade() {
                main.post(Box::new(move || inner.engine_ready()));
            }
        });
        let (me, main) = (self.me.clone(), Arc::clone(&self.main));
        let on_failed: Arc<dyn Fn(Utterance, String) + Send + Sync> =
            Arc::new(move |utterance, reason| {
                if let Some(inner) = me.upgrade() {
                    main.post(Box::new(move || {
                        inner.engine_failed(engine, utterance, reason);
                    }));
                }
            });
        EngineHooks {
            on_ready,
            on_failed,
        }
    }

    fn prepare_engine(&self) {
        let mut state = lock(&self.state);
        if state.windows.is_none() {
            let factory = self.engines.factory(EngineId::Windows);
            let mut engine = match factory.create(self.hooks(EngineId::Windows)) {
                Ok(engine) => engine,
                Err(_) => Box::new(DeadEngine(EngineId::Windows)),
            };
            let wanted = state.windows_voice().to_owned();
            if !wanted.is_empty() && engine.voices().iter().any(|v| v.id == wanted) {
                engine.set_voice(&wanted);
            }
            let failed = engine.failed();
            state.windows = Some(engine);
            if failed {
                self.mark_unavailable(&mut state);
            }
        }
        self.prepare_chosen(&mut state);
        drop(state);
        self.speech_available();
    }

    /// Makes the chosen engine when it is not Windows and not made yet, on the saved voice
    /// or, when the engine does not offer it, the engine's default (S59, S186).
    fn prepare_chosen(&self, state: &mut State) {
        let engine = state.settings.engine;
        if state.chosen.as_ref().is_some_and(|e| e.id() == engine) {
            return;
        }
        if let Some(mut old) = state.chosen.take() {
            old.stop();
        }
        state.chosen_error = None;
        if engine == EngineId::Windows {
            return;
        }
        match self.engines.factory(engine).create(self.hooks(engine)) {
            Ok(mut made) => {
                Self::choose_voice(made.as_mut(), &state.settings.voice);
                state.chosen = Some(made);
            }
            Err(error) => state.chosen_error = Some(error),
        }
    }

    /// The saved voice, or the engine's default when it is "" or not offered.
    fn choose_voice(engine: &mut dyn SpeechEngine, voice: &str) {
        let default = default_voice(engine.id());
        if voice.is_empty() || !engine.set_voice(voice) {
            engine.set_voice(default);
        }
    }

    fn speech_available(&self) -> bool {
        let mut state = lock(&self.state);
        if state.unavailable.is_none() {
            if self.engines.factory(EngineId::Windows).engine_listed() {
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
        let done = {
            let mut state = lock(&self.state);
            state.queue.clear();
            let done = state.testing.take();
            if state.stop_all() {
                self.speak_next(&mut state, false);
            }
            done
        };
        if let Some(done) = done {
            done(Ok(()));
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
                if state.stop_all() {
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

    /// An engine's speech ended on its own: a Test voice is done, the next phrase goes.
    fn engine_ready(&self) {
        let done = {
            let mut state = lock(&self.state);
            let done = state.testing.take();
            self.speak_next(&mut state, false);
            done
        };
        if let Some(done) = done {
            done(Ok(()));
        }
    }

    /// The chosen engine could not make a phrase: a Windows voice says it (S189); a Test
    /// voice reports the reason instead (no fallback for the test, S188).
    fn engine_failed(&self, engine: EngineId, utterance: Utterance, reason: String) {
        let mut state = lock(&self.state);
        if let Some(done) = state.testing.take() {
            drop(state);
            done(Err(reason));
            return;
        }
        if engine == EngineId::Windows {
            return; // Windows is the fallback itself
        }
        self.fall_back(&mut state, engine, &reason, &utterance);
    }

    /// Says the phrase with the Windows engine and warns once per (engine, reason).
    fn fall_back(&self, state: &mut State, engine: EngineId, reason: &str, utterance: &Utterance) {
        if state.warned.insert((engine, reason.to_owned())) {
            (self.warn)(&format!(
                "{} cannot speak: {reason}; using a Windows voice.",
                engine.label()
            ));
        }
        state.last_fallback = Some(format!("{reason}; using a Windows voice"));
        if let Some(windows) = state.windows.as_mut().filter(|w| !w.failed()) {
            windows.say(utterance);
        }
    }

    /// `TTSManager._speak_next`: pops and speaks the next queued item with the current
    /// master Speed and Volume.
    fn speak_next(&self, state: &mut State, force: bool) {
        if state.queue.is_empty() || state.windows.is_none() {
            return;
        }
        if !force && !state.ready() {
            return;
        }
        let Some(request) = state.queue.pop_front() else {
            return;
        };
        let utterance = Utterance {
            prosody: Prosody::new(request.rate, request.volume, request.pitch, &state.settings),
            text: request.text,
        };
        let engine = state.settings.engine;
        if engine != EngineId::Windows && state.chosen.is_none() {
            self.prepare_chosen(state); // released for a Remove, or not made yet
        }
        if engine == EngineId::Windows {
            if let Some(windows) = state.windows.as_mut() {
                windows.say(&utterance);
            }
            return;
        }
        match state.chosen_can_speak() {
            Ok(()) => {
                if let Some(chosen) = state.chosen.as_mut() {
                    chosen.say(&utterance);
                }
            }
            Err(reason) => self.fall_back(state, engine, &reason, &utterance),
        }
    }

    /// Voice Settings changed, run on the main thread: the engine, its voice and the master
    /// apply from the next phrase.
    fn update_settings(&self, settings: VoiceSettings) {
        let mut state = lock(&self.state);
        let old_windows_voice = state.windows_voice().to_owned();
        let changed_voice =
            state.settings.engine != settings.engine || state.settings.voice != settings.voice;
        state.settings = settings;
        if changed_voice {
            state.last_fallback = None;
        }
        if state.windows.is_some() {
            if state
                .chosen
                .as_ref()
                .is_some_and(|e| e.id() == state.settings.engine)
            {
                if changed_voice {
                    let voice = state.settings.voice.clone();
                    if let Some(chosen) = state.chosen.as_mut() {
                        Self::choose_voice(chosen.as_mut(), &voice);
                    }
                }
            } else {
                self.prepare_chosen(&mut state);
            }
        }
        let windows_voice = state.windows_voice().to_owned();
        drop(state);
        if windows_voice != old_windows_voice {
            self.update_voice(&windows_voice);
        }
    }

    /// `TTSManager.update_voice`, run on the main thread: this Windows voice from now on, or
    /// the system's default when it is not installed.
    fn update_voice(&self, name: &str) {
        let mut state = lock(&self.state);
        let Some(engine) = state.windows.as_mut() else {
            return;
        };
        if engine.voices().iter().any(|voice| voice.id == name) && engine.set_voice(name) {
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
        state.windows = None;
        drop(state);
        self.prepare_engine();
        self.speak_next_now(false);
    }

    /// Test voice on the main thread (S188).
    fn test_now(&self) {
        self.prepare_engine();
        let mut state = lock(&self.state);
        if state.testing.is_none() {
            return; // stopped on the way
        }
        let utterance = Utterance {
            text: TEST_SAMPLE.to_owned(),
            prosody: Prosody::test(&state.settings),
        };
        let ready = if state.settings.engine == EngineId::Windows {
            match state.windows.as_ref() {
                Some(windows) if !windows.failed() => Ok(()),
                _ => Err("Windows speech is not available".to_owned()),
            }
        } else {
            if state.chosen.is_none() {
                self.prepare_chosen(&mut state);
            }
            state.chosen_can_speak()
        };
        if let Err(reason) = ready {
            let done = state.testing.take();
            drop(state);
            if let Some(done) = done {
                done(Err(reason));
            }
            return;
        }
        state.stop_all();
        let engine = if state.settings.engine == EngineId::Windows {
            state.windows.as_mut()
        } else {
            state.chosen.as_mut()
        };
        if let Some(engine) = engine {
            engine.say(&utterance);
        }
    }
}

impl SpeechService for SpeechHost {
    fn set_voice_settings(&mut self, settings: VoiceSettings) {
        self.apply_settings(settings);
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
