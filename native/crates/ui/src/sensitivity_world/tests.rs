// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Qt side over fake Qt calls and a fake program: what it asks, in
//! order, and what it answers (the Qt objects themselves: `qt.rs`, off-screen).

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use gremlin_core::clock::VirtualClock;
use gremlin_core::notices::MainThread;

use super::side::{FeedEvent, QtOps, SensitivityQt, WindowWorld};

const MODEL: usize = 4096;
const PAGE: usize = 8192;
const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Every Qt call, as text, in order.
#[derive(Default)]
struct FakeQt {
    log: Mutex<Vec<String>>,
    dead: Mutex<HashSet<usize>>,
    next_editor: Mutex<usize>,
}

impl FakeQt {
    fn note(&self, text: String) {
        self.log.lock().unwrap().push(text);
    }

    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.log.lock().unwrap())
    }
}

impl QtOps for FakeQt {
    fn watch(&self, model: usize, handle: u64) {
        self.note(format!("watch {model} {handle}"));
    }

    fn alive(&self, model: usize) -> bool {
        !self.dead.lock().unwrap().contains(&model)
    }

    fn set_layout(&self, model: usize, layout: usize) -> bool {
        self.note(format!("set_layout {model} {layout}"));
        true
    }

    fn follow_activity(&self, model: usize, owner: usize) -> bool {
        self.note(format!("follow_activity {model} {owner}"));
        true
    }

    fn page_invoke(&self, model: usize, name: &str, args: &[Value]) -> Option<Value> {
        self.note(format!("page {name}({})", json!(args)));
        if self.dead.lock().unwrap().contains(&PAGE) {
            return None;
        }
        let _ = model;
        Some(match name {
            "itemInfo" => json!(r#"{"kind":"axis","id":1,"choiceLabel":"X Axis"}"#),
            "deviceUuid" => json!(STICK),
            "layoutState" => json!(r#"{"mode":"Default"}"#),
            "orderedItems" => json!("[]"),
            "canDelete" => json!(false),
            "paneDirty" => json!(true),
            "applyEdit" => json!(true),
            _ => Value::Null,
        })
    }

    fn page_property(&self, _model: usize, name: &str) -> Option<String> {
        self.note(format!("property {name}"));
        Some("Test Stick".to_owned())
    }

    fn model_invoke(&self, model: usize, name: &str, args: &[Value]) {
        self.note(format!("model {model} {name}({})", json!(args)));
    }

    fn new_editor(&self, model: usize, handle: u64) -> usize {
        let mut next = self.next_editor.lock().unwrap();
        *next += 1;
        let address = 100 + *next;
        self.note(format!("new_editor {model} {handle} -> {address}"));
        address
    }

    fn wire_editor(&self, editor: usize, model: usize, slot: &str) -> bool {
        self.note(format!("wire {editor} {model} {slot}"));
        true
    }

    fn editor_invoke(&self, editor: usize, name: &str, args: &[Value]) {
        self.note(format!("editor {editor} {name}({})", json!(args)));
    }

    fn delete_editor(&self, editor: usize) {
        self.note(format!("delete {editor}"));
    }
}

#[derive(Default)]
pub(super) struct FakeWorld {
    locked: Mutex<bool>,
    feed: Mutex<Option<Arc<dyn Fn(FeedEvent) + Send + Sync>>>,
    cached: Mutex<Option<f64>>,
    owner: Mutex<usize>,
}

impl WindowWorld for FakeWorld {
    fn editing_locked(&self) -> bool {
        *self.locked.lock().unwrap()
    }

    fn follow_input(&self, handler: Arc<dyn Fn(FeedEvent) + Send + Sync>) {
        *self.feed.lock().unwrap() = Some(handler);
    }

    fn cached_live(&self, _device: &str, _axis: i64) -> Option<f64> {
        *self.cached.lock().unwrap()
    }

    fn activity_owner(&self) -> usize {
        *self.owner.lock().unwrap()
    }
}

/// Runs a posted job at once (the main thread is the test's).
struct Immediate;

impl MainThread for Immediate {
    fn is_main(&self) -> bool {
        true
    }

    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

struct Rig {
    qt: Arc<FakeQt>,
    world: Arc<FakeWorld>,
    clock: Arc<VirtualClock>,
    side: Arc<SensitivityQt>,
}

fn rig() -> Rig {
    let qt = Arc::new(FakeQt::default());
    let world = Arc::new(FakeWorld::default());
    *world.owner.lock().unwrap() = 777;
    let clock = Arc::new(VirtualClock::starting_now());
    let side = SensitivityQt::new(
        world.clone(),
        qt.clone(),
        Arc::new(Immediate),
        clock.clone(),
    );
    Rig {
        qt,
        world,
        clock,
        side,
    }
}

impl Rig {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Value {
        self.side
            .call(handle, name, &args)
            .unwrap_or_else(|| panic!("{name} is not a Qt call"))
            .unwrap()
    }

    fn feed(&self, event: FeedEvent) {
        let handler = self.world.feed.lock().unwrap().clone().expect("followed");
        handler(event);
    }

    /// A record whose model is at MODEL, its page at PAGE.
    fn open(&self, handle: u64) {
        self.call(handle, "created", vec![json!(MODEL)]);
        self.call(handle, "set_layout", vec![json!(PAGE)]);
        self.qt.take();
    }
}

#[test]
fn created_watches_the_model_follows_the_run_and_says_whether_it_runs() {
    let r = rig();
    *r.world.locked.lock().unwrap() = true;
    let made = r.call(1, "created", vec![json!(MODEL)]);
    // No Response Curve editor backend is installed here: no placeholder (0).
    assert_eq!(made, json!({"running": true, "placeholder": 0}));
    assert_eq!(
        r.qt.take(),
        [
            format!("watch {MODEL} 1"),
            format!("follow_activity {MODEL} 777")
        ]
    );
    *r.world.locked.lock().unwrap() = false;
    assert_eq!(
        r.call(1, "created", vec![json!(MODEL)]),
        json!({"running": false, "placeholder": 0})
    );
    assert!(r.side.call(1, "read", &[]).is_none(), "not a Qt call");
    assert!(r.side.call(1, "trace", &[]).is_none(), "the backend's own");
}

#[test]
fn the_live_timer_is_a_33_ms_single_shot_that_a_start_restarts() {
    let r = rig();
    r.open(1);
    assert_eq!(
        r.call(1, "timer", vec![json!("live"), json!("active")]),
        json!(false)
    );
    r.call(1, "timer", vec![json!("live"), json!("start")]);
    assert_eq!(
        r.call(1, "timer", vec![json!("live"), json!("active")]),
        json!(true)
    );
    r.clock.step(Duration::from_millis(20));
    // Started again: 33 ms from now.
    r.call(1, "timer", vec![json!("live"), json!("start")]);
    r.clock.step(Duration::from_millis(20));
    assert!(r.qt.take().is_empty(), "the first start was replaced");
    r.clock.step(Duration::from_millis(20));
    assert_eq!(r.qt.take(), [format!("model {MODEL} flushLive([])")]);
    assert_eq!(
        r.call(1, "timer", vec![json!("live"), json!("active")]),
        json!(false)
    );
    r.clock.step(Duration::from_millis(500));
    assert!(r.qt.take().is_empty(), "single shot");
    // Stopped before it fired: nothing.
    r.call(1, "timer", vec![json!("live"), json!("start")]);
    r.call(1, "timer", vec![json!("live"), json!("stop")]);
    r.clock.step(Duration::from_millis(100));
    assert!(r.qt.take().is_empty());
}

#[test]
fn the_poll_timer_repeats_every_100_ms_until_stopped() {
    let r = rig();
    r.open(2);
    r.call(2, "timer", vec![json!("poll"), json!("start")]);
    r.clock.step(Duration::from_millis(250));
    assert_eq!(
        r.qt.take(),
        vec![format!("model {MODEL} pollPrecision([])"); 2]
    );
    assert_eq!(
        r.call(2, "timer", vec![json!("poll"), json!("active")]),
        json!(true)
    );
    r.call(2, "timer", vec![json!("poll"), json!("stop")]);
    r.clock.step(Duration::from_millis(500));
    assert!(r.qt.take().is_empty());
    assert_eq!(
        r.call(2, "timer", vec![json!("poll"), json!("active")]),
        json!(false)
    );
}

#[test]
fn a_destroyed_model_stops_its_timers_and_tells_the_backend() {
    let r = rig();
    r.open(3000);
    let told = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&told);
    r.side
        .on_gone(Arc::new(move |handle| sink.lock().unwrap().push(handle)));
    r.call(3000, "timer", vec![json!("poll"), json!("start")]);
    super::model_gone(3000);
    r.clock.step(Duration::from_millis(500));
    assert!(r.qt.take().is_empty());
    assert_eq!(*told.lock().unwrap(), [3000]);
    // Its calls answer nothing now.
    assert_eq!(
        r.call(3000, "timer", vec![json!("poll"), json!("active")]),
        Value::Null
    );
}

#[test]
fn a_tick_after_the_model_died_does_nothing() {
    let r = rig();
    r.open(4);
    r.call(4, "timer", vec![json!("poll"), json!("start")]);
    r.qt.dead.lock().unwrap().insert(MODEL);
    r.clock.step(Duration::from_millis(300));
    assert!(r.qt.take().is_empty());
}

#[test]
fn the_feed_reaches_only_the_records_that_connected_it() {
    let r = rig();
    r.open(1);
    r.open(2);
    r.call(2, "connect_feed", vec![]);
    r.side.set_axis(2, STICK, 1);
    // The axis of the record's stick, in another spelling of the GUID, and a clamp.
    r.feed(FeedEvent::Axis {
        device: format!("{{{}}}", STICK.to_uppercase()),
        axis: 1,
        value: 1.5,
    });
    // Another axis, another stick, no value: not heard.
    r.feed(FeedEvent::Axis {
        device: STICK.into(),
        axis: 2,
        value: 0.1,
    });
    r.feed(FeedEvent::Axis {
        device: "22222222-2222-4222-8222-222222222222".into(),
        axis: 1,
        value: 0.1,
    });
    r.feed(FeedEvent::Axis {
        device: STICK.into(),
        axis: 1,
        value: f64::NAN,
    });
    r.feed(FeedEvent::Button {
        device: STICK.into(),
        id: 3,
        pressed: true,
    });
    r.feed(FeedEvent::Key {
        scan: 1,
        extended: false,
        pressed: true,
        esc: true,
    });
    r.feed(FeedEvent::Key {
        scan: 44,
        extended: true,
        pressed: false,
        esc: false,
    });
    let heard = r.qt.take();
    // Only record 2 (the same model address here; each call once).
    assert_eq!(
        heard,
        [
            format!("model {MODEL} heardAxis([1.0])"),
            format!(
                "model {MODEL} heardButton([{:?},true])",
                r#"{"ident":"[\"button\", \"11111111-1111-4111-8111-111111111111\", 3, null]","kind":"button","device_uuid":"11111111-1111-4111-8111-111111111111","input_id":3,"key":null}"#
            ),
            format!(
                "model {MODEL} heardKey([{:?},true,true])",
                r#"{"ident":"[\"key\", null, null, [1, false]]","kind":"key","device_uuid":null,"input_id":null,"key":[1,false]}"#
            ),
            format!(
                "model {MODEL} heardKey([{:?},false,false])",
                r#"{"ident":"[\"key\", null, null, [44, true]]","kind":"key","device_uuid":null,"input_id":null,"key":[44,true]}"#
            ),
        ]
    );
}

#[test]
fn the_cached_value_is_clamped_and_missing_for_no_axis_or_no_value() {
    let r = rig();
    r.open(1);
    assert_eq!(
        r.call(1, "cached_live", vec![]),
        Value::Null,
        "no axis read yet"
    );
    r.side
        .note_read(1, &json!({"axis_id": 1, "device": STICK, "parsed": true}));
    *r.world.cached.lock().unwrap() = Some(2.0);
    assert_eq!(r.call(1, "cached_live", vec![]), json!(1.0));
    *r.world.cached.lock().unwrap() = Some(-0.25);
    assert_eq!(r.call(1, "cached_live", vec![]), json!(-0.25));
    *r.world.cached.lock().unwrap() = Some(f64::NAN);
    assert_eq!(r.call(1, "cached_live", vec![]), Value::Null);
    *r.world.cached.lock().unwrap() = None;
    assert_eq!(r.call(1, "cached_live", vec![]), Value::Null);
}

#[test]
fn the_page_is_asked_by_slot_name_and_answers_nothing_once_gone() {
    let r = rig();
    r.call(1, "created", vec![json!(MODEL)]);
    let page = r.side.page(1);
    // No page set yet.
    assert!(!page.is_some());
    assert_eq!(page.item_info("parent:axis:1"), "");
    assert!(!page.can_delete("parent:axis:1"));
    r.call(1, "set_layout", vec![json!(PAGE)]);
    r.qt.take();
    assert!(page.is_some());
    assert_eq!(page.address(), PAGE);
    assert_eq!(
        page.item_info("parent:axis:1"),
        r#"{"kind":"axis","id":1,"choiceLabel":"X Axis"}"#
    );
    assert_eq!(page.device_uuid(), STICK);
    assert_eq!(page.layout_state(), r#"{"mode":"Default"}"#);
    assert_eq!(page.ordered_items(), "[]");
    assert!(!page.can_delete("parent:axis:1"));
    assert!(page.pane_dirty());
    page.end_pane();
    assert!(page.apply_edit("parent:axis:1", "Sensitivity of X Axis"));
    assert_eq!(page.device_name(), "Test Stick");
    let asked = r.qt.take();
    assert_eq!(asked[0], "page deviceUuid([])");
    assert!(
        asked.contains(&r#"page applyEdit(["parent:axis:1","Sensitivity of X Axis"])"#.to_owned())
    );
    assert!(asked.contains(&"page endPane([])".to_owned()));
    // The page is destroyed: nothing is held, nothing is there.
    r.qt.dead.lock().unwrap().insert(PAGE);
    assert!(!page.is_some());
    assert_eq!(page.item_info("parent:axis:1"), "");
    assert!(!page.pane_dirty());
    // A page taken away.
    r.qt.dead.lock().unwrap().remove(&PAGE);
    r.call(1, "set_layout", vec![json!(0)]);
    assert!(!page.is_some());
    assert_eq!(page.address(), 0);
}

#[test]
fn a_curve_editor_object_is_wired_coloured_and_dropped_by_its_record() {
    let r = rig();
    r.open(1);
    let first = r.side.editor_object(1, 50, "#3e65ff");
    assert_eq!(first, 101);
    assert_eq!(
        r.qt.take(),
        [
            format!("new_editor {MODEL} 50 -> 101"),
            format!("wire 101 {MODEL} normal"),
            r##"editor 101 setCurveColor(["#3e65ff"])"##.to_owned(),
            "editor 101 setShowUnchanged([true])".to_owned(),
        ]
    );
    assert_eq!(r.side.editor_object(1, 52, "#ff7f0e"), 102);
    let made = r.qt.take();
    assert!(made.contains(&format!("wire 102 {MODEL} precision")));
    assert!(made.contains(&r##"editor 102 setCurveColor(["#ff7f0e"])"##.to_owned()));
    r.side.drop_editor_object(1, 50);
    assert_eq!(r.qt.take(), ["delete 101"]);
    // Dropped twice, or never made: nothing more.
    r.side.drop_editor_object(1, 50);
    r.side.drop_editor_object(1, 99);
    r.side.drop_editor_object(9, 52);
    assert!(r.qt.take().is_empty());
    // No such colour, no such record: no object.
    assert_eq!(r.side.editor_object(1, 53, "#000000"), 0);
    assert_eq!(r.side.editor_object(9, 54, "#3e65ff"), 0);
    assert!(r.qt.take().is_empty());
}
