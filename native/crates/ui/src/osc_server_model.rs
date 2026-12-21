// SPDX-License-Identifier: GPL-3.0-only

//! `OscServerModel`: the Server section of OSC's Module Setup (09 S96, S97, S160), made by
//! QML (`OscServerModel {}`, `import Gremlin.Backend`). Moved from `gremlin/ui/osc_option.py`;
//! the rules are in [`crate::osc_server_window`]. OSC's file, discovery and the clipboard stay
//! with Python (`rust_install._OscServerBackend`); Python's `oscServerSettingsChanged`,
//! `oscDeviceReloaded` and `oscDevicesFound` signals reach every live model through
//! `gremlin_ui.osc_server_reload` and `osc_server_found` (queued: they often come from a
//! write the model itself is making).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qlist.h");
        type QList_QVariant = cxx_qt_lib::QList<cxx_qt_lib::QVariant>;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("gremlin_ui_osc.h");

        /// Lists a model (a number above 0, in creation order) for direct delivery
        /// (`osc_live.cpp`).
        #[cxx_name = "gremlin_ui_osc_server_register"]
        fn osc_server_register(model: &OscServerModel, id: u64);
        /// Calls model `id`'s `reload` (kind 0) or `refreshFound` (kind 1) now; false when this
        /// is not the models' thread.
        #[cxx_name = "gremlin_ui_osc_server_deliver"]
        fn osc_server_deliver(kind: i32, id: u64) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, enabled, READ = get_enabled, NOTIFY = changed)]
        #[qproperty(QString, host, READ = get_host, NOTIFY = changed)]
        #[qproperty(QString, port, READ = get_port, NOTIFY = changed)]
        #[qproperty(bool, autorelease_no_arg, READ = get_autorelease_no_arg, NOTIFY = changed)]
        #[qproperty(QString, autorelease_delay, READ = get_autorelease_delay, NOTIFY = changed)]
        #[qproperty(bool, pad_args, READ = get_pad_args, NOTIFY = changed)]
        #[qproperty(bool, output_enabled, READ = get_output_enabled, NOTIFY = changed)]
        #[qproperty(bool, reply_to_sender, READ = get_reply_to_sender, NOTIFY = changed)]
        #[qproperty(bool, announce, READ = get_announce, NOTIFY = changed)]
        #[qproperty(bool, find_devices, READ = get_find_devices, NOTIFY = changed)]
        #[qproperty(QString, message, READ = get_message, NOTIFY = message_changed)]
        #[qproperty(bool, message_failed, READ = get_message_failed, NOTIFY = message_changed)]
        #[qproperty(QList_QVariant, allow_senders, READ = get_allow_senders, NOTIFY = changed)]
        #[qproperty(QList_QVariant, targets, READ = get_targets, NOTIFY = changed)]
        #[qproperty(bool, discovery_available, READ = get_discovery_available, NOTIFY = changed)]
        #[qproperty(QList_QVariant, found_devices, READ = get_found_devices, NOTIFY = found_changed)]
        #[qproperty(QList_QVariant, pc_addresses, READ = get_pc_addresses, NOTIFY = pc_addresses_changed)]
        type OscServerModel = super::OscServerModelRust;

        #[qsignal]
        fn changed(self: Pin<&mut OscServerModel>);
        #[qsignal]
        fn message_changed(self: Pin<&mut OscServerModel>);
        #[qsignal]
        fn found_changed(self: Pin<&mut OscServerModel>);
        #[qsignal]
        fn pc_addresses_changed(self: Pin<&mut OscServerModel>);

        fn get_enabled(self: &OscServerModel) -> bool;
        fn get_host(self: &OscServerModel) -> QString;
        fn get_port(self: &OscServerModel) -> QString;
        fn get_autorelease_no_arg(self: &OscServerModel) -> bool;
        fn get_autorelease_delay(self: &OscServerModel) -> QString;
        fn get_pad_args(self: &OscServerModel) -> bool;
        fn get_output_enabled(self: &OscServerModel) -> bool;
        fn get_reply_to_sender(self: &OscServerModel) -> bool;
        fn get_announce(self: &OscServerModel) -> bool;
        fn get_find_devices(self: &OscServerModel) -> bool;
        fn get_message(self: &OscServerModel) -> QString;
        fn get_message_failed(self: &OscServerModel) -> bool;
        fn get_allow_senders(self: &OscServerModel) -> QList_QVariant;
        fn get_targets(self: &OscServerModel) -> QList_QVariant;
        fn get_discovery_available(self: &OscServerModel) -> bool;
        fn get_found_devices(self: &OscServerModel) -> QList_QVariant;
        fn get_pc_addresses(self: &OscServerModel) -> QList_QVariant;

        #[qinvokable]
        fn reload(self: Pin<&mut OscServerModel>);
        #[qinvokable]
        fn set_value(self: Pin<&mut OscServerModel>, key: &QString, value: &QVariant) -> bool;
        #[qinvokable]
        fn add_sender(self: Pin<&mut OscServerModel>, text: &QString) -> bool;
        #[qinvokable]
        fn remove_sender(self: Pin<&mut OscServerModel>, entry: &QString) -> bool;
        #[qinvokable]
        fn add_target(
            self: Pin<&mut OscServerModel>,
            name: &QString,
            host: &QString,
            port: &QVariant,
        ) -> bool;
        #[qinvokable]
        fn edit_target(
            self: Pin<&mut OscServerModel>,
            target_id: &QString,
            name: &QString,
            host: &QString,
            port: &QVariant,
        ) -> bool;
        #[qinvokable]
        fn remove_target(self: Pin<&mut OscServerModel>, target_id: &QString) -> bool;
        #[qinvokable]
        fn add_companion_target(self: Pin<&mut OscServerModel>) -> QString;
        #[qinvokable]
        fn refresh_found(self: Pin<&mut OscServerModel>);
        #[qinvokable]
        fn add_found_target(
            self: Pin<&mut OscServerModel>,
            name: &QString,
            host: &QString,
            port: &QVariant,
        ) -> bool;
        #[qinvokable]
        fn refresh_pc_addresses(self: Pin<&mut OscServerModel>);
        #[qinvokable]
        fn copy_text(self: Pin<&mut OscServerModel>, text: &QString) -> bool;
    }

    impl cxx_qt::Threading for OscServerModel {}
    impl cxx_qt::Initialize for OscServerModel {}
}

use std::cell::RefCell;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QMap, QMapPair_QString_QVariant, QString, QVariant};
use serde_json::Value;

use crate::osc_server_window::{self as win, Event, Server};
use crate::py_value::{is_held, plain_number};

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `OscServerModel`.
pub struct OscServerModelRust {
    st: Server,
    /// This model's number in [`LIVE`], [`MIDSTEP`] and the C++ registry.
    id: u64,
}

impl Default for OscServerModelRust {
    fn default() -> Self {
        Self {
            st: Server::default(),
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1,
        }
    }
}

static NEXT_ID: AtomicU64 = AtomicU64::new(0);

type Live = Vec<(u64, cxx_qt::CxxQtThread<qobject::OscServerModel>)>;

/// Handles to the models that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Live> = Mutex::new(Vec::new());

thread_local! {
    /// The models in the middle of a step on this thread, outermost first. A step calls into
    /// Python, whose signal handlers run inside the call: the notice for the model that made
    /// the call waits in [`PENDING`], and that model runs it right after the call.
    static MIDSTEP: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<Vec<win::Notice>> = const { RefCell::new(Vec::new()) };
    /// Notices for models that were mid-step but not the one that made the call: each gets
    /// them as it leaves its step.
    static OTHERS: RefCell<Vec<(u64, win::Notice)>> = const { RefCell::new(Vec::new()) };
}

/// Marks a model as in the middle of a step until dropped.
struct Midstep;

impl Midstep {
    fn enter(id: u64) -> Midstep {
        MIDSTEP.with(|m| m.borrow_mut().push(id));
        Midstep
    }
}

impl Drop for Midstep {
    fn drop(&mut self) {
        MIDSTEP.with(|m| m.borrow_mut().pop());
    }
}

fn writer() -> u64 {
    MIDSTEP.with(|m| m.borrow().last().copied().unwrap_or(0))
}

/// The notices that came in during the call that just ended (for the model that made it).
pub fn take_notices() -> Vec<win::Notice> {
    PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()))
}

/// The notice reaches every model whose number passes `which`, in the order they were made:
/// on the Qt thread each takes it in the call; a model in the middle of a step gets it as it
/// leaves that step; from another thread it is queued to the model's thread.
fn fan_out(notice: win::Notice, which: impl Fn(u64) -> bool) {
    let models: Live = LIVE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mid = MIDSTEP.with(|m| m.borrow().clone());
    for (id, handle) in models {
        if !which(id) {
            continue;
        }
        if mid.contains(&id) {
            OTHERS.with(|o| o.borrow_mut().push((id, notice)));
            continue;
        }
        let kind = i32::from(notice == win::Notice::Found);
        if !qobject::osc_server_deliver(kind, id) {
            let _ = match notice {
                win::Notice::Reload => handle.queue(|model| model.reload()),
                win::Notice::Found => handle.queue(|model| model.refresh_found()),
            };
        }
    }
}

/// A notice from the program. While a model is in a call into the program it takes the notice right
/// after the call and the others hear it around that (`notice_start`, `notice_done`); with
/// no model mid-step every model takes it now.
fn notify(notice: win::Notice) {
    if writer() == 0 {
        fan_out(notice, |_| true);
    } else {
        PENDING.with(|p| p.borrow_mut().push(notice));
    }
}

/// Python's `oscServerSettingsChanged` / `oscDeviceReloaded`: every model reads OSC's file again.
pub fn reload_all() {
    notify(win::Notice::Reload);
}

/// Python's `oscDevicesFound`: every model reads the found list again.
pub fn found_all() {
    notify(win::Notice::Found);
}

impl cxx_qt::Initialize for qobject::OscServerModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let id = self.id;
        if let Some(be) = win::backend() {
            let st = {
                let _mid = Midstep::enter(id);
                Server::new(be.as_ref())
            };
            take_notices();
            self.as_mut().rust_mut().st = st;
        }
        qobject::osc_server_register(&self, id);
        let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
        live.push((id, self.qt_thread()));
    }
}

fn text_of(v: &QVariant) -> String {
    match v.type_name() {
        "bool" => if v.value_or_default::<bool>() {
            "True"
        } else {
            "False"
        }
        .to_owned(),
        "int" => v.value_or_default::<i32>().to_string(),
        "qlonglong" => v.value_or_default::<i64>().to_string(),
        "double" => {
            let d = v.value_or_default::<f64>();
            if d.fract() == 0.0 && d.abs() < 1e16 {
                format!("{d:.1}")
            } else {
                d.to_string()
            }
        }
        "QString" => v.value_or_default::<QString>().to_string(),
        _ => String::new(),
    }
}

/// `bool()` of a `QVariant`; takes no JSON, so `json_value::truthy` (the JSON rule) does not apply.
fn truthy(v: &QVariant) -> bool {
    match v.type_name() {
        "bool" => v.value_or_default::<bool>(),
        "int" => v.value_or_default::<i32>() != 0,
        "qlonglong" => v.value_or_default::<i64>() != 0,
        "double" => v.value_or_default::<f64>() != 0.0,
        "QString" => !v.value_or_default::<QString>().to_string().is_empty(),
        _ => false,
    }
}

fn variant_of(value: &Value) -> QVariant {
    match value {
        Value::Null => QVariant::default(),
        Value::Bool(b) => QVariant::from(b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => match i32::try_from(i) {
                Ok(small) => QVariant::from(&small),
                Err(_) => QVariant::from(&i),
            },
            None => QVariant::from(&n.as_f64().unwrap_or(0.0)),
        },
        // A held wide int or non-finite float: a number for QML.
        Value::String(s) if is_held(s) => QVariant::from(&plain_number(value).unwrap_or(0.0)),
        Value::String(s) => QVariant::from(&QString::from(s.as_str())),
        Value::Array(items) => {
            let mut list = QList::<QVariant>::default();
            for item in items {
                list.append(variant_of(item));
            }
            QVariant::from(&list)
        }
        Value::Object(map) => {
            let mut out = VariantMap::default();
            for (key, value) in map {
                out.insert(QString::from(key.as_str()), variant_of(value));
            }
            QVariant::from(&out)
        }
    }
}

fn list_of(values: Vec<Value>) -> QList<QVariant> {
    let mut list = QList::<QVariant>::default();
    for v in &values {
        list.append(variant_of(v));
    }
    list
}

impl qobject::OscServerModel {
    fn get_enabled(&self) -> bool {
        self.st.flag("enabled")
    }
    fn get_host(&self) -> QString {
        QString::from(self.st.host().as_str())
    }
    fn get_port(&self) -> QString {
        QString::from(self.st.text("port").as_str())
    }
    fn get_autorelease_no_arg(&self) -> bool {
        self.st.flag("autorelease_no_arg")
    }
    fn get_autorelease_delay(&self) -> QString {
        QString::from(self.st.text("autorelease_delay_ms").as_str())
    }
    fn get_pad_args(&self) -> bool {
        self.st.flag("pad_args")
    }
    fn get_output_enabled(&self) -> bool {
        self.st.flag("output_enabled")
    }
    fn get_reply_to_sender(&self) -> bool {
        self.st.flag("reply_to_sender")
    }
    fn get_announce(&self) -> bool {
        self.st.flag("announce")
    }
    fn get_find_devices(&self) -> bool {
        self.st.flag("find_devices")
    }
    fn get_message(&self) -> QString {
        QString::from(self.st.message())
    }
    fn get_message_failed(&self) -> bool {
        self.st.failed()
    }
    fn get_allow_senders(&self) -> QList<QVariant> {
        list_of(
            self.st
                .allow_senders()
                .into_iter()
                .map(Value::String)
                .collect(),
        )
    }
    fn get_targets(&self) -> QList<QVariant> {
        list_of(
            self.st
                .targets()
                .iter()
                .cloned()
                .map(Value::Object)
                .collect(),
        )
    }
    fn get_discovery_available(&self) -> bool {
        win::backend().is_some_and(|b| b.discovery_available())
    }
    fn get_found_devices(&self) -> QList<QVariant> {
        list_of(
            self.st
                .found()
                .iter()
                .map(|d| serde_json::json!({"name": d.name, "host": d.host, "port": d.port}))
                .collect(),
        )
    }
    fn get_pc_addresses(&self) -> QList<QVariant> {
        list_of(
            self.st
                .pc_addresses()
                .iter()
                .cloned()
                .map(Value::String)
                .collect(),
        )
    }

    /// Announces what the rules say happened, in order.
    fn announce_events(mut self: Pin<&mut Self>, events: Vec<Event>) {
        let me = self.id;
        for event in events {
            match event {
                Event::Changed => self.as_mut().changed(),
                Event::Message => self.as_mut().message_changed(),
                Event::Found => self.as_mut().found_changed(),
                Event::PcAddresses => self.as_mut().pc_addresses_changed(),
                Event::NoticeStart(notice) => fan_out(notice, |id| id < me),
                Event::NoticeDone(notice) => fan_out(notice, |id| id > me),
            }
        }
    }

    /// Runs `f` on the state with the backend; no backend reads as refused.
    fn with<T: Default>(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut Server, &dyn win::ServerBackend) -> (T, Vec<Event>),
    ) -> T {
        let Some(be) = win::backend() else {
            return T::default();
        };
        let id = self.id;
        let (out, events) = {
            let _mid = Midstep::enter(id);
            let st = &mut self.as_mut().rust_mut().st;
            let (out, mut events) = f(st, be.as_ref());
            // What came in outside a call's own handling, as the step ends.
            st.drain(be.as_ref(), &mut events);
            let mine: Vec<win::Notice> = OTHERS.with(|o| {
                let mut all = o.borrow_mut();
                let (mine, rest): (Vec<_>, Vec<_>) = all.drain(..).partition(|(i, _)| *i == id);
                *all = rest;
                mine.into_iter().map(|(_, n)| n).collect()
            });
            for notice in mine {
                match notice {
                    win::Notice::Reload => events.extend(st.reload(be.as_ref())),
                    win::Notice::Found => events.extend(st.refresh_found(be.as_ref())),
                }
            }
            (out, events)
        };
        self.announce_events(events);
        out
    }

    fn reload(self: Pin<&mut Self>) {
        self.with(|st, be| ((), st.reload(be)));
    }

    fn set_value(self: Pin<&mut Self>, key: &QString, value: &QVariant) -> bool {
        let (key, text, flag) = (key.to_string(), text_of(value), truthy(value));
        self.with(|st, be| st.set_value(be, &key, &text, flag))
    }

    fn add_sender(self: Pin<&mut Self>, text: &QString) -> bool {
        let text = text.to_string();
        self.with(|st, be| st.add_sender(be, &text))
    }

    fn remove_sender(self: Pin<&mut Self>, entry: &QString) -> bool {
        let entry = entry.to_string();
        self.with(|st, be| st.remove_sender(be, &entry))
    }

    fn add_target(self: Pin<&mut Self>, name: &QString, host: &QString, port: &QVariant) -> bool {
        let (name, host, port) = (name.to_string(), host.to_string(), text_of(port));
        self.with(|st, be| st.add_target(be, &name, &host, &port))
    }

    fn edit_target(
        self: Pin<&mut Self>,
        target_id: &QString,
        name: &QString,
        host: &QString,
        port: &QVariant,
    ) -> bool {
        let (id, name, host, port) = (
            target_id.to_string(),
            name.to_string(),
            host.to_string(),
            text_of(port),
        );
        self.with(|st, be| st.edit_target(be, &id, &name, &host, &port))
    }

    fn remove_target(self: Pin<&mut Self>, target_id: &QString) -> bool {
        let id = target_id.to_string();
        self.with(|st, be| st.remove_target(be, &id))
    }

    fn add_companion_target(self: Pin<&mut Self>) -> QString {
        let text: String = self.with(|st, be| st.add_companion_target(be));
        QString::from(text.as_str())
    }

    fn refresh_found(self: Pin<&mut Self>) {
        self.with(|st, be| ((), st.refresh_found(be)));
    }

    fn add_found_target(
        self: Pin<&mut Self>,
        name: &QString,
        host: &QString,
        port: &QVariant,
    ) -> bool {
        let (name, host, port) = (name.to_string(), host.to_string(), text_of(port));
        self.with(|st, be| st.add_found_target(be, &name, &host, &port))
    }

    fn refresh_pc_addresses(self: Pin<&mut Self>) {
        self.with(|st, be| ((), st.refresh_pc_addresses(be)));
    }

    fn copy_text(self: Pin<&mut Self>, text: &QString) -> bool {
        let text = text.to_string();
        self.with(|st, be| st.copy_text(be, &text))
    }
}
