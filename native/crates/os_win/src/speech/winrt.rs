// SPDX-License-Identifier: GPL-3.0-only

//! The real speech engine: the Windows `SpeechSynthesizer` (the API underneath Qt's `winrt`
//! engine, so the voices and their names are the ones the old program listed), played through rodio.
//!
//! Qt's engine synthesises the text to an audio stream and plays that stream on the audio
//! device; so does this one, through the shared player (`audio_out`). No automated test
//! calls it (it would speak); the logic around it is tested over fakes in
//! `speech/tests.rs`, and `voices_can_be_listed` (ignored; run by hand) lists the installed
//! voices without speaking.
//!
//! Matches Qt 6.11.2's `qtspeech/src/plugins/tts/winrt/qtexttospeech_winrt.cpp`:
//! `setRate` (-1..0 -> 0.5..1.0, 0..1 -> 1.0..6.0; Voice Settings' Speed multiplies it,
//! `Prosody::windows_rate`), `setPitch` (pitch + 1), `setVolume` (the synthesizer's
//! `AudioVolume`; Voice Settings' Volume multiplies it); a setter whose value Windows refuses
//! leaves the old value. The engine is Ready until the audio sink is active
//! (`sinkStateChanged`), so `is_ready` is false only while sound is playing; `stop()`
//! closes the pending synthesis and, when the sink was active, destroying the sink emits
//! `stateChanged(Ready)` before `stop()` returns (`QPlatformAudioSinkImplementation::~...`
//! calls `stop()`, which calls `updateStreamState(Stopped)`, in qtmultimedia's
//! `qaudio_platform_implementation_support_p.h`); `say()` stops first.

use std::sync::Arc;

use gremlin_core::threads;
use gremlin_core::voice::{EngineId, Utterance, VoiceInfo};
use windows::core::HSTRING;
use windows::Media::SpeechSynthesis::{
    SpeechSynthesizer, SpeechSynthesizerOptions, VoiceInformation,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use super::audio_out::{self, Clip, Generation};
use super::{EngineFactory, EngineHooks, SpeechEngine};

/// `setPitch`: `AudioPitch` is the pitch plus 1 (native range 0..2); None when refused.
pub fn audio_pitch(pitch: f64) -> Option<f64> {
    let native = pitch + 1.0;
    (0.0..=2.0).contains(&native).then_some(native)
}

/// `setVolume`: `AudioVolume` as given (native range 0..1); None when refused.
pub fn audio_volume(volume: f64) -> Option<f64> {
    (0.0..=1.0).contains(&volume).then_some(volume)
}

/// Makes the Windows engine.
pub struct WinrtFactory;

impl EngineFactory for WinrtFactory {
    fn id(&self) -> EngineId {
        EngineId::Windows
    }

    fn engine_listed(&self) -> bool {
        init_winrt();
        SpeechSynthesizer::new().is_ok()
    }

    fn create(&self, hooks: EngineHooks) -> Result<Box<dyn SpeechEngine>, String> {
        init_winrt();
        let synthesizer = SpeechSynthesizer::new().map_err(|e| e.message())?;
        let options = synthesizer.Options().map_err(|e| e.message())?;
        Ok(Box::new(WinrtEngine {
            synthesizer,
            options,
            generation: Arc::new(Generation::default()),
            hooks,
        }))
    }
}

/// Windows Runtime on this thread, free-threaded. The result is ignored: the thread may
/// already have it (in another mode, as the main thread does).
fn init_winrt() {
    // SAFETY: RoInitialize takes only the apartment kind and is safe to repeat.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
}

/// A voice's row: its display name is its id (the name the old setting stored); the
/// detail line is its language.
fn voice_info(voice: &VoiceInformation) -> Option<VoiceInfo> {
    let name = voice.DisplayName().ok()?.to_string();
    let language = voice.Language().map(|l| l.to_string()).unwrap_or_default();
    Some(VoiceInfo {
        id: name.clone(),
        name,
        detail: language.clone(),
        language,
        needs_download: false,
        download_bytes: 0,
    })
}

struct WinrtEngine {
    synthesizer: SpeechSynthesizer,
    options: SpeechSynthesizerOptions,
    generation: Arc<Generation>,
    hooks: EngineHooks,
}

impl SpeechEngine for WinrtEngine {
    fn id(&self) -> EngineId {
        EngineId::Windows
    }

    fn voices(&self) -> Vec<VoiceInfo> {
        let Ok(all) = SpeechSynthesizer::AllVoices() else {
            return Vec::new();
        };
        all.into_iter().filter_map(|v| voice_info(&v)).collect()
    }

    fn set_voice(&mut self, voice_id: &str) -> bool {
        let Ok(all) = SpeechSynthesizer::AllVoices() else {
            return false;
        };
        all.into_iter()
            .find(|voice| voice.DisplayName().is_ok_and(|n| n == voice_id))
            .is_some_and(|voice| self.synthesizer.SetVoice(&voice).is_ok())
    }

    fn can_speak(&self) -> Result<(), String> {
        Ok(())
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
        let prosody = utterance.prosody;
        if let Some(native) = prosody.windows_rate() {
            let _ = self.options.SetSpeakingRate(native);
        }
        if let Some(native) = audio_volume(prosody.volume()) {
            let _ = self.options.SetAudioVolume(native);
        }
        if let Some(native) = audio_pitch(prosody.pitch) {
            let _ = self.options.SetAudioPitch(native);
        }
        // say() stops the speech going on first (any Ready this causes is not handled here:
        // the queue never says while speaking, except after its own stop).
        let id = self.generation.begin();
        let generation = Arc::clone(&self.generation);
        let on_ready = Arc::clone(&self.hooks.on_ready);
        let synthesizer = self.synthesizer.clone();
        let text = HSTRING::from(utterance.text.as_str());
        let started = threads::start(
            "text to speech",
            move || {
                init_winrt();
                utter(&synthesizer, &text, &generation, id);
                // Ended on its own (not replaced or stopped): the engine is Ready again.
                if generation.finished(id) {
                    on_ready();
                }
            },
            None,
        );
        if let Err(error) = started {
            log::error!(target: "system", "Text to Speech: {error}");
            self.generation.quiet();
        }
    }
}

/// Synthesises `text` and plays it until it ends or is replaced or stopped. The volume is
/// the synthesizer's (`AudioVolume`), so the player plays at full volume.
fn utter(synthesizer: &SpeechSynthesizer, text: &HSTRING, generation: &Generation, id: u64) {
    let Some(bytes) = synthesise(synthesizer, text) else {
        return;
    };
    let played = audio_out::play(
        Clip::Encoded(bytes),
        1.0,
        &|| generation.is_current(id),
        &|| {
            generation.playing(id);
        },
    );
    if let Err(error) = played {
        log::debug!(target: "system", "Text to Speech: {error}");
    }
}

fn synthesise(synthesizer: &SpeechSynthesizer, text: &HSTRING) -> Option<Vec<u8>> {
    let stream = synthesizer
        .SynthesizeTextToStreamAsync(text)
        .ok()?
        .join()
        .ok()?;
    let size = u32::try_from(stream.Size().ok()?).ok()?;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    reader.LoadAsync(size).ok()?.join().ok()?;
    let mut bytes = vec![0u8; usize::try_from(size).ok()?];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Qt's `setPitch` and `setVolume` (qtexttospeech_winrt.cpp); `setRate` is
    /// `Prosody::windows_rate` (core voice tests).
    #[test]
    fn pitch_and_volume_map_like_qt() {
        assert_eq!(audio_pitch(-1.0), Some(0.0));
        assert_eq!(audio_pitch(0.25), Some(1.25));
        assert_eq!(audio_pitch(1.0), Some(2.0));
        assert_eq!(audio_pitch(1.5), None);
        assert_eq!(audio_volume(0.8), Some(0.8));
        assert_eq!(audio_volume(1.2), None);
    }

    /// Lists the installed voices (no speech). Run by hand:
    /// `cargo test -p gremlin_os_win voices_can_be_listed -- --ignored`.
    #[test]
    #[ignore = "reads the machine's installed voices"]
    fn voices_can_be_listed() {
        let engine = WinrtFactory
            .create(EngineHooks::none())
            .map_err(|e| e.to_string());
        let engine = engine.expect("engine");
        let voices = engine.voices();
        assert!(!voices.is_empty(), "no voices installed");
    }
}
