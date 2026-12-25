# Review of PROPOSALS.md (FLOW-REVIEW, Opus, read only, 2026-12-24)

Started 05:13. Finished 05:18.

I tried to refute each proposal three ways: is the saving overstated, was the evidence misread, and does it break a rule?
I checked the rules in `E:/RustBuild/wt/act-stage2/.claude/CLAUDE.md`, the process rules of 2026-12-20, the PC load
limits and the overnight authority. I also looked for a simpler alternative.

I checked numbers against these sources:
- `agents.json`
- the agent transcripts themselves
- `claude/timings.md` rows 3460-3509
- handover sections 18-20
- LEAD-CHECK.md

My re-cut script is `E:/Claude/claude/s/386170182178/scratchpad/workflow-study/review/respan.py`.

## 0. A measuring error in FLOW-TIMES that several proposals rest on

**The first line of every workflow agent's transcript carries the workflow's start time, not the agent's.**
`agents.py` takes that first line as the agent's start. So for any agent that is not the first step of its workflow,
the measured span includes the time it waited for the earlier steps. Example, from the EDFRAME transcripts
(UTC 03:14:53 is 21:14:53 local):

| Agent | First line (what FLOW-TIMES used) | Second line (real start) | End | FLOW-TIMES | Real |
|---|---|---|---|---|---|
| EDFRAME | 21:14:53 | 21:17:46 | 21:45 | 30.5 | 27.6 |
| CHECK-EDFRAME | 21:14:53 | 21:45:21 | 21:59 | 44.6 | about 14 |
| APPLY-EDFRAME | 21:14:53 | 21:59:29 | 22:12 | 57.3 | about 13 |

Re-cut from each agent's second line (390 labelled agents since 17:00):

| Figure | FLOW-TIMES / PROPOSALS | Re-cut |
|---|---|---|
| Agent-minutes | 3,678 | 3,049 |
| Longest check | 58 (CHECK-FX-FLOW) | 20.7. CHECK-FX-FLOW was 7.9, CHECK-COMPILE-B 6.3, CHECK-EDCANVAS 11.7, CHECK-EDFRAME about 14 |
| Longest apply | 57 (APPLY-EDFRAME/EDCANVAS) | 15.3. APPLY-EDCANVAS was 14.3, APPLY-ROWS-QML 2.7 |
| Check share of agent-minutes | 29% | 21% |
| Opus / Sonnet median | 10.7 / 3.2 | 8.8 / 2.3 |
| Average running agents, 21:00 hour | 18.5 | 9.6 |
| CONTRACT-REVIEW | 55 | 21.1 (17:52-18:13, after ARCHITECT) |
| Minutes with 2 or fewer agents | 318 of 722 | 332 of 722 (the idle finding holds, slightly stronger) |

The re-cut agrees with the lead's own timings.md row for wave 2 on the PC: "check 10-15, apply 5-12".

Two timings.md rows are wrong too:
- **Row 3503 (J61-FOLLOW).** It says the fixes took 5 + 25 + 12 + 23 + 15 min. The transcripts say 5.5 + 7.1 + 12.2 +
  24.1 + 16.2. The row's own figures add up to 111 min, which cannot fit in a serial chain that took 97 min of wall time.
- **Row 3464.** It says CONTRACT-CONFIRM2 took 39 min. That is the whole 19:00-19:39 window. The confirm alone took
  17.3 min (19:21-19:39).

## 1. Per proposal

| # | Verdict | Reason | My recommendation where I disagree |
|---|---|---|---|
| 1 Brief template (callers, crates, inventory, real path, cases) | **Agree with the method. The saving is overstated.** | Rounds 3-5 of J61-FOLLOW were mostly real work: the Device Pack apply on the id list, moving the Device Pack onto add_inputs, and tests for two behaviour changes. An inventory in round 1 would move that work into round 1, not remove it. What it removes is the 3 re-checks (7.5 + 6.7 + 3.8 = 18 min), about 3 cold starts, and R2's wrong text-scan fix. The two figures also disagree: "55-69 min" in the table, but "ended 00:50 instead of 01:42" (52 min) in the combined line. Missed evidence: rounds 1-2 were Sonnet (5.5 and 7.1 min) and traced only the parse functions; Opus took over from round 3. No rule is broken. | Adopt it. Quote the saving as "rough guess 25-45 min on a J61-type chain". Also add to the template: an "every X" inventory goal gets an Opus first round, because rounds.md pattern J ("no model effect") does not hold for this chain. |
| 2 Trace scout before fan-out | **Agree** | It is "How we work" step 1, done before owners are set, so one owner per file holds better. The rounds.md pattern A counts check out against the chain rows. | One caveat on the effort: one scout for 19 faults will take longer than 6 min. Use 3-4 parallel scouts, split by window, to keep it at about 6 min of wall time. |
| 3 Trial build on the first compiling tree | **Agree that it should be asked. Two corrections.** | (a) It is not new. Handover section 20 shows the lead already made an interim TRIAL build (stage1-trial-deploy, PICCMP-S1). The rule it strains is process rule 6, "one build and one full run, at the end" (2026-12-20). The memory note "check UI graphically while building" (2026-12-13) allows a test copy as soon as the exe compiles. Item 3 only moves that build an hour earlier. (b) "57 min earlier" is optimistic. The 01:27 tree was still taking box fixers F1-F5, and F4/F5 touch UI owners (ControlLayoutModel signal, window key, comparator picker, What's New intro). So the faults found on it, and PF fixes based on it, would face a moving base, which is pattern F (5 forced rounds). Counting build, compare, review and the lead's list, about 40-50 min earlier is more honest. The PC was at 1-2 agents then, so the 4-heavy-build limit is not at risk. | State the conflict with process rule 6 to the user and let them choose. The user delegated the study's choices (handover section 20), but this changes a rule the user wrote. If yes: trial-build on the first tree that compiles. PF fixers base on it only for files the box's remaining chain does not touch. The rest waits for the final tree. |
| 4 Spec pre-check at brief time | **Agree** | Change control rule 2 is unchanged; the same question is just asked earlier. The cited statements (06 S196, S203, S79, 08 S15/S116/S141, 14 S2) are in the rounds.md chain rows. | Keep the 7-round figure as agent time only, as the proposal already does. |
| 5 Ready queue at the SLOT-CHECK | **Agree with the tool. Disagree with the trigger.** | The act-stage2 CLAUDE.md "Keep ten agents busy" already says that on every SLOT-CHECK under 10 agents the lead must "look hard for independent work ... or list each piece of remaining work with the reason it can't start yet". The proposal's trigger, "2 or fewer for two checks", is weaker than that written rule. The gap tonight was carrying the rule out, not a missing rule. Most of the 00:00-03:00 idle time waited on the box tree (item 3), so this saving overlaps item 3. | Adopt the queue file as the means to follow the existing rule. It prints at every check under 10, or under the 20 cap where the memory note applies, not only at 2 or fewer. Rows hold only approved work ("Ask before any study"). |
| 6 Size limit and splitting of checks and applies | **Disagree** | The evidence is the measuring error in section 0. The "57-min tail" items were really 6-15 min each. The wave-2 tail was the serial chain write (28) -> check (14) -> apply (13), not one long item. Splitting a 14-min check three ways saves about 5-8 min at the cost of 2 more Opus agents and the cross-file view. Splitting an apply by function group puts two writers on one branch, and often in one file, which breaks one owner per file. | Drop it as a speed-up. Keep only a sizing note: plan a check at 15 min or less, and split a check (never an apply) only when its item spans 2 owners. Expected saving: none measured. |
| 7 Writers get the checker's checklist | **Agree, with one rule fix** | The spec and map lines are fine. But the line "cite the log file and line where it failed on the old code" clashes with CLAUDE.md rule 5 (Rust builds in batches). Writers without cargo say why each test fails, and the batch builder makes the old-code proof. Asking every writer for a log line would push writers to run cargo, which means more heavy builds against the PC limit. Also, `count_s_q.py` is only in the scratchpad, so the map line depends on item 11's move. The saving (6-10 min per spec pass) checks out against rows 3494/3506 for passes 3 and 4. Pass 5 has no timings row. | Adopt, with the code line reading: "if you ran the old code, cite the log line; if not, say why it fails (rule 5)." Give the full path of `count_s_q.py` until it moves. |
| 8 Overlay check | **Agree with the idea. A simpler alternative exists.** | The GUARDS figures match row 3495. The saving is a little high: "at least one apply and one re-check fewer" is 12 + 7 = 19 min (row) or 2 + 6 = 8 min (transcripts: APPLY-GUARDS-2 2.0, RECHECK-GUARDS-2 6.0). So 25-35 min holds only if both later rounds go, and the GUARDS chain was 45 min of wall time in all. git is 2.55, so `merge-tree --write-tree` exists. For N branches it must be chained with `commit-tree`. | First try what MAP-W2 did and what CLAUDE.md already lists as idle-slot work: a pre-merge into a throwaway integration branch in an E: worktree, made by hand from HEAD, with the guards run there. Write the script only if that is done more than twice a night. Quote the saving as "8-30 min per guard pass". |
| 9 Fix a red base test before fan-out | **Agree** | It is cheap and runs beside the scout. One heavy build in a warm folder is within the limit. | None. |
| 10 Confirm a contract per section | **Disagree** | The evidence was misread. The confirms took 15.7 and 17.3 min, not 39 (row 3464's 39 is the fix and confirm window together). Per-section confirms would save about 5 min per round, while the contract exists to stop cross-section clashes, and that is the risk the split takes on. | Do not adopt. To shorten contract chains, give the contract fixer the confirmer's checklist (item 7's pattern), which cuts fix rounds rather than confirm time. |
| 11 Map lines as a report block, one map owner | **Agree that it should be asked, with a simpler variant** | It changes how CLAUDE.md rule 6 ("each agent adds its own entries") is carried out, so ask. A report block lives only in chat or the scratchpad, which goes against "keep history in the repo". | Offer the user the choice of per-agent fragment files committed on the agent's own branch (`claude/program-map/pending/<agent>.md`): one file per agent, so no conflicts. The agent still writes its own entries in the repo, and the map owner folds them in at the merge. Moving `count_s_q.py` into `tools/` is fine either way (under 1,500 lines). |
| 12 Per-owner merge batches | **Disagree** | The evidence was misread. ADD-A/B/C, the addendum architects, started at 20:26, before WAVE1-MERGE ended at 20:32, so they did not wait for it. The PC wave 2 writers started at 21:14-21:17, right after ADD-INTEGRATE ended at 21:13. The addendum gated wave 2, not the merge, so the saving for that wave is about 0. The risk is not low either: starting writers on a part-merged base is pattern F. Process rule 4 already asks for smaller merges. | Drop it as a speed-up. Process rule 4 already covers merge size. |
| 13 Save the PC status sample | **Agree** | It costs nothing and turns guesses into numbers. | Sample about every 30 s, as the box's `cpu-samples.log` does, not every 3 min at the window's redraw rate: a 3-min sample is too coarse for build waits. Write it on E:. |
| 14 Second box folder | **Agree (not now)** | It follows the box's 1-heavy-VM-job capacity and the "helper box is not free" note. | None. |
| 15 Cheaper model for checks | **Agree (no)** | Its numbers are inflated (check agent-minutes were about 500 after the re-cut, not 886), but that makes the speed case for switching even weaker. | None. See item 1 for the opposite lever: Opus first on inventory goals. |

## 2. Combined figure and housekeeping

- **The combined line overstates the gain.** "PF fixes ending at about 03:15 instead of 04:43" adds item 3's 57 min,
  which is about 40-50 and carries a moving base, to a one-round PF cut. Rough guess: about 45-70 min sooner, mostly from
  items 3 and 2. Not a timings.md figure.
- **Housekeeping, rules of thumb: do not copy the suggested rows as written.** "Opus check 45-60 min for a whole wave
  group" and the "1.9 times" chain factor come from the inflated spans. After the re-cut: a check takes 5-15 min (up to
  about 21), an apply 3-15 min, and a re-check 2-10 min. Rows 3503 and 3464 should be corrected (section 0). timings.md
  drives the user's choices ("false information" rule, working standard 7), so the wrong figures matter.
- **ZIPFENCE: agree.** Also, handover section 20 lists pf2/zipfence as already merged into pf/trial2. The lead should
  check that the user's answer, given about 05:07, matches what was built before the merge stands.
- **Rejected list: agree.**
