// SPDX-License-Identifier: GPL-3.0-only

//! The Piper voice list (16 voices, contract 8.3a/8.3b/8.4) and their pinned archives. Pure
//! data; the engine side is `os_win/src/speech/piper.rs` over the shared neural engine.
//!
//! Which voices: the SC assistant's licence-checked list (public domain, CC0 or plain
//! CC-BY 4.0), less `en_US-mike-medium`, which has no `vits-piper-*` archive in sherpa-onnx's
//! `tts-models` release (8.3a). Each archive is sherpa-onnx's conversion of the rhasspy voice:
//! `vits-piper-<key>/` holding `<key>.onnx`, `tokens.txt` and `espeak-ng-data/` (the layout of
//! sherpa-onnx's Piper page; the files inside are checked by `expect` when the archive is
//! unpacked, and in the batch build's live test). Sizes and sha256 are GitHub's release
//! metadata (8.3a); credits are each voice's MODEL_CARD (8.3b).

use super::{EngineId, Part, Payload, Scope, VoiceManifest, SHERPA_RUNTIME};

/// The default voice (SC assistant's default).
pub const DEFAULT_VOICE: &str = "en_US-joe-medium";

/// File names inside every unpacked archive besides `<key>.onnx`.
pub const TOKENS_FILE: &str = "tokens.txt";
/// The espeak-ng data folder sherpa-onnx 1.13.8 reads (VITS `data_dir`).
pub const ESPEAK_DATA_DIR: &str = "espeak-ng-data";
/// A file every espeak-ng data folder has: proves the folder unpacked.
pub const ESPEAK_CHECK_FILE: &str = "espeak-ng-data/phontab";

/// One offered voice: its key, shown name, dataset licence and speaker count (8.4).
struct Voice {
    key: &'static str,
    name: &'static str,
    licence: &'static str,
    speakers: u32,
}

const VOICES: [Voice; 16] = [
    Voice {
        key: "en_GB-alba-medium",
        name: "Alba",
        licence: "CC-BY-4.0",
        speakers: 1,
    },
    Voice {
        key: "en_GB-aru-medium",
        name: "Aru",
        licence: "CC-BY-4.0",
        speakers: 12,
    },
    Voice {
        key: "en_GB-cori-high",
        name: "Cori",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_GB-cori-medium",
        name: "Cori",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_GB-vctk-medium",
        name: "VCTK",
        licence: "CC-BY-4.0",
        speakers: 109,
    },
    Voice {
        key: "en_US-bryce-medium",
        name: "Bryce",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-joe-medium",
        name: "Joe",
        licence: "CC0",
        speakers: 1,
    },
    Voice {
        key: "en_US-john-medium",
        name: "John",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-kathleen-low",
        name: "Kathleen",
        licence: "CC0",
        speakers: 1,
    },
    Voice {
        key: "en_US-kristin-medium",
        name: "Kristin",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-libritts-high",
        name: "LibriTTS",
        licence: "CC-BY-4.0",
        speakers: 904,
    },
    Voice {
        key: "en_US-libritts_r-medium",
        name: "LibriTTS-R",
        licence: "CC-BY-4.0",
        speakers: 2306,
    },
    Voice {
        key: "en_US-ljspeech-high",
        name: "LJSpeech",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-ljspeech-medium",
        name: "LJSpeech",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-norman-medium",
        name: "Norman",
        licence: "public domain",
        speakers: 1,
    },
    Voice {
        key: "en_US-reza_ibrahim-medium",
        name: "Reza Ibrahim",
        licence: "CC0",
        speakers: 1,
    },
];

/// The 16 pinned archives, in the same order as [`VOICES`].
pub static PARTS: [Part; 16] = [
    Part {
        id: "piper/en_GB-alba-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-alba-medium.tar.bz2",
        name: "vits-piper-en_GB-alba-medium.tar.bz2",
        size: 67212349,
        sha256: "fcd45962906933eec4431d3688f7d74aaac8713c87c6717f91fd3b23463aa1a1",
        licence: "CC-BY-4.0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_GB-alba-medium: dataset https://datashare.ed.ac.uk/handle/10283/3270; CC-BY-4.0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_GB-alba-medium",
            expect: &["en_GB-alba-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_GB-aru-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-aru-medium.tar.bz2",
        name: "vits-piper-en_GB-aru-medium.tar.bz2",
        size: 80309222,
        sha256: "15b6e7a545d899167a688a054b95730ec8cdfd35d27d00bab1dc5234c4a451a0",
        licence: "CC-BY-4.0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_GB-aru-medium: dataset https://www.liverpool.ac.uk/architecture/research/acoustics-research-unit/speech-corpus/; CC-BY-4.0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_GB-aru-medium",
            expect: &["en_GB-aru-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_GB-cori-high",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-cori-high.tar.bz2",
        name: "vits-piper-en_GB-cori-high.tar.bz2",
        size: 115574061,
        sha256: "42922f07738fcde2e49eed4e959635692f73b933de35a6b7c1010162ff566292",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_GB-cori-high: dataset https://librivox.org; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_GB-cori-high",
            expect: &["en_GB-cori-high.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_GB-cori-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-cori-medium.tar.bz2",
        name: "vits-piper-en_GB-cori-medium.tar.bz2",
        size: 67257412,
        sha256: "49c9a5361bbdd95d7ca9687c4de11e5908481f65e7c7c368960df79949fdac2b",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_GB-cori-medium: dataset https://librivox.org; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_GB-cori-medium",
            expect: &["en_GB-cori-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_GB-vctk-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_GB-vctk-medium.tar.bz2",
        name: "vits-piper-en_GB-vctk-medium.tar.bz2",
        size: 80488085,
        sha256: "abafd35bdab0a72a3c6b947228ae3cccdf3624db83313c77d1abb5cbc75e1f64",
        licence: "CC-BY-4.0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_GB-vctk-medium: dataset https://datashare.ed.ac.uk/handle/10283/3443; CC-BY-4.0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_GB-vctk-medium",
            expect: &["en_GB-vctk-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-bryce-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-bryce-medium.tar.bz2",
        name: "vits-piper-en_US-bryce-medium.tar.bz2",
        size: 67278133,
        sha256: "f35bb77ddecdf229798e850d1c77ded839d4179879be8b90da5f82e7beb538f2",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-bryce-medium: no dataset URL in the model card; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-bryce-medium",
            expect: &["en_US-bryce-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-joe-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-joe-medium.tar.bz2",
        name: "vits-piper-en_US-joe-medium.tar.bz2",
        size: 67169394,
        sha256: "261b903a1fb2ce621e2b5b14233cd41223c3b9f9590f896c11daee4df22d9bd3",
        licence: "CC0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-joe-medium: dataset https://github.com/OHF-Voice/voice-datasets; CC0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-joe-medium",
            expect: &["en_US-joe-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-john-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-john-medium.tar.bz2",
        name: "vits-piper-en_US-john-medium.tar.bz2",
        size: 67249181,
        sha256: "d90362cfa48e429d3096f644785184446145b6e38216f2eaf4c0601b8aad5a36",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-john-medium: dataset https://librivox.org; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-john-medium",
            expect: &["en_US-john-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-kathleen-low",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-kathleen-low.tar.bz2",
        name: "vits-piper-en_US-kathleen-low.tar.bz2",
        size: 67118360,
        sha256: "3dd0adaf077e19de32876608c3ac3d4a0a46a6f06310cc7a5633b3b47d762cde",
        licence: "CC0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-kathleen-low: dataset https://github.com/rhasspy/dataset-voice-kathleen; CC0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-kathleen-low",
            expect: &["en_US-kathleen-low.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-kristin-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-kristin-medium.tar.bz2",
        name: "vits-piper-en_US-kristin-medium.tar.bz2",
        size: 67259230,
        sha256: "c2206f572df2956c50b1ae3367eebce3853c663e890cba8048cd62b1e4dbe6c7",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-kristin-medium: dataset https://librivox.org; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-kristin-medium",
            expect: &["en_US-kristin-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-libritts-high",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-libritts-high.tar.bz2",
        name: "vits-piper-en_US-libritts-high.tar.bz2",
        size: 131033598,
        sha256: "d9d35056703fd38ed38e95c202a50f603fefdc8a92a7b6332c4f1a41616eac72",
        licence: "CC-BY-4.0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-libritts-high: dataset http://www.openslr.org/60/; CC-BY-4.0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-libritts-high",
            expect: &["en_US-libritts-high.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-libritts_r-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-libritts_r-medium.tar.bz2",
        name: "vits-piper-en_US-libritts_r-medium.tar.bz2",
        size: 82038311,
        sha256: "10dc268f3e371696d721486123e2705a9fc1faa113491979fde4d88dba1f1b1c",
        licence: "CC-BY-4.0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-libritts_r-medium: dataset http://www.openslr.org/141/; CC-BY-4.0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-libritts_r-medium",
            expect: &["en_US-libritts_r-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-ljspeech-high",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-ljspeech-high.tar.bz2",
        name: "vits-piper-en_US-ljspeech-high.tar.bz2",
        size: 115817679,
        sha256: "00c6408d2409050312193b0d40ae07fde28af7d3d45a56efcc55440db516b935",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-ljspeech-high: dataset https://keithito.com/LJ-Speech-Dataset/; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-ljspeech-high",
            expect: &["en_US-ljspeech-high.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-ljspeech-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-ljspeech-medium.tar.bz2",
        name: "vits-piper-en_US-ljspeech-medium.tar.bz2",
        size: 67169893,
        sha256: "3dfb4b759d8be032a4903a9538d128b0fda2a06ab1de6cbc2d93a97e2dd83dba",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-ljspeech-medium: dataset https://keithito.com/LJ-Speech-Dataset/; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-ljspeech-medium",
            expect: &["en_US-ljspeech-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-norman-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-norman-medium.tar.bz2",
        name: "vits-piper-en_US-norman-medium.tar.bz2",
        size: 67203672,
        sha256: "1f32065d480abe9abc7c7f91442125d0b34c1cc065d1e600466cac408eabf3b8",
        licence: "public domain + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-norman-medium: dataset https://librivox.org; public domain",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-norman-medium",
            expect: &["en_US-norman-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
    Part {
        id: "piper/en_US-reza_ibrahim-medium",
        url: "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-en_US-reza_ibrahim-medium.tar.bz2",
        name: "vits-piper-en_US-reza_ibrahim-medium.tar.bz2",
        size: 67214755,
        sha256: "025f5702bf39722782937aef5bc4ff9a1ef67fb0f1d0c0952c9c4ead25be19cc",
        licence: "CC0 + espeak-ng GPL-3.0",
        credit: "Piper voice en_US-reza_ibrahim-medium: dataset https://huggingface.co/datasets/mah92/Hedayatfar-Persian-Quran-Audio-Dataset, https://huggingface.co/datasets/mah92/Ibrahim-Walk-English-Quran-Audio-Dataset; CC0",
        payload: Payload::TarBz2 {
            strip: "vits-piper-en_US-reza_ibrahim-medium",
            expect: &["en_US-reza_ibrahim-medium.onnx", TOKENS_FILE, ESPEAK_CHECK_FILE],
        },
        scope: Scope::Voice,
    },
];

fn voice(key: &str) -> Option<&'static Voice> {
    VOICES.iter().find(|v| v.key == key)
}

/// The archive of a voice; None for an id the list does not have.
pub fn part(voice_id: &str) -> Option<&'static Part> {
    PARTS
        .iter()
        .find(|p| p.id.strip_prefix("piper/") == Some(voice_id))
}

/// The model file inside the voice's folder: `<key>.onnx`.
pub fn model_file(voice_id: &str) -> String {
    format!("{voice_id}.onnx")
}

/// "en_US-joe-medium" -> "en-US".
pub fn language(voice_id: &str) -> String {
    voice_id
        .split('-')
        .next()
        .unwrap_or_default()
        .replace('_', "-")
}

/// Shown name: "Joe (US, medium)".
pub fn display_name(voice_id: &str) -> Option<String> {
    let v = voice(voice_id)?;
    let country = language(voice_id)
        .split('-')
        .nth(1)
        .unwrap_or_default()
        .to_string();
    let quality = voice_id.rsplit('-').next().unwrap_or_default();
    Some(format!("{} ({country}, {quality})", v.name))
}

/// Detail without the size: "CC0", "CC-BY-4.0 · 109 speakers".
fn detail(v: &Voice) -> String {
    if v.speakers > 1 {
        format!("{} · {} speakers", v.licence, v.speakers)
    } else {
        v.licence.to_string()
    }
}

/// Everything one Piper voice needs: the runtime, then the voice's archive (one bar, S184).
pub fn manifest(voice_id: &str) -> Option<VoiceManifest> {
    Some(VoiceManifest {
        engine: EngineId::Piper,
        voice_id: voice_id.to_string(),
        parts: vec![&SHERPA_RUNTIME, part(voice_id)?],
    })
}

/// (id, shown name, detail without size) of every voice.
pub fn catalogue() -> Vec<(&'static str, String, String)> {
    VOICES
        .iter()
        .filter_map(|v| Some((v.key, display_name(v.key)?, detail(v))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_16_voices_without_mike_each_with_its_own_pinned_archive() {
        assert_eq!(catalogue().len(), 16);
        assert!(
            part("en_US-mike-medium").is_none(),
            "mike has no archive (8.3a)"
        );
        let mut ids: Vec<_> = PARTS.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 16);
        for (v, p) in VOICES.iter().zip(PARTS.iter()) {
            assert_eq!(p.id, format!("piper/{}", v.key));
            assert_eq!(
                p.url,
                format!(
                    "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-piper-{}.tar.bz2",
                    v.key
                )
            );
            assert_eq!(p.name, format!("vits-piper-{}.tar.bz2", v.key));
            assert!(p.size > 60_000_000, "{}: size pinned", v.key);
            assert_eq!(p.sha256.len(), 64, "{}", v.key);
            assert!(p
                .sha256
                .chars()
                .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
            assert!(p.licence.starts_with(v.licence));
            assert!(p.credit.contains(v.key));
            assert_eq!(p.scope, Scope::Voice);
            match p.payload {
                Payload::TarBz2 { strip, expect } => {
                    assert_eq!(strip, format!("vits-piper-{}", v.key));
                    assert!(expect.contains(&model_file(v.key).as_str()));
                    assert!(expect.contains(&TOKENS_FILE));
                    assert!(expect.contains(&ESPEAK_CHECK_FILE));
                }
                Payload::File => panic!("{}: an archive", v.key),
            }
        }
    }

    #[test]
    fn pins_match_the_contract_table() {
        let joe = part(DEFAULT_VOICE).unwrap();
        assert_eq!(joe.size, 67169394);
        assert_eq!(
            joe.sha256,
            "261b903a1fb2ce621e2b5b14233cd41223c3b9f9590f896c11daee4df22d9bd3"
        );
        let libritts = part("en_US-libritts-high").unwrap();
        assert_eq!(libritts.size, 131033598);
    }

    #[test]
    fn manifest_lists_runtime_then_the_voice_and_refuses_unknown() {
        let m = manifest(DEFAULT_VOICE).unwrap();
        assert_eq!(m.engine, EngineId::Piper);
        let ids: Vec<_> = m.parts.iter().map(|p| p.id).collect();
        assert_eq!(ids, ["runtime/sherpa-onnx", "piper/en_US-joe-medium"]);
        assert!(manifest("en_US-mike-medium").is_none());
        assert!(manifest("nobody").is_none());
    }

    #[test]
    fn names_details_and_languages() {
        assert_eq!(
            display_name("en_US-joe-medium").unwrap(),
            "Joe (US, medium)"
        );
        assert_eq!(display_name("en_GB-cori-high").unwrap(), "Cori (GB, high)");
        assert_eq!(
            display_name("en_US-reza_ibrahim-medium").unwrap(),
            "Reza Ibrahim (US, medium)"
        );
        assert_eq!(language("en_GB-alba-medium"), "en-GB");
        let rows = catalogue();
        let row = |id: &str| rows.iter().find(|r| r.0 == id).unwrap().2.clone();
        assert_eq!(row("en_US-joe-medium"), "CC0");
        assert_eq!(row("en_GB-vctk-medium"), "CC-BY-4.0 · 109 speakers");
        assert_eq!(row("en_US-ljspeech-high"), "public domain");
    }
}
