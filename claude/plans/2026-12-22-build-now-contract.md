# Build now: shared contract for 12 parallel agents (MT-CONTRACT, 2026-12-22)

Behaviour is the approved spec only: `claude/plans/2026-12-22-build-now-spec.md` (copied on
`claude/program-map/01-app-shell.md` S214-S224 and `13-control-api.md` S131-S137). 07 S124 is NOT
changed. Pictures in `claude/plans/2026-12-22-build-now-pictures/` are binding (layout never
changes). Paths: `N` = `native/crates`. Agents code against the names here; nobody runs cargo; one
batch build after the merge. Where the spec is silent this contract picks the smallest reading
(listed in section 9 for the user; the spec is not changed).

## 1. File ownership (one owner per file)

New files are marked (new). "Merge wiring" (section 6) lists every line that one agent needs in a
file another agent owns: the owner leaves it out, the merge adds it from section 6, nobody else
edits that file.

| Agent | Owns (writes) | Job |
|---|---|---|
| MT-CORE (Opus) | `N/core/src/trace_memory.rs` (new), `N/core/src/trace_memory/tests.rs` (new), `N/core/src/trace.rs`, `N/core/src/trace/{switches,control,options,storage,lines,state}.rs`, `N/core/src/trace/tests.rs`, `N/core/src/lib.rs` | Memory row (4 parts) and Qt categories row (2 parts) in the tracer: state, saved ticks, category names, point `MEMORY`, sampler, event lines, line text, source traits and structs (section 3) |
| MT-WIN | `N/os_win/src/memory.rs` (new), `N/os_win/src/memory/tests.rs` (new), `N/os_win/src/lib.rs`, `native/Cargo.toml` (windows features only) | `WindowsMemory`: impl `MemorySource` (process counters, graphics per card from PDH, drivers, processor, breakdown walk/files/heaps, screen-to-card names) |
| MT-ROW | `N/ui/src/trace_window.rs`, `N/ui/src/trace_window/tests.rs`, `N/ui/src/trace_model.rs`, `N/ui/src/backends/trace.rs`, `N/ui/src/backends/trace/tests.rs`, `qml/LiveLogTrace.qml`, `test/parity_ui/test_trace_tab.py` | The two Trace tab rows exactly as `trace-tab-memory-and-qt-rows.png`; Points filter "Memory" |
| MT-WALK (Opus) | `N/ui/src/memory_walk.cpp` (new), `N/ui/include/gremlin_ui_memory_walk.h` (new), `N/ui/src/memory_walk.rs` (new bridge, impl `WindowSource`), `N/ui/src/memory_walk/tests.rs` (new), `N/ui/src/lib.rs`, the per-device QML pieces it tags (its list, reported), `qml/DialogDeviceMappingEditor.qml` and the `qml/DeviceMap*.qml` files holding device-map copies (one function / property each) | Per-window walk (S216), top 10 types, per-device tags, the editor data-size line |
| MT-CENSUS (Opus) | `N/ui/src/qml_census.cpp` (new), `N/ui/include/gremlin_ui_qml_census.h` (new), `N/ui/src/qml_census.rs` (new bridge, impl `CensusSource`), `N/ui/src/qml_census/tests.rs` (new), `N/ui/build.rs`, `N/app/src/shell/qml_objects_calls.rs` (new), `N/app/src/shell/qml_objects_calls/tests.rs` (new) | QML object census (S218), `qml.objects`, `qml.objects.now` (S133) |
| MT-HOOKS | `N/ui/src/window_trace_model.rs`, `N/ui/src/window_trace.cpp`, `N/ui/include/gremlin_ui_window_trace.h`, `qml/helpers.js`, `qml/PageLoader.qml`, `qml/MainWindows.qml` (only if DialogConfigureModule needs the two event calls), `N/app/src/tray_host.rs`, `N/ui_shim/src/app.cpp` (logging rules function only), `N/ui_shim/src/app_ffi.rs` (its declaration), `N/ui_shim/include/gremlin_app_shim.h` (its declaration), `N/app/src/qt_categories.rs` (new), `N/app/src/qt_categories/tests.rs` (new) | Memory events from windows, pages, tray, release; Qt logging rules setter; Qt categories wiring and the `QT_LOGGING_RULES` check |
| MT-DBG (Opus) | `N/app/src/start_flags.rs` (new), `N/app/src/start_flags/tests.rs` (new), `N/app/src/qml_debug.rs` (new), `N/ui_shim/src/qml_debug.cpp` (new), `N/ui_shim/include/gremlin_qml_debug.h` (new), `N/ui_shim/src/qml_debug_ffi.rs` (new), `N/ui_shim/src/lib.rs`, `N/ui_shim/build.rs`, `N/app/src/shell/qml_debug_calls.rs` (new), `N/app/src/shell/qml_debug_calls/tests.rs` (new), `N/app/src/shell/program.rs`, `N/app/src/shell/mod.rs`, `N/app/src/main.rs`, `N/app/src/shell/startup.rs` (restart command only), `N/app/src/shell/ctl_calls/program_calls.rs`, `N/app/src/shell/ctl_calls.rs` (program.restart args only), `N/app/src/shell/ctl_calls/tests.rs`, `N/app/src/watchdog.rs` (freeze line only), `tools/package_native.py` | `StartFlags` for every new flag; QML debug server (S220); `qml.debug.*` (S134); `program.restart {qt_env}` and next-start flags (S135); freeze line; installer keeps `qmltooling` |
| MT-GFX | `N/ui/src/graphics_options.cpp` (new), `N/ui/include/gremlin_ui_graphics_options.h` (new), `N/ui/src/graphics_options.rs` (new bridge), `N/app/src/graphics_start.rs` (new), `N/app/src/graphics_start/tests.rs` (new), `N/core/src/settings_registry/table/actions_global.rs` (one entry), `N/ui/src/backends/options_window/layout.rs` (+ its tests file) | S221 hidden-window graphics release, S222 shared graphics device, S223 software drawing setting and its Options row exactly as `options-interface-software-drawing.png` |
| MT-API | `N/core/src/facts.rs` (new), `N/core/src/facts/tests.rs` (new), `N/app/src/memory_wiring.rs` (new), `N/app/src/shell/memory_calls.rs` (new), `N/app/src/shell/memory_calls/tests.rs` (new), `N/app/src/diag_source.rs`, `N/app/src/trace_program.rs`, `N/app/src/shell/diag_calls.rs`, `N/app/src/shell/diag_calls/{register,trace_read,tests}.rs`, `tools/gremlin_mcp/server.py` | `perf.memory` (S131), `facts.*` (S132) with the facts owner, Save Diagnostics Memory section (S224), wiring of the three sources, MCP tools for all 8 new non-test calls |
| MT-SAFE | `N/core/src/data_folder.rs` (+ its tests), `N/core/src/library_profiles.rs` (recent list only), `N/app/src/shell/start_steps.rs`, `N/app/src/shell/start_steps/tests.rs`, `N/app/src/test_mode.rs` (mod line), `N/app/src/test_mode/test_home.rs` (new), `N/app/src/test_mode/test_home/tests.rs` (new), `N/app/src/test_mode/rig_calls.rs`, `N/app/src/test_mode/engine_build.rs` (fence for test engines, if needed), `N/app/src/shell/program/paths.rs` | S136 `--test-home` preparation, S137 fence, last/recent profile check, `test.paths`, resource search |
| MT-PY | `tools/test_copy.py` (new), `tools/memory_parts.py`, `tools/qml_profile.py` (new), `tools/qtd_summary.py` (new), `tools/qml_leak_check.py` (new), `test/behaviour/harness.py`, `test/parity_ui/harness.py`, `test/unit/test_test_copy.py` (new), `test/unit/test_qml_tools.py` (new), any other Python file that starts the program with `--test-api` / `GREMLIN_TEST_API` (its list, reported) | One way to start a test copy with the real-data check; 30 s settle and Qt switch comparison; profiler wrapper, recording summary, leak check; harnesses switched |
| MT-DOCS | `qml/help/*.js` (the pages it touches), `release-notes/DRAFT-next.md`, `tools/README.md` (new), `claude/control-api-reference.md`, `claude/program-map/*.md` (sections 2, 3, 4, 5, 10, 11 and README counts; never section 8 or 12 text), `claude/glossary.md` (only if a new on-screen word needs it) | Help, What's New lines, tools README (recipes Q-A2.5, Q-B5), reference, program map rows for every file in this table |

Shared files and their single owner: `N/app/src/shell/program.rs`, `N/app/src/main.rs`,
`N/app/src/shell/mod.rs` (MT-DBG); `N/ui/src/lib.rs` (MT-WALK); `N/ui/build.rs` (MT-CENSUS);
`N/core/src/lib.rs` (MT-CORE); `native/Cargo.toml` (MT-WIN); `tools/gremlin_mcp/server.py` (MT-API);
`claude/program-map/*`, `claude/control-api-reference.md` (MT-DOCS). Not touched by anyone:
`claude/todo.md`, `claude/timings.md` (lead), spec section 8 and 12 text.

Every agent: files stay under 1,500 lines (split by subject; tests in their own file); no dead code;
no TMP code expected (if one is needed: `TEMP (TMP-n)` comment and an entry handed to MT-DOCS for
`claude/plans/rust-port-temporary-code.md`); off means off; layer rule; no legacy compatibility.

## 2. Start flags (MT-DBG: `N/app/src/start_flags.rs`)

```rust
pub(crate) struct StartFlags {
    pub qml_debug: Option<QmlDebugAsk>,      // --qml-debug  |  --qml-debug=SET
    pub qt_env: Vec<(String, String)>,       // --qt-env NAME=VALUE (repeatable; checked, section 2.2)
    pub qml_census: bool,                    // --qml-census
    pub release_hidden_graphics: bool,       // --release-hidden-graphics
    pub shared_graphics_device: bool,        // --shared-graphics-device
    pub test_home: Option<PathBuf>,          // --test-home <folder>  |  --test-home=<folder>
    pub test_screen: Option<String>,         // --test-screen <name> (only with --test-home)
    pub asked_by: Option<String>,            // --asked-by=<text> (written by a restart, max 80 chars)
    pub qt_debugger_arg: Option<String>,     // Qt's own -qmljsdebugger=... if present
    pub refused: Vec<String>,                // "<flag>: <why>", each logged once at start (Error)
}
pub(crate) struct QmlDebugAsk { pub services: Services, pub transport: Transport }
pub(crate) enum Services { All, Named(Vec<Service>) }
pub(crate) enum Service { Debugger, Inspector, Profiler, Native, Preview, Messages, EventReplay }
pub(crate) enum Transport { Tcp, Local(String), Native }   // --qml-debug-transport=tcp|local:<name>|native
impl StartFlags {
    pub(crate) fn read(args: &[String], test_mode: bool) -> Self;  // args without the program name
    pub(crate) fn qt_argv(&self, argv: &[String]) -> Vec<String>;  // section 2.3
}
pub(crate) fn next_start_args(argv: &[String], next: &NextStart) -> Vec<String>; // section 2.4
```

- Set names (`--qml-debug=SET`, `services` of `qml.debug.start`): `all` (default) or a comma list of
  `debugger`, `inspector`, `profiler`, `native`, `preview`, `messages`, `eventreplay`. Mapping to Qt
  keys is MT-DBG's (QML-TOOLSET fact 4; `all` = no `services:` list). An unknown name refuses the
  whole flag (server stays off, line in `refused`). `local:<name>`: name matches
  `^[A-Za-z0-9-]{8,64}$`, else refused. `--qml-debug-transport` without `--qml-debug` is refused.
- `--test-home`: the folder must be absolute; with `--test-screen <name>` the copy is on-screen
  (no `QT_QPA_PLATFORM=offscreen`); `--test-screen` without `--test-home` is refused. A bad
  `--test-home` ends the start with exit code 2 and a message on stderr (never a silent fallback
  to the real home).
- `StartArgs` (`start_steps.rs`) already ignores unknown `--` options; nobody edits it for flags.
  `-h` text is unchanged (smallest reading).
- Flags never go to `configuration.json`. `refused` lines and the accepted debug / Qt switches are
  logged at start (system.log Warning for accepted switches, with `asked_by` or "command line").

### 2.1 Who reads which flag

| Flag | Read by | Effect |
|---|---|---|
| `--qml-debug*` | `qml_debug.rs` (MT-DBG) in `make_engine` before `engine_create` | S220 |
| `--qt-env` | program.rs `set_qt_environment` (MT-DBG) via `app_shim::env_set`; `GREMLIN_QT_GLYPH_CACHE_LOG` via `qt_categories::set_start_rules` (MT-HOOKS) | S135 |
| `--qml-census` | `memory_wiring::census_from_start` (MT-API) before `make_engine` | S218 |
| `--release-hidden-graphics`, `--shared-graphics-device` | `graphics_start::before_qt` / `after_qt` (MT-GFX) | S221, S222 |
| `--test-home`, `--test-screen` | `main.rs` (MT-DBG) calls `test_mode::test_home::prepare` (MT-SAFE) first thing | S136 |
| `--asked-by` | `qml_debug.rs` status, the `--qt-env` log line | who asked |

### 2.2 The checked Qt switch list (`pub(crate) const QT_ENV_RULES: &[QtEnvRule]`, MT-DBG)

`QtEnvRule { name, values: Allowed, slow: bool, what: &'static str }`. MT-DBG keeps only names it can
verify in `claude/plans/2026-12-22-qml-tooling/QT-KNOBS.md` or the shipped Qt DLL strings and
reports any it drops. Any other name: refused (`refused` / `Code::Refused`). Bad value: `bad_args`.

| Item in S135 | Name | Allowed | Slow (test copies only) |
|---|---|---|---|
| render loop | `QSG_RENDER_LOOP` | `basic`, `threaded`, `windows` | no |
| depth / stencil buffers | `QSG_NO_DEPTH_BUFFER`, `QSG_NO_STENCIL_BUFFER` | `1` | no |
| sampling | `QSG_SAMPLES` | `0`,`2`,`4`,`8` | no |
| texture atlas, overlay | `QSG_ATLAS_WIDTH`, `QSG_ATLAS_HEIGHT` (64-8192); `QSG_ATLAS_OVERLAY` | number; `1` | no |
| sub-allocation | `QT_D3D_NO_SUBALLOC` | `1` | no |
| frame latency | `QT_D3D_MAX_FRAME_LATENCY` | `0`-`4` | no |
| graphics leak check | `QT_RHI_LEAK_CHECK` | `1` | no |
| disk cache off | `QML_DISABLE_DISK_CACHE` | `1` | no |
| aggressive script clean-up | `QV4_MM_AGGRESSIVE_GC` | `1` | **yes** |
| import tracing | `QML_IMPORT_TRACE` | `1` | no |
| glyph-cache logging | `GREMLIN_QT_GLYPH_CACHE_LOG` (program name: adds the rule `qt.scenegraph.text.glyphcache*=true`) | `1` | no |

Slow switches: on the command line accepted only in test mode; through `program.restart` always
refused (`program.restart` itself is refused in test mode, S61), `Code::Refused`.

### 2.3 Qt's own `-qmljsdebugger` (MT-DBG, `qt_argv`)

Without `--qml-debug`: every `-qmljsdebugger*` argument is dropped before `QtApplication::create`.
With `--qml-debug` and a `-qmljsdebugger=` argument (a Qt tool that started the copy): only
`enableDebugging(true)` is called and Qt's argument configures the server; a `port:` form without
`host:` gets `,host:127.0.0.1`; a `host:` other than `127.0.0.1` is replaced by it. Otherwise the
program starts the server itself: TCP host is the literal `"127.0.0.1"` in `qml_debug.cpp` (never
from an argument), port picked at start (MT-DBG picks the method and says why), never
`WaitForClient`. Qt's warning stays on (`printWarning = true`).

### 2.4 Next start (MT-DBG, in `start_flags.rs`)

```rust
pub(crate) struct NextStart { pub qml_debug: Option<QmlDebugAsk>, pub qt_env: Vec<(String, String)>, pub asked_by: String }
pub(crate) fn set_next_start(next: NextStart);   // process-wide, read once by the restart command
```
`restart_command` (startup.rs) builds the new argv: the running argv minus every `--qml-debug*`,
`--qt-env` pair, `--asked-by=*` and `-qmljsdebugger*`, plus the `NextStart` flags and
`--asked-by=<who>`. A plain `program.restart` therefore starts without the server and switches
(S220 "never remembered"; "stop" = restart without the flag). Other arguments stay as today.

## 3. Core tracer API (MT-CORE)

### 3.1 Names

- Point: `pub const MEMORY: &str = "MEMORY";` in `trace.rs`. Qt categories write to qt.log, no point.
- Categories (`Tracer::categories()` order, after `response-times/<part>`): `memory`,
  `memory/process`, `memory/windows`, `memory/breakdown`, `memory/qml-objects`, `qt-categories`,
  `qt-categories/memory`, `qt-categories/speed`. Parent ticked = all its parts ticked;
  `set_category` handles all eight.
- Saved settings (`debug/trace/...`, registered in `options.rs`, written in `persist()`): `memory`
  (JSON list of part keys, default `[]`), `qt-categories` (JSON list, default `[]`).

```rust
// trace_memory.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryPart { Process, Windows, Breakdown, QmlObjects }
// key(): "process" "windows" "breakdown" "qml-objects"; name(): "Process" "Windows" "Breakdown" "QML objects"; ALL; from_key()
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QtCategory { Memory, Speed }        // key(): "memory" "speed"; name(): "Memory" "Speed"; ALL; from_key()
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryEvent { WindowOpened, WindowClosed, PageLoaded, PageUnloaded, TrayIn, TrayOut, Release }
// key(): "window-opened" "window-closed" "page-loaded" "page-unloaded" "tray-in" "tray-out" "release"
// text(): "window opened" "window closed, after the memory release" "page loaded" "page unloaded"
//         "tray in" "tray out" "memory release"; from_key()
```

### 3.2 Tracer methods (all in core; ticks follow the existing row pattern)

```rust
impl Tracer {
    pub fn memory_ticked(&self) -> Vec<MemoryPart>;
    pub fn set_memory(&self, part: MemoryPart, on: bool);       // persist, memory_sync, run_hooks
    pub fn set_memory_all(&self, on: bool);
    pub fn memory_on(&self, part: MemoryPart) -> bool;          // enabled() && ticked
    pub fn qt_categories_ticked(&self) -> Vec<QtCategory>;
    pub fn set_qt_category(&self, c: QtCategory, on: bool);     // persist, run_hooks
    pub fn set_qt_categories_all(&self, on: bool);
    pub fn qt_category_on(&self, c: QtCategory) -> bool;        // enabled() && ticked
    pub fn set_qt_rules_outside(&self, outside: bool);          // QT_LOGGING_RULES set outside (MT-HOOKS)
    pub fn qt_rules_outside(&self) -> bool;
    pub fn set_memory_sources(&self, sources: MemorySources);   // once at start (MT-API wiring)
    pub fn set_census_pinned(&self, on: bool);                  // --qml-census: counting stays on
    pub fn memory_event(&self, event: MemoryEvent, label: &str);// see 3.4; window thread for window kinds
    pub fn memory_read(&self, breakdown: bool) -> MemoryRead;   // one-off, works unticked; never the window thread
    pub fn memory_windows(&self, top_types: usize) -> Result<WindowsRead, String>; // window thread only
    pub fn memory_breakdown_lines(&self, b: &Breakdown);        // writes only while Breakdown on
    pub fn memory_sampling(&self) -> bool;                      // the Process sampler runs now
    pub fn memory_lines(&self, max: usize) -> Vec<Line>;        // newest MEMORY lines in the ring
}
pub fn event(event: MemoryEvent, label: &str) { crate::trace::global().memory_event(event, label) }
```

`memory_sync()` (private, beside `timing_sync`) runs after every tick change and after
`set_enabled`: starts the sampler only while `enabled() && Process ticked`, cancels it otherwise;
tells the census source `set_counting(pinned || (enabled() && QmlObjects ticked))` when that value
changes; clears all memory state (last line, pending events, due follow-up) when the sampler stops.
The tracer lock is never held while a source is called.

### 3.3 Sources and structs (core; serde `Serialize` with these snake_case field names)

```rust
pub struct MemorySources {
    pub process: Option<Arc<dyn MemorySource>>,
    pub windows: Option<Arc<dyn WindowSource>>,
    pub census: Option<Arc<dyn CensusSource>>,
}
pub trait MemorySource: Send + Sync {
    /// Whole-process numbers now. Any thread but the window thread (PDH costs ms).
    fn process(&self) -> Result<ProcessMemory, String>;
    /// Address-space walk, largest program files, heaps. Tens of ms; never the window thread.
    fn breakdown(&self, top_files: usize) -> Result<Breakdown, String>;
    /// Each screen's device name (as Qt's QScreen::name, e.g. `\\.\DISPLAY2`) and its card.
    fn screen_cards(&self) -> Vec<ScreenCard>;
}
pub trait WindowSource: Send + Sync {
    /// Every top-level window walked now. Window thread only.
    fn windows(&self, top_types: usize) -> Result<Vec<WindowMemory>, String>;
}
pub trait CensusSource: Send + Sync {
    /// Any thread; the impl posts to the window thread and never waits on it.
    fn set_counting(&self, on: bool);
    /// Counts since the mark. Window thread only.
    fn read(&self, top: usize) -> Result<CensusRead, String>;
}

pub struct ProcessMemory {
    pub private_bytes: u64,          // PrivateUsage
    pub private_ram_bytes: u64,      // PrivateWorkingSetSize ("memory in RAM")
    pub working_set_bytes: u64,
    pub graphics: Vec<CardMemory>,   // per card, from PDH "GPU Process Memory" (own pid)
    pub threads: u32,
    pub handles: u32,
    pub drivers: Vec<String>,        // "NVIDIA", "AMD", "Intel": graphics user-mode drivers loaded
    pub cpu_seconds: f64,            // user + kernel
    pub cpu_count: u32,              // logical processors
    pub uptime_s: f64,
}
pub struct CardMemory { pub card: String, pub dedicated_bytes: u64, pub shared_bytes: u64 }
pub struct ScreenCard { pub screen: String, pub card: String }
pub struct Breakdown {
    pub took_ms: f64,
    pub private_bytes: u64, pub mapped_bytes: u64, pub image_bytes: u64,   // committed, by type
    pub committed_bytes: u64,        // the walk's total = private + mapped + image
    pub regions: u32,
    pub files: Vec<FileMemory>,      // largest first, file name only (no folder)
    pub heaps: Vec<HeapMemory>,
}
pub struct FileMemory { pub file: String, pub committed_bytes: u64 }
pub struct HeapMemory { pub process_heap: bool, pub committed_bytes: u64, pub allocated_bytes: u64 }
pub struct WindowMemory {
    pub title: String,
    pub device: String,              // "own" | "shared" | "software" | "not drawn" | "unknown"
    pub api: String,                 // "Direct3D 11", "Software", ...
    pub screen: String,              // QScreen::name()
    pub drawn: [u32; 2],             // physical pixels (size x device pixel ratio)
    pub items: u32,
    pub texts: u32,
    pub types: Vec<TypeCount>,       // top N, most first
    pub pictures: Vec<PictureMemory>,// one per file per window
    pub devices: Vec<DeviceGroup>,   // items under a `gremlinDevice` tag, by device name
    pub data_copies: Vec<DataCopy>,  // the window root's gremlinMemoryCopies(), else empty
}
pub struct TypeCount { pub type_name: String, pub count: u32 }
pub struct PictureMemory { pub file: String, pub decoded: [u32; 2], pub shown: [u32; 2], pub uses: u32 }
pub struct DeviceGroup { pub device: String, pub items: u32, pub pictures: u32, pub decoded_bytes: u64 }
pub struct DataCopy { pub name: String, pub chars: u64 }
pub struct WindowsRead { pub windows: Vec<WindowMemory>, pub took_ms: f64 }
pub struct CensusRead {
    pub counting: bool, pub since_start: bool, pub mark_age_s: f64,
    pub types: Vec<CensusType>,      // most alive first
    pub unclassified_made: u64, pub unclassified_ended: u64, pub other_threads: u64,
}
pub struct CensusType { pub type_name: String, pub file: String, pub made: u64, pub ended: u64, pub alive: i64 }
pub struct MemoryRead {
    pub process: Result<ProcessMemory, String>,     // JSON: object, or {"error": text}
    pub processor_percent: Option<f64>,
    pub breakdown: Option<Result<Breakdown, String>>,
}
```

Rules owned by core (one owner): picture decoded bytes = w x h x 4; "decoded bigger than shown" =
decoded area > 2 x shown area; screen buffers estimate = drawn w x h x 4 x 2 (always printed with
"estimate"); processor % = delta cpu_seconds / (delta wall seconds x cpu_count) x 100 (a one-off
read: since process start); change threshold `CHANGE_BYTES = 1_048_576` on private or RAM; a count
change = threads, handles or the drivers list.

### 3.4 Events and sampling (S215-S218)

- `memory_event` with Tracing off or all parts unticked: one atomic load, return. Nothing kept.
- Process ticked: the event (kind, label, time) is queued; the sampler (`clock.call_every(
  "trace-memory", 1 s, ...)`, so `threads.list` shows it and the virtual clock steps it) writes the
  event line at its next tick, then a second line due 30 s after the event, dropped if another
  event comes first. Every 10 s it reads and writes a line only when `CHANGE_BYTES` or a count
  changed; a full line when 60 s passed since the last written Process line.
- Windows ticked (any thread rule: window kinds are raised on the window thread): `event` calls
  `windows.windows(10)` synchronously and writes one line per window plus its picture, device and
  data-copy lines; screen cards from `process.screen_cards()`. Not repeated at the 30 s line.
- QmlObjects ticked and the census counting: at `WindowClosed`, `census.read(20)` and one line per
  type with `alive > 0` (control "QML objects").
- Breakdown: never timed. `memory_breakdown_lines` writes it when Breakdown is on (called by
  `perf.memory {breakdown}` off the window thread).

Line text (control column, then detail; ` · ` separates fields; MiB with one decimal; change in
brackets):

```
Program        MEMORY  window opened: Device Mapping Editor · private 586.2 MiB (+212.4) · RAM 402.0 MiB (+150.1) · graphics NVIDIA GeForce RTX 4090 165.0 MiB (+0.0), AMD Radeon 22.7 MiB (+0.0) · threads 179 (+72) · handles 2,316 (+40) · drivers NVIDIA, AMD · processor 3 %
Program        MEMORY  window opened: Device Mapping Editor, after 30 s · private 548.0 MiB (-38.2) · ...
Program        MEMORY  sample, changed · ...        |  sample, every minute · ...
<title>        MEMORY  own graphics device · Direct3D 11 on \\.\DISPLAY2 (NVIDIA GeForce RTX 4090) · drawn 2953x1789 px · screen buffers about 40.3 MiB (estimate) · 3,412 items · 402 texts · types QQuickText 402, QQuickRectangle 380, ... · 18 pictures, decoded 61.3 MiB, 5 decoded bigger than shown · walk 3.1 ms
<title>        MEMORY    picture modules/vkb_evo_r/axis_xy.png · decoded 1408x1408 (7.6 MiB) · shown 600x600 · decoded bigger than shown
<title>        MEMORY    device VKB Gladiator EVO R · 120 items · 4 pictures · decoded 12.0 MiB
<title>        MEMORY    data copy session nodes · 1,234,567 characters (about 2.4 MiB)
QML objects    MEMORY  after closing <title>: StatusCard (StatusCard.qml) 2 alive · 12 made · 10 ended
Breakdown      MEMORY  private 300.1 MiB · mapped 447.0 MiB · program files 120.4 MiB · 31,204 regions · took 42 ms
Breakdown      MEMORY    file Qt6Quick.dll 12.1 MiB   |   heap (process heap) committed 80.2 MiB, used 71.0 MiB
```
A failed source read writes one warning line `memory read failed: <why>` (warning = true).

## 4. Native and C++ functions

### 4.1 os_win (MT-WIN)
`pub struct WindowsMemory` with `pub fn new() -> Self`; `impl gremlin_core::trace_memory::MemorySource`.
PDH with `PdhAddEnglishCounterW`, query set up once on first use, collected on the caller's
thread; counters filtered to the own pid. Card names without creating a graphics device; a read
must never load a vendor driver (test: the drivers list is the same before and after a read).
Features added to `native/Cargo.toml`: `Win32_System_ProcessStatus`, `Win32_System_Performance`
(and only what else the card naming needs, reported). Local `#[allow(unsafe_code)]` as
`stall_report.rs`. Handles only the current-process pseudo-handle.

### 4.2 Window walk (MT-WALK; `gremlin_ui_memory_walk.h`)
```cpp
// Window thread only. JSON: {"took_ms": f, "windows": [WindowMemory as 3.3, field names identical]}
QString gremlin_ui_mem_walk(int32_t top_types);
```
Rust: `pub struct QtWindowWalk; impl WindowSource for QtWindowWalk` (parses into core structs).
QML contract: a per-device piece has `property string gremlinDevice: "<device name>"` (grouping by
nearest tagged ancestor); a window root may have `function gremlinMemoryCopies()` returning
`[{name: string, chars: int}]` (the Device Mapping Editor: one entry per copy of its device-map
data). No callback is connected and nothing is walked while unasked (off means off).

### 4.3 Census (MT-CENSUS; `gremlin_ui_qml_census.h`)
```cpp
bool    gremlin_ui_census_start();          // window thread; chains earlier hooks; false if the hook
                                            // version differs or hooks are unavailable
void    gremlin_ui_census_stop();           // window thread; restores the earlier hooks, clears all
void    gremlin_ui_census_mark();           // window thread
QString gremlin_ui_census_read(int32_t top);// CensusRead as 3.3 (JSON field names identical)
QString gremlin_ui_census_now(int32_t top); // {"total","windows","took_ms","types":[{"type_name","file","count"}]}
```
Rust: `pub struct QtCensus; impl CensusSource`; `pub fn start_now() -> bool` (before the event loop,
for `--qml-census`). Hooks record pointers only (no QObject made, no Qt call inside a hook);
classification later on the owning thread; `file` = path relative to the `qml` folder (from the
creating context's base URL), else "". `ui/build.rs` gains the private QtCore include path only if
MT-CENSUS uses `qhooks_p.h` (its choice; it may declare the exported `qtHookData` itself).

### 4.4 Hooks (MT-HOOKS)
- QML slot on `windowTrace`: `memoryEvent(kind: string, label: string)` -> `trace_memory::event(
  MemoryEvent::from_key(kind)?, label)`; unknown kind does nothing.
- helpers.js: `window-opened` after the first frame (beside `responseSince("window.first_frame")`);
  on close the label is held by `window_trace_model.rs` and `window-closed` is raised after the
  memory release that the close requested runs (dropped when the release is skipped).
- PageLoader.qml: `page-loaded` / `page-unloaded` (label = page name).
- `gremlin_ui_mr_release` end (C++) -> extern Rust `gremlin_ui_mem_event("release", "")`; after
  "tray: release done" -> `tray-in`; tray_host.rs leave -> `tray-out`.
- `pub fn release_now(engine: u64) -> bool` in `window_trace_model.rs` (window thread; the existing
  release, for `perf.memory {release}`).
- Logging rules (app.cpp, declared in app_ffi.rs / gremlin_app_shim.h):
  `void qt_logging_rules(rust::Str rules)` sets `QLoggingCategory::setFilterRules(rules)`. `app_init`
  keeps calling it with the program's own rule only.
- `N/app/src/qt_categories.rs`: `pub(crate) const PROGRAM_RULE: &str = "qt.qml.binding.removal.info=true";`
  `pub(crate) fn rules_text(memory: bool, speed: bool, start_rules: &[String]) -> String` (program
  rule always first); `pub(crate) fn set_start_rules(rules: Vec<String>)`;
  `pub(crate) fn wire(tracer: &Tracer)`: `set_qt_rules_outside(env QT_LOGGING_RULES non-empty)` and an
  `on_change` hook applying `rules_text(qt_category_on(Memory), qt_category_on(Speed), ...)` on the
  window thread only when the text changed. Memory set: `qt.qml.gc.statistics`,
  `qt.qml.gc.allocatorStats`, `qt.scenegraph.leaks`, `qt.rhi.vma`, `qt.qml.diskcache`,
  `qt.quick.itemview.lifecycle`, `qt.qml.delegatemodel.recycling`; Speed set: `qt.scenegraph.time.*`,
  `qt.qml.propertybinding` (MT-HOOKS drops any it cannot verify, reported).

### 4.5 QML debug (MT-DBG; `gremlin_qml_debug.h`)
```cpp
// Before the first QQmlEngine. services: "" = all, else Qt keys comma-joined.
// transport: "tcp" | "local:<name>" | "native" | "qt-argument". Returns the address text ("127.0.0.1:<port>",
// "local:<name>", "native") or "" on failure.
rust::String gremlin_qml_debug_start(rust::Str services, rust::Str transport, uint16_t port);
```
`N/app/src/qml_debug.rs`: `pub(crate) struct QmlDebugStatus { on, services: Vec<String>, transport, address, asked_by, since }`;
`pub(crate) fn status() -> Option<QmlDebugStatus>` (set once at start); `pub(crate) fn freeze_note() -> Option<&'static str>`
(`Some("QML debugger on.")` while on). Watchdog main freeze text becomes
`Not responding for 12 s. QML debugger on.` while on. While on: one Warning line in system.log and
the Live Log: `QML debug server on: services <list>, <address>, asked by <who>`. `tools/package_native.py`
keeps `qmltooling` in every install (a test checks the deploy list).

### 4.6 Graphics options (MT-GFX; `gremlin_ui_graphics_options.h`)
```cpp
void gremlin_ui_gfx_use_software();                                   // before the first window
void gremlin_ui_gfx_follow_windows(bool release_hidden, bool shared_device);
```
`follow_windows` installs one application event filter (only when a flag is on) that prepares
each tool window (every `QQuickWindow` except the main window) before its scene graph starts:
release-hidden sets `setPersistentGraphics(false)` / `setPersistentSceneGraph(false)` and releases on
hide; shared-device gives later windows the first window's device (MT-GFX verifies the Qt rule
and whether it needs `QSG_RENDER_LOOP=basic`, set in `before_qt`). Software drawing wins over the
shared device. `N/app/src/graphics_start.rs`: `pub(crate) fn before_qt(flags: &StartFlags)` and
`pub(crate) fn after_qt(config: Option<&Config>, flags: &StartFlags)`.
Setting (registry `Spec`): section `ui`, group `general`, name `software-drawing`, Bool, default
false, description `Saves memory while windows are shown; uses more processor and more memory in the
tray. Takes effect after a restart.`, expose true. Title (ENTRY_TITLES):
`Draw with the processor (software)`. Layout: Interface › Display, after `disable-windows-scaling`
(a switch, as the picture).

## 5. Control API answers (error codes as `gremlin_core::control::Code`)

| Call | Owner, file | Spec flags | Args | Answer |
|---|---|---|---|---|
| `perf.memory` | MT-API, `memory_calls.rs` | `.reads()`, not main thread | `windows?: bool`, `breakdown?: bool`, `release?: bool` | `{"tracing", "sampling", "ticked": [part keys], "process": ProcessMemory \| {"error"}, "processor_percent", "windows"?: [WindowMemory], "windows_took_ms"?, "breakdown"?: Breakdown \| {"error"}, "release"?: {"before": ProcessMemory, "after": ProcessMemory, "released": bool}, "lines": ["HH:MM:SS.mmm  control  MEMORY  detail", ... newest 50]}`. Windows through `window_calls::hop(&QtMainThread, 2 s, ...)`; hop timeout -> `Code::Timeout`. Release: before read, `release_now` on the window thread, after read |
| `facts.read` | MT-API | `.reads()` | `section?: string` | `{"sections": {"memory": {...}}, "names": [...], "kept": [...]}`; unknown section `not_found` |
| `facts.keep` | MT-API | (not reads) | `name: string` (1-40 chars `[A-Za-z0-9 _.-]`, not `now`) | `{"kept": name, "sections": [...], "dropped"?: oldest}`; at most `KEEP_MAX = 4`, a fifth drops the oldest; bad name `bad_args` |
| `facts.compare` | MT-API | `.reads()` | `a: string`, `b: string` (`"now"` = read now) | `{"a", "b", "differences": [{"path": "memory.private_bytes", "a": v, "b": v, "change"?: number}], "same": n}`; unknown name `not_found` |
| `qml.objects` | MT-CENSUS, `qml_objects_calls.rs` | `.reads()`, `.main_thread()` | `mark?: bool`, `since?: bool`, `top?: int 1-200 (20)` | `mark`: `{"counting": true, "marked": true}`; else CensusRead JSON (3.3) plus `"top"`. Census off: `not_ready` "The census is off: tick Memory › QML objects and turn Tracing on, or start with --qml-census." |
| `qml.objects.now` | MT-CENSUS | `.reads()`, `.main_thread()` | `top?: int 1-200 (20)` | `{"total", "windows", "took_ms", "types": [{"type_name","file","count"}]}`; works always, no hooks |
| `qml.debug.status` | MT-DBG, `qml_debug_calls.rs` | `.reads()` | none | `{"on": bool, "services": [...], "transport": "tcp"\|"local"\|"native"\|"qt-argument"\|null, "address": text\|null, "asked_by": text\|null, "since": ISO time\|null, "measuring_note": "memory and speed figures: profiler set alone"}` |
| `qml.debug.start` | MT-DBG | `.ends_program()`, long timeout | `services?: string` (set syntax), `transport?: "tcp"\|"native"\|"local:<name>"`, `save?`, `discard?`, `confirm: bool` | Test mode: `refused`. No `confirm: true`: `refused` naming it. Bad set: `bad_args`. Else as `program.restart` (busy on unsaved work) plus `"qml_debug": {"services", "transport"}` |
| `program.restart` | MT-DBG, `ctl_calls.rs` + `program_calls.rs` | unchanged | adds `qt_env?: {NAME: VALUE}` | Unknown name or slow switch: `refused`; bad value: `bad_args`; answer adds `"qt_env": {...}`. Logged with the caller |
| `test.paths` | MT-SAFE, `rig_calls.rs` | test mode only, `.reads()` | none | `{"home", "marker": bool, "data", "logs", "profiles", "modules", "scripts", "export", "history", "plugins", "library", "updates", "fallbacks": [{"chosen","used"}]}` |

`trace.read` `points` gains `MEMORY` (`diag_calls.rs` `POINTS` becomes 13; help text in
`register.rs`); `trace.set` / `trace.controls` help name the new rows (MT-API). Every new non-test
call gets an MCP tool in `tools/gremlin_mcp/server.py` that calls `_call("<name>", ...)` (the guard
`N/app/tests/control_api_guard.rs` reads server.py only), MT-API.

Facts owner (`N/core/src/facts.rs`, MT-API): `pub type FactReader = Arc<dyn Fn() -> Result<serde_json::Value, String> + Send + Sync>;`
`pub struct Facts` (instance; the program's one via `facts::global()`); `register(&self, section, reader)`
(again replaces), `names()`, `read(Option<&str>)`, `keep(name)`, `compare(a, b)`; kept sets in memory
only. First section: `memory` = `ProcessMemory` JSON + `processor_percent` (registered by
`memory_wiring::wire`).

Save Diagnostics (S224, MT-API): `diag_source.rs` `snapshot_text()` appends a section headed
`Memory` (the same read as `perf.memory` without windows or breakdown: the Process numbers, the
processor percent and the newest MEMORY lines), taken at that moment; it lands in the zip's
`state.txt`, scrubbed like the rest. Not registered with `register_snapshot` (that would read memory
when Tracing turns on, against off means off).

`N/app/src/memory_wiring.rs` (MT-API): `pub(crate) fn wire(tracer: &Tracer, facts: &Facts, qml_engine: usize)`
sets `MemorySources { process: WindowsMemory, windows: QtWindowWalk, census: QtCensus }` and the
`memory` fact section; `pub(crate) fn census_from_start(tracer: &Tracer)` calls
`gremlin_ui::qml_census::start_now()` and `tracer.set_census_pinned(true)`.

## 6. Merge wiring (added by the merge step, never by the agents; exact lines, placed as said)

| File (owner) | Line(s) | From |
|---|---|---|
| `N/core/src/lib.rs` (MT-CORE) | `pub mod facts;` | MT-API |
| `N/ui/src/lib.rs` (MT-WALK) | `pub mod qml_census;` and `pub mod graphics_options;` under the same `#[cfg(feature = "qt_base")]` as other bridges | MT-CENSUS, MT-GFX |
| `N/ui/build.rs` (MT-CENSUS) | `QT_FILES`: `"src/memory_walk.rs"`, `"src/graphics_options.rs"`; `QT_CPP`: `"src/memory_walk.cpp"`, `"src/graphics_options.cpp"` | MT-WALK, MT-GFX |
| `N/app/src/main.rs` (MT-DBG) | `mod memory_wiring;`, `mod graphics_start;`, `mod qt_categories;` (same cfg as their neighbours) | MT-API, MT-GFX, MT-HOOKS |
| `N/app/src/shell/mod.rs` (MT-DBG) | `pub(crate) mod memory_calls;`, `pub(crate) mod qml_objects_calls;` | MT-API, MT-CENSUS |
| `program.rs` `run()` (MT-DBG) | missing resources: log `paths::resource_missing_line(&exe)` instead of today's text | MT-SAFE |
| `program.rs` `early_failure` (MT-DBG) | test mode, first: `if let Err(why) = crate::test_mode::test_home::check_marked(&self.user_profile) { return Some(StartupError::new("Test mode needs a marked test home.", why)); }`; after `DataFolders::new`: `let folders = if self.test_mode() { folders.with_test_home(self.user_profile.clone()) } else { folders };` | MT-SAFE |
| `program.rs` `build_app` (MT-DBG) | before `QtApplication::create`: `crate::graphics_start::before_qt(&self.flags);` and `crate::qt_categories::set_start_rules(...)` from `flags.qt_env`; after it: `crate::graphics_start::after_qt(self.config.as_deref(), &self.flags);` `crate::qt_categories::wire(trace::global());`; before `make_engine`: `if self.flags.qml_census { crate::memory_wiring::census_from_start(trace::global()); }`; after `make_engine` (`qml_engine` = the address it returns): `crate::memory_wiring::wire(trace::global(), gremlin_core::facts::global(), qml_engine);` | MT-GFX, MT-HOOKS, MT-API |
| `program.rs` registration block (MT-DBG) | beside `diag_calls::register`: `super::memory_calls::register(api, super::memory_calls::Parts { qml_engine, test_mode: self.test_mode() });` (`qml_engine` as above, kept in a field if the block cannot see it) `super::qml_objects_calls::register(api);` | MT-API, MT-CENSUS |

## 7. Order, and what each agent may assume

- All 12 start at once from this file. Nobody compiles. Each agent names its tests and, for each,
  why it fails on today's code. Names in sections 2-6 are fixed; a needed change goes to the lead,
  who updates this file for everyone.
- MT-CORE's names are the base: MT-WIN, MT-WALK, MT-CENSUS, MT-ROW, MT-HOOKS, MT-API code against
  section 3 as if it exists. MT-ROW's `TraceEnv` additions: `memory_ticked() -> Vec<String>` (keys),
  `set_memory(part, on)`, `set_memory_all(on)`, `qt_categories_ticked() -> Vec<String>`,
  `set_qt_category(cat, on)`, `set_qt_categories_all(on)`, `qt_rules_outside() -> bool`.
- Tree rows (MT-ROW), after the Response Times parts, exactly as the picture: kind `memory`, text
  `Memory`, count `N of 4`; four `memory-part` rows (`control` = part key) `Process`, `Windows`,
  `Breakdown`, `QML objects`; kind `qt-categories`, text `Qt categories`, count `N of 2`; two
  `qt-category` rows `Memory`, `Speed`. QML `applyTick`: `memory` -> `view.setMemoryAll(on)`,
  `memory-part` -> `view.setMemory(controlKind, on)`, `qt-categories` -> `view.setQtCategoriesAll(on)`,
  `qt-category` -> `view.setQtCategory(controlKind, on)`. Tips: Memory row `What the program's memory
  does at each window, page and tray change`; Qt categories row `Qt's own memory and speed lines,
  written to qt.log`, and while `view.qtRulesOutside`: `QT_LOGGING_RULES is set outside the program
  and overrides these ticks`. POINTS gains `("Memory", &["MEMORY"])` after Response Times.
- MT-SAFE: `DataFolders::with_test_home(self, home: PathBuf) -> Self`, `test_home(&self) -> Option<&Path>`,
  `allows(&self, path: &Path) -> bool` (true without a fence); a folder setting outside the home
  falls back to the default inside it, said once in system.log through the existing `note_fallback`;
  `test_home::prepare(folder: &Path, screen: Option<&str>) -> Result<(), String>` (creates the
  folder, writes `gremlin-test-home.marker` in it, sets `USERPROFILE`, `GREMLIN_TEST_API=1`,
  `GREMLIN_OFFLINE=1`, and `QT_QPA_PLATFORM=offscreen` unless a screen is named);
  `test_home::check_marked(user_profile: &Path) -> Result<(), String>`; `paths::resource_missing_line(exe) -> String`
  (names `GREMLIN_RESOURCE_DIR`); `resource_root` also tries `<exe folder>\..\res`. The last profile
  and Recent entries outside the home are not opened in test mode (a system.log line each).
- MT-PY codes `tools/test_copy.py` first (its other files use it): `start(home, *, exe=None,
  screen=None, qt_env=None, args=(), copy_from=None, timeout_s=60) -> TestCopy` (starts with
  `--test-home`, never sets `USERPROFILE`); `TestCopy.call(name, args=None) -> dict`, `.stop(timeout_s=20)`,
  context manager; `real_data_fingerprint(folder) -> str` over relative path, size and mtime, before
  start and after stop, `RealDataChanged` on a difference (it excludes what the user's own running
  program writes, `logs\` at least, and lists the exclusions in its report). The leak check reports
  round 1 apart from later rounds (setting 13). `memory_parts.py` default settle 30 s (setting 14);
  the switch comparison takes `--qt-env NAME=VALUE` sets and the two graphics flags as rows.
  `qml_profile.py` always passes the profiler set and an output file.
- MT-DOCS writes map rows for every new file in section 1 and the reference entries from section 5;
  after the merge the lead checks the names against the code.
- Merge order (lead): MT-CORE, MT-WIN, MT-SAFE, MT-DBG, MT-ROW, MT-HOOKS, MT-WALK, MT-CENSUS,
  MT-GFX, MT-API, MT-PY, MT-DOCS; then section 6 lines; then the compile check (clippy + fmt).

## 8. Tests each statement needs (one per statement, failing on today's code)

| Spec | Test (owner) |
|---|---|
| S214 | fake `MemorySource` counts 0 reads while unticked or Tracing off, and no timer in `threads::list()` (MT-CORE) |
| S215 | virtual clock: event line, 30 s line, dropped follow-up, 10 s change-only, 60 s full line (MT-CORE); own-process counters read (MT-WIN) |
| S216 | Qt off-screen (assert offscreen first): a 400x400 picture shown at 100x100 is flagged, item count exact, tagged device grouped (MT-WALK); line text (MT-CORE) |
| S217 | breakdown private + mapped + image = committed; the exe is in the files list (MT-WIN) |
| S218 | a window made and closed twice leaves its types listed; census off answers `not_ready` (MT-CENSUS) |
| S219 | rules text restored when unticked; outside rules flagged (MT-HOOKS); rows exactly as the picture (MT-ROW) |
| S220 | no flag drops `-qmljsdebugger`; with the flag the host is 127.0.0.1 and a non-loopback connection is refused (MT-DBG) |
| S221, S222 | flags reach `follow_windows` (MT-GFX) |
| S223 | the setting picks software drawing at the next start; Interface › Display order (MT-GFX) |
| S224 | the zip's state.txt has a Memory section (MT-API) |
| S131-S137 | one test per call including refusals: test mode, names off the list, unmarked home (owners in section 5); `--test-home` writes the marker and implies test mode (MT-SAFE) |

## 9. Spec questions (smallest reading chosen; spec unchanged; for the user)

1. "1 MB" in S215 is read as 1 MiB (1,048,576 bytes), since the lines show MiB.
2. Every new row acts only while Tracing is on (the tab's rule), the Qt categories row included.
3. "The row says so" (S219): the Qt categories row's tip says it; the row layout stays as the picture.
4. "Off-screen unless a screen is named" (S136): a new `--test-screen <name>`; the program only stops forcing off-screen; `tools/test_copy.py` places the windows.
5. Breakdown (S217) has no button: asked through `perf.memory {breakdown}`; while ticked it is also written as MEMORY lines.
6. `qml.objects {mark}` with the census off answers `not_ready`; an API call never starts counting.
7. "Tool window" (S221) = every top-level window except the main window (the tray already releases the main window).
8. S215's list has no GDI or USER object counts, so the lines leave them out.
9. The local socket name comes from the tool that listens: `--qml-debug-transport=local:<name>`.
10. Glyph-cache logging is a program-named switch `GREMLIN_QT_GLYPH_CACHE_LOG=1` that adds one rule; the only slow switch is `QV4_MM_AGGRESSIVE_GC`.
11. The resource search change (`..\res`) has no spec line; it is read as part of S136 (a test copy starts from the deploy folder).
12. "Window closed" lines are written after the memory release that the close asked for.
13. "A few at most" (S132) is 4 kept sets; a fifth drops the oldest and the answer says which.
14. Who asked is carried into the restarted copy by `--asked-by=<text>`.
