// SPDX-License-Identifier: GPL-3.0-only

//! Device nodes (cfgmgr32): the node of a device id, its names and maker, and whether it is disabled.

use super::consts::{
    BUS_REPORTED_DESC, CM_DRP_DEVICEDESC, CM_DRP_FRIENDLYNAME, CM_DRP_SERVICE, DEVPROP_TYPE_STRING,
    GENERIC_DESC,
};
use super::device_paths::{instance_id_from_path, is_part, maker_of, vid_pid_text};
use super::hid::hid_product;
use super::raw_input::raw_device_path;
use super::text::{from_wide, wide};
use gremlin_core::screen_saver::device_disable::{DISABLED, ENABLED, NOT_PRESENT};
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_DevNode_Registry_PropertyW, CM_Get_DevNode_Status,
    CM_Get_Device_IDW, CM_Get_Parent, CM_Locate_DevNodeW, CM_DEVNODE_STATUS_FLAGS,
    CM_LOCATE_DEVNODE_NORMAL, CM_PROB,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;

/// The ConfigFlags device property (12 S34: a device counts as disabled while its
/// ConfigFlags disabled bit is set): the Windows SDK's CM_DRP_CONFIGFLAGS, 0x0B. Python
/// read 0x0A (CM_DRP_DRIVER) by mistake until 2026-12-11; both now read 0x0B.
pub const STATUS_FLAGS_PROPERTY: u32 = 0x0B;
const DN_HAS_PROBLEM: u32 = 0x0000_0400;
const CM_PROB_DISABLED: u32 = 22;
const CONFIGFLAG_DISABLED: u32 = 0x0000_0001;

/// Python `device_status`'s decision: not located or no status = "not present"; the
/// disabled problem or the disabled config flag (read: Some) = "disabled"; else "enabled".
pub fn status_of_devnode(status: Option<(u32, u32)>, config_flags: Option<u32>) -> &'static str {
    let Some((status, problem)) = status else {
        return NOT_PRESENT;
    };
    if status & DN_HAS_PROBLEM != 0 && problem == CM_PROB_DISABLED {
        return DISABLED;
    }
    if config_flags.is_some_and(|f| f & CONFIGFLAG_DISABLED != 0) {
        return DISABLED;
    }
    ENABLED
}

/// "enabled" | "disabled" | "not present" from Windows' configuration manager (no admin).
pub fn device_status(device_id: &str) -> String {
    let Some(node) = locate_devnode(device_id) else {
        return NOT_PRESENT.into();
    };
    let mut status = CM_DEVNODE_STATUS_FLAGS(0);
    let mut problem = CM_PROB(0);
    // SAFETY: both are valid out pointers; `node` came from CM_Locate_DevNodeW.
    let rc = unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, node, 0) };
    if rc.0 != 0 {
        return NOT_PRESENT.into();
    }
    let mut flags = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: `flags` holds `size` bytes, which the call is told.
    let rc = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            STATUS_FLAGS_PROPERTY,
            None,
            Some((&mut flags as *mut u32).cast::<c_void>()),
            &mut size,
            0,
        )
    };
    status_of_devnode(Some((status.0, problem.0)), (rc.0 == 0).then_some(flags)).into()
}

fn locate_devnode(instance_id: &str) -> Option<u32> {
    let wid = wide(instance_id);
    let mut node = 0u32;
    // SAFETY: `wid` is a NUL-ended wide string; `node` is a valid out pointer.
    let rc =
        unsafe { CM_Locate_DevNodeW(&mut node, PCWSTR(wid.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) };
    (rc.0 == 0).then_some(node)
}

fn parent_node(node: u32) -> Option<u32> {
    let mut parent = 0u32;
    // SAFETY: `parent` is a valid out pointer.
    let rc = unsafe { CM_Get_Parent(&mut parent, node, 0) };
    (rc.0 == 0).then_some(parent)
}

fn device_id_of(node: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: `buf` is a valid buffer; the call takes its length from the slice.
    let rc = unsafe { CM_Get_Device_IDW(node, &mut buf, 0) };
    (rc.0 == 0).then(|| from_wide(&buf))
}

/// A string property of the device's node (DEVPKEY), "" when missing or not a string.
fn bus_desc(node: u32) -> String {
    let mut kind = DEVPROPTYPE(0);
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` holds `size` bytes, which the call is told; the key outlives the call.
    let rc = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &BUS_REPORTED_DESC,
            &mut kind,
            Some(buf.as_mut_ptr().cast::<u8>()),
            &mut size,
            0,
        )
    };
    if rc.0 != 0 || kind.0 != DEVPROP_TYPE_STRING {
        return String::new();
    }
    from_wide(&buf).trim().to_owned()
}

/// A registry property of the device's node (CM_DRP_*), "" when missing.
fn registry_property(node: u32, property: u32) -> String {
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: `buf` holds `size` bytes, which the call is told.
    let rc = unsafe {
        CM_Get_DevNode_Registry_PropertyW(
            node,
            property,
            None,
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
            0,
        )
    };
    if rc.0 != 0 {
        return String::new();
    }
    from_wide(&buf).trim().to_owned()
}

fn is_generic(name: &str) -> bool {
    GENERIC_DESC.contains(&name.to_lowercase().as_str())
}

/// (name, generic): the bus-reported name of the device or its parent, else its friendly
/// name or description.
fn devnode_name(instance_id: &str) -> (String, bool) {
    let Some(node) = locate_devnode(instance_id) else {
        return (String::new(), false);
    };
    let mut nodes = vec![node];
    if let Some(parent) = parent_node(node) {
        nodes.push(parent);
    }
    for devinst in nodes {
        let name = bus_desc(devinst);
        if !name.is_empty() && !is_generic(&name) {
            return (name, false);
        }
    }
    let mut name = registry_property(node, CM_DRP_FRIENDLYNAME);
    if name.is_empty() {
        name = registry_property(node, CM_DRP_DEVICEDESC);
    }
    let generic = name.is_empty() || is_generic(&name);
    (name, generic)
}

/// A raw input device's name for people ("" when none is found).
pub fn device_name_of(handle: u64) -> String {
    let path = raw_device_path(handle);
    if path.is_empty() {
        return String::new();
    }
    if path.to_uppercase().contains("HID#") {
        let name = hid_product(&path);
        if !name.is_empty() {
            return name;
        }
    }
    let instance = instance_id_from_path(&path);
    let (name, generic) = devnode_name(&instance);
    let vid_pid = vid_pid_text(&path);
    if !name.is_empty() && !generic {
        return name;
    }
    if !name.is_empty() && !vid_pid.is_empty() {
        return format!("{name} ({vid_pid})");
    }
    if !name.is_empty() {
        return name;
    }
    if !vid_pid.is_empty() {
        return vid_pid;
    }
    instance
}

/// The physical device a device belongs to (S3): the first device above it that is neither
/// a HID collection nor a USB interface, as an upper-case instance id; "" when Windows
/// doesn't know it.
pub fn physical_device(instance_id: &str) -> String {
    if instance_id.is_empty() {
        return String::new();
    }
    let Some(mut node) = locate_devnode(instance_id) else {
        return String::new();
    };
    let mut current = instance_id.to_uppercase();
    for _ in 0..8 {
        if !is_part(&current) {
            return current;
        }
        let Some(parent) = parent_node(node) else {
            return current;
        };
        let Some(id) = device_id_of(parent) else {
            return current;
        };
        node = parent;
        current = id.to_uppercase();
    }
    current
}

/// MAKER_VJOY, MAKER_VIGEM or "": read from the device tree only, never by opening the
/// device.
pub fn device_maker(instance_id: &str) -> &'static str {
    if instance_id.is_empty() {
        return "";
    }
    let Some(mut node) = locate_devnode(instance_id) else {
        return "";
    };
    let mut services = Vec::new();
    for _ in 0..8 {
        let mut buf = [0u16; 256];
        let mut size = std::mem::size_of_val(&buf) as u32;
        // SAFETY: `buf` holds `size` bytes, which the call is told.
        let rc = unsafe {
            CM_Get_DevNode_Registry_PropertyW(
                node,
                CM_DRP_SERVICE,
                None,
                Some(buf.as_mut_ptr().cast::<c_void>()),
                &mut size,
                0,
            )
        };
        if rc.0 == 0 {
            services.push(from_wide(&buf).trim().to_owned());
        }
        match parent_node(node) {
            Some(parent) => node = parent,
            None => break,
        }
    }
    maker_of(instance_id, &services)
}
