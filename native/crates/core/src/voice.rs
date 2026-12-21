// SPDX-License-Identifier: GPL-3.0-only

//! Voice Settings' shared types (09 S181-S193; contract `claude/plans/voice-settings-contract.md`
//! sections 2, 5 and 8.1): the engine ids, a voice's row, the saved settings, the Speed and
//! Volume rules ([`Prosody`]), the pinned download parts and the dispatch to each engine's
//! voice list. Pure Rust: the ui crate, the app and os_win all use these.

pub mod edge_voices;
pub mod kokoro_voices;
pub mod piper_voices;

#[cfg(test)]
mod tests;

/// The engine a voice belongs to. The stored text is fixed (settings file).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EngineId {
    Windows,
    Piper,
    Kokoro,
    Edge,
}

impl EngineId {
    pub const ALL: [EngineId; 4] = [Self::Windows, Self::Piper, Self::Kokoro, Self::Edge];

    /// The stored text: "windows" | "piper" | "kokoro" | "edge".
    pub fn key(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Piper => "piper",
            Self::Kokoro => "kokoro",
            Self::Edge => "edge",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|engine| engine.key() == key)
    }

    /// The Engine row's name (S182).
    pub fn label(self) -> &'static str {
        match self {
            Self::Windows => "Windows voices (built in, offline)",
            Self::Piper => "Piper (offline, download)",
            Self::Kokoro => "Kokoro (offline, download, uses more processor time)",
            Self::Edge => "Microsoft online (online: sends each phrase to Microsoft)",
        }
    }

    /// Sends text over the internet (Microsoft online only).
    pub fn online(self) -> bool {
        self == Self::Edge
    }

    /// Needs downloaded files to speak (Piper, Kokoro).
    pub fn needs_files(self) -> bool {
        matches!(self, Self::Piper | Self::Kokoro)
    }
}

/// One voice an engine offers. `id` is what is stored (after "<engine>:").
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceInfo {
    /// "Microsoft David Desktop", "en_US-joe-medium", "am_michael", "en-US-AriaNeural".
    pub id: String,
    /// Shown: "Joe (US, medium)".
    pub name: String,
    /// Shown under it: "CC0 · 1 speaker · 63 MB" / "downloaded".
    pub detail: String,
    /// "en-US" ("" when unknown).
    pub language: String,
    pub needs_download: bool,
    /// Bytes still to fetch (0 when ready or not a download engine).
    pub download_bytes: u64,
}

/// Saved voice id: "<engine key>:<voice id>".
pub fn voice_key(engine: EngineId, voice_id: &str) -> String {
    format!("{}:{voice_id}", engine.key())
}

/// The engine and voice id of a saved voice; None when it names no engine.
pub fn split_voice_key(stored: &str) -> Option<(EngineId, &str)> {
    let (engine, voice) = stored.split_once(':')?;
    Some((EngineId::from_key(engine)?, voice))
}

/// The Speed limits (S187).
pub const SPEED_MIN: f64 = 0.5;
pub const SPEED_MAX: f64 = 2.0;

/// What Voice Settings holds (the `voice/general/*` settings, contract section 4).
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceSettings {
    pub engine: EngineId,
    /// Voice id without the prefix; "" = engine default.
    pub voice: String,
    /// 0.5..=2.0.
    pub speed: f64,
    /// 0..=100.
    pub volume_percent: u8,
    pub online_confirmed: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            engine: EngineId::Windows,
            voice: String::new(),
            speed: 1.0,
            volume_percent: 100,
            online_confirmed: false,
        }
    }
}

impl VoiceSettings {
    /// The settings as stored: an unknown engine is Windows; a saved voice of another engine
    /// (or none) is the engine's default (""); Speed and Volume are kept inside their limits.
    pub fn from_stored(
        engine: &str,
        voice: &str,
        speed: f64,
        volume: i64,
        online_confirmed: bool,
    ) -> Self {
        let engine = EngineId::from_key(engine).unwrap_or(EngineId::Windows);
        let voice = match split_voice_key(voice) {
            Some((saved, id)) if saved == engine => id.to_owned(),
            _ => String::new(),
        };
        let speed = if speed.is_finite() {
            speed.clamp(SPEED_MIN, SPEED_MAX)
        } else {
            1.0
        };
        let volume_percent = u8::try_from(volume.clamp(0, 100)).unwrap_or(100);
        Self {
            engine,
            voice,
            speed,
            volume_percent,
            online_confirmed,
        }
    }

    /// The stored voice text ("<engine>:<id>", or "" for the engine's default).
    #[cfg(test)]
    pub fn stored_voice(&self) -> String {
        if self.voice.is_empty() {
            String::new()
        } else {
            voice_key(self.engine, &self.voice)
        }
    }
}

/// One phrase's numbers: the action's own (Qt ranges) and the master from Voice Settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prosody {
    /// -1..1 (Text to Speech action "rate").
    pub action_rate: f64,
    /// 0..1.
    pub action_volume: f64,
    /// -1..1 (Windows voices only).
    pub pitch: f64,
    /// 0.5..2.0.
    pub master_speed: f64,
    /// 0..1 (volume_percent / 100).
    pub master_volume: f64,
}

/// Qt's rate to Windows' `SpeakingRate` with no range check (`setRate`, qtexttospeech_winrt).
fn speaking_rate_unbounded(rate: f64) -> f64 {
    if rate < 0.0 {
        0.5 * rate + 1.0
    } else {
        5.0 * rate + 1.0
    }
}

impl Prosody {
    /// An action's numbers with the master from `settings`.
    pub fn new(rate: f64, volume: f64, pitch: f64, settings: &VoiceSettings) -> Self {
        Self {
            action_rate: rate,
            action_volume: volume,
            pitch,
            master_speed: settings.speed,
            master_volume: f64::from(settings.volume_percent) / 100.0,
        }
    }

    /// Test voice (S188): rate 0, volume 1, pitch 0 with the master.
    pub fn test(settings: &VoiceSettings) -> Self {
        Self::new(0.0, 1.0, 0.0, settings)
    }

    /// `clamp(action_volume * master_volume, 0, 1)`.
    pub fn volume(&self) -> f64 {
        let volume = self.action_volume * self.master_volume;
        if volume.is_nan() {
            return 0.0;
        }
        volume.clamp(0.0, 1.0)
    }

    /// Windows' `SpeakingRate`: Qt's mapping of the action's rate times the master Speed;
    /// None outside Windows' 0.5..6.0 (the old rate stays, as Qt does).
    pub fn windows_rate(&self) -> Option<f64> {
        let native = speaking_rate_unbounded(self.action_rate) * self.master_speed;
        (0.5..=6.0).contains(&native).then_some(native)
    }

    /// Piper, Kokoro and Microsoft online: `clamp(2^action_rate * master_speed, 0.5, 2.0)`.
    pub fn neural_speed(&self) -> f64 {
        let speed = 2f64.powf(self.action_rate) * self.master_speed;
        if speed.is_nan() {
            return 1.0;
        }
        speed.clamp(SPEED_MIN, SPEED_MAX)
    }

    /// Microsoft online's rate text, e.g. "+25%" (the SC assistant's `rate_string`).
    pub fn edge_rate_text(&self) -> String {
        let percent = ((self.neural_speed() - 1.0) * 100.0).round();
        // `as` is exact here: a whole number between -50 and 100.
        format!("{:+}%", percent as i64)
    }
}

/// A phrase for an engine.
#[derive(Clone, Debug, PartialEq)]
pub struct Utterance {
    pub text: String,
    pub prosody: Prosody,
}

/// The Test voice sample (S188).
pub const TEST_SAMPLE: &str = "This is the voice for your Text to Speech actions.";

// ---- Downloads (contract 8.1) ----------------------------------------------------------------

/// How a downloaded file becomes usable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Payload {
    /// Kept as is, under `name`.
    File,
    /// A .tar.bz2 unpacked into the part's folder. `strip` = the archive's top folder
    /// ("" = none); `expect` = files that must exist after unpacking (else refused).
    TarBz2 {
        strip: &'static str,
        expect: &'static [&'static str],
    },
}

/// One pinned download.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// Unique, also the folder: "runtime/sherpa-onnx", "piper/en_US-joe-medium", "kokoro/model".
    pub id: &'static str,
    /// Fixed revision / release tag in the URL, https only.
    pub url: &'static str,
    /// File name while downloading / for `Payload::File`.
    pub name: &'static str,
    /// Exact bytes; 0 = not pinned, refused.
    pub size: u64,
    /// Lowercase hex; "" = not pinned, refused.
    pub sha256: &'static str,
    /// Shown before download: "CC0", "CC-BY-4.0", "Apache-2.0", ...
    pub licence: &'static str,
    /// For Help (S192); "" when none needed.
    pub credit: &'static str,
    pub payload: Payload,
    pub scope: Scope,
}

/// Who needs a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    /// Every neural engine needs it.
    Neural,
    /// One engine, every voice.
    Engine,
    /// One voice.
    Voice,
}

/// The sherpa-onnx runtime every neural engine runs on (contract 8.3a, v1.13.8 MD-Release, D-VOICE-RUNTIME).
/// The archive is `<top>/{bin,lib,include}` (sherpa-onnx's windows-x64.yaml); which of `lib`
/// and `bin` holds the DLLs is unverified, so nothing is named in `expect` and the runtime
/// loader looks in both.
pub static SHERPA_RUNTIME: Part = Part {
    id: "runtime/sherpa-onnx",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.13.8/sherpa-onnx-v1.13.8-win-x64-shared-MD-Release.tar.bz2",
    name: "sherpa-onnx-v1.13.8-win-x64-shared-MD-Release.tar.bz2",
    size: 20_494_724,
    sha256: "3e971a04b2e0ba4dfa53d381a006367ce8c9f5f09b4ae00043e9845c2baded22",
    licence: "Apache-2.0 (sherpa-onnx), MIT (onnxruntime), GPL-3.0 (espeak-ng)",
    credit: "sherpa-onnx (k2-fsa), Apache-2.0; ONNX Runtime (Microsoft), MIT",
    payload: Payload::TarBz2 {
        strip: "sherpa-onnx-v1.13.8-win-x64-shared-MD-Release",
        expect: &[],
    },
    scope: Scope::Neural,
};

/// Everything one voice needs, shared parts first (one progress bar, S184).
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceManifest {
    pub engine: EngineId,
    pub voice_id: String,
    pub parts: Vec<&'static Part>,
}

impl VoiceManifest {
    /// The host a part comes from: "huggingface.co", "github.com".
    pub fn host(part: &Part) -> &str {
        let rest = part
            .url
            .split_once("://")
            .map_or(part.url, |(_, rest)| rest);
        rest.split(['/', '?', '#']).next().unwrap_or("")
    }

    /// The parts of this scope.
    fn of(&self, scope: Scope) -> impl Iterator<Item = &'static Part> + '_ {
        self.parts
            .iter()
            .copied()
            .filter(move |part| part.scope == scope)
    }
}

/// S185: what Remove deletes: the voice's own parts; the engine's parts when no other voice
/// of the engine is ready; Neural parts when no voice of any neural engine is ready.
///
/// A voice with no part of its own (Kokoro's) never keeps its engine's parts: removing it
/// removes the engine. Another voice keeps the Neural parts only while it stays ready after
/// this removal.
pub fn parts_to_remove(m: &VoiceManifest, ready: &dyn Fn(&Part) -> bool) -> Vec<&'static Part> {
    let mut removed: Vec<&'static Part> = m.of(Scope::Voice).collect();
    let others = |engine: EngineId| {
        catalogue_voices(engine)
            .into_iter()
            .filter(move |(id, _, _)| !(engine == m.engine && *id == m.voice_id))
            .filter_map(move |(id, _, _)| manifest(engine, id))
    };
    let engine_kept = others(m.engine).any(|other| {
        let mut own = other.of(Scope::Voice).peekable();
        own.peek().is_some() && own.all(ready)
    });
    if !engine_kept {
        removed.extend(m.of(Scope::Engine));
    }
    let neural_kept = EngineId::ALL
        .into_iter()
        .filter(|engine| engine.needs_files())
        .flat_map(others)
        .any(|other| {
            other
                .parts
                .iter()
                .all(|part| ready(part) && !removed.iter().any(|gone| gone.id == part.id))
        });
    if !neural_kept {
        removed.extend(m.of(Scope::Neural));
    }
    let mut seen = Vec::new();
    removed.retain(|part| {
        let first = !seen.contains(&part.id);
        seen.push(part.id);
        first
    });
    removed
}

// ---- The dispatch every caller uses ------------------------------------------------------------

/// What a voice needs downloaded (Piper and Kokoro only; None for other engines or an
/// unknown voice).
pub fn manifest(engine: EngineId, voice_id: &str) -> Option<VoiceManifest> {
    match engine {
        EngineId::Piper => piper_voices::manifest(voice_id),
        EngineId::Kokoro => kokoro_voices::manifest(voice_id),
        EngineId::Windows | EngineId::Edge => None,
    }
}

/// The voices of a download engine: (id, shown name, detail without size). Empty for
/// Windows (installed voices) and Microsoft online (its own list).
pub fn catalogue_voices(engine: EngineId) -> Vec<(&'static str, String, String)> {
    match engine {
        EngineId::Piper => piper_voices::catalogue(),
        EngineId::Kokoro => kokoro_voices::catalogue(),
        EngineId::Windows | EngineId::Edge => Vec::new(),
    }
}

/// The engine's default voice: "" for Windows (the system voice).
pub fn default_voice(engine: EngineId) -> &'static str {
    match engine {
        EngineId::Windows => "",
        EngineId::Piper => piper_voices::DEFAULT_VOICE,
        EngineId::Kokoro => kokoro_voices::DEFAULT_VOICE,
        EngineId::Edge => edge_voices::DEFAULT_VOICE,
    }
}
