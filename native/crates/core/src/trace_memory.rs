// SPDX-License-Identifier: GPL-3.0-only

//! The tracer's Memory row (01 S214-S218) and Qt categories row (S219): the part and category
//! names, the events the windows, pages and tray raise, the three sources the program hands
//! in (Windows counters, the window walk, the QML object census), the structs they answer,
//! the rules every caller shares (picture size, screen buffers, processor use, what counts as
//! a change) and the MEMORY line text.
//!
//! Off means off (S214): with Tracing off or no part selected an event is one atomic load, no
//! source is called, nothing is kept and no timer runs. The sampler (`sampler.rs`) runs only
//! while Tracing is on and Process is selected. No Windows or Qt calls here: the sources do them.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{json, Map, Value as Json};

use crate::sync::lock;
use crate::threads::TimerHandle;

#[cfg(test)]
mod graphics_tests;
mod sampler;
#[cfg(test)]
mod tests;
mod text;

pub use text::{breakdown_rows, census_rows, process_text, window_rows};

/// A change of private memory or RAM this big (or more) is worth a line between events
/// (S215 "1 MB", read as 1 MiB since the lines show MiB).
pub const CHANGE_BYTES: u64 = 1_048_576;
/// The sampler's tick: event lines are written at the next one.
pub const TICK: Duration = Duration::from_secs(1);
/// The second line of an event comes this long after it (setting 3).
pub const SETTLE: Duration = Duration::from_secs(30);
/// Between events, the counters are looked at this often (setting 2).
pub const CHECK: Duration = Duration::from_secs(10);
/// A full line at least this often while Process is selected (setting 2).
pub const FULL: Duration = Duration::from_secs(60);
/// Object types per window in the window lines (S216 "its ten most common object types").
pub const TOP_TYPES: usize = 10;
/// Census types read at a window close.
pub const CENSUS_TOP: usize = 20;
/// Largest program files in a breakdown.
pub const BREAKDOWN_FILES: usize = 10;
/// Events waiting for the sampler's next tick (a bound, never reached by hand).
const QUEUE_MAX: usize = 64;

/// The Memory row's parts (setting 5), in the Trace tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryPart {
    Process,
    Windows,
    Breakdown,
    QmlObjects,
}

impl MemoryPart {
    pub const ALL: [MemoryPart; 4] = [
        Self::Process,
        Self::Windows,
        Self::Breakdown,
        Self::QmlObjects,
    ];

    /// The saved name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Process => "process",
            Self::Windows => "windows",
            Self::Breakdown => "breakdown",
            Self::QmlObjects => "qml-objects",
        }
    }

    /// The Trace tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Process => "Process",
            Self::Windows => "Windows",
            Self::Breakdown => "Breakdown",
            Self::QmlObjects => "QML objects",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

/// The Qt categories row's parts (S219), in the Trace tab's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QtCategory {
    Memory,
    Speed,
}

impl QtCategory {
    pub const ALL: [QtCategory; 2] = [Self::Memory, Self::Speed];

    /// The saved name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Speed => "speed",
        }
    }

    /// The Trace tab's name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Memory => "Memory",
            Self::Speed => "Speed",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// What happened (S215's list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryEvent {
    WindowOpened,
    WindowClosed,
    PageLoaded,
    PageUnloaded,
    TrayIn,
    TrayOut,
    Release,
}

impl MemoryEvent {
    pub const ALL: [MemoryEvent; 7] = [
        Self::WindowOpened,
        Self::WindowClosed,
        Self::PageLoaded,
        Self::PageUnloaded,
        Self::TrayIn,
        Self::TrayOut,
        Self::Release,
    ];

    /// The name the QML and C++ callers pass.
    pub fn key(self) -> &'static str {
        match self {
            Self::WindowOpened => "window-opened",
            Self::WindowClosed => "window-closed",
            Self::PageLoaded => "page-loaded",
            Self::PageUnloaded => "page-unloaded",
            Self::TrayIn => "tray-in",
            Self::TrayOut => "tray-out",
            Self::Release => "release",
        }
    }

    /// The words in a line.
    pub fn text(self) -> &'static str {
        match self {
            Self::WindowOpened => "window opened",
            Self::WindowClosed => "window closed, after the memory release",
            Self::PageLoaded => "page loaded",
            Self::PageUnloaded => "page unloaded",
            Self::TrayIn => "tray in",
            Self::TrayOut => "tray out",
            Self::Release => "memory release",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.key() == key)
    }

    /// Raised on the window thread by a window or page (helpers.js, PageLoader.qml), so the
    /// window walk, which runs on that thread only, may follow it (S216 "each window event").
    pub fn is_window_kind(self) -> bool {
        matches!(
            self,
            Self::WindowOpened | Self::WindowClosed | Self::PageLoaded | Self::PageUnloaded
        )
    }
}

// --- the JSON of the structs (core has no serde derive; the field names are the JSON names) ---

/// A value of the memory structs as JSON, and back (`perf.memory`, `facts.*`, and the
/// bridges that parse the C++ walk and census answers).
pub trait JsonField: Sized {
    fn to_json(&self) -> Json;
    fn from_json(value: &Json) -> Result<Self, String>;
}

impl JsonField for u64 {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value.as_u64().ok_or_else(|| "a whole number".to_owned())
    }
}

impl JsonField for u32 {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| "a whole number".to_owned())
    }
}

impl JsonField for i64 {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value.as_i64().ok_or_else(|| "a whole number".to_owned())
    }
}

impl JsonField for f64 {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value.as_f64().ok_or_else(|| "a number".to_owned())
    }
}

impl JsonField for bool {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value.as_bool().ok_or_else(|| "true or false".to_owned())
    }
}

impl JsonField for String {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "a text".to_owned())
    }
}

impl JsonField for [u32; 2] {
    fn to_json(&self) -> Json {
        json!(self)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        match value.as_array().map(Vec::as_slice) {
            Some([w, h]) => Ok([u32::from_json(w)?, u32::from_json(h)?]),
            _ => Err("two whole numbers".to_owned()),
        }
    }
}

impl<T: JsonField> JsonField for Vec<T> {
    fn to_json(&self) -> Json {
        Json::Array(self.iter().map(JsonField::to_json).collect())
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        value
            .as_array()
            .ok_or_else(|| "a list".to_owned())?
            .iter()
            .map(T::from_json)
            .collect()
    }
}

impl<T: JsonField> JsonField for Option<T> {
    fn to_json(&self) -> Json {
        self.as_ref().map_or(Json::Null, JsonField::to_json)
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        if value.is_null() {
            Ok(None)
        } else {
            T::from_json(value).map(Some)
        }
    }
}

/// A read that may have failed: the value, or `{"error": why}`.
impl<T: JsonField> JsonField for Result<T, String> {
    fn to_json(&self) -> Json {
        match self {
            Ok(value) => value.to_json(),
            Err(why) => json!({ "error": why }),
        }
    }
    fn from_json(value: &Json) -> Result<Self, String> {
        match value.get("error").and_then(Json::as_str) {
            Some(why) => Ok(Err(why.to_owned())),
            None => T::from_json(value).map(Ok),
        }
    }
}

fn field<T: JsonField>(map: &Map<String, Json>, name: &str) -> Result<T, String> {
    T::from_json(map.get(name).unwrap_or(&Json::Null)).map_err(|why| format!("{name}: {why}"))
}

/// A struct whose JSON has its field names (`to_json`, `from_json`).
macro_rules! json_struct {
    ($(#[$meta:meta])* pub struct $name:ident {
        $($(#[$fmeta:meta])* pub $field:ident: $ty:ty,)*
    }) => {
        $(#[$meta])*
        pub struct $name {
            $($(#[$fmeta])* pub $field: $ty,)*
        }

        impl JsonField for $name {
            fn to_json(&self) -> Json {
                let mut map = Map::new();
                $(map.insert(stringify!($field).to_owned(), self.$field.to_json());)*
                Json::Object(map)
            }

            fn from_json(value: &Json) -> Result<Self, String> {
                let map = value
                    .as_object()
                    .ok_or_else(|| format!("{}: not an object", stringify!($name)))?;
                Ok(Self { $($field: field(map, stringify!($field))?,)* })
            }
        }

        impl $name {
            /// As JSON, the field names as written here.
            pub fn to_json(&self) -> Json {
                JsonField::to_json(self)
            }

            /// From JSON with the field names as written here.
            pub fn from_json(value: &Json) -> Result<Self, String> {
                <Self as JsonField>::from_json(value)
            }
        }
    };
}

// --- what the sources answer (contract section 3.3) ---

json_struct! {
    /// The whole process now (`MemorySource::process`).
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct ProcessMemory {
        /// Committed private memory (PrivateUsage).
        pub private_bytes: u64,
        /// Private memory in RAM (PrivateWorkingSetSize, "memory in RAM").
        pub private_ram_bytes: u64,
        pub working_set_bytes: u64,
        /// Per card, from Windows' "GPU Process Memory" counters for this process.
        pub graphics: Vec<CardMemory>,
        pub threads: u32,
        pub handles: u32,
        /// The graphics user-mode drivers loaded: "NVIDIA", "AMD", "Intel".
        pub drivers: Vec<String>,
        /// User plus kernel processor time so far.
        pub cpu_seconds: f64,
        /// Logical processors.
        pub cpu_count: u32,
        pub uptime_s: f64,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct CardMemory {
        pub card: String,
        pub dedicated_bytes: u64,
        pub shared_bytes: u64,
    }
}

json_struct! {
    /// A screen's device name (as Qt's `QScreen::name`, e.g. `\\.\DISPLAY2`) and its card.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ScreenCard {
        pub screen: String,
        pub card: String,
    }
}

json_struct! {
    /// Memory by kind, the largest program files and the heaps (S217).
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Breakdown {
        pub took_ms: f64,
        pub private_bytes: u64,
        pub mapped_bytes: u64,
        pub image_bytes: u64,
        /// The walk's total: private + mapped + image.
        pub committed_bytes: u64,
        pub regions: u32,
        /// Largest first, the file name only.
        pub files: Vec<FileMemory>,
        pub heaps: Vec<HeapMemory>,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct FileMemory {
        pub file: String,
        pub committed_bytes: u64,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct HeapMemory {
        pub process_heap: bool,
        pub committed_bytes: u64,
        pub allocated_bytes: u64,
    }
}

json_struct! {
    /// One top-level window as the walk found it (S216).
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct WindowMemory {
        pub title: String,
        /// "own" | "shared" | "software" | "not drawn" | "unknown".
        pub device: String,
        /// "Direct3D 11", "Software", ...
        pub api: String,
        /// `QScreen::name()`.
        pub screen: String,
        /// Physical pixels (size times the device pixel ratio).
        pub drawn: [u32; 2],
        pub items: u32,
        pub texts: u32,
        /// The most common object types, most first.
        pub types: Vec<TypeCount>,
        /// One per file per window.
        pub pictures: Vec<PictureMemory>,
        /// Items under a `gremlinDevice` tag, by device name.
        pub devices: Vec<DeviceGroup>,
        /// The window root's `gremlinMemoryCopies()`, else empty.
        pub data_copies: Vec<DataCopy>,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct TypeCount {
        pub type_name: String,
        pub count: u32,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct PictureMemory {
        pub file: String,
        pub decoded: [u32; 2],
        pub shown: [u32; 2],
        pub uses: u32,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct DeviceGroup {
        pub device: String,
        pub items: u32,
        pub pictures: u32,
        pub decoded_bytes: u64,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct DataCopy {
        pub name: String,
        pub chars: u64,
    }
}

json_struct! {
    /// Qt's own graphics figures for one window (S231), from the Qt graphics interface's
    /// statistics. `reported` is false when Qt gave none (Direct3D 11 usually gives none).
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct GraphicsStats {
        pub reported: bool,
        /// Memory by allocator.
        pub allocators: Vec<AllocatorStats>,
        /// Memory blocks in use.
        pub blocks: u64,
        /// Buffers (allocations) in use.
        pub buffers: u64,
        pub used_bytes: u64,
        pub unused_bytes: u64,
    }
}

json_struct! {
    /// One allocator's memory in bytes (`GraphicsStats::allocators`).
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct AllocatorStats {
        pub name: String,
        pub bytes: u64,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct WindowsRead {
        pub windows: Vec<WindowMemory>,
        pub took_ms: f64,
    }
}

json_struct! {
    /// QML objects made and ended since the mark (S218).
    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct CensusRead {
        pub counting: bool,
        pub since_start: bool,
        pub mark_age_s: f64,
        /// Most alive first.
        pub types: Vec<CensusType>,
        pub unclassified_made: u64,
        pub unclassified_ended: u64,
        pub other_threads: u64,
    }
}

json_struct! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct CensusType {
        pub type_name: String,
        /// Relative to the `qml` folder, else "".
        pub file: String,
        pub made: u64,
        pub ended: u64,
        pub alive: i64,
    }
}

json_struct! {
    /// A read someone asked for (`perf.memory`, Save Diagnostics): works while cleared.
    #[derive(Clone, Debug, PartialEq)]
    pub struct MemoryRead {
        pub process: Result<ProcessMemory, String>,
        pub processor_percent: Option<f64>,
        pub breakdown: Option<Result<Breakdown, String>>,
    }
}

// --- the sources ---

/// Windows' numbers for the whole process (os_win).
pub trait MemorySource: Send + Sync {
    /// Whole-process numbers now. Any thread but the window thread (PDH costs ms).
    fn process(&self) -> Result<ProcessMemory, String>;
    /// Address-space walk, largest program files, heaps. Tens of ms; never the window thread.
    fn breakdown(&self, top_files: usize) -> Result<Breakdown, String>;
    /// Each screen's device name (as Qt's `QScreen::name`, e.g. `\\.\DISPLAY2`) and its card.
    fn screen_cards(&self) -> Vec<ScreenCard>;
}

/// The per-window walk (the ui crate).
pub trait WindowSource: Send + Sync {
    /// Every top-level window walked now. Window thread only.
    fn windows(&self, top_types: usize) -> Result<Vec<WindowMemory>, String>;
}

/// The QML object census (the ui crate).
pub trait CensusSource: Send + Sync {
    /// Any thread; the impl posts to the window thread and never waits on it.
    fn set_counting(&self, on: bool);
    /// Counts since the mark. Window thread only.
    fn read(&self, top: usize) -> Result<CensusRead, String>;
}

/// Qt's graphics statistics per window (the ui crate; S231).
pub trait GraphicsStatsSource: Send + Sync {
    /// Each visible window's title and its figures now. Window thread only.
    fn stats(&self) -> Vec<(String, GraphicsStats)>;
}

/// The sources, handed to the tracer once at start (`Tracer::set_memory_sources`).
#[derive(Clone, Default)]
pub struct MemorySources {
    pub process: Option<Arc<dyn MemorySource>>,
    pub windows: Option<Arc<dyn WindowSource>>,
    pub census: Option<Arc<dyn CensusSource>>,
    /// Absent where the program doesn't build the graphics statistics: the window lines then
    /// carry no graphics figures at all.
    pub graphics: Option<Arc<dyn GraphicsStatsSource>>,
}

// --- the shared rules (one owner) ---

/// The figures for each of `windows`, in order: the first unused entry of `stats` with the
/// window's title, else "none reported" (S231).
pub fn graphics_per_window(
    windows: &[WindowMemory],
    stats: &[(String, GraphicsStats)],
) -> Vec<GraphicsStats> {
    let mut used = vec![false; stats.len()];
    windows
        .iter()
        .map(|w| {
            let found = stats
                .iter()
                .enumerate()
                .find(|(i, (title, _))| !used[*i] && *title == w.title);
            match found {
                Some((i, (_, figures))) => {
                    used[i] = true;
                    figures.clone()
                }
                None => GraphicsStats::default(),
            }
        })
        .collect()
}

/// The end of a window line (S231): " · Qt graphics: used 12.0 MiB, unused 3.1 MiB, 41 blocks,
/// 120 buffers", or " · Qt graphics: none reported".
pub fn graphics_text(stats: &GraphicsStats) -> String {
    if !stats.reported {
        return " · Qt graphics: none reported".to_owned();
    }
    let mib = |bytes: u64| format!("{:.1}", bytes as f64 / 1_048_576.0);
    let counted = |n: u64, one: &str| {
        let plural = if n == 1 { "" } else { "s" };
        format!("{} {one}{plural}", crate::trace_timing::thousands(n))
    };
    format!(
        " · Qt graphics: used {} MiB, unused {} MiB, {}, {}",
        mib(stats.used_bytes),
        mib(stats.unused_bytes),
        counted(stats.blocks, "block"),
        counted(stats.buffers, "buffer"),
    )
}

/// Puts each window's graphics text on the end of its own line (the first row of each window
/// in `rows`, as [`window_rows`] writes them: the detail rows start with two spaces).
pub fn add_graphics(rows: &mut [MemoryRow], per_window: &[GraphicsStats]) {
    let mut figures = per_window.iter();
    for row in rows.iter_mut().filter(|r| !r.1.starts_with("  ")) {
        match figures.next() {
            Some(stats) => row.1.push_str(&graphics_text(stats)),
            None => break,
        }
    }
}

/// A picture's decoded size in bytes: width x height x 4.
pub fn picture_decoded_bytes(decoded: [u32; 2]) -> u64 {
    u64::from(decoded[0]) * u64::from(decoded[1]) * 4
}

/// "Decoded bigger than shown": the decoded area is more than twice the shown area.
pub fn decoded_bigger_than_shown(decoded: [u32; 2], shown: [u32; 2]) -> bool {
    let area = |s: [u32; 2]| u64::from(s[0]) * u64::from(s[1]);
    area(decoded) > 2 * area(shown)
}

/// The estimate of a window's screen buffers: drawn width x height x 4 bytes x 2 buffers.
pub fn screen_buffers_bytes(drawn: [u32; 2]) -> u64 {
    picture_decoded_bytes(drawn) * 2
}

/// Processor use in percent of all processors: since `before` (the line before), else since
/// the process started (a one-off read). None when no time passed or the counts are missing.
pub fn processor_percent(before: Option<&ProcessMemory>, now: &ProcessMemory) -> Option<f64> {
    let (cpu, wall) = match before {
        Some(b) => (now.cpu_seconds - b.cpu_seconds, now.uptime_s - b.uptime_s),
        None => (now.cpu_seconds, now.uptime_s),
    };
    (wall > 0.0 && now.cpu_count > 0).then(|| cpu / (wall * f64::from(now.cpu_count)) * 100.0)
}

/// Worth a line between events: private memory or RAM moved by [`CHANGE_BYTES`] or more, or
/// the threads, handles or drivers changed.
pub fn changed(before: &ProcessMemory, now: &ProcessMemory) -> bool {
    let moved = |a: u64, b: u64| a.abs_diff(b) >= CHANGE_BYTES;
    moved(before.private_bytes, now.private_bytes)
        || moved(before.private_ram_bytes, now.private_ram_bytes)
        || before.threads != now.threads
        || before.handles != now.handles
        || before.drivers != now.drivers
}

/// One MEMORY line to write: control column, detail, warning.
pub type MemoryRow = (String, String, bool);

/// The warning line of a failed read.
pub fn failed_row(control: &str, why: &str) -> MemoryRow {
    (
        control.to_owned(),
        format!("memory read failed: {why}"),
        true,
    )
}

/// Raises a memory event on the program's tracer (QML through `windowTrace.memoryEvent`, the
/// memory release, the tray). Window kinds on the window thread.
pub fn event(event: MemoryEvent, label: &str) {
    crate::trace::global().memory_event(event, label);
}

// --- the row's own state (beside the tracer's, never locked with it) ---

/// An event waiting for the sampler's next tick.
struct Queued {
    event: MemoryEvent,
    label: String,
    /// Monotonic time it happened.
    at: Duration,
}

/// The line due [`SETTLE`] after an event.
struct FollowUp {
    event: MemoryEvent,
    label: String,
    due: Duration,
}

#[derive(Default)]
struct Data {
    sources: MemorySources,
    /// `--qml-census`: counting stays on whatever the ticks say.
    census_pinned: bool,
    /// What the census source was last told.
    census_counting: bool,
    timer: Option<TimerHandle>,
    queued: VecDeque<Queued>,
    follow_up: Option<FollowUp>,
    /// The numbers of the last Process line written, and when (monotonic).
    last: Option<(ProcessMemory, Duration)>,
    next_check: Duration,
    /// Moves on each stop, so a tick that read across a stop keeps nothing.
    generation: u64,
}

impl Data {
    /// The sampler stopped: everything it kept goes.
    fn forget(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.cancel();
        }
        self.queued.clear();
        self.follow_up = None;
        self.last = None;
        self.generation += 1;
    }
}

/// The Memory row's state; one per [`Tracer`](crate::trace::Tracer).
#[derive(Default)]
pub(crate) struct Memory {
    data: Mutex<Data>,
}

impl Memory {
    fn data(&self) -> MutexGuard<'_, Data> {
        lock(&self.data)
    }
}
