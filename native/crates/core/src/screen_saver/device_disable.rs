// SPDX-License-Identifier: GPL-3.0-only

//! The device-disable decisions of Screen Saver Mode (12 S21-S24, S34, S38): the journal,
//! the helper's request check, the time away's switch record and the disable / enable flows
//! per journal state. Python `gremlin/device_disable.py` (the decision parts) and
//! `gremlin/device_helper_protocol.py`. The helper's link and Windows' device status are
//! traits ([`DeviceHelper`], [`JobEnv::status`]); the job thread, the helper's start and
//! the device watch are not here (they stay with the program's wiring).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};
use time::{OffsetDateTime, UtcOffset};

use crate::clock::Clock;
use crate::sync::{lock, Event};

use super::PowerOffWait;

pub const TO_BE_DISABLED: &str = "to be disabled";
pub const DISABLED: &str = "disabled";
pub const DISABLE_FAILED: &str = "disable failed";
pub const TO_BE_ENABLED: &str = "to be enabled";
pub const ENABLED: &str = "enabled";
pub const ENABLE_FAILED: &str = "enable failed";
/// The six journal states (`device_helper_protocol.STATES`), owned by core's protocol module.
pub use crate::device_helper_protocol::STATES;
/// `device_status` answers besides enabled / disabled.
pub const NOT_PRESENT: &str = "not present";
pub const UNKNOWN: &str = "unknown";

pub const FOLDER_NAME: &str = "screen saver mode";
pub const JOURNAL_NAME: &str = "devices.json";
pub const PER_DEVICE_TIMEOUT_S: f64 = 30.0;
pub const ANSWER_SLACK_S: f64 = 10.0;
/// D-12-SWITCH-OFF-NO-RELOAD: switching() stays true this long after the last counted job.
pub const SWITCH_GRACE_S: f64 = 10.0;
pub const RESTART_EXIT: &str = "pnputil exit 3010";
pub const PENDING_REBOOT: &str = "pending system reboot";
pub const RESTART_UNDONE: &str = "Windows wanted a restart, undone";
pub const HELPER_NOT_RUNNING_TEXT: &str = "Devices can't be disabled: the helper isn't running";
pub use crate::device_helper_protocol::{valid_device_id, valid_enable_id, MAX_ID_LENGTH, OPS};
const SWAP_TRIES: usize = 40;
const SWAP_RETRY_S: f64 = 0.025;

/// (ids allowed, {id: "refused: <why>"}) for a request: the journal as the protocol's
/// check sees it (`device_helper_protocol.check_request`, the one owner of the rules).
pub fn check_request(
    op: &str,
    ids: &[String],
    journal: &Journal,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut entries = Map::new();
    for (id, e) in journal.entries() {
        let mut fields = Map::new();
        fields.insert("state".into(), Value::String(e.state.clone()));
        entries.insert(id.clone(), Value::Object(fields));
    }
    let mut req = Map::new();
    req.insert("op".into(), Value::String(op.into()));
    req.insert(
        "ids".into(),
        Value::Array(ids.iter().map(|i| Value::String(i.clone())).collect()),
    );
    let checked = crate::device_helper_protocol::check_request(&req, &entries);
    (checked.allowed, checked.refused)
}

/// One journal entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalEntry {
    pub name: String,
    pub state: String,
    pub time: String,
    pub result: String,
}

/// `devices.json`: `{id: {"name", "state", "time", "result"}}` in insertion order, saved
/// whole and atomically (a temporary file, then swapped in). No path: memory only.
#[derive(Clone, Debug, Default)]
pub struct Journal {
    pub path: Option<PathBuf>,
    entries: Vec<(String, JournalEntry)>,
}

/// Python's `datetime.now().isoformat(timespec="seconds")` at `offset`.
pub fn journal_time_text(now: SystemTime, offset: UtcOffset) -> String {
    let t = OffsetDateTime::from(now).to_offset(offset);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

impl Journal {
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Reads the file; missing = empty; unreadable = kept as `<path>.bad`, empty.
    pub fn load(path: &Path) -> Self {
        let mut journal = Self {
            path: Some(path.to_owned()),
            entries: Vec::new(),
        };
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return journal,
            Err(error) => {
                journal.keep_bad(&error.to_string());
                return journal;
            }
        };
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => {
                for (id, value) in map {
                    if let Value::Object(fields) = value {
                        let field = |f: &str| match fields.get(f) {
                            Some(Value::String(s)) => s.clone(),
                            Some(Value::Null) | None => String::new(),
                            Some(other) => other.to_string(),
                        };
                        journal.entries.push((
                            id,
                            JournalEntry {
                                name: field("name"),
                                state: field("state"),
                                time: field("time"),
                                result: field("result"),
                            },
                        ));
                    }
                }
            }
            Ok(_) => {}
            Err(error) => journal.keep_bad(&error.to_string()),
        }
        journal
    }

    fn keep_bad(&self, error: &str) {
        let Some(path) = &self.path else { return };
        let mut bad = path.clone().into_os_string();
        bad.push(".bad");
        log::warn!(
            target: "system",
            "Screen Saver Mode: device journal unreadable ({error}), kept as {}",
            PathBuf::from(&bad).display()
        );
        let _ = std::fs::rename(path, &bad);
    }

    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        for (id, e) in &self.entries {
            let mut fields = Map::new();
            fields.insert("name".into(), Value::String(e.name.clone()));
            fields.insert("state".into(), Value::String(e.state.clone()));
            fields.insert("time".into(), Value::String(e.time.clone()));
            fields.insert("result".into(), Value::String(e.result.clone()));
            map.insert(id.clone(), Value::Object(fields));
        }
        Value::Object(map)
    }

    /// Writes the file atomically; the swap is retried (bounded) while another process
    /// has the journal open. Memory-only journals do nothing.
    pub fn save(&self, clock: &dyn Clock) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut temp = path.clone().into_os_string();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(std::io::Error::other)?;
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&temp)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
        }
        let gone = Event::new();
        for _ in 0..SWAP_TRIES - 1 {
            match std::fs::rename(&temp, path) {
                Ok(()) => return Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    clock.wait_timeout(&gone, Duration::from_secs_f64(SWAP_RETRY_S));
                }
                Err(e) => return Err(e),
            }
        }
        std::fs::rename(&temp, path)
    }

    pub fn entry(&self, id: &str) -> Option<&JournalEntry> {
        self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e)
    }

    pub fn entries(&self) -> &[(String, JournalEntry)] {
        &self.entries
    }

    pub fn state(&self, id: &str) -> &str {
        self.entry(id).map(|e| e.state.as_str()).unwrap_or("")
    }

    /// Sets an entry; the name is kept when `name` is empty. `state` must be a journal state.
    pub fn set(&mut self, id: &str, name: &str, state: &str, result: &str, time: &str) {
        debug_assert!(STATES.contains(&state), "not a journal state: {state}");
        let entry = JournalEntry {
            name: if name.is_empty() {
                self.entry(id).map(|e| e.name.clone()).unwrap_or_default()
            } else {
                name.to_owned()
            },
            state: state.to_owned(),
            time: time.to_owned(),
            result: result.to_owned(),
        };
        match self.entries.iter_mut().find(|(k, _)| k == id) {
            Some((_, e)) => *e = entry,
            None => self.entries.push((id.to_owned(), entry)),
        }
    }

    pub fn not_enabled(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, e)| e.state != ENABLED)
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Any device "to be enabled" (an arrival should retry: `_waits`).
    pub fn waits(&self) -> bool {
        self.entries.iter().any(|(_, e)| e.state == TO_BE_ENABLED)
    }

    /// Only devices kept off ("disabled" or "to be disabled") pause Device change behavior.
    pub fn holds_off(&self) -> bool {
        self.entries
            .iter()
            .any(|(_, e)| e.state == DISABLED || e.state == TO_BE_DISABLED)
    }
}

/// One time away's switching (S38): the devices Windows confirmed off, and those back on.
pub struct SwitchRecord {
    asked: usize,
    busy: Box<dyn Fn() -> bool + Send + Sync>,
    sets: Mutex<(HashSet<String>, HashSet<String>)>,
}

impl SwitchRecord {
    pub fn new(asked: usize, busy: Box<dyn Fn() -> bool + Send + Sync>) -> Self {
        Self {
            asked,
            busy,
            sets: Mutex::new((HashSet::new(), HashSet::new())),
        }
    }

    pub fn note_off(&self, id: &str) {
        lock(&self.sets).0.insert(id.to_owned());
    }

    /// Counts only a device this record noted off, once.
    pub fn note_back(&self, id: &str) {
        let mut sets = lock(&self.sets);
        if sets.0.contains(id) {
            sets.1.insert(id.to_owned());
        }
    }
}

impl PowerOffWait for SwitchRecord {
    fn asked(&self) -> usize {
        self.asked
    }

    fn busy(&self) -> bool {
        (self.busy)()
    }

    fn counts(&self) -> (usize, usize) {
        let sets = lock(&self.sets);
        (sets.0.len(), sets.1.len())
    }
}

/// The helper's link: one request and its results (`{id: "done" | "refused: …" | "error:
/// …"}`); None when the helper is gone (no answer in time, link closed).
pub trait DeviceHelper: Send + Sync {
    fn running(&self) -> bool;
    fn ask(&self, op: &str, ids: &[String], timeout: Duration) -> Option<HashMap<String, String>>;
}

/// What a disable or enable job needs.
pub struct JobEnv<'a> {
    pub helper: &'a dyn DeviceHelper,
    /// Windows' status of a device: "enabled" | "disabled" | "not present" | "unknown".
    pub status: &'a dyn Fn(&str) -> String,
    /// The journal time stamp.
    pub now_text: &'a dyn Fn() -> String,
    pub clock: &'a dyn Clock,
    /// A trace line (12 S16).
    pub trace: &'a dyn Fn(&str),
}

impl JobEnv<'_> {
    fn note(&self, name: &str, id: &str, state: &str, result: &str) {
        let text = if result.is_empty() {
            format!("{name} ({id}): {state}")
        } else {
            format!("{name} ({id}): {state}, {result}")
        };
        log::info!(target: "system", "Screen Saver Mode: device {text}");
        (self.trace)(&format!("Device {text}"));
    }

    fn set(&self, journal: &mut Journal, id: &str, name: &str, state: &str, result: &str) {
        journal.set(id, name, state, result, &(self.now_text)());
    }

    fn save(&self, journal: &Journal) {
        if let Err(error) = journal.save(self.clock) {
            log::warn!(target: "system", "Screen Saver Mode: device journal not saved: {error}");
        }
    }

    fn timeout(n: usize) -> Duration {
        Duration::from_secs_f64(PER_DEVICE_TIMEOUT_S * n as f64 + ANSWER_SLACK_S)
    }
}

/// The disable job (`_disable`): journals each listed device "to be disabled" before one
/// request, then records what Windows reports. A device already disabled outside Gremlin,
/// a bad id or an absent device is skipped; a "restart needed" answer is undone at once.
pub fn disable_devices(
    journal: &mut Journal,
    devices: &[(String, String)],
    env: &JobEnv<'_>,
    record: &SwitchRecord,
) {
    if !env.helper.running() {
        (env.trace)("Disable devices: skipped, the helper isn't running");
        return;
    }
    let mut names: Vec<(String, String)> = Vec::new();
    for (name, id) in devices {
        if !valid_device_id(id) {
            log::warn!(
                target: "system",
                "Screen Saver Mode: not disabling {name}: {id:?} is not a HID device id"
            );
            continue;
        }
        if names.iter().any(|(i, _)| i == id) {
            continue;
        }
        let status = (env.status)(id);
        let ours = !matches!(journal.state(id), "" | ENABLED);
        if status == NOT_PRESENT {
            (env.trace)(&format!("Disable {name} ({id}): skipped, not present"));
            continue;
        }
        if status == DISABLED {
            if ours {
                env.set(journal, id, name, DISABLED, "was already disabled");
                record.note_off(id);
                env.note(name, id, DISABLED, "was already disabled");
            } else {
                (env.trace)(&format!(
                    "Disable {name} ({id}): skipped, already disabled outside Gremlin"
                ));
            }
            continue;
        }
        env.set(journal, id, name, TO_BE_DISABLED, "");
        env.note(name, id, TO_BE_DISABLED, "");
        names.push((id.clone(), name.clone()));
    }
    env.save(journal);
    if names.is_empty() {
        return;
    }
    let ids: Vec<String> = names.iter().map(|(i, _)| i.clone()).collect();
    let results = env
        .helper
        .ask("disable", &ids, JobEnv::timeout(ids.len()))
        .unwrap_or_default();
    let restart: Vec<(String, String)> = names
        .iter()
        .filter(|(i, _)| results.get(i).is_some_and(|r| r.contains(RESTART_EXIT)))
        .cloned()
        .collect();
    if !restart.is_empty() {
        undo_restart(journal, &restart, env);
    }
    for (id, name) in &names {
        if restart.iter().any(|(i, _)| i == id) {
            continue;
        }
        let said = results
            .get(id)
            .cloned()
            .unwrap_or_else(|| "no answer from the helper".into());
        let status = (env.status)(id);
        if status == DISABLED {
            env.set(journal, id, name, DISABLED, &said);
            record.note_off(id);
            env.note(name, id, DISABLED, &said);
        } else {
            let why = format!("{said}; Windows has it {status}");
            env.set(journal, id, name, DISABLE_FAILED, &why);
            env.note(name, id, DISABLE_FAILED, &why);
        }
        env.save(journal);
    }
}

/// S34: Windows answered the disable with "restart needed"; enable it again at once.
fn undo_restart(journal: &mut Journal, names: &[(String, String)], env: &JobEnv<'_>) {
    for (id, name) in names {
        env.set(journal, id, name, TO_BE_ENABLED, "Windows wanted a restart");
        env.note(name, id, TO_BE_ENABLED, "Windows wanted a restart, undoing");
    }
    env.save(journal);
    let ids: Vec<String> = names.iter().map(|(i, _)| i.clone()).collect();
    let results = env
        .helper
        .ask("enable", &ids, JobEnv::timeout(ids.len()))
        .unwrap_or_default();
    for (id, name) in names {
        let said = results
            .get(id)
            .cloned()
            .unwrap_or_else(|| "no answer from the helper".into());
        let status = (env.status)(id);
        let why = if said == "done" && status != DISABLED {
            RESTART_UNDONE.to_owned()
        } else if said == "done" {
            format!("Windows wanted a restart, undo failed: Windows has it {status}")
        } else {
            format!("Windows wanted a restart, undo failed: {said}")
        };
        env.set(journal, id, name, DISABLE_FAILED, &why);
        env.note(name, id, DISABLE_FAILED, &why);
    }
    env.save(journal);
}

/// The enable job (`_enable`): every journal device not "enabled", never any other.
/// Returns true when it asked the helper to switch a device on (`_count_switch`).
pub fn enable_pending(
    journal: &mut Journal,
    env: &JobEnv<'_>,
    record: Option<&SwitchRecord>,
) -> bool {
    let pending = journal.not_enabled();
    if pending.is_empty() {
        return false;
    }
    if !env.helper.running() {
        (env.trace)(&format!(
            "Enable devices: {} waiting, the helper isn't running",
            pending.len()
        ));
        return false;
    }
    let back = |id: &str| {
        if let Some(r) = record {
            r.note_back(id);
        }
    };
    let mut asked: Vec<String> = Vec::new();
    for id in &pending {
        let name = journal
            .entry(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let state = journal.state(id).to_owned();
        let status = (env.status)(id);
        // A "disable failed" device may still be flagged for a restart while it runs.
        if status == ENABLED && state != DISABLE_FAILED {
            env.set(journal, id, &name, ENABLED, "was already enabled");
            back(id);
            env.note(&name, id, ENABLED, "was already enabled");
        } else if status == NOT_PRESENT {
            env.set(journal, id, &name, TO_BE_ENABLED, "not present");
            env.note(&name, id, TO_BE_ENABLED, "not present, waits");
        } else {
            env.set(journal, id, &name, TO_BE_ENABLED, "");
            env.note(&name, id, TO_BE_ENABLED, "");
            asked.push(id.clone());
        }
    }
    env.save(journal);
    if asked.is_empty() {
        return false;
    }
    let results = env
        .helper
        .ask("enable", &asked, JobEnv::timeout(asked.len()))
        .unwrap_or_default();
    for id in &asked {
        let name = journal
            .entry(id)
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let said = results
            .get(id)
            .cloned()
            .unwrap_or_else(|| "no answer from the helper".into());
        let status = (env.status)(id);
        if said.to_lowercase().contains(PENDING_REBOOT) {
            env.set(journal, id, &name, TO_BE_ENABLED, &said);
            env.note(&name, id, TO_BE_ENABLED, &said);
        } else if status == ENABLED {
            env.set(journal, id, &name, ENABLED, &said);
            back(id);
            env.note(&name, id, ENABLED, &said);
        } else if status == NOT_PRESENT {
            env.set(
                journal,
                id,
                &name,
                TO_BE_ENABLED,
                &format!("{said}; not present"),
            );
            env.note(&name, id, TO_BE_ENABLED, "not present, waits");
        } else {
            let why = format!("{said}; Windows has it {status}");
            env.set(journal, id, &name, ENABLE_FAILED, &why);
            env.note(&name, id, ENABLE_FAILED, &why);
        }
        env.save(journal);
    }
    true
}

/// D-12-SWITCH-OFF-NO-RELOAD's answer (`DeviceDisabler.switching`): counted jobs queued or
/// running, a device held off after the last job, or under [`SWITCH_GRACE_S`] since.
pub struct SwitchState {
    clock: Arc<dyn Clock>,
    inner: Mutex<(usize, bool, f64)>,
}

impl SwitchState {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            inner: Mutex::new((0, false, f64::NEG_INFINITY)),
        }
    }

    /// A counted job was queued (or an uncounted one started switching a device).
    pub fn job_counted(&self) {
        lock(&self.inner).0 += 1;
    }

    /// A job ended; `counted` as it was queued or became; `held_off` from the journal.
    pub fn job_ended(&self, counted: bool, held_off: bool) {
        let now = self.clock.monotonic().as_secs_f64();
        let mut st = lock(&self.inner);
        st.1 = held_off;
        if counted {
            st.0 = st.0.saturating_sub(1);
            if st.0 == 0 {
                st.2 = now + SWITCH_GRACE_S;
            }
        }
    }

    pub fn switching(&self) -> bool {
        let st = lock(&self.inner);
        if st.0 > 0 || st.1 {
            return true;
        }
        self.clock.monotonic().as_secs_f64() < st.2
    }
}

#[cfg(test)]
mod tests {
    //! Mirrors `test/unit/test_ssm_disable.py` (the flows, with the helper faked).
    use super::*;
    use crate::clock::VirtualClock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::UNIX_EPOCH;

    const KB: &str = "HID\\VID_046D&PID_C52B&MI_00\\7&1A2B3C4D&0&0000";
    const PAD: &str = "HID\\VID_045E&PID_0B13\\8&2222&0&0000";
    const WHEEL: &str = "HID\\VID_346E&PID_0006\\9&3333&0&0000";
    const OTHER: &str = "HID\\VID_1234&PID_5678\\1&4444&0&0000";
    const MIC: &str = "HID\\VID_352F&PID_0100&MI_03&COL01\\8&2B&0&0000";
    const OLD_USB: &str = "USB\\VID_28DE&PID_1205\\ABC123";
    const EXIT_3010: &str = "error: pnputil exit 3010: restart needed";

    /// The helper's side and Windows: applies allowed requests to `status`, checking them
    /// against the journal file as it is when each request comes (as `FakeConn`).
    struct Fake {
        path: PathBuf,
        status: Mutex<HashMap<String, String>>,
        requests: Mutex<Vec<(String, Vec<String>)>>,
        fail: Mutex<HashSet<String>>,
        said: Mutex<HashMap<(String, String), String>>,
        silent: Mutex<bool>,
        down: Mutex<bool>,
        /// The journal file as it was when each request came (Python `journal_at_request`).
        journals: Mutex<Vec<Journal>>,
        /// Windows still says "enabled" after a "done" disable (a lying helper).
        lie: Mutex<bool>,
    }

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    impl Fake {
        fn new() -> Self {
            let n = NEXT.fetch_add(1, Ordering::SeqCst);
            let dir =
                std::env::temp_dir().join(format!("gremlin_ssm_dd_{}_{n}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self {
                path: dir.join(FOLDER_NAME).join(JOURNAL_NAME),
                status: Mutex::default(),
                requests: Mutex::default(),
                fail: Mutex::default(),
                said: Mutex::default(),
                silent: Mutex::default(),
                down: Mutex::default(),
                journals: Mutex::default(),
                lie: Mutex::default(),
            }
        }

        fn read(&self, id: &str) -> String {
            lock(&self.status)
                .get(id)
                .cloned()
                .unwrap_or_else(|| NOT_PRESENT.into())
        }

        fn set(&self, id: &str, st: &str) {
            lock(&self.status).insert(id.into(), st.into());
        }

        fn journal(&self) -> Journal {
            Journal::load(&self.path)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            if let Some(dir) = self.path.parent().and_then(Path::parent) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }

    impl DeviceHelper for Fake {
        fn running(&self) -> bool {
            !*lock(&self.down)
        }

        fn ask(&self, op: &str, ids: &[String], _t: Duration) -> Option<HashMap<String, String>> {
            lock(&self.requests).push((op.into(), ids.to_vec()));
            if *lock(&self.silent) {
                return None;
            }
            let journal = self.journal();
            lock(&self.journals).push(journal.clone());
            let (allowed, refused) = check_request(op, ids, &journal);
            let mut results: HashMap<String, String> = refused.into_iter().collect();
            for id in allowed {
                if let Some(s) = lock(&self.said).get(&(op.to_owned(), id.clone())) {
                    results.insert(id, s.clone());
                    continue;
                }
                if lock(&self.fail).contains(&id) {
                    results.insert(id, "error: pnputil exit code 1".into());
                    continue;
                }
                let st = if op == "disable" && !*lock(&self.lie) {
                    DISABLED
                } else {
                    ENABLED
                };
                self.set(&id, st);
                results.insert(id, "done".into());
            }
            Some(results)
        }
    }

    fn run<R>(fake: &Fake, f: impl FnOnce(&mut Journal, &JobEnv<'_>) -> R) -> R {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let status = |id: &str| fake.read(id);
        let now_text = || "2026-12-11T16:00:00".to_owned();
        let trace = |_: &str| {};
        let env = JobEnv {
            helper: fake,
            status: &status,
            now_text: &now_text,
            clock: &clock,
            trace: &trace,
        };
        let mut journal = fake.journal();
        f(&mut journal, &env)
    }

    fn noop_record() -> SwitchRecord {
        SwitchRecord::new(0, Box::new(|| false))
    }

    fn entry_state(fake: &Fake, id: &str) -> String {
        fake.journal().state(id).to_owned()
    }

    fn disable(fake: &Fake, devices: &[(&str, &str)]) -> SwitchRecord {
        let record = noop_record();
        let list: Vec<(String, String)> = devices
            .iter()
            .map(|(n, i)| ((*n).into(), (*i).into()))
            .collect();
        run(fake, |j, env| disable_devices(j, &list, env, &record));
        record
    }

    fn enable(fake: &Fake) -> bool {
        run(fake, |j, env| enable_pending(j, env, None))
    }

    #[test]
    fn test_disable_journal_written_before_the_request() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        fake.set(PAD, ENABLED);
        let record = disable(&fake, &[("Keyboard", KB), ("Pad", PAD)]);
        let req = lock(&fake.requests).last().cloned().unwrap();
        assert_eq!(req, ("disable".into(), vec![KB.into(), PAD.into()]));
        // The journal the helper read had both "to be disabled" (and named).
        let at_request = lock(&fake.journals).last().cloned().unwrap();
        assert_eq!(at_request.state(KB), TO_BE_DISABLED);
        assert_eq!(at_request.state(PAD), TO_BE_DISABLED);
        assert_eq!(at_request.entry(KB).unwrap().name, "Keyboard");
        assert!(!fake.journal().entry(KB).unwrap().time.is_empty());
        assert_eq!(fake.read(KB), DISABLED);
        assert_eq!(entry_state(&fake, KB), DISABLED);
        assert_eq!(entry_state(&fake, PAD), DISABLED);
        assert_eq!(fake.journal().entry(KB).unwrap().name, "Keyboard");
        assert_eq!(record.counts(), (2, 0));
    }

    #[test]
    fn test_disable_failure_and_partial() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        fake.set(PAD, ENABLED);
        lock(&fake.fail).insert(PAD.into());
        disable(&fake, &[("Keyboard", KB), ("Pad", PAD)]);
        assert_eq!(entry_state(&fake, KB), DISABLED);
        assert_eq!(entry_state(&fake, PAD), DISABLE_FAILED);
        let result = fake.journal().entry(PAD).unwrap().result.clone();
        assert!(result.contains("pnputil") && result.contains("enabled"));
    }

    #[test]
    fn test_disable_skips_device_disabled_outside_gremlin() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        fake.set(OTHER, DISABLED);
        disable(&fake, &[("Keyboard", KB), ("Other", OTHER)]);
        assert!(fake.journal().entry(OTHER).is_none());
        assert!(!lock(&fake.requests)
            .last()
            .unwrap()
            .1
            .contains(&OTHER.to_owned()));
    }

    #[test]
    fn test_disable_skips_bad_ids_and_absent_devices() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        disable(
            &fake,
            &[("Bad", "USB\\X\" & del"), ("Gone", WHEEL), ("Keyboard", KB)],
        );
        let ids: Vec<String> = fake
            .journal()
            .entries()
            .iter()
            .map(|(k, _)| k.clone())
            .collect();
        assert_eq!(ids, vec![KB.to_owned()]);
        assert_eq!(lock(&fake.requests).last().unwrap().1, vec![KB.to_owned()]);
    }

    #[test]
    fn test_disable_does_nothing_without_the_helper() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        *lock(&fake.down) = true;
        disable(&fake, &[("Keyboard", KB)]);
        assert!(fake.journal().entries().is_empty());
        assert_eq!(fake.read(KB), ENABLED);
    }

    #[test]
    fn test_helper_gone_mid_request_marks_failed_and_drops() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        *lock(&fake.silent) = true;
        disable(&fake, &[("Keyboard", KB)]);
        assert_eq!(entry_state(&fake, KB), DISABLE_FAILED);
    }

    #[test]
    fn test_enable_only_journal_ids() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        fake.set(PAD, ENABLED);
        disable(&fake, &[("Keyboard", KB), ("Pad", PAD)]);
        fake.set(OTHER, DISABLED); // the user's own
        assert!(enable(&fake));
        let (op, mut ids) = lock(&fake.requests).last().cloned().unwrap();
        ids.sort();
        let mut want = vec![KB.to_owned(), PAD.to_owned()];
        want.sort();
        assert_eq!((op.as_str(), ids), ("enable", want));
        for (_, sent) in lock(&fake.requests).iter() {
            assert!(!sent.contains(&OTHER.to_owned()));
        }
        let at_request = lock(&fake.journals).last().cloned().unwrap();
        assert_eq!(at_request.state(KB), TO_BE_ENABLED);
        assert_eq!(entry_state(&fake, KB), ENABLED);
        assert_eq!(entry_state(&fake, PAD), ENABLED);
        assert_eq!(fake.read(OTHER), DISABLED);
    }

    #[test]
    fn test_enable_skips_already_enabled_entries() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        disable(&fake, &[("Keyboard", KB)]);
        assert!(enable(&fake));
        let count = lock(&fake.requests).len();
        assert!(!enable(&fake));
        assert_eq!(lock(&fake.requests).len(), count);
    }

    /// `on_device_arrival`: retries only when a device is still "to be enabled".
    fn arrival(fake: &Fake) {
        if fake.journal().waits() {
            enable(fake);
        }
    }

    #[test]
    fn test_arrival_does_nothing_when_nothing_pending() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        disable(&fake, &[("Keyboard", KB)]);
        enable(&fake);
        let count = lock(&fake.requests).len();
        arrival(&fake);
        assert_eq!(lock(&fake.requests).len(), count);
    }

    #[test]
    fn test_disable_targets_the_listed_part_only() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        disable(&fake, &[("Keyboard", KB)]);
        assert_eq!(
            lock(&fake.requests).last().cloned().unwrap(),
            ("disable".into(), vec![KB.to_owned()])
        );
        let ids: Vec<String> = fake
            .journal()
            .entries()
            .iter()
            .map(|(k, _)| k.clone())
            .collect();
        assert_eq!(ids, vec![KB.to_owned()]);
    }

    #[test]
    fn test_disable_state_comes_from_windows_not_the_helper() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        *lock(&fake.lie) = true; // "done" but Windows says no
        disable(&fake, &[("Keyboard", KB)]);
        assert_eq!(entry_state(&fake, KB), DISABLE_FAILED);
    }

    #[test]
    fn test_not_present_stays_pending_and_arrival_retries() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        fake.set(WHEEL, ENABLED);
        disable(&fake, &[("Keyboard", KB), ("Wheel", WHEEL)]);
        fake.set(WHEEL, NOT_PRESENT);
        enable(&fake);
        assert_eq!(entry_state(&fake, KB), ENABLED);
        assert_eq!(entry_state(&fake, WHEEL), TO_BE_ENABLED);
        assert!(fake.journal().waits());
        assert!(!lock(&fake.requests)
            .last()
            .unwrap()
            .1
            .contains(&WHEEL.to_owned()));
        fake.set(WHEEL, DISABLED); // plugged in again
        arrival(&fake);
        assert_eq!(
            lock(&fake.requests).last().cloned().unwrap(),
            ("enable".into(), vec![WHEEL.to_owned()])
        );
        assert_eq!(entry_state(&fake, WHEEL), ENABLED);
        assert!(!fake.journal().waits());
    }

    #[test]
    fn test_enable_failure_is_recorded_and_retried() {
        let fake = Fake::new();
        fake.set(KB, ENABLED);
        disable(&fake, &[("Keyboard", KB)]);
        lock(&fake.fail).insert(KB.into());
        enable(&fake);
        assert_eq!(entry_state(&fake, KB), ENABLE_FAILED);
        lock(&fake.fail).clear();
        enable(&fake);
        assert_eq!(entry_state(&fake, KB), ENABLED);
    }

    #[test]
    fn test_disable_answered_3010_is_undone_at_once() {
        let fake = Fake::new();
        fake.set(MIC, ENABLED);
        fake.set(PAD, ENABLED);
        lock(&fake.said).insert(("disable".into(), MIC.into()), EXIT_3010.into());
        disable(&fake, &[("Mic", MIC), ("Pad", PAD)]);
        let ops = lock(&fake.requests).clone();
        assert_eq!(
            ops,
            vec![
                ("disable".into(), vec![MIC.to_owned(), PAD.to_owned()]),
                ("enable".into(), vec![MIC.to_owned()]),
            ]
        );
        let j = fake.journal().clone();
        assert_eq!(j.state(MIC), DISABLE_FAILED);
        assert_eq!(j.entry(MIC).unwrap().result, RESTART_UNDONE);
        assert_eq!(j.state(PAD), DISABLED);
    }

    #[test]
    fn test_disable_3010_undo_failure_is_recorded() {
        let fake = Fake::new();
        fake.set(MIC, ENABLED);
        lock(&fake.said).insert(("disable".into(), MIC.into()), EXIT_3010.into());
        lock(&fake.said).insert(
            ("enable".into(), MIC.into()),
            "error: pnputil exit 1: no".into(),
        );
        disable(&fake, &[("Mic", MIC)]);
        let e = fake.journal().entry(MIC).cloned().unwrap();
        assert_eq!(e.state, DISABLE_FAILED);
        assert_eq!(
            e.result,
            "Windows wanted a restart, undo failed: error: pnputil exit 1: no"
        );
    }

    fn preset(fake: &Fake, id: &str, name: &str, state: &str) {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let mut j = fake.journal();
        j.set(id, name, state, "", "");
        j.save(&clock).unwrap();
    }

    #[test]
    fn test_enable_sends_for_a_flagged_device_still_running() {
        let fake = Fake::new();
        preset(&fake, MIC, "Mic", DISABLED);
        fake.set(MIC, DISABLED);
        enable(&fake);
        assert_eq!(
            lock(&fake.requests).last().cloned().unwrap(),
            ("enable".into(), vec![MIC.to_owned()])
        );
        assert_eq!(entry_state(&fake, MIC), ENABLED);
    }

    #[test]
    fn test_enable_never_skips_a_disable_failed_entry() {
        let fake = Fake::new();
        preset(&fake, MIC, "Mic", DISABLE_FAILED);
        fake.set(MIC, ENABLED);
        enable(&fake);
        let e = fake.journal().entry(MIC).cloned().unwrap();
        assert_eq!((e.state.as_str(), e.result.as_str()), (ENABLED, "done"));
    }

    #[test]
    fn test_enable_refused_pending_reboot_stays_to_be_enabled() {
        let fake = Fake::new();
        preset(&fake, MIC, "Mic", DISABLED);
        fake.set(MIC, DISABLED);
        let said = "error: pnputil exit 1: Failed to enable device: pending system reboot.";
        lock(&fake.said).insert(("enable".into(), MIC.into()), said.into());
        enable(&fake);
        let e = fake.journal().entry(MIC).cloned().unwrap();
        assert_eq!((e.state.as_str(), e.result.as_str()), (TO_BE_ENABLED, said));
    }

    #[test]
    fn test_journal_states_are_the_protocol_states() {
        let dir = std::env::temp_dir().join(format!("gremlin_ssm_journal_{}", std::process::id()));
        let path = dir.join(FOLDER_NAME).join(JOURNAL_NAME);
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let mut j = Journal::load(&path);
        assert!(j.entries().is_empty());
        for (i, s) in STATES.iter().enumerate() {
            j.set(&format!("HID\\D{i}"), "n", s, "", "t");
        }
        j.save(&clock).unwrap();
        let back = Journal::load(&path);
        assert_eq!(back.entries().len(), 6);
        assert_eq!(back.not_enabled().len(), 5);
        assert!(back.holds_off());
        std::fs::write(&path, "{not json").unwrap();
        let bad = Journal::load(&path);
        assert!(bad.entries().is_empty());
        let mut kept = path.clone().into_os_string();
        kept.push(".bad");
        assert!(PathBuf::from(kept).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn check_request_rules() {
        let mut j = Journal::in_memory();
        j.set(KB, "k", TO_BE_DISABLED, "", "");
        j.set(PAD, "p", TO_BE_ENABLED, "", "");
        let (ok, refused) = check_request("disable", &[KB.into(), PAD.into(), OTHER.into()], &j);
        assert_eq!(ok, vec![KB.to_owned()]);
        assert_eq!(
            refused[0].1,
            "refused: the journal has it as 'to be enabled'"
        );
        assert_eq!(refused[1].1, "refused: not in the journal");
        let (_, refused) = check_request("ping", &[KB.into()], &j);
        assert_eq!(refused[0].1, "refused: ping takes no devices");
        assert!(valid_enable_id("USB\\VID_1&PID_2\\3"));
        assert!(!valid_device_id("USB\\VID_1&PID_2\\3"));
        assert!(!valid_device_id("HID\\"));
    }

    #[test]
    fn time_text_is_python_isoformat_seconds() {
        let t = UNIX_EPOCH + Duration::from_secs(1_765_468_800 + 3661);
        assert_eq!(journal_time_text(t, UtcOffset::UTC), "2025-12-11T17:01:01");
    }

    #[test]
    fn switching_counts_jobs_held_off_and_grace() {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let s = SwitchState::new(Arc::new(clock.clone()));
        assert!(!s.switching());
        s.job_counted();
        assert!(s.switching());
        s.job_ended(true, false);
        assert!(s.switching());
        clock.step(Duration::from_secs(10));
        assert!(!s.switching());
        s.job_ended(false, true);
        assert!(s.switching());
    }

    fn temp_journal(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gremlin_ssm_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("j.json")
    }

    #[test]
    #[cfg(debug_assertions)]
    fn test_journal_states_are_the_protocol_states_reject_others() {
        // Python raises ValueError on a state outside `protocol.STATES`; Rust asserts
        // (debug builds only).
        let mut journal = Journal::in_memory();
        let bad = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            journal.set(KB, "Keyboard", "off", "", "");
        }));
        assert!(bad.is_err());
    }

    #[test]
    fn test_atomic_save_survives_crash_mid_write() {
        let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(1000));
        let path = temp_journal("midwrite");
        let mut journal = Journal::load(&path);
        journal.set(KB, "Keyboard", DISABLED, "", "");
        journal.save(&clock).unwrap();
        // The temporary file can't be written (its name is a folder): the save fails.
        let mut temp = path.clone().into_os_string();
        temp.push(".tmp");
        std::fs::create_dir_all(PathBuf::from(&temp)).unwrap();
        journal.set(KB, "Keyboard", TO_BE_ENABLED, "", "");
        assert!(journal.save(&clock).is_err());
        assert_eq!(Journal::load(&path).state(KB), DISABLED);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    /// A clock whose waits return at once (the swap retry would wait on a virtual clock).
    struct NoWait;

    impl Clock for NoWait {
        fn now(&self) -> SystemTime {
            UNIX_EPOCH
        }
        fn monotonic(&self) -> Duration {
            Duration::ZERO
        }
        fn sleep(&self, _: Duration) {}
        fn wait_timeout(&self, _: &Event, _: Duration) -> bool {
            false
        }
        fn call_after(
            &self,
            name: &str,
            _: Duration,
            _: crate::clock::TimerFn,
        ) -> crate::threads::TimerHandle {
            let handle = crate::threads::TimerHandle::new(name);
            handle.cancel();
            handle
        }
    }

    #[test]
    #[cfg(windows)]
    fn test_atomic_save_survives_crash_before_replace() {
        use std::os::windows::fs::OpenOptionsExt;
        let clock = NoWait;
        let path = temp_journal("replace");
        let mut journal = Journal::load(&path);
        journal.set(KB, "Keyboard", DISABLED, "", "");
        journal.save(&clock).unwrap();
        journal.set(KB, "Keyboard", TO_BE_ENABLED, "", "");
        {
            // Another process holds the journal: the swap fails after the temporary file
            // was written whole.
            let _held = std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            assert!(journal.save(&clock).is_err());
        }
        assert_eq!(Journal::load(&path).state(KB), DISABLED);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_unreadable_journal_is_kept_aside() {
        let path = temp_journal("bad");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        assert!(Journal::load(&path).entries().is_empty());
        let mut kept = path.clone().into_os_string();
        kept.push(".bad");
        assert!(PathBuf::from(kept).exists());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_old_usb_journal_entries_are_still_enabled() {
        // The enabling half; the helper's start at recovery is the program's wiring.
        let fake = Fake::new();
        preset(&fake, OLD_USB, "Steam Controller", DISABLED);
        preset(&fake, KB, "Keyboard", DISABLE_FAILED);
        fake.set(OLD_USB, DISABLED);
        fake.set(KB, DISABLED);
        enable(&fake);
        let (op, ids) = lock(&fake.requests).last().cloned().unwrap();
        assert_eq!(op, "enable");
        assert_eq!(
            ids.into_iter().collect::<HashSet<_>>(),
            HashSet::from([OLD_USB.to_owned(), KB.to_owned()])
        );
        assert_eq!(entry_state(&fake, OLD_USB), ENABLED);
        assert_eq!(entry_state(&fake, KB), ENABLED);
    }
}
