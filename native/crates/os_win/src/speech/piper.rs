// SPDX-License-Identifier: GPL-3.0-only

//! The Piper voices over the shared neural engine (`neural.rs`): each voice is its own
//! sherpa-onnx archive (`<voice dir>/<key>.onnx`, `tokens.txt`, `espeak-ng-data/`), spoken
//! through sherpa-onnx's VITS path with espeak-ng turning text into phonemes (runtime
//! v1.13.8; `data_dir` is the voice's own `espeak-ng-data`).

use std::path::Path;

use gremlin_core::voice::piper_voices::{self, ESPEAK_DATA_DIR, TOKENS_FILE};
use gremlin_core::voice::{EngineId, VoiceInfo};

use super::neural::{ModelConfig, NeuralVoices};
use crate::voice_downloads::VoiceDownloads;

pub struct PiperVoices;

/// "67 MB" (decimal megabytes, like the Download row).
fn size_text(bytes: u64) -> String {
    format!("{} MB", (bytes + 500_000) / 1_000_000)
}

/// The model files inside the unpacked voice folder.
fn config_for(dir: &Path, voice_id: &str) -> ModelConfig {
    ModelConfig::Piper {
        model: dir.join(piper_voices::model_file(voice_id)),
        tokens: dir.join(TOKENS_FILE),
        data_dir: dir.join(ESPEAK_DATA_DIR),
    }
}

impl NeuralVoices for PiperVoices {
    fn engine(&self) -> EngineId {
        EngineId::Piper
    }

    fn voices(&self, files: &VoiceDownloads) -> Vec<VoiceInfo> {
        piper_voices::catalogue()
            .into_iter()
            .map(|(id, name, detail)| {
                let missing = piper_voices::manifest(id)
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
                    language: piper_voices::language(id),
                    needs_download: missing > 0,
                    download_bytes: missing,
                }
            })
            .collect()
    }

    /// Speaker 0: the multi-speaker voices (aru, vctk, libritts) speak with their first
    /// speaker (sid 0).
    fn model(&self, voice_id: &str, files: &VoiceDownloads) -> Result<(ModelConfig, i32), String> {
        let part =
            piper_voices::part(voice_id).ok_or_else(|| format!("Piper has no voice {voice_id}"))?;
        let manifest = piper_voices::manifest(voice_id).ok_or("no manifest")?;
        if files.missing_bytes(&manifest) != 0 {
            return Err("the Piper voice is not downloaded".to_string());
        }
        Ok((config_for(&files.part_dir(part), voice_id), 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_points_into_the_voice_folder_with_its_espeak_data() {
        let dir = Path::new("voices").join("piper").join("en_US-joe-medium");
        assert_eq!(
            config_for(&dir, "en_US-joe-medium"),
            ModelConfig::Piper {
                model: dir.join("en_US-joe-medium.onnx"),
                tokens: dir.join("tokens.txt"),
                data_dir: dir.join("espeak-ng-data"),
            }
        );
    }

    #[test]
    fn size_is_rounded_decimal_megabytes() {
        assert_eq!(size_text(67_169_394), "67 MB");
        assert_eq!(size_text(131_033_598), "131 MB");
    }
}
