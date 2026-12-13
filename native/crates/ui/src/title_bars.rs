// SPDX-License-Identifier: GPL-3.0-only

//! Title bars (01 S57; was `gremlin/ui/window_titles.py`): the Rust program starts them
//! (`start`, from `build_app` on Windows), and the Python-hosted build's entry points
//! (`window_plumbing_python.rs`) call the same three functions. The Qt part is `TitleBars` in
//! `src/title_bars.cpp` (feature `qt_base`); the text rule is
//! [`crate::window_plumbing::titles::format_title`]. Main (Qt) thread only.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

use cxx_qt_lib::QString;

use crate::window_plumbing::titles;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_title_bars.h");

        /// A new TitleBars owned by `app` (0: the running application); see the header.
        #[cxx_name = "gremlin_ui_title_bars_new"]
        fn title_bars_new(app: u64, program: &QString, native: bool, watch_shown: bool) -> u64;
        #[cxx_name = "gremlin_ui_title_bars_watch"]
        fn title_bars_watch(bars: u64, window: u64);
        #[cxx_name = "gremlin_ui_title_bars_last"]
        fn title_bars_last(bars: u64) -> QString;
    }

    extern "Rust" {
        /// [`crate::window_plumbing::titles::format_title`] for the C++ title bars.
        #[cxx_name = "gremlin_ui_wp_format_title"]
        fn format_title_qt(title: &QString, program: &QString) -> QString;
    }
}

fn format_title_qt(title: &QString, program: &QString) -> QString {
    QString::from(&titles::format_title(
        &String::from(title),
        &String::from(program),
    ))
}

/// Starts the title bars on the running application: every window shown gets "`program` -
/// its own title" as its title bar (`program` is [`titles::program_title`]). Written to the
/// native window (Windows only); returns the bars' address. Call once, after the application
/// exists.
pub fn start(program: &str) -> u64 {
    new(0, program, true, true)
}

/// A new TitleBars owned by the application at `app` (0: the running one); its address. With
/// `native` false the text is only kept (see [`last`]); with `watch_shown` every window shown
/// is watched.
pub fn new(app: u64, program: &str, native: bool, watch_shown: bool) -> u64 {
    ffi::title_bars_new(app, &QString::from(program), native, watch_shown)
}

/// Watches the QWindow at `window` and writes its bar now.
pub fn watch(bars: u64, window: u64) {
    ffi::title_bars_watch(bars, window);
}

/// The last title bar text written ("" before any).
pub fn last(bars: u64) -> String {
    String::from(&ffi::title_bars_last(bars))
}

#[cfg(test)]
mod tests;
