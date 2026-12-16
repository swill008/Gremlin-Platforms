// SPDX-License-Identifier: GPL-3.0-only

//! Samples of a frozen window thread (Response Times, 01 S205): where it is stuck, also when no
//! timed step covers it.
//!
//! [`WindowThreadSampler`] is the program's `gremlin_core::trace_response::Sampler`. The beat
//! poster calls it once per tick while the window thread does not answer; it never stops that
//! thread for longer than the copy of its registers and stack (`stall_report::capture`: only
//! system calls run while it is stopped, everything that allocates is made before).
//!
//! The poster never waits without a limit and never makes a freeze longer: the sample is taken
//! on a small worker thread of its own (the walk looks modules up, which can need the loader
//! lock the stuck thread may hold), and the poster waits [`SAMPLE_LIMIT`] for it. A sample that
//! is not ready then is a line "not available"; while the worker is still busy a tick asks for
//! no new one and the next tick tries again. The time the poster spends here is reported to the
//! Response Times state, so it is never mistaken for a late timer.
//!
//! A frame is `module+0xoffset`, the offset from the module's base: nothing else is looked up
//! while the window is frozen (no `.pdb`, no symbol loading). `tools/resolve_freeze.py` turns
//! the offsets into function names and source lines later, from the matching .exe and .pdb;
//! the entry says the program's version, commit and exe build id for that.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::PCWSTR;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;

use gremlin_core::sync::{lock, Event};
use gremlin_core::threads;
use gremlin_core::trace_response::Sampler;

use crate::stall_report;

/// How long the poster waits for one sample.
pub const SAMPLE_LIMIT: Duration = Duration::from_millis(300);
/// How often the worker looks whether it should end.
const WORKER_POLL: Duration = Duration::from_millis(500);

type Reply = (u64, Result<Vec<String>, String>);

struct Link {
    requests: SyncSender<u64>,
    replies: Receiver<Reply>,
    next: u64,
}

/// The program's sampler of the window thread.
pub struct WindowThreadSampler {
    thread: u32,
    program: String,
    link: Mutex<Option<Link>>,
    stop: Arc<Event>,
}

impl WindowThreadSampler {
    /// Made on the window thread (or with its id): `label` is what the program says about
    /// itself ("version 2.0.2, commit abc"); the exe's build id is added to it.
    pub fn new(thread: u32, label: &str) -> Self {
        Self {
            thread,
            program: format!("{label}, exe build id {}", exe_build_id()),
            link: Mutex::new(None),
            stop: Arc::new(Event::new()),
        }
    }

    /// Ends the worker.
    pub fn stop(&self) {
        self.stop.set();
    }

    fn start_worker(&self) -> Result<Link, String> {
        let (request_tx, request_rx) = mpsc::sync_channel::<u64>(1);
        let (reply_tx, reply_rx) = mpsc::channel::<Reply>();
        let (thread, stop) = (self.thread, Arc::clone(&self.stop));
        let stopper = Arc::clone(&self.stop);
        threads::start(
            "freeze sampler",
            move || worker(thread, &request_rx, &reply_tx, &stop),
            Some(threads::stop_on(&stopper)),
        )
        .map_err(|e| format!("the sampler thread did not start ({e})"))?;
        Ok(Link {
            requests: request_tx,
            replies: reply_rx,
            next: 0,
        })
    }
}

impl Sampler for WindowThreadSampler {
    fn sample(&self) -> Result<Vec<String>, String> {
        let mut slot = lock(&self.link);
        if slot.is_none() {
            *slot = Some(self.start_worker()?);
        }
        let Some(link) = slot.as_mut() else {
            return Err("no sampler".to_owned());
        };
        let mut ended = false;
        let result = ask(link, &mut ended);
        if ended {
            // The worker is gone: the next sample starts a new one.
            *slot = None;
        }
        result
    }

    fn program(&self) -> String {
        self.program.clone()
    }
}

/// One sample from the worker, within [`SAMPLE_LIMIT`]; `ended` when the worker is gone.
fn ask(link: &mut Link, ended: &mut bool) -> Result<Vec<String>, String> {
    // Answers of samples that came too late.
    while link.replies.try_recv().is_ok() {}
    link.next += 1;
    let id = link.next;
    match link.requests.try_send(id) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            return Err("the sampler is still busy with an earlier sample".to_owned());
        }
        Err(TrySendError::Disconnected(_)) => {
            *ended = true;
            return Err("the sampler thread ended".to_owned());
        }
    }
    // An older answer may still be on its way: look at a few, never wait without a limit.
    for _ in 0..4 {
        match link.replies.recv_timeout(SAMPLE_LIMIT) {
            Ok((got, result)) if got == id => return result,
            Ok(_) => {}
            Err(RecvTimeoutError::Timeout) => {
                return Err(format!(
                    "the sample was not ready after {} ms",
                    SAMPLE_LIMIT.as_millis()
                ));
            }
            Err(RecvTimeoutError::Disconnected) => {
                *ended = true;
                return Err("the sampler thread ended".to_owned());
            }
        }
    }
    Err("no answer to this sample".to_owned())
}

fn worker(thread: u32, requests: &Receiver<u64>, replies: &Sender<Reply>, stop: &Event) {
    let mut namer = Namer::default();
    loop {
        match requests.recv_timeout(WORKER_POLL) {
            Ok(id) => {
                let result = stall_report::sample_native_pcs(thread)
                    .map(|pcs| pcs.into_iter().map(|pc| namer.frame(pc)).collect());
                if replies.send((id, result)).is_err() {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if stop.is_set() {
                    return;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Turns code addresses into frame texts; lives on the worker.
#[derive(Default)]
struct Namer {
    /// base -> file name.
    files: HashMap<usize, String>,
}

impl Namer {
    fn frame(&mut self, pc: u64) -> String {
        let base = stall_report::module_of(pc);
        if base == 0 {
            return format!("0x{pc:x}");
        }
        let name = self
            .files
            .entry(base)
            .or_insert_with(|| {
                let path = stall_report::module_path(base);
                path.rsplit(['\\', '/'])
                    .next()
                    .filter(|n| !n.is_empty())
                    .map_or_else(|| format!("0x{base:x}"), str::to_owned)
            })
            .clone();
        format!("{name}+0x{:x}", pc - base as u64)
    }
}

fn exe_base() -> usize {
    // SAFETY: the module of the running exe.
    unsafe { GetModuleHandleW(PCWSTR::null()) }
        .map(|h| h.0 as usize)
        .unwrap_or(0)
}

fn read<T: Copy>(address: usize) -> T {
    // SAFETY: only called on addresses inside the running exe's own headers and debug data.
    unsafe { std::ptr::read_unaligned(address as *const T) }
}

/// The key that matches the exe to its `.pdb`: the CodeView GUID and age ("0123...ABCD1"),
/// else the link time and image size.
pub fn exe_build_id() -> String {
    let base = exe_base();
    if base == 0 || read::<u16>(base) != 0x5A4D {
        return "unknown".to_owned();
    }
    let nt = read::<u32>(base + 0x3C) as usize;
    if read::<u32>(base + nt) != 0x4550 || read::<u16>(base + nt + 24) != 0x20B {
        return "unknown".to_owned();
    }
    let stamp = read::<u32>(base + nt + 8);
    let image_size = read::<u32>(base + nt + 24 + 56);
    let fallback = format!("{stamp:08X}{image_size:X}");
    // Data directory 6: the debug directory.
    let rva = read::<u32>(base + nt + 24 + 112 + 6 * 8) as usize;
    let size = read::<u32>(base + nt + 24 + 112 + 6 * 8 + 4) as usize;
    if rva == 0 {
        return fallback;
    }
    for i in 0..size / 28 {
        let entry = base + rva + i * 28;
        if read::<u32>(entry + 12) != 2 {
            continue; // not CodeView
        }
        let data = base + read::<u32>(entry + 20) as usize;
        if read::<u32>(data) != 0x5344_5352 {
            continue; // not "RSDS"
        }
        let d1 = read::<u32>(data + 4);
        let d2 = read::<u16>(data + 8);
        let d3 = read::<u16>(data + 10);
        let tail: [u8; 8] = read(data + 12);
        let age = read::<u32>(data + 20);
        let tail: String = tail.iter().map(|b| format!("{b:02X}")).collect();
        return format!("{d1:08X}{d2:04X}{d3:04X}{tail}{age:X}");
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn exe_name() -> String {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    }

    #[test]
    fn a_sleeping_thread_is_sampled_with_a_frame_of_this_exe_as_module_and_offset() {
        let (tx, rx) = mpsc::channel();
        let done = Arc::new(Event::new());
        let stop = Arc::clone(&done);
        let handle = std::thread::Builder::new()
            .name("freeze-sample-sleeper".to_owned())
            .spawn(move || {
                let _ = tx.send(stall_report::current_thread_id());
                stop.wait_timeout(Duration::from_secs(20));
            });
        let tid = rx.recv_timeout(Duration::from_secs(5)).unwrap_or(0);
        assert_ne!(tid, 0);
        let sampler = WindowThreadSampler::new(tid, "version 9.9, commit test");
        let got = sampler.sample();
        let again = sampler.sample();
        sampler.stop();
        done.set();
        if let Ok(h) = handle {
            let _ = h.join();
        }
        let frames = got.unwrap_or_default();
        assert!(frames.len() >= 2, "{frames:?}");
        let own = format!("{}+0x", exe_name());
        assert!(
            frames.iter().any(|f| f.starts_with(&own)),
            "no frame of {own}: {frames:?}"
        );
        // A DLL frame is module and offset only, never a guessed export name.
        assert!(
            frames
                .iter()
                .filter(|f| f.contains(".dll+"))
                .all(|f| !f.contains('!') && !f.contains("  ")),
            "{frames:?}"
        );
        assert!(again.is_ok(), "a second sample works: {again:?}");
        assert!(sampler
            .program()
            .starts_with("version 9.9, commit test, exe build id "));
    }

    #[test]
    fn a_thread_that_is_gone_gives_a_reason_not_a_hang() {
        let sampler = WindowThreadSampler::new(0xFFFF_FFF0, "x");
        let got = sampler.sample();
        sampler.stop();
        assert!(got.is_err(), "{got:?}");
    }

    #[test]
    fn the_build_id_is_hex_and_not_empty() {
        let id = exe_build_id();
        assert!(!id.is_empty());
        assert!(
            id.chars().all(|c| c.is_ascii_hexdigit()) || id == "unknown",
            "{id}"
        );
    }
}
