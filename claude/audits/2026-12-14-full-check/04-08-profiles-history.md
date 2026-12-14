# Full check 2026-12-14: pages 04 (profile and modes) and 08 (History, Export / Import Device, Auto Mapping Tool)

Agent FC-PROFILES. Start 12:36, end 12:50 (date +%H:%M). Build under test: `E:\RustBuild\batch-names-app` (2.0.1), resources `E:\RustBuild\batch-names-res`.
Setup: own off-screen copy (QT_QPA_PLATFORM=offscreen), `--test-api`, temporary USERPROFILE `scratchpad\fc\FC-PROFILES\home` (state path checked under it), driven with gremlin-ctl using that USERPROFILE. Test Stick and vJoy 1 are the built-in test devices. My profiles in `scratchpad\fc\FC-PROFILES\p\`, screenshots in `...\shots\`. The test build quits itself after 10 min ("The session limit passed; quitting"): I restarted once (not a program fault). Ended with `file.exit`; my pid is gone. The user's installed program was never touched (another gremlin_app pid 20368 seen running was not mine, left alone).

Result: 33 PASS, 7 FAIL (3 wrong result, 4 cosmetic), 14 NOT TESTABLE / not reached.

## Results

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| 04 S6 | File > New, read state | PASS | "Untitled", mode Default |
| 04 S10 / S16 / S13 | Save As via test dialog on Untitled; Save later | PASS | file written, BOM EF BB BF, `<profile version="16">`; dialog "Saved to the profile." plus footer "Saved the profile to <path>" |
| 04 S1 / S62 | Edited modes, macro delay, vJoy, scripts, saved, read XML | PASS | modes with `parent=`, `<macro-default-delay>0.2</macro-default-delay>`, `vjoy-initial-value`, `<scripts>` all on disk |
| 04 S18 | Save As c1..c6, load `C1.XML` with forward slashes | PASS | recent = c1,c6,c5,c4,c3 (max 5, one entry, top), last-profile = c1 |
| 04 S4 | File > New with unsaved edit: Cancel, then Discard | PASS | "Unsaved Changes" Save/Discard/Cancel; Cancel kept `* b1.xml` unsaved; Discard gave Untitled, disk file unchanged |
| 04 S7 | Title while editing | PASS | title `* b1.xml`, `b1.xml` after save |
| 04 S23 / S24 | Load truncated XML, version 99, missing file | PASS | "didn't open ... still open"; Error dialog "The profile you had open (...) is open again."; recent/last unchanged |
| 04 S21 | Start with `--profile d1.xml`; restart with no arg | PASS | d1 opened both times (last profile); mode = stored last mode |
| 04 S32a | Load b1 (vJoy 1 unclaimed) | PASS | "Test Stick: 2 binding outputs not found." titled "Open Profile", named by name |
| 04 S94 | Edit, wait 60 s real time, kill my pid, restart | PASS | `recovery\profile-d1-...json` written 12:47:50; restart showed "Unsaved Edits Found" Not now/Discard/Restore; Restore reopened it unsaved with the edit |
| 04 S39 / S40 | Manage Modes blank name; "default " look-alike | PASS | OK button disabled for both |
| 04 S41 | List order | PASS | bravo, Combat, Default (case ignored) in the list |
| 04 S42 | Inherits from list | PASS | Default's list offers only (none), bravo (not its descendants) |
| 04 S43 | n/a (not run through a Run on inherited input) | NOT TESTABLE | see below |
| 04 S44 | Rename Combat to strike | PASS | toolbar followed, bindings followed (saved file: `<mode>strike</mode>`), Startup/other refs not exercised |
| 04 S45 / S46 | Delete mode strike (child echo) | PASS | question "Delete mode strike? 1 binding goes with it. Modes under it move up one level. You can restore it from Tools > History."; echo moved to Default; toolbar moved to first mode (bravo) |
| 04 S46a | Undo bar Undo after delete | PASS | strike and child echo (parent strike) back; bar text "Last change: Delete mode strike" |
| 04 S47 | rename / delete / Undo import | PASS (partly) | Manage Modes path only |
| 04 S49 (modes) | Run, then read Manage Modes | PASS | "The profile is running." only; rename, parent, delete, Add Mode disabled |
| 04 S49 (profile settings) | Run, read Options This profile pages | PASS | macro delay box, "Use Options default", vJoy Output/Input switch, initial value boxes disabled; Startup Mode combo does not open |
| 04 S49 (scripts) | Run, press Add Script with a valid file | PASS | nothing added, profile stays saved. Note: the Add Script button itself looks enabled (spec allows "does nothing") |
| 04 S52 | Load never-run profile; load a profile that ran | PASS | b1 (never run, Last Active) opened at top row `bravo`; after a Run in strike, reload gave strike |
| 04 S53 / S54 | Run, pick strike in the toolbar while running | PASS | state mode strike while running |
| 04 S55 | Stop | PASS | `last-mode-per-profile` = {b1: strike} saved at Stop |
| 04 S56 | Change Mode action (Switch to echo) fired by `test.send_input` while running | PASS | mode Default -> echo; (Cycle, Previous, Unwind, Temporary not tried) |
| 04 S62 / S63 | Options > This profile > Startup and macros | PASS | Startup Mode Last Active + each mode by name; saved `startup-mode` Default |
| 04 S64 | Untick "Use the Options default", set 0.2, save | PASS | box enabled, 0.200, XML `0.2`, source tag removed |
| 04 S66 / S97 | vJoy page; switch vJoy 1 to Input | PASS | one card per vJoy, boxes named `vjoyInitialValue:1:X Axis`; as Input the initial values are not offered; `vjoy-input-id` saved |
| 04 S67 | Type 3 into X/Y initial value | PASS | box shows 1.00, XML `1.0` |
| 04 S96 / S98 | Look at three This profile pages | PASS | strip with profile name and "Saved with the profile (Save Profile)"; 0.00 and 0.050 s; "Scripts in this profile", "No scripts yet." |
| 04 S84 / S85 | Add four scripts, remove one | PASS | "Instance 1", "Instance 2" for the same file; bad_syntax shows "Can't load: Syntax error, line 8 ..."; remove asks "Remove script Instance 1?" |
| 04 S86 | Add `scripts\example.py` (inside the scripts folder), save | FAIL | saved `<value>C:\...\home\Gremlin Platforms\scripts\example.py</value>` (full path), spec says relative to the scripts folder (D-04-S86-RELATIVE) |
| 04 S3, S5, S19, S20 (filters), S22, S25, S26-S31, S33-S38, S50, S57-S61, S95, S99 | not driven | NOT TESTABLE | see list |
| 08 S2 / S4 / S17 | Save profile, read History | PASS | "Added/Removed the actions of Test Stick Button 2 in strike", "Changed the modes", "Saved b1.xml (2 inputs, the modes)", real device name "Test Stick", never an id |
| 08 S28 / S29 (area) | Window list | PASS | Today heading, folded rows "Saved Test Stick ... 2 changes", areas Profile / Module files / Settings / Device Library |
| 08 S30a / S38 / S39a | Pick an entry, Restore | PASS | plain-words effect, "Restore to before this change" + "Restore to after" link, shared "Restore?" question, tag "Restored · 12:39" on the entry, no new row |
| 08 S40 | Restore an input entry whose profile is not open | PASS | "Open b1.xml first." |
| 08 S42 | Restore an input into a deleted mode | PASS | "The mode 'Combat' isn't in the profile." nothing changed |
| 08 S39 (input) | Restore input into open profile | PASS | state unsaved yes, "Put back ... Save the profile to keep it." |
| 08 S45 | Whole-profile Restore | PASS | wrote `b1 (history 2026-12-14 12.46.29 before).xml` next to b1.xml, did not overwrite |
| 08 S46 | Pick "Changed the modes" | PASS | "This part can't be restored on its own. Restore the profile's save below it in the list."; before button disabled |
| 08 S49 / S51 / S53 | Export Test Stick (Test mode has a module); device list | PASS | `ts.gmap` written; "Wires in these modes: Default (1), strike (1)" ticked, empty modes not listed |
| 08 S54 / S55 | Read gmap.json | PASS (partly) | format, version, app 2.0.1, date, modes, madeBy, note present; see S55 FAIL for parents |
| 08 S55 (mode parent) | Read gmap.json and wires.json | FAIL | no mode parent anywhere in the file (searched "parent": 0 hits) |
| 08 S56 | gmap.json / module.json | PASS | no bound id / bound name keys |
| 08 S57 | Export "ts" with no extension | PASS | `ts.gmap` made |
| 08 S59 / S59a | Open the gmap on Import tab | PASS | By FC Tester, note, sections Input module and Wires; "Onto an existing device" chosen since the device has a folder |
| 08 S64 / S79a | Press Import | PASS | red-warning dialog "Replace with This File?", per-mode counts "1 here, 1 from the file", "the file's checked controls", profile-on-disk note |
| 08 S73 / S74 / S80-S84a | Replace; then Restore Import | PASS | previous module kept in `Test Stick\imported\`, message "Replaced the wires of Test Stick in Default, strike ... Save the profile to keep them", Restore Import gave "Restored the device as it was before the import." |
| 08 S59b | Import as new device from the same device's file | PASS (as spec) | asked "Import as a New Device?" with plain Import, then refused: same id already has a folder (spec: same id can't be imported as new) |
| 08 S90 / S94 / S108 | Auto Mapping Tool, Test Stick to vJoy 1, mode strike | PASS | Select Mode started on strike; "Made 3 actions in strike; 1 inputs kept their actions."; saved XML: strike buttons 1, 3, 4 new, button 2 kept |
| 08 S92 | Unclaimed outputs | PASS | "Skipped vJoy 1 axes 1-3, 6-8 / buttons 5-64 / hats 1-2: not claimed by the output module" (ranges and reason) |
| 08 S97 | After Create | PASS | "The new actions are in the open profile and not saved yet. Use File > Save Profile ... or load again to undo." |
| 08 S109 (reason text) | Create with no claims | FAIL | with vJoy 1 having no claimed outputs it was missing from the Output module list, so the result said only "No output module selected" and never named the output module (see failures) |
| 08 S5 / S6 / S7 (History store on disk) | read `history\profile.jsonl`, `settings.jsonl` | PASS | files written, one entry per input |
| 08 S16 (first-time setting) | first start | FAIL | see failures |
| 08 S100 | Run note in History / AMT / Pack windows | NOT TESTABLE | not driven while running |
| 08 S101-S102, S104-S105, S107, S110-S114 | not driven | NOT TESTABLE | see list |

## Failures

1. **S86 relative script path** (wrong result). Steps: copy `example.py` into `<home>\Gremlin Platforms\scripts\`, Options > This profile > Scripts > Add Script (test.answer_dialog gives the path), Save. Expected: "a script inside the scripts folder is saved with a path relative to that folder" (D-04-S86-RELATIVE). Actual: full absolute path in `<scripts>` (also shown full in the list). Owner: scripts_model / script_list path write, unverified.
2. **Script added from a file that does not exist is kept with path ".py"** (wrong result). Steps: Add Script with a path to a missing file (my first try, by mistake). Actual: a script "Instance 1" with `<value>.py</value>` was added and saved; qt.log shows "QML FileDialog: Cannot set ... as a selected file because it doesn't exist". Expected: refuse it (or at least keep the path). Spec statement: S84 adds a `.py` file. Severity: low (a real file picker cannot choose a missing file; reachable only through the test dialog), owner `native/crates/ui/src/backends/scripts` (unverified).
3. **S55 gmap carries no mode parent** (wrong result). Steps: export Test Stick with modes Default and strike (strike under Default); open the zip: `gmap.json` has `modes: ["Default","strike"]`, `bindings/wires.json` has no parent. Expected: "each mode's parent". Consequence: S71 (missing modes created under their parent) cannot work, they would go under Default. Owner: Export writer, unverified.
4. **S109 / S92 an output module with no claimed outputs is not offered in Auto Mapping Tool** (wrong result, may be by design: unverified). Steps: fresh vJoy 1 (no claims), Tools > Auto Mapping Tool, tick Test Stick: Output module list empty, Create says "No output module selected". Spec S109: "when every output is skipped because the output module claims none, the result names the output module and points to Also claim the matching outputs"; "Also claim ..." only makes sense if an unclaimed output module can be picked. After claiming buttons 1-4 in Output Module Setup the module appeared. Owner: `tools_model.rs` output list, unverified.
5. **S16 first-start settings entry** (cosmetic). On a fresh home the first History entry is "Changed Actions offered" (12:36, before the user did anything) with `before: []` and the full 28-action list as `after`. Expected: "A setting appearing for the first time should not count as a change."
6. **Autosave title doubled** (cosmetic). History shows "Autosave: Autosave: before Import Device ts" (Device Library area). Not in the spec text but the same kind of stacking S39a forbids.
7. **Dated name format** (cosmetic). The kept previous module is named `module 2026-14-DEC_12_45_08.json` (year-day-month-name), unlike the History copy names (`2026-12-14 12.46.29`). Spec S73 only says "a dated name".

Other things seen (not spec statements, for the lead):
- Log WARNING "Folder of Test Stick looked up without its device id" at the Import (S106a says import goes by id).
- At the default window size (760 wide) the History right pane and the Export / Import Device window are clipped on the right (Restore to after, device name, Export button); fine after resizing. May just be the off-screen default.
- Export / Import Device device list says "vJoy Device" while Home says "vJoy 1" (S106a "named as on Home").
- After Export the Import tab still shows the Export message "Wrote ...ts.gmap (1.3 KB)." (stale message).
- Manage Modes "Inherits from" list order is Default, bravo, strike (capitals first), while the main list is alphabetical ignoring capitals (S41 is about the list).
- The Undo bar's Redo stays disabled after an Undo Delete Mode (spec S46a is silent).
- Result line grammar "1 inputs kept their actions" (S103).
- Several modal dialogs (Saved, Error, Open Profile notice) stack and block the main window until each is dismissed; Escape and Space did not close them in this off-screen run, a click on the OK button did.
- Log: every ERROR line was caused on purpose (bad1, bad2, Combat restore). No unexplained ERROR; no TMP-83 line seen.

## Not testable / not reached
- Keyboard shortcuts (Ctrl+N/O/S, S3), Recent menu clicks and Forget It (S19, S22): the File menu items are not in the control API; recent list was checked in the settings file.
- Auto-load, Load Profile action, no-profile action (S33-S38): need the process monitor and a second program in front.
- S5 (stop before New/Load), S12 / S12a not separately; S26-S31 load robustness for child-action, Play Sound, unknown action (not hand-built); S25 reading version 14 files.
- S43, S57-S61 (Cycle, Temporary, resolution mode, refresh option) and S99 script mode switch: need scripts and timing.
- S28a (new-changes bar), S12b (Clear History: left alone), S18-S27 limits, locks and threads; History window search and Show filter (S29 text, S31 editor-launched History) not driven.
- S100 running note in the three windows, S101 plug-in refresh, S107 background export (busy state too short to see), S110 64 MB refusal, S113 and S114 background layers (no layers in the test stick).
- 08 S60 newer-format refusal, S61 driver messages, S63 stick-on-vJoy refusal, S79 partial failure, S85, S86-S89 Delete Device autosave (Device Library page is another agent's).
- Capital letters in names: the test key tool sends lowercase, so S40 "a mode may change the capitals of its own name" was not tried.
