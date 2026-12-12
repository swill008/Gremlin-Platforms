// SPDX-License-Identifier: GPL-3.0-only

//! `HidHideModel`: Tools > Device Setup > HidHide (02), made by QML (`HidHideModel {}` in
//! `DialogHardwareHide.qml`, `import Gremlin.Backend`). Moved from `gremlin/ui/hidhide.py`; the
//! rules are in [`crate::hidhide_window`]. Every QML-facing name is kept. The properties that
//! Python read live (the saved setup, the layout, the tester path) are read through their getters
//! each time, as before. Python's `device_change_event` (forwarded by
//! `gremlin_ui.hidhide_devices_changed()`) reloads every model; the Input Tester's result
//! watcher (`gremlin_ui.hidhide_result_changed()`) makes the models that watch it read the
//! result again. While the page is shown a clock timer queues the path checks every 5 s.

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
        #[qproperty(bool, installed, READ = get_installed, NOTIFY = changed)]
        #[qproperty(bool, in_use, READ = get_in_use, NOTIFY = changed)]
        #[qproperty(QString, driver_version, READ = get_driver_version, NOTIFY = changed)]
        #[qproperty(i32, window_width, READ = get_window_width, CONSTANT)]
        #[qproperty(i32, window_height, READ = get_window_height, CONSTANT)]
        #[qproperty(i32, split_ratio, READ = get_split_ratio, CONSTANT)]
        #[qproperty(bool, cloak_on, READ = get_cloak_on, NOTIFY = changed)]
        #[qproperty(bool, inverse_on, READ = get_inverse_on, NOTIFY = changed)]
        #[qproperty(bool, gaming_only, READ = get_gaming_only, NOTIFY = changed)]
        #[qproperty(i32, generation, READ = get_generation, NOTIFY = changed)]
        #[qproperty(QString, last_error, READ = get_last_error, NOTIFY = changed)]
        #[qproperty(i32, device_count, READ = get_device_count, NOTIFY = changed)]
        #[qproperty(i32, game_count, READ = get_game_count, NOTIFY = changed)]
        #[qproperty(bool, gremlin_control, READ = get_gremlin_control, NOTIFY = changed)]
        #[qproperty(bool, start_on, READ = get_start_on, NOTIFY = changed)]
        #[qproperty(QString, last_tester_result, READ = get_last_tester_result, NOTIFY = changed)]
        #[qproperty(bool, last_tester_failed, READ = get_last_tester_failed, NOTIFY = changed)]
        #[qproperty(QList_QVariant, game_path_problems, READ = get_game_path_problems, NOTIFY = changed)]
        #[qproperty(QString, tester_path_problem, READ = get_tester_path_problem, NOTIFY = changed)]
        #[qproperty(QList_QVariant, stale_game_warnings, READ = get_stale_game_warnings, NOTIFY = changed)]
        #[qproperty(QString, stale_tester_warning, READ = get_stale_tester_warning, NOTIFY = changed)]
        #[qproperty(bool, reset_available, READ = get_reset_available, NOTIFY = changed)]
        #[qproperty(QString, tester_path, READ = get_tester_path, NOTIFY = changed)]
        #[qproperty(bool, tester_on_list, READ = get_tester_on_list, NOTIFY = changed)]
        #[qproperty(QString, tester_message, READ = get_tester_message, NOTIFY = changed)]
        type HidHideModel = super::HidHideModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut HidHideModel>);

        fn get_installed(self: &HidHideModel) -> bool;
        fn get_in_use(self: &HidHideModel) -> bool;
        fn get_driver_version(self: &HidHideModel) -> QString;
        fn get_window_width(self: &HidHideModel) -> i32;
        fn get_window_height(self: &HidHideModel) -> i32;
        fn get_split_ratio(self: &HidHideModel) -> i32;
        fn get_cloak_on(self: &HidHideModel) -> bool;
        fn get_inverse_on(self: &HidHideModel) -> bool;
        fn get_gaming_only(self: &HidHideModel) -> bool;
        fn get_generation(self: &HidHideModel) -> i32;
        fn get_last_error(self: &HidHideModel) -> QString;
        fn get_device_count(self: &HidHideModel) -> i32;
        fn get_game_count(self: &HidHideModel) -> i32;
        fn get_gremlin_control(self: &HidHideModel) -> bool;
        fn get_start_on(self: &HidHideModel) -> bool;
        fn get_last_tester_result(self: &HidHideModel) -> QString;
        fn get_last_tester_failed(self: &HidHideModel) -> bool;
        fn get_game_path_problems(self: &HidHideModel) -> QList_QVariant;
        fn get_tester_path_problem(self: &HidHideModel) -> QString;
        fn get_stale_game_warnings(self: &HidHideModel) -> QList_QVariant;
        fn get_stale_tester_warning(self: &HidHideModel) -> QString;
        fn get_reset_available(self: &HidHideModel) -> bool;
        fn get_tester_path(self: &HidHideModel) -> QString;
        fn get_tester_on_list(self: &HidHideModel) -> bool;
        fn get_tester_message(self: &HidHideModel) -> QString;

        #[qinvokable]
        fn reload(self: Pin<&mut HidHideModel>);

        #[qinvokable]
        fn refresh(self: Pin<&mut HidHideModel>);

        #[qinvokable]
        fn save_window_size(self: &HidHideModel, width: i32, height: i32);

        #[qinvokable]
        fn save_split_ratio(self: &HidHideModel, ratio: i32);

        #[qinvokable]
        fn set_inverse(self: Pin<&mut HidHideModel>, on: bool) -> bool;

        #[qinvokable]
        fn set_gaming_only(self: Pin<&mut HidHideModel>, on: bool);

        #[qinvokable]
        fn device_at(self: &HidHideModel, index: i32) -> QVariant;

        #[qinvokable]
        fn game_at(self: &HidHideModel, index: i32) -> QVariant;

        #[qinvokable]
        fn set_gremlin_control(self: Pin<&mut HidHideModel>, on: bool) -> bool;

        #[qinvokable]
        fn set_start_on(self: Pin<&mut HidHideModel>, on: bool) -> bool;

        #[qinvokable]
        fn set_cloak(self: Pin<&mut HidHideModel>, on: bool) -> bool;

        #[qinvokable]
        fn set_device_hidden(
            self: Pin<&mut HidHideModel>,
            instance_id: &QString,
            hidden: bool,
        ) -> bool;

        #[qinvokable]
        fn add_game(self: Pin<&mut HidHideModel>, name: &QString, path: &QString) -> bool;

        #[qinvokable]
        fn remove_game(self: Pin<&mut HidHideModel>, path: &QString) -> bool;

        #[qinvokable]
        fn set_device_photo(
            self: Pin<&mut HidHideModel>,
            instance_id: &QString,
            path: &QString,
        ) -> bool;

        #[qinvokable]
        fn open_download(self: &HidHideModel);

        #[qinvokable]
        fn open_game_controllers(self: &HidHideModel);

        /// The page checks paths when shown and every 5 s while shown.
        #[qinvokable]
        fn set_page_open(self: Pin<&mut HidHideModel>, open: bool);

        /// What the Reset Devices window needs: `hiddenIds`, `games`, `names`.
        #[qinvokable]
        fn reset_context(self: &HidHideModel) -> QVariant;

        #[qinvokable]
        fn restart_input_tester(self: Pin<&mut HidHideModel>) -> QString;

        #[qinvokable]
        fn open_input_tester(self: Pin<&mut HidHideModel>) -> QString;

        #[qinvokable]
        fn add_input_tester_to_list(self: Pin<&mut HidHideModel>) -> bool;

        #[qinvokable]
        fn update_tester_path(self: Pin<&mut HidHideModel>) -> bool;
    }

    impl cxx_qt::Threading for HidHideModel {}
    impl cxx_qt::Initialize for HidHideModel {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use gremlin_core::clock::{Clock, SystemClock};

use crate::hidhide_window::{self as win, HidHideBackend, HidHideWindow, Row};
use crate::options_window::Value;

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// How often the page checks paths while it is shown.
const PATH_CHECK_SECONDS: u64 = 5;

/// Rust state behind `HidHideModel`.
#[derive(Default)]
pub struct HidHideModelRust {
    st: HidHideWindow,
    /// The page is shown: the path timer runs.
    timer_on: bool,
    /// Which start of the timer a queued tick belongs to.
    timer_gen: u64,
}

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::HidHideModel>>> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::HidHideModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let handle = self.qt_thread();
        // Made without a backend (nothing installed yet), it stays empty until reload().
        if let Some(be) = win::backend() {
            self.as_mut().rust_mut().st.start(be.as_ref());
        }
        LIVE.lock().unwrap_or_else(|e| e.into_inner()).push(handle);
    }
}

fn text(value: &str) -> QVariant {
    QVariant::from(&QString::from(value))
}

fn strings(items: &[String]) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(text(item));
    }
    list
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::None => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Int(n) => match i32::try_from(*n) {
            Ok(small) => QVariant::from(&small),
            Err(_) => QVariant::from(n),
        },
        Value::Float(f) => QVariant::from(f),
        Value::Text(t) => text(t),
        Value::List(items) => {
            let mut list = QList::<QVariant>::default();
            for item in items {
                list.append(variant_of(item));
            }
            QVariant::from(&list)
        }
        Value::Map(pairs) => map_variant(pairs),
    }
}

fn map_variant(pairs: &Row) -> QVariant {
    let mut map = VariantMap::default();
    for (key, item) in pairs {
        map.insert(QString::from(key.as_str()), variant_of(item));
    }
    QVariant::from(&map)
}

impl qobject::HidHideModel {
    /// Sends the `changed` signals Python sent.
    fn flush(mut self: Pin<&mut Self>) {
        let n = self.as_mut().rust_mut().st.take_emits();
        for _ in 0..n {
            self.as_mut().changed();
        }
    }

    fn get_installed(&self) -> bool {
        self.st.installed()
    }
    fn get_in_use(&self) -> bool {
        self.st.in_use()
    }
    fn get_driver_version(&self) -> QString {
        QString::from(self.st.driver_version())
    }
    fn get_window_width(&self) -> i32 {
        win::backend().map_or(720, |be| be.window_width() as i32)
    }
    fn get_window_height(&self) -> i32 {
        win::backend().map_or(640, |be| be.window_height() as i32)
    }
    fn get_split_ratio(&self) -> i32 {
        win::backend().map_or(600, |be| HidHideWindow::split_ratio(be.as_ref()))
    }
    fn get_cloak_on(&self) -> bool {
        self.st.cloak_on()
    }
    fn get_inverse_on(&self) -> bool {
        self.st.inverse_on()
    }
    fn get_gaming_only(&self) -> bool {
        self.st.gaming_only()
    }
    fn get_generation(&self) -> i32 {
        self.st.generation()
    }
    fn get_last_error(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(self.st.last_error(be.as_ref()).as_str())
        })
    }
    fn get_device_count(&self) -> i32 {
        self.st.device_count()
    }
    fn get_game_count(&self) -> i32 {
        self.st.game_count()
    }
    fn get_gremlin_control(&self) -> bool {
        win::backend().is_some_and(|be| be.hidhide_managed())
    }
    fn get_start_on(&self) -> bool {
        win::backend().is_some_and(|be| be.start_enabled())
    }
    fn get_last_tester_result(&self) -> QString {
        QString::from(self.st.result_text())
    }
    fn get_last_tester_failed(&self) -> bool {
        self.st.result_failed()
    }
    fn get_game_path_problems(&self) -> QList<QVariant> {
        strings(self.st.game_problems())
    }
    fn get_tester_path_problem(&self) -> QString {
        QString::from(self.st.tester_problem())
    }
    fn get_stale_game_warnings(&self) -> QList<QVariant> {
        strings(self.st.stale_games())
    }
    fn get_stale_tester_warning(&self) -> QString {
        QString::from(self.st.stale_tester())
    }
    fn get_reset_available(&self) -> bool {
        self.st.reset_available()
    }
    fn get_tester_path(&self) -> QString {
        win::backend().map_or_else(QString::default, |be| {
            QString::from(be.tester_path().as_str())
        })
    }
    fn get_tester_on_list(&self) -> bool {
        win::backend().is_some_and(|be| self.st.tester_on_list(be.as_ref()))
    }
    fn get_tester_message(&self) -> QString {
        QString::from(self.st.tester_message())
    }

    /// Runs `step` against the backend and the state, then sends the signals; `default` when no
    /// backend is installed.
    fn with<T>(
        mut self: Pin<&mut Self>,
        default: T,
        step: impl FnOnce(&mut HidHideWindow, &dyn HidHideBackend) -> T,
    ) -> T {
        let Some(be) = win::backend() else {
            return default;
        };
        let out = step(&mut self.as_mut().rust_mut().st, be.as_ref());
        self.flush();
        out
    }

    fn reload(self: Pin<&mut Self>) {
        self.with((), |st, be| st.reload(be));
    }

    fn refresh(self: Pin<&mut Self>) {
        self.reload();
    }

    fn save_window_size(&self, width: i32, height: i32) {
        if let Some(be) = win::backend() {
            HidHideWindow::save_window_size(be.as_ref(), width, height);
        }
    }

    fn save_split_ratio(&self, ratio: i32) {
        if let Some(be) = win::backend() {
            HidHideWindow::save_split_ratio(be.as_ref(), ratio);
        }
    }

    fn set_inverse(self: Pin<&mut Self>, on: bool) -> bool {
        self.with(false, |st, be| st.set_inverse(be, on))
    }

    fn set_gaming_only(self: Pin<&mut Self>, on: bool) {
        self.with((), |st, be| st.set_gaming_only(be, on));
    }

    fn device_at(&self, index: i32) -> QVariant {
        match self.st.device_at(index) {
            Some(row) => map_variant(row),
            None => QVariant::from(&VariantMap::default()),
        }
    }

    fn game_at(&self, index: i32) -> QVariant {
        let mut map = VariantMap::default();
        if let Some(game) = self.st.game_at(index) {
            map.insert(QString::from("name"), text(&game.name));
            map.insert(QString::from("path"), text(&game.path));
        }
        QVariant::from(&map)
    }

    fn set_gremlin_control(self: Pin<&mut Self>, on: bool) -> bool {
        self.with(false, |st, be| st.set_gremlin_control(be, on))
    }

    fn set_start_on(self: Pin<&mut Self>, on: bool) -> bool {
        self.with(false, |st, be| st.set_start_on(be, on))
    }

    fn set_cloak(self: Pin<&mut Self>, on: bool) -> bool {
        self.with(false, |st, be| st.set_cloak(be, on))
    }

    fn set_device_hidden(self: Pin<&mut Self>, instance_id: &QString, hidden: bool) -> bool {
        let id = instance_id.to_string();
        self.with(false, |st, be| st.set_device_hidden(be, &id, hidden))
    }

    fn add_game(self: Pin<&mut Self>, name: &QString, path: &QString) -> bool {
        let (name, path) = (name.to_string(), path.to_string());
        self.with(false, |st, be| st.add_game(be, &name, &path))
    }

    fn remove_game(self: Pin<&mut Self>, path: &QString) -> bool {
        let path = path.to_string();
        self.with(false, |st, be| st.remove_game(be, &path))
    }

    fn set_device_photo(self: Pin<&mut Self>, instance_id: &QString, path: &QString) -> bool {
        let (id, path) = (instance_id.to_string(), path.to_string());
        self.with(false, |st, be| st.set_device_photo(be, &id, &path))
    }

    fn open_download(&self) {
        if let Some(be) = win::backend() {
            be.open_url(win::DOWNLOAD);
        }
    }

    fn open_game_controllers(&self) {
        if let Some(be) = win::backend() {
            be.open_game_controllers();
        }
    }

    fn set_page_open(mut self: Pin<&mut Self>, open: bool) {
        if open {
            self.as_mut().with((), |st, be| st.check_paths(be));
            let generation = {
                let mut rust = self.as_mut().rust_mut();
                rust.timer_on = true;
                rust.timer_gen += 1;
                rust.timer_gen
            };
            self.schedule_tick(generation);
        } else {
            let mut rust = self.as_mut().rust_mut();
            rust.timer_on = false;
            rust.timer_gen += 1;
        }
    }

    /// Queues the next path check after 5 s (the Python `QTimer`'s interval).
    fn schedule_tick(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        SystemClock.call_after(
            "HidHide path check",
            std::time::Duration::from_secs(PATH_CHECK_SECONDS),
            Box::new(move || {
                // The window may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if !self.timer_on || self.timer_gen != generation {
            return;
        }
        self.as_mut().with((), |st, be| st.check_paths(be));
        self.schedule_tick(generation);
    }

    fn reset_context(&self) -> QVariant {
        let mut map = VariantMap::default();
        if let Some(be) = win::backend() {
            let (hidden, games, names) = self.st.reset_context(be.as_ref());
            map.insert(
                QString::from("hiddenIds"),
                QVariant::from(&strings(&hidden)),
            );
            map.insert(QString::from("games"), QVariant::from(&strings(&games)));
            let mut named = VariantMap::default();
            for (key, value) in names {
                named.insert(QString::from(key.as_str()), text(&value));
            }
            map.insert(QString::from("names"), QVariant::from(&named));
        }
        QVariant::from(&map)
    }

    fn restart_input_tester(self: Pin<&mut Self>) -> QString {
        self.launch(true)
    }

    fn open_input_tester(self: Pin<&mut Self>) -> QString {
        self.launch(false)
    }

    fn launch(self: Pin<&mut Self>, fresh: bool) -> QString {
        let message = self.with(String::new(), |st, be| st.launch_tester(be, fresh));
        QString::from(message.as_str())
    }

    fn add_input_tester_to_list(self: Pin<&mut Self>) -> bool {
        self.with(false, |st, be| st.add_input_tester_to_list(be))
    }

    fn update_tester_path(self: Pin<&mut Self>) -> bool {
        self.with(false, |st, be| st.update_tester_path(be))
    }

    fn read_result(self: Pin<&mut Self>) {
        if self.st.watching() {
            self.with((), |st, be| st.read_result(be));
        }
    }
}

/// A stick came or went: every live model lists the devices again (called by Python's
/// `device_change_event`; any thread).
pub fn devices_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.reload()).is_ok());
}

/// The Input Tester's result file changed: the models that watch it read it again.
pub fn result_changed() {
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.read_result()).is_ok());
}
