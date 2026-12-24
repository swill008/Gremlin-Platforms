# WORDS-T9b: new sentences added AFTER the user's question-30 approval of WORDS-T9.md

Prepared by WORDS2, 2026-12-24 (PC clock 17:31 to about 17:50). Read-only: nothing edited but this file. Nothing here is approved unless a row says so.
Cut-off: question 30 a ("approved as recommended", ~16:08 in the lead's labels; the lead's labels ran about 70 min ahead of the PC clock). Everything WORDS-T9.md already lists (rows 1-46, now in the glossary on box/gloss 39df22cb1) is NOT repeated, except where its text has since changed.
Sources read: WORDS-T9.md, the glossary on box/gloss, SPEC-PENDING.md (words-round lines), box findings box-grid.md, review/ctl-sentence.md and the answers file (questions 20-37); git diffs against pf9/t9 22d5692b0 of pf9/t9c 0f4785fa8 (frames + no-bands QML), pf9/t9d 14746c4c6, pf9/t9g 56e06d657 (grid), box-ctlgm 2a33f8177, box-ctl b50d7af6d, box-e2e, box-panelflake; pf9/helpt9 c82fae349; the uncommitted work in worktree pf9-modeqml (read only, so wording there may still change).
"Glossary row" names the box/gloss section the sentence would sit under: Frames = "Labelled frames", Grid = "Grid and guides", Central = "Gates and central boxes", Mode = "Show Only a Mode", BFE = the Binding Flow Editor block.

## A. Labelled frames (pf9/frames 918c1ba89, merged in pf9/t9c)

| # | Sentence | Where it shows | Glossary row | Status / clash |
|---|---|---|---|---|
| 1 | Help topic "Frames" with its opening paragraph: "A frame is a labelled rectangle you draw round part of the chart, to keep its boxes together and give them a name, for example "Throttle". A frame is drawn behind the boxes and belongs to no mode, so you see it in every view." | Help, Binding Flow Editor chapter (qml/help/binding_flow_editor.js:295) | Frames, "Help for frames" | NEW. WORDS-T9 row 19 listed only the bullet lines, not the title or this paragraph. Clash: the glossary says write "labelled frame" on first use so it is not read as the red debug frame; the title "Frames" and the paragraph's "A frame is a labelled rectangle" define it but never use the full term |
| 2 | "Each change to a frame is one Undo step. Moving, resizing, renaming and deleting a frame also work while the profile is running, and so does drawing a frame with Insert › Frame; the rest of the Insert menu is grayed then." | same Help topic | Frames | Replaces row 19's line "Each change to a frame is one Undo step. It also works while the profile is running." Behaviour approved: question 31 a (~16:33). The words are NEW |
| 3 | "Tidy Everything and Tidy Selection never move a frame." | same Help topic | Frames | NEW; no question covers it by name (27 a says Tidy Everything tidies everything shown, 28 a is about a frame drag) |
| 4 | "Frames are layout too: you can draw, move, resize, rename and delete a frame." | Help, the running-profile topic's "good to know" list (line 330) | Frames | NEW. Behaviour: question 31 a and 16 S60/S92 |
| 5 | "Select a box, a connection or a frame to delete." | Delete's greyed reason (menu tip, control API refusal) in flow_actions.js:130; replaces "Select a box or a connection to delete." | BFE, menu reasons | NEW. The lead's small decision at 16:10, not shown to the user as a question. Consistent with the existing wording |
| 6 | Log only, not user-facing: "the frame <key> was changed since" (undo_record.rs:1103) | Program log after "Change not played: " | none | Internal; the person sees the existing "That change couldn't be put back." |

## B. Grid, snap and guides (box/grid a4a400880, merged as pf9/t9g 56e06d657)

WORDS-T9 rows 21-25 cover the View menu rows, the Undo names Add/Move/Delete Guide, the two refusals ("No guide axis z: give x or y." and "No x guide 3.") and the Help line "Hold Ctrl while dragging to skip snapping." The code words match them: refusals are "No guide axis {w}: give x or y." and "No {axis} guide {n}."; the View rows, the sizes and the keys are as in row 21.

| # | Sentence | Where it shows | Glossary row | Status / clash |
|---|---|---|---|---|
| 7 | Undo step "Clear Guides" (View > Clear Guides is one Undo step) | Undo/Redo step name | Grid, Undo names | NEW as an Undo name; the menu row is covered by question 22 a. Row 22 listed only Add, Move and Delete |
| 8 | Control API action-list texts: "Show Guides", "Clear Guides", "Show Grid", "Grid Size", "Snap to Grid", "Snap to Entities", "Snap to Grid's grid" (for flowEditor.grid.snap, the call the window sends when the snap settings change), "Add a Ruler Guide", "Move a Ruler Guide", "Delete a Ruler Guide" | Action list of the control API (flow_actions.js:261-279, 356-366) | Grid, new row "The control API's grid and guide actions" | NEW (not in WORDS-T9). Clashes: "Snap to Grid's grid" reads badly and is the only text that is not a command; "Grid Size" is "Size" in the menu; "Ruler Guide" appears nowhere else (menu and Undo say "Guide"). Suggestion: "Tell the Grid Settings" for the call, and "Add a Guide / Move a Guide / Delete a Guide" for the three |
| 9 | Control API argument help: "x for a vertical guide (from the left ruler), y for a horizontal one (from the top ruler)." / "Which guide of that axis, from 0, as the chart's guides list them." / "Where: a world x for x, a world y for y (chart units)." / "Its new place (chart units)." / "The grid's size, chart units." / "Snap to Grid is on." | flowEditor.guide.* and grid.* argument help | Grid | NEW. "chart units" is the word the spec uses; the glossary has no row for it |
| 10 | "There are no guides." | Reason when Clear Guides is greyed; control API refusal | Grid | Said already by the copy rule (questions 20-22 a): it is the Device Mapping Editor's own reason, copied |
| 11 | Help topic "Use the grid, snapping and guides" in full: "Use the grid and guides to line boxes up, as in the Device Mapping Editor." / headings "Grid and snapping" and a guides heading / "View › Grid has Show Grid (Ctrl+') and the grid's Size." / "View › Snap to Grid (Ctrl+Shift+') turns snapping to the grid on or off." / "View › Snap to Entities (Ctrl+Shift+;) snaps to the edges and middles of other boxes, with guide lines." / "Drag down out of the top ruler for a horizontal guide, or right out of the left ruler for a vertical one." / "Drag a guide to move it. Drop it on its ruler to delete it." / "Boxes you move snap their edges or middles to a guide before anything else." / "View › Show Guides (Ctrl+;) hides and shows them. View › Clear Guides removes them all." / "With Snap to Grid on, a box you drop and a new binding land on the grid." / "The guides are saved with the profile, as box places are. Each change is one Undo step, and History doesn't list them." / "The grid settings and Show Guides are the same for every profile, and the editor keeps them as you left them." | Help (qml/help/binding_flow_editor.js:300-317) | Grid | Behaviour approved (questions 20-22 a, the 16 a "lets add them all"). The words are NEW except the skip-snapping line (row 25). The box says they copy the Mapping Editor's Help |
| 12 | Keyboard Shortcuts row: group Mouse, "Skip snapping", keys "Ctrl while dragging" | Keyboard Shortcuts window (FlowShortcuts.qml:46) | Grid | Said already by the copy rule (the box: "the map editor's"); exact row is the box's |
| 13 | Second keys Ctrl+" for Snap to Grid and Ctrl+: for Snap to Entities | Key bindings only | none | No sentence; listed because the Help (row 11) names only Ctrl+Shift+' and Ctrl+Shift+; |
| 14 | Log only: "the ruler guides were moved since" (undo_record.rs:1081) | Program log | none | Internal |

## C. Central box (box/ctl-gatemove 2a33f8177, box/ctl b50d7af6d)

| # | Sentence | Where it shows | Glossary row | Status / clash |
|---|---|---|---|---|
| 15 | That gate is part of a central box. | Refusal of flowEditor.box.move on a path gate that is joined into a central box (control API and status bar); edits.rs:982 | Central, "The refusals of the central box calls" | NEW (SPEC-PENDING "words round (trial 9 late)"). Fits the other refusals ("No central box is named <id>." etc.). Possible clash with question 37 a (a central box is selectable and movable like any box): the refusal is about the gate, which is no longer an item, so no clash; the central box itself moves with Move a Central Box |
| 16 | WORDS-T9 row 10 and its question 3 are settled: "the central boxes were changed since" is log-only (undo_record.rs:937, review/ctl-sentence.md; the box said so at 16:05). No user-facing words; drop row 10 from the list | Program log after "Change not played: " | Central | Closes WORDS-T9 question 3 |
| 17 | The Pause/Resume redraw fix (d530e523d, b50d7af6d) adds no sentence | none | none | none |

## D. No bands: tags and Help (pf9/nbqml b135cea7a in pf9/t9c; Help on pf9/helpt9 c82fae349)

| # | Sentence | Where it shows | Glossary row | Status / clash |
|---|---|---|---|---|
| 18 | The mode tag is just the mode's name, for example "Combat" (or "Default"), on every control box and on the inherited chip when the profile has 2 or more modes; nothing with one mode | Pill above a control box and the chip (FlowModeTag.qml, words from the chart JSON's `tag`, made in Rust; NOBANDS-CONTRACT section 3) | BFE, boxes | CLASH with the glossary row now on box/gloss, which says "the shape follows the lane title today, "Mode Combat" or "Mode Combat · inherits from Default"". The approved picture (mock-1-no-bands-grid-tag.png) shows only "Default", and the contract and the new Help say the mode's name. Fix the glossary row to the mode's name; ask the user only if the longer form is wanted |
| 19 | The control box's second line is unchanged: "your control", or "<mode>'s own" when the mode inherits (moved from FlowLane.qml to FlowItems.qml, same words) | On the box | BFE, boxes | Not new; listed because the file moved |
| 20 | Control API argument help: "a mode's inherited chip as "inherited/<mode>"" (was "a lane's inherited chip"); "The central box's id, as chart_json's central gives it." (was "lane central") | flowEditor box and central argument help | BFE | Reword only: "lane" goes because bands are gone |
| 21 | Help, topic "Modes, gates and claims on the chart" (id still binding-flow-editor-lanes), rewritten: "The chart is one blank map. Each binding starts as a row of boxes, and the rows go down from the top left in Manage Modes' order. You can move any box anywhere." / "When the profile has more than one mode, each control box shows a small tag with its mode's name, for example "Combat". With one mode there is no tag." / "A child mode's own bindings are drawn as boxes. The bindings it inherits are one dashed chip, with the mode's tag, that names the controls. You can move the chip like a box." / "Two modes may reach the same box. It is drawn once, with the first such mode in Manage Modes' order, and carries the "shared" mark." / "A box you drop on an empty part of the map belongs to the mode shown in the status bar. It has no binding until you connect it." | Help | BFE | Behaviour approved (no-bands answers, ~15:50, and questions 1-17). Words NEW (draft). Check: the "shared" mark word is not in the glossary |
| 22 | Help, topic "Move and tidy", rewritten: "A box you haven't moved is laid out in rows from the top left. A new binding goes on the next free row below the lowest box." / "Choose Arrange › Tidy Everything to lay out every box in rows from the top left. One mode follows the next, with an empty row between them." / "Choose Tidy Selection to line up only the selected boxes in rows, from where they are now." / "Items from another profile, such as a Device Pack or a Device Library configuration, keep their shape. They land together on the first free rows below everything." / "Restore and importing a whole profile keep every box where it was saved." / "The Swap's automatic backup puts everything back where it was, boxes included." | Help | BFE | Behaviour approved: no-bands answers, 2 a / 3 a (15:35), question 36 a (~17:07, the Swap's backup). Words NEW (draft) |
| 23 | "...brings its path into view in every mode that has one" (was "every lane") and "not the mode the binding lives in" (was "the lane the binding is drawn in") | Help, Follow Presses and the Condition's current-mode note | BFE | Reword only |

## E. Show Only a Mode (pf9/helpt9 c82fae349 Help; QML in pf9-modeqml, uncommitted; Rust side not yet written)

Approved: questions 24 a, 25 a, 26 a, 27 a, 28 a (~16:08) and 32 a (~16:31): the submenu's first row is "All Modes". WORDS-T9 row 28 and its question 4 still say "Show All Modes": that is stale, superseded by question 32 a (the glossary row on box/gloss already says "All Modes").

| # | Sentence | Where it shows | Glossary row | Status / clash |
|---|---|---|---|---|
| 24 | Show Only a Mode (View submenu title; action text "Show Only a Mode"); All Modes (first row, check item; action text "All Modes"); then the profile's mode names | View menu; control API action list | Mode | Said already (24 a, 32 a) |
| 25 | The profile has one mode. | Reason the submenu and both actions are greyed while the profile has one mode; hover tip over the greyed View row | Mode | NEW (MODEFILTER-CONTRACT, modeqml QML). Not covered by 24 a-28 a by name |
| 26 | "The mode's name, as in Manage Modes." | Argument help of flowEditor.show.mode | Mode | NEW |
| 27 | Status bar clause. Two versions exist: the contract (MODEFILTER-CONTRACT line 36) says " · mode Combat only" after the shown text; the Help on pf9/helpt9 says the status bar reads "Showing: mode Combat (other modes dimmed)" | Status bar | Mode | CLASH between contract and Help. Neither is user-approved as words; 16 S66 keeps "Mode Default" apart. Needs one choice before the build (the Rust status.rs writer owns it) |
| 28 | Help topic "Show only one mode": "Use View › Show Only a Mode to look at one mode's bindings without the others in the way. The other modes stay on the chart, faint, so you keep your bearings." and its bullets (the first row All Modes shows every mode at full strength; Show Everything leaves the mode choice alone; boxes, gates and chips of other modes turn faint and can't be clicked, selected, dragged or connected, clicks go to the empty map, frames stay; it changes how the chart looks, not what it holds, no Undo step, no profile change; a box the picked mode also reaches stays at full strength; Tidy Everything still tidies the faint boxes and a frame drag carries only full-strength boxes; works while the profile is running; the choice is kept for the whole program like Follow Presses and Fade Highlights, a profile without that mode shows all modes, cleared if the mode is deleted; Show Only the Picked Control is a separate choice) | Help (binding-flow-editor-show-mode) | Mode | NEW (draft); behaviour approved 25 a-28 a. Clash: Help says "faint", the glossary row and the questions say "dimmed" (the glossary's only "faint" is the Background mode banner's "faint foreground"). Pick one word |
| 29 | View menu overview row now lists "Show Only a Mode"; sentence "Show Only a Mode opens a list of the modes. See Show only one mode." | Help, menu reference | Mode | NEW (draft) |

## F. Other approved sentences that came after question 30 (words live elsewhere)

| # | Sentence | Where | Status |
|---|---|---|---|
| 30 | The save and exit sentences for unfinished boxes (13 S20, S61: profile.save refuses and names them; without_unfinished saves without; program.exit {save:true} asks first) | Control API answers, spec 13 | Approved: question 33 a (~16:36). Words are in the box's section 8 (box-c8 5162af390, API-SAVE-4); not copied here |
| 31 | The editor's chart read: window.read answers a top-level flowEditor key | Control API | Approved: question 35 a (~17:03). No user-facing sentence yet (box/flowread) |
| 32 | A central box is selectable; Delete splits it back into gates | Behaviour | Approved: question 37 a. No new sentence; Delete's reason (row 5) covers a frame, no word for a central box yet |

## G. Test-only and no-sentence branches

box-e2e 536fa0735 (behaviour tests) and box-panelflake 00e4a253b (a test teardown) add no user-facing or API sentence. box-gloss 39df22cb1 only writes the glossary rows for WORDS-T9. pf9/t9d adds none.

## What needs a word from the user or a lead call

1. Row 18: fix the glossary's Mode tag row to the mode's name (picture and contract), or say the longer form is wanted.
2. Row 27: which status bar words for Show Only a Mode.
3. Row 28: "faint" or "dimmed" in Help.
4. Row 8: the odd action text "Snap to Grid's grid" and "Ruler Guide" (suggested replacements above).
5. Rows 1-4, 11, 21, 22, 28: Help drafts. Question 30 a approved the WORDS-T9 sentences, not these, so they need one "approved as written" before they go to the glossary.
