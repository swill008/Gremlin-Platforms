// SPDX-License-Identifier: GPL-3.0-only

//! The Kokoro voices over the shared neural engine (`neural.rs`). One archive holds every
//! voice, so once it is downloaded all 28 are ready; the voice only picks the speaker row.

use std::path::Path;

use gremlin_core::voice::kokoro_voices::{
    self, KOKORO_MODEL, LEXICON_FILE, MODEL_FILE, TOKENS_FILE, VOICES_FILE,
};
use gremlin_core::voice::{EngineId, VoiceInfo};

use super::neural::{ModelConfig, NeuralVoices};
use crate::voice_downloads::VoiceDownloads;

pub struct KokoroVoices;

/// "132 MB" (decimal megabytes, like the Download row).
fn size_text(bytes: u64) -> String {
    format!("{} MB", (bytes + 500_000) / 1_000_000)
}

/// The model files inside the unpacked archive folder.
fn config_for(dir: &Path, voice_id: &str) -> ModelConfig {
    ModelConfig::Kokoro {
        model: dir.join(MODEL_FILE),
        voices: dir.join(VOICES_FILE),
        tokens: dir.join(TOKENS_FILE),
        // Ignored by sherpa-onnx 2.x (espeak-ng is gone); kept because the field is part of the
        // config and the folder is where the archive unpacked.
        data_dir: dir.join("espeak-ng-data"),
        lexicon: vec![dir.join(LEXICON_FILE)],
        lang: kokoro_voices::lang_of(voice_id).to_string(),
    }
}

impl NeuralVoices for KokoroVoices {
    fn engine(&self) -> EngineId {
        EngineId::Kokoro
    }

    fn voices(&self, files: &VoiceDownloads) -> Vec<VoiceInfo> {
        kokoro_voices::catalogue()
            .into_iter()
            .map(|(id, name, detail)| {
                let missing = kokoro_voices::manifest(id)
                    .map(|m| files.missing_bytes(&m))
                    .unwrap_or(0);
                let tail = if missing == 0 {
                    "downloaded".to_string()
                } else {
                    size_text(missing)
                };
                VoiceInfo {
                    id: id.to_string(),
                    name,
                    detail: format!("{detail} · {tail}"),
                    language: kokoro_voices::lang_of(id)
                        .replace("en-us", "en-US")
                        .replace("en-gb", "en-GB"),
                    needs_download: missing > 0,
                    download_bytes: missing,
                }
            })
            .collect()
    }

    fn model(&self, voice_id: &str, files: &VoiceDownloads) -> Result<(ModelConfig, i32), String> {
        let sid = kokoro_voices::speaker_id(voice_id)
            .ok_or_else(|| format!("Kokoro has no voice {voice_id}"))?;
        let manifest = kokoro_voices::manifest(voice_id).ok_or("no manifest")?;
        if files.missing_bytes(&manifest) != 0 {
            return Err("the Kokoro voices are not downloaded".to_string());
        }
        Ok((config_for(&files.part_dir(&KOKORO_MODEL), voice_id), sid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_points_into_the_archive_folder_with_the_voice_language() {
        let dir = Path::new("voices").join("kokoro").join("model");
        match config_for(&dir, "bf_emma") {
            ModelConfig::Kokoro {
                model,
                voices,
                tokens,
                lexicon,
                lang,
                ..
            } => {
                assert_eq!(model, dir.join("model.int8.onnx"));
                assert_eq!(voices, dir.join("voices.bin"));
                assert_eq!(tokens, dir.join("tokens.txt"));
                assert_eq!(lexicon, vec![dir.join("lexicon-us-en.txt")]);
                assert_eq!(lang, "en-gb");
            }
            _ => panic!("not a Kokoro config"),
        }
    }

    #[test]
    fn size_is_rounded_decimal_megabytes() {
        assert_eq!(size_text(132_353_410), "132 MB");
        assert_eq!(size_text(0), "0 MB");
    }
}
