# J3-SMOKE2 results (branch fu21-j3, tip 6d236abcb; started 01:27, ended 01:39)

Setup: the smoke copy `smoke_app/gremlin_app.exe` (01:22) was built from `E:/RustBuild/j3/debug` (01:16), after the
last code merge (01:11); the tip commit only edits a test and docs, so no rebuild. Off-screen (QT_QPA_PLATFORM=offscreen),
temp USERPROFILE `s2_profile` under the scratchpad, `--test-api`, GREMLIN_TEST_HANG_LIMIT=1500, plugged "Twin Stick" via
`test.plug` (Test Stick and the fake vJoy are there from the start). Two instances (the second only for the Home photo and the
failed-start check), both ended with `run-command file.exit` (no process left). Nothing on the user's screen. Scratch files
(profiles `s2_all.xml`, `s2_nokey.xml`, `s2_tts.xml`, `s2_run.xml`, `s2_fail_a.xml`; screenshot `s2_home_photo.png`) are in
`C:\Users\Stacie\AppData\Local\Temp\claude\s\222934307005\scratchpad`.

Summary: 1 PASS, 2 PASS (with 4 findings), 3 PASS, 4 PASS, 5 PASS (the warning case itself not exercisable), 6 PASS with one
finding (highlight does not follow input while the Run is on). Main finding: test mode's key layout is the null layout, so
every key in a Map to Keyboard, a Macro or a Condition fails to read.

How the editors are reached (what J3-OWN3 could not do): `profile.load <path>` (works now) then
`run-command view.deviceBindings` then `window read <title> details` gives every item's geometry. Rows: a header row per input
(the `▸`/`▾` text is the expander: `window click` at its centre); the child row (`rowName` "N actions" or an action name) opens
its editor pane INSIDE the main window on a double-click (`window click <title> x,y left 2`, count 2). The pane lists
every action of that input's root, so one pane covers all of an input's editors. The pane is clipped to the window height, so
`window resize <title> 1700 3000` first makes every item reachable (OK sits at the bottom of the pane; `window press <title> OK`
works by text). Fields are unnamed, so they are set with `window click` on their centre then `window key "Ctrl+A 0 . 7 5 Tab"`.
The right-click menu of a row (`window click <title> x,y right`) has "Sensitivity…" for an axis row.

## 1. Home: PASS
`window read Untitled details`. Test Stick's card has an item `cardPhoto` (293x145, visible) and no "No photo" text; the other
cards read "No module photo" / "No photo". To get a module with a picture I added, in the temp folder before start, a bottom
background image node (`plane: background, shape: image, src: pictures/red.png`) to `modules/Test Stick/module.json` and a red
`pictures/red.png`; the screenshot `s2_home_photo.png` shows the red picture on the Test Stick card. (Adding the files to a
running instance did not refresh the card; a restart did. Not judged: Python reads the files when the store changes.)
Twin Stick's card after `test.plug` still reads "12 buttons 3 axes 1 hat". Cosmetic, unverified against Python: in the
screenshot the photo item is wider than its well (x=24..317 against a card that ends at x=292), so the red area runs over the
well's right border (StatusCard.qml:196-215, the `Image` has `anchors.fill: parent` with margins and `PreserveAspectFit`, so the
overflow is more likely the card's width at that moment; not investigated).

## 2. Device Bindings action editors: PASS for Map to vJoy, Response Curve, Macro, Map to Logical Device (+ control picker); Condition PASS only without a keyboard condition (finding A)
Profiles: `mainrun_smoke_profile.xml` (copy) for Map to vJoy; the golden `test/golden_files/profile/actions_all.xml` with the
device id replaced by the Test Stick's `7e570001-...-000000000001` and `startup-mode` Default (the golden starts in "Combat", where
the axis and Button 1/2 rows were empty: not a bug, only the mode) for the rest. `profile.load` shows a non-modal box titled
"Open Profile" ("Test Stick: 4 binding outputs not found") for the golden; press OK.
- Map to vJoy (Button/Axis "Treat as", vJoy 1 / Z Axis, Absolute / Relative, Speed): opens, reads vJoy 1 / Z Axis. Pressed
  Relative, then OK: `state unsaved: no` before, `yes` after (the edit is held until OK, as the pane's Python twin).
- Response Curve (Axis 1's root, pane of 5 actions): opens; reads the spline, 5 point grabs, X/Y boxes (-1.0 / 1.0), deadzone
  fields -0.95/-0.05/0.05/0.95. Pressed "Invert Curve", OK: unsaved yes; after `profile.save` the file has the curve points
  `-1.0,1.0 / -0.5,0.30000000000000004 / 0.0,-0.0 / 0.5,-0.30000000000000004 / 1.0,-1.0` against the golden's inverse.
- Map to Logical Device with its control picker (`logicalControl`, value "Axis 2"): clicking it opens a `DropdownPopup` with
  "Axis 1" / "Axis 2"; picked "Axis 1", OK: unsaved yes; saved file `logical-input-id` 2 -> 1.
- Macro (Button 2's root): opens; reads Repeat Mode "Count", Delay 0.25, Times 3, Exclusive/Pre-Emptive, Record Inputs boxes.
  Set Delay to 0.75, OK: unsaved yes; saved file `repeat-delay` 0.75.
- Condition: opens, reads "When ... of the following conditions are met", Add Condition, the TRUE/FALSE chains. With the
  golden's keyboard condition present, it fails (finding A). With the keyboard condition removed (`s2_nokey.xml`), Add Condition
  grew the list (the TRUE block moved down by 29), OK: unsaved yes.
- Sensitivity as an action (the pane's first action in Axis 1): opens and reads (Control style Center/One end, Gentle at,
  Curvature 40, Output range 80).

Findings in this check:
- A. FAIL (cause found): the keyboard-reading parts fail in test mode. Log lines for every Map to Keyboard, Macro key step and
  keyboard condition: "ERROR No translation for key 0xff available", "WARNING Invalid scan code specified: (30, False)",
  "ERROR keyCombination raised: KeyboardError: 'Invalid scan code specified: (30, False)'" and "ERROR conditions raised:
  KeyboardError: ...". The Condition pane then shows no condition rows and "Add Condition" raises the same error and adds
  nothing (no unsaved mark). Cause: `native/crates/app/src/program_owners.rs:177-182` (`layout_for(test_mode)`) gives test mode
  `NullKeyLayout`, whose scan-to-virtual answer is 0xFF (`core/src/keys.rs:283-310`); the user decided (D-J3-TEST-KEY-LAYOUT,
  handover section 13 "Not done" item 2) that test mode keeps this PC's layout, and the code does the opposite. The Run's own
  script loader already uses the Windows layout (`native/crates/app/src/test_mode.rs:1335`), so the editors and the Run disagree.
- B. Possible data change, unverified against Python: in Axis 1's pane the shared action "Label vjoy-a" (a Map to vJoy under
  the Axis Delta "Positive change", also used by Button 3) is shown as "vJoy 1 / Button 3" with "Invert activation"; after OK and
  Save the saved file had that action as `vjoy-input-type` button with `button-inverted False`, where the golden has
  axis / relative / scaling -0.3. I only pressed Invert Curve and changed the logical control; nothing in that action was touched.
  Compare with what the Python editor writes on OK for an action it did not edit (the golden `actions_all.xml` has it as an axis).
- C. Sensitivity saved from its window renames the action (see 3): label "Label sens <23>" -> "Normal" (unverified against Python).
- No ERROR/ReferenceError other than A and the TMP-83 TODO line.

## 3. Sensitivity window: PASS
Right-click on the "X Axis" row (`window click s2_nokey.xml 150,375 right`): the menu has "Sensitivity…"
(`window click ... 240,540`); window "Sensitivity — Test Stick · X Axis" opens (760x740) and reads from the saved action: One end,
Gentle at End, Curvature 40, Output range 80, Save / Cancel / Remove (`sensitivitySave`, `sensitivityCancel`, `sensitivityRemove`).
`window type <title> sensitivity_normalOutputBox 60`, Return, `window press <title> sensitivitySave`: window closes, `unsaved: yes`;
after `profile.save` the file has the axis action with `output-range` 60 (curvature 40, shape one-end, gentle-end end) and label
"Normal" (new id `...dc21`; the old action's label was "Label sens <23>"; Python's label rule not checked).

## 4. Scripts page: PASS
`run-command tools.options`; `window press Options optionsSection:scripts`; `call test.answer_dialog {"path":".../button_to_vjoy.py"}`
then `window press Options scriptAddButton`: the dialog is answered at once (no "Add Script" window left), the list gets a row
(`scriptName` "Instance 1", `scriptPath` the file, `scriptConfigure` enabled), the profile is marked unsaved. Then
`test/fixtures/scripts/bad_syntax.py`: row with `scriptLoadError` "Can't load: Syntax error, line 8: '(' was never closed. Fix
the script; it is tried again at Run.", Configure disabled; log: "Script 'Instance 1' (...bad_syntax.py) could not be loaded:
Syntax error, line 8: '(' was never closed". `raises_at_start.py`: "Can't load: RuntimeError: raised on purpose at start..."; a Run
with it logs "Script 'Instance 1' not run: ..." and starts anyway. The first smoke's dialog problem is gone (TMP-670/671 merged).
Note: both rows are named "Instance 1" (as the first one; Python names by instance count: not checked).

## 5. Text to Speech editor: PASS (no warning); the failing case could not be driven
Button 3 of the golden (moved to Default) -> pane with the TTS action: `Label tts <21>`, text field "Gear down locked"
(placeholder "Enter text to speak"), "Queue Front", Volume 25, Rate -0.50, Pitch 0.00. No text containing "speech not available"
or "unavailable" in the whole read; no "speech" line in system.log. No control call sets the speech availability, so the
"unavailable shows the warning" direction is not tested (`runtime/hosts.rs` `FakeAvailability(bool)` is fixed per run).
Where the warning would show: not found in `action_plugins/text_to_speech/TextToSpeechAction.qml` (no availability text there);
`editor_install.rs:95-98` passes `speech_available` to the editors' warnings.

## 6. Run: PASS, one finding
- `run.start` -> `run: running`, toolbar text `<B>Status: </B>Running` (and the Run button changes colour #ffffff -> #3e65ff);
  `run.stop` -> `run: stopped`, `<B>Status: </B>Stopped`. `run.start` on the empty Untitled profile also runs.
- Output follows input: `test.send_input {"device":"7e570001-...","kind":"axis","id":1,"value":0.8}` -> `test.read_outputs`
  vJoy 1 axis 3 = 0.8 (the profile maps axis 1 to vJoy 1 axis 3).
- Failed start: profile with `<input-id>abc</input-id>` (`s2_fail_a.xml`): `run.start` answers "Could not run the profile: Invalid
  input id 'abc'." (error code from gremlin_ctl), `run: stopped`, system.log "Gremlin start failed: Invalid input id 'abc'", and the
  main window's error dialog (an in-window popup, not a separate window) reads: "Error", "Could not run the profile.",
  "Invalid input id 'abc'", Copy Details, OK. A script that fails to load, or a key with a bad scan code (127), does not fail the
  start. (A profile with an unknown action type loads with a box and still runs; only the first input is shown.)
- Finding D (input highlight, unverified cause): the Device Bindings page follows a stick press only while the Run is STOPPED.
  Stopped: a press of Button 25 scrolled the list to Button 25 (Button 25 at y=738), then Button 3 scrolled back (Button 3 at
  y=364). Running (profile open, page open, option `ui/general/input-highlighting` yes): presses of Button 9, 20, 30, 5, 2 and an
  axis move changed nothing (rows stayed at the same y; no "highlight_input failed" line). `test.fire_timers` of
  `deviceBindingsJumpTimer` answers "No running timer" (the timer is not started). Reading: the events reach the page's
  `Backend.highlight_input` (`ui/src/main_window/backend.rs:684`) through the Run's feed `main_run.rs:252` `Feed::joystick` only when
  the input listener hears them; while the Run is on, the engine's raw events may not reach that feed, or one of the checks in
  `highlight_input` (holds `suspend_highlight`, `should_process`) says no. I did not trace which. Python highlights during a
  Run (`Backend._highlight_input` has no Run test; spec 02 S44, S65 only pause it for Listen and macro recording), so this is
  a probable gap; confirm with the lead before treating it as one.

## Other observations
- Window size: the main window reads 800x800 off-screen; the pane's content widens with the window (1700x3000 makes it 1700 wide).
- The error line "TODO (TMP-83): the main window's Gremlin.Profile models' port (profile_qml::install) is not wired to its Rust
  owner yet (J3)" is still logged once at start (only ERROR other than finding A and the start failure).
- Nothing in qt.log: no ReferenceError, no TypeError, no "beginResetModel" in the second instance.
- Not changed: no tracked files edited; the `mainrun_smoke_profile.xml` in the J3 scratchpad was saved over once by a test and
  restored from its backup.

## Lead note (2026-12-13 01:47): finding D is not a bug

FIX-HL checked it: Python also holds input highlighting for the whole Run (`activate_gremlin` calls `hold_input_highlighting("run")`, frozen `gremlin/ui/backend.py` 213-220, 698, 719-742), and spec 05 S131 / 03 S114 say the rows only tint while running. Rust matches (`ui/src/main_window/backend.rs` 417-423, 454, 686). Recorded on page 14 (fu21-fixhl d0f832605).

## Lead note (2026-12-13 01:50): finding E is an off-screen font artefact

CARD-PHOTO: the offscreen platform has no fonts, so labels fall back to ~1 em per letter and widen the card body; with `QT_QPA_FONTDIR=C:/Windows/Fonts` the photo fits (256 px in a 280 px card). Rust values match Python. Smokes that judge widths set QT_QPA_FONTDIR (fu21-cardphoto 878b2b0ce, page 14 note).

## Lead note (2026-12-13 02:00): findings B and C match Python

CHECK-BC (fu21-checkbc e9809028f): B: the Map to vJoy picker starts with the pane behaviour, so a shared action under Axis Delta (button behaviour) is saved as a button in Python too; only reachable from a hand-edited file; logged as PY-SHARED-VJOY-TYPE in the Python bug log. C: Python Sensitivity Save also replaces the action with new pieces labelled "Normal"/"Precision" (rust_install._new_piece). Tests pin both.

## J3-SMOKE3 (02:43 to 02:49): LOG-ERRS fix live check, PASS

Run on fu21-j3 tip dc359ea99. The existing exe predated the tip (01:57), so it was rebuilt once (`cargo build -p gremlin_app --features qt --locked`
from `native/`, 2 min 30 s, exe 02:46). Off-screen instance, fresh temporary USERPROFILE, Twin Stick plugged, `profile.load s2_all.xml`,
`view.deviceBindings`, `window resize s2_all.xml 1700 3000`.

Result: the three panes opened (double-click on the input's name row; the caret is not needed, a parent row's click opens the pane):
- Button 1 (first open): pane items present, among them the Map to Xbox action's `Xbox` field ("Xbox 360 Controller"), `Target` field ("B"),
  "Invert activation" and "Shared with Test Stick Button 3 (Combat), Test Stick Hat 1 (Default)..."; 351 items on the page, OK button present.
- Button 2: pane open (473 items, OK present). Not an Xbox row.
- Button 1 again (after OK on the previous pane): same Xbox controls again.
- grep `xboxTarget|xboxDeviceId` in the app output and system.log: 0 lines in both. No ReferenceError or TypeError.
- ERROR lines (all of them): (1) `TODO (TMP-83): the main window's Gremlin.Profile models' port (profile_qml::install) is not wired to its Rust owner yet (J3)`
  at start-up; (2) twice, `No device with guid '22222222-2222-4222-8222-222222222222' exists` at the moment OK was pressed on Button 1's
  pane (02:48:22). Neither mentions xbox. (2) is new to this list: s2_all.xml binds a second device (guid 2222...) that this run does not plug;
  not investigated whether it is expected for an unplugged device.

Test-method note (this is why J3-OWN5 could not confirm a pane): `profile.load` raises a modal message box "Open Profile" ("Test Stick: 4 binding
outputs not found"). While it is up, `window click` does nothing (the click is swallowed, `window press` still works). Press its OK first:
`window press "Open Profile" OK`; then the double-click opens the pane. Instance ended with `run-command file.exit`.
