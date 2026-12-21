// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (`include!`), so the bridge sees its private
// items: the Response Curve editor, its Deadzone and control point objects (hand-written).

// ---- Response Curve ------------------------------------------------------------------------

/// One Response Curve editor's state, shared by its model, `Deadzone` and dot objects (all
/// on the Qt thread). The rules are borrowed only while a rule runs: never across a Python
/// call or a signal.
struct RcShared {
    rules: RefCell<ResponseCurveEditor>,
    model: usize,
    deadzone: Cell<usize>,
    /// Every dot object made: its address and the values it shows.
    dots: RefCell<Vec<(usize, PointView)>>,
    /// The dots of the curve now (numbers in `dots`).
    current: RefCell<Vec<usize>>,
    /// The live dot's 33 ms timer is running.
    timer_on: Cell<bool>,
}

thread_local! {
    static RC: RefCell<HashMap<Handle, Rc<RcShared>>> = RefCell::new(HashMap::new());
}

fn rc_state_json(rules: &ResponseCurveEditor) -> Value {
    json!({
        "curve": rc_curve_json(rules.curve()),
        "deadzone": rules.deadzone_values().to_vec(),
    })
}

/// A Response Curve call of the backend (the editor attached or the Sensitivity window's
/// detached one); a failure is logged as `<what> raised: <error>` and reads as None.
fn rc_call<T>(
    what: &str,
    f: impl FnOnce(&crate::action_editor_backend::RustEditorBackend) -> Result<T, PyError>,
) -> Option<T> {
    let answer = match crate::action_editor_backend::installed() {
        Some(backend) => f(&backend),
        None => Err(PyError {
            class: "RuntimeError".to_owned(),
            text: "no action editor backend".to_owned(),
        }),
    };
    match answer {
        Ok(answer) => Some(answer),
        Err(e) => {
            log::error!("{what} raised: {e}");
            None
        }
    }
}

/// The editor's shared state (made from the data on first use; `model`: the model's
/// address, needed only then).
fn rc(handle: Handle, model: usize) -> Option<Rc<RcShared>> {
    if let Some(found) = RC.with(|map| map.borrow().get(&handle).cloned()) {
        rc_sync(handle, &found);
        return Some(found);
    }
    let state = rc_call("Response Curve", |b| b.curve_editor_state(handle)).flatten()?;
    let curve = rc_curve_of(&state.curve)?;
    let shared = Rc::new(RcShared {
        rules: RefCell::new(ResponseCurveEditor::new(
            curve,
            state.deadzone,
            state.detached,
        )),
        model,
        deadzone: Cell::new(0),
        dots: RefCell::new(Vec::new()),
        current: RefCell::new(Vec::new()),
        timer_on: Cell::new(false),
    });
    RC.with(|map| map.borrow_mut().insert(handle, Rc::clone(&shared)));
    Some(shared)
}

/// Takes in what someone else changed in the data since the editor last wrote it.
fn rc_sync(handle: Handle, shared: &RcShared) {
    let Some(state) = rc_call("Response Curve", |b| b.curve_editor_state(handle)).flatten() else {
        return;
    };
    let Some(curve) = rc_curve_of(&state.curve) else {
        return;
    };
    match shared.rules.try_borrow_mut() {
        Ok(mut rules) => rules.adopt(curve, state.deadzone, state.new_object),
        Err(_) => log::error!("Response Curve: the editor is busy"),
    }
}

/// Runs one rule on the editor: reads the data in first, writes what the rule changed back
/// (a new curve object as an assignment, which counts the edit), and hands back the outcome
/// to replay. None without a backend or when the editor is busy (a call during its own
/// rule, which Python could not make either).
fn rc_run<T>(
    handle: Handle,
    model: usize,
    slot: &str,
    f: impl FnOnce(&mut ResponseCurveEditor) -> Outcome<T>,
) -> Option<(Rc<RcShared>, Outcome<T>)> {
    let shared = rc(handle, model)?;
    let trace_on = host::trace_on(handle);
    let (outcome, write) = {
        let Ok(mut rules) = shared.rules.try_borrow_mut() else {
            log::error!("{slot}: the Response Curve editor is busy");
            return None;
        };
        rules.trace_on = trace_on;
        let before = rc_state_json(&rules);
        let generation = rules.curve_generation();
        let outcome = f(&mut rules);
        let after = rc_state_json(&rules);
        let replaced = rules.curve_generation() != generation;
        let write = (after != before || replaced).then_some((after, replaced));
        // The dot objects hold what the rule left in its cache (a scale moves them).
        let current = shared.current.borrow();
        let mut dots = shared.dots.borrow_mut();
        for (id, view) in current.iter().zip(rules.cached_views()) {
            if let Some(dot) = dots.get_mut(*id) {
                dot.1 = *view;
            }
        }
        (outcome, write)
    };
    if let Some((state, replaced)) = write {
        rc_call(slot, |b| b.curve_editor_write(handle, &state, replaced));
    }
    Some((shared, outcome))
}

/// A rule run and replayed; its value (None after a raise).
fn rc_step<T>(
    handle: Handle,
    model: usize,
    slot: &str,
    f: impl FnOnce(&mut ResponseCurveEditor) -> Outcome<T>,
) -> Option<T> {
    let (shared, outcome) = rc_run(handle, model, slot, f)?;
    host::finish(handle, slot, outcome, &mut RcSink { shared })
}

/// A read of the editor (the data taken in first); `default` without one.
fn rc_read<T>(
    handle: Handle,
    model: usize,
    default: T,
    f: impl FnOnce(&ResponseCurveEditor) -> T,
) -> T {
    let Some(shared) = rc(handle, model) else {
        return default;
    };
    let Ok(rules) = shared.rules.try_borrow() else {
        return default;
    };
    f(&rules)
}

/// A read that Python could raise from: logged (RUST-H8-SLOT-RAISE), then `default`.
fn rc_try<T>(
    handle: Handle,
    model: usize,
    what: &str,
    default: T,
    f: impl FnOnce(&ResponseCurveEditor) -> Result<T, SlotError>,
) -> T {
    match rc_read(handle, model, None, |r| Some(f(r))) {
        Some(Ok(v)) => v,
        Some(Err(e)) => {
            host::log_raise(what, &e);
            default
        }
        None => default,
    }
}

const DEADZONE_NOTICES: [&str; 4] = [
    "lowModified",
    "centerLowModified",
    "centerHighModified",
    "highModified",
];

/// Response Curve's effects: the model's signals, its `Deadzone`'s (`deadzone.*`, with the
/// value) and its dots' (`point.changed[i]`).
struct RcSink {
    shared: Rc<RcShared>,
}

impl Sink for RcSink {
    fn signal(&mut self, name: &'static str) {
        if let Some(notice) = name.strip_prefix("deadzone.") {
            let Some(index) = DEADZONE_NOTICES.iter().position(|n| *n == notice) else {
                return;
            };
            let value = self.shared.rules.borrow().deadzone_get(index);
            qobject::editor_emit_double(self.shared.deadzone.get(), &QString::from(notice), value);
        } else {
            emit(self.shared.model, name);
        }
    }

    fn item_signal(&mut self, _name: &'static str, index: usize) {
        let address = {
            let current = self.shared.current.borrow();
            let dots = self.shared.dots.borrow();
            current.get(index).and_then(|id| dots.get(*id)).map(|d| d.0)
        };
        if let Some(address) = address {
            emit(address, "changed");
        }
    }
}

fn point_f((x, y): (f64, f64)) -> QPointF {
    QPointF::new(x, y)
}

/// Rust state behind `ResponseCurveModel`.
#[derive(Default)]
pub struct ResponseCurveModelRust {
    handle: Handle,
    address: usize,
}

impl Drop for ResponseCurveModelRust {
    fn drop(&mut self) {
        let handle = self.handle;
        // The thread's map may be gone already at exit.
        let _ = RC.try_with(|map| map.borrow_mut().remove(&handle));
    }
}

impl Behavior for ResponseCurveModelRust {}

action_base!(ResponseCurveModel);

impl qobject::ResponseCurveModel {
    fn at(&self) -> (Handle, usize) {
        (self.rust().handle, self.rust().address)
    }

    fn step<T>(
        &self,
        slot: &str,
        f: impl FnOnce(&mut ResponseCurveEditor) -> Outcome<T>,
    ) -> Option<T> {
        let (h, a) = self.at();
        rc_step(h, a, slot, f)
    }

    fn live_value_get(&self) -> f64 {
        let (h, a) = self.at();
        // `_connect_feed` on every read, as Python did (it connects once).
        rc_call("liveValue", |b| b.curve_editor_connect_feed(h));
        rc_read(h, a, f64::NAN, ResponseCurveEditor::live_value)
    }

    fn live_value_set(self: Pin<&mut Self>, value: f64) {
        self.step("liveValue", |r| r.set_live(value));
    }

    fn live_output_get(&self) -> f64 {
        let (h, a) = self.at();
        rc_try(
            h,
            a,
            "liveOutput",
            f64::NAN,
            ResponseCurveEditor::live_output,
        )
    }

    fn live_in_use_get(&self) -> bool {
        let (h, a) = self.at();
        rc_read(h, a, true, ResponseCurveEditor::live_in_use)
    }

    fn live_in_use_set(self: Pin<&mut Self>, value: bool) {
        self.step("liveInUse", |r| r.set_live_in_use(value));
    }

    fn curve_color_get(&self) -> QString {
        let (h, a) = self.at();
        rc_read(h, a, QString::default(), |r| QString::from(r.curve_color()))
    }

    fn curve_color_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.step("curveColor", |r| r.set_curve_color(&value));
    }

    fn extra_curves_get(&self) -> QList<QVariant> {
        let (h, a) = self.at();
        rc_read(h, a, QList::default(), |r| match r.extra_curves() {
            Value::Array(items) => list_of(items),
            _ => QList::default(),
        })
    }

    fn extra_curves_set(self: Pin<&mut Self>, value: &QList<QVariant>) {
        let value = json_list(value);
        self.step("extraCurves", |r| r.set_extra_curves(value));
    }

    fn show_unchanged_get(&self) -> bool {
        let (h, a) = self.at();
        rc_read(h, a, false, ResponseCurveEditor::show_unchanged)
    }

    fn show_unchanged_set(self: Pin<&mut Self>, value: bool) {
        self.step("showUnchanged", |r| r.set_show_unchanged(value));
    }

    fn deadzone_get(&self) -> QVariant {
        let (h, a) = self.at();
        let Some((shared, outcome)) = rc_run(h, a, "deadzone", |r| Outcome {
            effects: Vec::new(),
            result: Ok(r.deadzone_object()),
        }) else {
            return QVariant::default();
        };
        if outcome.result == Ok(true) {
            shared.deadzone.set(qobject::new_rc_deadzone(a, h));
        }
        qobject::editor_object_variant(shared.deadzone.get())
    }

    fn selected_point_coord_get(&self) -> QPointF {
        let (h, a) = self.at();
        rc_try(h, a, "selectedPointCoord", QPointF::default(), |r| {
            r.selected_point_coord().map(point_f)
        })
    }

    fn line_points_get(&self) -> QList<QVariant> {
        let (h, a) = self.at();
        rc_try(h, a, "linePoints", QList::default(), |r| {
            let mut list = QList::<QVariant>::default();
            for p in r.line_points()? {
                list.append(QVariant::from(&point_f(p)));
            }
            Ok(list)
        })
    }

    fn control_points_get(&self) -> QList<QVariant> {
        let (h, a) = self.at();
        let Some((shared, outcome)) = rc_run(h, a, "controlPoints", |r| r.control_points()) else {
            return QList::default();
        };
        // The dot objects first (made with the model as parent), then their signals.
        let mut shown = Vec::new();
        if let Ok(read) = &outcome.result {
            let mut current = shared.current.borrow_mut();
            let mut dots = shared.dots.borrow_mut();
            if read.reset {
                current.clear();
            }
            while current.len() < read.views.len() {
                let id = dots.len();
                let address = qobject::new_rc_point(a, h, id as u64);
                dots.push((address, read.views[current.len()]));
                current.push(id);
            }
            for (i, view) in read.views.iter().enumerate() {
                dots[current[i]].1 = *view;
                shown.push(dots[current[i]].0);
            }
        }
        host::finish(h, "controlPoints", outcome, &mut RcSink { shared });
        let mut list = QList::<QVariant>::default();
        for address in shown {
            list.append(qobject::editor_object_variant(address));
        }
        list
    }

    fn is_symmetric_get(&self) -> bool {
        let (h, a) = self.at();
        rc_read(h, a, false, ResponseCurveEditor::is_symmetric)
    }

    fn is_symmetric_set(self: Pin<&mut Self>, value: bool) {
        self.step("isSymmetric", |r| r.set_symmetric(value));
    }

    fn curve_type_get(&self) -> QString {
        let (h, a) = self.at();
        rc_read(h, a, QString::default(), |r| QString::from(r.curve_type()))
    }

    fn curve_type_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.step("curveType", |r| r.set_curve_type(&value));
    }

    fn selected_point_get(&self) -> i32 {
        let (h, a) = self.at();
        rc_read(h, a, 0, |r| i32::try_from(r.selected_point()).unwrap_or(0))
    }

    fn selected_point_set(self: Pin<&mut Self>, value: i32) {
        self.step("selectedPoint", |r| r.set_selected_point(i64::from(value)));
    }

    fn set_live(self: Pin<&mut Self>, value: f64) {
        self.step("setLive", |r| r.set_live(value));
    }

    fn set_live_in_use(self: Pin<&mut Self>, value: bool) {
        self.step("setLiveInUse", |r| r.set_live_in_use(value));
    }

    fn set_curve_color(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.step("setCurveColor", |r| r.set_curve_color(&value));
    }

    fn set_extra_curves(self: Pin<&mut Self>, value: &QList<QVariant>) {
        let value = json_list(value);
        self.step("setExtraCurves", |r| r.set_extra_curves(value));
    }

    fn set_show_unchanged(self: Pin<&mut Self>, value: bool) {
        self.step("setShowUnchanged", |r| r.set_show_unchanged(value));
    }

    fn add_control_point(self: Pin<&mut Self>, x: f64, y: f64) {
        self.step("addControlPoint", |r| r.add_control_point(x, y));
    }

    fn remove_control_point(self: Pin<&mut Self>, idx: i32) {
        self.step("removeControlPoint", |r| {
            r.remove_control_point(i64::from(idx))
        });
    }

    fn set_control_point(self: Pin<&mut Self>, x: f64, y: f64, idx: i32, is_drag_event: bool) {
        self.step("setControlPoint", |r| {
            r.set_control_point(x, y, i64::from(idx), is_drag_event)
        });
    }

    fn set_control_handle(
        self: Pin<&mut Self>,
        x: f64,
        y: f64,
        idx: i32,
        handle: &QString,
        is_drag_event: bool,
    ) {
        let which = handle.to_string();
        self.step("setControlHandle", |r| {
            r.set_control_handle(x, y, i64::from(idx), &which, is_drag_event)
        });
    }

    fn update_selected_point(self: Pin<&mut Self>, x: f64, y: f64) {
        self.step("updateSelectedPoint", |r| r.update_selected_point(x, y));
    }

    fn set_widget_size(self: Pin<&mut Self>, size: i32) {
        self.step("setWidgetSize", |r| r.set_widget_size(i64::from(size)));
    }

    fn invert_curve(self: Pin<&mut Self>) {
        self.step("invertCurve", ResponseCurveEditor::invert_curve);
    }

    fn reset_to_default(self: Pin<&mut Self>) {
        self.step("resetToDefault", ResponseCurveEditor::reset_to_default);
    }

    fn trace_missed_press(self: Pin<&mut Self>, x: f64, y: f64) {
        self.step("traceMissedPress", |r| r.trace_missed_press(x, y));
    }

    fn begin_scale(self: Pin<&mut Self>, idx: i32, kind: &QString) -> bool {
        let kind = kind.to_string();
        self.step("beginScale", |r| r.begin_scale(i64::from(idx), &kind))
            .unwrap_or(false)
    }

    fn scale_to(self: Pin<&mut Self>, y: f64) {
        self.step("scaleTo", |r| r.scale_to(y));
    }

    fn redraw_elements(self: Pin<&mut Self>) {
        self.step("redrawElements", ResponseCurveEditor::redraw_elements);
    }

    fn flush_live(self: Pin<&mut Self>) {
        let (h, a) = self.at();
        if let Some(shared) = RC.with(|map| map.borrow().get(&h).cloned()) {
            shared.timer_on.set(false);
        }
        rc_step(h, a, "_flush_live", ResponseCurveEditor::flush_live);
    }
}

/// `_on_event` for an axis event of the editor's input (Python checked the event and read
/// its value): the value waits for the 33 ms timer, which starts when it is not running.
pub fn rc_live_event(handle: Handle, value: f64) {
    let Some(shared) = RC.with(|map| map.borrow().get(&handle).cloned()) else {
        return;
    };
    let start = match shared.rules.try_borrow_mut() {
        Ok(mut rules) => rules.live_event(value, shared.timer_on.get()),
        Err(_) => return,
    };
    if start {
        shared.timer_on.set(true);
        qobject::editor_later(shared.model, 33, &QString::from("flushLive"));
    }
}

/// The editor's `widget_size` (400 until QML sets it).
pub fn rc_widget_size(handle: Handle) -> i64 {
    rc_read(handle, 0, 400, ResponseCurveEditor::widget_size)
}

/// `keptCurves()`: every Curve type's kept curve by name, the current one included, as
/// `rc_write` curves (None: no such editor).
pub fn rc_kept_curves(handle: Handle) -> Option<Vec<(String, Value)>> {
    let shared = rc(handle, 0)?;
    let rules = shared.rules.try_borrow().ok()?;
    Some(
        rules
            .kept_curves()
            .into_iter()
            .map(|(name, curve)| (name.to_owned(), rc_curve_json(&curve)))
            .collect(),
    )
}

/// `restoreKept(kept)`: replaces the kept curves (the current curve is not touched).
pub fn rc_restore_kept(handle: Handle, kept: Vec<(String, Value)>) -> Result<(), SlotError> {
    let Some(shared) = rc(handle, 0) else {
        return Ok(());
    };
    let mut curves = Vec::new();
    for (name, v) in kept {
        let curve = rc_curve_of(&v).ok_or_else(|| SlotError::new("ValueError", "bad curve"))?;
        curves.push((name, curve));
    }
    let Ok(mut rules) = shared.rules.try_borrow_mut() else {
        return Ok(());
    };
    rules.restore_kept(curves)
}

/// Rust state behind `Deadzone`.
#[derive(Default)]
pub struct DeadzoneRust {
    handle: Handle,
}

impl qobject::Deadzone {
    fn set_handle(mut self: Pin<&mut Self>, handle: u64) {
        self.as_mut().rust_mut().handle = handle;
    }

    fn value(&self, index: usize) -> f64 {
        rc_read(self.rust().handle, 0, 0.0, |r| r.deadzone_get(index))
    }

    fn put(&self, index: usize, value: f64) {
        rc_step(self.rust().handle, 0, DEADZONE_NOTICES[index], |r| {
            r.deadzone_set(index, value)
        });
    }

    fn low_get(&self) -> f64 {
        self.value(0)
    }
    fn low_set(self: Pin<&mut Self>, value: f64) {
        self.put(0, value);
    }
    fn center_low_get(&self) -> f64 {
        self.value(1)
    }
    fn center_low_set(self: Pin<&mut Self>, value: f64) {
        self.put(1, value);
    }
    fn center_high_get(&self) -> f64 {
        self.value(2)
    }
    fn center_high_set(self: Pin<&mut Self>, value: f64) {
        self.put(2, value);
    }
    fn high_get(&self) -> f64 {
        self.value(3)
    }
    fn high_set(self: Pin<&mut Self>, value: f64) {
        self.put(3, value);
    }
}

/// Rust state behind one dot object (`ControlPoint`): its editor and number.
#[derive(Default)]
pub struct ControlPointRust {
    handle: Handle,
    id: usize,
}

impl qobject::ControlPoint {
    fn set_point(mut self: Pin<&mut Self>, handle: u64, id: u64) {
        self.as_mut().rust_mut().handle = handle;
        self.as_mut().rust_mut().id = usize::try_from(id).unwrap_or(usize::MAX);
    }

    /// The values the dot shows (kept with the dot: an old dot keeps its last values).
    fn view(&self) -> Option<PointView> {
        let shared = RC.with(|map| map.borrow().get(&self.rust().handle).cloned())?;
        let dots = shared.dots.borrow();
        dots.get(self.rust().id).map(|d| d.1)
    }

    fn center_get(&self) -> QPointF {
        self.view().map(|v| point_f(v.center)).unwrap_or_default()
    }
    fn handle_left_get(&self) -> QPointF {
        self.view()
            .and_then(|v| v.left)
            .map(point_f)
            .unwrap_or_default()
    }
    fn handle_right_get(&self) -> QPointF {
        self.view()
            .and_then(|v| v.right)
            .map(point_f)
            .unwrap_or_default()
    }
    fn has_handles_get(&self) -> bool {
        self.view().is_some_and(|v| v.has_handles())
    }
    fn has_left_get(&self) -> bool {
        self.view().is_some_and(|v| v.left.is_some())
    }
    fn has_right_get(&self) -> bool {
        self.view().is_some_and(|v| v.right.is_some())
    }
}
