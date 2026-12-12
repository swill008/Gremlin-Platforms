// SPDX-License-Identifier: GPL-3.0-only

//! The real speech engine: the Windows `SpeechSynthesizer` (the API underneath Qt's `winrt`
//! engine, so the voices and their names are the ones Python lists), played through rodio.
//!
//! Qt's engine synthesises the text to an audio stream and plays that stream on the audio
//! device; so does this one. No automated test calls it (it would speak); the logic around
//! it is tested over fakes in `speech/tests.rs`, and `voices_can_be_listed` (ignored; run by
//! hand) lists the installed voices without speaking.
//!
//! Matches Qt 6.11.2's `qtspeech/src/plugins/tts/winrt/qtexttospeech_winrt.cpp`:
//! `setRate` (-1..0 -> 0.5..1.0, 0..1 -> 1.0..6.0), `setPitch` (pitch + 1), `setVolume`
//! (the synthesizer's `AudioVolume`, unchanged); a setter whose value Windows refuses
//! leaves the old value. The engine is Ready until the audio sink is active
//! (`sinkStateChanged`), so `is_ready` is false only while sound is playing; `stop()`
//! closes the pending synthesis and, when the sink was active, destroying the sink emits
//! `stateChanged(Ready)` before `stop()` returns (`QPlatformAudioSinkImplementation::~...`
//! calls `stop()`, which calls `updateStreamState(Stopped)`, in qtmultimedia's
//! `qaudio_platform_implementation_support_p.h`); `say()` stops first.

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

/// `QTextToSpeechEngineWinRT::setRate`: `SpeakingRate` for Qt's rate; None when Windows
/// refuses it (the native range is 0.5 to 6.0) and the old rate stays.
pub fn speaking_rate(rate: f64) -> Option<f64> {
    let native = if rate < 0.0 {
        0.5 * rate + 1.0
    } else {
        rate * 5.0 + 1.0
    };
    (0.5..=6.0).contains(&native).then_some(native)
}

/// `setPitch`: `AudioPitch` is the pitch plus 1 (native range 0..2); None when refused.
pub fn audio_pitch(pitch: f64) -> Option<f64> {
    let native = pitch + 1.0;
    (0.0..=2.0).contains(&native).then_some(native)
}

/// `setVolume`: `AudioVolume` as given (native range 0..1); None when refused.
pub fn audio_volume(volume: f64) -> Option<f64> {
    (0.0..=1.0).contains(&volume).then_some(volume)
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

impl Shared {
    /// `say()`: stops what goes on (a later number replaces it); the engine is Ready
    /// while the new text is being synthesised.
    fn begin(&self) -> u64 {
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.speaking.store(false, Ordering::SeqCst);
        id
    }

    /// The audio sink became active (`sinkStateChanged(Active)`): Speaking, unless the
    /// utterance was replaced or stopped meanwhile.
    fn playing(&self, id: u64) -> bool {
        if self.generation.load(Ordering::SeqCst) != id {
            return false;
        }
        self.speaking.store(true, Ordering::SeqCst);
        true
    }

    /// The sound ended on its own: true when that moves the engine to Ready.
    fn finished(&self, id: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == id && self.speaking.swap(false, Ordering::SeqCst)
    }

    /// `stop()`: true when the sink was active, so destroying it emitted Ready.
    fn stop(&self) -> bool {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.speaking.swap(false, Ordering::SeqCst)
    }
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
        self.shared.stop()
    }

    fn say(&mut self, text: &str, rate: f64, volume: f64, pitch: f64) {
        if let Some(native) = speaking_rate(rate) {
            let _ = self.options.SetSpeakingRate(native);
        }
        if let Some(native) = audio_volume(volume) {
            let _ = self.options.SetAudioVolume(native);
        }
        if let Some(native) = audio_pitch(pitch) {
            let _ = self.options.SetAudioPitch(native);
        }
        // say() stops the speech going on first (any Ready this causes is not handled here:
        // the queue never says while speaking, except after its own stop).
        let id = self.shared.begin();
        let shared = Arc::clone(&self.shared);
        let on_ready = Arc::clone(&self.on_ready);
        let synthesizer = self.synthesizer.clone();
        let text = HSTRING::from(text);
        let started = threads::start(
            "text to speech",
            move || {
                init_winrt();
                utter(&synthesizer, &text, &shared, id);
                // Ended on its own (not replaced or stopped): the engine is Ready again.
                if shared.finished(id) {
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
fn utter(synthesizer: &SpeechSynthesizer, text: &HSTRING, shared: &Shared, id: u64) {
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
    player.append(source);
    // The audio sink is active: Qt's state is Speaking from here (`sinkStateChanged`).
    if !shared.playing(id) {
        return;
    }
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

    /// Qt's `setRate`, `setPitch` and `setVolume` (qtexttospeech_winrt.cpp).
    #[test]
    fn rate_pitch_and_volume_map_like_qt() {
        assert_eq!(speaking_rate(-1.0), Some(0.5));
        assert_eq!(speaking_rate(-0.5), Some(0.75));
        assert_eq!(speaking_rate(0.0), Some(1.0));
        assert_eq!(speaking_rate(0.5), Some(3.5));
        assert_eq!(speaking_rate(1.0), Some(6.0));
        assert_eq!(speaking_rate(7.0), None);
        assert_eq!(speaking_rate(-3.0), None);
        assert_eq!(audio_pitch(-1.0), Some(0.0));
        assert_eq!(audio_pitch(0.25), Some(1.25));
        assert_eq!(audio_pitch(1.0), Some(2.0));
        assert_eq!(audio_pitch(1.5), None);
        assert_eq!(audio_volume(0.8), Some(0.8));
        assert_eq!(audio_volume(1.2), None);
    }

    /// Qt's states: Ready while synthesising, Speaking once the sound plays; `stop()` says
    /// Ready only when it was playing; a replaced utterance never says Ready.
    #[test]
    fn the_engine_is_ready_until_the_sound_plays() {
        let shared = Shared::default();
        let first = shared.begin();
        assert!(
            !shared.speaking.load(Ordering::SeqCst),
            "synthesising is Ready"
        );
        assert!(!shared.stop(), "stop before the sound plays emits nothing");
        assert!(!shared.playing(first), "a stopped utterance never plays");
        let second = shared.begin();
        assert!(shared.playing(second));
        assert!(shared.speaking.load(Ordering::SeqCst));
        let third = shared.begin();
        assert!(
            !shared.finished(second),
            "a replaced utterance is not an end"
        );
        assert!(shared.playing(third));
        assert!(shared.finished(third));
        assert!(!shared.finished(third), "Ready once");
        let fourth = shared.begin();
        assert!(shared.playing(fourth));
        assert!(shared.stop(), "stop while playing emits Ready");
        assert!(!shared.finished(fourth));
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
