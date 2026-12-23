// SPDX-License-Identifier: GPL-3.0-only

//! `program.stacks` and `program.dump` (13 S154, S156; 01 S234).
//!
//! `program.stacks` (R, waiting call, never on the window thread) answers one stack sample of
//! every thread of the process with its name, the wait chain of each waiting thread and the
//! exe's build id. It reads Windows directly (`stall_report`), so it works while the window
//! thread is frozen and with Log When Not Responding off. A second call while one runs is
//! `busy` at once (S154). Each `module+0xoffset` frame is named from the program's .pdb files
//! when they are beside the exe (`gremlin_os_win::symbol_names`, after the sample, so no thread
//! is stopped meanwhile); a thread's `named` says every one of its frames has a name, and
//! `how_to_name` (`tools/resolve_freeze.py`) is there only while a `module+0xoffset` frame
//! stays unnamed. A test build (`gremlin_core`'s `lock-owners` switch, 01 S243) adds
//! `lock_waits`: one text per thread that waits for the program's own lock, naming the lock,
//! where it waits, and the thread holding it and where that one took it. A release build keeps
//! no lock records, so the key is never there.
//!
//! `program.dump {confirm}` (W, C) writes a memory dump of the running program into the
//! diagnostics folder and answers its path and size. A dump can hold file names and profile
//! data, so the answer says so, and the dump is never added to Save Diagnostics (S156; setting
//! 8 a: the zip's collector reads no `*.dmp`).
//!
//! The Windows reads and the lock records are behind [`Source`] so the tests drive the calls
//! over a fake.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_os_win::crash_dump::{on_request_name, write_dump_now, Stamp};
use gremlin_os_win::freeze_sample::exe_build_id;
use gremlin_os_win::stall_report::{self, ExportCache};
use gremlin_os_win::symbol_names::{self, module_offset};
use serde_json::{json, Map, Value};

/// How many names `program-<time>-<n>.dmp` are tried before giving up.
const NAME_TRIES: u32 = 20;
/// What the `program.dump` answer says about the file (S156).
pub(crate) const DUMP_NOTE: &str = "A dump can hold file names and profile data. It is never \
    added to Save Diagnostics; send it only by your own choice.";
/// How to name the frames that are only module offsets, given while one stays unnamed (S154).
const HOW_TO_NAME: &str = "Frames shown as module+0xoffset are not named. Save this answer to a \
    file and run: python tools/resolve_freeze.py <that file> <folder with the exe and its .pdb> \
    (the .pdb must match the build id above).";

/// One thread of the sample.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ThreadStack {
    /// The name Windows has for the thread, if it was given one.
    pub name: Option<String>,
    pub os_id: u32,
    /// Innermost first, as sampled (`module!export+0xoff`, `module+0xoffset` or a bare
    /// address); empty when the stack could not be read.
    pub frames: Vec<String>,
}

/// What the two calls read and do in Windows, and the program's lock records.
pub(crate) trait Source: Send + Sync {
    fn build_id(&self) -> String;
    /// Every thread of the process but the caller's own, sampled now.
    fn threads(&self) -> Vec<ThreadStack>;
    /// What each of these threads waits on: one text per thread that waits.
    fn wait_chain(&self, threads: &[ThreadStack]) -> Vec<String>;
    /// The threads that wait for the program's own lock, one text each (01 S243: a test
    /// build's records; always empty in a release build).
    fn lock_waits(&self) -> Vec<String>;
    /// These `module+0xoffset` frames named from the program's symbol files beside the exe,
    /// one entry each in the same order; None for a frame that stays unnamed (S154).
    fn frame_names(&self, frames: &[&str]) -> Vec<Option<String>>;
    /// The local time, for the dump's file name.
    fn stamp(&self) -> Stamp;
    /// Writes a new dump file; its size in bytes.
    fn write_dump(&self, path: &std::path::Path) -> Result<u64, String>;
}

/// The real thing.
pub(crate) struct WindowsSource;

impl Source for WindowsSource {
    fn build_id(&self) -> String {
        exe_build_id()
    }

    fn threads(&self) -> Vec<ThreadStack> {
        let me = stall_report::current_thread_id();
        // One export cache for the whole call, dropped when the sample is done.
        let mut cache = ExportCache::new();
        stall_report::process_thread_ids()
            .into_iter()
            .filter(|id| *id != me)
            .map(|os_id| ThreadStack {
                name: stall_report::thread_name(os_id),
                os_id,
                frames: stall_report::sample_native_stack(os_id, &mut cache).unwrap_or_default(),
            })
            .collect()
    }

    fn wait_chain(&self, threads: &[ThreadStack]) -> Vec<String> {
        let names: HashMap<u32, String> = threads
            .iter()
            .filter_map(|t| t.name.clone().map(|n| (t.os_id, n)))
            .collect();
        threads
            .iter()
            .filter_map(|t| {
                let block = stall_report::wait_chain_block(t.os_id, &names);
                chain_entry(t, &block)
            })
            .collect()
    }

    fn lock_waits(&self) -> Vec<String> {
        gremlin_core::sync::lock_waits()
    }

    fn frame_names(&self, frames: &[&str]) -> Vec<Option<String>> {
        symbol_names::name_beside_exe(frames)
    }

    fn stamp(&self) -> Stamp {
        Stamp::now()
    }

    fn write_dump(&self, path: &std::path::Path) -> Result<u64, String> {
        write_dump_now(path)
    }
}

/// One `wait_chain` text from `stall_report::wait_chain_block`'s block (its first line is a
/// header; the nodes follow, one per line); None for a thread that waits on nothing.
pub(crate) fn chain_entry(thread: &ThreadStack, block: &str) -> Option<String> {
    let mut lines = block.lines();
    let header = lines.next()?;
    if header.contains("not available") {
        return None;
    }
    let nodes: Vec<&str> = lines.map(str::trim).filter(|l| !l.is_empty()).collect();
    if nodes.len() < 2 {
        return None;
    }
    Some(format!("{}: {}", label(thread), nodes.join(" -> ")))
}

fn label(thread: &ThreadStack) -> String {
    format!(
        "{} (0x{:08x})",
        thread.name.as_deref().unwrap_or("(unnamed)"),
        thread.os_id
    )
}

/// Clears the "a sample is running" flag when the call ends, however it ends.
struct Running<'a>(&'a AtomicBool);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Registers both calls; `diagnostics` is the diagnostics folder (`<data>/diagnostics`).
pub(crate) fn register(api: &ControlApi, diagnostics: PathBuf, source: Arc<dyn Source>) {
    let running = Arc::new(AtomicBool::new(false));
    let sampler = Arc::clone(&source);
    api.register(
        "program.stacks",
        CallSpec::new(
            "A stack sample of every thread of the program now: each thread's name, its frames \
             (named from the program's .pdb files when they are beside the exe, otherwise \
             how_to_name says how to name them), the wait chain of the threads that wait, and \
             the exe's build id. Works while the window thread is frozen; a second call while \
             one runs is busy (13 S154). A test \
             build also names each thread that waits for the program's own lock, the lock and \
             the thread holding it (lock_waits, 01 S243).",
        )
        .waits()
        .reads(),
        Arc::new(move |_: &Map<String, Value>| stacks(&*sampler, &running)),
    );
    api.register(
        "program.dump",
        CallSpec::new(
            "Writes a memory dump of the running program into the diagnostics folder and \
             answers its path and size {confirm}. A dump can hold file names and profile data; \
             it is never added to Save Diagnostics (13 S156).",
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help("true: write the dump (it can hold profile data)."),
        ),
        Arc::new(move |args: &Map<String, Value>| dump(args, &diagnostics, &*source)),
    );
}

fn stacks(source: &dyn Source, running: &AtomicBool) -> Result<Value, CallError> {
    if running.swap(true, Ordering::SeqCst) {
        return Err(CallError::new(
            "Another program.stacks is running; try again when it has answered.",
            Code::Busy,
        ));
    }
    let _running = Running(running);
    Ok(sample(source, true))
}

/// `program.stacks`' answer for Save Diagnostics' Running now (01 S254): the same sample,
/// with the frames as the sample names them. The symbol files are not opened: loading them
/// would cost time and memory at every Save (the lead's decision, 2026-12-23). The answer
/// keeps the build id and `how_to_name`, so the `module+0xoffset` frames can be named later
/// from the matching .pdb.
pub(crate) fn sample_now(source: &dyn Source) -> Value {
    sample(source, false)
}

/// One sample of every thread as `program.stacks` answers it; `name_offsets`: the
/// `module+0xoffset` frames are named from the symbol files beside the exe.
fn sample(source: &dyn Source, name_offsets: bool) -> Value {
    let threads = source.threads();
    let wait_chain = source.wait_chain(&threads);
    let lock_waits = source.lock_waits();
    let names = if name_offsets {
        offset_names(source, &threads)
    } else {
        HashMap::new()
    };
    let mut unnamed_frames = false;
    let list: Vec<Value> = threads
        .iter()
        .map(|t| {
            let mut named = !t.frames.is_empty();
            let frames: Vec<String> = t
                .frames
                .iter()
                .map(|frame| {
                    if let Some(name) = names.get(frame.as_str()) {
                        return name.clone();
                    }
                    if module_offset(frame).is_some() {
                        unnamed_frames = true;
                    }
                    named &= frame.contains('!');
                    frame.clone()
                })
                .collect();
            json!({
                "name": t.name.as_deref().unwrap_or("(unnamed)"),
                "os_id": t.os_id,
                "frames": frames,
                "named": named,
            })
        })
        .collect();
    let mut answer = json!({
        "build_id": source.build_id(),
        "threads": list,
        "wait_chain": wait_chain,
    });
    if unnamed_frames {
        answer["how_to_name"] = json!(HOW_TO_NAME);
    }
    if !lock_waits.is_empty() {
        answer["lock_waits"] = json!(lock_waits);
    }
    answer
}

/// The names the symbol files give the sample's `module+0xoffset` frames, by frame text: each
/// such text is asked for once, the other frames (already named, or a bare address) never, and
/// the source is not asked at all when there is none.
fn offset_names<'a>(source: &dyn Source, threads: &'a [ThreadStack]) -> HashMap<&'a str, String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut offsets: Vec<&str> = Vec::new();
    for frame in threads.iter().flat_map(|t| &t.frames) {
        if module_offset(frame).is_some() && seen.insert(frame) {
            offsets.push(frame);
        }
    }
    if offsets.is_empty() {
        return HashMap::new();
    }
    let names = source.frame_names(&offsets);
    offsets
        .into_iter()
        .zip(names)
        .filter_map(|(frame, name)| name.map(|name| (frame, name)))
        .collect()
}

fn dump(
    args: &Map<String, Value>,
    folder: &std::path::Path,
    source: &dyn Source,
) -> Result<Value, CallError> {
    if args.get("confirm") != Some(&Value::Bool(true)) {
        return Err(CallError::new(
            "program.dump needs confirm: true: the dump can hold file names and profile data, \
             and it stops the program for a moment while it is written.",
            Code::Refused,
        ));
    }
    let stamp = source.stamp();
    for n in 1..=NAME_TRIES {
        let path = folder.join(on_request_name(&stamp, n));
        if path.exists() {
            continue;
        }
        let bytes = source
            .write_dump(&path)
            .map_err(|why| CallError::failed(format!("The dump was not written: {why}.")))?;
        return Ok(json!({
            "path": path.to_string_lossy(),
            "bytes": bytes,
            "note": DUMP_NOTE,
        }));
    }
    Err(CallError::failed(
        "The dump was not written: every file name for this second is taken.",
    ))
}

#[cfg(test)]
mod tests;
