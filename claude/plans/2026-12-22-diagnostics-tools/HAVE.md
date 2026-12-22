# What the program already offers for diagnosis (D-HAVE, 2026-12-22)

Read-only inventory, 04:08 to about 04:20. Purpose: nobody proposes what exists. Paths are in E:\RustBuild\wt\act-stage2. "unverified" marks anything I did not read in the code. The planned Memory row and perf.memory (claude/plans/2026-12-22-memory-trace/OPTIONS.md) are not repeated here.

## 1. Control API (named pipe), 131 calls

Source: headings of claude/control-api-reference.md (calls start at line 66, `### action.list`; last `xbox.read`). One-line purposes are that file's first sentence for each call. Grouped:

**Read the program's state**
- `hello` (API and program versions, :551), `program.version`, `program.paths` (folders and files, :1517), `state` (version, profile, Run, mode, tracing, Health count, :1808), `help` (every call with arguments, :565), `help.get`, `help.search` (the Help book), `updates.status`, `whatsnew.list`, `whatsnew.get`.
- `devices`, `devices.info` (as Device Information shows them), `devices.rescan`, `drivers.status` (vJoy, ViGEmBus, HidHide installed/version/state), `hidhide.state`, `claims.list`, `modules.get`, `inputs.read`, `logical.read`, `vjoy.read`, `xbox.pads`, `xbox.read`, `outputs.recent`, `outputs.held`.
- `options.list`, `options.changed` (non-default only), `option.get`, `settings.get` (stored settings, exposed or not), `health.list` (Health findings), `search.query` (Search index), `history.list`, `undo.list`.

**Program liveness and timing (diagnosis calls)**
- `program.ping` (:1532): main thread and input thread each answer a no-op or are "not answered"; window-thread beat; recent stall lines; never fails for a frozen program.
- `threads.list` (:2155): program threads and timers, input thread and window thread heartbeats (`silent_ms`), `dropped_events` of the input queue. Gap: queue depth and other threads' beats are not kept (its own text).
- `perf.response` (:1245): Response Times lines as data; only while tracing is on and a response-times part is ticked.
- `perf.latency` (:1224): press-to-first-output delay through the `input.simulate` path; min, median, max; presses the button `count` times, so outside test mode it needs `confirm: true`; measures this program only.
- `wait.idle`, `wait.until` (poll a read call's field), `events.tail` (notices such as profileChanged, log marks; marker based).

**Logs and trace**
- `log` (:840), `log.mark` (writes a marker line to system.log), `log.since` (whole lines after a marker, `which`, `contains`, reports `rotated`, `more`). `log {which}` takes system, trace and "errors" (native/crates/app/src/shell/ctl_calls/log_calls.rs:4, :75).
- `qt.log` (:1582): Qt's own messages (QML warnings, binding loops), with a marker.
- `trace.status`, `trace.on`, `trace.off` (all or one category), `trace.set` (ticks, devices, controls, OSC, rows, `max_mb`, `axis_rate`, `keep_on`), `trace.controls`, `trace.read` (lines with a running number `n`, `find`, `warnings`; works with tracing off).
- `window.errors` (:2509): Qt warnings and QML errors since start, harmless ones hidden, `clear`, `component` filter.
- `support.bundle` (:1825): writes the Save Diagnostics zip into `<data folder>/diagnostics`, never over a file; profile only with `include_profile` and `confirm`.
- `ssm.status`, `ssm.test` (Screen Saver Mode state, and its test start/cancel/now).
- `osc.recent` (Monitor's kept OSC messages), `osc.send` (test mode only).

**Drive windows (UI automation)**
- `window.list`, `window.open` (by menu command id), `window.close`, `window.close_all` (test mode), `window.read`, `window.find`, `window.popups`, `menu.read`, `window.screenshot` (a window or one item), `window.click`, `window.drag`, `window.key`, `window.press`, `window.type`, `window.set`, `window.scroll`, `window.resize`, `window.wait` (shows an item/text, popup, turned-on item, item gone, or stays still), `action.list`, `action.run`, `commands`, `command.run`.
- Gap: no `window.move` (place) and no tray in/out call. `window.resize` exists (:2669) and `test.read_tray` only reads the tray (:1990). Both gaps match the memory audit's experience.

**Change the program (profile, bindings, library)**
- Run: `run.start`, `run.stop`, `run.pause`, `run.resume`, `input.simulate`, `outputs.release_all`, `modes.switch`.
- Profile: `profile.state`, `profile.get`, `profile.load`, `profile.save`, `profile.export`, `profile.import`, `profile.settings`, `scripts.list`, `scripts.set`, `modes.list/add/rename/remove`, `bindings.list/get/add/set/remove/move`, `actions.types`, `undo`, `redo`, `history.restore`.
- Devices and Library: `module.set`, `calibration.get/set/save`, `device.export`, `device.import`, `library.list/get/save/apply/copy/swap`.
- Options: `option.set`, `settings.flush`.
- Plugins: `plugins.list/enable/disable/call/notices/dismiss/snapshots/events`.
- Program: `program.exit`, `program.restart` (refused in test mode), `api.batch` (up to 50 calls, :136).

**Test mode (only with `--test-api`; the flag is read in native/crates/app/src, unverified which file)**: `test.animations`, `test.answer_dialog`, `test.clipboard`, `test.clock.set`, `test.step_clock`, `test.fire_timers`, `test.osc_loopback`, `test.plug`, `test.plug_keyboard`, `test.unplug`, `test.send_input`, `test.read_outputs`, `test.read_tray`, `test.reset`, `test.set_driver`, `test.set_scans`, `test.set_windows`, `test.snapshot`, `test.restore` (each purpose in reference lines 1845-2139). Environment variables found in native/crates/app/src (names only, meaning unverified except where cited): `GREMLIN_TEST_API`, `GREMLIN_RESOURCE_DIR` (shell/program/paths.rs:15-17: where the resources are, else the nearest parent that has them), `GREMLIN_TEST_VJOYS`, `GREMLIN_TEST_PLUGINS_DIR`, `GREMLIN_TEST_HANG_LIMIT`, `GREMLIN_REAL_VJOY`, `GREMLIN_OFFLINE`, `GREMLIN_TEST_ANIMATIONS`, `GREMLIN_EXE_NAME`.

Control API gap in passing: no call reports process memory, handles or GDI/USER counts (the planned `perf.memory`); no call lists which data folder a running copy writes to (the memory audit found copies writing into the real folder, claude/audits/2026-12-22-memory/VERIFY.md:9).

## 2. Trace tab (Debug > Live Log Reader > Trace; also Debug > Tracing)

- Tracer: native/crates/core/src/trace.rs (ring of `MAX_LINES = 5000`, :63; file `trace.log`, :71; Max size choices 5, 10, 25, 50, 100, 250 MB, range 1 to 1000, :73-74; setting `max-mb`, :384). Always off at program start unless `keep_on` (spec 01 S147; program-map/01-app-shell.md:545).
- Rows (switch names, native/crates/core/src/trace/switches.rs:342-371): `hidhide`, `screen-saver-mode`, `window`, `timing`, `osc`, and `response-times` with one sub-switch per part, `response-times/<key>`.
- Control tracing (per stick and control: Raw, Wiring, Output, Event, Out of Step lines; axis rate limit 0.1-50 a second, default 10) from the spec text on program-map/01-app-shell.md:34 (the old Python description; Rust owner trace.rs).
- Window row: page load/unload/fail from `qml/PageLoader.qml` (every page Loader needs a `traceName`; guard test), window state, display power (S176). Timing row: input-hop timings and stalls (core/src/trace_timing.rs; S179). OSC row: OSC / BLOCKED lines per area, per-key rate limit (D-09-OSC-TRACE).
- Response Times parts (native/crates/core/src/trace_response.rs:174-195): `device-maps`, `windows-pages`, `profiles-files`, `devices`, `device-answers` (per build), `lists-cards`, `live-log` (read and draw). Also freezes of the window with samples (section 5). Spec 01 S205.
- State snapshot (section "State" lines, a "Program" snapshot in app/src/trace_program.rs; spec 01 S146-S150 per program-map/01-app-shell.md:119).
- The ring keeps recent lines when tracing is off (`trace.read` "Works with tracing off").
- Reusable tools that read the trace: `tools/latency_report.py` (trace.log + system.log; tables per hop, `--compare`), `tools/resolve_freeze.py` (names `module+0xoffset` frames from the .pdb).

## 3. Save Diagnostics (Help > Save Diagnostics; `support.bundle`)

Parts the user can untick, with labels (native/crates/os_win/src/diagnostics.rs:70-130, 603-608): Logs (with the trace when there is one), Settings, Devices, Module files, Device exports (.gmap, all modes), History, vJoy driver report, Window screenshots (every open window), The open profile (off unless asked).
Zip entries (diagnostics.rs:963-1100): `README.txt`, `versions.json` (Qt and embedded Python versions; app/src/diag_source.rs:180), `devices.json`, `settings/<file>`, `logs/<each log file>` (each capped at `MAX_LOG_BYTES` = 8 MiB, :53), `tester/<files>` (the Input Tester's folder), `window-state.txt`, `recent-window-events.txt`, `state.txt`, `modules/<folder>/module.json`, `exports/<name>.gmap`, `history/<files>`, `vjoy-report.txt`, `screenshots/<name>.png`, `profile/<file>`. A failed part becomes a `<name>.not-read.txt` or `.not-exported.txt`/`.not-taken.txt` note. User name and folders are replaced by placeholders (reference :1825).
Gaps in passing: no memory, handle or thread-count file; no list of running copies; the zip holds no `crash.log` unless it is in the logs folder (unverified).

## 4. Logs (app/src/logs.rs, core/src/log_file.rs)

- `system.log` and `user.log`: rotated at 1 MB with 1 backup; `event.log`: new each session (logs.rs:3-4, :27). Default level "Warning" (logs.rs:32); levels set by the Diagnostic logs option.
- `logs.txt`: the Live Log's activity log, written from waiting lines (app/src/activity.rs:3, :19-21).
- `trace.log` (+ one backup per the file's rotate setting, unverified) with the Max size setting.
- `crash.log`: written by a panic hook and crash dump (program-map/01-app-shell.md:119, F-CRASH, logs.rs `install_crash_records`).
- `qt.log` is not a file: it is Qt's messages kept in memory and read by the `qt.log` call (ctl_calls/events.rs:7 describes the marker idiom).
- Debug menu (qml/main_commands.js:175-190): Live Log Reader, Tracing (checkable), Save Window State (system.log at Warning; changes nothing; spec 01 S178). Debug has no other items.
- Live Log Reader tabs: Live, Debug view, Input Monitor, Trace (spec lines at program-map/01-app-shell.md:26).

## 5. Watchdog, freeze samples, stall report

- Watchdog (native/crates/app/src/watchdog.rs): option Options > General > Diagnostics "log when not responding" (off by default, :46); window beat every 250 ms (:50); check once a second (:234); report after 5 s (:48): "Not responding for N s." plus every thread's stack, wait chain, CPU and Windows facts into system.log, once per freeze, then "Responding again after N s". Also the input thread's heartbeat ("Input thread not responding", with stacks and recent events). Stalls also go to Window events and, while Timing is on, trace.log (:1-12).
- Stall report blocks (native/crates/os_win/src/stall_report.rs): wait chain (`wait_chain_block`, :197), one native sample per thread (`thread_stacks_block`, :608; 48 frames, :51; 300 ms gap, :53), native stack of one thread (`native_stack_block`, :543), CPU block (`cpu_block`, :652; 500 ms window), Windows facts (`windows_block`, :691), thread names (`thread_name`, :593).
- Freeze samples for Response Times (native/crates/os_win/src/freeze_sample.rs): `WindowThreadSampler`, worker thread, 300 ms limit (:38), frames as `module+0xoffset`; entry says version, commit, exe build id; resolve with `tools/resolve_freeze.py` and the matching .pdb.
- Gap in passing: the watchdog is an option that is off by default, so a freeze on a fresh install leaves no stack unless the option is on (unverified for the Response Times samples, which depend on the tracing tick instead).

## 6. MCP server (tools/gremlin_mcp/server.py, 2306 lines; README.md)

- Stdio server, one tool per API call, started from `.mcp.json` (server name `gremlin`), uses `mcp_ctl_client.py` and `pipe_wire.py` in the same folder; needs Options > General "Allow control from other programs".
- 129 `@_tool` decorators (counted by grep, server.py); README.md says "127 tools", so the README count is stale by two (gap).
- Tool names (extracted from the `def gremlin_*` list): state, devices, run_start/stop/pause/resume, profile_load/save/state/get/export/import/settings, commands, run_command, actions, action_run, actions_types, option_get/set, options_list/changed, trace_on/off/status/read/set/controls, log, log_mark, log_since, windows, window_open/close/close_all/read/screenshot/press/type/key/click/drag/resize/set/popups/wait/find/scroll/errors, menu_read, program_exit/restart/version/paths/ping, events_tail, wait_until, wait_idle, api_batch, plugins_*(8), undo/redo/undo_list, bindings_*(6), modes_list/switch/add/rename/remove, health_list, history_list/restore, search_query, library_list/get/apply/save/copy/swap, modules_get, module_set, settings_get/flush, drivers_status, osc_send/recent, vjoy_read, inputs_read, outputs_recent/held/release_all, input_simulate, perf_response, perf_latency, threads_list, support_bundle, updates_status, whatsnew_list/get, help_get/search, claims_list, calibration_get/set/save, hidhide_state, devices_info/rescan, ssm_status/test, device_export/import, scripts_list/set, logical_read, xbox_pads/read.
- Not in the extracted list (gap): `qt.log`, `hello`, `help`, and every `test.*` call (agents must use `call` through gremlin-ctl or the Python client). Unverified: whether a generic call tool exists.
- Reported failure "No module named 'gremlin'" from `gremlin_state`: not reproduced here (no program or server start allowed). `mcp_ctl_client.py` imports only `pipe_wire` and the standard library (lines 24-33), so a `gremlin` import would come from the interpreter/venv the `.mcp.json` entry picks; cause unverified.

## 7. gremlin-ctl (native/crates/ctl; cli.rs 1120 lines, help.rs)

Words (help.rs:8-35): `state`, `devices`, `run start|stop`, `profile load|save`, `commands`, `run-command`, `actions`, `action`, `option`, `options list`, `trace on|off|status|read [category]`, `log system|trace`, `windows`, `window open|close|read|screenshot|press|type|key|click|drag|resize|set` (cli.rs:107-128), `program exit|restart|version|paths [save|discard]`, `plugins list`, `wait`, `batch <json file>`, `support`, `ping`, `call <name> <json args>` (any call by name), `help`. Options `--json`, `--timeout` (default 40). Exit codes 0 done, 1 failed or stopped answering, 2 typed wrong, 3 versions differ, 4 not running or control off.
Gaps: no named word for `threads.list`, `perf.*`, `qt.log`, `window.errors`, `test.*` (all reachable only through `call`; unverified that none is hidden inside another word).

## 8. tools/ scripts

`agent_log.py` (copies output to .agent-logs), `latency_report.py` (trace.log + system.log report), `resolve_freeze.py` (freeze frames to names; dbghelp via ctypes), `memory_parts.py` (starts one test copy, runs steps over the pipe, writes memory per step as JSON lines; Windows only), `osc_send.py` (sends OSC to a running program), `deploy_batch.py` (make a batch's program and resources folders), `package_native.py`, `package/`, `collect_licences.py`, `fetch_drivers.py`, `qt_fetch.py`, `release_body.py`, `ci_test_times.py`, `control_api_reference.py` (makes the reference from the program's own `help`), `pyright_baseline.py`, `vm-test/` (virtual machine installer tests; contents unverified), `elite_catalog_*` (plugin data). Also test/run_tests.py with `--changed` and the hang tool (from memory notes, not re-read).

## 9. Gaps noticed in passing (for the planner)

1. No `window.move`, no tray hide/show call (only `test.read_tray`).
2. No guard against a test copy writing into the real data folder; copied settings point at it (VERIFY.md:9). Nothing in the API says which data folder a copy uses except `program.paths` (:1517) after the fact.
3. `GREMLIN_RESOURCE_DIR` must be set by hand for a copy outside the install (paths.rs:15-17).
4. MCP: README count stale (127 vs 129); `qt.log`, `hello`, `help`, `test.*` have no tool; "No module named 'gremlin'" unexplained.
5. ctl: diagnosis calls only through `call`.
6. `threads.list` has no queue depth or per-thread beats beyond two (its own text).
7. Watchdog is off by default.
8. No memory, handle or GDI numbers anywhere (planned).
9. To-do 233 (flaky pipe test) and 231 (shim test stall): not read; unverified.
