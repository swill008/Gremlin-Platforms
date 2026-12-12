// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device page under the Qt driver (H24 part b): the races the QObject has to
//! survive, made deterministic by a hook that runs inside the step. A change notice from the
//! program that arrives while the page writes is skipped (Python's `_writing`); an input event
//! that arrives while a step runs is parked and applied when that step's rebuild ends; the
//! axis timer and the events reach the sink in order, after the borrow.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use serde_json::Value;

use super::*;
use crate::binding_pages::qt_base::{
    BaseCall, BaseSignal, Call, Driver, EventQueue, LayoutDriver, QtSink,
};

type Hook = Rc<RefCell<Option<Box<dyn FnMut()>>>>;

/// The fake Logical Device backend with the engine's stream going into a queue and a hook that
/// runs where the program's `logicalDeviceModified` signal is emitted.
struct Racy {
    inner: Fake,
    queue: EventQueue,
    hook: Hook,
}

impl ProfileAccess for Racy {
    forward_profile!(inner);
}

impl Page for Racy {
    fn event(&self, event: &CEvent) {
        self.queue.event(event);
    }
    fn rows_changed(&self, change: crate::binding_pages::control_layout::RowChange) {
        self.queue.rows(change);
    }
    fn device_guid(&self) -> String {
        self.inner.device_guid()
    }
    fn identifier(&self, kind: InputType, id: i64) -> String {
        self.inner.identifier(kind, id)
    }
    fn emit_store_changed(&mut self) {
        self.inner.emit_store_changed();
        let hook = self.hook.borrow_mut().take();
        if let Some(mut hook) = hook {
            hook();
            *self.hook.borrow_mut() = Some(hook);
        }
    }
    fn memento(&self) -> Value {
        self.inner.memento()
    }
    fn restore_memento(&mut self, m: &Value) -> Res<()> {
        self.inner.restore_memento(m)
    }
    fn group_names(&self) -> Vec<String> {
        self.inner.group_names()
    }
    fn ordered(&self) -> Vec<Item> {
        self.inner.ordered()
    }
    fn exists(&self, identifier: &str) -> bool {
        self.inner.exists(identifier)
    }
    fn item(&self, identifier: &str) -> Option<Item> {
        self.inner.item(identifier)
    }
    fn ensure_group(&mut self, name: &str) -> Res<()> {
        self.inner.ensure_group(name)
    }
    fn rename_group(&mut self, old: &str, new: &str) -> Res<()> {
        self.inner.rename_group(old, new)
    }
    fn delete_group(&mut self, name: &str) -> Res<()> {
        self.inner.delete_group(name)
    }
    fn place(&mut self, identifier: &str, group: Option<&str>, before: Option<&str>) -> Res<()> {
        self.inner.place(identifier, group, before)
    }
    fn move_group_before(&mut self, name: &str, before: Option<&str>) -> Res<()> {
        self.inner.move_group_before(name, before)
    }
    fn sort_within(&mut self, how: &str) -> Res<()> {
        self.inner.sort_within(how)
    }
    fn sort_groups(&mut self) -> Res<()> {
        self.inner.sort_groups()
    }
    fn set_user_label(&mut self, identifier: &str, text: &str) -> Res<()> {
        self.inner.set_user_label(identifier, text)
    }
    fn delete(&mut self, identifier: &str) -> Res<()> {
        self.inner.delete(identifier)
    }
    fn set_hide_system(&mut self, identifier: &str, hide: bool) {
        self.inner.set_hide_system(identifier, hide);
    }
}

impl LogicalBackend for Racy {
    fn logical_event(&self, event: &LogicalEvent) {
        match event {
            LogicalEvent::StampChanged => self.queue.page_signal("stampChanged"),
            LogicalEvent::FollowInput(key) => self.queue.page_signal(&format!("followInput|{key}")),
            LogicalEvent::AxisTimerStarted => self.queue.page_signal("axisTimerStarted"),
        }
    }
    fn links_for(&self, kind: InputType, id: i64) -> Vec<LinkSource> {
        self.inner.links_for(kind, id)
    }
    fn link_record(&self, source: &LinkSource, op: &str) -> Value {
        self.inner.link_record(source, op)
    }
    fn add_link(&mut self, record: &Value) -> bool {
        self.inner.add_link(record)
    }
    fn remove_link(&mut self, record: &Value) -> bool {
        self.inner.remove_link(record)
    }
    fn detach_links(&mut self, kind: InputType, id: i64) -> Vec<Value> {
        self.inner.detach_links(kind, id)
    }
    fn device_name(&self, guid: &str) -> String {
        self.inner.device_name(guid)
    }
    fn key_name(&self, scan: i64, extended: bool) -> Option<String> {
        self.inner.key_name(scan, extended)
    }
    fn action_exists(&self, id: &str) -> bool {
        self.inner.action_exists(id)
    }
    fn set_axis_mode(&mut self, id: &str, mode: &str) -> Res<()> {
        self.inner.set_axis_mode(id, mode)
    }
    fn set_axis_scaling(&mut self, id: &str, scale: f64) {
        self.inner.set_axis_scaling(id, scale);
    }
    fn set_button_inverted(&mut self, id: &str, inverted: bool) {
        self.inner.set_button_inverted(id, inverted);
    }
    fn create_many(&mut self, kind: InputType, count: i64, group: &str, name: &str) -> Res<()> {
        self.inner.create_many(kind, count, group, name)
    }
    fn assign_modules(&self) -> Vec<AssignModule> {
        self.inner.assign_modules()
    }
    fn keyboard_keys(&self) -> Vec<KeyInfo> {
        self.inner.keyboard_keys()
    }
    fn osc_rows(&self) -> Vec<OscRow> {
        self.inner.osc_rows()
    }
    fn osc_uid_of(&self, kind: InputType, id: &SrcId) -> Option<String> {
        self.inner.osc_uid_of(kind, id)
    }
    fn is_osc(&self, guid: &str) -> bool {
        self.inner.is_osc(guid)
    }
    fn keyboard_guid(&self) -> String {
        self.inner.keyboard_guid()
    }
    fn follow_state(&self) -> FollowState {
        self.inner.follow_state()
    }
}

type RacyDriver = Driver<LogicalPage<Racy>>;

/// What the Qt object was told, in order.
#[derive(Default)]
struct Rec(Rc<RefCell<Vec<String>>>);

impl Rec {
    fn put(&self, line: &str) {
        self.0.borrow_mut().push(line.to_owned());
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

impl QtSink for Rec {
    fn begin_insert_rows(&mut self, f: usize, l: usize) {
        self.put(&format!("beginInsert({f},{l})"));
    }
    fn end_insert_rows(&mut self) {
        self.put("endInsert");
    }
    fn begin_remove_rows(&mut self, f: usize, l: usize) {
        self.put(&format!("beginRemove({f},{l})"));
    }
    fn end_remove_rows(&mut self) {
        self.put("endRemove");
    }
    fn data_changed(&mut self, f: usize, l: usize) {
        self.put(&format!("dataChanged({f},{l})"));
    }
    fn begin_reset(&mut self) {
        self.put("beginReset");
    }
    fn end_reset(&mut self) {
        self.put("endReset");
    }
    fn signal(&mut self, signal: BaseSignal) {
        self.put(&format!("{signal:?}"));
    }
    fn page_signal(&mut self, name: &str) {
        self.put(&format!("page:{name}"));
    }
    fn notify(&mut self, title: &str, text: &str) {
        self.put(&format!("notify|{title}|{text}"));
    }
    fn actions_changed(&mut self) {
        self.put("actionsChanged");
    }
    fn make_pane_model(&mut self) -> usize {
        0
    }
    fn drop_pane_model(&mut self, _model: usize) {}
}

struct Rig {
    driver: Rc<RacyDriver>,
    hook: Hook,
    parked: Rc<RefCell<VecDeque<InputEvent>>>,
}

fn rig() -> Rig {
    let g = golden();
    let setup = g["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "live_tint_and_follow")
        .unwrap()["setup"]
        .clone();
    let queue = EventQueue::new();
    let hook: Hook = Rc::default();
    let log: Log = Rc::default();
    let page = LogicalPage::new(Racy {
        inner: Fake::new(&setup, log),
        queue: queue.clone(),
        hook: hook.clone(),
    });
    let parked = page.parked_inputs();
    let driver = Rc::new(Driver::new(ControlLayout::new(page), queue));
    let mut sink = Rec::default();
    driver.call(BaseCall::Rebuild, &mut sink);
    Rig {
        driver,
        hook,
        parked,
    }
}

fn press(id: i64, pressed: bool) -> InputEvent {
    InputEvent {
        same_device: true,
        event_type: InputType::JoystickButton,
        identifier: id,
        axis_value: None,
        is_pressed: pressed,
        hat_centered: true,
        synthetic: false,
    }
}

fn count(lines: &[String], what: &str) -> usize {
    lines.iter().filter(|l| l.as_str() == what).count()
}

#[test]
fn a_store_change_notice_during_a_write_is_skipped_and_later_ones_rebuild() {
    let rig = rig();
    let seen = Rec::default();
    // The program's `logicalDeviceModified` reaches this page inside its own write.
    let driver = rig.driver.clone();
    *rig.hook.borrow_mut() = Some(Box::new(move || {
        let mut inner = Rec::default();
        driver.call(BaseCall::OnExternal, &mut inner);
        assert!(inner.take().is_empty(), "the notice did something");
    }));
    let mut sink = Rec(seen.0.clone());
    rig.driver.call(
        BaseCall::SetUserName("parent:button:1".into(), "Trigger".into()),
        &mut sink,
    );
    let lines = seen.take();
    // One rebuild (the write's), not two.
    assert_eq!(count(&lines, "Revision"), 1, "{lines:?}");
    assert_eq!(rig.driver.shown_rows(), rig.driver.engine_rows());
    // After the step a notice rebuilds again.
    *rig.hook.borrow_mut() = None;
    rig.driver.call(BaseCall::OnExternal, &mut sink);
    assert_eq!(count(&seen.take(), "Revision"), 1);
}

#[test]
fn an_input_event_during_a_step_is_parked_and_applied_when_the_rebuild_ends() {
    let rig = rig();
    let mut sink = Rec::default();
    let stamp = |d: &RacyDriver| d.read(|e| e.page.stamp()).unwrap();
    assert_eq!(stamp(&rig.driver), 0);
    let driver = rig.driver.clone();
    let parked = rig.parked.clone();
    *rig.hook.borrow_mut() = Some(Box::new(move || {
        let mut inner = Rec::default();
        let applied = driver.step("_on_input", Call::Notice, &mut inner, |e| {
            e.page.on_input(&press(1, true));
        });
        // The model parks it when the step was skipped.
        assert!(applied.is_none());
        parked.borrow_mut().push_back(press(1, true));
    }));
    let seen = Rec(sink.0.clone());
    rig.driver.call(
        BaseCall::SetUserName("parent:button:1".into(), "Trigger".into()),
        &mut sink,
    );
    let lines = seen.take();
    assert!(rig.parked.borrow().is_empty(), "still parked");
    assert_eq!(stamp(&rig.driver), 1);
    // The tint is in the page, and its stamp change was sent after the write's signals.
    let at = |what: &str| lines.iter().position(|l| l == what).unwrap();
    assert!(at("page:stampChanged") > at("Revision"), "{lines:?}");
    let live = rig
        .driver
        .read(|e| e.page.live_value_of(InputType::JoystickButton, 1))
        .unwrap();
    assert!((live - 1.0).abs() < f64::EPSILON);
}

#[test]
fn parked_events_apply_in_order_before_the_next_event() {
    let rig = rig();
    let mut sink = Rec::default();
    rig.parked.borrow_mut().push_back(press(1, true));
    rig.parked.borrow_mut().push_back(press(1, false));
    rig.driver.step("_on_input", Call::Notice, &mut sink, |e| {
        e.page.on_input(&press(1, true));
    });
    // Three events, three stamps; the last value wins.
    assert_eq!(rig.driver.read(|e| e.page.stamp()).unwrap(), 3);
    let live = rig
        .driver
        .read(|e| e.page.live_value_of(InputType::JoystickButton, 1))
        .unwrap();
    assert!((live - 1.0).abs() < f64::EPSILON);
    assert!(rig.parked.borrow().is_empty());
}

#[test]
fn a_press_sends_follow_input_after_the_stamp_and_an_axis_waits_for_its_timer() {
    let rig = rig();
    let mut sink = Rec::default();
    rig.driver
        .call(BaseCall::SetMode("Default".into()), &mut sink);
    let seen = Rec(sink.0.clone());
    seen.take();
    rig.driver.step("_on_input", Call::Notice, &mut sink, |e| {
        e.page.on_input(&press(1, true));
    });
    let lines = seen.take();
    assert_eq!(lines[0], "page:stampChanged", "{lines:?}");
    assert_eq!(lines[1], "page:followInput|parent:button:1", "{lines:?}");
    // An axis: the timer starts once, the stamp waits for it.
    let axis = |v: f64| InputEvent {
        event_type: InputType::JoystickAxis,
        axis_value: Some(v),
        ..press(1, false)
    };
    for v in [0.1, 0.2] {
        rig.driver.step("_on_input", Call::Notice, &mut sink, |e| {
            e.page.on_input(&axis(v));
        });
    }
    let lines = seen.take();
    assert_eq!(lines, ["page:axisTimerStarted"], "{lines:?}");
    rig.driver.step("_bump", Call::Notice, &mut sink, |e| {
        e.page.axis_timer_fired();
    });
    assert_eq!(seen.take(), ["page:stampChanged"]);
}
