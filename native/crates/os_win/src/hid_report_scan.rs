// SPDX-License-Identifier: GPL-3.0-only

//! Refresh Devices (Screen Saver Mode 12 S12): which HID devices never go quiet (Python
//! `gremlin/hid_report_scan.py`).
//!
//! Opens every HID interface read-only, reads its input reports for a few seconds and lists
//! the ones that keep sending (a throttle or a microphone that streams reports keeps
//! Windows' idle clock at zero). Read-only: nothing is written to any device. Keyboards and
//! mice, which Windows keeps to itself, can't be opened and are skipped. Runs on the
//! caller's thread.
//!
//! * [`scan`], [`present`] and [`device_name`] are the logic, over the [`HidApi`] seam (the
//!   Windows calls `scan` makes); time goes through the core's `Clock`.
//! * [`Win32Hid`] is the real seam (SetupAPI, hid.dll, kernel32). [`Win32Hid::new`] refuses
//!   unless the real program enabled `gremlin_core::real_mode` (never in a test), so no test opens a real
//!   device; tests use a fake `HidApi`.
//!
//! A failure is a [`HidError`] that carries Python's exception class, errno and message, so
//! the trace line `failed (<repr>)` and the log line are Python's exact text.

use std::fmt;

use gremlin_core::clock::Clock;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInstanceIdW, SetupDiGetDeviceInterfaceDetailW,
    SetupDiGetDeviceRegistryPropertyW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO,
    SPDRP_DEVICEDESC, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetHidGuid, HidD_GetPreparsedData, HidD_GetProductString,
    HidP_GetCaps, HIDP_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, GENERIC_READ, HANDLE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{
    CreateEventW, Sleep, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use crate::power_requests::{py_strip, TraceFn};

/// Reports per second worth listing.
pub const MIN_RATE: f64 = 2.0;
/// The longest single wait between checks.
pub const WAIT_MS: u32 = 50;
/// The most reports taken from one device in one round.
pub const DRAIN: usize = 256;

/// One read's state (Python `DONE`, `PENDING`, `ERROR`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadState {
    Done,
    Pending,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceRate {
    pub name: String,
    pub instance_id: String,
    pub usage_page: u16,
    pub usage: u16,
    pub reports_per_s: f64,
}

/// A HID interface Windows has now; it was not opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresentDevice {
    pub instance_id: String,
    pub path: String,
    pub description: String,
}

/// A failed Windows call: the exception Python would raise, kept as its class, its errno
/// and its message so the trace and log lines carry Python's exact `repr` (for example
/// `OSError(5, 'CreateEventW failed')` or `RuntimeError('tests never read the real HID
/// devices')`). `Display` is that repr.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HidError {
    pub class: String,
    pub errno: Option<u32>,
    pub message: String,
}

impl HidError {
    /// `OSError(errno, message)`.
    pub fn os(errno: u32, message: &str) -> Self {
        Self {
            class: "OSError".to_owned(),
            errno: Some(errno),
            message: message.to_owned(),
        }
    }

    /// `OSError(message)`.
    #[cfg(test)]
    pub fn os_message(message: &str) -> Self {
        Self {
            class: "OSError".to_owned(),
            errno: None,
            message: message.to_owned(),
        }
    }

    /// `RuntimeError(message)`.
    pub fn runtime(message: &str) -> Self {
        Self {
            class: "RuntimeError".to_owned(),
            errno: None,
            message: message.to_owned(),
        }
    }

    /// Python's `repr(exception)`.
    pub fn repr(&self) -> String {
        match self.errno {
            Some(code) => format!("{}({code}, {})", self.class, py_repr_str(&self.message)),
            None => format!("{}({})", self.class, py_repr_str(&self.message)),
        }
    }
}

/// Python's `repr(str)`: single quotes unless the text has a `'` and no `"`.
pub fn py_repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\x{:02x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

impl fmt::Display for HidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.repr())
    }
}

impl std::error::Error for HidError {}

/// (device path, instance id, device description) of one HID interface.
pub type Interface = (String, String, String);

/// The Windows calls `scan` makes; [`Win32Hid`] is the real one.
pub trait HidApi {
    type Handle;
    type Op;
    fn interfaces(&self) -> Result<Vec<Interface>, HidError>;
    /// None when the device can't be opened (keyboards and mice, in use).
    fn open(&self, path: &str) -> Option<Self::Handle>;
    /// (usage page, usage, input report length); None when Windows doesn't say.
    fn info(&self, handle: &Self::Handle) -> Option<(u16, u16, u16)>;
    fn product(&self, handle: &Self::Handle) -> String;
    fn new_read(&self, handle: &Self::Handle, length: u16) -> Result<Self::Op, HidError>;
    fn submit(&self, op: &mut Self::Op) -> Result<ReadState, HidError>;
    fn check(&self, op: &mut Self::Op) -> Result<ReadState, HidError>;
    /// Waits until one read finishes or `timeout_ms` passes.
    fn wait(&self, ops: &[&Self::Op], timeout_ms: u32);
    fn cancel(&self, op: &mut Self::Op);
    fn free(&self, op: Self::Op);
    fn close(&self, handle: Self::Handle);
}

struct Device<A: HidApi> {
    handle: A::Handle,
    name: String,
    instance_id: String,
    usage_page: u16,
    usage: u16,
    /// A read was set up (Python `op is not None`); the op itself is taken at the cleanup.
    reading: bool,
    op: Option<A::Op>,
    state: Option<ReadState>,
    count: u64,
}

/// The HID devices connected now (S21, S43); none is opened.
pub fn present<A: HidApi>(api: &A) -> Result<Vec<PresentDevice>, HidError> {
    Ok(api
        .interfaces()?
        .into_iter()
        .map(|(path, instance_id, description)| PresentDevice {
            instance_id,
            path,
            description,
        })
        .collect())
}

/// A device's name as [`scan`] gives it; opens the device to read it.
pub fn device_name<A: HidApi>(device: &PresentDevice, api: &A) -> String {
    let Some(handle) = api.open(&device.path) else {
        return String::new();
    };
    let product = api.product(&handle);
    api.close(handle);
    if !product.is_empty() {
        product
    } else if !device.description.is_empty() {
        device.description.clone()
    } else {
        device.instance_id.clone()
    }
}

/// Devices sending at least [`MIN_RATE`] input reports a second, highest first. Empty when
/// `should_stop()` turned true.
pub fn scan<A: HidApi>(
    api: &A,
    seconds: f64,
    should_stop: &dyn Fn() -> bool,
    clock: &dyn Clock,
    trace: TraceFn,
) -> Result<Vec<DeviceRate>, HidError> {
    let result = scan_inner(api, seconds, should_stop, clock, trace);
    if let Err(error) = &result {
        report_failure(error, trace);
    }
    result
}

/// [`scan`] on the real devices; refuses (with the failure traced and logged) under a test.
pub fn scan_real(
    seconds: f64,
    should_stop: &dyn Fn() -> bool,
    clock: &dyn Clock,
    trace: TraceFn,
) -> Result<Vec<DeviceRate>, HidError> {
    match Win32Hid::new() {
        Ok(api) => scan(&api, seconds, should_stop, clock, trace),
        Err(error) => {
            report_failure(&error, trace);
            Err(error)
        }
    }
}

fn report_failure(error: &HidError, trace: TraceFn) {
    trace(&format!("Refresh Devices: failed ({error})"));
    log::warn!(target: "system", "Screen Saver Mode: Refresh Devices failed: {error}");
}

fn secs(clock: &dyn Clock) -> f64 {
    clock.monotonic().as_secs_f64()
}

/// Python `format(x, "g")`: six significant digits, no trailing zeros.
pub fn format_g(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "nan".to_owned()
        } else if value < 0.0 {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let strip = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s.to_owned()
        }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", strip(mantissa), exp.abs());
    }
    let decimals = usize::try_from(5 - exp).unwrap_or(0);
    strip(&format!("{value:.decimals$}"))
}

enum Finished {
    Stopped,
    /// Elapsed seconds.
    Read(f64),
}

fn scan_inner<A: HidApi>(
    api: &A,
    seconds: f64,
    should_stop: &dyn Fn() -> bool,
    clock: &dyn Clock,
    trace: TraceFn,
) -> Result<Vec<DeviceRate>, HidError> {
    let mut devices: Vec<Device<A>> = Vec::new();
    let mut not_opened = 0usize;
    let outcome = read_all(
        api,
        seconds,
        should_stop,
        clock,
        trace,
        &mut devices,
        &mut not_opened,
    );
    // Whatever happened: cancel what is pending, free every read, close every handle.
    let mut rows: Vec<(String, String, u16, u16, u64, bool)> = Vec::new();
    for mut dev in devices {
        if let Some(mut op) = dev.op.take() {
            if dev.state == Some(ReadState::Pending) {
                api.cancel(&mut op);
            }
            api.free(op);
        }
        api.close(dev.handle);
        rows.push((
            dev.name,
            dev.instance_id,
            dev.usage_page,
            dev.usage,
            dev.count,
            dev.reading,
        ));
    }
    let elapsed = match outcome? {
        Finished::Stopped => return Ok(Vec::new()),
        Finished::Read(elapsed) => elapsed,
    };
    let mut rates: Vec<DeviceRate> = rows
        .iter()
        .filter(|r| r.5)
        .map(|r| DeviceRate {
            name: r.0.clone(),
            instance_id: r.1.clone(),
            usage_page: r.2,
            usage: r.3,
            reports_per_s: r.4 as f64 / elapsed,
        })
        .collect();
    trace(&format!(
        "Refresh Devices: {} read, {} without input reports, {not_opened} could not be opened",
        rates.len(),
        rows.len() - rates.len(),
    ));
    let mut by_rate: Vec<&DeviceRate> = rates.iter().collect();
    by_rate.sort_by(|a, b| b.reports_per_s.total_cmp(&a.reports_per_s));
    for r in by_rate {
        let listed = if r.reports_per_s >= MIN_RATE {
            "listed"
        } else {
            "quiet"
        };
        trace(&format!(
            "  {} ({}, usage {:#04x}/{:#04x}): {:.1} reports/s, {listed}",
            r.name, r.instance_id, r.usage_page, r.usage, r.reports_per_s
        ));
    }
    rates.retain(|r| r.reports_per_s >= MIN_RATE);
    rates.sort_by(|a, b| b.reports_per_s.total_cmp(&a.reports_per_s));
    trace(&format!(
        "Refresh Devices: {} devices never go quiet",
        rates.len()
    ));
    Ok(rates)
}

fn read_all<A: HidApi>(
    api: &A,
    seconds: f64,
    should_stop: &dyn Fn() -> bool,
    clock: &dyn Clock,
    trace: TraceFn,
    devices: &mut Vec<Device<A>>,
    not_opened: &mut usize,
) -> Result<Finished, HidError> {
    let interfaces = api.interfaces()?;
    trace(&format!(
        "Refresh Devices: {} HID interfaces, reading {} s",
        interfaces.len(),
        format_g(seconds)
    ));
    for (path, instance_id, description) in interfaces {
        if should_stop() {
            trace("Refresh Devices: stopped");
            return Ok(Finished::Stopped);
        }
        let Some(handle) = api.open(&path) else {
            *not_opened += 1;
            continue;
        };
        let mut dev = Device::<A> {
            handle,
            name: String::new(),
            instance_id: instance_id.clone(),
            usage_page: 0,
            usage: 0,
            reading: false,
            op: None,
            state: None,
            count: 0,
        };
        let info = api.info(&dev.handle);
        if let Some((page, usage, length)) = info.filter(|i| i.2 > 0) {
            dev.usage_page = page;
            dev.usage = usage;
            let product = api.product(&dev.handle);
            dev.name = if !product.is_empty() {
                product
            } else if !description.is_empty() {
                description
            } else {
                instance_id
            };
            // Pushed first so the cleanup closes the handle even when this fails.
            devices.push(dev);
            let last = devices.len() - 1;
            let op = api.new_read(&devices[last].handle, length)?;
            devices[last].op = Some(op);
            devices[last].reading = true;
        } else {
            devices.push(dev);
        }
    }
    let reading: Vec<usize> = (0..devices.len()).filter(|&i| devices[i].reading).collect();
    let start = secs(clock);
    let deadline = start + seconds;
    for &i in &reading {
        let state = match devices[i].op.as_mut() {
            Some(op) => api.submit(op)?,
            None => continue,
        };
        take(api, &mut devices[i], state)?;
    }
    loop {
        if should_stop() {
            trace("Refresh Devices: stopped");
            return Ok(Finished::Stopped);
        }
        let now = secs(clock);
        if now >= deadline {
            break;
        }
        let pending: Vec<usize> = reading
            .iter()
            .copied()
            .filter(|&i| devices[i].state == Some(ReadState::Pending))
            .collect();
        if pending.is_empty() {
            let wait = (f64::from(WAIT_MS) / 1000.0).min(deadline - now);
            clock.sleep(std::time::Duration::from_secs_f64(wait.max(0.0)));
            continue;
        }
        let left_ms = ((deadline - now) * 1000.0) as i64;
        let timeout_ms = left_ms.min(i64::from(WAIT_MS)).max(1) as u32;
        {
            let ops: Vec<&A::Op> = pending
                .iter()
                .filter_map(|&i| devices[i].op.as_ref())
                .collect();
            api.wait(&ops, timeout_ms);
        }
        if secs(clock) > deadline {
            break;
        }
        for &i in &reading {
            if devices[i].state == Some(ReadState::Pending) {
                let state = match devices[i].op.as_mut() {
                    Some(op) => api.check(op)?,
                    None => continue,
                };
                take(api, &mut devices[i], state)?;
            }
        }
    }
    Ok(Finished::Read((secs(clock) - start).max(1e-6)))
}

/// Counts finished reads and starts the next until one is pending.
fn take<A: HidApi>(api: &A, dev: &mut Device<A>, state: ReadState) -> Result<(), HidError> {
    let mut state = state;
    let mut taken = 0;
    while state == ReadState::Done && taken < DRAIN {
        dev.count += 1;
        taken += 1;
        state = match dev.op.as_mut() {
            Some(op) => api.submit(op)?,
            None => break,
        };
    }
    dev.state = Some(state);
    Ok(())
}

// Windows ---------------------------------------------------------------------

/// True unless the real program enabled real mode, and under any test: no device is opened.
fn under_test() -> bool {
    cfg!(test) || gremlin_core::real_mode::refused()
}

/// One device's read: its buffer, OVERLAPPED and event stay alive (boxed, so their address
/// does not move) until [`HidApi::free`], after any pending read has been cancelled and has
/// finished.
pub struct Read {
    handle: HANDLE,
    buffer: Vec<u8>,
    overlapped: OVERLAPPED,
    event: HANDLE,
}

/// The real Windows calls (SetupAPI, hid.dll, kernel32).
#[derive(Debug)]
pub struct Win32Hid {
    _private: (),
}

impl Win32Hid {
    /// Refuses under any cargo test (Python: "tests never read the real HID devices").
    pub fn new() -> Result<Self, HidError> {
        if under_test() {
            return Err(HidError::runtime("tests never read the real HID devices"));
        }
        Ok(Self { _private: () })
    }
}

fn os_error(call: &str, code: u32) -> HidError {
    HidError::os(code, &format!("{call} failed"))
}

fn from_wide(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

impl HidApi for Win32Hid {
    type Handle = HANDLE;
    type Op = Box<Read>;

    /// (device path, instance id, device description) of each present HID interface.
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        if under_test() {
            return Err(HidError::runtime("tests never read the real HID devices"));
        }
        // SAFETY: no arguments; gives the HID class GUID.
        let guid = unsafe { HidD_GetHidGuid() };
        // SAFETY: lists the present HID interfaces; the list is destroyed below.
        let list = match unsafe {
            SetupDiGetClassDevsW(
                Some(&guid),
                PCWSTR::null(),
                None,
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            )
        } {
            Ok(list) => list,
            Err(_) => return Ok(Vec::new()),
        };
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut iface = SP_DEVICE_INTERFACE_DATA {
                cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            // SAFETY: `iface` has its size set and outlives the call.
            if unsafe { SetupDiEnumDeviceInterfaces(list, None, &guid, index, &mut iface) }.is_err()
            {
                break;
            }
            index += 1;
            if let Some(found) = interface_of(list, &iface) {
                out.push(found);
            }
        }
        // SAFETY: `list` came from SetupDiGetClassDevsW and is destroyed once.
        let _ = unsafe { SetupDiDestroyDeviceInfoList(list) };
        Ok(out)
    }

    fn open(&self, path: &str) -> Option<HANDLE> {
        if under_test() {
            return None;
        }
        let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: a read-only, overlapped open of a HID interface path; the handle is closed
        // by `close`.
        let handle = unsafe {
            CreateFileW(
                PCWSTR(wide.as_ptr()),
                GENERIC_READ.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
        };
        match handle {
            Ok(h) if !h.is_invalid() && !h.0.is_null() => Some(h),
            _ => None,
        }
    }

    /// (usage page, usage, input report length).
    fn info(&self, handle: &HANDLE) -> Option<(u16, u16, u16)> {
        let mut preparsed = PHIDP_PREPARSED_DATA::default();
        // SAFETY: on success `preparsed` is freed below after its one use.
        if !unsafe { HidD_GetPreparsedData(*handle, &mut preparsed) } {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        // SAFETY: `preparsed` is valid until freed on the next call.
        let status = unsafe { HidP_GetCaps(preparsed, &mut caps) };
        // SAFETY: frees the data got above, once.
        let _ = unsafe { HidD_FreePreparsedData(preparsed) };
        if status.0 as u32 != 0x0011_0000 {
            // HIDP_STATUS_SUCCESS
            return None;
        }
        Some((caps.UsagePage, caps.Usage, caps.InputReportByteLength))
    }

    fn product(&self, handle: &HANDLE) -> String {
        let mut buf = [0u16; 256];
        // SAFETY: the buffer is 512 bytes, the size passed.
        let ok = unsafe {
            HidD_GetProductString(
                *handle,
                buf.as_mut_ptr().cast(),
                std::mem::size_of_val(&buf) as u32,
            )
        };
        if ok {
            py_strip(&from_wide(&buf)).to_owned()
        } else {
            String::new()
        }
    }

    fn new_read(&self, handle: &HANDLE, length: u16) -> Result<Box<Read>, HidError> {
        // SAFETY: a manual-reset, unnamed event; closed by `free`.
        let event = unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
            .map_err(|e| os_error("CreateEventW", (e.code().0 as u32) & 0xFFFF))?;
        Ok(Box::new(Read {
            handle: *handle,
            buffer: vec![0u8; usize::from(length)],
            overlapped: OVERLAPPED {
                hEvent: event,
                ..Default::default()
            },
            event,
        }))
    }

    fn submit(&self, op: &mut Box<Read>) -> Result<ReadState, HidError> {
        let read = &mut **op;
        let mut got = 0u32;
        // SAFETY: the buffer and OVERLAPPED are boxed and stay alive until `free`, after any
        // pending read was cancelled and finished.
        let result = unsafe {
            ReadFile(
                read.handle,
                Some(&mut read.buffer),
                Some(&mut got),
                Some(&mut read.overlapped),
            )
        };
        Ok(match result {
            Ok(()) => ReadState::Done,
            Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => ReadState::Pending,
            Err(_) => ReadState::Error,
        })
    }

    fn check(&self, op: &mut Box<Read>) -> Result<ReadState, HidError> {
        let read = &mut **op;
        let mut got = 0u32;
        // SAFETY: the OVERLAPPED is the one given to ReadFile; a non-waiting query.
        let result = unsafe { GetOverlappedResult(read.handle, &read.overlapped, &mut got, false) };
        Ok(match result {
            Ok(()) => ReadState::Done,
            Err(e) if e.code() == ERROR_IO_INCOMPLETE.to_hresult() => ReadState::Pending,
            Err(_) => ReadState::Error,
        })
    }

    /// Waits until one read finishes or `timeout_ms` passes.
    fn wait(&self, ops: &[&Box<Read>], timeout_ms: u32) {
        if ops.is_empty() {
            return;
        }
        if ops.len() > 64 {
            // MAXIMUM_WAIT_OBJECTS
            // SAFETY: a plain bounded sleep.
            unsafe { Sleep(timeout_ms) };
            return;
        }
        let events: Vec<HANDLE> = ops.iter().map(|op| op.event).collect();
        // SAFETY: the events are open until `free`; the wait is bounded by `timeout_ms`.
        let _ = unsafe { WaitForMultipleObjects(&events, false, timeout_ms) };
    }

    /// Cancels a pending read and waits (bounded) for it to finish, so its buffer isn't
    /// freed under Windows.
    fn cancel(&self, op: &mut Box<Read>) {
        let read = &mut **op;
        // SAFETY: cancels the one read made with this OVERLAPPED, then waits up to 1 s.
        unsafe {
            let _ = CancelIoEx(read.handle, Some(&read.overlapped));
            let _ = WaitForSingleObject(read.event, 1000);
        }
    }

    fn free(&self, op: Box<Read>) {
        // SAFETY: the event came from CreateEventW and is closed once.
        let _ = unsafe { CloseHandle(op.event) };
    }

    fn close(&self, handle: HANDLE) {
        // SAFETY: the handle came from CreateFileW and is closed once.
        let _ = unsafe { CloseHandle(handle) };
    }
}

/// One enumerated interface: (path, instance id, description); None when its detail can't
/// be read.
fn interface_of(list: HDEVINFO, iface: &SP_DEVICE_INTERFACE_DATA) -> Option<Interface> {
    let mut size = 0u32;
    // SAFETY: a size query: no detail buffer is passed.
    let _ =
        unsafe { SetupDiGetDeviceInterfaceDetailW(list, iface, None, 0, Some(&mut size), None) };
    if !(8..=65536).contains(&size) {
        return None;
    }
    // 8-byte aligned storage for SP_DEVICE_INTERFACE_DETAIL_DATA_W.
    let mut storage = vec![0u64; (size as usize).div_ceil(8) + 1];
    let detail = storage
        .as_mut_ptr()
        .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    let mut devinfo = SP_DEVINFO_DATA {
        cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    // SAFETY: `storage` holds at least `size` bytes; cbSize is the fixed header size.
    let got = unsafe {
        (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        SetupDiGetDeviceInterfaceDetailW(list, iface, Some(detail), size, None, Some(&mut devinfo))
    };
    got.ok()?;
    // SAFETY: the call wrote a NUL-terminated path at DevicePath inside `storage`.
    let path = unsafe { PCWSTR((*detail).DevicePath.as_ptr()).to_string() }.ok()?;
    let mut id = [0u16; 512];
    // SAFETY: the buffer is 512 characters, the size the call knows.
    let instance_id =
        if unsafe { SetupDiGetDeviceInstanceIdW(list, &devinfo, Some(&mut id), None) }.is_ok() {
            from_wide(&id)
        } else {
            String::new()
        };
    let mut desc = [0u8; 1024];
    // SAFETY: the buffer is 1024 bytes (512 characters), as the Python code passes.
    let description = if unsafe {
        SetupDiGetDeviceRegistryPropertyW(
            list,
            &devinfo,
            SPDRP_DEVICEDESC,
            None,
            Some(&mut desc),
            None,
        )
    }
    .is_ok()
    {
        let units: Vec<u16> = desc
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        py_strip(&from_wide(&units)).to_owned()
    } else {
        String::new()
    };
    Some((path, instance_id, description))
}

#[cfg(test)]
mod tests;
