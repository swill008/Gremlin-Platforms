# Rust port, stage H: the order in which screens move to Rust (proposal, not decided)

> Status (2026-12-12): see claude/plans/rust-port.md "Progress (2026-12-12)" for which screens are in main and which are in progress.

Agent H-ORDER, 2026-12-11, 12:55 to 12:59. Read-only study; nothing was built or run.
Builds on `claude/audits/2026-12-11-rust-port-study/RP-SPIKE.md` (PySide6 and cxx-qt share one
process, so the user interface (UI) backend can move one screen at a time) and `RP-UIBRIDGE.md`
(bridge size, the Qt classes without cxx-qt bindings). Stage letters are the A-J table in
`claude/audits/2026-12-11-rust-port-study/README.md`: E foundations, F core, G script host,
H UI backend, I packaging, J parity.

## How the counts were made

- **Counted** with a Python script (regular expressions) over each `gremlin/ui/*.py` file:
  `Property(` (P), `Slot(` (S), `Signal(` (G), `QAbstractListModel` subclasses, `@QmlElement`
  classes, the Qt class names that cxx-qt-lib does not bind, the `gremlin.*` core modules and
  `gremlin.ui.*` modules each file imports, and which QML/JS files under `qml/` and
  `action_plugins/` name each file's QML types.
- "Py-typed" (Python-typed members) counts `Property(list|dict|object|"QVariant…")`, slot
  signatures that mention `list`, `dict`, `object`, `"QVariant…"` or `QJSValue`, and signals
  that carry `list`, `dict` or `object`. It only sees one-line signatures, so it is a **lower
  bound**, not an exact count.
- Totals for `gremlin/ui/` alone: 539 properties, 830 slots, 258 signals, at least 154
  Python-typed members, 47,800 lines. RP-UIBRIDGE's 751/921/423 also covers core files and the
  action plugins (the action editors' models); those move with stage F and the binding editor.
- QML line counts are `grep -c ""`. `ModelFactory.create("Type"…)` sites were counted per type
  in `qml/` and `action_plugins/` (115 in total today).
- The spec page is the program-map page whose subject the screen is; several files are also
  named on other pages (`grep` over `claude/program-map/`).

## 1. Screens and windows

Unbound = Qt classes the backend uses that cxx-qt-lib 0.10 does not bind (each needs a C++ shim
or a Rust replacement). MF = `ModelFactory.create` call sites for the screen's types.

| # | Screen / window | QML (lines) | Backend (file: classes) | P / S / G | Py-typed | MF | Unbound | Core services called | Spec |
|---|---|---|---|---|---|---|---|---|---|
| 1 | What's New window and banner | WindowWhatsNew (93), WhatsNewBanner | `whats_new_model.py`: WhatsNewModel (context property `whatsNew`) | 4 / 3 / 2 | 0 | 0 | none (context property needs the shim the spike already built) | config (one value), `whats_new` (84 lines), version | 01 |
| 2 | Xbox Setup | DialogXboxSetup (127) | `xbox_setup.py`: XboxSetupModel | 2 / 2 / 1 | 1 (`result=list`) | 1 | none | output module (Xbox pad count), signal hub | 06 (03) |
| 3 | Small option models | OptionUiScale, OptionWindowsScale, OptionHighlightSpeed, OptionLogLevel, FilePicker | `ui_scale_option`, `windows_scale_option`, `highlight_option`, `log_option`, `shell_option`, `folder_memory` | 8 / 7 / 5 (together) | 1 | 2 | none | config, log feed | 01, 09 |
| 4 | Update dialog | DialogUpdate (250) | `update_model.py`: UpdateModel (context `updater`) | 11 / 10 / 5 | 0 | 0 | QNetworkAccessManager, QDesktopServices | config | 01 |
| 5 | Calibration | DialogCalibration (691) | `module_calibration.py`: CalibrationModuleModel; AxisCalibration in `device.py` | 1 / 2 / 1 (+ part of device.py) | 0 | 0 | none | input modules, event handler | 03 |
| 6 | Reset Devices | DialogResetDevices (342) | `device_reset_model.py`: ResetDevicesModel | 10 / 7 / 2 | 3 | 1 | none | device reset, device initialisation, threads | 02 |
| 7 | Options window | DialogOptions (422), ConfigSection/Group, OptionProfileAutoLoading, OptionTTSVoiceSelection, OptionActionSequenceOrdering | `option.py`: 6 list models; ProcessListModel in `util.py` | 1 / 9 / 2 (+ util) | 3 | 4 | none | config, start-up entry, text-to-speech voices | 01 |
| 8 | Drivers window and driver prompt | WindowDrivers (860), DialogDriverPrompt, part of StatusPage | `drivers_model.py`: DriversModel | 18 / 25 / 3 | 10 | 3 | none | drivers, driver jobs, device disable, clock, threads | 01, 06 |
| 9 | Hide devices (HidHide) | DialogHardwareHide (723) | `hidhide.py`: HidHideModel | 25 / 25 / 1 | 2 | 0 | QDesktopServices | HidHide driver, device reset, Input Tester link, process paths | 02 |
| 10 | Search | DialogSearch (1,073), SearchDetail, SearchResultRow, SearchSidebar | `search_model.py`: SearchModel | 21 / 29 / 12 | 7 | 1 | none | search index and query, binding edit, modules, OSC | 01 |
| 11 | Health | DialogHealth (580) | `health_model.py`: HealthModel (imports search_model) | 9 / 18 / 7 | 3 | 0 | none | health, search index, binding edit | 01 |
| 12 | History | DialogHistory (751) | `history_model.py`: HistoryModel | 4 / 11 / 4 | 2 | 0 | none | history, history profile, device library, text diff, clock | 08 |
| 13 | Screen Saver Mode | WindowScreenSaverMode (1,094) | `screen_saver_mode_model.py`: ScreenSaverModeModel | 45 / 36 / 11 | 11 | 1 | none | screen saver mode, HID report scan, power requests, device disable, threads | 12 |
| 14 | Device Library | WindowDeviceLibrary (1,570) | `device_library_model.py`: DeviceLibraryModel (context `deviceLibrary`) | 15 / 48 / 8 | 31 | 0 | none | device library, library copy/swap/undo/profiles, device forget, history, threads | 10 |
| 15 | OSC page, tabs and monitor | OscPage (1,158), Osc*Tab, OscMonitorPanel, WindowOscMonitor, OscFeedbackSection, StatusCard | `osc_device_model`, `osc_layout`, `osc_option`, `osc_monitor_model`, `osc_feedback_model`, `osc_card_status`, `osc_settings_info` | 46 / 83 / 20 | 15 | 7 | none | the whole OSC core (osc, persist, rows, pattern, traffic, discovery, TouchOSC import), action state, trace | 09 |
| 16 | Live Log, Trace, Diagnostics, Debug frame | DialogLiveLog (738), LiveLogTrace, DialogSaveDiagnostics, DebugFrame | `live_debug.py` (LiveLog, DebugLog, InputMonitor), `trace_model.py`, `diagnostics.py`, `debug_mode.py` | 60 / 44 / 14 | 4 | 2 | QQuickTextDocument, QQmlComponent, QQuickItem, QQuickWindow, QDesktopServices | log feed, trace, input monitor, diagnostics, deferred write | 01 |
| 17 | Input Viewer and pairing | DialogInputViewer, InputViewerCard, OutputModuleView, DeviceMapCard (parts) | `module_pairing`, `pair_live`, `viewer_devices`, `live_input`, `module_inputs` | 18 / 33 / 17 | 2 | 6 | none | input thread, event handler, device initialisation, modules, code runner | 02, 03 |
| 18 | Auto Mapping Tool | DialogAutoMappingTool (300) | `auto_mapping_tool_modules.py` | 1 / 1 / 1 | 0 | 0 | none | modules, event handler | 08 |
| 19 | Xbox device page | XboxDevice (262), XboxPadCard, XboxDriverCheck | `xbox_device_model`, `xbox_output_list`, `xbox_viewer`, `xbox_maps` | 29 / 23 / 13 | 5 | 6 | QDesktopServices | output modules, usages, input thread | 06 |
| 20 | Scripts | ScriptManager (443) | `script.py`: ScriptListModel and 12 variable models | 29 / 7 / 12 | 7 | 0 | none | profile, logical devices, the script host (stage G) | 04 |
| 21 | Sensitivity window | SensitivityWindow (1,495), SensitivityWindowGraph | `sensitivity_window.py` | 39 / 33 / 8 | 7 | 1 | none (QtCharts only if the graph uses it; not checked) | axis shaping, spline, sensitivity shape, input thread, code runner | 05 |
| 22 | Modules (Configure Module, status cards) | DialogConfigureModule (827), OptionStatusCards | `module_model.py` (3,201 lines): ModuleListModel, DriverInputModel, CardSizes, ModuleFileWatch | 9 / 94 / 14 | 7 | 0 | none | modules, logical device files, OSC, history, keyboard, device aliases | 03 |
| 23 | Device Mapping Editor and Export/Import Device | DialogDeviceMappingEditor (5,229), VkbRigEditor (1,993), Rig*, DialogDevicePack (1,260), DevicePhotoHost, DeviceMapCard, DeviceMapOptionsWindow | `hardware_profile.py` (2,457), `device_map_options`, `device_map_labels`, `device_photo`, `device_pack.py` (3,188), `input_pairing`, `device_names` | 18 / 98 / 23 | 11 | 10 | QJSValue, QQuickWindow, `grabWindow`, QPrinter, QClipboard, QImage, `shiboken6.wrapInstance`, event filter | device library, OSC persist, modules, run scope | 07, 08 |
| 24 | Binding pages and the binding editor | DeviceBindingsPage (810), KeyboardPage (521), LogicalPage (694), InputConfiguration, ActionPane, ActionNode, ActionSelector, DialogManageModes, VJoySelector, the 28 actions' QML | `control_layout` (1,647), `hardware_layout`, `keyboard_layout`, `logical_layout`, `binding_catalog`, `live_follow`, `profile.py` (12 types), `action_model.py`, `output_modules`; the action editors' models in `action_plugins/` | 76 / 89 / 33 (ui files only) | 14 | 28 | none in these files | profile, modes, binding edit, usages, input cache, keyboard, every action's run-time logic | 05, 04 |
| 25 | Main window and shell | Main (2,854), PageLoader, StatusPage, main_commands.js | `backend.py` (Backend, UIState; context `backend`, `uiState`), `device.py` (DeviceListModel, InputIdentifier and others; 102 QML files name its types), `tools.py` (28 QML users), `window_placement.py` (8 QML users), `util.py` InputListenerModel, `model_factory.py`, `type_aliases.py` | 40 / 89 / 39 | 8 | 22 | QJSValue (`setCommandBridge`), QWindow, QScreen, QDesktopServices, QLineSeries/QtCharts (device.py) | almost everything | 01, 13 |
| 26 | Window plumbing (no screen of its own) | none | `system_tray`, `tray_memory`, `memory_release`, `window_trace`, `window_titles`, `leave_text`, `control_windows` | 0 / 4 / 0 | 0 | 0 | QAbstractNativeEventFilter, event filters, QQuickItem, QQuickWindow, QQmlProperty, `grabWindow`, `setContextProperty` | trace, screen saver mode, control API | 01, 13 |

Rows 3, 15, 16, 17, 19 and 24 add the per-file counts from the script. Row 24's actions' models
are in `action_plugins/` and are not in its P/S/G figure.

## 2. Dependencies between screens

Counted from the `gremlin.ui.*` imports in Python and the QML type names in QML.

- **Core code imports UI files.** `binding_edit`, `signal`, `library_profiles` (core) import
  `input_pairing`; `history` and `library_profiles` import `live_debug`; `device_library` and
  `library_copy` import `device_pack`; `usages` and `binding_edit` import `binding_catalog`;
  `device_initialization`, `input_monitor` and `references` import `device_names`; `control_api`
  imports `option` and `backend`; `log_feed` imports `log_option`; `watchdog` imports
  `window_trace`; `osc_bulk` and `osc_persist` import `device`. These UI files are really part
  of the core. They have to be split during stage F (the logic moves with the core; only the
  QObject wrapper stays for stage H), or stage F cannot finish.
- **Shared types used by many screens.** `device.py` (InputIdentifier, DeviceListModel and
  others: 102 QML files), `tools.py` (Tools: 28 QML files), `window_placement.py`
  (WindowPlacement: 8 QML files, 8 factory sites), `binding_catalog.py` (EditLock: 6 QML files,
  6 factory sites), `profile.py` (ModeListModel: 7 factory sites, 16 QML files), `option.py`
  (the Config*Model trio, used by every option row), `util.py` (InputListenerModel).
- **Python helpers shared by several backends.** `input_pairing` (imported by 13 UI files),
  `control_layout` (base of hardware, keyboard, logical, OSC layouts, sensitivity, Xbox output
  list), `hardware_profile` (imported by backend, device, device_pack, hidhide, module_model,
  diagnostics), `window_placement` (6 UI files), `device_names`, `xbox_maps`, `live_follow`.
- **Within screens.** Health imports Search; HidHide imports Reset Devices; the OSC layout
  imports the OSC device model; the OSC monitor imports the OSC option model; Xbox output list
  imports the Xbox device model.
- **ModelFactory.** Every Python QML type that QML makes through `ModelFactory.create` (115
  sites) has to switch to a plain QML declaration (`TypeName { … }`) when it becomes a Rust
  type, because the factory looks types up in the Python registry. So each screen's move
  includes its factory sites (column MF). The factory itself goes with the last Python type.
- **Context properties and the signal hub.** `backend`, `uiState`, `signal`, `whatsNew`,
  `updater`, `deviceLibrary`, `devicePhotoMaker`, `windowTrace`, `memoryRelease` and
  `errorString` are set from Python. A Rust object can be set the same way through the C++ shim
  (spike check 7). `signal` (the global signal hub, `gremlin/signal.py`) is used by 11 QML files
  and by most backends; while it is Python, a Rust backend reaches it as a QObject by name.

## 3. Recommended order

### Option a) (recommended): pilot first, then leaves, shared helpers before their users, heavy screens and the main window last

| Wave | Screens (rows) | Why here |
|---|---|---|
| H0 set-up | none | UI crate and QML module/URI layout (7 URIs in use: Gremlin.UI, Device, Config, Profile, Script, Tools, Util, plus Gremlin.ActionPlugins for the built-in actions); start-up guard comparing Rust `qVersion()` and the `Qt6Core.dll` path with PySide6's; the C++ shim crate (context property, desktop services, window and screen helpers); a helper that hands a Rust QObject to Python; a Python-to-Rust test harness. |
| H1 pilot | 1 What's New | Smallest window with its own backend: 9 members, all strings and bools, no factory sites, no unbound classes, one config read and 84 lines of core. It still tests the open spike questions inside the real program: a Rust object as a context property, the real theme and Style singleton, two QML files, the build in the installer. |
| H2 single-rule screens | 2 Xbox Setup, 3 small option models, 4 Update, 5 Calibration, 6 Reset Devices | Each is small and self-contained and tests one spike rule in the real app: qint32 and a `QVariantList` result (2), the factory switch (3, 6), replacing QNetworkAccessManager with a Rust HTTP crate (4), worker thread to UI with `queue(...).ok()` (6). |
| H3 shared helpers | `tools.py`, `window_placement.py`, `device_names`, `xbox_maps`, `input_pairing` (UI wrapper part), `binding_catalog` EditLock, `option.py` models (row 7), `util.py` InputListener | Shared before their users. Each moved helper also gets a PyO3 entry so the Python screens that still use it keep working until they move. |
| H4 medium windows | 8 Drivers, 9 HidHide, 10 Search then 11 Health, 12 History, 13 Screen Saver Mode, 14 Device Library, 15 OSC, 16 Live Log/Trace, 17 Input Viewer, 18 Auto Mapping Tool, 19 Xbox device page, 20 Scripts (after stage G) | Self-contained windows, one spec page each, mostly no unbound classes. Row 16 brings the QQuickTextDocument and QQmlComponent shims; row 14 has the most Python-typed members (31). |
| H5 heavy screens | 21 Sensitivity, 22 Modules, 23 Device Mapping Editor and Export/Import Device, 24 binding pages and the binding editor | Largest backends (module_model 94 slots, hardware_profile 74 slots, control_layout family), the most shims (row 23), and row 24 needs every action's run-time logic in Rust. |
| H6 last | 25 Main window (`backend`, `device.py`, ModelFactory retired), 26 window plumbing | Main depends on almost everything; `device.py` types cross into 102 QML files and most Python slots, so moving them late keeps the mixed period simple. Row 26 walks QML items, not Python models, so it works with either backend and only has to move when PySide6 leaves (stage I/J). |

### Option b): spec page by spec page, core-adjacent UI files during stage F

Move the UI files that core imports (`input_pairing`, `device_pack`, `binding_catalog`,
`live_debug`, `option`, `log_option`, `device_names`, `window_trace`) during stage F together
with their core, then move screens page by page (02, 03, 04/05, 06, 07/08, 09, 10, 12, 01 and
13 last). Each map page is then finished in one go and re-checked once. The cost is a later
pilot (the first H screen comes after the biggest helpers), larger first steps, and pages 05 and
07 bring their heavy screens early.

## 4. Spike rules and C++ shims per screen

Rules: **R1** `qint32`/`qint64` for every integer in a signature Python touches; **R2**
`QVariantMap`/`QVariantList` parameters for JavaScript objects and arrays (no `QJSValue`);
**R3** Rust objects that Python reads are typed `QtObject` in QML (and wrapped with
`wrapInstance(ptr, QObject)` in Python); **R4** `CxxQtThread::queue(...).ok()` for every
worker-to-UI hop; **R5** `os.add_dll_directory(<PySide6>)` before importing the Rust module
(once, at start-up; applies to all). R5 is not repeated in the table.

| # | Screen | R1 | R2 | R3 | R4 | C++ shim needed |
|---|---|---|---|---|---|---|
| 1 | What's New | no | no | yes (Python start-up code makes it and sets the context property) | no | setContextProperty (exists in the spike) |
| 2 | Xbox Setup | yes | result list | no | no | none |
| 3 | Small options | yes (scale, level) | no | no | no | none |
| 4 | Update | yes | no | yes (`updater` is read by main_commands.js and Python) | yes (download) | QDesktopServices::openUrl; HTTP moves to a Rust crate |
| 5 | Calibration | yes | maybe | no | yes (live axis values) | none |
| 6 | Reset Devices | yes | yes (3 Python-typed) | no | yes | none |
| 7 | Options window | yes | yes | yes (control API reads options) | no | none |
| 8 | Drivers | yes | yes (10) | yes (StatusPage, Main) | yes (driver jobs) | none |
| 9 | HidHide | yes | yes | yes (imports Reset Devices) | yes | QDesktopServices |
| 10, 11 | Search, Health | yes | yes | yes (Health uses Search) | yes (index build) | none |
| 12 | History | yes | yes | no | no | none |
| 13 | Screen Saver Mode | yes | yes (11) | yes (system tray reads it) | yes (scan, timers) | none (tray filter stays in row 26) |
| 14 | Device Library | yes | yes (31) | yes (`deviceLibrary` context property) | yes (copy, swap) | setContextProperty |
| 15 | OSC | yes | yes (15) | yes | yes (traffic, discovery) | none |
| 16 | Live Log, Trace | yes | yes | yes | yes (log feed) | QQuickTextDocument (append rows), QQmlComponent + QQuickItem (debug frame), QDesktopServices |
| 17 | Input Viewer | yes | yes | yes | yes (input thread) | none |
| 18 | Auto Mapping Tool | yes | no | no | no | none |
| 19 | Xbox page | yes | yes | no | yes (live pad) | QDesktopServices |
| 20 | Scripts | yes | yes | no | no | none (needs the stage G host) |
| 21 | Sensitivity | yes | yes | no | yes (live input) | possibly QLineSeries (not checked) |
| 22 | Modules | yes | yes | yes (control API, logical layout) | yes (file watch) | none |
| 23 | Device Mapping Editor | yes | yes (incl. the `QJSValue`-or-list slot at `hardware_profile.py:374`) | yes | yes (photo jobs) | QQuickWindow + `grabWindow`, QPrinter, QClipboard, event filter; `QJSValue` removed by retyping to `QVariantList` |
| 24 | Binding pages and editor | yes | yes | yes (action plugins read the profile models) | yes (live follow) | none in these files; QtCharts for ResponseCurveAction/AxesStateSeries |
| 25 | Main window | yes | yes | yes | yes | `setCommandBridge` redesign (signal or request object instead of stored JavaScript functions), QWindow/QScreen helpers, QLineSeries (`Device.updateSeries`), QApplication (widgets) |
| 26 | Window plumbing | n/a | n/a | n/a | n/a | QAbstractNativeEventFilter, application event filters, QQuickItem walking, QQmlProperty, `grabWindow` (control API window tools) |

## 5. Core pieces needed in Rust first (stage E/F/G)

Because stages F and G come before H, a moved screen calls Rust core directly. A screen moved
earlier (option: the pilot during stage E) would have to call back into Python through PyO3,
which the plan does not have yet.

| # | Screen | Needs in Rust first |
|---|---|---|
| 1 | What's New | config reader (E/F), `whats_new` text (84 lines, can move with the pilot), version |
| 2 | Xbox Setup | output module: Xbox pad count and binding lookup (F); signal hub (E) |
| 3, 7 | Options | config (F), start-up entry, text-to-speech voice list, log feed |
| 4 | Update | config; HTTP crate (new) |
| 5, 17, 18 | Calibration, Input Viewer, Auto Mapping Tool | input modules, event handler, input thread, device initialisation (F) |
| 6, 9 | Reset Devices, HidHide | device reset and its log, HidHide driver wrapper, Input Tester link (F) |
| 8 | Drivers | drivers, driver jobs, device disable, clock, threads (E/F) |
| 10, 11 | Search, Health | search index and query, health, binding edit (F) |
| 12 | History | history, history profile, text diff, device library (F) |
| 13 | Screen Saver Mode | screen saver mode, HID report scan, power requests (F) |
| 14 | Device Library | device library, copy, swap, undo, profiles, device forget (F) |
| 15 | OSC | the OSC core (F) |
| 16 | Live Log, Trace | log feed, trace, input monitor, diagnostics (E) |
| 19 | Xbox page | output modules, usages, input thread (F) |
| 20 | Scripts | script host and bindings (G) |
| 21 | Sensitivity | axis shaping, spline, sensitivity shape, code runner (F) |
| 22 | Modules | modules, logical device files, OSC files, keyboard (F) |
| 23 | Device Mapping Editor | device library, OSC persist, modules, run scope; `device_pack` logic split out of the UI file (F) |
| 24 | Binding pages and editor | profile, modes, binding edit, usages, input cache, all 28 actions' run-time logic (F) |
| 25, 26 | Main window, plumbing | control API (F), everything above |

## Biggest risks

1. **Core code imports nine UI files** (section 2). Stage F has to split them first, or core
   cannot move without dragging Qt objects with it.
2. **`device.py` types cross everything.** InputIdentifier and DeviceListModel appear in 102 QML
   files and are passed to many Python slots. During the mixed period a Rust screen receives
   them as `QObject*` and reads properties by name (spike check 15), which loses type checking.
   Option a moves them last for this reason.
3. **The signal hub stays Python while the backends move.** Connecting a Python `Signal` to a
   Rust slot by name was not part of the spike (it tested Rust signal to Python slot and Python
   calling a Rust slot). Unverified; the pilot should include one hub signal.
4. **ModelFactory sites move with each screen** (115 sites). Missing one gives a run-time
   "type not found" in QML only when that page opens, so each screen's move needs a test that
   opens every window that uses its types.
5. **Open spike items** (more than one QML module URI per crate, `QQuickItem`-level shims, the
   real app's QML) are settled only by the pilot; the H0 layout decision depends on the first.
6. **Two backends for a long time.** Every moved shared helper needs a PyO3 entry for the Python
   screens still using it; option a keeps that list short by moving helpers in one wave (H3).

## Unverified

- Whether SensitivityWindowGraph uses QtCharts (not opened).
- Python `Signal` to Rust slot connection (risk 3).
- More than one QML module URI per cxx-qt crate (from RP-SPIKE).
- The spec-page column picks the page by subject; the script found most files on several pages.
