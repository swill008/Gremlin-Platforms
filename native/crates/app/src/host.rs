// SPDX-License-Identifier: GPL-3.0-only

//! The four host services in test mode: sound, speech, the OSC sender and the command
//! launcher (`core::output` traits). Nothing plays, speaks, sends or starts here: every
//! request is recorded in a [`HostRecorder`] (the PC is never touched).
//!
//! Python test mode fakes none of the four and so really plays, speaks and starts; the
//! recorder is the one deliberate difference. What is as in Python:
//! - sound is dropped while no Run is on (`AudioPlayer.enqueue`: `_is_ready`, 06 Q8);
//! - speech is dropped while no Run is on (`TTSManager.enqueue`: `_running`), is handed to the
//!   main thread (`threads.main_call`), and is dropped again there if the Run ended on the
//!   way (`_enqueue_now`);
//! - OSC goes only while a Run is on (`osc_output.send` answers False otherwise);
//! - a command is started whenever it is asked for (`QProcess.startDetached`, no Run check).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use std::time::Duration;

use gremlin_core::output::{
    CommandLauncher, HostRecorder, OscRequest, OscSender, PlaybackMode, SoundPlayer, SoundRequest,
    SpeechQueueMode, SpeechRequest, SpeechService,
};
use gremlin_core::sync::{lock, Event as Signal};

type Job = Box<dyn FnOnce() + Send>;

/// What the program's main thread is asked to do (Python `threads.main_call`): the loop in
/// `main` runs the jobs.
#[derive(Default)]
pub struct MainThread {
    jobs: Mutex<VecDeque<Job>>,
    wake: Signal,
}

impl MainThread {
    /// Queues `job` for the main thread and wakes it.
    pub fn post(&self, job: Job) {
        lock(&self.jobs).push_back(job);
        self.wake.set();
    }

    /// Runs the queued jobs, oldest first; how many ran. Main thread only.
    pub fn run_pending(&self) -> usize {
        self.wake.clear();
        let mut ran = 0;
        // One at a time, the lock not held while a job runs (a job may post).
        while let Some(job) = lock(&self.jobs).pop_front() {
            job();
            ran += 1;
        }
        ran
    }

    /// Waits (bounded) for a job to be posted.
    pub fn wait(&self, limit: Duration) {
        self.wake.wait_timeout(limit);
    }
}

/// The four services over one recorder; clones share everything.
#[derive(Clone)]
pub struct Host {
    recorder: HostRecorder,
    /// A Run is on (`AudioPlayer._is_ready`, `TTSManager._running`).
    run_on: Arc<AtomicBool>,
    main: Arc<MainThread>,
    /// The threads speech requests were recorded on.
    spoken_on: Arc<Mutex<Vec<ThreadId>>>,
}

impl Host {
    pub fn new(main: Arc<MainThread>) -> Self {
        Self {
            recorder: HostRecorder::new(),
            run_on: Arc::new(AtomicBool::new(false)),
            main,
            spoken_on: Arc::default(),
        }
    }

    /// A Run starts (true) or has ended (false): `AudioPlayer` and `TTSManager` start/stop.
    pub fn set_run(&self, on: bool) {
        self.run_on.store(on, Ordering::SeqCst);
    }

    /// Every request that was taken, oldest first.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn recorder(&self) -> &HostRecorder {
        &self.recorder
    }

    /// The threads speech was recorded on, oldest first.
    #[cfg_attr(not(test), allow(dead_code, reason = "read by the tests"))]
    pub fn speech_threads(&self) -> Vec<ThreadId> {
        lock(&self.spoken_on).clone()
    }

    fn running(&self) -> bool {
        self.run_on.load(Ordering::SeqCst)
    }
}

impl SoundPlayer for Host {
    fn set_playback_mode(&mut self, mode: PlaybackMode) {
        self.recorder.set_playback_mode(mode);
    }

    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        if !self.running() {
            return Ok(());
        }
        self.recorder.play(request)
    }
}

impl SpeechService for Host {
    fn set_voice(&mut self, name: &str) {
        self.recorder.set_voice(name);
    }

    fn speak(&mut self, request: SpeechRequest, mode: SpeechQueueMode) {
        if !self.running() {
            return;
        }
        let host = self.clone();
        self.main.post(Box::new(move || {
            // Stopped while it was on its way (`_enqueue_now`).
            if !host.running() {
                return;
            }
            lock(&host.spoken_on).push(std::thread::current().id());
            host.recorder.clone().speak(request, mode);
        }));
    }
}

impl OscSender for Host {
    /// `osc_output.refusal`: the one refusal test mode has.
    fn refusal(&self) -> Option<String> {
        (!self.running()).then(|| "the profile isn't running".to_owned())
    }

    fn send(&mut self, request: OscRequest) -> bool {
        if !self.running() {
            return false;
        }
        self.recorder.send(request)
    }
}

impl CommandLauncher for Host {
    fn start_detached(&mut self, executable: &str, arguments: &[String]) -> bool {
        self.recorder.start_detached(executable, arguments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::output::HostCall;

    fn host() -> (Host, Arc<MainThread>) {
        let main = Arc::new(MainThread::default());
        (Host::new(Arc::clone(&main)), main)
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
        let (mut host, main) = host();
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
            host.recorder().calls(),
            vec![HostCall::Command("tool.exe".into(), vec!["x".into()])],
            "Python's command launcher has no Run check"
        );
        host.set_run(true);
        host.recorder().take();
        assert_eq!(host.play(sound.clone()), Ok(()));
        assert!(host.send(osc()));
        assert_eq!(
            host.recorder().take(),
            vec![
                HostCall::Sound(sound, PlaybackMode::Sequential),
                HostCall::Osc(osc())
            ]
        );
    }

    #[test]
    fn speech_is_recorded_on_the_main_thread_and_dropped_if_the_run_ended_on_the_way() {
        let (host, main) = host();
        host.set_run(true);
        let mut asker = host.clone();
        let from = std::thread::spawn(move || {
            asker.speak(speech("one"), SpeechQueueMode::QueueFront);
            asker.speak(speech("two"), SpeechQueueMode::Interrupt);
            std::thread::current().id()
        })
        .join()
        .unwrap();
        assert!(
            host.recorder().calls().is_empty(),
            "not on the asking thread"
        );
        // Stop before the main thread looked: "two" and "one" are both dropped.
        host.set_run(false);
        assert_eq!(main.run_pending(), 2);
        assert!(host.recorder().calls().is_empty());
        host.set_run(true);
        let mut again = host.clone();
        again.speak(speech("three"), SpeechQueueMode::QueueBack);
        assert_eq!(main.run_pending(), 1);
        assert_eq!(
            host.recorder().calls(),
            vec![HostCall::Speech(
                speech("three"),
                SpeechQueueMode::QueueBack
            )]
        );
        assert_eq!(host.speech_threads(), vec![std::thread::current().id()]);
        assert_ne!(from, std::thread::current().id());
    }
}
