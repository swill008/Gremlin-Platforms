// SPDX-License-Identifier: GPL-3.0-only

//! 01 S231: Qt's own graphics statistics per window for the Trace tab's Memory › Windows lines,
//! [`QtGraphicsStats`], core's [`GraphicsStatsSource`] over Qt (feature `qt_base`). One read of
//! every visible top-level window's `QRhi::statistics()` (`graphics_stats.cpp`): memory by
//! allocator, blocks and buffers in use, used and unused bytes. Qt fills these on Vulkan and
//! Direct3D 12 only; where it gives nothing (Direct3D 11) the window's figures are "not
//! reported".
//!
//! Core writes the lines and owns their text. The read runs only when core asks (an event while
//! Windows is selected, or `perf.memory {windows}`): nothing is connected or kept between reads.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use gremlin_core::trace_memory::{GraphicsStats, GraphicsStatsSource};
use serde_json::Value;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_graphics_stats.h");

        /// Every visible top-level window's graphics statistics now, as a JSON list
        /// (`[{"title", "stats"}]`; `[]` off the main thread). Main thread only.
        #[cxx_name = "gremlin_ui_graphics_stats"]
        fn graphics_stats() -> QString;
    }
}

/// Qt's graphics statistics core's tracer reads (`MemorySources::graphics`).
pub struct QtGraphicsStats;

impl GraphicsStatsSource for QtGraphicsStats {
    /// Each visible window's title and figures now. Window thread only (an empty list
    /// elsewhere).
    fn stats(&self) -> Vec<(String, GraphicsStats)> {
        parse_stats(&ffi::graphics_stats().to_string())
    }
}

/// The read's JSON as core's structs. Text that is not the list gives an empty list; an entry
/// whose figures can't be read counts as "not reported" for that window.
fn parse_stats(text: &str) -> Vec<(String, GraphicsStats)> {
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    entries
        .iter()
        .map(|entry| {
            let title = entry
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let stats = entry
                .get("stats")
                .and_then(|v| GraphicsStats::from_json(v).ok())
                .unwrap_or_default();
            (title, stats)
        })
        .collect()
}

#[cfg(test)]
mod tests;
