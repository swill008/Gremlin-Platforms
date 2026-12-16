# GC-DME-B: Device Mapping Editor, second half (07 section 8: S75-S80, S82, S84-S86, S88, S90-S98, S101-S110, S113-S124, S126, S127)

Start 08:25, end 08:46 (clock `date +%H:%M`). Own copy 2.0.2, off-screen. Screenshots: `E:\GuiCheck\GC-DME-B\shots\`. Exports: `E:\GuiCheck\GC-DME-B\exp\`.
Test sticks plugged with `test.plug`: Stick B, Stick C (a map saved on each), Stick D (no map). Only this file was written in the repo.
Method: Python scripts over `drv.py`; I diffed every file under my home (module.json, pictures, history, configuration) before and after each step.

Counts (44 statements): PASS 42 (13 of them only in part, see the table), FAIL 0, NOT TESTABLE 2 (S103, S104), NOT REACHED 0.
Parts that could not be tested (no wheel call, no real printer, no OSC rows): wheel resize of the print area, Alt+drag, Freeform landscape on a real printer, the cached screen-sized copy of a 5000 px picture (S124), leader ends snapping to background snap points (S122).

## Gripes (worst first)

**GC-DME-B-1 (Awkward, medium)** Entering Background mode silently rescales and shifts the map.
- Screen: map, Edit, Ctrl+B or Edit > Background > Edit Background.
- What a user sees: the same rectangle that is 140 px wide in Foreground is 178 px wide in Background (about 1.28 times bigger), and the chip jumps from x 819 to x 721, while the status line still reads "View 100%". The Chips pool also disappears in Background mode but is still listed as visible by the window.
- Steps: draw a rectangle, note its size, press Ctrl+B, compare (`shots/shapes.png` against `shots/bgmode_layers.png`; coordinates also read through the API, three repeats).
- Expected: S94 says zoom is the same in both modes; the label and the scale should not change when only the plane changes. Certainty: high.
- Fix: keep one view (zoom and pan) for both planes, or show the real zoom in the label.

**GC-DME-B-2 (Bug, medium)** A picture shows "Picture missing: big.png" although the file exists, until the editor is left and reopened.
- Screen: map, Edit, Background.
- What a user sees: after a History restore (File > History > Restore) and then Ctrl+I with big.png, the picture row shows the grey "Picture missing" box (`shots/printarea.png`) although `pictures/big.png` (50558 bytes) is in the device folder and Save worked. Leaving Edit and entering it again shows it correctly. qt.log also repeats "QQuickImage: Cannot open ... cache/edit/.../added/bg1.png" (four lines) for the edit's deleted temporary folder, so something still points at the removed temporary copy.
- Certainty: medium. I saw it once (the same file name had been added, saved and removed earlier in that session, so a cached "missing" answer for that name is my guess, unproven). Could not prove the exact trigger.
- Fix: forget the cached result when a picture file is added, restored or the edit's temporary folder is deleted.

**GC-DME-B-3 (Bug, medium)** A damaged picture file is added without any complaint.
- Screen: map, Edit, Ctrl+I with `pics\corrupt.png` (7 bytes of junk).
- What a user sees: "Added to the background. Undo takes it away.", a layer row "Picture: corrupt.png" and the junk file copied into the device's `pictures` folder on Save; nothing is drawn. Nothing says the file is not a picture. (The row was removed again and Save deleted the file, S106.)
- Certainty: medium; seen once because the test dialog queue made my adds arrive out of order (the picker answers are used in order of the presses), and the row name and the saved 7-byte file show it clearly. Not repeated a second time.
- Expected: the existing "Nothing to add: no picture found." style message. Fix: check that the file decodes before adding.

**GC-DME-B-4 (Awkward, medium)** "Export failed." is shown in the Device Mapping Editor's message line, not in the Print & Export window.
- Screen: Print & Export, Export PNG with a folder that does not exist, and with a read-only file.
- What a user sees: nothing changes in the Print & Export window; the sentence "Export failed. x.png could not be written to E:\...\nonexist: the folder does not exist." appears in the editor window behind it. The text itself is correct for both cases (S91) and names file, folder and reason.
- Certainty: high for where it appears (read from both windows); whether it is visible to a real user depends on window stacking. Fix: show the failure in the Print & Export window too.

**GC-DME-B-5 (Awkward, low)** Disabled items give no reason.
- File > Templates > Save Layout as Template… is greyed on an empty map (S79 asks for exactly this) and Ctrl+Shift+S then does nothing at all; in the name dialog Save is greyed while the box is empty, and the box shows only the grey "Template name" hint. The same silent greyed Move to Background with a chip selected (the tooltip was not read). Certainty: high.
- Fix: a tooltip or one-line reason ("Nothing to save: the map is empty").

**GC-DME-B-6 (Wording, low)** Wording and message slips.
- The Save Layout dialog says "(File → Templates → Apply Template)" but that item exists only once a template exists; before the first save the menu shows just Save and Manage.
- After Apply Template the message reads "Layout copied. Save to keep it; Undo puts the old one back." (the word "copied" for an applied template).
- The template rename failure says "Tpl A could not be written to ...\templates: a template already has that name." (a rename, not a write).
- View menu item "Fit to Photo Frame" while S127 says "Background" names the plane everywhere.
- Certainty: high.

**GC-DME-B-7 (Looks, low)** Picture right-click menu: with the Picture section expanded, the other sections (Transform, Rotate and Flip, Arrange) are drawn as a second detached panel to the left of the menu, over the map, not below it (`shots/bg_rc_picture.png`). Certainty: high (seen twice).

**GC-DME-B-8 (Awkward, low)** History shows every Device Mapping Editor save with the same title "Saved Test Stick: Device Map" and only a time; eight entries in a row look identical and give no hint what changed (`shots/hist2.png`). Restore itself works with a clear question (S97). Certainty: high.

**GC-DME-B-9 (Looks, low)** The "Picture missing" placeholder is almost black (about #0b0c0e) on the black map, not grey; the label is readable only at full opacity (`shots/missing_edit.png`). The Print & Export preview of a Dark page still draws a white paper border (`shots/pe2.png`); unclear whether the PDF page is dark. Certainty: medium.

**GC-DME-B-10 (Awkward, low)** A message from earlier work stays visible in view-only mode: after File > Cancel, "Saved to the module file." sits under the "View only" banner (`shots/view_printarea.png`). Same family as GC-DME-6. Certainty: high.

**Note, not listed as a gripe (could be by design)**: dragging inside the Print & Export preview moves the print area opposite to the pointer (the picture follows the pointer, the frame stays). Both directions measured (drag +40,+30: area fx .3014 to .2791 and fy .273 to .2433).

**Test-mode artefacts, ignored**: `test.answer_dialog` answers are consumed in press order (one picker per press), which made some adds late; fake Stick B and Stick C cards say "0 buttons 0 axes 0 hats" on Home.

## Coverage table

| S | Result | Evidence |
|---|---|---|
| S75 | PASS | Edit > Copy Device Map from Device listed Stick B and Stick C, not Test Stick, not Stick D (no map), not Keyboard/OSC |
| S76 | PASS | tick defaults: background off, Mirror on for a device, off for a template; Copy replaced chips (chip at hot .57 became .43), kept the device's background without the tick, replaced it and copied bg1.png with the tick; nothing saved until Ctrl+S |
| S77 | PASS | copy outside Edit started Edit (Save/Cancel appeared); one Undo gave the old map back |
| S78 | PASS | mirrored copy then one Ctrl+Z, module.json nodes identical to before |
| S79 | PASS | "Saved as template Tpl A."; second save asks "Replace Template", Cancel keeps file, Replace rewrites; empty map: item greyed, Ctrl+Shift+S nothing, empty name: Save greyed (gripe 5) |
| S80 | PASS | Manage Templates: Rename (taken name: failure naming name, folder, reason; new name works), Export to .gtemplate (zip: template.json, pictures/*), Import (second copy got "Tpl A 2"), Delete asks "Delete template ... This can't be undone."; export to a missing folder: "Export failed. X.gtemplate could not be written to ...: the folder does not exist." |
| S82 | PASS | module.json ui.print keeps paper, landscape, margin, scale, light, includeBg; window shows Page Dark / Light, Include background, Freeform |
| S84 | PASS (displayed only) | 400-800% on the 7111 px map shows "Export: 16384 x 9216 pixels"; scale stops at 800%; I did not write the 150-megapixel file |
| S85 | PASS (Alt+drag not tried) | View > Set Print Area + drag: export 1672 x 2195 with Letter portrait (paper shape kept); Clear Print Area: 7111 x 4000 whole page; Undo brings the area back |
| S86 | PASS | frame drawn in Edit, absent in view-only (`shots/view_printarea.png`) |
| S88 | PASS (margins not measured) | Freeform PDF MediaBox 5333 x 3000 pt (7111 px at 96 per inch); Letter PDF 612 x 792 |
| S90 | PASS in part | Print... with the dialog cancelled: no file, no window, nothing printed; Freeform landscape NOT TESTABLE without a real printer |
| S91 | PASS | missing folder and read-only file both: "Export failed. <file> could not be written to <folder>: ..." (gripe 4 for where it shows) |
| S92 | PASS | Print & Export is not shown until File > Print & Export... |
| S93 | PASS in part | dragging the preview moves the area (saved printArea changed twice); wheel resize NOT TESTABLE (no wheel call) |
| S94 | PASS in part | keys: Ctrl+0 100%, Ctrl+1 and Ctrl+2 75%, 14 times Ctrl+= stops at 600%, 30 times Ctrl+- at 50%; wheel and Background mode zoom not driven |
| S95 | PASS in part | view and grid kept at once outside Edit (viewPct .5 in module.json, no History lines); guides in Edit: file unchanged until Save, a guide added then Cancel was dropped; guide creation outside Edit by dragging from the ruler did nothing (not proven) |
| S96 | PASS | Stick D (no module): zoom and Snap to Grid changed, no `modules\Stick D` created |
| S97 | PASS | each save is a History entry under Device Mapping Editor; Restore asks, brought back map and pictures (gripe 8) |
| S98 | PASS | Ctrl+, opens Device Map Options; Colors group was reopened as last group; changing Undo steps 80 to 60 wrote configuration.json at once |
| S101 | PASS in part | "Exporting..." shows for a 7111 x 4000 PNG while calls are still answered; failure shown as in Q19; single-export-at-a-time not proven |
| S102 | PASS in part | Search layers box, ten kind toggles (Background mode shows only Shapes, Lines, Pictures, Text); several on at once, none on lights All, All clears; search BUTT/rect/tex any case, kind words "shape" and "chip" match; "1 of 5" and "No layers match" lines; Background row stays under filter and search; Ctrl+F opens Layers and focuses the box; Enter selects the match; Esc clears. Not tried: Ctrl+F outside Edit, × button, persistence across devices, hotspot/leader dimmed heading |
| S103 | NOT TESTABLE | needs OSC address rows; this copy has no OSC module and the API has no way to add one |
| S104 | NOT TESTABLE | needs the editor's QML to fail to load; no way to force it |
| S105 | PASS | in Edit, Save after a History restore: "Module File Changed ... Keep Mine / Take Theirs / Cancel"; outside Edit the same restore reloaded the map at once (chip gone) |
| S106 | PASS | corrupt.png removed from `pictures` on Save once its row was deleted; used pictures stayed; device-photo.png regenerated |
| S107 | PASS | during an edit `modules\cache\edit\<id>\added\` holds the new picture and `start\` the old ones; Save and Cancel both leave the folder empty; the picture reaches `pictures\` only on Save |
| S108 | PASS in part | missing file shows the placeholder "Picture missing: small.png" in Edit, empty in view-only; Choose Picture... (right-click, Picture section) kept width and centre (.5000 both) and took the new proportions; print and export of a missing picture not checked |
| S109 | PASS | Copy with background tick and Apply Template: picture only in the edit's temporary folder until Save, Cancel left nothing |
| S110 | PASS | template folder holds `template.json` and its own `pictures\`; Applied to Stick C after the source device's pictures folder was deleted |
| S111-S112 | not in my list | |
| S113 | PASS | Ctrl+B in and out, Edit > Background > Edit Background, empty-space right-click "Edit Background" and "Exit Background Editing" (Ctrl+B shown in both menus), Done on the banner, Esc, double-click on the Background row |
| S114 | PASS | banner "Editing the background -- Done"; hint shown the first time only, absent on every later entry; nothing written to the module file or History |
| S115 | PASS | foreground drawn faintly, a click where the chip is selects the picture under it, unticking "Show foreground faintly" hides the foreground; no module.json or History change |
| S116 | PASS | dragging on the background in Foreground mode moved nothing (fx unchanged) |
| S117 | PASS | status line Foreground, Background, and "Foreground · Background hidden" with the eye off |
| S118 | PASS | Select All + Arrange > Align > Left in Background mode aligned five pictures (the locked one was skipped, as expected) |
| S119 | PASS in part | Background mode lists only the background layers with eye and lock each, no Background row; Group Selected not tried; reorder and rename not tried |
| S120 | PASS | Background row in Foreground mode: double-click enters Background mode; lock locked all six pictures, Unlock all frees them; eye hid it on screen, Opacity 100% to 48%; module.json, History and files unchanged |
| S121 | PASS | marquee of rectangle and text box, Ctrl+Shift+B: "Moved to Background", landed on top of the background in the same order, one Ctrl+Z took both back; a chip alone: Move to Background greyed; Ctrl+Shift+B shown in the Arrange menu |
| S122 | PASS in part | a background picture 2.4 px from a foreground rectangle edge did not snap to it; a second background picture 2.7 px from the first's edge snapped exactly (both fx .40069). Foreground-to-background snap points and leader ends not tried |
| S123 | PASS | PNG exports: Include background on gives the picture colour in the middle, off gives page colour; Dark and Light both checked |
| S124 | PASS in part | a 5000 x 3000 PNG was kept byte for byte (50558 bytes) and exported at 7111 x 4000; the cached screen copy cannot be seen from outside, NOT TESTABLE |
| S126 | PASS | Help topic "Background and foreground" under Device Mapping Editor > The map, with Show me links at the Edit > Background step and at the banner; right-click items described in words |
| S127 | PASS in part | Home cards for Test Stick, Stick B and Stick C show the background picture, outputs and Logical Device show "No module photo"; "Fit to Photo Frame" in the View menu (gripe 6) |

## Already known
- "Favourites" UK spelling in Device Map Options (todo.md, near line 72), seen again in the Right-click menu group.
- Stale message line (GC-DME-6) and the 32 px push (GC-DME-2): the message line also stays after Cancel in view-only mode (gripe 10) and shifts the map again (I saw the map move up when the message was closed).

## Works especially well
- Copy Device Map and Apply Template: clear dialog, tick defaults exactly as the spec, nothing touched until Save, one Undo, pictures wait in the edit's temporary folder and leave nothing on Cancel.
- Templates: replace question, numbered import, export to a single .gtemplate with its pictures, failure messages that name file, folder and reason.
- Layers search and kind toggles are fast and match the spec's wording ("No layers match"; Background row always there).
- History restore of a Device Mapping Editor save, and the Keep Mine / Take Theirs question when the file changed under an edit.
- Background and foreground: all entry and exit routes, faint foreground, Move to Background/Foreground in one Undo step, snapping kept inside the plane.
