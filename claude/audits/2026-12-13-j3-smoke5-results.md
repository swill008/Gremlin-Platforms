# J3-SMOKE5 results (batch-2 program, fu21-b2 / fu21-j3 tip 2528e722d; started 06:32, ended 06:36)

Setup: copy `smoke5_app/` of the scratchpad's `smoke_app/` (the exe's file time was 06:31, not 06:19; I ran it as given) with
resources copied from the j3 worktree (qml, theme, gfx, action_plugins, user_scripts, device_db.json, version.json, doc, licenses,
resources.qrc) to `smoke5_res/` and `GREMLIN_RESOURCE_DIR` set to it. Off-screen (QT_QPA_PLATFORM=offscreen,
QT_QPA_FONTDIR=C:/Windows/Fonts), fresh temporary USERPROFILE `s5_profile` under the scratchpad, `--test-api`,
GREMLIN_TEST_HANG_LIMIT=600, Test Stick built in plus "Twin Stick" plugged by `test.plug`. Driven with the Poetry venv
`python -m gremlin_ctl`. Diagnostic logs level set to Info (Live Log Reader, Debug tab). Profiles (scratchpad `s5/`): `s5_a.xml`
(Button 1 -> Map to vJoy button 5, Button 3 -> Change Mode Combat, Button 4 -> Load Profile; modes Default, Combat), `s5_u.xml`
(the same plus Button 2 -> an action `type="future-thing"` labelled Mystery, with an int property). Ended with
`run-command file.exit`; log "Terminating Gremlin"; no gremlin_app process left. Nothing on the user's screen.

Summary: 1 PASS, 2 PASS (SMOKE4 F3 fixed), 3 PASS, 4 PASS with one environment note, 5 recorded (Startup Mode NOT locked yet).

## 1. Start and exit clean: PASS
- system.log at start: one WARNING (test mode fakes) and one ERROR, the known `TODO (TMP-83): ... profile_qml::install is not wired
  to its Rust owner yet (J3)`. No other ERROR/WARNING at start. (Later WARNING lines are `... by API` records of control calls.)
- No `hid_path` line anywhere in system.log (0 matches), including after HidHide and Input Tester were opened.
- Exit: `file.exit` -> "control from other programs is off (pipe closed)", "Terminating Gremlin"; `tasklist` shows no gremlin_app.

## 2. VJOY-LOCK (04 S49): PASS
Baseline stopped (`s5_a.xml`): Options > Startup and macros: macro delay box and "Use the Options default" check enabled; vJoy
section: `vjoyIsInput:1` switch and all eight initial value boxes enabled.
During `run start` (`run: running`):
- `macroDefaultDelayBox`, `macroDelayFromOptionsBox`, `vjoyIsInput:1` and every `vjoyInitialValue:1:*` box read `enabled=no`.
- Setting each through the window (`window set` / `window click`) is refused: "'<name>' is turned off in 'Options'."; `state` stays
  `unsaved: no`; `profile save` during the Run left `s5_a.xml` md5 unchanged (5c6c47a4...).
- No "takes effect at the next Run" text on any of the three profile pages (startup-macros, vjoy, scripts) in `window read ... details`.
  grep of qml/ finds the words only in Help pages: `qml/help/getting_started.js:213` ("Changes you make while it runs apply at the
  next Run") and the OSC/folder help; the first one may be stale after VJOY-LOCK (see F2).
After `run stop`: the Input switch toggled (checked=yes, `unsaved: yes`) and back, the macro delay typed 0.900 and the X Axis initial
value typed 0.50 (note: with a vJoy device switched to Input the axis boxes are not shown); saved, the file holds the new delay.

## 3. Unknown action: PASS
`s5_u.xml` loaded; message box "This profile has actions of a type this program doesn't have: future-thing. They are kept as they
are and saved with the profile, but do nothing." (also in system.log, WARNING x3: duplicate lines). Device Bindings shows Button 2
with a red "Mystery" chip. Double-click on the chip opened the action pane: label field "Mystery", Activation Press/Release, and the
note "This program has no 'future-thing' action. It is kept as it is and saved with the profile, but does nothing." (identical to
`unknown_note`, action_feedback.rs:87). I changed only the macro delay in Options (0.5 -> 0.7) and saved: `diff` of the file
before/after (BOM and line ends normalised) shows that one line only; the `future-thing` action block (label and `strange-number`
42) is unchanged.

## 4. HidHide window and Input Tester: PASS (environment note)
- Tools > HidHide opened ("HidHide driver found", "No HID devices reported." in test mode), no errors; closed. "Test HidHide"
  pressed: "Last Status: never run" stays (as shown; test mode).
- Tools > Input Tester opened an "Input Tester" notice: "The Input Tester isn't built. From the program folder run: python
  tools/build_input_tester.py" (this copy has no tester program; not a device path error). OK; closed.
- system.log: no `hid_path` and no new ERROR from either window.

## 5. Startup Mode during a Run (record only): NOT locked yet (as expected for batch 2)
While running `s5_a.xml`: `startupModeBox` reads `enabled=yes`; `window set Options startupModeBox Combat` was accepted and the
box then shows Combat, while `state` stays `unsaved: no` and the file is unchanged; system.log has "INFO Edit refused: the profile is
running". Same as SMOKE4 F1 (box shows a refused pick, not greyed). Expected to come with batch 3.

## Findings
- F1: Startup Mode still shows a refused pick during a Run (item 5; batch 3).
- F2 (check): Help text `qml/help/getting_started.js:213` still says changes made while it runs "apply at the next Run"; with
  VJOY-LOCK and the edit lock a profile cannot be changed during a Run. Unverified whether the sentence is wanted as is.
- F3: opening a profile with an unknown action logs its warning three times (two lines of the short form and one of the message box
  text); cosmetic.
- F4 (method): the exe in `smoke_app/` had file time 06:31, not 06:19.
