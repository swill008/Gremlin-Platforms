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
pub mod win {
    use super::{
        normalise_image_path, Control, ControlSession, HidProbe, HidSystem, ImagePath,
        VersionSource, GUID_NULL, VERSION_KEYS,
    };
    use core::ffi::c_void;
    use windows::core::{GUID, HSTRING, PCWSTR};
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Device_ID_ListW,
        CM_Get_Device_ID_List_SizeW, CM_Get_Parent, CM_Locate_DevNodeW,
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
        SetupDiGetDeviceInterfaceDetailW, CM_LOCATE_DEVNODE_FLAGS, DIGCF_DEVICEINTERFACE,
        SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    };
    use windows::Win32::Devices::HumanInterfaceDevice::{
        HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetManufacturerString,
        HidD_GetPreparsedData, HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
        PHIDP_PREPARSED_DATA,
    };
    use windows::Win32::Devices::Properties::{
        DEVPROPTYPE, DEVPROP_TYPE_GUID, DEVPROP_TYPE_STRING,
    };
    use windows::Win32::Foundation::{
        CloseHandle, DEVPROPKEY, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_SUCCESS,
        GENERIC_READ, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, GetFileVersionInfoSizeW, GetFileVersionInfoW, GetFinalPathNameByHandleW,
        GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, QueryDosDeviceW, VerQueryValueW,
        FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_SHARE_DELETE, FILE_SHARE_MODE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, VOLUME_NAME_NT, VS_FIXEDFILEINFO,
    };
    use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        KEY_WOW64_64KEY, REG_VALUE_TYPE,
    };
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
    use windows::Win32::System::IO::{
        CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED,
    };

    /// The control device path.
    const DEVICE_PATH: &str = "\\\\.\\HidHide";
    /// How long one IOCTL may take before it is cancelled.
    const IOCTL_WAIT_MS: u32 = 5000;
    /// How long a cancelled IOCTL may take to finish.
    const CANCEL_WAIT_MS: u32 = 1000;
    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    const SHARE_ALL: FILE_SHARE_MODE =
        FILE_SHARE_MODE(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0);

    /// An owned handle, closed on drop.
    struct Owned(HANDLE);

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the handle is owned by this value and closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn win32_code(e: &windows::core::Error) -> i32 {
        let h = e.code().0 as u32;
        if h & 0xFFFF_0000 == 0x8007_0000 {
            (h & 0xFFFF) as i32
        } else {
            h as i32
        }
    }

    /// The OS side of [`super::RealHidHide`].
    pub struct WinControl;

    struct WinSession {
        device: Owned,
        event: Owned,
    }

    impl Control for WinControl {
        fn open(&self) -> Result<Box<dyn ControlSession>, i32> {
            if gremlin_core::real_mode::refused() {
                // ERROR_ACCESS_DENIED: real ports are off (not the real program, or a test).
                return Err(5);
            }
            // SAFETY: a plain open of a fixed device path; no pointers are kept.
            let device = unsafe {
                CreateFileW(
                    &HSTRING::from(DEVICE_PATH),
                    GENERIC_READ.0,
                    SHARE_ALL,
                    None,
                    OPEN_EXISTING,
                    FILE_FLAG_OVERLAPPED,
                    None,
                )
            }
            .map(Owned)
            .map_err(|e| win32_code(&e))?;
            // SAFETY: creates an unnamed manual-reset event owned by the session.
            let event = unsafe { CreateEventW(None, true, false, None) }
                .map(Owned)
                .map_err(|e| win32_code(&e))?;
            Ok(Box::new(WinSession { device, event }))
        }

        fn gremlin_exe(&self) -> String {
            let mut buf = vec![0u16; 32768];
            // SAFETY: fills `buf` with this process's image path; the length is its size.
            let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
            if len > 0 && len < buf.len() {
                return String::from_utf16_lossy(&buf[..len]);
            }
            std::env::current_exe()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        }

        fn hid_system(&self) -> Option<&dyn HidSystem> {
            Some(&WinHid)
        }

        fn version_source(&self) -> Option<&dyn VersionSource> {
            Some(&WinVersion)
        }

        fn full_image_name(&self, path: &str) -> String {
            match normalise_image_path(path) {
                None => String::new(),
                Some(ImagePath::Final(text)) => text,
                Some(ImagePath::Dos(text)) => nt_image_path(&text)
                    .or_else(|| volume_image_path(&text))
                    .unwrap_or_default(),
            }
        }
    }

    impl ControlSession for WinSession {
        fn ioctl(&mut self, code: u32, input: &[u8], out_size: usize) -> Result<Vec<u8>, i32> {
            let mut out = vec![0u8; out_size];
            let mut ov = Box::new(OVERLAPPED {
                hEvent: self.event.0,
                ..Default::default()
            });
            let ovp: *mut OVERLAPPED = &mut *ov;
            let mut returned = 0u32;
            let in_ptr = (!input.is_empty()).then_some(input.as_ptr().cast::<c_void>());
            let out_ptr = (!out.is_empty()).then_some(out.as_mut_ptr().cast::<c_void>());
            // SAFETY: `input`, `out` and `ov` outlive the call; if the I/O has not ended
            // by the end of this function the buffers are leaked (below), never freed.
            let started = unsafe {
                DeviceIoControl(
                    self.device.0,
                    code,
                    in_ptr,
                    input.len() as u32,
                    out_ptr,
                    out.len() as u32,
                    Some(&mut returned),
                    Some(ovp),
                )
            };
            if let Err(e) = started {
                let err = win32_code(&e);
                if err != ERROR_IO_PENDING.0 as i32 {
                    return Err(err);
                }
                // SAFETY: waits on the session's own event, bounded.
                let waited = unsafe { WaitForSingleObject(self.event.0, IOCTL_WAIT_MS) };
                if waited != WAIT_OBJECT_0 {
                    // SAFETY: cancels only this OVERLAPPED's I/O, then waits a bounded time.
                    unsafe {
                        let _ = CancelIoEx(self.device.0, Some(ovp));
                        WaitForSingleObject(self.event.0, CANCEL_WAIT_MS);
                    }
                }
            }
            // SAFETY: `ov` belongs to the I/O started above on this handle; does not wait.
            match unsafe { GetOverlappedResult(self.device.0, ovp, &mut returned, false) } {
                Ok(()) => {
                    out.truncate(returned as usize);
                    Ok(out)
                }
                Err(e) => {
                    let err = win32_code(&e);
                    if err == ERROR_IO_INCOMPLETE.0 as i32 {
                        // The kernel may still write: never free these.
                        Box::leak(ov);
                        std::mem::forget(out);
                    }
                    Err(err)
                }
            }
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn from_wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    // -----------------------------------------------------------------------
    // The device walk and the version lookup

    const CR_SUCCESS: u32 = 0;
    const CM_GETIDLIST_FILTER_CLASS: u32 = 0x0000_0200;
    const CM_LOCATE_DEVNODE_PHANTOM: u32 = 1;
    const HID_CLASS: &str = "{745A17A0-74D3-11D0-B6FE-00A0C90F57DA}";
    /// A device-property read may need this many bytes at most.
    const PROPERTY_LIMIT: usize = 4096;
    /// `GetFileVersionInfoSizeW` sizes above this are not a real version resource.
    const VERSION_INFO_LIMIT: u32 = 1 << 20;

    const KEY_DEVICE_DESC: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0),
        pid: 2,
    };
    const KEY_CONTAINER_ID: DEVPROPKEY = DEVPROPKEY {
        fmtid: GUID::from_u128(0x8C7ED206_3F8A_4827_B3AB_AE9E1FAEFC6C),
        pid: 2,
    };

    /// The OS side of [`HidSystem`]: SetupAPI, cfgmgr32 and hid.dll.
    pub struct WinHid;

    fn dev_node(instance: &str, flags: u32) -> Option<u32> {
        let mut node = 0u32;
        // SAFETY: writes one u32; the id is a NUL-terminated copy that lives for the call.
        let rc = unsafe {
            CM_Locate_DevNodeW(
                &mut node,
                PCWSTR(wide(instance).as_ptr()),
                CM_LOCATE_DEVNODE_FLAGS(flags),
            )
        };
        (rc.0 == CR_SUCCESS).then_some(node)
    }

    /// One device property as raw bytes and its DEVPROP type.
    fn property(instance: &str, key: &DEVPROPKEY, flags: u32) -> Option<(DEVPROPTYPE, Vec<u8>)> {
        let node = dev_node(instance, flags)?;
        let mut kind = DEVPROPTYPE(0);
        let mut size = 0u32;
        // SAFETY: a size query: no buffer is passed, `size` receives the needed length.
        unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, None, &mut size, 0) };
        if size == 0 || size as usize > PROPERTY_LIMIT {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` is `size` bytes and outlives the call.
        let rc = unsafe {
            CM_Get_DevNode_PropertyW(node, key, &mut kind, Some(buf.as_mut_ptr()), &mut size, 0)
        };
        (rc.0 == CR_SUCCESS).then(|| {
            buf.truncate(size as usize);
            (kind, buf)
        })
    }

    fn guid_text(raw: &[u8]) -> String {
        if raw.len() < 16 {
            return GUID_NULL.to_owned();
        }
        let d1 = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        let d2 = u16::from_le_bytes([raw[4], raw[5]]);
        let d3 = u16::from_le_bytes([raw[6], raw[7]]);
        let tail: String = raw[10..16].iter().map(|b| format!("{b:02X}")).collect();
        format!(
            "{d1:08X}-{d2:04X}-{d3:04X}-{:02X}{:02X}-{tail}",
            raw[8], raw[9]
        )
    }

    /// The HID interface path of one device instance; `None` when it has none.
    fn hid_link(instance: &str) -> Option<String> {
        let hid_guid = GUID::from_u128(0x4D1E55B2_F16F_11CF_88CB_001111000030);
        // SAFETY: lists the HID interfaces of one device; the instance id is a
        // NUL-terminated copy that lives for the call.
        let devs = unsafe {
            SetupDiGetClassDevsW(
                Some(&hid_guid),
                PCWSTR(wide(instance).as_ptr()),
                None,
                DIGCF_DEVICEINTERFACE,
            )
        }
        .ok()?;
        let link = (|| {
            let mut iface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: `iface` has its size set and outlives the call.
            unsafe { SetupDiEnumDeviceInterfaces(devs, None, &hid_guid, 0, &mut iface) }.ok()?;
            let mut needed = 0u32;
            // SAFETY: a size query: no detail buffer is passed.
            let _ = unsafe {
                SetupDiGetDeviceInterfaceDetailW(devs, &iface, None, 0, Some(&mut needed), None)
            };
            if !(8..=65536).contains(&needed) {
                return None;
            }
            // 8-byte aligned storage for SP_DEVICE_INTERFACE_DETAIL_DATA_W.
            let mut storage = vec![0u64; (needed as usize).div_ceil(8) + 1];
            let detail = storage
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            // SAFETY: `storage` holds at least `needed` bytes; cbSize is the fixed header size.
            unsafe {
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                SetupDiGetDeviceInterfaceDetailW(devs, &iface, Some(detail), needed, None, None)
            }
            .ok()?;
            // SAFETY: the driver wrote a NUL-terminated path at DevicePath inside `storage`.
            let path = unsafe { PCWSTR((*detail).DevicePath.as_ptr()).to_string() }.ok()?;
            Some(path)
        })();
        // SAFETY: `devs` came from SetupDiGetClassDevsW above and is destroyed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(devs) };
        link.filter(|l| l.starts_with('\\'))
    }

    fn hid_string(file: &Owned, read: unsafe fn(HANDLE, *mut c_void, u32) -> bool) -> String {
        let mut buf = [0u16; 127];
        // SAFETY: `buf` is 254 bytes, the size passed.
        let ok = unsafe { read(file.0, buf.as_mut_ptr().cast(), 254) };
        if ok {
            from_wide(&buf).trim().to_owned()
        } else {
            String::new()
        }
    }

    impl HidSystem for WinHid {
        fn class_instances(&self) -> Vec<String> {
            let filter = wide(HID_CLASS);
            let mut size = 0u32;
            // SAFETY: a size query into one u32; the filter is NUL-terminated.
            let rc = unsafe {
                CM_Get_Device_ID_List_SizeW(
                    &mut size,
                    PCWSTR(filter.as_ptr()),
                    CM_GETIDLIST_FILTER_CLASS,
                )
            };
            if rc.0 != CR_SUCCESS || !(2..=(1 << 22)).contains(&size) {
                return Vec::new();
            }
            let mut buf = vec![0u16; size as usize];
            // SAFETY: `buf` is `size` characters, the size the call was given.
            let rc = unsafe {
                CM_Get_Device_ID_ListW(PCWSTR(filter.as_ptr()), &mut buf, CM_GETIDLIST_FILTER_CLASS)
            };
            if rc.0 != CR_SUCCESS {
                return Vec::new();
            }
            buf.split(|&c| c == 0)
                .filter(|part| !part.is_empty())
                .map(String::from_utf16_lossy)
                .collect()
        }

        fn probe(&self, instance: &str) -> Option<HidProbe> {
            let link = hid_link(instance)?;
            // SAFETY: a plain read-only open of the HID interface path; the handle is
            // closed on drop.
            let opened = unsafe {
                CreateFileW(
                    &HSTRING::from(link.as_str()),
                    GENERIC_READ.0,
                    SHARE_ALL,
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            };
            let file = match opened {
                Ok(handle) => Owned(handle),
                Err(e) => {
                    let err = win32_code(&e);
                    return Some(HidProbe {
                        denied: err == 5 || err == 32,
                        ..HidProbe::default()
                    });
                }
            };
            let mut probe = HidProbe {
                opened: true,
                ..HidProbe::default()
            };
            let mut attrs = HIDD_ATTRIBUTES {
                Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32,
                ..Default::default()
            };
            // SAFETY: `attrs` has its size set and outlives the call.
            if unsafe { HidD_GetAttributes(file.0, &mut attrs) } {
                probe.vid = Some(attrs.VendorID);
                probe.pid = Some(attrs.ProductID);
            }
            let mut preparsed = PHIDP_PREPARSED_DATA::default();
            // SAFETY: on success `preparsed` is a handle freed below, after its one use.
            if unsafe { HidD_GetPreparsedData(file.0, &mut preparsed) } {
                let mut caps = HIDP_CAPS::default();
                // SAFETY: `preparsed` is valid until freed on the next line.
                let _ = unsafe { HidP_GetCaps(preparsed, &mut caps) };
                probe.usage_page = caps.UsagePage;
                probe.usage = caps.Usage;
                // SAFETY: frees the data got above, once.
                let _ = unsafe { HidD_FreePreparsedData(preparsed) };
            }
            probe.product = hid_string(&file, HidD_GetProductString);
            probe.vendor = hid_string(&file, HidD_GetManufacturerString);
            Some(probe)
        }

        fn description(&self, instance: &str) -> String {
            match property(instance, &KEY_DEVICE_DESC, 1) {
                Some((kind, raw)) if kind == DEVPROP_TYPE_STRING => {
                    let wide: Vec<u16> = raw
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|c| u16::from_le_bytes(*c))
                        .collect();
                    from_wide(&wide).trim().to_owned()
                }
                _ => String::new(),
            }
        }

        fn container_id(&self, instance: &str) -> String {
            match property(instance, &KEY_CONTAINER_ID, CM_LOCATE_DEVNODE_PHANTOM) {
                Some((kind, raw)) if kind == DEVPROP_TYPE_GUID => guid_text(&raw),
                _ => GUID_NULL.to_owned(),
            }
        }

        fn parent_instance(&self, instance: &str) -> String {
            let Some(node) = dev_node(instance, 1) else {
                return String::new();
            };
            let mut parent = 0u32;
            // SAFETY: writes one u32.
            if unsafe { CM_Get_Parent(&mut parent, node, 0) }.0 != CR_SUCCESS {
                return String::new();
            }
            let mut buf = [0u16; 512];
            // SAFETY: `buf` is 512 characters, the length the call is told.
            if unsafe { CM_Get_Device_IDW(parent, &mut buf, 0) }.0 != CR_SUCCESS {
                return String::new();
            }
            from_wide(&buf)
        }
    }

    /// The OS side of [`VersionSource`]: the registry, the environment and version resources.
    pub struct WinVersion;

    /// A registry key opened for reading, closed on drop.
    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the key is owned by this value and closed once.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    impl VersionSource for WinVersion {
        fn registry_version(&self, key: &str) -> Option<String> {
            debug_assert!(VERSION_KEYS.contains(&key));
            let mut handle = HKEY::default();
            // SAFETY: opens a key for reading; `handle` is closed by `Key`.
            let rc = unsafe {
                RegOpenKeyExW(
                    HKEY_LOCAL_MACHINE,
                    PCWSTR(wide(key).as_ptr()),
                    None,
                    KEY_READ | KEY_WOW64_64KEY,
                    &mut handle,
                )
            };
            if rc != ERROR_SUCCESS {
                return None;
            }
            let key = Key(handle);
            let name = wide("Version");
            let mut kind = REG_VALUE_TYPE(0);
            let mut bytes = 0u32;
            // SAFETY: asks for the type and size only; the out pointers are valid.
            let rc = unsafe {
                RegQueryValueExW(
                    key.0,
                    PCWSTR(name.as_ptr()),
                    None,
                    Some(&mut kind),
                    None,
                    Some(&mut bytes),
                )
            };
            if rc != ERROR_SUCCESS {
                return None;
            }
            let mut data = vec![0u8; bytes as usize + 2];
            let mut got = bytes;
            // SAFETY: `data` has `bytes` + 2 bytes; `got` says how many may be written.
            let rc = unsafe {
                RegQueryValueExW(
                    key.0,
                    PCWSTR(name.as_ptr()),
                    None,
                    Some(&mut kind),
                    Some(data.as_mut_ptr()),
                    Some(&mut got),
                )
            };
            if rc != ERROR_SUCCESS {
                return None;
            }
            data.truncate(got as usize);
            Some(super::registry_version_text(kind.0, &data))
        }

        fn system_root(&self) -> Option<String> {
            std::env::var("SystemRoot").ok()
        }

        fn file_version(&self, path: &str) -> String {
            if !std::path::Path::new(path).is_file() {
                return String::new();
            }
            let wpath = wide(path);
            let mut ignored = 0u32;
            // SAFETY: a size query on a NUL-terminated path.
            let size =
                unsafe { GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), Some(&mut ignored)) };
            if size == 0 || size > VERSION_INFO_LIMIT {
                return String::new();
            }
            let mut buf = vec![0u8; size as usize];
            // SAFETY: `buf` is `size` bytes, the size the call is given.
            if unsafe {
                GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), None, size, buf.as_mut_ptr().cast())
            }
            .is_err()
            {
                return String::new();
            }
            let mut info: *mut c_void = std::ptr::null_mut();
            let mut len = 0u32;
            // SAFETY: on success `info` points into `buf`, which outlives the read below.
            let found = unsafe {
                VerQueryValueW(
                    buf.as_ptr().cast(),
                    PCWSTR(wide("\\").as_ptr()),
                    &mut info,
                    &mut len,
                )
            };
            if !found.as_bool()
                || info.is_null()
                || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
            {
                return String::new();
            }
            // SAFETY: `info` points at `len` bytes inside `buf`, at least a VS_FIXEDFILEINFO.
            let fixed = unsafe { std::ptr::read_unaligned(info.cast::<VS_FIXEDFILEINFO>()) };
            super::format_file_version(fixed.dwFileVersionMS, fixed.dwFileVersionLS)
        }
    }

    /// The path HidHide stores, from the open file (`VOLUME_NAME_NT`).
    fn nt_image_path(path: &str) -> Option<String> {
        // SAFETY: opens the file for attribute reads only; the handle is closed on drop.
        let file = unsafe {
            CreateFileW(
                &HSTRING::from(path),
                FILE_READ_ATTRIBUTES,
                SHARE_ALL,
                None,
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                None,
            )
        }
        .map(Owned)
        .ok()?;
        let mut buf = vec![0u16; 32768];
        // SAFETY: fills `buf`; the length it returns is checked below.
        let wrote = unsafe { GetFinalPathNameByHandleW(file.0, &mut buf, VOLUME_NAME_NT) } as usize;
        if wrote == 0 || wrote >= buf.len() {
            return None;
        }
        let text = String::from_utf16_lossy(&buf[..wrote]);
        let text = text.trim();
        let text = text.strip_prefix("\\\\?\\").unwrap_or(text);
        text.to_lowercase()
            .starts_with("\\device\\")
            .then(|| text.to_owned())
    }

    /// Volume mount point plus the rest of the path, for files that cannot be opened.
    fn volume_image_path(text: &str) -> Option<String> {
        let mut mount_buf = vec![0u16; 32768];
        // SAFETY: fills `mount_buf` from a NUL-terminated copy of `text` that lives for the call.
        unsafe { GetVolumePathNameW(PCWSTR(wide(text).as_ptr()), &mut mount_buf) }.ok()?;
        let mount = from_wide(&mount_buf);
        if !text.to_lowercase().starts_with(&mount.to_lowercase()) {
            return None;
        }
        let mut volume_buf = vec![0u16; 512];
        // SAFETY: fills `volume_buf` from a NUL-terminated copy of `mount` that lives for the call.
        unsafe {
            GetVolumeNameForVolumeMountPointW(PCWSTR(wide(&mount).as_ptr()), &mut volume_buf)
        }
        .ok()?;
        let volume = from_wide(&volume_buf);
        let inner = volume.strip_prefix("\\\\?\\")?.strip_suffix('\\')?;
        let mut device_buf = vec![0u16; 1024];
        // SAFETY: fills `device_buf` from a NUL-terminated copy of `inner` that lives for the call.
        let got = unsafe { QueryDosDeviceW(PCWSTR(wide(inner).as_ptr()), Some(&mut device_buf)) };
        if got == 0 {
            return None;
        }
        let device = from_wide(&device_buf);
        let device = device.trim_end_matches('\\');
        let rest = text.get(mount.len()..)?.trim_start_matches('\\');
        Some(if rest.is_empty() {
            device.to_owned()
        } else {
            format!("{device}\\{rest}")
        })
    }
}

mod fake;

pub use fake::FakeHidHide;

#[cfg(test)]
mod tests;
