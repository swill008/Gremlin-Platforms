// SPDX-License-Identifier: GPL-3.0-only

//! `ResetDevicesModel`: the Reset Devices window's rows, ticks and results (02, D-02-RESET-
//! DEVICES), made by QML (`ResetDevicesModel {}` in `DialogResetDevices.qml`, `import
//! Gremlin.Backend`). Moved from `gremlin/ui/device_reset_model.py`; the rules are in
//! [`crate::reset_devices`]. While the window is open the rows follow plug and unplug:
//! Python's `device_change_event`, forwarded by `gremlin_ui.reset_devices_changed()`, makes
//! every model that follows (loaded and not detached) list the devices again. The reset
//! itself runs on a `gremlin_core::threads` worker (it waits a bounded time: 60 s for
//! Windows, 10 s a device) and its results come back to the Qt thread.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, generation, READ, NOTIFY = changed)]
        #[qproperty(i32, row_count, READ, NOTIFY = changed)]
        #[qproperty(QString, warning_text, READ, CONSTANT)]
        #[qproperty(QString, permission_text, READ, CONSTANT)]
        #[qproperty(QStringList, game_lines, READ, NOTIFY = changed)]
        #[qproperty(i32, ticked_count, READ, NOTIFY = changed)]
        #[qproperty(i32, plugged_count, READ, NOTIFY = changed)]
        #[qproperty(QString, summary, READ, NOTIFY = changed)]
        #[qproperty(bool, running, READ, NOTIFY = changed)]
        #[qproperty(bool, done, READ, NOTIFY = changed)]
        type ResetDevicesModel = super::ResetDevicesModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut ResetDevicesModel>);

        /// The window opened: `context` is `HidHideModel.resetContext()` (`hiddenIds`,
        /// `games`, `names`).
        #[qinvokable]
        fn load(self: Pin<&mut ResetDevicesModel>, context: &QVariant);

        /// The window closed: stop following device changes.
        #[qinvokable]
        fn detach(self: Pin<&mut ResetDevicesModel>);

        /// Row `index` as a map: usbId, name, windowsName, vidPid, hidden, inProfile, ticked,
        /// note, result, resultKind (empty when there is no such row).
        #[qinvokable]
        fn row_at(self: &ResetDevicesModel, index: i32) -> QVariant;

        #[qinvokable]
        fn set_ticked(self: Pin<&mut ResetDevicesModel>, index: i32, on: bool);

        /// Resets the ticked devices on a worker; the window stays live.
        #[qinvokable]
        fn start_reset(self: Pin<&mut ResetDevicesModel>);
    }

    impl cxx_qt::Threading for ResetDevicesModel {}
    impl cxx_qt::Initialize for ResetDevicesModel {}
}

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QStringList, QVariant};

use crate::reset_devices::{self, Outcome, ResetWindow};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `ResetDevicesModel`.
pub struct ResetDevicesModelRust {
    st: ResetWindow,
    generation: i32,
    row_count: i32,
    warning_text: QString,
    permission_text: QString,
    game_lines: QStringList,
    ticked_count: i32,
    plugged_count: i32,
    summary: QString,
    running: bool,
    done: bool,
}

impl Default for ResetDevicesModelRust {
    fn default() -> Self {
        Self {
            st: ResetWindow::new(),
            generation: 0,
            row_count: 0,
            warning_text: QString::from(reset_devices::WARNING),
            permission_text: QString::from(reset_devices::PERMISSION),
            game_lines: QStringList::default(),
            ticked_count: 0,
            plugged_count: 0,
            summary: QString::from("0 of 0 plugged-in devices ticked"),
            running: false,
            done: false,
        }
    }
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::ResetDevicesModel>>> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::ResetDevicesModel {
    fn initialize(self: Pin<&mut Self>) {
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push(self.qt_thread());
    }
}

/// The strings in a list variant (a `QStringList` or a list of variants); other items read
/// as nothing.
fn strings_of(variant: &QVariant) -> Vec<String> {
    if let Some(list) = variant.value::<QStringList>() {
        return list.iter().map(|s| s.to_string()).collect();
    }
    if let Some(list) = variant.value::<QList<QVariant>>() {
        return list
            .iter()
            .filter_map(|v| v.value::<QString>().map(|s| s.to_string()))
            .collect();
    }
    Vec::new()
}

/// The listed programs' paths: strings or `{path: ...}` maps (`running_listed_games`).
fn games_of(variant: &QVariant) -> Vec<String> {
    let Some(list) = variant.value::<QList<QVariant>>() else {
        return strings_of(variant);
    };
    list.iter()
        .filter_map(|v| {
            if let Some(s) = v.value::<QString>() {
                return Some(s.to_string());
            }
            let map = v.value::<VariantMap>()?;
            Some(
                map.get(&QString::from("path"))
                    .and_then(|p| p.value::<QString>())
                    .map(|s| s.to_string())
                    .unwrap_or_default(),
            )
        })
        .collect()
}

fn names_of(variant: &QVariant) -> HashMap<String, String> {
    let Some(map) = variant.value::<VariantMap>() else {
        return HashMap::new();
    };
    map.iter()
        .filter_map(|(k, v)| Some((k.to_string(), v.value::<QString>()?.to_string())))
        .collect()
}

impl qobject::ResetDevicesModel {
    /// Copies the window state to the properties and emits `changed` once.
    fn sync(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            let st = &rust.st;
            let (generation, rows) = (st.generation(), st.rows().len() as i32);
            let lines: QStringList = st
                .game_lines()
                .iter()
                .map(|l| QString::from(l.as_str()))
                .collect();
            let (ticked, plugged) = (st.ticked_count(), st.plugged_count());
            let summary = QString::from(st.summary().as_str());
            let (running, done) = (st.running(), st.done());
            rust.generation = generation;
            rust.row_count = rows;
            rust.game_lines = lines;
            rust.ticked_count = ticked;
            rust.plugged_count = plugged;
            rust.summary = summary;
            rust.running = running;
            rust.done = done;
        }
        self.changed();
    }

    fn load(mut self: Pin<&mut Self>, context: &QVariant) {
        let Some(backend) = reset_devices::backend() else {
            return;
        };
        let map = context.value::<VariantMap>();
        let get = |key: &str| map.as_ref().and_then(|m| m.get(&QString::from(key)));
        let hidden = get("hiddenIds").map(|v| strings_of(&v)).unwrap_or_default();
        let games = get("games").map(|v| games_of(&v)).unwrap_or_default();
        let names = get("names").map(|v| names_of(&v)).unwrap_or_default();
        self.as_mut()
            .rust_mut()
            .st
            .load(backend.as_ref(), hidden, &games, names);
        self.sync();
    }

    fn detach(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().st.detach();
    }

    fn row_at(&self, index: i32) -> QVariant {
        let mut map = VariantMap::default();
        if let Some(row) = self.st.row(index) {
            let text = |s: &str| QVariant::from(&QString::from(s));
            let flag = |b: bool| QVariant::from(&b);
            let mut put = |key: &str, value: QVariant| map.insert(QString::from(key), value);
            put("usbId", text(&row.usb_id));
            put("name", text(&row.name));
            put("windowsName", text(&row.windows_name));
            put("vidPid", text(&row.vid_pid));
            put("hidden", flag(row.hidden));
            put("inProfile", flag(row.in_profile));
            put("ticked", flag(row.ticked));
            put("note", text(row.note));
            put("result", text(&row.result));
            put("resultKind", text(&row.result_kind));
        }
        QVariant::from(&map)
    }

    fn set_ticked(mut self: Pin<&mut Self>, index: i32, on: bool) {
        let before = self.st.generation();
        self.as_mut().rust_mut().st.set_ticked(index, on);
        if self.st.generation() != before {
            self.sync();
        }
    }

    fn start_reset(mut self: Pin<&mut Self>) {
        let Some(backend) = reset_devices::backend() else {
            return;
        };
        let Some(chosen) = self.as_mut().rust_mut().st.start_reset() else {
            return;
        };
        self.as_mut().sync();
        let handle = self.qt_thread();
        let spare = chosen.clone();
        let started = gremlin_core::threads::start(
            "Reset Devices",
            move || {
                let results = reset_devices::run_reset(backend.as_ref(), &chosen);
                // The window may have closed and the model gone: nothing to tell then.
                let _ = handle.queue(move |model| model.finish(&results));
            },
            None,
        );
        if let Err(e) = started {
            log::error!("Reset Devices: worker not started: {e}");
            let results = reset_devices::failed(&spare, &e.to_string());
            self.finish(&results);
        }
    }

    fn finish(mut self: Pin<&mut Self>, results: &[Outcome]) {
        self.as_mut().rust_mut().st.take_results(results);
        self.sync();
    }

    /// A device came or went.
    fn device_changed(mut self: Pin<&mut Self>) {
        if !self.st.following() {
            return;
        }
        let Some(backend) = reset_devices::backend() else {
            return;
        };
        self.as_mut().rust_mut().st.device_change(backend.as_ref());
        self.sync();
    }
}

/// Tells every live model that follows the devices that they may have changed (called by
/// Python's `device_change_event`; any thread).
pub fn devices_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        handle
            .queue(|model| {
                model.device_changed();
            })
            .is_ok()
    });
}
