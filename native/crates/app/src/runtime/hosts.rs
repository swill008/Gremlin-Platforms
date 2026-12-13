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
//! Voice Settings (09 S181-S193): normal mode's speech host speaks with the engine chosen
//! there ([`ProgramEngines`]: Windows, Piper, Kokoro, Microsoft online), its voice files kept
//! by one [`VoiceDownloads`] under `<data folder>\voices`; [`VoiceParts`] is what the Options
//! panel (`options_host::ProgramVoice`) asks them. Test mode has none (nothing speaks).
//!
//! `app::host::Host` keeps the rules of the Run every program has (sound and OSC are dropped
//! while no Run is on; a command has no Run check). Speech's rules are `TTSManager`'s and so
//! the speech host's own (dropped while stopped, handed to the main thread, dropped there if
//! the Run ended on the way). Test mode installs [`Hosts::recording`]: every request is
//! recorded and nothing plays, speaks, starts or is sent.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use gremlin_core::config::{Config, Value as ConfigValue};
use gremlin_core::notices::MainThread;
use gremlin_core::output::{
    CommandLauncher, HostRecorder, OscRequest, OscSender, PlaybackMode, SoundPlayer,
    SpeechQueueMode, SpeechRequest, SpeechService,
};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_core::voice::{EngineId, VoiceSettings};
use gremlin_os_win::http::HttpClient;
use gremlin_os_win::launcher::Launcher;
use gremlin_os_win::osc_net::{trace_settings_read, OscRoutes, OscShared, UdpOscSender};
use gremlin_os_win::sound::SoundHost;
use gremlin_os_win::speech::edge::EdgeFactory;
use gremlin_os_win::speech::kokoro::KokoroVoices;
use gremlin_os_win::speech::neural::NeuralFactory;
use gremlin_os_win::speech::piper::PiperVoices;
use gremlin_os_win::speech::winrt::WinrtFactory;
use gremlin_os_win::speech::{EngineFactory, EngineSet, SpeechHost};
use gremlin_os_win::voice_downloads::VoiceDownloads;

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

/// Every engine's factory in normal mode (Voice Settings, S182).
pub(crate) struct ProgramEngines {
    windows: Arc<WinrtFactory>,
    piper: Arc<NeuralFactory>,
    kokoro: Arc<NeuralFactory>,
    edge: Arc<EdgeFactory>,
}

impl EngineSet for ProgramEngines {
    fn factory(&self, engine: EngineId) -> Arc<dyn EngineFactory> {
        match engine {
            EngineId::Windows => Arc::clone(&self.windows) as Arc<dyn EngineFactory>,
            EngineId::Piper => Arc::clone(&self.piper) as Arc<dyn EngineFactory>,
            EngineId::Kokoro => Arc::clone(&self.kokoro) as Arc<dyn EngineFactory>,
            EngineId::Edge => Arc::clone(&self.edge) as Arc<dyn EngineFactory>,
        }
    }
}

/// What the Options panel's Voice Settings use in normal mode: the speech host (voices,
/// Test voice, settings), Microsoft online's factory (its confirm and voice list) and the
/// voice files' owner (downloads, Remove).
#[derive(Clone)]
pub(crate) struct VoiceParts {
    pub speech: SpeechHost,
    pub edge: Arc<EdgeFactory>,
    pub downloads: Arc<VoiceDownloads>,
}

/// Voice Settings as saved (the `voice/general/*` settings, contract section 4); a missing
/// or unreadable value is its default.
pub(crate) fn voice_settings(config: &dyn ConfigOwner) -> VoiceSettings {
    let value = |name: &str| config.value("voice", "general", name).ok();
    let defaults = VoiceSettings::default();
    let text = |name: &str| match value(name) {
        Some(ConfigValue::Text(text)) => text,
        _ => String::new(),
    };
    let speed = match value("speed") {
        Some(ConfigValue::Float(f)) => f,
        Some(ConfigValue::Int(i)) => i as f64,
        _ => defaults.speed,
    };
    let volume = match value("volume") {
        Some(ConfigValue::Int(i)) => i,
        _ => i64::from(defaults.volume_percent),
    };
    let confirmed = matches!(value("online-confirmed"), Some(ConfigValue::Bool(true)));
    let engine = match text("engine") {
        e if e.is_empty() => defaults.engine.key().to_owned(),
        e => e,
    };
    VoiceSettings::from_stored(&engine, &text("voice"), speed, volume, confirmed)
}

/// The one answer to "can Windows speech be used" (`TTSManager.speech_available`).
pub(crate) trait SpeechAvailability: Send + Sync {
    fn available(&self) -> bool;
}

impl SpeechAvailability for SpeechHost {
    fn available(&self) -> bool {
        self.speech_available()
    }
}

/// Test mode's answer: fixed, so nothing asks Windows' speech engine (D-13).
pub(crate) struct FakeAvailability(pub bool);

impl SpeechAvailability for FakeAvailability {
    fn available(&self) -> bool {
        self.0
    }
}

#[derive(Clone)]
pub(crate) struct Hosts {
    pub sound: Make<dyn SoundPlayer>,
    pub sound_run: Arc<dyn RunLifecycle>,
    pub speech: Make<dyn SpeechService>,
    pub speech_run: Arc<dyn SpeechLifecycle>,
    /// Voice Settings' engines and files (Options > Voice Settings); None in test mode.
    pub voice: Option<VoiceParts>,
    /// Whether speech can be used (Text to Speech's editor warning).
    pub availability: Arc<dyn SpeechAvailability>,
    pub launcher: Make<dyn CommandLauncher>,
    pub osc: Make<dyn OscSender>,
    /// OSC output's Run calls (`osc_output`: sends while a profile runs, sockets closed at
    /// Stop); nothing in test mode.
    pub osc_run: Arc<dyn RunLifecycle>,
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
            voice: None,
            availability: Arc::new(FakeAvailability(true)),
            launcher: Arc::new(move || Box::new(r2.clone()) as Box<dyn CommandLauncher>),
            osc: Arc::new(move || Box::new(r3.clone()) as Box<dyn OscSender>),
            osc_run: Arc::new(NoLifecycle),
        };
        (hosts, spoken_on)
    }

    /// Test mode's OSC output with loopback OSC (13 S55): while `loopback` answers true, Send
    /// OSC and Feedback go out for real through `live` where OSC's file says (and are recorded
    /// too); otherwise they are only recorded (13 S32). `live`'s Run calls run either way.
    pub(crate) fn with_test_osc(
        mut self,
        recorder: &HostRecorder,
        live: &LiveOsc,
        loopback: LoopbackOn,
    ) -> Self {
        let osc = TestModeOsc {
            recorder: recorder.clone(),
            live: live.clone(),
            loopback,
            used_live: false,
        };
        self.osc = Arc::new(move || Box::new(osc.clone()) as Box<dyn OscSender>);
        live.loopback_only.store(true, Ordering::SeqCst);
        self.osc_run = Arc::new(live.clone());
        self
    }
}

/// Whether loopback OSC is on now (`OscManager::loopback_on`).
pub(crate) type LoopbackOn = Arc<dyn Fn() -> bool + Send + Sync>;

/// Test mode's OSC sender (see [`Hosts::with_test_osc`]).
#[derive(Clone)]
struct TestModeOsc {
    recorder: HostRecorder,
    live: LiveOsc,
    loopback: LoopbackOn,
    /// This send went to `live` (its refusal is the one to report).
    used_live: bool,
}

impl OscSender for TestModeOsc {
    fn send(&mut self, request: OscRequest) -> bool {
        self.used_live = (self.loopback)();
        if !self.used_live {
            return OscSender::send(&mut self.recorder, request);
        }
        let sent = OscSender::send(&mut self.live, request.clone());
        if sent {
            OscSender::send(&mut self.recorder, request);
        }
        sent
    }

    fn refusal(&self) -> Option<String> {
        if self.used_live {
            self.live.refusal()
        } else {
            OscSender::refusal(&self.recorder)
        }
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
    fn set_voice_settings(&mut self, settings: VoiceSettings) {
        self.recorder.set_voice_settings(settings);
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

/// The saved playback mode (`AudioPlayer.__init__` and `refresh` read it the same way).
pub(crate) fn playback_mode_setting(config: &Config) -> PlaybackMode {
    PlaybackMode::from_name(&text_setting(
        config,
        "action",
        "play-sound",
        "playback-mode",
    ))
    .unwrap_or_default()
}

impl Hosts {
    /// Normal mode (J1-C2's hosts): sound on the default audio device in the saved playback
    /// mode (`AudioPlayer`), speech with the saved Voice Settings (`TTSManager` and the
    /// engines of S182, voice files under `<data_folder>\voices`), the program launcher.
    /// OSC output is [`LiveOsc`], which sends once the OSC manager's shared state is attached.
    pub(crate) fn real(
        config: &Config,
        main: Arc<dyn MainThread>,
        osc: &LiveOsc,
        data_folder: &Path,
    ) -> Self {
        let sound = SoundHost::new(playback_mode_setting(config));
        let settings = voice_settings(config);
        let offline = std::env::var_os("GREMLIN_OFFLINE").is_some_and(|v| !v.is_empty());
        let downloads =
            VoiceDownloads::new(data_folder.join("voices"), HttpClient::system(offline));
        let edge = EdgeFactory::new(HttpClient::system(offline), data_folder);
        edge.set_confirmed(settings.online_confirmed);
        let engines = ProgramEngines {
            windows: Arc::new(WinrtFactory),
            piper: Arc::new(NeuralFactory::new(
                Arc::new(PiperVoices),
                Arc::clone(&downloads),
            )),
            kokoro: Arc::new(NeuralFactory::new(
                Arc::new(KokoroVoices),
                Arc::clone(&downloads),
            )),
            edge: Arc::clone(&edge),
        };
        let speech = SpeechHost::new(Arc::new(SpeechMain(main)), Arc::new(engines), settings);
        let (s, v, o) = (sound.clone(), speech.clone(), osc.clone());
        Self {
            sound: Arc::new(move || Box::new(s.clone()) as Box<dyn SoundPlayer>),
            sound_run: Arc::new(sound),
            speech: Arc::new(move || Box::new(v.clone()) as Box<dyn SpeechService>),
            voice: Some(VoiceParts {
                speech: speech.clone(),
                edge,
                downloads,
            }),
            availability: Arc::new(speech.clone()),
            speech_run: Arc::new(speech),
            launcher: Arc::new(|| Box::new(Launcher::new()) as Box<dyn CommandLauncher>),
            osc: Arc::new(move || Box::new(o.clone()) as Box<dyn OscSender>),
            osc_run: Arc::new(osc.clone()),
        }
    }
}

/// The routes OSC output sends by, read from OSC's module file now (`osc_output._settings`).
pub(crate) type RoutesFn = Arc<dyn Fn() -> OscRoutes + Send + Sync>;

/// Normal mode's OSC output (Python `osc_output`): one UDP sender over the OSC manager's
/// shared state (the last sender, the types received), its routes read again at each Run's
/// start and when OSC's file changes; sends only while a Run is on, sockets closed at Stop.
#[derive(Clone)]
pub(crate) struct LiveOsc {
    sender: Arc<Mutex<Option<UdpOscSender>>>,
    routes: RoutesFn,
    /// Test mode (13 S56): sends go to this PC only.
    loopback_only: Arc<AtomicBool>,
    /// Where the Setup line "settings read from OSC/module.json (N targets)" goes.
    tracer: Tracer,
}

impl LiveOsc {
    pub(crate) fn new(routes: RoutesFn) -> Self {
        Self::with_tracer(routes, gremlin_core::trace::global().clone())
    }

    /// As [`new`](Self::new), writing the settings line to `tracer`.
    pub(crate) fn with_tracer(routes: RoutesFn, tracer: Tracer) -> Self {
        Self {
            sender: Arc::default(),
            routes,
            loopback_only: Arc::default(),
            tracer,
        }
    }

    /// Reads the routes and writes the settings line (`osc_output._settings`, osc_output.py:163).
    fn read_routes(&self) -> OscRoutes {
        let routes = (self.routes)();
        trace_settings_read(&self.tracer, &routes);
        routes
    }

    /// The OSC manager exists: sends go out from now on.
    pub(crate) fn attach(&self, shared: OscShared) {
        *lock(&self.sender) = Some(UdpOscSender::new(shared, (self.routes)()));
    }

    /// OSC's file changed (`osc_output.invalidate`): the routes are read again.
    pub(crate) fn refresh_routes(&self) {
        let routes = self.read_routes();
        if let Some(sender) = lock(&self.sender).as_mut() {
            sender.set_routes(routes);
        }
    }
}

impl OscSender for LiveOsc {
    fn send(&mut self, request: OscRequest) -> bool {
        let only_here = self.loopback_only.load(Ordering::SeqCst);
        lock(&self.sender).as_mut().is_some_and(|sender| {
            sender.set_loopback_only(only_here);
            sender.send(request)
        })
    }

    fn refusal(&self) -> Option<String> {
        lock(&self.sender).as_ref().and_then(OscSender::refusal)
    }
}

impl RunLifecycle for LiveOsc {
    fn start(&self) {
        let routes = self.read_routes();
        if let Some(sender) = lock(&self.sender).as_mut() {
            sender.set_routes(routes);
            sender.set_running(true);
        }
    }

    fn stop(&self) {
        if let Some(sender) = lock(&self.sender).as_mut() {
            sender.set_running(false);
            sender.close_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn osc_output_sends_nothing_before_the_manager_is_attached() {
        let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&reads);
        let live = LiveOsc::new(Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            OscRoutes::default()
        }));
        // No sender yet: the Run's calls and a send do nothing and open no socket.
        live.start();
        let mut sender: Box<dyn OscSender> = Box::new(live.clone());
        let sent = sender.send(OscRequest {
            target: "reply".into(),
            address: "/a".into(),
            args: Vec::new(),
            source: "test".into(),
        });
        assert!(!sent);
        assert_eq!(sender.refusal(), None);
        live.stop();
        live.refresh_routes();
        // The routes are read at each Run start and file change.
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    /// 13 S55 (OSC-E2E): with loopback OSC on, test mode's Send OSC really goes to the target
    /// in OSC's file (a socket on 127.0.0.1 here); with it off, it is only recorded (13 S32).
    /// Fails on the old code: test mode's OSC host was the recorder alone, so nothing arrived
    /// at the socket (`with_test_osc` did not exist).
    #[test]
    fn test_mode_osc_goes_out_only_while_loopback_is_on() {
        use gremlin_core::output::{HostCall, OscArg, OscType, OscValue};
        use gremlin_os_win::osc_net::OscTarget;
        use std::net::UdpSocket;
        use std::time::Duration;

        let socket = UdpSocket::bind("127.0.0.1:0").expect("bind");
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let port = socket.local_addr().expect("addr").port();
        let routes = OscRoutes {
            targets: vec![OscTarget {
                id: "t".into(),
                name: "Test".into(),
                host: "127.0.0.1".into(),
                port,
            }],
            ..OscRoutes::default()
        };
        let live = LiveOsc::new(Arc::new(move || routes.clone()));
        live.attach(OscShared::default());
        let recorder = HostRecorder::new();
        let on = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&on);
        let main: Arc<dyn MainThread> = Arc::new(NoMain);
        let (hosts, _) = Hosts::recording(&recorder, main);
        let hosts = hosts.with_test_osc(
            &recorder,
            &live,
            Arc::new(move || flag.load(Ordering::SeqCst)),
        );
        hosts.osc_run.start();
        let request = |address: &str| OscRequest {
            target: "t".into(),
            address: address.into(),
            args: vec![OscArg {
                value: OscValue::Number(7.0),
                kind: OscType::Int,
            }],
            source: "test".into(),
        };

        // Loopback off: recorded, nothing on the wire.
        assert!((hosts.osc)().send(request("/off")));
        socket
            .set_read_timeout(Some(Duration::from_millis(300)))
            .expect("timeout");
        let mut buf = [0u8; 512];
        assert!(socket.recv_from(&mut buf).is_err(), "nothing is sent");

        // Loopback on: it arrives at the socket and is recorded too.
        on.store(true, Ordering::SeqCst);
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        assert!((hosts.osc)().send(request("/on")));
        let (n, _) = socket.recv_from(&mut buf).expect("the message arrives");
        assert!(buf[..n].starts_with(b"/on\0"));
        let sent: Vec<String> = recorder
            .calls()
            .into_iter()
            .filter_map(|c| match c {
                HostCall::Osc(r) => Some(r.address),
                _ => None,
            })
            .collect();
        assert_eq!(sent, vec!["/off".to_owned(), "/on".to_owned()]);

        // A refusal comes from the real sender while loopback is on.
        let mut sender = (hosts.osc)();
        assert!(!sender.send(OscRequest {
            target: "missing".into(),
            ..request("/x")
        }));
        assert_eq!(sender.refusal().as_deref(), Some("no target named missing"));
        hosts.osc_run.stop();
    }

    /// 13 S32, S56 (OSC-LOCAL): with loopback on, test mode's OSC send to 127.0.0.1 goes out,
    /// a send to 192.0.2.1 (TEST-NET, never routed) is refused with its reason and nothing is
    /// sent or recorded. Fails on the old code: the send to 192.0.2.1 went out to the network.
    #[test]
    fn test_mode_osc_refuses_hosts_other_than_this_pc() {
        use gremlin_core::output::{HostCall, OscArg, OscType, OscValue};
        use gremlin_os_win::osc_net::OscTarget;
        use std::net::UdpSocket;
        use std::time::Duration;

        let socket = UdpSocket::bind("127.0.0.1:0").expect("bind");
        let port = socket.local_addr().expect("addr").port();
        let target = |id: &str, host: &str| OscTarget {
            id: id.into(),
            name: id.into(),
            host: host.into(),
            port,
        };
        let routes = OscRoutes {
            targets: vec![target("here", "127.0.0.1"), target("away", "192.0.2.1")],
            ..OscRoutes::default()
        };
        let live = LiveOsc::new(Arc::new(move || routes.clone()));
        live.attach(OscShared::default());
        let recorder = HostRecorder::new();
        let main: Arc<dyn MainThread> = Arc::new(NoMain);
        let (hosts, _) = Hosts::recording(&recorder, main);
        let hosts = hosts.with_test_osc(&recorder, &live, Arc::new(|| true));
        hosts.osc_run.start();
        let request = |target: &str| OscRequest {
            target: target.into(),
            address: "/x".into(),
            args: vec![OscArg {
                value: OscValue::Number(1.0),
                kind: OscType::Int,
            }],
            source: "test".into(),
        };

        assert!((hosts.osc)().send(request("here")));
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("timeout");
        let mut buf = [0u8; 512];
        socket.recv_from(&mut buf).expect("the local send arrives");

        let mut sender = (hosts.osc)();
        assert!(!sender.send(request("away")));
        assert_eq!(
            sender.refusal().as_deref(),
            Some("test mode sends only to this PC")
        );
        let recorded = recorder
            .calls()
            .into_iter()
            .filter(|c| matches!(c, HostCall::Osc(_)))
            .count();
        assert_eq!(recorded, 1, "only the send to this PC is recorded");
        hosts.osc_run.stop();
    }

    /// 09 S58, S193 (contract section 4): normal mode's speech host is made from the five
    /// `voice/general/*` settings; registered defaults read as Windows at 1.0x and 100%, a
    /// saved Piper voice is read with its engine, and the old plain voice name is not read.
    /// Fails on the old code: the host read `action/text-to-speech/voice` (no
    /// `voice_settings`).
    #[test]
    fn voice_settings_are_read_from_the_voice_keys() {
        use gremlin_core::clock::VirtualClock;
        let dir = std::env::temp_dir().join(format!("gremlin_voice_keys_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // A virtual clock never fires the deferred save, so nothing is written.
        let config = Config::open(
            dir.join("configuration.json"),
            Arc::new(VirtualClock::starting_now()),
        );
        gremlin_core::settings_registry::register_with(&config, "D", "P").expect("register");
        assert_eq!(voice_settings(&config), VoiceSettings::default());
        for (name, value) in [
            ("engine", ConfigValue::Text("piper".into())),
            ("voice", ConfigValue::Text("piper:en_GB-alba-medium".into())),
            ("speed", ConfigValue::Float(1.25)),
            ("volume", ConfigValue::Int(70)),
            ("online-confirmed", ConfigValue::Bool(true)),
        ] {
            config.set("voice", "general", name, value).expect("set");
        }
        assert_eq!(
            voice_settings(&config),
            VoiceSettings {
                engine: EngineId::Piper,
                voice: "en_GB-alba-medium".into(),
                speed: 1.25,
                volume_percent: 70,
                online_confirmed: true,
            }
        );
        config
            .set(
                "voice",
                "general",
                "voice",
                ConfigValue::Text("Microsoft David Desktop".into()),
            )
            .expect("set");
        assert_eq!(
            voice_settings(&config).voice,
            "",
            "no migration of a plain name"
        );
    }

    struct NoMain;

    impl MainThread for NoMain {
        fn is_main(&self) -> bool {
            false
        }

        fn post(&self, _job: Box<dyn FnOnce() + Send>) {}
    }

    /// Python writes "settings read from OSC/module.json (N targets)" each time osc_output
    /// reads the file (osc_output.py:163): at a Run's start and when the file changes. Fails
    /// on the old code: `LiveOsc` read the routes and wrote no line (nothing called
    /// `trace_settings_read`).
    #[test]
    fn osc_output_writes_the_settings_line_when_it_reads_the_routes() {
        use gremlin_core::clock::VirtualClock;
        use std::time::{Duration, UNIX_EPOCH};
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::from_secs(1000),
        );
        let dir = std::env::temp_dir().join(format!("gremlin_fosc_trace_{}", std::process::id()));
        let tracer = Tracer::new(Arc::new(clock), Some(dir));
        tracer.set_enabled(true);
        tracer.set_osc_all(true);
        let live = LiveOsc::with_tracer(Arc::new(OscRoutes::default), tracer.clone());
        let lines = |tracer: &Tracer| {
            tracer
                .lines()
                .into_iter()
                .filter(|l| l.control == "OSC Setup and files")
                .map(|l| l.detail)
                .collect::<Vec<_>>()
        };
        live.start();
        assert_eq!(
            lines(&tracer),
            vec!["settings read from OSC/module.json (0 targets)".to_owned()]
        );
        live.refresh_routes();
        assert_eq!(lines(&tracer).len(), 2, "the file changed: read again");
    }
}
