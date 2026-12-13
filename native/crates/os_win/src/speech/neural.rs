// SPDX-License-Identifier: GPL-3.0-only

//! The shared neural engine for Piper and Kokoro (contract section 6): our own thin binding
//! over sherpa-onnx's C API, loaded at run time with `libloading` from the downloaded runtime
//! folder (the installer ships no sherpa-onnx), and the engine shell both voice sets use.
//!
//! The C API this binds, read from sherpa-onnx v1.13.8's header, the pinned runtime
//! (D-VOICE-RUNTIME; `SHERPA_RUNTIME` in core `voice.rs`):
//! <https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v1.13.8/sherpa-onnx/c-api/c-api.h>,
//! defaults from <https://raw.githubusercontent.com/k2-fsa/sherpa-onnx/v1.13.8/sherpa-onnx/c-api/c-api.cc>.
//!
//! - `const SherpaOnnxOfflineTts *SherpaOnnxCreateOfflineTts(const SherpaOnnxOfflineTtsConfig *config);`
//!   (NULL on a configuration error)
//! - `void SherpaOnnxDestroyOfflineTts(const SherpaOnnxOfflineTts *tts);`
//! - `int32_t SherpaOnnxOfflineTtsSampleRate(const SherpaOnnxOfflineTts *tts);`
//! - `int32_t SherpaOnnxOfflineTtsNumSpeakers(const SherpaOnnxOfflineTts *tts);`
//! - `const SherpaOnnxGeneratedAudio *SherpaOnnxOfflineTtsGenerateWithConfig(const SherpaOnnxOfflineTts *tts,
//!   const char *text, const SherpaOnnxGenerationConfig *config,
//!   SherpaOnnxGeneratedAudioProgressCallbackWithArg callback, void *arg);` (the header's
//!   preferred call; the older `...GenerateWithProgressCallbackWithArg` is deprecated there;
//!   a NULL callback is allowed)
//! - `typedef int32_t (*SherpaOnnxGeneratedAudioProgressCallbackWithArg)(const float *samples,
//!   int32_t n, float p, void *arg);` "Return 1 to continue generation. Return 0 to stop
//!   early." (so a phrase can be cancelled mid-way: contract 12 item 6)
//! - `void SherpaOnnxDestroyOfflineTtsGeneratedAudio(const SherpaOnnxGeneratedAudio *p);`
//! - `const char *SherpaOnnxGetVersionStr();` (logged once when the runtime loads)
//!
//! The structs, field for field in the header's order (all `const char *` unless said):
//! `SherpaOnnxOfflineTtsVitsModelConfig { model, lexicon, tokens, data_dir, float noise_scale,
//! float noise_scale_w, float length_scale, dict_dir }`; `...MatchaModelConfig { acoustic_model,
//! vocoder, lexicon, tokens, data_dir, float noise_scale, float length_scale, dict_dir }`;
//! `...KokoroModelConfig { model, voices, tokens, data_dir, float length_scale, dict_dir,
//! lexicon, lang }`; `...KittenModelConfig { model, voices, tokens, data_dir, float
//! length_scale }` (v1.13.8: five fields; v2.x added `lexicon`); `...ZipvoiceModelConfig {
//! tokens, encoder, decoder, vocoder, data_dir, lexicon, float feat_scale, float t_shift, float
//! target_rms, float guidance_scale }`; `...PocketModelConfig { lm_flow, lm_main, encoder,
//! decoder, text_conditioner, vocab_json, token_scores_json, int32_t
//! voice_embedding_cache_capacity }`; `...SupertonicModelConfig { duration_predictor,
//! text_encoder, vector_estimator, vocoder, tts_json, unicode_indexer, voice_style }`;
//! `SherpaOnnxOfflineTtsModelConfig { vits, int32_t num_threads, int32_t debug, provider,
//! matcha, kokoro, kitten, zipvoice, pocket, supertonic }`; `SherpaOnnxOfflineTtsConfig { model,
//! rule_fsts, int32_t max_num_sentences, rule_fars, float silence_scale }`;
//! `SherpaOnnxGeneratedAudio { const float *samples, int32_t n, int32_t sample_rate }`;
//! `SherpaOnnxGenerationConfig { float silence_scale, float speed, int32_t sid, const float
//! *reference_audio, int32_t reference_audio_len, int32_t reference_sample_rate,
//! reference_text, int32_t num_steps, extra }` (v1.13.8: nine fields; v2.x added six).
//! A zero field takes the library's default (`SHERPA_ONNX_OR(x, default)` in c-api.cc:
//! noise_scale 0.667, noise_scale_w 0.8, length_scale 1.0, provider "cpu",
//! max_num_sentences 1, silence_scale 0.2, speed 1.0), so everything not set here is zero.
//! The layouts are pinned by `layouts_match_the_v1_13_8_header` below.
//!
//! sherpa-onnx v2.x is not supported by these layouts: it removed espeak-ng (PR #4055,
//! `data_dir` "Ignored since v2.0.0") and grew the Kitten and Generation structs.

use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use gremlin_core::sync::lock;
use gremlin_core::threads;
use gremlin_core::voice::{EngineId, Utterance, VoiceInfo, SHERPA_RUNTIME};
use libloading::os::windows::Library;
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
};

use super::audio_out::{self, Clip, Generation};
use super::{EngineFactory, EngineHooks, SpeechEngine};
use crate::voice_downloads::VoiceDownloads;

/// The C API library's file name.
pub const DLL_NAME: &str = "sherpa-onnx-c-api.dll";

/// One CPU thread for synthesis (the SC assistant's `ONNX_THREADS = 1`; S191).
pub const ONNX_THREADS: i32 = 1;

/// The error text of a phrase that was stopped or replaced while it was being made.
pub const CANCELLED: &str = "cancelled";

/// How long a new phrase waits for the phrase before it to let go of the model (S191: bounded
/// waits). The older phrase was cancelled when the new one began and stops at its next chunk;
/// what cannot be cut short is a model load (Kokoro's 132 MB archive, first phrase). 12 s is the
/// time S191 gives a Microsoft phrase before it gives up, so every engine gives up on a stuck
/// phrase at the same point; past it the phrase goes to `on_failed` (a Windows voice speaks it).
pub const MODEL_WAIT: Duration = Duration::from_secs(12);

/// The error text of a phrase that waited [`MODEL_WAIT`] for the model in vain.
pub const MODEL_BUSY: &str = "an earlier phrase is still being made";

// ---- The C structs (v1.13.8) --------------------------------------------------------------------

type Text = *const c_char;

#[repr(C)]
struct VitsConfig {
    model: Text,
    lexicon: Text,
    tokens: Text,
    data_dir: Text,
    noise_scale: f32,
    noise_scale_w: f32,
    length_scale: f32,
    dict_dir: Text,
}

#[repr(C)]
struct MatchaConfig {
    acoustic_model: Text,
    vocoder: Text,
    lexicon: Text,
    tokens: Text,
    data_dir: Text,
    noise_scale: f32,
    length_scale: f32,
    dict_dir: Text,
}

#[repr(C)]
struct KokoroConfig {
    model: Text,
    voices: Text,
    tokens: Text,
    data_dir: Text,
    length_scale: f32,
    dict_dir: Text,
    lexicon: Text,
    lang: Text,
}

#[repr(C)]
struct KittenConfig {
    model: Text,
    voices: Text,
    tokens: Text,
    data_dir: Text,
    length_scale: f32,
}

#[repr(C)]
struct ZipvoiceConfig {
    tokens: Text,
    encoder: Text,
    decoder: Text,
    vocoder: Text,
    data_dir: Text,
    lexicon: Text,
    feat_scale: f32,
    t_shift: f32,
    target_rms: f32,
    guidance_scale: f32,
}

#[repr(C)]
struct PocketConfig {
    lm_flow: Text,
    lm_main: Text,
    encoder: Text,
    decoder: Text,
    text_conditioner: Text,
    vocab_json: Text,
    token_scores_json: Text,
    voice_embedding_cache_capacity: i32,
}

#[repr(C)]
struct SupertonicConfig {
    duration_predictor: Text,
    text_encoder: Text,
    vector_estimator: Text,
    vocoder: Text,
    tts_json: Text,
    unicode_indexer: Text,
    voice_style: Text,
}

#[repr(C)]
struct TtsModelConfig {
    vits: VitsConfig,
    num_threads: i32,
    debug: i32,
    provider: Text,
    matcha: MatchaConfig,
    kokoro: KokoroConfig,
    kitten: KittenConfig,
    zipvoice: ZipvoiceConfig,
    pocket: PocketConfig,
    supertonic: SupertonicConfig,
}

#[repr(C)]
struct TtsConfig {
    model: TtsModelConfig,
    rule_fsts: Text,
    max_num_sentences: i32,
    rule_fars: Text,
    silence_scale: f32,
}

#[repr(C)]
struct GeneratedAudio {
    samples: *const f32,
    n: i32,
    sample_rate: i32,
}

#[repr(C)]
struct GenerationConfig {
    silence_scale: f32,
    speed: f32,
    sid: i32,
    reference_audio: *const f32,
    reference_audio_len: i32,
    reference_sample_rate: i32,
    reference_text: Text,
    num_steps: i32,
    extra: Text,
}

/// The opaque `SherpaOnnxOfflineTts`.
type Tts = c_void;

type ProgressFn = unsafe extern "C" fn(*const f32, i32, f32, *mut c_void) -> i32;
type CreateFn = unsafe extern "C" fn(*const TtsConfig) -> *const Tts;
type DestroyFn = unsafe extern "C" fn(*const Tts);
type IntOfFn = unsafe extern "C" fn(*const Tts) -> i32;
type GenerateFn = unsafe extern "C" fn(
    *const Tts,
    *const c_char,
    *const GenerationConfig,
    Option<ProgressFn>,
    *mut c_void,
) -> *const GeneratedAudio;
type DestroyAudioFn = unsafe extern "C" fn(*const GeneratedAudio);
type VersionFn = unsafe extern "C" fn() -> *const c_char;

// ---- The runtime ------------------------------------------------------------------------------

/// The sherpa-onnx C API, loaded from the downloaded runtime folder (libloading).
pub struct NeuralRuntime {
    create: CreateFn,
    destroy: DestroyFn,
    sample_rate: IntOfFn,
    num_speakers: IntOfFn,
    generate: GenerateFn,
    destroy_audio: DestroyAudioFn,
    version: String,
    /// Keeps the functions above valid; the runtime is kept for the whole process.
    _library: Library,
}

/// The one runtime of the process, once it loaded.
static RUNTIME: Mutex<Option<Arc<NeuralRuntime>>> = Mutex::new(None);

/// Where the DLL may be in the unpacked archive (`<top>/{bin,lib,include}`, which of `lib`
/// and `bin` holds it is unverified): `lib`, then `bin`, then the folder itself.
fn dll_candidates(dir: &Path) -> [PathBuf; 3] {
    [
        dir.join("lib").join(DLL_NAME),
        dir.join("bin").join(DLL_NAME),
        dir.join(DLL_NAME),
    ]
}

/// The first candidate that exists.
fn find_dll(dir: &Path, exists: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    dll_candidates(dir).into_iter().find(|p| exists(p))
}

/// A function of the library, copied out of its symbol.
///
/// SAFETY (caller): `T` must be the function's true C signature.
unsafe fn symbol<T: Copy>(library: &Library, name: &str) -> Result<T, String> {
    // SAFETY: the caller names the true signature; the symbol stays valid while `library`
    // is loaded, and the runtime keeps it loaded for the process.
    unsafe { library.get::<T>(name) }
        .map(|s| *s)
        .map_err(|e| format!("the speech runtime has no {name}: {e}"))
}

impl NeuralRuntime {
    /// Loads `<dir>/{lib,bin}/sherpa-onnx-c-api.dll` (and its onnxruntime.dll beside it)
    /// once per process; later calls return the same runtime. A failure is not kept, so a
    /// later call (after a download) tries again. Err text is shown in the note line.
    pub fn load(dir: &Path) -> Result<Arc<NeuralRuntime>, String> {
        let mut slot = lock(&RUNTIME);
        if let Some(runtime) = slot.as_ref() {
            return Ok(Arc::clone(runtime));
        }
        let path = find_dll(dir, &|p| p.is_file())
            .ok_or_else(|| format!("the speech runtime is not downloaded ({DLL_NAME} missing)"))?;
        // The DLL's own folder is searched for onnxruntime.dll; the default folders (the
        // program's and System32, `dll_search.rs`) for the C runtime the installer ships.
        let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR.0 | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS.0;
        // SAFETY: a full path to the pinned, checksum-checked sherpa-onnx DLL; loading it
        // runs only its (and onnxruntime's) DllMain.
        let library = unsafe { Library::load_with_flags(path.as_os_str(), flags) }
            .map_err(|e| format!("the speech runtime could not be loaded: {e}"))?;
        // SAFETY: each type is the prototype from the v1.13.8 header (module comment).
        let runtime = unsafe {
            let version: VersionFn = symbol(&library, "SherpaOnnxGetVersionStr")?;
            let text = version();
            let version = if text.is_null() {
                String::new()
            } else {
                CStr::from_ptr(text).to_string_lossy().into_owned()
            };
            NeuralRuntime {
                create: symbol(&library, "SherpaOnnxCreateOfflineTts")?,
                destroy: symbol(&library, "SherpaOnnxDestroyOfflineTts")?,
                sample_rate: symbol(&library, "SherpaOnnxOfflineTtsSampleRate")?,
                num_speakers: symbol(&library, "SherpaOnnxOfflineTtsNumSpeakers")?,
                generate: symbol(&library, "SherpaOnnxOfflineTtsGenerateWithConfig")?,
                destroy_audio: symbol(&library, "SherpaOnnxDestroyOfflineTtsGeneratedAudio")?,
                version,
                _library: library,
            }
        };
        log::info!(target: "system", "Speech runtime sherpa-onnx {} loaded", runtime.version);
        let runtime = Arc::new(runtime);
        *slot = Some(Arc::clone(&runtime));
        Ok(runtime)
    }

    /// The library's version text (`SherpaOnnxGetVersionStr`).
    pub fn version(&self) -> &str {
        &self.version
    }
}

// ---- One model --------------------------------------------------------------------------------

/// What a voice set hands the engine to load.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelConfig {
    /// sherpa-onnx VITS config for a Piper archive.
    Piper {
        model: PathBuf,
        tokens: PathBuf,
        data_dir: PathBuf,
    },
    /// sherpa-onnx Kokoro config: model, voices.bin, tokens, espeak-ng-data, lexicon(s), lang.
    Kokoro {
        model: PathBuf,
        voices: PathBuf,
        tokens: PathBuf,
        data_dir: PathBuf,
        lexicon: Vec<PathBuf>,
        lang: String,
    },
}

/// The C strings a config points at; kept alive until the create call returns.
#[derive(Default)]
struct Strings(Vec<CString>);

impl Strings {
    fn text(&mut self, text: &str) -> Result<Text, String> {
        let c = CString::new(text).map_err(|_| format!("{text:?} has a NUL character"))?;
        let ptr = c.as_ptr();
        self.0.push(c);
        Ok(ptr)
    }

    fn path(&mut self, path: &Path) -> Result<Text, String> {
        let text = path
            .to_str()
            .ok_or_else(|| format!("{} is not valid text", path.display()))?;
        self.text(text)
    }
}

/// Several lexicon files are one comma-separated value (sherpa-onnx's Kokoro page:
/// `--kokoro-lexicon=./lexicon-us-en.txt,./lexicon-zh.txt`).
fn lexicon_list(files: &[PathBuf]) -> Result<String, String> {
    let mut parts = Vec::with_capacity(files.len());
    for file in files {
        parts.push(
            file.to_str()
                .ok_or_else(|| format!("{} is not valid text", file.display()))?,
        );
    }
    Ok(parts.join(","))
}

/// A config with every field zero (each takes the library's default) except these.
fn tts_config(
    config: &ModelConfig,
    threads: i32,
    strings: &mut Strings,
) -> Result<TtsConfig, String> {
    // SAFETY: every field is a raw pointer, an integer or a float, for which all-zero bytes
    // are valid values (NULL and 0), exactly what the C side reads as "not set".
    let mut c: TtsConfig = unsafe { std::mem::zeroed() };
    c.model.num_threads = threads;
    c.model.debug = 0;
    c.model.provider = strings.text("cpu")?;
    match config {
        ModelConfig::Piper {
            model,
            tokens,
            data_dir,
        } => {
            c.model.vits.model = strings.path(model)?;
            c.model.vits.tokens = strings.path(tokens)?;
            c.model.vits.data_dir = strings.path(data_dir)?;
        }
        ModelConfig::Kokoro {
            model,
            voices,
            tokens,
            data_dir,
            lexicon,
            lang,
        } => {
            c.model.kokoro.model = strings.path(model)?;
            c.model.kokoro.voices = strings.path(voices)?;
            c.model.kokoro.tokens = strings.path(tokens)?;
            c.model.kokoro.data_dir = strings.path(data_dir)?;
            if !lexicon.is_empty() {
                c.model.kokoro.lexicon = strings.text(&lexicon_list(lexicon)?)?;
            }
            if !lang.is_empty() {
                c.model.kokoro.lang = strings.text(lang)?;
            }
        }
    }
    Ok(c)
}

/// What `generate` hands the progress callback.
struct CallbackArg<'a> {
    cancelled: &'a dyn Fn() -> bool,
}

/// The progress callback: 1 = go on, 0 = stop (the header's meaning). A panic in
/// `cancelled` never crosses into C: it counts as cancelled.
unsafe extern "C" fn progress(_samples: *const f32, _n: i32, _p: f32, arg: *mut c_void) -> i32 {
    if arg.is_null() {
        return 1;
    }
    // SAFETY: `arg` is the `CallbackArg` `generate` passed, alive for the whole call.
    let arg = unsafe { &*(arg as *const CallbackArg<'_>) };
    let stop = panic::catch_unwind(AssertUnwindSafe(|| (arg.cancelled)())).unwrap_or(true);
    i32::from(!stop)
}

/// One loaded model (an `OfflineTts`); one at a time per engine, kept until the voice changes.
pub struct NeuralModel {
    runtime: Arc<NeuralRuntime>,
    tts: *const Tts,
    sample_rate: u32,
    speakers: i32,
}

// SAFETY: the `OfflineTts` object is not tied to the thread that made it; the engine uses
// one model from one thread at a time (behind a mutex).
unsafe impl Send for NeuralModel {}

impl NeuralModel {
    /// Loads the model (threads = 1, no spinning: sherpa-onnx has no spin option in its C
    /// config; the thread count is the only knob).
    pub fn new(
        rt: &Arc<NeuralRuntime>,
        config: &ModelConfig,
        threads: i32,
    ) -> Result<Self, String> {
        let mut strings = Strings::default();
        let c = tts_config(config, threads, &mut strings)?;
        // SAFETY: `c` is a v1.13.8-layout config whose strings live in `strings` until after
        // the call; the result is NULL or an object we own.
        let tts = unsafe { (rt.create)(&c) };
        drop(strings);
        if tts.is_null() {
            return Err(
                "the voice files could not be loaded (sherpa-onnx refused them)".to_string(),
            );
        }
        // SAFETY: `tts` is a live object made above.
        let (rate, speakers) = unsafe { ((rt.sample_rate)(tts), (rt.num_speakers)(tts)) };
        Ok(Self {
            runtime: Arc::clone(rt),
            tts,
            sample_rate: u32::try_from(rate).unwrap_or(0),
            speakers,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn speakers(&self) -> i32 {
        self.speakers
    }

    /// Text to samples (mono f32). `cancelled` is checked before the call, through the C
    /// API's progress callback (returning 0 stops it), and after; a cancelled phrase is
    /// `Err(CANCELLED)`.
    pub fn generate(
        &self,
        text: &str,
        speaker: i32,
        speed: f32,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Vec<f32>, String> {
        if cancelled() {
            return Err(CANCELLED.to_string());
        }
        let text = CString::new(text.replace('\0', " ")).map_err(|e| e.to_string())?;
        // SAFETY: see `tts_config`: all-zero is "not set" for every field.
        let mut config: GenerationConfig = unsafe { std::mem::zeroed() };
        config.sid = speaker.clamp(0, (self.speakers - 1).max(0));
        config.speed = speed;
        let arg = CallbackArg { cancelled };
        // SAFETY: `self.tts` is live; `text`, `config` and `arg` outlive the call; the
        // callback matches the header's typedef and reads `arg` only during the call.
        let audio = unsafe {
            (self.runtime.generate)(
                self.tts,
                text.as_ptr(),
                &config,
                Some(progress),
                &arg as *const CallbackArg<'_> as *mut c_void,
            )
        };
        if audio.is_null() {
            return Err(if cancelled() {
                CANCELLED.to_string()
            } else {
                "the voice model made no sound".to_string()
            });
        }
        // SAFETY: `audio` is a live result; `samples` holds `n` floats until it is destroyed.
        let samples = unsafe {
            let a = &*audio;
            let samples = match usize::try_from(a.n) {
                Ok(n) if n > 0 && !a.samples.is_null() => {
                    std::slice::from_raw_parts(a.samples, n).to_vec()
                }
                _ => Vec::new(),
            };
            (self.runtime.destroy_audio)(audio);
            samples
        };
        if cancelled() {
            return Err(CANCELLED.to_string());
        }
        Ok(samples)
    }
}

impl Drop for NeuralModel {
    fn drop(&mut self) {
        // SAFETY: `tts` was made by this runtime and is destroyed once.
        unsafe { (self.runtime.destroy)(self.tts) };
    }
}

// ---- The engine shell -------------------------------------------------------------------------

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
pub struct NeuralFactory {
    voices: Arc<dyn NeuralVoices>,
    files: Arc<VoiceDownloads>,
}

impl NeuralFactory {
    pub fn new(voices: Arc<dyn NeuralVoices>, files: Arc<VoiceDownloads>) -> Self {
        Self { voices, files }
    }
}

impl EngineFactory for NeuralFactory {
    fn id(&self) -> EngineId {
        self.voices.engine()
    }

    /// Always listed: whether it can speak now is `can_speak` (files, runtime).
    fn engine_listed(&self) -> bool {
        true
    }

    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String> {
        let voice = gremlin_core::voice::default_voice(self.voices.engine()).to_string();
        Ok(Box::new(NeuralEngine {
            shared: Arc::new(Shared {
                voices: Arc::clone(&self.voices),
                files: Arc::clone(&self.files),
                generation: Generation::default(),
                slot: ModelSlot::default(),
                model_wait: MODEL_WAIT,
            }),
            voice,
            hooks,
        }))
    }
}

/// The model in use and the config it was made from.
struct Loaded {
    config: ModelConfig,
    model: NeuralModel,
}

/// One model per engine, held by one phrase at a time, with a bounded wait to get it.
#[derive(Default)]
struct ModelSlot {
    state: Mutex<SlotState>,
    free: Condvar,
}

#[derive(Default)]
struct SlotState {
    busy: bool,
    loaded: Option<Loaded>,
}

/// The model, taken out of the slot; dropping it puts it back and wakes a waiter (also on an
/// early return or a panic).
struct SlotGuard<'a> {
    slot: &'a ModelSlot,
    loaded: Option<Loaded>,
}

impl ModelSlot {
    /// Takes the model, waiting up to `limit` (real time) for the phrase holding it; None
    /// when it is still held then.
    fn take(&self, limit: Duration) -> Option<SlotGuard<'_>> {
        let state = lock(&self.state);
        let (mut state, _) = self
            .free
            .wait_timeout_while(state, limit, |s| s.busy)
            .unwrap_or_else(PoisonError::into_inner);
        if state.busy {
            return None;
        }
        state.busy = true;
        let loaded = state.loaded.take();
        Some(SlotGuard { slot: self, loaded })
    }
}

impl Drop for SlotGuard<'_> {
    fn drop(&mut self) {
        let mut state = lock(&self.slot.state);
        state.loaded = self.loaded.take();
        state.busy = false;
        drop(state);
        self.slot.free.notify_all();
    }
}

struct Shared {
    voices: Arc<dyn NeuralVoices>,
    files: Arc<VoiceDownloads>,
    generation: Generation,
    /// One model per engine; a phrase holds it while it is being made, so a newer phrase
    /// waits for the older one, which `begin()` has already cancelled (the progress
    /// callback stops it at the next chunk), for at most `model_wait`.
    slot: ModelSlot,
    model_wait: Duration,
}

impl Shared {
    fn runtime(&self) -> Result<Arc<NeuralRuntime>, String> {
        if !self.files.is_ready(&SHERPA_RUNTIME) {
            return Err("the speech runtime is not downloaded".to_string());
        }
        NeuralRuntime::load(&self.files.part_dir(&SHERPA_RUNTIME))
    }

    /// Makes and plays one phrase. Ok(true) when it played to its end; Ok(false) when it was
    /// stopped or replaced.
    fn speak(&self, voice: &str, utterance: &Utterance, id: u64) -> Result<bool, String> {
        let current = || self.generation.is_current(id);
        let (config, speaker) = self.voices.model(voice, &self.files)?;
        let runtime = self.runtime()?;
        let Some(mut slot) = self.slot.take(self.model_wait) else {
            if !current() {
                return Ok(false);
            }
            log::debug!(
                target: "system",
                "{:?} speech: waited {:?} for the model; {MODEL_BUSY}",
                self.voices.engine(),
                self.model_wait
            );
            return Err(MODEL_BUSY.to_string());
        };
        if !current() {
            return Ok(false);
        }
        if slot.loaded.as_ref().is_none_or(|l| l.config != config) {
            slot.loaded = None;
            let model = NeuralModel::new(&runtime, &config, ONNX_THREADS)?;
            slot.loaded = Some(Loaded { config, model });
        }
        let Some(loaded) = slot.loaded.as_ref() else {
            return Err("no voice model".to_string());
        };
        let speed = utterance.prosody.neural_speed() as f32;
        let samples = match loaded
            .model
            .generate(&utterance.text, speaker, speed, &|| !current())
        {
            Err(e) if e == CANCELLED => return Ok(false),
            other => other?,
        };
        let sample_rate = loaded.model.sample_rate();
        drop(slot);
        if samples.is_empty() {
            if utterance.text.trim().is_empty() {
                return Ok(current());
            }
            return Err("the voice model made no sound".to_string());
        }
        audio_out::play(
            Clip::Pcm {
                samples,
                sample_rate,
                channels: 1,
            },
            utterance.prosody.volume() as f32,
            &current,
            &|| {
                self.generation.playing(id);
            },
        )
    }
}

struct NeuralEngine {
    shared: Arc<Shared>,
    voice: String,
    hooks: EngineHooks,
}

impl SpeechEngine for NeuralEngine {
    fn id(&self) -> EngineId {
        self.shared.voices.engine()
    }

    fn voices(&self) -> Vec<VoiceInfo> {
        self.shared.voices.voices(&self.shared.files)
    }

    fn set_voice(&mut self, voice_id: &str) -> bool {
        let known = self.voices().iter().any(|v| v.id == voice_id);
        if known {
            self.voice = voice_id.to_string();
        }
        known
    }

    /// The voice's parts are ready (markers only, no hashing) and the runtime loads.
    fn can_speak(&self) -> Result<(), String> {
        self.shared.voices.model(&self.voice, &self.shared.files)?;
        self.shared.runtime().map(|_| ())
    }

    fn failed(&self) -> bool {
        false
    }

    fn is_ready(&self) -> bool {
        !self.shared.generation.is_speaking()
    }

    fn stop(&mut self) -> bool {
        self.shared.generation.stop()
    }

    fn say(&mut self, utterance: &Utterance) {
        let id = self.shared.generation.begin();
        let shared = Arc::clone(&self.shared);
        let hooks = self.hooks.clone();
        let voice = self.voice.clone();
        let phrase = utterance.clone();
        let started = threads::start(
            "text to speech",
            move || {
                audio_out::lower_this_thread();
                match shared.speak(&voice, &phrase, id) {
                    // Ended on its own (not replaced or stopped): the engine is Ready again.
                    Ok(true) => {
                        if shared.generation.finished(id) {
                            (hooks.on_ready)();
                        }
                    }
                    Ok(false) => {}
                    Err(reason) => {
                        shared.generation.quiet();
                        if shared.generation.is_current(id) {
                            (hooks.on_failed)(phrase, reason);
                        }
                    }
                }
            },
            None,
        );
        if let Err(error) = started {
            log::error!(target: "system", "Text to Speech: {error}");
            self.shared.generation.quiet();
            (self.hooks.on_failed)(utterance.clone(), error.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::mem::{offset_of, size_of};

    use super::*;

    /// x64 offsets and sizes of the v1.13.8 header's structs (pointers 8 bytes, int32 and
    /// float 4, natural alignment). A field missing, added or moved breaks this.
    #[test]
    fn layouts_match_the_v1_13_8_header() {
        assert_eq!(offset_of!(VitsConfig, noise_scale), 32);
        assert_eq!(offset_of!(VitsConfig, length_scale), 40);
        assert_eq!(offset_of!(VitsConfig, dict_dir), 48);
        assert_eq!(size_of::<VitsConfig>(), 56);
        assert_eq!(size_of::<MatchaConfig>(), 56);
        assert_eq!(offset_of!(KokoroConfig, length_scale), 32);
        assert_eq!(offset_of!(KokoroConfig, dict_dir), 40);
        assert_eq!(offset_of!(KokoroConfig, lexicon), 48);
        assert_eq!(offset_of!(KokoroConfig, lang), 56);
        assert_eq!(size_of::<KokoroConfig>(), 64);
        assert_eq!(size_of::<KittenConfig>(), 40);
        assert_eq!(size_of::<ZipvoiceConfig>(), 64);
        assert_eq!(size_of::<PocketConfig>(), 64);
        assert_eq!(size_of::<SupertonicConfig>(), 56);
        assert_eq!(offset_of!(TtsModelConfig, num_threads), 56);
        assert_eq!(offset_of!(TtsModelConfig, debug), 60);
        assert_eq!(offset_of!(TtsModelConfig, provider), 64);
        assert_eq!(offset_of!(TtsModelConfig, matcha), 72);
        assert_eq!(offset_of!(TtsModelConfig, kokoro), 128);
        assert_eq!(offset_of!(TtsModelConfig, kitten), 192);
        assert_eq!(offset_of!(TtsModelConfig, zipvoice), 232);
        assert_eq!(offset_of!(TtsModelConfig, pocket), 296);
        assert_eq!(offset_of!(TtsModelConfig, supertonic), 360);
        assert_eq!(size_of::<TtsModelConfig>(), 416);
        assert_eq!(offset_of!(TtsConfig, rule_fsts), 416);
        assert_eq!(offset_of!(TtsConfig, max_num_sentences), 424);
        assert_eq!(offset_of!(TtsConfig, rule_fars), 432);
        assert_eq!(offset_of!(TtsConfig, silence_scale), 440);
        assert_eq!(size_of::<TtsConfig>(), 448);
        assert_eq!(offset_of!(GeneratedAudio, sample_rate), 12);
        assert_eq!(size_of::<GeneratedAudio>(), 16);
        assert_eq!(offset_of!(GenerationConfig, speed), 4);
        assert_eq!(offset_of!(GenerationConfig, sid), 8);
        assert_eq!(offset_of!(GenerationConfig, reference_audio), 16);
        assert_eq!(offset_of!(GenerationConfig, reference_text), 32);
        assert_eq!(offset_of!(GenerationConfig, num_steps), 40);
        assert_eq!(offset_of!(GenerationConfig, extra), 48);
        assert_eq!(size_of::<GenerationConfig>(), 56);
    }

    /// S191: a phrase never waits for the model past its limit. On the old code the new
    /// phrase took a plain lock, so a held model blocked it with no end.
    #[test]
    fn a_held_model_does_not_block_the_next_phrase_past_the_limit() {
        let slot = ModelSlot::default();
        let held = slot.take(Duration::ZERO);
        assert!(held.is_some(), "a free slot is taken at once");
        assert!(
            slot.take(Duration::from_millis(20)).is_none(),
            "still held: the wait ends at the limit"
        );
        drop(held);
        assert!(
            slot.take(Duration::ZERO).is_some(),
            "free again once given back"
        );
    }

    #[test]
    fn the_dll_is_looked_for_in_lib_then_bin_then_the_folder() {
        let dir = Path::new("voices").join("runtime").join("sherpa-onnx");
        let lib = dir.join("lib").join(DLL_NAME);
        let bin = dir.join("bin").join(DLL_NAME);
        let top = dir.join(DLL_NAME);
        assert_eq!(find_dll(&dir, &|_| true), Some(lib.clone()));
        assert_eq!(find_dll(&dir, &|p| p == bin || p == top), Some(bin));
        assert_eq!(find_dll(&dir, &|p| p == top), Some(top));
        assert_eq!(find_dll(&dir, &|_| false), None);
    }

    #[test]
    fn a_missing_runtime_is_a_plain_reason() {
        let dir = std::env::temp_dir().join("gremlin-no-such-runtime-folder");
        let error = NeuralRuntime::load(&dir).err().unwrap_or_default();
        assert!(error.contains("not downloaded"), "{error}");
    }

    /// Reads a C string the config points at.
    fn read(text: Text) -> String {
        assert!(!text.is_null());
        // SAFETY: a pointer into a CString kept alive by the test's `Strings`.
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn a_piper_config_fills_the_vits_fields_only() {
        let dir = Path::new("v");
        let mut strings = Strings::default();
        let c = tts_config(
            &ModelConfig::Piper {
                model: dir.join("a.onnx"),
                tokens: dir.join("tokens.txt"),
                data_dir: dir.join("espeak-ng-data"),
            },
            ONNX_THREADS,
            &mut strings,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            read(c.model.vits.model),
            dir.join("a.onnx").to_string_lossy()
        );
        assert_eq!(
            read(c.model.vits.tokens),
            dir.join("tokens.txt").to_string_lossy()
        );
        assert_eq!(
            read(c.model.vits.data_dir),
            dir.join("espeak-ng-data").to_string_lossy()
        );
        assert!(c.model.vits.lexicon.is_null(), "espeak-ng, not a lexicon");
        assert_eq!(c.model.vits.noise_scale, 0.0, "library default");
        assert!(c.model.kokoro.model.is_null());
        assert_eq!(c.model.num_threads, 1);
        assert_eq!(read(c.model.provider), "cpu");
        assert_eq!(c.max_num_sentences, 0, "library default");
    }

    #[test]
    fn a_kokoro_config_joins_lexicons_with_commas_and_sets_lang() {
        let dir = Path::new("k");
        let mut strings = Strings::default();
        let c = tts_config(
            &ModelConfig::Kokoro {
                model: dir.join("model.int8.onnx"),
                voices: dir.join("voices.bin"),
                tokens: dir.join("tokens.txt"),
                data_dir: dir.join("espeak-ng-data"),
                lexicon: vec![dir.join("lexicon-us-en.txt"), dir.join("lexicon-zh.txt")],
                lang: "en-gb".to_string(),
            },
            ONNX_THREADS,
            &mut strings,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            read(c.model.kokoro.lexicon),
            format!(
                "{},{}",
                dir.join("lexicon-us-en.txt").display(),
                dir.join("lexicon-zh.txt").display()
            )
        );
        assert_eq!(read(c.model.kokoro.lang), "en-gb");
        assert_eq!(
            read(c.model.kokoro.voices),
            dir.join("voices.bin").to_string_lossy()
        );
        assert!(c.model.vits.model.is_null());
    }

    #[test]
    fn a_nul_in_a_path_is_refused_not_cut() {
        let mut strings = Strings::default();
        let result = tts_config(
            &ModelConfig::Piper {
                model: PathBuf::from("a\0b.onnx"),
                tokens: PathBuf::from("t"),
                data_dir: PathBuf::from("d"),
            },
            1,
            &mut strings,
        );
        assert!(result.is_err());
    }

    /// The callback stops generation (returns 0) once the phrase is cancelled, and a panic
    /// in the check never crosses into C.
    #[test]
    fn the_progress_callback_returns_zero_when_cancelled() {
        let stop = Cell::new(false);
        let check = || stop.get();
        let arg = CallbackArg { cancelled: &check };
        let ptr = &arg as *const CallbackArg<'_> as *mut c_void;
        // SAFETY: `ptr` is a live CallbackArg, as `generate` passes it.
        assert_eq!(unsafe { progress(std::ptr::null(), 0, 0.5, ptr) }, 1);
        stop.set(true);
        // SAFETY: as above.
        assert_eq!(unsafe { progress(std::ptr::null(), 0, 0.5, ptr) }, 0);
        let boom = || -> bool { panic!("check failed") };
        let arg = CallbackArg { cancelled: &boom };
        let ptr = &arg as *const CallbackArg<'_> as *mut c_void;
        // SAFETY: as above.
        assert_eq!(unsafe { progress(std::ptr::null(), 0, 0.5, ptr) }, 0);
    }
}
