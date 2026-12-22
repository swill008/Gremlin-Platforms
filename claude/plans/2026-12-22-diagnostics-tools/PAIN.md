# Diagnosis pains of Gremlin-Platforms, 2026-11-19 to 2026-12-22 (study D-PAIN)

Read-only study, written 2026-12-22 04:08-04:11 (about 3 min of clock; agent clock), by D-PAIN. Sources are named folders of
`E:\RustBuild\wt\act-stage2\claude\` only: `todo.md`, `audits/` (2026-12-01 on, plus the 11-23 API study),
`plans/handover-2026-12-19-program-plugins.md`, `plans/handover-2026-12-21-port-cleanup.md`, `plans/fix-plans/*.md`,
`timings.md`. `audits/python-bug-log.md` (2,649 lines) was NOT read: it logs Python-era program bugs, not diagnosis
pain (unverified that it holds none). Paths below are relative to `claude\`. Anything not checked in the cited line is
marked "unverified". Already planned and not re-proposed: the Memory trace row and `perf.memory`
(`plans/2026-12-22-memory-trace/OPTIONS.md`). Where I name something that "exists", it is from the cited line only.

How to read the ranking: score = how often the pain came back x how many minutes or hours it cost. Times are the
ones recorded in the sources; "not recorded" is said where no time exists (the timing table has no kind for these).

## Ranked pains

| # | Pain | Times seen | Cost recorded | Best tool |
|---|---|---|---|---|
| 1 | A hang or freeze is explained from a dump or stack by hand, after the fact | 6 (2026-11-19, 11-20, 12-13 x2, 12-20, 12-20 PC freeze) | PC freeze 2 h 40 min lost; others not recorded | T1 self-dump, T2 wait-chain row, T3 layout-loop counter |
| 2 | A test copy touches the user's real data | 1 night, 5 files (2026-12-22) | not repaired yet; user must decide | T4 data-home guard |
| 3 | An agent needs a tool outside the program to place, hide, open or measure a window | 4+ places (2026-12-22, 12-13, 12-12) | 17-27 min per measuring agent | T5 window and tray calls, T6 page-open for every page |
| 4 | The slow part of a window is unnamed until a code audit finds it | 3 windows (12-21) | the 2.5 s of Live Log start-up had no step inside | T7 call-count row, T8 open-path timers on every window |
| 5 | The evidence for a user complaint is missing from the bundle or the log | 4 (11-19, 12-20 x3) | repeated "unverified" in the complaint audit; 3 + 4 exports sent piecemeal | T9 always-on ring log, T10 action journal |
| 6 | The check run is not the check that fails (local checks, flaky and stalling tests) | 4 CI round trips, 2 flaky tests, 1 stall | about 2.5 h CI loop (12-20) | T11 flake classifier, T12 load guard, T13 one "start and open everything" gate |
| 7 | The diagnostics tool itself is broken and nobody sees it | 2 (MCP server 12-19, test-mode gaps 12-12/13) | a whole session's tools failed; misdiagnosed once | T14 self-check of the MCP server and the API |

## 1. Hangs and freezes explained from a dump by hand

| Date | What happened | How it was diagnosed | Time | Would have helped |
|---|---|---|---|---|
| 2026-11-19 | Installed 1.0.39 window found visible with pages unloaded; "Nothing in the logs records a minimize, hide, show or tray action" (`plans/fix-plans/log-history.md:50`) | Reading logs; suggested check "add a log line on window show, hide and page unload, and on stall recovery" (`log-history.md:51`) | not recorded | window-state lines (the Trace Window row has since been specified, 01 S176) |
| 2026-11-20 | Main thread stopped 17-115 s while displays were off (gap SSM-MAIN-THREAD-PAUSE, `plans/fix-plans/spec-touchpoints.md:32`) | Probe numbers, web research, "Partly verified (timing)" (`ssm-freeze-displays-off.md:122`); cause was "unverified which" even later (`ssm-freeze-peekmessage.md:81`) | three read-only studies | what each thread waits in, sampled during the stall (T2) |
| 2026-12-13 07:33 | Batch-4 program hung; CPU flat, threads blocked; ~6 error lines a second until the hang (`audits/2026-12-13-hang-0733.md:9-18`) | A full dump existed but "no debugger installed" (`:18`); settling it "needs a debugger: WinDbg/cdb" (`:105`) | study 07:35-07:38 plus the dump read later | T1: program writes its own stack list |
| 2026-12-13 | Froze again on batch 6: same-thread deadlock found "from the dump with symbols" (`audits/2026-12-13-early-look-findings.md:19`) | dump with symbols | not recorded | T2: lock owner and waiter named in the freeze sample |
| 2026-12-20 06:27 | Installed copy froze, one core at 100 % in a QML layout loop on the Device Library page (`plans/handover-2026-12-19-program-plugins.md:76`) | stack from the "Not responding for 5 s" line in `system.log`; ended with taskkill at 06:33 | 6 min frozen | T3: layout-pass counter per window shows which window loops |
| 2026-12-20 14:34 | Whole PC froze while three fixers ran window tests and a compile (`audits/2026-12-20-process-audit.md:47`) | event log read; "very likely the test load, not proven" | 2 h 40 min lost (lead log stops 14:34:47, restart 17:16) | T12: load guard that refuses to start a heavy test job under load |

What exists already (from the cited lines): the watchdog logs the stacks once per stall with the recovery
(`audits/2026-12-21-port-cleanup/review/AUDIT-TAGS-A.md:52`, tests for S113), and the control calls `threads` and `ping`
(handover-2026-12-19-program-plugins.md:62 names them). The pain is that in the cases above the answer still came from a
dump, a debugger or a log read by hand. One more sign: in test mode the watchdog wrote nothing whether the option was
yes or no, "I have no direct view of the wiring ... thread names are not readable from here"
(`audits/2026-12-13-j3-smoke4-results.md:20-22`).

## 2. A test copy touches the user's real data (2026-12-22)

- What: the first version of the memory tool copied `configuration.json` unchanged; it points every folder setting at the
  real data folder, so test copies cleared the real Live Log file, wrote the real `system.log`, added three fake sticks to
  the real `library.json` and likely switched Elite Dangerous off in `plugins-state.json` (`audits/2026-12-22-memory/README.md:18`;
  detail `VERIFY.md:5-16`). Screen Saver Mode off in the real configuration: who did it is unverified (`VERIFY.md:13`).
- Diagnosed: by V-CHECK comparing file times with the backup (`VERIFY.md:11-13`). Not repaired (`VERIFY.md:16`); REPAIR.md
  exists (`REPAIR.md:23` says the tool now repoints paths).
- The program has no guard: a copy in test mode happily opens paths outside its home. Without the tool patch the same
  mistake can be made by any agent.
- Helped by: T4 below (the program itself refuses writes outside its home when started with `--test-api`), plus T15
  (a record of which process wrote which data file, so "who switched it off" is answerable).

## 3. Agents need an outside tool

- 2026-12-22 (`audits/2026-12-22-memory/RECIPE.md:8`): "Could not start: qml/Main.qml was not found" until
  `GREMLIN_RESOURCE_DIR` was set; the deploy folder has `app\` and `res\` side by side so the search up from the exe
  never finds `qml\Main.qml` (`shell/program/paths.rs:16` as cited there). Found "by the first failed start".
- 2026-12-22 (`RECIPE.md:48`, `README.md:124`): the tool runs a guard thread that polls every 10 ms and moves any window on a
  forbidden screen with `SetWindowPos`, because there is no `window.move` and the first window shows at Qt's default place.
  "A flash of a few frames is possible" (`RECIPE.md:48`). Tray in and out also had to be done outside (task statement; the
  OWNERS text says trimming runs only when hidden to the tray, `OWNERS.md:69`).
- 2026-12-22 (`audits/2026-12-22-memory/M2-windows.md:13`): "no command id exists for the Keyboard page or the Output View page"
  and `view.deviceBindings` shows whatever device was selected; the Logical Device and OSC pages could be opened but
  that they show those pages "is unverified".
- 2026-12-12 (`audits/2026-12-12-j3-smoke-results.md:27`): "No editor-open control call exists (window.open takes menu ids
  only)"; and `test.answer_dialog` did not answer the Add Script file dialog (`:38`, unverified guess about the timer's thread).
- 2026-12-21 (`todo.md:189`, item 223): `window.set` cannot set a two-handle range slider.
- Cost: each measuring agent took 17-27 min by its own clock (`audits/2026-12-22-memory/README.md:54`); the table has no
  kind for it. Helped by T5, T6, T16 below.

## 4. The slow part of a window is unnamed until a code audit

- 2026-12-21 (`audits/2026-12-21-window-speed/README.md:5-13`): Live Log opened in 2.8 s with "2.5 s of start-up code with no
  step inside, so the cause is not named yet"; vJoy Viewer 1.9 s had about 15,700 "List the vJoy devices" calls per open (this
  count did come from the Response Times trace); the Device Mapping Editor had "about 320 ms untimed".
- The audit lists "untimed open paths: Home cards, HidHide reload, the vJoy picker, the Xbox window, the Device Bindings page,
  the Drivers and Options windows, Screen Saver refreshes, the control API `state`" (`README.md` of that folder, "Untimed open
  paths"). Causes were then found by reading code (AUDIT-REPEAT, "costs estimated from code").
- Fixed: vJoy Viewer 1,866 -> 373 ms, Live Log 2,788 -> 232 ms (same README, "Re-timed"). Three Response Times rows were added.
- Home cards, to-do 206 (`todo.md:62-64`): 5 handlings of one notice at about 75 ms each, found by "stack samples of the
  built program", i.e. by hand.
- Helped by T7 and T8.

## 5. Evidence for a complaint missing

- 2026-12-20 vJoy Viewer complaint (`audits/2026-12-20-vjoy-viewer-complaint/README.md:48`): module files not in the
  bundle, "cannot be read"; "Diagnostic logs were at Warning, so there is no runtime trace"; later "Unverified" at
  `:99`, `:114`, `:128`, `:191`, and which button the user meant (`:191-194`) had to be asked.
- User on 2026-12-20: "this complaint needed a bundle, three stick exports, four vJoy exports and screenshots",
  "not piecemeal" (`todo.md:148`, item 212). Item 212 (DIAG-EXPORT, nine-part tick list) is built and installed 2026-12-20 12:08.
- 2026-11-19 (`log-history.md:50-51`): nothing logs minimize, hide or show.
- Helped by T9 and T10 (the ring log and the journal answer "what was running before it broke" without the user having
  ticked anything first).

## 6. The check that ran is not the check that fails

- 2026-12-20, release 2.0.7: four CI round trips, about 2.5 h (`audits/2026-12-20-process-audit.md`, "The circles" 1): fmt, stale
  API reference plus "one intermittent race test", clippy on `gremlin_ui_shim`, one ui test because the mirror was cut short.
- Action list batch: the program "did not start at all" (a plain AbstractButton given `actionId`), 284 window-test errors; "No early
  'start the program and open every window' check" (same file, "The circles" 2).
- Flaky tests: OSC test `test_trace_tab.py:322` waits on the program clock, a virtual clock in test mode can end the wait
  early (`audits/2026-12-21-port-cleanup/review/REVIEW-TESTS.md:3`); to-do 233 pipe test failed once in 9 runs
  (`todo.md:76`); shim window-tools tests stall beside heavy builds (to-do 231, `plans/handover-2026-12-21-port-cleanup.md:214`;
  the item is no longer in `todo.md`, unverified why: FU-SHIM was merged per `:225`); older: CI Button Map stall
  (`timings.md:157`), part 6 stalled under load (`timings.md:39`, to-do 47), tool window fit run lost 8 min to a load stall
  (`timings.md:231`).
- Helped by T11, T12, T13.

## 7. The diagnostics tool itself fails silently

- 2026-12-19: MCP `gremlin_state` failed with "No module named 'gremlin'"; the first report called it a stale copy
  (`plans/handover-2026-12-19-program-plugins.md:70`), the correction says the server's import path pointed at a file that moved
  at the J3 gate, "so every session's server failed" (`:77`).
- 2026-12-13 test-mode gaps: a test-mode program ran with a stale "TODO (TMP-83)" ERROR at every start
  (`audits/2026-12-13-j3-smoke4-results.md:17-18`), exactly the kind of known noise that hides new errors.
- `audits/2026-12-22-memory/RECIPE.md:32`: "Unverified: the exact behaviour of every one of the ~150 control calls".
- Helped by T14.

## Tools that would have shortened these (all unticked trace rows or API calls; none re-proposes the Memory row)

| Ref | Tool | Kind | Shortens | Effort (rough guess, no timing data in `timings.md` for these kinds) |
|---|---|---|---|---|
| T1 | `program.dump` call plus automatic minidump and symbolised stack text on watchdog freeze (written next to `system.log`) | API + watchdog | pain 1 (needed WinDbg, none installed) | about 1 agent, 20-40 min |
| T2 | Freeze sample names, per thread, what it waits on and which lock owner (Trace row "Waits") | trace row | pain 1 (deadlocks 12-13) | about 1 agent, 30-60 min |
| T3 | Layout-pass and redraw counter per window (Trace row "Layout"), alarm when one window passes N layouts in a second | trace row | pain 1 (12-20 loop) | about 1 agent, 20-40 min |
| T4 | Data-home guard: with `--test-api` the program refuses to read or write outside its own home and says so (error code) | program | pain 2 | about 1 agent, 20-30 min; needs a spec line (test mode, page 13) |
| T5 | `window.move`, `window.place` (screen, x, y) and tray in/out calls (`program.tray`) | API | pain 3 | about 1 agent, 20-30 min |
| T6 | `window.open` and `page.open` by id for every page, including Keyboard, Output View, Logical Device | API | pain 3 | about 1 agent, 20-30 min |
| T7 | Call-count row: counts per named internal ask (driver call, file read, module scan), top N per window open | trace row | pain 4 (15,700 calls found by audit) | about 1 agent, 30-60 min |
| T8 | An open-path timer set on every window by default (Response Times "First paint" plus untimed gap = total minus parts) | trace row | pain 4 ("no step inside") | about 1 agent per 3 windows, 20-30 min |
| T9 | Always-on small ring log at trace level, dumped into Save Diagnostics (not shown in the History) | program | pain 5 | about 1 agent, 30-60 min; spec 01 S132 changes |
| T10 | Action journal row: window opened, button, option changed, mode changed, profile run, with times (user actions only) | trace row | pain 5 (what the user did) | about 1 agent, 30-60 min |
| T11 | `tools/flake_repeat.py <test> <n>`: runs one test n times under a time limit and prints pass count and slowest | tool | pain 6 (233, OSC) | about 20 min |
| T12 | Load guard: before any heavy job, check free memory and running test copies, refuse above the limit | tool | pain 6 (2 h 40 min) | about 20 min |
| T13 | One `tools/gate.sh`: start the built program in test mode, open every window, then CI mirror in the same order as `ci.yml` | tool | pain 6 | about 30 min; the window audit exists (8/8, handover :253), so this chains it |
| T14 | `gremlin_mcp --selfcheck` and a CI step that starts a test-mode copy and calls `state` through the server | tool + CI | pain 7 | about 20 min |
| T15 | Data-write journal: each write to a data file records pid, test mode and file (Trace row "Files") | trace row | pain 2 ("who switched it off") | about 30 min |
| T16 | `program.paths` call and automatic resource-folder search for a deploy folder with `app\` and `res\` side by side | API | pain 3 (first failed start) | about 15 min |

## Limits of this study

- Times in the sources are sparse; "not recorded" means I found none in the files read, not that none exist.
- The Python-era SSM freeze studies (2026-11-19, 11-20) are counted because the same pain (no record of what the program
  was waiting in) applies to the Rust program; whether the Rust watchdog now covers it was not checked.
- `python-bug-log.md`, the older handovers and `rust-port-handover-*` were not read (time budget).
