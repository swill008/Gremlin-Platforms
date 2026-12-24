// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/input_tester_link_expected.json` (made by today's
//! The old program module, saved answers, kept by hand): every scenario is replayed over fakes
//! (a fake launcher, a recording clock, fake facts) and a temporary folder, and each step is
//! compared with what the old program answered, wrote and noticed. Nothing here starts a process, reads
//! a device or touches the real data folder.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gremlin_core::clock::{Clock, Limits, TimerFn, VirtualClock};
use gremlin_core::sync::lock;
use gremlin_core::threads::TimerHandle;
use serde_json::{json, Value};

use super::*;
use crate::process_paths::LocalTime;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/input_tester_link_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn temp_root() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("tl-rs-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("app")).expect("app folder");
    std::fs::create_dir_all(root.join("data")).expect("data folder");
    root
}

/// The root as the old program's `norm` writes it: `<ROOT>` for the folder, `<ROOT2>` for it without
/// its drive; the JSON-escaped forms too.
fn norm(root: &str, text: &str) -> String {
    let bare = &root[2..];
    text.replace(&root.replace('\\', "\\\\"), "<ROOT>")
        .replace(root, "<ROOT>")
        .replace(&bare.replace('\\', "\\\\"), "<ROOT2>")
        .replace(bare, "<ROOT2>")
}

/// A golden value with `<ROOT>` and `<ROOT2>` filled in for this run's folder.
fn fill(root: &str, value: &mut Value) {
    let bare = &root[2..];
    match value {
        Value::String(s) => *s = s.replace("<ROOT2>", bare).replace("<ROOT>", root),
        Value::Array(items) => items.iter_mut().for_each(|v| fill(root, v)),
        Value::Object(map) => map.values_mut().for_each(|v| fill(root, v)),
        _ => {}
    }
}

fn local_time(text: &str) -> LocalTime {
    let (date, clock) = text.split_once('T').expect("T");
    let d: Vec<u32> = date.split('-').map(|p| p.parse().expect("date")).collect();
    let (hms, frac) = clock.split_once('.').unwrap_or((clock, "0"));
    let c: Vec<u32> = hms.split(':').map(|p| p.parse().expect("time")).collect();
    let micro: u32 = format!("{frac:0<6}").parse().expect("micro");
    LocalTime {
        year: d[0] as i32,
        month: d[1],
        day: d[2],
        hour: c[0],
        minute: c[1],
        second: c[2],
        microsecond: micro,
    }
}

// --- the facts ----------------------------------------------------------------------------

type Facts = Arc<Mutex<Value>>;

/// `fact(key)` of the generator: `Err` for the text "raise".
fn fact(facts: &Facts, key: &str) -> Result<Value, String> {
    let value = lock(facts).get(key).cloned().unwrap_or(Value::Null);
    if value == json!("raise") {
        Err(key.to_owned())
    } else {
        Ok(value)
    }
}

fn saved(facts: &Facts, key: &str) -> Result<Value, String> {
    let value = lock(facts)
        .get("saved")
        .and_then(|s| s.get(key))
        .cloned()
        .unwrap_or(Value::Null);
    if value == json!("raise") {
        Err(key.to_owned())
    } else {
        Ok(value)
    }
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value.as_array().map(|a| {
        a.iter()
            .map(|v| v.as_str().unwrap_or_default().to_owned())
            .collect()
    })
}

fn read_of(value: &Value) -> HidhideRead {
    HidhideRead {
        cloak: value.get("cloak").and_then(Value::as_bool),
        inverse: value.get("inverse").and_then(Value::as_bool),
        apps: value.get("apps").and_then(strings),
        devices: value.get("devices").and_then(strings),
    }
}

struct FakeSources(Facts);

impl Sources for FakeSources {
    fn hidhide_managed(&self) -> Result<bool, String> {
        Ok(fact(&self.0, "managed")?.as_bool().unwrap_or(false))
    }
    fn driver_state(&self) -> Result<Option<HidhideRead>, String> {
        let value = fact(&self.0, "driver")?;
        Ok((!value.is_null()).then(|| read_of(&value)))
    }
    fn watch_state(&self) -> Option<HidhideRead> {
        let value = lock(&self.0).get("watch").cloned().unwrap_or(Value::Null);
        (!value.is_null()).then(|| read_of(&value))
    }
    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        Ok(saved(&self.0, "cloak")?.as_bool())
    }
    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        Ok(saved(&self.0, "block")?.as_bool())
    }
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        Ok(strings(&saved(&self.0, "hidden")?))
    }
    fn game_paths(&self) -> Result<Vec<String>, String> {
        Ok(strings(&saved(&self.0, "games")?).unwrap_or_default())
    }
    fn hid_rows(&self) -> Result<Vec<HidRow>, String> {
        let rows = fact(&self.0, "rows")?;
        Ok(rows
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|r| HidRow {
                        instance_ids: r.get("instanceIds").and_then(strings).unwrap_or_default(),
                        instance_id: r
                            .get("instanceId")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn stick_rows(&self, stick: &Stick, rows: &[HidRow]) -> Result<Vec<HidRow>, String> {
        let physical = fact(&self.0, "physical")?;
        let spec = physical
            .as_array()
            .and_then(|a| a.iter().find(|s| s["uuid"] == json!(stick.uuid)))
            .cloned()
            .unwrap_or(Value::Null);
        if spec.get("rows_raise").and_then(Value::as_bool) == Some(true) {
            return Err("rows".to_owned());
        }
        Ok(spec
            .get("rows")
            .and_then(Value::as_array)
            .map(|idx| {
                idx.iter()
                    .filter_map(|i| rows.get(i.as_u64()? as usize).cloned())
                    .collect()
            })
            .unwrap_or_default())
    }
    fn physical_devices(&self) -> Result<Vec<Option<Stick>>, String> {
        let list = fact(&self.0, "physical")?;
        Ok(list
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| {
                        if s.get("bad").and_then(Value::as_bool) == Some(true) {
                            return None;
                        }
                        let name = s["name"].as_str().unwrap_or_default().to_owned();
                        Some(Stick {
                            windows_name: s
                                .get("windows_name")
                                .and_then(Value::as_str)
                                .map_or_else(|| name.clone(), str::to_owned),
                            name,
                            vendor_id: s["vid"].as_i64().unwrap_or(0),
                            product_id: s["pid"].as_i64().unwrap_or(0),
                            guid: s["guid"].as_str().unwrap_or_default().to_owned(),
                            uuid: s["uuid"].as_str().unwrap_or_default().to_owned(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn vjoy_devices(&self) -> Result<Vec<Option<Vjoy>>, String> {
        let list = fact(&self.0, "vjoy")?;
        Ok(list
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| {
                        if s.get("bad").and_then(Value::as_bool) == Some(true) {
                            return None;
                        }
                        Some(Vjoy {
                            id: s["id"].as_i64().unwrap_or(0),
                            guid: s["guid"].as_str().unwrap_or_default().to_owned(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
    fn device_name(&self, uuid: &str) -> Result<String, String> {
        match lock(&self.0).get("names").and_then(|n| n.get(uuid)) {
            Some(Value::String(s)) if s != "raise" => Ok(s.clone()),
            _ => Err("name".to_owned()),
        }
    }
    fn target_texts(&self, uuid: &str) -> Result<Vec<String>, String> {
        match lock(&self.0).get("targets").and_then(|n| n.get(uuid)) {
            Some(Value::String(s)) if s == "raise" => Err("targets".to_owned()),
            Some(v) => Ok(strings(v).unwrap_or_default()),
            None => Ok(Vec::new()),
        }
    }
    fn plugged_xbox_pads(&self) -> Result<Vec<i64>, String> {
        let xbox = lock(&self.0).get("xbox").cloned().unwrap_or(Value::Null);
        match xbox.get("plugged") {
            Some(Value::String(s)) if s == "raise" => Err("plugged".to_owned()),
            Some(Value::Array(a)) => Ok(a.iter().filter_map(Value::as_i64).collect()),
            _ => Ok(Vec::new()),
        }
    }
    fn xbox_module_pads(&self) -> Vec<i64> {
        lock(&self.0)
            .get("xbox")
            .and_then(|x| x.get("modules"))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default()
    }
    fn xbox_slot(&self, pad: i64) -> Result<Option<i64>, String> {
        let xbox = lock(&self.0).get("xbox").cloned().unwrap_or(Value::Null);
        if xbox.get("slot_raise").and_then(Value::as_bool) == Some(true) {
            return Err("slot".to_owned());
        }
        Ok(xbox
            .get("slots")
            .and_then(|s| s.get(pad.to_string()))
            .and_then(Value::as_i64))
    }
}

// --- the host, the launcher, the clock ------------------------------------------------------

struct FakeHost {
    root: String,
    now: Mutex<LocalTime>,
    facts: Facts,
    signal: Mutex<Vec<bool>>,
    traced: Mutex<Vec<Value>>,
    logs: Mutex<Vec<(String, String)>>,
}

impl FakeHost {
    fn new(root: &str, facts: Facts) -> Arc<Self> {
        Arc::new(Self {
            root: root.to_owned(),
            now: Mutex::new(local_time("2026-01-02T03:04:05")),
            facts,
            signal: Mutex::new(Vec::new()),
            traced: Mutex::new(Vec::new()),
            logs: Mutex::new(Vec::new()),
        })
    }
}

impl Host for FakeHost {
    fn tester_exe(&self) -> String {
        format!("{}\\app\\{TESTER_EXE}", self.root)
    }
    /// Not the data folder: a tester is given both, and its files go to the data folder only.
    fn user_folder(&self) -> String {
        format!("{}\\user", self.root)
    }
    fn data_folder(&self) -> String {
        format!("{}\\data", self.root)
    }
    fn local_now(&self) -> LocalTime {
        *lock(&self.now)
    }
    /// The saved setup as setup fingerprint reads it: "" when any call raises.
    fn setup_fingerprint(&self) -> String {
        let read = || -> Result<Value, String> {
            let managed = fact(&self.facts, "managed")?.as_bool().unwrap_or(false);
            Ok(json!([
                managed,
                saved(&self.facts, "cloak")?,
                saved(&self.facts, "block")?,
                saved(&self.facts, "hidden")?,
                saved(&self.facts, "games")?,
            ]))
        };
        read().map(|v| v.to_string()).unwrap_or_default()
    }
    fn connect_device_change(&self, on: bool) -> Result<(), String> {
        let fail = lock(&self.facts)
            .get("connect_fail")
            .and_then(Value::as_str)
            .map(str::to_owned);
        if fail.as_deref() == Some(if on { "connect" } else { "disconnect" }) {
            return Err("hook".to_owned());
        }
        lock(&self.signal).push(on);
        Ok(())
    }
    fn result_traced(&self, result: Option<&Value>) {
        lock(&self.traced).push(result.cloned().unwrap_or(Value::Null));
    }
    fn log(&self, level: Level, text: &str) {
        let name = match level {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warning => "warning",
        };
        lock(&self.logs).push((name.to_owned(), norm(&self.root, text)));
    }
}

struct FakeChild {
    pid: u32,
    code: AtomicBool,
    /// Runs once at the next `running()` (a start made at that moment).
    on_poll: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Child for FakeChild {
    fn pid(&self) -> u32 {
        self.pid
    }
    fn running(&self) -> bool {
        let hook = lock(&self.on_poll).take();
        if let Some(hook) = hook {
            hook();
        }
        !self.code.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct FakeLauncher {
    root: String,
    starts: Mutex<Vec<(String, Vec<String>)>>,
    raises: Mutex<Vec<u32>>,
    next: Mutex<Option<String>>,
    raise_fails: AtomicBool,
    children: Mutex<Vec<Arc<FakeChild>>>,
}

impl Launcher for FakeLauncher {
    fn start(&self, exe: &str, args: &[String]) -> Result<Option<Arc<dyn Child>>, String> {
        lock(&self.starts).push((
            norm(&self.root, exe),
            args.iter().map(|a| norm(&self.root, a)).collect(),
        ));
        let mode = lock(&self.next).take();
        if let Some(text) = mode.as_deref().and_then(|m| m.strip_prefix("fail:")) {
            return Err(text.to_owned());
        }
        if mode.as_deref() == Some("none") {
            return Ok(None);
        }
        let mut children = lock(&self.children);
        let child = Arc::new(FakeChild {
            pid: 1000 + children.len() as u32 + 1,
            code: AtomicBool::new(false),
            on_poll: Mutex::new(None),
        });
        children.push(Arc::clone(&child));
        Ok(Some(child))
    }
    fn raise(&self, pid: u32) -> Result<(), String> {
        lock(&self.raises).push(pid);
        if self.raise_fails.load(Ordering::SeqCst) {
            Err("raise".to_owned())
        } else {
            Ok(())
        }
    }
}

struct Armed {
    name: String,
    delay: f64,
    handle: TimerHandle,
    fired: Arc<AtomicBool>,
}

impl Armed {
    fn cancelled(&self) -> bool {
        !self.fired.load(Ordering::SeqCst) && !self.handle.is_alive()
    }
    fn live(&self) -> bool {
        !self.fired.load(Ordering::SeqCst) && self.handle.is_alive()
    }
}

/// A virtual clock that remembers the timers it was asked for.
struct RecClock {
    inner: VirtualClock,
    armed: Mutex<Vec<Armed>>,
}

impl RecClock {
    fn new(limits: Limits) -> Arc<Self> {
        Arc::new(Self {
            inner: VirtualClock::with_limits(SystemTime::UNIX_EPOCH, Duration::ZERO, limits),
            armed: Mutex::new(Vec::new()),
        })
    }
    fn live(&self) -> usize {
        lock(&self.armed).iter().filter(|a| a.live()).count()
    }
}

impl Clock for RecClock {
    fn now(&self) -> SystemTime {
        self.inner.now()
    }
    fn monotonic(&self) -> Duration {
        self.inner.monotonic()
    }
    fn sleep(&self, duration: Duration) {
        self.inner.sleep(duration);
    }
    fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
        self.inner.wait_timeout(event, duration)
    }
    fn call_after(&self, name: &str, delay: Duration, f: TimerFn) -> TimerHandle {
        let fired = Arc::new(AtomicBool::new(false));
        let mark = Arc::clone(&fired);
        let handle = self.inner.call_after(
            name,
            delay,
            Box::new(move || {
                mark.store(true, Ordering::SeqCst);
                f();
            }),
        );
        lock(&self.armed).push(Armed {
            name: name.to_owned(),
            delay: delay.as_secs_f64(),
            handle: handle.clone(),
            fired,
        });
        handle
    }
}

struct World {
    root: String,
    facts: Facts,
    host: Arc<FakeHost>,
    launcher: Arc<FakeLauncher>,
    clock: Arc<RecClock>,
    link: TesterLink,
}

impl World {
    fn new(base_facts: Value) -> Self {
        Self::with_limits(base_facts, Limits::default())
    }

    fn with_limits(base_facts: Value, limits: Limits) -> Self {
        let root = temp_root().to_string_lossy().into_owned();
        let facts: Facts = Arc::new(Mutex::new(base_facts));
        let host = FakeHost::new(&root, Arc::clone(&facts));
        let launcher = Arc::new(FakeLauncher {
            root: root.clone(),
            ..FakeLauncher::default()
        });
        let clock = RecClock::new(limits);
        let link = TesterLink::new(
            host.clone(),
            launcher.clone(),
            Arc::new(FakeSources(Arc::clone(&facts))),
            clock.clone(),
        );
        Self {
            root,
            facts,
            host,
            launcher,
            clock,
            link,
        }
    }

    fn exe(&self) -> PathBuf {
        PathBuf::from(&self.root).join("app").join(TESTER_EXE)
    }

    fn tester_folder(&self) -> PathBuf {
        PathBuf::from(&self.root).join("data").join("tester")
    }

    fn result_path(&self) -> PathBuf {
        self.tester_folder().join("result.json")
    }

    fn listing(&self) -> Value {
        let folder = self.tester_folder();
        if folder.is_file() {
            return json!("FILE");
        }
        let Ok(read) = std::fs::read_dir(&folder) else {
            return Value::Null;
        };
        let mut names: Vec<String> = read
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .collect();
        names.sort();
        json!(names)
    }

    fn expected_text(&self) -> Option<String> {
        let bytes = std::fs::read(self.link.expected_file()).ok()?;
        Some(norm(&self.root, &String::from_utf8(bytes).expect("utf-8")))
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.link.stop_watch();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

// --- replaying a scenario ---------------------------------------------------------------------

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

struct Replay {
    world: World,
    hook_calls: Arc<AtomicU32>,
    hook_action: Arc<Mutex<Option<String>>>,
    inner: Arc<Mutex<Vec<Value>>>,
    hook: Hook,
    last_expected: Option<String>,
    timers_seen: usize,
}

impl Replay {
    fn new(base: Value) -> Self {
        let world = World::new(base);
        let hook_calls = Arc::new(AtomicU32::new(0));
        let hook_action: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let inner: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(Vec::new()));
        let (calls, action, results, link) = (
            Arc::clone(&hook_calls),
            Arc::clone(&hook_action),
            Arc::clone(&inner),
            world.link.clone(),
        );
        let hook: Hook = Arc::new(move || {
            calls.fetch_add(1, Ordering::SeqCst);
            let todo = lock(&action).take();
            if todo.as_deref() == Some("launch_fresh") {
                let ret = link.launch(true);
                lock(&results).push(json!(["inner_launch", ret]));
            }
        });
        Self {
            world,
            hook_calls,
            hook_action,
            inner,
            hook,
            last_expected: None,
            timers_seen: 0,
        }
    }

    fn op(&mut self, op: &Value) -> Value {
        let w = &self.world;
        let kind = op["op"].as_str().expect("op");
        match kind {
            "facts" => {
                let mut facts = lock(&w.facts);
                for (k, v) in op["set"].as_object().expect("set") {
                    facts[k.as_str()] = v.clone();
                }
                Value::Null
            }
            "now" => {
                *lock(&w.host.now) = local_time(op["t"].as_str().expect("t"));
                Value::Null
            }
            "built" => {
                if op["on"].as_bool() == Some(true) {
                    std::fs::write(w.exe(), b"x").expect("exe");
                } else {
                    let _ = std::fs::remove_file(w.exe());
                }
                Value::Null
            }
            "launch" => json!(w.link.launch(op["fresh"].as_bool().unwrap_or(false))),
            "result" => {
                std::fs::create_dir_all(w.tester_folder()).expect("folder");
                let bytes = match op.get("hex") {
                    Some(hex) => unhex(hex.as_str().expect("hex")),
                    None => op["text"].as_str().expect("text").as_bytes().to_vec(),
                };
                let path = w.result_path();
                std::fs::write(&path, bytes).expect("result");
                let file = std::fs::File::options()
                    .write(true)
                    .open(&path)
                    .expect("open");
                file.set_modified(
                    UNIX_EPOCH + Duration::from_secs(op["mtime"].as_u64().expect("m")),
                )
                .expect("mtime");
                Value::Null
            }
            "result_remove" => {
                std::fs::remove_file(w.result_path()).expect("remove");
                Value::Null
            }
            "result_dir" => {
                std::fs::create_dir_all(w.result_path()).expect("dir");
                Value::Null
            }
            "result_dir_remove" => {
                std::fs::remove_dir(w.result_path()).expect("rmdir");
                Value::Null
            }
            "exit" => {
                let children = lock(&w.launcher.children);
                children
                    .last()
                    .expect("a child")
                    .code
                    .store(true, Ordering::SeqCst);
                Value::Null
            }
            "tick" => {
                if w.clock.live() == 0 {
                    return json!("no timer");
                }
                assert_eq!(w.clock.live(), 1, "one live watch timer");
                w.clock.inner.step(POLL);
                Value::Null
            }
            "poll" => {
                w.link.poll_once();
                Value::Null
            }
            "device_changed" => {
                w.link.device_changed();
                Value::Null
            }
            "hidhide_changed" => {
                w.link
                    .hidhide_changed(op["what"].as_str().unwrap_or("settings"));
                Value::Null
            }
            "record" => {
                let when = op["when"].as_str().map(local_time);
                w.link
                    .record_hidhide_change(op["what"].as_str().unwrap_or("settings"), when);
                Value::Null
            }
            "stop" => {
                w.link.stop_watch();
                Value::Null
            }
            "hook" => {
                w.link.on_result_changed(Arc::clone(&self.hook));
                Value::Null
            }
            "hook_action" => {
                *lock(&self.hook_action) = op["action"].as_str().map(str::to_owned);
                Value::Null
            }
            "next_start" => {
                *lock(&w.launcher.next) = op["mode"].as_str().map(str::to_owned);
                Value::Null
            }
            "raiser_fail" => {
                w.launcher
                    .raise_fails
                    .store(op["on"].as_bool() == Some(true), Ordering::SeqCst);
                Value::Null
            }
            "remove_expected" => {
                std::fs::remove_file(w.link.expected_file()).expect("remove expected");
                Value::Null
            }
            "block_dir" => {
                let folder = w.tester_folder();
                if folder.is_dir() {
                    std::fs::remove_dir_all(&folder).expect("clear");
                }
                std::fs::write(&folder, b"x").expect("block");
                Value::Null
            }
            "unblock_dir" => {
                std::fs::remove_file(w.tester_folder()).expect("unblock");
                Value::Null
            }
            "last_result" => match w.link.last_result() {
                None => Value::Null,
                Some(Value::Object(map)) => {
                    let text: serde_json::Map<String, Value> = map
                        .iter()
                        .filter(|(_, v)| {
                            v.as_str()
                                .is_some_and(|t| gremlin_core::pyjson::held_literal(t).is_none())
                        })
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    json!({"keys": map.keys().collect::<Vec<_>>(), "text": text})
                }
                Some(other) => panic!("not an object: {other}"),
            },
            "running" => json!(w.link.running()),
            "tester_path" => w
                .link
                .tester_path()
                .map_or(Value::Null, |p| json!(norm(&w.root, &p))),
            "last_change" => w
                .link
                .last_hidhide_change()
                .map_or(Value::Null, |(t, what)| json!([iso_seconds(t), what])),
            "build" => match w.link.build_expected() {
                Ok(value) => {
                    let text = norm(&w.root, &serde_json::to_string(&value).expect("json"));
                    serde_json::from_str(&text).expect("json")
                }
                Err(e) => json!(format!("raised {e}")),
            },
            "write" => json!(w.link.write_expected()),
            other => panic!("unknown op {other}"),
        }
    }

    fn snapshot(&mut self, ret: Value) -> Value {
        let w = &self.world;
        let starts: Vec<Value> = std::mem::take(&mut *lock(&w.launcher.starts))
            .into_iter()
            .map(|(exe, args)| json!([exe, args]))
            .collect();
        let raises: Vec<u32> = std::mem::take(&mut *lock(&w.launcher.raises));
        let traced = std::mem::take(&mut *lock(&w.host.traced));
        let signal = std::mem::take(&mut *lock(&w.host.signal));
        let logs: Vec<Value> = std::mem::take(&mut *lock(&w.host.logs))
            .into_iter()
            .map(|(l, t)| json!([l, t]))
            .collect();
        let inner = std::mem::take(&mut *lock(&self.inner));
        let hooks = self.hook_calls.swap(0, Ordering::SeqCst);
        let shown = w.expected_text();
        let expected = match &shown {
            Some(s) if Some(s) == self.last_expected.as_ref() => json!("="),
            Some(s) => json!(s),
            None => Value::Null,
        };
        self.last_expected = shown;
        let timers: Vec<Value> = lock(&w.clock.armed)
            .iter()
            .map(|a| json!([a.name, a.delay, a.cancelled(), !a.cancelled() && !a.live()]))
            .collect();
        self.timers_seen = timers.len();
        json!({
            "ret": ret,
            "files": w.listing(),
            "expected": expected,
            "starts": starts,
            "raises": raises,
            "hooks": hooks,
            "traced": traced,
            "signal": signal,
            "timers": timers,
            "logs": logs,
            "inner": inner,
            "running": w.link.running(),
            "change": w.link.last_hidhide_change()
                .map_or(Value::Null, |(t, what)| json!([iso_seconds(t), what])),
        })
    }
}

/// The golden step with a timer's arguments dropped (Rust's timer closure holds the run).
fn without_timer_args(step: &Value) -> Value {
    let mut step = step.clone();
    if let Some(timers) = step["timers"].as_array_mut() {
        for t in timers {
            if let Some(a) = t.as_array_mut() {
                a.remove(2);
            }
        }
    }
    step
}

#[test]
fn every_scenario_replays_as_python_did() {
    let golden = golden();
    let scenarios = golden["scenarios"].as_array().expect("scenarios");
    assert!(scenarios.len() >= 14);
    for sc in scenarios {
        let name = sc["name"].as_str().expect("name");
        let mut replay = Replay::new(sc["base_facts"].clone());
        // The steps stay as the old program wrote them (`<ROOT>`); what is sent in names this folder.
        let mut ops = sc["ops"].clone();
        fill(&replay.world.root, &mut ops);
        let ops = ops.as_array().expect("ops").clone();
        let steps = sc["steps"].as_array().expect("steps").clone();
        assert_eq!(ops.len(), steps.len(), "{name}");
        for (i, (op, want)) in ops.iter().zip(&steps).enumerate() {
            let ret = replay.op(op);
            let got = replay.snapshot(ret);
            assert_eq!(
                got,
                without_timer_args(want),
                "scenario {name} step {i} ({})",
                op["op"]
            );
        }
        replay.world.link.stop_watch();
    }
}

#[test]
fn app_is_matches_python() {
    let g = golden();
    let rows = g["app_is"].as_array().expect("app_is");
    assert!(rows.len() >= 15);
    for row in rows {
        let (app, path) = (row[0].as_str().expect("a"), row[1].as_str().expect("p"));
        assert_eq!(
            app_is(app, path),
            row[2].as_bool().expect("b"),
            "{app:?} {path:?}"
        );
    }
}

#[test]
fn expect_hidden_matches_python() {
    let g = golden();
    let rows = g["expect_hidden"].as_array().expect("rows");
    assert_eq!(rows.len(), 16);
    for r in rows {
        let b = |i: usize| r[i].as_bool().expect("bool");
        assert_eq!(expect_hidden(b(0), b(1), b(2), b(3)), b(4), "{r}");
    }
}

#[test]
fn result_text_matches_python() {
    let g = golden();
    let rows = g["result_text"].as_array().expect("rows");
    assert!(rows.len() >= 19);
    for r in rows {
        let input = if r[0].is_null() { None } else { Some(&r[0]) };
        let (text, fail) = result_text(input);
        assert_eq!(text, r[1].as_str().expect("text"), "{r}");
        assert_eq!(fail, r[2].as_bool().expect("fail"), "{r}");
    }
}

#[test]
fn expected_file_is_indented_with_windows_line_ends() {
    let text = expected_text(&json!({"a": [1, "\u{e9}"], "b": {}}));
    assert_eq!(
        text,
        "{\r\n  \"a\": [\r\n    1,\r\n    \"\u{e9}\"\r\n  ],\r\n  \"b\": {}\r\n}"
    );
}

#[test]
fn the_real_launcher_refuses_under_test() {
    use super::real::RealLauncher;
    let launcher = RealLauncher;
    assert!(launcher.start("C:\\no\\such.exe", &[]).is_err());
    assert!(launcher.raise(4).is_err());
}

#[test]
fn a_second_start_while_a_result_arrives_keeps_one_watch() {
    // Race: the watch's look is in the result hook when a new start is asked. The old look
    // must not re-arm the old run; the new run owns the one timer.
    let limits = Limits {
        sleep: Duration::from_secs(5),
        settle: Duration::from_secs(15),
    };
    let world = World::with_limits(
        json!({"managed": false, "saved": {"cloak": true, "block": false, "hidden": [], "games": []}}),
        limits,
    );
    std::fs::write(world.exe(), b"x").expect("exe");
    let (entered_tx, entered_rx) = mpsc::channel::<()>();
    let (go_tx, go_rx) = mpsc::channel::<()>();
    let go_rx = Mutex::new(go_rx);
    let first = Arc::new(AtomicBool::new(true));
    let calls = Arc::new(AtomicU32::new(0));
    let (first_c, calls_c) = (Arc::clone(&first), Arc::clone(&calls));
    world.link.on_result_changed(Arc::new(move || {
        calls_c.fetch_add(1, Ordering::SeqCst);
        if first_c.swap(false, Ordering::SeqCst) {
            let _ = entered_tx.send(());
            let _ = lock(&go_rx).recv_timeout(Duration::from_secs(10));
        }
    }));
    assert_eq!(world.link.launch(false), "");
    assert_eq!(world.clock.live(), 1);
    std::fs::create_dir_all(world.tester_folder()).expect("folder");
    std::fs::write(world.result_path(), br#"{"verdict": "pass"}"#).expect("result");

    let stepping = {
        let clock = Arc::clone(&world.clock);
        std::thread::spawn(move || {
            clock.inner.step(POLL);
        })
    };
    entered_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the look reached the hook");
    // The new start, while the old look waits inside the hook.
    assert_eq!(world.link.launch(true), "");
    assert_eq!(lock(&world.launcher.starts).len(), 2);
    go_tx.send(()).expect("go");
    stepping.join().expect("the look ends");

    assert_eq!(world.clock.live(), 1, "one live watch timer after the race");
    let armed = lock(&world.clock.armed);
    assert_eq!(armed.len(), 2, "the old run did not arm another");
    assert!(armed[1].live() && !armed[1].cancelled());
    drop(armed);
    assert!(world.link.running());
    // The new run's watch works: a later result is seen once.
    let before = calls.load(Ordering::SeqCst);
    std::fs::write(world.result_path(), br#"{"verdict": "fail"}"#).expect("result");
    let file = std::fs::File::options()
        .write(true)
        .open(world.result_path())
        .expect("open");
    file.set_modified(UNIX_EPOCH + Duration::from_secs(4_000_000_000))
        .expect("mtime");
    world.clock.inner.step(POLL);
    assert_eq!(calls.load(Ordering::SeqCst), before + 1);
}

#[test]
fn many_threads_hook_and_unhook_the_signal_once_each() {
    let world = World::new(json!({"managed": false}));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let link = world.link.clone();
            std::thread::spawn(move || link.stop_watch())
        })
        .collect();
    for t in threads {
        t.join().expect("thread");
    }
    // Nothing was hooked: unhooking never makes the listener.
    assert!(lock(&world.host.signal).is_empty());
    std::fs::write(world.exe(), b"x").expect("exe");
    assert_eq!(world.link.launch(false), "");
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let link = world.link.clone();
            std::thread::spawn(move || link.launch(true))
        })
        .collect();
    for t in threads {
        assert_eq!(t.join().expect("thread"), "");
    }
    assert_eq!(*lock(&world.host.signal), vec![true], "hooked once");
    assert_eq!(world.clock.live(), 1);
}

/// 02 TW-TWIN-NAME: a twin's row in `expected.json` keeps its numbered shown name, and its
/// Windows name is the driver's own name. Fails on the old code: `windows_name` was written
/// from the shown name, so the tester showed "Pilot (2)" as the name Windows uses.
#[test]
fn a_twins_windows_name_is_the_drivers_own_name() {
    let uuid = "7e570002-0002-7e57-7e57-000000000002";
    let mut names = serde_json::Map::new();
    names.insert(uuid.to_owned(), json!("Pilot (2)"));
    let world = World::new(json!({
        "managed": false,
        "saved": {"cloak": false, "block": false, "hidden": [], "games": []},
        "physical": [{
            "name": "Pilot (2)", "windows_name": "Pilot", "vid": 0x7E57, "pid": 1,
            "guid": "{7E570002-0002-7E57-7E57-000000000002}", "uuid": uuid,
        }],
        "vjoy": [],
        "names": names,
    }));
    std::fs::write(world.exe(), b"x").expect("exe");
    assert_eq!(world.link.launch(false), "");
    let text = std::fs::read_to_string(world.link.expected_file()).expect("expected.json");
    let expected: Value = serde_json::from_str(&text).expect("json");
    let stick = &expected["sticks"][0];
    assert_eq!(stick["name"], "Pilot (2)", "{expected}");
    assert_eq!(stick["windows_name"], "Pilot", "{expected}");
}

/// 02 AUD-THREADS-09: the watch's look finds the old tester closed while Restart Input
/// Tester starts a new one; the look's stop leaves the new tester's watch alone. Fails on the
/// old code: `tick` called `stop_watch()` without checking its run was still current, so it
/// cancelled the new tester's timer (no live watch left).
#[test]
fn a_stale_look_does_not_stop_a_newer_testers_watch() {
    let world = World::new(json!({"managed": false}));
    std::fs::write(world.exe(), b"x").expect("exe");
    assert_eq!(world.link.launch(false), "");
    assert_eq!(world.clock.live(), 1);
    let old = Arc::clone(&lock(&world.launcher.children)[0]);
    old.code.store(true, Ordering::SeqCst);
    let link = world.link.clone();
    *lock(&old.on_poll) = Some(Box::new(move || {
        assert_eq!(link.launch(true), "");
    }));
    world.clock.inner.step(POLL);
    assert_eq!(
        lock(&world.launcher.starts).len(),
        2,
        "the new tester started"
    );
    assert_eq!(world.clock.live(), 1, "the new tester keeps its watch");
    assert!(world.link.running());
}

/// 02 S155: the tester is started with its two folders, then the program's start flags passed
/// on (a fake start). Fails on the old code: `launch` passed `--gremlin-dir` only and the link
/// had no `set_pass_on` (does not compile).
#[test]
fn the_tester_gets_the_programs_flags_after_the_data_folder() {
    let world = World::new(json!({"managed": false}));
    std::fs::write(world.exe(), b"x").expect("exe");
    world.link.set_pass_on(vec![
        "--qml-debug=profiler".to_owned(),
        "--qml-census".to_owned(),
        "--test-home".to_owned(),
        r"E:\h".to_owned(),
    ]);
    assert_eq!(world.link.launch(true), "");
    let starts = lock(&world.launcher.starts);
    assert_eq!(starts.len(), 1);
    assert_eq!(
        starts[0].1,
        [
            "--gremlin-dir",
            r"<ROOT>\user",
            "--tester-root",
            r"<ROOT>\data",
            "--qml-debug=profiler",
            "--qml-census",
            "--test-home",
            r"E:\h",
        ]
    );
}

/// 02 S106, S107, S116 (question 14 a, D-TESTERLOG): with a moved data folder the tester is
/// told both folders, the user folder after `--gremlin-dir` and the data folder after
/// `--tester-root`, and the program's side of `tester\` (expected.json written, result.json
/// watched) is in the data folder only. Fails on the old code: the host had one folder, the
/// user folder, which went to `--gremlin-dir` and held `tester\` (no `user_folder`, does not
/// compile; the tester got no `--tester-root`).
#[test]
fn the_tester_is_told_both_folders_and_its_files_are_in_the_data_folder() {
    let world = World::new(json!({"managed": false}));
    std::fs::write(world.exe(), b"x").expect("exe");
    assert_eq!(world.link.launch(false), "");
    let starts = lock(&world.launcher.starts);
    assert_eq!(
        starts[0].1,
        [
            "--gremlin-dir",
            r"<ROOT>\user",
            "--tester-root",
            r"<ROOT>\data"
        ]
    );
    let data = PathBuf::from(&world.root).join("data").join("tester");
    assert_eq!(world.link.tester_dir(), data);
    assert_eq!(world.link.expected_file(), data.join("expected.json"));
    assert_eq!(world.link.result_file(), data.join("result.json"));
    assert!(
        world.link.expected_file().is_file(),
        "expected.json written"
    );
    assert!(
        !PathBuf::from(&world.root).join("user").exists(),
        "nothing is written in the user folder"
    );
}
