SPECMERGE-C check of pf9/t9spec (started 18:49, ended 19:01 by the PC clock)

This was a read-only check. I made no edits or commits, ran no cargo and pushed nothing. This step does not draw the user's four picture differences. I recomputed both merges with `git merge-tree --write-tree`, compared every changed line and word against each merge's base and both sides, scripted the S-id and Q-id checks per page, and re-ran the guard tests.

Out of 22 items, 5 failed: 3, 9, 11, 13 and 17. Item 17 is a wrong count in the README. Item 11 is spec text that still contradicts a later user decision.

1. **Head and branches: ok true.**
   - Where: pf9/t9spec at 0d5a39855, worktree E:/RustBuild/wt/pf9-t9spec, tree clean.
   - The merges took the current tips: spec/pass6 f656dbf2e and spec/stage2-answers 7fc451190.

2. **Conflicted files: ok true.**
   - Merge 1 had 8 files: 01, 04, 05, 06, 08, 13, 16 and README.
   - Merge 2 had 7 files: 04, 05, 08, 13, 16, README and qml/help/tools.js.
   - Both lists match the report.

3. **Hunk counts in the report and in merge 2's message: ok false.**
   - Where: the SPECMERGE report, and commit a19a035ff ("7 files, 28 hunks").
   - Merge 1 has 34 hunks: 01:2, 04:3, 05:3, 06:2, 08:2, 13:7, 16:14, README:1. The commit's 34 is right; the report's "39, commit says 34 by mistake" is wrong.
   - Merge 2 has 24 hunks: 04:1, 05:2, 08:1, 13:7, 16:10, README:2, tools.js:1.
   - Fix: write merge 1 = 34 and merge 2 = 24 in the records and the timings row. Leave the commits as they are.
   - Also noted: the shared repo has `rerere.enabled` and `rerere.autoupdate` set to true. Its rr-cache has 96 entries, some written at 18:43. Any redo of these merges will replay SPECMERGE's resolutions on its own, including the S70/S72 merge-note text.

4. **S-id and Q-id check: ok true.**
   - Every S id defined in section 8 on 820fbc777, f656dbf2e or 7fc451190 is defined on HEAD.
   - No new duplicates. The only duplicates are 05 S163, 05 S165 and 08 S12b, which are on all three parents.
   - The only id new on HEAD is 13 S192, the renumbered S190.
   - Every Q id is kept, with no duplicates.

5. **Nothing lost at line level: ok true.**
   - In both merges, every line a side added is on HEAD, apart from the hand-merged lines.
   - I checked every hand-merged line word by word against both sides (items 7 to 11).

6. **13 S190 renumbered to S192: ok true.**
   - S192 is free on every pf/, pf9/, spec/ and act/ branch.
   - test_flow_editor_ids.py:79 and 16 BF-G41 use 13 S190 for the in-place edit calls, so keeping that number for them is right.
   - The pf9-gates.md fragment is updated.
   - Nit: S192 sits above S191 on the page (lines 404-405).

7. **Merge 1 statements both sides changed: ok true.**
   - 06 S191, S193 and S196; 13 S125 and S169; 16 S60, S63, S104 and S105.
   - The trial line's later texts are kept: D-06-HOLDER, D-16-WORLD-CANVAS, D-16-FRAMES, D-16-FREE-CONTROL and D-16-LIGHTS-PER-CONTROL.
   - pass6's 04:50 and 04:56 confirmations are applied.
   - The trial line's START-ORDER, UNDO and CONVERT edits are on page 14, once each.

8. **16 S107: ok true, with a note.**
   - pass6's "(built ... PF5)" marker and its test-gap note replace the trial line's stale "(not built yet)".
   - The trial line's per-control lights code exists (lights.rs), so the marker is not wrong.

9. **16 S112: ok false.**
   - It carries both "(not built yet: BINDING-FLOW stage 1) [test: to be written]" (stale, from the trial line) and "(built 2026-12-24 on pf/trial2, PF5) [test: ...]".
   - Fix: delete the "(not built yet: BINDING-FLOW stage 1) [test: to be written]" pair. Add the trial line's tests to its test tag:
     - `rs:ui::flow_editor_window::lights::tests::an_axis_move_names_itself_only_2_s_after_a_press`
     - `rs:ui::flow_editor_window::tests::the_editors_axis_decision_is_the_programs_significance`
     - `rs:ui::flow_editor_window::lights::tests::a_plain_bindings_quick_tap_changes_only_the_words` (for the Stage 2 quick-tap sentence)
   - Then check them with test_spec_test_tags.

10. **Merge 2 statements both sides changed: ok true.**
    - 13 S20, S61, S69 and S164; 05 S26; 16 S84, S92, S109 and S314.
    - Both sides' sentences, tags and tests are kept.
    - S69 dropped only the trial line's implementation aside "(`gremlin_core::profile_model::check_unfinished`)". The named test exists (data_calls/tests.rs:1426).

11. **Central box only when chosen (16 S70, S72, S75, S99): ok false.**
    - S70 and S72 still say gates combine by themselves and are "read-only ... never saved in the same way".
    - The merger added merge-note tags with text that is on neither parent.
    - SPECMERGE missed two more statements with the same automatic wording and no note:
      - S75: "While paused, the Pause gate of two or more paths should be drawn once, like the other gates".
      - S99: "(a gate that two or more paths of the lane pass is drawn once for them, ...)".
    - The ~14:20 follow-up has no spec text anywhere: a joined Claim central box gets a Pause central box after it; paths not in a central box keep their own Pause gate.
    - D-BINDING-FLOW-CENTRAL-OPTIN has no section 12 block. It appears only in the section 2 CTL entry and the merge notes.
    - Fix (the lead, as a gap fix; the decision is already approved):
      - S70: rewrite to "Make a Central Box on a Mode or Claim gate (right-click) joins every path in that lane that passes it; Split into Gates puts them back; saved with the layout; nothing combines on its own".
      - S72: rewrite to answer 37 a: selectable like any box, area select and Align include it, Delete splits it back into gates.
      - S75: rewrite to the 14:20 Pause rule.
      - S99: change "a gate that two or more paths ... pass" to "a central box the person made (S70)".
      - Give each a "(was: ...)" and a tag, and remove the merge notes.
      - Add a D-BINDING-FLOW-CENTRAL-OPTIN block to section 12 from mem/tools `claude/plans/2026-12-24-questions-1540-central-box.md` and answer 37 of `claude/plans/2026-12-24-questions-1525-world-core.md`.
      - If this waits, add a section 10 gap for it now.

12. **16 S99 and S104 "band" wording: ok true for the merge.**
    - The trial line already says "band", and the no-bands answer (~15:48) has no spec text on any side.
    - The merge adds Stage 2's "lane" sentences. This is not caused by the merge.

13. **04 S110a note: ok false (nit).**
    - S110a says "This is the clause ... that S110 gains when it is merged". S110 (from Stage 2) and S110a are now on one line, but S110 did not gain the clause.
    - Fix: add "the open profile's Save asks first (S110a)" to S110, or reword the S110a note.

14. **13 S137: ok true for the merge.**
    - This was already on pass6: its 05:04 text dropped "and the converter refuses it when reached another way (16 S283, S284)" with no "(was: ...)" note, and kept a stale "[test: to be written]".
    - Fix (lead's call, on pass6's text): add the "(was: ...)" note and remove "[test: to be written]".

15. **qml/help/tools.js: ok true.** The "Loop without a Wait box" row and the reworded "Used twice" row are both kept.

16. **README S and Q counts: ok true.** `count_s_q.py` gives 2350 S and 183 Q, and says the README table matches.

17. **README gap total: ok false.**
    - Where: README Total row, "**199 open**".
    - pass6's commit 2dc85d268 raised the 04, 13 and 16 gap cells by 1, 1 and 2 but left the total at 196.
    - Fix: 196 + 4 (pass6) + 3 (Stage 2) = 203. Set the cell to "**203 open** (page 10: 3)", or recount every section 10.

18. **Conflict markers: ok true.** `git grep -n '^<<<<<<< \\|^>>>>>>> ' -- . ':!*.png'` prints nothing on HEAD.

19. **Commit lines: ok true.** a5d3d827a, a19a035ff and 0d5a39855 each have the approval quote, a `Spec:` line and `Co-Authored-By`. Only the hunk count in item 3 is wrong.

20. **Tests: ok true. The report is reproduced.**
    - The six pytest files: 41 passed, 2 failed. Neither failure is caused by the merge:
      - qml/FlowLane.qml is named twice on page 16. The file is already gone on pf9/t9c, which has the same two lines.
      - 7 over-long Help sentences in binding_flow_editor.js.
    - `apply_map_fragments.py --check` first refuses pf9-api2.md block 4.

21. **Follow-up commit 0d5a39855: ok true.** The new test paths exist (tests_undo/mode_names.rs:58, 86 and 121; tst_flow_library_panel.qml:162), and qml/FlowItems.qml exists.

22. **Page 14 move: ok true.** The START-ORDER section 2 and section 11 entries appear once on page 14. UNDO and CONVERT carry the trial line's test paths.

My check scripts are in E:/Claude/claude/s/919146358888/scratchpad (sids.py, qids.py, lines3.py, hand.py and chunks.py). The test output is in E:/RustBuild/wt/pf9-t9spec/.agent-logs/SPECMERGE-C.log. There is no timing data for this kind of check; it took 12 minutes against the 10-15 minute brief."
  },
  "workflowProgress": [
    {
      "type": "workflow_phase",
      "index": 1,
      "title": "Merge"
    },
    {
      "type": "workflow_phase",
      "index": 2,
      "title": "Check"
    },
    {
      "type": "workflow_agent",
      "index": 1,
      "label": "SPECMERGE",
      "phaseIndex": 1,
      "phaseTitle": "Merge",
      "agentId": "a77e4e163ebe15ee6",
      "model": "claude-opus-5-5",
      "state": "done",
      "startedAt": 1798158589869,
      "queuedAt": 1798158589749,
      "attempt": 1,
      "lastToolName": "Bash",
      "lastToolSummary": "cd E:/RustBuild/wt/pf9-t9spec && /c/Users/Stacie/AppData/Lo…",
      "promptPreview": "You are part of the PC lead's team for Gremlin-Platforms (a joystick remapper being ported to Rust + Qt 6/QML).
APPROVAL (quote it in every commit body): the user, 2026-12-24: "lets move to stage 2. so we can test the full product."; the Stage 2 answers: "approved as recommended" to all 56 Stage 2 questions and the later editing answers, recorded on spec/stage2-answers; trial 9 = "wait until its a…",
      "promptFramed": true,
      "lastProgressAt": 1798159760557,
      "tokens": 338108,
      "toolCalls": 116,
      "durationMs": 1170687,
      "resultPreview": "SPECMERGE report (started 18:30, ended 18:48 by the PC clock)

This step merged the two spec branches only. It did not draw the four differences the user relayed, and it ran no program code, cargo or push.

**Result.** The head of pf9/t9spec is `0d5a39855c766b0d1db4d7f256ade07701b7d94f`, in the worktree `E:/RustBuild/wt/pf9-t9spec`, branched from pf9/t9c (820fbc777). It has three commits:
- `a5d3d…"
    },
    {
      "type": "workflow_agent",
      "index": 2,
      "label": "SPECMERGE-C",
      "phaseIndex": 2,
      "phaseTitle": "Check",
      "agentId": "a24d54782d2ffd666",
      "model": "claude-opus-5-5",
      "state": "done",
      "startedAt": 1798159760560,
      "queuedAt": 1798159760558,
      "attempt": 1,
      "lastToolName": "Bash",
      "lastToolSummary": "date +%H:%M",
      "promptPreview": "You are part of the PC lead's team for Gremlin-Platforms (a joystick remapper being ported to Rust + Qt 6/QML).
APPROVAL (quote it in every commit body): the user, 2026-12-24: "lets move to stage 2. so we can test the full product."; the Stage 2 answers: "approved as recommended" to all 56 Stage 2 questions and the later editing answers, recorded on spec/stage2-answers; trial 9 = "wait until its a…",
      "promptFramed": true,
      "lastProgressAt": 1798160531077,
      "tokens": 259796,
      "toolCalls": 85,
      "durationMs": 770517,
      "resultPreview": "SPECMERGE-C check of pf9/t9spec (started 18:49, ended 19:01 by the PC clock)

This was a read-only check. I made no edits or commits, ran no cargo and pushed nothing. This step does not draw the user's four picture differences. I recomputed both merges with `git merge-tree --write-tree`, compared every changed line and word against each merge's base and both sides, scripted the S-id and Q-id check…"
    }
  ],
  "totalTokens": 597904,
  "totalToolCalls": 201
}
