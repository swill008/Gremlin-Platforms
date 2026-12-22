# TRACE-ARCH: how a Trace tab row works today, and where a memory row hooks in

Study by P-TRACE, 2026-12-22, read-only. Paths are under `E:\RustBuild\wt\act-stage2\`; `N` = `native/crates`. Anything not read is marked "unverified". Time budget ~6 min, so guard tests were located, not all read.

## 1. How a row is declared and ticked (one row = 7 places)

A "flag" row (Window, Timing, HidHide, Screen Saver) is one bool; a "group" row (OSC, Response Times) is a parent row plus one child per part. Places a new row touches:

1. **State bool/set in the Tracer**: `window_on`, `timing_on` live in the locked `State` (`N/core/src/trace/state.rs`; setters `set_window` / `set_timing` at `N/core/src/trace/switches.rs:165,176`, each runs the on_change hooks; `window_on()` = `enabled() && state.window_on` at `switches.rs:328`). Group rows keep a set: `response_parts` (`switches.rs:184-220`, `set_response_all` for the parent).
2. **Category name list** (feeds the control API): `Tracer::categories()` (`switches.rs:338`) returns names in tab order: `hidhide, screen-saver-mode, window, timing, osc, osc/<area>, response-times, response-times/<part>`; `set_category(name,on)` (`switches.rs:378`) is the matching switch. A new row must be added to both, or `trace.set rows` refuses it as an unknown row.
3. **Saved setting**: a text setting per row (`"on"` or empty; group rows a JSON list of part keys). Registered in `register_options` (`N/core/src/trace/options.rs:22-75`, e.g. `CFG_WINDOW` line ~58) and written by `persist()` (`N/core/src/trace/storage.rs:161-205`). `purge_unused` drops unregistered settings, so register always. Loaded by `attach_config` / `restore_at_start` (`storage.rs:82,246`). Tracing itself is never saved on (`trace.rs` doc, lines 5-6); only the ticks are.
4. **Tree row for the tab**: `TreeRow::new("window")` etc. in `N/ui/src/trace_window.rs:417-470` (the flag rows' text, e.g. "Window (shown, hidden, tray, pages, display and sleep)"); group parts are listed in `RESPONSE_PARTS` (`trace_window.rs:~36`, 7 parts). The environment trait `TraceEnv` (`trace_window.rs`, implemented by `RustTraceBackend` in `N/ui/src/backends/trace.rs:92`, and by `Fake` in `N/ui/src/trace_window/tests.rs:83`) gets `xxx_ticked()` / `set_xxx()` (see `window_ticked`/`set_window` at tests.rs:183,242).
5. **cxx-qt view**: `TraceView` invokables (`N/ui/src/trace_model.rs:195-205`: `set_window`, `set_timing`, `set_response(part,on)`, `set_response_all`); `step(|st| st.set_...)` at `trace_model.rs:762-767`.
6. **QML**: `qml/LiveLogTrace.qml` delegate dispatches on `rowKind` (lines 484-503: `window` -> `view.setWindow(on)`, `timing` -> `setTiming`, `response-part` -> `setResponse(controlKind,on)`); a tip per row at line ~467; test object names `traceRow_<kind>_<text>` / `traceTick_...` (lines 476, 552).
7. **Points filter and point name**: `POINTS` in `trace_window.rs:22-33` (e.g. `("Window", &["WINDOW"])`) and the point constants in `trace.rs:44-55` (`WINDOW`, `TIMING`, `RESPONSE`). A new point (say `MEMORY`) must be in both, plus the control API's `points` list (`trace_read.rs`, spec S86 names the allowed points).

Cheapest design: do NOT add a new point or flag row; add **a part under Response Times' sibling pattern** or a new "Memory" flag row that writes `MEMORY` lines. Reusable measuring tools follow "Reusable measuring tools are added here, as named steps under a sub-row for their subject" (01 page line 190, TRACE-ROWS 2026-12-21), unticked by default.

## 2. Where lines go; format; rate limits

- `State::add` (`N/core/src/trace/state.rs:41-76`): one line = `HH:MM:SS.mmm  <control>  <POINT>  <detail>` to `trace.log` (`write_file`) and to a ring of 5000 (`MAX_LINES`, `trace.rs:60`), with a date line first on a new day. Off: one atomic load, no file (`trace.rs` doc 7-8).
- A flag row's emit function is 8 lines: `Tracer::window(control, text)` / `timing(text, warning)` (`N/core/src/trace/lines.rs:377-396`): `if !enabled() return; lock; if s.window_on { s.add(WINDOW, control, text, false, None) }`. A `memory(control, text)` would copy this.
- Rate limits: axis lines 10/s default (`AXIS_INTERVAL`, `trace.rs:62-66`, S148/S149); repeat limit 10 per Run for the same drop/refusal (`REPEAT_LIMIT`, `trace.rs:72`, `log_limited` `lines.rs:343`); window active line at most 1 per second and move/resize one line after 500 ms (S176, spec 01:637). Timing writes one line per 10 s (S179). A memory row should follow Timing: sample on a timer (see 6) and write only changed rows plus a periodic full line.
- File rotates at Max size with one backup (`trace.log.1`, S149); `Clear View` clears the view only.
- Recent ring: window/Screen Saver step events are also kept (200) with Tracing off (`recent()`, `lines.rs:400`, S177). Memory events at window made/closed could go there too so Save Window State and Save Diagnostics carry them with no tick (the "off means off" rule means memory SAMPLING must stay off; the cheap event notes are optional).

## 3. Control API

- `trace.read` (`N/app/src/shell/diag_calls/trace_read.rs`, spec S86 in `claude/control-api-reference.md:531`): reads the ring, filters by `points`, so a new point name must be added to its list.
- `trace.set {rows}` / `trace.on|off {category}` / `trace.controls` / `trace.status` (`diag_calls/trace_controls.rs`, S87/S88): all go through `Tracer::categories()` and `set_category()`, so a row added there reaches the API with no other code; the unknown-row error names the rows, and `register.rs` holds the help text listing them (`claude/control-api-reference.md:457`, S10 list). Update those strings and `qml/help/tools.js`.
- `perf.response` (S89, `claude/control-api-reference.md:1242`) is built from the ring's Response lines. A matching `perf.memory` (new, unverified whether wanted) would read the ring's Memory lines the same way, saying `measuring:false` when the row is not ticked ("off means off").
- `threads.list` (`diag_calls/threads.rs:10-33`) lists threads from `core::threads::list()`; a sampler thread/timer registers there automatically.

## 4. Guard tests a new row must satisfy

- `N/core/src/trace/tests.rs:191` `categories_switch_and_read_back` pins the exact category name list; `:787` `ticks_persist_in_config`. Update both.
- `N/core/src/trace_response/tests.rs:530` `every_timed_call_names_a_step_in_the_list_and_every_step_is_used` (and `:406` `the_listed_steps_are_in_their_new_areas`, `:491` the scanner for `timed("id"` / `responseBegin("id"`): only if memory is done as Response Times steps. Memory samples are not timed steps, so a separate row avoids these. If a QML `responseBegin` is added, the id must be in `STEPS` (`trace_response.rs:222`).
- `N/ui/src/trace_window/tests.rs` and `N/ui/src/backends/trace/tests.rs` (tree rows, Points list); `N/app/src/shell/diag_calls/tests.rs` (`trace_set_ticks_and_reads_back_all_or_nothing`, `the_diagnostics_calls_are_registered`); `test/parity_ui/test_trace_tab.py` (the QML tab, unverified what it pins).
- Spec and map guards from the project CLAUDE.md: spec line `Spec: 01-app-shell S146...` in the commit (`test_spec_line.py`), `test_program_map_covers_files.py` for any new file, `test_file_sizes.py` (1,500 lines; `trace.rs` 466, `trace_response.rs` 1103, `trace_window.rs` 1099, `trace_model.rs` 806: a new part may need its own file, e.g. `trace_memory.rs`, like `trace_timing.rs`/`trace_watch.rs`).
- Spec change first: S146 (rows), S148 (points/format), S176/S199 text must be updated with the user's answer before code (change control).

## 5. Hook points for window events

| Event | Where it is today | Hook for memory |
|---|---|---|
| Tool window made | `qml/helpers.js` `createComponent` (lines 21-130: `responseBegin("window.create"...)`, close handler at 108-116 calls `memoryRelease.request()`); `Main.qml:567 makeToolWindow` -> `_mainWindows.makeToolWindow` | Add `windowTrace.memory("window.opened", name)` style slot beside the existing `windowTrace.response*` calls (QML slots on `WindowTrace`, `N/ui/src/window_trace_model.rs` extern "RustQt" block ~line 100-170). Take a sample after the first frame (`responseSince("window.first_frame")`, helpers.js:123), because the D3D11 device is created at first render. |
| Tool window closed | helpers.js close handler (line ~108-116) -> `memoryRelease.request()` | Sample before the request and 1.5 s after release (`release_unused` finishes in the debounced `MemoryRelease` timer, `N/ui/src/window_trace.cpp:44-125`, `gremlin_ui_mr_release` line 114) to show what a close frees. |
| Page loaded/unloaded | `qml/PageLoader.qml:16-24` -> `windowTrace.page(name, what)` -> `WindowTrace::page` -> `Tracer::window` | Same call can also sample (page name is the label). |
| Tray enter/leave | `Main.enterTray/leaveTray` via `gremlin_ui_tray_enter/leave` (`window_trace.cpp:320-358`); `tray_release` after 400 ms (`window_trace.cpp:360-376`) does `release_unused`, `releaseResources()`, `trim_working_set()` (`SetProcessWorkingSetSize`, line 378); Rust side `N/app/src/tray_wiring.rs:107-122` and `N/app/src/tray_host.rs:171-175` (`note` -> `tracer.window(MAIN, text)`) | Sample at "tray: release done" (`tray_note`, `window_trace.cpp:370-375`), before and after the working-set trim, so private bytes vs working set are both seen. |
| Memory release | `release_unused(engine)` in `window_trace.cpp:114-130` (JS gc, py_collect no-op, `trimComponentCache`) | Before/after sample, labelled. |
| Window shown/hidden/moved | `WindowTrace` slots `_visibility`, `_activeChanged`... (`window_trace_model.rs:120-155`), `N/ui/src/window_plumbing/state.rs:120` | Not needed. |

Per-window measurement is the hard part: process private bytes are one number. Per-window cost comes from differences (sample before/after open/close), plus Qt-side facts available in C++ (QQuickWindow list, `QQuickWindow::graphicsApi`, `QSGRendererInterface` device handle) and Windows' per-process GPU counters (DXGI `QueryVideoMemoryInfo`: unverified in this code; no existing memory reader found in `N/os_win/src`: the grep for `GetProcessMemoryInfo`/`PrivateUsage` hit nothing; only `SetProcessWorkingSetSize` in window_trace.cpp). So the sampler is new code in `os_win` (private bytes, working set, and optionally GPU memory), and the per-window list is a new C++ function beside `gremlin_ui_wt_read` (`window_trace.cpp:245`, returns window state text).

## 6. Timer and thread rules for sampling

- Use the program's registry, never a bare thread: `gremlin_core::threads::repeat(name, period, Arc<dyn Fn>)` (`N/core/src/threads.rs:236,380`) returns a `TimerHandle` with `cancel()`; timers show in `threads.list`, shut down with `threads::shutdown`. Example users: `app/src/activity.rs:47`, `app/src/watchdog.rs:506` (the 250 ms beat), `app/src/shell/program/watch.rs:63`, `ui/src/diagnostics_model.rs:344`. Time via the injected `Clock` (`trace.rs` doc: "Time comes from the Clock"), so the virtual test clock steps it (spec S35 `test.step_clock`).
- Follow `trace_timing.rs`: `timing_sync()` (line 328) starts clean when the row turns on and cancels the timer when it turns off (hook runs after each Tracer change via `on_change`, `control.rs:104`). A `memory_sync()` called from `set_memory` does the same: start the repeat timer only while Tracing is on and the row ticked ("off means off"); cancel on off, on `on_closing` (`control.rs:111`).
- Reading Qt objects (window list, QQuickWindow facts) must happen on the main/GUI thread: the C++ taps run there (`Qt::DirectConnection` calls, `window_trace.cpp:155-160`; QTimer on main for `MemoryRelease`). So: the periodic tick = a main-thread `QTimer` (like `kActiveTimer` in `gremlin_ui_wt_bridge`, `window_trace.cpp:163-180`) collecting the per-window list, or a Rust timer that hops to main via the existing main-thread mechanisms. Process-wide numbers (private bytes, working set) can be read on any thread. The window thread must never be waited on from a Rust thread (see `try_response_entry` / "must never wait on the window thread", `switches.rs:263`). Unverified: which hop helper is canonical for a Rust repeat timer -> main thread (the control API uses `api.on_main`, `threads.rs` ping).
- Never hold the tracer lock while reading Windows or Qt; compute the line text, then call `tracer.memory(control, text)` (same discipline as `window()`).

## 7. Save Diagnostics

- Zip content comes from the `DiagSource` impl in `N/app/src/diag_source.rs`: `window_state()` (line 266, `window-state.txt`), `recent_lines()` (270), `snapshot_text()` (274 = the Tracer's snapshot sections), `window_screenshots` (329), `window_count` (322). Two ways to include a memory snapshot: (a) `tracer.register_snapshot("Memory", provider)` (`control.rs:157`; the pattern is `app/src/trace_program.rs:40-43` "Program" section and the Screen Saver section), written into the diagnostics' snapshot text and also at Tracing start; (b) a new `DiagSource` method (new file in the zip, `memory.txt`) which needs a `diagnostics` crate change (location unverified). (a) is the smaller change and works whether or not the row is ticked, since a one-off read is not "sampling".
- Add the per-window list at save time too (windows, sizes, API, per-window delta).

## 8. Recommended shape (for the plan, not decided)

- New flag row **Memory** (unticked, saved), point `MEMORY`, new file `trace_memory.rs` in core (state, sampler trait `MemorySource`, line format, change threshold), `os_win` reader (private bytes, working set, commit; GPU optional), C++ per-window list on the main thread, QML events from helpers.js/PageLoader.qml/tray via the existing `windowTrace` object, `perf.memory` read call, snapshot section "Memory" in Save Diagnostics. Reaches the control API through `categories()`.
- Depth needed: Rust core + os_win + ui_shim C++ + 3 QML call sites + spec/help; no change inside action plugins, drivers or the input thread. Effort: no timing data in `claude/timings.md` read for this kind of work (unverified); rough guess only.
