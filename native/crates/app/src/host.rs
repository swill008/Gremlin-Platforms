// SPDX-License-Identifier: GPL-3.0-only

//! The four host services (`core::output` traits) the actions call: sound, speech, the OSC
//! sender and the command launcher, over the program's [`Hosts`] (`runtime/hosts.rs`): the
//! real ones in normal mode, recording ones in test mode (nothing plays, speaks, sends or
//! starts; the old program's test mode faked none of the four and so really played, spoke and started:
//! the recorder is the one deliberate difference, 13 D-13-TEST-MODE-RECORDS).
//!
//! The Run rules, whichever hosts are installed:
//! - sound is dropped while no Run is on (the audio player's enqueue, 06 Q8);
//! - speech follows `TTSManager` (the speech host's own rules: dropped while stopped, handed
//!   to the main thread, dropped there if the Run ended on the way);
//! - OSC goes only while a Run is on (`osc_output.send` answers False otherwise);
//! - a command is started whenever it is asked for (`QProcess.startDetached`, no Run check);
//! - a Run's start starts the player, then speech (`code_runner._start`); its end stops the
//!   player, then speech (Stop's NEUTRAL stage).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::config::Config;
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
    /// The modules folder: a kept sound is in its device's folder in it (03 S152).
    modules: Option<Arc<std::path::PathBuf>>,
}

impl Host {
    pub(crate) fn new(hosts: Hosts) -> Self {
        Self {
            hosts,
            run_on: Arc::new(AtomicBool::new(false)),
            modules: None,
        }
    }

    /// The host finds the kept sounds of the devices in this modules folder.
    pub(crate) fn with_modules(mut self, folder: std::path::PathBuf) -> Self {
        self.modules = Some(Arc::new(folder));
        self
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

    /// `AudioPlayer.refresh`: the player reads the saved playback mode again. Nothing else
    /// changes: sounds already playing go on, and the next sound uses the new mode.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the main window (feature qt)")
    )]
    pub(crate) fn refresh_audio(&self, config: &Config) {
        (self.hosts.sound)()
            .set_playback_mode(crate::runtime::hosts::playback_mode_setting(config));
    }

    /// Quit (shutdown step S8): the speech engine is released. Main thread.
    pub(crate) fn close_speech(&self) {
        self.hosts.speech_run.close();
    }

    /// Voice Settings' engines and files (Options > Voice Settings); None in test mode.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the Options window (feature qt)")
    )]
    pub(crate) fn voice_parts(&self) -> Option<crate::runtime::hosts::VoiceParts> {
        self.hosts.voice.clone()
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

    fn resolve(&self, path: &str) -> Option<std::path::PathBuf> {
        match &self.modules {
            Some(folder) => gremlin_core::device_sounds::resolve(path, folder),
            None => gremlin_core::device_sounds::sound_file(path, &|_| None),
        }
    }

    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        if !self.running() {
            return Ok(());
        }
        (self.hosts.sound)().play(request)
    }
}

impl SpeechService for Host {
    fn set_voice_settings(&mut self, settings: gremlin_core::voice::VoiceSettings) {
        (self.hosts.speech)().set_voice_settings(settings);
    }

    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        (self.hosts.speech)().speak(request, mode);
    }
}

impl OscSender for Host {
    /// `osc_output.refusal`: no Run is the refusal every program has; else the sender's.
    fn refusal(&self) -> Option<String> {
        if !self.running() {
            return Some(gremlin_os_win::osc_net::NOT_RUNNING_REFUSAL.to_owned());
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
            "the command launcher has no Run check"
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

    // ---- the playback mode's refresh (`AudioPlayer.refresh`) ----

    fn mode_config(tag: &str, mode: &str) -> Config {
        use gremlin_core::clock::VirtualClock;
        let dir = std::env::temp_dir().join(format!("gremlin-host-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = Config::open(
            dir.join("configuration.json"),
            Arc::new(VirtualClock::starting_now()),
        );
        let here = dir.display().to_string();
        gremlin_core::settings_registry::register_with(&config, &here, &here).unwrap();
        set_mode(&config, mode);
        config
    }

    fn set_mode(config: &Config, mode: &str) {
        config
            .set(
                "action",
                "play-sound",
                "playback-mode",
                gremlin_core::config::Value::Text(mode.into()),
            )
            .unwrap();
    }

    /// Test mode's recording host: a changed setting is read by the refresh, and the next
    /// sound is recorded under the new mode (no device is involved).
    #[test]
    fn a_refresh_gives_the_next_sound_the_saved_mode() {
        let (host, _, recorder, _) = host();
        host.set_run(true);
        let config = mode_config("refresh-rec", "Sequential");
        let sound = SoundRequest {
            file: "a.wav".into(),
            volume: 50,
        };
        let mut player = host.clone();
        player.play(sound.clone()).unwrap();
        set_mode(&config, "Interrupt");
        host.refresh_audio(&config);
        player.play(sound.clone()).unwrap();
        assert_eq!(
            recorder.take(),
            vec![
                HostCall::Sound(sound.clone(), PlaybackMode::Sequential),
                HostCall::Sound(sound, PlaybackMode::Interrupt)
            ]
        );
    }

    /// The real player (over a fake device): the sound playing is not stopped by the refresh,
    /// and the next one, now in Interrupt, cancels it.
    #[test]
    fn the_real_player_takes_the_new_mode_for_the_next_sound() {
        use gremlin_os_win::sound::{Sample, SoundBackend, SoundHost};
        use std::sync::atomic::AtomicUsize;
        use std::time::Duration;

        #[derive(Default)]
        struct Fake {
            cancelled: AtomicBool,
        }
        impl Sample for Fake {
            fn start(&self) -> Result<(), String> {
                Ok(())
            }
            fn cancel(&self) {
                self.cancelled.store(true, Ordering::SeqCst);
            }
            fn is_done(&self) -> bool {
                self.cancelled.load(Ordering::SeqCst)
            }
            fn wait_done(&self, timeout: Duration) -> bool {
                gremlin_core::sync::Event::new()
                    .wait_timeout(timeout.min(Duration::from_millis(5)));
                self.is_done()
            }
            fn close(&self) {}
        }
        #[derive(Default)]
        struct Backend {
            opened: AtomicUsize,
            samples: std::sync::Mutex<Vec<Arc<Fake>>>,
        }
        impl SoundBackend for Backend {
            fn open(&self, _file: &str, _volume: i32) -> Result<Arc<dyn Sample>, String> {
                let sample = Arc::new(Fake::default());
                self.opened.fetch_add(1, Ordering::SeqCst);
                lock(&self.samples).push(Arc::clone(&sample));
                Ok(sample)
            }
        }
        fn until(what: &str, mut done: impl FnMut() -> bool) {
            // At most about 5 s of 5 ms waits.
            for _ in 0..1000 {
                if done() {
                    return;
                }
                gremlin_core::sync::Event::new().wait_timeout(Duration::from_millis(5));
            }
            panic!("timed out: {what}");
        }

        let backend = Arc::new(Backend::default());
        let sound = SoundHost::with_backend(
            Arc::clone(&backend) as Arc<dyn SoundBackend>,
            PlaybackMode::Overlap,
        );
        let (recording, ..) = host();
        let mut hosts = recording.hosts.clone();
        let (made, run) = (sound.clone(), sound);
        hosts.sound = Arc::new(move || Box::new(made.clone()) as Box<dyn SoundPlayer>);
        hosts.sound_run = Arc::new(run);
        let mut host = Host::new(hosts);
        host.set_run(true);
        let sound_a = SoundRequest {
            file: "a.wav".into(),
            volume: 50,
        };
        host.play(sound_a.clone()).unwrap();
        until("the first sound opened", || {
            backend.opened.load(Ordering::SeqCst) == 1
        });
        let config = mode_config("refresh-real", "Interrupt");
        host.refresh_audio(&config);
        let first = Arc::clone(&lock(&backend.samples)[0]);
        assert!(
            !first.cancelled.load(Ordering::SeqCst),
            "a refresh does not stop the sound playing"
        );
        host.play(sound_a).unwrap();
        until("the second sound opened", || {
            backend.opened.load(Ordering::SeqCst) == 2
        });
        until("the first sound was interrupted", || {
            first.cancelled.load(Ordering::SeqCst)
        });
        host.set_run(false);
    }
}
