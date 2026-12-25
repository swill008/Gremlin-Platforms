# Trial 9 gripe pass: one build plan (2026-12-24 ~22:05)

The user: "so yes we will build all of these in this pass." and "so lets get the studies togeher".
Studies: claude/audits/2026-12-24-trial9-gripes/TRIAGE-UI.md, TRIAGE-TESTS.md; gripe list 2026-12-24-trial9-gripes.md.

## What each fix is
- G1, drag onto the map (and the user ~22:00: "the right click insert didnt work to drop an action onto the map"). Four proven or likely causes, all fixed:
  1. Qt's ignore list (proven from Qt 6.11's source): a drop area that refuses the drag's first point refuses that drag everywhere. Fix: accept the entry for our payload and judge each point (FlowCanvas.qml 976-998).
  2. The drag starts only from the row's dots (proven: the later tries did not start on them). Fix (spec 16 line 773, question 67): the whole row drags.
  3. Proven (TRIAGE-TESTS #14): a placed box with no connection is made but NOT DRAWN while the editor shows one control. That explains "nothing appears" for both the drag and the right-click Insert. Fix: a placed box is drawn where it was put ("the item to just sit on the map").
  4. An insert asked Before you insert, which nothing showed. G3 removes it.
- G2 zoom and pan: proven clamps (flow_world.js span/clampPlace; flow_zoom.js around's Math.max(0); FlowCanvas _zoomTo/_scrollTo; the Flickable's own fixup). Fix: the Mapping Editor's model (VkbRigFace.qml zoomAt/clampPan). Spec change 16 S101, S104, S338 and 07 S159 (question 65).
- G3: insert at once with the Before you insert box's own defaults, without showing it; the box and its open state are deleted. Spec 16 S194-S196.
- G4: 1 program fault (a gate joined into a central box can't be moved: flow_editor_window.rs:936 box_named, the same "drawn" set as G1.3); 15 test faults; 1 kept (frame drag, to-do 270); 1 expected (J3 gate); 1 environment (the picture compare stopped because the user's real data changed while it ran: re-run while the program is idle).
- G5: the Action Library window as picture G5-proposed-C2.png (approved, 63 and 64 c).
- G6: text that spills out of boxes (control box 3rd line; Tempo's "short" label on its line), question 66.

## Split
| Agent | Files | Job | Why parallel / why one |
|---|---|---|---|
| CANVAS (Opus) | FlowCanvas.qml, flow_world.js, flow_zoom.js, the 6 readers of the view's scroll (FlowGuides, FlowCanvasTips, FlowFrames, the window, flow_view_memory.js), qml tests | G1.1 + G2 | one agent: both in FlowCanvas.qml |
| DRAWN (Sonnet) | flow_editor_window.rs (drawn set, box_named) + its tests | G1.3 + G4 program fault | one agent: the same set |
| INSERT (Opus) | insert_flow.rs, flow_editor_model.rs, flow_insert_actions.js, flow_insert_open.js, FlowInsertBefore.qml, LibraryBefore.qml, + tests | G3 | own files; contract: insertOpen is deleted, CANVAS drops its one use |
| LIBRARY (Sonnet) | WindowActionLibrary.qml and its parts, LibraryItemRow/LibraryRowDrag | G5 + G1.2 | own files |
| BOXTEXT (Sonnet) | the box and point-label QML | G6 | own files; waits for 66 |
| TESTS (Sonnet) | the 15 test files | G4 tests | test-only |
| SPEC (Sonnet) | program-map 16, 07, Help | all spec/map/Help lines | after the writers |
| CHECK (Opus) | read-only | one check of all branches | after |
Left out: CANVAS is not split (one file); the box (VM) builds the suites in parallel with the PC as usual.

## Effort (timings.md)
- Writers: Opus design writer 20-30 min (CANVAS, INSERT: the long pole); Sonnet fixes 1-5 min; TESTS ~5-10 min (no exact row).
- Check + apply: ~10-20 min. Merge + compile + Sonnet check: ~20 min.
- Release build after big merges 8-15 min; full suites (PC + VM in parallel) 12-15 min; behaviour 2-2.5 min; installer + backup + install ~5-8 min.
- End to end: about 1.5 to 2 hours.
