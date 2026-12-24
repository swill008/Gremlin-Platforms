# Work-flow speed-ups: proposals (FLOW-SYNTH, 2026-12-24)

Written by FLOW-SYNTH (Opus, read only). Started 05:07, finished 05:13.

Sources: the three study files in this folder (`times.md`, `rounds.md`, `waits.md`), `agents.json` (I re-cut it by
model for item 15), the 2026-12-23/24 rows of `E:/RustBuild/wt/act-stage2/claude/timings.md` (rows 3460-3509),
"How we work" in `claude/system-maps.md`, the project CLAUDE.md and the user's memory notes (process rules after
2026-12-20, the helper box, Stage 1 loop, keep agents busy).

How to read the numbers:
- "Saves" is an estimate from tonight's numbers. It is never a timings.md quote, because timings.md has no kind for
  "a round avoided". Each one says what it is built from.
- "Effort" names a timings.md kind where one fits, or says "rough guess".
- The savings overlap. Items 1, 2, 4 and 7 all remove extra fix rounds, often the same rounds, so do not add them up.
  A combined figure is given once, at the end of the summary.
- Every item was checked against the rules: one owner per file, new tests fail on the old code, the independent
  re-trace, change control, the user's approvals, at most 4 heavy builds, at most 20 agents. Where an item touches a
  rule the user set, it says so and the recommendation is to ask first.

## Summary (ordered by value)

| # | Change | Saves (estimate) | Effort | Risk | Recommendation |
|---|---|---|---|---|---|
| 1 | Brief template: callers, crates to test, inventory for "every X", real-path test and named cases | 55-69 min on a J61-FOLLOW-type chain; about 1 round on N4, FX-LIB, CARRY, fault 2 | Template: Sonnet docs, no cargo, 1-4 min (timings.md: agent fix / docs). Per brief: rough guess 2-5 min of lead or scout time | Low | Adopt |
| 2 | Trace scout before a fault batch fans out; owners set from the cause's file | About 1 round (20-35 min wall) on a PF-type fault batch | 1-6 min per batch (timings.md: read-only scout) | Low | Adopt |
| 3 | Trial build and picture compare on the first compiling tree, not after the box's last chain | About 55-60 min earlier fault list; fault fixes move into the idle night hours | One extra trial build (no timings.md kind; the box build took 7 min under load) + compare about 30 min (PICCMP-S1 tonight) | Medium: touches the user's "one build at the end" rule | Ask the user, then try once |
| 4 | Spec pre-check when the brief is written; user-decided conflicts go on the user's list at once | 1 round per affected chain (7 forced rounds tonight); 15-35 min wall per stage | +1-2 min on the scout of item 2 (timings.md: read-only scout) | None to change control: the same question, asked earlier | Adopt |
| 5 | Ready queue that the SLOT-CHECK prints when 2 or fewer agents write for two checks in a row | Rough guess 1-2 h of later work moved into idle stretches like 23:00-03:00 | Rough guess 10-15 min (Monitor script change) | Low, if the queue holds only approved work | Adopt |
| 6 | Size limit on checks and applies; split a big one by changed-function group | 35-40 min per wave that ends on a 57-min tail | None (brief sizing) | Medium: the 20-agent cap was passed twice in that phase | Adopt, splitting only as slots free up |
| 7 | Writers get the checker's checklist (spec, map, old-code proof lines) | 6-10 min per spec pass; most of the 18 "map not updated" findings | Rough guess 5 min to write the lines | Low; the independent check still runs | Adopt |
| 8 | Overlay check: guards and map checks run against all branches of the wave merged together | 25-35 min per guard pass (GUARDS took 3 rounds, 45 min) | Rough guess 10-20 min for the script + one Opus check (timings.md: independent code review, 4-7 min) | Low | Adopt |
| 9 | Fix a known red base test before fan-out, beside the trace scout | A few min per agent across 5 agents; one misplaced test avoided | 3-16 min (timings.md rows tonight: Sonnet with cargo, warm folder) | Low | Adopt |
| 10 | Confirm a contract per section in parallel, then one short consistency pass | 25-50 min per contract (confirm passes were 39 min each) | None (brief shape) | Medium: a cross-section clash could be missed | Try once |
| 11 | Map lines as a fixed block in each agent's report; one map owner applies them after the merge; `count_s_q.py` moved into `tools/` | 30-45 min across a night's map rounds | Rough guess 15-20 min (script move + apply helper + check) | Medium: changes where rule 6's entries are written | Ask the user, then try once |
| 12 | Merge a wave in per-owner batches; the next wave's writers start when their owners are merged | 5-15 min per wave | None (merge order) | Low | Try once |
| 13 | Save the PC status-window sample to a file | No time directly; turns build waits into numbers | Rough guess 5-10 min | None | Adopt |
| 14 | A second box folder for regenerations that do not wait on the fixers | Unknown; the C chain ran 01:27 to past 03:43 | Ask the box | Medium: the box's agreed capacity is 1 heavy VM job at a time | Not now; ask the box first |
| 15 | Move checks and re-checks to a cheaper model | Little wall time; mostly a token saving | None | Medium on spec and code checks | No (for speed) |

Combined, rough guess: with items 1-6 in place tonight, the PF fixes would have ended at about 03:15 instead of
04:43 (about 1-1.5 h sooner). That is built from two numbers: the fault list about 57 min earlier (item 3), and the
PF chain one round shorter, about 96 min down to about 60 (items 2 and 4). J61-FOLLOW would have ended at about
00:50 instead of 01:42 (item 1). These are not timings.md figures.

## The proposals in detail

### 1. Brief template: callers, crates to test, inventory, real-path test and cases (adopt)

**What to change.** Every fix brief gets these lines, filled in by the lead or the scout before the writer starts:

```
CALLERS: for each function this brief changes, the Grep result of its callers (file:line), all crates.
RUN TESTS OF: every crate that holds one of those callers (not only your own crate).
INVENTORY (only for goals that say "every X"): the grep patterns are <...>. Your report opens with a table:
  match | file:line | what you did / why not. The check checks this table.
REAL-PATH TEST: drive <entry point> with the arguments the real callers pass (<e.g. add_inputs with remap = true>).
CASES: every case the fault names (<e.g. Label, Response Curve, Tempo, ...>), one test each.
NOT YOUR FILES: <files a traced cause sits in, and their owners>. Send a note; do not patch or work around them.
```

An optional guard: a small `tools/brief_lint.py` that the lead runs on a brief text and that fails when CALLERS,
RUN TESTS OF or REAL-PATH TEST is missing (rough guess 10 min to write).

**Evidence.**
- J61-FOLLOW: 5 fix rounds and 5 checks, 00:05-01:42, 97 min at about 2 agents (timings.md row 3503: fixes
  5 + 25 + 12 + 23 + 15, checks 6 + 6 + 8 + 7 + 4). Round 1 traced the parse functions only. A grep list
  (`uuids_in`, `uuid_spans`, `swap_uuids`, `swap_ids`, `plain_ids`, `normalize_uuid`) would have shown the remap and
  Device Pack paths in round 1. Round 1's test used `remap=false`, but all 3 real callers pass `true`.
- Pattern C (missing callers or inventory): 7 chains, 5 forced a round. Pattern D (a calling crate not run):
  6 chains, 4 forced. Pattern E (the test missed the real path or the named cases): 5 chains, 4 forced. Pattern G
  (the instance was fixed, not the owner): 3 chains, 3 forced.
- N4: `loop_returns` had 4 readers, and the brief named none of them. `gremlin_actions` was never run, which broke
  16 S31 and `wait/tests.rs`. The lead's own note RF-3 (19:48) already listed those readers.

**Saves (estimate).** J61-FOLLOW in 2 rounds instead of 5 removes rounds 3-5 and their checks: 69 min of wall
(12 + 23 + 15 + 8 + 7 + 4). Elsewhere, about one round per chain (a round is a 5-25 min fix plus a 3-10 min check).

**Effort.** The template itself: 1-4 min (timings.md: agent fix / docs, Sonnet, no cargo, tonight's range). Filling
it in: rough guess 2-5 min per brief. One Grep per function, and the scout of item 2 can do it.

**Risk.** Low. The briefs get longer. The independent re-trace still runs.

**Recommendation: adopt.** It is "How we work" step 1 (trace every caller) written into the brief. Tonight that step
was skipped in the brief, not in the rules.

### 2. Trace scout before a fault batch fans out (adopt)

**What to change.** The order for any batch of faults becomes:
1. The fault list.
2. A TRACE scout (Sonnet, read only). It writes one table: fault | where it shows | the file that holds the cause |
   other files the fault crosses | owner.
3. The lead groups the files by the cause's file, so each fault has one owner.
4. Fan-out.

Seams where two groups meet (the library drag, the editor's answer) get one owner who decides. The other group reads
a frozen line of that decision.

**Evidence.**
- Pattern A (the split followed the symptom, so the fixer met "not my file"): 9 chains, 8 forced a round.
- In PF round 1, 5 of 6 groups had at least one cause outside their files:
  - PF-LIGHTS: all 4 causes were in `lights.rs`, `condition.rs` and the picture-compare script.
  - PF-LIB: the order's owner, `offered.rs`.
  - PF-CONV: the text owner, `convert_window.rs`.
  - PF-TEXT: `actions/condition.rs`.
- The PF chain ran 03:07-04:43 (96 min) over 3-4 rounds.
- EDFRAME and EDCANVAS changed the two ends of the library drag one minute apart.

**Saves (estimate).** About one round fewer on a PF-type batch: 20-35 min of wall. The lights, stop-words,
library-order and converter-text chains each lose a round.

**Effort.** 1-6 min per batch (timings.md: read-only scout, "up to 6 min when tracing callers").

**Risk.** Low. Fan-out starts a few minutes later.

**Recommendation: adopt.** One owner per file is kept, and it holds better, because owners are set after the trace.

### 3. Trial build and picture compare on the first compiling tree (ask the user, then try once)

**What to change.** As soon as the box reports that the whole workspace compiles, build the trial program from that
tree and run the picture compare. Then start the fault fixers on what it finds, while the box finishes its chain.
The install still waits for the end-of-stage build and its own picture compare, as now.

**Evidence.**
- The box compiled the whole workspace by 01:27.
- PICCMP-S1 ran 02:27-02:57 and listed 19 UI faults and 1 safety item at 03:12.
- These faults (text, lights, library, convert window) do not depend on the C cleanup. They were found about 5 h
  after wave 2 was written (21:25).
- From 00:01 to 02:57 the PC ran mostly 1-2 agents.

**Saves (estimate).** The fault list about 57 min sooner (02:15 instead of 03:12). The PF fixes then run in the idle
02:15-03:00 stretch, not after it.

**Effort.** One extra trial build. timings.md has no clean kind for it; BOX-BASELINE2 records 7 min under 100% CPU,
"not a clean build time". The compare took about 30 min tonight (PICCMP-S1).

**Risk.** Medium.
- Some faults may move when the C chain lands, so a few re-checks follow on the final tree.
- The build counts toward the 4-heavy-build limit, and on the box it counts as its 1 heavy VM job.
- It touches the user's rule "one build and one full run, at the end" (process rules, 2026-12-20, rule 6). Tonight's
  PICCMP-S1 was already a trial build of this kind, made an hour later. The memory note "Check UI graphically while
  building" asks for a test copy "as soon as the exe compiles".

**Recommendation: ask the user, then try once.** It is the single change that would have filled the 00:00-03:00 idle
stretch with real work. Because it touches a rule the user set, the user should say yes first.

### 4. Spec pre-check when the brief is written (adopt)

**What to change.** The scout of item 2 also greps the program map for the fault's subject words. It adds a line
`SPEC TOUCHED: <statement> (user-decided / overnight)` to the brief. Any user-decided statement the fix would
contradict goes on the user's list at once, and that fault's fixer either builds around it or waits. Change control
(rule 2) is unchanged: the question is only asked before the first fix instead of after it.

**Evidence.**
- Pattern B (a spec contradiction found mid-chain): 11 chains, 7 forced a round.
- These statements could all have been raised at brief time: 06 S196 and the user's 01 D-FUTURE-ANSWERS item 1
  (fault 9, still open), 06 S203 (S110), S79 (N4), 08 S15/S116 and S141 (CARRY), and 14 S2 (FX-TESTS).
- In spec pass 4, the new S109 contradicted the user-decided 04 S74, because the lead's SPEC-PENDING line was just as
  broad.

**Saves (estimate).** One round per affected chain: 7 rounds of 8-35 min each in agent time. On the wall, about
15-35 min per stage, since the chains ran side by side. Nothing gets built against a decision the user has to
overturn.

**Effort.** +1-2 min on the item 2 scout (timings.md: read-only scout).

**Risk.** None to change control. The user's list may get longer earlier in the night.

**Recommendation: adopt.** It removes the most common reason for an extra round, and it gets questions to the user
sooner.

### 5. Ready queue printed by the SLOT-CHECK (adopt)

**What to change.**
- The lead keeps a ready-queue file in the scratchpad. Each row holds: item | owner files | model | heavy (cargo) or
  light | approved by (the user's word or the overnight authority).
- The SLOT-CHECK Monitor reads it. When 2 or fewer of 20 agents wrote in two checks in a row, it prints
  `IDLE: N of 20 for 10 min; ready: <top 3 rows>`.
- The lead then starts those items, or writes one line saying why not, for example "waits on the box tree".

**Evidence.**
- From 23:00 to 03:00 the average was 1-2.5 agents against a cap of 20.
- About 33 of roughly 110 checks showed 2 or fewer agents writing, about 3 h in all.
- Over the whole night, 44% of minutes had 2 or fewer agents.
- The SLOT-CHECK already asks "more parallel work?", but nothing in it lists what is ready.
- At 05:03, 20 agents started on audits (glossary, Help, What's New). Whether some of that could have started earlier
  is not verified.

**Saves (estimate).** Rough guess: 1-2 h of later work moved into idle stretches. The figure depends on how much
approved, independent work exists, and tonight much of it waited on the box tree (see item 3).

**Effort.** Rough guess 10-15 min to change the Monitor script, plus about 1 min per queue update.

**Risk.** Low, as long as the queue holds only approved work ("Ask before any study"). Rows marked heavy still count
against the 4-build limit.

**Recommendation: adopt.** It turns an idle check into a named next step.

### 6. Size limit on checks and applies; split the big ones (adopt, splitting as slots free)

**What to change.**
- Brief sizing rule: a check or apply is planned at about 15 min or less. Tonight's medians were 7.8 min for a check
  and 4.4 min for an apply.
- Anything bigger (a whole wave group, more than about 6 changed files, or 2 owners) is split by changed-function
  group, one owner each.
- Each checker traces every caller of its own functions across all files, so the cross-file view is kept.
- When one item becomes the tail of a wave (the others are done), the lead splits what is left of it.

**Evidence.**
- APPLY-EDFRAME took 57 min, APPLY-EDCANVAS 57, CHECK-FX-FLOW 58, CHECK-COMPILE-B 56 and CHECK-EDFRAME 45.
- The 21:00-22:20 wave 2 phase averaged 18.5 agents and ended on a 57-min tail.
- Check work is 29% of agent-minutes. A checked item took about 1.9 times its write time on the wall.

**Saves (estimate).** A 57-min tail split three ways is about 15-20 min, which saves 35-40 min per wave with such a
tail.

**Effort.** None; it is a sizing rule in the brief.

**Risk.** Medium.
- The 20-agent cap was passed twice in that phase (21 of 20 at 21:26 and 22:31), so split only as slots free up.
  The tail is when they do.
- A split check can miss a cross-file fault. The rule that each checker traces every caller covers that.

**Recommendation: adopt.** It costs nothing, and it attacks the longest single items of the night.

### 7. Writers get the checker's checklist (adopt)

**What to change.** Add these lines to the briefs:
- **Spec writer:** "Before you finish, grep this page and its linked pages for the same subject. List every
  user-decided statement you touched. Tag only your new words as overnight. Keep '(was: ...)' on every changed
  user-decided line."
- **Map writer:** "Run `count_s_q.py` for the counts (no deltas by hand). Grep your lines for 'is built' and
  'are built', and write 'written, not compiled' unless the batch build ran. Open each test you tag to check it fits."
- **Every code writer:** "For each new test, cite the log file and line where it failed on the old code."

**Evidence.**
- Spec passes 3, 4 and 5 each took 2 rounds. The writes took 1-2 min and the checks 4-6 min; each then needed a lead
  fix (4 min) and a re-check (2-3 min), per timings.md rows 3494 and 3506.
- Pattern K: 18 checks reported "map / spec not updated". Map W1, W2 and W3 each took 2 rounds.
- PF2-LIGHTS and PF3-RECORD cited their proof lines, and their checks confirmed in seconds.

**Saves (estimate).** 6-10 min per spec pass (the lead fix plus the re-check), so 20-30 min over tonight's 3 passes.
Part of each map fix round (MAP-W2-FIX took 2 + 3 min; W1-FIX was longer).

**Effort.** Rough guess 5 min to write the lines.

**Risk.** Low. It is a self-check, and the independent check ("How we work" step 4) still runs.

**Recommendation: adopt.**

### 8. Overlay check for guards and map passes (adopt)

**What to change.**
- A script `tools/overlay_check.py <base> <branch>...`. It uses `git merge-tree --write-tree`, which writes no refs,
  to merge all of a wave's branches.
- It checks the result out into a throwaway folder under `E:\RustBuild\` (never C:), runs the Python guard tests and
  the map guard (no cargo), prints the hits per branch, then deletes the folder.
- The lead runs it before a guard or map pass is called done.

**Evidence.**
- GUARDS took 3 rounds, 22:37-23:22: write 7 min, check 10, applies 20 + 12, re-checks 8 + 7 (timings.md row 3495).
- After 2 applies the guard was still red on other branches' text.
- MAP-W2 checked against an overlay of all branches and needed no repeat round for that cause. GUARDS and MAP-W3 did
  not use an overlay, and each needed another round.

**Saves (estimate).** GUARDS in 1 round instead of 3: about 25-35 min (one apply and one re-check fewer, at least).

**Effort.** Rough guess 10-20 min for the script, plus one check (timings.md: independent code review, 4-7 min).

**Risk.** Low. A merge conflict in the overlay shows up as output, not as a change to any branch.

**Recommendation: adopt.** It repeats what already worked for MAP-W2.

### 9. Fix a known red base test before fan-out (adopt)

**What to change.** Before a fan-out, the lead lists the red tests from the latest compile check. Any red test in a
crate that a brief must run (item 1's RUN TESTS OF) gets one small fixer first. That fixer runs beside the trace
scout, so it adds no wall time.

**Evidence.**
- `device_pack/tests/connections.rs:391` blocked the core tests for 5 PF agents: PF-TEXT, PF2-GRAPH, GRAPH2, PF2-CC
  and PF2-LIGHTS.
- Each of them patched it locally, and PF2-CC put a core test in the ui crate because of it.

**Saves (estimate).** A few minutes per agent across 5 agents, plus one wrong-crate finding avoided. Small on the
wall.

**Effort.** 3-16 min (timings.md rows tonight: Sonnet fix with cargo in a warm folder).

**Risk.** Low.

**Recommendation: adopt.** It is cheap, and it runs in parallel with item 2.

### 10. Confirm a contract per section (try once)

**What to change.**
- After a contract fix, one Opus confirmer per section group runs at the same time. Each gets the list of names and
  data shapes it must cross-check against other sections.
- Then one short whole-contract pass checks names and shapes only.

**Evidence.**
- The contract chain ran 18:06-19:30, about 80 min at 2-5 agents.
- CONTRACT-REVIEW took 55 min.
- Round 2 took CONTRACT-FIX2 20 min, then CONTRACT-CONFIRM2 39 min (timings.md row 3464).
- The wave 2 addendum took 84 min against a guess of 30-45.

**Saves (estimate).** A 39-min confirm down to about 10-15 min, plus a short final pass. That is about 25 min per
round, and 25-50 min for a contract with two fix rounds.

**Effort.** None (brief shape).

**Risk.** Medium. A clash between sections could slip through; the final names-and-shapes pass is there for that.

**Recommendation: try once.** It is cheap to try on the next contract, and it can be dropped if the final pass finds
clashes.

### 11. Map lines as a report block, one map owner (ask the user, then try once)

**What to change.**
- Each agent ends its report with a fixed `MAP LINES` block: page | section (2, 3, 4, 5, 10, 11) | line.
- One map owner applies all the blocks on the merged tree. That owner then recounts with `count_s_q.py`, moved from
  the scratchpad into `tools/`.
- Agents no longer edit the map pages on their own branches.

**Evidence.**
- Map W1, W2 and W3 each took 2 rounds (21:11-23:03, 23:43-00:20 and 01:43-02:24).
- W2 conflicted with stage1 on 11 hunks across 4 pages. PF-CONV, PF2-LC, GRAPH2 and PF4-WALK each edited page 16 on
  their own branch.
- 18 checks reported "map not updated".

**Saves (estimate).** Most of the map fix rounds and the page-16 conflicts: rough guess 30-45 min over a night like
this one. It also shrinks the lead's backlog.

**Effort.** Rough guess 15-20 min (move the script, write a small apply helper, one check).

**Risk.** Medium.
- CLAUDE.md rule 6 says "each agent adds its own entries" and that the map is updated before the batch's commit.
  With this change the agent still writes its own entries, but in its report, and the pages change at the merge.
- The map guard test is red on an agent's branch until the block is applied. Agents run only their quick own-tests,
  so this shows at the batch run, after the apply.

**Recommendation: ask the user, then try once.** It changes how a user rule is carried out.

### 12. Per-owner merge batches (try once)

**What to change.** Merge a wave in batches by owner group. The next wave's writers start as soon as the branches
they read from are merged, not after the whole merge.

**Evidence.**
- WAVE1-MERGE (Opus) took 17 min for 18 branches, 20:14-20:31 (timings.md row 3475). During it, 1-3 agents wrote.
- Wave 2's ADD-A/B/C started at 20:31.
- The box later merged in batches 8-12 (5, 4, 12, 19 and 5 min).
- The process rules (2026-12-20, rule 4) already ask for smaller merges.

**Saves (estimate).** 5-15 min per wave.

**Effort.** None (merge order).

**Risk.** Low. Waves 1-2 had no per-merge compile (the crates compiled only at checkpoints), so batching adds no
compile checks there. Later in a stage, each batch's compile check (fmt + clippy, 4-5 min) eats part of the saving.

**Recommendation: try once.**

### 13. Save the PC status sample to a file (adopt)

**What to change.** The status-window script on DISPLAY6 appends one line per redraw (time, CPU %, free memory,
count of cargo and rustc processes, agents writing) to a log on E:, as the box already does with `cpu-samples.log`.

**Evidence.** No PC CPU log exists. Every build-wait figure tonight is inferred. The one direct measurement is
BOX-BASELINE2's 7-min build at 100% CPU.

**Saves.** No time directly. The next study gets real build-wait numbers, so items 6, 12 and 14 can be judged on data.

**Effort.** Rough guess 5-10 min.

**Risk.** None.

**Recommendation: adopt.**

### 14. A second box folder for regenerations (not now; ask the box first)

**What to change.** Run the C-chain regenerations that do not depend on the F1-F5 fixers (action ids, golden JSON)
in a second VM folder while the fixers finish.

**Evidence.**
- The C chain ran on one VM from 01:27 to past 03:43.
- Its regenerations are the last step and gate the pf/all bundle.
- The box's agreed capacity (helper-box note, 2026-12-23) is 1 heavy VM job at a time, because the build is
  serial-bound, plus 1 native-check beside it and up to 4 read-only reviews. The VM has 16 vCPU and 24 GB.

**Saves.** Unknown. No timings exist for the regenerations alone.

**Effort.** Ask the box Claude first. Box jobs cost tokens too.

**Risk.** Medium. A second heavy job on the VM may simply slow both.

**Recommendation: not now.** Only if the box says the regenerations are light, non-cargo runs. The lead decides, after
talking with the box.

### 15. A cheaper model for checks and re-checks (no, for speed)

**Evidence.**
- Since 17:00, Opus ran 70 of 72 checks (886 agent-min) and 29 of 31 re-checks (119 agent-min). I re-cut
  `agents.json` by label and model to get these.
- The Opus re-checks were already short (2-8 min), and the map re-checks already ran on Sonnet (0.3 and 0.5 min).
- The Opus spec checks found a blocker or a should-fix on every pass, including user-decided contradictions.
- `rounds.md` pattern J found no chain that the model slowed.
- The Sonnet median of 3.2 min against the Opus median of 10.7 min is not a fair comparison, because Opus did the
  harder work.

**Saves.** Little wall time. The real saving would be tokens.

**Risk.** Medium for spec and code checks, which tonight found real problems.

**Recommendation: no, for speed.** Keep the current mix: Opus for checks of new shared owners, code and the spec;
Sonnet where it already runs. Re-checks of a short, listed set of findings on Sonnet could be offered to the user as
a token question, not a speed-up. The model for the independent re-trace is the user's and the lead's choice.

## Rejected (not speed-ups, because each breaks a rule)

- Dropping the independent re-check or re-trace ("How we work" step 4).
- Letting a fixer edit another group's file to save a round (one owner per file). Items 2 and 9 remove the need.
- Building or running full suites per agent, or more than 4 heavy builds at once (process rule 6; PC load limits).
- More than 20 agents. Queue the extra ones instead; the cap was passed twice tonight.
- Merging without the compile check where crates compile.
- Changing a user-decided statement without asking, or answering a held safety question without the user.
- Switching models without evidence (item 15).

## Housekeeping the numbers call for (not speed-ups)

- **timings.md rules of thumb.** Working standard 7 asks for a re-check after each batch. These rows are wrong or
  missing:
  - Split the agent row by model and cargo: Sonnet, no cargo 1-4 min; Opus fix with cargo 14-25 min.
  - Opus check: 5-10 min for a small branch, 45-60 min for a whole wave group.
  - A write, check, apply and re-check chain: about 2 times the write step.
  - Compile check plus full crate suites: 10-15 min.
  - A contract plus two fix rounds: 55-110 min.
  - A wave: 50-85 min, not about 10.

  timings.md also has no rows after 02:11. PICCMP-S1, the PF chain and the box's C chain are not logged, against the
  rule to log a row in the same turn the step ends.
- **ZIPFENCE.** It ran 04:17-04:28 while its safety question (refuse a typed zip outside the test home) was still
  held for the user (`waits.md` section 4). The lead should check whether that was intended. The overnight authority
  keeps safety items waiting.
- **Box answers.** Three times an answer waited for a box job's full file, when its part A/B/C results had already
  come in. Read the parts as they arrive.

## Unverified

- How often checks found real blockers (check yield) was not measured per check. Items 6 and 15 assume that the big
  checks are worth keeping, and the spec checks' record supports that.
- Agent minutes include cargo and machine waits; thinking time and build time were not separated (see item 13).
- About 10 SLOT-CHECK lines and 153 unlabelled agents are missing from the counts behind item 5.
- Every "Saves" figure is my estimate built from tonight's rows. None is a timings.md quote.
