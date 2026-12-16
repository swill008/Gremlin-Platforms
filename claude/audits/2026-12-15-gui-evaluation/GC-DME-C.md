# GC-DME-C: Device Mapping Editor, S128-S161 and S163 (07 section 8), GUI check 2026-12-15

Start 08:30, end 08:43. Own copy 2.0.2, off-screen, fake Test Stick. Screenshots: `E:\GuiCheck\GC-DME-C\shots\`. Scripts: `E:\GuiCheck\GC-DME-C\s*.py`.
Only this file was written in the repo. Extends GC-DME.md (its gripes 1, 2, 3, 6, 8, 11 are confirmed again, see below).

Counts (of 35 statements): PASS 21 (8 of them in part), FAIL 2 (S133 partly: menu keys; S161 partly: stale greying), NOT TESTABLE 12, NOT REACHED 0.

## Needs a visible check (off-screen artefacts, per the lead's note)
Esc / Enter during a drag, crop mode (S148 Enter/Esc), popups closing with Esc (my `esc()` helper often left a menu open, so some keys were swallowed until I clicked away). Not gripes.

## Gripes (worst first)

**GC-DME-C-1 (Bug, medium)** The Arrange menu's Reset Shape and Reset Picture rows do not follow the picture's state until it is selected again.
- Screen: Arrange menu, picture selected.
- What a user sees: they stretch or flip a picture, open Arrange and Reset Shape and Reset Picture are greyed although the Properties "Reset Picture" button is enabled. After Reset Picture the same rows stay enabled while the button is greyed. Click away and select the picture again and the rows are correct.
- Steps: select a fresh picture, Arrange > Flip Horizontally, open Arrange: Reset Shape / Reset Picture greyed (btn in Properties enabled). Reselect: enabled. Reproduced three times (`s26.py`).
- Expected: S161 "greyed out when there is nothing to reset". Cause (not a test artefact): the rows' enabled bindings call `RigCommands.enabled(e, id)` in `qml/DialogDeviceMappingEditor.qml:2395` (`cmdOk`), which QML does not re-evaluate when the picture changes. Certainty: high.
- Fix: refresh the command rows' enabled state when the menu opens (as `refreshCommandTexts` does for texts).

**GC-DME-C-2 (Awkward, low)** Keys such as Ctrl+X, Ctrl+A and the Reset rows work, but opening Print & Export switches "Show Print Area" on for good (View menu tick turns on after Ctrl+P), so the red dashed frame appears on every map afterwards. This explains GC-DME-8 (not a default). Steps: View menu shows Show Print Area unticked, Ctrl+P, close, View menu: ticked. Certainty: high. Fix: leave the tick as the user set it.

**GC-DME-C-3 (Looks, low)** Chips on the map are tiny and do not grow with UI scale 150 % (text about 6 px while menu, panels and Layers text scale up; `shots/z150_full.png`). Rulers numbers are clipped at the left edge ("0", "10" cut off) and tiny (`shots/cancel1.png`). Certainty: medium (map zoom is separate from UI scale by design?).

**GC-DME-C-4 (Wording, low)** Properties uses "Greyscale" (Look section); the glossary rule is US spelling ("Grayscale"). Certainty: high (read in Properties of a picture; not checked against glossary.md which has no entry).

**GC-DME-C-5 (Wording, low)** The leave prompt after Cancel (Ctrl+Shift+W) has buttons "Cancel / Discard / Save": "Cancel" here means "stay in the editor", which reads like the command just chosen. Text "Editor changes are not saved. Leave without saving and this work will be lost." (`shots/cancel1.png`). Suggest "Keep Editing". Certainty: high.

**GC-DME-C-6 (Awkward, low)** The message line ("Saved to the module file.", "Mirrored ...") is never replaced by later actions: Import Picture, Duplicate, Reset Picture, Flip, Clear Background gave a message only for Clear; the old Save text stayed through ten unrelated edits and into View-only mode after Discard (`shots/afterdiscard.png`, `cur100.png`). Same family as GC-DME-2 and -6. Certainty: high.

**GC-DME-C-7 (Awkward, low)** Insert menu shows only Shape, Line, Text, Import Picture, Shape Around Selection, Stop Drawing; S134 also lists table row / column / cell inserts, which are not in Insert (may live under Format > Table; could not prove they are missing, the Table menus were not opened). Leader menu with nothing selected: every row greyed, no reason shown.

**GC-DME-C-8 (Looks, low)** Zoomed out to 50 % the grid is 743 x 700 px beside a 620 x 350 page (the red print frame), so the grid is not 1.2 times the page (S159 says the map's box, so this is the box's shape, not a spec fail): large empty grid above and below the page (`shots/zoomout.png`). Certainty: medium.

**Could not prove**: the star click in right-click menus (S137): a click at the right end of the Duplicate row ran Duplicate and added no favourite (the star is hover-only, no hover call, so my click position may have missed the star). After multi-select scaling (S153) the chip's hotspot did not move or scale (the hotspot was not itself selected). Stale "Open Profile" window not seen this run.

## Coverage table

| S | Result | Evidence |
|---|---|---|
| S128 | PASS | Chips left, Layers right; title drag moves nothing; no float or lock; grip drag resizes; pin works (`s3.py`) |
| S129 | PASS | fold arrow leaves 7 px ajar edge; hover (pointer left after a click) shows name, pin, tool tip "Unpin: slides out over the map and folds when you click the map" (`shots/peek.png`); click on strip opens at last width; unpinned Chips folds on map click; pinned ones take width (narrowing folds them). Slide timing not measured |
| S130 | PASS | view-only: no panels; Ctrl+E brings both back as left; Ctrl+B folds Chips, banner "Editing the background" / Done, Ctrl+B again restores |
| S131 | PASS | Chips 210-520 and Layers 220-560 (grips at 204/514 and 620/960 with 6 px grip); 1180 -> 900 wide with both pinned folds Chips first (map 417 < 420); with Layers 560 at 880 both fold; they return at 1180; minimum window 880 x 720 (unscaled), 1320 x 1080 at 150 % |
| S132 | PASS | filter box own row, Reset and Chip only beneath (also at 150 %) |
| S133 | FAIL in part | keys work: F6, F7, F4, Ctrl+R, Ctrl+;, Ctrl+', Ctrl+Shift+', Ctrl+Shift+;, Ctrl+=, Ctrl+-, Ctrl+0/1/3, Ctrl+H, Ctrl+Shift+T, Ctrl+Shift+S, Ctrl+, , Ctrl+K, F1, Ctrl+P, Ctrl+X, Ctrl+A, Ctrl+M; not while typing in the pool filter (F7, Ctrl+R, Ctrl+; do nothing, `s46.py`). FAIL: View menu rows show no keys beside Chips, Layers, Properties, Rulers, Show Guides, Snap rows (GC-DME-3, `shots/mview.png`) |
| S134 | PASS in part | menus Insert, Arrange, Leader, Format present, greyed with nothing selected; Arrange has Reset Picture; see GC-DME-C-1 and -7 |
| S135 | PASS in part | order File, Edit, View, Insert, Arrange, Leader, Format, Help; View rows as listed; Edit rows appear and vanish (GC-DME-4) |
| S136 | PASS | right-click (also at 50 % zoom and outside the grid): Cut Ctrl+X, Paste, Paste Here, Select All, Show in Layers, Properties... F4, Repeat "Flip Horizontally" on a picture; empty menu shows no Repeat |
| S137 | NOT TESTABLE | star shows on hover only, no hover call; favourites list is not an exposed option and Device Map Options is not in `options`; see Could not prove |
| S138 | PASS | texts match the spec with links `dmeViewOnlyDevice` / `dmeViewOnlyEdit`; no x; gone while editing; back after Cancel > Discard |
| S139 | PASS | 3 px drag: X/Y unchanged; 6 px drag moved (snapped to grid) |
| S140 | PASS | handles on the picture's edges (`shots/pic2.png`, `multi1.png`); after a side stretch width and box agree |
| S141 | PASS in part | corner drag keeps proportions (ratio 0.3375 before and after); side handle stretches one way; Shift and Alt NOT TESTABLE (window.drag has no modifiers: `window_plumbing/tools.rs` `drag_call` sends mouse events with no modifier bits) |
| S142 | NOT TESTABLE | no modifiers on drag; code: `RigPointerArea.qml:171-174` `snapOffHeld` = Control, `altHeld` = Alt |
| S143 | NOT TESTABLE | Alt+drag; code `RigPointerArea.qml:171` |
| S144 | NOT TESTABLE | Shift while moving; code `RigPointerArea.qml:172` |
| S145 | PASS | Shift+Right moved 1.08 against plain 0.1 (ten times, not the grid size); Shift+Down 1.91 each against 0.2 |
| S146 | NOT TESTABLE | Shift / Alt draw; no modifiers; code only |
| S147 | NOT TESTABLE | Ctrl+Shift+drag skew; code `RigPointerArea.qml:342` |
| S148 | NOT TESTABLE | crop menu row exists (picture right-click > Picture > Crop); Shift, Enter, Esc need modifiers or are unreliable off-screen |
| S149 | PASS in part | right handle dragged 56 px past the left edge: `flipH: true`, width 4.55 % (= the 56 px); vertical not tried |
| S150 | NOT TESTABLE | a drag call cannot take Esc mid-drag; code `RigPointerArea.qml:52` cancels |
| S151 | NOT TESTABLE | the readout box exists only during a drag; no mid-drag screenshot |
| S152 | NOT TESTABLE | pointer shape not readable |
| S153 | PASS | Ctrl+A on picture and chip: 8 handles plus rotate; corner drag scaled the picture (ratio kept 0.3375), the chip kept size 18 and moved, one Ctrl+Z undid all (`s30.py`) |
| S154 | PASS in part | Import placed 300 x 500 picture at 20.25 x 60 % (own proportions); Reset Shape on a stretched flipped rotated picture: width and centre kept, height by own proportions, flip and rotation cleared. Choose Picture not tried |
| S155 | PASS in part | link button (tool tip "Keep proportions", on): Width 10 gave Height 29.63 (ratio kept); off: independent; catch-area growth at 150 % not measured |
| S156 | PASS | Button 2 dropped at (700,600): hotspot at 0.6758/0.6262 (expected 0.677/0.627), chip centred on it. Drag of a fresh chip still pulls the hotspot (GC-DME-1) |
| S157 | PASS | 5000 x 3000 background gave `device-photo.png` 1024 x 614 RGBA at Save; no background: no file; Clear Background + Save removed it |
| S158 | PASS in part | picture, chips and rulers sharp in screenshots at 100 %, 50 % and 150 %; chip text very small (GC-DME-7) |
| S159 | PASS in part | grid wider than the page at 50 % zoom with a faint border; right-click outside the grid works; export had none (GC-DME) |
| S160 | PASS | holding Button 2 changes the editor's picture, releasing changes it back (`s52.py`) |
| S161 | PASS in part | Reset Picture (button and Arrange): 20.25 x 60 %, centre kept (x 0.451, y 0.5), flip and rotation gone; button greys when nothing to reset. FAIL in part: menu rows stale (GC-DME-C-1). Locked and several-at-once not tried |
| S163 | PASS | Press to find: unplaced Button 40 gives "Button 40 is not on the map yet: it is in the pool."; with filter "Axis" the note adds "(clear the filter to see it)"; visible one gets no suffix; a placed control is selected. 2 s light and scroll not checked visually |
| UI scale 150 % | PASS | after Ignore Windows display scaling = yes and a restart: menu, Layers, Properties scale; no clipping; both panels fit at the minimum window (Chips folds); chips on the map do not scale (GC-DME-C-3) |
| Smallest size | PASS | 880 x 720: Layers 220 + map; Chips folded; usable |
| Log | PASS | system log: only API lines; qt.log: no warnings |

## Already known
- Duplicate message-line shift (GC-DME-2), hotspot drag on a fresh chip (GC-DME-1), stale mirror message (GC-DME-6), picture left selected (GC-DME-11).

## Works well
- Side panels: limits, pinning, folding and narrowing all behaved exactly as specified.
- Reset Picture and Reset Shape give exact, centred results; one Undo for multi-select scaling.
- device-photo.png is made, size-capped and removed correctly.
- Press to find note texts are right including the filter suffix.
