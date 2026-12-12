// SPDX-License-Identifier: GPL-3.0-only

//! `LogicalLayoutModel`: the Logical Device page's row model (05 S131, S142; moved from
//! `gremlin/ui/logical_layout.py`), made by QML (`LogicalLayoutModel {}`,
//! `import Gremlin.Backend`). A `ControlLayoutModel` subclass: the shared roles, signals,
//! properties and slots are the base's ([`crate::control_layout_model`]); this object adds the
//! page's `liveIndex` role, `stamp` and `stampChanged`, `followInput`, `kindAt`, `valueAt`,
//! `addMany`, `setAxisMode`, `setAxisScale`, `setInverted`, `hardware` and `setLinks`. The rules
//! are [`LogicalPage`] over [`PyLogical`]; the contract is in [`crate::binding_pages::qt_base`].
//!
//! Python connects the program's signals to the new model when the page backend is made (the
//! factory installed with `set_logical_layout_backend`, `rust_install._LogicalPageBackend`) and
//! calls these slots from there: `notice` (the base's), `modeRenamed`, `modeDeleted`, `onInput`
//! (an input event as JSON text) and the 33 ms axis timer's `axisTimerFired`. Input events arrive
//! on the main thread; one that arrives while a step runs is parked and applied at the end of
//! that step.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// the hand-written FFI calls are the C++ helpers (no pointers cross into Rust).
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;

        include!("gremlin_ui/src/control_layout_model.cxxqt.h");
        type ControlLayoutModel = crate::control_layout_model::qobject::ControlLayoutModel;

        include!("gremlin_ui_logical.h");
        /// Emits the object's signal `name` (one string argument), directly.
        #[cxx_name = "gremlin_ui_logical_emit_text"]
        fn logical_emit_text(address: usize, name: &QString, text: &QString) -> bool;
        /// Starts the 33 ms single-shot axis timer of the object at `address`.
        #[cxx_name = "gremlin_ui_logical_start_axis_timer"]
        fn logical_start_axis_timer(address: usize);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = ControlLayoutModel]
        #[qml_element]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type LogicalLayoutModel = super::LogicalLayoutModelRust;

        #[qsignal]
        fn stamp_changed(self: Pin<&mut LogicalLayoutModel>);
        #[qsignal]
        fn follow_input(self: Pin<&mut LogicalLayoutModel>, parent_key: &QString);

        fn get_stamp(self: &LogicalLayoutModel) -> i32;

        #[qinvokable]
        fn kind_at(self: &LogicalLayoutModel, index: i32) -> QString;
        #[qinvokable]
        fn value_at(self: &LogicalLayoutModel, index: i32) -> f64;
        #[qinvokable]
        fn add_many(
            self: Pin<&mut LogicalLayoutModel>,
            type_name: &QString,
            count: i32,
            group: &QString,
            user_name: &QString,
        );
        #[qinvokable]
        fn set_axis_mode(self: Pin<&mut LogicalLayoutModel>, writer_id: &QString, mode: &QString);
        #[qinvokable]
        fn set_axis_scale(self: Pin<&mut LogicalLayoutModel>, writer_id: &QString, scale: f64);
        #[qinvokable]
        fn set_inverted(self: Pin<&mut LogicalLayoutModel>, writer_id: &QString, inverted: bool);
        #[qinvokable]
        fn hardware(
            self: Pin<&mut LogicalLayoutModel>,
            parent_key: &QString,
            search: &QString,
        ) -> QList_QVariant;
        #[qinvokable]
        fn set_links(
            self: Pin<&mut LogicalLayoutModel>,
            parent_key: &QString,
            control_keys: &QStringList,
            on: bool,
        );

        /// `signal.modeRenamed` (the base has no slot for it).
        #[qinvokable]
        fn mode_renamed(self: Pin<&mut LogicalLayoutModel>, old_name: &QString, new_name: &QString);
        /// `signal.modeDeleted`.
        #[qinvokable]
        fn mode_deleted(self: Pin<&mut LogicalLayoutModel>, name: &QString);
        /// `InputModuleRuntime().event` for this device, as JSON text (`LogicalEventJson`).
        #[qinvokable]
        fn on_input(self: Pin<&mut LogicalLayoutModel>, event: &QString);
        /// The 33 ms axis timer ran out.
        #[qinvokable]
        fn axis_timer_fired(self: Pin<&mut LogicalLayoutModel>);
    }

    impl cxx_qt::Initialize for LogicalLayoutModel {}
}

use std::cell::RefCell;
use std::collections::VecDeque;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QStringList, QVariant};
use gremlin_core::event::InputType;
use serde_json::Value;

use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::logical_layout::{InputEvent, LogicalPage};
use crate::binding_pages::logical_python::{self, PyLogical};
use crate::binding_pages::qt_base::{BaseCall, BaseSignal, Call, Driver, EventQueue, QtSink};
use crate::control_layout_model::{self, ModelSink};

type LogicalDriver = Driver<LogicalPage<PyLogical>>;

/// The object as its base `ControlLayoutModel`.
fn base_of(model: Pin<&mut qobject::LogicalLayoutModel>) -> Pin<&mut qobject::ControlLayoutModel> {
    Upcast::<qobject::ControlLayoutModel>::upcast_pin(model)
}

#[derive(Default)]
pub struct LogicalLayoutModelRust {
    driver: Option<Rc<LogicalDriver>>,
    parked: Option<Rc<RefCell<VecDeque<InputEvent>>>>,
}

/// The base model's sink, plus the page's own signals: `followInput|<key>` and
/// `axisTimerStarted` are queued by name ([`PyLogical::logical_event`]) and done here.
struct LogicalSink<'a> {
    base: ModelSink<'a>,
    address: usize,
}

impl QtSink for LogicalSink<'_> {
    fn begin_insert_rows(&mut self, first: usize, last: usize) {
        self.base.begin_insert_rows(first, last);
    }
    fn end_insert_rows(&mut self) {
        self.base.end_insert_rows();
    }
    fn begin_remove_rows(&mut self, first: usize, last: usize) {
        self.base.begin_remove_rows(first, last);
    }
    fn end_remove_rows(&mut self) {
        self.base.end_remove_rows();
    }
    fn data_changed(&mut self, first: usize, last: usize) {
        self.base.data_changed(first, last);
    }
    fn begin_reset(&mut self) {
        self.base.begin_reset();
    }
    fn end_reset(&mut self) {
        self.base.end_reset();
    }
    fn signal(&mut self, signal: BaseSignal) {
        self.base.signal(signal);
    }
    fn page_signal(&mut self, name: &str) {
        if let Some(key) = name.strip_prefix("followInput|") {
            qobject::logical_emit_text(
                self.address,
                &QString::from("followInput"),
                &QString::from(key),
            );
        } else if name == "axisTimerStarted" {
            qobject::logical_start_axis_timer(self.address);
        } else {
            self.base.page_signal(name);
        }
    }
    fn notify(&mut self, title: &str, text: &str) {
        self.base.notify(title, text);
    }
    fn actions_changed(&mut self) {
        self.base.actions_changed();
    }
    fn make_pane_model(&mut self) -> usize {
        self.base.make_pane_model()
    }
    fn drop_pane_model(&mut self, model: usize) {
        self.base.drop_pane_model(model);
    }
}

impl cxx_qt::Initialize for qobject::LogicalLayoutModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let address = std::ptr::from_ref::<qobject::LogicalLayoutModel>(&self) as usize;
        let queue = EventQueue::new();
        let Some((page, host)) = logical_python::make(address, &queue) else {
            log::error!("LogicalLayoutModel: no page backend installed");
            return;
        };
        let page = LogicalPage::new(page);
        let parked = page.parked_inputs();
        let driver: Rc<LogicalDriver> = Rc::new(Driver::new(ControlLayout::new(page), queue));
        {
            let mut rust = self.as_mut().rust_mut();
            rust.driver = Some(driver.clone());
            rust.parked = Some(parked);
        }
        // The first rebuild, through the base (the program's signals are connected already).
        base_of(self).install(driver, host);
    }
}

impl qobject::LogicalLayoutModel {
    fn driver(&self) -> Option<Rc<LogicalDriver>> {
        self.rust().driver.clone()
    }

    /// The driver's sink for this object (the base's, plus the page's own signals).
    fn logical_sink(self: Pin<&mut Self>) -> LogicalSink<'_> {
        let address = std::ptr::from_ref::<qobject::LogicalLayoutModel>(&self) as usize;
        LogicalSink {
            base: control_layout_model::qobject::ControlLayoutModel::sink(base_of(self)),
            address,
        }
    }

    fn get_stamp(&self) -> i32 {
        self.driver()
            .and_then(|d| d.read(|e| e.page.stamp()))
            .map_or(0, |n| i32::try_from(n).unwrap_or(i32::MAX))
    }

    fn kind_at(&self, index: i32) -> QString {
        let kind = self
            .driver()
            .and_then(|d| d.read(|e| e.page.kind_at(i64::from(index))))
            .unwrap_or_default();
        QString::from(kind.as_str())
    }

    fn value_at(&self, index: i32) -> f64 {
        self.driver()
            .and_then(|d| d.read(|e| e.page.value_at(i64::from(index))))
            .unwrap_or(0.0)
    }

    fn add_many(
        self: Pin<&mut Self>,
        type_name: &QString,
        count: i32,
        group: &QString,
        user_name: &QString,
    ) {
        let Some(driver) = self.driver() else { return };
        let mut sink = self.logical_sink();
        driver.slot("addMany", &mut sink, (), |e| {
            e.add_many(
                &type_name.to_string(),
                i64::from(count),
                &group.to_string(),
                &user_name.to_string(),
            )
        });
    }

    fn set_axis_mode(self: Pin<&mut Self>, writer_id: &QString, mode: &QString) {
        let Some(driver) = self.driver() else { return };
        let mut sink = self.logical_sink();
        driver.slot("setAxisMode", &mut sink, (), |e| {
            e.set_axis_mode(&writer_id.to_string(), &mode.to_string())
        });
    }

    fn set_axis_scale(self: Pin<&mut Self>, writer_id: &QString, scale: f64) {
        let Some(driver) = self.driver() else { return };
        let mut sink = self.logical_sink();
        driver.step("setAxisScale", Call::Slot, &mut sink, |e| {
            e.set_axis_scale(&writer_id.to_string(), scale);
        });
    }

    fn set_inverted(self: Pin<&mut Self>, writer_id: &QString, inverted: bool) {
        let Some(driver) = self.driver() else { return };
        let mut sink = self.logical_sink();
        driver.step("setInverted", Call::Slot, &mut sink, |e| {
            e.set_inverted(&writer_id.to_string(), inverted);
        });
    }

    fn hardware(self: Pin<&mut Self>, parent_key: &QString, search: &QString) -> QList<QVariant> {
        let Some(driver) = self.driver() else {
            return QList::default();
        };
        let mut sink = self.logical_sink();
        let found = driver.read(|e| e.hardware(&parent_key.to_string(), &search.to_string()));
        // `hardware` logs through the page's queue.
        driver.deliver(&mut sink);
        control_layout_model::list_value(&found.unwrap_or(Value::Null))
    }

    fn set_links(self: Pin<&mut Self>, parent_key: &QString, control_keys: &QStringList, on: bool) {
        let Some(driver) = self.driver() else { return };
        let keys = control_layout_model::strings_of(control_keys);
        let mut sink = self.logical_sink();
        driver.slot("setLinks", &mut sink, (), |e| {
            e.set_links(&parent_key.to_string(), &keys, on)
        });
    }

    fn mode_renamed(self: Pin<&mut Self>, old_name: &QString, new_name: &QString) {
        base_of(self).call(BaseCall::OnModeRenamed(
            old_name.to_string(),
            new_name.to_string(),
        ));
    }

    fn mode_deleted(self: Pin<&mut Self>, name: &QString) {
        base_of(self).call(BaseCall::OnModeDeleted(name.to_string()));
    }

    fn on_input(self: Pin<&mut Self>, event: &QString) {
        let Some(driver) = self.driver() else { return };
        let Some(event) = parse_event(&event.to_string()) else {
            log::error!("LogicalLayoutModel: unreadable input event");
            return;
        };
        let parked = self.rust().parked.clone();
        let mut sink = self.logical_sink();
        let applied = driver.step("_on_input", Call::Notice, &mut sink, |e| {
            e.page.on_input(&event);
        });
        if applied.is_none() {
            // A step is running: the page applies it when that step's rebuild ends.
            if let Some(parked) = parked {
                parked.borrow_mut().push_back(event);
            }
        }
    }

    fn axis_timer_fired(self: Pin<&mut Self>) {
        let Some(driver) = self.driver() else { return };
        let mut sink = self.logical_sink();
        driver.step("_bump", Call::Notice, &mut sink, |e| {
            e.page.axis_timer_fired();
        });
    }
}

/// An input event as `rust_install`'s relay sends it: `{"type": kind name, "id": int,
/// "value": repr of the float or null, "pressed": bool, "hat_centered": bool,
/// "synthetic": bool}` (only for this device's events).
fn parse_event(text: &str) -> Option<InputEvent> {
    let v: Value = serde_json::from_str(text).ok()?;
    Some(InputEvent {
        same_device: true,
        event_type: InputType::from_name(v["type"].as_str()?).ok()?,
        identifier: v["id"].as_i64()?,
        axis_value: v["value"]
            .as_str()
            .and_then(|t| t.trim().parse::<f64>().ok()),
        is_pressed: v["pressed"].as_bool().unwrap_or(false),
        hat_centered: v["hat_centered"].as_bool().unwrap_or(true),
        synthetic: v["synthetic"].as_bool().unwrap_or(false),
    })
}
