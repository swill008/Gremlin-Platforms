// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's Rust backend (J3 PACK-SENS pieces B and D; 05 S155-S160; Python
//! `gremlin.ui.rust_install._SensitivityBackend`): what [`SensitivityBackend::call`] answers
//! for one window model's `handle`.
//!
//! This file holds the backend struct, the per-model record, the dispatch of the calls and
//! the small ones (`running`, `item_present`, `pane_holds`, `pane_block`, `trace`,
//! `editor_new`, `editor_drop`, `data_state`); `read.rs` reads an axis back from the open
//! profile; `button.rs` is the Precision button (`make_button`, `button_name`,
//! `button_test`, and the Condition built for it). Held to `testdata/expected.json`,
//! written by `test/golden_files/make_sensitivity_backend_expected.py` from today's Python.
//!
//! Three ports keep the backend free of Qt and of the program: [`SensitivityPage`] (what
//! the Device Bindings page's model answers: one ask per Python `layout_call`),
//! [`SensitivityWorld`] (the open profile through `LayoutWorld`, plus the stick and key
//! names, the input state, the log and the Window trace) and [`DetachedEditors`] /
//! [`EditorViews`] (the window's private Response Curve data and the Qt object that edits it).
//!
//! Extension points for the other pieces (see the contract, `claude/plans/
//! rust-port-sensitivity-backend.md`): piece C adds `mod write;` and the match arms of
//! `save_write` / `remove_write` in [`SensitivityRust::dispatch`]; piece E wraps this
//! backend in its own [`SensitivityBackend`] that answers `created`, `set_layout`,
//! `connect_feed`, `cached_live`, `timer` and `trace_opened`'s model side, and hands every
//! other name on.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use crate::action_editor_host::{Handle, PyError};
use crate::action_editors::curve::{Curve, Kind};
use crate::backends::hardware_layout::PendingEdit;
use crate::binding_pages::control_layout::parent_key;
use crate::sensitivity_backend::SensitivityBackend;

mod button;
mod read;
#[cfg(test)]
mod tests;
mod write;

pub use button::Button;

/// `_SENS_COLORS`: the curve colour of each slot.
const COLORS: [(&str, &str); 2] = [("normal", "#3e65ff"), ("precision", "#ff7f0e")];
/// `_SENS_PANE_OPEN`.
const PANE_OPEN: &str = "Close the action editor on this axis first.";

/// One input of the page (`_page_item`): what `itemInfo` and `orderedItems` answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageItem {
    pub kind: InputType,
    pub id: i64,
    pub choice_label: String,
}

impl PageItem {
    /// `_page_item(info)` over the page's JSON (`kind`, `id`, `choiceLabel`).
    pub fn from_json(info: &Value) -> Result<PageItem, PyError> {
        let kind = info
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| py_error("KeyError", "'kind'"))?;
        let kind = InputType::from_name(kind)
            .map_err(|_| py_error("GremlinError", "Invalid type in lookup"))?;
        let id = info
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| py_error("KeyError", "'id'"))?;
        let label = info
            .get("choiceLabel")
            .and_then(Value::as_str)
            .ok_or_else(|| py_error("KeyError", "'choiceLabel'"))?;
        Ok(PageItem {
            kind,
            id,
            choice_label: label.to_owned(),
        })
    }

    /// The page's key of this input (`parent_key`).
    pub fn key(&self) -> String {
        parent_key(self.kind, self.id)
    }
}

/// What the page held when a write began (Python `rec.held`): while the page runs its one
/// Undo step its slots cannot be asked, so what the edit reads of it is read first.
#[derive(Clone, Debug)]
pub struct Held {
    pub guid: String,
    pub mode: String,
    pub items: BTreeMap<String, PageItem>,
}

/// What the backend asks the Device Bindings page's model: one function per Python
/// `layout_call(layout, name, *args)`. The program's implementation (piece E) calls the
/// page model's invokables; the model is main-thread only, as the backend is.
pub trait SensitivityPage: Send + Sync {
    /// `itemInfo(key)`: the item's JSON text, "" for none.
    fn item_info(&self, key: &str) -> String;
    /// `deviceUuid()`: the page's device guid as text.
    fn device_uuid(&self) -> String;
    /// `layoutState()`: JSON text with the page's `mode`.
    fn layout_state(&self) -> String;
    /// `orderedItems()`: JSON text, a list of items.
    fn ordered_items(&self) -> String;
    /// `canDelete(key)`: false while an action pane is open on it.
    fn can_delete(&self, key: &str) -> bool;
    /// `paneDirty()`: the open pane has unsaved changes.
    fn pane_dirty(&self) -> bool;
    /// `endPane()`: closes the (clean) open pane.
    fn end_pane(&self);
    /// `applyEdit(key, label)`: one Undo step running the pending edit; false when refused.
    fn apply_edit(&self, key: &str, label: &str) -> bool;
    /// The page's `deviceName` property.
    fn device_name(&self) -> String;
    /// `backend.pending_edit = edit` on the page's own backend (None clears it): what
    /// `applyEdit` then runs as one Undo step.
    fn set_pending_edit(&self, edit: Option<PendingEdit>);
}

/// What the backend asks of the program (the open profile through [`LayoutWorld`], and
/// what Python read from `device_aliases`, `keyboard`, `inputs`, `logging` and `trace`).
pub trait SensitivityWorld: LayoutWorld {
    /// `device_aliases.shown_name(guid)`: the stick's shown name (alias, twin name or the
    /// name the profile stored), None when it has none.
    fn shown_name(&self, device: &str) -> Option<String>;
    /// `key_from_code(scan, extended).name`: "" for a key the program does not know.
    fn key_name(&self, scan: i64, extended: bool) -> String;
    /// `inputs.button_pressed(guid, id)`, or `button_switched_on` when `switched`.
    fn button_state(&self, device: &str, input_id: i64, switched: bool) -> bool;
    /// `inputs.key_pressed(key)`, or `key_switched_on` when `switched`.
    fn key_state(&self, scan: i64, extended: bool, switched: bool) -> bool;
    /// `logging.getLogger("system").info(text)`.
    fn log_info(&self, text: &str);
    /// `trace.window("Sensitivity", text)` when the Window trace is on (else nothing).
    fn window_trace(&self, text: &str);
}

/// The window's private Response Curve data, one record per detached editor (the part of
/// `RustEditorBackend` the Sensitivity window uses; [`RustEditorBackend`]
/// implements it).
///
/// [`RustEditorBackend`]: crate::action_editor_backend::RustEditorBackend
pub trait DetachedEditors: Send + Sync {
    /// `ResponseCurveModel.detached(data, ...)`: a detached editor over private data; its
    /// handle. `id` is the data's id.
    fn open(&self, id: String, curve: Curve, deadzone: [f64; 4]) -> Handle;
    /// The data now (what the editor wrote back).
    fn data(&self, handle: Handle) -> Option<(Curve, [f64; 4])>;
    /// The editor is gone.
    fn close(&self, handle: Handle);
}

impl DetachedEditors for crate::action_editor_backend::RustEditorBackend {
    fn open(&self, id: String, curve: Curve, deadzone: [f64; 4]) -> Handle {
        self.open_detached(id, curve, deadzone)
    }

    fn data(&self, handle: Handle) -> Option<(Curve, [f64; 4])> {
        self.detached_data(handle)
    }

    fn close(&self, handle: Handle) {
        self.close_editor(handle);
    }
}

/// The Qt object of a detached editor (`action_editor_models::new_editor`), made by the
/// window model's world (piece E).
pub trait EditorViews: Send + Sync {
    /// The editor object over `handle` with its curve colour set and `setShowUnchanged(true)`;
    /// its address (0: none made).
    fn open(&self, handle: Handle, color: &str) -> usize;
    /// `editor.dispose()` and `deleteLater()`.
    fn dispose(&self, handle: Handle);
}

/// One window model's state (Python `_SensitivityRecord`).
#[derive(Default)]
pub(crate) struct Record {
    pub(crate) page: Option<Arc<dyn SensitivityPage>>,
    pub(crate) views: Option<Arc<dyn EditorViews>>,
    pub(crate) held: Option<Held>,
    /// The axis last read (for the live feed).
    pub(crate) device: Option<String>,
    pub(crate) axis_id: i64,
    /// The precision buttons made or read, by ident.
    pub(crate) buttons: BTreeMap<String, Button>,
    /// The detached editor of each slot (normal, precision).
    pub(crate) editors: [Option<Handle>; 2],
    /// The data ids seen, by the window's curve id (a copy of the same curve keeps its id).
    pub(crate) ids: HashMap<Option<String>, String>,
}

/// The slot's place: "normal" 0, "precision" 1.
pub(crate) fn slot_index(name: &str) -> Result<usize, PyError> {
    COLORS
        .iter()
        .position(|(slot, _)| *slot == name)
        .ok_or_else(|| py_error("KeyError", format!("'{name}'")))
}

pub(crate) fn py_error(class: &str, text: impl Into<String>) -> PyError {
    PyError {
        class: class.to_owned(),
        text: text.into(),
    }
}

fn arg_str(args: &[Value], at: usize) -> Result<&str, PyError> {
    args.get(at)
        .and_then(Value::as_str)
        .ok_or_else(|| py_error("TypeError", format!("argument {at} must be text")))
}

fn arg_keys(args: &[Value], at: usize) -> Result<Vec<String>, PyError> {
    args.get(at)
        .and_then(Value::as_array)
        .ok_or_else(|| py_error("TypeError", format!("argument {at} must be a list")))?
        .iter()
        .map(|k| {
            k.as_str()
                .map(str::to_owned)
                .ok_or_else(|| py_error("TypeError", "a key must be text"))
        })
        .collect()
}

/// The Sensitivity window's backend.
pub struct SensitivityRust {
    pub(crate) world: Arc<dyn SensitivityWorld>,
    pub(crate) editors: Arc<dyn DetachedEditors>,
    records: Mutex<HashMap<u64, Record>>,
}

impl SensitivityRust {
    pub fn new(world: Arc<dyn SensitivityWorld>, editors: Arc<dyn DetachedEditors>) -> Self {
        Self {
            world,
            editors,
            records: Mutex::new(HashMap::new()),
        }
    }

    /// The page the window sits beside (`set_layout`); None: no page.
    pub fn set_page(&self, handle: u64, page: Option<Arc<dyn SensitivityPage>>) {
        self.record(handle, |rec| rec.page = page);
    }

    /// The Qt side of the detached editors.
    pub fn set_views(&self, handle: u64, views: Option<Arc<dyn EditorViews>>) {
        self.record(handle, |rec| rec.views = views);
    }

    /// The model is gone: its record with it (and its editors' data).
    pub fn forget(&self, handle: u64) {
        let gone = lock(&self.records).remove(&handle);
        for editor in gone.iter().flat_map(|rec| rec.editors).flatten() {
            self.editors.close(editor);
        }
    }

    /// The axis last read: its device guid and axis number.
    pub fn axis_of(&self, handle: u64) -> (Option<String>, i64) {
        self.record(handle, |rec| (rec.device.clone(), rec.axis_id))
    }

    /// Piece C: what the page held for the length of a write (`rec.held`).
    pub fn set_held(&self, handle: u64, held: Option<Held>) {
        self.record(handle, |rec| rec.held = held);
    }

    /// Runs `f` on the record of `handle`, made at the first call (Python's `call`).
    pub(crate) fn record<T>(&self, handle: u64, f: impl FnOnce(&mut Record) -> T) -> T {
        f(lock(&self.records).entry(handle).or_default())
    }

    /// The page (None: none set).
    pub(crate) fn page(&self, handle: u64) -> Option<Arc<dyn SensitivityPage>> {
        self.record(handle, |rec| rec.page.clone())
    }

    /// `_item(rec, key)`: the page's input of that key, None when the page lacks it (or
    /// there is no page).
    pub(crate) fn item(&self, handle: u64, key: &str) -> Result<Option<PageItem>, PyError> {
        let (page, held) = self.record(handle, |rec| (rec.page.clone(), rec.held.clone()));
        if page.is_none() {
            return Ok(None);
        }
        if let Some(held) = held {
            return Ok(held.items.get(key).cloned());
        }
        let Some(page) = page else {
            return Ok(None);
        };
        let text = page.item_info(key);
        if text.is_empty() {
            return Ok(None);
        }
        let info: Value =
            serde_json::from_str(&text).map_err(|e| py_error("JSONDecodeError", e.to_string()))?;
        PageItem::from_json(&info).map(Some)
    }

    /// `_device_guid(rec)`.
    pub(crate) fn device_guid(&self, handle: u64) -> String {
        let (page, held) = self.record(handle, |rec| (rec.page.clone(), rec.held.clone()));
        if let Some(held) = held {
            return held.guid;
        }
        page.map(|p| p.device_uuid()).unwrap_or_default()
    }

    /// `_mode(rec)`: the page's mode, "Default" with no page.
    pub(crate) fn mode(&self, handle: u64) -> String {
        let (page, held) = self.record(handle, |rec| (rec.page.clone(), rec.held.clone()));
        let Some(page) = page else {
            return "Default".to_owned();
        };
        if let Some(held) = held {
            return held.mode;
        }
        serde_json::from_str::<Value>(&page.layout_state())
            .ok()
            .and_then(|state| state.get("mode").and_then(Value::as_str).map(str::to_owned))
            .filter(|mode| !mode.is_empty())
            .unwrap_or_else(|| "Default".to_owned())
    }

    /// The page's inputs, in the page's order (`orderedItems`).
    pub(crate) fn ordered_items(&self, handle: u64) -> Result<Vec<PageItem>, PyError> {
        let Some(page) = self.page(handle) else {
            return Ok(Vec::new());
        };
        let items: Value = serde_json::from_str(&page.ordered_items())
            .map_err(|e| py_error("JSONDecodeError", e.to_string()))?;
        items
            .as_array()
            .map(|list| list.iter().map(PageItem::from_json).collect())
            .unwrap_or_else(|| Ok(Vec::new()))
    }

    /// `rec.buttons[ident]`.
    pub(crate) fn button(&self, handle: u64, ident: &str) -> Option<Button> {
        self.record(handle, |rec| rec.buttons.get(ident).cloned())
    }

    /// `f` over the open profile (None: there is none).
    pub(crate) fn with_profile<T>(&self, f: impl FnOnce(&ProfileModel) -> T) -> Option<T> {
        let mut f = Some(f);
        let mut out = None;
        self.world.with(&mut |model| {
            if let (Some(model), Some(f)) = (model, f.take()) {
                out = Some(f(model));
            }
        });
        out
    }

    /// The profile's input for a page key at the page's device and mode (`_real` without
    /// creating).
    pub(crate) fn input_key(&self, handle: u64, key: &str) -> Result<Option<InputKey>, PyError> {
        let has_profile = self.with_profile(|_| ()).is_some();
        let item = self.item(handle, key)?;
        let Some(item) = item.filter(|_| has_profile) else {
            return Ok(None);
        };
        let guid = self.device_guid(handle);
        let mode = self.mode(handle);
        Ok(Some(InputKey::new(&guid, item.kind, item.id, &mode)))
    }

    // ---- the dispatch ------------------------------------------------------------------

    fn dispatch(&self, handle: u64, name: &str, args: &[Value]) -> Result<Value, PyError> {
        match name {
            "running" => Ok(json!(self.world.editing_locked())),
            "item_present" => Ok(json!(self.item(handle, arg_str(args, 0)?)?.is_some())),
            "pane_holds" => Ok(json!(self.pane_holds(handle, &arg_keys(args, 0)?))),
            "pane_block" => Ok(self.pane_block(handle, &arg_keys(args, 0)?)),
            "trace" => {
                for line in args.first().and_then(Value::as_array).into_iter().flatten() {
                    self.world.window_trace(&python_str(line));
                }
                Ok(Value::Null)
            }
            "trace_opened" => {
                let title = arg_str(args, 0)?;
                let device = self
                    .page(handle)
                    .map(|p| p.device_name())
                    .unwrap_or_default();
                let item = title.rsplit(" \u{b7} ").next().unwrap_or(title);
                self.world.window_trace(&format!("opened: {device} {item}"));
                Ok(Value::Null)
            }
            "read" => self.read(handle, arg_str(args, 0)?),
            "axes" => self.axes(handle),
            "data_state" => self.data_state(handle, arg_str(args, 0)?),
            "editor_new" => self.editor_new(
                handle,
                arg_str(args, 0)?,
                args.get(1)
                    .ok_or_else(|| py_error("TypeError", "missing curve"))?,
            ),
            "editor_drop" => {
                self.editor_drop(handle, slot_index(arg_str(args, 0)?)?);
                Ok(Value::Null)
            }
            "make_button" => self.make_button(
                handle,
                args.first()
                    .ok_or_else(|| py_error("TypeError", "missing spec"))?,
            ),
            "button_name" => Ok(json!(self.button_name(handle, arg_str(args, 0)?))),
            "button_test" => Ok(json!(self.button_test(
                handle,
                arg_str(args, 0)?,
                arg_str(args, 1)?
            ))),
            "save_write" => {
                let keys = arg_keys(args, 0)?;
                let state = args
                    .get(1)
                    .ok_or_else(|| py_error("TypeError", "missing state"))?;
                self.with_write_env(handle, |env| write::save_write(env, &keys, state))
                    .map(|done| json!(done))
            }
            "remove_write" => {
                let label = args.get(1).and_then(Value::as_str);
                self.with_write_env(handle, |env| {
                    write::remove_write(env, arg_str(args, 0)?, label)
                })
                .map(|done| json!(done))
            }
            // Piece E wraps this backend for "created", "set_layout", "connect_feed",
            // "cached_live" and "timer".
            other => Err(py_error(
                "AttributeError",
                format!("'_SensitivityBackend' object has no attribute 'c_{other}'"),
            )),
        }
    }

    /// `f` over the write's environment: the open profile, the page as the write asks it, the
    /// window's private Advanced curves and the buttons it made.
    fn with_write_env<T>(
        &self,
        handle: u64,
        f: impl FnOnce(&write::WriteEnv) -> Result<T, PyError>,
    ) -> Result<T, PyError> {
        let page = PageForWrite(self.page(handle));
        let world: Arc<dyn LayoutWorld> = self.world.clone();
        let data = |slot: &str| {
            let editor = self.record(handle, |rec| rec.editors[slot_index(slot).ok()?])?;
            self.editors.data(editor)
        };
        let button = |ident: &str| {
            self.button(handle, ident)
                .and_then(|_| write::ButtonInput::of_ident(ident))
        };
        f(&write::WriteEnv {
            world,
            page: &page,
            data: &data,
            button: &button,
        })
    }

    // ---- the open pane ---------------------------------------------------------------

    /// `c_pane_holds`: a refused write's pane is still open with changes.
    fn pane_holds(&self, handle: u64, keys: &[String]) -> bool {
        let Some(page) = self.page(handle) else {
            return false;
        };
        keys.iter()
            .any(|key| !page.can_delete(key) && page.pane_dirty())
    }

    /// `c_pane_block`: an open action pane on a written axis is closed when it has no
    /// changes, else the write waits (the window says so until the pane closes).
    fn pane_block(&self, handle: u64, keys: &[String]) -> Value {
        if let Some(page) = self.page(handle) {
            for key in keys {
                if !page.can_delete(key) {
                    if page.pane_dirty() {
                        self.world
                            .log_info(&format!("Sensitivity: not written: {PANE_OPEN}"));
                        return json!({"blocked": true, "held": [key]});
                    }
                    page.end_pane();
                }
            }
        }
        json!({"blocked": false, "held": []})
    }

    // ---- Advanced curves and their editors ---------------------------------------------

    /// `c_editor_new`: the private copy and its editor.
    fn editor_new(&self, handle: u64, slot: &str, adv: &Value) -> Result<Value, PyError> {
        let at = slot_index(slot)?;
        if self.record(handle, |rec| rec.editors[at]).is_some() {
            self.editor_drop(handle, at);
        }
        let (curve, deadzone) = read::curve_of_adv(adv)?;
        let key = adv.get("id").and_then(Value::as_str).map(str::to_owned);
        let id = self.record(handle, |rec| {
            rec.ids
                .entry(key)
                .or_insert_with(gremlin_core::profile_model::random_uuid)
                .clone()
        });
        let editor = self.editors.open(id, curve, deadzone);
        let views = self.record(handle, |rec| {
            rec.editors[at] = Some(editor);
            rec.views.clone()
        });
        let address = views.map_or(0, |views| views.open(editor, COLORS[at].1));
        Ok(json!({"address": address, "handle": editor}))
    }

    /// `c_editor_drop`.
    fn editor_drop(&self, handle: u64, at: usize) {
        let (editor, views) =
            self.record(handle, |rec| (rec.editors[at].take(), rec.views.clone()));
        if let Some(editor) = editor {
            if let Some(views) = views {
                views.dispose(editor);
            }
            self.editors.close(editor);
        }
    }

    /// `c_data_state`: the slot's private data, or null.
    fn data_state(&self, handle: u64, slot: &str) -> Result<Value, PyError> {
        let at = slot_index(slot)?;
        let editor = self.record(handle, |rec| rec.editors[at]);
        Ok(editor
            .and_then(|editor| self.editors.data(editor))
            .map_or(Value::Null, |(curve, deadzone)| {
                read::adv_of_curve(&curve, &deadzone)
            }))
    }
}

/// Python `str(value)` of a trace line: text as is, anything else as JSON shows it.
fn python_str(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}

/// The curve classes' names as the window's JSON holds them (`_sens_adv`).
pub(crate) fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::PiecewiseLinear => "PiecewiseLinear",
        Kind::CubicSpline => "CubicSpline",
        Kind::CubicBezierSpline => "CubicBezierSpline",
    }
}

/// The page as a write asks it ([`write::WritePage`]) over the page the window sits beside;
/// with no page every ask answers nothing, as Python's `_layout(rec) is None` did.
struct PageForWrite(Option<Arc<dyn SensitivityPage>>);

impl write::WritePage for PageForWrite {
    fn item_info(&self, key: &str) -> Option<PageItem> {
        let text = self.0.as_ref()?.item_info(key);
        if text.is_empty() {
            return None;
        }
        PageItem::from_json(&serde_json::from_str(&text).ok()?).ok()
    }

    fn device_uuid(&self) -> String {
        self.0.as_ref().map(|p| p.device_uuid()).unwrap_or_default()
    }

    fn mode(&self) -> String {
        let state = self.0.as_ref().map(|p| p.layout_state());
        state
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .and_then(|v| v.get("mode").and_then(Value::as_str).map(str::to_owned))
            .filter(|mode| !mode.is_empty())
            .unwrap_or_else(|| "Default".to_owned())
    }

    fn ordered_items(&self) -> Vec<PageItem> {
        let Some(page) = &self.0 else {
            return Vec::new();
        };
        serde_json::from_str::<Value>(&page.ordered_items())
            .ok()
            .and_then(|v| {
                v.as_array().map(|l| {
                    l.iter()
                        .filter_map(|i| PageItem::from_json(i).ok())
                        .collect()
                })
            })
            .unwrap_or_default()
    }

    fn set_pending_edit(&self, edit: Option<PendingEdit>) {
        if let Some(page) = &self.0 {
            page.set_pending_edit(edit);
        }
    }

    fn apply_edit(&self, key: &str, label: &str) -> Result<bool, PyError> {
        Ok(self.0.as_ref().is_some_and(|p| p.apply_edit(key, label)))
    }
}

impl SensitivityBackend for SensitivityRust {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, PyError> {
        self.dispatch(handle, name, &args)
    }
}
