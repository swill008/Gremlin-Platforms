# Spec text for the Future rows (approved by the user, 2026-12-22 ("Approved"; all settings a))

Written from the list of record (`2026-12-22-choices.md`, THE LIST): the 35 program rows with Status "Future (picked)", including the five that moved from "Future (to decide)" at 14:30 ("Let's add them"), plus the 7 repo scripts and WinDbg. WinDbg is already installed and needs nothing. Details come from the studies (`2026-12-22-diagnostics-tools/IDEAS.md` and `CHECK.md`, `2026-12-22-qml-tooling/QML-TOOLSET.md` and `QML-CHECK.md`) and the code on mem/tools. Nothing goes on the spec pages until the user approves this text; then each statement is copied to its page with the tag `[new 2026-12-22, user: <answer>, D-FUTURE-TOOLS]` and its test names. A number in square brackets, such as [30], is a limit the user can change (setting 23); "(setting N)" marks text that follows the recommended answer to setting N. Corrected 2026-12-22 after an independent four-lens check (numbers, the list, the code, safety).

Words: API = the program's control API (the named-pipe remote control used by gremlin-ctl and the Model Context Protocol (MCP) server); QML = Qt's screen language (Qt Modeling Language); OSC = Open Sound Control; JSON = JavaScript Object Notation (the text format of answers and files); "off means off" = an unticked Trace row reads, keeps and times nothing (01 S214); test mode = a copy started with `--test-api` or `--test-home`. On-screen words: the glossary (`claude/glossary.md`) gets its rows with the spec: rows 31 and 32 (the Trace tab's rows and points) and 350 (Response Times' parts) are extended, and new rows are added for each new row, tick, point, menu item and dialog part named below (settings 45 and 46 settle two names first).

## Where each row shows up

Answer to "are all these going on the Trace tab?": no. 9 of the 42 rows add something to the Trace tab (7 new rows and 2 new ticks on Response Times); 1 more adds figures to the Memory row's existing lines; most of the rest are control API calls (used by gremlin-ctl, Claude's Gremlin tools and scripts), a few work in the background, and 7 are repo scripts that never ship. Each place I had to decide names its setting.

| Row | Where you see or use it | Visible change? (needs a picture) |
|---|---|---|
| Input Tester coverage | Input Tester start flags; lines in tester.log (setting 15) | no (yes if setting 36 is a) |
| Doctor | Control API `doctor.run`; the top of README.txt, the first file of every Save Diagnostics zip (setting 31) | no |
| Doctor, more checks | More lines in the doctor's list (same places) | no |
| Previous-run record and crash list | Always-on background record (a marker file); control API `crash.list`, `state`; system.log; Save Diagnostics zip | no (yes only if setting 5 is b) |
| Device history | Always-on background record (capped files, setting 44); control API `devices.history`, `env.changes`; Save Diagnostics zip with the logs (setting 24) | no |
| Window move and screens | Control API `window.move`, `window.state`, `screens.list` | no |
| Open any page or editor | Control API `window.open` with page and editor ids | no |
| API row | Trace tab: new row **API** | yes |
| Fire drills | Test mode only (control API `test.*` calls) | no |
| Thread details | Always-on counters; control API `threads.list`, `perf.cpu` | no |
| Call counts and open timers | Trace tab: new tick **Calls per window open** on the Response Times row (setting 2) | yes |
| Redraws row | Trace tab: new row **Redraws**; control API `perf.frames` | yes |
| Binding path row | Trace tab: new row **Path**; control API `binding.explain` | yes |
| User-action row | Trace tab: new row **User actions** | yes |
| System row | Trace tab: new row **System**; test-mode drills | yes |
| Record and replay | Control API `session.record`, `session.replay`; exact replay in test mode (no menu item: setting 25) | no |
| Plugins row | Trace tab: new row **Plugin activity** (setting 46) | yes |
| Binding counters | Control API `bindings.stats` | no |
| Profile and History compare | Control API `profile.diff`, `history.diff` | no |
| Start-up timing | Trace tab: new tick **Startup** on the Response Times row (as CHECK.md advised; setting 45), with **Keep tracing on after a restart** (S186) to catch the start (setting 1); `perf.response` | yes |
| OSC checks | Control API `osc.diagnose`; a doctor line | no |
| Test automation gaps | Two-handle sliders already work (13 S44); `test.answer_dialog` and Add Script's file dialog, only if the fault reproduces (test mode) | no |
| Trim RAM after a window closes | Start flag `--trim-after-close` | no |
| Tray call | Control API `tray.set`, `tray.state` | no |
| Thread stacks now | Control API `program.stacks` | no |
| Log search | Control API `log.since` (a search mode, setting 29) | no |
| Dump on request and thread names | Control API `program.dump`; thread names in Windows are already given today (nothing to build) | no (yes only if setting 8 is b) |
| QML debug server without restart | Start flag `--qml-debug-ready`; control API `qml.debug.start {now}` | no |
| Qt graphics statistics | Trace tab: added to the Memory row's existing Windows lines (no new tick); `perf.memory` | no |
| Windows error extract | Control API `env.events`; Save Diagnostics dialog: new part **Windows errors** (setting 7) | yes |
| QML debug server menu item | Debug menu: **QML Debug Server** (setting 26); a main-window line while on (Build now setting 9) | yes |
| Diagnostics zip contents and privacy warning | Save Diagnostics dialog: what is inside and a privacy check; README.txt's contents list gains sizes | yes |
| Lock owners in a freeze (later batch) | Test builds only: freeze reports and `program.stacks` | no |
| Which part wrote which file | Background change (one shared save for every data file, setting 30); Trace tab: new row **Files** | yes |
| QML compiled at build time (later batch) | Build change (no new control) | no |
| MCP self-check | Repo script (`tools/gremlin_mcp/`) | no |
| Flaky-test and load tools | Repo script | no |
| Open-every-window check | Repo script | no |
| Support report reader | Repo script | no |
| Dump reader | Repo script (`tools/resolve_freeze.py`) | no |
| Soak runner | Repo script | no |
| UI scale sweep | Repo script | no |

## Page 01, app shell (Trace tab, start flags, threads, doctor, Save Diagnostics, Debug menu, the build)

- **S225** **New Trace rows.** The Trace tab gains seven rows after the Memory and Qt categories rows (S214, S219): **API** (13 S138), **Redraws** (S226), **Path** (06 S196), **User actions** (S227), **System** (S228), **Plugin activity** (15 S55; setting 46) and **Files** (S242). The Response Times row (S205) gains two ticks, **Calls per window open** (S229) and **Startup** (S230; setting 45). All are unticked by default and saved like the other ticks. Tracing is off when the program starts unless **Keep tracing on after a restart** is ticked (S147, S186). Unticked means off: nothing is hooked, read, kept or timed, at most one check per event. The two new ticks do not switch on Response Times' freeze detection and stack sampling; they measure only their own steps (setting 38). The always-on records that are not Trace rows (S233, S235, 02 S154) are outside this rule and say so in their own statements. The Points filter (S149) gains API, FRAMES, PATH, USER, SYSTEM, PLUGIN and FILE, and `trace.set` and `trace.on` (13 S87, S10) name the new rows and ticks. (Picture first.)
- **S226** **Redraws row.** While **Redraws** is ticked, the program counts, per window and per page, the frames drawn, the longest frame, and the pages built and torn down. It writes one FRAMES line per window for each second in which that window drew (none while idle), and a warning line when a window draws more than [30] frames a second for [5] s with no input (a layout or binding loop). Qt's frame signals are connected only while ticked. `perf.frames` (13 S146) answers the same counts.
- **S227** **User actions row.** While **User actions** is ticked, each button, menu item, tick, tab and keyboard shortcut the user uses writes one USER line: the window, the control's id and its shown text. Each kind has its own hook: buttons, menu items and ticks come from the one action list (13 S118-S127), so a new action is covered with no new code; menu commands and keyboard shortcuts come from the one command list's run; tabs and value controls (text fields, drop-down lists, number boxes, sliders, tab bars), which stay outside the action list (13 S127), need a hook in their shared QML controls. Unverified until traced (the first step): whether a user's click passes one shared point the program can hook (the action list is handed over from QML). Typed text and values are never written; a value box writes only "changed" (setting 3). The lines are trace lines only: never History (08), and not a Save Diagnostics part of their own. In the same build, `perf.latency` is measured before and after (setting 13).
- **S228** **System row.** While **System** is ticked, the program writes a SYSTEM line when the PC goes to sleep or wakes, a display turns off or on, the session is locked or unlocked, a Remote Desktop session starts or ends, a screen is added or removed or changes size or scale, and the clock jumps. Each line names what changed (screen name, size and scale before → after). Unticked, the program listens to nothing more than it does today (Screen Saver Mode, window places). In test mode, `test.power_event` and `test.display` (13 S144) drive the same handlers.
- **S229** **Calls per window open.** While Response Times' **Calls per window open** is ticked, each window or page open writes one RESPONSE line: the time from the command to the first frame, split into the open steps, and the number of calls its QML made into the program, with the [10] most called by name, their counts and their time. Unverified: there is no shared entry point today for calls from QML (about 1,159 invokable functions in 75 files); the count is built only if a first check shows one hook can count them (setting 37); otherwise the line has the time split only. `perf.response` (13 S89) answers it as one of its parts.
- **S230** **Start-up times.** The program's start is already one timed step of Response Times (S205). With Response Times' **Startup** ticked, that step is split into its parts (about a dozen: process start, settings read, devices found, QML engine made, the main window's first frame, profile loaded, Run started). The start is caught the way S205 already gives: **Keep tracing on after a restart** (S186) turns tracing on once the logs are open, so the steps from then on are timed, and the time from the process start to that point is given as one figure. With the tick or Keep tracing on off, nothing is kept (setting 1). `perf.response` answers them as one of its parts.
- **S231** **Qt graphics statistics.** While the Memory row's **Windows** tick is on (S216), each window line also gives Qt's own graphics figures for that window (memory by allocator, blocks and buffers in use), or "none reported" when Qt gives none. `perf.memory {windows}` (13 S131) answers them. Built only if a first read on Direct3D 11 shows numbers (setting 16).
- **S232** **Trim RAM after a window closes (test switch).** With the start flag `--trim-after-close`, after the memory release that follows a tool window's close (S199), the program asks Windows to move its unused memory out of RAM (a working-set trim, the same call the tray uses). This lowers memory in RAM, not private memory. Off by default; when on, a window opened right after may take a moment longer (the list's note; not measured).
- **S233** **Previous-run record.** At every start the program writes a small marker file in its logs folder and removes it at a clean exit, at the same point as the lock file, before an installer or a restarted copy starts (so a requested restart is not taken for a crash). If the next start finds it, the last run did not end cleanly (a crash, a forced close, power loss, a Windows restart). The program then writes one Warning line in system.log with the last run's start time and the newest crash dump (`crash-*.dmp` in the logs folder) and `crash.log` line after it, and keeps that answer for `state` (`previous_exit`), `crash.list` (13 S140), the doctor (S236) and Save Diagnostics. There is no notice on screen (setting 5). This is always on (one tiny file; not a Trace row) and never History.
- **S234** **Crash dump contents.** Threads already have their names in Windows today (the registry names every thread it starts, `core/src/threads.rs`), so crash dumps, the stack read (13 S154) and debuggers name them; nothing is added for names. Crash dumps also carry the list of open handles and of memory regions, but no more memory contents than today (setting 9).
- **S235** **Thread counters.** The thread registry keeps each thread's processor time (each thread's Windows id is noted when it starts, since the registry keeps only Rust's own id today) and each timer's runs and overruns. The input thread keeps the depth of its one queue (calls and events together) and its highest depth since start. The last [20] threads that ended are kept with their reason (ended or panicked) and time. This is always on, as the list's row says: a few counters per timer run, no file, no thread (setting 4). `threads.list` and `perf.cpu` (13 S145) read them. In the same build, `perf.latency` is measured before and after (setting 13).
- **S236** **Doctor.** The program has one checklist, the doctor. Each part of the program registers its own read-only checks at start. Each check answers ok, warning or problem, with a detail line, a fix line and where it was read. A guard test fails when a program-map page has no registered check and no written "none, because". The first checks are:
  - the data folders are inside the data folder and can be written;
  - the program files and resources are of one version;
  - the drivers, read through their output modules and `drivers.status` (never vJoy directly);
  - **Log When Not Responding** is off;
  - plugin and script load errors;
  - the previous run did not end cleanly (S233);
  - errors in the logs since start that are not on the short allowed list (each allowed line names its to-do; setting 19);
  - other running copies of the program and their data folders;
  - the QML debug server is on (S220);
  - the open profile's Health findings, as one "profile" part (the Health window is unchanged).

  The doctor runs only when asked (`doctor.run`, 13 S139, or a Save Diagnostics zip). Save Diagnostics puts the same list at the top of README.txt, the zip's first file (setting 31). Lines that hold profile, settings or network details (the Health findings, the settings not at their defaults, the OSC line's addresses and senders) are written in full only when the matching part is ticked (the open profile; the settings); otherwise they give counts only ("profile: 2 problems, not included"), so the zip still holds only the ticked parts (S212).
- **S237** **Doctor, more checks.** Four more groups register in the doctor, each read through its owner. Profile: only the checks Health does not have, modes no binding can reach and actions with no target (bindings to vJoy outputs or devices that are not there are already Health's `notFound` and `notPlugged`, and reach the doctor through its "profile" part). Settings: a setting the program could not write back, values out of range, and the list of settings not at their defaults. Drivers: service state, device problem code, and a restart Windows is waiting for. Access: whether the data and log folders can be written, and whether the program runs as administrator.
- **S238** **Environment at each start.** The facts owner (13 S132) gets an **environment** section: Windows version and update number, administrator or not, local or Remote Desktop session, graphics cards and their driver versions, the screens (13 S142), the power plan and Efficiency mode, and Qt's drawing method. At each start the program writes this section to a capped file holding the last [20] starts, within the cap it shares with the device history (02 S154; setting 44), so `env.changes` (13 S141) can say what changed between starts. In every file that leaves the PC, the computer name is replaced by `<computer name>`, as the user name is (S132; setting 6).
- **S239** **Windows error extract.** On request (`env.events`, 13 S158, or Save Diagnostics), the program reads a short, fixed list of Windows Event Log entries from the last [7] days: this program's crashes, "display driver stopped responding", HID and game devices added, removed or failing, start failures of the vJoy, HidHide and ViGEmBus services, Windows Update installs, blue screens, and the names and dates of crash dump files (names only). Each entry is cut to its time, source, number and a short text, with the user name, computer name, paths and device instance serials replaced (serials by `<serial>`; setting 41); at most [200] entries. Save Diagnostics has it as its own part, **Windows errors**, unticked by default (setting 7). (Picture first.)
- **S240** **Save Diagnostics: what is inside, and a privacy check.** Before saving, the Save Diagnostics dialog (S212) lists the files the zip will hold, with their sizes. The zip's README.txt already lists the included files under "Contents:"; that list gains the sizes, so there is no second file list. The dialog also runs a privacy check over the files for lines that still hold the Windows user name, the computer name, an email address, a network address, text that looks like a serial number, or a full path outside `<user folder>`, `<data folder>` and `<Device Library folder>` other than the program's install folder, the Windows folder and Program Files (setting 33). The dialog shows the count of each kind and the first few lines; the person can untick that part or save anyway. The check only warns and changes nothing (setting 18). `support.bundle` (13 S93) gives the check's counts per kind, with file and line number, in its answer, never the matched text (setting 34). (Picture first.)
- **S241** **QML Debug Server in the Debug menu.** The Debug menu has **QML Debug Server**, a checkable item from the one command list (S65). Ticking it restarts the program with the server on, with the default services (all, Build now setting 6) and connection (S220), asking the same unsaved-work question as a restart; unticking it restarts without the server (setting 26). While the server is on, the main window shows one line, "QML debug server on" (Build now setting 9: its own picture). (Picture first.)
- **S242** **Which part wrote which file.** Every program data file (settings, profiles, module files, History, the Library, the program's plugin state, recovery copies) is saved through one shared safe save, kept in one owner: core's `module_file_io::write_bytes`, which today already writes a temporary file and then replaces the old one for about 15 files. The settings writer moves to it; History's append-only files get a guarded append inside the same owner; the Device Helper (its own process) and plugin crates are on the guard's written allowed list, each with its reason (setting 30). A guard test fails on a data-file write outside the owner and its allowed list. While the Trace tab's **Files** row is ticked, each save writes one FILE line: the file, the part that saved it, the process id, test mode or not, the size and the result. Writes only (setting 20). Unticked, the save does one check.

### Later batch in this set (1-2 h each: the list's figure, not from claude/timings.md; built after the rest)

- **S243** **Lock owners in a freeze (test builds only).** In test builds (a build switch that release builds leave out; setting 21), the program's own lock remembers which thread holds it and where that thread took it. A freeze report (S113) and `program.stacks` (13 S154) then name, for each waiting thread, the lock, where it waits, and the thread holding the lock and where it took it. A thread taking a lock it already holds is reported at once, with both places. Release builds carry none of it.
- **S244** **QML compiled at build time.** The build compiles every QML file ahead of time with Qt's QML compiler, so a QML error stops the build. The program ships the compiled QML and no longer grows a QML cache in the user's folder (unverified with the cxx-qt build). First-start time is measured before and after. First check, on a test copy, that live preview (the QML debug server's preview service, S220) still works and that no cache folder is made (setting 22).

## Page 02, devices and the Input Tester

- **S154** **Device history.** The program keeps a capped file of device arrivals and removals: the time, the device's name (by the one naming rule, S151), its ids and kind, and whether it was there at start. This file and the start environments (01 S238) hold at most about [200 KB] together; the oldest lines go first (setting 44). It is always on, never History, goes into Save Diagnostics with the logs (setting 24), and is read by `devices.history` (13 S141).
- **S155** **Input Tester coverage.** The Input Tester takes the program's start flags for the QML debug server (`--qml-debug`, 01 S220), the QML object census (`--qml-census`, 01 S218) and test copies (`--test-home`, 13 S136). With `--memory-lines`, it writes the process and window memory lines (01 S215, S216) to tester.log at each window open and close. Without a flag, nothing changes (setting 15). What this needs, since the tester shares none of it today: the flag reader, the QML debug start, and the census and window-walk code move to a crate both programs share (not a copy); the tester's own argument reader (which ignores everything but `--gremlin-dir`) reads them; the program passes them on when it starts the tester (today it passes only `--gremlin-dir`); `--test-home` gives the tester the test copy's user folder only (the tester has no test mode or fake drivers); and without `--gremlin-dir`, where tester.log is not a file, `--memory-lines` writes nothing and says so on start. While its QML debug server is on, the tester writes the warning line to tester.log and says it in its window (setting 36).

## Page 06, runtime

- **S196** **Path row: why a binding did or did not run.** While the Trace tab's **Path** row is ticked, the wiring builds one reason record for each event of a control ticked on the Trace tab. The record holds:
  - the raw value;
  - the claim result (no claim step for Xbox outputs, which have no claims);
  - the mode;
  - each binding considered, and why it ran or not (another mode, a condition that is false, paused, out of range);
  - the actions that ran, the outputs written, and the time between steps.

  It is written as PATH lines (axes at the axis rate limit, 01 S148). Unticked, the wiring does one check and builds nothing. The same record answers `binding.explain` (13 S147). In the same build, the input latency (`perf.latency`, 13 S90) is measured before and after (setting 13).
- **S197** **Binding counters.** After `bindings.stats {start}` (13 S149), the wiring counts how often each binding ran and when it last ran, and, per device, the events heard and dropped. Counting ends at `stop`, when the profile stops, or after [1 h]. Nothing is counted before start (at most one check per binding run). The answer lists the bindings that never ran since start. In the same build, `perf.latency` is measured before and after (setting 13).

## Page 09, OSC

- **S194** **OSC checks.** On request (`osc.diagnose`, 13 S151, and a doctor check, 01 S236), OSC reads why a game may not hear it, changing nothing:
  - whether OSC is on, and its port;
  - whether the listener opened the port and, if not, which program holds it;
  - the PC's network addresses, and the one the listener uses;
  - whether Windows Firewall has a rule for the program;
  - the allowed senders, against the senders seen;
  - per sender, the last time a message came and the counts of good, bad and blocked messages;
  - the send targets.

  In test mode, `send_test: true` sends one test message to a target on this PC (13 S56) and says whether a reply came within [2] s; outside test mode it is refused, as `osc.send` is (13 S79; setting 43).

## Page 13, control API

- **S138** **API row.** While the Trace tab's **API** row is ticked (01 S225), each control call writes one API line: the caller (gremlin-ctl, the MCP server, or a plugin by name), the call, its argument names, values only for calls on a declared safe list (setting 10), the time it took, and the result (ok or the error code only, never the answer's body). The system log's API line (S8) stays the record of every call, with its arguments; this row adds the caller and the time (setting 32 asks whether S8's line gets the same safe list). Unticked, one check per call. The lines use the session file's format (S148), so a recording can read them.
- **S139** **`doctor.run {area?}`** (R) answers the doctor's list (01 S236): {checks: [{area, check, result: ok|warning|problem, detail, fix, source}], counts}.
- **S140** **`crash.list {limit?}`** (R) answers, newest first, the crash dumps (`crash-*.dmp` in the logs folder, name, time, size), the lines of `crash.log`, the panic lines in system.log, and the on-request dumps in the diagnostics folder (S156). `state` gains `previous_exit` {clean, last_start, dump?, crash_line?} (01 S233), read from the same places.
- **S141** **`devices.history {since?, device?, limit?}`** (R) answers the device history (02 S154). **`env.changes {a?, b?}`** (R) compares two kept start environments (01 S238), by default the last two, field by field, with the facts owner's compare rule (S132).
- **S142** **`window.move {window, x, y | screen}`** and **`window.state {window, state: normal|minimized|maximized|hidden}`** (W; C outside test mode, setting 12) place only the program's own windows. `window.move` keeps the window inside a screen's area, and `hidden` is refused for the main window, with a sentence that says why (setting 40). **`screens.list`** (R) answers each screen as {name, x, y, width, height, scale, refresh, primary, windows}; it is also the facts owner's `screens` section.
- **S143** **Every page and editor has an open id.** Each page (Keyboard, Output View, Logical Device, OSC, a device's Device Bindings) and each editor (a binding's action editor, Sensitivity) declares an open id, with the arguments it needs (device, binding), in a list of open ids beside the one command list; the menu, shortcuts and command palette never read it (setting 28). The Device Mapping Editor and Calibration keep their existing window ids (`tools.deviceMappingEditor`, `tools.calibration`). `window.open {id, args?}` takes both kinds and answers when the page shows. This changes the ui crate's `Commands` and `open_call`, Main.qml's handed-over list, and `commands` (S17) and `window.open`'s `not_found` (S29). A guard test fails on a page or editor with no open id.
- **S144** **Fire drills** (test mode only: not registered outside test mode, so `unknown_call`, S32):
  - `test.stall {thread: window|input|api, ms}` stalls a thread for at most [30] s;
  - `test.panic` makes a panic in a short-lived test thread;
  - `test.log_flood {lines, seconds}` writes at most [100,000] lines.

  These prove that **Log When Not Responding**, `program.ping`, `program.stacks`, the thread counters and the doctor work on the real program. `test.power_event {sleep|wake}` and `test.display {...}` drive the System row's handlers (01 S228).
- **S145** **`threads.list` version 2 and `perf.cpu`.** `threads.list` (S91) adds each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth, and the threads that ended, with reason and time (01 S235). Two S91 sentences change: "a thread that ended is not listed" goes, and the "not in the first version" sentence keeps only "a beat for any other thread" as a stated limit (the queue depth is now given, and thread stacks are `program.stacks`, S154). **`perf.cpu {seconds}`** (R, at most [60] s) answers the busiest threads over that time by processor share, including the program's, Qt's and the drivers' threads. It is a waiting call (S59), so other calls are answered while it measures (setting 39).
- **S146** **`perf.frames {window?, after?}`** (R) answers the Redraws counts (01 S226) and `measuring: true|false`.
- **S147** **`binding.explain {device, control, value?}`** (R) answers, without running anything, whether that input would run each binding now and what stops it. It uses the same reason record as the Path row (06 S196).
- **S148** **Record and replay.** **`session.record {start | stop}`** (W) records, from start to stop or for at most [30] min, the input events, control calls and window actions, with their times, into one JSON-lines file in the diagnostics folder. Outside test mode, keyboard events are not recorded (setting 42). The file's first line says that it holds what was pressed. The file is never added to Save Diagnostics, and at most [5] recordings are kept (the oldest go first). **`session.replay {path, expect?}`** (W) replays it. In test mode the replay is exact (through `test.send_input` on the test clock, with the recorded control calls and window actions) and, when given an expectation file, answers the first difference in the outputs. Outside test mode it needs `confirm: true` and a Run going (`not_ready` otherwise), replays the input events only, through `input.simulate` (S78), and releases every held output at the end, at a stop and on any error, as `perf.latency` does (S90); recorded control calls and window actions replay in test mode only (setting 11). Nothing is recorded unless recording was started. In the same build, `perf.latency` is measured before and after (setting 13).
- **S149** **`bindings.stats {start | stop | read}`** (R; W for start and stop) starts, stops and reads the binding counters (06 S197).
- **S150** **`profile.diff {a, b}`** (R) answers what differs between two profile files (or the open profile and a file): bindings, actions, modes and settings, field by field. **`history.diff {a, b}`** (R) does the same for two points in History, read through History's owner (08). Both only read.
- **S151** **`osc.diagnose {send_test?, target?}`** (R; W and T with `send_test`) answers the OSC checks (09 S194).
- **S152** (not used: two-handle sliders already work through `window.set`, S44, with the test `window_set_takes_both_ends_of_a_range_slider`; the number is kept so the rest do not move.)
- **S153** **`tray.set {state: in|out}`** (W; C outside test mode, setting 12) hides the main window to the tray or shows it again, the same way the tray icon's menu does; `in` is refused when no tray icon is shown, with a sentence that says why (setting 40). **`tray.state`** (R) answers {shown, trayed, tooltip} outside test mode too; test mode keeps `test.read_tray` (S46).
- **S154** **`program.stacks`** (R) answers a stack sample of every thread now, with thread names, the wait chain and the exe's build id. It works while the window thread is frozen and with **Log When Not Responding** off. Frames are named from the program's symbol files when they are beside the exe; otherwise the answer says how to name them (`tools/resolve_freeze.py`). A second call while one is running is refused at once.
- **S155** **Log search.** `log.since` (S10, S65) becomes the one log search; there is no new call. With `after` (today's marker mode) nothing changes: lines oldest first from the marker, with `next`, today's caps (2,000 lines, 4 MB read). Without `after`, it searches: `which: "all"` (the system, user, event, Live Log, trace and crash logs and their backups), `pattern` (a regular expression; `contains` stays plain text), `since` (a time) and `context` (lines around each find); answers come newest first, with no `next`, capped at [500] lines and [4 MB] read per file (setting 29).
- **S156** **`program.dump {confirm}`** (W, C) writes a memory dump of the running program into the diagnostics folder and answers its path and size. The answer says that a dump can hold file names and profile data. The dump is never added to Save Diagnostics; the person sends it only by choice (setting 8).
- **S157** **QML debug server in a running copy.** If the copy was started with `--qml-debug-ready` (off by default; setting 14), `qml.debug.start {now: true, services?}` (still W, C: it needs `confirm: true`) starts the QML debug server in that running copy without a restart. It listens on 127.0.0.1 only and is shown as in 01 S220. Without the flag, `now` is refused. In a test copy, `now` is allowed; the restart form stays refused in test mode (setting 35). Unverified, checked first on a test copy: whether the start needs a Qt internal header (today's restart start uses only Qt's public `QQmlDebuggingEnabler`; the list's note says an internal header), and which services cannot see objects made before the start. The answer names those services from that check, and if an internal header is needed, a guard test names it for Qt upgrades.
- **S158** **`env.events {since?, limit?}`** (R) answers the Windows error extract (01 S239).

## Page 15, plugins

- **S55** **Plugin activity row.** While the Trace tab's **Plugin activity** row is ticked (01 S225; setting 46), each of these writes one PLUGIN line, named by its plugin or script: an event given to a plugin or script, a control call a plugin makes, the time it took, an error or exception (with the script's name and line), and events dropped. Unticked, one check per event. In the same build, `perf.latency` is measured before and after (setting 13).

## Existing statements these change

Each is changed with the user's answer, never silently:

- 01 S146 (row list) and S149 (Points filter): the new rows and points.
- 01 S147: "always off when the program starts" is out of date against S186 today; it becomes "off when the program starts unless Keep tracing on after a restart is ticked (S186)".
- 01 S205: two more Response Times ticks; the program's start step is split into parts (S230). With setting 1 a), S205's "off means off" needs no exception.
- 01 S65: the Debug menu lists **QML Debug Server** beside the Live Log Reader and Tracing (S241).
- 01 S220 and 13 S134: the server can also start without a restart in a copy started with `--qml-debug-ready` (13 S157), and from the Debug menu (S241); 13 S134's `qml.debug.start` gains `now`, allowed in a test copy (setting 35); the doctor gives the "server on" line (S236).
- 01 S132 and S212: the computer-name scrub (S238), and their sentence "your user name is replaced by `<user name>`" names the computer name too; README.txt starts with the doctor's list (setting 31) and its contents list gains sizes; the Windows errors part; the dialog's file list and privacy check; the doctor's lines give counts only for unticked parts (S236).
- 13 S93 (`support.bundle`): rule (1)'s "nothing else is removed" gains the computer name (S238), and the answer gains the privacy check's counts (S240).
- 01 S216 and 13 S131: the window lines gain Qt's graphics figures (S231).
- 01 S113: freeze reports name lock owners in test builds (S243).
- 01 S199: "rebuilt from Qt's compiled cache" changes to "rebuilt from the compiled QML" (S244).
- 01 S29, 03 S68 and 04 S13 (each file's own safe-save statement), and page 08 (History's append writer): all go through the one shared save (S242).
- 13 S8 (the system log's API line): only if setting 32 is a), the same safe list for argument values.
- 13 S10: `log.since` choices, the `state` fields (`previous_exit`), the `trace.on` row names, and the `window open <id>` line for open ids.
- 13 S17 and S29: `commands` and `window.open` take the open ids (S143).
- 13 S65: `log.since` gains the search mode (S155).
- 13 S87 (`trace.set` rows) and S89 (`perf.response` parts): the new rows and ticks.
- 13 S91: both sentences named in 13 S145.
- 13 S79: only if setting 43 is b), `osc.diagnose`'s test send outside test mode.
- Glossary rows 31, 32 and 350 are extended and new rows are added (see Words).

Not a new statement: `test.answer_dialog` not answering Add Script's file dialog (half of the "Test automation gaps" row) is unverified: the only evidence is the study's own "unverified guess about the timer's thread" (`2026-12-22-diagnostics-tools/PAIN.md`), and 13 S48 already says QML file dialogs are answered within 0.1 s (Add Script uses ScriptManager.qml's FilePicker). First reproduce it on a test copy; if it reproduces, it is a gap against 13 S48, fixed with a failing test first.

## Repo scripts (tools/, not in the program)

- **MCP self-check:** `tools/gremlin_mcp/` gains a `gremlin_call {name, args}` tool, a clearer single-call tool (`gremlin_api_batch` with a batch of one already reaches every call except a nested `api.batch`), the `qt.log`, `hello` and `help` tools, and `--selftest`, which prints the Python in use, its import path and whether the program answers. These go in a new module, not the 2,460-line `server.py`.
- **Flaky-test and load tools:** `tools/flake_hunt.py <test> <n>` runs one test n times, alone and under load, and prints the pass rate and the slowest run; `test/run_tests.py` gives its part count so limits scale; a load guard refuses a heavy job when free memory is low or test copies are running. (The pipe-wait fix, to-do 233, is a bug fix in the numbered queue, not part of this.)
- **Open-every-window check:** `tools/open_every_window.py` starts a test copy through `tools/test_copy.py` and opens and closes every window and page by its id (13 S143). It fails, before the long checks and the continuous integration (CI) mirror, on a window that does not show, a QML error, or a program that does not answer.
- **Support report reader:** `tools/bundle_report.py <zip>` prints a one-page summary of a Save Diagnostics zip (the doctor's list, the previous run, versions, environment, errors and memory), searches it, and compares two zips.
- **Dump reader:** `tools/resolve_freeze.py` also reads `.dmp` files (threads, stacks named from the symbol files, the wait chain), with no debugger.
- **Soak runner:** `tools/soak.py` runs a test copy for hours (opening and closing windows, a Run, inputs), reads `perf.memory`, `threads.list` and `qml.objects` each round, and reports growth. It follows the load-test announcement rule.
- **UI scale sweep:** `tools/ui_scale_sweep.py` opens every window at every UI scale on an off-screen test copy and reports cut-off text (to-do 210), using `window.read` details and screenshots.

## Tests (one per statement, each failing on today's code)

01:
- S225: at a fresh start every new row and tick is unticked, and with all of them unticked a fake source for each counts 0 reads and 0 hooks; ticking only **Startup** or **Calls per window open** starts no freeze sampling.
- S226: a window that redraws every frame for 6 s with no input writes the loop warning; an idle window writes no FRAMES line; unticked, no frame signal is connected.
- S227: a button pressed through its action writes one USER line with its action id; a shortcut writes one USER line with its command id; typing into a text box writes "changed" and not the text; no History entry is made.
- S228: with the row ticked, `test.power_event sleep` and `test.display` write SYSTEM lines naming the change; unticked, nothing.
- S229: a window open with the tick on writes one RESPONSE line with the open steps (and, if setting 37's check passes, the call count and the top 10); `perf.response` lists the part.
- S230: with **Startup** and Keep tracing on after a restart ticked, a start writes the start steps in order with their times and the one figure before the logs open; with either unticked, nothing is kept.
- S231: a fake graphics-statistics source reaches the window line; an empty one writes "none reported".
- S232: with the flag, a tool window's close makes one trim call (fake) after the release; without it, none.
- S233: a marker left at start gives `previous_exit.clean = false` with the newest dump from the logs folder; a clean exit removes the marker; a requested restart (fake) does not report an unclean exit.
- S234: a crash dump written by the test holds a handle stream and a memory-info stream.
- S235: a timer that overruns shows its overrun count; a thread that panics is listed as ended, with reason "panicked".
- S236: a page with no registered check and no "none, because" fails the guard; a data-folder setting outside the data folder gives a problem line; the zip's README.txt starts with the doctor's list; with the open profile unticked, the profile line gives counts only.
- S237: a mode no binding can reach gives a profile problem; a settings file that cannot be written gives a settings problem.
- S238: two starts with a changed graphics driver version make `env.changes` name that field; the file keeps only the last 20 starts; the computer name is replaced in the zip.
- S239: a fake Event Log with a display driver reset is answered with the user name replaced; a device entry's instance serial is replaced by `<serial>`; the part is unticked by default.
- S240: a part holding the user name is reported by the privacy check; a path in the program's install folder is not; README.txt's contents list gives every file with its size; `support.bundle`'s answer holds counts and places, not the matched text.
- S241: the command list has the checkable QML Debug Server item; ticking it restarts with `--qml-debug` and the default services (fake restart).
- S242: the guard fails on a data-file write outside the shared save and its allowed list; a save with the Files row ticked writes one FILE line naming the part; a History append goes through the owner's guarded append.
- S243 (test build): two threads deadlocked on two locks: the freeze report names both owners and places; a same-thread re-lock is reported at once; a release build has no owner field (compile check).
- S244: a QML file with an error stops the build (build test); after a start, the installed program has made no QML cache folder.

02:
- S154: a fake plug and unplug write two lines; past the shared cap, the oldest lines go; `devices.history` answers them.
- S155: the tester started with `--memory-lines` and `--gremlin-dir` writes MEMORY lines to tester.log at a window open; without the flag, none; the program passes the flags on when it starts the tester (fake start).

06:
- S196: a button in a mode with a false condition gives a PATH record "condition false" for that binding; an Xbox output has no claim step; unticked, no record is built (allocation counter 0).
- S197: after start, pressing one bound button 3 times gives 3 for that binding and lists the others as never ran; before start, nothing is counted.

09:
- S194: a port held by another socket gives "in use by <program>"; in test mode, a test send to a loopback echo answers the reply within 2 s; outside test mode, `send_test` is refused.

13:
- S138: a call with the row ticked writes one API line with the caller, name, time and result code; the value of a call not on the safe list is not written.
- S139: `doctor.run` answers the registered checks, each with ok, warning or problem.
- S140: `crash.list` lists a `crash-*.dmp` placed in the logs folder and a `crash.log` line; `state` carries `previous_exit`.
- S141: `devices.history` answers the history; `env.changes` answers the field that changed.
- S142: `window.move` to a named fake screen moves the window there; a position off every screen is kept on a screen; `hidden` on the main window is refused; outside test mode without `confirm`, it is refused; `screens.list` matches the fake screens.
- S143: the guard fails on a page with no open id; `window.open` with the Keyboard page's id shows that page; the menu does not list it.
- S144: `test.stall window 3000` makes `program.ping` report the window thread busy; in normal mode every drill answers `unknown_call` and `help` does not list it.
- S145: `threads.list` answers processor time per thread and the ended list; `perf.cpu {seconds: 1}` names a busy test thread first; another call is answered while `perf.cpu` waits.
- S146: `perf.frames` answers counts while ticked, and `measuring: false` unticked.
- S147: `binding.explain` on a binding in another mode answers "another mode" and changes no output.
- S148: a test session replayed in test mode gives the same outputs; a changed expectation answers the first difference; a replay outside test mode without `confirm` is refused; a replay stopped mid-way releases every held output.
- S149: `bindings.stats read` before start answers "not counting".
- S150: two profiles differing in one action answer that one field.
- S151: `osc.diagnose` answers the listener's port and whether it opened.
- S153: `tray.set in` (with `confirm`) and then `tray.state` answer trayed outside test mode; with no tray icon, `tray.set in` is refused.
- S154: `program.stacks` answers every registered thread's name while a test stall holds the window thread.
- S155: `log.since {which: "all", pattern}` finds a line in a rotated `.1` backup, newest first; `log.since {after}` answers as today, with `next`.
- S156: `program.dump` without `confirm` is refused; with it, a dump is written in the diagnostics folder and the zip does not include it.
- S157: `qml.debug.start {now: true}` without the flag is refused; with the flag and `confirm`, in a test copy, the server listens on 127.0.0.1 only.
- S158: `env.events` answers the fake events, capped.

15:
- S55: with the row ticked, a plugin's event and call write PLUGIN lines naming the plugin; unticked, none.

## Needs a picture first

Each picture is made on a real screenshot of the window, one window per picture, and approved before any spec or code.

1. **Trace tab** (01 S225): the seven new rows (**API**, **Redraws**, **Path**, **User actions**, **System**, **Plugin activity**, **Files**) unticked, where they sit under the Memory and Qt categories rows, the Response Times row with its two new ticks (**Calls per window open**, **Startup**; "0 of 9"), and the Points filter list with the new points. The row and tick names are settled first (settings 45 and 46) and go into the glossary.
2. **Save Diagnostics dialog** (01 S239, S240): the new **Windows errors** part (unticked) in the part list, the list of files with sizes, and the privacy check's result (counts per kind, the first few lines, untick or save anyway).
3. **Debug menu** (01 S241): the menu with the checkable **QML Debug Server** item in it.
4. **Main window** (01 S241, Build now setting 9): the line "QML debug server on" and where it sits.

Only if setting 5, 8, 24, 26 or 27 is not a): a main-window line after a run that did not end cleanly (5); a **Memory dump** part in the Save Diagnostics dialog (8); a device-history part (24); a **QML Debug Server** window with services, connection, **Start** and **Stop** (26); a **Crash dumps** part (27). If setting 36 is a): the Input Tester's window with its "QML debug server on" sign.

## Settings to decide

1. **Start-up times (01 S230)**

   The list says "none until ticked". Tracing starts off, but **Keep tracing on after a restart** (S186) already turns it on at each start once the logs are open, and S205 already says to use it to trace the program's start.

   - a) Time the start's steps only when **Startup** and Keep tracing on after a restart are both ticked; the time before the logs open is one figure from the process start (keeps "none until ticked" and S205's "off means off") (recommended).
   - b) Keep the start times only when the saved **Startup** tick is on, and write them when Tracing is turned on later (no Keep tracing on needed, but times are kept in memory with Tracing off, an exception to S205).
   - c) Keep the dozen start times in memory at every start (no file, no thread; goes against "none until ticked" and needs a named exception to S205's "off means off").
   - d) Keep them only when the program is started with `--trace-startup` (strictly none until asked, but a slow start must be repeated to measure it).

2. **Where Calls per window open goes (01 S229)**

   The call counts are a window-speed measure, like the three window-speed ticks already on Response Times.

   - a) A tick on the Response Times row, beside the window-speed ticks it belongs with (changes S205's list) (recommended).
   - b) Its own Trace row.

3. **User actions and values (01 S227)**

   Values can hold private text (names, paths, notes), and the trace can go into a Save Diagnostics zip.

   - a) Never write values or typed text; a value box writes only "changed" (recommended).
   - b) Also write the values of ticks and drop-down choices, but never typed text.

4. **Thread counters (01 S235)**

   Decided by your pick, no question: the list's row says "Always on: a few counters". The change to 13 S91 is listed under "Existing statements these change".

5. **Previous run on screen (01 S233)**

   The row only says the record exists; whether the person also sees it on screen is open.

   - a) No notice: system.log, `state`, the doctor and the zip say it (recommended).
   - b) Also a line in the main window after a run that did not end cleanly (picture first).

6. **Computer name in files that leave the PC (01 S238, S240)**

   The new environment section names the PC, and today only the user name and three folders are replaced (01 S132).

   - a) Replace it with `<computer name>` wherever the user name is replaced (adds to 01 S132's scrub) (recommended).
   - b) Keep it as is.

7. **Windows errors in the zip (01 S239)**

   The extract is scrubbed but can still name devices, drivers and programs on the PC.

   - a) Its own part, unticked by default (private details stay out unless chosen; picture first) (recommended).
   - b) Its own part, ticked by default (more evidence in every report).
   - c) Not in the zip; the call only.

8. **On-request dump and the zip (13 S156)**

   The study said "never in Save Diagnostics unless ticked", which would need a new part in the dialog. (Crash dumps are a different case: today they already go into the zip's logs part; setting 27.)

   - a) Never in the zip; the dump stays in the diagnostics folder and is sent only by choice (no dialog change) (recommended).
   - b) An unticked **Memory dump** part in the dialog (picture first).

9. **Crash dump contents (01 S234)**

   The study added these lists to the dump flags. Handle lists name open files, registry keys and pipes. Crash dumps sit in the logs folder, and today the logs part of Save Diagnostics (ticked by default) puts every file of that folder into the zip, crash dumps included (as text, at most 8 MB each); the name scrub is unlikely to reach names inside a dump, which are stored as UTF-16 (inferred from the code, not run on a real dump).

   - a) Add the lists of open handles and memory regions to crash dumps, only once crash dumps no longer go into the zip's logs part (setting 27 a or b) (recommended).
   - b) Add them only to on-request dumps (13 S156), which never go into the zip.
   - c) Leave crash dumps as they are today.

10. **API row argument values (13 S138)**

    Arguments can hold typed text and full paths. The system log's API line (S8) already writes every call's arguments, cut at 120 characters, and system.log goes into every zip; so this safe list protects only the new row unless setting 32 applies it to S8 too.

    - a) Write values only for calls on a declared safe list, and names for the rest (recommended).
    - b) Write argument names only.
    - c) Write all values (may hold the user's text).

11. **Replay outside test mode (13 S148)**

    A replay on a normal copy presses real vJoy and Xbox outputs, so it needs the same care as `input.simulate`; a recording also holds control calls (some with their recorded `confirm: true`) and window actions, which would run again with no preview.

    - a) Allowed with `confirm: true` and a Run going: input events only, through `input.simulate`, releasing every held output at the end, a stop or an error; control calls and window actions replay in test mode only (recommended).
    - b) Test mode only.

12. **Window move and tray outside test mode (13 S142, S153)**

    These change what is on the person's screen, so outside test mode they would need `confirm: true`.

    - a) Yes, with `confirm: true`, for the program's own windows only (this rescues a window left off-screen on any PC) (recommended).
    - b) Test mode only.

13. **Latency check for work on the input path (06 S196, S197; 01 S227, S235; 13 S148; 15 S55)**

    Your pick asks for the latency check in the same build for the Path row; the binding counters, the thread counters (always on, at every event), the recording hook and the plugin row also add work on the Run's input path. What counts as "moved" is open.

    - a) Measure `perf.latency` before and after in the same build for each of these; a row is not merged if, unticked (or, for the always-on counters, as built), the median moves by more than the normal run-to-run spread (recommended).
    - b) Measure and report only.

14. **QML debug server in a running copy (13 S157)**

    Decided by your pick, no question: Q-A1b is among the rows whose start flags stay off ("F-X1/F-G/Q-A1b start flags off"), so only a copy started with `--qml-debug-ready` can start it.

15. **Input Tester coverage (02 S155)**

    The Input Tester has no control pipe of its own, so "when asked" needs a way to ask. It shares none of the flag code today (its own argument reader, no ui or app crate), and the program starts it with `--gremlin-dir` only.

    - a) The same start flags, with lines in tester.log (no new channel): the flag reader, the QML debug start and the census and window-walk code move to a shared crate; the program passes the flags on when it starts the tester; `--test-home` means the test copy's user folder only (recommended).
    - b) The Input Tester gets its own control pipe with the read calls, behind the same Options switch (larger).
    - c) Only the QML debug server flag.

16. **Qt graphics statistics (01 S231)**

    Qt may give no figures on Direct3D 11 (Qt knowledge, unverified), so the line could always be empty.

    - a) Read once on Direct3D 11 first, and build only if Qt gives numbers (recommended).
    - b) Build anyway; the lines say "none reported".

17. **Main-window line while the QML debug server is on (01 S241)**

    Decided by Build now setting 9, no question: "a window line needs its own picture (later)". The line is shown, drawn in its own picture (picture 4).

18. **Privacy check (01 S240)**

    The check can find false matches, such as a device serial that is not private.

    - a) It warns only; the person unticks the part or saves anyway (recommended).
    - b) Saving waits until each finding is accepted.

19. **Doctor and known errors (01 S236)**

    Some errors are logged at every start today and would hide new ones unless they are listed.

    - a) A short allowed list, each line naming its to-do; any other error since start is a warning (recommended).
    - b) No list; every error since start is a warning.

20. **Files row scope (01 S242)**

    The row is about who wrote a file; reads would make many more lines.

    - a) Writes only (recommended).
    - b) Writes and reads (many more lines).

21. **Lock owners (01 S243)**

    Decided by your pick, no question: the list's row says "None in releases (test builds only)".

22. **QML compiled at build time (01 S244)**

    Whether live preview still works with compiled QML is unverified, and so is whether the cxx-qt build then stops making a QML cache.

    - a) Every build compiles QML; first check that live preview still works and that no cache is made, on a test copy (recommended).
    - b) Release builds only; development builds keep loading the QML files.

23. **The limits in square brackets**

    These are starting numbers I chose from the studies; none comes from a measurement.

    - a) As written: loop warning at 30 frames a second for 5 s, the top 10 calls, the last 20 ended threads, device history and start environments about 200 KB together, the last 20 start environments, Windows errors from the last 7 days and at most 200 of them, recordings at most 30 min and the last 5 kept, counters at most 1 h, log search 500 lines and 4 MB per file, `perf.cpu` at most 60 s, fire drills at most a 30 s stall and 100,000 lines, an OSC test reply within 2 s (recommended).
    - b) Change any of them (name which).

24. **Device history and start environments in the zip (02 S154, 01 S238)**

    This was my choice in the first draft. Device ids can include serial-like text (the privacy check, S240, flags it).

    - a) In the logs part, as small scrubbed text files (recommended).
    - b) Their own part, unticked by default (picture first).
    - c) Not in the zip; the calls only.

25. **Record and replay on the menu (13 S148)**

    This was my choice in the first draft; the row names no menu item.

    - a) No menu item; the API only (recommended).
    - b) A Debug menu item to start and stop a recording (picture first).

26. **QML Debug Server in the Debug menu (01 S241)**

    The row is "a new Debug menu item" at 1-4 min + picture (the list's figure); the first draft also gave it a window with services and connection choices, which the row does not have.

    - a) A checkable menu item that restarts with the server on, with the default services (all, Build now setting 6) and connection, and off again; 1-4 min + picture (the list's figure) (recommended).
    - b) A small window with a choice of services (**All** / **Profiler only**) and connection (**This PC (port)** / **Native**), **Start** and **Stop**; its own picture (no timing data yet; rough guess 3-8 min more).

27. **Crash dumps in the zip's logs part (01 S212, S234)**

    Today the logs part takes every file in the logs folder, so crash dumps go into every default zip as damaged text (at most 8 MB each), which is of no use and can hold private data.

    - a) Keep `*.dmp` out of the logs part; `crash.list`, the doctor and README.txt name them, and the person sends one only by choice, like S156 (a failing test first) (recommended).
    - b) A separate **Crash dumps** part, unticked by default, holding the dump files whole (picture first).
    - c) Leave it as today.

28. **Where page and editor open ids are declared (13 S143)**

    The one command list is the menu's list: it has no arguments and opens only windows.

    - a) A list of open ids beside the command list, each with its arguments, which the menu, shortcuts and palette never read; `window.open` reads both (the menu list stays as it is) (recommended).
    - b) A new non-menu row kind in the one command list, with arguments, which the menu, shortcuts and palette skip.

29. **Log search and `log.since` (13 S155)**

    Today `after` is required, lines come oldest first and `next` lets a caller read on; a search wants newest first across many files.

    - a) A search mode beside today's marker mode: without `after` it searches newest first, with no `next`; with `after` nothing changes; `pattern` is a regular expression and `contains` stays plain text (recommended).
    - b) One mode: every answer becomes newest first (changes today's callers).

30. **Writers outside the shared save (01 S242)**

    The shared save exists (`module_file_io::write_bytes`), but the settings writer, the Device Helper (its own process), a plugin crate with no link to the program's core, and History's append-only files write by themselves today.

    - a) The settings writer moves to the shared save; History gets a guarded append in the same owner; the Device Helper and plugin crates are on the guard's written allowed list, each with its reason (recommended).
    - b) As a), and the plugin interface also gains a save call so plugins' own files go through the shared save (larger; changes page 15).

31. **Where the doctor's list goes in the zip (01 S236)**

    The row says "first page of every diagnostics zip"; README.txt is the zip's first file today.

    - a) At the top of README.txt, so README stays first and the checklist is the first page (recommended).
    - b) A `SUMMARY.txt` file second, after README.txt.

32. **Argument values in the system log's API line (13 S8)**

    S8 writes every call's arguments (cut at 120 characters) to system.log, which goes into every zip, so `window.type` text and paths are already in zips today.

    - a) Apply the API row's safe list to S8's line too: other calls' values are left out (changes 13 S8) (recommended).
    - b) Leave S8 as it is; the privacy check (S240) warns about what it finds.

33. **Paths the privacy check allows (01 S240)**

    01 S132 keeps paths outside the three replaced folders on purpose (such as `C:\Program Files\...`), so flagging every such path would warn on every zip.

    - a) The program's install folder, the Windows folder and Program Files are not findings (recommended).
    - b) Every full path outside the three folders is a finding.

34. **Privacy findings in `support.bundle`'s answer (01 S240)**

    The answer goes to API clients, including the MCP server, which passes answers on to a cloud model.

    - a) Counts per kind, with file and line number, never the matched text (recommended).
    - b) The same first few lines the dialog shows.

35. **`now` in a test copy (13 S157, S134)**

    13 S134 refuses `qml.debug.start` in test mode, and the test for `now` needs a test copy.

    - a) `now` is allowed in a test copy (changes 13 S134 for `now` only); the restart form stays refused (recommended).
    - b) Refused in test mode like today; `now` is checked by hand only.

36. **QML debug server shown in the Input Tester (02 S155)**

    The main program shows the server in the Live Log, system.log and `qml.debug.status`; the Input Tester has none of these, so a server any program on the PC can connect to would show nowhere.

    - a) A warning line in tester.log and a "QML debug server on" sign in the Input Tester's window (picture first) (recommended).
    - b) Leave `--qml-debug` out of the Input Tester.

37. **Counting calls from QML (01 S229)**

    There is no shared entry point for QML's calls into the program today (about 1,159 invokable functions in 75 files).

    - a) First check whether one Qt hook can count them at one point; build the count only if it can, otherwise the line has the open-step times only (recommended).
    - b) A wrapper on every invokable function, with a guard test (larger).

38. **The two new Response Times ticks and freeze detection (01 S225)**

    Today ticking any Response Times part also starts the freeze detection and stack sampling.

    - a) The two new ticks do not start it; they measure only their own steps (recommended).
    - b) They count as parts like the others (any tick starts freeze sampling, as today).

39. **`perf.cpu` and the API's 10 s limit (13 S145)**

    S9 gives a call 10 s and one call at a time, so a 60 s read would block every other call for a minute.

    - a) A waiting call (S59): other calls are answered while it measures, at most [60] s (recommended).
    - b) At most [8] s, inside S9's limit.

40. **Window and tray safety (13 S142, S153)**

    Outside test mode, `hidden` on the main window or `tray.set in` with no tray icon could leave no window and no icon to bring it back, and raw x, y could put a window off-screen.

    - a) `window.move` keeps the window on a screen's area; `hidden` is refused for the main window, and `tray.set in` when no tray icon is shown, each with a sentence why (recommended).
    - b) As in the first draft, with no such limits.

41. **Which device entries the Windows error extract takes (01 S239)**

    "USB devices" would take every USB device (phones, storage) with its instance serial.

    - a) HID and game devices and the vJoy, HidHide and ViGEmBus services only, with instance serials replaced by `<serial>` (recommended).
    - b) Every USB device, serials replaced.

42. **Keyboard events in a recording (13 S148)**

    The Keyboard device is fed by a hook that sees keys typed anywhere in Windows, so a recording outside test mode would hold passwords typed into other programs.

    - a) Outside test mode, keyboard events are not recorded (sticks, Logical Devices and OSC only); the file never goes into Save Diagnostics and at most [5] are kept (recommended).
    - b) Keyboard events are recorded too, only with `confirm: true` and a visible "recording" line while it runs (picture first).

43. **OSC test send outside test mode (09 S194, 13 S151)**

    The approved `osc.send` is test mode only (13 S79, answer 9a), and 13 S85 (3) keeps network sends out of batch 2.

    - a) `send_test` in test mode only, to a target on this PC (keeps answer 9a) (recommended).
    - b) Also outside test mode with `confirm: true` (changes 13 S79; a real game can be tested).

44. **Device history and start environment cap (02 S154, 01 S238)**

    The row's cap is "about 200 KB on disk" for both device arrivals and the environment at each start.

    - a) The two files share the about [200 KB] cap (the environment file's last [20] starts fit within it) (recommended).
    - b) Each file has its own cap (more on disk than the row's figure).

45. **Name of the start tick (01 S225, S230)**

    The first draft wrote "Start-up"; Options already spells it "Startup" (Options › General › Startup and Tray).

    - a) **Startup** (recommended).
    - b) **Start-up**.

46. **Name of the plugins row (01 S225, 15 S55)**

    **Plugins** is already the menu's and the window's name (glossary: menu **Plugins**, window **Plugins**), so a Trace row of the same name could be mistaken for them.

    - a) **Plugin activity** (recommended).
    - b) **Plugins**, the same word as the menu and window.

## Builds on (what exists on mem/tools, so nothing is written twice)

- **Facts owner** `native/crates/core/src/facts.rs` (13 S132: `register`, `read`, `keep`, `compare`; kept sets in memory only, at most 4): the environment section (01 S238), the `screens` section (13 S142) and `env.changes` (its compare rule; the start environments need their own capped file, because kept sets are memory-only).
- **Memory row** `core/src/trace_memory.rs` (`process_text`, `window_rows`), `app/src/memory_wiring.rs` and the window walk `gremlin_ui::memory_walk`, `shell/memory_calls.rs` (`perf.memory`): Qt graphics statistics (01 S231) are one more field on the window lines; the Input Tester's `--memory-lines` (02 S155) reuses the same sources and line text.
- **Start flags** `app/src/start_flags.rs` (one reader of the tool flags; `--qml-debug`, `--qml-census`, `--test-home`, `next_start_args`, `--asked-by`; a second reader, `StartArgs` in `start_steps.rs`, handles `--profile`, `--enable`, `--start-minimized` and `--test-api`): `--trim-after-close`, `--qml-debug-ready` and `--trace-startup` (if setting 1 is d) are read by the same reader. Keep tracing on after a restart is `restore_trace` in `start_steps.rs` (S186), run once the logs are open. For the Input Tester, the reader, the QML debug start (`ui_shim/src/qml_debug.cpp`) and the census and window walk move to a crate both programs share (not a copy); the tester's own reader is `input_tester/src/args.rs`, and the program starts it from `os_win/src/input_tester_link.rs`.
- **QML debug server** `shell/qml_debug_calls.rs` (13 S134) and `ui_shim/src/qml_debug.cpp` (Qt's public `QQmlDebuggingEnabler`): the menu item (01 S241) calls the same start and restart path, and `now` (13 S157) is one more choice of the same call.
- **Test home** `app/src/test_mode/test_home.rs` (13 S136, S137) and `tools/test_copy.py` (`start`, `real_data_fingerprint`): every repo script that starts a copy (open-every-window check, soak runner, UI scale sweep, flaky-test tools) starts it through `test_copy.start` and checks the real data folder.
- **Memory release and trim** `release_unused` (01 S199) and the tray's working-set trim `gremlin_ui_trim_working_set` in `ui/src/window_trace.cpp`: the trim (01 S232) reuses that call after the release.
- **Shared safe save** `core/src/module_file_io.rs` (`write_bytes`: a temporary file, then a swap; used by about 15 files): the owner S242 extends. Writers outside it today: `core/src/config/writing.rs` (`write_atomic`, settings), `core/src/history/files.rs` (append), `helper/src/drivers.rs` (`atomic_write_json`, the Device Helper) and `plugin_elite/src/util.rs` (`write_atomic`).
- **Open ids** `qml/main_commands.js` (the one command list), the ui crate's `Commands` and `open_call` (`ui/src/window_plumbing/tools/window_calls.rs`) and `app/src/shell/window_calls.rs` (`window.open`, `window.resize`): open ids, move and state go in a new file beside them.
- **Save Diagnostics** `os_win/src/diagnostics.rs` (`PARTS`, `readme()` with its "Contents:" list, `part_sizes()`; 1,239 lines): the doctor's list in README.txt, the sizes, the privacy check and the Windows errors part go in new files.
- **API log line** `core/src/control.rs` (`short()`, the S8 line cut at 120 characters): the safe list (settings 10, 32) is applied in one place.
- **Older owners, extended, not repeated:** `os_win/src/stall_report.rs` (`thread_stacks_block`, `wait_chain_block`, `thread_name` reading Windows' thread names) for `program.stacks`; `os_win/src/crash_dump.rs` (`dump_into`, which already takes no exception; crash dumps in the logs folder and `crash.log`) for `program.dump` and `crash.list`; `core/src/threads.rs` (the registry, which already names each thread, `threads.list`) for the counters; `core/src/input_thread.rs` (one bounded queue) for the queue depth; `shell/ctl_calls/log_calls.rs` (`log.since`, which already follows `.1` for a marker it gave before the rotation) for log search; `core/src/health.rs` (the four profile checks, `notFound`, `usedTwice`, `noBindings`, `notPlugged`, plus `notLinked`) as the doctor's "profile" part; `core/src/trace_response.rs` (the parts list) for the two Response Times ticks; `app/src/shell/quit.rs` (the lock file dropped before the installer and restart) for the marker's removal; `app/src/tray_host.rs` for `tray.set`; `tools/gremlin_mcp/server.py` (`gremlin_api_batch`) for the MCP self-check; `tools/resolve_freeze.py` for the dump reader; `tools/memory_parts.py` and `tools/qml_leak_check.py` for the soak runner.
