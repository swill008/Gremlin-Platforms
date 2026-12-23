// SPDX-License-Identifier: GPL-3.0-only

//! Response Times (01 S179a, gripe 16): how long windows, maps and files take to open, a
//! permanent row of the Trace tab (point RESPONSE).
//!
//! A step is one call the user waits for. Each declares itself in [`STEPS`], the ONE list
//! (a guard test fails when a `timed("...")` call, a QML `responseBegin("...")` or the list
//! disagree). [`timed`] measures a call with two clock reads; a step of [`SLOW_MS`] or more
//! writes one line with its parts under it (the steps it contains, added up by name, and
//! what no step covered), in the Trace tab and `trace.log`.
//!
//! The row is a trace row like the others: nothing is measured, sampled or kept unless
//! Tracing is on and a part is selected ([`Response::watch`]). A step of a selected part is
//! measured with every step inside it.
//!
//! A freeze of the main thread is found by the program's heartbeat ([`Response::main_beat`],
//! called from the window thread every 250 ms): a beat that comes [`FREEZE_MS`] or more
//! after the one before it writes the length of the gap and the step that ran in it, or
//! the last step before it when no step was running. That needs no step to cover the freeze,
//! only one selected part that [`Part::freezes`] (Log When Not Responding is its own option).
//! The two ticks Calls per window open and Startup (01 S229, S230) measure only their own
//! steps: selected alone, they start no freeze detection and no stack sampling (setting 38).
//! Every Startup step is written, whatever its length (the start split into its parts), and
//! [`startup_figure`] writes the one figure from the process start to the logs opening.
//!
//! A beat counts only when the thread that posts the beats ([`Response::poster_tick`], a timer
//! thread) was itself on time since the one before: a PC asleep, or a timer that was starved,
//! stretches the posts too and writes nothing. (Whether `std::time::Instant` counts suspended
//! time is not specified by the standard library, and it is QueryPerformanceCounter on
//! Windows; this rule gives the same answer either way.)
//!
//! Where a freeze is stuck: while the window thread does not answer, the thread that posts the
//! beats takes one stack sample of it per tick ([`Response::poster_sample`], through a
//! [`Sampler`]: at most [`FAST_SAMPLES`] of them, then one every [`SLOW_GAP_MS`] up to
//! [`SAMPLE_UNTIL_MS`]). Nothing is sampled while the window answers, or when the poster itself
//! was late. When the window answers again, the freeze's entry carries the samples (equal ones
//! once, with how many and from when to when). A program that never answers again hands them
//! to the "Not responding" dump ([`pending_freeze_text`]) and a quit during a freeze writes
//! them ([`exit_freeze`]).
//!
//! A freeze that goes on is not kept for its end: once it has lasted [`FIRST_REPORT_MS`] the
//! poster writes it to trace.log with the samples so far ([`Response::report_going_on`]), then
//! a short line as the silence doubles; the normal entry still comes when the window answers.
//!
//! Off, a step costs one atomic load. On, two clock reads and one small thread-local list: only a step of
//! [`NOTE_MS`] or more on the main thread takes the lock to be noted for the freeze report;
//! the short hot calls take none and still add up under their parent step.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::clock::Clock;
use crate::sync::lock;
use crate::trace::{self, Tracer};

/// A step this long (ms) or longer is written.
pub const SLOW_MS: u64 = 100;
/// A gap between two heartbeats this long (ms) is a freeze (a beat is 250 ms).
pub const FREEZE_MS: u64 = 500;
/// A step this long (ms) or longer on the main thread is noted for the freeze report.
pub const NOTE_MS: u64 = 1;
/// A freeze that the program's end cuts off is written from this length on.
const EXIT_FREEZE_MS: u64 = 5_000;
/// Finished main-thread steps remembered for the freeze report.
const DONE_MAX: usize = 64;
/// Open steps beyond this are a leak (a QML step never ended): the list starts again.
const DEPTH_MAX: usize = 32;
/// Parts shown under one step.
const PARTS_MAX: usize = 8;
/// Samples taken one per tick at the start of a freeze.
pub const FAST_SAMPLES: usize = 12;
/// After those, one sample this often (ms).
pub const SLOW_GAP_MS: u64 = 2000;
/// No sample once the window has been silent this long (ms).
pub const SAMPLE_UNTIL_MS: u64 = 60_000;
/// A freeze that has lasted this long (ms) and still goes on is written once, with its samples
/// so far, without waiting for the window thread to answer (which it may never do).
pub const FIRST_REPORT_MS: u64 = 3_000;
/// After that a short line follows each time the silence has grown by as much again as at the
/// last line (so 6 s, 12 s, 24 s ...), but never by more than this (ms).
pub const REPORT_GAP_MAX_MS: u64 = 600_000;
/// Frames kept per sample, innermost first.
pub const SAMPLE_FRAMES: usize = 25;

/// Takes one stack sample of the window thread. Called only on the beat poster's thread, never
/// while a lock of [`Response`] is held; it must return within a bound of its own (the
/// program's sampler gives up on a sample that is blocked).
pub trait Sampler: Send + Sync {
    /// The innermost frames first, or why there is no sample.
    fn sample(&self) -> Result<Vec<String>, String>;
    /// What a frame's offsets belong to: the program's version and build id.
    fn program(&self) -> String;
}

struct Sample {
    /// Milliseconds after the window thread's last answer.
    at_ms: u64,
    frames: Vec<String>,
}

/// The samples of the freeze that is going on: it began after the beat at `beat`.
struct Freeze {
    beat: Duration,
    program: Option<String>,
    samples: Vec<Sample>,
    /// The silence (ms) when the last line was written while it lasted (none: not yet).
    reported: Option<u64>,
}

impl Freeze {
    fn new(beat: Duration) -> Self {
        Self {
            beat,
            program: None,
            samples: Vec::new(),
            reported: None,
        }
    }
}

/// The lines under a freeze's line: equal samples once.
fn sample_lines(freeze: &Freeze) -> Vec<String> {
    if freeze.samples.is_empty() {
        return Vec::new();
    }
    let mut groups: Vec<(&Vec<String>, u64, u64, usize)> = Vec::new();
    for sample in &freeze.samples {
        match groups.iter_mut().find(|g| *g.0 == sample.frames) {
            Some(group) => {
                group.2 = sample.at_ms;
                group.3 += 1;
            }
            None => groups.push((&sample.frames, sample.at_ms, sample.at_ms, 1)),
        }
    }
    let program = freeze.program.as_deref().unwrap_or("unknown");
    let mut lines = vec![format!(
        "    Where the window thread was (ms after it last answered; program {program}):"
    )];
    for (frames, from, to, count) in groups {
        lines.push(if count > 1 {
            format!("    Sample ({count} times, from {from} ms to {to} ms):")
        } else {
            format!("    Sample (at {from} ms):")
        });
        lines.extend(frames.iter().map(|f| format!("        {f}")));
    }
    lines
}

/// The nine ticks of the row (01 S205 D-TRACE-RESPONSE-ROWS added the three after Devices, 01
/// S225 the last two; every one is cleared by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    DeviceMaps,
    WindowsPages,
    ProfilesFiles,
    Devices,
    DeviceAnswers,
    ListsCards,
    LiveLog,
    /// Each window or page open's steps (01 S229).
    CallsPerWindowOpen,
    /// The program's start split into its steps (01 S230).
    Startup,
}

impl Part {
    pub const ALL: [Part; 9] = [
        Self::DeviceMaps,
        Self::WindowsPages,
        Self::ProfilesFiles,
        Self::Devices,
        Self::DeviceAnswers,
        Self::ListsCards,
        Self::LiveLog,
        Self::CallsPerWindowOpen,
        Self::Startup,
    ];

    /// The saved name.
    pub fn key(self) -> &'static str {
        match self {
            Self::DeviceMaps => "device-maps",
            Self::WindowsPages => "windows-pages",
            Self::ProfilesFiles => "profiles-files",
            Self::Devices => "devices",
            Self::DeviceAnswers => "device-answers",
            Self::ListsCards => "lists-cards",
            Self::LiveLog => "live-log",
            Self::CallsPerWindowOpen => "calls-per-window-open",
            Self::Startup => "startup",
        }
    }

    /// The Trace tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::DeviceMaps => "Device maps",
            Self::WindowsPages => "Windows and pages",
            Self::ProfilesFiles => "Profiles and files",
            Self::Devices => "Devices",
            Self::DeviceAnswers => "Device answers per build",
            Self::ListsCards => "Lists and cards",
            Self::LiveLog => "Live Log (read and draw)",
            Self::CallsPerWindowOpen => "Calls per window open",
            Self::Startup => "Startup",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }

    /// Ticking this part starts the freeze detection and its stack samples. The two that measure
    /// only their own steps do not (setting 38).
    pub const fn freezes(self) -> bool {
        !matches!(self, Self::CallsPerWindowOpen | Self::Startup)
    }

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// The parts that start the freeze detection, one bit each.
const FREEZE_BITS: u16 = {
    let mut bits = 0;
    let mut i = 0;
    while i < Part::ALL.len() {
        if Part::ALL[i].freezes() {
            bits |= Part::ALL[i].bit();
        }
        i += 1;
    }
    bits
};

/// One timed step: its id (what the call site says), its part and how the line names it.
#[derive(Debug)]
pub struct Step {
    pub id: &'static str,
    pub part: Part,
    pub what: &'static str,
}

const fn step(id: &'static str, part: Part, what: &'static str) -> Step {
    Step { id, part, what }
}

use Part::{
    DeviceAnswers as A, DeviceMaps as M, Devices as D, ListsCards as L, LiveLog as G,
    ProfilesFiles as F, WindowsPages as W,
};

/// Every timed step, in one place. Opening and leaving a device's map first.
pub const STEPS: &[Step] = &[
    // The whole actions (QML brackets).
    step(
        "window.map_editor_open",
        W,
        "Open the Device Mapping Editor",
    ),
    step(
        "window.map_editor_switch",
        W,
        "Leave a device's map and open another",
    ),
    step(
        "window.map_editor_blank",
        W,
        "Leave a device's map for an empty editor",
    ),
    step("window.map_editor_offer_recovery", W, "Offer unsaved edits"),
    // loadLive and what it does (QML brackets).
    step("map.load_live", M, "Load the map"),
    step("map.parse", M, "Read the map's text"),
    step("map.hydrate", M, "Give the map's pictures their addresses"),
    step("map.apply_ui", M, "Apply the saved view and grid"),
    step(
        "card.swap",
        M,
        "Destroy the old map card and create the new one",
    ),
    step("card.create", M, "Create the map card"),
    step(
        "window.first_paint",
        W,
        "Show the loaded map (main thread side, to the second frame)",
    ),
    // The backend calls the map makes (Rust).
    step("map.set_device", M, "Tell the map which device it is"),
    step("map.profile_modes", M, "List the profile's modes"),
    step("map.chips", M, "Find the controls' chips"),
    step("map.chips_key", M, "Check whether the chips changed"),
    step("map.action_labels", M, "Name the actions of the controls"),
    step("map.device_controls", M, "List the device's controls"),
    step("map.saved_layouts", M, "List the saved layouts"),
    step(
        "map.mapped_reload",
        M,
        "Find what the device's controls are mapped to",
    ),
    step("map.photo_url", M, "Find the device's photo"),
    step("map.photo_adjust", M, "Adjust a photo"),
    step("map.picture_url", M, "Find a picture's address"),
    step("map.picture_aspect", M, "Measure a picture"),
    step("map.picture_size", M, "Read a picture's size"),
    step("map.cancel_edit", M, "Drop the edit folder"),
    // Files.
    step("file.module_read", F, "Read the module file"),
    step(
        "file.recover_edit",
        F,
        "Look for an edit that never finished",
    ),
    step("file.load_recovery", F, "Read the kept unsaved edit"),
    step("file.clear_recovery", F, "Remove the kept unsaved edit"),
    // Devices.
    step("dev.list", D, "List the devices"),
    step("dev.list_rows", D, "Read the device list"),
    step(
        "dev.hardware_key",
        D,
        "Ask what the device reports about itself",
    ),
    step(
        "dev.watched_vjoy",
        D,
        "Find the vJoy devices the device sends to",
    ),
    step(
        "dev.vjoy_state",
        D,
        "Read the vJoy devices' state (takes the output module's lock)",
    ),
    step("dev.pair_guid", D, "Pair the card with the device"),
    step("dev.vjoy_poll", D, "Poll the vJoy devices"),
    step("dev.live_value", D, "Read a live input value"),
    step("dev.plugged_in", D, "Ask whether the device is plugged in"),
    step(
        "dev.axis_positions",
        D,
        "Read the stick's own axis positions",
    ),
    step("dev.mapped_rows", D, "List the device's mapped inputs"),
    step("dev.input_refs", A, "Read what an input's bindings send"),
    step(
        "dev.output_modules",
        A,
        "Find the output module that drives each vJoy",
    ),
    step(
        "map.usages_batch",
        L,
        "Find what every control is mapped to",
    ),
    // Every other window and page (01 S205): the one owner of each, so a new window or
    // page is timed without anyone remembering it.
    step("window.open", W, "Open a window"),
    step("window.compile", W, "Load the window's QML file"),
    step(
        "window.create",
        W,
        "Create the window and run its start-up code",
    ),
    step("window.show", W, "Show the window"),
    step("window.first_frame", W, "First paint of a window"),
    step("page.switch", W, "Switch the main window's page"),
    step("page.first_frame", W, "First paint of a page"),
    step(
        "start.first_frame",
        W,
        "Start the program, to the main window's first paint",
    ),
    step(
        "start.second_copy",
        W,
        "Check for a second copy of the program",
    ),
    step(
        "start.build_app",
        W,
        "Build the program, its engine and its main window",
    ),
    step(
        "start.services",
        W,
        "Start OSC, Screen Saver Mode and the control API",
    ),
    step("list.library", W, "Build the Device Library's list"),
    step("list.history", W, "Build the History list"),
    step("list.health", W, "Build the Health list"),
    step("list.search_index", W, "Build the Search index"),
    step("list.search_open", W, "Index the open profile again"),
    step("list.scripts", W, "List the profile's scripts"),
    step("list.xbox_page", L, "Build the Xbox page"),
    step("list.bindings_rows", L, "Build the Device Bindings rows"),
    step("list.home_cards", L, "Build the Home cards"),
    step("list.vjoy_picker", L, "List the vJoy devices for a picker"),
    step("list.hidhide_rows", L, "Build the HidHide rows"),
    step("list.live_log_load", G, "Load the Live Log's lines"),
    step("list.live_log_draw", G, "Show the Live Log's lines"),
    step("list.live_log_refresh", G, "Refresh the Live Log's lines"),
    // Profiles and files.
    step("profile.load", F, "Load a profile"),
    step(
        "profile.read",
        F,
        "Read the profile file into a new profile",
    ),
    step("profile.read_file", F, "Read the profile's file"),
    step("profile.parse", F, "Read the profile's text"),
    step("profile.adopt", F, "Make the loaded profile the open one"),
    step(
        "profile.recovery_check",
        F,
        "Look for an unsaved copy of the profile",
    ),
    step("profile.save", F, "Save the profile"),
    step("profile.write", F, "Check the profile and write its file"),
    step("profile.history", F, "Record the save in History"),
    step(
        "profile.save_other",
        F,
        "Save the other files with the profile",
    ),
    step("file.autosave", F, "Keep an unsaved copy of the profile"),
    step("file.module_load", F, "Read a module file to change it"),
    step("file.module_write", F, "Write a module file"),
    step("pack.import", F, "Import a device pack"),
    step("pack.export_build", F, "Build a device pack"),
    step("pack.export_write", F, "Write and check a device pack"),
    step("run.start", F, "Start the profile"),
    step("run.stop", F, "Stop the profile"),
    step("run.scripts_load", F, "Load the scripts for the profile"),
    step("run.build", F, "Build the profile's wiring"),
    step(
        "run.open_outputs",
        F,
        "Open the output devices for the profile",
    ),
    step("run.initial_values", F, "Write the vJoy initial values"),
    // Devices.
    step("dev.scan", D, "Scan the devices"),
    step("dev.scan_list", D, "Ask the driver for the joysticks"),
    step("dev.vjoy_list", D, "List the vJoy devices"),
    step(
        "dev.facts_snapshot",
        A,
        "Make the device answers for one window build",
    ),
    step("dev.joystick_list", A, "List the joysticks"),
    step("dev.vjoy_layout", A, "Read a vJoy device's layout"),
    step("dev.process_list", L, "List the running programs"),
    step("dev.driver_version", D, "Read a driver's version"),
    step("dev.hidhide_query", D, "Ask HidHide"),
    step("dev.ssm_switch", D, "Screen Saver Mode switches devices"),
    // The program's start (01 S230): the one figure, then the steps from the logs opening on.
    step(
        FIGURE_ID,
        Part::Startup,
        "process start until the logs opened",
    ),
    step("startup.settings", Part::Startup, "settings read"),
    step("startup.qt_app", Part::Startup, "Qt application made"),
    step("startup.devices", Part::Startup, "devices found"),
    step("startup.drivers", Part::Startup, "output drivers opened"),
    step("startup.qml_engine", Part::Startup, "QML engine made"),
    step("startup.main_window", Part::Startup, "main window loaded"),
    step(
        "startup.first_frame",
        Part::Startup,
        "main window's first frame",
    ),
    step("startup.profile", Part::Startup, "profile loaded"),
    step(
        "startup.services",
        Part::Startup,
        "control API, OSC and plugins started",
    ),
    step("startup.run", Part::Startup, "Profile started"),
    // A window or page open's steps (01 S229).
    step(
        "open.command",
        Part::CallsPerWindowOpen,
        "command to component",
    ),
    step("open.create", Part::CallsPerWindowOpen, "window made"),
    step("open.first_frame", Part::CallsPerWindowOpen, "first frame"),
];

/// The step [`startup_figure`] writes (no call site times it: it is one figure).
const FIGURE_ID: &str = "startup.before_logs";

/// The step an id names.
pub fn step_of(id: &str) -> Option<&'static Step> {
    STEPS.iter().find(|s| s.id == id)
}

/// A part of a step: the time of every run of one inner step, added up, with its own parts.
struct Kid {
    id: &'static str,
    /// The window's or page's name a step carries (empty: none).
    detail: String,
    total: Duration,
    count: u32,
    kids: Vec<Kid>,
}

/// Adds `kid` to `kids`: the same step run again adds its time and its parts.
fn add_kid(kids: &mut Vec<Kid>, kid: Kid) {
    match kids
        .iter_mut()
        .find(|k| k.id == kid.id && k.detail == kid.detail)
    {
        Some(have) => {
            have.total += kid.total;
            have.count += kid.count;
            for inner in kid.kids {
                add_kid(&mut have.kids, inner);
            }
        }
        None => kids.push(kid),
    }
}

struct Frame {
    id: &'static str,
    detail: String,
    start: Duration,
    kids: Vec<Kid>,
}

thread_local! {
    static OPEN: RefCell<Vec<Frame>> = const { RefCell::new(Vec::new()) };
    /// Set by the heartbeat: this is the main (window) thread, whose steps the freeze report names.
    static IS_MAIN: Cell<bool> = const { Cell::new(false) };
}

struct Done {
    id: &'static str,
    start: Duration,
    end: Duration,
}

#[derive(Default)]
struct Shared {
    done: VecDeque<Done>,
    beat: Option<Duration>,
    /// The beat poster's latest tick, and the tick that ended its latest late gap.
    poster: Option<Duration>,
    poster_late: Option<Duration>,
    /// Time the poster spent taking samples since its previous tick: its own doing, not a late
    /// timer, so it does not count in the gap between its ticks.
    poster_spent: Duration,
    /// Steps started with `mark`, which do not nest: they end in another call (a frame).
    marks: Vec<(&'static str, String, Duration)>,
    /// The samples of the freeze that is going on.
    freeze: Option<Freeze>,
}

/// The state of the row; one per [`Tracer`].
pub(crate) struct Response {
    clock: Arc<dyn Clock>,
    /// The parts to measure, one bit each; 0: the row is off.
    watched: AtomicU16,
    /// The start's one figure is written (once per program).
    figure_written: AtomicBool,
    shared: Mutex<Shared>,
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// A step of this id is written whatever its length and nesting: the start's steps, so the
/// start is split into every one of its parts.
fn every_length(id: &str) -> bool {
    step_of(id).is_some_and(|step| step.part == Part::Startup)
}

impl Response {
    pub(crate) fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            watched: AtomicU16::new(0),
            figure_written: AtomicBool::new(false),
            shared: Mutex::new(Shared::default()),
        }
    }

    /// Measures steps of `parts`, and freezes when one of them [`Part::freezes`]. Going on or
    /// off forgets the beats, steps and samples there were, so a freeze never reaches back
    /// before it; the freeze detection going on or off forgets its own (the marks stay).
    pub(crate) fn watch(&self, parts: impl Iterator<Item = Part>) {
        let bits = parts.fold(0, |bits, part| bits | part.bit());
        let mut shared = lock(&self.shared);
        let before = self.watched.swap(bits, Ordering::AcqRel);
        if (before == 0) != (bits == 0) {
            *shared = Shared::default();
        } else if ((before & FREEZE_BITS) == 0) != ((bits & FREEZE_BITS) == 0) {
            let marks = std::mem::take(&mut shared.marks);
            *shared = Shared {
                marks,
                ..Shared::default()
            };
        }
    }

    fn off(&self) -> bool {
        self.watched.load(Ordering::Acquire) == 0
    }

    /// A selected part starts the freeze detection: the beats, the main thread's notes and the
    /// samples are kept only then.
    fn freezing(&self) -> bool {
        self.watched.load(Ordering::Acquire) & FREEZE_BITS != 0
    }

    /// Whether the step `id` is of a selected part.
    fn watches(&self, id: &str) -> bool {
        let bits = self.watched.load(Ordering::Acquire);
        bits != 0 && step_of(id).is_some_and(|step| bits & step.part.bit() != 0)
    }

    /// A step that names what it is about (the window or page) starts on this thread.
    /// Not measured when its part is not selected, unless it runs inside a measured step.
    pub(crate) fn begin_detail(&self, id: &'static str, detail: &str) {
        if self.off() || (OPEN.with(|open| open.borrow().is_empty()) && !self.watches(id)) {
            return;
        }
        let start = self.clock.monotonic();
        OPEN.with(|open| {
            let mut open = open.borrow_mut();
            if open.len() >= DEPTH_MAX {
                open.clear();
            }
            open.push(Frame {
                id,
                detail: short(detail),
                start,
                kids: Vec::new(),
            });
        });
    }

    /// The step ends: noted for the freeze report, added to the step around it, and written
    /// when it was slow. An end with no matching start (a list that started again) is
    /// ignored; steps left open above it are dropped.
    pub(crate) fn end(&self, tracer: &Tracer, id: &'static str) {
        // Not off(): a step begun before the row went off still leaves the list.
        if OPEN.with(|open| open.borrow().is_empty()) {
            return;
        }
        let now = self.clock.monotonic();
        let Some((frame, nested)) = OPEN.with(|open| {
            let mut open = open.borrow_mut();
            let at = open.iter().rposition(|f| f.id == id)?;
            open.truncate(at + 1);
            let mut frame = open.pop()?;
            let took = now.saturating_sub(frame.start);
            let nested = !open.is_empty();
            if let Some(parent) = open.last_mut() {
                let kid = Kid {
                    id,
                    detail: frame.detail.clone(),
                    total: took,
                    count: 1,
                    kids: std::mem::take(&mut frame.kids),
                };
                add_kid(&mut parent.kids, kid);
            }
            Some((frame, nested))
        }) else {
            return;
        };
        let took = now.saturating_sub(frame.start);
        if ms(took) >= NOTE_MS && IS_MAIN.get() && self.freezing() {
            self.note(id, frame.start, now);
        }
        // A step inside another one is a part of its line, not a line of its own (a start
        // step is both).
        if (ms(took) >= SLOW_MS && !nested) || every_length(id) {
            write_step(tracer, &frame, took);
        }
    }

    /// Remembers a finished main-thread step for the freeze report.
    fn note(&self, id: &'static str, start: Duration, end: Duration) {
        let mut shared = lock(&self.shared);
        if shared.done.len() == DONE_MAX {
            shared.done.pop_front();
        }
        shared.done.push_back(Done { id, start, end });
    }

    /// A step that does not nest starts (QML `responseMark`) and ends with [`Self::since_detail`],
    /// from another call, for what no bracket spans (the first frame after a load): one mark per
    /// id and window name.
    pub(crate) fn mark_detail(&self, id: &'static str, detail: &str) {
        if !self.watches(id) {
            return;
        }
        let now = self.clock.monotonic();
        let detail = short(detail);
        let mut shared = lock(&self.shared);
        shared.marks.retain(|(m, d, _)| !(*m == id && *d == detail));
        shared.marks.push((id, detail, now));
    }

    pub(crate) fn drop_mark_detail(&self, id: &'static str, detail: &str) {
        let detail = short(detail);
        lock(&self.shared)
            .marks
            .retain(|(m, d, _)| !(*m == id && *d == detail));
    }

    pub(crate) fn since_detail(&self, tracer: &Tracer, id: &'static str, detail: &str) {
        if self.off() {
            return;
        }
        let now = self.clock.monotonic();
        let detail = short(detail);
        let start = {
            let mut shared = lock(&self.shared);
            let Some(at) = shared
                .marks
                .iter()
                .position(|(m, d, _)| *m == id && *d == detail)
            else {
                return;
            };
            shared.marks.remove(at).2
        };
        let took = now.saturating_sub(start);
        if ms(took) >= NOTE_MS && IS_MAIN.get() && self.freezing() {
            self.note(id, start, now);
        }
        if ms(took) >= SLOW_MS || every_length(id) {
            write_step(
                tracer,
                &Frame {
                    id,
                    detail,
                    start,
                    kids: Vec::new(),
                },
                took,
            );
        }
    }

    /// The thread that posts the beats ticks (a timer thread, every beat period). A tick that
    /// comes [`FREEZE_MS`] or more after its own previous one was late: the beats around it
    /// are no freeze.
    pub(crate) fn poster_tick(&self) {
        if !self.freezing() {
            return;
        }
        let now = self.clock.monotonic();
        let mut shared = lock(&self.shared);
        let spent = std::mem::take(&mut shared.poster_spent);
        if let Some(prev) = shared.poster.replace(now) {
            if ms(now.saturating_sub(prev).saturating_sub(spent)) >= FREEZE_MS {
                shared.poster_late = Some(now);
            }
        }
    }

    /// The beat poster's sample of a frozen window thread (after [`Self::poster_tick`], every
    /// tick). Nothing while the window answers (a gap under [`FREEZE_MS`]), when the poster
    /// itself was late, or past [`SAMPLE_UNTIL_MS`]. The sampler runs with no lock held.
    pub(crate) fn poster_sample(&self, tracer: &Tracer, sampler: &dyn Sampler) {
        self.take_sample(sampler);
        self.report_going_on(tracer);
    }

    /// A freeze that goes on is written while it lasts, on the beat poster's thread: the first
    /// time once it has lasted [`FIRST_REPORT_MS`] (with the samples so far), then a short line
    /// each time the silence has doubled. The window thread, which may be stuck holding any
    /// lock, is never needed: the tracer is only tried, and a line that could not be written
    /// is tried again on the next tick. The normal entry still comes when the window answers.
    fn report_going_on(&self, tracer: &Tracer) {
        if !self.freezing() {
            return;
        }
        let now = self.clock.monotonic();
        let (texts, places, beat, silent) = {
            let shared = lock(&self.shared);
            let Some(beat) = shared.beat else { return };
            if shared.poster_late.is_some_and(|late| late > beat) {
                return;
            }
            let Some(freeze) = shared.freeze.as_ref().filter(|f| f.beat == beat) else {
                return;
            };
            let silent = ms(now.saturating_sub(beat));
            let due = match freeze.reported {
                None => silent >= FIRST_REPORT_MS,
                Some(last) => silent >= last.saturating_add(last.min(REPORT_GAP_MAX_MS)),
            };
            if !due {
                return;
            }
            if freeze.reported.is_none() {
                let text = format!(
                    "Not responding for {silent} ms so far, and it has not answered yet. {}",
                    cause_text(&shared.done, beat)
                );
                (vec![text], sample_lines(freeze), beat, silent)
            } else {
                let text = format!("Still not responding after {silent} ms.");
                (vec![text], Vec::new(), beat, silent)
            }
        };
        if tracer.try_response_entry(None, &texts, &places, true) {
            let mut shared = lock(&self.shared);
            if let Some(freeze) = shared.freeze.as_mut().filter(|f| f.beat == beat) {
                freeze.reported = Some(silent);
            }
        }
    }

    fn take_sample(&self, sampler: &dyn Sampler) {
        if !self.freezing() {
            return;
        }
        let now = self.clock.monotonic();
        let (beat, first) = {
            let mut shared = lock(&self.shared);
            let Some(beat) = shared.beat else { return };
            let silent = ms(now.saturating_sub(beat));
            if silent < FREEZE_MS {
                return;
            }
            if shared.poster_late.is_some_and(|late| late > beat) {
                shared.freeze = None;
                return;
            }
            if silent > SAMPLE_UNTIL_MS {
                return;
            }
            let freeze = shared.freeze.get_or_insert_with(|| Freeze::new(beat));
            if freeze.beat != beat {
                *freeze = Freeze::new(beat);
            }
            if freeze.samples.len() >= FAST_SAMPLES
                && freeze
                    .samples
                    .last()
                    .is_some_and(|last| silent.saturating_sub(last.at_ms) < SLOW_GAP_MS)
            {
                return;
            }
            (beat, freeze.program.is_none())
        };
        let taken = self.clock.monotonic();
        let result = sampler.sample();
        let took = self.clock.monotonic().saturating_sub(taken);
        lock(&self.shared).poster_spent += took;
        let frames = match result {
            Ok(mut frames) => {
                frames.truncate(SAMPLE_FRAMES);
                frames
            }
            Err(why) => vec![format!("not available ({why})")],
        };
        let program = first.then(|| sampler.program());
        let mut shared = lock(&self.shared);
        // The window answered while the sample was taken: its entry is already written.
        if shared.beat != Some(beat) {
            return;
        }
        if let Some(freeze) = shared.freeze.as_mut().filter(|f| f.beat == beat) {
            if program.is_some() {
                freeze.program = program;
            }
            freeze.samples.push(Sample {
                at_ms: ms(now.saturating_sub(beat)),
                frames,
            });
        }
    }

    /// The samples of the freeze that is going on, as the lines [`sample_lines`] gives (the
    /// "Not responding" dump writes them when the program has not answered yet).
    pub(crate) fn pending_freeze_lines(&self) -> Vec<String> {
        lock(&self.shared)
            .freeze
            .as_ref()
            .map(sample_lines)
            .unwrap_or_default()
    }

    /// The program ends while the window thread does not answer: the samples taken so far are
    /// written as the freeze's entry (they would be lost otherwise).
    pub(crate) fn exit_freeze(&self, tracer: &Tracer) {
        let (freeze, since) = {
            let mut shared = lock(&self.shared);
            let Some(freeze) = shared.freeze.take() else {
                return;
            };
            let since = ms(self.clock.monotonic().saturating_sub(freeze.beat));
            if since < EXIT_FREEZE_MS {
                // Quitting right after a short stall isn't a program that hung.
                return;
            }
            (freeze, since)
        };
        let text =
            format!("The program ended while the window thread had not answered for {since} ms.");
        tracer.response_entry(None, &[text], &sample_lines(&freeze), true);
    }

    /// The window thread's heartbeat. A gap of [`FREEZE_MS`] or more since the last beat is
    /// a freeze: written with its length and the step that ran in it, or the last one
    /// before it.
    pub(crate) fn main_beat(&self, tracer: &Tracer) {
        IS_MAIN.set(true);
        if !self.freezing() {
            return;
        }
        let now = self.clock.monotonic();
        let (text, samples) = {
            let mut shared = lock(&self.shared);
            let Some(before) = shared.beat.replace(now) else {
                return;
            };
            let freeze = shared.freeze.take().filter(|f| f.beat == before);
            let gap = now.saturating_sub(before);
            if ms(gap) < FREEZE_MS {
                return;
            }
            // The poster was late somewhere since the last beat: a sleep or a starved timer.
            if shared.poster_late.is_some_and(|late| late > before) {
                return;
            }
            let cause = cause_text(&shared.done, before);
            let samples = freeze.as_ref().map(sample_lines).unwrap_or_default();
            (
                format!("Not responding for {} ms. {cause}", ms(gap)),
                samples,
            )
        };
        // One entry: the freeze's line, then where the window thread was.
        tracer.response_entry(None, &[text], &samples, true);
    }
}

/// The step in a freeze that began after the beat at `before`, or the last one before it.
fn cause_text(done: &VecDeque<Done>, before: Duration) -> String {
    let mut mine = done.iter();
    let inside = mine
        .clone()
        .filter(|d| d.end > before)
        .max_by_key(|d| d.end.saturating_sub(d.start.max(before)));
    match inside {
        Some(d) => format!(
            "The step in it: {} ({} ms).",
            label(d.id),
            ms(d.end.saturating_sub(d.start))
        ),
        None => match mine.rfind(|d| d.end <= before) {
            Some(d) => format!(
                "No timed step ran in it. The last step before it: {} ({} ms earlier).",
                label(d.id),
                ms(before.saturating_sub(d.end))
            ),
            None => "No timed step ran in it, and none came before.".to_owned(),
        },
    }
}

fn label(id: &str) -> &'static str {
    step_of(id).map_or("a step that is not in the list", |s| s.what)
}

/// The step's name with the window or page it was about: "Open a window: Device Library".
fn label_with(id: &str, detail: &str) -> String {
    if detail.is_empty() {
        label(id).to_owned()
    } else {
        format!("{}: {detail}", label(id))
    }
}

/// A detail text is a short name; a longer one is cut.
fn short(detail: &str) -> String {
    detail.chars().take(60).collect()
}

fn write_step(tracer: &Tracer, frame: &Frame, took: Duration) {
    let part = step_of(frame.id).map(|s| s.part);
    let mut texts = vec![format!(
        "{}: {} ms",
        label_with(frame.id, &frame.detail),
        ms(took)
    )];
    write_parts(&mut texts, &frame.kids, took, 1);
    // One entry of the ring, however many parts it has.
    tracer.response_group(part, &texts, false);
}

/// The parts of a step that took `took`, the longest first, and what no part covered. A part
/// that was slow itself is followed by its own parts, one level deeper.
fn write_parts(texts: &mut Vec<String>, parts: &[Kid], took: Duration, depth: usize) {
    let indent = "    ".repeat(depth);
    let mut kids: Vec<&Kid> = parts.iter().filter(|k| ms(k.total) >= 1).collect();
    kids.sort_by_key(|k| std::cmp::Reverse(k.total));
    let covered: Duration = parts.iter().map(|k| k.total).sum();
    for kid in kids.iter().take(PARTS_MAX) {
        let times = if kid.count > 1 {
            format!(" ({} times)", kid.count)
        } else {
            String::new()
        };
        texts.push(format!(
            "{indent}{}: {} ms{times}",
            label_with(kid.id, &kid.detail),
            ms(kid.total)
        ));
        if ms(kid.total) >= SLOW_MS {
            write_parts(texts, &kid.kids, kid.total, depth + 1);
        }
    }
    let rest = took.saturating_sub(covered);
    if !parts.is_empty() && ms(rest) >= 10 {
        texts.push(format!("{indent}Not covered by a step: {} ms", ms(rest)));
    }
}

/// Measures `f` as the step `id` (which must be in [`STEPS`]).
pub fn timed<R>(id: &'static str, f: impl FnOnce() -> R) -> R {
    let _step = Open::new(trace::global(), id);
    f()
}

/// [`timed`] for a step that names what it is about (a window or a page): the line says
/// "<step>: <detail>".
pub fn timed_detail<R>(id: &'static str, detail: &str, f: impl FnOnce() -> R) -> R {
    let _step = Open::with_detail(trace::global(), id, detail);
    f()
}

/// A QML step starts (`responseBegin`). An id not in the list is ignored.
pub fn begin_named(id: &str) {
    begin_named_detail(id, "");
}

/// [`begin_named`] with the name of the window or page it is about.
pub fn begin_named_detail(id: &str, detail: &str) {
    if let Some(step) = step_of(id) {
        trace::global().response().begin_detail(step.id, detail);
    }
}

/// A QML step ends (`responseEnd`).
pub fn end_named(id: &str) {
    if let Some(step) = step_of(id) {
        let tracer = trace::global();
        tracer.response().end(tracer, step.id);
    }
}

/// A QML step that does not nest starts (`responseMark`).
pub fn mark_named(id: &str) {
    mark_named_detail(id, "");
}

/// [`mark_named`] with the name of the window it is about.
pub fn mark_named_detail(id: &str, detail: &str) {
    if let Some(step) = step_of(id) {
        trace::global().response().mark_detail(step.id, detail);
    }
}

/// A marked QML step ends (`responseSince`).
pub fn since_named(id: &str) {
    since_named_detail(id, "");
}

/// [`since_named`] with the name of the window it is about.
pub fn since_named_detail(id: &str, detail: &str) {
    if let Some(step) = step_of(id) {
        let tracer = trace::global();
        tracer.response().since_detail(tracer, step.id, detail);
    }
}

/// A marked QML step is given up (`responseDrop`).
pub fn drop_named(id: &str) {
    drop_named_detail(id, "");
}

/// [`drop_named`] with the name of the window it is about.
pub fn drop_named_detail(id: &str, detail: &str) {
    if let Some(step) = step_of(id) {
        trace::global().response().drop_mark_detail(step.id, detail);
    }
}

/// The beat poster's tick (see [`Response::poster_tick`]).
pub fn poster_tick() {
    trace::global().response().poster_tick();
}

/// The window thread's heartbeat (see [`Response::main_beat`]).
pub fn main_beat() {
    let tracer = trace::global();
    tracer.response().main_beat(tracer);
}

/// The beat poster takes a sample of the frozen window thread (see [`Response::poster_sample`]).
pub fn poster_sample(sampler: &dyn Sampler) {
    let tracer = trace::global();
    tracer.response().poster_sample(tracer, sampler);
}

/// The samples of the freeze that is going on, as text for the "Not responding" dump (empty
/// when the window answers or nothing was sampled).
pub fn pending_freeze_text() -> String {
    trace::global().response().pending_freeze_lines().join("\n")
}

/// The program ends: a freeze that is still going on is written with its samples.
pub fn exit_freeze() {
    let tracer = trace::global();
    tracer.response().exit_freeze(tracer);
}

/// The start's one figure (01 S230): the time from `process_start` to now, the logs having
/// opened and Keep tracing on having turned Tracing on (`restore_trace`). Written once, only
/// while Tracing is on and Startup is selected; otherwise nothing is kept.
pub fn startup_figure(tracer: &Tracer, process_start: SystemTime) {
    if !tracer.enabled() || !tracer.response_ticked().contains(&Part::Startup) {
        return;
    }
    if tracer
        .response()
        .figure_written
        .swap(true, Ordering::AcqRel)
    {
        return;
    }
    let took = tracer
        .clock()
        .now()
        .duration_since(process_start)
        .unwrap_or_default();
    let text = format!("{}: {} ms", label(FIGURE_ID), ms(took));
    tracer.response_group(Some(Part::Startup), &[text], false);
}

/// A running step that ends when it is dropped, whatever happens in between.
struct Open<'a> {
    tracer: &'a Tracer,
    id: &'static str,
}

impl<'a> Open<'a> {
    fn new(tracer: &'a Tracer, id: &'static str) -> Self {
        Self::with_detail(tracer, id, "")
    }

    fn with_detail(tracer: &'a Tracer, id: &'static str, detail: &str) -> Self {
        tracer.response().begin_detail(id, detail);
        Self { tracer, id }
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        self.tracer.response().end(self.tracer, self.id);
    }
}

impl Tracer {
    /// [`timed`] on this tracer.
    pub fn timed<R>(&self, id: &'static str, f: impl FnOnce() -> R) -> R {
        let _step = Open::new(self, id);
        f()
    }

    /// [`timed_detail`] on this tracer.
    pub fn timed_detail<R>(&self, id: &'static str, detail: &str, f: impl FnOnce() -> R) -> R {
        let _step = Open::with_detail(self, id, detail);
        f()
    }

    /// [`Response::poster_tick`] on this tracer.
    #[cfg(test)]
    pub fn response_poster_tick(&self) {
        self.response().poster_tick();
    }

    /// [`Response::poster_sample`] on this tracer.
    #[cfg(test)]
    pub fn response_poster_sample(&self, sampler: &dyn Sampler) {
        self.response().poster_sample(self, sampler);
    }

    /// [`Response::exit_freeze`] on this tracer.
    #[cfg(test)]
    pub fn response_exit_freeze(&self) {
        self.response().exit_freeze(self);
    }

    /// The samples of the freeze that is going on (see [`pending_freeze_text`]).
    #[cfg(test)]
    pub fn response_pending_freeze(&self) -> Vec<String> {
        self.response().pending_freeze_lines()
    }

    /// [`Response::main_beat`] on this tracer.
    #[cfg(test)]
    pub fn response_beat(&self) {
        self.response().main_beat(self);
    }
}

#[cfg(test)]
mod tests;
