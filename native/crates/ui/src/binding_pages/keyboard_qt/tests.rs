// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's Qt-side core with a recording sink: the order of what a key event, a
//! write and a pending-layout notice send, and the two races (a notice while the page is
//! writing; a key event while it writes).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::Value;

use super::*;
use crate::binding_pages::control_layout::{Event, InputKey, Page, ProfileAccess, RowChange};
use crate::binding_pages::keyboard_layout::tests::{read_layout, KFake};
use crate::binding_pages::keyboard_layout::KeyHooks;
use crate::binding_pages::keyboard_layout::{
    Code, KeyLayout, KeyboardBackend, KeyboardEnv, KeyboardEvent,
};
use crate::binding_pages::live_follow::FollowState;
use crate::binding_pages::qt_base::{BaseCall, BaseSignal, LayoutDriver, QtSink, TEXT_SEPARATOR};
use crate::binding_pages::testkit::Log;

/// What the Qt object was told, as lines.
#[derive(Clone, Default)]
struct RecSink(Rc<RefCell<Vec<String>>>);

impl RecSink {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
    fn put(&self, line: String) {
        self.0.borrow_mut().push(line);
    }
}

impl QtSink for RecSink {
    fn begin_insert_rows(&mut self, first: usize, last: usize) {
        self.put(format!("beginInsert({first},{last})"));
    }
    fn end_insert_rows(&mut self) {
        self.put("endInsert".into());
    }
    fn begin_remove_rows(&mut self, first: usize, last: usize) {
        self.put(format!("beginRemove({first},{last})"));
    }
    fn end_remove_rows(&mut self) {
        self.put("endRemove".into());
    }
    fn data_changed(&mut self, first: usize, last: usize) {
        self.put(format!("dataChanged({first},{last})"));
    }
    fn begin_reset(&mut self) {
        self.put("beginReset".into());
    }
    fn end_reset(&mut self) {
        self.put("endReset".into());
    }
    fn signal(&mut self, signal: BaseSignal) {
        self.put(format!("{signal:?}"));
    }
    fn page_signal(&mut self, name: &str) {
        self.put(format!("page|{}", name.replace(TEXT_SEPARATOR, "|")));
    }
    fn notify(&mut self, title: &str, text: &str) {
        self.put(format!("notify|{title}|{text}"));
    }
}

/// The backend the Qt model has: the golden tests' fake, sending into the queue.
struct QBackend {
    k: KFake,
    queue: EventQueue,
}

impl crate::binding_pages::control_layout::ProfileAccess for QBackend {
    forward_profile!(k);
}

impl KeyboardEnv for QBackend {
    fn layout(&self) -> KeyLayout {
        self.k.layout()
    }
    fn friendly_name_for(&self, ident: i64) -> String {
        self.k.friendly_name_for(ident)
    }
    fn friendly_name(&self, ident: i64) -> String {
        self.k.friendly_name(ident)
    }
    fn held_names(&self) -> Vec<(String, String)> {
        self.k.held_names()
    }
    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        self.k.set_pending(layout, names);
    }
    fn profile_codes(&self) -> Vec<Code> {
        self.k.profile_codes()
    }
    fn key_name(&self, code: Code) -> String {
        self.k.key_name(code)
    }
    fn virtual_code(&self, code: Code) -> Option<i64> {
        self.k.virtual_code(code)
    }
}

impl KeyboardBackend for QBackend {
    fn event(&self, event: &Event) {
        self.queue.event(event);
        if *event == Event::GroupsChanged {
            self.queue.page_signal("keyGroupsChanged");
        }
    }
    fn rows_changed(&self, change: RowChange) {
        self.queue.rows(change);
    }
    fn keyboard_event(&self, event: &KeyboardEvent) {
        Hooks {
            queue: self.queue.clone(),
            follow: self.k.follow.get(),
        }
        .keyboard_event(event);
    }
    fn guid_text(&self) -> String {
        self.k.guid_text()
    }
    fn item_note(&self, real: Option<&InputKey>) -> String {
        self.k.item_note(real)
    }
    fn follow_state(&self) -> FollowState {
        self.k.follow.get()
    }
}

/// What the model's key events use (the options are the test's cell).
struct Hooks {
    queue: EventQueue,
    follow: FollowState,
}

impl KeyHooks for Hooks {
    fn keyboard_event(&self, event: &KeyboardEvent) {
        match event {
            KeyboardEvent::StampChanged => self.queue.page_signal("stampChanged"),
            KeyboardEvent::FollowInput(key) => self.queue.page_signal_text("followInput", key),
        }
    }
    fn follow_state(&self) -> FollowState {
        self.follow
    }
}

struct SharedHooks {
    queue: EventQueue,
    follow: Rc<Cell<FollowState>>,
}

impl KeyHooks for SharedHooks {
    fn keyboard_event(&self, event: &KeyboardEvent) {
        Hooks {
            queue: self.queue.clone(),
            follow: self.follow.get(),
        }
        .keyboard_event(event);
    }
    fn follow_state(&self) -> FollowState {
        self.follow.get()
    }
}

fn setup() -> Value {
    let g: Value = serde_json::from_str(include_str!("../keyboard_layout/testdata/golden.json"))
        .expect("golden.json");
    g["scenarios"][2]["setup"].clone()
}

struct Rig {
    core: Rc<KeyboardCore<QBackend>>,
    sink: RecSink,
    follow: Rc<Cell<FollowState>>,
}

fn rig_with(k: KFake) -> Rc<Rig> {
    let queue = EventQueue::new();
    let follow = Rc::new(Cell::new(FollowState {
        input_highlighting: true,
        suspended: false,
        runtime_active: false,
    }));
    k.follow.set(follow.get());
    let hooks = Rc::new(SharedHooks {
        queue: queue.clone(),
        follow: follow.clone(),
    });
    let core = Rc::new(KeyboardCore::new(
        QBackend {
            k,
            queue: queue.clone(),
        },
        queue,
        hooks,
        crate::binding_pages::keyboard_layout::KeyLive::new(),
    ));
    let rig = Rc::new(Rig {
        core,
        sink: RecSink::default(),
        follow,
    });
    // The first rebuild (the base's `install`).
    let mut sink = rig.sink.clone();
    rig.core.driver.call(BaseCall::Rebuild, &mut sink);
    rig.sink.take();
    rig
}

fn log() -> Log {
    Rc::new(RefCell::new(Vec::new()))
}

fn plain() -> Rc<Rig> {
    rig_with(KFake::new(&setup(), log()))
}

const A: i64 = 30;

#[test]
fn a_press_counts_at_once_and_follows_once() {
    let rig = plain();
    // The row asks for its tint once (liveIndex), as the rebuild did.
    assert!(!rig.core.live.is_empty());
    let mut sink = rig.sink.clone();
    rig.core.on_key(&mut sink, Some(A), true, false);
    assert_eq!(
        rig.sink.take(),
        ["page|stampChanged", "page|followInput|parent:button:30"]
    );
    assert_eq!(rig.core.live.stamp(), 1);
    let index = (0..rig.core.live.len() as i64)
        .find(|i| rig.core.live.value_at(*i) > 0.5)
        .expect("a held key");
    assert_eq!(rig.core.live.kind_at(index), "button");
    // Held: the same press again is no new press.
    rig.core.on_key(&mut sink, Some(A), true, false);
    assert_eq!(rig.sink.take(), ["page|stampChanged"]);
    // Released: stamp only; a synthetic press: stamp only; Run holds highlighting: stamp only.
    rig.core.on_key(&mut sink, Some(A), false, false);
    assert_eq!(rig.sink.take(), ["page|stampChanged"]);
    rig.core.on_key(&mut sink, Some(A), true, true);
    assert_eq!(rig.sink.take(), ["page|stampChanged"]);
    rig.core.on_key(&mut sink, Some(A), false, false);
    rig.sink.take();
    let mut held = rig.follow.get();
    held.runtime_active = true;
    rig.follow.set(held);
    rig.core.on_key(&mut sink, Some(A), true, false);
    assert_eq!(rig.sink.take(), ["page|stampChanged"]);
    assert_eq!(rig.core.live.stamp(), 6);
}

#[test]
fn a_key_that_is_not_a_row_or_not_a_key_is_ignored() {
    let rig = plain();
    let mut sink = rig.sink.clone();
    rig.core.on_key(&mut sink, Some(999), true, false);
    rig.core.on_key(&mut sink, None, true, false);
    assert!(rig.sink.take().is_empty());
    assert_eq!(rig.core.live.stamp(), 0);
}

#[test]
fn a_key_during_a_write_is_counted_now_and_sent_with_the_steps_events() {
    // The page writes (Add Key lists the key: set_pending); a press arrives inside the write.
    let held: Rc<RefCell<Option<Rc<Rig>>>> = Rc::default();
    let nested = RecSink::default();
    let mut k = KFake::new(&setup(), log());
    let (h, n) = (held.clone(), nested.clone());
    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
    let s = seen.clone();
    k.on_write = Some(Box::new(move || {
        let rig = h.borrow().clone().expect("rig");
        let mut sink = n.clone();
        rig.core.on_key(&mut sink, Some(A), true, false);
        // Counted at once, inside the step ...
        s.borrow_mut()
            .push(format!("stamp={}", rig.core.live.stamp()));
    }));
    let rig = rig_with(k);
    *held.borrow_mut() = Some(rig.clone());
    let mut sink = rig.sink.clone();
    let key = rig.core.add_key(&mut sink, &[100, 0], "Default");
    assert_eq!(key, "parent:button:100");
    // ... and nothing was sent from inside the step (the engine was borrowed) ...
    assert!(nested.take().is_empty());
    assert_eq!(*seen.borrow(), ["stamp=1"]);
    // ... the signals came with the step's own, once, in the order they were made.
    let lines = rig.sink.take();
    let count = |what: &str| lines.iter().filter(|l| l.starts_with(what)).count();
    assert_eq!(count("page|stampChanged"), 1, "{lines:?}");
    assert_eq!(count("page|followInput|parent:button:30"), 1, "{lines:?}");
    let at = |what: &str| lines.iter().position(|l| l.starts_with(what)).unwrap();
    assert!(
        at("page|stampChanged") < at("page|followInput"),
        "{lines:?}"
    );
    assert!(lines.iter().any(|l| l == "Revision"), "{lines:?}");
    // The page is usable afterwards.
    rig.core.on_key(&mut sink, Some(A), false, false);
    assert_eq!(rig.sink.take(), ["page|stampChanged"]);
}

#[test]
fn a_replaced_layout_during_a_write_reloads_the_store_and_skips_only_the_rebuild() {
    // The old program: the listener loads the store at once (in the middle of the write); the model's
    // re-read is skipped by writing, so the Undo step stays.
    let held: Rc<RefCell<Option<Rc<Rig>>>> = Rc::default();
    let nested = RecSink::default();
    let mut k = KFake::new(&setup(), log());
    let other = k.other_layout.clone();
    let (h, n) = (held.clone(), nested.clone());
    k.on_write = Some(Box::new(move || {
        // Another writer's file now holds group Z; the notice comes inside the write.
        *other.borrow_mut() = Some(read_layout(&serde_json::json!({
            "groups": ["Z"], "order": ["key:57"], "group_of": {}
        })));
        let rig = h.borrow().clone().expect("rig");
        let mut sink = n.clone();
        rig.core.pending_reloaded(&mut sink);
    }));
    let rig = rig_with(k);
    *held.borrow_mut() = Some(rig.clone());
    let mut sink = rig.sink.clone();
    rig.core.add_key(&mut sink, &[100, 0], "Default");
    // The notice sent nothing and made no step; the write is one Undo step, kept.
    assert!(nested.take().is_empty());
    assert!(rig.core.driver.read(|e| e.can_undo()).unwrap());
    // The store read the other layout in the middle of the write ...
    let names =
        |rig: &Rig| -> Vec<String> { rig.core.driver.read(|e| e.page.group_names()).unwrap() };
    assert_eq!(names(&rig), ["Z"]);
    assert_eq!(rig.core.driver.shown_rows(), rig.core.driver.engine_rows());
    // ... and the next notice (nothing running) rebuilds and forgets the Keyboard's layout
    // steps (06 S83). The Add Key step also made the key's input, and the one list keeps a
    // step's profile part when its layout part goes: its Undo takes the input back and leaves
    // the other writer's layout as it is.
    rig.sink.take();
    rig.core.pending_reloaded(&mut sink);
    assert!(rig.sink.take().iter().any(|l| l == "Revision"));
    assert_eq!(rig.core.driver.shown_rows(), rig.core.driver.engine_rows());
    let has_input = |rig: &Rig| -> bool {
        rig.core
            .driver
            .read(|e| {
                let guid = e.page.device_guid();
                let key = crate::binding_pages::keyboard_layout::key_id(100, false);
                let kind = gremlin_core::event::InputType::Keyboard;
                e.page.find_input(&guid, kind, key, "Default").is_some()
            })
            .unwrap()
    };
    assert!(has_input(&rig));
    assert!(rig.core.driver.read(|e| e.can_undo()).unwrap());
    rig.core.driver.call(BaseCall::Undo, &mut sink);
    assert!(!has_input(&rig));
    assert_eq!(names(&rig), ["Z"]);
    assert!(!rig.core.driver.read(|e| e.can_undo()).unwrap());
    assert_eq!(rig.core.driver.shown_rows(), rig.core.driver.engine_rows());
}

#[test]
fn a_dropped_layout_is_read_again() {
    let k = KFake::new(&setup(), log());
    // Unsaved changes held: group Fn only, key 57 first.
    *k.pending.borrow_mut() = Some(read_layout(&serde_json::json!({
        "groups": ["Fn"], "order": ["key:57", "key:30"], "group_of": {"key:30": "Fn"}
    })));
    let rig = rig_with(k);
    let titles = |rig: &Rig| -> Vec<String> {
        rig.core
            .driver
            .read(|e| e.groups())
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["name"].as_str().unwrap().to_owned())
            .collect()
    };
    // A new model reads what the store holds, not the file's groups.
    assert_eq!(titles(&rig), ["", "Fn"]);
}

#[test]
fn the_notice_rebuilds_from_the_store() {
    let held: Rc<RefCell<Option<Rc<Rig>>>> = Rc::default();
    let rig = plain();
    *held.borrow_mut() = Some(rig.clone());
    assert_eq!(
        rig.core
            .driver
            .read(|e| e.groups())
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut sink = rig.sink.clone();
    rig.core.pending_reloaded(&mut sink);
    // The same layout again: rows and groups as they were, and a revision signal went out.
    assert_eq!(rig.core.driver.shown_rows(), rig.core.driver.engine_rows());
    assert_eq!(
        rig.core
            .driver
            .read(|e| e.groups())
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        3
    );
}
