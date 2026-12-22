// SPDX-License-Identifier: GPL-3.0-only

//! The graphics drivers this process has loaded, by vendor, from the module list. Looking at
//! the list never loads a driver (a test reads it before and after a full read).

use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::ProcessStatus::{
    EnumProcessModulesEx, GetModuleBaseNameW, LIST_MODULES_ALL,
};
use windows::Win32::System::Threading::GetCurrentProcess;

/// The vendor a module file name belongs to, when it is a graphics user-mode driver.
pub(super) fn vendor_of(module_file: &str) -> Option<&'static str> {
    let name = module_file.to_ascii_lowercase();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| name.starts_with(p));
    if starts(&["nvwgf2um", "nvd3dum", "nvoglv"]) {
        Some("NVIDIA")
    } else if starts(&["atidxx", "amdxc", "aticfx", "atio6a"]) {
        Some("AMD")
    } else if (name.starts_with("igd") && name.contains("umd"))
        || starts(&["igxelp", "ig9icd", "igdrcl"])
    {
        Some("Intel")
    } else {
        None
    }
}

/// The vendors of the given module names, each once, in the order they first appear.
pub(super) fn vendors_of<'a>(modules: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for module in modules {
        if let Some(vendor) = vendor_of(module) {
            if !found.iter().any(|f| f == vendor) {
                found.push(vendor.to_string());
            }
        }
    }
    found
}

/// The graphics drivers loaded in this process now (empty when the list can't be read).
pub(super) fn loaded() -> Vec<String> {
    let names = module_names();
    vendors_of(names.iter().map(String::as_str))
}

fn module_names() -> Vec<String> {
    let mut modules = vec![HMODULE::default(); 512];
    let mut needed = 0u32;
    for _ in 0..3 {
        let bytes = (modules.len() * std::mem::size_of::<HMODULE>()) as u32;
        // SAFETY: the pseudo handle needs no close; the buffer holds `bytes` bytes.
        let ok = unsafe {
            EnumProcessModulesEx(
                GetCurrentProcess(),
                modules.as_mut_ptr(),
                bytes,
                &mut needed,
                LIST_MODULES_ALL,
            )
        }
        .is_ok();
        if !ok {
            return Vec::new();
        }
        if needed <= bytes {
            modules.truncate(needed as usize / std::mem::size_of::<HMODULE>());
            break;
        }
        // More modules were loaded since the last try: grow with room to spare.
        modules = vec![HMODULE::default(); needed as usize / std::mem::size_of::<HMODULE>() + 64];
    }
    let mut names = Vec::with_capacity(modules.len());
    let mut buffer = [0u16; 260];
    for module in modules {
        // SAFETY: the pseudo handle needs no close; the buffer outlives the call.
        let len = unsafe { GetModuleBaseNameW(GetCurrentProcess(), Some(module), &mut buffer) };
        if len > 0 {
            names.push(String::from_utf16_lossy(&buffer[..len as usize]));
        }
    }
    names
}
