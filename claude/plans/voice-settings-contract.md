# Voice Settings: the contract for the voice agents (V-CONTRACT, 2026-12-13)

Status: contract for the New features batch (not built). Branch `nf-voice` (from `fu21-b9`);
every voice agent branches from the commit that adds this file and works only in the files
its row of section 11 names. Decision: D-VOICE-SETTINGS (claude/decisions.md). Study:
`claude/plans/voice-settings.md`. Spec: page 09 S58, S59, S181-S193; page 01 S40, S202;
page 05 S182; glossary rows Voice Settings, Engine, Test voice, Download / Remove, online.

Labels: **[read]** checked in code here or in the SC assistant (`citizen-assistant/app/tts/*`).
**[unverified]** from the lead's web research or memory, not checked (no network here); each
one is listed in section 12 with what must be checked and by whom. **[TO-PIN]** a value
(size, sha256, URL) that someone with network access must fill in before that part is
offered; the download owner refuses a part whose sha256 is empty, so an unpinned voice shows
"not available yet" instead of downloading anything unchecked.

Rules for every agent (from CLAUDE.md; pass them on): write only your own files; no cargo,
no builds, no downloads, no network (Rust builds are batched: the batch builder merges the
voice branches and builds once); every shell command through
`PYTHONUNBUFFERED=1 <cmd> 2>&1 | python tools/agent_log.py <AGENT>`; never `find`/`ls -R`/
`grep -r`/`du` from `/` or a whole drive (it blue-screens this PC); no artifacts; no push;
commit on your branch with `Spec: 09 <S ids>` (or the page/ids you implement) and the
Co-Authored-By line; temporary code gets `TEMP (TMP-n)` + an entry in
`claude/plans/rust-port-temporary-code.md`, code a change makes unused is deleted in it; the
report says, per new test, why it fails on the old code; report start and end times.
Agents do not edit `claude/program-map/*`: the planned files are already on pages 09 and 14
(section 2); list any change to the file plan in your report and the lead updates the map.

## 1. Choices and why

1. **One neural owner over sherpa-onnx for Piper and Kokoro** (lead's research, 2026-12-13).
   sherpa-onnx (k2-fsa, Apache-2.0 [unverified]) runs Kokoro and Piper (Piper through its
   VITS path) from one native library with a C API; its model archives carry the model,
   `tokens.txt` and `espeak-ng-data`, so we write no phonemizer, no phoneme-id mapping and no
   Kokoro tokenizer (the study's main risk: "phoneme-id mapping errors give silent or garbled
   speech"). Prebuilt Windows x64 shared libraries exist [unverified]; recent fixes cover
   Windows wide-char paths and espeak-ng-data [unverified]; about 24.5 MB of binaries
   [unverified].
   - **How it is loaded:** our own thin binding over the C API header (`c-api.h`), loaded at
     run time with `libloading` (already a workspace dependency [read]), from the downloaded
     runtime folder. Why not link the `sherpa-onnx` crate: a linked DLL must sit beside the
     exe at start, which means shipping it in the installer, against D-VOICE-SETTINGS 2a
     (installer stays small, download on demand). If the build check finds that the official
     crate can load the library at run time (a `load-dynamic`-style feature), V-PIPER may use
     it instead, behind the same `neural.rs` API (section 6), and says so in its report.
   - **What it costs:** the model files are sherpa-onnx's converted archives (`.tar.bz2` with
     model + tokens + espeak-ng-data), not the plain files the SC assistant pins. The SC
     assistant's licence-checked list still decides **which** voices are offered (decision
     3a); the archives' sizes and sha256 are [TO-PIN] (section 8). Kokoro arrives as one
     archive with all voices (one download for the engine, then every voice is ready), not as
     92 MB + 0.5 MB per voice.
   - **Plan B, if sherpa-onnx fails the build check:** `ort` (load-dynamic) + espeak-ng with
     the SC assistant's own pinned files (section 8.4, copied exactly). Not built unless the
     lead switches to it; the manifest types fit both.
   - Not chosen: Kokoro-only crates over `ort` (kokoroxide, Kokoros/koko, kokoro-micro: need
     espeak-ng separately) and piper-rs (MIT, C parts, needs espeak-ng data): two stacks for
     two engines; upstream Piper is archived [unverified].
2. **Microsoft online over the program's own network owner.** A small client over WinHTTP's
   WebSocket upgrade (`WinHttpWebSocketCompleteUpgrade`, Windows 8+ [unverified]) in
   `os_win::http`, which already owns proxies, timeouts and the offline flag [read: `http.rs`
   `HttpClient`]. The protocol (endpoint, `TrustedClientToken`, `Sec-MS-GEC` token, SSML
   frames, MP3 audio frames) is copied from edge-tts / msedge-tts source at build time
   [unverified]. Not chosen: the `msedge-tts` / `edge-tts-rust` crates (new TLS/WebSocket
   dependencies, their own sockets that skip the program's proxy and offline rules). Every
   client of this service reverse-engineers an unofficial endpoint and can break; the engine
   fails soft (S189).
3. **The SC assistant's user flow** (matches the Piper iOS app and Kokoro desktop tools the
   lead found): pick an engine and a voice, a Download row shows the size, the user clicks
   Download, progress and Cancel, Test voice plays a sample, Remove deletes it. Nothing
   downloads by itself (S183; see question 1 in section 12 for the exact reading of "when
   selected it downloads").
4. **Windows voices stay on WinRT** (already built [read: `speech/winrt.rs`]); SAPI not now (8a).
5. **No migration** of `action/text-to-speech/voice` (9a): the key is removed from the
   registry table; an old value in a settings file is ignored like any unknown key.

## 2. Engine ids and shared types (`native/crates/core/src/voice.rs`, owner V-CORE)

Pure Rust in `gremlin_core` (no Windows calls), so the ui crate, the app and os_win all use
the same types. `pub mod voice;` is added to `core/src/lib.rs` by V-CORE.

```rust
/// The engine a voice belongs to. The stored text is fixed (settings file).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineId { Windows, Piper, Kokoro, Edge }
impl EngineId {
    pub const ALL: [EngineId; 4] = [Self::Windows, Self::Piper, Self::Kokoro, Self::Edge];
    pub fn key(self) -> &'static str;              // "windows" | "piper" | "kokoro" | "edge"
    pub fn from_key(key: &str) -> Option<Self>;
    pub fn label(self) -> &'static str;            // section 7 "Engine list"
    pub fn online(self) -> bool;                   // Edge only
    pub fn needs_files(self) -> bool;              // Piper, Kokoro
}

/// One voice an engine offers. `id` is what is stored (after "<engine>:").
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceInfo {
    pub id: String,          // "Microsoft David Desktop", "en_US-joe-medium", "am_michael", "en-US-AriaNeural"
    pub name: String,        // shown: "Joe (US, medium)"
    pub detail: String,      // shown under it: "CC0 · 1 speaker · 63 MB" / "downloaded"
    pub language: String,    // "en-US" ("" when unknown)
    pub needs_download: bool,
    pub download_bytes: u64, // bytes still to fetch (0 when ready or not a download engine)
}

/// Saved voice id: "<engine key>:<voice id>"; "" or another engine's id = that engine's default.
pub fn voice_key(engine: EngineId, voice_id: &str) -> String;
pub fn split_voice_key(stored: &str) -> Option<(EngineId, &str)>;

/// What Voice Settings holds (read from the settings in section 4).
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceSettings {
    pub engine: EngineId,
    pub voice: String,         // voice id without the prefix; "" = engine default
    pub speed: f64,            // 0.5..=2.0
    pub volume_percent: u8,    // 0..=100
    pub online_confirmed: bool,
}
impl Default for VoiceSettings { /* Windows, "", 1.0, 100, false */ }

/// One phrase's numbers: the action's own (Qt ranges) and the master from Voice Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prosody {
    pub action_rate: f64,    // -1..1 (Text to Speech action "rate")
    pub action_volume: f64,  // 0..1
    pub pitch: f64,          // -1..1 (Windows voices only)
    pub master_speed: f64,   // 0.5..2.0
    pub master_volume: f64,  // 0..1 (volume_percent / 100)
}
impl Prosody {
    pub fn test(settings: &VoiceSettings) -> Self;   // rate 0, volume 1, pitch 0 + master
    pub fn volume(&self) -> f64;                      // clamp(action_volume * master_volume, 0, 1)
    pub fn windows_rate(&self) -> Option<f64>;        // section 5
    pub fn neural_speed(&self) -> f64;                // section 5
    pub fn edge_rate_text(&self) -> String;           // section 5, e.g. "+25%"
}

/// A phrase for an engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Utterance { pub text: String, pub prosody: Prosody }

/// The Test voice sample (S188).
pub const TEST_SAMPLE: &str = "This is the voice for your Text to Speech actions.";
```

Manifest types (section 8) are in the same file. The voice lists are data files of their own,
declared in `voice.rs` and written by their owners:
`core/src/voice/piper_voices.rs` (V-PIPER), `core/src/voice/kokoro_voices.rs` (V-KOKORO),
`core/src/voice/edge_voices.rs` (V-EDGE: the 8-voice fallback list and the voice-list
parsing, pure). `core/src/voice/tests.rs` is V-CORE's (each data owner adds its own tests
inside its own file under `#[cfg(test)] mod tests`).

`voice.rs` also has the dispatch every caller uses:

```rust
pub fn manifest(engine: EngineId, voice_id: &str) -> Option<VoiceManifest>; // Piper/Kokoro only
pub fn catalogue_voices(engine: EngineId) -> Vec<(&'static str /*id*/, String /*name*/, String /*detail without size*/)>; // Piper/Kokoro
pub fn default_voice(engine: EngineId) -> &'static str; // "" for Windows (system voice), "en_US-joe-medium", "am_michael", "en-US-AriaNeural"
```

## 3. The speech owner (`native/crates/os_win/src/speech.rs`, owner V-CORE)

`SpeechHost` keeps its queue, the Run rule (S56), the main-thread jobs (06 S105) and its
tests' fakes [read]. What changes:

```rust
pub trait SpeechEngine: Send {
    fn id(&self) -> EngineId;
    /// The engine's voices (Windows: installed, every language; others: their list).
    fn voices(&self) -> Vec<VoiceInfo>;
    /// Uses this voice id; false when the engine has no such voice (caller then uses default).
    fn set_voice(&mut self, voice_id: &str) -> bool;
    /// Ok when a phrase can be spoken now (files there, runtime loads, not offline). Cheap:
    /// file sizes and markers only, no hashing; may load the runtime the first time.
    fn can_speak(&self) -> Result<(), String>;
    fn failed(&self) -> bool;
    fn is_ready(&self) -> bool;
    fn stop(&mut self) -> bool;                // unchanged meaning [read]
    /// Returns at once; synthesis and playback run on the engine's own program thread.
    fn say(&mut self, utterance: &Utterance);
}

/// What an engine tells the host, from any thread.
#[derive(Clone)]
pub struct EngineHooks {
    pub on_ready: Arc<dyn Fn() + Send + Sync>,                  // unchanged meaning [read]
    /// The phrase could not be made (model error, Microsoft error): the host speaks it with
    /// the Windows engine and warns once per (engine, reason) (S189).
    pub on_failed: Arc<dyn Fn(Utterance, String) + Send + Sync>,
}

pub trait EngineFactory: Send + Sync {
    fn id(&self) -> EngineId;
    fn engine_listed(&self) -> bool;
    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String>;
}

/// Every engine's factory (the app builds the real set; tests a fake set).
pub trait EngineSet: Send + Sync {
    fn factory(&self, engine: EngineId) -> Arc<dyn EngineFactory>;
}

impl SpeechHost {
    pub fn new(main: Arc<dyn MainThread>, engines: Arc<dyn EngineSet>, settings: VoiceSettings) -> Self;
    pub fn with_parts(main, engines, settings, warn) -> Self;   // tests
    pub fn start(&self); pub fn stop(&self); pub fn close(&self); // unchanged
    pub fn prepare_engine(&self);                                 // the chosen engine + Windows
    pub fn speech_available(&self) -> bool;                       // Windows engine listed
    /// Voice Settings changed (any of engine, voice, speed, volume): from the next phrase.
    pub fn apply_settings(&self, settings: VoiceSettings);
    /// The chosen engine's voices (after prepare_engine), for the Options panel.
    pub fn voices(&self, engine: EngineId) -> Vec<VoiceInfo>;
    /// Test voice (S188): speaks TEST_SAMPLE with Prosody::test, with or without a Run, as an
    /// Interrupt; `done(Ok)` when it ends or is stopped, `done(Err(reason))` when it cannot
    /// speak (the reason is shown in the note line; no fallback for the test).
    pub fn test_voice(&self, done: Arc<dyn Fn(Result<(), String>) + Send + Sync>);
    pub fn stop_test(&self);
    pub fn is_testing(&self) -> bool;
}
```

Behaviour: a request's `SpeechRequest { text, rate, volume, pitch }` [read: core `output.rs`]
becomes an `Utterance` with the current master. Before `say`, the host calls `can_speak()` on
the chosen engine; on `Err(reason)` it says the phrase with the Windows engine and warns once
per (engine, reason): `"<Engine label> cannot speak: <reason>; using a Windows voice."` to the
"system" log, and keeps the reason for the panel's note line (`last_fallback() -> Option<String>`).
A saved voice the engine does not offer: engine default (S59, S186). The Windows engine is
always made (it is the fallback). `SpeechService::set_voice(&mut self, name)` in
`core/src/output.rs` is replaced by `fn set_voice_settings(&mut self, settings: VoiceSettings)`
(V-CORE owns `output.rs`); the actions call nothing new.

`speech/audio_out.rs` (V-CORE): the shared player for made speech, cut out of winrt.rs's
`utter` [read] so every engine plays the same way:

```rust
pub enum Clip { Pcm { samples: Vec<f32>, sample_rate: u32, channels: u16 }, Encoded(Vec<u8>) } // Encoded: WAV or MP3 (rodio decodes)
/// Plays until it ends (true) or `current()` turns false (false; stopped within 10 ms).
/// `playing()` is called once when the sink is active (Qt's Speaking).
pub fn play(clip: Clip, volume: f32, current: &dyn Fn() -> bool, playing: &dyn Fn()) -> Result<bool, String>;
/// Below-normal priority for the calling thread (SetThreadPriority), for synthesis threads (S191).
pub fn lower_this_thread();
/// The generation counter winrt.rs uses today (`Shared`), shared by every engine.
pub struct Generation { /* begin, playing, finished, stop as winrt.rs Shared */ }
```

## 4. Settings keys (`native/crates/core/src/settings_registry/table.rs`, owner V-CORE)

Removed: `action/text-to-speech/voice` (String, "", not exposed) [read]. Added:

| Key | Type | Default | Properties | Shown |
|---|---|---|---|---|
| `voice/general/engine` | Selection | `"windows"` | `{"valid_options": ["windows", "piper", "kokoro", "edge"]}` | in the panel (HIDDEN as a plain row) |
| `voice/general/voice` | String | `""` | | panel; stored as `<engine>:<id>` (`voice_key`) |
| `voice/general/speed` | Float | `1.0` | `{"min": 0.5, "max": 2.0}` | panel |
| `voice/general/volume` | Int | `100` | `{"min": 0, "max": 100}` | panel |
| `voice/general/online-confirmed` | Bool | `false` | | never (HIDDEN; the one-time confirm, S190) |

Descriptions (History and search use them): engine "The engine that speaks every Text to
Speech action."; voice "The voice of the chosen engine."; speed "Speed of every Text to
Speech action; each action's own rate scales it."; volume "Volume of every Text to Speech
action; each action's own volume scales it."; online-confirmed "Microsoft online voices were
confirmed once." All `expose: true` except online-confirmed (`false`).
The table is checked against `test/golden_files/settings_registry_expected.json`
(`table_equals_python_golden` [read]); the Python generator's source is gone from this
branch, so V-CORE edits the golden JSON by hand to the same rows (question 2, section 12).
`app/src/runtime/hosts.rs` reads these five into `VoiceSettings`; `config_changed` hands
them to `SpeechHost::apply_settings` (V-CORE).

## 5. Speed and Volume rules (S187, 05 S182; pure, in `Prosody`)

- `volume() = clamp(action_volume * master_volume, 0, 1)`.
- Windows: `windows_rate() = speaking_rate_unbounded(action_rate) * master_speed`, kept only
  when inside Windows' 0.5..6.0 (else `None`: the old rate stays, as today [read]); where
  `speaking_rate_unbounded(r) = if r < 0 { 0.5*r + 1 } else { 5*r + 1 }` (Qt's mapping
  [read]). At master 1.0 every action speaks exactly as today. Pitch unchanged.
- Piper, Kokoro, Microsoft online: `neural_speed() = clamp(2^action_rate * master_speed, 0.5, 2.0)`
  (rate -1 = half, 0 = normal, 1 = double, the SC assistant's mapping [read: windows.py
  0.5->-1, 1.0->0, 2.0->1]). Pitch ignored.
- `edge_rate_text() = format!("{:+}%", round((neural_speed() - 1.0) * 100))` (SC's
  `rate_string` [read]).

## 6. The neural owner (owner V-PIPER; V-KOKORO works to it)

`native/crates/os_win/src/speech/neural.rs`:

```rust
/// The sherpa-onnx C API, loaded from the downloaded runtime folder (libloading).
pub struct NeuralRuntime { /* Library + resolved fns */ }
impl NeuralRuntime {
    /// Loads `<dir>/sherpa-onnx-c-api.dll` (and its onnxruntime.dll beside it) once per
    /// process; later calls return the same runtime. Err text is shown in the note line.
    pub fn load(dir: &Path) -> Result<Arc<NeuralRuntime>, String>;
}

pub enum ModelConfig {
    /// sherpa-onnx VITS config for a Piper archive.
    Piper { model: PathBuf, tokens: PathBuf, data_dir: PathBuf },
    /// sherpa-onnx Kokoro config: model, voices.bin, tokens, espeak-ng-data, lexicon(s), lang.
    Kokoro { model: PathBuf, voices: PathBuf, tokens: PathBuf, data_dir: PathBuf,
             lexicon: Vec<PathBuf>, lang: String },
}

/// One loaded model (an `OfflineTts`); one at a time per engine, kept until the voice changes.
pub struct NeuralModel { /* raw pointer + runtime */ }
impl NeuralModel {
    pub fn new(rt: &Arc<NeuralRuntime>, config: &ModelConfig, threads: i32) -> Result<Self, String>; // threads = 1, no spinning
    pub fn sample_rate(&self) -> u32;
    pub fn speakers(&self) -> i32;
    /// Text to samples (mono f32). `cancelled` is checked through the C API's progress
    /// callback where it has one [unverified], else before and after the call.
    pub fn generate(&self, text: &str, speaker: i32, speed: f32, cancelled: &dyn Fn() -> bool) -> Result<Vec<f32>, String>;
}

/// What Piper and Kokoro each supply.
pub trait NeuralVoices: Send + Sync + 'static {
    fn engine(&self) -> EngineId;
    fn voices(&self, files: &VoiceDownloads) -> Vec<VoiceInfo>;
    /// The model and speaker for a voice whose parts are ready.
    fn model(&self, voice_id: &str, files: &VoiceDownloads) -> Result<(ModelConfig, i32), String>;
}

/// The engine shell both use: can_speak (parts ready + runtime loads), a "text to speech"
/// program thread per phrase at below-normal priority (`audio_out::lower_this_thread`),
/// newest phrase wins (`Generation`), playback through `audio_out::play`, errors to
/// `hooks.on_failed`.
pub struct NeuralFactory { voices: Arc<dyn NeuralVoices>, files: Arc<VoiceDownloads> }
impl NeuralFactory { pub fn new(voices: Arc<dyn NeuralVoices>, files: Arc<VoiceDownloads>) -> Self; }
impl EngineFactory for NeuralFactory { /* id = voices.engine() */ }
```

`speech/piper.rs` (V-PIPER): `pub struct PiperVoices; impl NeuralVoices for PiperVoices`
(archive layout: `<voice dir>/<key>.onnx`, `tokens.txt`, `espeak-ng-data/` [unverified]).
`speech/kokoro.rs` (V-KOKORO): `pub struct KokoroVoices; impl NeuralVoices for KokoroVoices`
(speaker id = the voice's index in the archive's voice order, which must be read from the
archive's documentation or model metadata [unverified]; `lang` from the voice prefix: `a` ->
"en-us", `b` -> "en-gb" [read: kokoro.py `_ACCENT`]).

Sizes and threads: one CPU thread (`ONNX_THREADS = 1` [read: base.py]); the model stays loaded
after the first phrase (first-phrase load cost, study C.3.8 [unverified for this program]).

## 7. Microsoft online (owner V-EDGE)

`native/crates/os_win/src/http/websocket.rs`: a WebSocket over WinHTTP with the client's
proxy rules and the offline flag (`HttpClient::websocket(url, headers, timeout) ->
Result<WebSocket, NetError>`; `send_text`, `receive` -> `Text(String) | Binary(Vec<u8>) |
Closed`, every wait bounded). V-EDGE adds the one `mod websocket;` line and the
`HttpClient::websocket` method to `http.rs` (no one else edits `http.rs`).

`native/crates/os_win/src/speech/edge/protocol.rs`: pure: the endpoint URL with
`TrustedClientToken` and `Sec-MS-GEC` / `Sec-MS-GEC-Version` [unverified], the config and
SSML frames (voice, `edge_rate_text`, volume as `+0%` [volume is applied at playback]),
parsing of `Path:audio` binary frames and `Path:turn.end`, the voice-list JSON
(`core::voice::edge_voices` parses it). Fully unit-tested with recorded-shape fixtures (no
network).

`native/crates/os_win/src/speech/edge.rs`: `pub struct EdgeFactory { http: HttpClient, cache: PathBuf }`,
`impl EngineFactory`. One phrase = one socket; 5 s connect, 8 s between frames, 12 s per
phrase, 8 s voice list (SC's limits [read: edge.py]); MP3 collected then played with
`audio_out::play(Clip::Encoded)`. `voices()` reads `<data>/voices/edge/voices.json`, else the
fallback list; `refresh_voices()` runs on a program thread the first time the engine is
chosen after confirm and writes the cache. `can_speak()` is Err("offline") with
`GREMLIN_OFFLINE`, Err("not confirmed") until online-confirmed. English voices only, US and
GB first [read].

Fallback voices and default, copied from SC [read: edge.py `FALLBACK_VOICES`, `DEFAULT_VOICE`]:
`en-US-AriaNeural` (Female, default), `en-US-GuyNeural` (Male), `en-US-JennyNeural` (Female),
`en-US-AndrewNeural` (Male), `en-US-EmmaNeural` (Female), `en-US-BrianNeural` (Male),
`en-GB-SoniaNeural` (Female), `en-GB-RyanNeural` (Male). Shown name: "Ryan (en-GB)"
(`_voice_name` [read]).

**The confirm flow (S190).** In the panel, choosing Microsoft online while
`online-confirmed` is false does not change the engine: the backend answers
`Choice::NeedsConfirm(ONLINE_CONFIRM_TEXT)` and QML shows a dialog with the text and two
buttons, **Use Microsoft online** and **Cancel**. Use: `online-confirmed = true`, engine =
edge (both saved), voice list refreshed in the background. Cancel: nothing saved, the
Engine row shows the old engine. Asked once ever (until the settings file is reset).

```rust
pub const ONLINE_CONFIRM_TEXT: &str = "Microsoft online voices send the text of every phrase \
your Text to Speech actions say (with the mode name filled in) to Microsoft over the internet, \
with this PC's network address. Nothing is sent by the other engines. Use Microsoft online voices?";
```

## 8. The download owner (owner V-DOWNLOAD) and the manifests

### 8.1 Types (in `core/src/voice.rs`, V-CORE writes them exactly as here)

```rust
/// How a downloaded file becomes usable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Payload {
    /// Kept as is, under `name`.
    File,
    /// A .tar.bz2 unpacked into the part's folder. `strip` = the archive's top folder
    /// ("" = none); `expect` = files that must exist after unpacking (else refused).
    TarBz2 { strip: &'static str, expect: &'static [&'static str] },
}

/// One pinned download.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub id: &'static str,       // unique, also the folder: "runtime/sherpa-onnx", "piper/en_US-joe-medium", "kokoro/model"
    pub url: &'static str,      // fixed revision / release tag in the URL, https only
    pub name: &'static str,     // file name while downloading / for Payload::File
    pub size: u64,              // exact bytes; 0 = [TO-PIN], refused
    pub sha256: &'static str,   // lowercase hex; "" = [TO-PIN], refused
    pub licence: &'static str,  // shown before download: "CC0", "CC-BY-4.0", "Apache-2.0", ...
    pub credit: &'static str,   // for Help (S192); "" when none needed
    pub payload: Payload,
    pub scope: Scope,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope { Neural /* every neural engine needs it */, Engine /* one engine, every voice */, Voice }

/// Everything one voice needs, shared parts first (one progress bar, S184).
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceManifest { pub engine: EngineId, pub voice_id: String, pub parts: Vec<&'static Part> }
impl VoiceManifest {
    pub fn host(part: &Part) -> &str;  // "huggingface.co", "github.com"
}

/// S185: what Remove deletes: the voice's own parts; the engine's parts when no other voice
/// of the engine is ready; Neural parts when no voice of any neural engine is ready.
pub fn parts_to_remove(m: &VoiceManifest, ready: &dyn Fn(&Part) -> bool) -> Vec<&'static Part>;
```

### 8.2 The owner (`native/crates/os_win/src/voice_downloads.rs`)

```rust
/// One owner for every voice file (Piper and Kokoro). Files live in `<data folder>\voices\`.
pub struct VoiceDownloads { /* root, HttpClient, running state */ }

#[derive(Clone, Debug, PartialEq)]
pub enum DownloadEvent { Progress { done: u64, total: u64 }, Finished, Cancelled, Failed(String) }

#[derive(Clone, Debug, PartialEq)]
pub struct PlanItem { pub part_id: String, pub host: String, pub size: u64, pub licence: String }
#[derive(Clone, Debug, PartialEq)]
pub struct DownloadPlan { pub items: Vec<PlanItem>, pub total: u64, pub refused: Option<String> } // refused: an unpinned part

impl VoiceDownloads {
    pub fn new(root: PathBuf, http: HttpClient) -> Arc<Self>;      // root = <data>\voices
    pub fn part_dir(&self, part: &Part) -> PathBuf;                 // <root>\<part.id with \>
    /// Ready = the folder's `.ready.json` names this part's sha256 and size (no re-hash).
    pub fn is_ready(&self, part: &Part) -> bool;
    pub fn missing_bytes(&self, manifest: &VoiceManifest) -> u64;
    pub fn plan(&self, manifest: &VoiceManifest) -> DownloadPlan;
    /// Starts the download on a program thread ("voice download"); one at a time:
    /// Err("A download is already running.") otherwise. Events come from that thread.
    pub fn start(self: &Arc<Self>, manifest: VoiceManifest, events: Arc<dyn Fn(DownloadEvent) + Send + Sync>) -> Result<(), String>;
    pub fn cancel(&self);                                           // returns at once
    pub fn is_running(&self) -> bool;
    /// Deletes these parts' folders (refused while a download runs, or while a phrase of that
    /// engine is being made: the caller stops speech first).
    pub fn remove(&self, parts: &[&'static Part]) -> Result<(), String>;
}
```

How a part is fetched: refuse `size == 0 || sha256.is_empty()` (`"<part>: not available yet"`);
`HttpClient::download(url, <root>\download\<name>.part, stall 30 s, progress, cancelled)`
[read: `http.rs`]; hash with `sha2` while reading back; wrong size or hash deletes it
(`"<name>: checksum does not match; refused"`); `Payload::File` -> moved into
`<part dir>.new\<name>`; `TarBz2` -> unpacked into `<part dir>.new\` (strip the top folder;
refuse absolute paths, `..`, links and device entries; check `expect`), then `.ready.json`
written, old folder removed and `.new` renamed in (a cancelled or failed part never leaves a
half-made folder; S184). Cancel and every failure delete the `.part` and `.new`. The
`download` folder is removed when the manifest finishes. Progress is one bar over the whole
manifest (bytes of parts already ready are skipped). New dependencies: `tar`, `bzip2`
(section 9).

### 8.3 The manifests to build with (sherpa-onnx route, section 1.1)

All [TO-PIN] values are filled in 8.3a (2026-12-13, D-VOICE-Q3); the text below is how they were to be found:
from the release page, then checked by downloading once and hashing. URLs must name a fixed
release tag (GitHub) or revision (Hugging Face).

| Part id | What | URL [unverified] | Size | sha256 | Licence | Scope |
|---|---|---|---|---|---|---|
| `runtime/sherpa-onnx` | sherpa-onnx shared C API + onnxruntime for Windows x64 | `https://github.com/k2-fsa/sherpa-onnx/releases/download/v<VER>/sherpa-onnx-v<VER>-win-x64-shared.tar.bz2` | TO-PIN (~24.5 MB binaries [unverified]) | TO-PIN | Apache-2.0 (sherpa-onnx), MIT (onnxruntime) [unverified] | Neural |
| `piper/<key>` (16, from 8.4 list; not mike, 8.3a) | sherpa-onnx's converted Piper voice: `<key>.onnx`, `tokens.txt`, `espeak-ng-data/` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-<key>.tar.bz2` | see 8.3a | see 8.3a | the voice's dataset licence from 8.4 + espeak-ng GPL-3.0 | Voice |
| `kokoro/model` | sherpa-onnx's Kokoro v1.0 archive (int8 if offered): `model.onnx`, `voices.bin`, `tokens.txt`, `espeak-ng-data/`, lexicons | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-int8-multi-lang-v1_0.tar.bz2` (or the English-only v1.0 archive if one exists) | TO-PIN (~132 MB per lead's research [unverified]) | TO-PIN | Apache-2.0 (Kokoro) + espeak-ng GPL-3.0 | Engine |

#### 8.3a The pins (filled 2026-12-13 by the lead, D-VOICE-Q3)

Read from GitHub's release metadata (`api.github.com/repos/k2-fsa/sherpa-onnx/releases`, the `size` and `digest` of each asset), not by downloading. These replace every [TO-PIN] in 8.3. `en_US-mike-medium` has no `vits-piper-en_US-mike-medium.tar.bz2` in the `tts-models` release, so it is not offered (16 Piper voices). `tts-models` is a release sherpa-onnx keeps adding to, not a versioned tag: if an archive is ever replaced, its checksum no longer matches and the download owner refuses it (the voice then shows the checksum error), which is the intended guard. The files inside each archive are still [unverified] (they can only be seen after a download; V-PIPER/V-KOKORO check them in the batch build's live test).

| Part id | URL | Size (bytes) | sha256 |
|---|---|---|---|
| `runtime/sherpa-onnx` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.13.8/sherpa-onnx-v1.13.8-win-x64-shared-MD-Release.tar.bz2` | 20494724 | 3e971a04b2e0ba4dfa53d381a006367ce8c9f5f09b4ae00043e9845c2baded22 |
| `piper/en_GB-alba-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-alba-medium.tar.bz2` | 67212349 | fcd45962906933eec4431d3688f7d74aaac8713c87c6717f91fd3b23463aa1a1 |
| `piper/en_GB-aru-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-aru-medium.tar.bz2` | 80309222 | 15b6e7a545d899167a688a054b95730ec8cdfd35d27d00bab1dc5234c4a451a0 |
| `piper/en_GB-cori-high` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-cori-high.tar.bz2` | 115574061 | 42922f07738fcde2e49eed4e959635692f73b933de35a6b7c1010162ff566292 |
| `piper/en_GB-cori-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-cori-medium.tar.bz2` | 67257412 | 49c9a5361bbdd95d7ca9687c4de11e5908481f65e7c7c368960df79949fdac2b |
| `piper/en_GB-vctk-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-vctk-medium.tar.bz2` | 80488085 | abafd35bdab0a72a3c6b947228ae3cccdf3624db83313c77d1abb5cbc75e1f64 |
| `piper/en_US-bryce-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-bryce-medium.tar.bz2` | 67278133 | f35bb77ddecdf229798e850d1c77ded839d4179879be8b90da5f82e7beb538f2 |
| `piper/en_US-joe-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-joe-medium.tar.bz2` | 67169394 | 261b903a1fb2ce621e2b5b14233cd41223c3b9f9590f896c11daee4df22d9bd3 |
| `piper/en_US-john-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-john-medium.tar.bz2` | 67249181 | d90362cfa48e429d3096f644785184446145b6e38216f2eaf4c0601b8aad5a36 |
| `piper/en_US-kathleen-low` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-kathleen-low.tar.bz2` | 67118360 | 3dd0adaf077e19de32876608c3ac3d4a0a46a6f06310cc7a5633b3b47d762cde |
| `piper/en_US-kristin-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-kristin-medium.tar.bz2` | 67259230 | c2206f572df2956c50b1ae3367eebce3853c663e890cba8048cd62b1e4dbe6c7 |
| `piper/en_US-libritts-high` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-libritts-high.tar.bz2` | 131033598 | d9d35056703fd38ed38e95c202a50f603fefdc8a92a7b6332c4f1a41616eac72 |
| `piper/en_US-libritts_r-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-libritts_r-medium.tar.bz2` | 82038311 | 10dc268f3e371696d721486123e2705a9fc1faa113491979fde4d88dba1f1b1c |
| `piper/en_US-ljspeech-high` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-ljspeech-high.tar.bz2` | 115817679 | 00c6408d2409050312193b0d40ae07fde28af7d3d45a56efcc55440db516b935 |
| `piper/en_US-ljspeech-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-ljspeech-medium.tar.bz2` | 67169893 | 3dfb4b759d8be032a4903a9538d128b0fda2a06ab1de6cbc2d93a97e2dd83dba |
| `piper/en_US-norman-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-norman-medium.tar.bz2` | 67203672 | 1f32065d480abe9abc7c7f91442125d0b34c1cc065d1e600466cac408eabf3b8 |
| `piper/en_US-reza_ibrahim-medium` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-reza_ibrahim-medium.tar.bz2` | 67214755 | 025f5702bf39722782937aef5bc4ff9a1ef67fb0f1d0c0952c9c4ead25be19cc |
| `kokoro/model` | `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-int8-multi-lang-v1_0.tar.bz2` | 132353410 | 72c347230107ef8a31098ec4d468a605244beef5f1ed00db97efa13518800653 |

Runtime: v1.13.8 (published 2026-09-10; D-VOICE-RUNTIME: v2.0.0 and later removed espeak-ng (PR #4055) and drop words missing from their lexicon, so the last 1.x is pinned; espeak-ng GPL-3.0 is inside this engine and credited), the `MD-Release` shared build (needs the Visual C++ runtime, which the installer already ships). The archive's contents (`sherpa-onnx-c-api.dll`, `onnxruntime.dll`) and the C API names for v2.0.4 stay [unverified] until the batch build.

#### 8.3b Credits for Help (from each voice's MODEL_CARD at the SC revision `b4e358ff...`)

| Voice | Dataset | Licence |
|---|---|---|
| en_GB-alba-medium | https://datashare.ed.ac.uk/handle/10283/3270 | https://creativecommons.org/licenses/by/4.0/ |
| en_GB-aru-medium | https://www.liverpool.ac.uk/architecture/research/acoustics-research-unit/speech-corpus/ | https://creativecommons.org/licenses/by/4.0/ |
| en_GB-cori-high | https://librivox.org | public domain |
| en_GB-cori-medium | https://librivox.org | public domain |
| en_GB-vctk-medium | https://datashare.ed.ac.uk/handle/10283/3443 | https://creativecommons.org/licenses/by/4.0/ |
| en_US-bryce-medium | (no dataset URL in the card) | public domain |
| en_US-joe-medium | https://github.com/OHF-Voice/voice-datasets | CC0 |
| en_US-john-medium | https://librivox.org | public domain |
| en_US-kathleen-low | https://github.com/rhasspy/dataset-voice-kathleen | CC0 |
| en_US-kristin-medium | https://librivox.org | public domain |
| en_US-libritts-high | http://www.openslr.org/60/ | CC BY 4.0 |
| en_US-libritts_r-medium | http://www.openslr.org/141/ | CC BY 4.0 |
| en_US-ljspeech-high | https://keithito.com/LJ-Speech-Dataset/ | public domain |
| en_US-ljspeech-medium | https://keithito.com/LJ-Speech-Dataset/ | public domain |
| en_US-norman-medium | https://librivox.org | public domain |
| en_US-reza_ibrahim-medium | https://huggingface.co/datasets/mah92/Hedayatfar-Persian-Quran-Audio-Dataset, https://huggingface.co/datasets/mah92/Ibrahim-Walk-English-Quran-Audio-Dataset | CC0 |
| Kokoro (28 voices) | hexgrad/Kokoro-82M (model and voices) | Apache-2.0 |

All Piper archives also carry espeak-ng's data (GPL-3.0); licences/ gets the espeak-ng and sherpa-onnx (Apache-2.0) texts (V-OPTIONS).

Kokoro voices are then `Scope::Voice` with no part of their own (`parts` = runtime + model):
all 28 are ready once the archive is. Offer only the 28 SC voices (8.4) that the archive
contains; a missing one is left out and named in V-KOKORO's report.

Piper voice names and details come from the 8.4 list (licence, speakers); default
`en_US-joe-medium`. Kokoro default `am_michael`. Detail lines like SC [read]: Piper
`"<licence>[ · N speakers] · <size or downloaded>"`, name `"<Name> (<country>, <quality>)"`;
Kokoro `"Apache-2.0 · <size or downloaded>"`, name `"<Name> (US|GB, female|male)"`.

### 8.4 The SC assistant's pinned files (copied exactly from its source; the voice list and Plan B)

Piper [read: `citizen-assistant/app/tts/piper.py`]: `REVISION = "b4e358ffcb232591bf73a540e70f7de528e4174a"`,
`BASE_URL = https://huggingface.co/rhasspy/piper-voices/resolve/{REVISION}/`, file path
`<lang prefix>/<lang>/<name>/<quality>/<key>.onnx` and `.onnx.json` (e.g.
`en/en_US/joe/medium/en_US-joe-medium.onnx`). Licence filter: public domain, CC0 or plain
CC-BY; never NC/SA/ND or unknown. Left out by SC: lessac, amy, alan, danny, kusal,
jenny_dioco, arctic, ryan, hfc_*, semaine, l2arctic, northern/southern_english_*, sam.

| Key | Licence | Speakers | .onnx size | .onnx sha256 | .onnx.json size | .onnx.json sha256 |
|---|---|---|---|---|---|---|
| en_GB-alba-medium | CC-BY-4.0 | 1 | 63201294 | 401369c4a81d09fdd86c32c5c864440811dbdcc66466cde2d64f7133a66ad03b | 4888 | aa965a2f02ecced632c2694e1fc72bbff6d65f265fab567ca945918c73dd89f4 |
| en_GB-aru-medium | CC-BY-4.0 | 12 | 76754097 | 9e74d089a8563f8b2446426d01becb046cd3c3bfbafe1a20fd03a9a79bd82619 | 5048 | 00529fabf0e79f29a9cb10fda5b60f9b7cf80671faac2b316e13af20e7816d5e |
| en_GB-cori-high | public domain | 1 | 114219352 | 470b4dd634c98f8a4850d7626ffc3dfc90774628eeef6605a6dd8f88f30a5903 | 4963 | 9e7fb5b5671612c22f3c81cbe46c1ae87b031a4632bcb509e499dad6f1e2adec |
| en_GB-cori-medium | public domain | 1 | 63531379 | 1899f98e5fb8310154f3c2973f4b8a929ba7245e722b3d3a85680b833d95f10d | 4966 | e262c16d7f192f69d4edd6b4ef8a5915379e67495fcc402f1ab15eeb33da3d36 |
| en_GB-vctk-medium | CC-BY-4.0 | 109 | 76952753 | 4e9fc85ab9009385319fc6bae7f55577f8a2d7ee77fd9159a5500eb6531f41e6 | 6637 | 7f85e6391ed0f7f46e4abd19345929a16be931a0c9945086f96692dce2087fa8 |
| en_US-bryce-medium | public domain | 1 | 63531379 | dc9caa6c313199ffb5ac698b6e542fa6cba388aeaf2731e25262e33b9810aef1 | 4966 | 7ceb1bc4af6d4e41b6d1edbb86c67e91e01eaa71f66db4cd0ae92ac704d415be |
| en_US-joe-medium | CC0 | 1 | 63201294 | 58afce0321b8d9c46d7cdf9c16500cc55a793b4220212dba6b70fb788b3baf06 | 4794 | 3d6d5410b3795cb1950595247ef8f06190719e6fdbfa3a2356d8ec368e1aad33 |
| en_US-john-medium | public domain | 1 | 63531379 | 789c6c875726e627ddee93d51d8727859abe9c091c3d141591f4b83c2072e988 | 4965 | af60f177b6b550f3d7a302720c0fb89e7f94a82b5dca464775ef63b1c69ba09a |
| en_US-kathleen-low | CC0 | 1 | 63104526 | 87adf17f5326bc0782282147a8b9788406236245f0f9b0e68dacb651bc1de8b6 | 4169 | 39ebab88416edce0f63781754651788620cb97b9bb73ddf3c01f28e29a648feb |
| en_US-kristin-medium | public domain | 1 | 63531379 | 5849957f929cbf720c258f8458692d6103fff2f0e3d3b19c8259474bb06a18d4 | 4968 | 5681426d4aead22195de70531eeeeddb46493cfaffc5764b2ea3db73428b651c |
| en_US-libritts-high | CC-BY-4.0 | 904 | 136673811 | 9127a559e11603f10b366d1a20ac7426826081dbc521de4c2420c57728d73f0f | 20163 | 2efdc6d7f954588b8180132cbd9b8001933fdd00932c92bc92fd0d2028a9eb3d |
| en_US-libritts_r-medium | CC-BY-4.0 | 2306 | 78580914 | 10bb85e071d616fcf4071f369f1799d0491492ab3c5d552ec19fb548fac13195 | 20123 | b471dc60d2d8335e819c393d196d6fbf792817f40051257b269878505bc9afb3 |
| en_US-ljspeech-high | public domain | 1 | 114199011 | 5d4f08ba6a2a48c44592eed3ce56bf85e9de3dd4e20df90541ae68a8310c029a | 4970 | 7e1f4634af596d83cca997fb7a931ba80b70f8a316a2655ee69c55365e0ace14 |
| en_US-ljspeech-medium | public domain | 1 | 63531379 | 6f52a751e2349abe7a76735eb09dc1875298c77ea2342ffd2fef79ff81b87f22 | 4972 | 141d612cc0a95ed7efc1ca936b845c2364967f2e9217c5dbfcf69fc4d6c65860 |
| en_US-mike-medium | CC0 | 1 | 63221984 | 3157e69e2c580cab297483f4b301ee975a4590c17d35a9757e33347d0e90fae2 | 5439 | 0a2538c0b1e06a6cab7c46b97c79abd5e6a34a6c05b74b9376874c7099d81dad |
| en_US-norman-medium | public domain | 1 | 63531379 | b9739443232a80a59c7d18810dd856899bf16a7964725f5ab81ea49b1351cb71 | 4968 | 6c2db7f558a4a8deb9fe822583c1c5105f6c4e834dd0f9de8ad17a888ee9fe1d |
| en_US-reza_ibrahim-medium | CC0 | 1 | 63511038 | 99f0c31464a2120831ca87d079e10a9a2b3e426cc1ee662d80ff9042df15cd3c | 4976 | 465ddf1702917fe617b7d69ed81301d6a2f39f083a754bd1cf6db8955d09a381 |

SC's Piper credit note [read]: "Voices: public domain, CC0 or CC-BY 4.0 (credit: the dataset
authors listed on huggingface.co/rhasspy/piper-voices)". The per-voice dataset authors must be
read from each voice's MODEL_CARD for Help (question 4).

Kokoro [read: `citizen-assistant/app/tts/kokoro.py`]: `REVISION = "1939ad2a8e416c0acfeecc08a694d14ef25f2231"`,
`BASE_URL = https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX/resolve/{REVISION}/`,
sample rate 24000, default `am_michael`. Model: `onnx/model_quantized.onnx` saved as
`kokoro-v1.0-int8.onnx`, 92361116 bytes,
sha256 `fbae9257e1e05ffc727e951ef9b9c98418e6d79f1c9b6b13bd59f5c9028a1478`. Voices:
`voices/<name>.bin`, each 522240 bytes (Apache-2.0); accent `a` = US (`en-us`), `b` = GB
(`en-gb`); gender `f`/`m`. **28 voices** (the study said 29; SC's dict has 28):

| Voice | sha256 |
|---|---|
| af_alloy | c4a6b876047fd7fb472edf4ebd63cfac7c3b958a7cae7c106e8f038ca6308c45 |
| af_aoede | 4a004c33430762e2461eedb2013fad808ef4ab3121f5300f554476caf58d8361 |
| af_bella | f69d836209b78eb8c66e75e3cda491e26ea838a3674257e9d4e5703cbaf55c8b |
| af_heart | d583ccff3cdca2f7fae535cb998ac07e9fcb90f09737b9a41fa2734ec44a8f0b |
| af_jessica | a240a5e3c15b43563d6e923bdca8ef5613a23471d9b77653694012435df23bd8 |
| af_kore | 9be5221b6a941c04b561959b8ff0b06e809444dcc4ab7e75a7b23606f691819e |
| af_nicole | cd2191ab31b914ed7b318416b0e4440fdf392ddad9106a060819aa600a64f59a |
| af_nova | 18778272caa0d0eebaea251c35fd635f038434f9eee5e691d02a174bd328414f |
| af_river | 00a2bcf82b1d86e8f19902ede58c65ccf6c0e43b44b7d74fad54e5d8933c9c30 |
| af_sarah | 4409fbc125afabacc615d94db5398d847006a737b0247d6892b7a9a0007a2f0a |
| af_sky | 4435255c9744f3f31659e0d714ab7689bf65d9e77ec1cce060f083912614f0b9 |
| am_adam | 162b035ed91cfc48b6046982184c645f72edcdd1b82843347f605d7bf7b15716 |
| am_echo | 3968b92c3c4cd1c4416dbded36c13eaa388a90d5788d02a13e4d781f5f8cf3c3 |
| am_eric | e8b5be17edd1e3636901ce7598baafe2dc8dd8ff707a0c23bf9e461add7e2832 |
| am_fenrir | c27989f741f7ee34d273a39d8a595cc0837d35f5ced9a29b7cc162614616df43 |
| am_liam | 52403be32fd047c6a44517cb0bcd6b134f2a18baa73e70ef41651e0eab921ade |
| am_michael | 1d1f21dd8da39c30705cd4c75d039d265e9bc4a2a93ed09bc9e1b1225eb95ba1 |
| am_onyx | da5d135b424164916d75a68ffb4c2abce3d7d5ccc82dd1ee6cf447ce286145e6 |
| am_puck | fcf73c989033e9233e0b98713eca600c8c74dcc1614b37009d5450ff4a2274a0 |
| am_santa | 61150cf726ab6c5ed7a99f90a304f91f5a72c00c592e89ec94e5df11c319227a |
| bf_alice | 08afa6ba24da61ea5e8efa139e5aadc938d83f0a6da5a900adaf763ac1da5573 |
| bf_emma | 669fe0647f9dd04fcab92f1439a40eeb4c8b4ab1f82e4996fe3d918ce4a63b73 |
| bf_isabella | 3754352c4aaa46d17f27654ab7518d65b62ad6163a0f55a5f4330c2da2c4e94f |
| bf_lily | 5e0ee32ebe64a467124976b14e69590746f1c4ce41a12b587a50c862edfea335 |
| bm_daniel | 6b3194bbceffb746733cbc22c8f593dd44e401a71d53895a2dca891bc595a1e8 |
| bm_fable | f889083196807b4adb15e9204252165f503b8d33d3982e681c52443c49d798f1 |
| bm_george | c4b235a4c1f2cd3b939fed08b899ce9385638b763f7b73a59616c4fc9bd6c9bc |
| bm_lewis | b8f671cef828c30e66fdf0b0756a76bba58f6bb3398cbbf27058642acbcedb97 |

Plan B's espeak-ng (SC's PyPI wheel; would need the DLL and data inside it [unverified]):
`espeakng_loader-0.2.4-py3-none-win_amd64.whl`, 9437292 bytes,
sha256 `41f1e08ac9deda2efd1ea9de0b81dab9f5ae3c4b24284f76533d0a7b1dd7abd7` [read: addons.py].
Plan B has no pin for `onnxruntime.dll` (SC ships its own) [TO-PIN].

## 9. Crates, files and dependencies

| Crate | Files (owner) |
|---|---|
| `gremlin_core` | `src/voice.rs`, `src/voice/tests.rs` (V-CORE); `src/voice/piper_voices.rs` (V-PIPER); `src/voice/kokoro_voices.rs` (V-KOKORO); `src/voice/edge_voices.rs` (V-EDGE); `src/lib.rs` one line, `src/output.rs`, `src/settings_registry/table.rs` + `tests.rs` (V-CORE) |
| `gremlin_os_win` | `src/speech.rs`, `src/speech/tests.rs`, `src/speech/winrt.rs`, `src/speech/audio_out.rs` (V-CORE; `speech.rs` declares `pub mod audio_out, winrt, neural, piper, kokoro, edge;`); `src/speech/neural.rs`, `src/speech/piper.rs` (V-PIPER); `src/speech/kokoro.rs` (V-KOKORO); `src/speech/edge.rs`, `src/speech/edge/protocol.rs`, `src/http/websocket.rs`, `src/http.rs` (two additions) (V-EDGE); `src/voice_downloads.rs`, `src/voice_downloads/tests.rs` (V-DOWNLOAD); `src/lib.rs` one line `pub mod voice_downloads;` (V-CORE) |
| `gremlin_ui` | `src/backends/voice_settings.rs` (+ `voice_settings/tests.rs`), `src/voice_settings_model.rs` (cxx-qt), registration lines in the ui crate's module list and C++ include/`.cpp` for the new QObject, `src/backends/options_window/layout.rs`, `src/backends/options_window.rs` (the `Speech` trait removed), `src/options_window_model.rs` + `src/options_window.rs` + `options_window.cpp` + `include/gremlin_ui_options_window.h` (TTSVoiceSelectionModel removed) (V-OPTIONS) |
| `gremlin_app` | `src/options_host.rs` (+ tests), `src/runtime/hosts.rs` (V-CORE) |
| QML / Help | `qml/OptionVoiceSettings.qml`, `qml/OptionVoiceSettingsPointer.qml` (new), `qml/OptionTTSVoiceSelection.qml` (deleted), `qml/help/*.js` (Voice Settings topic, Text to Speech note, credits), `licenses/` new texts (V-OPTIONS) |
| Goldens | `test/golden_files/settings_registry_expected.json` (V-CORE), `test/golden_files/options_backend.json` (V-OPTIONS) |
| Cargo | `native/Cargo.toml` and `native/crates/os_win/Cargo.toml` (V-CORE only; adds every dependency below so nobody else edits them) |

Dependencies (V-CORE adds them to the workspace and os_win; each [unverified] for version,
licence and Windows build):
- `tar` (MIT/Apache-2.0) and `bzip2` (MIT/Apache-2.0; prefer its pure-Rust backend feature,
  `libbz2-rs-sys`, so no C build [unverified feature name]) for V-DOWNLOAD.
- `libloading` already in the workspace [read: `native/Cargo.toml`]; add it to os_win.
- `windows` features: `Win32_Networking_WinHttp` and `Win32_System_Threading` are already on
  [read]; the WebSocket functions are in `Win32_Networking_WinHttp` [unverified].
- Nothing for MP3/PCM: rodio already has `mp3` and `wav` [read].
- No `ort`, no `msedge-tts`, no Python.

## 10. The Options section (owner V-OPTIONS; app side V-CORE)

Layout (`layout.rs`): section **Voice Settings** between Actions and Profiles with one group
"" holding one custom row `("voice", "general", "voice-settings")` ->
`file:///qml:OptionVoiceSettings.qml`, description "Engine, voice, speed and volume for every
Text to Speech action." HIDDEN gains the five `voice/general/*` keys; HOME_OF gains
`("voice", "Voice Settings")`. Actions › Text to Speech: the row becomes
`("action", "text-to-speech", "voice-settings-pointer")` ->
`file:///qml:OptionVoiceSettingsPointer.qml`, description "Voice settings are in Voice
Settings.", a button that opens the section (01 S202). The ROWS list in `options_host.rs`
(V-CORE) gets both rows and loses `voice-selection`.

The trait the ui backend asks of the program (replaces `Speech` [read]; in
`ui/src/backends/voice_settings.rs`, written by V-OPTIONS; implemented in `options_host.rs`
`ProgramVoice` by V-CORE; test mode: two made-up Windows voices, no engine, no downloads):

```rust
pub enum Choice { Done, NeedsConfirm(String) }

pub trait VoicePanel: Send + Sync {
    fn engines(&self) -> Vec<EngineRow>;               // EngineRow { id, label, online, needs_files, download_bytes }
    fn voices(&self, engine: EngineId) -> Vec<VoiceInfo>;
    fn plan(&self, engine: EngineId, voice_id: &str) -> Option<DownloadPlan>; // None = nothing to download
    fn start_download(&self, engine: EngineId, voice_id: &str, events: Arc<dyn Fn(DownloadEvent) + Send + Sync>) -> Result<(), String>;
    fn cancel_download(&self);
    fn remove(&self, engine: EngineId, voice_id: &str) -> Result<(), String>;
    fn test_voice(&self, done: Arc<dyn Fn(Result<(), String>) + Send + Sync>); // toggles: stops a running test
    fn is_testing(&self) -> bool;
    fn note(&self, engine: EngineId) -> String;        // licence/online line or the last fallback reason
    fn settings_changed(&self, settings: VoiceSettings); // -> SpeechHost::apply_settings
}
```

The backend reads and writes the five keys through the config owner (so History records them
with the Options names, 01 S34) and owns the confirm step: `choose_engine(Edge)` with
`online_confirmed == false` returns `Choice::NeedsConfirm(ONLINE_CONFIRM_TEXT)`;
`confirm_online(true|false)`.

`VoiceSettingsModel` (cxx-qt QObject; QML type `VoiceSettingsModel`), the panel's slots:

| Property / call | Meaning |
|---|---|
| `engineNames` (list), `engineIndex` (rw) | Engine row; names = `EngineId::label` + " · <size> to download" when files are missing |
| `voiceNames`, `voiceDetails` (lists), `voiceIndex` (rw) | Voice row and its detail line; "(default)" appended when the saved voice fell back |
| `speed` (rw, 0.5-2.0, saved on release), `volume` (rw, 0-100, saved on release) | Speed / Volume sliders ("1.25x", "80%") |
| `downloadVisible`, `downloadText` ("Download (63 MB)"), `downloadDetail` ("From huggingface.co · CC0"), `downloading`, `progress` (0..1), `removeVisible` | Download / Cancel / Remove row |
| `testing` | Test voice button reads **Stop** while true |
| `note`, `noteWarn` | grey note line (warning colour for errors) |
| `confirmText` | non-empty while the online confirm dialog must show |
| `chooseEngine(i)`, `chooseVoice(i)`, `download()`, `cancelDownload()`, `remove()`, `testVoice()`, `confirmOnline(bool)`, `refresh()` | the actions; events from other threads reach the model on the main thread |

Engine list labels (`EngineId::label`): "Windows voices (built in, offline)", "Piper (offline,
download)", "Kokoro (offline, download, uses more processor time)", "Microsoft online (online:
sends each phrase to Microsoft)". Note lines: Windows "Voices installed in Windows. Nothing is
downloaded or sent."; Piper "Runs on this PC. Voices are public domain, CC0 or CC-BY 4.0
(credits in Help). espeak-ng is GPL-3.0."; Kokoro "Runs on this PC and uses more processor
time. Model and voices Apache-2.0; espeak-ng GPL-3.0."; Microsoft online "Online: every phrase
is sent to Microsoft. If it fails, a Windows voice speaks." A fallback or error replaces the
note while it applies.

## 11. The agent split

| Agent | Files (only these) | Job | Why parallel |
|---|---|---|---|
| V-CORE | core `voice.rs`, `voice/tests.rs`, `lib.rs`, `output.rs`, `settings_registry/table.rs` + `tests.rs`, golden `settings_registry_expected.json`; os_win `speech.rs`, `speech/tests.rs`, `speech/winrt.rs`, `speech/audio_out.rs`, `lib.rs` line; app `options_host.rs` (+ tests), `runtime/hosts.rs`; both `Cargo.toml` | types, settings keys, Prosody rules, host engine choice + fallback + Test voice, shared player, Windows engine on the new trait, wiring of every factory and the panel trait | owns every shared file; others work to sections 2-8 |
| V-DOWNLOAD | os_win `voice_downloads.rs`, `voice_downloads/tests.rs` | the one download owner (8.2), tar.bz2 unpacking, checksum, cancel, remove; tests over a fake transport (a local file server is not allowed: use an injected `Fetch` seam) | own files; uses only `Part`/`VoiceManifest` from 8.1 |
| V-PIPER | os_win `speech/neural.rs`, `speech/piper.rs`; core `voice/piper_voices.rs` | sherpa-onnx loader and `NeuralFactory` (6), Piper voices (8.3/8.4) | own files; Kokoro waits on nothing but the `neural.rs` signatures in section 6 |
| V-KOKORO | os_win `speech/kokoro.rs`; core `voice/kokoro_voices.rs` | Kokoro voices over `NeuralVoices` (6, 8.3, 8.4) | own files; written to the section 6 signatures |
| V-EDGE | os_win `speech/edge.rs`, `speech/edge/protocol.rs`, `http/websocket.rs`, `http.rs` (two additions); core `voice/edge_voices.rs` | Microsoft online engine, WebSocket, voice list cache, fallback list (7) | own files |
| V-OPTIONS | ui `backends/voice_settings.rs` (+ tests), `voice_settings_model.rs`, the ui registration lines, `backends/options_window/layout.rs`, `backends/options_window.rs`, TTSVoiceSelectionModel removal files; `qml/OptionVoiceSettings.qml`, `qml/OptionVoiceSettingsPointer.qml`, `qml/OptionTTSVoiceSelection.qml` (delete); `qml/help/*.js`; `licenses/*`; golden `options_backend.json` | the Options section, the confirm dialog, the pointer, Help topic and credits (S192) | ui/QML/Help only; talks to the program only through `VoicePanel` |

Six agents (the cap is 6). If fewer are wanted, V-OPTIONS folds into V-CORE (same branch
order, longer). Left out: spec and map (done in this commit; later map changes by the lead
from the reports); the [TO-PIN] values (need network; question 3); the listening test (the
user, after the batch build). Each branch alone may not compile (V-CORE declares the modules
the others write); the batch builder merges all six and builds once.

## 12. What must be checked ([unverified]) and open questions

Before or during the build (who checks):
1. sherpa-onnx licence (Apache-2.0?), the Windows x64 **shared** release archive name, that it
   holds `sherpa-onnx-c-api.dll` + `onnxruntime.dll`, and its size (lead, with network, before
   pinning).
2. Whether the official `sherpa-onnx` Rust crate can load the library at run time; if yes
   V-PIPER may use it (batch builder / V-PIPER from the crate's docs).
3. The C API names and structs used by `neural.rs` (`SherpaOnnxCreateOfflineTts`,
   `SherpaOnnxOfflineTtsGenerate[WithCallback]`, the VITS and Kokoro model config fields,
   `SherpaOnnxDestroyOfflineTtsGeneratedAudio`) against `c-api.h` of the pinned version
   (V-PIPER writes to the header text the lead provides; batch build proves it).
4. The archive names and layouts: `vits-piper-<key>.tar.bz2` for each of the 17 SC voices
   (do all 17 exist?), `kokoro-*-v1_0` (int8? English-only?), the files inside, whether
   Kokoro v1.0 needs `lexicon-us-en.txt` etc., and the speaker order of the 28 voices in
   `voices.bin` (lead/V-KOKORO from sherpa-onnx docs).
5. That the sherpa-onnx Piper archives are the rhasspy voices unchanged except metadata (so
   the SC licence check still holds) (lead from sherpa-onnx's conversion scripts).
6. Whether `generate` can be cancelled mid-phrase (callback returning 0) (V-PIPER).
7. `tar` + `bzip2` crate versions, licences, and the pure-Rust bzip2 backend feature
   (batch builder).
8. WinHTTP WebSocket functions in the `windows` crate feature set, and that WinHTTP's
   WebSocket works with the Edge endpoint's TLS (V-EDGE; a hand test).
9. The Edge protocol today: endpoint, `TrustedClientToken`, `Sec-MS-GEC` algorithm and
   `Sec-MS-GEC-Version`, frame format; the voice-list URL (V-EDGE from edge-tts / msedge-tts
   source text the lead provides; a hand test by the user).
10. ~~The Edge service's terms of use for a released program~~ Settled 2026-12-13 (D-VOICE-MS-TERMS): the user allows it; the SC assistant already ships it.
11. CPU and first-phrase time of Kokoro/Piper on a game PC (user, live test).
12. Whether WinRT's voice list misses voices the user has (decision 8a: "check WinRT list
    first"; the user, about 5 min, before deciding SAPI later).

Questions for the lead/user (not decided here):
1. "when selected it downloads the model": this contract follows the SC assistant (choosing
   shows the Download row with the size; the click starts it). The other reading is that
   choosing a voice starts the download at once (still with size shown and Cancel). The spec
   (09 S183) says click; change it if the user meant at once.
2. The settings golden `settings_registry_expected.json` is a frozen Python reference; the
   approved 9a replaces the key, so V-CORE edits it by hand. OK?
3. Who pins the [TO-PIN] values (network needed; agents have none): the lead, or a
   network-allowed agent, before the batch build.
4. Credits text for Help: each CC-BY voice's dataset authors from its MODEL_CARD (network).
5. The Kokoro count is 28, not 29 (SC's dict has 28; the study and D-VOICE-SETTINGS said 29).
   09 S186 says 28. A fact correction, not a behaviour change; tell the user.
