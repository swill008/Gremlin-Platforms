// SPDX-License-Identifier: GPL-3.0-only

//! The four host services (`core::output` traits) the actions call: sound, speech, the OSC
//! sender and the command launcher, over the program's [`Hosts`] (`runtime/hosts.rs`): the
//! real ones in normal mode, recording ones in test mode (nothing plays, speaks, sends or
//! starts; Python test mode fakes none of the four and so really plays, speaks and starts:
//! the recorder is the one deliberate difference, 13 D-13-TEST-MODE-RECORDS).
//!
//! The Run rules, as in Python, whichever hosts are installed:
//! - sound is dropped while no Run is on (`AudioPlayer.enqueue`: `_is_ready`, 06 Q8);
//! - speech follows `TTSManager` (the speech host's own rules: dropped while stopped, handed
//!   to the main thread, dropped there if the Run ended on the way);
//! - OSC goes only while a Run is on (`osc_output.send` answers False otherwise);
//! - a command is started whenever it is asked for (`QProcess.startDetached`, no Run check);
//! - a Run's start starts the player, then speech (`code_runner._start`); its end stops the
//!   player, then speech (Stop's NEUTRAL stage).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::output::{
    CommandLauncher, OscRequest, OscSender, PlaybackMode, SoundPlayer, SoundRequest,
    SpeechQueueMode, SpeechRequest, SpeechService,
};

use crate::runtime::hosts::Hosts;

/// The four services over the program's hosts; clones share everything.
#[derive(Clone)]
pub struct Host {
    hosts: Hosts,
    /// A Run is on (`AudioPlayer._is_ready`, `osc_output`'s Run check).
    run_on: Arc<AtomicBool>,
}

impl Host {
    pub(crate) fn new(hosts: Hosts) -> Self {
        Self {
            hosts,
            run_on: Arc::new(AtomicBool::new(false)),
        }
    }

    /// A Run starts (true) or has ended (false): `AudioPlayer` and `TTSManager` start/stop.
    pub fn set_run(&self, on: bool) {
        let was = self.run_on.swap(on, Ordering::SeqCst);
        if on && !was {
            self.hosts.sound_run.start();
            self.hosts.speech_run.start();
            self.hosts.osc_run.start();
        } else if was && !on {
            self.hosts.sound_run.stop();
            self.hosts.speech_run.stop();
            self.hosts.osc_run.stop();
        }
    }

    /// Quit (shutdown step S8): the speech engine is released. Main thread.
    pub(crate) fn close_speech(&self) {
        self.hosts.speech_run.close();
    }

    /// The speech engine's voices (Options > Text to Speech); main thread.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Options window (feature qt)")
    )]
    pub(crate) fn voice_names(&self) -> Vec<String> {
        self.hosts.voices.names()
    }

    /// Whether Windows speech can be used (`TTSManager.speech_available`): the speech host's
    /// answer, cached by it after the first ask.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the action editors (feature qt)")
    )]
    pub(crate) fn speech_available(&self) -> bool {
        self.hosts.availability.available()
    }

    fn running(&self) -> bool {
        self.run_on.load(Ordering::SeqCst)
    }
}

impl SoundPlayer for Host {
    fn set_playback_mode(&mut self, mode: PlaybackMode) {
        (self.hosts.sound)().set_playback_mode(mode);
    }

    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        if !self.running() {
            return Ok(());
        }
        (self.hosts.sound)().play(request)
    }
}

impl SpeechService for Host {
    fn set_voice(&mut self, name: &str) {
        (self.hosts.speech)().set_voice(name);
    }

    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        (self.hosts.speech)().speak(request, mode);
    }
}

impl OscSender for Host {
    /// `osc_output.refusal`: no Run is the refusal every program has; else the sender's.
    fn refusal(&self) -> Option<String> {
        if !self.running() {
            return Some("the profile isn't running".to_owned());
        }
        (self.hosts.osc)().refusal()
    }

    fn send(&mut self, request: OscRequest) -> bool {
        if !self.running() {
            return false;
        }
        (self.hosts.osc)().send(request)
    }
}

impl CommandLauncher for Host {
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool {
        (self.hosts.launcher)().start_detached(executable, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::hosts::SpokenOn;
    use crate::runtime::main_jobs::MainJobs;
    use gremlin_core::notices::MainThread;
    use gremlin_core::output::{HostCall, HostRecorder};
    use gremlin_core::sync::lock;

    fn host() -> (Host, Arc<MainJobs>, HostRecorder, SpokenOn) {
        let main = Arc::new(MainJobs::default());
        let recorder = HostRecorder::new();
        let (hosts, spoken_on) =
            Hosts::recording(&recorder, Arc::clone(&main) as Arc<dyn MainThread>);
        (Host::new(hosts), main, recorder, spoken_on)
    }

    fn speech(text: &str) -> SpeechRequest {
        SpeechRequest {
            text: text.into(),
            rate: 0.0,
            volume: 1.0,
            pitch: 0.0,
        }
    }

    fn osc() -> OscRequest {
        OscRequest {
            target: "reply".into(),
            address: "/a".into(),
            args: vec![],
            source: String::new(),
        }
    }

    #[test]
    fn sound_osc_and_speech_are_dropped_with_no_run_but_a_command_is_not() {
        let (mut host, main, recorder, _) = host();
        let sound = SoundRequest {
            file: "a.wav".into(),
            volume: 50,
        };
        assert_eq!(host.play(sound.clone()), Ok(()));
        host.speak(speech("hi"), SpeechQueueMode::QueueBack);
        assert!(!host.send(osc()), "no Run: the message did not go");
        assert_eq!(main.run_pending(), 0, "speech was not even handed on");
        assert!(host.start_detached("tool.exe", &["x".into()]));
        assert_eq!(
            recorder.calls(),
            vec![HostCall::Command("tool.exe".into(), vec!["x".into()])],
            "Python's command launcher has no Run check"
        );
        host.set_run(true);
        recorder.take();
        assert_eq!(host.play(sound.clone()), Ok(()));
        assert!(host.send(osc()));
        assert_eq!(
            recorder.take(),
            vec![
                HostCall::Sound(sound, PlaybackMode::Sequential),
                HostCall::Osc(osc())
            ]
        );
    }

    #[test]
    fn speech_is_recorded_on_the_main_thread_and_dropped_if_the_run_ended_on_the_way() {
        let (host, main, recorder, spoken_on) = host();
        host.set_run(true);
        let mut asker = host.clone();
        let from = std::thread::spawn(move || {
            asker.speak(speech("one"), SpeechQueueMode::QueueFront);
            asker.speak(speech("two"), SpeechQueueMode::Interrupt);
            std::thread::current().id()
        })
        .join()
        .unwrap();
        assert!(recorder.calls().is_empty(), "not on the asking thread");
        // Stop before the main thread looked: "two" and "one" are both dropped.
        host.set_run(false);
        assert_eq!(main.run_pending(), 2);
        assert!(recorder.calls().is_empty());
        host.set_run(true);
        let mut again = host.clone();
        again.speak(speech("three"), SpeechQueueMode::QueueBack);
        assert_eq!(main.run_pending(), 1);
        assert_eq!(
            recorder.calls(),
            vec![HostCall::Speech(
                speech("three"),
                SpeechQueueMode::QueueBack
            )]
        );
        assert_eq!(*lock(&spoken_on), vec![std::thread::current().id()]);
        assert_ne!(from, std::thread::current().id());
    }
}
