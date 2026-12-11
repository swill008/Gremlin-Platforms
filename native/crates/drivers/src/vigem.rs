// SPDX-License-Identifier: GPL-3.0-only

//! ViGEmClient.dll (virtual Xbox 360 pads): declarations and loader.

use core::ffi::c_void;
use std::path::Path;

use libloading::Library;

use crate::abi::XusbReport;
use crate::dll::open;
use crate::DllError;

/// The DLL's file name.
pub const DLL_NAME: &str = "ViGEmClient.dll";

/// `PVIGEM_CLIENT`: an opaque client handle.
pub type ClientHandle = *mut c_void;
/// `PVIGEM_TARGET`: an opaque pad handle.
pub type TargetHandle = *mut c_void;
/// `VIGEM_ERROR`; `0x20000000` is success.
pub type VigemError = u32;

pub type AllocFn = unsafe extern "C" fn() -> ClientHandle;
pub type ClientFn = unsafe extern "C" fn(ClientHandle);
pub type ConnectFn = unsafe extern "C" fn(ClientHandle) -> VigemError;
pub type TargetAllocFn = unsafe extern "C" fn() -> TargetHandle;
pub type TargetFn = unsafe extern "C" fn(TargetHandle);
pub type TargetSetIdFn = unsafe extern "C" fn(TargetHandle, u16);
pub type TargetGetIndexFn = unsafe extern "C" fn(TargetHandle) -> u32;
/// Returns `BOOLEAN` (1 byte), not `BOOL`.
pub type TargetIsAttachedFn = unsafe extern "C" fn(TargetHandle) -> u8;
pub type TargetAddRemoveFn = unsafe extern "C" fn(ClientHandle, TargetHandle) -> VigemError;
pub type X360UpdateFn = unsafe extern "C" fn(ClientHandle, TargetHandle, XusbReport) -> VigemError;
pub type X360GetUserIndexFn =
    unsafe extern "C" fn(ClientHandle, TargetHandle, *mut u32) -> VigemError;

dll_functions! {
    /// Every ViGEmClient.dll export the program uses.
    pub struct ViGEmFunctions {
        vigem_alloc: AllocFn = "vigem_alloc",
        vigem_free: ClientFn = "vigem_free",
        vigem_connect: ConnectFn = "vigem_connect",
        vigem_disconnect: ClientFn = "vigem_disconnect",
        vigem_target_x360_alloc: TargetAllocFn = "vigem_target_x360_alloc",
        vigem_target_free: TargetFn = "vigem_target_free",
        vigem_target_set_vid: TargetSetIdFn = "vigem_target_set_vid",
        vigem_target_set_pid: TargetSetIdFn = "vigem_target_set_pid",
        vigem_target_get_index: TargetGetIndexFn = "vigem_target_get_index",
        vigem_target_is_attached: TargetIsAttachedFn = "vigem_target_is_attached",
        vigem_target_add: TargetAddRemoveFn = "vigem_target_add",
        vigem_target_remove: TargetAddRemoveFn = "vigem_target_remove",
        vigem_target_x360_update: X360UpdateFn = "vigem_target_x360_update",
        vigem_target_x360_get_user_index: X360GetUserIndexFn = "vigem_target_x360_get_user_index",
    }
}

/// A loaded ViGEmClient.dll. The function pointers are valid while this value lives.
pub struct ViGEm {
    functions: ViGEmFunctions,
    _library: Library,
}

impl ViGEm {
    /// Loads ViGEmClient.dll from `path` and resolves every declared function.
    pub fn load(path: &Path) -> Result<Self, DllError> {
        let library = open(DLL_NAME, path)?;
        let functions = ViGEmFunctions::resolve(DLL_NAME, &library)?;
        Ok(Self {
            functions,
            _library: library,
        })
    }

    /// The resolved functions; do not call them after this value is dropped.
    pub fn functions(&self) -> &ViGEmFunctions {
        &self.functions
    }
}
