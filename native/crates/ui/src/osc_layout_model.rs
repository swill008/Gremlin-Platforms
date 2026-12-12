// SPDX-License-Identifier: GPL-3.0-only

//! `OscLayoutModel`: the OSC page's row model (09 S122, S134, S141, S145-S164; moved from
//! `gremlin/ui/osc_layout.py`), made by QML (`OscLayoutModel {}`, `import Gremlin.Backend`). A
//! subclass of [`ControlLayoutModel`](crate::control_layout_model): the roles, rows, Undo, the
//! pane and the 30 base slots are the base's; this file adds the page's own names, all kept.
//!
//! The page's rules are [`OscPage`]; its Python side is one backend object per model
//! (`gremlin.ui.rust_install._OscLayoutBackend`, made by the factory installed with
//! `set_osc_layout_backend`). The program's notices reach the model through `_onNotice`, sent by
//! the one C++ list of live page models: at once on the Qt thread, queued from any other. An OSC
//! notice that arrives while the page's own step runs (its write made Python's signal fire) is
//! kept for the page to run nested in the step; the other notices that arrive then are
//! skipped silently, as Python's `_writing` guards did.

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
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;

        include!("gremlin_ui/src/control_layout_model.cxxqt.h");
        type ControlLayoutModel = crate::control_layout_model::qobject::ControlLayoutModel;

        include!("gremlin_ui_binding_pages.h");

        /// Lists a page model so the program's notices reach it (`_onNotice`).
        #[cxx_name = "gremlin_ui_osc_layout_register"]
        fn osc_layout_register(model: &ControlLayoutModel);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[base = ControlLayoutModel]
        #[qml_element]
        #[qproperty(QString, feedback_message, READ = get_feedback_message, NOTIFY = feedback_message_changed)]
        #[qproperty(QMap_QString_QVariant, feedback_editor, READ = get_feedback_editor, NOTIFY = feedback_editor_changed)]
        #[qproperty(i32, stamp, READ = get_stamp, NOTIFY = stamp_changed)]
        type OscLayoutModel = super::OscLayoutModelRust;

        #[qsignal]
        fn feedback_message_changed(self: Pin<&mut OscLayoutModel>);
        #[qsignal]
        fn feedback_editor_changed(self: Pin<&mut OscLayoutModel>);
        #[qsignal]
        fn stamp_changed(self: Pin<&mut OscLayoutModel>);
        #[qsignal]
        fn follow_input(self: Pin<&mut OscLayoutModel>, key: &QString);

        fn get_feedback_message(self: &OscLayoutModel) -> QString;
        fn get_feedback_editor(self: &OscLayoutModel) -> QMap_QString_QVariant;
        fn get_stamp(self: &OscLayoutModel) -> i32;

        #[qinvokable]
        fn undo(self: Pin<&mut OscLayoutModel>);
        #[qinvokable]
        fn redo(self: Pin<&mut OscLayoutModel>);
        #[qinvokable]
        fn last_seen_text(self: &OscLayoutModel, at: f64) -> QString;
        #[qinvokable]
        fn key_of_uid(self: Pin<&mut OscLayoutModel>, uid: &QString) -> QString;
        #[qinvokable]
        fn address_of(self: Pin<&mut OscLayoutModel>, key: &QString) -> QString;
        #[qinvokable]
        fn kind_of(self: Pin<&mut OscLayoutModel>, key: &QString) -> QString;
        #[qinvokable]
        fn send_test(self: Pin<&mut OscLayoutModel>, key: &QString, kind: &QString, value: f64)
            -> bool;
        #[qinvokable]
        fn change_address(
            self: Pin<&mut OscLayoutModel>,
            key: &QString,
            address: &QString,
        ) -> QString;
        #[qinvokable]
        fn edit_settings_for(self: Pin<&mut OscLayoutModel>, keys: &QStringList)
            -> QMap_QString_QVariant;
        #[qinvokable]
        fn apply_settings(
            self: Pin<&mut OscLayoutModel>,
            keys: &QStringList,
            changed: &QMap_QString_QVariant,
        ) -> QString;
        #[qinvokable]
        fn set_inverted(self: Pin<&mut OscLayoutModel>, key: &QString, on: bool) -> bool;
        #[qinvokable]
        fn copy_for_companion(self: Pin<&mut OscLayoutModel>, key: &QString) -> QString;
        #[qinvokable]
        fn clear_all(self: Pin<&mut OscLayoutModel>);
        #[qinvokable]
        fn set_patterns_only(self: Pin<&mut OscLayoutModel>, on: bool);
        #[qinvokable]
        fn matches_seen(self: Pin<&mut OscLayoutModel>, address: &QString) -> i32;
        #[qinvokable]
        fn address_error(self: Pin<&mut OscLayoutModel>, address: &QVariant) -> QString;
        #[qinvokable]
        fn is_feedback_key(self: &OscLayoutModel, key: &QString) -> bool;
        #[qinvokable]
        fn add_feedback(self: Pin<&mut OscLayoutModel>, parent: &QString) -> QString;
        #[qinvokable]
        fn add_companion_feedback(
            self: Pin<&mut OscLayoutModel>,
            parent: &QString,
            kind: &QString,
        ) -> QString;
        #[qinvokable]
        fn set_feedback_enabled(self: Pin<&mut OscLayoutModel>, key: &QString, on: bool) -> bool;
        #[qinvokable]
        fn duplicate_feedback(self: Pin<&mut OscLayoutModel>, key: &QString) -> QString;
        #[qinvokable]
        fn delete_feedback(self: Pin<&mut OscLayoutModel>, key: &QString) -> bool;
        #[qinvokable]
        fn begin_feedback(self: Pin<&mut OscLayoutModel>, key: &QString) -> QMap_QString_QVariant;
        #[qinvokable]
        fn set_feedback_field(
            self: Pin<&mut OscLayoutModel>,
            name: &QString,
            value: &QVariant,
        ) -> QString;
        #[qinvokable]
        fn feedback_dirty(self: Pin<&mut OscLayoutModel>) -> bool;
        #[qinvokable]
        fn commit_feedback(self: Pin<&mut OscLayoutModel>) -> bool;
        #[qinvokable]
        fn discard_feedback(self: Pin<&mut OscLayoutModel>);
        #[qinvokable]
        fn end_feedback(self: Pin<&mut OscLayoutModel>);
        #[qinvokable]
        fn kind_at(self: &OscLayoutModel, index: i32) -> QString;
        #[qinvokable]
        fn value_at(self: &OscLayoutModel, index: i32) -> f64;

        /// A notice from the program, by name (see the module doc); sent by the C++ list.
        #[qinvokable]
        #[cxx_name = "_onNotice"]
        fn on_notice(
            self: Pin<&mut OscLayoutModel>,
            what: &QString,
            first: &QString,
            second: &QString,
        );
        /// The page signal for `followInput(key)`: the key is read from the queue.
        #[qinvokable]
        #[cxx_name = "_emitFollowInput"]
        fn emit_follow_input(self: Pin<&mut OscLayoutModel>);
    }

    impl cxx_qt::Initialize for OscLayoutModel {}
}

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use cxx_qt::casting::Upcast;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QList, QString, QVariant};
use serde_json::{json, Value};

use crate::binding_pages::control_layout::{ControlLayout, Res};
use crate::binding_pages::osc_layout::{truthy, OscBackend, OscNotice, OscPage};
use crate::binding_pages::osc_python::{make_backend, OscNotices, PyOscBackend, FOLLOW};
use crate::binding_pages::qt_base::{BaseCall, Call, Driver, EventQueue, LayoutDriver, LayoutHost};
use crate::device_library_model::{json_map, json_of, map_value, VariantMap};
use crate::osc_feedback_window::Arg;
use crate::python::PyLayoutProfile;

type OscDriver = Driver<OscPage<PyOscBackend>>;
type Engine = ControlLayout<OscPage<PyOscBackend>>;

/// The Rust side of `OscLayoutModel`.
#[derive(Default)]
pub struct OscLayoutModelRust {
    driver: Option<Rc<OscDriver>>,
    notices: Option<OscNotices>,
}

impl cxx_qt::Initialize for qobject::OscLayoutModel {
    fn initialize(mut self: Pin<&mut Self>) {
        qobject::osc_layout_register(Upcast::<qobject::ControlLayoutModel>::upcast(
            self.as_ref().get_ref(),
        ));
        // `__init__`: the page over its Python backend, its first rebuild through the base.
        let Some(backend) = make_backend() else {
            return;
        };
        let queue = EventQueue::new();
        let notices: OscNotices = Rc::new(RefCell::new(Vec::new()));
        let host = crate::python::with_gil(|py| {
            Arc::new(PyLayoutProfile::new(
                backend.clone_ref(py),
                crate::binding_pages::osc_layout::OSC_DEVICE_UUID,
            ))
        });
        let page = OscPage::new(PyOscBackend::new(backend, queue.clone(), notices.clone()));
        let driver = Rc::new(Driver::new(ControlLayout::new(page), queue));
        {
            let mut rust = self.as_mut().rust_mut();
            rust.driver = Some(driver.clone());
            rust.notices = Some(notices);
        }
        let address = std::ptr::from_ref::<Self>(&self) as usize;
        host.call("bind", (address,), (), |_| Ok(()));
        let layout_host: Arc<dyn LayoutHost> = host;
        let layout_driver: Rc<dyn LayoutDriver> = driver;
        base(self).install(layout_driver, layout_host);
    }
}

fn base(model: Pin<&mut qobject::OscLayoutModel>) -> Pin<&mut qobject::ControlLayoutModel> {
    Upcast::<qobject::ControlLayoutModel>::upcast_pin(model)
}

fn q(text: &str) -> QString {
    QString::from(text)
}

fn strings_of(list: &cxx_qt_lib::QStringList) -> Vec<String> {
    QList::<QString>::from(list)
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// QML's value as the rules read it: Python's `str(value)` and `bool(value)`.
fn arg_of(variant: &QVariant) -> Arg {
    let value = json_of(variant);
    Arg {
        text: crate::py_value::py_str(&value),
        truthy: truthy(Some(&value)),
    }
}

impl qobject::OscLayoutModel {
    fn read<R>(&self, f: impl FnOnce(&Engine) -> R) -> Option<R> {
        self.rust().driver.as_ref().and_then(|d| d.read(f))
    }

    fn step<R>(
        self: Pin<&mut Self>,
        slot: &'static str,
        kind: Call,
        f: impl FnOnce(&mut Engine) -> R,
    ) -> Option<R> {
        let driver = self.rust().driver.clone()?;
        let mut sink = base(self).sink();
        driver.step(slot, kind, &mut sink, f)
    }

    /// A slot that may raise: logged, the default returned (see `Driver::slot`).
    fn slot<T>(
        self: Pin<&mut Self>,
        name: &'static str,
        default: T,
        f: impl FnOnce(&mut Engine) -> Res<T>,
    ) -> T {
        let Some(driver) = self.rust().driver.clone() else {
            return default;
        };
        let mut sink = base(self).sink();
        driver.slot(name, &mut sink, default, f)
    }

    fn get_feedback_message(&self) -> QString {
        q(self
            .read(|e| e.page.feedback_message().to_owned())
            .unwrap_or_default()
            .as_str())
    }
    fn get_feedback_editor(&self) -> VariantMap {
        self.read(|e| map_value(&e.page.editor_full()))
            .unwrap_or_default()
    }
    fn get_stamp(&self) -> i32 {
        self.read(|e| e.page.stamp()).map_or(0, |s| s as i32)
    }

    fn undo(self: Pin<&mut Self>) {
        self.slot("undo", (), |e| e.osc_undo());
    }
    fn redo(self: Pin<&mut Self>) {
        self.slot("redo", (), |e| e.osc_redo());
    }
    fn last_seen_text(&self, at: f64) -> QString {
        q(self
            .read(|e| crate::binding_pages::osc_layout::last_seen_text(at, e.page.b.now()))
            .unwrap_or_default()
            .as_str())
    }
    fn key_of_uid(self: Pin<&mut Self>, uid: &QString) -> QString {
        let uid = uid.to_string();
        q(self
            .step("keyOfUid", Call::Slot, |e| e.key_of_uid(&uid))
            .unwrap_or_default()
            .as_str())
    }
    fn address_of(self: Pin<&mut Self>, key: &QString) -> QString {
        let key = key.to_string();
        q(self
            .step("addressOf", Call::Slot, |e| e.address_of(&key))
            .unwrap_or_default()
            .as_str())
    }
    fn kind_of(self: Pin<&mut Self>, key: &QString) -> QString {
        let key = key.to_string();
        q(self
            .step("kindOf", Call::Slot, |e| e.kind_of(&key))
            .unwrap_or_default()
            .as_str())
    }
    fn send_test(self: Pin<&mut Self>, key: &QString, kind: &QString, value: f64) -> bool {
        let (key, kind) = (key.to_string(), kind.to_string());
        self.step("sendTest", Call::Slot, |e| e.send_test(&key, &kind, value))
            .unwrap_or(false)
    }
    fn change_address(self: Pin<&mut Self>, key: &QString, address: &QString) -> QString {
        let (key, address) = (key.to_string(), address.to_string());
        q(self
            .slot("changeAddress", String::new(), |e| {
                e.change_address(&key, &address)
            })
            .as_str())
    }
    fn edit_settings_for(self: Pin<&mut Self>, keys: &cxx_qt_lib::QStringList) -> VariantMap {
        let keys = strings_of(keys);
        self.step("editSettingsFor", Call::Slot, |e| {
            map_value(&e.edit_settings_for(&keys))
        })
        .unwrap_or_default()
    }
    fn apply_settings(
        self: Pin<&mut Self>,
        keys: &cxx_qt_lib::QStringList,
        changed: &VariantMap,
    ) -> QString {
        let keys = strings_of(keys);
        let changed = json_map(changed);
        q(self
            .slot("applySettings", String::new(), |e| {
                e.apply_settings(&keys, &changed)
            })
            .as_str())
    }
    fn set_inverted(self: Pin<&mut Self>, key: &QString, on: bool) -> bool {
        let key = key.to_string();
        self.slot("setInverted", false, |e| e.set_inverted(&key, on))
    }
    fn copy_for_companion(self: Pin<&mut Self>, key: &QString) -> QString {
        let key = key.to_string();
        q(self
            .step("copyForCompanion", Call::Slot, |e| e.copy_for_companion(&key))
            .unwrap_or_default()
            .as_str())
    }
    fn clear_all(self: Pin<&mut Self>) {
        self.slot("clearAll", (), |e| e.clear_all());
    }
    fn set_patterns_only(self: Pin<&mut Self>, on: bool) {
        self.step("setPatternsOnly", Call::Slot, |e| e.set_patterns_only(on));
    }
    fn matches_seen(self: Pin<&mut Self>, address: &QString) -> i32 {
        let address = address.to_string();
        self.step("matchesSeen", Call::Slot, |e| e.matches_seen(&address))
            .map_or(0, |n| n as i32)
    }
    fn address_error(self: Pin<&mut Self>, address: &QVariant) -> QString {
        let arg = arg_of(address);
        q(self
            .step("addressError", Call::Slot, |e| e.address_error(&arg))
            .unwrap_or_default()
            .as_str())
    }
    fn is_feedback_key(&self, key: &QString) -> bool {
        crate::binding_pages::osc_layout::feedback_id(&key.to_string()) != ""
    }
    fn add_feedback(self: Pin<&mut Self>, parent: &QString) -> QString {
        let parent = parent.to_string();
        q(self
            .slot("addFeedback", String::new(), |e| e.add_feedback(&parent))
            .as_str())
    }
    fn add_companion_feedback(self: Pin<&mut Self>, parent: &QString, kind: &QString) -> QString {
        let (parent, kind) = (parent.to_string(), kind.to_string());
        q(self
            .slot("addCompanionFeedback", String::new(), |e| {
                e.add_companion_feedback(&parent, &kind)
            })
            .as_str())
    }
    fn set_feedback_enabled(self: Pin<&mut Self>, key: &QString, on: bool) -> bool {
        let key = key.to_string();
        self.slot("setFeedbackEnabled", false, |e| {
            e.set_feedback_enabled(&key, on)
        })
    }
    fn duplicate_feedback(self: Pin<&mut Self>, key: &QString) -> QString {
        let key = key.to_string();
        q(self
            .slot("duplicateFeedback", String::new(), |e| {
                e.duplicate_feedback(&key)
            })
            .as_str())
    }
    fn delete_feedback(self: Pin<&mut Self>, key: &QString) -> bool {
        let key = key.to_string();
        self.slot("deleteFeedback", false, |e| e.delete_feedback(&key))
    }
    fn begin_feedback(self: Pin<&mut Self>, key: &QString) -> VariantMap {
        let key = key.to_string();
        self.step("beginFeedback", Call::Slot, |e| {
            map_value(&{
                let mut v = e.begin_feedback(&key);
                if let Some(o) = v.as_object_mut() {
                    if !o.is_empty() {
                        o.insert("choices".into(), e.page.choices_json());
                    }
                }
                v
            })
        })
        .unwrap_or_default()
    }
    fn set_feedback_field(self: Pin<&mut Self>, name: &QString, value: &QVariant) -> QString {
        let (name, arg) = (name.to_string(), arg_of(value));
        let Some(driver) = self.rust().driver.clone() else {
            return QString::default();
        };
        let mut sink = base(self).sink();
        // `int()` of a non-finite number raises: logged in its place, "" returned.
        let queue_line = RefCell::new(None::<String>);
        let out = driver.step("setFeedbackField", Call::Slot, &mut sink, |e| {
            match e.set_feedback_field(&name, &arg) {
                Ok(why) => why,
                Err(r) => {
                    *queue_line.borrow_mut() =
                        Some(format!("setFeedbackField raised: {}: {}", r.kind, r.message));
                    String::new()
                }
            }
        });
        if let Some(line) = queue_line.into_inner() {
            log::error!("{line}");
        }
        q(out.unwrap_or_default().as_str())
    }
    fn feedback_dirty(self: Pin<&mut Self>) -> bool {
        self.step("feedbackDirty", Call::Slot, |e| e.feedback_dirty())
            .unwrap_or(false)
    }
    fn commit_feedback(self: Pin<&mut Self>) -> bool {
        self.slot("commitFeedback", false, |e| e.commit_feedback())
    }
    fn discard_feedback(self: Pin<&mut Self>) {
        self.step("discardFeedback", Call::Slot, |e| e.discard_feedback());
    }
    fn end_feedback(self: Pin<&mut Self>) {
        self.step("endFeedback", Call::Slot, |e| e.end_feedback());
    }
    fn kind_at(&self, index: i32) -> QString {
        q(self
            .read(|e| e.page.kind_at(i64::from(index)))
            .unwrap_or_default()
            .as_str())
    }
    fn value_at(&self, index: i32) -> f64 {
        self.read(|e| e.page.value_at(i64::from(index)))
            .unwrap_or(0.0)
    }

    /// An OSC notice: run now, or (a step is running: the page's own call made it) kept for the
    /// page to run nested in the step.
    fn osc_notice(self: Pin<&mut Self>, notice: OscNotice) {
        let notices = self.rust().notices.clone();
        let (slot, n) = (notice_name(&notice), notice.clone());
        let ran = self.step(slot, Call::Notice, move |e| match n {
            OscNotice::Modified => e.on_osc_modified(),
            OscNotice::FeedbackChanged => e.on_feedback_changed(),
            OscNotice::LogicalChanged => e.on_logical_changed(),
            OscNotice::FileRead => e.on_file_read(),
            OscNotice::Live(uid) => e.on_live(&uid),
        });
        if ran.is_none() {
            if let Some(list) = notices {
                list.borrow_mut().push(notice);
            }
        }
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
            "oscModified" => self.osc_notice(OscNotice::Modified),
            "oscFeedback" => self.osc_notice(OscNotice::FeedbackChanged),
            "oscLogical" => self.osc_notice(OscNotice::LogicalChanged),
            "oscFileRead" => self.osc_notice(OscNotice::FileRead),
            "oscLive" => self.osc_notice(OscNotice::Live(first)),
            // The other pages' notices (config, devices, input, pending): not this page's.
            _ => {}
        }
    }

    fn emit_follow_input(mut self: Pin<&mut Self>) {
        if let Some(key) = FOLLOW.with(|f| f.borrow_mut().pop_front()) {
            self.as_mut().follow_input(&q(&key));
        }
    }
}

fn notice_name(notice: &OscNotice) -> &'static str {
    match notice {
        OscNotice::Modified => "_on_external",
        OscNotice::FeedbackChanged => "_on_feedback_changed",
        OscNotice::LogicalChanged => "_on_logical_changed",
        OscNotice::FileRead => "_on_file_read",
        OscNotice::Live(_) => "_on_live",
    }
}

#[allow(dead_code)]
fn unused() -> Value {
    json!(null)
}
