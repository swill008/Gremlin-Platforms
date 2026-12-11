// SPDX-License-Identifier: GPL-3.0-only

//! The Options window's small setting rows, made by QML (`import Gremlin.Backend`):
//! `UiScaleModel`, `WindowsScaleModel`, `HighlightSpeedModel` and `LogLevelModel`. Moved
//! from `gremlin/ui/{ui_scale_option,windows_scale_option,highlight_option,log_option}.py`
//! under the same QML names; the rules are in [`crate::option_models`]. Every setter
//! re-reads all live models (a log level set in Options shows in the Live Log Reader at
//! once, as the Python notifier did), and Python's `options_changed()` does the same for
//! changes made elsewhere (History's Restore, Debug mode).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i32, scale, READ, NOTIFY = scale_changed)]
        #[qproperty(i32, minimum, READ, CONSTANT)]
        #[qproperty(i32, maximum, READ, CONSTANT)]
        #[qproperty(bool, enabled, READ, CONSTANT)]
        type UiScaleModel = super::UiScaleModelRust;

        #[qsignal]
        fn scale_changed(self: Pin<&mut UiScaleModel>);

        /// Saves the scale (clamped to the slider's range).
        #[qinvokable]
        fn set_scale(self: &UiScaleModel, value: i32);

        #[qobject]
        #[qml_element]
        #[qproperty(bool, disabled, READ, NOTIFY = disabled_changed)]
        #[qproperty(bool, running_disabled, READ, CONSTANT)]
        type WindowsScaleModel = super::WindowsScaleModelRust;

        #[qsignal]
        fn disabled_changed(self: Pin<&mut WindowsScaleModel>);

        /// Saves the "ignore Windows scaling" choice (applies at the next start).
        #[qinvokable]
        fn set_disabled(self: &WindowsScaleModel, value: bool);

        #[qobject]
        #[qml_element]
        #[qproperty(QString, speed, READ, NOTIFY = speed_changed)]
        type HighlightSpeedModel = super::HighlightSpeedModelRust;

        #[qsignal]
        fn speed_changed(self: Pin<&mut HighlightSpeedModel>);

        /// Saves the speed (Slow, Medium or Fast; anything else is Slow).
        #[qinvokable]
        fn set_speed(self: &HighlightSpeedModel, value: &QString);

        #[qobject]
        #[qml_element]
        #[qproperty(QString, level, READ, NOTIFY = level_changed)]
        type LogLevelModel = super::LogLevelModelRust;

        #[qsignal]
        fn level_changed(self: Pin<&mut LogLevelModel>);

        /// Applies the level to the loggers and saves it.
        #[qinvokable]
        fn set_level(self: &LogLevelModel, value: &QString);
    }

    impl cxx_qt::Threading for UiScaleModel {}
    impl cxx_qt::Initialize for UiScaleModel {}
    impl cxx_qt::Threading for WindowsScaleModel {}
    impl cxx_qt::Initialize for WindowsScaleModel {}
    impl cxx_qt::Threading for HighlightSpeedModel {}
    impl cxx_qt::Initialize for HighlightSpeedModel {}
    impl cxx_qt::Threading for LogLevelModel {}
    impl cxx_qt::Initialize for LogLevelModel {}
}

use std::pin::Pin;
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use crate::option_models as rules;

/// Rust state behind `UiScaleModel`.
pub struct UiScaleModelRust {
    scale: i32,
    minimum: i32,
    maximum: i32,
    enabled: bool,
}

impl Default for UiScaleModelRust {
    fn default() -> Self {
        Self {
            scale: rules::SCALE_DEFAULT,
            minimum: rules::SCALE_MIN,
            maximum: rules::SCALE_MAX,
            enabled: false,
        }
    }
}

/// Rust state behind `WindowsScaleModel`.
#[derive(Default)]
pub struct WindowsScaleModelRust {
    disabled: bool,
    running_disabled: bool,
}

/// Rust state behind `HighlightSpeedModel`.
#[derive(Default)]
pub struct HighlightSpeedModelRust {
    speed: QString,
}

/// Rust state behind `LogLevelModel`.
#[derive(Default)]
pub struct LogLevelModelRust {
    level: QString,
}

type Live<T> = Mutex<Vec<cxx_qt::CxxQtThread<T>>>;

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE_SCALE: Live<qobject::UiScaleModel> = Mutex::new(Vec::new());
static LIVE_WINDOWS: Live<qobject::WindowsScaleModel> = Mutex::new(Vec::new());
static LIVE_SPEED: Live<qobject::HighlightSpeedModel> = Mutex::new(Vec::new());
static LIVE_LEVEL: Live<qobject::LogLevelModel> = Mutex::new(Vec::new());

impl cxx_qt::Initialize for qobject::UiScaleModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        state.scale = rules::ui_scale();
        state.enabled = rules::ui_scale_enabled();
        LIVE_SCALE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.qt_thread());
    }
}

impl cxx_qt::Initialize for qobject::WindowsScaleModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        state.disabled = rules::windows_scale_disabled();
        state.running_disabled = rules::running_disabled();
        LIVE_WINDOWS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.qt_thread());
    }
}

impl cxx_qt::Initialize for qobject::HighlightSpeedModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().speed = QString::from(rules::highlight_speed().as_str());
        LIVE_SPEED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.qt_thread());
    }
}

impl cxx_qt::Initialize for qobject::LogLevelModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().level = QString::from(rules::log_level().as_str());
        LIVE_LEVEL
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(self.qt_thread());
    }
}

impl qobject::UiScaleModel {
    fn set_scale(&self, value: i32) {
        rules::set_ui_scale(value);
        options_changed();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().scale = rules::ui_scale();
        // Emitted even when equal: the Python model emitted on every change.
        self.scale_changed();
    }
}

impl qobject::WindowsScaleModel {
    fn set_disabled(&self, value: bool) {
        rules::set_windows_scale_disabled(value);
        options_changed();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().disabled = rules::windows_scale_disabled();
        self.disabled_changed();
    }
}

impl qobject::HighlightSpeedModel {
    fn set_speed(&self, value: &QString) {
        rules::set_highlight_speed(&value.to_string());
        options_changed();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().speed = QString::from(rules::highlight_speed().as_str());
        self.speed_changed();
    }
}

impl qobject::LogLevelModel {
    fn set_level(&self, value: &QString) {
        rules::set_log_level(&value.to_string());
        options_changed();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().level = QString::from(rules::log_level().as_str());
        self.level_changed();
    }
}

/// Tells every live option model to re-read its setting (called on the main thread).
pub fn options_changed() {
    macro_rules! refresh_all {
        ($live:expr) => {
            $live
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|handle| handle.queue(|model| model.refresh()).is_ok())
        };
    }
    refresh_all!(LIVE_SCALE);
    refresh_all!(LIVE_WINDOWS);
    refresh_all!(LIVE_SPEED);
    refresh_all!(LIVE_LEVEL);
}
