# Spec text for the Future rows (draft for the user's OK, 2026-12-22)

Written from the list of record (`2026-12-22-choices.md`, THE LIST): the 30 program rows with Status "Future (picked)", the 5 "Future (to decide)" rows the user added ("Let's add them"), and the 7 repo scripts. WinDbg is already installed and needs nothing. Details come from the studies (`2026-12-22-diagnostics-tools/IDEAS.md` and `CHECK.md`, `2026-12-22-qml-tooling/QML-TOOLSET.md` and `QML-CHECK.md`) and the code on mem/tools. Nothing goes on the spec pages until the user approves this text; then each statement is copied to its page with the tag `[new 2026-12-22, user: <answer>, D-FUTURE-TOOLS]` and its test names. A number in square brackets, such as [30], is a limit the user can change (setting 23); "(setting N)" marks text that follows the recommended answer to setting N.

Words: API = the program's control API (the named-pipe remote control used by gremlin-ctl and the Model Context Protocol (MCP) server); QML = Qt's screen language (Qt Modeling Language); OSC = Open Sound Control; JSON = JavaScript Object Notation (the text format of answers and files); "off means off" = an unticked Trace row reads, keeps and times nothing (01 S214); test mode = a copy started with `--test-api` or `--test-home`.

## Where each row shows up

Answer to "are all these going on the Trace tab?": no. 9 of the 42 rows add something to the Trace tab (7 new rows and 2 new ticks on Response Times); 1 more adds figures to the Memory row's existing lines; most of the rest are control API calls (used by gremlin-ctl, Claude's Gremlin tools and scripts), a few work in the background, and 7 are repo scripts that never ship. "(my choice)" marks a place I had to decide; its setting is named.

| Row | Where you see or use it | Visible change? (needs a picture) |
|---|---|---|
| Input Tester coverage | Input Tester start flags; lines in tester.log (my choice, setting 15) | no |
| Doctor | Control API `doctor.run`; first file (`SUMMARY.txt`) of every Save Diagnostics zip | no |
| Doctor, more checks | More lines in the doctor's list (same places) | no |
| Previous-run record and crash list | Always-on background record (a marker file); control API `crash.list`, `state`; system.log; Save Diagnostics zip | no (yes only if setting 5 is b) |
| Device history | Always-on background record (capped files); control API `devices.history`, `env.changes`; Save Diagnostics zip with the logs (my choice) | no |
| Window move and screens | Control API `window.move`, `window.state`, `screens.list` | no |
| Open any page or editor | Control API `window.open` with page and editor ids | no |
| API row | Trace tab: new row **API** | yes |
| Fire drills | Test mode only (control API `test.*` calls) | no |
| Thread details | Always-on counters; control API `threads.list`, `perf.cpu` | no |
| Call counts and open timers | Trace tab: new tick **Calls per window open** on the Response Times row (my choice, setting 2) | yes |
| Redraws row | Trace tab: new row **Redraws**; control API `perf.frames` | yes |
| Binding path row | Trace tab: new row **Path**; control API `binding.explain` | yes |
| User-action row | Trace tab: new row **User actions** | yes |
| System row | Trace tab: new row **System**; test-mode drills | yes |
| Record and replay | Control API `session.record`, `session.replay`; exact replay in test mode (no menu item: my choice) | no |
| Plugins row | Trace tab: new row **Plugins** | yes |
| Binding counters | Control API `bindings.stats` | no |
| Profile and History compare | Control API `profile.diff`, `history.diff` | no |
| Start-up timing | Trace tab: new tick **Start-up** on the Response Times row (as CHECK.md advised); `perf.response` | yes |
| OSC checks | Control API `osc.diagnose`; a doctor line | no |
| Test automation gaps | Control API `window.set` (two-handle sliders); test mode | no |
| Trim RAM after a window closes | Start flag `--trim-after-close` | no |
| Tray call | Control API `tray.set`, `tray.state` | no |
| Thread stacks now | Control API `program.stacks` | no |
| Log search | Control API `log.since` (more choices) | no |
| Dump on request and thread names | Control API `program.dump`; thread names in Windows (background) | no (yes only if setting 8 is b) |
| QML debug server without restart | Start flag `--qml-debug-ready`; control API `qml.debug.start {now}` | no |
| Qt graphics statistics | Trace tab: added to the Memory row's existing Windows lines (no new tick); `perf.memory` | no |
| Windows error extract | Control API `env.events`; Save Diagnostics dialog: new part **Windows errors** (setting 7) | yes |
| QML debug server menu item | Debug menu: **QML Debug Server…** and its small window; a main-window line while on (setting 17) | yes |
| Diagnostics zip contents and privacy warning | Save Diagnostics dialog: what is inside and a privacy check; `MANIFEST.txt` in the zip | yes |
| Lock owners in a freeze (later batch) | Test builds only: freeze reports and `program.stacks` | no |
| Which part wrote which file | Background change (one shared save for every data file); Trace tab: new row **Files** | yes |
| QML compiled at build time (later batch) | Build change (no new control) | no |
| MCP self-check | Repo script (`tools/gremlin_mcp/`) | no |
| Flaky-test and load tools | Repo script | no |
| Open-every-window check | Repo script | no |
| Support report reader | Repo script | no |
| Dump reader | Repo script (`tools/resolve_freeze.py`) | no |
| Soak runner | Repo script | no |
| UI scale sweep | Repo script | no |

## Page 01, app shell (Trace tab, start flags, threads, doctor, Save Diagnostics, Debug menu, the build)

- **S225** **New Trace rows.** The Trace tab gains seven rows after the Memory and Qt categories rows (S214, S219): **API** (13 S138), **Redraws** (S226), **Path** (06 S196), **User actions** (S227), **System** (S228), **Plugins** (15 S55) and **Files** (S242). The Response Times row (S205) gains two ticks, **Calls per window open** (S229) and **Start-up** (S230). All are unticked by default and saved like the other ticks; Tracing is still off at every start (S147). Unticked means off: nothing is hooked, read, kept or timed, at most one check per event. The Points filter (S149) gains API, FRAMES, PATH, USER, SYSTEM, PLUGIN and FILE, and `trace.set` (13 S87) sets the new ticks. (Picture first.)
- **S226** **Redraws row.** While **Redraws** is ticked, the program counts, per window and per page, the frames drawn, the longest frame, and the pages built and torn down. It writes one FRAMES line per window for each second in which that window drew (none while idle), and a warning line when a window draws more than [30] frames a second for [5] s with no input (a layout or binding loop). Qt's frame signals are connected only while ticked. `perf.frames` (13 S146) answers the same counts.
- **S227** **User actions row.** While **User actions** is ticked, each button, menu item, tick, tab and keyboard shortcut the user uses writes one USER line: the window, the control's action id (13 S120) and its shown text. It is taken from the one action list (13 S118-S127), so a new control is covered with no new code. Typed text and values are never written; a value box writes only "changed" (setting 3). The lines are trace lines only: never History (08), and not a Save Diagnostics part of their own.
- **S228** **System row.** While **System** is ticked, the program writes a SYSTEM line when the PC goes to sleep or wakes, a display turns off or on, the session is locked or unlocked, a Remote Desktop session starts or ends, a screen is added or removed or changes size or scale, and the clock jumps. Each line names what changed (screen name, size and scale before → after). Unticked, the program listens to nothing more than it does today (Screen Saver Mode, window places). In test mode, `test.power_event` and `test.display` (13 S144) drive the same handlers.
- **S229** **Calls per window open.** While Response Times' **Calls per window open** is ticked, each window or page open writes one RESPONSE line: the time from the command to the first frame, split into the open steps, and the number of calls its QML made into the program, with the [10] most called by name, their counts and their time. `perf.response` (13 S89) answers it as one of its parts.
- **S230** **Start-up times.** At every start the program keeps the times of its start steps (about a dozen: process start, settings read, devices found, QML engine made, the main window's first frame, profile loaded, Run started) in memory: a dozen clock reads, no file, no thread (setting 1). With Response Times' **Start-up** ticked, turning Tracing on writes them once as RESPONSE lines; `perf.response` answers them at any time.
- **S231** **Qt graphics statistics.** While the Memory row's **Windows** tick is on (S216), each window line also gives Qt's own graphics figures for that window (memory by allocator, blocks and buffers in use), or "none reported" when Qt gives none. `perf.memory {windows}` (13 S131) answers them. Built only if a first read on Direct3D 11 shows numbers (setting 16).
- **S232** **Trim RAM after a window closes (test switch).** With the start flag `--trim-after-close`, after the memory release that follows a tool window's close (S199), the program asks Windows to move its unused memory out of RAM (a working-set trim). This lowers memory in RAM, not private memory. Off by default; when on, a window opened right after may take a moment longer.
- **S233** **Previous-run record.** At every start the program writes a small marker file in its logs folder and removes it at a clean exit. If the next start finds it, the last run did not end cleanly (a crash, a forced close, power loss, a Windows restart). The program then writes one Warning line in system.log with the last run's start time and the newest crash dump and crash line after it, and keeps that answer for `state` (`previous_exit`), `crash.list` (13 S140), the doctor (S236) and Save Diagnostics. There is no notice on screen (setting 5). This is always on (one tiny file; not a Trace row) and never History.
- **S234** **Thread names and crash dumps.** Every thread started through the program's thread registry gives its name to Windows, so crash dumps, the stack read (13 S154) and debuggers name it. Crash dumps also carry the list of open handles and of memory regions, but no more memory contents than today (setting 9).
- **S235** **Thread counters.** The thread registry keeps each thread's processor time and each timer's runs and overruns. The input thread keeps its queue depth and its highest depth since start, per device. The last [20] threads that ended are kept with their reason (ended or panicked) and time. This is always on: a few counters per timer run, no file, no thread (setting 4). `threads.list` and `perf.cpu` (13 S145) read them.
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

  The doctor runs only when asked (`doctor.run`, 13 S139, or a Save Diagnostics zip). Save Diagnostics puts the same list first in the zip as `SUMMARY.txt`.
- **S237** **Doctor, more checks.** Four more groups register in the doctor, each read through its owner. Profile: beyond Health's four checks, bindings to devices or vJoy outputs that do not exist, modes no binding can reach, and actions with no target. Settings: a setting the program could not write back, values out of range, and the list of settings not at their defaults. Drivers: service state, device problem code, and a restart Windows is waiting for. Access: whether the data and log folders can be written, and whether the program runs as administrator.
- **S238** **Environment at each start.** The facts owner (13 S132) gets an **environment** section: Windows version and update number, administrator or not, local or Remote Desktop session, graphics cards and their driver versions, the screens (13 S142), the power plan and Efficiency mode, and Qt's drawing method. At each start the program writes this section to a capped file holding the last [20] starts, so `env.changes` (13 S141) can say what changed between starts. In every file that leaves the PC, the computer name is replaced by `<computer name>`, as the user name is (S132; setting 6).
- **S239** **Windows error extract.** On request (`env.events`, 13 S158, or Save Diagnostics), the program reads a short, fixed list of Windows Event Log entries from the last [7] days: this program's crashes, "display driver stopped responding", USB and game devices added, removed or failing, start failures of the vJoy, HidHide and ViGEmBus services, Windows Update installs, blue screens, and the names and dates of crash dump files (names only). Each entry is cut to its time, source, number and a short text, with the user name, computer name and paths replaced; at most [200] entries. Save Diagnostics has it as its own part, **Windows errors**, unticked by default (setting 7). (Picture first.)
- **S240** **Save Diagnostics: what is inside, and a privacy check.** Before saving, the Save Diagnostics dialog (S212) lists the files the zip will hold, with their sizes. It also runs a privacy check over them for lines that still hold the Windows user name, the computer name, an email address, a network address, text that looks like a serial number, or a full path outside `<user folder>`, `<data folder>` and `<Device Library folder>`. The dialog shows the count of each kind and the first few lines; the person can untick that part or save anyway. The check only warns and changes nothing (setting 18). The zip carries the same file list as `MANIFEST.txt`, and `support.bundle` (13 S93) gives the check's findings in its answer. (Picture first.)
- **S241** **QML Debug Server in the Debug menu.** The Debug menu has **QML Debug Server…** (from the one command list, S65). It opens a small window showing whether the server is on, with its services and connection (S220). The window has a choice of services (**All**, or **Profiler only** for memory and speed figures) and of connection (**This PC (port)** or **Native**). **Start** restarts the program with the server on, asking the same unsaved-work question as a restart; **Stop** restarts without it. While the server is on, the main window shows one line, "QML debug server on" (setting 17). (Picture first.)
- **S242** **Which part wrote which file.** Every program data file (settings, profiles, module files, History, the Library, plugin state, recovery copies) is saved through one shared safe save, kept in one owner: write a temporary file, then replace the old one. A guard test fails on a data-file write outside it. While the Trace tab's **Files** row is ticked, each save writes one FILE line: the file, the part that saved it, the process id, test mode or not, the size and the result. Writes only (setting 20). Unticked, the save does one check.

### Later batch in this set (1-2 h each; built after the rest)

- **S243** **Lock owners in a freeze (test builds only).** In test builds (a build switch that release builds leave out; setting 21), the program's own lock remembers which thread holds it and where that thread took it. A freeze report (S113) and `program.stacks` (13 S154) then name, for each waiting thread, the lock, where it waits, and the thread holding the lock and where it took it. A thread taking a lock it already holds is reported at once, with both places. Release builds carry none of it.
- **S244** **QML compiled at build time.** The build compiles every QML file ahead of time with Qt's QML compiler, so a QML error stops the build. The program ships the compiled QML and no longer grows a QML cache in the user's folder. First-start time is measured before and after. First check, on a test copy, that live preview (the QML debug server's preview service, S220) still works (setting 22).

## Page 02, devices and the Input Tester

- **S154** **Device history.** The program keeps a capped file of device arrivals and removals: the time, the device's name (by the one naming rule, S151), its ids and kind, and whether it was there at start. The file holds at most about [200 KB]; the oldest lines go first. It is always on, never History, goes into Save Diagnostics with the logs, and is read by `devices.history` (13 S141).
- **S155** **Input Tester coverage.** The Input Tester takes the program's start flags for the QML debug server (`--qml-debug`, 01 S220), the QML object census (`--qml-census`, 01 S218) and test copies (`--test-home`, 13 S136). With `--memory-lines`, it writes the process and window memory lines (01 S215, S216) to tester.log at each window open and close. Without a flag, nothing changes (setting 15).

## Page 06, runtime

- **S196** **Path row: why a binding did or did not run.** While the Trace tab's **Path** row is ticked, the wiring builds one reason record for each event of a control ticked on the Trace tab. The record holds:
  - the raw value;
  - the claim result (no claim step for Xbox outputs, which have no claims);
  - the mode;
  - each binding considered, and why it ran or not (another mode, a condition that is false, paused, out of range);
  - the actions that ran, the outputs written, and the time between steps.

  It is written as PATH lines (axes at the axis rate limit, 01 S148). Unticked, the wiring does one check and builds nothing. The same record answers `binding.explain` (13 S147). In the same build, the input latency (`perf.latency`, 13 S90) is measured before and after (setting 13).
- **S197** **Binding counters.** After `bindings.stats {start}` (13 S149), the wiring counts how often each binding ran and when it last ran, and, per device, the events heard and dropped. Counting ends at `stop`, when the profile stops, or after [1 h]. Nothing is counted before start. The answer lists the bindings that never ran since start.

## Page 09, OSC

- **S194** **OSC checks.** On request (`osc.diagnose`, 13 S151, and a doctor check, 01 S236), OSC reads why a game may not hear it, changing nothing:
  - whether OSC is on, and its port;
  - whether the listener opened the port and, if not, which program holds it;
  - the PC's network addresses, and the one the listener uses;
  - whether Windows Firewall has a rule for the program;
  - the allowed senders, against the senders seen;
  - per sender, the last time a message came and the counts of good, bad and blocked messages;
  - the send targets.

  With `send_test: true` and `confirm: true`, it sends one test message to a target and says whether a reply came within [2] s.

## Page 13, control API

- **S138** **API row.** While the Trace tab's **API** row is ticked (01 S225), each control call writes one API line: the caller (gremlin-ctl, the MCP server, or a plugin by name), the call, its argument names, values only for calls on a declared safe list (setting 10), the time it took, and the result or error code. Unticked, one check per call. The lines use the session file's format (S148), so a recording can read them.
- **S139** **`doctor.run {area?}`** (R) answers the doctor's list (01 S236): {checks: [{area, check, result: ok|warning|problem, detail, fix, source}], counts}.
- **S140** **`crash.list {limit?}`** (R) answers the crash dumps in the diagnostics folder (name, time, size) and the crash lines in system.log, newest first. `state` gains `previous_exit` {clean, last_start, dump?, crash_line?} (01 S233).
- **S141** **`devices.history {since?, device?, limit?}`** (R) answers the device history (02 S154). **`env.changes {a?, b?}`** (R) compares two kept start environments (01 S238), by default the last two, field by field, with the facts owner's compare rule (S132).
- **S142** **`window.move {window, x, y | screen}`** and **`window.state {window, state: normal|minimized|maximized|hidden}`** (W; C outside test mode, setting 12) place only the program's own windows. **`screens.list`** (R) answers each screen as {name, x, y, width, height, scale, refresh, primary, windows}; it is also the facts owner's `screens` section.
- **S143** **Every page and editor has an open id.** Each page (Keyboard, Output View, Logical Device, OSC, a device's Device Bindings) and each editor (a binding's action editor, the Device Mapping Editor, Calibration, Sensitivity) declares an open id in the one command list, with the arguments it needs (device, binding). Its window owns the id; it is not a menu item. `window.open {id, args?}` opens it and answers when it shows. A guard test fails on a page or editor with no open id.
- **S144** **Fire drills** (test mode only, S32; refused otherwise):
  - `test.stall {thread: window|input|api, ms}` stalls a thread for at most [30] s;
  - `test.panic` makes a panic in a short-lived test thread;
  - `test.log_flood {lines, seconds}` writes at most [100,000] lines.

  These prove that **Log When Not Responding**, `program.ping`, `program.stacks`, the thread counters and the doctor work on the real program. `test.power_event {sleep|wake}` and `test.display {...}` drive the System row's handlers (01 S228).
- **S145** **`threads.list` version 2 and `perf.cpu`.** `threads.list` (S91) adds each thread's processor time, each timer's runs and overruns, the input queue's depth and highest depth per device, and the threads that ended, with reason and time (01 S235). S91's "not in the first version" sentence goes. **`perf.cpu {seconds}`** (R, at most [60] s) answers the busiest threads over that time by processor share, including the program's, Qt's and the drivers' threads.
- **S146** **`perf.frames {window?, after?}`** (R) answers the Redraws counts (01 S226) and `measuring: true|false`.
- **S147** **`binding.explain {device, control, value?}`** (R) answers, without running anything, whether that input would run each binding now and what stops it. It uses the same reason record as the Path row (06 S196).
- **S148** **Record and replay.** **`session.record {start | stop}`** (W) records, from start to stop or for at most [30] min, the input events, control calls and window actions, with their times, into one JSON-lines file in the diagnostics folder. The file's first line says that it holds what was pressed. **`session.replay {path, expect?}`** (W) replays it. In test mode the replay is exact (through `test.send_input` on the test clock) and, when given an expectation file, answers the first difference in the outputs. Outside test mode it needs `confirm: true` and goes through `input.simulate` (S78; setting 11). Nothing is recorded unless recording was started.
- **S149** **`bindings.stats {start | stop | read}`** (R; W for start and stop) starts, stops and reads the binding counters (06 S197).
- **S150** **`profile.diff {a, b}`** (R) answers what differs between two profile files (or the open profile and a file): bindings, actions, modes and settings, field by field. **`history.diff {a, b}`** (R) does the same for two points in History, read through History's owner (08). Both only read.
- **S151** **`osc.diagnose {send_test?, target?, confirm?}`** (R; W with `send_test`) answers the OSC checks (09 S194).
- **S152** **Two-handle sliders.** `window.set` (S44) sets a two-handle range slider with `value: [first, second]`, each clamped as a slider is.
- **S153** **`tray.set {state: in|out}`** (W; C outside test mode, setting 12) hides the main window to the tray or shows it again, the same way the tray icon's menu does. **`tray.state`** (R) answers {shown, trayed, tooltip} outside test mode too; test mode keeps `test.read_tray` (S46).
- **S154** **`program.stacks`** (R) answers a stack sample of every thread now, with thread names (01 S234), the wait chain and the exe's build id. It works while the window thread is frozen and with **Log When Not Responding** off. Frames are named from the program's symbol files when they are beside the exe; otherwise the answer says how to name them (`tools/resolve_freeze.py`). A second call while one is running is refused at once.
- **S155** **Log search.** `log.since` (S10, S65) becomes the one log search; there is no new call. It gains `which: "all"` (the system, user, event, Live Log, trace and crash logs and their backups), `pattern`, `since` (a time) and `context` (lines around each find). Answers come newest first, capped at [500] lines and [5 MB] read per file.
- **S156** **`program.dump {confirm}`** (W, C) writes a memory dump of the running program into the diagnostics folder and answers its path and size. The answer says that a dump can hold file names and profile data. The dump is never added to Save Diagnostics; the person sends it only by choice (setting 8).
- **S157** **QML debug server in a running copy.** If the copy was started with `--qml-debug-ready` (off by default; setting 14), `qml.debug.start {now: true, services?}` starts the QML debug server in that running copy without a restart. It listens on 127.0.0.1 only and is shown as in 01 S220. The answer names the services that cannot see objects made before the start. Without the flag, `now` is refused. The start uses a Qt internal header, so a guard test names it for Qt upgrades.
- **S158** **`env.events {since?, limit?}`** (R) answers the Windows error extract (01 S239).

## Page 15, plugins

- **S55** **Plugins row.** While the Trace tab's **Plugins** row is ticked (01 S225), each of these writes one PLUGIN line, named by its plugin or script: an event given to a plugin or script, a control call a plugin makes, the time it took, an error or exception (with the script's name and line), and events dropped. Unticked, one check per event.

## Existing statements these change

01 S146 (row list), S149 (Points filter), S205 (two more Response Times ticks), S132 (computer name scrub; `SUMMARY.txt` and `MANIFEST.txt`; the Windows errors part), S212 (the dialog's file list and privacy check); 13 S91 (the "not in the first version" sentence), S10 (`log.since` choices). Not a new statement: `test.answer_dialog` not answering Add Script's file dialog (half of the "Test automation gaps" row) is a gap against 13 S48, fixed as a gap with a failing test first.

## Repo scripts (tools/, not in the program)

- **MCP self-check:** `tools/gremlin_mcp/` gains a `gremlin_call {name, args}` tool so every call can be reached, the `qt.log`, `hello` and `help` tools, and `--selftest`, which prints the Python in use, its import path and whether the program answers. These go in a new module, not the 2,306-line `server.py`.
- **Flaky-test and load tools:** `tools/flake_hunt.py <test> <n>` runs one test n times, alone and under load, and prints the pass rate and the slowest run; `test/run_tests.py` gives its part count so limits scale; a load guard refuses a heavy job when free memory is low or test copies are running. (The pipe-wait fix, to-do 233, is a bug fix in the numbered queue, not part of this.)
- **Open-every-window check:** `tools/open_every_window.py` starts a test copy through `tools/test_copy.py` and opens and closes every window and page by its id (13 S143). It fails, before the long checks and the continuous integration (CI) mirror, on a window that does not show, a QML error, or a program that does not answer.
- **Support report reader:** `tools/bundle_report.py <zip>` prints a one-page summary of a Save Diagnostics zip (the doctor's list, the previous run, versions, environment, errors and memory), searches it, and compares two zips.
- **Dump reader:** `tools/resolve_freeze.py` also reads `.dmp` files (threads, stacks named from the symbol files, the wait chain), with no debugger.
- **Soak runner:** `tools/soak.py` runs a test copy for hours (opening and closing windows, a Run, inputs), reads `perf.memory`, `threads.list` and `qml.objects` each round, and reports growth. It follows the load-test announcement rule.
- **UI scale sweep:** `tools/ui_scale_sweep.py` opens every window at every UI scale on an off-screen test copy and reports cut-off text (to-do 210), using `window.read` details and screenshots.

## Tests (one per statement, each failing on today's code)

01:
- S225: at a fresh start every new row and tick is unticked, and with all of them unticked a fake source for each counts 0 reads and 0 hooks.
- S226: a window that redraws every frame for 6 s with no input writes the loop warning; an idle window writes no FRAMES line; unticked, no frame signal is connected.
- S227: a button pressed through its action writes one USER line with its action id; typing into a text box writes "changed" and not the text; no History entry is made.
- S228: with the row ticked, `test.power_event sleep` and `test.display` write SYSTEM lines naming the change; unticked, nothing.
- S229: a window open with the tick on writes one RESPONSE line with the call count and the top 10; `perf.response` lists the part.
- S230: `perf.response` after a start answers the start steps in order with their times; with the tick on, turning Tracing on writes them once.
- S231: a fake graphics-statistics source reaches the window line; an empty one writes "none reported".
- S232: with the flag, a tool window's close makes one trim call (fake) after the release; without it, none.
- S233: a marker left at start gives `previous_exit.clean = false` with the newest dump; a clean exit removes the marker.
- S234: every thread started through the registry has its name in Windows (read back with Windows' thread-name read).
- S235: a timer that overruns shows its overrun count; a thread that panics is listed as ended, with reason "panicked".
- S236: a page with no registered check and no "none, because" fails the guard; a data-folder setting outside the data folder gives a problem line; the zip's first file is `SUMMARY.txt`.
- S237: a binding to a missing vJoy output gives a profile problem; a settings file that cannot be written gives a settings problem.
- S238: two starts with a changed graphics driver version make `env.changes` name that field; the file keeps only the last 20 starts; the computer name is replaced in the zip.
- S239: a fake Event Log with a display driver reset is answered with the user name replaced; the part is unticked by default.
- S240: a part holding the user name is reported by the privacy check; `MANIFEST.txt` lists every file with its size.
- S241: the command list has the QML Debug Server item; **Start** in its window restarts with `--qml-debug` and the chosen services (fake restart).
- S242: the guard fails on a data-file write outside the shared save; a save with the Files row ticked writes one FILE line naming the part.
- S243 (test build): two threads deadlocked on two locks: the freeze report names both owners and places; a same-thread re-lock is reported at once; a release build has no owner field (compile check).
- S244: a QML file with an error stops the build (build test); after a start, the installed program has made no QML cache folder.

02:
- S154: a fake plug and unplug write two lines; past the cap, the oldest lines go; `devices.history` answers them.
- S155: the tester started with `--memory-lines` writes MEMORY lines to tester.log at a window open; without the flag, none.

06:
- S196: a button in a mode with a false condition gives a PATH record "condition false" for that binding; an Xbox output has no claim step; unticked, no record is built (allocation counter 0).
- S197: after start, pressing one bound button 3 times gives 3 for that binding and lists the others as never ran; before start, nothing is counted.

09:
- S194: a port held by another socket gives "in use by <program>"; a test send to a loopback echo answers the reply within 2 s; without `confirm`, the send is refused.

13:
- S138: a call with the row ticked writes one API line with the caller, name and time; the value of a call not on the safe list is not written.
- S139: `doctor.run` answers the registered checks, each with ok, warning or problem.
- S140: `crash.list` lists a dump placed in the diagnostics folder; `state` carries `previous_exit`.
- S141: `devices.history` answers the history; `env.changes` answers the field that changed.
- S142: `window.move` to a named fake screen moves the window there; outside test mode without `confirm`, it is refused; `screens.list` matches the fake screens.
- S143: the guard fails on a page with no open id; `window.open` with the Keyboard page's id shows that page.
- S144: `test.stall window 3000` makes `program.ping` report the window thread busy; every drill is refused outside test mode.
- S145: `threads.list` answers processor time per thread and the ended list; `perf.cpu {seconds: 1}` names a busy test thread first.
- S146: `perf.frames` answers counts while ticked, and `measuring: false` unticked.
- S147: `binding.explain` on a binding in another mode answers "another mode" and changes no output.
- S148: a test session replayed in test mode gives the same outputs; a changed expectation answers the first difference; a replay outside test mode without `confirm` is refused.
- S149: `bindings.stats read` before start answers "not counting".
- S150: two profiles differing in one action answer that one field.
- S151: `osc.diagnose` answers the listener's port and whether it opened.
- S152: `window.set` with [0.2, 0.8] on a range slider sets both handles.
- S153: `tray.set in` (with `confirm`) and then `tray.state` answer trayed outside test mode.
- S154: `program.stacks` answers every registered thread's name while a test stall holds the window thread.
- S155: `log.since {which: "all", pattern}` finds a line in a rotated `.1` backup.
- S156: `program.dump` without `confirm` is refused; with it, a dump is written in the diagnostics folder and the zip does not include it.
- S157: `qml.debug.start {now: true}` without the flag is refused; with it, the server listens on 127.0.0.1 only.
- S158: `env.events` answers the fake events, capped.

15:
- S55: with the row ticked, a plugin's event and call write PLUGIN lines naming the plugin; unticked, none.

## Needs a picture first

Each picture is made on a real screenshot of the window, one window per picture, and approved before any spec or code.

1. **Trace tab** (01 S225): the seven new rows (**API**, **Redraws**, **Path**, **User actions**, **System**, **Plugins**, **Files**) unticked, where they sit under the Memory and Qt categories rows, the Response Times row with its two new ticks (**Calls per window open**, **Start-up**; "0 of 9"), and the Points filter list with the new points.
2. **Save Diagnostics dialog** (01 S239, S240): the new **Windows errors** part (unticked) in the part list, the list of files with sizes, and the privacy check's result (counts per kind, the first few lines, untick or save anyway).
3. **Debug menu** (01 S241): the menu with **QML Debug Server…** in it.
4. **QML Debug Server window** (01 S241): on or off, services and connection, the **All** / **Profiler only** and **This PC (port)** / **Native** choices, **Start** and **Stop**.
5. **Main window** (01 S241, setting 17): the line "QML debug server on" and where it sits.

Only if setting 5 or 8 is b): a main-window line after a run that did not end cleanly; a **Memory dump** part in the Save Diagnostics dialog.

## Settings to decide

1. **Start-up times (01 S230)**

   The list says "none until ticked", but Tracing is always off at start (S147), so a tick can't catch the start unless the times are kept anyway.

   - a) Keep the dozen start times in memory at every start (no file, no thread), so they are there when asked (recommended).
   - b) Keep them only when the program is started with `--trace-startup` (strictly none until asked, but a slow start must be repeated to measure it).

2. **Where Calls per window open goes (01 S229)**

   The call counts are a window-speed measure, like the three window-speed ticks already on Response Times.

   - a) A tick on the Response Times row, beside the window-speed ticks it belongs with (changes S205's list) (recommended).
   - b) Its own Trace row.

3. **User actions and values (01 S227)**

   Values can hold private text (names, paths, notes), and the trace can go into a Save Diagnostics zip.

   - a) Never write values or typed text; a value box writes only "changed" (recommended).
   - b) Also write the values of ticks and drop-down choices, but never typed text.

4. **Thread counters (01 S235)**

   The list marks this row "Always on: a few counters", and 13 S91 says today that these figures are not kept.

   - a) Always on (a few counters per timer run), so the answer is there after a feature has already stopped (recommended).
   - b) Only while a new Stability tick is on (strictly off means off, but nothing is known about the time before the tick).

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

   The study said "never in Save Diagnostics unless ticked", which would need a new part in the dialog.

   - a) Never in the zip; the dump stays in the diagnostics folder and is sent only by choice (no dialog change) (recommended).
   - b) An unticked **Memory dump** part in the dialog (picture first).

9. **Crash dump contents (01 S234)**

   The study added these lists to the dump flags with the thread names, but the list row names only the thread names.

   - a) Add the lists of open handles and memory regions to crash dumps (a little larger; no more memory contents) (recommended).
   - b) Leave crash dumps as they are today.

10. **API row argument values (13 S138)**

    Arguments can hold typed text and full paths, and the trace can go into a Save Diagnostics zip.

    - a) Write values only for calls on a declared safe list, and names for the rest (recommended).
    - b) Write argument names only.
    - c) Write all values (may hold the user's text).

11. **Replay outside test mode (13 S148)**

    A replay on a normal copy presses real vJoy and Xbox outputs, so it needs the same care as `input.simulate`.

    - a) Allowed with `confirm: true`, through `input.simulate` (real outputs) (recommended).
    - b) Test mode only.

12. **Window move and tray outside test mode (13 S142, S153)**

    These change what is on the person's screen, so outside test mode they would need `confirm: true`.

    - a) Yes, with `confirm: true`, for the program's own windows only (this rescues a window left off-screen on any PC) (recommended).
    - b) Test mode only.

13. **Path row and input latency (06 S196)**

    Your pick asks for the latency check in the same build; what counts as "moved" is open.

    - a) Measure `perf.latency` before and after in the same build; the Path row is not merged if, unticked, the median moves by more than the normal run-to-run spread (recommended).
    - b) Measure and report only.

14. **QML debug server in a running copy (13 S157)**

    Without a start flag, Qt would have to be prepared at every start for a server that is rarely used.

    - a) Only in a copy started with `--qml-debug-ready` (as your pick says: start flags off) (recommended).
    - b) Ready in every copy (one store at start, and Qt's own argument is already dropped), so your long-running copy can start it without having been started specially.

15. **Input Tester coverage (02 S155)**

    The Input Tester has no control pipe of its own, so "when asked" needs a way to ask.

    - a) The same start flags, with lines in tester.log (no new channel) (recommended).
    - b) The Input Tester gets its own control pipe with the read calls, behind the same Options switch (larger).
    - c) Only the QML debug server flag.

16. **Qt graphics statistics (01 S231)**

    Qt may give no figures on Direct3D 11 (Qt knowledge, unverified), so the line could always be empty.

    - a) Read once on Direct3D 11 first, and build only if Qt gives numbers (recommended).
    - b) Build anyway; the lines say "none reported".

17. **Main-window line while the QML debug server is on (01 S241)**

    Build now setting 9 left the window line for later, with its own picture.

    - a) Yes, drawn in the same pictures as the menu item (recommended).
    - b) No; the menu's window, the logs and `qml.debug.status` say it.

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

    The list says "none in releases"; keeping an owner on every lock costs a little on each lock taken.

    - a) Test builds only (recommended).
    - b) Also in releases, behind a start flag (a field per lock in every build).

22. **QML compiled at build time (01 S244)**

    Whether live preview still works with compiled QML is unverified.

    - a) Every build compiles QML; first check that live preview still works on a test copy (recommended).
    - b) Release builds only; development builds keep loading the QML files.

23. **The limits in square brackets**

    These are starting numbers I chose from the studies; none comes from a measurement.

    - a) As written: loop warning at 30 frames a second for 5 s, the top 10 calls, the last 20 ended threads, device history about 200 KB, the last 20 start environments, Windows errors from the last 7 days and at most 200 of them, recordings at most 30 min, counters at most 1 h, log search 500 lines and 5 MB per file, `perf.cpu` at most 60 s, fire drills at most a 30 s stall and 100,000 lines, an OSC test reply within 2 s (recommended).
    - b) Change any of them (name which).

## Builds on (what exists on mem/tools, so nothing is written twice)

- **Facts owner** `native/crates/core/src/facts.rs` (13 S132: `register`, `read`, `keep`, `compare`; kept sets in memory only, at most 4): the environment section (01 S238), the `screens` section (13 S142) and `env.changes` (its compare rule; the start environments need their own capped file, because kept sets are memory-only).
- **Memory row** `core/src/trace_memory.rs` (`process_text`, `window_rows`), `app/src/memory_wiring.rs` and the window walk `gremlin_ui::memory_walk`, `shell/memory_calls.rs` (`perf.memory`): Qt graphics statistics (01 S231) are one more field on the window lines; the Input Tester's `--memory-lines` (02 S155) reuses the same sources and line text.
- **Start flags** `app/src/start_flags.rs` (one reader; `--qml-debug`, `--qml-census`, `--test-home`, `next_start_args`, `--asked-by`): `--trim-after-close`, `--qml-debug-ready` and `--trace-startup` (if setting 1 is b) are read by the same reader. For the Input Tester, the reader would move to a crate both programs share (not a copy).
- **QML debug server** `shell/qml_debug_calls.rs` (13 S134): the menu window (01 S241) calls the same start and restart path, and `now` (13 S157) is one more choice of the same call.
- **Test home** `app/src/test_mode/test_home.rs` (13 S136, S137) and `tools/test_copy.py` (`start`, `real_data_fingerprint`): every repo script that starts a copy (open-every-window check, soak runner, UI scale sweep, flaky-test tools) starts it through `test_copy.start` and checks the real data folder.
- **Memory release** `release_unused` (01 S199): the trim (01 S232) runs after it.
- **Older owners, extended, not repeated:** `os_win/src/stall_report.rs` (`thread_stacks_block`, `wait_chain_block`) for `program.stacks`; `os_win/src/crash_dump.rs` (`dump_into`, which already takes no exception) for `program.dump`; `core/src/threads.rs` (the registry, `threads.list`) for names and counters; `shell/ctl_calls/log_calls.rs` (`log.since`, which already follows `.1`) for log search; `core/src/health.rs` (the four profile checks) as the doctor's "profile" part; `core/src/trace_response.rs` (the parts list) for the two Response Times ticks; `os_win/src/diagnostics.rs` (`PARTS`) for `SUMMARY.txt`, `MANIFEST.txt` and the Windows errors part, in new files (it has 1,239 lines); `shell/window_calls.rs` (`window.open`, `window.resize`) for move, state and open ids, in a new file beside it; `app/src/tray_host.rs` for `tray.set`; `tools/resolve_freeze.py` for the dump reader; `tools/memory_parts.py` and `tools/qml_leak_check.py` for the soak runner.
