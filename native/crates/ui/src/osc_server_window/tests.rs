// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests: `testdata/golden.json` is what the Python `OscServerModel` (frozen copy in
//! `testdata/`) said and asked of OSC's file, discovery and the PC for the same steps
//! (`testdata/gen_golden.py`). The backend here replays the recorded answers and fails when a
//! call comes in another order or with other arguments.

use super::*;
use std::collections::VecDeque;

fn golden() -> Value {
    // Python's JSON: ints past 64 bits and `Infinity` are held the way the core holds them.
    gremlin_core::pyjson::parse(include_str!("testdata/golden.json")).unwrap()
}

fn map_of(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn maps_of(v: &Value) -> Vec<Map<String, Value>> {
    v.as_array().unwrap().iter().map(map_of).collect()
}

/// Answers from the recorded calls, in order.
struct Replay {
    calls: Mutex<VecDeque<Value>>,
}

impl Replay {
    fn new(calls: &Value) -> Replay {
        Replay {
            calls: Mutex::new(calls.as_array().unwrap().iter().cloned().collect()),
        }
    }

    /// The next recorded call, which must be `name` with `args`; its answer.
    fn next(&self, name: &str, args: Value) -> Value {
        let call = self
            .calls
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| panic!("unexpected call {name} {args}"));
        assert_eq!(call["m"].as_str().unwrap(), name, "call order, got {args}");
        assert_eq!(call["a"], args, "arguments of {name}");
        call["r"].clone()
    }

    fn left(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl ServerBackend for Replay {
    fn take_notices(&self) -> Vec<Notice> {
        self.next("take_notices", json!([]))
            .as_array()
            .unwrap()
            .iter()
            .map(|n| match n.as_str().unwrap() {
                "reload" => Notice::Reload,
                _ => Notice::Found,
            })
            .collect()
    }
    fn read_server(&self) -> Map<String, Value> {
        map_of(&self.next("read_server", json!([])))
    }
    fn read_targets(&self) -> Vec<Map<String, Value>> {
        maps_of(&self.next("read_targets", json!([])))
    }
    fn write_server(&self, settings: &Map<String, Value>) -> bool {
        self.next("write_server", json!([settings]))
            .as_bool()
            .unwrap()
    }
    fn write_targets(&self, targets: &[Map<String, Value>]) -> bool {
        self.next("write_targets", json!([targets]))
            .as_bool()
            .unwrap()
    }
    fn new_id(&self) -> String {
        self.next("new_id", json!([])).as_str().unwrap().to_owned()
    }
    fn add_sender(&self, text: &str) -> SenderResult {
        sender(&self.next("add_sender", json!([text])))
    }
    fn remove_sender(&self, entry: &str) -> SenderResult {
        sender(&self.next("remove_sender", json!([entry])))
    }
    fn apply_discovery(&self, key: &str, port: &str, announce: bool, find: bool) -> bool {
        self.next("apply_discovery", json!([key, port, announce, find]))
            .as_bool()
            .unwrap()
    }
    fn found(&self) -> Vec<Found> {
        self.next("found", json!([]))
            .as_array()
            .unwrap()
            .iter()
            .map(|d| Found {
                name: d["name"].as_str().unwrap().to_owned(),
                host: d["host"].as_str().unwrap().to_owned(),
                port: d["port"].as_i64().unwrap(),
            })
            .collect()
    }
    fn discovery_available(&self) -> bool {
        true
    }
    fn pc_addresses(&self) -> Vec<String> {
        self.next("pc_addresses", json!([]))
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_owned())
            .collect()
    }
    fn copy_text(&self, text: &str) -> bool {
        self.next("copy_text", json!([text])).as_bool().unwrap()
    }
}

fn sender(v: &Value) -> SenderResult {
    SenderResult {
        ok: v["ok"].as_bool().unwrap(),
        why: v["why"].as_str().unwrap().to_owned(),
        error: v["error"].as_bool().unwrap(),
    }
}

#[test]
fn hosts_numbers_and_ports_are_checked_like_python() {
    let g = golden();
    let hosts = g["checks"]["hosts"].as_array().unwrap();
    assert!(hosts.len() > 40);
    for case in hosts {
        let text = case["in"].as_str().unwrap();
        assert_eq!(check_host(text), case["out"].as_str().unwrap(), "{text:?}");
    }
    for case in g["checks"]["numbers"].as_array().unwrap() {
        let text = case["in"].as_str().unwrap();
        let shown = |r: Result<i64, &str>| match r {
            Ok(n) => json!(n),
            Err(why) => json!(why),
        };
        assert_eq!(shown(check_port(text)), case["port"], "port {text:?}");
        assert_eq!(shown(check_delay(text)), case["delay"], "delay {text:?}");
        let rate = match check_rate(text) {
            Ok(n) => n.value(),
            Err(why) => json!(why),
        };
        assert_eq!(rate, case["rate"], "rate {text:?}");
    }
}

fn event_name(e: Event) -> Option<&'static str> {
    match e {
        Event::Changed => Some("Changed"),
        Event::Message => Some("Message"),
        Event::Found => Some("Found"),
        Event::PcAddresses => Some("PcAddresses"),
        // Not signals.
        Event::NoticeStart(_) | Event::NoticeDone(_) => None,
    }
}

fn state(s: &Server, be: &dyn ServerBackend) -> Value {
    json!({
        "enabled": s.flag("enabled"),
        "host": s.host(),
        "port": s.text("port"),
        "autoreleaseNoArg": s.flag("autorelease_no_arg"),
        "autoreleaseDelay": s.text("autorelease_delay_ms"),
        "padArgs": s.flag("pad_args"),
        "outputEnabled": s.flag("output_enabled"),
        "replyToSender": s.flag("reply_to_sender"),
        "announce": s.flag("announce"),
        "findDevices": s.flag("find_devices"),
        "message": s.message(),
        "messageFailed": s.failed(),
        "allowSenders": s.allow_senders(),
        "targets": s.targets(),
        "foundDevices": s.found().iter()
            .map(|d| json!({"name": d.name, "host": d.host, "port": d.port}))
            .collect::<Vec<_>>(),
        "pcAddresses": s.pc_addresses(),
        "discoveryAvailable": be.discovery_available(),
    })
}

#[test]
fn the_model_follows_the_python_model_step_by_step() {
    let g = golden();
    for scenario in g["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let be = Replay::new(&scenario["init_calls"]);
        let mut s = Server::new(&be);
        assert_eq!(be.left(), 0, "{name}: constructor calls");
        for (i, (op, want)) in scenario["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(scenario["results"].as_array().unwrap())
            .enumerate()
        {
            let at = format!("{name} step {i}: {op}");
            *be.calls.lock().unwrap() = want["calls"].as_array().unwrap().iter().cloned().collect();
            let str_of = |k: &str| op[k].as_str().unwrap_or("").to_owned();
            let (ret, events): (Value, Vec<Event>) = match op["op"].as_str().unwrap() {
                "set" => {
                    let (text, truthy) = match op.get("flag") {
                        Some(f) => (
                            if f.as_bool().unwrap() {
                                "True"
                            } else {
                                "False"
                            }
                            .to_owned(),
                            f.as_bool().unwrap(),
                        ),
                        None => (str_of("text"), !str_of("text").is_empty()),
                    };
                    let (ok, ev) = s.set_value(&be, &str_of("key"), &text, truthy);
                    (json!(ok), ev)
                }
                "add_sender" => {
                    let (ok, ev) = s.add_sender(&be, &str_of("text"));
                    (json!(ok), ev)
                }
                "remove_sender" => {
                    let (ok, ev) = s.remove_sender(&be, &str_of("entry"));
                    (json!(ok), ev)
                }
                "add_target" => {
                    let (ok, ev) =
                        s.add_target(&be, &str_of("name"), &str_of("host"), &str_of("port"));
                    (json!(ok), ev)
                }
                "edit_target" => {
                    let (ok, ev) = s.edit_target(
                        &be,
                        &str_of("id"),
                        &str_of("name"),
                        &str_of("host"),
                        &str_of("port"),
                    );
                    (json!(ok), ev)
                }
                "remove_target" => {
                    let (ok, ev) = s.remove_target(&be, &str_of("id"));
                    (json!(ok), ev)
                }
                "companion" => {
                    let (text, ev) = s.add_companion_target(&be);
                    (json!(text), ev)
                }
                "refresh_found" => (Value::Null, s.refresh_found(&be)),
                "add_found" => {
                    let (ok, ev) =
                        s.add_found_target(&be, &str_of("name"), &str_of("host"), &str_of("port"));
                    (json!(ok), ev)
                }
                "pc" => (Value::Null, s.refresh_pc_addresses(&be)),
                "copy" => {
                    let (ok, ev) = s.copy_text(&be, &str_of("text"));
                    (json!(ok), ev)
                }
                _ => (Value::Null, Vec::new()),
            };
            let names: Vec<&str> = events.iter().filter_map(|e| event_name(*e)).collect();
            assert_eq!(json!(names), want["events"], "events, {at}");
            assert_eq!(ret, want["ret"], "return, {at}");
            assert_eq!(be.left(), 0, "calls not made, {at}");
            assert_eq!(state(&s, &be), want["state"], "state, {at}");
        }
    }
}

#[test]
fn py_int_reads_what_python_int_reads() {
    use crate::py_value::PyInt::{Small, Wide};
    for (text, want) in [
        ("12", Some(Small(12))),
        (" +12 ", Some(Small(12))),
        ("-3", Some(Small(-3))),
        ("1_0", Some(Small(10))),
        ("1__0", None),
        ("_1", None),
        ("1.0", None),
        ("", None),
        ("\u{661}\u{662}", Some(Small(12))),
        ("9223372036854775807", Some(Small(i64::MAX))),
        (
            "9223372036854775808",
            Some(Wide("9223372036854775808".into())),
        ),
        (
            "-99999999999999999999",
            Some(Wide("-99999999999999999999".into())),
        ),
        ("0000000000000000000000012", Some(Small(12))),
    ] {
        assert_eq!(py_int(text), want, "{text:?}");
    }
}
