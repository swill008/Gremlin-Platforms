// SPDX-License-Identifier: GPL-3.0-only

//! 01 S231: Qt's graphics figures on the window lines. A fake graphics source stands in for Qt;
//! the windows come from a fake walk. Each test fails on the old code, which had neither
//! `GraphicsStats`, `GraphicsStatsSource` nor `MemorySources::graphics` (so none compiles on
//! the old code).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use time::UtcOffset;

use super::*;
use crate::clock::VirtualClock;
use crate::trace::{Tracer, MEMORY};

const LEFT: &str = "Main window";
const RIGHT: &str = "Device Mapping Editor";

/// The walk: two plain windows, no pictures.
struct Walk(Vec<WindowMemory>);

impl WindowSource for Walk {
    fn windows(&self, _top_types: usize) -> Result<Vec<WindowMemory>, String> {
        Ok(self.0.clone())
    }
}

/// Qt's statistics as the test sets them; counts its reads.
struct Stats {
    answer: Vec<(String, GraphicsStats)>,
    reads: AtomicUsize,
}

impl GraphicsStatsSource for Stats {
    fn stats(&self) -> Vec<(String, GraphicsStats)> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.answer.clone()
    }
}

fn window(title: &str) -> WindowMemory {
    WindowMemory {
        title: title.to_owned(),
        device: "own".to_owned(),
        api: "Direct3D 12".to_owned(),
        ..WindowMemory::default()
    }
}

fn figures() -> GraphicsStats {
    GraphicsStats {
        reported: true,
        allocators: vec![AllocatorStats {
            name: "memory allocator".to_owned(),
            bytes: 15 << 20,
        }],
        blocks: 41,
        buffers: 120,
        used_bytes: 12 << 20,
        unused_bytes: 3_250_000,
    }
}

/// A tracer with the given windows and graphics source, Windows selected, Tracing on.
fn tracer(windows: Vec<WindowMemory>, graphics: Option<Arc<dyn GraphicsStatsSource>>) -> Tracer {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::from_secs(1000),
    );
    let t = Tracer::new(Arc::new(clock), None).with_offset(UtcOffset::UTC);
    t.set_memory_sources(MemorySources {
        process: None,
        windows: Some(Arc::new(Walk(windows))),
        census: None,
        graphics,
    });
    t.set_memory(MemoryPart::Windows, true);
    t.set_enabled(true);
    t
}

/// The window lines written: (window, text).
fn written(t: &Tracer) -> Vec<(String, String)> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == MEMORY)
        .map(|l| (l.control, l.detail))
        .collect()
}

/// S231: a fake statistics source reaches each window's line, matched by title, in MiB with
/// one decimal; a window the source doesn't list says "none reported".
#[test]
fn a_fake_stats_source_reaches_the_window_line() {
    let source = Arc::new(Stats {
        answer: vec![(RIGHT.to_owned(), figures())],
        reads: AtomicUsize::new(0),
    });
    let t = tracer(vec![window(LEFT), window(RIGHT)], Some(source.clone()));
    t.memory_event(MemoryEvent::WindowOpened, RIGHT);
    let rows = written(&t);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].0, LEFT);
    assert!(
        rows[0].1.ends_with(" · Qt graphics: none reported"),
        "{}",
        rows[0].1
    );
    assert_eq!(rows[1].0, RIGHT);
    assert!(
        rows[1]
            .1
            .ends_with(" · Qt graphics: used 12.0 MiB, unused 3.1 MiB, 41 blocks, 120 buffers"),
        "{}",
        rows[1].1
    );
    assert_eq!(source.reads.load(Ordering::SeqCst), 1);
}

/// S231: an empty answer writes "none reported" on every window line.
#[test]
fn an_empty_stats_source_gives_none_reported() {
    let source = Arc::new(Stats {
        answer: Vec::new(),
        reads: AtomicUsize::new(0),
    });
    let t = tracer(vec![window(LEFT)], Some(source));
    t.memory_event(MemoryEvent::WindowOpened, LEFT);
    let rows = written(&t);
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0].1.ends_with(" · Qt graphics: none reported"),
        "{}",
        rows[0].1
    );
}

/// Off means off: without a statistics source the window line has no graphics part, and a
/// tick that is off never reads the source (S214).
#[test]
fn without_a_source_or_unticked_nothing_is_read_or_written() {
    let t = tracer(vec![window(LEFT)], None);
    t.memory_event(MemoryEvent::WindowOpened, LEFT);
    assert!(!written(&t)[0].1.contains("Qt graphics"));

    let source = Arc::new(Stats {
        answer: vec![(LEFT.to_owned(), figures())],
        reads: AtomicUsize::new(0),
    });
    let t = tracer(vec![window(LEFT)], Some(source.clone()));
    t.set_memory(MemoryPart::Windows, false);
    t.memory_event(MemoryEvent::WindowOpened, LEFT);
    assert!(written(&t).is_empty());
    assert_eq!(source.reads.load(Ordering::SeqCst), 0);
}

/// S231: two windows with the same title each take one entry, in order; the detail rows
/// (pictures, devices, copies) never get the graphics part.
#[test]
fn entries_match_windows_by_title_once_and_detail_rows_stay_as_they_are() {
    let one = GraphicsStats {
        blocks: 1,
        buffers: 1,
        ..figures()
    };
    let stats = vec![(LEFT.to_owned(), figures()), (LEFT.to_owned(), one.clone())];
    let windows = vec![window(LEFT), window(LEFT), window(RIGHT)];
    let per = graphics_per_window(&windows, &stats);
    assert_eq!(per, vec![figures(), one, GraphicsStats::default()]);

    let mut rows: Vec<MemoryRow> = vec![
        (LEFT.to_owned(), "first".to_owned(), false),
        (LEFT.to_owned(), "  picture a.png".to_owned(), false),
        (RIGHT.to_owned(), "second".to_owned(), false),
    ];
    add_graphics(&mut rows, &[figures(), GraphicsStats::default()]);
    assert!(rows[0].1.ends_with("41 blocks, 120 buffers"));
    assert_eq!(rows[1].1, "  picture a.png");
    assert_eq!(rows[2].1, "second · Qt graphics: none reported");
    assert!(graphics_text(&GraphicsStats {
        reported: true,
        blocks: 1,
        buffers: 1,
        ..GraphicsStats::default()
    })
    .ends_with("1 block, 1 buffer"));
}

/// 13 S131: the figures answer as JSON with their field names and read back.
#[test]
fn the_graphics_figures_answer_json_with_their_field_names() {
    let json = figures().to_json();
    assert_eq!(json["reported"], serde_json::json!(true));
    assert_eq!(json["blocks"], serde_json::json!(41));
    assert_eq!(json["buffers"], serde_json::json!(120));
    assert_eq!(json["used_bytes"], serde_json::json!(12u64 << 20));
    assert_eq!(
        json["allocators"][0]["name"],
        serde_json::json!("memory allocator")
    );
    assert_eq!(GraphicsStats::from_json(&json).unwrap(), figures());
}
