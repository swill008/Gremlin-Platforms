// SPDX-License-Identifier: GPL-3.0-only

//! The card backend over a real OSC manager (a fake host, 127.0.0.1 and OS-picked ports
//! only). Expected values follow `OscRuntime.listenInfo` / `osc_listen_json` and the relay
//! of `rust_install._OscCardBackend`.

use std::net::UdpSocket;
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::osc::{self, Value};
use gremlin_core::sync::lock;

use super::*;
use crate::backends::osc_support::{manager, tracer};
use crate::osc_monitor_window::listen_text;

const WAIT: Duration = Duration::from_secs(5);

#[derive(Default)]
struct Heard {
    changes: Mutex<usize>,
    messages: Mutex<Vec<(String, String, Option<String>)>>,
}

fn sink(heard: &Arc<Heard>) -> CardSink {
    let (changes, messages) = (Arc::clone(heard), Arc::clone(heard));
    CardSink {
        listen_changed: Arc::new(move || *lock(&changes.changes) += 1),
        message: Arc::new(move |address, first, sender| {
            lock(&messages.messages).push((
                address.to_owned(),
                first.to_owned(),
                sender.map(str::to_owned),
            ));
        }),
    }
}

fn send(to: std::net::SocketAddr, address: &str, args: Vec<Value>) {
    let bytes = osc::encode_message(&osc::Message {
        address: address.to_owned(),
        args,
    })
    .expect("encode");
    UdpSocket::bind("127.0.0.1:0")
        .expect("socket")
        .send_to(&bytes, to)
        .expect("send");
}

fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = SystemClock.monotonic() + WAIT;
    while !done() && SystemClock.monotonic() < deadline {
        SystemClock.sleep(Duration::from_millis(5));
    }
    done()
}

#[test]
fn a_closed_port_reads_as_not_listening_yet_then_listening_on_its_port() {
    let tracer = tracer();
    let manager = manager(&tracer);
    let heard = Arc::new(Heard::default());
    let backend = RustOscCardBackend::new(manager.clone(), sink(&heard));
    let closed = backend.listen_info();
    assert_eq!(closed.state.as_deref(), Some("closed"));
    assert_eq!(closed.reason, None, "enabled: no reason");
    assert_eq!(listen_text(&closed).0, "Not listening yet");

    assert!(manager.hold_open("osc-monitor-1"));
    let open = backend.listen_info();
    assert_eq!(open.state.as_deref(), Some("listening"));
    assert_eq!(open.host, "127.0.0.1");
    let port = manager.bound_addr().expect("open").port();
    assert_eq!(open.port, port.to_string());
    assert_eq!(
        listen_text(&open).0,
        format!("Listening on 127.0.0.1:{port}")
    );
    manager.release_open("osc-monitor-1");
}

#[test]
fn listen_changed_follows_from_the_first_read_and_not_before() {
    let tracer = tracer();
    let manager = manager(&tracer);
    let heard = Arc::new(Heard::default());
    let backend = RustOscCardBackend::new(manager.clone(), sink(&heard));
    assert!(manager.hold_open("osc-monitor-1"));
    manager.release_open("osc-monitor-1");
    assert_eq!(
        *lock(&heard.changes),
        0,
        "not connected before the first read"
    );
    let _ = backend.listen_info();
    assert!(manager.hold_open("osc-monitor-1"));
    assert!(*lock(&heard.changes) >= 1, "the port opening was heard");
    let _ = backend.listen_info();
    let counted = *lock(&heard.changes);
    manager.release_open("osc-monitor-1");
    assert!(*lock(&heard.changes) > counted, "closing it was heard");
    // A second read does not follow twice: one change, one call.
    let _ = backend.listen_info();
    let before = *lock(&heard.changes);
    assert!(manager.hold_open("osc-monitor-2"));
    let opened = *lock(&heard.changes) - before;
    assert!(opened >= 1);
    manager.release_open("osc-monitor-2");
    let both = *lock(&heard.changes) - before;
    assert_eq!(
        both,
        2 * opened,
        "open and close each heard {opened} time(s)"
    );
}

#[test]
fn a_message_arrives_with_its_first_value_and_the_sender_before_any_input_runs() {
    let tracer = tracer();
    let manager = manager(&tracer);
    let heard = Arc::new(Heard::default());
    let backend = RustOscCardBackend::new(manager.clone(), sink(&heard));
    let _ = backend.listen_info();
    assert!(manager.hold_open("osc-monitor-1"));
    let to = manager.bound_addr().expect("open");
    send(to, "/Fader/1", vec![Value::Float(0.5), Value::Int(3)]);
    send(to, "/blob", vec![Value::Blob(vec![1, 2, 3])]);
    send(to, "/none", vec![]);
    assert!(wait_until(|| lock(&heard.messages).len() == 3));
    let got = lock(&heard.messages).clone();
    let from = Some("127.0.0.1".to_owned());
    assert_eq!(
        got,
        vec![
            (
                "/fader/1".to_owned(),
                r#"["f","0.5"]"#.to_owned(),
                from.clone()
            ),
            ("/blob".to_owned(), r#"["y",3]"#.to_owned(), from.clone()),
            ("/none".to_owned(), String::new(), from),
        ]
    );
    manager.release_open("osc-monitor-1");
}

#[test]
fn a_blocked_sender_still_reaches_the_card_like_python() {
    // The old program emits `incoming` before the allow-list, so the card shows a blocked sender's
    // message too.
    let tracer = tracer();
    let host = Arc::new(crate::backends::osc_support::NoHost {
        settings: Mutex::new(gremlin_os_win::osc_net::OscServerSettings {
            host: "127.0.0.1".to_owned(),
            port: 0,
            allow_senders: vec!["10.0.0.0/8".to_owned()],
            ..Default::default()
        }),
    });
    let manager = OscManager::new(host, tracer, false);
    let heard = Arc::new(Heard::default());
    let backend = RustOscCardBackend::new(manager.clone(), sink(&heard));
    let _ = backend.listen_info();
    assert!(manager.hold_open("osc-monitor-1"));
    send(
        manager.bound_addr().expect("open"),
        "/x",
        vec![Value::Int(1)],
    );
    assert!(wait_until(|| lock(&heard.messages).len() == 1));
    assert_eq!(lock(&heard.messages)[0].0, "/x");
    manager.release_open("osc-monitor-1");
}

#[test]
fn dropping_the_backend_stops_the_signals() {
    let tracer = tracer();
    let manager = manager(&tracer);
    let heard = Arc::new(Heard::default());
    let backend = RustOscCardBackend::new(manager.clone(), sink(&heard));
    let _ = backend.listen_info();
    drop(backend);
    assert!(manager.hold_open("osc-monitor-1"));
    manager.release_open("osc-monitor-1");
    assert_eq!(*lock(&heard.changes), 0);
}

#[test]
fn a_failed_bind_reads_as_failed_with_its_reason() {
    let tracer = tracer();
    // Hold a UDP port, then ask the manager for it.
    let held = UdpSocket::bind("127.0.0.1:0").expect("hold");
    let port = held.local_addr().expect("addr").port();
    let host = Arc::new(crate::backends::osc_support::NoHost {
        settings: Mutex::new(gremlin_os_win::osc_net::OscServerSettings {
            host: "127.0.0.1".to_owned(),
            port,
            ..Default::default()
        }),
    });
    let manager = OscManager::new(host, tracer, false);
    let backend = RustOscCardBackend::new(manager.clone(), sink(&Arc::default()));
    assert!(!manager.hold_open("osc-monitor-1"));
    let info = backend.listen_info();
    assert_eq!(info.state.as_deref(), Some("failed"));
    assert_eq!(info.port, port.to_string());
    let reason = info.reason.clone().expect("a reason");
    assert!(!reason.is_empty());
    let (line, warn) = listen_text(&info);
    assert!(warn && line.starts_with("Server not started: "), "{line}");
}
