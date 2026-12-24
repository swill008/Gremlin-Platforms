// SPDX-License-Identifier: GPL-3.0-only

//! OSC Feedback against the old program's OSC Feedback and `clean_feedback`: the
//! rows, the values, and the running feedback on a real input thread driven by the fake
//! clock (the poll, the rate limit, resends, the sync address, Stop's races).

use std::sync::atomic::{AtomicBool, Ordering};

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::event::{Event, HatDirection};
use gremlin_core::input_thread::InputThread;
use gremlin_core::osc::Value;
use gremlin_core::trace;
use gremlin_os_win::osc_manager::OscManager;
use gremlin_os_win::osc_net::Received;
use serde_json::json;

use gremlin_core::wiring::LogicalDevice;

use super::*;

/// The bound on a test's wait for the input thread (a sync point, not a timing): generous, so
/// a heavily loaded PC that starves the thread for a few seconds doesn't fail the test.
const WAIT: Duration = Duration::from_secs(30);

// ---- Fakes ----

#[derive(Default)]
struct Fake {
    mode: Mutex<String>,
    vjoy: Mutex<HashMap<(u32, u32), InputValue>>,
    logical: Mutex<HashMap<String, InputValue>>,
    actions: Mutex<HashMap<String, bool>>,
    /// None: no Run; Some(paused).
    paused: Mutex<Option<bool>>,
}

impl FeedbackSources for Fake {
    fn mode(&self) -> String {
        lock(&self.mode).clone()
    }
    fn vjoy(&self, device: u32, input_type: InputType, input: u32) -> InputValue {
        lock(&self.vjoy).get(&(device, input)).copied().unwrap_or(
            if input_type == InputType::JoystickAxis {
                InputValue::Axis(0.0)
            } else {
                InputValue::Button(false)
            },
        )
    }
    fn logical(&self, key: &str) -> Option<InputValue> {
        lock(&self.logical).get(key).copied()
    }
    fn osc_input(&self, _key: &str) -> Option<(String, InputValue)> {
        None
    }
    fn action_state(&self, action: &str) -> Option<bool> {
        lock(&self.actions).get(action).copied()
    }
    fn paused(&self) -> Option<bool> {
        *lock(&self.paused)
    }
}

/// The Run's OSC output: records what went; refuses while `on` is false.
#[derive(Clone, Default)]
struct Sent {
    on: Arc<AtomicBool>,
    sent: Arc<Mutex<Vec<OscRequest>>>,
}

impl OscSender for Sent {
    fn send(&mut self, request: OscRequest) -> bool {
        if !self.on.load(Ordering::SeqCst) {
            return false;
        }
        lock(&self.sent).push(request);
        true
    }
    fn refusal(&self) -> Option<String> {
        (!self.on.load(Ordering::SeqCst)).then(|| "OSC output is Off".to_owned())
    }
}

impl Sent {
    /// (address, values as text) sent since the last call.
    fn take(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *lock(&self.sent))
            .into_iter()
            .map(|r| {
                let values: Vec<String> = r
                    .args
                    .iter()
                    .map(|a| match &a.value {
                        OscValue::Text(t) => format!("{t:?}"),
                        OscValue::Number(n) => format!("{n}"),
                    })
                    .collect();
                (r.address, values.join(" "))
            })
            .collect()
    }
}

struct Rig {
    feedback: Arc<OscFeedback>,
    fake: Arc<Fake>,
    sent: Sent,
    doc: Arc<Mutex<Json>>,
    /// Some(error): the file reader fails with it.
    fail: Arc<Mutex<Option<String>>>,
    clock: VirtualClock,
    input: InputThread<Event>,
}

impl Rig {
    fn new(doc: Json) -> Self {
        let clock = VirtualClock::starting_now();
        let input = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
        input.start().unwrap();
        let fake = Arc::new(Fake::default());
        *lock(&fake.mode) = "Default".to_owned();
        *lock(&fake.paused) = Some(false);
        let sent = Sent::default();
        sent.on.store(true, Ordering::SeqCst);
        let doc = Arc::new(Mutex::new(doc));
        let fail: Arc<Mutex<Option<String>>> = Arc::default();
        let (reader, failing) = (Arc::clone(&doc), Arc::clone(&fail));
        let poster = input.clone();
        let feedback = OscFeedback::new(
            Arc::new(move || {
                let failed = lock(&failing).clone();
                match failed {
                    Some(error) => Err(error),
                    None => Ok(Some(lock(&reader).clone())),
                }
            }),
            fake.clone(),
            Arc::new(input.clone()),
            Arc::new(move |job| {
                let _ = poster.call(job);
            }),
            Box::new(sent.clone()),
            trace::global().clone(),
        );
        Self {
            feedback,
            fake,
            sent,
            doc,
            fail,
            clock,
            input,
        }
    }

    /// On the input thread, as the engine calls it.
    fn on_input(&self, f: impl FnOnce(&OscFeedback) + Send + 'static) {
        let feedback = Arc::clone(&self.feedback);
        self.input.call_wait(move || f(&feedback), WAIT).unwrap();
    }

    fn start(&self, path: &str) {
        let path = path.to_owned();
        self.on_input(move |f| f.start(Some(&path)));
    }

    fn stop(&self) {
        self.on_input(OscFeedback::stop);
    }

    fn step(&self, ms: u64) {
        self.clock.step(Duration::from_millis(ms));
        self.input.call_wait(|| (), WAIT).unwrap();
    }

    /// OSC's file changed; the queued reload has run on the input thread.
    fn changed(&self) {
        self.feedback.file_changed();
        self.input.call_wait(|| (), WAIT).unwrap();
    }

    fn set_server(&self, key: &str, value: Json) {
        let mut doc = lock(&self.doc);
        doc["server"][key] = value;
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.feedback.stop();
        let _ = self.input.stop(Duration::from_secs(2));
    }
}

/// Holds the input thread inside a call until `release`, so work queued meanwhile runs only
/// after what the test does next. Waits on events, not on time: the call has started before
/// `on` returns, and `release` checks that the gate (not the bound) ended the hold.
struct Hold {
    input: InputThread<Event>,
    gate: Arc<gremlin_core::sync::Event>,
    by_gate: Arc<AtomicBool>,
}

impl Hold {
    fn on(input: &InputThread<Event>) -> Self {
        let entered = Arc::new(gremlin_core::sync::Event::new());
        let gate = Arc::new(gremlin_core::sync::Event::new());
        let by_gate = Arc::new(AtomicBool::new(false));
        let (inside, held, flag) = (
            Arc::clone(&entered),
            Arc::clone(&gate),
            Arc::clone(&by_gate),
        );
        input
            .call(move || {
                inside.set();
                flag.store(held.wait_timeout(WAIT), Ordering::SeqCst);
            })
            .unwrap();
        assert!(entered.wait_timeout(WAIT), "the input thread took the hold");
        Self {
            input: input.clone(),
            gate,
            by_gate,
        }
    }

    /// Lets the thread go and waits until everything queued during the hold has run.
    fn release(self) {
        self.gate.set();
        self.input.call_wait(|| (), WAIT).unwrap();
        assert!(
            self.by_gate.load(Ordering::SeqCst),
            "the hold lasted until released"
        );
    }
}

fn rows(rows: Json) -> Json {
    json!({"server": {}, "feedback": rows})
}

fn one_button() -> Json {
    rows(
        json!([{"id": "b", "source": {"kind": "vjoy_button", "device": 1, "input": 3},
                 "address": "/btn", "type": "int"}]),
    )
}

// ---- Rows (clean_feedback) ----

#[test]
fn rows_are_cleaned_as_python_cleans_them() {
    let loaded = FeedbackRow::load(Some(&rows(json!([
        "not a row",
        {"id": "a", "source": {"kind": "bogus", "device": 2, "input": ""}, "address": " /x ",
         "type": " INT ", "min": "1,5", "max": null, "target": "", "enabled": "off",
         "off_value": true, "on_value": "  #2a7a46 "},
        {"id": "a", "source": {"kind": "action_state", "action": " {ABC} "},
         "type": "colour", "on_value": 3}
    ]))));
    assert_eq!(loaded.len(), 2, "a non-object entry is skipped");
    let a = &loaded[0];
    assert_eq!(a.id, "a");
    assert!(!a.enabled);
    assert_eq!(a.source.kind, "mode", "an unknown kind is the mode");
    assert_eq!(a.source.device.as_deref(), Some("2"));
    assert_eq!(a.source.input, None, "an empty part is None");
    assert_eq!(a.address, "/x");
    assert_eq!(a.kind, "int");
    assert_eq!(
        (a.min, a.max),
        (15.0, 1.0),
        "commas dropped; a bad max is 1.0"
    );
    assert_eq!(a.target, "reply");
    assert_eq!(a.off_value, None, "a bool is not an off value");
    assert_eq!(a.on_value, Some(Fixed::Text("#2a7a46".into())));
    let b = &loaded[1];
    assert_ne!(b.id, "a", "a repeated id gets a new one");
    assert_eq!(b.kind, "auto");
    assert_eq!(b.source.action.as_deref(), Some("{ABC}"));
    assert_eq!(b.on_value, Some(Fixed::Number(3.0)));
}

#[test]
fn feedback_settings_are_read_with_defaults() {
    let s = OscServerSettings::default();
    assert!(s.feedback_enabled && s.resend_run && s.resend_mode && s.resend_profile);
    assert_eq!(
        (s.sync_address.as_str(), s.feedback_rate),
        ("/gremlin/sync", 50)
    );
    let file = gremlin_core::stores::ModuleFile {
        doc: json!({"server": {"sync_address": "nope", "feedback_rate": "0", "resend_mode": "no"}})
            .as_object()
            .unwrap()
            .clone(),
    };
    let s = OscServerSettings::from_module(&file);
    assert_eq!(
        s.sync_address, "/gremlin/sync",
        "an address must start with /"
    );
    assert_eq!(s.feedback_rate, 50, "a rate under 1 is the default");
    assert!(!s.resend_mode);
    let file = gremlin_core::stores::ModuleFile {
        doc: json!({"server": {"feedback_rate": 2.9}})
            .as_object()
            .unwrap()
            .clone(),
    };
    assert_eq!(OscServerSettings::from_module(&file).feedback_rate, 2);
}

// ---- Values ----

fn row(value: Json) -> FeedbackRow {
    FeedbackRow::load(Some(&rows(json!([value])))).remove(0)
}

fn value(row: &FeedbackRow, fake: &Fake) -> Option<Vec<Val>> {
    value_of(row, fake, &mut |_, _| {})
}

#[test]
fn values_follow_python_value_of() {
    let fake = Fake::default();
    *lock(&fake.mode) = "Flight".into();
    let mode = row(json!({"address": "/m"}));
    assert_eq!(value(&mode, &fake), Some(vec![Val::Text("Flight".into())]));
    assert_eq!(
        send_types(&mode, &[Val::Text("x".into())]),
        Some(vec![OscType::Text])
    );

    // An axis is -1..1 scaled into Min..Max; int rounds half to even.
    let axis = row(
        json!({"source": {"kind": "vjoy_axis", "device": 1, "input": 2},
                           "address": "/a", "min": 0, "max": 5, "type": "int"}),
    );
    lock(&fake.vjoy).insert((1, 2), InputValue::Axis(0.0));
    assert_eq!(
        value(&axis, &fake),
        Some(vec![Val::Int(2)]),
        "2.5 rounds to 2"
    );
    lock(&fake.vjoy).insert((1, 2), InputValue::Axis(7.0));
    assert_eq!(value(&axis, &fake), Some(vec![Val::Int(5)]), "clamped to 1");

    // A button: Max on, Min off, auto sends a float with the sender's type.
    let button = row(
        json!({"source": {"kind": "vjoy_button", "device": 1, "input": 9},
                             "address": "/b", "min": 0, "max": 1}),
    );
    assert_eq!(value(&button, &fake), Some(vec![Val::Float(0.0)]));
    assert_eq!(send_types(&button, &[Val::Float(0.0)]), None);
    let bad = row(
        json!({"source": {"kind": "vjoy_button", "device": "x", "input": 9},
                          "address": "/b"}),
    );
    assert_eq!(
        value(&bad, &fake),
        None,
        "a device that isn't a number has no value"
    );

    // A colour on/off value to a colour address: three ints.
    let colour = row(json!({"source": {"kind": "action_state", "action": "t"},
                             "address": "/location/1/0/0/style/bgcolor",
                             "off_value": "#333333", "on_value": "42 122 70"}));
    assert_eq!(
        value(&colour, &fake),
        None,
        "an action not in the profile sends nothing"
    );
    lock(&fake.actions).insert("t".into(), true);
    let mut heard = Vec::new();
    let got = value_of(&colour, &fake, &mut |text, rgb| {
        heard.push((text.to_owned(), rgb))
    });
    assert_eq!(got, Some(vec![Val::Int(42), Val::Int(122), Val::Int(70)]));
    assert_eq!(heard, vec![("42 122 70".to_owned(), [42, 122, 70])]);
    assert_eq!(
        send_types(&colour, &got.unwrap()),
        Some(vec![OscType::Int; 3])
    );
    lock(&fake.actions).insert("t".into(), false);
    assert_eq!(value(&colour, &fake), Some(vec![Val::Int(0x33); 3]));
    // To another address a colour is text.
    let text = row(json!({"source": {"kind": "action_state", "action": "t"},
                           "address": "/label", "off_value": "#333333"}));
    assert_eq!(value(&text, &fake), Some(vec![Val::Text("#333333".into())]));

    // A hat: its direction's name. Running / Paused: on while running.
    lock(&fake.logical).insert("hat".into(), InputValue::Hat(HatDirection::NorthEast));
    let hat = row(json!({"source": {"kind": "logical", "input": "hat"}, "address": "/h"}));
    assert_eq!(
        value(&hat, &fake),
        Some(vec![Val::Text("NorthEast".into())])
    );
    let paused = row(json!({"source": {"kind": "paused"}, "address": "/p", "type": "bool"}));
    assert_eq!(value(&paused, &fake), None, "no Run: nothing");
    *lock(&fake.paused) = Some(false);
    assert_eq!(value(&paused, &fake), Some(vec![Val::Bool(true)]));
    *lock(&fake.paused) = Some(true);
    assert_eq!(value(&paused, &fake), Some(vec![Val::Bool(false)]));
    // Text: `f"{number:g}"`.
    let t = row(
        json!({"source": {"kind": "vjoy_axis", "device": 1, "input": 2},
                        "address": "/t", "min": 0, "max": 100, "type": "text"}),
    );
    lock(&fake.vjoy).insert((1, 2), InputValue::Axis(-0.5));
    assert_eq!(value(&t, &fake), Some(vec![Val::Text("25".into())]));
}

#[test]
fn values_text_is_pythons() {
    assert_eq!(
        values_text(&[
            Val::Text("a".into()),
            Val::Float(1.0),
            Val::Int(2),
            Val::Bool(true)
        ]),
        "'a' 1.0 2 True"
    );
    assert_eq!(Val::Int(1), Val::Float(1.0), "Python's 1 == 1.0");
    assert_ne!(Val::Text("1".into()), Val::Int(1));
}

// ---- Running ----

#[test]
fn run_start_resends_then_only_changes_send_from_the_poll() {
    let rig = Rig::new(one_button());
    rig.start("a.xml");
    assert_eq!(
        rig.sent.take(),
        vec![("/btn".into(), "0".into())],
        "run start"
    );
    rig.step(30);
    assert!(rig.sent.take().is_empty(), "unchanged: not sent");
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(true));
    rig.step(10);
    assert_eq!(rig.sent.take(), vec![("/btn".into(), "1".into())]);
    rig.stop();
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(false));
    rig.step(50);
    assert!(rig.sent.take().is_empty(), "nothing after Stop");
}

#[test]
fn the_rate_limit_holds_a_change_back_and_sends_the_latest() {
    let rig = Rig::new(rows(
        json!([{"id": "a", "source": {"kind": "vjoy_axis", "device": 1,
        "input": 1}, "address": "/ax", "min": 0, "max": 100}]),
    ));
    rig.set_server("feedback_rate", json!(10)); // 100 ms between sends per address
    rig.start("a.xml");
    assert_eq!(rig.sent.take().len(), 1, "run start");
    lock(&rig.fake.vjoy).insert((1, 1), InputValue::Axis(0.0));
    rig.step(10);
    lock(&rig.fake.vjoy).insert((1, 1), InputValue::Axis(1.0));
    rig.step(10);
    assert!(rig.sent.take().is_empty(), "held back within 100 ms");
    rig.step(80);
    assert_eq!(
        rig.sent.take(),
        vec![("/ax".into(), "100".into())],
        "only the latest value went, once the gap was over"
    );
}

#[test]
fn a_refused_row_is_sent_again_when_sending_works() {
    let rig = Rig::new(one_button());
    rig.sent.on.store(false, Ordering::SeqCst);
    rig.start("a.xml");
    rig.step(10);
    assert!(rig.sent.take().is_empty());
    rig.sent.on.store(true, Ordering::SeqCst);
    rig.step(10);
    assert_eq!(
        rig.sent.take(),
        vec![("/btn".into(), "0".into())],
        "no stale controller"
    );
}

#[test]
fn resend_switches_follow_python() {
    let rig = Rig::new(one_button());
    rig.set_server("resend_run", json!(false));
    rig.set_server("resend_mode", json!(false));
    rig.start("a.xml");
    assert!(
        rig.sent.take().is_empty(),
        "Resend at Run start is Off: seeded only"
    );
    rig.step(20);
    assert!(rig.sent.take().is_empty(), "the seed is the last value");
    rig.on_input(OscFeedback::mode_changed);
    assert!(rig.sent.take().is_empty(), "Resend on mode change is Off");
    rig.set_server("resend_mode", json!(true));
    rig.on_input(OscFeedback::reload);
    rig.on_input(OscFeedback::mode_changed);
    assert_eq!(rig.sent.take().len(), 1, "mode change resend");
    rig.stop();
    // Another profile: the profile-switch resend, even with Run start's off.
    rig.start("b.xml");
    assert_eq!(rig.sent.take().len(), 1, "profile switch");
    rig.stop();
    rig.set_server("resend_profile", json!(false));
    rig.start("c.xml");
    assert!(rig.sent.take().is_empty());
}

#[test]
fn feedback_off_sends_nothing_and_polls_nothing() {
    let rig = Rig::new(one_button());
    rig.set_server("feedback_enabled", json!(false));
    rig.start("a.xml");
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(true));
    rig.step(30);
    assert!(rig.sent.take().is_empty());
    assert!(
        lock(&rig.feedback.state).timer.is_none(),
        "no timer without active rows"
    );
}

#[test]
fn the_sync_address_is_consumed_and_resends_on_the_input_thread() {
    let rig = Rig::new(one_button());
    let peer: SocketAddr = "10.0.0.2:9000".parse().unwrap();
    assert!(!rig.feedback.handle_incoming("/other", Some(peer)));
    assert!(
        rig.feedback.handle_incoming("/GREMLIN/Sync", Some(peer)),
        "consumed with no Run too, any case"
    );
    rig.step(0);
    assert!(rig.sent.take().is_empty(), "no Run: no resend");
    rig.start("a.xml");
    rig.sent.take();
    assert!(rig.feedback.handle_incoming("/gremlin/sync", Some(peer)));
    rig.step(0);
    assert_eq!(rig.sent.take().len(), 1, "every row again");
    rig.set_server("sync_enabled", json!(false));
    rig.on_input(OscFeedback::reload);
    assert!(!rig.feedback.handle_incoming("/gremlin/sync", Some(peer)));
}

/// A sync posted before Stop that reaches the input thread after it sends nothing.
#[test]
fn a_sync_that_arrives_after_stop_sends_nothing() {
    let rig = Rig::new(one_button());
    rig.start("a.xml");
    rig.sent.take();
    // Hold the input thread so the posted sync waits in its queue while Stop runs.
    let held = Hold::on(&rig.input);
    assert!(rig.feedback.handle_incoming("/gremlin/sync", None));
    rig.feedback.stop();
    held.release();
    assert!(
        rig.sent.take().is_empty(),
        "stopped on the way: nothing sent"
    );
}

/// Stop from another thread while the poll runs: once `stop` returns nothing more is sent,
/// and a restart doesn't leave the old Run's tick chain polling beside the new one.
#[test]
fn stop_racing_the_poll_ends_every_send_and_restart_keeps_one_chain() {
    let rig = Rig::new(one_button());
    for round in 0..20_u32 {
        rig.start("a.xml");
        let flip = Arc::new(AtomicBool::new(true));
        let stepping = {
            let (clock, fake, flip) = (rig.clock.clone(), Arc::clone(&rig.fake), Arc::clone(&flip));
            std::thread::spawn(move || {
                for i in 0..10 {
                    lock(&fake.vjoy).insert((1, 3), InputValue::Button(i % 2 == 0));
                    clock.step(Duration::from_millis(10));
                    if !flip.load(Ordering::SeqCst) {
                        break;
                    }
                }
            })
        };
        std::thread::yield_now();
        rig.feedback.stop();
        let after_stop = lock(&rig.sent.sent).len();
        flip.store(false, Ordering::SeqCst);
        stepping.join().unwrap();
        rig.step(50);
        assert_eq!(
            lock(&rig.sent.sent).len(),
            after_stop,
            "round {round}: a send after Stop returned"
        );
        assert!(lock(&rig.feedback.state).timer.is_none());
        rig.sent.take();
    }
    // One chain after restarts: 5 ticks in 50 ms, each a change, at rate 1000/s.
    rig.set_server("feedback_rate", json!(1000));
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(false));
    rig.start("a.xml");
    rig.sent.take();
    let mut ticks = 0;
    for i in 0..5 {
        lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(i % 2 == 0));
        rig.step(10);
        ticks += rig.sent.take().len();
    }
    assert_eq!(ticks, 5, "one send per tick: a single poll chain");
}

// ---- Through the OSC manager ----

#[test]
fn the_manager_hands_the_sync_to_feedback_and_notes_the_traffic() {
    let clock = VirtualClock::starting_now();
    let input: InputThread<Event> = InputThread::new(Arc::new(clock.clone()) as Arc<dyn Clock>);
    input.start().unwrap();
    let file = json!({"inputs": [{"uid": "fire", "type": "button", "label": "/fire"}],
                      "feedback": [{"id": "e", "source": {"kind": "osc_input", "input": "fire"},
                                    "address": "/echo", "type": "int"}]});
    let doc = file.clone();
    let host = AppOscHost::new(
        Arc::new(move || Some(doc.clone())),
        Arc::new(|| "Default".to_owned()),
        Arc::new(input.clone()),
        trace::global().clone(),
    );
    host.set_sink(Arc::new(|_| {}));
    let sent = Sent::default();
    sent.on.store(true, Ordering::SeqCst);
    let doc = file.clone();
    let poster = input.clone();
    let feedback = OscFeedback::new(
        Arc::new(move || Ok(Some(doc.clone()))),
        Arc::new(AppFeedbackSources {
            run: Arc::new(|| ("Default".to_owned(), Some(false))),
            vjoy: Arc::new(gremlin_core::output::Recorder::new()),
            logical: Arc::new(|_| None),
            osc: Arc::downgrade(&host),
        }),
        Arc::new(input.clone()),
        Arc::new(move |job| {
            let _ = poster.call(job);
        }),
        Box::new(sent.clone()),
        trace::global().clone(),
    );
    host.set_feedback(&feedback);
    let manager = OscManager::new(host.clone(), trace::global().clone(), true);
    let message = |address: &str, args: Vec<Value>| Received {
        address: address.to_owned(),
        args,
        peer: "127.0.0.1:9000".parse().unwrap(),
        time: 0.0,
    };
    host.run_started();
    manager.start();
    let f = Arc::clone(&feedback);
    input
        .call_wait(move || f.start(Some("p.xml")), WAIT)
        .unwrap();
    assert_eq!(
        sent.take(),
        vec![("/echo".into(), "0".into())],
        "echo of OSC Button 1"
    );
    manager.dispatch(&message("/fire", vec![Value::Int(1)]));
    // 20 ms after the start's resend: the rate limit (50/s) lets it go.
    clock.step(Duration::from_millis(20));
    input.call_wait(|| (), WAIT).unwrap();
    assert_eq!(
        sent.take(),
        vec![("/echo".into(), "1".into())],
        "the input's own value"
    );
    manager.dispatch(&message("/gremlin/sync", vec![]));
    input.call_wait(|| (), WAIT).unwrap();
    assert_eq!(sent.take().len(), 1, "sync: every row again");
    let traffic = manager.shared().traffic().recent();
    let notes: Vec<(&str, Vec<String>)> = traffic
        .iter()
        .map(|e| (e.address.as_str(), e.matched.clone()))
        .collect();
    assert_eq!(
        notes,
        vec![
            ("/fire", vec!["OSC Button 1".to_owned()]),
            ("/gremlin/sync", vec!["Sync".to_owned()]),
        ]
    );
    assert_eq!(traffic[0].peer, "127.0.0.1:9000");
    feedback.stop();
    manager.stop();
    let _ = input.stop(Duration::from_secs(2));
}

// ---- Edits mid-Run (S155), unreadable files, labels, one poll timer ----

/// S155: an edit while the profile runs takes effect at once: OSC's file changed
/// (`oscFeedbackChanged` etc. -> `reload` on the feedback's thread) reads the rows and the
/// settings again; the sync address follows the file at once, Run or not (invalidate).
#[test]
fn an_edit_mid_run_is_read_again_when_the_file_changes() {
    let rig = Rig::new(one_button());
    rig.start("a.xml");
    assert_eq!(rig.sent.take(), vec![("/btn".into(), "0".into())]);
    // The row moves to another address and a second row is added.
    *lock(&rig.doc) = rows(json!([
        {"id": "b", "source": {"kind": "vjoy_button", "device": 1, "input": 3},
         "address": "/moved", "type": "int"},
        {"id": "m", "source": {"kind": "mode"}, "address": "/mode"}
    ]));
    rig.step(30);
    assert!(
        rig.sent.take().is_empty(),
        "not read again until the file is said to have changed"
    );
    rig.changed();
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(true));
    rig.step(10);
    let mut sent = rig.sent.take();
    sent.sort();
    assert_eq!(
        sent,
        vec![
            ("/mode".into(), "\"Default\"".into()),
            ("/moved".into(), "1".into()),
        ],
        "the new rows poll at once"
    );
    // Feedback turned Off mid-Run: the poll stops.
    rig.set_server("feedback_enabled", json!(false));
    rig.changed();
    assert!(lock(&rig.feedback.state).timer.is_none(), "no active rows");
    lock(&rig.fake.vjoy).insert((1, 3), InputValue::Button(false));
    rig.step(30);
    assert!(rig.sent.take().is_empty());
    rig.stop();
    // No Run: the sync address follows the file at once.
    rig.set_server("sync_address", json!("/resync"));
    assert!(!rig.feedback.handle_incoming("/resync", None));
    rig.feedback.file_changed();
    assert!(rig.feedback.handle_incoming("/resync", None));
    assert!(!rig.feedback.handle_incoming("/gremlin/sync", None));
}

/// A change that reaches the input thread after Stop reads nothing into the stopped Run.
#[test]
fn a_file_change_that_arrives_after_stop_starts_no_poll() {
    let rig = Rig::new(one_button());
    rig.start("a.xml");
    rig.sent.take();
    // Hold the input thread so the queued reload runs only after Stop has returned.
    let held = Hold::on(&rig.input);
    rig.feedback.file_changed();
    rig.feedback.stop();
    held.release();
    assert!(lock(&rig.feedback.state).timer.is_none());
    rig.step(50);
    assert!(rig.sent.take().is_empty());
}

/// read server / read rows: a reader that fails gives the defaults and no rows, each
/// said once in the log at ERROR (`trace.log_limited`).
#[test]
fn a_reader_that_fails_is_logged_and_gives_defaults() {
    let rig = Rig::new(one_button());
    *lock(&rig.fail) = Some("OSError('fb-read-boom')".to_owned());
    rig.start("a.xml");
    assert!(rig.sent.take().is_empty(), "no rows");
    assert_eq!(
        *lock(&rig.feedback.logged),
        vec![
            "OSC feedback: settings could not be read: OSError('fb-read-boom')".to_owned(),
            "OSC feedback: rows could not be read: OSError('fb-read-boom')".to_owned(),
        ],
        "each said once, at ERROR"
    );
    // Readable again: the next change reads the rows.
    *lock(&rig.fail) = None;
    rig.changed();
    rig.step(10);
    assert_eq!(rig.sent.take(), vec![("/btn".into(), "0".into())]);
}

/// logical: a source names a Logical Device control by uid, else by its label (the
/// file's, else "Button 2" as `create` makes it).
#[test]
fn a_logical_device_source_is_found_by_uid_or_label() {
    use gremlin_core::wiring::LogicalControl;
    let control = |input_type, id, uid: &str| LogicalControl {
        input_type,
        id,
        uid: uid.to_owned(),
    };
    let logical = LogicalDevice::new(vec![
        control(InputType::JoystickButton, 1, "u1"),
        control(InputType::JoystickButton, 2, "u2"),
        control(InputType::JoystickAxis, 1, "u3"),
        control(InputType::JoystickButton, 3, "u4"),
    ])
    .with_labels(&[
        Some("Fire".to_owned()),
        None,
        Some(String::new()),
        Some("Fire".to_owned()),
    ]);
    logical.update(InputType::JoystickButton, 1, InputValue::Button(true));
    logical.update(InputType::JoystickAxis, 1, InputValue::Axis(0.5));
    let sources = AppFeedbackSources {
        run: Arc::new(|| ("Default".to_owned(), Some(false))),
        vjoy: Arc::new(gremlin_core::output::Recorder::new()),
        logical: Arc::new(move |key| logical.value_by_name(key)),
        osc: Weak::new(),
    };
    assert_eq!(sources.logical("u1"), Some(InputValue::Button(true)));
    assert_eq!(
        sources.logical("Fire"),
        Some(InputValue::Button(true)),
        "by label"
    );
    assert_eq!(sources.logical("Button 2"), Some(InputValue::Button(false)));
    assert_eq!(sources.logical("Axis 1"), Some(InputValue::Axis(0.5)));
    // A control whose label is taken is refused: no name finds it.
    assert_eq!(
        sources.logical("Button 3"),
        None,
        "a taken label names nothing"
    );
    assert_eq!(sources.logical("nothing"), None);
}

/// A clock that counts the timers made on it (the real clock underneath).
struct Counting {
    real: gremlin_core::clock::SystemClock,
    one_shot: std::sync::atomic::AtomicUsize,
    repeating: std::sync::atomic::AtomicUsize,
    /// The threads the timers' functions ran on.
    threads: Arc<Mutex<std::collections::HashSet<std::thread::ThreadId>>>,
}

impl Clock for Counting {
    fn now(&self) -> std::time::SystemTime {
        self.real.now()
    }
    fn monotonic(&self) -> Duration {
        self.real.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        self.real.sleep(duration);
    }
    fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        self.real.wait_timeout(event, duration)
    }
    fn call_after(
        &self,
        name: &str,
        delay: Duration,
        f: gremlin_core::clock::TimerFn,
    ) -> gremlin_core::threads::TimerHandle {
        self.one_shot.fetch_add(1, Ordering::SeqCst);
        let threads = Arc::clone(&self.threads);
        self.real.call_after(
            name,
            delay,
            Box::new(move || {
                lock(&threads).insert(std::thread::current().id());
                f();
            }),
        )
    }
    fn call_every(
        &self,
        name: &str,
        period: Duration,
        f: gremlin_core::clock::RepeatFn,
    ) -> gremlin_core::threads::TimerHandle {
        self.repeating.fetch_add(1, Ordering::SeqCst);
        let threads = Arc::clone(&self.threads);
        self.real.call_every(
            name,
            period,
            Arc::new(move || {
                lock(&threads).insert(std::thread::current().id());
                f();
            }),
        )
    }
}

/// On the real clock the poll is one timer for the whole Run (one timer), not a
/// new timer thread per 10 ms tick: many ticks, one timer, and no thread per tick.
#[test]
fn the_poll_is_one_timer_on_the_real_clock() {
    let clock = Arc::new(Counting {
        real: gremlin_core::clock::SystemClock,
        one_shot: std::sync::atomic::AtomicUsize::new(0),
        repeating: std::sync::atomic::AtomicUsize::new(0),
        threads: Arc::default(),
    });
    let input: InputThread<Event> = InputThread::new(Arc::clone(&clock) as Arc<dyn Clock>);
    input.start().unwrap();
    let fake = Arc::new(Fake::default());
    *lock(&fake.paused) = Some(false);
    let sent = Sent::default();
    sent.on.store(true, Ordering::SeqCst);
    let doc = rows(
        json!([{"id": "b", "source": {"kind": "vjoy_button", "device": 1,
        "input": 3}, "address": "/btn", "type": "int"}]),
    );
    let doc = json!({"server": {"feedback_rate": 0}, "feedback": doc["feedback"]});
    let poster = input.clone();
    let feedback = OscFeedback::new(
        Arc::new(move || Ok(Some(doc.clone()))),
        fake.clone(),
        Arc::new(input.clone()),
        Arc::new(move |job| {
            let _ = poster.call(job);
        }),
        Box::new(sent.clone()),
        trace::global().clone(),
    );
    let f = Arc::clone(&feedback);
    input
        .call_wait(move || f.start(Some("a.xml")), WAIT)
        .unwrap();
    sent.take();
    // 40 flips, each waited for: at least 40 ticks.
    for i in 0..40 {
        lock(&fake.vjoy).insert((1, 3), InputValue::Button(i % 2 == 0));
        let real = gremlin_core::clock::SystemClock;
        let began = real.monotonic();
        while lock(&sent.sent).is_empty() && real.monotonic() - began < WAIT {
            real.sleep(Duration::from_millis(1));
        }
        assert_eq!(sent.take().len(), 1, "tick {i} sent the change");
    }
    assert_eq!(
        lock(&clock.threads).len(),
        1,
        "every tick waited on the same thread: the thread count stays constant"
    );
    assert_eq!(
        clock.repeating.load(Ordering::SeqCst),
        1,
        "one repeating timer"
    );
    assert_eq!(
        clock.one_shot.load(Ordering::SeqCst),
        0,
        "no timer per tick"
    );
    feedback.stop();
    let _ = input.stop(Duration::from_secs(2));
}

/// G-OSC25 (user 2026-12-21, question 33c): a numeric row on the mode name is refused, not
/// sent as text, and the log says so (capped by the limiter). Fails on the old code: it sent "Default" as text.
#[test]
fn a_numeric_row_on_the_mode_name_is_refused_and_logged() {
    let rig = Rig::new(rows(json!([
        {"id": "m", "source": {"kind": "mode"}, "address": "/mode", "type": "int"},
        {"id": "t", "source": {"kind": "mode"}, "address": "/mode_text", "type": "text"}
    ])));
    rig.start("a.xml");
    assert_eq!(
        rig.sent.take(),
        vec![("/mode_text".into(), "\"Default\"".into())],
        "only the text row is sent"
    );
    rig.changed();
    rig.step(10);
    let logged = lock(&rig.feedback.logged).clone();
    assert!(
        !logged.is_empty() && logged.len() <= 10,
        "said, and capped by the log limiter: {logged:?}"
    );
    assert!(logged.iter().all(|l| l
        == "OSC feedback: row for /mode not sent: A mode name is text. Set Type to Auto or Text, or pick a different source."));
}

// ---- Rows that name several boxes (16 S311, S312; 09 S158) ----

fn copies_row(ids: Json) -> FeedbackRow {
    row(json!({"source": {"kind": "action_state", "actions": ids},
               "address": "/c", "off_value": 0, "on_value": 1}))
}

/// Fails on today's code: only `action` is read, so a row with `actions` has no box and sends
/// nothing.
#[test]
fn a_row_with_two_ids_is_on_when_either_is_on() {
    let fake = Fake::default();
    let r = copies_row(json!(["a", "b"]));
    assert_eq!(r.source.actions, ["a", "b"]);
    lock(&fake.actions).insert("a".into(), false);
    lock(&fake.actions).insert("b".into(), true);
    assert_eq!(value(&r, &fake), Some(vec![Val::Int(1)]), "b is on");
    lock(&fake.actions).insert("b".into(), false);
    assert_eq!(value(&r, &fake), Some(vec![Val::Int(0)]), "both off");
    lock(&fake.actions).insert("a".into(), true);
    assert_eq!(value(&r, &fake), Some(vec![Val::Int(1)]), "a is on");
}

/// Fails on today's code (no list is read).
#[test]
fn a_list_row_with_one_known_id_uses_it_and_with_none_sends_nothing() {
    let fake = Fake::default();
    let r = copies_row(json!(["a", "b"]));
    assert_eq!(value(&r, &fake), None, "no id in the profile: nothing");
    lock(&fake.actions).insert("b".into(), false);
    assert_eq!(
        value(&r, &fake),
        Some(vec![Val::Int(0)]),
        "one known id, off"
    );
    lock(&fake.actions).insert("b".into(), true);
    assert_eq!(
        value(&r, &fake),
        Some(vec![Val::Int(1)]),
        "one known id, on"
    );
}

/// Fails on today's code: `Source` has no `actions`.
#[test]
fn rows_are_loaded_keeping_the_list_form() {
    let list = copies_row(json!(["a", " b ", "a"]));
    assert_eq!(list.source.actions, ["a", "b"]);
    assert_eq!(
        list.source.action.as_deref(),
        Some("a"),
        "action is the first id"
    );
    let one = copies_row(json!(["z"]));
    assert_eq!(one.source.actions, ["z"], "a list of one is one box");
    assert_eq!(one.source.action.as_deref(), Some("z"));
    let plain = row(json!({"source": {"kind": "action_state", "action": "q"}}));
    assert_eq!(plain.source.actions, ["q"]);
}

/// Fails on today's code: the trace names a row by `action` only.
#[test]
fn the_trace_names_a_list_row_by_its_first_id_and_the_count() {
    let fake = Fake::default();
    let text = |r: &FeedbackRow| source_text(&r.source, &fake);
    assert_eq!(text(&copies_row(json!(["a", "b"]))), "action a (+1 copy)");
    assert_eq!(
        text(&copies_row(json!(["a", "b", "c"]))),
        "action a (+2 copies)"
    );
    assert_eq!(text(&copies_row(json!(["a"]))), "action a");
}
