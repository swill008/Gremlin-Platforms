// SPDX-License-Identifier: GPL-3.0-only

//! The OSC manager: when the port is held, opened and closed.

use super::*;
use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use std::net::UdpSocket;
use std::time::UNIX_EPOCH;

const WAIT: Duration = Duration::from_secs(5);

/// One applied OSC message: (unit id, args, mode, address).
type Applied = (String, Vec<Value>, String, String);

#[derive(Default)]
struct Fake {
    settings: Mutex<OscServerSettings>,
    uses_osc: Mutex<bool>,
    rows: Mutex<Vec<(String, OscRow)>>,
    applied: Mutex<Vec<Applied>>,
    learned: Mutex<Vec<String>>,
    incoming: Mutex<Vec<(String, Vec<Value>, SocketAddr)>>,
    errors: Mutex<Vec<(String, String)>>,
    infos: Mutex<Vec<ListenInfo>>,
    changes: Mutex<u32>,
    held: Mutex<usize>,
    released: Mutex<u32>,
    /// While true, `incoming` blocks on the test message's address (a slow host).
    hold_test: Mutex<bool>,
    hold_test_changed: std::sync::Condvar,
}

impl OscHost for Fake {
    fn settings(&self) -> OscServerSettings {
        lock(&self.settings).clone()
    }
    fn profile_uses_osc(&self) -> bool {
        *lock(&self.uses_osc)
    }
    fn matches(&self, address: &str, _args: &[Value]) -> Vec<OscRow> {
        lock(&self.rows)
            .iter()
            .filter(|(a, _)| a == address)
            .map(|(_, r)| r.clone())
            .collect()
    }
    fn answered_by(&self, address: &str) -> Vec<OscRow> {
        self.matches(address, &[])
    }
    fn current_mode(&self) -> String {
        "Default".to_owned()
    }
    fn apply(&self, row: &OscRow, args: &[Value], mode: &str, address: &str) {
        lock(&self.applied).push((
            row.uid.clone(),
            args.to_vec(),
            mode.to_owned(),
            address.to_owned(),
        ));
    }
    fn held_count(&self) -> usize {
        *lock(&self.held)
    }
    fn release_held(&self) {
        *lock(&self.released) += 1;
    }
    fn incoming(&self, address: &str, args: &[Value], peer: SocketAddr) {
        if address == TEST_ADDRESS {
            let mut held = lock(&self.hold_test);
            while *held {
                held = self
                    .hold_test_changed
                    .wait(held)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        }
        lock(&self.incoming).push((address.to_owned(), args.to_vec(), peer));
    }
    fn learned(&self, address: &str, _args: &[Value]) {
        lock(&self.learned).push(address.to_owned());
    }
    fn listen_changed(&self) {
        *lock(&self.changes) += 1;
    }
    fn port_changed(&self, info: &ListenInfo) {
        lock(&self.infos).push(info.clone());
    }
    fn show_error(&self, title: &str, detail: &str) {
        lock(&self.errors).push((title.to_owned(), detail.to_owned()));
    }
}

fn tracer(name: &str) -> Tracer {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let dir = std::env::temp_dir().join(format!("gremlin_osc_mgr_{name}_{}", std::process::id()));
    let tracer = Tracer::new(Arc::new(clock), Some(dir));
    tracer.set_enabled(true);
    tracer.set_osc_all(true);
    tracer
}

fn fake_with_port0() -> Arc<Fake> {
    let fake = Arc::new(Fake::default());
    *lock(&fake.settings) = OscServerSettings {
        host: "127.0.0.1".to_owned(),
        port: 0,
        ..OscServerSettings::default()
    };
    fake
}

fn manager(name: &str, fake: &Arc<Fake>) -> (OscManager, Tracer) {
    let tr = tracer(name);
    let host: Arc<dyn OscHost> = fake.clone();
    (OscManager::new(host, tr.clone(), false), tr)
}

fn details(tracer: &Tracer, area: &str) -> Vec<String> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.control == format!("OSC {area}"))
        .map(|l| l.detail)
        .collect()
}

fn send(to: std::net::SocketAddr, address: &str, args: Vec<Value>) {
    let bytes = osc::encode_message(&osc::Message {
        address: address.to_owned(),
        args,
    })
    .expect("encode");
    let socket = UdpSocket::bind("127.0.0.1:0").expect("socket");
    socket.send_to(&bytes, to).expect("send");
}

fn wait_until(mut done: impl FnMut() -> bool) -> bool {
    let deadline = SystemClock.monotonic() + WAIT;
    while !done() && SystemClock.monotonic() < deadline {
        SystemClock.sleep(Duration::from_millis(10));
    }
    done()
}

/// Waits until the pump (started by the open port) has handled `count` messages in all:
/// the Monitor's traffic note is the last step of each.
fn wait_handled(m: &OscManager, count: usize) -> bool {
    wait_until(|| m.shared().traffic().recent().len() >= count)
}

fn row(uid: &str, name: &str) -> OscRow {
    OscRow {
        uid: uid.to_owned(),
        name: name.to_owned(),
        label: "/a".to_owned(),
        ..OscRow::default()
    }
}

#[test]
fn hold_and_release_open_and_close_the_port() {
    let fake = fake_with_port0();
    let (m, tr) = manager("hold", &fake);
    assert!(!m.is_open());
    assert!(m.hold_open("monitor"));
    assert!(m.is_open());
    assert_eq!(m.who(), "Monitor");
    assert!(m.hold_open(RECORDER_TOKEN));
    assert_eq!(m.who(), "Monitor, recording");
    m.release_open("monitor");
    assert!(m.is_open(), "the recorder still holds it");
    m.release_open(RECORDER_TOKEN);
    assert!(!m.is_open());
    assert_eq!(m.who(), "nobody");
    let setup = details(&tr, "Setup and files");
    assert!(setup.contains(&"Monitor holds the port".to_owned()));
    assert!(setup.contains(&"recording holds the port".to_owned()));
    assert!(setup.contains(&"Monitor released the port".to_owned()));
    let receive = details(&tr, "Receive");
    assert!(receive
        .iter()
        .any(|d| d.starts_with("port 127.0.0.1:") && d.ends_with(" open (Monitor)")));
    assert!(receive.contains(&"port closed".to_owned()));
}

#[test]
fn open_always_stays_open_until_close_always() {
    let fake = fake_with_port0();
    let (m, tr) = manager("always", &fake);
    m.open_always();
    assert!(m.is_open());
    assert_eq!(m.who(), "always listening");
    assert_eq!(m.listen_info().state, ListenState::Listening);
    m.hold_open("monitor");
    m.release_open("monitor");
    assert!(m.is_open());
    m.close_always();
    assert!(!m.is_open());
    assert!(details(&tr, "Setup and files").contains(&"Quit: always listening ended".to_owned()));
    let infos = lock(&fake.infos).clone();
    assert_eq!(infos.first().map(|i| i.state), Some(ListenState::Listening));
    assert_eq!(infos.last().map(|i| i.state), Some(ListenState::Closed));
}

#[test]
fn osc_off_does_not_open_the_port() {
    let fake = fake_with_port0();
    lock(&fake.settings).enabled = false;
    let (m, tr) = manager("off", &fake);
    m.open_always();
    assert!(!m.is_open());
    let info = m.listen_info();
    assert_eq!(
        (info.state, info.reason.as_str()),
        (ListenState::Closed, "off")
    );
    assert!(details(&tr, "Receive")
        .contains(&"port not opened: OSC is Off in OSC Setup (always listening)".to_owned()));
}

#[test]
fn test_mode_never_binds() {
    let fake = fake_with_port0();
    let tr = tracer("testmode");
    let host: Arc<dyn OscHost> = fake.clone();
    let m = OscManager::new(host, tr, true);
    m.open_always();
    assert!(!m.is_open());
}

/// 13 S55: loopback OSC binds 127.0.0.1 on an OS-picked port in test mode whatever the
/// saved settings say, a real packet reaches the receive path, and closing frees the port.
#[test]
fn loopback_opens_a_real_port_in_test_mode_and_closes_it() {
    let fake = Arc::new(Fake::default());
    *lock(&fake.settings) = OscServerSettings {
        host: "8.8.8.8".to_owned(),
        port: 9,
        enabled: false,
        ..OscServerSettings::default()
    };
    let host: Arc<dyn OscHost> = fake.clone();
    let m = OscManager::new(host, tracer("loopback"), true);
    let port = m.open_loopback().expect("bound");
    assert_ne!(port, 0);
    assert_eq!(m.bound_addr().unwrap().ip().to_string(), "127.0.0.1");
    send(
        std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        "/loop/test",
        vec![],
    );
    assert!(wait_until(|| !m.shared().traffic().recent().is_empty()));
    m.close_loopback();
    assert!(!m.is_open());
}

/// A UDP port on 127.0.0.1 the OS had free a moment ago.
fn free_port() -> u16 {
    UdpSocket::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port()
}

/// 09 S178, D-OSC-TEST-MODE-WORDING: OSC test mode works in the normal program (it was
/// refused outside the test mode): it listens on 127.0.0.1 and an OS-picked port whatever
/// the saved settings say, then switching it off goes back to the saved settings.
#[test]
fn osc_test_mode_switches_on_and_off_in_the_normal_program() {
    let saved = free_port();
    let fake = Arc::new(Fake::default());
    *lock(&fake.settings) = OscServerSettings {
        host: "127.0.0.1".to_owned(),
        port: saved,
        enabled: true,
        ..OscServerSettings::default()
    };
    let (m, _) = manager("switch-normal", &fake);
    m.open_always();
    assert_eq!(m.bound_addr().expect("saved port").port(), saved);
    assert!(!m.loopback_on());

    let port = m
        .open_loopback()
        .expect("test mode opens outside the test mode");
    assert!(m.loopback_on());
    assert_eq!(m.loopback_port(), Some(port));
    assert_eq!(m.bound_addr().unwrap().ip().to_string(), "127.0.0.1");
    assert_eq!(m.bound_addr().unwrap().port(), port);

    m.close_loopback();
    assert!(!m.loopback_on());
    assert_eq!(m.loopback_port(), None);
    assert_eq!(
        m.bound_addr()
            .expect("the saved settings listen again")
            .port(),
        saved
    );
}

/// 09 S178: with OSC Off in the saved settings, test mode still listens, and switching it
/// off leaves the port closed (the saved settings say Off).
#[test]
fn osc_test_mode_pauses_saved_settings_that_say_off() {
    let fake = Arc::new(Fake::default());
    *lock(&fake.settings) = OscServerSettings {
        host: "8.8.8.8".to_owned(),
        port: 9,
        enabled: false,
        ..OscServerSettings::default()
    };
    let (m, _) = manager("switch-off-saved", &fake);
    m.open_always();
    assert!(!m.is_open());
    assert!(m.open_loopback().is_some());
    assert!(m.is_open());
    m.close_loopback();
    assert!(!m.is_open());
}

/// 09 S179: the trace lines in the OSC Setup area; the status line text; the holder name.
#[test]
fn osc_test_mode_writes_its_trace_lines() {
    let fake = fake_with_port0();
    let (m, tr) = manager("switch-trace", &fake);
    let port = m.open_loopback().expect("bound");
    assert!(m.who().contains("OSC test mode"));
    m.close_loopback();
    let setup = details(&tr, "Setup and files");
    assert!(
        setup.contains(&format!("OSC test mode on (127.0.0.1:{port})")),
        "{setup:?}"
    );
    assert!(setup.contains(&"OSC test mode off".to_owned()), "{setup:?}");
    assert_eq!(
        test_status_line(port),
        format!(
            "OSC test mode: listening on 127.0.0.1:{port} only. Your OSC settings are \
             paused until you switch it off."
        )
    );
}

/// 09 S180: Send test message goes over UDP through the real receive path (Monitor and
/// trace), reaches no input, and says how long it took; off, it sends nothing.
#[test]
fn send_test_message_round_trips_through_the_receive_path() {
    let fake = fake_with_port0();
    lock(&fake.rows).push((TEST_ADDRESS.to_owned(), row("u1", "OSC Button 1")));
    let (m, tr) = manager("switch-send", &fake);
    assert_eq!(m.send_test_message(), TestOutcome::Off);
    m.open_loopback().expect("bound");
    let outcome = m.send_test_message();
    assert!(
        matches!(outcome, TestOutcome::Received { ms } if ms < 2000),
        "{outcome:?}"
    );
    assert!(test_outcome_text(&outcome).starts_with("Test message received in "));
    assert!(wait_handled(&m, 1));
    let recent = m.shared().traffic().recent();
    assert_eq!(recent[0].address, TEST_ADDRESS);
    assert!(recent[0].matched.is_empty(), "reaches no input");
    assert!(lock(&fake.applied).is_empty(), "reaches no input");
    assert!(
        details(&tr, "Receive")
            .iter()
            .any(|d| d.contains(TEST_ADDRESS)),
        "traced like any message"
    );
    assert!(
        !lock(&fake.incoming)
            .iter()
            .any(|(a, _, _)| a == TEST_ADDRESS),
        "the test message does not go to the host"
    );
    m.close_loopback();
    assert_eq!(m.send_test_message(), TestOutcome::Off);
    assert_eq!(
        test_outcome_text(&TestOutcome::NotReceived),
        "Test message not received within 2 s."
    );
}

/// 09 S180: the test message is answered before the host is told, so a slow host
/// (`incoming` blocked) does not make it "not received". On the old code `handle` called
/// `host.incoming` first, the block held the receive path past the 2 s wait, and the outcome
/// was `NotReceived`.
#[test]
fn send_test_message_does_not_wait_for_the_host() {
    let fake = fake_with_port0();
    *lock(&fake.hold_test) = true;
    let (m, _tr) = manager("switch-send-slow-host", &fake);
    m.open_loopback().expect("bound");
    let outcome = m.send_test_message();
    *lock(&fake.hold_test) = false;
    fake.hold_test_changed.notify_all();
    assert!(
        matches!(outcome, TestOutcome::Received { .. }),
        "{outcome:?}"
    );
    m.close_loopback();
}

#[test]
fn run_opens_the_port_only_for_a_profile_with_osc_inputs() {
    let fake = fake_with_port0();
    let (m, tr) = manager("run", &fake);
    m.start();
    assert!(!m.is_open());
    m.stop();
    *lock(&fake.uses_osc) = true;
    *lock(&fake.held) = 2;
    m.start();
    assert!(m.is_open());
    assert_eq!(m.who(), "Run");
    m.stop();
    assert!(!m.is_open());
    assert_eq!(*lock(&fake.released), 2);
    let setup = details(&tr, "Setup and files");
    assert!(
        setup.contains(&"Run: the profile has no OSC inputs (port not opened for it)".to_owned())
    );
    assert!(setup.contains(&"Run: the profile uses OSC inputs".to_owned()));
    assert!(setup.contains(&"Stop: 2 held inputs released".to_owned()));
    assert!(details(&tr, "Receive")
        .iter()
        .any(|d| d.ends_with(" open (Run)")));
}

#[test]
fn run_with_a_monitor_open_says_it_is_already_open() {
    let fake = fake_with_port0();
    *lock(&fake.uses_osc) = true;
    let (m, tr) = manager("already", &fake);
    m.hold_open("monitor");
    m.start();
    assert_eq!(m.who(), "Run, Monitor");
    assert!(details(&tr, "Receive")
        .iter()
        .any(|d| d.contains("already open; now used by Run, Monitor")));
    m.stop();
    assert!(m.is_open(), "the Monitor still holds it");
    m.release_open("monitor");
    assert!(!m.is_open());
}

#[test]
fn a_message_reaches_its_row_through_the_pump() {
    let fake = fake_with_port0();
    *lock(&fake.uses_osc) = true;
    lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
    lock(&fake.rows).push(("/b".to_owned(), row("u2", "OSC Button 2")));
    let (m, tr) = manager("dispatch", &fake);
    m.start();
    m.start_pump().expect("pump");
    let addr = m.bound_addr().expect("open");
    send(addr, "/A", vec![Value::Int(1)]);
    assert!(wait_until(|| !lock(&fake.applied).is_empty()));
    let applied = lock(&fake.applied).clone();
    assert_eq!(applied.len(), 1);
    assert_eq!(applied[0].0, "u1");
    assert_eq!(applied[0].1, vec![Value::Int(1)]);
    assert_eq!(applied[0].2, "Default");
    assert_eq!(applied[0].3, "/a");
    assert!(m.shutdown(WAIT));
    let receive = details(&tr, "Receive");
    assert!(receive
        .iter()
        .any(|d| d.starts_with("in 127.0.0.1:") && d.ends_with(" /a ,i 1")));
    let inputs = details(&tr, "Inputs");
    assert!(inputs.contains(&"/a \u{2192} OSC Button 1 (button)".to_owned()));
}

#[test]
fn no_run_means_no_event_and_the_trace_says_so() {
    let fake = fake_with_port0();
    lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
    let (m, tr) = manager("norun", &fake);
    m.hold_open("monitor");
    send(m.bound_addr().expect("open"), "/a", vec![Value::Int(1)]);
    assert!(wait_handled(&m, 1));
    assert!(lock(&fake.applied).is_empty());
    assert!(details(&tr, "Inputs").contains(&"OSC Button 1: not running (no event)".to_owned()));
    m.release_open("monitor");
}

#[test]
fn no_input_and_data_mismatch_lines() {
    let fake = fake_with_port0();
    let (m, tr) = manager("nomatch", &fake);
    m.hold_open("monitor");
    let addr = m.bound_addr().expect("open");
    send(addr, "/zzz", vec![]);
    assert!(wait_handled(&m, 1));
    let inputs = details(&tr, "Inputs");
    assert!(inputs.contains(&"/zzz: no input answers".to_owned()));
    let receive = details(&tr, "Receive");
    assert!(receive.iter().any(|d| d.ends_with(" /zzz (no values)")));
    m.release_open("monitor");
}

#[test]
fn a_monitor_hold_alone_reads_messages_into_the_monitor_and_the_trace() {
    // OSC-RX (finding 9): the program never called `start_pump` or `poll`, so a received
    // message waited in the listener's queue: no Monitor row, no "in" line. Python's
    // listener hands every packet on from the moment it binds (`_from_thread`); here the
    // port that opens starts the pump. Nobody polls in this test.
    let fake = fake_with_port0();
    lock(&fake.rows).push(("/gear_toggle".to_owned(), row("u1", "OSC Button 1")));
    let (m, tr) = manager("holdonly", &fake);
    assert!(m.hold_open("monitor"));
    send(
        m.bound_addr().expect("open"),
        "/gear_toggle",
        vec![Value::Float(1.0)],
    );
    assert!(wait_handled(&m, 1), "the Monitor got the message");
    let entry = m.shared().traffic().recent()[0].clone();
    assert_eq!(entry.address, "/gear_toggle");
    assert_eq!(entry.matched, vec!["OSC Button 1".to_owned()]);
    assert_eq!(lock(&fake.incoming).len(), 1, "incoming heard it once");
    assert!(details(&tr, "Receive")
        .iter()
        .any(|d| d.starts_with("in 127.0.0.1:") && d.contains(" /gear_toggle ,f ")));
    m.release_open("monitor");
    assert!(m.shutdown(WAIT));
}

#[test]
fn listen_changed_reaches_the_host_and_the_signal_listeners_in_that_order() {
    // `OscRuntime.listenChanged` (J2-W2A) comes from Listen and from a port change; the
    // host is told first, then the listeners, once each.
    let fake = fake_with_port0();
    let (m, _tr) = manager("signal", &fake);
    let heard = Arc::new(Mutex::new(Vec::<usize>::new()));
    let (sink, host) = (Arc::clone(&heard), Arc::clone(&fake));
    let id = m.shared().signals().on_listen_changed(Arc::new(move || {
        let told = *lock(&host.changes) as usize + lock(&host.infos).len();
        lock(&sink).push(told);
    }));
    assert!(m.listen_once(false, Some(7)));
    let first = lock(&heard).clone();
    assert!(!first.is_empty(), "Listen and the opening port were heard");
    for (n, told) in first.iter().enumerate() {
        assert!(*told > n, "call {n}: the host was told before the listener");
    }
    m.shared().signals().remove(id);
    let before = lock(&heard).len();
    m.cancel_listen(Some(7));
    assert_eq!(
        lock(&heard).len(),
        before,
        "a removed listener hears nothing"
    );
}

#[test]
fn listen_captures_the_next_message_and_closes_the_port() {
    let fake = fake_with_port0();
    let (m, tr) = manager("listen", &fake);
    // QML-TYPES: the `learned` signal (the OSC models') says the message and the owner.
    type Learned = Arc<Mutex<Vec<(String, Option<u64>)>>>;
    let learned: Learned = Arc::default();
    let id = m.shared().signals().on_learned({
        let learned = Arc::clone(&learned);
        Arc::new(move |address: &str, _args: &[Value], owner: Option<u64>| {
            lock(&learned).push((address.to_owned(), owner));
        })
    });
    assert!(m.listen_once(false, Some(7)));
    assert!(m.is_listening());
    assert!(m.listens_for(7));
    assert!(!m.listens_for(8));
    m.cancel_listen(Some(8));
    assert!(m.is_listening(), "another window's Cancel is ignored");
    send(
        m.bound_addr().expect("open"),
        "/learn",
        vec![Value::Float(0.5)],
    );
    assert!(wait_handled(&m, 1));
    assert_eq!(lock(&fake.learned).clone(), vec!["/learn".to_owned()]);
    assert_eq!(
        lock(&learned).clone(),
        vec![("/learn".to_owned(), Some(7))],
        "the signal hears the message with the owner that started the Listen"
    );
    m.shared().signals().remove(id);
    assert!(!m.is_listening());
    assert!(!m.is_open(), "a single Listen ends and the port closes");
    let setup = details(&tr, "Setup and files");
    assert!(setup.contains(&"Listen started (one message)".to_owned()));
    assert!(setup.contains(&"Listen captured /learn ,f 0.5".to_owned()));
    assert!(setup
        .iter()
        .any(|d| d.starts_with("Listen Cancel from another window ignored")));
}

#[test]
fn bulk_listen_keeps_capturing_until_cancelled() {
    let fake = fake_with_port0();
    let (m, tr) = manager("bulk", &fake);
    assert!(m.listen_bulk(None));
    let addr = m.bound_addr().expect("open");
    send(addr, "/one", vec![]);
    assert!(wait_handled(&m, 1));
    send(addr, "/two", vec![]);
    assert!(wait_handled(&m, 2));
    assert_eq!(lock(&fake.learned).len(), 2);
    assert!(m.is_listening());
    m.cancel_listen(None);
    assert!(!m.is_open());
    let setup = details(&tr, "Setup and files");
    assert!(setup.contains(&"Listen started (Bulk capture)".to_owned()));
    assert!(setup.contains(&"Listen captured /one (no values) (Bulk capture)".to_owned()));
    assert!(setup.contains(&"Listen cancelled".to_owned()));
}

#[test]
fn every_packet_reaches_incoming_once_with_address_data_and_peer() {
    // `OscRuntime().incoming` (osc.py:1180): all packets, matched or not, Listen or not.
    let fake = fake_with_port0();
    let (m, _tr) = manager("incoming", &fake);
    assert!(m.listen_bulk(None));
    let addr = m.bound_addr().expect("open");
    send(addr, "/one", vec![Value::Float(0.5)]);
    assert!(wait_handled(&m, 1));
    send(addr, "/two", vec![]);
    assert!(wait_handled(&m, 2));
    let got = lock(&fake.incoming).clone();
    assert_eq!(got.len(), 2, "once per packet");
    assert_eq!(
        (got[0].0.as_str(), got[0].1.clone()),
        ("/one", vec![Value::Float(0.5)])
    );
    assert_eq!(got[1].0, "/two");
    assert!(got[1].1.is_empty());
    assert!(got[0].2.ip().is_loopback(), "the sender's address");
    m.cancel_listen(None);
}

#[test]
fn listen_with_osc_off_shows_where_to_turn_it_on() {
    let fake = fake_with_port0();
    lock(&fake.settings).enabled = false;
    let (m, _tr) = manager("listenoff", &fake);
    assert!(!m.listen_once(false, None));
    let errors = lock(&fake.errors).clone();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].0, "The program couldn't start the OSC listener.");
    assert!(errors[0]
        .1
        .starts_with("Turn OSC on and check its host and port"));
}

#[test]
fn a_port_already_bound_is_reported_with_its_reason() {
    let taken = UdpSocket::bind("127.0.0.1:0").expect("socket");
    let port = taken.local_addr().expect("addr").port();
    let fake = fake_with_port0();
    lock(&fake.settings).port = port;
    let (m, tr) = manager("inuse", &fake);
    m.open_always();
    assert!(!m.is_open());
    let info = m.listen_info();
    assert_eq!(info.state, ListenState::Failed);
    assert_eq!(info.reason, format!("port {port} is in use"));
    let errors = lock(&fake.errors).clone();
    assert_eq!(
        errors[0].0,
        format!("The program couldn't use 127.0.0.1:{port} for OSC.")
    );
    assert!(errors[0].1.contains(&format!("Port {port} is in use")));
    assert!(details(&tr, "Receive")
        .iter()
        .any(|d| d.starts_with(&format!(
            "The program couldn't use 127.0.0.1:{port} for OSC."
        )) && d.ends_with("(always listening)")));
}

#[test]
fn sync_bind_rebinds_when_the_settings_change() {
    let taken = UdpSocket::bind("127.0.0.1:0").expect("socket");
    let port = taken.local_addr().expect("addr").port();
    let fake = fake_with_port0();
    let (m, _tr) = manager("sync", &fake);
    m.open_always();
    assert!(m.is_open());
    lock(&fake.settings).port = port;
    m.sync_bind();
    assert!(!m.is_open(), "the new port is taken");
    assert_eq!(m.listen_info().state, ListenState::Failed);
    lock(&fake.settings).port = 0;
    m.sync_bind();
    assert!(m.is_open());
}

#[test]
fn pad_args_adds_a_value_to_an_empty_message() {
    let fake = fake_with_port0();
    lock(&fake.settings).pad_args = true;
    *lock(&fake.uses_osc) = true;
    lock(&fake.rows).push(("/a".to_owned(), row("u1", "OSC Button 1")));
    let (m, tr) = manager("pad", &fake);
    m.start();
    send(m.bound_addr().expect("open"), "/a", vec![]);
    assert!(wait_handled(&m, 1));
    assert_eq!(lock(&fake.applied)[0].1, vec![Value::Double(1.0)]);
    assert!(details(&tr, "Inputs").contains(&"/a: no values; Pad arguments adds 1.0".to_owned()));
    m.stop();
}
