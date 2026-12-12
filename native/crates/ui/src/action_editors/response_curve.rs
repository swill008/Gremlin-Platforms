// SPDX-License-Identifier: GPL-3.0-only

//! `ResponseCurveModel` (`action_plugins/response_curve/model.py`) and its `Deadzone`: the
//! editor of one Response Curve (05 S155 and the Curve screens). The point and handle moves,
//! Shift + drag scaling, kept curves per type, the live dot, the cached control-point objects
//! and the order of every signal. No Qt: see [`Effect`] and [`SlotError`].

use gremlin_actions::math;
use serde_json::Value;

use super::curve::{default_curve, py_index, Curve, Kind, Knot, P};
use super::{fixed, py_max, py_min, py_repr_str, Effect, Num, Outcome, SlotError};

/// Shift + drag scaling: the smallest factor (1 %) and the smallest |y| at the press that
/// can be scaled from.
const SCALE_MIN: f64 = 0.01;
const SCALE_MIN_START: f64 = 1e-3;
/// Closest two points may come along x.
const MIN_GAP: f64 = 1e-3;

/// One control point as the QML dot shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointView {
    pub center: (f64, f64),
    pub left: Option<(f64, f64)>,
    pub right: Option<(f64, f64)>,
}

impl PointView {
    pub fn has_handles(&self) -> bool {
        self.left.is_some() || self.right.is_some()
    }
}

/// What reading `controlPoints` did to the cached dot objects.
#[derive(Clone, Debug, PartialEq)]
pub struct PointsRead {
    pub views: Vec<PointView>,
    /// A new curve: the whole list of dot objects was made again.
    pub reset: bool,
    /// Dot objects made by this read (the model parents them to itself).
    pub created: usize,
}

struct Scale {
    start_y: f64,
    ys: Vec<f64>,
    factor: f64,
}

/// Qt's fuzzy `QPointF ==` coordinate compare.
fn fuzzy_eq(a: f64, b: f64) -> bool {
    if a == 0.0 || b == 0.0 {
        (a - b).abs() <= 1e-12
    } else {
        (a - b).abs() * 1e12 <= a.abs().min(b.abs())
    }
}

fn point_eq(a: (f64, f64), b: (f64, f64)) -> bool {
    fuzzy_eq(a.0, b.0) && fuzzy_eq(a.1, b.1)
}

fn opt_eq(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => point_eq(a, b),
        _ => false,
    }
}

fn same_view(a: &PointView, b: &PointView) -> bool {
    point_eq(a.center, b.center) && opt_eq(a.left, b.left) && opt_eq(a.right, b.right)
}

/// Python `==` of two JSON values where an int and a float of the same size are equal.
pub fn py_json_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y,
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| py_json_eq(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| py_json_eq(v, w)))
        }
        _ => a == b,
    }
}

/// `_same_device`: equal, or equal without braces and in lower case.
pub fn same_device(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim_matches(|c| c == '{' || c == '}').to_lowercase();
    a == b || norm(a) == norm(b)
}

/// The editor of one Response Curve.
pub struct ResponseCurveEditor {
    detached: bool,
    /// `trace.window_on()`: set by the caller before each call.
    pub trace_on: bool,
    curve: Curve,
    /// Bumped whenever the data's curve object is replaced (Python's `is not` test).
    curve_gen: u64,
    deadzone: [f64; 4],
    deadzone_made: bool,
    widget_size: i64,
    selected: i64,
    cache: Vec<PointView>,
    cache_fresh: Vec<bool>,
    cache_gen: Option<u64>,
    dragging: Option<(String, i64)>,
    scale: Option<Scale>,
    live: f64,
    live_pending: Option<f64>,
    live_in_use: bool,
    curve_color: String,
    extra_curves: Value,
    show_unchanged: bool,
    kept: Vec<(Kind, Curve)>,
    out: Vec<Effect>,
}

type Done<T = ()> = Outcome<T>;

impl ResponseCurveEditor {
    /// A new editor on the action's deadzone and curve. `detached`: the data is in no
    /// profile (the Sensitivity window's copy).
    pub fn new(curve: Curve, deadzone: [f64; 4], detached: bool) -> Self {
        ResponseCurveEditor {
            detached,
            trace_on: false,
            curve,
            curve_gen: 0,
            deadzone,
            deadzone_made: false,
            widget_size: 400,
            selected: 0,
            cache: Vec::new(),
            cache_fresh: Vec::new(),
            cache_gen: None,
            dragging: None,
            scale: None,
            live: f64::NAN,
            live_pending: None,
            live_in_use: true,
            curve_color: String::new(),
            extra_curves: Value::Array(Vec::new()),
            show_unchanged: false,
            kept: Vec::new(),
            out: Vec::new(),
        }
    }

    pub fn curve(&self) -> &Curve {
        &self.curve
    }

    pub fn deadzone_values(&self) -> [f64; 4] {
        self.deadzone
    }

    /// The owner puts another curve into the data (Undo, restore): dots are made anew. The
    /// data's `curve` is an `EditNoted` attribute and a new curve object is always another
    /// value, so it is a counted edit.
    pub fn replace_curve(&mut self, curve: Curve) -> Done {
        self.run(|s| {
            s.curve = curve;
            s.out.push(Effect::EditNoted);
            s.curve_gen += 1;
            Ok(())
        })
    }

    /// The data was changed by someone else (the Sensitivity window, Undo): the editor takes
    /// it in without an edit of its own. `new_object`: the data holds another curve object
    /// (Python's `is not` test), so the dots are made anew.
    pub fn adopt(&mut self, curve: Curve, deadzone: [f64; 4], new_object: bool) {
        self.curve = curve;
        self.deadzone = deadzone;
        if new_object {
            self.curve_gen += 1;
        }
    }

    /// The values the dot objects hold now (the dots QML was given, by index).
    pub fn cached_views(&self) -> &[PointView] {
        &self.cache
    }

    /// Bumped whenever the editor put another curve object into the data.
    pub fn curve_generation(&self) -> u64 {
        self.curve_gen
    }

    pub fn is_detached(&self) -> bool {
        self.detached
    }

    /// The owner changed the data's deadzone itself.
    pub fn set_deadzone_raw(&mut self, deadzone: [f64; 4]) {
        self.deadzone = deadzone;
    }

    fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Done<T> {
        self.out.clear();
        let result = f(self);
        if let Err(SlotError {
            logged: Some(message),
            ..
        }) = &result
        {
            self.out.push(Effect::Log("ERROR", message.clone()));
        }
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    fn action_edited(&mut self) {
        if self.detached {
            self.out.push(Effect::Signal("edited"));
        } else {
            self.out.push(Effect::ActionsChanged);
        }
    }

    /// One signal of the model as Python delivers it: the program's `_action_edited` (every
    /// notify signal but the display-only ones), then `liveChanged` after the curve ones,
    /// then whoever listens (QML).
    fn emit(&mut self, name: &'static str) {
        if matches!(
            name,
            "actionChanged"
                | "changed"
                | "deadzoneChanged"
                | "curveChanged"
                | "controlPointChanged"
                | "selectedPointChanged"
        ) {
            self.action_edited();
        }
        if matches!(name, "curveChanged" | "controlPointChanged") {
            self.emit("liveChanged");
        }
        self.out.push(Effect::Signal(name));
    }

    fn trace(&mut self, text: String) {
        if self.trace_on {
            self.out.push(Effect::Trace("Response Curve", text));
        }
    }

    // ---- properties -------------------------------------------------------------------

    /// `curveType`.
    pub fn curve_type(&self) -> &'static str {
        self.curve.kind.name()
    }

    /// `isSymmetric`.
    pub fn is_symmetric(&self) -> bool {
        self.curve.is_symmetric()
    }

    /// `selectedPoint`.
    pub fn selected_point(&self) -> i64 {
        self.selected
    }

    pub fn widget_size(&self) -> i64 {
        self.widget_size
    }

    pub fn live_in_use(&self) -> bool {
        self.live_in_use
    }

    pub fn curve_color(&self) -> &str {
        &self.curve_color
    }

    pub fn extra_curves(&self) -> &Value {
        &self.extra_curves
    }

    pub fn show_unchanged(&self) -> bool {
        self.show_unchanged
    }

    /// `liveValue` (the model also connects the input feed on this first read).
    pub fn live_value(&self) -> f64 {
        self.live
    }

    /// `liveOutput`: NaN without a live value; the deadzone, then the curve.
    pub fn live_output(&self) -> Result<f64, SlotError> {
        if self.live.is_nan() {
            return Ok(f64::NAN);
        }
        let d = self.deadzone;
        let shaped = math::deadzone(self.live, d[0], d[1], d[2], d[3]);
        self.curve.eval(shaped)
    }

    /// `deadzone`: the sub-object, made on the first read (true) and tied to `liveChanged`
    /// (and, detached, `edited`).
    pub fn deadzone_object(&mut self) -> bool {
        !std::mem::replace(&mut self.deadzone_made, true)
    }

    /// `Deadzone.low / centerLow / centerHigh / high` (index 0..3).
    pub fn deadzone_get(&self, index: usize) -> f64 {
        self.deadzone[index]
    }

    /// `Deadzone._set_value`: an edit only when the value differs; `lowModified` etc. are
    /// delivered after `liveChanged` (and `edited`, detached).
    pub fn deadzone_set(&mut self, index: usize, value: f64) -> Done {
        const NOTICES: [&str; 4] = [
            "deadzone.lowModified",
            "deadzone.centerLowModified",
            "deadzone.centerHighModified",
            "deadzone.highModified",
        ];
        self.run(|s| {
            if value != s.deadzone[index] {
                s.deadzone[index] = value;
                s.out.push(Effect::NoteEdit);
                if s.deadzone_made {
                    s.emit("liveChanged");
                    if s.detached {
                        s.out.push(Effect::Signal("edited"));
                    }
                }
                s.out.push(Effect::Signal(NOTICES[index]));
            }
            Ok(())
        })
    }

    /// `selectedPointCoord`.
    pub fn selected_point_coord(&self) -> Result<(f64, f64), SlotError> {
        let i = self.index(self.selected).ok_or_else(SlotError::index)?;
        Ok(self.center_of(i))
    }

    fn index(&self, i: i64) -> Option<usize> {
        py_index(self.curve.len(), i)
    }

    fn center_of(&self, i: usize) -> (f64, f64) {
        match self.curve.kind {
            Kind::CubicBezierSpline => self.curve.knots[i].center.xy(),
            _ => self.curve.points[i].xy(),
        }
    }

    /// `linePoints`: 201 points of the curve in widget pixels.
    pub fn line_points(&self) -> Result<Vec<(f64, f64)>, SlotError> {
        let scaling = self.widget_size as f64 / 2.0;
        let size = self.widget_size as f64;
        let mut points = Vec::with_capacity(201);
        for i in -100..=100 {
            let x = f64::from(i) / 100.0;
            let y = self.curve.eval(x)?;
            points.push(((x + 1.0) * scaling, size - (y + 1.0) * scaling));
        }
        Ok(points)
    }

    fn point_values(&self) -> Vec<PointView> {
        match self.curve.kind {
            Kind::CubicBezierSpline => self
                .curve
                .knots
                .iter()
                .map(|k| PointView {
                    center: k.center.xy(),
                    left: k.left.map(P::xy),
                    right: k.right.map(P::xy),
                })
                .collect(),
            _ => self
                .curve
                .points
                .iter()
                .map(|p| PointView {
                    center: p.xy(),
                    left: None,
                    right: None,
                })
                .collect(),
        }
    }

    /// `controlPoints`: the dots, the same objects moved to the curve's values on every
    /// read; an existing dot whose values differ emits its own `changed`.
    pub fn control_points(&mut self) -> Done<PointsRead> {
        self.run(|s| Ok(s.read_points()))
    }

    fn read_points(&mut self) -> PointsRead {
        let mut reset = false;
        if self.cache_gen != Some(self.curve_gen) {
            self.cache.clear();
            self.cache_fresh.clear();
            self.cache_gen = Some(self.curve_gen);
            reset = true;
        }
        let values = self.point_values();
        let mut created = 0;
        while self.cache.len() < values.len() {
            self.cache.push(PointView {
                center: (0.0, 0.0),
                left: None,
                right: None,
            });
            self.cache_fresh.push(true);
            created += 1;
        }
        for (i, value) in values.iter().enumerate() {
            if self.cache_fresh[i] {
                self.cache_fresh[i] = false;
                self.cache[i] = *value;
            } else if !same_view(value, &self.cache[i]) {
                self.cache[i] = *value;
                self.out.push(Effect::ItemSignal("point.changed", i));
            }
        }
        // The dots keep the values they had when the new ones are fuzzy-equal.
        PointsRead {
            views: self.cache[..values.len()].to_vec(),
            reset,
            created,
        }
    }

    // ---- slots ------------------------------------------------------------------------

    /// `addControlPoint(x, y)`.
    pub fn add_control_point(&mut self, x: f64, y: f64) -> Done {
        self.run(|s| {
            s.curve.add_control_point(x, y)?;
            s.trace(format!("point added at ({}, {})", fixed(x, 3), fixed(y, 3)));
            s.emit("controlPointChanged");
            s.emit("curveChanged");
            s.emit("selectedPointChanged");
            Ok(())
        })
    }

    /// `removeControlPoint(idx)`.
    pub fn remove_control_point(&mut self, idx: i64) -> Done {
        self.run(|s| {
            let count = s.curve.len();
            s.curve.remove_control_point(idx)?;
            if s.curve.len() != count {
                s.trace(format!("point {idx} deleted"));
            }
            s.set_selected(0);
            s.redraw();
            Ok(())
        })
    }

    /// `setControlPoint(x, y, idx, is_drag_event)`.
    pub fn set_control_point(&mut self, x: f64, y: f64, idx: i64, drag: bool) -> Done {
        self.run(|s| s.set_control_point_in(x, y, idx, drag))
    }

    fn set_control_point_in(
        &mut self,
        x: f64,
        y: f64,
        idx: i64,
        drag: bool,
    ) -> Result<(), SlotError> {
        if self.curve.kind == Kind::CubicBezierSpline {
            return self.set_handle_in(x, y, idx, "center", drag);
        }
        let Some((x, y)) = self.allowed_move(x, y, idx) else {
            return Ok(());
        };
        // `_allowed_move` only lets valid indices through.
        self.curve.set_control_point(x, y, idx as usize)?;
        self.note_drag("point", idx, drag);
        self.emit("curveChanged");
        self.emit("selectedPointChanged");
        if !drag {
            self.emit("controlPointChanged");
        }
        Ok(())
    }

    /// `setControlHandle(x, y, idx, handle, is_drag_event)`.
    pub fn set_control_handle(
        &mut self,
        x: f64,
        y: f64,
        idx: i64,
        handle: &str,
        drag: bool,
    ) -> Done {
        self.run(|s| s.set_handle_in(x, y, idx, handle, drag))
    }

    fn set_handle_in(
        &mut self,
        x: f64,
        y: f64,
        idx: i64,
        handle: &str,
        drag: bool,
    ) -> Result<(), SlotError> {
        let n = self.curve.len();
        if !(0 <= idx && (idx as usize) < n) {
            return Ok(());
        }
        let i = idx as usize;
        let is_bezier = self.curve.kind == Kind::CubicBezierSpline;
        // A point curve's points have no `.center` / `.handle_left` / `.handle_right`.
        let no_attr = |name: &str| {
            SlotError::new(
                "AttributeError",
                format!("'Point2D' object has no attribute '{name}'"),
            )
        };
        let mirror = n - i - 1;
        if handle == "center" {
            let Some((x, y)) = self.allowed_move(x, y, idx) else {
                return Ok(());
            };
            if !is_bezier {
                return Err(no_attr("center"));
            }
            let c = self.curve.knots[i].center;
            let (dx, dy) = (x - c.x.v, y - c.y.v);
            move_center(&mut self.curve.knots[i], dx, dy);
            if self.curve.is_symmetric() {
                move_center(&mut self.curve.knots[mirror], -dx, -dy);
            }
            self.emit("selectedPointChanged");
            if !drag {
                self.emit("controlPointChanged");
            }
        }
        if handle == "left" {
            if !is_bezier {
                return Err(no_attr("handle_left"));
            }
            if let Some(left) = self.curve.knots[i].left {
                let (dx, dy) = (x - left.x.v, y - left.y.v);
                move_handle(&mut self.curve.knots[i].left, dx, dy)?;
                if self.curve.is_symmetric() {
                    move_handle(&mut self.curve.knots[mirror].right, -dx, -dy)?;
                }
            }
        } else if handle == "right" {
            if !is_bezier {
                return Err(no_attr("handle_right"));
            }
            if let Some(right) = self.curve.knots[i].right {
                let (dx, dy) = (x - right.x.v, y - right.y.v);
                move_handle(&mut self.curve.knots[i].right, dx, dy)?;
                if self.curve.is_symmetric() {
                    move_handle(&mut self.curve.knots[mirror].left, -dx, -dy)?;
                }
            }
        }
        self.curve.fit()?;
        let kind = if handle == "center" {
            "point".to_owned()
        } else {
            format!("{handle} handle")
        };
        self.note_drag_kind(kind, idx, drag);
        self.emit("curveChanged");
        Ok(())
    }

    /// `_allowed_move`: where point idx may go, or None for no move.
    fn allowed_move(&self, x: f64, y: f64, idx: i64) -> Option<(f64, f64)> {
        let n = self.curve.len();
        if !(0 <= idx && (idx as usize) < n) {
            return None;
        }
        let idx = idx as usize;
        let mut x = math::clamp(x, -1.0, 1.0);
        let y = math::clamp(y, -1.0, 1.0);
        let sym = self.curve.is_symmetric();
        if sym && n % 2 == 1 && idx == n / 2 {
            return None;
        }
        if idx == 0 {
            x = -1.0;
        } else if idx == n - 1 {
            x = 1.0;
        } else {
            let mut low = self.center_of(idx - 1).0 + MIN_GAP;
            let mut high = self.center_of(idx + 1).0 - MIN_GAP;
            if sym && idx != n - 1 - idx {
                let mirror = n - 1 - idx;
                if 0 < mirror && mirror < n - 1 {
                    low = py_max(low, -(self.center_of(mirror + 1).0 - MIN_GAP));
                    high = py_min(high, -(self.center_of(mirror - 1).0 + MIN_GAP));
                }
            }
            if low > high {
                x = self.center_of(idx).0;
            } else {
                x = math::clamp(x, low, high);
            }
        }
        Some((x, y))
    }

    fn note_drag(&mut self, kind: &str, idx: i64, drag: bool) {
        self.note_drag_kind(kind.to_owned(), idx, drag);
    }

    fn note_drag_kind(&mut self, kind: String, idx: i64, drag: bool) {
        if drag {
            self.dragging = Some((kind, idx));
        } else {
            self.trace_moved(&kind, idx);
        }
    }

    fn trace_moved(&mut self, kind: &str, idx: i64) {
        if !self.trace_on {
            return;
        }
        let n = self.curve.len();
        if !(0 <= idx && (idx as usize) < n) {
            return;
        }
        let i = idx as usize;
        let mut at = self.center_of(i);
        if self.curve.kind == Kind::CubicBezierSpline {
            let k = self.curve.knots[i];
            if kind == "left handle" {
                at = k.left.map_or(at, P::xy);
            } else if kind == "right handle" {
                at = k.right.map_or(at, P::xy);
            }
        }
        self.trace(format!(
            "{kind} {idx} moved to ({}, {})",
            fixed(at.0, 3),
            fixed(at.1, 3)
        ));
    }

    /// `updateSelectedPoint(x, y)`.
    pub fn update_selected_point(&mut self, x: f64, y: f64) -> Done {
        self.run(|s| {
            let sel = s.selected;
            if s.curve.kind == Kind::CubicBezierSpline {
                s.set_handle_in(x, y, sel, "center", false)
            } else {
                s.set_control_point_in(x, y, sel, false)
            }
        })
    }

    /// `setWidgetSize(size)`.
    pub fn set_widget_size(&mut self, size: i64) -> Done {
        self.run(|s| {
            s.widget_size = size;
            s.emit("curveChanged");
            s.emit("controlPointChanged");
            Ok(())
        })
    }

    /// `invertCurve()`.
    pub fn invert_curve(&mut self) -> Done {
        self.run(|s| {
            s.curve.invert()?;
            s.trace("Invert Curve".to_owned());
            s.emit("curveChanged");
            s.emit("controlPointChanged");
            s.emit("selectedPointChanged");
            Ok(())
        })
    }

    /// `resetToDefault()`.
    pub fn reset_to_default(&mut self) -> Done {
        self.run(|s| {
            let mut curve = default_curve(s.curve.kind)?;
            curve.set_symmetric(s.curve.is_symmetric())?;
            let kind = curve.kind;
            s.curve = curve;
            s.out.push(Effect::EditNoted);
            s.curve_gen += 1;
            s.kept.retain(|(k, _)| *k != kind);
            s.trace("reset to default".to_owned());
            s.selected = middle_index(&s.curve) as i64;
            s.emit("selectedPointChanged");
            s.emit("curveChanged");
            s.emit("controlPointChanged");
            Ok(())
        })
    }

    /// `traceMissedPress(x, y)`.
    pub fn trace_missed_press(&mut self, x: f64, y: f64) -> Done {
        self.run(|s| {
            if !s.trace_on {
                return Ok(());
            }
            let mut best: Option<(f64, &'static str, usize, (f64, f64))> = None;
            for (i, v) in s.point_values().iter().enumerate() {
                let kinds = [
                    ("point", Some(v.center)),
                    ("left handle", v.left),
                    ("right handle", v.right),
                ];
                for (kind, at) in kinds {
                    let Some(at) = at else { continue };
                    let d = (at.0 - x).hypot(at.1 - y);
                    if best.is_none_or(|b| d < b.0) {
                        best = Some((d, kind, i, at));
                    }
                }
            }
            let mut text = format!("press missed at ({}, {})", fixed(x, 3), fixed(y, 3));
            if let Some((d, kind, i, at)) = best {
                let px = d * s.widget_size as f64 / 2.0;
                text += &format!(
                    "; nearest {kind} {i} at ({}, {}), {} px",
                    fixed(at.0, 3),
                    fixed(at.1, 3),
                    fixed(px, 0)
                );
            }
            s.trace(text);
            Ok(())
        })
    }

    /// `beginScale(idx, kind)`: false for a plain drag.
    pub fn begin_scale(&mut self, idx: i64, kind: &str) -> Done<bool> {
        self.run(|s| {
            s.scale = None;
            let n = s.curve.len();
            if !(0 <= idx && (idx as usize) < n) {
                return Ok(false);
            }
            let i = idx as usize;
            let mut at = s.center_of(i);
            if s.curve.kind == Kind::CubicBezierSpline {
                let k = s.curve.knots[i];
                if kind == "left" {
                    if let Some(l) = k.left {
                        at = l.xy();
                    }
                } else if kind == "right" {
                    if let Some(r) = k.right {
                        at = r.xy();
                    }
                }
            }
            if at.1.abs() < SCALE_MIN_START {
                return Ok(false);
            }
            let ys = s.curve.ys_mut().into_iter().map(|n| n.v).collect();
            s.scale = Some(Scale {
                start_y: at.1,
                ys,
                factor: 1.0,
            });
            Ok(true)
        })
    }

    /// `scaleTo(y)`.
    pub fn scale_to(&mut self, y: f64) -> Done {
        self.run(|s| {
            let Some(scale) = s.scale.take() else {
                return Ok(());
            };
            let factor = y / scale.start_y;
            let mut largest = 0.0_f64;
            for v in &scale.ys {
                largest = py_max(largest, v.abs());
            }
            let high = if largest > 0.0 {
                py_max(1.0, 1.0 / largest)
            } else {
                1.0
            };
            let factor = math::clamp(factor, SCALE_MIN, high);
            for (p, v) in s.curve.ys_mut().into_iter().zip(&scale.ys) {
                *p = Num::f(v * factor);
            }
            s.scale = Some(Scale { factor, ..scale });
            s.curve.fit()?;
            s.read_points();
            s.emit("curveChanged");
            s.emit("selectedPointChanged");
            Ok(())
        })
    }

    /// `redrawElements()`.
    pub fn redraw_elements(&mut self) -> Done {
        self.run(|s| {
            s.redraw();
            Ok(())
        })
    }

    fn redraw(&mut self) {
        if let Some(scale) = self.scale.take() {
            if scale.factor != 1.0 {
                self.trace(format!("scaled to {} %", fixed(scale.factor * 100.0, 0)));
            }
        }
        if let Some((kind, idx)) = self.dragging.take() {
            self.trace_moved(&kind, idx);
        }
        self.emit("changed");
        self.emit("curveChanged");
        self.emit("controlPointChanged");
    }

    /// `isSymmetric = value`.
    pub fn set_symmetric(&mut self, value: bool) -> Done {
        self.run(|s| {
            if s.curve.is_symmetric() != value {
                s.curve.set_symmetric(value)?;
                s.trace(format!("Symmetric {}", if value { "on" } else { "off" }));
                s.emit("curveChanged");
                s.emit("controlPointChanged");
                s.emit("selectedPointChanged");
                s.emit("changed");
            }
            Ok(())
        })
    }

    /// `curveType = name`: KeyError for an unknown name.
    pub fn set_curve_type(&mut self, name: &str) -> Done {
        self.run(|s| {
            let Some(kind) = Kind::from_name(name) else {
                return Err(SlotError::new("KeyError", py_repr_str(name)));
            };
            if kind != s.curve.kind {
                let old = s.curve.kind.name();
                let current = s.curve.clone();
                let current_symmetric = current.is_symmetric();
                set_kept(&mut s.kept, current.kind, current);
                let kept = s
                    .kept
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map(|(_, c)| c.clone());
                if let Some(kept) = kept {
                    s.curve = kept;
                    s.out.push(Effect::EditNoted);
                    s.curve_gen += 1;
                } else {
                    s.curve = default_curve(kind)?;
                    s.out.push(Effect::EditNoted);
                    s.curve_gen += 1;
                    s.curve.set_symmetric(current_symmetric)?;
                }
                s.trace(format!("curve type {old} -> {name}"));
                let mid = middle_index(&s.curve) as i64;
                s.set_selected(mid);
                s.emit("curveChanged");
                s.emit("controlPointChanged");
            }
            Ok(())
        })
    }

    /// `selectedPoint = index`.
    pub fn set_selected_point(&mut self, index: i64) -> Done {
        self.run(|s| {
            s.set_selected(index);
            Ok(())
        })
    }

    fn set_selected(&mut self, index: i64) {
        if self.selected != index {
            self.selected = index;
            self.emit("selectedPointChanged");
        }
    }

    /// `keptCurves()`: copies of every type's kept curve, the current one included, in
    /// Python's dict order.
    pub fn kept_curves(&self) -> Vec<(&'static str, Curve)> {
        let mut found: Vec<(Kind, Curve)> = self.kept.clone();
        set_kept(&mut found, self.curve.kind, self.curve.clone());
        found.into_iter().map(|(k, c)| (k.name(), c)).collect()
    }

    /// `restoreKept(kept)`: KeyError for an unknown name.
    pub fn restore_kept(&mut self, kept: Vec<(String, Curve)>) -> Result<(), SlotError> {
        let mut found = Vec::new();
        for (name, curve) in kept {
            let kind = Kind::from_name(&name)
                .ok_or_else(|| SlotError::new("KeyError", py_repr_str(&name)))?;
            set_kept(&mut found, kind, curve);
        }
        self.kept = found;
        Ok(())
    }

    // ---- live dot and drawing options -------------------------------------------------

    /// `setLive(value)` and the `liveValue` setter.
    pub fn set_live(&mut self, value: f64) -> Done {
        self.run(|s| {
            let value = if value.is_nan() {
                value
            } else {
                math::clamp(value, -1.0, 1.0)
            };
            if value == s.live || (value.is_nan() && s.live.is_nan()) {
                return Ok(());
            }
            s.live = value;
            s.emit("liveChanged");
            Ok(())
        })
    }

    /// `_on_event` for an axis event of this input (the caller checked type, identifier and
    /// device with [`same_device`], and read the value): true when the 33 ms timer must start.
    pub fn live_event(&mut self, value: f64, timer_active: bool) -> bool {
        self.live_pending = Some(value);
        !timer_active
    }

    /// `_flush_live` (the 33 ms timer fired).
    pub fn flush_live(&mut self) -> Done {
        match self.live_pending.take() {
            Some(value) => self.set_live(value),
            None => self.run(|_| Ok(())),
        }
    }

    /// `setLiveInUse(value)`.
    pub fn set_live_in_use(&mut self, value: bool) -> Done {
        self.run(|s| {
            if value != s.live_in_use {
                s.live_in_use = value;
                s.emit("liveInUseChanged");
            }
            Ok(())
        })
    }

    /// `setCurveColor(value)`.
    pub fn set_curve_color(&mut self, value: &str) -> Done {
        self.run(|s| {
            if value != s.curve_color {
                s.curve_color = value.to_owned();
                s.emit("curveColorChanged");
            }
            Ok(())
        })
    }

    /// `setExtraCurves(value)`.
    pub fn set_extra_curves(&mut self, value: Value) -> Done {
        self.run(|s| {
            if !py_json_eq(&value, &s.extra_curves) {
                s.extra_curves = value;
                s.emit("extraCurvesChanged");
            }
            Ok(())
        })
    }

    /// `setShowUnchanged(value)`.
    pub fn set_show_unchanged(&mut self, value: bool) -> Done {
        self.run(|s| {
            if value != s.show_unchanged {
                s.show_unchanged = value;
                s.emit("showUnchangedChanged");
            }
            Ok(())
        })
    }
}

fn set_kept(kept: &mut Vec<(Kind, Curve)>, kind: Kind, curve: Curve) {
    match kept.iter_mut().find(|(k, _)| *k == kind) {
        Some(slot) => slot.1 = curve,
        None => kept.push((kind, curve)),
    }
}

/// `_middle_index`: the point nearest x = 0 (the first of equals).
fn middle_index(curve: &Curve) -> usize {
    let xs: Vec<f64> = curve.centers_sorted().into_iter().map(|p| p.0).collect();
    let mut best = 0;
    for (i, x) in xs.iter().enumerate() {
        if x.abs() < xs[best].abs() {
            best = i;
        }
    }
    best
}

/// `_move_control_center`: the handles keep their place relative to the centre.
fn move_center(knot: &mut Knot, dx: f64, dy: f64) {
    if let Some(l) = &mut knot.left {
        l.x = l.x.add_f(dx);
        l.y = l.y.add_f(dy);
    }
    if let Some(r) = &mut knot.right {
        r.x = r.x.add_f(dx);
        r.y = r.y.add_f(dy);
    }
    knot.center.x = knot.center.x.add_f(dx);
    knot.center.y = knot.center.y.add_f(dy);
}

/// `_move_control_handle`: a missing handle (a mirror end point) is Python's AttributeError.
fn move_handle(handle: &mut Option<P>, dx: f64, dy: f64) -> Result<(), SlotError> {
    let h = handle.as_mut().ok_or_else(|| {
        SlotError::new("AttributeError", "'NoneType' object has no attribute 'x'")
    })?;
    h.x = h.x.add_f(dx);
    h.y = h.y.add_f(dy);
    Ok(())
}

/// A dump of the editor's state in the golden files' text form.
pub fn dump_curve(curve: &Curve) -> String {
    let pt = |p: &P| format!("({},{})", p.x.repr(), p.y.repr());
    match curve.kind {
        Kind::CubicBezierSpline => {
            let knots: Vec<String> = curve
                .knots
                .iter()
                .map(|k| {
                    format!(
                        "[{} L{} R{}]",
                        pt(&k.center),
                        k.left.as_ref().map_or("None".to_owned(), pt),
                        k.right.as_ref().map_or("None".to_owned(), pt)
                    )
                })
                .collect();
            knots.join(" ")
        }
        _ => curve.points.iter().map(pt).collect::<Vec<_>>().join(" "),
    }
}

#[cfg(test)]
mod tests;
