// SPDX-License-Identifier: GPL-3.0-only

//! 01 S216: the Trace tab's Memory › Windows part, [`QtWindowWalk`], core's [`WindowSource`] over
//! Qt (feature `qt`). One walk of every visible top-level window (`memory_walk.cpp`): its
//! graphics device (own, shared, software, not drawn), graphics interface, screen, drawn size,
//! item and text counts, its most common object types, its pictures (file, decoded size, shown
//! size, uses), the items under each `gremlinDevice` tag by device, and the window root's
//! `gremlinMemoryCopies()` (the Device Mapping Editor's copies of its device-map data). The
//! Input Tester's `--memory-lines` reads the same walk for its window lines (02 S155).
//!
//! Core writes the lines and owns their rules (picture bytes, "decoded bigger than shown",
//! the screen buffers estimate). The walk runs only when core asks (an event while Windows is
//! selected, or `perf.memory {windows}`): nothing is connected or kept between walks.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use gremlin_core::trace_memory::{
    DataCopy, DeviceGroup, PictureMemory, TypeCount, WindowMemory, WindowSource, WindowsRead,
};
use serde_json::Value;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_memory_walk.h");

        /// Every visible top-level window walked now, as JSON (`{"took_ms", "windows"}`, or
        /// `{"error"}` off the main thread). Main thread only.
        #[cxx_name = "gremlin_ui_mem_walk"]
        fn mem_walk(top_types: i32) -> QString;
    }
}

/// The window walk core's tracer reads (`MemorySources::windows`).
pub struct QtWindowWalk;

impl WindowSource for QtWindowWalk {
    /// Every visible top-level window walked now, with its `top_types` most common object
    /// types. Window thread only (an error elsewhere).
    fn windows(&self, top_types: usize) -> Result<Vec<WindowMemory>, String> {
        let top = i32::try_from(top_types).unwrap_or(i32::MAX);
        parse_walk(&ffi::mem_walk(top).to_string()).map(|read| read.windows)
    }
}

/// The walk's JSON as core's structs; its `{"error"}` (or text that is not the walk's) as the
/// error.
fn parse_walk(text: &str) -> Result<WindowsRead, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|e| format!("the window walk's answer is not JSON: {e}"))?;
    if let Some(why) = value.get("error").and_then(Value::as_str) {
        return Err(why.to_owned());
    }
    let windows = value
        .get("windows")
        .and_then(Value::as_array)
        .ok_or_else(|| "the window walk's answer has no windows list".to_owned())?;
    Ok(WindowsRead {
        windows: windows.iter().map(window).collect(),
        took_ms: value.get("took_ms").and_then(Value::as_f64).unwrap_or(0.0),
    })
}

fn window(v: &Value) -> WindowMemory {
    WindowMemory {
        title: text(v, "title"),
        device: text(v, "device"),
        api: text(v, "api"),
        screen: text(v, "screen"),
        drawn: pair(v, "drawn"),
        items: count(v, "items"),
        texts: count(v, "texts"),
        types: list(v, "types")
            .map(|t| TypeCount {
                type_name: text(t, "type_name"),
                count: count(t, "count"),
            })
            .collect(),
        pictures: list(v, "pictures")
            .map(|p| PictureMemory {
                file: text(p, "file"),
                decoded: pair(p, "decoded"),
                shown: pair(p, "shown"),
                uses: count(p, "uses"),
            })
            .collect(),
        devices: list(v, "devices")
            .map(|d| DeviceGroup {
                device: text(d, "device"),
                items: count(d, "items"),
                pictures: count(d, "pictures"),
                decoded_bytes: big(d, "decoded_bytes"),
            })
            .collect(),
        data_copies: list(v, "data_copies")
            .map(|c| DataCopy {
                name: text(c, "name"),
                chars: big(c, "chars"),
            })
            .collect(),
    }
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// A whole number at or above 0 (JSON numbers may come as floats).
fn big(v: &Value, key: &str) -> u64 {
    v.get(key)
        .and_then(|n| n.as_u64().or_else(|| n.as_f64().map(|f| f.max(0.0) as u64)))
        .unwrap_or(0)
}

fn count(v: &Value, key: &str) -> u32 {
    u32::try_from(big(v, key)).unwrap_or(u32::MAX)
}

fn pair(v: &Value, key: &str) -> [u32; 2] {
    let both: Vec<u32> = list(v, key)
        .map(|n| u32::try_from(n.as_u64().unwrap_or(0)).unwrap_or(u32::MAX))
        .collect();
    match both.as_slice() {
        [w, h] => [*w, *h],
        _ => [0, 0],
    }
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key)
        .and_then(Value::as_array)
        .map(|items| items.iter())
        .into_iter()
        .flatten()
}

#[cfg(test)]
mod tests;
