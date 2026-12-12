// SPDX-License-Identifier: GPL-3.0-only

//! The real speech engine: the Windows `SpeechSynthesizer` (the API underneath Qt's `winrt`
//! engine, so the voices and their names are the ones Python lists), played through rodio.
//!
//! Qt's engine synthesises the text to an audio stream and plays that stream on the audio
//! device; so does this one. No automated test calls it (it would speak); the logic around
//! it is tested over fakes in `speech/tests.rs`, and `voices_can_be_listed` (ignored; run by
//! hand) lists the installed voices without speaking.
//!
//! UNVERIFIED against Qt (page 14 gap RUST-SPEECH-MAPPING): how Qt maps `setRate` and
//! `setPitch` (-1..1) onto `SpeakingRate` (0.5..6.0, 1.0 default) and `AudioPitch` (0..2,
//! 1.0 default). [`speaking_rate`] and [`audio_pitch`] are the straight line through the
//! default that reaches both ends of each range; Qt's source was not available to read.

use std::io::Cursor;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gremlin_core::sync::Event;
use gremlin_core::threads;
use windows::core::HSTRING;
use windows::Media::SpeechSynthesis::{SpeechSynthesizer, SpeechSynthesizerOptions};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

use super::{EngineFactory, SpeechEngine};

/// `SpeakingRate` for Qt's rate -1..1: -1 is the slowest (0.5), 0 the default (1.0), 1 the
/// fastest (6.0).
pub fn speaking_rate(rate: f64) -> f64 {
    let rate = rate.clamp(-1.0, 1.0);
    if rate < 0.0 {
        1.0 + rate * 0.5
    } else {
        1.0 + rate * 5.0
    }
}

/// `AudioPitch` for Qt's pitch -1..1: 0..2 with 1.0 the default.
pub fn audio_pitch(pitch: f64) -> f64 {
    1.0 + pitch.clamp(-1.0, 1.0)
}

/// How often an utterance's thread checks that it was not stopped.
const POLL: Duration = Duration::from_millis(10);

/// Makes the Windows engine.
pub struct WinrtFactory;

impl EngineFactory for WinrtFactory {
    fn engine_listed(&self) -> bool {
        init_winrt();
        SpeechSynthesizer::new().is_ok()
    }

    fn create(
        &self,
        on_ready: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Box<dyn SpeechEngine>, String> {
        init_winrt();
        let synthesizer = SpeechSynthesizer::new().map_err(|e| e.message())?;
        let options = synthesizer.Options().map_err(|e| e.message())?;
        Ok(Box::new(WinrtEngine {
            synthesizer,
            options,
            shared: Arc::new(Shared::default()),
            on_ready,
        }))
    }
}

/// Windows Runtime on this thread, free-threaded. The result is ignored: the thread may
/// already have it (in another mode, as the main thread does).
fn init_winrt() {
    // SAFETY: RoInitialize takes only the apartment kind and is safe to repeat.
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
}

#[derive(Default)]
struct Shared {
    /// Each `say` and `stop` moves it on; an utterance whose number is not the current one
    /// has been replaced or stopped.
    generation: AtomicU64,
    speaking: AtomicBool,
}

struct WinrtEngine {
    synthesizer: SpeechSynthesizer,
    options: SpeechSynthesizerOptions,
    shared: Arc<Shared>,
    on_ready: Arc<dyn Fn() + Send + Sync>,
}

impl SpeechEngine for WinrtEngine {
    fn voices(&self) -> Vec<String> {
        let Ok(all) = SpeechSynthesizer::AllVoices() else {
            return Vec::new();
        };
        all.into_iter()
            .filter_map(|voice| voice.DisplayName().ok())
            .map(|name| name.to_string())
            .collect()
    }

    fn set_voice(&mut self, name: &str) -> bool {
        let Ok(all) = SpeechSynthesizer::AllVoices() else {
            return false;
        };
        all.into_iter()
            .find(|voice| voice.DisplayName().is_ok_and(|n| n == name))
            .is_some_and(|voice| self.synthesizer.SetVoice(&voice).is_ok())
    }

    fn failed(&self) -> bool {
        false
    }

    fn is_ready(&self) -> bool {
        !self.shared.speaking.load(Ordering::SeqCst)
    }

    fn stop(&mut self) -> bool {
        self.shared.generation.fetch_add(1, Ordering::SeqCst);
        self.shared.speaking.swap(false, Ordering::SeqCst)
    }

    fn say(&mut self, text: &str, rate: f64, volume: f64, pitch: f64) {
        let _ = self.options.SetSpeakingRate(speaking_rate(rate));
        let _ = self.options.SetAudioPitch(audio_pitch(pitch));
        let id = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.shared.speaking.store(true, Ordering::SeqCst);
        let shared = Arc::clone(&self.shared);
        let on_ready = Arc::clone(&self.on_ready);
        let synthesizer = self.synthesizer.clone();
        let text = HSTRING::from(text);
        let volume = volume.clamp(0.0, 1.0) as f32;
        let started = threads::start(
            "text to speech",
            move || {
                init_winrt();
                utter(&synthesizer, &text, volume, &shared, id);
                // Ended on its own (not replaced or stopped): the engine is Ready again.
                if shared.generation.load(Ordering::SeqCst) == id
                    && shared.speaking.swap(false, Ordering::SeqCst)
                {
                    on_ready();
                }
            },
            None,
        );
        if let Err(error) = started {
            log::error!(target: "system", "Text to Speech: {error}");
            self.shared.speaking.store(false, Ordering::SeqCst);
        }
    }
}

/// Synthesises `text` and plays it until it ends or is replaced or stopped.
fn utter(synthesizer: &SpeechSynthesizer, text: &HSTRING, volume: f32, shared: &Shared, id: u64) {
    let Some(bytes) = synthesise(synthesizer, text) else {
        return;
    };
    if shared.generation.load(Ordering::SeqCst) != id {
        return;
    }
    let Ok(source) = rodio::Decoder::try_from(Cursor::new(bytes)) else {
        return;
    };
    let Ok(mut device) = rodio::DeviceSinkBuilder::open_default_sink() else {
        return;
    };
    device.log_on_drop(false);
    let player = rodio::Player::connect_new(device.mixer());
    player.set_volume(volume);
    player.append(source);
    let tick = Event::new();
    while !player.empty() {
        if shared.generation.load(Ordering::SeqCst) != id {
            player.stop();
            return;
        }
        tick.wait_timeout(POLL);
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

    #[test]
    fn rate_and_pitch_reach_both_ends_through_the_default() {
        assert_eq!(speaking_rate(-1.0), 0.5);
        assert_eq!(speaking_rate(0.0), 1.0);
        assert_eq!(speaking_rate(1.0), 6.0);
        assert_eq!(speaking_rate(7.0), 6.0);
        assert_eq!(audio_pitch(-1.0), 0.0);
        assert_eq!(audio_pitch(0.0), 1.0);
        assert_eq!(audio_pitch(1.0), 2.0);
    }

    /// Lists the installed voices (no speech). Run by hand:
    /// `cargo test -p gremlin_os_win voices_can_be_listed -- --ignored`.
    #[test]
    #[ignore = "reads the machine's installed voices"]
    fn voices_can_be_listed() {
        let engine = WinrtFactory
            .create(Arc::new(|| {}))
            .map_err(|e| e.to_string());
        let engine = engine.expect("engine");
        let voices = engine.voices();
        assert!(!voices.is_empty(), "no voices installed");
    }
}
