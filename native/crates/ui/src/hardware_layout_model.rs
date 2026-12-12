// SPDX-License-Identifier: GPL-3.0-only

//! `HardwareLayoutModel`: the Device Bindings page's row model (05 S121-S131, S142; moved from
//! `gremlin/ui/hardware_layout.py`), made by QML (`HardwareLayoutModel {}`,
//! `import Gremlin.Backend`). A subclass of [`ControlLayoutModel`](crate::control_layout_model):
//! the roles, the rows, Undo, the pane and the 30 base slots are the base's; this file adds the
//! page's own names, all kept: the properties `guid`, `deviceName`, `actionType`,
//! `typeFilterNames`, `typeFilterKeys`, `destChoices`, `paneKey`, the signals `deviceChanged`,
//! `filtersChanged`, `paneChanged` and the slots `setDevice`, `setActionFilters`, `reload`,
//! `canDelete`, `deleteAction` (the pane's input is not deleted), `deleteActions`,
//! `keyForDeviceIndex` and `commitPane` (tells the other views the input changed).
//!
//! The page's rules are [`HardwarePage`]; its Python side is one backend object per model
//! (`gremlin.ui.rust_install._HardwareBackend`, made by the factory installed with
//! `set_hardware_backend`). The program's notices (profile, modes, what can be sent, input
//! changes, the module store's held changes, device changes, the config) reach the model through
//! `_onNotice`, sent by the one C++ list of live page models (`binding_pages.cpp`): at once on the
//! Qt thread, queued from any other. A notice that arrives while the page's own step runs is
//! skipped silently, as Python's `_writing` / store-writing guards did.
//!
//! `signal.inputItemChanged.emit(index)` is sent in its place in the page's stream (the page
//! signal `_emitInputItemChanged`, the index read from a queue the backend filled); this model's
//! own listener ignores it while it emits (Python's `_announcing`).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// the hand-written FFI calls are the C++ helpers (no pointers cross into Rust).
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

        include!("gremlin_ui/src/control_layout_model.cxxqt.h");
        type ControlLayoutModel = crate::control_layout_model::qobject::ControlLayoutModel;

        include!("gremlin_ui_binding_pages.h");

        /// Lists a page model so the program's notices reach it (`_onNotice`).
        #[cxx_name = "gremlin_ui_layout_register"]
        fn layout_register(model: &ControlLayoutModel);

        /// Calls `_onNotice(what, a, b)` on every listed model: at once on the models' thread,
        /// queued from any other.
        #[cxx_name = "gremlin_ui_layout_deliver"]
        fn layout_deliver(what: &QString, a: &QString, b: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = ControlLayoutModel]
        #[qml_element]
        #[qproperty(QString, guid, READ = get_guid, WRITE = set_guid, NOTIFY = device_changed)]
        #[qproperty(QString, device_name, READ = get_device_name, WRITE = set_device_name, NOTIFY = device_changed)]
        #[qproperty(QString, action_type, READ = get_action_type, NOTIFY = filters_changed)]
        #[qproperty(QList_QVariant, type_filter_names, READ = get_type_filter_names, CONSTANT)]
        #[qproperty(QList_QVariant, type_filter_keys, READ = get_type_filter_keys, CONSTANT)]
        #[qproperty(QList_QVariant, dest_choices, READ = get_dest_choices, NOTIFY = filters_changed)]
        #[qproperty(QString, pane_key, READ = get_pane_key, NOTIFY = pane_changed)]
        type HardwareLayoutModel = super::HardwareLayoutModelRust;

        #[qsignal]
        fn device_changed(self: Pin<&mut HardwareLayoutModel>);
        #[qsignal]
        fn filters_changed(self: Pin<&mut HardwareLayoutModel>);
        #[qsignal]
        fn pane_changed(self: Pin<&mut HardwareLayoutModel>);

        fn get_guid(self: &HardwareLayoutModel) -> QString;
        fn set_guid(self: Pin<&mut HardwareLayoutModel>, guid: &QString);
        fn get_device_name(self: &HardwareLayoutModel) -> QString;
        fn set_device_name(self: Pin<&mut HardwareLayoutModel>, name: &QString);
        fn get_action_type(self: &HardwareLayoutModel) -> QString;
        fn get_type_filter_names(self: &HardwareLayoutModel) -> QList_QVariant;
        fn get_type_filter_keys(self: &HardwareLayoutModel) -> QList_QVariant;
        fn get_dest_choices(self: &HardwareLayoutModel) -> QList_QVariant;
        fn get_pane_key(self: &HardwareLayoutModel) -> QString;

        #[qinvokable]
        fn reload(self: Pin<&mut HardwareLayoutModel>);
        #[qinvokable]
        fn set_device(self: Pin<&mut HardwareLayoutModel>, guid: &QString, device_name: &QString);
        #[qinvokable]
        fn set_action_filters(
            self: Pin<&mut HardwareLayoutModel>,
            type_key: &QString,
            dest: &QString,
        );
        #[qinvokable]
        fn can_delete(self: Pin<&mut HardwareLayoutModel>, parent_key: &QString) -> bool;
        #[qinvokable]
        fn delete_action(
            self: Pin<&mut HardwareLayoutModel>,
            parent_key: &QString,
            sequence_index: i32,
        ) -> bool;
        #[qinvokable]
        fn delete_actions(self: Pin<&mut HardwareLayoutModel>, parent_key: &QString) -> bool;
        #[qinvokable]
        fn key_for_device_index(self: Pin<&mut HardwareLayoutModel>, device_index: i32) -> QString;
        #[qinvokable]
        fn commit_pane(self: Pin<&mut HardwareLayoutModel>) -> i32;
        /// The Sensitivity window's write as one Undo step (see `apply_edit`).
        #[qinvokable]
        fn apply_edit(
            self: Pin<&mut HardwareLayoutModel>,
            parent_key: &QString,
            label: &QString,
        ) -> bool;
        /// The page's device uuid text.
        #[qinvokable]
        fn device_uuid(self: &HardwareLayoutModel) -> QString;
        /// The input of a parent key as JSON text (`{kind, id, choiceLabel}`), "" for none.
        #[qinvokable]
        fn item_info(self: &HardwareLayoutModel, parent_key: &QString) -> QString;
        /// Every input of the page in order, as a JSON list of `{kind, id, choiceLabel}`.
        #[qinvokable]
        fn ordered_items(self: &HardwareLayoutModel) -> QString;

        /// A notice from the program, by name (see the module doc); sent by the C++ list.
        #[qinvokable]
        #[cxx_name = "_onNotice"]
        fn on_notice(
            self: Pin<&mut HardwareLayoutModel>,
            what: &QString,
            first: &QString,
            second: &QString,
        );
        /// The page signal for an announced input: `signal.inputItemChanged.emit(index)`.
        #[qinvokable]
        #[cxx_name = "_emitInputItemChanged"]
        fn emit_input_item_changed(self: Pin<&mut HardwareLayoutModel>);
    }

    impl cxx_qt::Initialize for HardwareLayoutModel {}
}

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QVariant};

use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::hardware_layout::{HardwareBackend, HardwarePage, TYPE_FILTERS};
use crate::binding_pages::hardware_python::{make_backend, AnnouncedInputs, PyHardwareBackend};
use crate::binding_pages::qt_base::{BaseCall, Call, Driver, EventQueue, LayoutDriver, LayoutHost};
use crate::python::PyLayoutProfile;

type HardwareDriver = Driver<HardwarePage<PyHardwareBackend>>;

/// The Rust side of `HardwareLayoutModel`.
#[derive(Default)]
pub struct HardwareLayoutModelRust {
    driver: Option<Rc<HardwareDriver>>,
    /// The Python side of the program (`signal.inputItemChanged.emit`).
    host: Option<Arc<PyLayoutProfile>>,
    inputs: AnnouncedInputs,
    /// True while this model emits `inputItemChanged`: its own listener ignores it.
    announcing: Cell<bool>,
}

/// Calls the program's notice `what` on every page model (`_onNotice`).
pub fn notice(what: &str, first: &str, second: &str) {
    qobject::layout_deliver(
        &QString::from(what),
        &QString::from(first),
        &QString::from(second),
    );
}

impl cxx_qt::Initialize for qobject::HardwareLayoutModel {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::layout_register(Upcast::<qobject::ControlLayoutModel>::upcast(
            self.as_ref().get_ref(),
        ));
        // `__init__`: the page over its Python backend, its first rebuild through the base.
        let Some(backend) = make_backend() else {
            return;
        };
        let queue = EventQueue::new();
        let inputs: AnnouncedInputs = Rc::new(RefCell::new(VecDeque::new()));
        let host =
            crate::python::with_gil(|py| Arc::new(PyLayoutProfile::new(backend.clone_ref(py), "")));
        let page = HardwarePage::new(PyHardwareBackend::new(
            backend,
            queue.clone(),
            inputs.clone(),
        ));
        let driver = Rc::new(Driver::new(ControlLayout::new(page), queue));
        {
            let mut rust = self.as_mut().rust_mut();
            rust.driver = Some(driver.clone());
            rust.host = Some(host.clone());
            rust.inputs = inputs;
        }
        // The backend learns which model it serves (tests find the pane's shadow item).
        let address = std::ptr::from_ref::<Self>(&self) as usize;
        host.call("bind", (address,), (), |_| Ok(()));
        let layout_host: Arc<dyn LayoutHost> = host;
        let layout_driver: Rc<dyn LayoutDriver> = driver;
        base(self).install(layout_driver, layout_host);
    }
}

/// The base model of this one.
fn base(model: Pin<&mut qobject::HardwareLayoutModel>) -> Pin<&mut qobject::ControlLayoutModel> {
    Upcast::<qobject::ControlLayoutModel>::upcast_pin(model)
}

fn item_json(item: &crate::binding_pages::control_layout::Item) -> serde_json::Value {
    serde_json::json!({
        "kind": item.kind.name(),
        "id": item.id,
        "choiceLabel": item.choice_label,
    })
}

fn texts(items: impl IntoIterator<Item = String>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for item in items {
        list.append(QVariant::from(&QString::from(item.as_str())));
    }
    list
}

impl qobject::HardwareLayoutModel {
    /// A read of the engine (`None`: no backend, or a step is running).
    fn read<R>(
        &self,
        f: impl FnOnce(&ControlLayout<HardwarePage<PyHardwareBackend>>) -> R,
    ) -> Option<R> {
        self.rust().driver.as_ref().and_then(|d| d.read(f))
    }

    /// `f` as one step of the page (the slot's name for the log); the base's sink sends the
    /// stream. `None`: no backend, or skipped (a step was running).
    fn step<R>(
        self: Pin<&mut Self>,
        slot: &'static str,
        kind: Call,
        f: impl FnOnce(&mut ControlLayout<HardwarePage<PyHardwareBackend>>) -> R,
    ) -> Option<R> {
        let driver = self.rust().driver.clone()?;
        let mut sink = base(self).sink();
        driver.step(slot, kind, &mut sink, f)
    }

    fn get_guid(&self) -> QString {
        QString::from(
            self.read(|e| e.page.store.guid.clone())
                .unwrap_or_default()
                .as_str(),
        )
    }
    fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let name = self
            .read(|e| e.page.store.device_name.clone())
            .unwrap_or_default();
        self.apply_device(&guid.to_string(), &name);
    }
    fn get_device_name(&self) -> QString {
        QString::from(
            self.read(|e| e.page.store.device_name.clone())
                .unwrap_or_default()
                .as_str(),
        )
    }
    fn set_device_name(self: Pin<&mut Self>, name: &QString) {
        let guid = self.read(|e| e.page.store.guid.clone()).unwrap_or_default();
        self.apply_device(&guid, &name.to_string());
    }
    fn get_action_type(&self) -> QString {
        QString::from(
            self.read(|e| e.page.action_type().to_owned())
                .unwrap_or_else(|| "all".to_owned())
                .as_str(),
        )
    }
    fn get_type_filter_names(&self) -> QList<QVariant> {
        texts(
            self.read(|e| e.page.b.type_filter_names())
                .unwrap_or_default(),
        )
    }
    fn get_type_filter_keys(&self) -> QList<QVariant> {
        texts(TYPE_FILTERS.iter().map(|(key, _)| (*key).to_owned()))
    }
    fn get_dest_choices(&self) -> QList<QVariant> {
        texts(
            self.read(|e| e.page.dest_choices().to_vec())
                .unwrap_or_else(|| vec!["All devices".to_owned()]),
        )
    }
    fn get_pane_key(&self) -> QString {
        QString::from(
            self.read(|e| e.pane_key_property())
                .unwrap_or_default()
                .as_str(),
        )
    }

    /// `setDevice`.
    fn apply_device(self: Pin<&mut Self>, guid: &str, device_name: &str) {
        self.step("setDevice", Call::Slot, |e| e.set_device(guid, device_name));
    }

    fn set_device(self: Pin<&mut Self>, guid: &QString, device_name: &QString) {
        self.apply_device(&guid.to_string(), &device_name.to_string());
    }

    fn reload(self: Pin<&mut Self>) {
        self.step("reload", Call::Slot, |e| e.reload());
    }

    fn set_action_filters(self: Pin<&mut Self>, type_key: &QString, dest: &QString) {
        let (type_key, dest) = (type_key.to_string(), dest.to_string());
        self.step("setActionFilters", Call::Slot, |e| {
            e.set_action_filters(&type_key, &dest);
        });
    }

    fn can_delete(self: Pin<&mut Self>, parent_key: &QString) -> bool {
        let key = parent_key.to_string();
        self.step("canDelete", Call::Slot, |e| e.can_delete(&key))
            .unwrap_or(true)
    }

    fn delete_action(self: Pin<&mut Self>, parent_key: &QString, sequence_index: i32) -> bool {
        let key = parent_key.to_string();
        self.slot("deleteAction", false, |e| {
            e.delete_action_guarded(&key, i64::from(sequence_index))
        })
    }

    fn delete_actions(self: Pin<&mut Self>, parent_key: &QString) -> bool {
        let key = parent_key.to_string();
        self.slot("deleteActions", false, |e| e.delete_actions(&key))
    }

    fn key_for_device_index(self: Pin<&mut Self>, device_index: i32) -> QString {
        QString::from(
            self.step("keyForDeviceIndex", Call::Slot, |e| {
                e.key_for_device_index(i64::from(device_index))
            })
            .unwrap_or_default()
            .as_str(),
        )
    }

    fn apply_edit(self: Pin<&mut Self>, parent_key: &QString, label: &QString) -> bool {
        let (key, label) = (parent_key.to_string(), label.to_string());
        self.slot("applyEdit", false, |e| e.apply_edit(&key, &label))
    }

    fn device_uuid(&self) -> QString {
        QString::from(
            self.read(|e| e.page.store.device_uuid(&e.page.b))
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn item_info(&self, parent_key: &QString) -> QString {
        let key = parent_key.to_string();
        let text = self
            .read(|e| e.item_for(&key).map(|i| item_json(&i)))
            .flatten()
            .map(|v| v.to_string())
            .unwrap_or_default();
        QString::from(text.as_str())
    }

    fn ordered_items(&self) -> QString {
        let items = self
            .read(|e| {
                e.page
                    .store
                    .ordered()
                    .iter()
                    .map(item_json)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        QString::from(serde_json::Value::Array(items).to_string().as_str())
    }

    fn commit_pane(self: Pin<&mut Self>) -> i32 {
        let index = self.slot("commitPane", 0, |e| e.commit_pane_announced());
        i32::try_from(index).unwrap_or(0)
    }

    /// A slot that may raise: logged, the default returned (see `Driver::slot`).
    fn slot<T>(
        self: Pin<&mut Self>,
        name: &'static str,
        default: T,
        f: impl FnOnce(
            &mut ControlLayout<HardwarePage<PyHardwareBackend>>,
        ) -> crate::binding_pages::control_layout::Res<T>,
    ) -> T {
        let Some(driver) = self.rust().driver.clone() else {
            return default;
        };
        let mut sink = base(self).sink();
        driver.slot(name, &mut sink, default, f)
    }

    fn on_notice(self: Pin<&mut Self>, what: &QString, first: &QString, second: &QString) {
        let (first, second) = (first.to_string(), second.to_string());
        match what.to_string().as_str() {
            "profile" => {
                base(self).call(BaseCall::OnProfile);
            }
            "modeRenamed" => {
                base(self).call(BaseCall::OnModeRenamed(first, second));
            }
            "modeDeleted" => {
                base(self).call(BaseCall::OnModeDeleted(first));
            }
            "cantSend" => {
                base(self).call(BaseCall::OnCantSend);
            }
            "config" => {
                self.step("reload", Call::Notice, |e| e.reload());
            }
            "devices" => {
                self.step("_on_devices_changed", Call::Notice, |e| {
                    e.on_devices_changed();
                });
            }
            "input" => {
                if !self.rust().announcing.get() {
                    self.step("_on_input_changed", Call::Notice, |e| e.on_input_changed());
                }
            }
            "pending" => {
                self.step("_on_pending", Call::Notice, |e| {
                    e.on_pending(&first, &second)
                });
            }
            other if other.starts_with("osc") => {}
            other => log::error!("Device Bindings page: unknown notice {other}"),
        }
    }

    fn emit_input_item_changed(self: Pin<&mut Self>) {
        let index = self.rust().inputs.borrow_mut().pop_front();
        let (Some(index), Some(host)) = (index, self.rust().host.clone()) else {
            return;
        };
        let rust = self.rust();
        rust.announcing.set(true);
        host.call("input_item_changed", (index,), (), |_| Ok(()));
        rust.announcing.set(false);
    }
}
