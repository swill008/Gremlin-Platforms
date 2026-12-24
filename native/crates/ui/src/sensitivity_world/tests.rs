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

/// The handler the Qt side gave the world for the input feed.
type Feed = Arc<dyn Fn(FeedEvent) + Send + Sync>;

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
    feed: Mutex<Option<Feed>>,
    cached: Mutex<Option<f64>>,
    owner: Mutex<usize>,
}

impl FakeWorld {
    /// The Backend the window follows (the Qt test's own).
    pub(super) fn set_owner(&self, owner: usize) {
        *self.owner.lock().unwrap() = owner;
    }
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
    assert_eq!(made, json!({"running": true}));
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
        json!({"running": false})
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
    assert_eq!(page.device_name(), "Test Stick");
    let asked = r.qt.take();
    assert_eq!(asked[0], "page deviceUuid([])");
    // The page takes no part in a write's step: it is asked for the item only.
    assert!(asked.iter().all(|ask| !ask.contains("applyEdit")
        && !ask.contains("endPane")
        && !ask.contains("paneDirty")
        && !ask.contains("canDelete")));
    // The page is destroyed: nothing is held, nothing is there.
    r.qt.dead.lock().unwrap().insert(PAGE);
    assert!(!page.is_some());
    assert_eq!(page.item_info("parent:axis:1"), "");
    assert_eq!(page.device_uuid(), "");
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

// ---- the window's backend: the inner backend and the Qt side together ---------------------

mod window {
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

    use gremlin_core::event::InputType;
    use gremlin_core::layout_world::LayoutWorld;
    use gremlin_core::library_profiles::OpenProfile;
    use gremlin_core::profile_model::{InputKey, ProfileModel};
    use gremlin_core::usages::UsageFacts;

    use super::*;
    use crate::action_editor_host::Handle;
    use crate::action_editors::curve::Curve;
    use crate::backends::layout_profile::test_world::{ScenarioFacts, TestWorld};
    use crate::backends::sensitivity::SensitivityWorld as BackendWorld;
    use crate::backends::sensitivity::{DetachedEditors, SensitivityRust};
    use crate::sensitivity_backend::SensitivityBackend;
    use crate::sensitivity_world::SensitivityWindow;

    /// The backend's world: no profile, a note of what it logged and traced.
    #[derive(Default)]
    struct World {
        said: Mutex<Vec<String>>,
    }

    impl OpenProfile for World {
        fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            f(None);
        }
    }

    impl LayoutWorld for World {
        fn editing_locked(&self) -> bool {
            false
        }
        fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
            None
        }
        fn show_notification(&self, _title: &str, _text: &str) {}
        fn actions_changed(&self) {}
        fn active_mode(&self) -> String {
            String::new()
        }
        fn paused(&self) -> bool {
            false
        }
        fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
            Vec::new()
        }
    }

    impl BackendWorld for World {
        fn shown_name(&self, _device: &str) -> Option<String> {
            Some("Unknown Joystick".to_owned())
        }
        fn key_name(&self, _scan: i64, _extended: bool) -> String {
            String::new()
        }
        fn button_state(&self, _device: &str, _input_id: i64, _switched: bool) -> bool {
            false
        }
        fn key_state(&self, _scan: i64, _extended: bool, _switched: bool) -> bool {
            false
        }
        fn log_info(&self, text: &str) {
            self.said.lock().unwrap().push(format!("info {text}"));
        }
        fn window_trace(&self, text: &str) {
            self.said.lock().unwrap().push(format!("trace {text}"));
        }
    }

    /// The detached records: opened and closed, counted.
    #[derive(Default)]
    struct Editors {
        next: AtomicU64,
        open: Mutex<Vec<Handle>>,
    }

    impl DetachedEditors for Editors {
        fn open(&self, _id: String, _curve: Curve, _deadzone: [f64; 4]) -> Handle {
            let handle = 500 + self.next.fetch_add(1, Ordering::SeqCst);
            self.open.lock().unwrap().push(handle);
            handle
        }
        fn data(&self, _handle: Handle) -> Option<(Curve, [f64; 4])> {
            None
        }
        fn close(&self, handle: Handle) {
            self.open.lock().unwrap().retain(|h| *h != handle);
        }
    }

    #[test]
    fn the_window_gives_the_inner_backend_its_page_and_its_curve_editor_objects() {
        let r = rig();
        let world = Arc::new(World::default());
        let editors = Arc::new(Editors::default());
        let inner = Arc::new(SensitivityRust::new(world.clone(), editors.clone()));
        let window = SensitivityWindow::new(inner, r.side.clone());
        let call = |name: &str, args: Vec<Value>| window.call(7000, name, args).unwrap();

        assert_eq!(call("created", vec![json!(MODEL)])["running"], json!(false));
        // No page yet: the item is not there; then the page answers for it.
        assert_eq!(
            call("item_present", vec![json!("parent:axis:1")]),
            json!(false)
        );
        call("set_layout", vec![json!(PAGE)]);
        assert_eq!(
            call("item_present", vec![json!("parent:axis:1")]),
            json!(true)
        );
        assert!(r.qt.take().iter().any(|l| l.starts_with("page itemInfo")));
        // An Advanced curve: the data is the inner backend's, the Qt object the window's.
        let adv = json!({"id": null, "deadzone": [-1.0, 0.0, 0.0, 1.0], "kind": "PiecewiseLinear",
                         "points": [[-1.0, -1.0], [1.0, 1.0]], "symmetric": false});
        let made = call("editor_new", vec![json!("precision"), adv]);
        assert_eq!(made["handle"], json!(500));
        assert_eq!(made["address"], json!(101));
        let log = r.qt.take();
        assert!(
            log.contains(&format!("new_editor {MODEL} 500 -> 101")),
            "{log:?}"
        );
        assert!(log.contains(&r##"editor 101 setCurveColor(["#ff7f0e"])"##.to_owned()));
        // Dropped: the Qt object goes and the record closes.
        call("editor_drop", vec![json!("precision")]);
        assert_eq!(r.qt.take(), ["delete 101"]);
        assert!(editors.open.lock().unwrap().is_empty());
        // The Qt-owned calls are the Qt side's.
        assert_eq!(
            call("timer", vec![json!("poll"), json!("active")]),
            json!(false)
        );
        assert_eq!(call("cached_live", vec![]), Value::Null);
        // The window model is destroyed: the inner record goes with it (a curve still open
        // is closed).
        call(
            "editor_new",
            vec![
                json!("normal"),
                json!({"id": null, "deadzone": [-1.0, 0.0, 0.0, 1.0],
            "kind": "PiecewiseLinear", "points": [[-1.0, -1.0], [1.0, 1.0]], "symmetric": false}),
            ],
        );
        assert_eq!(editors.open.lock().unwrap().len(), 1);
        super::super::model_gone(7000);
        assert!(editors.open.lock().unwrap().is_empty());
    }

    /// A world with a real profile: X Axis of the stick, nothing on it; counts the
    /// announcements (16 S120).
    struct Card {
        inner: Arc<TestWorld>,
        announced: AtomicUsize,
    }

    impl OpenProfile for Card {
        fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
            self.inner.with(f);
        }
        fn announce(&self) {
            self.announced.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl LayoutWorld for Card {
        fn editing_locked(&self) -> bool {
            false
        }
        fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
            self.inner.facts()
        }
        fn show_notification(&self, _title: &str, _text: &str) {}
        fn actions_changed(&self) {}
        fn active_mode(&self) -> String {
            self.inner.active_mode()
        }
        fn paused(&self) -> bool {
            self.inner.paused()
        }
        fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
            self.inner.logical_uids()
        }
    }

    impl BackendWorld for Card {
        fn shown_name(&self, _device: &str) -> Option<String> {
            Some("Unknown Joystick".to_owned())
        }
        fn key_name(&self, _scan: i64, _extended: bool) -> String {
            String::new()
        }
        fn button_state(&self, _device: &str, _input_id: i64, _switched: bool) -> bool {
            false
        }
        fn key_state(&self, _scan: i64, _extended: bool, _switched: bool) -> bool {
            false
        }
        fn log_info(&self, _text: &str) {}
        fn window_trace(&self, _text: &str) {}
    }

    /// 05 S127, S156, 16 S88: a Save from the window beside a page is one step of the profile's
    /// one Undo list, labelled for its axis, announced once; the page's own Undo (the list's
    /// Undo) takes it back, and the window's read then finds no pieces. Fails on the old code:
    /// the step was the page's, recorded through the page's pending edit.
    #[test]
    fn a_save_from_the_card_is_a_step_in_the_one_list() {
        let r = rig();
        crate::binding_pages::testkit::ensure_registry();
        let inner = TestWorld::empty();
        inner.set_facts(ScenarioFacts::from_spec(&json!({}), &json!({})));
        let world = Arc::new(Card {
            inner: inner.clone(),
            announced: AtomicUsize::new(0),
        });
        let inner_backend = Arc::new(SensitivityRust::new(
            world.clone(),
            Arc::new(Editors::default()),
        ));
        let window = SensitivityWindow::new(inner_backend, r.side.clone());
        let call = |name: &str, args: Vec<Value>| window.call(7100, name, args).unwrap();
        call("created", vec![json!(MODEL)]);
        call("set_layout", vec![json!(PAGE)]);
        let key = InputKey::new(STICK, InputType::JoystickAxis, 1, "Default");
        assert_eq!(
            call("read", vec![json!("parent:axis:1")])["has"],
            json!(false)
        );
        let state = json!({
            "precision_on": false, "button": null, "works": "held",
            "shape": "one-end", "gentle_end": "start", "normal": [30, 80],
            "precision": [0, 50], "kind": {"normal": "basic", "precision": "basic"},
        });
        assert_eq!(
            call("save_write", vec![json!(["parent:axis:1"]), state]),
            json!(true)
        );
        assert_eq!(world.announced.load(Ordering::SeqCst), 1);
        assert_eq!(
            inner.run_model(|m| m.binding_undo_label()).flatten(),
            Some("Sensitivity of X Axis".to_owned())
        );
        assert_eq!(inner.run_model(|m| m.starts_of(&key).len()), Some(1));
        let read = call("read", vec![json!("parent:axis:1")]);
        assert_eq!(read["has"], json!(true));
        assert_eq!(read["normal"]["curvature"], json!(30));
        // The page's Undo is the list's: the step goes, start and box with it.
        let undone = inner.run_model(|m| m.binding_undo()).expect("a profile");
        assert!(undone.expect("no refusal").is_some());
        assert_eq!(inner.run_model(|m| m.starts_of(&key).len()), Some(0));
        assert_eq!(
            call("read", vec![json!("parent:axis:1")])["has"],
            json!(false)
        );
    }
}
