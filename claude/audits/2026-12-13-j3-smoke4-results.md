# J3-SMOKE4 results (branch fu21-j3, tip 864c8e7e6; started 06:07, ended 06:16)

Setup: `smoke_app/gremlin_app.exe` copied from `E:/RustBuild/j3/debug` (built 06:09, after the last code commit d571c98bb at 06:06).
Off-screen (QT_QPA_PLATFORM=offscreen, QT_QPA_FONTDIR=C:/Windows/Fonts), fresh temporary USERPROFILE `s4_profile` under the
scratchpad, `--test-api`, GREMLIN_TEST_HANG_LIMIT=600, "Twin Stick" plugged by `test.plug`. Driven with the Poetry venv
`python -m gremlin_ctl`. Profiles (scratchpad `s4/`): `s4_a.xml` (Test Stick Button 1 -> Map to vJoy button 5, Button 3 -> Change Mode
Combat, Button 4 -> Load Profile `s4_b.xml`; modes Default, Combat), `s4_b.xml` (Button 1 -> Map to vJoy button 7), `s4_all.xml` (golden
`actions_all.xml` with the device id of Test Stick and startup mode Default). Ended with `run-command file.exit`; log "Terminating
Gremlin"; no gremlin_app process left. Nothing on the user's screen.

Method note: `INFO` lines such as "Edit refused: the profile is running" reach system.log only when the Diagnostic logs level is Info
(Live Log Reader, bottom row; the saved default is Warning, as in Python). The edit-lock lines below were read after setting Info
in the temporary profile.

Summary: 1 PASS, 2 PASS (2 findings: macro delay not locked yet, logged ERROR for Add Script), 3 PASS, 4 PASS, 5 skipped (not merged).

## 1. Start and exit clean: PASS
- system.log after start: one WARNING ("Test mode: fake joystick driver, vJoy, ViGEm, key and mouse output, and clock") and one ERROR
  (`TODO (TMP-83): ... profile_qml::install is not wired to its Rust owner yet (J3)`, the known line). No other ERROR/WARNING at start.
- No hook lines; test mode installs the fakes only (first WARNING). Watchdog: option `global/general/log-when-not-responding` is
  `no`; with it set yes (process has 15 threads) and back to no, no watchdog line is written either way (silent). I have no
  direct view of the wiring (beat timer thread) beyond that; thread names are not readable from here.
- Exit: `file.exit` ends the process at once; "control from other programs is off (pipe closed)", "Terminating Gremlin".

## 2. Edit lock (spec 04 S49): PASS, two findings
Loaded `s4_a.xml` (md5 a358ccd9...), `run.start` (`run: running`).
- Action editor: while running the pane (opened before the Run) shows "Profile running: stop it to edit" at its foot, all fields greyed
  (label, Press/Release, vJoy device/button, Invert activation), no OK button. Keys sent into it changed nothing. (A double-click on
  an action row that was done while already running did not open a pane; opening is possible when the Run starts with the pane open.)
- Manage Modes: opens with an amber "The profile is running." note; Add Mode, delete and "Inherits from" greyed (enabled=no); the
  pencil is greyed; clicking a mode name did nothing.
- Startup Mode (Options, This profile, Startup and macros): the box can be opened and "Combat" picked, and it then displays Combat;
  `state` stays `unsaved: no`; after closing and reopening Options it reads Default again; system.log (Info) has
  "INFO Edit refused: the profile is running". (Cosmetic finding F1: the box shows the refused pick and there is no running note or greyed
  look on this page.)
- Script setting: Scripts page, `test.answer_dialog` + `scriptAddButton`: refused, no row added; log "INFO Edit refused: the profile is
  running" and "ERROR addScript raised: ProfileError: Edit refused: the profile is running" (finding F2: an ERROR line for a refusal;
  no on-screen text appeared; the hidden "Add Script" window object remains hidden).
- Macro Default Delay (Options): NOT refused: typed 0.5, `unsaved: yes`. Finding F3: expected, since VJOY-LOCK (vJoy modes, initial
  axis values, macro delay) is on branch fu21-vjoylock, not merged into fu21-j3.
- Profile file: `s4_a.xml` md5 unchanged (a358ccd9...) after all refused edits (the F3 edit was in memory only, not saved).
- Mode switch during the Run: `test.send_input` Button 3 press/release -> `mode: Combat`, toolbar field reads Combat; works.
- Options and Device Library stay editable: Options > General toggle (minimize-to-tray) changed in `options` and was restored; Device
  Library window opened, no running note, Settings menu opens.
- After `run.stop`: Startup Mode pick Combat sticks (reopen reads Combat), Manage Modes "Add Mode" enabled and no running note, the
  action pane's OK button is back and the label field edit "Edited" + OK + `profile save` wrote `Edited`, startup-mode Combat and
  macro delay 0.5 to the file; no "Edit refused" lines after the stop.

## 3. Load Profile through the window (Q10): PASS
`s4_a.xml` (startup Combat after check 2; Button 4 inherits from Default) `run.start`; Button 4 press/release via
`test.send_input {"device":"7e570001-...","kind":"button","id":4,"value":1/0}`. 5 s later `state`: profile `s4_b.xml`,
`profile_name: s4_b.xml`, `run: running`, `mode: Default`; the main window title is `s4_b.xml`. The Device Bindings row of Button 4
shows the chip "s4_b.xml". Pressing Button 1 on the loaded profile holds vJoy button 7 (`test.read_outputs` buttons: 7). system.log:
"INFO OSC port not opened: the profile has no OSC inputs" (the new Run); no ERROR.

## 4. Earlier findings: PASS
On `s4_all.xml` (`profile.load`, press OK on "Open Profile", window resized 1700x3000):
- Map to Xbox pane (Button 1, "5 actions", double-click): opens; Xbox "Xbox 360 Controller", Target "B", "Invert activation" present,
  "Shared with ..." text present; log has no xbox line, no ReferenceError/TypeError.
- Keyboard parts read (finding A fixed): Button 2 pane shows "Key Combination: A + Right Control" for Map to Keyboard, the Macro's key
  steps "A" (Press/Release) and "Left", and the Condition lists a keyboard condition "A / Right Control" with Press. No
  "No translation for key" / "Invalid scan code" / "KeyboardError" lines.
- Macro flags read: Repeat Mode Count, Delay 0.25, Times 3, checkboxes Exclusive (checked), Pre-Emptive (checked), Record Inputs
  Keyboard/Mouse/Axis/Button/Hat/Timings.
- Control picker (Map to Logical Device `logicalControl`): shows "⚠ Button 4" with tooltip "Logical Device Button 4 is not Found.";
  a click opens `DropdownPopup` (first entry "Button 1").
- Only ERROR lines in this part: `No device with guid '22222222-...' exists` twice at profile load (the golden's second device is not
  plugged; same as SMOKE3); plus 4 WARNING "Action ... used by inputs of different types" lines at load (known from the golden).

## 5. Unknown action: skipped (not merged).

## Findings
- F1 (cosmetic): Options > Startup Mode shows a refused pick as if it had changed; no note or greyed state. Model and file unchanged.
- F2: a refused Add Script writes an ERROR line (`addScript raised: ProfileError: Edit refused ...`) besides the INFO line. Compare
  with Python's `_edit_refused` (unverified here); D-14 says an error is logged when made.
- F3: Macro Default Delay editable while running (VJOY-LOCK not merged; fu21-vjoylock).
- F4 (method): "Edit refused" INFO lines need Diagnostic logs level Info to appear in system.log.
