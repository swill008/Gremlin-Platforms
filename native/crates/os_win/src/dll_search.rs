// SPDX-License-Identifier: GPL-3.0-only

//! The DLL search order (packaging plan section 5, `SetDefaultDllDirectories`): after this
//! call a run-time `LoadLibrary` (Qt plugins, the Python extension modules, the driver
//! DLLs, anything delay-loaded) looks only in the program's own folder and `System32`.
//! `PATH`, the current directory and other folders are not searched, so a second Qt or a
//! stray `vJoyInterface.dll` on the user's `PATH` is never picked up. The PyInstaller
//! exe had a runtime hook for this; a Rust exe has none.
//!
//! It does not change how the exe's own static imports (Qt6Core.dll and the others beside
//! it) were found: Windows already looked in the exe's folder first for those, before
//! `main` ran. Drivers are loaded by full path from their folders under the install
//! folder (`dill\dill.dll` and so on); a full path is not searched at all, but that DLL's
//! own imports are, which is why this runs first thing in `main`.

use windows::Win32::System::LibraryLoader::{
    SetDefaultDllDirectories, LOAD_LIBRARY_FLAGS, LOAD_LIBRARY_SEARCH_APPLICATION_DIR,
    LOAD_LIBRARY_SEARCH_SYSTEM32,
};

/// The two folders searched: the application's and `System32`.
pub const APPLICATION_AND_SYSTEM: LOAD_LIBRARY_FLAGS =
    LOAD_LIBRARY_FLAGS(LOAD_LIBRARY_SEARCH_APPLICATION_DIR.0 | LOAD_LIBRARY_SEARCH_SYSTEM32.0);

/// Passes the flags to `set` (the Windows call, or a fake in a test) and words a failure.
fn restrict_with(set: impl FnOnce(LOAD_LIBRARY_FLAGS) -> Result<(), String>) -> Result<(), String> {
    set(APPLICATION_AND_SYSTEM).map_err(|e| format!("SetDefaultDllDirectories failed: {e}"))
}

/// Limits the process's DLL search to the application and system folders. Call it first
/// thing in `main`, before any library is loaded at run time. A failure is logged (the
/// log may not be started yet, so it can be lost) and returned; the program still runs
/// with the default search order.
pub fn restrict_to_application_and_system() -> Result<(), String> {
    let result = restrict_with(|flags| {
        // SAFETY: a plain call with flag values; it only changes this process's search order.
        unsafe { SetDefaultDllDirectories(flags) }.map_err(|e| e.to_string())
    });
    if let Err(message) = &result {
        log::warn!("{message}");
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_for_the_application_and_system_folders_only() {
        let mut seen = None;
        restrict_with(|flags| {
            seen = Some(flags.0);
            Ok(())
        })
        .unwrap_or_default();
        // 0x200 application dir | 0x800 System32; no user dirs (PATH), no default dirs.
        assert_eq!(seen, Some(0x0A00));
    }

    #[test]
    fn a_failure_is_worded_with_the_call_name() {
        let err = restrict_with(|_| Err("denied".into())).unwrap_err();
        assert_eq!(err, "SetDefaultDllDirectories failed: denied");
    }
}
