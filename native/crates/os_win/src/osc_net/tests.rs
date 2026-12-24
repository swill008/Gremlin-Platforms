// SPDX-License-Identifier: GPL-3.0-only

//! OSC over the network: packets, bundles, malformed input and the listener thread.

use std::net::Ipv4Addr;

use super::net_rules::{is_in_use, table_pids};
use super::*;
use gremlin_core::osc::{Message, Timestamp};
use gremlin_core::osc_files::{clean_senders, sender_entry};
use gremlin_core::output::{OscArg, OscRequest, OscSender, OscType, OscValue};
use gremlin_core::stores::ModuleFile;
use serde_json::json;

const WAIT: Duration = Duration::from_secs(3);

fn listener() -> OscListener {
    OscListener::start("127.0.0.1", 0, OscShared::new()).expect("bind loopback")
}

fn client() -> UdpSocket {
    UdpSocket::bind("127.0.0.1:0").expect("client")
}

fn message(address: &str, args: Vec<Value>) -> Vec<u8> {
    osc::encode_message(&Message {
        address: address.to_owned(),
        args,
    })
    .expect("encode")
}

fn request(target: &str, address: &str, args: Vec<OscArg>) -> OscRequest {
    OscRequest {
        target: target.to_owned(),
        address: address.to_owned(),
        args,
        source: "test".to_owned(),
    }
}

fn number(n: f64, kind: OscType) -> OscArg {
    OscArg {
        value: OscValue::Number(n),
        kind,
    }
}

#[test]
fn message_round_trip_and_reply_target() {
    let l = listener();
    let c = client();
    let bytes = message("/Test/Fader", vec![Value::Float(0.5), Value::Int(3)]);
    c.send_to(&bytes, l.local_addr()).expect("send");
    let got = l.recv_timeout(WAIT).expect("message");
    assert_eq!(got.address, "/test/fader");
    assert_eq!(got.args, vec![Value::Float(0.5), Value::Int(3)]);
    assert_eq!(got.peer, c.local_addr().expect("addr"));
    assert_eq!(l.shared().last_sender(), Some(got.peer));

    // Sending to "reply" reaches the client that sent.
    let mut sender = UdpOscSender::new(l.shared().clone(), OscRoutes::default());
    let request = request("reply", "/back", vec![number(2.0, OscType::Int)]);
    assert!(!sender.send(request.clone()), "not running yet");
    assert_eq!(sender.last_refusal(), Some(NOT_RUNNING_REFUSAL));
    sender.set_running(true);
    assert!(sender.send(request));
    c.set_read_timeout(Some(WAIT)).expect("timeout");
    let mut buf = [0_u8; 512];
    let (len, _) = c.recv_from(&mut buf).expect("reply");
    let decoded = osc::decode_message(&buf[..len]).expect("decode");
    assert_eq!(decoded.address, "/back");
    assert_eq!(decoded.args, vec![Value::Int(2)]);
    // The Monitor shows what went, to whom (note out); a refusal isn't noted.
    let out = l.shared().traffic().recent();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].direction, crate::osc_traffic::Direction::Out);
    assert_eq!(out[0].address, "/back");
    assert_eq!(out[0].args, vec![Value::Int(2)]);
    assert_eq!(out[0].peer, format!("127.0.0.1:{}", got.peer.port()));
    assert!(l.stop(WAIT));
}

#[test]
fn bundle_arrives_in_order_and_noop_is_dropped() {
    let l = listener();
    let c = client();
    let a = message("/a", vec![Value::Int(1)]);
    let b = message("/b", vec![Value::Int(2)]);
    let bundle = osc::encode_bundle(Timestamp::Immediately, &[a, b]).expect("bundle");
    c.send_to(&message("/noop", vec![]), l.local_addr())
        .expect("send");
    c.send_to(&bundle, l.local_addr()).expect("send");
    assert_eq!(l.recv_timeout(WAIT).expect("a").address, "/a");
    assert_eq!(l.recv_timeout(WAIT).expect("b").address, "/b");
    assert!(l.try_recv().is_none(), "/noop is not queued");
    assert_eq!(l.malformed_count(), 0);
}

#[test]
fn malformed_packets_are_counted_and_logged_at_most_ten_times() {
    let l = listener();
    let c = client();
    for _ in 0..15 {
        c.send_to(b"not osc", l.local_addr()).expect("send");
    }
    c.send_to(&[], l.local_addr()).expect("empty");
    let deadline = SystemClock.monotonic() + WAIT;
    while l.malformed_count() < 16 && SystemClock.monotonic() < deadline {
        let _ = l.recv_timeout(Duration::from_millis(20));
    }
    assert_eq!(l.malformed_count(), 16);
    assert!(l.try_recv().is_none());

    // The limiter itself: 10 lines and the note, then nothing, until the next Run.
    let limiter = LimitedLog::default();
    let peer: SocketAddr = "127.0.0.1:9".parse().expect("addr");
    let written = (0..15)
        .filter(|_| report_malformed(&limiter, peer, "bad"))
        .count();
    assert_eq!(written, 11);
    limiter.reset();
    assert!(report_malformed(&limiter, peer, "bad"));
}

#[test]
fn stop_returns_within_its_bound_and_frees_the_thread() {
    let l = listener();
    let started = SystemClock.monotonic();
    assert!(l.stop(Duration::from_secs(1)));
    assert!((SystemClock.monotonic() - started) < Duration::from_secs(1));
    assert!(!l.is_alive());
}

/// What the `incoming` listener heard: each message's first value and the thread it ran on.
type Heard = Arc<Mutex<Vec<(Value, std::thread::ThreadId, Option<String>)>>>;

/// Waits (real time, bounded) until `heard` has `count` messages.
fn heard_at_least(heard: &Heard, more: &Event, count: usize) -> bool {
    for _ in 0..300 {
        more.clear();
        if lock(heard).len() >= count {
            return true;
        }
        more.wait_timeout(Duration::from_millis(10));
    }
    lock(heard).len() >= count
}

/// G-OSC10 (F3, AU-67): one listener thread for every packet. 200 packets are heard in the
/// order sent, every one on the same thread, the one named through the program's thread list
/// ("OSC listener"), none on a thread of its own. A stop ends that thread within its bound and
/// frees the port at once: a new listener binds the same port and hears there. Fails on a
/// thread per packet (several thread ids), on a thread not made through `threads::start` (no
/// program name), on packets handled out of order, and on a stop that leaves the thread or
/// the port behind (the stop's wait fails, or the port cannot be bound again).
#[test]
fn one_listener_thread_hears_every_packet_in_order_and_a_stop_frees_it_and_the_port() {
    const PACKETS: i32 = 200;
    /// Packets sent before waiting for the listener to catch up (loopback drops nothing).
    const BATCH: i32 = 20;
    const STOP_BOUND: Duration = Duration::from_secs(1);
    let shared = OscShared::new();
    let heard: Heard = Arc::default();
    let more = Arc::new(Event::new());
    let (sink, wake) = (Arc::clone(&heard), Arc::clone(&more));
    shared
        .signals()
        .on_incoming(Arc::new(move |_address, args, _peer| {
            let first = args.first().cloned().unwrap_or(Value::Nil);
            let me = std::thread::current();
            lock(&sink).push((first, me.id(), me.name().map(str::to_owned)));
            wake.set();
        }));
    let l = OscListener::start("127.0.0.1", 0, shared).expect("bind loopback");
    let to = l.local_addr();
    let sender = client();
    for n in 0..PACKETS {
        sender
            .send_to(&message("/flood", vec![Value::Int(n)]), to)
            .expect("send");
        if (n + 1) % BATCH == 0 {
            let sent = usize::try_from(n + 1).unwrap_or_default();
            assert!(heard_at_least(&heard, &more, sent), "heard {sent}");
        }
    }
    let got = lock(&heard).clone();
    assert_eq!(
        got.iter().map(|(v, _, _)| v.clone()).collect::<Vec<_>>(),
        (0..PACKETS).map(Value::Int).collect::<Vec<_>>(),
        "in the order sent"
    );
    let first_thread = got[0].1;
    assert!(
        got.iter().all(|(_, id, _)| *id == first_thread),
        "one thread for every packet"
    );
    assert_eq!(
        got[0].2.as_deref(),
        Some(format!("{}OSC listener", threads::PREFIX).as_str()),
        "the thread is the program's"
    );

    let port = to.port();
    let started = SystemClock.monotonic();
    assert!(l.stop(STOP_BOUND), "the thread ended within its bound");
    assert!(SystemClock.monotonic() - started < STOP_BOUND);
    assert!(!l.is_alive());
    let again =
        OscListener::start("127.0.0.1", port, OscShared::new()).expect("the port is free at once");
    sender
        .send_to(&message("/back", vec![Value::Int(1)]), again.local_addr())
        .expect("send");
    let back = again.recv_timeout(WAIT).expect("heard on the same port");
    assert_eq!(back.address, "/back");
    assert!(again.stop(STOP_BOUND));
}

#[test]
fn fixed_target_conversions_and_refusals() {
    let sink = client();
    sink.set_read_timeout(Some(WAIT)).expect("timeout");
    let port = sink.local_addr().expect("addr").port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t1".to_owned(),
            name: "Sink".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
        }],
    };
    let shared = OscShared::new();
    shared.note_received("/mix", &[Value::Int(1)]);
    let mut sender = UdpOscSender::new(shared, routes.clone());
    sender.set_running(true);
    let args = vec![
        number(0.5, OscType::Auto),
        OscArg {
            value: OscValue::Text("on".to_owned()),
            kind: OscType::Bool,
        },
        OscArg {
            value: OscValue::Text("abc".to_owned()),
            kind: OscType::Float,
        },
        number(3.0, OscType::Text),
    ];
    assert!(sender.send(request("t1", "/mix", args)));
    let mut buf = [0_u8; 512];
    let (len, _) = sink.recv_from(&mut buf).expect("datagram");
    let got = osc::decode_message(&buf[..len]).expect("decode");
    assert_eq!(
        got.args,
        vec![
            Value::Int(0), // Auto is Int here; 0.5 rounds to even, like Python round
            Value::True,
            Value::Str("abc".to_owned()),
            Value::Str("3".to_owned()),
        ]
    );

    assert!(!sender.send(request("nope", "/x", vec![])));
    assert_eq!(sender.last_refusal(), Some("no target named nope"));
    assert!(!sender.send(request("reply", "/x", vec![])));
    assert_eq!(sender.last_refusal(), Some("Reply to sender is Off"));
    assert!(!sender.send(request("t1", "x", vec![])));
    let mut off = routes;
    off.output_enabled = false;
    sender.set_routes(off);
    assert!(!sender.send(request("t1", "/x", vec![])));
    assert_eq!(sender.last_refusal(), Some("OSC output is Off"));
}

#[test]
fn reply_without_a_sender_is_refused() {
    let mut sender = UdpOscSender::new(OscShared::new(), OscRoutes::default());
    sender.set_running(true);
    assert!(!sender.send(request("reply", "/x", vec![])));
    assert_eq!(sender.last_refusal(), Some("no reply address yet"));
}
const MODULE: &str =
    include_str!("../../../../../test/golden_files/stores/samples/modules/osc/module.json");

fn ip(text: &str) -> IpAddr {
    text.parse().expect("ip")
}

fn list(entries: &[&str]) -> AllowList {
    AllowList::parse(&entries.iter().map(|e| (*e).to_owned()).collect::<Vec<_>>())
}

#[test]
fn allow_list_rules_match_python() {
    assert!(list(&[]).allows(ip("8.8.8.8")), "empty list: everyone");
    let a = list(&["10.0.0.0/8", "192.168.1.5", "fe80::/10"]);
    assert!(a.allows(ip("10.2.3.4")));
    assert!(a.allows(ip("192.168.1.5")));
    assert!(!a.allows(ip("192.168.1.6")));
    assert!(a.allows(ip("fe80::1")));
    assert!(!a.allows(ip("2001:db8::1")));
    assert!(a.allows(ip("::ffff:10.1.1.1")), "IPv4-mapped IPv6");
    assert!(!a.allows(ip("::ffff:11.1.1.1")));
    assert!(list(&["0.0.0.0/0"]).allows(ip("1.2.3.4")));
    assert!(!list(&["0.0.0.0/0"]).allows(ip("::1")), "family must match");
    // Only bad entries: a list is set, so nobody is let in.
    assert!(!list(&["nonsense"]).allows(ip("127.0.0.1")));
    assert!(a.allows_host("10.9.9.9"));
    assert!(a.allows_host("fe80::1%12"));
    assert!(!a.allows_host("not-an-address"));
    assert!(list(&[]).allows_host("anything"));
}

/// Spec 09 S160 (question 40a): a zone on an entry is ignored, so it still matches.
#[test]
fn allow_list_entry_with_an_ipv6_zone_matches_the_sender() {
    let a = list(&["fe80::1%eth0"]);
    assert!(a.allows(ip("fe80::1")));
    assert!(!a.allows(ip("fe80::2")));
    assert!(
        !list(&["fe80::1%"]).allows(ip("fe80::1")),
        "empty zone is bad"
    );
    assert!(
        !list(&["10.0.0.1%eth0"]).allows(ip("10.0.0.1")),
        "IPv4 has no zone"
    );
}

#[test]
fn sender_entries_are_normalised() {
    assert_eq!(
        sender_entry("192.168.1.7/24").as_deref(),
        Some("192.168.1.0/24")
    );
    assert_eq!(sender_entry(" 10.0.0.1 ").as_deref(), Some("10.0.0.1"));
    assert_eq!(sender_entry("10.0.0.1/32").as_deref(), Some("10.0.0.1/32"));
    assert_eq!(sender_entry("10.0.0.0/33"), None);
    assert_eq!(sender_entry("10.0.0.0/"), None);
    assert_eq!(sender_entry(""), None);
    assert_eq!(sender_entry("host.example"), None);
    let cleaned = clean_senders(Some(&json!(["10.0.0.5/8", "bad", "10.0.0.0/8", "::1"])));
    assert_eq!(cleaned, vec![json!("10.0.0.0/8"), json!("::1")]);
}

#[test]
fn listener_drops_blocked_senders_and_counts_them() {
    let l = listener();
    l.set_allow_senders(&["10.0.0.0/8".to_owned()]);
    let c = client();
    c.send_to(&message("/a", vec![Value::Int(1)]), l.local_addr())
        .expect("send");
    let deadline = SystemClock.monotonic() + WAIT;
    while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
        let _ = l.recv_timeout(Duration::from_millis(20));
    }
    assert_eq!(l.blocked_count(), 1);
    assert!(l.try_recv().is_none());
    let noted = l.shared().traffic().recent();
    assert_eq!(noted.len(), 1, "the Monitor still shows it");
    assert_eq!(
        (noted[0].address.as_str(), noted[0].matched.clone()),
        ("/a", vec!["blocked".to_owned()])
    );
    assert_eq!(
        l.shared().last_sender(),
        None,
        "a blocked sender is not remembered"
    );

    l.set_allow_senders(&["127.0.0.1".to_owned()]);
    c.send_to(&message("/b", vec![Value::Int(2)]), l.local_addr())
        .expect("send");
    assert_eq!(l.recv_timeout(WAIT).expect("allowed").address, "/b");

    l.set_allow_senders(&[]);
    c.send_to(&message("/c", vec![]), l.local_addr())
        .expect("send");
    assert_eq!(l.recv_timeout(WAIT).expect("everyone").address, "/c");
}

#[test]
fn incoming_signal_comes_for_allowed_and_blocked_senders_but_not_keep_alives() {
    // `OscRuntime.incoming`: every message but /noop, before the allow-list.
    let l = listener();
    let heard: Arc<Mutex<Vec<(String, usize, IpAddr)>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let id = l
        .shared()
        .signals()
        .on_incoming(Arc::new(move |address, args, peer| {
            lock(&sink).push((address.to_owned(), args.len(), peer.ip()));
        }));
    let c = client();
    c.send_to(&message("/noop", vec![]), l.local_addr())
        .expect("send");
    c.send_to(&message("/A", vec![Value::Int(1)]), l.local_addr())
        .expect("send");
    assert_eq!(l.recv_timeout(WAIT).expect("allowed").address, "/a");
    l.set_allow_senders(&["10.0.0.0/8".to_owned()]);
    c.send_to(
        &message("/b", vec![Value::Int(2), Value::Int(3)]),
        l.local_addr(),
    )
    .expect("send");
    let deadline = SystemClock.monotonic() + WAIT;
    while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
        let _ = l.recv_timeout(Duration::from_millis(20));
    }
    let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
    assert_eq!(
        *lock(&heard),
        vec![
            ("/a".to_owned(), 1, loopback),
            ("/b".to_owned(), 2, loopback)
        ],
        "the blocked one too, the keep-alive not"
    );
    l.shared().signals().remove(id);
    l.set_allow_senders(&[]);
    c.send_to(&message("/c", vec![]), l.local_addr())
        .expect("send");
    assert_eq!(l.recv_timeout(WAIT).expect("everyone").address, "/c");
    assert_eq!(lock(&heard).len(), 2, "a removed listener hears nothing");
}

#[test]
fn bind_error_text() {
    assert_eq!(
        format_bind_detail(
            "Only one usage",
            true,
            8001,
            Some(&("osc.exe".to_owned(), 42))
        ),
        "Only one usage. Port 8001 is in use by osc.exe (PID 42)."
    );
    assert_eq!(
        format_bind_detail("In use.", true, 8001, None),
        "In use. Port 8001 is in use by another program."
    );
    assert_eq!(format_bind_detail("Denied  ", false, 80, None), "Denied.");
    assert_eq!(format_bind_detail("", false, 80, None), "");
}

#[test]
fn real_port_in_use_names_this_program() {
    // Hold a UDP port on loopback, bind it again, and read what the detail says.
    let held = UdpSocket::bind("127.0.0.1:0").expect("hold");
    let port = held.local_addr().expect("addr").port();
    let error = UdpSocket::bind(("127.0.0.1", port)).expect_err("second bind");
    assert!(is_in_use(&error));
    assert_eq!(
        bind_error_reason("127.0.0.1", port, &error),
        format!("port {port} is in use")
    );
    let holder = port_holder(port).expect("holder found");
    assert_eq!(holder.1, std::process::id());
    let detail = bind_error_detail(port, &error);
    assert!(
        detail.contains(&format!("Port {port} is in use by ")),
        "{detail}"
    );
    assert!(
        detail.contains(&format!("(PID {})", std::process::id())),
        "{detail}"
    );
    assert!(port_holder_free().is_none());
}

/// A port nobody holds: bind and drop one, then ask.
fn port_holder_free() -> Option<(String, u32)> {
    let port = UdpSocket::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port();
    port_holder(port)
}

#[test]
fn owner_table_rows_are_read_by_port() {
    // Count, then two IPv4 rows (address, port in network order, PID).
    let words = [
        2,
        0,
        u32::from(8001_u16.to_be()),
        111,
        0,
        u32::from(9000_u16.to_be()),
        222,
    ];
    assert_eq!(table_pids(&words, 3, 8001), vec![111]);
    assert_eq!(table_pids(&words, 3, 9000), vec![222]);
    assert!(table_pids(&words, 3, 1).is_empty());
    assert!(table_pids(&[], 3, 1).is_empty());
    assert!(
        table_pids(&[5, 0, 0], 3, 1).is_empty(),
        "a short table reads as empty"
    );
}

#[test]
fn module_file_gives_the_listener_and_routes() {
    let module = ModuleFile::read(MODULE).expect("module");
    let settings = OscServerSettings::from_module(&module);
    assert_eq!(settings.port, 9001);
    assert_eq!(settings.host, "127.0.0.1");
    assert!(settings.enabled && settings.output_enabled && settings.reply_to_sender);
    assert_eq!(settings.autorelease_delay_ms, 250);
    assert_eq!(settings.allow_senders, vec!["10.0.0.0/8".to_owned()]);
    let routes = OscRoutes::from_module(&module);
    assert!(routes.output_enabled && routes.reply_to_sender);
    assert_eq!(
        routes.targets,
        vec![OscTarget {
            id: "t1".to_owned(),
            name: "Default".to_owned(),
            host: "127.0.0.1".to_owned(),
            port: 8000,
        }]
    );
    // Started from the file (port 0 so the OS picks; the sample's 9001 may be held).
    let local = OscServerSettings {
        port: 0,
        ..settings
    };
    let l = OscListener::start_with(&local, OscShared::new()).expect("start");
    let c = client();
    c.send_to(&message("/x", vec![]), l.local_addr())
        .expect("send");
    let deadline = SystemClock.monotonic() + WAIT;
    while l.blocked_count() < 1 && SystemClock.monotonic() < deadline {
        let _ = l.recv_timeout(Duration::from_millis(20));
    }
    assert_eq!(l.blocked_count(), 1, "127.0.0.1 is not in 10.0.0.0/8");
}

#[test]
fn module_file_cleaning_matches_python() {
    let module = ModuleFile::read(
        r#"{"server": {"port": "9,001", "host": "  ", "enabled": "off",
            "autorelease_delay_ms": 99999, "output_enabled": "maybe",
            "reply_to_sender": 0, "allow_senders": ["bad", "10.0.0.9/8"]},
           "targets": [{"id": "reply", "name": " A ", "host": "h", "port": 70000},
                       5, {"id": "x"}, {"id": "x", "port": "8100"}]}"#,
    )
    .expect("module");
    let s = OscServerSettings::from_module(&module);
    assert_eq!((s.port, s.host.as_str(), s.enabled), (9001, "", false));
    assert_eq!(s.autorelease_delay_ms, 10000);
    assert!(s.output_enabled, "an unreadable flag keeps its default");
    assert!(!s.reply_to_sender);
    assert_eq!(s.allow_senders, vec!["10.0.0.0/8".to_owned()]);
    let routes = OscRoutes::from_module(&module);
    assert_eq!(routes.targets.len(), 3, "the non-object row is dropped");
    assert_ne!(routes.targets[0].id, "reply");
    assert_eq!(routes.targets[0].name, "A");
    assert_eq!(routes.targets[0].port, 8000, "a bad port becomes 8000");
    assert_eq!(routes.targets[1].id, "x");
    assert_ne!(routes.targets[2].id, "x", "a repeated id is replaced");
    assert_eq!(routes.targets[2].port, 8100);
}

#[test]
fn missing_server_and_targets_give_the_defaults() {
    let module = ModuleFile::read("{}").expect("module");
    assert_eq!(
        OscServerSettings::from_module(&module),
        OscServerSettings::default()
    );
    let routes = OscRoutes::from_module(&module);
    assert_eq!(routes.targets.len(), 1);
    assert_eq!(routes.targets[0].id, "296f02b125fa584ea2f77f94cd8de38d");
    assert_eq!(routes.targets[0].port, 8000);
    let empty = ModuleFile::read(r#"{"targets": []}"#).expect("module");
    assert!(OscRoutes::from_module(&empty).targets.is_empty());
}

// --- trace taps (texts of the old program) ---

fn tracer() -> Tracer {
    use gremlin_core::clock::VirtualClock;
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let dir = std::env::temp_dir().join(format!("gremlin_osc_trace_{}", std::process::id()));
    let tracer = Tracer::new(Arc::new(clock), Some(dir));
    tracer.set_enabled(true);
    tracer.set_osc_all(true);
    tracer
}

fn osc_lines(tracer: &Tracer) -> Vec<(String, String, String, bool)> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.control.starts_with("OSC "))
        .map(|l| (l.control, l.point, l.detail, l.warning))
        .collect()
}

fn wait_for_lines(tracer: &Tracer, count: usize) {
    let deadline = SystemClock.monotonic() + WAIT;
    while osc_lines(tracer).len() < count && SystemClock.monotonic() < deadline {
        SystemClock.sleep(Duration::from_millis(10));
    }
}

fn row(control: &str, point: &str, detail: &str, warning: bool) -> (String, String, String, bool) {
    (control.into(), point.into(), detail.into(), warning)
}

#[test]
fn python_value_texts() {
    // Values from the old args text module and osc_output._tags/_shown run in the old program.
    assert_eq!(args_text(&[]), "(no values)");
    let args = [
        Value::Double(0.5),
        Value::Int(3),
        Value::True,
        Value::False,
        Value::Nil,
        Value::Str("it's".into()),
        Value::Double(1_234_567.0),
        Value::Float(0.3),
        Value::Str("x".repeat(50)),
    ];
    assert_eq!(
        args_text(&args),
        format!(
            ",fiTFNsffs 0.5 3 \"it's\" 1.23457e+06 0.3 '{}\u{2026}'",
            "x".repeat(40)
        )
    );
    assert_eq!(py_float(1.0), "1.0");
    assert_eq!(py_float(0.1 + 0.2), "0.30000000000000004");
}

#[test]
fn listener_writes_the_receive_lines() {
    let tracer = tracer();
    let l = OscListener::start_traced(
        "127.0.0.1",
        0,
        OscShared::new(),
        &["10.0.0.0/8".to_owned()],
        tracer.clone(),
    )
    .expect("bind");
    let c = client();
    let me = c.local_addr().expect("local");
    c.send_to(&message("/A", vec![Value::Int(1)]), l.local_addr())
        .expect("send");
    wait_for_lines(&tracer, 1);
    l.set_allow_senders(&[]);
    c.send_to(&message("/noop", vec![]), l.local_addr())
        .expect("send");
    c.send_to(b"not osc", l.local_addr()).expect("send");
    c.send_to(
        &message("/Test/Fader", vec![Value::Float(0.5), Value::Int(3)]),
        l.local_addr(),
    )
    .expect("send");
    let got = l.recv_timeout(WAIT).expect("message");
    trace_received(&tracer, &got);
    wait_for_lines(&tracer, 4);
    let lines = osc_lines(&tracer);
    assert_eq!(
        lines[0],
        row(
            "OSC Receive",
            "BLOCKED",
            "sender 127.0.0.1 not on Allowed senders",
            false
        )
    );
    assert_eq!(
        lines[1],
        row(
            "OSC Receive",
            "OSC",
            &format!("/noop from 127.0.0.1:{} (keep-alive, ignored)", me.port()),
            false
        )
    );
    assert_eq!(lines[2].1, "BLOCKED");
    assert!(
        lines[2].2.starts_with("malformed packet from 127.0.0.1 ("),
        "{lines:?}"
    );
    assert!(lines[2].3);
    assert_eq!(
        lines[3],
        row(
            "OSC Receive",
            "OSC",
            &format!("in 127.0.0.1:{} /test/fader ,fi 0.5 3", me.port()),
            false
        )
    );
}

#[test]
fn sender_writes_the_output_lines() {
    let tracer = tracer();
    let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
    let port = sink.local_addr().expect("addr").port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t1".to_owned(),
            name: "Sink".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
        }],
    };
    trace_settings_read(&tracer, &routes);
    let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
    assert!(!sender.send(request("t1", "/x", vec![])), "not running");
    sender.set_running(true);
    let args = vec![
        number(0.5, OscType::Float),
        number(3.0, OscType::Int),
        OscArg {
            value: OscValue::Text("on".to_owned()),
            kind: OscType::Bool,
        },
        OscArg {
            value: OscValue::Text("abc".to_owned()),
            kind: OscType::Float,
        },
    ];
    assert!(sender.send(request("t1", "/mix", args)));
    assert!(!sender.send(request("nope", "/mix", vec![])));
    sender.set_running(false);
    let host = format!("127.0.0.1:{port}");
    assert_eq!(
        osc_lines(&tracer),
        vec![
            row(
                "OSC Setup and files",
                "OSC",
                "settings read from OSC/module.json (1 targets)",
                false
            ),
            row(
                "OSC Output",
                "BLOCKED",
                "send refused: the profile isn't running. Start the profile, then try again.",
                false
            ),
            row(
                "OSC Output",
                "OSC",
                "/mix value 'abc' is not float: sent as text",
                false
            ),
            row("OSC Output", "OSC", &format!("client {host} open"), false),
            row(
                "OSC Output",
                "OSC",
                &format!("out Sink {host} /mix ,fiTs 0.5 3 True 'abc' (test)"),
                false
            ),
            row(
                "OSC Output",
                "BLOCKED",
                "send refused: no target named nope",
                false
            ),
            row("OSC Output", "OSC", "clients closed (1)", false),
        ]
    );
}

#[test]
fn nothing_is_written_with_the_area_off() {
    let tracer = tracer();
    tracer.set_osc(OscArea::Receive, false);
    let l = OscListener::start_traced("127.0.0.1", 0, OscShared::new(), &[], tracer.clone())
        .expect("bind");
    client()
        .send_to(&message("/noop", vec![]), l.local_addr())
        .expect("send");
    client().send_to(b"junk", l.local_addr()).expect("send");
    SystemClock.sleep(Duration::from_millis(200));
    assert!(osc_lines(&tracer).is_empty());
}

// --- error texts (golden from the old program) ---

#[test]
fn bind_errors_read_as_python_oserror_text() {
    let held = UdpSocket::bind("127.0.0.1:0").expect("hold");
    let port = held.local_addr().expect("addr").port();
    let error = UdpSocket::bind(("127.0.0.1", port)).expect_err("second bind");
    let detail = bind_error_detail(port, &error);
    // Plain words from one helper (question 22 a), never Python's "[WinError ...]" form.
    assert!(
        detail.starts_with(gremlin_core::os_errors::plain_reason(&error).as_ref()),
        "{detail}"
    );
    assert!(
        !detail.contains("WinError") && !detail.contains("Errno"),
        "{detail}"
    );
    let error = UdpSocket::bind("192.0.2.1:0").expect_err("not this PC's address");
    let detail = bind_error_detail(0, &error);
    assert!(
        detail.starts_with(gremlin_core::os_errors::plain_reason(&error).as_ref()),
        "{detail}"
    );
    assert!(
        !detail.contains("WinError") && !detail.contains("Errno"),
        "{detail}"
    );
    assert_eq!(
        bind_error_reason("192.0.2.1", 0, &error),
        "192.0.2.1 isn't an address of this PC"
    );
    // Any other code: the helper's plain words, no code, no final period.
    let other = io::Error::from_raw_os_error(10051);
    assert_eq!(
        bind_error_reason("h", 1, &other),
        gremlin_core::os_errors::plain_reason(&other).trim_end_matches('.')
    );
}

#[test]
fn a_failed_send_reads_as_python_oserror_text() {
    let tracer = tracer();
    let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
    let port = sink.local_addr().expect("addr").port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t1".to_owned(),
            name: "Sink".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
        }],
    };
    let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
    sender.set_running(true);
    let big = OscArg {
        value: OscValue::Text("x".repeat(70_000)),
        kind: OscType::Text,
    };
    assert!(!sender.send(request("t1", "/big", vec![big])));
    let lines = osc_lines(&tracer);
    let failed = lines
        .iter()
        .find(|l| l.2.starts_with("send error"))
        .expect("a send error line");
    let reason = gremlin_core::os_errors::plain_reason(&io::Error::from_raw_os_error(10040));
    assert_eq!(
        failed.2,
        format!("send error Sink 127.0.0.1:{port}: {reason}")
    );
    assert!(!failed.2.contains("WinError") && !failed.2.contains("Errno"));
    assert!(failed.3, "a warning line");
}

#[test]
fn netmask_entries_and_the_bad_entry_warning_read_as_python() {
    // Golden from `ipaddress.ip_network(text, strict=False)`.
    for (typed, shown) in [
        ("10.1.2.3/255.255.255.0", Some("10.1.2.0/24")),
        ("10.0.0.0/0.0.0.255", Some("10.0.0.0/24")),
        ("10.0.0.0/255.255.255.255", Some("10.0.0.0/32")),
        ("10.0.0.0/0.0.0.0", Some("0.0.0.0/0")),
        ("10.0.0.0/255.0.255.0", None),
        ("10.0.0.0/0.0.255.0", None),
        ("10.0.0.0/255.255.255.0.0", None),
        ("10.0.0.0/255.255.255.256", None),
        ("::1/ffff::", None),
    ] {
        assert_eq!(sender_entry(typed).as_deref(), shown, "{typed}");
    }
    let list = AllowList::parse(&["10.0.0.0/255.255.255.0".to_owned()]);
    assert!(list.allows("10.0.0.9".parse().expect("ip")));
    assert!(!list.allows("10.0.1.9".parse().expect("ip")));
    assert_eq!(
        allow_entry_warning("bad host"),
        "OSC: allow-list entry 'bad host' is not an IP or range"
    );
}

#[test]
fn ints_past_31_bits_go_as_64_bit_h_like_python_osc() {
    // Bytes from python-osc's builder for `int(round(value))` (venv, temporary
    // USERPROFILE): the tag is `h` once `bit_length() > 31`, so -2**31 is `h` too.
    let golden: [(f64, &str); 6] = [
        (2_147_483_647.0, "2f6100002c6900007fffffff"),
        (2_147_483_648.0, "2f6100002c6800000000000080000000"),
        (-2_147_483_648.0, "2f6100002c680000ffffffff80000000"),
        (4_294_967_296.0, "2f6100002c6800000000000100000000"),
        (
            4_611_686_018_427_387_904.0,
            "2f6100002c6800004000000000000000",
        ),
        (
            -9_223_372_036_854_775_808.0,
            "2f6100002c6800008000000000000000",
        ),
    ];
    let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
    sink.set_read_timeout(Some(WAIT)).expect("timeout");
    let port = sink.local_addr().expect("addr").port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t1".to_owned(),
            name: "Sink".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
        }],
    };
    let mut sender = UdpOscSender::new(OscShared::new(), routes);
    sender.set_running(true);
    for (value, hex) in golden {
        assert!(sender.send(request("t1", "/a", vec![number(value, OscType::Int)])));
        let mut buf = [0_u8; 64];
        let (len, _) = sink.recv_from(&mut buf).expect("datagram");
        let got: String = buf[..len].iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(got, hex, "{value}");
    }
    // Past 64 bits python-osc's build fails; nothing is sent.
    assert!(!sender.send(request(
        "t1",
        "/a",
        vec![number(9_223_372_036_854_775_808.0, OscType::Int)]
    )));
    sink.set_read_timeout(Some(Duration::from_millis(200)))
        .expect("timeout");
    assert!(sink.recv_from(&mut [0_u8; 64]).is_err());
}

#[test]
fn nan_and_infinity_go_the_way_python_sends_them() {
    // The old program (`osc_output.convert` then python-osc's builder), venv, temporary
    // USERPROFILE. Float: the IEEE bytes. Int: NaN falls back to text, infinity raises
    // OverflowError (nothing is sent). Bool: true. Text: `str(value)`.
    let nan = f64::NAN;
    let inf = f64::INFINITY;
    let text = |t: &str| OscArg {
        value: OscValue::Text(t.to_owned()),
        kind: OscType::Int,
    };
    let with_kind = |mut arg: OscArg, kind: OscType| {
        arg.kind = kind;
        arg
    };
    let cases: Vec<(OscArg, Option<&str>)> = vec![
        (
            number(nan, OscType::Float),
            Some("2f6100002c6600007fc00000"),
        ),
        (
            number(inf, OscType::Float),
            Some("2f6100002c6600007f800000"),
        ),
        (
            number(-inf, OscType::Float),
            Some("2f6100002c660000ff800000"),
        ),
        (
            with_kind(text("Infinity"), OscType::Float),
            Some("2f6100002c6600007f800000"),
        ),
        (number(nan, OscType::Bool), Some("2f6100002c540000")),
        (number(-inf, OscType::Bool), Some("2f6100002c540000")),
        (number(nan, OscType::Int), Some("2f6100002c7300006e616e00")),
        (text("nan"), Some("2f6100002c7300006e616e00")),
        (number(inf, OscType::Int), None),
        (number(-inf, OscType::Int), None),
        (text("Infinity"), None),
        (number(inf, OscType::Text), Some("2f6100002c730000696e6600")),
        (
            number(-inf, OscType::Text),
            Some("2f6100002c7300002d696e6600000000"),
        ),
        (number(nan, OscType::Text), Some("2f6100002c7300006e616e00")),
    ];
    let sink = UdpSocket::bind("127.0.0.1:0").expect("sink");
    sink.set_read_timeout(Some(Duration::from_millis(300)))
        .expect("timeout");
    let port = sink.local_addr().expect("addr").port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t1".to_owned(),
            name: "Sink".to_owned(),
            host: "127.0.0.1".to_owned(),
            port,
        }],
    };
    let tracer = tracer();
    let mut sender = UdpOscSender::new(OscShared::new(), routes).with_tracer(tracer.clone());
    sender.set_running(true);
    for (index, (arg, hex)) in cases.into_iter().enumerate() {
        let sent = sender.send(request("t1", "/a", vec![arg]));
        let mut buf = [0_u8; 64];
        match hex {
            Some(hex) => {
                assert!(sent, "case {index}");
                let (len, _) = sink.recv_from(&mut buf).expect("datagram");
                let got: String = buf[..len].iter().map(|b| format!("{b:02x}")).collect();
                assert_eq!(got, hex, "case {index}");
            }
            None => {
                assert!(!sent, "case {index}");
                assert!(
                    sink.recv_from(&mut buf).is_err(),
                    "case {index}: nothing sent"
                );
            }
        }
    }
    let lines = osc_lines(&tracer);
    let has = |text: &str| lines.iter().any(|l| l.2 == text);
    assert!(has("/a value nan is not int: sent as text"), "{lines:?}");
    // The text 'nan' says the same again at once: rate limited per address.
    assert!(
        has(&format!(
            "send error Sink 127.0.0.1:{port}: cannot convert float infinity to integer"
        )),
        "{lines:?}"
    );
}

/// 13 S147 (CA-8): a send while no Run is going tells the caller what to do; the old text
/// stopped at "the profile isn't running".
#[test]
fn osc_refusal_says_start_the_profile() {
    let l = listener();
    let mut sender = UdpOscSender::new(l.shared().clone(), OscRoutes::default());
    assert!(!sender.send(request("reply", "/back", vec![number(2.0, OscType::Int)])));
    let why = sender.last_refusal().expect("a refusal");
    assert!(why.ends_with("Start the profile, then try again."), "{why}");
}
