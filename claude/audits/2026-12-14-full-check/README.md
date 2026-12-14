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
3. **Naming rule not applied everywhere** (02 S151, D-NAMES-MONITOR-RULE "vJoy Device N everywhere"):
   "vJoy 1" on Home card, Module Setup, Health/Search action text, vJoy Viewer, Input Monitor, log, Delete Device;
   API `devices` says "vJoy Device" with no number and keeps the driver name after a rename; Delete Device dialog uses the
   driver name, not the alias. [live F1-F2, 02-03 F1-F3]
4. **Test isolation leak**: `tools.inputTester` in a test-mode copy started the INSTALLED Input Tester with the user's real
   `--gremlin-dir` (pid 21744; closed by the lead). [01 F7, 02-03 note]
5. **Module folder mix-up with same-named sticks** (03 S2, S6, S77) [02-03 F4, contrived].
6. **Scripts** saved with an absolute path (04 S86); missing file adds "Instance 1" ".py". [04-08 F1-F2]
7. **Device Pack** (.gmap) has no mode parents, so S71 cannot place modes (08 S55). [04-08 F3]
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
