# Full functional check, 2026-12-14 (12:36-12:50)

User: "check the entire app for function. i dont think we have tried to a full test on it."
Build: rust-port b794f0ce1 (names batch), installed silently 12:32 and also run as off-screen test-mode copies
(`E:\RustBuild\batch-names-app`). Eight Sonnet agents; brief in the session scratchpad (`fullcheck_brief.md`).
User data backed up first to `E:\RustBuild\fullcheck-backup` (336 MB).

| File | Agent | Pages | PASS | FAIL | Not tested |
|---|---|---|---|---|---|
| live.md | FC-LIVE (installed program, real devices) | all windows | 14 | 2 | 10 ids skipped (unsafe) |
| 01-app-shell.md | FC-SHELL | 01 | ~25 | 7 | many |
| 02-03-devices-modules.md | FC-DEVICES | 02, 03 | 18 | 6 | 6 |
| 04-08-profiles-history.md | FC-PROFILES | 04, 08 | ~33 | 7 | ~14 |
| 05-actions.md | FC-ACTIONS | 05 | ~24 | 7 | 8 |
| 06-12-runtime-ssm.md | FC-RUNTIME | 06, 12 | ~29 | 0 | SSM timers (no input fake) |
| 07-10-dme-library.md | FC-DME | 07, 10 | ~22 | 6 | 9 + most of 07 S42-S132, 10 S14-S41 |
| 09-osc-sound-misc.md | FC-OSC | 09 | ~40 | 7 | ~14 |

Coverage is a sample, not every statement: each file lists what was not reached.

## Failures that change results (most serious first)

1. **Profile saved that will not Run** (05 S45): an empty Keyboard condition is saved without a warning; Run then
   refuses: "ConditionAction: Missing comparator node in condition XML". [05-actions F1]
2. **Device Library rename gaps from the names batch** (10 S67, S7; 03 S130):
   a Library-only rename of a device that was plugged then unplugged changes only the record (row, Home card, folder stay);
   History reads "Renamed X to X"; after a restart a renamed device gets a second module folder under its old name
   ("same id" warning, photo lost). [07-10 F1-F3] RENAME-LIBRARY-ONLY should be reopened.
3. **Naming rule gaps** (02 S151): API `devices` says "vJoy Device" with no number (step 3 gives the number) and keeps
   the driver name after a rename; Delete Device dialog uses the driver name, not the alias. [live F2, 02-03 F2-F3]
   Re-read with the user 2026-12-14: "vJoy 1" on the Home card, vJoy Viewer, Module Setup and in action text
   ("Map to vJoy: vJoy 1 · X Axis") names the vJoy OUTPUT (module key / destination), not a device, so S151's
   "vJoy Device N" does not cover it; the agents' F1 (live, 02-03) is not a spec gap. Whether outputs should also say
   "vJoy Device N" is a question for the user, not a fix.
4. ~~Test isolation leak~~ WITHDRAWN (re-checked live with the user): pid 21744 was started by FC-LIVE running
   `tools.inputTester` on the INSTALLED program at 12:37 (correct behaviour); a test-mode copy's command starts no tester
   (only writes `tester\expected.json` in its own home). FC-SHELL F7 misattributed it.
5. **Module folder mix-up with same-named sticks** (03 S2, S6, S77) [02-03 F4, contrived].
6. **Scripts** saved with an absolute path (04 S86); missing file adds "Instance 1" ".py". [04-08 F1-F2]
7. ~~Device Pack has no mode parents~~ WITHDRAWN (re-checked with the user): the parents are in `bindings/wires.json` "tree" ({"strike": "Default", "Default": ""}); the agent searched for the word "parent" only. [04-08 F3]
8. **OSC**: rows show "Button 1 - /hello" not the address (S10); Monitor/trace show "OSC Button 4" (S115/S166, spec
   wording unclear); rows stay "Pressed" after release and Stop (S141/S40a); pane stays closed after Add (S12). [09 F1-F5]
9. **Version** shows "R1 2.0.1", version.json says R2 (01 S130). [01 F1]
10. **Error dialog** wider than an 800 px window, OK off-window, Esc does nothing (01 S74). [01 F2]
11. **Settings**: device-map picture folder shown under General > Other (01 S41); the installed program set
    `expose: true` on it and on DME styles in the user's configuration.json at start (12:36:56). [01 F6]
12. **Log errors** on normal use: "inputItemChanged raised: KeyError" on every pane OK; ~15 "property named 'axis-mode'
    is missing" per Macro pane open. [05 F4-F5]
13. **Possible crash**: an instance exited silently after profile load + Macro click (not reproduced) [05 F6];
    `file.exit` once left a process alive with the API closed [07-10 F6].
14. **History**: "Changed Actions offered" at first start (08 S16 / 01 S35); "Autosave: Autosave:" title; kept module file
    named "2026-14-DEC" (year-day-month).

## Cosmetic (details in the files)
Macro editor record row and condition delete X clipped; Library status "Libr..."; Xbox card "Driven by: [name]" brackets;
Library Undo message doubled; Export/Import and History clipped at 760 px; Module Setup "Axis 1" vs Health "X Axis";
OSC stale host error, clipped "Add as Input…", low-contrast script error; Manage Modes parent list not sorted;
"1 inputs"; stale status-bar texts; empty containers show no chip; QML warnings (OptionWindowsScale.qml:65,
VkbRigFace.qml:228, SensitivityWindowModel SLOT()).

## Not testable in this setup
Real Screen Saver Mode timers in test mode (no input fake), tray menu, real sound/speech playback, key recording, voice
downloads, re-plug with the same id (test.plug gives a new id), HidHide, drivers.

## State of the user's PC after the check
Installed program untouched except reads and one Run start/stop; same profile, nothing unsaved. Its Screen Saver Mode
fired by design at ~12:41 (user away): displays off, NXT throttle and microphone control turned off until wake.
Search box text is "Gladiator" (a typed restore to "03357ca0" did not stick). Input Tester started by a test copy closed.

## Decisions with the user (walk-through, 2026-12-14)
- Issue 1 (vJoy outputs "vJoy 1" vs devices "vJoy Device 1"): parked, user will come back to it.
- Issue 2 (empty condition saved, Run refuses): **2a** — Condition gets a real unfinished check in
  `actions/src/validity.rs` (the problems its red "!" shows), so Save asks "Save without them" and leaves it out (05 S45,
  no spec change). Not built yet.
- The second-launch close at 12:5x was the user answering the S18 second-copy box: correct, not a finding.
- Issue 3 part 1 (History "Renamed Ace Stick to Ace Stick"): **3a** — `core/src/library.rs` `rename` reads the old name
  before `set_alias` and builds the title from it (10 S67 step 5; no spec change). Not built yet.
- Issue 3 part 2 (rename of an unplugged stick known only by its module folder does nothing; reproduced live in a
  visible test copy: Delta Stick -> Epsilon Stick, row/folder unchanged, record guid ""): **5a** — the Library row for a
  module folder carries the id from its `device.json`, so the rename runs the full 10 S67 flow; one id format in the
  Library; reopen RENAME-LIBRARY-ONLY until built. Not built yet.
- Issue 3 part 3 (restart after renaming a plugged-in stick makes a second folder under the Windows name; reproduced live:
  Test Stick -> Ace Stick, restart, new `modules\Test Stick`, "same id" warning): **6a** — root-cause agent finds the
  start-up writer that bypasses `find_device_dir` (id first), routes it and any other by-name writer through it; test:
  rename, restart, one folder. Not built yet.
- Issue 5 (script saved with a full path, 04 S86): **7a** — the scripts folder goes into the shared `LoadContext`, so every
  profile model knows it; the separate `set_scripts_dir` call goes. Not built yet. (Demo note: in a VISIBLE test copy
  `test.answer_dialog` was not taken by Add Script and was then used by Save As, which saved the test profile over the
  test script file; test tool limit, scratch only.)
- Issue 7 (OSC rows): picture approved "Yes, as pictured" (`scratchpad/show/7-osc-proposed-v2.png`): spec 09 S10 changed to
  the title the program shows ("Button n - /address", D-OSC-ROW-NUMBERS); code to do: live value + last seen at the row's
  right end (S141), held buttons released at Stop (S40a). Not built yet. Monitor/trace "OSC Button 4" is not a gap (S115).
- Issue 8 (About "R1 2.0.1"): picture approved "Yes, as pictured" (`scratchpad/show/8-about-proposed.png`): About reads
  the release line from version.json ("R2 2.0.1"); `qml/DialogAbout.qml:35` hard-codes "R1 ". 01 S130 unchanged. Not built yet.
- Issue 9 (error dialog): the width overflow does not occur in a real run (main window minimum 1300 px, dialog 800 px; the
  agent's 800 px window was off-screen only). **12a** — Esc closes the error dialog and message boxes, as OK does: spec
  01 S74 extended (D-ESC-ERROR-DIALOG). Not built yet.
- Issue 10 (log errors): `inputItemChanged raised: KeyError` confirmed in the user's own log (16:30:11 and 2026-12-13);
  **13a** — one root-cause agent: the redraw finds the input in the page's list (or skips quietly), the macro vJoy button
  step stops reading 'axis-mode'; tests check the log stays clean. Not built yet.
- Item 11 (Device map picture folder under General > Other): NOT seen in the user's installed program (General ends with History; Options search 'picture' finds only Folders). Seen only in FC-SHELL's fresh test copy; the user's configuration.json has expose: true on it with no visible effect. Withdrawn for the user's program; left as a test-copy note.
- Extra items (**14a**): fix in the batch A) no "Changed Actions offered" History entry at first start, B) "Autosave:
  Autosave:" doubled title, C) kept module file named year-month-day (not "2026-14-DEC"). D) cosmetic screens: a picture
  each, one window at a time, before any change.
- D1 Library status bar: approved "Yes, as pictured" (`scratchpad/show/D1-library-proposed.png`): "Library: 1.8 KB" in full, Undo/Redo move right. Not built yet.
- D2 "Driven by: [name]" brackets: **16b** — keep as today (matches glossary line 11). No change.
- D3 Macro editor record row clipped: NOT seen in the user's program at its window size ("Start Recording" fully visible, `scratchpad/show/D3-macro.png`); the agent saw it in a 1600 px test window. Recorded as a narrow-window note, no change asked.
- D4 Library Undo message: user's wording — "Undone. Restored the Device Library change; later changes stay. Restored
  Twin Stick/module.json." (sentence said once; "the" not "that"; "Restored" not "Put back"). Not built yet.
- D5 Auto Mapping result: approved — "1 input kept its actions" / "2 inputs kept their actions". Not built yet.
- Delete Device dialog name (picture `scratchpad/show/N-delete-proposed.png`): **20a** — dialog, "Deleted" notice and
  History entry use the one naming rule ("Delete Ace Stick."). Built in fu24-fc-delete.
- Issue 1 (vJoy outputs "vJoy 1"): **1a** — keep "vJoy 1" for outputs; "vJoy Device N" only where vJoy is a device. No change.
- Issue 3 part 3 (second folder after restart): FX-FOLDER found it was test mode only (`app/src/test_mode.rs`
  `seed_test_stick_module` looked up "modules/Test Stick" by name); the real program's writers all find folders by id.
  Fixed in test mode only (fu24-fc-folder). Not a bug in the user's program.

## Fix batch result (2026-12-14, merged into rust-port 7ead0fd2e)
fu24-fc-batch (12 branches + builder fixes, 3 build rounds; all suites green, old-code proof for every new test, window
audit 5/5). Live re-test, test copy then the installed program: Esc on error box, About "R2 2.0.1", empty condition asks
"Unfinished Actions" and the profile runs, no ERROR after OK, History "Renamed Test Stick to Ace Stick", Delete Device
"Delete Ace Stick.", folder-only rename in full, Undo message wording, Undo of a rename puts the name back (S67a), one
folder after restart (test mode), Library status in full, OSC rows "Released · last seen: never", control tool "vJoy
Device 1/2/3", Health names — all pass. Open: 09 OSC-LAST-SEEN-UPTIME-TEST-MODE (test mode only).
