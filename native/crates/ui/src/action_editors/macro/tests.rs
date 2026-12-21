// SPDX-License-Identifier: GPL-3.0-only

//! Golden test: the Macro editor, its step models and its recorder over fakes, op by op,
//! against the saved answers in `testdata/macro_golden.json`: effects in order, the error,
//! what the timer callbacks raised, and every property and field of the macro and of each
//! step.

use std::collections::HashMap;

use super::*;
use crate::action_editors::{Effect, Outcome};
use gremlin_core::py_repr::float_repr;
use serde_json::Value;

const GOLDEN: &str = include_str!("../testdata/macro_golden.json");
const G1: &str = "11111111-1111-1111-1111-111111111111";

fn it(text: &str) -> It {
    It::from_text(text).expect("input type")
}

fn pv(v: &Value, t: It) -> Pv {
    match t {
        It::Hat => Pv::Hat(Hat::from_text(v.as_str().unwrap()).unwrap()),
        It::Axis => Pv::F(v.as_f64().unwrap()),
        _ => Pv::Bool(v.as_bool().unwrap()),
    }
}

struct Fake {
    controls: Vec<(It, i64, Pv)>,
    osc: Vec<OscRow>,
    claim: Option<(i64, It, i64)>,
    keys: HashMap<String, String>,
}

impl World for Fake {
    fn joystick_label(&self, guid: &str, t: It, id: i64) -> String {
        let name = match t {
            It::Axis => "JoystickAxis",
            It::Button => "JoystickButton",
            It::Hat => "JoystickHat",
            It::Keyboard => "Keyboard",
            It::Mouse => "Mouse",
            It::Virtual => "VirtualButton",
            It::Invalid => "Invalid",
        };
        format!("<{guid}|{name}|{id}>")
    }

    fn logical_uid(&self, t: It, id: i64) -> Option<String> {
        self.controls
            .iter()
            .find(|c| c.0 == t && c.1 == id)
            .map(|_| format!("ld-{}-{id}", t.short()))
    }

    fn logical_ident(&self, uid: &str) -> Option<(It, i64)> {
        self.controls
            .iter()
            .find(|c| format!("ld-{}-{}", c.0.short(), c.1) == uid)
            .map(|c| (c.0, c.1))
    }

    fn logical_first(&self) -> Option<(It, i64, Pv)> {
        self.controls.first().copied()
    }

    fn osc_rows(&self) -> Vec<OscRow> {
        self.osc.clone()
    }

    fn first_claimed(&self) -> Option<(i64, It, i64)> {
        self.claim
    }

    fn key(&self, scan: u32, ext: bool) -> Result<Key, String> {
        let text = &self.keys[&format!("{scan},{}", if ext { "True" } else { "False" })];
        if let Some(message) = text.strip_prefix("ERR:") {
            return Err(message.to_owned());
        }
        // Key('A',30,False)
        let inner = text
            .strip_prefix("Key('")
            .and_then(|t| t.strip_suffix(')'))
            .unwrap();
        let name = &inner[..inner.rfind("',").unwrap()];
        Ok(Key {
            name: name.to_owned(),
            scan,
            ext,
        })
    }
}

fn step_of(spec: &Value, world: &Fake) -> Step {
    let s = spec.as_array().unwrap();
    let text = |k: usize| s[k].as_str().unwrap();
    match text(0) {
        "joystick" => {
            let t = it(text(2));
            Step::joystick(text(1), t, s[3].as_i64().unwrap(), pv(&s[4], t))
        }
        "key" => {
            let key = s[1].as_array().map(|c| {
                world
                    .key(c[0].as_u64().unwrap() as u32, c[1].as_bool().unwrap())
                    .unwrap()
            });
            Step::key(key, s[2].as_bool().unwrap())
        }
        "logical-device" => {
            let t = it(text(1));
            let id = s[2].as_i64().unwrap();
            Step::logical(t, Some(id), world.logical_uid(t, id), pv(&s[3], t))
        }
        "osc" => {
            let t = it(text(2));
            Step::osc(s[1].as_str(), t, pv(&s[3], t))
        }
        "mouse-button" => {
            Step::mouse_button(Mb::from_text(text(1)).unwrap(), s[2].as_bool().unwrap())
        }
        "mouse-motion" => Step::mouse_motion(s[1].as_i64().unwrap(), s[2].as_i64().unwrap()),
        "pause" => Step::pause(s[1].as_f64().unwrap()),
        "vjoy" => {
            let t = it(text(2));
            Step::vjoy(
                s[1].as_i64().unwrap(),
                t,
                s[3].as_i64().unwrap(),
                pv(&s[4], t),
                Mode::from_text(text(5)).unwrap(),
            )
        }
        "raw" => Step::raw(
            "Unknown step type 'weird'. The program kept it as it was, and it does nothing.",
        ),
        other => panic!("unknown step {other}"),
    }
}

fn event_of(spec: &Value) -> Event {
    let s = spec.as_array().unwrap();
    let text = |k: usize| s[k].as_str().unwrap();
    let synthetic = s[s.len() - 1].as_bool().unwrap();
    let (kind, guid) = match text(0) {
        "key" => (
            EventKind::Key {
                scan: s[1][0].as_u64().unwrap() as u32,
                ext: s[1][1].as_bool().unwrap(),
                pressed: s[2].as_bool().unwrap(),
            },
            G1,
        ),
        "mouse" => (
            EventKind::Mouse {
                button: Mb::from_text(text(1)).unwrap(),
                pressed: s[2].as_bool().unwrap(),
            },
            G1,
        ),
        "button" => (
            EventKind::Button {
                id: s[2].as_i64().unwrap(),
                pressed: s[3].as_bool().unwrap(),
            },
            text(1),
        ),
        "axis" => (
            EventKind::Axis {
                id: s[2].as_i64().unwrap(),
                value: s[3].as_f64().unwrap(),
            },
            text(1),
        ),
        "hat" => (
            EventKind::Hat {
                id: s[2].as_i64().unwrap(),
                value: Hat::from_text(text(3)).unwrap(),
            },
            text(1),
        ),
        "virtual" => (EventKind::Other(It::Virtual), text(1)),
        other => panic!("unknown event {other}"),
    };
    Event {
        kind,
        guid: guid.to_owned(),
        synthetic,
    }
}

fn prop_of(v: &Value) -> Prop {
    match v {
        Value::Bool(b) => Prop::B(*b),
        Value::String(s) => Prop::S(s.clone()),
        Value::Number(n) if n.is_i64() => Prop::I(n.as_i64().unwrap()),
        Value::Number(n) => Prop::F(n.as_f64().unwrap()),
        other => panic!("value {other}"),
    }
}

enum Pending {
    Event(Event),
    Osc(String, String, f64),
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn check_state(e: &MacroEditor, world: &Fake, want: &Value, ctx: &str) {
    let macro_props = e.macro_props();
    for (k, v) in want["macro"].as_object().unwrap() {
        assert_eq!(
            macro_props.get(k),
            v.as_str().map(str::to_owned).as_ref(),
            "{k}: {ctx}"
        );
    }
    let (mode, count, delay) = e.repeat_data();
    let d = &want["data"];
    let mode_name = mode.name();
    assert_eq!(
        d["repeat_mode"].as_str().unwrap().to_lowercase(),
        mode_name,
        "repeat_mode: {ctx}"
    );
    assert_eq!(d["count"].as_i64().unwrap(), count, "count: {ctx}");
    assert_eq!(
        d["delay"].as_str().unwrap(),
        float_repr(delay),
        "delay: {ctx}"
    );
    let (ex, pre) = e.flags();
    assert_eq!(d["is_exclusive"].as_bool().unwrap(), ex, "exclusive: {ctx}");
    assert_eq!(
        d["is_preemptive"].as_bool().unwrap(),
        pre,
        "preemptive: {ctx}"
    );
    let steps = want["steps"].as_array().unwrap();
    assert_eq!(e.steps().len(), steps.len(), "rows: {ctx}");
    assert_eq!(e.steps().len() as i64, want["rows"].as_i64().unwrap());
    for (i, w) in steps.iter().enumerate() {
        assert_eq!(e.steps()[i].kind.tag(), w["tag"], "tag {i}: {ctx}");
        let fields: serde_json::Map<String, Value> = w["fields"].as_object().unwrap().clone();
        let have = e.steps()[i].fields();
        let have: serde_json::Map<String, Value> =
            have.into_iter().map(|(k, v)| (k, Value::from(v))).collect();
        assert_eq!(have, fields, "fields of step {i}: {ctx}");
        let props = e.step_props(i, world);
        let props: serde_json::Map<String, Value> = props
            .into_iter()
            .map(|(k, v)| (k, Value::from(v)))
            .collect();
        assert_eq!(
            Value::Object(props),
            w["props"],
            "properties of step {i}: {ctx}"
        );
    }
}

fn error_text(o: &Outcome) -> Option<String> {
    o.result
        .as_ref()
        .err()
        .map(|x| format!("{}: {}", x.class, x.text))
}

#[test]
fn matches_the_python_model_step_by_step() {
    let golden: Vec<Value> = serde_json::from_str(GOLDEN).expect("golden");
    let mut steps_run = 0;
    let mut recorded = 0;
    let mut key_errors = 0;
    let mut refused = 0;
    for sc in &golden {
        let label = sc["name"].as_str().unwrap();
        let w = &sc["world"];
        let world = Fake {
            controls: w["controls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| {
                    let t = it(c[0].as_str().unwrap());
                    let v = c[2].as_str().unwrap();
                    let value = match (t, v) {
                        (It::Hat, v) => Pv::Hat(
                            HATS.iter()
                                .find(|h| format!("HatDirection.{}", h.2) == v)
                                .unwrap()
                                .0,
                        ),
                        (It::Axis, v) => Pv::F(v.parse().unwrap()),
                        (_, v) => Pv::Bool(v == "True"),
                    };
                    (t, c[1].as_i64().unwrap(), value)
                })
                .collect(),
            osc: w["osc"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| OscRow {
                    uid: r[0].as_str().unwrap().to_owned(),
                    label: r[1].as_str().unwrap().to_owned(),
                    input_type: it(r[2].as_str().unwrap()),
                })
                .collect(),
            claim: w["claim"].as_array().map(|c| {
                (
                    c[0].as_i64().unwrap(),
                    it(c[1].as_str().unwrap()),
                    c[2].as_i64().unwrap(),
                )
            }),
            keys: sc["keys"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    let (scan, ext) = k.split_once(',').unwrap();
                    (format!("{scan},{ext}"), v.as_str().unwrap().to_owned())
                })
                .collect(),
        };
        let cfg = &sc["config"];
        let events: Vec<It> = cfg["events"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| it(t.as_str().unwrap()))
            .collect();
        let steps: Vec<Step> = sc["initial"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| step_of(s, &world))
            .collect();
        let mut e = MacroEditor::new(
            steps,
            events,
            cfg["timings"].as_bool().unwrap(),
            RecordConfig {
                min_change: cfg["min_change"].as_f64().unwrap(),
                min_interval: cfg["min_interval"].as_f64().unwrap(),
            },
            "record-1",
        );
        check_state(&e, &world, &sc["state0"], &format!("{label} start"));
        let mut ns: i64 = 1_000_000_000;
        let mut pending: Vec<Pending> = Vec::new();
        for (n, (op, want)) in sc["ops"]
            .as_array()
            .unwrap()
            .iter()
            .zip(sc["results"].as_array().unwrap())
            .enumerate()
        {
            let op = op.as_array().unwrap();
            let ctx = format!("{label} op {n} {op:?}");
            let text = |k: usize| op[k].as_str().unwrap();
            let idx = |k: usize| op[k].as_i64().unwrap();
            let events_of = |k: usize| -> Vec<Event> {
                op[k].as_array().unwrap().iter().map(event_of).collect()
            };
            let mut effects: Vec<Effect> = Vec::new();
            let mut error: Option<String> = None;
            let mut queued: Option<bool> = None;
            let mut flush_errors: Option<Vec<String>> = None;
            let mut absorb = |o: Outcome, error: &mut Option<String>| {
                *error = error_text(&o);
                effects.extend(o.effects);
            };
            // 118 (D-06-Q15): a Logical Device or OSC step with nothing to choose is no longer
            // added; only the notice shows. The golden is the Python model, which added it,
            // so its later states differ: this op is checked here and the scenario ends.
            let nothing = |name: &str| match Kind::lookup(name) {
                Some(Kind::Logical) => world
                    .logical_first()
                    .is_none()
                    .then_some("Add a Logical Device control first."),
                Some(Kind::Osc) => world
                    .osc_rows()
                    .is_empty()
                    .then_some("Add an OSC input first."),
                _ => None,
            };
            if text(0) == "add" {
                if let Some(message) = nothing(text(1)) {
                    let o = e.add_action(text(1), &world);
                    assert!(o.result.is_ok(), "{ctx}");
                    let texts: Vec<String> = o.effects.iter().map(Effect::text).collect();
                    assert_eq!(
                        texts,
                        [format!("backend:showNotification:Macro|{message}")],
                        "{ctx}"
                    );
                    refused += 1;
                    break;
                }
            }
            match text(0) {
                "add" => absorb(e.add_action(text(1), &world), &mut error),
                "remove" => absorb(e.remove_step(idx(1)), &mut error),
                "drop" => absorb(e.drop_callback(idx(1), idx(2), text(3)), &mut error),
                "prop" => absorb(e.set_prop(text(1), prop_of(&op[2])), &mut error),
                "start" => absorb(e.start_recording(&world), &mut error),
                "stop" => absorb(e.stop_recording(), &mut error),
                "tick" => ns += idx(1),
                "set" => absorb(
                    e.step_set(idx(1) as usize, text(2), prop_of(&op[3]), &world),
                    &mut error,
                ),
                "set_ident" => absorb(
                    e.step_set(
                        idx(1) as usize,
                        "logicalInputIdentifier",
                        Prop::Ident(it(text(2)), idx(3)),
                        &world,
                    ),
                    &mut error,
                ),
                "update_joystick" => {
                    absorb(
                        e.update_joystick(idx(1) as usize, &events_of(2)),
                        &mut error,
                    );
                }
                "update_key" => absorb(
                    e.update_key(idx(1) as usize, &events_of(2), &world),
                    &mut error,
                ),
                "update_button" => {
                    absorb(e.update_button(idx(1) as usize, &events_of(2)), &mut error);
                }
                "queue" => {
                    let ev = event_of(&op[1]);
                    let q = e.queue_event(&ev);
                    queued = Some(q);
                    if q {
                        pending.push(Pending::Event(ev));
                    }
                }
                "queue_osc" => {
                    let value = match &op[3] {
                        Value::Bool(b) => f64::from(u8::from(*b)),
                        v => v.as_f64().unwrap(),
                    };
                    pending.push(Pending::Osc(text(1).to_owned(), text(2).to_owned(), value));
                }
                "flush" => {
                    let mut errs = Vec::new();
                    for p in std::mem::take(&mut pending) {
                        let o = match p {
                            Pending::Event(ev) => e.record_event(&ev, ns, &world),
                            Pending::Osc(uid, kind, v) => e.record_osc(&uid, &kind, v, ns),
                        };
                        if let Some(x) = error_text(&o) {
                            errs.push(x);
                        }
                        effects.extend(o.effects);
                    }
                    flush_errors = Some(errs);
                }
                other => panic!("unknown op {other}"),
            }
            let effects: Vec<String> = effects.iter().map(Effect::text).collect();
            recorded += effects
                .iter()
                .filter(|t| t.starts_with("backend:list.actionAdded"))
                .count();
            assert_eq!(effects, texts(&want["effects"]), "effects: {ctx}");
            assert_eq!(error.as_deref(), want["error"].as_str(), "error: {ctx}");
            assert_eq!(queued, want["queued"].as_bool(), "queued: {ctx}");
            let want_flush: Option<Vec<String>> = want["flush_errors"]
                .as_array()
                .map(|_| texts(&want["flush_errors"]));
            assert_eq!(flush_errors, want_flush, "callback errors: {ctx}");
            check_state(&e, &world, &want["state"], &ctx);
            key_errors += effects
                .iter()
                .filter(|t| t.starts_with("log:WARNING:Invalid scan code"))
                .count();
            steps_run += 1;
        }
    }
    assert!(steps_run > 700, "{steps_run} steps");
    assert!(recorded > 90, "{recorded} steps added");
    assert!(key_errors > 3, "{key_errors} key errors");
    assert!(refused >= 1, "{refused} empty steps refused");
}
