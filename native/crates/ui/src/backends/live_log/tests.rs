// SPDX-License-Identifier: GPL-3.0-only

//! The Live Log Reader backend over a temporary logs folder, a settings owner over a map,
//! the real activity log and log files, and stand-ins for the feed and the Input Monitor.
//! Expected values come from `rust_install._LiveLogBackend` / `_InputMonitorBackend`
//! (`test/golden_files/make_live_log_backend_expected.py`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use base64::Engine;
use gremlin_core::clock::VirtualClock;
use gremlin_core::config::PropertyType;
use gremlin_core::log_file::{FileMode, LogFile};
use gremlin_core::sync::lock;
use serde_json::Value as Json;

use super::*;
use crate::backends::test_support::{key, FakeConfig};
use crate::test_log::{capture_logs, lines};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/live_log_backend_expected.json");

fn golden() -> Json {
    serde_json::from_str(GOLDEN).expect("valid JSON")
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn bytes(v: &Json) -> Option<Vec<u8>> {
    v.as_str().map(|t| {
        base64::engine::general_purpose::STANDARD
            .decode(t)
            .expect("base64")
    })
}

fn fresh(tag: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!("livelogbk_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("logs")).expect("logs");
    base
}

struct Feed {
    entries: Mutex<Vec<FeedEntry>>,
    active: AtomicBool,
    listeners: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
}

impl Feed {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            entries: Mutex::new(Vec::new()),
            active: AtomicBool::new(false),
            listeners: Mutex::new(Vec::new()),
        })
    }
    fn tell(&self) {
        for l in lock(&self.listeners).iter() {
            l();
        }
    }
}

impl LogFeed for Feed {
    fn active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
    fn last_seq(&self) -> u64 {
        lock(&self.entries).last().map_or(0, |e| e.seq)
    }
    fn start(&self) {
        self.active.store(true, Ordering::SeqCst);
        self.tell();
    }
    fn stop(&self) {
        self.active.store(false, Ordering::SeqCst);
        self.tell();
    }
    fn entries_after(&self, seq: u64) -> Vec<FeedEntry> {
        lock(&self.entries)
            .iter()
            .filter(|e| e.seq > seq)
            .cloned()
            .collect()
    }
    fn clear(&self) {
        lock(&self.entries).clear();
    }
    fn add_listener(&self, callback: Box<dyn Fn() + Send + Sync>) {
        lock(&self.listeners).push(callback);
    }
}

struct Monitor {
    on: AtomicBool,
    entries: Mutex<Vec<(bool, String)>>,
}

impl InputMonitorFeed for Monitor {
    fn enabled(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }
    fn set_enabled(&self, on: bool) {
        self.on.store(on, Ordering::SeqCst);
    }
    fn version(&self) -> i64 {
        lock(&self.entries).len() as i64
    }
    fn entries(&self) -> Vec<(bool, String)> {
        lock(&self.entries).clone()
    }
    fn clear(&self) {
        lock(&self.entries).clear();
    }
}

struct Rig {
    base: PathBuf,
    backend: RustLogBackend,
    config: Arc<FakeConfig>,
    activity: Arc<ActivityLog>,
    feed: Arc<Feed>,
    files: Arc<OpenLogFiles>,
}

fn rig(tag: &str, open: Vec<(String, Arc<LogFile>)>) -> Rig {
    let base = fresh(tag);
    let config = FakeConfig::with(&[
        (
            ("global", "internal", "live-log-tab"),
            PropertyType::String,
            Value::Text(String::new()),
        ),
        (
            ("global", "internal", "live-log-file"),
            PropertyType::String,
            Value::Text(String::new()),
        ),
        (
            ("global", "internal", "live-log-level"),
            PropertyType::String,
            Value::Text(String::new()),
        ),
        (
            ("global", "internal", "live-start-empty"),
            PropertyType::Bool,
            Value::Bool(false),
        ),
        (
            ("global", "general", "log-level"),
            PropertyType::String,
            Value::Text("Warning".into()),
        ),
    ]);
    let activity = Arc::new(ActivityLog::new());
    let feed = Feed::new();
    let files = Arc::new(OpenLogFiles::new(open));
    let backend = RustLogBackend::new(
        &base.join("logs"),
        config.clone(),
        activity.clone(),
        Arc::new(VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
            Duration::ZERO,
        )),
        LogPorts {
            feed: feed.clone(),
            handlers: files.clone(),
            profile_running: Arc::new(|| true),
            local_file: Arc::new(|u| u.to_owned()),
        },
    )
    .with_offset(Arc::new(|_| Some(5 * 3600)));
    Rig {
        base,
        backend,
        config,
        activity,
        feed,
        files,
    }
}

fn unmark(text: &str, base: &Path) -> String {
    text.replace("<ROOT>", &base.display().to_string())
}

#[test]
fn the_folders_and_the_files_read_as_python_read_them() {
    let g = golden();
    let r = rig("files", vec![]);
    assert_eq!(
        r.backend.logs_dir(),
        unmark(&s(&g["dirs"]["logs_dir"]), &r.base)
    );
    assert_eq!(
        r.backend.activity_path(),
        unmark(&s(&g["dirs"]["activity_path"]), &r.base)
    );
    let logs = r.base.join("logs");
    std::fs::write(logs.join("sample.log"), "alpha\nbeta \u{e4}\u{f6}\ngamma\n").expect("sample");
    std::fs::create_dir_all(logs.join("folder")).expect("folder");
    let cases = g["files"].as_array().expect("files");
    assert_eq!(cases.len(), 6);
    for c in cases {
        let path = unmark(&s(&c["path"]), &r.base);
        let stat = r.backend.stat(&path);
        assert_eq!(stat.map(|x| x.0), c["stat_size"].as_u64(), "{c}");
        if let Some((_, ns)) = stat {
            let want = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .expect("mtime")
                .duration_since(SystemTime::UNIX_EPOCH)
                .expect("after epoch")
                .as_nanos() as i64;
            assert_eq!(ns, want, "{c}");
        }
        assert_eq!(
            r.backend.is_file(&path),
            c["is_file"] == Json::Bool(true),
            "{c}"
        );
        let got = r
            .backend
            .read_from(&path, c["offset"].as_u64().unwrap_or(0));
        assert_eq!(got, bytes(&c["read"]), "{c}");
    }
}

#[test]
fn writing_text_and_emptying_files_match_python() {
    let g = golden();
    let r = rig("writes", vec![]);
    std::fs::create_dir_all(r.base.join("logs").join("folder")).expect("folder");
    for c in g["writes"].as_array().expect("writes") {
        let label = s(&c["label"]);
        match label.as_str() {
            "write_empty_file" => {
                let path = r.base.join("logs").join("w3.txt");
                std::fs::write(&path, "data").expect("w3");
                r.backend.write_empty(&path.display().to_string());
                assert_eq!(std::fs::read(&path).ok(), bytes(&c["bytes"]), "{label}");
            }
            "write_empty_missing" => {
                let path = r.base.join("logs").join("never.txt");
                r.backend.write_empty(&path.display().to_string());
                assert!(!path.exists());
            }
            _ => {
                let path = unmark(&s(&c["path"]), &r.base);
                let ok = r.backend.write_text(&path, &s(&c["text"]));
                assert_eq!(ok, c["ok"] == Json::Bool(true), "{label}");
                assert_eq!(std::fs::read(&path).ok(), bytes(&c["bytes"]), "{label}");
            }
        }
    }
}

#[test]
fn the_remembered_choices_start_empty_and_the_log_level_match_python() {
    let g = golden();
    let r = rig("settings", vec![]);
    let names = ["tab", "file", "level"];
    for c in g["settings"].as_array().expect("steps") {
        let step = s(&c["step"]);
        if let Some(name) = step.strip_prefix("save_") {
            r.backend.save_choice(name, &s(&c["value"]));
        }
        match step.as_str() {
            "start_empty_default" | "start_empty_set" | "start_empty_unset" => {
                if step == "start_empty_set" {
                    r.backend.set_start_empty(true);
                } else if step == "start_empty_unset" {
                    r.backend.set_start_empty(false);
                }
                assert_eq!(
                    r.backend.start_empty(),
                    c["value"] == Json::Bool(true),
                    "{step}"
                );
            }
            _ => {
                for n in names {
                    assert_eq!(r.backend.load_choice(n), s(&c[n]), "{step} {n}");
                }
            }
        }
    }
    for c in g["logging_on"].as_array().expect("levels") {
        let step = s(&c["step"]);
        if step != "default" {
            r.config
                .set("global", "general", "log-level", Value::Text(step.clone()))
                .expect("set");
        }
        assert_eq!(
            r.backend.logging_on(),
            c["value"] == Json::Bool(true),
            "{step}"
        );
    }
    assert_eq!(r.backend.load_choice("nonsense"), "");
    // A missing setting reads as the default, a write to it is the owner's refusal, logged.
    capture_logs();
    let bare = rig("bare", vec![]);
    bare.config.data.lock().expect("data").clear();
    assert_eq!(bare.backend.load_choice("tab"), "");
    assert!(!bare.backend.start_empty());
    assert!(bare.backend.logging_on());
    bare.backend.save_choice("tab", "x");
    // `live_debug._save_choice` lets `Configuration().set`'s `GremlinError` out of the slot
    // (`gremlin/ui/live_debug.py:187-190`); the line names the class as Python's trace does.
    assert!(lines()
        .iter()
        .any(|l| l.starts_with("ERROR: Live Log Reader: save_choice raised: GremlinError: ")));
    // `_set_start_empty` (`gremlin/ui/live_debug.py:520-523`) lets the same error out.
    bare.backend.set_start_empty(true);
    assert!(lines().iter().any(|l| {
        l.starts_with("ERROR: Live Log Reader: set_start_empty raised: GremlinError: ")
    }));
    assert_eq!(key("a", "b", "c").0, "a");
}

#[test]
fn the_activity_log_flushes_and_empties_as_python_did() {
    let g = golden();
    let r = rig("activity", vec![]);
    let dest = r.base.join("logs").join("logs.txt");
    let root = r.base.display().to_string().to_lowercase();
    let text = |dest: &Path| {
        String::from_utf8(std::fs::read(dest).unwrap_or_default())
            .expect("utf-8")
            .replace(&root, "<root>")
    };
    let push = |action: &str, function: &str, name: &str, result: &str| {
        let shown = gremlin_core::activity_log::shown_path(&r.base.join("logs").join(name));
        r.activity.push(gremlin_core::activity_log::line(
            action, "Live Log", function, &shown, result,
        ));
    };
    for c in g["activity"].as_array().expect("steps") {
        let step = s(&c["step"]);
        match step.as_str() {
            "start" => {
                assert!(r.backend.activity_empty(&dest.display().to_string()));
            }
            "flushed" => {
                push("READ", "load", "x.xml", "ok");
                push("SAVE", "save", "y.xml", "failed: \u{e4}");
                r.backend.activity_flush();
            }
            "empty_drops_waiting" => {
                push("READ", "again", "z.xml", "ok");
                assert_eq!(
                    r.backend.activity_empty(&dest.display().to_string()),
                    c["ok"] == Json::Bool(true)
                );
                assert_eq!(
                    r.activity.pending() as u64,
                    c["pending"].as_u64().unwrap_or(9)
                );
            }
            "flush_nothing" => r.backend.activity_flush(),
            "empty_unwritable" => {
                let folder = r.base.join("logs").join("folder");
                std::fs::create_dir_all(&folder).expect("folder");
                assert!(!r.backend.activity_empty(&folder.display().to_string()));
                continue;
            }
            other => unreachable!("{other}"),
        }
        assert_eq!(text(&dest), s(&c["text"]), "{step}");
    }
}

fn eol(text: &str) -> Vec<u8> {
    text.replace('\n', "\r\n").into_bytes()
}

#[test]
fn clearing_through_a_loggers_own_file_matches_python() {
    let g = golden();
    let base = fresh("trunc");
    let logs = base.join("logs");
    let sys_path = logs.join("system.log");
    let user_path = logs.join("user.log");
    let system = Arc::new(LogFile::open(&sys_path, FileMode::Append).expect("system"));
    let user = Arc::new(LogFile::open(&user_path, FileMode::Append).expect("user"));
    let r = rig(
        "trunc2",
        vec![
            ("system".into(), system.clone()),
            ("user".into(), user.clone()),
        ],
    );
    let want = |step: &str| {
        g["truncate"]
            .as_array()
            .expect("t")
            .iter()
            .find(|c| s(&c["step"]) == step)
            .cloned()
            .expect("step")
    };
    for l in ["line one", "line two"] {
        system.emit(l).expect("emit");
        user.emit(l).expect("emit");
    }
    let w = want("written");
    assert_eq!(std::fs::read(&sys_path).ok(), bytes(&w["system"]));
    let sp = sys_path.display().to_string();
    let up = user_path.display().to_string();
    let b = &r.backend;
    assert_eq!(
        b.truncate_through_handler("event", &sp),
        want("wrong_key")["done"] == Json::Bool(true)
    );
    assert_eq!(
        b.truncate_through_handler("system", &up),
        want("wrong_path")["done"] == Json::Bool(true)
    );
    assert_eq!(
        std::fs::read(&user_path).ok(),
        bytes(&want("wrong_path")["user"])
    );
    let w = want("system");
    assert_eq!(
        b.truncate_through_handler("system", &sp),
        w["done"] == Json::Bool(true)
    );
    assert_eq!(std::fs::read(&sys_path).ok(), bytes(&w["bytes"]));
    assert_eq!(std::fs::read(&user_path).ok(), bytes(&w["user"]));
    system.emit("after clear").expect("emit");
    assert_eq!(
        std::fs::read(&sys_path).ok(),
        bytes(&want("after_clear")["bytes"])
    );
    assert_eq!(std::fs::read(&sys_path).ok(), Some(eol("after clear\n")));
    let w = want("upper_case_path");
    assert_eq!(
        b.truncate_through_handler("user", &up.to_uppercase()),
        w["done"] == Json::Bool(true)
    );
    assert_eq!(std::fs::read(&user_path).ok(), bytes(&w["user"]));
    system.close();
    let w = want("closed");
    assert_eq!(
        b.truncate_through_handler("system", &sp),
        w["done"] == Json::Bool(true)
    );
    assert_eq!(std::fs::read(&sys_path).ok(), bytes(&w["bytes"]));
    drop(r.files);
}

#[test]
fn the_feed_the_clock_and_the_monitor_answer_as_python_did() {
    let g = golden();
    let r = rig("feed", vec![]);
    let all: Vec<FeedEntry> = g["feed"]
        .as_array()
        .expect("feed")
        .iter()
        .find(|c| s(&c["step"]) == "after_0")
        .expect("after_0")["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| FeedEntry {
            rank: e[0].as_i64().unwrap_or(0) as i32,
            source: s(&e[1]),
            text: s(&e[2]),
            seq: e[3].as_u64().unwrap_or(0),
        })
        .collect();
    assert_eq!(all.len(), 5);
    *lock(&r.feed.entries) = all.clone();
    assert_eq!(r.backend.feed_last_seq(), 5);
    assert_eq!(r.backend.feed_entries_after(0), all);
    assert_eq!(r.backend.feed_entries_after(3), all[3..].to_vec());
    let told = Arc::new(AtomicBool::new(false));
    let t2 = told.clone();
    r.feed
        .add_listener(Box::new(move || t2.store(true, Ordering::SeqCst)));
    r.backend.feed_start();
    assert!(r.feed.active() && told.load(Ordering::SeqCst));
    r.backend.feed_stop();
    assert!(!r.feed.active());
    r.backend.feed_clear();
    assert!(r.backend.feed_entries_after(0).is_empty());
    assert_eq!(r.backend.hms(), s(&g["hms"]["text"]));
    assert!(r.backend.profile_running());
    assert_eq!(r.backend.local_file("x"), "x");

    let steps = g["monitor"].as_array().expect("monitor");
    let entries = steps.iter().find(|c| s(&c["step"]) == "two").expect("two")["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| (e[0] == Json::Bool(true), s(&e[1])))
        .collect::<Vec<_>>();
    let m = RustMonitorBackend::new(
        Arc::new(Monitor {
            on: AtomicBool::new(false),
            entries: Mutex::new(entries.clone()),
        }),
        Arc::new(|| false),
    );
    assert!(!m.enabled());
    m.set_enabled(true);
    assert!(m.enabled());
    assert_eq!(m.entries(), entries);
    assert_eq!(m.version(), 2);
    assert!(!m.profile_running());
    m.clear();
    assert!(m.entries().is_empty());
}

#[test]
fn clearing_while_other_threads_write_loses_no_whole_line() {
    let base = fresh("race");
    let path = base.join("logs").join("system.log");
    let file = Arc::new(LogFile::open(&path, FileMode::Append).expect("file"));
    let r = rig("race2", vec![("system".into(), file.clone())]);
    let backend = Arc::new(r.backend);
    let mut handles = Vec::new();
    for n in 0..3 {
        let f = file.clone();
        handles.push(
            gremlin_core::threads::start(
                &format!("live log race {n}"),
                move || {
                    for i in 0..200 {
                        f.emit(&format!("writer {n} line {i}")).expect("emit");
                    }
                },
                None,
            )
            .expect("thread"),
        );
    }
    let (b, p) = (backend.clone(), path.display().to_string());
    handles.push(
        gremlin_core::threads::start(
            "live log race clear",
            move || {
                for _ in 0..20 {
                    b.truncate_through_handler("system", &p);
                }
            },
            None,
        )
        .expect("thread"),
    );
    for h in handles {
        assert!(h.wait(Duration::from_secs(30)));
    }
    let text = String::from_utf8(std::fs::read(&path).expect("read")).expect("utf-8");
    // Only whole lines remain: every line is a full writer line.
    assert!(text
        .lines()
        .all(|l| l.starts_with("writer ") && l.contains(" line ")));
}

/// J2W5-FEED-OWNER: the real owners behind the ports.
#[test]
fn the_real_feed_and_monitor_owners_serve_the_backend() {
    use gremlin_core::event::{Event, InputId, InputType, InputValue};
    use gremlin_core::input_monitor::{Callback, InputMonitor, MonitorNames};
    use gremlin_core::log_feed::{FeedLog, LiveFeed};
    use log::{Level, Log, Metadata, Record};

    struct Sink;
    impl Log for Sink {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }
        fn log(&self, _: &Record<'_>) {}
        fn flush(&self) {}
    }
    struct Names;
    impl MonitorNames for Names {
        fn shown_name(&self, _: &str) -> Option<String> {
            Some("Stick".to_owned())
        }
        fn key_name(&self, _: u32, _: bool) -> Option<String> {
            None
        }
    }

    let base = fresh("real");
    let clock = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::ZERO,
    ));
    let feed = LiveFeed::new(
        clock.clone(),
        Box::new(|| "Warning".to_owned()),
        Box::new(|_| {}),
    );
    let log = FeedLog::new(Arc::new(Sink), feed.clone());
    let backend = RustLogBackend::new(
        &base.join("logs"),
        FakeConfig::with(&[]),
        Arc::new(ActivityLog::new()),
        clock.clone(),
        LogPorts {
            feed: feed.clone(),
            handlers: Arc::new(OpenLogFiles::new(vec![])),
            profile_running: Arc::new(|| true),
            local_file: Arc::new(|u| u.to_owned()),
        },
    );
    let told = Arc::new(AtomicBool::new(false));
    let t2 = told.clone();
    feed.add_listener(Arc::new(move || t2.store(true, Ordering::SeqCst)));
    let line = |text: &str| {
        log.log(
            &Record::builder()
                .target("user")
                .level(Level::Warn)
                .args(format_args!("{text}"))
                .build(),
        );
    };
    line("before the feed runs");
    assert!(backend.feed_entries_after(0).is_empty());
    backend.feed_start();
    assert!(feed.active() && told.load(Ordering::SeqCst));
    line("hello");
    let got = backend.feed_entries_after(0);
    assert_eq!(got.len(), 1);
    assert_eq!(
        (got[0].rank, got[0].source.as_str(), got[0].seq),
        (2, "Scripts", 1)
    );
    assert!(
        got[0].text.ends_with("  [Scripts]  WARNING  hello"),
        "{}",
        got[0].text
    );
    assert_eq!(backend.feed_last_seq(), 1);
    backend.feed_stop();
    assert!(!feed.active());
    backend.feed_clear();
    assert!(backend.feed_entries_after(0).is_empty());

    let monitor = InputMonitor::new(clock, Arc::new(Names));
    let backend = RustMonitorBackend::new(monitor.clone(), Arc::new(|| false));
    assert!(!backend.enabled());
    backend.set_enabled(true);
    let mut event = Event::new(
        InputType::JoystickButton,
        InputId::Index(3),
        "11111111-2222-3333-4444-555555555555",
        InputValue::Button(true),
    );
    event.mode = "Default".to_owned();
    monitor.record(&event, &[Callback::Script], false);
    assert_eq!(backend.version(), 1);
    let entries = backend.entries();
    assert_eq!(entries.len(), 1);
    assert!(
        entries[0].0
            && entries[0]
                .1
                .ends_with("  Stick \u{b7} Button 3  pressed  [Default]  \u{2192}  script")
    );
    backend.clear();
    assert!(backend.entries().is_empty());
}
