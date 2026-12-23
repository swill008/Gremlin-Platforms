// SPDX-License-Identifier: GPL-3.0-only
// The QML debug server (01 S220): Qt's QQmlDebuggingEnabler, started on the program's own
// command (`--qml-debug`, `qml.debug.start`; the Input Tester's `--qml-debug`, 02 S155) before
// the first QQmlEngine is made, with the application already made. Window (Qt) thread only.
#pragma once
#include <cstdint>

#include "rust/cxx.h"

namespace gremlin_qml_debug {

// Enables QML debugging (Qt's warning stays on) and starts the server. `services`: "" = all,
// else Qt service keys comma-joined. `transport`: "tcp" (listens on the literal 127.0.0.1 at
// `port`; never waits for a client), "local:<name>" (connects out to that local socket),
// "native" (the native connector) or "qt-argument" (only enables debugging: Qt's own
// -qmljsdebugger argument configures the server). Returns the address text
// ("127.0.0.1:<port>", "local:<name>", "native", "qt-argument"), or "" on failure (a taken
// port: Qt's own "Unable to listen" line came).
rust::String gremlin_qml_debug_start(rust::Str services, rust::Str transport,
                                     std::uint16_t port);

}  // namespace gremlin_qml_debug
