# Diagnostics toolbox: catalogue, ranking and recommended bundle (D-DESIGN, 2026-12-22)

Planning study only, 04:14 to about 04:25. Nothing here is approved, built or in the spec (change control: every call, row or bundle part needs the user's yes and a spec statement first). Paths are in `E:\RustBuild\wt\act-stage2`; `N` = `native/crates`. Built from the scouts' files in this folder: `HAVE.md` (what exists), `PAIN.md` (past pains), `TEST.md`, `PLATFORM.md` and the six `DOMAIN-*.md` files, plus the planned Memory row (`claude/plans/2026-12-22-memory-trace/OPTIONS.md`), which is not re-proposed. Where a scout's item is reused, its id is given (I1 = DOMAIN-INPUT-OUTPUT, P = DOMAIN-PROFILE-CONFIG, U = DOMAIN-UI-WINDOWS, ST = DOMAIN-STABILITY-PERF, E = DOMAIN-SYSTEM-ENV, S = DOMAIN-SUPPORT-TESTING). "Unverified" marks anything not read in code tonight.

Words: control API = the program's named-pipe remote control (gremlin-ctl, the Model Context Protocol (MCP) server); Trace row = an unticked row in Debug > Live Log > Trace (off means off: nothing read, kept or sampled); test mode = a copy started with `--test-api`; Save Diagnostics = Help > Save Diagnostics and `support.bundle`.

Effort figures come from `claude/timings.md` "Rules of thumb" (lines 9-23): agent feature or docs 3-8 min per agent; Rust fix without cargo 1-4 min; Opus new shared owner or feature 10-16 min; merge of N branches about 4 min plus compile check about 4 min plus 5-20 min per compile fix. The end build and checks (about 20 min) and the dev install (2-5 min) are counted once per batch, as in OPTIONS.md:166.

## 1. The idea: five shared owners, many small tools

The user wants a standing toolbox, not one-off fixes. Most of the 90-odd scout items fall into five patterns. Building each pattern once, as a registry that every area adds to, keeps the toolbox small and lets new subsystems join without new tools ("design for change": each piece declares its own entry; a guard test fails on an undeclared piece).

| Owner | What it is | Who adds to it | Guard test | What exists to build on |
|---|---|---|---|---|
| O1 Doctor | `doctor.run`: an ordered list of read-only checks, each {area, check, ok/warn/fail, detail, fix, source}. Same text as `SUMMARY.txt` at the top of every Save Diagnostics zip, a `gremlin-ctl doctor` word and (later, picture first) a Help button | each subsystem registers its checks at start, the way trace snapshots register (`N/core/src/trace/control.rs:157` `register_snapshot`) | every program-map subsystem page has at least one registered check or a written "none, because" | `health.list` (5 fixed checks, `N/core/src/health.rs:28` `CHECKS: [&str; 5]`) becomes the first registrant; no second rule set |
| O2 Facts and snapshots | `diag.facts {section?}`: named read-only fact sections (environment, screens, paths, drivers, threads, settings audit, memory). `diag.snapshot {name}` keeps a set under a name; `diag.compare {a, b}` answers the differences field by field. Save Diagnostics writes each section as a file; `tools/bundle_report.py` reads the same JSON offline | each subsystem registers a section with a privacy class and a "in the bundle by default" flag | every section has a privacy class and a bundle answer; the bundle part list is generated, not hand-kept | Save Diagnostics parts today are a fixed array (`N/os_win/src/diagnostics.rs:77` `PARTS: [DiagPart; 9]`); the planned `perf.memory` mark/compare (OPTIONS.md:108-109, E4) is the first user |
| O3 Sessions (record and replay) | one JSON-lines file format for a session: input events, control calls and window actions with times; replay through `test.send_input` on the test clock (exact) or `input.simulate` (real, confirm); an optional expectation file checked against the outputs | the Input Monitor tap (`N/core/src/input_monitor.rs`), the API journal row (R1), window actions | a replay of a recorded session reproduces the recorded outputs in test mode | `test.send_input`, `test.step_clock`, `api.batch`, `outputs.recent`, `test.read_outputs` (HAVE.md:19-42) |
| O4 Capped journals | tiny always-on files with one cap and one privacy rule: how the last run ended, device arrivals and removals, environment at each start | each journal declares its cap and fields | every journal has a cap and is listed in Save Diagnostics | none persistent today: plug events live only in the in-memory `events.tail` ring, lost at exit (DOMAIN-SYSTEM-ENV.md:16) |
| O5 Test copy | one blessed way to start a test copy: program option `--test-home <folder>`, the test-home fence (G1) and one Python module `tools/test_copy.py` used by every harness and tool | every harness and tools/ script that starts a copy | a test fails if a harness starts the exe without `tools/test_copy.py` | three copies of the start environment today (TEST.md section 5: `test/behaviour/harness.py:115-155`, `test/parity_ui/harness.py`, `tools/memory_parts.py`) |

O4 is the only owner that breaks "off means off" (a few kilobytes on disk, no running cost), so it needs the user's answer first (question 4).

## 2. Ranked catalogue (value for cost)

Rank 1 is best value for cost. "Now" = recommended for the next two batches; "later" = after the core is in use; "not" = not recommended, with the reason. Groups: GUARD (safety guard), API (control API), ROW (Trace row), TEST (test mode and test tooling), SUPPORT (Save Diagnostics and support tools).

### 2.1 Recommended now

**1. G1 Test-home fence and `test.paths` (GUARD + TEST). Now.**
- Does: in test mode the program's one folder owner treats any folder setting outside the test home as unreachable and falls back to the home (announced once, like today's fallback), ignores a last or recent profile outside the home, and refuses to start test mode when the home is the real Windows profile folder. `test.paths` answers the resolved folders so a harness can assert them before it does anything.
- Future: every agent, harness and tool that copies a user's data; a second test copy run by the user; any new folder setting (it goes through the same owner).
- Pains: PAIN.md:44-55 and VERIFY.md section 0 (five real files touched, repair still pending): prevented outright, and the hours of checking and repair not needed.
- Cost: unused none (only in test mode); used one check per folder at start.
- Risk: low; test mode only. The device-library folder key was not seen in the owner's list (`N/core/src/data_folder.rs:285-292`), so whether it goes through the same owner is unverified and must be checked by the builder.
- Files: `N/core/src/data_folder.rs` (Rust; owner of folder choice and fallback, header :1-13), last-profile reader (unverified file), `N/app/src/test_mode/` call. Spec 13, draft S132: "In test mode every data folder is inside the test home: a folder setting outside it falls back to the home and is said once in system.log; a last or recent profile outside it is not opened; test mode refuses a home that is the Windows profile folder; `test.paths` answers the folders in use."
- Effort: 3-8 min (agent feature).

**2. G2 `--test-home`, resource search and `tools/test_copy.py` (GUARD + TEST, owner O5). Now.**
- Does: `gremlin_app.exe --test-home <folder>` implies test mode, offline and off-screen, writes the home marker and applies G1; the resource search also tries `<exe folder>\..\res` (the deploy layout) and its error names `GREMLIN_RESOURCE_DIR`. One Python module starts, waits for, stops and copies data for a test copy, and the three harnesses use it.
- Future: every measuring, window, soak or replay run; a new agent starts a copy with one line.
- Pains: PAIN.md:59-61 ("qml/Main.qml was not found" until the variable was set), PAIN.md:72 (17-27 min per measuring agent; this removes the start-up part, rough guess a few minutes each).
- Cost: none unused. Risk: low. Files: `N/app/src/main.rs` (option), `N/app/src/shell/program/paths.rs:16-29` (search), `tools/test_copy.py` (new), `test/behaviour/harness.py`, `test/parity_ui/harness.py`. Spec 13 S133 draft: "`--test-home <folder>` starts a test-mode copy whose home is that folder, offline and off-screen unless `--screen N` is given."
- Effort: Rust part 1-4 min (without cargo); Python part 3-8 min (agent feature).

**3. A1 `window.move`, `window.state` and `screens.list` (API). Now.**
- Does: moves one of the program's windows to x, y or a named screen, sets normal, minimized, maximized or hidden, and lists every screen (geometry, scale, refresh, primary, which windows are on it); confirm outside test mode. The screens list is also a fact section (O2) so the bundle carries it.
- Future: keeping test windows off the OLED, rescuing a window left off-screen after a monitor drops off, a second user's display or scale problem.
- Pains: PAIN.md:62-65 (10 ms `SetWindowPos` guard thread, a possible flash on the forbidden screen), TEST.md section 1.
- Cost: none unused. Risk: low; only the program's own windows. Files: window calls under `N/app/src/shell/` (exact file unverified), the window owner in `N/ui/src/`. Note `window.read details` already gives one window's geometry (DOMAIN-UI-WINDOWS.md:9), so this adds moving and the screen list, not geometry reading. Spec 13 S134 draft: "`window.move {window, x, y | screen}` and `window.state` place the program's own windows (confirm outside test mode); `screens.list` answers every screen and the windows on it."
- Effort: 3-8 min (agent feature).

**4. A2 `tray.set {in|out}` and a tray read in normal mode (API). Now.**
- Does: hides the main window to the tray and shows it again through the tray's own code path, and reads the tray state outside test mode too.
- Future: tray-versus-window bugs, memory with the window hidden, sleep and display-off checks.
- Pains: PAIN.md:62-65 (Win32 minimize trick, impossible off-screen); no menu command exists for it (`qml/main_commands.js` has only a "tray" keyword at :186).
- Cost: none. Risk: low; must call the tray owner, not a second path. Files: the tray owner (`N/app/src/tray_host.rs`, shared with the Memory batch's MEM-HOOKS, so the call lives in its own call file and only calls into it). Spec 13 S135 draft: "`tray.set {in|out}` hides the main window to the tray or shows it, the same way the tray menu does; `tray.state` reads it."
- Effort: 1-4 min (Rust without cargo).

**5. S1 Client coverage and self-check (SUPPORT/TEST tooling). Now.**
- Does: a generic `gremlin_call {name, args}` MCP tool so no call is unreachable, tools for `qt.log`, `hello` and `help`, `server.py --selftest` that prints the interpreter, import path and pipe answer, a generated README tool count, and gremlin-ctl words for `threads`, `perf`, `qt-log`, `errors` and `doctor`. The existing Rust guard (`N/app/tests/control_api_guard.rs:358`) gains the ctl words.
- Future: every agent session; every new call is reachable the day it lands.
- Pains: PAIN.md:113-117 (the MCP server failed for every session, first misdiagnosed); HAVE.md:83-91 (README count stale, calls only through `call`).
- Cost: none. Risk: low. Files: `tools/gremlin_mcp/server.py`, `README.md`, `N/ctl/src/cli.rs`, `help.rs`. Spec 13 S136 draft: "Every call is reachable from the MCP server, by name or through `gremlin_call`; the server's `--selftest` names its interpreter, import path and whether the program answers."
- Effort: 3-8 min (agent feature).

**6. A3 `program.stacks` (API). Now.**
- Does: samples every thread's stack at once from the API thread, with names, wait chain and the exe build id, and answers the text the watchdog writes; it works while the window thread is frozen and with the watchdog option off.
- Future: any freeze or stall, on this PC or (through gremlin-ctl) a second user's; the first step before any dump.
- Pains: PAIN.md:30-35 (six hangs read by hand; 2026-12-13 07:33 had a dump but "no debugger installed", PAIN.md:32). Rough guess: 30-120 min down to a few minutes per hang.
- Cost: unused none; used a brief thread suspend, as the freeze report (300 ms limit, `N/os_win/src/freeze_sample.rs:38`). Risk: low; reuses `thread_stacks_block` (`N/os_win/src/stall_report.rs:608`) and `wait_chain_block` (:197), refuses a second call at once.
- Files: new `N/app/src/shell/diag_calls/stacks.rs`, `register.rs`. Spec 13 S137 draft: "`program.stacks` answers a stack sample and wait chain of every thread now, also while the window is frozen."
- Effort: 1-4 min (Rust without cargo).

**7. O1 `doctor.run` with the first checks (API + SUPPORT). Now.**
- Does: runs every registered check and answers a list with ok, warning or problem and a fix per line; Save Diagnostics puts the same text first as `SUMMARY.txt`. First checks: folders inside the data folder and writable (would have named tonight's copy), resource folder and exe versions agree, drivers (`drivers.status`, `hidhide.state`), watchdog option off, Health findings, plugin and script load errors, previous run ended badly (item 9), QML errors since start.
- Future: the first step of every report; the second user presses one button and sends one text; agents run it before a test.
- Pains: PAIN.md:88-97 (complaint evidence missing, many "unverified" lines); DOMAIN-SUPPORT-TESTING.md:43 (a day of round trips).
- Cost: none unused. Risk: low (read only); a wrong "problem" misleads, so each check cites its source. Files: new `N/core/src/doctor.rs` (owner, registry), `N/core/src/health.rs` (registers its 5 checks), `N/app/src/shell/diag_calls/doctor.rs`, `N/os_win/src/diagnostics.rs` (`SUMMARY.txt`). Spec 13 S138 and 01 S215 draft: "`doctor.run` answers every registered check; each subsystem registers its own; Save Diagnostics starts with the same list as SUMMARY.txt."
- Effort: 10-16 min (Opus new shared owner).

**8. O2 facts, snapshots and `env.report` (API + SUPPORT). Now (owner in the Memory batch, sections in the next).**
- Does: one registry of fact sections; `diag.snapshot` keeps named sets and `diag.compare` diffs them; the first sections are memory (the planned `perf.memory`), screens (A1), paths (G1), environment (Windows build and update revision, elevation, session type, graphics cards and drivers, power plan, Efficiency mode, scene graph backend; E1, S3).
- Future: "what changed since it worked" (two snapshots), before and after an update, a second user's PC, a leak check, a settings mistake.
- Pains: PAIN.md:88-97 (evidence missing), DOMAIN-SYSTEM-ENV.md:32 (an update broke it, 30-60 min and the user's PC needed).
- Cost: none unused. Risk: low; computer name must join the scrub list (DOMAIN-SUPPORT-TESTING.md:74). Files: new `N/core/src/diag_facts.rs` (owner); environment reader in `N/os_win/src/` (new file); `diagnostics.rs` reads sections. Spec 13 S139 draft: "`diag.facts`, `diag.snapshot` and `diag.compare` read, keep and compare named fact sections; each subsystem declares its own section and its privacy class."
- Effort: owner 10-16 min (Opus new shared owner); environment section 3-8 min (agent feature).

**9. S2 Previous-run record and `crash.list` (SUPPORT + API, journal owner O4). Now, after question 4.**
- Does: a "running" marker at start, removed on a clean exit; a leftover marker at the next start records that the last run crashed or was killed, with the newest crash dump and crash line; `state` carries `previous_exit` and `crash.list` lists dumps and crash lines.
- Future: "it closed by itself", power loss, a Windows restart, a vJoy blue screen (the user's PC has had four).
- Pains: DOMAIN-STABILITY-PERF.md:42 (a crash that left nothing cannot be told today).
- Cost: unused one tiny file write at start and one remove at exit (not zero; question 4). Risk: low. Files: `N/app/src/main.rs` start and exit, `N/os_win/src/crash_dump.rs` (list). Spec 01 S216 draft: "The program records whether its last run ended cleanly; `state` and Save Diagnostics say so."
- Effort: 3-8 min (agent feature).

**10. A4 `log.search` (API). Now.**
- Does: one search over system, user, event, Live Log, trace and crash logs and their backups, by text or pattern, since a time or marker, with context lines, newest first, capped.
- Future: any "when did this happen" question, by a person, an agent or `bundle_report.py`.
- Pains: DOMAIN-SUPPORT-TESTING.md:49 (5-15 min each time; `trace.read find` covers the trace only, HAVE.md:24).
- Cost: none. Risk: low; size cap per file. Files: new call beside `N/app/src/shell/ctl_calls/log_calls.rs`. Spec 13 S140 draft: "`log.search` finds lines across all log files and their backups."
- Effort: 1-4 min (Rust without cargo).

**11. R1 API journal row (ROW). Now.**
- Does: while ticked, one line per control call: caller, name, argument names (values only for a declared safe list), duration, result.
- Future: "an agent or script changed something", a slow or hanging MCP tool, a plugin flooding the API; it also feeds O3 recording.
- Pains: PAIN.md:113-121 (the tool itself failing unseen); VERIFY.md section 0 ("who switched it off" unanswerable).
- Cost: unused zero (one atomic load per call); used one line per call. Risk: arguments can hold user text, so values only for named safe calls. Files: control owner (`N/core/src/control.rs`, unverified exact place), the row's seven plumbing places (OPTIONS.md:41). Spec 01 S217 draft: "The Trace tab has an API row: one line per control call with caller, name, time taken and result."
- Effort: 3-8 min (agent feature).

**12. T1 Fire drills: `test.stall`, `test.panic`, `test.log_flood` (TEST). Now.**
- Does: makes a bounded stall, panic or log flood on a chosen thread so the watchdog, `program.ping`, `program.stacks` and the doctor can be proven on the real program.
- Future: after any change to the diagnostics, before a release, proof runs that must fail on the old code.
- Pains: PAIN.md:118-119 (known noise hid new errors); DOMAIN-STABILITY-PERF.md:48 (a broken diagnostic found only at the real freeze).
- Cost: none outside test mode (refused). Risk: low; each call has its own limit. Files: `N/app/src/test_mode/calls.rs` area. Spec 13 S141 draft: "`test.stall`, `test.panic` and `test.log_flood` exist only in test mode, each bounded."
- Effort: 1-4 min (Rust without cargo).

**13. R2 Path row and `binding.explain` (ROW + API). Now (one Opus agent).**
- Does: one line per ticked input event with its whole path (raw value, claim, mode, each binding considered and why it ran or not, actions, outputs, hop times); `binding.explain` answers the same "would it fire now, and what stops it" without running anything. Both use one reason field built once in the wiring.
- Future: the product's most likely complaint, "my button does nothing" or "wrong output", on any PC; the base for I3 counters and the doctor's profile checks.
- Pains: DOMAIN-INPUT-OUTPUT.md:47-50 (four stores joined by time by hand; 15-40 min per case, rough guess).
- Cost: unused zero (same one-check design as control tracing, spec 02 S95); used one line per event, axis rate limit applies. Risk: medium; the wiring hot path (`N/core/src/wiring.rs`, not read tonight) must not allocate when off.
- Spec 01 S218 and 13 S142 draft: "The Path row writes, per ticked control, the whole path of each event and why each binding did or did not run; `binding.explain` answers the same without running it."
- Effort: 10-16 min (Opus new shared owner).

**14. A5 `program.dump {confirm}` plus Windows thread names and richer crash dump flags (API). Now, after question 5.**
- Does: writes a minidump of the running program into the diagnostics folder on request; thread names reach Windows (`SetThreadDescription`) so dumps and the stack sample name them; crash dumps add handle data and the memory-region map.
- Future: a hang `program.stacks` cannot explain, a handle leak after the fact; `tools/dump_stacks.py` (later item 24) reads it without a debugger.
- Pains: PAIN.md:32-33 (dump read by hand, no debugger). Cost: none unused; used tens to hundreds of MB on disk (unverified). Risk: medium privacy (memory holds file names and profile data), so never in the bundle without its own unticked part. Files: `N/os_win/src/crash_dump.rs:379-387`, `N/core/src/threads.rs:183`, a new call file. Spec 13 S143 draft: "`program.dump {confirm}` writes a dump of the running program into the diagnostics folder; it is never added to Save Diagnostics unless that part is ticked."
- Effort: 3-8 min (agent feature).

**15. A6 `threads.list` version 2 and `perf.cpu` (API + SUPPORT). Now.**
- Does: adds per-thread processor time, timer period, runs and overruns, input queue depth and high-water mark, ended threads with the reason and the panic count; `perf.cpu {seconds}` names the busiest threads, Qt's and drivers' included.
- Future: "a feature silently stopped", "it uses the processor while idle", dropped input.
- Pains: DOMAIN-STABILITY-PERF.md:39-40,44 (no thread-ended list, no per-thread figure on a PC you cannot see).
- Cost: unused a few atomic counters per timer run (not zero, stated; or only while a Stability tick is on, question 6). Risk: low; owner `N/core/src/threads.rs`. Spec 13 S91 changes (it says today that no depth is kept). Effort: 3-8 min (agent feature).

**16. T2 Flaky-test and load tools (TEST tooling). Now.**
- Does: `tools/flake_hunt.py <test> <n>` runs one test n times alone and under load and prints the pass rate and slowest; `test/run_tests.py` exports the part count so limits scale; a load guard refuses a heavy job when memory is low or test copies are running; the pipe frame read waits on the handle (to-do 233).
- Future: every flaky test and stall; protects the PC.
- Pains: PAIN.md:101-110 (four CI round trips, about 2.5 h; to-do 233 at `claude/todo.md:76`); PAIN.md:35 (PC freeze, 2 h 40 min lost).
- Cost: none. Risk: low. Files: `tools/flake_hunt.py` (new), `test/run_tests.py`, `tools/gremlin_mcp/pipe_wire.py:624`. Spec: none (tools and test code only). Effort: 3-8 min (agent feature).

### 2.2 Later (one line each; build when the core is in use)

| Rank | Tool | Group | Serves (future, past pain) | Cost unused | Risk | Effort (kind) |
|---|---|---|---|---|---|---|
| 17 | R3 Redraws row and `perf.frames` (frames per window from Qt's `frameSwapped`, longest frame, pages built and torn down; U8, PLATFORM option 5) | ROW | idle processor, layout loops; PAIN.md:34 (06:27 loop), :75-86 (window speed) | zero | low; hook only while ticked | 10-16 min (Opus new feature, C++) |
| 18 | R4 System row (sleep, resume, display, lock, Remote Desktop, monitor change, clock jump; E4) with `test.power_event` and `test.display` (E9) | ROW + TEST | dead devices after sleep, blank windows; PAIN.md:31 (SSM freeze, three studies) | zero | low | 3-8 min each (agent feature) |
| 19 | Device journal `devices.history` and `env.changes` (E2, E3, I8), owner O4 | SUPPORT + API | "my stick vanished after the update"; DOMAIN-SYSTEM-ENV.md:32-33 | a few KB a day (question 4) | low | 3-8 min (agent feature) |
| 20 | O3 Sessions: record and replay with `outputs.check` (I5, I6, S16, U14) | TEST + API | "only after twenty minutes of flying", regression after an upgrade, a second user records and we replay | zero | medium (what the user pressed; label the file) | 10-16 min (Opus new shared owner) plus 3-8 per client |
| 21 | Doctor checks round two: `profile.lint` (P2), `settings.audit` (P4), `drivers.check` (E5), `env.access` (E7), I7 output checks | API (via O1) | profile mistakes, silent settings write failures, half-installed drivers | zero | low | 3-8 min per check group (agent feature) |
| 22 | Save Diagnostics manifest, size preview and leak scan (S4) | SUPPORT | second user's privacy; nothing checks a zip today (DOMAIN-SUPPORT-TESTING.md:58) | zero | low (warns only) | 3-8 min (agent feature); dialog change needs a picture first |
| 23 | `tools/bundle_report.py` summary, search and diff (S8, P10, E13), reading O2's JSON | SUPPORT | a report arrives: one page in minutes | zero | none | 3-8 min (agent feature) |
| 24 | `tools/dump_stacks.py` (ST9: promote the export-hang reader, read .dmp files) | SUPPORT | any dump without a debugger; PAIN.md:32 | zero | none | 3-8 min (agent feature) |
| 25 | `tools/soak.py` (ST8, S12) on `perf.memory`, `threads.list` v2 and G2 | TEST | leaks over hours, "is this build slower"; follows the load-test announcement rule | zero | PC load | 3-8 min (agent feature) |
| 26 | `ui.audit` and `tools/ui_scale_sweep.py` (U4) | API + TEST | text cut off at a scale (to-do 210, `claude/todo.md:73`), Qt updates | zero | false alarms; needs fonts off-screen | 3-8 min call, 3-8 min sweep |
| 27 | Data row (who read or wrote which data file; P7, T15) | ROW | "who switched it off" (VERIFY.md section 0) | zero | low; but writes are spread over several `write_atomic` functions (`N/core/src/config/writing.rs:74`, `plugins/state.rs:186`, `recovery.rs:42`), so one shared writer is needed first | 10-16 min (Opus, shared writer) |
| 28 | `env.events` Windows Event Log extract (E8) | SUPPORT | bugchecks, display driver resets, device problems, evidence that dies at reboot | zero | medium (scrub, cap, own tick) | 3-8 min (agent feature) |
| 29 | Plugins and scripts row and `plugins.doctor` (S10) | ROW + API | plugins are the active feature; plugin floods, script exceptions | zero | low | 3-8 min each |
| 30 | Counters `bindings.stats` and queue depth per device (I3, I12) | API + ROW | dead bindings, which device dropped events | zero when off | low | 3-8 min (agent feature) |
| 31 | `profile.diff` and `history.diff` (P3), `data.check` (P5) | API | "it worked yesterday", Library and folders disagree | zero | low | 3-8 min each |
| 32 | Start-up timeline `perf.startup` (ST6) | API + ROW part | slow start on a second user's PC | a dozen clock reads at start | low | 3-8 min (agent feature) |
| 33 | `osc.diagnose` and `tools/osc_echo.py` (S9) | API | "the game does not hear us" | zero | low | 3-8 min (agent feature) |
| 34 | `ui.snapshot_set` and `ui.compare` (U12), `test.set_screens` (U15), `help.check` (U13), `ui.focus_chain` (U11) | TEST + API | Qt updates, picture compare before install, OLED drop-off, broken Help links | zero | low | 3-8 min each |
| 35 | Stuck-output watchdog (I9), `test.fail_output` (I10), `test.storm` (I11), macro step row (I13), regression packs (I15), VM install smoke test (S17), slow lock waits (ST11), labelled main-thread jobs (ST12), log flood collapse (ST13), `perf.calls` (ST14), Helper row (E12), `test.load_bundle` (E14) | mixed | as in their scout files | zero (ST13 changes log behaviour: spec first) | low to medium | 3-8 min each; ST12 10-16 (Opus) |

### 2.3 Not recommended (reason)

- QML debugger `QQmlDebuggingEnabler`: opens a debug server that can run code in the program (PLATFORM.md option 6); security risk for a second user.
- Event Tracing for Windows providers: large, and stacks plus the Timing row cover today's needs (PLATFORM.md option 7).
- Windows Error Reporting `LocalDumps` registry write: changes system settings (PLATFORM.md option 3); document it instead.
- `devices.holders` by handle enumeration (E10) and the `gremlin-probe.exe` second program (E11): large, fragile; the environment section's list of known other remappers covers most cases first.
- Handle counts by type; per-window processor time (OPTIONS.md:114-115 already rejects it).
- `data.repair` (P9): writes user data; revisit only after `data.check` has been used for a while.
- Always-on output ring in every bundle (I4): changes Run cost; revisit with `perf.latency` numbers (question 7).
- A graph in the Trace tab (OPTIONS.md:111-112).
- Turning the watchdog on by default: `program.stacks`, the previous-run record and a doctor line ("the option is off") give most of the value without it (question 8 asks the user).
- A "row declares itself" refactor of the seven plumbing places (OPTIONS.md:41): worthwhile for design for change but touches every row; offer it as its own batch later, not inside the toolbox.

### 2.4 Checked against what exists and the Memory row

None of the above repeats a HAVE.md item: `health.list` (HAVE.md:12) becomes a doctor registrant, not a copy; `window.read details` already reads geometry, so A1 only adds moving and screens; `test.read_tray` (HAVE.md:42) stays, A2 adds the change and a normal-mode read; `perf.latency`, `perf.response`, `program.ping`, `threads.list`, `events.tail` and the watchdog are extended, not repeated. From the Memory plan, process numbers, per-window lines, `perf.memory`, mark and compare, release now and the leak-check script are not re-proposed; O2 only gives mark and compare a shared home (question 2) and U9 (QML object counts) belongs inside the Memory row's Tier 2.

## 3. Safety guards that would have prevented tonight's data-folder incident

1. G1 test-home fence in the folder owner: the copied `C:\Users\Stacie\Gremlin Platforms\...` folder settings (VERIFY.md section 0) would have fallen back to each copy's home; the real Live Log would not have been cleared, the real `system.log`, `library.json` and (likely) `plugins-state.json` not written.
2. G1's refusal of the real profile folder: a copy started without `USERPROFILE` set cannot touch real data.
3. G2 `tools/test_copy.py`: the safe copy (M3-DATA's path rewrite) lives once, not in three tools.
4. The doctor's folder check (item 7): in normal use it reports folder settings that point outside the data folder, and an agent runs it first.
5. Later, the Data row (rank 27) answers "which process wrote this file" (who switched Screen Saver Mode off is still unverified, VERIFY.md section 0).

## 4. Recommended bundle

Two batches. Batch A rides with the Memory row (the user's agent cap is 10; the Memory plan uses 7, OPTIONS.md:154-164). Batch B is the next batch.

**Batch A (with the Memory row): items 1, 2, 3, 4, 5 and the O2 snapshot owner.** Why here: the Memory work itself needs the test-home fence, `window.move`, `tray.set` and the start module (its tool is the one that wrote into the real data), and the Memory plan's mark and compare (E4) is the first user of O2, so building O2 now avoids writing mark and compare twice.

| Agent | Files | Job | Effort (timings.md kind) |
|---|---|---|---|
| TB-SAFE | `N/core/src/data_folder.rs`, last-profile reader, `N/app/src/main.rs` option, `shell/program/paths.rs`, `test_mode` call | G1 and G2 program side | 3-8 min (agent feature) |
| TB-WIN | new window and tray call files under `N/app/src/shell/`, window owner in `N/ui/src/` (not `tray_host.rs` or `window_trace*`, which MEM-HOOKS holds) | A1 and A2 | 3-8 min (agent feature) |
| TB-PY | `tools/test_copy.py`, both harnesses, `tools/gremlin_mcp/*`, `N/ctl/src/cli.rs`, `help.rs` | G2 Python side and S1 | 3-8 min (agent feature) |
| MEM-API (existing agent, widened) | `diag_calls/perf_memory.rs` plus new `N/core/src/diag_facts.rs` | E4 written as the O2 owner | 10-16 min (Opus new shared owner) instead of 3-8 |
| MEM-DOCS (existing agent, widened) | pages 01, 13, 14, `control-api-reference.md` | the toolbox's spec lines too (one owner per file) | 3-8 min (agent docs) |

Contract first: `test.paths` answer shape {folder name: path}, `window.move {window, x, y | screen}`, `tray.set {state: in|out}`, `screens.list` rows {name, x, y, width, height, scale, refresh, primary, windows}, `diag_facts::register(section, privacy, in_bundle, reader)`, `diag.snapshot {name}`, `diag.compare {a, b}`; `memory_parts.py` imports `tools/test_copy.py` (MEM-DOCS waits for TB-PY's function names).

Effort: the agents run at the same time as the Memory agents, so the wall time is still bounded by the Opus agents, 10-16 min; the extra branches add to the merge (about 4 min covers 5-8 branches) and may add one compile fix (5-20 min). Memory alone is about 40-70 min (OPTIONS.md:166); with Batch A, about 45-90 min end to end (sum of timings.md steps: agents 10-16 + merge 4 + compile check 4 + 0-2 compile fixes 0-40 + end build and checks about 20 + install 2-5; the upper end assumes two fixes).

**Batch B (next): items 6 to 16** (doctor, facts sections, previous run, log search, API row, fire drills, Path row and explain, dump and thread names, threads v2 and perf.cpu, flaky-test tools). Ten agents: DOCTOR (Opus), PATH (Opus), STACKS+DRILLS, DUMP, THREADS, PREVRUN, LOGSEARCH+APIROW, ENV, FLAKE (Python), DOCS. Shared file `diag_calls/register.rs` is owned by one agent (the lead routes additions), as in OPTIONS.md:100. Effort: agents 10-16 min (bounded by the two Opus agents) + merge 4 + compile check 4 + compile fixes 5-20 (likely one or two with ten branches) + end build and checks about 20 + install 2-5 = about 50-90 min. A split table must be shown before any spawn.

Later batches take ranks 17-35 in order, each batch's agent count from its own split table.

## 5. Open questions for the user

1. **Which toolbox items go into the Memory row's batch?**
   - a) Batch A as above: the test-home fence and `--test-home`, `window.move` and `screens.list`, `tray.set`, the client self-check, and the shared snapshot owner (recommended: the Memory work needs them, and it adds little wall time; about 45-90 min instead of 40-70).
   - b) Only the test-home fence and `--test-home` with the Memory batch; the rest in Batch B.
   - c) Nothing with the Memory batch; the toolbox is its own batch afterwards.

2. **Should the Memory plan's mark and compare be built as the shared snapshot owner?**
   - a) Yes: `diag.snapshot` and `diag.compare` in one owner, with memory as the first section; settings, environment and screens add sections later (recommended: one compare for every area, and `bundle_report.py` reads the same format).
   - b) No: keep mark and compare inside `perf.memory` as planned, and build a shared owner later (some rework then).

3. **Should the doctor be one registry that every subsystem adds checks to, with a guard test?**
   - a) Yes: `health.list`'s five checks become its first checks; each map subsystem registers checks or writes why it has none (recommended: design for change; new areas join without a new tool).
   - b) A fixed list of checks in one file.

4. **May the capped always-on journals exist (how the last run ended; later device arrivals and environment at start)?**
   These break "off means off" by a few kilobytes on disk, with no running cost.
   - a) Yes, capped (for example 200 KB each), never in History, only in Save Diagnostics (recommended: a crash or a vanished stick is answerable after the fact).
   - b) Only the previous-run marker now; decide the journals later.
   - c) No always-on records.

5. **How should an on-demand dump be handled?**
   - a) `program.dump` writes only on request with `confirm`, into the diagnostics folder, never added to Save Diagnostics unless its own unticked part is ticked, with a sentence saying it can hold file names and profile data (recommended: useful, and private by default).
   - b) Not now; `program.stacks` only.

6. **Should `threads.list` version 2 keep its counters always, or only while a Stability tick is on?**
   - a) Always, a few atomic counters per timer run (recommended: the answer is there when a feature has already stopped).
   - b) Only while a new Stability row is ticked (strict off means off; history before the tick is lost).

7. **Leave the always-on output ring in Save Diagnostics out for now?**
   - a) Yes, out; revisit with `perf.latency` before and after (recommended: it changes the Run's cost).
   - b) Add it now.

8. **Leave the watchdog option off by default?**
   - a) Yes; the doctor says when it is off, and `program.stacks` plus the previous-run record cover most freezes (recommended: no change to a spec'd default).
   - b) Turn a minimal form (one line, no stacks) on by default.

9. **Should `window.move` and `tray.set` work outside test mode?**
   - a) Yes, with `confirm: true`, only on the program's own windows (recommended: rescues a window left off-screen on any PC).
   - b) Test mode only.
