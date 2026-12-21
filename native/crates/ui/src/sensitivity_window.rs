// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's rules (05 S155-S160, S126, S127; moved from
//! `gremlin/ui/sensitivity_window.py`): what one axis's Normal and Precision curves are, how
//! each setter changes them, the Stick at table and graph lines, the window's own Undo/Redo,
//! the save problem and the Output now line.
//!
//! No Qt. The curve maths are the owners' in `gremlin_actions::math` (Axis Sensitivity,
//! Response Curve with its Cubic Bezier Spline); this file only ports `basic_to_bezier`
//! (`gremlin/axis_shaping.py`) and `bezier_through` (`gremlin/spline.py`, with slopes given).
//!
//! What stays with Python until the window's model moves (see the contract in the report):
//! reading the axis back from the profile (`recognise`), writing it (Save, Remove, one Undo
//! step on the page), the page's pane checks, the Advanced curve editors
//! (`ResponseCurveModel`: the live dot, the faint other curve, the kept curves per Curve
//! type), Press… and the input feed, the live-value timer, and the Run state. They reach the
//! rules through the plain inputs below (`running`, `live`, `item_present`, `pane_holds`, the
//! button test and the Advanced curves the editors hand back).
//!
//! Every method that Python calls a slot or a property getter has the same name in snake
//! case. Signals the Python model emits are counted in [`Rules::signals`] so the model can
//! emit them again in the same order; the trace lines it writes are collected in
//! [`Rules::trace`] (the model drains them when the Window row is ticked).

use gremlin_actions::math::{
    clamp_curvature, clamp_output_range, py_max, py_min, response_value, sensitivity,
    try_response_value, Curve, GentleEnd, SensitivityShape,
};
use gremlin_core::pytext;

/// What Python raises where the window evaluates a curve or turns a value into a whole
/// number. The rules return it and the model raises the same exception in the same slot or
/// property getter. Nothing is changed before it is raised: the state is as it was, the
/// getter gives no value to QML, and a connected slot (`_feed_editors` on `changed`) stops
/// at that point while the emitter goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PyError {
    /// `ZeroDivisionError`: a Cubic Bezier Spline segment whose lookup has the same x twice.
    ZeroDivision,
    /// `ValueError`: `int(nan)`.
    Value,
    /// `OverflowError`: `int(inf)` or `round(inf)`.
    Overflow,
}

impl PyError {
    /// The exception class name.
    pub fn class(self) -> &'static str {
        match self {
            PyError::ZeroDivision => "ZeroDivisionError",
            PyError::Value => "ValueError",
            PyError::Overflow => "OverflowError",
        }
    }

    /// The exception's text (`str(exc)`).
    pub fn message(self) -> &'static str {
        match self {
            PyError::ZeroDivision => "float division by zero",
            PyError::Value => "cannot convert float NaN to integer",
            PyError::Overflow => "cannot convert float infinity to integer",
        }
    }
}

/// Points of each graph line, x from -1 to 1.
pub const GRAPH_SAMPLES: usize = 101;
/// Window Undo steps kept.
pub const UNDO_LIMIT: usize = 50;
/// The Advanced curve's default deadzone.
pub const DEFAULT_DEADZONE: [f64; 4] = [-1.0, 0.0, 0.0, 1.0];
/// Stick at: parts of the travel the table shows.
pub const STICK_AT: [f64; 4] = [0.25, 0.5, 0.75, 1.0];
/// The slope given to a Bezier handle is capped (`BEZIER_SLOPE_MAX`).
pub const BEZIER_SLOPE_MAX: f64 = 10.0;

/// Quick picks, in the order Python lists them: name, curvature, output range %.
pub const QUICK_PICKS: [(&str, i64, i64); 4] = [
    ("linear", 0, 100),
    ("gentle", 40, 100),
    ("very gentle", 80, 100),
    ("half speed", 0, 50),
];

pub const NORMAL_LABEL: &str = "Normal";
pub const PRECISION_LABEL: &str = "Precision";
/// The Condition's label (names the trace line "Precision on").
pub const CONDITION_LABEL: &str = "Precision";
pub const NORMAL_COLOR: &str = "#3e65ff";
pub const PRECISION_COLOR: &str = "#ff7f0e";

pub const RUNNING: &str = "Stop the profile to edit.";
/// The three reasons below name an axis: the window puts "<axis name>: " in front
/// (`axis_problem`; 05 S155, D-SENS-CLEANUP 2a). `RUNNING` is about the profile, not an axis.
pub const NO_BUTTON: &str = "bind a precision button to save.";
pub const PANE_OPEN: &str = "close its action editor first.";
pub const NO_AXIS: &str = "not found.";

/// The whole sentence for the user: "<axis name>: <reason>"; `RUNNING` and "" stay as they are.
pub fn axis_problem(name: &str, reason: &str) -> String {
    if reason.is_empty() || reason == RUNNING {
        reason.to_owned()
    } else {
        format!("{name}: {reason}")
    }
}

/// An axis's name from the axis list's rows (`{key, name, has}`); its key when the list does
/// not hold it.
pub fn axis_name(axes: &[serde_json::Value], key: &str) -> String {
    let field = |row: &serde_json::Value, f: &str| {
        row.get(f)
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    axes.iter()
        .find(|row| field(row, "key") == key)
        .map(|row| field(row, "name"))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| key.to_owned())
}

/// What stops a kept axis being written, asked of the page only at Save (05 S156,
/// D-SENS-CLEANUP 2a): its axis row is gone, or its action editor is open with changes. `keys`
/// are the kept axes in write order; the first with a problem is named, "" when none has one.
pub fn kept_write_problem(
    axes: &[serde_json::Value],
    keys: &[String],
    present: &mut dyn FnMut(&str) -> bool,
    pane_open: &mut dyn FnMut(&str) -> bool,
) -> String {
    for key in keys {
        let reason = if !present(key) {
            NO_AXIS
        } else if pane_open(key) {
            PANE_OPEN
        } else {
            continue;
        };
        return axis_problem(&axis_name(axes, key), reason);
    }
    String::new()
}

/// What the bottom bar shows: the live reason, else the one Save stopped on (`refused`, kept
/// until the next edit, axis switch, refresh or successful Save).
pub fn shown_save_problem(live: String, refused: &str) -> String {
    if live.is_empty() {
        refused.to_owned()
    } else {
        live
    }
}

/// Why Save is off for the whole window, as the sentence ("" when it can run): the shown axis's
/// reason (`shown_reason`, from `Rules::problem_live`) comes first, then the kept axes
/// (`kept`) in the axis list's order that have Precision on and no button (05 S155, S156;
/// D-SENS-CLEANUP 2a). A Run going is about the profile, so it has no axis name.
pub fn save_problem_text(
    axes: &[serde_json::Value],
    shown: &str,
    shown_reason: &str,
    kept: &std::collections::BTreeMap<String, Parked>,
) -> String {
    if shown_reason == RUNNING {
        return RUNNING.to_owned();
    }
    if !shown_reason.is_empty() {
        return axis_problem(&axis_name(axes, shown), shown_reason);
    }
    let listed = axes
        .iter()
        .filter_map(|row| row.get("key").and_then(serde_json::Value::as_str));
    let rest = kept.keys().map(String::as_str);
    for key in listed.chain(rest) {
        if kept.get(key).is_some_and(Parked::lacks_button) {
            return axis_problem(&axis_name(axes, key), NO_BUTTON);
        }
    }
    String::new()
}

/// Normal or Precision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Normal,
    Precision,
}

impl Slot {
    pub const ALL: [Slot; 2] = [Slot::Normal, Slot::Precision];

    /// The QML's name ("normal" / "precision"); anything else is not a curve.
    pub fn parse(name: &str) -> Option<Slot> {
        match name {
            "normal" => Some(Slot::Normal),
            "precision" => Some(Slot::Precision),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Slot::Normal => "normal",
            Slot::Precision => "precision",
        }
    }

    fn index(self) -> usize {
        self as usize
    }

    fn other(self) -> Slot {
        match self {
            Slot::Normal => Slot::Precision,
            Slot::Precision => Slot::Normal,
        }
    }
}

/// Basic (Axis Sensitivity) or Advanced (Response Curve) for one curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Basic,
    Advanced,
}

impl Kind {
    pub fn parse(name: &str) -> Option<Kind> {
        match name {
            "basic" => Some(Kind::Basic),
            "advanced" => Some(Kind::Advanced),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Basic => "basic",
            Kind::Advanced => "advanced",
        }
    }
}

/// How the precision button works.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Works {
    Held,
    Switched,
}

impl Works {
    pub fn parse(name: &str) -> Option<Works> {
        match name {
            "held" => Some(Works::Held),
            "switched" => Some(Works::Switched),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Works::Held => "held",
            Works::Switched => "switched",
        }
    }
}

/// Control style as the window writes it ("center" / "one-end").
pub fn parse_shape(name: &str) -> Option<SensitivityShape> {
    match name {
        "center" => Some(SensitivityShape::Center),
        "one-end" => Some(SensitivityShape::OneEnd),
        _ => None,
    }
}

pub fn shape_name(shape: SensitivityShape) -> &'static str {
    match shape {
        SensitivityShape::Center => "center",
        SensitivityShape::OneEnd => "one-end",
    }
}

/// Gentle at end ("start" / "end").
pub fn parse_gentle_end(name: &str) -> Option<GentleEnd> {
    match name {
        "start" => Some(GentleEnd::Start),
        "end" => Some(GentleEnd::End),
        _ => None,
    }
}

pub fn gentle_end_name(end: GentleEnd) -> &'static str {
    match end {
        GentleEnd::Start => "start",
        GentleEnd::End => "end",
    }
}

/// An Advanced curve: a private Response Curve (`ResponseCurveData`) the window edits.
/// `id` is the data's own id; the fingerprint (Python's XML of the data) is its id, curve
/// type, deadzone and points, so two curves with the same id and content are the same.
#[derive(Debug, Clone)]
pub struct Advanced {
    pub id: u64,
    pub deadzone: [f64; 4],
    /// `PiecewiseLinear`, `CubicSpline` or `CubicBezierSpline`.
    pub curve_kind: String,
    /// The profile's point list (Bezier: handles and knots flat).
    pub points: Vec<(f64, f64)>,
    /// The curve's Symmetric flag (part of the data's XML, so of the fingerprint).
    pub symmetric: bool,
    curve: Curve,
}

impl Advanced {
    /// A Response Curve of `curve_kind` through `points`; `None` where the curve cannot
    /// be made (too few points).
    pub fn new(
        id: u64,
        deadzone: [f64; 4],
        curve_kind: &str,
        points: Vec<(f64, f64)>,
    ) -> Option<Advanced> {
        Self::with_symmetric(id, deadzone, curve_kind, points, false)
    }

    /// The same with the curve's Symmetric flag.
    pub fn with_symmetric(
        id: u64,
        deadzone: [f64; 4],
        curve_kind: &str,
        points: Vec<(f64, f64)>,
        symmetric: bool,
    ) -> Option<Advanced> {
        let curve = Curve::from_profile(curve_kind, &points, symmetric).ok()?;
        Some(Advanced {
            id,
            deadzone,
            curve_kind: curve_kind.to_owned(),
            points,
            symmetric,
            curve,
        })
    }

    /// `response_value(data, x)`: the deadzone, then the curve (NaN where Python raises).
    pub fn value(&self, x: f64) -> f64 {
        response_value(&self.deadzone, &self.curve, x)
    }

    /// The same, with Python's `ZeroDivisionError` as an error (the window's call sites).
    pub fn try_value(&self, x: f64) -> Result<f64, PyError> {
        try_response_value(&self.deadzone, &self.curve, x).ok_or(PyError::ZeroDivision)
    }

    /// What tells two curves apart (Python: the data's XML).
    pub fn fingerprint(&self) -> String {
        format!(
            "{}|{}|{:?}|{:?}|{}",
            self.id, self.curve_kind, self.deadzone, self.points, self.symmetric
        )
    }
}

/// The precision button as the rules know it: `id` tells two apart the way Python's object
/// identity does, `ident` is `_Button.ident()` (kind, device, input or key code) and `name`
/// its shown name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub id: u64,
    pub ident: String,
    pub name: String,
}

/// Signals the Python model emits, counted (`changed`, `liveChanged`, `historyChanged`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Signals {
    pub changed: u32,
    pub live: u32,
    pub history: u32,
}

/// The faint other curve an Advanced editor shows: its points and colour.
pub type ExtraCurve = (Vec<(f64, f64)>, &'static str);

/// A slot's kept curves per Curve type as the Rust editor gives them (`rc_kept_curves`).
pub type Kept = serde_json::Value;

/// The precision button's test: its ident and how it works; true when it is on.
pub type ButtonTest = Box<dyn Fn(&str, Works) -> bool>;

/// Asks the slot's editor for its kept curves (None without an editor).
pub type KeptSource = Box<dyn Fn(Slot) -> Option<Kept>>;

/// What the Advanced editors need after a call (Python's `_set_advanced` / `_drop_editor`).
#[derive(Debug, Clone, PartialEq)]
pub enum EditorEvent {
    /// A new editor on the slot's (new) Advanced curve.
    New(Slot),
    /// The slot's editor is dropped.
    Drop(Slot),
    /// The editor gets these kept curves back (`restoreKept`); None: nothing to give back.
    RestoreKept(Slot, Option<Kept>),
}

/// One thing the Python model did, in the order it did it: a trace line, a signal or an
/// editor change. The model replays these so a signal reaches its listeners at the same
/// point in the call as Python's.
#[derive(Debug, Clone, PartialEq)]
pub enum Ev {
    Trace(String),
    Changed,
    Live,
    History,
    Editor(EditorEvent),
    /// `runningChanged`.
    Running,
    /// The poll timer wanted on (true) or off (false): start or stop it.
    Poll(bool),
}

/// What `commit_step` compares (`snapshot()["same"]`).
#[derive(Debug, Clone, PartialEq)]
struct Same {
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    gentle_none: bool,
    normal: (i64, i64),
    precision: (i64, i64),
    precision_on: bool,
    button: Option<String>,
    works: Works,
    kind: [Kind; 2],
    advanced: [Option<String>; 2],
}

/// `_snapshot()`: every editable setting.
#[derive(Debug, Clone)]
struct Snapshot {
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    gentle_none: bool,
    normal: (i64, i64),
    precision: (i64, i64),
    precision_on: bool,
    button: Option<Button>,
    works: Works,
    kind: [Kind; 2],
    advanced: [Option<Advanced>; 2],
    kept: [Option<Kept>; 2],
    dirty: bool,
    same: Same,
}

/// One axis's unsaved edits, kept while the window shows another axis of the device
/// (05 S155, D-05-KEPT-EDITS; to-do 159 answer 3a): its settings (with the Advanced curves
/// and their kept curves per Curve type) and its own Undo/Redo, until Save or Cancel.
#[derive(Debug, Clone)]
pub struct Parked {
    now: Snapshot,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    base: Option<Snapshot>,
}

impl Parked {
    /// This kept axis would not save: Precision is on and no button is set (the check
    /// `Rules::problem` makes on the shown axis, run on the kept edits).
    pub fn lacks_button(&self) -> bool {
        self.now.precision_on && self.now.button.is_none()
    }
}

/// The axis list's rows (`{key, name, has}`) with `edited` added: true on the shown axis
/// when it has unsaved edits and on every axis whose edits are kept (D-NF2-UNSAVED-MARK).
pub fn axis_rows(
    axes: &[serde_json::Value],
    shown: &str,
    shown_dirty: bool,
    kept: &dyn Fn(&str) -> bool,
) -> Vec<serde_json::Value> {
    axes.iter()
        .map(|row| {
            let mut row = row.clone();
            let key = row
                .get("key")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let edited = if key == shown {
                shown_dirty
            } else {
                kept(&key)
            };
            if let Some(map) = row.as_object_mut() {
                map.insert("edited".to_owned(), serde_json::Value::Bool(edited));
            }
            row
        })
        .collect()
}

/// The Sensitivity window's state and rules.
pub struct Rules {
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    gentle_none: bool,
    normal: (i64, i64),
    precision: (i64, i64),
    precision_on: bool,
    button: Option<Button>,
    works: Works,
    kind: [Kind; 2],
    advanced: [Option<Advanced>; 2],
    seen: [Option<String>; 2],
    preview_switched: bool,
    left_out: Vec<String>,
    has: bool,
    dirty: bool,
    running: bool,
    item_present: bool,
    pane_held: Vec<String>,
    pane_holds: bool,
    live: f64,
    precision_live: String,
    poll_active: bool,
    next_id: u64,
    next_button: u64,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    base: Option<Snapshot>,
    button_test: Option<ButtonTest>,
    /// Signals emitted since the model last took them.
    pub signals: Signals,
    /// Trace lines ("Control style: one-end"), oldest first.
    pub trace: Vec<String>,
    /// Editor changes since the model last took them.
    pub editors: Vec<EditorEvent>,
    /// Everything above in the order it happened (trace lines, signals, editor changes).
    pub events: Vec<Ev>,
    kept_source: Option<KeptSource>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::new()
    }
}

/// `_samples`: the curve at 101 points, x from -1 to 1.
pub fn samples(value: &dyn Fn(f64) -> Result<f64, PyError>) -> Result<Vec<f64>, PyError> {
    let last = (GRAPH_SAMPLES - 1) as f64;
    (0..GRAPH_SAMPLES)
        .map(|i| value(-1.0 + 2.0 * (i as f64) / last))
        .collect()
}

/// `_percent`: rounded half away from zero (12.5 -> 13). `int(nan)` is Python's
/// `ValueError`, `int(inf)` its `OverflowError`.
pub fn percent(value: f64) -> Result<i64, PyError> {
    let scaled = (value.abs() * 100.0 + 0.5).floor();
    if scaled.is_nan() {
        return Err(PyError::Value);
    }
    if scaled.is_infinite() {
        return Err(PyError::Overflow);
    }
    Ok(scaled.copysign(value) as i64)
}

/// `_stick_at`: output % at 25/50/75/100 % of the travel, signed from the center
/// (Center) or 0..100 from the rest end (One end).
pub fn stick_at(
    value: &dyn Fn(f64) -> Result<f64, PyError>,
    shape: SensitivityShape,
) -> Result<Vec<i64>, PyError> {
    let one_end = shape == SensitivityShape::OneEnd;
    STICK_AT
        .iter()
        .map(|part| {
            let x = if one_end { -1.0 + 2.0 * part } else { *part };
            let y = value(x)?;
            percent(if one_end { (y + 1.0) / 2.0 } else { y })
        })
        .collect()
}

/// `_pick_name`: the Quick pick with these values ("Very gentle"), else "".
pub fn pick_name(values: (i64, i64)) -> String {
    for (name, curvature, output) in QUICK_PICKS {
        if (curvature, output) == values {
            // Python `str.capitalize`: the first character upper-cased, the rest lower-cased.
            let mut chars = name.chars();
            return match chars.next() {
                Some(first) => {
                    pytext::upper(first.encode_utf8(&mut [0; 4])) + &pytext::lower(chars.as_str())
                }
                None => String::new(),
            };
        }
    }
    String::new()
}

/// `gremlin.axis_shaping.basic_to_bezier`: points on the Basic curve and its exact slope at
/// each, for the Cubic Bezier Spline a curve gets when it turns Advanced.
pub fn basic_to_bezier(
    shape: SensitivityShape,
    gentle_end: GentleEnd,
    curvature: i64,
    output_range: i64,
) -> (Vec<(f64, f64)>, Vec<f64>) {
    let xs: &[f64] = if curvature < 0 {
        &[-1.0, -0.5, 0.0, 0.5, 1.0]
    } else {
        &[-1.0, 0.0, 1.0]
    };
    let y_at = |x: f64| sensitivity(x, curvature as f64, output_range as f64, shape, gentle_end);
    let step = 1e-4;
    let mut points = Vec::new();
    let mut slopes = Vec::new();
    for &x in xs {
        let lo = py_max(-1.0, x - step);
        let hi = py_min(1.0, x + step);
        let slope = (y_at(hi) - y_at(lo)) / (hi - lo);
        slopes.push(py_min(BEZIER_SLOPE_MAX, py_max(-BEZIER_SLOPE_MAX, slope)));
        points.push((x, y_at(x)));
    }
    (points, slopes)
}

/// `gremlin.spline.bezier_through` with the slopes given: the flat point list (handle, knot,
/// handle for each knot) of a smooth Cubic Bezier Spline through `points`. `None` for fewer
/// than two points or a slope count that does not match (Python raises ValueError).
pub fn bezier_through(points: &[(f64, f64)], slopes: &[f64]) -> Option<Vec<(f64, f64)>> {
    let mut pts = points.to_vec();
    // Python's sort is stable and by x only.
    pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    if pts.len() < 2 || slopes.len() != pts.len() {
        return None;
    }
    let mut flat = Vec::new();
    let last = pts.len() - 1;
    for (i, &(x, y)) in pts.iter().enumerate() {
        let m = slopes[i];
        if i > 0 {
            let gap = (x - pts[i - 1].0) / 3.0;
            flat.push((x - gap, y - m * gap));
        }
        flat.push((x, y));
        if i < last {
            let gap = (pts[i + 1].0 - x) / 3.0;
            flat.push((x + gap, y + m * gap));
        }
    }
    Some(flat)
}

impl Rules {
    /// `__init__` without the page: Basic Center, Normal and Precision 0 / 100, nothing open.
    pub fn new() -> Rules {
        let mut rules = Rules {
            shape: SensitivityShape::Center,
            gentle_end: GentleEnd::Start,
            gentle_none: true,
            normal: (0, 100),
            precision: (0, 100),
            precision_on: false,
            button: None,
            works: Works::Held,
            kind: [Kind::Basic; 2],
            advanced: [None, None],
            seen: [None, None],
            preview_switched: false,
            left_out: Vec::new(),
            has: false,
            dirty: false,
            running: false,
            item_present: false,
            pane_held: Vec::new(),
            pane_holds: false,
            live: f64::NAN,
            precision_live: String::new(),
            poll_active: false,
            next_id: 1,
            next_button: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            base: None,
            button_test: None,
            signals: Signals::default(),
            trace: Vec::new(),
            editors: Vec::new(),
            events: Vec::new(),
            kept_source: None,
        };
        rules.base = Some(rules.snapshot());
        rules
    }

    // Inputs the owner (Python today) keeps.

    /// The Run state (`editing_locked()`); the model calls `refresh` after changing it.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// Whether the axis row is still on the page (`_item(key) is not None`).
    pub fn set_item_present(&mut self, present: bool) {
        self.item_present = present;
    }

    /// Whether a refused write's action pane is still open with changes.
    #[cfg(test)]
    pub fn set_pane_holds(&mut self, holds: bool) {
        self.pane_holds = holds;
    }

    /// The pane keys a refused write waits on (`_pane_held`).
    pub fn set_pane_held(&mut self, keys: Vec<String>) {
        self.pane_held = keys;
    }

    /// The last known stick value, NaN without one.
    pub fn set_live(&mut self, value: f64) {
        self.live = value;
    }

    /// Where the kept curves of a slot's editor are read (`_kept_of`).
    pub fn set_kept_source(&mut self, source: KeptSource) {
        self.kept_source = Some(source);
    }

    fn kept_of(&self, slot: Slot) -> Option<Kept> {
        self.kept_source.as_ref().and_then(|source| source(slot))
    }

    /// The button's state (`_Button.test`); an unplugged stick reads off by returning false.
    pub fn set_button_test(&mut self, test: ButtonTest) {
        self.button_test = Some(test);
    }

    /// Basic shows this: what the axis's other actions change (`leftOut`).
    pub fn set_left_out(&mut self, names: Vec<String>) {
        self.left_out = names;
    }

    pub fn set_has_sensitivity(&mut self, has: bool) {
        self.has = has;
    }

    /// A new unique id for an Advanced curve.
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// A new button the rules can tell from every earlier one.
    pub fn make_button(&mut self, ident: &str, name: &str) -> Button {
        let id = self.next_button;
        self.next_button += 1;
        Button {
            id,
            ident: ident.to_owned(),
            name: name.to_owned(),
        }
    }

    // Reading the axis back (`_reset_values` and `_read_curve`).

    /// `_reset_values`: Basic Center, 0 / 100 both curves, no button, Held, editors dropped.
    pub fn reset_values(&mut self) {
        self.shape = SensitivityShape::Center;
        self.gentle_end = GentleEnd::Start;
        self.gentle_none = true;
        self.normal = (0, 100);
        self.precision_on = false;
        self.precision = (0, 100);
        self.button = None;
        self.works = Works::Held;
        self.drop_editors();
        self.kind = [Kind::Basic; 2];
        self.advanced = [None, None];
        self.seen = [None, None];
        self.preview_switched = false;
    }

    /// `_read_curve` for a Basic slot.
    pub fn read_basic(
        &mut self,
        slot: Slot,
        shape: SensitivityShape,
        gentle_end: GentleEnd,
        curvature: i64,
        output_range: i64,
    ) {
        self.shape = shape;
        self.gentle_end = gentle_end;
        match slot {
            Slot::Normal => self.normal = (curvature, output_range),
            Slot::Precision => self.precision = (curvature, output_range),
        }
    }

    /// `_read_curve` for an Advanced slot (a copy of the saved Response Curve).
    pub fn read_advanced(&mut self, slot: Slot, data: Advanced) {
        self.set_advanced(slot, data);
        self.kind[slot.index()] = Kind::Advanced;
    }

    /// The Precision part of the read-back.
    pub fn read_precision(&mut self, button: Button, works: Works) {
        self.precision_on = true;
        self.button = Some(button);
        self.works = works;
    }

    /// `self._gentle_none = self._basic_flat()` after the read-back.
    pub fn finish_read(&mut self) {
        self.gentle_none = self.basic_flat();
        self.dirty = false;
    }

    // Basic curvatures and gentle at.

    fn active(&self, slot: Slot) -> Option<&Advanced> {
        if self.kind[slot.index()] != Kind::Advanced {
            return None;
        }
        self.advanced[slot.index()].as_ref()
    }

    fn basic_curvatures(&self) -> Vec<i64> {
        let mut out = Vec::new();
        if self.active(Slot::Normal).is_none() {
            out.push(self.normal.0);
        }
        if self.precision_on && self.active(Slot::Precision).is_none() {
            out.push(self.precision.0);
        }
        out
    }

    fn basic_flat(&self) -> bool {
        let values = self.basic_curvatures();
        !values.is_empty() && values.iter().all(|v| *v == 0)
    }

    fn emit_changed(&mut self) {
        self.signals.changed += 1;
        self.events.push(Ev::Changed);
    }

    fn emit_live(&mut self) {
        self.signals.live += 1;
        self.events.push(Ev::Live);
    }

    fn emit_history(&mut self) {
        self.signals.history += 1;
        self.events.push(Ev::History);
    }

    fn editor_event(&mut self, event: EditorEvent) {
        self.editors.push(event.clone());
        self.events.push(Ev::Editor(event));
    }

    fn trace(&mut self, text: String) {
        self.trace.push(text.clone());
        self.events.push(Ev::Trace(text));
    }

    /// `_edit`: a Curvature set while Gentle at is None means it is not None.
    fn edit(&mut self) {
        if self.gentle_none && self.basic_curvatures().iter().any(|v| *v != 0) {
            self.gentle_none = false;
        }
        self.dirty = true;
        self.emit_changed();
        self.emit_live();
    }

    // Properties.

    pub fn shape(&self) -> &'static str {
        shape_name(self.shape)
    }

    pub fn gentle(&self) -> &'static str {
        if self.gentle_none {
            "none"
        } else if self.shape == SensitivityShape::Center {
            "center"
        } else {
            gentle_end_name(self.gentle_end)
        }
    }

    pub fn gentle_end(&self) -> &'static str {
        gentle_end_name(self.gentle_end)
    }

    pub fn normal_curvature(&self) -> i64 {
        self.normal.0
    }

    pub fn normal_output(&self) -> i64 {
        self.normal.1
    }

    pub fn precision_curvature(&self) -> i64 {
        self.precision.0
    }

    pub fn precision_output(&self) -> i64 {
        self.precision.1
    }

    pub fn precision_on(&self) -> bool {
        self.precision_on
    }

    pub fn works(&self) -> &'static str {
        self.works.name()
    }

    pub fn button_text(&self) -> String {
        self.button
            .as_ref()
            .map(|b| b.name.clone())
            .unwrap_or_default()
    }

    pub fn button(&self) -> Option<&Button> {
        self.button.as_ref()
    }

    pub fn has_sensitivity(&self) -> bool {
        self.has
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn left_out(&self) -> &[String] {
        &self.left_out
    }

    pub fn live_value(&self) -> f64 {
        self.live
    }

    pub fn precision_live(&self) -> &str {
        &self.precision_live
    }

    pub fn poll_active(&self) -> bool {
        self.poll_active
    }

    pub fn kind(&self, slot: Slot) -> Kind {
        self.kind[slot.index()]
    }

    pub fn advanced(&self, slot: Slot) -> Option<&Advanced> {
        self.advanced[slot.index()].as_ref()
    }

    /// The Output now line's tooltip: "" without Precision mode or a button.
    pub fn precision_tip(&self) -> String {
        if !self.precision_on || self.button.is_none() {
            return String::new();
        }
        let how = if self.works == Works::Switched {
            "toggle"
        } else {
            "hold"
        };
        format!("Precision button: {} ({how})", self.button_text())
    }

    /// The curve's value function, as Run gives it: Axis Sensitivity (Basic) or the Response
    /// Curve's (Advanced).
    pub fn curve_value(&self, slot: Slot, x: f64) -> Result<f64, PyError> {
        if let Some(data) = self.active(slot) {
            return data.try_value(x);
        }
        let (curvature, output) = match slot {
            Slot::Normal => self.normal,
            Slot::Precision => self.precision,
        };
        Ok(sensitivity(
            x,
            curvature as f64,
            output as f64,
            self.shape,
            self.gentle_end,
        ))
    }

    pub fn graph(&self, slot: Slot) -> Result<Vec<f64>, PyError> {
        samples(&|x| self.curve_value(slot, x))
    }

    /// Output % at 25/50/75/100 % of the stick for `slot`.
    pub fn stick_table_values(&self, slot: Slot) -> Result<Vec<i64>, PyError> {
        stick_at(&|x| self.curve_value(slot, x), self.shape)
    }

    pub fn normal_pick(&self) -> String {
        if self.active(Slot::Normal).is_some() {
            String::new()
        } else {
            pick_name(self.normal)
        }
    }

    pub fn precision_pick(&self) -> String {
        if self.active(Slot::Precision).is_some() {
            String::new()
        } else {
            pick_name(self.precision)
        }
    }

    /// Run off and Precision on/off shown: the window's preview.
    pub fn previewing(&self) -> bool {
        !self.running && !self.precision_live.is_empty()
    }

    fn live_slot(&self) -> Slot {
        if self.precision_live == "on" {
            Slot::Precision
        } else {
            Slot::Normal
        }
    }

    /// The live value through the curve in use (unsaved values), NaN without a live value.
    pub fn output_now(&self) -> Result<f64, PyError> {
        if self.live.is_nan() {
            return Ok(f64::NAN);
        }
        self.curve_value(self.live_slot(), self.live)
    }

    /// The Output bar's tooltip; "" without a live value.
    pub fn output_tip(&self) -> Result<String, PyError> {
        if self.live.is_nan() {
            return Ok(String::new());
        }
        let now = self.curve_value(self.live_slot(), self.live)?;
        if now.is_nan() {
            return Ok(String::new());
        }
        if (now * 100.0).is_infinite() {
            return Err(PyError::Overflow);
        }
        let mut tip = format!("Output {} %", (now * 100.0).round_ties_even() as i64);
        if !self.precision_live.is_empty() {
            tip += &format!("  \u{b7}  Precision {}", self.precision_live);
        }
        if !self.left_out.is_empty() {
            tip += &format!("  \u{b7}  before {}", self.left_out.join(", "));
        }
        Ok(tip)
    }

    /// `_trace`: one more trace line, in its place among the events.
    pub fn trace_line(&mut self, text: &str) {
        self.trace(text.to_owned());
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// The pane keys a refused write waits on.
    pub fn pane_held(&self) -> &[String] {
        &self.pane_held
    }

    /// `_problem` read live: `item` and `pane` ask the page only where Python did (Run off:
    /// the axis row; then the held panes).
    pub fn problem_live(
        &self,
        item: &mut dyn FnMut() -> bool,
        pane: &mut dyn FnMut(&[String]) -> bool,
    ) -> &'static str {
        if self.running {
            return RUNNING;
        }
        if !item() {
            return NO_AXIS;
        }
        if !self.pane_held.is_empty() && pane(&self.pane_held) {
            return PANE_OPEN;
        }
        if self.precision_on && self.button.is_none() {
            return NO_BUTTON;
        }
        ""
    }

    /// `_problem`: why Save is off, "" when it can run.
    pub fn problem(&self) -> &'static str {
        if self.running {
            return RUNNING;
        }
        if !self.item_present {
            return NO_AXIS;
        }
        if self.pane_holds_now() {
            return PANE_OPEN;
        }
        if self.precision_on && self.button.is_none() {
            return NO_BUTTON;
        }
        ""
    }

    fn pane_holds_now(&self) -> bool {
        !self.pane_held.is_empty() && self.pane_holds
    }

    pub fn can_save(&self) -> bool {
        self.problem().is_empty()
    }

    pub fn save_problem(&self) -> &'static str {
        self.problem()
    }

    // Setters (the QML's slots).

    pub fn set_shape(&mut self, value: &str) {
        let Some(shape) = parse_shape(value) else {
            return;
        };
        if shape != self.shape {
            self.commit_step();
            if shape == SensitivityShape::OneEnd && !self.gentle_none {
                self.gentle_end = GentleEnd::Start;
            }
            self.shape = shape;
            self.trace(format!("Control style: {value}"));
            self.edit();
            self.commit_step();
        }
    }

    pub fn set_gentle(&mut self, value: &str) {
        let allowed: &[&str] = if self.shape == SensitivityShape::Center {
            &["none", "center"]
        } else {
            &["none", "start", "end"]
        };
        if !allowed.contains(&value) || value == self.gentle() {
            return;
        }
        self.commit_step();
        if value == "none" {
            self.gentle_none = true;
            if self.active(Slot::Normal).is_none() {
                self.normal = (0, self.normal.1);
            }
            if self.active(Slot::Precision).is_none() {
                self.precision = (0, self.precision.1);
            }
        } else {
            self.gentle_none = false;
            if value != "center" {
                if let Some(end) = parse_gentle_end(value) {
                    self.gentle_end = end;
                }
            }
        }
        self.trace(format!("Gentle at: {value}"));
        self.edit();
        self.commit_step();
    }

    pub fn set_gentle_end(&mut self, value: &str) {
        let Some(end) = parse_gentle_end(value) else {
            return;
        };
        if end != self.gentle_end {
            self.commit_step();
            self.gentle_end = end;
            self.trace(format!("Gentle at: {value}"));
            self.edit();
            self.commit_step();
        }
    }

    pub fn set_normal_curvature(&mut self, value: i64) {
        self.normal = (clamp_curvature(value as f64), self.normal.1);
        self.edit();
    }

    pub fn set_normal_output(&mut self, value: i64) {
        self.normal = (self.normal.0, clamp_output_range(value as f64));
        self.edit();
    }

    pub fn set_precision_curvature(&mut self, value: i64) {
        self.precision = (clamp_curvature(value as f64), self.precision.1);
        self.edit();
    }

    pub fn set_precision_output(&mut self, value: i64) {
        self.precision = (self.precision.0, clamp_output_range(value as f64));
        self.edit();
    }

    pub fn set_precision_on(&mut self, value: bool) {
        if value != self.precision_on {
            self.commit_step();
            self.precision_on = value;
            self.trace(format!(
                "Precision mode: {}",
                if value { "on" } else { "off" }
            ));
            self.edit();
            self.sync_poll();
            self.commit_step();
        }
    }

    pub fn set_works(&mut self, value: &str) {
        let Some(works) = Works::parse(value) else {
            return;
        };
        if works != self.works {
            self.commit_step();
            self.works = works;
            self.trace(format!("Precision works: {value}"));
            self.preview_switched = false;
            self.edit();
            self.sync_poll();
            self.commit_step();
        }
    }

    /// `quickPick`: fills in the values of the curve it sits by.
    pub fn quick_pick(&mut self, curve: &str, name: &str) {
        let wanted = pytext::lower(pytext::strip(name));
        let Some(&(_, curvature, output)) = QUICK_PICKS.iter().find(|p| p.0 == wanted) else {
            return;
        };
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        self.commit_step();
        match slot {
            Slot::Precision => self.precision = (curvature, output),
            Slot::Normal => self.normal = (curvature, output),
        }
        self.trace(format!("{curve} quick pick: {name}"));
        self.edit();
        self.commit_step();
    }

    /// `_take`: sets the precision button from a press (the capture itself ends in the model).
    pub fn take_button(&mut self, button: Button) {
        self.commit_step();
        self.button = Some(button);
        self.preview_switched = false;
        self.edit();
        self.sync_poll();
        self.commit_step();
    }

    // Basic / Advanced.

    /// `setKind`. False for a name that is not a curve or a kind.
    pub fn set_kind(&mut self, curve: &str, kind: &str) -> bool {
        let (Some(slot), Some(kind)) = (Slot::parse(curve), Kind::parse(kind)) else {
            return false;
        };
        if kind == self.kind[slot.index()] {
            return true;
        }
        self.commit_step();
        self.kind[slot.index()] = kind;
        if kind == Kind::Advanced && self.advanced[slot.index()].is_none() {
            let (curvature, output) = match slot {
                Slot::Normal => self.normal,
                Slot::Precision => self.precision,
            };
            let (points, slopes) = basic_to_bezier(self.shape, self.gentle_end, curvature, output);
            if let Some(flat) = bezier_through(&points, &slopes) {
                let id = self.new_id();
                if let Some(data) = Advanced::new(id, DEFAULT_DEADZONE, "CubicBezierSpline", flat) {
                    self.set_advanced(slot, data);
                }
            }
        }
        self.trace(format!(
            "{curve} curve: {}",
            if kind == Kind::Advanced {
                "Advanced"
            } else {
                "Basic"
            }
        ));
        self.edit();
        self.commit_step();
        true
    }

    fn set_advanced(&mut self, slot: Slot, data: Advanced) {
        self.drop_editor(slot);
        self.seen[slot.index()] = Some(data.fingerprint());
        self.advanced[slot.index()] = Some(data);
        self.editor_event(EditorEvent::New(slot));
    }

    fn drop_editor(&mut self, slot: Slot) {
        if self.advanced[slot.index()].is_some() {
            self.editor_event(EditorEvent::Drop(slot));
        }
    }

    fn drop_editors(&mut self) {
        for slot in Slot::ALL {
            self.drop_editor(slot);
        }
    }

    /// `_on_curve_edited`: an edit in an Advanced editor hands the changed curve back; a
    /// change that leaves the fingerprint as it was (the editor's size, a point selected)
    /// is not an edit.
    pub fn curve_edited(&mut self, curve: &str, data: Advanced) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        if self.advanced[slot.index()].is_none() {
            return;
        }
        let now = data.fingerprint();
        self.advanced[slot.index()] = Some(data);
        if self.seen[slot.index()].as_deref() == Some(now.as_str()) {
            return;
        }
        self.seen[slot.index()] = Some(now);
        self.edit();
    }

    /// The faint other curve for each Advanced editor (`_feed_editors`): the other curve's
    /// 101 points when Precision mode is on.
    pub fn extra_curve(&self, slot: Slot) -> Result<Option<ExtraCurve>, PyError> {
        if !self.precision_on {
            return Ok(None);
        }
        let other = slot.other();
        let last = (GRAPH_SAMPLES - 1) as f64;
        let values = self.graph(other)?;
        let points = values
            .iter()
            .enumerate()
            .map(|(i, y)| (-1.0 + 2.0 * (i as f64) / last, *y))
            .collect();
        let color = match other {
            Slot::Normal => NORMAL_COLOR,
            Slot::Precision => PRECISION_COLOR,
        };
        Ok(Some((points, color)))
    }

    /// `_feed_live`: the slot whose editor shows the filled dot.
    pub fn in_use(&self) -> Slot {
        self.live_slot()
    }

    // Window Undo/Redo and the menu actions.

    fn snapshot(&self) -> Snapshot {
        let same = Same {
            shape: self.shape,
            gentle_end: self.gentle_end,
            gentle_none: self.gentle_none,
            normal: self.normal,
            precision: self.precision,
            precision_on: self.precision_on,
            button: self.button.as_ref().map(|b| b.ident.clone()),
            works: self.works,
            kind: self.kind,
            advanced: [
                self.advanced[0].as_ref().map(Advanced::fingerprint),
                self.advanced[1].as_ref().map(Advanced::fingerprint),
            ],
        };
        Snapshot {
            shape: self.shape,
            gentle_end: self.gentle_end,
            gentle_none: self.gentle_none,
            normal: self.normal,
            precision: self.precision,
            precision_on: self.precision_on,
            button: self.button.clone(),
            works: self.works,
            kind: self.kind,
            advanced: self.advanced.clone(),
            kept: [self.kept_of(Slot::Normal), self.kept_of(Slot::Precision)],
            dirty: self.dirty,
            same,
        }
    }

    fn restore(&mut self, snap: &Snapshot) {
        self.shape = snap.shape;
        self.gentle_end = snap.gentle_end;
        self.gentle_none = snap.gentle_none;
        self.normal = snap.normal;
        self.precision = snap.precision;
        self.precision_on = snap.precision_on;
        let same_button = match (&snap.button, &self.button) {
            (Some(a), Some(b)) => a.id == b.id,
            (None, None) => true,
            _ => false,
        };
        if !same_button || snap.works != self.works {
            self.preview_switched = false;
        }
        self.button = snap.button.clone();
        self.works = snap.works;
        self.kind = snap.kind;
        for slot in Slot::ALL {
            let i = slot.index();
            match &snap.advanced[i] {
                None => {
                    if self.advanced[i].is_some() {
                        self.drop_editor(slot);
                        self.advanced[i] = None;
                    }
                }
                Some(want) => {
                    let differs = match &self.advanced[i] {
                        None => true,
                        Some(have) => have.fingerprint() != want.fingerprint(),
                    };
                    if differs {
                        self.set_advanced(slot, want.clone());
                    }
                }
            }
            if self.advanced[i].is_some() {
                self.editor_event(EditorEvent::RestoreKept(slot, snap.kept[i].clone()));
            }
        }
        self.dirty = snap.dirty;
        self.emit_changed();
        self.emit_live();
        self.sync_poll();
    }

    /// `_clear_history`.
    pub fn clear_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.base = Some(self.snapshot());
        self.emit_history();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// `commitStep`: ends a step; everything changed since the last one is one Undo step,
    /// nothing changed is no step.
    pub fn commit_step(&mut self) {
        let now = self.snapshot();
        let Some(base) = self.base.take() else {
            self.base = Some(now);
            return;
        };
        if now.same == base.same {
            self.base = Some(base);
            return;
        }
        self.undo.push(base);
        if self.undo.len() > UNDO_LIMIT {
            let extra = self.undo.len() - UNDO_LIMIT;
            self.undo.drain(..extra);
        }
        self.redo.clear();
        self.base = Some(now);
        self.emit_history();
    }

    pub fn undo(&mut self) {
        self.commit_step();
        let Some(previous) = self.undo.pop() else {
            return;
        };
        self.trace("Undo".to_owned());
        if let Some(base) = self.base.take() {
            self.redo.push(base);
        }
        self.base = Some(previous.clone());
        self.restore(&previous);
        self.emit_history();
    }

    pub fn redo(&mut self) {
        self.commit_step();
        let Some(next) = self.redo.pop() else {
            return;
        };
        self.trace("Redo".to_owned());
        if let Some(base) = self.base.take() {
            self.undo.push(base);
        }
        self.base = Some(next.clone());
        self.restore(&next);
        self.emit_history();
    }

    /// The shown axis's edits taken out to keep while another axis is shown (the device's
    /// axis list); `None` when it has no unsaved edits (it is read again from the profile).
    pub fn park(&mut self) -> Option<Parked> {
        self.commit_step();
        if !self.dirty {
            return None;
        }
        Some(Parked {
            now: self.snapshot(),
            undo: self.undo.clone(),
            redo: self.redo.clone(),
            base: self.base.clone(),
        })
    }

    /// A kept axis shown again, over its fresh read-back: its edits and its Undo/Redo come
    /// back as they were left.
    pub fn unpark(&mut self, parked: Parked) {
        self.restore(&parked.now);
        self.undo = parked.undo;
        self.redo = parked.redo;
        self.base = parked.base;
        self.emit_history();
    }

    /// Copy to other axes (D-SENS-FLOW): the shown axis's settings as another axis's kept
    /// edits, nothing written until Save. `target` is that axis's kept edits, if any: they
    /// become one step of its own Undo, so Undo there brings them back; an axis without
    /// kept edits starts with no Undo (Revert to Saved, or Cancel, gives its saved settings
    /// back). The shown axis is unchanged.
    pub fn copy_to(&mut self, target: Option<Parked>) -> Parked {
        self.commit_step();
        let mut now = self.snapshot();
        now.dirty = true;
        match target {
            Some(mut kept) => {
                let before = kept.now;
                kept.undo.push(before);
                if kept.undo.len() > UNDO_LIMIT {
                    let extra = kept.undo.len() - UNDO_LIMIT;
                    kept.undo.drain(..extra);
                }
                kept.redo.clear();
                kept.base = Some(now.clone());
                kept.now = now;
                kept
            }
            None => Parked {
                now: now.clone(),
                undo: Vec::new(),
                redo: Vec::new(),
                base: Some(now),
            },
        }
    }

    /// `copyCurve`.
    pub fn copy_curve(&mut self, from: &str, to: &str) {
        let (Some(from_slot), Some(to_slot)) = (Slot::parse(from), Slot::parse(to)) else {
            return;
        };
        if from_slot == to_slot {
            return;
        }
        self.commit_step();
        self.trace(format!("Copy {from} to {to}"));
        let values = match from_slot {
            Slot::Normal => self.normal,
            Slot::Precision => self.precision,
        };
        match to_slot {
            Slot::Normal => self.normal = values,
            Slot::Precision => self.precision = values,
        }
        self.kind[to_slot.index()] = self.kind[from_slot.index()];
        if let Some(data) = self.active(from_slot).cloned() {
            // A new Response Curve (own id) with the same deadzone and curve.
            let id = self.new_id();
            let mut copy = data;
            copy.id = id;
            let kept = self.kept_of(from_slot);
            self.set_advanced(to_slot, copy);
            self.editor_event(EditorEvent::RestoreKept(to_slot, kept));
        }
        self.edit();
        self.commit_step();
    }

    /// `resetToLinear`.
    pub fn reset_to_linear(&mut self, curve: &str) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        self.commit_step();
        self.trace(format!("Reset to Linear: {curve}"));
        match self.active(slot).cloned() {
            None => {
                let linear = (QUICK_PICKS[0].1, QUICK_PICKS[0].2);
                match slot {
                    Slot::Normal => self.normal = linear,
                    Slot::Precision => self.precision = linear,
                }
            }
            Some(data) => {
                let (kind, points) = linear_curve(&data.curve_kind);
                if let Some(new) = Advanced::new(data.id, DEFAULT_DEADZONE, &kind, points) {
                    let kept = self.kept_of(slot);
                    self.set_advanced(slot, new);
                    self.editor_event(EditorEvent::RestoreKept(slot, kept));
                }
            }
        }
        self.edit();
        self.commit_step();
    }

    /// `resetBasicToDefault`.
    pub fn reset_basic_to_default(&mut self, curve: &str) {
        let Some(slot) = Slot::parse(curve) else {
            return;
        };
        if self.active(slot).is_some() {
            return;
        }
        self.commit_step();
        self.trace(format!("{curve} Basic reset to default"));
        match slot {
            Slot::Precision => self.precision = (0, 100),
            Slot::Normal => self.normal = (0, 100),
        }
        self.gentle_none = true;
        self.edit();
        self.commit_step();
    }

    // Precision on/off (the poll).

    fn preview_wanted(&self) -> bool {
        self.item_present && self.precision_on && self.button.is_some()
    }

    /// `_sync_poll`: shows Precision on/off with an axis open, Precision mode on and a button
    /// set. The poll reads the button while Run is on or While held; [`Rules::poll_active`]
    /// says whether the model's 100 ms timer should run.
    pub fn sync_poll(&mut self) {
        let want = self.preview_wanted();
        let poll = want && (self.running || self.works == Works::Held);
        self.poll_active = poll;
        self.events.push(Ev::Poll(poll));
        if !want {
            self.set_precision_live("");
        } else {
            self.poll_precision();
        }
    }

    fn set_precision_live(&mut self, value: &str) {
        if value != self.precision_live {
            self.precision_live = value.to_owned();
            self.emit_live();
        }
    }

    /// `_poll_precision`.
    pub fn poll_precision(&mut self) {
        if self.button.is_none() {
            self.set_precision_live("");
            return;
        }
        if !self.running && self.works == Works::Switched {
            let value = if self.preview_switched { "on" } else { "off" };
            self.set_precision_live(value);
            return;
        }
        let works = if self.running {
            self.works
        } else {
            Works::Held
        };
        let ident = self
            .button
            .as_ref()
            .map(|b| b.ident.clone())
            .unwrap_or_default();
        let on = self
            .button_test
            .as_ref()
            .is_some_and(|test| test(&ident, works));
        self.set_precision_live(if on { "on" } else { "off" });
    }

    /// `_on_button`: the precision button's event with Run off: a press flips the preview
    /// (Press on, press off); While held reads the button at once. `is_button` says the
    /// event is the precision button's, `pressed` that it is a press.
    pub fn on_button(&mut self, is_button: bool, pressed: bool) {
        if !self.preview_wanted() || self.running || !is_button {
            return;
        }
        if self.works == Works::Switched {
            if pressed {
                self.preview_switched = !self.preview_switched;
                self.poll_precision();
            }
        } else {
            self.poll_precision();
        }
    }

    /// `refresh` after the Run state is read again: the new state, the seeded live value
    /// (given when the stick is still unseen: `None`), the signals in Python's order.
    /// Returns true when the Run state changed.
    pub fn refresh(&mut self, running: bool, seeded: Option<f64>) -> bool {
        let changed = running != self.running;
        if changed {
            self.running = running;
            if let Some(value) = seeded {
                if !value.is_nan() {
                    self.live = value;
                }
            }
            self.events.push(Ev::Running);
            self.emit_changed();
            self.emit_live();
        }
        self.sync_poll();
        changed
    }

    /// `_flush_live`.
    pub fn flush_live(&mut self, value: f64) {
        self.live = value;
        self.emit_live();
    }
}

/// `_linear_curve`: the straight line in the curve's type; a Cubic Bezier Spline gets the
/// smooth Linear Bezier (handles along the line), the others their default points.
fn linear_curve(old_kind: &str) -> (String, Vec<(f64, f64)>) {
    if old_kind == "CubicBezierSpline" {
        let flat = bezier_through(&[(-1.0, -1.0), (1.0, 1.0)], &[1.0, 1.0]).unwrap_or_default();
        return (old_kind.to_owned(), flat);
    }
    (old_kind.to_owned(), vec![(-1.0, -1.0), (1.0, 1.0)])
}

#[cfg(test)]
mod tests;
