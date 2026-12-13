// SPDX-License-Identifier: GPL-3.0-only

//! MAIN-HOSTS (J3, `qt_base`): the QML types the Rust program registers under the URIs
//! Python's `@QmlElement` classes used (`Gremlin.UI`, `Gremlin.Device`, `Gremlin.Config`,
//! `Gremlin.Profile`'s 12 types from `profile_qml_model`), and
//! `ModelFactory` (`gremlin/ui/model_factory.py`). Only the app calls [`install`]: in the
//! hybrid Python registers these URIs itself, and a Rust type must not share a URI with a
//! Python one (`lib.rs`'s naming plan).
//!
//! `ModelFactory.create("Type", parent, {props})` (a C++ singleton, `program_types.cpp`,
//! `include/gremlin_ui_model_factory.h`) makes any type that put itself in the factory's list
//! ([`factory_register`]: each type's own module, at install), with `parent` as its Qt parent,
//! then sets the props in the literal's order, with Python's error texts.
//!
//! The types' hosts are installed once ([`Hosts`]). The same call links the `signal` context
//! property to the hub (`signal_object`) and starts the crate's Qt resources.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, RwLock};

use gremlin_core::notices::NoticeHub;
use gremlin_core::sync::lock;

use crate::folder_memory::FolderStore;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_program_types.h");

        /// Registers the URIs and the types (`program_types.cpp`); main thread, once.
        #[cxx_name = "gremlin_ui_register_program_types"]
        fn register_program_types();
    }

    extern "Rust" {
        /// Whether `name` is in the factory's list.
        #[cxx_name = "gremlin_ui_factory_has"]
        fn factory_has(name: &QString) -> bool;
        /// A new object of a registered type with Qt parent `parent`: its address, 0 for a
        /// name not in the factory's list.
        #[cxx_name = "gremlin_ui_factory_make"]
        fn factory_make(name: &QString, parent: usize) -> usize;
        /// Python's `repr(text)` of a `str`.
        #[cxx_name = "gremlin_ui_py_repr"]
        fn py_repr(text: &QString) -> QString;
        /// An error on the "system" log.
        #[cxx_name = "gremlin_ui_log_system_error"]
        fn log_system_error(text: &QString);
        /// The calling thread's name.
        #[cxx_name = "gremlin_ui_thread_name"]
        fn thread_name() -> QString;
    }
}

use cxx_qt_lib::QString;

/// How a type is made: the new object's address for a Qt parent's address.
pub type Maker = Arc<dyn Fn(usize) -> usize + Send + Sync>;

static FACTORY: Mutex<BTreeMap<String, Maker>> = Mutex::new(BTreeMap::new());

/// Puts a type in `ModelFactory`'s list (each type's own module does, at [`install`]).
pub fn factory_register(name: &str, make: impl Fn(usize) -> usize + Send + Sync + 'static) {
    lock(&FACTORY).insert(name.to_owned(), Arc::new(make));
}

/// The names `ModelFactory.create` can make.
pub fn factory_names() -> Vec<String> {
    lock(&FACTORY).keys().cloned().collect()
}

fn factory_has(name: &QString) -> bool {
    lock(&FACTORY).contains_key(&name.to_string())
}

fn factory_make(name: &QString, parent: usize) -> usize {
    let make = lock(&FACTORY).get(&name.to_string()).cloned();
    make.map_or(0, |make| make(parent))
}

fn py_repr(text: &QString) -> QString {
    QString::from(gremlin_core::py_repr::str_repr(&text.to_string()).as_str())
}

fn log_system_error(text: &QString) {
    log::error!(target: "system", "{text}");
}

fn thread_name() -> QString {
    QString::from(std::thread::current().name().unwrap_or("unnamed"))
}

/// The Input Tester's link (`gremlin.input_tester_link`): where the tester is and its start.
pub trait TesterLink: Send + Sync {
    /// `tester_path() is not None`.
    fn built(&self) -> bool;
    /// `launch()`: "" when started (or raised), else the message to show.
    fn launch(&self) -> String;
}

/// What the program's QML types read (installed once by [`install`]).
pub struct Hosts {
    pub folders: Arc<dyn FolderStore>,
    pub tester: Arc<dyn TesterLink>,
    pub notices: Arc<dyn NoticeHub>,
}

static HOSTS: RwLock<Option<Arc<Hosts>>> = RwLock::new(None);

/// The installed hosts (`None` before [`install`]).
pub fn hosts() -> Option<Arc<Hosts>> {
    HOSTS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Installs the hosts, puts every program type in the factory's list and registers the URIs
/// and types with QML (main thread, before the first engine loads).
pub fn install(hosts: Hosts) {
    // The crate's Qt resources (`qrc:///BootstrapIcons`, `resources.qrc`) and the `signal`
    // object over the hub.
    cxx_qt::init_crate!(gremlin_ui);
    crate::signal_object::install(&hosts.notices);
    *HOSTS.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(hosts));
    crate::folder_memory_model::register();
    crate::input_tester_link_model::register();
    crate::osc_setup_link_model::register();
    // MH-OUTDEV
    crate::output_devices_model::register();
    // QML-TYPES: `DeviceNames`, `OscDeviceManagementModel`, `OscBulkCapture`
    crate::device_names_model::register();
    crate::osc_device_model_qt::register();
    // `Gremlin.Profile` (QML-PROFILE): its 12 types; the six the factory makes.
    crate::profile_qml_model::register_types();
    for name in crate::profile_qml_model::FACTORY_MADE {
        factory_register(name, move |parent| {
            crate::profile_qml_model::make_at(name, parent)
        });
    }
    ffi::register_program_types();
}
