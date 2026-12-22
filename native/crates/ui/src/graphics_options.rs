// SPDX-License-Identifier: GPL-3.0-only

//! Graphics options at start (01 S221-S223): software drawing for the whole program, and the two
//! start switches that follow every window as it shows and hides. The Qt part is
//! `src/graphics_options.cpp` (feature `qt_base`). The Rust program calls both once, on the main
//! (Qt) thread, after the application exists and before its first window
//! (`app/src/graphics_start.rs`).

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("gremlin_ui_graphics_options.h");

        /// Every window draws with Qt's software scene graph; see the header.
        #[cxx_name = "gremlin_ui_gfx_use_software"]
        fn gfx_use_software();
        /// The application event filter for the two start switches; see the header.
        #[cxx_name = "gremlin_ui_gfx_follow_windows"]
        fn gfx_follow_windows(release_hidden: bool, shared_device: bool);
    }
}

/// Draw with the processor (software), 01 S223: every window draws with Qt's software scene
/// graph. Call before the first window is made.
pub fn use_software() {
    ffi::gfx_use_software();
}

/// The start switches `--release-hidden-graphics` (01 S221: a hidden tool window lets go of its
/// graphics) and `--shared-graphics-device` (01 S222: every window draws through the first
/// window's Direct3D 11 device; needs the basic render loop, set before the application). Both
/// off installs nothing; a second call does nothing.
pub fn follow_windows(release_hidden: bool, shared_device: bool) {
    ffi::gfx_follow_windows(release_hidden, shared_device);
}
