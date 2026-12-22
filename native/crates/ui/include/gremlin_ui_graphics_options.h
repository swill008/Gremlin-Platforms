// SPDX-License-Identifier: GPL-3.0-only
// Graphics options at start (01 S221-S223): defined in src/graphics_options.cpp, reached from
// Rust through src/graphics_options.rs. Main (Qt) thread only; called once by the program after
// the application exists and before its first window.
#pragma once

// Software drawing (01 S223): every window draws with Qt's software scene graph. Has to be
// called before the first QQuickWindow is made.
void gremlin_ui_gfx_use_software();

// The two start switches. Installs one application event filter, only when one of them is on
// (a second call does nothing):
// - `release_hidden` (01 S221): a tool window (every window except the main window; menus and
//   tips shown as their own windows are not tool windows) that is hidden lets go of its scene
//   graph and graphics device (setPersistentSceneGraph(false), setPersistentGraphics(false),
//   then releaseResources() once the hide is done); Qt builds them again when it is shown.
// - `shared_device` (01 S222): a window that shows before its scene graph starts gets the
//   Direct3D 11 device and context of the first window that draws (QQuickGraphicsDevice::
//   fromDeviceAndContext), so every window draws through one device. The filter keeps one
//   reference to that device and context for as long as it lives. One device context is safe
//   only on one thread, so the program starts with the basic render loop (QSG_RENDER_LOOP=basic,
//   set before the application). Windows that draw with anything other than Direct3D 11 keep
//   their own device.
void gremlin_ui_gfx_follow_windows(bool release_hidden, bool shared_device);
