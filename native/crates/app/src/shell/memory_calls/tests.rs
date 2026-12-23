// SPDX-License-Identifier: GPL-3.0-only

//! The memory and facts calls over a real tracer and facts owner with fake sources and a fake
//! window thread. Every test fails on the old code: the calls did not exist (`unknown_call`).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::trace_memory::{
    AllocatorStats, Breakdown, FileMemory, GraphicsStats, GraphicsStatsSource, MemorySource,
    MemorySources, PictureMemory, ProcessMemory, ScreenCard, TypeCount, WindowMemory, WindowSource,
};

use super::*;

const MIB: u64 = 1 << 20;

/// Whole-process numbers whose private bytes the test (or the fake release) sets.
struct FakeProcess {
    private: AtomicU64,
    reads: AtomicU32,
}

impl MemorySource for FakeProcess {
    fn process(&self) -> Result<ProcessMemory, String> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Ok(ProcessMemory {
            private_bytes: self.private.load(Ordering::SeqCst),
            private_ram_bytes: 200 * MIB,
            working_set_bytes: 250 * MIB,
            graphics: Vec::new(),
            threads: 40,
            handles: 900,
            drivers: vec!["NVIDIA".to_owned()],
            cpu_seconds: 2.0,
            cpu_count: 8,
            uptime_s: 10.0,
        })
    }
    fn breakdown(&self, _top_files: usize) -> Result<Breakdown, String> {
        Ok(Breakdown {
            took_ms: 4.0,
            private_bytes: 300 * MIB,
            mapped_bytes: 40 * MIB,
            image_bytes: 120 * MIB,
            committed_bytes: 460 * MIB,
            regions: 31_204,
            files: vec![FileMemory {
                file: "gremlin_platforms.exe".to_owned(),
                committed_bytes: 20 * MIB,
            }],
            heaps: Vec::new(),
        })
    }
    fn screen_cards(&self) -> Vec<ScreenCard> {
        Vec::new()
    }
}

/// One window, walked on the (fake) window thread.
struct FakeWindows;

impl WindowSource for FakeWindows {
    fn windows(&self, top_types: usize) -> Result<Vec<WindowMemory>, String> {
        assert_eq!(top_types, TOP_TYPES);
        Ok(vec![WindowMemory {
            title: "Device Mapping Editor".to_owned(),
            device: "own".to_owned(),
            api: "Direct3D 11".to_owned(),
            screen: "\\\\.\\DISPLAY2".to_owned(),
            drawn: [800, 600],
            items: 3_412,
            texts: 402,
            types: vec![TypeCount {
                type_name: "QQuickText".to_owned(),
                count: 402,
            }],
            pictures: vec![PictureMemory {
                file: "axis_xy.png".to_owned(),
                decoded: [400, 400],
                shown: [100, 100],
                uses: 1,
            }],
            devices: Vec::new(),
            data_copies: Vec::new(),
        }])
    }
}

/// A window thread that runs each job at once and counts them.
#[derive(Default)]
struct Inline(AtomicU32);

impl MainThread for Inline {
    fn is_main(&self) -> bool {
        self.0.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

/// A window thread that never gets to its jobs (a busy or frozen one).
#[derive(Default)]
struct Never(Mutex<Vec<Box<dyn FnOnce() + Send>>>);

impl MainThread for Never {
    fn is_main(&self) -> bool {
        false
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        self.0.lock().unwrap().push(job);
    }
}

struct Rig {
    api: Arc<ControlApi>,
    tracer: Tracer,
    process: Arc<FakeProcess>,
    hops: Arc<Inline>,
    releases: Arc<AtomicU32>,
}

fn rig_with(main: Option<Arc<dyn MainThread>>) -> Rig {
    let tracer = Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None);
    let process = Arc::new(FakeProcess {
        private: AtomicU64::new(500 * MIB),
        reads: AtomicU32::new(0),
    });
    tracer.set_memory_sources(MemorySources {
        process: Some(Arc::clone(&process) as Arc<dyn MemorySource>),
        windows: Some(Arc::new(FakeWindows)),
        census: None,
        graphics: None,
    });
    let facts: &'static Facts = Box::leak(Box::default());
    let reader = tracer.clone();
    facts.register(
        "memory",
        Arc::new(move || crate::memory_wiring::memory_fact(&reader)),
    );
    let hops = Arc::new(Inline::default());
    let releases = Arc::new(AtomicU32::new(0));
    let (count, freed) = (Arc::clone(&releases), Arc::clone(&process));
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register_with(
        &api,
        Env {
            tracer: tracer.clone(),
            facts,
            main: main.unwrap_or_else(|| Arc::clone(&hops) as Arc<dyn MainThread>),
            // The release gives 200 MiB back.
            release: Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
                freed.private.fetch_sub(200 * MIB, Ordering::SeqCst);
                true
            }),
            hop_limit: Duration::from_millis(50),
        },
    );
    Rig {
        api,
        tracer,
        process,
        hops,
        releases,
    }
}

fn rig() -> Rig {
    rig_with(None)
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

const CALLS: [&str; 4] = ["perf.memory", "facts.read", "facts.keep", "facts.compare"];

#[test]
fn the_memory_and_facts_calls_are_registered_and_the_reads_marked() {
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    for name in CALLS {
        assert_eq!(code(&blank.dispatch(name, None)), "unknown_call", "{name}");
    }
    let r = rig();
    let help = r.api.dispatch("help", None).to_string();
    for name in CALLS {
        assert!(r.api.has_call(name), "{name}");
        assert!(help.contains(name), "{name} is listed by help");
    }
    for name in ["perf.memory", "facts.read", "facts.compare"] {
        assert!(r.api.is_read(name), "{name} only reads");
    }
    assert!(!r.api.is_read("facts.keep"), "facts.keep keeps a set");
}

/// 13 S131, 01 S214: a read asked for works with nothing selected and Tracing off; it reads the
/// process numbers once and nothing else (no windows, breakdown or release unless asked).
#[test]
fn perf_memory_reads_the_process_now_while_unticked_and_tracing_off() {
    let r = rig();
    assert!(!r.tracer.enabled());
    let answer = r.api.dispatch("perf.memory", None);
    let got = result(&answer);
    assert_eq!(got["tracing"], json!(false));
    assert_eq!(got["sampling"], json!(false));
    assert_eq!(got["selected"], json!([]));
    assert_eq!(got["process"]["private_bytes"], json!(500 * MIB));
    assert_eq!(got["process"]["drivers"], json!(["NVIDIA"]));
    assert!(got.get("processor_percent").is_some(), "{got}");
    assert_eq!(got["lines"], json!([]));
    for absent in ["windows", "windows_took_ms", "breakdown", "release"] {
        assert!(got.get(absent).is_none(), "{absent}: {got}");
    }
    assert!(r.process.reads.load(Ordering::SeqCst) >= 1);
    assert_eq!(r.releases.load(Ordering::SeqCst), 0);
    assert_eq!(
        r.hops.0.load(Ordering::SeqCst),
        0,
        "no hop to the window thread"
    );
}

/// S131 with `windows`: the walk runs on the window thread and its windows come back with
/// the walk's time.
#[test]
fn perf_memory_windows_walks_on_the_window_thread() {
    let r = rig();
    let answer = r
        .api
        .dispatch("perf.memory", Some(&json!({"windows": true})));
    let got = result(&answer);
    assert_eq!(got["windows"][0]["title"], json!("Device Mapping Editor"));
    assert_eq!(
        got["windows"][0]["pictures"][0]["decoded"],
        json!([400, 400])
    );
    assert!(got["windows_took_ms"].is_number(), "{got}");
    assert_eq!(r.hops.0.load(Ordering::SeqCst), 1, "one hop");
}

/// A window thread that doesn't answer in time: `timeout`, never a late walk.
#[test]
fn perf_memory_windows_times_out_when_the_window_thread_is_busy() {
    let r = rig_with(Some(Arc::new(Never::default())));
    let answer = r
        .api
        .dispatch("perf.memory", Some(&json!({"windows": true})));
    assert_eq!(code(&answer), "timeout");
    let release = r
        .api
        .dispatch("perf.memory", Some(&json!({"release": true})));
    assert_eq!(code(&release), "timeout");
    assert_eq!(
        r.releases.load(Ordering::SeqCst),
        0,
        "the release never ran"
    );
}

/// S131 with `release`: the memory release runs first (on the window thread) and the answer
/// has the numbers before and after it.
#[test]
fn perf_memory_release_answers_before_and_after() {
    let r = rig();
    let answer = r
        .api
        .dispatch("perf.memory", Some(&json!({"release": true})));
    let got = result(&answer);
    assert_eq!(r.releases.load(Ordering::SeqCst), 1);
    assert_eq!(got["release"]["released"], json!(true));
    assert_eq!(got["release"]["before"]["private_bytes"], json!(500 * MIB));
    assert_eq!(got["release"]["after"]["private_bytes"], json!(300 * MIB));
    assert_eq!(got["process"], got["release"]["after"]);
}

/// S131 with `breakdown` (S217): memory by kind and the largest files, read off the window
/// thread.
#[test]
fn perf_memory_breakdown_answers_memory_by_kind() {
    let r = rig();
    let answer = r
        .api
        .dispatch("perf.memory", Some(&json!({"breakdown": true})));
    let got = result(&answer);
    let b = &got["breakdown"];
    assert_eq!(b["committed_bytes"], json!(460 * MIB));
    assert_eq!(b["files"][0]["file"], json!("gremlin_platforms.exe"));
    assert_eq!(
        r.hops.0.load(Ordering::SeqCst),
        0,
        "never the window thread"
    );
}

/// The answer carries the newest MEMORY lines as `time  control  MEMORY  detail`, and no
/// other point's lines.
#[test]
fn perf_memory_answers_the_newest_memory_lines_only() {
    let r = rig();
    r.tracer.set_enabled(true);
    r.tracer.event("not a memory line");
    r.tracer
        .warn(trace::MEMORY, "Program", "memory read failed: test");
    let answer = r.api.dispatch("perf.memory", None);
    let lines = result(&answer)["lines"].as_array().unwrap().clone();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let line = lines[0].as_str().unwrap();
    assert!(
        line.ends_with("  Program  MEMORY  memory read failed: test"),
        "{line}"
    );
}

/// 01 S224: Save Diagnostics' Memory section is the same read as perf.memory, taken now,
/// also with nothing selected.
#[test]
fn the_diagnostics_section_is_the_perf_memory_read() {
    let r = rig();
    let lines = diagnostics_lines(&r.tracer);
    assert!(lines[0].starts_with("Memory"), "{lines:?}");
    let body: Value = serde_json::from_str(&lines[1..].join("\n")).unwrap();
    let call = r.api.dispatch("perf.memory", None);
    let answer = result(&call);
    for key in ["tracing", "sampling", "selected", "process", "lines"] {
        assert_eq!(body[key], answer[key], "{key}");
    }
}

/// 13 S132: facts.read answers the memory section (first) and the kept names; an unknown
/// section is `not_found`.
#[test]
fn facts_read_answers_the_memory_section() {
    let r = rig();
    let answer = r.api.dispatch("facts.read", None);
    let got = result(&answer);
    assert_eq!(got["names"], json!(["memory"]));
    assert_eq!(got["kept"], json!([]));
    assert_eq!(got["sections"]["memory"]["private_bytes"], json!(500 * MIB));
    let one = r
        .api
        .dispatch("facts.read", Some(&json!({"section": "memory"})));
    assert!(result(&one)["sections"]["memory"].is_object());
    let missing = r
        .api
        .dispatch("facts.read", Some(&json!({"section": "disk"})));
    assert_eq!(code(&missing), "not_found");
}

/// facts.keep keeps a few sets in memory; a fifth drops the oldest and says so; a bad name or
/// `now` is `bad_args`.
#[test]
fn facts_keep_keeps_a_few_and_refuses_bad_names() {
    let r = rig();
    for (i, name) in ["one", "two", "three", "four"].into_iter().enumerate() {
        let answer = r.api.dispatch("facts.keep", Some(&json!({"name": name})));
        let got = result(&answer);
        assert_eq!(got["kept"], json!(name));
        assert_eq!(got["sections"], json!(["memory"]));
        assert!(got.get("dropped").is_none(), "{i}: {got}");
    }
    let fifth = r.api.dispatch("facts.keep", Some(&json!({"name": "five"})));
    assert_eq!(result(&fifth)["dropped"], json!("one"));
    for bad in ["now", "a/b", "x".repeat(41).as_str()] {
        let answer = r.api.dispatch("facts.keep", Some(&json!({"name": bad})));
        assert_eq!(code(&answer), "bad_args", "{bad}");
    }
    let read = r.api.dispatch("facts.read", None);
    assert_eq!(
        result(&read)["kept"],
        json!(["two", "three", "four", "five"])
    );
}

/// facts.compare answers the differences field by field with the change; `now` reads now;
/// an unknown name is `not_found`.
#[test]
fn facts_compare_answers_the_change_against_now() {
    let r = rig();
    r.api
        .dispatch("facts.keep", Some(&json!({"name": "before"})));
    r.process.private.store(380 * MIB, Ordering::SeqCst);
    let answer = r
        .api
        .dispatch("facts.compare", Some(&json!({"a": "before", "b": "now"})));
    let got = result(&answer);
    assert_eq!(
        (got["a"].clone(), got["b"].clone()),
        (json!("before"), json!("now"))
    );
    let differences = got["differences"].as_array().unwrap();
    let private = differences
        .iter()
        .find(|d| d["path"] == json!("memory.private_bytes"))
        .unwrap_or_else(|| panic!("{got}"));
    assert_eq!(private["a"], json!(500 * MIB));
    assert_eq!(private["b"], json!(380 * MIB));
    assert_eq!(private["change"], json!(-120_i64 * 1_048_576));
    assert!(got["same"].as_u64().unwrap() > 0, "{got}");
    let missing = r
        .api
        .dispatch("facts.compare", Some(&json!({"a": "before", "b": "later"})));
    assert_eq!(code(&missing), "not_found");
}

/// Qt's graphics figures for the one window, as the statistics source answers them.
struct FakeGraphics;

impl GraphicsStatsSource for FakeGraphics {
    fn stats(&self) -> Vec<(String, GraphicsStats)> {
        vec![(
            "Device Mapping Editor".to_owned(),
            GraphicsStats {
                reported: true,
                allocators: vec![AllocatorStats {
                    name: "memory allocator".to_owned(),
                    bytes: 15 * MIB,
                }],
                blocks: 41,
                buffers: 120,
                used_bytes: 12 * MIB,
                unused_bytes: 3 * MIB,
            },
        )]
    }
}

/// 13 S131, 01 S231: with a graphics statistics source, `perf.memory {windows}` gives each
/// window a `graphics` object with its figures; without one the window has none. Fails on the
/// old code: `MemorySources::graphics` and the `graphics` field did not exist (it does not
/// compile there).
#[test]
fn perf_memory_windows_adds_each_windows_graphics_figures() {
    let r = rig();
    let plain = r
        .api
        .dispatch("perf.memory", Some(&json!({"windows": true})));
    assert!(result(&plain)["windows"][0].get("graphics").is_none());

    r.tracer.set_memory_sources(MemorySources {
        process: Some(Arc::clone(&r.process) as Arc<dyn MemorySource>),
        windows: Some(Arc::new(FakeWindows)),
        census: None,
        graphics: Some(Arc::new(FakeGraphics)),
    });
    let answer = r
        .api
        .dispatch("perf.memory", Some(&json!({"windows": true})));
    let graphics = &result(&answer)["windows"][0]["graphics"];
    assert_eq!(graphics["reported"], json!(true), "{answer}");
    assert_eq!(graphics["blocks"], json!(41));
    assert_eq!(graphics["buffers"], json!(120));
    assert_eq!(graphics["used_bytes"], json!(12 * MIB));
    assert_eq!(graphics["unused_bytes"], json!(3 * MIB));
    assert_eq!(graphics["allocators"][0]["name"], json!("memory allocator"));
}
