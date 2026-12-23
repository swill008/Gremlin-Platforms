// SPDX-License-Identifier: GPL-3.0-only
// The QML debug server in a running copy (13 S157): with `--qml-debug-ready`, QML debugging is
// enabled before the first QQmlEngine is made, so `qml.debug.start {now}` can start the server
// later without a restart. The rules (the flag, `confirm`, the answer) are the program's
// (`app/src/qml_debug.rs`). Window (Qt) thread only.
#pragma once
#include <cstdint>

#include "rust/cxx.h"

namespace gremlin_qml_debug {

// `--qml-debug-ready`: enables QML debugging (Qt's warning stays on); nothing listens and no
// debug plugin is loaded until `gremlin_qml_debug_start_now`. Call it with the application made
// and before the first QQmlEngine. False when Qt has no QML debugging or no application.
bool gremlin_qml_debug_ready();

// Starts the server now: TCP on the literal 127.0.0.1 at `port` (never waits for a client),
// `services` "" = all, else Qt service keys comma-joined; then the engines made before the
// start (found through their windows) join it, as an engine made with the server on does.
// Returns "127.0.0.1:<port>", or "" on failure: no ready start, a port this PC already uses,
// or Qt could not listen (after which no later start is tried: see qml_debug_ready.cpp).
rust::String gremlin_qml_debug_start_now(rust::Str services, std::uint16_t port);

}  // namespace gremlin_qml_debug
