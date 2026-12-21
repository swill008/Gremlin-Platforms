// SPDX-License-Identifier: GPL-3.0-only

//! The Microsoft online voices engine (09 S182, S186, S189-S191; contract section 7).
//!
//! One phrase = one WebSocket to Microsoft's "Read aloud" service over the program's own
//! WinHTTP client ([`crate::http::HttpClient::websocket`]: its proxy rules, the offline flag
//! and the real-mode guard): the `speech.config` and `ssml` frames go out, MP3 frames come
//! back until `turn.end`, and the MP3 is played with [`audio_out::play`]. The protocol is in
//! [`protocol`]. Limits as the SC assistant's (`citizen-assistant/app/tts/edge.py`): 5 s to
//! connect, 8 s between frames, 12 s per phrase, 8 s for the voice list.
//!
//! Off by default and never used before the one-time confirm (S190): [`EdgeFactory::can_speak`]
//! is `Err("not confirmed")` until [`EdgeFactory::set_confirmed`]`(true)`, and `Err("offline")`
//! with `GREMLIN_OFFLINE`; the host then speaks with a Windows voice (S189). A Microsoft
//! error while a phrase is made goes to `hooks.on_failed` (the host falls back the same way).
//!
//! Voices: the cache `<data>\voices\edge\voices.json` when the online list has been read,
//! else the built-in list ([`gremlin_core::voice::edge_voices`]). The list is read on a
//! program thread ([`EdgeFactory::refresh_voices`]), never on the main or input thread.

pub mod protocol;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::lock;
use gremlin_core::threads;
use gremlin_core::voice::{edge_voices, EngineId, Utterance, VoiceInfo};

use self::protocol::{Frame, SsmlRequest};
use super::audio_out::{self, Clip, Generation};
use super::{EngineFactory, EngineHooks, SpeechEngine};
use crate::http::websocket::{Message, WebSocket};
use crate::http::HttpClient;

/// Seconds to open the socket (SC `CONNECT_TIMEOUT`).
pub const CONNECT_LIMIT: Duration = Duration::from_secs(5);
/// Seconds between frames (SC `RECEIVE_TIMEOUT`).
pub const FRAME_LIMIT: Duration = Duration::from_secs(8);
/// The whole phrase (SC `SYNTH_TIMEOUT`; S191: "gives up after 12 s").
pub const PHRASE_LIMIT: Duration = Duration::from_secs(12);
/// The voice list (SC `LIST_TIMEOUT`).
pub const LIST_LIMIT: Duration = Duration::from_secs(8);

/// One open socket (the seam tests replace).
pub trait Socket: Send {
    fn send_text(&mut self, text: &str, limit: Duration) -> Result<(), String>;
    fn receive(&mut self, limit: Duration) -> Result<Message, String>;
}

/// The network as the engine needs it (the seam tests replace; nothing in the tests goes
/// out).
pub trait Transport: Send + Sync {
    fn connect(
        &self,
        url: &str,
        headers: &[(String, String)],
        limit: Duration,
    ) -> Result<Box<dyn Socket>, String>;
    fn fetch(&self, url: &str, limit: Duration) -> Result<Vec<u8>, String>;
}

/// The real transport: the program's WinHTTP client.
struct HttpTransport(HttpClient);

impl Socket for WebSocket {
    fn send_text(&mut self, text: &str, limit: Duration) -> Result<(), String> {
        WebSocket::send_text(self, text, limit).map_err(|e| e.text())
    }
    fn receive(&mut self, limit: Duration) -> Result<Message, String> {
        WebSocket::receive(self, limit).map_err(|e| e.text())
    }
}

impl Transport for HttpTransport {
    fn connect(
        &self,
        url: &str,
        headers: &[(String, String)],
        limit: Duration,
    ) -> Result<Box<dyn Socket>, String> {
        self.0
            .websocket(url, headers, limit)
            .map(|s| Box::new(s) as Box<dyn Socket>)
            .map_err(|e| e.text())
    }
    fn fetch(&self, url: &str, limit: Duration) -> Result<Vec<u8>, String> {
        self.0.fetch(url, limit)
    }
}

/// `GREMLIN_OFFLINE` set and not empty, read on every call (as the update backend does).
fn offline_from_env() -> bool {
    std::env::var_os("GREMLIN_OFFLINE").is_some_and(|v| !v.is_empty())
}

/// 16 random bytes (connection ids and the MUID cookie).
fn random16() -> [u8; 16] {
    let mut bytes = [0_u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        // No system randomness: the time still makes the ids differ per call.
        let nanos = SystemClock.monotonic().as_nanos().to_le_bytes();
        bytes.copy_from_slice(&nanos);
    }
    bytes
}

/// What the factory and its engines share.
struct Shared {
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock>,
    offline: Box<dyn Fn() -> bool + Send + Sync>,
    random: Box<dyn Fn() -> [u8; 16] + Send + Sync>,
    /// `<data>\voices\edge\voices.json`.
    cache: PathBuf,
    /// `voice/general/online-confirmed` (S190).
    confirmed: AtomicBool,
    /// The list read from the cache or the service (None: not read yet).
    voices: Mutex<Option<Vec<VoiceInfo>>>,
    /// A voice-list read is running.
    refreshing: AtomicBool,
}

impl Shared {
    fn can_speak(&self) -> Result<(), String> {
        if (self.offline)() {
            return Err("offline".to_owned());
        }
        if !self.confirmed.load(Ordering::SeqCst) {
            return Err("not confirmed".to_owned());
        }
        Ok(())
    }

    fn voices(&self) -> Vec<VoiceInfo> {
        let mut held = lock(&self.voices);
        if held.is_none() {
            *held = std::fs::read_to_string(&self.cache)
                .ok()
                .and_then(|text| edge_voices::read_cache(&text));
        }
        held.clone().unwrap_or_else(edge_voices::fallback_voices)
    }

    fn unix_now(&self) -> u64 {
        protocol::unix_secs(self.clock.now())
    }

    /// Reads the online list and keeps it (memory and cache file). Blocking, bounded by
    /// [`LIST_LIMIT`].
    fn refresh_now(&self) -> Result<Vec<VoiceInfo>, String> {
        self.can_speak()
            .map_err(|why| format!("Microsoft voice list: {why}"))?;
        let url = protocol::voice_list_url(self.unix_now());
        let body = self
            .transport
            .fetch(&url, LIST_LIMIT)
            .map_err(|e| format!("Microsoft voice list: {e}"))?;
        let voices = edge_voices::parse_voice_list(&body)?;
        *lock(&self.voices) = Some(voices.clone());
        if let Err(e) = write_cache(&self.cache, &voices) {
            log::warn!(target: "system", "Could not save the Microsoft voice list: {e}");
        }
        Ok(voices)
    }

    /// One phrase as MP3: Ok(None) when `cancelled()` turned true first. Bounded by
    /// [`PHRASE_LIMIT`] in all.
    fn synthesize(
        &self,
        text: &str,
        voice: &str,
        rate: &str,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<u8>>, String> {
        let deadline = self.clock.monotonic() + PHRASE_LIMIT;
        let left = |cap: Duration| -> Result<Duration, String> {
            let left = deadline.saturating_sub(self.clock.monotonic());
            if left.is_zero() {
                return Err(format!(
                    "Microsoft voice: no answer from Microsoft within {} s",
                    PHRASE_LIMIT.as_secs()
                ));
            }
            Ok(left.min(cap))
        };
        let escaped = protocol::xml_escape(&protocol::clean_text(text));
        let request = SsmlRequest {
            voice,
            rate,
            volume: "+0%",
            pitch: "+0Hz",
        };
        let mut audio = Vec::new();
        // edge-tts: one connection per piece of at most 4096 bytes.
        for piece in protocol::split_text(&escaped, protocol::MAX_SSML_TEXT_BYTES) {
            if cancelled() {
                return Ok(None);
            }
            let url =
                protocol::synth_url(&protocol::connection_id(&(self.random)()), self.unix_now());
            let headers = protocol::websocket_headers(&protocol::muid(&(self.random)()));
            let mut socket = self
                .transport
                .connect(&url, &headers, left(CONNECT_LIMIT)?)
                .map_err(|e| format!("Microsoft voice: {e}"))?;
            let now = self.unix_now();
            socket
                .send_text(&protocol::config_frame(now), left(FRAME_LIMIT)?)
                .map_err(|e| format!("Microsoft voice: {e}"))?;
            let request_id = protocol::connection_id(&(self.random)());
            socket
                .send_text(
                    &protocol::ssml_frame(&request_id, now, &request, &piece),
                    left(FRAME_LIMIT)?,
                )
                .map_err(|e| format!("Microsoft voice: {e}"))?;
            loop {
                if cancelled() {
                    return Ok(None);
                }
                let message = socket
                    .receive(left(FRAME_LIMIT)?)
                    .map_err(|e| format!("Microsoft voice: {e}"))?;
                match message {
                    Message::Text(text) => {
                        if protocol::parse_text(&text) == Frame::TurnEnd {
                            break;
                        }
                    }
                    Message::Binary(bytes) => {
                        if let Frame::Audio(data) = protocol::parse_binary(&bytes)? {
                            audio.extend_from_slice(&data);
                        }
                    }
                    Message::Closed => {
                        return Err(
                            "Microsoft voice: the connection closed before the phrase ended"
                                .to_owned(),
                        )
                    }
                }
            }
        }
        if audio.is_empty() {
            return Err("Microsoft voice: no audio received".to_owned());
        }
        Ok(Some(audio))
    }
}

/// Writes the cache through a temporary file, so a reader never sees half a list.
fn write_cache(path: &Path, voices: &[VoiceInfo]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, edge_voices::cache_text(voices))?;
    std::fs::rename(&tmp, path)
}

/// Makes the Microsoft online engine; also answers the Options panel (voices, confirm,
/// list refresh) without an engine.
pub struct EdgeFactory {
    shared: Arc<Shared>,
}

impl EdgeFactory {
    /// The program's factory: `data_folder` is the program's data folder.
    pub fn new(http: HttpClient, data_folder: &Path) -> Arc<Self> {
        Self::with_parts(
            Arc::new(HttpTransport(http)),
            Arc::new(SystemClock),
            Box::new(offline_from_env),
            Box::new(random16),
            data_folder.join("voices").join("edge").join("voices.json"),
        )
    }

    /// Over another transport, clock, offline switch and randomness (tests).
    pub fn with_parts(
        transport: Arc<dyn Transport>,
        clock: Arc<dyn Clock>,
        offline: Box<dyn Fn() -> bool + Send + Sync>,
        random: Box<dyn Fn() -> [u8; 16] + Send + Sync>,
        cache: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            shared: Arc::new(Shared {
                transport,
                clock,
                offline,
                random,
                cache,
                confirmed: AtomicBool::new(false),
                voices: Mutex::new(None),
                refreshing: AtomicBool::new(false),
            }),
        })
    }

    /// `voice/general/online-confirmed`: the host passes it at start and on every change.
    pub fn set_confirmed(&self, confirmed: bool) {
        self.shared.confirmed.store(confirmed, Ordering::SeqCst);
    }

    /// Ok when a phrase may go to Microsoft now: Err("offline") with `GREMLIN_OFFLINE`,
    /// Err("not confirmed") before the one-time confirm. No network.
    #[cfg(test)]
    pub fn can_speak(&self) -> Result<(), String> {
        self.shared.can_speak()
    }

    /// The English voices: the online list once read (memory, then the cache file), else
    /// the built-in list. No network.
    pub fn voices(&self) -> Vec<VoiceInfo> {
        self.shared.voices()
    }

    /// Reads the online list on a program thread ("edge voice list") and saves it; nothing
    /// when one is already running, before the confirm or offline. A failure keeps the
    /// list there was and goes to the "system" log.
    pub fn refresh_voices(&self) {
        if self.shared.can_speak().is_err() || self.shared.refreshing.swap(true, Ordering::SeqCst) {
            return;
        }
        let shared = Arc::clone(&self.shared);
        let started = threads::start(
            "edge voice list",
            move || {
                if let Err(e) = shared.refresh_now() {
                    log::warn!(target: "system", "{e}; using the voices there were");
                }
                shared.refreshing.store(false, Ordering::SeqCst);
            },
            None,
        );
        if started.is_err() {
            self.shared.refreshing.store(false, Ordering::SeqCst);
        }
    }

    /// True while a voice-list read runs.
    #[cfg(test)]
    pub fn is_refreshing(&self) -> bool {
        self.shared.refreshing.load(Ordering::SeqCst)
    }
}

impl EngineFactory for EdgeFactory {
    fn id(&self) -> EngineId {
        EngineId::Edge
    }

    fn engine_listed(&self) -> bool {
        true
    }

    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String> {
        Ok(Box::new(EdgeEngine {
            shared: Arc::clone(&self.shared),
            voice: String::new(),
            generation: Arc::new(Generation::default()),
            hooks,
        }))
    }
}

struct EdgeEngine {
    shared: Arc<Shared>,
    /// The voice id; "" is the default voice.
    voice: String,
    generation: Arc<Generation>,
    hooks: EngineHooks,
}

impl SpeechEngine for EdgeEngine {
    fn id(&self) -> EngineId {
        EngineId::Edge
    }

    fn voices(&self) -> Vec<VoiceInfo> {
        self.shared.voices()
    }

    fn set_voice(&mut self, voice_id: &str) -> bool {
        if voice_id.is_empty() || self.shared.voices().iter().any(|v| v.id == voice_id) {
            self.voice = voice_id.to_owned();
            return true;
        }
        false
    }

    fn can_speak(&self) -> Result<(), String> {
        self.shared.can_speak()
    }

    fn failed(&self) -> bool {
        false
    }

    fn is_ready(&self) -> bool {
        !self.generation.is_speaking()
    }

    fn stop(&mut self) -> bool {
        self.generation.stop()
    }

    fn say(&mut self, utterance: &Utterance) {
        let id = self.generation.begin();
        let shared = Arc::clone(&self.shared);
        let generation = Arc::clone(&self.generation);
        let hooks = self.hooks.clone();
        let utterance = utterance.clone();
        let voice = if self.voice.is_empty() {
            edge_voices::DEFAULT_VOICE.to_owned()
        } else {
            self.voice.clone()
        };
        let failed_hooks = self.hooks.clone();
        let failed_utterance = utterance.clone();
        let started = threads::start(
            "text to speech",
            move || {
                audio_out::lower_this_thread();
                speak(&shared, &generation, id, &hooks, &utterance, &voice);
            },
            None,
        );
        if let Err(error) = started {
            (failed_hooks.on_failed)(failed_utterance, error.to_string());
        }
    }
}

/// One phrase on its program thread: made, then played, unless a newer phrase or Stop came
/// first (S191).
fn speak(
    shared: &Shared,
    generation: &Generation,
    id: u64,
    hooks: &EngineHooks,
    utterance: &Utterance,
    voice: &str,
) {
    let current = || generation.is_current(id);
    if utterance.text.trim().is_empty() {
        // Nothing to say: done at once.
        if current() {
            (hooks.on_ready)();
        }
        return;
    }
    let rate = utterance.prosody.edge_rate_text();
    let made = shared.synthesize(&utterance.text, voice, &rate, &|| !current());
    let mp3 = match made {
        Ok(Some(mp3)) => mp3,
        Ok(None) => return,
        Err(reason) => {
            if current() {
                (hooks.on_failed)(utterance.clone(), reason);
            }
            return;
        }
    };
    if !current() {
        return;
    }
    let volume = utterance.prosody.volume() as f32;
    let played = audio_out::play(Clip::Encoded(mp3), volume, &current, &|| {
        generation.playing(id);
    });
    match played {
        Ok(_) => {
            if generation.finished(id) {
                (hooks.on_ready)();
            }
        }
        Err(reason) => {
            if current() {
                (hooks.on_failed)(utterance.clone(), format!("Microsoft voice: {reason}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Over a scripted transport: nothing here opens a socket, reads the real service or
    //! plays a sound.

    use std::collections::VecDeque;
    use std::sync::atomic::AtomicUsize;

    use gremlin_core::clock::VirtualClock;
    use gremlin_core::sync::Event;
    use gremlin_core::voice::Prosody;

    use super::*;

    /// What the scripted service was sent.
    #[derive(Default)]
    struct Seen {
        urls: Vec<String>,
        headers: Vec<Vec<(String, String)>>,
        sent: Vec<String>,
        receive_limits: Vec<Duration>,
        fetches: Vec<String>,
    }

    /// Each connection answers with the next script; a receive past its end is "timed out".
    /// One connection's script: its messages, or the error that refuses the connection.
    type Script = Result<VecDeque<Result<Message, String>>, String>;

    struct FakeTransport {
        scripts: Mutex<VecDeque<Script>>,
        list: Mutex<Option<Result<Vec<u8>, String>>>,
        seen: Arc<Mutex<Seen>>,
        /// Moved on by each receive (to run out the phrase limit).
        step: Option<(VirtualClock, Duration)>,
    }

    struct FakeSocket {
        script: VecDeque<Result<Message, String>>,
        seen: Arc<Mutex<Seen>>,
        step: Option<(VirtualClock, Duration)>,
    }

    impl Socket for FakeSocket {
        fn send_text(&mut self, text: &str, _limit: Duration) -> Result<(), String> {
            lock(&self.seen).sent.push(text.to_owned());
            Ok(())
        }
        fn receive(&mut self, limit: Duration) -> Result<Message, String> {
            lock(&self.seen).receive_limits.push(limit);
            if let Some((clock, by)) = &self.step {
                clock.step(*by);
            }
            self.script
                .pop_front()
                .unwrap_or_else(|| Err("timed out".to_owned()))
        }
    }

    impl Transport for FakeTransport {
        fn connect(
            &self,
            url: &str,
            headers: &[(String, String)],
            _limit: Duration,
        ) -> Result<Box<dyn Socket>, String> {
            {
                let mut seen = lock(&self.seen);
                seen.urls.push(url.to_owned());
                seen.headers.push(headers.to_vec());
            }
            let script = lock(&self.scripts)
                .pop_front()
                .unwrap_or_else(|| Err("no more scripts".to_owned()))?;
            Ok(Box::new(FakeSocket {
                script,
                seen: Arc::clone(&self.seen),
                step: self.step.clone(),
            }))
        }
        fn fetch(&self, url: &str, _limit: Duration) -> Result<Vec<u8>, String> {
            lock(&self.seen).fetches.push(url.to_owned());
            lock(&self.list)
                .clone()
                .unwrap_or_else(|| Err("no list scripted".to_owned()))
        }
    }

    fn text(path: &str) -> Result<Message, String> {
        Ok(Message::Text(format!(
            "X-RequestId:1\r\nContent-Type:application/json; charset=utf-8\r\nPath:{path}\r\n\r\n{{}}"
        )))
    }

    fn audio(data: &[u8]) -> Result<Message, String> {
        let head = b"X-RequestId:1\r\nContent-Type:audio/mpeg\r\nX-StreamId:1\r\nPath:audio\r\n";
        let mut frame = (head.len() as u16).to_be_bytes().to_vec();
        frame.extend_from_slice(head);
        frame.extend_from_slice(data);
        Ok(Message::Binary(frame))
    }

    static FOLDER: AtomicUsize = AtomicUsize::new(0);

    /// A fresh cache path in this process's temp folder (removed by the test).
    fn cache_path() -> PathBuf {
        let n = FOLDER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir()
            .join(format!("gp-edge-test-{}-{n}", std::process::id()))
            .join("voices")
            .join("edge")
            .join("voices.json")
    }

    fn remove_cache(path: &Path) {
        if let Some(root) = path.parent().and_then(Path::parent).and_then(Path::parent) {
            let _ = std::fs::remove_dir_all(root);
        }
    }

    struct Rig {
        factory: Arc<EdgeFactory>,
        seen: Arc<Mutex<Seen>>,
        cache: PathBuf,
    }

    fn rig(
        scripts: Vec<Result<Vec<Result<Message, String>>, String>>,
        list: Option<Result<Vec<u8>, String>>,
        offline: bool,
        clock: Arc<dyn Clock>,
        step: Option<(VirtualClock, Duration)>,
    ) -> Rig {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let transport = FakeTransport {
            scripts: Mutex::new(scripts.into_iter().map(|s| s.map(VecDeque::from)).collect()),
            list: Mutex::new(list),
            seen: Arc::clone(&seen),
            step,
        };
        let cache = cache_path();
        let factory = EdgeFactory::with_parts(
            Arc::new(transport),
            clock,
            Box::new(move || offline),
            Box::new(|| [0x5A; 16]),
            cache.clone(),
        );
        Rig {
            factory,
            seen,
            cache,
        }
    }

    fn simple(scripts: Vec<Result<Vec<Result<Message, String>>, String>>) -> Rig {
        rig(scripts, None, false, Arc::new(SystemClock), None)
    }

    #[test]
    fn nothing_is_spoken_before_the_confirm_or_when_offline() {
        let r = simple(Vec::new());
        assert_eq!(r.factory.can_speak(), Err("not confirmed".to_owned()));
        r.factory.set_confirmed(true);
        assert_eq!(r.factory.can_speak(), Ok(()));
        let off = rig(Vec::new(), None, true, Arc::new(SystemClock), None);
        off.factory.set_confirmed(true);
        assert_eq!(off.factory.can_speak(), Err("offline".to_owned()));
        // The voice list is not read either.
        let unconfirmed = simple(Vec::new());
        assert!(unconfirmed.factory.shared.refresh_now().is_err());
        unconfirmed.factory.refresh_voices();
        assert!(!unconfirmed.factory.is_refreshing());
        assert!(lock(&unconfirmed.seen).fetches.is_empty());
    }

    #[test]
    fn a_phrase_is_the_audio_of_its_frames_until_turn_end() {
        let r = simple(vec![Ok(vec![
            text("turn.start"),
            text("response"),
            audio(&[1, 2]),
            text("audio.metadata"),
            audio(&[3]),
            text("turn.end"),
        ])]);
        r.factory.set_confirmed(true);
        let got = r
            .factory
            .shared
            .synthesize("Mode <A> & B", "en-GB-RyanNeural", "+25%", &|| false);
        assert_eq!(got, Ok(Some(vec![1, 2, 3])));
        let seen = lock(&r.seen);
        assert_eq!(seen.urls.len(), 1);
        assert!(seen.urls[0].contains(&format!("&ConnectionId={}", "5a".repeat(16))));
        assert!(seen.urls[0].contains("&Sec-MS-GEC="));
        assert!(seen.urls[0].ends_with("&Sec-MS-GEC-Version=2-143.0.3650.75"));
        assert!(
            seen.headers[0].contains(&("Cookie".to_owned(), format!("muid={};", "5A".repeat(16))))
        );
        assert_eq!(seen.sent.len(), 2);
        assert!(seen.sent[0].contains("Path:speech.config\r\n\r\n"));
        assert!(seen.sent[1].contains("Path:ssml\r\n\r\n"));
        assert!(seen.sent[1].contains(
            "<voice name='en-GB-RyanNeural'><prosody pitch='+0Hz' rate='+25%' volume='+0%'>\
             Mode &lt;A&gt; &amp; B</prosody>"
        ));
        // Every wait is bounded by the frame limit.
        assert!(seen.receive_limits.iter().all(|l| *l <= FRAME_LIMIT));
    }

    #[test]
    fn a_broken_answer_is_an_error_for_the_fallback() {
        let closed = simple(vec![Ok(vec![
            text("turn.start"),
            audio(&[1]),
            Ok(Message::Closed),
        ])]);
        let err = closed
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| false)
            .unwrap_err();
        assert!(err.contains("closed before the phrase ended"), "{err}");

        let silent = simple(vec![Ok(vec![text("turn.start"), text("turn.end")])]);
        let err = silent
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| false)
            .unwrap_err();
        assert_eq!(err, "Microsoft voice: no audio received");

        let refused = simple(vec![Err("HTTP Error 403: Forbidden".to_owned())]);
        let err = refused
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| false)
            .unwrap_err();
        assert_eq!(err, "Microsoft voice: HTTP Error 403: Forbidden");

        let quiet = simple(vec![Ok(vec![text("turn.start")])]);
        let err = quiet
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| false)
            .unwrap_err();
        assert_eq!(err, "Microsoft voice: timed out");
    }

    #[test]
    fn a_phrase_gives_up_after_twelve_seconds() {
        let clock = VirtualClock::starting_now();
        // Each frame takes 5 s and never ends the turn.
        let frames: Vec<Result<Message, String>> = (0..10).map(|_| text("turn.start")).collect();
        let r = rig(
            vec![Ok(frames)],
            None,
            false,
            Arc::new(clock.clone()),
            Some((clock.clone(), Duration::from_secs(5))),
        );
        let err = r
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| false)
            .unwrap_err();
        assert_eq!(err, "Microsoft voice: no answer from Microsoft within 12 s");
        let seen = lock(&r.seen);
        // 0 s, 5 s, 10 s: the third wait may only last the 2 s left.
        assert_eq!(seen.receive_limits.len(), 3);
        assert_eq!(seen.receive_limits[2], Duration::from_secs(2));
    }

    #[test]
    fn a_stopped_phrase_is_dropped() {
        let r = simple(vec![Ok(vec![
            text("turn.start"),
            audio(&[1]),
            text("turn.end"),
        ])]);
        let got = r
            .factory
            .shared
            .synthesize("hi", "en-US-AriaNeural", "+0%", &|| true);
        assert_eq!(got, Ok(None));
        assert!(lock(&r.seen).urls.is_empty());
    }

    #[test]
    fn a_long_phrase_goes_in_pieces_one_connection_each() {
        let words = "word ".repeat(1000); // 5000 bytes: two pieces
        let piece = || Ok(vec![audio(&[7]), text("turn.end")]);
        let r = simple(vec![piece(), piece()]);
        let got = r
            .factory
            .shared
            .synthesize(&words, "en-US-AriaNeural", "+0%", &|| false);
        assert_eq!(got, Ok(Some(vec![7, 7])));
        assert_eq!(lock(&r.seen).urls.len(), 2);
    }

    const LIST: &[u8] = br#"[{"ShortName": "en-US-GuyNeural", "Gender": "Male", "Locale": "en-US"},
        {"ShortName": "fr-FR-DeniseNeural", "Gender": "Female", "Locale": "fr-FR"}]"#;

    #[test]
    fn voices_are_the_built_in_list_until_the_online_list_is_read_and_kept() {
        let r = rig(
            Vec::new(),
            Some(Ok(LIST.to_vec())),
            false,
            Arc::new(SystemClock),
            None,
        );
        let ids = |v: Vec<VoiceInfo>| v.into_iter().map(|v| v.id).collect::<Vec<_>>();
        assert_eq!(r.factory.voices().len(), 8);
        r.factory.set_confirmed(true);
        assert_eq!(
            ids(r.factory.shared.refresh_now().unwrap()),
            ["en-US-GuyNeural"]
        );
        assert!(lock(&r.seen).fetches[0].contains("/voices/list?trustedclienttoken="));
        assert_eq!(ids(r.factory.voices()), ["en-US-GuyNeural"]);
        // A new start reads the cache file, without the network.
        let again = EdgeFactory::with_parts(
            Arc::new(FakeTransport {
                scripts: Mutex::new(VecDeque::new()),
                list: Mutex::new(None),
                seen: Arc::new(Mutex::new(Seen::default())),
                step: None,
            }),
            Arc::new(SystemClock),
            Box::new(|| false),
            Box::new(|| [0; 16]),
            r.cache.clone(),
        );
        assert_eq!(ids(again.voices()), ["en-US-GuyNeural"]);
        remove_cache(&r.cache);
    }

    #[test]
    fn a_failed_list_keeps_the_voices_there_were() {
        let r = rig(
            Vec::new(),
            Some(Err("timed out".to_owned())),
            false,
            Arc::new(SystemClock),
            None,
        );
        r.factory.set_confirmed(true);
        assert_eq!(
            r.factory.shared.refresh_now(),
            Err("Microsoft voice list: timed out".to_owned())
        );
        assert_eq!(r.factory.voices().len(), 8);
        assert!(!r.cache.exists());
        // In the background: the thread ends and clears its flag.
        r.factory.refresh_voices();
        let tick = Event::new();
        for _ in 0..200 {
            if !r.factory.is_refreshing() {
                break;
            }
            tick.wait_timeout(Duration::from_millis(10));
        }
        assert!(!r.factory.is_refreshing());
        remove_cache(&r.cache);
    }

    fn utterance(text: &str) -> Utterance {
        Utterance {
            text: text.to_owned(),
            prosody: Prosody {
                action_rate: 0.0,
                action_volume: 1.0,
                pitch: 0.0,
                master_speed: 1.0,
                master_volume: 1.0,
            },
        }
    }

    /// The hooks, recording into `got`, setting `done`.
    fn hooks(got: &Arc<Mutex<Vec<String>>>, done: &Arc<Event>) -> EngineHooks {
        let (g1, d1, g2, d2) = (
            Arc::clone(got),
            Arc::clone(done),
            Arc::clone(got),
            Arc::clone(done),
        );
        EngineHooks {
            on_ready: Arc::new(move || {
                lock(&g1).push("ready".to_owned());
                d1.set();
            }),
            on_failed: Arc::new(move |u: Utterance, why: String| {
                lock(&g2).push(format!("failed {}: {why}", u.text));
                d2.set();
            }),
        }
    }

    #[test]
    fn the_engine_hands_a_microsoft_error_to_the_host() {
        let r = simple(vec![Err("HTTP Error 403: Forbidden".to_owned())]);
        r.factory.set_confirmed(true);
        let got = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(Event::new());
        let mut engine = r.factory.create(hooks(&got, &done)).unwrap();
        assert_eq!(engine.id(), EngineId::Edge);
        assert!(engine.set_voice("en-GB-RyanNeural"));
        assert!(!engine.set_voice("xx-XX-NobodyNeural"));
        engine.say(&utterance("Hello"));
        assert!(done.wait_timeout(Duration::from_secs(5)));
        assert_eq!(
            *lock(&got),
            ["failed Hello: Microsoft voice: HTTP Error 403: Forbidden"]
        );
        assert_eq!(lock(&r.seen).urls.len(), 1);
    }

    #[test]
    fn an_empty_phrase_is_done_at_once_and_sends_nothing() {
        let r = simple(Vec::new());
        r.factory.set_confirmed(true);
        let got = Arc::new(Mutex::new(Vec::new()));
        let done = Arc::new(Event::new());
        let mut engine = r.factory.create(hooks(&got, &done)).unwrap();
        engine.say(&utterance("   "));
        assert!(done.wait_timeout(Duration::from_secs(5)));
        assert_eq!(*lock(&got), ["ready"]);
        assert!(lock(&r.seen).urls.is_empty());
    }
}
