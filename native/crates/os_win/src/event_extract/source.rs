// SPDX-License-Identifier: GPL-3.0-only

//! The real Event Log and the crash dump folders for the Windows error extract (01 S239).
//! Reading only, on the caller's thread (the control API's, never the window thread); each
//! channel read is bounded by a count and a 10 s limit.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use windows::core::HSTRING;
use windows::Win32::System::EventLog::{
    EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection, EvtRender,
    EvtRenderEventXml, EVT_HANDLE,
};

use super::EventSource;

/// How long one channel may take (2 channels plus one 2 s wait each stay under the call's 30 s).
const CHANNEL_LIMIT: Duration = Duration::from_secs(10);
/// How long one `EvtNext` waits for events.
const NEXT_WAIT_MS: u32 = 2000;
/// Events fetched per `EvtNext`.
const BATCH: usize = 32;
/// `ERROR_NO_MORE_ITEMS` as an HRESULT.
const NO_MORE_ITEMS: u32 = 0x8007_0103;
/// `ERROR_INSUFFICIENT_BUFFER` as an HRESULT.
const INSUFFICIENT_BUFFER: u32 = 0x8007_007A;

/// The Windows Event Log, read through `wevtapi`.
pub struct WindowsLog;

/// An Event Log handle closed when dropped.
struct Handle(EVT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from EvtQuery or EvtNext and is closed once, here.
        let _ = unsafe { EvtClose(self.0) };
    }
}

/// One event's XML.
fn render(event: &Handle) -> Result<String, String> {
    let mut used = 0u32;
    let mut count = 0u32;
    // SAFETY: a zero-size call only reports the size needed; the out parameters outlive it.
    let first = unsafe {
        EvtRender(
            None,
            event.0,
            EvtRenderEventXml.0,
            0,
            None,
            &mut used,
            &mut count,
        )
    };
    match first {
        Err(e) if e.code().0 as u32 == INSUFFICIENT_BUFFER => {}
        Err(e) => return Err(e.to_string()),
        Ok(()) => return Ok(String::new()),
    }
    let mut buffer = vec![0u16; (used as usize).div_ceil(2) + 1];
    let bytes = u32::try_from(buffer.len() * 2).map_err(|e| e.to_string())?;
    // SAFETY: the buffer holds `bytes` bytes and outlives the call.
    unsafe {
        EvtRender(
            None,
            event.0,
            EvtRenderEventXml.0,
            bytes,
            Some(buffer.as_mut_ptr().cast()),
            &mut used,
            &mut count,
        )
    }
    .map_err(|e| e.to_string())?;
    let chars = (used as usize / 2).saturating_sub(1).min(buffer.len());
    Ok(String::from_utf16_lossy(&buffer[..chars]))
}

impl EventSource for WindowsLog {
    fn events(&self, channel: &str, xpath: &str, max: usize) -> Result<Vec<String>, String> {
        let clock = gremlin_core::clock::program();
        let started = clock.monotonic();
        // SAFETY: the two strings outlive the call; the handle is closed by `Handle`.
        let query = unsafe {
            EvtQuery(
                None,
                &HSTRING::from(channel),
                &HSTRING::from(xpath),
                EvtQueryChannelPath.0 | EvtQueryReverseDirection.0,
            )
        }
        .map_err(|e| e.to_string())?;
        let query = Handle(query);
        let mut out = Vec::new();
        while out.len() < max && clock.monotonic().saturating_sub(started) < CHANNEL_LIMIT {
            let mut handles = [0isize; BATCH];
            let mut returned = 0u32;
            // SAFETY: `handles` and `returned` outlive the call.
            let next = unsafe { EvtNext(query.0, &mut handles, NEXT_WAIT_MS, 0, &mut returned) };
            let got: Vec<Handle> = handles[..returned as usize]
                .iter()
                .map(|h| Handle(EVT_HANDLE(*h)))
                .collect();
            for event in &got {
                if let Ok(xml) = render(event) {
                    out.push(xml);
                }
            }
            match next {
                Ok(()) => {}
                Err(e) if e.code().0 as u32 == NO_MORE_ITEMS => break,
                Err(e) if out.is_empty() => return Err(e.to_string()),
                Err(_) => break,
            }
        }
        out.truncate(max);
        Ok(out)
    }

    fn dump_files(&self, since_secs: i64) -> Vec<(String, i64)> {
        let mut folders: Vec<PathBuf> = Vec::new();
        if let Ok(root) = std::env::var("SystemRoot") {
            folders.push(PathBuf::from(&root).join("Minidump"));
            folders.push(PathBuf::from(root));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            folders.push(PathBuf::from(local).join("CrashDumps"));
        }
        let mut out = Vec::new();
        for folder in folders {
            let Ok(list) = std::fs::read_dir(&folder) else {
                continue;
            };
            for item in list.flatten() {
                let name = item.file_name().to_string_lossy().into_owned();
                if !name.to_ascii_lowercase().ends_with(".dmp") {
                    continue;
                }
                let modified = item
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .and_then(|d| i64::try_from(d.as_secs()).ok());
                if let Some(modified) = modified.filter(|m| *m >= since_secs) {
                    out.push((name, modified));
                }
            }
        }
        out
    }
}
