// SPDX-License-Identifier: GPL-3.0-only

//! 01 S245: the exe asks Windows for the segment heap. Reads the manifest file and `build.rs`
//! only; the built exe is checked live by the batch builder
//! (`mt.exe -inputresource:<exe>;#1 -out:...` shows `SegmentHeap`).

#![allow(clippy::unwrap_used, reason = "test code")]

use std::path::Path;

fn read(name: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(name)).unwrap()
}

#[test]
fn the_manifest_names_the_segment_heap() {
    let manifest = read("segment_heap.manifest");
    assert!(manifest.contains("urn:schemas-microsoft-com:asm.v3"));
    assert!(manifest.contains("http://schemas.microsoft.com/SMI/2020/WindowsSettings"));
    assert!(manifest.contains(">SegmentHeap</heapType>"));
    // Nothing else: no DPI or OS-compatibility entries.
    for other in [
        "dpiAware",
        "supportedOS",
        "longPathAware",
        "requestedExecutionLevel",
    ] {
        assert!(
            !manifest.contains(other),
            "{other} must not be in the manifest"
        );
    }
}

#[test]
fn build_rs_passes_the_manifest_to_the_linker() {
    let build = read("build.rs");
    assert!(build.contains("/MANIFEST:EMBED"));
    assert!(build.contains("/MANIFESTINPUT:"));
    assert!(build.contains("segment_heap.manifest"));
    assert!(build.contains("embed_segment_heap_manifest();"));
}
