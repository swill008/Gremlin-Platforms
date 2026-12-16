// SPDX-License-Identifier: GPL-3.0-only

//! The Device Helper's start, its pipe link and the disable / enable job thread of Screen
//! Saver Mode (12 S21-S27, S34, S38). Python `gremlin/device_disable.py`
//! (`DeviceDisabler`, `helper_command`, `_connects_itself`).
//!
//! All the Windows work runs on one program thread, one job at a time, so a re-enable
//! always comes after the disable it undoes. One queued enable covers every pending device
//! (the queued-enable merge); an arrival retry counts for `switching()` only once it asks
//! the helper to switch a device on. The elevation launcher, the pipe listener, the key
//! file, the device status, the device watch and the random key are [`DisablerSeams`]
//! (`os_win` fills it; tests fake it). The decisions per journal state are
//! [`super::device_disable`]; the requests and the pipe prefix are
//! [`crate::device_helper_protocol`]. Time and the arrival timers are the [`Clock`].

use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde_json::Value;
use time::UtcOffset;

use crate::clock::Clock;
use crate::device_helper_protocol::{make_request, PIPE_PREFIX};
use crate::sync::{lock, Event};
use crate::threads::{self, ThreadHandle, TimerHandle};
use crate::wire::{Frame, PipeError, PipeErrorCode};

use super::device_disable::{
    self, journal_time_text, DeviceHelper, JobEnv, Journal, SwitchRecord, SwitchState, DISABLED,
    ENABLED, FOLDER_NAME, JOURNAL_NAME, NOT_PRESENT, TO_BE_ENABLED, UNKNOWN,
};

pub const KEY_NAME: &str = "helper.key";
pub const HELPER_EXE: &str = "Gremlin Device Helper.exe";
pub const HELPER_SCRIPT: &str = "gremlin_device_helper.py";
pub const ERROR_CANCELLED: u32 = 1223;
pub const CONNECT_TIMEOUT_S: f64 = 60.0;
pub const PING_TIMEOUT_S: f64 = 10.0;
/// S23: from a waiting device's return to the retry, and to the one second try.
pub const ARRIVAL_DELAY_S: f64 = 0.5;
pub const ARRIVAL_SECOND_TRY_S: f64 = 2.0;
pub const REFUSED_TEXT: &str = "Administrator rights were refused.";
pub const NO_CONNECTION_TEXT: &str = "The helper did not connect in time.";
pub const HELPER_ENDED_TEXT: &str = "The helper ended before it connected.";
/// `stop_helper` (quit) came while the helper was starting: it is not kept (SSM-REAL; Python
/// kept a helper that connected after its stop, python-bug-log PYBUG-SSM-STOP-WHILE-STARTING).
pub const STOPPED_TEXT: &str = "The helper was stopped before it connected.";
pub use super::device_disable::HELPER_NOT_RUNNING_TEXT;
/// The connection wait's slice (Python `got.wait(0.25)`).
const CONNECT_SLICE_S: f64 = 0.25;
/// After the helper ended: the last look for a connection (Python `got.wait(0.5)`).
const ENDED_GRACE_S: f64 = 0.5;
/// The job thread ends after this long with no job (Python `_jobs.get(timeout=1.0)`).
const WORKER_IDLE_S: f64 = 1.0;
/// stop_helper's wait for running jobs.
const STOP_IDLE_S: f64 = 5.0;

/// `<data folder>/screen saver mode/devices.json`.
pub fn journal_path(data_folder: &Path) -> PathBuf {
    data_folder.join(FOLDER_NAME).join(JOURNAL_NAME)
}

/// `<data folder>/screen saver mode/helper.key`.
pub fn key_path(data_folder: &Path) -> PathBuf {
    data_folder.join(FOLDER_NAME).join(KEY_NAME)
}

/// How the helper is started: the exe next to the program (Python frozen), or a Python
/// running the helper script (Python from source).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperProgram {
    /// The folder of the program's exe.
    Exe(PathBuf),
    /// The Python interpreter and the helper script.
    Script { python: PathBuf, script: PathBuf },
}

/// (file, parameters) of the helper (Python `helper_command`); `pipe` is the pipe's name
/// after [`PIPE_PREFIX`], `parent` the program's process id.
pub fn helper_command(
    program: &HelperProgram,
    pipe: &str,
    journal: &Path,
    key: &Path,
    parent: u32,
) -> (String, String) {
    let args = format!(
        "--pipe \"{pipe}\" --journal \"{}\" --key \"{}\" --parent {parent}",
        journal.display(),
        key.display()
    );
    match program {
        HelperProgram::Exe(dir) => (dir.join(HELPER_EXE).display().to_string(), args),
        HelperProgram::Script { python, script } => (
            python.display().to_string(),
            format!("\"{}\" {args}", script.display()),
        ),
    }
}

fn normcase(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
}

/// The launched file is the process that connects (Python `_connects_itself`): the helper
/// exe, or a Python that is not a virtual environment's python.exe (that one only starts
/// the real interpreter as a child, with another process id).
pub fn connects_itself(file: &str, frozen: bool, executable: &str, base_executable: &str) -> bool {
    if frozen {
        return true;
    }
    if normcase(file) != normcase(executable) {
        return true;
    }
    normcase(file) == normcase(base_executable)
}

/// What the disabler needs of a `pipe::Connection`.
pub trait HelperConnection: Send + Sync {
    fn send(&self, request: &Frame) -> Result<(), PipeError>;
    fn recv(&self, timeout: Duration) -> Result<Frame, PipeError>;
    fn close(&self);
}

/// What the disabler needs of a `pipe::Listener`. `Ok(None)`: stopped or timed out.
pub trait HelperListener: Send + Sync {
    fn accept(
        &self,
        stop: &AtomicBool,
        timeout: Duration,
        expect_pid: Option<u32>,
    ) -> Result<Option<Arc<dyn HelperConnection>>, PipeError>;
    fn close(&self);
}

/// The launched helper. `pid`: its process id when it is the process that connects.
pub trait HelperProcess: Send + Sync {
    fn pid(&self) -> Option<u32>;
    fn running(&self) -> bool;
    fn close(&self);
}

/// The watch on devices not plugged in (Python `DeviceWatch`): `set_ids` returns the ids
/// newly watched.
pub trait DeviceWatch: Send + Sync {
    fn set_ids(&self, ids: &[String]) -> Vec<String>;
    fn close(&self);
}

/// Why the helper did not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchError {
    /// The administrator confirmation was declined (Windows error 1223).
    Refused,
    Failed(String),
}

/// Called (on a Windows thread) with the id of a watched device that is back.
pub type ArrivalFn = Arc<dyn Fn(&str) + Send + Sync>;
/// `start_helper`'s answer: (ok, error text), from the start thread.
pub type DoneFn = Box<dyn FnOnce(bool, &str) + Send>;
/// The accept thread's answer: the connection, or the last error's text.
type Accepted = Arc<Mutex<(Option<Arc<dyn HelperConnection>>, String)>>;
/// A Screen Saver Mode trace line (12 S16).
pub type TraceFn = Arc<dyn Fn(&str) + Send + Sync>;

/// Every Windows call the disabler makes.
pub trait DisablerSeams: Send + Sync {
    /// (file, parameters) of the helper ([`helper_command`]).
    fn helper_command(&self, pipe: &str, journal: &Path, key: &Path) -> (String, String);
    /// ShellExecuteExW "runas", hidden; does not wait.
    fn launch(&self, file: &str, parameters: &str) -> Result<Arc<dyn HelperProcess>, LaunchError>;
    /// The helper pipe (gremlin-pipe, link "helper", elevated administrators allowed).
    fn listen(&self, address: &str, authkey: &[u8]) -> Result<Arc<dyn HelperListener>, String>;
    /// The key's bytes in a new file only the current user can open.
    fn write_key(&self, path: &Path, key: &[u8]) -> Result<(), String>;
    /// "enabled" | "disabled" | "not present" from Windows; Err when unreadable.
    fn status(&self, device_id: &str) -> Result<String, String>;
    fn watch(&self, on_arrival: ArrivalFn) -> Result<Arc<dyn DeviceWatch>, String>;
    /// `n` random bytes (Python `secrets`).
    fn random_bytes(&self, n: usize) -> Vec<u8>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JobName {
    Disable,
    Enable,
    Watch,
}

impl JobName {
    fn text(self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Enable => "enable",
            Self::Watch => "watch",
        }
    }
}

enum JobRun {
    Disable(Vec<(String, String)>, Arc<SwitchRecord>),
    Enable,
    Watch,
}

struct Job {
    name: JobName,
    run: JobRun,
    /// Counts for switching() (D-12-SWITCH-OFF-NO-RELOAD).
    counted: AtomicBool,
}

#[derive(Default)]
struct State {
    conn: Option<Arc<dyn HelperConnection>>,
    listener: Option<Arc<dyn HelperListener>>,
    process: Option<Arc<dyn HelperProcess>>,
    starting: bool,
    wanted: bool,
    error: String,
    callbacks: Vec<DoneFn>,
    jobs: VecDeque<Arc<Job>>,
    queued_enable: Option<Arc<Job>>,
    running: Option<Arc<Job>>,
    /// The latest started disable job's record; the worker's jobs alone use it.
    record: Option<Arc<SwitchRecord>>,
    worker: Option<ThreadHandle>,
    /// Jobs queued or running (wait_idle).
    busy: usize,
    arrival_timer: Option<TimerHandle>,
    arrival_first: bool,
    /// stop_helper() raises it: an older timer does nothing.
    arrival_gen: u64,
    /// Ids whose return was reported; moved to `check_ids` when the first try is queued.
    arrived: HashSet<String>,
    check_ids: HashSet<String>,
}

struct Shared {
    journal_file: PathBuf,
    key_file: PathBuf,
    seams: Arc<dyn DisablerSeams>,
    clock: Arc<dyn Clock>,
    connect_timeout: Duration,
    trace: TraceFn,
    me: Weak<Shared>,
    state: Mutex<State>,
    /// Guards the watch; never taken while `state` is held.
    watch: Mutex<Option<Arc<dyn DeviceWatch>>>,
    switch: SwitchState,
    idle: Arc<Event>,
    jobs_ready: Event,
}

/// The helper's connection and the disable / enable flows (Python `DeviceDisabler`).
#[derive(Clone)]
pub struct DeviceDisabler {
    shared: Arc<Shared>,
}

impl DeviceDisabler {
    pub fn new(
        journal_file: PathBuf,
        key_file: PathBuf,
        seams: Arc<dyn DisablerSeams>,
        clock: Arc<dyn Clock>,
        connect_timeout_s: f64,
        trace: TraceFn,
    ) -> Self {
        let idle = Arc::new(Event::new());
        idle.set();
        let switch = SwitchState::new(clock.clone());
        let shared = Arc::new_cyclic(|me| Shared {
            journal_file,
            key_file,
            seams,
            clock,
            connect_timeout: Duration::from_secs_f64(connect_timeout_s),
            trace,
            me: me.clone(),
            state: Mutex::new(State::default()),
            watch: Mutex::new(None),
            switch,
            idle,
            jobs_ready: Event::new(),
        });
        Self { shared }
    }

    pub fn journal(&self) -> Journal {
        self.shared.journal()
    }

    pub fn helper_running(&self) -> bool {
        self.shared.helper_running()
    }

    /// "" when fine; the S26 text when the helper should run but isn't.
    pub fn status_text(&self) -> String {
        let st = lock(&self.shared.state);
        if !st.wanted || st.conn.is_some() || st.starting {
            return String::new();
        }
        if st.error.is_empty() {
            HELPER_NOT_RUNNING_TEXT.to_owned()
        } else {
            format!("{HELPER_NOT_RUNNING_TEXT}. {}", st.error)
        }
    }

    /// Starts the helper elevated and waits (on a program thread, up to the connect
    /// timeout, while the user answers Windows' confirmation) for it to connect; `on_done`
    /// is called from that thread.
    pub fn start_helper(&self, on_done: DoneFn) {
        self.shared.start_helper(on_done);
    }

    /// Lets running jobs end (bounded), sends "quit" and closes; no device is watched.
    pub fn stop_helper(&self) {
        let sh = &self.shared;
        let (conn, timer) = {
            let mut st = lock(&sh.state);
            st.wanted = false;
            st.arrival_gen += 1;
            st.arrived.clear();
            st.check_ids.clear();
            (st.conn.clone(), st.arrival_timer.take())
        };
        if let Some(timer) = timer {
            timer.cancel();
        }
        sh.close_watch();
        self.wait_idle(Duration::from_secs_f64(STOP_IDLE_S));
        if let Some(conn) = conn {
            if let Some(quit) = make_request("quit", &[]) {
                let _ = conn.send(&quit);
            }
            (sh.trace)("Device helper: quit sent");
        }
        sh.drop_link();
    }

    /// D-12-SWITCH-OFF-NO-RELOAD: devices are being switched off, are held off, or are
    /// being switched back on (or were, under `SWITCH_GRACE_S` ago). Never blocks.
    pub fn switching(&self) -> bool {
        self.shared.switch.switching()
    }

    /// Waits (bounded) until no disable / enable job is queued or running.
    pub fn wait_idle(&self, timeout: Duration) -> bool {
        self.shared.wait_idle(timeout)
    }

    /// Disables (name, id) devices, async; only while the helper runs. The record counts
    /// them off, and back as enable jobs bring them back.
    pub fn disable(&self, devices: &[(String, String)]) -> Arc<SwitchRecord> {
        let idle = self.shared.idle.clone();
        let record = Arc::new(SwitchRecord::new(
            devices.len(),
            Box::new(move || !idle.is_set()),
        ));
        self.shared.enqueue(
            JobName::Disable,
            JobRun::Disable(devices.to_vec(), record.clone()),
            true,
        );
        record
    }

    /// Enables, async, every journal device not "enabled"; never any other device.
    pub fn enable_pending(&self) {
        self.shared.enqueue(JobName::Enable, JobRun::Enable, true);
    }

    /// S24: when the journal lists a device not "enabled", starts the helper, then enables
    /// and checks those devices. Async.
    pub fn recover_at_start(&self) {
        let pending = self.journal().not_enabled();
        if pending.is_empty() {
            return;
        }
        log::info!(
            target: "system",
            "Screen Saver Mode: {} device(s) left disabled, recovering",
            pending.len()
        );
        (self.shared.trace)(&format!(
            "Recovery at start: {} device(s) not enabled",
            pending.len()
        ));
        let me = self.clone();
        self.start_helper(Box::new(move |ok, _error| {
            if ok {
                me.enable_pending();
            }
        }));
    }

    /// A device was plugged in: retry the ones still "to be enabled". Pauses Device change
    /// behavior only if it switches one on.
    pub fn on_device_arrival(&self) {
        if self.journal().waits() {
            self.shared.retry();
        }
    }
}

impl Shared {
    fn journal(&self) -> Journal {
        Journal::load(&self.journal_file)
    }

    fn helper_running(&self) -> bool {
        lock(&self.state).conn.is_some()
    }

    fn wait_idle(&self, timeout: Duration) -> bool {
        // Real time, as Python's `_idle.wait`: a bound on the job thread, not program timing.
        self.idle.wait_timeout(timeout)
    }

    fn start_helper(&self, on_done: DoneFn) {
        let on_done = {
            let mut st = lock(&self.state);
            st.wanted = true;
            if st.conn.is_some() {
                Some(on_done)
            } else {
                st.callbacks.push(on_done);
                if st.starting {
                    return;
                }
                st.starting = true;
                st.error.clear();
                None
            }
        };
        match on_done {
            Some(on_done) => call(on_done, true, ""),
            None => self.spawn_start(),
        }
    }

    fn spawn_start(&self) {
        let Some(me) = self.me.upgrade() else { return };
        if let Err(e) = threads::start("Device helper start", move || me.start(), None) {
            let mut st = lock(&self.state);
            st.starting = false;
            st.error = format!("The helper could not start ({e}).");
            let callbacks = std::mem::take(&mut st.callbacks);
            let error = st.error.clone();
            drop(st);
            for callback in callbacks {
                call(callback, false, &error);
            }
        }
    }

    fn start(&self) {
        let (ok, error) = match catch_unwind(AssertUnwindSafe(|| self.connect())) {
            Ok(answer) => answer,
            Err(payload) => {
                let text = crate::log::panic_text(payload.as_ref());
                log::error!(
                    target: "system",
                    "Screen Saver Mode: device helper start failed\n{text}"
                );
                (false, format!("The helper could not start ({text})."))
            }
        };
        let callbacks = {
            let mut st = lock(&self.state);
            st.starting = false;
            st.error = if ok { String::new() } else { error.clone() };
            std::mem::take(&mut st.callbacks)
        };
        if ok {
            // Devices still waiting are watched (again): after every job.
            if self.waits() {
                self.enqueue(JobName::Watch, JobRun::Watch, false);
            }
            log::info!(target: "system", "Screen Saver Mode: device helper running");
            (self.trace)("Device helper: running");
        } else {
            log::warn!(
                target: "system",
                "Screen Saver Mode: device helper not running: {error}"
            );
            (self.trace)(&format!("Device helper: not running, {error}"));
        }
        for callback in callbacks {
            call(callback, ok, &error);
        }
    }

    fn connect(&self) -> (bool, String) {
        let name = hex::encode(self.seams.random_bytes(16));
        let address = format!("{PIPE_PREFIX}{name}");
        let authkey = self.seams.random_bytes(32);
        let key = self.key_file.clone();
        // The pipe exists before the helper starts, so it can connect at once.
        let listener = match self.seams.listen(&address, &authkey) {
            Ok(listener) => listener,
            Err(e) => return (false, format!("The helper could not start ({e}).")),
        };
        if let Err(e) = self.write_key(&key, &authkey) {
            give_up(&*listener, &key, None);
            return (false, format!("The helper could not start ({e})."));
        }
        let (file, parameters) = self.seams.helper_command(&name, &self.journal_file, &key);
        (self.trace)(&format!("Device helper: starting {file} {parameters}"));
        let process = match self.seams.launch(&file, &parameters) {
            Ok(process) => process,
            Err(LaunchError::Refused) => {
                give_up(&*listener, &key, None);
                return (false, REFUSED_TEXT.to_owned());
            }
            Err(LaunchError::Failed(e)) => {
                give_up(&*listener, &key, None);
                return (false, format!("The helper could not start ({e})."));
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        let got = Arc::new(Event::new());
        let accepted: Accepted = Arc::default();
        let timeout = self.connect_timeout;
        let expect_pid = process.pid();
        {
            let (stop, got, accepted, waiting) = (
                stop.clone(),
                got.clone(),
                accepted.clone(),
                listener.clone(),
            );
            let stop_flag = stop.clone();
            // Only the launched helper is accepted; another process that opens the pipe
            // first (wrong process or wrong key) is turned away and the wait goes on.
            let accept = move || {
                while !stop.load(Ordering::SeqCst) {
                    match waiting.accept(&stop, timeout, expect_pid) {
                        Err(e) => {
                            let again = matches!(
                                e.code,
                                PipeErrorCode::WrongProcess | PipeErrorCode::AuthFailed
                            );
                            lock(&accepted).1 = e.to_string();
                            if again {
                                log::warn!(
                                    target: "system",
                                    "Screen Saver Mode: device helper pipe: {e}"
                                );
                                continue;
                            }
                            break;
                        }
                        Ok(conn) => {
                            lock(&accepted).0 = conn;
                            break;
                        }
                    }
                }
                got.set();
            };
            let stop_fn: threads::StopFn =
                Box::new(move || stop_flag.store(true, Ordering::SeqCst));
            if let Err(e) = threads::start("Device helper accept", accept, Some(stop_fn)) {
                give_up(&*listener, &key, Some(&*process));
                return (false, format!("The helper could not start ({e})."));
            }
        }
        let deadline = self.clock.monotonic() + timeout;
        while !self
            .clock
            .wait_timeout(&got, Duration::from_secs_f64(CONNECT_SLICE_S))
        {
            // Quit (stop_helper) while waiting: no 60 s wait at quit, no helper kept.
            if !lock(&self.state).wanted {
                stop.store(true, Ordering::SeqCst);
                give_up(&*listener, &key, Some(&*process));
                return (false, STOPPED_TEXT.to_owned());
            }
            if !process.running() {
                // It may have connected just before ending.
                self.clock
                    .wait_timeout(&got, Duration::from_secs_f64(ENDED_GRACE_S));
                if !got.is_set() {
                    stop.store(true, Ordering::SeqCst);
                    give_up(&*listener, &key, Some(&*process));
                    return (false, HELPER_ENDED_TEXT.to_owned());
                }
                break;
            }
            if self.clock.monotonic() >= deadline {
                stop.store(true, Ordering::SeqCst);
                give_up(&*listener, &key, Some(&*process));
                return (false, NO_CONNECTION_TEXT.to_owned());
            }
        }
        let (conn, error) = {
            let mut a = lock(&accepted);
            (a.0.take(), std::mem::take(&mut a.1))
        };
        let Some(conn) = conn else {
            stop.store(true, Ordering::SeqCst);
            give_up(&*listener, &key, Some(&*process));
            let error = if error.is_empty() {
                "None".into()
            } else {
                error
            };
            return (false, format!("The helper did not connect ({error})."));
        };
        {
            let mut st = lock(&self.state);
            if !st.wanted {
                // stop_helper came first and saw no connection: this one is told to quit
                // here, under the same lock, so it never outlives the stop.
                drop(st);
                if let Some(quit) = make_request("quit", &[]) {
                    let _ = conn.send(&quit);
                }
                conn.close();
                give_up(&*listener, &key, Some(&*process));
                (self.trace)("Device helper: quit sent");
                return (false, STOPPED_TEXT.to_owned());
            }
            st.conn = Some(conn);
            st.listener = Some(listener);
            st.process = Some(process);
        }
        let answer = self.ask_frame("ping", &[], Duration::from_secs_f64(PING_TIMEOUT_S));
        let ok = answer
            .as_ref()
            .and_then(|a| a.get("ok"))
            .is_some_and(truthy);
        if !ok {
            self.drop_link();
            return (false, "The helper did not answer.".into());
        }
        (true, String::new())
    }

    /// Python `_write_key`: a fresh file (an old one is removed) only the user can open.
    fn write_key(&self, path: &Path, key: &[u8]) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        self.seams.write_key(path, key)
    }

    /// Forgets the connection (closed or broken).
    fn drop_link(&self) {
        let (conn, listener, process) = {
            let mut st = lock(&self.state);
            (st.conn.take(), st.listener.take(), st.process.take())
        };
        if let Some(c) = conn {
            c.close();
        }
        if let Some(l) = listener {
            l.close();
        }
        if let Some(p) = process {
            p.close();
        }
    }

    /// One request and its answer, bounded; None when the helper is gone (the connection
    /// is dropped then).
    fn ask_frame(&self, op: &str, ids: &[String], timeout: Duration) -> Option<Frame> {
        let conn = lock(&self.state).conn.clone()?;
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let request = make_request(op, &ids)?;
        let answer = conn.send(&request).and_then(|()| conn.recv(timeout));
        match answer {
            Ok(frame) => Some(frame),
            Err(e) => {
                log::warn!(
                    target: "system",
                    "Screen Saver Mode: device helper gone ({op}): {e}"
                );
                (self.trace)(&format!("Device helper: no answer to {op}, {e}"));
                self.drop_link();
                None
            }
        }
    }

    // Jobs: one program thread, one job at a time ----------------------------------

    /// `counted`: switching() is true from now until the job ends; otherwise only once the
    /// job asks the helper to switch a device on.
    fn enqueue(&self, name: JobName, run: JobRun, counted: bool) {
        let mut st = lock(&self.state);
        if name == JobName::Enable {
            if let Some(queued) = &st.queued_enable {
                // One queued enable covers every pending device.
                if counted && !queued.counted.swap(true, Ordering::SeqCst) {
                    self.switch.job_counted();
                }
                return;
            }
        }
        if name == JobName::Disable {
            // An enable asked after this disable must run after it.
            st.queued_enable = None;
        }
        let job = Arc::new(Job {
            name,
            run,
            counted: AtomicBool::new(counted),
        });
        if name == JobName::Enable {
            st.queued_enable = Some(job.clone());
        }
        if counted {
            self.switch.job_counted();
        }
        st.busy += 1;
        self.idle.clear();
        st.jobs.push_back(job);
        self.jobs_ready.set();
        if !st.worker.as_ref().is_some_and(ThreadHandle::is_alive) {
            let Some(me) = self.me.upgrade() else { return };
            match threads::start("Device disabler", move || me.work(), None) {
                Ok(handle) => st.worker = Some(handle),
                Err(e) => log::error!(
                    target: "system",
                    "Screen Saver Mode: device job thread not started: {e}"
                ),
            }
        }
    }

    fn work(&self) {
        loop {
            let job = {
                let mut st = lock(&self.state);
                let job = st.jobs.pop_front();
                if job.is_none() {
                    self.jobs_ready.clear();
                }
                job
            };
            let Some(job) = job else {
                // Real time, as Python's `_jobs.get(timeout=1.0)`.
                self.jobs_ready
                    .wait_timeout(Duration::from_secs_f64(WORKER_IDLE_S));
                let mut st = lock(&self.state);
                if st.jobs.is_empty() {
                    st.worker = None;
                    return;
                }
                continue;
            };
            let tried = {
                let mut st = lock(&self.state);
                if st
                    .queued_enable
                    .as_ref()
                    .is_some_and(|q| Arc::ptr_eq(q, &job))
                {
                    st.queued_enable = None;
                }
                st.running = Some(job.clone());
                if job.name == JobName::Enable {
                    std::mem::take(&mut st.check_ids)
                } else {
                    HashSet::new()
                }
            };
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.run_job(&job))) {
                log::error!(
                    target: "system",
                    "Screen Saver Mode: device {} failed\n{}",
                    job.name.text(),
                    crate::log::panic_text(payload.as_ref())
                );
            }
            self.update_watch(&tried);
            let held = self.journal().holds_off();
            let mut st = lock(&self.state);
            st.running = None;
            self.switch
                .job_ended(job.counted.load(Ordering::SeqCst), held);
            st.busy = st.busy.saturating_sub(1);
            if st.busy == 0 {
                self.idle.set();
            }
        }
    }

    fn run_job(&self, job: &Job) {
        crate::trace_response::timed("dev.ssm_switch", || self.run_job_steps(job));
    }

    fn run_job_steps(&self, job: &Job) {
        let status = |id: &str| self.read(id);
        let now_text = || {
            let offset = UtcOffset::current_local_offset().unwrap_or(UtcOffset::UTC);
            journal_time_text(self.clock.now(), offset)
        };
        let trace = |text: &str| (self.trace)(text);
        let env = JobEnv {
            helper: self,
            status: &status,
            now_text: &now_text,
            clock: &*self.clock,
            trace: &trace,
        };
        match &job.run {
            JobRun::Disable(devices, record) => {
                // Not before the job starts: an enable queued earlier counts for the
                // older record.
                lock(&self.state).record = Some(record.clone());
                let mut journal = self.journal();
                device_disable::disable_devices(&mut journal, devices, &env, record);
            }
            JobRun::Enable => {
                let record = lock(&self.state).record.clone();
                let mut journal = self.journal();
                device_disable::enable_pending(&mut journal, &env, record.as_deref());
            }
            JobRun::Watch => {}
        }
    }

    /// The running job switches a device after all: it counts from now.
    fn count_switch(&self) {
        let st = lock(&self.state);
        if let Some(job) = &st.running {
            if !job.counted.swap(true, Ordering::SeqCst) {
                self.switch.job_counted();
            }
        }
    }

    fn waits(&self) -> bool {
        self.journal().waits()
    }

    fn retry(&self) {
        self.enqueue(JobName::Enable, JobRun::Enable, false);
    }

    fn read(&self, device_id: &str) -> String {
        match self.seams.status(device_id) {
            Ok(status) => status,
            Err(e) => {
                log::warn!(
                    target: "system",
                    "Screen Saver Mode: status of {device_id} unreadable: {e}"
                );
                UNKNOWN.to_owned()
            }
        }
    }

    // The watch on devices not plugged in (S23) -----------------------------------

    /// After each job: watches exactly the devices "to be enabled" that are not present,
    /// while the helper runs. Queues a retry for one that came back before its watch took
    /// effect; gives the returned ids the job tried and still found missing one second try.
    fn update_watch(&self, tried: &HashSet<String>) {
        let journal = if self.helper_running() {
            self.journal()
        } else {
            Journal::in_memory()
        };
        let mut missing: Vec<String> = Vec::new();
        let mut back = false;
        for (id, entry) in journal.entries() {
            if entry.state != TO_BE_ENABLED {
                continue;
            }
            let status = self.read(id);
            if status == NOT_PRESENT {
                missing.push(id.clone());
            } else if status == ENABLED || status == DISABLED {
                // The job found it missing: back since then.
                back = back || entry.result.ends_with(NOT_PRESENT);
            }
        }
        let fresh = match self.set_watched(&missing) {
            Ok(fresh) => fresh,
            Err(e) => {
                log::warn!(target: "system", "Screen Saver Mode: devices not watched: {e}");
                (self.trace)(&format!("Devices not watched: {e}"));
                return;
            }
        };
        for id in &fresh {
            back = back || matches!(self.read(id).as_str(), ENABLED | DISABLED);
        }
        if back {
            if lock(&self.state).wanted {
                self.retry();
            }
        } else if missing.iter().any(|i| tried.contains(&i.to_uppercase())) {
            self.schedule(ARRIVAL_SECOND_TRY_S, false);
        }
    }

    fn set_watched(&self, ids: &[String]) -> Result<Vec<String>, String> {
        let mut watch = lock(&self.watch);
        if watch.is_none() {
            // stop_helper() clears `wanted` before it closes the watch.
            if ids.is_empty() || !lock(&self.state).wanted {
                return Ok(Vec::new());
            }
            let me = self.me.clone();
            let on_arrival: ArrivalFn = Arc::new(move |id: &str| {
                if let Some(me) = me.upgrade() {
                    me.on_arrival(id);
                }
            });
            *watch = Some(self.seams.watch(on_arrival)?);
        }
        Ok(watch.as_ref().map(|w| w.set_ids(ids)).unwrap_or_default())
    }

    fn close_watch(&self) {
        let watch = lock(&self.watch).take();
        if let Some(watch) = watch {
            watch.close();
        }
    }

    /// A watched device is back (a Windows thread): retries soon.
    fn on_arrival(&self, device_id: &str) {
        {
            let mut st = lock(&self.state);
            if !st.wanted {
                return;
            }
            st.arrived.insert(device_id.to_uppercase());
        }
        (self.trace)(&format!(
            "Device {device_id}: plugged in again, switching it on"
        ));
        self.schedule(ARRIVAL_DELAY_S, true);
    }

    /// One timer at a time; a first try replaces a waiting second try.
    fn schedule(&self, seconds: f64, first: bool) {
        let mut st = lock(&self.state);
        if !st.wanted {
            return;
        }
        if let Some(timer) = &st.arrival_timer {
            if !first || st.arrival_first {
                return;
            }
            timer.cancel();
        }
        st.arrival_first = first;
        st.arrival_gen += 1;
        let gen = st.arrival_gen;
        let me = self.me.clone();
        st.arrival_timer = Some(self.clock.call_after(
            "Device arrival",
            Duration::from_secs_f64(seconds),
            Box::new(move || {
                if let Some(me) = me.upgrade() {
                    me.arrival_due(gen, first);
                }
            }),
        ));
    }

    fn arrival_due(&self, gen: u64, first: bool) {
        {
            let mut st = lock(&self.state);
            if gen != st.arrival_gen || !st.wanted {
                return;
            }
            st.arrival_timer = None;
            if first {
                let arrived = std::mem::take(&mut st.arrived);
                st.check_ids.extend(arrived);
            }
        }
        self.retry();
    }
}

impl DeviceHelper for Shared {
    fn running(&self) -> bool {
        self.helper_running()
    }

    fn ask(&self, op: &str, ids: &[String], timeout: Duration) -> Option<HashMap<String, String>> {
        if op == "enable" {
            // Python `_enable` counts the job just before it asks (an arrival retry counts
            // only now); an undo inside a disable job is counted already.
            self.count_switch();
        }
        let answer = self.ask_frame(op, ids, timeout)?;
        Some(results(&answer))
    }
}

/// Python `_results`: the answer's `results` as text, {} when missing.
fn results(answer: &Frame) -> HashMap<String, String> {
    match answer.get("results") {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(k, v)| {
                let text = match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                (k.clone(), text)
            })
            .collect(),
        _ => HashMap::new(),
    }
}

fn truthy(value: &Value) -> bool {
    match value {
        Value::Bool(b) => *b,
        Value::Null => false,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn give_up(listener: &dyn HelperListener, key: &Path, process: Option<&dyn HelperProcess>) {
    listener.close();
    if let Some(process) = process {
        process.close();
    }
    let _ = std::fs::remove_file(key);
}

fn call(callback: DoneFn, ok: bool, error: &str) {
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| callback(ok, error))) {
        log::error!(
            target: "system",
            "Screen Saver Mode: device helper callback failed\n{}",
            crate::log::panic_text(payload.as_ref())
        );
    }
}

#[cfg(test)]
mod tests;
