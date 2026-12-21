// SPDX-License-Identifier: GPL-3.0-only

//! Tests of [`RustUpdateBackend`] against `test/golden_files/update_backend.json` (saved answers
//! kept by hand; first recorded from the old update model module):
//! the settings over a real settings file in a temporary folder, and `fetch` / `download` over
//! a scripted server on 127.0.0.1 with an OS-picked port. Nothing here leaves this PC, and no
//! program is started: the installer goes to a recorder.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::sync::Event;
use gremlin_core::threads::{self, ThreadHandle};
use gremlin_os_win::http::proxy::RegistryProxy;
use serde_json::Value as Json;

use super::*;

fn golden() -> Json {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/update_backend.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

struct NoProxy;

impl ProxySource for NoProxy {
    fn environment(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn registry(&self) -> RegistryProxy {
        RegistryProxy::default()
    }
}

#[derive(Default)]
struct Recorder {
    started: Mutex<Vec<(PathBuf, Vec<String>, PathBuf)>>,
    urls: Mutex<Vec<String>>,
    answer: AtomicBool,
}

impl Detached for Recorder {
    fn start(&self, program: &Path, args: &[String], cwd: &Path) -> bool {
        lock(&self.started).push((program.to_path_buf(), args.to_vec(), cwd.to_path_buf()));
        self.answer.load(Ordering::SeqCst)
    }
}

impl OpenUrl for Recorder {
    fn open(&self, url: &str) {
        lock(&self.urls).push(url.to_owned());
    }
}

static FOLDER: AtomicU64 = AtomicU64::new(0);

/// `GREMLIN_OFFLINE` is the process's: the test that sets it and every test that goes out on
/// the loopback take this first.
static ENV: Mutex<()> = Mutex::new(());

/// Holds [`ENV`] with `GREMLIN_OFFLINE` cleared for a test that goes out on the loopback, and
/// puts the process's value back when dropped. CI sets `GREMLIN_OFFLINE=1` for every job, so
/// these tests must not depend on another test having cleared it first.
struct Online {
    before: Option<std::ffi::OsString>,
    _env: std::sync::MutexGuard<'static, ()>,
}

fn online() -> Online {
    let env = lock(&ENV);
    let before = std::env::var_os("GREMLIN_OFFLINE");
    std::env::remove_var("GREMLIN_OFFLINE");
    Online { before, _env: env }
}

impl Drop for Online {
    fn drop(&mut self) {
        if let Some(value) = self.before.take() {
            std::env::set_var("GREMLIN_OFFLINE", value);
        }
    }
}

struct Rig {
    backend: RustUpdateBackend,
    config: Arc<Config>,
    shell: Arc<Recorder>,
    dir: PathBuf,
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn register_program_settings(config: &Config) {
    for (section, group, name, kind, initial) in [
        (
            "global",
            "general",
            "check-for-updates",
            PropertyType::Bool,
            Value::Bool(true),
        ),
        (
            "global",
            "internal",
            "skipped-update-version",
            PropertyType::String,
            Value::Text(String::new()),
        ),
        (
            "global",
            "internal",
            "last-run-version",
            PropertyType::String,
            Value::Text(String::new()),
        ),
        (
            "global",
            "internal",
            "update-feed-url",
            PropertyType::String,
            Value::Text(String::new()),
        ),
    ] {
        config
            .register(section, group, name, kind, initial, "x", Map::new(), false)
            .expect("register");
    }
}

fn rig(register: bool) -> Rig {
    rig_with(register, None)
}

/// [`rig`] over a settings file that holds `file` before the settings are read.
fn rig_with(register: bool, file: Option<&str>) -> Rig {
    let dir = std::env::temp_dir().join(format!(
        "update-backend-{}-{}",
        std::process::id(),
        FOLDER.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::create_dir_all(&dir).expect("temp folder");
    if let Some(text) = file {
        std::fs::write(dir.join("configuration.json"), text).expect("settings file");
    }
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock),
    ));
    if register {
        register_program_settings(&config);
    }
    let folders = Arc::new(DataFolders::new(dir.join("home"), Some(config.clone())));
    let shell = Arc::new(Recorder::default());
    let backend = RustUpdateBackend::new(
        config.clone(),
        folders,
        UpdateFacts {
            running_version: "1.1.3".to_owned(),
            exe_dir: dir.join("program"),
        },
        Arc::new(NoProxy),
        shell.clone(),
        shell.clone(),
    )
    .expect("backend");
    Rig {
        backend,
        config,
        shell,
        dir,
    }
}

#[test]
fn the_settings_read_and_write_as_python_did() {
    let g = golden();
    let rig = rig(true);
    let b = &rig.backend;
    let snapshot = || {
        serde_json::json!({
            "check_for_updates": b.check_for_updates(),
            "feed_url": b.feed_url(),
            "skipped_version": b.skipped_version(),
            "last_run_version": b.last_run_version(),
            "pending": [b.pending().0, b.pending().1],
        })
    };
    let mut steps = g["settings"].as_array().unwrap().iter();
    let check = |step: &Json| {
        let mut want = step.clone();
        want.as_object_mut().unwrap().remove("step");
        assert_eq!(snapshot(), want, "{}", step["step"]);
    };
    check(steps.next().unwrap());
    b.set_skipped_version("1.2.3");
    check(steps.next().unwrap());
    b.set_last_run_version("1.0.39");
    check(steps.next().unwrap());
    b.set_pending("1.3.0", "C:\\Users\\x\\updates\\Setup-1.3.0.exe");
    check(steps.next().unwrap());
    b.set_pending("", "");
    check(steps.next().unwrap());
    rig.config
        .set("global", "general", "check-for-updates", Value::Bool(false))
        .unwrap();
    rig.config
        .set(
            "global",
            "internal",
            "update-feed-url",
            Value::Text("http://127.0.0.1:1/feed".to_owned()),
        )
        .unwrap();
    check(steps.next().unwrap());
    assert!(steps.next().is_none());
    // The two pending settings are the update's own.
    let keys = &g["pending_keys"];
    assert_eq!(
        keys,
        &serde_json::json!([
            ["global", "internal", "update-pending-version"],
            ["global", "internal", "update-pending-setup"]
        ])
    );
    b.save_now();
    let saved = std::fs::read_to_string(rig.dir.join("configuration.json")).expect("saved");
    assert!(saved.contains("update-pending-version"), "{saved}");
}

/// A settings file that gives an update setting a type it keeps raw holds a JSON value, which
/// registering keeps: a JSON `false`, `0` or `""` is false, as the old program's `bool(value)`
/// and `str(value or "")` read it. Fails on the old code, whose rule counted any JSON bool,
/// number or text as true: Check for updates was on and the feed was "Json(Bool(false))".
#[test]
fn a_json_false_zero_or_empty_setting_reads_as_false() {
    for raw in ["false", "0", "\"\""] {
        let entry = |name: &str| {
            format!(
                "\"{name}\": {{\"data_type\": \"axis_value\", \"value\": {raw}, \"properties\": {{}}, \"expose\": false}}"
            )
        };
        let file = format!(
            "{{\"global\": {{\"general\": {{{}}}, \"internal\": {{{}, {}}}}}}}",
            entry("check-for-updates"),
            entry("update-feed-url"),
            entry("skipped-update-version"),
        );
        let rig = rig_with(true, Some(&file));
        assert!(
            matches!(
                rig.config.value("global", "general", "check-for-updates"),
                Ok(Value::Json(_))
            ),
            "{raw}: the file's JSON value is kept"
        );
        assert!(!rig.backend.check_for_updates(), "{raw}");
        assert_eq!(rig.backend.feed_url(), "", "{raw}");
        assert_eq!(rig.backend.skipped_version(), "", "{raw}");
    }
}

/// A raw JSON string or number in an update setting reads as its own text, as `str(value)` does.
/// Fails on the old code, which wrote a JSON value in Rust's Debug form (`Json(String("x"))`),
/// so a hand-edited feed address was a nonsense URL.
#[test]
fn a_json_text_or_number_setting_reads_as_its_text() {
    for (raw, want) in [
        ("\"https://example.test/feed\"", "https://example.test/feed"),
        ("42", "42"),
    ] {
        let entry = |name: &str| {
            format!(
                "\"{name}\": {{\"data_type\": \"axis_value\", \"value\": {raw}, \"properties\": {{}}, \"expose\": false}}"
            )
        };
        let file = format!(
            "{{\"global\": {{\"internal\": {{{}, {}}}}}}}",
            entry("update-feed-url"),
            entry("skipped-update-version"),
        );
        let rig = rig_with(true, Some(&file));
        assert_eq!(rig.backend.feed_url(), want, "{raw}");
        assert_eq!(rig.backend.skipped_version(), want, "{raw}");
    }
    // A float-typed entry reads as Python's `str()` of it, not as its Rust debug form.
    let entry = |name: &str| {
        format!("\"{name}\": {{\"data_type\": \"float\", \"value\": 1.5, \"properties\": {{}}, \"expose\": false}}")
    };
    let file = format!(
        "{{\"global\": {{\"internal\": {{{}, {}}}}}}}",
        entry("update-feed-url"),
        entry("skipped-update-version"),
    );
    let rig = rig_with(true, Some(&file));
    assert_eq!(rig.backend.feed_url(), "1.5");
    assert_eq!(rig.backend.skipped_version(), "1.5");
}

#[test]
fn a_setting_that_is_not_registered_reads_as_its_default() {
    let rig = rig(false);
    assert!(!rig.backend.check_for_updates());
    assert_eq!(rig.backend.feed_url(), "");
    assert_eq!(rig.backend.last_run_version(), "");
    // The pending pair is the update's own and is there.
    assert_eq!(rig.backend.pending(), (String::new(), String::new()));
}

#[test]
fn the_facts_the_program_gives() {
    let rig = rig(true);
    assert_eq!(rig.backend.running_version(), "1.1.3");
    assert!(rig.backend.updates_dir().ends_with("updates"));
    // No uninstaller next to the program: a portable copy; with one: installed.
    assert_eq!(rig.backend.install_kind(), "portable");
    let program = rig.dir.join("program");
    std::fs::create_dir_all(&program).unwrap();
    std::fs::write(program.join("unins000.exe"), b"x").unwrap();
    assert_eq!(rig.backend.install_kind(), "installed");
}

#[test]
fn the_installer_and_the_page_go_to_the_shell() {
    let rig = rig(true);
    assert!(!rig.backend.start_detached(
        Path::new("C:/u/Setup.exe"),
        &["/SILENT".to_owned()],
        Path::new("C:/u")
    ));
    rig.shell.answer.store(true, Ordering::SeqCst);
    assert!(rig
        .backend
        .start_detached(Path::new("C:/u/Setup.exe"), &[], Path::new("C:/u")));
    assert_eq!(lock(&rig.shell.started).len(), 2);
    rig.backend.open_url("https://example.invalid/releases");
    assert_eq!(*lock(&rig.shell.urls), ["https://example.invalid/releases"]);
    // The real launcher starts nothing under a test run.
    assert!(!InstallerLauncher::new().start(Path::new("C:/u/Setup.exe"), &[], Path::new("C:/u")));
}

#[test]
fn offline_is_read_on_every_call() {
    let _env = lock(&ENV);
    let g = golden();
    let want = &g["offline"];
    // Environment variables are the process's: this test is the only one that sets this one.
    let rig = rig(true);
    std::env::set_var("GREMLIN_OFFLINE", "1");
    assert_eq!(rig.backend.offline(), want["offline"].as_bool().unwrap());
    assert_eq!(
        rig.backend
            .fetch("http://127.0.0.1:1/x", Duration::from_secs(1))
            .unwrap_err(),
        s(&want["fetch"])
    );
    let part = rig.dir.join("off");
    let end = rig.backend.download(
        "http://127.0.0.1:1/x",
        &part,
        Duration::from_secs(1),
        Arc::new(|_| {}),
        Arc::new(|| false),
    );
    assert_eq!(end, TransferEnd::NetworkError(s(&want["download"][1])));
    std::env::set_var("GREMLIN_OFFLINE", "");
    assert_eq!(
        rig.backend.offline(),
        want["empty_value"].as_bool().unwrap()
    );
    std::env::remove_var("GREMLIN_OFFLINE");
    assert_eq!(rig.backend.offline(), want["unset"].as_bool().unwrap());
}

// ------------------------------------------------------------------ the scripted server

/// The reply to one request path.
fn reply(path: &str) -> (Vec<u8>, usize, &'static str) {
    let body: Vec<u8> = (0..=255_u8).cycle().take(256 * 700).collect();
    match path {
        "/ok" => (body.clone(), body.len(), "200 OK"),
        "/empty" => (Vec::new(), 0, "200 OK"),
        // A body that arrives in pieces, one every 40 ms, so a cancel has time to come.
        "/trickle" => (body.clone(), body.len(), "200 OK"),
        // Headers, then nothing: the stall.
        "/stall" => (Vec::new(), 1000, "200 OK"),
        _ => (Vec::new(), 0, "404 Not Found"),
    }
}

/// What the requests carried: each one's path and headers.
type RequestLog = Vec<(String, Vec<(String, String)>)>;
type Seen = Arc<Mutex<RequestLog>>;

struct Server {
    port: u16,
    stop: Arc<Event>,
    seen: Seen,
    accept: ThreadHandle,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(Event::new());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (stop2, seen2) = (Arc::clone(&stop), Arc::clone(&seen));
        let accept = threads::start(
            "update test server",
            move || {
                let mut n = 0_u64;
                while !stop2.is_set() {
                    match listener.accept() {
                        Ok((conn, _)) => {
                            n += 1;
                            let (stop, seen) = (Arc::clone(&stop2), Arc::clone(&seen2));
                            let _ = threads::start(
                                &format!("update test connection {n}"),
                                move || serve(conn, &stop, &seen),
                                None,
                            );
                        }
                        Err(_) => SystemClock.sleep(Duration::from_millis(2)),
                    }
                }
            },
            None,
        )
        .expect("start");
        Self {
            port,
            stop,
            seen,
            accept,
        }
    }

    fn base(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.set();
        self.accept.wait(Duration::from_secs(5));
    }
}

fn serve(mut conn: TcpStream, stop: &Event, seen: &Mutex<RequestLog>) {
    let _ = conn.set_nonblocking(false);
    let _ = conn.set_read_timeout(Some(Duration::from_secs(5)));
    let mut data = Vec::new();
    let mut buf = [0_u8; 4096];
    while !data.windows(4).any(|w| w == b"\r\n\r\n") {
        match conn.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => data.extend_from_slice(&buf[..n]),
        }
    }
    let text = String::from_utf8_lossy(&data).into_owned();
    let mut lines = text.split("\r\n");
    let path = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .unwrap_or("/")
        .to_owned();
    let headers: Vec<(String, String)> = lines
        .take_while(|l| !l.is_empty())
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
    lock(seen).push((path.clone(), headers));
    let (body, length, status) = reply(&path);
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    if conn.write_all(head.as_bytes()).is_err() {
        return;
    }
    if path == "/trickle" {
        for piece in body.chunks(64 * 1024) {
            if stop.is_set() || conn.write_all(piece).is_err() {
                return;
            }
            let _ = conn.flush();
            SystemClock.sleep(Duration::from_millis(40));
        }
    } else if path == "/stall" {
        // Hold the connection until the test is over.
        for _ in 0..200 {
            if stop.is_set() {
                break;
            }
            SystemClock.sleep(Duration::from_millis(25));
        }
    } else {
        let _ = conn.write_all(&body);
    }
    let _ = conn.shutdown(std::net::Shutdown::Both);
}

fn headers_without_host(headers: &[(String, String)]) -> Json {
    let mut pairs: Vec<(String, String)> = headers
        .iter()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("host"))
        .map(|(k, v)| (k.to_ascii_lowercase(), v.clone()))
        .collect();
    pairs.sort();
    serde_json::json!(pairs)
}

fn golden_headers(v: &Json) -> Json {
    let mut pairs: Vec<(String, String)> = v
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), s(v)))
        .collect();
    pairs.sort();
    serde_json::json!(pairs)
}

#[test]
fn fetch_and_download_match_python_over_a_scripted_server() {
    let _env = online();
    let g = golden();
    let server = Server::start();
    let rig = rig(true);
    for case in g["net"].as_array().unwrap() {
        let path = s(&case["path"]);
        lock(&server.seen).clear();
        match (
            s(&case["kind"]).as_str(),
            case["cancelled"].as_bool(),
            case["no_folder"].as_bool(),
        ) {
            ("fetch", _, _) if path == "file" => {
                let got = rig
                    .backend
                    .fetch("file:///C:/x", Duration::from_secs(5))
                    .unwrap_err();
                assert_eq!(got, s(&case["error"]));
            }
            ("fetch", _, _) => {
                let got = rig
                    .backend
                    .fetch(&format!("{}{path}", server.base()), Duration::from_secs(5));
                match case["error"].as_str() {
                    Some(error) => assert_eq!(got.unwrap_err(), error, "{path}"),
                    None => assert_eq!(
                        got.unwrap().len() as u64,
                        case["bytes"].as_u64().unwrap(),
                        "{path}"
                    ),
                }
                let seen = lock(&server.seen).clone();
                let want = case["request"].as_array().unwrap();
                assert_eq!(seen.len(), want.len(), "{path}");
                assert_eq!(
                    headers_without_host(&seen[0].1),
                    golden_headers(&want[0]["headers"]),
                    "{path}: headers"
                );
            }
            (_, Some(true), _) => {
                let part = rig.dir.join("part_cancelled");
                let progress = Arc::new(Mutex::new(Vec::new()));
                let p = Arc::clone(&progress);
                let end = rig.backend.download(
                    &format!("{}{path}", server.base()),
                    &part,
                    Duration::from_secs(5),
                    Arc::new(move |n| lock(&p).push(n)),
                    Arc::new(|| true),
                );
                assert_eq!(end, TransferEnd::Cancelled);
                assert!(lock(&progress).is_empty());
                assert_eq!(std::fs::metadata(&part).unwrap().len(), 0);
            }
            (_, _, Some(true)) => {
                let part = rig.dir.join("no folder").join("part");
                let end = rig.backend.download(
                    &format!("{}{path}", server.base()),
                    &part,
                    Duration::from_secs(5),
                    Arc::new(|_| {}),
                    Arc::new(|| false),
                );
                assert!(matches!(end, TransferEnd::WriteError(_)), "{end:?}");
            }
            _ => {
                let part = rig.dir.join(format!("part{}", path.replace('/', "_")));
                let progress = Arc::new(Mutex::new(Vec::new()));
                let p = Arc::clone(&progress);
                let end = rig.backend.download(
                    &format!("{}{path}", server.base()),
                    &part,
                    Duration::from_secs(5),
                    Arc::new(move |n| lock(&p).push(n)),
                    Arc::new(|| false),
                );
                let want = case["result"].as_array().unwrap();
                match (s(&want[0]).as_str(), &end) {
                    ("finished", TransferEnd::Finished) => {}
                    ("network", TransferEnd::NetworkError(text)) => {
                        assert_eq!(text, &s(&want[1]), "{path}");
                    }
                    other => panic!("{path}: {other:?}"),
                }
                let got: Vec<u64> = lock(&progress).clone();
                let want_progress: Vec<u64> = case["progress"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_u64().unwrap())
                    .collect();
                assert_eq!(got, want_progress, "{path}: progress");
                assert_eq!(
                    std::fs::metadata(&part).unwrap().len(),
                    case["file_size"].as_u64().unwrap(),
                    "{path}"
                );
                let seen = lock(&server.seen).clone();
                assert_eq!(
                    headers_without_host(&seen[0].1),
                    golden_headers(&case["request"][0]["headers"]),
                    "{path}: headers"
                );
            }
        }
    }
}

/// Race: the user cancels a download that is arriving in pieces from another thread; it
/// ends `Cancelled` at the next piece, with what had arrived on disk and in `progress`.
#[test]
fn a_cancel_from_another_thread_ends_the_download() {
    let _env = online();
    let server = Server::start();
    let rig = Arc::new(rig(true));
    let cancelled = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(Mutex::new(Vec::<u64>::new()));
    let result = Arc::new(Mutex::new(None));
    let worker = {
        let (rig, cancelled, progress, result) = (
            Arc::clone(&rig),
            Arc::clone(&cancelled),
            Arc::clone(&progress),
            Arc::clone(&result),
        );
        let url = format!("{}/trickle", server.base());
        let part = rig.dir.join("trickle.part");
        threads::start(
            "update test download",
            move || {
                let (p, c) = (Arc::clone(&progress), Arc::clone(&cancelled));
                let end = rig.backend.download(
                    &url,
                    &part,
                    Duration::from_secs(5),
                    Arc::new(move |n| lock(&p).push(n)),
                    Arc::new(move || c.load(Ordering::SeqCst)),
                );
                *lock(&result) = Some(end);
            },
            None,
        )
        .expect("start")
    };
    // Wait (bounded) for the first piece, then cancel.
    for _ in 0..400 {
        if !lock(&progress).is_empty() {
            break;
        }
        SystemClock.sleep(Duration::from_millis(10));
    }
    assert!(!lock(&progress).is_empty(), "no piece arrived");
    cancelled.store(true, Ordering::SeqCst);
    assert!(
        worker.wait(Duration::from_secs(10)),
        "the download did not end"
    );
    assert_eq!(lock(&result).take(), Some(TransferEnd::Cancelled));
    let got = lock(&progress).clone();
    assert!(got.windows(2).all(|w| w[0] < w[1]), "{got:?}");
    let on_disk = std::fs::metadata(rig.dir.join("trickle.part"))
        .unwrap()
        .len();
    assert_eq!(on_disk, *got.last().unwrap());
}

/// A server that stops sending: the stall ends the download with the transport's words and
/// the program does not hang.
#[test]
fn a_stalled_download_ends_after_the_stall_time() {
    let _env = online();
    let server = Server::start();
    let rig = rig(true);
    let started = SystemClock.monotonic();
    let end = rig.backend.download(
        &format!("{}/stall", server.base()),
        &rig.dir.join("stall.part"),
        Duration::from_millis(400),
        Arc::new(|_| {}),
        Arc::new(|| false),
    );
    match end {
        TransferEnd::NetworkError(text) => assert!(text.contains("timed out"), "{text}"),
        other => panic!("{other:?}"),
    }
    assert!(SystemClock.monotonic() - started < Duration::from_secs(10));
}
