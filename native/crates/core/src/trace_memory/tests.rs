// SPDX-License-Identifier: GPL-3.0-only

//! The Memory and Qt categories rows (01 S214-S219): off means off, the event and 30 s lines,
//! the 10 s change-only check and the minute line, the line text, the saved ticks, the JSON.
//! Every test fails on the old code: the rows, `trace_memory` and the `Tracer::memory_*` and
//! `qt_*` methods did not exist.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::UNIX_EPOCH;

use serde_json::json;
use time::UtcOffset;

use super::*;
use crate::clock::VirtualClock;
use crate::config::{Config, Value as Setting};
use crate::trace::{Line, Tracer, MEMORY};

const MIB: u64 = 1_048_576;
const T0: Duration = Duration::from_millis(1_700_000_000_000);
const EDITOR: &str = "Device Mapping Editor";
const SCREEN: &str = r"\\.\DISPLAY2";
const CARD: &str = "NVIDIA GeForce RTX 4090";

/// All three sources in one: counts every call and answers what the test set.
#[derive(Default)]
struct Fake {
    process_reads: AtomicUsize,
    breakdowns: AtomicUsize,
    card_reads: AtomicUsize,
    walks: AtomicUsize,
    census_reads: AtomicUsize,
    counting: Mutex<Vec<bool>>,
    now: Mutex<ProcessMemory>,
    fail: Mutex<Option<String>>,
    windows: Mutex<Vec<WindowMemory>>,
    census: Mutex<CensusRead>,
}

impl Fake {
    /// Every call made to any source.
    fn calls(&self) -> usize {
        [
            &self.process_reads,
            &self.breakdowns,
            &self.card_reads,
            &self.walks,
            &self.census_reads,
        ]
        .iter()
        .map(|n| n.load(Ordering::SeqCst))
        .sum::<usize>()
            + lock(&self.counting).len()
    }

    fn set(&self, change: impl FnOnce(&mut ProcessMemory)) {
        change(&mut lock(&self.now));
    }
}

impl MemorySource for Fake {
    fn process(&self) -> Result<ProcessMemory, String> {
        self.process_reads.fetch_add(1, Ordering::SeqCst);
        let fail = lock(&self.fail).clone();
        match fail {
            Some(why) => Err(why),
            None => Ok(lock(&self.now).clone()),
        }
    }

    fn breakdown(&self, top_files: usize) -> Result<Breakdown, String> {
        self.breakdowns.fetch_add(1, Ordering::SeqCst);
        assert_eq!(top_files, BREAKDOWN_FILES);
        Ok(breakdown())
    }

    fn screen_cards(&self) -> Vec<ScreenCard> {
        self.card_reads.fetch_add(1, Ordering::SeqCst);
        vec![ScreenCard {
            screen: SCREEN.into(),
            card: CARD.into(),
        }]
    }
}

impl WindowSource for Fake {
    fn windows(&self, top_types: usize) -> Result<Vec<WindowMemory>, String> {
        self.walks.fetch_add(1, Ordering::SeqCst);
        assert_eq!(top_types, TOP_TYPES);
        Ok(lock(&self.windows).clone())
    }
}

impl CensusSource for Fake {
    fn set_counting(&self, on: bool) {
        lock(&self.counting).push(on);
    }

    fn read(&self, top: usize) -> Result<CensusRead, String> {
        self.census_reads.fetch_add(1, Ordering::SeqCst);
        assert_eq!(top, CENSUS_TOP);
        Ok(lock(&self.census).clone())
    }
}

fn base() -> ProcessMemory {
    ProcessMemory {
        private_bytes: 500 * MIB,
        private_ram_bytes: 400 * MIB,
        working_set_bytes: 450 * MIB,
        graphics: vec![CardMemory {
            card: CARD.into(),
            dedicated_bytes: 165 * MIB,
            shared_bytes: 0,
        }],
        threads: 50,
        handles: 2000,
        drivers: vec!["NVIDIA".into()],
        cpu_seconds: 12.0,
        cpu_count: 4,
        uptime_s: 100.0,
    }
}

fn breakdown() -> Breakdown {
    Breakdown {
        took_ms: 42.0,
        private_bytes: 300 * MIB,
        mapped_bytes: 447 * MIB,
        image_bytes: 120 * MIB,
        committed_bytes: 867 * MIB,
        regions: 31_204,
        files: vec![FileMemory {
            file: "Qt6Quick.dll".into(),
            committed_bytes: 12 * MIB,
        }],
        heaps: vec![
            HeapMemory {
                process_heap: true,
                committed_bytes: 80 * MIB,
                allocated_bytes: 71 * MIB,
            },
            HeapMemory {
                process_heap: false,
                committed_bytes: 2 * MIB,
                allocated_bytes: MIB,
            },
        ],
    }
}

fn editor() -> WindowMemory {
    WindowMemory {
        title: EDITOR.into(),
        device: "own".into(),
        api: "Direct3D 11".into(),
        screen: SCREEN.into(),
        drawn: [2953, 1789],
        items: 3412,
        texts: 402,
        types: vec![
            TypeCount {
                type_name: "QQuickText".into(),
                count: 402,
            },
            TypeCount {
                type_name: "QQuickRectangle".into(),
                count: 380,
            },
        ],
        pictures: vec![
            PictureMemory {
                file: "modules/vkb_evo_r/axis_xy.png".into(),
                decoded: [1408, 1408],
                shown: [600, 600],
                uses: 1,
            },
            PictureMemory {
                file: "icons/star.png".into(),
                decoded: [100, 100],
                shown: [100, 100],
                uses: 2,
            },
        ],
        devices: vec![DeviceGroup {
            device: "VKB Gladiator EVO R".into(),
            items: 120,
            pictures: 4,
            decoded_bytes: 12 * MIB,
        }],
        data_copies: vec![DataCopy {
            name: "session nodes".into(),
            chars: 1_234_567,
        }],
    }
}

/// A tracer on a test clock, no file, with the fake as all three sources.
fn tracer() -> (Tracer, VirtualClock, Arc<Fake>) {
    let clock = VirtualClock::new(UNIX_EPOCH + T0, Duration::from_secs(1000));
    let t = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    let fake = Arc::new(Fake::default());
    fake.set(|m| *m = base());
    t.set_memory_sources(MemorySources {
        process: Some(fake.clone()),
        windows: Some(fake.clone()),
        census: Some(fake.clone()),
        graphics: None,
    });
    (t, clock, fake)
}

fn step(clock: &VirtualClock, seconds: u64) {
    clock.step(Duration::from_secs(seconds));
}

fn memory(t: &Tracer) -> Vec<Line> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == MEMORY)
        .collect()
}

fn details(t: &Tracer) -> Vec<String> {
    memory(t).into_iter().map(|l| l.detail).collect()
}

/// Each line's first field: what the line is for.
fn heads(t: &Tracer) -> Vec<String> {
    details(t)
        .iter()
        .map(|d| d.split(" · ").next().unwrap_or_default().to_owned())
        .collect()
}

fn reads(n: &AtomicUsize) -> usize {
    n.load(Ordering::SeqCst)
}

fn close(a: Option<f64>, b: f64) -> bool {
    a.is_some_and(|a| (a - b).abs() < 1e-9)
}

/// 01 S214, setting 1: cleared, or selected with Tracing off, the row reads nothing, keeps
/// nothing and starts no timer; a read someone asks for works all the same.
#[test]
fn unticked_the_memory_row_reads_nothing_keeps_nothing_and_starts_no_timer() {
    let (t, clock, fake) = tracer();
    let raise_all = || {
        for event in MemoryEvent::ALL {
            t.memory_event(event, EDITOR);
        }
    };
    t.set_enabled(true);
    raise_all();
    step(&clock, 120);
    assert_eq!(fake.calls(), 0, "no source called");
    assert_eq!(clock.timers(), 0, "no timer");
    assert!(!t.memory_sampling());
    assert!(memory(&t).is_empty());

    // Selected, Tracing off: the same.
    t.set_enabled(false);
    t.set_memory_all(true);
    raise_all();
    t.memory_breakdown_lines(&breakdown());
    step(&clock, 120);
    assert_eq!(
        fake.calls(),
        0,
        "no source called, the census not told to count"
    );
    assert_eq!(clock.timers(), 0);
    assert!(!t.memory_sampling());

    // An event raised while cleared is not kept: ticking Process afterwards writes no line
    // for it.
    t.set_memory_all(false);
    t.set_enabled(true);
    raise_all();
    t.set_memory(MemoryPart::Process, true);
    assert!(t.memory_sampling());
    assert_eq!(clock.timers(), 1, "one timer: the sampler");
    assert!(crate::threads::list()
        .iter()
        .any(|i| i.name == "trace-memory" && i.timer));
    step(&clock, 5);
    assert!(memory(&t).is_empty(), "nothing kept from before the tick");
    assert_eq!(fake.calls(), 0, "nothing read before the first 10 s check");
    t.set_memory(MemoryPart::Process, false);
    assert_eq!(clock.timers(), 0, "cleared: the sampler is gone");
    assert!(!t.memory_sampling());

    // A one-off read works cleared and writes no line; processor use since the start.
    let read = t.memory_read(false);
    assert_eq!(read.process, Ok(base()));
    assert!(close(read.processor_percent, 3.0), "{read:?}");
    assert!(read.breakdown.is_none());
    assert_eq!(reads(&fake.process_reads), 1);
    assert_eq!(reads(&fake.breakdowns), 0);
    assert!(memory(&t).is_empty());
}

/// 01 S215, setting 3: an event's line is written at the sampler's next tick, and a second
/// one 30 s after the event, each with its change since the line before.
#[test]
fn an_event_writes_a_line_at_the_next_tick_and_another_30_s_after_it() {
    let (t, clock, fake) = tracer();
    t.set_memory(MemoryPart::Process, true);
    t.set_enabled(true);
    t.memory_event(MemoryEvent::WindowOpened, EDITOR);
    assert!(
        memory(&t).is_empty(),
        "the sampler writes it, not the caller"
    );
    step(&clock, 1);
    assert_eq!(
        details(&t),
        [format!(
            "window opened: {EDITOR} · private 500.0 MiB · RAM 400.0 MiB · graphics {CARD} \
             165.0 MiB · threads 50 · handles 2,000 · drivers NVIDIA · processor 3 %"
        )]
    );
    assert_eq!(memory(&t)[0].control, "Program");
    assert!(!memory(&t)[0].warning);
    // The checks at 10 s and 20 s see nothing move.
    step(&clock, 24);
    assert_eq!(details(&t).len(), 1);
    fake.set(|m| {
        m.private_bytes -= 38 * MIB + MIB / 2;
        m.threads = 48;
        m.cpu_seconds = 13.2;
        m.uptime_s = 130.0;
    });
    step(&clock, 5);
    assert_eq!(
        details(&t)[1],
        format!(
            "window opened: {EDITOR}, after 30 s · private 461.5 MiB (-38.5) · RAM 400.0 MiB \
             (+0.0) · graphics {CARD} 165.0 MiB (+0.0) · threads 48 (-2) · handles 2,000 (+0) \
             · drivers NVIDIA · processor 1 %"
        )
    );
    // Nothing moved since: no line until the minute line.
    step(&clock, 30);
    assert_eq!(details(&t).len(), 2);
}

/// 01 S215: a second event drops the line due 30 s after the first; events of the same second
/// each get their line, and only the last gets the 30 s line.
#[test]
fn a_new_event_drops_the_line_due_30_s_after_the_one_before() {
    let (t, clock, _fake) = tracer();
    t.set_memory(MemoryPart::Process, true);
    t.set_enabled(true);
    t.memory_event(MemoryEvent::WindowOpened, "Options");
    step(&clock, 1);
    step(&clock, 10);
    t.memory_event(MemoryEvent::PageLoaded, "Bindings");
    step(&clock, 1);
    step(&clock, 40);
    let settled: Vec<String> = heads(&t)
        .into_iter()
        .filter(|h| h.ends_with("after 30 s"))
        .collect();
    assert_eq!(settled, ["page loaded: Bindings, after 30 s"]);
    assert_eq!(
        heads(&t)[..2],
        ["window opened: Options", "page loaded: Bindings"]
    );

    t.memory_event(MemoryEvent::TrayIn, "");
    t.memory_event(MemoryEvent::Release, "");
    step(&clock, 1);
    let last: Vec<String> = heads(&t).into_iter().rev().take(2).collect();
    assert_eq!(last, ["memory release", "tray in"]);
    step(&clock, 30);
    assert_eq!(
        heads(&t).last().map(String::as_str),
        Some("memory release, after 30 s")
    );
    assert!(!heads(&t).contains(&"tray in, after 30 s".to_owned()));
}

/// 01 S215, setting 2: between events, every 10 s, a line only when private memory or RAM
/// moved by 1 MiB or more or a count changed, and a full line when a minute passed.
#[test]
fn between_events_a_line_only_when_something_moved_and_a_full_line_each_minute() {
    let (t, clock, fake) = tracer();
    t.set_memory(MemoryPart::Process, true);
    t.set_enabled(true);
    step(&clock, 10);
    assert_eq!(
        heads(&t),
        ["sample, every minute"],
        "no line before the first check"
    );
    step(&clock, 10);
    fake.set(|m| m.private_bytes += MIB / 2);
    step(&clock, 10);
    assert_eq!(heads(&t).len(), 1, "half a MiB is not a change");
    fake.set(|m| m.private_bytes += MIB / 2);
    step(&clock, 10);
    assert!(
        details(&t)[1].contains("private 501.0 MiB (+1.0)"),
        "{:?}",
        details(&t)
    );
    fake.set(|m| m.private_ram_bytes -= MIB);
    step(&clock, 10);
    assert!(details(&t)[2].contains("RAM 399.0 MiB (-1.0)"));
    fake.set(|m| m.handles += 1);
    step(&clock, 10);
    assert!(details(&t)[3].contains("handles 2,001 (+1)"));
    fake.set(|m| m.drivers.push("AMD".into()));
    step(&clock, 10);
    assert!(details(&t)[4].contains("drivers NVIDIA, AMD"));
    // Quiet: the next line is the minute line, 60 s after the last one (at 70 s).
    step(&clock, 50);
    assert_eq!(heads(&t).len(), 5);
    step(&clock, 10);
    assert_eq!(
        heads(&t),
        [
            "sample, every minute",
            "sample, changed",
            "sample, changed",
            "sample, changed",
            "sample, changed",
            "sample, every minute"
        ]
    );
    assert_eq!(
        reads(&fake.process_reads),
        13,
        "one read per check, 10 s to 130 s"
    );
}

/// 01 S214: clearing it or Tracing off stops the sampler and forgets its queue, its due line and
/// its last line.
#[test]
fn turning_the_row_or_tracing_off_stops_the_sampler_and_forgets_its_lines() {
    let (t, clock, _fake) = tracer();
    t.set_memory(MemoryPart::Process, true);
    t.set_enabled(true);
    t.memory_event(MemoryEvent::WindowOpened, "A");
    t.set_memory(MemoryPart::Process, false);
    assert_eq!(clock.timers(), 0);
    t.set_memory(MemoryPart::Process, true);
    step(&clock, 5);
    assert!(
        memory(&t).is_empty(),
        "the queued event went with clearing the row"
    );
    t.memory_event(MemoryEvent::WindowOpened, "B");
    step(&clock, 1);
    assert_eq!(heads(&t), ["window opened: B"]);
    t.set_enabled(false);
    assert!(!t.memory_sampling());
    assert_eq!(clock.timers(), 0);
    t.set_enabled(true);
    step(&clock, 40);
    assert_eq!(
        heads(&t),
        ["window opened: B", "sample, every minute"],
        "no 30 s line for B after Tracing went off"
    );
    assert!(
        !details(&t)[1].contains('('),
        "the line before was forgotten: no change shown"
    );
}

/// A failed read is one warning line.
#[test]
fn a_failed_read_writes_one_warning_line() {
    let (t, clock, fake) = tracer();
    *lock(&fake.fail) = Some("the counters are not there".into());
    t.set_memory(MemoryPart::Process, true);
    t.set_enabled(true);
    step(&clock, 10);
    let lines = memory(&t);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        (
            lines[0].control.as_str(),
            lines[0].detail.as_str(),
            lines[0].warning
        ),
        (
            "Program",
            "memory read failed: the counters are not there",
            true
        )
    );
    assert!(t.memory_read(false).process.is_err());
}

/// 01 S216 line text: each window with its device, screen and card, drawn size, screen
/// buffers estimate, counts and types; its pictures (the 1408 px picture shown at 600 px is
/// flagged), its devices and its data copies. Only window and page events walk.
#[test]
fn window_lines_give_each_window_its_device_screen_pictures_devices_and_copies() {
    let (t, _clock, fake) = tracer();
    *lock(&fake.windows) = vec![editor()];
    t.set_memory(MemoryPart::Windows, true);
    t.set_enabled(true);
    t.memory_event(MemoryEvent::WindowOpened, EDITOR);
    let rows: Vec<(String, String)> = memory(&t)
        .into_iter()
        .map(|l| (l.control, l.detail))
        .collect();
    let row = |text: &str| (EDITOR.to_owned(), text.to_owned());
    assert_eq!(
        rows,
        [
            row(&format!(
                "own graphics device · Direct3D 11 on {SCREEN} ({CARD}) · drawn 2953x1789 px · \
                 screen buffers about 40.3 MiB (estimate) · 3,412 items · 402 texts · types \
                 QQuickText 402, QQuickRectangle 380 · 2 pictures, decoded 7.6 MiB, 1 decoded \
                 bigger than shown · walk 0.0 ms"
            )),
            row(
                "  picture modules/vkb_evo_r/axis_xy.png · decoded 1408x1408 (7.6 MiB) · shown \
                 600x600 · decoded bigger than shown"
            ),
            row("  picture icons/star.png · decoded 100x100 (0.0 MiB) · shown 100x100"),
            row("  device VKB Gladiator EVO R · 120 items · 4 pictures · decoded 12.0 MiB"),
            row("  data copy session nodes · 1,234,567 characters (about 2.4 MiB)"),
        ]
    );
    assert_eq!(reads(&fake.walks), 1);
    t.memory_event(MemoryEvent::TrayIn, "");
    t.memory_event(MemoryEvent::Release, "");
    assert_eq!(reads(&fake.walks), 1, "tray and release events do not walk");
    t.memory_event(MemoryEvent::PageLoaded, "Bindings");
    assert_eq!(reads(&fake.walks), 2);
    assert_eq!(
        reads(&fake.process_reads),
        0,
        "Process cleared: no counters read"
    );
}

/// 01 S218: while QML objects is selected (and Tracing on) the census counts; a window close
/// writes each type with more alive than at the mark; `--qml-census` keeps it counting.
#[test]
fn a_window_close_lists_the_qml_types_with_more_alive_than_at_the_mark() {
    let (t, _clock, fake) = tracer();
    let census_type = |name: &str, file: &str, made: u64, ended: u64| CensusType {
        type_name: name.into(),
        file: file.into(),
        made,
        ended,
        alive: i64::try_from(made).unwrap() - i64::try_from(ended).unwrap(),
    };
    *lock(&fake.census) = CensusRead {
        counting: true,
        types: vec![
            census_type("StatusCard", "StatusCard.qml", 12, 10),
            census_type("QQuickText", "", 1500, 1499),
            census_type("Gone", "Gone.qml", 3, 3),
        ],
        ..CensusRead::default()
    };
    t.set_memory(MemoryPart::QmlObjects, true);
    assert!(lock(&fake.counting).is_empty(), "Tracing off: not counting");
    t.set_enabled(true);
    assert_eq!(*lock(&fake.counting), [true]);
    t.memory_event(MemoryEvent::WindowOpened, "Options");
    assert_eq!(reads(&fake.census_reads), 0, "read at a close only");
    t.memory_event(MemoryEvent::WindowClosed, "Options");
    let rows: Vec<(String, String)> = memory(&t)
        .into_iter()
        .map(|l| (l.control, l.detail))
        .collect();
    assert_eq!(
        rows,
        [
            (
                "QML objects".to_owned(),
                "after closing Options: StatusCard (StatusCard.qml) 2 alive · 12 made · 10 ended"
                    .to_owned()
            ),
            (
                "QML objects".to_owned(),
                "after closing Options: QQuickText 1 alive · 1,500 made · 1,499 ended".to_owned()
            ),
        ]
    );
    t.set_memory(MemoryPart::QmlObjects, false);
    assert_eq!(*lock(&fake.counting), [true, false]);
    // --qml-census: counting from start-up whatever Tracing and the tick say.
    t.set_enabled(false);
    t.set_census_pinned(true);
    assert_eq!(*lock(&fake.counting), [true, false, true]);
    t.set_memory(MemoryPart::QmlObjects, true);
    t.set_memory(MemoryPart::QmlObjects, false);
    assert_eq!(*lock(&fake.counting), [true, false, true]);
}

/// 01 S217: a breakdown is read when asked (cleared too) and written as lines only while
/// Breakdown is selected; it is never timed.
#[test]
fn a_breakdown_is_read_on_request_and_written_only_while_breakdown_is_ticked() {
    let (t, clock, fake) = tracer();
    t.set_enabled(true);
    let read = t.memory_read(true);
    assert_eq!(read.breakdown, Some(Ok(breakdown())));
    assert_eq!(reads(&fake.breakdowns), 1);
    t.memory_breakdown_lines(&breakdown());
    assert!(memory(&t).is_empty(), "cleared: no lines");
    t.set_memory(MemoryPart::Breakdown, true);
    assert_eq!(clock.timers(), 0, "never timed");
    t.memory_breakdown_lines(&breakdown());
    let lines = memory(&t);
    assert!(lines.iter().all(|l| l.control == "Breakdown"));
    assert_eq!(
        details(&t),
        [
            "private 300.0 MiB · mapped 447.0 MiB · program files 120.0 MiB · 31,204 regions · \
             took 42 ms",
            "  file Qt6Quick.dll 12.0 MiB",
            "  heap (process heap) committed 80.0 MiB, used 71.0 MiB",
            "  heap committed 2.0 MiB, used 1.0 MiB",
        ]
    );
    assert_eq!(t.memory_lines(2), lines[2..].to_vec());
    t.event("not a memory line");
    assert_eq!(t.memory_lines(100), lines);
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gremlin_trace_memory_{}_{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn saved(config: &Config, name: &str) -> String {
    match config.value("debug", "trace", name).unwrap() {
        Setting::Text(text) => text,
        other => panic!("{other:?}"),
    }
}

/// 01 S214, S219: the two rows are categories (all cleared at first, a parent selected when all
/// its parts are), switched by name, saved and read back at the next start.
#[test]
fn the_memory_and_qt_rows_are_categories_saved_and_read_back() {
    let (t, clock, _fake) = tracer();
    let dir = temp_dir("saved");
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(clock.clone()),
    ));
    t.attach_config(Arc::clone(&config));
    assert_eq!(saved(&config, "memory"), "[]");
    assert_eq!(saved(&config, "qt-categories"), "[]");
    let ours = |t: &Tracer| -> Vec<(String, bool)> {
        t.categories()
            .into_iter()
            .filter(|c| c.name.starts_with("memory") || c.name.starts_with("qt-categories"))
            .map(|c| (c.name, c.ticked))
            .collect()
    };
    let names: Vec<String> = ours(&t).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "memory",
            "memory/process",
            "memory/windows",
            "memory/breakdown",
            "memory/qml-objects",
            "qt-categories",
            "qt-categories/memory",
            "qt-categories/speed"
        ]
    );
    assert!(ours(&t).iter().all(|(_, ticked)| !ticked));
    let changes = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&changes);
    t.on_change(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    });
    assert!(t.set_category("memory/process", true));
    assert!(t.set_category("memory/qml-objects", true));
    assert!(t.set_category("qt-categories/speed", true));
    assert_eq!(
        changes.load(Ordering::SeqCst),
        3,
        "each change runs the hooks"
    );
    assert_eq!(saved(&config, "memory"), "[\"process\", \"qml-objects\"]");
    assert_eq!(saved(&config, "qt-categories"), "[\"speed\"]");
    let ticked = |name: &str| ours(&t).into_iter().any(|(n, on)| n == name && on);
    assert!(!ticked("memory") && !ticked("qt-categories"));
    assert!(t.set_category("memory", true));
    assert!(t.set_category("qt-categories", true));
    assert!(ticked("memory") && ticked("memory/breakdown") && ticked("qt-categories/memory"));
    assert!(!t.set_category("memory/nonsense", true));
    assert!(!t.set_category("qt-categories/nonsense", true));
    // The next start reads them back (Tracing itself is never saved on).
    let (u, _c, _f) = tracer();
    u.attach_config(config);
    assert_eq!(u.memory_ticked(), MemoryPart::ALL);
    assert_eq!(u.qt_categories_ticked(), QtCategory::ALL);
    assert!(!u.enabled() && !u.memory_sampling());
    u.set_memory_all(false);
    u.set_qt_categories_all(false);
    assert!(u.memory_ticked().is_empty() && u.qt_categories_ticked().is_empty());
}

/// 01 S219: a Qt category acts only while Tracing is on; an outside `QT_LOGGING_RULES` is
/// noted for the row's tip. The names the QML and C++ callers pass.
#[test]
fn qt_categories_act_only_while_tracing_and_outside_rules_are_noted() {
    let (t, _clock, _fake) = tracer();
    t.set_qt_category(QtCategory::Memory, true);
    assert!(!t.qt_category_on(QtCategory::Memory), "Tracing off");
    t.set_enabled(true);
    assert!(t.qt_category_on(QtCategory::Memory));
    assert!(!t.qt_category_on(QtCategory::Speed));
    t.set_qt_categories_all(false);
    assert!(!t.qt_category_on(QtCategory::Memory));
    assert!(!t.qt_rules_outside());
    t.set_qt_rules_outside(true);
    assert!(t.qt_rules_outside());
    for part in MemoryPart::ALL {
        assert_eq!(MemoryPart::from_key(part.key()), Some(part));
    }
    assert_eq!(MemoryPart::QmlObjects.name(), "QML objects");
    assert_eq!(QtCategory::from_key("speed"), Some(QtCategory::Speed));
    for event in MemoryEvent::ALL {
        assert_eq!(MemoryEvent::from_key(event.key()), Some(event));
    }
    assert_eq!(MemoryEvent::from_key("nonsense"), None);
    assert_eq!(
        MemoryEvent::WindowClosed.text(),
        "window closed, after the memory release"
    );
}

/// The rules every caller shares: picture size, "decoded bigger than shown", screen buffers,
/// processor use, and what counts as a change.
#[test]
fn the_shared_rules() {
    assert!(decoded_bigger_than_shown([400, 400], [100, 100]));
    assert!(!decoded_bigger_than_shown([141, 141], [100, 100]));
    assert!(decoded_bigger_than_shown([142, 142], [100, 100]));
    assert_eq!(picture_decoded_bytes([1408, 1408]), 7_929_856);
    assert_eq!(screen_buffers_bytes([2953, 1789]), 42_263_336);
    let now = base();
    assert!(close(processor_percent(None, &now), 3.0));
    let later = ProcessMemory {
        cpu_seconds: 13.2,
        uptime_s: 130.0,
        ..base()
    };
    assert!(close(processor_percent(Some(&now), &later), 1.0));
    assert_eq!(processor_percent(Some(&now), &now), None, "no time passed");
    let moved = |change: fn(&mut ProcessMemory)| {
        let mut m = base();
        change(&mut m);
        changed(&base(), &m)
    };
    assert!(!moved(|m| m.private_bytes += MIB - 1));
    assert!(moved(|m| m.private_bytes += MIB));
    assert!(moved(|m| m.private_ram_bytes -= MIB));
    assert!(moved(|m| m.threads += 1));
    assert!(moved(|m| m.handles -= 1));
    assert!(moved(|m| m.drivers.clear()));
    assert!(!moved(|m| m.working_set_bytes += 100 * MIB));
}

/// The structs answer JSON with their field names (`perf.memory`, `facts.*`), a failed read
/// as `{"error": why}`, and read it back (the walk and census bridges).
#[test]
fn the_structs_answer_json_with_their_field_names_and_read_it_back() {
    let read = MemoryRead {
        process: Err("no counters".into()),
        processor_percent: None,
        breakdown: Some(Ok(breakdown())),
    };
    let j = read.to_json();
    assert_eq!(j["process"], json!({"error": "no counters"}));
    assert_eq!(j["processor_percent"], Json::Null);
    assert_eq!(j["breakdown"]["committed_bytes"], json!(867 * MIB));
    assert_eq!(MemoryRead::from_json(&j), Ok(read));
    let w = editor();
    let wj = w.to_json();
    let keys: Vec<&str> = wj.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "title",
            "device",
            "api",
            "screen",
            "drawn",
            "items",
            "texts",
            "types",
            "pictures",
            "devices",
            "data_copies"
        ]
    );
    assert_eq!(
        wj["types"][0],
        json!({"type_name": "QQuickText", "count": 402})
    );
    assert_eq!(wj["drawn"], json!([2953, 1789]));
    assert_eq!(WindowMemory::from_json(&wj), Ok(w));
    let census = CensusRead::from_json(&json!({
        "counting": true, "since_start": false, "mark_age_s": 12.5,
        "types": [{"type_name": "StatusCard", "file": "StatusCard.qml", "made": 12, "ended": 10, "alive": 2}],
        "unclassified_made": 1, "unclassified_ended": 0, "other_threads": 0
    }))
    .unwrap();
    assert_eq!(census.types[0].alive, 2);
    let bad = WindowMemory::from_json(&json!({"title": 1}));
    assert!(bad.is_err_and(|why| why.starts_with("title")));
    assert_eq!(base().to_json()["private_ram_bytes"], json!(400 * MIB));
}
