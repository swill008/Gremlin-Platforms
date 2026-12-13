// SPDX-License-Identifier: GPL-3.0-only

//! The Kokoro voice list (28 voices, contract 8.3/8.4) and the one pinned archive they all
//! live in. Pure data; the engine side is `os_win/src/speech/kokoro.rs`.
//!
//! Speaker ids are the voice's row in `voices.bin` of sherpa-onnx's `kokoro-multi-lang-v1_0`
//! family (the int8 archive carries the same file): sherpa-onnx's Kokoro page, "Map between
//! speaker ID and speaker name": <https://k2-fsa.github.io/sherpa/onnx/tts/pretrained_models/kokoro.html>.
//! The page numbers af_alloy..af_sky 0-10, am_adam..am_santa 11-19, bf_alice..bf_lily 20-23,
//! bm_daniel..bm_lewis 24-27 (more voices follow from 28; none of them is offered).

use super::{EngineId, Part, Payload, Scope, VoiceManifest, SHERPA_RUNTIME};

/// The default voice (SC assistant's default).
pub const DEFAULT_VOICE: &str = "am_michael";

/// The archive that holds every voice (8.3a pin).
pub static KOKORO_MODEL: Part = Part {
    id: "kokoro/model",
    url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/kokoro-int8-multi-lang-v1_0.tar.bz2",
    name: "kokoro-int8-multi-lang-v1_0.tar.bz2",
    size: 132353410,
    sha256: "72c347230107ef8a31098ec4d468a605244beef5f1ed00db97efa13518800653",
    licence: "Apache-2.0",
    credit: "hexgrad/Kokoro-82M (model and voices), Apache-2.0",
    payload: Payload::TarBz2 {
        strip: "kokoro-int8-multi-lang-v1_0",
        expect: &[MODEL_FILE, VOICES_FILE, TOKENS_FILE, LEXICON_FILE],
    },
    scope: Scope::Engine,
};

/// File names inside the archive (sherpa-onnx's Hugging Face mirror of it lists exactly these;
/// the GitHub archive is checked in the batch build's live test).
pub const MODEL_FILE: &str = "model.int8.onnx";
pub const VOICES_FILE: &str = "voices.bin";
pub const TOKENS_FILE: &str = "tokens.txt";
/// Sherpa-onnx 2.0.x ignores `data_dir` (espeak-ng was removed), so English text is turned
/// into phonemes by a lexicon. Every English example on the Kokoro page, British ones
/// included, passes this file.
pub const LEXICON_FILE: &str = "lexicon-us-en.txt";

/// (voice id, speaker id) in `voices.bin` order, for the 28 SC voices. The archive holds
/// all 28 of them, so none is left out.
pub const SPEAKERS: [(&str, i32); 28] = [
    ("af_alloy", 0),
    ("af_aoede", 1),
    ("af_bella", 2),
    ("af_heart", 3),
    ("af_jessica", 4),
    ("af_kore", 5),
    ("af_nicole", 6),
    ("af_nova", 7),
    ("af_river", 8),
    ("af_sarah", 9),
    ("af_sky", 10),
    ("am_adam", 11),
    ("am_echo", 12),
    ("am_eric", 13),
    ("am_fenrir", 14),
    ("am_liam", 15),
    ("am_michael", 16),
    ("am_onyx", 17),
    ("am_puck", 18),
    ("am_santa", 19),
    ("bf_alice", 20),
    ("bf_emma", 21),
    ("bf_isabella", 22),
    ("bf_lily", 23),
    ("bm_daniel", 24),
    ("bm_fable", 25),
    ("bm_george", 26),
    ("bm_lewis", 27),
];

/// The speaker id of a voice; None for an id the list does not have.
pub fn speaker_id(voice_id: &str) -> Option<i32> {
    SPEAKERS
        .iter()
        .find(|(id, _)| *id == voice_id)
        .map(|(_, sid)| *sid)
}

/// The sherpa-onnx language hint: `a` voices are US, `b` voices GB.
pub fn lang_of(voice_id: &str) -> &'static str {
    if voice_id.starts_with('b') {
        "en-gb"
    } else {
        "en-us"
    }
}

/// Shown name: "Michael (US, male)".
pub fn display_name(voice_id: &str) -> String {
    let (prefix, name) = voice_id.split_once('_').unwrap_or(("", voice_id));
    let mut chars = name.chars();
    let name: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    let accent = if prefix.starts_with('b') { "GB" } else { "US" };
    let gender = if prefix.ends_with('f') {
        "female"
    } else {
        "male"
    };
    format!("{name} ({accent}, {gender})")
}

/// Everything one Kokoro voice needs: the runtime, then the model archive (one bar, S184).
pub fn manifest(voice_id: &str) -> Option<VoiceManifest> {
    speaker_id(voice_id)?;
    Some(VoiceManifest {
        engine: EngineId::Kokoro,
        voice_id: voice_id.to_string(),
        parts: vec![&SHERPA_RUNTIME, &KOKORO_MODEL],
    })
}

/// (id, shown name, detail without size) of every voice.
pub fn catalogue() -> Vec<(&'static str, String, String)> {
    SPEAKERS
        .iter()
        .map(|(id, _)| (*id, display_name(id), KOKORO_MODEL.licence.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_28_sc_voices_with_unique_ids_and_speakers() {
        assert_eq!(SPEAKERS.len(), 28);
        let mut ids: Vec<_> = SPEAKERS.iter().map(|s| s.0).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 28);
        for (i, (_, sid)) in SPEAKERS.iter().enumerate() {
            assert_eq!(*sid, i as i32);
        }
        assert!(speaker_id(DEFAULT_VOICE).is_some());
    }

    #[test]
    fn speaker_ids_match_the_sherpa_page() {
        assert_eq!(speaker_id("af_alloy"), Some(0));
        assert_eq!(speaker_id("am_adam"), Some(11));
        assert_eq!(speaker_id("am_michael"), Some(16));
        assert_eq!(speaker_id("bf_alice"), Some(20));
        assert_eq!(speaker_id("bm_lewis"), Some(27));
        assert_eq!(speaker_id("ef_dora"), None);
    }

    #[test]
    fn names_and_languages() {
        assert_eq!(display_name("am_michael"), "Michael (US, male)");
        assert_eq!(display_name("bf_isabella"), "Isabella (GB, female)");
        assert_eq!(lang_of("bm_fable"), "en-gb");
        assert_eq!(lang_of("af_sky"), "en-us");
    }

    #[test]
    fn manifest_lists_runtime_then_model_and_refuses_unknown() {
        let m = manifest("am_michael").unwrap();
        assert_eq!(m.engine, EngineId::Kokoro);
        let ids: Vec<_> = m.parts.iter().map(|p| p.id).collect();
        assert_eq!(ids, ["runtime/sherpa-onnx", "kokoro/model"]);
        assert!(manifest("nobody").is_none());
        assert_eq!(catalogue().len(), 28);
        assert_eq!(KOKORO_MODEL.sha256.len(), 64);
    }
}
