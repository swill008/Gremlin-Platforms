// SPDX-License-Identifier: GPL-3.0-only

//! The program's icon, version resource and Windows GUI subsystem (packaging plan P2, P3).
//! Only the `qt` build is windowed: the headless test mode (CI, the parity corpus) keeps
//! its console.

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
    // Cargo always sets this for a build script; without it the manifest path is unknown.
    let Some(dir) = std::env::var_os("CARGO_MANIFEST_DIR") else {
        println!("cargo:warning=CARGO_MANIFEST_DIR unset: segment heap manifest not embedded");
        return;
    };
    let manifest = std::path::PathBuf::from(dir).join("segment_heap.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest.display()
    );
}

fn main() {
    embed_segment_heap_manifest();
    embed(&ExeResource {
        description: "Gremlin-Platforms",
        original_name: "gremlin_platforms.exe",
        windowed: std::env::var_os("CARGO_FEATURE_QT").is_some(),
    });
}
