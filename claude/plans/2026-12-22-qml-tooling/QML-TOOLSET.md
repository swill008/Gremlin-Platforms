# QML and Qt Quick toolset for finding and cutting memory (and speed) (Q-DESIGN, 2026-12-22)

Planning study only, 04:36 to about 04:50. Nothing here is approved, built or in the spec; change control applies (every call, row, flag and spec line needs the user's yes first). Paths are in `E:\RustBuild\wt\act-stage2` unless absolute; `N` = `native/crates`. Built on the three studies in this folder (`QT-KNOBS.md`, `PROG-QML.md`, `EXTERNAL.md`), the Memory row plan (`claude/plans/2026-12-22-memory-trace/OPTIONS.md`, called "the Memory plan") and the toolbox plan (`claude/plans/2026-12-22-diagnostics-tools/IDEAS.md` and `CHECK.md`, "the toolbox plan"). Nothing they propose is proposed again here; items say what they build on. "Unverified" marks anything not checked tonight; "from Qt knowledge" means remembered Qt source or documentation, not read tonight.

The user's decision (2026-12-22): every QML debugging service is available to the program, with no handicap, and it is controlled: off by default, started on request, local to the PC, shown while on, ended at exit. This replaces the toolbox plan's "not recommended" verdict on `QQmlDebuggingEnabler` (`IDEAS.md:168`, `PLATFORM.md:29`), whose reason (it can run code in the program) becomes a control to design, not a reason to leave it out.

## 0. The memory questions every item maps to

| Tag | Question | Measured fact (`claude/audits/2026-12-22-memory/README.md`) |
|---|---|---|
| Device | What does each top-level window's own Direct3D 11 (D3D11) graphics device cost, and can it be shared or made smaller? | each tool window 40-110 MiB while open, the Device Mapping Editor 180-240; about 72 threads each (section 2) |
| Modules | Which QML pages or items make the ~90-99 MiB tied to the 16 device modules while drawn? | modules folder +99 MiB visible, about 11 hidden (section 2, option D) |
| Pictures | How much do full-size picture decodes cost, and which pictures? | about 59 MiB of pictures while the editor is open (section 2, option C) |
| Extra | What is the user's own copy's unexplained 70-100 MiB? | 568 MiB against 460-470 for test copies (option E) |
| Stays | What stays after a window or page closes? | +39 MiB after the editor's first close, n=1 (section 2) |
| Speed | Where do start-up compile time, bindings and redraws go? | QML is compiled at every start, no cache (`PROG-QML.md` section 3) |

## 1. Facts this plan rests on (checked tonight)

1. `qqmldebug.h` (`C:\Qt\6.11.2\msvc2022_64\include\QtQml\qqmldebug.h:15-46`) declares, inside `#if QT_CONFIG(qml_debug)`: `enableDebugging(bool printWarning)` (:24), `debuggerServices`, `inspectorServices`, `profilerServices`, `nativeDebuggerServices` (:32-35), `setServices` (:37), `startTcpDebugServer(port, mode, hostName)` (:39), `connectToLocalDebugger(socketFileName, mode)` (:41-42), `startDebugConnector(pluginName, configuration)` (:43). StartMode is `DoNotWaitForClient` or `WaitForClient` (:19-21).
2. The gate is real in the shipped Qt: `Qt6Qml.dll` (deploy copy `E:\RustBuild\act-stage2-deploy\app\`) holds `QML Debugger: Ignoring "-qmljsdebugger=%1". Debugging has not been enabled.` and `QML debugging is enabled. Only use this in a safe environment.` So without `enableDebugging`, Qt refuses the `-qmljsdebugger` argument; with it, Qt honours that argument.
3. The enabled flag is one `std::atomic<bool> qml_debugging_enabled` (`QtQml/6.11.2/QtQml/private/qqmlengine_p.h:188`).
4. Service keys found as UTF-16 strings in `Qt6Qml.dll`: `V8Debugger`, `QmlDebugger`, `QmlInspector`, `CanvasFrameRate` (the profiler), `EngineControl`, `DebugMessages`, `NativeQmlDebugger`, `DebugTranslation`, `EventReplay`. `QmlPreview` is not in `Qt6Qml.dll` (likely in `qmldbg_preview.dll`, unverified). No `qmldbg_*translation*.dll` is shipped in `app\qmltooling` (12 files listed tonight), so the translation service is not available (unverified that it needs a plugin).
5. Transports, from the plugin DLLs: `qmldbg_local.dll` calls `QLocalSocket::connectToServer` and prints `QML Debugger: Connecting to socket %s...`, so the program connects OUT to a socket a client already listens on. `qmldbg_tcp.dll` prints `Waiting for connection on port %d...` and `Unable to listen to port %d.`, so it listens. `qmldbg_server.dll` reads the configuration keys `fileName`, `portFrom`, `hostAddress`, `block` and `services:`.
6. `qmlprofiler.exe` (`C:\Qt\6.11.2\msvc2022_64\bin`, strings read from the binary): `--attach <hostname>` ("instead of starting it locally"), "Connect to the TCP port <port>. The default is 3768.", `--include`/`--exclude` features (pixmapcache found), `--interactive` (commands `r`/`record`, `o [file]`/`output [file]`, ...), and when it starts the program itself it passes `-qmljsdebugger=%1:%2,block,services:CanvasFrameRate...` and holds a `QLocalServer`. So qmlprofiler can use a local socket only when it starts the program; attaching to a running program is TCP only (inferred from the strings, unverified by a run).
7. Engines join the debug server when they are made: `QJSEnginePrivate::addToDebugServer` (`private/qjsengine_p.h:48`) is called from the engine's constructor (from Qt knowledge). A server started after `engine_create` (`N/ui_shim/src/app.cpp:231`) would not see our one engine unless the private `QQmlDebugConnector::addEngine` (`private/qqmldebugconnector_p.h:70`) is called. Not tested.
8. The program builds Qt's argument list itself: `QtApplication::create(&self.argv, ...)` (`N/app/src/shell/program.rs:417`) into `app_create` (`app.cpp:84-101`, `new QApplication(g_argc, g_argv)`). The program therefore decides whether Qt ever sees `-qmljsdebugger`. The engine is made later in `make_engine` (`program.rs:260-268`, called at :487), after `set_qt_environment()` (:275, called at :416).
9. The program already sets Qt logging rules at run time: `QLoggingCategory::setFilterRules("qt.qml.binding.removal.info=true")` (`app.cpp:126`). `setFilterRules` replaces the earlier rule set (Qt knowledge, unverified), so any new rules must include this one. `Qt6Core.dll` logs `Loading logging rules set by QLoggingCategory::setFilterRules ...`.
10. `Qt6Core.dll` exports `qtHookData` (symbol `?qtHookData@@3PA_KA`); `private/qhooks_p.h:32-33` has `AddQObject = 3`, `RemoveQObject = 4` (the object-creation hooks GammaRay uses).
11. `Qt6Qml.dll` has `qt.qml.gc.statistics` and the banner `========== GC ==========`; `Qt6Quick.dll` has `qt.scenegraph.leaks` and `leaked pixmap: refCount`.
12. `program.restart {save?, discard?}` exists (13 S61; `N/app/src/shell/ctl_calls.rs:376-387`), refused in test mode. The Debug menu exists (`qml/main_commands.js:176-186`: Live Log Reader, Tracing, Save Window State).
13. Spec numbers: 01 ends at S213, 13 at S130 (`CHECK.md` fact 10); the Memory plan claims 01 S214 and 13 S131; the toolbox plan claims 01 S215-S218 and 13 S132-S143. This plan starts at **01 S219** and **13 S144**.

## 2. Layer A: in the program

### A1. The QML debug server, every service, controlled. Recommended now.

**What each service allows, and its risk while on** (roles from Qt knowledge unless a DLL string is cited):

| Service (key; plugin in `app\qmltooling`) | What a connected client can do | Risk while on | Memory question |
|---|---|---|---|
| JavaScript debugger (`V8Debugger`; qmldbg_debugger) | breakpoints, stepping, read variables, evaluate any JavaScript in the program | runs code with the program's rights (profiles, files, outputs), bypassing the control API's confirm gates; a breakpoint stops the window thread (a "freeze" to the watchdog) | Modules, Pictures: read the size of a live list (e.g. `DevicePhotoHost.qml:57` nodes) |
| Engine debugger (`QmlDebugger`; qmldbg_debugger) | lists contexts and objects, reads and sets properties, sets bindings | changes program state live; can run code through bindings | Stays, Modules: which objects exist and who holds them |
| Inspector (`QmlInspector`; qmldbg_inspector) | select an item on screen, show it in the client's tree | shows only; with the engine debugger it edits | Modules: which item is which page |
| Profiler (`CanvasFrameRate` + `EngineControl`; qmldbg_profiler) | records compiling, creating, binding, signals, JavaScript, memory (JavaScript heap), pixmap cache, debug messages | read only, but the trace holds file names and message text; recording uses memory in the program until sent (unmeasured) | Modules (creating per file), Pictures (pixmap sizes), Stays (heap over time), Speed |
| Scene graph profiler (qmldbg_quickprofiler) | render loop, texture upload, glyph and animation timings | read only | Device, Speed |
| Messages (`DebugMessages`; qmldbg_messages) | receives qDebug and qWarning text | log text leaves the program; a second consumer beside our handler (`app.cpp:66-80`) | none directly |
| Native debugger (`NativeQmlDebugger`; qmldbg_nativedebugger, qmldbg_native) | lets a C++ debugger step QML and evaluate | as the JavaScript debugger | Extra (with WinDbg or Qt Creator) |
| Preview (`QmlPreview`; qmldbg_preview) | the client sends QML files and the program loads them in place of ours | runs any QML the client sends | Pictures: try a `sourceSize` cap live and measure it without a build |
| Event replay (`EventReplay`; qmldbg_quickeventreplay) | replays recorded mouse and key input | can press any button, as the user can | Stays: repeat an open-and-close sequence |
| Transports: server, tcp, local | the connection itself | the QML debug protocol has no password (Qt knowledge, unverified): any local process can connect while it is on | none |

**Controls (the user's decision, made concrete).**
1. **Off by default, zero cost when off.** `enableDebugging` is called only when the program was started with the flag below. With no call, Qt refuses `-qmljsdebugger` (fact 2), creates no connector and (Qt knowledge, unverified) loads no `qmldbg_*.dll`; the Memory plan's module list can prove the last point (a test: no `qmldbg_` module loaded after a normal start).
2. **Must `enableDebugging` run at every start? No.** If it did, the cost would be one atomic store (fact 3) and no server, but Qt would then honour a `-qmljsdebugger=port:N` argument from any shortcut, and without a host Qt listens on every network interface (Qt knowledge, unverified). So: call it only with our flag, and drop any `-qmljsdebugger` from the argument list given to Qt unless our flag asks for it (fact 8 makes that a one-line filter). Qt's own warning text (fact 2) is kept on (`printWarning = true`) so qt.log always says it.
3. **Started on request.** Three ways, all landing in the same shim function before `engine_create`:
   - start flag `--qml-debug[=SET]` with `--qml-debug-transport=tcp|local:NAME` (default tcp); SET is `all` (default, the user's "no handicap") or a comma list of `debugger`, `inspector`, `profiler`, `native`, `preview`, `messages`, `eventreplay` (mapped to Qt's `*Services()` lists and named keys, `setServices`);
   - control API `qml.debug.start {services?, transport?, save?, discard?}`: a `program.restart` (S61's checks for unsaved work apply) whose next start gets the flag; refused in test mode like S61 (a test copy gets the flag from whoever starts it);
   - later, a Debug menu item "QML Debug Server…" (picture first, image-first rule).
   Because of fact 7, the server is a start-time choice: "on request" means a restart. That loses the running state, which matters for the Extra question; item A1b below is the no-restart experiment.
4. **Local only.** TCP binds `hostAddress = 127.0.0.1` (a fixed value; any other host is refused). The port is picked at start: the Rust side binds port 0 on 127.0.0.1, reads the port the system gave, closes it and passes it on (a short race, retried up to 3 times if `startTcpDebugServer` returns false). Local socket: the program connects out to a pipe name made random per start (`gremlin-qmldbg-<random>`), so another process cannot guess and squat it. Never `WaitForClient` through the API or menu (an unbounded wait at start breaks the bounded-wait rule); only the tools wrapper's launch mode uses `block` on a test copy under a hard time limit.
5. **Shown while on.** At start: a Warning line in the Live Log and system.log, "QML debug server on: services <list>, 127.0.0.1:<port> (or local socket <name>), asked by <command line | control API caller | menu>"; Qt's own warning in qt.log; `state` and `qml.debug.status` answer it; a line in the main window (place and look need a picture first); the toolbox plan's doctor (Batch B) gets the check "QML debug server: on" and treats Qt's warning as expected noise while on.
6. **Ended at exit, never remembered.** Nothing is saved in `configuration.json`; the socket closes with the process; `qml.debug.stop` is `program.restart` without the flag (Qt has no public stop).
7. **One log line per start and per stop** with who asked (the API log already names callers, 13 S8).

**Transport choice (differs from the brief's preference, with the reason).** The brief preferred the program connecting out to a named local socket. Fact 5 shows that this needs a client already listening; fact 6 shows qmlprofiler listens only when it starts the program itself, and attaching to a running program is TCP only (Qt Creator's attach is TCP too, Qt knowledge, unverified). So: **TCP on 127.0.0.1 for `qml.debug.start` and for attaching to a running copy; the local socket when a tool starts the copy itself** (the wrapper's launch mode, Qt Creator's run mode). Both stay available on the flag (question 2).

**How it is used (memory example).** 1) `gremlin-ctl call qml.debug.start '{"services":"profiler"}'` on a test copy started with `--qml-debug` (or on the user's copy, with the user's OK). 2) `qml.debug.status` answers `127.0.0.1:52431`. 3) `python tools/qml_profile.py attach --port 52431 --preset memory --seconds 90 --out E:\...\editor.qtd` (B1). 4) `window.open` the Device Mapping Editor, wait, close it. 5) `python tools/qtd_summary.py E:\...\editor.qtd` (B2) prints pictures by decoded size and creation cost per QML file. 6) `program.restart` (no flag): off.

**Files.** New `N/ui_shim/src/qml_debug.cpp` and its bridge (C++, `qml_debug_start(services, transport, port_or_name) -> ok`); `N/app/src/main.rs` and the command-line reader (Rust, the flag and the `-qmljsdebugger` filter); `N/app/src/shell/program.rs` (call before `engine_create` in `make_engine`, :260); new `N/app/src/shell/ctl_calls/qml_debug_calls.rs` (Rust, `qml.debug.status`, `qml.debug.start`), its registration in `ctl_calls.rs`; `program_calls.rs` (restart carries next-start flags, shared with A2.2); `qml/Main.qml` line (after the picture). The `qmltooling` folder is already deployed (fact 4); the deploy step must keep it (check `tools/deploy_batch.py`, unverified).
**Spec.** 01 **S219** "The program can run Qt's QML debug server with all its services or a named set; it is off by default and never remembered, starts only with `--qml-debug` or `qml.debug.start` (a restart), listens only on 127.0.0.1 at a port picked at start or connects out to a local socket named for that start, says so in the Live Log, system.log and the main window while on, and ends with the program; Qt's `-qmljsdebugger` is ignored without `--qml-debug`." 13 **S144** "`qml.debug.status` (R) answers whether the server is on, its services, address and who asked; `qml.debug.start {services?, transport?, save?, discard?}` (W, C) restarts the program with the server on, as `program.restart` (S61), refused in test mode."
**Tests that fail without it.** A start without the flag never calls the shim and drops `-qmljsdebugger` from Qt's arguments; with the flag the shim gets the services and 127.0.0.1; `qml.debug.start` in test mode is `refused`; an off-screen Qt test (assert offscreen first) starts the TCP server on a free port and a socket connects to 127.0.0.1 only.
**Effort.** 10-16 min (timings.md: agent fix / feature / docs, Opus new feature; C++ and Rust).

### A1b. No-restart start (experiment). Later.
`enableDebugging(false)` at every start plus the argument filter; on request, `startDebugConnector` then the private `QQmlDebugConnector::instance()->addEngine(engine)` on the window thread (fact 7). Answers Extra on the user's long-running copy without losing its state. Unverified: which services work for code and objects made before the start (the profiler and messages likely; debugger breakpoints in already compiled functions and inspector source places likely not). Risk: private Qt header (one file may break on a Qt upgrade, like the Memory plan's script-heap part). Effort: Opus new feature 10-16 min plus a live test (no timing data; rough guess 10 min).

### A2. Other in-program switches

| # | Switch | Run time or start only | Answers | Cost off / on | Verdict |
|---|---|---|---|---|---|
| A2.1 | **Qt categories row** in Trace with two ticks: Memory (`qt.qml.gc.statistics`, `qt.qml.gc.allocatorStats`, `qt.scenegraph.leaks`, `qt.rhi.vma`, `qt.qml.diskcache`, `qt.quick.itemview.lifecycle`, `qt.qml.delegatemodel.recycling`) and Speed (`qt.scenegraph.time.*`, `qt.qml.propertybinding`); plus `qt.categories {rules?}` for any category by text | run time (`setFilterRules`, fact 9) | Stays and Extra (heap size at each collection), Device (leaked scene-graph nodes and textures at exit), Speed | off: zero (rules back to the program's own); on: Qt writes into qt.log, which has a 5 MB session cap (`qt_log.rs:30-45`), so verbose rules end early: the row line says when the cap was hit | now |
| A2.2 | **Restart with Qt switches**: `program.restart {qt_env?, qml_debug?}` and start flag `--qt-env NAME=VALUE`, for the next start only, from an allow-list of names verified in `QT-KNOBS.md`: `QSG_RENDER_LOOP`, `QSG_NO_DEPTH_BUFFER`, `QSG_NO_STENCIL_BUFFER`, `QSG_SAMPLES`, `QSG_INFO`, `QSG_VISUALIZE`, `QSG_RENDERER_DEBUG`, `QSG_RHI_PROFILE`, `QSG_ATLAS_*`, `QT_D3D_NO_SUBALLOC`, `QT_D3D_NO_VBLANK_THREAD`, `QT_RHI_LEAK_CHECK`, `QML_DISABLE_DISK_CACHE`, `QML_FORCE_DISK_CACHE`, `QML_SHOW_UNIT_STATS`, `QV4_MM_AGGRESSIVE_GC`, `QV4_GC_TIMELIMIT`, `QV4_FORCE_INTERPRETER` | start only (environment), so through a restart; never saved | Device (render loop basic, no depth or stencil buffer, no sub-allocation: per-window cost), Stays (aggressive collection: still growing means truly held; RHI leak check at exit), Speed (disk cache) | off: zero; on: as each switch; shown like A1 (Live Log Warning naming each switch and who asked) | now |
| A2.3 | **QML object census**: `qml.objects {mark?, since?, top?}` and a fourth tick "QML objects" on the Memory row. While on, Qt's object hooks (fact 10) keep a set of objects made since the mark; the answer groups live objects by type name (QML types show as `<File>_QMLTYPE_<n>`, Qt knowledge, unverified) with counts made, ended and alive; objects owned by other threads are counted without reading their type (thread safety). Chains any earlier hook (GammaRay) and refuses if the hook version differs | run time (from the mark on; a start flag `--qml-census` for counts from the start) | Stays (types still alive after N open-and-close rounds: the leak finder), Modules (objects per type while the modules pages are drawn) | off: zero (Qt already checks the empty hook); on: one locked set insert per object made or ended (unmeasured; written on the line) | now |
| A2.4 | Per-type top 10 counts added to the Memory plan's Tier 2 window walk (`ui/src/memory_walk.cpp`) | run time | Modules, per window | as Tier 2 | now if Batch A has not started; else with A2.3 |
| A2.5 | JavaScript heap and collection timing: no new code. Tick A2.1 Memory, then `perf.memory {release: true}` (Memory plan E7) runs the collection; the `========== GC ==========` lines (fact 11) give the heap before and after | run time | Stays, Extra | none | now (a recipe in Help and the tools README) |
| A2.6 | Component cache: trim is already in the release (`window_trace.cpp:116-125`, S199, and E7); a `clearComponentCache` call would reload components in use for no measuring gain | n/a | none | n/a | not |
| A2.7 | Per-window `QRhi::statistics()` in Tier 2 (graphics memory by allocator; for D3D11 the fields may be empty, Qt knowledge, unverified) | run time | Device | small | later, after one read shows numbers |
| A2.8 | Compiled QML: `QML_FORCE_DISK_CACHE` as an A2.2 experiment now; building with `qmlcachegen` (ahead-of-time) is a build change, a separate decision | start / build | Speed, maybe Extra | n/a | experiment now; build change later |

**Files.** A2.1: the Trace row's seven plumbing places (`OPTIONS.md:41`, after Batch A merges them) and `app.cpp:126` (rules composed in one shim function); A2.2: `program_calls.rs`, the command-line reader, `set_qt_environment` (`program.rs:275`) or the restart's child environment (how the restart starts the new process is unverified); A2.3: new `N/ui/src/qml_census.cpp` + bridge (C++, links `Qt6::CorePrivate` for `qhooks_p.h`), new `ctl_calls/qml_objects_calls.rs`.
**Spec.** 01 **S220** "The Trace tab has a Qt categories row, unticked by default, with Memory and Speed ticks; ticked, Qt writes those categories into qt.log within its caps; unticked, only the program's own rule stays." 01 **S221** "The Memory row has a QML objects tick: while ticked, objects made and ended are counted by type from the mark, and each window close writes the types with more alive than at the mark." 13 **S145** "`qt.categories {rules?}` reads or sets Qt logging rules, always keeping the program's own." 13 **S146** "`program.restart` takes `qt_env` (allow-listed names) and `qml_debug` for the next start only; each is logged with who asked and never saved" (plus one clause in S61). 13 **S147** "`qml.objects {mark?, since?, top?}` keeps a mark and answers live objects by type made since it."
**Effort.** A2.1 3-8 min (agent feature); A2.2 3-8 min (agent feature); A2.3 10-16 min (Opus new feature, C++); A2.4 1-4 min (with MEM-WALK).

## 3. Layer B: tools in `tools/` (Python, standard library, no program code)

**B1. `tools/qml_profile.py`: qmlprofiler wrapper. Now.**
- Modes: `attach --port N` (TCP, a running copy with A1 on: `qmlprofiler --attach 127.0.0.1 --port N --interactive`, driven through its `r` and `o` commands, fact 6) and `launch --test-home DIR` (starts a test copy through the toolbox plan's `tools/test_copy.py` with `--qml-debug=profiler` so the program honours qmlprofiler's `-qmljsdebugger=...,block`; catches start-up compiling and creating).
- Presets: `memory` = memory, pixmapcache, creating, compiling; `speed` = javascript, binding, handlingsignal, scenegraph, animations, painting; `all`. Hard time limit (`--seconds`, default 120), then output and quit; on a timeout the copy is ended (bounded waits).
- Answers: Modules, Pictures, Stays, Speed. Risk: low; test copies by default, the user's copy only with the user's OK.
- Effort: 3-8 min (agent feature).

**B2. `tools/qtd_summary.py`: reads a `.qtd` trace without Qt Creator. Now.**
- Prints: top bindings and signal handlers by total time and count; creation cost per QML file (count, total and self time); compile cost per file; the pixmap cache (each picture, width x height, decoded bytes as width x height x 4, load count, largest first, total); the JavaScript heap over time (used and allocated per second); `--diff a.qtd b.qtd` for before and after a fix; `--json` for agents.
- The `.qtd` layout (an XML file of event types and ranges) is from Qt knowledge, unverified: the agent's first step is to check the parser against a real trace from B1, so B2 waits for one B1 run.
- Answers: Modules (which files create most, and how often), Pictures, Stays, Speed. Effort: 3-8 min (agent feature); the first real-trace check: no timing data; rough guess 5 min.

**B3. `tools/qml_leak_check.py`: open and close each window N times, compare. Now.**
- Steps (control API only): `qml.objects {mark}` (A2.3) and `perf.memory {mark}` (Memory plan E4, or the toolbox's shared snapshot owner); for each window in `windows.list`, N rounds of `window.open` / `window.close`; a 30 s settle (`README.md` section 2); `perf.memory {release: true}`; then `qml.objects {since}` and `perf.memory {compare}`. Report per window: types with alive > 0 since the mark, MiB that stayed, and whether it grows per round (a real leak) or stays flat (a one-time cache).
- Builds on the Memory plan's E2 (`tools/memory_parts.py` rewired) and the toolbox's `tools/test_copy.py`; runs only on a test copy (the data-folder safety fix first). Load-test announcement rule applies.
- Answers: Stays, Modules. Effort: 3-8 min (agent feature).

**B4. Experiment matrix: `tools/memory_parts.py --qt-env NAME=VALUE` (repeatable). Now.**
- Runs the same steps per switch set from A2.2's allow-list against a baseline and prints one table (private MiB, private RAM, threads, graphics memory per card per step). First table: `QSG_RENDER_LOOP=basic`, `QSG_NO_DEPTH_BUFFER=1` with `QSG_NO_STENCIL_BUFFER=1`, `QT_D3D_NO_SUBALLOC=1`, `QML_FORCE_DISK_CACHE=1`, against today's default (the audit already measured software, OpenGL, D3D12, Vulkan: not repeated).
- An option on the existing tool, not a new tool (Memory plan E2 owns the file, so it follows Batch A). Answers: Device, Speed. Effort: 3-8 min (agent feature).

**B5. Recipes, no code: `qmlpreview.exe` and WinDbg. Now (Help and tools README text).**
- `qmlpreview.exe` (installed) with A1's preview service on a test copy: change a picture's `sourceSize` in a copy of the QML file, see it live, read `perf.memory` before and after: the Pictures saving measured before any build.
- WinDbg (installed, `WinDbgX.exe`): a dump of a test copy (toolbox `program.dump` or Task Manager), then `!address -summary` and `!heap -s` for the Extra question's split into heap, mapped and image. Effort: inside the docs agent.

**B6. Not recommended.** `qml.exe` / `qmlscene.exe` to load one page alone: our pages need the program's singletons and back-end objects, so most will not load alone; the census and the profiler answer the same per file. `qmlaotstats` / `qmlcachegen`: only with the A2.8 build decision (later).

## 4. Layer C: outside kit (downloads need the user's yes, one by one; installs go on E:, never C:)

Install sizes and licences are from knowledge, unverified (no web tools used). Installed status is from `EXTERNAL.md`.

| Tool | Installed | Question it answers | How it is used | Needs the program changed | Size, licence | Verdict |
|---|---|---|---|---|---|---|
| Qt Creator | no | Modules, Pictures, Stays, Speed (profiler timeline, flame graph, memory and pixmap views); the only client here for the debugger, engine debugger and inspector services | Debug › "Attach to QML port" 127.0.0.1:<port> from `qml.debug.status`; or open a B1 `.qtd` | yes: A1 (it is the client of every service) | about 1-2 GB installed with its tools; GPL or commercial | **now**: without it the debugger and inspector the user asked for have no client |
| RenderDoc | no | Device: every texture, render target and swap-chain buffer per window with sizes; whether two windows hold copies of the same pictures | launch a test copy under it (or inject), capture a frame per window, Resource Inspector | no; it injects DLLs, so test copies only | about 100-200 MB; MIT | **now** |
| VMMap and RAMMap (Sysinternals) | no | Extra, Device: private, mapped, image and driver memory of one process; system-wide use | snapshot a test copy; the user's copy only with the user's OK (`README.md` option E: Get-Process only) | no | about 2 MB each; Sysinternals licence (free) | **now** (small; cross-checks the Memory plan's Tier 3 first numbers) |
| WinDbg | yes | Extra | B5 recipe | no | installed | **now** (recipe only) |
| Windows Performance Recorder (WPR) + Analyzer (WPA) | WPR yes, WPA no | Extra, Stays: heap and VirtualAlloc with call stacks; graphics memory events | `wpr -start Heap -start VirtualAllocation` on a test copy, steps, `wpr -stop`; open in WPA | no | WPA with the Windows ADK, a few hundred MB; free | later |
| UMDH + GFlags (Debugging Tools for Windows) | no | Stays, Extra: Win32 heap growth by call stack between two snapshots | `gflags /i gremlin_app.exe +ust` (a registry setting per program: a system setting, needs the user's yes, undone with `-ust`), two `umdh -p:<pid>` snapshots, a diff | no; test copy only (slows it) | with the Windows SDK; free | later |
| GammaRay | no | Modules, Stays: live object tree, scene graph and textures | injects into a test copy | no; injection; a build matching Qt 6.11.2 and MSVC 2022 may be needed (unverified) | GPL or commercial | not now: A1's inspector, A2.3's census and RenderDoc cover it; revisit if they fall short |
| NVIDIA Nsight Graphics | no | Device | as RenderDoc | no | free (NVIDIA licence) | not: overlaps RenderDoc |
| PIX on Windows | no | none | Direct3D 12 only | n/a | free | not: our program draws with D3D11 |
| Visual Studio Community (Diagnostic Tools) | no (Build Tools only) | Stays, Extra (native heap snapshots) | debug under Visual Studio | no | several GB; free for individuals | not now: UMDH and WPA cover it |

## 5. Which tool answers which question

| Question | First tool | Then |
|---|---|---|
| Device | B4 matrix (render loop, buffers, sub-allocation), A2.1 Memory tick at exit (leaked nodes and textures) | RenderDoc per window; Memory plan Tier 2 (own device or shared) |
| Modules | B1 + B2 (creating and compiling per file while Home draws the 16 modules), A2.3 census | Qt Creator inspector; A2.4 per-window types |
| Pictures | B1 + B2 pixmap list (decoded size per picture) | B5 `qmlpreview` try-out of a `sourceSize` cap; the Memory plan's Tier 2 picture lines |
| Extra | the Memory plan's Tier 1 and 3 on the user's copy; A2.1 heap lines | VMMap or WinDbg split; A1b if the state must be kept |
| Stays | B3 leak check (A2.3 + `perf.memory`) | A2.2 `QV4_MM_AGGRESSIVE_GC` and `QT_RHI_LEAK_CHECK`; UMDH later |
| Speed | B1 speed preset + B2; A2.1 Speed tick; A2.2 `QSG_VISUALIZE` | toolbox rank 17 Redraws row; A2.8 disk cache |

## 6. Recommended QML tooling bundle

**Now (one batch, "Batch Q"):** A1 (debug server with every service: start flag, `qml.debug.start` and `qml.debug.status`, TCP 127.0.0.1 with a picked port and the local socket for tools that start the copy, log lines, `state` field; the main-window line once its picture is approved), A2.1 (Qt categories row and `qt.categories`), A2.2 (restart with allow-listed Qt switches), A2.3 (object census `qml.objects` and the QML objects tick), A2.5 (recipe), B1, B2, B3, B4, B5 (recipes), and the downloads Qt Creator, RenderDoc and VMMap/RAMMap, each on the user's yes.
**Later:** A1b no-restart start, the Debug menu item (picture first), A2.4 if Batch A has started, A2.7, A2.8's build change, WPA, UMDH and GFlags.
**Not:** A2.6, `qml.exe`/`qmlscene` page-alone, GammaRay for now, Nsight, PIX, Visual Studio.

**How it fits with Batch A (Memory row, 10 agents) and Batch B (toolbox, 10 agents).** Batch A is at the 10-agent cap and holds the files Batch Q needs (the Trace row plumbing in MEM-CORE and MEM-ROW, `memory_parts.py` in MEM-DOCS, the `perf.memory` mark and release in MEM-API), and B3 calls `perf.memory` and `test_copy.py`. So Batch Q follows Batch A. It can run before or beside Batch B: their files do not overlap except `ctl_calls.rs` registration (one owner, the lead routes) and the doctor check "QML debug server: on", which Batch B's doctor agent adds.

**Split for Batch Q (contract first, one owner per file; to be shown again as the split table before any spawn):**

| Agent | Files | Job | Effort (timings.md kind) |
|---|---|---|---|
| Q-DBG (Opus) | `ui_shim/src/qml_debug.cpp` + bridge, command-line reader, `program.rs`, `program_calls.rs`, new `ctl_calls/qml_debug_calls.rs`, `ctl_calls.rs` registration | A1 and A2.2 (same restart path) | 10-16 min (Opus new feature) |
| Q-CENSUS (Opus) | new `ui/src/qml_census.cpp` + bridge, new `ctl_calls/qml_objects_calls.rs`, off-screen test | A2.3 (registration line through Q-DBG's file, routed by the lead) | 10-16 min (Opus new feature) |
| Q-CAT | the seven Trace plumbing places (after Batch A), `app.cpp:126` rules function, `LiveLogTrace.qml` | A2.1 and the QML objects tick's row part | 3-8 min (agent feature) |
| Q-PROF (Python) | `tools/qml_profile.py`, `tools/qtd_summary.py` | B1, B2 | 3-8 min (agent feature) |
| Q-LEAK (Python) | `tools/qml_leak_check.py`, `tools/memory_parts.py` option | B3, B4 | 3-8 min (agent feature) |
| Q-DOCS | 01 and 13 pages, 14 map rows, `qml/help/tools.js`, `claude/control-api-reference.md`, tools README recipes (B5, outside kit) | spec, map, Help | 3-8 min (agent docs) |

Contract: `qml_debug_start(services: &[&str], transport: Tcp{port} | Local{name}) -> bool`; `qml.debug.status` answer {on, services, transport, address, asked_by, since}; `qt.categories` answer {rules, program_rules, capped}; `qml.objects` answer {mark, since_ms, types: [{type, made, ended, alive}], other_threads}; `--qt-env` allow-list as one shared constant in the command-line reader.

**Total effort** (sums of `claude/timings.md` Rules of thumb steps): agents in parallel 10-16 min (two Opus long poles, line 11) + merge about 4 min and compile check about 4 min (line 16) + 0-2 compile fixes at 5-20 min each (line 16) + end build and checks about 20 min and dev install 2-5 min (as `OPTIONS.md:166` counts them) = **about 40-90 min**, about 45 min with no compile fix. Then a live check (start a test copy with `--qml-debug`, one B1 recording, B2 on it, one B3 round): no timing data; rough guess 10-15 min. Downloads and installs (user action): no timing data; rough guess 10-20 min each for Qt Creator and RenderDoc, 1-2 min for VMMap.

## 7. Open questions for the user

1. **How should the QML debug server start on request?**
   Qt joins our one QML engine to the server only when the engine is made (fact 7), so a server started later sees nothing without a private Qt call.
   - a) At start only: the `--qml-debug` flag, and `qml.debug.start` restarts the program with it (public Qt calls only; the running state is lost, so the user's long-running copy restarts); try the no-restart start (A1b) later as an experiment (recommended).
   - b) At start only, and never the private no-restart route.
   - c) Build the no-restart start now (private Qt header, may break on a Qt upgrade; which services work for objects made before is unverified).

2. **Which connection should `qml.debug.start` use?**
   The local socket needs a tool already listening, and qmlprofiler listens only when it starts the program itself (fact 6).
   - a) TCP on 127.0.0.1 at a port picked at start for `qml.debug.start` and attaching; the local socket (a random name per start) when a tool starts the copy itself (recommended: works with qmlprofiler and Qt Creator attach).
   - b) The local socket only (attaching to a running copy then needs our own listener or Qt Creator's run mode).
   - c) TCP only.

3. **Which services when none is named?**
   - a) All of them, as the user decided ("no handicap"), with named sets available (profiler, debugger, inspector, native, preview, messages, event replay) (recommended). Note: while any service is loaded, Qt keeps extra debug data per object (Qt knowledge, unverified), so memory figures taken with "all" should be compared against a "profiler" run.
   - b) The profiler set by default; "all" only when named.

4. **How should "on" be shown?**
   - a) Live Log and system.log Warning lines, Qt's own warning in qt.log, `state` and `qml.debug.status`, the doctor check (Batch B), and a line in the main window once its picture is approved (recommended).
   - b) Log lines and the API only; no window line.

5. **Should the QML object census (A2.3) be built?**
   It uses Qt's object hooks from a private header (the same hooks GammaRay uses), checked against the hook version at run time.
   - a) Yes, from a mark on request, plus a `--qml-census` start flag for counts from the start (recommended: the only tool that says which QML types stay alive after closing).
   - b) No; use the profiler's "creating" events only (made, but not ended).
   - c) Yes, but always on from every start (a small cost on every object made).

6. **Which Qt switches may a restart carry?**
   - a) Only the allow-list in A2.2, for the next start only, logged and shown (recommended: any name would let a caller load foreign code through Qt's plugin paths).
   - b) Any environment variable name.
   - c) None: Qt switches only as start flags on test copies.

7. **How should Qt logging categories be switched?**
   - a) A Qt categories row with Memory and Speed ticks, plus `qt.categories` for any rules by text, written into qt.log within its caps (recommended).
   - b) `qt.categories` only, no row.
   - c) Leave them out.

8. **Which outside tools should be downloaded now (each still asked one by one, installed on E:)?**
   - a) Qt Creator, RenderDoc and VMMap/RAMMap (recommended: Qt Creator is the only client for the debugger and inspector; RenderDoc answers the per-window device cost; VMMap is 2 MB).
   - b) Qt Creator only.
   - c) None until the in-program tools have been used.

9. **When should Batch Q run?**
   - a) Right after Batch A, before or beside Batch B (recommended: it needs Batch A's row plumbing, `perf.memory` and `test_copy.py`; it shares no files with Batch B except one registration file the lead routes).
   - b) Inside Batch B (over the 10-agent cap, so something moves out).
   - c) After Batch B.
