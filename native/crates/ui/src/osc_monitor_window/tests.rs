// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: `testdata/golden.json` is what the old program OSC Monitor model, card line and
//! Add window text (copies kept in the old program) said for the same inputs, over fakes
//! (saved answers, kept by hand). The Qt models only add Qt's signals around these rules.

use super::*;
use serde_json::Value;
use std::sync::Mutex;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).unwrap()
}

fn entry_of(v: &Value) -> Entry {
    Entry::from_json(&v.to_string()).unwrap_or_else(|| panic!("entry {v}"))
}

#[test]
fn time_text_matches_python() {
    let g = golden();
    let cases = g["time_text"].as_array().unwrap();
    assert!(cases.len() >= 10);
    for case in cases {
        let got = time_text(
            case["stamp"].as_f64().unwrap(),
            case["offset"].as_i64().unwrap(),
        );
        assert_eq!(got, case["text"].as_str().unwrap(), "{case}");
    }
}

#[test]
fn rows_hover_and_add_settings_match_python() {
    let g = golden();
    let cases = g["entries"].as_array().unwrap();
    assert!(cases.len() >= 55, "{}", cases.len());
    for case in cases {
        let e = entry_of(&case["wire"]);
        for name in ROLES {
            let want = &case["roles"][name];
            let got = match Monitor::role(&e, name).unwrap() {
                Cell::Text(t) => Value::String(t),
                Cell::Bool(b) => Value::Bool(b),
            };
            assert_eq!(&got, want, "{name} of {}", case["wire"]);
        }
        assert_eq!(
            hover_text(&e),
            case["hover"].as_str().unwrap(),
            "{}",
            case["wire"]
        );
        assert_eq!(is_blocked(&e), case["blocked"].as_bool().unwrap());
        assert_eq!(peer_host(&e), case["peer_host"].as_str().unwrap());
        assert_eq!(add_settings(&e), case["add_settings"], "{}", case["wire"]);
    }
}

#[derive(Default)]
struct FakeMonitor {
    calls: Mutex<Vec<String>>,
    recent: Mutex<Vec<Entry>>,
}

impl MonitorBackend for FakeMonitor {
    fn recent(&self) -> Vec<Entry> {
        self.recent.lock().unwrap().clone()
    }
    fn listen(&self, on: bool) {
        self.calls
            .lock()
            .unwrap()
            .push(if on { "listen" } else { "unlisten" }.into());
    }
    fn hold_open(&self, _: &str) {
        self.calls.lock().unwrap().push("hold".into());
    }
    fn release_open(&self, _: &str) {
        self.calls.lock().unwrap().push("release".into());
    }
    fn paused_note(&self, address: &str) {
        self.calls.lock().unwrap().push(format!("paused:{address}"));
    }
    fn clear(&self) {
        self.calls.lock().unwrap().push("clear".into());
    }
    fn allow_sender(&self, host: &str) -> String {
        match host {
            "good" => String::new(),
            "oserr" => {
                "The file couldn't be written, so nothing was saved. Your changes are still open here.".into()
            }
            _ => "Not an address.".into(),
        }
    }
}

/// The Qt model's orchestration over the rules, with its signals written as the old program
/// model's event names.
struct Driver {
    st: Monitor,
    be: FakeMonitor,
    events: Vec<String>,
}

impl Driver {
    fn rebuild(&mut self) {
        self.events.push("reset".into());
        self.st.rebuild();
        self.events.push("count".into());
    }

    fn run(&mut self, op: &Value) -> Value {
        let mut ret = Value::Null;
        match op["op"].as_str().unwrap() {
            "activate" => {
                let on = op["on"].as_bool().unwrap();
                *self.be.recent.lock().unwrap() = op["recent"]
                    .as_array()
                    .map(|a| a.iter().map(entry_of).collect())
                    .unwrap_or_default();
                if self.st.set_active(on, || self.be.recent()) {
                    if on {
                        self.rebuild();
                        self.be.listen(true);
                        self.be.hold_open("t");
                    } else {
                        self.be.listen(false);
                        self.be.release_open("t");
                    }
                    self.events.push("active".into());
                }
            }
            // The listener is removed on release: an inactive model hears nothing.
            "note" if !self.st.active() => {}
            "note" => {
                let e = entry_of(&op["entry"]);
                let address = e.address.clone();
                match self.st.note(e) {
                    None => self.be.paused_note(&address),
                    Some(steps) => {
                        for step in steps {
                            let removing = step == Step::RemoveHead;
                            let row = self.st.apply(step);
                            self.events.push(if removing {
                                format!("remove {row} {row}")
                            } else {
                                format!("insert {row} {row}")
                            });
                        }
                        self.events.push("count".into());
                    }
                }
            }
            "filter" => {
                if self.st.set_filter(op["text"].as_str().unwrap()) {
                    self.rebuild();
                    self.events.push("filter".into());
                }
            }
            "show_out" => {
                if self.st.set_show_outgoing(op["on"].as_bool().unwrap()) {
                    self.rebuild();
                    self.events.push("showOut".into());
                }
            }
            "paused" => {
                if self.st.set_paused(op["on"].as_bool().unwrap()) {
                    self.events.push("paused".into());
                }
            }
            "clear" => {
                self.be.clear();
                self.st.forget_all();
                self.rebuild();
            }
            "add_settings" => ret = self.st.add_settings(op["row"].as_i64().unwrap() as i32),
            "allow" => ret = Value::String(self.be.allow_sender(op["host"].as_str().unwrap())),
            other => panic!("op {other}"),
        }
        ret
    }
}

#[test]
fn the_list_follows_the_python_model_step_by_step() {
    let g = golden();
    for scenario in g["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let mut d = Driver {
            st: Monitor::new("t".into()),
            be: FakeMonitor::default(),
            events: Vec::new(),
        };
        let ops = scenario["ops"].as_array().unwrap();
        let results = scenario["results"].as_array().unwrap();
        assert_eq!(ops.len(), results.len(), "{name}");
        for (i, (op, want)) in ops.iter().zip(results).enumerate() {
            d.events.clear();
            d.be.calls.lock().unwrap().clear();
            let ret = d.run(op);
            let at = format!("{name} step {i}: {op}");
            assert_eq!(json!(d.events), want["events"], "events, {at}");
            assert_eq!(
                json!(*d.be.calls.lock().unwrap()),
                want["calls"],
                "calls, {at}"
            );
            let rows: Vec<Value> = (0..d.st.row_count())
                .map(
                    |r| match d.st.data(r, role_id("address").unwrap()).unwrap() {
                        Cell::Text(t) => Value::String(t),
                        Cell::Bool(_) => unreachable!(),
                    },
                )
                .collect();
            assert_eq!(Value::Array(rows), want["rows"], "rows, {at}");
            assert_eq!(
                d.st.count() as i64,
                want["count"].as_i64().unwrap(),
                "count, {at}"
            );
            assert_eq!(ret, want["ret"], "return, {at}");
        }
    }
}

#[test]
fn role_ids_follow_the_order_and_unknown_roles_have_no_value() {
    assert_eq!(role_id("time"), Some(USER_ROLE + 1));
    assert_eq!(role_id("senderHost"), Some(USER_ROLE + 10));
    assert_eq!(role_id("nothing"), None);
    let mut m = Monitor::new("t".into());
    assert_eq!(m.data(0, USER_ROLE + 1), None);
    m.set_active(true, || {
        vec![Entry {
            seq: 1,
            time: 0.0,
            utc_offset: 0,
            outgoing: false,
            address: "/a".into(),
            args: vec![],
            peer: String::new(),
            matched: vec![],
        }]
    });
    m.rebuild();
    assert_eq!(m.data(0, USER_ROLE + 99), None);
    assert_eq!(m.data(0, USER_ROLE), None);
    assert_eq!(m.data(1, USER_ROLE + 1), None);
}

#[test]
fn the_card_line_matches_python() {
    let g = golden();
    for case in g["card"]["listen"].as_array().unwrap() {
        let info = ListenInfo::from_json(&case["info"].to_string());
        let (text, warn) = listen_text(&info);
        assert_eq!(text, case["text"].as_str().unwrap(), "{case}");
        assert_eq!(warn, case["warn"].as_bool().unwrap(), "{case}");
    }
    for case in g["card"]["messages"].as_array().unwrap() {
        let first = parse_first(case["first"].as_str().unwrap());
        let text = message_text(
            case["address"].as_str().unwrap(),
            first.as_ref(),
            case["sender"].as_str(),
        );
        assert_eq!(text, case["text"].as_str().unwrap(), "{case}");
    }
}

/// The old program's model, except one deliberate fix (S176): a message shown at once stops a throttle
/// timer still armed, where the old program left it to show a second line within 250 ms (see
/// `a_late_throttle_timer_never_shows_two_lines_within_250_ms`).
#[test]
fn the_card_timers_follow_the_python_model() {
    let g = golden();
    let mut fixed = 0;
    for scenario in g["card"]["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let mut st = CardStatus::new();
        let _ = st.on_listen(&ListenInfo::from_json(
            scenario["initial"].as_str().unwrap(),
        ));
        let (mut back, mut throttle, mut changes) = (false, 0u64, 0i64);
        let state = |st: &CardStatus, back: bool, throttle: u64, changes: i64| {
            json!({"text": st.text(), "warn": st.warn(), "back": back,
                   "throttle": throttle > 0, "throttle_ms": throttle, "changes": changes})
        };
        let mut got = vec![state(&st, back, throttle, changes)];
        let mut want = scenario["results"].as_array().unwrap().clone();
        for op in scenario["ops"].as_array().unwrap() {
            let now = 100.0 + op["t"].as_f64().unwrap_or(0.0);
            let (changed, effects) = match op["op"].as_str().unwrap() {
                "listen" => st.on_listen(&ListenInfo::from_json(&op["info"].to_string())),
                "msg" => {
                    let text = message_text(
                        "/fader/1",
                        parse_first(op["first"].as_str().unwrap()).as_ref(),
                        op["sender"].as_str(),
                    );
                    st.on_message(text, now)
                }
                "throttle_fire" if throttle > 0 => {
                    throttle = 0;
                    (st.throttle_done(now), Vec::new())
                }
                "back_fire" if back => st.back_to_listening(),
                _ => (false, Vec::new()),
            };
            for effect in effects {
                match effect {
                    Effect::StartBack => back = true,
                    Effect::StopTimers => {
                        back = false;
                        throttle = 0;
                    }
                    Effect::StartThrottle(ms) => throttle = ms,
                    Effect::StopThrottle => {
                        throttle = 0;
                        // The old program still had the timer armed here.
                        let step = &mut want[got.len()];
                        assert_eq!(step["throttle"], json!(true), "{name}");
                        step["throttle"] = json!(false);
                        step["throttle_ms"] = json!(0);
                        fixed += 1;
                    }
                }
            }
            changes += i64::from(changed);
            got.push(state(&st, back, throttle, changes));
        }
        assert_eq!(got, want, "{name}");
    }
    assert_eq!(
        fixed, 1,
        "the golden's one stale-timer step (exact_throttle)"
    );
}

/// A flood of 100 messages, 10 ms apart, on a stepped clock: the throttle timer reaches the
/// card `late` seconds after it is due (a busy Qt thread), behind messages queued before it.
/// Returns the change times and the last line. A timer acts only if it is the latest started
/// and not stopped since (the model's stamp).
fn flood(late: f64) -> (Vec<f64>, String) {
    let mut st = CardStatus::new();
    let _ = st.on_listen(&ListenInfo::from_json(
        r#"{"state": "listening", "host": "127.0.0.1", "port": 9}"#,
    ));
    let (mut stamp, mut timers) = (0u64, Vec::<(f64, u64)>::new());
    let mut changes = Vec::new();
    let apply = |effects: Vec<Effect>, now: f64, stamp: &mut u64, timers: &mut Vec<_>| {
        for effect in effects {
            match effect {
                Effect::StopTimers | Effect::StopThrottle => *stamp += 1,
                Effect::StartThrottle(ms) => {
                    *stamp += 1;
                    timers.push((now + ms as f64 / 1000.0 + late, *stamp));
                }
                Effect::StartBack => {}
            }
        }
    };
    let mut n = 0;
    loop {
        let next_msg = (n < 100).then(|| f64::from(n) / 100.0);
        let next_timer = timers.iter().map(|t| t.0).fold(f64::INFINITY, f64::min);
        match next_msg {
            // A message queued at or before the timer's delivery runs first.
            Some(at) if at <= next_timer => {
                let text = format!("From 127.0.0.1: /burst {n}");
                let (changed, effects) = st.on_message(text, at);
                apply(effects, at, &mut stamp, &mut timers);
                if changed {
                    changes.push(at);
                }
                n += 1;
            }
            _ if next_timer.is_finite() => {
                let i = timers.iter().position(|t| t.0 == next_timer).unwrap();
                let (at, id) = timers.remove(i);
                if id == stamp && st.throttle_done(at) {
                    changes.push(at);
                }
            }
            _ => break,
        }
    }
    (changes, st.text().to_owned())
}

#[test]
fn a_late_throttle_timer_never_shows_two_lines_within_250_ms() {
    // S176: at most 4 changes a second during a flood, ending on the newest. A timer due
    // while queued messages are still handled used to show a second line a few ms after the
    // at-once one (seen as 7 changes in 1.15 s under CPU load; the old program model did it too).
    for late in [0.0, 0.004, 0.02, 0.04, 0.07, 0.12, 0.2] {
        let (changes, last) = flood(late);
        assert_eq!(last, "From 127.0.0.1: /burst 99", "late {late}");
        for pair in changes.windows(2) {
            assert!(
                pair[1] - pair[0] >= 0.249 - 1e-9,
                "late {late}: changes {changes:?}"
            );
        }
    }
}

#[test]
fn the_listening_text_matches_python() {
    let g = golden();
    let cases = g["summary"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    for case in cases {
        let s = Settings::from_json(&case["settings"].to_string());
        assert_eq!(summary(&s), case["text"].as_str().unwrap(), "{case}");
    }
}

/// Tags in the filter (01 S141): whole words, all of them.
#[test]
fn the_filter_takes_tags() {
    let mut m = Monitor::new("t".into());
    let entry = |address: &str| Entry {
        seq: 1,
        time: 0.0,
        utc_offset: 0,
        outgoing: false,
        address: address.into(),
        args: vec![],
        peer: "10.0.0.5".into(),
        matched: vec![],
    };
    m.set_filter("/fader1\u{1}");
    assert!(m.wanted(&entry("/fader1")));
    assert!(!m.wanted(&entry("/fader12")));
    m.set_filter("/fader1\u{1}10.0");
    assert!(m.wanted(&entry("/fader1")));
    m.set_filter("/fader1\u{1}10.0.0.6\u{1}");
    assert!(!m.wanted(&entry("/fader1")));
}
