# What is still not built (audit, 2026-12-25)

BUILT-AUDIT, read-only, 13:43-13:52. The user asked (2026-12-25): "what else is not built in stage 3? I asked if the
program was complete and I was told yes. check for me", then "yes I want a audit first. then we will discuss it."

Code checked: `E:/RustBuild/wt/pf9-gates4` at `1c18f401b` (the installed build: through the right-click rows and the
box's next batch). Spec: every line of `claude/program-map/*.md` in that worktree that says "not built yet" (782 lines:
about 680 statements plus map, decision and gap lines). Method: statements grouped by feature; each group checked
with targeted `git grep` for the ids it names (`native/crates/app/tests/data/action_ids.txt`), the files, the
on-screen words and the tests in its `[test: ...]` tags (541 of the 543 test names cited exist in the code). The View
pass branch `pf9/gates5` (`83c00a62d`) was read for its own new tags only.

**Answer in one line:** only Stage 3 (Preview and the logic checker) is truly not built: **77 statements** (57 Preview,
20 logic checker), plus 5 statements built in part. Every other "not built yet" tag (543 statements and 131 map, decision and gap lines) is
stale: the code is in the installed build.

## 1. Summary table

| Feature group | Statements | Verdict | Evidence | Rough size to finish |
|---|---|---|---|---|
| **Stage 3: Preview** (start/stop, where it shows, what it runs, working the logic by hand, the would-send list, nothing leaves the program, editing while on, ways in) | 16 S211-S256, S319-S323; 06 S204-S206; 09 S199; 13 S181, S183 | **NOT BUILT** | No `flowEditor.preview.*` id in `action_ids.txt` (7 ids named by 13 S181 / 16 S256 all missing); no Preview code in `flow_editor_window/`, `flow_editor_host/` or `qml/Flow*`; every test tag is "to be written" | See section 2 |
| **Stage 3: logic checker** (the five hints, Ignore This Hint, Show Ignored Hints, "Hints: n" in the status bar) | 16 S257-S262, S265-S276; 13 S182; 01 S274 | **NOT BUILT** | No `flowEditor.hints.*` id (5 named, all missing); the only code is the forward-compatible drop of `<ignore-hint>` in `core/src/action_library/flow.rs:28` and `gflow.rs:27` | See section 2 |
| Stage 3: hint 3 (two controls setting one output) | 16 S263, S264; 01 S275 | **PARTLY** | The one owner of the rule exists (`core::health::used_twice`, used by the box's vJoy list, `ui/src/action_editor_backend/box_values.rs:27`); the editor's amber mark on the box is not drawn | Part of Stage 3 |
| Mixed statements with a Preview half | 16 S49 ("the last two facts stage 3"); 06 S201 (Run and each Preview have their own observers) | **PARTLY** | The Run's half is built; the Preview half waits for Preview | Part of Stage 3 |
| Stage 1: model, engine, format 17, Wait box, mode test | 16 S1-S53; 04, 05, 06 engine rows | BUILT | `core/src/flow*`, Wait action (207 hits), "current mode is" (30), `Loop without a Wait box` Health check (35) | none (tags only) |
| Stage 1: editor window, look, modes, gates, claims, Undo, running rules, places, layout | 16 S54-S104 | BUILT | `flow_editor_window/` (46 files), `WindowBindingFlowEditor.qml`, `FlowCanvas.qml` | none |
| Stage 1: press to find and the live layer | 16 S105-S115; 06 S202, S203 | BUILT | `flow_editor_window/lights.rs:262` ("×N"), `:291` (the lit step's "· N ms" tip), `FlowLive.qml` | none |
| Stage 1: binding pages' small paths, row menu, ways in | 16 S116-S150; 05 rows; 09 S129-S198; 13 S161-S175, S184-S192 | BUILT | `bindingTargets` role, `ControlTree.qml:110` `showBindings`, Edit in Flow Editor (19 hits), Ctrl+E, `OscFeedbackForm.qml` | none |
| Stage 1: the one-time converter and update window | 16 S277-S317; 01 S263-S268; 13 S184-S186 | BUILT | `ConvertFilesWindow.qml`, `convert.chooseZip`, "Update your files for the Binding Flow Editor" (7), Delete Old Files (22) | none |
| Frames | 16 S341-S345 | BUILT | `flow_editor_window/frames.rs`, 7 `flowEditor.frame.*` ids | none |
| Show Only a Mode | 16 S346 | BUILT | merge `0bc687f0f` (the Rust side), `flowEditor.show.mode` | none |
| Stage 2: Action Library window and docked panel, flows, Save as Flow, import/export, starter set, insert, drag and drop | 16 S151-S210, S318; 01 S258, S262, S273; 08 S149, S150; 09 S200; 10 S69, S83, S84; 13 S125, S164, S176-S180 | BUILT | `action_library_window/`, `library_panel.rs`, `insert_flow.rs`, the 9 starter `.gflow` files (16 S208 names nine), `actionLibrary.*` (9 ids), `flowEditor.flow.save/import/export/insert`, `RowLibraryDrop.qml` | none |
| Stage 2, edit on the chart | 16 S83-S92, S324-S334; 05 S26, S194; 13 S190 | BUILT | `flowEditor.box.value.edit/set/check/choices/cancel`, `FlowValueEditor.qml`, `test/behaviour/test_flow_edit_in_place.py` (10 tests) | none |
| Stage 2, gates drawn once | 16 S71, S73, S95, S102, S107, S109, S121 | BUILT | `FlowCentralGate.qml`, `flow_layout/central.rs` | none |
| Leaders | 16 S351-S368 | BUILT | `core/src/flow/leader.rs`, `flow_editor_window/leaders.rs`, 14 `flowEditor.leader.*` ids; merges `805ef0c7a`..`3ab6954c5` | none |
| Gates pass | 16 S57-S102 (changed), S109, S324, S364-S378; 04 S111; 06 S196; 13 S161 | BUILT | `gate_leaders.rs`, `FlowResizeHandles.qml`, `flowEditor.size.resetAll`; merges `352cbeaa7`..`2ee1decce` | none |
| Next batch (unbound items, layouts, chip hits, failed gestures) | 16 S63, S379-S385; 13 S193 | BUILT | `aa29718bc`, `252934e22`, `a2949d40e`; tests `test_next_batch_unbound.py`, `test_next_batch_layout.py`, `test_next_batch_chips.py` exist | none |
| Next build cycle (the map's right-click rows) | 16 S386-S390; 13 S194 | BUILT | `1c18f401b`; `tests_clipboard.rs` (copy, paste here, paste format, select same kind) | none |
| Tour build waves 1 and 2 (Options › Logs, Log Files window, Trace list, Save Diagnostics, select/clear names, "the profile is running") | 01 S40-S253 (24); 02 S115; 05 S159; 10 S81; 13 S87, S88, S124, S147, S160 | BUILT | `traceListTab`, `row_lookup.js` (29), Log Files… (20), `osc.import.select/selectAll/clearAll`, "The profile isn't running. Start the profile, then try again." | none |
| Small named items: SAVE-WAIT, SF3, SAVE-HEALTH, PF8-F8, Segment heap, the C chain, the busy answer, import reports, export check, refusal wording, RENAME-LIBRARY-ONLY, ACT-LIST, HOOK-A, NF2, SENS-UI, What's New | 01 S245, S252, S254; 04 S46, S110, row 612; 08 S38, S80, S152-S155; 10 S7; 13 S70, S153; section 12 rows on 01, 03, 05, 13, 14, 15 | BUILT | "Still finding files", `segment_heap.manifest`, `let_go_of_unheld`, "The tray is busy; try again", "named in an older way", "couldn't be read, so nothing was exported", `b60d13e3f` (to-do 271), `action.list` / `action.run`, `ProgramBus` | none |
| 16 S326 (refuse an input's kind change while boxes use it) | 16 S326 | NOT NEEDED YET | The edit-on-chart contract (`claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md` line 160, item 9): no kind change exists anywhere, so the refusal has nothing to refuse | none until a kind change is added |
| View pass (Overview / views) | gates5: 13 S169; 16 S55, S59, S62, S63, S66, S102, S105, S106, S141, S142, S346, S391-S393 | MERGED, NOT INSTALLED | `pf9/gates5` merges `860f05c1f`..`39014326b` and the fix `83c00a62d`; tagged "(not built yet: View pass)" there (15 statements) | build and install |

## 2. Truly NOT BUILT, biggest first

1. **Preview (Stage 3, R21).** 16 S211-S256 and S319-S323 (51 statements); 06 S204, S205, S206; 09 S199; 13 S181,
   S183. Total 57. What is missing: View › Preview and the Preview bar, Preview's own copy of the profile built like the
   Run (no controllers, no outputs), its own thread and timers, hand presses, axis sliders and hand-set Condition
   states, Preview's own mode, Release all, the lights and "round n" in Preview, the WOULD SEND list (1,000 lines,
   Not in Preview line), nothing reaching any output, OSC, counters or Session Record, Run start ending Preview, edits
   rebuilding Preview, the seven `flowEditor.preview.*` ids. Partly ready: the live layer (`lights.rs`), the run
   observers (06 S201's Run half), the engine.
2. **The logic checker (Stage 3, R22).** 16 S257-S262, S265-S276 (18 statements); 13 S182; 01 S274. Total 20. What
   is missing: the checker run on every connection change, the amber ! mark and its tip, hints 1, 2, 4 (with its
   delay) and 5, Ignore This Hint saved as `<ignore-hint>`, View › Show Ignored Hints, "Hints: n (click to go through
   them)" with Next hint, the five `flowEditor.hints.*` ids. Partly ready: hint 3's rule (`health::used_twice`) and the
   saved form's drop of `<ignore-hint>` on copies.
3. **Partly built (5):** 16 S263, S264 and 01 S275 (hint 3's amber mark on the box: the rule is built, the mark is not);
   16 S49 and 06 S201 (their Preview halves).

**Rough size to finish (rough guess; no timing row exists for Preview):** the plan (`claude/plans/2026-12-23-binding-flow.md`
section 10) said "≈ 8 agents, rough 1 h" for Stage 3. Today's nearest rows in `claude/timings.md` are the leaders pass
(18 statements: PC writers 27 min wall, suites + release + installer 13 min) and the gates pass (~33 statements:
writers 27 min wall, release + installer + post-build 22 min), each plus a study, a merge and a fix round. Stage 3 has
77 statements not built (82 with its partly built ones) and a new way of running the profile, so expect about two passes of that shape (Preview, then the
checker), each with its own spec check, writers, merge, batch build, install and live check.

## 3. Stale tags to clear (built; the tag was never updated)

Statements (S refs) per page whose every "not built yet" tag is built:

- 01 (51): S9, S40, S42, S53, S57, S58, S65, S66, S67, S68, S112, S124, S132, S143, S146, S149, S161, S164, S167, S185,
  S197, S212, S213, S233, S240, S245, S248, S250, S251, S252, S253, S254, S255-S273 (S161's last mark reads "was: ...
  stage 3"; its latest tag, stage 2 edit on the chart, is built)
- 02 (1): S115
- 04 (30): S1, S9, S14, S22, S25, S26, S31, S32, S43, S44, S46, S49, S68-S74, S76, S94, S103-S111
- 05 (78): S3, S4, S6, S8, S11, S12, S16, S17, S20-S22, S24, S26-S30, S32, S34-S38, S40, S41, S43, S45-S49, S56,
  S62-S67, S69, S71, S74, S80, S80a, S81, S89-S92, S95, S99, S101, S107, S108, S120, S121, S122a, S125a, S126, S127,
  S131, S135, S138, S142, S144, S152, S155-S157, S159, S164, S189-S196
- 06 (23): S20, S30, S35, S36, S38, S46, S65, S81, S83, S84, S94, S94a, S100, S104, S191, S193, S196-S200, S202, S203
- 08 (37): S2, S3, S15, S30, S38, S40, S49, S55, S60, S64, S68-S71, S80, S90, S95, S98, S116, S121, S124, S132,
  S141-S155
- 09 (18): S10, S12, S26, S27, S30, S48, S129-S131, S135, S156-S158, S195-S198, S200
- 10 (10): S7, S69, S79, S81-S87
- 13 (46): S10, S70-S72, S74, S83, S87, S88, S120, S124, S125, S127, S147, S150, S153, S160-S164, S166-S180,
  S184-S194
- 15 (2): S9, S10
- 16 (247): S1-S48, S50-S109, S111, S113-S150, S164, S195, S196, S209, S277-S318, S324, S325, S327-S334, S341-S346,
  S351-S368, S371-S390 (S326: see section 4)

Map, decision-row and gap lines (line numbers in pf9-gates4) that still say "not built yet" for built work:

- 01: 61 (LiveLogTrace map line), 931 TOUR-2026-12-23-UNBUILT, 936 PRIVACY-PLACEHOLDER-PATH, 940 LOGS-UI-LEFT (5),
  988, 1088 DIAG-FIX3-LEFT (8), 1095 BINDING-FLOW-01-UNBUILT (keep it open for Stage 3 only), 1344-1346 (What's New
  rows, built 2026-12-13), 1499 (D-BINDING-FLOW)
- 02: 766 (already struck through) · 03: 638, 810, 811 (NF2) · 04: 7, 56, 107, 143-145, 163, 164, 170, 208, 557, 612
- 05: 1053-1059 (NF2, SENS-UI) · 06: 69, 126, 209, 251, 279, 368, 586, 694 · 08: 70, 135, 221, 537, 714
- 09: 100 (says stages 1 to 3: keep the Stage 3 part), 171, 183, 188 · 10: 39, 91, 118 · 12: 295, 301 (closed, wording)
- 13: 13, 75, 132, 716 (ACT-LIST) · 14: 250, 341, 1110 (HOOK-A) · 15: 345
- 16: 3 (page head: say Stage 3 is the part not built), 64, 256 (LEADERS contract), 263 (GATES contract), 869-1225
  (the 8.4 Library lines), 1688 G-16-L21-WRAP (the gates pass gave gates their wrapped height), 1689, 1690
  GATES-NOT-BUILT, 2054, 2263, 2271, 2296-2310 (section 12 rows)
- README line 131 (page 16's row says "not built yet")

## 4. Unclear, for the user

1. **16 S326 has nothing to refuse yet.** It says changing an input's kind while boxes use it is refused, but no kind
   change exists in the program (the edit-on-chart contract, item 9). It can stay tagged as waiting for a kind change,
   or be marked "nothing to build" until one is added.
2. **Page 13 still names ids that were replaced.** 13 S170, S172, S173 name `flowEditor.select.connection`,
   `flowEditor.connection.add` and `.delete` (16 S367 replaced them with `flowEditor.select.leader`,
   `flowEditor.leader.draw` and `.delete`); 13 S169 names `flowEditor.followPresses` (gone in the gripe pass, `fd87f67de`);
   13 S177 names `flowEditor.before.*` (the box Before you insert went in the gripe pass, `b58eb3979`); 13 S179 names
   `actionLibrary.useInFlowEditor` (gone, `ca399b5cb`). The program is right; the statements' wording is stale.
3. **Rename and Save in the editor** (decided for the next cycle, per the lead) have no spec statement or to-do entry
   that this audit could find on `pf9/gates5`, so they are not counted above.
4. **The View pass** (15 statements on `pf9/gates5`) is merged but not built into an installed program; its tags are
   right until the install.
5. Tags were only checked against the code, not run: "BUILT" means the code, ids, words and named tests exist in the
   installed build's source, not that each statement was re-tested live.
