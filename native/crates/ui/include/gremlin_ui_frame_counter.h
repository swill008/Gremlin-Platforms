// SPDX-License-Identifier: GPL-3.0-only
// The Redraws row's Qt part (01 S226): defined in src/frame_counter.cpp, reached from Rust
// through src/frame_counter.rs. Main (window) thread only.
#pragma once

// Follows every QQuickWindow's frames while `on` (the Redraws row is on), else nothing:
// - on: one application event filter is installed; every QQuickWindow open now, and every one
//   shown later, gets its `beforeSynchronizing` and `frameSwapped` connected. Each frame swapped
//   reports the window's name and the frame's time (from its synchronizing to its swap, in ms)
//   to `gremlin_ui_frames_frame` (Rust, on the window thread; a frame swapped on Qt's render
//   thread is posted there). Input reaching a window (mouse, wheel, key, touch, tablet, enter,
//   leave) reports its name to `gremlin_ui_frames_input`.
// - off: the filter is removed and every connection made is disconnected; no frame signal stays
//   connected.
// A window's name: "Main window" for the first root object of its QML engine, else its title,
// its object name, or its class name. A second call with the same `on` does nothing. Returns
// true while following (on, with an application); false off or before the application exists.
bool gremlin_ui_frames_follow(bool on);
