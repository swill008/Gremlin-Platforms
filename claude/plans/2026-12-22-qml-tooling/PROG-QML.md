# PROG-QML: how the program uses QML (memory and debug switches)

Study by Q-PROG, 2026-12-22, read-only. Paths are under E:\RustBuild\wt\act-stage2 unless absolute. Items not checked are marked "unverified".

## 1. Engines
- There is exactly one program QML engine: `new QQmlApplicationEngine()` in `native/crates/ui_shim/src/app.cpp:231` (`engine_create`), called once from `make_engine` at `native/crates/app/src/shell/program.rs:262`. Main.qml is loaded into it by `engine_load` (`app.cpp:244-262`, call at `program.rs:499/507`).
- Other `QQmlEngine` objects are throwaway: `native/crates/ui_shim/src/window_tools.cpp:1203` and `native/crates/ui/src/profile_qml.cpp:160` (stack engines, apparently for tests/tools; unverified which run in the shipping program). The Input Tester and Device Helper are separate executables with their own Qt (`app\Gremlin Input Tester.exe`); `qml/tester/InputTester.qml:14` is a `Window`.
- The `QApplication` is created first at `app.cpp:101` (`app_create`, a `QApplication`, so Widgets is loaded too).

## 2. Windows
- Every tool window is its own top-level `QQuickWindow`. About 25 `ApplicationWindow` files (`Dialog*.qml`, e.g. `DialogHealth.qml:30`, `DialogDeviceMappingEditor.qml:17`, `DialogHelp.qml:24`, `DialogSearch.qml:32`), plus plain `Window {}` in `DeviceMapOptionsWindow.qml:21`, `PrintExportWindow.qml:21`, `ShortcutsWindow.qml:20`, `SensitivityWindow.qml:39`. The main window is `qml/Main.qml:25`.
- Creation path: `Main.qml:567 makeToolWindow` -> `MainWindows.qml:328` -> `Helpers.createHere` (`qml/helpers.js:46`) -> `_createNew` which does `Qt.createComponent(spec)` (`helpers.js:73`) then `component.createObject(null, init)` (`helpers.js:92`), so each window is a parentless object whose QML context belongs to the main window (comment `MainWindows.qml:325-327`). One instance per spec is kept in `_openWindows` and re-shown (`helpers.js:48-55`). `DialogConfigureModule` is made the same way with `comp.createObject(_root, ...)` and `win.destroy()` (`MainWindows.qml:88-129`).
- Consequence for memory (ties to M2): each of these is a QQuickWindow with its own scene graph/D3D11 device (measured in M1/M2); the engine is shared, so component compilation is shared but window graphics are not.

## 3. Compiled ahead of time or at start
- Loose files, compiled at run time. The deploy folder `E:\RustBuild\act-stage2-deploy\res\qml` has 416 `.qml` files (including subfolders), 0 `.qmlc`, 0 `.jsc` (counted with find on that one folder). `program.rs:265-266` registers `qml=<root>\qml\` as a search path and `native/crates/ui_shim/build.rs` has no `qt_add_qml_module` or `qmlcachegen` step (checked: only `cxx_qt_build` with modules Qml, Gui, Widgets, Quick, PrintSupport).
- Qt6Qml.dll in the deploy app contains the strings `QML_FORCE_DISK_CACHE` and `QML_DISABLE_DISK_CACHE` (found with a byte search), so Qt can write a disk cache for loose files if `QML_FORCE_DISK_CACHE` is set. The program never sets it (grep of `native` for these names found only a test file; unverified whether any environment sets it). Without it, every start re-parses and compiles every QML file it touches, and the compiled code stays in memory in the engine.
- Source size: 292 `.qml` and `.js` files in `qml/` (333 entries in the deploy folder's top level, 416 with subfolders and tester files), 97,125 lines in total in the source `qml` folder. Largest: `OutputModuleView.qml` 1,479 lines, `ListAppearancePanel.qml` 1,421, `DialogSearch.qml` 1,293.

## 4. Component cache and trimming
- `window_trace.cpp:116-125` `gremlin_ui_mr_release`: stops a waiting MemoryRelease, `collectGarbage()`, a Python collect shim (`gremlin_ui_mr_py_collect`), then `qml->trimComponentCache()`. It is requested by `PageLoader.qml` when a page Loader goes inactive (`PageLoader.qml:20-25`, calls `memoryRelease.request()`). Main-window pages use `PageLoader` (`MainPageHost.qml:46,121,145,169,199,221,241`). Home stays loaded while the window shows and unloads in the tray (`MainPageHost.qml:45-52`, `active: !mainWindow.trayed`).
- Tool windows are never trimmed on close by this path (unverified whether the window's destroy triggers `request()`; `_openWindows` keeps the instance, `helpers.js:48`). Not checked: whether closed windows are `destroy()`ed or only hidden.

## 5. Loaders
- 40 `Loader {` uses (e.g. `ActionNode.qml:510`, `ConfigSection.qml:90`, `DialogConfigureModule.qml:816`, `DialogSearch.qml:1257`, `DynamicItemLoader.qml:75`); asynchronous ones are few: `DevicePackExportPage.qml:61`, `DevicePackImportPage.qml:47,354`, `DeviceThumb.qml:32`, `DialogHardwareHide.qml:657`, `DynamicItemLoader.qml:83`, `LibraryDetails.qml:143`, `OutputModuleView.qml:718`. Page loaders are synchronous.

## 6. Large JavaScript data
- About 53 lines mention `*Json` properties or `JSON.parse`. The heavy ones: `DevicePhotoHost.qml:57` parses a device module's whole `nodesJson` and builds a `var` list with per-node `srcUrl`/`lookUrl` (`DevicePhotoHost.qml:51-75`); `DeviceMapEditSession.qml:36,120`, `DeviceMapOpening.qml:56`, `DeviceMapRecovery.qml:92`, `DeviceMapViewState.qml:118` and `DeviceMapLayouts.qml:114` deep-copy nodes with `JSON.parse(JSON.stringify(...))` (two or more copies of the node list while the Device Mapping Editor is open); `DialogDevicePack.qml:195,640`, `DialogHealth.qml:205`, `DialogHistory.qml:54,76,166`. Sizes are unmeasured (unverified); the editor copies are the likeliest large ones.
- Pictures: `DevicePhotoHost` builds image URLs, `adjustedPhotoUrl` writes brightness/contrast copies (`DevicePhotoHost.qml:67-72`); `sourceSize`/`cache:` were not found in `DeviceMap*.qml` (grep empty), matching M3's "pictures decoded at full size". `Main.qml:609` instantiates one `DevicePhotoHost {}` for the whole program.

## 7. Per-device QML for the 16 modules
- Home cards: `StatusPane.qml:231` `Repeater { model: _pile.members; delegate: StatusCard }` (one card per member, stacked). The ~100 MiB of module pages that appear only when drawn is not traced to a QML cause here (unverified): candidates are StatusCard delegates, `DevicePhotoHost`, the vJoy Viewer cards and `DeviceThumb` (`asynchronous: true` at `DeviceThumb.qml:32`). A trace row at Loader/delegate creation (count of objects created per type) would settle it; `qmlprofiler --record creating,compiling,memory,pixmapcache` is the existing tool for this.

## 8. Where QQmlDebuggingEnabler fits
- It must be called before the first `QQmlEngine` exists. The first engine is created in `engine_create` (`app.cpp:231`) from `program.rs:262`, after `app_create` (`app.cpp:84-101`) and after `set_qt_environment()` (`program.rs:416`, env set with `env_set` at `app.cpp:~300`). Decision point: a command-line switch or environment variable read in `make_engine`/`set_qt_environment` before `engine_create`, passed to a new shim function in `app.cpp` that does `QQmlDebuggingEnabler::enableDebugging(true)` plus `setServices(...)` and `startTcpDebugServer(port, QQmlDebuggingEnabler::DoNotWaitForClient, "127.0.0.1")` (hostName argument keeps it local). Per the verified header, enableDebugging must precede engine creation, so this is a start-time choice; "started on request" while running means the program must be started with the switch (or restart itself). Whether `startTcpDebugServer` can be called after engine creation is unverified; test it.
- Services (debugger, inspector, profiler, native, messages) are loaded from `app\qmltooling` (12 DLLs, 1.1 MB, listed in the deploy folder); they cost nothing until enabled and nothing is called today (grep for `QQmlDebuggingEnabler` in `native/crates` found no use).
- Stopping at exit: the server dies with the process; ending earlier while running is unverified.
- Control API hook: calls are registered with `api.register("name", CallSpec::new(...))` in `native/crates/app/src/shell/ctl_calls.rs` (e.g. `"qt.log"` at line 298); a `qml.debug.status` / `qml.debug.start` call fits there, calling a new `app_shim` function.
- "Shown while on": the main window already has a status area via QML; add a visible indicator driven from the same shim state (unverified location).

## 9. How Qt messages reach qt.log today
- `qInstallMessageHandler(handler)` in `app.cpp:203` (`message_handler_install`, from `app_ffi.rs:147`). `handler` (`app.cpp:66-80`) formats with `qFormatLogMessage` and forwards to two sinks: all messages to the stderr pipe/qt.log writer, and warnings/criticals/fatals with level to `window.errors`. `native/crates/app/src/shell/qt_log.rs` writes `logs/qt.log` (1,000,000-byte rollover, 5,000,000-byte session cap, 20,000 lines kept in memory for the `qt.log` call, `qt_log.rs:30-45`). Engine `warnings` are also collected during load only (`app.cpp:255`).
- The debugger "messages" service forwards the same Qt messages to a client; it adds a second consumer and does not replace the handler (unverified whether it installs its own handler; it chains the previous one in Qt source I recall, not checked here). Note the 5 MB cap: tracing with `QT_LOGGING_RULES` (e.g. `qt.qml.*=true`) would fill qt.log quickly.

## 10. Gaps for the QML tooling plan (memory first)
1. Add a QML object-count probe (instances per type via the debugger inspector or `qmlprofiler creating`), because the 100 MiB per-module cost is untraced.
2. Decide whether to build with `qmlcachegen` (AOT) or set `QML_FORCE_DISK_CACHE`; either changes memory and start time, neither is in the program today.
3. Add `sourceSize` limits for Device Mapping Editor pictures (separate fix, M3).
4. Window-level cost is the larger item: one QQuickWindow per tool window (M1/M2), not QML code.

Start 04:35, end 04:38 (clock via `date +%H:%M`).
