# FLOW-WAITS: where work waited or the PC/box sat under-used (2026-12-23 18:25 to 2026-12-24 05:03)

Sources read: 100+ SLOT-CHECK lines (monitor outputs b*.output in the task folder, small files only; four 5 GB outputs
and a 1 MB one were skipped, they hold no SLOT-CHECK), stage1/LEAD-CHECK.md, handover sections 15-19, BOX-BASELINE2.md.
Not verified: CPU load per build (no CPU samples for the PC; only one box note). Items marked (inferred) are from the
check lines and handover wording, not a direct measurement. Checks are every 5 min; "N of 20" = agents that wrote in the last 4 min.

## 1. Agents per 5-minute check (the cap is 20)

| Stretch | Typical agents writing | What was running |
|---|---|---|
| 18:25-19:05 | 2-5 (one spike 17 at 18:40) | CONTRACT-FIX/CONFIRM chain, FX-* batches in bursts |
| 19:10-20:06 | 9-19 | wave 0 and wave 1 writers + FQ-* fix queue (good use) |
| 20:11-20:26 | 1-3 | WAVE1-MERGE alone (10-15 min single-file merge) |
| 20:31-22:31 | 8-21 | wave 2 PC groups, ADD-*, FX-*, SYNC; hit 21 of 20 twice (21:26, 22:31) |
| 22:46-23:56 | 2-6 | guards/REMOVE/B-FINAL/FIXTURES checkpoint-B tail |
| 00:01-02:57 | 1-5, mostly 1-2 | box doing job 69 (wave 2 merge + C cleanup); PC: J61-FOLLOW 1..5, MAP-W2/W3, DOCS-END, PICCMP-S1 |
| 03:12-04:43 | 4-12 | PF round 1/2/3 (UI faults), IDEA-* |
| 04:48-04:58 | 3-4 | PF5/PF6, START-ORDER |
| 05:03 | 20 | audits start (glossary, help, what's new) |

Count of checks with 2 or fewer agents: about 33 of 110 (roughly 3 hours), nearly all between 23:41 and 03:07 and in
two smaller dips (18:30, 20:26). Overnight the cap was 20 and 1-2 agents wrote for 3 h: the PC side was idle while the box did the C chain.

## 2. Chains where one step waited on another

1. J61-FOLLOW rounds 1-5 (00:06 to 01:42, 95 min, 1-2 agents). Each round = writer, then RECHECK, then a new round
   (FOLLOW-2 .. FOLLOW-5). Every round alone on the same group of files (ids canonical, add_inputs, Device Pack).
   Rounds found new problems in what the last round touched. Could split: the five items (ids, add_inputs signature,
   Device Pack order, caller mapping) by file owner and run the checks of round N while round N+1 writes the separate items. Rule risk: one owner per file stays; split by file, not by round.
2. The C chain on the box (01:27 to at least 03:43, still open at 04:00): merge batches 8-12, then F1-F5 fixers, F5b,
   job61-follow, item 14, CARRY patches, D1 page gate, D1 proof, regenerations, item 4 renames, then checkpoint C.
   The box VM (16 vCPU, 24 GB) is one machine; the handover shows the checkpoint, the end-of-stage build, the trial
   picture compare and every PC fix that needs the box tree all waiting behind it. The "C regenerations" are the last
   step and gate the pf/all bundle ("after its C regenerations"). Could split: regenerations that do not depend on
   F1-F5 (action ids, golden JSON) could run in a second VM folder while fixers finish, if the box has one (inferred: one warm tree).
3. Trial build and picture compare started late: PICCMP-S1 ran 02:27-02:57 (one agent), found 19 UI faults + 1 safety item at 03:12.
   The picture compare needs a program that builds, so it waited for wave 2 + checkpoint B/C-level compile on the box;
   the faults (text, lights, library, convert window) are independent of the C cleanup and were found about 4-5 h after wave 2 was written (21:25 to 02:27).
   A trial build off the box's earliest compiling tree (the box compiled whole workspace by 01:27) could have run
   the compare an hour earlier, and PF fixers would have used the 03:00-05:00 dip.
4. WAVE1-MERGE (20:11-20:36): one merge, 1 agent writing for 25 min, while PREP-* started at 20:16 (good) but wave 2 writers
   ADD-A/B/C waited for the merge (20:31). Merging in per-owner batches earlier (as the box did later with batches 8-12) would have started wave 2 earlier. (inferred)
5. Contract review to confirm (18:06 to 19:30): 80 min with 2-5 agents (CONTRACT-FIX, CONFIRM, FIX2, CONFIRM2 in series). Each fix pass was
   followed by a confirm pass that read the whole contract. Splitting the contract by section (3.x groups) for confirm would let
   confirm run per section at once. Wave 0 writers started 19:05-19:10 before confirm finished (good overlap).
6. MAP-W2 -> CHECK -> FIX, MAP-W3 -> FIX -> RECHECK, DOCS-END -> CHECK: a three-step chain each (00:01-00:16, 01:47-02:02, 02:07-02:27).
   MAP-W2 and MAP-W3 touch different map pages; they could be one parallel pass per page group, with one check agent per group.
7. Review fixes on wave 1: job 45 review (20:11) -> fixes in ADD/F-* (20:31-21:16) -> APPLY -> RECHECK (21:01-22:06): the apply+recheck chain shows 8-13 agents but 3-4 of them are CHECK/RECHECK waiting on one writer (inferred from names).

## 3. Builds and tests waiting for CPU

- Only direct evidence: BOX-BASELINE2: the release build took 7 min because other box jobs compiled at the same time (CPU 100%, 2-4 cargo processes, shared sccache), "time is NOT a clean build time". The test run alone took 9 min at 0-7% CPU.
- The warm build folders are one-at-a-time by design (j3, j3b, split-rust1/2 named in handover section 15 for the compile fixers); the user's PC load rule allows 4 heavy builds. The COMPILE-B/MERGE-B2 phases (21:26-23:16) show 2-3 agents on cargo while 14-21 agents wrote; so build, not writing, was the limit then (inferred, no CPU numbers).
- No CPU log for the PC exists in what I read (the status window on DISPLAY6 shows it live but is not saved). A saved 30 s CPU/agent sample file (the box already makes one: cpu-samples.log) would turn "inferred" into a number. The speed-up: save the PC's status-window sample line to a file, not only the window.

## 4. The lead's turn-around on questions

From LEAD-CHECK time stamps (quick):
- Box job 26 review reported 18:01-18:06; decisions reached the contract (CONTRACT-FIX2 started 19:05). About 60 min, with the decisions made in the batch at 19:28 (wave 0 reports).
- Wave 1 writers' questions 19:45 -> answers 19:48 (3 min). Review-part RF 19:48. Job 45 review 20:11 -> decisions 20:11-20:50. All good.
- Overnight: 00:45-01:02 answers within 3-5 min each; 02:24-02:57 batch answers; 04:44-04:46 within 2 min.
- Slowest: waiting questions that need the user: Q7 (Run keeps its prompt) held until 21:30; U1-U4 and the morning
  list; the safety question (refuse a typed zip outside the test home) waits for the morning; Q "key decisions about install" answered 21:15 as a bulk "approved as recommended". Overnight authority removed most waits; the only held item is the zip-fence safety rule (ZIPFENCE ran anyway, 04:17-04:28, so it was built before the user decided: check that is intended).
- User questions 19-21 answered 19:53 stopped nothing (writers kept going, flagged).
- Gap to fix: questions asked of the box and answered by "job N" file need the lead to read a file; 3 times the answer waited for the job's full file instead of part A/B/C results that came first (parts at 18:01, 18:04, 18:06 came in 5 min steps, good).

## 5. Speed-ups that keep the rules (one owner per file, tests that fail on old code, user approvals, 4 builds, 20 agents)

| # | Change | Saves (estimate, no timing data yet beyond the stretches above) | Rule check |
|---|---|---|---|
| 1 | When fewer than 5 agents wrote in two checks in a row, the SLOT-CHECK itself lists the next independent pieces from the plan (names only) | the 00:01-03:07 stretch (about 3 h at 1-2 agents) | no rule broken; the lead still asks nothing new |
| 2 | Split a repair round by file owner: RECHECK of part 1 runs while part 2 writes (J61-FOLLOW 1-5) | about 40-60 min of the 95 | one owner per file kept |
| 3 | Start the trial build and picture compare on the first compiling tree, not after the C chain | 4-5 h earlier faults; PF fixers use the dip | build counts still within 4; install still waits for the end-of-stage build |
| 4 | A second box tree/VM folder for regenerations and fixture runs that do not depend on the fixers | shortens the C chain | memory limit of the VM (24 GB) must be checked first; 4-build cap |
| 5 | Merge wave 1 in per-owner batches (as the box did for batches 8-12), start wave 2 writers when their owners merge | up to 25 min | merge order kept in the contract |
| 6 | Confirm the contract per section, not as one read | 30-60 min (18:06-19:30) | none |
| 7 | One check agent per map page group instead of MAP-Wn -> CHECK -> FIX | 15-20 min per map pass, three passes | map guard test still runs at the end |
| 8 | Save the PC status sample (CPU, memory, compilers) to a file every 3 min | gives real build-wait numbers | none |
| 9 | When the cap is exceeded (21 of 20 at 21:26 and 22:31) queue the extra agents instead of counting | avoids a stall | cap 20 honoured |

Not a speed-up (rejected): skipping the RECHECK after an apply, running the full test suite per fixer, starting more than 4 cargo builds, building before a batch, or answering a held safety question without the user.

## 6. Caveats

- Counts come from "wrote in the last 4 min", so an agent thinking or waiting on a long tool run looks idle; "1 of 20" can still be a 20-min box job or build. Where the box ran a job (job 69) the PC count says nothing about the box's load.
- Some check lines (18:50, 19:20, 19:50, 20:21 and others) were in files I could not list fully; the table above skips about 10 checks.
