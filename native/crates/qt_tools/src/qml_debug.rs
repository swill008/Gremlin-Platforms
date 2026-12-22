// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server, the bridge to `src/qml_debug.cpp` (01 S220). The rules (which flag,
//! which services, the port, the log lines and `qml.debug.status`) are the program's
//! (`app/src/qml_debug.rs`); this is the one Qt call. Window (Qt) thread only, before the first
//! QQmlEngine, with the application made.

#[cxx_qt::bridge(namespace = "gremlin_qml_debug")]
pub mod qml_debug {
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

#[cfg(test)]
mod tests;
