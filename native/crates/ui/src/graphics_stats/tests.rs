// SPDX-License-Identifier: GPL-3.0-only

//! 01 S231: the statistics read's JSON into core's structs. Each test fails on the old code,
//! which had no `graphics_stats` module (none compiles there). No Qt application is started;
//! the C++ read itself is checked by the lead's first look at a Direct3D 12 run.

use gremlin_core::trace_memory::{AllocatorStats, GraphicsStats};

use super::parse_stats;

#[test]
fn the_cpp_list_is_read_into_core_figures_by_window_title() {
    let text = r#"[
        {"title": "Main window", "stats": {"reported": false, "allocators": [],
            "blocks": 0, "buffers": 0, "used_bytes": 0, "unused_bytes": 0}},
        {"title": "Device Mapping Editor", "stats": {"reported": true,
            "allocators": [{"name": "Direct3D 12 memory allocator", "bytes": 15728640}],
            "blocks": 41, "buffers": 120, "used_bytes": 12582912, "unused_bytes": 3145728}}
    ]"#;
    let read = parse_stats(text);
    assert_eq!(read.len(), 2);
    assert_eq!(
        read[0],
        ("Main window".to_owned(), GraphicsStats::default())
    );
    assert_eq!(read[1].0, "Device Mapping Editor");
    assert_eq!(
        read[1].1,
        GraphicsStats {
            reported: true,
            allocators: vec![AllocatorStats {
                name: "Direct3D 12 memory allocator".to_owned(),
                bytes: 15 << 20,
            }],
            blocks: 41,
            buffers: 120,
            used_bytes: 12 << 20,
            unused_bytes: 3 << 20,
        }
    );
}

#[test]
fn text_that_is_not_the_list_gives_nothing_and_a_bad_entry_gives_not_reported() {
    assert!(parse_stats("").is_empty());
    assert!(parse_stats("{\"error\": \"no\"}").is_empty());
    let read = parse_stats(r#"[{"title": "W", "stats": {"reported": "yes"}}, {"stats": null}]"#);
    assert_eq!(read[0], ("W".to_owned(), GraphicsStats::default()));
    assert_eq!(read[1], (String::new(), GraphicsStats::default()));
}
