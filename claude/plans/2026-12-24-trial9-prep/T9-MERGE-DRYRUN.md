# T9-MERGE-DRYRUN (DRYRUN, 2026-12-24, PC clock 15:59 to 16:03)

Read-only: `git merge-tree --write-tree` in E:/RustBuild/wt/pf-trial2, no refs changed, no program branch touched. Heads used: trial9 e4e99e4dc, int9 d492d7187, t9fix d11d747bb, t9world 0fb74c9a2, world2 bd0497978, ctl (s2/central-optin) 63bc19484, frames 3c7981285. Not yet in: INT9's last merges, WAPPLY's fixes to t9world, f8b 59/61, no-bands, grid, mode filter. Rerere is on, but nothing was recorded (merge-tree does not record), so every resolution below has to be done once by hand and rerere then replays it.

How the chain was made: steps 1 and 2 were clean, so they are exact. After a conflicted step a conflict-marked tree can't be chained, so each later step is computed on a "stand-in" commit (made with commit-tree) that took the newer side's text in every conflicted hunk (`-X theirs`). Conflict lists for steps 3 to 6 are therefore close but not exact: a real resolution can add or remove later conflicts. Each later piece was also merged alone onto the clean step-2 result (C2 = trial9 + int9 + t9fix); those lists are longer and are noted where they differ.

Two facts that shape the order:
- pf9/t9world already contains pf9/world (WORLD-CORE c6fbdef69 + 8c688a1c9). pf9/world2 and pf9/frames are cut from the world base (c32526110), before int9's 55 commits. world2 adds only ONE commit (bd0497978); frames adds two (bd0497978 + 3c7981285), so frames already contains world2 and merging both is clean (frames x world2: no conflict).
- ctl's base 0ad3b98ff is in trial9, so ctl is only 4 commits of its own (central opt-in).

## Step 1: + int9 onto trial9: clean
Only `flow_editor_window/chart.rs` auto-merged. Nothing to do.

## Step 2: + t9fix: clean
Only `tst_flow_lane_words.qml` auto-merged. Nothing to do.

## Step 3: + t9world (4 files, 4 hunks)
| File | Kind | Our side (trial9/int9) | t9world | Rule |
|---|---|---|---|---|
| ui/flow_editor_window/chart.rs (lay_out) | content | e4e99e4dc keeps `lay_out(model, known, view)` in production, "each box as tall as the window draws it" | b575d20e8 makes `lay_out(model, view)` test-only, plain BOX.h | Take t9world's. The only production caller is edits.rs (next row). `how_it_flows` and `hover` use flow_layout::lay_out directly. If anything at test level needs `known`, keep the `known` signature and keep it `#[cfg(test)]`. Lead to confirm after WAPPLY. |
| ui/flow_editor_window/edits.rs (gate move / new binding placement) | content | e4e99e4dc: a new binding of a free control box is placed with drawn heights, a band-relative place (`lane.top + free.y - band_top`) | every place is a world point: `m.move_boxes(free)`, and the tempo "after" box at `free.x + (1+GATES)*COLUMN` | Take t9world's. Our side's fix only existed to fix band-relative places, which the world plane removes. e4e99e4dc's whole commit (chart.rs, edits.rs, tests_loop.rs) becomes obsolete: drop it, but check `chart/tests_loop.rs` still compiles with the `lay_out` signature chosen above. |
| test/qml/.../tst_flow_canvas.qml | content | has a `laneTitle(mode, shown)` stand-in | removed it (b6fdda40e, duplicate stand-in method) | Take t9world's (our copy is the duplicate it removed). |
| test/qml/.../tst_flow_central_gates.qml | content | one-space indentation difference | same line | Either; take t9world's. |

Contradiction between approved sides: none. Kinds auto-merged: program-map/16, core flow.rs, saved.rs, FlowCanvas.qml, chart_marks/lane_words/canvas_view tests.

## Step 4: + world2 (3 files; the only new content is bd0497978)
| File | Kind | Our side (t9world+int9) | world2 | Rule |
|---|---|---|---|---|
| core/flow_layout.rs (mod list) | content | `pub mod central;` | `mod arrival;` | Keep both lines. Also the second hunk if it shows (our `tests_items` vs the arrival tests list): keep both. |
| core/flow_layout/arrange.rs `box_rect` | content | `box_rect(at, width, height)` (heights, trial 9) | `pub(super) fn box_rect(at, width)` so the new arrival.rs can call it | Keep our 3-argument signature, make it `pub(super)`, and change arrival.rs's calls to pass `BOX.h` (a gate and a free control box are BOX.h per our doc comment). Needs a small code edit by the lead (not text-only). |
| core/device_pack/tests/connections.rs | content | expects free box `button 3` at (700, 64) | expects `button 9` at (700, 44) ("20 up from where the file had it") | Not a text pick. Keep the fixture our side uses, run the test, set the expected y to what arrival now gives, and say in the commit that it was recomputed. Needs the lead. |

Also check after merge (no text conflict): arrival.rs uses `Laid` fields that the no-bands change deletes (see below). C2 + world2 alone conflicts in 8 files (adds program-map/16, flow_layout/tests.rs, hover.rs, chart.rs, edits.rs) because it has no world-core: that is why t9world must go in first. Behaviour contradiction: none, world2's answers 2a/3a are written on the world base that t9world contains.

## Step 5: + ctl, central box opt-in (8 files, 15 hunks). The heaviest step
| File | Kind | Our side | ctl | Rule |
|---|---|---|---|---|
| core/flow_layout.rs | content, 2 hunks | `mod arrival;`, `mod tests_items;` | `pub mod central; pub mod joined;`, `mod tests_joined;` | Keep all; `central` is already ours, add `joined` and the tests. |
| core/profile_model/undo_record.rs | content, 4 hunks | the undo record carries `lane_places`, `free_controls` (trial 9's GATES-MOVE) | carries `layout: <flow-layout>` (a `layout_side` helper; mode rename goes through `joined::rename_mode_in_layout`) | Keep both sets of fields: the empty test, capture, restore and the mode rename loop each need both. They are different data (per-binding/lane/free places vs the person's central boxes). Hand merge, no design question. Frames (step 6) adds `frames` here too. |
| core/profile_xml/read.rs | content, 2 hunks | `read` returns `(profile, fresh)` with `LoadWarning` imports | `Profile { flow_layout: root.child(FLOW_LAYOUT).cloned() }` and the `FLOW_LAYOUT` import | Keep both: add the `flow_layout` field into the struct built before `Ok((profile, fresh))`, and union the imports. |
| core/profile_xml/tests_v17.rs | content | a new test, `gate_and_inherited_chip_places_round_trip` | a new test next to it | Keep both tests. |
| ui/flow_editor_window/chart.rs (build) | content | each start's drawn gates are items too (D-16-MOVE-ANY, Claim gate only where drawn) | each binding gets `entry["joinable"]` from `central.joinable(...)` | Keep both blocks, in sequence. |
| qml/flow_actions.js | content | `distribute` has `enabled`/`reason` | adds `gate.joinCentral`, `central.split`, `central.move` after it | Keep the `enabled`/`reason` and add ctl's three actions. |
| qml/flow_cull.js | content, 2 hunks | gate record has `id, ids, origin, legX` | gate record has `joinable` | Keep all fields (`id, ids, origin, start, ..., legX, joinable`); merge the doc comment. |
| qml/flow_drag.js | content, 2 hunks | `o = g.origin || {0,0}`, comment "for a gate or a box drawn off its place" | `if (g.central) -> central.move`, requires `g.origin` | Keep `g.origin || {0,0}` and ctl's `g.central` branch. |

Behaviour contradiction to flag (needs the lead, not text): ctl defines "world point = drawn place less `world_origin`" as a fixed (LEFT, LANE_HEAD) with a comment saying "WORLD-CORE can swap this one turn at the merge" (`flow_layout/joined.rs`: `world_origin`, `drawn_of_world`, `world_of_drawn`). t9world defines "one world plane, origin the top left of the first band, every place a world point" (chart.rs doc). They describe the same plane, so the swap should be a one-function change, but it is a semantic edit that no text merge will do, and it needs a test that a saved central box lands at the same drawn spot before and after. Also: ctl's central box is stored in `<flow-layout>`, a second persistence home next to trial 9's per-binding `gate_places`, `lane_places` and `<free>`; both are approved, they do not overlap in data, but note it for the spec.
Pairwise t9world x ctl (no int9) has the same 8 files; ctl alone onto C2 has 7 (all but flow_drag.js).

## Step 6: + frames (9 files, 16 hunks; on the stand-in chain)
Frames is cut from the world base, not from t9world, so it knows nothing of int9's file splits. Alone onto C2 it conflicts in 16 files (it also needs t9world's pieces); onto the chain with t9world and world2 present it conflicts in these 9.
| File | Kind | Our side | frames | Rule |
|---|---|---|---|---|
| app/tests/data/action_ids.txt | content | `flowEditor.gate.joinCentral` (and ctl's others) | `flowEditor.frame.add/delete/move/rename/resize/select` | Keep all lines, sorted as the file is. |
| core/profile_model/mod.rs | content | `mod tests_flow_insert;` | `mod tests_frames;` | Keep both. (Also `mod frames;` lines if shown.) |
| core/profile_model/undo_record.rs | content, 3 hunks | `layout`, `made_modes`, `outside` | `frames: model.doc.frames.clone()`, `Frame` import (and drops an unused `Mode` import) | Keep every field; union imports; the empty test needs `frames` plus `layout` plus lanes/free. |
| ui/flow_editor_model.rs | content | the Save as Flow / Import / Export invokables (int9) | the six frame invokables | Keep both lists. |
| ui/flow_editor_window.rs | content, 3 hunks | `mod insert_flow; pub(crate) mod library_panel;` and our tests_* module lines (`tests_central`, `tests_central_optin`, ...) | `mod frames; mod library_panel;` and `mod tests_frames;` | Keep ours (`pub(crate)` on library_panel) and add `mod frames;`, `mod tests_frames;`. |
| qml/FlowCanvas.qml | content, 2 hunks | `import "flow_values.js" as Values`, `flow_world.js as Wld`; comment "By count: a change of frames is not a change of the bands" | `import "flow_frames.js" as Frames` and the `FlowFrames { ... }` layer | Keep both imports; keep the layer. Then the frames hook says: "the lead sets `origin` to the world point at this item's top left when the world chart lands (WMERGE)": this is open item FRAMES-MERGE and needs the lead (see below). |
| qml/flow_actions.js | content, 2 hunks | `import "flow_insert_actions.js" as InsertActions` and `.concat(InsertActions.actions(...))`; the library actions were already moved to `flow_library_actions.js` | frames still has the old inline "docked Action Library" block in this file and an `import "flow_frames.js"` | Keep ours (the split files). Do not bring back the inline library block (it would duplicate ids and breach the 1,500-line limit). Add only `import "flow_frames.js"` and the frame actions as frames declared them. |
| test/qml/test_qml_pieces.py | content | counts for ~9 flow tests | counts for frames' tests | Keep our counts, add `"gremlin_style/tst_flow_frames.qml": 5`; recount any test both touched by running the guard. |
| test/unit/test_flow_editor_ids.py | content, 2 hunks | `fadeHighlights` id; the checker follows `flow_*actions.js` (insert/library/make) | `frame.add frame.select ...` ids; old single-file reading | Keep ours and add the frame ids to its list, and let the checker also read `flow_frames.js`. |

Open behaviour question the merge creates (needs the lead): frames carry what is fully inside them on a move (core `flow/frames.rs`, ui `frames.rs`, 16 S336-S340). That "inside" test and the carried-drag code read places in the OLD chart's coordinates; after t9world they are world points, and after no-bands there are no bands. FRAMES-MERGE, FRAMES-API-READ and FRAMES-RUNNING-INSERT are already open on the frames fragment. No approved-vs-approved contradiction found.

## Contradictions between approved sides
None found as text. The two to watch are semantic: (1) ctl's fixed `world_origin` versus the world core's plane (step 5); (2) frames' coordinates versus the world chart (step 6). Both need the lead's one-function swap plus a test; neither needs a user question.

## Which later pieces touch the same files (from NOBANDS-CONTRACT.md and the box's plan; grid and mode filter from the contract's file list, so partly a forecast)
- No-bands (contract E:/RustBuild/tmp/check-stage1/NOBANDS-CONTRACT.md): rewrites core `flow_layout.rs` (deletes `Bands`, `LANE_*`, renames `LaneBox`->`ModeGroup`, `Laid::lanes`->`modes`), `arrange.rs` (`place(..., from: Start)`), `lanes.rs`, `order.rs`, `central.rs` (per mode), `arrival.rs` and `profile_model/arrival.rs` (world2's files), ui `chart.rs`, `edits.rs`, `hover.rs`, `setup.rs`, `central_json.rs`, and QML `FlowCanvas.qml`, `FlowLane.qml`, `FlowInheritedChip.qml`, `flow_cull.js`, `flow_drag.js`, `flow_actions.js`, `flow_world.js`, `FlowMenuBar.qml`, help pages, plus many tests (`tests.rs`, `tests_central.rs`, `tst_flow_canvas*.qml`, `tst_flow_central_gates.qml`, `tst_flow_lane_words.qml`). It overlaps every conflicted file in steps 3 to 5 (chart.rs, edits.rs, flow_layout.rs, arrange.rs, flow_cull.js, flow_drag.js, flow_actions.js) and the central.rs/joined.rs pair (ctl's `world_origin` becomes (0,0)-top-left of the blank canvas). Do it after step 5 is resolved, and rebase `frames` on it, not before: frames' own coordinates are the thing it changes.
- Grid, snap, guides (box/grid; contract sections 4): new `FlowGrid.qml`, `FlowGuides.qml`, `flow_snap.js`, plus `FlowCanvas.qml`, `FlowMenuBar.qml`, `flow_drag.js` (snap on drop), `flow_actions.js`, `test_flow_editor_ids.py`, `test_qml_pieces.py`, help pages. Same QML files as steps 5 and 6: expect the same id/count/import-list conflicts (action_ids.txt, test_flow_editor_ids.py, test_qml_pieces.py are the usual ones: sorted lists where every branch adds a line; rerere will replay them once solved).
- Mode filter (View > Show Only a Mode dims other modes, frames normal): `FlowMenuBar.qml`, `FlowCanvas.qml`, `FlowCanvasMenu.qml`, `FlowBox.qml`, `FlowLane.qml` (or its no-bands replacement), `flow_cull.js`, `chart.rs` (the shown/dim state), `flow_editor_model.rs`, action ids, and `FlowFrames.qml` (frames must stay normal, so it must be merged after frames).

## Proposed order and prep
1. int9, t9fix (clean). 2. t9world with the four resolutions above (drop e4e99e4dc's effect). 3. world2 (arrange.rs signature plus the recomputed test). 4. ctl with the world-origin swap. 5. frames (rebased onto the result, then adapt FlowFrames' `origin`). 6. no-bands, 7. grid, 8. mode filter.
Test-count and id lists (`test_qml_pieces.py`, `test_flow_editor_ids.py`, `action_ids.txt`, `program-map/16-binding-flow.md`) are conflicts in nearly every step: run the guard tests (test_program_map_covers_files, test_file_sizes, test_flow_editor_ids, test_qml_pieces) after each step, not only at the end. Check file sizes (test_file_sizes) after steps 4 and 5; flow_actions.js and flow_layout.rs grow in several steps.
