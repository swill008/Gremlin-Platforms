# Work-flow study: the lead's decisions (2026-12-24 05:20)

The user delegated the choice (2026-12-24 about 05:05: "have them report to you, if you dont think its worth it, then dont do it. this is your decison").
Sources: PROPOSALS.md (FLOW-SYNTH), REVIEW.md (FLOW-REVIEW). The review re-measured the agent times: a workflow agent's transcript
starts at the workflow's start, so the studies' longest checks and applies were inflated about 3 to 4 times (58 min was really about 21).
The re-measured figures are the ones to use.

## Adopted (from now on)
1. Brief template: list the callers of every function named, the crates whose tests must run, an inventory table for every "every X"
   goal (grep patterns given, the report starts with the table, the check checks it), the real-path test and every named case.
   "Every X" goals get an Opus first round. Saving: about 25-45 min on a J61-FOLLOW-type chain (review's figure).
2. Trace scout before a fault batch fans out: read-only scouts (3-4 at once for a long list) name the file that holds each cause;
   owners are set from that, so one owner per file holds.
4. Spec check when the brief is written: grep the map for user-decided statements the fix would touch; questions go to the user's
   list before the fixer starts (change control unchanged, asked earlier).
5. A ready-queue file of approved work, printed by the SLOT-CHECK whenever fewer than 10 agents wrote (the existing CLAUDE.md rule
   to list remaining work at every check under 10 agents), not only at 2 or fewer.
7. Writers get the checker's checklist (spec: neighbouring statements, user vs overnight tags, the "(was: ...)" note; map: sections
   2, 3, 4, 10, 11; tests: why each new test fails on the old code). A writer that ran no cargo says why the test fails instead of
   citing a log line. The independent check still runs.
8. Overlay check: guards and map checks run on a hand-made pre-merge worktree on E: with all of a wave's branches merged
   (as MAP-W2 did); a script only if it is needed often.
9. A known red base test is fixed by one small fixer before a batch fans out (now: test_file_sizes' two over-size test files).
13. The status window's PC sample is saved to a file every 30 s.
Also: an old-code proof build never shares a target folder with a later agent's build (PF6 was handed stale crates in pf-text);
each proof uses its own folder or touches the changed files after.

## Not adopted
6. Splitting big checks and applies: the re-measured items were 6-15 min, and splitting an apply puts two writers on one branch.
10. Per-section contract confirms: the confirms took 16-17 min, so about 5 min saved, with a risk of missing clashes.
12. Per-owner merge batches: the addendum, not the merge, held wave 2; about 0 saved.
14. A second box folder: not now (the box's agreed capacity is one heavy VM job).
15. A cheaper model for checks: no, for speed.

## For the user (each changes a rule the user set): both ANSWERED 05:23, "approved as recommended"
3 = a) try once in Stage 2 (the end build and full run stay); 11 = a) fragment files, one map owner applies after the merge.
3. A trial build and picture compare on the first tree that compiles, not after the box's last chain (touches process rule 6,
   "one build and one full run at the end"). Review: about 40-50 min earlier.
11. Map lines as a fragment file each agent commits on its branch; one map owner applies them after the merge and recounts with
   count_s_q.py moved into tools/ (touches CLAUDE.md change-control rule 6, "each agent adds its own entries"). Review: 30-45 min a
   night, and no page-16 merge conflicts.

## Housekeeping
timings.md: rows 3503 (J61-FOLLOW round 2 took 7 min, not 25) and 3464 (the contract confirm took 17 min; 39 was fix + confirm)
corrected, and the rules of thumb re-checked with the re-measured figures (check 5-15 min, up to about 21; apply 3-15 min;
re-check 2-10 min; Sonnet non-cargo fixes and docs 1-4 min; Opus fixes with cargo 14-25 min).
