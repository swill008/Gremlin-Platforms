// SPDX-License-Identifier: GPL-3.0-only

//! Macro's editor on Rust (05; `action_plugins/macro/model.py` before H24 part b, frozen in
//! `action_editors/testdata/frozen_models/macro.py`): `MacroModel`, its step list
//! (`MacroStepList`, Python's `ActionListModel`) and one `MacroStep` object for every step
//! (Python's `JoystickActionModel` ... `RawStepModel`: one type with the properties of all
//! of them; QML reads only its own kind's), on the rules in
//! [`crate::action_editors::r#macro`].
//!
//! The macro's data stays in Python. Each call reads what it needs (the macro's settings
//! and its number of steps, or the one step), runs the rule with nothing borrowed (the
//! editor is taken out of its cell while the rule runs, so a Python read the rule makes
//! never meets a borrow), writes what the rule changed back (`macro_write` / `step_write`:
//! new steps made by Python's own constructors, fields by assignment, then the edit count
//! padded to the rule's `EditNoted` count), then replays the effects in Python's order. List
//! changes happen in the replay, between the list model's begin and end rows calls, as
//! Python's did.
//!
//! Recording: the recorder's state (on or off, the types recorded, each axis's tracker, the
//! time of the last step) lives in the rules. Its listener connections are Python's own
//! (`listener.connect` ... run Python's `connect` with a Python callable, so the connection
//! type is what it was); the callable queues each event to the Qt thread with Python's own
//! `QTimer.singleShot(0)` and the queued call reaches [`qobject::MacroModel::record_event`].
//! Its clocks are read through the backend only where Python read them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QVariant,
};
use serde_json::{json, Map, Value};

use super::{editor_call, emit, json_of, list_of, qobject, Behavior};
use crate::action_editor_backend::macro_tag::{
    MacroInit, MacroSettings, MacroWorld, NewStep, RecordSettings,
};
use crate::action_editor_host::{self as host, Handle, Sink};
use crate::action_editors::r#macro::{
    step_value, Clocks, Event, EventKind, Hat, It, Key, Kind, MacroEditor, Mb, Mode, OscRow, Prop,
    Pv, RecordConfig, Repeat, Step, Sv, World,
};
use crate::action_editors::{Effect, Outcome, SlotError};

// ---- the data as JSON ------------------------------------------------------------------------

fn num(f: f64) -> Value {
    serde_json::Number::from_f64(f).map_or(Value::Null, Value::Number)
}

fn pv_json(v: &Pv) -> Value {
    match v {
        Pv::Bool(b) => json!(b),
        Pv::F(f) => num(*f),
        Pv::Hat(h) => json!({ "hat": h.short() }),
    }
}

fn pv_of(v: &Value) -> Option<Pv> {
    match v {
        Value::Bool(b) => Some(Pv::Bool(*b)),
        Value::Number(n) => Some(Pv::F(n.as_f64()?)),
        Value::Object(m) => Some(Pv::Hat(Hat::from_text(m.get("hat")?.as_str()?).ok()?)),
        _ => None,
    }
}

fn it_of(v: &Value) -> Option<It> {
    It::from_text(v.as_str()?).ok()
}

fn mode_of(v: &Value) -> Option<Mode> {
    Mode::from_text(v.as_str()?).ok()
}

fn key_json(k: Option<&Key>) -> Value {
    k.map_or(Value::Null, |k| json!([k.name, k.scan, k.ext]))
}

fn key_of(v: &Value) -> Option<Key> {
    let a = v.as_array()?;
    Some(Key {
        name: a.first()?.as_str()?.to_owned(),
        scan: u32::try_from(a.get(1)?.as_u64()?).ok()?,
        ext: a.get(2)?.as_bool()?,
    })
}

fn id_json(v: Option<i64>) -> Value {
    v.map_or(Value::Null, Value::from)
}

fn uid_json(v: Option<&String>) -> Value {
    v.map_or(Value::Null, |u| json!(u))
}

/// A step's fields under the Python attribute names (`step_read` gives them, `step_write`
/// and `macro_write` take them).
fn step_json(s: &Step) -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.to_owned(), v);
    };
    match s.kind {
        Kind::Joystick => {
            put("device_guid", json!(s.device_guid));
            put("input_type", json!(s.input_type.short()));
            put("input_id", id_json(s.input_id));
            put("value", pv_json(&s.value));
            put("axis_mode", json!(s.axis_mode.short()));
        }
        Kind::Key => {
            put("key", key_json(s.key.as_ref()));
            put("is_pressed", json!(s.pressed));
        }
        Kind::Logical => {
            put("_input_type", json!(s.input_type.short()));
            put("_input_id", id_json(s.input_id));
            put("_uid", uid_json(s.uid.as_ref()));
            put("value", pv_json(&s.value));
            put("axis_mode", json!(s.axis_mode.short()));
        }
        Kind::Osc => {
            put("uid", uid_json(s.uid.as_ref()));
            put("input_type", json!(s.input_type.short()));
            put("value", pv_json(&s.value));
        }
        Kind::MouseButton => {
            put("button", json!(s.button.short()));
            put("is_pressed", json!(s.pressed));
        }
        Kind::MouseMotion => {
            put("dx", json!(s.dx));
            put("dy", json!(s.dy));
        }
        Kind::Pause => put("duration", num(s.duration)),
        Kind::VJoy => {
            put("vjoy_id", json!(s.vjoy_id));
            put("input_type", json!(s.input_type.short()));
            put("input_id", id_json(s.input_id));
            put("value", pv_json(&s.value));
            put("axis_mode", json!(s.axis_mode.short()));
        }
        Kind::Raw => put("problem", json!(s.problem)),
    }
    m
}

/// A step as `step_read` gives it: its tag and its fields.
fn step_of(tag: &str, f: &Map<String, Value>) -> Option<Step> {
    let kind = Kind::from_tag(tag)?;
    let g = |k: &str| f.get(k).unwrap_or(&Value::Null);
    let uid = |k: &str| g(k).as_str().map(str::to_owned);
    Some(match kind {
        Kind::Joystick => {
            let mut s = Step::joystick(
                g("device_guid").as_str()?,
                it_of(g("input_type"))?,
                0,
                pv_of(g("value"))?,
            );
            s.input_id = g("input_id").as_i64();
            s.axis_mode = mode_of(g("axis_mode"))?;
            s
        }
        Kind::Key => Step::key(key_of(g("key")), g("is_pressed").as_bool()?),
        Kind::Logical => {
            let mut s = Step::logical(
                it_of(g("_input_type"))?,
                g("_input_id").as_i64(),
                uid("_uid"),
                pv_of(g("value"))?,
            );
            s.axis_mode = mode_of(g("axis_mode"))?;
            s
        }
        Kind::Osc => Step::osc(
            g("uid").as_str(),
            it_of(g("input_type"))?,
            pv_of(g("value"))?,
        ),
        Kind::MouseButton => Step::mouse_button(
            Mb::from_text(g("button").as_str()?)?,
            g("is_pressed").as_bool()?,
        ),
        Kind::MouseMotion => Step::mouse_motion(g("dx").as_i64()?, g("dy").as_i64()?),
        Kind::Pause => Step::pause(g("duration").as_f64()?),
        Kind::VJoy => {
            let mut s = Step::vjoy(
                g("vjoy_id").as_i64()?,
                it_of(g("input_type"))?,
                0,
                pv_of(g("value"))?,
                mode_of(g("axis_mode"))?,
            );
            s.input_id = g("input_id").as_i64();
            s
        }
        Kind::Raw => Step::raw(g("problem").as_str()?),
    })
}

/// The fields that differ (what the rule assigned).
fn changed_fields(before: &Map<String, Value>, after: &Map<String, Value>) -> Map<String, Value> {
    after
        .iter()
        .filter(|(k, v)| before.get(*k) != Some(*v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// How many times the rule's assignments moved the edit count.
fn edits_noted(effects: &[Effect]) -> usize {
    effects.iter().filter(|e| **e == Effect::EditNoted).count()
}

/// A recorded event as the recorder's callable sends it (`kind`, `guid`, `synthetic` and
/// the kind's fields), or as an `InputListener` plain event (`eventType`, `deviceGuid`,
/// `identifier`: only the input matters there).
fn event_of(v: &Value) -> Option<Event> {
    let guid = v
        .get("guid")
        .or_else(|| v.get("deviceGuid"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let synthetic = v.get("synthetic").and_then(Value::as_bool).unwrap_or(false);
    let kind_text = v.get("kind").or_else(|| v.get("eventType"))?.as_str()?;
    let ident = v.get("identifier").and_then(Value::as_array);
    let first = |i: usize| ident.and_then(|a| a.get(i)).and_then(Value::as_i64);
    let id = v.get("id").and_then(Value::as_i64).or_else(|| first(0));
    let pressed = v.get("pressed").and_then(Value::as_bool).unwrap_or(false);
    let kind = match It::from_text(kind_text).ok()? {
        It::Keyboard => EventKind::Key {
            scan: u32::try_from(v.get("scan").and_then(Value::as_i64).or_else(|| first(0))?)
                .ok()?,
            ext: v
                .get("ext")
                .and_then(Value::as_bool)
                .unwrap_or_else(|| first(1).unwrap_or(0) != 0),
            pressed,
        },
        It::Mouse => EventKind::Mouse {
            button: match v.get("button").and_then(Value::as_str) {
                Some(name) => Mb::from_text(name)?,
                None => Mb::from_value(first(0)?)?,
            },
            pressed,
        },
        It::Button => EventKind::Button { id: id?, pressed },
        It::Axis => EventKind::Axis {
            id: id?,
            value: v.get("value").and_then(Value::as_f64).unwrap_or(0.0),
        },
        It::Hat => EventKind::Hat {
            id: id?,
            value: match v.get("value").and_then(Value::as_str) {
                Some(name) => Hat::from_text(name).ok()?,
                None => Hat::Center,
            },
        },
        other => EventKind::Other(other),
    };
    Some(Event {
        kind,
        guid,
        synthetic,
    })
}

fn events_of(list: &QList<QVariant>) -> Vec<Event> {
    list.iter().filter_map(|v| event_of(&json_of(v))).collect()
}

// ---- what the rules read from outside --------------------------------------------------------

/// The rules' [`World`] read from the backend at the moment the rule asks; a key lookup's
/// error is remembered, since it was logged already.
pub(super) struct PyWorld {
    handle: Handle,
    key_error: RefCell<Option<String>>,
}

impl PyWorld {
    fn new(handle: Handle) -> Self {
        PyWorld {
            handle,
            key_error: RefCell::new(None),
        }
    }

    /// The Macro world's answer (`what` names it in a logged failure); None after a failure.
    fn ask<T>(&self, what: &str, f: impl FnOnce(&dyn MacroWorld) -> T) -> Option<T> {
        editor_call(self.handle, what, |cx| {
            let tag = cx.backend.macro_tag()?;
            Ok(f(tag.world()))
        })
    }

    /// The outcome without the log lines written already during a failed key lookup.
    fn drop_logged<T>(&self, mut outcome: Outcome<T>) -> Outcome<T> {
        if let Some(message) = self.key_error.borrow().as_ref() {
            outcome
                .effects
                .retain(|e| !matches!(e, Effect::Log(_, text) if text == message));
        }
        outcome
    }
}

impl World for PyWorld {
    fn joystick_label(&self, guid: &str, input_type: It, input_id: i64) -> String {
        self.ask("label", |w| {
            w.joystick_label(guid, input_type.short(), input_id)
        })
        .unwrap_or_default()
    }

    fn logical_uid(&self, input_type: It, input_id: i64) -> Option<String> {
        self.ask("logical_uid", |w| {
            w.logical_uid(input_type.short(), input_id)
        })
        .flatten()
    }

    fn logical_ident(&self, uid: &str) -> Option<(It, i64)> {
        let (t, id) = self
            .ask("logical_ident", |w| w.logical_ident(uid))
            .flatten()?;
        Some((It::from_text(&t).ok()?, id))
    }

    fn logical_first(&self) -> Option<(It, i64, Pv)> {
        let (t, id, value) = self.ask("logical_first", |w| w.logical_first()).flatten()?;
        Some((It::from_text(&t).ok()?, id, pv_of(&value)?))
    }

    fn osc_rows(&self) -> Vec<OscRow> {
        self.ask("osc_rows", |w| w.osc_rows())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(uid, label, t)| {
                Some(OscRow {
                    uid,
                    label,
                    input_type: It::from_text(&t).ok()?,
                })
            })
            .collect()
    }

    fn first_claimed(&self) -> Option<(i64, It, i64)> {
        let (vjoy, t, id) = self.ask("first_claimed", |w| w.first_claimed()).flatten()?;
        Some((vjoy, It::from_text(&t).ok()?, id))
    }

    fn key(&self, scan: u32, ext: bool) -> Result<Key, String> {
        match self.ask("key", |w| w.key(scan, ext)) {
            Some(Ok(name)) => Ok(Key { name, scan, ext }),
            Some(Err(message)) => {
                *self.key_error.borrow_mut() = Some(message.clone());
                Err(message)
            }
            None => Err("no key".to_owned()),
        }
    }
}

/// The recorder's clocks, read through the backend (`gremlin.clock.monotonic()` and the
/// recorder's `time.monotonic_ns()`).
pub(super) struct PyClocks {
    handle: Handle,
}

impl PyClocks {
    fn ask<T>(&self, f: impl FnOnce(&dyn MacroWorld) -> T) -> Option<T> {
        editor_call(self.handle, "clock", |cx| {
            let tag = cx.backend.macro_tag()?;
            Ok(f(tag.world()))
        })
    }
}

impl Clocks for PyClocks {
    fn monotonic(&mut self) -> f64 {
        self.ask(|w| w.clock_monotonic())
            .map_or(0.0, finite_or_zero)
    }

    fn monotonic_ns(&mut self) -> i64 {
        self.ask(|w| w.clock_monotonic_ns()).unwrap_or(0)
    }
}

/// A number as it came through JSON before (a value that is not finite read as nothing).
fn finite_or_zero(f: f64) -> f64 {
    if f.is_finite() {
        f
    } else {
        0.0
    }
}

// ---- the macro model -------------------------------------------------------------------------

/// What makes the steps a rule appended: `MacroModel.addAction`'s `create()` or the
/// recorder's step from the queued event `token`.
#[derive(Clone, Copy)]
pub(super) enum Made {
    Create,
    Recorded(i64),
}

/// Rust state behind `MacroModel`.
#[derive(Default)]
pub struct MacroModelRust {
    pub(super) handle: Handle,
    pub(super) address: usize,
    /// The step list model (made on first use).
    pub(super) list: Cell<usize>,
    /// The rules with the recorder's state; None until made, and while a rule runs.
    pub(super) editor: RefCell<Option<MacroEditor>>,
    pub(super) made: Cell<bool>,
}

impl Behavior for MacroModelRust {}

thread_local! {
    /// The recorders of editors deleted while recording, by handle: their listeners are
    /// still connected (as Python's were), so each queued event still runs the rules.
    static ORPHANS: RefCell<HashMap<Handle, MacroEditor>> = RefCell::new(HashMap::new());
}

impl Drop for MacroModelRust {
    fn drop(&mut self) {
        super::macro_model_gone(self.handle);
        let Some(editor) = self.editor.get_mut().take() else {
            return;
        };
        if !editor.is_recording() {
            return;
        }
        // Found by the Rust port (05 section 10): Python's model, deleted while recording,
        // kept the input highlighting held for ever. The hold goes with the editor.
        let holder = editor.holder().to_owned();
        editor_call(self.handle, "Macro", |cx| {
            cx.backend.macro_tag()?.world().highlight(false, &holder);
            Ok(())
        });
        editor_call(self.handle, "Macro", |cx| {
            cx.backend.macro_tag()?.orphaned(cx);
            Ok(())
        });
        // The thread's map may be gone already at exit.
        let _ = ORPHANS.try_with(|map| map.borrow_mut().insert(self.handle, editor));
    }
}

/// What Python's queued call raised when it reached the deleted step list.
const LIST_DELETED: &str = "libshiboken: Internal C++ object (ActionListModel) already deleted.";

/// A queued event for an editor deleted while recording (`kind` "event": the event as
/// `recordEvent` takes it; "osc": `[uid, kind, value]`). The rules decide as before; where
/// Python appended a step, its call raised on the deleted list instead (nothing appended,
/// a pause not timed): that error's text. None: nothing was to be recorded.
pub fn macro_orphan_record(handle: Handle, kind: &str, args: &Value) -> Option<String> {
    let mut editor = ORPHANS.with(|map| map.borrow_mut().remove(&handle))?;
    let data = read_settings(handle, "recordEvent");
    let steps = data.as_ref().map_or(0, |d| d.steps);
    if let Some(d) = &data {
        editor.adopt(vec![Step::pause(0.0); d.steps], d.repeat, d.flags);
    }
    let last = editor.last_event_ns();
    let world = PyWorld::new(handle);
    let mut clocks = PyClocks { handle };
    let outcome = match kind {
        "osc" => {
            let uid = args
                .get(0)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let osc_kind = args
                .get(1)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let value = args.get(2).and_then(Value::as_f64).unwrap_or(0.0);
            if osc_kind == "axis" {
                editor.set_record_config(record_config(handle, "recordOsc"));
            }
            Some(editor.record_osc_with(&uid, &osc_kind, value, &mut clocks))
        }
        _ => event_of(args).map(|event| {
            if matches!(event.kind, EventKind::Axis { .. }) {
                editor.set_record_config(record_config(handle, "recordEvent"));
            }
            editor.record_event_with(&event, &mut clocks, &world)
        }),
    };
    let mut raised = None;
    if let Some(outcome) = outcome.map(|o| world.drop_logged(o)) {
        let appended = editor.steps().len() > steps;
        if appended {
            // Python's first append raised: a pause first means the step's time was never
            // kept either.
            if editor
                .steps()
                .get(steps)
                .is_some_and(|s| s.kind == Kind::Pause)
            {
                editor.set_last_event_ns(last);
            }
            raised = Some(LIST_DELETED.to_owned());
        } else if let Err(e) = &outcome.result {
            host::log_raise("recordEvent", e);
        }
    }
    let _ = ORPHANS.try_with(|map| map.borrow_mut().insert(handle, editor));
    raised
}

/// The Macro model's effects: its own signals, the step list's changes and the program's
/// notices (`config.set`, `highlight.*`, `listener.*`, `mouse_hook.*`, `osc.*`,
/// `showNotification`: Macro's backend calls).
struct MacroSink {
    model: usize,
    list: usize,
}

impl Sink for MacroSink {
    fn signal(&mut self, name: &'static str) {
        emit(self.model, name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        log::error!("no signal {name}[{index}]");
    }

    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        let rows = |op: &str, a: i64, b: i64| {
            let mut args = QList::<QVariant>::default();
            args.append(QVariant::from(&QString::from(op)));
            args.append(QVariant::from(&i32::try_from(a).unwrap_or(0)));
            args.append(QVariant::from(&i32::try_from(b).unwrap_or(0)));
            super::invoke(self.list, "editRows", &args);
        };
        let number = |t: &str| t.parse::<i64>().unwrap_or(0);
        match name {
            "list.rowsInserted" => rows("insert", number(arg), 0),
            "list.rowsRemoved" => rows("remove", number(arg), 0),
            "list.rowsMoved" => {
                let (a, b) = arg.split_once('>').unwrap_or((arg, "0"));
                rows("move", number(a), number(b));
            }
            "list.actionAdded" => emit(self.list, "actionAdded"),
            _ => {
                editor_call(handle, name, |cx| {
                    let tag = cx.backend.macro_tag()?;
                    match name {
                        "config.set" => tag.config_set(arg),
                        "showNotification" => tag.show_notification(cx, arg),
                        "highlight.hold" | "highlight.release" => {
                            tag.world().highlight(name == "highlight.hold", arg);
                            Ok(())
                        }
                        "listener.connect" | "listener.disconnect" => {
                            tag.listener(cx, name == "listener.connect", arg)
                        }
                        "mouse_hook.acquire" | "mouse_hook.release" => {
                            tag.world().mouse_hook(name == "mouse_hook.acquire");
                            Ok(())
                        }
                        "osc.add_recorder" | "osc.remove_recorder" => {
                            tag.osc_recorder(cx, name == "osc.add_recorder");
                            Ok(())
                        }
                        other => {
                            log::error!("no Macro backend line {other}");
                            Ok(())
                        }
                    }
                });
            }
        }
    }
}

/// The macro's settings as the rules take them: repeat mode, count, delay, the two flags
/// and the number of steps.
pub(super) struct MacroData {
    repeat: (Repeat, i64, f64),
    flags: (bool, bool),
    steps: usize,
}

/// The macro's settings for the rules; None for a repeat mode they don't have, or a delay
/// that is not a finite number (as when it came through JSON).
fn macro_data(s: &MacroSettings) -> Option<MacroData> {
    Some(MacroData {
        repeat: (
            Repeat::from_member(s.repeat_mode)?,
            s.count,
            s.delay.is_finite().then_some(s.delay)?,
        ),
        flags: (s.exclusive, s.preemptive),
        steps: s.steps,
    })
}

/// The macro's settings now (`what` names a logged failure); None after a failure.
fn read_settings(handle: Handle, what: &str) -> Option<MacroData> {
    editor_call(handle, what, |cx| cx.backend.macro_tag()?.read(cx))
        .as_ref()
        .and_then(macro_data)
}

fn macro_fields(ed: &MacroEditor) -> Map<String, Value> {
    let (mode, count, delay) = ed.repeat_data();
    let (exclusive, preemptive) = ed.flags();
    let mut m = Map::new();
    let member = match mode {
        Repeat::Single => "Single",
        Repeat::Count => "Count",
        Repeat::Toggle => "Toggle",
        Repeat::Hold => "Hold",
    };
    m.insert("repeat_mode".into(), json!(member));
    m.insert("count".into(), json!(count));
    m.insert("delay".into(), num(delay));
    m.insert("is_exclusive".into(), json!(exclusive));
    m.insert("is_preemptive".into(), json!(preemptive));
    m
}

/// The record settings as the model was made with them (`macro_init`).
fn new_editor(handle: Handle) -> MacroEditor {
    let init: MacroInit =
        editor_call(handle, "Macro", |cx| Ok(cx.backend.macro_tag()?.init(cx))).unwrap_or_default();
    let events = init
        .events
        .iter()
        .filter_map(|t| It::from_text(t).ok())
        .collect();
    MacroEditor::new(
        Vec::new(),
        events,
        init.timings,
        config_of(init.settings),
        &init.holder,
    )
}

fn config_of(s: RecordSettings) -> RecordConfig {
    RecordConfig {
        min_change: finite_or_zero(s.min_change),
        min_interval: finite_or_zero(s.min_interval),
    }
}

/// The recording thresholds now (`macro_config`; zero after a logged failure).
fn record_config(handle: Handle, what: &str) -> RecordConfig {
    let settings = editor_call(handle, what, |cx| {
        Ok(cx.backend.macro_tag()?.record_settings())
    });
    config_of(settings.unwrap_or_default())
}

impl qobject::MacroModel {
    pub(super) fn at(&self) -> (Handle, usize) {
        (self.rust().handle, self.rust().address)
    }

    /// The editor out of its cell (made on first use); None while a rule runs.
    pub(super) fn take_editor(&self, slot: &str) -> Option<MacroEditor> {
        if !self.rust().made.get() {
            self.rust().made.set(true);
            return Some(new_editor(self.handle()));
        }
        let taken = self.rust().editor.borrow_mut().take();
        if taken.is_none() {
            log::error!("{slot}: the Macro editor is busy");
        }
        taken
    }

    pub(super) fn put_editor(&self, editor: MacroEditor) {
        *self.rust().editor.borrow_mut() = Some(editor);
    }

    /// The step list model's address (made with the steps' models on first use).
    pub(super) fn list(&self) -> usize {
        let found = self.rust().list.get();
        if found != 0 {
            return found;
        }
        let (handle, address) = self.at();
        let list = qobject::new_macro_list(address, handle);
        self.rust().list.set(list);
        list
    }

    /// A read of the rules on the data as it is now (`default` without them).
    pub(super) fn read<T>(&self, default: T, f: impl FnOnce(&MacroEditor, &MacroData) -> T) -> T {
        let handle = self.handle();
        let Some(data) = read_settings(handle, "Macro") else {
            return default;
        };
        let Some(mut ed) = self.take_editor("Macro") else {
            return default;
        };
        ed.adopt(Vec::new(), data.repeat, data.flags);
        let value = f(&ed, &data);
        self.put_editor(ed);
        value
    }

    /// Runs one rule: the data read in, the rule run with nothing borrowed, what it changed
    /// written back, its effects replayed.
    pub(super) fn run(
        &self,
        slot: &str,
        made: Made,
        f: impl FnOnce(&mut MacroEditor, &PyWorld, &mut PyClocks) -> Outcome,
    ) {
        let handle = self.handle();
        let list = self.list();
        let Some(data) = read_settings(handle, slot) else {
            return;
        };
        let Some(mut ed) = self.take_editor(slot) else {
            return;
        };
        // The rules only count, move and append steps here: their contents stay in Python.
        ed.adopt(vec![Step::pause(0.0); data.steps], data.repeat, data.flags);
        let before = macro_fields(&ed);
        let world = PyWorld::new(handle);
        let mut clocks = PyClocks { handle };
        let outcome = world.drop_logged(f(&mut ed, &world, &mut clocks));
        let fields = changed_fields(&before, &macro_fields(&ed));
        let mut new_steps = Vec::new();
        let grew = ed.steps().len() > data.steps
            && !outcome
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Backend("list.rowsRemoved", _)));
        if grew {
            for step in &ed.steps()[data.steps..] {
                new_steps.push(match (made, step.kind) {
                    (Made::Recorded(_), Kind::Pause) => NewStep::Pause {
                        duration: step.duration,
                    },
                    // The backend's tokens count up from 1: 0 is no queued event.
                    (Made::Recorded(token), _) => NewStep::Recorded {
                        token: u64::try_from(token).unwrap_or(0),
                    },
                    (Made::Create, kind) => NewStep::Create {
                        tag: kind.tag().to_owned(),
                        fields: step_json(step),
                    },
                });
            }
        }
        let expected = edits_noted(&outcome.effects);
        self.put_editor(ed);
        if !fields.is_empty() || !new_steps.is_empty() || expected > 0 {
            editor_call(handle, slot, |cx| {
                cx.backend
                    .macro_tag()?
                    .write(cx, &fields, &new_steps, expected)
            });
        }
        let (_, model) = self.at();
        host::finish(handle, slot, outcome, &mut MacroSink { model, list });
    }

    pub(super) fn set_prop(&self, name: &str, value: Prop) {
        self.run(name, Made::Create, |ed, _w, _c| ed.set_prop(name, value));
    }

    pub(super) fn actions_get(&self) -> QVariant {
        qobject::editor_object_variant(self.list())
    }

    pub(super) fn repeat_count_get(&self) -> i32 {
        self.read(1, |ed, _| {
            let (mode, count, _) = ed.repeat_data();
            let shown = if mode == Repeat::Count { count } else { 1 };
            i32::try_from(shown).unwrap_or(0)
        })
    }

    pub(super) fn repeat_count_set(self: Pin<&mut Self>, value: i32) {
        self.set_prop("repeatCount", Prop::I(i64::from(value)));
    }

    pub(super) fn repeat_delay_get(&self) -> f64 {
        self.read(0.0, |ed, _| {
            let (mode, _, delay) = ed.repeat_data();
            if mode == Repeat::Single {
                0.0
            } else {
                delay
            }
        })
    }

    pub(super) fn repeat_delay_set(self: Pin<&mut Self>, value: f64) {
        self.set_prop("repeatDelay", Prop::F(value));
    }

    pub(super) fn repeat_mode_get(&self) -> QString {
        self.read(QString::default(), |ed, _| {
            QString::from(ed.repeat_data().0.name())
        })
    }

    pub(super) fn repeat_mode_set(self: Pin<&mut Self>, value: &QString) {
        self.set_prop("repeatMode", Prop::S(value.to_string()));
    }

    pub(super) fn is_exclusive_get(&self) -> bool {
        self.read(false, |ed, _| ed.flags().0)
    }

    pub(super) fn is_exclusive_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("isExclusive", Prop::B(value));
    }

    pub(super) fn is_preemptive_get(&self) -> bool {
        self.read(false, |ed, _| ed.flags().1)
    }

    pub(super) fn is_preemptive_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("isPreemptive", Prop::B(value));
    }

    pub(super) fn is_recording_get(&self) -> bool {
        self.recorder(false, MacroEditor::is_recording)
    }

    /// A read of the recorder's state (no data needed).
    pub(super) fn recorder<T>(&self, default: T, f: impl FnOnce(&MacroEditor) -> T) -> T {
        let Some(ed) = self.take_editor("Macro") else {
            return default;
        };
        let value = f(&ed);
        self.put_editor(ed);
        value
    }

    pub(super) fn records(&self, t: It) -> bool {
        self.recorder(false, |ed| ed.events_to_record().contains(&t))
    }

    pub(super) fn record_keyboard_get(&self) -> bool {
        self.records(It::Keyboard)
    }

    pub(super) fn record_keyboard_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordKeyboard", Prop::B(value));
    }

    pub(super) fn record_mouse_get(&self) -> bool {
        self.records(It::Mouse)
    }

    pub(super) fn record_mouse_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordMouse", Prop::B(value));
    }

    pub(super) fn record_joystick_button_get(&self) -> bool {
        self.records(It::Button)
    }

    pub(super) fn record_joystick_button_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordJoystickButton", Prop::B(value));
    }

    pub(super) fn record_joystick_axis_get(&self) -> bool {
        self.records(It::Axis)
    }

    pub(super) fn record_joystick_axis_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordJoystickAxis", Prop::B(value));
    }

    pub(super) fn record_joystick_hat_get(&self) -> bool {
        self.records(It::Hat)
    }

    pub(super) fn record_joystick_hat_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordJoystickHat", Prop::B(value));
    }

    pub(super) fn record_timings_get(&self) -> bool {
        self.recorder(false, MacroEditor::record_timings)
    }

    pub(super) fn record_timings_set(self: Pin<&mut Self>, value: bool) {
        self.set_prop("recordTimings", Prop::B(value));
    }

    pub(super) fn add_action(self: Pin<&mut Self>, a0: &QString) {
        let name = a0.to_string();
        self.run("addAction", Made::Create, |ed, w, _c| {
            ed.add_action(&name, w)
        });
    }

    pub(super) fn remove_step(self: Pin<&mut Self>, a0: i32) {
        self.run("removeStep", Made::Create, |ed, _w, _c| {
            ed.remove_step(i64::from(a0))
        });
    }

    pub(super) fn drop_callback(self: Pin<&mut Self>, a0: i32, a1: i32, a2: &QString) {
        let mode = a2.to_string();
        self.run("dropCallback", Made::Create, |ed, _w, _c| {
            ed.drop_callback(i64::from(a0), i64::from(a1), &mode)
        });
    }

    pub(super) fn start_recording(self: Pin<&mut Self>) {
        self.run("startRecording", Made::Create, |ed, w, _c| {
            ed.start_recording(w)
        });
    }

    pub(super) fn stop_recording(self: Pin<&mut Self>) {
        self.run("stopRecording", Made::Create, |ed, _w, _c| {
            ed.stop_recording()
        });
    }

    pub(super) fn record_event(self: Pin<&mut Self>, token: i64, event: &QVariant) {
        let Some(event) = event_of(&json_of(event)) else {
            return;
        };
        let handle = self.handle();
        self.run("recordEvent", Made::Recorded(token), |ed, w, c| {
            if matches!(event.kind, EventKind::Axis { .. }) {
                // A new axis's tracker reads the settings as they are then.
                ed.set_record_config(record_config(handle, "recordEvent"));
            }
            ed.record_event_with(&event, c, w)
        });
    }

    pub(super) fn record_osc(
        self: Pin<&mut Self>,
        token: i64,
        uid: &QString,
        kind: &QString,
        value: f64,
    ) {
        let (uid, kind) = (uid.to_string(), kind.to_string());
        let handle = self.handle();
        self.run("recordOsc", Made::Recorded(token), |ed, _w, c| {
            if kind == "axis" {
                ed.set_record_config(record_config(handle, "recordOsc"));
            }
            ed.record_osc_with(&uid, &kind, value, c)
        });
    }
}

// ---- the step list ---------------------------------------------------------------------------

/// Rust state behind `MacroStepList`: its step models (address and kind), in row order.
#[derive(Default)]
pub struct MacroStepListRust {
    pub(super) handle: Handle,
    pub(super) address: usize,
    pub(super) rows: Vec<(usize, String)>,
}

const ROLE_MODEL_DATA: i32 = 0x0100 + 1;
const ROLE_ACTION_TYPE: i32 = 0x0100 + 2;

/// A new step model for the step `key` of the kind `tag`, a child of the list.
fn new_step(list: usize, handle: Handle, (key, tag): (u64, String)) -> (usize, String) {
    let address = qobject::new_macro_step(list, handle, key, &QString::from(tag.as_str()));
    (address, tag)
}

impl qobject::MacroStepList {
    pub(super) fn set_list(mut self: Pin<&mut Self>, handle: u64, address: usize) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().address = address;
        // As ActionListModel.__init__: a model for every step there is.
        let keys = editor_call(handle, "actions", |cx| cx.backend.macro_tag()?.steps(cx));
        let rows: Vec<(usize, String)> = keys
            .unwrap_or_default()
            .into_iter()
            .map(|k| new_step(address, handle, k))
            .collect();
        self.as_mut().rust_mut().rows = rows;
    }

    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        i32::try_from(self.rust().rows.len()).unwrap_or(i32::MAX)
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = usize::try_from(index.row())
            .ok()
            .and_then(|r| self.rust().rows.get(r))
        else {
            return QVariant::default();
        };
        match role {
            ROLE_MODEL_DATA => qobject::editor_object_variant(row.0),
            ROLE_ACTION_TYPE => QVariant::from(&QString::from(row.1.as_str())),
            _ => QVariant::default(),
        }
    }

    pub(super) fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        roles.insert(ROLE_MODEL_DATA, QByteArray::from("modelData"));
        roles.insert(ROLE_ACTION_TYPE, QByteArray::from("actionType"));
        roles
    }

    pub(super) fn edit_rows(mut self: Pin<&mut Self>, op: &QString, a: i32, b: i32) {
        let (handle, address) = (self.rust().handle, self.rust().address);
        let root = QModelIndex::default();
        let Ok(row) = usize::try_from(a) else {
            return;
        };
        match op.to_string().as_str() {
            "insert" => {
                self.as_mut().begin_insert_rows(&root, a, a);
                let key = editor_call(handle, "append", |cx| {
                    cx.backend.macro_tag()?.insert(cx, i64::from(a))
                });
                if let Some(made) = key.map(|k| new_step(address, handle, k)) {
                    let at = row.min(self.rust().rows.len());
                    self.as_mut().rust_mut().rows.insert(at, made);
                }
                self.as_mut().end_insert_rows();
            }
            "remove" => {
                if row >= self.rust().rows.len() {
                    return;
                }
                self.as_mut().begin_remove_rows(&root, a, a);
                editor_call(handle, "remove", |cx| {
                    cx.backend.macro_tag()?.remove(cx, i64::from(a))
                });
                // The step model stays (a child of the list), as Python's wrapper did.
                self.as_mut().rust_mut().rows.remove(row);
                self.as_mut().end_remove_rows();
            }
            "move" => {
                if row >= self.rust().rows.len()
                    || !self.as_mut().begin_move_rows(&root, a, a, &root, b)
                {
                    return;
                }
                editor_call(handle, "move_from_to", |cx| {
                    cx.backend
                        .macro_tag()?
                        .move_step(cx, i64::from(a), i64::from(b))
                });
                let item = self.as_mut().rust_mut().rows.remove(row);
                let at = usize::try_from(if b > a { b - 1 } else { b }).unwrap_or(0);
                let at = at.min(self.rust().rows.len());
                self.as_mut().rust_mut().rows.insert(at, item);
                self.as_mut().end_move_rows();
            }
            other => log::error!("editRows: no such change {other:?}"),
        }
    }
}

// ---- one step --------------------------------------------------------------------------------

/// Rust state behind `MacroStep`: its editor, the step's key in the editor's record and the
/// step's kind.
#[derive(Default)]
pub struct MacroStepRust {
    pub(super) handle: Handle,
    pub(super) address: usize,
    pub(super) key: u64,
    pub(super) tag: String,
}

/// A step model's effects: its `changed` signal (`step.changed[0]`: the one step).
struct StepSink {
    address: usize,
    /// The Macro model (`actionChanged`: the action's feedback); 0 when it is gone.
    model: usize,
}

impl Sink for StepSink {
    fn signal(&mut self, name: &'static str) {
        log::error!("no step signal {name}");
    }

    fn item_signal(&mut self, _name: &'static str, _index: usize) {
        emit(self.address, "changed");
    }

    /// A step has no feedback of its own: the Macro model's `actionChanged` re-reads the
    /// action's (the red icon follows a filled-in step).
    fn feedback_changed(&mut self) {
        if self.model != 0 {
            emit(self.model, "actionChanged");
        }
    }
}

/// An `InputIdentifier` for the Logical Device's control, made by the Macro world
/// (`macro_ident`), a child of the step model.
fn ident_variant(handle: Handle, step: usize, t: It, id: Option<i64>) -> QVariant {
    let made = editor_call(handle, "logicalInputIdentifier", |cx| {
        let parent = u64::try_from(step).unwrap_or(0);
        Ok(cx
            .backend
            .macro_tag()?
            .world()
            .identifier_make(parent, t.short(), id))
    });
    usize::try_from(made.unwrap_or(0))
        .ok()
        .filter(|a| *a != 0)
        .map_or_else(QVariant::default, qobject::editor_object_variant)
}

impl qobject::MacroStep {
    pub(super) fn set_step(
        mut self: Pin<&mut Self>,
        handle: u64,
        address: usize,
        key: u64,
        tag: &QString,
    ) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().address = address;
        self.as_mut().rust_mut().key = key;
        self.as_mut().rust_mut().tag = tag.to_string();
    }

    pub(super) fn address(&self) -> usize {
        self.rust().address
    }

    /// The step as it is now.
    pub(super) fn step(&self, what: &str) -> Option<Step> {
        let key = self.rust().key;
        let (tag, fields) = editor_call(self.rust().handle, what, |cx| {
            cx.backend.macro_tag()?.step_read(cx, key)
        })?;
        step_of(&tag, &fields)
    }

    /// The property `name` of the step model (a raise is logged; None then, or when the
    /// kind has no such property).
    pub(super) fn value(&self, name: &str) -> Option<Sv> {
        let step = self.step(name)?;
        let world = PyWorld::new(self.rust().handle);
        match step_value(&step, name, &world)? {
            Ok(v) => Some(v),
            Err(e) => {
                host::log_raise(name, &e);
                None
            }
        }
    }

    pub(super) fn text(&self, name: &str) -> QString {
        match self.value(name) {
            Some(Sv::S(t)) => QString::from(t.as_str()),
            _ => QString::default(),
        }
    }

    pub(super) fn flag(&self, name: &str) -> bool {
        matches!(self.value(name), Some(Sv::B(true)))
    }

    pub(super) fn float(&self, name: &str) -> f64 {
        match self.value(name) {
            Some(Sv::F(f)) => f,
            _ => 0.0,
        }
    }

    pub(super) fn int(&self, name: &str) -> i32 {
        match self.value(name) {
            Some(Sv::I(i)) => i32::try_from(i).unwrap_or(0),
            _ => 0,
        }
    }

    /// Runs one rule on this step alone: written back, then replayed.
    pub(super) fn edit(&self, slot: &str, f: impl FnOnce(&mut MacroEditor, &PyWorld) -> Outcome) {
        let handle = self.rust().handle;
        let Some(step) = self.step(slot) else {
            return;
        };
        let before = step_json(&step);
        let mut ed = MacroEditor::new(
            vec![step],
            Vec::new(),
            false,
            RecordConfig {
                min_change: 0.0,
                min_interval: 0.0,
            },
            "",
        );
        let world = PyWorld::new(handle);
        let outcome = world.drop_logged(f(&mut ed, &world));
        let fields = ed
            .steps()
            .first()
            .map(|s| changed_fields(&before, &step_json(s)))
            .unwrap_or_default();
        let expected = edits_noted(&outcome.effects);
        let changed = !fields.is_empty() || expected > 0;
        if changed {
            let key = self.rust().key;
            editor_call(handle, slot, |cx| {
                cx.backend
                    .macro_tag()?
                    .step_write(cx, key, &fields, expected)
            });
        }
        let mut sink = StepSink {
            address: self.address(),
            model: super::editor_model_address(handle).unwrap_or(0),
        };
        host::finish_changed(handle, slot, outcome, &mut sink, changed);
    }

    pub(super) fn assign(&self, name: &str, value: Prop) {
        self.edit(name, |ed, w| ed.step_set(0, name, value, w));
    }

    pub(super) fn action_type_get(&self) -> QString {
        QString::from(self.rust().tag.as_str())
    }

    pub(super) fn input_type_get(&self) -> QString {
        self.text("inputType")
    }

    pub(super) fn input_type_set(self: Pin<&mut Self>, value: &QString) {
        self.assign("inputType", Prop::S(value.to_string()));
    }

    pub(super) fn label_get(&self) -> QString {
        self.text("label")
    }

    pub(super) fn is_pressed_get(&self) -> bool {
        self.flag("isPressed")
    }

    pub(super) fn is_pressed_set(self: Pin<&mut Self>, value: bool) {
        self.assign("isPressed", Prop::B(value));
    }

    pub(super) fn axis_value_get(&self) -> f64 {
        self.float("axisValue")
    }

    pub(super) fn axis_value_set(self: Pin<&mut Self>, value: f64) {
        self.assign("axisValue", Prop::F(value));
    }

    pub(super) fn hat_direction_get(&self) -> QString {
        self.text("hatDirection")
    }

    pub(super) fn hat_direction_set(self: Pin<&mut Self>, value: &QString) {
        self.assign("hatDirection", Prop::S(value.to_string()));
    }

    pub(super) fn key_get(&self) -> QString {
        self.text("key")
    }

    pub(super) fn logical_input_identifier_get(&self) -> QVariant {
        match self.value("logicalInputIdentifier") {
            Some(Sv::Ident(t, id)) => ident_variant(self.rust().handle, self.address(), t, id),
            _ => QVariant::default(),
        }
    }

    pub(super) fn logical_input_identifier_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = qobject::editor_variant_object(value);
        let fields = editor_call(self.rust().handle, "logicalInputIdentifier", |cx| {
            let address = u64::try_from(address).unwrap_or(0);
            Ok(cx.backend.macro_tag()?.ident_fields(address))
        })
        .flatten();
        let Some((t, id)) = fields.and_then(|(t, id)| Some((It::from_text(&t).ok()?, id))) else {
            host::log_raise(
                "logicalInputIdentifier",
                &SlotError::new("AttributeError", "not an InputIdentifier"),
            );
            return;
        };
        self.assign("logicalInputIdentifier", Prop::Ident(t, id));
    }

    pub(super) fn needs_control_get(&self) -> bool {
        self.flag("needsControl")
    }

    pub(super) fn axis_mode_get(&self) -> QString {
        self.text("axisMode")
    }

    pub(super) fn axis_mode_set(self: Pin<&mut Self>, value: &QString) {
        self.assign("axisMode", Prop::S(value.to_string()));
    }

    pub(super) fn input_choices_get(&self) -> QList<QVariant> {
        match self.value("inputChoices") {
            Some(Sv::Choices(rows)) => {
                let items: Vec<Value> = rows
                    .iter()
                    .map(|r| {
                        json!({
                            "value": r.uid,
                            "text": r.label,
                            "type": r.input_type.short(),
                        })
                    })
                    .collect();
                list_of(&items)
            }
            _ => QList::default(),
        }
    }

    pub(super) fn input_uid_get(&self) -> QString {
        self.text("inputUid")
    }

    pub(super) fn input_uid_set(self: Pin<&mut Self>, value: &QString) {
        self.assign("inputUid", Prop::S(value.to_string()));
    }

    pub(super) fn needs_input_get(&self) -> bool {
        self.flag("needsInput")
    }

    pub(super) fn is_missing_get(&self) -> bool {
        self.flag("isMissing")
    }

    pub(super) fn button_get(&self) -> QString {
        self.text("button")
    }

    pub(super) fn dx_get(&self) -> i32 {
        self.int("dx")
    }

    pub(super) fn dx_set(self: Pin<&mut Self>, value: i32) {
        self.assign("dx", Prop::I(i64::from(value)));
    }

    pub(super) fn dy_get(&self) -> i32 {
        self.int("dy")
    }

    pub(super) fn dy_set(self: Pin<&mut Self>, value: i32) {
        self.assign("dy", Prop::I(i64::from(value)));
    }

    pub(super) fn duration_get(&self) -> f64 {
        self.float("duration")
    }

    pub(super) fn duration_set(self: Pin<&mut Self>, value: f64) {
        self.assign("duration", Prop::F(value));
    }

    pub(super) fn input_id_get(&self) -> i32 {
        self.int("inputId")
    }

    pub(super) fn input_id_set(self: Pin<&mut Self>, value: i32) {
        self.assign("inputId", Prop::I(i64::from(value)));
    }

    pub(super) fn vjoy_id_get(&self) -> i32 {
        self.int("vjoyId")
    }

    pub(super) fn vjoy_id_set(self: Pin<&mut Self>, value: i32) {
        self.assign("vjoyId", Prop::I(i64::from(value)));
    }

    pub(super) fn problem_get(&self) -> QString {
        self.text("problem")
    }

    pub(super) fn update_joystick(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let events = events_of(data);
        self.edit("updateJoystick", |ed, _w| ed.update_joystick(0, &events));
    }

    pub(super) fn update_key(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let events = events_of(data);
        self.edit("updateKey", |ed, w| ed.update_key(0, &events, w));
    }

    pub(super) fn update_button(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let events = events_of(data);
        self.edit("updateButton", |ed, _w| ed.update_button(0, &events));
    }
}

#[cfg(test)]
mod tests;
