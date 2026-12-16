// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceMapOptions`: the Device Mapping Editor's options for QML (`import Gremlin.Backend`;
//! DialogDeviceMappingEditor, DeviceMapOptionsWindow, RigOptionsPanel, OptionDeviceMapLibrary).
//! Moved from `gremlin/ui/device_map_options.py`; the rules are [`crate::device_map::options`],
//! over Python's `Configuration` through the backend ([`Settings`], one owner of
//! `configuration.json`). Every QML-facing name is kept: the properties `favourites`,
//! `favouritesShown`, `values`, `groups`, `entries`, `paneGroup`, `styles`; the signals
//! `changed`, `panelsChanged`, `favouritesChanged`, `favouritesShownChanged`; the slots.
//!
//! What Python shared between the windows: `signal.configChanged` (forwarded by
//! `gremlin_ui.options_config_changed()`) reaches every live model's `_on_config` at once, in
//! the order they were made; the panels / favourites notice of one model reaches every model
//! at once (`device_map_live.cpp`). A model whose own slot sent `configChanged` takes it at
//! the end of that slot (its state can't be entered twice), before the slot returns.
//!
//! A raise of the settings (RUST-H8-SLOT-RAISE): logged as `<slot> raised: <Class>: <text>`;
//! the slot returns its default.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("gremlin_ui_device_map.h");

        /// Lists a model (an id above 0) for direct delivery (`device_map_live.cpp`).
        #[cxx_name = "gremlin_ui_options_register"]
        fn options_register(model: &DeviceMapOptions, id: u64);
        /// `kind` 0: `_on_config`, 1: `panelsChanged`, 2: `favouritesChanged` on the listed
        /// models in the order they were made, now, stopping before `stop`: 1 when it
        /// stopped there, 0 when every model had it, -1 when this is not the models' thread.
        #[cxx_name = "gremlin_ui_options_deliver"]
        fn options_deliver(kind: i32, stop: u64) -> i32;
        /// The same to the models made after `id`, now.
        #[cxx_name = "gremlin_ui_options_deliver_after"]
        fn options_deliver_after(kind: i32, id: u64);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QList_QVariant, favourites, READ = get_favourites, NOTIFY = favourites_changed)]
        #[qproperty(i32, favourites_shown, READ = get_favourites_shown, NOTIFY = favourites_shown_changed)]
        #[qproperty(QMap_QString_QVariant, values, READ = get_values, NOTIFY = changed)]
        #[qproperty(QList_QVariant, groups, READ = get_groups, CONSTANT)]
        #[qproperty(QList_QVariant, entries, READ = get_entries, CONSTANT)]
        #[qproperty(QString, pane_group, READ = get_pane_group, WRITE = set_pane_group, NOTIFY = changed)]
        #[qproperty(QList_QVariant, styles, READ = get_styles, NOTIFY = changed)]
        type DeviceMapOptions = super::DeviceMapOptionsRust;

        #[qsignal]
        fn changed(self: Pin<&mut DeviceMapOptions>);
        #[qsignal]
        fn panels_changed(self: Pin<&mut DeviceMapOptions>);
        #[qsignal]
        fn favourites_changed(self: Pin<&mut DeviceMapOptions>);
        #[qsignal]
        fn favourites_shown_changed(self: Pin<&mut DeviceMapOptions>);

        fn get_favourites(self: &DeviceMapOptions) -> QList_QVariant;
        fn get_favourites_shown(self: &DeviceMapOptions) -> i32;
        fn get_values(self: &DeviceMapOptions) -> QMap_QString_QVariant;
        fn get_groups(self: &DeviceMapOptions) -> QList_QVariant;
        fn get_entries(self: &DeviceMapOptions) -> QList_QVariant;
        fn get_pane_group(self: &DeviceMapOptions) -> QString;
        fn set_pane_group(self: Pin<&mut DeviceMapOptions>, group: QString);
        fn get_styles(self: &DeviceMapOptions) -> QList_QVariant;

        /// `_on_config`: `changed`, and `favouritesShownChanged` when the count moved.
        #[qinvokable]
        #[cxx_name = "_on_config"]
        fn on_config(self: Pin<&mut DeviceMapOptions>);
        #[qinvokable]
        fn toggle_favourite(self: Pin<&mut DeviceMapOptions>, cmd: &QString);
        #[qinvokable]
        fn remove_favourite(self: Pin<&mut DeviceMapOptions>, cmd: &QString);
        #[qinvokable]
        fn save_style(
            self: Pin<&mut DeviceMapOptions>,
            name: &QString,
            kind: &QString,
            fields_json: &QString,
        ) -> bool;
        #[qinvokable]
        fn delete_style(self: Pin<&mut DeviceMapOptions>, name: &QString, kind: &QString) -> bool;
        #[qinvokable]
        fn rename_style(
            self: Pin<&mut DeviceMapOptions>,
            name: &QString,
            kind: &QString,
            new_name: &QString,
        ) -> bool;
        #[qinvokable]
        fn side_panel_state(self: &DeviceMapOptions, panel_id: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_side_panel_state(
            self: Pin<&mut DeviceMapOptions>,
            panel_id: &QString,
            state: &QMap_QString_QVariant,
        );
        /// The device the window was last on: `{name, guid}`, both empty when none (07 S2).
        #[qinvokable]
        fn last_device(self: &DeviceMapOptions) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_last_device(self: Pin<&mut DeviceMapOptions>, name: &QString, guid: &QString);
        #[qinvokable]
        fn props_split(self: &DeviceMapOptions) -> f64;
        #[qinvokable]
        fn set_props_split(self: Pin<&mut DeviceMapOptions>, share: f64);
        #[qinvokable]
        fn print_area_shown(self: &DeviceMapOptions) -> bool;
        #[qinvokable]
        fn set_print_area_shown(self: Pin<&mut DeviceMapOptions>, shown: bool);
        #[qinvokable]
        fn props_shown(self: &DeviceMapOptions) -> bool;
        #[qinvokable]
        fn set_props_shown(self: Pin<&mut DeviceMapOptions>, shown: bool);
        #[qinvokable]
        fn options_groups_width(self: &DeviceMapOptions) -> i32;
        #[qinvokable]
        fn set_options_groups_width(self: Pin<&mut DeviceMapOptions>, width: f64);
        #[qinvokable]
        fn reset_panels(self: Pin<&mut DeviceMapOptions>);
        #[qinvokable]
        fn set(self: Pin<&mut DeviceMapOptions>, key: &QString, new_value: &QVariant);
    }

    impl cxx_qt::Threading for DeviceMapOptions {}
    impl cxx_qt::Initialize for DeviceMapOptions {}
}

use std::cell::Cell;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QVariant};
use serde_json::Value as Json;

use crate::device_map::options::{self as opts, Raise, Settings};
use crate::qjson::{self, VariantMap};

/// What the options read and write (Python's `Configuration`), the settings' own titles,
/// and Python's `signal.configChanged.emit()`.
pub trait OptionsHost: Send + Sync {
    fn settings(&self) -> &dyn Settings;
    /// `settings_layout.group_title(key)`.
    fn group_title(&self, key: &str) -> String;
    /// `settings_layout.entry_title(name)`.
    fn entry_title(&self, name: &str) -> String;
    /// `signal.configChanged.emit()`.
    fn config_changed(&self);
}

static HOST: Mutex<Option<Arc<dyn OptionsHost>>> = Mutex::new(None);

/// Sets what the models work through (`gremlin_ui.set_device_map_backend`).
pub fn set_host(host: Arc<dyn OptionsHost>) {
    *HOST.lock().unwrap_or_else(|e| e.into_inner()) = Some(host);
}

/// Whether the program has installed the host (the Rust program's start wiring does; a model
/// without one answers nothing and says so in the log).
pub fn is_installed() -> bool {
    host().is_some()
}

/// The host, cloned out so no lock is held across a call.
pub(crate) fn host() -> Option<Arc<dyn OptionsHost>> {
    HOST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Logs a raise as the slot's traceback line (RUST-H8-SLOT-RAISE).
fn log_raise(slot: &str, raise: &Raise) {
    let (class, text) = match raise {
        Raise::Key(k) => ("KeyError", gremlin_core::py_repr::str_repr(k)),
        Raise::Gremlin(t) => ("GremlinError", gremlin_core::py_repr::str_repr(t)),
    };
    log::error!("{slot} raised: {class}: {text}");
}

/// Runs a rule over the settings for model `id` (busy meanwhile: a `configChanged` Python
/// sends during the call reaches the other models at once and this one after it); None (and
/// the raise logged) when it raised or no host.
fn with<T>(id: u64, slot: &str, f: impl FnOnce(&dyn OptionsHost) -> Result<T, Raise>) -> Option<T> {
    let Some(host) = host() else {
        // A missing host is a start-up wiring fault: say so, never answer for it.
        log::error!("{slot}: no options host is installed");
        return None;
    };
    let busy = BusyGuard::enter(id);
    let out = f(host.as_ref());
    drop(busy);
    match out {
        Ok(v) => Some(v),
        Err(raise) => {
            log_raise(slot, &raise);
            None
        }
    }
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

thread_local! {
    /// The model whose slot is running on this thread (0: none).
    static BUSY: Cell<u64> = const { Cell::new(0) };
    /// How many `configChanged` reached the busy model while it ran: at the end of its step
    /// it and the models made after it take each, in order.
    static PENDING_CONFIG: Cell<u32> = const { Cell::new(0) };
}

/// Handles to the models that exist, by id (for a notice from another thread).
static LIVE: Mutex<Vec<(u64, cxx_qt::CxxQtThread<qobject::DeviceMapOptions>)>> =
    Mutex::new(Vec::new());

/// Rust state behind `DeviceMapOptions`.
pub struct DeviceMapOptionsRust {
    /// `_shown`: the favourites count last told.
    shown: i64,
    id: u64,
}

impl Default for DeviceMapOptionsRust {
    fn default() -> Self {
        Self {
            shown: 5,
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }
}

impl cxx_qt::Initialize for qobject::DeviceMapOptions {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = self.id;
        qobject::options_register(self.as_ref().get_ref(), id);
        LIVE.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, self.qt_thread()));
        with(id, "DeviceMapOptions", |h| opts::register(h.settings()));
        let shown = shown_now(id);
        self.as_mut().rust_mut().get_mut().shown = shown;
        self.finish();
    }
}

fn shown_now(id: u64) -> i64 {
    let Some(h) = host() else {
        return 5;
    };
    let _busy = BusyGuard::enter(id);
    opts::favourites_shown(h.settings())
}

/// How many `configChanged` reached the busy model during its step.
fn take_pending() -> u32 {
    PENDING_CONFIG.with(|p| p.replace(0))
}

/// Marks a model busy for the length of a slot (restored after).
struct BusyGuard(u64);

impl BusyGuard {
    fn enter(id: u64) -> Self {
        Self(BUSY.with(|b| b.replace(id)))
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.with(|b| b.set(self.0));
    }
}

/// Sends `kind` (0 config, 1 panels, 2 favourites) to every live model in the order they were
/// made, at once on the Qt thread, as Python's connected slots ran; queued from another
/// thread. A model in the middle of its own step (`BUSY`) and every model made after it take
/// it at the end of that step, in the same order.
fn deliver(kind: i32) {
    let busy = BUSY.with(Cell::get);
    match qobject::options_deliver(kind, busy) {
        1 => {
            PENDING_CONFIG.with(|p| p.set(p.get() + 1));
            return;
        }
        0 => return,
        _ => {}
    }
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|(_, handle)| {
        handle
            .queue(move |m| match kind {
                0 => m.on_config(),
                1 => m.panels_changed(),
                _ => m.favourites_changed(),
            })
            .is_ok()
    });
}

/// Python's `signal.configChanged`: every live model runs `_on_config`.
pub fn config_changed() {
    deliver(0);
}

impl qobject::DeviceMapOptions {
    /// Python `signal.configChanged.emit()` from a slot of this model: the others take it
    /// at once, this one at the end of the call.
    fn emit_config(self: Pin<&mut Self>) {
        if let Some(h) = host() {
            let _busy = BusyGuard::enter(self.id);
            h.config_changed();
        }
        self.finish();
    }

    /// The end of a step: each `configChanged` that came while it ran is taken now by this
    /// model and the models made after it, in order.
    fn finish(mut self: Pin<&mut Self>) {
        for _ in 0..take_pending() {
            let id = self.id;
            self.as_mut().on_config();
            qobject::options_deliver_after(0, id);
        }
    }

    /// `_notifier().<signal>.emit()` from this model's slot: every model in the order they
    /// were made, this one in its place.
    fn tell(self: Pin<&mut Self>, kind: i32) {
        let id = self.id;
        if qobject::options_deliver(kind, id) < 0 {
            return;
        }
        if kind == 1 {
            self.panels_changed();
        } else {
            self.favourites_changed();
        }
        qobject::options_deliver_after(kind, id);
    }

    /// `_notifier().changed.emit()`.
    fn tell_panels(self: Pin<&mut Self>) {
        self.tell(1);
    }

    /// `_notifier().favouritesChanged.emit()`.
    fn tell_favourites(self: Pin<&mut Self>) {
        self.tell(2);
    }

    fn get_favourites(&self) -> QList<QVariant> {
        let ids =
            with(self.id, "favourites", |h| opts::favourites(h.settings())).unwrap_or_default();
        let list: Vec<Json> = ids.into_iter().map(Json::String).collect();
        qjson::list_of(&list)
    }

    fn get_favourites_shown(&self) -> i32 {
        i32::try_from(shown_now(self.id)).unwrap_or(5)
    }

    fn get_values(&self) -> VariantMap {
        let Some(h) = host() else {
            return VariantMap::default();
        };
        let mut map = VariantMap::default();
        for (key, value) in opts::values(h.settings()) {
            map.insert(QString::from(key.as_str()), qjson::variant_of(&value));
        }
        map
    }

    fn get_groups(&self) -> QList<QVariant> {
        let Some(h) = host() else {
            return QList::default();
        };
        qjson::list_of(&opts::groups(&|key| h.group_title(key)))
    }

    fn get_entries(&self) -> QList<QVariant> {
        let Some(h) = host() else {
            return QList::default();
        };
        qjson::list_of(&opts::entries(&|name| h.entry_title(name)))
    }

    fn get_pane_group(&self) -> QString {
        let group =
            with(self.id, "paneGroup", |h| opts::pane_group(h.settings())).unwrap_or_default();
        QString::from(group.as_str())
    }

    fn set_pane_group(self: Pin<&mut Self>, group: QString) {
        let group = group.to_string();
        if with(self.id, "paneGroup", |h| {
            opts::set_pane_group(h.settings(), &group)
        })
        .unwrap_or(false)
        {
            self.changed();
        }
    }

    fn get_styles(&self) -> QList<QVariant> {
        qjson::list_of(&with(self.id, "styles", |h| opts::styles(h.settings())).unwrap_or_default())
    }

    fn on_config(mut self: Pin<&mut Self>) {
        self.as_mut().changed();
        let shown = shown_now(self.id);
        if shown != self.shown {
            self.as_mut().rust_mut().get_mut().shown = shown;
            self.favourites_shown_changed();
        }
    }

    fn toggle_favourite(self: Pin<&mut Self>, cmd: &QString) {
        let cmd = cmd.to_string();
        if with(self.id, "toggleFavourite", |h| {
            opts::toggle_favourite(h.settings(), &cmd)
        })
        .unwrap_or(false)
        {
            self.tell_favourites();
        }
    }

    fn remove_favourite(self: Pin<&mut Self>, cmd: &QString) {
        let cmd = cmd.to_string();
        if with(self.id, "removeFavourite", |h| {
            opts::remove_favourite(h.settings(), &cmd)
        })
        .unwrap_or(false)
        {
            self.tell_favourites();
        }
    }

    fn save_style(
        self: Pin<&mut Self>,
        name: &QString,
        kind: &QString,
        fields_json: &QString,
    ) -> bool {
        // json.loads: NaN, Infinity and big integers read as Python reads them.
        let Ok(fields) = gremlin_core::pyjson::parse(&fields_json.to_string()) else {
            return false;
        };
        let (name, kind) = (name.to_string(), kind.to_string());
        let ok = with(self.id, "saveStyle", |h| {
            opts::save_style(h.settings(), &name, &kind, &fields)
        })
        .unwrap_or(false);
        if ok {
            self.emit_config();
        }
        ok
    }

    fn delete_style(self: Pin<&mut Self>, name: &QString, kind: &QString) -> bool {
        let (name, kind) = (name.to_string(), kind.to_string());
        let ok = with(self.id, "deleteStyle", |h| {
            opts::delete_style(h.settings(), &name, &kind)
        })
        .unwrap_or(false);
        if ok {
            self.emit_config();
        }
        ok
    }

    fn rename_style(
        self: Pin<&mut Self>,
        name: &QString,
        kind: &QString,
        new_name: &QString,
    ) -> bool {
        let (name, kind, new_name) = (name.to_string(), kind.to_string(), new_name.to_string());
        let ok = with(self.id, "renameStyle", |h| {
            opts::rename_style(h.settings(), &name, &kind, &new_name)
        })
        .unwrap_or(false);
        if ok {
            self.emit_config();
        }
        ok
    }

    fn side_panel_state(&self, panel_id: &QString) -> VariantMap {
        let id = panel_id.to_string();
        with(self.id, "sidePanelState", |h| {
            opts::side_panel_state(h.settings(), &id)
        })
        .map(|m| qjson::map_of(&m))
        .unwrap_or_default()
    }

    fn set_side_panel_state(self: Pin<&mut Self>, panel_id: &QString, state: &VariantMap) {
        let id = panel_id.to_string();
        let state = Json::Object(qjson::json_map(state));
        if with(self.id, "setSidePanelState", |h| {
            opts::set_side_panel_state(h.settings(), &id, &state)
        })
        .unwrap_or(false)
        {
            self.tell_panels();
        }
    }

    fn last_device(&self) -> VariantMap {
        let (name, guid) =
            with(self.id, "lastDevice", |h| opts::last_device(h.settings())).unwrap_or_default();
        let mut map = VariantMap::default();
        map.insert(
            QString::from("name"),
            qjson::variant_of(&Json::String(name)),
        );
        map.insert(
            QString::from("guid"),
            qjson::variant_of(&Json::String(guid)),
        );
        map
    }

    fn set_last_device(self: Pin<&mut Self>, name: &QString, guid: &QString) {
        let (name, guid) = (name.to_string(), guid.to_string());
        let _ = with(self.id, "setLastDevice", |h| {
            opts::set_last_device(h.settings(), &name, &guid)
        });
    }

    fn props_split(&self) -> f64 {
        with(self.id, "propsSplit", |h| opts::props_split(h.settings())).unwrap_or(0.0)
    }

    fn set_props_split(self: Pin<&mut Self>, share: f64) {
        let share = serde_json::Number::from_f64(share).map_or(Json::Null, Json::Number);
        if with(self.id, "setPropsSplit", |h| {
            opts::set_props_split(h.settings(), &share)
        })
        .unwrap_or(false)
        {
            self.tell_panels();
        }
    }

    fn print_area_shown(&self) -> bool {
        with(self.id, "printAreaShown", |h| {
            opts::print_area_shown(h.settings())
        })
        .unwrap_or(false)
    }

    fn set_print_area_shown(self: Pin<&mut Self>, shown: bool) {
        if with(self.id, "setPrintAreaShown", |h| {
            opts::set_print_area_shown(h.settings(), &Json::Bool(shown))
        })
        .unwrap_or(false)
        {
            self.tell_panels();
        }
    }

    fn props_shown(&self) -> bool {
        with(self.id, "propsShown", |h| opts::props_shown(h.settings())).unwrap_or(false)
    }

    fn set_props_shown(self: Pin<&mut Self>, shown: bool) {
        if with(self.id, "setPropsShown", |h| {
            opts::set_props_shown(h.settings(), &Json::Bool(shown))
        })
        .unwrap_or(false)
        {
            self.tell_panels();
        }
    }

    fn options_groups_width(&self) -> i32 {
        let width = with(self.id, "optionsGroupsWidth", |h| {
            opts::options_groups_width(h.settings())
        })
        .unwrap_or(0);
        i32::try_from(width).unwrap_or(i32::MAX)
    }

    fn set_options_groups_width(self: Pin<&mut Self>, width: f64) {
        let width = serde_json::Number::from_f64(width).map_or(Json::Null, Json::Number);
        if with(self.id, "setOptionsGroupsWidth", |h| {
            opts::set_options_groups_width(h.settings(), &width)
        })
        .unwrap_or(false)
        {
            self.tell_panels();
        }
    }

    fn reset_panels(self: Pin<&mut Self>) {
        if with(self.id, "resetPanels", |h| opts::reset_panels(h.settings())).is_some() {
            self.tell_panels();
        }
    }

    fn set(self: Pin<&mut Self>, key: &QString, new_value: &QVariant) {
        let key = key.to_string();
        let value = qjson::json_of(new_value);
        if with(self.id, "set", |h| {
            opts::set_slot(h.settings(), &key, &value)
        })
        .unwrap_or(false)
        {
            self.emit_config();
        }
    }
}
