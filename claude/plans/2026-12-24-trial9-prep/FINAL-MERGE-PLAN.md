# FINAL-MERGE-PLAN (FMPLAN, 2026-12-24, 17:56 to 18:03 PC clock). Read-only; throwaway commit objects only, no refs.

Base: pf9/t9c head is now 4107ded5a (not 0f4785fa8; 4107ded5a is the "frames read the world chart through build_with" fix). Branch tips used: t9g de823f331, t9d 33b3942ae, nbcore 7954723e5, helpt9 c82fae349, gloss 3f474c808, e2e 536fa0735, e2e2 17e193f62, scanfix e038ba643, t9map af80fe2a4, t9wn ac9ef6ce0. Raw merge-tree output per step: E:/RustBuild/tmp/check-stage1/fm-chain/<step>.txt.

Corrections to MAP-CHECK-T9: (1) pf9/t9d is NOT inside t9c (33 commits ahead of t9c; they share only t9). (2) pf9/modeqml equals pf9/nbqml (b135cea7a) and is already inside t9c: nothing to merge. (3) helpt9 is one commit above t9c and changes only Help files plus pf9-helpt9.md, not page 16 or any frames copy; the S336-S340 frames copy in MAP-CHECK no longer applies to c82fae349.

Caveat on the simulation: each step is merged onto the previous step's tree. Steps with conflicts leave markers in that tree, so later steps that touch the same files show nested markers. Counts below are the real conflicts of each step with the earlier marker noise removed by hand.

## Chain result

| # | Merge | Conflicts | Verdict |
|---|---|---|---|
| 1 | t9g onto t9c | 10 files | all small except FlowCanvas.qml |
| 2 | t9d | none | clean (but see sections 2 and 3) |
| 3 | nbcore | 7 files (real) | hardest: Rust chart/layout owner plus a duplicate of the grid's new-item-grid code |
| 4 | modeqml | n/a | already in t9c |
| 5 | helpt9| 1 file (4 hunks) | Help only |
| 6 | gloss | none | glossary only |
| 7 | e2e | none | tests only |
| 8 | e2e2 | none | tests only |
| 9 | scanfix | none | one unit test |
| 10 | t9map | none | map fix only |
| 11 | t9wn | none | DRAFT-next.md only |

## Step 1: t9g onto t9c (10 conflicted files)

Pattern: t9c added `frames`, t9g added `guides`; both are additive and BOTH must stay. t9c's no-bands QML replaced the lanes, which t9g still draws with FlowLane.

| File | Owner | Resolution |
|---|---|---|
| claude/program-map/16-binding-flow.md (2 hunks, near line 396 and the file end) | both | Hunk 1: take t9c's S59 text plus "S142" added to its Touches line (t9g's reword), then S339, S340, then S60. Hunk 2 (file end): keep BOTH decision blocks, "D-16-FRAMES" (t9c) and "D-16-NO-BANDS, the grid, snap and guides part" (t9g). Numbers: S339, S340 (grid), S341-S345 (frames) do not clash. |
| native/crates/app/src/tester_wiring/tests.rs | both | keep both struct fields: `frames: Vec::new(),` and `guides: Default::default(),`. |
| core/src/profile_model/mod.rs | both | keep both `mod tests_frames;` and `mod tests_guides;`. |
| core/src/profile_model/undo_record.rs (about 7 hunks) | both | keep both: a `frames` Vec<Changed<String, Frame>> and a `guides` Option<(Guides, Guides)> in the record; before-snapshot holds both `frames` and `guides`; both are computed; the "is empty" test needs `&& self.frames.is_empty() && self.guides.is_none()`. Check the whole file after merging: the last hunk is cut off in the simulation. |
| core/src/profile_xml/mod.rs | both | keep both fields (`frames`, `guides`) and both defaults. |
| core/src/profile_xml/read.rs | both | keep `frames,` and the `guides:` line. |
| ui/src/flow_editor_window.rs | both | keep `mod frames;` and `mod grid;`, and `mod tests_frames;` and `mod tests_grid;`. |
| ui/src/flow_editor_window/chart.rs | both | keep both JSON keys: `"frames": super::frames::chart_frames(...)` and `"guides": doc.guides`. |
| qml/flow_actions.js | both | keep both imports (`flow_frames.js as FlowFrames` and `flow_snap.js as Snap`). |
| qml/FlowCanvas.qml (2 hunks) | t9c for structure | Hunk 1: take t9c's comment ("in the mode the status bar shows") but t9g's signature `controlDropAt(row, vx, vy, snapOff)`. Hunk 2: t9c's FlowFrames block and FlowItems stay; t9g's FlowLane Repeater is DELETED (FlowLane.qml is gone in t9c); keep t9g's `FlowGrid { canvas: _canvas }` as the first child of the world, below FlowFrames. Check that no other t9g QML (FlowGuides.qml, rulers, snap calls) still names `FlowLane` or `chart.lanes`: grep after the merge. |

Non-conflicting but to be checked after the merge: test/qml/test_qml_pieces.py auto-merged (t9c adds tst_flow_frames 10 and canvas 61; t9g adds tst_flow_grid 12, tst_flow_snap 8). Keep the higher real count per file; both branches' own numbers differ on `tst_flow_canvas.qml` (t9c 61, t9g 58): keep 61. t9g also regenerated claude/control-api-reference.md and claude/control-api-help.json: no conflict, regenerate at the end anyway.

## Step 2: t9d (33 commits: Stage 2 central opt-in, gate move, libflake, panelflake, s2beh) onto the result

No textual conflicts. It changes test_qml_pieces.py (adds `tst_action_arg_types.qml: 4`) and page 13 (merged clean). It also holds the s2beh regeneration of the control API reference "from the program of this branch": that generated file is stale after nbcore and t9g; regenerate at the end (section Generated files). Its flow_editor_window/tests_central_optin.rs edit is what conflicts with nbcore in step 3.

## Step 3: nbcore (7954723e5 stand-in) onto the result

Real conflicts (the earlier t9g markers inflate the raw list):

| File | Owner | Why |
|---|---|---|
| core/src/profile_model/guides.rs (add/add) | MERGE BY HAND, both | t9g has the ruler guides plus the `new_item_grid` getter/setter; nbcore has `new_item_grid` plus the drawn-heights getter/setter ("the ruler guides come with the grid's branch", its own header says so). Result: one file with guides, `new_item_grid` once, and the drawn-heights methods; one header comment. |
| core/src/profile_model/mod.rs | both | keep `mod tests_frames; mod tests_guides;` (t9c, t9g) and nbcore's `drawn_heights: HashMap<String, i32>` field; the field `new_item_grid` exists in both: keep one. Comment line: use the combined one ("ruler guides, and the grid new items land on"). |
| core/src/profile_model/load.rs | both | keep nbcore's `drawn_heights: HashMap::new()` in the struct literal beside `new_item_grid`, `guides`. |
| ui/src/flow_editor_window/chart.rs | nbcore | the no-bands chart builder: `modes`, `bindings` with `mode` and `tag`, no `lanes`. Take nbcore's doc comment as the base and add the `frames` key (t9c) and the `guides` key (t9g) to it, with a line each in the doc comment. The final code must still call the frames through `build_with` as t9c's fix (4107ded5a) does. |
| ui/src/flow_editor_window/tests_central_optin.rs | nbcore | t9d edited the lanes-based test (`ed.view = View::Control`, `lane(...)`); nbcore rewrote it with `show_control` and `one["central"]` empty-array check against the new no-lane chart. Take nbcore's version; confirm t9d's intent (central gate is opt-in) is still asserted. |
| claude/program-map/13-control-api.md | nbcore text for S171, plus S125 and S174 changes | S171 reworded by t9g AND nbcore: merge both rewordings (t9g added the flowEditor/guide actions; nbcore the no-bands move semantics). S169 stays t9g's. |
| claude/program-map/16-binding-flow.md | keep all | nbcore rewrites section 8 for no bands (from SPEC-DRAFTS-T9 Part 1) and changes the "Details" row of the world-canvas decision (WORLD-CORE: the origin is no longer the first band's top left). Keep t9c's and t9g's blocks; the nbcore block D-16-NO-BANDS is still missing (the map writer's job). |

Unmarked but important (no textual conflict, so only a compile or test will show them):
- Duplicate grid code: nbcore added `flow_layout::snap_up` (used by `arrival_shift`, imports landing on the grid); t9g added `flow::grid::on_grid` for the same job (and says so in its doc comment). Two helpers, one idea: decision 1 below.
- `native/crates/core/src/flow_layout.rs` and about 20 `flow_layout/*`, `library_copy/*` and `binding_pages/control_layout/hover.rs` files: nbcore owns these (no bands: `lanes_of` stays but chart no longer emits `lanes`). They merged without a textual conflict with t9g's `flow_layout/lanes.rs` hits. Compile on the result: t9g's grid code and t9c's frames code call chart or layout functions whose signatures nbcore changed.
- qml/FlowItems.qml (t9c) is written against nbcore's chart contract (`modes`, `bindings[].tag`, `inherited.tag`); nbcore's fix round may change the contract: re-read the chart doc comment after the fix round.
- nbcore touches qml/flow_actions.js (one line) and `app/src/shell/data_calls/tests_connections.rs`: merged cleanly.

## Step 5: helpt9 (Help only)

Files changed that are NOT Help: `claude/program-map/fragments/pf9-helpt9.md` (a map fragment, keep) and `test/unit/test_help_binding_flow.py` (the Help test, keep). Help files: qml/help/binding_flow_editor.js and qml/help/flow_action_kinds.js. The old frames copy is NOT in c82fae349 any more.

Conflict: qml/help/binding_flow_editor.js, 4 hunks, all t9c's frames lines against helpt9's no-bands/mode-filter text:
1. View menu line: take helpt9's (it adds "Show Only a Mode"), then add t9c's frames wording (Insert > Frame) to it.
2. t9c's "Fade Highlights" checkbox sentence vs helpt9's "Show Only a Mode opens a list of the modes" line: keep both, in that order.
3. helpt9 adds "Two modes may reach the same box..." and "A box you drop on an empty part of the map belongs to the mode shown in the status bar" lines: keep helpt9's; t9c has nothing there.
4. The "With the editor open, press a control" paragraph: helpt9's text (every mode that has the path) owns it; keep t9c's "green edge" detail only if helpt9's sentence lacks it (read both).
Then run `test_help_binding_flow.py` and `test_help_pages`-style guards.

## Steps 6 to 11 (no conflicts)

gloss (claude/glossary.md, three rows), e2e + e2e2 (test/behaviour only, 12 plus 7 commits), scanfix (test/unit/test_control_api_reference.py), t9map (removes the stray blank line in pf9-api2.md; adds pf9-e2e.md), t9wn (release-notes/DRAFT-next.md). All clean. e2e is marked "NOT YET BUILT": its four test files (test_flow_frames, test_flow_grid, test_flow_mode_filter, test_flow_no_bands) must be named in page 16 section 11 (t9map's pf9-e2e.md does this).

## Generated files and floors

- claude/control-api-reference.md and claude/control-api-help.json: changed by t9g and t9d (s2beh). Nothing conflicts. Regenerate once at the end with the scanner (scanfix reads a module's CALL constant, so merge scanfix BEFORE regenerating), then run test_control_api_reference.py. Do not hand-merge them.
- test/qml/test_qml_pieces.py: merges without markers, but check the final file by eye: tst_flow_canvas.qml 61 (t9c; helpt9's old 39 and t9g/t9d's 58 are lower), tst_flow_canvas_view.qml 13, tst_flow_frames.qml 10, tst_flow_grid.qml 12, tst_flow_snap.qml 8, tst_flow_lane_words.qml (t9c's 14 only if the file still exists after the lanes went; it may have been renamed or removed), plus tst_action_arg_types.qml 4. Keep the higher real count, and lower a floor only for a test file that was deleted on purpose.
- Page 16 and README counts: after all merges rerun `tools/apply_map_fragments.py --check` and apply, then `tools/count_s_q.py --update-readme` (MAP-CHECK section 3 steps 4 and 5; its expected counts, S 2328, assumed t9c plus t9g only: nbcore adds S numbers too, recount).
- S-number clashes: none between t9c (S341-S345) and t9g (S339, S340). nbcore's spec edits are rewordings of existing statements (13 S125, S171, S174; 08 S148; 10 S87; 16 S97): the only overlap is 13 S171 with t9g.

## Decisions the lead must make

1. Grid helper: keep `flow::grid::on_grid` (t9g) or `flow_layout::snap_up` (nbcore), and have the other call it. Recommendation: nbcore's `snap_up` stays in flow_layout (its callers are layout code) and delegates to `on_grid`, or the reverse; pick the one core crate module that owns it (one owner per job). Needs a short agent job after the merge.
2. Who merges guides.rs by hand (it is a merge of two different files with the same name): the final-merge writer, or ask the nbcore fix-round writer to rebase onto the t9g result first so the conflict is theirs. Recommendation: ask nbcore's writer to merge t9g and t9d into their branch (the same way they merged t9 before), since they know chart.rs and layout.
3. Whether to merge nbcore before its fix round commits land (this plan uses 7954723e5) or wait. Merging now means a second merge later; waiting keeps one conflict resolution.
4. Whether to let t9g/t9d's Rust compile on top of nbcore's chart changes before or after the QML merges (the FlowCanvas.qml and chart contract are linked): recommendation, merge Rust first, run clippy and fmt, then the QML and Help steps.
5. The D-16-NO-BANDS decision block on page 16 is still unwritten while the nbqml entries and the grid block cite it: who writes it and in which commit (MAP-CHECK item 2).
6. Stale `FlowLane.qml` mentions in page 16 and nine fragments (MAP-CHECK section 2): one note in the nbqml entry or a note on each line.
7. helpt9's Help text vs t9c's frames help: confirm the merged View-menu line and the "Insert > Frame" wording come from one of them, not both.
8. Order of regeneration: the control API reference only after scanfix is in (this plan puts scanfix before t9map and t9wn, as asked; regeneration comes last).
