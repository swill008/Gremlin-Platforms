# FC-ACTIONS: action editors check (page 05), 2026-12-14

Agent FC-ACTIONS. Start 12:36, end 12:50 (bash `date`; the program's own log clock agrees).
Setup: copy of `E:\RustBuild\batch-names-app` run off-screen (`QT_QPA_PLATFORM=offscreen`, `--test-api`), own USERPROFILE
`scratchpad\fc\FC-ACTIONS\home`, resources `E:\RustBuild\batch-names-res`, driven with `gremlin-ctl`. Test Stick (built in) + vJoy 1
claimed in Output Module Setup (axes 1-8, buttons 1-20). Test profiles `p1.xml`, `p2.xml` in the same scratch folder. Screenshots in `shots\`.
Note: with `GREMLIN_TEST_HANG_LIMIT=600` the program quits after 10 min ("The session limit passed; quitting"), so I restarted once with 2400.
The brief's 600 is too short for a 20 min audit. One more unexplained exit is under Failures (F6). Program stopped with `file.exit`, pid gone.

Result: 24 PASS, 6 FAIL (see Failures), 8 NOT TESTED / NOT TESTABLE. Not a full pass over every spec statement (419 KB page); this covers
the user's list: every action type, conditions, macro, Sensitivity window, pickers, chips, Run outputs.

## Actions offered in Add Action (S4, S5)
- Button (and key-like): 20 = Map to vJoy, Macro, Chain, Change Mode, Condition, Description, Double Tap, Load Profile, Map to Keyboard, Map to Logical Device, Map to Mouse, Map to Xbox, Pause and Resume, Play Sound, Reference, Run Command, Send OSC, Smart Toggle, Tempo, Text to Speech.
- Axis: 14 = Map to vJoy, Response Curve, Axis Delta, Axis Sensitivity, Condition, Description, Dual Axis Deadzone, Map to Logical Device, Map to Mouse, Map to Xbox, Merge Axis, Reference, Send OSC, Split Axis.
- Hat: 8 = Map to vJoy, Condition, Description, Hat as Buttons, Map to Logical Device, Map to Mouse, Map to Xbox, Reference.
- Distinct total 27 (+ Root never listed). Spec S3 says "29 built-in actions"; resources have 27 action folders. See "Observations".

## Table

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| S4/S5 | Listed Add Action for Button, Axis, Hat inputs | PASS | lists above; Root absent |
| S6/S7/S8 | Options Add Action Menu order, right-click quick adds | NOT TESTED | out of time |
| S9 | Map to vJoy offered; before claiming vJoy the editor says "No output module claimed" | PASS | window read |
| Map to vJoy (button) | Button 1: vJoy 1 Button 5, Release off, Invert on, label Fire1, Note NoteA; OK, save, reload; Run press | PASS | XML: vjoy-input-id 5, button-inverted True, activation-mode press, action-label Fire1; reload pane shows the same; Run: press gives vJoy 5 = no (inverted), release does nothing |
| Map to vJoy (axis) | Z Axis -> vJoy axis 1 absolute; Run, test.send_input axis 3 0.5 then -0.25 | PASS | read_outputs: kind=axis id=1 value=0.5, then -0.25 |
| Macro | Button 2: added Pause step (0.5 s) and vJoy step (vJoy 1 Button 1, Press); OK, save, reload | PASS | reload pane shows 0.50 seconds and vJoy 1 / Button 1 / Press |
| Macro at Run | press Button 2, step clock | PASS | 0.2 s: no output; after 0.8 s more: vJoy button 1 = yes |
| Chain | timeout 2.5, Add Chain Sequence; save | PASS | XML timeout 2.5, chain-0 and chain-1 |
| Change Mode | Release toggled on, target Default; save | PASS | XML change-type Switch, target Default |
| Condition (editor) | All -> Any; added Joystick (recorded Test Stick Button 9 with test.send_input), Keyboard, Current Input, vJoy, Logical Device conditions; save | PASS for add/edit/save; FAIL F1 for Keyboard | XML logical-operator any, five condition blocks; reload fine |
| Condition at Run | not run (true/false lists empty) | NOT TESTED | |
| Description | typed text, save, reload | PASS (my typing helper wrote "__SP__" for spaces, not a program fault) | XML description |
| Double Tap | threshold 0.8, combined | PASS | XML threshold 0.8, activate-on combined |
| Load Profile | filename other.xml | PASS | XML load-profile other.xml |
| Map to Keyboard | opened editor, "Record Keys" opens a capture popup | NOT TESTABLE (needs real key presses; window.key does not feed the recorder) | |
| Map to Keyboard unfinished | saved with no keys | PASS (S45) | dialog: "Map to Keyboard: No keys chosen: this action does nothing yet", Cancel / Save without them; action left out of the file |
| Map to Logical Device | Button 1 of the logical module; save | PASS | XML logical-input-id 1 |
| Map to Mouse | Motion mode: min 20, max 300, time 2.0, direction 90; Run | PASS | Run: stream of mouse move events dx=1..3, dy=0 while held |
| Map to Xbox | target A -> B (picker lists 17 button targets: triggers, A B X Y, LB RB LS RS, Start Back Guide, DPad x4, no sticks); Run | PASS | Run: xbox wButtons 8192 (0x2000, B) |
| Pause and Resume | Pause -> Resume, Release | PASS | saved/reloaded |
| Play Sound | file beep.wav, volume 70 | PASS | XML filename, volume 70; reload shows both |
| Reference | added; picker pre-fills "[Default] Test Stick - Button 1 > Fire1" | PASS add; unfinished-warning on save "Always invalid, use to insert an existing action" | Unfinished dialog |
| Run Command | executable notepad.exe, args "-x 1" | PASS | XML executable, arguments |
| Send OSC | address /fader/9, Min 0.25 | PASS | XML address /fader/9, input-min 0.25; reload shows address |
| Smart Toggle | hold 0.9 | PASS | XML delay 0.9 |
| Tempo | threshold 0.7, activate on release | PASS | XML threshold 0.7, release |
| Text to Speech | text, Volume 80, Rate 0.3, Pitch unchanged | PASS | XML playback-volume 0.8, playback-rate 0.3; reload 80 / 0.30; "Only Windows voices use Pitch." note shown (S182) |
| Response Curve (axis) | added, editor shows type box, Invert Curve, Symmetric, Chosen Point X/Y, Deadzone rows; set Cubic Spline | PASS for opening/editing; save/reload NOT VERIFIED (that run's changes were lost when the program hit the session limit) | read of editor |
| Axis Delta | added, threshold 0.25 | NOT VERIFIED after save (lost with the session limit) | editor shows threshold, Positive/Negative change lists |
| Dual Axis Deadzone | Inner 0.1 Outer 0.9; "Rec" first axis | PASS for editor; second-axis record did not take; save warns "Both axes must be assigned" (S45 PASS) | Unfinished dialog text |
| Merge Axis, Split Axis, Hat as Buttons | in the lists; not opened | NOT TESTED | |
| Axis Sensitivity window (S155-S177) | X Axis > Sensitivity...: Gentle, Curvature 40, Output 80, Precision on, Bind Button (Button 30), Toggle, Save; reopen | PASS | reload shows 40 / 80 / Precision on (toggle) / "Test Stick - Button 30"; table 13/28/49/80 %; saved as a Condition "Precision" holding two Axis Sensitivity actions |
| Sensitivity Undo/Redo, right-click menu, Advanced curve | not driven | NOT TESTED | |
| S45 warning dialog | Keyboard, Reference, Dual Axis Deadzone unfinished | PASS | "Unfinished Actions" dialog before Save As, left out of the file |
| S20/S22/S24 pane | row click opens pane with all actions plus empty draft root; OK writes; unsaved mark (*) | PASS | title "* p1.xml" after OK |
| Chips (S16) | row chips for Map to vJoy ("vJoy 1 . Button 5"), Macro ("Macro"), Change Mode ("Default"), Load Profile ("Profile"), Map to Keyboard ("Keyboard") | PASS | screenshots s7, s9c |
| Chips for Chain, Condition, Description, Double Tap, Tempo (empty) | no chip, no "Bindings [n]" | see Observation O1 | s9c |
| Load a profile with an unmapped output | "Test Stick: 1 binding output not found." | PASS (S53-style notice) | window "Open Profile" |

## Failures

F1 (wrong result, likely high). Save lets an unfinished Keyboard condition through, and the saved profile cannot be run.
Steps: Button with Condition, Add Condition > Keyboard (leave empty; the row shows a red "!" icon), OK, File > Save (no "Unfinished Actions" dialog).
Expected: S45 "an error means Save will leave it out and asks first". Actual: saved a `<condition>` with only `condition-type keyboard` and no comparator;
Run Start then fails: "Could not run the profile: ConditionAction: Missing comparator node in condition XML." (log: ERROR Gremlin start failed).
Owner (unverified): condition model (`condition_model.rs`) save check, or the condition XML writer.

F2 (cosmetic). Macro editor "Record Inputs" row overflows the pane: only Keyboard, Mouse, Axis, Button show; Hat, Timings and the record button are off the right edge (x up to 1883 while the pane ends at 1590, window 1600 wide). Screenshot `shots\macro1.png`, `mac2c.png`.
Also in macro step rows the vJoy step's third box ("Press") and any delete control sit past the pane edge (clipped). Owner (unverified): macro editor QML row width.

F3 (cosmetic). Condition editor, vJoy-type condition row: the row's delete X is cut off at the pane edge (`shots\c2c.png`).

F4 (wrong result, medium: log noise and maybe data). Opening a pane that holds a Macro with a vJoy step logs about 15 lines `ERROR A property named 'axis-mode' is missing.` per open (44 on the first two opens). The vJoy step is a button, so no axis-mode is expected.

F5 (log noise). Every OK in the action pane logs `ERROR inputItemChanged raised: KeyError: '<n>'` (n = 1, 8, 21, 26 ... in steps of 5; 31 times in this session). Shown for every commit, including the first one (Map to vJoy on Button 1). Does not stop the commit (values saved correctly).

F6 (possible crash, not reproduced). In the first 2400 s instance the program exited without a log line (no "session limit", no ERROR other than the F4 burst) right after `profile.load p2.xml` and a click on the "Button 2" row (pane with the Macro/vJoy step, F4 burst at the same second). A second instance with the same file and the same click survived. Log copy: `scratchpad\fc\FC-ACTIONS\system-crash1.log`.

F7 (cosmetic/UX, low). Dual Axis Deadzone's "Rec" for the first axis recorded "Test Stick - Slider 2" after a test.send_input on axis id 1 (X Axis); the second record did not capture. Unverified (the test feed may not behave like a real stick; Z Axis id 3 did map correctly at Run).

## Observations (not counted as failures)
- O1. Containers with nothing inside (Chain, Condition, Description, Double Tap, Tempo, Smart Toggle) show no chip on the Device Bindings row, so the row looks empty ("No actions"?) although the binding has an action. S17 says an empty container shows as an empty sequence. Worth a look.
- O2. Right-click > Add Action on a row that already has actions (Button 3 Chain) opened a pane that listed only a new empty root in my read, while a row click listed the Chain too. Not certain (read may have been early).
- O3. Spec S3 says 29 built-in actions; the Add Action lists add up to 27 distinct and `action_plugins` holds 27 folders (+ Root = 28). The count in the spec may be stale.
- O4. The program logs every control-API call as WARNING in system.log (test mode). Not counted.
- O5. Qt warning in qt.log: `SLOT() macro is used with a non-slot function: SensitivityWindowModel::refresh()` / `onPaneChanged()` each time the Sensitivity window opens.
- O6. After pressing "Add Action" through the API the type dropdown popup stayed listed as open; real clicks probably close it (likely a harness effect).

## Not testable / not tested
- Map to Keyboard key recording (needs real keys).
- S6-S8 Options Add Action Menu order, right-click quick adds, S26/S28/S29 pane ask/mode rules, Undo/Redo (S35-S41), Response Curve live dot and Reset menu, Sensitivity Undo/menu (S166-S177), Merge Axis, Split Axis, Hat as Buttons, Condition at Run, Tempo/Double Tap children at Run, Load Profile / Run Command / Play Sound / Text to Speech / Send OSC outputs at Run (no fake sink for those; read_outputs shows only vJoy, Xbox, keys, mouse).
- Axis Response Curve and Axis Delta save/reload: edits were made but lost to the session limit before the save.
