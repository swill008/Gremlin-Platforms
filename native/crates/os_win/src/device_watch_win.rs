// SPDX-License-Identifier: GPL-3.0-only

//! Reports when a given device is plugged in, disabled ones included (Python
//! `gremlin/device_watch.py`, 12 S23).
//!
//! A disabled device that is plugged in again sends no joystick or interface arrival.
//! Windows' per-device notification ("enumerated") does report it, also for a device that
//! was absent when it was registered.
//!
//! `CM_Unregister_Notification` waits for callbacks still running, so no lock is held
//! around the Windows calls, and `set_ids` and `close` must never be called from
//! `on_arrival`.
//!
//! * [`DeviceWatcher`]: the logic (what is watched, the once-only warning, the late
//!   callbacks), over the [`WatchApi`] seam; it is the core's `DeviceWatch`.
//! * [`RealWatchApi`]: `CM_Register_Notification` / `CM_Unregister_Notification` on one
//!   device id each. Tests never call it (under `cfg(test)` it refuses, as Python does
//!   under pytest); they use a fake `WatchApi`.
//!
//! The app builds `DeviceWatcher::new(on_arrival, Arc::new(RealWatchApi::new()))` inside
//! `DisablerSeams::watch` (see [`real_watch`]).

use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::screen_saver::disabler::{ArrivalFn, DeviceWatch};
use gremlin_core::sync::lock;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Register_Notification, CM_Unregister_Notification, CM_NOTIFY_ACTION, CM_NOTIFY_EVENT_DATA,
    CM_NOTIFY_FILTER, CM_NOTIFY_FILTER_TYPE_DEVICEINSTANCE, CR_SUCCESS, HCMNOTIFICATION,
};

/// The terminating null included (Python `MAX_DEVICE_ID_LEN`).
pub const MAX_DEVICE_ID_LEN: usize = 200;
/// `CM_NOTIFY_ACTION_DEVICEINSTANCEENUMERATED`: the only action reported.
pub const ACTION_INSTANCE_ENUMERATED: i32 = 7;

/// Calls `callback(action)` on events of one device (Python `WatchApi`).
pub type EventFn = Arc<dyn Fn(i32) + Send + Sync>;

/// A registration made by a [`WatchApi`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WatchToken(pub u64);

/// Windows' device notifications; tests pass a fake.
pub trait WatchApi: Send + Sync {
    /// Calls `callback(action)` on events of one device; Err on failure.
    fn register(&self, device_id: &str, callback: EventFn) -> Result<WatchToken, String>;
    /// Ends a registration once its running callbacks have returned.
    fn unregister(&self, token: WatchToken) -> Result<(), String>;
}

/// Only "enumerated" is an arrival.
pub fn is_arrival(action: i32) -> bool {
    action == ACTION_INSTANCE_ENUMERATED
}

struct EntryState {
    device_id: String,
    active: bool,
    /// None while the registration is still being made.
    token: Option<WatchToken>,
}

struct Entry {
    state: Mutex<EntryState>,
}

#[derive(Default)]
struct Book {
    entries: HashMap<String, Arc<Entry>>,
    reported: HashSet<String>,
    closed: bool,
}

struct Inner {
    on_arrival: ArrivalFn,
    api: Arc<dyn WatchApi>,
    book: Mutex<Book>,
}

/// Calls `on_arrival(id)` when one of the watched devices is plugged in. `on_arrival`
/// runs on a Windows thread-pool thread and must be quick; it must not call `set_ids` or
/// `close`, nor wait for a lock held around them.
pub struct DeviceWatcher {
    inner: Arc<Inner>,
}

impl DeviceWatcher {
    pub fn new(on_arrival: ArrivalFn, api: Arc<dyn WatchApi>) -> Self {
        Self {
            inner: Arc::new(Inner {
                on_arrival,
                api,
                book: Mutex::new(Book::default()),
            }),
        }
    }
}

impl DeviceWatch for DeviceWatcher {
    /// Watches exactly these devices; never fails. Ids are compared case-insensitively
    /// (the first spelling wins). Returns the ids newly registered by this call, in order.
    fn set_ids(&self, ids: &[String]) -> Vec<String> {
        let mut wanted: Vec<(String, String)> = Vec::new();
        for id in ids {
            let key = id.to_uppercase();
            if !wanted.iter().any(|(k, _)| *k == key) {
                wanted.push((key, id.clone()));
            }
        }
        let mut added: Vec<(String, Arc<Entry>)> = Vec::new();
        let mut removed: Vec<Arc<Entry>> = Vec::new();
        {
            let mut book = lock(&self.inner.book);
            if book.closed {
                return Vec::new();
            }
            let gone: Vec<String> = book
                .entries
                .keys()
                .filter(|k| !wanted.iter().any(|(w, _)| w == *k))
                .cloned()
                .collect();
            for key in gone {
                if let Some(entry) = book.entries.remove(&key) {
                    lock(&entry.state).active = false;
                    removed.push(entry);
                }
            }
            for (key, id) in wanted {
                if let Some(entry) = book.entries.get(&key) {
                    lock(&entry.state).device_id = id;
                } else {
                    let entry = Arc::new(Entry {
                        state: Mutex::new(EntryState {
                            device_id: id,
                            active: true,
                            token: None,
                        }),
                    });
                    book.entries.insert(key.clone(), entry.clone());
                    added.push((key, entry));
                }
            }
        }
        self.inner.unregister(&removed);
        added
            .into_iter()
            .filter_map(|(key, entry)| self.inner.register(&key, &entry))
            .collect()
    }

    /// Stops watching for good.
    fn close(&self) {
        let removed: Vec<Arc<Entry>> = {
            let mut book = lock(&self.inner.book);
            book.closed = true;
            let all: Vec<Arc<Entry>> = book.entries.drain().map(|(_, e)| e).collect();
            for entry in &all {
                lock(&entry.state).active = false;
            }
            all
        };
        self.inner.unregister(&removed);
    }
}

impl Inner {
    /// Registers one entry; the id when it is watched.
    fn register(self: &Arc<Self>, key: &str, entry: &Arc<Entry>) -> Option<String> {
        let device_id = lock(&entry.state).device_id.clone();
        let attempt = if device_id.encode_utf16().count() >= MAX_DEVICE_ID_LEN {
            Err("the id is too long".to_string())
        } else {
            let (inner, ev_entry) = (self.clone(), entry.clone());
            self.api.register(
                &device_id,
                Arc::new(move |action| inner.on_event(&ev_entry, action)),
            )
        };
        let token = match attempt {
            Ok(token) => token,
            Err(e) => {
                let first = {
                    let mut book = lock(&self.book);
                    lock(&entry.state).active = false;
                    if book.entries.get(key).is_some_and(|x| Arc::ptr_eq(x, entry)) {
                        book.entries.remove(key);
                    }
                    book.reported.insert(key.to_string())
                };
                if first {
                    log::warn!(target: "system", "Can't watch for {device_id} being plugged in: {e}");
                }
                return None;
            }
        };
        {
            let mut state = lock(&entry.state);
            state.token = Some(token);
            if state.active {
                return Some(state.device_id.clone());
            }
        }
        // Dropped by another thread while it was being registered.
        self.unregister(std::slice::from_ref(entry));
        None
    }

    fn unregister(&self, entries: &[Arc<Entry>]) {
        for entry in entries {
            let (token, device_id) = {
                let mut state = lock(&entry.state);
                (state.token.take(), state.device_id.clone())
            };
            // None: still registering; `register` sees it is no longer active.
            let Some(token) = token else { continue };
            if let Err(e) = self.api.unregister(token) {
                log::warn!(target: "system", "Can't stop watching for {device_id}: {e}");
            }
        }
    }

    fn on_event(&self, entry: &Arc<Entry>, action: i32) {
        if !is_arrival(action) {
            return;
        }
        let device_id = {
            let state = lock(&entry.state);
            if !state.active {
                return;
            }
            state.device_id.clone()
        };
        let arrival = self.on_arrival.clone();
        if catch_unwind(AssertUnwindSafe(|| arrival(&device_id))).is_err() {
            log::error!(target: "system", "Handling the arrival of {device_id} failed");
        }
    }
}

/// What Windows calls back with: one per registration, freed after a good unregister.
struct CallbackCtx {
    device_id: String,
    callback: EventFn,
}

/// The callback body (Python `on_event`): a panic is logged, never unwound into Windows.
fn dispatch(ctx: &CallbackCtx, action: i32) {
    if catch_unwind(AssertUnwindSafe(|| (ctx.callback)(action))).is_err() {
        log::error!(target: "system", "Device notification for {} failed", ctx.device_id);
    }
}

unsafe extern "system" fn notify_callback(
    _handle: HCMNOTIFICATION,
    context: *const core::ffi::c_void,
    action: CM_NOTIFY_ACTION,
    _data: *const CM_NOTIFY_EVENT_DATA,
    _size: u32,
) -> u32 {
    if !context.is_null() {
        // SAFETY: `context` is the `CallbackCtx` leaked by `register`; it is freed only
        // after `CM_Unregister_Notification` has returned (it waits for running callbacks).
        let ctx = unsafe { &*(context as *const CallbackCtx) };
        dispatch(ctx, action.0);
    }
    0
}

struct Live {
    handle: isize,
    ctx: usize,
}

/// cfgmgr32's `CM_Register_Notification`; refuses to run under `cargo test`.
pub struct RealWatchApi {
    next: AtomicU64,
    // Windows may call a registration until it is unregistered, whatever became of the
    // DeviceWatcher, so its context stays alive that long.
    live: Mutex<HashMap<u64, Live>>,
}

impl RealWatchApi {
    pub fn new() -> Self {
        Self {
            next: AtomicU64::new(1),
            live: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for RealWatchApi {
    fn default() -> Self {
        Self::new()
    }
}

/// The filter for one device instance id (the caller has checked its length).
fn make_filter(device_id: &str) -> CM_NOTIFY_FILTER {
    let mut filter = CM_NOTIFY_FILTER {
        cbSize: std::mem::size_of::<CM_NOTIFY_FILTER>() as u32,
        FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINSTANCE,
        ..Default::default()
    };
    let mut id = [0u16; MAX_DEVICE_ID_LEN];
    for (slot, unit) in id.iter_mut().zip(device_id.encode_utf16()) {
        *slot = unit;
    }
    filter.u.DeviceInstance.InstanceId = id;
    filter
}

impl WatchApi for RealWatchApi {
    fn register(&self, device_id: &str, callback: EventFn) -> Result<WatchToken, String> {
        if cfg!(test) || std::env::var_os("CARGO_MANIFEST_DIR").is_some() {
            return Err("device_watch notification called from a test".to_string());
        }
        let filter = make_filter(device_id);
        let ctx = Box::into_raw(Box::new(CallbackCtx {
            device_id: device_id.to_string(),
            callback,
        }));
        let mut handle = HCMNOTIFICATION::default();
        // SAFETY: `filter` is valid for the call; `ctx` outlives the registration.
        let result = unsafe {
            CM_Register_Notification(
                &filter,
                Some(ctx as *const core::ffi::c_void),
                Some(notify_callback),
                &mut handle,
            )
        };
        if result != CR_SUCCESS {
            // SAFETY: Windows keeps no reference after a failed registration.
            drop(unsafe { Box::from_raw(ctx) });
            return Err(format!("CM_Register_Notification returned {}", result.0));
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        lock(&self.live).insert(
            id,
            Live {
                handle: handle.0 as isize,
                ctx: ctx as usize,
            },
        );
        Ok(WatchToken(id))
    }

    fn unregister(&self, token: WatchToken) -> Result<(), String> {
        if cfg!(test) || std::env::var_os("CARGO_MANIFEST_DIR").is_some() {
            return Err("device_watch notification called from a test".to_string());
        }
        let Some(live) = lock(&self.live).remove(&token.0) else {
            return Ok(());
        };
        // No lock is held: this waits for callbacks still running.
        // SAFETY: `handle` came from a successful registration not yet unregistered.
        let result = unsafe {
            CM_Unregister_Notification(HCMNOTIFICATION(live.handle as *mut core::ffi::c_void))
        };
        if result != CR_SUCCESS {
            // Stays registered, so the context must stay alive.
            lock(&self.live).insert(token.0, live);
            return Err(format!("CM_Unregister_Notification returned {}", result.0));
        }
        // SAFETY: no callback runs or will run any more.
        drop(unsafe { Box::from_raw(live.ctx as *mut CallbackCtx) });
        Ok(())
    }
}

/// What `DisablerSeams::watch` returns: the real watch over Windows' notifications.
pub fn real_watch(on_arrival: ArrivalFn) -> Arc<dyn DeviceWatch> {
    Arc::new(DeviceWatcher::new(
        on_arrival,
        Arc::new(RealWatchApi::new()),
    ))
}

#[cfg(test)]
mod tests;
