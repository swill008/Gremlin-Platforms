// SPDX-License-Identifier: GPL-3.0-only

//! The queue and bracket rules of the pages' shared Qt side, with a fake sink that checks every
//! bracket against the row count the model reports at that moment.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{json, Value};

use super::*;
use crate::binding_pages::control_layout::{ControlLayout, ProfileAccess, USER_ROLE};
use crate::binding_pages::testkit::FakePage;

type TestDriver = Driver<MemoryPage<FakePage>>;
type Hook = Box<dyn FnMut(&Rc<TestDriver>)>;

/// Records what the Qt object was told, with the model's row count at each bracket.
struct Sink {
    driver: Rc<TestDriver>,
    lines: Rc<RefCell<Vec<String>>>,
    /// Called on `revisionChanged` (a QML handler calling back into the model).
    on_revision: Option<Hook>,
}

impl Sink {
    fn new(driver: &Rc<TestDriver>) -> Self {
        Self {
            driver: driver.clone(),
            lines: Rc::default(),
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
        self.put(format!("{signal:?}"));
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
    // The place's backend (B1): a layout the list puts back goes into the page's saved slot.
    let saved: Arc<Mutex<Vec<Value>>> = Arc::default();
    let kept = Arc::clone(&saved);
    *profile.restore_hook.borrow_mut() = Some(Box::new(move |layout: &Value| {
        kept.lock().unwrap().push(layout.clone());
    }));
    let mut page = MemoryPage::new(profile, queue.clone(), "G-1", &["Grip".into()], &items());
    page.saved = saved;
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
    assert_eq!(&lines[2..], ["Revision", "Groups", "Selection"]);
    same_rows(&d);
    // data() reads the shown rows by role id (UserRole + 1 + index).
    let key = USER_ROLE + 2;
    assert_eq!(d.data(0, key), Some(json!("group:")));
    assert_eq!(d.data(n as i64, key), None);
    assert_eq!(d.role_names()[0], "rowKind");
    // 31 base roles (16 S124 takes sequenceIndex, cantSend and bindingTargets; paths and hover
    // come, 16 S116-S121), then the page's own.
    assert_eq!(d.role_names().len(), 31);
    assert_eq!(d.role_names()[29..31], ["paths", "hover"]);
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
    assert_eq!(&lines[3..], ["Revision", "Groups", "Selection"]);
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
    let rev = all.iter().position(|l| l == "Revision").unwrap();
    assert_eq!(all[rev + 1], "Groups");
    assert_eq!(all[rev + 2], "Selection");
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
        // A slot (logged) and a notice (silent) both do nothing.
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
    assert_eq!(d.shown_rows(), rows);
    assert!(d.queue.is_empty());
}

/// B1: an Undo made in another window writes the page's layout into the place's saved layout
/// and sends the redraw notice; the loaded page is woken and reads it at `RestoreQueued`. A
/// page that unloaded (its driver dropped) is no longer woken. Fails on today's code: the page
/// owned the restore (a mailbox that died with the page), and there was no notice.
#[test]
fn a_restore_from_the_editors_undo_waits_for_the_wake() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = Arc::clone(&count);
    d.set_restore_wake(Some(Arc::new(move || {
        seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    })));
    d.call(BaseCall::AddGroup("Hat".into()), &mut sink);
    let with_hat = d.read(|e| e.page.groups.clone()).unwrap();
    assert_eq!(with_hat, ["Grip", "Hat"]);
    // The editor's Ctrl+Z: the one list plays the page step through the place's backend.
    let played = d.step("editor", Call::Slot, &mut sink, |e| e.page.profile.undo());
    assert!(matches!(played, Some(Ok(Some(_)))), "{played:?}");
    assert_eq!(
        count.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the page was woken"
    );
    assert_eq!(
        d.read(|e| e.page.groups.clone()).unwrap(),
        with_hat,
        "nothing put back before the wake's call"
    );
    d.call(BaseCall::RestoreQueued, &mut sink);
    assert_eq!(d.read(|e| e.page.groups.clone()).unwrap(), ["Grip"]);
    same_rows(&d);
    // The page unloads: its driver goes, and the notice no longer wakes it.
    let notice = d.read(|e| e.page.profile.redraw.clone()).unwrap();
    assert_eq!(notice.listeners(), 1);
    drop(sink);
    drop(d);
    assert_eq!(
        notice.listeners(),
        0,
        "a page that unloaded stopped listening"
    );
}

/// 16 S149, 3.16: the row calls reach the engine through the base, by row index.
#[test]
fn the_row_calls_take_a_row_index() {
    let d = driver();
    let mut sink = Sink::new(&d);
    d.call(BaseCall::Rebuild, &mut sink);
    let row = d
        .read(|e| e.rows().iter().position(|r| r.row_kind == "parent"))
        .unwrap()
        .unwrap() as i64;
    let shown = d.call(BaseCall::EditInFlow(row), &mut sink);
    let shown: Value = serde_json::from_str(shown.as_str().unwrap()).unwrap();
    assert_eq!(shown["mode"], json!("Default"));
    assert_eq!(d.call(BaseCall::EditInFlow(-1), &mut sink), json!(""));
    assert_eq!(
        d.call(BaseCall::EditInFlow(0), &mut sink),
        json!(""),
        "a group row"
    );
    let kinds = d.call(BaseCall::InsertKinds(row), &mut sink);
    assert!(kinds.as_str().unwrap().contains("\"quick\""));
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
    assert_eq!(state["undo"]["can_undo"], json!(false));
}
