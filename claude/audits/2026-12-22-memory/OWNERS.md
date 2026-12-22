# Memory owners scout (B-OWNERS), 2026-12-22

Read-only scout of `E:\RustBuild\wt\act-stage2` (03:11 to 03:14). No program was started and nothing was measured on a running
copy: every "frees about" figure is an estimate and is marked **unverified**. File sizes are measured (one read of each file, no spread).
Baseline from `claude/audits/2026-12-15-rust-size-speed.md`: the user's copy 262 MB private working set / 499 MB private bytes
(2.0.2), 302 / 538 MB now; test copy off-screen 88 MB after start, 172 MB after 40 rounds (159, 166, 170, 170, 172 MB).

## 1. Pictures

**The user's pictures (measured, `E:\RustBuild\backup-2026-12-21-release\modules`, 28 picture files, 11 .png and 17 .jpg).**
Biggest side 1728 px (jpg 1728x1152 = 7.6 MB decoded as RGBA, 14 files incl. 3 in `hidhide_photos`), 1348x1380 (7.1 MB, 3 files), 1408x1408
(7.6 MB, 2 files: `vkb_evo_r\axis_xy.png`, `axis_z.png`), 1187x1447 (6.6 MB, 2 files), smaller ones 1.3-4.0 MB. File sizes are 0.03-1.0 MB, so the
disk size says nothing: decoded RGBA is 10-40 times bigger. All of them together would decode to about 150 MB (sum of width x height x 4;
unverified as a runtime figure, since only the loaded ones count). `device library\library.json` is 1,865 bytes: the library itself is no memory cost.

**Where the program decodes them (QML `Image`):**

| File:line | sourceSize | cache | Note |
|---|---|---|---|
| `qml/DeviceThumb.qml:24-35` | 80 dp | true | fine (Device Library / Home rows) |
| `qml/DialogHardwareHide.qml:651-660` | 80 dp | true | fine |
| `qml/LibraryDetails.qml:136-145` | 312 dp | default | fine |
| `qml/StatusCard.qml:251-264` | card max x devicePixelRatio | true | fine |
| `qml/DevicePackExportPage.qml:56-63`, `DevicePackImportPage.qml:43-49, 348-356` | 200-560 dp | default | fine |
| `qml/RigDrawItem.qml:421-447` (Device Mapping Editor pictures) | only when a side is over `bigSide = 4000` (line 24) | default | **none of the user's pictures are over 4000, so every one is decoded at full size** (7.1-7.6 MB each); `screenCopySize` / `screenSide` (line 25) exist but never trigger |
| `qml/VkbRigFace.qml:228-236` (VKB rig background) | none | true | full size, kept while the face lives |
| `qml/VkbRigEditor.qml:1099-1103` (`_bottomPic`, invisible, cache true) | none | true | full size, a second copy of a face picture is possible |
| `qml/DialogConfigureModule.qml:685-690` | none | default, not async | full size photo shown in a dialog |
| `qml/OutputModuleView.qml:713-718` | none | default | screen image, `PreserveAspectCrop`, async |
| `qml/Xbox360Face.qml:37-45` | none | true | program art `gfx/xbox360_two_panel.jpg` |
| `qml/ControlTree.qml:1120`, `qml/StatusPage.qml:1101-1111` | none | false on StatusPage | drag ghosts, small |
| `qml/PrintExportWindow.qml:376-395` | none | false | print preview, by design |

No QML image provider (`QQuickImageProvider`, `image://`) and no `QPixmapCache` / `QCache` setting exists in `native/` or `qml/` (Grep): pictures
are plain file URLs decoded by Qt's own pixmap cache. C++ `ui_shim/src/pictures.cpp` only reads sizes and keys through `QImageReader` (lines 252-273, no decode).

**Levers**
1. Give the full-size `Image` items a `sourceSize` capped at the shown size times the device pixel ratio, as `StatusCard.qml:262` does:
   `VkbRigFace.qml:228`, `VkbRigEditor.qml:1099`, `DialogConfigureModule.qml:685`, `OutputModuleView.qml:713`, `Xbox360Face.qml:37`.
   Frees about 5-7 MB per picture shown (a 1728x1152 picture shown in a 600x400 area decodes at 2.8 MB instead of 7.6 MB). Unverified; spec 07
   (`claude/program-map/07-device-mapping-editor.md`, S124 "Pictures at their own size", S140) and 03 (cards).
2. `RigDrawItem.qml:24` `bigSide: 4000` -> a screen-based limit (for example the editor's visible size x zoom ceiling). Spec 07 S124 says pictures
   keep their own size for print/export (`fullResolution`), so the screen copy is allowed; a change of the 4000 value is a spec decision to ask the user
   (it changes what the editor shows when zoomed in). Unverified: 14 of the user's files are 7.6 MB each, so an editor page with 4-6 pictures holds 30-45 MB.
3. `cache: true` on faces (`VkbRigFace.qml:236`, `Xbox360Face.qml:45`, `VkbRigEditor.qml:1103`) only keeps an entry in Qt's pixmap cache while
   something refers to it; whether unreferenced entries linger after unload is **unverified** (not read from Qt source here).

**Tray release (03 #44 open, 01 S87, S199).** `Main.qml:165-192` `enterTray` sets `trayed = true`; `MainPageHost.qml:51` the Home Loader is
`active: !mainWindow.trayed`, and the six configuration page loaders (lines 127-247) follow `uiState.currentRoom`. Binding pages stay while
unsaved edits (`_keepConfigInTray`). So page pictures are released through unload, then `memoryRelease` (section 2). No test measures
that the large pictures actually leave the working set (03 #44 is still open, "waits for the user"). A measurement is the first step: user's
copy or a test copy with the 28 pictures, tray in/out, working set before and after (not done here).

## 2. QML windows and the release owner

- Main window: one `Main.qml` window for the program's life; pages are `PageLoader` (`qml/PageLoader.qml:9-27`) loaders, an unload calls
  `memoryRelease.request()` (line 24). Seven loaders in `MainPageHost.qml` (Home 46, Output 121, Logical 145, OSC 169, Device Bindings 199,
  Keyboard 221, Xbox 241); only the current one is active.
- Tool windows: `qml/helpers.js:95-120` `createComponent`; a closed window is `destroy()`ed, removed from `_openWindows`, then
  `memoryRelease.request()` (line 115). No tool window is kept alive hidden (the instance table drops it). Unverified whether any window is made `visible: false` and reused: not seen.
- `DynamicItemLoader.qml:83` is `asynchronous: true`; no Loader keeps its item after `active: false` (Qt unloads the item then).
- Release owner: `native/crates/ui/src/window_trace.cpp:114-127` `gremlin_ui_mr_release`: `collectGarbage()`, `gremlin_ui_mr_py_collect()`
  (no Rust counterpart per spec), `trimComponentCache()`; debounced 1500 ms (spec 01 S199, `window_trace_model.rs:352-366`).
  It frees JavaScript heap and unused compiled components, **not** pixmap-cache entries or C++/Rust heap (unverified what `trimComponentCache` frees: Qt doc says only components with no instances).
- Tray path: `tray_host.rs:340-386` `enter` -> `window_trace.cpp:326-376`: `enterTray`, a delay (`TRAY_SETTLE_MS`), then `gremlin_ui_tray_release`:
  `mr_release`, `QQuickWindow::releaseResources()`, `gremlin_ui_trim_working_set()` (`window_trace.cpp:378-385`, `SetProcessWorkingSetSize(-1, -1)`).
  `trim_working_set` only moves pages out of the working set to the standby/page file; it lowers "working set" but **not private bytes** (commit). So
  the user's 302 MB working set vs 538 MB private bytes: the 236 MB gap is already committed memory that is not resident (paged or never touched); the trim cannot reduce private bytes. Reasoned, not measured.
- Also the trim runs only when hidden to the tray, never after a page switch or a tool window closing: `memoryRelease.request()` does not trim the working set (`mr_release` has no trim). Lever: call `gremlin_ui_trim_working_set()` after a tool window closes (cheap, lowers resident, but the pages return when touched; **unverified**, estimated tens of MB of resident set, none of private bytes).
- Spec owner: `claude/program-map/01-app-shell.md` S87, S199 (lines 503, 182, 227-228, 367) and 03 #44.

## 3. Big in-memory data

| Holder | File:line | Size | Estimate (unverified) |
|---|---|---|---|
| Qt message ring `Recent` | `app/src/shell/qt_log.rs:45` `RECENT_LINES = 20_000` (file cap 5 MB at :38) | 20,000 `String`s | 2-4 MB at 100-200 bytes a line |
| System log ring | `app/src/main.rs:265` `LOG_CAPACITY 10_000` (only the non-qt build); Qt build uses `core/src/log.rs:124` `with_capacity(min(4096))` and `core/src/log_feed.rs:43` `MAX_ENTRIES = 10_000` | 10,000 `Entry` (source + text) | 1-3 MB |
| Trace ring (Trace tab) | `core/src/trace.rs:63` `MAX_LINES = 5000`, `trace/state.rs:34` | 5000 lines | under 1 MB |
| Input Monitor | `core/src/input_monitor.rs:32` `MAX_ENTRIES = 5000` | 5000 entries | under 1 MB |
| Outputs recent | `app/src/outputs.rs:49` `RECENT_LIMIT = 500` | 500 | tiny |
| Control-API events ring | `app/src/shell/ctl_calls/events.rs:21` `RING_SIZE = 5000` | 5000 | under 1 MB |
| Input thread queue | `core/src/input_thread.rs:40` `QUEUE_LIMIT = 10_000` | bound only; empty at rest | tiny |
| Search index (all profiles, Device Library rows) | `core/src/search_index.rs:107`, `search_index/state.rs:61-73` (`parts`, `snapshot`: `Arc<SearchRow>`), built at start by `app/src/search_health.rs:550-575` and followed after every change | the user's profiles are 0.5 MB on disk, 2 files | a few MB |
| History | `core/src/history/store.rs`, writer thread `history/writer.rs` | files 0.1 MB (4 files) | read per view, tiny |
| Plugin host | `app/src/plugin_host/*.rs` (`files.rs:48` MAX_FILE_BYTES 4 MB, `MAX_FILES 16`; `watch.rs:40` 2000 entries; `protocol.rs:17` 8 MB reply cap) | caps only; user has 15 plugin files, 0.3 MB | tiny |
| OSC | `core/src/osc_tosc.rs:25` 10 MB file cap while importing | transient | tiny |
| Logs on disk | the user's `logs` folder is 9.9 MB (11 files), `voices` 237.4 MB on disk (411 files) | the voice folder is disk, not memory, unless loaded for speech (`os_win/src/speech/`, `sound.rs`: not checked) | check `sound.rs` for whole-file caches |

Verdict: no data structure here explains hundreds of MB; the logs together are about 5-10 MB (unverified). Levers: lower `RECENT_LINES` to 5,000 (frees about
1.5-3 MB; spec 13 S54 states the log call keeps "past the file's own cap", a spec decision); the `Recent` strings could hold `Arc<str>`. Not worth it first.

## 4. Python (pyo3)

- `native/crates/scripting/src/lib.rs:569-625`: `start_python` -> `start_interpreter` -> `Python::initialize()`. It runs lazily at the first
  script load: `ScriptHost::load_described` (`lib.rs:832`) or the helper lookups `gremlin_names` / `gremlin_members` / `sys_path` (`lib.rs:1102, 1120`).
  `python_version()` (`lib.rs:612`, called from `app/src/diag_source.rs:188`) does **not** start it (`Py_GetVersion` only).
- It never stops: no `Py_Finalize`, no `Python::finalize` (Grep of `scripting/src`). Once a Run loads a script, the interpreter, `sys.modules` and the script
  globals stay until quit. `scripts.rs:83` `end_run_paths` restores `sys.path` only. An interpreter with the `gremlin` package is roughly 20-40 MB (unverified).
- Levers: (a) drop each script's globals after the Run stops (host `Drop`, check it releases the module); (b) a real stop is not possible with PyO3 (re-initialisation of a
  finalised CPython is unsupported), so the only cut is to avoid starting it when no profile has a script. Check with the user's copy: whether `python3xx.dll` is loaded in pid 28880 (read-only module list through PowerShell, not done here). Spec: page 05/06 scripts and 14 native.

## 5. Threads

- All named threads come through `gremlin_core::threads::start` (`core/src/threads.rs:183`, `std::thread::Builder::new().name(..)`, **no `stack_size`**,
  so the Rust default applies: 2 MiB reserved per thread; Windows commits pages only as touched, so about 50-200 KB each really; unverified).
  The only other `Builder` uses are `app/src/logs.rs:336` and `os_win/src/freeze_sample.rs:271`; plain `std::thread::spawn` at `app/src/host.rs:231`, `app/src/runtime/main_jobs.rs:113`, `os_win/src/console.rs:136`.
- Count of start sites (Grep, not a runtime count): about 45 across `core` (clock x5, history writer, input thread x2, library_profiles, process_monitor, screen_saver/disabler x3, script_list, error), `app` (plugin_host x2, server x2, watchdog, xbox_wiring, qt log, plugin_calls), `os_win` (OSC manager/net/discovery/mdns, sendinput, sound, speech x4, raw listener, event hook, freeze sample, http) and `drivers` (events, xbox_own_pads). Some are one-shot.
- The user's 107 threads are therefore about 40-50 of ours plus Qt (render thread, QThreadPool), the graphics driver, DirectInput, WinRT, and worker pools (not itemised; the by-thread table in `2026-12-15-rust-size-speed.md` names main, test driver pump, ucrtbase, input, dinput8, render).
- Lever: `.stack_size(256 * 1024)` in `threads.rs:183` for every helper thread (one line, one owner). Frees reserved address space and the few committed stack pages: **unverified, probably under 10 MB private**; risk is stack overflow in deep recursion (pyjson depth 2998 at `core/src/pyjson.rs:39`, XML parsing, PyO3 threads, speech WinRT), so it needs a per-thread list. Not recommended before measuring thread stacks (VMMap or `NtQueryInformationThread`, none here).

## 6. Graphics

- The main program sets no Qt Quick backend: Grep for `setGraphicsApi`, `QSG_RHI_BACKEND`, `QSG_`, `QT_QUICK_BACKEND` finds only `ui_shim/src/window_grab.cpp:62`
  (`QQuickWindow::setGraphicsApi(Software)` for the grab helper in `:48` offscreen mode, not the main window). Env settings made by the program: `QT_ENABLE_HIGHDPI_SCALING=0`
  and `QT_QPA_PLATFORM` (`ui_shim/src/app.cpp:90-92`, `app/src/shell/startup.rs:89`, `shell/program.rs:309`). So the main window takes Qt's Windows default (Direct3D 11 through the
  RHI, default adapter; unverified: not read from a running window) and the user's multi-GPU adapter choice is Qt's default.
- Hidden window release: `ui/src/system_tray.rs:721` calls `be.release_graphics()` once at tray init; `tray_host.rs:247-248` -> `QtTrayMemory::release_graphics`
  (`app/src/tray_wiring.rs:114-122`) -> `window_trace.cpp:387-392` `gremlin_ui_release_hidden_graphics`: `setPersistentSceneGraph(false)` and
  `setPersistentGraphics(false)`. So the scene graph and graphics device of the main window are released when it is hidden, and rebuilt on show. Tool windows are destroyed on close.
- Lever: `QSG_RHI_BACKEND=software` or `QT_QUICK_BACKEND=software` removes the D3D11 device and driver memory (often 50-150 MB of the private bytes for a D3D11 context; **unverified**) but
  slows the 71,000-line QML UI and changes how it looks and its response times (spec 01 S205 response limits); it is a design decision for the user. A middle lever: Qt's `QSG_RENDER_LOOP=basic` removes the render thread (saves one thread and a few MB; unverified).
- Measure first: for the user's copy read the GPU-process memory (Task Manager "Dedicated GPU memory", read-only) and compare private bytes against the test copy off-screen (software? the off-screen test platform has no D3D11 window).

## Suggested order (from this read, nothing measured)
1. Measure the 236 MB gap between working set and private bytes on a test copy with the user's 28 pictures (section 1, 03 #44).
2. `sourceSize` for the five full-size Image items and the editor's `bigSide` (section 1): the only lever tied to numbers measured here (7 MB decoded per picture).
3. Decide on the graphics backend with the user (section 6).
4. Python start (section 4) and thread stacks (section 5) only after a count.
