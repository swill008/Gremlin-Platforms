# Rust port: the window and journey tests onto the control API (stage J1, group T)

Written 2026-12-12 by agent J1-T, branch `fu21-jT2` from `fda4a9a8`. Test-only: no program code changed.
Binding decision: D-RUST-J-WINDOW-TESTS (`rust-port-stage-j.md`, question 5a): the window and journey tests
move onto the control API window tools (`gremlin_window_*`) before J3 and join the parity gate (section 5,
item 3); only tests of Python internals retire. The contract row is `rust-port-j0-contract.md` row "T Tests".

## 1. How the tests drive the program today, and how they will

| | Today (PySide6 in the test's own process) | Target (control API, any program) |
|---|---|---|
| Start | the test or its child script builds `JoystickGremlinApp` / a `QQmlApplicationEngine` in-process, off-screen | `test/behaviour/harness.py` `Program`: the program's command line in test mode (`--test-api`, `GREMLIN_BEHAVIOUR_PROGRAM`), off-screen, a temporary `USERPROFILE`, `GREMLIN_OFFLINE=1`; stopped by the test that started it |
| See | `QQmlExpression` over `_model`, `findChild`, item properties, `grabWindow` | `window.list`, `window.read` (texts, buttons, checks, fields with names), `window.screenshot` |
| Act | `QTest.mouseClick`, `keyClick`, model slots, `setProperty` | `window.open` (menu command id), `window.press`, `window.type`, `window.close`, `command.run`, `option.set`, `profile.load/save`, `run.start/stop`, `test.send_input` |
| Check outputs | fake driver objects read in-process | `test.read_outputs`, `test.step_clock`, `test.reset` |
| Wait | `qWait` / `wait_until` on the Qt loop | bounded polling of `window.read` (`test/parity_ui/harness.py` `Ui.wait`) |

Windows the API can reach today (`qml/main_commands.js`, `window: true`): vJoy Viewer, Calibration, HidHide, Xbox
Setup, Drivers, Input Module Setup, Output Module Setup, Device Information, Device Library, Export / Import
Device, Device Mapping Editor, Auto Mapping Tool, Manage Modes, Search, Health, Screen Saver Mode, History,
Options, Live Log Reader, Help, Check for Updates, What's New, Save Diagnostics, About; the main window's pages by
`view.*` ids. Test mode has one stick ("Test Stick", 6 axes, 64 buttons, 2 hats) and vJoy 1 only (`test_api.py`).

## 2. The list (250 files, 1405 `def test_` functions; scripts counted with their wrapper test)

Counts are `def test_` per file (parametrised tests run more); a "script" is a `*_smoke.py` child script that a
wrapper `test_*.py` starts and whose `RESULT` line the wrapper checks (counted with the wrapper). Method: every
file under `test/unit`, `test/integration`, `test/journeys` that loads QML (`QQmlApplicationEngine`,
`QQmlComponent`, `QQuickView`, `QQuickWindow`, `engine.load`), uses the journey harness, or is a wrapper of such a
script. The files of each family are in the appendix (section 8).

| Fam. | Family (what the tests open) | Files | Tests | Window command ids / pages | Tools the same test needs | Missing (section 3) |
|---|---|---|---|---|---|---|
| A | The control API's own window panel (`test_control_api_windows.py`): the window calls on a stand-in QML panel | 1 | 20 | none (a test panel) | it tests the tools themselves | none to add: stays the golden of the window plumbing (`window_plumbing/windows.rs` has its own Rust tests against the frozen copy); retires with the Python reference at J3 |
| B | Device Mapping Editor, planes, print and export, pan cursor, Auto Mapping Tool reconnect, Help "Show me" | 36 | 138 | `tools.deviceMappingEditor`, `tools.autoMappingTool`, `help.guide` | open, read, press, type, screenshot, close | W1 keys, W2 canvas click / drag / right-click, W3 geometry and colour, W5 selectors, W7 rig, W8 file dialogs and print, W12 timers |
| C | Device cards, Device Library, device images and photos | 28 | 117 | `tools.deviceLibrary`, Home cards (`view.home`) | open, read, press, type, screenshot, `state`, `devices` | W2 row press and right-click menus, W3 geometry, W7 rig, W10 image compare |
| D | Export / Import Device (Device Pack) | 10 | 37 | `tools.devicePack` | open, read, press, type, close, `profile.load` | W5 selectors, W7 rig (two sticks), W8 file dialogs, W2 rows |
| E | **History window** | 12 | 31 | `tools.history` | open, read, press, type, close, `option.set` (makes entries) | W1 keys, W2 row press, W3 colour and name of rows |
| F | Screen Saver Mode window | 3 | 111 | `tools.screenSaverMode` | open, read, press, type, `state` (its state), `test.step_clock` | W5 selectors, W7 fake power-request and device scans, W12 timers |
| G | Response Curve, Axis Sensitivity and condition editors | 11 | 213 | the action pane (Device Bindings page), `view.deviceBindings` | open page, read, press, type, `test.send_input` | W2 canvas drag of curve handles, W5 spin boxes and sliders, W3 values of a curve, W1 keys |
| H | **Options window and settings pages, UI scale, search of options (partly moved 2026-12-12, FAM-H: section 5b)** | 15 | 57 | `tools.options` | open, read, press, type, `option.get/set`, `options.list` | W5 selectors, W1 keys, W3 geometry (UI scale) |
| I | OSC page, monitor, Module Setup, encoders, feedback | 16 | 72 | `tools.oscMonitor`, `tools.configureInput`, OSC page | open, read, press, type, `option.set` | W7 fake OSC peer (loopback only), W5 selectors, W2 rows |
| K | Hardware tool windows: HidHide, Calibration, Device Information, Device Reset, Drivers, Xbox Setup and Output View, Input Tester, vJoy Viewer | 33 | 179 | `tools.hidhide`, `tools.calibration`, `tools.deviceInfo`, `tools.drivers`, `tools.xboxSetup`, `view.xboxOutput`, `tools.inputTester`, `tools.vjoyViewer` | open, read, press, type, `test.send_input` | W7 fake driver and device states (HidHide, vJoy driver, Xbox pads, device tree), W3 colours of lights, W1 keys |
| L | Live Log, trace tab, diagnostics, Help, What's New, Update notes, error capture | 18 | 78 | `debug.liveLog`, `debug.tracing`, `help.*` | open, read, press, `trace.on/off`, `log` | W7 fake update feed (offline), W1 keys, W2 links |
| M | Main window: Home, side panel, menus, pages (Device Bindings, Keyboard, Logical, OSC), rows, can't-send marks, tray, window trace, memory | 40 | 240 | `view.*`, `file.*`, command palette | read and press the main window, `command.run`, `state` | W2 rows and drag, W3 colour, W13 tray, W14 memory, W1 keys |
| N | Stand-alone QML piece harnesses with stand-in models (ConfirmDialog, RenameField, SearchBox, MessageLine, FloatSpinBox, tooltips, leave text, shared pieces, folder memory) | 10 | 50 | none: no program window | not through the program | see question 1 in section 7 |
| J | The 16 journeys (`test/journeys`, in-process Python stories) | 17 | 62 | many (table in section 4) | `state`, `run.*`, `profile.*`, `test.*`, window tools on the main window and several tool windows | W2, W5, W7, W9 (restart), W1 |

## 3. Window tools the tests need that the control API does not have

The list comes from reading what the tests do (clicks, keys, geometry, colours, fake devices). It lists, it does
not add (this group changes no program code). Each is a proposal for J2/J3 or the H26 window-plumbing owner.

| Id | Missing | Why (first test that needs it) | Families | Proposed call |
|---|---|---|---|---|
| W1 | Key presses with modifiers and focus (Enter on the default button, Esc, Ctrl+F, Ctrl+Z, Tab, F-keys) | `test_history_clear_ui.py::test_cancel_is_the_default`, `::test_the_search_box_is_the_shared_one` (Enter answers Cancel, Ctrl+F focuses the search, Esc clears it) | B E G H L M N | `window.key {window, keys}` and a "focused" field in `window.read` |
| W2 | Press or click a list row, a canvas point, a right-click, a double click, a drag, hover | `history_clear_ui_smoke.py` picks the cleared row (`historyEntry:<id>` is a Rectangle with an unnamed child MouseArea: not listed, not pressable, its id not readable); Device Mapping Editor draws and drags; Home cards drag | B C D E G I M J | `window.click {window, object or x, y, button, count}`, `window.drag`, and rows (objectName, text) in `window.read` |
| W3 | Per item: geometry (x, y, width, height), visible, colour, selected, focus, tool tip | the red Clear History button (`Style.danger`), "same row as Refresh", `test_tool_windows_fit.py`, `test_pages_fit.py`, `test_card_resize_not_scroll.py`, `test_ui_scale.py` | B C E G H K M | extra keys on each `window.read` row, optional `{details: true}` |
| W4 | Resize a window and read its size (fit and scale tests) | `test_tool_window_size_once.py`, `test_tool_windows_fit.py` | B H M | `window.resize {window, width, height}` and `window.geometry` |
| W5 | Set a combo box, spin box, slider, tab, list selection (type works only on text fields) | `test_sensitivity_window_e2e.py` (70 tests), `test_ssm_ui.py` | B D F G H I | `window.set {window, object, value}` |
| W6 | Read an open menu or popup (menus, context menus) as items | `menus_smoke.py`, `rc_ctx_smoke.py`, `device_library_CU_menus_smoke.py` | B C G M | `window.read` includes the open popup (the Clear History question already appears) |
| W7 | A test rig the program starts with, and plug / unplug: several sticks, twin sticks, a second vJoy, the module files for them; fake driver states (HidHide, vJoy driver, Xbox pads, device tree, power requests) | journeys j00, j04, j09, j13 (`_harness.RIG`), `test_device_reset_e2e.py`, `drivers_window_smoke.py`, `ssm_ui_smoke.py` | B C D F I K J | `test.set_rig {devices, vjoys, xbox}`, `test.plug` / `test.unplug`, `test.set_driver {...}` (test mode only, S32 style) |
| W8 | Answer a file dialog, a folder picker, the print dialog; read the files written | Device Pack Export / Import, Add Picture to Background, print export, Save Diagnostics | B C D L | `test.answer_dialog {path}`; the test reads the files in its own temporary `USERPROFILE` (no tool needed for that) |
| W9 | Kill the program without closing and start it again on the same folder | `test_j05_device_mapping_editor_recovery.py` (crash recovery) | J B | harness only (`Program.kill()` and `start()` again on the same home): not a program change |
| W10 | Compare a screenshot with a reference | `test_ld_card_image_e2e.py`, `device_image_e2e_smoke.py`, `device_photo_render_smoke.py` | B C | harness only: PNG size and a non-blank check on `window.screenshot`; pixel equality across Qt builds is not asked |
| W11 | Read and set the clipboard safely | copy and paste in editors | B G M | `test.clipboard {get, set}` in test mode only (incident 2026-12-12: a test cleared the real clipboard; QT TEST PLATFORM rule: offscreen platform asserted first) |
| W12 | Step the QML timers (debounce, recovery timer, search delay, `Timer` items); `test.step_clock` moves only the program's clock | `test_j05` (recovery timer), `test_find_*`, `test_trace_*` | B F J | until then: bounded real waits (`Ui.wait`, at most 10 s) |
| W13 | Read the tray (icon state, menu, tooltip) | `test_tray_memory.py`, `test_tray_window_sync.py` (use `fake_tray.py`) | M | `test.read_tray` in test mode |
| W14 | Memory release (object counts after a window closes) | `test_memory_release.py` | M | not a window test: a Rust drop or leak test; retires with the Python internals |
| W15 | Make a plugin call from outside its window (a `plugin.call {plugin, method, args}` test call), or press a row of a plugin window by name | `test_plugins_window.py::test_a_call_over_its_limit_marks_the_plugin_not_answering` needs the test-only method `sleep`; the example plugin's own window has no button for it, so the test copies the example as "Slow example" with a one-button window of its own. The Elite window's command rows have no objectName (clicked by position from `window.read` details) | plugins | `test.plugin_call {id, method, args}` (test mode only) |

Window tools that exist and are enough for a large part of E, H, L: `window.open/read/press/type/screenshot/close`,
`window.list`, `option.*`, `trace.*`, `log`, `profile.*`, `run.*`, `commands`, `state`.

## 4. The journeys (test/journeys): what each needs

Each journey is one child process that builds the whole app in-process and calls QML functions and model slots,
printing one `RESULT`. They test the program as a whole, so they move to the control API (window tools on the main
window and the tool windows, plus `state`, `run.*`, `profile.*`, `test.*`) rather than retire. The in-process
`_harness.Journey` (1156 lines) goes at J3 with the PySide6 shell.

| Journey | Story | Tools it needs | Missing |
|---|---|---|---|
| j00 rig smoke (2) | the four-stick rig plugs and unplugs | `devices`, `state` | W7 |
| j01 edit, save, run (4) | edit an action in the pane, OK, save, reload, Run, press, Stop | main window pages, `profile.save/load`, `run.*`, `test.send_input`, `test.read_outputs` | W2 (input row), W5 (action pane selectors) |
| j02 modes while running (4) | Manage Modes rename and delete while Run | `tools.manageModes`, `profile.*`, `run.*`, `test.*`; reading Manage Modes already works (probed) | W2 (mode rows), W5 |
| j03 Device Pack export, import, Undo (4) | pack onto another stick | `tools.devicePack`, `profile.*` | W5, W7, W8, W2 |
| j04 twin sticks (5) | two identical sticks, own module files, Calibration | `tools.configureInput`, `tools.calibration`, `devices` | W7, W5, W2 |
| j05 DME crash recovery (4) | unsaved edits survive a crash | `tools.deviceMappingEditor`, restart on the same home | W9, W2, W8, W12 |
| j06 History restore (8) | History lists three changes, Restore Before / After | `tools.history`, `option.set`, `profile.save` | W2 (row press) |
| j07 Keyboard page (4) | Add Key, action, Run, key press | Keyboard page, `profile.*`, `test.send_input` (keyboard kind) | W1, W2, W5 |
| j08 macro stop (3) | Stop in a macro releases its key | pane edit, `run.*`, `test.read_outputs` | W5, W2 |
| j09 delete device and back (4) | Delete Device, autosave in the Library, restore | Home cards, `tools.deviceLibrary` | W2, W7 |
| j10 Tempo stop (3) | Stop during a long press | pane edit, `test.step_clock` | W5, W2 |
| j11 random list pages (5) | random model steps on four pages, fixed seeds | model slots: not reachable by window tools | MOVED to Rust (user 2026-12-12, D-RUST-J-WINDOW-TOOLS item 3; J11): seeded random walks over the pages' row model in `native/crates/ui/src/binding_pages/random_walk.rs`; the Python journey keeps only Save/reopen, Discard/reopen and the title star (TMP-53) |
| j12 OSC on loopback (3) | the listener stays on 127.0.0.1 | `state`, `log`; OSC is off in test mode | W7 (OSC module file) |
| j13 multi-device (7) | four sticks, two vJoys, swap, driven-by | Home cards, Device Library | W7, W2, W5 |
| j20 DME device folders (3) | pictures in the device's folder | `tools.deviceMappingEditor` | W2, W8, W6 |
| `test_fake_vjoy_threads.py` (1) | the in-process fake vJoy under threads | a test of the test fake | retires with `fake_hardware.py` at J3 |

## 5. The converted family: E, History, Clear History (`test/parity_ui/`)

Why this one: it needs no hardware and no rig, History fills from `option.set` (spec 13 S7 puts every API option
change in History), it uses the window calls end to end (open, read, press, type, a confirm question, close), and
`window.read` already shows its rows and its question. Probed on the hybrid program 2026-12-12 before writing.

- New: `test/parity_ui/` (`__init__.py`, `harness.py`, `conftest.py`, `README.md`, `test_history_clear.py`). The
  harness reuses `test/behaviour/harness.py` `Program` (same start, same program command variable, same
  second-copy skip) and adds `Ui` (`open`, `read`, `wait`, `press`, `type`, `screenshot`, `close_all`) with a
  transcript of what the windows showed.
- `test_history_clear.py`, 5 tests, the 5 of `test/unit/test_history_clear_ui.py` as far as the tools allow:
  button after Refresh (read order), the question with count and size and the shared wording, Cancel changes
  nothing, Clear History leaves one "History cleared" row and the setting itself stays, the search box shows
  "Nothing matches" and clearing it brings the rows back. Not moved (W1, W2, W3): the danger colour, same-row
  geometry, Enter answering Cancel, Esc, Ctrl+F, picking the cleared row to read its note. The PySide6 original
  stays until those tools exist (it also covers them today); it retires at J3.
- `tools/parity_corpus.py`: the recorder also writes `windows` (the `Ui` transcript, clock times normalised) for
  a test that has a `ui` fixture, so `--tests test/parity_ui` compares the two programs' windows the way the
  behaviour suite compares outputs. `test/run_tests.py` and `test/changed_tests.py` list the folder.
- Run on the hybrid program: `python test/run_tests.py test/parity_ui` (about 4 s of start plus about 1 s a test).
  Run on the Rust program once it has windows: `GREMLIN_BEHAVIOUR_PROGRAM="<exe>" python -m pytest test/parity_ui`,
  or `python tools/parity_corpus.py --tests test/parity_ui`. The Rust program (`gremlin_app.exe`) has no window
  calls until its shell exists (J2/J3), so CI's parity step still runs `test/behaviour` only.

## 5b. Family H, Options (FAM-H, 2026-12-12; `test/parity_ui/test_options_window.py` 10, `test_leave_text.py` 5)

The 15 files of family H turned out to be a mix: only the Options window cases (and two other windows' leave-text
cases that share a file) are window tests; the rest drive other screens' QML in stand-in windows, or Rust and Python
model internals. Moved with the same checks, through `window.open/read/press/type/key/click` and `window.read` details
(checked, focus, geometry):

| Old test | New | Status |
|---|---|---|
| `test_leave_text_windows.py` (8: no errors, Library 3, Options 2, Module Setup 2) | `test_leave_text.py` 5 + `test_options_window.py` 2 | deleted with `leave_text_windows_smoke.py`; "runs without errors" was the script's own ERROR lines; "saved" is read after reopening the window, the claims' dirty flag as the enabled Undo |
| `test_option_models.py` (2) | `test_options_window.py` 5: Windows scaling check saved at once and back, highlight speed Slow then a pick kept after reopening, log level Warning then Error kept, UI scale text 100% / 150%, the rows on their pages | the old file keeps the cases the window cannot show (TEMP, TMP-50): UI scale range 70-200 and clamping (the slider has no objectName: `window.read` doesn't list it, so `window.set` can't reach it), the hub signal and a second model following, an unknown speed reads Slow, the loggers' level, History's Restore reaching the models, the models' class names |
| `test_options_search_model.py` (2) | `test_options_window.py` 2: a blank search shows the page and "Nothing matches" for nonsense, and every group heading, setting name and description words of all seven pages find a result and the word is shown | the old file stays: it compares the Rust `matchingSections` with ConfigGroup.qml's matching (model internals; retires as a Rust model test at J3) |
| `test_osc_options.py` (4) | `test_options_window.py` 1: Options' OSC page has only the Open OSC Module Setup line | the other 3 (Module Setup's server section file, the listening info, friendly names by uid) stay: OSC page owner (family I) |

Not converted (and why; none needs a new tool unless named): `test_options_window_models.py` (6, Rust model owner and
signals, `rust_models`: Rust model tests at J3); `test_ui_scale.py` (6, `ui_scale_option` functions and a stand-in
Style test; the Style follows the scale live needs W3 size reads of controls after a scale change); `test_final_09.py`
(10, audio player, speech, tray and window-state internals with stand-ins; the Windows-scaling cases need a restart on
the same folder, W9, harness only); `test_page_appearance.py` (1), `test_appearance_bindings.py` (4),
`test_appearance_details.py` (5), `test_find_clear_resets.py` (2), `test_find_uses_menus.py` (4) and
`test_config_pages_shared_pieces.py` (3): these are the Device Bindings, Keyboard, Logical and list pages' own panels
and menus (family M / G screens: need W2 rows and right-click menus, W5, and for the folder picker a read of the
dialog's start folder, which no tool gives); `option_models_smoke.py` stays with its test.

## 5b. Family status (D-RUST-J-WINDOW-TOOLS: the tools exist; families move 2-3 at a time)

Family L (Live Log, trace tab, diagnostics, Help; 18 files, 78 tests), converted 2026-12-12 by agent FAM-2 on
`fu21-fam2` (from `fu21-ctltools`, which has the window tools S38-S50). Helpers: `test/parity_ui/wtools.py` (key,
click, drag, resize, set, read with details) and `help_view.py` (the Help list as chapters, folds and topics).

| New file (`test/parity_ui/`) | Tests | Replaces (deleted unless noted) | Old count |
|---|---|---|---|
| `test_help_list.py` | 10 | `test_help_list.py`, `help_list_smoke.py` | 10 |
| `test_one_help_window.py` | 6 | `test_one_help_window.py` (2 left, TMP-51), its smoke trimmed | 6 |
| `test_trace_tab.py` | 10 | `test_trace_tab.py` | 10 |
| `test_live_log_view.py` | 3 | `test_live_log_view.py`, `live_log_view_smoke.py` | 3 |
| `test_diagnostics.py` | 5 | `test_diagnostics_ui.py` (2 left, TMP-51), its smoke trimmed | 6 |

Cases left in the old PySide6 files (the tool each needs):
- `test_one_help_window.py::test_a_link_in_a_topics_text_opens_that_topic`: a click on a link inside a topic's rich
  text (W2: `window.click` takes an item or a point; the link's point is inside rich text and not readable).
- `test_one_help_window.py::test_each_menu_bar_has_one_help_item_with_its_shortcut_hint`: the shortcut hints "F1" and
  "Ctrl+K" beside menu items (W6: a popup row has its text only).
- `test_diagnostics_ui.py::test_the_save_dialog_starts_on_the_desktop`: the folder a Save dialog starts in (W8
  answers a dialog, it does not read it).
- `test_diagnostics_ui.py::test_the_guide_and_glossary_name_it`: a check of two documents, not of a window.
- Not window tests, unchanged: `test_error_capture.py` (5), `test_live_log_rust_races.py` (6), `test_program_fixes.py`
  (17), `test_ui_rust_bridge.py` (2), `test_help_topics_script.py` (2): internals of Python and the Rust models.
- Stand-in models and a fake update feed (W7, and question 1 of section 7): `test_help_search_bar.py` (1),
  `test_whats_new_qml.py` (3), `test_update_notes_window.py` (7).

Differences from the old tests, none weaker in what a person sees: the Help list's total topic count (a QML
property) is checked as "the expanded list has more topics than one chapter"; the Live Log view's `contentY` is
checked as "a short log is drawn in the upper left of the view"; the trace module's `ticked()` state is read from the
tick's colour, the "k of 5" count and the status line; the old probe line written with `trace.event` is replaced by
the lines tracing writes when it starts.

Program finding (not fixed here, no program code changes in this group): when several of the Help-window tests ran in
one program and their windows were closed all at once at the end of a test, the hybrid program died about one run in
two with "Windows fatal exception: access violation" (main thread inside Qt); closing the Help window first and
waiting until each window is gone made it stable (3 runs in a row). It is likely a race when a tool window is closed
while its Help window is still opening. The tests close in order and say so.

## 5c. Family D, Export / Import Device (FAM-3, 2026-12-12; `test/parity_ui/test_device_pack_window.py` 17, helpers `pack_helpers.py`)

Done with the Test Stick as the device, a profile and module files written into the test program's own folder, `window.click` on the combo box and its list, Home card right-click menus, `test.answer_dialog` for the file dialogs, and `profile.save` to read the wires back. Old files: 10 listed, 37 tests; 23 moved (17 new tests; some old cases merged), 14 stay under TMP-61 (their smoke scripts too).

| Old file | Status |
|---|---|
| `test_b2_e2e.py` (11) | 8 moved; stays: filters and default name of the choosers (needs `test.read_dialog`: filters, default name, start folder), and two source scans (old window gone, no zip writer: not window tests) |
| `test_b2_win.py` (7) | 6 moved; stays: only .gmap in both choosers (needs `test.read_dialog`) |
| `test_device_pack_window.py` (11) | 4 moved (modes and notes, who made it, list area, warning words); stays: logical inputs created (needs a read of the Logical Device page, family M), a failed import keeps Restore Import and the failure message colour (needs fault injection: a module write that fails at once; a read-only file hangs the program for over 10 s), missing driver warning (`test.set_driver vjoy` does not reach `output.vjoy_driver_found`: a program change), last folder of the choosers (`test.read_dialog`), two identical sticks (2 tests: doable with `test.plug` twice, not done in the time) |
| `test_handson_G3_pack_window.py` (5) | 2 moved; stays: photo decoded at preview size (needs a read of an Image's loaded size), export in the background with Exporting... held (needs a hold on the export worker), failure naming file, folder and reason with a folder named like the file (the dialog refuses a folder as the answer; a path under a plain file is covered instead in the new file) |
| `test_device_pack_restore_import_words.py` (3) | 2 moved; the QML source scan stays (not a window test) |
| `test_usability_fixes.py::test_device_pack_has_no_layout_loop` | moved (a long device name, resized three times, no "recursive rearrange" on the program's output) |
| `usability_smoke.py` (script) | the Device Pack block removed; the script stays for the other families |

Findings: (1) intermittent program crash, about 1 run in 3 of this file, right after Export... is pressed: "Fatal Python error: PyThreadState_Get: the function must be called with the GIL held" on the main thread inside `gremlin/ui/rust_install.py` `_PythonHardwareProfile.profilePhotoUrl` (`QMetaObject.invokeMethod` with `Q_RETURN_ARG`) called from `photo()` while Rust runs inside `app.exec()` (reported to the lead for the Python bug log). (2) A combo box without an objectName is reached only by clicking it and then clicking a row of its popup (`popup` rows of `window.read` details); `window.set` by shown text finds the text row, not the combo.

## 5d. Family C, first half (FAM-4, 2026-12-12; `test_device_image.py` 10, `test_home_cards.py` 2, helpers `card_helpers.py`)

Family C has 28 files, 117 tests; this takes the first 7 by file (57 tests). Done through the Home card's right-click menu and its Device / Module submenus (`window.click`, button right), `test.answer_dialog` for the picker, and the device folder read back from the temporary user folder.

| Old file | Status |
|---|---|
| `test_device_image_e2e.py` (12) | 10 moved (generated picture, Add, Change, Remove, no new render, Undo / Redo, Module Setup Add then Save, Remove then Save, Cancel then Discard, output cards take no image); stays (TMP-60): the Device Mapping Editor's Save keeping the image (needs the editor's Save without its window: W2 canvas + W8), the Logical Device card keeping its own picture (the Logical Device's own folder) |
| `test_device_image_setup.py` (11) | the 3 Module Setup window cases moved (same file as above); the 8 model / photo cases stay (TMP-60: Python and Rust model internals) |
| `test_b2_card.py` (2) | the window case is in family D's `test_device_pack_window.py`; the source scan stays |
| `test_card_cant_send.py` (6) | 1 moved (the red line's words for 1 and 2 bindings); the card model cases and the outline colour (card border colour not in `window.read`) stay |
| `test_device_folders_setup_ui.py` (8) | 1 moved (Export / Import Device in the card menu, none for a card with no module file); stays: model cases, the folder functions, Import from, Import Image, Delete Device (needs a second device folder and its question: not tried), source scans |
| `test_card_resize_not_scroll.py` (2) | not moved (TMP-60 not needed: the file is untouched): the resize grips are unnamed areas and the page's scroll position is not readable; needs W3 for a named grip and `contentY` |
| `test_device_image_e2e.py` smoke, `test_device_library_CU_menus.py` (16) | not started (Device Library row menus need a Library with several devices and saved setups: W7 rig for unplugged devices and saved setups) |

Left of family C: its second half (21 files, about 60 tests) and the Library files above. Differences: the Home Undo label text ("Undo Remove Image") is not shown by the menu rows, so Undo / Redo are checked by their effect on the files; the card's picture source is not readable, so the files stand for what the card shows.

Program findings (not fixed, no program code changes): (1) a module file whose Device Image key was removed by hand (while the program runs) is not read again: the card kept offering Change Image… and Remove Image. (2) the picker window "Choose Image" was still listed about 2 s after it was answered.

## 5e. Family F, Screen Saver Mode window (FAM-F, 2026-12-12; `test_screen_saver_window.py` 28 (14 pass, 14 xfail), helpers `ssm_helpers.py`)

First family run against the Rust program only (`gremlin_app --features qt`, test mode, off-screen, `GREMLIN_RESOURCE_DIR` = the repo, Qt `bin` on PATH, `QT_PLUGIN_PATH` and `QML2_IMPORT_PATH` set). In the Rust program `window.open`, `window.close`, `window.press`, `window.type` and `window.screenshot` still answer "not built" (TMP-81), so the tests do what a person does: Tools menu then "Screen Saver Mode..." (`window.click`), buttons and switches by `window.click` on their names, text by `window.click` then `window.key`, Escape to close. One program per test (the tests change saved settings). The mode's `state` is read for what the window cannot show.

Test mode's Windows side is fixed (no screen saver file, Windows waits of "never", a listener that never listens, no Device Helper) and its Refresh Devices / Programs / System buttons would reach the real HID reads and an elevated powercfg (the app's `RealScans`): the tests never press them. The cases that need other readings or scan results are written to their final form on two proposed calls (`test.set_windows`, `test.set_scans`, tool W7) and are `xfail(strict=True)`; they fail at the first call that sets the fake.

| Old | Status |
|---|---|
| `test_ssm_ui.py` (64) | 24 window cases + the Tools item case moved (deleted there: `window` fixture, `ssm_ui_smoke.py` deleted too); 39 stay (model, option and History internals with the Python fakes of `ssm_ui_fakes.py`; retire with Python at J3) |
| `test_ssm_e2e.py` (47) | stays whole (a Python journey over the Python manager with fake Windows; its window-facing cases are the xfail tests above: waits and Windows time, holds, firing order and wake count, restart) |
| New file | 14 pass: Tools item, opens off, controls write the settings, controller hold rows and clamps, wait boxes typed / cleared / letters refused, status grid rows, Test now countdown, wait-for-devices box, header and tab bar on every tab, Devices tab texts, three sections, three tabs, close with Escape |

xfail with a finding (Rust differs from the Python program; not fixed here): (1) a click on Open Devices does not switch to the Devices tab; (2) `WindowScreenSaverMode.qml:402` logs "QML TabBar: Binding loop detected for property implicitWidth" when the window opens; (3) in test mode the enabled switch and typed wait are back at their defaults after `Program.stop()` and `start()` on the same folder. xfail for a missing tool: Windows' times and labels, the status rows' hold / countdown wording, timers firing, the Devices tab rows and Refresh Devices, Refresh Programs / System and the Ignore switch, the helper message, the Wake PC rows (test keyboards and mice: `test.plug` makes sticks only).

Differences kept: with Windows' waits "never" the placeholders and labels read "(never)"; the Listener row reads "not listening" after the switch is turned on (the real listener is refused in test mode).

Run on Rust 2026-12-12 (FAM-RUN, decision 14, `gremlin_app --features qt` from fu21-j3, off-screen, one file at a time): the program starts and answers the API, but the window calls `window.open` / `close` / `press` / `type` / `screenshot` (TMP-81), `option.get` / `option.set`, `commands` / `command.run`, `test.read_tray`, `test.answer_dialog` are not built, and Home shows no device cards (TMP-83). Every parity_ui test that cannot pass is a strict xfail from `test/parity_ui/j3_pending.py` (it turns into a failure once the call works, so the mark must then go). 2026-12-17 (Y5, Export / Import fixes): the calls are built since CTL-WIN (TMP-81 closed); the marks were taken off `test_diagnostics`, `test_help_list`, `test_history_clear` and `test_live_log_view` (all pass on the built program); `COMMAND_CALLS` and `OPTION_CALLS` are deleted; later that day every other mark went too and `j3_pending.py` was deleted. Screen Saver Mode: 24 pass, 4 strict xfail left, each for a test-mode seam that is still missing (a listening mode, test.send_wake_press, a scan duration, a second plugged keyboard), not for window calls. Escape in a text box only leaves the box (01 S134), so `ssm_helpers.close_window` presses it a second time. Passing on Rust: `test_test_tools` 2 (timers, clipboard), `test_one_help_window` 1 (Main F1), `test_trace_tab` 1 (tracing off at start). Environment to run: GREMLIN_RESOURCE_DIR=<repo>, QT_PLUGIN_PATH=<Qt>/plugins, QML_IMPORT_PATH=<Qt>/qml, <Qt>/bin on PATH, QT_QPA_PLATFORM=offscreen; pytest with `--confcutdir=test/parity_ui` and PYTHONPATH=test:. so test/conftest.py (which needs the hybrid's gremlin_ui module) is not loaded.

## 6. Order for the rest (T, J2 and J3)

Family size, tool cost and what the screen owners need first: E (rest, after W1-W3), H and L (text pages; need W1
and W5 only), then D, C, B, K (need W7 and W8), then G and F (the large ones: 213 and 111 tests, need W5), then M
and the journeys last (they need most of the tools). A family moves in the same batch as its screen's Rust backend
(rust-port-stage-j.md section 4, recipe step 3), so each screen's tests run on both programs before its Python
backend goes.

## 7. Open questions for the lead / user (none decided here)

1. Family N (10 files, 50 tests): QML piece harnesses with stand-in models. They test shipped QML, not Python.
   a) keep PySide6 as a development-only test dependency (not shipped) so they stay as they are (recommended: the
   QML files do not change and the Qt version is pinned to PySide6's); b) port them to Qt Quick Test
   (`qmltestrunner`); c) retire them. D-RUST-J-WINDOW-TESTS says only tests of Python internals retire.
2. Journey j11 (random steps through page model slots, fixed seeds): a) rewrite as random walks over the window
   tools once W2 and W5 exist; b) keep as cargo tests of the models (Rust has the models); c) retire.
3. W7 (a test rig) and W8 (dialog answers) are `test.*` calls: new test-mode commands need the user's approval
   under spec 13 S37 (a spec change). Not added here.

## 8. Appendix: the files of each family

### J journeys (in-process Python story)

`journeys/_harness.py` (script); `journeys/test_fake_vjoy_threads.py` (1); `journeys/test_j00_rig_smoke.py` (2); `journeys/test_j01_edit_save_run.py` (4); `journeys/test_j02_modes_while_running.py` (4); `journeys/test_j03_device_pack_undo.py` (4); `journeys/test_j04_twin_sticks.py` (5); `journeys/test_j05_device_mapping_editor_recovery.py` (4); `journeys/test_j06_history_restore.py` (8); `journeys/test_j07_keyboard_page.py` (4); `journeys/test_j08_macro_stop.py` (3); `journeys/test_j09_delete_device_and_back.py` (4); `journeys/test_j10_tempo_stop.py` (3); `journeys/test_j11_random_list_pages.py` (5); `journeys/test_j12_osc_stays_on_loopback.py` (3); `journeys/test_j13_multi_device.py` (7); `journeys/test_j20_device_mapping_editor_device_folders.py` (3)

### A control API window panel

`test_control_api_windows.py` (20)

### B Device Mapping Editor and planes

`device_mapping_editor_lifecycle_smoke.py` (script); `device_mapping_editor_print_area_smoke.py` (script); `device_mapping_editor_shared_pieces_smoke.py` (script); `device_mapping_editor_testlist_smoke.py` (script); `device_mapping_editor_window_smoke.py` (script); `device_reconnect_smoke.py` (script); `dme_audit_fix_cmd_smoke.py` (script); `help_showme_device_mapping_editor_smoke.py` (script); `pan_cursor_smoke.py` (script); `planes_print_smoke.py` (script); `planes_window_smoke.py` (script); `print_export_window_smoke.py` (script); `ps_match_smoke.py` (script); `rig_editor_harness.py` (script); `test_audit3_modes.py` (7); `test_audit3_screens.py` (6); `test_device_mapping_editor_colours.py` (3); `test_device_mapping_editor_lifecycle.py` (1); `test_device_mapping_editor_print_area.py` (10); `test_device_mapping_editor_shared_pieces.py` (9); `test_device_mapping_editor_testlist.py` (1); `test_device_mapping_editor_window.py` (1); `test_device_reconnect.py` (5); `test_dme_audit_fix_cmd.py` (6); `test_editor_load_error.py` (4); `test_help_showme_device_mapping_editor.py` (5); `test_module_setup_import_notice.py` (6); `test_module_setup_photo_edit.py` (2); `test_module_setup_redo_key.py` (3); `test_pan_cursor.py` (1); `test_planes_print.py` (9); `test_planes_window.py` (4); `test_print_export_window.py` (14); `test_ps_match.py` (30); `test_tool_window_size_once.py` (2); `test_undo_delete_mode.py` (9)

### C Device cards, Device Library, device images

`b2_card_smoke.py` (script); `device_image_e2e_smoke.py` (script); `device_library_CU_menus_smoke.py` (script); `device_library_LU_window_smoke.py` (script); `device_photo_render_smoke.py` (script); `home_cards_smoke.py` (script); `rename_library_smoke.py` (script); `test_b2_card.py` (2); `test_card_cant_send.py` (6); `test_card_resize_not_scroll.py` (2); `test_device_folders_setup_ui.py` (8); `test_device_image_e2e.py` (12); `test_device_image_setup.py` (11); `test_device_library_CU_menus.py` (16); `test_device_library_FM2_window.py` (6); `test_device_library_FM_window.py` (6); `test_device_library_LU_window.py` (15); `test_device_map_card_live_stamp.py` (2); `test_device_photo_render.py` (9); `test_home_card_counts.py` (1); `test_home_card_drag.py` (2); `test_home_card_size.py` (1); `test_ld_card_image_e2e.py` (1); `test_ld_card_image_menu.py` (2); `test_lib_restore_builtin_e2e.py` (1); `test_library_menu_refresh.py` (3); `test_rename_library.py` (10); `test_viewer_chip_names_fit.py` (1)

### D Export / Import Device (pack)

`b2_e2e_smoke.py` (script); `b2_win_smoke.py` (script); `device_pack_window_smoke.py` (script); `handson_G3_pack_smoke.py` (script); `test_b2_e2e.py` (11); `test_b2_win.py` (7); `test_device_pack_restore_import_words.py` (3); `test_device_pack_window.py` (11); `test_handson_G3_pack_window.py` (5); `usability_smoke.py` (script)

### E History window

`handson_G2_history_smoke.py` (script); `history_ask_dialog_smoke.py` (script); `history_clear_ui_smoke.py` (script); `history_diff_window_smoke.py` (script); `history_stable_smoke.py` (script); `history_window_smoke.py` (script); `test_handson_G2_history_heading.py` (3); `test_history_ask_dialog.py` (5); `test_history_clear_ui.py` (6); `test_history_diff_window.py` (7); `test_history_window.py` (5); `test_history_window_stable.py` (5)

### F Screen Saver Mode window

`ssm_ui_smoke.py` (script); `test_ssm_e2e.py` (47); `test_ssm_ui.py` (64)

### G Response Curve and Sensitivity editors

`rc_ctx_smoke.py` (script); `rc_e2e_smoke.py` (script); `response_curve_editor_smoke.py` (script); `sensitivity_window_smoke.py` (script); `test_condition_editor_qml.py` (3); `test_rc_ctx.py` (1); `test_rc_e2e.py` (12); `test_response_curve_editor_ui.py` (46); `test_sensitivity_window_e2e.py` (70); `test_sensitivity_window_ui.py` (65); `test_switched_on.py` (16)

### H Options window and settings pages

`leave_text_windows_smoke.py` (script); `option_models_smoke.py` (script); `test_appearance_bindings.py` (4); `test_appearance_details.py` (5); `test_config_pages_shared_pieces.py` (3); `test_final_09.py` (10); `test_find_clear_resets.py` (2); `test_find_uses_menus.py` (4); `test_leave_text_windows.py` (8); `test_option_models.py` (2); `test_options_search_model.py` (2); `test_options_window_models.py` (6); `test_osc_options.py` (4); `test_page_appearance.py` (1); `test_ui_scale.py` (6)

### I OSC page, monitor, Module Setup

`handson_F8_osc_close_smoke.py` (script); `osc_page_companion_smoke.py` (script); `test_handson_F8_osc.py` (1); `test_home_osc_card_line.py` (1); `test_osc_batch3_qml.py` (7); `test_osc_companion_check.py` (11); `test_osc_e2e.py` (4); `test_osc_encoder_ui.py` (5); `test_osc_feedback_ui.py` (5); `test_osc_monitor.py` (5); `test_osc_monitor_panel.py` (1); `test_osc_page_companion.py` (4); `test_osc_qml.py` (3); `test_osc_tabs.py` (8); `test_osc_targets.py` (7); `test_osc_uimodel.py` (10)

### K Hardware tool windows (HidHide, Calibration, Device Info, Reset, Drivers, Xbox, Input Tester)

`b1_xbox_face_smoke.py` (script); `device_reset_ui_smoke.py` (script); `drivers_window_smoke.py` (script); `handson_F3_windows_smoke.py` (script); `hidhide_tester_page_smoke.py` (script); `input_tester_buttons_smoke.py` (script); `input_tester_ui_smoke.py` (script); `test_b1_xbox.py` (4); `test_calibration_raw_read_only.py` (1); `test_calibration_redo_key.py` (1); `test_calibration_shared_pieces.py` (1); `test_device_reset_e2e.py` (11); `test_device_reset_ui.py` (9); `test_drivers_window.py` (25); `test_handson_F3_windows.py` (3); `test_hardware_layout.py` (14); `test_hidhide_busy.py` (5); `test_hidhide_restart_warnings.py` (12); `test_hidhide_tester_page.py` (13); `test_input_identifier_cached.py` (4); `test_input_listener_rust.py` (7); `test_input_tester_buttons.py` (5); `test_input_tester_ui.py` (15); `test_input_viewer_short_press.py` (1); `test_pages_fit.py` (4); `test_tools2_shared_pieces.py` (1); `test_trace_clear_file.py` (10); `test_xbox_output_view.py` (18); `test_xbox_pad_short_press.py` (1); `test_xbox_setup.py` (6); `test_xbox_viewer_driver_check.py` (8); `xbox_output_view_smoke.py` (script); `xbox_setup_smoke.py` (script)

### L Log, trace, diagnostics, Help, What's New, Update

`handson_D11_diagnostics_smoke.py` (script); `help_book.py` (script); `help_list_smoke.py` (script); `live_log_view_smoke.py` (script); `one_help_window_smoke.py` (script); `test_diagnostics_ui.py` (6); `test_error_capture.py` (5); `test_help_list.py` (10); `test_help_search_bar.py` (1); `test_help_topics_script.py` (2); `test_live_log_rust_races.py` (6); `test_live_log_view.py` (3); `test_one_help_window.py` (6); `test_program_fixes.py` (17); `test_trace_tab.py` (10); `test_ui_rust_bridge.py` (2); `test_update_notes_window.py` (7); `test_whats_new_qml.py` (3)

### M Main window, pages, menus, tray

`home_right_click_smoke.py` (script); `menus_smoke.py` (script); `side_panel_smoke.py` (script); `test_batch2_b3_typing.py` (1); `test_batch2_b5a_screens.py` (1); `test_batch3_C1.py` (21); `test_cant_send.py` (12); `test_cant_send_all.py` (9); `test_control_menu.py` (3); `test_control_tree_read_only.py` (1); `test_device_bindings_page_qml.py` (5); `test_handson_F4_shell.py` (4); `test_home_band.py` (7); `test_home_compact_thumb.py` (1); `test_home_image_menu.py` (5); `test_home_right_click.py` (2); `test_keyboard_layout.py` (16); `test_list_appearance.py` (5); `test_load_and_rename_safety.py` (3); `test_logical_selector_binding.py` (1); `test_memory_release.py` (5); `test_menus.py` (6); `test_notice_hub.py` (9); `test_output_picker_keeps_wire.py` (8); `test_owner_notices_e2e.py` (10); `test_qt_property_getters.py` (2); `test_row_bindings.py` (7); `test_row_group_details_view.py` (1); `test_rows_cant_send.py` (7); `test_rust_backend_gil.py` (1); `test_rust_space_key.py` (6); `test_side_panel.py` (16); `test_stage1_runtime.py` (34); `test_tool_windows_fit.py` (1); `test_tray_memory.py` (4); `test_tray_window_sync.py` (4); `test_usability_fixes.py` (6); `test_vjoy_selector_loads.py` (1); `test_window_trace.py` (11); `test_wire_label_cant_send.py` (4)

### N Stand-alone QML piece harnesses (stand-in models, no program window)

`test_confirm_dialog.py` (2); `test_float_spin_box_format.py` (1); `test_folder_memory.py` (8); `test_leave_text.py` (14); `test_message_line.py` (1); `test_model_factory.py` (8); `test_one_tooltip.py` (2); `test_rename_field.py` (12); `test_search_box.py` (1); `test_shared_pieces.py` (1)

### ? unassigned


