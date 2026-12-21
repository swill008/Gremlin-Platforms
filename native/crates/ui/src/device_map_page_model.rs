// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceMapPage`: the Device Mapping Editor's page for QML (`import Gremlin.Backend`;
//! `VkbRigEditor.qml` reads `pageW`, `pageH` and `photoWell` from it). The numbers are
//! [`crate::device_map::hardware::page_size`], the one owner (07 S68, G13): the same page the
//! saved map is stamped with, so the editor has no copy of its own.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(f64, page_w, READ = get_page_w, CONSTANT)]
        #[qproperty(f64, page_h, READ = get_page_h, CONSTANT)]
        #[qproperty(f64, photo_well, READ = get_photo_well, CONSTANT)]
        type DeviceMapPage = super::DeviceMapPageRust;

        fn get_page_w(self: &DeviceMapPage) -> f64;
        fn get_page_h(self: &DeviceMapPage) -> f64;
        fn get_photo_well(self: &DeviceMapPage) -> f64;
    }
}

use crate::device_map::hardware::page_size;

/// Rust state behind `DeviceMapPage`: none, the page is fixed.
#[derive(Default)]
pub struct DeviceMapPageRust;

/// One number of [`page_size`].
fn page_number(key: &str) -> f64 {
    page_size()
        .get(key)
        .and_then(serde_json::Value::as_f64)
        .unwrap_or_default()
}

impl qobject::DeviceMapPage {
    fn get_page_w(&self) -> f64 {
        page_number("pageW")
    }

    fn get_page_h(&self) -> f64 {
        page_number("pageH")
    }

    fn get_photo_well(&self) -> f64 {
        page_number("photoWell")
    }
}
