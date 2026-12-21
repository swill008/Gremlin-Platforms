// SPDX-License-Identifier: GPL-3.0-only

//! The queue and bracket rules of the pages' shared Qt side, with a fake sink that checks every
//! bracket against the row count the model reports at that moment.

use std::cell::RefCell;
use std::rc::Rc;

use gremlin_core::event::InputType;
use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::{parent_key, ControlLayout, USER_ROLE};
use crate::binding_pages::testkit::FakePage;

type TestDriver = Driver<MemoryPage<FakePage>>;
type Hook = Box<dyn FnMut(&Rc<TestDriver>)>;

/// Records what the Qt object was told, with the model's row count at each bracket.
struct Sink {
    driver: Rc<TestDriver>,
    lines: Rc<RefCell<Vec<String>>>,
    next_pane: usize,
    /// Called on `revisionChanged` (a QML handler calling back into the model).
    on_revision: Option<Hook>,
}

impl Sink {
    fn new(driver: &Rc<TestDriver>) -> Self {
        Self {
            driver: driver.clone(),
            lines: Rc::default(),
            next_pane: 100,
            on_revision: None,
        }
    }
    fn put(&self, line: String) {
        self.lines.borrow_mut().push(line);
    }
    fn count(&self) -> usize {
        self.driver.row_count()
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.lines.borrow_mut())
    }
}

impl QtSink for Sink {
    fn begin_insert_rows(&mut self, first: usize, last: usize) {
        self.put(format!("beginInsert({first},{last}) n={}", self.count()));
    }
    fn end_insert_rows(&mut self) {
        self.put(format!("endInsert n={}", self.count()));
    }
    fn begin_remove_rows(&mut self, first: usize, last: usize) {
        self.put(format!("beginRemove({first},{last}) n={}", self.count()));
    }
    fn end_remove_rows(&mut self) {
        self.put(format!("endRemove n={}", self.count()));
    }
    fn data_changed(&mut self, first: usize, last: usize) {
        self.put(format!("dataChanged({first},{last}) n={}", self.count()));
    }
    fn begin_reset(&mut self) {
        self.put(format!("beginReset n={}", self.count()));
    }
    fn end_reset(&mut self) {
        self.put(format!("endReset n={}", self.count()));
    }
    fn signal(&mut self, signal: BaseSignal) {
        self.put(format!("{signal:?} pane={}", self.driver.pane_model()));
        if signal == BaseSignal::Revision {
            if let Some(mut hook) = self.on_revision.take() {
                hook(&self.driver);
                self.on_revision = Some(hook);
            }
        }
    }
    fn page_signal(&mut self, name: &str) {
        self.put(format!("page:{name}"));
    }
    fn notify(&mut self, title: &str, text: &str) {
        self.put(format!("notify|{title}|{text}"));
    }
    fn actions_changed(&mut self) {
        self.put("actionsChanged".into());
    }
    fn make_pane_model(&mut self) -> usize {
        self.next_pane += 1;
        self.put(format!("makePane -> {}", self.next_pane));
        self.next_pane
    }
    fn drop_pane_model(&mut self, model: usize) {
        self.put(format!("dropPane({model})"));
    }
}

fn items() -> Value {
    json!([
        {"kind": "button", "id": 1, "system_name": "Button 1"},
        {"kind": "button", "id": 2, "system_name": "Button 2", "group": "Grip"},
        {"kind": "axis", "id": 1, "system_name": "X Axis"},
    ])
}

fn driver() -> Rc<TestDriver> {
    let queue = EventQueue::new();
    let profile = FakePage::new(&json!({"guid": "G-1"}), Rc::default());
    let page = MemoryPage::new(profile, queue.clone(), "G-1", &["Grip".into()], &items());
    Rc::new(Driver::new(ControlLayout::new(page), queue))
}

fn same_rows(d: &TestDriver) {
    assert_eq!(d.shown_rows(), d.engine_rows());
}

#[test]
fn the_first_rebuild_inserts_the_rows_inside_one_bracket() {
    let d = driver();
    let mut sink = Sink::new(&d);
    assert_eq!(d.row_count(), 0);
    d.call(BaseCall::Rebuild, &mut sink);
    let lines = sink.take();
    let n = d.row_count();
    assert!(n > 0);
    assert_eq!(lines[0], format!("beginInsert(0,{}) n=0", n - 1));
    assert_eq!(lines[1], format!("endInsert n={n}"));
    assert_eq!(
        &lines[2..],
        ["Revision pane=0", "Groups pane=0", "Selection pane=0"]
    );
    same_rows(&d);
    // data() reads the shown rows by role id (UserRole + 1 + index).
    let key = USER_ROLE + 2;
    assert_eq!(d.data(0, key), Some(json!("group:")));
    assert_eq!(d.data(n as i64, key), None);
    assert_eq!(d.role_names()[0], "rowKind");
    assert_eq!(d.role_names().len(), 32);
}

#[test]
fn a_slot_sends_its_events_in_order_after_the_engine_is_released() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let before = d.row_count();
    d.call(BaseCall::AddGroup("Hat".into()), &mut sink);
    let lines = sink.take();
    // The store-changed signal first, then the new group row, then the base signals.
    assert_eq!(lines[0], "page:storeChanged");
    assert!(lines[1].starts_with("beginInsert(") && lines[1].ends_with(&format!("n={before}")));
    assert_eq!(lines[2], format!("endInsert n={}", before + 1));
    assert_eq!(
        &lines[3..],
        ["Revision pane=0", "Groups pane=0", "Selection pane=0"]
    );
    assert_eq!(d.property(BaseProperty::CanUndo), json!(true));
    same_rows(&d);
    // Undo takes the row away with a remove bracket.
    d.call(BaseCall::Undo, &mut sink);
    let lines = sink.take();
    assert!(lines.iter().any(|l| l.starts_with("beginRemove(")));
    assert_eq!(d.row_count(), before);
    same_rows(&d);
}

#[test]
fn a_handler_calling_back_during_delivery_is_run_and_keeps_the_order() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let lines = sink.lines.clone();
    let mut once = true;
    sink.on_revision = Some(Box::new(move |driver| {
        if std::mem::take(&mut once) {
            let mut inner = Sink::new(driver);
            inner.lines = lines.clone();
            driver.call(BaseCall::AddGroup("Inner".into()), &mut inner);
        }
    }));
    d.call(BaseCall::AddGroup("Outer".into()), &mut sink);
    let all = sink.take();
    // The outer step's Revision ran the inner step, which sent the rest of the queue (the
    // outer Groups and Selection) before its own events, so nothing came out of order.
    let rev = all.iter().position(|l| l == "Revision pane=0").unwrap();
    assert_eq!(all[rev + 1], "Groups pane=0");
    assert_eq!(all[rev + 2], "Selection pane=0");
    assert_eq!(all[rev + 3], "page:storeChanged");
    assert_eq!(
        d.read(|e| e.page.groups.clone()).unwrap(),
        ["Grip", "Outer", "Inner"]
    );
    same_rows(&d);
}

#[test]
fn a_call_during_a_step_is_skipped() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let inner = d.clone();
    let got = d.step("outer", Call::Slot, &mut Sink::new(&d), move |_| {
        let mut s = Sink::new(&inner);
        // A slot (logged) and a notice (silent, as the old program's `_writing`) both do nothing.
        let slot = inner.call(BaseCall::AddGroup("Skipped".into()), &mut s);
        let notice = inner.call(BaseCall::OnExternal, &mut s);
        let property = inner.property(BaseProperty::CanUndo);
        (slot, notice, property, s.take())
    });
    let (slot, notice, property, lines) = got.unwrap();
    assert_eq!(
        (slot, notice, property),
        (Value::Null, Value::Null, Value::Null)
    );
    assert!(lines.is_empty());
    assert_eq!(d.read(|e| e.page.groups.clone()).unwrap(), ["Grip"]);
    assert_eq!(d.property(BaseProperty::CanUndo), json!(false));
}

#[test]
fn a_raising_slot_logs_in_its_place_and_returns_its_default() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let rows = d.shown_rows();
    assert_eq!(
        d.call(BaseCall::AddGroup(String::new()), &mut sink),
        Value::Null
    );
    assert_eq!(
        d.call(BaseCall::BeginPane("parent:button:9".into(), 0), &mut sink),
        json!(0)
    );
    assert_eq!(d.shown_rows(), rows);
    assert!(d.queue.is_empty());
}

#[test]
fn the_pane_model_is_made_before_its_signal_and_gone_before_the_close_signal() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let parent = parent_key(InputType::JoystickButton, 1);
    d.call(BaseCall::BeginNewAction(parent), &mut sink);
    let lines = sink.take();
    let made = lines.iter().position(|l| l == "makePane -> 101").unwrap();
    let signal = lines
        .iter()
        .position(|l| l == "PaneModel pane=101")
        .unwrap();
    assert!(made < signal, "{lines:?}");
    assert_eq!(d.pane_model(), 101);
    d.call(BaseCall::EndPane, &mut sink);
    let lines = sink.take();
    let signal = lines.iter().position(|l| l == "PaneModel pane=0").unwrap();
    let dropped = lines.iter().position(|l| l == "dropPane(101)").unwrap();
    assert!(signal < dropped, "{lines:?}");
    assert_eq!(d.pane_model(), 0);
}

#[test]
fn a_row_change_that_does_not_fit_resets_to_the_engine_rows() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    sink.take();
    let n = d.row_count();
    d.queue.rows(RowChange::Removed {
        first: n,
        last: n + 3,
    });
    d.queue.event(&Event::DataChanged(0, 0));
    d.deliver(&mut sink);
    let lines = sink.take();
    assert_eq!(
        lines,
        [
            format!("beginReset n={n}"),
            format!("endReset n={n}"),
            format!("beginReset n={n}"),
            format!("endReset n={n}"),
        ]
    );
    same_rows(&d);
}

#[test]
fn the_layout_state_reads_the_engine() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    let state = d.layout_state();
    assert_eq!(state["mode"], json!("Default"));
    assert_eq!(state["rows"].as_array().unwrap().len(), d.row_count());
    assert_eq!(state["rows"][0]["rowKind"], json!("group"));
    assert_eq!(state["undo"], json!(0));
}

/// A driver that only knows whether its pane has edits.
struct Stub(std::cell::Cell<bool>);

impl LayoutDriver for Stub {
    fn role_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn row_count(&self) -> usize {
        0
    }
    fn data(&self, _row: i64, _role: i32) -> Option<Value> {
        None
    }
    fn call(&self, _call: BaseCall, _sink: &mut dyn QtSink) -> Value {
        Value::Null
    }
    fn property(&self, _property: BaseProperty) -> Value {
        Value::Null
    }
    fn pane_model(&self) -> usize {
        0
    }
    fn layout_state(&self) -> Value {
        Value::Null
    }
    fn pane_has_edits(&self) -> bool {
        self.0.get()
    }
}

/// PLG-PANE-CHECK: any live page's unsaved pane edits show in the one check the plugins ask,
/// and a page that is gone no longer counts. Fails on the old code: no registry of live
/// pages existed (it does not compile there), and the check was never installed, so a plugin's
/// add was never refused for another page's pane.
#[test]
fn any_live_pane_with_edits_is_seen_and_a_gone_page_is_not() {
    let clean = Rc::new(Stub(std::cell::Cell::new(false)));
    let dirty = Rc::new(Stub(std::cell::Cell::new(false)));
    register_live(&(Rc::clone(&clean) as Rc<dyn LayoutDriver>));
    register_live(&(Rc::clone(&dirty) as Rc<dyn LayoutDriver>));
    assert!(!any_pane_has_edits());
    dirty.0.set(true);
    assert!(any_pane_has_edits());
    drop(dirty);
    assert!(
        !any_pane_has_edits(),
        "a dropped page's weak entry counts for nothing"
    );
    // The next registration prunes the dead entry (no leak).
    register_live(&(Rc::clone(&clean) as Rc<dyn LayoutDriver>));
    LIVE_DRIVERS.with(|live| assert!(live.borrow().iter().all(|d| d.strong_count() > 0)));
}
