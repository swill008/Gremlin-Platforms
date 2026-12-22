# QML-CHECK: skeptic review of QML-TOOLSET.md (Q-SKEPTIC, 2026-12-22)

Read-only review, 04:45 to 04:53. Paths are in `E:\RustBuild\wt\act-stage2` unless absolute. "Deploy" = `E:\RustBuild\act-stage2-deploy\app`; "Qt bin" = `C:\Qt\6.11.2\msvc2022_64\bin`. Strings were read from the binaries with a byte search (ASCII and UTF-16); nothing was run, built, installed or downloaded. "Qt knowledge" means remembered Qt source or documentation, not checked tonight (unverified).

## 1. New facts checked tonight (they change some items)

| # | Fact | Evidence |
|---|---|---|
| K1 | Qt itself warns against loading the JavaScript debugger with the profiler: it "will force any V4 engines to use the JavaScript interpreter rather than the JIT" (just-in-time compiler), and "some debug services interact badly with others". With no `services:` list, Qt loads every service it finds. | `Deploy\qmltooling\qmldbg_server.dll`, help strings beginning `"services:" can be used...` and `If no "services" argument is given...` |
| K2 | A host address Qt cannot parse silently opens the server to every network address. | `Deploy\qmltooling\qmldbg_tcp.dll`: `QML Debugger: Incorrect host address provided. So accepting connections from any host.` |
| K3 | Qt's TCP server accepts a port range and prints the port it bound. | `qmldbg_tcp.dll`: `Unable to listen to ports %d - %d.`, `Waiting for connection on port %d...`; `qmldbg_server.dll`: format `-qmljsdebugger=[file:<file>|port:<port_from>][,<port_to>][,host:<ip address>][,block][,services:...]` |
| K4 | `qmlpreview.exe` only starts the program itself, over a local socket, blocking: it has no attach mode. | `Qt bin\qmlpreview.exe`: `-qmljsdebugger=file:%1,block,services:QmlPreview` |
| K5 | `qmlprofiler.exe` passes its own argument when it starts the program, and refuses `--attach` together with a program to start. | `qmlprofiler.exe`: `-qmljsdebugger=%1:%2,block,services:CanvasFrameRate`, `--attach cannot be used when starting an executable.` |
| K6 | `qmldbg_native.dll` is a connector (a transport with no socket), not only a service: it holds `QQmlNativeDebugConnector` and imports `IsDebuggerPresent`. | `Deploy\qmltooling\qmldbg_native.dll` class names and imports |
| K7 | The preview service installs a file-engine handler inside the program. | `qmldbg_preview.dll`: `QQmlPreviewFileEngineHandler`, `QQmlPreviewFileEngine`, `QQmlPreviewFileLoader` |
| K8 | **The program already uses Qt's QML disk cache.** `C:\Users\Stacie\AppData\Local\H2IK\Gremlin-Platforms R2\cache\qmlcache` holds 2,503 files, newest 2026-12-22 02:57 (R1: 2,241 files). `Qt6Qml.dll` holds `/qmlcache/`, `qmlc-read`, `qmlc-write`, `QML_DISK_CACHE`. So `PROG-QML.md` section 3 ("every start re-parses and compiles") and the "Speed" row of `QML-TOOLSET.md:16` are wrong: the deploy folder has no `.qmlc` because Qt writes them to the cache folder. That "R2" is today's program is inferred from the name and the 02:57 time (unverified). | folder listing tonight; `Deploy\Qt6Qml.dll` strings |
| K9 | Tool windows are kept and shown again: `createHere` returns `_openWindows[componentSpec]` and calls `show()` (`qml/helpers.js:47-53`). Only `DialogConfigureModule` is destroyed (`qml/MainWindows.qml:129`). | source read tonight |
| K10 | `QQuickWindow` has `setPersistentGraphics`, `setPersistentSceneGraph` and `releaseResources` (`C:\Qt\6.11.2\msvc2022_64\include\QtQuick\qquickwindow.h:133,136,199`). The default is to keep graphics and the scene graph while hidden (Qt knowledge, unverified). | header |
| K11 | Object hooks: `qhooks_p.h:29-41` (`HookDataVersion = 0`, `AddQObject = 3`, `RemoveQObject = 4`, callback `void(*)(QObject*)`). Qt calls AddQObject from inside QObject's constructor and RemoveQObject from inside ~QObject (Qt knowledge, unverified), so neither can read the final type. | header |
| K12 | The watchdog only writes freeze reports with stack samples (01 S112, S113); it does not end the program (`native/crates/app/src/watchdog.rs:3-16`). A breakpoint will therefore produce freeze reports, not a kill. | source |
| K13 | `ctl_calls.rs` is 1,350 lines (cap 1,500); `program.rs` 842; `app.cpp` 440; `program_calls.rs` 242; `LiveLogTrace.qml` 900; `tools/memory_parts.py` 574. | `wc -l` tonight |
| K14 | No overlap with the other plans: `OPTIONS.md`, `IDEAS.md` and `CHECK.md` contain no `gc.statistics`, `qtHookData`, census or `QT_LOGGING_RULES` items; the only debugger mention is the old "not recommended" line `IDEAS.md:168`. Spec page 13 ends at S130 and 01 at S213, so S219-S221 and S144-S147 are free (after the two plans' claims). | grep tonight |

## 2. Verdicts

### Layer A: in the program

- **A1 debug server, every service: KEEP, with these changes.**
  1. Host is a fixed literal and is tested from outside (K2): the shim passes the constant `"127.0.0.1"`, never a value from an argument or option, and the off-screen test connects to a non-loopback address of the PC and expects a refusal (the design's test only checks that 127.0.0.1 works, `QML-TOOLSET.md:72`).
  2. Define what happens to Qt's own argument when `--qml-debug` is given (K4, K5): the design filters `-qmljsdebugger` only when our flag is absent (`:55`). With the flag, the launch tools (qmlprofiler, qmlpreview, Qt Creator) pass their own argument. Rule: with `--qml-debug` and a `-qmljsdebugger` argument, call `enableDebugging` only and let Qt's argument configure the server (never also call `startTcpDebugServer`); allow `file:` forms; a `port:` form without `host:127.0.0.1` gets that host added (K2). Without our flag the argument is dropped, as designed.
  3. Port: the bind-close-pass race (`:61`) works, but K3 gives a race-free option: hand Qt a range and read the bound port from Qt's own `Waiting for connection on port %d...` line, which already passes through our message handler (`app.cpp:66-80`). Either is acceptable; the agent picks one and says why.
  4. Add the native connector as a transport (K6): `--qml-debug-transport=native` opens no socket at all; only an attached C++ debugger can talk to it. It is the safest transport and is part of "all options available".
  5. Measuring rule (K1): the default set stays "all" (the user's decision), but every memory or speed figure is taken with the profiler set only, and every log line, `qml.debug.status` answer and tool output names the set. "All" changes what it measures (interpreter instead of JIT).
  6. Risk table additions: while the TCP server is on, any process on the PC that reaches 127.0.0.1, including another Windows user's session and low-rights processes, can connect first and gain JavaScript evaluate, which is code execution with the user's rights (Qt's protocol has no password, Qt knowledge, unverified; whether Qt accepts only one client is unverified). The preview service installs a file-engine handler in the process (K7); which paths it can substitute is unverified, so "all" also means "a client can replace files the program reads through Qt". These are accepted under the user's controls; the table should say them.
  7. Breakpoints: the watchdog writes a freeze report for each stop (K12). Add "QML debugger on" to the freeze line so these reports are not mistaken for real freezes.
  8. Register the calls from the new files' own register function (as `action_calls.rs` does from `program.rs`), not by adding to `ctl_calls.rs` (K13: 1,350 lines, and the toolbox plan adds 12 calls), per the design-for-change and file-size rules.
  9. The API start is a code-execution switch: keep it confirm-gated (the design's "(W, C)", `:71`) and refused in test mode; the doctor check comes from Batch B as designed.
- **A1b no-restart start: KEEP (later).** If it is ever built as an experiment rather than a feature, it needs a TMP-n entry (temporary-code rule).
- **A1c Debug menu item: KEEP (later, picture first).**
- **A2.1 Qt categories row: CHANGE.** A new Trace row and its ticks are a user-interface change, so the image-first rule applies (the design applies it only to the main-window line and the menu item, `:59`, `:62`). Note that `QT_LOGGING_RULES` in the environment overrides `setFilterRules` (Qt knowledge, unverified): the row should say so when that variable is set. Otherwise sound: run-time, back to the program's own rule when unticked (off means off), within qt.log's 5 MB cap.
- **A2.2 restart with Qt switches: CHANGE.** Keep the allow-list (it blocks plugin-path injection). Remove the premise that the disk cache is off (K8): `QML_FORCE_DISK_CACHE` adds nothing; keep `QML_DISABLE_DISK_CACHE` as the cold-compile comparison. Mark the switches that make the program hard to use (`QV4_MM_AGGRESSIVE_GC`, `QV4_FORCE_INTERPRETER`, `QSG_VISUALIZE`, `QSG_RENDERER_DEBUG`) as test-copy only, or have the restart's log line warn, because `program.restart` on the user's copy would come back very slow. How the restart passes the environment to the new process is still unverified.
- **A2.3 QML object census: CHANGE (important).** The type cannot be read in either hook (K11): in AddQObject the object is still a bare QObject, and in RemoveQObject the derived parts are already gone. The census must record pointers in the hook and classify them later (a queued pass on the owning thread, or at query time for objects still alive). "Ended per type" counts only objects classified before they ended; objects made and ended within one event-loop turn stay "unclassified". Group by the creating file too, through the public `qmlContext(obj)->baseUrl()`, because plain items (a `Rectangle` with no new properties) may carry the C++ class name, not `<File>_QMLTYPE_<n>` (unverified). The hook must not create QObjects or call into Qt (re-entry), and must check `HookDataVersion` (`qhooks_p.h:29`). Lock cost on the render threads is unmeasured. It remains the only tool that answers "which QML objects stay alive", so it stays in.
- **A2.4 per-type top 10 in the Tier 2 walk: KEEP.** It complements the Memory plan's per-device tag (`OPTIONS.md:89-91`), which groups by device; A2.4 groups by type.
- **A2.5 JavaScript heap recipe: KEEP.** It covers the JavaScript heap only, not graphics or native memory; the recipe should say so.
- **A2.6 clearComponentCache: KEEP as "not".**
- **A2.7 QRhi statistics: KEEP (later).**
- **A2.8 compiled QML: CHANGE.** The disk-cache experiment is moot (K8). What is left: `QML_DISABLE_DISK_CACHE` as a comparison, and the `qmlcachegen` build decision (later). The cache folder holding 2,503 files from many builds is a disk-space item, not memory.

### Layer B: tools

- **B1 qmlprofiler wrapper: KEEP, with changes.** Always pass the profiler set, never "all" (K1). Launch mode relies on A1 change 2 (qmlprofiler supplies its own `-qmljsdebugger`, K5). Claims to narrow: qmlprofiler's "memory" feature is the JavaScript heap (Qt knowledge, unverified); "creating" gives counts and times per file, not bytes; "pixmapcache" gives decoded picture sizes (Pictures: yes). So it answers Pictures, part of Modules (which files create most, not their MiB), Stays for the JavaScript heap only, and Speed; never Device.
- **B2 .qtd summary: KEEP.** The layout is unverified, and the design already makes a real trace the first step. qmlprofiler writes to standard output unless a file is named ("Save tracing data in <file>. By default the data is sent to the standard output.", `qmlprofiler.exe`), so B1 must always pass the file.
- **B3 leak check: CHANGE (important).** Because windows are kept and shown again (K9), rounds 2 to N show the same instance and measure re-showing, not making and ending. The meaningful "Stays" figure is round 1 against the baseline (the hidden window and its device stay). B3 must report round 1 apart from later rounds, say whether the window object still exists after close (from A2.3), and treat "flat after round 1" as "kept on purpose", not "no leak". `DialogConfigureModule` is the one window that is destroyed (`MainWindows.qml:129`), so it is the one true make-and-end test.
- **B4 experiment matrix: KEEP, add one row.** Add the persistent-graphics experiment (K10, see gap G1). Note that `QSG_RENDER_LOOP=basic` probably still makes one device per window (Qt knowledge, unverified): it tests threads, not the device count.
- **B5 recipes: KEEP.** qmlpreview is launch-only over a local socket with `block` (K4), so test copies only, as the design says; it needs A1 change 2.
- **B6 qml.exe and qmlscene, qmlaotstats: KEEP as "not".**

### Layer C: outside kit

- **C1 Qt Creator: KEEP (now, on the user's yes).** The only client here for the debugger and inspector. Which Creator release fits Qt 6.11.2, its size and licence are unverified.
- **C2 RenderDoc: KEEP (now, test copies only).** The only tool that lists per-window textures and swap-chain buffers (Device).
- **C3 VMMap and RAMMap: KEEP (now).** Raise its role: it is the best first tool for Extra, because it reads the user's long-running copy without a restart or injection (A1 and A2.2 both need a restart, which loses the state Extra is about).
- **C4 WinDbg: KEEP (recipe).**
- **C5 WPR and WPA: KEEP (later).**
- **C6 UMDH and GFlags: KEEP (later; the `+ust` registry setting needs the user's yes).**
- **C7 GammaRay: KEEP as "not now".** It uses the same `qtHookData` hooks as A2.3; the design's hook chaining covers running both.
- **C8 Nsight, C9 PIX, C10 Visual Studio: KEEP as "not".**

### Project rules

- Off means off for Trace rows: met (A2.1 restores the program's rule; A2.3 removes its hooks).
- No artifacts, History is configuration only, no legacy compatibility, layer rule: met. The debugger's evaluate and event replay can call back-end objects without the control API's confirm gates; that is the accepted risk of "no handicap", not a layer change in code.
- Temporary code: met, except A1b if built as an experiment (needs TMP-n).
- Files under 1,500 lines: at risk only for `ctl_calls.rs` (A1 change 8).
- Image first: not met for A2.1's row and A2.3's tick (A2.1 change).

## 3. Memory questions with no tool in the design

- **G1 Device, "can it be smaller while closed?"**: no item tries releasing a hidden window's graphics. `setPersistentGraphics(false)`, `setPersistentSceneGraph(false)` or `releaseResources()` on hide (K10) is the direct test of "what stays after a window closes" for kept windows (K9). Add it as a B4 row through a start flag (it is a property, not an environment variable, so A2.2 cannot carry it).
- **G2 Device, "can windows share one device?"**: nothing measures a shared device (`QQuickWindow::setGraphicsDevice` with `QQuickGraphicsDevice`, Qt knowledge, unverified; with the threaded loop sharing a Direct3D 11 context across render threads is unsafe, so it would pair with the basic loop). This is a design experiment, not a tool; list it as an open question for the Memory plan.
- **G3 Extra, "what exists now in the user's copy?"**: A2.3 counts only from a mark, and its start flag needs a restart. A one-shot "all objects now" count by walking `QGuiApplication::allWindows()` and the engine's root objects with their children would read the long-running copy without a restart. Tier 2's window walk may cover the visual part (`OPTIONS.md:48`); the non-visual and orphaned objects have no tool.
- **G4 JavaScript data sizes** (the `nodesJson` copies, `PROG-QML.md` section 6): only the debugger's evaluate (`JSON.stringify(x).length`) answers it, through Qt Creator. No scripted path; B1 could not see it. A small `qml.eval`-free alternative is a Trace line in the editor's session code giving each copy's length.
- **G5 Glyph caches and the texture atlas**: no tool reads them (`OPTIONS.md:79` says the glyph cache is not readable); only the A2.1 category `qt.scenegraph.text.glyphcache` and `QSG_ATLAS_OVERLAY` (A2.2, not in the allow-list) give hints. Add `QSG_ATLAS_OVERLAY` and the glyph-cache category.
- **G6 The Input Tester** has its own Qt and QML (`PROG-QML.md` section 1) and is not covered by any item.

## 4. QML tools missing from the design

- The native connector transport (K6): see A1 change 4.
- `QSG_ATLAS_OVERLAY` and `qt.scenegraph.text.glyphcache` (G5).
- `QML_IMPORT_TRACE` (`QT-KNOBS.md` section 1) for wrong-module loads: cheap, belongs in A2.2's allow-list.
- `qmllint` is installed but is a code checker, not a memory tool: correctly left out.

Start 04:45, end 04:53 (clock via `date +%H:%M`).
