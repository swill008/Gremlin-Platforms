// SPDX-License-Identifier: GPL-3.0-only

//! `DriversModel`: Tools > Drivers (06 S185-S188), made by QML (`DriversModel {}` in
//! `WindowDrivers.qml`, `StatusPage.qml` and `Main.qml`, `import Gremlin.Backend`). The rules are in [`crate::drivers_window`]. Every QML-facing
//! name is kept. The vJoyConfig reads run on a `gremlin_core::threads` worker and come back to
//! the Qt thread; while a run is going a clock timer queues a poll of the results file every
//! 500 ms (the bounded wait is the 30-minute give-up in the rules).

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
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QList_QVariant, rows, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, presets, READ, NOTIFY = changed)]
        #[qproperty(QString, vjoy_preset, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, vjoy_devices, READ, NOTIFY = changed)]
        #[qproperty(QString, add_preview, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, vjoy_lost, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, vjoy_axes, READ, CONSTANT)]
        #[qproperty(QList_QVariant, vjoy_current, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, vjoy_in_use, READ, NOTIFY = changed)]
        #[qproperty(bool, run_active, READ, WRITE = set_run_active, NOTIFY = changed)]
        #[qproperty(bool, vjoy_edited, READ, NOTIFY = changed)]
        #[qproperty(QString, vjoy_warning, READ, NOTIFY = changed)]
        #[qproperty(bool, busy, READ, NOTIFY = changed)]
        #[qproperty(QString, progress, READ, NOTIFY = changed)]
        #[qproperty(QList_QVariant, results, READ, NOTIFY = changed)]
        #[qproperty(bool, restart_needed, READ, NOTIFY = changed)]
        #[qproperty(bool, pending_hid_hide, READ, NOTIFY = changed)]
        #[qproperty(QString, pending_version, READ, NOTIFY = changed)]
        type DriversModel = super::DriversModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut DriversModel>);

        /// A run ended; the results are in `results`.
        #[qsignal]
        fn finished(self: Pin<&mut DriversModel>);

        /// `refreshInUse()` has read the busy ids again.
        #[qsignal]
        fn in_use_read(self: Pin<&mut DriversModel>);

        /// The property's setter: Gremlin-Platforms' own Run is going (or not).
        fn set_run_active(self: Pin<&mut DriversModel>, on: bool);

        #[qinvokable]
        fn reload(self: Pin<&mut DriversModel>);

        /// Reads the busy ids again off the main thread (after Run stops); `inUseRead`
        /// follows.
        #[qinvokable]
        fn refresh_in_use(self: Pin<&mut DriversModel>);

        #[qinvokable]
        fn set_preset(self: Pin<&mut DriversModel>, name: &QString);

        #[qinvokable]
        fn set_device_count(self: Pin<&mut DriversModel>, n: i32);

        #[qinvokable]
        fn add_device(self: Pin<&mut DriversModel>);

        #[qinvokable]
        fn remove_device(self: Pin<&mut DriversModel>, index: i32);

        /// `axes` is a list of axis names; unknown names are dropped.
        #[qinvokable]
        fn set_device(
            self: Pin<&mut DriversModel>,
            index: i32,
            axes: &QList_QVariant,
            buttons: i32,
            hats: i32,
        );

        #[qinvokable]
        fn set_axis(self: Pin<&mut DriversModel>, index: i32, name: &QString, on: bool);

        /// "3 axes (X, Y, S1), 8 buttons, 0 hats".
        #[qinvokable]
        fn device_summary(
            self: &DriversModel,
            axes: &QList_QVariant,
            buttons: i32,
            hats: i32,
        ) -> QString;

        #[qinvokable]
        fn set_selected(self: Pin<&mut DriversModel>, key: &QString, on: bool);

        /// The prompt before Apply (06 S187).
        #[qinvokable]
        fn describe(self: &DriversModel) -> QString;

        /// The information box before a vJoy update; "" when Apply doesn't update vJoy.
        #[qinvokable]
        fn update_info(self: &DriversModel) -> QString;

        /// The "The vJoy update lost a device" box's text; "" when nothing was lost.
        #[qinvokable]
        fn lost_text(self: &DriversModel) -> QString;

        #[qinvokable]
        fn repair_now(self: Pin<&mut DriversModel>) -> bool;

        #[qinvokable]
        fn repair_later(self: Pin<&mut DriversModel>);

        #[qinvokable]
        fn repair_device(self: Pin<&mut DriversModel>, vjoy_id: i32) -> bool;

        #[qinvokable]
        fn alike_warning(self: &DriversModel) -> QString;

        #[qinvokable]
        fn in_use_warning(self: &DriversModel) -> QString;

        #[qinvokable]
        fn changes_vjoy(self: &DriversModel) -> bool;

        /// The line under the device list: rows first..first+count-1 are in view.
        #[qinvokable]
        fn showing_text(self: &DriversModel, first: i32, count: i32) -> QString;

        #[qinvokable]
        fn apply(self: Pin<&mut DriversModel>) -> bool;

        /// Step 2 of the HidHide update (06 S186): install from pending.json.
        #[qinvokable]
        fn finish_hid_hide(self: Pin<&mut DriversModel>) -> bool;

        #[qinvokable]
        fn later_hid_hide(self: &DriversModel);

        #[qinvokable]
        fn restart_now(self: &DriversModel);
    }

    impl cxx_qt::Threading for DriversModel {}
    impl cxx_qt::Initialize for DriversModel {}
}

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_helper::drivers::VJoyDevice;

use crate::drivers_window::{self as win, DriversWindow};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `DriversModel`: the rules' state and the values QML reads.
pub struct DriversModelRust {
    st: DriversWindow,
    rows: QList<QVariant>,
    presets: QList<QVariant>,
    vjoy_preset: QString,
    vjoy_devices: QList<QVariant>,
    add_preview: QString,
    vjoy_lost: QList<QVariant>,
    vjoy_axes: QList<QVariant>,
    vjoy_current: QList<QVariant>,
    vjoy_in_use: QList<QVariant>,
    run_active: bool,
    vjoy_edited: bool,
    vjoy_warning: QString,
    busy: bool,
    progress: QString,
    results: QList<QVariant>,
    restart_needed: bool,
    pending_hid_hide: bool,
    pending_version: QString,
}

impl Default for DriversModelRust {
    fn default() -> Self {
        let st = DriversWindow::default();
        let axes: Vec<QVariant> = DriversWindow::axis_names()
            .into_iter()
            .map(|(name, label)| map_of([("name", text(name)), ("label", text(label))]))
            .collect();
        Self {
            presets: list_of(st.presets().iter().map(|p| text(p))),
            vjoy_preset: QString::from(st.preset()),
            add_preview: QString::from(st.add_preview().as_str()),
            vjoy_axes: list_of(axes),
            st,
            rows: QList::default(),
            vjoy_devices: QList::default(),
            vjoy_lost: QList::default(),
            vjoy_current: QList::default(),
            vjoy_in_use: QList::default(),
            run_active: false,
            vjoy_edited: false,
            vjoy_warning: QString::default(),
            busy: false,
            progress: QString::default(),
            results: QList::default(),
            restart_needed: false,
            pending_hid_hide: false,
            pending_version: QString::default(),
        }
    }
}

fn text(value: &str) -> QVariant {
    QVariant::from(&QString::from(value))
}

fn int(value: i64) -> QVariant {
    QVariant::from(&(value as i32))
}

fn flag(value: bool) -> QVariant {
    QVariant::from(&value)
}

fn list_of(items: impl IntoIterator<Item = QVariant>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(item);
    }
    list
}

fn strings(items: &[String]) -> QVariant {
    QVariant::from(&list_of(items.iter().map(|s| text(s))))
}

fn map_of<const N: usize>(pairs: [(&str, QVariant); N]) -> QVariant {
    let mut map = VariantMap::default();
    for (key, value) in pairs {
        map.insert(QString::from(key), value);
    }
    QVariant::from(&map)
}

/// `{id, axes, buttons, hats}`.
fn device_map(d: &VJoyDevice) -> Vec<(&'static str, QVariant)> {
    vec![
        ("id", int(d.id)),
        ("axes", strings(&d.axes)),
        ("buttons", int(d.buttons)),
        ("hats", int(d.hats)),
    ]
}

fn map_from(pairs: Vec<(&str, QVariant)>) -> QVariant {
    let mut map = VariantMap::default();
    for (key, value) in pairs {
        map.insert(QString::from(key), value);
    }
    QVariant::from(&map)
}

/// The axis names in a list variant (non-text items read as nothing).
fn names_of(list: &QList<QVariant>) -> Vec<String> {
    list.iter()
        .map(|v| {
            v.value::<QString>()
                .map(|s| s.to_string())
                .unwrap_or_default()
        })
        .collect()
}

impl cxx_qt::Initialize for qobject::DriversModel {
    fn initialize(self: Pin<&mut Self>) {
        // Made without a backend (nothing installed yet), it stays empty until reload().
        self.reload();
    }
}

impl qobject::DriversModel {
    /// Copies the window state to the properties and emits `changed` once.
    fn sync(mut self: Pin<&mut Self>) {
        {
            let mut rust = self.as_mut().rust_mut();
            let rust = &mut *rust;
            let st = &rust.st;
            rust.rows = list_of(st.rows().into_iter().map(|r| {
                map_of([
                    ("key", text(&r.status.key)),
                    ("name", text(&r.status.name)),
                    ("installed", text(&r.status.installed)),
                    ("bundled", text(&r.status.bundled)),
                    ("state", text(r.status.state)),
                    ("label", text(&r.label)),
                    ("selected", flag(r.selected)),
                    ("selectable", flag(r.selectable)),
                ])
            }));
            rust.vjoy_preset = QString::from(st.preset());
            rust.vjoy_devices = list_of(st.device_rows().into_iter().map(|r| {
                let mut pairs = device_map(&r.device);
                pairs.push(("inUse", flag(r.in_use)));
                pairs.push(("locked", strings(&r.locked)));
                map_from(pairs)
            }));
            rust.add_preview = QString::from(st.add_preview().as_str());
            rust.vjoy_lost = list_of(st.lost_rows().into_iter().map(|r| {
                let mut pairs = device_map(&r.device);
                pairs.push(("summary", text(&r.summary)));
                map_from(pairs)
            }));
            rust.vjoy_current = list_of(st.current().iter().map(|d| map_from(device_map(d))));
            rust.vjoy_in_use = list_of(st.in_use().into_iter().map(int));
            rust.run_active = st.run_active();
            rust.vjoy_edited = st.edited_now();
            rust.vjoy_warning = QString::from(st.warning());
            rust.busy = st.busy();
            rust.progress = QString::from(st.progress());
            rust.results = list_of(st.results().iter().map(|r| {
                map_of([
                    ("driver", text(&r.driver)),
                    ("state", text(&r.state)),
                    ("message", text(&r.message)),
                ])
            }));
            rust.restart_needed = st.restart_needed();
            rust.pending_hid_hide = st.pending_hidhide();
            rust.pending_version = QString::from(st.pending_version().as_str());
        }
        self.changed();
    }

    /// Syncs, then does what the last step asked for.
    fn settle(mut self: Pin<&mut Self>) {
        let fx = self.as_mut().rust_mut().st.take_effects();
        self.as_mut().sync();
        if fx.read_vjoy {
            self.as_mut().start_vjoy_read();
        }
        if fx.read_busy {
            self.as_mut().start_busy_read();
        }
        if fx.poll {
            self.as_mut().schedule_poll();
        }
        if fx.in_use_read {
            self.as_mut().in_use_read();
        }
        if fx.finished {
            self.as_mut().finished();
        }
    }

    /// vJoyConfig's layout and busy ids, read on a worker.
    fn start_vjoy_read(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else {
            return;
        };
        if win::inline_reads() {
            let result = win::read_layout(be.as_ref());
            self.as_mut().vjoy_read(result);
            return;
        }
        let handle = self.qt_thread();
        let started = gremlin_core::threads::start(
            "vJoy layout read",
            move || {
                let result = win::read_layout(be.as_ref());
                let _ = handle.queue(move |model| model.vjoy_read(result));
            },
            None,
        );
        if let Err(e) = started {
            log::error!("vJoy layout read: worker not started: {e}");
            self.as_mut().vjoy_read(None);
        }
    }

    fn vjoy_read(mut self: Pin<&mut Self>, result: Option<(Vec<VJoyDevice>, Vec<i64>)>) {
        let Some(be) = win::backend() else {
            return;
        };
        self.as_mut().rust_mut().st.got_current(be.as_ref(), result);
        self.settle();
    }

    fn start_busy_read(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else {
            return;
        };
        if win::inline_reads() {
            let busy = win::read_busy_refresh(be.as_ref());
            self.as_mut().busy_read(busy);
            return;
        }
        let handle = self.qt_thread();
        let started = gremlin_core::threads::start(
            "vJoy busy read",
            move || {
                let busy = win::read_busy_refresh(be.as_ref());
                let _ = handle.queue(move |model| model.busy_read(busy));
            },
            None,
        );
        if let Err(e) = started {
            log::error!("vJoy busy read: worker not started: {e}");
            self.as_mut().busy_read(Vec::new());
        }
    }

    fn busy_read(mut self: Pin<&mut Self>, busy: Vec<i64>) {
        self.as_mut().rust_mut().st.got_in_use(busy);
        self.settle();
    }

    /// Queues the next look at the results file after `POLL_MS`.
    fn schedule_poll(self: Pin<&mut Self>) {
        let handle = self.qt_thread();
        SystemClock.call_after(
            "Drivers poll",
            win::poll_interval(),
            Box::new(move || {
                // The window may have closed and the model gone: the poll ends then.
                let _ = handle.queue(|model| model.poll());
            }),
        );
    }

    fn poll(mut self: Pin<&mut Self>) {
        let Some(be) = win::backend() else {
            return;
        };
        self.as_mut().rust_mut().st.poll(be.as_ref());
        let again = self.st.polling();
        self.as_mut().settle();
        if again {
            self.schedule_poll();
        }
    }

    fn reload(mut self: Pin<&mut Self>) {
        if let Some(be) = win::backend() {
            self.as_mut().rust_mut().st.reload(be.as_ref());
        }
        self.settle();
    }

    fn refresh_in_use(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().st.refresh_in_use();
        self.settle();
    }

    fn set_run_active(mut self: Pin<&mut Self>, on: bool) {
        if self.as_mut().rust_mut().st.set_run_active(on) {
            self.settle();
        }
    }

    fn set_preset(mut self: Pin<&mut Self>, name: &QString) {
        self.as_mut().rust_mut().st.set_preset(&name.to_string());
        self.settle();
    }

    fn set_device_count(mut self: Pin<&mut Self>, n: i32) {
        self.as_mut().rust_mut().st.set_device_count(i64::from(n));
        self.settle();
    }

    fn add_device(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().st.add_device();
        self.settle();
    }

    fn remove_device(mut self: Pin<&mut Self>, index: i32) {
        self.as_mut().rust_mut().st.remove_device(i64::from(index));
        self.settle();
    }

    fn set_device(
        mut self: Pin<&mut Self>,
        index: i32,
        axes: &QList<QVariant>,
        buttons: i32,
        hats: i32,
    ) {
        self.as_mut().rust_mut().st.set_device(
            i64::from(index),
            &names_of(axes),
            i64::from(buttons),
            i64::from(hats),
        );
        self.settle();
    }

    fn set_axis(mut self: Pin<&mut Self>, index: i32, name: &QString, on: bool) {
        self.as_mut()
            .rust_mut()
            .st
            .set_axis(i64::from(index), &name.to_string(), on);
        // Always: a refused clear makes the view re-read the checkbox.
        self.settle();
    }

    fn device_summary(&self, axes: &QList<QVariant>, buttons: i32, hats: i32) -> QString {
        QString::from(
            DriversWindow::device_summary(&names_of(axes), i64::from(buttons), i64::from(hats))
                .as_str(),
        )
    }

    fn set_selected(mut self: Pin<&mut Self>, key: &QString, on: bool) {
        self.as_mut()
            .rust_mut()
            .st
            .set_selected(&key.to_string(), on);
        self.settle();
    }

    fn describe(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(self.st.describe(be.as_ref()).as_str())
        })
    }

    fn update_info(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(self.st.update_info(be.as_ref()).as_str())
        })
    }

    fn lost_text(&self) -> QString {
        QString::from(self.st.lost_text().as_str())
    }

    fn repair_now(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let started = self.as_mut().rust_mut().st.repair_now(be.as_ref());
        self.settle();
        started
    }

    fn repair_later(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().st.repair_later();
    }

    fn repair_device(mut self: Pin<&mut Self>, vjoy_id: i32) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let started = self
            .as_mut()
            .rust_mut()
            .st
            .repair_device(be.as_ref(), i64::from(vjoy_id));
        self.settle();
        started
    }

    fn alike_warning(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(self.st.alike_warning(be.as_ref()).as_str())
        })
    }

    fn in_use_warning(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(self.st.in_use_warning(be.as_ref()).as_str())
        })
    }

    fn changes_vjoy(&self) -> bool {
        win::backend().is_some_and(|be| self.st.changes_vjoy(be.as_ref()))
    }

    fn showing_text(&self, first: i32, count: i32) -> QString {
        QString::from(
            self.st
                .showing_text(i64::from(first), i64::from(count))
                .as_str(),
        )
    }

    fn apply(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let started = self.as_mut().rust_mut().st.apply(be.as_ref());
        self.settle();
        started
    }

    fn finish_hid_hide(mut self: Pin<&mut Self>) -> bool {
        let Some(be) = win::backend() else {
            return false;
        };
        let started = self.as_mut().rust_mut().st.finish_hidhide(be.as_ref());
        self.settle();
        started
    }

    fn later_hid_hide(&self) {
        self.st.later_hidhide();
    }

    fn restart_now(&self) {
        if let Some(be) = win::backend() {
            win::restart_now(be.as_ref());
        }
    }
}
