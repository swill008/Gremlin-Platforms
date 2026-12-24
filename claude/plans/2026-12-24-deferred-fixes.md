# Deferred fixes from the 2026-12-24 night (one list, DF-1 to DF-87)

Written 2026-12-24 about 10:40 by DEFER-MERGE from three readers' lists (the PC checks, the helper box's findings, the map gaps and lead notes). Records only: nothing here is fixed by this file and nothing was committed.

## How to use this list

- A fixing session takes items by ID ("fix DF-7"). Read the item, its source reports and the spec page it names first. Behaviour changes go through the spec first (change control in `.claude/CLAUDE.md`); items marked "needs the user" must be asked before any code.
- When an item is done, change its first line to `**DF-n · title** — FIXED in <commit>` and keep the text below it. Do not renumber; the IDs are stable.
- "Reported as" names the reader's own item number (PC = the PC reader, BOX = the box reader, MAP = the map reader) so the original wording can be found again.
- Effort figures are rough guesses taken from the readers' reports. There is no timing data for most of them (`claude/timings.md` has none for these kinds); treat them as labels, not estimates to quote.
- Where readers disagreed about whether something was fixed, this list says how it was checked: `git log --all --grep` on commit messages (a message is not proof the code is right, only that a fix was attempted) or `git grep` on a branch. Items still marked "verify" were not checked.
- Branches named below are the writers' branches. `pf/trial2` is the Binding Flow Editor trial 2 base; `s2/*` are Stage 2 side branches; `bf/*` are the Stage 1 branches.

## Counts per area

| Area | Items | IDs |
|---|---|---|
| History and Undo | 5 | DF-1 to DF-5 |
| Import, Device Pack, encoding and export | 9 | DF-6 to DF-14 |
| Control API | 6 | DF-15 to DF-20 |
| Live view and the editor | 13 | DF-21 to DF-33 |
| Converter (frozen by the user 07:45) | 6 | DF-34 to DF-39 |
| Library and flows (Stage 2) | 8 | DF-40 to DF-47 |
| Stage 2 in-place editing | 3 | DF-48 to DF-50 |
| Stage 2 central box and gates | 5 | DF-51 to DF-54, DF-84 |
| Program internals (tray, threads, registry, texts) | 9 | DF-55 to DF-60, DF-85 to DF-87 |
| Tests and guards | 12 | DF-61 to DF-72 |
| Spec and map records | 8 | DF-73 to DF-80 |
| Help and words | 3 | DF-81 to DF-83 |
| Total | 84 | |

## What each item touches

Every item carries a "Touches" line. Totals: **program 42** (code that ships), **tests 17**, **tools 2** (scripts and the MCP server, not the shipped program), **records 17** (spec, map, plans, to-do), **words 5** (wording lists that need the user, with a small code change after). One program item, DF-33, is already fixed and kept for the record.

Program items: DF-1 to DF-4, DF-6 to DF-10, DF-12 to DF-15, DF-17, DF-18, DF-21 to DF-24, DF-26, DF-30, DF-31, DF-33 to DF-37, DF-40, DF-41, DF-43, DF-45, DF-46, DF-48, DF-49, DF-51, DF-52, DF-54, DF-55, DF-58 to DF-60, DF-69.

Items that need the user's word first: DF-8, DF-10, DF-13, DF-14, DF-17, DF-24, DF-25, DF-29, DF-42, DF-50, DF-52, DF-54, DF-83, and the words parts of DF-1, DF-3, DF-15, DF-41 and DF-81.

Standing rules that limit these items: the converter is frozen except for refusals (user 07:45); sharing and the new-features batch are built only on the user's word; nits go to one docs pass per batch (user 10:15); wording is drafted into the user's words list, never approved by the writer.

---

# Area 1: History and Undo

**DF-1 · History flush: a held write can still let "Undo this run" restore twice, and the new words have no spec line**

FIXED in e2ebef595 on pf8/histflush (HIST-FLUSH-3, checked clean 10:46): can_undo_run flushes before its Restore check, so a second press answers busy and never restores twice; it merges into pf/trial2 with trial build 7. The spec line for the busy words goes in with GATES-SPEC (page 08).
- What's wrong: `can_undo_run` reads the run's entry without a flush. While a write is held, Undo this run could restore twice (a second restore and a second History entry). `flush()` had no overall deadline, and the writer is not fair, so a flush can give up while the writer makes progress. The words "History is still writing; try again in a moment." and the Undo button staying on have no statement in 08 S24 or S97.
- Checked: commits `d6701b544` (the handle goes in turn), `bec49c643` (whole-call bound, mark, refused-undo answers refused) and `e2ebef595` (Undo this run flushes before its earlier-Restore check) exist on `pf8/histflush` (HIST-FLUSH rounds 1 to 3). `git branch --contains e2ebef595` lists only `pf8/histflush`, so it is not yet merged into `pf/trial2`. The PC reader's "double restore" finding and the MAP reader's HIST-FLUSH-3 are the same fault; the code part looks fixed on that branch. Still open: the spec words, and the flaky test `a_restore_while_the_writer_writes_leaves_whole_files_and_every_entry` re-run under load after the merge.
- Where: `core/src/history/record.rs`, `core/src/history/writer.rs`; branch `pf8/histflush`.
- Found by: CHECK-HIST-FLUSH, CHECK-HIST-FLUSH-2, CHECK-HIST-FLAKE, T7PRE.
- Why deferred: found in the last round; the words need the user.
- Suggested fix: merge `pf8/histflush`; re-run the flaky test under load; add the two statements to 08 S24/S97 (draft words to the user's list).
- Effort (rough guess): 25 min after the merge, plus a user question.
- Touches: program. Reported as: PC 29, MAP 22.

**DF-2 · A mode delete judges older Undo steps against today's profile**
- What's wrong: when a mode is deleted, older steps are judged against the profile as it is now, so a valid older step is lost. A step that does not name the mode stays whole and is always refused once.
- Where: `undo_record.rs:485-538, 440, 370` (findings SF1 and SF2).
- Found by: the C-cleanup review (`findings/review-c-cleanup.md`).
- Why deferred: not confirmed fixed; check the handover's job 61 round-2 entries first (later rounds fixed B1, S1, S2 of the separate Undo review, not these).
- Suggested fix: judge each step against the profile as it was when the step was recorded.
- Effort (rough guess): 1 to 2 h.
- Touches: program. Reported as: BOX 14.

**DF-3 · Undo: the page gate for API layout edits has no `refused` sentence, and two sentences give one reason**
- What's wrong: SF4: the page gate refuses an API layout edit but does not answer `refused` with the sentence. SF7: "Close the box's settings to undo." and "...first." are two sentences for one reason.
- Where: Undo page gate and its words (C-cleanup review SF4, SF7).
- Found by: the C-cleanup review.
- Why deferred: not confirmed fixed.
- Suggested fix: answer `refused` with one shared sentence; merge the two sentences (words to the user's list).
- Effort (rough guess): 30 min.
- Touches: program. Reported as: BOX 14.

**DF-4 · Undo review nits (C-cleanup and the four-change review)**
- What's wrong: C-cleanup nits: (1) `rename_target_modes` renames only direct `<target-mode>` children while `target_modes` walks every depth; (2) `profile.state.settings_open` now means "has edits"; (3) `follow_mode` appends to a process-wide list on every build; (4) `detached.json` still holds 3 old-form entries; (5) the first Save of a hand-written file counts as a change; (7) the watchdog test's doc reads like an off-by-one; (8) an unchecked `static_cast` in `sensitivity_live.cpp`; (9) `14-native.md:1695` still names `later`; (10) the report says 3 Recycle Bin callers, there are 5. Four-change review nits (`review-undo-four.md`): the let-go costs about 19 times an Undo on a big profile (4000 inputs: 190 ms against about 10 ms); no combined-rules test; stale doc comments at `undo_record.rs:6` and `apply.rs:18`; app rollbacks play `Play::UndoRedo`, not `Rollback`. The status of the second list's nits is unknown ("nits aeabd19f", "N7 map lags" went to the lead).
- Where: files named above.
- Found by: the C-cleanup review and `review-undo-four.md`.
- Why deferred: nits; the user's 10:15 rule sends them to a docs pass.
- Suggested fix: one nit pass; the let-go cost is the only one with a code design (about 30 min alone).
- Effort (rough guess): about 1 h for the C-cleanup list, 30 min for the cost fix.
- Touches: program. Reported as: BOX 15, BOX 16.

**DF-5 · A Restore group stops at a refused part and keeps the earlier parts (decision, not a fault)**
- What's wrong: nothing unless the user wants all-or-nothing. rv4-N8 made the stop say what its earlier parts did; the stop itself is the old behaviour.
- Where: History restore group (V3).
- Found by: rv4 review.
- Why deferred: no change wanted unless the user asks.
- Suggested fix: none; ask the user only if all-or-nothing is wanted.
- Effort (rough guess): none.
- Touches: records. Reported as: BOX 11.

---

# Area 2: Import, Device Pack, encoding and export

**DF-6 · A failed Device Pack import leaves backup copies behind**
- What's wrong: a failed import still leaves backup copies in `imported/` (`vJoy 1/imported/`, `Right stick`) although the report says "nothing was replaced".
- Where: branch `bf/job61-follow`, `device_pack/files.rs:48-56`.
- Found by: RECHECK-J61-FOLLOW-5.
- Why deferred: nit.
- Suggested fix: write the backups inside the record, or delete them on rollback.
- Effort (rough guess): 15 min.
- Touches: program. Reported as: PC 1.

**DF-7 · Eight open RF-5 id gaps**
- What's wrong: RF5-CONNECT-NO-ID, DUPLICATE-INCOMING, PUT-INPUT-REUSE, DANGLING-LINK, CASE-UNEVEN, DIFF-ID-RULE, EXPORT-UUID-TEXT and RESTORE-DEVICE-ENTRY (the last left over in 08 S79/S80, found by RECHECK-CARRY-FIX), plus S72-HISTORY-ITEM. RF5-RESTORE-DEVICE-ENTRY closes at the map merge (W3f).
- Where: pages 04 and 08 section 10.
- Found by: MAP-W3 and RECHECK-CARRY-FIX.
- Why deferred: the lead's call; some need the user's answer.
- Suggested fix: one RF-5 follow-up round, failing tests first.
- Effort (rough guess): 1 to 2 h.
- Touches: program. Reported as: PC 2, MAP 42(d).

**DF-8 · J61F-CONFIRM: three behaviour changes need the user's yes**
- What's wrong: the module file is written last; connection ids are canonical on every way in; `add_inputs` has no `remap` flag. All three change behaviour.
- Where: page 08 gap J61F-CONFIRM.
- Found by: the job 61 follow-up.
- Why deferred: needs the user.
- Suggested fix: ask the three questions; then update the spec.
- Effort (rough guess): a question.
- Touches: program (after the answer). Reported as: PC 3.

**DF-9 · Recovery reader and first-lane nits (damaged-file batch W3)**
- What's wrong: N-W3-3: P1 always lanes a fresh box in the plan's first mode, even when the file's box had its own lane. N-W3-4: the recovery reader treats any read error except NotFound as "couldn't be read", so a transient sharing violation renames a good crash copy. N-W3-5: `stores.rs MAX_NESTING` (100, JSON) and `profile_xml::MAX_DEPTH` (256, XML) have no cross-reference comment.
- Where: `wires.rs:776`, `recovery.rs:339`, `stores.rs`, `profile_xml`.
- Found by: `review-post-c-batch1.md` second pass.
- Why deferred: nits (plausible).
- Suggested fix: keep aside only on a parse failure; on an I/O error skip the keep; add the comment. The lane nit is only a note.
- Effort (rough guess): 20 min for the reader, 2 min for the comment.
- Touches: program. Reported as: BOX 6, BOX 7.

**DF-10 · Logical Device uid forms and duplicate-id repair reach only some readers**
- What's wrong: the program lowercases uids only at `fresh_duplicate_ids`. An action made another way (a control API property edit) keeps capitals until the next load, and `profile_xml::read` without the repair does not lowercase. The duplicate-id repair does not run in `profile_xml::read` or `read_with_warnings`, which History's diff and other readers use. Start and box ids are compared as written, so "S" and "s" count as two ids. Both are open points, not decided.
- Where: `pack_refs.rs`, `flow/xml.rs:368`.
- Found by: N-V1-4 and the W1 report (`post-c-w1.md`).
- Why deferred: plausible, minor; undecided.
- Suggested fix: lower at the edit point; decide whether the repair belongs in the shared reader.
- Effort (rough guess): 20 min for the lowering, about 30 min for the reader if wanted.
- Touches: program. Reported as: BOX 8, BOX 9.

**DF-11 · A kept box whose id equals another input's start id**
- What's wrong: the box is left as it is by the box-id rule (04 S74). It is recorded as gap V3B-KEPT-BOX-START-ID on page 08 section 10. The fragment tool refuses an entry already on the page, so the map owner must delete `fragments/post-c-v3.md` at the map merge instead of applying it.
- Where: page 08 section 10; fragment `post-c-v3.md`.
- Found by: V3B.
- Why deferred: documented only.
- Suggested fix: delete the fragment at the map merge.
- Effort (rough guess): 2 min.
- Touches: records. Reported as: BOX 10, MAP 42(c).

**DF-12 · Readers that decode text lossily (PF8-F8-SNIFF)**
- What's wrong: readers that only sniff ASCII markers keep a lossy UTF-8 decode: the Device Library and Search index reader, the API profile import, `labelled()` in `library_build.rs`, `extract_photo` in `library_owners.rs`, test mode `open_here` and `rig_calls.rs:351`. A declared Latin-1 profile in the old layout is refused by the converter, not converted. In F8-6 the fragment's import wording, a missing section 11 test name and a narrow comment at `profile_calls.rs:273` remain. An invalid `page: 04 / section: 12` block may make the fragment tool refuse every fragment. The readers write no text, so risk is low.
- Where: `library_profiles.rs` (PC quoted `ui/.../library_profiles.rs:371`; on `pf/trial2` the file is `core/src/library_profiles.rs`, where only path conversions show up, so this was not re-verified), `profile_files.rs is_old_layout_file`, `info_calls/library.rs`, `converter/plan.rs text_of`, `converter/run.rs ids_from`, `library_owners.rs`.
- Found by: CHECK-F8-2, CHECK-F8-6 (gap PF8-F8-SNIFF).
- Why deferred: user-approved scope; low risk.
- Suggested fix: share one decoder, or leave as is.
- Effort (rough guess): 30 min (MAP) to 1 to 2 h (PC), for the whole list.
- Touches: program. Reported as: PC 33, MAP 16.

**DF-13 · `profile.get`, `profile.diff` and `profile.export` drop unfinished boxes without saying so**
- What's wrong: `profile.get {part: xml}` (default) and `profile.diff` use `xml_text()` and say nothing about boxes they leave out; `profile.export` (13 S69) drops unfinished boxes silently. A failed save's `left_out` is found by comparing unfinished lists before and after, so a box renamed because a connection through a removed box went away would count as removed (compare box ids, not names).
- Where: `core/src/profile_model/saved.rs:12`; API-SAVE code.
- Found by: EXPORT-ASK, API-SAVE-3, CHECK-API-SAVE-5. CTL-EXPORT-UNFINISHED and CTL-SAVE-UNFINISHED were fixed in later rounds (MAP reader).
- Why deferred: marked "not asked"; the spec question was answered later.
- Suggested fix: ask whether to name the left-out boxes, or use `xml_text_keeping_unfinished`; compare ids in `left_out`.
- Effort (rough guess): 20 min plus the question; 20 to 30 min for `left_out`.
- Touches: program. Reported as: PC 32, PC 39, MAP 11, MAP 12.

**DF-14 · Import answer gained `load_warnings`, and test-mode `profile.load` has a note field, with no spec statement**
- What's wrong: `profile.import`'s answer gained a `load_warnings` list that 13 S69's answer fields and the API help do not name (SPEC-ANSWERS). The test-mode `profile.load` note field (PF8-F8-IMPORT-ANSWER) is the same kind of gap.
- Where: `shell/profile_calls.rs`; page 13 S69.
- Found by: F8.
- Why deferred: for the spec pass.
- Suggested fix: write the statements in 13 S69 and the API help.
- Effort (rough guess): 15 min.
- Touches: program (help text) and records. Reported as: PC 39, MAP 14.

---

# Area 3: Control API

**DF-15 · `window.open` with two devices of one name answers `not_ready`, not `bad_args`**
- What's wrong: two devices that share a shown name are refused, but 13 S124 wants `bad_args` "Two devices are called <name>; name the device by its id." There is no test for it, no `claude/todo.md` line for BEH-FIX-3-GAP (to-do 258 is the nearest), and `_deviceCard` is not on `row_lookup.js`.
- Where: `pf8/beh` (merged into `pf/trial2`): `qml/open_ids.js`, `row_lookup.js`, `Main.qml _apiOpenIdRun`, the Backend's open-id call.
- Found by: BEH-FIX-3, CHECK-BEH-3.
- Why deferred: needs the user's words; the test needs a harness that can name two devices alike.
- Suggested fix: give the open bridge a refusal reason; answer `bad_args` with the sentence; add the test and the to-do line.
- Effort (rough guess): 1 to 1.5 h (MAP); 30 min (PC, without the harness).
- Touches: program. Reported as: PC 25, MAP 10.

**DF-16 · The Backend's `api_save` dispatch line has no unit test; help text and fetch leftovers**
- What's wrong: no unit test exists for the Backend `api_save` dispatch line (`backend_model.rs call_inner`), because the app's tests make no Backend object. The `without_unfinished_arg` help says "else bad_args" where the answer is `refused` first. Commit `e148afe75` is only on the helper box and must be fetched. API-SAVE-4's `api_save` dispatch is not in `main_only`.
- Where: `backend_model.rs`; API help.
- Found by: API-SAVE-3, CHECK-API-SAVE-3, CHECK-API-SAVE-5.
- Why deferred: waits for a harness; the box commit must be fetched at the merge.
- Suggested fix: after the batch build run `gremlin-ctl profile save` live on a test copy with an unfinished box (10 min), or add a Backend harness (1 to 2 h); fix the help word; fetch `e148afe75`.
- Effort (rough guess): 30 min (PC), 10 min live check or 1 to 2 h harness (MAP).
- Touches: tests. Reported as: PC 32, MAP 13.

**DF-17 · `box.add` with `after` still asks `_boxPoint`; refusal words do not match; `box.add {x,y}` outside every band connects after the first binding**
- What's wrong: "That point isn't on a binding's row." does not match what is refused. The new refusal and the words are not in 13 S174. A gap in 13 S174: `box.add {x, y}` outside every band connects after the first binding.
- Where: `qml/flow_actions.js`.
- Found by: CHECK-SAVE-2, RECHECK-SAVE (nit 5 not applied), CHECK-Q1FIX-API.
- Why deferred: needs the user.
- Suggested fix: ask the user for the words; add the spec statement; apply nit 5.
- Effort (rough guess): 30 min.
- Touches: program. Reported as: PC 36, PC 37.

**DF-18 · Save and exit leftovers (`program.exit`, `flow.insert`, "(earlier n)")**
- What's wrong: `program.exit` may still log "No such method" for windows without `hasUnsavedWork` (`unsaved_windows_json`, `window_tools.cpp`). `flow.insert` has no test. The `(earlier n)` file name has no spec line. `busy_windows_json` calls `busyReason` on every window.
- Checked: Q1-CONV-S61 (during a conversion `program.exit` said "Unsaved changes" and `discard: true` quit mid-conversion) is FIXED: commits `501013c30` and `b8d6dff0c` ("a converting update window keeps the program from ending, even with discard"). The PC reader listed it open; the MAP reader listed it fixed in SAVE-2; the commits agree with the MAP reader.
- Where: `unsaved_windows_json`, `window_tools.cpp`, `busy_windows_json`.
- Found by: CHECK-SAVE-3, RECHECK-SAVE, CHECK-Q1FIX-SAVE (SAVE-4 verify: no commit message mentions it).
- Why deferred: nits.
- Suggested fix: check `hasUnsavedWork` before calling; add the `flow.insert` test; add the spec line.
- Effort (rough guess): 45 min.
- Touches: program. Reported as: PC 35, PC 37.

**DF-19 · MCP tool `qml.debug.start` lacks the `without_unfinished` flag**
- What's wrong: `gremlin_api_batch` is the only way to send it.
- Where: the gremlin MCP server (`tools/`).
- Found by: the check-and-review runs.
- Why deferred: a tool, not the program.
- Suggested fix: add the flag to the tool's schema.
- Effort (rough guess): 15 min.
- Touches: tools. Reported as: PC 39.

**DF-20 · Q1FIX test loose ends**
- What's wrong: three `test_binding_flow.py` tests fail ("page.deviceBindings isn't showing" twice and a refusal-order mismatch; the deploy-c gap is unverified). Assert `rows[0]["device_name"] == STICK` once a build has `f9d599368`.
- Where: `test_binding_flow.py`.
- Found by: Q1FIX-API, CHECK-Q1FIX-UI, CHECK-Q1FIX-API, fx13.
- Why deferred: waits for a build.
- Suggested fix: re-run on the final deploy, then fix or pin.
- Effort (rough guess): 30 min.
- Touches: tests. Reported as: PC 37, BOX 27.

---

# Area 4: Live view and the editor

**DF-21 · The connection value chip shrinks with the chart**
- What's wrong: the chip has a fixed 10-unit font, about 3.5 px at 35 % zoom.
- Where: `pf/trial2`, `qml/FlowConnection.qml:134` (`flowConnectionValue`).
- Found by: PF7-F2 check (PF7-F2-ZOOM).
- Why deferred: needs a lead decision.
- Suggested fix: hide the value in chip mode, or let it grow over the gap.
- Effort (rough guess): 20 to 30 min after the decision.
- Touches: program. Reported as: MAP 1.

**DF-22 · A long stop note runs under the next column's box**
- What's wrong: the note is clipped at the lane's right edge. (One line per part was fixed by PF8-LIVEFIX-3; only the long-note case is left.)
- Where: `pf/trial2`, `qml/flow_lights.js:47` (`boxNote`), `flow_layout.rs ROW`.
- Found by: PF7-F3B (PF7-F3B-LINES).
- Why deferred: for the lead.
- Suggested fix: wrap, or reserve room in `flow_layout`.
- Effort (rough guess): 30 to 60 min.
- Touches: program. Reported as: MAP 2.

**DF-23 · Charts are a third taller; found-frame gaps are under 1 px at low zoom (LF-2)**
- What's wrong: rows are 108 apart. A found frame's gaps are under 1 px below 45 % zoom (0.6 px at 35 %), its border under 2 px below 33 %, and a loop's two uprights still cross a found frame's bottom edge.
- Where: `flow_layout.rs` (`ROW`, `EDGE_ROOM`, `EDGE_MAX`).
- Found by: LIVEFIX-2/3 (PF8-LF-2).
- Why deferred: for the lead to list for the user.
- Suggested fix: the user picks the row spacing at low zoom (rows about 5 units further apart), or accepts it.
- Effort (rough guess): 15 to 30 min.
- Touches: program. Reported as: MAP 3.

**DF-24 · Live words versus loop uprights (LF-3) and loose ends**
- What's wrong: a loop's upright moves out only where its way is clear. "Not run: ..." words longer than about 384 units (about 140 while paused at 60 % or more, about 340 below 60 %) cross the upright of a loop back to the box after the Claim gate; two live words on one row still meet; a connection's run down crosses words wider than about 180 units; clicking a moved upright does not pick the loop. Also: a rightmost box's point labels can pass the chart's right edge; a loop's caption is left out of `chartRight()`; `_scrollTo` may read a stale `_setReach`; the gate-words tests put "not run" on the Claim gate but the program only writes it to the Mode gate (not verified as fixed).
- Where: `pf/trial2`: `lights.rs`, `flow_layout`, `qml/flow_cull.js`, `FlowGate.qml`, `FlowLane.qml`.
- Found by: CHECK-LIVEFIX-3, CHECK-LIVEFIX-4 (PF8-LF-3).
- Why deferred: the user's call (wrap the words or route the loop another way); the words are never cut.
- Suggested fix: wrap the words or re-route; then fix the nits.
- Effort (rough guess): 1.5 to 2 h in total.
- Touches: program. Reported as: PC 22, MAP 4.

**DF-25 · Spec 16 S79 says "the connection a Wait box sends back" but the code marks any connection drawn going back**
- What's wrong: the code (`flow_layout/tests_loop_backs.rs` pins it) does not always leave a Wait box.
- Where: page 16 S79.
- Found by: CHECK-GRAPH2, CHECK-PF4-WALK.
- Why deferred: needs the user's word (change control).
- Suggested fix: reword S79 or add a section 12 decision.
- Effort (rough guess): a question, then 5 min.
- Touches: records. Reported as: PC 11.

**DF-26 · Three copies of the loop-mark walk**
- What's wrong: in the one-control and one-binding views the dash can land on a forward connection. PF4-WALK also compares ids as raw text where the old code normalised them.
- Where: `flow_layout/order.rs`, `binding_summary/path.rs` (BF-W1-25).
- Found by: CHECK-PF4-WALK.
- Why deferred: nit and a gap.
- Suggested fix: one walk owner; compare ids with `normalize_uuid`.
- Effort (rough guess): 1 h.
- Touches: program. Reported as: PC 12.

**DF-27 · PF6 condition words: map lines, a wrong doc, two partial copies of one device rule**
- What's wrong: the map has no section 4 line for `binding_device`, `condition_false`, `ConditionWords::for_binding` and `Explain::ConditionFalse`; the `take_press` doc is wrong for a shared box; the Spec refs differ between the commit and the page; `test_words` and `condition_words` are two partial copies of one device rule.
- Where: `condition.rs`.
- Found by: CHECK-PF6.
- Why deferred: docs and nits.
- Suggested fix: add the map lines; fix the doc; fold the two copies into one owner.
- Effort (rough guess): 20 min.
- Touches: records (and a small code change). Reported as: PC 13.

**DF-28 · PF5: the warning mark when vJoy can't send has no decision, and the map entries PF5 asked to close are not there**
- What's wrong: the warning mark is pinned only in a test and has no section 12 decision (16 S112). The section 10 entries PF5 asked to close are not on the map. `lights/tests.rs` is shared by PF5 and PF4-WORDS (merges cleanly).
- Where: page 16 section 10 and 12; `lights/tests.rs`.
- Found by: CHECK-PF5.
- Why deferred: the lead's calls.
- Suggested fix: write the decision; close the entries.
- Effort (rough guess): 15 min.
- Touches: records. Reported as: PC 15.

**DF-29 · Quick tap: what is left after QUICKTAP-2, QUICKTAP-3 and TAPLIGHT**
- What's wrong: remaining only: Tempo long, Macro and "sends nothing" cases have no test (the TAPLIGHT cause is the live view for any release that stops earlier than its press, not only Smart Toggle; the user's S107 choice should cover all such paths); "about a millisecond" is true only for the scripted tap; one test (`a_boxs_own_last_run_shows_in_a_joined_tap`) passes only because of its data; the `once_each` doc does not name the two steps.
- Checked: FIXED are the half-second clock (`0e718d7ea`, "the quick tap's half second is the record's own time"; the PC reader was unsure), the QUICKTAP-3 map fragment (`957f7ed9b`), and PF8-TAPLIGHT itself (`520eb95fa`, merged by `b4eef1928`). The status line showing the release's time beside the press's outputs was not re-checked.
- Where: `lights.rs`, `lights/tests.rs`, `FlowEditor::live` in `flow_editor_window.rs`.
- Found by: CHECK-TAPLIGHT, RECHECK-QUICKTAP-3, CHECK-QUICKTAP-BUILD.
- Why deferred: remaining parts are test and doc gaps.
- Suggested fix: add the three tests; fix the doc and the data-dependent test.
- Effort (rough guess): 35 min.
- Touches: tests. Reported as: PC 19, 20, 21, MAP 7.

**DF-30 · Device Bindings page still costs time with many bindings**
- What's wrong: (a) `hover.rs box_element` scans the whole library with `normalize_uuid` per box (3 of 8 stack samples); (b) `flow_layout::lay_out` runs per binding; (c) `Paths::new` runs `loops_without_wait` for every row; (d) the page builds its rows three times per open; (e) the `paths` and `hover` JSON are cloned whole; (f) `bindings.add` rebuilds the rows about 5 times, so 50 adds on 500 bindings overrun the API batch's 30 s. ROWSPERF's first cut took 500 bindings from 778 to 533 ms.
- Where: `pf/trial2`: `native/crates/ui/src/binding_pages/control_layout/hover.rs:121`, `core/src/flow_layout.rs:178`, `core/src/flow/graph.rs:311`, `binding_summary/path.rs`.
- Found by: ROWS-PERF stack samples (PF8-ROWSPERF-REST).
- Why deferred: first cut shipped; the rest is design work.
- Suggested fix: one id index in `PictureSource`, loops once per view, rows built once, one rebuild per add.
- Effort (rough guess): 2 to 4 h.
- Touches: program. Reported as: MAP 8.

**DF-31 · A page build still makes a second `SummaryView`**
- What's wrong: `details_of` and `leaves_of` each make one.
- Where: Device Bindings page code (PF8-ROWSPERF-SUMMARYVIEW).
- Found by: ROWS-PERF-4.
- Why deferred: needs a page hook between the ask and the rows.
- Suggested fix: take the Output choices from the leaves `details_of` returns.
- Effort (rough guess): 45 min.
- Touches: program. Reported as: MAP 9.

**DF-32 · PF3 gate proof and test gaps**
- What's wrong: the old-code proof for the gate test is not in the log (`hardware_layout_gate_tests` should be run on `4dca3a7bc` and `202e7924a`). The grip test does not check the DropArea. `deviceChanged` is told twice on some `setDevice` calls.
- Where: `qml/ControlTree.qml:1137`.
- Found by: CHECK-PF3-GATE.
- Why deferred: the batch builder runs the proof; the DropArea check is a nit.
- Suggested fix: run the proof in the batch; add the DropArea check; tell once.
- Effort (rough guess): 20 min.
- Touches: tests. Reported as: PC 14.

**DF-33 · Setup panel word "Not bound" — FIXED**
- What was wrong: `FlowSetupPanel.qml:142` said "Not bound" where 16 S62 says "No actions"; no test guarded the panel label.
- FIXED: commit `1750e296f` ("Setup filter shown as No actions ... the two pending Not bound exceptions removed") and `a58c97880` (a test that the label is No actions), merged into trial 2 by `18861345f`; Help follows in `d5a971a7c`. Checked by `git log --all --grep`. The remaining "Not bound" in `qml/help/plugins.js:181` is a different filter (plugin commands), left alone. The PC reader's pf8-help2 section 4 line was not re-checked.
- Touches: program. Reported as: PC 23, BOX 31, MAP 6.

---

# Area 5: Converter (frozen by the user at 07:45: no more polishing; refuse rare cases and name them)

**DF-34 · The converter's step-3 words are `qsTr` literals in QML, not Rust constants**
- What's wrong: three step-3 texts sit in the QML (verify).
- Where: `qml/ConvertFilesWindow.qml:276/287/300`; target `convert_window.rs`, `convert_window_model.rs`.
- Found by: CHECK-PF-CONV.
- Why deferred: not verified; a words move.
- Suggested fix: constants in `convert_window.rs`, properties in `convert_window_model.rs`.
- Effort (rough guess): 25 min.
- Touches: program. Reported as: PC 17.

**DF-35 · Old-layout files marked 14, 15 or 16 sent through a History whole-profile Restore (verify)**
- What's wrong: Q3c found 90 cases that went to the converter and were mishandled. The 08:25 HP1 check says the file is now refused and named by the reader (fixed by V3 and V3b, probably). Not confirmed.
- Where: `bf/post-c` (V3), `history/restore.rs:33`, `converter/detect.rs:18`.
- Found by: Q3c.
- Why deferred: converter freeze.
- Suggested fix: confirm with the HP1 test.
- Effort (rough guess): 10 min.
- Touches: program. Reported as: BOX 1.

**DF-36 · H9: read-back rule, wording and pack check**
- What's wrong: (a) an old profile where one action is shared by a button input and an axis input could not be converted because the button/axis note counted as a failing warning; the lead's 07:45 decision (only repair/drop warnings fail) is the fix, confirm it landed in H9's -4 and marks commits (`post-c-h9.md:172`). (b) The sentence "The converted file can't be read: The profile can't be used: ..." says "can't" twice (`post-c-h9.md:389`); one shared sentence is needed from the lead. (c) A pack is checked with `read_zip`, not `load_python`, so a pack whose wires profile holds an action with no type may be refused late at import (unverified; add a probe test).
- Where: H9 converter read-back.
- Found by: H9 reports.
- Why deferred: converter freeze; text round.
- Suggested fix: confirm (a), shared sentence for (b), probe test for (c).
- Effort (rough guess): 5 min, 15 min and 20 min.
- Touches: program. Reported as: BOX 2, 4, 5.

**DF-37 · Value carries: leftovers after PF8-CHAIN-VALUE**
- What's wrong: the MAP reader lists PF8-CHAIN-VALUE fixed; the PC reader (last round, CHECK-CHAIN-REFUSE) found that `chain_decides` and `carry::carries` use different button flags so the "dead" Chain carry is not dead for `[Chain(Sensitivity), Map]` on a button. Commits `1ef552449` and `6f1ce9a86` exist ("a value changer in a Chain step carries to the actions after the Chain"); whether the flag mismatch is closed is not checked. The docs of `carry.rs`, `branched`, `carries` and `check.rs old_list` are stale. The reset note names only Map to vJoy. Double Tap, Smart Toggle and Hat Buttons passing the value to their lists are unchecked.
- Where: `pf8/convert`: `carry.rs`, `check.rs`.
- Found by: CHECK-CHAIN-REFUSE, CHECK-CONVERT-LEAK.
- Why deferred: converter freeze except refusals (a refusal is allowed).
- Suggested fix: refuse the case in question and name it; fix the docs.
- Effort (rough guess): 45 min.
- Touches: program. Reported as: PC 38.

**DF-38 · Known converter differences (documented, not to be fixed)**
- What's wrong: (a) when a Condition's test errors, neither branch runs, so a vJoy axis stays at its last value (PF8-CONDITION-ERROR, also a foreign release with no saved press sends nothing); (b) a release after a mode change for a press the container never saw is not delivered to the actions after a Condition or Chain (PF8-FOREIGN-RELEASE); (c) the converter refuses more files than the old behaviour strictly needs, and a Chain with a Response Curve, Merge Axis or Axis Sensitivity is refused and named (PF8-CHAIN-TOO-MANY-REFUSALS, decision Q11 a, `decisions.md:120`); (d) an old profile too-many-refusals nit stays a known gap.
- Where: `condition.rs`, `chain.rs`, refusal rules.
- Found by: CONVERT-LEAK, RECHECK-CONVERT-CHAIN, CHECK-CONVERT-LEAK.
- Why deferred: the user chose "use what we have, refuse rare cases, name them".
- Suggested fix: none; list for the user's batch.
- Effort (rough guess): none.
- Touches: records. Reported as: BOX 3, MAP 17, 18, 19.

**DF-39 · Converter bookkeeping: fixtures, OT-8 row, window and report words**
- What's wrong: `ui/backends/sensitivity/testdata/expected.json` was refused at checkpoint B for "a curve inside a Condition" and may convert at the fixture tool's next run. `converted_condition_run.rs` and `converter/tests/handed_on.rs` must be added to the OT-8 row in `claude/todo.md`. `ConvertFilesWindow.qml` `:185` heading and `:203` label wording (Q4 a, follow-up); the report should list every dropped element (job 55 note 1); ids should be made from the link (D-1 b); boxes should keep the old order (D-B2) — those three wait for the spec pass and would unfreeze the converter if coded.
- Where: `pf8/convert` fragment (BF-W1-12/13), `ConvertFilesWindow.qml`.
- Found by: the CONVERT-CHAIN work, LEAD-CHECK 00:50.
- Why deferred: converter freeze.
- Suggested fix: re-run the fixture tool; edit the OT-8 row; write the spec lines (20 min).
- Effort (rough guess): 10 min plus 20 min.
- Touches: records. Reported as: MAP 20, 21.

---

# Area 6: Library and flows (Stage 2, side branches)

**DF-40 · Action Library host and merge (mostly merged)**
- What's wrong: the PC reader says the store host is not wired; the MAP reader says LIBHOST is not merged. Checked: LIBHOST is merged (`0c4c4e3e1` merges `s2/a-libhost` into `s2/pc-qt-trial`) and the editor follows `Topic::ActionLibraryChanged` (`154c431a8`, merge seam). Still open: the rename NameTaken answer is only confirmed at the merge, stale line counts in `s2-b-libpanel.md`, the `FlowLibraryPanel.qml` merge-only lines in C-UI are not committed, and the rest of `s2/*` must merge into the main line (30 to 60 min plus a compile check).
- Where: `s2/b-libpanel`, `s2/b-libways`, `s2/pc-qt-trial`.
- Found by: STORE (S2-A-STORE-HOST), CHECK-LIBPANEL 1-3, C-UI.
- Why deferred: waits for the merge.
- Suggested fix: merge, then confirm the NameTaken answer.
- Effort (rough guess): 1 h at merge.
- Touches: program. Reported as: PC 40, MAP 24.

**DF-41 · Library panel names, words and merge-only lines**
- What's wrong: the panel's `deleteQuestion`, `deleteRow` and `menuJson` names are not agreed with LIBWIN (S2-B-PANEL-DELETE-NAME); the panel draws its own row and menu (TMP-1253, swapped for LIBWIN's at the B1 merge; no TMP entry yet per the PC reader); Edit Description with no description should put the cursor in the field (`actionLibrary.describe {row}`); the stand-in `test/qml/stand_ins/Gremlin/Backend/ActionLibrary.qml` goes at the merge. Words "Show:", "Level:" and the "(i) More in the Action Library" tooltip are not in the approved table; `flowEditor.library.select` text "Select a Plain Action" is wrong; `_editRefusal` calls `rename(row, "")` though each `menu_json` row already has its enabled flag; Plain kinds are built two ways with no comparison test; commit `155e137c3` builds only together with `ac07001b2`.
- Where: `s2/b-libpanel`, `qml/FlowLibraryPanel.qml`.
- Found by: CHECK-LIBPANEL (S2-B-PANEL-*).
- Why deferred: merge-only; words for the user.
- Suggested fix: apply at the B1 merge; the user approves the words.
- Effort (rough guess): 30 to 45 min plus 30 min.
- Touches: program. Reported as: PC 40, MAP 25, 26.

**DF-42 · Plain-action refusal words and the Help chapter's approval**
- What's wrong: a Plain action named in `actionLibrary.describe`, `.delete` or `.showInFolder` answers Rename's "A Plain action can't be renamed." (`action_library_window/runs.rs:25`, `PLAIN_OTHER`); only the API meets it. The Help chapter `qml/help/action_library.js` is words-table row B29 (UNSURE) and the Fits words row B4 (UNSURE); both need the user's yes before the B1 merge.
- Where: `s2/b-libpanel`, `s2/b-libways`.
- Found by: LIBCORE, CHECK-LIBWAYS.
- Why deferred: words wait for the lead or user.
- Suggested fix: set `PLAIN_OTHER` to new words (5 min); ask for B29 and B4.
- Effort (rough guess): 10 min after the answers.
- Touches: words. Reported as: MAP 27, 28.

**DF-43 · Make flows leftovers**
- What's wrong: (a) a flow keeps open end 1's stick only when it comes from a control; at the merge delete `stick_of` (`make_flow.rs:253`), take the cut's `first_end_stick` (in `094b530a0`), and flip `make_flow/tests.rs:~551` to `Some(STICK)` (MAKE-FLOWS-STICK needs the user's answer); (b) `make_cut` warns OSC's file is unreadable for any flow with `send-osc`, even with only a `reply` target: make `osc_targets_named` (`core/src/action_library/flow.rs:376`) public and check `osc_read.is_none() && !osc_targets_named(..).is_empty()` with a new test; (c) `flow_editor_host::install` gets `None` for the store until the Library's store is merged (TMP-1244/TMP-1252; `screens.rs`); (d) merge seams: `SavedFlow` literal needs `osc_inputs: Vec::new()`, `CutInput` needs `osc_inputs`, three one-line `box_values: &[]` literals in `ui convert_window/tests.rs`, `app monitor_tap.rs` and `app test_mode/screens.rs`; (e) panel parts waiting for other groups: Mine heading menu rows "Save as Flow..." and "Import Flow...", `GflowDrop`, `libraryPanel.selectKey`, `FlowFileBoxes`, `FlowSelectionDrag`; E2E parts follow after they merge. "That flow can't be saved: its stick id isn't a device id." is the lead's call for the user's words list.
- Where: `s2/c-ui`.
- Found by: C-UI, CHECK-C-UI-2/3.
- Why deferred: merge-only.
- Suggested fix: apply at the merge.
- Effort (rough guess): 20 + 20 + 5 + 10 min, and 1 to 2 h for (e).
- Touches: program. Reported as: PC 41, MAP 29 to 34.

**DF-44 · LIBWAYS S155 test and TMP-1250**
- What's wrong: `test_fits_starts_as_the_editors_shown_control_and_is_not_kept` can pass on wrong code if the list has not filled (needs a positive wait before `gone()`). The fragment lacks S152/S155 tags. TMP-1250 stays open until `WindowActionLibrary.qml` lands and its row may conflict with TMP-1244. S2-PC-QT-TRIAL-1 added positive waits and a Fits "Plain actions" wait that is unverified against a built window.
- Where: `s2/b-libways`.
- Found by: RECHECK-LIBWAYS, S2-PC-QT-TRIAL-1.
- Why deferred: merge-only.
- Suggested fix: add the wait; add tags; verify in a built window.
- Effort (rough guess): 20 min.
- Touches: tests. Reported as: PC 42, MAP 28.

**DF-45 · Core stack review nits (rv-s2)**
- What's wrong: N1: `<stick>` is written even when no box tests that stick. N2: hand-put folder files are never normalized. N3: a rewrite drops unknown parts of a hand-put file. N4: Move when folders differ only in capitals (`move_with.rs:32`). N8: the panel's Use row on a flow answers "No Plain action is named..." until D2. N9: C-CUT's "reply" mutation was never re-run. N7A, N7C: `make_modes_for_insert` outside a capture, created OSC targets keeping the source id, and "Default" with two owners (`plan.rs:31`, `flow_insert.rs:25`). N7B (`LibraryBefore.qml`, a doubled "(not on this PC)") went to D-EDIT and is unconfirmed fixed. The six should-fixes were fixed (`decisions.md` 08:46); fragments in `s2-fix-rv.md`.
- Where: files named.
- Found by: `review-s2-core-stack.md`.
- Why deferred: nits for the docs pass.
- Suggested fix: normalize at read, one constant, a `qobject_cast`.
- Effort (rough guess): 1 h.
- Touches: program. Reported as: BOX 17.

**DF-46 · D-EDIT and D-OWNERS: not done by design**
- What's wrong: Insert > Flow... menu (waiting for the Built-in/Mine/Imported groups); the Setup-tree drag and row drop (gap `S2-D-EDIT-SETUP-DRAG`); the `FlowInsertWorld` install (D-OWNERS built it); live drag checks that cannot run off-screen; the action text "Connect a Control" (a draft). D-OWNERS: a Redo pressed on a binding page only logs a note (the pagenote job at 10:30 is meant to fix it); the insert world is never uninstalled at quit; OSC input Create from a flow row waited on s2fix's rows, which have since landed, so re-check it.
- Where: `findings/s2-d-edit.md`, `findings/s2-d-owners.md`.
- Found by: the D-EDIT and D-OWNERS writers.
- Why deferred: depends on other groups.
- Suggested fix: re-check after the merges.
- Effort (rough guess): not estimated.
- Touches: program. Reported as: BOX 20, 21.

**DF-47 · Starter flows: behaviour tests and pictures**
- What's wrong: S2-E-BEHAVIOUR: no engine or control-API behaviour test (Hold to repeat, Throttle detents). The pictures step (`pictures/starter_flows.py`, nine pictures, picture 11's redraw) is the lead's. Whether the writers applied E-WORDS-CHECK's fixes: FIXED, checked: `7d85293f3` applied the PC's writing-guide fixes in eight built-in flows and `a80acf5d3` makes `test_writing_guide_text` check the flows' texts. The PC reader's "verify" is answered.
- Where: `findings/s2-e-core.md`.
- Found by: E-WORDS-CHECK, E core.
- Why deferred: behaviour tests not written.
- Suggested fix: write the behaviour tests.
- Effort (rough guess): about 2 h (no timing data).
- Touches: tests. Reported as: PC 46, BOX 22.

---

# Area 7: Stage 2 in-place editing

**DF-48 · Edit-in-place contract: open points O5 to O8 and corrections**
- What's wrong: EDIT-CONTRACT-3 still has O5 to O8 open: the words when a shared item is gone while its value is open; what contract G drops; the gates contract's E-1/E-2/E-3 corrections; `InputBehavior.qml` has no other owner. CHECK-EDIT-CONTRACT-3 should-fix: the out point must stay at `BOX.h / 2` on a taller control box (`flow_hit.js outPoints`); the QML test path `qml/tests/` is wrong. The EDIT-* writers at 10:32 may have covered some (verify).
- Where: the contract in `claude/plans`; `flow_hit.js`.
- Found by: EDIT-CONTRACT-3, CHECK-EDIT-CONTRACT-3.
- Why deferred: not verified.
- Suggested fix: check each point against `s2/edit-*` branches, then close or fix.
- Effort (rough guess): 45 min.
- Touches: program. Reported as: PC 43.

**DF-49 · Gone-item words are copied in the shared edit core**
- What's wrong: the copied "not Found" sentences stay for this batch by the lead's 10:23 call (O5).
- Where: core `flow_insert/shared_edit.rs`.
- Found by: EDIT-SHARED-CORE.
- Why deferred: lead's call.
- Suggested fix: one owner per sentence after the merge.
- Effort (rough guess): 20 min.
- Touches: program. Reported as: BOX 18.

**DF-50 · EDIT-DECL labels and step units are drafts**
- What's wrong: 15 labels have no word in their form (change-mode "Change type", condition "Conditions", map-to-vjoy "Output", pause-resume "Operation"); they go to the user's words list. Tempo and Double Tap step stays 0.05 s (the form's own), not the lead's 0.01 s, because the pin test follows the form; waits for the user.
- Where: `findings/s2-edit-decl.md`.
- Found by: EDIT-DECL.
- Why deferred: the user's words.
- Suggested fix: user decides; then change the labels or the step.
- Effort (rough guess): 5 min either way.
- Touches: words. Reported as: BOX 19.

---

# Area 8: Stage 2 central box and gates

**DF-51 · Gates contract: Claim gate height and place rules disagree**
- What's wrong: for an Xbox-only path inside a group the Claim gate's height rule and its place rule disagree. S109's "which turns red" is credited to the user but is the lead's call L8. CHECK-GATES-CONTRACT also wanted `tst_flow_lane_words.qml` and `hover.rs:156` added (GATES-CONTRACT-2 may have; verify).
- Where: the gates contract.
- Found by: CHECK-GATES-CONTRACT.
- Why deferred: not confirmed.
- Suggested fix: pick one rule; fix the credit; add the two files.
- Effort (rough guess): 20 min.
- Touches: program. Reported as: PC 44.

**DF-52 · `GateKind` has two homes**
- What's wrong: `GateKind` lives in `central.rs` and in GATES-LAYOUT; GATES-TEXT's copy goes at the merge, and a MERGE-ONLY line at `hover.rs:156` is needed. All gate words are drafts for the words round. GATES-LAYOUT waits for the user's answers on the Pause column and point placement (answered 10:23).
- Where: `s2/gates-qml`, `findings/s2-gates-text.md`.
- Found by: GATES-TEXT.
- Why deferred: merge-only.
- Suggested fix: drop one copy at the merge; apply the 10:23 answers.
- Effort (rough guess): not estimated.
- Touches: program. Reported as: BOX 24.

**DF-53 · Central-box ideas (parked by the user at 09:40: "maybe later")**
- What's wrong: nothing; Stage 3 ideas. One place fits well (Health's Why panel for "Used twice", `core/health.rs:955`, `DialogHealth.qml:541-600`); four more could fit with catches (a shared output box, the inherited-lane chip numbering, OSC "used by", `chart.rs:726-775`). Rough guesses: 60 to 90 min for the Why panel, 3 to 4 h for the shared output box, 30 to 45 min for the chip numbering, 60 min for OSC "used by" (all guesses, no timing data). Raise only when the user returns to it.
- Where: `claude/audits/2026-12-24-central-box-more-places.md` (to-do 260).
- Found by: JUDGE-CENTRAL.
- Why deferred: parked.
- Suggested fix: none now.
- Effort (rough guess): as above.
- Touches: records. Reported as: PC 47, MAP 39.

**DF-54 · Live axis values on lines (not now)**
- What's wrong: nothing; a feature. Proposal AX-1/AX-2; the user said "not now" at about 10:30; it is in the new-features batch (to-do 261) and built only on the user's word.
- Where: the Binding Flow Editor's lights.
- Found by: the user's proposal.
- Why deferred: the user's word.
- Suggested fix: none until asked.
- Effort (rough guess): 20 to 40 min (the to-do's own guess).
- Touches: program. Reported as: MAP 40.

**DF-84 · One line bends when a Claim gate is pushed down and the device also has an Xbox-only path**
- What's wrong: with the shared (central) gate layout, a Claim gate pushed down below its row while the same device also has an Xbox-only path leaves that path's line bending round the moved gate; the line is not routed round it. Known gap, not fixed.
- Where: box GATES-LAYOUT, branch `s2/gates-layout` (`9bc4d1ec2`), `core/flow_layout/central.rs`.
- Found by: GATES-LAYOUT (a known gap in its report).
- Why deferred: known gap, waits for the fixing session.
- Suggested fix: route the Xbox-only path's line round the moved gate.
- Effort (rough guess): 10 to 20 min (no timing data).
- Touches: program. Reported as: BOX.

---

# Area 9: Program internals (tray, threads, registry, texts)

**DF-55 · Tray: locks, wording and the audit**
- What's wrong: `tray_trayed` read the tray without `TRAY_GATE` (`tray_host.rs`). Checked: the flags other threads read became atomics (`77c147776` TRAY-RACE, `4a017444d` TRAY-READER); on `pf8/tray` `tray_trayed` is a plain read of `system_tray_get(tray, "trayed")`, and `TRAY_GATE` guards other entries (lines 89, 109, 578). Also fixed: the busy answer (`edc39c2b7`, user's 2a), the `TrayBusy` comment and the test count (`781d2429c`), merged by `649c41ed1`. Still open: the user's answer 2a ("a busy tray answers busy") is not on page 13 (S153 or section 12); many control API calls run off the Qt thread and were not audited for `RefCell` use in `gremlin_ui`; a `RefCell already borrowed` panic at `system_tray.rs:293` appeared in a baseline run with no proof it can occur now.
- Where: `tray_host.rs:33,104`; `pf8-xthread.md`.
- Found by: CHECK-TRAY-DIAG, CHECK-XTHREAD-3, Q2.
- Why deferred: the audit is large.
- Suggested fix: add the statement to page 13; audit off-thread `RefCell` use.
- Effort (rough guess): 30 min for the page and tray; the audit not estimated.
- Touches: program. Reported as: PC 27, MAP, BOX 29.

**DF-56 · Process-wide statics in `app/`: `scripts.rs ACTIVE` and others**
- What's wrong: `ACTIVE` has no lock, so two Runs building in one process cross script callbacks (tests only; the shipped program has one engine; relflake). Approved: a bounded build-turn guard with a refusal on timeout and a 3-Runs test, plus a Sonnet check. The lead also asked for a list of other set-and-cleared statics in `app/` (`decisions.md` 10:14); not done. plugflake (plugin_host enable-refused) and pipeflake (`test_pipe_wire` nan/infinity) were running and pass alone.
- Where: `app/src/scripts.rs`.
- Found by: relflake.
- Why deferred: in progress.
- Suggested fix: the guard, then the statics list.
- Effort (rough guess): 1 h for the guard, about 20 min for the list.
- Touches: tests. Reported as: MAP 23, BOX 26.

**DF-57 · Test registry is opt-in and order-dependent**
- What's wrong: tests that read action kinds (`start_steps` about 6, `trace_targets` and others) panic when run alone ("The action kinds were read before they were installed"); SF6: a forgotten test sees an empty table; `after/registry` also panics in 6 ui tests (`device_map_pairing` card_tests x3, `profile_qml_model` x2); saved golden answers recorded while the table was empty may change; the `api_save` dispatch is not in `main_only` (API-SAVE-4 "Not done"). A shared test init exists (done); a core loud failure on an empty table is a follow-up gap for the user.
- Where: `after/*` branches; shared test helpers.
- Found by: AFTER-REGISTRY-1, REVIEW-AFTER-REGISTRY, AFTER-QT, CHECK-API-SAVE-3.
- Why deferred: for when the branches merge.
- Suggested fix: put the install in the shared helpers; the batch build then runs each test with `--exact`.
- Effort (rough guess): the report's 15 to 25 min with 4 at once was a guess with no timing data; the loud failure about 1 h.
- Touches: tests. Reported as: PC 31, MAP 35, 42(b), BOX 14.

**DF-58 · A box that cannot be read shows a fixed text; one describe per kind**
- What's wrong: the kinds' `WriteHook` should return `Result<Element, String>` so the reason is named (for example "A property named 'button-inverted' is missing"; to-do 257). The four per-kind word lists (chart line, row chips, summary) become one describe per box kind; 12 kinds with no line need new words that the user must approve (to-do 256).
- Where: every kind's registration; `after/describe`.
- Found by: the lead's notes.
- Why deferred: after Stage 1.
- Suggested fix: as stated.
- Effort (rough guess): 1 to 2 h and 30 to 60 min (the to-do's own guesses).
- Touches: program. Reported as: MAP 36, 37.

**DF-59 · Running text: last copies and a Spec line**
- What's wrong: `sensitivity_window/texts.rs:34` has its own "The profile is running." instead of `PROFILE_RUNNING`. Commit `8a5d8a923`'s Spec line lacks 16 S204, 08 S100 and the 13 refusal refs.
- Where: `sensitivity_window/texts.rs`.
- Found by: RECHECK-TEXT-FIX-3.
- Why deferred: small.
- Suggested fix: use the constant; note the refs on the page.
- Effort (rough guess): 10 min.
- Touches: program. Reported as: PC 26.

**DF-60 · FilePicker falls back to the real Documents folder in a test copy; ZIPFENCE spec tags**
- What's wrong: `qml/FilePicker.qml:91` uses the real Documents folder in a test copy. ZIPFENCE's spec text on 13 S137 and 16 S283 lacks an approval tag and its section 11 test lists are not updated (ZIPFENCE was merged: `a72fe4f8c`; the tag part was not re-checked). The quick-tap safety question (refuse a zip outside the test home in test mode) waited for the user at 03:33.
- Where: `qml/FilePicker.qml:91`; pages 13 and 16.
- Found by: PF2-LC-1, CHECK-ZIPFENCE (round 1 only).
- Why deferred: not re-checked.
- Suggested fix: use the test home; add tags and test names.
- Effort (rough guess): 15 min.
- Touches: program. Reported as: PC 18, MAP 42(a).

---

**DF-85 · Three more process-wide statics are set and cleared around a Run with no turn guard**

- What's wrong: scripts::activate now takes a build turn (the box's relflake fix, bf/c-relflake e82f9912b), but three other process-wide statics follow the same set-then-clear pattern with no guard: RUNNING (native/crates/scripting/src/services.rs:149, set at app scripts.rs:292, cleared at :82), RUN_SAVED_PATH (scripting/src/lib.rs:1180, restored at scripts.rs:85) and action_state::clear() (app test_mode/engine_run.rs:44, :119). With one engine and one Run at a time (the shipped program) they never clash; two Runs starting together in one process (tests) could.
- Where: the files above; found by the box's relflake (findings\relflake.md, 2026-12-24 ~10:55).
- Why deferred: unreachable in the shipped program; a test-only hazard.
- Suggested fix: put each under the same build turn as ACTIVE (one guard owns all four), with a test that starts several Runs together.
- Effort: rough guess 15-30 min (no timing data).

**DF-86 · The scripts' Python stub names a Logical Device control its own way**

- What's wrong: native/crates/scripting/src/stubs/logical_device.py:74 builds a control's name from `_WORD[..].capitalize()`, a second owner of the control word. The Rust side now has one owner, InputType::control_word() in core/src/event.rs (the box's V2e, post-c-v2e 62bdc0d4f). For the four kinds a Logical Device file can't hold today, the stub would give code spellings such as "Virtual_button".
- Where: scripting/src/stubs/logical_device.py:74; found by the box at V2e (findings\post-c-v2e.md, 2026-12-24 ~11:12).
- Why deferred: unreachable today (a Logical Device file accepts only axis, button and hat).
- Suggested fix: the stub reads the words the Rust side exports (one owner), with a test over every kind.
- Effort: rough guess 10-20 min (no timing data).

**DF-87 · The Redo note can go stale in two places**

- What's wrong: (1) the Binding Flow Editor doesn't drop a stale note before its own Redo (the four binding pages do), so a note left by a control-API change could show after the editor's next Redo; that was so before the box's page-note change. (2) A change from another window (on_external / on_reloaded) doesn't clear a binding page's note; it stays until that page's next change or a profile switch.
- Where: ui binding_pages/control_layout/ (ControlLayout) and the editor's Redo path; found by the box's check of s2/page-note d0dda95de (findings\s2-page-note-check.md, 2026-12-24 ~11:30).
- Why deferred: minor, a note line only; not a show-stopper.
- Suggested fix: the editor takes the note before its Redo as the pages do; on_external and on_reloaded clear the page's note.
- Effort: rough guess 10-20 min (no timing data).

# Area 10: Tests and guards

**DF-61 · Merge-time reds and stale tags**
- What's wrong: 18 test tags on 16:1295/1296 and 05:961 stay red in `test_spec_test_tags` until `bf/guards` and `bf/remove` merge (the stale tag at 16:1275 comes with `pf8/guards`). The 22 `[test-gap]` tags then need re-naming.
- Where: pages 16 and 05; `test_spec_test_tags`.
- Found by: CHECK-DOCS-END, CHECK-GUARDS.
- Why deferred: waits for another piece.
- Suggested fix: merge those two branches first, then re-name the tags.
- Effort (rough guess): 20 min.
- Touches: tests. Reported as: PC 4, BOX 28.

**DF-62 · Library order test can flake**
- What's wrong: the Fits order test reads `library_json` twice and another test can install a backend between the reads. Map-currency items (16 S156, 05 S6, section 11 names) may also be open.
- Where: `flow_editor_window/tests_library.rs:39-44`.
- Found by: CHECK-LC2.
- Why deferred: small chance.
- Suggested fix: pin the backend or retry on change. See DF-64 for the shared cause.
- Effort (rough guess): 15 min.
- Touches: tests. Reported as: PC 16.

**DF-63 · Tray flake test counts steps, not time**
- What's wrong: the waits count steps instead of using `gremlin_core::clock::program()`. If the reader panics the main loop runs all 20,000 steps and the parent kills the child with "ran over 2 minutes", hiding the assertion.
- Where: `tests.rs:391-403`.
- Found by: CHECK-TRAY-FLAKE.
- Why deferred: small.
- Suggested fix: a 30 s clock deadline plus `!reader.is_finished()`.
- Effort (rough guess): 15 min.
- Touches: tests. Reported as: PC 28.

**DF-64 · Other load flakes and overlap of backends**
- What's wrong: `gripes1::a_script_gets_the_release_after_a_mode_change_once` (`post-c-display.md:152`) and `screen_saver::disabler::...one_second_try` (`post-c-combined.md:256`) are load flakes that pass alone (sturdier wait, about 15 min each). D9: the flow editor tests can overlap an installed host backend in a parallel run, about 900 tests apart (one lock around everything that reads `installed()`, about 30 min). `map_store ...saves_during_reads...` hangs only under Wine (list as Wine-only). The History flush flake is in DF-1.
- Where: as named.
- Found by: DISPLAY and combined re-runs, `cdiag-d9.md`.
- Why deferred: pass alone.
- Suggested fix: as stated.
- Effort (rough guess): about 1 h.
- Touches: tests. Reported as: BOX 13, 23, 26.

**DF-65 · 24 other ui lib tests fail on trial 2; 4 `expect_used` clippy errors**
- What's wrong: including `every_call_of_the_python_backend_gives_the_same_answer` and `system_tray::tests::another_thread_reads_the_tray...`. Nobody traced whether they come from trial 2 or from a shared target folder. AFTER-QT lists 14 ui failures that fail on the base too, and 4 `clippy::expect_used` errors in `hardware_layout_gate_tests.rs:146,147,157,166` (base `4dca3a7bc`, shared by the `after/*` branches).
- Where: `hardware_layout_gate_tests.rs`.
- Found by: CHECK-HIST-FLAKE, AFTER-QT.
- Why deferred: needs tracing.
- Suggested fix: trace before the batch build; add `#[allow]` or `unwrap_or_else`.
- Effort (rough guess): about 1 h.
- Touches: tests. Reported as: PC 30, MAP 35.

**DF-66 · Behaviour reds from the Q1b and fx13 runs**
- What's wrong: four tests save screenshots to `E:/RustBuild/tmp`, which does not exist in the VM (PC-only); `test_vjoy_viewer_complaint.py:51` has the same kind of path; two load flakes (test_editor_gap_fix, test_share_devices); `test_binding_rows::test_the_row_menu_follows_s132` fails with `'Clear Name' is not in list` (ROWS-QML, PICCMP-S1-TRIAL L1); three `test_binding_flow` reds (see DF-20).
- Where: `findings/fx13.md:60`, `findings/q1b-suites.md`.
- Found by: Q1b, fx13.
- Why deferred: PC-only or unknown.
- Suggested fix: make the path fall back; re-run others.
- Effort (rough guess): 10 min for the path; the rest unknown.
- Touches: tests. Reported as: BOX 27.

**DF-67 · Q1b leftovers**
- What's wrong: `test_control_api_reference` (3 tests): the reference list is stale (run `tools/control_api_reference.py --refresh`, 5 min). `test_row_lookup` (`ActionNode.qml:116` compares lower-cased names): REMOVE comes in with batch 13. `test_temporary_code` fails at the J3 gate while TMP-1243 and TMP-1244 are open (TMP-1244's trigger is to-do 259). One unreproduced "program stopped answering" at `tray.set` in the full suite (passes alone); re-run on the final deploy.
- Where: as named.
- Found by: Q1b.
- Why deferred: waits for the batch.
- Suggested fix: as stated.
- Effort (rough guess): 5 min plus waiting.
- Touches: tests. Reported as: BOX 28.

**DF-68 · Golden test red on this base; TMP-1244 fake undo**
- What's wrong: `profile_host::tests::every_scenario_matches_the_python_record` (`new_edit_save_load` step 5, the recovery copy's `xml_sha1`) is red on the base; the regenerated `expected.json` is in `e148afe75` (cfix-gi), which the merger takes (10 min). The binding pages' tests run over a fake backend whose FakeUndo copies 16 S91's mode-delete rule; replace it with the real `ProfileModel`, then remove TMP-1244 and its row in `claude/plans/rust-port-temporary-code.md` (blocks the J3 gate together with TMP-1243; to-do 259; 1 to 2 h, no timing data).
- Where: `profile_host::tests`; binding page tests.
- Found by: F8, API-SAVE-5.
- Why deferred: not this branch's; lead's note.
- Suggested fix: as stated.
- Effort (rough guess): 10 min and 1 to 2 h.
- Touches: tests. Reported as: MAP 15, 38.

**DF-69 · Speed flags from the Q2 run**
- What's wrong: the Device Bindings page opens 1.67 times slower on deploy-c than on deploy-967 (first open 1213 against 726 ms, 500 bindings); press latency p90 is 1.11 times (a 0.03 ms difference). No fix assigned.
- Where: Device Bindings page.
- Found by: Q2.
- Why deferred: no owner; may relate to DF-30.
- Suggested fix: diagnose (no timing data for diagnosis jobs); DF-30 is the likely owner.
- Effort (rough guess): unknown.
- Touches: program. Reported as: BOX 29.

**DF-70 · maxis re-runs wait on the lead's word**
- What's wrong: the one-of-two-converted-actions test gap was only in `test_merge_axis`, which is fixed (c-maxis `3bdf65897`). The final-deploy re-runs wait.
- Where: `test_merge_axis`.
- Found by: maxis scan.
- Why deferred: the lead's word.
- Suggested fix: re-run on the final deploy.
- Effort (rough guess): not estimated.
- Touches: tests. Reported as: BOX 30.

**DF-71 · Dry-run compare can pass a silent drop**
- What's wrong: a file marked "SAME (includes rules not on page 16)" still exits 0. `stage1-dryrun-compare.py` line 905 and `stage1-dryrun.ps1` are not in `pf/trial2`'s tree (they may be scratch tools; not found). Verify against DRYRUN-FIX-3 and DRYRUN-FIX-4 (not read).
- Where: `stage1-dryrun-compare.py:905`, `stage1-dryrun.ps1`.
- Found by: RECHECK-DRYRUN-2.
- Why deferred: can be fixed after the run.
- Suggested fix: return code 2 and map it in the .ps1.
- Effort (rough guess): 15 min.
- Touches: tools. Reported as: PC 10.

**DF-72 · Small test and file nits**
- What's wrong: FILE-SPLIT lost one doc comment line (`E:/RustBuild/wt/pf8-filesizes`, 2 min). CHECK-GUARDS: `scanner.rs:346` has a comment that the reader could not read (truncated); an `INTERNALERROR` from `stall_watch.TestStalled` prints at teardown. ROWS-PERF report nits: the round 4 entry omits that `the_rows_step_covers_the_output_choices_leaves` also fails to compile on `3077d2ab6`; line numbers and test names (10 min).
- Where: as named.
- Found by: CHECK-FILE-SPLIT, CHECK-GUARDS, CHECK-ROWS-PERF-5.
- Why deferred: nits.
- Suggested fix: restore the line; fix the report.
- Effort (rough guess): 15 min.
- Touches: records. Reported as: PC 48, 49, 34.

---

# Area 11: Spec and map records

**DF-73 · Five small tag errors in the spec text**
- What's wrong: page 16 "Lead's calls" says "08 S41" (should be 08 S38); 08 S38 has the new sentence in the middle so "(not built yet)" is followed by "(built ...)"; 16 S324 cites BF-G41 (should be BF-G42); the README open total reads 186 (should be 188); the "action editor" list at about 16:1419 has two wrong entries.
- Where: pages 08 and 16, README.
- Found by: CHECK-SPEC-PASS-5, CHECK-SPEC-PASS-3.
- Why deferred: docs-pass nits.
- Suggested fix: edit in the docs pass.
- Effort (rough guess): 15 min.
- Touches: records. Reported as: PC 5.

**DF-74 · Docs-merge leftovers and spec-pass-4 nits**
- What's wrong: 04 S46 reads as built but is not (no "not built yet" marker). Test names in `test_spec_test_tags` that `pf/trial2` lacks are old, from MAP-W2. Glossary row 293 "Zoom to Fit" is tagged as a proposal but the user approved it (16 S101). 16 S181 "only" is ambiguous (also: it hides the "connections to boxes you didn't select" line when there are no open ends).
- Where: pages 04, 16, glossary.
- Found by: RECHECK-DOCS-2, RECHECK-SPEC-S2-3, RECHECK-SPEC-S2-2.
- Why deferred: docs.
- Suggested fix: edit in the docs pass.
- Effort (rough guess): 15 min.
- Touches: records. Reported as: PC 7, 8, 45.

**DF-75 · Map fragment tool and CLAUDE.md rule 6**
- What's wrong: `tools/apply_map_fragments.py` accepts a leading `#` after 1 to 3 spaces, crashes on UTF-16 input and gives a vague error on a partial write; an invalid `page: 04 / section: 12` block may make it refuse every fragment. `.claude/CLAUDE.md` rule 6 still says "update pages before each commit". The fragments README claims the guard counts fragments but it reads only the pages; the box found the tool not on its tree (`cfix-gq.md:95`, `s2-e-core.md:177`). The glossary rows for the Stage 2 words go to the PC's docs pass (`decisions.md` 07:13).
- Where: `tools/apply_map_fragments.py`, `.claude/CLAUDE.md`, the fragments README.
- Found by: RECHECK-MAP-FRAG.
- Why deferred: nits and the lead's file.
- Suggested fix: tighten `_parse`; reword rule 6 for fragments; correct the README or add the tool.
- Effort (rough guess): about 25 min plus 10 min.
- Touches: records. Reported as: PC 9, BOX 33.

**DF-76 · Spec edits waiting for the next spec pass**
- What's wrong: (a) 06 S191/S193 and 16 S309: a hold's source is the box plus the binding start. (b) 06 S30 and section 12: Stop fires its timers in rounds, at most 16. (c) 16 S87: an open settings dialog follows a mode rename and its Undo. (d) 13 S71: `actions.types` keys are `type` and `settings`. (e) 08 S98: a Macro's vJoy steps count. (f) 16 S5/S26: walks stop at an unknown box. (g) 13 S125/S170: which ids take saved places and which take drawn points. (h) 10 S79: a curve box is always kept apart. (i) the converter lines in DF-39. The spec question "should `wait.idle` cover worker jobs?" (queue.md 08:24) was answered "Not now".
- Where: `claude/program-map/` pages.
- Found by: the wave checks.
- Why deferred: waits for the next spec pass.
- Suggested fix: write the statements.
- Effort (rough guess): 1 to 2 h (no timing data).
- Touches: records. Reported as: MAP 41, BOX 32.

**DF-77 · Stage 2 spec pages with words that need correcting**
- What's wrong: 16 S157 should say "Action Library"; 13 S179, 16 S210 and row 9 say "A built-in flow is part of the program..."; 16 S263 "overwrite each other"; 16 S320 "receive". 13 S177 and 16 S204 have draft words written as approved. The 13 S177 contradiction and the Before box ids may be open after round 3 (verify).
- Where: pages 13 and 16.
- Found by: RECHECK-SPEC-S2-2.
- Why deferred: docs pass.
- Suggested fix: edit the pages; mark drafts.
- Effort (rough guess): 25 min.
- Touches: records. Reported as: PC 45.

**DF-78 · Stage 1 gaps still listed on the lead's notes**
- What's wrong: (b)/(c) a core loud failure on an empty test table (follow-up gap for the user, see DF-57); (e) a mode test is not yet a "use" of its modes in Who uses what (needs a role). Other items from that list are in DF-11, DF-7, DF-60.
- Where: page 08 section 10.
- Found by: lead notes L 03:59 and "GAP".
- Why deferred: the user's list or the map merge.
- Suggested fix: raise with the user.
- Effort (rough guess): about 1 h for (c); 15 min for (e).
- Touches: records. Reported as: MAP 42.

**DF-79 · Review text nits and contract-check nits**
- What's wrong: rv4-N4: V3's findings and commit `1c3557de3` say HP1 "opens" but the code refuses it; rv4-N5: two sentences have no recorded OK in `decisions.md` ("This also changed the actions of <controls>." and P1's singular "1 of the 2 actions..."); the lead decided "N5 no action" at 09:10. CHECK-EDIT-CONTRACT-3 and CHECK-GATES-CONTRACT-2 nits (for example glossary row 152, the 3.3 example heights of 192 and 246) wait for the docs pass; the check files were not found.
- Where: commit messages, contracts.
- Found by: rv4 review, contract checks.
- Why deferred: docs pass.
- Suggested fix: correct or note the commit message.
- Effort (rough guess): 10 min.
- Touches: records. Reported as: BOX 12, 25.

**DF-80 · What's New draft: a code span inside bold**
- What's wrong: the Mode gate line in `release-notes/DRAFT-next.md` (line 65) puts a code span inside bold. The in-app renderer shows it as a literal `**...Pause**`.
- Where: `release-notes/DRAFT-next.md:65`.
- Found by: CHECK-BEH-3.
- Why deferred: small.
- Suggested fix: write `**active (inherited by** `<child>`**)**`.
- Effort (rough guess): 5 min.
- Touches: records. Reported as: PC 24.

---

# Area 12: Help and words

**DF-81 · Glossary wording: "settings dialog" and "settings editor" remain**
- What's wrong: about 45 "settings dialog" and 15 "settings editor" mentions remain. 16 S83, the 16 section 4 row and glossary row 299 should say "box settings window". Row 256's ban on "action editor" breaks four approved sentences: 16 S53, S87, 05 S194 and S29 (a lead's call, ask the user).
- Where: pages 01, 04, 05, 13 and 16.
- Found by: RECHECK-GLOSSARY-OK.
- Why deferred: docs pass; the row 256 part is a lead's call.
- Suggested fix: rename the mentions; ask about row 256.
- Effort (rough guess): about 30 min plus a question.
- Touches: words. Reported as: PC 6.

**DF-82 · Side-panel Find box placeholder and two converter words**
- What's wrong: `qml/FlowLibraryPanel.qml:106` placeholder differs from the spec's quoted text (one ellipsis character against three dots). The converter's "a device file on your desktop" against picture 13's "a Device Pack", and "round deadzone" on Dual Axis Deadzone.
- Where: `qml/FlowLibraryPanel.qml:106`.
- Found by: picture compare of trial build 3 (PF8-LF-1).
- Why deferred: a words-list item.
- Suggested fix: the user picks the words; one text pass.
- Effort (rough guess): 10 min.
- Touches: words. Reported as: MAP 5.

**DF-83 · The user's words list: drafts waiting for approval**
- What's wrong: all drafts, waiting for the user: P1 singular wording; the "Added to the Logical Device" sentence for a damaged file; W3f's "stays in the profile" sentence; draft words from D-EDIT W1 to W4; the Macro one-box 04 pick; "That flow can't be saved: its stick id isn't a device id." (DF-43). The Plain-action sentence has since been approved. The words round list is `f205a6977` (92 rows, W1 to W92; W14, W15, W87 next round).
- Where: `decisions.md`, the words list.
- Found by: the writers of the batches above.
- Why deferred: the user's word.
- Suggested fix: the user reviews the words round list.
- Effort (rough guess): the user's time.
- Touches: words. Reported as: BOX 32, MAP 34.
