// SPDX-License-Identifier: GPL-3.0-only

//! `WindowPlacement` (01 S145 and the list pages' Appearance; moved from the class in
//! `gremlin/ui/window_placement.py`): where windows reopen, the pane and panel settings and the
//! list pages' Appearance, all kept in the program's settings (`global/internal`).
//!
//! No Qt. The settings, the screens and the window are reached through [`Store`], [`Host`] and
//! [`Window`]; the calls are made in the order the Python class made them (`tests.rs` checks
//! them, call by call, against the real Python class over fakes). The module-level functions
//! of `window_placement.py` stay in Python: other Python code calls them.

use std::sync::{Arc, Mutex};

use gremlin_core::pyjson::{self, Style};
use gremlin_core::pytext;
use serde_json::{Map, Value};

use crate::py_value;

pub const KEY_X: &str = "window-x";
pub const KEY_Y: &str = "window-y";
pub const KEY_W: &str = "window-width";
pub const KEY_H: &str = "window-height";
pub const KEY_MAX: &str = "window-maximized";
pub const KEY_DISPLAY_PANELS: &str = "display-panels";
pub const KEY_CLOSE_PANE: &str = "close-pane-after-ok";
pub const KEY_PANE_W: &str = "action-pane-width";
pub const KEY_TOOLS: &str = "tool-windows";
pub const KEY_TOOL_ROWS: &str = "tool-rows";
pub const KEY_LIST_APPEARANCE: &str = "list-appearance";

pub const DEFAULT_W: i64 = 1400;
pub const DEFAULT_H: i64 = 900;

/// A `QRect` (x, y, width, height).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn new(x: i64, y: i64, w: i64, h: i64) -> Self {
        Self { x, y, w, h }
    }

    /// `QRect.intersected`; an empty result has no width or height.
    fn intersected(&self, other: &Rect) -> Rect {
        let left = self.x.max(other.x);
        let top = self.y.max(other.y);
        let right = (self.x + self.w).min(other.x + other.w);
        let bottom = (self.y + self.h).min(other.y + other.h);
        if self.w <= 0
            || self.h <= 0
            || other.w <= 0
            || other.h <= 0
            || right <= left
            || bottom <= top
        {
            return Rect::new(0, 0, 0, 0);
        }
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// A `QMargins`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margins {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}

/// Used before the window is shown, when Qt does not know the frame yet.
const FRAME_FALLBACK: Margins = Margins {
    left: 11,
    top: 45,
    right: 11,
    bottom: 11,
};

/// A screen: its work area and device pixel ratio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub avail: Rect,
    pub dpr: f64,
}

/// The program's settings (`Configuration`, section `global`, group `internal`).
pub trait Store {
    /// `_ensure()`: registers the settings (every call, as Python did).
    fn ensure(&self);
    /// `cfg.value(...)` of a key, as the value Python holds.
    fn get(&self, key: &str) -> Value;
    /// `cfg.set(...)`.
    fn set(&self, key: &str, value: Value);
}

/// The screens.
pub trait Host {
    /// `_available_screens()`.
    fn screens(&self) -> Vec<Screen>;
    /// `_screen_at(QCursor.pos())`: the screen under the mouse, else the primary one.
    fn cursor_screen(&self) -> Option<Screen>;
    /// `_main_window_screen()`: the main window's screen, else the mouse's.
    fn main_window_screen(&self) -> Option<Screen>;
}

/// A `QWindow`.
pub trait Window {
    fn minimum_size(&self) -> (i64, i64);
    fn frame_margins(&self) -> Margins;
    fn device_pixel_ratio(&self) -> f64;
    fn is_visible(&self) -> bool;
    fn is_maximized(&self) -> bool;
    /// `setVisibility(Maximized or Windowed)`.
    fn set_visibility(&self, maximized: bool);
    /// `setWindowStates(WindowMaximized or WindowNoState)`.
    fn set_window_state(&self, maximized: bool);
    fn set_geometry(&self, rect: Rect);
    fn set_minimum_width(&self, width: i64);
    fn set_minimum_height(&self, height: i64);
    fn pos_size(&self) -> Rect;
    fn set_width(&self, width: i64);
    fn set_height(&self, height: i64);
}

/// What the rules need from the program beyond Qt.
pub trait PlacementBackend: Send + Sync {
    /// `_ensure()`.
    fn ensure(&self);
    /// `cfg.value("global", "internal", key)` as JSON text (`json.dumps`).
    fn value(&self, key: &str) -> String;
    /// `cfg.set("global", "internal", key, json.loads(text))`.
    fn set(&self, key: &str, json_text: &str);
    /// The address of the program's main window (0 when there is none yet).
    fn main_window_address(&self) -> usize;
}

static BACKEND: Mutex<Option<Arc<dyn PlacementBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn PlacementBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn PlacementBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A [`Store`] over the installed [`PlacementBackend`].
pub struct BackendStore(pub Arc<dyn PlacementBackend>);

impl Store for BackendStore {
    fn ensure(&self) {
        self.0.ensure();
    }
    fn get(&self, key: &str) -> Value {
        pyjson::parse(&self.0.value(key)).unwrap_or(Value::Null)
    }
    fn set(&self, key: &str, value: Value) {
        self.0.set(key, &dumps(&value));
    }
}

/// `json.dumps(value)`.
fn dumps(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

/// `json.dumps(value, sort_keys=True)`.
fn dumps_sorted(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT.sorted())
}

// ---- Python's value rules ----------------------------------------------------------------

/// Python truthiness of a JSON value.
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// `int(v)`: `None` when Python raises `TypeError` or `ValueError`.
fn py_int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.is_finite())
                .map(|f| f.trunc() as i64)
        }),
        Value::String(s) => py_value::py_int(s).and_then(|n| n.small()),
        _ => None,
    }
}

/// `cfg.value(...) or default` for an int setting, then `int(...)`.
fn int_or(v: &Value, default: i64) -> i64 {
    if truthy(v) {
        py_int_of(v).unwrap_or(default)
    } else {
        default
    }
}

/// `json.loads(str(raw or "{}"))` as an object; `{}` for a bad text or another kind of value.
fn object_of(raw: &Value) -> Map<String, Value> {
    let text = if truthy(raw) {
        py_value::py_str(raw)
    } else {
        "{}".to_string()
    };
    match pyjson::parse(&text) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn object_value(map: Map<String, Value>) -> Value {
    Value::Object(map)
}

/// `_json_object`: the text as an object, or `None`.
fn json_object(text: &str) -> Option<Map<String, Value>> {
    match pyjson::parse(text) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

// ---- Screens and rectangles --------------------------------------------------------------

fn intersects_enough(rect: &Rect, screen: &Screen) -> bool {
    let visible = rect.intersected(&screen.avail);
    if visible.w < 200 || visible.h < 80 {
        return false;
    }
    (visible.w * visible.h) as f64 >= 0.35 * rect.w as f64 * rect.h as f64
}

fn centered(size: (i64, i64), screen: &Screen) -> Rect {
    let avail = screen.avail;
    let width = size.0.max(900).min(avail.w);
    let height = size.1.max(600).min(avail.h);
    Rect::new(
        avail.x + 0.max((avail.w - width).div_euclid(2)),
        avail.y + 0.max((avail.h - height).div_euclid(2)),
        width,
        height,
    )
}

fn frame_margins(window: &dyn Window) -> Margins {
    let m = window.frame_margins();
    if m.top <= 0 && m.left <= 0 {
        FRAME_FALLBACK
    } else {
        m
    }
}

fn placed_screen(saved: &Rect, host: &dyn Host) -> Option<Screen> {
    host.screens()
        .into_iter()
        .find(|s| intersects_enough(saved, s))
}

fn fit_client(rect: Rect, screen: &Screen, m: Margins) -> Rect {
    let avail = screen.avail;
    let frame_w = (rect.w + m.left + m.right).min(1.max(avail.w));
    let frame_h = (rect.h + m.top + m.bottom).min(1.max(avail.h));
    let frame_x = rect.x - m.left;
    let frame_y = rect.y - m.top;
    let frame_x = frame_x.max(avail.x).min(avail.x + 0.max(avail.w - frame_w));
    let frame_y = frame_y.max(avail.y).min(avail.y + 0.max(avail.h - frame_h));
    Rect::new(
        frame_x + m.left,
        frame_y + m.top,
        1.max(frame_w - m.left - m.right),
        1.max(frame_h - m.top - m.bottom),
    )
}

fn never_placed(saved: &Rect) -> bool {
    (saved.x, saved.y, saved.w, saved.h) == (0, 0, DEFAULT_W, DEFAULT_H)
}

fn best_screen(rect: &Rect, host: &dyn Host) -> Option<Screen> {
    let mut best = None;
    let mut best_area = 0;
    for screen in host.screens() {
        if !intersects_enough(rect, &screen) {
            continue;
        }
        let visible = rect.intersected(&screen.avail);
        let area = visible.w * visible.h;
        if area > best_area {
            best = Some(screen);
            best_area = area;
        }
    }
    best
}

fn margins_on(window: &dyn Window, screen: &Screen) -> Margins {
    let m = frame_margins(window);
    let ratio = window.device_pixel_ratio() / screen.dpr;
    // ZeroDivisionError, and a ratio that is not a number, leave the margins as they are.
    if !ratio.is_finite() || ratio <= 0.0 || (ratio - 1.0).abs() < 0.01 {
        return m;
    }
    let scale = |v: i64| (v as f64 * ratio).round_ties_even() as i64;
    Margins {
        left: scale(m.left),
        top: scale(m.top),
        right: scale(m.right),
        bottom: scale(m.bottom),
    }
}

fn limit_minimum(window: &dyn Window, screen: &Screen, m: Margins) {
    let avail = screen.avail;
    let max_w = 1.max(avail.w - m.left - m.right);
    let max_h = 1.max(avail.h - m.top - m.bottom);
    let minimum = window.minimum_size();
    if minimum.0 > max_w {
        window.set_minimum_width(max_w);
    }
    if minimum.1 > max_h {
        window.set_minimum_height(max_h);
    }
}

fn centered_frame(size: (i64, i64), screen: &Screen, m: Margins) -> Rect {
    let avail = screen.avail;
    let frame_w = (size.0 + m.left + m.right).min(avail.w);
    let frame_h = (size.1 + m.top + m.bottom).min(avail.h);
    let rect = Rect::new(
        avail.x + 0.max((avail.w - frame_w).div_euclid(2)) + m.left,
        avail.y + 0.max((avail.h - frame_h).div_euclid(2)) + m.top,
        size.0,
        size.1,
    );
    fit_client(rect, screen, m)
}

/// `_set_maximized`: windowed or maximized without showing a hidden window.
fn set_maximized(window: &dyn Window, maximized: bool) {
    if window.is_visible() {
        window.set_visibility(maximized);
    } else {
        window.set_window_state(maximized);
    }
}

// ---- The main window ---------------------------------------------------------------------

/// `restore_window`.
pub fn restore_window(store: &dyn Store, host: &dyn Host, window: &dyn Window) {
    store.ensure();
    let saved = Rect::new(
        py_int_of(&store.get(KEY_X)).unwrap_or(0),
        py_int_of(&store.get(KEY_Y)).unwrap_or(0),
        int_or(&store.get(KEY_W), DEFAULT_W),
        int_or(&store.get(KEY_H), DEFAULT_H),
    );
    let minimum = window.minimum_size();
    let size = (saved.w.max(minimum.0), saved.h.max(minimum.1));
    let screen = if never_placed(&saved) {
        None
    } else {
        placed_screen(&saved, host)
    };
    let fitted = if let Some(screen) = screen {
        let wanted = Rect::new(saved.x, saved.y, size.0, size.1);
        fit_client(wanted, &screen, frame_margins(window))
    } else {
        let Some(screen) = host.cursor_screen() else {
            return;
        };
        centered(size, &screen)
    };
    window.set_visibility(false);
    window.set_geometry(fitted);
    if truthy(&store.get(KEY_MAX)) {
        window.set_visibility(true);
    }
}

/// `save_window`.
pub fn save_window(store: &dyn Store, window: &dyn Window) {
    store.ensure();
    let maximized = window.is_maximized();
    store.set(KEY_MAX, Value::Bool(maximized));
    if maximized {
        return;
    }
    let r = window.pos_size();
    store.set(KEY_X, r.x.into());
    store.set(KEY_Y, r.y.into());
    store.set(KEY_W, r.w.into());
    store.set(KEY_H, r.h.into());
}

// ---- Tool windows ------------------------------------------------------------------------

/// `restore_tool`.
pub fn restore_tool(
    store: &dyn Store,
    host: &dyn Host,
    window: &dyn Window,
    name: &str,
    default_w: i64,
    default_h: i64,
) {
    store.ensure();
    let tools = object_of(&store.get(KEY_TOOLS));
    let entry = match tools.get(name) {
        Some(Value::Object(map)) if !map.is_empty() => map.clone(),
        _ => Map::new(),
    };
    let (mut width, mut height) = match (
        py_int_of(entry.get("w").unwrap_or(&Value::from(default_w))),
        py_int_of(entry.get("h").unwrap_or(&Value::from(default_h))),
    ) {
        (Some(w), Some(h)) => (w, h),
        _ => (default_w, default_h),
    };
    let minimum = window.minimum_size();
    width = 200.max(width).max(minimum.0);
    height = 160.max(height).max(minimum.1);
    let saved = match (entry.get("x"), entry.get("y")) {
        (Some(x), Some(y)) => match (py_int_of(x), py_int_of(y)) {
            (Some(x), Some(y)) => Some(Rect::new(x, y, width, height)),
            _ => None,
        },
        _ => None,
    };
    let screen = saved.as_ref().and_then(|r| best_screen(r, host));
    if let (Some(saved), Some(screen)) = (saved, screen) {
        let m = margins_on(window, &screen);
        limit_minimum(window, &screen, m);
        set_maximized(window, false);
        window.set_geometry(fit_client(saved, &screen, m));
        if entry.get("max").is_some_and(truthy) {
            set_maximized(window, true);
        }
        return;
    }
    let Some(screen) = host.main_window_screen() else {
        window.set_width(width);
        window.set_height(height);
        return;
    };
    let m = margins_on(window, &screen);
    limit_minimum(window, &screen, m);
    set_maximized(window, false);
    window.set_geometry(centered_frame((width, height), &screen, m));
}

/// Whether a tool window has a saved size (D-SENS-SPACE: a window that fits itself to its
/// content does so only while it has none, the first time it opens).
pub fn has_tool(store: &dyn Store, name: &str) -> bool {
    store.ensure();
    let tools = object_of(&store.get(KEY_TOOLS));
    matches!(tools.get(name), Some(Value::Object(map)) if map.contains_key("w") && map.contains_key("h"))
}

/// `save_tool`.
pub fn save_tool(store: &dyn Store, window: &dyn Window, name: &str) {
    store.ensure();
    let mut saved = object_of(&store.get(KEY_TOOLS));
    let mut entry = match saved.get(name) {
        Some(Value::Object(map)) => map.clone(),
        _ => Map::new(),
    };
    let maximized = window.is_maximized();
    entry.insert("max".into(), Value::Bool(maximized));
    if !maximized {
        let r = window.pos_size();
        entry.insert("x".into(), r.x.into());
        entry.insert("y".into(), r.y.into());
        entry.insert("w".into(), r.w.into());
        entry.insert("h".into(), r.h.into());
    }
    saved.insert(name.to_string(), object_value(entry));
    store.set(
        KEY_TOOLS,
        Value::String(dumps_sorted(&Value::Object(saved))),
    );
}

// ---- Tool rows ---------------------------------------------------------------------------

/// `toolRowState`: the saved state as `json.dumps` text.
pub fn tool_row_state(store: &dyn Store, name: &str) -> String {
    store.ensure();
    let rows = object_of(&store.get(KEY_TOOL_ROWS));
    let state = match rows.get(name) {
        Some(v @ Value::Object(_)) => v.clone(),
        _ => Value::Object(Map::new()),
    };
    dumps(&state)
}

/// `saveToolRowState`.
pub fn save_tool_row_state(store: &dyn Store, name: &str, state_json: &str) {
    let Ok(state) = pyjson::parse(state_json) else {
        return;
    };
    if !matches!(state, Value::Object(_)) {
        return;
    }
    store.ensure();
    let mut rows = object_of(&store.get(KEY_TOOL_ROWS));
    rows.insert(name.to_string(), state);
    store.set(
        KEY_TOOL_ROWS,
        Value::String(dumps_sorted(&Value::Object(rows))),
    );
}

// ---- Panes and panels --------------------------------------------------------------------

/// `closePaneAfterOk`.
pub fn close_pane_after_ok(store: &dyn Store) -> bool {
    store.ensure();
    truthy(&store.get(KEY_CLOSE_PANE))
}

/// `setClosePaneAfterOk`.
pub fn set_close_pane_after_ok(store: &dyn Store, close_after: bool) {
    store.ensure();
    store.set(KEY_CLOSE_PANE, Value::Bool(close_after));
}

/// `actionPaneWidth`.
pub fn action_pane_width(store: &dyn Store) -> i64 {
    store.ensure();
    420.max(1600.min(int_or(&store.get(KEY_PANE_W), 560)))
}

/// `setActionPaneWidth`.
pub fn set_action_pane_width(store: &dyn Store, width: i64) {
    store.ensure();
    store.set(KEY_PANE_W, Value::from(420.max(1600.min(width))));
}

fn panel_key(kind: &str, device_id: &str) -> String {
    format!("{kind}|{}", pytext::lower(pytext::strip(device_id)))
}

fn panel_map(store: &dyn Store) -> Map<String, Value> {
    // `str(raw)` of the setting, read as an object; each value as a bool
    object_of(&store.get(KEY_DISPLAY_PANELS))
        .into_iter()
        .map(|(k, v)| (k, Value::Bool(truthy(&v))))
        .collect()
}

/// `displayPanelOpen`.
pub fn display_panel_open(store: &dyn Store, kind: &str, device_id: &str) -> bool {
    let device = pytext::strip(device_id);
    if device.is_empty() {
        return true;
    }
    store.ensure();
    let saved = panel_map(store);
    match saved.get(&panel_key(kind, device)) {
        None => true,
        Some(v) => truthy(v),
    }
}

/// `setDisplayPanelOpen`.
pub fn set_display_panel_open(store: &dyn Store, kind: &str, device_id: &str, open: bool) {
    let device = pytext::strip(device_id);
    if device.is_empty() {
        return;
    }
    store.ensure();
    let mut saved = panel_map(store);
    saved.insert(panel_key(kind, device), Value::Bool(open));
    store.set(
        KEY_DISPLAY_PANELS,
        Value::String(dumps_sorted(&Value::Object(saved))),
    );
}

// ---- List pages' Appearance --------------------------------------------------------------

/// `_all_list_appearances`.
fn all_appearances(store: &dyn Store) -> Map<String, Value> {
    store.ensure();
    object_of(&store.get(KEY_LIST_APPEARANCE))
}

/// `_store_list_appearances`.
fn store_appearances(store: &dyn Store, saved: Map<String, Value>) {
    let text = dumps_sorted(&Value::Object(saved));
    store.ensure();
    store.set(KEY_LIST_APPEARANCE, Value::String(text));
}

fn dict_of(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| matches!(v, Value::Object(_)))
}

/// `list_appearance`.
fn list_appearance(store: &dyn Store, page: &str) -> Value {
    let all = all_appearances(store);
    dict_of(all.get(page))
        .cloned()
        .unwrap_or(Value::Object(Map::new()))
}

/// `listAppearance`.
pub fn list_appearance_json(store: &dyn Store, page: &str) -> String {
    dumps_sorted(&list_appearance(store, page))
}

fn scoped_key(page: &str, scope: &str) -> String {
    format!("{page}/{scope}")
}

/// `set_list_appearance`.
fn set_list_appearance(store: &dyn Store, page: &str, values: Map<String, Value>) {
    let mut saved = all_appearances(store);
    if !values.is_empty() {
        saved.insert(page.to_string(), Value::Object(values));
    } else {
        saved.shift_remove(page);
    }
    store_appearances(store, saved);
}

/// `setListAppearance`.
pub fn set_list_appearance_json(store: &dyn Store, page: &str, json_text: &str) {
    if let Some(values) = json_object(json_text) {
        set_list_appearance(store, page, values);
    }
}

/// `listAppearanceFor`.
pub fn list_appearance_for_json(store: &dyn Store, page: &str, scope: &str) -> String {
    if !scope.is_empty() {
        let all = all_appearances(store);
        if let Some(v) = dict_of(all.get(&scoped_key(page, scope))) {
            return dumps_sorted(v);
        }
    }
    dumps_sorted(&list_appearance(store, page))
}

/// `hasOwnListAppearance`.
pub fn has_own_list_appearance(store: &dyn Store, page: &str, scope: &str) -> bool {
    if scope.is_empty() {
        return false;
    }
    let all = all_appearances(store);
    dict_of(all.get(&scoped_key(page, scope))).is_some()
}

/// `setListAppearanceFor`.
pub fn set_list_appearance_for_json(store: &dyn Store, page: &str, scope: &str, json_text: &str) {
    let Some(values) = json_object(json_text) else {
        return;
    };
    if scope.is_empty() {
        set_list_appearance(store, page, values);
        return;
    }
    let mut saved = all_appearances(store);
    let key = scoped_key(page, scope);
    if !values.is_empty() {
        saved.insert(key, Value::Object(values));
    } else {
        saved.shift_remove(&key);
    }
    store_appearances(store, saved);
}

/// `applyListAppearanceToAll`.
pub fn apply_list_appearance_to_all_json(store: &dyn Store, page: &str, json_text: &str) {
    let Some(values) = json_object(json_text) else {
        return;
    };
    let prefix = scoped_key(page, "");
    let mut saved: Map<String, Value> = all_appearances(store)
        .into_iter()
        .filter(|(k, _)| !k.starts_with(&prefix))
        .collect();
    if !values.is_empty() {
        saved.insert(page.to_string(), Value::Object(values));
    } else {
        saved.shift_remove(page);
    }
    store_appearances(store, saved);
}

#[cfg(test)]
mod tests;
