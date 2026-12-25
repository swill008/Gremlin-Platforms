# FLOW-TIMES: where the time went, 2026-12-23 17:00 to 2026-12-24 05:02 (local, UTC-6)

Written by FLOW-TIMES (Sonnet, read only). Started 05:01, finished about 05:15 (15 min).
Sources: claude/timings.md rows from line 3250 (260 rows, dated 12-23/12-24; the 12-23 rows run from 00:00 as day work, the "tonight" part starts about 17:00);
the workflow folders' per-agent transcripts (first and last time stamp per agent, label from the .meta.json). The journal.jsonl files carry NO time stamps (only started/result), so the agent transcripts were used. Also the 199 agent logs touched since 17:00.
Scripts and raw data in the same folder: agents.py, stats.py, agents.json, rows.json, rows.txt.

Caveats: agent time = first to last transcript line, so it includes waiting for cargo and for the machine, not only thinking. Kind labels come from the agent label prefix (my own grouping, rules in stats.py). Only 378 of 531 agents have a label (the rest have no .meta.json) and are left out. Agent-minutes are summed over parallel agents, so they are not wall clock.

## 1. Headline numbers (17:00 to 05:02, 722 min wall)

- 378 labelled workflow agents, 3,678 agent-minutes (61 agent-hours) in 722 min wall clock. Average 5.1 agents running; peak 39 at about 21:xx (box + PC waves overlapping), 18.5 average in the 21:00 hour.
- Model split: Opus 219 agents / 2,936 min (median 10.7 min); Sonnet 150 / 701 min (median 3.2); Haiku 9 / 41 min.
- Wall clock with zero agents running: only 22 min (17:00-17:05 and 01:59-02:05). The lead kept a workflow going nearly all night.
- Minutes with 2 or fewer agents running: 318 of 722 (44%). Average running agents per hour: 17:00 2.0, 18:00 4.9, 19:00 8.5, 20:00 4.7, 21:00 18.5, 22:00 7.2, 23:00 2.5, 00:00 1.6, 01:00 1.1, 02:00 0.9, 03:00 3.4, 04:00 5.7.
  So 23:00 to 03:00 (4 hours) ran at 1-2.5 agents against a cap of 20. The night was serial chains (write, check, apply, re-check), not parallel work.
- Check work (CHECK-, REVIEW-, RECHECK-) = 1,054 of 3,678 agent-minutes (29%). On 60 write/CHECK pairs matched by name: writers 834 min, their checks 754 min, run one after the other, so each checked item took about 1.9x its write time on the wall.

## 2. Per kind of work (agent kinds from labels)

| Kind | Count | Total agent-min | Median | Longest | Estimate in timings.md vs actual |
|---|---|---|---|---|---|
| Fix / write / other (with and without cargo) | 173 | 1,652 | 5.9 | COMPILE-B 50, FX-FLOW 33, CONVERT 31 | Non-cargo Sonnet fixes 1-4 min vs guesses 8-18: about 1/5. Opus with cargo 14-24 min vs guesses 15-35: about 2/3. |
| Check / review (read-only, mostly Opus) | 83 | 934 | 7.8 | CHECK-FX-FLOW 58, CHECK-COMPILE-B 56, CHECK-EDFRAME 45 | Estimates 4-7 or "about 15" min; median 7.8 on target, but 45-58 min on the 4 big ones. |
| Apply / sync (second writer applying check findings) | 34 | 370 | 4.4 | APPLY-EDFRAME 57, APPLY-EDCANVAS 57, APPLY-ROWS-QML 37 | Row says apply 5-12 min; the 3 big ones took 37-57. |
| Contract / plan (architect, contract fix, addendum) | 14 | 318 | 19.1 | CONTRACT-REVIEW 55, ARCHITECT 34, CONTRACT-FIX 31 | Guess 30-45 for the whole contract, 54 actual; fix rounds guessed 15-25, took 20 + 39. |
| Re-check | 31 | 120 | 3.2 | 8 | 2-8 min each, fine. |
| Merge / checkpoint compile round | 5 | 102 | 17.5 | B2-FIXTURES 32, B-FINAL 24 | Guess 25-40 for the B2 round; MERGE-B2 11 + B2-MODEL 23 + B2-FIXTURES 32 = 66 chained. |
| Map / docs | 11 | 85 | 6.4 | MAP-W2 21, DOCS-END 12, MAP-W1 12 | Map batch guessed 30-45, took 21; docs agents guessed 6-18, took 1-4. |
| Prep / scout (read-only) | 16 | 67 | 4.2 | SCOUT-EDITOR 7 | Guess 1-6, took 2-7. On target. |
| Spec pass (draft, check, fix, re-check) | 11 agents (plus the 10 + 16 writer waves) | 30 | 2.0 | SPEC-ANSWERS2 7 | Pass 3: 2+6+2+3 min vs guess 15-25; pass 4: 2+4+1+3 vs 10-20; about 1/3 of the guesses. |

Workflow-level rows tonight (from timings.md): spec drafting (10 Sonnet + Opus check) 20 min vs 20-30; final spec (16 writers + assembler + Opus review) 33 min vs 40-60; spec fix rounds 16 and 17 min vs 15-25 and 10-20; Stage 1 wave 1 on the PC (14 writers) 31 min vs 25-40; wave 2 on the PC (6 writers, each with check and apply) 51 min vs 25-40; wave 2 addendum (3 architects, integrator, 2 reviews, fixer) 84 min vs 30-45; COMPILE-B 47 min vs 30-45; B2 round 11+23+32 min vs 25-40.

Longest single items (wall, one agent): CHECK-FX-FLOW 58, APPLY-EDFRAME 57, APPLY-EDCANVAS 57, CHECK-COMPILE-B 56, CONTRACT-REVIEW 55, COMPILE-B 50, CHECK-EDFRAME 45, FX-FLOW 33, B2-FIXTURES 32, CONVERT 31.
Longest chains: wave 2 addendum 84 min; J61-FOLLOW rounds 1-5 with five re-checks 00:05-01:42 = 97 min at about 2 agents; PF chain 03:07-04:43 = 96 min; MERGE-B2 to B2-FIXTURES 22:19-23:11 = 52 min; box wave 2 merges 8-12 (00:07-00:52) 45 min; GUARDS 22:37-23:22 = 45 min.
Agent-log view: the median agent log spans 2 min; only COMPILE-B (42 min), B2-FIXTURES (31), FQ-GRAB (31), PF2-CC (27), WCT-CRASH2 (24), B-FINAL (21) run over 20 min. Most agent minutes sit in a few cargo-heavy Opus agents and in the checks that wait for them.

## 3. Estimates in the "Rules of thumb" that are now wrong or missing

1. "Agent fix / feature / docs: 3-8 min, a batch ~10 min". Non-cargo Sonnet fixes and docs were 1-4 min (median Sonnet agent 3.2 min); that part holds. As a single line it is wrong for Opus work. Suggest splitting: Sonnet no cargo 1-4; Sonnet with cargo (warm folder) 3-16; Opus fix with cargo 14-25; Opus root cause with cargo 14-24 (first build 3 min extra).
2. No row for an Opus check / review of a write: median 7.8 min, but 45-58 min for the big wave 2 checks. Quote 5-10 min for a small branch, 15 min for a few commits, 45-60 min for a whole wave group.
3. No row for the chain write, check, apply, re-check: observed about 2x the write step (pairs: check = 0.9x write time, then apply and re-check on top). Wave 2 PC: write 15-35, check 10-15, apply 5-12 = 51 wall.
4. "Spec pass" and spec writing/drafting: guesses of 10-60 min ran about 1/3 (2-8 min for a pass; 33 min for 16 writers + assembler + Opus review).
5. "Merge of N branches, lead: ~4 min for 5-8 branches" still right for clean Sonnet merges (1-2 min each). Wave 1 merge by Opus: 17 min for 18 branches without cargo. A checkpoint round with cargo (merge + fix + compile) took 23-66 min, not 5-20.
6. "Compile check (fmt + 3 clippy, ~4 min)": now 4 clippy lines; 10-15 min with full crate suites (checks 9 to 12: 10, 14, 11, 10 min), 4-5 min for fmt + clippy only. Add a row "compile check + full crate suites 10-15 min".
7. Contract / architect round: guess 30-45, took 54 for the first, plus 20 and 39 for fix rounds 1 and 2. Quote 55-110 min for a contract plus two fix rounds.
8. Opus guesses of 15-30 min for cargo fixes held (16-24). Sonnet cargo guesses were low only when the build was cold (SAVE-WAIT 16 min incl. a warm-up).
9. "End to end, a batch is ~10 + 5 + 5 + 2 + 10 min": tonight one wave was 50-85 min and wave 0 to checkpoint B about 5 h. Replace with measured wave times.
10. The 12-21 note that clock readings can be unreliable still applies: several lead rows have "-" for took or a start after the end (BINDING-FLOW rows "about 09:17-09:14"). The lead's own rows are the least reliable.

## 4. Where speed-ups are real (checked against the rules: one owner per file, tests fail on old code, user approvals, at most 4 heavy builds, 20 agents)

A. Parallelism sat idle 23:00 to 03:00 (average 1-2.5 agents, cap 20). Start the next wave's write step while the previous wave's check/apply chain runs, when the files belong to different owners. Allowed under "parallel by default" with the split table shown. Not allowed on a shared file: the J61-FOLLOW chain touched one file set (ids, add_inputs, Device Pack apply), so it stays serial; see B.
B. Round count on one item: J61-FOLLOW took 5 write rounds, each followed by a re-check (97 min at about 2 agents). Each round fixed gaps left by the previous one. Handing the writer the checker's expected finds up front (the contract-first rule) should cut rounds. No rule broken. Saving 30-60 min on that chain is a rough guess, no timing data.
C. Check time is 29% of agent-minutes and about the write time again on the wall. Sonnet or Haiku for low-risk re-checks (map, docs, spec-pass re-checks; Sonnet median 3.2 min vs Opus 10.7) shortens each chain. Keep Opus for checks of new shared owners and cargo changes. No rule broken, but the independent re-trace in "How we work" is mandatory, and the model for it is a lead and user choice.
D. Big Opus checks and applies waited on one checkpoint (APPLY-EDFRAME and APPLY-EDCANVAS 57 min each; CHECK-FX-FLOW 58). Splitting each into per-file checkers, one owner each, runs them in parallel. Allowed by the rules (more agents, within 20, no extra builds). Biggest gain in the 21:00-22:20 wave 2 phase, which averaged 18.5 agents but ended on a 57-min tail.
E. Builds: the 4-heavy-build limit was respected, but cargo waits sit inside Opus agent minutes. Cold first builds cost 3-4 min each (SAVE-WAIT, LOGS-TC3, checkpoint warm-up 3m52s). Keep the warm folders (j3, j3b, split-rust1/2) assigned to the same owners. No rule broken.
F. Many lead rows say "no timing data yet" (BINDING-FLOW design rows, merges, compile checks), so quotes are guesses. Log start and end clock times in the same turn.
G. Not speed-ups (they break a rule): skipping the independent re-checks, building after every agent change, starting more than 4 builds, merging without the compile check, changing the spec silently, dropping the old-code proof for new tests.

## 5. Unverified

- Check yield (how many checks found real blockers) was not measured. A cheaper check is only safe where yield is low.
- Agent time includes waiting on cargo and machine load; thinking and build time were not separated.
- 153 of 531 agents have no label and are not in the kind table.
