# GC-DME-A: Device Mapping Editor, second pass (07 section 8), GUI check 2026-12-15

Start 08:26, end 08:49 (`date +%H:%M`). Own copy 2.0.2, off-screen, fake Test Stick. Screenshots in `E:\GuiCheck\GC-DME-A\shots\`.
Only this file was written in the repo. Covers the 55 statements the first tester (GC-DME.md) did not reach.

Counts (55 statements): PASS 45, FAIL 4 (S12, S27, S42, S69), NOT TESTABLE 6 (S10, S15, S23, S50, S63, S73), NOT REACHED 0.
Several PASS rows are "PASS in part": the table says which part was not exercised.

How: scripts driving the real screen through the control API (menus, keys, drags, Layers rows), checking the saved `module.json`
(under `home\Gremlin Platforms\modules\...`) before and after, and pixel counts of the lit-chip colour for live-map checks.
Two program restarts (kill) for recovery tests. Logs: `log` shows only API lines; `qt.log` only "This plugin does not support raise()".
No crash, no hang.

## Gripes (worst first)

**GC-DME-A-1 (Bug, medium)** Undo after a Save brings back a picture layer whose file the Save already deleted.
- Screen: Edit, Background plane or Reset Layout. What a user sees: the map shows a dark box with "Picture missing: bg1.png"; saving again writes a layer that points at a file that no longer exists.
- Steps: add a picture to the background, Save, Edit > Background > Clear Background, Save, Ctrl+Z. Repeated with Edit > Reset Layout instead of Clear (pictures/ held only device-photo.png both times). Screenshots `shots/d3a.png`, `shots/i1b.png`.
- Expected: S41 and S106 say unused picture files go on Save, and S24 keeps the Undo history after a Save, so the two together lose the picture. The user cannot get the picture back except by adding it again.
- Certainty: high (reproduced twice). Fix: delete unused picture files only when the edit ends (leave Edit), or make Undo after Save refuse to bring back a layer whose file is gone and say so.

**GC-DME-A-2 (Bug, medium)** Old messages stay on screen for the next device and the next state.
- Screen: message strip at the top of the editor. What a user sees: "Saved to the module file." (and, after a failed save, the red "Not written. It is still only on this screen.") stays after switching File > Device to Keyboard, Logical Device, OSC or another stick, and after Discard; the second one then sits over a view-only map where nothing is "on this screen".
- Steps: Save on Test Stick, File > Device > OSC: the strip still says "Saved to the module file." (`shots/s7_OSC.png`). Failed save on a damaged file, then Discard: the red text is still shown over the view-only map (`shots/cur.png`). It also showed over the next device's Edit (`shots/s5a.png`).
- Expected: a message belongs to the action and device it came from; clear it on a device switch or when Edit ends. Related to the first tester's GC-DME-6 (stale text after Undo). Certainty: high. Fix: clear the strip when the shown device or Edit state changes.

**GC-DME-A-3 (Bug, medium)** A damaged module file is never named as damaged in the editor.
- Screen: File > Device > a stick whose module.json is not valid JSON. What a user sees: an empty map with no banner and a stale "Saved to the module file." (from the earlier device); Edit Mapping works; Save (Ctrl+S) shows only "Not written. It is still only on this screen." (the red strip), nothing about a damaged file; on Discard the file is untouched and a stale red "Not written..." stays.
- Expected: S12 "show a damaged module file as an empty map and refuse to save into it, saying so"; S27 "leave a damaged module file alone on Cancel, and say so". The file is left alone and Save is refused (those halves PASS, byte-identical file, `shots/s12d.png`), but the program never says why. The "Start Fresh" wording of to-do 56 is in the Home page card (StatusPage.qml:574), not in this window.
- Certainty: high. Fix: on opening, show "This device's module file is damaged. Saving is off until it is fixed or started fresh." and use that text for the refusal.

**GC-DME-A-4 (Bug, medium)** Reset Shape is greyed for every picture, including a rotated, flipped, cropped or stretched one.
- Screen: Arrange menu with a background picture selected. What a user sees: Reset Shape greyed; only Reset Picture is on, and that one also resizes to the "fresh add" size (width went from 45 % to 28 %, centre kept; this matches S161, so it is not a fault by itself).
- Steps: Ctrl+B, Ctrl+I a picture, Arrange > Rotate +15, Flip Horizontally, set Crop left 10; Arrange shows Reset Shape off. Repeated on a picture stretched by setting only Height (link off): off again (`shots/d5pre.png`).
- Expected: S42 "put its shape back with Reset Shape"; S154 "Reset Shape on a picture should also give back the picture's own proportions, keeping its current width and centre". Code reads as if it should be on: `qml/rig_commands.js:327-332` (`_canResetShape` needs `transformModesFor(n).length`, which I could not prove is empty for pictures). Rotation and crop could not be put back short of Reset Picture (which also resets width).
- Certainty: high for the greyed menu (twice), medium for the cause. Fix: allow Reset Shape on a picture when it is turned, flipped, cropped, skewed or its box is the wrong shape.

**GC-DME-A-5 (Awkward, medium)** Confirms the first tester's GC-DME-1 with exact numbers: only the outer ~5 px of a chip drag the chip.
- A chip drawn 482-518 px wide at 100 %: pressing at x=485 and dragging moves the chip (chipFy 0.048 to 0.197, hotspot unchanged); pressing at x=490 or 495 (the middle, where the text is) moves the hotspot instead (hotFy 0.058 to 0.2076, chip unchanged). The hotspot sits 15 px right of the chip centre, so its grab area covers most of the chip. Dragging the chip onto the pool also only works from the left rim (S51 passes from x=485 and fails from the centre because the centre pulls the hotspot). The answer to "does dragging a freshly placed chip pull out its hotspot": yes, from the centre, reproduced three times. Certainty: high.

**GC-DME-A-6 (Awkward, medium)** At the default window size (1180 x 980) the picture's Look sliders (Brightness, Contrast, Greyscale, Opacity) are cut off.
- Screen: Properties panel with a picture selected: the heading "Look" is the last visible line at the very bottom (`shots/d3a.png`); the sliders are below the window edge. They appear only after enlarging the window to 1400 px high (`shots/d4a.png`). I did not try the mouse wheel on the panel, so "no scroll" is unproven.
- Expected: S43 offers Look and Opacity on every picture; the user must be able to reach them. Certainty: medium. Fix: let the Properties panel scroll, or put it above Layers when a picture is chosen.

**GC-DME-A-7 (Missing, low)** Keyboard, Logical Device and OSC maps (and an empty stick) are a blank black area with only the "View only" banner; no line says "no map drawn yet, choose File > Edit Mapping to draw one" (S7 passes: they open without a stick; `shots/s7_OSC.png`). Certainty: high.

**GC-DME-A-8 (Awkward, low)** S44 says the hide/lock flags are saved only when on. A background item with both flags off is saved with `"locked": false, "pinned": false` (only `hidden` is left out when off). Same on foreground chips ("highlight", "curve" and so on are written too). Certainty: high (module.json read-back). Fix: drop false flags on save or change the statement.

**GC-DME-A-9 (Awkward, low)** S69 says a file without a photo frame value opens as is and is not written back. Open and Cancel leave it byte-identical (PASS), but opening, Edit and Save with no change adds `"photoWell": 0.75` (positions unchanged). Certainty: high on the behaviour, medium on what S69 means.

**GC-DME-A-10 (Wording, low)** A chip with the action text shows "vJoy 1 B1 (no output module)" and "→ Parent" (`shots/i2a.png`, `shots/f3A.png`); S16 says "(not claimed)". The program's wording is the settled one elsewhere (05 hands-on results), so the spec line is stale. "→ Parent" alone on a chip does not say it is the mode the action goes to. Certainty: medium.

**GC-DME-A-11 (Awkward, low)** Deleting a device from its card asks twice: "Delete Device ... Continue" and then "Delete Damaged Stick (2)? ... Delete Device". Both texts are accurate; the first is over-long. (Outside this window; noted because S13 passes through it.) Certainty: high.

**Test-mode artefacts, not gripes**: a stray "Open Profile" window appears after `profile load` and blocks menu presses until closed (known from 2026-12-14); a replugged fake stick gets a new id and name "Test Stick (3)" with an empty map, so the reconnect load of S5 could not be shown; `window.set` on a Look slider moves the knob but only the first Undo showed the value was stored (the real drag path works).

## Coverage table

| S | Result | Evidence |
|---|---|---|
| S6 | PASS | unplugged Test Stick: banner "Connect Test Stick to see its device map."; Export PNG wrote a file identical in size and non-black pixels to the plugged one |
| S7 | PASS | File > Device > Keyboard, Logical Device, OSC each open (title changes), empty map, no stick needed (GC-DME-A-7 for the empty state) |
| S9 | PASS | two sticks "Test Stick" and "Test Stick (2)": each its own folder and module.json; saving (2) left Test Stick's 4 nodes untouched |
| S10 | NOT TESTABLE | the card menu has no Rename (Module, View, Cards, Device submenus listed); did not find the rename path in two tries |
| S12 | FAIL | refuses to save, file byte-identical, "Not written..." shown; never says "damaged" (GC-DME-A-3) |
| S13 | PASS | Delete Device on the card closes the editor window showing that device (after two confirmations) |
| S14 | PASS in part | chip lit while pressed, unlit on release (pixel count 473 vs 0), tooltip "Button 2" seen, left-drag pans outside Edit (+100,+100), middle-drag pans back, Ctrl+= zooms 100 to 125 %. Space+drag, wheel and pan cursor: NOT TESTABLE (no key hold, wheel or cursor read in the API) |
| S15 | NOT TESTABLE | all Test Stick inputs are claimed, and the API's input is the driver report; cannot tell "input module feed" from "raw hardware". Chip lights with Run stopped |
| S16 | PASS in part | "vJoy 1 B1 (no output module)" on the chip (wording, GC-DME-A-10); a claimed output was not available |
| S17 | PASS | placing, moving, renaming, deleting, Reset Layout: `state` says `unsaved: no` for the profile throughout |
| S18 | PASS | no "wire" in any window text or in the editor's QML files (grep) |
| S21 | PASS | typed "Fire", Shift+Enter, "Two" in the chip's rename box, pressed Ctrl+S without Enter: module.json friendly = "Fire\nTwo" |
| S22 | PASS | after several saves module.json still has kind, device, direction, boundGuidLocal, claim (axes 1,2,3,6,7,8 and 64 buttons unchanged), ui, page keys |
| S23 | NOT TESTABLE | cannot crash mid-write; no .tmp or .bak file is left beside module.json after any Save |
| S24 | PASS | move then Undo back to the saved state: File > Cancel leaves with no question |
| S25 | PASS | change then Cancel: "Unsaved Changes" with Cancel / Discard / Save; Save saved (file changed) and left Edit |
| S26 | PASS | added two chips and a background picture, Discard: module.json byte-identical, no pictures/ files left; picture sat in `cache/edit/<guid>/added/` while editing |
| S27 | FAIL | file left alone (PASS) but not said to be damaged and a stale red message stays (GC-DME-A-3, -2) |
| S30 | PASS | background picture alone makes Cancel ask |
| S31 | PASS in part | window closes with Ctrl+W, no extra windows left; main command list holds only the one Tools entry, nothing added by the editor. Leaked objects: NOT TESTABLE |
| S33 | PASS | typing 1 into "Seconds between recovery copies" shows 10 after Enter (floor of 10 s). The timer itself fires on demand in test mode, so the 10 s spacing was not timed |
| S35 | PASS | offer "Unsaved Edits Found" open, switched to Test Stick (2): offer gone, (2)'s file unchanged, Test Stick's recovery.json still there |
| S36 | PASS | state.json set to `committing`, module.json emptied, no recovery copy, restart: opening Edit put the 5-node saved map back (md5 equal to `start/module.json`), temp folder removed. A crash in phase `editing` with no recovery copy drops the temp folder (code: module_pictures.rs:1104) |
| S37 | PASS | edit then Undo back to saved, timers forced: recovery.json removed without a message |
| S38 | PASS | recovery.json replaced with "{ garbage": no offer shown |
| S41 | PASS | Clear Background: layer gone at once, no question, one Ctrl+Z puts it back (but GC-DME-A-1 after a Save) |
| S42 | FAIL | move (arrows), rotate +15, flip, crop (Properties) and Reset Picture work on a background picture; Reset Shape is greyed (GC-DME-A-4) |
| S43 | PASS in part | Look values and Opacity change with the sliders, saved under `look`/`opacity`, Undo steps back one change at a time; picture dimmer on the live map. Prints/exports with Look: not checked; sliders cut off at default size (GC-DME-A-6) |
| S44 | PASS | hide and lock from the picture's own Layers row in Background mode saved as `hidden`/`locked` true and removed when off (but see GC-DME-A-8) |
| S47 | PASS | Chip only ticked: new chip saved with `hotHidden: true`, no leader (spines empty); it still carries hotspot numbers |
| S48 | PASS | Shift+Enter in the rename box: two-row chip "Fire / Two" (`shots/p5pre.png`) |
| S49 | PASS | Ctrl+A, Delete: all gone; one Ctrl+Z brings back all 4 |
| S50 | NOT TESTABLE | needs a leader or callout drawn to another chip (arm-and-click gestures); not reached with the API in two tries |
| S51 | PASS in part | chip dragged from its left rim onto the pool leaves the map; Undo brings it back (GC-DME-A-5: centre drags pull the hotspot). Locked chips staying: not tried |
| S53 | PASS | three chips grouped with Ctrl+G (one `stack` node); trash on the group's Layers row removed group and members; one Undo restored |
| S54 | PASS | Send to Back via the Layers selection moved the node to the front of the saved array (Button 7 from last to second); not re-read after reopen |
| S55 | PASS in part | five Right-arrow nudges moved the chip 0.0056 and one Ctrl+Z undid all five. Hide Selected and a colour-picker drag: not tried |
| S56 | PASS in part | Undo/Redo work (Ctrl+Z / Ctrl+Y); the option "Undo steps" shows 80. Count limit and "only while editing": not tried |
| S57 | PASS in part | Clear Background, Add Picture to Background (Ctrl+I) and Reset Layout each undo in one step; "Show foreground faintly" and mode switch added no step. Move to Background/Foreground, print area, guides: not tried (Move to Background is greyed with a chip selected, no reason shown) |
| S58 | PASS | with Press to find on: Button 1 pressed selects its chip (Cut/Copy/Delete appear), Button 20 pressed lights green in the pool (`shots/i1b.png`) |
| S60 | PASS in part | View > Fit to Photo Frame moved chips from 0.112/0.847 to 0.306/0.673; Ctrl+Z put them back and the item is on again. Whether it is off after one use in the same edit: not read |
| S61 | PASS | Reset Layout asks (text says Ctrl+Z brings it back), Cancel keeps everything, Reset Layout empties the map, Ctrl+Z restores 6 nodes |
| S62 | PASS in part | Insert > Import Picture put a foreground picture (no plane) in the map, copy waited in `cache/edit/.../added/` and went to `pictures/` on Save; Ctrl+I goes to the background by design. Paste Picture and drop: NOT TESTABLE |
| S63 | NOT TESTABLE | no file-drop call in the API |
| S64 | PASS | Ctrl+A, Ctrl+C, Ctrl+V: 7 nodes became 12 |
| S65 | PASS | copied on Test Stick, opened Test Stick (2), Edit, Ctrl+V, Save: 6 chips pasted into (2) (note: a second chip for the same control, Button 1, is then on the map twice) |
| S66 | PASS in part | hidden Button 1 does not light on the live map (0 lit pixels) while Button 2 does (467). Left out of exports: not tried |
| S67 | PASS in part | style "MyS" saved on one stick is listed under Options > Library > Styles while another stick is shown. Recent colours: not tried |
| S68 | PASS | module.json: pageW 32000, pageH 18000, photoWell 0.75 (24000 x 13500 frame is 75 % of the page) |
| S69 | FAIL | opens as is and Cancel leaves it byte-identical; Save adds photoWell 0.75 (GC-DME-A-9) |
| S70 | PASS | Chip Text Name / Action / Name and action: chip shows "Button 3", "→ Parent", "Button 3: → Parent" |
| S71 | PASS in part | Follow the Program, Parent and Child 1 gave different chip text ("→ Parent" vs "Cycle Child 1/Child Child 1/Child 2/Parent"). Running mode following: not tried |
| S72 | PASS in part | a control with no action in Default shows the parent's text ("→ Parent"); I did not separate it from a Default action with that text |
| S73 | NOT TESTABLE | needs Manage Modes rename/delete while the labels mode is chosen; not reached |
| S74 | PASS | Labels Mode "Child 1", close with Ctrl+W, reopen: back on Follow the Program (Chip Text stays "Action", as an option) |

## Already known
- Stray "Open Profile" window after `profile load` (2026-12-14).
- "Move to Background" greyed with a chip selected with no reason (GC-DME note under S121).
- Picture left selected after Add Picture to Background and print-area frame shown on new maps (GC-DME-11, GC-DME-8).

## Works well
- Recovery: after a kill the offer names the time, Not now / Discard / Restore; a damaged recovery file is ignored; an interrupted Save is put back from the temp folder.
- Cancel and Discard leave module.json byte-identical and leave no picture files behind.
- Group delete from Layers, Reset Layout and Ctrl+A/Delete are each one Undo step; the Reset Layout question says Ctrl+Z brings it back.
- Chip rename box handles two rows (Shift+Enter) and is saved by Ctrl+S while still open.
- Every call and key answered quickly; no error in the log from anything I did.
