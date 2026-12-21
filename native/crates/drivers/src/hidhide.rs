// SPDX-License-Identifier: GPL-3.0-only

//! The HidHide control device: [`HidHide`] (cloak, mode, device list, app list), the real
//! driver behind it ([`RealHidHide`], Windows only) and a fake ([`FakeHidHide`]).
//!
//! Rust twin of `gremlin/hidhide_driver.py`: same IOCTL codes, same multi-string buffers,
//! same "answer a default and remember why" error style (`last_error`, `last_open_error`).
//! The HID device list ([`list_hid_devices`], over the [`HidSystem`] edge) and the driver
//! version ([`driver_version`], over [`VersionSource`]) are here too. The trace tap (one
//! HIDHIDE line per call, `_tap` in Python) writes through `gremlin_core::trace`; the
//! watch's reads run inside [`quiet`] and take the program's own writes with
//! [`ControlHidHide::take_program_marks`].

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard};

use gremlin_core::trace::{self, Tracer};

const DEVICE_TYPE: u32 = 32769;
const FILE_READ_DATA: u32 = 1;

/// The IOCTL code for HidHide control function `function` (METHOD_BUFFERED).
pub const fn ctl_code(function: u32) -> u32 {
    (DEVICE_TYPE << 16) | (FILE_READ_DATA << 14) | (function << 2)
}

pub const IOCTL_GET_WHITELIST: u32 = ctl_code(2048);
pub const IOCTL_SET_WHITELIST: u32 = ctl_code(2049);
pub const IOCTL_GET_BLACKLIST: u32 = ctl_code(2050);
pub const IOCTL_SET_BLACKLIST: u32 = ctl_code(2051);
pub const IOCTL_GET_ACTIVE: u32 = ctl_code(2052);
pub const IOCTL_SET_ACTIVE: u32 = ctl_code(2053);
pub const IOCTL_GET_INVERSE: u32 = ctl_code(2054);
pub const IOCTL_SET_INVERSE: u32 = ctl_code(2055);
pub const IOCTL_ADD_SESSION_BLACKLIST: u32 = ctl_code(2056);
pub const IOCTL_CLR_SESSION_BLACKLIST: u32 = ctl_code(2057);

/// Windows error: the control device does not exist (HidHide not installed).
pub const ERROR_FILE_NOT_FOUND: i32 = 2;
/// Windows error: another program holds the device (the HidHide client window is open).
pub const ERROR_ACCESS_DENIED: i32 = 5;

/// First read buffer for a list; doubled up to [`READ_TRIES`] times (as Python does).
const FIRST_LIST_SIZE: usize = 4096;
const READ_TRIES: usize = 6;

/// Text list to the bytes HidHide takes: UTF-16LE, each item and the end ended by NUL.
pub fn encode_multi_sz(items: &[String]) -> Vec<u8> {
    let body = format!("{}\0\0", items.join("\0"));
    body.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// Bytes from HidHide to the non-empty items. A trailing odd byte and unpaired
/// surrogates are dropped (Python decodes with `errors="ignore"`).
pub fn decode_multi_sz(raw: &[u8]) -> Vec<String> {
    let units = raw
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair));
    let text: String = char::decode_utf16(units).filter_map(Result::ok).collect();
    text.split('\0')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `path` as far as text alone gets it towards the NT volume path HidHide compares:
/// slashes become backslashes and `\\?\` is removed (not `\\?\Volume{`). `None` when
/// `path` is empty.
pub fn normalise_image_path(path: &str) -> Option<ImagePath> {
    let mut text = path.trim().replace('/', "\\");
    if text.starts_with("\\\\?\\") && !text.starts_with("\\\\?\\Volume{") {
        text.drain(..4);
    }
    if text.to_lowercase().starts_with("\\device\\") {
        return Some(ImagePath::Final(text));
    }
    if text.is_empty() {
        return None;
    }
    Some(ImagePath::Dos(text))
}

/// Result of [`normalise_image_path`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImagePath {
    /// Already an NT path; use as is.
    Final(String),
    /// A DOS path the volume has to be looked up for.
    Dos(String),
}

/// What the watch reads: each field `None` when that read failed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HidHideState {
    pub cloak: Option<bool>,
    pub inverse: Option<bool>,
    pub apps: Option<Vec<String>>,
    pub devices: Option<Vec<String>>,
}

/// The HidHide driver edge. Every call opens the control device, makes its IOCTLs and
/// closes it again (HidHide allows one opener at a time). A failed read answers the
/// default (off, empty); [`last_error`](Self::last_error) and
/// [`last_open_error`](Self::last_open_error) say why.
pub trait HidHide: Send + Sync {
    /// True when the control device opens.
    fn driver_present(&self) -> bool;
    /// Cloak on or off.
    fn active(&self) -> bool;
    /// Switches the cloak; true when HidHide reads back the new value.
    fn set_active(&self, on: bool) -> bool;
    /// False: allow list (only listed apps see the hidden devices); true: block list.
    fn inverse(&self) -> bool;
    /// Switches the mode; true when HidHide reads back the new value.
    fn set_inverse(&self, on: bool) -> bool;
    /// Hidden device instance paths.
    fn blacklist(&self) -> Vec<String>;
    /// Replaces the hidden device list.
    fn set_blacklist(&self, ids: &[String]) -> bool;
    /// Applications allowed to see hidden devices, as NT image paths.
    fn whitelist(&self) -> Vec<String>;
    /// Replaces the application list.
    fn set_whitelist(&self, paths: &[String]) -> bool;
    /// All four settings for the watch; `None` when the device could not be opened.
    fn read_state(&self) -> Option<HidHideState>;
    /// Why the last driver call failed ("" before any failed).
    fn last_error(&self) -> String;
    /// Windows error of the last failed open: 0 when it opened, -1 when no code is known.
    fn last_open_error(&self) -> i32;
    /// True the first time HidHide is found in use, then false until an open works again.
    fn in_use_once(&self) -> bool;
    /// The image path of this program (what HidHide matches).
    fn gremlin_exe(&self) -> String;
    /// The NT image path HidHide stores for `path`; "" when it cannot be found.
    fn full_image_name(&self, path: &str) -> String;
    /// The installed driver's version ("" when unknown).
    fn driver_version(&self) -> String;
    /// Hides `ids` (device instance paths) until the driver restarts, on top of the saved
    /// list. Python never calls this IOCTL; its input format (a multi-string, like the
    /// saved list) is unverified against the driver.
    fn add_session_blacklist(&self, ids: &[String]) -> bool;
    /// Drops the session-only hidden devices.
    fn clear_session_blacklist(&self) -> bool;
    /// The HID devices Tools > Hardware Hide shows; empty when the list cannot be read.
    fn list_hid_devices(&self, gaming_only: bool) -> Vec<HidDevice>;
}

// ---------------------------------------------------------------------------
// The driver logic over an abstract control device

/// An open control device.
pub trait ControlSession {
    /// One IOCTL; the bytes the driver returned, or the Windows error.
    fn ioctl(&mut self, code: u32, input: &[u8], out_size: usize) -> Result<Vec<u8>, i32>;
}

/// Opens the control device and answers path questions; the one place the OS comes in.
pub trait Control: Send + Sync {
    /// Opens the device; the Windows error when it cannot.
    fn open(&self) -> Result<Box<dyn ControlSession>, i32>;
    /// See [`HidHide::gremlin_exe`].
    fn gremlin_exe(&self) -> String;
    /// See [`HidHide::full_image_name`].
    fn full_image_name(&self, path: &str) -> String;
    /// The device-walk edge; `None` where there is none (the list is then empty).
    fn hid_system(&self) -> Option<&dyn HidSystem> {
        None
    }
    /// The version-lookup edge; `None` answers "".
    fn version_source(&self) -> Option<&dyn VersionSource> {
        None
    }
}

/// [`HidHide`] over any [`Control`]: the IOCTL sequences of `gremlin/hidhide_driver.py`.
pub struct ControlHidHide<C: Control> {
    control: C,
    last_open_error: AtomicI32,
    in_use_said: AtomicBool,
    last_error: Mutex<String>,
    names: Mutex<NameCache>,
    tracer: Option<Tracer>,
    marks: Mutex<HashMap<&'static str, Mark>>,
}

/// What the program last wrote to one setting (until the watch takes it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    Flag(bool),
    List(Vec<String>),
}

thread_local! {
    static QUIET: Cell<u32> = const { Cell::new(0) };
}

/// While alive, calls on this thread write no trace lines and are not marked as the
/// program's own changes (Python `quiet`).
pub struct Quiet(());

/// Starts a quiet section on this thread; it ends when the guard drops.
pub fn quiet() -> Quiet {
    QUIET.with(|d| d.set(d.get() + 1));
    Quiet(())
}

impl Drop for Quiet {
    fn drop(&mut self) {
        QUIET.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

fn is_quiet() -> bool {
    QUIET.with(|d| d.get() > 0)
}

/// Why an open failed with Windows error `err`, in trace words (Python `open_result`).
pub fn open_result_text(err: i32) -> String {
    match err {
        ERROR_ACCESS_DENIED => "in use by another program (HidHide window open)".to_owned(),
        ERROR_FILE_NOT_FOUND => "not installed".to_owned(),
        err => format!("failed: could not open HidHide (error {err})"),
    }
}

/// The file name of an app list entry (HidHide stores volume paths).
pub fn app_name(path: &str) -> String {
    let text = path.replace('/', "\\");
    let text = text.trim_end_matches('\\');
    text.rsplit('\\').next().unwrap_or(text).to_owned()
}

fn on_off(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

/// "Block list" or "Allow list" (Python `mode_name`).
pub fn mode_name(inverse: bool) -> &'static str {
    if inverse {
        "Block list"
    } else {
        "Allow list"
    }
}

fn short(items: &[String], noun: &str, name: fn(&str) -> String) -> String {
    let shown: Vec<String> = items.iter().take(3).map(|i| name(i)).collect();
    let more = if items.len() > 3 {
        format!(" +{}", items.len() - 3)
    } else {
        String::new()
    };
    let plural = if items.len() == 1 { "" } else { "s" };
    let count = format!("{} {noun}{plural}", items.len());
    if items.is_empty() {
        count
    } else {
        format!("{count}: {}{more}", shown.join(", "))
    }
}

fn plain(text: &str) -> String {
    text.to_owned()
}

impl<C: Control> ControlHidHide<C> {
    pub fn new(control: C) -> Self {
        Self {
            control,
            last_open_error: AtomicI32::new(0),
            in_use_said: AtomicBool::new(false),
            last_error: Mutex::new(String::new()),
            names: Mutex::new(NameCache::new()),
            tracer: None,
            marks: Mutex::new(HashMap::new()),
        }
    }

    /// Traces through `tracer` instead of the program's own ([`trace::global`]).
    pub fn with_tracer(mut self, tracer: Tracer) -> Self {
        self.tracer = Some(tracer);
        self
    }

    /// What the program wrote since the last take (and forgets it).
    pub fn take_program_marks(&self) -> HashMap<&'static str, Mark> {
        std::mem::take(&mut *lock(&self.marks))
    }

    fn mark(&self, setting: &'static str, value: Mark) {
        if !is_quiet() {
            lock(&self.marks).insert(setting, value);
        }
    }

    /// Why the last open failed, in trace words.
    pub fn open_result(&self) -> String {
        open_result_text(self.last_open_error.load(Ordering::SeqCst))
    }

    /// One HIDHIDE line: what was asked or sent, and how it went.
    fn tap(&self, call: &dyn Fn() -> String, ok: bool, opened: bool, detail: &dyn Fn() -> String) {
        if is_quiet() {
            return;
        }
        let tracer = self.tracer.as_ref().unwrap_or_else(|| trace::global());
        if !(tracer.enabled() && tracer.hidhide_ticked()) {
            return;
        }
        let detail = detail();
        let result = if ok {
            if detail.is_empty() {
                "ok".to_owned()
            } else {
                format!("ok: {detail}")
            }
        } else if !opened {
            if self.last_open_error.load(Ordering::SeqCst) == ERROR_ACCESS_DENIED
                && !self.in_use_once()
            {
                return;
            }
            self.open_result()
        } else if !detail.is_empty() {
            format!("failed: {detail}")
        } else {
            let err = lock(&self.last_error).clone();
            let err = if err.is_empty() {
                "HidHide driver call failed.".to_owned()
            } else {
                err
            };
            format!("failed: {err}")
        };
        tracer.hidhide(&format!("{} \u{2192} {result}", call()), !ok);
    }

    fn open(&self) -> Option<Box<dyn ControlSession>> {
        match self.control.open() {
            Ok(session) => {
                self.last_open_error.store(0, Ordering::SeqCst);
                self.in_use_said.store(false, Ordering::SeqCst);
                Some(session)
            }
            Err(err) => {
                let err = if err == 0 { -1 } else { err };
                self.last_open_error.store(err, Ordering::SeqCst);
                log::debug!(target: "system", "HidHide: open failed, error {err}");
                None
            }
        }
    }

    fn call(
        &self,
        session: &mut dyn ControlSession,
        code: u32,
        input: &[u8],
        out_size: usize,
    ) -> Option<Vec<u8>> {
        match session.ioctl(code, input, out_size) {
            Ok(data) => Some(data),
            Err(err) => {
                *lock(&self.last_error) = format!("HidHide driver call failed ({err}).");
                log::warn!(target: "system", "HidHide: ioctl 0x{code:08X} failed, error {err}");
                None
            }
        }
    }

    /// (ok, opened, items)
    fn get_multi(&self, code: u32) -> (bool, bool, Vec<String>) {
        let Some(mut session) = self.open() else {
            return (false, false, Vec::new());
        };
        let mut size = FIRST_LIST_SIZE;
        for _ in 0..READ_TRIES {
            if let Some(data) = self.call(session.as_mut(), code, &[], size) {
                return (true, true, decode_multi_sz(&data));
            }
            size *= 2;
        }
        (false, true, Vec::new())
    }

    /// (ok, opened)
    fn set_multi(&self, code: u32, items: &[String]) -> (bool, bool) {
        let Some(mut session) = self.open() else {
            return (false, false);
        };
        let payload = encode_multi_sz(items);
        let ok = self.call(session.as_mut(), code, &payload, 0).is_some();
        (ok, true)
    }

    /// (ok, opened, value)
    fn get_flag(&self, code: u32) -> (bool, bool, bool) {
        let Some(mut session) = self.open() else {
            return (false, false, false);
        };
        match self.call(session.as_mut(), code, &[], 1) {
            Some(data) => (true, true, data.first().is_some_and(|b| *b != 0)),
            None => (false, true, false),
        }
    }

    /// (ok, opened)
    fn set_flag(&self, code: u32, on: bool) -> (bool, bool) {
        let Some(mut session) = self.open() else {
            return (false, false);
        };
        let ok = self
            .call(session.as_mut(), code, &[u8::from(on)], 0)
            .is_some();
        (ok, true)
    }
}

impl<C: Control> HidHide for ControlHidHide<C> {
    fn driver_present(&self) -> bool {
        let present = self.open().is_some();
        self.tap(
            &|| "is HidHide there?".into(),
            present,
            present,
            &String::new,
        );
        present
    }

    fn active(&self) -> bool {
        let (ok, opened, value) = self.get_flag(IOCTL_GET_ACTIVE);
        self.tap(&|| "read cloak".into(), ok, opened, &|| {
            on_off(value).into()
        });
        value
    }

    fn set_active(&self, on: bool) -> bool {
        let (mut ok, opened) = self.set_flag(IOCTL_SET_ACTIVE, on);
        if ok {
            self.mark("cloak", Mark::Flag(on));
            let _quiet = quiet();
            ok = self.active() == on;
        }
        self.tap(&|| format!("set cloak {}", on_off(on)), ok, opened, &|| {
            if ok || !opened {
                String::new()
            } else {
                format!("HidHide still reads cloak {}", on_off(!on))
            }
        });
        ok
    }

    fn inverse(&self) -> bool {
        let (ok, opened, value) = self.get_flag(IOCTL_GET_INVERSE);
        self.tap(&|| "read mode".into(), ok, opened, &|| {
            mode_name(value).into()
        });
        value
    }

    fn set_inverse(&self, on: bool) -> bool {
        let (mut ok, opened) = self.set_flag(IOCTL_SET_INVERSE, on);
        if ok {
            self.mark("inverse", Mark::Flag(on));
            let _quiet = quiet();
            ok = self.inverse() == on;
        }
        self.tap(
            &|| format!("set mode {}", mode_name(on)),
            ok,
            opened,
            &|| {
                if ok || !opened {
                    String::new()
                } else {
                    format!("HidHide still reads {}", mode_name(!on))
                }
            },
        );
        ok
    }

    fn blacklist(&self) -> Vec<String> {
        let (ok, opened, items) = self.get_multi(IOCTL_GET_BLACKLIST);
        self.tap(&|| "read device list".into(), ok, opened, &|| {
            if ok {
                short(&items, "device", plain)
            } else {
                String::new()
            }
        });
        items
    }

    fn set_blacklist(&self, ids: &[String]) -> bool {
        let (ok, opened) = self.set_multi(IOCTL_SET_BLACKLIST, ids);
        if ok {
            self.mark("devices", Mark::List(ids.to_vec()));
        }
        self.tap(
            &|| format!("set device list {}", short(ids, "device", plain)),
            ok,
            opened,
            &String::new,
        );
        ok
    }

    fn whitelist(&self) -> Vec<String> {
        let (ok, opened, items) = self.get_multi(IOCTL_GET_WHITELIST);
        self.tap(&|| "read app list".into(), ok, opened, &|| {
            if ok {
                short(&items, "app", app_name)
            } else {
                String::new()
            }
        });
        items
    }

    fn set_whitelist(&self, paths: &[String]) -> bool {
        let (ok, opened) = self.set_multi(IOCTL_SET_WHITELIST, paths);
        if ok {
            self.mark("apps", Mark::List(paths.to_vec()));
        }
        self.tap(
            &|| format!("set app list {}", short(paths, "app", app_name)),
            ok,
            opened,
            &String::new,
        );
        ok
    }

    fn read_state(&self) -> Option<HidHideState> {
        gremlin_core::trace_response::timed("dev.hidhide_query", || {
            let _quiet = quiet();
            let mut state = HidHideState::default();
            for (slot, code) in [
                (&mut state.cloak, IOCTL_GET_ACTIVE),
                (&mut state.inverse, IOCTL_GET_INVERSE),
            ] {
                let (ok, opened, value) = self.get_flag(code);
                if !opened {
                    return None;
                }
                *slot = ok.then_some(value);
            }
            for (slot, code) in [
                (&mut state.apps, IOCTL_GET_WHITELIST),
                (&mut state.devices, IOCTL_GET_BLACKLIST),
            ] {
                let (ok, opened, items) = self.get_multi(code);
                if !opened {
                    return None;
                }
                *slot = ok.then_some(items);
            }
            Some(state)
        })
    }

    fn last_error(&self) -> String {
        lock(&self.last_error).clone()
    }

    fn last_open_error(&self) -> i32 {
        self.last_open_error.load(Ordering::SeqCst)
    }

    fn in_use_once(&self) -> bool {
        !self.in_use_said.swap(true, Ordering::SeqCst)
    }

    fn gremlin_exe(&self) -> String {
        self.control.gremlin_exe()
    }

    fn full_image_name(&self, path: &str) -> String {
        self.control.full_image_name(path)
    }

    fn driver_version(&self) -> String {
        gremlin_core::trace_response::timed("dev.driver_version", || {
            self.control
                .version_source()
                .map(driver_version)
                .unwrap_or_default()
        })
    }

    fn add_session_blacklist(&self, ids: &[String]) -> bool {
        self.set_multi(IOCTL_ADD_SESSION_BLACKLIST, ids).0
    }

    fn clear_session_blacklist(&self) -> bool {
        let Some(mut session) = self.open() else {
            return false;
        };
        self.call(session.as_mut(), IOCTL_CLR_SESSION_BLACKLIST, &[], 0)
            .is_some()
    }

    fn list_hid_devices(&self, gaming_only: bool) -> Vec<HidDevice> {
        gremlin_core::trace_response::timed("dev.hidhide_query", || {
            match self.control.hid_system() {
                Some(sys) => list_hid_devices(sys, gaming_only, &mut lock(&self.names)),
                None => Vec::new(),
            }
        })
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// The HID device list (Python: `list_hid_devices` and its helpers)

/// `GUID_NULL` as text: the container id of a device that stands alone.
pub const GUID_NULL: &str = "00000000-0000-0000-0000-000000000000";
/// The container id the system gives devices that belong to the computer itself.
pub const GUID_CONTAINER_ID_SYSTEM: &str = "00000000-0000-0000-FFFF-FFFFFFFFFFFF";
/// The name Windows gives a controller without a product string.
const GENERIC_NAME: &str = "HID-compliant game controller";
/// A container walk goes up at most this many parents.
const CONTAINER_WALK_LIMIT: usize = 12;
/// Steam virtual controllers always count as gaming devices.
const STEAM_VID: u16 = 0x28DE;
const STEAM_PIDS: [u16; 2] = [0x1142, 0x1205];

/// One row of the Hardware Hide list: the collections of one physical device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidDevice {
    /// The first collection seen.
    pub instance_id: String,
    /// Every collection of the device, in walk order.
    pub instance_ids: Vec<String>,
    /// The collections a gaming-only walk keeps; `None` for rows from another walk.
    pub gaming_ids: Option<Vec<String>>,
    pub name: String,
    pub can_hide: bool,
    pub photo: String,
    pub gaming: bool,
    /// True when no collection of the device could be opened and one was refused.
    pub open_denied: bool,
}

/// What opening one HID collection told (nothing is read when it did not open).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HidProbe {
    pub opened: bool,
    /// The open was refused (access denied or sharing violation).
    pub denied: bool,
    /// From the device's attributes; `None` when they could not be read.
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub usage_page: u16,
    pub usage: u16,
    pub product: String,
    pub vendor: String,
}

/// The OS edge of the device walk (SetupAPI, cfgmgr32, hid.dll); a fake in tests.
pub trait HidSystem: Send + Sync {
    /// Instance paths of every HIDClass device, present or not (`CM_Get_Device_ID_ListW`
    /// with `CM_GETIDLIST_FILTER_CLASS` only); empty when the list cannot be read.
    fn class_instances(&self) -> Vec<String>;
    /// Opens the HID collection of `instance`; `None` when it has no HID link at all.
    fn probe(&self, instance: &str) -> Option<HidProbe>;
    /// `DEVPKEY_Device_DeviceDesc` of the device; "" when unreadable.
    fn description(&self, instance: &str) -> String;
    /// `DEVPKEY_Device_ContainerId` as upper-case GUID text; [`GUID_NULL`] when unreadable.
    fn container_id(&self, instance: &str) -> String;
    /// The parent device's instance path; "" when it has none.
    fn parent_instance(&self, instance: &str) -> String;
}

/// Vendor and product id read from the instance path (`HID\VID_046D&PID_C216\...`).
pub fn vid_pid(instance: &str) -> (Option<u16>, Option<u16>) {
    let up = instance.to_uppercase();
    let after = |tag: &str| {
        let (_, rest) = up.split_once(tag)?;
        let digits: String = rest.chars().take(4).collect();
        u16::from_str_radix(&digits, 16).ok()
    };
    (after("VID_"), after("PID_"))
}

/// True for a device that is a game controller: a Steam virtual one, the game controls
/// usage page, or generic desktop joystick / game pad.
pub fn is_gaming(vid: u16, pid: u16, usage_page: u16, usage: u16) -> bool {
    (vid == STEAM_VID && STEAM_PIDS.contains(&pid))
        || usage_page == 0x05
        || (usage_page == 0x01 && matches!(usage, 0x04 | 0x05))
}

/// True for text that is an instance path, not a name.
pub fn looks_like_instance(text: &str) -> bool {
    let up = text.trim().to_uppercase();
    up.starts_with("HID\\") || up.starts_with("USB\\")
}

/// The trimmed text, or "" when it is empty or an instance path.
pub fn usable_name(text: &str) -> String {
    let value = text.trim();
    if value.is_empty() || looks_like_instance(value) {
        String::new()
    } else {
        value.to_owned()
    }
}

/// The friendly name: vendor and product, else the device description, never an
/// instance path.
pub fn display_name(vendor: &str, product: &str, description: &str, dill_name: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in [vendor, product] {
        let part = usable_name(part);
        if !part.is_empty() && !parts.contains(&part) {
            parts.push(part);
        }
    }
    let merged = parts.join(" ").trim().to_owned();
    if !merged.is_empty() {
        return merged;
    }
    let named = usable_name(dill_name);
    if !named.is_empty() {
        return named;
    }
    let desc = usable_name(description);
    if !desc.is_empty() && desc.to_lowercase() != GENERIC_NAME.to_lowercase() {
        return desc;
    }
    if desc.is_empty() {
        GENERIC_NAME.to_owned()
    } else {
        desc
    }
}

/// Names seen while the device could be opened, by upper-case instance path; used when a
/// later walk is refused.
pub type NameCache = HashMap<String, String>;

fn remember_name(cache: &mut NameCache, instance: &str, label: &str) {
    if !instance.is_empty()
        && !usable_name(label).is_empty()
        && label.to_lowercase() != GENERIC_NAME.to_lowercase()
    {
        cache.insert(instance.to_uppercase(), label.to_owned());
    }
}

fn cached_name(cache: &NameCache, instance: &str) -> String {
    cache
        .get(&instance.to_uppercase())
        .cloned()
        .unwrap_or_default()
}

/// HidHide's `BaseContainerDeviceInstancePath`: the topmost ancestor with the same
/// container id; "" when the container id is unreadable or the system's (the device
/// stands alone).
pub fn base_container_path(sys: &dyn HidSystem, instance: &str) -> String {
    let cid = sys.container_id(instance);
    if cid.is_empty() || cid == GUID_NULL || cid == GUID_CONTAINER_ID_SYSTEM {
        return String::new();
    }
    let mut current = instance.to_owned();
    for _ in 0..CONTAINER_WALK_LIMIT {
        let parent = sys.parent_instance(&current);
        if parent.is_empty() {
            return current;
        }
        if sys.container_id(&parent) == cid {
            current = parent;
            continue;
        }
        return current;
    }
    current
}

/// The key collections of one physical device share.
pub fn group_key(sys: &dyn HidSystem, instance: &str) -> String {
    let base = base_container_path(sys, instance);
    if base.is_empty() {
        format!("id:{}", instance.to_uppercase())
    } else {
        format!("base:{}", base.to_uppercase())
    }
}

/// The walk behind `list_hid_devices`: one row per physical device, in walk order.
/// `gaming_only` drops collections that are neither gaming nor refused to open.
pub fn list_hid_devices(
    sys: &dyn HidSystem,
    gaming_only: bool,
    cache: &mut NameCache,
) -> Vec<HidDevice> {
    struct Group {
        row: HidDevice,
        saw_open: bool,
    }
    let mut keys: Vec<String> = Vec::new();
    let mut groups: Vec<Group> = Vec::new();
    for instance in sys.class_instances() {
        if instance.to_uppercase().starts_with("USB") {
            continue;
        }
        let Some(probe) = sys.probe(&instance) else {
            continue;
        };
        let (parsed_vid, parsed_pid) = vid_pid(&instance);
        let mut vid = parsed_vid.unwrap_or(0);
        let mut pid = parsed_pid.unwrap_or(0);
        if probe.opened {
            vid = probe.vid.unwrap_or(vid);
            pid = probe.pid.unwrap_or(pid);
        }
        let (usage_page, usage) = if probe.opened {
            (probe.usage_page, probe.usage)
        } else {
            (0, 0)
        };
        let (vendor, product) = if probe.opened {
            (probe.vendor.trim(), probe.product.trim())
        } else {
            ("", "")
        };
        let denied = !probe.opened && probe.denied;
        let description = sys.description(&instance);
        let gaming = is_gaming(vid, pid, usage_page, usage);
        if gaming_only && !gaming && !denied {
            continue;
        }
        let mut label = display_name(vendor, product, &description, "");
        if probe.opened && (!vendor.is_empty() || !product.is_empty()) {
            remember_name(cache, &instance, &label);
        } else if denied {
            let cached = cached_name(cache, &instance);
            if !cached.is_empty() {
                label = cached;
            }
        }
        let key = group_key(sys, &instance);
        let index = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                keys.push(key);
                groups.push(Group {
                    row: HidDevice {
                        instance_id: instance.clone(),
                        instance_ids: Vec::new(),
                        gaming_ids: Some(Vec::new()),
                        name: label.clone(),
                        can_hide: true,
                        photo: String::new(),
                        gaming: false,
                        open_denied: false,
                    },
                    saw_open: false,
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[index];
        if !group.row.instance_ids.contains(&instance) {
            group.row.instance_ids.push(instance.clone());
        }
        if let Some(ids) = group.row.gaming_ids.as_mut() {
            if (gaming || denied) && !ids.contains(&instance) {
                ids.push(instance.clone());
            }
        }
        group.row.gaming = group.row.gaming || gaming;
        if probe.opened {
            group.saw_open = true;
            group.row.open_denied = false;
        } else if denied && !group.saw_open {
            group.row.open_denied = true;
        }
        let usable = usable_name(&label);
        if !usable.is_empty()
            && (looks_like_instance(&group.row.name)
                || usable.chars().count() > group.row.name.chars().count())
        {
            group.row.name = label;
        }
    }
    let mut out: Vec<HidDevice> = groups.into_iter().map(|g| g.row).collect();
    for row in &mut out {
        if row.name.to_lowercase() == GENERIC_NAME.to_lowercase() {
            let cached = row
                .instance_ids
                .iter()
                .map(|i| cached_name(cache, i))
                .find(|c| !c.is_empty());
            if let Some(cached) = cached {
                row.name = cached;
            }
        } else {
            for inst in &row.instance_ids {
                remember_name(cache, inst, &row.name);
            }
        }
    }
    out
}

/// The rows `list_hid_devices(.., true)` would give, from the rows of either walk: each
/// row keeps its gaming (or refused) collections; a row left with none goes. Rows
/// without `gaming_ids` are kept as they are.
pub fn gaming_only_rows(rows: &[HidDevice]) -> Vec<HidDevice> {
    let mut out = Vec::new();
    for row in rows {
        match &row.gaming_ids {
            None => out.push(row.clone()),
            Some(ids) if !ids.is_empty() => out.push(HidDevice {
                instance_ids: ids.clone(),
                instance_id: ids[0].clone(),
                ..row.clone()
            }),
            Some(_) => {}
        }
    }
    out
}

// ---------------------------------------------------------------------------
// The driver version

/// Registry keys (HKLM, 64-bit view) the HidHide installer leaves its version under.
pub const VERSION_KEYS: [&str; 2] = [
    r"SOFTWARE\Classes\Installer\Dependencies\NSS.Drivers.HidHide.x64",
    r"SOFTWARE\Classes\Installer\Dependencies\NSS.Drivers.HidHide.arm64",
];

/// A file version as `a.b.c.d` from its two 32-bit halves (`dwFileVersionMS/LS`).
pub fn format_file_version(ms: u32, ls: u32) -> String {
    format!("{}.{}.{}.{}", ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF)
}

/// The OS edge of the version lookup.
pub trait VersionSource: Send + Sync {
    /// The installer's `Version` value under HKLM `key`; `None` when absent.
    fn registry_version(&self, key: &str) -> Option<String>;
    /// The `SystemRoot` environment value.
    fn system_root(&self) -> Option<String>;
    /// A file's version text; "" when it has none or the file is missing.
    fn file_version(&self, path: &str) -> String;
}

/// `str(value or "")` of what Python's `winreg.QueryValueEx` returns for the installer's
/// `Version` value: the text of a text value, the number of a DWORD or QWORD (0 and an
/// empty value read as no version), a list's or bytes' `repr`. Not stripped (see
/// [`driver_version`]).
pub fn registry_version_text(kind: u32, data: &[u8]) -> String {
    let (text, truthy) = gremlin_core::py_repr::winreg_text(kind, data);
    if truthy {
        text
    } else {
        String::new()
    }
}

/// The installer version, then `HidHide.sys`'s file version when the registry has none.
pub fn driver_version(src: &dyn VersionSource) -> String {
    for key in VERSION_KEYS {
        if let Some(value) = src.registry_version(key) {
            let text = value.trim();
            if !text.is_empty() {
                return text.to_owned();
            }
        }
    }
    let root = src
        .system_root()
        .unwrap_or_else(|| "C:\\Windows".to_owned());
    src.file_version(&format!("{root}\\System32\\drivers\\HidHide.sys"))
}

// ---------------------------------------------------------------------------
// The real control device (Windows)

/// HidHide through `\\.\HidHide`. Never created by tests.
#[cfg(windows)]
pub type RealHidHide = ControlHidHide<win::WinControl>;

/// The real driver edge.
#[cfg(windows)]
pub fn real() -> RealHidHide {
    ControlHidHide::new(win::WinControl)
}

#[cfg(windows)]
pub mod win;

mod fake;

pub use fake::FakeHidHide;

#[cfg(test)]
mod tests;
