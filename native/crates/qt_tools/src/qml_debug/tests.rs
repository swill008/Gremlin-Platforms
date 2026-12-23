// SPDX-License-Identifier: GPL-3.0-only

//! The QML debug server over Qt's off-screen platform (01 S220): it listens on 127.0.0.1 only,
//! so a connection to any other address of this PC is refused. Nothing leaves the PC: the other
//! address is this PC's own (found with an unsent UDP route lookup), else 127.0.0.2. The
//! platform is asserted before any Qt work.
//!
//! Fails on the old code: there was no `gremlin_qml_debug_start` (the program had no server).
//! Then (2026-12-22, FX-F) the shim handed Qt a port this PC already used: after Qt's "Unable
//! to listen" the next start listened, but the first QML engine made after it waited for ever
//! (Qt moved its server object back to the window thread), and this test program hung.
//!
//! The test runs alone in a child copy of the test program: Qt has no stop for the server, it
//! turns QML debugging on for every later engine in the process, and once the application goes
//! (which stops the server's thread) any later engine hangs the same way. The child takes the
//! application away at the end (a server thread still running when the process ends is a
//! fatal error in Qt), and then ends the process from the thread that made the application (the
//! child's one test thread): Qt destroys its debug services as the process ends and stops with a
//! fatal error ("cleaned up from wrong thread") unless that happens on the thread that made them.
//! In the program that is the main thread.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;

use gremlin_ui_shim::app_ffi::app_shim::{
    app_create, app_delete, app_hide_and_destroy_windows, app_platform_name,
    app_send_deferred_deletes, engine_create, object_delete_later,
};

use super::ffi::gremlin_qml_debug_start;

const LIMIT: Duration = Duration::from_secs(2);

const NAME: &str =
    "qml_debug::tests::the_tcp_server_listens_on_127_0_0_1_only_and_refuses_other_addresses";
const CHILD: &str = "GREMLIN_QML_DEBUG_SERVER_CHILD";
/// The child's last line before it ends (the test harness's own summary never comes).
const PASSED: &str = "qml debug server child: passed";
/// How often the parent looks at the child, and how many looks before it is stopped (60 s).
const TICK: Duration = Duration::from_millis(100);
const CHILD_TICKS: u32 = 600;

/// Runs this test alone in a child copy of the test program with [`CHILD`] set. Every wait is
/// bounded: a child still running after [`CHILD_TICKS`] looks is stopped and the test fails.
fn in_own_process() {
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let (tx, rx) = channel::<String>();
    let out: Box<dyn Read + Send> = Box::new(child.stdout.take().expect("the child's output"));
    let err: Box<dyn Read + Send> = Box::new(child.stderr.take().expect("the child's errors"));
    for mut pipe in [out, err] {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            let _ = tx.send(String::from_utf8_lossy(&bytes).into_owned());
        });
    }
    drop(tx);
    // Nothing is ever sent on `tick`: its bounded receive is the wait between looks (this crate
    // has no clock to sleep on).
    let (_never, tick) = channel::<()>();
    let mut status = None;
    for _ in 0..CHILD_TICKS {
        status = child.try_wait().expect("the child test");
        if status.is_some() {
            break;
        }
        let _ = tick.recv_timeout(TICK);
    }
    let Some(status) = status else {
        let _ = child.kill();
        panic!("the child test ran over 60 s");
    };
    // The readers end with the child's pipes; the channel says so once both are done.
    let mut texts = Vec::new();
    while let Ok(text) = rx.recv_timeout(LIMIT) {
        texts.push(text);
    }
    let text = texts.concat();
    assert!(
        status.success() && text.contains(PASSED),
        "{status:?}: {text}"
    );
}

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
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The off-screen application, made on this thread (the platform is set inside Qt by
    // `app_create`) and asserted before any Qt work.
    let args = vec!["gremlin_qt_tools_qml_debug_test.exe".to_owned()];
    assert_ne!(
        app_create(&args, false, "offscreen"),
        0,
        "the application was made"
    );
    assert_eq!(app_platform_name(), "offscreen");
    // First a port this PC already uses: "", and Qt never sees it.
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port to hold");
    let held = taken.local_addr().expect("its address").port();
    assert_eq!(gremlin_qml_debug_start(PROFILER, "tcp", held), "");
    drop(taken);
    // Port 0 is never asked for: the address would not be known.
    assert_eq!(gremlin_qml_debug_start(PROFILER, "tcp", 0), "");
    // Then a free one: listening on 127.0.0.1 only.
    let port = free_port();
    let address = gremlin_qml_debug_start(PROFILER, "tcp", port);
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
    // The program's first QML engine joins the server (the old code hung here for ever).
    let engine = engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0, "the engine was made");
    assert!(object_delete_later(engine));
    app_send_deferred_deletes();
    end_child();
}

/// The application goes in the program's tear-down order (Qt stops the server's thread with
/// it), and the child ends here, on the thread that made Qt's debug services (see the top of
/// this file).
fn end_child() {
    app_hide_and_destroy_windows();
    app_send_deferred_deletes();
    app_delete();
    assert_eq!(app_platform_name(), "");
    let mut out = std::io::stdout();
    let _ = writeln!(out, "{PASSED}");
    let _ = out.flush();
    std::process::exit(0);
}
