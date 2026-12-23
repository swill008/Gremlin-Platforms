// SPDX-License-Identifier: GPL-3.0-only

//! The sound player of the Play Sound action (stage J1 group C; RUST-HOST-TRAITS).
//!
//! The player is `AudioPlayer` (queue, playback thread, the three
//! playback modes) over `AudioSample` (one decoded file on one miniaudio device). Here
//! [`SoundHost`] is `AudioPlayer` line for line, and the [`SoundBackend`] / [`Sample`]
//! seams are `AudioSample`: [`RodioBackend`] decodes with rodio and plays on the default
//! device; tests put a fake behind the seam, so nothing is decoded or played.
//!
//! Differences from the old miniaudio player (labelled, see page 14 gap RUST-SOUND-DIFFS): rodio decodes with
//! Symphonia instead of miniaudio's decoders and resamples to the device's own rate; the
//! volume is applied by the mixer as a float, not as an integer multiply on 16-bit samples;
//! the text of a failed *device* open is rodio's.

use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock;
use gremlin_core::output::{PlaybackMode, SoundPlayer, SoundRequest};
use gremlin_core::sync::{lock, Event};
use gremlin_core::threads::{self, ThreadHandle};

/// The playback thread's pacing wait.
const PACE: Duration = Duration::from_millis(10);
/// How long `block` waits before it checks that the player still runs (`block`'s 0.5).
const BLOCK_POLL: Duration = Duration::from_millis(500);
/// All the time closing every device gives the audio threads at the end.
const CLOSE_ALL_LIMIT: Duration = Duration::from_millis(500);
/// How long `stop` waits for the playback thread (`join(timeout=2.0)`).
const STOP_JOIN: Duration = Duration::from_secs(2);

/// One sound on one device. Every method may be called from any
/// thread.
pub trait Sample: Send + Sync {
    /// Starts the playback (`AudioSample.play`); `Err` is the text of the failure.
    fn start(&self) -> Result<(), String>;
    /// Stops the playback; the sound ends within a moment (`cancel`). Returns at once,
    /// without waiting: a stop calls it while it holds the player's list.
    fn cancel(&self);
    /// The sound has played out or was cancelled.
    fn is_done(&self) -> bool;
    /// Waits up to `timeout` for the sound to end; true if it has (`_stream_done.wait`).
    fn wait_done(&self, timeout: Duration) -> bool;
    /// Closes the device; safe to call twice.
    fn close(&self);
    /// Cancels the sound, waits up to `timeout` for it to end, then closes the device
    /// (`AudioSample.close(timeout)`).
    fn close_within(&self, timeout: Duration) {
        self.cancel();
        self.wait_done(timeout);
        self.close();
    }
}

/// Opens sounds (decode the file, open the device).
pub trait SoundBackend: Send + Sync {
    /// `Err` is the text of the error.
    fn open(&self, file: &str, volume: i32) -> Result<Arc<dyn Sample>, String>;
}

struct State {
    /// (file, volume) waiting to play: decoded on the playback thread.
    play_list: Vec<(String, i32)>,
    /// Started sounds whose device is still open.
    playing: Vec<Arc<dyn Sample>>,
    mode: PlaybackMode,
}

struct Inner {
    backend: Arc<dyn SoundBackend>,
    state: Mutex<State>,
    /// A Run is on.
    ready: AtomicBool,
    /// The playback thread's pacing wait; real time, so a stop wakes it at once.
    wake: Arc<Event>,
    thread: Mutex<Option<ThreadHandle>>,
    /// Files already warned about (`log_once` key `play-sound-unreadable`).
    warned: Mutex<HashSet<String>>,
    /// Where a warning goes: the "user" log.
    warn: Box<dyn Fn(&str) + Send + Sync>,
}

/// The real [`SoundPlayer`]: a cheap handle, so the runtime keeps one to call `start` and
/// `stop` (a Run) and hands another to the outputs.
#[derive(Clone)]
pub struct SoundHost {
    inner: Arc<Inner>,
}

impl SoundHost {
    /// The player on the default audio device.
    pub fn new(mode: PlaybackMode) -> Self {
        Self::with_backend(Arc::new(RodioBackend), mode)
    }

    /// A player over another backend (tests).
    pub fn with_backend(backend: Arc<dyn SoundBackend>, mode: PlaybackMode) -> Self {
        Self::with_warn(
            backend,
            mode,
            Box::new(|text| log::warn!(target: "user", "{text}")),
        )
    }

    /// A player over another backend and another place for its warnings (tests).
    pub fn with_warn(
        backend: Arc<dyn SoundBackend>,
        mode: PlaybackMode,
        warn: Box<dyn Fn(&str) + Send + Sync>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                backend,
                state: Mutex::new(State {
                    play_list: Vec::new(),
                    playing: Vec::new(),
                    mode,
                }),
                ready: AtomicBool::new(false),
                wake: Arc::new(Event::new()),
                thread: Mutex::new(None),
                warned: Mutex::new(HashSet::new()),
                warn,
            }),
        }
    }

    /// A Run starts: the playback thread runs and sounds are taken (`AudioPlayer.start`).
    /// Warnings about unreadable files may be given again (`log_once.reset()` at a
    /// profile start).
    pub fn start(&self) {
        let inner = &self.inner;
        // Set here, not in the thread: a stop() right after start() must not be undone
        // when the thread starts.
        if inner.ready.swap(true, Ordering::SeqCst) {
            return;
        }
        lock(&inner.warned).clear();
        inner.wake.clear();
        let runner = Arc::clone(inner);
        let asker = Arc::clone(inner);
        let started = threads::start(
            "audio player",
            move || runner.playback(),
            Some(Box::new(move || asker.ask_to_stop())),
        );
        match started {
            Ok(handle) => *lock(&inner.thread) = Some(handle),
            Err(error) => {
                inner.ready.store(false, Ordering::SeqCst);
                log::error!(target: "system", "Play Sound: {error}");
            }
        }
    }

    /// The Run ends: queued sounds are dropped, playing ones cancelled, and the thread is
    /// waited for up to 2 s (`AudioPlayer.stop`).
    pub fn stop(&self) {
        self.inner.ask_to_stop();
        let handle = lock(&self.inner.thread).take();
        if let Some(handle) = handle {
            handle.wait(STOP_JOIN);
        }
    }
}

impl Inner {
    /// The sounds are cancelled while the list is held. The playback thread takes a sound off
    /// the list before it closes its device, so every sound cancelled here is still open, and
    /// one that has closed is never cancelled again. (Cancelled after letting the list go, a
    /// sound read from it could be closed by the playback thread before its cancel came.)
    fn ask_to_stop(&self) {
        self.ready.store(false, Ordering::SeqCst);
        self.wake.set();
        let mut state = lock(&self.state);
        state.play_list.clear();
        for sample in &state.playing {
            sample.cancel();
        }
    }

    fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    /// The next queued sound, opened and started; None if there is none or it can't be
    /// played (warned about).
    fn next_sample(&self) -> Option<Arc<dyn Sample>> {
        let (file, volume) = {
            let mut state = lock(&self.state);
            if state.play_list.is_empty() {
                return None;
            }
            state.play_list.remove(0)
        };
        let started = self.backend.open(&file, volume).and_then(|sample| {
            // Interrupted sounds stay listed until the playback thread has closed their
            // device.
            let interrupted = {
                let mut state = lock(&self.state);
                let interrupted = if state.mode == PlaybackMode::Interrupt {
                    state.playing.clone()
                } else {
                    Vec::new()
                };
                state.playing.push(Arc::clone(&sample));
                interrupted
            };
            for old in interrupted {
                old.cancel();
            }
            sample.start().map(|()| sample)
        });
        match started {
            Ok(sample) => Some(sample),
            Err(text) => {
                // A file that can't be decoded (damaged, unsupported format).
                if lock(&self.warned).insert(file.clone()) {
                    (self.warn)(&format!(
                        "Play Sound: could not play '{file}': {text} (shown once; it may keep happening)"
                    ));
                }
                None
            }
        }
    }

    /// The playback thread (`AudioPlayer._playback`).
    fn playback(&self) {
        while self.is_ready() {
            let sample = self.next_sample();
            if let Some(sample) = sample {
                if lock(&self.state).mode == PlaybackMode::Sequential {
                    self.block(&*sample);
                }
            }
            self.close_finished();
            self.wake.wait_timeout(PACE);
        }
        self.close_all();
    }

    /// Waits until the sound has played out, or until the player stopped (`block`).
    fn block(&self, sample: &dyn Sample) {
        while !sample.wait_done(BLOCK_POLL) {
            if !self.is_ready() {
                return;
            }
        }
    }

    /// Closes the devices of sounds that ended. A sound leaves the list before its device
    /// closes, and a stop cancels only what is listed while it holds the list, so a stop
    /// arriving meanwhile cannot cancel it a second time.
    fn close_finished(&self) {
        let finished: Vec<Arc<dyn Sample>> = {
            let mut state = lock(&self.state);
            let (done, running) = std::mem::take(&mut state.playing)
                .into_iter()
                .partition(|sample| sample.is_done());
            state.playing = running;
            done
        };
        for sample in finished {
            sample.close();
        }
    }

    /// At the playback thread's end: cancels and closes every sound, waiting at most 0.5 s in
    /// all for the audio threads.
    fn close_all(&self) {
        let playing = std::mem::take(&mut lock(&self.state).playing);
        let program_clock = clock::program();
        let deadline = program_clock.monotonic() + CLOSE_ALL_LIMIT;
        for sample in playing {
            sample.close_within(deadline.saturating_sub(program_clock.monotonic()));
        }
    }
}

impl SoundPlayer for SoundHost {
    fn set_playback_mode(&mut self, mode: PlaybackMode) {
        lock(&self.inner.state).mode = mode;
    }

    /// `AudioPlayer.enqueue`: with no Run on nothing plays, now or at the next Run (06 Q8).
    /// The file is opened on the playback thread, so a file that can't be decoded is warned
    /// about there and this still returns `Ok`.
    fn play(&mut self, request: SoundRequest) -> std::result::Result<(), String> {
        if self.inner.is_ready() {
            lock(&self.inner.state)
                .play_list
                .push((request.file, request.volume));
        }
        Ok(())
    }
}

/// miniaudio's text for a file it cannot decode (`DecodeError('failed to decode file',
/// code)`; -1 for a file that is not audio, -17 for an empty one: golden
/// `sound_expected.json`).
fn decode_error_text(code: i32) -> String {
    format!("('failed to decode file', {code})")
}

/// rodio on the default output device: one device per sound, closed when it ends (like
/// one playback device per sample).
pub struct RodioBackend;

impl SoundBackend for RodioBackend {
    fn open(&self, file: &str, volume: i32) -> Result<Arc<dyn Sample>, String> {
        let handle = File::open(file).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                // FileNotFoundError(path).
                file.to_owned()
            } else {
                error.to_string()
            }
        })?;
        let empty = handle
            .metadata()
            .map(|meta| meta.len() == 0)
            .unwrap_or(false);
        let source = rodio::Decoder::try_from(BufReader::new(handle))
            .map_err(|_| decode_error_text(if empty { -17 } else { -1 }))?;
        let mut device =
            rodio::DeviceSinkBuilder::open_default_sink().map_err(|error| error.to_string())?;
        device.log_on_drop(false);
        let player = rodio::Player::connect_new(device.mixer());
        // clamp(play_volume / 100, 0, 1).
        player.set_volume((volume as f32 / 100.0).clamp(0.0, 1.0));
        player.pause();
        player.append(source);
        Ok(Arc::new(RodioSample {
            player,
            device: Mutex::new(Some(device)),
            tick: Event::new(),
        }))
    }
}

struct RodioSample {
    player: rodio::Player,
    /// Held until `close` (the device closes when it is dropped).
    device: Mutex<Option<rodio::MixerDeviceSink>>,
    /// Never set: a poll delay.
    tick: Event,
}

impl Sample for RodioSample {
    fn start(&self) -> Result<(), String> {
        self.player.play();
        Ok(())
    }

    fn cancel(&self) {
        self.player.stop();
    }

    fn is_done(&self) -> bool {
        self.player.empty()
    }

    fn wait_done(&self, timeout: Duration) -> bool {
        let poll = Duration::from_millis(5);
        let mut waited = Duration::ZERO;
        while !self.is_done() {
            if waited >= timeout {
                return false;
            }
            let step = poll.min(timeout - waited);
            self.tick.wait_timeout(step);
            waited += step;
        }
        true
    }

    fn close(&self) {
        self.player.stop();
        drop(lock(&self.device).take());
    }
}

#[cfg(test)]
mod tests;
