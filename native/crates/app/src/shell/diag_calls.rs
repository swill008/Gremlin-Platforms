// SPDX-License-Identifier: GPL-3.0-only

//! The control API's diagnostics calls (control API batch 2, `claude/plans/2026-12-19-control-api`
//! CONTRACT-2, study2-diag; spec page 13): `trace.read`, `trace.set`, `trace.controls`,
//! `perf.response`, `perf.latency`, `threads.list`, `program.ping`, `support.bundle`,
//! `updates.status`, `whatsnew.list` and `whatsnew.get`.
//!
//! Every call reads or changes through the owner that already has the job (the tracer, the
//! thread list, the input thread's and the window thread's beats, Save Diagnostics' backend,
//! the update state, the shipped release notes); this file only shapes the JSON. The owners that
//! are not plain data sit behind small ports ([`HealthPort`], [`UpdatesPort`]) so the tests use
//! fakes.
//!
//! Safety classes: all reads are plain. `trace.set` changes the saved Trace tab ticks and
//! numbers only, writes no History entry (13a) and never switches tracing on or off
//! (`trace.on` / `trace.off` stay the owners of that). `perf.latency` presses a made-up input
//! several times, so outside test mode it needs `confirm: true`. `support.bundle` writes one zip
//! into `<data folder>/diagnostics`, never over an existing file, with no profile unless
//! `include_profile` and `confirm: true` (10a). `updates.status` never checks, downloads or
//! installs. `trace.set` and `trace.controls` run on the main thread (the tick hooks reach Qt).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::sync::lock;
use gremlin_core::threads::Registry;
use gremlin_core::trace::{
    self, Kind, Line, Tracer, AXIS_RATE_RANGE, AXIS_RATE_TEXT, MAX_MB_RANGE, MAX_MB_TEXT,
};
use gremlin_core::trace_response::{FREEZE_MS, SLOW_MS};
use gremlin_core::updater::LATEST_RELEASE_URL;
use gremlin_ui::backends::trace::TraceTargets;
use gremlin_ui::diagnostics_window::{DiagnosticsBackend, Plan};
use gremlin_ui::notes;
use gremlin_ui::update::StatusSnapshot;
use gremlin_ui::whats_new;
use serde_json::{json, Map, Value};

use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;
use crate::watchdog::Watchdog;

/// `trace.read`'s default and largest page.
const READ_DEFAULT: usize = 500;
/// The same as the Trace tab's ring.
const READ_MAX: usize = trace::MAX_LINES;
/// How long `program.ping` waits for the main thread when it is not told.
const PING_DEFAULT_S: f64 = 2.0;
/// How many Window-event lines `program.ping` shows.
const STALL_LINES: usize = 20;
/// `perf.latency`: rounds by default, at most, and how long one round waits for an output.
const ROUNDS_DEFAULT: u64 = 5;
const ROUNDS_MAX: u64 = 20;
const ROUND_LIMIT: Duration = Duration::from_millis(500);
/// How long the input thread gets to finish what a simulated input started.
const SETTLE_LIMIT: Duration = Duration::from_secs(2);
/// `whatsnew.list`'s default and largest page.
const NOTES_DEFAULT: usize = 20;
const NOTES_MAX: usize = 200;

/// The trace points `trace.read` can filter on.
const POINTS: [&str; 12] = [
    trace::RAW,
    trace::WIRING,
    trace::OUTPUT,
    trace::BLOCKED,
    trace::EVENT,
    trace::HIDHIDE,
    trace::SCREEN_SAVER,
    trace::OSC,
    trace::WINDOW,
    trace::TIMING,
    trace::RESPONSE,
    trace::OUT_OF_STEP,
];

// --- the ports ---------------------------------------------------------------------------------

/// The input thread's heartbeat.
pub(crate) struct InputBeat {
    pub running: bool,
    /// Time since its latest beat (zero when not running).
    pub silent: Duration,
}

/// The two threads' beats (`threads.list`, `program.ping`).
pub(crate) trait HealthPort: Send + Sync {
    /// `None` when the program has no input thread.
    fn input(&self) -> Option<InputBeat>;
    /// Time since the window thread's latest beat; `None` before the watchdog exists.
    fn window_silent(&self) -> Option<Duration>;
    /// The "Log When Not Responding" thread runs.
    fn watchdog_running(&self) -> bool;
    /// The input thread ran a no-op within `limit`.
    fn input_answers(&self, limit: Duration) -> bool;
    /// Driver events dropped because the input thread's queue was full (or none was installed).
    fn dropped_events(&self) -> u64;
}

/// The real beats: the engine's input thread and the watchdog's window beat.
pub(crate) struct ProgramHealth {
    engine: Arc<Engine>,
    watchdog: Option<Arc<Watchdog>>,
}

impl HealthPort for ProgramHealth {
    fn input(&self) -> Option<InputBeat> {
        let beat = self.engine.input_heartbeat();
        Some(InputBeat {
            running: beat.is_running(),
            silent: beat.silent_for(),
        })
    }

    fn window_silent(&self) -> Option<Duration> {
        self.watchdog.as_ref().map(|w| w.main_silent_for())
    }

    fn watchdog_running(&self) -> bool {
        self.watchdog.as_ref().is_some_and(|w| w.running())
    }

    fn input_answers(&self, limit: Duration) -> bool {
        self.engine.settle_input(limit)
    }

    fn dropped_events(&self) -> u64 {
        self.engine.dropped_events()
    }
}

/// What the program knows of updates, read without asking anyone (never a check).
pub(crate) struct UpdateFacts {
    pub version: String,
    pub install_kind: String,
    pub offline: bool,
    pub check_on_start: bool,
    pub skipped_version: String,
    pub last_run_version: String,
    /// `(update-pending-version, update-pending-setup)`.
    pub pending: (String, String),
    pub feed: String,
    pub updates_dir: String,
    /// The Update window's published state; `None` before the model exists.
    pub window: Option<StatusSnapshot>,
    /// The releases this session's checks found: version and date.
    pub found: Vec<(String, Option<String>)>,
}

/// The update state.
pub(crate) trait UpdatesPort: Send + Sync {
    /// `None` when the program has no update backend.
    fn facts(&self) -> Option<UpdateFacts>;
}

/// The real update state: the installed backend and what the Update model published.
struct ProgramUpdates;

impl UpdatesPort for ProgramUpdates {
    fn facts(&self) -> Option<UpdateFacts> {
        let backend = gremlin_ui::update::backend()?;
        Some(UpdateFacts {
            version: backend.running_version(),
            install_kind: backend.install_kind(),
            offline: backend.offline(),
            check_on_start: backend.check_for_updates(),
            skipped_version: backend.skipped_version(),
            last_run_version: backend.last_run_version(),
            pending: backend.pending(),
            feed: backend.feed_url(),
            updates_dir: backend.updates_dir().display().to_string(),
            window: gremlin_ui::update::status_snapshot(),
            found: gremlin_ui::update::found_releases()
                .into_iter()
                .map(|r| (r.version, r.date))
                .collect(),
        })
    }
}

/// The Save Diagnostics backend, looked up when a call runs (the program installs it at start).
pub(crate) type BundleSource = Arc<dyn Fn() -> Option<Arc<dyn DiagnosticsBackend>> + Send + Sync>;

/// What the calls read from the program. A part that is `None` answers `not_ready`.
pub(crate) struct Parts {
    pub tracer: Tracer,
    pub targets: Option<Arc<dyn TraceTargets>>,
    pub health: Option<Arc<dyn HealthPort>>,
    pub engine: Option<Arc<Engine>>,
    pub threads: &'static Registry,
    pub bundle: BundleSource,
    pub updates: Arc<dyn UpdatesPort>,
    /// The shipped `release-notes` folder.
    pub notes_dir: PathBuf,
    /// The running version.
    pub version: String,
    /// The versions the "Updated" banner covered at start-up (`None`: not decided yet).
    pub banner: Arc<dyn Fn() -> Option<Vec<String>> + Send + Sync>,
    /// The program's data folder (`support.bundle` writes in its `diagnostics` folder).
    pub data_dir: PathBuf,
    /// The user's home (the test home in test mode): test mode writes only below it.
    pub home: PathBuf,
    pub test_mode: bool,
}

impl Parts {
    /// The program's pieces.
    #[allow(
        clippy::too_many_arguments,
        reason = "the program's own pieces, each from a different owner"
    )]
    pub(crate) fn program(
        engine: Arc<Engine>,
        devices: Option<Arc<DeviceList>>,
        watchdog: Option<Arc<Watchdog>>,
        root: &Path,
        version: &str,
        data_dir: PathBuf,
        home: PathBuf,
        test_mode: bool,
    ) -> Self {
        let targets = devices.map(|devices| {
            Arc::new(crate::trace_targets::ProgramTraceTargets::new(
                devices, &engine,
            )) as Arc<dyn TraceTargets>
        });
        Self {
            tracer: trace::global().clone(),
            targets,
            health: Some(Arc::new(ProgramHealth {
                engine: Arc::clone(&engine),
                watchdog,
            })),
            engine: Some(engine),
            threads: gremlin_core::threads::global(),
            bundle: Arc::new(gremlin_ui::diagnostics_model::installed_backend),
            updates: Arc::new(ProgramUpdates),
            notes_dir: root.join("release-notes"),
            version: version.to_owned(),
            banner: Arc::new(whats_new::banner_snapshot),
            data_dir,
            home,
            test_mode,
        }
    }
}

// --- registering -------------------------------------------------------------------------------

/// Registers the diagnostics calls (called by the shell with the other calls, in the normal
/// program and in test mode).
#[allow(
    clippy::cast_precision_loss,
    reason = "ring and range sizes, small whole numbers"
)]
pub(crate) fn register(api: &Arc<ControlApi>, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               run: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        let handler: Handler = Arc::new(move |args| run(&parts, args));
        api.register(name, spec, handler);
    };
    let text = |help: &str| Arg::new(ArgType::Str).help(help);
    add(
        "trace.read",
        CallSpec::new(
            "The Trace tab's lines {after?, points?, find?, warnings?, limit?}: each has a \
             running number n; read on with after = the answer's next. Works with tracing off \
             (the ring may still hold lines); the answer says tracing.",
        )
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only lines numbered after this (the last answer's next).")
                .min(0.0),
        )
        .arg(
            "points",
            Arg::new(ArgType::List)
                .help("Only these points: RAW, WIRING, OUTPUT, BLOCKED, EVENT, HIDHIDE, SCREEN SAVER, OSC, WINDOW, TIMING, RESPONSE, OUT OF STEP."),
        )
        .arg("find", text("Only lines holding this text (any case)."))
        .arg(
            "warnings",
            Arg::new(ArgType::Bool).help("true: only warning lines."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many lines (default 500).")
                .min(1.0)
                .max(READ_MAX as f64),
        ),
        trace_read,
    );
    add(
        "trace.controls",
        CallSpec::new(
            "What the Trace tab shows {device?}: each connected device with its controls, \
             where each goes, and what is ticked; the rows; the file's size and rate settings.",
        )
        .main_thread()
        .reads()
        .arg(
            "device",
            text("One device's id (guid); none: every device."),
        ),
        trace_controls,
    );
    add(
        "trace.set",
        CallSpec::new(
            "Changes the Trace tab's ticks and numbers {devices?, controls?, oos?, rows?, \
             max_mb?, axis_rate?, keep_on?}; checked first, then applied; answers like \
             trace.controls. Saved with the settings; no History entry; tracing itself stays \
             with trace.on / trace.off. keep_on changes whether tracing starts with the program.",
        )
        .main_thread()
        .arg(
            "devices",
            Arg::new(ArgType::Object).help("{\"<guid>\": true|false}: every control of a device."),
        )
        .arg(
            "controls",
            Arg::new(ArgType::List).help(
                "[{device, kind: axis|button|hat, id, on}], ids as the Trace tab lists them.",
            ),
        )
        .arg(
            "oos",
            Arg::new(ArgType::Object).help("{\"<guid>\": true|false}: the Out of step check."),
        )
        .arg(
            "rows",
            Arg::new(ArgType::Object)
                .help("{\"window\": true, \"response-times/devices\": false, ...} (trace.status lists the names)."),
        )
        .arg(
            "max_mb",
            Arg::new(ArgType::Float).help("The file's largest size, 1 to 1000 MB (whole)."),
        )
        .arg(
            "axis_rate",
            Arg::new(ArgType::Float).help("Axis lines per second per axis, 0.1 to 50."),
        )
        .arg(
            "keep_on",
            Arg::new(ArgType::Bool).help("Keep tracing on across starts."),
        ),
        trace_set,
    );
    add(
        "perf.response",
        CallSpec::new(
            "The Response Times lines as data {after?, limit?}: how long windows, device maps, \
             profile loads and saves, Run start and device steps took (a step of slow_ms or more \
             is a line), and freezes of the window. Measured only while tracing is on and a \
             response-times part is ticked (trace.set rows); the answer says measuring. For \
             press-to-output delay see perf.latency.",
        )
        .reads()
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only lines numbered after this.")
                .min(0.0),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many lines (default 500).")
                .min(1.0)
                .max(READ_MAX as f64),
        ),
        perf_response,
    );
    add(
        "threads.list",
        CallSpec::new(
            "The program's threads and timers now, and the input thread's and the window \
             thread's heartbeats (silent_ms) and how many driver events the input queue dropped \
             (dropped_events). Queue depth and other threads' beats are not kept.",
        )
        .reads(),
        threads_list,
    );
    add(
        "updates.status",
        CallSpec::new(
            "The update state without asking anyone: version, install kind, offline, the \
             Update window's phase, the offered version, what a check found this session. Never \
             checks, downloads or installs.",
        )
        .reads(),
        updates_status,
    );
    add(
        "whatsnew.list",
        CallSpec::new(
            "The release notes versions, newest first {limit?, offset?}: shipped notes files \
             plus newer releases a check found.",
        )
        .reads()
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many (default 20).")
                .min(1.0)
                .max(NOTES_MAX as f64),
        )
        .arg(
            "offset",
            Arg::new(ArgType::Int).help("Skip this many.").min(0.0),
        ),
        whatsnew_list,
    );
    add(
        "whatsnew.get",
        CallSpec::new("One version's release notes {version, html?}: the Markdown text, or HTML.")
            .reads()
            .arg("version", text("The version, e.g. 2.0.6.").required())
            .arg(
                "html",
                Arg::new(ArgType::Bool).help("true: also the notes as HTML."),
            ),
        whatsnew_get,
    );
    register_waiting(api, &parts);
}

/// The calls that wait (`program.ping`, `perf.latency`, `support.bundle`): they take the API
/// for their hop to the main thread.
#[allow(
    clippy::cast_precision_loss,
    reason = "round counts, small whole numbers"
)]
fn register_waiting(api: &Arc<ControlApi>, parts: &Arc<Parts>) {
    use gremlin_core::control::LONG_TIMEOUT;
    let weak = Arc::downgrade(api);
    {
        let (parts, weak) = (Arc::clone(parts), weak.clone());
        api.register(
            "program.ping",
            CallSpec::new(
                "Tells a busy program from a dead API {timeout_s?}: the main thread and the \
                 input thread each answer a no-op (ms) or are reported not answered after the \
                 limit; the window thread's beat; recent stall lines. Never fails for a frozen \
                 program.",
            )
            .waits()
            .reads()
            .arg(
                "timeout_s",
                Arg::new(ArgType::Float)
                    .help("How long to wait for both threads together (default 2).")
                    .min(0.1)
                    .max(10.0),
            ),
            Arc::new(move |args| ping(&parts, &weak, args)),
        );
    }
    {
        let (parts, weak) = (Arc::clone(parts), weak.clone());
        api.register(
            "perf.latency",
            CallSpec::new(
                "Only while a profile runs: the delay from a made-up button press (the \
                 input.simulate path) to the first new entry in the outputs ring {device, id, \
                 count?, confirm?}: min, median, max in ms. It presses and releases the button \
                 count times, so the bindings' real outputs happen: outside test mode it needs \
                 confirm: true. Measures this program only (no device, no Windows driver time).",
            )
            .timeout(LONG_TIMEOUT)
            .arg(
                "device",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The device's id or shown name."),
            )
            .arg(
                "id",
                Arg::new(ArgType::Int)
                    .required()
                    .help("The button's number.")
                    .min(1.0)
                    .max(255.0),
            )
            .arg(
                "count",
                Arg::new(ArgType::Int)
                    .help("Rounds (default 5).")
                    .min(1.0)
                    .max(ROUNDS_MAX as f64),
            )
            .arg("confirm", Arg::new(ArgType::Bool).help("true to go ahead.")),
            Arc::new(move |args| perf_latency(&parts, &weak, args)),
        );
    }
    {
        let parts = Arc::clone(parts);
        api.register(
            "support.bundle",
            CallSpec::new(
                "Saves the Save Diagnostics zip {name?, include_profile?, confirm?} into the \
                 program's data folder, diagnostics subfolder, never over an existing file. No \
                 profile unless include_profile with confirm: true (it is the open profile as \
                 it is now, unsaved changes included). The Windows user name is replaced by \
                 <user>, and the user's folder, the data folder and the Library folder by \
                 <user folder>, <data folder> and <library folder>; nothing else is removed \
                 (settings and logs may hold file names).",
            )
            .waits()
            .timeout(LONG_TIMEOUT)
            .arg(
                "name",
                Arg::new(ArgType::Str)
                    .help("The file name, ending .zip (default: the Save Diagnostics name)."),
            )
            .arg(
                "include_profile",
                Arg::new(ArgType::Bool).help("true: the open profile goes in the zip."),
            )
            .arg(
                "confirm",
                Arg::new(ArgType::Bool).help("true to put the profile in."),
            ),
            Arc::new(move |args| support_bundle(&parts, &weak, args)),
        );
    }
}

fn bad(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn not_ready(what: &str) -> CallError {
    CallError::new(
        format!("{what} isn't ready yet. Wait a moment, then try again."),
        Code::NotReady,
    )
}

fn flag(args: &Map<String, Value>, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool) == Some(true)
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

// --- trace.read / perf.response ----------------------------------------------------------------

fn line_json(n: u64, line: &Line) -> Value {
    json!({
        "n": n,
        "time": line.stamp,
        "control": line.control,
        "point": line.point,
        "detail": line.detail,
        "warning": line.warning,
    })
}

fn limit_of(args: &Map<String, Value>) -> usize {
    args.get("limit")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(READ_DEFAULT)
}

fn trace_read(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let mut points: Vec<String> = Vec::new();
    match args.get("points") {
        None => {}
        Some(Value::Array(list)) => {
            for item in list {
                match item.as_str().filter(|k| POINTS.contains(k)) {
                    Some(point) => points.push(point.to_owned()),
                    None => {
                        return Err(bad(format!(
                            "points: {item} is not one of {}.",
                            POINTS.join(", ")
                        )))
                    }
                }
            }
        }
        Some(_) => return Err(bad("points is a list.")),
    }
    let find = args
        .get("find")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let warnings = flag(args, "warnings");
    let keep = move |line: &Line| {
        (points.is_empty() || points.contains(&line.point))
            && (!warnings || line.warning)
            && (find.is_empty()
                || format!("{} {} {}", line.control, line.point, line.detail)
                    .to_lowercase()
                    .contains(&find))
    };
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let (rows, next, first) = p.tracer.lines_since_where(after, limit_of(args), &keep);
    Ok(json!({
        "tracing": p.tracer.enabled(),
        "lines": rows.iter().map(|(n, l)| line_json(*n, l)).collect::<Vec<_>>(),
        "next": next,
        "first": first,
    }))
}

fn perf_response(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let parts: Vec<&str> = p
        .tracer
        .response_ticked()
        .into_iter()
        .map(|part| part.key())
        .collect();
    let tracing = p.tracer.enabled();
    let measuring = tracing && !parts.is_empty();
    let after = args.get("after").and_then(Value::as_u64).unwrap_or(0);
    let keep = |line: &Line| line.point == trace::RESPONSE;
    let (rows, next, first) = p.tracer.lines_since_where(after, limit_of(args), &keep);
    let mut answer = json!({
        "measuring": measuring,
        "tracing": tracing,
        "parts": parts,
        "slow_ms": SLOW_MS,
        "freeze_ms": FREEZE_MS,
        "steps": rows.iter().map(|(n, l)| line_json(*n, l)).collect::<Vec<_>>(),
        "next": next,
        "first": first,
    });
    if !measuring {
        answer["note"] = json!(
            "Nothing is measured: switch tracing on (trace.on) and tick a response-times part \
             (trace.set rows), so an empty list is not read as fast."
        );
    }
    Ok(answer)
}

// --- trace.controls / trace.set ----------------------------------------------------------------

/// The device's id as text, parsed; the id's own error otherwise.
fn device_key(text: &str) -> Result<trace::DeviceKey, CallError> {
    trace::parse_uuid(text).ok_or_else(|| bad(format!("'{text}' is not a device id (a guid).")))
}

fn id_list(set: &std::collections::BTreeSet<u32>) -> Vec<u32> {
    set.iter().copied().collect()
}

/// One device's entry: its controls with what is ticked and where each goes.
fn device_json(
    tracer: &Tracer,
    targets: &dyn TraceTargets,
    device: &gremlin_ui::trace_window::Device,
) -> Value {
    let key = trace::parse_uuid(&device.uid);
    let ticks = key.map(|k| tracer.device_ticks(k)).unwrap_or_default();
    let goes = targets.targets(&device.uid);
    let to = |kind: &str, id: i32| {
        goes.get(&(kind.to_owned(), id))
            .cloned()
            .unwrap_or_default()
    };
    json!({
        "device": device.uid,
        "name": device.name,
        "connected": true,
        "all": ticks.all,
        "oos": key.is_some_and(|k| tracer.oos_ticked(k)),
        "axes": device.axes.iter().map(|(id, label)| json!({
            "id": id, "label": label,
            "ticked": u32::try_from(*id).is_ok_and(|i| ticks.axis.contains(&i)),
            "goes_to": to("axis", *id),
        })).collect::<Vec<_>>(),
        "buttons": (1..=device.buttons).map(|id| json!({
            "id": id,
            "ticked": u32::try_from(id).is_ok_and(|i| ticks.button.contains(&i)),
            "goes_to": to("button", id),
        })).collect::<Vec<_>>(),
        "hats": (1..=device.hats).map(|id| json!({
            "id": id,
            "ticked": u32::try_from(id).is_ok_and(|i| ticks.hat.contains(&i)),
            "goes_to": to("hat", id),
        })).collect::<Vec<_>>(),
    })
}

/// A device that is ticked but not connected: only its ticks are known.
fn absent_json(tracer: &Tracer, key: trace::DeviceKey) -> Value {
    let ticks = tracer.device_ticks(key);
    json!({
        "device": trace::uuid_text(key),
        "connected": false,
        "all": ticks.all,
        "oos": tracer.oos_ticked(key),
        "ticked": {
            "axis": id_list(&ticks.axis),
            "button": id_list(&ticks.button),
            "hat": id_list(&ticks.hat),
        },
    })
}

/// The `trace.controls` answer for `only` (a device) or every device.
fn controls_answer(p: &Parts, only: Option<trace::DeviceKey>) -> Result<Value, CallError> {
    let targets = p
        .targets
        .as_ref()
        .ok_or_else(|| not_ready("The device list"))?;
    let connected = targets.connected_devices();
    let mut devices: Vec<Value> = Vec::new();
    for device in &connected {
        if only.is_none() || only == trace::parse_uuid(&device.uid) {
            devices.push(device_json(&p.tracer, targets.as_ref(), device));
        }
    }
    if only.is_none() {
        for key in p.tracer.ticked_devices() {
            if !connected
                .iter()
                .any(|d| trace::parse_uuid(&d.uid) == Some(key))
            {
                devices.push(absent_json(&p.tracer, key));
            }
        }
    } else if devices.is_empty() {
        if let Some(key) = only {
            if p.tracer.ticked_devices().contains(&key) {
                devices.push(absent_json(&p.tracer, key));
            } else {
                return Err(CallError::new(
                    "That device isn't connected and has no trace ticks (devices lists them).",
                    Code::NotFound,
                ));
            }
        }
    }
    let rows: Map<String, Value> = p
        .tracer
        .categories()
        .into_iter()
        .map(|c| (c.name, json!(c.ticked)))
        .collect();
    Ok(json!({
        "tracing": p.tracer.enabled(),
        "devices": devices,
        "rows": rows,
        "max_mb": p.tracer.max_mb(),
        "axis_rate": p.tracer.axis_rate(),
        "keep_on": p.tracer.keep_on(),
        "file": p.tracer.file_path().map(|f| f.display().to_string()).unwrap_or_default(),
        "file_size": p.tracer.file_size(),
    }))
}

fn trace_controls(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let only = match args.get("device").and_then(Value::as_str) {
        Some(text) => Some(device_key(text)?),
        None => None,
    };
    controls_answer(p, only)
}

/// `{"<guid>": bool}` checked: every key a device the program knows (connected or ticked).
fn device_flags(
    p: &Parts,
    args: &Map<String, Value>,
    name: &str,
) -> Result<Vec<(trace::DeviceKey, bool)>, CallError> {
    let Some(value) = args.get(name) else {
        return Ok(Vec::new());
    };
    let Some(map) = value.as_object() else {
        return Err(bad(format!(
            "{name} is an object {{\"<guid>\": true|false}}."
        )));
    };
    let mut out = Vec::new();
    for (text, on) in map {
        let key = device_key(text)?;
        let on = on
            .as_bool()
            .ok_or_else(|| bad(format!("{name}: '{text}' is true or false.")))?;
        known_device(p, key, text)?;
        out.push((key, on));
    }
    Ok(out)
}

/// The device is connected or already has ticks; otherwise `not_found`.
fn known_device(p: &Parts, key: trace::DeviceKey, text: &str) -> Result<(), CallError> {
    let connected = p.targets.as_ref().is_some_and(|t| {
        t.connected_devices()
            .iter()
            .any(|d| trace::parse_uuid(&d.uid) == Some(key))
    });
    if connected || p.tracer.ticked_devices().contains(&key) {
        Ok(())
    } else {
        Err(CallError::new(
            format!("No device {text} is connected (trace.controls lists them)."),
            Code::NotFound,
        ))
    }
}

fn kind_of(text: &str) -> Option<Kind> {
    match text {
        "axis" => Some(Kind::Axis),
        "button" => Some(Kind::Button),
        "hat" => Some(Kind::Hat),
        _ => None,
    }
}

fn trace_set(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    // Everything is checked before anything is applied.
    let devices = device_flags(p, args, "devices")?;
    let oos = device_flags(p, args, "oos")?;
    let mut controls: Vec<(trace::DeviceKey, Kind, u32, bool)> = Vec::new();
    match args.get("controls") {
        None => {}
        Some(Value::Array(list)) => {
            for item in list {
                let device = item
                    .get("device")
                    .and_then(Value::as_str)
                    .ok_or_else(|| bad("controls: each has a device (guid)."))?;
                let key = device_key(device)?;
                known_device(p, key, device)?;
                let kind = item
                    .get("kind")
                    .and_then(Value::as_str)
                    .and_then(kind_of)
                    .ok_or_else(|| bad("controls: kind is axis, button or hat."))?;
                let id = item
                    .get("id")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or_else(|| bad("controls: id is a whole number."))?;
                let on = item
                    .get("on")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| bad("controls: on is true or false."))?;
                controls.push((key, kind, id, on));
            }
        }
        Some(_) => return Err(bad("controls is a list.")),
    }
    let mut rows: Vec<(String, bool)> = Vec::new();
    match args.get("rows") {
        None => {}
        Some(Value::Object(map)) => {
            let known: Vec<String> = p.tracer.categories().into_iter().map(|c| c.name).collect();
            for (name, on) in map {
                if !known.contains(name) {
                    return Err(bad(format!(
                        "There's no trace row '{name}'. Choose one of: {}.",
                        known.join(", ")
                    )));
                }
                let on = on
                    .as_bool()
                    .ok_or_else(|| bad(format!("rows: '{name}' is true or false.")))?;
                rows.push((name.clone(), on));
            }
        }
        Some(_) => return Err(bad("rows is an object.")),
    }
    let max_mb = args.get("max_mb").and_then(Value::as_f64);
    if let Some(mb) = max_mb {
        let (low, high) = MAX_MB_RANGE;
        if mb.fract() != 0.0 || mb < f64::from(low) || mb > f64::from(high) {
            return Err(bad(MAX_MB_TEXT));
        }
    }
    let axis_rate = args.get("axis_rate").and_then(Value::as_f64);
    if let Some(rate) = axis_rate {
        let (low, high) = AXIS_RATE_RANGE;
        if rate < low || rate > high {
            return Err(bad(AXIS_RATE_TEXT));
        }
    }
    // Applied in the order devices, controls, oos, rows, numbers, keep_on.
    for (key, on) in &devices {
        p.tracer.set_device(*key, *on);
    }
    for (key, kind, id, on) in &controls {
        p.tracer.set_tick(*key, *kind, *id, *on);
    }
    for (key, on) in &oos {
        p.tracer.set_oos(*key, *on);
    }
    for (name, on) in &rows {
        p.tracer.set_category(name, *on);
    }
    if let Some(mb) = max_mb {
        let why = p.tracer.set_max_mb(mb);
        if !why.is_empty() {
            return Err(bad(why));
        }
    }
    if let Some(rate) = axis_rate {
        let why = p.tracer.set_axis_rate(rate);
        if !why.is_empty() {
            return Err(bad(why));
        }
    }
    if let Some(on) = args.get("keep_on").and_then(Value::as_bool) {
        p.tracer.set_keep_on(on);
    }
    controls_answer(p, None)
}

// --- threads.list / program.ping ---------------------------------------------------------------

fn threads_list(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let list = p.threads.list();
    let input = p.health.as_ref().and_then(|h| h.input());
    let window = p.health.as_ref().and_then(|h| h.window_silent());
    Ok(json!({
        "threads": list.iter().map(|t| json!({
            "name": t.name,
            "kind": if t.timer { "timer" } else { "thread" },
            "alive": t.alive,
        })).collect::<Vec<_>>(),
        "count": list.len(),
        "started_total": p.threads.started().saturating_sub(1),
        "input": input.map_or(Value::Null, |i| json!({
            "running": i.running,
            "silent_ms": ms(i.silent),
            "dropped_events": p.health.as_ref().map_or(0, |h| h.dropped_events()),
        })),
        "window": json!({"silent_ms": window.map(ms)}),
        "watchdog": json!({"running": p.health.as_ref().is_some_and(|h| h.watchdog_running())}),
        "not_kept": ["queue depth", "other threads' beats", "thread stacks"],
    }))
}

fn ping(p: &Parts, api: &Weak<ControlApi>, args: &Map<String, Value>) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let limit = Duration::from_secs_f64(
        args.get("timeout_s")
            .and_then(Value::as_f64)
            .unwrap_or(PING_DEFAULT_S),
    );
    let clock = api.clock();
    let started = clock.monotonic();
    let elapsed = || clock.monotonic().saturating_sub(started);
    // The window thread: a no-op on the main thread. A time-out is the answer, not an error.
    let hop: Handler = Arc::new(|_| Ok(Value::Null));
    let main = match api.on_main("program.ping", hop, Map::new(), limit) {
        Ok(_) => json!({"answered": true, "ms": ms(elapsed())}),
        Err(error) => json!({
            "answered": false,
            "waited_ms": ms(elapsed()),
            "why": error.text,
        }),
    };
    let mid = clock.monotonic();
    // The main thread's wait and the input check share the one limit.
    let left = limit.saturating_sub(elapsed());
    let input = p.health.as_ref().and_then(|h| h.input()).map(|beat| {
        if !beat.running {
            return json!({"running": false, "answered": false});
        }
        let answered = p.health.as_ref().is_some_and(|h| h.input_answers(left));
        json!({
            "running": true,
            "answered": answered,
            "ms": ms(clock.monotonic().saturating_sub(mid)),
            "silent_ms": ms(beat.silent),
        })
    });
    let stalls: Vec<String> = p
        .tracer
        .recent_lines()
        .into_iter()
        .filter(|l| l.contains("Main window") || l.contains("Input thread"))
        .collect();
    let stalls = &stalls[stalls.len().saturating_sub(STALL_LINES)..];
    Ok(json!({
        "ok": true,
        "api_ms": 0,
        "main": main,
        "input": input,
        "window_silent_ms": p.health.as_ref().and_then(|h| h.window_silent()).map(ms),
        "watchdog": {"running": p.health.as_ref().is_some_and(|h| h.watchdog_running())},
        "recent_stalls": stalls,
        "stacks": "Not kept in memory; the system log has them under its \"Not responding for N s. \
                   Where every thread is:\" line: log {which: \"system\", lines: 2000} reads the latest.",
    }))
}

// --- perf.latency ------------------------------------------------------------------------------

fn perf_latency(
    p: &Parts,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let engine = p.engine.as_ref().ok_or_else(|| not_ready("The engine"))?;
    if !engine.run_active() {
        return Err(CallError::new(
            "No profile is running: start the Run first (perf.latency measures a running profile).",
            Code::NotReady,
        ));
    }
    if !p.test_mode && !flag(args, "confirm") {
        return Err(CallError::new(
            "This presses and releases a button of a plugged-in device several times, so the \
             bindings' real outputs happen. Call again with confirm: true.",
            Code::Refused,
        ));
    }
    let rounds = args
        .get("count")
        .and_then(Value::as_u64)
        .unwrap_or(ROUNDS_DEFAULT);
    let mut simulate = Map::new();
    simulate.insert(
        "device".into(),
        args.get("device").cloned().unwrap_or(Value::Null),
    );
    simulate.insert("kind".into(), json!("button"));
    simulate.insert("id".into(), args.get("id").cloned().unwrap_or(Value::Null));
    let budget = api.time_left(gremlin_core::control::LONG_TIMEOUT);
    let done = measure(
        engine.as_ref(),
        &simulate,
        rounds,
        budget,
        (ROUND_LIMIT, SETTLE_LIMIT),
    )?;
    let mut samples = done.samples;
    let missed = done.missed;
    samples.sort_by(f64::total_cmp);
    let round3 = |x: f64| (x * 1000.0).round() / 1000.0;
    let median = match samples.len() {
        0 => None,
        n if n % 2 == 1 => Some(samples[n / 2]),
        n => Some((samples[n / 2 - 1] + samples[n / 2]) / 2.0),
    };
    Ok(json!({
        "rounds": done.rounds,
        "asked": rounds,
        "stopped_early": done.stopped_early,
        "answered": samples.len(),
        "missed": missed,
        "min_ms": samples.first().map(|x| round3(*x)),
        "median_ms": median.map(round3),
        "max_ms": samples.last().map(|x| round3(*x)),
        "samples_ms": samples.iter().map(|x| round3(*x)).collect::<Vec<_>>(),
        "enabled_now": done.enabled_now,
        "method": "Real time (monotonic clock) from just before the simulated button press enters at the \
                   input module layer (input.simulate) until the first new entry is in the \
                   outputs ring (outputs.recent). Includes the input thread's handling; leaves \
                   out the device, the Windows driver and the receiving program.",
        "note": if done.stopped_early {
            json!("Stopped before the rounds asked for were done: the call's time limit is near (the button was let go).")
        } else if missed > 0 {
            json!("A missed round had no output within 0.5 s: the button may have no binding that writes an output.")
        } else {
            Value::Null
        },
    }))
}

/// What `perf.latency` presses and reads: the engine (a fake in the tests).
trait LatencyPort {
    /// A simulated input.
    fn simulate(&self, args: &Map<String, Value>) -> Result<(), CallError>;
    /// The outputs ring after `after` (the engine's `live_recent_outputs`).
    fn outputs(&self, after: Option<u64>, limit: usize) -> Value;
    /// Lets the input thread finish what was started, for at most `limit`.
    fn settle(&self, limit: Duration);
}

impl LatencyPort for Engine {
    fn simulate(&self, args: &Map<String, Value>) -> Result<(), CallError> {
        self.live_simulate(args).map(|_| ())
    }

    fn outputs(&self, after: Option<u64>, limit: usize) -> Value {
        self.live_recent_outputs(after, limit, &[], false)
    }

    fn settle(&self, limit: Duration) {
        self.settle_input(limit);
    }
}

/// What the rounds found.
struct Measured {
    samples: Vec<f64>,
    missed: u64,
    /// Rounds that ran to the end.
    rounds: u64,
    stopped_early: bool,
    enabled_now: bool,
}

/// Runs up to `rounds` press/release rounds (`base` names the button) within `budget`: a round
/// starts only while its worst case (`limits`: the wait for an output, then the settle) still
/// fits, so the call ends inside its own time limit. A press is always followed by its release,
/// whatever happened to the press or the wait.
fn measure(
    port: &dyn LatencyPort,
    base: &Map<String, Value>,
    rounds: u64,
    budget: Duration,
    limits: (Duration, Duration),
) -> Result<Measured, CallError> {
    let (round_limit, settle_limit) = limits;
    let clock = gremlin_core::clock::program();
    let begun = clock.monotonic();
    let mut simulate = base.clone();
    // The ring switches on at the first read; the cursor starts at what is there now.
    let first = port.outputs(None, 1);
    let enabled_now = first["enabled_now"] == json!(true);
    let mut cursor = first["next"].as_u64().unwrap_or(0);
    let mut found = Measured {
        samples: Vec::new(),
        missed: 0,
        rounds: 0,
        stopped_early: false,
        enabled_now,
    };
    for _ in 0..rounds {
        let left = budget.saturating_sub(clock.monotonic().saturating_sub(begun));
        if left < round_limit + settle_limit {
            found.stopped_early = true;
            break;
        }
        simulate.insert("value".into(), json!(true));
        let sent = clock.monotonic();
        let pressed = port.simulate(&simulate);
        let took = if pressed.is_ok() {
            wait_for_output(port, &mut cursor, sent, round_limit)
        } else {
            None
        };
        // Let go and let the program finish, so the next round starts quiet.
        simulate.insert("value".into(), json!(false));
        let released = port.simulate(&simulate);
        port.settle(settle_limit);
        let drain = port.outputs(Some(cursor), 500);
        cursor = drain["next"].as_u64().unwrap_or(cursor);
        pressed?;
        released?;
        match took {
            Some(took) => found.samples.push(took.as_secs_f64() * 1000.0),
            None => found.missed += 1,
        }
        found.rounds += 1;
    }
    Ok(found)
}

/// Polls the outputs ring until it holds an entry after `cursor`; the time since `sent`, or
/// `None` after `limit`. `cursor` moves to what was read.
fn wait_for_output(
    port: &dyn LatencyPort,
    cursor: &mut u64,
    sent: Duration,
    limit: Duration,
) -> Option<Duration> {
    let clock = gremlin_core::clock::program();
    let elapsed = || clock.monotonic().saturating_sub(sent);
    loop {
        let read = port.outputs(Some(*cursor), 50);
        let found = read["entries"].as_array().is_some_and(|e| !e.is_empty());
        if found {
            let took = elapsed();
            *cursor = read["next"].as_u64().unwrap_or(*cursor);
            return Some(took);
        }
        if elapsed() >= limit {
            return None;
        }
        clock.sleep(Duration::from_micros(200));
    }
}

// --- support.bundle ----------------------------------------------------------------------------

/// A file name for the zip: only a name (no folder), ending `.zip`, no control characters or
/// characters Windows refuses, no name Windows keeps for a device (`CON.zip`, `nul.zip`), no
/// stem ending in a dot or space (Windows drops them, so the file would not get this name).
fn zip_name(name: &str) -> Result<(), CallError> {
    let stem = name
        .get(..name.len().saturating_sub(".zip".len()))
        .unwrap_or_default();
    let plain = !name.is_empty()
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
        && !stem.is_empty()
        && !stem.ends_with(['.', ' '])
        && !gremlin_core::stores::is_reserved_file_name(name)
        && name != "."
        && name != "..";
    if !plain || !name.to_lowercase().ends_with(".zip") {
        return Err(bad(
            "name is a file name ending .zip, without a folder, control characters, a trailing \
             dot or space, or a name Windows keeps (CON, NUL, COM1 ...); the zip goes into the \
             data folder's diagnostics folder.",
        ));
    }
    Ok(())
}

/// Makes the file `dest` as a new, empty file so the name is ours: `create_new` refuses a file
/// that appeared since the check (nothing is ever written over).
fn reserve_new(dest: &Path) -> Result<(), CallError> {
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)
    {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(CallError::new(
            format!(
                "{} already exists; support.bundle never writes over a file (give another name).",
                dest.display()
            ),
            Code::Refused,
        )),
        Err(e) => Err(CallError::failed(format!(
            "Could not make {}: {e}",
            dest.display()
        ))),
    }
}

fn support_bundle(
    p: &Parts,
    api: &Weak<ControlApi>,
    args: &Map<String, Value>,
) -> Result<Value, CallError> {
    let api = api.upgrade().ok_or_else(|| not_ready("The control API"))?;
    let backend = (p.bundle)().ok_or_else(|| not_ready("Save Diagnostics"))?;
    let include_profile = flag(args, "include_profile");
    if include_profile && !flag(args, "confirm") {
        return Err(CallError::new(
            "The zip would hold the open profile (as it is now, unsaved changes included), \
             which is your work and often shared in a bug report. Call again with confirm: true, \
             or leave include_profile out.",
            Code::Refused,
        ));
    }
    let folder = p.data_dir.join("diagnostics");
    if p.test_mode && !folder.starts_with(&p.home) {
        return Err(CallError::new(
            "In test mode the zip is written only below the test home.",
            Code::Refused,
        ));
    }
    let name = match args.get("name").and_then(Value::as_str) {
        Some(name) => {
            zip_name(name)?;
            name.to_owned()
        }
        None => Path::new(&backend.default_file())
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("diagnostics.zip")
            .to_owned(),
    };
    let dest = folder.join(&name);
    if dest.exists() {
        return Err(CallError::new(
            format!(
                "{} already exists; support.bundle never writes over a file (give another name).",
                dest.display()
            ),
            Code::Refused,
        ));
    }
    // What the zip holds is read on the main thread (the open profile and the window state).
    let slot: Arc<Mutex<Option<Plan>>> = Arc::new(Mutex::new(None));
    let hop: Handler = {
        let (slot, backend) = (Arc::clone(&slot), Arc::clone(&backend));
        Arc::new(move |_| match backend.collect(include_profile) {
            Some(plan) => {
                *lock(&slot) = Some(plan);
                Ok(Value::Null)
            }
            None => Err(CallError::failed(
                "Diagnostics: collecting the facts failed.",
            )),
        })
    };
    let left = api.time_left(gremlin_core::control::DEFAULT_TIMEOUT);
    api.on_main("support.bundle", hop, Map::new(), left)?;
    let plan = lock(&slot)
        .take()
        .ok_or_else(|| CallError::failed("Diagnostics: nothing was collected."))?;
    let files = zip_files(&plan);
    let profile_included = plan_has_profile(&plan);
    let shown = dest.display().to_string();
    // The folder is made only now that there is something to put in it.
    std::fs::create_dir_all(&folder)
        .map_err(|e| CallError::failed(format!("Could not make {}: {e}", folder.display())))?;
    reserve_new(&dest)?;
    let saved = backend.save(plan, &shown);
    if !matches!(saved, Some((true, _))) {
        // Nothing was written: the empty file this call made goes again.
        let _ = std::fs::remove_file(&dest);
    }
    match saved {
        Some((true, text)) => Ok(json!({
            "path": shown,
            "bytes": std::fs::metadata(&dest).map_or(0, |m| m.len()),
            "files": files,
            "profile_included": profile_included,
            "profile": if profile_included { json!("open, with unsaved changes") } else { Value::Null },
            "scrubbed": "The Windows user name is replaced by <user>, and the user's folder, the data folder and the Library folder by <user folder>, <data folder> and <library folder>; nothing else is removed.",
            "text": text,
        })),
        Some((false, text)) => Err(CallError::failed(text)),
        None => Err(CallError::failed(backend.failure_text(&shown))),
    }
}

/// The entry names of the zip a plan makes, text and binary (the .gmap exports and window
/// pictures); empty for a plan this program did not make.
fn zip_files(plan: &Plan) -> Vec<String> {
    let Some(zip) = plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>() else {
        return Vec::new();
    };
    let mut names: Vec<String> =
        gremlin_os_win::diagnostics::entries(zip, gremlin_os_win::diagnostics::MAX_LOG_BYTES)
            .map(|entries| entries.into_iter().map(|(name, _)| name).collect())
            .unwrap_or_default();
    names.extend(
        gremlin_os_win::diagnostics::binary_entries(zip)
            .into_iter()
            .map(|(name, _)| name),
    );
    names
}

fn plan_has_profile(plan: &Plan) -> bool {
    plan.downcast_ref::<gremlin_os_win::diagnostics::Plan>()
        .is_some_and(|zip| zip.profile_text.is_some())
}

// --- updates.status ----------------------------------------------------------------------------

fn updates_status(p: &Parts, _args: &Map<String, Value>) -> Result<Value, CallError> {
    let facts = p
        .updates
        .facts()
        .ok_or_else(|| not_ready("The update state"))?;
    let window = facts.window.unwrap_or_default();
    let phase = if window.phase.is_empty() {
        "idle".to_owned()
    } else {
        window.phase.clone()
    };
    let newer = whats_new::version_key(&window.latest_version)
        .zip(whats_new::version_key(&facts.version))
        .is_some_and(|(latest, running)| latest > running);
    let (pending_version, pending_setup) = facts.pending;
    let custom_feed = !facts.feed.is_empty() && facts.feed != LATEST_RELEASE_URL;
    Ok(json!({
        "version": facts.version,
        "install_kind": facts.install_kind,
        "offline": facts.offline,
        "check_on_start": facts.check_on_start,
        "skipped_version": facts.skipped_version,
        "last_run_version": facts.last_run_version,
        "phase": phase,
        "latest_version": window.latest_version,
        "newer": newer,
        "can_install": window.can_install,
        "download": {
            "received": window.received,
            "total": if window.total > 0 { json!(window.total) } else { Value::Null },
        },
        "pending": if pending_version.is_empty() {
            Value::Null
        } else {
            json!({"version": pending_version, "setup": pending_setup})
        },
        "failed": if window.failed_version.is_empty() {
            Value::Null
        } else {
            json!({"version": window.failed_version})
        },
        "error": window.error,
        "found": facts.found.iter().map(|(version, date)| json!({
            "version": version, "date": date.clone().unwrap_or_default(),
        })).collect::<Vec<_>>(),
        "feed": if custom_feed { "custom" } else { "default" },
        "updates_dir": facts.updates_dir,
        "not_provided": ["updates.check", "updates.download", "updates.install"],
    }))
}

// --- whatsnew.list / whatsnew.get --------------------------------------------------------------

/// Every listed version, newest first: the shipped notes files and the newer releases a check
/// found (a found release wins when both exist).
fn notes_versions(p: &Parts) -> Vec<(String, Option<gremlin_core::updater::FoundRelease>)> {
    let found = gremlin_ui::update::found_releases();
    let mut all: Vec<(String, Option<gremlin_core::updater::FoundRelease>)> = found
        .into_iter()
        .map(|r| (r.version.clone(), Some(r)))
        .collect();
    for version in whats_new::available_versions(&p.notes_dir) {
        if !all.iter().any(|(v, _)| *v == version) {
            all.push((version, None));
        }
    }
    all.sort_by_key(|(v, _)| std::cmp::Reverse(whats_new::version_key(v)));
    all
}

fn whatsnew_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let all = notes_versions(p);
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(NOTES_DEFAULT);
    let offset = args
        .get("offset")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0);
    let running = whats_new::version_key(&p.version);
    let shipped_list = whats_new::available_versions(&p.notes_dir);
    let rows: Vec<Value> = all
        .iter()
        .enumerate()
        .skip(offset)
        .take(limit)
        .map(|(index, (version, found))| {
            let shipped = shipped_list.contains(version);
            let date = match found {
                Some(release) => release.date.clone(),
                None => {
                    notes::released_date(&whats_new::read_notes(&p.notes_dir, version), version)
                }
            };
            json!({
                "version": version,
                "date": date.unwrap_or_default(),
                "latest": index == 0,
                "installed": *version == p.version,
                "newer_found": found.is_some()
                    && whats_new::version_key(version).is_some_and(|k| Some(&k) > running.as_ref()),
                "has_notes": shipped || found.as_ref().is_some_and(|r| !r.notes.is_empty()),
            })
        })
        .collect();
    let banner = (p.banner)().unwrap_or_default();
    Ok(json!({
        "current": p.version,
        "versions": rows,
        "total": all.len(),
        "banner": {"shown": !banner.is_empty(), "versions": banner},
    }))
}

fn whatsnew_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let version = args
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if whats_new::version_key(version).is_none() {
        return Err(bad("version is dotted numbers, e.g. 2.0.6."));
    }
    let found = gremlin_ui::update::found_releases()
        .into_iter()
        .find(|r| r.version == version);
    let shipped = whats_new::available_versions(&p.notes_dir).contains(&version.to_owned());
    let (text, date) = match (found, shipped) {
        (Some(release), _) => (release.notes.clone(), release.date.clone()),
        (None, true) => {
            let text = whats_new::read_notes(&p.notes_dir, version);
            let date = notes::released_date(&text, version);
            (text, date)
        }
        (None, false) => {
            return Err(CallError::new(
                format!("There are no release notes for {version} (whatsnew.list lists them)."),
                Code::NotFound,
            ))
        }
    };
    let mut answer = json!({
        "version": version,
        "date": date.unwrap_or_default(),
        "text": text,
    });
    if flag(args, "html") {
        answer["html"] = json!(notes::version_html(&text, version));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests;
