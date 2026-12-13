# Window audit of the Rust program (batch 8 build, test mode, off-screen)

Agent WIN-AUDIT, 2026-12-13, 08:48 to 09:04 (16 min; no timing data existed, guess was 30-60 min).
Part of `claude/plans/rust-port-full-audit.md` step 1. Early-look findings: `claude/audits/2026-12-13-early-look-findings.md`.

## How it was run

- Copy of the batch 8 build (`scratchpad/winaudit_app`), `GREMLIN_RESOURCE_DIR=.../b8_res`, `--test-api` (control API is always on in test mode), fresh `USERPROFILE` under `scratchpad/winaudit_profile`.
- `QT_QPA_PLATFORM=offscreen`. Two things the off-screen run needs that the b8 build folder does not have:
  1. `platforms/qoffscreen.dll` (the build ships only `qwindows.dll`; the first start printed `Could not find the Qt platform plugin "offscreen"` and hung with no window). Copied from `C:\Qt\6.11.2\msvc2022_64\plugins\platforms` into my copy.
  2. `QT_QPA_FONTDIR=C:\Windows\Fonts`. Without it, Qt prints `Cannot find font directory ...\lib\fonts` and every text is drawn blank with made-up widths (the first pass showed a false text overflow in the Device Mapping Editor banner that vanished with fonts).
- Driven with `gremlin_ctl`: `windows`, `commands`, `run-command` (all 41 ids), `window read ... details` (x, y, width, height per item), `window press/click/screenshot`, plus the logs folder (`qt.log`, `system.log`). Three program starts in all; each closed with `file.exit` and its process checked gone. Another `gremlin_app.exe` (pid 24200, folder `walka_app`) runs on the PC; I did not touch it. The pid 31208 named in the brief was not running.
- A small checker (`scratchpad/wa_an.py`) scanned every `details` read for NaN, negative size, zero-size items with text, and text outside the window.

## Result in one line

27 windows opened and read; no "unknown type" or load error anywhere; no NaN geometry on any visible window; the Device Mapping Editor opens and both side panels draw at their real width. Found 2 QML binding loops, several state inconsistencies between windows, a few layout oddities, and several holes in what the control API can see.

## Table: window -> opened? -> problems -> likely cause

| Window (command) | Opened | Problems (evidence) | Likely cause file |
|---|---|---|---|
| Main window, Home (`view.home`) | yes | Layout "Single list" shows two card columns that end at x=588 of 800 (cards do not fill the row; see screenshot `main_home.png`). Toolbar row "Profile running: stop it to edit" on Device Bindings overflows the 800 px window (x=695 w=194). | `qml/Home*.qml` card grid; Device Bindings toolbar `qml/` (unverified file) |
| Main, Device Bindings (Test Stick, Keyboard, OSC, Logical pages via the < > arrows) | yes | Test Stick page: "No inputs are claimed ... choose Module Setup" (list empty because test mode creates no module for the fake stick; see list-of-gaps below). Appearance panel is open by default and covers the right 45% of the page (Hide Appearance). | test-mode device setup `native/crates/app/src/test_mode.rs` |
| Main, Output View (vJoy 1) | yes | none (axis bars, pads drawn) | |
| Main, Xbox Output View (`view.xboxOutput`) | yes | none in the read; page loaded | |
| Main, Logical Device / OSC / Keyboard pages | yes | none; OSC page has "OSC Monitor" folded strip | |
| Command Palette (`view.palette`) | yes (popup, not in `windows`) | Once open it could not be closed through the API: `window key Escape`, `Return` and clicks outside did nothing, and it blocks all main-window clicks. Cannot tell if that is the key injector or the program. It is also invisible to `windows`. | `qml/CommandPalette*.qml` or `native/crates/ctl` key path |
| vJoy Viewer (`tools.vjoyViewer`) | yes | none (shows the "No input module sends to a vJoy output yet" empty text, correct for a fresh profile) | |
| Input Tester (`tools.inputTester`) | yes (a modal message) | "The Input Tester could not start: Input Tester real launcher called from a test". Modal OK box blocks the main window until pressed. Expected in test mode, but it means the Input Tester can never be checked by a guard run. | `native/crates/os_win/src/input_tester_link/real.rs:58` |
| Calibration (`tools.calibration`) | yes | "No connected input module." (empty combo) | test mode has no module for the Test Stick |
| HidHide (`tools.hidhide`) | yes | Says "HidHide driver found" while Drivers says HidHide "not installed" (see Drivers). "No HID devices reported." | fake driver state split across two owners |
| Reset Devices (from HidHide) | NO (loaded, `visible=no`) | The opening button is disabled until "Gremlin-Platforms controls HidHide" is ticked; not driven. | |
| Xbox Setup (`tools.xboxSetup`) | yes | "ViGEmBus driver found 1.21.442.0" while Drivers says ViGEmBus "not installed" | same |
| Drivers (`tools.drivers`) | yes | vJoy, ViGEmBus, HidHide all "not installed" (and ticked for install) although test mode has fake vJoy 1 and ViGEm; contradicts Xbox Setup, HidHide and Device Information | Drivers page reads real install state, other pages read the fake |
| Input Module Setup (`tools.configureInput`) | yes | Axis rows are Axis 1, 2, 3, 6, 7, 8 for a stick that Device Information says has 6 axes (4 and 5 missing, 7 and 8 extra). Not verified whether the fake lists hardware ids. | fake stick definition `native/crates/drivers/src/fakes.rs` |
| Output Module Setup (`tools.configureOutput`) | no window appeared | Command returns "ran: yes" but opens nothing and the page stays where it was (stayed on Logical Device). Possibly needs a selected output. Unverified. | command wiring in `native/crates/ui` (unverified) |
| Device Information (`tools.deviceInfo`) | yes | "Device ID" column (x=740, w=320) is outside the 760 px window; only reachable by the horizontal scrollbar. Both rows show Joystick ID -1. | `qml/DialogDeviceInformation*.qml` |
| Device Library (`tools.deviceLibrary`) | yes | Footer "Library folder:" text (x=563, w=380) runs past the window; elided with "...". Four rows listed (Test Stick, Keyboard, Logical Device, OSC; vJoy 1 and Xbox are not listed, probably by design). | footer in the Device Library QML |
| Export / Import Device (`tools.devicePack`) | yes | "This device has no module file yet." Export disabled (no module). Fine. | |
| Device Mapping Editor (`tools.deviceMappingEditor`) | yes | Opens with no device ("No device chosen"). After File > Device > Test Stick: "View only", no module. After File > Edit Mapping: Chips panel open (x=0 w=260 h=692) and pinned, Layers opens by View > Layers at x=478 w=300, grip/strip items sized. No NaN. `poolFilter` is 278 wide inside a 260 panel (x=9..287; clipped, visible in the screenshot). View > Properties toggles but its check stays "no" after pressing and the panel looks unchanged (possibly needs a selection; the item says enabled). **QML warning at open:** `DialogDeviceMappingEditor.qml:19:1 Binding loop detected for property "keysHere"` (line 2302). | `qml/DialogDeviceMappingEditor.qml:2302` (keysHere reads `_shortcutsWin.visible/activeFocus` and `_optionsWin...` while those windows read it back through `onVisibleChanged`) |
| Device Map Options (Edit menu) | yes | none when visible (360 high, no negative sizes). When hidden, its panel reports width -16, height -36 (parent 0): harmless but the same hidden-window sizes would fail a naive check. | |
| Keyboard Shortcuts (Help menu) | yes | none when visible; when hidden the list reports width 0 | |
| Print & Export (File menu) | yes | none when visible; hidden it reports width -24 | |
| Auto Mapping Tool (`tools.autoMappingTool`) | yes | Input module / Output module pickers empty (no module exists in a fresh test profile) | |
| Manage Modes (`tools.manageModes`) | yes | none | |
| Search (`tools.search`) | yes | "0 uses in 0 profiles" (fresh profile) | |
| Health (`tools.health`) | yes | "0 problems in 0 profiles" | |
| OSC Monitor (`tools.oscMonitor`) | yes (main page OSC tab with folded strip) | OSC monitor filter field `oscMonitorFilter` width 0 at x=204 (strip folded) | |
| Screen Saver Mode (`tools.screenSaverMode`) | yes | **QML warning:** `WindowScreenSaverMode.qml:402:9 TabBar: Binding loop detected for property "implicitWidth"` x3, at `theme/GremlinStyle/TabBar.qml:14`. Cause: the three `FullTab`s are `width: _tabs.width / 3` while TabBar.implicitWidth takes the max of the content width. Devices and Wake PC tabs have only 3 texts each (Devices "No devices yet"). | `qml/WindowScreenSaverMode.qml:402`, `theme/GremlinStyle/TabBar.qml:14` |
| History (`tools.history`) | yes | "No saved changes to show." (nothing saved yet in the temp profile) | |
| Options (`tools.options`) | yes | All 11 pages (General, Interface, Actions, Profiles, Home, OSC, Folders, Startup and macros, vJoy, Scripts, History) read with no problem. Setting "Allow other programs" reads off while the control API is on (test mode forces it on). | option read for test mode |
| Live Log Reader (`debug.liveLog`) | yes | System log shows `READ ... modules\xbox 360 controller\module.json | missing` twice (a read of a module file that was never created) | `viewConfigJson` of the output module |
| Tracing (`debug.tracing`) | no window | toggles; opens nothing | |
| Save Window State (`debug.saveWindowState`) | n/a | writes the window state into `system.log`. Useful: "pages:" line lists `unloaded or failed` pages; in this run it listed pages simply not visited, so it cannot be used as a failure signal. | |
| Help (`help.guide`) | yes | none | |
| What's New (`help.whatsNew`) | yes | none | |
| About (`help.about`) | yes | none | |
| Red debug frame (`qml/DebugFrame.qml`, item `gremlinDebugFrame`) | n/a | Present in every window's read while the Live Log was open, full window size, DEBUG badge at x=354 y=3. In screenshots taken then (Screen Saver Mode, Manage Modes) no red edge and no DEBUG badge are painted. Absent when the Live Log has not been opened. So the program says "active" but off-screen draws nothing; I cannot tell from the read whether it is invisible or just unpainted. The early look's red frame is probably this. | `qml/DebugFrame.qml`, `native/crates/ui/src/debug_mode_model.rs` |

## What the early-look findings turned into

- Unknown QML types / Device Mapping Editor not opening: **not reproduced** in b8. `qt.log` has no "is not a type", "unavailable", "ReferenceError" or "TypeError" line in any of the three runs; the Editor opened and showed its panels.
- Side panels drawn ajar from a NaN width: **not reproduced** (no NaN in any read; Chips x=0 w=260, Layers x=478 w=300, folded Layers strip x=771 w=7, body x=771 w=300 as a slide-out). Hidden windows do report negative widths (-16, -24, -43), which a guard must ignore.
- Row fill / slider: one lead only (Home cards stop at x=588 in an 800 window). I did not find a slider fault; the Layers panel opacity slider draws.
- Red frame: see the DebugFrame row above (unresolved).
- Command Palette cannot be closed (K4): **closed 2026-12-13 (K4-PALETTE, fu21-k4 8461fb4fa), not a program fault.** Live run of b9: the palette's search box has the focus, so the first Esc is the leave-text filter's (01 S134: it leaves the box and stops the Esc) and the second Esc closes the palette; a click outside closes it, Enter on a command runs and closes it, and `file.exit` with it open ends the program. This run pressed one Esc, then Enter in a palette whose box had been left. The guard (`window_audit.rs`) now closes it with Esc twice; its `KNOWN` list (TMP-995) is gone. Open question for the user: after the first Esc, Up/Down/Enter do nothing until the palette is closed (S68 vs S134).

## Windows and dialogs not reached

- Input Tester: refuses in test mode ("real launcher called from a test"); only the message box was read.
- Reset Devices: the opening button is disabled in test mode (HidHide not controlled).
- Native file dialogs: Load Profile, Save Profile As, Open Folder, Add Image, Import Picture, Export (system pickers; `gremlin_ctl` cannot see them).
- Save Diagnostics, Check for Updates (update check is off in test mode).
- Content of windows that need a real module or profile: Calibration with a module, Auto Mapping Tool with modules, Device Bindings rows, Print preview content, the action/condition dialogs (Sensitivity, Response Curve and so on). A fresh test profile has none; they need seeded data.
- Command Palette: opened, but I could not drive or dismiss it through the API.
- Tray, notifications and message boxes shown only on real events.

## Holes in what the control API can see (these hide problems)

1. `window read` lists items without their `visible`, `opacity` or `z` (the red-frame item is listed whether or not painted). Add `visible` and `opacity` to `details`.
2. Popups (Command Palette, menus, combo popups) are not in `windows`.
3. Binding-loop and QML warnings land only in `qt.log`, not in `system.log`, and not in any API call (`log` shows the system log).
4. The Window State dump's "unloaded or failed" mixes "never visited" with "failed".
5. Key injection (`Escape`, `Return`) did not reach the Command Palette.

## Proposal: permanent guard test (proposal only, nothing written)

**Name:** `window_audit` (Rust integration test, one test binary plus a small checker module).
**Where it lives:** `native/crates/app/tests/window_audit.rs`, helper `native/crates/app/tests/support/window_audit.rs`. It starts the program the way the existing app end-to-end tests do (test mode, off-screen) and drives it through the control client in `native/crates/ctl` (a library call, not the Python tool).

**What it opens:**
1. Start the real `gremlin_app` in test mode, off-screen, with a temp `USERPROFILE`, `GREMLIN_RESOURCE_DIR` set, and `QT_QPA_FONTDIR` pointing to a fonts folder that ships with the test (so text metrics are real).
2. Run every command id returned by `commands` (all 41) in turn, wait for the window list to settle, then `window read ... details` for every window with `visible=yes`.
3. Drive the known sub-surfaces by name: Device Mapping Editor (File > Device > Test Stick, File > Edit Mapping, View > Layers, View > Properties, Edit > Device Map Options, Help > Keyboard Shortcuts, File > Print Export), every Options page button, every Screen Saver Mode tab, the Device Bindings < > arrows, and a Home card Output View button.
4. Seed a module for the Test Stick in the temp profile (so Calibration, Auto Mapping, Input Module Setup and Device Bindings show real rows).
5. Press OK on any modal message and then confirm the main window answers again.

**What fails it:**
- Any new line in `qt.log` other than an allow-list with a TMP-style tracker entry (binding loop, "is not a type", "Cannot assign", "ReferenceError", "TypeError", "unavailable", "Cannot read property", "file not found"). Today the allow-list would hold the two binding loops above until they are fixed.
- A visible window or any item with NaN, infinite, negative or zero size while it has text; text items outside their window (excluding named scroll areas); a side panel whose `open` state and drawn width disagree (needs the `visible`/`open` property exposed, see hole 1).
- A window that a command should open but does not appear within a bound (Output Module Setup, Tracing, Palette are the three to decide on).
- Empty lists that must have fake rows (Device Information, Device Library, Home cards, Input Module Setup axis list, vJoy viewer after a binding) once the module seed exists.
- Text matching `TODO`, `not wired`, `not implemented`, `undefined`, `[object`.
- State inconsistencies: the three "driver found" facts (Drivers, Xbox Setup, HidHide) must agree.
- Hidden windows are skipped (they report negative sizes).

**How the batch build runs it:** as one extra step of the batch builder after the full suites and lint, against the freshly built `gremlin_app.exe` and the batch's resource folder (not through `cargo test` hand-run: it must go through `cargo test -p app --test window_audit` so the real-port guards stay on, per the tests-only-via-cargo-test rule), under a hard time limit (about 3 min), with `qt.log` and the per-window reads copied into the batch folder as evidence. It also needs `qoffscreen.dll` in the batch's app folder (copied by the batch builder from the Qt install; the b8 build does not ship it) and the fonts variable.

**Needed before it can be written (small API changes, would need the user's go):** `visible`/`opacity` in `window read details`, popups in `windows`, QML warnings also reachable by `log`, a way to dismiss the Command Palette by key, and a seeded-module option in test mode.

## Files kept

Raw reads and logs: `scratchpad/wa_out/` (`d2/` per-window details, `logs_run1..3/`, `pg/`, `dme/`, `opt/`); screenshots `scratchpad/winaudit_shots/`; checker `scratchpad/wa_an.py`.
