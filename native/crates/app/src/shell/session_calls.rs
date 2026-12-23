// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: `session.record {start | stop}` and `session.replay {path, expect?, tolerance_ms?,
//! confirm?}` / `session.replay {status: true}`.
//!
//! The recording itself is `session_record`'s; the file format is `session_file`'s. A replay
//! goes through the control API's own calls, so it takes the same paths a caller would:
//!
//! - in test mode it is exact and answers when done: the entries in order, inputs through
//!   `test.send_input`, the recorded control calls and window actions as recorded (the test
//!   clock moves only by the recorded `test.step_clock` calls), each input once: a recorded
//!   call that only delivered an input the file holds as an input entry is not replayed
//!   (`input_entry_holds`). With `expect` (an
//!   expectation file, JSON lines of `session_file::Output`) the outputs `test.read_outputs`
//!   lists after each entry, from the first replayed input on (the Run's own start-up and
//!   settling writes before it are left out), value changes only (`Values`: a write of the
//!   value an output already has is left out, so the Run's settling writes between the
//!   inputs are too), are compared, in order and value, each time within `tolerance_ms`
//!   [10], and the first difference is answered; when that file does not exist yet, it is
//!   written from this replay's outputs (answer 7 a: record once, compare later; to-do 245);
//! - outside test mode it needs `confirm: true` and a Run going (setting 11) and runs in the
//!   background (answer 8 a, `background`): the call answers at once, and
//!   `session.replay {status: true}` (a read; `wait.until` may poll it) follows it to the end.
//!   The input events only, at their recorded times, through `input.simulate`; recorded
//!   control calls and window actions are not replayed.
//!
//! Every button, hat and key the replay left pressed is let go at the end (outside test
//! mode), at a stop and on any error, as `perf.latency` lets go of what it pressed (S90).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use gremlin_core::control::{
    Arg, ArgType, CallError, CallSpec, Code, ControlApi, DEFAULT_TIMEOUT, LONG_TIMEOUT,
};
use gremlin_core::session_file::{self, Entry, Output, FORMAT};
use gremlin_drivers::hat::HatDirection;
use serde_json::{json, Map, Value};

use crate::session_record;

mod background;
use background::Background;

#[cfg(test)]
mod tests;

/// A replay stops while this much of the call's time is left, so the let-go fits in it.
const MARGIN: Duration = Duration::from_secs(2);

/// What the session calls need from the program.
pub(crate) struct Parts {
    /// The data folder (the recordings go in its diagnostics folder).
    pub(crate) data_dir: PathBuf,
    pub(crate) test_mode: bool,
    /// The program's version, for the recording's header.
    pub(crate) version: String,
    /// Whether a Run is going (the engine's `run_active`).
    pub(crate) run_active: Arc<dyn Fn() -> bool + Send + Sync>,
}

/// Registers `session.record` and `session.replay`.
pub(crate) fn register(api: &Arc<ControlApi>, parts: Parts) {
    let parts = Arc::new(parts);
    {
        let parts = Arc::clone(&parts);
        api.register(
            "session.record",
            CallSpec::new(
                "Records the input events, control calls and window actions, with their \
                 times, into one JSON-lines file in the data folder's diagnostics folder \
                 {start: true | stop: true}: from start to stop or for at most 30 minutes. \
                 Outside test mode Keyboard events are not recorded. The file's first line \
                 says that it holds what was pressed; it is never added to Save Diagnostics, \
                 and the newest 5 recordings are kept.",
            )
            .arg(
                "start",
                Arg::new(ArgType::Bool).help("true: start a recording."),
            )
            .arg(
                "stop",
                Arg::new(ArgType::Bool).help("true: stop the running recording."),
            ),
            Arc::new(move |args| record(&parts, args)),
        );
    }
    let weak = Arc::downgrade(api);
    let background = Arc::new(Background::default());
    api.register(
        "session.replay",
        CallSpec::new(
            "Replays a recording {path, expect?, tolerance_ms?, confirm?}, or reads the \
             background replay {status: true}. In test mode exactly (inputs through \
             test.send_input, with the recorded control calls and window actions), answering \
             when done; with expect (JSON lines of {t_ms, output, value}, t_ms counted from \
             the first replayed input) it compares the outputs from the first replayed input \
             on, value changes only (a write of the value an output already has is left \
             out), in order and value, each time within tolerance_ms (default 10; 0 is \
             exact), and answers the first difference and the tolerance used, or writes that \
             file from this replay's outputs when it does not exist yet. Outside test mode it \
             needs confirm: true and the profile running, replays the input events only, through \
             input.simulate, in the background: it answers at once, and status: true \
             (wait.until may poll it) follows it to the end. Every button, hat and key it \
             left pressed is let go at the end, at a stop and on any error.",
        )
        .timeout(LONG_TIMEOUT)
        .reads_when("status")
        .arg(
            "path",
            Arg::new(ArgType::Str).help("The recording's full path (needed unless status)."),
        )
        .arg(
            "expect",
            Arg::new(ArgType::Str).help(
                "Test mode: an expectation file's full path; written from this replay's \
                 outputs (from the first replayed input on, value changes only) when it does \
                 not exist yet.",
            ),
        )
        .arg(
            "tolerance_ms",
            Arg::new(ArgType::Int).min(0.0).help(
                "Test mode, with expect: how many ms an output's time may differ from the \
                 expected time [10]; 0 is exact.",
            ),
        )
        .arg(
            "confirm",
            Arg::new(ArgType::Bool).help("true to go ahead (outside test mode)."),
        )
        .arg(
            "status",
            Arg::new(ArgType::Bool).help(
                "true: only read the background replay (running now, or the last one); no \
                 other argument.",
            ),
        ),
        Arc::new(move |args| replay(&parts, &background, &weak, args)),
    );
}

fn flag(args: &Map<String, Value>, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool) == Some(true)
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

/// `session.record`: exactly one of start and stop.
fn record(parts: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    match (flag(args, "start"), flag(args, "stop")) {
        (true, false) => {
            let started = session_record::start(
                &crate::diag_source::diagnostics_dir(&parts.data_dir),
                parts.test_mode,
                &parts.version,
            )?;
            Ok(json!({
                "recording": true,
                "path": started.path.display().to_string(),
                "ends_at": session_file::iso(started.ends_at),
            }))
        }
        (false, true) => {
            let stopped = session_record::stop()?;
            Ok(json!({
                "recording": false,
                "path": stopped.path.display().to_string(),
                "entries": stopped.entries,
                "seconds": stopped.seconds,
            }))
        }
        _ => Err(bad(
            "session.record takes start: true or stop: true (exactly one).",
        )),
    }
}

/// `session.replay`: the status read, or the checks, then the exact or the background
/// inputs-only replay.
fn replay(
    parts: &Parts,
    background: &Background,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    if flag(args, "status") {
        // Only a read, so `wait.until` polling it never starts a replay.
        if args.keys().any(|key| key != "status") {
            return Err(bad("session.replay status: true takes no other argument."));
        }
        return Ok(background.status());
    }
    let path = args
        .get("path")
        .and_then(Value::as_str)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| bad("session.replay needs path (or status: true)."))?;
    let api = api
        .upgrade()
        .ok_or_else(|| CallError::new("The control API is closing.", Code::NotReady))?;
    if !parts.test_mode {
        if !flag(args, "confirm") {
            return Err(CallError::new(
                "This replays the recorded inputs through the running profile, so the \
                 bindings' real outputs happen (vJoy, Xbox, keys). Call again with confirm: true.",
                Code::Refused,
            ));
        }
        if !(parts.run_active)() {
            return Err(CallError::new(
                "The profile isn't running. Start the profile, then try again (a replay outside test mode \
                 presses the inputs through the running profile).",
                Code::NotReady,
            ));
        }
        if args.contains_key("expect") || args.contains_key("tolerance_ms") {
            return Err(bad(
                "expect and tolerance_ms work in test mode only (outside it the replay is the \
                 input events only).",
            ));
        }
    }
    if args.contains_key("tolerance_ms") && !args.contains_key("expect") {
        return Err(bad(
            "tolerance_ms goes with expect (it is how far the compared times may differ).",
        ));
    }
    let entries = read_session(Path::new(path))?;
    if parts.test_mode {
        let expect = match args.get("expect").and_then(Value::as_str) {
            Some(file) => Some(Expect::open(Path::new(file), tolerance_of(args))?),
            None => None,
        };
        exact(&api, &entries, expect)
    } else {
        background.start(api, Arc::clone(&parts.run_active), path, entries)
    }
}

/// The recording's entries; `bad_args` naming the line when the file is not a session file.
fn read_session(path: &Path) -> Result<Vec<Entry>, CallError> {
    let text = fs::read_to_string(path)
        .map_err(|e| bad(format!("{} could not be read: {e}", path.display())))?;
    let mut entries = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let entry = session_file::parse_line(line)
            .map_err(|e| bad(format!("{} line {}: {e}.", path.display(), i + 1)))?;
        entries.push(entry);
    }
    match entries.first() {
        Some(Entry::Header { format, .. }) if format == FORMAT => Ok(entries),
        _ => Err(bad(format!(
            "{} is not a recording: its first line is not a {FORMAT} header.",
            path.display()
        ))),
    }
}

/// `tolerance_ms` (the call's checks make it a whole number, 0 or more), or the default.
fn tolerance_of(args: &Map<String, Value>) -> u64 {
    args.get("tolerance_ms")
        .and_then(Value::as_u64)
        .unwrap_or(session_file::DEFAULT_TOLERANCE_MS)
}

/// A test-mode replay's expectation file: compared (within the tolerance in ms) when it
/// exists, written from the replay's outputs when it does not (answer 7 a).
enum Expect {
    Compare(Vec<Output>, u64),
    Write(PathBuf),
}

impl Expect {
    fn open(path: &Path, tolerance_ms: u64) -> Result<Self, CallError> {
        if path.exists() {
            return read_expected(path).map(|expected| Expect::Compare(expected, tolerance_ms));
        }
        if !path.parent().is_some_and(Path::is_dir) {
            return Err(bad(format!(
                "{} is not there and can't be written: give a full path in a folder that exists.",
                path.display()
            )));
        }
        Ok(Expect::Write(path.to_path_buf()))
    }

    /// What the replay answers for it: the first difference (`null` when written or the
    /// same), whether the file was `compared` or `written`, and the tolerance the compare
    /// used (`null` when written).
    fn finish(self, got: &[Output]) -> Result<(Value, &'static str, Value), CallError> {
        match self {
            Expect::Compare(expected, tolerance_ms) => Ok((
                session_file::first_difference(&expected, got, tolerance_ms).unwrap_or(Value::Null),
                "compared",
                Value::from(tolerance_ms),
            )),
            Expect::Write(path) => {
                write_expected(&path, got)?;
                Ok((Value::Null, "written", Value::Null))
            }
        }
    }
}

/// Writes a new expectation file (never over one that appeared meanwhile).
fn write_expected(path: &Path, outputs: &[Output]) -> Result<(), CallError> {
    let text: String = outputs
        .iter()
        .map(|output| session_file::output_line(output) + "\n")
        .collect();
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|e| {
            CallError::failed(format!(
                "The replay ran, but {} could not be written: {e}",
                path.display()
            ))
        })
}

/// The expectation file's outputs, in order.
fn read_expected(path: &Path) -> Result<Vec<Output>, CallError> {
    let text = fs::read_to_string(path)
        .map_err(|e| bad(format!("{} could not be read: {e}", path.display())))?;
    text.lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| {
            session_file::parse_output_line(line)
                .map_err(|e| bad(format!("{} line {}: {e}.", path.display(), i + 1)))
        })
        .collect()
}

/// One call without its own log line (the replay's own line is the record), within the
/// replay call's time left (a background replay: the usual call limit); its result or its
/// error.
fn quiet(api: &ControlApi, name: &str, args: &Value) -> Result<Value, CallError> {
    answer_of(api.poll(name, Some(args), api.time_left(DEFAULT_TIMEOUT)))
}

fn answer_of(answer: Value) -> Result<Value, CallError> {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        return Ok(answer.get("result").cloned().unwrap_or(Value::Null));
    }
    let code = answer
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or("failed");
    let text = answer
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("The call failed.");
    Err(CallError::new(text, Code::from_text(code)))
}

/// An input entry as the replay call's arguments (`test.send_input` or `input.simulate`) and
/// the input it presses or lets go.
fn input_args(device: &str, control: &str, value: f64) -> Result<(Value, Pressed), CallError> {
    let (kind, id) = session_file::parse_control(control).ok_or_else(|| {
        bad(format!(
            "A recorded control \"{control}\" is not axis, button, hat or key N."
        ))
    })?;
    let args = match kind {
        "axis" => json!({"device": device, "kind": kind, "id": id, "value": value}),
        "button" => json!({"device": device, "kind": kind, "id": id, "value": value != 0.0}),
        "hat" => {
            // The recorded value is in degrees (north 0, east 90, -1 centred), as path
            // recording reports it; the hat table takes hundredths of a degree.
            let hundredths = if value < 0.0 {
                -1
            } else {
                (value * 100.0).round() as i32
            };
            let (x, y) = HatDirection::from_continuous(hundredths).xy();
            json!({"device": device, "kind": kind, "id": id, "value": [x, y]})
        }
        // A key's index is `extended << 8 | scan code`.
        _ => {
            json!({"kind": "key", "id": id & 0xFF, "extended": id >> 8 != 0, "value": value != 0.0})
        }
    };
    let pressed = Pressed {
        device: device.to_owned(),
        kind: kind.to_owned(),
        id,
    };
    Ok((args, pressed))
}

/// A button, hat or key the replay pressed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pressed {
    device: String,
    kind: String,
    id: u32,
}

impl Pressed {
    /// The arguments that let it go.
    fn release_args(&self) -> Value {
        match self.kind.as_str() {
            "hat" => json!({"device": self.device, "kind": "hat", "id": self.id, "value": [0, 0]}),
            "key" => {
                json!({"kind": "key", "id": self.id & 0xFF, "extended": self.id >> 8 != 0, "value": false})
            }
            kind => json!({"device": self.device, "kind": kind, "id": self.id, "value": false}),
        }
    }
}

/// What the replay holds down now.
#[derive(Default)]
struct Held(BTreeSet<Pressed>);

impl Held {
    fn note(&mut self, pressed: Pressed, down: Option<bool>) {
        match down {
            Some(true) => {
                self.0.insert(pressed);
            }
            Some(false) => {
                self.0.remove(&pressed);
            }
            None => {}
        }
    }

    /// Lets go of everything held through `call`; how many were let go.
    fn release(&mut self, api: &ControlApi, call: &str) -> u64 {
        let mut released = 0;
        for pressed in std::mem::take(&mut self.0) {
            let args = pressed.release_args();
            // The let-go gets its own short time: the replay's may be spent.
            let answer = api.poll(call, Some(&args), MARGIN);
            if answer.get("ok") == Some(&Value::Bool(true)) {
                released += 1;
            } else {
                log::warn!(
                    target: "system",
                    "session.replay: {} {} {} could not be let go: {answer}",
                    pressed.device,
                    pressed.kind,
                    pressed.id
                );
            }
        }
        released
    }
}

/// The error a stopped replay answers: what stopped it, how far it got, what was let go.
fn stopped(error: &CallError, replayed: u64, total: usize, released: u64) -> CallError {
    CallError::new(
        format!(
            "{} The replay stopped after {replayed} of {total} entries; {released} held \
             input(s) were let go.",
            error.text
        ),
        error.code,
    )
}

fn out_of_time() -> CallError {
    CallError::new("The call's time limit is near.", Code::Timeout)
}

/// Test mode: every entry in order; with `expect`, the outputs' value changes from the first
/// replayed input on, their times counted from it, compared or written.
fn exact(api: &ControlApi, entries: &[Entry], expect: Option<Expect>) -> Result<Value, CallError> {
    let total = entries.len() - 1;
    let mut held = Held::default();
    let mut watch = match expect {
        Some(_) => Some(OutputWatch::start(api)?),
        None => None,
    };
    let mut got = Vec::new();
    let mut first_input = None;
    let mut replayed = 0;
    for entry in &entries[1..] {
        let ran = if api.time_left(LONG_TIMEOUT) < MARGIN {
            Err(out_of_time())
        } else {
            exact_step(api, entry, &mut held)
        };
        let step = ran.and_then(|ran| {
            if first_input.is_none() && matches!(entry, Entry::Input { .. }) {
                first_input = Some(entry.t_ms());
            }
            match watch.as_mut() {
                Some(watch) => {
                    let t_ms = first_input.map(|first| entry.t_ms().saturating_sub(first));
                    watch.read(api, t_ms, &mut got).map(|()| ran)
                }
                None => Ok(ran),
            }
        });
        match step {
            Ok(true) => replayed += 1,
            Ok(false) => {}
            Err(error) => {
                let released = held.release(api, "test.send_input");
                return Err(stopped(&error, replayed, total, released));
            }
        }
    }
    let (difference, expected, tolerance_ms) = match expect {
        Some(expect) => {
            let (difference, how, tolerance_ms) = expect.finish(&got)?;
            (difference, Value::from(how), tolerance_ms)
        }
        None => (Value::Null, Value::Null, Value::Null),
    };
    Ok(json!({
        "replayed": replayed,
        "mode": "exact",
        "released": 0,
        "difference": difference,
        "expect": expected,
        "tolerance_ms": tolerance_ms,
    }))
}

/// One entry of the exact replay; false when the entry is not replayed. A recorded call's own
/// answer is not checked (it may have failed when it was recorded too).
fn exact_step(api: &ControlApi, entry: &Entry, held: &mut Held) -> Result<bool, CallError> {
    match entry {
        Entry::Header { .. } => Ok(false),
        Entry::Input {
            device,
            control,
            value,
            ..
        } => {
            let (args, pressed) = input_args(device, control, *value)?;
            let down = down_of(&args);
            quiet(api, "test.send_input", &args)?;
            held.note(pressed, down);
            Ok(true)
        }
        // A session call in a file is never replayed (a replay inside a replay).
        Entry::Call { call, .. } | Entry::Window { call, .. } if call.starts_with("session.") => {
            Ok(false)
        }
        Entry::Call { call, args, .. } if input_entry_holds(call, args) => Ok(false),
        Entry::Call { call, args, .. } | Entry::Window { call, args, .. } => {
            api.dispatch(call, Some(args));
            Ok(true)
        }
    }
}

/// Whether a recorded call only delivered an input the Run's input tap also wrote as an input
/// entry while the call ran: `input.simulate`, and `test.send_input` of an axis, button, hat or
/// key. That input replays once, from its entry; replaying the call too would press it twice.
fn input_entry_holds(call: &str, args: &Value) -> bool {
    match call {
        "input.simulate" => true,
        "test.send_input" => matches!(
            args.get("kind").and_then(Value::as_str),
            Some("axis" | "button" | "hat" | "key")
        ),
        _ => false,
    }
}

/// Whether the arguments press (`Some(true)`), let go (`Some(false)`) or neither (an axis).
fn down_of(args: &Value) -> Option<bool> {
    match &args["value"] {
        Value::Bool(on) => Some(*on),
        Value::Array(xy) => Some(xy.iter().any(|v| v.as_i64() != Some(0))),
        _ => None,
    }
}

/// The outputs `test.read_outputs` lists, read on from a marker after each entry.
struct OutputWatch {
    next: Value,
    values: Values,
}

impl OutputWatch {
    fn start(api: &ControlApi) -> Result<Self, CallError> {
        let read = quiet(api, "test.read_outputs", &json!({}))?;
        Ok(Self {
            next: read.get("next").cloned().unwrap_or(Value::Null),
            values: Values::read_from(&read),
        })
    }

    /// Reads on from the marker: the new value changes go to `got` at `t_ms`, or, with `None`
    /// (before the first replayed input: the Run's own start-up and settling writes), are
    /// left out; the marker and the outputs' values move on either way.
    fn read(
        &mut self,
        api: &ControlApi,
        t_ms: Option<u64>,
        got: &mut Vec<Output>,
    ) -> Result<(), CallError> {
        let read = quiet(api, "test.read_outputs", &json!({"since": self.next}))?;
        match t_ms {
            Some(t_ms) => collect(&read, t_ms, &mut self.values, got),
            None => collect(&read, 0, &mut self.values, &mut Vec::new()),
        }
        self.next = read.get("next").cloned().unwrap_or(Value::Null);
        Ok(())
    }
}

/// The value each output has, from the replay's first `test.read_outputs` on, so that a write
/// of the value an output already has is left out (to-do 245): the Run's settling writes (an
/// axis written at rest again and again) come and go with the program's state, so they are
/// no change to compare. An output is a vJoy axis, button or hat, a key, or an Xbox pad (its
/// report); a mouse entry is an event (a move, a wheel turn, a button event), so each one is
/// a change.
#[derive(Default)]
struct Values {
    /// By place (`vjoy_place`, `"key 30 false"`, `"xbox 1"`): the value it has now.
    now: BTreeMap<String, Value>,
    /// The vJoy devices whose state was read: a button of one that is not listed pressed is up.
    devices: BTreeSet<String>,
}

impl Values {
    /// The values `test.read_outputs` (with no marker) says each vJoy control and Xbox pad has.
    fn read_from(read: &Value) -> Self {
        let mut values = Self::default();
        for (id, device) in read["vjoy"].as_object().into_iter().flatten() {
            values.devices.insert(id.clone());
            for (kind, list) in [("axis", "axes"), ("hat", "hats")] {
                for (n, value) in device[list].as_object().into_iter().flatten() {
                    values.now.insert(vjoy_place(id, kind, n), value.clone());
                }
            }
            for n in device["buttons"].as_array().into_iter().flatten() {
                values
                    .now
                    .insert(vjoy_place(id, "button", &n.to_string()), Value::Bool(true));
            }
        }
        for (slot, report) in read["xbox"].as_object().into_iter().flatten() {
            values.now.insert(format!("xbox {slot}"), report.clone());
        }
        values
    }

    /// Whether writing `value` at `place` changes it (a place not known yet: `rest`, or a
    /// change when that is `None`); `place` has `value` from now on.
    fn changes(&mut self, place: String, value: &Value, rest: Option<Value>) -> bool {
        let before = self.now.insert(place, value.clone()).or(rest);
        before.as_ref() != Some(value)
    }

    /// A vJoy change (`{kind, id, value}`) on device `id`.
    fn vjoy_changes(&mut self, id: &str, change: &Value) -> bool {
        let kind = change["kind"].as_str().unwrap_or_default();
        let rest = (kind == "button" && self.devices.contains(id)).then_some(Value::Bool(false));
        self.changes(
            vjoy_place(id, kind, &change["id"].to_string()),
            &change["value"],
            rest,
        )
    }
}

/// A vJoy control's place in `Values`: `"vjoy 1 axis 2"`.
fn vjoy_place(id: &str, kind: &str, n: &str) -> String {
    format!("vjoy {id} {kind} {n}")
}

/// The new outputs in one `test.read_outputs` answer (read from a marker), value changes only
/// (`Values`): each key and vJoy change, each mouse event, and each Xbox pad whose report
/// changed.
fn collect(read: &Value, t_ms: u64, values: &mut Values, got: &mut Vec<Output>) {
    let mut push = |output: String, value: &Value| {
        got.push(Output {
            t_ms,
            output,
            value: value.clone(),
        });
    };
    for key in read["keyboard"].as_array().into_iter().flatten() {
        let place = format!("key {} {}", key["scan_code"], key["extended"]);
        if values.changes(place, &key["pressed"], None) {
            push("keyboard".to_owned(), key);
        }
    }
    for event in read["mouse"].as_array().into_iter().flatten() {
        push("mouse".to_owned(), event);
    }
    for (id, device) in read["vjoy"].as_object().into_iter().flatten() {
        for change in device["changes"].as_array().into_iter().flatten() {
            if values.vjoy_changes(id, change) {
                push(format!("vjoy {id}"), change);
            }
        }
    }
    for (slot, report) in read["xbox"].as_object().into_iter().flatten() {
        if values.changes(format!("xbox {slot}"), report, None) {
            push(format!("xbox {slot}"), report);
        }
    }
}
