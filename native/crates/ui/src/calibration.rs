// SPDX-License-Identifier: GPL-3.0-only

//! The Calibration window's rules (03, `DialogCalibration.qml`): the list of sticks, one
//! stick's axes with their limits, the capture of centre and range from live values, Undo
//! and Redo, and what may be saved. Moved from `gremlin/ui/device.py` (`AxisCalibration`)
//! and `gremlin/ui/module_calibration.py` (`CalibrationModuleModel`). No Qt.
//!
//! The curve maths and its validity check are core's ([`gremlin_core::modules::Curve`]), so
//! the window and the run-time share one owner. The module files (which sticks, a stick's
//! axes, the saved curves, the write with its History entry) are Python-side still: they come
//! through a [`CalibrationBackend`] installed once (`set_calibration_backend`).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::modules::{guid_key, Curve, CurveProblem};

/// Undo steps kept (`AxisCalibration.UNDO_STEPS`).
pub const UNDO_STEPS: usize = 100;

/// Changes to the same value of an axis this close together (a spin box held down) are one
/// step (`AxisCalibration._MERGE_SECONDS`).
pub const MERGE: Duration = Duration::from_secs(1);

/// Axis range the program sends (`calibratedValue` is -32767.5..32767.5 as 65535 / 2).
const HALF_RANGE: f64 = 65535.0 / 2.0;

/// One connected stick that has an input module (`calibration._source_modules`).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ModuleRow {
    pub name: String,
    pub slug: String,
    /// The folder name, or "slug@id" for a second stick on the same file.
    pub key: String,
    pub guid: String,
    pub path: String,
    pub rebind: bool,
}

/// One axis of the stick shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AxisInfo {
    pub axis_id: u32,
    /// `common.input_to_ui_string(JoystickAxis, id)`.
    pub label: String,
}

/// The stick shown: its id and its axes in the device's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub guid: String,
    pub axes: Vec<AxisInfo>,
}

/// What the window needs from the module files and the device library.
pub trait CalibrationBackend: Send + Sync {
    /// The sticks with an input module (`calibration._source_modules`).
    fn modules(&self) -> Vec<ModuleRow>;
    /// The id key History entries hold for a stick (`store.id_key`).
    fn device_id_key(&self, name: &str, guid: &str) -> String;
    /// The stick of the row picked by `slug` (`module_for_slug` and `hardware.device_info`);
    /// `None` when no row has it or the stick is not connected.
    fn open(&self, slug: &str) -> Option<DeviceInfo>;
    /// The axes the module file claims; `None` when not known (all shown as claimed).
    fn claimed_axes(&self, slug: &str) -> Option<Vec<u32>>;
    /// The saved curve (`calibration.values_for_module`).
    fn saved_curve(&self, slug: &str, guid: &str, axis_id: u32) -> Curve;
    /// Writes axes' curves in one save of the module file (`calibration.write_axes`).
    fn write_axes(&self, slug: &str, axes: &[(u32, Curve)]) -> bool;
    /// Uses a saved curve at once (`EventListener.reload_calibration`).
    fn reload_calibration(&self, guid: &str, axis_id: u32);
    /// The module file's path, "" when none.
    fn module_file_path(&self, slug: &str) -> String;
    /// A line of the persist log (`hardware_profile.persist_log`).
    fn log(&self, message: &str);
}

/// A backend with nothing in it: before Python installs one.
struct NoBackend;

impl CalibrationBackend for NoBackend {
    fn modules(&self) -> Vec<ModuleRow> {
        Vec::new()
    }
    fn device_id_key(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
    fn open(&self, _slug: &str) -> Option<DeviceInfo> {
        None
    }
    fn claimed_axes(&self, _slug: &str) -> Option<Vec<u32>> {
        None
    }
    fn saved_curve(&self, _slug: &str, _guid: &str, _axis_id: u32) -> Curve {
        Curve::default()
    }
    fn write_axes(&self, _slug: &str, _axes: &[(u32, Curve)]) -> bool {
        false
    }
    fn reload_calibration(&self, _guid: &str, _axis_id: u32) {}
    fn module_file_path(&self, _slug: &str) -> String {
        String::new()
    }
    fn log(&self, _message: &str) {}
}

static BACKEND: Mutex<Option<Arc<dyn CalibrationBackend>>> = Mutex::new(None);

/// Installs the module files' side (Python at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn CalibrationBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend (an empty one before Python installs one).
pub fn backend() -> Arc<dyn CalibrationBackend> {
    BACKEND
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_else(|| Arc::new(NoBackend))
}

/// Why axis limits can't be saved, "" when they can (`AxisCalibration._refused`). The check
/// loading uses ([`Curve::problem`]): a curve it drops was saved, then lost.
pub fn refused_reason(curve: &Curve) -> &'static str {
    match curve.problem() {
        Some(CurveProblem::Range) if curve.low > curve.high => {
            "This isn't saved because the lowest value is above the highest. \
             Calibrate the full range again, then save."
        }
        // Saved without moving the axis: it would never move again.
        Some(CurveProblem::Range) => {
            "This isn't saved because the axis's lowest and highest values are the same. \
             Move the axis through its full range, then save."
        }
        Some(CurveProblem::Center) => {
            "This isn't saved because the axis's center is outside its lowest and highest \
             values. Calibrate the center and the full range again, then save."
        }
        None => "",
    }
}

/// The list of sticks (`CalibrationModuleModel`'s rows).
pub struct ModuleList {
    rows: Vec<ModuleRow>,
    backend: Arc<dyn CalibrationBackend>,
}

impl ModuleList {
    pub fn new(backend: Arc<dyn CalibrationBackend>) -> Self {
        Self {
            rows: backend.modules(),
            backend,
        }
    }

    pub fn rows(&self) -> &[ModuleRow] {
        &self.rows
    }

    /// The connected sticks changed: lists them again. True only on a change, so an open
    /// drop-down is left alone otherwise (`CalibrationModuleModel.reload`).
    pub fn reload(&mut self) -> bool {
        let rows = self.backend.modules();
        if rows == self.rows {
            return false;
        }
        self.rows = rows;
        true
    }

    /// The id key History entries hold for the row picked by `key` (08 S43,
    /// D-03-DEVICE-FOLDERS), "" when no row has that key.
    pub fn device_id_of(&self, key: &str) -> String {
        let want = key.trim().to_lowercase();
        self.rows
            .iter()
            .find(|row| row.key.to_lowercase() == want)
            .map_or_else(String::new, |row| {
                self.backend.device_id_key(&row.name, &row.guid)
            })
    }
}

/// The limits an axis shows and Undo puts back, with its capture state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Identifier,
    CalibratedValue,
    RawValue,
    Low,
    CenterLow,
    CenterHigh,
    High,
    WithCenter,
    UnsavedChanges,
    Claimed,
}

impl Role {
    /// Role names in the order of `UserRole + 1 ..` (device.py `AxisCalibration.roles`).
    pub const ALL: [(Role, &'static str); 10] = [
        (Role::Identifier, "identifier"),
        (Role::CalibratedValue, "calibratedValue"),
        (Role::RawValue, "rawValue"),
        (Role::Low, "low"),
        (Role::CenterLow, "centerLow"),
        (Role::CenterHigh, "centerHigh"),
        (Role::High, "high"),
        (Role::WithCenter, "withCenter"),
        (Role::UnsavedChanges, "unsavedChanges"),
        (Role::Claimed, "claimed"),
    ];

    /// `UserRole` (0x100) plus the position, from 1.
    pub fn id(self) -> i32 {
        let position = Self::ALL.iter().position(|(r, _)| *r == self).unwrap_or(0);
        0x100 + 1 + position as i32
    }

    pub fn from_id(id: i32) -> Option<Role> {
        let position = usize::try_from(id - 0x100 - 1).ok()?;
        Self::ALL.get(position).map(|(r, _)| *r)
    }

    fn is_limit(self) -> bool {
        matches!(
            self,
            Role::Low | Role::CenterLow | Role::CenterHigh | Role::High | Role::WithCenter
        )
    }
}

/// A value read from or written to a role.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Bool(bool),
    Text(String),
}

/// What the model must announce after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// `dataChanged` for this row.
    Row(usize),
    /// `undoChanged` (the Undo and Redo buttons).
    Undo,
    /// `deviceChanged`.
    Device,
    /// `captureStopped(row)`: Undo or Redo stopped the capture on this axis.
    CaptureStopped(usize),
}

#[derive(Clone, Debug)]
struct AxisRow {
    axis_id: u32,
    identifier: String,
    raw_value: i64,
    calibrated_value: i64,
    curve: Curve,
    unsaved: bool,
    claimed: bool,
    center: bool,
    extrema: bool,
    /// Lowest and highest raw value seen while capturing the centre / the range.
    cvalues: Option<(i64, i64)>,
    evalues: Option<(i64, i64)>,
}

impl AxisRow {
    fn calibrated(&self, raw: i64) -> i64 {
        let value = self.curve.apply(raw) * HALF_RANGE;
        // Python `math.floor`; a NaN or infinite value (a zero-width range while it is
        // being captured) reads 0 here where Python raised.
        if value.is_finite() {
            value.floor() as i64
        } else {
            0
        }
    }
}

/// A stick that was looked up and is not shown yet (see [`AxisList::lookup`]).
pub struct Opened {
    slug: String,
    device: DeviceInfo,
}

/// One stick's axes (`AxisCalibration`'s state).
pub struct AxisList {
    backend: Arc<dyn CalibrationBackend>,
    clock: Arc<dyn Clock>,
    device: Option<DeviceInfo>,
    module_slug: String,
    /// The module asked for, kept while its stick isn't connected.
    wanted_slug: String,
    rows: Vec<AxisRow>,
    /// (axis, its limits before the change) per step.
    undo: Vec<(usize, Curve)>,
    redo: Vec<(usize, Curve)>,
    last_step: Option<(usize, Option<Role>, Duration)>,
}

impl AxisList {
    pub fn new(backend: Arc<dyn CalibrationBackend>) -> Self {
        Self::with_clock(backend, Arc::new(SystemClock))
    }

    pub fn with_clock(backend: Arc<dyn CalibrationBackend>, clock: Arc<dyn Clock>) -> Self {
        Self {
            backend,
            clock,
            device: None,
            module_slug: String::new(),
            wanted_slug: String::new(),
            rows: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_step: None,
        }
    }

    pub fn row_count(&self) -> usize {
        if self.device.is_none() {
            0
        } else {
            self.rows.len()
        }
    }

    /// Whether a stick is shown.
    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    pub fn module_slug(&self) -> &str {
        &self.module_slug
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// What a role shows for a row (`AxisCalibration.data`); `None` for a bad row.
    pub fn value(&self, row: usize, role: Role) -> Option<Value> {
        let r = self.rows.get(row)?;
        Some(match role {
            Role::Identifier => Value::Text(r.identifier.clone()),
            Role::CalibratedValue => Value::Int(r.calibrated_value),
            Role::RawValue => Value::Int(r.raw_value),
            Role::Low => Value::Int(r.curve.low),
            Role::CenterLow => Value::Int(r.curve.center_low),
            Role::CenterHigh => Value::Int(r.curve.center_high),
            Role::High => Value::Int(r.curve.high),
            Role::WithCenter => Value::Bool(r.curve.with_center),
            Role::UnsavedChanges => Value::Bool(r.unsaved),
            Role::Claimed => Value::Bool(r.claimed),
        })
    }

    fn limits(&self, row: usize) -> Curve {
        self.rows[row].curve
    }

    // ---- showing a stick ---------------------------------------------------------------

    /// Starts showing the module picked by `slug` (`_set_module_slug`, before it resets the
    /// model): `None` when nothing changes (no name, the same one, no such row, or its stick
    /// is not connected). The module asked for is remembered either way.
    pub fn lookup(&mut self, slug: &str) -> Option<Opened> {
        let slug = slug.trim().to_lowercase();
        if slug.is_empty() || slug == self.module_slug {
            return None;
        }
        self.wanted_slug.clone_from(&slug);
        let device = self.backend.open(&slug)?;
        Some(Opened { slug, device })
    }

    /// Shows what [`lookup`](Self::lookup) found; the model is inside its reset.
    pub fn adopt(&mut self, opened: Opened) -> Vec<Notice> {
        self.module_slug = opened.slug;
        self.device = Some(opened.device);
        self.rows.clear();
        let mut notices = self.initialize_state();
        notices.push(Notice::Device);
        notices
    }

    /// The device list changed: the module asked for while its stick was unplugged is read
    /// now it is back (`_device_list_changed`). The slug to look up, when there is one.
    pub fn wanted_after_device_change(&self) -> Option<String> {
        (!self.wanted_slug.is_empty() && self.wanted_slug != self.module_slug)
            .then(|| self.wanted_slug.clone())
    }

    /// The saved values again (`discard`); `None` without a stick. The model is inside its
    /// reset; announce the returned notices.
    pub fn discard(&mut self) -> Option<Vec<Notice>> {
        self.device.as_ref()?;
        self.rows.clear();
        Some(self.initialize_state())
    }

    fn initialize_state(&mut self) -> Vec<Notice> {
        // Another device, or the saved values again: no steps to go back to.
        let mut notices = Vec::new();
        self.forget_steps(&mut notices);
        let Some(device) = self.device.clone() else {
            return notices;
        };
        // Every axis is listed (calibration is about the hardware); the ones the module
        // doesn't claim are marked (03 Q9).
        let claimed = self.backend.claimed_axes(&self.module_slug);
        for axis in &device.axes {
            let curve = self
                .backend
                .saved_curve(&self.module_slug, &device.guid, axis.axis_id);
            self.rows.push(AxisRow {
                axis_id: axis.axis_id,
                identifier: axis.label.clone(),
                raw_value: 0,
                calibrated_value: 0,
                curve,
                unsaved: false,
                claimed: claimed
                    .as_ref()
                    .is_none_or(|axes| axes.contains(&axis.axis_id)),
                center: false,
                extrema: false,
                cvalues: None,
                evalues: None,
            });
        }
        notices
    }

    /// True when the axis limits equal what is saved, so nothing is unsaved
    /// (`_matches_saved`).
    fn matches_saved(&self, row: usize) -> bool {
        let Some(device) = &self.device else {
            return false;
        };
        let r = &self.rows[row];
        let saved = self
            .backend
            .saved_curve(&self.module_slug, &device.guid, r.axis_id);
        r.curve == saved
    }

    // ---- editing -----------------------------------------------------------------------

    /// A role written by the window (`AxisCalibration.setData`); false for a role that
    /// can't be written or a bad row.
    pub fn set_value(&mut self, row: usize, role: Role, value: &Value) -> (bool, Vec<Notice>) {
        let mut notices = Vec::new();
        if row >= self.rows.len() || role == Role::Claimed {
            return (false, notices);
        }
        let int = match value {
            Value::Int(n) => *n,
            Value::Bool(b) => i64::from(*b),
            Value::Text(_) => 0,
        };
        let flag = match value {
            Value::Bool(b) => *b,
            Value::Int(n) => *n != 0,
            Value::Text(t) => !t.is_empty(),
        };
        if role.is_limit() && self.limit_differs(row, role, int, flag) {
            self.step(row, Some(role), &mut notices);
        }
        let r = &mut self.rows[row];
        match role {
            Role::Identifier => {
                if let Value::Text(t) = value {
                    r.identifier.clone_from(t);
                }
            }
            Role::CalibratedValue => r.calibrated_value = int,
            Role::RawValue => r.raw_value = int,
            Role::Low => r.curve.low = int,
            Role::CenterLow => r.curve.center_low = int,
            Role::CenterHigh => r.curve.center_high = int,
            Role::High => r.curve.high = int,
            Role::WithCenter => r.curve.with_center = flag,
            Role::UnsavedChanges => r.unsaved = flag,
            Role::Claimed => {}
        }
        if role != Role::UnsavedChanges {
            let unsaved = !self.matches_saved(row);
            self.rows[row].unsaved = unsaved;
        }
        notices.push(Notice::Row(row));
        (true, notices)
    }

    fn limit_differs(&self, row: usize, role: Role, int: i64, flag: bool) -> bool {
        let c = &self.rows[row].curve;
        match role {
            Role::Low => c.low != int,
            Role::CenterLow => c.center_low != int,
            Role::CenterHigh => c.center_high != int,
            Role::High => c.high != int,
            Role::WithCenter => c.with_center != flag,
            _ => false,
        }
    }

    /// Resets one axis to the default limits (`reset`).
    pub fn reset(&mut self, row: usize) -> Vec<Notice> {
        let mut notices = Vec::new();
        if row >= self.rows.len() {
            return notices;
        }
        self.step(row, None, &mut notices);
        let default = Curve::default();
        let r = &mut self.rows[row];
        r.curve.low = default.low;
        r.curve.center_low = default.center_low;
        r.curve.center_high = default.center_high;
        r.curve.high = default.high;
        // Capture starts again from the next value read.
        r.cvalues = None;
        r.evalues = None;
        let unsaved = !self.matches_saved(row);
        self.rows[row].unsaved = unsaved;
        notices.push(Notice::Row(row));
        notices
    }

    // ---- Undo and Redo -----------------------------------------------------------------

    fn step(&mut self, row: usize, role: Option<Role>, notices: &mut Vec<Notice>) {
        let now = self.clock.monotonic();
        let last = self.last_step;
        self.last_step = Some((row, role, now));
        let same = role.is_some() && last.is_some_and(|(r, v, _)| (r, v) == (row, role));
        if let Some((_, _, at)) = last {
            if same && now.saturating_sub(at) < MERGE {
                return;
            }
        }
        self.undo.push((row, self.limits(row)));
        if self.undo.len() > UNDO_STEPS {
            let extra = self.undo.len() - UNDO_STEPS;
            self.undo.drain(..extra);
        }
        self.redo.clear();
        notices.push(Notice::Undo);
    }

    fn forget_steps(&mut self, notices: &mut Vec<Notice>) {
        self.last_step = None;
        if !self.undo.is_empty() || !self.redo.is_empty() {
            self.undo.clear();
            self.redo.clear();
            notices.push(Notice::Undo);
        }
    }

    fn put_limits(&mut self, row: usize, limits: Curve) -> Vec<Notice> {
        let mut notices = Vec::new();
        if row >= self.rows.len() {
            return notices;
        }
        // A capture running on that axis stops: the values are put back.
        let r = &mut self.rows[row];
        let capturing = r.center || r.extrema;
        r.center = false;
        r.extrema = false;
        if capturing {
            notices.push(Notice::CaptureStopped(row));
        }
        self.rows[row].curve = limits;
        let unsaved = !self.matches_saved(row);
        self.rows[row].unsaved = unsaved;
        notices.push(Notice::Row(row));
        self.last_step = None;
        notices.push(Notice::Undo);
        notices
    }

    pub fn undo(&mut self) -> Vec<Notice> {
        let Some((row, limits)) = self.undo.pop() else {
            return Vec::new();
        };
        if row < self.rows.len() {
            self.redo.push((row, self.limits(row)));
        }
        self.put_limits(row, limits)
    }

    pub fn redo(&mut self) -> Vec<Notice> {
        let Some((row, limits)) = self.redo.pop() else {
            return Vec::new();
        };
        if row < self.rows.len() {
            self.undo.push((row, self.limits(row)));
        }
        self.put_limits(row, limits)
    }

    // ---- capture -----------------------------------------------------------------------

    /// Starts or stops capturing the centre (`calibrateCenter`).
    pub fn calibrate_center(&mut self, row: usize, active: bool) -> Vec<Notice> {
        let mut notices = Vec::new();
        if row >= self.rows.len() {
            return notices;
        }
        if active {
            self.step(row, None, &mut notices);
        }
        let r = &mut self.rows[row];
        r.center = active;
        r.extrema = false;
        r.cvalues = None;
        if active {
            r.curve.center_low = 0;
            r.curve.center_high = 0;
            notices.push(Notice::Row(row));
        }
        notices
    }

    /// Starts or stops capturing the range (`calibrateExtrema`).
    pub fn calibrate_extrema(&mut self, row: usize, active: bool) -> Vec<Notice> {
        let mut notices = Vec::new();
        if row >= self.rows.len() {
            return notices;
        }
        if active {
            self.step(row, None, &mut notices);
        }
        let r = &mut self.rows[row];
        r.extrema = active;
        r.center = false;
        r.evalues = None;
        if active {
            r.curve.low = 0;
            r.curve.high = 0;
            notices.push(Notice::Row(row));
        }
        notices
    }

    /// A live value of an axis of the stick shown (`_event_callback`; Python filters out
    /// the events the program made itself). Nothing for another stick or axis.
    pub fn axis_event(&mut self, guid: &str, axis_id: u32, raw: i64) -> Vec<Notice> {
        let Some(device) = &self.device else {
            return Vec::new();
        };
        if guid_key(&device.guid) != guid_key(guid) {
            return Vec::new();
        }
        let Some(row) = self.rows.iter().position(|r| r.axis_id == axis_id) else {
            return Vec::new();
        };
        let state = &mut self.rows[row];
        state.raw_value = raw;
        state.calibrated_value = state.calibrated(raw);

        // A capture starts from the first value read (not from 0: an off-centre stick got
        // a lopsided centre).
        let mut changed = false;
        if state.center && state.cvalues.is_none() {
            state.cvalues = Some((raw, raw));
            state.curve.center_low = raw;
            state.curve.center_high = raw;
            changed = true;
        }
        if state.extrema && state.evalues.is_none() {
            state.evalues = Some((raw, raw));
            state.curve.low = raw;
            state.curve.high = raw;
            changed = true;
        }
        if state.center {
            if let Some((lo, hi)) = &mut state.cvalues {
                if *lo > raw {
                    *lo = raw;
                    state.curve.center_low = raw;
                    changed = true;
                }
                if *hi < raw {
                    *hi = raw;
                    state.curve.center_high = raw;
                    changed = true;
                }
            }
        } else if state.extrema {
            if let Some((lo, hi)) = &mut state.evalues {
                if *lo > raw {
                    *lo = raw;
                    state.curve.low = raw;
                    changed = true;
                }
                if *hi < raw {
                    *hi = raw;
                    state.curve.high = raw;
                    changed = true;
                }
            }
        }
        if (state.center || state.extrema) && changed {
            state.unsaved = true;
        }
        vec![Notice::Row(row)]
    }

    // ---- saving ------------------------------------------------------------------------

    /// Why axis `row` can't be saved, "" when it can.
    fn refused(&self, row: usize) -> &'static str {
        refused_reason(&self.rows[row].curve)
    }

    pub fn save_refused_reason(&self, row: usize) -> &'static str {
        if row >= self.rows.len() {
            ""
        } else {
            self.refused(row)
        }
    }

    pub fn save_all_refused_reason(&self) -> &'static str {
        for (i, row) in self.rows.iter().enumerate() {
            if row.unsaved && !self.refused(i).is_empty() {
                return self.refused(i);
            }
        }
        ""
    }

    /// Saves one axis to the module file (`save`).
    pub fn save(&mut self, row: usize) -> (bool, Vec<Notice>) {
        let Some(device) = self.device.clone() else {
            self.log(&format!(
                "Persist calibration skipped index={row} reason='no module'"
            ));
            return (false, Vec::new());
        };
        if self.module_slug.is_empty() {
            self.log(&format!(
                "Persist calibration skipped index={row} reason='no module'"
            ));
            return (false, Vec::new());
        }
        if row >= self.rows.len() {
            self.log(&format!(
                "Persist calibration skipped index={row} reason='bad index'"
            ));
            return (false, Vec::new());
        }
        if !self.refused(row).is_empty() {
            self.log(&format!(
                "Persist calibration refused index={row} reason='no range'"
            ));
            return (false, Vec::new());
        }
        let axis_id = self.rows[row].axis_id;
        let saved = self
            .backend
            .write_axes(&self.module_slug, &[(axis_id, self.rows[row].curve)]);
        if !saved {
            self.log(&format!(
                "Persist calibration skipped slug={} axis={axis_id} reason='write failed'",
                self.module_slug
            ));
            return (false, Vec::new());
        }
        let notices = vec![self.saved(row, &device)];
        (true, notices)
    }

    /// After an axis is written: mark it saved and use it at once (`_saved`).
    fn saved(&mut self, row: usize, device: &DeviceInfo) -> Notice {
        let axis_id = self.rows[row].axis_id;
        self.rows[row].unsaved = false;
        self.backend.reload_calibration(&device.guid, axis_id);
        self.log(&format!(
            "Persist calibration ok slug={} guid={} axis={axis_id}",
            self.module_slug, device.guid
        ));
        Notice::Row(row)
    }

    pub fn has_unsaved(&self) -> bool {
        self.rows.iter().any(|r| r.unsaved)
    }

    /// Every unsaved axis, written to the module file in one save (`saveAll`).
    pub fn save_all(&mut self) -> (bool, Vec<Notice>) {
        let rows: Vec<usize> = (0..self.rows.len())
            .filter(|i| self.rows[*i].unsaved)
            .collect();
        if rows.is_empty() {
            return (true, Vec::new());
        }
        if rows.iter().any(|i| !self.refused(*i).is_empty()) {
            self.log("Persist calibration refused (save all) reason='no range'");
            return (false, Vec::new());
        }
        let Some(device) = self.device.clone() else {
            self.log("Persist calibration skipped (save all) reason='no module'");
            return (false, Vec::new());
        };
        if self.module_slug.is_empty() {
            self.log("Persist calibration skipped (save all) reason='no module'");
            return (false, Vec::new());
        }
        let axes: Vec<(u32, Curve)> = rows
            .iter()
            .map(|i| (self.rows[*i].axis_id, self.rows[*i].curve))
            .collect();
        if !self.backend.write_axes(&self.module_slug, &axes) {
            self.log(&format!(
                "Persist calibration skipped slug={} reason='write failed'",
                self.module_slug
            ));
            return (false, Vec::new());
        }
        let notices = rows.iter().map(|i| self.saved(*i, &device)).collect();
        (true, notices)
    }

    pub fn module_file_path(&self) -> String {
        self.backend.module_file_path(&self.module_slug)
    }

    fn log(&self, message: &str) {
        self.backend.log(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::VirtualClock;
    use std::collections::BTreeMap;

    const GUID: &str = "11111111-2222-3333-4444-555555555555";

    /// A module file in memory: saved curves, writes and reloads recorded.
    struct Fake {
        sticks: Mutex<Vec<ModuleRow>>,
        saved: Mutex<BTreeMap<u32, Curve>>,
        writes: Mutex<Vec<Vec<(u32, Curve)>>>,
        reloads: Mutex<Vec<(String, u32)>>,
        logs: Mutex<Vec<String>>,
        claimed: Option<Vec<u32>>,
        connected: bool,
        write_ok: bool,
    }

    impl Fake {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                sticks: Mutex::new(vec![row("Stick", "stick", "stick", GUID)]),
                saved: Mutex::default(),
                writes: Mutex::default(),
                reloads: Mutex::default(),
                logs: Mutex::default(),
                claimed: Some(vec![1]),
                connected: true,
                write_ok: true,
            })
        }
    }

    fn row(name: &str, slug: &str, key: &str, guid: &str) -> ModuleRow {
        ModuleRow {
            name: name.into(),
            slug: slug.into(),
            key: key.into(),
            guid: guid.into(),
            path: format!("{slug}/module.json"),
            rebind: false,
        }
    }

    impl CalibrationBackend for Fake {
        fn modules(&self) -> Vec<ModuleRow> {
            self.sticks.lock().unwrap().clone()
        }
        fn device_id_key(&self, name: &str, guid: &str) -> String {
            format!("{name}|{guid}")
        }
        fn open(&self, slug: &str) -> Option<DeviceInfo> {
            let known = self.sticks.lock().unwrap().iter().any(|r| r.key == slug);
            (known && self.connected).then(|| DeviceInfo {
                guid: GUID.into(),
                axes: vec![
                    AxisInfo {
                        axis_id: 1,
                        label: "X Axis".into(),
                    },
                    AxisInfo {
                        axis_id: 2,
                        label: "Y Axis".into(),
                    },
                ],
            })
        }
        fn claimed_axes(&self, _slug: &str) -> Option<Vec<u32>> {
            self.claimed.clone()
        }
        fn saved_curve(&self, _slug: &str, _guid: &str, axis_id: u32) -> Curve {
            self.saved
                .lock()
                .unwrap()
                .get(&axis_id)
                .copied()
                .unwrap_or_default()
        }
        fn write_axes(&self, _slug: &str, axes: &[(u32, Curve)]) -> bool {
            if !self.write_ok {
                return false;
            }
            self.writes.lock().unwrap().push(axes.to_vec());
            for (id, curve) in axes {
                self.saved.lock().unwrap().insert(*id, *curve);
            }
            true
        }
        fn reload_calibration(&self, guid: &str, axis_id: u32) {
            self.reloads.lock().unwrap().push((guid.into(), axis_id));
        }
        fn module_file_path(&self, slug: &str) -> String {
            format!("{slug}/module.json")
        }
        fn log(&self, message: &str) {
            self.logs.lock().unwrap().push(message.into());
        }
    }

    fn shown(fake: &Arc<Fake>) -> (AxisList, Arc<VirtualClock>) {
        let clock = Arc::new(VirtualClock::starting_now());
        let mut list = AxisList::with_clock(fake.clone(), clock.clone());
        let opened = list.lookup("Stick ").expect("the stick opens");
        list.adopt(opened);
        (list, clock)
    }

    fn int(list: &AxisList, row: usize, role: Role) -> i64 {
        match list.value(row, role) {
            Some(Value::Int(n)) => n,
            other => panic!("not a number: {other:?}"),
        }
    }

    fn flag(list: &AxisList, row: usize, role: Role) -> bool {
        matches!(list.value(row, role), Some(Value::Bool(true)))
    }

    fn set(list: &mut AxisList, row: usize, role: Role, n: i64) -> Vec<Notice> {
        list.set_value(row, role, &Value::Int(n)).1
    }

    #[test]
    fn roles_run_from_user_role_plus_one() {
        assert_eq!(Role::Identifier.id(), 0x101);
        assert_eq!(Role::Claimed.id(), 0x10A);
        for (role, _) in Role::ALL {
            assert_eq!(Role::from_id(role.id()), Some(role));
        }
        assert_eq!(Role::from_id(0x100), None);
        assert_eq!(Role::from_id(0x10B), None);
    }

    #[test]
    fn lists_every_axis_and_marks_the_unclaimed() {
        let fake = Fake::new();
        let (list, _clock) = shown(&fake);
        assert_eq!(list.row_count(), 2);
        assert_eq!(list.module_slug(), "stick");
        assert_eq!(
            list.value(0, Role::Identifier),
            Some(Value::Text("X Axis".into()))
        );
        assert!(flag(&list, 0, Role::Claimed));
        assert!(!flag(&list, 1, Role::Claimed));
        assert_eq!(int(&list, 0, Role::Low), -32768);
        assert_eq!(int(&list, 0, Role::High), 32767);
        assert!(flag(&list, 0, Role::WithCenter));
        assert!(!flag(&list, 0, Role::UnsavedChanges));
        assert!(list.value(5, Role::Low).is_none());
    }

    #[test]
    fn no_claim_shows_every_axis_as_claimed() {
        let mut fake = Fake::new();
        Arc::get_mut(&mut fake).unwrap().claimed = None;
        let (list, _clock) = shown(&fake);
        assert!(flag(&list, 1, Role::Claimed));
    }

    #[test]
    fn a_stick_that_is_not_there_changes_nothing_but_is_remembered() {
        let mut fake = Fake::new();
        Arc::get_mut(&mut fake).unwrap().connected = false;
        let mut list = AxisList::new(fake.clone());
        assert!(list.lookup("stick").is_none());
        assert_eq!(list.row_count(), 0);
        assert_eq!(list.wanted_after_device_change().as_deref(), Some("stick"));
        assert!(list.lookup("").is_none());
        assert!(list.lookup("nobody").is_none());
        // The same one again is nothing to do.
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        assert!(list.lookup("STICK").is_none());
        assert_eq!(list.wanted_after_device_change(), None);
    }

    #[test]
    fn a_live_value_reads_raw_and_calibrated() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        let notices = list.axis_event(GUID, 1, 32767);
        assert_eq!(notices, [Notice::Row(0)]);
        assert_eq!(int(&list, 0, Role::RawValue), 32767);
        // floor(1.0 * 65535 / 2)
        assert_eq!(int(&list, 0, Role::CalibratedValue), 32767);
        list.axis_event(GUID, 1, -32768);
        assert_eq!(int(&list, 0, Role::CalibratedValue), -32768);
        list.axis_event(GUID, 1, 0);
        assert_eq!(int(&list, 0, Role::CalibratedValue), 0);
        // Another stick's braces and case are the same stick; another stick or axis is not.
        assert!(!list
            .axis_event("{11111111-2222-3333-4444-555555555555}", 1, 5)
            .is_empty());
        assert!(list.axis_event("other", 1, 5).is_empty());
        assert!(list.axis_event(GUID, 9, 5).is_empty());
        assert!(!list.has_unsaved());
    }

    #[test]
    fn capturing_the_range_follows_the_stick_from_its_first_value() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        let started = list.calibrate_extrema(0, true);
        assert!(started.contains(&Notice::Undo) && started.contains(&Notice::Row(0)));
        assert_eq!(
            (int(&list, 0, Role::Low), int(&list, 0, Role::High)),
            (0, 0)
        );
        // An off-centre stick: the first value read is the start, not 0.
        list.axis_event(GUID, 1, 100);
        assert_eq!(
            (int(&list, 0, Role::Low), int(&list, 0, Role::High)),
            (100, 100)
        );
        list.axis_event(GUID, 1, -300);
        list.axis_event(GUID, 1, 900);
        list.axis_event(GUID, 1, 50);
        assert_eq!(
            (int(&list, 0, Role::Low), int(&list, 0, Role::High)),
            (-300, 900)
        );
        assert!(flag(&list, 0, Role::UnsavedChanges));
        list.calibrate_extrema(0, false);
        list.axis_event(GUID, 1, 5000);
        assert_eq!(int(&list, 0, Role::High), 900);
    }

    #[test]
    fn capturing_the_centre_and_switching_between_the_two() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        list.calibrate_center(0, true);
        list.axis_event(GUID, 1, 10);
        list.axis_event(GUID, 1, -20);
        list.axis_event(GUID, 1, 30);
        assert_eq!(
            (
                int(&list, 0, Role::CenterLow),
                int(&list, 0, Role::CenterHigh)
            ),
            (-20, 30)
        );
        // Starting the other capture stops this one.
        list.calibrate_extrema(0, true);
        list.axis_event(GUID, 1, 99);
        assert_eq!(int(&list, 0, Role::CenterHigh), 30);
        assert_eq!(int(&list, 0, Role::High), 99);
    }

    #[test]
    fn a_zero_width_range_never_reads_garbage() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        list.calibrate_extrema(0, true);
        list.axis_event(GUID, 1, 7);
        assert_eq!(int(&list, 0, Role::CalibratedValue), 0);
    }

    #[test]
    fn a_typed_value_undoes_and_redoes() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        let notices = set(&mut list, 0, Role::High, 30000);
        assert_eq!(notices, [Notice::Undo, Notice::Row(0)]);
        assert!(list.can_undo() && !list.can_redo());
        assert!(flag(&list, 0, Role::UnsavedChanges));
        let undone = list.undo();
        assert_eq!(int(&list, 0, Role::High), 32767);
        assert!(undone.contains(&Notice::Row(0)) && undone.contains(&Notice::Undo));
        assert!(!flag(&list, 0, Role::UnsavedChanges));
        assert!(list.can_redo());
        list.redo();
        assert_eq!(int(&list, 0, Role::High), 30000);
        // Nothing to go back to: nothing announced.
        assert!(list.redo().is_empty());
    }

    #[test]
    fn a_held_spin_box_is_one_step_but_a_pause_is_two() {
        let fake = Fake::new();
        let (mut list, clock) = shown(&fake);
        for value in [32000, 31000, 30000] {
            set(&mut list, 0, Role::High, value);
        }
        assert_eq!(list.undo.len(), 1);
        // Another value of the same axis is another step.
        set(&mut list, 0, Role::Low, -100);
        assert_eq!(list.undo.len(), 2);
        // The same value again, after the merge time.
        clock.step(MERGE * 2);
        set(&mut list, 0, Role::Low, -200);
        assert_eq!(list.undo.len(), 3);
        list.undo();
        list.undo();
        list.undo();
        assert_eq!(list.limits(0), Curve::default());
        // A value that does not change is no step.
        let before = list.undo.len();
        set(&mut list, 0, Role::High, 32767);
        assert_eq!(list.undo.len(), before);
    }

    #[test]
    fn a_new_change_drops_the_redo_steps_and_the_steps_are_capped() {
        let fake = Fake::new();
        let (mut list, clock) = shown(&fake);
        set(&mut list, 0, Role::High, 100);
        list.undo();
        assert!(list.can_redo());
        set(&mut list, 0, Role::High, 200);
        assert!(!list.can_redo());
        for i in 0..UNDO_STEPS as i64 + 20 {
            clock.step(MERGE * 2);
            set(&mut list, 0, Role::High, 1000 + i);
        }
        assert_eq!(list.undo.len(), UNDO_STEPS);
    }

    #[test]
    fn reset_and_a_capture_are_steps_and_undo_stops_the_capture() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        set(&mut list, 0, Role::Low, -20000);
        let before_reset = list.limits(0);
        list.reset(0);
        assert_eq!(list.limits(0), Curve::default());
        list.calibrate_extrema(0, true);
        assert!(list.rows[0].extrema);
        let undone = list.undo();
        assert!(!list.rows[0].extrema);
        assert!(undone.contains(&Notice::CaptureStopped(0)));
        list.undo();
        assert_eq!(list.limits(0), before_reset);
        assert!(list.reset(9).is_empty());
    }

    /// 03 S105 (was test_calibration_unsaved.py): a changed limit shows as
    /// unsaved, and back at the saved values it is not unsaved.
    #[test]
    fn a_changed_limit_is_unsaved_and_back_at_the_saved_values_is_not() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        assert!(!flag(&list, 0, Role::UnsavedChanges));
        set(&mut list, 0, Role::High, 30000);
        assert!(flag(&list, 0, Role::UnsavedChanges));
        set(&mut list, 0, Role::High, 32767);
        assert!(!flag(&list, 0, Role::UnsavedChanges));
    }

    #[test]
    fn going_back_to_the_saved_values_drops_the_steps() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        set(&mut list, 0, Role::High, 30000);
        let notices = list.discard().unwrap();
        assert!(notices.contains(&Notice::Undo));
        assert!(!list.can_undo() && !list.can_redo());
        assert_eq!(int(&list, 0, Role::High), 32767);
        let mut empty = AxisList::new(fake);
        assert!(empty.discard().is_none());
    }

    #[test]
    fn a_curve_that_cannot_be_used_is_refused_with_its_reason() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        set(&mut list, 0, Role::Low, 500);
        set(&mut list, 0, Role::High, 100);
        let above = list.save_refused_reason(0);
        assert!(
            above.starts_with("This isn't saved because the lowest value is above the highest.")
        );
        set(&mut list, 0, Role::High, 500);
        assert!(list
            .save_refused_reason(0)
            .contains("lowest and highest values are the same"));
        set(&mut list, 0, Role::High, 1000);
        assert!(list.save_refused_reason(0).contains("center is outside"));
        assert_eq!(list.save_all_refused_reason(), list.save_refused_reason(0));
        assert_eq!(list.save_refused_reason(7), "");
        // Refused: nothing written, and said in the log.
        assert!(!list.save(0).0);
        assert!(!list.save_all().0);
        assert!(fake.writes.lock().unwrap().is_empty());
        assert!(fake
            .logs
            .lock()
            .unwrap()
            .iter()
            .any(|l| l.contains("reason='no range'")));
        // Without a centre the same limits are fine.
        list.set_value(0, Role::WithCenter, &Value::Bool(false));
        assert_eq!(list.save_refused_reason(0), "");
    }

    #[test]
    fn saving_writes_marks_saved_and_reloads_the_curve() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        set(&mut list, 0, Role::High, 30000);
        set(&mut list, 1, Role::Low, -1000);
        assert!(list.has_unsaved());
        let (ok, notices) = list.save(0);
        assert!(ok && notices == [Notice::Row(0)]);
        assert!(!flag(&list, 0, Role::UnsavedChanges));
        assert!(flag(&list, 1, Role::UnsavedChanges));
        assert_eq!(
            fake.reloads.lock().unwrap().as_slice(),
            [(GUID.to_string(), 1)]
        );
        assert!(fake
            .logs
            .lock()
            .unwrap()
            .iter()
            .any(|l| l == &format!("Persist calibration ok slug=stick guid={GUID} axis=1")));
        // Save All writes what is left in one save.
        let (ok, _) = list.save_all();
        assert!(ok && !list.has_unsaved());
        assert_eq!(fake.writes.lock().unwrap().len(), 2);
        assert_eq!(fake.writes.lock().unwrap()[1].len(), 1);
        // Nothing unsaved: true and nothing written.
        assert!(list.save_all().0);
        assert_eq!(fake.writes.lock().unwrap().len(), 2);
        // Setting the saved value back is nothing unsaved.
        set(&mut list, 0, Role::High, 1);
        assert!(flag(&list, 0, Role::UnsavedChanges));
        set(&mut list, 0, Role::High, 30000);
        assert!(!flag(&list, 0, Role::UnsavedChanges));
    }

    #[test]
    fn a_failed_write_keeps_the_axis_unsaved() {
        let mut fake = Fake::new();
        Arc::get_mut(&mut fake).unwrap().write_ok = false;
        let (mut list, _clock) = shown(&fake);
        set(&mut list, 0, Role::High, 30000);
        assert!(!list.save(0).0);
        assert!(!list.save_all().0);
        assert!(flag(&list, 0, Role::UnsavedChanges));
        assert!(fake
            .logs
            .lock()
            .unwrap()
            .iter()
            .any(|l| l == "Persist calibration skipped slug=stick axis=1 reason='write failed'"));
        // No stick: skipped, and a bad index is said.
        let mut none = AxisList::new(fake.clone());
        assert!(!none.save(0).0);
        assert!(none.save_all().0);
        let (mut list, _clock) = shown(&Fake::new());
        assert!(!list.save(9).0);
    }

    #[test]
    fn the_claimed_role_and_bad_rows_cannot_be_written() {
        let fake = Fake::new();
        let (mut list, _clock) = shown(&fake);
        assert!(!list.set_value(0, Role::Claimed, &Value::Bool(false)).0);
        assert!(!list.set_value(9, Role::Low, &Value::Int(1)).0);
        assert!(
            list.set_value(0, Role::UnsavedChanges, &Value::Bool(true))
                .0
        );
        assert!(flag(&list, 0, Role::UnsavedChanges));
        assert!(list.set_value(0, Role::RawValue, &Value::Int(3)).0);
        assert_eq!(int(&list, 0, Role::RawValue), 3);
    }

    #[test]
    fn the_stick_asked_for_is_read_once_it_is_back() {
        let mut fake = Fake::new();
        Arc::get_mut(&mut fake).unwrap().connected = false;
        let mut list = AxisList::new(fake.clone());
        assert!(list.lookup("stick").is_none());
        assert_eq!(list.wanted_after_device_change().as_deref(), Some("stick"));
        let back = {
            let mut f = Fake::new();
            Arc::get_mut(&mut f).unwrap().connected = true;
            f
        };
        let mut list = AxisList::new(back);
        let opened = list.lookup("stick").unwrap();
        list.adopt(opened);
        assert_eq!(list.wanted_after_device_change(), None);
    }

    #[test]
    fn the_module_file_path_comes_from_the_backend() {
        let fake = Fake::new();
        let (list, _clock) = shown(&fake);
        assert_eq!(list.module_file_path(), "stick/module.json");
    }

    #[test]
    fn the_stick_list_reloads_only_on_a_change() {
        let fake = Fake::new();
        let mut list = ModuleList::new(fake.clone());
        assert_eq!(list.rows().len(), 1);
        assert!(!list.reload());
        fake.sticks.lock().unwrap().push(row(
            "Stick",
            "stick",
            "stick@22222222",
            "22222222-0000-0000-0000-000000000000",
        ));
        assert!(list.reload());
        assert_eq!(list.rows().len(), 2);
        assert_eq!(
            list.device_id_of(" STICK@22222222 "),
            "Stick|22222222-0000-0000-0000-000000000000"
        );
        assert_eq!(list.device_id_of("nobody"), "");
    }

    #[test]
    fn the_refusal_words_match_the_python_window() {
        let range = Curve {
            low: 5,
            center_low: 5,
            center_high: 5,
            high: 5,
            with_center: true,
        };
        assert_eq!(
            refused_reason(&range),
            "This isn't saved because the axis's lowest and highest values are the same. \
             Move the axis through its full range, then save."
        );
        let above = Curve {
            low: 9,
            high: 1,
            ..range
        };
        assert_eq!(
            refused_reason(&above),
            "This isn't saved because the lowest value is above the highest. \
             Calibrate the full range again, then save."
        );
        let outside = Curve {
            low: 0,
            center_low: 50,
            center_high: 60,
            high: 10,
            with_center: true,
        };
        assert_eq!(
            refused_reason(&outside),
            "This isn't saved because the axis's center is outside its lowest and highest \
             values. Calibrate the center and the full range again, then save."
        );
        assert_eq!(refused_reason(&Curve::default()), "");
    }
}
