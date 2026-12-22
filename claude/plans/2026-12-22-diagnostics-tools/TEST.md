# D-TEST: gaps in test mode and test tooling (read-only study, 2026-12-22 04:08-04:12)

Everything below is from files read tonight; "unverified" marks anything not read. Abbreviations: API = application programming interface, MCP = Model Context Protocol, to-do = claude/todo.md number.

## 1. Calls that tests faked or worked around

| Need | What exists | Workaround (source) |
|---|---|---|
| Move a window to a chosen screen | No `window.move`; `window.resize` only resizes; `window.set` sets combo boxes, spin boxes, tab bars only (claude/audits/2026-12-22-memory/RECIPE.md section (c)). | The tool writes `global/internal/window-x/-y/-width/-height` into the copied `configuration.json`, and a 10 ms guard thread calls `SetWindowPos` on the copy's windows (`tools/memory_parts.py:228-245`, `ScreenGuard`; RECIPE (c)). The window can still flash on the forbidden screen for a few frames (RECIPE (c), unverified whether anything is painted). |
| Tray in and out | Only `test.read_tray` reads it (`shell/ctl_calls/tests.rs:365`); no call enters or leaves the tray (RECIPE (e)). | `ShowWindow SW_MINIMIZE` / `SW_RESTORE` on the copy's own window handle (`tools/memory_parts.py:490` `tray()`); impossible off-screen. |
| Choose screen / graphics backend | Nothing in the API; screens come from the saved places. | Environment variables `QSG_RHI_BACKEND`, `QT_D3D_ADAPTER_INDEX` set by the tool (`memory_parts.py:545-547`); screens read with Win32 `monitors()` (`memory_parts.py:169`). |
| Settle waits | `wait.idle` and `wait: true` exist (`shell/ctl_calls/waits.rs:3-11`) and the parity harness uses them (`test/parity_ui/harness.py:66-72, 305-310`). | Memory measurement has no "memory has settled" signal: the tool uses a fixed `--settle` of 3 s (`memory_parts.py:549`), and RECIPE shows the tray release keeps going past 20 s (VERIFY.md section 1), so fixed settles gave wrong figures. |
| Find the program's pages | `commands` list with `"window": true/false` (RECIPE (d)). | The tool diffs `window.list` before and after `window.open` to learn a window's title (RECIPE (d)). |
| Fake stick input at a rate | `test.send_input` is one call per sample (`test_mode/calls.rs:115`). | Rate limited by the pipe round trip, about 1-2 ms; not measured (RECIPE (g)). |
| Resource folder | `GREMLIN_RESOURCE_DIR` (`shell/program/paths.rs:17`). | Needed because the deploy folder has `app\` and `res\` side by side; the up-search (`paths.rs:21-27`, 8 parents from the exe) never finds `qml/Main.qml` (RECIPE (a)). |

## 2. Test home sandbox check in the program

Facts: test mode skips the second-copy check and takes no lock (`shell/instance.rs:60-66`). `test.snapshot` / `test.restore` already refuse a folder without the `gremlin-test-home.marker` file (`test/behaviour/harness.py:65-69`, `native test_mode/snapshots.rs`, per the comment). Nothing else checks the folder. The user folder is `%USERPROFILE%\Gremlin Platforms` (`main.rs:297-299`), but the copied `configuration.json` stores absolute folder settings (`global/files/data-folder`, logs, modules, profiles, history, device library, plugins, scripts, export, last-profile, recent-profiles), all pointing at `C:\Users\Stacie\Gremlin Platforms\...` (VERIFY.md section 0). Evidence of real writes by test copies: real `logs\logs.txt` cleared, `system.log` appended, `device library\library.json` gained three fake sticks `7E57...`, `plugins-state.json` changed (VERIFY.md section 0; the last two "likely, unverified" there).

Proposed check (design only, needs a spec statement in 13-control-api.md first, per CLAUDE.md change control):
1. At test-mode start, resolve every configured folder (settings above plus the data folder). If any resolved path is outside `%USERPROFILE%`, or `%USERPROFILE%` has no `gremlin-test-home.marker`, test mode rewrites that path to the same relative place below the test home (not refuse) and logs one system-log line naming each rewrite. Refusing is the alternative; rewriting makes copied user data safe by default.
2. Independently refuse to start test mode when `%USERPROFILE%` equals the real profile of the Windows account (`SHGetKnownFolderPath` profile, unverified call) so a run without `USERPROFILE` set cannot touch real data.
3. Write the marker at first start of an empty test home, so the marker means "created by test mode" and `test.snapshot` keeps its guard.
4. Add a read call `test.paths` (or a field on `test.state`): the resolved folders, so a harness can assert them (replaces `check_paths` in `memory_parts.py:338`).
5. A test that fails on old code: copy a configuration with `C:\...` folder settings into a temp home, start test mode, call `test.paths`, assert all start with the home.
Cost: one start-up function and one call; no effect outside test mode.

## 3. Making flaky timing tests deterministic

- Existing: `test.step_clock {ms}` moves the program clock (`test_mode/calls.rs:172`; `behaviour/harness.py:356-357`), `test.clock.set {iso}` sets the wall clock (`parity_ui/harness.py:75-83`, replacing a 1.1 s sleep), `wait.idle` replaces fixed sleeps (`parity_ui/harness.py:66-72`). Tonight's `wait.idle` use inside `Ui.wait` still ends in `time.sleep(POLL_S)` polling (`parity_ui/harness.py:310`).
- To-do 233 (NaN/Infinity pipe test, 5 s "no frame arrived in time", passed 9 of 9 alone, `claude/todo.md:76`): the limit is wall time inside a loaded 6-part run (`tools/gremlin_mcp/pipe_wire.py:624`). It is a real-socket test in the client, so the program test clock cannot help. Fix at the shared owner: a frame read that waits for an event (select on the pipe handle with a generous limit, e.g. 30 s, failing only on a real hang) and the hang tool's per-test limit as the safety net. Suggest also a retry-free "load factor": `test/run_tests.py` exports the number of parallel parts so timeouts scale. (Not read: the full body of `pipe_wire.py`, unverified.)
- To-do 231 (shim test stall): I could not find a line numbered 231 in `claude/todo.md` (grep for "231" and "shim" returned nothing there), so I cannot say what it needs. Unverified; the lead should give its text.
- Gap: no `wait.until`-style call for process-level facts the memory work needs ("private bytes stable within X for N s"). Proposed as part of the Memory row: `perf.memory` plus a harness-side `settle_until_stable(tolerance, window)` that polls `perf.memory` instead of sleeping 3 s.
- Gap: timers inside QML (animations, debounce) are not under the test clock (unverified: only the Rust clock is stepped in `calls.rs:172`); `wait.idle` covers the debounce timers and file watchers per its doc (`waits.rs:11`), animations not stated.

## 4. What a test needs to read that the API does not give

(From the recipe and harness code; each is a request, none verified as absent beyond the calls listed in `test_mode/calls.rs`, `rig_calls.rs`, `ctl_calls`.)
1. Process memory, handle and thread counts, loaded graphics driver modules: today read from outside with Win32 (`memory_parts.py:105-166`). Planned as `perf.memory`; add handle and thread counts and the loaded graphics modules to it.
2. Which graphics backend and adapter is in use: only via `qt.log` lines with `QSG_INFO=1` (RECIPE (f)). Add `app.graphics` (backend, adapter name, software flag).
3. Window geometry and screen of every window: tool uses `own_windows` Win32 (`memory_parts.py:197`). Add `window.list` fields `x, y, width, height, screen, visible`; then `window.move {window, x, y | screen}` (test mode only) removes the guard thread and the configuration trick.
4. Tray state control: `test.tray {in|out}` next to `test.read_tray`.
5. The resolved folders (section 2, `test.paths`).
6. Resource folder and exe path: `app.info {exe, resource_dir, version, test_mode}`, so a harness can verify it started the build it meant to.
7. Per-window object and item counts (QML items, scene graph nodes): not in the API; belongs to the Memory row's per-window lines.
8. The program's own record of settle: `wait.idle` plus a count of timers still pending (unverified whether it reports any).

## 5. Starting test copies more simply

Today: a start needs exe, `GREMLIN_RESOURCE_DIR`, `GREMLIN_TEST_API=1`, `USERPROFILE`, `GREMLIN_OFFLINE=1`, `HTTPS_PROXY`, `QT_QPA_PLATFORM`, `TEMP`/`TMP`, `QSG_INFO`, and removing `GREMLIN_CTL_ENDPOINT` (RECIPE (a); `behaviour/harness.py:115-155`). Behaviour harness finds the exe from `CARGO_TARGET_DIR` or `native/target` only (`behaviour/harness.py:47-62`); `memory_parts.py` defaults to the `act-stage2-deploy` folder (`:552-553`). Three tools hold three copies of the same environment list.
Proposal:
- One program option `--test-home <folder>` (implies test mode): sets USERPROFILE for itself, writes the marker, applies section 2 path rewriting, disables network, picks off-screen unless `--screen N` given. One command: `gremlin_app.exe --test-home E:\RustBuild\mem\X`.
- Resource dir: extend the search in `paths.rs:16-29` to also try `<exe parent>\..\res` (the deploy layout, `RECIPE (a)`) before failing; and make the failure text name `GREMLIN_RESOURCE_DIR` (today "qml/Main.qml was not found").
- One shared Python module `tools/test_copy.py` (environment, start, stop, endpoint wait, data copy with the exclusions of RECIPE (b) step 2-5) used by `test/behaviour/harness.py`, `test/parity_ui/harness.py` and `tools/memory_parts.py`, so the safety fixes land once. Today `prepare_home` lives only in `memory_parts.py:261`.
- The MCP `gremlin_state` failure "No module named 'gremlin'" (tonight's report; not reproduced, cause unverified): likely the server launched with a Python path missing the repository root; add a start-up self-check to `tools/gremlin_mcp` that prints the missing import and the path it searched.

## 6. Ranked suggestions

1. Test-home path guard and `test.paths` (safety; a real data loss risk, VERIFY.md section 0).
2. `--test-home` start option and resource-dir search (saves every agent several minutes; removes the missing-env errors).
3. `window.move`, window geometry in `window.list`, `test.tray` (retires the guard thread and Win32 minimize trick).
4. `perf.memory` additions (handles, threads, graphics modules, settle-until-stable helper); this builds on the planned Memory row.
5. Pipe-test wait by event and load-scaled limits (to-do 233).
6. Shared `tools/test_copy.py`.
Effort: no timing data for program changes of this kind in claude/timings.md (not read); rough guess for the lead to check against timings.md before quoting.
