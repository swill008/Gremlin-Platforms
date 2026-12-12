// SPDX-License-Identifier: GPL-3.0-only

//! The host services the actions reach (RUST-HOST-TRAITS): sound (Python
//! `gremlin/audio_player.py` `AudioPlayer`), text to speech (`gremlin/tts.py`
//! `TTSManager`), the program launcher (`QProcess.startDetached`) and the OSC sender
//! (`gremlin/osc_output.py`).
//!
//! The services are `core::output`'s traits (`SoundPlayer`, `SpeechService`,
//! `CommandLauncher`, `OscSender`). Each is made per call from a cheap handle ([`Make`]: the
//! real hosts are `Arc` clones, `os_win::{sound, speech, launcher}`, J1-C2), so no lock is
//! held while a host works. Their Run and quit calls are [`RunLifecycle`] and
//! [`SpeechLifecycle`]: `AudioPlayer.start` then `TTSManager.start` at each Run's start
//! (`code_runner._start`), sound then speech at its Stop (the NEUTRAL stage), and the
//! speech engine's `close` at quit (S8).
//!
//! `app::host::Host` keeps the rules of the Run every program has (sound and OSC are dropped
//! while no Run is on; a command has no Run check). Speech's rules are `TTSManager`'s and so
//! the speech host's own (dropped while stopped, handed to the main thread, dropped there if
//! the Run ended on the way). Test mode installs [`Hosts::recording`]: every request is
//! recorded and nothing plays, speaks, starts or is sent.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use gremlin_core::config::{Config, Value as ConfigValue};
use gremlin_core::notices::MainThread;
use gremlin_core::output::{
    CommandLauncher, HostRecorder, OscSender, PlaybackMode, SoundPlayer, SpeechQueueMode,
    SpeechRequest, SpeechService,
};
use gremlin_core::sync::lock;
use gremlin_os_win::launcher::Launcher;
use gremlin_os_win::sound::SoundHost;
use gremlin_os_win::speech::SpeechHost;

/// Makes a service handle for one call.
pub(crate) type Make<T> = Arc<dyn Fn() -> Box<T> + Send + Sync>;

/// A host's Run calls (`AudioPlayer.start` / `stop`, `TTSManager.start` / `stop`).
pub(crate) trait RunLifecycle: Send + Sync {
    /// A Run starts: requests are taken.
    fn start(&self);
    /// The Run ended: what plays or speaks stops, the queue empties, requests are dropped.
    fn stop(&self);
}

/// Text to speech's calls besides the Run's.
pub(crate) trait SpeechLifecycle: RunLifecycle {
    /// Quit (S8, `TTSManager.close`): the engine is released (to-do 81). Main thread.
    fn close(&self);
}

/// The services one program uses.
#[derive(Clone)]
pub(crate) struct Hosts {
    pub sound: Make<dyn SoundPlayer>,
    pub sound_run: Arc<dyn RunLifecycle>,
    pub speech: Make<dyn SpeechService>,
    pub speech_run: Arc<dyn SpeechLifecycle>,
    pub launcher: Make<dyn CommandLauncher>,
    pub osc: Make<dyn OscSender>,
}

/// The threads test mode's speech was spoken on.
pub(crate) type SpokenOn = Arc<Mutex<Vec<ThreadId>>>;

impl Hosts {
    /// Test mode (13 S32): every request is recorded in `recorder`; nothing plays, speaks,
    /// starts or is sent. Speech keeps `TTSManager`'s rules over `main`.
    pub(crate) fn recording(
        recorder: &HostRecorder,
        main: Arc<dyn MainThread>,
    ) -> (Self, SpokenOn) {
        let speech = RecordingSpeech {
            recorder: recorder.clone(),
            running: Arc::new(AtomicBool::new(false)),
            main,
            spoken_on: Arc::default(),
        };
        let spoken_on = Arc::clone(&speech.spoken_on);
        let (r1, r2, r3, s) = (
            recorder.clone(),
            recorder.clone(),
            recorder.clone(),
            speech.clone(),
        );
        let hosts = Self {
            sound: Arc::new(move || Box::new(r1.clone()) as Box<dyn SoundPlayer>),
            sound_run: Arc::new(NoLifecycle),
            speech: Arc::new(move || Box::new(s.clone()) as Box<dyn SpeechService>),
            speech_run: Arc::new(speech),
            launcher: Arc::new(move || Box::new(r2.clone()) as Box<dyn CommandLauncher>),
            osc: Arc::new(move || Box::new(r3.clone()) as Box<dyn OscSender>),
        };
        (hosts, spoken_on)
    }
}

/// Test mode's player has nothing to start or stop.
struct NoLifecycle;

impl RunLifecycle for NoLifecycle {
    fn start(&self) {}
    fn stop(&self) {}
}

/// `TTSManager`'s rules over the recorder.
#[derive(Clone)]
struct RecordingSpeech {
    recorder: HostRecorder,
    /// `TTSManager._running`.
    running: Arc<AtomicBool>,
    main: Arc<dyn MainThread>,
    spoken_on: SpokenOn,
}

impl SpeechService for RecordingSpeech {
    fn set_voice(&mut self, name: &str) {
        self.recorder.set_voice(name);
    }

    /// `enqueue`: dropped while stopped, else handed to the main thread (`threads.main_call`)
    /// and dropped there if the Run ended on the way (`_enqueue_now`).
    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        if !self.running.load(Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        self.main.post(Box::new(move || {
            if !me.running.load(Ordering::SeqCst) {
                return;
            }
            lock(&me.spoken_on).push(std::thread::current().id());
            me.recorder.clone().speak(request, mode);
        }));
    }
}

impl RunLifecycle for RecordingSpeech {
    fn start(&self) {
        self.running.store(true, Ordering::SeqCst);
    }

    fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }
}

impl SpeechLifecycle for RecordingSpeech {
    fn close(&self) {
        self.stop();
    }
}

impl RunLifecycle for SoundHost {
    fn start(&self) {
        SoundHost::start(self);
    }

    fn stop(&self) {
        SoundHost::stop(self);
    }
}

impl RunLifecycle for SpeechHost {
    fn start(&self) {
        SpeechHost::start(self);
    }

    fn stop(&self) {
        SpeechHost::stop(self);
    }
}

impl SpeechLifecycle for SpeechHost {
    fn close(&self) {
        SpeechHost::close(self);
    }
}

/// The program's main thread as the speech host's (its own one-method trait).
struct SpeechMain(Arc<dyn MainThread>);

impl gremlin_os_win::speech::MainThread for SpeechMain {
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        self.0.post(job);
    }
}

/// A text setting, "" when missing or not text (Python `Configuration().value`).
fn text_setting(config: &Config, section: &str, group: &str, name: &str) -> String {
    match config.value(section, group, name) {
        Ok(ConfigValue::Text(text)) => text,
        _ => String::new(),
    }
}

impl Hosts {
    /// Normal mode (J1-C2's hosts): sound on the default audio device in the saved playback
    /// mode (`AudioPlayer`), speech in the saved voice (`TTSManager`), the program launcher.
    /// The OSC sender stays the recording one until OSC output is wired (TMP-82).
    pub(crate) fn real(
        config: &Config,
        main: Arc<dyn MainThread>,
        recorder: &HostRecorder,
    ) -> Self {
        let mode = PlaybackMode::from_name(&text_setting(
            config,
            "action",
            "play-sound",
            "playback-mode",
        ))
        .unwrap_or_default();
        let sound = SoundHost::new(mode);
        let voice = text_setting(config, "action", "text-to-speech", "voice");
        let speech = SpeechHost::new(Arc::new(SpeechMain(main)), &voice);
        let (s, v, r) = (sound.clone(), speech.clone(), recorder.clone());
        Self {
            sound: Arc::new(move || Box::new(s.clone()) as Box<dyn SoundPlayer>),
            sound_run: Arc::new(sound),
            speech: Arc::new(move || Box::new(v.clone()) as Box<dyn SpeechService>),
            speech_run: Arc::new(speech),
            launcher: Arc::new(|| Box::new(Launcher::new()) as Box<dyn CommandLauncher>),
            // TEMP (TMP-82): removed at J3 (OSC output through the OSC manager's sender)
            osc: Arc::new(move || Box::new(r.clone()) as Box<dyn OscSender>),
        }
    }
}
