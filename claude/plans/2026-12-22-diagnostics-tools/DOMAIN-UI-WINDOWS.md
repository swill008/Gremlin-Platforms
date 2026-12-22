# Toolbox scout X-UI: windows, pages, QML, focus, DPI, tray, dialogs (2026-12-22)

Read-only study, started 04:11. Paths are in E:\RustBuild\wt\act-stage2. Where I did not read the code, the text says "unverified". The planned Memory row and `perf.memory` (claude/plans/2026-12-22-memory-trace/OPTIONS.md) are not repeated; item 9 only builds on it. The sibling inventory is claude/plans/2026-12-22-diagnostics-tools/HAVE.md (its section numbers are cited as HAVE n).

## 1. What the program already has for this area

Control API (named pipe; claude/control-api-reference.md, 131 calls):

- Seeing: `window.list` (windows and open popups, :2568, spec 13 S53), `window.read` (text, buttons, fields; with `details` also geometry, focus, colour, visible, opacity, side-panel state, :2644, S42 and S52, named items with no text S115), `window.find` (:2531), `window.popups` (:2606), `menu.read` (:915), `window.screenshot` (a window or one item, :2689), `window.errors` (QML warnings and binding loops, filter by window or component, :2509), `qt.log` (:1582), `log {which: errors}` (S65), `action.list` (:68, S119).
- Doing: `window.open`, `close`, `close_all`, `click`, `drag`, `key`, `press`, `type`, `set`, `scroll`, `resize` (:2435-2770), `window.wait` (item, text, popup, enabled, gone, `stable`, :2770), `wait.idle` (S63), `action.run` (S123).
- Test mode only (`--test-api`): `test.animations` (:1845), `test.answer_dialog` (:1860), `test.read_tray` (:1990), `test.set_windows` (what Windows reports to Screen Saver Mode, :2087), `test.clipboard` (:1876), `test.clock.set`, `step_clock`, `fire_timers`.
- Guards: no control without an action (spec 13 S127; tests `rs:app::tests::action_guard`, native/crates/app/tests/action_guard.rs); every window the command list reaches is opened and read by native/crates/app/tests/window_audit.rs; every page Loader needs a `traceName` (qml/PageLoader.qml:13-17, 32-36; guard `test_page_loaders_traced.py`).
- Trace rows (HAVE 2): `Window` row (page load, unload, fail, window state, display power; spec 01 S176) and Response Times parts `windows-pages`, `device-maps`, `lists-cards`, `live-log` (native/crates/core/src/trace_response.rs:174-195); freeze samples with `module+0xoffset` frames (os_win/freeze_sample.rs).
- Always-on cheap records: the last 200 window and Screen Saver Mode events kept in memory (spec 01 S177), Debug > Save Window State writing one block to system.log (S178, program-map/01-app-shell.md:639), and the same text as `window-state.txt` plus `recent-window-events.txt` and `screenshots/<name>.png` of every open window in Save Diagnostics (HAVE 3; native/crates/os_win/src/diagnostics.rs:963-1100).
- Watchdog (HAVE 5): "Not responding" report with every thread's stack, but only when its option is on (off by default).
- Process knowledge from earlier work (not tools): the off-screen look check needs `QT_QPA_PLATFORM=offscreen`, the `platforms/qoffscreen.dll` file and `QT_QPA_FONTDIR=C:\Windows\Fonts`, otherwise text is drawn blank and overflow is invented (claude/audits/2026-12-13-window-audit.md:10-12). A checker script for NaN, zero-size and out-of-window items was written by hand in that audit (`scratchpad/wa_an.py`, not kept in tools/).

Not found (gaps, all "unverified" beyond HAVE 9 and the grep of the reference): no `window.move`, no tray hide/show call, no call that lists screens and scales, no call that reports redraw or frame counts, no call that sets a UI scale or screen size for a test other than `window.resize` and the UI scale option, no text overflow check as a call, no focus-chain walk, no dialog or popup history, no Help link checker.

## 2. Kinds of problems this area will have, and how each is diagnosed today

Evidence of history: claude/todo.md:18 (no screenshot suite across UI scales 70 to 200 percent), :73 (item 210, a tab narrower than its word at the user's scale, found only on the installed program), :244 (item 39, Qt 6.12 changed menus and crashed 24 off-screen tests), the 2026-12-13 window audit (2 binding loops, text off the window, layout oddities, many holes in what the API sees, claude/audits/2026-12-13-window-audit.md:17-25), claude/audits/2026-12-21-window-speed, and the 2026-12-20 delegate handler crash scan.

| # | Problem kind | Diagnosed today by | Time today (rough guess, no timing data in claude/timings.md for this kind) |
|---|---|---|---|
| 1 | Text cut off or overlapping at the user's UI scale or window size (item 210) | Manual: run the off-screen copy at that scale, `window.read details`, look at screenshots | 15 to 40 min per window; across all windows hours |
| 2 | A binding loop or QML error that appears only on one page or state | `window.errors` after driving the page by hand | 5 to 15 min if you know the page; the loop's cause line is the hard part |
| 3 | A window wrongly placed: off-screen after a monitor change, behind another, on the wrong screen (the OLED drops off DisplayPort) | Save Window State (S178) gives place, screen and scale; no way to move it back remotely | 10 min to read, no remote repair |
| 4 | Tray and window disagree (hidden to tray but shown, or the reverse) | Save Window State marks "<-- differ"; `test.read_tray` only in test mode | 10 min; cannot drive the tray in a test copy |
| 5 | Keyboard focus lost, Tab order wrong, a shortcut swallowed | `window.read details` gives `focus` of one item only; walking by hand with `window.key` | 20 to 60 min, easy to miss |
| 6 | A page redraws too often (idle CPU, battery, the "window speed" work of 2026-12-21) | Response Times and the Timing row show durations, not how many redraws | Hours; audit 2026-12-21-window-speed needed a custom trace pass |
| 7 | Freeze of the window (a handler that never returns) | Watchdog (if its option was on) and freeze samples with `resolve_freeze.py` | 20 min if the option was on; no data if it was off |
| 8 | A dialog or popup left open, or answered wrongly | `window.popups`, `window.list` popup rows; no history of which opened when | 5 min live; impossible after the fact |
| 9 | Help link or Help page broken after a rename | `help.get`, `help.search` one at a time | 30 min by hand; nothing automatic across all Help links |
| 10 | A second user's window problem on a PC nobody can see | Save Diagnostics zip (screenshots, window-state.txt) | One round trip per question; screen size and scale are inside window-state.txt but no list of screens |
| 11 | Qt or driver update changes drawing (item 39, GPU or render-loop differences) | A full test run after the update | 7 min run plus triage; no picture comparison across builds |
| 12 | A control that does something with no action (drift between click and API) | Already guarded (S127) | Covered |

## 3. Proposed toolbox items

Layers: API = control API call; TRACE = unticked trace row (zero cost when off); TEST = test-mode call; DIAG = Save Diagnostics section; TOOL = tools/ script; DOCTOR = check run by hand or by Help.

### Core now

U1. **`window.move` and `window.place` (API call).** Moves a window to x, y, or to a named screen (primary, each monitor), and brings it to front; also `window.state` (normal, minimized, maximized, hidden). When: any test that needs a window on a side monitor (the OLED rule), recovering an off-screen window on a user's PC, the memory audit's missing call. Cost unused: none. Risk: low; refuse in normal mode unless `confirm`, like other actions touching the PC, and keep inside the program's own windows (S38). Size: small.

U2. **`tray.set` (API and TEST call).** Hides the main window to the tray and shows it again by the same code path as the menu (a registered action), plus reads the tray state in normal mode (`test.read_tray` shows only test mode). When: tray and window disagreement bugs, memory with the window hidden. Cost: none. Risk: low; goes through the one owner, not a second path. Size: small.

U3. **`screens.list` (API call and a Save Diagnostics line).** Lists every screen: name, geometry, scale (device pixel ratio), refresh rate, primary, and which window is on which. When: the second user's PC, DPI bugs, window off-screen after monitor power-off (the main monitor drops off DisplayPort, MEMORY.md main-monitor-oled). Cost: none. Risk: none, read only. Size: small. Window-state.txt already has the main window's screen and scale (S178); this extends it to all screens and all windows.

U4. **`ui.audit` (API call, and a TOOL that runs it over every window at several scales).** Walks one window (or all) and reports defects as data: text wider than its item (elided or clipped), item outside its window or parent, zero or NaN size with text, items overlapping that are both interactive, a Button smaller than a minimum size, text with colour contrast under a limit. The 2026-12-13 audit did this with a throwaway script (claude/audits/2026-12-13-window-audit.md:14) and it should be kept. A TOOL, `tools/ui_scale_sweep.py`, starts one off-screen test copy, sets each UI scale (70, 100, 125, 150, 200 percent) and window size, runs `ui.audit` on every window, and saves a screenshot per window and scale to E:. When: before every release, after a Qt update, and when item 210-type bugs are reported (closes todo.md:18). Cost unused: none (a call plus a script). Risk: low; false alarms need a list of known harmless items as `window.errors` has. Size: medium (the call is small, the sweep and its known-harmless list are the work).

U5. **Always-on `Window` events in Save Diagnostics, extended (DIAG).** The 200-event ring already exists (S177). Add to the same ring (no new thread, no file): popup opened and closed (name, window), dialog shown and answered, focus owner changes between windows, QML errors with their time. When: reconstructing what the user saw after a bad session on the second user's PC. Cost unused: a few bytes per event, same as today. Risk: low; do not log typed text (privacy; keyboard and mouse presses stay out, as S177 says). Size: small.

U6. **`window.errors` made a gate (TEST plus tool).** A TEST-mode flag, and a line in `wait.idle`'s answer, that returns the count of new QML warnings since a marker; the window audit and the sweep fail on any new binding loop. Today the audit finds loops by reading the answer. When: every automated UI run. Cost: none. Risk: none. Size: small. (Partly exists: `window.errors` with `since`; this is the named gate and the "known harmless" list kept in one place.)

U7. **gremlin-ctl words and MCP tools for the UI diagnosis calls (TOOL).** `gremlin-ctl window errors|find|popups|wait|scroll`, `threads`, `qt-log`, plus MCP tools for `qt.log`, `hello`, `help`, `test.*` (HAVE 6 and 7 list these as reachable only through `call`). Each future UI tool should be reachable by name the day it is added; a guard test (like `control_api_guard.rs`) fails for a call with no MCP tool and no ctl word, or an explicit reason. When: always, so agents stop writing `call` JSON by hand. Cost: none. Risk: none. Size: small to medium (a guard plus entries).

### Core now (recommended as trace rows, off means off)

U8. **TRACE row "Redraws" with parts `counts`, `frames`.** Per window and per page: frames drawn per second, items re-evaluating per second for named objects (an optional list), pages built and torn down, and the longest frame. Uses Qt's frame-swapped signal and the scene graph's own counters; nothing is hooked while the row is unticked, same rule as every other row (spec 01 S147). When: window feels slow or burns CPU while idle (problem 6), proving a speed fix, binding loops that never end. Output goes into the same trace.log lines and a `perf.frames` read call (like `perf.response`). Risk: low if the hook is attached only on tick and detached on untick; a hook on every window's frame signal must not itself cause redraws. Size: medium. This is the reusable form of what audits/2026-12-21-window-speed did by hand (the rule "reusable measuring tools become unticked rows" in memory speed-fixes-go-in-the-trace.md).

U9. **Memory row, per-window lines and QML object counts (build on the planned Memory row).** Add to the planned per-window lines: QML objects alive per window or page type, images and their pixel sizes held, Loader pages currently loaded. When: "which window holds the memory", leaks from pages that are never unloaded (the Window row already logs page load and unload). Cost: none unticked. Risk: counting objects walks the tree on the main thread: do it only on tick and at a stated interval, with a time cap per walk. Size: medium; belongs in the Memory row's batch, not a second one.

U10. **TRACE row "Input to window" (focus and keyboard).** Logs focus owner changes (item objectName and window), shortcuts matched (which action id, `action.list` names them) and key events swallowed by nothing (key pressed, no item and no shortcut took it). Not the characters typed for text fields: log the key name only for non-text keys, and nothing while a password-like or text field has focus. When: "the shortcut does nothing", Tab order and lost focus (problem 5). Cost: none unticked. Risk: medium for privacy (keyboard); same rule as S177, no typing content. Size: medium.

### Later

U11. **`ui.focus_chain` (API call).** Returns the order Tab visits in a window and flags dead ends (an item that takes focus and cannot give it up, or a control that cannot be reached with the keyboard). Size: medium. When: an accessibility pass, keyboard-only users. Needs real Qt focus-chain walking; unverified how Qt Quick exposes it for custom items.

U12. **`ui.snapshot_set` and `ui.compare` (TOOL).** Saves screenshots of every window at the standard scales as a named set (E:\... folder), and compares two sets by pixel difference, writing an image of what changed. When: after a Qt update (item 39), before a release (the picture-compare step already done by hand, MEMORY.md picture-compare-before-install), for "what did this change draw differently". Size: medium to large (pixel difference rules, font determinism; offscreen fonts need `QT_QPA_FONTDIR`). Mock-up rule: this compares real program pictures, it does not draw mock-ups.

U13. **`help.check` (API call or DOCTOR).** Opens every Help page and every link in Help text and in each window's Help buttons, reporting broken targets and pages no window points to; run in the test suite. When: before every release (the "Help vs the built program" living document step). Size: small to medium.

U14. **`window.record` (TEST).** Records a short sequence of window events (open, resize, focus, popup, answer) from a live session into a replayable list for `api.batch`. When: a user reports "I clicked here and it broke" and you want it replayed in a test copy. Cost unused: none. Risk: records keystrokes and clicks; keep it test-mode or explicit user opt-in only. Size: large.

U15. **Display-change simulator (TEST).** `test.set_screens` fakes a monitor going away, coming back, or changing scale, driving the same handler the real display-change event drives, so the window repositioning code is testable without unplugging a monitor. Pairs with U3 and U1. When: the OLED-drops-off case and laptop docking. Size: medium. Risk: only in test mode, like `test.set_windows`.

U16. **Watchdog on by default for the window thread, cheap form (DIAG).** The Not-responding stack dump is off by default (HAVE 5, watchdog.rs:46). Keep the beat and the 5 second report on in a minimal mode (one line, no stacks) so a freeze on a fresh install still leaves a time and the last window events; stacks stay on the option. This is a behaviour change (option default), so it needs the user's answer first (change control). Size: small.

## 4. Summary table

| Item | Layer | Cost unused | Risk | Size | Core or later |
|---|---|---|---|---|---|
| U1 window.move / window.state | API | none | low | small | core |
| U2 tray.set and tray read | API, TEST | none | low | small | core |
| U3 screens.list | API, DIAG | none | none | small | core |
| U4 ui.audit and ui_scale_sweep | API, TOOL | none | low | medium | core |
| U5 richer recent-events ring | DIAG | few bytes | low | small | core |
| U6 QML-error gate | TEST, TOOL | none | none | small | core |
| U7 ctl words and MCP tools for diagnosis calls, with guard | TOOL | none | none | small-medium | core |
| U8 Redraws trace row | TRACE | zero | low | medium | core |
| U9 Memory row: QML objects, images, pages | TRACE | zero | low-medium | medium | core (inside the Memory batch) |
| U10 Input to window trace row | TRACE | zero | medium (privacy) | medium | core |
| U11 ui.focus_chain | API | none | low | medium | later |
| U12 ui.snapshot_set and compare | TOOL | none | low | medium-large | later |
| U13 help.check | API/DOCTOR | none | none | small-medium | later |
| U14 window.record and replay | TEST | none | medium | large | later |
| U15 test.set_screens | TEST | none | low | medium | later |
| U16 minimal watchdog on by default | DIAG | tiny | low; needs user answer | small | later |

No timing data exists for sizes: "small, medium, large" are ranks only; the plan owner should quote times from claude/timings.md (kind: agent fix) once a batch is chosen. Anything not read in code is marked unverified above.

## 5. Notes for the planner

- All API additions need spec 13 entries and the user's answer before code (change control, CLAUDE.md); trace rows need spec 01 entries beside S146, S148, S176, S205 and an unticked default.
- U1, U2, U3, U15 together close the memory audit's missing `window.move` and tray calls and the second-user-PC blindness, and they are the same small file set (native/crates/app/src/shell window and tray calls, unverified exact files).
- Off-screen checks need `QT_QPA_FONTDIR` and `qoffscreen.dll` in the copy (audit 2026-12-13); U4 and U12 should set them themselves and refuse to run without fonts, otherwise they report false overflow.
- A test copy must never write the real data folder (HAVE 9 item 2): every UI tool above that starts a copy should check `program.paths` first.
