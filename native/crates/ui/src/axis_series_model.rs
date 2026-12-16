// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceAxisSeries` (H25 part b): the last seconds of each axis of one device, for the axes
//! chart; made by QML (`DeviceAxisSeries {}`, `import Gremlin.Backend`). Moved from
//! `gremlin/ui/device.py`; the rules are [`crate::main_window::device::AxisSeriesRules`].
//! Python's joystick events (axis, hardware) and device change events reach every live model
//! through `gremlin_ui.registry_axis_event` and `registry_deliver(2, 1)`; the clock and the
//! warning log are Python's (`gremlin.clock`, the "system" logger). `updateSeries(series, i)`
//! takes the chart's `QLineSeries` and calls its `replace`.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_f64 = cxx_qt_lib::QList<f64>;
        include!("gremlin_ui_axis_series.h");

        #[cxx_name = "gremlin_ui_new_axis_series"]
        fn new_axis_series(parent: usize) -> *mut DeviceAxisSeries;
        #[cxx_name = "gremlin_ui_registry_add_series"]
        fn registry_add_series(object: &DeviceAxisSeries);
        #[cxx_name = "gremlin_ui_axis_series_raise"]
        fn axis_series_raise(object: &DeviceAxisSeries, property: &QString, message: &QString);
        #[cxx_name = "gremlin_ui_axis_series_replace"]
        fn axis_series_replace(series: &QVariant, flat: &QList_f64);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = device_changed)]
        #[qproperty(i32, window_size, READ = get_window_size, WRITE = set_window_size, NOTIFY = window_size_changed)]
        #[qproperty(i32, axis_count, READ = get_axis_count, NOTIFY = axis_count_changed)]
        type DeviceAxisSeries = super::DeviceAxisSeriesRust;

        #[qsignal]
        fn device_changed(self: Pin<&mut DeviceAxisSeries>);

        #[qsignal]
        fn window_size_changed(self: Pin<&mut DeviceAxisSeries>);

        #[qsignal]
        fn axis_count_changed(self: Pin<&mut DeviceAxisSeries>);

        fn get_guid(self: &DeviceAxisSeries) -> QString;
        fn set_guid(self: Pin<&mut DeviceAxisSeries>, value: &QString);
        fn get_window_size(self: &DeviceAxisSeries) -> i32;
        fn set_window_size(self: Pin<&mut DeviceAxisSeries>, value: i32);
        fn get_axis_count(self: &DeviceAxisSeries) -> i32;

        /// `_device_list_changed`: the device asked for comes back.
        #[qinvokable]
        fn refresh_series(self: Pin<&mut DeviceAxisSeries>);

        /// A hardware axis event (the Python `joystick_event` signal).
        #[qinvokable]
        fn on_joystick_event(
            self: Pin<&mut DeviceAxisSeries>,
            guid: &QString,
            kind: i32,
            identifier: i32,
            value: f64,
            synthetic: bool,
        );

        #[qinvokable]
        fn update_series(self: Pin<&mut DeviceAxisSeries>, series: &QVariant, identifier: i32);

        #[qinvokable]
        fn axis_identifier(self: &DeviceAxisSeries, index: i32) -> i32;

        /// The axis's name from the one table (02 S150, gripe 94): "X Axis", "Slider 1".
        #[qinvokable]
        fn axis_name(self: &DeviceAxisSeries, index: i32) -> QString;
    }

    impl cxx_qt::Initialize for DeviceAxisSeries {}
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QVariant};

use gremlin_core::event::InputType;
use gremlin_core::references::axis_long_name;
use gremlin_core::references::IdKey;

use crate::main_window::device::{AxisEvent, AxisSeriesRules, Emit, SeriesUpdate};
use crate::main_window::hosts::facts;

/// Reports an error as the program reports one (the installed facts).
fn report(error: &crate::main_window::PyError) {
    facts().report(error);
}

/// `clock.monotonic()` (the installed facts).
fn clock_now() -> f64 {
    facts().clock_now()
}

/// A warning on the "system" log (the installed facts).
fn log_warning(text: &str) {
    facts().log_warning(text);
}

/// Rust state behind `DeviceAxisSeries`.
#[derive(Default)]
pub struct DeviceAxisSeriesRust {
    rules: AxisSeriesRules,
}

impl cxx_qt::Initialize for qobject::DeviceAxisSeries {
    fn initialize(self: Pin<&mut Self>) {
        qobject::registry_add_series(&self);
    }
}

impl qobject::DeviceAxisSeries {
    fn flush(mut self: Pin<&mut Self>) {
        let emits = self.as_mut().rust_mut().rules.take_emits();
        for emit in emits {
            match emit {
                Emit::DeviceChanged => self.as_mut().device_changed(),
                Emit::WindowSizeChanged => self.as_mut().window_size_changed(),
                _ => {}
            }
        }
    }

    fn get_guid(&self) -> QString {
        QString::from(self.rust().rules.guid().as_str())
    }

    fn set_guid(mut self: Pin<&mut Self>, value: &QString) {
        let guid = value.to_string();
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .set_guid(facts().device(), &guid);
        if let Err(e) = result {
            report(&e);
        }
        self.flush();
    }

    fn get_window_size(&self) -> i32 {
        self.rust().rules.window_size() as i32
    }

    fn set_window_size(mut self: Pin<&mut Self>, value: i32) {
        self.as_mut()
            .rust_mut()
            .rules
            .set_window_size(i64::from(value));
        self.flush();
    }

    fn get_axis_count(&self) -> i32 {
        match self.rust().rules.axis_count() {
            Ok(n) => n as i32,
            Err(e) => {
                // A Python property getter that raised: excepthook, a warning, a JavaScript
                // error in the QML binding, and 0 for a read from Python.
                report(&e);
                qobject::axis_series_raise(
                    self,
                    &QString::from("axisCount"),
                    &QString::from(e.message.as_str()),
                );
                0
            }
        }
    }

    fn refresh_series(mut self: Pin<&mut Self>) {
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .device_list_changed(facts().device());
        if let Err(e) = result {
            report(&e);
        }
        self.flush();
    }

    fn on_joystick_event(
        mut self: Pin<&mut Self>,
        guid: &QString,
        kind: i32,
        identifier: i32,
        value: f64,
        synthetic: bool,
    ) {
        let event = AxisEvent {
            device_guid: guid.to_string(),
            event_type: if kind == 1 {
                InputType::JoystickAxis
            } else {
                InputType::JoystickButton
            },
            identifier: IdKey::Num(i64::from(identifier)),
            value,
            synthetic,
        };
        self.as_mut()
            .rust_mut()
            .rules
            .event_callback(&event, &mut clock_now);
    }

    fn update_series(mut self: Pin<&mut Self>, series: &QVariant, identifier: i32) {
        let result = self
            .as_mut()
            .rust_mut()
            .rules
            .update_series(i64::from(identifier), &mut clock_now);
        match result {
            Ok(SeriesUpdate::Replace(points)) => {
                let mut flat = QList::<f64>::default();
                for (x, y) in points {
                    flat.append(x);
                    flat.append(y);
                }
                qobject::axis_series_replace(series, &flat);
            }
            Ok(SeriesUpdate::Warning(text)) => log_warning(&text),
            Err(e) => report(&e),
        }
    }

    fn axis_identifier(&self, index: i32) -> i32 {
        match self.rust().rules.axis_identifier(i64::from(index)) {
            Ok(id) => id as i32,
            Err(e) => {
                report(&e);
                0
            }
        }
    }

    fn axis_name(&self, index: i32) -> QString {
        let id = self.axis_identifier(index);
        QString::from(axis_long_name(&IdKey::Num(i64::from(id))).as_str())
    }
}

/// A new `DeviceAxisSeries` as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_axis_series(parent) as usize
}
