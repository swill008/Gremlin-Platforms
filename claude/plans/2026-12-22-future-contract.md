# Future rows: shared contract for parallel writers (FT-CONTRACT, 2026-12-22)

Behaviour is the approved spec only: `claude/plans/2026-12-22-future-picked-spec.md` (user-approved
2026-12-22; every open setting answered a); settings 4, 14, 17, 21 by the user's picks). The model is
`claude/plans/2026-12-22-build-now-contract.md`. Paths: `N` = `native/crates`. Writers code against
the names here; nobody runs cargo; one batch build after the merge. Where the spec is silent this
contract picks the smallest reading (section 9, for the user; the spec is not changed).

Rules for every writer: one owner per file (section 1); files stay under 1,500 lines, split by
subject, tests in their own file (declare `#[cfg(test)] mod tests;` in the file you own, so no
parent file changes); no dead code; no TEMP code expected (if one is needed: `TEMP (TMP-n)` comment
and an entry handed to FT-DOCS for `claude/plans/rust-port-temporary-code.md`); off means off (an
unticked row hooks, reads, keeps and times nothing, at most one check per event); layer rule
(hardware, input module, wiring, output module, driver; never vJoy directly); no legacy
compatibility; never History. Each writer reports, per new test, why it fails on today's code, and
the Cargo dependencies and `windows` features it needs (section 6.2 adds them).

Not editable by anyone in this batch (branches being built now; use their public functions; a
needed change goes in the report): `N/os_win/src/stall_report.rs` (mem/fx-stall),
`N/app/src/qt_categories.rs` (mem/fx-qtcat), `tools/qtd_summary.py` (mem/fx-qtd).

## 1. File ownership (one owner per file)

(new) = new file. "Merge-only" files are edited only by the merge step, with the lines in section 6.

| Group | Owns (writes) | Spec |
|---|---|---|
| FT-ROWS | `N/core/src/trace.rs`, `N/core/src/trace/{switches,state,options,storage,lines}.rs`, `N/core/src/trace/rows.rs` (new), `N/core/src/trace/rows/tests.rs` (new), `N/core/src/trace/tests.rs`, `N/core/src/trace_response.rs` (+ its tests file), `N/app/src/shell/diag_calls.rs`, `N/app/src/shell/diag_calls/register.rs`, `N/app/src/shell/diag_calls/trace_controls.rs`, `N/app/src/shell/diag_calls/trace_read.rs`, `N/app/src/shell/diag_calls/tests.rs` | 01 S225 back end (rows, ticks, points, saved ticks, `trace.set` names), the two Response Times parts and their step ids (S229, S230), help texts (2.9) |
| FT-STARTUP | `N/app/src/shell/program.rs` (start marks only; section 6 lines are the merge's), `N/app/src/shell/startup.rs`, `N/app/src/shell/start_steps.rs`, `N/app/src/shell/start_steps/tests.rs` | 01 S230 |
| FT-WINOPEN | `N/ui/src/window_trace_model.rs`, `N/ui/src/window_trace_model/*.rs`, `N/ui/src/window_trace.cpp`, `N/ui/include/gremlin_ui_window_trace.h`, `qml/helpers.js`, `qml/PageLoader.qml` | 01 S229 (open-step split; setting 37 check), S232 (trim after close), page events for FT-FRAMES |
| FT-TOOLFLAGS | `N/core/src/tool_flags.rs` (new), `N/core/src/tool_flags/tests.rs` (new), `N/app/src/start_flags.rs`, `N/app/src/start_flags/tests.rs`, `N/input_tester/src/args.rs`, `N/input_tester/src/memory_lines.rs` (new) + `memory_lines/tests.rs` (new), `N/input_tester/Cargo.toml`, `N/os_win/src/input_tester_link.rs` (+ its tests), `N/app/src/tester_wiring.rs` | 02 S155 wave 1 (shared flag reader in core, `--trim-after-close`, `--qml-debug-ready`, `--memory-lines`, pass-on to the tester, process memory lines) |
| FT-TESTER (wave 2) | new crate `N/qt_tools/` (all files), the moved files (2.14), `N/ui/build.rs`, `N/ui/src/lib.rs`, `N/ui_shim/build.rs`, `N/ui_shim/src/lib.rs`, `N/app/Cargo.toml`, `N/input_tester/Cargo.toml`, `N/input_tester/build.rs`, `N/input_tester/src/{main,app}.rs`, `N/input_tester/src/memory_lines.rs`, `N/app/src/qml_debug.rs`, `N/app/src/memory_wiring.rs`, `N/app/src/shell/qml_objects_calls.rs` (paths only), `native/Cargo.toml` (members only) | 02 S155 wave 2: QML debug start, census and window walk moved to one shared crate; tester window lines and its QML debug warning line |
| FT-FRAMES | `N/core/src/trace_frames.rs` (new) + `trace_frames/tests.rs` (new), `N/ui/src/frame_counter.cpp` (new), `N/ui/include/gremlin_ui_frame_counter.h` (new), `N/ui/src/frame_counter.rs` (new), `N/app/src/frames_wiring.rs` (new), `N/app/src/shell/frames_calls.rs` (new) + `frames_calls/tests.rs` (new) | 01 S226, 13 S146 |
| FT-USERACT | `N/core/src/trace_user.rs` (new) + tests (new), `N/ui/src/user_trace.rs` (new QML object), the shared QML controls it hooks (its list, reported; never a file another group owns), `N/ui/src/main_window/backend/action_list.rs`, `N/ui/src/main_window/backend/commands.rs` | 01 S227 (first step: trace the click path; report) |
| FT-SYSTEM | `N/core/src/trace_system.rs` (new) + tests (new), `N/os_win/src/system_watch.rs` (new) + tests (new), `N/app/src/system_row.rs` (new) + tests (new) | 01 S228 |
| FT-GFXSTATS | `N/ui/src/graphics_stats.cpp` (new), `N/ui/include/gremlin_ui_graphics_stats.h` (new), `N/ui/src/graphics_stats.rs` (new), `N/core/src/trace_memory.rs`, `N/core/src/trace_memory/tests.rs`, `N/app/src/memory_wiring.rs`, `N/app/src/shell/memory_calls.rs`, `N/app/src/shell/memory_calls/tests.rs` | 01 S231 (merged only if the lead's first read on Direct3D 11 shows numbers, setting 16) |
| FT-PREVRUN | `N/app/src/previous_run.rs` (new) + tests (new), `N/app/src/shell/crash_calls.rs` (new) + tests (new), `N/app/src/shell/quit.rs` | 01 S233, 13 S140 |
| FT-DUMPS | `N/os_win/src/crash_dump.rs`, `N/os_win/src/crash_dump/*`, `N/app/src/shell/dump_calls.rs` (new) + tests (new) | 01 S234, 13 S154, S156 |
| FT-ZIP | `N/os_win/src/diagnostics.rs`, `N/os_win/src/diagnostics/*`, `N/os_win/src/privacy_check.rs` (new) + tests (new), `N/os_win/src/diag_readme.rs` (new) + tests (new), `N/app/src/diag_source.rs`, `N/app/src/shell/diag_calls/bundle.rs` (+ `bundle/tests.rs` new) | 01 S236 (README placement, counts-only lines), S238 (computer-name scrub), S240 back end, setting 27 a (no `*.dmp` in the logs part) |
| FT-DOCTOR | `N/core/src/doctor.rs` (new) + `doctor/tests.rs` (new), `N/app/src/doctor_checks.rs` (new), `N/app/src/doctor_checks/{folders,versions,copies,logs,settings_switch}.rs` (new) + tests (new), `N/app/src/shell/doctor_calls.rs` (new) + tests (new), `test/unit/test_doctor_pages.py` (new) | 01 S236 owner and first checks, 13 S139 |
| FT-DOCTOR2 | `N/core/src/doctor_profile.rs` (new) + tests (new), `N/app/src/doctor_checks/{profile,settings,drivers,plugins,access}.rs` (new) + tests (new) | 01 S236 (profile, drivers, plugins items), S237 |
| FT-ENV | `N/os_win/src/environment.rs` (new) + tests (new), `N/core/src/start_records.rs` (new) + tests (new), `N/core/src/facts.rs`, `N/core/src/facts/tests.rs`, `N/app/src/env_wiring.rs` (new), `N/app/src/shell/env_calls.rs` (new) + tests (new) | 01 S238, 13 S141 `env.changes`, the shared capped files (02 S154 cap) |
| FT-DEVHIST | `N/app/src/device_history.rs` (new) + tests (new), `N/app/src/shell/devhist_calls.rs` (new) + tests (new) | 02 S154, 13 S141 `devices.history` |
| FT-WINERR | `N/os_win/src/event_extract.rs` (new) + tests (new), `N/app/src/shell/env_events_calls.rs` (new) + tests (new) | 01 S239 back end, 13 S158 |
| FT-WINCTL | `N/app/src/shell/window_place_calls.rs` (new) + tests (new), `N/app/src/shell/tray_calls.rs` (new) + tests (new), `N/ui/src/window_plumbing/tools/place.rs` (new) + tests (new), `N/app/src/tray_host.rs` (+ its tests) | 13 S142, S153 |
| FT-OPENIDS | `qml/open_ids.js` (new), `qml/Main.qml`, `N/ui/src/window_plumbing/tools/window_calls.rs`, `N/ui/src/window_plumbing/tools/tests.rs`, `N/app/src/shell/window_calls.rs`, `N/app/src/shell/ctl_calls.rs` (`commands` only), `N/app/src/shell/ctl_calls/tests.rs`, `test/unit/test_open_ids.py` (new) | 13 S143 |
| FT-DRILLS | `N/app/src/test_mode/drill_calls.rs` (new) + `drill_calls/tests.rs` (new) | 13 S144 |
| FT-PATH | `N/core/src/wiring.rs`, `N/core/src/wiring/dispatch.rs`, `N/core/src/wiring/runtime.rs`, `N/core/src/wiring/observe.rs` (new), `N/core/src/wiring/path_record.rs` (new) + tests (new), `N/app/src/shell/path_calls.rs` (new) + tests (new) | 06 S196, 13 S147, the run observer every input-path feature uses |
| FT-BSTATS | `N/core/src/wiring/binding_stats.rs` (new) + tests (new), `N/app/src/shell/bstats_calls.rs` (new) + tests (new) | 06 S197, 13 S149 |
| FT-REPLAY | `N/core/src/session_file.rs` (new) + tests (new), `N/app/src/session_record.rs` (new) + tests (new), `N/app/src/shell/session_calls.rs` (new) + tests (new) | 13 S148 |
| FT-APIROW | `N/core/src/control.rs`, `N/core/src/control/tests.rs`, `N/core/src/control_safe.rs` (new) + tests (new), `N/ctl/src/client.rs`, `N/app/src/api_row.rs` (new) + tests (new) | 13 S138, setting 32 a (S8 safe list) |
| FT-DIFF | `N/core/src/profile_diff.rs` (new) + tests (new), `N/app/src/shell/diff_calls.rs` (new) + tests (new) | 13 S150 |
| FT-OSCDIAG | `N/app/src/osc_diagnose.rs` (new) + tests (new), `N/app/src/shell/osc_diag_calls.rs` (new) + tests (new), `N/os_win/src/net_facts.rs` (new) + tests (new), `N/os_win/src/osc_traffic.rs` (per-sender counts only, if missing) | 09 S194, 13 S151 |
| FT-THREADS | `N/core/src/threads.rs` (+ tests), `N/core/src/clock.rs` (timer runs and overruns only), `N/core/src/input_thread.rs` (queue depth only), `N/os_win/src/thread_times.rs` (new) + tests (new), `N/app/src/shell/diag_calls/threads.rs` (+ `threads/tests.rs` new), `N/app/src/shell/cpu_calls.rs` (new) + tests (new) | 01 S235, 13 S145 |
| FT-LOGSEARCH | `N/app/src/shell/ctl_calls/log_calls.rs`, `N/app/src/shell/ctl_calls/log_calls/search.rs` (new) + `search/tests.rs` (new) | 13 S155 |
| FT-QMLDBG | `N/app/src/qml_debug.rs`, `N/app/src/shell/qml_debug_calls.rs`, `N/app/src/shell/qml_debug_calls/tests.rs`, `N/qt_tools/src/qml_debug_ready.cpp` (new), `N/qt_tools/include/gremlin_qml_debug_ready.h` (new), `N/qt_tools/src/qml_debug_ready.rs` (new; the cxx bridge) | 13 S157, 01 S241 back end, the doctor's "server on" check |
| FT-PLUGROW | `N/app/src/plugin_trace.rs` (new) + tests (new), `N/app/src/plugin_host/{events,worker,call_log,port_more}.rs`, `N/app/src/plugin_host/tests.rs`, `N/app/src/scripts.rs` (script event path only) | 15 S55 |
| FT-FILES | `N/core/src/module_file_io.rs` (+ its tests), `N/core/src/config/writing.rs`, `N/core/src/history/files.rs`, `N/core/src/file_trace.rs` (new) + tests (new), `test/unit/test_one_safe_save.py` (new) | 01 S242 |
| FT-E2E | `test/behaviour/test_future_calls.py` (new) | end-to-end: every new call on a real test copy (section 5), refusals included |
| FT-MCP | `tools/gremlin_mcp/server.py` (tool lines only), `tools/gremlin_mcp/more_tools.py` (new), `tools/gremlin_mcp/selftest.py` (new), `tools/gremlin_mcp/mcp_ctl_client.py`, `tools/gremlin_mcp/pipe_wire.py`, `tools/gremlin_mcp/README.md`, `N/app/tests/control_api_guard.rs`, `test/unit/test_gremlin_mcp_more.py` (new) | repo script: MCP self-check; MCP tools for every new non-test call; `client: "mcp"` |
| FT-FLAKE | `tools/flake_hunt.py` (new), `tools/load_guard.py` (new), `test/run_tests.py`, `test/unit/test_flake_tools.py` (new) | repo script: flaky-test and load tools |
| FT-OPENALL | `tools/open_every_window.py` (new), `test/unit/test_open_every_window.py` (new) | repo script: open-every-window check |
| FT-BUNDLE | `tools/bundle_report.py` (new), `test/unit/test_bundle_report.py` (new) | repo script: support report reader |
| FT-DUMPREAD | `tools/resolve_freeze.py`, `test/unit/test_resolve_freeze_dmp.py` (new) | repo script: dump reader |
| FT-SOAK | `tools/soak.py` (new), `test/unit/test_soak.py` (new) | repo script: soak runner |
| FT-SCALE | `tools/ui_scale_sweep.py` (new), `test/unit/test_ui_scale_sweep.py` (new) | repo script: UI scale sweep |
| FT-SPEC | `claude/program-map/*.md` (section 8 and 12 copy of the approved text with the tag, and sections 2, 3, 4, 5, 10, 11 and README counts for every file in this table), `claude/glossary.md` | spec pages, map rows, glossary rows 31, 32, 350 and the new names |
| FT-DOCS | `qml/help/*.js` (pages it touches), `release-notes/DRAFT-next.md`, `claude/control-api-reference.md`, `tools/README.md` | Help, What's New lines, reference entries (section 5), tools README |
| FT-TRACEUI (visible) | `N/ui/src/trace_window.rs` (+ tests), `N/ui/src/trace_model.rs`, `N/ui/src/backends/trace.rs` (+ tests), `qml/LiveLogTrace.qml`, `test/parity_ui/test_trace_tab.py` | 01 S225 on screen (picture 1) |
| FT-DIAGUI (visible) | `qml/DialogSaveDiagnostics.qml`, `N/ui/src/diagnostics_window.rs`, `N/ui/src/diagnostics_window/*`, `N/ui/src/diagnostics_model.rs`, `N/ui/src/backends/diagnostics.rs` (+ tests) | 01 S239 part, S240 dialog (picture 2) |
| FT-DEBUGMENU (visible) | `qml/main_commands.js`, `qml/Main.qml` (the line), `N/ui/src/main_window/backend/commands.rs` (toggle only) | 01 S241 (pictures 3, 4); after FT-OPENIDS and FT-USERACT are merged |
| FT-TESTERSIGN (visible) | the Input Tester's window QML (`qml/tester/*`, the file that holds the window) and `N/input_tester/src/qt_model.rs` (one property) | 02 S155 sign (setting 36 a); after FT-TESTER |
| FT-LOCKOWNERS (later) | `N/core/src/sync.rs` (+ tests), `N/core/Cargo.toml` (feature `lock-owners`), `N/app/src/shell/dump_calls.rs`, `N/os_win/src/stall_report.rs` (after mem/fx-stall is merged) | 01 S243 |
| FT-QMLAOT (later) | `N/ui/build.rs`, `tools/package_native.py`, `test/unit/test_qml_compiled.py` (new) | 01 S244 |

Merge-only (section 6): `N/core/src/lib.rs`, `N/os_win/src/lib.rs`, `N/app/src/main.rs`,
`N/app/src/shell/mod.rs`, `N/app/src/test_mode.rs`, `N/app/src/test_mode/calls.rs`,
`N/app/src/shell/profile_calls.rs`, `N/ui/src/window_plumbing/tools.rs` (the tools mod file),
`N/ui/src/lib.rs` and `N/ui/build.rs` (wave 1; FT-TESTER owns them in wave 2), `native/Cargo.toml`
and every crate `Cargo.toml` not owned above, and the registration / wire lines in `program.rs`.
Not touched by anyone: `claude/todo.md`, `claude/timings.md` (lead).

## 2. Names, data shapes, calls

All answer structs derive `serde::Serialize` with the snake_case field names written here.

### 2.1 Trace rows and points (FT-ROWS; `N/core/src/trace.rs`, `trace/rows.rs`)

```rust
// trace.rs, beside MEMORY
pub const API: &str = "API";
pub const FRAMES: &str = "FRAMES";
pub const PATH: &str = "PATH";
pub const USER: &str = "USER";
pub const SYSTEM: &str = "SYSTEM";
pub const PLUGIN: &str = "PLUGIN";
pub const FILE: &str = "FILE";

// trace/rows.rs (re-exported: pub use rows::Row;)
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Row { Api, Redraws, Path, UserActions, System, PluginActivity, Files }
// ALL in this order (the Trace tab's order, after Memory and Qt categories)
// key():   "api" "redraws" "path" "user-actions" "system" "plugin-activity" "files"
// name():  "API" "Redraws" "Path" "User actions" "System" "Plugin activity" "Files"
// point(): API FRAMES PATH USER SYSTEM PLUGIN FILE
// from_key()

impl Tracer {
    pub fn row_ticked(&self, row: Row) -> bool;
    pub fn rows_ticked(&self) -> Vec<Row>;
    pub fn set_row(&self, row: Row, on: bool);          // persist, rows_sync, run_hooks
    /// enabled() && ticked: ONE atomic load (a bit mask kept by rows_sync after every
    /// tick change and after set_enabled). Every hook's first and only check while off.
    pub fn row_on(&self, row: Row) -> bool;
    /// One line at the row's point; does nothing unless row_on(row).
    pub fn row_line(&self, row: Row, control: &str, detail: &str, warning: bool);
}
```

- Saved setting `debug/trace/rows` (JSON list of row keys, default `[]`), registered in `options.rs`,
  written in `persist()`, loaded at start like the others.
- `categories()`: after `qt-categories/<category>`, one entry per row in `Row::ALL` order, name =
  `key()`. `set_category` handles the seven names. `trace.on {category}` and `trace.set {rows}` work
  through these (no change to `ctl_calls.rs`).
- `diag_calls.rs` `POINTS` becomes 20: today's 13 then `API, FRAMES, PATH, USER, SYSTEM, PLUGIN,
  FILE`. `trace.read`'s help lists them.

### 2.2 Response Times parts (FT-ROWS; `trace_response.rs`)

- `Part` gains `CallsPerWindowOpen` (key `calls-per-window-open`, name `Calls per window open`) and
  `Startup` (key `startup`, name `Startup`); `ALL` = 9 in this order (today's 7, then these two).
- `pub fn freezes(self) -> bool`: false for the two. Freeze detection and stack sampling start only
  when a ticked part `freezes()` (setting 38); the two measure only their own steps.
- Step ids (FT-ROWS adds them to the step table; FT-STARTUP and FT-WINOPEN place them):

| Id | Part | `what` |
|---|---|---|
| `startup.before_logs` | Startup | `process start until the logs opened` (the one figure, S230) |
| `startup.settings` | Startup | `settings read` |
| `startup.qt_app` | Startup | `Qt application made` |
| `startup.devices` | Startup | `devices found` |
| `startup.drivers` | Startup | `output drivers opened` |
| `startup.qml_engine` | Startup | `QML engine made` |
| `startup.main_window` | Startup | `main window loaded` |
| `startup.first_frame` | Startup | `main window's first frame` |
| `startup.profile` | Startup | `profile loaded` |
| `startup.services` | Startup | `control API, OSC and plugins started` |
| `startup.run` | Startup | `Run started` |
| `open.command` | CallsPerWindowOpen | `command to component` |
| `open.create` | CallsPerWindowOpen | `window made` |
| `open.first_frame` | CallsPerWindowOpen | `first frame` |

- `pub fn startup_figure(tracer: &Tracer, process_start: SystemTime)` writes `startup.before_logs`
  once, only while Startup is ticked (FT-STARTUP calls it from `restore_trace`).
- RESPONSE line of a window open (FT-WINOPEN, while Calls per window open ticked):
  `Device Mapping Editor RESPONSE  opened in 812 ms · command to component 40 ms · window made 520 ms · first frame 252 ms · 1,204 calls from QML: Backend.device_list 300 (40 ms), ...`
  (the calls part only if setting 37's check passes; else it ends after the steps).

### 2.3 Row line texts (control column, then detail; ` · ` separates fields)

```
gremlin-ctl     API     {"kind":"call","t_ms":1234,"caller":"gremlin-ctl","call":"window.open","args":{"id":"tools.options"},"ms":41.2,"result":"ok"}
Main window     FRAMES  57 frames · longest 21.4 ms · pages built 1 · torn down 0
Main window     FRAMES  drawing without input: 60 frames a second for 5 s (a layout or binding loop?)   (warning)
VKB Gladiator   PATH    button 3 = 1 · claim free · mode Default · binding "Fire" ran · Map to vJoy ran · vJoy 1 button 3 = on · 0.21 ms
Options         USER    button tools.save "Save"   |   tab "Interface"   |   value outputMode changed
Program         SYSTEM  display \\.\DISPLAY2 changed: 2560x1440 at 150 % -> 3840x2160 at 150 %
Elite plugin    PLUGIN  event device_changed · 0.4 ms   |   call state · 2.1 ms · ok   |   error: <text> (script.py line 12)   (warning)
library         FILE    Library\index.json · 12,345 bytes · pid 4120 · normal · ok
```
API lines are one `session_file::Entry::Call` as JSON (2.12), so a recording can read them.

### 2.4 Frames (FT-FRAMES; `core/src/trace_frames.rs`)

```rust
pub const LOOP_FPS: u32 = 30;           // [30]
pub const LOOP_SECONDS: u32 = 5;        // [5]
pub fn frame(window: &str, frame_ms: f64);          // window thread; from the C++ frameSwapped hook
pub fn page_event(window: &str, page: &str, built: bool); // FT-WINOPEN calls it where pages load/unload
pub fn input_seen(window: &str);                    // user input resets that window's loop watch
pub fn counts(window: Option<&str>, after: Option<u64>) -> FramesRead;
#[derive(Serialize)] pub struct FramesRead { pub measuring: bool, pub next: u64, pub windows: Vec<WindowFrames> }
#[derive(Serialize)] pub struct WindowFrames { pub window: String, pub frames: u64, pub longest_ms: f64, pub pages_built: u32, pub pages_torn_down: u32, pub seconds: Vec<SecondFrames> }
#[derive(Serialize)] pub struct SecondFrames { pub n: u64, pub at: String, pub frames: u32, pub longest_ms: f64 }
```
All four functions return at once unless `row_on(Row::Redraws)`. C++ (`gremlin_ui_frame_counter.h`):
`bool gremlin_ui_frames_follow(bool on);` (window thread; connects or disconnects `frameSwapped`
and the input event filter on every `QQuickWindow`, and on windows made later while on).
`N/app/src/frames_wiring.rs`: `pub(crate) fn wire(tracer: &Tracer)` (an `on_change` hook posting
`follow(row_on(Redraws))` to the window thread when it changes).

### 2.5 User actions (FT-USERACT; `core/src/trace_user.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserKind { Button, MenuItem, Tick, Tab, Shortcut, Value }   // key(): "button" "menu-item" "tick" "tab" "shortcut" "value"
pub fn used(window: &str, kind: UserKind, id: &str, shown_text: &str); // Value writes "<id> changed"; never a value or typed text
```
QML object `UserTrace` (`N/ui/src/user_trace.rs`, a cxx-qt QML singleton) with
`used(window: string, kind: string, id: string, text: string)`; unknown kind does nothing. Hooks:
the action list's run (`action_list.rs`), the command list's run (`commands.rs` `run_command_id`
and the shortcut path), and the shared QML value controls (text field, drop-down list, number box,
slider, tab bar). First step: trace whether a click passes one shared point; report it.

### 2.6 System (FT-SYSTEM)

```rust
// core/src/trace_system.rs
#[derive(Clone, Debug, PartialEq)]
pub enum SystemEvent {
    Sleep, Wake, DisplayOff, DisplayOn, Locked, Unlocked, RemoteStart, RemoteEnd,
    ScreenAdded { name: String, size: [u32; 2], scale: u32 },
    ScreenRemoved { name: String },
    ScreenChanged { name: String, before: ([u32; 2], u32), after: ([u32; 2], u32) },
    ClockJump { seconds: f64 },
}
pub fn line(event: &SystemEvent) -> String;            // the detail text (2.3)
// os_win/src/system_watch.rs
pub struct SystemWatch;                                 // Drop stops it; its thread via gremlin_core::threads
pub fn start(sink: Arc<dyn Fn(SystemEvent) + Send + Sync>) -> Result<SystemWatch, String>;
// app/src/system_row.rs
pub(crate) fn wire(tracer: &Tracer);                    // on_change: start while row_on(System), drop when off
pub(crate) fn handle(event: SystemEvent);               // writes the SYSTEM line; also called by test.power_event / test.display
```
Message-only window: `WM_POWERBROADCAST`, `RegisterPowerSettingNotification(GUID_CONSOLE_DISPLAY_STATE)`,
`WTSRegisterSessionNotification` (lock, unlock, remote connect and disconnect), `WM_DISPLAYCHANGE`
plus a screen list compare, `WM_TIMECHANGE` and a wall-against-monotonic check for clock jumps (over 2 s).

### 2.7 Qt graphics statistics (FT-GFXSTATS)

```rust
// core/src/trace_memory.rs
#[derive(Clone, Debug, Default, Serialize)]
pub struct GraphicsStats { pub reported: bool, pub allocators: Vec<AllocatorStats>, pub blocks: u64, pub buffers: u64, pub used_bytes: u64, pub unused_bytes: u64 }
#[derive(Clone, Debug, Serialize)] pub struct AllocatorStats { pub name: String, pub bytes: u64 }
pub trait GraphicsStatsSource: Send + Sync { fn stats(&self) -> Vec<(String /* window title */, GraphicsStats)>; } // window thread only
// MemorySources gains: pub graphics: Option<Arc<dyn GraphicsStatsSource>>,
```
Window line gains ` · Qt graphics: used 12.0 MiB, unused 3.1 MiB, 41 blocks, 120 buffers` or
` · Qt graphics: none reported`. `perf.memory {windows}` adds `"graphics": GraphicsStats` per window.
C++: `QString gremlin_ui_graphics_stats();` (JSON list `[{"title", "stats"}]`, from
`QQuickWindow::rhi()->statistics()`). Merged only if the lead's first read on Direct3D 11 shows
numbers (setting 16 a).

### 2.8 Tool flags (FT-TOOLFLAGS)

```rust
// core/src/tool_flags.rs: MOVED here from app start_flags.rs (no copy): QmlDebugAsk, Services,
// Service, Transport and their parsing; start_flags.rs re-exports them (pub(crate) use) so app code keeps its names.
pub struct ToolFlags {
    pub qml_debug: Option<QmlDebugAsk>,   // --qml-debug | --qml-debug=SET (+ --qml-debug-transport)
    pub qml_census: bool,                 // --qml-census
    pub test_home: Option<PathBuf>,       // --test-home <folder> | --test-home=<folder>
    pub memory_lines: bool,               // --memory-lines (tester only)
    pub refused: Vec<String>,
}
impl ToolFlags { pub fn read(args: &[String]) -> Self; pub fn args(&self) -> Vec<String>; /* the same flags as text, to pass on */ }
// app start_flags.rs: StartFlags gains
pub trim_after_close: bool,               // --trim-after-close (S232)
pub qml_debug_ready: bool,                // --qml-debug-ready (S157)
pub(crate) fn tester_args(&self) -> Vec<String>; // --qml-debug*, --qml-census, --test-home <folder>: what the program passes on
```
`--memory-lines` without `--gremlin-dir`: the tester writes nothing and says so on start (stderr and
its window title is unchanged). `--test-home` gives the tester the user folder only (no test mode,
no fake drivers). The program passes `tester_args()` after `--gremlin-dir` when it starts the tester.
Tester memory lines in tester.log: `MEMORY  window opened: <title> · private ...` with the same text
as `trace_memory`'s line functions (process lines in wave 1; window lines in wave 2).

### 2.9 Help texts FT-ROWS writes in `register.rs`

- `threads.list`: "The program's threads and timers now: each thread's processor time, each timer's
  runs and overruns, the input queue's depth and highest depth, the last 20 threads that ended (with
  reason and time), the input thread's and the window thread's heartbeats (silent_ms) and how many
  driver events the input queue dropped (dropped_events). Other threads' beats are not kept; thread
  stacks are program.stacks."
- `support.bundle`: replace "The Windows user name is replaced by <user name>" with "The Windows user
  name and the computer name are replaced by <user name> and <computer name>"; add at the end "The
  answer gives the privacy check's counts per kind, with file and line, never the matched text."
- `trace.read` points: the 20 names. `perf.response`: the 9 parts.

### 2.10 Control API caller and observer (FT-APIROW; `core/src/control.rs`, `control_safe.rs`)

```rust
// A request may carry "client": 1-40 chars [a-z0-9:-]; gremlin-ctl sends "gremlin-ctl", the MCP
// client sends "mcp". In-process callers set it with with_caller; default "program".
pub fn with_caller<R>(caller: &str, f: impl FnOnce() -> R) -> R;   // thread-local; plugins: "plugin:<name>"
pub fn current_caller() -> String;
pub struct CallSeen<'a> { pub caller: &'a str, pub call: &'a str, pub args: &'a Value, pub took: Duration, pub result: &'a str /* "ok" or the code */ }
pub type CallObserver = Arc<dyn Fn(&CallSeen<'_>) + Send + Sync>;
impl ControlApi { pub fn add_observer(&self, observer: CallObserver); } // after each top-level dispatch, outside the one-call lock; with none, one check
// control_safe.rs
pub fn values_shown(call: &str) -> bool;                  // the declared safe list (a const slice of call names)
pub fn shown_args(call: &str, args: &Value) -> Value;     // values for safe calls; else {"<name>": null, ...}
```
Safe list rule: a call is on it only if none of its arguments can hold typed text, a path, a profile
value or a name the user gave (`window.type`, `profile.load`, `support.bundle {name}` are not).
S8's line (setting 32 a) uses `shown_args`: names only are written as `{path, text}`.
`N/app/src/api_row.rs`: `pub(crate) fn wire(api: &ControlApi, tracer: &Tracer)` adds the observer
that writes one API line while `row_on(Api)` (2.3).

### 2.11 Run observer and reason record (FT-PATH; `core/src/wiring/observe.rs`, `path_record.rs`)

```rust
pub trait RunObserver: Send + Sync {
    fn event(&self, _seen: &EventSeen) {}            // every event the wiring takes
    fn dropped(&self, _device: &str, _why: &str) {}
    fn binding_ran(&self, _binding: &BindingId) {}
    fn path(&self, _record: &PathRecord) {}          // only when a record was built
    fn run_stopped(&self) {}                         // the profile stopped
}
pub struct Observers;                                 // global(): add(Arc<dyn RunObserver>) -> ObserverId, remove(id), active() (one Relaxed load), wants_path()
pub fn observers() -> &'static Observers;
#[derive(Clone, Debug, Serialize)] pub struct EventSeen { pub t_ms: u64, pub device: String /* uuid text */, pub device_name: String, pub kind: String /* axis|button|hat */, pub index: u32, pub value: f64, pub keyboard: bool }
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)] pub struct BindingId { pub device: String, pub control: String /* "button 3" */, pub mode: String, pub n: u32 }
#[derive(Clone, Debug, Serialize)] pub struct PathRecord {
    pub device: String, pub device_name: String, pub control: String, pub raw: f64,
    pub claim: ClaimStep, pub mode: String, pub bindings: Vec<BindingReason>,
    pub actions: Vec<String>, pub outputs: Vec<String>, pub steps_us: Vec<(String, u64)>,
}
#[derive(Clone, Debug, Serialize)] #[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClaimStep { Free, Claimed { by: String }, NoClaimStep }   // NoClaimStep: Xbox outputs
#[derive(Clone, Debug, Serialize)] pub struct BindingReason { pub binding: BindingId, pub ran: bool, pub why: Reason }
#[derive(Clone, Debug, Serialize)] #[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason { Ran, AnotherMode { mode: String }, ConditionFalse { condition: String }, Paused, OutOfRange, Other { text: String } }
impl Runtime { pub fn explain(&self, device: &str, control: &str, value: Option<f64>) -> Result<PathRecord, String>; } // runs nothing
```
The Path row builds a record only when `row_on(Row::Path)` and the control is ticked on the Trace
tab; unticked, one check, no allocation (the test counts allocations).

### 2.12 Session file (FT-REPLAY; `core/src/session_file.rs`)

```rust
pub const FORMAT: &str = "gremlin-session-1";
#[derive(Clone, Debug, Serialize, Deserialize)] #[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    Header { format: String, started: String, program_version: String, test_mode: bool, note: String },
    Input { t_ms: u64, device: String, control: String, value: f64 },
    Call { t_ms: u64, caller: String, call: String, args: Value, ms: f64, result: String },
    Window { t_ms: u64, call: String, args: Value },
}
pub fn to_line(entry: &Entry) -> String;               // one JSON object, no newline
pub fn parse_line(line: &str) -> Result<Entry, String>;
pub const NOTE: &str = "This file holds what was pressed and which calls were made.";
pub const MAX_MINUTES: u64 = 30; pub const KEPT: usize = 5;
```
Files: `<data folder>\diagnostics\session-YYYYMMDD-HHMMSS.jsonl`. Window actions = the `window.*`
control calls (kind `window`). Keyboard events (`EventSeen.keyboard`) are not recorded outside test mode.

### 2.13 Doctor (FT-DOCTOR; `core/src/doctor.rs`)

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)] #[serde(rename_all = "snake_case")]
pub enum Outcome { Ok, Warning, Problem }
#[derive(Clone, Debug, Serialize)] pub struct CheckResult { pub area: String, pub check: String, pub result: Outcome, pub detail: String, pub fix: String, pub source: String }
#[derive(Clone, Copy, Debug)] pub struct Scope { pub profile: bool, pub settings: bool } // full lines allowed; doctor.run: both true
pub type CheckFn = Arc<dyn Fn(&Scope) -> Vec<CheckResult> + Send + Sync>;
pub struct DoctorCheck { pub page: &'static str, pub area: &'static str, pub name: &'static str, pub run: CheckFn }
pub struct Doctor;  // register(check) (same page + name replaces), run(area: Option<&str>, scope: &Scope) -> Report (a panicking check gives one Problem "check failed")
pub fn global() -> &'static Doctor;
#[derive(Serialize)] pub struct Report { pub checks: Vec<CheckResult>, pub counts: Counts }
#[derive(Serialize)] pub struct Counts { pub ok: u32, pub warning: u32, pub problem: u32 }
impl Report { pub fn text(&self) -> String; }        // the README block, starting "Doctor:"
```
Every check module exposes `pub(crate) fn checks() -> Vec<DoctorCheck>`; the merge registers them
(6.1). Pages and areas: 01 `folders`, `versions`, `copies`, `logs`, `log-when-not-responding`,
`previous-run` (FT-PREVRUN), `qml-debug` (FT-QMLDBG), `settings`, `access`; 04 `profile` (Health's
findings and the S237 profile checks); 06 `drivers`; 09 `osc` (FT-OSCDIAG); 15 `plugins`. Pages with
none get `Doctor checks: none, because <reason>.` (FT-SPEC): 02, 03, 05, 07, 08, 10, 12, 13, 14.
The guard `test/unit/test_doctor_pages.py` reads `page: "NN"` in `native/crates/**/*.rs` and those
lines. Allowed log errors (setting 19): `doctor_checks/logs.rs` `ALLOWED: &[(&str /* text */, &str /* to-do */)]`.
Counts only when a scope part is off: `profile: 2 problems, not included`.

### 2.14 Shared Qt tools crate (FT-TESTER, wave 2)

New crate `N/qt_tools` (`gremlin_qt_tools`, cxx-qt): moved there (git mv, then path fixes):
`ui/src/memory_walk.{cpp,rs}`, `ui/src/memory_walk/tests.rs`, `ui/include/gremlin_ui_memory_walk.h`,
`ui/src/qml_census.{cpp,rs}`, `ui/src/qml_census/tests.rs`, `ui/include/gremlin_ui_qml_census.h`,
`ui_shim/src/qml_debug.cpp`, `ui_shim/include/gremlin_qml_debug.h`, `ui_shim/src/qml_debug_ffi.rs`.
Module paths: `gremlin_qt_tools::{memory_walk, qml_census, qml_debug}`; C++ names unchanged.
The program and the Input Tester both depend on it. FT-QMLDBG's `qml_debug_ready*` are in `gremlin_qt_tools` too (moved from ui_shim 2026-12-22, GX-MOVE: the C++ calls the crate's QML debug start, and ui_shim cannot depend on it).

## 3. Native and C++ functions in short

| Group | Function |
|---|---|
| FT-WINOPEN | `pub fn set_trim_after_close(on: bool)` in `window_trace_model.rs`; after the release that follows a tool window's close, `gremlin_ui_trim_working_set()` once when on |
| FT-DUMPS | `crash_dump.rs`: crash dumps add `MiniDumpWithHandleData \| MiniDumpWithFullMemoryInfo` (no more memory contents); `pub fn write_dump_now(path: &Path) -> Result<u64, String>` (from a helper thread) |
| FT-THREADS | `os_win/src/thread_times.rs`: `pub fn process_threads() -> Vec<OsThread>` (`OsThread { os_id: u32, name: Option<String>, cpu_s: f64 }`, Toolhelp32 + `GetThreadTimes` + `GetThreadDescription`); `threads.rs` keeps each thread's `os_id` at start (`GetCurrentThreadId` under `cfg(windows)`) |
| FT-ENV | `os_win/src/environment.rs`: `pub fn read(qt_drawing: &str, screens: Value) -> Environment` |
| FT-WINERR | `os_win/src/event_extract.rs`: `pub fn read(days: u32, limit: usize, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String>`; `pub fn part_text(entries: &[EventEntry]) -> String`; `DAYS = 7`, `LIMIT = 200` |
| FT-OSCDIAG | `os_win/src/net_facts.rs`: `pub fn port_owner(port: u16) -> Option<String>` (program name), `pub fn addresses() -> Vec<String>`, `pub fn firewall_rule_for(exe: &Path) -> Option<bool>` |
| FT-QMLDBG | `bool gremlin_qml_debug_ready();` (before the first engine) and `rust::String gremlin_qml_debug_start_now(rust::Str services, uint16_t port);` (127.0.0.1 only; "" on failure) |
| FT-ZIP | `privacy_check.rs`: `pub fn check(entries: &[(String, String)], names: &[String], computer: &[String], allowed: &[PathBuf]) -> PrivacyReport`; `pub const COMPUTER: &str = "<computer name>"`; `pub fn computer_names() -> Vec<String>`; `diagnostics.rs` `pub fn file_list(source: &dyn DiagSource, ticked: &[&str]) -> Vec<(String, u64)>`; `DiagSource` gains `fn doctor_text(&self, scope: Scope) -> Option<String> { None }` |
| FT-FILES | `module_file_io::write_bytes` gets `#[track_caller]` (the part = the caller's file stem) and writes the FILE line; `pub fn append_guarded(path: &Path, data: &[u8], clock: &dyn Clock) -> Result<(), WriteError>` (History) |

## 4. Order, and what each group may assume

- Wave 1: every non-visible, non-later group except FT-TESTER, all at once from this commit. Names in
  sections 2-3 are fixed; a needed change goes to the lead, who updates this file for everyone.
- FT-ROWS is the base: everyone codes against 2.1-2.2 as if they exist. FT-PATH's observer (2.11),
  FT-APIROW's caller and observer (2.10), FT-REPLAY's session file (2.12), FT-DOCTOR's types (2.13),
  FT-ENV's `start_records` (5, `devices.history`) and FT-TOOLFLAGS's flags (2.8) likewise.
- FT-TESTER (wave 2) starts after the wave-1 merge and compile check, on the merged branch the lead
  names. Visible groups start only after the user's picture OK: FT-TRACEUI after FT-ROWS is merged;
  FT-DIAGUI after FT-ZIP and FT-WINERR; FT-DEBUGMENU after FT-OPENIDS, FT-USERACT and FT-QMLDBG;
  FT-TESTERSIGN after FT-TESTER. Later groups after the rest (S243 also after mem/fx-stall).
- Gates: S231 merges only if the lead's Direct3D 11 read shows numbers (setting 16); S229's call count
  only if FT-WINOPEN's code check finds one hook (setting 37); S157's internal-header question and
  service list are checked on a test copy at the batch build; S227's shared click point is traced first.
- Latency (setting 13): at the batch build the lead measures `perf.latency` before and after for
  FT-PATH, FT-BSTATS, FT-USERACT, FT-THREADS, FT-REPLAY, FT-PLUGROW; a row is not merged if, unticked
  (or as built for the always-on counters), the median moves more than the run-to-run spread.
- "Test automation gaps" row: nothing to write; the lead reproduces Add Script's file dialog with
  `test.answer_dialog` on a test copy at the batch build; if it reproduces, a failing test against
  13 S48 goes to the numbered queue.
- Merge order (lead): FT-ROWS, FT-APIROW, FT-REPLAY, FT-PATH, FT-BSTATS, FT-FILES, FT-THREADS,
  FT-TOOLFLAGS, FT-QMLDBG, FT-STARTUP, FT-WINOPEN, FT-FRAMES, FT-USERACT, FT-SYSTEM, FT-DRILLS,
  FT-GFXSTATS, FT-PREVRUN, FT-DUMPS, FT-DOCTOR, FT-DOCTOR2, FT-ENV, FT-DEVHIST, FT-WINERR, FT-ZIP,
  FT-WINCTL, FT-OPENIDS, FT-OSCDIAG, FT-PLUGROW, FT-DIFF, FT-LOGSEARCH; section 6 lines; compile check
  (clippy + fmt); then FT-MCP, the six tool groups, FT-E2E, FT-SPEC, FT-DOCS; then FT-TESTER.

## 5. Control API calls (error codes as `gremlin_core::control::Code`)

`R` = `.reads()`; `W` = writes; `C` = needs `confirm: true` (else `refused` naming it); test-only
calls are registered only in test mode (else `unknown_call`, 13 S32).

| Call | Owner, file | Flags | Args | Answer, errors |
|---|---|---|---|---|
| `doctor.run` | FT-DOCTOR, `doctor_calls.rs` | R | `area?: string` | `{"checks": [CheckResult], "counts": {"ok","warning","problem"}}`; unknown area `not_found` |
| `crash.list` | FT-PREVRUN, `crash_calls.rs` | R | `limit?: int 1-100 (20)` | `{"dumps": [{"file","time","bytes"}], "crash_log": [text], "panics": [text], "on_request": [{"file","time","bytes"}]}` newest first |
| `state` (changed) | merge line, `profile_calls.rs` | R | | adds `"previous_exit": {"clean": bool, "last_start": iso\|null, "dump": file\|null, "crash_line": text\|null}` |
| `devices.history` | FT-DEVHIST, `devhist_calls.rs` | R | `since?: iso`, `device?: string`, `limit?: int 1-2000 (200)` | `{"lines": [{"time","change": "arrived"\|"removed"\|"present at start","name","vendor_id","product_id","kind","ids"}], "file_bytes": n}` |
| `env.changes` | FT-ENV, `env_calls.rs` | R | `a?: int`, `b?: int` (0 = newest start; default 1 and 0) | `{"a": time, "b": time, "differences": [{"path","a","b"}], "same": n}`; fewer than two starts `not_ready`; out of range `not_found` |
| `env.events` | FT-WINERR, `env_events_calls.rs` | R, `.waits()` | `since?: iso` (default 7 days back), `limit?: int 1-200 (200)` | `{"since", "entries": [{"time","source","id","level","text"}], "capped": bool}`; read failure `failed` |
| `window.move` | FT-WINCTL, `window_place_calls.rs` | W, C outside test mode, main thread | `window: string`, `x?: int`, `y?: int`, `screen?: string` (x and y, or screen) | `{"window","x","y","screen"}`; not the program's window `not_found`; both or neither form `bad_args` |
| `window.state` | FT-WINCTL | W, C outside test mode, main thread | `window`, `state: normal\|minimized\|maximized\|hidden` | `{"window","state"}`; `hidden` on the main window `refused` with the reason |
| `screens.list` | FT-WINCTL | R, main thread | | `{"screens": [{"name","x","y","width","height","scale","refresh","primary","windows": [title]}]}`; also the facts section `screens` |
| `tray.set` | FT-WINCTL, `tray_calls.rs` | W, C outside test mode | `state: in\|out` | `{"trayed": bool}`; `in` with no tray icon `refused` with the reason |
| `tray.state` | FT-WINCTL | R | | `{"shown": bool, "trayed": bool, "tooltip": text}` |
| `window.open` (changed) | FT-OPENIDS | | `id`, `args?: object` | page and editor ids too; answers when the page shows; unknown id `not_found` naming both lists |
| `commands` (changed) | FT-OPENIDS | R | | adds `"open_ids": [{"id","kind": "page"\|"editor","args": [name]}]` |
| `test.stall` | FT-DRILLS, `drill_calls.rs` | test only, `.waits()` | `thread: window\|input\|api`, `ms: int 1-30000` | `{"thread","ms"}` after the stall |
| `test.panic` | FT-DRILLS | test only | | `{"thread": name, "panicked": true}` (a short-lived test thread) |
| `test.log_flood` | FT-DRILLS | test only, `.waits()` | `lines: int 1-100000`, `seconds?: number 0-60` | `{"written": n}` |
| `test.power_event` | FT-DRILLS | test only | `event: sleep\|wake` | `{"event"}` (through `system_row::handle`) |
| `test.display` | FT-DRILLS | test only | `change: added\|removed\|changed`, `screen: string`, `width?`, `height?`, `scale?` | `{"change","screen"}` |
| `threads.list` (v2) | FT-THREADS, `diag_calls/threads.rs` | R | | today's fields, each thread adds `"os_id","cpu_s"`; adds `"timers": [{"name","runs","overruns"}]`, `"input_queue": {"depth","highest"}`, `"ended": [{"name","reason": "ended"\|"panicked","at"}]` (last 20) |
| `perf.cpu` | FT-THREADS, `cpu_calls.rs` | R, `.waits()` | `seconds: number 0.1-60` | `{"seconds", "threads": [{"name","os_id","share_percent","cpu_s"}]}` busiest first, all threads of the process; a second while one runs `busy` |
| `perf.frames` | FT-FRAMES, `frames_calls.rs` | R | `window?: string`, `after?: int` | `FramesRead` (2.4) |
| `binding.explain` | FT-PATH, `path_calls.rs` | R | `device: string` (uuid or name), `control: string` ("button 3"), `value?: number` | `PathRecord` (2.11); no profile running `not_ready`; unknown device or control `not_found` |
| `session.record` | FT-REPLAY, `session_calls.rs` | W | `start?: true` \| `stop?: true` (exactly one) | start `{"recording": true, "path", "ends_at"}`; stop `{"recording": false, "path", "entries", "seconds"}`; start while recording `busy`; stop while not `not_ready` |
| `session.replay` | FT-REPLAY | W, C outside test mode | `path: string`, `expect?: string`, `confirm?` | `{"replayed": n, "mode": "exact"\|"inputs", "released": n, "difference": {"t_ms","output","expected","got"}\|null}`; outside test mode with no Run `not_ready`; bad file `bad_args` |
| `bindings.stats` | FT-BSTATS, `bstats_calls.rs` | R (W for start, stop) | `start?: true` \| `stop?: true` \| `read?: true` (default read) | `{"counting": bool, "since": iso\|null, "ends_at": iso\|null, "bindings": [{"binding": BindingId,"runs","last_run"}], "never_ran": [BindingId], "devices": [{"device","heard","dropped"}]}`; read before start: `{"counting": false, ...}` with the text "not counting" in `"note"`; limit 1 h |
| `profile.diff` | FT-DIFF, `diff_calls.rs` | R | `a: string` (path or `"open"`), `b: string` | `{"a","b","differences": [{"path": "modes.Default.bindings[2].actions[0].button","a","b"}], "same": n}`; unreadable file `not_found` |
| `history.diff` | FT-DIFF | R | `a: int`, `b: int` (History entry numbers) | same shape, read through History's owner; unknown entry `not_found` |
| `osc.diagnose` | FT-OSCDIAG, `osc_diag_calls.rs` | R (W with `send_test`) | `send_test?: bool`, `target?: string` | `{"on","port","listening","held_by"\|null,"addresses","listener_address","firewall_rule": bool\|null,"allowed_senders","senders_seen": [{"address","last","good","bad","blocked"}],"send_targets","send_test"?: {"target","replied": bool,"ms"}}`; `send_test` outside test mode `refused`; target not on this PC `bad_args` |
| `program.stacks` | FT-DUMPS, `dump_calls.rs` | R, `.waits()`, never main thread | | `{"build_id","threads": [{"name","os_id","frames": [text],"named": bool}],"wait_chain": [text],"how_to_name"?: text}`; a second while one runs `busy` |
| `program.dump` | FT-DUMPS | W, C | `confirm` | `{"path","bytes","note"}` (the note says a dump can hold file names and profile data and is never added to Save Diagnostics) |
| `qml.debug.start` (changed) | FT-QMLDBG | as today | adds `now?: bool` | `now` without `--qml-debug-ready`: `refused`; `now` allowed in a test copy (the restart form stays refused there); answer as `qml.debug.status` |
| `log.since` (changed) | FT-LOGSEARCH | R | adds `which?: "all"\|<today's choices>`, `pattern?: string` (regular expression), `since?: iso`, `context?: int 0-10` | with `after`: unchanged; without: `{"lines": [{"file","line","text","before"?,"after"?}], "capped": bool, "searched": [file]}` newest first, at most 500 lines and 4 MB read per file; bad pattern `bad_args` |
| `perf.memory` (changed) | FT-GFXSTATS | | | each window adds `"graphics"` |
| `support.bundle` (changed) | FT-ZIP, `bundle.rs` | | | adds `"privacy": {"counts": {"user_name","computer_name","email","network_address","serial","full_path"}, "places": [{"kind","file","line"}]}` (never the text) |
| `trace.set`, `trace.on`, `trace.read`, `perf.response` (changed) | FT-ROWS | | | the new rows, points and parts |

Every new non-test call gets an MCP tool (FT-MCP) in `tools/gremlin_mcp/more_tools.py`, imported by
`server.py`; FT-MCP points `N/app/tests/control_api_guard.rs` at both files. MCP self-check:
`gremlin_call {name, args}`, `qt.log`, `hello`, `help` tools and `python -m tools.gremlin_mcp.server --selftest`
(prints the Python in use, its import path and whether the program answers).

## 6. Merge wiring (added by the merge step, never by the groups; exact lines)

### 6.1 Lines

| File (owner) | Line(s) | From |
|---|---|---|
| `N/core/src/lib.rs` | `pub mod tool_flags; pub mod trace_frames; pub mod trace_user; pub mod trace_system; pub mod doctor; pub mod doctor_profile; pub mod start_records; pub mod session_file; pub mod control_safe; pub mod profile_diff; pub mod file_trace;` | FT-TOOLFLAGS, FT-FRAMES, FT-USERACT, FT-SYSTEM, FT-DOCTOR, FT-DOCTOR2, FT-ENV, FT-REPLAY, FT-APIROW, FT-DIFF, FT-FILES |
| `N/core/src/wiring.rs` (FT-PATH) | `pub mod binding_stats;` | FT-BSTATS |
| `N/app/src/doctor_checks.rs` (FT-DOCTOR) | `mod profile; mod settings; mod drivers; mod plugins; mod access;` and, in `register_all`, one `for c in <name>::checks() { doctor.register(c); }` each | FT-DOCTOR2 |
| `N/os_win/src/lib.rs` | `pub mod system_watch; pub mod environment; pub mod event_extract; pub mod net_facts; pub mod thread_times; pub mod privacy_check; pub mod diag_readme;` (same cfg as neighbours) | FT-SYSTEM, FT-ENV, FT-WINERR, FT-OSCDIAG, FT-THREADS, FT-ZIP |
| `N/ui/src/lib.rs` | `pub mod frame_counter; pub mod user_trace; pub mod graphics_stats;` under the `qt_base` cfg | FT-FRAMES, FT-USERACT, FT-GFXSTATS |
| `N/ui/build.rs` | `QT_FILES`: `"src/frame_counter.rs"`, `"src/user_trace.rs"`, `"src/graphics_stats.rs"`; `QT_CPP`: `"src/frame_counter.cpp"`, `"src/graphics_stats.cpp"` | same |
| `N/ui/src/window_plumbing/tools.rs` | `pub mod place;` | FT-WINCTL |
| `N/qt_tools/src/lib.rs`, `N/qt_tools/build.rs` | `pub mod qml_debug_ready;` and its cxx bridge `src/qml_debug_ready.rs` / `src/qml_debug_ready.cpp` | FT-QMLDBG |
| `N/app/src/main.rs` | `mod frames_wiring; mod system_row; mod previous_run; mod doctor_checks; mod env_wiring; mod device_history; mod session_record; mod api_row; mod osc_diagnose; mod plugin_trace;` (same cfg as neighbours) | the groups named |
| `N/app/src/shell/mod.rs` | `pub(crate) mod frames_calls; crash_calls; dump_calls; doctor_calls; env_calls; devhist_calls; env_events_calls; window_place_calls; tray_calls; path_calls; bstats_calls; session_calls; diff_calls; osc_diag_calls; cpu_calls;` (one `#[cfg(feature = "qt")] pub(crate) mod` line each) | the groups named |
| `N/app/src/test_mode.rs` | `mod drill_calls; // 13 S144: fire drills` | FT-DRILLS |
| `N/app/src/test_mode/calls.rs` `register_calls` | `super::drill_calls::register(api, engine);` | FT-DRILLS |
| `N/app/src/shell/profile_calls.rs` `state` answer | `map.insert("previous_exit".into(), crate::previous_run::state_json());` | FT-PREVRUN |
| `program.rs` start (FT-STARTUP), where the lock file is taken | `let previous = crate::previous_run::at_start(&folders.logs_dir());` | FT-PREVRUN |
| `program.rs` `build_app`, after `qt_categories::wire` | `gremlin_ui::window_trace_model::set_trim_after_close(self.flags.trim_after_close); crate::qml_debug::set_ready(self.flags.qml_debug_ready); crate::frames_wiring::wire(trace::global()); crate::system_row::wire(trace::global()); crate::env_wiring::wire(gremlin_core::facts::global(), &folders.logs_dir());` | FT-WINOPEN, FT-QMLDBG, FT-FRAMES, FT-SYSTEM, FT-ENV |
| `program.rs` registration block, after `qml_objects_calls::register` | `crate::api_row::wire(api, trace::global()); crate::session_record::wire(api);` then one `super::<x>_calls::register(api, ...)` per new call file, with the parts each one's `register` takes (its report names them); `crate::doctor_checks::register_all(gremlin_core::doctor::global());` and `gremlin_core::doctor::global().register(...)` for each of `previous_run::checks()`, `qml_debug::checks()`, `osc_diagnose::checks()` | all call groups |
| `program.rs` after the runtime starts | `crate::device_history::follow(&runtime, &folders.logs_dir());` and `gremlin_core::wiring::observe::observers()` users are added by their own `wire` | FT-DEVHIST |
| `N/os_win/src/diagnostics.rs` `PARTS` (FT-ZIP) | the `windows-errors` part (`Windows errors`, unticked, collector `event_extract::part_text`) | FT-DIAGUI (visible; added only after its picture OK) |

### 6.2 Dependencies (merge-only)

- `native/Cargo.toml` `[workspace.dependencies]`: `regex = "1"` (log search, FT-LOGSEARCH;
  `tools/collect_licences.py` picks it up); `windows` features as each os_win group reports
  (expected: `Win32_System_Power`, `Win32_System_RemoteDesktop`, `Win32_System_EventLog`,
  `Win32_System_Diagnostics_ToolHelp`, `Win32_NetworkManagement_IpHelper`,
  `Win32_NetworkManagement_WindowsFirewall`, `Win32_System_SystemInformation`).
- `N/app/Cargo.toml`: `regex.workspace = true`.

## 7. Tests per statement (one each, failing on today's code; owner in brackets)

| Spec | Test |
|---|---|
| 01 S225 | fresh start: all 7 rows and 2 ticks unticked; with all unticked, fake sources count 0 reads and 0 hooks; ticking Startup or Calls per window open starts no freeze sampling [FT-ROWS]; rows on screen as picture 1 [FT-TRACEUI] |
| 01 S226 | a window redrawing every frame for 6 s with no input writes the loop warning; idle writes no FRAMES line; unticked, `follow(false)` and no frame signal [FT-FRAMES] |
| 01 S227 | an action press writes one USER line with its id; a shortcut writes its command id; typing writes "changed", never the text; no History entry [FT-USERACT] |
| 01 S228 | ticked: `system_row::handle(Sleep)` and a screen change write SYSTEM lines; unticked nothing and no watcher [FT-SYSTEM]; `test.power_event` reaches it [FT-DRILLS] |
| 01 S229 | a window open with the tick writes one RESPONSE line with the open steps; `perf.response` lists the part [FT-WINOPEN, FT-ROWS] |
| 01 S230 | Startup and Keep tracing on ticked: the start steps in order plus the one figure; either unticked: nothing kept [FT-STARTUP] |
| 01 S231 | a fake stats source reaches the window line; empty gives "none reported" [FT-GFXSTATS] |
| 01 S232 | with the flag one fake trim call after the release; without, none [FT-WINOPEN] |
| 01 S233 | a left marker gives `clean: false` with the newest dump; a clean exit removes it; a requested restart is clean [FT-PREVRUN] |
| 01 S234 | a dump written by the test holds a handle stream and a memory-info stream [FT-DUMPS]; the logs part takes no `*.dmp` [FT-ZIP] |
| 01 S235 | an overrunning timer shows its overruns; a panicking thread is listed ended "panicked" [FT-THREADS] |
| 01 S236 | the guard fails on a page with no check and no "none, because" [FT-DOCTOR]; a data folder outside the data folder is a problem [FT-DOCTOR]; README.txt starts with the doctor's list; profile unticked gives counts only [FT-ZIP] |
| 01 S237 | a mode no binding reaches is a profile problem; an unwritable settings file is a settings problem [FT-DOCTOR2] |
| 01 S238 | two starts with a changed driver version: `env.changes` names it; only 20 starts kept; the computer name replaced in the zip [FT-ENV, FT-ZIP] |
| 01 S239 | a fake display-driver reset entry answered with the user name replaced; a device serial becomes `<serial>` [FT-WINERR]; the part unticked by default [FT-DIAGUI] |
| 01 S240 | a part holding the user name is found; an install-folder path is not; README contents give sizes; `support.bundle` holds counts and places, not text [FT-ZIP] |
| 01 S241 | the command list has the checkable item; ticking restarts with `--qml-debug` and the default services (fake restart) [FT-DEBUGMENU; back end FT-QMLDBG] |
| 01 S242 | the guard fails on a data-file write outside the shared save and its allowed list; a save with Files ticked writes one FILE line naming the part; a History append goes through `append_guarded` [FT-FILES] |
| 01 S243, S244 | as the spec [FT-LOCKOWNERS, FT-QMLAOT] |
| 02 S154 | a fake plug and unplug write two lines; past the shared cap the oldest go [FT-ENV cap, FT-DEVHIST lines and call] |
| 02 S155 | `--memory-lines --gremlin-dir` writes MEMORY lines at a window open; without the flag none; the program passes the flags on (fake start) [FT-TOOLFLAGS, FT-TESTER] |
| 06 S196 | a false condition gives "condition false"; an Xbox output has no claim step; unticked, allocation counter 0 [FT-PATH] |
| 06 S197 | after start, one button pressed 3 times counts 3 and the others are listed as never ran; before start nothing [FT-BSTATS] |
| 09 S194 | a port held by another socket gives its program; test-mode send to a loopback echo replies within 2 s; outside test mode refused [FT-OSCDIAG] |
| 13 S138-S158 | the spec's tests for each call, in the owner's call tests file (section 5 owners); every call end to end on a test copy [FT-E2E] |
| 15 S55 | ticked: a plugin event and call write PLUGIN lines naming it; unticked none [FT-PLUGROW] |
| Scripts | each tool's unit test on fakes (no program start in unit tests) [tool groups]; MCP: `--selftest` output and one tool per new call (guard) [FT-MCP] |

## 8. Lines kept for others

- FT-SPEC copies each approved statement to its page with `[new 2026-12-22, user: <answer>,
  D-FUTURE-TOOLS]` and its test names, applies "Existing statements these change", writes the
  doctor "none, because" lines (2.13), and map rows for every file in section 1.
- FT-DOCS writes the reference entries from section 5 and What's New lines in `DRAFT-next.md` (no
  version bump).

## 9. Spec questions (smallest reading chosen; spec unchanged; for the user)

Answered 2026-12-22 (user: "20, OK"): readings 1-5 and 7-9 are confirmed as built; reading 6 is answered below (D-FUTURE-ANSWERS).

1. The API row's caller comes from a new optional request field `client` (gremlin-ctl and the MCP
   client send it; plugins are named by the plugin host); a request without it is "unknown".
2. "Window actions" in a recording (S148) are the `window.*` control calls.
3. `bindings.stats` and `session.record` take `start: true` / `stop: true` / `read: true` flags.
4. A timer "overrun" (S235) is a run that took longer than its period.
5. The program passes `--qml-debug*`, `--qml-census` and `--test-home` on to the tester; `--memory-lines` is the tester's own flag.
6. The start environments and the device history are two files in the logs folder
   (`start-environments.jsonl`, `device-history.log`); the environments file always keeps its 20 starts,
   and the device history drops its oldest lines until both together are within 200 KB (its newest line
   always stays). Answered 2026-12-22 (user: "7 thru 18 approved as recommended", D-FUTURE-ANSWERS, answer 2 a).
7. Log search needs a regular-expression engine: the `regex` crate is added (licence MIT or Apache-2.0).
8. The doctor's page for drivers is 06 and for the profile checks 04.
9. `env.changes {a, b}` counts starts back from the newest (0).
