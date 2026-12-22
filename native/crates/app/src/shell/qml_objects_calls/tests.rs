// SPDX-License-Identifier: GPL-3.0-only

//! `qml.objects` and `qml.objects.now` (13 S133, 01 S218) over a fake census: off answers
//! `not_ready` and never starts or marks it, the mark, the read since the mark with its `top`,
//! the argument refusals, `now` with the census off, and both run on the window thread.

use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::control::{CallError, ControlApi};
use gremlin_core::sync::lock;
use gremlin_core::trace_memory::{CensusRead, CensusType};
use serde_json::{json, Value};

use super::{register_over, Census, OFF_TEXT};

#[derive(Default)]
struct Fake {
    counting: Mutex<bool>,
    marks: Mutex<u32>,
    tops: Mutex<Vec<(String, usize)>>,
}

impl Fake {
    fn new(counting: bool) -> Arc<Self> {
        let fake = Self::default();
        *lock(&fake.counting) = counting;
        Arc::new(fake)
    }
}

impl Census for Fake {
    fn counting(&self) -> bool {
        *lock(&self.counting)
    }
    fn mark(&self) -> bool {
        *lock(&self.marks) += 1;
        true
    }
    fn read(&self, top: usize) -> Result<CensusRead, String> {
        lock(&self.tops).push(("read".to_owned(), top));
        Ok(CensusRead {
            counting: true,
            since_start: false,
            mark_age_s: 4.0,
            types: vec![CensusType {
                type_name: "StatusCard".to_owned(),
                file: "StatusCard.qml".to_owned(),
                made: 12,
                ended: 10,
                alive: 2,
            }],
            unclassified_made: 1,
            unclassified_ended: 0,
            other_threads: 3,
        })
    }
    fn now(&self, top: usize) -> Result<Value, String> {
        lock(&self.tops).push(("now".to_owned(), top));
        Ok(json!({"total": 7, "windows": 1, "took_ms": 0.5,
                  "types": [{"type_name": "QQuickText", "file": "Main.qml", "count": 7}]}))
    }
}

/// The API over `fake`; main-thread calls go through a runner that notes their names.
fn api_over(fake: &Arc<Fake>) -> (Arc<ControlApi>, Arc<Mutex<Vec<String>>>) {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let on_main = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&on_main);
    api.set_main_runner(Box::new(move |name, handler, args, _left| {
        lock(&seen).push(name.to_owned());
        handler(&args)
    }));
    register_over(&api, Arc::clone(fake) as Arc<dyn Census>);
    (api, on_main)
}

fn ok(api: &ControlApi, call: &str, args: Value) -> Value {
    let a = api.dispatch(call, Some(&args));
    assert_eq!(a["ok"], true, "{call}: {a}");
    a["result"].clone()
}

fn err(api: &ControlApi, call: &str, args: Value) -> CallError {
    let a = api.dispatch(call, Some(&args));
    assert_eq!(a["ok"], false, "{call}: {a}");
    CallError::new(
        a["error"].as_str().unwrap_or_default(),
        gremlin_core::control::Code::from_text(a["code"].as_str().unwrap_or_default()),
    )
}

#[test]
fn the_census_off_answers_not_ready_and_is_never_started() {
    let fake = Fake::new(false);
    let (api, _) = api_over(&fake);
    for args in [json!({}), json!({"since": true}), json!({"mark": true})] {
        let e = err(&api, "qml.objects", args);
        assert_eq!(e.code.as_str(), "not_ready");
        assert_eq!(e.text, OFF_TEXT);
    }
    assert_eq!(*lock(&fake.marks), 0, "no mark while off");
    assert!(lock(&fake.tops).is_empty(), "nothing read while off");
}

#[test]
fn mark_sets_the_mark() {
    let fake = Fake::new(true);
    let (api, _) = api_over(&fake);
    assert_eq!(
        ok(&api, "qml.objects", json!({"mark": true})),
        json!({"counting": true, "marked": true})
    );
    assert_eq!(*lock(&fake.marks), 1);
}

#[test]
fn the_read_answers_since_the_mark_with_its_top() {
    let fake = Fake::new(true);
    let (api, on_main) = api_over(&fake);
    let r = ok(&api, "qml.objects", json!({}));
    assert_eq!(r["counting"], true);
    assert_eq!(r["since_start"], false);
    assert_eq!(r["mark_age_s"], 4.0);
    assert_eq!(
        r["types"],
        json!([{"type_name": "StatusCard", "file": "StatusCard.qml",
                "made": 12, "ended": 10, "alive": 2}])
    );
    assert_eq!(r["unclassified_made"], 1);
    assert_eq!(r["unclassified_ended"], 0);
    assert_eq!(r["other_threads"], 3);
    assert_eq!(r["top"], 20, "20 when not given");
    let r = ok(&api, "qml.objects", json!({"since": true, "top": 5}));
    assert_eq!(r["top"], 5);
    assert_eq!(
        *lock(&fake.tops),
        vec![("read".to_owned(), 20), ("read".to_owned(), 5)]
    );
    assert_eq!(*lock(&on_main), vec!["qml.objects", "qml.objects"]);
    assert!(api.is_read("qml.objects"));
}

#[test]
fn bad_arguments_are_refused() {
    let fake = Fake::new(true);
    let (api, _) = api_over(&fake);
    for args in [
        json!({"mark": true, "since": true}),
        json!({"top": 0}),
        json!({"top": 201}),
        json!({"mark": "yes"}),
    ] {
        let e = err(&api, "qml.objects", args.clone());
        assert_eq!(e.code.as_str(), "bad_args", "{args}");
    }
    assert_eq!(*lock(&fake.marks), 0);
    let e = err(&api, "qml.objects.now", json!({"top": 500}));
    assert_eq!(e.code.as_str(), "bad_args");
}

#[test]
fn now_counts_with_the_census_off() {
    let fake = Fake::new(false);
    let (api, on_main) = api_over(&fake);
    let r = ok(&api, "qml.objects.now", json!({"top": 3}));
    assert_eq!(r["total"], 7);
    assert_eq!(r["windows"], 1);
    assert_eq!(r["types"][0]["type_name"], "QQuickText");
    assert_eq!(*lock(&fake.tops), vec![("now".to_owned(), 3)]);
    ok(&api, "qml.objects.now", json!({}));
    assert_eq!(lock(&fake.tops)[1], ("now".to_owned(), 20));
    assert_eq!(*lock(&on_main), vec!["qml.objects.now", "qml.objects.now"]);
    assert!(api.is_read("qml.objects.now"));
}
