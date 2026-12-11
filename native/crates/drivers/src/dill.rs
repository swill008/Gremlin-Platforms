// SPDX-License-Identifier: GPL-3.0-only

//! dill.dll (DILL v2.0, DirectInput reader): declarations and loader.
//!
//! dill calls its callbacks on its own thread, passing the structures by value. A callback
//! may only enqueue (bounded `try_send`, no blocking, no GIL, no Qt, no info-level log; a
//! full queue drops and counts the event); the input thread drains the queue.

use std::path::Path;

use libloading::Library;

use crate::abi::{DeviceSummary, Guid, JoystickInputData};
use crate::dll::open;
use crate::DllError;

/// The DLL's file name.
pub const DLL_NAME: &str = "dill.dll";

/// `C_EVENT_CALLBACK`: one input event, on dill's thread. Only enqueues (see module docs).
pub type EventCallback = unsafe extern "C" fn(JoystickInputData);
/// `C_DEVICE_CHANGE_CALLBACK`: a device and its action (connected / removed), on dill's
/// thread. Only enqueues (see module docs).
pub type DeviceChangeCallback = unsafe extern "C" fn(DeviceSummary, u8);

/// Callback names as `driver_abi.json` lists them.
pub const CALLBACK_NAMES: &[&str] = &["C_EVENT_CALLBACK", "C_DEVICE_CHANGE_CALLBACK"];

// dill returns C++ `bool` (1 byte) from `device_exists` and `get_button`; read as `u8`
// so a stray byte value cannot be an invalid Rust `bool`.
pub type InitFn = unsafe extern "C" fn();
pub type SetInputEventCallbackFn = unsafe extern "C" fn(Option<EventCallback>);
pub type SetDeviceChangeCallbackFn = unsafe extern "C" fn(Option<DeviceChangeCallback>);
pub type GetDeviceInformationByIndexFn = unsafe extern "C" fn(u32) -> DeviceSummary;
pub type GetDeviceInformationByGuidFn = unsafe extern "C" fn(Guid) -> DeviceSummary;
pub type GetDeviceCountFn = unsafe extern "C" fn() -> u32;
pub type DeviceExistsFn = unsafe extern "C" fn(Guid) -> u8;
pub type GetAxisFn = unsafe extern "C" fn(Guid, u32) -> i32;
pub type GetButtonFn = unsafe extern "C" fn(Guid, u32) -> u8;
pub type GetHatFn = unsafe extern "C" fn(Guid, u32) -> i32;

dll_functions! {
    /// Every dill.dll export the program uses.
    pub struct DillFunctions {
        init: InitFn = "init",
        set_input_event_callback: SetInputEventCallbackFn = "set_input_event_callback",
        set_device_change_callback: SetDeviceChangeCallbackFn = "set_device_change_callback",
        get_device_information_by_index: GetDeviceInformationByIndexFn =
            "get_device_information_by_index",
        get_device_information_by_guid: GetDeviceInformationByGuidFn =
            "get_device_information_by_guid",
        get_device_count: GetDeviceCountFn = "get_device_count",
        device_exists: DeviceExistsFn = "device_exists",
        get_axis: GetAxisFn = "get_axis",
        get_button: GetButtonFn = "get_button",
        get_hat: GetHatFn = "get_hat",
    }
}

/// A loaded dill.dll. The function pointers are valid while this value lives.
pub struct Dill {
    functions: DillFunctions,
    _library: Library,
}

impl Dill {
    /// Loads dill.dll from `path` and resolves every declared function.
    pub fn load(path: &Path) -> Result<Self, DllError> {
        let library = open(DLL_NAME, path)?;
        let functions = DillFunctions::resolve(DLL_NAME, &library)?;
        Ok(Self {
            functions,
            _library: library,
        })
    }

    /// The resolved functions; do not call them after this value is dropped.
    pub fn functions(&self) -> &DillFunctions {
        &self.functions
    }
}
