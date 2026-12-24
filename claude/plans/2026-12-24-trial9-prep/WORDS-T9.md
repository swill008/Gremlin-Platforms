# WORDS-T9: new sentences for trial 9 that are not yet in claude/glossary.md

Prepared by WORDS, 2026-12-24. For the user to approve in one go. Nothing was edited except this file.
How to answer: "approved as recommended" takes every row as written; or name the row numbers to change.
Method: each candidate was searched for in claude/glossary.md on mem/tools (act-stage2), pf9/trial9, pf9/int9 and spec/stage2-answers. None of them is in any of the four (the glossary there has no row for gates, central boxes, frames, grid or guides). "Glossary row" below names where the row would sit (the Binding Flow Editor block, rows 282 to 300).
Already approved and NOT repeated here: the words round W1-W92 (the user, ~11:00, "words approved as recommended"), the 07:12 words table, the second small round (W14 and others), and the 08:55 editing answers. Those still need their glossary rows written, but they need no new yes.
"Said already" means the user's own words or an "approved as recommended" answer today covers it; those rows only need the glossary row written. "NEW" means no approval yet.

## A. Central box (branch refs/remotes/box-ctl/s2/central-optin 63bc19484, on s2/batch)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 1 | Make a Central Box | Right-click menu row on a path's Mode or Claim gate; also the Undo step name | Binding Flow Editor, gates and central boxes (new row) | Said already: the user's words "make a central box only when I choose it" (15:40); the row text is the box's reading of them |
| 2 | Split into Gates | Right-click menu row on a central box (Mode or Claim); also the Undo step name | same row | Said already (same answer) |
| 3 | Move Central Box (Undo: "Undo Move Central Box"; the contract marks it draft) | Undo/Redo step name after dragging a central box | same row | NEW (draft) |
| 4 | No other path in this mode passes this gate. | Tip on the greyed Make a Central Box row | same row | Said already (listed as "the user's words" in the finding) |
| 5 | These paths already pass one central box. | Refusal answer of flowEditor.gate.joinCentral (control API and status bar) | same row | NEW (draft) |
| 6 | No central box is named <id>. | Refusal of flowEditor.central.split / .move | same row | NEW (draft) |
| 7 | No <gate> gate makes a central box. | Refusal of joinCentral for a gate name that has none | same row | NEW (draft) |
| 8 | A Claim gate is joined for one device. | Refusal of joinCentral on a Claim gate that spans devices | same row | NEW (draft) |
| 9 | Only a Mode or Claim gate makes a central box. | Refusal of joinCentral on a Pause gate or the folded chip | same row | NEW (draft) |
| 10 | the central boxes were changed since | Fragment of the layout-conflict wording (SPEC-PENDING "words round"); the full sentence is not in the finding | same row | NEW and incomplete: ask the box for the whole sentence before approving |
| 11 | Help sentence: Right-click a Mode or Claim gate and choose Make a Central Box to draw it once for every path in that mode that passes it; each path meets it at its own numbered point. Right-click the box and choose Split into Gates to put the gates back. | Help, Binding Flow Editor chapter | Help text, not a glossary row | NEW (draft) |

Clash check: "central box" and "gate" appear in no glossary row at all, so one row naming **Mode gate**, **Claim gate**, **Pause gate** and **central box** is needed first. Menu rows are Title Case ("Make a Central Box") while the glossary writes box names in lower case after the word ("a Wait box"); the menu rows follow the menu style (Insert > Frame, Zoom to Fit), so no clash, but the refusals say "central box" in lower case on purpose. Row 3 note: the other two Undo labels are menu words; "Move Central Box" matches Stage 1's "Move Mode gate" and "Move inherited chip" (pf9/trial9), so the three read alike.

## B. Labelled frames (pf9/frames 3c7981285)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 12 | Frame (menu row Insert > Frame; the default label of a new frame; a second one is "Frame 2", then "Frame 3", when taken) | Insert menu; the new frame's tab | Binding Flow Editor, frames (new row) | Said already (approved picture, ~16:08 "approved"; user's "labled frames") |
| 13 | Insert Frame | Undo step name | same | NEW (draft) |
| 14 | Move frame <label> / Resize frame <label> / Rename frame <label> / Delete frame <label> / Delete <n> frames | Undo step names, one step each | same | NEW (draft) |
| 15 | A frame needs a label. | Refusal when a rename is blank | same | NEW (draft) |
| 16 | No frame is named <id>. | Refusal of every flowEditor.frame.* call with a wrong id | same | NEW (draft) |
| 17 | Select a Frame / Move a Frame / Resize a Frame / Rename a Frame / Delete a Frame | Control API action-list texts (the add action has its own text) | same | NEW (draft) |
| 18 | Control API argument help: "The frame's id, as the chart's frames give it." / "Its left, a point on the chart's world plane." / "Its width (a box's at least)." / "Its height (a box's at least)." / "Its label; left out, "Frame" (or "Frame 2"… when taken)." / "The frame's new label." / "Add it to the selected frames, or take it out." / "Move the frame alone (Ctrl+drag); left out, what is fully inside it goes with it." | flowEditor.frame.* argument help | same | NEW (draft) |
| 19 | Help lines (7 + 3): "Choose Insert › Frame, then drag on the chart where the frame goes. Type its label and press Enter." "Drag the frame by its label or its edge. Every box that is fully inside it moves with it." "Hold Ctrl while you drag to move the frame alone, without the boxes." "Select the frame and drag one of its eight handles to change its size. Nothing else moves." "Double-click the label, or select the frame and press F2, to rename it." "Select the frame and press Delete to take it away. The boxes inside it stay where they are." "Nothing is put into a frame for you. A box belongs to a frame only while it sits fully inside it." "Each change to a frame is one Undo step. It also works while the profile is running." "A frame is saved with the profile's layout. It makes no History entry, and Compare doesn't count it." "Frames stay in the profile: an export of a device or a Device Library configuration doesn't take them." | Help, Binding Flow Editor chapter (qml/help/binding_flow_editor.js) | Help text | NEW (draft); the user's ~16:08 picture answer covers the behaviour, not the words |
| 20 | Tool tips (the "noAction" notes): "A press on the frame's edge selects it; a drag runs flowEditor.frame.move." and four like it | Hover notes for the control API, not user-facing | none | Internal; no approval needed |

Clash check: "Frame" is already used in the glossary for the red debug frame (row 36) and the trace point FRAMES (rows 378, 399). No clash in the same window (those are other windows), but Help and menu words should always say "labelled frame" on first use so it is not read as the debug frame. Also: the Undo labels mix cases ("Insert Frame" capital F, "Move frame Throttle" lower case); the other flow Undo labels are "Move 2 boxes", "Place Button 3", "Move Mode gate", so "Move frame <label>" is consistent and "Insert Frame" is the one that follows the menu row. Suggest keeping both.

## C. Grid, snap, guides, no bands (box GRID, not merged yet; contract E:/RustBuild/tmp/check-stage1/NOBANDS-CONTRACT.md)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 21 | View menu: Grid > Show Grid (Ctrl+'), Size (1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 200, 400), Snap to Grid (Ctrl+Shift+'), Snap to Entities (Ctrl+Shift+;), Show Guides (Ctrl+;), Clear Guides | View menu of the Binding Flow Editor, after Fade Highlights | Binding Flow Editor, View menu (new row) | Said already (questions 20-22 a, "approved as recommended"); copies the Device Mapping Editor's words |
| 22 | Add Guide / Move Guide / Delete Guide | Undo step names | same | Said already (question 20 a) |
| 23 | No guide axis z: give x or y. | Control API refusal | same | NEW (draft, box GRID) |
| 24 | No x guide 3. | Control API refusal | same | NEW (draft, box GRID) |
| 25 | Hold Ctrl while dragging to skip snapping. (Help; copied from the Device Mapping Editor's Help) | Help, Binding Flow Editor chapter | Help text | Said already (copy rule), exact line is the box's |
| 26 | Mode tag on a control box when the profile has 2 or more modes, and on the inherited chip: the shape follows the lane title today, "Mode Combat" or "Mode Combat · inherits from Default" | On the box and chip | Binding Flow Editor, boxes (new row) | Said already as a picture (~16:08); the tag's exact words are NOT written anywhere. Check against the picture at claude/audits/2026-12-24-no-bands-pictures/ |
| 27 | S104 rewrite "The canvas grows to wherever its items are, and scrolls and zooms as one plane." | Spec sentence, not a screen word | none | Spec only |

## D. Show Only a Mode (answer 24 a, plan only, nothing written yet)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 28 | Show Only a Mode (View menu), a submenu of the profile's modes plus an off choice | View menu | Binding Flow Editor, View menu | Said already (24 a). The off choice's word is NEW: suggested "Show All Modes". The other modes are dimmed, not hidden, so no "Hide" word |

## E. Trial 9 PC branches (pf9/trial9 e4e99e4dc, t9world, world2, fchart, fpages, f57b)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 29 | Fade Highlights (View menu check item); Help: "To keep the lights on, clear View > Fade Highlights. Each control's lights then stay until its next event." / "Each control lights on its own, so two controls pressed together are both lit, and so are their rows in Setup. A new event on a control replaces that control's lights." | Flow Editor View menu and Help | Binding Flow Editor, lights (new row) | Said already: Follow Presses / Fade Highlights are named in spec 16 S59 and S107 and the user's 14:35 lights answers |
| 30 | Wheel and menu words: Keyboard Shortcuts rows "Zoom at the pointer" (Wheel), "Scroll up and down" (Ctrl+wheel), "Scroll across" (Shift+wheel), "Pan the chart" (Middle-drag, or Space + left-drag); Help: "Zoom with View > Zoom In and Zoom Out, from 10% to 400%. Zoom to Fit shows everything." and "The mouse wheel zooms at the pointer, as in the Device Mapping Editor. Shift+wheel scrolls across. Ctrl+wheel scrolls up and down. To pan, drag with the middle mouse button anywhere, or hold Space ..." | Keyboard Shortcuts window and Help | Binding Flow Editor, mouse and keyboard (new row) | Said already (1425 wheel answer: plain wheel zooms); the row words are NEW (draft) |
| 31 | Place <control> (Undo step "Undo Place Button 3") | Undo name when a free control box gets its binding | Binding Flow Editor, Undo names | NEW (draft). Note: glossary has a "Place" row only on spec/stage2-answers, for another idea; check before adding |
| 32 | Move Mode gate / Move inherited chip / Move 2 boxes / Tidy Everything | Undo step names (GATES-MOVE) | same | NEW (draft) |
| 33 | That point isn't on the chart. ; No box is named <name>. ; No control <control>. | Control API refusals (the first two already existed on the old base; "No control <control>." is new with the world merge) | Binding Flow Editor, control API refusals | The first two were in 13 S170; only the third is NEW |
| 34 | Undo brings it back where it was / Undo brings the free box back | Tip on a deleted item's Undo (the world and GATES-MOVE merges) | same | NEW (draft) |
| 35 | Only pans the view; the zoom is the flowEditor.zoom action. | Internal note, not user-facing | none | Internal |
| 36 | Close the box's settings to undo. / Close the box's settings to redo. / Stop the profile to edit. | The Undo bar's text and tool tip while Undo is held back for a reason (pf9/fpages e5f6541b5, item 64, spec 05 S36) | Undo bar (existing Undo row, 05 S36) | NEW as written in the test; these may already be in 05 S36's reasons list, check the spec's exact words before approval |
| 37 | The unknown-kind box's note: "This program has no '<kind>' action. It is kept as it is and saved with the profile, but does nothing." | Mark on a box of an unknown kind (pf9/fchart 3dc025d71, FIX-LIST 60) | Binding Flow Editor, boxes | Not new: unknown_note already exists in actions/src/action_feedback.rs (copied from Python). CLASH NOT IN WORDS BUT IN BEHAVIOUR: SPEC-PENDING 13:20 records "the unknown-kind box keeps its saved name with no extra mark (16 S5 as written)" as the taken answer, yet 3dc025d71 adds the error mark. One of them is wrong; needs your word before the build (see question below) |
| 38 | Change Mode box, missing mode (pf9/fpages, item 63): a line under the mode boxes names the missing mode | Change Mode settings | none | Not new: it reuses health::boxes::missing_modes_text (the cmw words, singular and plural already approved) |
| 39 | 57B (pf9/f57b): no new sentence | none | none | none |

## F. The box's findings today (Z:/projects/program-plugins/findings/)

| # | Sentence | Where it shows | Glossary row | Status |
|---|---|---|---|---|
| 40 | The keys, mouse buttons and vJoy buttons the running profile holds down now. (box-f8b, FIX-LIST 66, 6ea580ff2) | Summary of the control API call outputs.held and its MCP tool | Control API words | Already in spec 13 S77; not new, glossary has no control API rows, so no row needed |
| 41 | It is already the first binding. / It is already the last binding. (FIX-LIST 59, answered 18 a ~15:33 "approved as recommended"; the control box AND the connection rows stay in the menu, greyed, with this as the tip) | Flow Editor right-click menu, Move Earlier / Move Later at the ends | Binding Flow Editor, connection menu | Approved 15:33; the code (box f8b 59) is still coming, row needs writing |
| 42 | Loop fix text on the Health row and the API (FIX-LIST 61, answered 4 a): the Why panel's two sentences replace the one sentence in 13 S74 | Health list | existing Health rows | Approved; no new words |
| 43 | vJoy 9 is not Found. (FIX-LIST 65) | Health | rows 150-151 | Closed, unchanged |
| 44 | Box lines on the chart (contract 3.2, s2v, taken as recommended 15:50): "Inner 0.05 · Outer 0.95", "Split at 0.00", "Threshold 0.05", "S-curve · 40", "3 steps · 1.0 s", "1 step", "any of 2 tests" (operator first, no line for a Condition with no tests), "250 ms · press" | Second line of a box on the chart | Binding Flow Editor, boxes (rows 282-290) | Said already (08:55 editing answers + 15:50); the examples are the contract's, the real words are the box's |
| 45 | Box value labels with no word in their form (Stage 2): Change type, Conditions, Axes, Steps, Input, Name, Speeds, Device, Output, Operation, Curve type, Points, Target address, Voice | Box settings on the chart | same | Approved in the 07:12 words table plus 10:12 note (in the W round); no new yes |
| 46 | "This file uses the old layout. Update it to open it." (maxis, post-c5) | Main window refusal | rows 300 and 04 S25 | Not new; already the spec's sentence |

## Questions for the user

1. Row 37 (CHART, unknown-kind box): 13:20 recorded "no extra mark" but pf9/fchart now draws the error mark with the unknown-action note. a) keep the mark (it matches pf9/trial9's 2d460a1f1 "an unreadable box keeps its mark", and the note's words already exist); b) remove the mark, and re-word 16 S5. Recommended: a).
2. Rows 3, 5-10, 13-19, 23-24, 31-34: approve the drafts as written, so the glossary rows can be written at the next spec pass? Recommended: a) yes as written.
3. Row 10: the full "the central boxes were changed since" sentence is not written anywhere; ask the box for it before trial 9 is built.
4. Row 28: the off choice of Show Only a Mode, suggested "Show All Modes". a) as suggested (recommended); b) another word.
