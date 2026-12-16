# GC-PROFILES-2: what GC-PROFILES did not reach (profiles, modes, unsaved work, Screen Saver Mode) - 2.0.2, off-screen test copy

Start 08:35, end 08:58 (system clock; the program's log clock agrees). Own copy, own home `E:\GuiCheck\GC-PROFILES-2\home`. Scripts: `E:\GuiCheck\GC-PROFILES-2\*.py` (lib.py, m1.py unsaved matrix, r1-r3 modes at run time, ss*.py Screen Saver Mode).

Counts (the checks below, one per line of the tables): PASS 50, FAIL 3, NOT TESTABLE 12, NOT REACHED 12. Qt log: no QML warnings caused by me; only `QFontEngineFT: Failed to create FreeType font engine` (test-mode font artefact, one burst at 08:55:09, which squeezes some row texts in screenshots: not listed as a gripe) and "plugin does not support raise()".

## Answers to the two questions

**"Manage Modes Redo is always grey": settled, it is by design, and it stays a dead control.** I made each kind of edit and pressed Undo/Redo:

| Edit in Manage Modes | Undo after it | Redo after it |
|---|---|---|
| Add mode (ZED) | grey, no "Last change" | grey |
| Rename (Parent to PAR2) | grey | grey |
| Change parent (ZED under Child 1) | grey | grey |
| Delete mode, then Undo | enabled; "Last change: Delete mode ZED"; the mode came back | grey after the Undo |

Code: `qml/DialogManageModes.qml:204-212` ("No Redo here", `canRedo: false`), and spec 04 S46a only specifies Undo Delete Mode. So Redo can never be enabled; Add, Rename and Change parent have no Undo at all. (Gripe GC-PROFILES-9 already covers the dead Redo button; see my gripe 6 for the missing undo of the other edits.)

**"Damaged profile silently repaired": mostly true, with one correction to GC-PROFILES-16.** `work\dup.xml` (mode loop A under B under A, mode C under missing "Ghost", both "Default" and "default", Startup Mode "Nowhere"): the profile opens with no box, no footer text, Health 0, `unsaved` no; the only trace is three WARNING lines in the system log ("Mode 'B' names a parent mode 'A' that makes a loop of parents; it is kept as a top-level mode." / "... 'Ghost' that isn't in the profile ..." / "Startup Mode 'Nowhere' isn't a mode of this profile; Last Active is used instead."). Screenshot `shots\rep_dup.png`. The file on disk is not touched (byte for byte). BUT a profile with no `<modes>` at all DOES say something: an "Open Profile" box "This profile has no modes; the mode Default was added." (`work\nomodes.xml`), so GC-PROFILES-16's statement that the no-modes case is silent is wrong. The program is therefore inconsistent: one repair is announced, three are not.

## Unsaved work: the full matrix (script `m1.py`, results line by line)

Base: a saved profile `base.xml` with two Recent entries. For each kind of edit: edit, then New, Load, Recent, Exit each with Cancel, then Save, then New.

| Kind of edit (how) | `*` in title | New asks | Load asks | Recent asks | Exit asks | Cancel keeps the edit | Save clears mark and `*` | New after Save asks nothing |
|---|---|---|---|---|---|---|---|---|
| Binding (Button 4, Map to vJoy, pane OK) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |
| Modes (Manage Modes, Add Mode ZED) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |
| Script (Options > Scripts > Add Script) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |
| Settings (Macro Default Delay 0.09) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |
| Logical Device (add a button) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |
| OSC (add input /gc/tNNNN in the OSC page) | PASS | PASS | PASS | PASS | PASS | PASS | PASS | PASS |

Extra checks (script `m2.py`):
- PASS Logical Device edit, dialog "Discard": the module file is unchanged and the new row is gone from the page (2 rows vs 2 in the file) (S2b).
- PASS Logical Device edit, dialog "Save": the Logical Device module file is written (1 to 2 buttons) and then New goes on (S2b).
- PASS OSC edit, dialog "Discard": OSC module file unchanged (1 to 1); dialog "Save": OSC module file written (1 to 2), then New goes on.
- PASS a Map to vJoy action still being edited in the pane (before OK) does not count as unsaved (S9); OK counts.
- Module setup windows (Input Module Setup: names, checks, picture) are their own draft with their own Save Module; they do not mark the profile unsaved (correct, not part of the profile). Closing that window with a committed edit asks "Unsaved Changes" (Cancel / Discard / Save): PASS. File > Exit with that window holding a committed edit also asks (the question comes from that window): PASS. File > New does not ask about it and leaves the window open (correct).
- Note: "Load Profile..." (Ctrl+O) opens the file dialog first and asks the unsaved question only after a file is chosen (New, Recent and Exit ask first). Not data loss, but see gripe 4.
- Exception, FAIL: the Load Profile ACTION replaces an edited profile with no question (gripe 1).

## Gripes, worst first

**GC-PROFILES-2-1** (Bug, high, data loss) The Load Profile action throws away unsaved edits.
A user who edited the profile (here: added a mode; second time: changed Macro Default Delay), then started Run and pressed the button that has a Load Profile action, saw the new profile load and run at once: `unsaved` went from yes to no, the edit was gone, and no waiting, no notice and no question appeared (only the new profile's normal "Test Stick: 2 binding outputs not found." box). Spec 04 S38 says it waits with a notice over unsaved changes; decision D-04-LOAD-VIA-WINDOW (2026-12-13) says it asks first and stops for unsaved edits. Steps: `work\lp_a.xml` (button 2 loads `work\lp_b.xml`), load lp_a, stop, change Macro Default Delay, Run, press test button 2. Screenshots none (state read). Certainty: reproduced twice. Already tracked as TMP-760 ("to build"), but it is a data-loss hole in 2.0.2. Fix: build TMP-760 (route the action through the window's unsaved check).

**GC-PROFILES-2-2** (Awkward, medium, possible data loss) Deleting a Logical Device control silently removes bindings of other devices that point at it.
Button 4 of Test Stick had a Map to Logical Device action aimed at Logical Device Button 1 (saved, file shows the id `23c4cbfb...` plus type and number, so S2a "id + type + number" is PASS). Deleting Logical Device Button 1 (right-click, Row, Delete) showed "Delete Button 1? Its hardware links and its actions go with it. You can restore it from Tools > History." and after Delete Row the Test Stick binding was gone from the open profile (bindings count 4 to 3; after Save the file had 0 references and 8 inputs instead of 9). Health stayed at 0 and no flag "Logical Device X is not Found" appeared, because nothing was left to flag. Spec S2a says a reference to a missing control is flagged and never dropped silently. Screenshot `shots\l_missing.png`, `shots\l_del.png`. Certainty: reproduced once; I could not prove whether dropping on a delete is the intended design (the spec only talks about references to ids that are missing from a file). Fix: name the bindings that use the control in the question ("2 bindings on other devices use it") or keep them and flag them.

**GC-PROFILES-2-3** (Awkward, medium) Three of four repairs of a damaged profile are not announced.
See the answer above. A mode loop, an unknown parent and a Startup Mode that no mode has are changed with no word on screen; the profile then looks normal and a later Save writes the repaired layout. The no-modes repair is announced, so users cannot tell which repairs to expect. Steps: load `work\dup.xml`. Screenshot `shots\rep_dup.png`. Certainty: certain (reproduced twice). Fix: one "Open Profile" notice listing what was changed ("Mode B was moved to the top level (parent loop). Startup Mode was reset to Last Active.").

**GC-PROFILES-2-4** (Awkward, low) File > Load Profile asks about unsaved changes after the file was chosen.
New, Recent and Exit show "Unsaved Changes" first; Load shows the file dialog first (in test mode the answer file is used at once) and only then asks. A user picks a file, is asked, answers Cancel, and the pick is wasted. Same shape as GC-PROFILES-13. Certainty: reproduced 3 times (`p5.py`). Fix: ask first, then open the file dialog.

**GC-PROFILES-2-5** (Awkward, low) Undo is greyed while an action pane is open, with no reason.
In Device Bindings after adding an action and pressing OK, the Undo button is grey but "Last change: Edit actions of Button 4" is shown right beside it; Undo (and Ctrl+Z) do nothing until the pane's close button is pressed, then Undo works and marks the profile unsaved. Reproduced twice (`b5.py`, `b6.py`; screenshot `shots\undo_after_save.png`). Expected: S93 "keep Undo working after a save"; it does once the pane is closed. Fix: keep Undo enabled, or show a tooltip "Close the editor to undo".

**GC-PROFILES-2-6** (Missing, low) Manage Modes: only Delete can be undone.
Add mode, Rename and Change parent leave Undo grey (see table). A mistaken rename (which moves every binding target, S44) can only be undone by renaming back. Certainty: certain. Spec S46a names only Undo Delete Mode, so this is a spec question, not a code bug.

**GC-PROFILES-2-7** (Wording, low) Screen Saver Mode: the "can't be listened to" sentence appears four times, not three.
With the switch on and the listener not running, the Status block shows it in the Listener detail, the Screen saver row, the Power off displays row, and once more as a red line under the block (`shots\ssm_prog2.png`, viewed at 1500 px height). It extends GC-PROFILES-12. Fix: say it once.

**GC-PROFILES-2-8** (Wording, low) Screen Saver Mode lists: stale and odd small texts.
(a) After Remove on the Devices list the message "Checked 08:56 - 2 found" stays although one row is left. (b) After Refresh Programs the message is "Checked 08:56 - ignored programs no longer keep the display on." which reads like the result of the check rather than a note. (c) "Test now" is greyed while the switch is off with no reason (it is also greyed in the first screenshot when the window opens). Reproduced twice. Fix: update the count on Remove; reword (b) as a note; tooltip for (c).

**GC-PROFILES-2-9** (Awkward, low, could not prove) A friendly name typed in Input Module Setup is only counted once the box loses focus.
Typing a name into a Friendly name field and pressing Cancel or Enter (through the control API) closed with no question; the same edit after pressing Tab (the box lost focus) made the close ask "Unsaved Changes". With a real mouse the click on Cancel moves the focus first, so the user may never see it. Could not prove it hurts a real user. Fix: count typing as an edit at once (`onTextEdited`).

## Spec check: Swap Devices (S77-S83)
The old Swap Devices window is gone: no `tools.*` command for it, no Tools or Home entry, and no `qml/` file for it. Replaced as the spec section itself says (D-10-SWAP) by "Swap with Another Stick..." in the Device Library and the card menu (`qml/DialogLibrarySwap.qml`, `qml/StatusCard.qml:724`). So S77-S83 still describe a window that no longer exists and should be removed from page 04 (the carried-over statements live on 10 S26 and S29). I did not test the Library swap (another agent's area). Result: spec is stale, NOT TESTABLE as written.

## Coverage table
Pages: 04 and 12. Statements GC-PROFILES already passed are not repeated.

| S | Result | Evidence |
|---|---|---|
| 04 S2a | PASS (gripe 2-2) | saved reference = `logical-input-uid` 32 hex + type + number; deleting the control dropped the binding (see gripe) |
| 04 S2b | PASS | Ctrl+S writes the Logical Device file; `*`, question and Discard cover it (matrix, m2.py) |
| 04 S4 | PASS | all six edit kinds, matrix |
| 04 S5 | PASS | New while running (GC-PROFILES); Load while running not retried |
| 04 S7 | PASS | `*` in title for every kind; title lags the mark by about 0.5 s (state first, title after the next refresh) |
| 04 S9 | PASS | draft action in the pane: unsaved no; after OK: yes |
| 04 S12 | NOT REACHED | needs unfinished actions during a mere check |
| 04 S14 | PASS in part | input with no actions not written (9 to 8 inputs after Undo + Save); "deleted/replaced stay in memory" not seen |
| 04 S28 | PASS | profile with a Load Profile action to a missing file opens, action kept, Health lists "Load Profile: no_such.xml" under "Binding output not found (2)" (`shots\health_lp.png`); no separate warning box |
| 04 S32 | NOT REACHED | Keyboard page selection not set |
| 04 S38 | FAIL | gripe 2-1; missing target skipped: PASS (profile stays running); normal press loads and runs: PASS |
| 04 S43 | PASS | Child 1 and Child Child 1 ran Parent's Cycle on button 3 (inherited) |
| 04 S44 | PASS | rename Parent to PARNEW: saved file has 0 old names, 12 new, Startup Mode renamed, Change Mode targets renamed |
| 04 S45 | PASS | "5 bindings go with it. Modes under it move up one level." |
| 04 S46 | PASS | children moved up, Startup Mode back to Last Active; toolbar stayed on Default |
| 04 S46a | PASS | Undo brings the mode back; Redo never enabled (answers above) |
| 04 S47, S48 | NOT REACHED | Device Pack Undo Import / History into a deleted mode not set up |
| 04 S50 | NOT REACHED | |
| 04 S56 | PASS | Switch, Unwind, Previous (hat east, swaps back twice), Cycle, Temporary (held then released) all on `modes.xml` (r1.py, r2.py) |
| 04 S57 | PASS | Cycle Child 1 > Child Child 1 > Child 2 > Parent > wraps to Child 1; the "skip deleted modes / only current mode / empty Cycle" cases not built |
| 04 S58 | PASS in part | (GC-PROFILES) message; "log once" still unproven |
| 04 S59 | NOT TESTABLE | tried Oldest and Newest on a Cycle that returns to a mode already on the stack: both gave the same trail (Default, Parent, Child 1, Child Child 1, Child 2, Parent, Child 2, ...), so my sequence did not hit a loop where they differ (2 tries) |
| 04 S60 | NOT TESTABLE | needs claimed vJoy outputs to see refreshed axis events |
| 04 S61 | NOT TESTABLE | thread of timer actions is not visible from outside |
| 04 S68 | PASS | one new binding = one new `<input>`; no actions = not written |
| 04 S69 | PASS | axis as button without virtual-button settings: load refused, reason given, old profile stays open (`work\tab_novb.xml`; message text is raw, see GC-PROFILES-5) |
| 04 S70 | PASS | "Treat as Button? Changing how this input is treated removes its action. This can't be undone." [Change and Remove / Cancel]; no question when the input has no actions |
| 04 S71 | NOT REACHED | |
| 04 S72-S75 | NOT REACHED | Device Pack import, snapshot of unfinished actions, Reuse lists not exercised |
| 04 S76 | PASS | dragging the Description action above Map to vJoy reordered them (`b10.py`) |
| 04 S77-S83 | NOT TESTABLE | window gone, replaced by the Library swap; spec stale (see above) |
| 04 S90, S91 | NOT REACHED | periodic callbacks ran earlier (GC-PROFILES) |
| 04 S92 | PASS | History "Restore to before this change" asks, puts the input back, marks unsaved; a whole-profile entry writes `base (history 2026-12-15 08.55.10 before).xml` next to it and leaves the profile unchanged |
| 04 S93 | PASS (gripe 2-5) | after Save: Undo works once the pane is closed and marks unsaved |
| 04 S95 | NOT TESTABLE | needs real Numpad key presses |
| 12 S1 | PASS | window opens; (Tools menu order not looked at) |
| 12 S2 | PASS | off at first; switch on changes Status |
| 12 S3, S4a, S6, S11, S16a, S18, S30, S33, S37, S42, S43 | NOT TESTABLE | listener never listens, helper never starts, no real keys, no lock in test mode (as GC-PROFILES) |
| 12 S4 | PASS | two timers, each own switch and wait box |
| 12 S5 | PASS | `test.set_windows` 5 min and 10 min shown as "Windows' screen saver wait (5 min)" / "Windows' display-off time (10 min)" (it showed "(never)" until the switch was turned on and the window refreshed) |
| 12 S9 | PASS | layout in the stated order, all texts read (`ssm_tab1.txt`) |
| 12 S10 | PASS | no Screen Saver Mode line in History after changing the settings |
| 12 S12 | PASS | Devices tab: Refresh Devices lists fake rows; Automatic / Manual |
| 12 S13 | PASS | Refresh Programs lists chrome.exe with detail; Ignore switch |
| 12 S14 | PASS | texts "chrome.exe is ignored: it no longer keeps the display on." / "chrome.exe is no longer ignored." / "Administrator rights were refused." (switch goes back); a System row gives "...keeps the PC awake." |
| 12 S17 | PASS | Refresh System lists the driver with "(driver)" and its detail |
| 12 S26 | PASS | "Devices can't be disabled: the helper isn't running..." with Try again (`shots\ssm_dev1.png`) |
| 12 S27 | PASS | Manual kept across Refresh; Remove forgets the row, the next Refresh brings it back as Automatic |
| 12 S28 | PASS | tabs Settings / Devices / Wake PC; tab choice is not remembered after closing the window (opens on Settings) |
| 12 S31 | PASS | Hold line "Waiting: tick at least one keyboard or mouse on Wake PC." with nothing ticked, "none" once one is ticked (the line is visible in the Hold row; GC-PROFILES reported it hidden at the first window size, it is just below the fold) |
| 12 S32 | NOT REACHED | |
| 12 S34 | NOT TESTABLE | needs the helper |
| 12 S35 | PASS | virtual device: both radios locked, note "(virtual: never switched off)" |
| 12 S36 | PASS | wait box clamps 0 to 1 s and 61 to 60 s, "abc" ignored (the control API reports "doesn't take", a test-tool wording) |
| 12 S38, S39 | PASS in part | rows "none yet" and "all back on" present; text with real time away not producible |
| 12 S40 | NOT TESTABLE | `test.read_tray` gives an empty menu until the tray menu is shown |

## Already known
- Load Profile action over unsaved edits: TMP-760 (gripe 1, listed again because it loses data in the released build).
- Dead Redo in Manage Modes: GC-PROFILES-9. Three or four copies of the listener sentence: GC-PROFILES-12.
- Raw parser text in load errors: GC-PROFILES-5 (I saw it again for the missing virtual-button entry).

## What works especially well
- The "Unsaved Changes" box is the same everywhere (New, Load, Recent, Exit, module windows) and Cancel always keeps the edit; all six edit kinds mark and clear the unsaved state exactly.
- Logical Device and OSC edits are included in the question, Discard really reverts them, and Save writes their own files.
- Mode switching at run time (Switch, Unwind, Previous, Cycle with inheritance, Temporary held and released) behaved exactly as specified.
- History Restore never overwrites: the whole-profile restore writes a copy next to the file.
- Rename moves every reference (inputs, targets, Startup Mode); the delete question states the number of bindings.
