// SPDX-License-Identifier: GPL-3.0-only

//! The shared player for made speech (09 S191; contract section 3): every engine plays its
//! sound the same way, through rodio on the default audio device, on the engine's own
//! program thread. Cut out of `winrt.rs`'s `utter`, with its generation counter
//! ([`Generation`], Qt's Ready/Speaking states) shared by every engine.
//!
//! No automated test opens the audio device; [`Generation`] and the clip checks are tested
//! here.

use std::io::Cursor;
use std::num::NonZero;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use gremlin_core::sync::Event;
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
};

/// How often a playing clip checks that it was not stopped.
const POLL: Duration = Duration::from_millis(10);

/// Made speech.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    /// Samples from a neural model (f32, interleaved when `channels` > 1).
    Pcm {
        samples: Vec<f32>,
        sample_rate: u32,
        channels: u16,
    },
    /// A WAV or MP3 file in memory (rodio decodes it).
    Encoded(Vec<u8>),
}

/// The rodio source of a clip; Err when it can't be played.
fn source(clip: Clip) -> Result<Box<dyn rodio::Source + Send>, String> {
    match clip {
        Clip::Pcm {
            samples,
            sample_rate,
            channels,
        } => {
            let channels = NonZero::new(channels).ok_or("no audio channels")?;
            let rate = NonZero::new(sample_rate).ok_or("no sample rate")?;
            Ok(Box::new(rodio::buffer::SamplesBuffer::new(
                channels, rate, samples,
            )))
        }
        Clip::Encoded(bytes) => rodio::Decoder::try_from(Cursor::new(bytes))
            .map(|decoder| Box::new(decoder) as Box<dyn rodio::Source + Send>)
            .map_err(|error| format!("the sound can't be read: {error}")),
    }
}

/// Plays until it ends (`Ok(true)`) or `current()` turns false (`Ok(false)`; stopped within
/// 10 ms). `playing()` is called once when the sink is active (Qt's Speaking). `volume` is
/// 0..1 (clamped). Err when the clip can't be decoded or no audio device opens.
pub fn play(
    clip: Clip,
    volume: f32,
    current: &dyn Fn() -> bool,
    playing: &dyn Fn(),
) -> Result<bool, String> {
    let source = source(clip)?;
    if !current() {
        return Ok(false);
    }
    let mut device = rodio::DeviceSinkBuilder::open_default_sink()
        .map_err(|error| format!("no audio device: {error}"))?;
    device.log_on_drop(false);
    let player = rodio::Player::connect_new(device.mixer());
    player.set_volume(if volume.is_nan() {
        0.0
    } else {
        volume.clamp(0.0, 1.0)
    });
    player.append(source);
    if !current() {
        player.stop();
        return Ok(false);
    }
    playing();
    let tick = Event::new();
    while !player.empty() {
        if !current() {
            player.stop();
            return Ok(false);
        }
        tick.wait_timeout(POLL);
    }
    Ok(true)
}

/// Below-normal priority for the calling thread (S191), for synthesis threads.
pub fn lower_this_thread() {
    // SAFETY: the pseudo handle of the calling thread and a valid priority; a refusal only
    // leaves the priority as it was.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}

/// The phrase counter every engine shares (was `winrt.rs`'s `Shared`): each `begin` and
/// `stop` moves it on; a phrase whose number is not the current one has been replaced or
/// stopped (newest phrase wins, S57).
#[derive(Debug, Default)]
pub struct Generation {
    generation: AtomicU64,
    speaking: AtomicBool,
}

impl Generation {
    /// A new phrase (`say()`): the one before stops; the engine is Ready while the new one
    /// is being made.
    pub fn begin(&self) -> u64 {
        let id = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.speaking.store(false, Ordering::SeqCst);
        id
    }

    /// Still the newest phrase, not stopped.
    pub fn is_current(&self, id: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == id
    }

    /// The audio sink became active: Speaking, unless the phrase was replaced or stopped.
    pub fn playing(&self, id: u64) -> bool {
        if !self.is_current(id) {
            return false;
        }
        self.speaking.store(true, Ordering::SeqCst);
        true
    }

    /// The sound ended on its own: true when that moves the engine to Ready.
    pub fn finished(&self, id: u64) -> bool {
        self.is_current(id) && self.speaking.swap(false, Ordering::SeqCst)
    }

    /// `stop()`: true when the sink was active (so Ready is signalled).
    pub fn stop(&self) -> bool {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.speaking.swap(false, Ordering::SeqCst)
    }

    /// Sound is playing now.
    pub fn is_speaking(&self) -> bool {
        self.speaking.load(Ordering::SeqCst)
    }

    /// A phrase could not be played: Ready again with no signal.
    pub fn quiet(&self) {
        self.speaking.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Qt's states: Ready while synthesising, Speaking once the sound plays; `stop()` says
    /// Ready only when it was playing; a replaced phrase never says Ready. (Moved from
    /// winrt.rs's `the_engine_is_ready_until_the_sound_plays`.)
    #[test]
    fn the_engine_is_ready_until_the_sound_plays() {
        let gen = Generation::default();
        let first = gen.begin();
        assert!(!gen.is_speaking(), "synthesising is Ready");
        assert!(!gen.stop(), "stop before the sound plays emits nothing");
        assert!(!gen.is_current(first));
        assert!(!gen.playing(first), "a stopped phrase never plays");
        let second = gen.begin();
        assert!(gen.is_current(second));
        assert!(gen.playing(second));
        assert!(gen.is_speaking());
        let third = gen.begin();
        assert!(!gen.finished(second), "a replaced phrase is not an end");
        assert!(gen.playing(third));
        assert!(gen.finished(third));
        assert!(!gen.finished(third), "Ready once");
        let fourth = gen.begin();
        assert!(gen.playing(fourth));
        assert!(gen.stop(), "stop while playing emits Ready");
        assert!(!gen.finished(fourth));
    }

    /// A clip that can't be played is refused before any audio device is opened, and a
    /// phrase stopped before playback never opens one either. New: fails on the old code
    /// (no shared player existed).
    #[test]
    fn bad_clips_and_stopped_phrases_open_no_device() {
        fn never() {
            panic!("playing() must not be called");
        }
        let bad_rate = Clip::Pcm {
            samples: vec![0.0; 4],
            sample_rate: 0,
            channels: 1,
        };
        assert!(play(bad_rate, 1.0, &|| true, &never).is_err());
        let no_channels = Clip::Pcm {
            samples: vec![0.0; 4],
            sample_rate: 22050,
            channels: 0,
        };
        assert!(play(no_channels, 1.0, &|| true, &never).is_err());
        assert!(play(
            Clip::Encoded(b"not a sound".to_vec()),
            1.0,
            &|| true,
            &never
        )
        .is_err());
        let fine = Clip::Pcm {
            samples: vec![0.0; 4],
            sample_rate: 22050,
            channels: 1,
        };
        assert_eq!(play(fine, 1.0, &|| false, &never), Ok(false));
    }
}
