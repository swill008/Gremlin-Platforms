# MAP-CHECK-T9: the program map for trial 9 (MAPCHECK, 2026-12-24, 17:31 to about 17:50 PC clock)

Read-only. Base: pf9/t9 22d5692b0 (worktree E:/RustBuild/wt/pf9-t9). Branch tips read from E:/RustBuild/wt/pf-trial2. Nothing was written to a program branch.

## 1. Guard results now, on pf9/t9

| Check | Result |
|---|---|
| `tools/apply_map_fragments.py --check` | REFUSED: "pf9-api2.md block 4: needs a page line, a section line and an entry". Nothing would be written. |
| `test_program_map_covers_files.py` | 3 passed |
| `test_spec_test_tags.py` | 4 passed run alone (twice). In a combined run with the other two it showed 1 failed (`test_every_test_tag_names_a_test_that_exists`) together with a stall report from the hang tool at 27 s; it did not repeat alone, so treat it as a load stall, but re-run it alone on the final branch. |
| `test_map_fragments.py` | 16 passed (it does not catch the refusal above) |
| `tools/count_s_q.py` | S 2321, Q 183. README table is behind: 04 S table 113, counted 114; 16 S table 317, counted 321; Total table 2316, counted 2321. `--update-readme` fixes all three. |

Fragments waiting on t9 now: 65 files (README.md plus 64 fragments), none applied yet.

Fix before the final run of the tool (map owner, on pf9/t9 or the final merge): `claude/program-map/fragments/pf9-api2.md` has a blank line between the `page: 13 / section: 11` entry "Control calls fixes ..." and the next line "- Tests (main_health/tests.rs ...". The tool reads the second bullet as a new block with no header. Delete that blank line so both bullets are one block (the format used in pf9-frames.md), or give the second bullet its own `page: 13` and `section: 11` lines. The files use CRLF; keep it.

## 2. Waiting branches: what each adds to the map

### pf9/t9c 0f4785fa8 (no-bands QML + labelled frames; contains t9 and t9d)
- Fragments: `pf9-nbqml.md` (9 blocks: page 16 sections 2 x3, 3, 10 x2, 11 x3) and `pf9-frames.md` (page 16 sections 2 x4, 3, 4, 5, 10 x3, 11 x3). Both are well-formed and will apply.
- Direct page edit (not a fragment): `16-binding-flow.md` adds S341-S345 under a new heading "Frames (D-16-FRAMES)" and the D-16-FRAMES decision block after "Not taken (16)" at the file's end. S341-S345 deliberately skip S339 and S340 (kept for the grid). Two lines (S60, S92) show as changed only by whitespace or line ends.
- Program files the section 2 entries must name (all are named by the fragments):
  - renamed: `qml/FlowLane.qml` removed, `qml/FlowItems.qml` added (page 16 section 2 entry in pf9-nbqml.md says so).
  - new: `qml/FlowModeTag.qml`; `qml/FlowFrames.qml`, `qml/FlowFrame.qml`, `qml/flow_frames.js`; `native/crates/core/src/flow/frames.rs`; `native/crates/core/src/profile_model/frames.rs`; `native/crates/ui/src/flow_editor_window/frames.rs`; tests `core/profile_model/tests_frames.rs`, `ui/flow_editor_window/tests_frames.rs`, `test/qml/gremlin_style/tst_flow_frames.qml`.
  - Check by the final merge: `qml/FlowFrame.qml` and `qml/flow_frames.js` must each have a section 2 line (the frames fragment names `FlowFrames.qml` in its own entry and `flow_frames.js` in the section 4 entry; read the entry text for `FlowFrame.qml` by name). `qml/help/binding_flow_editor.js` (changed) and the new test files are covered by the guard only if named.
- Stale `FlowLane` mentions that stay on page 16 (history lines, closed gaps) are fine as history, but these live lines name a file that will be gone: page 16 section 2 line 120 (EDCANVAS), line 141 (PF7-2), line 149 (PF8-LIVEFIX), and section 11 lines 1391, 1393, 1404 (`tst_flow_connection_value.qml`, `tst_flow_canvas.qml`, `tst_flow_lane_words.qml` entries). Add "(now FlowItems.qml, 2026-12-24, pf9/nbqml)" to each, or rely on the nbqml entry that names the rename. Same for fragments `pf9-chart.md` line 3, `pf9-found.md` 3, `pf9-gates.md` 11, `pf9-sharp.md` 3, `pf9-t9world.md` 15, `pf9-worldview.md`, `s2-edit-qml.md` 15, `s2-gates-qml.md` 19: they say FlowLane.qml and apply before or after the rename, so the final page will carry both the old name and the rename note. Decide one rule (a note on each, or one note in the nbqml entry).
- Page 16 has no "D-16-NO-BANDS" decision block on any branch, yet nbqml entries cite "D-16-NO-BANDS" and the grid branch says "the PC's NOBANDS writer merges these rows into its D-16-NO-BANDS block". The block is still to be written (see section 3).

### pf9/modeqml b135cea7a and pf9/nbqml b135cea7a
Same commit; its map content is only `pf9-nbqml.md` and is already inside t9c. Nothing extra.

### pf9/frames 918c1ba89
Already inside t9c (same `pf9-frames.md` S341-S345 numbering; check: diff of the fragment between t9c and helpt9 is only the S numbers).

### pf9/t9g 56e06d657 and box-grid a4a400880 (the grid)
- Fragment `grid.md` (page 16 section 2 one big GRID entry, page 16 section 11, page 13 section 11). Well-formed.
- Direct page edits: `16-binding-flow.md` S59 reworded (Touches gains S142), new S339 and S340, and a "D-16-NO-BANDS, the grid, snap and guides part" block at the file's end (same place as t9c's D-16-FRAMES block). `13-control-api.md` S169 and S171 reworded.
- Program files section 2 must name: new `qml/flow_snap.js`, `qml/FlowGrid.qml`, `qml/FlowGuides.qml`, `native/crates/core/src/flow/grid.rs` (+ `flow/grid/tests.rs`), `native/crates/core/src/profile_model/guides.rs`, `ui/flow_editor_window/grid.rs`, tests `profile_model/tests_guides.rs`, `ui/flow_editor_window/tests_grid.rs`, `tst_flow_grid.qml`, `tst_flow_snap.qml`. The GRID entry names them all except the test files (they are in the section 11 line) and `flow/grid/tests.rs`; confirm the guard test passes after the merge.
- Direct page edit differs by 1 line between t9g (56e06d657) and box/grid (a4a400880): t9g is the PC's merge of the box branch; use t9g.

### pf9/helpt9 c82fae349 (being written)
- Fragments: `pf9-helpt9.md` (page 16 sections 2 and 11, well-formed) plus a copy of `pf9-frames.md` with the OLD numbering S336-S340.
- Direct page edit: 16 gains frames S336-S340 and the D-16-FRAMES block with "16 S336-S340". This is the pre-renumber frames text. Merging it after t9c duplicates the frames statements and collides with existing S336 to S338 on t9 (S338 is the world-view statement).
- Required: rebase helpt9 on t9c so it keeps only the help change (`qml/help/binding_flow_editor.js`, `qml/help/flow_action_kinds.js`, `test/unit/test_help_binding_flow.py`, `pf9-helpt9.md`), dropping its frames copies and its page 16 edit. `merge-tree` also shows a content conflict in `qml/help/binding_flow_editor.js` with t9c (t9c adds 23 lines of frames help, helpt9 70).

### pf9/t9d 14746c4c6 (central-box fixes) and box-ctl s2/central-optin b50d7af6d, box-ctlgm 2a33f8177
- No map fragment and no new program file (only `main_run.rs`, `tests_central_optin.rs`, `test_flow_central_gates.py`; box-ctl adds `flow_editor_host/live.rs`, `main_run`, `test_mode/main_run*`, `backends/flow_editor.rs` edits; box-ctlgm adds `edits.rs` plus tests). Page 16 or 13 section 2 and 11 entries for the Pause/Resume redraw and the gate move are not written by these branches: ask the writer for a one-line section 11 entry per new test (`tests_central_optin.rs` additions) or accept "Spec: none".
- Conflicts: box-ctl against t9d in `flow_editor_host/live.rs`; box-ctl against t9c in `live.rs` and `backends/flow_editor.rs`. Not map issues, but they decide merge order (t9d already holds part of box-ctl).

### box-e2e 536fa0735 (4 new behaviour test files)
`test/behaviour/test_flow_frames.py`, `test_flow_grid.py`, `test_flow_mode_filter.py`, `test_flow_no_bands.py` are new program tests. No fragment. Page 16 section 11 must name each (the guard counts tests by name). Ask for a fragment or add four lines.

### box-panelflake 00e4a253b, box-gloss 39df22cb1
panelflake changes one QML test (`tst_flow_setup_panel.qml`): nothing to add. gloss is already inside t9: nothing.

## 3. Checklist for the final merge

Order: t9c first, then t9g, then helpt9 (rebased), box-e2e, box-ctl pieces.

1. Fix `fragments/pf9-api2.md` block 4 (section 1 above).
2. After merging t9c and t9g, the page 16 text conflicts to settle by hand: both append a decision block after "Not taken (16)" (D-16-FRAMES from t9c, "D-16-NO-BANDS, the grid ..." from t9g). `merge-tree` auto-merged page 16 for t9c+t9g, so keep both blocks and write the missing D-16-NO-BANDS heading and decision rows (the nbqml fragment cites question 3 and picture 1) in the same commit.
3. Statement numbers on page 16: S339 and S340 (grid) and S341-S345 (frames) do not collide. Page 16 will hold S1-S345 (S338 world view). Page 13: S169 and S171 reworded, no new S.
4. Run `python -I tools/apply_map_fragments.py --check`, then without `--check`. It deletes the applied fragment files and prints the recount.
5. `python -I tools/count_s_q.py --update-readme`. Expected README counts after merging t9c and t9g: page 16 S 321 + 7 = 328 (table now 317), page 04 S 114 (table 113), Total S 2321 + 7 = 2328 (table now 2316), Q 183 unchanged. Gaps: the 16 fragment gaps (NOBANDS-QML closed, WORLD-ABOVE-ORIGIN open, FRAMES-API-READ open, FRAMES-MERGE and FRAMES-RUNNING-INSERT closed) change page 16's open-gap count by +2 (WORLD-ABOVE-ORIGIN, FRAMES-API-READ); the README gap column is hand-counted, so update 16 and the Total by hand and add a README history line (Spec: none).
6. Page 16 section 2 rename: confirm one line says `FlowLane.qml` is gone and `FlowItems.qml` replaces it (pf9-nbqml.md does); add the rename note to the old mentions listed above or leave them as history.
7. Run the three guards again on the final tree: `test_program_map_covers_files.py`, `test_spec_test_tags.py` (alone), `test_map_fragments.py`; also `test_temporary_code.py` if any TMP comments came in.
8. README "Before every release" full map check: counts, gaps, anything stale; also the audits/plans indexes and Help vs the program (living-documents rule).
