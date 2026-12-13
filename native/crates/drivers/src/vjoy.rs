// SPDX-License-Identifier: GPL-3.0-only

//! vJoyInterface.dll: declarations and loader.
//!
//! Every `BOOL` in the vJoy header is [`Bool`] (4 bytes). In a test run (this crate's tests, a
//! process that called [`mark_test_run`]: other crates' tests, test mode, the test harness's
//! program) the loader refuses the real `vJoyInterface.dll` unless `GREMLIN_REAL_VJOY=1`:
//! loading it in a test can crash Windows. The program itself loads it, as Python's does
//! (Python's guard lives in its test setup, not in the program).

use core::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use libloading::Library;

use crate::abi::Bool;
use crate::dll::open;
use crate::DllError;

/// The DLL's file name.
pub const DLL_NAME: &str = "vJoyInterface.dll";

/// The environment variable that allows loading the real vJoy DLL.
pub const REAL_VJOY_ENV: &str = "GREMLIN_REAL_VJOY";

pub type VJoyEnabledFn = unsafe extern "C" fn() -> Bool;
pub type GetVJoyVersionFn = unsafe extern "C" fn() -> i16;
/// Returns a NUL-terminated UTF-16 string owned by the DLL.
pub type GetVJoyStringFn = unsafe extern "C" fn() -> *const u16;
/// `enum VjdStat`.
pub type GetVJDStatusFn = unsafe extern "C" fn(u32) -> i32;
pub type GetOwnerPidFn = unsafe extern "C" fn(u32) -> i32;
pub type GetVJDAxisExistFn = unsafe extern "C" fn(u32, u32) -> Bool;
pub type GetVJDAxisLimitFn = unsafe extern "C" fn(u32, u32, *mut i32) -> Bool;
pub type GetVJDCountFn = unsafe extern "C" fn(u32) -> i32;
pub type DeviceBoolFn = unsafe extern "C" fn(u32) -> Bool;
pub type RelinquishVJDFn = unsafe extern "C" fn(u32);
pub type UpdateVJDFn = unsafe extern "C" fn(u32, *mut c_void) -> Bool;
pub type ResetAllFn = unsafe extern "C" fn();
/// (value, device id, axis usage)
pub type SetAxisFn = unsafe extern "C" fn(i32, u32, u32) -> Bool;
/// (pressed, device id, button number)
pub type SetBtnFn = unsafe extern "C" fn(Bool, u32, u8) -> Bool;
/// (direction 0-3 or -1, device id, hat number)
pub type SetDiscPovFn = unsafe extern "C" fn(i32, u32, u8) -> Bool;
/// (hundredths of a degree or 0xFFFFFFFF, device id, hat number)
pub type SetContPovFn = unsafe extern "C" fn(u32, u32, u8) -> Bool;

dll_functions! {
    /// Every vJoyInterface.dll export the program uses.
    pub struct VJoyFunctions {
        vjoy_enabled: VJoyEnabledFn = "vJoyEnabled",
        get_vjoy_version: GetVJoyVersionFn = "GetvJoyVersion",
        get_vjoy_product_string: GetVJoyStringFn = "GetvJoyProductString",
        get_vjoy_manufacturer_string: GetVJoyStringFn = "GetvJoyManufacturerString",
        get_vjoy_serial_number_string: GetVJoyStringFn = "GetvJoySerialNumberString",
        get_vjd_status: GetVJDStatusFn = "GetVJDStatus",
        get_owner_pid: GetOwnerPidFn = "GetOwnerPid",
        get_vjd_axis_exist: GetVJDAxisExistFn = "GetVJDAxisExist",
        get_vjd_axis_max: GetVJDAxisLimitFn = "GetVJDAxisMax",
        get_vjd_axis_min: GetVJDAxisLimitFn = "GetVJDAxisMin",
        get_vjd_button_number: GetVJDCountFn = "GetVJDButtonNumber",
        get_vjd_disc_pov_number: GetVJDCountFn = "GetVJDDiscPovNumber",
        get_vjd_cont_pov_number: GetVJDCountFn = "GetVJDContPovNumber",
        acquire_vjd: DeviceBoolFn = "AcquireVJD",
        relinquish_vjd: RelinquishVJDFn = "RelinquishVJD",
        update_vjd: UpdateVJDFn = "UpdateVJD",
        reset_vjd: DeviceBoolFn = "ResetVJD",
        reset_all: ResetAllFn = "ResetAll",
        reset_buttons: DeviceBoolFn = "ResetButtons",
        reset_povs: DeviceBoolFn = "ResetPovs",
        set_axis: SetAxisFn = "SetAxis",
        set_btn: SetBtnFn = "SetBtn",
        set_disc_pov: SetDiscPovFn = "SetDiscPov",
        set_cont_pov: SetContPovFn = "SetContPov",
    }
}

/// True when `path` names the real vJoy DLL (file name, any case).
pub fn is_real_vjoy(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case(DLL_NAME))
}

/// Whether [`mark_test_run`] was called.
static TEST_RUN: AtomicBool = AtomicBool::new(false);

/// This process is a test run from now on: the real vJoy DLL is refused unless
/// [`REAL_VJOY_ENV`] is "1". Called by test mode, other crates' tests and the harnesses.
pub fn mark_test_run() {
    TEST_RUN.store(true, Ordering::SeqCst);
}

/// True in a test run ([`mark_test_run`], this crate's tests, or real mode off: a test exe
/// started directly has no `cfg(test)` here).
pub fn is_test_run() -> bool {
    TEST_RUN.load(Ordering::SeqCst) || cfg!(test) || gremlin_core::real_mode::refused()
}

/// True when `path` may be loaded in a test run, given the value of [`REAL_VJOY_ENV`].
pub fn load_allowed(path: &Path, real_vjoy_env: Option<&str>) -> bool {
    !is_real_vjoy(path) || real_vjoy_env == Some("1")
}

/// A loaded vJoy DLL. The function pointers are valid while this value lives.
pub struct VJoy {
    functions: VJoyFunctions,
    _library: Library,
}

impl VJoy {
    /// Loads the vJoy DLL from `path` and resolves every declared function. In a test run
    /// ([`is_test_run`]) the real `vJoyInterface.dll` is refused unless `GREMLIN_REAL_VJOY=1`.
    pub fn load(path: &Path) -> Result<Self, DllError> {
        let env = std::env::var(REAL_VJOY_ENV).ok();
        if is_test_run() && !load_allowed(path, env.as_deref()) {
            return Err(DllError::RealVJoyRefused {
                path: path.display().to_string(),
            });
        }
        let library = open(DLL_NAME, path)?;
        let functions = VJoyFunctions::resolve(DLL_NAME, &library)?;
        Ok(Self {
            functions,
            _library: library,
        })
    }

    /// The resolved functions; do not call them after this value is dropped.
    pub fn functions(&self) -> &VJoyFunctions {
        &self.functions
    }
}
