// SPDX-License-Identifier: GPL-3.0-only

//! `DevicePhotoMaker`: makes each device's background picture again when it is stale (07
//! S157). Moved from `gremlin/ui/device_photo.py`; the decisions are
//! [`crate::device_map::photo::PhotoMaker`], the store through Python
//! (`rust_install._PhotoBackend`), the picture from the two renders (`_with_key`, Qt's
//! picture work) through Python as well. Every QML-facing name is kept: the property
//! `hostReady`, the signals `renderWanted(token, nodes, pictures, side, out)` and
//! `hostReadyChanged`, the slots `check_all`, `rendered`, `_timed_out`, and `request` /
//! `close`.
//!
//! The program makes it with `rust_install.new_device_photo_maker` (the context property
//! `devicePhotoMaker`, held by `DevicePhotoHost.qml`); a registered QML type as well.
//! Its two single-shot timers are the clock's, each tick queued to the main thread and
//! ignored when the timer was stopped or started again meanwhile (Python's QTimer children
//! ended with the maker: a tick for a deleted maker does nothing).
//!
//! Slots take `&self`; the maker's state is borrowed only while its rules run. A call that
//! arrives while they run (the module-files notice the maker's own write sends, a request from
//! a page asked inside it) is taken at the end of that call, in order. Signals go out after
//! the rules returned, through the C++ model list.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_device_map.h");

        /// A new maker for Python, owned by the caller.
        #[cxx_name = "gremlin_ui_new_device_photo_maker"]
        fn new_device_photo_maker() -> *mut DevicePhotoMaker;
        /// Lists a maker (an id above 0); the last listed is the running one (`want`).
        #[cxx_name = "gremlin_ui_photo_register"]
        fn photo_register(model: &DevicePhotoMaker, id: u64);
        /// `renderWanted(...)` on maker `id`, now.
        #[cxx_name = "gremlin_ui_photo_render_wanted"]
        fn photo_render_wanted(
            id: u64,
            token: &QString,
            nodes: &QString,
            pictures: &QString,
            side: i32,
            out: &QString,
        ) -> bool;
        /// `hostReadyChanged()` on maker `id`, now.
        #[cxx_name = "gremlin_ui_photo_host_ready_changed"]
        fn photo_host_ready_changed(id: u64) -> bool;
        /// `request(name, guid)` on the running maker, now; false when there is none.
        #[cxx_name = "gremlin_ui_photo_want"]
        fn photo_want(name: &QString, guid: &QString) -> bool;
        /// The running maker is `id` no more (closed).
        #[cxx_name = "gremlin_ui_photo_unregister"]
        fn photo_unregister(id: u64);
        /// The maker becomes a child of `parent` and follows `signal`'s `moduleFilesChanged()`.
        #[cxx_name = "gremlin_ui_photo_follow"]
        fn photo_follow(maker: u64, parent: u64, signal: u64);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, host_ready, READ = get_host_ready, WRITE = set_host_ready, NOTIFY = host_ready_changed)]
        type DevicePhotoMaker = super::DevicePhotoMakerRust;

        #[qsignal]
        fn render_wanted(
            self: Pin<&mut DevicePhotoMaker>,
            token: QString,
            nodes: QString,
            pictures: QString,
            side: i32,
            out: QString,
        );
        #[qsignal]
        fn host_ready_changed(self: Pin<&mut DevicePhotoMaker>);

        fn get_host_ready(self: &DevicePhotoMaker) -> bool;
        fn set_host_ready(self: Pin<&mut DevicePhotoMaker>, ready: bool);

        /// `check_all`: every device folder; the stale ones are made again.
        #[qinvokable]
        #[cxx_name = "check_all"]
        fn check_all(self: &DevicePhotoMaker);
        /// `rendered(token, ok)`: the host's answer.
        #[qinvokable]
        fn rendered(self: &DevicePhotoMaker, token: &QString, ok: bool);
        /// `_timed_out`: the job's time limit ran out.
        #[qinvokable]
        #[cxx_name = "_timed_out"]
        fn timed_out(self: &DevicePhotoMaker);
        /// `request(device_name, guid)`.
        #[qinvokable]
        fn request(self: &DevicePhotoMaker, device_name: &QString, guid: &QString);
        /// `close()`: stops and drops any waiting job.
        #[qinvokable]
        fn close(self: &DevicePhotoMaker);
    }

    impl cxx_qt::Threading for DevicePhotoMaker {}
    impl cxx_qt::Initialize for DevicePhotoMaker {}
}

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use gremlin_core::clock::{Clock, SystemClock};
use serde_json::Value;

use crate::device_map::photo::{Effect, PhotoMaker, PhotoStore};

/// The store and the picture work, over Python (`rust_install._PhotoBackend`).
pub trait PhotoHost: PhotoStore + Send + Sync {
    /// `device_photo.START_DELAY` and `JOB_TIMEOUT` in milliseconds, read at each start
    /// (the program's values; a test may set others, as it did for the Python maker).
    fn start_delay_ms(&self) -> Option<u64>;
    fn job_timeout_ms(&self) -> Option<u64>;
    /// `_with_key(on_black, on_white, key)`: the PNG made from the two renders with the key in
    /// its text chunk; None when either is unreadable.
    fn with_key(&self, on_black: &Path, on_white: &Path, key: &str) -> Option<Vec<u8>>;
}

static HOST: Mutex<Option<Arc<dyn PhotoHost>>> = Mutex::new(None);

/// Sets what the makers work through (`gremlin_ui.set_photo_backend`).
pub fn set_host(host: Arc<dyn PhotoHost>) {
    *HOST.lock().unwrap_or_else(|e| e.into_inner()) = Some(host);
}

fn host() -> Option<Arc<dyn PhotoHost>> {
    HOST.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The store every maker's rules hold: the host as it is at each call (a `'static` place
/// for the rules' reference; no lock is held across the call).
struct CurrentStore;

static CURRENT: CurrentStore = CurrentStore;

macro_rules! forward {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $ret:ty, $default:expr;)*) => {
        impl PhotoStore for CurrentStore {
            $(fn $name(&self, $($arg: $ty),*) -> $ret {
                match host() {
                    Some(h) => h.$name($($arg),*),
                    None => $default,
                }
            })*
        }
    };
}

forward! {
    device_dir(name: &str, guid: &str) -> Result<PathBuf, String>, Err("no store".into());
    device_dirs() -> Vec<PathBuf>, Vec::new();
    read_doc(folder: &Path) -> Value, Value::Object(serde_json::Map::new());
    background_key(doc: &Value, folder: &Path) -> String, String::new();
    device_photo_key(folder: &Path) -> String, String::new();
    device_photo_exists(folder: &Path) -> bool, false;
    remove_device_photo(folder: &Path) -> Result<(), String>, Err("no store".into());
    notify_module_files() -> (), ();
    temp_dir() -> PathBuf, PathBuf::new();
    write_device_photo(folder: &Path, png: &[u8]) -> Result<(), String>, Err("no store".into());
    new_token() -> String, String::new();
    local_file_url(path: &Path) -> String, String::new();
    log_exception(text: &str) -> (), ();
    warn(text: &str) -> (), ();
}

/// A call that came while the maker's rules ran, taken at the end of that call.
enum Later {
    CheckAll,
    Request(String, String),
    Rendered(String, bool),
    TimedOut,
}

/// Rust state behind `DevicePhotoMaker`.
pub struct DevicePhotoMakerRust {
    maker: RefCell<PhotoMaker<'static>>,
    /// Which start of each timer a tick belongs to (0: stopped).
    start_gen: Cell<u64>,
    job_gen: Cell<u64>,
    later: RefCell<Vec<Later>>,
    id: u64,
}

static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static NEXT_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Default for DevicePhotoMakerRust {
    fn default() -> Self {
        Self {
            maker: RefCell::new(PhotoMaker::new(&CURRENT)),
            start_gen: Cell::new(0),
            job_gen: Cell::new(0),
            later: RefCell::new(Vec::new()),
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        }
    }
}

impl cxx_qt::Initialize for qobject::DevicePhotoMaker {
    fn initialize(self: Pin<&mut Self>) {
        qobject::photo_register(self.as_ref().get_ref(), self.id);
    }
}

/// A new maker (the hybrid's Python makes its own; the program uses [`new_following`]).
pub fn new_address() -> usize {
    qobject::new_device_photo_maker() as usize
}

/// The program's `devicePhotoMaker` (`rust_install.new_device_photo_maker`): a new maker, a child
/// of the QObject at `parent`, following the `moduleFilesChanged()` signal of the QObject at
/// `signal` (the `signal` context property's object) with `check_all`, as long as it lives.
pub fn new_following(parent: u64, signal: u64) -> usize {
    let address = new_address();
    qobject::photo_follow(address as u64, parent, signal);
    address
}

/// `device_photo.want(name, guid)`: the running maker's `request`; false without one.
pub fn want(name: &str, guid: &str) -> bool {
    qobject::photo_want(&QString::from(name), &QString::from(guid))
}

impl qobject::DevicePhotoMaker {
    /// Runs the rules now, or after the call that is running them (in order); then carries
    /// out what they asked for, each signal with no borrow held.
    fn step(&self, later: Later) {
        let effects = {
            let Ok(mut maker) = self.maker.try_borrow_mut() else {
                self.later.borrow_mut().push(later);
                return;
            };
            match &later {
                Later::CheckAll => maker.check_all(),
                Later::Request(name, guid) => maker.request(name, guid),
                Later::TimedOut => maker.timed_out(),
                Later::Rendered(token, ok) => {
                    let with_key = |black: &Path, white: &Path, key: &str| {
                        host().and_then(|h| h.with_key(black, white, key))
                    };
                    maker.rendered(token, *ok, &with_key);
                }
            }
            maker.take_effects()
        };
        self.perform(effects);
        let next = {
            let mut waiting = self.later.borrow_mut();
            (!waiting.is_empty()).then(|| waiting.remove(0))
        };
        if let Some(next) = next {
            self.step(next);
        }
    }

    fn perform(&self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::RenderWanted {
                    token,
                    nodes,
                    pictures,
                    side,
                    out,
                } => {
                    // The host may answer at once (inside the signal): `rendered` then runs.
                    qobject::photo_render_wanted(
                        self.id,
                        &QString::from(token.as_str()),
                        &QString::from(nodes.as_str()),
                        &QString::from(pictures.as_str()),
                        i32::try_from(side).unwrap_or(i32::MAX),
                        &QString::from(out.display().to_string().as_str()),
                    );
                }
                Effect::JobTimerStart(ms) => {
                    let ms = host().and_then(|h| h.job_timeout_ms()).unwrap_or(ms);
                    self.start_timer(&self.job_gen, ms, false);
                }
                Effect::JobTimerStop => self.job_gen.set(0),
                Effect::StartTimerStart(ms) => {
                    let ms = host().and_then(|h| h.start_delay_ms()).unwrap_or(ms);
                    self.start_timer(&self.start_gen, ms, true);
                }
                Effect::StartTimerStop => self.start_gen.set(0),
            }
        }
    }

    /// A single-shot timer (`QTimer.start` restarts it); its tick is queued to the main
    /// thread and does nothing when the timer was stopped or started again.
    fn start_timer(&self, slot: &Cell<u64>, ms: u64, start: bool) {
        let generation = NEXT_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        slot.set(generation);
        let handle = self.qt_thread();
        SystemClock.call_after(
            if start {
                "Device photo start"
            } else {
                "Device photo job"
            },
            Duration::from_millis(ms),
            Box::new(move || {
                let _ = handle.queue(move |maker| {
                    let current = if start {
                        maker.start_gen.get()
                    } else {
                        maker.job_gen.get()
                    };
                    if current != generation {
                        return;
                    }
                    if start {
                        maker.start_gen.set(0);
                        maker.check_all();
                    } else {
                        maker.job_gen.set(0);
                        maker.timed_out();
                    }
                });
            }),
        );
    }

    fn get_host_ready(&self) -> bool {
        self.maker
            .try_borrow()
            .map(|m| m.host_ready())
            .unwrap_or(false)
    }

    fn set_host_ready(self: Pin<&mut Self>, ready: bool) {
        let (changed, effects) = {
            let Ok(mut maker) = self.maker.try_borrow_mut() else {
                return;
            };
            let changed = maker.set_host_ready(ready);
            (changed, maker.take_effects())
        };
        if changed {
            qobject::photo_host_ready_changed(self.id);
        }
        self.perform(effects);
    }

    fn check_all(&self) {
        self.step(Later::CheckAll);
    }

    fn rendered(&self, token: &QString, ok: bool) {
        self.step(Later::Rendered(token.to_string(), ok));
    }

    fn timed_out(&self) {
        self.step(Later::TimedOut);
    }

    fn request(&self, device_name: &QString, guid: &QString) {
        self.step(Later::Request(device_name.to_string(), guid.to_string()));
    }

    fn close(&self) {
        qobject::photo_unregister(self.id);
        let effects = {
            let Ok(mut maker) = self.maker.try_borrow_mut() else {
                return;
            };
            maker.close();
            maker.take_effects()
        };
        self.later.borrow_mut().clear();
        self.perform(effects);
    }
}

#[cfg(test)]
mod tests;
