// SPDX-License-Identifier: GPL-3.0-only

//! [`SensitivityQt`]: one window model's Qt side, per record handle (see the parent module).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::Duration;

use serde_json::{json, Value};

use gremlin_core::clock::Clock;
use gremlin_core::event::normalize_guid;
use gremlin_core::notices::MainThread;
use gremlin_core::threads::TimerHandle;

use crate::action_editor_backend as editors;
use crate::action_editor_host::PyError;
use crate::action_editors::curve::{Curve, Kind};

/// The live dot's repaint limit (`QTimer.setInterval(33)`, single shot).
const LIVE_MS: u64 = 33;
/// The Precision button's check (`QTimer.setInterval(100)`, repeating).
const POLL_MS: u64 = 100;
/// The window's two curve colours (`_SENS_COLORS`): each curve editor is of the slot its colour
/// names.
const COLORS: [(&str, &str); 2] = [("normal", "#3e65ff"), ("precision", "#ff7f0e")];

/// The Qt calls this side makes; main thread only.
pub trait QtOps: Send + Sync {
    /// Watches the model: when it is destroyed `model_gone(handle)` follows.
    fn watch(&self, model: usize, handle: u64);
    fn alive(&self, model: usize) -> bool;
    /// The page's `paneModelChanged()` calls the model's `onPaneChanged` (0: none).
    fn set_layout(&self, model: usize, layout: usize) -> bool;
    /// The Backend's `activityChanged()`, `runStartHandled(ok, error)` and `runStopHandled()`
    /// each call the model's `refresh`.
    fn follow_activity(&self, model: usize, owner: usize) -> bool;
    /// The page's slot by name (None: the page is gone or has no such slot).
    fn page_invoke(&self, model: usize, name: &str, args: &[Value]) -> Option<Value>;
    fn page_property(&self, model: usize, name: &str) -> Option<String>;
    /// The model's own invokable, at once.
    fn model_invoke(&self, model: usize, name: &str, args: &[Value]);
    /// A Response Curve editor object over the detached editor `handle` (a child of the
    /// model); its address (0: none).
    fn new_editor(&self, model: usize, handle: u64) -> usize;
    /// The editor's `edited()` calls `onCurveEdited(slot)`; its Deadzone is made now.
    fn wire_editor(&self, editor: usize, model: usize, slot: &str) -> bool;
    fn editor_invoke(&self, editor: usize, name: &str, args: &[Value]);
    /// `deleteLater()`.
    fn delete_editor(&self, editor: usize);
}

/// What the program answers for the window.
pub trait WindowWorld: Send + Sync {
    /// `binding_summary.editing_locked()`.
    fn editing_locked(&self) -> bool;
    /// Follows the claimed input module's events (`InputModuleRuntime().event` and
    /// `.key_event`) for the program's life: `handler` is called for each, on any thread,
    /// synthetic events left out.
    fn follow_input(&self, handler: Arc<dyn Fn(FeedEvent) + Send + Sync>);
    /// The axis's last cached value (`input_cache`): None when its input module does not
    /// claim it or the program never had a value from it.
    fn cached_live(&self, device: &str, axis: i64) -> Option<f64>;
    /// The Backend object's address (the activity signal's sender; 0: none).
    fn activity_owner(&self) -> usize;
}

/// One event of the input feed.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedEvent {
    Axis {
        device: String,
        axis: i64,
        value: f64,
    },
    Button {
        device: String,
        id: i64,
        pressed: bool,
    },
    Key {
        scan: i64,
        extended: bool,
        pressed: bool,
        /// The key is Esc (the Press... capture's cancel).
        esc: bool,
    },
}

/// `_sens_ident`: `json.dumps([kind, device, id, code])`.
fn ident(kind: &str, device: Option<&str>, id: Option<i64>, code: Option<(i64, bool)>) -> String {
    let device = device.map_or_else(|| "null".to_owned(), |d| json!(d).to_string());
    let id = id.map_or_else(|| "null".to_owned(), |i| i.to_string());
    let code = code.map_or_else(|| "null".to_owned(), |(s, e)| format!("[{s}, {e}]"));
    format!("[\"{kind}\", {device}, {id}, {code}]")
}

/// The spec the model's `heardButton` / `heardKey` take (`_SensRelay.on_event` / `on_key`).
fn spec_of(event: &FeedEvent) -> Option<String> {
    Some(
        match event {
            FeedEvent::Button { device, id, .. } => json!({
                "ident": ident("button", Some(device), Some(*id), None),
                "kind": "button",
                "device_uuid": device,
                "input_id": id,
                "key": null,
            }),
            FeedEvent::Key { scan, extended, .. } => json!({
                "ident": ident("key", None, None, Some((*scan, *extended))),
                "kind": "key",
                "device_uuid": null,
                "input_id": null,
                "key": [scan, extended],
            }),
            FeedEvent::Axis { .. } => return None,
        }
        .to_string(),
    )
}

static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// One of the window's two timers.
#[derive(Default)]
struct Timer {
    /// A restart makes a new one: a tick of an older one does nothing.
    generation: u64,
    active: Arc<AtomicBool>,
    handle: Option<TimerHandle>,
}

impl Timer {
    fn stop(&mut self) {
        self.generation = NEXT_GENERATION.fetch_add(1, Ordering::Relaxed);
        self.active.store(false, Ordering::SeqCst);
        if let Some(handle) = self.handle.take() {
            handle.cancel();
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Which {
    Live,
    Poll,
}

impl Which {
    fn parse(name: &str) -> Which {
        // `relay.timer(name)`: anything but "live" is the poll.
        if name == "live" {
            Which::Live
        } else {
            Which::Poll
        }
    }

    fn call(self) -> &'static str {
        match self {
            Which::Live => "flushLive",
            Which::Poll => "pollPrecision",
        }
    }
}

#[derive(Default)]
struct State {
    layout: usize,
    feed_on: bool,
    /// The stick and axis the window shows (`rec.device_uuid`, `rec.axis_id`).
    axis: Option<(String, i64)>,
    /// The Qt objects of the curve editors, by their detached record's handle.
    editors: HashMap<u64, usize>,
    live: Timer,
    poll: Timer,
}

impl State {
    fn timer(&mut self, which: Which) -> &mut Timer {
        match which {
            Which::Live => &mut self.live,
            Which::Poll => &mut self.poll,
        }
    }
}

struct Side {
    model: usize,
    /// The placeholder's detached editor (closed when the model is gone).
    placeholder: Option<u64>,
    st: Mutex<State>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The slot a curve colour belongs to.
fn slot_of(color: &str) -> Option<&'static str> {
    COLORS
        .iter()
        .find(|(_, c)| *c == color)
        .map(|(name, _)| *name)
}

type GoneHook = Arc<dyn Fn(u64) + Send + Sync>;

/// All the window models' Qt sides.
pub struct SensitivityQt {
    world: Arc<dyn WindowWorld>,
    ops: Arc<dyn QtOps>,
    main: Arc<dyn MainThread>,
    clock: Arc<dyn Clock>,
    me: Weak<SensitivityQt>,
    records: Mutex<HashMap<u64, Arc<Side>>>,
    gone: Mutex<Option<GoneHook>>,
}

/// The sides that hear `model_gone` (tests make their own).
static HUBS: Mutex<Vec<Weak<SensitivityQt>>> = Mutex::new(Vec::new());

pub(super) fn model_gone(handle: u64) {
    let hubs: Vec<Arc<SensitivityQt>> = lock(&HUBS).iter().filter_map(Weak::upgrade).collect();
    for hub in hubs {
        hub.forget(handle);
    }
}

impl SensitivityQt {
    /// The Qt side over the real objects, the program's clock and its main thread.
    pub fn new_real(world: Arc<dyn WindowWorld>, clock: Arc<dyn Clock>) -> Arc<Self> {
        Self::new(
            world,
            Arc::new(super::RealQt),
            Arc::new(crate::main_thread_qt::QtMainThread),
            clock,
        )
    }

    pub fn new(
        world: Arc<dyn WindowWorld>,
        ops: Arc<dyn QtOps>,
        main: Arc<dyn MainThread>,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        let hub = Arc::new_cyclic(|me| Self {
            world: Arc::clone(&world),
            ops,
            main,
            clock,
            me: me.clone(),
            records: Mutex::default(),
            gone: Mutex::new(None),
        });
        {
            let mut hubs = lock(&HUBS);
            hubs.retain(|w| w.strong_count() > 0);
            hubs.push(Arc::downgrade(&hub));
        }
        // `InputModuleRuntime().event` and `.key_event`, each queued to the main thread in
        // order; the records hear them there.
        let weak = Arc::downgrade(&hub);
        world.follow_input(Arc::new(move |event| {
            let Some(hub) = weak.upgrade() else {
                return;
            };
            let weak = weak.clone();
            hub.main.post(Box::new(move || {
                if let Some(hub) = weak.upgrade() {
                    hub.hear(&event);
                }
            }));
        }));
        hub
    }

    /// `hook(handle)` runs when the window model of `handle` is destroyed (the backend
    /// forgets its own record there).
    pub fn on_gone(&self, hook: GoneHook) {
        *lock(&self.gone) = Some(hook);
    }

    fn side(&self, handle: u64) -> Option<Arc<Side>> {
        lock(&self.records).get(&handle).cloned()
    }

    fn forget(&self, handle: u64) {
        let Some(side) = lock(&self.records).remove(&handle) else {
            return;
        };
        {
            let mut st = lock(&side.st);
            st.live.stop();
            st.poll.stop();
        }
        if let (Some(editor), Some(backend)) = (side.placeholder, editors::installed()) {
            backend.close_editor(editor);
        }
        let hook = lock(&self.gone).clone();
        if let Some(hook) = hook {
            hook(handle);
        }
    }

    /// The record of `handle` whose model is alive: main-thread calls into the model are made
    /// only then.
    fn model_of(&self, handle: u64) -> Option<(Arc<Side>, usize)> {
        let side = self.side(handle)?;
        let model = side.model;
        self.ops.alive(model).then_some((side, model))
    }

    // ---- the calls ----------------------------------------------------------------

    /// The contract's Qt-owned calls by name (`created`, `set_layout`, `connect_feed`,
    /// `cached_live`, `timer`); None for any other name (`running`, `trace` and `trace_opened`
    /// are the backend's own, over the program's world).
    pub fn call(&self, handle: u64, name: &str, args: &[Value]) -> Option<Result<Value, PyError>> {
        Some(Ok(match name {
            "created" => self.created(handle, address(args.first())),
            "set_layout" => {
                self.set_layout(handle, address(args.first()));
                Value::Null
            }
            "connect_feed" => {
                self.connect_feed(handle);
                Value::Null
            }
            "cached_live" => self.cached_live(handle),
            "timer" => self.timer(
                handle,
                args.first().and_then(Value::as_str).unwrap_or(""),
                args.get(1).and_then(Value::as_str).unwrap_or(""),
            ),
            _ => return None,
        }))
    }

    /// `c_created`: the record, the placeholder editor, the activity follow.
    fn created(&self, handle: u64, model: usize) -> Value {
        let placeholder = self.make_placeholder(model);
        let address = placeholder.map_or(0, |(address, _)| address);
        let side = Arc::new(Side {
            model,
            placeholder: placeholder.map(|(_, editor)| editor),
            st: Mutex::new(State::default()),
        });
        lock(&self.records).insert(handle, side);
        self.ops.watch(model, handle);
        // Run and Stop are announced by the Backend (`activityChanged`, `runStartHandled`,
        // `runStopHandled`: Python also refreshed on the Run control's own signals).
        let owner = self.world.activity_owner();
        if owner != 0 && !self.ops.follow_activity(model, owner) {
            log::error!("Sensitivity: the window could not follow the Run's activity");
        }
        json!({"running": self.world.editing_locked(), "placeholder": address})
    }

    /// Basic shows this disabled in the Response Curve editor's place: a straight line,
    /// never saved, edited, fed or in undo / dirty. Its Qt object and its detached record.
    fn make_placeholder(&self, model: usize) -> Option<(usize, u64)> {
        let backend = editors::installed()?;
        let curve = Curve::new(Kind::PiecewiseLinear, &[(-1.0, -1.0), (1.0, 1.0)]).ok()?;
        let editor = backend.open_detached(
            "sensitivity-placeholder".to_owned(),
            curve,
            [-1.0, 0.0, 0.0, 1.0],
        );
        let address = self.ops.new_editor(model, editor);
        if address == 0 {
            backend.close_editor(editor);
            return None;
        }
        Some((address, editor))
    }

    fn set_layout(&self, handle: u64, layout: usize) {
        let Some((side, model)) = self.model_of(handle) else {
            return;
        };
        lock(&side.st).layout = layout;
        if !self.ops.set_layout(model, layout) && layout != 0 {
            log::error!("Sensitivity: the window could not follow its page");
        }
    }

    /// `c_connect_feed`: once per record.
    fn connect_feed(&self, handle: u64) {
        if let Some(side) = self.side(handle) {
            lock(&side.st).feed_on = true;
        }
    }

    /// The stick and axis the window shows now (what `c_read` remembers for the feed).
    pub fn set_axis(&self, handle: u64, device: &str, axis: i64) {
        if let Some(side) = self.side(handle) {
            lock(&side.st).axis = Some((normalize_guid(device), axis));
        }
    }

    /// Takes the stick and axis out of a `read` answer (`device`, `axis_id`).
    pub fn note_read(&self, handle: u64, answer: &Value) {
        if let (Some(axis), Some(device)) = (
            answer.get("axis_id").and_then(Value::as_i64),
            answer.get("device").and_then(Value::as_str),
        ) {
            self.set_axis(handle, device, axis);
        }
    }

    /// `c_cached_live`: the axis's last value in [-1, 1], else null.
    fn cached_live(&self, handle: u64) -> Value {
        let Some((device, axis)) = self.side(handle).and_then(|s| lock(&s.st).axis.clone()) else {
            return Value::Null;
        };
        match self.world.cached_live(&device, axis) {
            Some(v) if !v.is_nan() => json!(v.clamp(-1.0, 1.0)),
            _ => Value::Null,
        }
    }

    /// `c_timer`: start, stop, or (any other action) whether it is active.
    fn timer(&self, handle: u64, name: &str, action: &str) -> Value {
        let Some(side) = self.side(handle) else {
            return Value::Null;
        };
        let which = Which::parse(name);
        match action {
            "start" => {
                self.start_timer(handle, &side, which);
                Value::Null
            }
            "stop" => {
                lock(&side.st).timer(which).stop();
                Value::Null
            }
            _ => Value::Bool(lock(&side.st).timer(which).active.load(Ordering::SeqCst)),
        }
    }

    /// `QTimer.start()`: starts it, or starts it again when it is active.
    fn start_timer(&self, handle: u64, side: &Arc<Side>, which: Which) {
        let mut st = lock(&side.st);
        let timer = st.timer(which);
        timer.stop();
        let generation = timer.generation;
        timer.active.store(true, Ordering::SeqCst);
        let weak = self.me.clone();
        let main = Arc::clone(&self.main);
        let tick = move || {
            let weak = weak.clone();
            main.post(Box::new(move || {
                if let Some(hub) = weak.upgrade() {
                    hub.fire(handle, which, generation);
                }
            }));
        };
        timer.handle = Some(match which {
            Which::Live => self.clock.call_after(
                "sensitivity-live",
                Duration::from_millis(LIVE_MS),
                Box::new(tick),
            ),
            Which::Poll => self.clock.call_every(
                "sensitivity-poll",
                Duration::from_millis(POLL_MS),
                Arc::new(tick),
            ),
        });
    }

    /// A tick, on the main thread: the model's slot, unless the timer was stopped or
    /// started again meanwhile.
    fn fire(&self, handle: u64, which: Which, generation: u64) {
        let Some((side, model)) = self.model_of(handle) else {
            return;
        };
        {
            let mut st = lock(&side.st);
            let timer = st.timer(which);
            if timer.generation != generation || !timer.active.load(Ordering::SeqCst) {
                return;
            }
            if which == Which::Live {
                // Single shot.
                timer.active.store(false, Ordering::SeqCst);
                timer.handle = None;
            }
        }
        self.ops.model_invoke(model, which.call(), &[]);
    }

    /// One input event, on the main thread: each record that connected its feed hears it
    /// (an axis only when it is the record's own).
    fn hear(&self, event: &FeedEvent) {
        let sides: Vec<Arc<Side>> = lock(&self.records).values().cloned().collect();
        for side in sides {
            let (feed, axis) = {
                let st = lock(&side.st);
                (st.feed_on, st.axis.clone())
            };
            if !feed || !self.ops.alive(side.model) {
                continue;
            }
            match event {
                FeedEvent::Axis {
                    device,
                    axis: id,
                    value,
                } => {
                    let Some((own_device, own_axis)) = axis else {
                        continue;
                    };
                    if normalize_guid(device) != own_device || *id != own_axis || value.is_nan() {
                        continue;
                    }
                    self.ops.model_invoke(
                        side.model,
                        "heardAxis",
                        &[json!(value.clamp(-1.0, 1.0))],
                    );
                }
                FeedEvent::Button { pressed, .. } => {
                    if let Some(spec) = spec_of(event) {
                        self.ops.model_invoke(
                            side.model,
                            "heardButton",
                            &[json!(spec), json!(pressed)],
                        );
                    }
                }
                FeedEvent::Key { pressed, esc, .. } => {
                    if let Some(spec) = spec_of(event) {
                        self.ops.model_invoke(
                            side.model,
                            "heardKey",
                            &[json!(spec), json!(pressed), json!(*pressed && *esc)],
                        );
                    }
                }
            }
        }
    }

    // ---- the curve editors' Qt objects (the data is the backend's) ----------------------

    /// `c_editor_new`'s Qt object: an editor over the detached record `editor_handle`, a
    /// child of the model, in `color` (the slot's: its edits are heard as `onCurveEdited(slot)`),
    /// showing the unchanged curve. Its address (0: none).
    pub fn editor_object(&self, handle: u64, editor_handle: u64, color: &str) -> usize {
        let (Some(slot), Some((side, model))) = (slot_of(color), self.model_of(handle)) else {
            return 0;
        };
        let editor = self.ops.new_editor(model, editor_handle);
        if editor == 0 {
            return 0;
        }
        self.ops.wire_editor(editor, model, slot);
        self.ops
            .editor_invoke(editor, "setCurveColor", &[json!(color)]);
        self.ops
            .editor_invoke(editor, "setShowUnchanged", &[json!(true)]);
        lock(&side.st).editors.insert(editor_handle, editor);
        editor
    }

    /// `c_editor_drop`'s Qt object: `deleteLater()` (the backend closes the detached record).
    pub fn drop_editor_object(&self, handle: u64, editor_handle: u64) {
        let Some(side) = self.side(handle) else {
            return;
        };
        let editor = lock(&side.st).editors.remove(&editor_handle);
        if let Some(editor) = editor {
            self.ops.delete_editor(editor);
        }
    }

    /// The model's page for the backend's asks (the `layout` asks of the contract).
    pub fn page(&self, handle: u64) -> QtPage {
        QtPage {
            ops: Arc::clone(&self.ops),
            side: self.side(handle),
        }
    }
}

fn address(value: Option<&Value>) -> usize {
    value
        .and_then(Value::as_u64)
        .and_then(|a| usize::try_from(a).ok())
        .unwrap_or(0)
}

/// The Device Bindings page the window sits on, asked by slot name. With no page (none set,
/// or it was destroyed) every ask answers as Python's `_layout(rec) is None` did: no item,
/// nothing held.
pub struct QtPage {
    ops: Arc<dyn QtOps>,
    side: Option<Arc<Side>>,
}

impl QtPage {
    fn ask(&self, name: &str, args: &[Value]) -> Option<Value> {
        let side = self.side.as_ref()?;
        if lock(&side.st).layout == 0 {
            return None;
        }
        self.ops.page_invoke(side.model, name, args)
    }

    fn text(&self, name: &str, args: &[Value]) -> Option<String> {
        self.ask(name, args)?.as_str().map(str::to_owned)
    }

    fn flag(&self, name: &str, args: &[Value]) -> bool {
        self.ask(name, args)
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    }

    /// There is a page and it is alive (`_layout(rec) is not None`).
    pub fn is_some(&self) -> bool {
        self.ask("deviceUuid", &[]).is_some()
    }

    /// `itemInfo(key)`: the item's JSON, "" for none.
    pub fn item_info(&self, key: &str) -> String {
        self.text("itemInfo", &[json!(key)]).unwrap_or_default()
    }

    pub fn device_uuid(&self) -> String {
        self.text("deviceUuid", &[]).unwrap_or_default()
    }

    /// `layoutState()`: JSON text with the mode.
    pub fn layout_state(&self) -> String {
        self.text("layoutState", &[]).unwrap_or_default()
    }

    /// `orderedItems()`: a JSON list.
    pub fn ordered_items(&self) -> String {
        self.text("orderedItems", &[])
            .unwrap_or_else(|| "[]".to_owned())
    }

    pub fn can_delete(&self, key: &str) -> bool {
        self.flag("canDelete", &[json!(key)])
    }

    pub fn pane_dirty(&self) -> bool {
        self.flag("paneDirty", &[])
    }

    pub fn end_pane(&self) {
        self.ask("endPane", &[]);
    }

    /// `applyEdit(key, label)`: the page runs its pending edit as one Undo step.
    pub fn apply_edit(&self, key: &str, label: &str) -> bool {
        self.flag("applyEdit", &[json!(key), json!(label)])
    }

    /// The page's `deviceName` property.
    pub fn device_name(&self) -> String {
        self.side
            .as_ref()
            .and_then(|s| self.ops.page_property(s.model, "deviceName"))
            .unwrap_or_default()
    }

    /// The page's address (what the pending-edit accessor is keyed by; 0: none).
    pub fn address(&self) -> usize {
        self.side.as_ref().map_or(0, |s| lock(&s.st).layout)
    }
}
