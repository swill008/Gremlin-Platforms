// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server, the bridge to `src/qml_debug.cpp` (01 S220), and the start both programs
//! make (02 S155): [`start`] picks the port and calls Qt; the lines are
//! [`crate::qml_debug_lines`]. The rules around it (which flag, which services,
//! `qml.debug.status`, where the lines go) are each program's (`app/src/qml_debug.rs`,
//! `input_tester/src/app.rs`). Window (Qt) thread only, before the first QQmlEngine, with the
//! application made.

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge(namespace = "gremlin_qml_debug")]
pub mod ffi {
    unsafe extern "C++" {
        include!("gremlin_qml_debug.h");

        /// Enables QML debugging and starts the server: `services` "" = all, else Qt's keys
        /// comma-joined; `transport` "tcp" (127.0.0.1 at `port`, fixed in the C++ code),
        /// "local:<name>", "native" or "qt-argument". The address text, "" on failure (a port
        /// this PC already uses is refused before Qt sees it).
        fn gremlin_qml_debug_start(services: &str, transport: &str, port: u16) -> String;
    }

    extern "Rust" {
        /// Whether 127.0.0.1 `port` can be listened on now (a listener made and closed at once).
        fn loopback_port_free(port: u16) -> bool;
    }
}

fn loopback_port_free(port: u16) -> bool {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// How many ports a TCP start tries (a port taken between the pick and Qt's listen).
const TCP_TRIES: usize = 3;

/// A port the system gives for 127.0.0.1 now. Qt listens on it right after; its own "Waiting
/// for connection on port" line confirms it (the shim waits for that line), and a port taken in
/// between is tried again with another.
fn free_port() -> Option<u16> {
    std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .ok()
        .map(|address| address.port())
}

/// `listen` on up to [`TCP_TRIES`] ports the system gives for 127.0.0.1 now: the first address
/// it answers, "" when none (the program's running-copy start, 13 S157, uses it too).
pub fn on_free_port(listen: impl Fn(u16) -> String) -> String {
    (0..TCP_TRIES)
        .filter_map(|_| free_port())
        .map(listen)
        .find(|address| !address.is_empty())
        .unwrap_or_default()
}

/// Starts the server for Qt's `keys` ("" = all) over `transport` ("tcp": 127.0.0.1 at a port
/// picked now; "local:<name>", "native" or "qt-argument"): the address, "" when it could not
/// start. Window thread, after the application is made and before the first QQmlEngine.
pub fn start(keys: &str, transport: &str) -> String {
    if transport == "tcp" {
        on_free_port(|port| ffi::gremlin_qml_debug_start(keys, "tcp", port))
    } else {
        ffi::gremlin_qml_debug_start(keys, transport, 0)
    }
}

#[cfg(test)]
mod tests;
