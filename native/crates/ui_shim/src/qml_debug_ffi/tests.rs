// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server over Qt's off-screen platform (01 S220): it listens on 127.0.0.1 only,
//! so a connection to any other address of this PC is refused. Nothing leaves the PC: the other
//! address is this PC's own (found with an unsent UDP route lookup), else 127.0.0.2. The
//! platform is asserted before any Qt work.
//!
//! Fails on the old code: there was no `gremlin_qml_debug_start` (the program had no server).
//!
//! The server stays on for the rest of this test process (Qt has no stop), so it starts with
//! the profiler set alone, whose services only record while a client asks them to. A port Qt
//! could not take ends that start's thread, so the next start can try again.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::time::Duration;

use super::qml_debug::gremlin_qml_debug_start;
use crate::app_ffi::app_shim::app_platform_name;
use crate::app_ffi::test_app::with_app;

const LIMIT: Duration = Duration::from_secs(2);

/// A port the system gives for 127.0.0.1 now (the program picks its port the same way).
fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("a free port on 127.0.0.1")
}

/// This PC's own address on its default route (no packet is sent: a UDP "connect" only picks
/// the route), else 127.0.0.2, which is not the address the server listens on either.
fn other_address() -> Ipv4Addr {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|s| {
            s.connect((Ipv4Addr::new(192, 0, 2, 1), 9))?;
            s.local_addr()
        })
        .ok()
        .and_then(|a| match a.ip() {
            IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4),
            _ => None,
        })
        .unwrap_or(Ipv4Addr::new(127, 0, 0, 2))
}

/// The profiler set's keys (the set used for every start in this process: Qt reads the set
/// once, at the first start).
const PROFILER: &str = "CanvasFrameRate,EngineControl,DebugMessages";

#[test]
fn the_tcp_server_listens_on_127_0_0_1_only_and_refuses_other_addresses() {
    // First a port Qt cannot take: "" (Qt's own "Unable to listen" line), not an address.
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port to hold");
    let held = taken.local_addr().expect("its address").port();
    let refused = with_app(move || {
        assert_eq!(app_platform_name(), "offscreen");
        gremlin_qml_debug_start(PROFILER, "tcp", held)
    });
    assert_eq!(refused, "");
    drop(taken);
    // Port 0 is never asked for: the address would not be known.
    assert_eq!(with_app(|| gremlin_qml_debug_start(PROFILER, "tcp", 0)), "");
    // Then a free one: listening on 127.0.0.1 only.
    let port = free_port();
    let address = with_app(move || gremlin_qml_debug_start(PROFILER, "tcp", port));
    assert_eq!(address, format!("127.0.0.1:{port}"));
    let here = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let local = TcpStream::connect_timeout(&here, LIMIT);
    assert!(local.is_ok(), "127.0.0.1:{port} accepts: {local:?}");
    drop(local);
    let other = other_address();
    let outside = TcpStream::connect_timeout(&SocketAddr::from((other, port)), LIMIT);
    assert!(
        outside.is_err(),
        "{other}:{port} must not reach the debug server"
    );
}
