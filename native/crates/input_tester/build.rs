// SPDX-License-Identifier: GPL-3.0-only

//! The exe's icon, version resource and (with `qt`) Windows GUI subsystem; and builds the QML object `InputTesterModel` (feature `qt` only) against the Qt that
//! `QMAKE` names.

include!("../../build_support/resource.rs");

/// 01 S245: the exe asks Windows for the segment heap (a manifest embedded by the MSVC linker,
/// no resource compiler step). Only the MSVC Windows target has a linker that takes it.
fn embed_segment_heap_manifest() {
    println!("cargo:rerun-if-changed=segment_heap.manifest");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }
    // Cargo sets CARGO_MANIFEST_DIR while compiling this script, so it is read at compile time.
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("segment_heap.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest.display()
    );
}

fn main() {
    embed_segment_heap_manifest();
    embed(&ExeResource {
        description: "Gremlin-Platforms Input Tester",
        original_name: "Gremlin Input Tester.exe",
        windowed: std::env::var_os("CARGO_FEATURE_QT").is_some(),
    });
    #[cfg(feature = "qt")]
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Qml")
        .qt_module("Gui")
        .files(["src/qt_model.rs"])
        .cpp_file("src/shim.cpp")
        .include_dir("include")
        .build();
}
