# Full check 2026-12-14: 01 App shell (agent FC-SHELL)

Start 12:36, end 12:48 (about 12 min). Build `E:\RustBuild\batch-names-app` (version.json 2.0.1), resources `E:\RustBuild\batch-names-res`.
Setup: off-screen, own USERPROFILE `scratchpad\fc\FC-SHELL\home`, `--test-api`, driven with gremlin-ctl. Copy restarted 7 times (restart,
arguments, bad settings files); all my processes ended (one by `file.exit`, the one whose control endpoint a second copy overwrote by Stop-Process of its own pid 412).
Screenshots: `scratchpad\fc\FC-SHELL\shots\`.

Result: 25 PASS, 6 FAIL/suspect, 22 NOT TESTABLE (off-screen, API or real Windows needed). Not every S-number was tried (time); the untried ones are in "Not testable / not tried".

| Spec | What I did | Result | Evidence |
|---|---|---|---|
| S5 | Fresh home, started | PASS | `Gremlin Platforms` with api, device library, export, history, logs, modules, profiles, scripts, tester, configuration.json |
| S8 | `--profile nonexist.xml` | PASS | system.log "--profile not found"; error box "Profile not found. ... The last profile used was opened instead." (see F2 for its layout) |
| S9 | Moved last profile away, started | PASS | "Last Profile Didn't Open" box with Keep / Forget It; Forget It pressed, next start asked nothing; new empty profile open |
| S10 | `--enable`; `--start-minimized` with Minimize to tray on | PASS | `--enable`: run running. Minimized: test.read_tray trayed yes, window visible no, pages unloaded, no taskbar left (log Window state) |
| S12-S15 | not driven | NOT TESTABLE | needs driver failure / broken QML |
| S18-S20 | Second copy started while first ran (same home) | FAIL (suspect) | see F4 |
| S21 | Off-screen run | PASS | file dialog answered Cancel and logged "Test mode: a file dialog was cancelled", no Windows boxes, nothing closed. Tray: see S83 |
| S23 | GREMLIN_OFFLINE not set, but test mode | PASS | log "Update: Offline: the update check is turned off here." |
| S24 | configuration.json in home\Gremlin Platforms | PASS | file exists there |
| S25 | Wrote "banana" and "999999x" into two settings, one good change | PASS | after start: minimize-to-tray no, ui-scale 100, keep-days 45 kept |
| S26 | Truncated JSON file | PASS | `configuration.json.bad-20261214-124524` kept; defaults used; "Settings Reset" window with the copy's path |
| S27 | Empty file | PASS | no .bad file, no Settings Reset window |
| S29/S30 | Set 10 options, read file 2 s later | PASS | configuration.json updated within seconds (12:39), values present after restart |
| S34 | Changed 8 options, opened History | PASS | History lists "Changed Minimize to tray", "Dark mode", "UI scale" etc. with Options' names; Log When Not Responding not recorded |
| S35 | Fresh start, History | FAIL (suspect) | see F5: "Changed Actions offered 12:36" before I changed anything |
| S39 | Tools > Options twice | PASS | one Options window |
| S40/S40a/S202 | Opened every Options page | PASS | sidebar General, Interface, Actions, Voice Settings, Profiles, Home, OSC, Folders (+ This profile: Startup and macros, vJoy, Scripts); OSC page has one line + "Open OSC Module Setup" button |
| S41 | General page "Other" group | FAIL (suspect) | see F6 |
| S42 | General page | PASS | Startup and Tray, Devices, vJoy, Control, Diagnostics (Diagnostic logs Off/ALL/Info/Warning/Error, Warning default), History |
| S43 | Search "tray" | PASS | shows Minimize to tray and the other rows |
| S44 | `option set` + restart for bool, int, float, selection | PASS | minimize-to-tray, dark-mode, keep-days 30, device-change-behavior Stop, input names Label, compact view, default delay 0.2, ui scale 120, log-when-not-responding, check-for-updates all survived restart |
| S48 | Esc in Options | PASS | window closed |
| S50 | Clicked "Ignore Windows display scaling" | PASS | "Restart Required" Restart / Later / Cancel; Cancel put the setting back to no. Restart: test mode refuses, log "ERROR Restart failed: real ports are off" and the program quit without a new copy (NOT TESTABLE as a real restart) |
| S52 | Dark mode off | PASS | Options and main window turned light at once (shot opt_Actions.png) |
| S53 | Actions page | PASS (partly) | "27 of 27 offered", Reset to Default present; drag/reorder not tried |
| S55 | Diagnostic logs in Options | PASS (partly) | Warning default (S97); Live Log Reader side not compared |
| S58 | Toolbar at 1400 px | PASS | Home, Run, vJoy Viewer, Input Tester, Search, Health, Mapping Editor, Device Library, Logical Device, Options with captions |
| S59/S64 | Run start/stop | PASS | footer "Status: Running" / "Stopped"; state run running/stopped |
| S57 | Window titles | FAIL (suspect) | see F3 |
| S65 | Ran every one of the 41 commands in `commands` | PASS (partly) | each answered "ran: yes" (view.home "ran: no" while already on Home); windows opened: vJoy Viewer, Calibration, HidHide, Xbox Setup, Drivers, Input Module Setup, Device Information, Device Library, Export / Import Device, Device Mapping Editor, Auto Mapping Tool, Manage Modes, Search, Health, Screen Saver Mode, History, Options, Live Log Reader, Help, Check for Updates, What's New, Save Diagnostics, About. Layout commands, view.xboxOutput, view.deviceBindings, tools.logical, tools.oscMonitor ran. tools.inputTester: see F7. Output Module Setup opened under title "Input Module Setup"? Only one such title appeared for both configureInput and configureOutput: not checked further |
| S67 | Ctrl+K, F1 | PASS | palette and Help opened |
| S68 | Command Palette | PASS | list, filter, Up/Down/Enter (Ctrl+K, Down, Enter ran Load Profile; typed "Options" + Enter opened Options). Tried Enter with "Hist" and Down first once: no effect (Down moved past the only row); not a fault |
| S72 | File > Save on never-saved profile | PASS | "Save Profile As" opened; answered with test.answer_dialog, file written, profile name p1.xml |
| S74 | Error dialog | FAIL | see F2 |
| S79 | Window size after restart | NOT TESTABLE | saved window-width 1400, height 900 (I set 1400x800); restored 800x800 in test mode. Off-screen forces a size |
| S80/S75-S78 | File > Exit with Minimize to tray on and while Run is running | PASS (partly) | quit each time, process gone, "control ... off (pipe closed)". Unsaved-changes order not driven |
| S83/S84 | test.read_tray | NOT TESTABLE | fake tray: shown yes, tooltip "Gremlin-Platforms", menu "-" empty; the same stopped and running, so picture/menu not checkable. See F8 |
| S85/S87 | Minimize to tray | PASS (partly) | `--start-minimized` hid the window and unloaded pages (Window state log). Close/minimize by the X: API refuses "doesn't close the main window" |
| S96 | Logs folder | PASS | system.log, user.log, event.log, qt.log (+ logs.txt, trace.log) |
| S97 | Default level | PASS | Warning selected |
| S104 | Live Log Reader | PASS (partly) | tabs Config, Debug, Input Monitor, Trace; Clear Log, Copy All on Config |
| S110 | Debug > Tracing then toggled | PASS | tracing yes/no follows the command; DEBUG badge in Options while on |
| S114 | Help > Check for Updates | PASS | window opens: "Offline: the update check is turned off here." Try Again / Close |
| S128 | Help (F1) | PASS | one Help window, chapters (Getting started: How Gremlin-Platforms works, ... Start the program from a command line, Close the program ...). Esc closed it (S131 for Help) |
| S130 | About | FAIL | see F1 |
| S178 | Debug > Save Window State | PASS | Warning block with visible/tray/pages/recent events written to system.log |
| S203/S203a/S203b | What's New | PASS | heading + Check for Updates button; 2.0.1 tagged "Latest version" and "Installed"; 10 versions listed, then "Show more" |

## Failures

F1. About shows the wrong release name. Steps: Help > About. Expected: the build's version (S130; version.json name "Gremlin-Platforms R2", version 2.0.1). Actual: "R1 2.0.1". Severity: wrong text. Owner (unverified): About text built from a fixed "R1" string.

F2. Error dialog is wider than the window, so its OK button can't be reached by mouse. Steps: start with `--profile missing.xml` in an 800x800 window. Expected: S74 an error dialog whose details wrap and can be copied. Actual: ErrorDialog 960x600 at x=-80; message text is cut off on both sides (shot `shots\args.png`), the OK button sits at x=809 (outside the 800-wide window); Escape does not close it; only `window press OK` did. Severity: wrong result at small window sizes (in a user's real, larger window it may fit; unverified). Owner (unverified): `qml/ErrorDialog.qml` fixed width.

F3. Window title lacks the program name and version. Steps: `gremlin-ctl --json windows` (and `window` names) show titles "Untitled", "p1.xml", "Options", "Help". Expected: S57 "Gremlin-Platforms R2 <version> - name" for every window. Actual: bare names (QML title uses `backend.windowTitle`, which returned only the profile name). The real Windows title bar can't be seen off-screen, so this may be added later by native code. Severity: unverified; check on the installed program.

F4. Second copy started instead of cancelling. Steps: copy A running (`--start-minimized`), start copy B with the same USERPROFILE. Expected: S18/S21 off-screen: scan once, answer Cancel, B does not start. Actual: B started (log "Test mode ..." and "control ... on" at 12:43:56), took over `api\endpoint.json` (A became uncontrollable, endpoint left stale after B was killed). Severity: wrong result (unverified: may be intended in test mode where the lock is skipped).

F5. History gets a change before the user changes anything. Steps: fresh home, start, open History: "Changed Actions offered 12:36 · Settings" (time of start; I had only opened windows from the command list, including Options). Expected: S35 first appearance is not a change; S34 only user choices. Actual: an "Actions offered" change is recorded. Severity: wrong result (minor). Owner (unverified): Add Action Menu list setting (`action-priorities`/Actions offered) saved when Options first built.

F6. A Device Mapping Editor setting shows under General > "Other". Steps: Options > General, scroll to the end: group "Other": "Device map picture folder" ("Folder Choose Photo and Import Picture last took a picture from."). Expected: S41 the Device Mapping Editor's settings only in Device Map Options. Actual: shown in General. It is not in `options` list, so it is a special row. Severity: cosmetic/spec mismatch (unverified).

F7. Input Tester launched from the installed program folder. Steps: `run-command tools.inputTester` in my copy. Actual: process "C:\Users\Stacie\AppData\Local\Programs\Gremlin-Platforms\Gremlin Input Tester.exe --gremlin-dir C:\Users\Stacie\Gremlin Platforms" (pid 21744, created 12:37:51, the second my command ran) appeared, no window listed in my copy. It points at the user's real data folder and the installed program, not my copy. Not confirmed it was mine (my home also got `tester\expected.json`); I did not touch it. Severity: unverified; if mine, a copy launches the wrong program and data dir.

F8. Tray menu empty and tray state the same stopped/running in test mode (`test.read_tray`: menu "-"). S84 expects Show/Hide, Run Profile/Stop Profile, Exit; S83 two pictures. May only be the test fake not reporting them.

Other findings from logs:
- qt.log (cause: clicking "Ignore Windows display scaling"): `qt.qml.binding.removal: Overwriting binding on CheckBox_QMLTYPE_49::checked at qml/OptionWindowsScale.qml:65 ... bound at OptionWindowsScale.qml:31` (cosmetic, a binding replaced by an assignment).
- qt.log: "This plugin does not support raise()" (offscreen only).
- system.log ERROR: "Restart failed: real ports are off" (test mode, expected).
- Actions page: "Reset to Default" button touches the window's right edge and "Pause and Resume" nearly does (shot `opt_Actions.png`); cosmetic.

## Not testable / not tried
- S1-S4, S6, S11-S16, S22, S28, S31-S33, S36-S38: need a real Windows start, driver failure, or only Rust tests cover them (not tried).
- S45-S47, S49, S51 (UI scale slider while Windows scaling on), S54: not driven by hand this time (only option set).
- S57 real title bar, S60-S63 (narrow window layout, Mode list), S66, S69-S71, S75-S77, S81-S82, S154: need unsaved edits and dialogs; not driven.
- S83-S89 tray clicks, balloon, Explorer restart, monitor reconnect: no way to click the tray or close the main window through the API.
- S98-S103, S105-S111, S112-S113 (5 s freeze watchdog), S115-S123 (updates need network; test mode offline), S124-S126 (moving folders), S132-S145 (shared UI pieces), S146-S151 and S174-S186 (tracing), S157-S172 (Search), S173, S187-S198 (installer, drivers, real tray): not tried in this time box; other agents cover Search and tracing pages.
- S117 Update Now, S193/S194 Start with Windows (registry): no.
