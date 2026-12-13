// SPDX-License-Identifier: GPL-3.0-only

//! Mirrors the helper, recovery and seam tests of `test/unit/test_ssm_disable.py` (names
//! kept), with every Windows seam faked: nothing is elevated, no helper starts, no device
//! is switched. Time is a VirtualClock the tests step.

use super::*;
use crate::clock::VirtualClock;
use crate::device_helper_protocol::check_request;
use crate::screen_saver::device_disable::TO_BE_DISABLED;
use crate::screen_saver::PowerOffWait;
use serde_json::{json, Map};
use std::sync::atomic::AtomicUsize;
use std::time::UNIX_EPOCH;

const KB: &str = "HID\\VID_046D&PID_C52B&MI_00\\7&1A2B3C4D&0&0000";
const PAD: &str = "HID\\VID_045E&PID_0B13\\8&2222&0&0000";
const WHEEL: &str = "HID\\VID_346E&PID_0006\\9&3333&0&0000";
const OTHER: &str = "HID\\VID_1234&PID_5678\\1&4444&0&0000";

/// Windows' device status, shared by the fake helper and the status seam.
type Status = Arc<Mutex<HashMap<String, String>>>;

/// The helper's side: applies allowed requests to the fake Windows status, recording the
/// journal file as it was when each request came (Python `FakeConn`).
struct FakeConn {
    status: Status,
    journal_file: PathBuf,
    requests: Mutex<Vec<Frame>>,
    answer: Mutex<Option<Frame>>,
    closed: AtomicBool,
}

impl HelperConnection for FakeConn {
    fn send(&self, req: &Frame) -> Result<(), PipeError> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(PipeError::new(PipeErrorCode::Closed, "closed"));
        }
        lock(&self.requests).push(req.clone());
        let journal: Map<String, Value> = std::fs::read_to_string(&self.journal_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let checked = check_request(req, &journal);
        let mut results: Map<String, Value> = checked
            .refused
            .into_iter()
            .map(|(k, v)| (k, Value::String(v)))
            .collect();
        let op = req.get("op").and_then(Value::as_str).unwrap_or("");
        for id in checked.allowed {
            let st = if op == "disable" { DISABLED } else { ENABLED };
            lock(&self.status).insert(id.clone(), st.into());
            results.insert(id, Value::String("done".into()));
        }
        *lock(&self.answer) = Some(
            json!({"ok": true, "results": Value::Object(results)})
                .as_object()
                .cloned()
                .unwrap_or_default(),
        );
        Ok(())
    }

    fn recv(&self, _timeout: Duration) -> Result<Frame, PipeError> {
        lock(&self.answer)
            .take()
            .ok_or_else(|| PipeError::new(PipeErrorCode::Timeout, "no answer in time"))
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

impl FakeConn {
    fn ops(&self) -> Vec<String> {
        lock(&self.requests)
            .iter()
            .map(|r| r["op"].as_str().unwrap_or("").to_owned())
            .collect()
    }
}

/// A `pipe::Listener` stand-in. Without a connection, accept() waits for its stop flag
/// (bounded, real time) and returns None, as the real one does.
#[derive(Default)]
struct FakeListener {
    conn: Option<Arc<FakeConn>>,
    /// Real time accept() takes before it answers (a slow accept thread).
    delay: Duration,
    /// accept() is waiting for its stop flag: only now may the test clock move on.
    waiting: AtomicBool,
    closed: AtomicBool,
    accepts: Mutex<Vec<(Duration, Option<u32>)>>,
    /// accept() returned because its stop flag was set.
    stopped: AtomicBool,
    /// Errors accept() returns first, in order.
    errors: Mutex<VecDeque<PipeError>>,
    /// An error accept() always returns.
    always: Option<PipeError>,
}

impl HelperListener for FakeListener {
    fn accept(
        &self,
        stop: &AtomicBool,
        timeout: Duration,
        expect_pid: Option<u32>,
    ) -> Result<Option<Arc<dyn HelperConnection>>, PipeError> {
        if let Some(e) = &self.always {
            return Err(e.clone());
        }
        let queued = lock(&self.errors).pop_front();
        if let Some(e) = queued {
            return Err(e);
        }
        if !self.delay.is_zero() {
            Event::new().wait_timeout(self.delay);
        }
        lock(&self.accepts).push((timeout, expect_pid));
        match &self.conn {
            Some(conn) => Ok(Some(conn.clone() as Arc<dyn HelperConnection>)),
            None => {
                let tick = Event::new();
                self.waiting.store(true, Ordering::SeqCst);
                for _ in 0..3000 {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    tick.wait_timeout(Duration::from_millis(10));
                }
                self.stopped
                    .store(stop.load(Ordering::SeqCst), Ordering::SeqCst);
                Ok(None)
            }
        }
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

struct FakeProcess(Option<u32>);

impl HelperProcess for FakeProcess {
    fn pid(&self) -> Option<u32> {
        self.0
    }
    fn running(&self) -> bool {
        true
    }
    fn close(&self) {}
}

#[derive(Default)]
struct FakeWatch {
    ids: Mutex<Vec<String>>,
    closed: AtomicBool,
}

impl DeviceWatch for FakeWatch {
    fn set_ids(&self, ids: &[String]) -> Vec<String> {
        let mut now = lock(&self.ids);
        let fresh: Vec<String> = ids.iter().filter(|i| !now.contains(i)).cloned().collect();
        *now = ids.to_vec();
        fresh
    }
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct WinState {
    launches: Vec<(String, String)>,
    refuse: bool,
    no_connect: bool,
    listener: Option<Arc<FakeListener>>,
    listener_address: String,
    keys: Vec<Vec<u8>>,
    accept_errors: Vec<PipeError>,
    accept_always: Option<PipeError>,
    accept_delay: Duration,
    watch: Option<Arc<FakeWatch>>,
    on_arrival: Option<ArrivalFn>,
}

/// Windows (Python `FakeWindows`).
struct FakeWindows {
    status: Status,
    conn: Arc<FakeConn>,
    s: Mutex<WinState>,
    random: AtomicUsize,
}

impl FakeWindows {
    fn st(&self) -> std::sync::MutexGuard<'_, WinState> {
        lock(&self.s)
    }
    fn set(&self, id: &str, status: &str) {
        lock(&self.status).insert(id.into(), status.into());
    }
    fn get(&self, id: &str) -> String {
        lock(&self.status)
            .get(id)
            .cloned()
            .unwrap_or_else(|| NOT_PRESENT.into())
    }
}

impl DisablerSeams for FakeWindows {
    fn helper_command(&self, pipe: &str, journal: &Path, key: &Path) -> (String, String) {
        helper_command(
            &HelperProgram::Exe(PathBuf::from(r"C:\Program")),
            pipe,
            journal,
            key,
            4000,
        )
    }

    fn launch(&self, file: &str, parameters: &str) -> Result<Arc<dyn HelperProcess>, LaunchError> {
        let mut s = self.st();
        s.launches.push((file.into(), parameters.into()));
        if s.refuse {
            return Err(LaunchError::Refused);
        }
        Ok(Arc::new(FakeProcess(Some(4321))))
    }

    fn listen(&self, address: &str, authkey: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
        assert!(address.starts_with(PIPE_PREFIX));
        assert!(authkey.len() >= 16);
        let mut s = self.st();
        s.listener_address = address.into();
        s.keys.push(authkey.to_vec());
        let listener = Arc::new(FakeListener {
            conn: (!s.no_connect).then(|| self.conn.clone()),
            errors: Mutex::new(s.accept_errors.drain(..).collect()),
            always: s.accept_always.clone(),
            delay: s.accept_delay,
            ..FakeListener::default()
        });
        s.listener = Some(listener.clone());
        Ok(listener)
    }

    fn write_key(&self, path: &Path, key: &[u8]) -> Result<(), String> {
        std::fs::write(path, key).map_err(|e| e.to_string())
    }

    fn status(&self, device_id: &str) -> Result<String, String> {
        Ok(self.get(device_id))
    }

    fn watch(&self, on_arrival: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
        let watch = Arc::new(FakeWatch::default());
        let mut s = self.st();
        s.watch = Some(watch.clone());
        s.on_arrival = Some(on_arrival);
        Ok(watch)
    }

    fn random_bytes(&self, n: usize) -> Vec<u8> {
        let base = self.random.fetch_add(1, Ordering::SeqCst);
        (0..n).map(|i| (base * 31 + i * 7 + 1) as u8).collect()
    }
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Env {
    disabler: DeviceDisabler,
    windows: Arc<FakeWindows>,
    clock: VirtualClock,
    dir: PathBuf,
    journal_file: PathBuf,
    key_file: PathBuf,
}

impl Env {
    fn new() -> Self {
        crate::log::tests::test_log();
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("gremlin_ssm_dis_{}_{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let journal_file = journal_path(&dir);
        let key_file = key_path(&dir);
        let status: Status = Arc::default();
        let conn = Arc::new(FakeConn {
            status: status.clone(),
            journal_file: journal_file.clone(),
            requests: Mutex::default(),
            answer: Mutex::default(),
            closed: AtomicBool::new(false),
        });
        let windows = Arc::new(FakeWindows {
            status,
            conn,
            s: Mutex::default(),
            random: AtomicUsize::new(0),
        });
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        );
        let disabler = DeviceDisabler::new(
            journal_file.clone(),
            key_file.clone(),
            windows.clone(),
            Arc::new(clock.clone()),
            1.0,
            Arc::new(|_| {}),
        );
        Self {
            disabler,
            windows,
            clock,
            dir,
            journal_file,
            key_file,
        }
    }

    /// start_helper until on_done (Python `_start`). The clock moves on only while the
    /// accept thread waits for its stop flag (no connection is coming), so a slow accept
    /// thread on a busy PC never runs into the connect timeout.
    fn start(&self) -> (bool, String) {
        let got: Arc<Mutex<Option<(bool, String)>>> = Arc::default();
        let done = Arc::new(Event::new());
        let (g, d) = (got.clone(), done.clone());
        self.disabler.start_helper(Box::new(move |ok, error| {
            *lock(&g) = Some((ok, error.to_owned()));
            d.set();
        }));
        for _ in 0..3000 {
            if done.wait_timeout(Duration::from_millis(10)) {
                break;
            }
            let listener = self.windows.st().listener.clone();
            if listener.is_some_and(|l| l.waiting.load(Ordering::SeqCst)) {
                self.clock.step(Duration::from_secs_f64(0.25));
            }
        }
        let answer = lock(&got).clone();
        answer.expect("start_helper never called on_done")
    }

    fn settle(&self) {
        assert!(self.disabler.wait_idle(Duration::from_secs(10)));
    }

    fn write(&self, entries: &[(&str, &str, &str)]) {
        let mut journal = Journal::load(&self.journal_file);
        for (id, name, state) in entries {
            journal.set(id, name, state, "", "2026-01-01T00:00:00");
        }
        journal
            .save(&crate::clock::SystemClock)
            .expect("journal saved");
    }

    fn state(&self, id: &str) -> String {
        Journal::load(&self.journal_file).state(id).to_owned()
    }

    fn wait_for(&self, what: impl Fn() -> bool) -> bool {
        let tick = Event::new();
        for _ in 0..500 {
            if what() {
                return true;
            }
            tick.wait_timeout(Duration::from_millis(10));
        }
        what()
    }
}

impl Drop for Env {
    fn drop(&mut self) {
        self.disabler.stop_helper();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// The helper -----------------------------------------------------------------------

#[test]
fn test_start_helper_connects_and_pings() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    assert!(e.disabler.helper_running());
    assert_eq!(e.disabler.status_text(), "");
    assert_eq!(
        *lock(&e.windows.conn.requests),
        vec![make_request("ping", &[]).expect("ping")]
    );
    let (file, params) = e.windows.st().launches[0].clone();
    for arg in ["--pipe", "--journal", "--key", "--parent"] {
        assert!(params.contains(arg), "{arg} in {params}");
    }
    assert!(!file.is_empty() && !params.is_empty());
}

#[test]
fn test_key_file_holds_the_authkey() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    let seen = e.windows.st().keys[0].clone();
    assert_eq!(std::fs::read(&e.key_file).expect("key file"), seen);
    let params = e.windows.st().launches[0].1.clone();
    let pipe_arg = params
        .split("--pipe ")
        .nth(1)
        .and_then(|t| t.split_whitespace().next())
        .unwrap_or("")
        .trim_matches('"')
        .to_owned();
    assert_eq!(
        format!("{PIPE_PREFIX}{pipe_arg}"),
        e.windows.st().listener_address
    );
}

#[test]
fn test_refused_reports_false_and_status_text() {
    let e = Env::new();
    e.windows.st().refuse = true;
    let (ok, error) = e.start();
    assert!(!ok);
    assert!(error.contains("refused"));
    assert!(!e.disabler.helper_running());
    let text = e.disabler.status_text();
    assert!(text.starts_with(HELPER_NOT_RUNNING_TEXT));
    assert!(text.contains("refused"));
    let listener = e.windows.st().listener.clone().expect("listener");
    assert!(listener.closed.load(Ordering::SeqCst));
}

#[test]
fn test_no_connection_times_out() {
    let e = Env::new();
    e.windows.st().no_connect = true;
    let (ok, error) = e.start();
    assert!(!ok && error == NO_CONNECTION_TEXT);
    assert!(e
        .disabler
        .status_text()
        .starts_with(HELPER_NOT_RUNNING_TEXT));
}

#[test]
fn test_status_text_empty_when_not_wanted() {
    let e = Env::new();
    assert_eq!(e.disabler.status_text(), "");
    e.windows.st().refuse = true;
    e.start();
    e.disabler.stop_helper();
    assert_eq!(e.disabler.status_text(), "");
}

#[test]
fn test_stop_helper_sends_quit() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    e.disabler.stop_helper();
    assert_eq!(
        lock(&e.windows.conn.requests).last().cloned(),
        make_request("quit", &[])
    );
    assert!(!e.disabler.helper_running());
}

#[test]
fn test_recover_at_start_enables_everything_not_enabled() {
    let e = Env::new();
    e.write(&[
        (KB, "Keyboard", TO_BE_DISABLED),
        (PAD, "Pad", DISABLED),
        (WHEEL, "Wheel", ENABLED),
    ]);
    for (id, st) in [
        (KB, DISABLED),
        (PAD, DISABLED),
        (WHEEL, ENABLED),
        (OTHER, DISABLED),
    ] {
        e.windows.set(id, st);
    }
    e.disabler.recover_at_start();
    assert!(e.wait_for(|| e.disabler.helper_running()
        && e.windows.conn.ops().last().map(String::as_str) == Some("enable")));
    e.settle();
    assert!(!e.windows.st().launches.is_empty());
    let enables: Vec<Frame> = lock(&e.windows.conn.requests)
        .iter()
        .filter(|r| r["op"] == "enable")
        .cloned()
        .collect();
    assert_eq!(enables.len(), 1);
    let mut ids: Vec<String> = enables[0]["ids"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    let mut want = vec![KB.to_owned(), PAD.to_owned()];
    want.sort();
    assert_eq!(ids, want);
    let after = Journal::load(&e.journal_file);
    assert!(after.entries().iter().all(|(_, en)| en.state == ENABLED));
    assert_eq!(e.windows.get(OTHER), DISABLED);
}

#[test]
fn test_recover_at_start_does_nothing_when_all_enabled() {
    let e = Env::new();
    e.write(&[(KB, "Keyboard", ENABLED)]);
    e.disabler.recover_at_start();
    e.settle();
    assert!(e.windows.st().launches.is_empty());
}

#[test]
fn test_recover_refused_leaves_journal_and_says_so() {
    let e = Env::new();
    e.write(&[(KB, "Keyboard", DISABLED)]);
    e.windows.st().refuse = true;
    e.disabler.recover_at_start();
    assert!(e.wait_for(|| !e.disabler.status_text().is_empty()));
    assert!(e.disabler.status_text().contains("refused"));
    assert_eq!(e.state(KB), DISABLED);
}

#[test]
fn test_helper_command_from_source_runs_the_script() {
    let program = HelperProgram::Script {
        python: PathBuf::from(r"C:\Python\python.exe"),
        script: PathBuf::from(r"C:\src\gremlin_device_helper.py"),
    };
    let (file, params) = helper_command(&program, "ab", Path::new("J"), Path::new("K"), 1234);
    assert_eq!(file, r"C:\Python\python.exe");
    assert!(params.contains(HELPER_SCRIPT));
    assert!(params.contains("--parent 1234"));
    assert_eq!(
        params,
        r#""C:\src\gremlin_device_helper.py" --pipe "ab" --journal "J" --key "K" --parent 1234"#
    );
}

#[test]
fn test_helper_command_frozen_uses_the_exe() {
    let program = HelperProgram::Exe(PathBuf::from(r"C:\Program"));
    let (file, params) = helper_command(&program, "ab", Path::new("J"), Path::new("K"), 1);
    assert_eq!(
        Path::new(&file).file_name().and_then(|f| f.to_str()),
        Some(HELPER_EXE)
    );
    assert!(!params.contains(HELPER_SCRIPT));
}

#[test]
fn test_accept_expects_the_launched_helpers_pid() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    let listener = e.windows.st().listener.clone().expect("listener");
    assert_eq!(
        *lock(&listener.accepts),
        vec![(Duration::from_secs_f64(1.0), Some(4321))]
    );
}

#[test]
fn test_no_connection_sets_the_stop_event_without_a_self_connect() {
    let e = Env::new();
    e.windows.st().no_connect = true;
    assert_eq!(e.start(), (false, NO_CONNECTION_TEXT.to_owned()));
    let listener = e.windows.st().listener.clone().expect("listener");
    assert!(e.wait_for(|| listener.stopped.load(Ordering::SeqCst)));
    assert!(listener.closed.load(Ordering::SeqCst));
}

/// A busy PC: the accept thread answers late in real time. The connect timeout is the
/// test clock's, which must not move on meanwhile (run alone, the disabler tests passed;
/// under load, starts failed with "did not connect in time").
#[test]
fn a_slow_accept_thread_still_connects() {
    let e = Env::new();
    e.windows.st().accept_delay = Duration::from_millis(300);
    assert_eq!(e.start(), (true, String::new()));
    assert!(e.disabler.helper_running());
}

#[test]
fn test_another_process_is_turned_away_and_the_wait_goes_on() {
    let e = Env::new();
    e.windows.st().accept_errors = vec![
        PipeError::new(PipeErrorCode::WrongProcess, "not the helper"),
        PipeError::new(PipeErrorCode::AuthFailed, "wrong key"),
    ];
    assert_eq!(e.start(), (true, String::new()));
    assert!(e.disabler.helper_running());
}

#[test]
fn test_a_failed_handshake_from_the_helper_is_reported() {
    let e = Env::new();
    e.windows.st().accept_always =
        Some(PipeError::new(PipeErrorCode::Closed, "the helper hung up"));
    let (ok, error) = e.start();
    assert!(
        !ok && error.starts_with("The helper did not connect ("),
        "{error}"
    );
    assert_eq!(
        error,
        "The helper did not connect (the helper hung up (code: closed))."
    );
}

#[test]
fn test_launched_venv_python_has_no_pid_to_check() {
    let venv = r"C:\venv\Scripts\python.exe";
    assert!(!connects_itself(venv, false, venv, r"C:\Python\python.exe"));
    assert!(connects_itself(
        r"C:\Program\Gremlin Device Helper.exe",
        false,
        venv,
        r"C:\Python\python.exe"
    ));
    assert!(connects_itself(venv, false, venv, venv));
    assert!(connects_itself(venv, true, venv, r"C:\Python\python.exe"));
}

// The job thread: the queue, the merge and the arrival retries ----------------------

/// The fake Windows, with a status read that waits for `gate` (holds the job thread) on
/// [`GATE`] and panics on [`KB`] when `boom`.
struct Wrapped {
    inner: Arc<FakeWindows>,
    gate: Arc<Event>,
    boom: bool,
}

const GATE: &str = r"HID\VID_0000&PID_0001\1&1&0&0000";

impl DisablerSeams for Wrapped {
    fn helper_command(&self, p: &str, j: &Path, k: &Path) -> (String, String) {
        self.inner.helper_command(p, j, k)
    }
    fn launch(&self, f: &str, p: &str) -> Result<Arc<dyn HelperProcess>, LaunchError> {
        self.inner.launch(f, p)
    }
    fn listen(&self, a: &str, k: &[u8]) -> Result<Arc<dyn HelperListener>, String> {
        self.inner.listen(a, k)
    }
    fn write_key(&self, p: &Path, k: &[u8]) -> Result<(), String> {
        self.inner.write_key(p, k)
    }
    fn status(&self, id: &str) -> Result<String, String> {
        if id == GATE {
            self.gate.wait_timeout(Duration::from_secs(5));
        }
        if self.boom && id == KB {
            panic!("status reader broke");
        }
        self.inner.status(id)
    }
    fn watch(&self, a: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String> {
        self.inner.watch(a)
    }
    fn random_bytes(&self, n: usize) -> Vec<u8> {
        self.inner.random_bytes(n)
    }
}

fn wrapped(e: &Env, boom: bool) -> (DeviceDisabler, Arc<Event>) {
    let gate = Arc::new(Event::new());
    let d = DeviceDisabler::new(
        e.journal_file.clone(),
        e.key_file.clone(),
        Arc::new(Wrapped {
            inner: e.windows.clone(),
            gate: gate.clone(),
            boom,
        }),
        Arc::new(e.clock.clone()),
        1.0,
        Arc::new(|_| {}),
    );
    let got = Arc::new(Event::new());
    let g = got.clone();
    d.start_helper(Box::new(move |_, _| g.set()));
    assert!(got.wait_timeout(Duration::from_secs(10)));
    (d, gate)
}

#[test]
fn queued_enables_merge_into_one_and_a_retry_counts_once_merged() {
    let e = Env::new();
    e.write(&[(KB, "Keyboard", DISABLED)]);
    e.windows.set(KB, DISABLED);
    e.windows.set(GATE, ENABLED);
    let (d, gate) = wrapped(&e, false);
    // A disable job holds the job thread, so the enables wait in the queue.
    d.disable(&[("Gate".into(), GATE.into())]);
    assert!(e.wait_for(|| lock(&d.shared.state).running.is_some()));
    d.shared.retry(); // an uncounted retry
    assert_eq!(lock(&d.shared.state).jobs.len(), 1);
    d.enable_pending(); // merged into it: now counted
    d.enable_pending(); // merged again
    assert_eq!(lock(&d.shared.state).jobs.len(), 1);
    let queued = lock(&d.shared.state).queued_enable.clone().expect("queued");
    assert!(queued.counted.load(Ordering::SeqCst));
    gate.set();
    assert!(d.wait_idle(Duration::from_secs(10)));
    let ops = e.windows.conn.ops();
    assert_eq!(ops.iter().filter(|o| *o == "enable").count(), 1, "{ops:?}");
    assert_eq!(e.state(KB), ENABLED);
    d.stop_helper();
}

#[test]
fn a_disable_after_a_queued_enable_runs_before_a_new_enable() {
    let e = Env::new();
    e.windows.set(GATE, ENABLED);
    let (d, gate) = wrapped(&e, false);
    d.disable(&[("Gate".into(), GATE.into())]);
    assert!(e.wait_for(|| lock(&d.shared.state).running.is_some()));
    d.enable_pending();
    d.disable(&[("Pad".into(), PAD.into())]);
    d.enable_pending(); // not merged into the enable before the disable
    let names: Vec<JobName> = lock(&d.shared.state).jobs.iter().map(|j| j.name).collect();
    assert_eq!(
        names,
        vec![JobName::Enable, JobName::Disable, JobName::Enable]
    );
    gate.set();
    assert!(d.wait_idle(Duration::from_secs(10)));
    d.stop_helper();
}

#[test]
fn an_arrival_retry_that_switches_nothing_never_counts() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    e.write(&[(WHEEL, "Wheel", TO_BE_ENABLED)]);
    // Not plugged in: the retry asks nothing.
    e.disabler.on_device_arrival();
    e.settle();
    assert!(!e.disabler.switching());
    assert!(!e.windows.conn.ops().contains(&"enable".to_owned()));
    assert_eq!(e.state(WHEEL), TO_BE_ENABLED);
}

#[test]
fn a_watched_device_back_is_retried_after_the_arrival_delay() {
    let e = Env::new();
    e.write(&[(WHEEL, "Wheel", DISABLED)]);
    assert_eq!(e.start(), (true, String::new()));
    // The enable finds it unplugged: it waits and is watched.
    e.disabler.enable_pending();
    e.settle();
    assert_eq!(e.state(WHEEL), TO_BE_ENABLED);
    let watch = e.windows.st().watch.clone().expect("watched");
    assert_eq!(*lock(&watch.ids), vec![WHEEL.to_owned()]);
    // Plugged in again (still flagged disabled): retried 0.5 s after the report.
    e.windows.set(WHEEL, DISABLED);
    let arrival = e.windows.st().on_arrival.clone().expect("callback");
    arrival(&WHEEL.to_lowercase());
    e.clock.step(Duration::from_secs_f64(0.4));
    e.settle();
    assert!(!e.windows.conn.ops().contains(&"enable".to_owned()));
    e.clock.step(Duration::from_secs_f64(0.2));
    assert!(e.wait_for(|| e.windows.conn.ops().contains(&"enable".to_owned())));
    e.settle();
    assert_eq!(e.state(WHEEL), ENABLED);
    // Nothing waits any more: the watch is emptied.
    assert!(lock(&watch.ids).is_empty());
}

#[test]
fn a_returned_device_still_missing_gets_one_second_try() {
    let e = Env::new();
    e.write(&[(WHEEL, "Wheel", DISABLED)]);
    assert_eq!(e.start(), (true, String::new()));
    e.disabler.enable_pending();
    e.settle();
    let arrival = e.windows.st().on_arrival.clone().expect("callback");
    // Reported back, but Windows still lists it missing at the first try.
    arrival(WHEEL);
    e.clock.step(Duration::from_secs_f64(0.5));
    e.settle();
    assert_eq!(e.state(WHEEL), TO_BE_ENABLED);
    let timers = e.clock.timers();
    assert_eq!(timers, 1, "the second try is waiting");
    e.windows.set(WHEEL, DISABLED);
    e.clock.step(Duration::from_secs_f64(ARRIVAL_SECOND_TRY_S));
    assert!(e.wait_for(|| e.state(WHEEL) == ENABLED));
    e.settle();
    // One second try only: no timer left.
    assert_eq!(e.clock.timers(), 0);
}

#[test]
fn stop_helper_drops_the_arrival_timer_and_the_watch() {
    let e = Env::new();
    e.write(&[(WHEEL, "Wheel", DISABLED)]);
    assert_eq!(e.start(), (true, String::new()));
    e.disabler.enable_pending();
    e.settle();
    let watch = e.windows.st().watch.clone().expect("watched");
    let arrival = e.windows.st().on_arrival.clone().expect("callback");
    arrival(WHEEL);
    e.disabler.stop_helper();
    assert!(watch.closed.load(Ordering::SeqCst));
    assert_eq!(e.clock.timers(), 0);
    // A report after the stop does nothing.
    arrival(WHEEL);
    assert_eq!(e.clock.timers(), 0);
}

#[test]
fn a_disable_job_is_counted_and_held_off_after_it() {
    let e = Env::new();
    assert_eq!(e.start(), (true, String::new()));
    e.windows.set(KB, ENABLED);
    let record = e.disabler.disable(&[("Keyboard".into(), KB.into())]);
    e.settle();
    assert_eq!(record.counts(), (1, 0));
    assert_eq!(e.state(KB), DISABLED);
    // The journal holds a device off: switching until it is back on and the grace ends.
    assert!(e.disabler.switching());
    e.disabler.enable_pending();
    e.settle();
    assert_eq!(record.counts(), (1, 1));
    assert!(e.disabler.switching());
    e.clock.step(Duration::from_secs_f64(
        device_disable::SWITCH_GRACE_S + 0.1,
    ));
    assert!(!e.disabler.switching());
}

#[test]
fn a_panicking_seam_in_a_job_is_logged_and_the_queue_goes_on() {
    let e = Env::new();
    e.windows.set(PAD, ENABLED);
    let (d, _gate) = wrapped(&e, true);
    d.disable(&[("Keyboard".into(), KB.into())]);
    d.disable(&[("Pad".into(), PAD.into())]);
    assert!(d.wait_idle(Duration::from_secs(10)));
    assert!(crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains("Screen Saver Mode: device disable failed")));
    assert_eq!(Journal::load(&e.journal_file).state(PAD), DISABLED);
    d.stop_helper();
}

// Quit while the helper starts (SSM-REAL race; PYBUG-SSM-STOP-WHILE-STARTING) ---------------

/// `on_done`'s answer, once it came.
type Answer = Arc<Mutex<Option<(bool, String)>>>;

/// start_helper, with `on_done`'s answer kept for the test.
fn start_async(e: &Env) -> (Answer, Arc<Event>) {
    let got: Answer = Arc::default();
    let done = Arc::new(Event::new());
    let (g, d) = (got.clone(), done.clone());
    e.disabler.start_helper(Box::new(move |ok, error| {
        *lock(&g) = Some((ok, error.to_owned()));
        d.set();
    }));
    (got, done)
}

#[test]
fn quit_while_the_helper_waits_to_connect_ends_the_wait_and_keeps_no_helper() {
    let e = Env::new();
    e.windows.st().no_connect = true;
    let (got, done) = start_async(&e);
    // The helper was launched and the program waits for it to connect (Windows' prompt).
    assert!(e.wait_for(|| e
        .windows
        .st()
        .listener
        .as_ref()
        .is_some_and(|l| l.waiting.load(Ordering::SeqCst))));
    e.disabler.stop_helper();
    // One wait slice later the start ends: not the connect timeout's answer.
    e.clock.step(Duration::from_secs_f64(0.25));
    assert!(
        done.wait_timeout(Duration::from_secs(10)),
        "the start ended"
    );
    assert_eq!(lock(&got).clone(), Some((false, STOPPED_TEXT.to_owned())));
    assert!(!e.disabler.helper_running());
    let listener = e.windows.st().listener.clone().expect("listener");
    assert!(listener.closed.load(Ordering::SeqCst));
    assert!(!e.key_file.exists(), "the key file is removed");
}

#[test]
fn a_helper_that_connects_after_quit_is_told_to_quit_and_not_kept() {
    let e = Env::new();
    // The connection comes 300 ms after the accept starts: stop_helper is first.
    e.windows.st().accept_delay = Duration::from_millis(300);
    let (got, done) = start_async(&e);
    e.disabler.stop_helper();
    assert!(
        done.wait_timeout(Duration::from_secs(10)),
        "the start ended"
    );
    assert_eq!(lock(&got).clone(), Some((false, STOPPED_TEXT.to_owned())));
    assert!(!e.disabler.helper_running());
    // Never pinged, never kept: the only request is "quit".
    assert_eq!(e.windows.conn.ops(), vec!["quit".to_owned()]);
    assert!(e.windows.conn.closed.load(Ordering::SeqCst));
}
