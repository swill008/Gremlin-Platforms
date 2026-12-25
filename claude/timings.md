# How long things take (user 2026-10-09)

Measured times, so estimates match reality. Add a row when a step finishes:
start and end from the clock, not a guess. Use the medians here when quoting
a time to the user.

## Rules of thumb (from the rows below, rechecked 2026-12-21 against that day's ~115 rows)
- **Recheck 2026-12-25 (evening):** warm release + installer 2-3 min (keep 3-5); post-build without pictures 20-22 min (now 17-22 min); Opus merges 17-29 min (keep 20-46); Opus agent fixes with release rebuilds 50 min (V-FIX; budget 30-40 was low when 3 rebuilds are needed); Sonnet small fixes 10 min; read-only Opus studies 9 min (keep 8-12). Box writers stall when the VM disk is under its floor: check box-load.md disk before briefing.

| Kind | Rows | Took vs estimate | Quote |
|---|---|---|---|
| Agent fix / feature / docs | 36 (+ ~115 on 2026-12-21) | about 1/4 to 1/3 | 3-8 min per agent; a batch of parallel agents ~10 min. 2026-12-21 Rust fixes without cargo: 1-4 min (est 3-8); with core cargo: 6-16 min (first build ~6 min); Opus new shared owner or feature: 10-16 min; Opus fixes with cargo: 14-25 min (2026-12-24, work-flow review) |
| Comment rewording sweep (no cargo), 30-170 files (2026-12-21 COMMENTS-*, OLDNAMES-*, HELD-*, TESTS-*) | ~25 | about 1/4 of the 8-15 min guesses | 2-4 min typical, 1-8 min range (~1 min per 10-25 files for a script-assisted pass; 8 min for 87-115 files read by hand). Round two over leftovers: 1-2 min |
| Polish pass over a sweep's diff (POLISH-*, TESTS-OP-*) | ~8 | about 1/5 of the 3-10 min guesses | 1-3 min; under 1 min when only ~200 lines are read |
| Read-only scout (Sonnet) | ~12 | about 1/3 of the 5-10 min guesses | 1-4 min; up to 6 min when tracing callers to the screen or sweeping the whole tree |
| Independent code review (Opus, read-only) | ~6 | about 2/3 of the 5-10 min guesses | 4-7 min for a few commits; Sonnet reviews 3-7 min; an Opus check of a contract or wave item: 5-15 min, up to about 21; an apply 3-15 min; a re-check 2-10 min (2026-12-24, work-flow review) |
| Merge of N branches, lead (script for conflicts) | 3 (2026-12-21) | no estimate given | ~4 min for 5-8 branches with up to 5 conflicts; add the compile check (fmt + 3 clippy, ~4 min) and 5-20 min per compile or test fix when splits or merges break a crate (FIX-UIQT / FIX-APPOS 20 min each) |
| Refactor | 12 | about 1/2 | 5-10 min per agent |
| Review / read-only study | 3 | about 1/10 | 5-10 min with parallel agents |
| Full test run + lint | 14 (+ 2026-11 rows) | on target | 8-10 min from 2026-11 (~10,000 tests; parts near the 10-min part limit, use GREMLIN_TEST_PART_LIMIT=2400); was 5-6 min |
| Rust port agent (one module + tests, cargo fmt/clippy/test) | 8 (2026-12-11: E-CORE, E-WIRE, R-DRIVERS, R-FINGER, R-INPUT, R-PROFILE, R-HOUSE, R-DENY) | about 1/5 of the 20-40 min guesses | 5-10 min per agent |
| Stage F Python split (pure move + test re-points) | 9 (2026-12-11, W-* agents) | on target to 2x | 5-10 min small, 10-25 min for 2 splits or 50+ test files |
| Window/module split, pure move with before/after screenshots (to-do 224) | 11 (2026-12-20 SPLIT-*) | about 1/4 of the 60-90 min guesses | 5-15 min a small window or Rust module, 15-35 min a 3,000-6,000-line window |
| Planning and build chains (re-measured 2026-12-24, work-flow review; replaces the inflated 45-60 min check and 1.9 times chain factor) | J61-FOLLOW, contract fix rounds, wave rows | the earlier rows overstated spans | Sonnet non-cargo fixes and docs 1-4 min; compile check plus the crate suites 10-15 min; a contract with two fix rounds 55-110 min; a wave 50-85 min; a checked item about 2 times its write time on the wall (2026-12-24, work-flow review) |
| CI on a push | 3 (2026-10-09); 2026-11-23 runs 23-26 min | on target | ~25 min (3 parts, 2026-11-23) |
**Recheck 2026-12-24 (~40 rows of the trial 8b check and trial 9 assembly):**
- Agent fix, no cargo (Sonnet): 1-5 min against 3-8 min guesses (about 1/2); a fix + Sonnet check workflow 5-8 min wall.
- New item kind or design writer (Opus): 20-30 min against 45-90 min guesses (labelled frames 29 min, world core 26 min); with an Opus check + apply round 50-70 min wall.
- Multi-branch merge with compile + targeted tests + an Opus check + apply (MERGE9, WMERGE, FINALA): 45-75 min wall; a Sonnet merge + suites + Sonnet check (INT9, FINALB): about 20 min.
- Full four-line Rust suites + QML in a warm folder: 12-15 min; a release build in a warm release folder 4 min, from cold or after big merges 8-15 min; the behaviour suite 2-2.5 min.
- Live check of a trial build (four checkers + verifiers): 11 min wall; prep docs agents 2-4 min each.
- Lesson: two cargo test runs at once in ONE build folder make plugin_elite fail ("Access is denied"). From 2026-12-24 ~19:12 (the user, question 56 a): full suites run one per build folder, several folders at once; part 3's suites are the one-time proof. If Elite errors show up anyway (the user ~19:14: "we can just run it sepratly if it comes down to that. its much better than hoggin a full machine for an hour."), run the workspace line with --exclude gremlin_plugin_elite in parallel and the gremlin_plugin_elite tests alone afterwards; never fall back to one suite at a time. (~19:16 the user: "I mean we can run the elite plugin in tests, speratly." = the Elite tests are run on their own only when they give errors; the lead first misread it as always, and the user said "that is not what I said".)

Notes on 2026-12-21 rows: agents' own clock readings were sometimes unreliable
(several rows say "agent clock unclear" or give a took shorter than the clock
span); the Took values are used as given, so treat the ranges above as
approximate and the short ones (under 1 min) as lower bounds. Rows are
Sonnet unless named; "no cargo" means the agent did not build, so a compile
fix may follow in the batch build.

End to end, a batch is: agents (~10 min) + lead checks and map (~5 min) +
full run (~5 min) + commit/push (~2 min) + CI (~10 min, in the background).
Not yet timed: the lead's own steps (planning, applying results, tracker and
progress updates). Log those from now on so whole-batch quotes are measured.

| Date | Task | Kind | Estimated | Took | Notes |
|---|---|---|---|---|---|
| 2026-10-09 | Full run `run_tests.py --random-order` + lint | test | ~5 min | 6 min | 6 parts ~4 min, lint ~1.5 min; part 6 stalled once under load (to-do 47) |
| 2026-10-09 | Fix 2 small test failures (colour tokens, Help loader) | fix | 5 min | ~4 min | lead alone |
| 2026-10-09 | One Button Map window smoke (`flows`) alone | test | — | 7 s | 34 s+ under full-run load |
| 2026-10-09 | CI run on a push (Gremlin-Platforms branch) | ci | 10–15 min | 10 min | 08:22–08:32 |
| 2026-10-09 | Fix + prove a flaky test (FX2 twin pack, 3 files) | fix | ~5 min | 4 min | 08:32–08:36 |
| 2026-10-09 | Full run + lint (second today) | test | ~6 min | 4 min | 08:34–08:38, all 6 parts green |
| 2026-10-09 | Help list (S138): spec, build, screenshots, 10 tests (1 agent) | feature | 25–30 min | 10 min to built + tests (08:40–08:50 incl. full run) | lead built, HL-tests 5 min |
| 2026-10-09 | Full run + lint (third today) | test | ~5 min | 4 min | 08:46–08:50, all green |
| 2026-10-09 | Help gap audit: all 10 spec pages vs Help (3 read-only agents) | research | ~10 min | 5 min | 08:53–08:58 |
| 2026-10-09 | CI run on a push | ci | ~10 min | 10 min | 08:50–09:00, green |
| 2026-10-09 | Undo Delete Mode per S46a: 9 tests, 1 gap fixed (UDM) | fix | ~25 min | 4 min | 09:09–09:13 |
| 2026-10-09 | Options reveal (SM-options) | feature | ~25 min | 4 min | 09:09–09:13 + Pulse switch |
| 2026-10-09 | Help: Getting started 3 passes, 8 new topics (HW-start) | docs | ~35 min | 5 min | 09:09–09:14 |
| 2026-10-09 | Main window reveal + Pulse (SM-main) | feature | ~30 min | 6 min | 09:09–09:15 |
| 2026-10-09 | Help: Options + Device Library 3 passes, 10 new topics (HW-options) | docs | ~35 min | ~6 min | 09:10–09:15 |
| 2026-10-09 | Help side of links + link-resolve test (SM-help) | feature | ~30 min | 6 min | 09:09–09:15 |
| 2026-10-09 | Help writers 3-5 (home, tools, config) | docs | ~35-40 min | ~6 min each | 09:09–09:15 |
| 2026-10-09 | Full run + lint (fourth today) | test | ~5 min | 4 min | 09:18–09:22, all green |
| 2026-10-09 | CI run on a push | ci | ~10 min | 12 min | 09:23–09:35, green |
| 2026-10-09 | Release workflow (build + publish) | release | ~15 min | 4 min | 09:35–09:39 |
| 2026-10-09 | MessageLine (P-message) | feature | ~15 min | 2 min | 09:47–09:48 |
| 2026-10-09 | Wording fixes to-do 56 (W56) | fix | ~15 min | 2 min | 09:47–09:48 |
| 2026-10-09 | SearchBox (P-search) | feature | ~20 min | 3 min | 09:47–09:50 |
| 2026-10-09 | SectionHeading, EmptyState, UndoBar (P-pieces) | feature | ~20 min | 4 min | 09:46–09:50 |
| 2026-10-09 | DangerButton + ConfirmDialog (P-confirm) | feature | ~20 min | 4 min | 09:46–09:50 |
| 2026-10-09 | FilePicker + folder memory (P-picker) | feature | ~20 min | 5 min | 09:47–09:52 |
| 2026-10-09 | Program map guard test (MAP-guard) | test | ~10 min | 1 min | 09:53–09:54, 96 files unmapped |
| 2026-10-09 | Profile recovery copy to-do 55 (R-copy) | feature | 30-40 min | 9 min | 09:47–09:56 |
| 2026-10-09 | Phase B tools2: 5 windows onto shared pieces (B-tools2) | refactor | ~25 min | 7 min | 09:51–09:58 |
| 2026-10-09 | Phase B opts: Options + Help onto shared pieces (B-opts) | refactor | ~25 min | 8 min | 09:51–09:59 |
| 2026-10-09 | Map catch-up pages 03-05 (MAP-2) | docs | ~15 min | 5 min | 09:55–10:00 |
| 2026-10-09 | Phase B lib: Device Library windows (B-lib) | refactor | ~25 min | 9 min | 09:51–10:00 |
| 2026-10-09 | Map catch-up pages 01, 02, 09 + README (MAP-1) | docs | ~15 min | 7 min | 09:55–10:02 |
| 2026-10-09 | Map catch-up pages 06, 07, 08, 10 (MAP-3) | docs | ~15 min | 7 min | 09:55–10:02 |
| 2026-10-09 | Phase B main: main window + Home pages (B-main) | refactor | ~25 min | 9 min | 09:56–10:05 |
| 2026-10-09 | Phase B tools1: History, Calibration, Module Setup, Device Pack (B-tools1) | refactor | ~25 min | 14 min | 09:51–10:05 |
| 2026-10-09 | Phase B config: 7 QML + 2 models step labels (B-config) | refactor | ~25 min | 15 min | 09:51–10:06 |
| 2026-10-09 | Help text update part 1 (HF-1) | docs | ~15 min | 5 min | 10:07–10:12 |
| 2026-10-09 | Help text update part 2 (HF-2) | docs | ~15 min | 2 min | 10:08–10:10 |
| 2026-10-09 | Map entries from Phase B (MAP-fin) | docs | ~15 min | 5 min | 10:08–10:14 |
| 2026-10-09 | Title bar shows version (to-do 57, lead) | feature | ~5 min | 6 min | 10:15–10:21 |
| 2026-10-09 | Phase B map: Button Map windows (B-map) | refactor | ~25 min | 27 min | 09:51–10:18 |
| 2026-10-09 | Journey j02 to shared question (J-modes) | test | ~10 min | 1 min | 10:27–10:28 |
| 2026-10-09 | Journey j05 + layers golden (J-map) | test | ~15 min | 2 min | 10:27–10:29 |
| 2026-10-09 | Final full run + lint for the batch | test | ~5 min | 5 min | 10:29–10:34, all green |
| 2026-10-09 | Full run (chipRows + View Full Help) | test | ~5 min | 6 min | 10:49–10:55, all green |
| 2026-10-09 | Device Library toolbar button (DL-tool) | feature | ~10-15 min | 4 min | 10:58–11:02 |
| 2026-10-09 | Full run (titles + toolbar), after fixing the title test crash | test | ~5 min | 5 min | 11:12–11:17, all green |
| 2026-10-09 | Plugged-in by id: shared check + Delete Device (ID-check) | fix | ~15 min | 4 min | 11:20–11:24 |
| 2026-10-09 | Plugged-in by id: Button Map cover, Module Setup (ID-map) | fix | ~15 min | 4 min | 11:22–11:26 |
| 2026-10-09 | Plugged-in by id: Device Library + copy (ID-lib) | fix | ~15 min | 8 min | 11:21–11:29 |
| 2026-10-09 | Id not name: Auto Mapper + Device Pack (ID-misc) | fix | ~12 min | 6 min | 11:24–11:30 |
| 2026-10-09 | Map entries for the id batch (MAP-id) | docs | ~8 min | 3 min | 11:30–11:33 |
| 2026-10-09 | Full run (plugged-in by id batch) | test | ~5 min | 5 min | 11:30–11:35, all green |
| 2026-10-09 | Device classes: Library callers (CLS-lib) | refactor | ~20 min | 5 min | 11:40–11:45 |
| 2026-10-09 | Device classes core + guard (CLS-core) | refactor | ~25 min | 6 min | 11:40–11:46 |
| 2026-10-09 | Twins: export by id (TW-export) | fix | ~15 min | 3 min | 11:45–11:48 |
| 2026-10-09 | Twins: device list by id (TW-list) | fix | ~15 min | 3 min | 11:45–11:48 |
| 2026-10-09 | Device classes: other callers (CLS-rest) | refactor | ~20 min | 9 min | 11:40–11:49 |
| 2026-10-09 | Twins: Device Pack window (TW-window) | fix | ~20 min | 6 min | 11:44–11:50 |
| 2026-10-09 | Map entries classes + twins (MAP-cls) | docs | ~8 min | 2 min | 11:50–11:52 |
| 2026-10-09 | Full run (classes + twins export) | test | ~5 min | 5 min | 11:50–11:55, all green |
| 2026-10-09 | Import by id: window (IM-window) | fix | ~15 min | 2 min | 11:53–11:55 |
| 2026-10-09 | Import by id: Python (IM-py) | fix | ~12 min | 6 min | 11:53–11:59 |
| 2026-10-09 | Full run (twins + import by id) | test | ~5 min | 5 min | 11:59–12:04, all green |
| 2026-10-09 | Class table tidy-up + vJoy by id (CT-table) | refactor | ~10 min | 4 min | 12:13–12:17 |
| 2026-10-09 | Class table: Copy/Swap one rule (CT-callers) | refactor | ~10 min | 3 min | 12:13–12:16 |
| 2026-10-09 | Full run (class-table tidy-up) | test | ~5 min | 5 min | 12:16–12:21, green except the 2 import test errors fixed after |
| 2026-10-09 | Tracker review AU items (TR-au) | review | ~35 min | 3 min | 12:24–12:27 |
| 2026-10-09 | Tracker review older groups (TR-review) | review | ~35 min | ~3 min | 12:24–12:27 |
| 2026-10-09 | Tracker new items since 7 Oct (TR-new) | review | ~35 min | 5 min | 12:24–12:29, 89 items |
| 2026-10-09 | Timing check and rules of thumb (lead) | docs | ~3 min | 3 min | lead alone |
| 2026-10-09 | LD design study: LIB-pattern (read-only agent) | review | ~5 min | 1 min | 12:46–12:47 (36 s) |
| 2026-10-09 | LD design study: LD-trace (read-only agent) | review | ~5 min | 1 min | 12:46–12:47 (58 s) |
| 2026-10-09 | LD design study: PACK-fit (read-only agent) | review | ~5 min | 1 min | 12:46–12:47 (51 s) |
| 2026-10-09 | Timing rule in CLAUDE.md + memory + progress page (lead) | docs | ~3 min | 3 min | 12:46–12:49 |
| 2026-10-09 | LD study review page + progress (lead) | docs | ~5 min | 4 min | 12:48–12:52; whole study 12:46–12:52 = 6 min vs my first quote of 25 |
| 2026-10-09 | LD stand-alone: permanent ids (LD-model) | feature | ~15 min | 3 min | 12:57–13:00 |
| 2026-10-09 | LD stand-alone: module file IO (LD-store) | feature | ~15 min | 3 min | 12:57–13:00 |
| 2026-10-09 | LD stand-alone: action + condition refs (LD-refs-a) | feature | ~15 min | 4 min | 12:58–13:02 |
| 2026-10-09 | LD stand-alone: macro/script/validate refs (LD-refs-b) | feature | ~15 min | 3 min | 12:58–13:01 |
| 2026-10-09 | LD stand-alone: Device Pack + Library copy (LD-pack) | feature | ~20 min | 5 min | 12:58–13:03 |
| 2026-10-09 | LD stand-alone: spec, map, Help (LD-map) | docs | ~15 min | 4 min | 12:58–13:02 |
| 2026-10-09 | LD stand-alone: profile v15 + migration (LD-profile) | feature | ~20 min | 5 min | 12:58–13:03 |
| 2026-10-09 | LD stand-alone: Library, class table, Home card (LD-lib) | feature | ~15 min | 4 min | 12:58–13:02 |
| 2026-10-09 | LD stand-alone: module file header keys (LD-store follow-up) | fix | ~5 min | 1 min | 13:03–13:04 |
| 2026-10-09 | LD stand-alone: macro action + script page refs (LD-refs-c) | feature | ~10 min | 3 min | 13:01–13:04 |
| 2026-10-09 | LD stand-alone: map/spec follow-ups (LD-map) | docs | ~6 min | 1 min | 13:03–13:04 |
| 2026-10-09 | LD stand-alone: stored uid + one resolver (LD-refs-b follow-up) | fix | ~8 min | 3 min | 13:01–13:04 |
| 2026-10-09 | LD stand-alone: page, Save/*, Undo, note (LD-ui) | feature | ~20 min | 6 min | 12:58–13:04 |
| 2026-10-09 | LD stand-alone: Library save keeps v14 rows (LD-pack follow-up) | fix | ~5 min | 2 min | 13:03–13:05 |
| 2026-10-09 | LD stand-alone: Discard reloads the file (LD-ui follow-up) | fix | ~5 min | 2 min | 13:05–13:07 |
| 2026-10-09 | LD stand-alone: merge saves when file differs (LD-store follow-up) | fix | ~5 min | 1 min | 13:06 |
| 2026-10-09 | LD stand-alone: 11 old-behaviour tests moved to new spec (LD-tests) | test | ~10 min | 4 min | 13:03–13:07 |
| 2026-10-09 | LD stand-alone: reload signal + Undo drop on restore (lead) | fix | ~5 min | 2 min | 13:06–13:08 |
| 2026-10-09 | LD: 4 full-run failures fixed + profile copies check (lead) | fix | ~10 min | 6 min | 13:14–13:20 |
| 2026-10-09 | LD: backup moved to first save + full run #3 (lead) | fix | ~8 min | 9 min | 13:21–13:30 |
| 2026-10-09 | LD stand-alone WHOLE BATCH (11 agents, 3 full runs, commit, tracker) | feature | 45-60 min | 36 min | 12:56–13:32 |
| 2026-10-09 | LD card image: spec/map/Help (IMG-doc) | docs | ~8 min | 2 min | 13:45–13:47 |
| 2026-10-09 | LD card image: Python slots (IMG-py) | feature | ~10 min | 2 min | 13:45–13:47 |
| 2026-10-09 | LD card image: carry tests, found 2 gaps (IMG-carry) | test | ~12 min | 2 min | 13:46–13:48 |
| 2026-10-09 | LD card image: menu items + page wiring (IMG-qml) | feature | ~10 min | 4 min | 13:45–13:49 |
| 2026-10-09 | LD card image: card redraw on reload (IMG-py follow-up) | fix | ~4 min | 1 min | 13:49 |
| 2026-10-09 | LD card image: end-to-end test (IMG-e2e) | test | ~12 min | 3 min | 13:46–13:49 |
| 2026-10-09 | LD card image: Library Restore for built-ins (IMG-restore) | fix | ~12 min | 5 min | 13:49–13:54 |
| 2026-10-09 | LD card image: map + Help for Restore (LIB-doc) | docs | ~6 min | 1 min | 13:56–13:57 |
| 2026-10-09 | LD card image: Library window Restore e2e (LIB-e2e) | test | ~12 min | 3 min | 13:56–13:59 |
| 2026-10-09 | LD card image: Library actions audit on built-ins (LIB-audit) | test | ~12 min | 3 min | 13:56–13:59 |
| 2026-10-09 | LD card image: one-write Restore + Import carries layout (IMG-restore follow-up) | fix | ~8 min | 6 min | 13:54–14:00 |
| 2026-10-09 | LD card image + built-in Restore: full run (lead) | test | ~5 min | 6 min | 14:01–14:07, 2 flakes not from this batch |
| 2026-10-09 | History clear flake: cause found, test fixed (FLAKE-hc) | test | ~15 min | 3 min | 14:07–14:10 |
| 2026-10-09 | Clear History reaches every Library Undo (FIX-lu) | fix | ~8 min | 2 min | 14:11–14:13 |
| 2026-10-09 | Full run (Library undo fix) (lead) | test | ~5 min | 6 min | 14:14–14:20, all green |
| 2026-10-09 | OSC audit: 3 read-only agents + Add window pictures | review | ~10-12 min | 3 min | 14:26–14:29 |
| 2026-10-09 | OSC audit report page (lead) | docs | ~5 min | 4 min | 14:30–14:34 |
| 2026-10-09 | OSC history: Add window controls (OSC-hist-ui) | review | ~12 min | 2 min | 14:33–14:35 |
| 2026-10-09 | OSC history: runtime (OSC-hist-run) | review | ~12 min | 2 min | 14:33–14:35 |
| 2026-10-09 | OSC history: upstream GremlinEx design (OSC-hist-up) | review | ~12 min | 2 min | 14:34–14:36 |
| 2026-10-09 | CI Button Map stall: known CI-only stall (CI-bmap) | review | ~15 min | 2 min | 14:33–14:35 |
| 2026-10-09 | CI unsaved-after-plug: test leak in test_validate (CI-b4) | fix | ~15 min | 7 min | 14:33–14:40 |
| 2026-10-09 | OSC: rows + per-input settings (OSC-store) | feature | ~15 min | ~5 min | 14:45–14:50 |
| 2026-10-09 | OSC: module file IO + store reload (OSC-file) | feature | ~15 min | 3 min | 14:42–14:45 |
| 2026-10-09 | OSC: signals, *, Discard, note (OSC-backend) | feature | ~15 min | 3 min | 14:43–14:45 |
| 2026-10-09 | OSC: page model, Add/Import/Listen (OSC-uimodel) | feature | ~20 min | 5 min | 14:43–14:48 |
| 2026-10-09 | OSC: server + per-input behaviour (OSC-run) | feature | ~20 min | 6 min | 14:42–14:48 |
| 2026-10-09 | OSC: windows wiring (OSC-qml) | feature | ~20 min | 7 min | 14:43–14:50 |
| 2026-10-09 | OSC: server settings in Module Setup (OSC-opts) | feature | ~20 min | 7 min | 14:43–14:50 |
| 2026-10-09 | OSC: references by id, packs, Restore (OSC-refs) | feature | ~20 min | 7 min | 14:43–14:50 |
| 2026-10-09 | OSC: profile v16 + move (OSC-profile) | feature | ~20 min | 8 min | 14:43–14:51 |
| 2026-10-09 | OSC: spec, decisions, Help, INTERNAL INPUTS (OSC-doc) | docs | ~20 min | 8 min | 14:43–14:51 |
| 2026-10-09 | OSC: Options button opens OSC Module Setup (OSC-backend follow-up) | fix | ~5 min | 1 min | 14:50–14:51 |
| 2026-10-09 | OSC: Options layout (OSC-opts follow-up) | fix | ~5 min | 2 min | 14:50–14:52 |
| 2026-10-09 | OSC: friendly names by uid (OSC-file follow-up) | fix | ~8 min | 2 min | 14:50–14:52 |
| 2026-10-09 | OSC: port only when profile uses OSC (OSC-run follow-up) | fix | ~8 min | 1 min | 14:51–14:52 |
| 2026-10-09 | OSC: profile v16 + missing bindings never fire (OSC-profile incl. follow-up) | feature | ~20 min | 11 min | 14:43–14:54 |
| 2026-10-09 | OSC: carry-through tests (OSC-carry) | test | ~15 min | 1 min | 14:51–14:52 |
| 2026-10-09 | OSC: Listen TypeError fix in osc_bulk (lead) | fix | ~3 min | 2 min | 14:55–14:57 |
| 2026-10-09 | OSC: end-to-end tests, found Listen bug (OSC-e2e) | test | ~15 min | 5 min | 14:51–14:56 |
| 2026-10-09 | OSC: Device Pack honours pending OSC rows (OSC-refs follow-up) | fix | ~5 min | 2 min | 14:54–14:56 |
| 2026-10-09 | OSC: old tests to new behaviour (OSC-oldtests) | test | ~15 min | 8 min | 14:50–14:58 |
| 2026-10-09 | OSC: ThemedMenu in OscDevice.qml (OSC-qml fix) | fix | ~4 min | 1 min | 15:04–15:05 |
| 2026-10-09 | OSC: e2e test made order-proof (OSC-e2e fix) | test | ~10 min | 2 min | 15:04–15:06 |
| 2026-10-09 | OSC: Module Setup failures traced (OSC-opts) | review | ~10 min | 1 min | 15:04–15:05 |
| 2026-10-09 | OSC: Swap/S106 test setups (FIX-swap) | test | ~10 min | 2 min | 15:04–15:06 |
| 2026-10-09 | OSC: no OSC file on fresh install (OSC-file fix) | fix | ~8 min | 1 min | 15:06–15:07 |
| 2026-10-09 | OSC: backend start test for the fresh-install rule (lead) | test | ~3 min | 3 min | 15:07–15:10 |
| 2026-10-09 | OSC: final full run (lead) | test | ~6 min | 6 min | 15:10–15:16, all green |
| 2026-10-09 | OSC WHOLE BATCH (audit+history 6 agents, build 10+3+5 agents, 2 full runs) | feature | ~60-70 min | 50 min | 14:26–15:18 (build 14:42–15:18) |
| 2026-10-09 | OSC hands-on sender tool (OSC-sender) | feature | ~8 min | 2 min | 15:15–15:17 |
| 2026-10-09 | OSC functional check: 27 real loopback checks (OSC-func) | test | ~15 min | 3 min | 15:15–15:18 |
| 2026-10-09 | OSC spec: lock + Stop release (OSC-spec) | docs | ~6 min | 1 min | 15:17–15:18 |
| 2026-10-09 | OSC: Stop releases held buttons (OSC-stop) | feature | ~12 min | 2 min | 15:17–15:19 |
| 2026-10-09 | OSC functional check: Stop checks + re-run (OSC-func follow-up) | test | ~6 min | 1 min | 15:19 |
| 2026-10-09 | OSC functional report page (lead) | docs | ~3 min | 2 min | 15:21–15:23 |
| 2026-10-09 | Full run (OSC Stop release) (lead) | test | ~6 min | 6 min | 15:20–15:26, all green |
| 2026-10-09 | OSC features: addresses on Button Map + Home (BMAP) | feature | ~15 min | 9 min | 15:31–15:40 |
| 2026-10-09 | OSC features: encoder runtime + hooks (ENC-core) | feature | ~20 min | 5 min | 15:30–15:35 |
| 2026-10-09 | OSC features: zeroconf discovery (ZC) | feature | ~20 min | 4 min | 15:31–15:35 |
| 2026-10-09 | OSC features: feedback runtime + sync (FB-run) | feature | ~25 min | 5 min | 15:30–15:35 |
| 2026-10-09 | OSC features: traffic monitor (MON) | feature | ~20 min | 6 min | 15:30–15:36 |
| 2026-10-09 | OSC features: targets, output, addresses, discovery UI (TGT) | feature | ~20 min | 7 min | 15:30–15:37 |
| 2026-10-09 | OSC features: encoder UI + Import E (ENC-ui) | feature | ~15 min | 6 min | 15:31–15:37 |
| 2026-10-09 | OSC features: feedback list UI (FB-ui) | feature | ~20 min | 8 min | 15:30–15:38 |
| 2026-10-09 | OSC features: Send OSC action + output client (OUT) | feature | ~25 min | 9 min | 15:30–15:39 |
| 2026-10-09 | OSC features: spec, decisions, glossary, Help (DOC) | docs | ~25 min | 9 min | 15:31–15:40 |
| 2026-10-09 | OSC features: carry tests, found 2 gaps (CARRY) | test | ~15 min | 3 min | 15:38–15:41 |
| 2026-10-09 | OSC features: send_osc in build/labels, wording, 2 carry fixes (lead) | fix | ~8 min | 8 min | 15:40–15:48 |
| 2026-10-09 | OSC features: E2E 66 loopback checks (E2E) | test | ~20 min | 5 min | 15:38–15:43 |
| 2026-10-09 | OSC features: sync in Monitor + feedback retry after output off (lead) | fix | ~5 min | 8 min | 15:50–15:58 |
| 2026-10-09 | OSC full functional check 66/66 + report (lead) | test | ~5 min | 3 min | 16:03–16:06 |
| 2026-10-09 | Companion v5 research overview (COMP-research) | research | ~12 min | 2 min | 15:58–16:00 |
| 2026-10-09 | Companion v5 core OSC API (COMP-recv) | research | ~10 min | 2 min | 16:00–16:02 |
| 2026-10-09 | Companion v5 Generic OSC module (COMP-send) | research | ~10 min | 2 min | 16:00–16:02 |
| 2026-10-09 | OSC features: final full run (lead) | test | ~6 min | 6 min | 16:02–16:08, all green |
| 2026-10-09 | Real OSC window screenshots (SHOT) | review | ~10 min | 2 min | 16:11–16:13 |
| 2026-10-09 | OSC look: Button Map style guide (STYLE step 1) | docs | ~6 min | 4 min | 16:18–16:22 |
| 2026-10-09 | Companion export research: not safe (CEXP) | research | ~25 min | 2 min | 16:18–16:20 |
| 2026-10-09 | OSC tabs/Companion/Help spec (DOC) | docs | ~20 min | 3 min | 16:18–16:21 |
| 2026-10-09 | OSC Monitor columns + hover + look (MON) | fix | ~15 min | 4 min | 16:18–16:22 |
| 2026-10-09 | OSC functional check: Companion-style, 88 checks (E2E) | test | ~25 min | 5 min | 16:19–16:24 |
| 2026-10-09 | OSC Help chapter, 33 topics incl. technical reference (HELP) | docs | ~25 min | 7 min | 16:18–16:25 |
| 2026-10-09 | OSC Module Setup tabs + Add Companion (TABS) | feature | ~25 min | 8 min | 16:19–16:27 |
| 2026-10-09 | OSC Companion templates, off/on values, 2 case fixes (CFB) | feature | ~25 min | 8 min | 16:19–16:27 |
| 2026-10-09 | OSC page: OSC Setup…, Copy for Companion, empty text (PAGE) | feature | ~20 min | 9 min | 16:19–16:28 |
| 2026-10-09 | OSC polish pass to Button Map look (STYLE step 2) | feature | ~20 min | 2 min | 16:29–16:31 |
| 2026-10-09 | Help vs code audit, 27 Help fixes (HELP-CHECK) | docs | ~15 min | 6 min | 16:29–16:35 |
| 2026-10-09 | 5 small OSC code fixes from the Help audit (lead) | fix | ~8 min | 6 min | 16:36–16:42 |
| 2026-10-09 | Final full runs + 2 small fixes (lead) | test | ~13 min | 20 min | 16:42–17:02 |
| 2026-10-09 | Fix your QML warnings (binding, _targetForm) + guard test (lead) | fix | ~10 min | 20 min | 17:05–17:25 |
| 2026-10-09 | Window size warnings traced: old tool-window restore gap (GEOM) | review | ~12 min | 1 min | 17:04–17:05 |
| 2026-10-09 | Tool windows: frame-aware restore, best screen (WPY) | fix | ~20 min | 2 min | 17:13–17:15 |
| 2026-10-09 | Tool windows: size set once (WQML) | fix | ~15 min | 5 min | 17:13–17:18 |
| 2026-10-09 | Tool window fit: 2 full runs (1 load stall) (lead) | test | ~6 min | 14 min | 17:18–17:32 |
| 2026-10-09 | Card resize stolen by scrolling: trace + fix (lead) | fix | ~10 min | 2 min | 20:08–20:10 |
| 2026-10-09 | Card resize real-drag test, fail-on-HEAD proof (RTEST) | test | ~15 min | 3 min | 20:09–20:12 |
| 2026-10-09 | Full run (parts ~5.5 min each under load) + 1 flake rerun (lead) | test | ~3 min | 8 min | 20:12–20:20 |
| 2026-10-09 | Uncommanded inputs: logs, History, profile diff, HidHide read (lead) | review | ~10 min | 10 min | 20:11–20:21 |
| 2026-10-09 | Uncommanded inputs: HidHide code audit (HHAUDIT) | review | ~20 min | 4 min | 20:21–20:25 |
| 2026-10-09 | Uncommanded inputs: Windows timeline (WINTL) | review | ~15 min | 4 min | 20:21–20:25 |
| 2026-10-09 | Uncommanded inputs: vJoy writers, SC files (VJAUDIT) | review | ~20 min | 5 min | 20:21–20:26 |
| 2026-10-09 | Findings page (lead) | report | ~5 min | 2 min | 20:26–20:28 |
| 2026-10-09 | Uncommanded inputs: static audit of tests and runs (STATIC) | review | ~20 min | 5 min | 20:31–20:36 |
| 2026-10-09 | Uncommanded inputs: full run with real drivers blocked (DRVTRACE) | test | ~25 min | 9 min | 20:31–20:40 |
| 2026-10-09 | Findings page v2 (lead) | report | ~5 min | 2 min | 20:40–20:42 |
| 2026-10-09 | Trace: contract + 7 agents briefed (lead) | plan | ~5 min | 2 min | 20:52–20:54 |
| 2026-10-09 | Trace: gremlin/trace.py API + 8 tests (CORE) | feature | ~12 min | 3 min | 20:53–20:56 |
| 2026-10-09 | Trace: RAW/WIRING/EVENT taps + 6 tests (TAPIN) | feature | ~15 min | 4 min | 20:53–20:57 |
| 2026-10-09 | Trace: OUTPUT tap, out-of-step watch + 9 tests (TAPOUT) | feature | ~15 min | 5 min | 20:53–20:58 |
| 2026-10-09 | Trace: spec 01/02/06, map, glossary, Help (DOC) | docs | ~15 min | 5 min | 20:54–20:59 |
| 2026-10-09 | Trace: HidHide calls, 5 s watch, hidden check + 9 tests (HHTRACE) | feature | ~15 min | 8 min | 20:53–21:01 |
| 2026-10-09 | Trace: end-to-end tests, 12 (E2E; found 3 real gaps) | test | ~18 min | 8 min | 20:54–21:02 |
| 2026-10-09 | Trace: Trace tab, menu, red mode + 8 tests (UI) | feature | ~18 min | 8 min | 20:54–21:02 |
| 2026-10-09 | Trace: lead fixes (watch start, import, ticks kept at restart) | fix | ~5 min | 8 min | 20:55–21:03 |
| 2026-10-10 | Trace: Clear Trace File, Max size, Axis lines, typed numbers, Options panel (CLR) | feature | ~10 min (+3 requests) | 11 min | 02:49–03:00 |
| 2026-10-10 | Trace options spec, 4 revisions (DOC2) | docs | ~6 min | 8 min | 02:49–02:57 |
| 2026-10-10 | Full run + lint (1 settings-history flake, passed alone) (lead) | test | ~6 min | 6 min | 03:00–03:06 |
| 2026-10-10 | Input Tester: contract + 7 agents briefed (lead) | plan | ~5 min | 3 min | 03:12–03:15 |
| 2026-10-10 | Input Tester core, model, entry (TCORE) + 2 fixes | feature | ~20 min | 9 min | 03:15–03:24 |
| 2026-10-10 | Input Tester window (TUI) | feature | ~20 min | 8 min | 03:15–03:23 |
| 2026-10-10 | Second exe build, installer, dev build ~1 min (PACK) | feature | ~20 min | 5 min | 03:15–03:20 |
| 2026-10-10 | expected.json, launch, result watch, Tools menu (LINK) | feature | ~20 min | 6 min | 03:15–03:21 |
| 2026-10-10 | HidHide page tester buttons, path checks (HHPAGE) | feature | ~20 min | 8 min | 03:15–03:23 |
| 2026-10-10 | Input Tester end-to-end tests, 10 (TE2E) | test | ~20 min | 6 min | 03:16–03:22 |
| 2026-10-10 | Input Tester spec 02 S99-S114, 01 S152, Help (TDOC) | docs | ~18 min | 6 min | 03:16–03:22 |
| 2026-10-10 | Reset Devices live check: one stick restarted, logs read (lead) | review | ~5 min | 2 min | 04:46–04:48 |
| 2026-10-10 | dill upgrade impact study (DILLUP) | review | ~15 min | 9 min | 04:22–04:31 |
| 2026-10-10 | Upstream R16 dill check (R16DILL) | review | ~12 min | 3 min | 04:41–04:44 |
| 2026-10-10 | Test-order leak fix (ORDER) | fix | ~15 min | 1 min | 04:37–04:38 |
| 2026-10-10 | dill2 Route A full run + lint (lead) | test | ~6 min | ~6 min | ended 06:35, 4,839 passed; start not logged |
| 2026-10-10 | Commit/push 4951df66 + tracker/progress (lead) | docs | — | 2 min | 06:45–06:47 |
| 2026-10-10 | R16 integration study IS1–IS5 (5 read-only agents) | review | ~15 min | 2–4 min each | 06:43–06:47 |
| 2026-10-10 | R16 integration study IS6 small items | review | ~8 min | 3 min | 06:47–06:50 |
| 2026-10-10 | R16 study report page (lead) | docs | — | ~5 min | 06:48–06:53, approx: not clocked |
| 2026-10-10 | Rebuild Input Tester with dill2 (lead) | build | — | <1 min | 07:03 |
| 2026-10-10 | dill2 hands-on log reads incl. layout-switch finding (lead) | review | — | ~9 min | 07:04–07:13 |
| 2026-10-10 | Batch "R16 + findings": KEYS (R1, R4, G-b) | fix | ~15 min | 2 min | 07:24–07:26 |
| 2026-10-10 | Batch: SMALL (R2, R3, R5, R11d) | fix | ~15 min | 2 min | 07:24–07:26 |
| 2026-10-10 | Batch: MERGE (R7 Maximum Deflection) | feature | ~15 min | 4 min | 07:25–07:29 |
| 2026-10-10 | Batch: MACROLOAD (R11a, R11c, R6 macro) | feature | ~20 min | 5 min | 07:25–07:30 |
| 2026-10-10 | Batch: DOCS (spec, decisions, glossary, Help, to-do) | docs | ~20 min | 4 min | 07:26–07:30 |
| 2026-10-10 | Batch: DEVLAYOUT (D2G1–D2G3, TX1) | fix | ~20 min | 5 min | 07:25–07:30 |
| 2026-10-10 | Batch: RESETWIN (live list, Xbox unticked) | feature | ~20 min | 6 min | 07:25–07:31 |
| 2026-10-10 | Batch: MOUSE (R9 rework, G-c) | refactor | ~30 min | 8 min | 07:25–07:33 |
| 2026-10-10 | Batch: DEFAULTS (R6, R8, R11b, G-a) | feature | ~20 min | 8 min | 07:25–07:33 |
| 2026-10-10 | Batch: 9 agents start to last report (wall clock) | batch | quoted 15–30 min | 10 min | 07:23–07:33; the rules of thumb said ~10 min |
| 2026-10-10 | Lead: hidhide.py follow-up + tests, lint + 3 type fixes | fix | — | ~5 min | 07:31–07:36 |
| 2026-10-10 | Batch: CARRY (carry-through tests, G-d and to-do 81 checks) | test | ~25 min (padded) | 10 min | 07:26–07:36; table said 3–8 min per agent |
| 2026-10-10 | Batch: DOCS follow-up (map counts, wording, gaps) | docs | 3–8 min (table) | 4 min | 07:34–07:38 |
| 2026-10-10 | Timing rule strengthened in CLAUDE.md + memory (lead) | docs | 1–2 min | 1 min | 07:40 |
| 2026-10-10 | Full run + lint, batch "R16 + findings" (lead) | test | 5–6 min (table) | 6 min | 07:38–07:44; 3 failures, all tests pinning old internals/defaults |
| 2026-10-10 | Fix 3 full-run failures (test fakes, explicit "released") (lead) | fix | — | 1 min | 07:44–07:45 |
| 2026-10-10 | Commit batch in 9 group commits (lead) | docs | ~2 min (table) | 2 min | 07:46–07:48 |
| 2026-10-10 | TTS81: release Text to Speech at exit (to-do 81) | fix | 3–8 min (table) | 1.5 min | 07:46–07:47 (91 s by the agent's run time) |
| 2026-10-10 | Final full run + lint (lead) | test | 5–6 min + lint (table) | 6 min | 07:48–07:54; all green, 4,262 passed; 2 new ruff long lines fixed after |
| 2026-10-10 | Help: HidHide off/on and Gremlin always sees devices (lead) | docs | 3–8 min (table) | 3 min | 08:04–08:07; full run deferred until Gremlin closes |
| 2026-10-10 | TWIN: twin pads by path, tester 'changed' on Refresh | fix | 3–8 min (table) | 7 min | 08:07–08:14 |
| 2026-10-10 | TESTBTN: tester buttons area fills height, scroll to pressed (S147 S148) | feature | 3–8 min (table) | 4 min | 08:14–08:18 |
| 2026-10-10 | DOCS2: map, decisions, to-do for TWIN + TESTBTN | docs | 3–8 min (table) | 2 min | 08:18–08:20 |
| 2026-10-10 | OOS1: out-of-step false alarm after Stop (rest counted as written) | fix | 3–8 min (table) | 2 min | 08:18–08:20 |
| 2026-10-10 | DOCS2: OOS1 map pass (01, 06) | docs | 3–8 min (table) | 1 min | 08:21–08:22 |
| 2026-10-10 | Full run + lint after testing fixes (lead) | test | 5–6 min + lint (table) | 8 min | 08:22–08:30; 12 F6 look tests timed out under load from the AEH agent, pass alone (12 in 6 s) |
| 2026-10-10 | Lint fix, 4 commits, push, tester rebuild (lead) | docs | ~2 min (table) | 2 min | 08:30–08:32 |
| 2026-10-10 | AEH: action matrix harness | feature | 3–8 min (table) | 8 min | 08:23–08:31 |
| 2026-10-10 | AE-MISC: matrix for 7 actions | test | ~10 min (table) | 6 min | 08:32–08:38; 0 defects |
| 2026-10-10 | AE-AXIS: matrix for 6 axis actions | test | ~10 min (table) | 7 min | 08:32–08:39; 0 defects, 2 screenshot notes |
| 2026-10-10 | AE-OUT: matrix for 6 output actions | test | ~10 min (table) | 8 min | 08:32–08:40; 0 defects, 3 observations |
| 2026-10-10 | AE-FLOW: matrix for 8 flow actions | test | ~10 min (table) | 9 min | 08:32–08:41; 1 defect (AE-reference-1) |
| 2026-10-10 | AE-REPORT: matrix report page | docs | 3–8 min (table) | 2 min | 08:46–08:48 |
| 2026-10-10 | Full run + lint with the action matrix (lead) | test | 6–7 min (table + matrix) | 7 min | 08:46–08:53; all green, 4,694 passed; slowest part 7 min |
| 2026-10-10 | O1PLAN: Logical Device self-target study | review | 5–10 min (table) | 3 min | 08:56–08:59 |
| 2026-10-10 | REFR1: Reference on keys, remove RootAction.qml | fix | 3–8 min (table) | 3 min | 08:56–08:59 |
| 2026-10-10 | LAYOUT: Dual Axis Deadzone + Send OSC editor widths | fix | 3–8 min (table) | 4 min | 08:56–09:00 |
| 2026-10-10 | AX1: name first Merge Axis / Dual Axis Deadzone instance (S120) | fix | 3–8 min (table) | 5 min | 08:56–09:01 |
| 2026-10-10 | DOCS3: map, decisions, to-do, Help for matrix fixes | docs | 3–8 min (table) | 3 min | 09:01–09:04 |
| 2026-10-10 | Full run + lint, matrix fixes (lead) | test | 6–7 min + lint (table) | 6 min | 09:05–09:11; all green, 4,708 passed |
| 2026-10-10 | SA1: Split Axis editor width | fix | 3–8 min (table) | 1 min | 09:12–09:13 (61 s) |
| 2026-10-10 | LD-DOCS: spec 06 S92-S94, decision, Help | docs | 3–8 min (table) | 2 min | 09:13–09:15 |
| 2026-10-10 | LD-PICK: Logical default + picker (S92 S93) | fix | 3–8 min (table) | 6 min | 09:12–09:18 |
| 2026-10-10 | LD-E2E: real-path loop tests (7 cases) | test | 3–8 min (table) | 6 min | 09:13–09:19; old code: 4 stack overflows + 2 runaways |
| 2026-10-10 | LD-GUARD: loop guard module (S94) | fix | 3–8 min (table) | 8 min | 09:12–09:20 |
| 2026-10-10 | LD-PICK follow-up: pass chain source to guard | fix | 3–8 min (table) | 2 min | 09:19–09:20 |
| 2026-10-10 | Lead: map row + to-do 89/90 for the loop guard | docs | ~2 min (no timing row for lead docs) | 2 min | 09:20–09:22 |
| 2026-10-10 | Full run + lint, loop guard batch (lead) | test | 6–7 min + lint (table) | 7 min | 09:20–09:27; 1 failure (test_logical_layout new action on OK), 5 pyright new |
| 2026-10-10 | LD-PICK fix: picker refresh reported as edit (regression) + 5 pyright | fix | 3–8 min (table) | 3 min | 09:28–09:30 |
| 2026-10-10 | Full run + lint after LD-PICK fix (lead) | test | 6–7 min + lint (table) | 7 min | 09:31–09:38; all green, 4,543 passed + 75 + 42 |
| 2026-10-10 | Lead: report/tracker audit (R16 study + matrix banners, DILL2-HANDS-ON, CI-B4CDACC7, progress to-do) | docs | ~5 min (no table row for lead audits) | 6 min | 09:40–09:46 |
| 2026-10-10 | HHSTAT: HidHide 'Last Status' line (HS1-HS4) | fix | 3–8 min (table) | 12 min | 09:46–09:58 (stopped 09:55 by mistake, resumed) |
| 2026-10-10 | Full run + lint, HidHide 'Last Status' (lead) | test | 6–7 min + lint (table) | 7 min | 09:58–10:05; all green |
| 2026-10-10 | NOTES: version 1.0.31 + release notes | docs | 3–8 min (table) | 1 min | 10:10–10:11 |
| 2026-10-10 | MAPCHECK: full pre-release map check | docs | 3–8 min (table) | 4 min | 10:10–10:14; 75 line counts, stale notes, README recount |
| 2026-10-10 | FLAKE: OSC Listen reached every model (real bug) + CI order leak | fix | 3–8 min (table) | 6 min | 10:10–10:16 |
| 2026-10-10 | Release full run + lint (lead) | test | 6–7 min + lint (table) | 7 min | 10:16–10:23; all green |
| 2026-10-10 | HELP-B: Help vs spec 04-06 audit | review | 5–10 min (table) | 2 min | 10:24–10:26 |
| 2026-10-10 | HELP-A: Help vs spec 01-03 audit | review | 5–10 min (table) | 2 min | 10:24–10:26 |
| 2026-10-10 | HELP-C: Help vs spec 07-10 audit | review | 5–10 min (table) | 1 min | 10:25–10:26 |
| 2026-10-10 | Release 1.0.31 build + publish (GitHub workflow) | release | rough guess 15–20 min (no row) | 4 min | 10:39–10:43; first timed release build |
| 2026-10-10 | OSCPANE: OSC page vs Logical Device page study + plan | review | 5–10 min (table) | ~4 min | 10:43–10:47 (widened twice while running) |
| 2026-10-10 | MOCKUP: OSC page pictures (4 today + 9 proposed) | review | rough guess 10–15 min (no row) | 11 min | 10:47–10:58; off-screen journey harness |
| 2026-10-10 | DS-FEED: OSC feedback rows on page + action state study | review | 5–10 min (table) | 1 min | 10:55–10:56 |
| 2026-10-10 | DS-MATCH: OSC address wildcards study | review | 5–10 min (table) | 2 min | 10:55–10:57 |
| 2026-10-10 | DS-MORE: OSC other ideas study (OX9 62/63/64/66/67/69) | review | 5–10 min (table) | 3 min | 10:55–10:58 |
| 2026-10-10 | CFG-STUDY: Configuration page in Logical Device style | review | 5–10 min (table) | 3 min | 10:58–11:01 |
| 2026-10-10 | CFG-SHOTS: Configuration page today pictures | review | rough guess 10–15 min (no row) | 3 min | 10:58–11:01 |
| 2026-10-10 | Lead: OSC batch 1 brief, contract, rules file, 7 agent briefs | planning | no timing data yet; rough guess 5 min | 3 min | 11:02–11:05 |
| 2026-10-10 | MONITOR: docked OSC Monitor panel (OP6-OP8, OP13) | feature | 3–8 min (table) | 3 min | 11:03–11:06 |
| 2026-10-10 | GAP-OP2: first action on empty input (guard test; closes via the new page) | fix | 3–8 min (table) | 4 min | 11:03–11:07 |
| 2026-10-10 | OSC-RT: OX1 live value, OX2 port holder, OX3 logging, OX5 send test | feature | 3–8 min (table) | 5 min | 11:03–11:08 |
| 2026-10-10 | E2E-TEST: OSC page end-to-end tests (xfail until wave 2) | feature | 3–8 min (table) | 6 min | 11:04–11:10 |
| 2026-10-10 | SPEC-MAP: OSC spec S129–S164 + Configuration spec batch C + map/glossary | docs | 3–8 min (table) | 7 min | 11:04–11:11 |
| 2026-10-10 | BASE-QML: ActionPane/ControlTree/ControlFindBar out of LogicalPage (pixel-identical) | refactor | 5–10 min (table) | 8 min | 11:03–11:11 |
| 2026-10-10 | BASE-PY: ControlLayoutModel out of LogicalLayoutModel (411 Logical tests pass) | refactor | 5–10 min (table) | 11 min | 11:03–11:14; incl. a 4.5 min test run |
| 2026-10-10 | CFG-STORE: module layout key, friendly-name rename, carry-through, shared Appearance setting | feature | 3–8 min (table) | 8 min | 11:07–11:15 |
| 2026-10-10 | OSC-SETUP: OX4 Companion setup check | feature | 3–8 min (table) | 4 min | 11:13–11:17 |
| 2026-10-10 | OSC-MODEL: OscLayoutModel + osc.json layout store, OX1/OX5/OX6 model | feature | 3–8 min (table) | 10 min | 11:13–11:23 |
| 2026-10-10 | OSC-PAGE: OscPage.qml, docked Monitor, multi-input Edit Settings, Main/Tools wiring, OscDevice.qml removed | feature | 3–8 min (table) | 15 min | 11:13–11:28; Main wiring + multi edit pushed it over |
| 2026-10-10 | OSC-SAVE: OSC page layout saved at File Save (D-09-OSC-FILE) | fix | 3–8 min (table) | 6 min | 11:24–11:30 |
| 2026-10-10 | MAP-APPLY: batch 1 map lines, recounts, gaps | docs | 3–8 min (table) | 6 min | 11:31–11:37 |
| 2026-10-10 | Lead: G-OSC36 Monitor height remembered (test first) + map | fix | 3–8 min (table: agent fix) | 4 min | 11:38–11:42 |
| 2026-10-10 | TEST-PIN: tests pinning old OSC page moved to the new page; found empty-list bug | test | 3–8 min + wait (table) | 30 min | 11:13–11:43; waited for page/model, slow real-app smokes |
| 2026-10-10 | Batch 1 full run + lint (lead) | test | 6–7 min + lint (table) | 7 min | 11:42–11:49; 1 fail (OSC names wiped on save), 3 lint |
| 2026-10-10 | Lead: OSC names kept on save (only page-changed names written) + test, lint fixes | fix | 3–8 min (table: agent fix) | 4 min | 11:49–11:53 |
| 2026-10-10 | Batch 1 full run + lint rerun (lead) | test | 6–7 min + lint (table) | 9 min | 11:53–12:02; 1 fail = child timeout under load (passes alone in 2.6 s) |
| 2026-10-10 | SPEED-STUDY: area A, top files, runner split multiplies 2 slow files | review | 5–10 min (table) | 3 min | 12:00–12:03 |
| 2026-10-10 | Lead: batch 1 commit + push (52a8c2f0) | commit | ~2 min (table: end-to-end batch row) | 1 min | 12:02–12:03 |
| 2026-10-10 | SPEED-APP: whole-app setup cost study | review | 5–10 min (table) | 2 min | 12:01–12:03 |
| 2026-10-10 | F1-RUNNER: setup counted once, split by test time, full runs only save times | fix | 3–8 min (table) | 2 min | 12:08–12:10 |
| 2026-10-10 | F2-PRINT: print export smokes run in parallel (36 s → 18.5 s) | fix | 3–8 min (table) | 2 min | 12:08–12:10 |
| 2026-10-10 | P-CORE: osc_pattern.py + OscRows pattern index (OX7) | feature | 3–8 min (table) | 3 min | 12:08–12:11 |
| 2026-10-10 | F3-BMAP: button map smokes in parallel + Take Theirs fix (42 s → 7.4 s) | fix | 3–8 min (table) | 3 min | 12:08–12:11 |
| 2026-10-10 | FB-REG: action_state registry, Smart Toggle/Tempo feedback_state (OX9F) | feature | 3–8 min (table) | 3 min | 12:09–12:12 |
| 2026-10-10 | Lead: shared address check in osc_device_model + stronger stage1 save asserts | fix | 3–8 min (table: agent fix) | 2 min | 12:11–12:13 |
| 2026-10-10 | SPEED-WAITS: waits/timeouts study (History writer 1 s idle per test) | review | 5–10 min (table) | 11 min | 12:01–12:12 |
| 2026-10-10 | P-RUN: OSC wildcards at run time (per-address state, osc_address, Bulk skip) | feature | 3–8 min (table) | 5 min | 12:09–12:14 |
| 2026-10-10 | FB-RT: feedback sources action_state/paused, input key, outgoing pattern refusal, page placement API | feature | 3–8 min (table) | 5 min | 12:09–12:14 |
| 2026-10-10 | W3-TESTER: tester mtime sleeps -> os.utime (26.5 -> 24.6 s) | fix | 3–8 min (table) | 2 min | 12:13–12:15 |
| 2026-10-10 | W4-TRACE: trace e2e condition waits (28.8 -> 28.2 s) | fix | 3–8 min (table) | 3 min | 12:13–12:16 |
| 2026-10-10 | Lead: RP1 Running/Paused on = Running (test first) + guard test real path | fix | 3–8 min (table: agent fix) | 2 min | 12:14–12:16 |
| 2026-10-10 | W1-CONFTEST: stop History writer at teardown (matrix outputs 65 -> 34 s, LS store 21 -> 2.2 s) | fix | 3–8 min (table) | 6 min | 12:13–12:19 |
| 2026-10-10 | OSC-W2-TEST: batch 2 e2e (4) + carry (11) tests | test | 3–8 min + wait (table) | 8 min | 12:14–12:22 |
| 2026-10-10 | W2-MATRIX: settle until outputs quiet (172 matrix tests 52.6 -> 34.0 s) | refactor | 5–10 min (table) | 10 min | 12:13–12:23; incl. an unannounced 4 min run |
| 2026-10-10 | OSC-W2-MODEL: feedback rows/editor/Undo + pattern subtitle/filter/hint, bulkSkipped | feature | 3–8 min (table) | 9 min | 12:14–12:23 |
| 2026-10-10 | Lead: base hook _rows_at_end replaces endResetModel override | refactor | 5–10 min (table) | 1 min | 12:23–12:24 |
| 2026-10-10 | FB-REMAP: pack feedback rows follow remapped action ids | fix | 3–8 min (table) | 3 min | 12:23–12:26 |
| 2026-10-10 | OSC-W2-QML: feedback rows/editor, Companion feedback menu, pattern error/hint, Feedback tab read-only, Setup tab opening | feature | 3–8 min (table) | 17 min | 12:14–12:31; also shared ControlTree/ActionPane hooks + tests |
| 2026-10-10 | MAP2: batch 2 map lines, decisions as wording, glossary | docs | 3–8 min (table) | 5 min | 12:27–12:32 |
| 2026-10-10 | Batch 2 full run + lint (lead), after speed fixes | test | 6–7 min + lint (table) | 5.5 min | 12:33–12:39; run 5:18 (was 7–9 min); 1 fail = stale Help labels |
| 2026-10-10 | Lead: Key color spelling, Help labels for removed Feedback tab editing, test line wraps | fix | 3–8 min (table: agent fix) | 1 min | 12:39–12:40 |
| 2026-10-10 | Lead: batch 2 commit + push (36bbcdb7) + tracker | commit | ~2 min (table: end-to-end batch row) | 2 min | 12:40–12:42 |
| 2026-10-10 | B3-TOSC: TouchOSC .tosc parser | feature | 3–8 min (table) | 2 min | 12:42–12:44 |
| 2026-10-10 | B3-COND: OSC inputs in conditions/scripts (OscState by uid, picker) | feature | 3–8 min (table) | 4 min | 12:42–12:46 |
| 2026-10-10 | B3-SCRIPT: OscInputVariable, osc.send to named targets, editor choice | feature | 3–8 min (table) | 5 min | 12:42–12:47 |
| 2026-10-10 | Lead: OscPlugin registered at Run + guard test narrowed to the feedback direction | fix | 3–8 min (table: agent fix) | 1 min | 12:47–12:48 |
| 2026-10-10 | RT3: allow-list, invert/deadzone, encoder accel, condition values, recorder hook | feature | 3–8 min (table) | 6 min | 12:42–12:48 |
| 2026-10-10 | Lead: Response Curve uses shared axis_shaping.deadzone; rows key list | fix | 3–8 min (table: agent fix) | 1 min | 12:48–12:49 |
| 2026-10-10 | B3-MACRO: OSC macro step + Record captures OSC | feature | 3–8 min (table) | 7 min | 12:42–12:49 |
| 2026-10-10 | B3-MODEL: Invert/deadzone/accel model, TouchOSC preview/import, allow-list + Allow this sender | feature | 3–8 min (table) | 6 min | 12:43–12:49 |
| 2026-10-10 | TOSC-RESEARCH: .tosc format checked against Hexler docs + tosclib | review | 5–10 min (table) | 3 min | 12:46–12:49 |
| 2026-10-10 | Lead: TS2 sample download (2,487 bytes, MIT) + TC1-TC4 brief | other | no timing data yet; rough guess 2 min | 1 min | 12:50–12:51 |
| 2026-10-10 | OSC-PLAY: OscRuntime.play for macro playback (synthetic, no re-shape, not recorded) | fix | 3–8 min (table) | 2 min | 12:50–12:52 |
| 2026-10-10 | B3-TEST: batch 3 e2e (7) + carry (11) | test | 3–8 min + wait (table) | 10 min | 12:43–12:53 |
| 2026-10-10 | TOSC-FIX: TouchOSC parser per Hexler docs (grid container, index, radar, pager, encoder axis) + real sample test | fix | 3–8 min (table) | 3 min | 12:50–12:53 |
| 2026-10-10 | Lead: deadzone error built only when refused (spurious ERROR log) + test | fix | 3–8 min (table: agent fix) | 1 min | 12:53–12:54 |
| 2026-10-10 | B3-QML: Invert box, Shaping/Acceleration, TouchOSC preview, Allowed senders, Monitor menu | feature | 3–8 min (table) | 11 min | 12:43–12:54 |
| 2026-10-10 | Lead: readImportText slot for Import's Choose File (.txt) + test | fix | 3–8 min (table: agent fix) | 1 min | 12:54–12:55 |
| 2026-10-10 | MAP3: batch 3 map, decisions as wording, glossary | docs | 3–8 min (table) | 4 min | 12:53–12:57 |
| 2026-10-10 | Batch 3 full run + lint (lead) | test | 6–7 min + lint (table) | 4.7 min | 12:58–13:03; run 4:41, parts balanced ~255 s; 7 fails = temp-folder race in one test's inner pytest (passes alone); 2 pyright fixed |
| 2026-10-10 | Lead: batch 3 pyright fix + commit + push (6a55f094) | commit | ~2 min (table: end-to-end batch row) | 1 min | 13:03–13:04 |
| 2026-10-10 | CFG-SAVE: Configuration layout held until File Save, Discard slot | fix | 3–8 min (table) | 2 min | 13:05–13:07 |
| 2026-10-10 | CFG-MODEL: HardwareLayoutModel (hardware_layout.py), BindingCatalogModel + catalog code removed (RB16) | refactor | 5–10 min (table) | 8 min | 13:05–13:13 |
| 2026-10-10 | Lead: 05 S36 Undo waits while the Configuration pane is open (base hook _undo_waits) + test | fix | 3–8 min (table: agent fix) | 2 min | 13:14–13:16 |
| 2026-10-10 | CFG-KEYS: KeyboardLayoutModel + KeyboardPage.qml, KeyboardPaneModel removed | feature | 3–8 min (table) | 12 min | 13:05–13:17 |
| 2026-10-10 | CFG-APPEAR: ListAppearancePanel (shared setting), live decoration + showKey + parentClicked in ControlTree | feature | 3–8 min (table) | 13 min | 13:05–13:18 |
| 2026-10-10 | Lead: removed unused WindowPlacement.logicalValue/setLogicalValue + test adjust | fix | 3–8 min (table: agent fix) | 1 min | 13:18–13:19 |
| 2026-10-10 | CFG-MODEL: QML crash fix (Property notify on a base-class signal) + child-process QML test | fix | 3–8 min (table) | 2 min | 13:18–13:20 |
| 2026-10-10 | Lead: KeyboardLayoutModel own notify signal (same QML crash pattern) + QML build test | fix | 3–8 min (table: agent fix) | 1 min | 13:20–13:21 |
| 2026-10-10 | CFG-E2E: Configuration + Keyboard e2e (10) + carry (9) | test | 3–8 min + wait (table) | 14 min | 13:07–13:21 |
| 2026-10-10 | CFG-PAGE: ConfigurationPage.qml, BindingCatalog.qml deleted | feature | 3–8 min (table) | 15 min | 13:06–13:21 |
| 2026-10-10 | AS1-REMOVE: row icon setting, icon strip, KeyboardManagerModel, KeyboardInputList/InputButton removed | fix | 3–8 min (table) | 3 min | 13:19–13:22 |
| 2026-10-10 | CFG-SHELL: Main loads ConfigurationPage/KeyboardPage, leave chain, header cleanup | feature | 3–8 min (table) | 19 min | 13:06–13:25; chased an intermittent crash |
| 2026-10-10 | Lead: AP2/AP3 routing (per-page Appearance, row alignment/width/group gap back) | planning | no timing data yet; rough guess 2 min | 1 min | 13:26–13:27 |
| 2026-10-10 | KB-BAR: Keyboard Appearance on the page bar + pageKey | fix | 3–8 min (table) | 1 min | 13:26–13:27 |
| 2026-10-10 | MAP-C: batch C map, CS1/AP2/AP3/OP5 reversal, glossary, decisions | docs | 3–8 min (table) | 7 min | 13:23–13:30 |
| 2026-10-10 | CFG-TESTS: ~29 pinned test files moved to the new pages (320 pass) | test | 3–8 min + wait (table) | 25 min | 13:06–13:31 |
| 2026-10-10 | CFG-TESTS2: journeys/matrix/smoke harnesses on the new pages | test | 3–8 min (table) | 10 min | 13:23–13:33 |
| 2026-10-10 | Lead: 4 journey files to open_input + journeys run (42 pass) | test | 3–8 min (table: agent fix) | 2 min | 13:33–13:35 |
| 2026-10-10 | AP-PANEL: per-page Appearance, Rows options, Logical/OSC page bars, OSC panel | feature | rough guess 10–15 min (no row) | 8 min | 13:27–13:35 |
| 2026-10-10 | Lead: Keyboard row options wired + store test to per-page | fix | 3–8 min (table: agent fix) | 1 min | 13:35–13:36 |
| 2026-10-10 | MAP-C touch-up: AP-PANEL names, counts, glossary | docs | 3–8 min (table) | 1 min | 13:35–13:36 |
| 2026-10-10 | Batch C full run + lint (lead) | test | 6–7 min + lint (table) | 5.5 min | 13:36–13:42; run 5:15; 11 fails = removed action images (AS1) + 2 stale Help labels |
| 2026-10-10 | Lead: removed action image provider/generator + its look tests (AS1), Help labels, lint baseline | fix | 3–8 min (table: agent fix) | 2 min | 13:42–13:44 |
| 2026-10-10 | Lead: PS1 impact analysis (compare page functions/menus across 4 pages) | review | 5–10 min (table: read-only study) | 2 min | 13:45–13:47 |
| 2026-10-10 | Lead: to-do 91 (shared page base plan + notes) + tracker | docs | no timing data yet; rough guess 5 min | 4 min | 13:48–13:52 |
| 2026-10-10 | DRIFT-FIX: OSC Appearance menu row, Keyboard requestCloseDisplay, alike test | fix | 3–8 min (table) | 1 min | 13:51–13:52 |
| 2026-10-10 | Lead: CI 6a55f094 failure (test_input_tester_link write/mtime order) found + fixed | fix | 3–8 min (table: agent fix) | 2 min | 13:52–13:54 |
| 2026-10-10 | Lead: Method B brief, contract, to-do 91 rewrite, wave 1 briefs | planning | no timing data yet; rough guess 5 min | 3 min | 14:04–14:07 |
| 2026-10-10 | SB-APPEAR: PageAppearance.qml shared part + test | refactor | 5–10 min (table) | 2 min | 14:06–14:08 |
| 2026-10-10 | SB-PANE: leave functions into ActionPane + Main _paneOf | refactor | 5–10 min (table) | 4 min | 14:05–14:09 |
| 2026-10-10 | SB-SHOTS part 1: 24 before screenshots, two runs identical | test | rough guess 8–12 min (no row) | 6 min | 14:05–14:11 |
| 2026-10-10 | Lead: wave 2 page brief + 6 briefs | planning | no timing data yet; rough guess 3 min | 2 min | 14:11–14:13 |
| 2026-10-10 | SB-MENU: control_menu.js standard menu + menus-unchanged proof | refactor | 5–10 min (table) | 6 min | 14:06–14:12 |
| 2026-10-10 | SB-LOG: Logical page on shared parts (783 -> 651 lines) | refactor | 10–17 min (today's page rows) | 2 min | 14:11–14:13 |
| 2026-10-10 | SB-CFG: Configuration page on shared parts + Clear Name (752 -> 644 lines) | refactor | 10–17 min (today's page rows) | 2 min | 14:11–14:13 |
| 2026-10-10 | SB-OSC: OSC page on shared parts (1176 -> 1069 lines) | refactor | 10–17 min (today's page rows) | 2 min | 14:12–14:14 |
| 2026-10-10 | SB-TESTS: tests retargeted to shared parts + PB2 check | test | 3–8 min (table) | 3 min | 14:12–14:15 |
| 2026-10-10 | SB-KEY: Keyboard page on shared parts (581 -> 472 lines) | refactor | 10–17 min (today's page rows) | 4 min | 14:11–14:15 |
| 2026-10-10 | SB-SHOTS part 2: after vs before, 23/24 identical, 1 = PB2 Clear Name | test | rough guess 3–5 min (no row) | 3 min | 14:15–14:17 |
| 2026-10-10 | SB-MAP: map, S132 (PB2), D-05-PAGE-PARTS, glossary | docs | 3–8 min (table) | 5 min | 14:12–14:17 |
| 2026-10-10 | Shared parts full run + lint (lead) | test | 6–7 min + lint (table) | 5.5 min | 14:17–14:23; run 5:14; 1 fail = key title 'a' vs 'A' (order-dependent) |
| 2026-10-10 | KEYNAME: key names depended on lookup order ('a' vs 'A') — fixed in keyboard.py + test | fix | 3–8 min (table) | 2 min | 14:23–14:25 |
| 2026-10-10 | To-do 91 Method B end to end (approve 14:05 -> push 14:25) | batch | 35–50 min + CI (quoted) | 20 min | 14:05–14:25; CI pending |
| 2026-10-10 | Lead: audit brief + 10 audit agent briefs | planning | no timing data yet; rough guess 5 min | 3 min | 14:29–14:32 |
| 2026-10-10 | AUD-MOD: audit 03 + 10 (gap #28 confirmed + 3 related save issues, stale map) | review | 10–15 min (brief) | 3 min | 14:30–14:33 |
| 2026-10-10 | AUD-BMH: audit 07 + 08 (Q15 already fixed; maps stale; EVO R fallback) | review | 10–15 min (brief) | 3 min | 14:30–14:33 |
| 2026-10-10 | AUD-ACT: audit 05 (2 spec gaps, stale map, dead code, listener risk) | review | 10–15 min (brief) | ~4 min | 14:30–14:34 (agent clock unreliable) |
| 2026-10-10 | AUD-RUN: audit 06 (map stale, arrow text, to-do 89/90, output guard, registry cache) | review | 10–15 min (brief) | 4 min | 14:30–14:34 |
| 2026-10-10 | AUD-DEV: audit 02 (14 findings; a test child process loads the real dill) | review | 10–15 min (brief) | ~5 min | 14:30–14:35 |
| 2026-10-10 | AUD-SHELL: audit 01 + 04 (maps stale, ColorInformation chain dead, dead slots; typo fix) | review | 10–15 min (brief) | ~5 min | 14:30–14:35 |
| 2026-10-10 | AUD-FILES: file writes + carry-through (Module Setup names overwrite, gap #28, unsafe fallback write, carry gaps) | review | 10–15 min (brief) | 4 min | 14:30–14:34 |
| 2026-10-10 | AUD-OSC: audit 09 (Listening box stale fields, tosc recursion crash, server threads, legacy compat code, ColorInformation chain) | review | 10–15 min (brief) | 4 min | 14:30–14:34 |
| 2026-10-10 | AUD-THREADS: threads sweep (exit crash = Qt clean-up at os._exit; 2 unbounded waits; History order race; tester flag race) | review | 10–15 min (brief) | ~7 min | 14:30–14:37 (agent clock unreliable) |
| 2026-10-10 | AUD-LINT: 883 type findings triaged (9 real), dead code/signals sweep | review | 10–15 min (brief) | 10 min | 14:30–14:40 |
| 2026-10-10 | Lead: DL1 dill test-safety check (verified real DLL loads at import in every test process) + brief | review | no timing data yet; rough guess 5 min | 5 min | 14:40–14:45 |
| 2026-10-10 | SHAKE-JOURNEYS: 40 random journeys (3,600 steps) + editors at 3 scales x 2 themes | test | rough guess 15–25 min (no row) | 13 min | 14:34–14:47 |
| 2026-10-10 | SHAKE-DAMAGE: 331 damaged-file cases (1 data loss in logical_device.json, History/Library/pack crashes) | test | rough guess 15–20 min (no row) | 14 min | 14:33–14:47 |
| 2026-10-10 | DILL-SAFE: dill loads on first use + child-process guard + 4 tests | fix | 3–8 min (table) | 6 min | 14:45–14:51 |
| 2026-10-10 | Lead: main test process refuses the real dill too (test/conftest.py) | fix | 3–8 min (table: agent fix) | 1 min | 14:51–14:52 |
| 2026-10-10 | SHAKE-STRESS: 6 stress scenarios (clean core; release-entry leak, Options/viewer leaks, harness qWait starves threads) | test | rough guess 15–25 min (no row) | 25 min | 14:34–14:59 |
| 2026-10-10 | Full run with dill guard (DL1 c) | test | 6–7 min + lint (table) | 5 min | 14:59–15:05; run 4:51; 0 tests reach the real dill; 1 order-dependent History test |
| 2026-10-10 | F1-SAVE: profile saved even if a side file fails; SaveIncomplete names the file | fix | 3–8 min (table) | 3 min | 15:16–15:19 |
| 2026-10-10 | F1-LD: AD1 bad Logical Device rows skipped with warning, kept at Save | fix | 3–8 min (table) | 3 min | 15:16–15:19 |
| 2026-10-10 | F1-KEY: AD4 keys with no actions kept in the Keyboard module layout | fix | 3–8 min (table) | 5 min | 15:16–15:21 |
| 2026-10-10 | F1-WRITE: no in-place fallback writes; templates + photo cache safe | fix | 3–8 min (table) | 3 min | 15:17–15:20 |
| 2026-10-10 | F1-PARSE: tester expected types + deep nesting in 9 readers | fix | 3–8 min (table) | 3 min | 15:17–15:20 |
| 2026-10-10 | F1-SETUP: AD3 Module Setup saves only changed names | fix | 3–8 min (table) | 4 min | 15:16–15:20 |
| 2026-10-10 | Lead: RecursionError gaps (module_file, hardware_profile), test_audit_saving update, routing | fix | 3–8 min (table: agent fix) | 3 min | 15:19–15:22 |
| 2026-10-10 | F1-SPEC: AD1-AD10 into spec, decisions, glossary | docs | 3–8 min (table) | 4 min | 15:17–15:21 |
| 2026-10-10 | F2-SAVEMSG: save message names the failed file; core plugin import failure stops start-up | fix | 3–8 min (table) | 2 min | 15:20–15:22 |
| 2026-10-10 | F1-STORE: held layout yields to a newer file (AD2), unclaimed names, device delete, LD/OSC reload warnings | fix | 5–10 min (table) | 6 min | 15:16–15:22 |
| 2026-10-10 | F2-OSCINFO: Listening box shows Targets + output switch | fix | 3–8 min (table) | 1 min | 15:21–15:22 |
| 2026-10-10 | F2-LDPICK: AD10 picker shows loaded self-target; loop notice arrow | fix | 3–8 min (table) | 1 min | 15:22–15:23 |
| 2026-10-10 | F2-SMALL: five small crash fixes (pause, spline NaN, macro, Auto Mapper, condition dead slot) | fix | 3–8 min (table) | ~10 min (start stamp late) | ~15:13–15:23 |
| 2026-10-10 | F1-LIBPACK: damaged library.json rows and Device Packs refused safely; 64 MB cap; names cut to 80 | fix | 5–10 min (table) | 7 min | 15:17–15:24 |
| 2026-10-10 | F3-OSCSRV: one OSC receive thread, stop returns at once | refactor | 5–10 min (table) | 2 min | 15:22–15:24 |
| 2026-10-10 | F2-TESTER: to-do 84 study (stopped: needs spec decision) | study | 3–8 min (table) | <1 min | 15:25–15:25 |
| 2026-10-10 | F3-TESTERRACE: tester link hook flag under a lock | fix | 3–8 min (table) | <1 min | 15:25–15:25 |
| 2026-10-10 | F4-AD9: Type box loses No actions; Help line; lead removed dead unmapped branches | fix | 3–8 min (table) | 1 min (+1 lead) | 15:25–15:27 |
| 2026-10-10 | F1-LDHOOK: LD/OSC load warnings shown at start; rollback and OSC keep unreadable rows | fix | 5–10 min (table) | ~7 min (end stamp doubtful) | 15:20–15:27 |
| 2026-10-10 | F2-VJOY: hat error attr, no output writes outside a Run, claim checked before open; 6 test files + baseline | fix | 5–10 min (table) | 7 min | 15:21–15:28 |
| 2026-10-10 | Lead: LD file reports any damage (not only deep nesting); OSC Undo keeps unreadable rows; LD tests 208 pass | lead fix | no timing data yet | ~3 min | 15:25–15:28 |
| 2026-10-10 | F1-HIST: History lines checked, kept copies whole, pictures put back on failure, AD6 ask, RecursionError | fix | 5–10 min (table) | 12 min | 15:17–15:29 |
| 2026-10-10 | Lead: DialogHistory asks before writing outside (AD6, glossary wording "Write Here"); History tests 67 pass | lead fix | no timing data yet | 1 min | 15:29–15:30 |
| 2026-10-10 | F-OSCUNDO: test that OSC Undo keeps unreadable rows | test | 3–8 min (table) | 1 min | 15:29–15:30 |
| 2026-10-10 | F2-REGISTRY: a module file that failed to open is read again next call | fix | 3–8 min (table) | 1 min | 15:29–15:30 |
| 2026-10-10 | F3-WAITS: bounded listener/macro waits, restart retires old thread, dead sleep, gremlin.clock | fix | 3–8 min (table) | 5 min | 15:25–15:30 |
| 2026-10-10 | F4-AD8: Button Map editor load failure shows plain error, EVO layout removed; importPack never raises | fix | 3–8 min (table) | 5 min (+2:41 golden run) | 15:25–15:30 |
| 2026-10-10 | F3-HISTORDER: History writer keeps queue order at quit | fix | 3–8 min (table) | 2 min | 15:30–15:32 |
| 2026-10-10 | F3-CLOCK: five files use gremlin.clock for timing | fix | 3–8 min (table) | 2 min | 15:31–15:33 |
| 2026-10-10 | F-HISTASK: off-screen test of the History Write Here question | test | 3–8 min (table) | 2 min | 15:30–15:32 |
| 2026-10-10 | F4-FLAKY: three flaky tests fixed (child guards path, rules collect root, log-level History entry) | test fix | 5–10 min (table) | 7 min | 15:26–15:33 |
| 2026-10-10 | F3-HIDHIDE: ctypes classes made once (STRESS-05); STRESS-06 study (stopped: visible change) | fix | 3–8 min (table) | 3 min | 15:31–15:34 |
| 2026-10-10 | F3-EXIT: AD5 quit releases Qt before exit (release_qt, 3 s guard) | refactor | 5–10 min (table) | 4 min | 15:31–15:35 |
| 2026-10-10 | Lead: second-copy check reads the lock owner (getLockInfo), test first | lead fix | no timing data yet | ~2 min | 15:33–15:35 |
| 2026-10-10 | F4-TESTGAPS: S34 guard, Keyboard/OSC carry (16), random list-page journey (5 seeds); found Keyboard names bug | test | 5–10 min (table) | 9 min | 15:26–15:35 |
| 2026-10-10 | F2-KEYNAMES: Keyboard key names travel in Device Pack / Library Restore / Import | fix | 3–8 min (table) | 1 min | 15:36–15:37 |
| 2026-10-10 | F2-PAGEROWS: list pages change rows in place (no reset, SJ-02); stale-rows cause found; lead applied Main/ConfigurationPage fix | fix | 3–8 min (table) | 4 min (+2 lead) | 15:33–15:39 |
| 2026-10-10 | F4-DEAD: 63 dead definitions + 11 dead signals removed; deferred list | refactor | 5–10 min (table) | 5 min | 15:33–15:38 |
| 2026-10-10 | F3-LEAKS: release entries spent at release (S38 bug), Options models owned, curve objects reused; Input Viewer is PySide | refactor | 5–10 min (table) | 13 min | 15:25–15:38 |
| 2026-10-10 | F4-PYPATH: child processes keep test guards (6 tests), child_env helper, guard test, settings snapshot fixture | test fix | 3–8 min (table) | 6 min | 15:34–15:40 |
| 2026-10-10 | F-SMOKEEXIT: 58 smoke scripts release Qt before exit (smoke_exit helper) | test fix | 3–8 min (table) | 5 min (+1:50 run) | 15:36–15:41 |
| 2026-10-10 | F4-DILLPROBE: dill loading test proves the path with a recorder, never loads dill.dll | test fix | 3–8 min (table) | 2 min | 15:41–15:43 |
| 2026-10-10 | T1-MATCH: tester matches Xbox pads by xinput slot | fix | 3–8 min (table) | 3 min | 15:40–15:43 |
| 2026-10-10 | T1-SLOT: ViGEm user index -> output.xbox_slot -> expected.json xinput | fix | 3–8 min (table) | 3 min | 15:40–15:43 |
| 2026-10-10 | F4-MAP: all 10 map pages refreshed + 7 approved decisions written into §8/§12 | map catch-up | 5–7 min (table: map catch-up) | 16 min | 15:27–15:43 |
| 2026-10-10 | F4-AD7: OSC legacy converters removed (osc.py, osc_device_file, profile, backend, pack, options) + tests | refactor | 3–8 min (table: agent fix) | 15 min (spread to more callers) | 15:32–15:47 |
| 2026-10-10 | F4-HARNESS: harness pump wait, deferred deletes, no real HID list, F6 theme, smoke_exit; journeys 93 s -> 55 s | test fix | 5–10 min (table) | 10 min | 15:38–15:48 |
| 2026-10-10 | F3-HIDRESET: Hardware Hide one device walk per open; SHELLEXECUTEINFOW once | fix | 3–8 min (table) | 14 min (~10 queued behind other test runs) | 15:34–15:48 |
| 2026-10-10 | Lead: 09 S48 + 04 S25/§2/§3 rewritten for AD7 | map | no timing data yet | 3 min | 15:45–15:48 |
| 2026-10-10 | F2-EDITORS: editor cut-offs at 100/150/200 % (picker, Condition, Xbox, Mouse, TTS, Tempo, Double Tap, Smart Toggle, placeholders, pane width) | fix | 15 min (brief check-in) | 28 min | 15:21–15:49 |
| 2026-10-10 | L1-CHAIN: loop guard follows each event's chain (Event.ld_chain, macro chain), 0.1 s window gone | fix | rough guess 15–25 min (no data) | 9 min | 15:40–15:49 |
| 2026-10-10 | F4-COLORINFO: dead ColorInformation chain + destFilter removed | fix | 3–8 min (table) | 3 min | 15:46–15:49 |
| 2026-10-10 | F4-MAP2: map lines for T1, AD7, harness, HidHide, editors, L1, colour chain; to-dos 84/89/90/91 done | map catch-up | 5–7 min (table) | 4 min | 15:49–15:53 |
| 2026-10-10 | Full run (random order, seed 110884): 4 failed (stale test pins: open mkstemp file, colour count, CI times, temp name) | test run | ~5 min (table) | 5:21 | 15:49–15:54 |
| 2026-10-10 | Lead: fix 4 test pins, refresh test_times.json, lint 0 new, commit e414d0b3 + push | lead commit | no timing data yet | 2 min | 15:54–15:56 |
| 2026-10-10 | O1-NAMEKEYS: old OSC name-key converter + find_target removed; claim_friendly reads osc:<uid> only | fix | 3–8 min (table) | 3 min | 15:56–15:59 |
| 2026-10-10 | A1-NARROW: Appearance panel closes when list + pane + panel don't fit | fix | 3–8 min (table) | 4 min | 15:56–16:00 |
| 2026-10-10 | HELP-Q: facts for 8 Help decisions (read-only study) | study | rough guess 3–5 min (no data) | 2 min | 16:00–16:02 |
| 2026-10-10 | LD14: version 14 Logical Device converters removed (logical_device_file, profile, backend, pack, library) | fix | 3–8 min (table) | 7 min | 15:58–16:05 |
| 2026-10-10 | D6-COLOR: key color internal ids colour -> color | fix | 3–8 min (table) | 1 min | 16:06–16:07 |
| 2026-10-10 | D8-RECOVERY: Button Map Autosave -> Recovery copies (options, window, option titles) | fix | 3–8 min (table) | 1 min | 16:06–16:07 |
| 2026-10-10 | D7-BUSY: Hardware Hide shows 'in use by another program' on err 5 | fix | 3–8 min (table) | 2 min | 16:06–16:08 |
| 2026-10-10 | H-HOME: getting_started.js install/diagnostics/start warnings/second copy | help | rough guess 10–15 min (no data) | 3 min | 16:06–16:09 |
| 2026-10-10 | H-TOOLS: tools/device_library/button_map Help (D7, D8, AD6, AD8, Auto Mapper, pack limits) | help | rough guess 10–15 min (no data) | 3 min | 16:06–16:09 |
| 2026-10-10 | H-PROFILE: logical_device.js + options_profile.js Help (AD1, L1, AD10, LD14, save names file, script OSC) | help | rough guess 10–15 min (no data) | 4 min | 16:06–16:10 |
| 2026-10-10 | SPEC: 12 decisions written into map + glossary; O1/A1/LD14/D6/D7/D8 map lines | map catch-up | 5–7 min (table) | 5 min | 16:06–16:11 |
| 2026-10-10 | H-TOOLS second pass: tester details, viewers, reset rows, out-of-step, internal input | help | 3–5 min (brief) | 2 min | 16:09–16:11 |
| 2026-10-10 | H-CFG: configuration_actions.js Help (pages, menus, Find, held layouts, K1, A1, A2, AD9, AD10, S4, HB1) | help | rough guess 10–15 min (no data) | 6 min | 16:06–16:12 |
| 2026-10-10 | F-FINDCLEAR: Find Clear studied (FC1 question), Xbox Output View Help sentence fixed | study+help | 3–8 min (table) | 1 min | 16:12–16:13 |
| 2026-10-10 | F-PANELEAVE: opening another input asks before dropping unsaved editor changes (S26 gap) | fix | 3–8 min (table) | 3 min | 16:12–16:15 |
| 2026-10-10 | H-OSC: osc.js Help rewritten (feedback rows, Companion, HC1-HC11, patterns, allow-list, scripts, TouchOSC, shaping, encoder) | help | rough guess 10–15 min (no data) | 10 min | 16:06–16:16 |
| 2026-10-10 | Full run 2 (random): action_interaction 83 failed (LD14 fixtures), 2 more (LD fixture, Help Cancel) | test run | ~5 min (table) | 5:07 | 16:16–16:21 |
| 2026-10-10 | H-CFG follow-up: Help says opening another input asks Save/Discard/Cancel | help | 3–5 min (brief) | 1 min | 16:22–16:23 |
| 2026-10-10 | LD14 follow-up: 20 fixture profiles to v16 + Logical Device set up through its API | test fix | 3–8 min (table) | 3 min | 16:22–16:25 |
| 2026-10-10 | F-LISTENPORT: Listen failure names the port holder in one message (S18 gap) | fix | 3–8 min (table) | 2 min | 16:23–16:25 |
| 2026-10-10 | MAP3: map lines for pane-leave, Listen port holder, fixtures | map catch-up | 5–7 min (table) | 1 min | 16:26–16:27 |
| 2026-10-10 | Full run 3 (seed 179731): 3 order-dependent failures (pass alone); action_interaction 75 pass | test run | ~5 min (table) | 5:26 | 16:26–16:31 |
| 2026-10-10 | FLK-OSCLAYOUT: test_osc_scripts left OscRuntime._running True; monkeypatch | test fix | 3–8 min (table) | 2 min | 16:31–16:33 |
| 2026-10-10 | FLK-SWAP: leaked Home card lists reloaded during swap test; conftest quiets them | test fix | 3–8 min (table) | 9 min | 16:32–16:41 |
| 2026-10-10 | FLK-OSCBACKEND: test_fix_X3 left a held keyboard layout; try/finally discard | test fix | 3–8 min (table) | 9 min | 16:32–16:41 |
| 2026-10-10 | Lead: module_model lambda -> bound method (card lists freed), conftest drops held layouts after each test; tests first | lead fix | no timing data yet | ~2 min | 16:40–16:42 |
| 2026-10-10 | Full run 4 (seed 179731, new split): 1 order-dependent (logger mock); fixed | test run | ~5 min (table) | 5:12 | 16:42–16:48 |
| 2026-10-10 | Lead: ST1 and FC1 decisions recorded; 02 S108 updated for Allow mode | spec | no timing data yet | 2 min | 16:50–16:52 |
| 2026-10-10 | FC1-CLEAR: Find Clear resets Type and Output (cleared signal) + Help + spec | fix | 3–8 min (table) | 2 min | 16:51–16:53 |
| 2026-10-10 | Full run 5 (random): all passed (5249 unit + 75 + 47) | test run | ~5 min (table) | 4:58 | 16:53–16:58 |
| 2026-10-10 | Lead: lint, commit 3702e630, push, tracker | lead commit | no timing data yet | 1 min | 16:58–16:59 |
| 2026-10-10 | Q15-TEST: History Configuration-row profile filter test (Q16) | test | 3–8 min (table) | 2 min | 17:10–17:12 |
| 2026-10-10 | T86-APOS: 'can t' not reproduced (real dialog draws can't) | study | 3–8 min (table) | 3 min | 17:10–17:13 |
| 2026-10-10 | ORPHAN: runner ends each part's process tree (Job Object), test_final_01 children via proc_tree | test fix | 3–8 min (table) | 3 min | 17:10–17:13 |
| 2026-10-10 | H2-OSC: osc.js gap fill (Find, Appearance, card, History, Bulk, encoder) + 11 Show me links | help | rough guess 15–25 min (no data) | 3 min (agent's clock; looks short) | 17:12–17:15 |
| 2026-10-10 | H2-TOOLS: tools/device_library/button_map gap fill + 15 Show me links | help | rough guess 15–25 min (no data) | 4 min | 17:12–17:16 |
| 2026-10-10 | H2-CFG: configuration_actions.js gap fill (Treat as, unfinished actions, recovery, macro delay) + 18 Show me links | help | rough guess 15–25 min (no data) | 3 min (agent's clock; looks short) | 17:12–17:15 |
| 2026-10-10 | H2-PROFILE: options/modes/LD Help gap fill (auto-load, mode rules topic, Undo) + ~20 Show me links | help | rough guess 15–25 min (no data) | 4 min | 17:12–17:16 |
| 2026-10-10 | DEAD-LEFT: 4 dead items removed (action_label.py, settings, signals); existing OSC input now selected (S14 gap) | fix | 3–8 min (table) | 5 min | 17:11–17:16 |
| 2026-10-10 | H2-HOME: home_devices/getting_started gap fill (cards, delete, Module Setup, pack refusals, Help window, command line) + ~15 links | help | rough guess 15–25 min (no data) | 4 min (agent's clock; doubtful) | 17:12–17:16 |
| 2026-10-10 | EW-1: 12 of 17 editors fit at pane minimum; ActionSelector label row; 5 left (ActionNode header) | refactor | 5–10 min (table) | 11 min | 17:11–17:22 |
| 2026-10-10 | EW-1 pass 2: title row, Root row, Map to Mouse button wrap; all editors fit at pane minimum | refactor | 5–10 min (table) | 7 min (whole job 19) | 17:23–17:30 |
| 2026-10-10 | MAP4: map lines for dead code, EW-1, ORPHAN, Help notes; action_label.py off the map | map catch-up | 5–7 min (table) | 2 min | 17:31–17:33 |
| 2026-10-10 | Full run 6 (seed 869523): unit-4 access violation in test_handson_G2_options_labels setup (no summary, 204 s); 1 order-dependent card-list count | test run | ~5 min (table) | 5:10 | 17:31–17:36 |
| 2026-10-10 | Q15-BM: Button Map History filter test (6), map gap 14 closed | test | 3–8 min (table) | 3 min | 17:50–17:53 |
| 2026-10-10 | T56: to-do 56 items already fixed (a3f448d2); S59 test restored | study+test | 3–8 min (table) | 1 min | 17:51–17:52 |
| 2026-10-10 | Lead: removed parked to-dos 58, 60, 70, 71, 74, 75, N22 (user); marked 62-69 done | lead | no timing data yet | 1 min | 17:52–17:53 |
| 2026-10-10 | Lead: to-do 92 won't fix (todo, map, tracker) | lead | no timing data yet | 1 min | 17:56–17:57 |
| 2026-10-10 | TR-FRAME: Trace framework study for OSC trace | study | rough guess 5–10 min (no data) | 2 min | 17:55–17:57 |
| 2026-10-10 | PROC-2: 159 test files start children via proc_tree; guard test | test fix | 3–8 min (table) | 11 min (159 files) | 17:51–18:02 |
| 2026-10-10 | Lead: OSC trace plan (studies + plan, no code) | plan | no timing data yet | ~8 min | 17:55–18:03 |
| 2026-10-10 | CRASH-G2: leaked test Backends' 60 s recovery timers likely crashed unit-4; conftest stops them (not reproduced) | crash hunt | rough guess 10–20 min (no data) | 32 min | 17:37–18:09 |
| 2026-10-10 | TR-DOCS: spec 01 S146/S148/S149 + 09 S166-S172, glossary, Help for OSC trace | docs | rough guess 10–15 min (no data) | 2 min | 18:07–18:09 |
| 2026-10-10 | TR-CORE: OSC trace API, row + 5 area ticks, rate limit, 10-then-quiet, log_limited | fix | rough guess 10–15 min (no data) | 4 min | 18:07–18:11 |
| 2026-10-10 | TR-RX: Receive/Inputs/Run trace taps, E3 (no traceback for bad incoming pattern), malformed bounded | fix | rough guess 15–20 min (no data) | 9 min | 18:07–18:16 |
| 2026-10-10 | TR-OUT: Output/Feedback trace, settings in memory (E1, E2), bounded failures (E4), Send OSC refusals (E9) | fix | rough guess 15–20 min (no data) | 12 min | 18:07–18:19 |
| 2026-10-10 | TR-SETUP: Setup/files/scripts/conditions trace; E5-E8, E10 fixed (quiet errors, bounded logs) | fix | rough guess 15–20 min (no data) | 12 min | 18:08–18:20 |
| 2026-10-10 | TR-E2E: end-to-end OSC trace test (13) over loopback; failed 8/13 before, passes now | test | rough guess 15–25 min (no data) | 12 min | 18:08–18:20 |
| 2026-10-10 | TR-POLISH: feedback names input, wildcard no double line, settings read under Setup | fix | 3–8 min (table) | 2 min | 18:21–18:23 |
| 2026-10-10 | Full run 7 (seed 382285): all passed (5566 unit + 75 + 47) | test run | ~5 min (table) | 5:15 | 18:23–18:29 |
| 2026-10-10 | MAP5: OSC trace map lines, spec built marks, Help/glossary wording matched to code | map catch-up | 5–7 min (table) | 9 min | 18:20–18:29 |
| 2026-10-10 | Lead: lint, commit 4e56e49a, push, tracker | lead commit | no timing data yet | 2 min | 18:29–18:31 |
| 2026-10-10 | INV-VJOY4: vJoy picker drops a switch to vJoy 4 when the control isn't on vJoy 4 (output_modules.py setState) | study | rough guess 10–15 min (no data) | 3 min | 18:35–18:38 |
| 2026-10-10 | INV-OSCRUN: no bug; OSC fires at Run with or without Monitor; 2 trace nits (double Monitor lines, Run using an open port not said) | study | rough guess 10–15 min (no data) | 5 min | 18:35–18:40 |
| 2026-10-10 | VJ1: vJoy picker switch really moves the binding (output_modules.py), S136 | fix | 3–8 min (table) | 3 min | 18:54–18:57 |
| 2026-10-10 | TQ1: 10-then-quiet errors only, Monitor double lines, Run uses open port | fix | 3–8 min (table) | 4 min | 18:45–18:49 |
| 2026-10-10 | OL1: OSC always listens while enabled (open_always/close_always, start-up call) | fix | rough guess 5–10 min (no data) | ~7 min | 18:49–18:56 |
| 2026-10-10 | OSC action outputs traced (vJoy/mouse writes from OSC inputs) | fix | rough guess (no data) | 2 min | 18:56–18:58 |
| 2026-10-10 | Full run 8 (seed 699739): all passed (5580 unit + 75 + 47) | test run | ~5 min (table) | 5:05 | 18:59–19:04 |
| 2026-10-10 | INV-VIEWER: vJoy Viewer drops OSC/LD wires (source-claim filter in module_pairing._module_pair_rows) | study | rough guess 5–10 min (no data) | 2 min | 19:08–19:10 |
| 2026-10-10 | INV-HILITE: OSC row highlight is off by spec (09 S32, 05 S131); options A tint / B jump | study | rough guess 5–10 min (no data) | 3 min | 19:08–19:11 |
| 2026-10-10 | VJ1b: vJoy turned off: picker marks (not available) and moves binding; write blocked, logged once; refresh works | fix | 3–8 min (table) | 8 min | 19:04–19:12 |
| 2026-10-10 | BUG-STOP: not a bug (port closed at quit, per decision); real Run/Stop test added | study+test | 3–8 min (table) | 2 min | 19:12–19:14 |
| 2026-10-10 | FIX-VIEWER: vJoy Viewer lists/lights OSC and LD wires (claim filter + OSC card name) | fix | rough guess 5–10 min (no data) | 3 min | 19:11–19:14 |
| 2026-10-10 | QML-WARN: 3 console messages fixed (Monitor release slot, Configuration page jump timer) | fix | 3–8 min (table) | 4 min | 19:12–19:16 |
| 2026-10-10 | Full run 9 (seed 55000): all passed (5593 unit + 75 + 47) | test run | ~5 min (table) | 5:05 | 19:16–19:21 |
| 2026-10-10 | Lead: lint, commit + push | lead commit | no timing data yet | 1 min | 19:21–19:22 |
| 2026-10-10 | DOCS: spec 09 S32/S141, 05 S131/S137-S139, 03 S30/S78a, glossary, Help for can't-send + OSC row | docs | rough guess 10–15 min (no data) | ~2 min (agent clock; doubtful) | 19:59–20:01 |
| 2026-10-10 | CI-TEST: test_final_09 S68 race (History writer builds its own Configuration) fixed in test | test fix | 3–8 min (table) | 4 min | 20:00–20:04 |
| 2026-10-10 | MK-CARD: source Home card red outline + line + tooltip; lead wired StatusPage | fix | rough guess 10–15 min (no data) | 5 min (+1 lead) | 19:59–20:05 |
| 2026-10-10 | MK-PICK: cant_send_text/bindings + red ⚠ in vJoy box, note removed (S53) | fix | rough guess 10–15 min (no data) | 8 min | 19:59–20:07 |
| 2026-10-10 | LOCK: singleton creation thread-safe (per-class RLock, double-checked) | fix | 3–8 min (table) | 1 min | 20:06–20:07 |
| 2026-10-10 | OSC-ROW: OSC row tint while pressed + follow while stopped (follows_press, followInput) | fix | rough guess 10–15 min (no data) | 9 min | 19:59–20:08 |
| 2026-10-10 | MK-ROWS: red ⚠ on rows + Find tick 'Can't be sent' on all four pages | fix | rough guess 10–15 min (no data) | 10 min | 19:59–20:09 |
| 2026-10-10 | NOTICE: profile-load notice naming bindings that can't be sent | fix | rough guess 5–10 min (no data) | 2 min | 20:07–20:09 |
| 2026-10-10 | XMARK: can't-send for Xbox, Logical Device, Send OSC (+ macro LD step), rows and card included | fix | rough guess 15–20 min (no data) | 5 min | 20:07–20:12 |
| 2026-10-10 | FOLLOW: LD + Keyboard tint/follow, LD axis bar, quick tap (live_follow.py) | fix | rough guess 10–15 min (no data) | 6 min | 20:09–20:15 |
| 2026-10-10 | WIRE-BARS: Configuration wire label red ⚠ + tooltip, OSC fader bars, OSC quick-tap press mark | fix | rough guess 10–15 min (no data) | ~6 min (agent clock unreliable) | 20:12–20:18 |
| 2026-10-10 | OSCNAME: Send OSC saves target name; Configuration quick tap checked (no fix needed) | fix | rough guess 10–15 min (no data) | 5 min | 20:15–20:20 |
| 2026-10-10 | MAP6: map + glossary for the can't-send batch (12 line groups + OSCNAME) | map catch-up | 5–7 min (table) | 6 min | 20:19–20:25 |
| 2026-10-10 | Full run + lint (can't-send batch, run 1): 5 failures (4 old-behaviour tests, 1 timing) | test | 5–6 min (table) | 6 min | 20:25–20:31 |
| 2026-10-10 | Full run + lint (can't-send batch, run 2): all green except unit-6 stalled in test_final_01 s12 (child app >120 s; passes alone 1.5 s) | test | 5–6 min (table) | 6 min | 20:31–20:37 |
| 2026-10-10 | Full run + lint (can't-send batch, run 3): no stall; 2 OSC page journeys fail (also alone) | test | 5–6 min (table) | 5 min | 20:39–20:44 |
| 2026-10-10 | OSCFAIL: 2 OSC journeys bound real port 8001 (stub on SingletonDecorator, not class); tests fixed | fix | 3–8 min (table) | 3 min | 20:45–20:48 |
| 2026-10-10 | HARNESS: journeys listen for OSC on 127.0.0.1 at an OS-picked port; new j12 (3) | fix | 3–8 min (table) | 3 min | 20:49–20:52 |
| 2026-10-10 | Full run + lint (can't-send batch, run 4): all green except order-dependent test_card_list_signal_release; test rewritten to warm up first | test | 5–6 min (table) | 5 min | 20:52–20:57 |
| 2026-10-10 | Full run + lint (can't-send batch, final): all green, seed 273667 | test | 5–6 min (table) | 5 min | 21:03–21:07 |
| 2026-10-11 | Lead: CI 51f5d8be triage + fix plan (Xbox width, j11 limit, LD extra release), read-only checks incl. old-vs-new j11 timing | lead | no timing data yet | 7 min | 04:33–04:40 |
| 2026-10-11 | Lead: off-screen screenshots of Map to Xbox editor, normal vs ⚠ (cut off) | lead | no timing data yet | 5 min | 04:41–04:46 |
| 2026-10-11 | JLIMIT: journey child run-time limit 100 s (harness 110 s); proof with limit 5 | fix | 3–8 min (table) | 2 min | 04:49–04:51 |
| 2026-10-11 | WIDTH: ⚠ boxes sized to shown text (4 editors), forced-⚠ width cases | fix | 3–8 min (table) | 5 min | 04:49–04:54 |
| 2026-10-11 | Lead: EW-2 plan + off-screen screenshots (Map to vJoy, Map to Logical Device at min/default pane) | lead | no timing data yet | ~3 min | 04:54–04:56 |
| 2026-10-11 | CI-LD: mechanism of extra release found (stale mode copy in ButtonReleaseActions), trigger not reproduced; no change | fix | 3–8 min (table) | 10 min | 04:49–04:59 |
| 2026-10-11 | Full run + lint (CI fixes: ⚠ width, journey limit): all green, seed 341426 | test | 5–6 min (table) | 5 min | 05:00–05:05 |
| 2026-10-11 | Lead: mock-up of option a) (narrow editors) in a throwaway worktree, 3 renders + comparison sheet | lead | no timing data yet | 9 min | 05:07–05:16 |
| 2026-10-11 | Lead: option a) mock-up re-rendered incl. red ⚠ state, sheet of 12 renders | lead | no timing data yet | 3 min | 05:16–05:19 |
| 2026-10-11 | CI on bab82917 (CI fixes) | ci | ~10 min (table) | ~13 min | 05:06–05:19 |
| 2026-10-11 | Lead: plan for to-dos 93-95 (read-only code checks) | lead | no timing data yet | 3 min | 05:23–05:26 |
| 2026-10-11 | RELMODE: release reads the live mode; extra release and skipped release proven on old code (3 tests) | fix | 3–8 min (table) | 3 min | 05:23–05:26 |
| 2026-10-11 | NARROW-LD: Map to Logical Device option a) layout (Speed overflow at default width also fixed) | fix | 3–8 min (table) | ~6 min (agent clock 05:23–05:27 too short) | 05:23–05:29 |
| 2026-10-11 | NARROW-VJ: Map to vJoy option a) layout; vJoy/control boxes size to widest text | fix | 3–8 min (table) | 5 min | 05:23–05:28 |
| 2026-10-11 | Full run + lint (editor layout + release fix): all green, seed 836712 | test | 5–6 min (table) | 6 min | 05:29–05:35 |
| 2026-10-11 | NOTICE-ROWS: rows, Find tick, Home card follow signal.cantSendChanged (4 tests) | fix | 3–8 min (table) | 2 min (agent clock) | 05:39–05:41 |
| 2026-10-11 | COND-95: ⚠ checked in Condition, macro, Script pickers (7 tests); Script page box 4 px past edge | test | 3–8 min (table) | 4 min | 05:39–05:43 |
| 2026-10-11 | LD-94: LD events synthetic + LD editor follows cantSendChanged (5 tests) | fix | 3–8 min (table) | 5 min | 05:39–05:44 |
| 2026-10-11 | NOTICE-OUT: output.notify_cant_send + sources + picker/Xbox/OSC listeners (8 tests) | fix | 3–8 min (table) | 7 min | 05:38–05:45 |
| 2026-10-11 | SCRIPT-98: Script setting name gives way, vJoy picker keeps natural width; 100/150/200 % cases | fix | 3–8 min (table) | ~3 min (agent clock) | 05:47–05:50 |
| 2026-10-11 | Full run + lint (93-95, 98): 1 failure (test_osc_run x2 alone, notice vs fake profile), 7 lint | test | 5–6 min (table) | 5 min | 05:50–05:55 |
| 2026-10-11 | OSCRUN-FIX: test_osc_run fake profile items → real InputItem (session app's card list follows the notice) | fix | 3–8 min (table) | 2 min | 05:57–05:59 |
| 2026-10-11 | Lead: test impact sweep (fake profiles vs new notice; old names) — 11 OSC test files moved to real InputItem; 20 files run targeted | lead | no timing data yet | 6 min | 05:57–06:03 |
| 2026-10-11 | Full run + lint (after sweep): 5 order-dependent failures (macro setting missing x4, osc_run fake profile get_input_item) | test | 5–6 min (table) | 5 min | 06:03–06:08 |
| 2026-10-11 | ORDER-OSC: leaked page models from test_final_05 (deleteLater never ran) followed the notice; helper deletes at once + conftest guard | fix | 3–8 min (table) | 10 min | 06:06–06:16 |
| 2026-10-11 | ORDER-MACRO: test_card_cant_send's fresh Configuration got the macro plugin's settings on first import; _settings_kept copies them back | fix | 3–8 min (table) | 18 min | 06:06–06:24 |
| 2026-10-11 | Full run + lint (93-95, 98, test isolation fixes): all green, seed 99154 | test | 5–6 min (table) | 5 min | 06:25–06:30 |
| 2026-10-11 | AUD-DEVNAMES: device name audit (3 missed updates on rename, 1 minor, spec question 10 S7) | research | 5–10 min (table) | ~2 min (agent clock) | 06:30–06:32 |
| 2026-10-11 | AUD-DRIVEN: 'Driven by' audit (4 proven stale cases, 2 by code; M5 Swap/Change vJoy send no signal) | research | 5–10 min (table) | 4 min | 06:30–06:34 |
| 2026-10-11 | AUD-CLAIMS: claims audit (vJoy sends fresh; Home output cards keep an old claim copy, probe-proven; keep 1 s poll) | research | 5–10 min (table) | 4 min | 06:30–06:34 |
| 2026-10-11 | AUD-LD: Logical Device names audit (3 views miss both signals, script variable creates a control silently) | research | 5–10 min (table) | 5 min | 06:30–06:35 |
| 2026-10-11 | WIDTH-SPLIT: width test children chunked (≤20 jobs, lazy per test); slowest child 35 s → 13.8 s | fix | 3–8 min (table) | 5 min | 06:36–06:41 |
| 2026-10-11 | Full run + lint (width split): 1 order failure test_ld_pick (also on CI a0584ac3) | test | 5–6 min (table) | 5 min | 06:42–06:47 |
| 2026-10-11 | CI on a0584ac3: failed (width test stall, fixed in tree; test_ld_pick order) | ci | ~10 min (table) | ~15 min | 06:30–06:45 |
| 2026-10-11 | ORDER-LDPICK: found program cause (Send OSC/Xbox can't-send refresh reported as action edits); stopped for user | fix | 3–8 min (table) | 4 min | 06:47–06:51 |
| 2026-10-11 | EDITFIX: display_only_signals in ActionModel; Send OSC/Map to Xbox ⚠ refresh not an edit (3 tests) | fix | 3–8 min (table) | 2 min (agent clock) | 06:59–07:01 |
| 2026-10-11 | Full run + lint (EDITFIX + width split): all green, seed 719001 | test | 5–6 min (table) | 5 min | 07:02–07:07 |
| 2026-10-11 | Lead: commit/push b96fab67, signals + contract for audit batch, 7 briefs | lead | no timing data yet | 3 min | 07:07–07:10 |
| 2026-10-11 | OSC-LD: OSC Feedback names from memory, page follows logicalDeviceModified (4 tests) | fix | 3–8 min (table) | 2 min | 07:09–07:11 |
| 2026-10-11 | NAMES: Library, device strip, InputIdentifier, DeviceNames relay follow deviceNamesChanged (4 tests) | fix | 3–8 min (table) | 3 min | 07:09–07:12 |
| 2026-10-11 | VIEWERS: 6 viewer files follow bindings/names/LD/module-files notices (21 tests) | fix | 3–8 min (table) | 4 min | 07:09–07:13 |
| 2026-10-11 | SPEC: 14 statements + 6 gaps for D-01-OWNER-NOTICES; S36 and claims-cache reworded | map catch-up | 5–7 min (table) | 5 min | 07:09–07:14 |
| 2026-10-11 | HOME: Home cards follow bindings/names/module files; user's device names on cards + page title (5 tests) | fix | 3–8 min (table) | 6 min | 07:08–07:14 |
| 2026-10-11 | Lead: start-up watcher lines (joystick_gremlin.py), Button Map poll → notice, copy-from label | lead | no timing data yet | 4 min | 07:14–07:18 |
| 2026-10-11 | NOTICES: owners send bindings/names/module-files notices, LD rows announce, gremlin/notice.py BurstNotice (17 tests) | fix | 3–8 min (table) | 8 min | 07:08–07:16 |
| 2026-10-11 | Lead: dead history hook removed; impact sweep 18 files run on their own (167 passed) | lead | no timing data yet | 3 min | 07:16–07:19 |
| 2026-10-11 | TEST-SWEEP: owner-notice end-to-end (9; 8 fail on old code) + sweep (2 found, 1 fixed) — ran a ~5 min --changed run without OK | test | 3–8 min (table) | 19 min | 07:09–07:28 |
| 2026-10-11 | Lead: Button Map profileModes binding fix, spec marked built, gaps closed, targeted 59 + map guards | lead | no timing data yet | 4 min | 07:28–07:32 |
| 2026-10-11 | Full run + lint (audit batch): 1 order failure (ld ⚠ test counted a pending notice) → settle first | test | 5–6 min (table) | 5 min | 07:30–07:35 |
| 2026-10-11 | VJ2-E2E: harness vjoy_ids + Change vJoy Output e2e (fails on old code: wire label, Driven by, Home cards) | test | 3–8 min (table) | 5 min | 07:35–07:40 |
| 2026-10-11 | Full run + lint (audit batch final): all green, seed 183838 | test | 5–6 min (table) | 5 min | 07:41–07:46 |
| 2026-10-11 | CI on b96fab67 | ci | ~10 min (table) | ~13 min | 07:08–07:21 |
| 2026-10-11 | RELNOTES: release-notes/1.0.32.md (passes release_body check) | docs | rough guess 5–10 min | 1 min | 07:48–07:49 |
| 2026-10-11 | RIG: harness sticks= + RIG preset + unplug/replug through the real device-change path (smoke 2) | test | 3–8 min (table) | 2 min (agent clock) | 07:47–07:49 |
| 2026-10-11 | J13: multi-device journey (7; 6 pass; found vJoy Viewer device list ignores the user's device name) | test | 3–8 min (table) | 4 min | 07:47–07:51 |
| 2026-10-11 | MAPCHECK: pre-release full map check (counts recounted 1249 S / 379 gaps, 96 line counts, stale tags) | map catch-up | 5–7 min (table) | 4 min | 07:48–07:52 |
| 2026-10-11 | E2E-PRESET: owner-notice e2e on the shared rig (10 pass) | test | 3–8 min (table) | 6 min (mostly waiting on RIG) | 07:47–07:53 |
| 2026-10-11 | PAIR-NAMES: vJoy Viewer device list shows/follows the user's device names (3 tests; j13 7/7) | fix | 3–8 min (table) | 2 min | 07:52–07:54 |
| 2026-10-11 | Full run + lint (release + multi-device): 2 failures (built-in table outside device_class; test_final_02 child timeout under load, passes alone) | test | 5–6 min (table) | 6 min (unit-3 425 s) | 07:55–08:01 |
| 2026-10-11 | Lead: device_class.home_key; module_pairing uses it; 75 targeted pass | lead | no timing data yet | 3 min | 08:01–08:04 |
| 2026-10-11 | CI on 4ada874f (release commit) | ci | ~10 min (table) | 16 min | 08:02–08:18 |
| 2026-10-11 | Release build 1.0.32 (release-exe workflow, publish) | release | no timing data yet; rough guess 10–20 min | 5 min | 08:18–08:23 |
| 2026-10-11 | SPEC-PKG: device-folders spec draft for review (scratch) | map catch-up | 5–7 min (table) | 2 min | 09:05–09:07 |
| 2026-10-11 | SPEC-PLANES: background/foreground spec draft for review (scratch) | map catch-up | 5–7 min (table) | 2 min | 09:05–09:07 |
| 2026-10-11 | SPEC-W07: page 07 + glossary written for both features (S106–S127) | map catch-up | 5–7 min (table) | 2 min | 09:19–09:21 |
| 2026-10-11 | SPEC-W-OTHER: pages 03/08/10 + README for both features | map catch-up | 5–7 min (table) | 3 min | 09:19–09:22 |
| 2026-10-11 | Lead: page 07 README count + cross-reference check; decisions/todo/tracker for both features | lead | no timing data yet | 6 min | 09:19–09:25 |
| 2026-10-11 | ARCH: device-folders contract (+3 scouts stopped once the contract covered callers) | research | 5–10 min (table) | 7 min | 09:27–09:34 |
| 2026-10-11 | A2 MOVE: one-time move OT-1 (folders_move.py, start-up call, 17 tests) | feature | no timing data; rough guess 25–40 min | 7 min | 09:35–09:42 |
| 2026-10-11 | A5 HISTORY: History per folder, restore by id, old entries readable (6 tests) | feature | no timing data; rough guess 25–40 min | 7 min | 09:35–09:42 |
| 2026-10-11 | A4b DEVICES: rename renames folder (refused if busy), scan sync, LD/OSC paths, auto map, diagnostics (13 tests) | feature | no timing data; rough guess 30–45 min | 8 min | 09:35–09:43 |
| 2026-10-11 | A6 EXPORT: device_zip (.gmap/.gtemplate), Device Pack on folders, DeviceExport + dialog (16 tests); fixed _module_items KeyError | feature | no timing data; rough guess 30–45 min | 8 min | 09:35–09:43 |
| 2026-10-11 | A1 STORE: store + registry + validate on device folders (30 tests) | feature | no timing data; rough guess 30–45 min | 10 min | 09:34–09:44 |
| 2026-10-11 | A4a SETUP-UI: Module Setup folder label, import from folders, Import Image, Delete Device, History filters, Export/Import Device menu items (8 tests) | feature | no timing data; rough guess 30–45 min | 9 min | 09:35–09:44 |
| 2026-10-11 | Lead: routing A1/A4a/A6 follow-ups; Calibration deviceIdOf slot + test; D-08-GMAP-IMPORT recorded | lead | no timing data yet | 5 min | 09:44–09:49 |
| 2026-10-11 | A1 follow-up: file_direction reads the file's direction; damaged message names the folder (2 tests) | fix | 3–8 min (table) | 1 min | 09:45–09:46 |
| 2026-10-11 | A7 LIBRARY: setups as .gmap, autosave whole folder, Swap/Copy pictures per folder, Remove removes folder, rename refusal (10 tests) | feature | no timing data; rough guess 30–45 min | 10 min | 09:36–09:46 |
| 2026-10-11 | A6 follow-up: .gmap import with bindings = one Undo step (3a); dialog opens from A4a props; messages name the folder | fix | 3–8 min (table) | 2 min | 09:45–09:47 |
| 2026-10-11 | Lead: D-10-GMAP-SETUPS spec wording (10 S14 S44, new S63) + decision | lead | no timing data yet | 2 min | 09:44–09:46 |
| 2026-10-11 | Lead: map rows for new files (device_zip, device_export, DialogDeviceExport, folders_move); move message box suppressed under tests + test; routing | lead | no timing data yet | 3 min | 09:46–09:49 |
| 2026-10-11 | A7 follow-up: every setup .gmap (bindings-only, damaged), device_zip no_file_ok/has_folder (2 tests + 1 strict xfail) | fix | 3–8 min (table) | 2 min | 09:48–09:50 |
| 2026-10-11 | Lead: device_pack._from_gmap restores a damaged .gmap's bindings (10 S20a); strict xfail removed; 30 pass | fix | 3–8 min (table) | 3 min | 09:50–09:53 |
| 2026-10-11 | A3 BUTTONMAP: edit temp folder, unused-picture clean-up, recovery.json, copy/template pictures, templates as folders + .gtemplate, Picture missing placeholder, rename refusal shown (13 tests) | feature | no timing data; rough guess 35–55 min | 16 min | 09:35–09:51 |
| 2026-10-11 | Lead: A3 follow-up analysis (Module Setup photo vs edit folder), SETUP-PHOTO started, test routing | lead | no timing data yet | 2 min | 09:51–09:53 |
| 2026-10-11 | Lead: device_pack._zip_readable accepts .gmap (every Library .gmap export failed read-back) | fix | 3–8 min (table) | 2 min | 09:55–09:57 |
| 2026-10-11 | SETUP-PHOTO: Module Setup Import Image waits in the setup edit; Cancel leaves the folder unchanged; Save one write (2 tests) | fix | 3–8 min (table) | 5 min | 09:52–09:57 |
| 2026-10-11 | A8a-5: history/home/handson/help tests moved to device folders (11 files; 2 tests that had been passing without testing anything now really test) | agent tests | no timing data yet | 9 min | 09:49–09:58 |
| 2026-10-11 | Lead: renameTemplate writes the name before moving the folder (a failure leaves both as they were); Help "Device folder" label; the help test checks "·" toggle rows word by word | fix | 3–8 min (table) | 3 min | 09:58–10:01 |
| 2026-10-11 | A8a-1: Device Pack / audit tests moved to device folders (13 files, 141 pass, 5 retired for removed file bindings/choices) | agent tests | no timing data yet | 13 min | 09:48–10:01 |
| 2026-10-11 | A8a-2: Library / Logical Device tests moved to device folders (64 files checked, 23 changed, 1 retired; found the twin folder bug) | agent tests | no timing data yet | 13 min | 09:48–10:01 |
| 2026-10-11 | Lead: store.device_dir finds the folder holding exactly the id and name first (an unplugged twin wrote into the other twin's folder) | fix | 3–8 min (table) | 3 min | 10:02–10:02 |
| 2026-10-11 | A8a-4: batch/final tests moved to device folders (48 files, 884 pass, 16 edited, 1 retired for removed 07 S81) | agent tests | rough guess 30 min | 14 min | 09:49–10:03 |
| 2026-10-11 | A8a-3: Button Map / configuration tests moved to device folders (48 files, 912 pass, 14 edited, none retired) | agent tests | no timing data yet | 20 min | 09:48–10:08 |
| 2026-10-11 | A8b: tests m–z, journeys, smoke scripts moved to device folders (about 60 files; 1 file and 6 tests retired for removed rules; 18 failures routed) | agent tests | rough guess 35–55 min | 37 min | 09:36–10:13 |
| 2026-10-11 | MAP-3: map pages 04, 06, 09, 10 for device folders (10 statements marked built; found 2 Library window .gmap bugs) | docs | 3–8 min (table) | 4 min | 10:09–10:13 |
| 2026-10-11 | MAP-2: map pages 07, 08 for device folders (14 statements built, 6 partly) | docs | 3–8 min (table) | 6 min | 10:09–10:15 |
| 2026-10-11 | Lead: check of A8b's failures, split into 5 fix agents | lead | no timing data yet | 5 min | 10:13–10:17 |
| 2026-10-11 | MAP-1: map pages 01, 02, 03 for device folders (16 statements marked built) | docs | 3–8 min (table) | 9 min | 10:09–10:18 |
| 2026-10-11 | FIX-STORE: second paste gets its own name; built-in lists into device_class; refused move logs a warning | fix | 3–8 min (table) | about 3 min | 10:16–10:19 |
| 2026-10-11 | FIX-OSC-T: 4 OSC carry test files read the .gmap export (39 pass) | agent tests | 3–8 min (table) | 2 min | 10:16–10:18 |
| 2026-10-11 | FIX-LIB: Library window export adds .gmap (no X.gmap.gmap), import takes .gmap (3 new tests) | fix | 3–8 min (table) | 3 min | 10:16–10:19 |
| 2026-10-11 | FIX-BM: Button Map Save refused on a damaged file copies no picture (07 S12, GL-079) | fix | 3–8 min (table) | 5 min | 10:16–10:21 |
| 2026-10-11 | Lead: the damage check moved into store.commit_edit (all callers), loop variable fix; new store test fails on the old order | fix | 3–8 min (table) | 3 min | 10:20–10:23 |
| 2026-10-11 | FIX-PACK: Device Pack writes through the store again; pack_checks.py (modules layer imports no UI); wires handed to device_zip | fix | 3–8 min (table) | 6 min | 10:16–10:22 |
| 2026-10-11 | Lead: applied FIX-PACK's 3 call-site edits, test impact sweep (--changed, ~6500 tests, 3 failures fixed), map lines + README counts, to-do | lead | sweep: no timing data yet; rough guess 3–5 min | sweep 7 min; whole step 12 min | 10:23–10:31 |
| 2026-10-11 | Full run + lint (device folders): 6449 unit + journeys + interaction; 1 order-dependent failure (test_audit_devices, seed 758199); lint 0 new | test | 5–6 min (table) | 6 min run, 1 min lint | 10:31–10:37 |
| 2026-10-11 | TRACE-ORDER: order-dependent test_audit_devices failure = a test leaving a pJoy Pro folder; fixture cleans it (test only) | fix | 3–8 min (table) | 7 min | 10:37–10:44 |
| 2026-10-11 | Lead: Export/Import Device box never opened (a Popup made as a window, "transientParent" error the user hit); StatusPage makes it on the window's overlay; new end-to-end test fails before, passes after | fix | 3–8 min (table) | 6 min | 10:46–10:46 |
| 2026-10-11 | PLAN-TESTS: step 2 test impact (about 25 files + golden images, 20–25 new tests) | review | 5–10 min (table) | 2 min | 10:46–10:48 |
| 2026-10-11 | PLAN-BUILD: step 2 build plan (trace, statement→change, data shape, split, contract, risks) | review | 5–10 min (table) | 3 min | 10:46–10:49 |
| 2026-10-11 | Confirming full run (seed 758199) + lint; commit 44ab601c; push both branches | test | 5–6 min (table) | run 6 min; commit/push 2 min | 10:45–10:52 |
| 2026-10-11 | SPEC-P: planes answers P1a–P7a into pages 07, 08, 03 (new 03 S135) | docs | 3–8 min (table) | 1 min | 10:52–10:53 |
| 2026-10-11 | Lead: decisions row D-07-PLANES-ANSWERS, todo, README count, tracker OT-2, planes contract | lead | no timing data yet | 6 min | 10:53–10:54 |
| 2026-10-11 | PD: Layers panel for planes (folded Background row with eye/lock/opacity, per-plane rows and toggles; 14 tests) | feature | rough guess 15–30 min | 6 min | 10:56–11:02 |
| 2026-10-11 | PG: print for planes (Page, Include background, 100% from the bottom picture, full resolution, views never print; 7 tests) | feature | rough guess 15–30 min | 6 min | 10:56–11:02 |
| 2026-10-11 | PA: planes Python contract (store photo helpers, planes_once OT-2, load/save, Import keeps background; 24 tests) + greyscale fix | feature | rough guess 15–30 min | 9 min + 1 min | 10:55–11:05 |
| 2026-10-11 | PE: planes menus + properties (Move to Background/Foreground, Reset Shape, Look section, 4000 px cap; 7 tests) | feature | rough guess 15–30 min | 8 min | 10:56–11:04 |
| 2026-10-11 | PC: planes editor core (planes, plane-limited stacking/hit/snap, faint foreground, chips follow, Undo nodes-only, look URLs, planeMoved; 15 tests) | feature | rough guess 15–30 min | 10 min | 10:56–11:06 |
| 2026-10-11 | PB: planes carry-through (Device Pack export/import background, Library photo, Copy carries background, Logical Device card, Swap; 9 tests) | feature | rough guess 15–30 min | 12 min | 10:55–11:07 |
| 2026-10-11 | PD follow-up: Move to Background/Foreground in the Layers row menu (16 tests) | fix | 3–8 min (table) | 2 min | 11:05–11:07 |
| 2026-10-11 | PF: planes window (Background menu, mode switch/banner/hint/Esc/Ctrl+B, plane view settings, photo special cases removed, Copy background tick, Space-drag pan, Moved-to message, look URLs; 4 tests incl. off-screen window) | feature | rough guess 15–30 min | 13 min | 10:56–11:09 |
| 2026-10-11 | CI on 44ab601c (device folders): 1 order-dependent failure (test_final_05 plugin-directory a list, seed 867771) | ci | ~10 min (table) | 17 min (parts ran ~15 min) | 10:52–11:09 |
| 2026-10-11 | PF follow-up: opacity slider value lost when entering Background mode (pending save) | fix | 3–8 min (table) | 1 min | 11:13 |
| 2026-10-11 | TRACE-CI: CI failure test_final_05 = the test made the plugin manager under its fake settings when no earlier test had; makes it first (test only) | fix | 3–8 min (table) | 5 min | 11:10–11:15 |
| 2026-10-11 | PT: existing tests moved to planes (photo fixtures → background nodes, Photo flows → Background, Layers row, look API, Help words; 1 file retired) | agent tests | rough guess 15–30 min | 19 min | 10:56–11:15 |
| 2026-10-11 | PH-HELP: "Background and foreground" Help topic, Photo wording removed (55 Help tests) | docs | 3–8 min (table) | 2 min | 11:16–11:18 |
| 2026-10-11 | PH-MAP: map pages 03, 07, 08, 10 for planes (about 45 statements marked built; gaps G26 G27 41 closed; G28, G29, BG-SHOWME opened) | docs | 3–8 min (table) | 7 min | 11:16–11:23 |
| 2026-10-11 | PF follow-up: Ctrl+Shift+B moves the selection to the other plane (G28) | fix | 3–8 min (table) | 1 min | 11:24 |
| 2026-10-11 | CARRY-T: background travels through History restore, .gmap, Library restore, Device Pack round trip (6 tests) | agent tests | 3–8 min (table) | 2 min | 11:24–11:26 |
| 2026-10-11 | GOLDEN: harness moved to background pictures; 48 golden files re-recorded and checked (1 open question: Background row under a kind filter) | agent tests | rough guess 10–20 min | 16 min | 11:16–11:32 |
| 2026-10-11 | CI on the step 1 test fix (test_final_05) | ci | ~10 min (table) | about 15 min | 11:16–11:31 |
| 2026-10-11 | Full run + lint (planes, seed 558790): 5 failures — 4 stale tests/tooltip fixed by the lead (49 pass), 1 order-dependent (TRACE-2); lint 0 new | test | 5–6 min (table) | run 6 min, fixes 4 min | 11:32–11:38 |
| 2026-10-11 | TRACE-2: test_final_03 order failure = Delete Device test left kept-stubs set; fixture restores Home card settings (test only) | fix | 3–8 min (table) | 6 min | 11:38–11:44 |
| 2026-10-11 | Confirming full run (seed 558790) green + lint 0 new; commit 2d14cc37; push | test | 5–6 min (table) | 6 min + 1 min | 11:44–11:50 |
| 2026-10-11 | Planes (step 2) end to end: user go 11:00 → commit 11:50 (8 build agents, 6 follow-ups, Help/map/golden/paths agents, 2 trace agents, 2 full runs) | feature batch | no timing data; rough guess 75–100 min | 50 min to commit | 11:00–11:50 |
| 2026-10-11 | Lead: Q2a Q3a spec wording (07 S120, 03 S88), decision D-07-PLANES-FOLLOWUP, Q1a split | lead | no timing data yet | 3 min | 11:53–11:56 |
| 2026-10-11 | CI on 2d14cc37 (planes) | ci | ~10 min (table) | about 19 min | 11:50–12:09 |
| 2026-10-11 | SHOWME-HELP: three Show me links in the Background topic (53 Help tests) | docs | 3–8 min (table) | 2 min | 12:08–12:10 |
| 2026-10-11 | SHOWME-CODE: show:buttonmap links (Main.qml handler + window revealForHelp; 3 end-to-end tests + link check) | fix | 3–8 min (table) | 3 min | 12:08–12:11 |
| 2026-10-11 | Q1a full run (seed 231591) green + lint 0 new; commit 6c6be17e; push | test | 5–6 min (table) | 6 min + 1 min | 12:12–12:19 |
| 2026-10-11 | Q1a Show me end to end: user go → commit | fix batch | 3–8 min per agent + full run (table) | 12 min | 12:07–12:19 |
| 2026-10-11 | ARG-W: unused photo argument removed from openForDevice and its callers (62 tests) | fix | 3–8 min (table) | 1 min | 12:29–12:30 |
| 2026-10-11 | SPEC-W: 9 stale spec sentences reworded (03 S62, 04 S2, 06 S95/LD3, 07 S106, 08 S85 S87, 09 S44 S168) | docs | 3–8 min (table) | 2 min | 12:28–12:30 |
| 2026-10-11 | OSC-W: OSC trace/Help text names OSC/module.json (5 tests failed before, 71 pass) | fix | 3–8 min (table) | 1 min | 12:29–12:30 |
| 2026-10-11 | EDT-T: editor tests for S94 S118 S122 in Background mode (6 pass, 1 strict xfail = leader-end snap lost on release) | agent tests | 3–8 min (table) | 4 min | 12:29–12:33 |
| 2026-10-11 | CI on 6c6be17e (Show me links) | ci | ~10 min (table) | about 18 min | 12:19–12:37 |
| 2026-10-11 | SCOUT-UNDO: Undo steps per transform/move gesture traced (cause: hover highlight pushes steps mid-drag) | review | 5–10 min (table) | 3 min | 12:37–12:40 |
| 2026-10-11 | Lead: commit 93862cc9 + push; spec S55a, S85 sentence, decision D-07-GESTURE-UNDO; memory: plain question numbers | lead | no timing data yet | 4 min | 12:43–12:47 |
| 2026-10-11 | LEADER: attachNear keeps the snap point on release, pictures not chip pins, owner's plane only (G30; 4 checks + xfail now passes) | fix | 3–8 min (table) | 3 min | 12:46–12:49 |
| 2026-10-11 | UNDO: one Undo step per drag (hover only repaints; gestureActive/beginGesture/endGesture/stopGesture; onCanceled; leader drop line) — 7→1 and 5→1 steps | fix | 3–8 min (table) | 10 min | 12:46–12:56 |
| 2026-10-11 | Lead: rulers golden re-recorded (history counts only), 31 golden pass | lead | no timing data yet | 4 min | 12:57–13:01 |
| 2026-10-11 | UNDO-T: one real drag per gesture kind counted (21 kinds, both planes): before 2–8 steps, after 1; found the ruler new-guide 2 steps | agent tests | 3–8 min (table) | 12 min | 12:47–12:59 |
| 2026-10-11 | Lead: ruler new guide one step (VkbRigFace beginGesture/endGesture/onCanceled); xfail removed; 32 pass | fix | 3–8 min (table) | 3 min | 12:59–13:02 |
| 2026-10-11 | CI on 93862cc9 (small items) | ci | ~10 min (table) | about 17 min | 12:43–13:00 |
| 2026-10-11 | Full run (seed 111279) + lint: 1 golden (rulers history counts after the ruler fix) re-recorded; commit 3130f65c; push | test | 5–6 min (table) | 6 min + 2 min | 13:00–13:07 |
| 2026-10-11 | Undo per drag + leader snap end to end: user go 12:46 → commit 13:07 | fix batch | 3–8 min per agent + full run (table) | 21 min | 12:46–13:07 |
| 2026-10-11 | CI on 3130f65c: 1 failure (Input Tester log test waited 15 s; passes locally); failed job re-run | ci | ~10 min (table) | about 18 min | 13:07–13:25 |
| 2026-10-11 | PANCUR: closed hand while panning (cursor-only overlay; the handler's cursorShape lost to the editor area); real-window test | fix | 3–8 min (table) | 4 min | 13:21–13:25 |
| 2026-10-11 | Full run (pan cursor, seed 599005): 3 failures + unit-4 stopped by the hang guard, all pass alone (load); journeys pass with the same seed | test | 5–6 min (table) | 6 min + 3 min checks | 13:26–13:35 |
| 2026-10-11 | TRACE-J20: j20 load failure = real bug G32 (commit_edit leaves the edit folder in "committing" when its removal fails) | review | 5–10 min (table) | 1 min | 13:33–13:34 |
| 2026-10-11 | Repeat full run (seed 997138) green; commit pan cursor + canvas-menu spec; push | test | 5–6 min (table) | 6 min + 1 min | 13:33–13:40 |
| 2026-10-11 | ROW: Undo/Redo + Foreground/Background row removed; Show me switch link and Help updated | fix | 3–8 min (table) | 1 min | 13:42–13:43 |
| 2026-10-11 | SAVEFIX: G32 — Save drops state.json before removing the edit folder (3 tests fail before, pass after) | fix | 3–8 min (table) | 1 min | 13:42–13:43 |
| 2026-10-11 | CANVAS: Edit Background / Exit Background Editing on the empty-space menu (6 tests fail before, pass after) | fix | 3–8 min (table) | 2 min | 13:42–13:44 |
| 2026-10-11 | ROW-T: tests moved off the removed row (Edit menu/keys, Show me banner+row only, absence checks; 21 pass) | agent tests | 3–8 min (table) | 2 min | 13:42–13:44 |
| 2026-10-11 | Canvas-menu batch full run (seed 356469): 2 goldens (new menu row) re-recorded; lint fix; commit 2062380e; push | test | 5–6 min (table) | 6 min + 2 min | 13:45–13:52 |
| 2026-10-11 | Canvas-menu batch end to end: user go 13:41 → commit 13:52 | fix batch | 3–8 min per agent + full run (table) | 11 min | 13:41–13:52 |
| 2026-10-11 | SP-DOC: Help for the side panels (new topic, tool-row topics fixed; 56/57 pass, 1 waits on WIN) | docs | 3–8 min (table) | 3 min | 14:00–14:03 |
| 2026-10-11 | SIDE: SidePanel.qml (strip, pin, fold, resize, overlay vs beside; 11 tests fail without it) | feature | rough guess 15–30 min | 4 min | 14:00–14:04 |
| 2026-10-11 | DOCK: left/right rows removed from ToolDock/ToolRow/ToolPane; sideState/setSideState + reset (4 tests fail before, pass after) | refactor | 5–10 min (table) | 4 min | 14:00–14:04 |
| 2026-10-11 | WIN: side panels in the window (Chips left, Layers right; Edit-only, Background fold, narrow-window fold, View › Chips, Show me row) | feature | rough guess 20–35 min | 10 min | 14:00–14:10 |
| 2026-10-11 | Lead: Layers panel hides its own title and × inside the side panel (showTitle); 40 tests pass | fix | 3–8 min (table) | 2 min | 14:11–14:13 |
| 2026-10-11 | SP-DOC follow-up: View › Chips in the Help (57 Help tests pass) | docs | 3–8 min (table) | 1 min | 14:10–14:11 |
| 2026-10-11 | CI on 2062380e: 1 failure, the same Input Tester log test (second time) → TRACE-TESTER | ci | ~10 min (table) | about 19 min | 13:52–14:11 |
| 2026-10-11 | SP-T: side-panel e2e (13) + tool-row and Layers smokes updated (80 pass) | agent tests | rough guess 15–30 min | 11 min | 14:00–14:11 |
| 2026-10-11 | TRACE-TESTER: Input Tester stopped logging after a refused 1 MB rotation (real bug, fixed; test fails before) | fix | 3–8 min (table) | 1 min | 14:11–14:12 |
| 2026-10-11 | Lead: restoreSides before the first Edit (timing gap); map lines | fix | 3–8 min (table) | 3 min | 14:12–14:15 |
| 2026-10-11 | Side panels full run (seed 128423): 3 real failures fixed (tooltip delay, panelWidth binding, a test asking Layers to float), 2 load flakes; commit 909bbba6; push | test | 5–6 min (table) | 6 min + 3 min fixes | 14:13–14:22 |
| 2026-10-11 | Side panels end to end: user go 13:56 → commit 14:22 | feature batch | rough guess 25–40 min (no timing data) | 26 min | 13:56–14:22 |
| 2026-10-11 | LOOK-DOC: Help for the folded bar, arrow, slide and the Chips filter row (57 Help tests) | docs | 3–8 min (table) | 1 min | 14:29–14:30 |
| 2026-10-11 | CHIPSROW: Chips filter on its own row (S132; width tests fail before, pass after) | fix | 3–8 min (table) | 4 min | 14:29–14:33 |
| 2026-10-11 | Lead: Chips minimum 180→210 so Chip only is never cut; test fails at 180, passes at 210 | fix | 3–8 min (table) | 3 min | 14:36–14:39 |
| 2026-10-11 | CI on 909bbba6 (side panels + Input Tester log fix): green | ci | ~10 min (table) | about 14 min | 14:22–14:36 |
| 2026-10-11 | LOOK: folded bar like the old side row (tab at the top: name, pin; arrow; spine shadow; hover; 120 ms slide); 11 of 15 tests fail on the old panel | feature | rough guess 10–20 min | 10 min | 14:29–14:39 |
| 2026-10-11 | SC-LIST: ShortcutList.qml (read-only key list grouped by menu, Mouse rows, search; nothing run) | feature | 3–8 min (table) | about 2 min (agent's clock) | 14:50–14:51 |
| 2026-10-11 | SC-KEYS: Command Palette removed; Shortcuts list in its tool pane; 22 keys wired with menu hints; Zoom In/Out, Select All (nothing run) | feature | 3–8 min (table) | 4 min | 14:50–14:54 |
| 2026-10-11 | WINS: ButtonMapOptionsWindow.qml + ShortcutsWindow.qml (nothing run) | feature | rough guess 15–30 min | about 2 min (agent's clock) | 15:01 |
| 2026-10-11 | PSTORE: side-panel state, props split, print-area-shown in ButtonMapOptions (nothing run) | feature | rough guess 15–30 min | 2 min | 15:00–15:02 |
| 2026-10-11 | CMD: rig_commands.js (Insert/Arrange/Format list, enabled, run; nothing run) | feature | rough guess 15–30 min | 4 min | 15:00–15:04 |
| 2026-10-11 | DOC: Button Map Help rewritten for the menu bar, windows, no tool rows; glossary rows (nothing run) | docs | 3–8 min (table) | 4 min | 15:01–15:05 |
| 2026-10-11 | CMD follow-up: 20 more commands (Align, Distribute, Crop, Edit Points, Snap Points, table deletes, callout ends) — 100 in all | feature | 3–8 min (table) | 1 min | 15:04–15:05 |
| 2026-10-11 | MENU: menu bar per S135 with Insert/Arrange/Format from rig_commands, Cut, tool rows removed, Properties under Layers, Options/Shortcuts windows, panel store (nothing run) | feature | rough guess up to 40 min | 5 min (agent's clock; checked) | 15:01–15:06 |
| 2026-10-11 | Lead: Leader menu (rig_commands list + window menu + separators), spec S134/S135, Help | fix | 3–8 min (table) | 6 min | 15:10–15:16 |
| 2026-10-11 | DRAWER: folded side panel as a drawer left ajar (7 dp edge, hover peek with name + pin, slide; nothing run) | feature | rough guess 10–20 min | 4 min | 15:04–15:08 |
| 2026-10-11 | Lead: menu order pass (Insert/Arrange/Format groups and separators, tables to Format, Text › and Picture…), sub separators, fitSides width, spec + Help | fix | no timing data yet | 8 min | 15:16–15:24 |
| 2026-10-11 | Lead: menu follow-ups (Properties shown kept, Reset View label, S93/S99/S135 wording, decision row) | fix | 3–8 min (table) | 4 min | 15:26–15:30 |
| 2026-10-11 | Lead: Background menu moved into Edit › Background › (window, Help, spec S39/S113/S135, glossary) | fix | 3–8 min (table) | 4 min | 15:31–15:35 |
| 2026-10-11 | Lead: View menu right after Edit (window, Help list, spec S135) | fix | 3–8 min (table) | 3 min | 15:36–15:39 |
| 2026-10-11 | Lead: Keyboard Shortcuts window pin; unpinned closes on a click elsewhere; pin kept; spec S100 | fix | 3–8 min (table) | 4 min | 15:40–15:44 |
| 2026-10-11 | SHOWME: one Show me per group (8 menus, Chips, Layers, Properties) + tests (6 of 10 fail before, 10 pass) | feature | rough guess 15–30 min | 6 min | 15:20–15:26 |
| 2026-10-11 | SPEC-MAP: page 07 up to date for the menu-bar batch (gaps G33–G38 found) | docs | 3–8 min (table) | 7 min | 15:20–15:27 |
| 2026-10-11 | Lead: SPEC-MAP findings — print-area lock leftovers removed, Mouse "Wheel", Reset Panels keeps print area + Shortcuts pin, Crop/ID Column ticks, S134/S99 wording | fix | 3–8 min (table) | 8 min | 15:28–15:36 |
| 2026-10-11 | SHOWME follow-up: 4 help test failures fixed (65/65 help tests) | fix | 3–8 min (table) | 3 min | 15:26–15:29 |
| 2026-10-11 | T-PANELS: drawer tests (16; 11 fail on HEAD), window/e2e tests on the panel store (28), tool-row tests retired | agent tests | rough guess 15–30 min | 11 min | 15:20–15:31 |
| 2026-10-11 | T-MENUS: menu bar, command menus, keys, Options and Keyboard Shortcuts window tests (43; found 4 program bugs) | agent tests | rough guess 15–30 min | 15 min | 15:21–15:36 |
| 2026-10-11 | Lead: T-MENUS's 4 bugs (print area while editing, keys run nothing from the child windows, unpinned Shortcuts closes, Shortcuts lists greyed menus); key guard probed off-screen; tool-row files deleted; map G34–G37 closed | fix | 3–8 min (table) | 9 min | 15:36–15:45 |
| 2026-10-11 | Full run + lint (menu-bar batch): 4 Button Map tests failed (3 read the old source layout, 1 clicked during the drawer's 120 ms slide); fixed, 34 pass targeted | test | 5–6 min (table) | 6 min + 4 min fixes | 15:46–15:56 |
| 2026-10-11 | Button Map audit: 6 read-only agents (menus, panels, edit, print/planes, spec/Help, canvas); 11 verified bugs, 0 crashes | review | 5–10 min (table) | 6 min (AUD-MENUS longest) | 15:52–15:58 |
| 2026-10-11 | FIX-PTR: Shift/Ctrl+right-click acts on the clicked item (G42) | fix | 3–8 min (table) | 3 min | 15:59–16:01 |
| 2026-10-11 | FIX-DOC: Help, glossary, map G39–G48, agent_log crash | docs | 3–8 min (table) | 2 min | 15:59–16:01 |
| 2026-10-11 | FIX-CMD: whyDisabled, Esc stops drawing, stale table rows grey (G44 G45 G47) | fix | 3–8 min (table) | 5 min | 15:59–16:04 |
| 2026-10-11 | FIX-SEL: paste plane, Backspace path point, stale table target (G41 G43 G44) | fix | 3–8 min (table) | 8 min | 15:59–16:07 |
| 2026-10-11 | FIX-WIN: recovery copy, open drag, kept pin, greyed-row tooltip, Mouse before Keys (G39 G40 G46 G47) | fix | 3–8 min (table) | 12 min (off-screen hover for the tooltip test) | 15:59–16:11 |
| 2026-10-11 | Lead: golden re-record (api_sweep), 3 tests updated, lint fix, map G39–G48 closed | fix | 3–8 min (table) | 6 min | 16:07–16:13 |
| 2026-10-11 | Full run + lint (audit fixes): 2 static-check failures (hand-set tooltip delay; Cancel's cleanup moved to endEditUnsaved), fixed, 27 pass targeted; lint 0 new | test | 5–6 min (table) | 6 min + 3 min fixes | 16:14–16:23 |
| 2026-10-11 | Right-click batch: OPTS (favourites store, count option) | feature | 3–8 min (table) | 2 min | 16:33–16:35 |
| 2026-10-11 | Right-click batch: CMD (edit ids, info, applies, Repeat) | feature | 3–8 min (table) | 3 min | 16:33–16:36 |
| 2026-10-11 | Right-click batch: SEL (Cut one step, Paste Here, Select All, editor wiring) | feature | 3–8 min (table) | 3 min | 16:33–16:36 |
| 2026-10-11 | Right-click batch: DOC (spec wording, map, Help, glossary) | docs | 3–8 min (table) | 4 min | 16:33–16:37 |
| 2026-10-11 | Right-click batch: CTX (shared menu Favourites block, ☆/★, ×) | feature | 3–8 min (table) | 6 min | 16:33–16:39 |
| 2026-10-11 | Right-click batch: TEST (end to end 14 + carry-through 5) | agent tests | ~10 min | 7 min | 16:33–16:40 |
| 2026-10-11 | Right-click batch: MENU (command tags, new rows, favourites list) | feature | 3–8 min (table) | 8 min | 16:33–16:41 |
| 2026-10-11 | Right-click batch: WIN (menu-bar ☆, Edit rows/keys through commands, Show in Layers, Properties…) | feature | 3–8 min (table) | 9 min | 16:33–16:42 |
| 2026-10-11 | Lead: contract, routing 6 agent requests, RigPointerArea point, option.py group, golden re-record (18 files), map G49/G50 + counts | lead | ~5 min | 16 min (incl. 3 min golden) | 16:31–16:47 |
| 2026-10-11 | Full run + lint (right-click batch): all program tests green; test_times.json too old for today's new files (refreshed from CI run 38176638314); 24 lint items in new test files fixed; 46 pass targeted | test | 5–6 min (table) | 6 min + 4 min fixes | 16:47–16:57 |
| 2026-10-11 | Fix list collection (13 items, record only; 2 scouts: Device Pack vs .gmap, icons rendered) | lead | — | ~35 min (user's pace) | 17:05–17:40 |
| 2026-10-11 | B1 XBOX: Xbox face picture as program art | fix | 3–8 min (table) | 2 min | 17:43–17:45 |
| 2026-10-11 | B1 DOC: spec first (07 S138 S139, 03 S136, 06 S98; S98 S100 S137 S143 S58), Help, glossary | docs | 3–8 min (table) | 5 min | 17:43–17:48 |
| 2026-10-11 | B1 MENU: Hide/Lock favourites | fix | 3–8 min (table) | 6 min | 17:42–17:48 |
| 2026-10-11 | B1 DRAG: 4 px dead zone | fix | 3–8 min (table) | 9 min | 17:42–17:51 |
| 2026-10-11 | B1 BANNER: view-only banner + link | fix | 3–8 min (table) | 11 min | 17:42–17:53 |
| 2026-10-11 | B1 OPTWIN: Options/Shortcuts ×, pin, close on click, divider | fix | 3–8 min (table) | 10 min | 17:43–17:53 |
| 2026-10-11 | B1 HOME: page bar left + Home Undo/Redo (found a Windows file-in-use bug) | feature | 3–8 min (table) | 15 min | 17:43–17:58 |
| 2026-10-11 | Lead B1: decision, briefs, 3 icons (an Edit-tool slip wrote raw glyphs, fixed), ContextMenu ☆ on toggles, Print & Export ×, lint | lead | ~5 min | 8 min | 17:40–17:48, 17:53–17:59 |
| 2026-10-11 | B2 CARD: Tools + Home routes, old export window removed | fix | ~10-15 min (rough guess) | 3 min | 18:02–18:05 |
| 2026-10-11 | B2 ZIP: .gmap made by / note / modes / output pictures; + 2 follow-up fixes (root actions, twin by id) | feature | ~10-15 min (rough guess) | 4 + 1 + 1 min | 18:02–18:06, 18:09, 18:14–18:15 |
| 2026-10-11 | B2 WIN: Export / Import Device window, target choice, openFor | feature | ~10-15 min (rough guess) | 4 min | 18:02–18:06 |
| 2026-10-11 | B2 DOC2: spec 08/03/10/01, Help, glossary, to-do 40 | docs | ~10-15 min (rough guess) | 7 min | 18:02–18:09 |
| 2026-10-11 | B2 LIB: Device Library .gmap only, 13 test files moved | feature | ~10-15 min (rough guess) | 14 min | 18:02–18:16 |
| 2026-10-11 | B2 TEST2: end to end 11 (found 3 program bugs) | agent tests | ~15 min | 15 min | 18:02–18:17 |
| 2026-10-11 | B2 TFIX: 5 old .zip test files moved to .gmap | agent tests | ~10 min | 3 min | 18:15–18:18 |
| 2026-10-11 | B2 PACK: .gmap-only export/import, two targets, Undo for both; 3 bug fixes; 8 test files moved | feature | ~15 min | 21 min | 18:02–18:23 |
| 2026-10-11 | B3 renames (Configuration page -> Device Bindings, Auto Mapper -> Auto Mapping Tool): R-QML1 1 min, R-QML2 3, R-PY1 2, R-PY2 4, R-DOC 4, R-TEST2 8, R-TEST1 10 | refactor | rough guess 10-15 min | 10 min wall | 18:26–18:36 |
| 2026-10-11 | B4 rename Button Map -> Device Mapping Editor (8 agents: E-RIG 1 min, E-SHELL 2, E-OT3 2, E-WIN 4, E-PY 5, E-TEST1 7, E-TEST2 9, E-DOC 9) + OT-4 Library part id move (3 min) | refactor | rough guess 15-20 min | 10 min wall (+3 OT-4) | 18:38–18:48 |
| 2026-10-11 | ONE full run + lint over fix-list batches 1-4 (seed 5299): 3 failures (2 tests still .zip, the store-only guard on OT-4), fixed, 7 pass targeted; lint 0 new; lint wrap 2 agents 1-4 min | test | 5–6 min (table) | 6 min + 2 min fixes | 18:54–19:02 |
| 2026-10-11 | Live test session with the user (lead watching logs, 13-item list, research on wording and history UIs) | lead | — | ~55 min (user's pace) | 19:05–19:58 |
| 2026-10-11 | Test-session list: OT4 1 min, PACKWIN 1, LOOKUP 1, PACKPY 3, HMODEL 5, DOC 5, LIB 6, HUI 9, WIN 9 (9 agents) | fix/feature | 5-10 min (table); History rough guess 15 | 9 min wall | 19:58–20:07 |
| 2026-10-11 | HTFIX: older History tests to the new design (90 pass) | agent tests | ~10 min | 6 min | 20:07–20:13 |
| 2026-10-11 | ONE full run + lint (test-session list, seed 956683): 2 tests pinned old behaviour (folded rows, Help wording) + 5 lint items; fixed, targeted green | test | 5–6 min (table) | 7 min + 4 min fixes | 20:13–20:24 |
| 2026-10-11 | Release 1.0.33 prep: NOTES (release-notes/1.0.33.md) + MAPCHECK (full map check: counts, 43 line counts, stale tags) | docs | ~8-10 min | NOTES ~8, MAPCHECK 6 | 20:24–20:31 |
| 2026-10-11 | Picture handle drift study: other picture tools (PICTOOLS, read-only probes) | research | 5-10 min | 5 min | 20:38-20:43 |
| 2026-10-11 | Web research: editor handle and modifier-key conventions (3 parallel agents RS-RESIZE, RS-XFORM, RS-SHAPE) | research | ~8 min | 2 min each | 20:47-20:49 |
| 2026-10-11 | Photoshop research + code scout (RS-PS, SCOUT, parallel) | research | 5-10 min | 1 min each | 20:53-20:54 |
| 2026-10-11 | Lead: contract, briefs, split for PS-MATCH (21 items) | lead | — | 10 min | 20:56-21:06 |
| 2026-10-11 | PS-MATCH code batch, 9 parallel agents (RESIZE, DRAWITEM, POINTER, GROUP, XFORM, PROPS, DOCS, TESTNEW, SWEEP), no test runs | feature | 3-8 min each, limit 20 | 2-9 min each (all done 21:10) | 21:01-21:10 |
| 2026-10-11 | Targeted tests PS-MATCH (9 files), two runs | test | ~4 min | 1-2 min each | 21:10-21:14 |
| 2026-10-11 | HANG: new test 'freeze' traced (50 s per-program limit), smoke split | fix | 3-8 min | 9 min | 21:14-21:23 |
| 2026-10-11 | CHIPDROP read-only trace | research | 5-10 min | 1 min | 21:18-21:19 |
| 2026-10-11 | CHIPFIX: dropped chip centred (S156), failing test first | fix | 3-8 min | 4 min | 21:21-21:25 |
| 2026-10-11 | Full run 1 (PS-MATCH) | test | 5-6 min | 7 min | 21:25-21:32 (27 failed) |
| 2026-10-11 | CARDPIC read-only trace | research | 5-10 min | 1 min | 21:30-21:31 |
| 2026-10-11 | Lead: fix window hook, wording, colours; reruns | fix | — | 12 min | 21:32-21:44 |
| 2026-10-11 | GOLDEN (10 re-recorded) and PRINT (smoke box) in parallel | fix | 3-8 min each | 5 min / 1 min | 21:44-21:49 |
| 2026-10-11 | BGPIC-PLAN contract + split + spec draft | research | 5-10 min | 6 min | 21:43-21:49 |
| 2026-10-11 | Full run 2 (PS-MATCH final) | test | 5-6 min | 9 min (user's app open; part 6 509 s) | 21:49-21:58 (2 failed, pass alone) |
| 2026-10-11 | BG-COMPOSITE card picture: plan + 8 agents (both waves together) | feature | 3-8 min each | 2-14 min each | 21:43-22:16 |
| 2026-10-11 | Fix agents after full runs (FIXMAKER, FIXRENDER, FIXTESTS, HISTFLAKE x2, RCTRACE x3, CRASH) | fix | 3-8 min each | 2-15 min each | 22:20-23:34 |
| 2026-10-11 | Read-only traces (ZOOMTEXT, RCLICK, RCLICK2, DEVIMG-PLAN) | research | 5-10 min | 1-15 min | 22:01-22:45 |
| 2026-10-11 | Click zone + grid + docs + Mouse trace + input-only (CLICKZONE, GRIDBOX, DOCS2, MOUSETRACE, INPUTONLY) | feature | 3-8 min each | 2-11 min each | 23:01-23:15 |
| 2026-10-11 | Full runs for the batch (5 runs; 4 with failures) | test | 5-6 min | 7 min each | 22:16-23:42 |
| 2026-10-12 | CI crash triage (CICRASH): reproduced 4/4 with CI's order, native cause not found | research | 3-8 min fix + ~7 min run | 42 min (not fixed) | 00:04-00:46 |
| 2026-10-12 | Old-commit reproduction (3515b8cd worktree), 2 runs | test | ~10 min | 10 min | passes 2/2: the crash comes with b4f3ff13 |
| 2026-10-12 | CI crash split + native stack (CICRASH): split runs x2 crashed, debugger caught a timer event to a deleted object | research | 30 min limit | 30 min (not fixed) | 04:37-05:07 |
| 2026-10-12 | Parallel split (SPLIT-P/Z/T, 3 worktrees side by side, 2 runs each) + 2 read-only audits | research | ~10 min | 10 min (all three still crashed) | 05:19-05:30 |
| 2026-10-12 | CICRASH: Qt warning -> GC on History thread -> HardwareProfile cycle; fix + proof 2/2 | fix | 30 min limit | 28 min | 05:07-05:35 |
| 2026-10-12 | OLDCHECK: 3515b8cd 2 runs side by side | test | ~10 min | 6 min (passed 2/2) | 05:32-05:38 |
| 2026-10-12 | PROOF3: fix proof, 3 worktrees side by side | test | ~5 min | 6 min (passed 3/3) | 05:39-05:45 |
| 2026-10-12 | GCGUARD: main-thread GC + test check | fix | 3-8 min | 10 min | 05:39-05:49 |
| 2026-10-12 | Full run with fix + guard | test | 5-6 min | 7 min (3 stall tests failed) | 05:49-05:56 |
| 2026-10-12 | STALLREAD (read-only) + stall_watch fix | fix | 3-8 min | 3 min | 05:58-06:01 |
| 2026-10-12 | Unit rerun (5 groups) + stall proof x3 | test | ~7 min | 9 min + 1 min | 05:57-06:07 |
| 2026-10-12 | Full code map + dead-code audit, 7 parallel agents (EXERCISE instrumented full run 7 min; PY-REFS, QML-REFS, BRIDGE, ASSETS, LEFTOVERS, MAPCHK read-only) | research | 5-10 min each, limit 20 | 5-35 min each (QML-REFS 35) | 06:10-06:45 |
| 2026-10-12 | SPECCHK (read-only, 3 possible missing behaviours) | research | 5-10 min | 1 min | 06:58-06:59 |
| 2026-10-12 | SMALLFIX: liveStamp bug + vjoy/theme guards | fix | 3-8 min | 3 min | 06:58-07:01 |
| 2026-10-12 | A-STORE Device Image store | feature | 3-8 min | 3 min | 06:58-07:01 |
| 2026-10-12 | A-HOME card image slots + undo | feature | 3-8 min | 6 min | 06:58-07:04 |
| 2026-10-12 | XBOX: viewer into the Xbox Output View | feature | 3-8 min | 7 min | 06:58-07:05 |
| 2026-10-12 | LIB: Library thumbnails + rows | feature | 3-8 min | 8 min | 06:58-07:06 |
| 2026-10-12 | DOCS wave 1: spec, glossary, Help | docs | 3-8 min | 8 min | 06:58-07:06 |
| 2026-10-12 | A-PACK: Device image row, Library photo lookup | feature | 3-8 min | 8 min | 06:58-07:06 |
| 2026-10-12 | A-SETUP: Module Setup image, editor save, precedence | feature | 3-8 min | 9 min | 06:58-07:07 |
| 2026-10-12 | HOMEUI: Home image menu, drag look, cards 1080x780 | feature | 3-8 min | 10 min | 06:58-07:08 |
| 2026-10-12 | T-SWEEP: 16 old-rule tests updated | fix | 3-8 min | 9 min | 07:07-07:16 |
| 2026-10-12 | DEVIMG-TESTS: Device Image e2e (12) + carry (10); found the Library thumbnail path bug | test | 3-8 min | 9 min | 07:07-07:16 |
| 2026-10-12 | Wave 1 full run + lint (all passed, 1 line auto-fixed) | full run | ~7 min | 7 min | 07:17-07:24 |
| 2026-10-12 | W2-UI / W2-CORE / W2-QML / W2-ASSETS phase 1 (verify only, 4 in parallel) | audit | no data | 3-4 min each | 07:20-07:24 |
| 2026-10-12 | W2-MAP: program map audit fixes (stale names, line refs, owners, retire 01 S37/09 S68) | docs | rough 15 min | 13 min | 07:20-07:33 |
| 2026-10-12 | W2-CORE: dead core code, close-to-tray, osc_bulk plain functions, macro 0.05, OT-2 markers, bindings-only .gmap test | removal | rough 20 min | 6 min | 07:26-07:32 |
| 2026-10-12 | W2-ASSETS: 145 unused files removed, icon_large to fixtures, WiX path gone | removal | rough 20 min | 8 min | 07:26-07:34 |
| 2026-10-12 | W2-UI: dead UI Python, test-only Slots, dead Options row, put_gmap_wires, osc_bulk wiring | removal | rough 15-20 min | 8 min | 07:26-07:34 |
| 2026-10-12 | W2-QML: 6 dead files, 31 functions, ~30 properties, inline mode, TODO(SEL) fallbacks | removal | rough 20 min | 9 min | 07:26-07:35 |
| 2026-10-12 | DUP-GUID: device_zip.guid_text -> braced_guid (rename, 6 call sites) | merge | rough 10 min | 1 min | 07:37-07:38 |
| 2026-10-12 | DUP-PIC: imageAspect/pictureSize read through store.picture_size, 2 tests | merge | rough 10 min | 1 min | 07:37-07:38 |
| 2026-10-12 | OSC-TEST: test_osc_qml stand-in matched to real Slots + drift check | test | rough 10 min | 2 min | 07:37-07:39 |
| 2026-10-12 | DUP-PATH: 8 same-file/inside checks -> util.path_key/same_path/is_inside, 14 tests | merge | rough 10 min | 3 min | 07:37-07:40 |
| 2026-10-12 | W2-MAP follow-ups: ~70 removal + merge map lines | docs | no data | 5 min | 07:37-07:42 |
| 2026-10-12 | Wave 2 full run (1 fail: test pinned removed scope) + lint (9 new test-line errors fixed) | full run | ~7 min | 7 + 3 min | 07:41-07:52 |
| 2026-10-12 | XO-TREE: ControlTree readOnly/showGroups/ownScroll/listHeight, ControlFindBar showUndo/showCantSend, 1 test file | feature | 3-8 min | 3 min | 08:04-08:07 |
| 2026-10-12 | XO-DOCS: D-XBOX-LIST spec (03 S140 new, S117, S139; 05 S121, S125; 08 S75), glossary, Help, map | docs | 3-8 min | 3 min | 08:04-08:07 |
| 2026-10-12 | XO-MODEL: XboxOutputListModel (rows, filters, live), incoming_list shared, 10 tests | feature | 3-8 min | 4 min | 08:04-08:08 |
| 2026-10-12 | OPACITY-FIX: Binding-on-value -> plain value, drag test (failed old, passes new) | fix | 3-8 min | 2 min | 08:06-08:08 |
| 2026-10-12 | XO-PAGE: XboxDevice.qml on ControlFindBar + ControlTree + PageAppearance, 3 test files | feature | 3-8 min | 4 min | 08:04-08:08 |
| 2026-10-12 | XO-E2E: Xbox list end-to-end (6 checks, 8 tests, real program off-screen) | test | 3-8 min | 4 min | 08:04-08:08 |
| 2026-10-12 | XO-CLEAN: XboxDeviceModel removed, 3 tests moved to the new model | removal | 3-8 min | 1 min | 08:08-08:09 |
| 2026-10-12 | TIP-TRACE: chip tooltip offset at zoom measured (cause: screen offsets scaled by zoom) | research | 5-10 min | 2 min | 08:08-08:10 |
| 2026-10-12 | TIP-FIX: tooltip offsets / zoom, 4-test smoke (failed old at 4x/8x, passes new) | fix | 3-8 min | 1 min | 08:10-08:11 |
| 2026-10-12 | CI on c52f7205 (waves 1+2) | ci | ~21 min | 23 min | 07:52-08:15 |
| 2026-10-12 | Full run Xbox list batch + lint: 1 load flake (double-tap, passes 3/3 alone), 15 new lint/type errors | full run | ~7 min | 7 min | 08:09-08:16 |
| 2026-10-12 | LINT-FIX: 15 new lint/type items in the Xbox list files | fix | 3-8 min | 2 min | 08:16-08:18 |
| 2026-10-12 | XS-PADS: pad modules, count, send gate, cant-send text, bindings list, 6 tests | feature | 3-8 min | 4 min | 08:31-08:35 |
| 2026-10-12 | XS-MAP: Map to Xbox pad list = pads on + own, refresh on xboxPadsChanged, 3 tests | feature | 3-8 min | 5 min | 08:31-08:36 |
| 2026-10-12 | XS-PADS follow-up: wiring pad label, Library/Pack check | fix | ~5 min | 1 min | 08:35-08:36 |
| 2026-10-12 | XS-SETUP: Xbox Setup window + model, card menu, palette, Output View link, 6 tests | feature | 3-8 min | 6 min | 08:31-08:37 |
| 2026-10-12 | XS-DOCS: D-XBOX-PADS spec (03 S39 S88 S115 S139 S140 S141-145, 05 S137 S141, 06 S58 S64 S98 S99), glossary, Help, map | docs | 3-8 min | 5 min | 08:32-08:37 |
| 2026-10-12 | CI on 03e02cd7 (Xbox list) | ci | ~23 min | 18 min | 08:19-08:37 |
| 2026-10-12 | XS-VIEW: per-pad sections, XboxPadCard, pad chips/live models, old viewer removed, 15-test smoke | feature | 3-8 min | 11 min | 08:31-08:42 |
| 2026-10-12 | XS-E2E: Xbox pads end-to-end (13 tests, two runs, real Setup window) | test | 3-8 min | 10 min | 08:32-08:42 |
| 2026-10-12 | Lead: rerun 5 Main.qml-dependent files (90 passed) | test | ~2 min | 1 min | 08:43-08:43 |
| 2026-10-12 | Full run Xbox pads batch + lint: 1 load failure (module setup photo, passes 2/2 alone, to-do 122), no new lint | full run | ~7 min | 7 min | 08:44-08:51 |
| 2026-10-12 | COMPACT-THUMB: compact card 40x40 thumb + big picture not decoded, 1 test | feature | 3-8 min | 2 min | 08:53-08:55 |
| 2026-10-12 | DOCS-B: D-07-RESET-PICTURE (07 S161), D-03-COMPACT-THUMB (03 S73), D-XBOX-PADS-LOOK (03 S139 S140), glossary, Help | docs | 3-8 min | 4 min | 08:53-08:57 |
| 2026-10-12 | PAD-HEADER: pad header Group look, framed sections, spacing, tick renamed + remembered, 68 tests | feature | 3-8 min | 6 min | 08:53-08:59 |
| 2026-10-12 | DOCS-B follow-up: D-03-HOME-BAND (03 S136 S146-S148, 01 S58a), glossary, Help | docs | ~3 min | 1 min | 08:58-08:59 |
| 2026-10-12 | PAD-HEADER follow-up: ControlFindBar filter checked key, children walk removed, 95 tests | fix | ~5 min | 1 min | 08:58-08:59 |
| 2026-10-12 | BINDSWEEP: 22 assigned ({})/([]) properties fixed in 13 files, guard test (failed old, passes new) | fix | 3-8 min | 10 min | 08:53-09:03 |
| 2026-10-12 | HOME-BAND: Undo bar removed, empty-menu Undo, bar spacing, rubber band, Hide/Reset Size of Selected, 7+12 tests | feature | 6-16 min | 8 min | 08:58-09:06 |
| 2026-10-12 | PICRESET: Reset Picture (menu, Arrange, Properties), freshPictureSize, 6 binding props, goldens, 9 tests | feature | 3-8 min | 15 min | 08:53-09:08 |
| 2026-10-12 | HOME-BAND follow-up: precise Undo of Hide Selected, 4 dead props removed | fix | 3-8 min | 3 min | 09:08-09:11 |
| 2026-10-12 | CI on 273c2bd9 (Xbox pads) | ci | ~20 min | see run | 08:52-09:16 |
| 2026-10-12 | Full run batch B + lint: 2 OSC timing flakes (pass 2/2 alone, to-do 125), no new lint | full run | ~7 min | 8 min | 09:11-09:19 |
| 2026-10-12 | CI repro: History alone 3/3 pass; CI seed 3-part rerun stopped by the 10-min part cap (History tests passed in it) | research | 5-8 min | 10 min | 09:20-09:30 |
| 2026-10-12 | C-VJTABS: 113 checked (not a gap), found 127 | research | 3-8 min | 1 min | 09:30-09:31 |
| 2026-10-12 | C-DOCS part 1: CLAUDE.md 3 rules, page 09 OSC edit path, 127 gap | docs | 3-8 min | 1 min | 09:31-09:32 |
| 2026-10-12 | C-OSCDEAD: dead OSC edit path removed, 2 test files moved to applySettings, 66 tests | removal | 3-8 min | 7 min | 09:30-09:37 |
| 2026-10-12 | C-PHOTORACE: traced (not a race), test waits for the maker, 10/10 incl. 8 under load | research+test | 5-10 + 3-8 min | 7 min | 09:30-09:37 |
| 2026-10-12 | C-DTAP: virtual timers for Tempo/Double Tap/Smart Toggle tests, OSC release tests wait on result; stall proof | fix | 3-8 min | 13 min | 09:30-09:43 |
| 2026-10-12 | Lead LOAD TEST: 4 copies of the 3 timer-test files: 4x (73+4) passed | test | ~2-3 min | 1 min | 09:44-09:45 |
| 2026-10-12 | C-TABROW: device tab row, DeviceTabBar/JGTabButton, vjoy_status.py removed; startup test handle bug fixed | removal | 3-8 min | 11 min | 09:39-09:50 |
| 2026-10-12 | C-ALIAS: DeviceNames.setAlias removed, 3 tests moved | removal | 3-8 min | 1 min | 09:51-09:52 |
| 2026-10-12 | C-DOCS: CLAUDE.md 3 rules, map lines for all batch C agents | docs | 3-8 min | 21 min (waiting on agents) | 09:31-09:52 |
| 2026-10-12 | Quick tests batch C (--changed: 3,755 tests, 6 parts) + lint: all passed, no new errors | test | 2-3 min | 6 min | 09:53-09:59 |
| 2026-10-12 | OSC-NAME: Main.qml oscFullName line + 4-test smoke | feature | 3-8 min | 2 min | 10:04-10:06 |
| 2026-10-12 | OSC-E2E: card line end-to-end (8 tests, real program, loopback) | test | 3-8 min | 3 min | 10:04-10:07 |
| 2026-10-12 | OSC-CARD: OscCardStatus + StatusCard OSC line/tooltip, 9+1 tests | feature | 3-8 min | 3 min | 10:04-10:07 |
| 2026-10-12 | DOCS-D: D-09-OSC-CARD-LINE, 09 S175-S177, 03 S73, glossary, Help topic osc-card-line, map | docs | 3-8 min | 3 min | 10:04-10:07 |
| 2026-10-12 | OSC-CORE: listenInfo + bind reasons + saved-settings closed state, 10 tests | feature | 3-8 min | 6 min | 10:04-10:10 |
| 2026-10-12 | OSC-CARD follow-up: StatusCard declares OscCardStatus (Instantiator), 2 harnesses register it | fix | ~5 min | 2 min | 10:08-10:10 |
| 2026-10-12 | DOCS-V: D-03-VJOY-VIEWER-QUICK, 03 S122, gap 33 reopened, glossary, Help | docs | 3-8 min | 1 min | 10:10-10:11 |
| 2026-10-12 | VJV-FIX: viewer cards without module file, pair_live refresh, empty text, chips fit | fix | 3-8 min | 5 min | 10:10-10:15 |
| 2026-10-12 | Quick tests OSC+viewer batch (--changed: 4,427 tests) + lint: all passed | test | ~6 min | 7 min | 10:16-10:23 |
| 2026-10-12 | E2: count line hidden on Keyboard/OSC/Logical cards, 1 test | fix | 3-8 min | 1 min | 10:24-10:25 |
| 2026-10-12 | E3: Output View 'View only' line removed, Help reworded, 1 test | fix | 3-8 min | 2 min | 10:24-10:26 |
| 2026-10-12 | E1: OSC Setup address list refresh (activation + 5 s), 5 tests | feature | 3-8 min | 2 min | 10:24-10:26 |
| 2026-10-12 | Quick tests batch E (--changed: 2,698 tests) + lint: 1 order flake (to-do 47 setting, passes 2/2 alone), no new lint | test | ~6 min | 5 min | 10:27-10:32 |
| 2026-10-12 | F-DOCS: D-05-ROW-ACTION-SUMMARY, 05 S142 + S125, glossary, Help | docs | 3-8 min | 2 min | 10:33-10:35 |
| 2026-10-12 | F-LEAK: OSC trace tick leak + s44 settings leak fixed in tests | fix | 5-10 min | 3 min | 10:33-10:36 |
| 2026-10-12 | F-SUMMARY: actionSummary role + ControlTree line + Appearance switch on 4 pages, 7 tests | feature | 8-12 min | 5 min | 10:33-10:38 |
| 2026-10-12 | Quick tests batch F (--changed: 3,460 tests) + lint: all passed | test | ~6 min | 6 min | 10:39-10:45 |
| 2026-10-12 | G-HIST: History test keeps full smoke output on failure | test | 3-8 min | 2 min | 10:54-10:56 |
| 2026-10-12 | G-KEY: GL-254 already fixed; guard test added | test | 8-12 min | 2 min | 10:54-10:56 |
| 2026-10-12 | G-RENAME: renamed stick keeps card size + stack, 2 tests | fix | 3-8 min | 3 min | 10:54-10:57 |
| 2026-10-12 | G-RAW: Calibration Raw box read-only, 1 test | fix | 3-8 min | 1 min | 10:55-10:56 |
| 2026-10-12 | G-GUARD: conftest guards the app's configChanged watchdog listener, 1 test | test | 3-8 min | 2 min | 10:54-10:56 |
| 2026-10-12 | G-LOAD: 128 cause found (stall watch injects into main thread inside QML load), repro without load 4/4 | research | 10-15 min | 8 min | 10:50-10:58 |
| 2026-10-12 | G-LIB: Library always lists Keyboard/OSC/Logical Device with empty line, Save greyed; 3 tests + 7 updated | feature | 8-12 min | 5 min | 10:55-11:00 |
| 2026-10-12 | G-SWAP: Swap autosave long path (short autosave file name + extended-length temp file), 2 tests | fix | 5-10 min | 8 min | 10:55-11:03 |
| 2026-10-12 | G-DOCS: batch G spec (10 S6), decisions, glossary, Help, map lines for 7 agents | docs | 3-8 min | 8 min | 10:55-11:03 |
| 2026-10-12 | CI on 46820406 (batch F): passed | ci | ~20 min | 23 min | 10:46-11:09 |
| 2026-10-12 | Input Tester toolbar button (lead: Main.qml, tests, spec, Help) | feature | 3-8 min | ~6 min | 11:11-11:17, 47+23 tests passed |
| 2026-10-12 | vJoy Viewer OSC trace (V-PATH, read-only) | review | 5-10 min | 1 min | 11:14-11:15 |
| 2026-10-12 | vJoy Viewer OSC chip name (V-NAME, read-only) | review | 5-10 min | 1 min | 11:14-11:15 |
| 2026-10-12 | 128 harness fix: start-up stall handling (H-STALL) | fix | 3-8 min | 5 min | 11:12-11:17 |
| 2026-10-12 | Bindings boxes: spec, glossary, Help (B-DOCS) | docs | 3-8 min | 2 min | 12:58-13:00 |
| 2026-10-12 | Bindings boxes: Appearance section + pages (B-APPEAR) | feature | 3-8 min | 5 min | 12:58-13:03 |
| 2026-10-12 | Bindings boxes: row display + roles (B-ROW) | feature | 3-8 min | 8 min | 12:58-13:06 |
| 2026-10-12 | Bindings boxes: end-to-end test (B-E2E) | test | 3-8 min | 9 min (incl. waiting) | 12:58-13:07 |
| 2026-10-12 | Quick tests batch I (--changed, 3,673 tests) + baseline | test | ~7 min | 7 min | 13:07-13:14 |
| 2026-10-12 | Appearance per device: storage (S-STORE) | feature | 3-8 min | 1 min | 13:37-13:38 |
| 2026-10-12 | Appearance per device: spec, glossary, Help (S-DOCS) | docs | 3-8 min | 1 min | 13:37-13:38 |
| 2026-10-12 | Appearance per device: panel + page (S-PANEL) | feature | 3-8 min | 4 min | 13:37-13:41 |
| 2026-10-12 | Appearance per device: end-to-end test (S-E2E) | test | 3-8 min | 5 min (incl. waiting) | 13:37-13:42 |
| 2026-10-12 | Quick tests batch J (--changed, 3,151 tests; 2 source tests updated) | test | ~7 min | 5 min + 1 | 13:42-13:48 |
| 2026-10-12 | Copy from device: spec, glossary, Help (C-DOCS) | docs | 3-8 min | 1 min | 14:31-14:32 |
| 2026-10-12 | Copy from device: panel + page (C-PANEL) | feature | 3-8 min | 5 min | 14:31-14:36 |
| 2026-10-12 | Copy from device: end-to-end test (C-E2E) | test | 3-8 min | 13 min (incl. waiting) | 14:31-14:44 |
| 2026-10-12 | Quick tests batch K + themed-menu fix (lead) | test/fix | ~7 min | 5 + 4 min | 14:45-14:59 |
| 2026-10-12 | Details: phrase renames (L-RENAME) | fix | 3-8 min | 2 min | 14:53-14:55 |
| 2026-10-12 | Details: drawing (L-TREE) | feature | 3-8 min | 5 min | 14:53-14:58 |
| 2026-10-12 | Details: Appearance sections + pages (L-APPEAR) | feature | 3-8 min | 5 min | 14:53-14:58 |
| 2026-10-12 | Details: spec, glossary, Help charts (L-DOCS) | docs | 3-8 min | 5 min | 14:53-14:58 |
| 2026-10-12 | Details: model roles (L-MODEL) | feature | 3-8 min | 6 min | 14:52-14:58 |
| 2026-10-12 | Details: e2e test written (L-E2E) + lead fixes (type order, pad name, key words) | test/fix | 3-8 min | ~10 min | 14:53-15:04 |
| 2026-10-12 | Quick tests batch L (--changed 3,975) + rule tests (35) in parallel | test | ~7 min | 8 min | 15:03-15:11 |
| 2026-10-12 | Type-checker noise: --pythonpath in pyright_baseline + baseline refresh (lead) | fix | 3-8 min | 2 min | 15:12-15:14 |
| 2026-10-12 | Binding output not found: Help, glossary, spec (R-DOCS) | docs | 3-8 min | 1 min | 15:18-15:19 |
| 2026-10-12 | Binding output not found: program text + 12 tests (R-CODE) | fix | 3-8 min | ~2 min | 15:18-15:20 |
| 2026-10-12 | 132 device arrows dead end (ARROWS) | fix | 3-8 min | 2 min | 15:25-15:27 |
| 2026-10-12 | 111 speech-engine shutdown crash; 50 traced (CRASH-A) | fix | 3-8 min | 2 min | 15:26-15:28 |
| 2026-10-12 | 39 PySide6 6.12 study (PYSIDE, read-only) | review | 5-10 min | 4 min | 15:26-15:30 |
| 2026-10-12 | CI leak: leftover vJoy Viewer card (CI-LEAK) | fix | 3-8 min | 4 min | 15:25-15:29 |
| 2026-10-12 | 131 shared smoke failure helper, 197 files swept; 126 re-checked (SMOKE) | refactor | rough 15 min | 8 min | 15:25-15:33 |
| 2026-10-12 | 107 tester-log test flaky on CI (FLAKY) | fix | 3-8 min | 8 min | 15:25-15:33 |
| 2026-10-12 | 34 order leak fixed; 30 not reproduced (ORDER-A) | fix | 3-8 min each | 10 min | 15:26-15:36 |
| 2026-10-12 | 42 teardown hang: native cause found with cdb (CRASH-B) | review/fix | rough 15 min | ~6 min diagnosis | 15:26-15:42 |
| 2026-10-12 | 38 one-part replay in one process (CRASH-B) | test | — | >7 min, cut off | 15:26-15:42 |
| 2026-10-12 | Child-program start-up allowance (STALL2) | fix | 3-8 min | 3 min | 15:39-15:42 |
| 2026-10-12 | Program map for batch M (MAP-M) | docs | 3-8 min | 1 min | 15:46-15:47 |
| 2026-10-12 | 31/47/99 settings order (one cause), 4 conftest additions (ORDER-B) | fix | 3-8 min each | 25 min (incl. an unapproved ~7 min full unit run) | 15:26-15:51 |
| 2026-10-12 | 133 deferred Qt work hunt (Q133, read-only) | review | 5-10 min | 8 min | 15:46-15:54 |
| 2026-10-12 | Full run batch M, random order seed 957752 (7,148 passed) + lint | test | ~7 min | 8 min | 15:50-15:58 |
| 2026-10-12 | 133: test_final_06 leftovers deleted at once (SRC-A) | fix | 3-8 min | 1 min | 16:00-16:01 |
| 2026-10-12 | 47 rest: 9 Oct CI stall traced (STAGE47, read-only result) | review | 3-8 min | 1 min | 16:01-16:02 |
| 2026-10-12 | 16 rest: compiled-QML cache on CI studied, not added (CICACHE) | review | 5-10 min | 4 min | 16:02-16:06 |
| 2026-10-12 | 42 finish: exit hang fails the run (EXITHANG) | fix | 3-8 min | 2 min | 16:01-16:03 |
| 2026-10-12 | 133: test_sendosc_target_name leak fixed; 2 one-time hooks confirmed (SRC-B) | fix | 3-8 min | 3 min | 16:01-16:04 |
| 2026-10-12 | 133: per-test deferred-delete flush + receiver-growth note (FLUSH) | fix | 3-8 min | 4 min | 16:00-16:04 |
| 2026-10-12 | One Input Tester open: raise instead of second start (TESTER1) | fix | 3-8 min | 2 min | 16:05-16:06 |
| 2026-10-12 | 24 qWait sweep part 1: helper + 21 waits in 11 files (QWAIT) | refactor | rough 20 min | 6 min | 16:02-16:08 |
| 2026-10-12 | OSC Monitor remembers open/folded/closed (MONITOR) | fix | 3-8 min | 4 min | 16:11-16:15 |
| 2026-10-12 | 133 verify: leak watcher rerun before/after (VERIFY) | review | 5-10 min + wait | 15 min (incl. waiting) | 16:01-16:16 |
| 2026-10-12 | CI on 571208b9 (passed, 0 EXIT HANG) | ci | ~20 min | 20m40s | 16:00-16:21 |
| 2026-10-12 | Full run batch N, seed 418098 (7,160 passed) + lint | test | ~7 min | 8 min | 16:17-16:25 |
| 2026-10-12 | 133 follow-up: editor tests (L133-A) | fix | 3-8 min | 4 min | 16:32-16:36 |
| 2026-10-12 | 24 wait sweep part 4: 49 waits in 15 files (WAIT-4) | refactor | rough 15 min | 6 min | 16:32-16:38 |
| 2026-10-12 | 133 follow-up: OSC and stage1 tests (L133-B) | fix | 3-8 min | 6 min | 16:32-16:38 |
| 2026-10-12 | 24 wait sweep part 3: 48 waits in 16 files (WAIT-3) | refactor | rough 15 min | 8 min | 16:32-16:40 |
| 2026-10-12 | 24 wait sweep part 1: 88 waits in 21 files (WAIT-1) | refactor | rough 15 min | 10 min | 16:32-16:42 |
| 2026-10-12 | Find in profile: code facts (F9-CODE, read-only) | review | 5-10 min | 1 min | 16:40-16:41 |
| 2026-10-12 | Find in profile: screen and web facts (F9-UX, read-only) | review | 5-10 min | 1 min | 16:40-16:41 |
| 2026-10-12 | 133: leak warning fixed (after fixture drop; one-time objects) (GUARD) | fix | 3-8 min | 3 min | 16:39-16:42 |
| 2026-10-12 | 24 wait sweep part 2: 51 waits in 19 files (WAIT-2) | refactor | rough 15 min | 15 min | 16:32-16:47 |
| 2026-10-12 | CI on 133edd91 (passed; 0 exit hangs, no 30/38 guard hits) | ci | ~20 min | ~22 min | 16:26-16:48 |
| 2026-10-12 | Search: spec, glossary, Help (P-DOCS) | docs | 5-10 min | 3 min | 16:48-16:51 |
| 2026-10-12 | Release notes 1.0.34 (REL-NOTES) | docs | 3-8 min | 1 min | 16:52-16:53 |
| 2026-10-12 | Search: usages core (P-CORE) | feature | 8-15 min | 6 min | 16:47-16:53 |
| 2026-10-12 | Search: list model (P-MODEL) | feature | 8-15 min | 6 min | 16:47-16:53 |
| 2026-10-12 | Search: end-to-end test (P-E2E) | test | 8-15 min | 8 min | 16:48-16:56 |
| 2026-10-12 | Search: window, toolbar, navigation (P-WIN) | feature | 10-15 min | 10 min | 16:47-16:57 |
| 2026-10-12 | Pre-release map check 1.0.34 (MAPCHECK) | review | 5-10 min | 5 min | 16:52-16:57 |
| 2026-10-12 | Search: Find uses… menus (P-MENUS) | feature | 5-10 min | 13 min | 16:48-17:01 |
| 2026-10-12 | Search docs finished: built tags, map, README recount, glossary (P-DOCS2) | docs | 5-10 min | 4 min | 17:02-17:06 |
| 2026-10-12 | Full run batch O+P, seed 570729 (7,262 passed, 1 load flake) | test | ~7 min | 7 min | 17:02-17:09 |
| 2026-10-12 | References batch: OSC targets + Mouse in Search (Q-UI) | feature | 5-10 min | 4 min | 17:13-17:17 |
| 2026-10-12 | References batch: macro steps + conditions (Q-STEPS) | refactor | 8-12 min | 4 min | 17:13-17:17 |
| 2026-10-12 | References batch: 27 action plugins (Q-PLUG) | refactor | 10-15 min | 4 min | 17:13-17:17 |
| 2026-10-12 | References batch: contract + finder asks references() (Q-API) | refactor | 8-12 min | 5 min | 17:13-17:18 |
| 2026-10-12 | References batch: spec S164, map, glossary, Help (Q-DOCS) | docs | 5-10 min | 5 min | 17:13-17:18 |
| 2026-10-12 | References batch: UI walkers onto the finder (Q-WALK2) | refactor | 10-15 min | 5 min | 17:13-17:18 |
| 2026-10-12 | References batch follow-up: axis reads + why text (Q-PLUG) | fix | 3-8 min | 2 min | 17:17-17:19 |
| 2026-10-12 | References batch: output/profile walkers onto the finder (Q-WALK1) | refactor | 8-12 min | 8 min | 17:13-17:21 |
| 2026-10-12 | References batch: finder pieces, shims out, dedupe, tests (Q-FINISH) | refactor | 5-10 min | 4 min | 17:21-17:25 |
| 2026-10-12 | References batch: dead walkers removed, map finished (Q-DEAD) | fix | 3-8 min | 3 min | 17:26-17:29 |
| 2026-10-12 | Full run references batch, seed 415668 (7,328 passed; 2 batch fixes + 1 known flake) + fixes | test | ~7 min | 7 min + 4 | 17:30-17:41 |
| 2026-10-12 | Release 1.0.34 build + publish (release-exe.yml) | release | ~5 min | 4m37s | 17:36-17:41 |
| 2026-10-12 | Release workflow action v2 -> v3 + 4 workflow test files (lead) | fix | rough 3 min | 2 min | 17:47-17:49 |
| 2026-10-12 | CI on 69e3a323 (passed) | ci | ~22 min | 23m45s | 17:43-18:07 |
| 2026-10-12 | Batch R Search rebuild: 8 parallel agents (index, query, model, window, nav, plug-in guards, docs, e2e) | feature | ~10 min | 18:09-18:23 (14 min incl. cross-agent fixes routed by lead) | agents 4-11 min each; S-WIN longest (11) |
| 2026-10-12 | Batch R follow-ups (S-GUARD, S-TEXT, S-DOCS maps, S-MODEL prefixes) | fix | 3-8 min | 18:20-18:28 | parallel |
| 2026-10-12 | Full run batch R (user using the PC) | test | ~7 min | 9 min (18:28-18:37) | first attempt wasted: bash `python` has no pytest, use the poetry venv python |
| 2026-10-12 | Batch R fixes after full run (clipboard crash, library guard, Help) + targeted reruns | fix | 3-8 min | 18:38-18:41 | 2 agents + lead |
| 2026-10-12 | Batch R commit, push, tracker | lead | ~2 min | 18:41-18:44 | |
| 2026-10-12 | Batch R2 finish Search: 5 parallel agents (inherit, lib reader, UI notes/inherited, e2e, docs) | fix | 3-10 min | 18:46-18:51 (5 min) | all within estimate |
| 2026-10-12 | Tests for changed files (`--changed`, 4741 tests) | test | — | 7 min (18:51-18:58) | `--changed` hit most of the suite; 2 load flakes + 1 order bug |
| 2026-10-12 | R2 no-input-module fix (F-NOMOD + F-DOCS2, then no-card follow-up) | fix | 3-8 min | 19:01-19:10 | follow-up added 2 min |
| 2026-10-12 | R2 targeted tests + commit + push | lead | ~3 min | 19:11-19:14 | |
| 2026-10-12 | CI order-leak hunt, single agent (CI-REPRO) | research | ~15 min | 16 min (19:33-19:49), no culprit | full CI-seed rerun hit the 10-min part cap; reproduced with last 40 files (134 s) |
| 2026-10-12 | CI order-leak bisect, 4 parallel chunk agents (BIS-1..4) | research | 5-8 min | 2 min (19:50-19:52), culprit found | split from the start next time |
| 2026-10-12 | Lead fix (conftest device-names guard) + proof | fix | 3-8 min | 3 min | |
| 2026-10-12 | CI on 8cb1d158 (fix) | ci | ~10-18 min | 18m23s, passed | |
| 2026-10-12 | Release 1.0.35 prep: REL-MAP + REL-NOTES in parallel | docs | 3-8 min | 3 min (19:56-19:59) | |
| 2026-10-13 | Input Tester version in its title (S149): spec, constant, title, test | small fix | rough 5-10 min | about 12 min (14:21-14:33) | 62 tests pass; lint + pyright clean |
| 2026-10-13 | Release 1.0.36 prep: version, notes, map guard (lead) | docs | 3-8 min | about 5 min (14:39-14:44) | |

| 2026-10-26 | Release 1.0.37 prep: version, notes, map guard, CI check (lead) | docs | 3-8 min | about 20 min (16:14-16:34), most of it reading a failed CI run | 4 CI smoke stalls pass locally |
| 2026-11-15 | Screen Saver Mode: 5 parallel agents (CORE, SCAN, UI, TEST, DOCS) | agent feature | ~10 min batch | 12 min (09:40-09:52) | CORE 5, SCAN 6, DOCS 3, TEST 9, UI 11 min |
| 2026-11-15 | Screen Saver Mode: lead fixes (History names, Options), raw-input probe, map | lead | rough 5-10 min | 10 min (09:52-10:02) | |
| 2026-11-15 | Quick tests --changed (menu + start-up changed, so most of the suite) | test | 5-6 min | 6 min (09:57-10:03) | 4,078 passed |
| 2026-11-15 | Screen Saver Mode batch 2 (tracing, drivers, never fix): 5 agents | agent fix | ~10 min | 7 min (10:10-10:17) | |
| 2026-11-15 | Batch 2: targeted tests + --changed quick tests + installer rebuild (parallel) | test | 5-6 min | 6 min (10:18-10:24) | 3,881 passed; 1 load-only failure (golden editor) passes alone |
| 2026-11-15 | Screen Saver Mode batch 3 (three sections, last reset by, hold program): 4 agents | agent fix | ~10 min | 11 min (10:40-10:51) | |
| 2026-11-15 | Batch 3: targeted + --changed quick tests + installer rebuild (parallel) | test | 5-6 min | 6 min (10:52-10:58) | 3,088 passed |
| 2026-11-15 | Fix: power-off broadcast froze the main thread (lead, one file) | lead fix | rough ~10 min | 12 min (11:05-11:17) | 3 tests fail on old code |
| 2026-11-15 | Screen Saver Mode batch 4 (two timers, keep displays off, wake count): 3 agents | agent fix | ~10-15 min | 12 min (12:03-12:15) | |
| 2026-11-15 | Batch 4: targeted + --changed quick tests + installer rebuild (parallel) | test | 5-6 min | 6 min (12:16-12:22) | 3,354 passed |
| 2026-11-15 | Fix: screen saver held the power-off timer (lead, live watch) | lead fix | ~10 min | 8 min (12:27-12:35) | test fails on old code |
| 2026-11-15 | Screen Saver Mode batch 5 (device disabling, helper exe, journal): 5 agents | agent feature | ~15 min | 14 min (13:18-13:32) | |
| 2026-11-15 | Batch 5: targeted + --changed quick tests + rebuild of three exes (parallel) | test | 6 min | 7 min (13:33-13:40) | 4,071 passed |
| 2026-11-15 | CI on 9ea54556 (Screen Saver Mode 1.0.38, first push) | ci | ~10-18 min | 21 min (16:29-16:51), failed: test_run_scope_only flagged SSM's main_timer | guard not in the quick tests; exemption added |
| 2026-11-15 | SSM run_scope guard fix + push (lead) | fix | 3-8 min | 1 min (16:51-16:52) | |
| 2026-11-15 | CI on 818c2ec5 (guard fix) | ci | ~10-18 min | 22 min (16:52-17:14), passed | |
| 2026-11-15 | Release build 1.0.38 (release-exe workflow, publish) | release | 4-5 min (table) | 3 min | 17:14-17:17 |
| 2026-11-16 | SSM TV fix: screen saver behind another window (lead: probe, code, tests, map) | fix | 3-8 min (agent fix) | 2 min (02:55-02:57) | 233 targeted pass |
| 2026-11-16 | Local build + installer (SSM TV fix) | build | 3-5 min | 2 min (02:57-02:59) | |
| 2026-11-16 | SSM quit hang fix (lead: dump read, code, 2 tests, map) | fix | 3-8 min (agent fix) | 2 min (02:59-03:01) | 73 pass |
| 2026-11-16 | Local build + installer (quit-hang fix) | build | 3-5 min | 2 min | |
| 2026-11-16 | SSM batch 6 Wake PC: map, README, help (SSM-DOCS6) | docs | 3-8 min | 2 min (03:19-03:20) | 54 pass |
| 2026-11-16 | SSM batch 6 Wake PC: core + 22 tests (SSM-CORE6) | feature | 3-8 min | 4 min (03:18-03:22) | 107 core tests pass |
| 2026-11-16 | SSM batch 6 Wake PC: 7 e2e tests (SSM-E2E6) | test | 3-8 min | 3 min (03:19-03:22) | 47 e2e pass |
| 2026-11-16 | SSM batch 6 Wake PC: tab, setting, model, QML + 10 tests (SSM-UI6) | feature | 5-10 min | 7 min (03:18-03:25) | 79 ui pass |
| 2026-11-16 | SSM batch 6 lead: spec, contract, checks, quick run (3,426), map counts | fix | ~10 min (table: batch) | 16 min (03:15-03:31) | quick run 5 min |
| 2026-11-16 | Local build + installer (Wake PC) | build | 2 min | 2 min | |
| 2026-11-16 | SSM TV fix part 2: started screen saver process counts (lead: live check, code, 2 tests, map) | fix | 3-8 min | 3 min (03:44-03:47) | 235 targeted, 1 flake |
| 2026-11-16 | Local build + installer (screen saver process fix) | build | 2 min | 2 min | |
| 2026-11-16 | SSM batch 7: activity listener + 7 tests (SSM-INPUT7) | feature | 3-8 min | 2 min (04:01-04:03) | 116 core pass |
| 2026-11-16 | Batch 7 docs: pages 12/01, README, help (DOCS7) | docs | 3-8 min | 2 min (04:02-04:04) | 44 pass |
| 2026-11-16 | Installer closes running program + 8 tests (INSTALLER7) | fix | 3-8 min | 2 min (04:02-04:04) | 75 installer tests pass, ISCC compile ok |
| 2026-11-16 | SSM batch 7: disable parent device, protected, USB ids (SSM-PARENT7) | feature | 3-8 min | 5 min (04:01-04:06) | 89 pass |
| 2026-11-16 | SSM batch 7: in-use highlight + protection wiring (SSM-UI7) | feature | 3-8 min | 8 min (04:02-04:10) | 134 pass |
| 2026-11-16 | Batch 7 lead: spec, contract, checks, quick run (3,302), map counts | fix | ~10 min (table: batch) | 16 min (04:00-04:16) | quick run 5 min |
| 2026-11-16 | Local build + installer (batch 7, approved) | build | 2 min | 1 min (04:18-04:19) | |
| 2026-11-16 | Batch 8: remove protection wiring (UI8) | fix | 3-8 min | 2 min (04:44-04:46) | 132 pass |
| 2026-11-16 | Batch 8 docs: pages 12/01, README, help (DOCS8) | docs | 3-8 min | 2 min (04:44-04:46) | 44 pass |
| 2026-11-16 | Batch 8: Gremlin quit request + installer (QUIT8) | fix | 3-8 min | 3 min (04:44-04:47) | 64 pass, ISCC ok |
| 2026-11-16 | Batch 8: back to parts, S34 pending restart (REVERT8) | fix | 3-8 min | 5 min (04:44-04:49) | 94 pass |
| 2026-11-16 | Batch 8 lead: spec, contract, quick run (3,186), e2e flake fix, map | fix | ~10 min (table: batch) | 13 min (04:42-04:55) | |
| 2026-11-16 | Local build + installer (batch 8, approved) | build | 2 min | 2 min | |
| 2026-11-16 | Installer quit-request test on the user's PC with /LOG (lead) | test | ~5 min | 1 min (05:02-05:03) | took the request, quit, restarted |
| 2026-11-16 | Release 1.0.39 prep: version, notes, pre-release checks (lead) | docs | 3-8 min | 2 min (05:08-05:10) | |
| 2026-11-16 | CI on b8cc87b0 (release 1.0.39) | ci | ~10-22 min | 18 min (05:10-05:28), passed | |
| 2026-11-16 | Release build 1.0.39 (publish) + tracker | release | 3-5 min | 4 min (05:28-05:32) | |
| 2026-11-18 | Rust middle-path study: 4 read-only agents + report (RS-INPUT/OUTPUT/BUILD/EVIDENCE, lead) | review | 5-10 min | about 8 min (05:00-05:08) | agents' shell clock unreliable |
| 2026-11-19 | Blank main window: read-only look at the running program and logs (lead) | investigation | no timing data | about 6 min (12:55-13:01) | no reset; cause not proven |
| 2026-11-19 | Plan: window fix, tracing, thread move - 10 read-only helpers (5 Opus, 2 Sonnet, 3 Haiku) + merge (lead) | review | 5-10 min | about 9 min helpers (13:02-13:09) + 4 min merge (13:09-13:13) | Haiku 1-2 min, Opus 3-5 min |
| 2026-11-19 | Full run --random-order (thread batches 2-5, seed 149484): 8268 tests, 4 failed + 4 errors (rig golden real; rest order-dependent) | full run | ~7 min | 8.5 min (17:04-17:12) | more tests than 10-10 baseline |
| 2026-11-19 | Final full run seed 149484 (thread batches 2-5): all green | full run | ~8.5 min | 8 min (17:23-17:32) | |
| 2026-11-19 | Thread batches 2-5: 10+6 helpers (code, tests, audit x2, sweep, fixes), interrupted 13:40-16:34 by a session shutdown | refactor (threading) | no timing data; rough 30-45 min | ~60 min of work (13:36-13:40, 16:34-17:32) | first threading batch; new kind |
| 2026-11-19 | Local build 1.0.40 (pyinstaller + Inno installer) | local build | no row; guessed 5-10 min | 2 min (17:34-17:36) | first local build row |
| 2026-11-19 | SWITCH-SLOW: why the window test is 40x slower at 0.5 ms (found: exit hang in os._exit, not slowness) | investigation | rough 20-30 min | 21 min (18:18-18:39) | |
| 2026-11-20 | VJOPEN: vJoy opens at Run start (06 S106), 6 tests (Sonnet) | fix | 3-8 min | 3 min | 04:19-04:22 |
| 2026-11-20 | TSPLIT: Timing queue wait split (01 S179), tests + Help (Sonnet) | fix | 3-8 min | 3 min | 04:19-04:22 |
| 2026-11-20 | SPEC: S106, S179, S182 kept, README counts (Haiku) | docs | 3-8 min | 3 min | 04:20-04:23 |
| 2026-11-20 | OSCSW: OSC trace test failure at 0.5 ms found test-side, test fixed (Opus) | research | 5-10 min | 8 min | 04:20-04:28 |
| 2026-11-20 | Quick tests: --changed (joystick_gremlin.py changed, so all parts ran) | test | ~2 min | 7 min | 04:28-04:35; 1 fail: kept test times below 80% cover, refreshed test_times.json |
| 2026-11-20 | Release notes 1.0.40 + CI test-order fix (diagnostics test) | fix | 3-8 min | 6 min | 04:39-04:45 |
| 2026-11-20 | WNPY: What's New model + packaging (Sonnet) | feature | 3-8 min | 1-2 min | 04:54-04:55 |
| 2026-11-20 | WNQML: What's New bar, window, Help item (Sonnet) | feature | 3-8 min | 4 min | 04:54-04:58 |
| 2026-11-20 | WNSPEC: S183, glossary, Help, README (Haiku) | docs | 3-8 min | 1 min | 04:55-04:56 |
| 2026-11-20 | CILOG: list CI failures of two runs (Haiku) | research | 5-10 min | <1 min | 04:58 |
| 2026-11-20 | WNE2E: What's New end-to-end test, 5 tests + review (Sonnet) | test | 3-8 min | 1-2 min | 04:58-04:59 |
| 2026-11-20 | Quick tests: 56 targeted + pyright | test | ~2 min | 1 min | 04:59-05:00 |
| 2026-11-20 | BLUEBAR: solid blue What's New bar (Sonnet) | fix | 3-8 min | 3 min | 05:06-05:08 |
| 2026-11-20 | NOTICEOFF: remove old Updated notice (Sonnet) | fix | 3-8 min | 2 min | 05:07-05:08 |
| 2026-11-20 | SPEC2: S121, S183, decision row (Haiku) | docs | 3-8 min | <1 min | 05:07 |
| 2026-11-20 | BAR2 + WNPY2 + SPEC3: InfoBar-style What's New bar (Sonnet, Sonnet, Haiku) | feature | 3-8 min | 1-2 min each | 05:13-05:14 |
| 2026-11-20 | GOLD + SPEC4: gold What's New bar, gold theme tokens (Sonnet, Haiku) | fix | 3-8 min | 1-2 min | 05:18-05:19 |
| 2026-11-20 | FREEZE: displays-off freeze study, 5 dumps (Opus) | research | 5-10 min | 6 min | 05:42-05:48 |
| 2026-11-20 | WEBFREEZE: web research on the freeze (Sonnet) | research | 5-10 min | 1-2 min | 05:47-05:48 |
| 2026-11-20 | WAITCHAIN + STARTMARKS + SPEC5: freeze measuring (Sonnet, Sonnet, Haiku) | fix | 3-8 min | 1-2 min each | 05:51-05:53 |
| 2026-11-20 | SWPY + SWQML + SWSPEC: Switch off per device, virtual never switched off (Sonnet, Sonnet, Haiku) | feature | 3-8 min | 1-5 min | 05:59-06:04 |
| 2026-11-20 | Quick tests: SSM window, e2e, switch, docs (188) | test | ~2 min | 1 min | 06:04-06:05 |
| 2026-11-20 | NATSTACK + SPEC6: native main-thread stack in freeze reports (Opus, Haiku) | fix | 3-8 min | 5 min | 06:13-06:18 |
| 2026-11-20 | MSGMEASURE + SPEC7: CPU time, windows, hooks in freeze reports (Sonnet, Haiku) | fix | 3-8 min | 1-2 min | 06:29-06:31 |
| 2026-11-20 | PEEKSTUDY: PeekMessage freeze, Qt 6.11 source + web (Opus) | research | 5-10 min | 5 min | 06:28-06:33 |
| 2026-11-20 | KEEPOFF: held-back keep-off re-send on the listener thread (Sonnet) | fix | 3-8 min | 3 min | 06:37-06:40 |
| 2026-11-20 | INSTCHECK: what started Gremlin mid-install (Sonnet) | research | 5-10 min | 4 min | 06:39-06:43 |
| 2026-11-20 | DISFIRST + SPEC8: switch devices off first, then power off (to-do 142) (Sonnet, Haiku) | fix | 3-8 min | 1-2 min | 06:50-06:52 |
| 2026-11-20 | SETUPMUTEX: one installer at a time (Haiku) | fix | 3-8 min | 1 min | 06:55-06:56 |
| 2026-11-20 | SSM2 batch: 7 agents (CORE Opus; MODEL, QML, TRACE, TRAY, CONFIG Sonnet; DOCS Haiku) | feature | 3-8 min each | 5-10 min each (shared files, waits on each other's half-written files) | 07:51-08:01 |
| 2026-11-20 | Lead: integration fixes (start call, Options hidden list, 3 tests pinning old menus/History, lint) + --changed run | fix/test | ~10 min | 20 min | 08:01-08:21; --changed ran all parts (7 min) |
| 2026-11-20 | Release prep 1.0.40: notes, map check (building->built), guards | release | ~10 min | 8 min | 08:16-08:24 |
| 2026-11-20 | OT removal (OT-1,3,4,5) + R2 rename + release bridge + OT-2b converter: OTCHECK, OT12, OT345, OTDOCS, RENAME, BRIDGE, OT2AUTO (Opus), DOCS2 | release | 3-8 min each | 2-6 min each | 08:23-08:38 |
| 2026-11-20 | Full run + lead integration fixes (start-up calls, layer rule, tests) | test | ~7 min | 9 min run + 10 min fixes | 08:38-08:57 |
| 2026-11-20 | Release notes 1.1.0 rewritten with the user (public, concise) | docs | - | ~15 min | 08:40-08:55 |
| 2026-11-20 | CI fix: bold in 1.1.0 notes + What's New tests (lead) | fix | ~4 min | ~3 min (plus a stopped test-helper attempt) | 10:11-10:14 |
| 2026-11-20 | CI fix 2: journey Stop wait (race seen on CI) | fix | ~4 min | ~4 min | 10:37-10:41 |
| 2026-11-20 | CI repro run seed 263651 --parts 3 (not reproduced; local split differs, parts hit the 10-min cap) | test | ~12-20 min | 10 min | 11:04-11:14 |
| 2026-11-20 | CI fix 3: highlight-hold guard + full run + real-thread teardown fix | fix | ~4 min + 5-9 min run | 8 min run + ~8 min fix | 11:24-11:42 |
| 2026-11-20 | CI fix 4: test Backends let go of global signals; print export wait; full run | fix | ~4 min + 5-9 min run | ~10 min fix + 8 min run | 11:58-12:10 |
| 2026-11-20 | Study: silent stop of the installed app after 14:08 (read-only, lead) | research | 10-15 min | ~5 min | 16:47-16:52 |
| 2026-11-20 | Installer Start-menu fix (UsePreviousGroup=no) + test + spec note (lead) | fix | 3-8 min | ~6 min | 16:59-17:05 |
| 2026-11-20 | Unpack YAJB 0.1.5 installer + app.asar into a kept reference folder, README (lead) | research | no timing data; rough guess 5 min | ~6 min | 20:19-20:25 |
| 2026-11-20 | Save YAJB drawing source + generate 188 SVGs + table page (lead) | research | no timing data; rough guess 15 min | ~14 min | 20:41-20:55 |
| 2026-11-20 | Code review: was YAJB taken from Gremlin-Platforms (read-only, lead) | research | 10-15 min | ~12 min | 20:58-21:10 |
| 2026-11-21 | Save YAJB follow-up study + check driver packaging facts (read-only, lead) | research | no timing data; rough guess 5 min | ~4 min | 02:39-02:43 |
| 2026-11-21 | Driver facts check: vJoy, ViGEmBus, HidHide (3 Sonnet research helpers) + Inno Setup check (lead) | research | 10-15 min | ~5 min | 02:57-03:02 |
| 2026-11-21 | Write driver-setup spec into pages 01, 06, glossary, map README (lead) | docs | no timing data; rough guess 5 min | ~4 min | 03:12-03:16 |
| 2026-11-21 | S4a one screen saver at a time: remove S41, failing test, fix, spec/map, quick tests (lead) | fix | 3-8 min + ~5 min | ~4 min | 03:23-03:27 |
| 2026-11-21 | Page 12 S25/S25a/S25b driver jobs spec + map counts + commit (lead) | docs | no timing data; rough guess 3 min | ~1 min | 03:28-03:29 |
| 2026-11-21 | Drop the tracker: archive 222 issues + page, CLAUDE.md rule 2 and one-time rule, memory; S16a spec + build batch list (lead) | docs | no timing data; rough guess 5 min | ~6 min | 03:29-03:35 |
| 2026-11-21 | Driver build: CORE drivers.py + driver_jobs.py + 68 tests (Opus agent) | feature | no timing data; rough guess 25 min | 7 min | 03:47-03:54 || 2026-11-21 | Driver build: HELPER jobs mode + 15 tests (Sonnet agent) | feature | rough guess 15 min | ~2 min | 03:47-03:49 || 2026-11-21 | Driver build: UIPY DriversModel + 14 tests (Opus agent) | feature | rough guess 25 min | 5 min | 03:47-03:52 || 2026-11-21 | Driver build: QML window, prompt, Home line, links + 10 tests (Sonnet agent) | feature | rough guess 25 min | 5 min | 03:47-03:52 || 2026-11-21 | Driver build: ISS setup Drivers page + 37 tests (Opus agent) | feature | rough guess 30 min | 14 min | 03:47-04:01 || 2026-11-21 | Driver build: BUILD fetch tool, licences, CI step + 12 tests (Sonnet agent) | feature | rough guess 15 min | ~2 min | 03:48-03:49 || 2026-11-21 | Driver build: SSM S16a + 3 tests (Sonnet agent) | fix | 3-8 min (agent fix) | 2 min | 03:48-03:50 || 2026-11-21 | Driver build: DOCS help + map (Sonnet agent) | docs | rough guess 20 min | ~4 min | 03:47-03:51 || 2026-11-21 | Driver build: E2E 6 end-to-end tests (Sonnet agent) | test | rough guess 15 min | 2 min | 03:55-03:57 || 2026-11-21 | Driver build: lead quick tests --changed (6442 tests, widened by main_commands/Main.qml) | test run | ~2 min (wrong: changed set was huge) | 9 min | 04:02-04:11 || 2026-11-21 | Driver build: lead fixes (registration, menu, help bold, glossary), --failed rerun, ISCC compile x3, map counts | lead | no timing data | ~8 min | 04:11-04:19 || 2026-11-21 | Driver build end to end (contract, 9 agents, lead pass, compile, commit) | feature | rough guess 2-4 batches | ~36 min | 03:43-04:19 |
| 2026-11-21 | Driver follow-ups: ISS2 vJoy choice in setup + 34 test cases + compile (Opus agent) | feature | rough guess 20 min | 9 min | 04:25-04:34 || 2026-11-21 | Driver follow-ups: JOBS2 -l, deletes, HidHide restart + 3 tests (Sonnet agent) | fix | 3-8 min (agent fix) | ~3 min | 04:25-04:28 || 2026-11-21 | Driver follow-ups: UIPY2 describe deletions + 3 tests (Sonnet agent) | fix | 3-8 min (agent fix) | 2 min | 04:25-04:27 || 2026-11-21 | Driver follow-ups: DOCS2 help + map (Sonnet agent) | docs | 3-8 min | ~5 min | 04:25-04:30 || 2026-11-21 | Driver follow-ups: lead fixes (lowest free id, nested HidHide check), targeted tests, compile, commit | lead | ~5 min | ~6 min | 04:34-04:40 || 2026-11-21 | Driver follow-ups end to end (4 agents + lead) | fix batch | 3-8 min per agent + ~5 | ~15 min | 04:25-04:40 |
| 2026-11-21 | CI on 61cfa426: two menu tests pinned the Tools list; added Drivers… (lead) | fix | 3-8 min | ~3 min | 04:40-04:43 |
| 2026-11-21 | Program build (pyinstaller + installer with 3 drivers) (lead) | local build | 2 min (local build row) | ~3 min | 04:42-04:45 |
| 2026-11-21 | No-VM checks: real registry/GitHub/signature/vJoyConfig -t reads, signer fix + test, built helper run (refusals), real-data model check (lead) | test | no timing data; rough guess 10 min | ~12 min | 04:45-04:57 |
| 2026-11-21 | Full test run --random-order (8581 tests, 0 failed) | test run | ~7 min (rules of thumb) | ~8 min | 04:45-04:53 |
| 2026-11-21 | Rebuild at 767c0ff9 (pyinstaller + installer with 3 drivers) (lead) | local build | ~3 min (local build row) | ~2 min | 04:54-04:56 |
| 2026-11-21 | Test machine prep: Windows 11 ISO download (9.0 GB, hash checked) + unattended answer file + create-vm and password scripts (lead) | prep | no timing data | ~15 min | 05:00-05:15 |
| 2026-11-21 | Test machine: create Gen 2 VM + unattended Windows 11 Pro install + clean checkpoint (lead; 1st try failed at the answer-disc step, fixed) | prep | rough guess 20-30 min | 7 min | 06:12-06:19 |
| 2026-11-21 | Runtime fix S193: CORE3 (1 min), BUILD3 (1 min), DOCS3 (~1 min), ISS3 (8 min, 06:40-06:48) + lead pass, tests, commit | fix batch | 3-8 min per agent + ~5 | ~11 min | 06:38-06:49 |
| 2026-11-21 | Test machine resized to 8 CPUs / 16 GB, checkpoints reset to one fresh clean (lead) | prep | no timing data | ~2 min | 06:44-06:46 |
| 2026-11-21 | Test machine driver tests 1-4 (silent install + runtime, helper installs 3 drivers + vJoy setup, vJoy delete, two-half HidHide update with proper restarts) incl. 2 test-script fixes (lead) | test | no timing data; rough guess a few min each | ~19 min | 06:52-07:11 |
| 2026-11-21 | FIX1 ViGEmBus version from the installed-programs entry (Sonnet agent) | fix | 3-8 min (agent fix) | 1 min | 07:03-07:04 |
| 2026-11-21 | Tests 5, 5c, 6 in the test machine (upgrades from older versions, ViGEmBus run-twice, vJoy devices across an update) incl. 2 test-script fixes (lead) | test | rough guess 15-20 min | ~10 min | 07:14-07:23 |
| 2026-11-21 | STUDY print-test CI flake (Opus agent) | research | 10-15 min | 3 min | 07:13-07:16 |
| 2026-11-21 | TESTFIX (Sonnet) 140 s limit + output head; VIGEMFIX (Sonnet) ViGEmBus second run | fix | 3-8 min each | ~2 min each | 07:21-07:23 |
| 2026-11-21 | Screen tests 25a (setup Drivers page, Custom vJoy, runtime, both prompts) + 25b (Tools > Drivers, 2->1 device) over Remote Desktop, incl. window/monitor/access setup (lead) | test | rough guess 10-15 + 10 min | ~12 min (07:26 rebuild start - 07:38) |  |
| 2026-11-21 | Fixes 30a/31a/32a: ISS4 (Opus, runtime prompt via Process.Start runas, launch box, wording; 07:41-07:46) + WORD (Sonnet, 1 axis/button/hat; ~2 min) + lead commit | fix batch | research 10-15 + agent fix 3-8 | ~7 min | 07:40-07:47 |
| 2026-11-21 | Recheck in test machine: runtime prompt (30a ok), Launch box (31a: ISS5 fix, then ok), marquee bar (ISS6; animation not confirmed: runtime took 3 s); a broken parallel build caught and redone (lead) | test+fix | rough guess 10 min | ~25 min | 07:48-08:05 |
| 2026-11-21 | Verify vJoy axis mix + Microsoft runtime link in the test machine (lead) | research | ~3 min | 2 min | 11:07-11:09 |
| 2026-11-21 | Contract + split + 5 agent briefs, axis picker batch (lead) | planning | no row; ~5 min | 5 min | 11:09-11:14 |
| 2026-11-21 | E2E: named axes through the real path (Sonnet) | test | 3-8 min | ~2 min | agent clock 11:11-11:12 |
| 2026-11-21 | DOCS: spec 01/06/12, map, glossary, Help (Sonnet) | docs | 3-8 min | ~4 min | 11:11-11:15 |
| 2026-11-21 | DATA: axes by name in drivers.py/driver_jobs.py (Sonnet) | feature | 3-8 min | ~6 min | 11:11-11:17 |
| 2026-11-21 | UI: Tools › Drivers axis tick boxes (Sonnet) | feature | 3-8 min | ~7 min | 11:11-11:18 |
| 2026-11-21 | SETUP: device rows + scroll, newest-runtime box, prompt in front (Opus) | feature | 10-20 min | ~11 min | 11:11-11:22; no TScrollBox in Inno 6.7.3 |
| 2026-11-21 | Batch quick tests (323 targeted) + pyright baseline (lead) | test | ~2 min | 1 min | 11:22-11:23 |
| 2026-11-21 | Program build + installer, sequential (lead) | local build | 2 min | 2 min | 11:23-11:24, 3,124 files |
| 2026-11-21 | Test machine reset to clean + setup started + restart for sign-in (lead) | test | ~2 min | 3 min | 11:25-11:28 |
| 2026-11-21 | PC crash diagnosis: two minidumps read with cdb, agent transcript traced, memory rule (lead) | investigation | no timing data | ~15 min | 11:40-13:50 with breaks |
| 2026-11-21 | SETUP-WHEEL: mouse wheel over the vJoy rows (thread mouse hook) + 1 test + ISCC compile (Opus agent) | agent fix | 3-8 min (agent fix) | 3 min | 13:55-13:58 |
| 2026-11-21 | Lead: spec S187/decision 6a+b, plan answers; test machine restored to clean in parallel | lead | ~3 min | 3 min | 13:54-13:57 |
| 2026-11-21 | Installer-only rebuild (build_installer.ps1, no pyinstaller) | local build | ~1 min | 1 min | 13:59-14:00 |
| 2026-11-21 | Test machine: copy setup, register task, restart guest, Remote Desktop to the TV | test machine | ~1.5 min | 1.5 min | 14:00-14:01 |
| 2026-11-21 | Scroll-look research: web search, example images (Git for Windows setup), this setup's License page (lead) | research | no timing data | ~9 min | 14:12-14:21 |
| 2026-11-21 | SETUP-LOOK: paragraph out, caption, bordered box, Showing line, taller window + 3 tests (Opus agent) | agent fix | 3-8 min (agent fix) | 9 min | 14:15-14:24 |
| 2026-11-21 | Lead: spec S187/S193, glossary, Help wording (parallel to SETUP-LOOK) | docs | ~2 min | 2 min | 14:13-14:15 |
| 2026-11-21 | Installer-only rebuild | local build | ~1 min | 1 min | 14:24-14:25 |
| 2026-11-21 | Test machine: restore + copy + restart in one script, address check, Remote Desktop on CF15T | test machine | ~2.5 min | 4 min | 14:25-14:29 |
| 2026-11-21 | Countdown batch: DATA shared rule + 4 tests (Sonnet agent) | agent fix | 3-8 min (agent fix) | 1 min | 14:39-14:40 |
| 2026-11-21 | Countdown batch: UI Tools › Drivers countdown + warning box + 3 tests (Opus agent) | agent fix | 3-8 min (agent fix) | 3 min | 14:39-14:41 |
| 2026-11-21 | Countdown batch: SETUP countdown, warning at Next, hint, window height + 3 tests, compile (Opus agent) | agent fix | ~10 min | 5 min | 14:39-14:44 |
| 2026-11-21 | Countdown batch: E2E 3 tests on the real path (Sonnet agent) | test | 3-8 min (agent fix) | 2 min | 14:40-14:41 |
| 2026-11-21 | Countdown batch: DOCS help + glossary (Haiku agent) | docs | ~5 min | ~1 min | 14:40-14:40 |
| 2026-11-21 | Countdown batch: lead contract, spec 01/06, gap, decision, glossary | lead | no timing data | 6 min | 14:33-14:39, 14:42 |
| 2026-11-21 | Countdown batch: lead targeted tests (307) + ruff + pyright baseline | test run | ~2 min | 2 min | 14:44-14:46 |
| 2026-11-21 | Countdown batch end to end (5 agents start to last report) | batch | ~10 min | 5 min | 14:39-14:44 |
| 2026-11-21 | Drivers page tidy mock-ups: 2 inline drawings (not seen by user), then the user's screenshot edited into options a/b/c (lead, user asked for edited images) | mock-up | no timing data | ~12 min | 15:02-15:14 |
| 2026-11-21 | Runtime row batch: DATA runtime update job + 21 tests (Opus agent) | feature | no timing data; rough guess 12 min | 2 min | 15:02-15:04 |
| 2026-11-21 | Runtime row batch: UI runtime rows in Tools › Drivers + 9 tests (Opus agent) | feature | ~10 min | 3 min | 15:02-15:05 |
| 2026-11-21 | Runtime row batch: SETUP parent/child rows, layout b + 6 tests, compile (Opus agent) | feature | ~12 min | 7 min | 15:02-15:09 |
| 2026-11-21 | Runtime row batch: E2E 7 cases on the real path (Sonnet agent) | test | ~10 min | 4 min | 15:02-15:06 |
| 2026-11-21 | Runtime row batch: DOCS help (Haiku agent) | docs | ~5 min | 1 min | 15:02-15:03 |
| 2026-11-21 | Runtime row batch: lead contract, spec 01/06, decision, glossary | lead | no timing data | 5 min | 14:58-15:03 |
| 2026-11-21 | Runtime row batch end to end (5 agents start to last report) | batch | 10-15 min | 7 min | 15:02-15:09 |
| 2026-11-21 | Runtime row batch: lead targeted tests (350) + ruff + pyright | test run | ~2 min | 1 min | 15:09-15:10 |
| 2026-11-21 | Program + installer build (runtime row batch) | local build | ~3 min | 1 min | 15:09-15:10 |
| 2026-11-21 | Test machine: restore + copy + restart, Remote Desktop opened once on CF15T | test machine | ~4 min | 4 min | 15:11-15:15 |
| 2026-11-21 | Test machine results read: setup log, installed drivers, vJoyConfig -t 1-5; vJoy 2.2 question checked (shipped DLL version, plans) (lead) | test | ~3 min | 6 min | 15:27-15:33 |
| 2026-11-21 | vJoy 2.2 study: NOTES GitHub changes (Sonnet agent) | research | rough guess 15 min | 1-2 min | 15:33-15:34 |
| 2026-11-21 | vJoy 2.2 study: CODE our calls vs 2.2.2.0 source (Opus agent) | research | rough guess 15 min | 4 min | 15:33-15:37 |
| 2026-11-21 | vJoy 2.2 study: VMTEST library + program in the test machine (Opus agent) | test machine | rough guess 25 min | 6 min | 15:33-15:39 |
| 2026-11-21 | vJoy 2.2 study end to end incl. lead summary | research | 20-30 min (rough guess) | 8 min | 15:33-15:41 |
| 2026-11-22 | To-do entries 0c-0f (vJoy 2.2 follow-ups, new axes, force feedback) + admin prompt note (lead) | lead records | about 1 min (rough guess) | 1 min | 02:41-02:42 |
| 2026-11-22 | New axes study: CODE our code (Sonnet agent) | review | 5-10 min | 2 min | 02:44-02:46 |
| 2026-11-22 | New axes study: WINDOWS DirectInput/dill/games (Opus agent) | review | 5-10 min | 3 min | 02:45-02:48 |
| 2026-11-22 | New axes study: VJOY 2.2.2.0 source (Opus agent) | review | 5-10 min | 5 min | 02:44-02:49 |
| 2026-11-22 | New axes study end to end incl. lead summary | review | 5-10 min | 7 min | 02:44-02:51 |
| 2026-11-22 | New axes web research: USERS (Sonnet agent) | review | 5-10 min | 1 min | 02:59-03:00 |
| 2026-11-22 | New axes web research: GAMES (Opus agent) | review | 5-10 min | 2 min | 02:59-03:01 |
| 2026-11-22 | New axes web research: TOOLS (Sonnet agent) | review | 5-10 min | 3 min | 02:59-03:02 |
| 2026-11-22 | New axes web research end to end incl. lead summary | review | 5-10 min | 9 min | 02:55-03:04 |
| 2026-11-22 | vJoy maker research: BRUNNER-GH (Sonnet agent) | review | about 10 min | 1 min | 03:05-03:06 |
| 2026-11-22 | vJoy maker research: NJZ3 (Sonnet agent) | review | about 10 min | 1 min | 03:05-03:06 |
| 2026-11-22 | vJoy maker research: FORUMS (Sonnet agent) | review | about 10 min | 1 min | 03:05-03:06 |
| 2026-11-22 | vJoy maker research: BRUNNER-CO (Opus agent) | review | about 10 min | 3 min | 03:05-03:08 |
| 2026-11-22 | vJoy maker research end to end incl. lead summary | review | 5-10 min | 6 min | 03:05-03:11 |
| 2026-11-22 | Issue #30 status: FIX30 (Sonnet agent) | review | 5-10 min | 1 min | 03:16-03:17 |
| 2026-11-22 | vJoy device held by another program: INUSE (Sonnet agent) | review | 5-10 min | 1 min | 03:16-03:17 |
| 2026-11-22 | Axis-name tables reading + both checks incl. lead summary | review | 5-10 min | 7 min | 03:14-03:21 |
| 2026-11-22 | Batch 2: DATA (Sonnet agent) | feature | 3-8 min | 2 min | 03:50-03:52 |
| 2026-11-22 | Batch 2: NAMES one axis-name table (Opus agent) | refactor | 5-10 min | 4 min | 03:50-03:54 |
| 2026-11-22 | Batch 2: DOCS map, glossary, Help (Sonnet agent, + own-Run follow-up) | docs | 3-8 min | 2 min + 1 min | 03:51-03:53 |
| 2026-11-22 | Batch 2: E2E (Sonnet agent) | test | 3-8 min | 3 min | 03:51-03:54 |
| 2026-11-22 | Batch 2: SETUP (Opus agent, + red-name follow-up 1 min) | feature | 3-8 min | 4 min + 1 min | 03:51-03:55, 04:00-04:01 |
| 2026-11-22 | Batch 2: UI Tools › Drivers (Opus agent, incl. two follow-ups) | feature | 3-8 min (up to ~15) | 10 min | 03:51-04:01 |
| 2026-11-22 | Off-screen picture of the real Tools › Drivers window (lead) | lead check | no timing data (rough guess 3 min) | 2 min | 04:01-04:03 |
| 2026-11-22 | C++ out of Tools › Drivers: DATA2 (Sonnet agent) | refactor | 3-8 min | 1 min | 04:07-04:08 |
| 2026-11-22 | C++ out of Tools › Drivers: UI2 (Sonnet agent) | refactor | 3-8 min | 2 min | 04:07-04:09 |
| 2026-11-22 | C++ out of Tools › Drivers: E2E2 (Sonnet agent) | test | 3-8 min | 5 min | 04:07-04:12 |
| 2026-11-22 | C++ out of Tools › Drivers: DOCS2 (Sonnet agent) | docs | 3-8 min | 1 min | 04:07-04:08 |
| 2026-11-22 | Quick tests --changed (before the C++ removal) | test | ~5 min | 7 min | 04:03-04:10 |
| 2026-11-22 | Why the program stopped: logs + Windows events (lead) | lead check | no timing data | 3 min | 04:10-04:13 |
| 2026-11-22 | Start with Windows: STARTUP (Opus agent) | feature | 3-8 min | 3 min | 04:18-04:21 |
| 2026-11-22 | Start with Windows: TRAY (Sonnet agent) | feature | 3-8 min | 1 min | 04:18-04:19 |
| 2026-11-22 | Start with Windows: SETUP2 uninstall (Sonnet agent) | feature | 3-8 min | ~3 min | 04:19 |
| 2026-11-22 | Test now ignores movement: SSM (Opus agent) | fix | 3-8 min | 2 min | 04:19-04:21 |
| 2026-11-22 | Start with Windows + Test now docs: DOCS3 (Sonnet agent) | docs | 3-8 min | 1 min | 04:19-04:20 |
| 2026-11-22 | Quick tests + pyright on batch (concurrent with agents) | test | ~7 min | 8 min | 04:13-04:21 |
| 2026-11-22 | Lead checks: 2 tests pinning old wording, 3 type errors, tray log, map line | lead check | ~5 min | 2 min | 04:21-04:23 |
| 2026-11-22 | Version 1.1.1 + release notes draft (lead) | lead | no timing data | 3 min | 04:25-04:28 |
| 2026-11-22 | Build 1.1.1 (PyInstaller + installer) | build | ~3 min | 7 min | 04:24-04:31 |
| 2026-11-22 | Quick tests --changed on the whole batch | test | ~7 min | 9 min | 04:31-04:40 |
| 2026-11-22 | Test machine: restore + 1.1.1 setup + restart, Remote Desktop on CF15T | test machine | ~4 min | 3 min | 04:38-04:41 |
| 2026-11-22 | Fix 3 tray tests (menu list + class call), pyright/ruff | fix | 3-8 min | 1 min | 04:41-04:42 |
| 2026-11-22 | Add-device row: DATA3 (Sonnet agent) | fix | 3-8 min | 1 min | 04:50-04:51 |
| 2026-11-22 | Add-device row: UI3 (Sonnet agent) | feature | 3-8 min | 4 min | 04:50-04:54 |
| 2026-11-22 | Add-device row: SETUP3 (Opus agent) | feature | 3-8 min | 3 min | 04:51-04:54 |
| 2026-11-22 | Add-device row: DOCS4 (Sonnet agent) | docs | 3-8 min | <1 min | 04:51 |
| 2026-11-22 | Rebuild 1.1.1 with the add-device row | build | ~7 min | 2 min | 04:54-04:56 |
| 2026-11-22 | Test machine: restore + new 1.1.1 setup + restart, Remote Desktop on CF15T | test machine | ~3 min | 3 min | 05:01-05:04 |
| 2026-11-22 | Quick tests --changed after add-device row (with the test machine running) | test | ~9 min | 9 min | 04:56-05:05 |
| 2026-11-22 | Release prep: map check, OT list, to-do, commit d95b3f78, push (lead) | lead | ~5 min | 6 min | 05:06-05:12 |
| 2026-11-22 | Windows' Startup Apps switch: STARTUP2 (Sonnet agent) | feature | 3-8 min | ~2 min | 05:24-05:25 |
| 2026-11-22 | Windows' Startup Apps switch: TRAY2 (Sonnet agent) | feature | 3-8 min | 1 min | 05:24-05:25 |
| 2026-11-22 | Windows' Startup Apps switch: DOCS5 (Sonnet agent) | docs | 3-8 min | 1 min | 05:24-05:25 |
| 2026-11-22 | Build 1.1.1 (final) and start setup on the user's PC | build | ~2 min | 1 min | 05:26-05:27 |
| 2026-11-22 | CI on b5e815bc (push) | ci | ~10 min | 23 min | 05:27-05:50 |
| 2026-11-22 | Test machine: vJoy 2.1.9 + old-tool device, then the helper's vJoy update (reproduce device loss) | test machine | rough guess 15 min | 6 min | 05:55-06:01 |
| 2026-11-22 | vJoy update keeps devices: HELPER (Opus agent) | feature | 3-8 min (up to 15) | 4 min | 06:18-06:22 |
| 2026-11-22 | vJoy update keeps devices: UI (Opus agent) | feature | 3-8 min (up to 15) | 4 min | 06:18-06:22 |
| 2026-11-22 | vJoy update keeps devices: SETUP (Opus agent) | feature | 3-8 min (up to 15) | 7 min | 06:18-06:25 |
| 2026-11-22 | vJoy update keeps devices: E2E (Sonnet agent) | test | 3-8 min | 5 min | 06:18-06:23 |
| 2026-11-22 | vJoy update keeps devices: DOCS (Sonnet agent) | docs | 3-8 min | 1 min | 06:18-06:19 |
| 2026-11-22 | Lead checks + build with the vJoy update fix | build | ~3 min | 2 min | 06:25-06:27 |
| 2026-11-22 | Test machine: vJoy 2.1.9 + old-tool vJoy 2 + new setup at sign-in, Remote Desktop | test machine | ~5 min | 3 min | 06:28-06:31 |
| 2026-11-22 | Quick tests --changed (vJoy update fix) | test | ~9 min | 5 min | 06:28-06:33 |
| 2026-11-22 | Follow-up: HELPER2 (Opus agent) | fix | 3-8 min | 4 min | 06:39-06:43 |
| 2026-11-22 | Follow-up: UI2 (Sonnet agent) | fix | 3-8 min | 1 min | 06:39-06:40 |
| 2026-11-22 | Follow-up: SETUP2 (Sonnet agent) | fix | 3-8 min | 2 min | 06:39-06:41 |
| 2026-11-22 | Follow-up: E2E2 (Sonnet agent) | test | 3-8 min | 3 min | 06:39-06:42 |
| 2026-11-22 | Rebuild + test machine reset (vJoy 2.1.9, old-tool vJoy 2, setup at sign-in; one rerun after a credential hiccup) | test machine | ~5 min | 5 min | 06:43-06:48 |
| 2026-11-22 | Help review: H1-H7 wording + LOOK (8 Opus agents in parallel) | review | 5-10 min | 4 min | 06:58-07:02 |
| 2026-11-22 | Help style guide + template draft (lead) | docs | rough guess 10 min | 1 min | 07:02-07:03 |
| 2026-11-22 | Help: SAMPLE rewrite of getting_started.js (Opus agent) | docs | 3-8 min (up to 15) | 7 min | 07:05-07:12 |
| 2026-11-22 | Help: LOOKFIX DialogHelp.qml look (Opus agent) | fix | 3-8 min | 6 min | 07:05-07:11 |
| 2026-11-22 | Help: sample pictures (lead) | lead check | no timing data | 2 min | 07:13-07:15 |
| 2026-11-22 | Help rewrite: P0-P9 page writers + CHECK (11 Opus agents in parallel, incl. follow-ups) | docs | ~10 min (up to 15) | 13 min | 07:17-07:30 |
| 2026-11-22 | Help rewrite: lead fixes (S1/S2 line, grayed, spec names, glossary rows, Tidy map line, to-do 0n/0o) | lead | ~5 min | 6 min | 07:25-07:33 |
| 2026-11-22 | Help fresh-reader test: FR1-FR6 (6 Opus agents) | review | 5-10 min | 2 min | 07:33-07:35 |
| 2026-11-22 | Help fixes from fresh readers: F1-F8 (8 Opus agents) | docs | ~10 min | 7 min | 07:35-07:42 |
| 2026-11-22 | Old Help-wording tests: PIN (Opus agent) + lead (Options groups, links, "I") | test | 3-8 min | 5 min | 07:43-07:48 |
| 2026-11-22 | Quick tests --changed + pyright before the release commit | test | ~9 min | 10 min | 07:48-07:58 |
| 2026-11-22 | Build 1.1.1 from cb1010aa and start setup on the user's PC | build | ~2 min | 1 min | 08:05-08:06 |
| 2026-11-22 | Search fix: EDIT, SEARCHUI, NOTICE, E2E, DOCS (5 Opus agents) + lead (one naming rule, references.py) | feature | 3-8 min each | 9 min | 08:13-08:22 |
| 2026-11-22 | Refused-edit box: SEARCHUI follow-up (Opus agent) + Help line | fix | 3-8 min | 2 min | 08:33-08:35 |
| 2026-11-22 | Quick tests --changed (4,212 tests; one extra run by mistake before it) | test | ~10 min | 14 min | 08:22-08:36 |
| 2026-11-22 | Build 1.1.1 + setup on the user's PC | build | ~2 min | 1 min | 08:36-08:37 |
| 2026-11-22 | Screen Saver Mode S40 settle: SSM (Opus agent) | fix | 3-8 min | 2 min | 09:26-09:28 |
| 2026-11-22 | Health core: HCORE (Opus agent) | feature | up to 15 min | 4 min | 09:25-09:29 |
| 2026-11-22 | Search layout S196: SQML (Opus agent) | feature | up to 15 min | 4 min | 09:26-09:30 |
| 2026-11-22 | Search model health removal: SMODEL (Opus agent) | feature | up to 12 min | 4 min | 09:26-09:30 |
| 2026-11-22 | Health toolbar button: TBAR (Opus agent) | feature | up to 12 min | 5 min | 09:26-09:31 |
| 2026-11-22 | Docs for Search/Health/SSM: DOCS (Opus agent) | docs | up to 12 min | 5 min | 09:26-09:31 |
| 2026-11-22 | Test updates for removed fields: TFIX (Opus agent) | fix | 3-8 min | 1 min | 09:30-09:31 |
| 2026-11-22 | Health end-to-end tests: E2E (Opus agent) | test | up to 15 min | 7 min | 09:26-09:33 |
| 2026-11-22 | Lead: ⚠ out of Search text, index follows open profile + refresh_sources, tooltip wording | fix | no data | 6 min | 09:28-09:34 |
| 2026-11-22 | Health window + model: HUI (Opus agent) | feature | up to 20 min | 9 min | 09:26-09:35 |
| 2026-11-22 | Quick tests --changed (5,140 tests; 2 failed: one flaky OSC, one Help click below the fold) | test | ~10-14 min | 11 min | 09:36-09:47 |
| 2026-11-22 | Health picture check: SHOT (Opus agent) + lead fixes (⚠ font, column widths, Help test scroll) | fix | 2-3 min | 4 min | 09:46-09:50 |
| 2026-11-22 | CI 1 for ad34934d (failed: 4 tests) | ci | ~23 min | 21 min | 09:51-10:12 |
| 2026-11-22 | CI fixes: LIBFIX + SSMTEST (Opus agents) + lead (symbol font in Style) | fix | 3-8 min | 4 min | 10:25-10:29 |
| 2026-11-22 | CI 2 for 95f6f1ab (passed) | ci | ~23 min | 23 min | 10:29-10:52 |
| 2026-11-22 | Release workflow 1.1.1 (publish) | release | no data | 4 min | 10:52-10:56 |
| 2026-11-22 | Displays keep waking (user away): live watch found the vJoy keep-alive (06 S54) waking Windows every 60 s | research | — | 10 min | 18:50-19:00, lead alone, read-only watch scripts |
| 2026-11-22 | VJTEST: write vJoy idle probe + dry run, start 180-min run | fix | 3-8 min | 2 min | 19:22-19:24, 1 agent; run expected 19:24-22:25 |
| 2026-11-22 | WATCH: read-only watch of Screen Saver Mode counter, wakes, Run state (logs + trace) | research | ~15 min | 14 min | 19:12-19:26, 1 agent |
| 2026-11-22 | vJoy 180-min idle probe run (VJTEST) | test | 180 min | 180 min | 19:24:39-22:24:42, all 6 checkpoints pass |
| 2026-11-23 | Keep-alive switch: CODE / TESTS / DOCS agents | fix | 3-8 min each | 3-4 min each | 04:25-04:29, 3 parallel agents |
| 2026-11-23 | Quick tests (`--changed` ran all 6 parts) + pyright | test | ~1 min | 9 min | 04:29-04:38; option.py change pulled in every part; 1 fail (proc_tree guard on new test), fixed 04:39 |
| 2026-11-23 | Build (PyInstaller + installer) for the keep-alive switch | build | ~3 min (rule: 1-7 min) | 1 min | 04:48-04:49 |
| 2026-11-23 | CI for cc9af540 (keep-alive switch) | ci | ~23 min | ~25 min | 04:40-05:05, FAILED |
| 2026-11-23 | Control API + tracing batch: 9 parallel agents (API, WINDOWS, COMMANDS, CLI, MCP, SSM-TRACE, TRACE, TESTS, DOCS) | feature | no data; guess 15-20 min | 15 min | 05:07-05:22; COMMANDS 2, MCP 3, CLI 4, WINDOWS 4, SSM-TRACE 5, TRACE 4, API 9, DOCS 10, TESTS 14 |
| 2026-11-23 | FIX-API (devices known, History by API for saves, trace categories owned by trace.py) | fix | 3-8 min each | 4 min | 05:24-05:28, 1 agent |
| 2026-11-23 | CI-FIX: 3 order-dependent CI failures (2 races fixed in tests, OSC not reproduced) | fix | no data; guess 15-20 min | 6 min | 05:24-05:30, 1 agent |
| 2026-11-23 | Quick tests (--changed, all 6 parts) + pyright, control API batch | test | ~9 min | 9 min | 05:30-05:39; 1 fail (packaging test pinned three exes), fixed 05:41 |
| 2026-11-23 | CI for d5eeae3b (control API batch) | ci | ~23 min | 18 min | 05:41-05:59, FAILED 1 of 9124 (test_driver_jobs leftover lost-device store), fixed 06:03 |
| 2026-11-23 | CI for 773a8662 (lost-store test fix) | ci | ~23 min | 22 min | 06:04-06:26, passed |
| 2026-11-23 | Build (PyInstaller + installer) with gremlin-ctl.exe | build | ~3 min (rule: 1-7 min) | 2 min | 06:57-06:59 |
| 2026-11-23 | Silent install + program started by setup; gremlin-ctl tried (switch off: exit 2 as specified) | install | no data | 1 min | 07:00-07:01 |
| 2026-11-23 | Lead: answers 1a-4a into spec, CLAUDE.md, guards, Help; CLI UTF-8 console fix | docs/fix | 3-8 min | ~8 min | 06:57-07:05 |
| 2026-11-23 | Live test of the control API through gremlin-ctl.exe (read calls, then actions: tracing, option set + History, Health/Search windows, press, type, screenshot, run stop/start) | test | ~2 min (guess) | 5 min | 07:10-07:15, lead |
| 2026-11-23 | FIX-DEV: devices real only, hello not logged | fix | 3-8 min | 2 min | 07:14-07:16, 1 agent |
| 2026-11-23 | LOOK: Search columns misaligned (cause + tested fix, read-only) | research | 3-8 min | 3 min | 07:16-07:19, 1 agent |
| 2026-11-23 | CI for 0cff7134 (control API answers) | ci | ~23 min | ~22 min | 07:05-07:27, passed |
| 2026-11-23 | SEARCH-FIX: Search/Health columns line up (tests first) | fix | 3-8 min | 5 min | 07:20-07:25, 1 agent |
| 2026-11-23 | Build + silent install + live test (Search columns, devices, log, ›) | build/test | ~5 min | 3 min | 07:26-07:29, lead |
| 2026-11-23 | HEALTH-CAP: Health columns capped like Search (test first) | fix | 3-8 min | 2 min | 07:31-07:32, 1 agent (clock looked short) |
| 2026-11-23 | Build + silent install + live test (Health screenshot) | build/test | ~3 min | 2 min | 07:33-07:34, lead |
| 2026-11-23 | HEALTH-MIN: Health minimum width 1020 dp from the panel + line sum (test first) | fix | 3-8 min | 2 min | 07:36-07:38, 1 agent |
| 2026-11-23 | Build + silent install + live check (Health opens, profile restarted) | build/test | ~3 min | 1 min | 07:39-07:40, lead |
| 2026-11-23 | Health minimum 1100 (both chips): edit + test + build + silent install + live check | fix/build | 3-8 min | 5 min | 07:42-07:47, lead |
| 2026-11-23 | CI for 75e9c325 (S17, devices/log, Search columns) | ci | ~23 min | 24 min | 07:30-07:54, FAILED: test_planes_print (1) + test_gesture_undo smoke stall (26 errors); both pass locally (35/35) |
| 2026-11-23 | CI for 98cafdac (Health caps + minimum) | ci | ~23 min | 25 min | 07:56-08:21, FAILED 1 (new Health minimum test, row 2 not found); the two earlier CI failures passed this time |
| 2026-11-23 | CI-FIX2: Health minimum test lost its row overrides when HealthModel rebuilt mid-test (re-apply + re-measure) | fix | no data; guess 10-15 min | 3 min | 08:22-08:25, 1 agent |
| 2026-11-23 | SWEEP: every gremlin-ctl command + all 22 MCP tools on the installed program (181/182 pass) | test | no data; guess 10-15 min | 5 min | 08:33-08:38, 1 agent |
| 2026-11-23 | CI for 29cf515b (Health test survives a rebuild) | ci | ~23 min | 22 min | 08:25-08:47, passed |
| 2026-11-23 | Sweep fixes: FIX-A (unknown command id, help) + FIX-B (window errors, ids, log space) | fix | 3-8 min each | 3-5 min each | 08:43-08:48, 2 parallel agents |
| 2026-11-23 | Build + silent install + live retest of the sweep fixes | build/test | ~3 min | 2 min | 08:48-08:50, lead |
| 2026-11-23 | CI for 68f15959 (sweep fixes) | ci | ~23 min | 26 min | 08:50-09:16, FAILED 3 (input_thread_ui_blocked viewer seen x3, rig_editor_golden picture, final_03 vJoy viewer); all pass locally (38/38) |
| 2026-11-23 | FLAKE-1: input thread viewer test (axis refresh events raced the viewer count) | fix | no data; guess 10-15 min | 11 min | 09:20-09:31, 1 agent |
| 2026-11-23 | FLAKE-2: rig editor picture wait (low-priority Qt image thread starved on busy CI) | fix | no data; guess 10-15 min | 6 min | 09:20-09:26, 1 agent |
| 2026-11-23 | FLAKE-3: vJoy viewer test (test helper skipped the claim cache refresh) | fix | no data; guess 10-15 min | 4 min | 09:20-09:24, 1 agent |
| 2026-11-23 | LIVE2: number/choice option set, profile save (by API), keep-alive trace lines, overnight tracing on | test | no data; guess 10 min | 5 min | 09:36-09:41, 1 agent |
| 2026-11-23 | FLAKE-4: picture waits in the print and Device Library photo tests | fix | no data; guess 10-15 min | 21 min | 09:30-09:51, 1 agent (load runs 1.5-2.5 min each) |
| 2026-11-23 | RUNWAIT: run start/stop answer after the Run's own started/stopped signal | fix | 3-8 min | 5 min | 10:08-10:13, 1 agent |
| 2026-11-23 | Build + silent install + live check (3x start/stop, already-in-state cases) | build/test | ~3 min | 2 min | 10:13-10:15, lead |
| 2026-11-23 | CI for 4e35ba7c (test race fixes) | ci | ~23 min | - | 09:53-10:15, cancelled by the next push (6e2570b9 includes it) |
| 2026-11-23 | CI for 6e2570b9 (run start/stop + test races) | ci | ~23 min | 26 min | 10:16-10:42, FAILED: unit-2 hit the 25 min part limit with 10 tests left (no test failed); unit-1 23:04, unit-3 24:22 |
| 2026-11-23 | CI part limit 25 -> 35 min (ci.yml edit, commit, push) | lead fix | ~2 min | 2 min | 12:31-12:33, lead |
| 2026-11-23 | CI for b3a39f53 (part limit 35 min) | ci | ~25 min | 26 min | 12:32-12:58, green |
| 2026-11-23 | Plan + spec (S11 code 4, D-13-USAGE-EXIT, D-13-INITIAL-VALUES) + split + 5 agent briefs | lead planning | ~5 min | 4 min | 15:55-15:59, lead |
| 2026-11-23 | Agent CTL: gremlin-ctl usage errors exit 4 + 3 tests | agent fix | 3-8 min | 2 min | 15:59-16:00, CTL; lead proved new tests fail on old cli.py (9 of 10) |
| 2026-11-23 | Agent DOCS: map 13/04/README, Help exit code 4, audits index | agent fix | 3-8 min | 3 min | 15:59-16:02, DOCS |
| 2026-11-23 | Agent QML: Initial Values objectNames + generic spin box typing + e2e test | agent fix | 3-8 min | 3 min | 15:59-16:02, QML |
| 2026-11-23 | Agent AUD-SRV: program-side API responses audit (24 calls, 18 findings) | audit | rough 10-15 min | 4 min | 15:59-16:03, AUD-SRV |
| 2026-11-23 | Agent AUD-CLI: gremlin-ctl, client, MCP, Help responses audit (33 cases, 14 findings) | audit | rough 10-15 min | 4 min | 15:59-16:03, AUD-CLI |
| 2026-11-23 | Agent R-RPC: protocol standards research (JSON-RPC, LSP, gRPC, AIP-193/180, MS REST, RFC 9457/9413) | review | 5-10 min | 2 min | 16:07-16:09, R-RPC |
| 2026-11-23 | Agent R-CLI: command-line conventions research (clig, bash, argparse, sysexits, gh, az, aws, docker, terraform) | review | 5-10 min | 3 min | 16:07-16:10, R-CLI |
| 2026-11-23 | Agent R-MCP: MCP spec + Anthropic tool guidance research, SDK 2.3 checks | review | 5-10 min | 3 min | 16:07-16:10, R-MCP |
| 2026-11-23 | Agent R-IPC: named pipes, multiprocessing, OBS, UI Automation research | review | 5-10 min | 3 min | 16:07-16:10, R-IPC |
| 2026-11-23 | Lead: reassessment from the 4 research reports + README | lead planning | ~5 min | 3 min | 16:10-16:13, lead |
| 2026-11-23 | Lead: spec S25-S31 + D-13-RESEARCH, contract, split, 7 briefs | lead planning | ~5 min | 4 min | 16:14-16:18, lead |
| 2026-11-23 | Agent IMPACT: tests pinning old API behaviour (1 test updated) | agent fix | 3-8 min | 1 min | 16:19-16:19, IMPACT |
| 2026-11-23 | Agent BACKEND: command.run codes, last_load/save_problem, 9 tests | agent fix | 3-8 min | 4 min | 16:18-16:22, BACKEND |
| 2026-11-23 | Agent WIN: window.* codes, args, close/type checks, open rules, 7 tests | agent fix | 3-8 min | 4 min | 16:18-16:22, WIN |
| 2026-11-23 | Agent MCP: hints, strict schemas, descriptions, log limit, screenshot image, 9 tests | agent fix | 3-8 min | 4 min | 16:18-16:22, MCP |
| 2026-11-23 | Agent DOCS2: map 13 sections 2-5/10, README counts, Help exit codes and examples | agent fix | 3-8 min | 4 min | 16:19-16:23, DOCS2 |
| 2026-11-23 | Agent CTL2: gremlin-ctl renumber, --json errors, StoppedAnswering, help offline, messages, 13 tests | agent fix | 3-8 min | 5 min | 16:18-16:23, CTL2 |
| 2026-11-23 | Agent BACKEND follow-up: window flag on 24 commands + guard test | agent fix | 3-8 min | 2 min | 16:23-16:25, BACKEND |
| 2026-11-23 | Agent CORE: codes, declared args, one deadline, never-late jobs, too_large, per-call fixes, 19 tests | refactor | 5-10 min | 8 min | 16:18-16:26, CORE |
| 2026-11-23 | Quick tests --changed (ran 6 parts, near-full: backend.py/main_commands.js touched) + 4 reruns + pyright | test | ~3 min | 10 min | 16:27-16:37, lead: 4 fails = 2 tests pinning command row text (fixed: window flag after group) + 2 picture-load flakes under load (pass alone) |
| 2026-11-23 | Build + silent install + live test (31 gremlin-ctl cases) + 2 wording fixes + rebuild/reinstall + run start + tracing on | build/test | ~3 min | 6 min | 16:38-16:44, lead: two builds |
| 2026-11-23 | Map finalise + guard tests + commit 5656d5ad + push | commit | ~2 min | 2 min | 16:44-16:46, lead |
| 2026-11-23 | Profile Settings mock-up on real screenshots (API screenshots + PIL) | mock-up | rough 5 min (no data) | 5 min | 16:46-16:51, lead |
| 2026-11-23 | Planning: Profile Settings window (name, icon, place, layout) | lead planning | - | 8 min | 16:46-16:54, lead, 4 rounds of questions |
| 2026-11-23 | Spec 04 S96-S98 + 01 S58/S65 + contract for the Profile Settings window | lead planning | ~5 min | 4 min | 16:57-17:01, lead |
| 2026-11-23 | Agent WINDOW: Profile Settings window + General/vJoy sections | agent fix | 3-8 min | 3 min | 16:58-17:01, WINDOW |
| 2026-11-23 | Agent SCRIPTS: Scripts section restyled (ScriptManager, ScriptConfiguration) | agent fix | 3-8 min | 3 min | 16:58-17:01, SCRIPTS |
| 2026-11-23 | Agent WINDOW follow-up: FloatSpinBox shows 0.00 at value 0 + test | agent fix | 3-8 min | 1 min | 17:02-17:02, WINDOW |
| 2026-11-23 | Agent SHELL: toolbar buttons, Tools menu, one window, old pages removed | agent fix | 3-8 min | 5 min | 16:58-17:03, SHELL |
| 2026-11-23 | Agent DOCS3: Help links/text, map 01/04/13/09, README counts | agent fix | 3-8 min | 4 min | 16:59-17:03, DOCS3 |
| 2026-11-23 | Spec S96 split into two windows + 5 follow-up briefs | lead planning | ~3 min | 2 min | 17:09-17:11, lead |
| 2026-11-23 | Agent TESTS: ~12 tests updated + test_profile_settings_window.py (7) | agent fix | 3-8 min | 10 min | 16:59-17:09, TESTS: waited on UI files |
| 2026-11-23 | Agent WINDOW: Scripts section removed from Profile Settings | agent fix | 3-8 min | 1 min | 17:09-17:10, WINDOW |
| 2026-11-23 | Agent SCRIPTS: DialogScripts.qml, list left / variables right | agent fix | 3-8 min | 1 min | 17:09-17:10, SCRIPTS |
| 2026-11-23 | Agent SHELL follow-up: openScripts(), Scripts button/Tools open the Scripts window | agent fix | 3-8 min | 1 min | 17:10-17:11, SHELL |
| 2026-11-23 | Agent DOCS3 follow-up: Help and map for two windows | agent fix | 3-8 min | 2 min | 17:10-17:12, DOCS3 |
| 2026-11-23 | CI for 5656d5ad (API batch) | ci | ~25 min | 26 min | 16:46-17:12, FAILED: test_help_lists_every_call_with_its_summary (test calls leaked across tests in random order); fixed with an autouse fixture |
| 2026-11-23 | Build + silent install + live check of both windows (API open/press/screenshot) + run start + tracing on | build/test | ~3 min | 3 min | 17:15-17:18, lead |
| 2026-11-23 | Agent R-SCRIPTS: upstream/GremlinEx/gist script search, licences, compatibility, 5 files copied | review | 5-10 min | 5 min | 17:20-17:25, R-SCRIPTS |
| 2026-11-23 | Agent E2E: test_scripts_window_e2e.py (7 tests, real program) | agent fix | 3-8 min | 8 min | 17:19-17:27, E2E: waited 5 min for the manifest |
| 2026-11-23 | Quick tests --changed for the windows batch | test | ~10 min | 12 min | 17:17-17:29, lead: 9 failed |
| 2026-11-23 | Agent FIX-B: xbox test cut fixed; 5 search tests were load flakes | agent fix | 3-8 min | 1 min | 17:30-17:31, FIX-B |
| 2026-11-23 | Agent SUITE: 19 example scripts + manifest + test_script_suite.py (44 pass, 1 xfail) | agent fix | 3-8 min | 12 min | 17:19-17:31, SUITE: incl. upstream follow-up |
| 2026-11-23 | Agent FIX-A: guards skip test/fixtures/scripts; SSM Tools order | agent fix | 3-8 min | 1 min | 17:30-17:31, FIX-A |
| 2026-11-23 | Agent ST-SCRIPT: upstream script interface since the fork, Event move | review | 5-10 min | 3 min | 17:31-17:34, ST-SCRIPT |
| 2026-11-23 | Commit 3552b222 (windows + script suite) + push | commit | ~3 min | 4 min | 17:31-17:35, lead (lint fix for copied upstream files) |
| 2026-11-23 | Agent ST-UP2: upstream commits 76-150 study | review | 5-10 min | ~4 min | 17:32-17:35, ST-UP2 (its clock reading looked short to itself) |
| 2026-11-23 | Agent ST-UP1: upstream commits 1-75 study | review | 5-10 min | 6 min | 17:31-17:37, ST-UP1 |
| 2026-11-23 | Lead: combined upstream list + 6 comparison briefs | lead planning | ~5 min | 4 min | 17:37-17:41, lead |
| 2026-11-23 | Agent C-INPUT: F13-F24, write-only props, input labels comparison | review | 5-10 min | 3 min | 17:45-17:48, C-INPUT |
| 2026-11-23 | Agent C-FEATURES: Reference list, default profile, smaller install comparison | review | 5-10 min | 4 min | 17:45-17:49, C-FEATURES |
| 2026-11-23 | Agent C-ACTIONS: macro steps, drop into child, Condition branch, unplugged device comparison | review | 5-10 min | 5 min | 17:45-17:50, C-ACTIONS |
| 2026-11-23 | Agent C-MEASURE: memory measurement plan + 18 macro tests predicted + rename as-is check | review | 5-10 min | 5 min | 17:45-17:50, C-MEASURE |
| 2026-11-23 | Agent C-RUNTIME: release after mode change, sound stop, vJoy checks comparison | review | 5-10 min | 6 min | 17:45-17:51, C-RUNTIME |
| 2026-11-23 | Agent C-EVENT: Event move plan | review | 5-10 min | 6 min | 17:44-17:50, C-EVENT |
| 2026-11-23 | CI for 3552b222 (windows + script suite) | ci | ~25 min | 23 min | 17:35-17:58, green |
| 2026-11-23 | Lead: B1 split, decision D-04-EVENT-TYPES, 10 briefs | lead planning | ~5 min | 4 min | 18:09-18:13, lead |
| 2026-11-23 | Agent KEYS: F13-F24 scan codes + 13 tests | agent fix | 3-8 min | 1 min | 18:10-18:11, KEYS |
| 2026-11-23 | Agent P-OLD: plan for older-script pieces (input_devices, control_action, deadzone, user_plugin) | review | 5-10 min | 4 min | 18:07-18:11, P-OLD |
| 2026-11-23 | Agent INSTALL: spec excludes 24 qml folders + case-insensitive trim + guard test | agent fix | 3-8 min | 3 min | 18:10-18:13, INSTALL |
| 2026-11-23 | Agent EV-B: action_plugins Event refs (28 files) | refactor | 5-10 min | 3 min | 18:10-18:13, EV-B |
| 2026-11-23 | Agent EV-A: Event + NO_MODE moved to types.py, gremlin/ refs | refactor | 5-10 min | 4 min | 18:09-18:13, EV-A |
| 2026-11-23 | Agent DOCS4: map pages 01-06, 09, README for B1 | agent fix | 3-8 min | 3 min | 18:11-18:14, DOCS4 |
| 2026-11-23 | Agent EV-T: 59 test files to types.Event + test_event_lives_in_types.py | refactor | 5-10 min | 4 min | 18:10-18:14, EV-T |
| 2026-11-23 | Agent VIEWER: 100 ms short-press hold + jump throttle + 2 tests | agent fix | 3-8 min | 4 min | 18:10-18:14, VIEWER |
| 2026-11-23 | Agent SOUND-VJOY: audio cancel via stop flag + vJoy checks once + 5 tests | agent fix | 3-8 min | 4 min | 18:10-18:14, SOUND-VJOY |
| 2026-11-23 | Lead: 6 sound test stand-ins given close/close_if_done; one test rewritten for close-at-Stop | fix | ~3 min | 4 min | 18:15-18:19, lead |
| 2026-11-23 | Agent EV-A follow-up: event_handler uses types.Event (old name gone) | refactor | 1-3 min | 2 min | 18:13-18:15, EV-A |
| 2026-11-23 | Agent EV-C: gremlin/ui + user_script Event, upstream_example loads, validTypes getter + guard, example.py LD var | refactor | 5-10 min | 5 min | 18:10-18:15, EV-C |
| 2026-11-23 | Agent DOCS4 follow-up: real names for B1 on the map, 2 new open gaps | agent fix | 3-8 min | 1 min | 18:16-18:17, DOCS4 |
| 2026-11-23 | Agent MEM: memory probe written + 4 scenarios + follow-ups | agent fix + run | 3-8 min + ~8 min | 15 min | 18:10-18:25, MEM: run 5.5 min, follow-ups 4 min |
| 2026-11-23 | Quick tests --changed for B1 (7,700 tests) | test | ~12 min | 10 min | 18:16-18:26, lead: 1 failed |
| 2026-11-23 | B1 build + silent install + live check (22 windows open/close via API, log clean) + run start + tracing | build/test | ~3 min | 4 min | 18:26-18:30, lead (qml folder 23.8 -> 12.5 MB) |
| 2026-11-23 | Agent DOCS5: Help item + map for S99 | agent fix | 3-8 min | 2 min | 18:28-18:30, DOCS5 |
| 2026-11-23 | Agent XBOXHOLD: HeldLight.qml shared, Xbox pad card + face 100 ms hold, test | agent fix | 3-8 min | 2 min | 18:29-18:31, XBOXHOLD |
| 2026-11-23 | Agent SCRIPTMODE: switch_mode/previous_mode/cycle_modes + mode_manager.on_input_thread + 6 tests | agent fix | 3-8 min | 4 min | 18:28-18:32, SCRIPTMODE |
| 2026-11-23 | Targeted tests (173) + rebuild + install + live check of Scripts/vJoy Viewer | build/test | ~5 min | 4 min | 18:32-18:36, lead |
| 2026-11-23 | Commit 2096b35d (B1 + script mode switch + Xbox hold) + push | commit | ~3 min | 1 min | 18:36, lead |
| 2026-11-23 | CI for 2096b35d | ci | ~25 min | - | 18:36-18:40, cancelled by the user's word: CI at the end |
| 2026-11-23 | Agent P-MEM: memory factory plan (upstream 02a280e8 + follow-ups, our design, 2 stages) | review | 5-10 min | 5 min | 18:38-18:43, P-MEM |
| 2026-11-23 | Lead: memory stage 1 answers + 10 briefs | lead planning | ~5 min | 3 min | 18:46-18:49, lead |
| 2026-11-23 | Agent S1-MEASURE: probe one-window option (run waits) | agent fix | 3-8 min | 1 min | 18:47-18:48, S1-MEASURE |
| 2026-11-23 | Agent S1-MAIN: Main.qml 8 types via ModelFactory | refactor | 5-10 min | 3 min | 18:47-18:50, S1-MAIN |
| 2026-11-23 | Agent S1-ID: one InputIdentifier per input (Device, OSC model) + 4 tests | agent fix | 3-8 min | 3 min | 18:47-18:50, S1-ID |
| 2026-11-23 | Agent S1-DOCS: map for the factory, PYSIDE-WRAPPERS gap rewritten | agent fix | 3-8 min | 4 min | 18:47-18:51, S1-DOCS |
| 2026-11-23 | Agent S1-LOG: Live Log 4 types + Options via ModelFactory | refactor | 5-10 min | 4 min | 18:47-18:51, S1-LOG |
| 2026-11-23 | Agent S1-BIND: DeviceBindingsPage 5 types via ModelFactory | refactor | 5-10 min | 6 min | 18:46-18:52, S1-BIND |
| 2026-11-23 | Agent S1-MODES: 11 sites in 4 files via ModelFactory | refactor | 5-10 min | 5 min | 18:47-18:52, S1-MODES |
| 2026-11-23 | Agent S1-OUT: OutputModuleView + Calibration 4 types via ModelFactory | refactor | 5-10 min | 6 min | 18:46-18:52, S1-OUT |
| 2026-11-23 | Agent S1-GUARD: guard test, test_leaks shells + round test, 2 pinned tests updated | refactor | 5-10 min | 5 min | 18:47-18:52, S1-GUARD |
| 2026-11-23 | Agent S1-PY: model_factory.py, QML_TYPES registry, FACTORY_ONLY (19), 8 tests | refactor | 5-10 min | 8 min | 18:46-18:54, S1-PY |
| 2026-11-23 | Agent FIX-LIVE: DeviceLiveState deviceName/liveWhileActive own signals + 2 tests | agent fix | 3-8 min | 3 min | 18:53-18:56, FIX-LIVE |
| 2026-11-23 | Agent FIX-LOCK: locked follows RunControl runStarted/runStopped + 3 tests | agent fix | 3-8 min | 2 min | 18:58-19:00, FIX-LOCK |
| 2026-11-23 | Agent S1-MEASURE: probe rerun after stage 1 (A-E + per window) | run | ~8 min | 8 min | 18:55-19:03, S1-MEASURE |
| 2026-11-23 | Quick tests --changed for memory stage 1 (5,000 tests) | test | ~10 min | 11 min | 19:01-19:12, lead: 1 failed |
| 2026-11-23 | Stage 1: test fix (HeldLight copy) + build + install + live check (7 windows, Device Bindings) + run/trace | build/test | ~4 min | 3 min | 19:12-19:15, lead |
| 2026-11-23 | Lead: stage 1 commit e479e6eb (local) + 10 stage-2 briefs | lead planning | ~5 min | 3 min | 19:15-19:18, lead |
| 2026-11-23 | Agent S2-G: Group G 9 types via ModelFactory | refactor | 5-10 min | 2 min | 19:16-19:18, S2-G |
| 2026-11-23 | Agent S2-F: Group F 7 files via ModelFactory | refactor | 5-10 min | 2 min | 19:16-19:18, S2-F |
| 2026-11-23 | Agent S2-B: Group B OSC 13 sites via ModelFactory | refactor | 5-10 min | 4 min | 19:15-19:19, S2-B |
| 2026-11-23 | Agent S2-A: Group A 21 sites / 14 types via ModelFactory | refactor | 5-10 min | 4 min | 19:15-19:19, S2-A |
| 2026-11-23 | Agent S2-C: Group C 9 types via ModelFactory | refactor | 5-10 min | 4 min | 19:15-19:19, S2-C |
| 2026-11-23 | Agent S2-PY: upstream caches (selection model reuse, per-row vJoy model) + 12 tests | refactor | 5-10 min | 4 min | 19:16-19:20, S2-PY |
| 2026-11-23 | Agent S2-DOCS: map notes for 55 stage-2 files + caches + gap text | agent fix | 3-8 min | 6 min | 19:16-19:22, S2-DOCS |
| 2026-11-23 | Agent S2-E: Group E 11 files via ModelFactory | refactor | 5-10 min | 6 min | 19:16-19:22, S2-E |
| 2026-11-23 | Agent S2-D: Group D 10 sites via ModelFactory | refactor | 5-10 min | 8 min | 19:15-19:23, S2-D |
| 2026-11-23 | Agent S2-GUARD: STAGE2_PENDING empty, FACTORY_ONLY 81, stage-2 round test, 10 test files moved to the factory | refactor | 5-10 min | 10 min | 19:16-19:26, S2-GUARD |
| 2026-11-23 | Agent FIX-LDS: selector emits logicalInputSelected, 3 users switched, test | agent fix | 3-8 min | 5 min | 19:24-19:29, FIX-LDS |
| 2026-11-23 | Lead: test_qt_property_getters to the factory, test_ld_refs_c uses qapp | fix | ~3 min | 4 min | 19:29-19:33, lead |
| 2026-11-23 | Agent FIX-CLOSE: Health/Search close slots, clear_on_change, guard test | agent fix | 3-8 min | 4 min | 19:27-19:31, FIX-CLOSE |
| 2026-11-23 | Agent S2-NATIVE: growth outside Python investigated (component cache, JS GC, heap retention) | review | rough 10-15 min | 15 min | 19:19-19:34, S2-NATIVE |
| 2026-11-23 | Agent S2-MEASURE: probe after stage 2 (A-E, per window, QObject, JS GC runs) | run | ~8 min | 12 min | 19:31-19:43, S2-MEASURE |
| 2026-11-23 | Lead: stage 2 commit a4845a3e (local), B2 spec (05 S114/S116/S144-S146/S105, 02 S10), 10 worktree briefs | lead planning | ~8 min | 8 min | 19:48-19:56, lead; --changed selection hung 15+ min (to investigate) |
| 2026-11-23 | Agent B2-MACRO: changed macro steps start Pressed + 3 tests (branch 61c8c94c) | agent fix | 3-8 min | 2 min | 19:51-19:52, B2-MACRO |
| 2026-11-23 | Agent B2-DROP: S144 move guard + 7 tests (b32017ab) | agent fix | 3-8 min | 3 min | 19:51-19:54, B2-DROP |
| 2026-11-23 | Agent B2-CLOSEST: closest-to-center stored name + tests (9b818533) | agent fix | 3-8 min | 3 min | 19:51-19:54, B2-CLOSEST |
| 2026-11-23 | Agent R-FEEDBACK: feedback cache drops expired entries + 2 tests (32705ec7) | agent fix | 3-8 min | 4 min | 19:51-19:55, R-FEEDBACK |
| 2026-11-23 | Agent B2-DOCS: Help + map gaps/tests for B2 and the release batch (c68c8e10) | agent fix | 3-8 min | 4 min | 19:51-19:55, B2-DOCS |
| 2026-11-23 | Agent R-LISTENERS: layout listener removed on destroy + 3 tests (6758722b) | agent fix | 3-8 min | 6 min | 19:51-19:57, R-LISTENERS |
| 2026-11-23 | Full run for memory stage 2 (6 parts, ~9,000 tests) | test | ~8 min | 10 min | 19:49-19:59, lead: 4 failed (OSC) |
| 2026-11-23 | Lead: diagnosed 4 OSC full-run failures (leftover OscLayoutModel reacts in later tests) | review | ~5 min | 5 min | 19:59-20:04, lead |
| 2026-11-23 | Agent B2-COND: S145 branch memory + reset hook, S146 unplugged false + stored name, 17 tests (be433dcc) | agent fix | 5-10 min | 11 min | 19:51-20:02, B2-COND |
| 2026-11-23 | Agent FIX-OSCLAYOUT: test isolation (flag race fixture, OSC models deleted) + test | agent fix | 3-8 min | 4 min | 20:00-20:04, FIX-OSCLAYOUT |
| 2026-11-23 | Stage 2 build + install + live check (22 windows, pages, log clean) + run/trace | build/test | ~4 min | 2 min | 20:05-20:07, lead |
| 2026-11-23 | Agent B2-NAMES: shared input_label helper, Input names refresh, 4 tests (7658f369) | refactor | 5-10 min | 14 min | 19:51-20:05, B2-NAMES: waited behind other runs |
| 2026-11-23 | Lead: B3 plan, spec S38/S38a-d committed (b441a1d4), 6 worktree briefs | lead planning | ~8 min | 6 min | 20:09-20:15, lead |
| 2026-11-23 | Agent R-RELEASE: memory_release.py release_unused, PageLoader + helpers.js hooks, tray, 4 tests (96d6639c) | agent fix | rough 15-30 min | 21 min | 19:50-20:11, R-RELEASE: 5 min waiting for another run |
| 2026-11-23 | Agent R-QMLWARN: Calibration destroy() on factory models (stage-1 bug) + start-up qml_errors collector + test (491544aa) | agent fix | 3-8 min | 22 min | 19:50-20:12, R-QMLWARN |
| 2026-11-23 | Agent B3-LIVE: live_mode_release_check.py (5a113ef3) | agent fix | 3-8 min | 3 min | 20:10-20:13, B3-LIVE |
| 2026-11-23 | B3 live test before (inconclusive: F13 claim; user's Keyboard claim F13-F24 codes fixed with backup; rerun shows GAP) | live test | ~3 min | 4 min | 20:13-20:17, lead |
| 2026-11-23 | Agent B3-DOC: page 06/05/02 map + Help for S38 (dbe9680d) | agent fix | 3-8 min | 5 min | 20:11-20:16, B3-DOC |
| 2026-11-23 | Agent B3-CONT: container plugins Foreign paths + 11 tests (50ada217, needs B3-CORE) | refactor | 5-10 min | 7 min | 20:11-20:18, B3-CONT |
| 2026-11-23 | Agent B3-CORE: ModeType, pending table, Foreign gate, ButtonReleaseActions removed (6f83c414) | refactor | 5-10 min | 8 min | 20:10-20:18, B3-CORE |
| 2026-11-23 | Agent B3-TEST: 20 mode-change release tests + 5 pinned files (5b648f3a) | refactor | 5-10 min | 10 min | 20:11-20:21, B3-TEST |
| 2026-11-23 | Agent R-MEASURE: probe after the release batch (+ --release option, 6-block B) | run | ~8 min | 16 min | 20:12-20:28, R-MEASURE |
| 2026-11-23 | Agent B3-OUT: Map to vJoy / Logical Device / Macro / Change Mode on waits_for_end (40f977f8) | refactor | 5-10 min | ~6 min | ~20:08-20:14 (commit time), B3-OUT |
| 2026-11-23 | Lead: cherry-pick B3 (4 commits, no conflicts) -> 3fc09dda | merge | ~2 min | 1 min | 20:31-20:32, lead |
| 2026-11-23 | Agent B5-DOC: Help options_profile + Reference, glossary, maps 02/04/05/09 (b3048331) | agent fix | 3-8 min | 3 min | 20:31-20:34, B5-DOC |
| 2026-11-23 | Agent B5-OPT: Options › Profiles choice + Default profile row, ConfigGroup enabled (e0464eed) | agent fix | 5-10 min | 4 min | 20:30-20:34, B5-OPT |
| 2026-11-23 | Agent B4-CALLERS: macro plugin, input_refresh, script fixture on run/stop/toggle_macro (686ecbe4, stub-tested) | refactor | 5-10 min | 2 min | 20:33-20:35, B4-CALLERS |
| 2026-11-23 | Agent B5-AUTO: no-profile-action choice + default profile in Backend auto-load, 9 tests (10f8d9d7) | agent feature | 5-10 min | 5 min | 20:30-20:35, B5-AUTO |
| 2026-11-23 | Agent B5-REF: Reference labels/order, place_label, one natural_key, tooltips, 4 tests (90fe1121) | agent fix | 5-10 min | 5 min | 20:30-20:35, B5-REF |
| 2026-11-23 | Agent B4-KBD: Map to Keyboard sends keys directly, 4 tests + 2 pinned tests (37aed392) | agent fix | 5-10 min | 3 min | 20:33-20:36, B4-KBD |
| 2026-11-23 | Agent B5-TESTS: 5 test files on no-profile-action, 128 passed with B5-AUTO (2bc9ed57) | agent fix | 5-10 min | 6 min | 20:30-20:36, B5-TESTS |
| 2026-11-23 | Agent B5-AUTO follow-up: each missing-file notice once (5b44e07a) | agent fix | ~3 min | 2 min | 20:35-20:37, B5-AUTO |
| 2026-11-23 | Agent B4-CORE: MacroManager rebuild, 12 tests (9a26a137) | refactor | 5-10 min | 4 min | 20:33-20:37, B4-CORE |
| 2026-11-23 | Agent B4-DOC: B3 leftovers + B4 map 05/06 + Help macro (a41d0834) | agent fix | 3-8 min | 4 min | 20:34-20:38, B4-DOC |
| 2026-11-23 | Agent B4-PORT: 18 upstream macro tests ported, 8 fail on old code (35097cf6) | agent fix | 5-10 min | 7 min | 20:33-20:40, B4-PORT |
| 2026-11-23 | Lead: merge B5 (6 commits) + targeted tests 227 | merge+test | ~5 min | 3 min | 20:37-20:39, lead |
| 2026-11-23 | Agent B3-TEST2: fixture off ButtonReleaseActions, vJoy fakes read back, 4 new tests (d5633084) | refactor | 5-10 min | 8 min | 20:33-20:41, B3-TEST2 |
| 2026-11-23 | Agent B4-TESTS: 11 test files on run/stop_macro, 157+18 passed (f7927a79) | refactor | 5-10 min | 3 min | 20:42-20:45, B4-TESTS |
| 2026-11-23 | Agent MAPCHECK: today's map entries to built, names/tests/counts on 12 pages (30b71778) | agent docs | 8-10 min | 6 min | 20:47-20:53, MAPCHECK |
| 2026-11-23 | Full run B3+B4+B5 merged (5 failed: 2 release fakes, Help bold, OSC regression, journey flake) | test | ~11 min | 8 min | 20:47-20:55, lead |
| 2026-11-23 | Agent REL-FIX: release-live-mode fakes keep Logical state (82fa7757) | agent fix | 3-8 min | 1 min | 20:57-20:58, REL-FIX |
| 2026-11-23 | Agent OSC-FIX: OSC e2e race (not a regression), _run/_stop wait for the input thread (b84b068b) | agent fix | 5-10 min | 8 min | 20:57-21:05, OSC-FIX |
| 2026-11-23 | Build (PyInstaller + installer) B3+B4+B5 | build | 1-7 min | 1 min | 21:06-21:07, lead |
| 2026-11-23 | Silent install + live mode-release check x2 (INCONCLUSIVE: keyboard input lost) | live test | ~3 min | 2 min | 21:07-21:09, lead |
| 2026-11-23 | Lead: bisect with frozen builds (5727af13 ok, 3fc09dda PASS, 1f50123b PASS, 433bb71b mid-state, HEAD+off-input-thread send PASS) + restart installed | investigation | ~3 min/step | 9 min | 21:15-21:24, lead |
| 2026-11-23 | Agent KBD-FIX: key sender thread in keyboard.py, 6 tests (6b4efe87) | agent fix | 5-10 min | 5 min | 21:25-21:30, KBD-FIX |
| 2026-11-23 | Rebuild + silent install + live mode-release check x2 (PASS, PASS) + run/trace | build/test | ~3 min | 2 min | 21:31-21:33, lead |
| 2026-11-23 | CI on 140e57c0 (B3+B4+B5 + keyboard sender), run 45320393185 | ci | ~25 min | 27 min | 21:33-22:00, failed: 5 in part 3 + j11 |
| 2026-11-23 | Agent CI-PART3: ModelFactory staticMetaObject + run_start_marks fixture (50e52169); 3 unexplained | fix | ~15 min | 24 min | 22:02-22:26, CI-PART3 (1135-test slice 9 min) |
| 2026-11-23 | Agent CI-SETTINGS: settings test re-clears after writing its file, gap race test (ee332889) | agent fix | 8-10 min | 3 min | 22:26-22:29, CI-SETTINGS |
| 2026-11-23 | Agent CI-WAITS: OSC test fixture sync_bind + home thumb waits for Ready (e8184ddc) | agent fix | 8-10 min | 5 min | 22:26-22:31, CI-WAITS |
| 2026-11-23 | Agent CI-J11: per-object QMetaObject (no @Slot) reused addresses -> wrong QML property cache; @Slot on 5 page models, 10 tests (d48c98d3) | fix | 5-10 min | 49 min | 22:02-22:51, CI-J11 (bisect + load runs) |
| 2026-11-23 | Agent META-PROF: @Slot on 5 profile.py models, 10 tests (ae9e2e30) | agent fix | 5-10 min | ~2 min | 22:53-22:54, META-PROF |
| 2026-11-23 | Agent META-LIVE: @Slot on DeviceLiveState + PairLiveThrottle, 4 tests (9c9ccef0) | agent fix | 5-10 min | 3 min | 22:53-22:56, META-LIVE |
| 2026-11-23 | Agent META-DRV: @Slot on DriversModel, HidHideModel, HardwareProfile, 6 tests (b37e10f0) | agent fix | 5-10 min | 4 min | 22:53-22:57, META-DRV |
| 2026-11-23 | Agent META-DEV: @Slot on 5 device.py types, 10 tests (3598402f); found metaObject()-on-parented trap | agent fix | 5-10 min | 5 min | 22:52-22:57, META-DEV |
| 2026-11-23 | Agent META-MOD: @Slot on 3 module models, 6 tests (f92f2cc4) | agent fix | 5-10 min | 5 min | 22:53-22:58, META-MOD |
| 2026-11-23 | Agent META-SAFE: metaObject() trap — tests unparented + guard, action_model/control_windows safe reads (6550bd7c) | agent fix | 8-10 min | 13 min | 22:58-23:11, META-SAFE |
| 2026-11-23 | Full runs x2 after META-SAFE (136 failed + crash; then 1 crash in test_metaobject_safe_reads) + undo of its program changes | test/fix | ~10 min each | 9 + 9 min | 23:12-23:21, 23:26-23:35, lead |
| 2026-11-23 | Full run after undo (all green) + build + install + live check + push 2fe32018 | test/build | ~15 min | 10 min | 23:36-23:46, lead |
| 2026-11-24 | CI on 2fe32018 (B3+B4+B5 + CI fixes + QMetaObject), run 45335718065 | ci | ~25 min | 27 min | 23:46-00:13, success |
| 2026-11-24 | Live check: Map to Mouse clicks from the input thread (script tools/live_mouse_click_check.py + run) | live check | ~5 min (guess, no data) | 2 min | 04:11-04:13, lead, PASS |
| 2026-11-24 | Map line + lint + guard tests + local commit (Map to Mouse live check) | lead | ~1 min | 1 min | 04:13-04:14, lead |
| 2026-11-24 | Read the overnight trace (date line, wake-cause lines) | lead | no data | 4 min | 04:15-04:19, lead |
| 2026-11-24 | Display-off cause (powercfg, event log, code) + to-do 152-154 + local commit | lead | no data | 5 min | 04:19-04:24, lead |
| 2026-11-24 | TRAY-WARN: display notify registration warning + 3 tests (01 S176, to-do 152) | agent fix | 3-8 min | 1 min | 04:23-04:24 |
| 2026-11-24 | Read trace after user's Turn displays off now check | lead | ~1 min (guess) | 2 min | 04:25-04:27, lead |
| 2026-11-24 | SNAP-HOLD: Hold now snapshot line + rewrite on hold change + 3 tests (01 S185, to-do 153) | agent fix | 3-8 min | 3 min | 04:23-04:26 |
| 2026-11-24 | Lead review + quick tests (--changed 352, pyright) + build + silent install + live check (Hold now line) | test/build | ~20 min end to end | 6 min | 04:26-04:32, lead; install wait hung on -Wait (installer's child process), stopped |
| 2026-11-24 | Study: vJoy wake lines + profile restart during switch off (code, trace, upstream develop + v13.1) | review | no data | 6 min | 04:38-04:44, lead |
| 2026-11-24 | SSM-NORELOAD: pause Device change behavior while switching devices + 4 tests (12 S21) | agent fix | 3-8 min | 6 min incl. hold | 04:48-04:54 |
| 2026-11-24 | Lead fix (pause only for devices kept off) + test + quick tests (--changed 2459) + build + silent install | test/build | ~10 min | 7 min | 04:54-05:01, lead |
| 2026-11-24 | Read Test now trace (no restart, 2 wakes) + vJoy raw input path check (HIDCLASS Col01-03) | lead | ~2 min | 4 min | 05:10-05:14, lead |
| 2026-11-24 | Spec S42 + D-12-WAKE-VJOY-NUMBER, read-only report ID check (Col01-03 = report ids 1-3), Col case bug found | lead | ~3 min | 3 min | 08:53-08:56, lead |
| 2026-11-24 | OUT-WRITE: acquire/release/plug/unplug count as writes + 9 tests (12 S42) | agent fix | 3-8 min | 3 min | 08:55-08:57 |
| 2026-11-24 | WAKE-NAME: vJoy number/ViGEm pad in wake line, Col case fix + 16 tests (12 S42) | agent fix | 3-8 min | 6 min | 08:54-09:00 |
| 2026-11-24 | Lead: quick tests (--changed ran 6 parts, 5 min), order-dependent test fix (arrival retry leak), build + silent install + Run/trace on | test/build | ~10 min | 9 min | 09:00-09:09, lead; --changed picked nearly the whole suite |
| 2026-11-24 | SSM-RETRY: device-change retry counts as switching only when it switches a device + 3 tests (12 S21 gap) | agent fix | 3-8 min | 4 min | 09:35-09:39 |
| 2026-11-24 | Lead review + targeted tests (78) + ruff/pyright + build + silent install | test/build | ~10 min | 2 min | 09:39-09:41, lead |
| 2026-11-24 | Commit 3b5cf4b7 + push 7 commits (2fe32018..3b5cf4b7) | lead | ~2 min | 1 min | 10:15-10:16, lead; CI run 45435202801 started |
| 2026-11-24 | CI run 45435202801 (push of 7 commits) | CI | ~27 min | 27 min | 10:16-10:43; 1 failure: test_autoload_default_profile::test_settings_are_registered (leak from test_options_default_profile) |
| 2026-11-24 | CI failure: find the leak (Path("") restore -> "."), test-only fix, repro before/after | lead | ~5 min | 6 min | 10:44-10:50, lead |
| 2026-11-24 | CI run 45440926552 (d3fb6935) | CI | ~27 min | 26 min | 10:46-11:12; passed |
| 2026-11-24 | Study: 24 s freeze during display cycling (stacks, CPU, 11-20 study, upstream grep) | review | ~6 min | ~2 min | 15:49-15:50, lead; reading earlier study not redone |
| 2026-11-24 | Read tests A and B trace + Windows arrival times (S23 gap found) | lead | no data | ~2 min | 15:57-15:59, lead |
| 2026-11-24 | Study: S23 replug detection (Microsoft docs, SDL, code) | review | rough guess 10 min | ~3 min | 16:00-16:03, lead |
| 2026-11-24 | Replug listen script (A/B/state) written, self-tested, started | lead | rough guess 5 min | 1 min | 16:06-16:07, lead |
| 2026-11-24 | WATCH: device_watch.py (exact-device notification) + 14 tests (12 S23) | agent fix | 3-8 min | ~4 min | 16:09-16:13 |
| 2026-11-24 | WIRE: watch missing devices, retry on return + 15 tests (12 S23 gap) | agent fix | 3-8 min | 5 min | 16:10-16:15 |
| 2026-11-24 | Lead review + map + targeted tests (249) + ruff/pyright + build + silent install (S23 fix) | test/build | ~10 min | 4 min | 16:15-16:19, lead |
| 2026-11-24 | Live tests S23 (measure, failed list run, pass) read + reported | lead | no data | ~1 min each | 16:09, 16:21, 16:30, lead |
| 2026-11-24 | Overlay pictures on real windows (screenshots via control API + overlay script, 4 pictures) | lead | rough guess 10 min | ~2 min | 16:50-16:52, lead |
| 2026-11-24 | HELP: Help pages + glossary (Options pages, Automatic/Manual) | agent fix | 3-8 min | 3 min | 16:56-16:59 |
| 2026-11-24 | SHELL: toolbar, Tools menu, Help page links + tests + map 01/04/13 | agent fix | 3-8 min | 5 min | 16:55-17:00 |
| 2026-11-24 | OPT: Options profile pages + search + 11 tests | agent fix | 3-8 min | 6 min | 16:55-17:01 |
| 2026-11-24 | SSM-MODEL: remembered devices, device_key.py + 31 new tests + map 12 (incl. S20 follow-up) | agent fix | 3-8 min | 6 min | 16:56-17:02 |
| 2026-11-24 | OPT-TESTS: 10 old window test files moved to the Options pages; found the picker cut-off | agent fix | 3-8 min | 8 min | 16:56-17:04 |
| 2026-11-24 | SSM-UI: Devices tab, tab bar, window + e2e tests | agent fix | 3-8 min | 9 min | 16:56-17:05 |
| 2026-11-24 | OPT follow-up: vJoy picker fits on the Scripts page (100-200 %, 900 px) | agent fix | 3-8 min | 4 min | 17:04-17:08 |
| 2026-11-24 | Quick tests (--changed, 3889 tests, 6 parts) | test/build | ~5-6 min | 11 min | 17:08-17:19, 5:37 run time; all passed |
| 2026-11-24 | Gold strip + targeted tests (27) + build + silent install + live window check | test/build | ~10 min | 2 min | 17:19-17:21, lead |
| 2026-11-24 | Commit b8b714aa + push (bc385ad5, b8b714aa) | lead | ~2 min | ~2 min | 17:24-17:27, lead |
| 2026-11-24 | CI run 45509786118 (b8b714aa) | CI | ~27 min | 26 min | 17:25-17:51; passed |
| 2026-11-25 | Read the overnight trace (to-do 154, overnight wake-cause check) | lead | not quoted | ~2 min | 03:22-03:22, lead |
| 2026-11-25 | Close to-do 154, record gap SSM-API-DEVICES-BACK (page 12, README count) | lead | not quoted | ~2 min | 03:27-03:27, lead |
| 2026-11-25 | Device counts: spec, contract, log window, briefs | lead | not quoted | ~2 min | 03:39-03:41, lead |
| 2026-11-25 | Device counts DIS (SwitchRecord, 14 tests) | agent fix | 3-8 min | 2 min | 03:40-03:42 |
| 2026-11-25 | Device counts CORE (core, model, tests updated) | agent fix | 3-8 min | 3 min | 03:40-03:43 |
| 2026-11-25 | Device counts E2E (5 tests, old-code proof) | agent fix | 3-8 min | 2 min | 03:40-03:42 |
| 2026-11-25 | Device counts: lead check, map, pyright baseline | lead | ~5 min | ~2 min | 03:43-03:45, lead |
| 2026-11-25 | Quick tests (--changed, 2154 tests, 6 parts) | test/build | ~6-11 min | 4 min | 03:43-03:47; all passed |
| 2026-11-25 | Build program + installer + silent install + start | test/build | ~2 min | 3 min | 03:47-03:50, lead |
| 2026-11-25 | Queued switch-on fault: failing test, fix, 85 related tests | lead | 3-8 min | 2 min | 03:55-03:56, lead |
| 2026-11-25 | Quick tests (--changed, 2155 tests, 6 parts) | test/build | 4 min | 4 min | 03:56-04:01; all passed |
| 2026-11-25 | Build program + installer + silent install + start | test/build | ~3 min | 2 min | 04:01-04:03, lead |
| 2026-11-25 | Live test check + commit (device counts, queued switch-on) | lead | ~2 min | ~2 min | 04:05-04:05, lead |
| 2026-11-25 | Release 1.1.2 NOTES | agent docs | 3-8 min | 1 min | 04:10-04:11 |
| 2026-11-25 | Release 1.1.2 MAPCHECK (full map check) | study | 5-10 min | 4 min | 04:10-04:14 |
| 2026-11-25 | Release 1.1.2 notes edit, version, install line, checks | lead | not quoted | ~4 min | 04:11-04:15, lead |
| 2026-11-25 | CI run 45593166019 (c220fd2e) | CI | ~25 min | ~26 min | 04:15-04:42; passed |
| 2026-11-25 | Release 1.1.2 workflow 45597527409 (build + publish) | release | ~4 min | see clock | 04:42-04:46 |
| 2026-11-25 | Check stale spec test tags + 07 Esc-drag (73 tests) | review | not quoted | ~5 min | 12:24-12:27, lead; tests 1 min 52 s |
| 2026-11-25 | Spec tags, 3 statements, 2 tests, tag guard | fix + docs | 12-32 min (4 x 3-8) | ~5 min | 12:29-12:31, lead; quick tests + lint included |
| 2026-11-26 | Controller hold research (3 web searches + 1 fetch agent) + spec draft | research | not quoted | ~6 min | lead |
| 2026-11-26 | Controller hold S7b: 5 parallel agents (CA, CORE, UI, E2E, DOCS) incl. 2 follow-ups | feature | ~10 min (batch) | 8 min | 04:20-04:28 |
| 2026-11-26 | Quick tests `--changed` (3920 tests) + targeted re-runs + pyright + ruff | test | not quoted | 7 min | 04:25-04:32; 1 glossary failure fixed |
| 2026-11-26 | Build (PyInstaller + installer) + silent install + start + live window read | build/test | 1-7 min | 3 min | 04:32-04:35, lead |
| 2026-12-05 | Axis sensitivity research, plan 1/2 mock-ups (inline + 4 script pictures on request) | plan | not quoted | ~20 min over the evening | lead |
| 2026-12-05 | Axis sensitivity code analysis: 6 read-only agents (FLOW, ACTIONS, BINDUI, BUILD, CURVES, UPSTREAM) | review | 5-10 min | 7 min | 19:26-19:33 |
| 2026-12-05 | Axis Sensitivity stage 1: 5 parallel agents (PLUGIN, REGISTRY, FLOWTEST, E2E, DOCS) incl. 2 follow-ups | feature | ~10 min (batch) | 8 min | 19:39-19:47 |
| 2026-12-05 | Quick tests `--changed` (3708 tests; 5 rig-editor golden failures, also on clean HEAD) + clean-copy check | test | ~7 min | 9 min | 19:47-19:56 |
| 2026-12-05 | Build (PyInstaller + installer) + silent install + start | build | ~3 min | 3 min | 19:56-19:58, lead |
| 2026-12-05 | Sensitivity window stage 2: 6 parallel agents (SWITCH, WINMODEL, WINQML, ROWS, E2E, DOCS) + ~10 follow-ups from user answers | feature | 15-20 min (rough guess) | 22 min to first finish (20:35-20:57), follow-ups to 21:17 | 20:33-21:17 incl. 3 rounds of user questions |
| 2026-12-05 | Quick tests `--changed` (6,024 tests) twice + targeted re-runs | test | ~9 min | ~9 min each | 20:45-20:54, 21:00-21:09 |
| 2026-12-05 | Build (PyInstaller + installer) + silent install + start + log check | build | ~3 min | 3 min | 21:17-21:20, lead |
| 2026-12-06 | Sensitivity window redesign ideas + 3 mock-ups from real program crops (PIL, user asked) | mock-up | not quoted | ~8 min | 05:46-05:54, lead |
| 2026-12-06 | Sensitivity window preview mock-up with Stick/Output bars (PIL from real crops, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Sensitivity window Advanced (Response Curve) mock-up (PIL, user asked) | mock-up | not quoted | ~6 min | lead |
| 2026-12-06 | Sensitivity redesign + preview + Advanced: 5 parallel agents (MODEL x2 rounds, SHAPE, QML, E2E, DOCS x3) | feature | 15-20 min (rough guess) | 18 min (06:21-06:39) | MODEL r1 06:21-06:25, r2 06:27-06:33; SHAPE 2 min; E2E 4 min; QML 11 min; DOCS 06:28-06:39 |
| 2026-12-06 | Quick tests `--changed` (only the 5 old rig-editor golden failures) | test | ~9 min | 9 min | 06:39-06:48 |
| 2026-12-06 | Build (PyInstaller + installer), in parallel with quick tests, + silent install + start | build | ~3 min | 3 min build (06:39-06:41), install 06:46 | lead |
| 2026-12-06 | CURVEFIX: Response Curve editor drawn offset in the Sensitivity window (real-editor test + Layout size fix) | agent fix | ~15 min (agent fix) | 5 min | 06:48-06:53 |
| 2026-12-06 | Live dot in the Response Curve editor + Deadzone rows mock-ups on the user screenshot (PIL, user asked) | mock-up | not quoted | ~4 min | lead |
| 2026-12-06 | One-chart layout mock-ups (Basic + Advanced) from the user screenshot (PIL, user asked) | mock-up | ~5 min (quoted, mock-up rows) | ~6 min | lead |
| 2026-12-06 | No-tabs layout mock-up (Precision mode row + Edit choice) (PIL, user asked) | mock-up | ~5 min (quoted) | ~4 min | lead |
| 2026-12-06 | Quick tests `--changed --parts 10` (trial vs 6 parts): 11 failed = 5 old rig-editor golden + 5 search-window load flakes (pass alone) + 1 real (test_leaks counts the new live-feed QTimer) | test | ~9 min | 9:12 (552 s, 6 parts was ~9 min: no gain; parts 5:17-7:38) | 07:27-07:36 |
| 2026-12-06 | Toggle on/off mock-ups (window, Condition menu, binding row) (PIL, user asked) | mock-up | not quoted | ~4 min | lead |
| 2026-12-06 | Hold/Toggle + notes-as-tooltips mock-up (PIL, user asked) | mock-up | not quoted | ~4 min | lead |
| 2026-12-06 | Apply-row + Save tooltip mock-up (PIL, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Aligned choice columns mock-up (PIL, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Control style + unlabelled Normal/Precision row mock-up (PIL, user asked) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Normal/Precision label mock-up (PIL, user asked) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Curvature range diagrams (mirrored -100..+100 vs today) (PIL, user asked) | mock-up | not quoted | ~4 min | lead |
| 2026-12-06 | Final combined mock-ups, Basic + Advanced (PIL, user asked) | mock-up | not quoted | ~4 min | lead |
| 2026-12-06 | Output-now tooltip mock-up (PIL, user asked) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Key-below-table + fitted window mock-up (PIL, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Output now heading styles mock-up (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Final window (all 14 items) + Delete question mock-ups (PIL, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Remove wording mock-ups (question + final window) (PIL, user asked) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Round 4 gripe list (14 items): 6 agents (MATH/MODEL/WINQML Opus, WORDS/E2E/DOCS Sonnet) + DOCS tag follow-up | feature | 20-25 min (rough guess) | 13 min (08:24-08:37) | WORDS <1, MATH 2, MODEL 3, E2E 2, DOCS 6+1, WINQML 10 |
| 2026-12-06 | Build + installer + silent install + start (before quick tests, user asked) | build | ~3 min | 2 min | 08:36-08:38 |
| 2026-12-06 | Right-click menu + Undo/Redo mock-ups (PIL, user asked) | mock-up | not quoted | ~5 min | lead |
| 2026-12-06 | Quick tests `--changed` round 4 (3,658 tests; only the 5 old rig-editor golden failures) | test | ~9 min | ~7 min (parts 4:02-6:49) | 08:38-08:45 |
| 2026-12-06 | Round 5 Undo/Redo + right-click menu: 5 agents (MODEL/RCEDIT/WINQML Opus, E2E/DOCS Sonnet) + DOCS tag follow-up | feature | ~20 min (rough guess) | 10 min (08:47-08:57) | MODEL 3, E2E 5, RCEDIT 6, DOCS 6+1, WINQML 9 |
| 2026-12-06 | Build + installer + silent install + start (final quick tests held by the user) | build | ~3 min | 2 min | 08:57-08:59 |
| 2026-12-06 | Gripe list 2 mock-up (bars right, Save tooltip) from user screenshot (PIL) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Output-now-below-chart mock-up (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Readouts-below-chart mock-up (PIL) | mock-up | not quoted | ~3 min | lead |
| 2026-12-06 | Chart-centred mock-up (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Table-centred mock-up (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Apply-row two-lines mock-up (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Round 6 gripe list 2 + fit-on-open bug: WINQML Opus 18 min (traced saved-size cause), MODEL Sonnet <1, DOCS Sonnet 5+1 | feature | ~20 min (rough guess) | 18 min (09:19-09:37) | lead |
| 2026-12-06 | Build + installer + silent install + start (final quick tests held) | build | ~3 min | 2 min | 09:37-09:39 |
| 2026-12-06 | Gripe list 3 mock-up (greyed not hidden) from user screenshot (PIL) | mock-up | ~5 min (quoted) | ~3 min | lead |
| 2026-12-06 | Gentle at None/Center/Start/End mock-ups (PIL) | mock-up | ~5 min (quoted) | ~4 min | lead |
| 2026-12-06 | Full window mock-up for gripe list 3 (PIL) | mock-up | not quoted | ~2 min | lead |
| 2026-12-06 | Round 7 gripe list 3: WINQML Opus 12 min, MODEL Sonnet 2 min, DOCS Sonnet ~12+1 min, lead pyright fix | feature | ~20 min (rough guess) | 12 min (09:57-10:09) | lead |
| 2026-12-06 | Build + installer + silent install + start (final quick tests held) | build | ~3 min | 2 min | 10:10-10:12 |
| 2026-12-06 | Reserved-room Basic/Advanced mock-ups (PIL) | mock-up | ~5 min (quoted) | ~5 min | lead |
| 2026-12-06 | X/Y-left mock-ups (PIL) | mock-up | ~5 min (quoted) | ~4 min | lead |
| 2026-12-06 | Chosen point + greyed Advanced parts mock-ups (PIL) | mock-up | ~5 min (quoted) | ~6 min | lead |
| 2026-12-06 | Point-box history + Chosen Point full-window mock-ups (PIL) | mock-up | not quoted | ~6 min | lead |
| 2026-12-06 | Round 8 nothing-moves Basic/Advanced: RCEDIT Opus 3+1, MODEL Sonnet 4, WINQML Opus 10, DOCS Sonnet 12 min | feature | ~20-25 min (rough guess) | 12 min (10:46-10:58) | lead |
| 2026-12-06 | Build + installer + silent install + start (final quick tests held) | build | ~3 min | 2 min | 10:57-10:59 |
| 2026-12-06 | Gripe 4: Bezier wiggle cause + all curve-type changes measured, unresponsive-window log check | research | not quoted | ~8 min (12:57-13:05) | lead |
| 2026-12-06 | Freeze hunt: REPRO-WIN Opus ~6 min (13:07-13:13), REPRO-EDIT Sonnet 1 min (13:07-13:08), AUDIT-QML Opus 4 min (13:07-13:11), read-only | research | 5-10 min (review/read-only) | 6 min first pass | lead |
| 2026-12-06 | REPRO-WIN fuzz (Advanced actions x Basic, 86 runs) found Bezier end-point X-box crash | research | ~10 min | 11 min total (13:07-13:18) | Opus |
| 2026-12-06 | Curve fixes + tracing: RCEDIT Opus 7, MODEL Sonnet 4, ERRLOG Opus 5, E2E Sonnet 6, DOCS Sonnet 3 min | feature | ~10 min (batch) | 7 min (13:17-13:24) | lead |
| 2026-12-06 | Lead: placeholders, map fixes, guard tests | lead | — | 3 min (13:24-13:27) | lead |
| 2026-12-06 | Build + installer + silent install + start | build | ~2 min | 2 min | 13:26-13:28 |
| 2026-12-06 | Remove press-watching layer: RCQML Opus 5, E2E Sonnet 5 min; lead fixed fake model + _root delegate warning | fix | 3-8 min | 5 min (13:42-13:47) + lead 3 min | lead |
| 2026-12-06 | Build + installer + silent install + start | build | ~2 min | 2 min | 13:48-13:50 |
| 2026-12-06 | Round 3 fixes: DRAG2 Opus 14 min (13:53-14:07, over 3-8 est: repro attempts), TRACECHK Opus 3 min (no code fault), QTLOG Opus 3 min (frozen ucrtbase copy) | fix | 3-8 min each | 3-14 min | lead |
| 2026-12-06 | Default shape per type: DEFSHAPE Sonnet 1 min, DOCS Sonnet 3 min (14:08-14:11); lead e2e test updates + tags 3 min | feature | ~10 min | 6 min | lead |
| 2026-12-06 | Build + installer + silent install + start | build | ~2 min | 2 min | 14:12-14:14 |
| 2026-12-06 | Round 3 grab + reset: RCGRAB Opus 6, WINRESET Sonnet 6, E2E Sonnet 4, DOCS Sonnet 4 min (14:20-14:26); targeted run of 5 files | feature | ~10 min | 6 min + run | lead |
| 2026-12-06 | Round 4: RCEND Opus 12 min (14:29-14:41, over 5-10: cause hunt, not reproduced), E2E Sonnet 9, DOCS Sonnet 2 min | feature | 5-10 min | 12 min | lead |
| 2026-12-06 | Build (14:42-14:43) + silent install + start (14:46) | build | ~2 min | 2 min | lead |
| 2026-12-06 | Round 5 hints + kept edits: RCHINT Sonnet 6, KEEPRC Opus 5, KEEPWIN Opus 8, E2E Sonnet 11, DOCS Sonnet 5 min (14:58-15:09) | feature | ~10 min | 11 min | lead |
| 2026-12-06 | Targeted run (9 files, 6 parts) + build + install | test+build | ~5 min | 5 min (15:09-15:14) | 1 setup timeout under load, passes alone |
| 2026-12-06 | Round 6 Curvature lit: CURVLIT Sonnet 3, DOCS Sonnet 2 min (15:22-15:25); lead stale tag fixes | fix | 3-8 min | 3 min + lead 2 | lead |
| 2026-12-06 | Build + install + start (one copy) | build | ~2 min | 2 min | 15:25-15:27 |
| 2026-12-06 | Release prep: NOTES Sonnet <1, MAPCHK Sonnet 5 min; quick tests --changed 7 min (6 fails: 5 known golden + proc_tree fixed); commit + push | release | ~15 min | 12 min (15:34-15:46) | lead |
| 2026-12-06 | CI on push adc005ce | ci | ~25 min | 33 min (15:46-16:19) | failure: 6 tests (factory guard, matrix x3, clamp, ssm timing) |
| 2026-12-06 | CI fixes: FACT Sonnet 1, MATRIX Haiku <1, CLAMP Haiku <1, SSMFLAKE Sonnet <1 min (16:20-16:21); targeted run 5 files | fix | 3-8 min | 1 min + run 1 min | lead |
| 2026-12-06 | CI on push 7f7e193c | ci | ~33 min | 26 min (16:22-16:48) | failure: 1 test (trace Window row left ticked by an earlier test) |
| 2026-12-06 | CI on push 71e41607 | ci | ~30 min | 22 min (16:48-17:10) | failure: 5 test_search_window (smoke script stopped partway: KeyError nothing/columns/guid/logical; no Search code changed since 1.1.2) -> rerun failed job |
| 2026-12-06 | CI re-run of failed job (71e41607) | ci | ~25 min | 30 min (17:11-17:41) | success; Search tests passed |
| 2026-12-06 | Release workflow 1.1.3 (build + publish) | release | ~5 min | 5 min (17:41-17:46) | published |
| 2026-12-06 | Local replay of CI (seed 13784, part limit 2400 s) + to-do 158 | test | ~20 min | ~20 min | after the release; 5 known golden failures + 1 order-dependent e2e |
| 2026-12-11 | Planning answer: Sensitivity from the card + disconnected cards (spec, upstream, questions) | lead | not quoted | ~5 min | 2026-12-08, lead |
| 2026-12-11 | Docs check: guard tests + map line-count script | lead | not quoted | ~4 min | 03:43-03:47 (guards 2 min 16 s) |
| 2026-12-11 | Plan file, to-do renumber (156-158) and 159-160, plans README | lead | ~3 min | ~3 min | 03:47-03:53 incl. log window |
| 2026-12-11 | Map audit: 9 parallel agents (MAP01, 02, 03, 05, 06, 0408, 0710, 091213, HELP) + 2 follow-ups | review | 5-10 min (review, parallel) | 4 min (03:51-03:55) | every agent 2-3 min; Opus on 01/03/05/06, Sonnet the rest |
| 2026-12-11 | README counts + audit note (lead) | docs | ~3 min | ~2 min | 03:55-03:57 |
| 2026-12-11 | Build + installer (not installed: user asked why, docs-only batch) | build | ~2 min | 3 min (03:59-04:02) | lead; not needed for a docs/Help-text batch |
| 2026-12-11 | Documents index: 2 parallel agents (INDEX claude/README.md + links, GUARD test) | docs | 3-8 min (agent docs) | 1 min (04:05-04:06) | lead check + guard run 04:06-04:08 |
| 2026-12-11 | Repo tidy: merge + delete feature/steam-controller, remove 43 worktrees and 44 local branches (all work already in main) | lead | not quoted | ~5 min | 04:07-04:12 |
| 2026-12-11 | To-do audit: 6 Opus agents (TODO-A..F, verdict + proof per item) + GUARD2 test | review | 10-15 min (review, parallel, proof per item) | 5 min (04:17-04:22) | 187 entries; TODO-F ran 3 targeted tests |
| 2026-12-11 | To-do audit: lead proof check (13 valid + sample), rebuild todo.md (36 kept), map lines, archive | lead | ~10 min | 2 min (04:22-04:24) | one proof's line numbers corrected (item 55) |
| 2026-12-11 | Map gap audit: 10 Opus agents (GAP01..GAP12), 201 open gaps, verdict + proof each, + 9 follow-ups | review | 5-10 min (review, parallel) | 8 min (04:28-04:36) incl. follow-ups | first reports 2-5 min each |
| 2026-12-11 | CI 48759917639 (push 7b68107d) | ci | ~25 min | 29 min (04:03-04:32) | failure: 33 failed + 22 errors, all test_sensitivity_window_e2e (controller_activity is_virtual on stand-in devices), order-dependent |
| 2026-12-11 | CI failure hunt: leak probe over 59 unit-3 files in CI order | test | 5-8 min (rough guess) | 5 min (04:34-04:39) | named test_snapshot_hold_now as the test leaving the tracker attached |
| 2026-12-11 | Tracker isolation fix (test/isolation.py, conftest fixture, guard test 3) | fix | 3-8 min (agent fix) | 3 min (05:06-05:09) | lead |
| 2026-12-11 | Replay of CI run (seed 43112, --parts 3) with the fix | test | 20-30 min | 20 min (05:07-05:27) | only the 5 known golden failures (to-do 156) |
| 2026-12-11 | CI 48773293501 (push 23a1a322: index, Steam/grok, to-do audit, gap audit, tracker fix) | ci | ~25 min | 24 min (05:27-05:51) | success |
| 2026-12-11 | Rust port gap study (10 read-only agents, RP-*) | research | 5-10 min | 5 min | 09:52-09:57 (shell clock); combined report by the lead ~5 min |
| 2026-12-11 | Rust prep B1-DOCS: spec 01/04/05/06/07/13, map, Help (plugins dropped, OT removed, test API) | docs | 3-8 min | 3 min | 10:20-10:23 |
| 2026-12-11 | Rust prep B3-STORES: golden corpus for settings, modules, History, Library, packs, 26 tests | feature (test-only) | 3-8 min | 5 min | 10:20-10:25 |
| 2026-12-11 | Rust prep B1-OT: remove one-time code OT-2, OT-2b, OT-6, OT-7 | fix | 3-8 min | 7 min | 10:19-10:26; its --changed run selected the whole suite and was stopped |
| 2026-12-11 | Rust prep B2-API: test-only control API commands (fake drivers, fake clock), 27 tests | feature | 3-8 min (check in at 15) | 13 min | 10:20-10:33; waited on another agent's run |
| 2026-12-11 | Rust prep B3-PROFILE: golden profile corpus, compare.py, 13 tests | feature (test-only) | 3-8 min | 15 min | 10:20-10:35; working out how to build every action |
| 2026-12-11 | Rust prep B1-PLUGINS: drop user action plugins | fix | 3-8 min | 16 min | 10:20-10:36; ~10 min of it an accidental whole-suite --changed run |
| 2026-12-11 | Full run after Rust prep batch (3 parts stopped at the 10-min part limit; 41 failed, 23 on rerun) | test | ~7 min (old rule, wrongly quoted) | 10 min | 10:38-10:48, lead |
| 2026-12-11 | FIX-TESTMODE: lead's leak diagnosis checked and found wrong; no change | fix | 3-8 min | 1 min | 10:49-10:50 |
| 2026-12-11 | FIX-OLDPHOTO: 18 picture/history/store tests moved to the picture layout | fix (test-only) | 3-8 min | 9 min | 10:49-10:58 |
| 2026-12-11 | Full run #2 (part limit 2400; 8 failed: 5 known goldens, 2 load flakes, 1 old-photo sample fixed by lead) | test | 8-10 min | 11 min | 10:57-11:08, lead |
| 2026-12-11 | Build + silent install + live check (clean start, old setting removed, test calls refused, Run start/stop) | build | ~3 min | 3 min | 11:09-11:12, lead |
| 2026-12-11 | Stage B follow-ups: CI on rust-port, test mode opens control, S12 wording | lead fix | 3-8 min | 9 min | 12:25-12:28 |
| 2026-12-11 | T-CLOCK: Run timers follow the fake clock (threads.py, test_api.py) | refactor | 5-10 min | 5 min | 12:30-12:35 |
| 2026-12-11 | Toolchain install: Rust (rustup), MSVC check (already there), Qt 6.11.2 msvc2022_64 (direct archives) | install | rough guess 15-40 min | 5 min | 12:33-12:38; aqtinstall 3.3.0 cannot read Qt 6.11 new folder layout |
| 2026-12-11 | T-SUITE: behaviour suite pilot (22 tests, harness) | agent feature | 3-8 min | 18 min | 12:30-12:48; harness work runs over the feature quote |
| 2026-12-11 | D-PROCESS: stage D process proposal | read-only study | 5-10 min | 2 min | 12:40-12:42 |
| 2026-12-11 | E-PIPE: stage E pipe protocol proposal | read-only study | 5-10 min | 4 min | 12:40-12:44 |
| 2026-12-11 | Program build + installer | build | ~3 min | 2 min | 12:44-12:46 |
| 2026-12-11 | C-SPIKE: stage C PySide6 + cxx-qt one-process spike (36 checks pass) | spike | rough guess 30-60 min | 11 min | 12:40-12:51; first cargo build 63 s, rebuild 6 s |
| 2026-12-11 | Quick tests (--changed; threads.py change picked ~6,900 tests) | test | ~3 min | 10 min | 12:40-12:50; 5 known rig_editor_golden failures only (to-do 156) |
| 2026-12-11 | F-STOP: audio player stop under fake clock | agent fix | 3-8 min | 1 min | 12:50-12:51 |
| 2026-12-11 | B-UNTIMED: 5 untimed behaviour files (19 tests) | agent feature | 3-8 min | 3 min | 12:49-12:52 |
| 2026-12-11 | B-TIMED: timed behaviour files (18 pass, 27 macro xfail) | agent feature | 3-8 min | 7 min | 12:49-12:56 |
| 2026-12-11 | F-ABI: golden driver layouts (9 structs, 53 functions, 2 callbacks) | agent feature | 3-8 min | 2 min | 12:55-12:57 |
| 2026-12-11 | G-SURFACE: golden script interface (script_api.json) | agent feature | 3-8 min | 4 min | 12:55-12:59 |
| 2026-12-11 | A-VJOY: 4 new behaviour files (44 tests) | agent feature | 3-8 min | 4 min | 12:54-12:58 |
| 2026-12-11 | H-ORDER: stage H screen order proposal | read-only study | 5-10 min | 4 min | 12:55-12:59 |
| 2026-12-11 | D-STD: Rust standards in AGENTS.md | agent docs | 3-8 min | 1 min | 13:00-13:01 |
| 2026-12-11 | T-GAPS: test mode skips second-copy check, OSC off | agent fix | 3-8 min | 4 min | 13:00-13:04 |
| 2026-12-11 | M-CLOCK: macro waits on the fake clock, settle on send_input | refactor | 5-10 min | 9 min | 12:56-13:05 |
| 2026-12-11 | T-GAPS follow-up: test.reset rests stick, fake vJoy 8 axes | agent fix | 3-8 min | 1 min | 13:06-13:07 |
| 2026-12-11 | P-CTL: control API + gremlin-ctl on pipe_wire, state paused | agent feature | rough guess 20-40 min | 8 min | 13:00-13:08 |
| 2026-12-11 | P-WIRE: gremlin/pipe_wire.py + 34 tests + golden handshake | agent feature | rough guess 20-40 min | 9 min | 12:59-13:08 |
| 2026-12-11 | D-BUILD: native/ workspace (7 crates), guards, Rust part, CI rust job, map page 14 | agent feature | 3-8 min | 9 min | 13:00-13:09 |
| 2026-12-11 | P-HELPER: Device Helper on pipe_wire, pickle gone | agent feature | rough guess 20-40 min | 9 min | 13:00-13:09 |
| 2026-12-11 | A-OTHER: Xbox, mouse, change-mode behaviour tests | agent feature | 3-8 min | 13 min | 12:55-13:08 |
| 2026-12-11 | A-MORE: logical device, load profile, description behaviour tests | agent feature | 3-8 min | 4 min | 13:06-13:10 |
| 2026-12-11 | MM-FIX: mouse motion loop wakes on stop under fake clock | agent fix | 3-8 min | 1 min | 13:10-13:11 |
| 2026-12-11 | V-FIX: fake ViGEm success code, Xbox behaviour tests on | agent fix | 3-8 min | 1 min | 13:10-13:11 |
| 2026-12-11 | F-SPLIT: core-to-UI import split plan | read-only study | 5-10 min | 5 min | 13:06-13:11 |
| 2026-12-11 | Build + installer + silent install + live test (pipe v2, helper, endpoint ACL) | build | ~3 min | 3 min | 13:12-13:15 |
| 2026-12-11 | E-CORE: Rust threads, clock (virtual), log, panic hook, errors (28 tests) | agent feature | rough guess 20-40 min | 6 min | 13:09-13:15 |
| 2026-12-11 | E-WIRE: Rust gremlin-pipe twin (core::wire, os_win::pipe), golden + interop both ways | agent feature | rough guess 20-40 min | 10 min | 13:09-13:19 |
| 2026-12-11 | Quick tests (--changed, 8,200 tests + behaviour + rust), fixes for 3 | test | ~10 min | 10 min + 6 min fixes | 13:12-13:28; 5 known rig_editor_golden only |
| 2026-12-11 | B-TIDY: remove redundant behaviour workarounds | agent fix | 3-8 min | 1 min | 13:25-13:26 |
| 2026-12-11 | R-HOUSE: Rust licences, app panic hook, pipe DACL readback, partial-frame test | agent fix | 3-8 min | 1 min | 13:25-13:26 |
| 2026-12-11 | W-GUARD: guard test against core-to-UI imports (allow-list 59 pairs) | agent feature | 3-8 min | 1 min | 13:34-13:35 |
| 2026-12-11 | W-NAMES: S3 shown_name to device_aliases, S15 OSC label inversion | refactor | 10-20 min | 2 min | 13:34-13:35 (test runs; started ~13:31) |
| 2026-12-11 | W-SUMMARY: S2 binding_summary split | refactor | 5-10 min | ~10 min | ~13:28-13:38 |
| 2026-12-11 | W-TESTER: S8 trace_targets, S14 Qt objects out of core | refactor | 10-20 min | ~8 min | ~13:30-13:38 |
| 2026-12-11 | W-LOG: S1 activity_log, S6 log_level, S5 window_state, S7 write_failure | refactor | 20-40 min | ~10 min | ~13:30-13:40 (no clock logged) |
| 2026-12-11 | W-MAP: map entries for wave 1 splits | agent docs | 5-10 min | 1 min | 13:40-13:41 |
| 2026-12-11 | W-PAIR: S4 pairing to core | refactor | 5-10 min | 8 min | 13:35-13:43 |
| 2026-12-11 | W-OPTS: S12 settings_layout, S11 control API registrars | refactor | 10-20 min | 25 min | 13:40-14:05 |
| 2026-12-11 | W-HIDE: S9 hidhide_setup to core | refactor | rough guess 20-30 min | ~15 min | ~13:40-13:55 |
| 2026-12-11 | W-MAP2: map entries for wave 2 splits | agent docs | 5-10 min | ~5 min | ~13:51-13:56 |
| 2026-12-11 | CI run 48857844135 on b167d75b (first on rust-port): failed (cargo-deny Linux-only; DACL alias LA; OSC; metaobject) | ci | ~25 min | 27 min | 13:24-13:51 |
| 2026-12-11 | CF-DACL: SID comparison by value in pipe DACL tests | agent fix | 3-8 min | 1 min | 13:52-13:53 |
| 2026-12-11 | R-FINGER: Rust fingerprint recipes (5 golden values) | agent feature | 3-8 min | 4 min | 13:50-13:54 |
| 2026-12-11 | cargo install cargo-deny + first local deny check | install | ~5 min | ~5 min | 13:55-14:00 |
| 2026-12-11 | R-DRIVERS: Rust driver structs, declarations, loaders (golden ABI) | agent feature | rough guess 20-40 min | 5 min | 13:49-13:54 |
| 2026-12-11 | R-SID: Rust canonical_sid, DACL tests by SID value | agent fix | 3-8 min | 2 min | 13:53-13:55 |
| 2026-12-11 | CF-OSC: OSC runtime leak from a test (test_test_mode_start) | agent fix | ~20 min | 3 min | 13:52-13:55 |
| 2026-12-11 | R-DENY: chrono to time, deny wildcard paths; cargo deny passes | agent fix | 3-8 min | 1 min | 13:55-13:56 |
| 2026-12-11 | W-MAP3: page 14 entries (drivers, fingerprints, SID) | agent docs | 3-8 min | 1 min | 14:01-14:02 |
| 2026-12-11 | R-INPUT: Rust input thread (15 tests) | agent feature | rough guess 20-40 min | 5 min | 14:01-14:06 |
| 2026-12-11 | R-PROFILE: Rust profile XML read/write, golden same-meaning (15 tests) | agent feature | rough guess 20-40 min | 5 min | 14:02-14:07 |
| 2026-12-11 | R-FAKES: Rust driver traits, dill callback queue, fakes (18 tests) | agent feature | 5-10 min (Rust rule) | 7 min | 14:01-14:08 |
| 2026-12-11 | A-MODELS: S16 part 1 (action_models registry, profile_switch, 2 actions, contract) | agent feature | rough guess 30-60 min | 21 min | 13:49-14:10 |
| 2026-12-11 | R-ERR: GremlinError Timeout/NotRunning in input thread | Rust port agent | 5-10 min | 1 min | 14:12-14:13 |
| 2026-12-11 | M-B: S16 group B (10 action models) | stage F Python split | 10-25 min | 4 min | 14:11-14:15 |
| 2026-12-11 | W-MAP4: map entries S13, S16 part 1, Rust input/profile/fakes | agent docs | 5-10 min | 2 min | 14:12-14:14 |
| 2026-12-11 | M-A: S16 group A (10 action models) | stage F Python split | 10-25 min | 4 min | 14:11-14:15 |
| 2026-12-11 | M-C: S16 group C (3 actions + axis_pair split) | stage F Python split | 10-25 min | 5 min | 14:11-14:16 |
| 2026-12-11 | CF-META: test-order leaks (HardwareProfile hook, input cache) | agent fix | ~20 min | 29 min | 13:52-14:21 |
| 2026-12-11 | W-HIST: S10 history_restore to core, apply-now registry | stage F Python split | 10-25 min | 9 min | 14:12-14:21 |
| 2026-12-11 | M-D2: S16 Response Curve + Macro editors split, fallback removed | agent feature | rough guess 30-60 min | 10 min | 14:12-14:22 |
| 2026-12-11 | M-D1: S16 Condition editor split, plain run-time data | agent feature | rough guess 30-60 min | 15 min | 14:11-14:26 |
| 2026-12-11 | W-MAP5: final map pass for stage F | agent docs | 5-10 min | 1 min | 14:27-14:28 |
| 2026-12-11 | Quick tests (--changed, ~8,300 tests + behaviour + rust) for stage F batch | test | ~10 min | 9 min | 14:27-14:36; 5 known rig_editor_golden only |
| 2026-12-11 | Lint fixes + baseline update (moved errors) + build/install/live test | build | ~10 min | 8 min | 14:36-14:44 |
| 2026-12-11 | R-MATH: Rust axis math vs Python golden vectors | Rust port agent | 5-10 min | 2 min | 14:42-14:44 |
| 2026-12-11 | G-EMBED: PyO3 script host, gremlin stubs, isolated sys.path | Rust port agent | 5-10 min | 7 min | 14:42-14:49 |
| 2026-12-11 | R-WIRING: Rust event + wiring contract (29 tests), action contract doc | Rust port agent | 5-10 min | 9 min | 14:42-14:51 |
| 2026-12-11 | R-ACT-MODES: Rust Description, Change Mode, Pause/Resume (15 tests) | Rust port agent | 5-10 min | ~2 min | 14:52-14:53 (clock as read) |
| 2026-12-11 | R-OUTCTX: Rust output context, RunScope timers, ActionContext | Rust port agent | 5-10 min | 7 min | 14:51-14:58 |
| 2026-12-11 | R-FIX: actions on new signature, ReleaseTemporary, LD sends run at once | Rust port agent | 5-10 min | 5 min | 14:59-15:04 |
| 2026-12-11 | CI run 48871486956 on a3d6a242: failed (deny manifest-path; 2 tests: toggle macro order, helper replug) | ci | ~25 min | 30 min | 14:41-15:11 |
| 2026-12-11 | CF2-REPLUG: journal save retries os.replace while a reader holds the file | agent fix | 3-8 min | 2 min | 15:12-15:14 |
| 2026-12-11 | CF2-MACRO: settle race in test mode (is_waiting), restart tests per S147 | agent fix | 3-8 min | 5 min | 15:12-15:17 |
| 2026-12-11 | Quick tests (--changed) after CF2 fixes | test | ~10 min | 5 min | 15:18-15:23; 1 order failure + 5 known |
| 2026-12-11 | CF3-OSCREC: OSC macro record test loads the actions itself | agent fix | 3-8 min | 7 min | 15:23-15:30 |
| 2026-12-11 | Build/install/live test, page 14 entries, commit e72ac15a, push | build | ~10 min | 10 min | 15:23-15:33 |
| 2026-12-11 | P-HOST: Rust Play Sound, TTS, Send OSC, Run Command + host traits (22 tests) | Rust port agent | 5-10 min | ~5 min (15:33-15:38) | start time approximate |
| 2026-12-11 | P-OUT: Rust Map to vJoy/Keyboard/Mouse/Xbox (62 tests) | Rust port agent | 5-10 min | 7 min | 15:33-15:40 |
| 2026-12-11 | P-AXIS: Rust Response Curve (+Bezier), Sensitivity, Dual Deadzone, Merge, Split, Axis Delta | Rust port agent | 5-10 min | 7 min | 15:33-15:40 |
| 2026-12-11 | P-TIMED: Rust Tempo, Double Tap, Smart Toggle, Chain (38 tests) | Rust port agent | rough guess 15-30 min | 8 min | 15:33-15:41 |
| 2026-12-11 | Q-NAN: pipe_wire refuses NaN/Infinity both ways | agent fix | 3-8 min | 1 min | 15:41-15:42 |
| 2026-12-11 | Q-VJHIST: vJoy history in read_outputs, restart-count test on, fake pad slot | agent fix | 3-8 min | 2 min | 15:42-15:44 |
| 2026-12-11 | I-PLAN: stage I packaging proposal | read-only study | 5-10 min | 3 min | 15:42-15:45 |
| 2026-12-11 | R-KBHOOK: Rust keyboard/mouse hooks (8 tests) | Rust port agent | 5-10 min | 5 min | 15:43-15:48 |
| 2026-12-11 | R-HIDHIDE: Rust HidHide control-device wrapper (12 tests) | Rust port agent | 5-10 min | 5 min | 15:43-15:48 |
| 2026-12-11 | R-SENDINPUT: Rust SendInput records, key sender thread, mouse (9 tests) | Rust port agent | 5-10 min | ~5 min | ends 15:47 |
| 2026-12-11 | W-MAP6: page 14 entries for 4 port groups | agent docs | 3-8 min | 2 min | 15:46-15:48 |
| 2026-12-11 | G2: Rust script variable classes + vjoy/joy/keyboard proxies | Rust port agent | 5-10 min | 5 min | 15:43-15:48 |
| 2026-12-11 | P-CONT: Rust Condition, Reference, Load Profile, Map to LD, Hat Buttons + InputState | agent feature | rough guess 15-30 min | 15 min | 15:33-15:48 |
| 2026-12-11 | R-STORES: Rust stores read/write to golden meaning (21 tests) | Rust port agent | 5-10 min | 2 min | 15:47-15:49 |
| 2026-12-11 | P-MACRO: Rust Macro (state machine on Run timers, 37 tests) | agent feature | rough guess 15-30 min | 16 min | 15:33-15:49 |
| 2026-12-11 | R-REGTEST: register_all covers every Python action tag | agent fix | 3-8 min | 1 min | 15:49-15:50 |
| 2026-12-11 | R-CONFIG: Rust settings file (17 tests, golden byte round trip) | Rust port agent | 5-10 min | 3 min | 15:47-15:50 |
| 2026-12-11 | R-OSC: Rust OSC encode/decode + patterns vs golden vectors | Rust port agent | 5-10 min | 4 min | 15:46-15:50 |
| 2026-12-11 | H0: Rust UI crate (cxx-qt, feature qt), Qt guard, C++ shim, Python smoke 14/14 | Rust port agent | 5-10 min | 10 min | 15:42-15:52 |
| 2026-12-11 | R-CONTROL: Rust control call layer vs 80 golden answers | Rust port agent | 5-10 min | 3 min | 15:48-15:51 |
| 2026-12-11 | W-MAP7: page 14 entries (P-CONT, G2, stores, HidHide, SendInput, hooks) | agent docs | 3-8 min | 2 min | 15:50-15:52 |
| 2026-12-11 | W-MAP8: page 14 (ui, ui_shim, control, config, osc, macro) | agent docs | 3-8 min | 2 min | 15:53-15:55 |
| 2026-12-11 | T-LEAKGUARD: suite-wide leak guard + 6 leaking tests fixed (one full unit run) | agent fix | rough guess 15-30 min | 21 min | 15:44-16:05 |
| 2026-12-11 | R-ZIP: Rust Device Pack zip + History snapshots (zip, flate2, base64) | Rust port agent | 5-10 min | 2 min | 15:53-15:55 |
| 2026-12-11 | R-OSCNET: Rust OSC UDP listener and sender (6 loopback tests) | Rust port agent | 5-10 min | 3 min | 15:55-15:58 |
| 2026-12-11 | CI run 48880097696 on e72ac15a: GREEN (both jobs) | ci | ~25 min | 26 min | 15:32-15:58 |
| 2026-12-11 | W-MAP9: map R-ZIP and the leak guard | agent docs | 3-8 min | 1 min | 15:58-15:59 |
| 2026-12-11 | R-HIDLIST: Rust HID device list, driver_version, session blacklist | Rust port agent | 5-10 min | 5 min | 15:55-16:00 |
| 2026-12-11 | C-TYPE: S164 loaded actions take their binding type (Python), Rust tests ready | agent fix | 3-8 min | 7 min | 15:54-16:01 |
| 2026-12-11 | R-CORE2: core clock/properties/mode watches/shared slot/ControlId/ModeSequence + actions | agent feature | rough guess 20-40 min | 13 min | 15:49-16:02 |
| 2026-12-11 | W-MAP10: map OSC net + HID list | agent docs | 3-8 min | 2 min | 16:01-16:03 |
| 2026-12-11 | R-BEHAV: Rust BuildContext behaviour, Condition S164 tests on | Rust port agent | 5-10 min | ~2-5 min | 16:02-16:03 (clock as read) |
| 2026-12-11 | R-OSCNET2: OSC allow-list, port-holder text, settings from module file | Rust port agent | 5-10 min | 4 min | 16:01-16:05 |
| 2026-12-11 | G3: Rust script keyboard/periodic, mode requests, clock+macro modules, 5 s limit, saved values | Rust port agent | 5-10 min | 7 min | 15:58-16:05 |
| 2026-12-11 | W-MAP11: map S164, R-CORE2, R-BEHAV | agent docs | 3-8 min | ~6 min | 16:00-16:06 |
| 2026-12-11 | R-TRACE: Rust trace log, categories, line formats vs Python (13 tests) | Rust port agent | 5-10 min | 7 min | 16:01-16:08 |
| 2026-12-11 | W-MAP12: map OSC net 2 and script host G3 | agent docs | 3-8 min | 1 min | 16:07-16:08 |
| 2026-12-11 | W-MAP13: map Rust trace | agent docs | 3-8 min | 1 min | 16:10-16:11 |
| 2026-12-11 | G4: Rust script host saved values at construction, macro steps, plugins, decorators, osc param | Rust port agent | 5-10 min | 7 min | 16:07-16:14 |
| 2026-12-11 | R-TAPS: HidHide and OSC trace taps through core::trace | Rust port agent | 5-10 min | 5 min | 16:10-16:15 |
| 2026-12-11 | R-APP: first runnable Rust app (test mode) passes the behaviour suite 162/162 | agent build (new crate) | no data | 13 min | 16:04-16:17 |
| 2026-12-11 | R-UPDATER: Rust update-check decisions (26 tests vs Python values) | Rust port agent | 5-10 min | ~10 min | ends 16:18 |
| 2026-12-11 | R-RECOVERY: Rust profile recovery copies (20 tests) | Rust port agent | 5-10 min | ~2 min | ends 16:20 |
| 2026-12-11 | R-CTL: gremlin-ctl in Rust (18 tests, help/format vs Python) | Rust port agent | 5-10 min | 7 min | ~16:14-16:21 (agent clock unreliable) |
| 2026-12-11 | W-MAP14: map G4 script host + R-TAPS | agent docs | 3-8 min | 4 min | 16:18-16:22 |
| 2026-12-11 | R-OSCMGR: Rust OSC manager (16 tests, loopback) | Rust port agent | 5-10 min | ~3 min | ends 16:21 |
| 2026-12-11 | H1: What's New pilot on Rust UI backend (cxx-qt), renderer moved to Rust | Rust port agent (UI pilot) | no data | 29 min | 15:53-16:22 |
| 2026-12-11 | R-LIBRARY: Device Library list/rows/setups/delete/undo in Rust (36 tests) | Rust port agent | 5-10 min | ~10 min (agent clock unreliable) | ~16:13-16:23 |
| 2026-12-11 | R-CTRLC: Ctrl-C in Rust gremlin-ctl (os_win console handler) | Rust port agent | 5-10 min | 2 min | ~16:26-16:28 |
| 2026-12-11 | R-HISTORY: Rust History writer + describe/restore (16 tests) | Rust port agent | 5-10 min | 6 min | ~16:21-16:27 |
| 2026-12-11 | W-MAP15: map R-APP, R-UPDATER, R-RECOVERY, R-CTL, R-OSCMGR | agent docs | 3-8 min | 2 min | 16:22-16:24 |
| 2026-12-11 | W-MAP16: page 01 What's New on Rust | agent docs | 3-8 min | 2 min | 16:23-16:25 |
| 2026-12-11 | FIX-LIBLIMIT: lowering the autosave limit removes the files (Python + Rust) | agent fix | 3-8 min | 1 min | 16:24-16:25 |
| 2026-12-11 | W-MAP17: map library, history, Ctrl-C, H1 on page 14 | agent docs | 3-8 min | 2 min | 16:24-16:26 |
| 2026-12-11 | R-HELPER: Device Helper in Rust (pipe + jobs modes, 22 tests vs Python vectors) | Rust port agent | 5-10 min | 16 min | 16:13-16:29 |
| 2026-12-11 | EXIT-HANG: off-screen exit hang traced to running a test copy outside test/ (no code change) | investigation | no data | 7 min | 16:23-16:30 |
| 2026-12-11 | PROC-MERGE: one Rust process owner (process_alive + ProcessWatch) | Rust port agent | 5-10 min | 1 min | 16:30-16:31 |
| 2026-12-11 | R-MODULES: Rust input/output module layer; app goes through it; behaviour suite 162/162 | Rust port agent (Opus, new design) | 20-40 min guess | 12 min | 16:19-16:31 |
| 2026-12-11 | W-MAP18: map Device Helper | agent docs | 3-8 min | 2 min | 16:30-16:32 |
| 2026-12-11 | H2: Xbox Setup on Rust UI backend (QML-created model) | Stage H screen (small) | 10-25 min | 6 min | 16:26-16:32 |
| 2026-12-11 | W-MAP20: map Xbox Setup on Rust (pages 06, 02, 03) | agent docs | 3-8 min | 1 min | 16:33-16:34 |
| 2026-12-11 | R-KEYS: Rust key tables + golden vs Python (122 lookup steps) | Rust port agent | 5-10 min | 2 min | 16:32-16:34 |
| 2026-12-11 | T-HISTGOLD: History describe golden vs Python (67 entries; 6 mismatches found) | Rust port agent | 5-10 min | 3 min | 16:32-16:35 |
| 2026-12-11 | W-MAP19: map module layer + process merge | agent docs | 3-8 min | 2 min | 16:33-16:35 |
| 2026-12-11 | CLIPPY-FIX: lint fixes in registry.rs + osc_manager.rs test alias | agent fix | 3-8 min | 7 min | 16:28-16:35 |
| 2026-12-11 | R-SSM: Screen Saver Mode logic + device-disable decisions in Rust (91 tests) | Rust port agent (Opus, big subsystem) | 20-40 min guess | 23 min | 16:14-16:37 |
| 2026-12-11 | FIX-HISTORY: Rust History describe matches Python (empty side, int/float reads, unreadable time) | Rust port agent | 5-10 min | 2 min | 16:36-16:38 |
| 2026-12-11 | W-MAP21: map key tables + History golden | agent docs | 3-8 min | 1 min | 16:37-16:38 |
| 2026-12-11 | PROTO-MERGE: one Rust owner for the device helper protocol | Rust port agent | 5-10 min | 1 min | 16:38-16:39 |
| 2026-12-11 | KEYS-WIRE: real Windows key layout; key sender, Map to Keyboard, scripts use core::keys | Rust port agent | 5-10 min | 5 min | 16:35-16:40 |
| 2026-12-11 | W-MAP22: map Screen Saver Mode in Rust (pages 14, 12) | agent docs | 3-8 min | 1 min | 16:40-16:41 |
| 2026-12-11 | H3: four option models on Rust UI backend | Stage H screen (small) | 10-25 min | 11 min | 16:33-16:44 |
| 2026-12-11 | R-PROFILE: Rust profile editing model (34 tests, byte-for-byte vs Python) | Rust port agent (Opus, new design) | 25-45 min guess | 14 min | 16:32-16:46 |
| 2026-12-11 | LINT-FIX: today's new ruff errors to 0 (fixtures excluded, generators formatted, JSON unchanged) | agent fix | 3-8 min | 3 min | 16:44-16:47 |
| 2026-12-11 | R-APP2: Rust app key feedback, Stop rest recorded, pump thread, idle wait; behaviour suite 164/164 | Rust port agent | 5-10 min | 13 min | 16:34-16:47 |
| 2026-12-11 | W-MAP23: map option models on Rust (pages 01, 09, 14) | agent docs | 3-8 min | 3 min | 16:45-16:48 |
| 2026-12-11 | W-MAP24: map profile model, app gaps, key wiring | agent docs | 3-8 min | 3 min | 16:48-16:51 |
| 2026-12-11 | Pre-commit Python quick tests (--changed picked 10,307 tests) + Rust part | quick tests (large batch) | 5-7 min guess | 10 min | 16:52-17:02 |
| 2026-12-11 | Re-run of the 34 failed (26 still fail) | test run | ~1 min | 1 min | 17:02-17:03 |
| 2026-12-11 | FIX-RIGGOLDEN: rig editor golden diffs traced to local text-rendering drift since 2026-10-12 (not this batch; CI skips) | investigation | 5-10 min | 10 min | 16:55-17:05 |
| 2026-12-11 | FIX-COREIMPORT: rust_ui split into core loader + gremlin/ui/rust_install.py | agent fix | 5-10 min | 2 min | 17:04-17:06 |
| 2026-12-11 | FIX-LEAKS: leak guard timing/identity fixed; 4 fixtures reset switched inputs | agent fix (Opus) | 15-25 min guess | 9 min | 17:04-17:13 |
| 2026-12-11 | KEYS-LOAD: keys looked up at build via KeyService (worktree) | Rust port agent | 5-10 min | 5 min | 17:09-17:14 |
| 2026-12-11 | IDLE-CORE (part 1): real idle wait in core input thread; app wrapper removed (worktree) | Rust port agent | 5-10 min | 20 min (incl. first build) | 17:10-17:30 |
| 2026-12-11 | IDLE-CORE (part 2): wait_idle sync point; 82 action test helpers fixed (worktree) | Rust port agent | 5-10 min | ~15 min | 17:30-17:45 |
| 2026-12-11 | R-SSMWIN: Screen Saver Mode Windows side (WinApi, RawListener; 13 tests; worktree) | Rust port agent | 5-10 min | 5 min | 17:13-17:18 |
| 2026-12-11 | SSM-TESTS: 93 more Screen Saver Mode tests ported (91 to 194); S38 lock fix (worktree) | Rust port agent | 5-10 min | 15 min | 17:09-17:24 |
| 2026-12-11 | H5: Calibration window on Rust UI backend (worktree) | Stage H screen (big) | 10-25 min | 16 min | 17:11-17:27 |
| 2026-12-11 | FIX-SEARCH: Search window journey race in the test (resize rebuilt stand-in rows); test-only fix | agent fix | 5-10 min | 13 min | 17:14-17:27 |
| 2026-12-11 | R-LIBCOPY: Library Copy/Restore/Change vJoy Output/Undo/Swap in Rust (38 tests, vs Python bytes; worktree) | Rust port agent | 5-10 min | 19 min | 17:10-17:29 |
| 2026-12-11 | Build (Rust UI release + PyInstaller + installer) | build | 1-7 min | 2 min | 17:28-17:30 |
| 2026-12-11 | Silent install + live test (state, Xbox Setup, What's New, Options, Run start/stop, test call refused, logs) | live test | ~5 min | 2 min | 17:30-17:32 |
| 2026-12-11 | Commit 99410d75 + push | lead commit | ~3 min | 2 min | 17:31-17:32 |
| 2026-12-11 | H4: Update dialog on Rust UpdateModel (worktree) | Stage H screen (big) | 10-25 min | ~44 min | 16:50-17:34 |
| 2026-12-11 | Merge 6 copies + Rust checks on merged tree | lead merge + checks | no data | 4 min | 17:33-17:37 |
| 2026-12-11 | R-WAKEPC: Wake PC device list in Rust (worktree) | Rust port agent | 5-10 min | ~2 min (+ first build) | ~17:31-17:36 |
| 2026-12-11 | R-APP3: app state.screen_saver_mode + tracing (worktree) | Rust port agent | 5-10 min | 5 min | 17:35-17:40 |
| 2026-12-11 | W-MAP25: map merged follow-ups (KEYS-LOAD, IDLE-CORE, SSM-TESTS, R-SSMWIN, R-LIBCOPY, H5) | agent docs | 3-8 min | 4 min | 17:33-17:37 |
| 2026-12-11 | H4 follow-up: Update model matches Python; retry-flag bug fixed with a failing-first test | agent fix | 5-10 min | 5 min | ~17:38-17:43 |
| 2026-12-11 | R-GMAP: .gmap build chain in Rust (15 tests vs Python entries; worktree) | Rust port agent | 5-10 min | 10 min | 17:33-17:43 |
| 2026-12-11 | CI Qt step fix (qt_fetch skips missing add-ons) commit 2637c3c7 + push | lead CI fix | ~5 min | 6 min | 17:46-17:52 |
| 2026-12-11 | R-LIBPROFILES: library_profiles in Rust (12 tests, Python bytes; worktree) | Rust port agent | 5-10 min | 5 min | 17:40-17:45 |
| 2026-12-11 | R-BUILDWIRE: .gmap build wired into Library (BuildPort, user save, current_pack, read-back check; worktree) | Rust port agent | 5-10 min | 3 min | 17:46-17:49 |
| 2026-12-11 | W-MAP26: map H4, R-GMAP, R-LIBPROFILES, R-WAKEPC (R-APP3 missing from tree) | agent docs | 3-8 min | 5 min | 17:46-17:51 |
| 2026-12-11 | W-MAP27: map R-APP3 + R-BUILDWIRE | agent docs | 3-8 min | 1 min | 17:52-17:53 |
| 2026-12-11 | R-PACKIMPORT: Device Pack import in Rust (25 tests, 3 Python golden scenarios; worktree) | Rust port agent | 5-10 min | ~39 min (incl. first build) | ~17:15-17:54 |
| 2026-12-11 | R-PACKIMPORT follow-up: zip order + hwId as Python | agent fix | 3-8 min | ~5 min | ~17:54-17:59 |
| 2026-12-11 | H6: Reset Devices on Rust UI backend (worktree) | Stage H screen | 10-25 min | 10 min | 17:46-17:56 |
| 2026-12-11 | W-DEFENDER: Defender scan step in release workflow | agent docs/CI | no data | 1 min | 17:56-17:56 |
| 2026-12-11 | G-APP: script host hooked into the Rust app (worktree) | Rust port agent | 5-10 min | 8 min | 17:49-17:57 |
| 2026-12-11 | CI fix 2: qt_fetch unpacks into the Qt folder (48400c11) | lead CI fix | ~5 min | 8 min | 17:59-18:07 |
| 2026-12-11 | RIG-REMAKE: 9 rig editor golden PNGs re-made (5 scenarios), file passes 31/31 | agent fix | 3-8 min | 6 min | 17:55-18:01 |
| 2026-12-11 | FIX-PERIODIC: periodic script callbacks fire strictly after the deadline as Python | agent fix | 3-8 min | ~7 min | ~17:55-18:02 |
| 2026-12-11 | Re-run of the 88 failed after the UI module rebuild: all pass | test run | ~1 min | 2 min | 18:01-18:03 |
| 2026-12-11 | W-MAP28: map H6, G-APP, R-PACKIMPORT, Defender step | agent docs | 3-8 min | 4 min | 18:01-18:05 |
| 2026-12-11 | I-SPIKE: packaging trial (embedded Python ._pth verified, sizes, draft package_native.py; worktree) | packaging spike (Opus) | 30-60 min guess | 11 min | 17:55-18:06 |
| 2026-12-11 | LINT-FIX2: four new generators lint-clean, output unchanged | agent fix | 3-8 min | 3 min | 18:04-18:07 |
| 2026-12-11 | PKG-GUARD: packaging allow-lists + 10 guard tests (worktree) | Rust port agent | 5-10 min | ~3 min | ~18:07-18:10 |
| 2026-12-11 | Batch 2 build + silent install + live test (state, Calibration, Update, Run start/stop, logs) | build + live test | 1-7 min + ~5 min | 4 min | 18:07-18:11 |
| 2026-12-11 | Commit 5297a58f (batch 2) + push | lead commit | ~3 min | 1 min | 18:11-18:11 |
| 2026-12-11 | QT-SCXML: QtQml.StateMachine from the qtscxml add-on (qt_fetch, CI cache key v2, local Qt) | agent fix | 5-10 min | ~1 min | ~18:12 |
| 2026-12-11 | R-SCRIPTGAPS: selection index, hat value, script macros (+ periodic-only scripts) | Rust port agent | 5-10 min | 5 + 2 min | 18:05-18:15 |
| 2026-12-11 | R-HEALTH: health check in Rust, Used twice complete (161 rows x 3 vs Python) | Rust port agent | 5-10 min | 11 + ~18 min | 17:56-18:25 |
| 2026-12-11 | W-MAP29: map script gaps, packaging trial, allow-lists, qtscxml | agent docs | 3-8 min | 2 min | 18:13-18:15 |
| 2026-12-11 | FIX-SCRIPT-SCHED: scripts get the macro scheduler through ActionFactory::on_build; dummy binding removed | agent fix | 5-10 min | 2 min | 18:15-18:17 |
| 2026-12-11 | R-TESTER: Input Tester as a Rust program (57/58 tests; worktree) | Stage H screen (program) | 10-25 min | 25 min | 17:55-18:20 |
| 2026-12-11 | FIX-HEALTH-OSC: macro OSC step reference in Rust Health | agent fix | 5-10 min | ~6 min | ~18:15-18:21 |
| 2026-12-11 | GAP-SCRIPT: callback registry, sys.path per Run, per-load current host, keys resolved at registration (worktree) | agent fix | 5-10 min | 6 min | 18:17-18:23 |
| 2026-12-11 | GAP-GMAP: .gmap differences closed (walk order, Xbox labels, wires_problem, shared input writer); action normalisation narrowed (worktree) | agent fix | 5-10 min | 7 min | 18:16-18:23 |
| 2026-12-11 | FIX-HEALTH-OSC 2: one OSC row loader (core::osc_rows) as Python load_dict | agent fix | 3-8 min | ~4 min | ~18:21-18:24 |
| 2026-12-11 | GAP-SCRIPT 2: failing script folder on sys.path; script threads reach the running host | agent fix | 5-10 min | ~8 min | ~18:24-18:32 |
| 2026-12-11 | GAP-PROFILE: 8 profile/settings/id differences matched to Python (worktree) | agent fix | 5-10 min | 7 min | 18:19-18:26 |
| 2026-12-11 | FIX-HEALTH-OSC 3: non-text uid, data by repr (one py_repr owner), skipped rows kept | agent fix | 5-10 min | ~5 min | ~18:24-18:29 |
| 2026-12-11 | GAP-MODULES: module layer differences closed in core (app calls listed) | agent fix | 5-10 min | 13 min | 18:16-18:29 |
| 2026-12-11 | GAP-SCRIPT 3: profile-load pass + Run retry rule as Python | agent fix | 5-10 min | ~6 min | ~18:32-18:38 |
| 2026-12-11 | GAP-PACK: Undo Import, describe/preview, driver notes, import as new (worktree) | agent fix | 5-10 min | 13 min | 18:16-18:29 |
| 2026-12-11 | GAP-ACT-A: macro delay/release/scheduler, vJoy read-back and Stop memory, timer properties, UUID input state (worktree) | agent fix | 5-10 min | 10 min | 18:21-18:31 |
| 2026-12-11 | GAP-MODULES 2: button last values in trace, ScriptVJoy through the output module | agent fix | 5-10 min | ~1 min | ~18:38 |
| 2026-12-11 | GAP-SCRIPT 4: retried scripts run top-level code twice as Python | agent fix | 3-8 min | ~2 min | ~18:40 |
| 2026-12-11 | GAP-PACK 2: History who, ElementTree parse-error wording | agent fix | 3-8 min | ~5 min | ~18:33-18:38 |
| 2026-12-11 | GAP-ACT-B: nine action differences matched to Python (worktree) | agent fix | 5-10 min | 24 min | 18:21-18:45 |
| 2026-12-11 | H7: Options window list models on Rust (worktree) | Stage H screen (big) | 10-25 min | ~45 min | 17:50-18:35 |
| 2026-12-11 | GAP-CFG: config/trace/update hookups + data_folder in core (worktree) | agent fix | 5-10 min | 10 min | 18:28-18:38 |
| 2026-12-11 | APP-MODULES: app wired to the module layer, scripts vJoy via ScriptVJoy; behaviour 181/181 (worktree) | agent fix | 5-10 min | 9 min | 18:32-18:41 |
| 2026-12-11 | APP-MODULES 2: keyboard through the gate, notice per burst, first read keeps connected | agent fix | 5-10 min | ~2 min | ~18:43-18:45 |
| 2026-12-11 | LINT-PKG: generators lint-clean (output unchanged), qoffscreen in the package | agent fix | 3-8 min | 3 min | 18:41-18:44 |
| 2026-12-11 | GAP-LIBHIST: device_references (one owner), export, restore_history, History writer thread + read cache (worktree) | agent fix | 5-10 min | ~22 min | ~18:28-18:50 |
| 2026-12-11 | GAP-SSM: DeviceDisabler (helper link, job queue, arrival timers), main timer, panic-safe hooks, Windows seams (worktree) | Rust port agent (Opus) | 30-60 min guess | 16 min | 18:34-18:50 |
| 2026-12-11 | W-MAP30: map everything merged since batch 2 | agent docs | 3-8 min | ~12 min | 18:41-18:53 |
| 2026-12-11 | APP-INPUT: input-table set_value, device list, keyboard hook drain, wait_sent at Stop, host services (worktree) | agent fix | 5-10 min | 8 min | 18:45-18:53 |
| 2026-12-11 | GAP-LIBHIST 2: Python OS error texts, UUID axis ids as int(uuid) | agent fix | 5-10 min | ~4 min | ~18:50-18:54 |
| 2026-12-11 | GAP-EDIT: drafts, rollback, prune/is_valid at save (rules registered by actions), scripts editing, OSC refresh (worktree) | agent fix | 5-10 min | 21 min | 18:34-18:55 |
| 2026-12-11 | Batch 3 Python quick tests (--changed) + Rust part | quick tests | ~10 min | 10 min | 18:47-18:57 |
| 2026-12-11 | FIX-Q3: macro_osc fixture moved to Health testdata; final_01 not reproduced alone | agent fix | 5-10 min | 13 min | 18:57-19:10 |
| 2026-12-11 | CI-REPLUG: journal read retried during a swap (real bug, test first) | agent fix | 5-10 min | ~40 min | ~18:55-19:35 |
| 2026-12-11 | SWAP-SCRIPTS: Swap warnings list script variables (Python + Rust, golden row) | agent fix | 5-10 min | ~6 min | ~18:56-19:02 |
| 2026-12-11 | W-MAP31: map pages for merged pieces (14, 12, 10, README) | agent docs | 3-5 min | 3 min | 18:58-19:01 |
| 2026-12-11 | RACE-F01: final_01 failure = leftover Rust update state from another test, not a race; test stub fixed | agent investigation | 10-20 min | 2 min | 18:59-19:01 |
| 2026-12-11 | GAP-EDIT follow-up: exact rollback, orphan filter on write, Library.create + 28 templates, builders skip unfinished (worktree) | agent fix | 15-25 min | 7 min (plus earlier work) | 18:56-19:03 |
| 2026-12-11 | LINT-68 pass 1: pyright 0 new; the 67 are ruff in 4 generator scripts | agent lint | 5 min | <1 min | 19:02-19:02 |
| 2026-12-11 | LINT-68 pass 2: 67 ruff errors in 4 generator scripts fixed | agent lint | 3-5 min | 3 min | 19:02-19:05 |
| 2026-12-11 | SSM-WATCH: real device watch in Rust (os_win device_watch_win, 16 tests) | agent port | 15-25 min | 3 min (+cargo waits) | 19:03-19:06 |
| 2026-12-11 | H8: Drivers window on Rust (worktree; 24 Rust tests, 395 Python) | agent screen port | 25-40 min | 24 min | 18:41-19:05 |
| 2026-12-11 | UPD-RESET: update_reset_install exported + autouse fixture; isolation pair fail-then-pass | agent fix | 10-15 min | 5 min | 19:02-19:07 |
| 2026-12-11 | Lead: wire real device watch into RealDisablerSeams, update seam test, os_win tests | lead fix | 5 min | 4 min | 19:06-19:10 |
| 2026-12-11 | APP-OSC: OSC host in the app, action_state clear, macro delay from Options (worktree; 71 app tests, behaviour suite 182) | agent port | 20-30 min | ~13 min | 18:55-19:08 |
| 2026-12-11 | CREATE-DEFAULTS: two Create defaults compared with Python, already equal; 2 tests | agent check | 5-10 min | 3 min | 19:05-19:08 |
| 2026-12-11 | TM-REC: Python test mode records sound/speech/OSC/commands (13 S32); 5 tests | agent fix | 10-15 min | 6 min | 19:04-19:10 |
| 2026-12-11 | H5-STORE: investigation only, blocked by RUST-HISTORY-WRITER + history_modules/module_file_io ports | agent investigation | 25 min | 3 min | 19:09-19:12 |
| 2026-12-11 | MAP-H8: map lines for H8 + APP-OSC (pages 06, 01, 14) | agent docs | 3-5 min | 3 min | 19:07-19:10 |
| 2026-12-11 | LOG-ONCE: Map to vJoy log-once already matches Python; test added, gap closed | agent check | 5-10 min | 3 min | 19:09-19:12 |
| 2026-12-11 | OSC-ACT: Macro OSC step + Condition osc-uid (OscRuntime seam), 6 tests | agent fix | 10-15 min | 5 min | 19:08-19:13 |
| 2026-12-11 | LOG-SCOPE: log-once set kept until next Run (RunScope::kept_until_next_run) like Python | agent fix | 5-10 min | 3 min | 19:12-19:15 |
| 2026-12-11 | XBOX-PADS: own_pads.before_plug ported (drivers xbox_own_pads), fake slot reuse pinned | agent port | 5-10 min | 1 min | 19:14-19:15 |
| 2026-12-11 | H8-FIX: Drivers job-file OSError text + backend failure logs/guards like Python | agent fix | 10-15 min | 11 min | 19:06-19:17 |
| 2026-12-11 | SMALL-PARITY: 3 gaps already matched Python (props DAR, vJoy stop memory, vJoy name guard); 2 pin tests | agent check | 10-15 min | 3 min | 19:16-19:19 |
| 2026-12-11 | TEXT-PARITY: gremlin-ctl JSON/OS error texts (3544 cases vs Python), helper OEM code page + Python log format | agent fix | 10-15 min | 6 min | 19:14-19:20 |
| 2026-12-11 | CURVE-EARLY: no-width Bezier raises like Python (ends the binding); load/short-curve already matched | agent fix | 10-15 min | 7 min | 19:14-19:21 |
| 2026-12-11 | GTEMPLATE: .gtemplate import ported (core device_zip/template, 34 golden inputs, 6 tests) | agent port | 15 min | 8 min | 19:14-19:22 |
| 2026-12-11 | CURVE-EARLY follow-up: symmetric read after the curve is built, like Python | agent fix | 5 min | 2 min | 19:21-19:23 |
| 2026-12-11 | PROFILE-SECTIONS: unknown sections already dropped like Python; golden + model test | agent check | 15 min | 8 min | 19:16-19:24 |
| 2026-12-11 | HELPER-OP: non-string op crashed the Python helper (check_request dict lookup); fixed both sides | agent fix | 5-10 min | 3 min | 19:21-19:24 |
| 2026-12-11 | GTEMPLATE-BUILD: build_gtemplate ported, 25 golden cases | agent port | 15 min | 2 min | 19:22-19:24 |
| 2026-12-11 | ENTITIES: notes unescape = Python html.unescape (2231 entities, 12544 golden cases) | agent fix | 15 min | 6 min | 19:19-19:25 |
| 2026-12-11 | HELPER-GUARD: real runner refuses under any cargo test (CARGO_MANIFEST_DIR), integration test added | agent fix | 5-10 min | 1 min | 19:25-19:26 |
| 2026-12-11 | LINT-2: ruff in make_json_errors.py; 78 left in MODFILE-IO's generators | agent lint | 5 min | 1 min | 19:25-19:26 |
| 2026-12-11 | INPUTSTATE-UUID: already matched Python; pinning test, gap closed | agent check | 15 min | 2 min | 19:25-19:27 |
| 2026-12-11 | OSC-FEEDBACK: OSC Feedback + Monitor traffic tap in the Rust app; 3 races tested; 88 app/182 behaviour tests | agent port (Opus) | 30 min | 19 min | 19:09-19:28 |
| 2026-12-11 | H9: HidHide window on Rust (worktree; 143 ui tests, 259 Python) | agent screen port | 25 min | 23 min | 19:07-19:30 |
| 2026-12-11 | OSC-ACT follow-up: 10-per-input missing warning limit, e2e macro OSC test, map; hang not reproduced (16 runs) | agent fix | 10 min | ~18 min (waits on others' builds) | 19:13-19:31 |
| 2026-12-11 | MODFILE-IO: module_file_io, history_modules, module_store ported to core (1442+426 error cases, 27 entries, 32 store steps) | agent port | 30 min | 20 min | 19:11-19:31 |
| 2026-12-11 | MAP-H9: map lines for the HidHide window (pages 02, 01) | agent docs | 3-5 min | 1 min | 19:31-19:32 |
| 2026-12-11 | H1-LOG: Rust UI-module log records reach Python logging/system.log (GIL-safe forwarder) | agent fix | 20 min | 7 min | 19:31-19:38 |
| 2026-12-11 | H14 step 1: Device Library prerequisites all present in core; model port too large for one agent (1,634 lines, 48 slots), split proposed | agent investigation | 5 min | 13 min | 19:37-19:50 |
| 2026-12-11 | BINDING-EDIT: binding_edit ported to core (31 rows, 99 golden cases); 3 differences sent back | agent port | 35 min | 12 min | 19:30-19:42 |
| 2026-12-11 | LINT-3: pyright 0 new; 1 ruff fix; found j04 'dictionary changed size during iteration' | agent lint | 10 min | 4 min | 19:38-19:42 |
| 2026-12-11 | PARITY-JOB: tools/parity_corpus.py + CI step; 182 tests each side, 22 known differences | agent CI | 25 min | 14 min | 19:29-19:43 |
| 2026-12-11 | H12: History window list model on Rust (worktree; 150 ui tests) | agent screen port | 30 min | 17 min | 19:29-19:46 |
| 2026-12-11 | SSM-REST: hid_report_scan + power_requests in os_win (17 tests, ssm_scan golden) | agent port | 25 min | 13 min | 19:34-19:47 |
| 2026-12-11 | JSON-OWNER: core pyjson single owner; NaN/surrogate/bigint/deep nesting like Python; config DEL fix | agent fix | 25 min | 15 min | 19:32-19:47 |
| 2026-12-11 | HARNESS-AUDIT: 3 more test-fake iteration races fixed; ssm_scan generator ruff | agent audit | 15 min | 4 min | 19:43-19:47 |
| 2026-12-11 | BINDING-EDIT follow-up: 3 differences closed (127 golden cases) | agent fix | 10 min | 8 min | 19:41-19:49 |
| 2026-12-11 | SEARCH-QUERY: search_query ported (2616 match cases + tokens/suggestions); 4 regex differences sent back | agent port | 40 min | 20 min | 19:29-19:49 |
| 2026-12-11 | MAP-H12: History page map lines for the Rust list model | agent docs | 1-5 min | 1 min | 19:49-19:50 |
| 2026-12-11 | OSC-FB2: S155 mid-run reload hook, read-error logs, LD by label, one repeating poll timer (Clock::call_every) | agent fix (Opus) | 25 min | 20 min | 19:30-19:50 |
| 2026-12-11 | BINDING-EDIT follow-up 2: stores keyed by object generation | agent fix | 5 min | 2 min | 19:49-19:51 |
| 2026-12-11 | H14-RULES: Device Library rules module (400+ golden steps) + parts 2-3 contract (worktree) | agent port | 35 min | 11 min | 19:39-19:50 |
| 2026-12-11 | USAGES: usages + references ported (931 rows, 590 finds vs Python); health uses them | agent port | 35 min | 22 min | 19:30-19:52 |
| 2026-12-11 | FAKE-RACES: MemoryRegistry.subkeys snapshot, FakeVJoy lock; deterministic fail-then-pass tests | agent fix | 10 min | 3 min | 19:49-19:52 |
| 2026-12-11 | SSM-REST follow-up: HidError repr like Python, mkdtemp-equivalent protected DACL (SY/BA/OW) | agent fix | 10 min | 4 min | 19:48-19:52 |
| 2026-12-11 | APP-WIRE: test mode needs no new wiring (unfinished actions already left out, pinned); stage J wiring list on page 14 | agent check | 20 min | ~3 min (clock unsure) | 19:50-19:53 |
| 2026-12-11 | JSON-READERS: ~25 Python-JSON readers switched to pyjson (core, helper, app); writers next | agent fix | 25 min | 5 min | 19:48-19:53 |
| 2026-12-11 | SSM-REST follow-up 2: power_requests OS error texts via os_error_text | agent fix | 5 min | 2 min | 19:52-19:54 |
| 2026-12-11 | LD-LOAD: Logical Device loader refusals/renumbering like Python's load_dict | agent fix | 15 min | 4 min | 19:51-19:55 |
| 2026-12-11 | H14-RULES 1b: Python str() of any JSON type, pytext upper table for short_id | agent fix | 10 min | 5 min | 19:51-19:56 |
| 2026-12-11 | OSC-REST: OSC error texts like Python (WinError/getaddrinfo), sockets entry verified, trace reset confirmed | agent fix | 25 min | 6 min | 19:52-19:58 |
| 2026-12-11 | JSON-READERS follow-up: shared writer pyjson::dumps; ~15 writers switched (separators, sort_keys, newline fixes); deep NaN refused | agent fix | 15 min | 7 min | 19:53-20:00 |
| 2026-12-11 | OSC-REST follow-up: blocked-sender debug line removed; ints past 31 bits as python-osc 'h' | agent fix | 5 min | 1 min (+waits) | 19:59-20:00 |
| 2026-12-11 | LD-LOAD follow-up: Python float() number text, damaged-file text; >u32 numbers skipped with warning (widening too wide) | agent fix | 10 min | 6 min | 19:55-20:01 |
| 2026-12-11 | OSC-REST follow-up 2: NaN/infinity sends like Python (14 byte cases) | agent fix | 5 min | 1 min | 20:00-20:01 |
| 2026-12-11 | JSON-READERS follow-up 2: ctl readers on pyjson; writer tests use Python-generated text | agent fix | 5 min | 3 min | 20:00-20:03 |
| 2026-12-11 | OSC-THREADS: OSC message split input/main thread like Python (msg after Stop, press-before-Stop order); 3 deterministic tests; behaviour 185 | agent fix (Opus) | 30 min | 12 min | 19:52-20:04 |
| 2026-12-11 | SEARCH-INDEX: search_index ported (984 rows + full index vs Python), tickets fix 2 Python races | agent port (Opus) | 40 min | 14 min | 19:51-20:05 |
| 2026-12-11 | HIDHIDE-VER: two version sources are Python's design (window vs Drivers row); version compare no longer clamps | agent fix | 15 min | 2 min | 20:04-20:06 |
| 2026-12-11 | H13 part a: Screen Saver Mode window rules (526 function cases, 486 scenarios vs Python) + part b contract (worktree) | agent port | 40 min | 15 min | 19:54-20:09 |
| 2026-12-11 | PY-INDEX-RACE: Python search index read tickets (2 races fixed, 3 fail-first tests) | agent fix | 15 min | 3 min | 20:06-20:09 |
| 2026-12-11 | SEARCH-INDEX follow-up: damaged-file and pack-unreadable reasons = Python's text (7 damaged files, 17 packs) | agent fix | 10 min | 7 min | 20:06-20:13 |
| 2026-12-11 | SMALL-GAPS: LD chain kept through Run timers (loop through a pause now ends), Python notice text; script keys already matched | agent fix | 15 min | 9 min | 20:04-20:13 |
| 2026-12-11 | HIDHIDE-VER follow-up: Unicode decimal digits (pytext table), winreg_text for non-text registry values | agent fix | 10 min | 10 min | 20:04-20:14 |
| 2026-12-11 | PARITY-FIX: 0 of 185 differ; Rust axis refresh at Run start/mode change + vJoy rest on open; 3 Python test-mode bugs fixed | agent fix (Opus) | 40 min | 30 min | 19:44-20:14 |
| 2026-12-11 | SEARCH-QUERY follow-up: pyre.rs port of sre_parse; icase/\w/\b/look-behind/backrefs like Python (2044 + 1152 cases) | agent fix | 30 min | 21 min | 19:53-20:14 |
| 2026-12-11 | PY-SEARCH-BUGS: corrupt-deflate pack -> 'It is damaged.' (Py+Rust); regex repeat overflow -> bad pattern (Py) | agent fix | 15 min | 3 min | 20:15-20:18 |
| 2026-12-11 | H13 part a2: core pytime (fromisoformat, 35k fuzz) + pyfloat; minutes/str of floats like Python (worktree) | agent fix | 15 min | 10 min | 20:09-20:19 |
| 2026-12-11 | SMALL-GAPS follow-up: LD choice_label notice, relative loop via core, loop notification hook, KeyboardError in script host | agent fix | 15 min | 5 min | 20:14-20:19 |
| 2026-12-11 | PY-SEARCH-BUGS follow-up: EOFError can't occur (zipfile refuses first); truncated case matched in Rust | agent check | 5 min | 1 min | 20:19-20:20 |
| 2026-12-11 | H13 part a3: core python_int (Python int()), 39 golden cases (worktree) | agent fix | 5 min | 1 min | 20:19-20:20 |
| 2026-12-11 | SEARCH-QUERY follow-up 2: \N{name} table from unicodedata (260 KB gz), repeat-overflow text matched | agent fix | 10 min | 6 min | 20:15-20:21 |
| 2026-12-11 | SETTLED: test.send_input settled waits for playing macros like Python; LD loop notice sink wired; parity 0/185 | agent fix | 15 min | 9 min | 20:16-20:25 |
| 2026-12-11 | RACE-PYSTART: script-host Python start-up waits instead of refusing; deterministic test; 30/30 loop | agent race fix (Opus) | 25 min | 7 min | 20:20-20:27 |
| 2026-12-11 | H14-MODEL: Device Library model + async ops on Rust (21 race tests, 177 ui tests, ~20 Python files converted) (worktree) | agent screen port (Opus) | 60 min | 33 min | 19:57-20:30 |
| 2026-12-11 | GMAP-DIFFS: every action writes itself like Python's to_xml (28 hooks, 5 forked agents, 29 golden tests) | agent port | 30 min | 30 min | 20:04-20:34 |
| 2026-12-11 | Batch 3 Python quick tests (--changed, after rebuild): 16 failed (14 Home cards, 2 golden profile) | quick tests | ~10 min | 18 min | 20:28-20:46 |
| 2026-12-11 | Lead: lint baseline (pyright 0 new; 8 ruff) and fixed the 8 (error.py stub, make_writers.py; output byte-identical) | lead lint | 5 min | 6 min | 20:48-20:54 |
| 2026-12-11 | GOLDEN-FIX: sections fixture moved to golden_files/profile_sections/ | agent fix | 5 min | 1 min | 20:46-20:47 |
| 2026-12-11 | GMAP-DIFFS follow-up: resolvers, key layout, Python digits/strip, CPython list.sort port (4 forks) | agent fix | 30 min | 17 min | 20:34-20:51 |
| 2026-12-11 | Batch 3 Rust checks: fmt clean, clippy clean, workspace tests all pass, deny ok | rust checks | ~12 min | ~1 min (cached) | 20:51-20:52 |
| 2026-12-11 | H10: Search window on Rust, parts a+b (330+ golden steps, 99 Search tests) (worktree) | agent screen port | 70 min | 38 min | 20:16-20:54 |
| 2026-12-11 | MAP-COUNT: batch 3 recount (gaps 729 -> 747), W-MAP32 line | agent docs | 15 min | 3 min | 20:52-20:55 |
| 2026-12-11 | H13-MODEL: Screen Saver Mode model on Rust (45 props, overloads, 7 race tests, 228 Python tests) (worktree) | agent screen port (Opus) | 60 min | 36 min | 20:21-20:57 |
| 2026-12-11 | HOME-FAIL: Home harnesses register Gremlin.Backend (test/inert_drivers.py); 28 tests pass | agent fix | 15 min | ~23 min (6 min waiting on another run) | 20:46-21:09 |
| 2026-12-11 | H14-MODEL follow-up: 7 differences closed, GIL crash found+fixed, old Python model deleted (worktree) | agent fix (Opus) | 30 min | 30 min | 20:31-21:01 |
| 2026-12-11 | Batch 3 build: pyinstaller + installer (R2-1.1.3 Setup) | local build | 2-3 min | 2 min | 21:00-21:02 |
| 2026-12-11 | PROG-CLOCK: core clock::program()/set_program() | agent fix | 10 min | 1 min | 21:02-21:03 |
| 2026-12-11 | GIL-FIX: with_gil shared helper for all 25 backend calls in main; crash test (0xC0000005) fail-then-pass | agent race fix (Opus) | 25 min | 9 min | 21:02-21:11 |
| 2026-12-11 | H11: Search refusal log like Python; Health window on Rust a+b (17 scenarios, 293 golden steps) (worktree) | agent screen port | 50 min | 21 min | 20:55-21:16 |
| 2026-12-11 | Batch 3 rebuild + silent install + live test (installed gremlin-ctl: state, Run start/stop, Drivers/HidHide/History + 4 Python windows open/read/close, log clean) | build+install+live | 15 min | 9 min | 21:11-21:20 |
| 2026-12-11 | H13-FIX: 6 Screen Saver Mode window differences closed, frozen golden model, build_ui honours CARGO_TARGET_DIR (worktree) | agent fix | 30 min | 17 min | 21:02-21:19 |
| 2026-12-11 | SHRINK: module_file_io golden 57 MB -> 551 KB (hash for huge cases), binding_edit 11 MB -> 338 KB (gzip) | agent fix | 15 min | 2 min | 21:18-21:20 |
| 2026-12-11 | Batch 3 commit 620d08ac + push | lead commit | 5 min | 2 min | 21:20-21:21 |
| 2026-12-11 | H20 part a: Scripts page rules (15 variable scenarios, 38 list steps vs Python) (worktree) | agent port | 50 min | 12 min | 21:23-21:35 |
| 2026-12-11 | H18: Auto Mapping Tool lists on Rust (153 golden cells) (worktree) | agent screen port | 25 min | 15 min | 21:23-21:38 |
| 2026-12-11 | H21 part a: Sensitivity window rules (13 scenarios, 144 Bezier cases, bit-exact); part b contract (worktree) | agent port | 60 min | 14 min | 21:25-21:39 |
| 2026-12-11 | Lead: CI-only CRLF test fix (test normalises line endings; proven with a CRLF fixture) | lead fix | 5 min | ~15 min (a script mangled the escape; redone with the editor) | 21:30-21:46 |
| 2026-12-11 | H16 part a: Live Log, Trace, Diagnostics rules (golden vs Python) + part b contract (worktree) | agent port | 60 min | 20 min | 21:23-21:43 |
| 2026-12-11 | MERGE-B4: h14+h13+h10 merged, with_gil/clock/pyfloat de-dup; 2029 Rust + 237 ui + 1413 Python tests pass | agent merge (Opus) | 60 min | 22 min | 21:22-21:44 |
| 2026-12-11 | H21 part a2: Sensitivity rules raise Python's ZeroDivision/Value/Overflow errors at the same getters (worktree) | agent fix | 10 min | 8 min | 21:40-21:48 |
| 2026-12-11 | B4-FIX: frozen Search/Health models for generators (byte-identical regen); profile_xml floats via pyfloat | agent fix | 15 min | 4 min | 21:45-21:49 |
| 2026-12-11 | INT-READERS: config/scripts int readers + ~25 other Python-text number reads moved onto pyfloat | agent fix | 10 min | 5 min | 21:50-21:55 |
| 2026-12-11 | H20 part b: Scripts page models on Rust (11 variable models, C++ parent shim, plain-event listener form, InputIdentifier QObject* shim) (worktree) | agent screen port | 50 min | 23 min | 21:36-21:59 |
| 2026-12-11 | H15 parts a+b: OSC Monitor, Home OSC card, Listening text on Rust (golden + Qt parity test) (worktree) | agent screen port | 60 min | 37 min | 21:23-22:00 |
| 2026-12-11 | H20 b2 check: QML name 'type' impossible in cxx-qt 0.10 (cxx_name parsed as a Rust ident); variableType kept | agent check | 5 min | 1 min | 21:59-22:00 |
| 2026-12-11 | H22 part a: Modules Home layout, card list, Configure Module input rules (64 layout scenarios, 1000+ ops vs Python) (worktree) | agent port | 60 min | 27 min | 21:38-22:05 |
| 2026-12-11 | Batch 4 quick tests (--changed): Rust 1863 pass, Python 1 fail (GIL test used subprocess.run; moved to proc_tree) | quick tests | ~18 min | 14 min | 21:56-22:10 |
| 2026-12-11 | Batch 4 local commit fd58624a (no push) | lead commit | 5 min | 2 min | 22:10-22:12 |
| 2026-12-11 | H19: Xbox device page on Rust, 5 types (260 list cases golden; 17 Python files converted) (worktree) | agent screen port | 50 min | 49 min | 21:23-22:12 |
| 2026-12-11 | H23B part a: Device Pack window slot rules (92 scenarios + 36 path cases vs Python) (worktree) | agent port | 60 min | 12 min | 22:01-22:13 |
| 2026-12-11 | H24-ACTIONS part 1: ResponseCurve + 21 action editor models' rules (about 5,400 golden steps) (worktree) | agent port | 60 min | 35 min | 21:42-22:17 |
| 2026-12-11 | H19 part b2: Xbox page at-once delivery (C++ live registry), lights timing as Python, pytext lower/strip (worktree) | agent fix | 15 min | 6 min | 22:11-22:17 |
| 2026-12-11 | H23 part 1 (partial): Device Mapping Editor options, hardware, edit, photo, labels rules (~500 golden steps) (worktree; includes the usage-limit pause) | agent port | 60 min | 75 min incl. pause | 21:49-23:04 |
| 2026-12-11 | H24-LAYOUTS: control_layout, live_follow, logical_layout, keyboard_layout rules (~500 steps + 1280 combos golden) (worktree; incl. usage pause) | agent port | 60 min | ~65 min working | 21:43-23:06 |
| 2026-12-11 | H16-MODEL: Live Log, Trace, Diagnostics, Debug mode models on Rust (9 types, 6 race tests, 12 files converted) (worktree) | agent screen port (Opus) | 60 min | ~38 min active | 21:43-23:08 |
| 2026-12-11 | H24-LAYOUTS: hardware_layout rules + 5 engine hooks (128 golden steps) (worktree) | agent port | 25-40 min | ~6 min | 23:06-23:12 |
| 2026-12-11 | MERGE-B5A: h18+h20+h21 merged onto batch 4 (2057 Rust + 251 ui + 475 Python tests) | agent merge (Opus) | 45 min | ~18 min active | 22:13-23:15 |
| 2026-12-11 | H23 part 1 done: chips, input pairing, delete, photo URL decisions, bigint widths, UNC names (worktree) | agent port | 30 min | 13 min | 23:04-23:17 |
| 2026-12-11 | H24-COND: Condition (12 scenarios, 490 steps) and Reference (10 scenarios, 400 steps) editor rules (worktree) | agent port | 50 min | 17 min | 23:04-23:21 |
| 2026-12-11 | H24-MACRO: Macro editor rules incl. recording (12 scenarios, ~780 ops golden) (worktree) | agent port | 50 min | 17 min | 23:07-23:24 |
| 2026-12-11 | H24-LAYOUT-MODEL: EditLock on Rust (6 QML pages); stopped to propose the engine design + split for the 3 layout models (worktree) | agent screen port (Opus) | 90 min | 11 min | 23:13-23:24 |
| 2026-12-11 | H24-MACRO follow-up: Python MacroRecorder.start resets last-event time (bug, fail-first test); KeyboardError path golden (worktree) | agent fix | 15 min | 4 min | 23:24-23:28 |
| 2026-12-11 | H24-COND follow-up: Python stale Joystick condition editor bug fixed (fail-first); EditNoted effects (245 in golden); casefold + int(hex,16) port (worktree) | agent fix | 15 min | 7 min | 23:22-23:29 |
| 2026-12-11 | H23B: core Device Pack export port (20 golden cases), shape errors as Python, DevicePackModel + QML switch (owners Python-side) (worktree) | agent port | 60 min | ~38 min active | 22:01-23:30 |
| 2026-12-11 | H24-JOIN: Condition/Reference + Macro branches joined into fu19-h24 (14 action_editors tests pass) | agent merge | 10 min | 1 min | 23:34-23:35 |
| 2026-12-11 | H17: vJoy Viewer window on Rust (4 types, C++ live registry, golden + 132 Python tests) (worktree) | agent screen port | 60 min | 31 min | 23:08-23:39 |
| 2026-12-11 | H24-EDITNOTED: EditNoted recorded in all 8 editor goldens, Rust points added (worktree) | agent fix | 30 min | 5 min | 23:36-23:41 |
| 2026-12-11 | H23-MODEL: core dest_text (claim_ids raise), Mapped Axis/Button/Hat models on Rust; asked to continue (worktree) | agent screen port (Opus) | 90 min | 25 min | 23:17-23:42 |
| 2026-12-11 | Batch 5a quick tests (rerun): Rust 2057 pass; Python 2 fail (stale factory-guard count fixed; SSM refresh test passed on rerun) | quick tests | ~15 min | 13 min | 23:27-23:40 |
| 2026-12-11 | H23B follow-up: C zlib backend (deflate bytes = Python), ~12 Device Pack test files converted (worktree) | agent fix | 30 min | ~25 min | 23:30-23:55 |
| 2026-12-11 | Batch 5a local commit 2679c069 (no push) | lead commit | 5 min | 2 min | 23:56-23:58 |
| 2026-12-11 | CONFIG-TEXT: Config wrong-type text = Python's (78 golden cases) | agent fix | 10 min | ~10 min | ~23:37-23:47 |
| 2026-12-11 | H15 follow-up: OSC Monitor/card at-once delivery, OscServer, Companion, Feedback models on Rust (worktree) | agent screen port | 60 min | ~110 min incl. usage pause | 21:23-23:50 |
| 2026-12-11 | CONFIG-TEXT follow-up: bool in Int settings, Value::Path, Python tuple repr in key text (87 cases) | agent fix | 10 min | 6 min | 23:47-23:53 |
| 2026-12-11 | H24-ACT-MODEL step 0: merged batch 5a into fu19-h24, helpers onto core owners; check-in on scope (est. 15-25 h for all editors) (worktree) | agent merge (Opus) | 45 min | 20 min | 23:44-00:04 |
| 2026-12-12 | H23-MODEL: i128 claim ids, DeviceMapOptions on Rust over Python settings (worktree) | agent screen port (Opus) | 45 min | 29 min | 23:42-00:11 |
| 2026-12-12 | H24-LAYOUT-A: batch 4 merged into fu19-h24b; shared base (Driver, EventQueue, ControlLayoutModel, Python profile backend) + 8 bracket tests (worktree) | agent design (Opus) | 45 min | 43 min | 23:28-00:11 |
| 2026-12-12 | H17 part 3: ViewerDeviceModel, ModuleClaimedInputModel, DeviceLiveState on Rust (worktree) | agent screen port | 45 min | 33 min | 23:39-00:12 |
| 2026-12-12 | RACE-DISABLER: SSM disabler tests flaky under load — test clock stepping; test-only fix, 64/64 under load | Opus race fix | 30 min | 18 min | 23:54-00:12 |
| 2026-12-12 | H15 follow-up: OSC reload nesting, wide ints, inf/nan raise (worktree) | agent fix (Opus) | 20 min | 28 min | 23:50-00:18 |
| 2026-12-12 | H25 part a: device.py, UIState, Backend rules golden-tested (worktree) | agent rules port | 45 min | 39 min | 23:49-00:28 |
| 2026-12-12 | H22-MODEL part b: four modules models on Rust, 134 test files (worktree) | agent screen port | 75 min | ~100 min incl. usage pause | 22:05-22:20, 23:04-00:29 |
| 2026-12-12 | H17 follow-up: 4 differences closed (slot raise, mid-step signals, per-model cache, assert_main) + unrun tests (worktree) | agent fix | 20 min | 18 min | 00:12-00:30 |
| 2026-12-12 | MERGE-B5B: h16+h19+h23b merged, start_tracked threads, Python log forms, owner switches (main tree, uncommitted) | agent merge (Opus) | 45 min | 48 min | 23:43-00:31 |
| 2026-12-12 | H24-ACT-MODEL steps 1-3: action editor host, handle registry, QML QtObject (worktree) | agent design (Opus) | 45 min | 26 min | 00:05-00:31 |
| 2026-12-12 | H15 follow-up 2: OSC notices at once to other models in Python's order (worktree) | agent fix (Opus) | 20 min | 32 min | 00:00-00:32 |
| 2026-12-12 | H17 follow-up 2: device cache lifetime via pending-drop list (worktree) | agent fix | 10 min | 4 min | 00:30-00:34 |
| 2026-12-12 | H23-MODEL: options notice order, HardwareProfile slice a1-a3 on Rust (not registered yet) (worktree) | agent screen port (Opus) | 45 min | 36 min | 00:12-00:48 |
| 2026-12-12 | PREMERGE-1517: h15+h17 combined on batch 5a, owner switches, 47 files green (worktree) | agent merge | 25 min | 23 min | 00:34-00:57 |
| 2026-12-12 | FIX-B5B: test app-type crash (127 files to qt_app helper + guard), pack exception lines, Python pack slots removed | agent fix | 20 min | 28 min | 00:31-00:59 |
| 2026-12-12 | lead: batch 5b quick checks + commit 4ea34acc | lead commit | 5 min | 5 min | 00:59-01:04 |
| 2026-12-12 | H24-KEYBOARD: Keyboard page model on Rust over shared base (worktree) | agent page model | 60 min (guess) | 54 min | 00:12-01:06 |
| 2026-12-12 | H24-LOGICAL: Logical Device page model on Rust over shared base (worktree) | agent page model | 60 min (guess) | 60 min | 00:12-01:12 |
| 2026-12-12 | H25: Unicode hex, LogicalDeviceSelector/DeviceAxisSeries/wiring rules, InputIdentifier Rust QObject + 22 test files (worktree) | agent screen port | 45 min | 49 min | 00:29-01:18 |
| 2026-12-12 | H22-MODEL follow-up: merge 5a, 4 differences closed, overloads restored, 111 files per-file (worktree) | agent fix | 45 min | 49 min | 00:29-01:18 |
| 2026-12-12 | H23-MODEL: HardwareProfile signals at Python's point, call-back-in tests, slice a4 pictures (worktree) | agent screen port (Opus) | 45 min | 32 min | 00:48-01:20 |
| 2026-12-12 | H24-HARDWARE: Hardware page model on Rust over shared base + 5 race tests (worktree) | agent page model | 60 min (guess) | 70 min | 00:13-01:23 |
| 2026-12-12 | H24-ACT-MODEL steps 4-5: Response Curve on Rust + Sensitivity window switch (worktree) | agent screen port (Opus) | 4-6 h (agent guess) | 63 min | 00:31-01:34 |
| 2026-12-12 | MERGE-1517: OSC + vJoy Viewer merged into main (13 conflicts), map pages 02/03/07/09/14 | agent merge | 25 min | 36 min | 01:04-01:40 |
| 2026-12-12 | lead: batch 5c clippy re-check + commit 59c7e7e8 | lead commit | 5 min | 10 min (slow build) | 01:40-01:51 |
| 2026-12-12 | H23-MODEL: HardwareProfile re-entrancy, DevicePhotoMaker on Rust (slice b) (worktree) | agent screen port (Opus) | 45 min | 29 min | 01:21-01:50 |
| 2026-12-12 | H24-ACT-MODEL: detached label raise + failed-fit lookup parity (worktree) | agent fix (Opus) | 20 min | 15 min | 01:35-01:50 |
| 2026-12-12 | H24-LOGICAL follow-up: input at once (InputHandle), mode notices in base, golden reentrant scenario (worktree) | agent fix | 30 min | 45 min | 01:13-01:58 |
| 2026-12-12 | H24-HARDWARE follow-up: sensitivity window via public slots, pane rename in base, j11 + stage1 smoke pass (worktree) | agent fix | 45 min | 36 min | 01:23-01:59 |
| 2026-12-12 | H25: label raise matches PySide, DeviceListModel Rust Qt model (worktree) | agent screen port | 45 min | 49 min | 01:18-02:07 |
| 2026-12-12 | PREMERGE-22: Modules (h22) merged onto batch 5b (worktree), 76 files per-file | agent merge | 25 min | 42 min (11 min cold build) | 01:19-02:01 |
| 2026-12-12 | RACE-OSCCARD: OSC card throttle race (Python bug too) fixed in rules, StopThrottle; load loops | Opus race fix | 25 min | 65 min (4-min load loops) | 00:58-02:03 |
| 2026-12-12 | H24-KEYBOARD follow-up: s71 helper fix, first-load bug (Python too), notice in base, j07 pass; j11 open (worktree) | agent fix | 45 min | 58 min | 01:06-02:04 |
| 2026-12-12 | RACE-PIPE: pipe loopback test timing (no program race; matches Python), is_accepting + waits; 64/64 under load (worktree) | Opus race fix | 25 min | 15 min | 02:03-02:18 |
| 2026-12-12 | PY-KBD-LOAD: Python Keyboard page first-load bug fixed, test first (worktree) | agent fix | 10 min | 16 min | 02:05-02:21 |
| 2026-12-12 | H24-ACT-MODEL step 6.1: editor generator + shared table-driven part + Axis Delta proof (worktree) | agent design (Opus) | 45 min | 30 min | 01:51-02:21 |
| 2026-12-12 | MERGE-22: Modules (Home cards, Configure Module) merged into main; map 03/14 | agent merge | 35 min | 31 min | 02:01-02:32 |
| 2026-12-12 | H23-MODEL: merged 5b+5c, slice c switch in place (tests unconverted) (worktree) | agent screen port (Opus) | 45 min | 46 min | 01:50-02:36 |
| 2026-12-12 | H24-LOGICAL follow-up 2: wrapper-free relay (logical_invoke), helper via QML; j11 left for PREMERGE-24 (worktree) | agent fix | 30 min | 33 min | 02:00-02:33 |
| 2026-12-12 | H25: DeviceListModel reset order; UIState built (uncommitted, triage pending; heavy load) (worktree) | agent screen port | 45 min | 45 min | 02:00-02:45 |
| 2026-12-12 | OSC-LAYOUT: merged h24H, OSC page rules golden-tested (224 steps) (worktree) | agent page model | 60-70 min | 54 min (parts 0-1 of 5) | 01:59-02:53 |
| 2026-12-12 | RACE-OSCFB: app osc_feedback test flake = test's 2 s waits (no engine race); Hold helper + 30 s limits, 80/80 under load (worktree) | Opus race fix | 20 min | 27 min | 02:34-03:01 |
| 2026-12-12 | OSC-LAYOUT follow-up: per-role dataChanged, nested notices in steps, golden 231 steps (worktree) | agent fix | 20 min | ~12 min | 02:53-03:05 |
| 2026-12-12 | PREMERGE-24 step 1: Keyboard+Hardware combined, one notice hub, j11 wrapper cause fixed (4/5) (worktree) | agent merge | 40 min | 57 min (heavy load) | 02:10-03:07 |
| 2026-12-12 | MERGE-5E: m1517 race fix + pipe + pykbd merged, 5c viewer-backend regression fixed, map 05/09/14 | agent merge | 35 min | 34 min | 02:33-03:07 |
| 2026-12-12 | lead: batch 5e app checks + commit | lead commit | 5 min | 5 min | 03:07-03:12 |
| 2026-12-12 | ACT-B: Map to Keyboard + Send OSC editors on Rust, parity test 11 (worktree) | agent screen port | 63 min (RC ref) | 49 min (2 of 3 editors) | 02:22-03:11 |
| 2026-12-12 | ACT-C: Reference editor on Rust + parity test; core python_int_magnitude (worktree) | agent screen port | 63 min (RC ref) | 50 min (1 of 2 editors) | 02:22-03:12 |
| 2026-12-12 | H24-ACT-MODEL group A: batch 1 (10 editors) committed, batch 2 (6) built (worktree) | agent screen port (Opus) | 2-3 h (agent guess) | 51 min so far | 02:22-03:13 |
| 2026-12-12 | PREMERGE-24 step 2: Logical merged (all three pages on Rust), j11 root cause = save drops held Keyboard layout when module file missing (main too) (worktree) | agent merge | 30 min | 11 min | 03:07-03:18 |
| 2026-12-12 | PREMERGE-24 step 3: undo test via public slots, journey PYTHONPATH in harness (worktree) | agent fix | 10 min | 3 min | 03:19-03:22 |
| 2026-12-12 | H23-MODEL slice c: HardwareProfile + DevicePhotoMaker switch committed, ~900 tests converted (worktree) | agent screen port (Opus) | 60-90 min (agent guess) | 50 min | 02:33-03:23 |
| 2026-12-12 | ACT-D: Macro editor + recording on Rust, parity + 3 race tests, 18 files converted (worktree) | agent screen port (Opus) | 63 min (RC ref) | 64 min | 02:22-03:26 |
| 2026-12-12 | KBD-SAVE: held layout lost at Save when no module file yet (Keyboard + Device Bindings, Python store), test first (worktree) | agent fix | 25 min | 11 min | 03:19-03:30 |
| 2026-12-12 | KBD-SAVE follow-up: Device Bindings no-file test; page 03 rule checked (worktree) | agent fix | 5 min | 1 min | 03:30-03:31 |
| 2026-12-12 | H23-MODEL: merged batch 5e, both editor tests pass; final report (worktree) | agent merge | 20 min | 13 min | 03:23-03:36 |
| 2026-12-12 | ACT-D follow-up: deleted-while-recording raises Python's error; highlight hold leak fixed (worktree) | agent fix (Opus) | 20 min | 12 min | 03:26-03:38 |
| 2026-12-12 | AUDIT-INSTALL: 22 backends app-only -> install_defaults() for tests; table of all Rust types (main tree) | agent audit | 30 min | 30 min | 03:09-03:39 |
| 2026-12-12 | PREMERGE-24M: all three binding pages merged onto batch 5e, owner switches (worktree) | agent merge | 45 min | 18 min | 03:23-03:41 |
| 2026-12-12 | ACT-B follow-up: Send OSC reads as Python; Merge Axis + Dual Axis Deadzone on Rust (worktree) | agent screen port | 45 min | ~29 min | 03:12-03:41 |
| 2026-12-12 | AUDIT-INSTALL follow-up: app uses install_defaults(), kbdsave merged, map 03/05 | agent fix | 15 min | 5 min | 03:40-03:45 |
| 2026-12-12 | lead: batch 5f commit 845301d4 | lead commit | 3 min | 2 min | 03:46-03:48 |
| 2026-12-12 | H24-ACT-MODEL group A batch 2 committed (17 editors total), enum parity (worktree) | agent screen port (Opus) | 20-30 min (agent guess) | 77 min | 02:35-03:52 |
| 2026-12-12 | ACT-C: Condition editor on Rust (10 objects), parity 24 runs, 8 test files converted (worktree) | agent screen port | 45 min | 43 min | 03:12-03:55 |
| 2026-12-12 | PREMERGE-ACT: groups B+D combined, bridge regenerated idempotent (worktree) | agent merge | 30 min | 17 min | 03:43-04:00 |
| 2026-12-12 | SPACEKEY: DeviceMapSpaceKey on Rust + C++ filter, golden 32 steps (worktree) | agent screen port | 30 min | 23 min | 03:37-04:00 |
| 2026-12-12 | MERGE-24: binding pages merged into main on 5f; install_defaults 26; j11 5/5 | agent merge | 35 min | 15 min | 03:46-04:01 |
| 2026-12-12 | OSC-LAYOUT parts 2-5: Rust model, QML switch, osc_layout.py deleted, 26 files converted, 3 race tests; e2e/j11 failing (worktree) | agent page model | 45 min | 68 min | 02:55-04:03 |
| 2026-12-12 | H24-ACT-MODEL group A done: Map to Xbox (18 table-driven editors total) (worktree) | agent screen port (Opus) | 1.5-2.5 h batch 3 (agent guess) | 10 min (Xbox only; Mouse/LD split off) | 03:52-04:02 |
| 2026-12-12 | H25: wrapInstance double-delete hazard fixed (rust_objects.py), UIState Rust QObject, 61 files triaged (worktree) | agent screen port | 45 min | 80 min (load) | 02:46-04:06 |
| 2026-12-12 | LEAK-EDITORS: no editor leak; receiver warnings come from test helpers keeping owners (same as Python) | Opus investigation | 30 min | 5 min | 04:01-04:06 |
| 2026-12-12 | ACT-MOUSE: Map to Mouse editor on Rust (worktree) | agent screen port | 30 min | 16 min | 03:52-04:08 |
| 2026-12-12 | ACT-LD: Map to Logical Device editor on Rust (worktree) | agent screen port | 40 min | 19 min | 03:53-04:12 |
| 2026-12-12 | HELPER-OWNERS: tried freeing kept owners; warnings stayed; reverted, no commit (worktree) | agent fix (Haiku) | 10 min | 6 min | 04:07-04:13 |
| 2026-12-12 | ACT-LD follow-up: actionLabel None check vs Python; harness fix (worktree) | agent fix | 10 min | 3 min | 04:12-04:15 |
| 2026-12-12 | MERGE-23: Device Mapping Editor merged into main; install_defaults 27; map 07/09/14 | agent merge | 35 min | 16 min | 04:01-04:17 |
| 2026-12-12 | ACT-C follow-up: real QML load test, removed editor reads as Python, solo editor follower released, golden_profile ok (worktree) | agent fix | 20 min | 22 min | 03:55-04:17 |
| 2026-12-12 | PREMERGE-A: action editors group A merged onto 5g (worktree) | agent merge | 45 min | 18 min | 04:04-04:22 |
| 2026-12-12 | OSC-LAYOUT: merged 5g, null-model cause (test helper delete) fixed, OscFeedbackModel Python class deleted (worktree) | agent page model | 45 min | 27 min | 04:01-04:28 |
| 2026-12-12 | MERGE-ACTA: action editors group A merged into main; map 05/14 | agent merge | 25 min | 14 min | 04:22-04:36 |
| 2026-12-12 | H25: Device + LogicalDeviceSelectorModel Rust models; wrapInstance audit list (worktree) | agent screen port | 45 min | 32 min | 04:07-04:39 |
| 2026-12-12 | MAP-PASS: map pass after batches 5b-5i (gaps, owners, README counts) | agent docs | 20 min | 6 min | 04:40-04:46 |
| 2026-12-12 | PREMERGE-OSC: OSC layout merged onto 5h (worktree) | agent merge | 30 min | 19 min | 04:31-04:50 |
| 2026-12-12 | PREMERGE-ACT2: Mouse + LD + group C merged into B+D, bridge regenerated (27 editors) (worktree) | agent merge | 35 min | 43 min | 04:16-04:59 |
| 2026-12-12 | MERGE-OSC: OSC layout merged into main; map 09/14 | agent merge | 20 min | 14 min | 04:51-05:05 |
| 2026-12-12 | lead: full port status + rust-port.md progress / screen-order status update | lead docs | 10 min | 8 min | 05:08-05:16 |
| 2026-12-12 | H25: DeviceAxisSeries Rust (Qt Charts), merged 5i, test_leaks 10 ok, Backend re-entrancy analysis (worktree) | agent screen port | 45 min | 49 min | 04:43-05:32 |
| 2026-12-12 | PACK-3: package_native.py full layout + check_folder; test_package_manifest (27) (worktree) | agent tooling | 1-2 sessions (plan guess) | 21 min (15 stalled) | 05:11-05:32 |
| 2026-12-12 | J-PLAN: stage J plan (inventory, groups J0-J3, parity gate, 8 questions) | read-only study (Opus) | 30 min | 12 min | 05:21-05:33 |
| 2026-12-12 | CRATE-STUDY: Rust crates for updater/OSC discovery/sound/TTS | read-only study | 10 min | ~3 min | 05:34-05:36 |
| 2026-12-12 | MERGE-PACK: packaging merged (fast-forward), map 14, plan progress, Qt6Charts required | agent merge | 10 min | 4 min | 05:34-05:38 |
| 2026-12-12 | lead: stage J questions restated, decisions recorded (plan + 01 s12) | lead docs | 5 min | 5 min | 05:40-05:45 |
| 2026-12-12 | H25-TOOLS: Tools model on Rust committed (worktree) | agent screen port | 60 min | 49 min (incl. freeze) | 05:01-05:50 |
| 2026-12-12 | H26: window_titles, memory_release, leave_text on Rust/C++ (worktree) | agent screen port (Opus) | 60-90 min (guess) | 49 min (3 of 7 modules) | 05:02-05:51 |
| 2026-12-12 | H21B: Sensitivity window model on Rust, 102+86+82 tests (worktree) | agent screen port | 60-70 min | 83 min (heavy load) | 04:37-06:00 |
| 2026-12-12 | PREMERGE-ACTALL: remaining 9 action editors combined onto main, j11 regression fixed (Gremlin.ActionPlugins import) (worktree) | agent merge | 40 min | 62 min (19 min build) | 05:00-06:02 |
| 2026-12-12 | PREMERGE-ACTALL: editor widths re-run green after the QML fix (worktree) | agent fix | 5 min | 5 min | 06:02-06:07 |
| 2026-12-12 | J0: stage J contract + skeletons (notices, owners, runtime stubs, feature split) (worktree) | agent design (Opus) | 45-60 min (guess) | 27 min | 05:43-06:10 |
| 2026-12-12 | H21B follow-up: restored curve keeps data id; kept-curve NaN knot crossing fixed (worktree) | agent fix | 20 min | 16 min | 05:59-06:15 |
| 2026-12-12 | CRATES: mdns-sd, rodio, windows features (WinHTTP, SpeechSynthesis) + cargo deny ok (worktree) | Rust port agent | 5-10 min | 4 min | 06:12-06:16 |
| 2026-12-12 | H26: tray_memory + window_trace on Rust/C++ (worktree) | agent screen port (Opus) | 40-60 min (guess) | 25 min | 05:51-06:16 |
| 2026-12-12 | MERGE-ACTALL: remaining 9 action editors merged into main; map 05/14 | agent merge | 40 min | 10 min | 06:07-06:17 |
| 2026-12-12 | lead: sccache download (sha256 checked) + setup + rules | lead tooling | 10 min (guess) | 4 min | 06:36-06:40 |
| 2026-12-12 | H25-TOOLS: Tools + WindowPlacement on Rust (worktree) | agent screen port | 60 min | 95 min (freeze + base check) | 05:01-06:36 |
| 2026-12-12 | MERGE-H21: Sensitivity window merged into main; map 01/05/14 | agent merge | 25 min | 19 min | 06:18-06:37 |
| 2026-12-12 | H26: 2 Python-matching fixes + control_windows on Rust/C++ (byte-identical control API) (worktree) | agent screen port (Opus) | 40-60 min (guess) | 26 min | 06:16-06:42 |
| 2026-12-12 | MERGE-TOOLS: Tools + WindowPlacement merged into main; map 01/04/08/14 | agent merge | 20 min | 11 min | 06:37-06:48 |
| 2026-12-12 | J1-B: Rust notice hub + gremlin.signal facade (not attached yet), 20 hub tests (worktree) | agent design (Opus) | 60-90 min (guess) | 41 min | 06:09-06:50 |
| 2026-12-12 | MERGE-H26: window plumbing (6 of 7) merged into main; map 01/09/13/14 | agent merge (sccache) | 20 min | 8 min | 06:49-06:57 |
| 2026-12-12 | J1-F: settings owner (Configuration facade over core::config) + golden 250 records (worktree) | agent facade | 60-90 min (guess) | 56 min (1 of 3 owners) | 06:16-07:12 |
| 2026-12-12 | MERGE-J0: stage J contract + crates merged into main; new models onto the feature split; proc_tree fix | agent merge | 20 min | 14 min + 2 | 06:58-07:14 |
| 2026-12-12 | J1-B follow-up: queued-after-unsubscribe matches PySide, hub live in the hybrid (attach/close), bare-disconnect guard, bisected test_owner_notices_viewers regression to 5e (worktree) | agent fix (Opus) | 30 min | 31 min | 06:50-07:21 |
| 2026-12-12 | H25-LISTENER: InputListenerModel on Rust (rules + cxx-qt model + Python relay), 11 test files converted, race test (worktree) | agent screen port (Opus; should have been Sonnet) | 40-60 min | 49 min | 06:38-07:27 |
| 2026-12-12 | J1-F: activity log logs.txt on core::activity_log (CRLF golden, race test); stopped before system/user/event.log for a ruling (worktree) | agent facade (Opus; should have been Sonnet) | 30 min (guess) | 14 min (owner 2 of 3) | 07:12-07:26 |
| 2026-12-12 | FIX-VIEWER2: viewer double reset (two notice routes; drop direct notice 4) + install-twice test over _DEFAULT_ORDER (34 tests) (main tree) | agent fix (Opus; should have been Sonnet) | 15 min | 6 min | 07:22-07:28 |
| 2026-12-12 | H25 part b: Backend on Rust + facade; 126-file triage; frozen re-entrancy test; test_leaks green (worktree) | agent screen port (Opus) | 90-120 min | 115 min | 05:32-07:27 |
| 2026-12-12 | Lead: commit viewer fix d3368926, model rule saved, start MERGE-JB, J1-G, J1-I | lead step | 5 min | 6 min | 07:28-07:30 |
| 2026-12-12 | H26-TRAY: system_tray on Rust/C++ (rules + Win32 C++ + Rust object), 600+ golden cases, races tested, 12 test files converted (worktree) | agent screen port (Opus; should have been Sonnet) | 45 min | 50 min | 06:44-07:34 |
| 2026-12-12 | MERGE-JB step 1: fu21-jB (notice hub) merged into main, 2 additive conflicts, targeted tests green | agent merge (Sonnet) | 8-19 min | 13 min | 07:29-07:42 |
| 2026-12-12 | J1-F: system/user/event.log on core::log_file (Rust rotating/session writer, byte-equal to stdlib handlers, race test); configure_logger + test_final_01 S96 (worktree) | agent facade (Opus) | 15-55 min | 17 min | 07:33-07:50 |
| 2026-12-12 | J1-E: OSC file + Logical Device file owners on Rust with facades (golden 284 + 62 records, races), owner 3 module store not started (worktree) | agent facade (Opus; should have been Sonnet) | 60-90 min (guess) | 42 min (2 of 3 owners) | 07:13-07:55 |
| 2026-12-12 | J1-G: OS jobs on Rust (process_paths, startup_entry, device_reset, diagnostics, hidhide_setup), golden over fakes, 46 tests; no wiring (worktree) | agent port (Sonnet) | 45 min | 29 min | 07:29-07:58 |
| 2026-12-12 | J1-G follow-up: two Python bugs fixed in Python and Rust, test first (_run_batch temp folder; _filetime range) (worktree) | agent fix (Sonnet) | 15-25 min | 8 min | 07:59-08:07 |
| 2026-12-12 | J1-E part 2: module store Rust owner (ModuleHistoryPort, StoreHost) + Result returns + hook-raise fix; no Python-backed adapter (worktree) | agent facade (Opus; should have been Sonnet) | 25-50 min | about 14 min (clock unreliable; end ~08:12) | 07:58-08:12 |
| 2026-12-12 | J1-F2: History rules on Rust (8 pure facade functions, golden vs 4cb9187a, races); writer thread NOT moved (needs ruling) (worktree) | agent facade (Opus) | no data | 50 min | 07:23-08:13 |
| 2026-12-12 | J1-I: updater HTTP over WinHTTP (urllib rules), OSC discovery over mdns-sd, companion check; golden vs Python; Python discovery race fixed in both; no wiring (worktree) | agent port (Sonnet) | 45 min | 45 min | 07:30-08:15 |
| 2026-12-12 | MERGE-JB steps 2-4: listener (5q) and tray (5r) merged and committed by the agent; H25 aborted (14 non-additive conflicts) | agent merge (Sonnet) | 8-19 min each | 34 min for 3 steps | 07:42-08:16 |
| 2026-12-12 | TMP-INV: temporary-code tracker (32 rows), TMP markers, guard test with J3 gate flag, dead input_viewer case 4 removed (worktree) | agent inventory (Sonnet) | 30-40 min | 20 min | 08:05-08:25 |
| 2026-12-12 | J1-I follow-up: TLS self-signed wording matches Python (chain walk); proxy items proven impossible in WinHTTP; accepted differences documented (worktree) | agent fix (Sonnet) | 30-45 min | 11 min | 08:16-08:27 |
| 2026-12-12 | J1-FT: trace.log on the Rust writer (set_max_bytes, clear under lock), byte-equal + race tests; no differences (worktree) | agent facade (Sonnet) | 40-60 min | 17 min | 08:13-08:30 |
| 2026-12-12 | J2-W1B: Options rows, Options window, Scripts backends in Rust (39 tests + cross-thread, golden over 139 settings); hybrid still installs Python backends (worktree) | agent screen port (Sonnet) | 45-150 min | 42 min (3 screens) | 07:55-08:37 |
| 2026-12-12 | J2-W1A: Search, Health, Xbox Setup, Auto Mapping backends in Rust (48 tests, golden), Health cache race fixed in Python and Rust (worktree) | agent screen port (Sonnet) | 60-200 min | 47 min (4 screens) | 07:51-08:38 |
| 2026-12-12 | J1-C2: real Windows hosts (sound rodio, speech WinRT on main thread, launcher CreateProcessW) behind seams, golden vs Python, 27 tests (worktree) | agent port (Sonnet) | 45-75 min | 16 min | 08:38-08:54 |
| 2026-12-12 | J1-C2 follow-up: speech rate/pitch/volume, stop signal and launcher flags verified from Qt 6.11.2 source and matched (volume moved to the synthesizer; console flag fixed; UAC fallback) (worktree) | agent fix (Sonnet) | 20-40 min | 6 min (its clock) | 08:54-09:00 |
| 2026-12-12 | J1-C1: runtime (device list port + hot-plug, build/shutdown in Python order, control API switch, host traits), golden x2 + 5 race tests (worktree) | agent port (Opus) | 90-150 min | 36 min (part 1) | 08:31-09:07 |
| 2026-12-12 | J1-H: Qt picture functions in C++ behind Rust FFI, every golden byte-equal to Python; a test run cleared the real clipboard (fixed) (worktree) | agent port (Sonnet) | 45-75 min | 29 min | 08:39-09:08 |
| 2026-12-12 | J1-H follow-up: color_at NaN/inf Python bug fixed in both (test first), one platform rule for every seam + refusal test, matte recorded (worktree) | agent fix (Sonnet) | 10-15 min | about 2-5 min (clock unreliable) | 09:09-09:10 |
| 2026-12-12 | J2-W1B follow-up: main merged in; UNC colon fixed in scripts to_local_path; SettingsView folded into ConfigOwner (5 readers); no hybrid install (ports missing) (worktree) | agent fix (Sonnet) | 30-50 min | 13 min | 09:00-09:13 |
| 2026-12-12 | J1-F2 part 2: History writer on Rust (jobs as data, history_profile port, Python-style file writes, Clear waits, Python equality), golden + 5 races, ~50 test files converted (worktree) | agent facade (Opus) | 90-150 min | 60 min | 08:16-09:16 |
| 2026-12-12 | J1-C1 part 2: main merged; test-mode hot-plug once per debounce; NoticeHub close (S13 step); module-file + HidHide hooks; TMP-37..39; test mode main builds through the runtime (worktree) | agent port (Opus) | 40-70 min | 13 min | 09:07-09:20 |
| 2026-12-12 | H25 merge-back: main a0a98f64 merged into fu20-h25 (14 conflicts; Rust InputIdentifier kept as the one owner), 134 files re-run, test_leaks green (worktree) | agent merge (Opus) | 45-75 min | 70 min | 08:17-09:28 |
| 2026-12-12 | FIX-MAIN: three failing test files on main were stale tests (not regressions), updated to check the same behaviour; test_profile_settings too (worktree) | agent fix (Sonnet) | 30-45 min | 6 min | 09:29-09:35 |
| 2026-12-12 | J1-T: notice-order golden, window-test list (250 files, 1405 tests, 14 families, 14 missing tools), History Clear family on the control API (worktree) | agent tests (Sonnet) | 45-75 min | 16 min | 09:21-09:37 |
| 2026-12-12 | J1-F2 part 3: main merged; History log lines straight to core::activity_log (TMP-F2-2 gone); file id like st_ino; folder warning at write time; diff 2 closed, diff 1 accepted (worktree) | agent facade (Opus) | 30-50 min | 23 min | 09:17-09:40 |
| 2026-12-12 | J1-A: shell on Rust (startup order, S1-S24 quit, second copy with QLockFile format, qt.log, crash dump, Qt app), golden + races; not wired until J3 (worktree) | agent port (Sonnet) | 60-90 min | 37 min | 09:14-09:51 |
| 2026-12-12 | J1-D1: device_forget, device_aliases, pairing on Rust (burst notice, next-turn timer), goldens + races; binding_summary and input_cache deferred (worktree) | agent port (Sonnet) | 60-90 min | 48 min (3 of 5) | 09:11-09:59 |
| 2026-12-12 | QMLTEST: 7 QML piece test files (36 cases) moved to Qt Quick Test with a small C++ runner; old PySide6 files deleted (worktree) | agent tests (Sonnet) | 45-90 min | 19 min | 09:41-10:00 |
| 2026-12-12 | J1-A follow-up: qt.log takes C stderr via pipe like Python, allocation-free crash filter, QLockFile content per Qt 6.11.2 source, TMP row (worktree) | agent fix (Sonnet) | 30-50 min | 11 min | 09:51-10:02 |
| 2026-12-12 | J1-D1 follow-up: main merged, start retry, _labels_of raise point, watch return recorded unreachable, TMP-50/51 (worktree) | agent fix (Sonnet) | 20-35 min | 14 min | 10:00-10:14 |
| 2026-12-12 | J1-D2 scoping: stopped before building; open profile cannot move during the hybrid without a Python-backed adapter (actions and the Run are Python) (worktree) | agent study (Opus) | 2-3 h | 3 min | 10:15-10:18 |
| 2026-12-12 | CTL-TOOLS part 1: spec 13 S38-S50 first; window.key/click/drag/resize/set, read details, test.clipboard in both programs via shared Rust/C++ (worktree) | agent port (Opus) | 2-4 h | 39 min (part 1) | 09:40-10:19 |
| 2026-12-12 | J2-W2A: OSC Add window text (live in hybrid), OSC card, OSC Monitor, Calibration backends in Rust; race tests on loopback (worktree) | agent screen port (Sonnet) | 60-200 min | 43 min (4 screens) | 09:37-10:20 |
| 2026-12-12 | J2-W2A follow-up: Calibration golden from Python (8 scenarios), Rust replays it (worktree) | agent tests (Sonnet) | 15-25 min | 5 min | 10:20-10:25 |
| 2026-12-12 | J2-W2A last fix: non-table calibration entry with older data gives the default, golden scenario added (worktree) | agent fix (Sonnet) | 5-10 min | 1 min | 10:25-10:26 |
| 2026-12-12 | WRAP: stopped by the plan change (decision 11); nothing committed; found many failing test files on main in a --changed run (worktree) | agent port (Sonnet) | 30-50 min | 24 min (stopped) | 10:03-10:27 |
| 2026-12-12 | MS-FINISH: module folders + store host in core, delete/ensure_device_dir/sync_dir_name, app-side StoreEnv, folder-sync hook; Python cover dropped (plan change) (worktree) | agent port (Sonnet) | 45-75 min | 34 min | 10:01-10:35 |
| 2026-12-12 | MERGE-JB run: 16 batches committed (5q-6f) incl. grouped merges; jA staged (ui_shim Qt tests clash), j2w1a aborted (test_support add/add), fixmain held | agent merge (Sonnet) | 8-19 min each | 191 min for 16 batches (~12 min each) | 07:29-10:40 |
| 2026-12-12 | J11: j11 random walks moved to seeded Rust walks over 4 page models + engine; Undo/Redo invariant; KBD-REDO-LAST-ACTION found (worktree) | agent tests (Sonnet) | 30-60 min | 23 min | 10:18-10:41 |
| 2026-12-12 | J2W1A-UNIFY: main merged into fu21-j2w1a, one shared backend test-support (FakeConfig/TestMain/hub), 523 gremlin_ui tests (worktree) | agent merge (Sonnet) | 30-50 min | 16 min (clock likely low) | 10:42-10:58 |
| 2026-12-12 | CTL-TOOLS part 2: test-mode rig (plug/unplug/set_driver) in both programs; dialog answers, timer firing, tray read in the hybrid; spec 13 S46-S49 (worktree) | agent port (Opus) | 60-90 min | 42 min | 10:20-11:02 |
| 2026-12-12 | J2-W3A: OSC server, companion, feedback backends in Rust (goldens 239/200/168 calls, races); OSC layout blocked on owners (worktree) | agent screen port (Sonnet) | 60-200 min | 38 min (3 screens) | 10:27-11:05 |
| 2026-12-12 | J2-W4A: Reset Devices, Drivers, HidHide, Update, What's New backends in Rust (goldens from Python classes, races, 4 owner fixes) (worktree) | agent screen port (Sonnet) | 75-250 min | 54 min (5 screens) | 10:27-11:21 |
| 2026-12-12 | KBD-REDO: Keyboard Redo bug confirmed in Python, fixed in both (Library.snapshot keep_empty; Rust contract + fake), tests first (worktree) | agent fix (Sonnet) | 30-45 min | 25 min | 10:59-11:24 |
| 2026-12-12 | FAM-H: Options window + leave-text cases onto the control API (15 new tests), 1 old file deleted, rest model internals or other screens (worktree) | agent tests (Sonnet) | 45-75 min | 28 min | 11:03-11:31 |
| 2026-12-12 | J1-D2: profile host + Library host + binding_summary on Rust (goldens 79 steps, races), core reader refuses what Python refuses; not wired (decision 11) (worktree) | agent port (Opus) | 2-3 h | 84 min | 10:15-11:39 |
| 2026-12-12 | MAIN-HEALTH: full run + 592 per-file reruns on main; ~20 failing files sorted: 6 regressions fixed with tests (incl. menu commands, identifier view, key-combination race), the rest stale tests/guards fixed (worktree) | agent fix (Sonnet) | 60-90 min | 65 min | 10:36-11:41 |
| 2026-12-12 | OSC-ROWS: editable OSC rows owner + osc_device + page model edit functions on Rust (goldens 179+97+3, races), OSError text fix, Python infinite-id bug fixed in both (worktree) | agent port (Sonnet) | 60-90 min | 46 min | 11:04-11:50 |
| 2026-12-12 | J1-D2 follow-up: recovery/Run copy of unfinished actions fixed in both (tests first), reader raises like Python (9 golden cases), queued-notice rule tested; store-side Library ports left (worktree) | agent fix (Opus) | 60-90 min | 15 min | 11:39-11:54 |
| 2026-12-12 | FAM-2: family L (Help, Live Log, Trace tab, Diagnostics) onto the control API: 34 new tests, 3 old files deleted; found a program crash closing tool windows with Help (worktree) | agent tests (Sonnet) | 45-75 min | 36 min | 11:22-11:58 |
| 2026-12-12 | FAM-3: family D (Export/Import Device) onto the control API: 17 new tests, 14 cases left (tools/program); found a GIL crash on Export (worktree) | agent tests (Sonnet) | 30-60 min | 36 min | 11:32-12:08 |
| 2026-12-12 | PYBUGLOG: claude/audits/python-bug-log.md with 29 entries (24 main-repo, 5 hybrid-only), pre-port commit 23a1a322 (worktree) | agent docs (Sonnet) | 30-45 min | 9 min | 12:02-12:11 |
| 2026-12-12 | CRASH: 4 crash causes found; Help-window close crash fixed in shared QML (helpers.js/Main.qml) with a Qt Quick Test; 3 hybrid-only written up; found a real keyboard hook in every test process (worktree) | agent root-cause (Opus) | 45-90 min | 37 min | 11:41-12:18 |
| 2026-12-12 | LIB-STORE: Library store-side ports (PackStore/PackWorld/StickPort/SwapStore/GmapEnv/LibraryEnv) over the Rust store, goldens for Swap/Restore/Copy, 4 races (worktree) | agent port (Sonnet) | 2-3 h | 24 min | 11:55-12:19 |
| 2026-12-12 | J2-W6: edit lock, Xbox page, Device Map pairing backends in Rust (goldens, races); Modules/Device Map store/photo maker wait for a module-pictures owner (worktree) | agent screen port (Sonnet) | 45-60 min | 23 min (3 pieces) | 11:59-12:22 |
| 2026-12-12 | FAM-4: family C first half (device image, Home cards): 12 new tests, 45 cases left (tools/rig); families now paused (decision 14) (worktree) | agent tests (Sonnet) | 30-50 min | 17 min | 12:09-12:26 |
| 2026-12-12 | J2-W5: Diagnostics, Live Log (+Debug tab), Trace tab, red debug mode, Screen Saver Mode backends in Rust (goldens from Python classes, races); 3 Rust fixes (trace.log CRLF, Save-as CRLF, helper start race) (worktree) | agent screen port (Sonnet) | 45-60 min | ~90 min of work (11:50-14:18 incl. the freeze) | 11:50-14:18 |
| 2026-12-12 | MOD-PICS: module pictures + staged edits owner in core (ModulePicturesOwner over StoreHost), golden 27 cases from Python, 4 races (worktree) | agent port (Sonnet) | 60-90 min | ~40 min work (12:23-14:23 incl. the freeze) | 12:23-14:23 |
| 2026-12-12 | J2-W7 part 1: Logical Device rows owner (LogicalDeviceRows: LogicalStoreOwner + FileOwner), golden 623 calls + 9 file steps, 4 races (worktree) | agent port (Opus) | 90-150 min | ~60 min work (12:20-14:23 incl. freeze) | 12:20-14:23 |
| 2026-12-12 | J3-ASM step 2: gremlin_app normal shell starts off-screen through S1-S24, control API + window tools answer; Main.qml fails on 20 Python-only QML types (worktree) | agent assembly (Opus) | several h | ~40 min work (12:16-14:24 incl. freeze) | 12:16-14:24 |
| 2026-12-12 | J2-W8 part 1: History window backend in Rust (golden 933 calls from Python, text_diff port with golden, writer-thread race), Rust kind-missing fix (worktree) | agent screen port (Sonnet) | 45-75 min | ~70 min work (12:27-14:21 incl. freeze) | 12:27-14:21 |
| 2026-12-12 | MERGE-JB whole run: 37 batches (5q-7a) merged and committed, queue empty; fixture line endings, fake traits, TMP renumbering fixed on the way | agent merge (Sonnet) | 8-19 min each | 431 min for 37 (~12 min each) | 07:29-14:40 |
| 2026-12-12 | J3-ASM step 3a/3b: OSC file owner built by the runtime + 4 OSC backends installed; Python-style system/user/event logs + Options rows installed; main merged in (worktree) | agent assembly (Opus) | 30-60 min | 21 min | 14:24-14:45 |
| 2026-12-12 | FEED-OWNER: core::log_feed (LiveFeed + FeedLog, level gates) and core::input_monitor with goldens from Python and 4 races; J2-W5 ports implemented (worktree) | agent port (Sonnet) | 45-75 min | 26 min | 14:19-14:45 |
| 2026-12-12 | MERGE-JB: fu21-feed merged (7b) + bug-log entry | agent merge (Sonnet) | 8-19 min | 8 min | 14:47-14:55 |
| 2026-12-12 | J2-W9B: Device Map store + photo maker store over module_pictures (golden 9 cases from Python, PNG bytes equal, 3 races) (worktree) | agent screen port (Sonnet) | 45-75 min | 32 min | 14:24-14:56 |
| 2026-12-12 | J2-W7 part 2: Logical page backend over LogicalDeviceRows + profile links (goldens 480 + 47 calls from Python, J11 walk on real rows, Run race) (worktree) | agent screen port (Opus) | 90-150 min | 32 min | 14:24-14:56 |
| 2026-12-12 | J2-W8 part 2: Export/Import Device backend over core::device_pack + app PackOwners (golden 129 calls + file hashes from Python, 2 races); Device Library and Viewer not started (worktree) | agent screen port (Sonnet) | 45-75 min | ~40 min work | 14:21-15:00 |
| 2026-12-12 | J3-ASM step 4a: one engine with drivers handed in (fakes in test mode, real DLLs in normal mode), vJoy device scan ported, normal mode builds through the real-driver path (checked over fakes) (worktree) | agent assembly (Opus) | 1-2 h | 15 min | 14:46-15:01 |
| 2026-12-12 | J2-W9A: Modules page backend (golden 13 cases + tables from Python, 3 races); found + fixed a lost-update race in StoreHost::update_path (EditLock); device_image writers into module_pictures (worktree) | agent screen port (Sonnet) | 60-90 min | 57 min | 14:24-15:21 |
| 2026-12-12 | J3-ASM step 4b-4e: vJoy guard for test runs only, normal-mode live output (SendInput, keyboard hook, real hosts, OSC port + UDP output), Xbox own-pads list; never started for real (worktree) | agent assembly (Opus) | 1-2 h | 18 min | 15:02-15:20 |
| 2026-12-12 | MAIN-HOSTS part 1: main window models on qt_base with Rust BackendHost/UiFacts/DeviceSource, backend+uiState installed in gremlin_app, Main.qml past 3 of 4 Gremlin imports (worktree) | agent port (Opus) | 2-3 h | 58 min (part 1) | 14:25-15:23 |
| 2026-12-12 | QML-PROFILE: 13 Gremlin.Profile types as Rust Qt objects (12 golden vs Python), off-screen QML load test; a generator run installed a real keyboard hook ~5 min (fixed) (worktree) | agent port (Opus) | 2-4 h | 58 min | 14:25-15:23 |
| 2026-12-12 | FLAKY: 4 of 5 flaky tests fixed by cause (heartbeat sync race in test, store_host shared temp folder, search_index notify-before-idle program bug with new test, two guard tests made fast); profile_host not reproduced (worktree) | agent fix (Sonnet) | 45-75 min | 43 min | 14:43-15:26 |
| 2026-12-12 | HISTORY-HOST: AppHistoryHost (22 HistoryHost methods) over ProfileHost/LibraryHost/StoreHost/ConfigOwner, golden from Python (texts + 22 restores), 3 races (worktree) | agent port (Sonnet) | 1-2 h | 32 min | 14:54-15:26 |
| 2026-12-12 | J3-ASM step 5a: main merged, logs onto core::log_feed, red debug mode installed; remaining backends need program-side ports (split into 6 groups) (worktree) | agent assembly (Opus) | 30-60 min | 14 min | 15:21-15:35 |
| 2026-12-12 | PG-P: RustLayoutProfile (ProfileAccess + LayoutHost) over ProfileHost via core LayoutWorld + app adapter; golden ~330 calls x 8 runs from Python; walks on a real ProfileModel (worktree) | agent port (Sonnet) | 60-90 min | 55 min | 14:41-15:36 |
| 2026-12-12 | PG-O: OSC page backend RustOscBackend (golden ~600 steps from Python, J11 walks incl. over RustLayoutProfile, 2 races) (worktree) | agent screen port (Sonnet) | 90-150 min | 47 min | 14:57-15:44 |
| 2026-12-12 | PG-H: Device Bindings page backend + core held_layouts owner (fu21-pgH 19441e53) | agent (Sonnet) port | 20-40 min | 54 min | 14:57-15:51 |
| 2026-12-12 | J3-ASM group 1 part: Live Log Reader install, one activity log (app/src/activity.rs), Input Monitor tap in core::wiring (fu21-j3 b32fa2b5, 43831ee3) | agent (Opus) assembly | 20-40 min (guess) | 21 min | 15:34-15:55 |
| 2026-12-12 | WIRE-2: Search + Health installed in the Rust program (fu21-wire2 c6314c93; TMP-83..85 clash with MAIN-HOSTS TMP-83 -> renumber) | agent (Sonnet) wiring | 20-40 min (guess) | 25 min | 15:37-16:02 |
| 2026-12-12 | ACT-HOSTS part 1: core action_tree + ui BindingTree, golden over Python's InputItemBindingModel, 2 races (fu21-acthosts 8652a9c3) | agent (Opus) port | 30-60 min (guess) | 36 min | 15:27-16:03 |
| 2026-12-12 | SSM-REAL: real Screen Saver Mode in normal mode (app/src/ssm.rs, window.rs, screen_saver/program.rs; golden 30 calls; races; TMP-82 closed) (fu21-ssmreal 658a6160) | agent (Opus) port | 30-60 min (guess) | 37 min | 15:27-16:04 |
| 2026-12-12 | QML-PROFILE follow-up: vJoy order, draft edits, ActionModel removed, rootAction handoff (fu21-qmlprof bd101514) | agent (Opus) port | 30-60 min (guess) | 43 min | 15:24-16:07 |
| 2026-12-12 | MAIN-HOSTS part 2 (most): merge main, 3 fixes (resolve(), Restore stop order, hat enum text), ModelFactory/FolderMemory/InputTesterLink/OscModuleSetupLink types (fu21-mainhosts 513ea5f2) | agent (Opus) port | 30-60 min (guess) | 45 min | 15:23-16:08 |
| 2026-12-12 | J3-ASM: Trace tab (trace_targets.rs), merged fu21-wire2 (TMP renumbered 90-92) and fu21-ssmreal into fu21-j3 (35aa9901) | agent (Opus) assembly | 20-40 min (guess) | 16 min | 15:57-16:13 |
| 2026-12-12 | WIRE-4: Reset Devices + Drivers + HidHide + Update installed (fu21-wire4 9ed409ed, 14 tests, smoke ok) | agent (Sonnet) wiring | 20-40 min | 33 min | 15:52-16:25 |
| 2026-12-12 | ACT-HOSTS step 1 of part 2: merged qmlprof, editors' shared contract RustEditorBackend + TagCalls + EditorWorld + FIELDS, Description end to end, golden shape (fu21-acthosts 796402bd) | agent (Opus) port | 30-60 min (guess) | 22 min | 16:04-16:26 |
| 2026-12-12 | LIB-VIEW: Device Library backend (159-call golden, 2 races, 2 core bugs fixed) + Viewer backend/module_pairing (5-world golden, race) (fu21-libview c1a4f256, 6e6ac69d) | agent (Sonnet) screen port | 60-90 min | 66 min | 15:22-16:28 |
| 2026-12-12 | WIRE-3: Xbox page + Xbox Setup + Auto Mapping installed, XboxModules port switched to ModuleStoreOwner (fu21-wire3 c07f8414, 10 tests, smoke ok) | agent (Sonnet) wiring | 20-40 min | 48 min | 15:46-16:34 |
| 2026-12-12 | WIRE-5: Options window installed (options_host.rs, 9 tests, smoke ok); Scripts not installed (no owner) (fu21-wire5 ad309996) | agent (Sonnet) wiring | 20-40 min | 36 min | 16:03-16:39 |
| 2026-12-12 | PG-K: Keyboard page backend (golden 800 calls, J11 walk, race; reuses HeldLayouts) (fu21-pgK 55a43395) | agent (Sonnet) screen port | 47-70 min | 34 min | 16:08-16:42 |
| 2026-12-12 | ACT-HOSTS step 2: FIELDS for all 22 table-driven action types, kept-aside values, gremlin_py_error, golden (fu21-acthosts 201cbc05) | agent (Opus) port | 1.5-2.5 h (guess) | 16 min | 16:27-16:43 |
| 2026-12-12 | WIRE-6: Calibration + OSC Server + OSC Feedback installed (screen_ports.rs, discovery runtime part, ui_shim clipboard setter; 10 tests, smoke ok) (fu21-wire6 7fafabb7) | agent (Sonnet) wiring | 20-40 min | 41 min | 16:06-16:47 |
| 2026-12-12 | SET-REG: core settings_registry, 147 settings, golden of Python's full registry (fu21-setreg eb75e71a) | agent (Sonnet) port | 40-70 min (guess) | 11 min | 16:41-16:52 |
| 2026-12-12 | ACT-HOSTS: Tempo golden + Qt half of the action tree (editor objects per node, rootAction) (fu21-acthosts 91771a8c, 56e0b532) | agent (Opus) port | 30-60 min (guess) | 23 min | 16:43-17:06 |
| 2026-12-12 | MAIN-HOSTS part 2b: Main.qml loads in the Rust program (Gremlin.Profile registered; EditLock, WindowPlacement, Home cards, Tools, DME/Viewer/Xbox/Library models moved to qt_base) (fu21-mainhosts 6ecc901a) | agent (Opus) port | 45 min chain (guess) | 58 min | 16:08-17:06 |
| 2026-12-12 | TEST-HYG: generator hook guard (139 generators, 129 fixed), 4 of 5 flaky tests fixed incl. a real store_host read-during-swap race, test_temporary_code via git grep (fu21-testhyg) | agent (Sonnet) test fixes | 30-45 min | 42 min | 16:27-17:09 |
| 2026-12-12 | ED-COND: Condition editor calls (182-call golden; small contract extensions) (fu21-edcond 94d151db) | agent (Sonnet) port | 1.5-2.5 h (guess) | 41 min | 16:29-17:10 |
| 2026-12-12 | ACT-AN: core action_analysis binding warnings (golden 25 crafted + fixtures x3 behaviours) (fu21-actan 238b5f03b) | agent (Sonnet) port | 45-90 min (guess) | 33 min | 16:42-17:15 |
| 2026-12-12 | ED-MACRO: Macro editor 25 calls (372-call golden, recorder race) (fu21-edmacro d9623121c) | agent (Sonnet) port | 1.5-2.5 h (guess) | 40 min | 16:35-17:15 |
| 2026-12-12 | VIEWER-APP: AppViewerOwners (4 ports, 8 tests) (fu21-viewerapp 69ff792df) | agent (Sonnet) wiring | 25-48 min | 23 min | 16:53-17:16 |
| 2026-12-12 | LIB-HIST: Library changes recorded in History via RecordingFs + action recorder (46-step golden, 2 races) (fu21-libhist ce050c2e3) | agent (Opus) port | 60-90 min (guess) | 29 min | 16:48-17:17 |
| 2026-12-12 | J3-ASM: Save Diagnostics inputs + D-J3-DIAG-VERSIONS, merged WIRE-3/4/5/6 + main 7n into fu21-j3 with fixes (fu21-j3 1de4fe58) | agent (Opus) assembly | 40-60 min (guess) | 66 min | 16:14-17:20 |
| 2026-12-12 | TESTER-LINK: Input Tester link owner (os_win TesterLink + RealLauncher, app host; golden 14 scenarios + tables; race) (fu21-testerlink 8ea7a6caa) | agent (Sonnet) port | 33-66 min | 37 min | 17:02-17:39 |
| 2026-12-12 | DEV-DB: core device_database (golden: real db + 47 files, ~5400 names x5 modes) + app AliasPort/InputNames adapters (fu21-devdb) | agent (Sonnet) port | 23-41 min | 23 min | 17:17-17:40 |
| 2026-12-12 | ACT-FB: 28 action types' own warnings (actions crate action_feedback, 85-case golden) (fu21-actfb f9e83f99f) | agent (Sonnet) port | 33-50 min | 38 min | 17:16-17:54 |
| 2026-12-12 | ED-REST: family 4 tag calls (8 types, 3 goldens 253 steps) (fu21-edrest) | agent (Sonnet) port | 1.5-2.5 h (guess) | 76 min | 16:40-17:56 |
| 2026-12-12 | SSM-GAPS: SSM controller feed + output info (fu21-ssmgaps 6c3d294a5) | agent (Sonnet) wiring | 25-48 min | 35 min | 17:21-17:56 |
| 2026-12-12 | HH-WATCH: HidHide watch owner (drivers hidhide_watch.rs; golden 12 scenarios/180 steps; race) (fu21-hhwatch 0f8adb806) | agent (Sonnet) port | 37 min (TESTER-LINK) | 19 min | 17:40-17:59 |
| 2026-12-12 | DIFF-LIST: claude/audits/rust-port-differences.md (12 accepted, 72 to review, 20 removable) | agent (Sonnet) docs | 25-40 min (guess) | ~5 min clock (longer tool time) | 17:55-18:00 |
| 2026-12-12 | EARLY-BUGS: 5 early port commits reviewed for unlogged Python bugs (1 new: PY-LOADED-ACTION-TYPE) | agent (Sonnet) review | 20-35 min (guess) | 4 min | 17:58-18:02 |
| 2026-12-12 | SCRIPTS-OWN: core ScriptList + 11 variable classes, ScriptHost adapters, loader reuse (202-call golden, race) (fu21-scripts) | agent (Sonnet) port | 60-120 min (guess) | 78 min | 16:52-18:10 |
| 2026-12-12 | DIFF-FILL: reasons D16/D28-D34, D41/D52 text, 20 new rows D73-D92, table-3 candidates | agent (Sonnet) review | 20-35 min (guess) | 8 min | 18:02-18:10 |
| 2026-12-12 | ACT-INSTALL phase 1: save drops drafts/unfinished, behaviour of copies, edit_action_unnoted, Python property text (fu21-actinstall 962c54340) | agent (Sonnet) fixes | 30-60 min (guess) | 17 min | 17:57-18:14 |
| 2026-12-12 | DME-HOST: RustHardwareHost 25 methods (golden + Qt child tests) (fu21-dmehost ba5aa6776) | agent (Sonnet) port | 33-66 min | 58 min | 17:16-18:14 |
| 2026-12-12 | MH-SIGNAL: GremlinSignal QObject (27 signals, hub<->Qt no echo), icon font qrc, whatsNew property (fu21-mhsignal 2221b3a9c) | agent (Sonnet) port | 45-60 min (guess) | 66 min | 17:11-18:17 |
| 2026-12-12 | MH-OUTDEV: OutputModuleDevices on Rust (core OutputDevices 44-step golden, Qt model, app port) (fu21-mhoutdev 25d68bd43) | agent (Sonnet) port | 45-60 min (guess) | 67 min | 17:11-18:18 |
| 2026-12-12 | J3-WIRE: merged main 7o-7p + ssmgaps; installed History (one program History under the store), History window, Device Library owners, Export/Import, What's New, edit lock (fu21-j3 1d170342c) | agent (Sonnet) wiring | 25-48 min/group | 62 min | 17:21-18:23 |
| 2026-12-12 | RM-C part 1: D79 PNG text chunks (one png_text owner), D73 OSC link uid at once (fu21-rmc 78fd8af32, b6c9f9aeb) | agent (Sonnet) fixes | 30-50 min (guess) | 12 min | 18:13-18:25 |
| 2026-12-12 | RM-B: R4, R8, R16, R18 differences removed (fu21-rmb) | agent (Sonnet) fixes | 30-50 min (guess) | 38 min | 18:01-18:39 |
| 2026-12-12 | DOCS-J3: packaging check, spec rewording drafts, hybrid delete list (fu21-docsj3 a9fc4b8c7) | agent (Sonnet) docs | 20-40 min (guess) | 10 min | 18:29-18:39 |
| 2026-12-12 | J3-WIRE: Device Library model (TMP-314 closed), Device Map pairing qt_base + ProgramDeviceMapWorld (TMP-315), updater property (fu21-j3 201a04b50) | agent (Sonnet) wiring | 25-48 min | 24 min | 18:23-18:47 |
| 2026-12-12 | LANE-B: merged viewerapp, libhist, testerlink, devdb, hhwatch + full check round (fu21-mlaneb c1d4d02ad) | agent (Sonnet) merge | ~40 min | 29 min | 18:22-18:51 |
| 2026-12-12 | RM-A: R2, R3, R7, R9, R14, R15, D78 removed (R10 already closed) (fu21-rma) | agent (Sonnet) fixes | 45-75 min (guess) | 58 min | 18:01-18:59 |
| 2026-12-12 | FAM-F: family F Screen Saver Mode window tests on Rust (28 tests: 14 pass, 14 strict xfail) (fu21-famf 70ca8faf9) | agent (Sonnet) tests | 17-36 min | 32 min | 18:29-19:01 |
| 2026-12-12 | LANE-C: merged actfb, edrest, scripts, dmehost, mhsignal, mhoutdev + full check round (fu21-mlanec 55f1806bd) | agent (Sonnet) merge | ~45 min | 51 min | 18:22-19:13 |
| 2026-12-12 | FAM-RUN: converted parity_ui files run on Rust (87 strict xfail, 4 pass, 0 bugs), j3_pending.py (fu21-famrun 3495e3a4c) | agent (Sonnet) tests | 17-36 min | 46 min | 18:29-19:15 |
| 2026-12-12 | PACKAGING: package_native builds the Rust exes, icon/version/windowed, SetDefaultDllDirectories, installer reads program-files.txt, CI package job + pdb, PE checks (fu21-packaging d8fe65de7) | agent (Sonnet) packaging | 45-75 min (guess) | 29 min (+16 min release build) | 18:48-19:17 |
| 2026-12-12 | PACKAGING follow-up: Python 3.13.15 embeddable (hash verified), VC++ 14.52 redist (MS signature valid), driver-folder skip removed, full folder check passes on real output (fu21-packaging a9ae085b6) | agent (Sonnet) packaging | 10-20 min (guess) | 5 min | 19:21-19:26 |
| 2026-12-12 | J3-WIRE: merged lane B; DEV-DB, vJoy Viewer, Tester link + HidHide watch installed (TMP-240/258/300/94 closed; 316-318 added) (fu21-j3 fd6c94733) | agent (Sonnet) wiring | 40-60 min | 35 min | 18:51-19:26 |
| 2026-12-12 | WIRE-PAGES: four binding pages' models to qt_base + layout_pages install_program (TMP-17..20, 26 removed; 390 open) (fu21-wirepages 28d68e73d) | agent (Sonnet) wiring | 25-62 min | 78 min | 18:24-19:42 |
| 2026-12-12 | PACK-SENS part 1: Export/Import Device model to qt_base; Sensitivity model to qt_base, backend trait split (fu21-packsens d12421eb6) | agent (Sonnet) port | 58-67 min | 70 min | 18:45-19:55 |
| 2026-12-12 | MH-WIN: windowTrace, memoryRelease, devicePhotoMaker off pyext with Rust hosts (fu21-mhwin 182303a8f) | agent (Sonnet) port | 58-66 min | 99 min (builds under load) | 18:17-19:56 |
| 2026-12-12 | SSM-FIX: test-mode Refresh buttons reach only fakes; test.set_windows/test.set_scans; Open Devices = test issue; found settings never saved (fu21-ssmfix) | agent (Sonnet) fixes | 12-58 min | 63 min | 19:04-20:07 |
| 2026-12-12 | ACT-INSTALL phase 1: save drops drafts, made/copied behaviour, unnoted edit, PropertyType texts (fu21-actinstall) | agent (Sonnet) fixes | 23-76 min (similar) | see report | 17:57-18:20 |
| 2026-12-12 | J3-OWN item 0: smoke of Home cards (found Qt DLL search limited to exe folder since 8h: smoke needs Qt DLLs beside a copy of the exe), stale TODO lines removed | lead-side smoke | no data | 8 min | 21:24-21:34 |
| 2026-12-12 | J3-OWN item 1: merge fu21-optfix (clippy x2, 352 tests, 4 guards green; checks incl. build 5.5 min) | lead-side merge | no data | 15 min | 21:36-21:52 |
| 2026-12-12 | J3-OWN item 2a: merge fu21-listentray (3 conflicts in main.rs/test_mode/build.rs by hand; one flaky profile_host crash_copy test failed once under load, passed alone) | lead-side merge | no data | 20 min | 21:53-22:15 |
| 2026-12-12 | J3-OWN item 2b: listener + tray installed (listener_host::install, tray_wiring, follow_activity, save_window_at; test.read_tray real; TMP-450/401 closed; smoked in test mode) | lead-side wiring | no data | 25 min | 21:57-22:25 |
| 2026-12-12 | J3-OWN item 2c: merge fu21-ssmlist (test file taken from theirs; build.rs duplicate Screen 25 cpp entries removed) | lead-side merge | no data | 14 min | 22:13-22:30 |
| 2026-12-12 | J3-OWN item 2d: merge fu21-ctldev, wire TMP-500 (Parts::with_devices; smoked: devices lists 3) | lead-side merge+wire | no data | 15 min | 22:31-22:46 |
| 2026-12-12 | J3-OWN item 2e: merge fu21-packsens (7 conflicts by hand; guard lines: packsens' vjoy.rs and runtime/drivers.rs, HEAD's ssm.rs, HEAD's hidhide_tool.rs; auto-merge had dropped the output_devices::install call: restored) | lead-side merge | no data | 32 min | 22:02-22:34 |
| 2026-12-12 | J3-OWN item 2f: merge fu21-actworlds (b69a1dda4; renamed to HEAD's vjoy_module_claims; 407 tests green; its 11-item install NOT done) | lead-side merge | no data | 20 min | 22:35-22:55 |
| 2026-12-12 | OWNERS: program_owners.rs (one LogicalDeviceRows, one OscDevice, one key table + layout; reload on replace; TMP-140 closed) (fu21-owners 3a5c19c7e) | agent (Sonnet) wiring | 24-48 min | 37 min | 19:43-20:20 |
| 2026-12-12 | CTL-WIN: window.open/close/press/type/screenshot + plain read in Rust (TMP-81 closed) (fu21-ctlwin 6cd7836ed) | agent (Sonnet) port | 37-67 min | 82 min (builds under load) | 19:02-20:24 |
| 2026-12-12 | PACK-SENS part 2: merged wirepages; detached Response Curve editor record + golden (D35 closed) (fu21-packsens cfb5b98c9) | agent (Sonnet) port | 30-60 min | 31 min | 19:55-20:26 |
| 2026-12-12 | GUARD-FIX: core real_mode switch, every real port refuses by default (13 guards changed, 12 unguarded ports guarded), guard scan test (fu21-guardfix 15c57e399) | agent (Opus) safety | 30-60 min (guess) | 35 min | 20:00-20:35 |
| 2026-12-12 | CTL-CALLS: 12 control API calls ported (option.*, commands, command.run, profile.save, trace.*, log, test.answer_dialog, test.read_tray) + golden (fu21-ctlcalls a820603c3) | agent (Sonnet) port | 37-67 min | 81 min (builds under load) | 19:15-20:36 |
| 2026-12-12 | RM-C: D79, D73, D21 removed + three file: readers onto one Qt reader (fu21-rmc ce12a9144) | agent (Sonnet) fixes | 30-50 min (guess) | 25 min + resume ~60 min | 18:13-20:40 |
| 2026-12-12 | DIFF-APPLY: differences list current (14 accepted, 84 to review, 15 removable, 25 removed) (fu21-diffapply bc96f6b7d) | agent (Sonnet) docs | 20-35 min (guess) | 9 min | 20:49-20:58 |
| 2026-12-12 | PACK-SENS piece A: Sensitivity golden (59 steps) + contract note rust-port-sensitivity-backend.md; merges + real-mode guard fixes on the J3 line (fu21-packsens f64c97731) | agent (Sonnet) port | 30-60 min | 36 min | 20:26-21:02 |
| 2026-12-12 | OPT-FIX: Options rows load (qml: names resolved), leave-text filter installed (search focus, first Esc) (fu21-optfix) | agent (Sonnet) fixes | 12-63 min | 42 min | 20:25-21:07 |
| 2026-12-12 | LISTEN-TRAY: Record Inputs listener + tray off pyext with Rust hosts (TMP-92, RUST-SSM-TRAY closed; 400/401 open) (fu21-listentray 3323f457a) | agent (Sonnet) port | 58-67 min | 149 min (builds under load) | 18:40-21:09 |
| 2026-12-12 | SSM-LIST: Screen Saver Mode window tests 22 pass/5 xfail; test tools plug_keyboard, set_scans helper/remembered; D51 done; programs list/header were test faults (fu21-ssmlist cdae66fd5) | agent (Sonnet) fixes | 12-63 min | 61 min | 20:13-21:14 |
| 2026-12-12 | RM-D: R22 curve int zero (D37 removed), R23 Viewer data (D43 no difference, D44 removed with real-driver gap, D45 removed); new open Xbox-target default gap (fu21-rmd 48015a788) | agent fixes | 12-63 min | 22 min | 20:59-21:21 |
| 2026-12-12 | XBOX-DEFAULT: Map to Xbox target default in the shared walk (D43 removed; Python loads every action as a button, so the default is A for all binding types; golden fixture, device pack reader merged) (fu21-xboxdefault) | agent fixes | 12-63 min | 13 min | 21:29-21:41 |
| 2026-12-12 | J3-WIRE: lane B/C lists, History/Library/Viewer/DEV-DB/tester link installs, owners, 4 binding pages, control API state/profile.load (13 S20), Home cards + 8j guard fixes; handover section 11 (fu21-j3 24b277b9f, 5148e5e5a, 4f9798582) | agent (Sonnet) port | no estimate (long queue) | 244 min | 17:24-21:28 |
| 2026-12-12 | CTL-DEV: control API devices call (golden from Python, TMP-500 wiring at J3), option.set/get error texts as Python (fu21-ctldev 27700644f, fb4d36707, 0c3a351e4) | agent fixes | 12-63 min | 52 min | 20:37-21:29 |
| 2026-12-12 | PACK-GUARDS: packaging check items 8 (qrc used; keep resources.qrc at hybrid delete), 11 (CI Python 3.13.15 pin + test), 22, 34 (Qt pin agreement test), 36 (long-path check) (fu21-packguards 079166fcc) | agent fixes | 12-63 min | 8 min | 21:26-21:34 |
| 2026-12-12 | SENS-WC: Sensitivity piece C profile writes (save_write/remove_write, golden 10 steps) + page pending-edit accessor (fu21-senswc ccab7445c) | agent (Sonnet) port | 58-67 min | 30 min | 21:04-21:34 |
| 2026-12-12 | ACT-WORLDS: six editor family worlds, first_claimed_output, new-action firsts, Macro recorder + Condition notices; 11-item J3 list (fu21-actworlds b69a1dda4) | agent (Sonnet) port | 58-67 min | 73 min | 20:21-21:34 |
| 2026-12-12 | SENS-BD: Sensitivity pieces B reads + D button, 13 calls, golden 49/59 steps (fu21-sensbd 84263d8b4) | agent (Sonnet) port | 58-67 min | 43 min | 21:03-21:46 |
| 2026-12-12 | GUARD-QT: real-mode guards on driver DLL loads, instance_win run_bounded/terminate/message_box, OSC non-loopback, local addresses, Qt clipboard/open-folder/tray callers (fu21-guardqt ac57219fc) | agent fixes | 12-63 min | 70 min (Qt builds 12+9 min) | 20:37-21:47 |
| 2026-12-12 | QT-PROBE: Qt picture probe (QImageReader) for R26, golden of 30 Python cases (fu21-qtprobe 805a95555) | agent fixes | 12-63 min | 30 min (first Qt build on a busy PC) | 21:26-21:56 |
| 2026-12-12 | SCRIPT-HOST: R12 script host parts (OscOutput, OSC uid, MouseButton/AxisMode, create_decorator, playing_threads), Python golden (fu21-scripthost f98cab9a5) | agent fixes | 12-63 min | 43 min | 21:16-21:59 |
| 2026-12-12 | ERR-TEXT: error log texts as Python (thread start, Drivers lost/pending PyOsError, What's New, Live Log); ERRT-1..7 left with reasons (fu21-errtext 65fe5fc3a) | agent fixes | 12-63 min | 32 min | 21:30-22:02 |
| 2026-12-12 | IMG-PLUGINS: five Qt imageformats plugins required in the package; qt_fetch add-on qtimageformats, CI Qt cache key v3 (fu21-imgplugins 4bc0a5958) | agent fixes | 12-63 min | 3 min | 22:01-22:04 |
| 2026-12-12 | PLAY-THREAD: PlayingMacro as threading.Thread subclass (stub), golden thread case; ident/native_id None left as difference (fu21-playthread 02888f99c) | agent fixes | 12-63 min | 8 min | 22:01-22:09 |
| 2026-12-12 | MERGE-8M: fu21-rmd as batch 8m, differences list updated (368a5a40b) | merge | ~15 min | 44 min (Qt builds under load) | 21:26-22:10 |
| 2026-12-12 | GUARD-XI: XInput DLL load refuses while real mode is off; guard scan 25 files (fu21-guardxi 4811ed71d) | agent fixes | 12-63 min | 2 min | 22:11-22:13 |
| 2026-12-12 | HOOKS-STUDY: hook feeds / listener / recorder / highlighting owner study (claude/plans/rust-port-hook-feeds.md) | study (Sonnet) | no timing data; guess 15-25 min | 4 min | 22:11-22:15 |
| 2026-12-12 | SENS-EF: Sensitivity pieces E Qt side (SensitivityQt, timers, live feed, sensitivity_live.cpp) + F app wiring; merged sensbd; TMP-550 install line (fu21-sensef) | agent (Sonnet) port | 58-67 min | 76 min (14 min C++ build) | 21:04-22:20 |
| 2026-12-12 | LANE-D: lane of imgplugins(+packguards), xboxdefault, guardqt, qtprobe, errtext, rust-port 8m, playthread(+scripthost), guardxi; one check round x2 (fu21-mlaned a5f570746) | merge lane | 40-60 min | 27 min | 22:04-22:31 |
| 2026-12-12 | J3-OWN: Home smoke, merges optfix/listentray/ssmlist/ctldev/packsens/actworlds/rust-port 8n; listener+tray, devices, picture probe installed; handover section 12 (fu21-j3 c5ea6dfee) | agent (Sonnet) port | no estimate (queue) | 82 min | 21:24-22:46 |
| 2026-12-12 | SENS-JOIN: merged senswc, write arms, 59 golden steps through backend; removed AS words/clamps, inf points, runStart/Stop refresh; Symmetric read left for user (fu21-sensef 8fff1b04c) | agent fixes | 12-63 min | 34 min | 22:21-22:55 |
| 2026-12-12 | WIRE-ACT: editor_install::install_program (ACT-WORLDS 11 items) + AppProfileQmlPort over ProfileHost; TMP-340 closed, 660-663 (fu21-wireact 9389f18d0) | agent (Sonnet) port | 58-67 min | 20 min | 22:47-23:07 |
| 2026-12-12 | WIRE-SCRIPTS: scripts_wiring::install_program (ScriptList over ProfileHost + owners, reload on profile change, script OSC targets); TMP-670 (fu21-wirescripts c9f0a6162) | agent (Sonnet) port | 58-67 min | 22 min | 22:47-23:09 |
| 2026-12-12 | WIRE-TITLE: TitleBars moved to title_bars.cpp/.rs on qt_base, start(program) for build_app (01 S57) (fu21-wiretitle 31dc36b8e) | agent fixes | 12-63 min | 20 min | 22:56-23:16 |
| 2026-12-12 | PH-FLAKE: profile_host golden flake = process-wide outside-edits counter shared by tests; OutsideEdits owner (program one count, tests private); repro 3/3 before, 0 after; 2 full runs 418/418 (fu21-phflake f16a32b19) | flake hunt (Opus) | no data; guess 30-60 min | 19 min | 23:08-23:27 |
| 2026-12-12 | SPEECH-AVAIL: SpeechAvailability over SpeechHost (Python TTSManager.speech_available rule), TTS warning shows; TMP-663 closed (fu21-speechavail 2e0be3c13) | agent fixes | 12-63 min | 11 min | 23:17-23:28 |
| 2026-12-12 | SCRIPTS-FIN: one owner of script load errors by id + engine port, second load deleted; LogicalDeviceVariable lookup, golden logical section (fu21-scriptsfin 418d07a26) | agent fixes | 12-63 min | 23 min | 23:10-23:33 |
| 2026-12-12 | J3-OWN2: DME-HOST list (hardware world, Home photos), merges sensef/wireact/wirescripts/wiretitle/speechavail/phflake/scriptsfin + 4 install lines, pyext build fixed; 440 tests (fu21-j3 a942874a8) | agent (Sonnet) port | no estimate (queue) | 51 min | 22:47-23:38 |
| 2026-12-12 | MAINWIN-STUDY: main window stand-ins (TMP-83/661) study (claude/plans/rust-port-main-window.md) | study (Sonnet) | no data; guess 10-20 min | 7 min | 23:31-23:38 |
| 2026-12-12 | J3-SMOKE: off-screen live check of new installs (2/6 pass, 4 blocked by TMP-83) | test run (Sonnet) | no data; guess 20-40 min | 5 min | 23:39-23:44 |
| 2026-12-12 | LD-LIVE: LogicalDeviceVariable .value live object + ScriptValue::Logical saved number; D105 narrowed to the deleted-control case (fu21-ldlive 71c060406) | agent fixes | 12-63 min | 12 min | 23:34-23:46 |
| 2026-12-12 | CTRL-PICKER: ControlPicker Rust Qt class + picker_state + pickerState call, golden 10 cases from Python, TMP-480 closed (fu21-ctrlpicker 2699b4e6d) | agent (Sonnet) port | 58-67 min | 27 min | 23:28-23:55 |
| 2026-12-12 | MAIN-FACTS: MainFacts replaces NoFacts (input labels, OSC labels, shown names, load_mapping, descriptions), golden from Python; TMP-316 names closed, TMP-740 J3 line (fu21-mainfacts 3e685cee9) | agent (Sonnet) port | 58-67 min | 17 min | 23:40-23:57 |
| 2026-12-12 | CREATE-DECO: LogicalDeviceVariable.create_decorator uses is_valid() as Python; golden decorator field (fu21-createdeco 0eb984373) | agent fixes | 12-63 min | 2 min | 23:58-00:00 |
| 2026-12-13 | MAIN-HEALTH: HealthCount over HealthResults (open rows notFound), program_health(), cant_send_bindings (Python rule), TMP-319 cant-send closed, TMP-765 (fu21-mainhealth 4b53e0a2f) | agent fixes | 12-63 min | 24 min | 23:46-00:10 |
| 2026-12-13 | ENGINE-RUN: RunEvents, run_snapshot/run_stop/switch_mode/follow_open_profile, wait_input, health count; Run runs the window profile incl. unsaved edits; 9 tests incl. races (fu21-enginerun 35cd030db) | agent (Opus) port | no data; guess 60-90 min | 23 min | 23:44-00:07 |
| 2026-12-13 | MODEL-RESET: Device/DeviceList reset always ended + queued nested resets; test fails on old code (fu21-modelreset d1402e052) | agent fixes | 12-63 min | 17 min | 00:02-00:19 |
| 2026-12-13 | RUN-ERR-MSG: show_start_failed over the existing ShowError notice (Python "Could not run the profile."), test (fu21-runerrmsg a84f68006) | agent fixes | 12-63 min | 10 min | 00:19-00:29 |
| 2026-12-13 | DIALOG-FIX: dialog watch answers Qt QML fallback file/folder dialog popups (QQuickFileDialogImpl); smoke Add Script answered (fu21-dialogfix c48538d4c) | agent fixes | 12-63 min | 36 min | 23:56-00:32 |
| 2026-12-13 | MAIN-RUN: MainRun replaces NoRun, RunEvents to Backend, follow_open_profile, one HighlightHolds, Health wired, profile.load reads once, run.start/stop via activate_gremlin; smoke load+run+stop pass (fu21-mainrun 147fd38d3) | agent (Sonnet) port | 58-67 min | 28 min | 00:08-00:36 |
| 2026-12-13 | AUDIO-REFRESH: refresh_audio hands the saved playback mode to the sound host (Python AudioPlayer.refresh), 2 tests (fu21-audiorefresh fe81618c6) | agent fixes | 12-63 min | 12 min | 00:37-00:49 |
| 2026-12-13 | UI-CONTRACT: shared Significance, should_process(event), HighlightEvent.value, follow_editor rule; TMP-810 closed (fu21-uicontract bdf44baec) | agent (Sonnet) port | 58-67 min | 17 min | 00:36-00:53 |
| 2026-12-13 | RUN-E2E: 10 end-to-end tests (Run runs window profile, file replaced/deleted, profile.load once, event order, toolbar mode, carry-through Library/Pack/Reset Devices/History/Restore); no bugs (fu21-rune2e e26fa64ee) | test (Sonnet) | 58-67 min | 16 min | 00:40-00:56 |
| 2026-12-13 | J3-OWN3: merges createdeco, ctrlpicker, mainfacts, modelreset, mainrun, dialogfix, uicontract, audiorefresh, rune2e + profile_qml::install; 495 app tests; smoke load/run/stop/Add Script pass (fu21-j3 6d236abcb) | merge batch (Sonnet) | 40-60 min | 104 min | 00:01-01:45 |
| 2026-12-13 | MAP-PASS: page 14 duplicates (-54 lines), README S/Q recount, TMP summary rebuilt (69 open/40 removed/2 kept), timings duplicate (fu21-j3 196145634) + lead dropped 2 stale lines (77f7c1167) | map pass (Haiku) | no data; guess 15-25 min | 6 min | 01:28-01:34 |
| 2026-12-13 | J3-SMOKE2: off-screen recheck, 6/6 pass, 5 findings | test run (Sonnet) | guess 20-40 min | 12 min | 01:27-01:39 |
| 2026-12-13 | FIX-HL: finding D checked: highlight held during Run matches Python + 05 S131; page 14 note only (fu21-fixhl d0f832605) | agent fixes | 12-63 min | 2 min | 01:40-01:42 |
| 2026-12-13 | CARD-PHOTO: finding E = offscreen has no fonts; QT_QPA_FONTDIR fixes widths; page 14 note only (fu21-cardphoto 878b2b0ce) | agent fixes | 12-63 min | 4 min | 01:41-01:45 |
| 2026-12-13 | FIX-KEYS: one key layout owner (program_key_layout, this PC WinKeyLayout) for test mode too; 4 tests fail on old code; 495 qt app tests (fu21-fixkeys 354e6bafe) | agent fixes | 12-63 min | 12 min | 01:40-01:52 |
| 2026-12-13 | CHECK-BC: findings B, C checked against Python: both match; tests pin them; PY-SHARED-VJOY-TYPE logged (fu21-checkbc e9809028f) | agent fixes | 12-63 min | 18 min | 01:40-01:58 |
| 2026-12-13 | J3-OWN4: merges fixkeys, fixhl, cardphoto, checkbc; 495 app tests, pyext clippy; smoke key names + Add Condition pass (fu21-j3 70b8534ab) | merge batch (Sonnet) | 25-40 min | 9 min | 01:55-02:04 |
| 2026-12-13 | LOG-ERRS: xbox pane errors = outlived editor read after draft discard, fixed (Null, no log); missing-guid line matches Python (counts differ) (fu21-logerrs 242f76397) | agent fixes | 12-63 min | 28 min | 02:03-02:31 |
| 2026-12-13 | FLAKE-COND: condition golden flake = shared outside-edits count via profile_qml::fake::load; private count per model; repro 1/1 before, 3/3 after; whole lib 865 x2 (fu21-flakecond c54704f06) | flake hunt (Opus) | guess 20-45 min | 4 min | 02:31-02:35 |
| 2026-12-13 | J3-OWN5: fu21-flakecond fast-forward into fu21-j3 (logerrs + flake fix); 495 app, 865 ui lib, pyext clippy; smoke no xbox errors (pane open unconfirmed) (fu21-j3 dc359ea99) | merge (Sonnet) | 25-35 min | 7 min | 02:36-02:43 |
| 2026-12-13 | J3-SMOKE3: Map to Xbox pane opens 3x, no xbox errors (LOG-ERRS fix live); Xbox/Target fields read disabled (to check) | test run (Sonnet) | guess 10-15 min | 6 min | 02:43-02:49 |
| 2026-12-13 | XBOX-DISABLED: Map to Xbox fields read "disabled" = Qt style inner TextField of non-editable ComboBox; same reader in Python; note only (fu21-xboxdisabled c1efad2d6) | agent fixes | 12-63 min | 7 min | 02:49-02:56 |
| 2026-12-13 | DOCS-CATCHUP: 11 decisions recorded (S49 rewritten program-wide + knock-on notes), progress 2026-12-13, J3 plan s14, todo 169-172, README gaps recount 134 open, index files (fu21-docscatch c47e922f0) | docs (Sonnet) | guess 30-45 min | 7 min | 04:38-04:45 |
| 2026-12-13 | HOOK-C: OscHost incoming per packet, AppOscHost subscribe_incoming + guard, Search Listen hears OSC; RUST-LISTEN-OSC closed (fu21-hookc e6fc6b66c) | agent fixes | 12-63 min | 8 min | 04:39-04:47 |
| 2026-12-13 | HOOK-B: HookHost (HookPort, RealHooks refused unless real mode, NoHooks, FakeHooks, counted mouse, drain_keys/drain_mouse), os_win Wake set in hook callback; 8+1 tests (fu21-hookb da1743412) | agent (Sonnet) port | 58-67 min | 10 min | 04:39-04:49 |
| 2026-12-13 | HOOK-A: ProgramBus (connect(wants), connect_kind, emit_*; mouse conversion drops unknown), ListenBus + EventFeed deleted, joystick emitted before the module gate; 399 app tests (fu21-hooka a8da98213) | agent (Sonnet) port | 58-67 min | 18 min | 04:39-04:57 |
| 2026-12-13 | COVERAGE-MAP: 268 Python files: 198 ported, 49 hybrid-only, 9 data side, 6 not needed, 6 gaps; 9 ported rows without parity proof (fu21-coverage 8da95dd6f) | study (Sonnet) | guess 30-45 min | 12 min | 04:45-04:57 |
| 2026-12-13 | VALIDATE-CHECK: validate.py = test tool (conftest rule checks after every test, D-TEST-RULES-FAIL); no program caller; recommend Rust test-support helper (user call) | study (Sonnet) | ~5 min | 1 min | 05:00 |
| 2026-12-13 | FLAG-CHECK: spec flags for missing references covered in Rust (picker, health, condition, macro, scripts, unreadable macro steps); gap: 04 S2a "offer to add the control" never built in Python or Rust | study (Sonnet) | guess 10-15 min | 1 min | 05:01-05:02 |
| 2026-12-13 | MODE-LOCK: mode edits refused while running (greyed, silent), stopped-state mode manager, RunningNote onlyRunning; 401 app tests (fu21-modelock 14e6d4a4c) | agent (Sonnet) port | 58-67 min | 26 min | 04:39-05:05 |
| 2026-12-13 | HOOK-D: merged hooka+hookb (one mouse conversion), ProgramRecorderHooks + ProgramSource mouse via HookHost, set_program_hooks static; TMP-662/921 removed (fu21-hookd 9f9a485c0) | agent (Sonnet) port | 58-67 min | 11 min | 04:58-05:09 |
| 2026-12-13 | WATCHDOG: Log When Not Responding on Rust (250 ms beat, 5 s threshold, Python wording, input heartbeat, os_win stall report); TMP-970 (fu21-watchdog 1259dcac6) | agent fixes | 12-63 min | 13 min | 04:59-05:12 |
| 2026-12-13 | OSC-GAPS: TouchOSC .tosc import + bulk capture skip/debounce at Rust owners (core osc_tosc, osc_bulk, model tosc.rs); 44 core + 58 app osc tests (fu21-oscgaps 74a077c33) | agent (Sonnet) port | 58-67 min | 17 min | 04:59-05:16 |
| 2026-12-13 | THREADS-TEST: script_list load_error test thread -> thread::scope; core threads::/script_list:: 18 pass, fmt clean (fu21-threadstest dd7d43095) | lead fix | no timing data; rough guess 3 min | 2 min | 05:16-05:18 |
| 2026-12-13 | HOOK-E: engine builds HookHost, request_drain wake, drain keys+mouse, start at EventListener / stop at S3; 418 app tests (fu21-hooke 8ccc29ef3) | agent (Sonnet) port | 58-67 min | 7 min | 05:10-05:17 |
| 2026-12-13 | DOCS-INDEX: 14 missing plans/README lines + guard checks folder READMEs (plans, audits, program-map); fail 1 -> pass 4 | agent (Haiku) docs | no timing data; rough guess 5-10 min | 2 min | 05:24-05:26 |
| 2026-12-13 | PARITY: 11 parity tests for the coverage map's 9 no-parity helpers + Python golden (make_parity_helpers_expected.py); 3 differences reported (fu21-parity 43b5403a4) | agent (Sonnet) tests | 12-63 min | 12 min | 05:19-05:31 |
| 2026-12-13 | MAP-VERIFY: 24 of 26 unverified coverage rows re-read (15 confirmed, 9 corrected; gaps now 8: + trace_watch, unknown_action_model) (fu21-coverage 5600f4cb7) | agent (Sonnet) read-only study | 12-63 min | 9 min | 05:25-05:34 |
| 2026-12-13 | TEST-RULES: validate.py rule checks as core rules.rs (test-rules feature), run at engine/profile-host world end; 16 rule tests, 399 app tests; 4 fixtures fixed (fu21-testrules 860d03e2f) | agent (Sonnet) port | 58-67 min | 21 min | 05:13-05:34 |
| 2026-12-13 | LOAD-WINDOW: Load Profile action -> RunEvents::run_profile -> Backend.run_profile (window's Stop/open/Run); TMP-760 closed; 3 tests, old-code fail shown (fu21-loadwindow 2551d7a11) | agent (Sonnet) port | 58-67 min | 18 min | 05:19-05:37 |
| 2026-12-13 | ERROR-LOG: read-only study, Python GremlinError logs at construction vs Rust (~300 sites not logging); one-owner recommendation | agent (Sonnet) read-only study | 5-10 min | 2 min | 05:37-05:39 |
| 2026-12-13 | EDIT-LOCK: one guard ProfileModel::refuse_edit over ProfileHost::editing_locked; audit of every S49 path vs Python; Device Pack silent; ID D-04-NO-PROFILE-EDITS-RUNNING (fu21-editlock 392978066) | agent (Sonnet) port | 58-67 min | 37 min | 05:06-05:43 |
| 2026-12-13 | DEV-PATHS: drivers device_paths.rs (hid_instance, DirectInput reader gate) + OutputModule::xbox_slot; TMP-318 closed; golden 48 cases (fu21-devpaths 4ad9721cc) | agent (Sonnet) port | 58-67 min | 14 min | 05:32-05:46 |
| 2026-12-13 | TRACE-GAPS: core trace_timing.rs (probes, 10 s summary, stall line) + trace_watch.rs (OUT OF STEP, quiet stick); hops in wiring/modules; 12 new tests; wiring lines left for test_mode.rs + program.rs (fu21-tracegaps 850b8f1b8) | agent (Sonnet) port | 58-67 min | 14 min | 05:36-05:50 |
| 2026-12-13 | UNKNOWN-ACTION: unknown tags -> UnknownAction.qml + UnknownActionModel, note from unknown_note; 3 tests (fu21-unknownact 195cb8d33) | agent (Sonnet) port | 58-67 min | 18 min | 05:38-05:56 |
| 2026-12-13 | ERR-CONTRACT: error logging contract (ErrorText newtype, 8 constructors, Quiet move, guard scan; step 0 + G1-G5) | agent (Opus) read-only design | 5-10 min | 5 min | 05:49-05:54 |
| 2026-12-13 | LOGS-DUP: app logs.rs uses ui diagnostics_window::normalize_level (old copy failed 3/40 golden rows); app golden test (fu21-logsdup a49086f02) | agent fixes | 3-8 min | 14 min | 05:45-05:59 |
| 2026-12-13 | J3-OWN6: merges docscatch, coverage, hookc, loadwindow, watchdog, oscgaps, threadstest, testrules, parity, editlock + hook/bus/watchdog J3 lines; 547 app, 869 ui, 1245 core; TMP-930/923/970 closed (fu21-j3 864c8e7e6) | merge batch (Sonnet) | 25-40 min | 22 min | 05:44-06:06 |
| 2026-12-13 | Lead: warm build of gremlin_app --features qt in E:/RustBuild/j3 after batch 1 (no sccache) | lead build | ~5-10 min | 51 s | 06:08-06:09 |
| 2026-12-13 | VJOY-LOCK: macro delay, vJoy Behavior, initial axis values refused while running (core edit_settings via refuse_edit, ui setters, QML greyed); Q12 notice + ProfilePort::run_active deleted; spec 04 S49/Q12 (fu21-vjoylock 086cd8be7) | agent fixes | 3-8 min | 19 min | 05:50-06:09 |
| 2026-12-13 | TTS-FLAKE (write-only): cause = two TTS tests shared one temp module folder (testkit kit() name tag+pid); kit_dir adds a counter; 1 test (fu21-ttsflake 6f576f9c1) | agent (Opus) write-only root cause | 5-10 min | 1 min | 06:11-06:12 |
| 2026-12-13 | BUS-CLEAN (write-only): PROGRAM static, set_program_bus, program_bus() and its call/test deleted (fu21-busclean d1be6b7ff) | agent (Haiku) write-only | 3-8 min | 1 min | 06:11-06:12 |
| 2026-12-13 | SMOKE4: off-screen check of batch 1: 4/4 pass (start/exit, edit lock, Load Profile via window, earlier findings), findings F1-F3 | test run (Sonnet) | 10-40 min | 9 min | 06:07-06:16 |
| 2026-12-13 | B2-MERGE (git only, no build): devpaths, tracegaps, unknownact, logsdup, vjoylock into fu21-b2; docs: coverage 0 gaps, D107 (fu21-b2 2528e722d) | merge (Sonnet, write-only) | 25-40 min | 2 min | 06:13-06:15 |
| 2026-12-13 | Batch 2/3 write-only agents (one row per batch, speed-up 5): STARTUP-GREY 1, TRACE-WIRE 6, ERR-STEP0 6, ERR-G1 3, ERR-G2 5, ERR-G3 4, ERR-G4 4, ERR-G5 4, PARITY2 7, WIRE-TAP 2, GATE-DOCS 1, GATE-DELETE 3, GATE-REVIEW 5, LICENCE-GUARD 1, LICENCE-FILL 1, REMOVE-A 3, REMOVE-B 2 min | agents write-only (no cargo) | 3-10 min each | 1-7 min each | 06:11-06:31 |
| 2026-12-13 | B2-BUILD: batch 2 build + tests (core 1260, ui 872, app 549, drivers 92, actions 355), lint, guards; fast-forward fu21-j3 to 2528e722d; 1 known TTS flake (fix in batch 3) | batch build (Sonnet, warm folder, sccache) | 25-40 min | 14 min (build 2 m 13 s) | 06:17-06:31 |
| 2026-12-13 | B3-BUILD: batch 3 build (error logging, trace wiring, parity2, gate docs...): 5 fixes, core 1275, ui 875, app 555, drivers 94, actions 356, os_win 328, scripting 25; old-code proof 2; fu21-j3 2753a24a3 | batch build (Sonnet, warm, sccache) | 25-40 min | 17 min (app build 1m20s) | 06:33-06:50 |
| 2026-12-13 | Batch 4 write-only agents + merges (one row per batch): REMOVE-A 3, REMOVE-B 2, REMOVE-C 7, REMOVE-D 1, MAPPER 9, D31-FIX 2, LICENCE-WIN 3, DOCS-FIX 1, GATE-REF 5, DEBUG-FRAME 2, HYBRID-AUDIT 4, B3-MERGE 3, B4-MERGE 2 min | agents write-only | 3-10 min each | 1-9 min each | 06:27-06:48 |
| 2026-12-13 | GATE-DEL2: deletion follow-ups (generators re-pointed to reference/python, test triage 433 -> 106 kept / 316 deleted / 11 failing, harness -> Rust exe, run_tests --real-vjoy removed, pylint.yml, 1518 map test tags rewritten); fu21-gatedel2 f42fe967d | agent (Python tests, no cargo) | 25-40 min | 34 min | 07:53-08:27 |
| 2026-12-13 | WIRE-HOSTS: options host + bindings notice/watch installed in the program (2 of 4 were missing), python.rs scan guard TMP-990; fu21-wirehosts 1f3194047 | agent write-only (no cargo) | 3-10 min | 5 min | 08:22-08:27 |
| 2026-12-13 | DEVREF-GOLDEN: device_references golden checked from the frozen copy: not stale (the 7 extra entries are load errors the generator header says to drop); nothing committed | agent (Python, no cargo) | 3-10 min | 1 min | 08:29-08:30 |
| 2026-12-13 | B7-BUILD: batch 7 build (ssmdeadlock, qmltypes, oscparity): exes 2m02s, early handover b7_app; core 1307, ui 883/947 qt_base, app 617, os_win 309, actions 322...; fmt 12 files + 3 clippy fixes; old-code proof 3/3 hung at 5 s; fu21-j3 58e8806e5 | batch build (Sonnet, warm, sccache) | 25-40 min | 22 min | 08:08-08:30 |
| 2026-12-13 | DEL2-META: release-workflow tests follow the gate workflow, trace kept out of stdlib list (own module), TMP-319/TMP-985 rows, todo 169 removed (done); fu21-del2meta 0f5ba7cb6 | agent (Python tests, no cargo) | 3-10 min | 1 min | 08:29-08:30 |
| 2026-12-13 | SOUND-FLAKE: close_finished took finished sounds out of playing before closing (stop could cancel a closing sound again); deterministic hook test; fu21-soundflake d3131c974 | agent write-only (no cargo) | 3-10 min | 1 min | 08:31-08:32 |
| 2026-12-13 | DEL2-GEN: hook-off line in 4 generators, proc_tree in 2 generators + 2 tests, 2 stale guard exceptions removed; fu21-del2gen 3e5bad3cc | agent (Python tests, no cargo) | 3-10 min | 4 min | 08:28-08:32 |
| 2026-12-13 | B9-MERGE: gatedel2 merged onto batch 8 (3 conflicts), TMP-990 test removed, guards 15 pass; fu21-b9 1f50786e5 | merge agent write-only | 2-9 min | 3 min | 08:31-08:34 |
| 2026-12-13 | COMMENT-SWEEP: 39 files, hybrid/pyext/python.rs comments reworded; found live hybrid-only code left (facade.rs, Origin::Python/subscribe_bridge, config hooks); fu21-b9 11c8cb112 | agent write-only | 3-10 min | 1 min | 08:34-08:35 |
| 2026-12-13 | Switch user test program b7 -> b8 (file.exit via control API, start b8_app on early_profile copy, tracing on); b7 ran 08:10-08:36 with tracing on, no freeze | lead step | ~1 min | 1 min | 08:36-08:37 |
| 2026-12-13 | HYB-UI: qt_guard.rs + shim qt_build_version/qtcore_path deleted, Origin::Python test uses switched, facade.rs kept (live python_exception); fu21-hybui fae9a2519 | agent write-only | 3-10 min | 2 min | 08:36-08:37 |
| 2026-12-13 | HYB-CORE: Origin::Python, subscribe_bridge, use_recorder, at_time, set_folder(+_error), Config::unloaded/history_view, StoreEnv::saved deleted; python_name, WriteFn, on_change, ModuleHistoryPort kept (live); fu21-hybcore e79ee3ec4 | agent write-only | 3-10 min | 3 min | 08:36-08:39 |
| 2026-12-13 | J3-SWITCH: gate prep audit: 12 TMP rows open (all with live markers in app crate), flag not set | agent read-only | 3-10 min | 1 min | 08:40-08:41 |
| 2026-12-13 | TMP-SHELL: TMP-80 (keep-running switch, missing-screens check) and TMP-93 (diag window state) removed; TMP-90 real gap (ProgramProfileEnv lacks 6 hooks); fu21-tmpsh c888ea3f4 | agent write-only | 3-10 min | 1.5 min | 08:41-08:42 |
| 2026-12-13 | TMP-WIRES: TMP-59/481/316/922 removed (condition_changed path, bus virtual stream deleted); layout pages lack input names (02 S10 gap); fu21-tmpwr fdef5fd8c | agent write-only | 3-10 min | 4 min | 08:41-08:45 |
| 2026-12-13 | TMP-RUNTIME: TMP-37/38/39/52/63 removed (Runtime::build + AppContext deleted, allows narrowed to the headless build); no real gaps; fu21-tmprt 0d19d63fe | agent write-only (Opus) | 10-20 min | 4 min | 08:41-08:45 |
| 2026-12-13 | LAYOUT-NAMES: layout pages world gets the program input names (02 S10); fu21-laynames c3cced6f6 | agent write-only | 3-10 min | 1 min | 08:46-08:47 |
| 2026-12-13 | TMP90-WIRE: 6 ProfileEnv hooks wired (osc_lookup, other_path, trace, alias_name, module_name, write_module_file) with 6 tests; TMP-90 narrowed to the search index Device Library source; fu21-tmp90 4676e5c56 | agent write-only | 15-20 min | 7 min | 08:43-08:50 |
| 2026-12-13 | CODE-A: code audit pages 01/02/04 (5 not wired, 2 missing, 1 differs; ~60 OK) | audit agent read-only (Sonnet) | no data; guess 30-60 min | 12 min | 08:48-09:00 |
| 2026-12-13 | B8-BUILD: batch 8 build (lockfix, lockfix2, lockguard, oscrx, sidefix, wirehosts): exes 2m45s (QMAKE needed), early handover b8_app 08:34; core 1316, ui 883/948, app 623, os_win 332, actions 358; fmt + 1 compile fix; old-code proof 5 of 7 (2 tests prove nothing); clippy blocked by LOCK-GUARD drop lints (78+ sites); fu21-j3 NOT moved; fu21-b8 bc5d73126 | batch build (Sonnet, warm, sccache) | 25-40 min | 31 min | 08:31-09:02 |
| 2026-12-13 | CI-CHECK: 4 workflows read on fu21-b9; 2 NO items (gh_pages $default-branch placeholder, pylint native/*.py glob) | audit agent (Haiku) | no data; guess 5-10 min | 2 min | 09:03-09:05 |
| 2026-12-13 | WIN-AUDIT: 27 windows from 41 commands off-screen (test mode); no unknown types/NaN; 2 binding loops, driver-state disagreement, 2 commands open nothing, 6 layout oddities, no Test Stick module; guard test proposal | audit agent (Sonnet) | no data; guess 30-60 min | 16 min | 08:48-09:04 |
| 2026-12-13 | CODE-C: code audit pages 07-13 (7 not wired, 1 differs, 2 dead-code groups) | audit agent (Sonnet) | no data; guess 30-60 min | 20 min | 08:48-09:08 |
| 2026-12-13 | LINT-FIX: drop_tightening allowed with note; 13 match/if-let lock sites release before the body (log had no clippy locations, found by reading); fu21-lintfix 5209bbede | agent write-only | 3-10 min | ~3 min | 09:07-09:09 |
| 2026-12-13 | PROOF-SSM: switch-off/shutdown test now arms a listener probe calling hold_now (old code ran listener.stop under the lock); fu21-proofssm e3534a7d8 | agent write-only | 3-10 min | ~3 min | 09:07-09:09 |
| 2026-12-13 | CODE-B: code audit pages 03/05/06 (7 not wired, 3 missing, 5 differs; 44 OK lines; 22 action runtimes unverified) | audit agent (Sonnet) | no data; guess 30-60 min | 24 min | 08:48-09:12 |
| 2026-12-13 | PROOF-SIDE: side-panel test cuts the real restoreSides/shownWidth from QML; no host -> NaN on old code, 260 on new; fu21-proofside 3dc07f7c1 | agent write-only | 3-10 min | ~2 min | 09:09-09:11 |
| 2026-12-13 | WIN-GUARD: native/crates/app/tests/window_audit.rs (opens every command window off-screen, fails on qt.log problems/NaN/zero sizes; KNOWN list TMP-995 K1-K5); 6 control API additions proposed; fu21-winguard 7d1f3cb48 | agent write-only (Sonnet) | no data; guess 15-30 min | 7 min | 09:09-09:16 |
| 2026-12-13 | WALK-B: behaviour walk pages 03/05/06 (sample ~60 driven: 1 FAIL Add Action order/priorities, 3 UNCLEAR, 41 PASS, 14 not testable) | audit agent (Sonnet) | no data; guess 30-60 min | 18 min | 08:58-09:16 |
| 2026-12-13 | B9-CHECK: batch 9 cargo check (no qt + 4 qt), fmt, clippy (two lints off) all pass after 2 fix commits; map_store golden expects removed saved events; fu21-b9 28fe5bb40 | compile check (Sonnet, warm) | no data; guess 5-15 min | 16 min | 09:02-09:18 |
| 2026-12-13 | WALK-A: behaviour walk pages 01/02/04 (~1/4 of 458 ids driven: 133 PASS, 8 FAIL, 5 UNCLEAR, 187 not testable, 126 not reached) | audit agent (Sonnet) | no data; guess 30-60 min | 27 min | 08:52-09:19 |
| 2026-12-13 | SAVED-GOLDEN: map_store/modules tests record saved via HostHooks::saved -> refresh_output; goldens unchanged; fu21-savedgolden 870c52ccf | agent write-only | 3-10 min | 1 min | 09:18-09:19 |
| 2026-12-13 | F-DIALOGS: refused save -> error box (store_env + modules_world), start-up LD/OSC warnings told once; fu21-fdialogs ac92e29cc | agent write-only (Sonnet) | 10-20 min | 2 min | 09:25-09:27 |
| 2026-12-13 | F-CRASH: crash.log panic hook + crash dump installed after logs open; tray state reader set; fu21-fcrash eec863f97 | agent write-only (Sonnet) | 10-15 min | 2 min | 09:25-09:27 |
| 2026-12-13 | F-EXPORT: ProgramWires key_layout + osc_target_name (exports keep keyboard conditions, Send OSC names); fu21-fexport 9bad94d88 | agent write-only (Sonnet) | 3-10 min | 2 min | 09:25-09:27 |
| 2026-12-13 | WALK-C: behaviour walk pages 07-13 (~52 PASS, 3 FAIL: Export hang, Insert>Shape freeze, refused-save text; 8 UNCLEAR; ~330 not testable: OSC off in test mode) | audit agent (Sonnet) | no data; guess 30-60 min | 21 min | 09:06-09:27 |
| 2026-12-13 | F-OSC: always-listen step part, rebind on settings notices, error dialog, profile OSC refresh, settings trace line; fu21-fosc 126341133 | agent write-only (Sonnet) | 15-25 min | 4 min | 09:24-09:28 |
| 2026-12-13 | F-SEARCH: Device Library source registered in the search index once the Library exists; TMP-90 removed; fu21-fsearch bece08acd | agent write-only (Sonnet) | 3-10 min | 2 min | 09:27-09:29 |
| 2026-12-13 | F-DEFAULTS: action priorities filled at start + Reset to Default, new-action defaults from Options, Map to Logical Device makes its control; fu21-fdefaults be77e1bde | agent write-only (Sonnet) | 15-20 min | 4 min | 09:25-09:29 |
| 2026-12-13 | F-SOURCES: Told sends cantSendChanged/showError/showNotification via hub, 6 triggers, Send OSC + Xbox editors follow 3 notices; fu21-fsources e533cb280 | agent write-only (Sonnet) | 15-25 min | 5 min | 09:25-09:30 |
| 2026-12-13 | F-LOG: Run start/stop trace + system log lines, slow-step marks (run_log.rs), Program trace snapshot registered, hourly last-mode flush; fu21-flog e2c14ad2a | agent write-only (Sonnet) | 15-25 min | 5 min | 09:25-09:30 |
| 2026-12-13 | F-DEVCHANGE: device change reaches the main window (queued to main thread) and the Run follows Device change behavior (rule already existed, was unwired); fu21-fdevchange 756920beb | agent write-only (Opus) | 20-35 min | 6 min | 09:24-09:30 |
| 2026-12-13 | W-LOOPS: SSM tab-bar loop and keysHere loop fixed, pool filter capped; K1/K2 off the guard list; palette (K4) and configureOutput (K5) stopped for a live check / by spec; fu21-wloops 38371fd96 | agent write-only (Sonnet) | 15-25 min | 3 min | 09:29-09:32 |
| 2026-12-13 | F-API: spec 13 S52-S54 first; window.read visible/opacity/open/panelWidth, popups in window.list, qt.log call; guard uses them; fu21-fapi c0419e036 | agent write-only (Sonnet) | 20-35 min | 5 min | 09:27-09:32 |
| 2026-12-13 | F-CURVE: Response Curve dot follows the claimed module feed (engine), not the raw bus; fu21-fcurve 0b52c1ddd | agent write-only (Sonnet) | 3-10 min | 2 min | 09:31-09:33 |
| 2026-12-13 | W-LAYOUT: Library footer + Find-bar running note elide inside the window (layout_qml_tests); Home cards, Device Info column, Appearance default stopped (same as Python; need decisions); fu21-wlayout 296d98dff | agent write-only (Sonnet) | 15-25 min | 5 min | 09:29-09:34 |
| 2026-12-13 | F-TESTMODE: Test Stick module seeded at test-mode start, Input Tester test launcher (K3 off), guard finds packaged qt/plugins; fake driver state stopped (spec 13 S47); fu21-ftestmode 64c331ee6 | agent write-only (Sonnet) | 15-25 min | 4 min | 09:30-09:34 |
| 2026-12-13 | F-CLEAN: 7 dead functions deleted, CI lines (pylint glob, gh_pages manual comment, ci.yml comment); Python gremlin_ctl stopped (in-process client users need a design choice); fu21-fclean 1a4fb652f | agent write-only (Sonnet) | 20-30 min | 3 min | 09:32-09:35 |
| 2026-12-13 | F-RUN: switched-on state flips during a Run, keep-alive option, module reload at Run start + config changes during a Run, 2 log strings, Xbox pad label; fu21-frun ac527af64 | agent write-only (Opus) | 20-35 min | 10 min | 09:25-09:35 |
| 2026-12-13 | OSC-TM: test.osc_loopback (127.0.0.1, OS-picked port, test mode only), spec 13 S32/S55; fu21-osctm 212a419b0 | agent write-only (Sonnet) | no data; guess 20-30 min | ~2 min | 09:34-09:35 |
| 2026-12-13 | F-UI17: calibration missing-key errors gone, (Paused) via activityChanged, Options names via KEY_TITLES + vJoy heading, state.mode from the window; S38 Info line left (modules.rs); fu21-fui17 1e972bbf9 | agent write-only (Sonnet) | 15-25 min | 7 min | 09:30-09:37 |
| 2026-12-13 | F-EXPORTHANG: Export Device hang = same-thread re-lock of the open profile; ProfileHost lend keeps the device list per thread; dbghelp stack reader; fu21-fexporthang 7f75401f7 | root-cause agent (Opus) | 20-40 min | 9 min | 09:28-09:37 |
| 2026-12-13 | F-LIBTHREAD: Python responsive()/background() ported for saved-profile file work (event loop turns, input waits); pack writes and Move stopped (Library lock not re-entrant); fu21-flibthread 90a385aa4 | agent write-only (Opus) | 20-35 min | 10 min | 09:27-09:37 |
| 2026-12-13 | F-CALINFO: once-per-axis "No calibration data" Info line; Options raw-names golden edit recorded (python-bug-log, differences, generator note); fu21-fcalinfo 239cd036c | agent write-only (Sonnet) | 3-10 min | 1 min | 09:37-09:38 |
| 2026-12-13 | OSC-BT: test/behaviour/test_osc.py (25 run + 6 skipped with reasons) + osc_support.py over test.osc_loopback; 31 page 09 tags; fu21-oscbt 5344731cc | agent (Python tests, no cargo) | no data; guess 25-40 min | 6 min | 09:34-09:40 |
| 2026-12-13 | F-DRIVERS: test mode seeds the three fake drivers installed (seed_installed), spec 13 S47 updated; fu21-fdrivers 8914ea9f1 | agent write-only (Sonnet) | 3-10 min | 1 min | 09:39-09:40 |
| 2026-12-13 | F-PYCLIENT: Python gremlin_ctl/ deleted; test/ctl_client.py + tools/gremlin_mcp/mcp_ctl_client.py (two identical copies); users, pyproject, pylint, guards, page 13 updated; fu21-fpyclient 72e67c4aa | agent (Python, no cargo) | 20-30 min | ~2 min | 09:39-09:41 |
| 2026-12-13 | MAP-1: pages 03/05/06/13 gaps closed + files/tests, 13 S32 seeded module, K5 to OPENS_NOTHING (KNOWN = K4 only), Spec-line ids found for F-DIALOGS/F-EXPORT; fu21-map1 f0282ec3e | docs agent (Sonnet) | 10-20 min | 4 min | 09:37-09:41 |
| 2026-12-13 | MAP-2: pages 02/04/08 lines, page 13 owners -> Rust, Spec-line corrections on 14, one pipe client in tools/ (test/conftest path), osc_support import fixed; configureOutput no-card statement missing; fu21-map2 9174f3717 | docs agent (Sonnet) | 15-25 min | 5 min | 09:43-09:48 |
| 2026-12-13 | RELNOTES: release-notes/DRAFT-next.md on fu21-relnotes (not merged: the program shows release-notes/); version undecided | docs agent (Sonnet) | no data; guess 15-25 min | 2 min | 09:47-09:49 |
| 2026-12-13 | F-PACKBG: pack Save/Import/Export and Move file work in background without the Library lock; lock guard counts background(); fu21-fpackbg 73f555a87 | agent write-only (Opus) | 15-30 min | 10 min | 09:39-09:49 |
| 2026-12-13 | PKG-PREP: packaging readiness audit + checklist (blocker action_plugins not packaged) | audit agent (Sonnet) | no data; guess 10-20 min | 6 min | 09:47-09:53 |
| 2026-12-13 | OSC-SWITCH: OSC test mode switch + Send test message (one owner with test.osc_loopback; /gremlin/osc-test-mode), Trace tab block, Monitor/Home status, spec 09 S178-S180, 01 S200, Help, glossary; fu21-oscswitch 488c7077c | agent write-only (Sonnet) | no data; guess 30-45 min | 7 min | 09:43-09:50 |
| 2026-12-13 | PKG-FIX: action_plugins packaged (DATA_DIRS, required_files) + scan test for every root folder the program loads; .iss comments; 5 unshipped licence files deleted; fu21-pkgfix f5705c017 | agent (Python, no cargo) | 10-20 min | 3 min | 09:51-09:54 |
| 2026-12-13 | MAP-3: pages 01/09/10 gap closures + file/test lines; release-notes draft adds OSC test mode + 13 fixes; fu21-map3 93d67dfe9, fu21-relnotes b5fbf1a90 | docs agent (Sonnet) | 15-20 min | 3 min | 09:52-09:55 |
| 2026-12-13 | F-SHAPE: Insert>Shape/Line freeze = a hover watcher placed inside the menu list became a row whose size fed the list layout (endless layout); watcher moved onto the popup; window guard test; fu21-fshape 2f47f54e1 | root-cause agent (Opus) | 20-40 min | 30 min | 09:28-09:58 |
| 2026-12-13 | QT-ADDON: qt_fetch --addons-only + 4 tests; qtimageformats 811 KB downloaded, SHA-1 ok, bin unchanged; fu21-qtaddon d58f56679 | agent (Python, no cargo) | 3-10 min + 1-2 min download | ~2 min | 09:58-09:59 |
| 2026-12-13 | B9-CHECK2: batch 9 compile/fmt/clippy all pass after 2 rounds (merge slips: misplaced emit_signal, nested tests, missing fields; ~25 scrutinee sites; ProgramOutside args); fu21-b9check2 1a31d6cac | compile check (Sonnet, warm) | no data; last 16 min | 25 min | 09:44-10:09 |
| 2026-12-13 | BATCH-DEPLOY: tools/deploy_batch.py + 7 tests (after b9_app shipped without QtQuick); fu21-batchdeploy c78abdd6b | agent (Python) | 3-10 min | 2 min | 10:19-10:21 |
| 2026-12-13 | FX-OSCTRACE: test filtered on area "Setup" but the tracer names it "Setup and files"; test fixed, program fine; fu21-fxosctrace 4c1d7a9d0 | agent fix write-only (Sonnet) | 3-10 min | <1 min | 10:28 |
| 2026-12-13 | FX-THREADS: test helper pumped() in core library.rs used std::thread::spawn; now threads::start; fu21-fxthreads 8f8cce110 | agent fix write-only (Sonnet) | 3-10 min | 3 min | 10:28-10:31 |
| 2026-12-13 | FX-SENS: no math changed b8->b9; best guess cubic() t.powi(3) -> powf(3.0) (Python pow); unverified; fu21-fxsens 86f7a8b1f | agent fix write-only (Sonnet) | 3-10 min | ~1 min | 10:29-10:30 |
| 2026-12-13 | FX-HEALTH: count 4 vs 3 was a test race (late refresh_sources notices); test waits for the index threads; fu21-fxhealth 07992e241 | agent fix write-only (Sonnet) | 3-10 min | 1 min | 10:28-10:29 |
| 2026-12-13 | FX-LAYOUTQML: cause not found by reading; test now reports the QML error/exception instead of an empty parse, finds the note by objectName; fu21-fxlayoutqml 430387244 | agent fix write-only (Sonnet) | 3-10 min | 3 min | 10:29-10:32 |
| 2026-12-13 | FX2-OWNERS: 2 tests: device.json added; deliberate damage marked rules_off; fu21-fx2owners b2aba2d83 | agent fix write-only (Sonnet) | 3-10 min | 1 min | 10:42-10:43 |
| 2026-12-13 | FX2-WIRES: test loaded the profile without action rules so the write hooks never ran; now loads with rules; fu21-fx2wires 5a620ce3d | agent fix write-only (Sonnet) | 3-10 min | 1 min | 10:42-10:43 |
| 2026-12-13 | FX2-SEARCH: 3 tests: settings registry not registered in the test worlds; made-up module folder removed before the rules check; fu21-fx2search a0af7b481 | agent fix write-only (Sonnet) | 3-10 min | 1 min | 10:42-10:43 |
| 2026-12-13 | FX2-RUNLOG: 3 tests: trace header lines filtered, OSC area name "Setup and files", loopback test polls the manager (hedge); fu21-fx2runlog 27448994b | agent fix write-only (Sonnet) | 3-10 min | 3 min | 10:42-10:45 |
| 2026-12-13 | W-LOOP2: SSM tab bar loop was inside TabBar (implicitWidth from tabs sized by the bar); tabs sized from the parent; checked live (3 loop lines -> 0); fu21-wloop2 1ba3a4ddf | agent fix + live QML check (Sonnet) | 3-10 min per try | 2 min | 10:49-10:51 |
| 2026-12-13 | HARNESS-QT: behaviour harness finds the off-screen Qt plugin (same order as the window guard) and skips with a reason if none; 7 tests; fu21-harnessqt 2d283bf87 | agent fix (Python) | 3-10 min | 1 min | 10:52-10:53 |
| 2026-12-13 | F-TRAYCLOSE: X hid to tray correctly but Qt auto-quit (quitOnLastWindowClosed / quit lock) with no visible window; tray turns both off while installed; test; fu21-ftrayclose 79d4a949d | root-cause agent (Opus) | 20-40 min | 10 min | 10:45-10:55 |
| 2026-12-13 | FX3: last 3 app tests were test faults (loopback wait counted pump rounds not time; OSC device.json id form; test XML lacked action-label/activation-mode), all pass in j3b with old-code checks; fu21-fx3 74308c0bb | agent with cargo in spare folder (Opus) | no data; guess 25-45 min | 12 min | 10:48-11:00 |
| 2026-12-13 | OSC-E2E: OSC behaviour suite 12 pass/13 fail -> 25 pass/7 skip; program fix: test-mode OSC sends go out while loopback is on (TestModeOsc); rig/test fixes (baseline, trace category, wait_for, clock step, deadzone, UDP reset); 2 spec questions; fu21-osce2e 1a22f90e7 | agent with cargo in spare folder (Opus) | no data; guess 30-50 min | 14 min | 10:53-11:07 |
| 2026-12-13 | OSC-LOCAL: spec 13 S32 clause + S56; test-mode loopback sends only to 127.0.0.1/::1 (UdpOscSender loopback_only), refused + traced; test; fu21-osclocal a8f4f0d8f | agent write-only (Sonnet) | 3-10 min | ~2 min | 11:08-11:10 |
| 2026-12-13 | MAP-4: page 07 + 12 batch 9 map lines; release-notes draft +4 fixes; fu21-map4 33757a1de, fu21-relnotes f4d7a70a7 | docs agent (Sonnet) | 10-15 min | 3 min | 11:10-11:13 |
| 2026-12-13 | F-FINDPOOL (batch 10, held): find-filters-pool option (off) + findInPool (scroll + light, filter kept), spec 07 S163, Help, glossary; 2 tests; goldens hand-edited; placement after Chip only (no sub-option indent); fu21-ffindpool 9447ef808 | agent write-only (Sonnet) | 3-10 min | 4 min | 11:18-11:22 |
| 2026-12-13 | VOICE-STUDY: Voice Settings plan (engines, downloads, licences, privacy, draft spec, 9 questions) | study agent (Sonnet) | no data; guess 20-35 min | ~4 min | 11:21-11:25 |
| 2026-12-13 | F-SUBOPT (New features): sub-options in the Device Map Options pane (OptionDef parent; Find axes + pool box under Press to find, indented, greyed), spec 01 S201, 07 S163; 2 tests; options_golden hand-edited; fu21-fsubopt 3fdf40ece | agent write-only (Sonnet) | no data; guess 10-20 min | 4 min | 11:24-11:28 |
| 2026-12-13 | V-CONTRACT (New features, plan only): Voice Settings spec (09 S181-S193, 01 S201, 05 S182, glossary) + contract + 6-agent split; nf-voice 4c4de5016; 3 questions | agent plan/contract (Opus) | no data; guess 15-30 min | 13 min | 11:33-11:46 |
| 2026-12-13 | V-CONTRACT follow-up: Voice Settings pointer line renumbered S201 -> S202 (clash with sub-options rule); Kokoro count 29 -> 28 in the study; nf-voice 3e3380694 | agent doc fix (Opus) | no data; guess ~2 min | ~2 min | 11:48-11:50 |
| 2026-12-13 | Lead: verify voice pin claims (HF + GitHub API metadata reads, no downloads) | lead check | no data; rough guess 5 min | 3 min | 11:51-11:54 |
| 2026-12-13 | K4-PALETTE: palette closes (Esc twice, S134); K4 was the audit driving it; window_audit KNOWN list removed, palette step added, TMP-995 removed; fu21-k4 8461fb4fa; test code only, not compiled | Opus investigation (live run) | 5-10 min | 5 min | 11:47-11:52 |
| 2026-12-13 | B9-BUILD: batch 9 merge + build + every crate + guards + window guard + behaviour/OSC + old-code proofs; fu21-j3 -> c32c82fcd | batch build (Sonnet) | 25-40 min | ~115 min | 10:10-12:05; fixer merges and proofs added time; cargo clean after stale old-code artifacts |
| 2026-12-13 | Lead: voice pins + credits filled into the contract from GitHub/HF metadata (no downloads); nf-voice | lead doc work | 5-10 min (rough guess) | 6 min | 11:53-11:59 |
| 2026-12-13 | B9-BUILD K4 step: fu21-j3 -> fu21-k4 8461fb4fa, window_audit 5/5, fmt/clippy clean, 3 guards | batch build step (Sonnet) | ~8 min | 1 min | 11:53-11:54 |
| 2026-12-13 | Lead: J3 gate switch (flag on fu21-j3, 0 open rows, 9 guard tests pass); 28b300d25 | lead step | no data; rough guess 5 min | 2 min | 11:55-11:57 |
| 2026-12-13 | VER-2: version 2.0.0 + release-notes/2.0.0.md (approved text) on fu21-j3 fa1262f5a; no golden changes (fixed values); 90 Python tests pass | agent fix (Sonnet) | 3-8 min | 1 min | 11:56-11:57 |
| 2026-12-13 | PKG-BUILD: release build of the 4 programs at fu21-j3 fa1262f5a (2.0.0), 0 warnings; copied to E:/RustBuild/batch-2.0.0-release; version resource 2.0.0 | release build (Sonnet), warm deps | ~16 min (2026-12-12 row) | 3 min (cargo 2m09s) | 11:58-12:01; warm deps make the release build ~2 min, not 16 |
| 2026-12-13 | MAP-REL: pre-release map check on fu21-j3: 8 wrong facts, 5 stale counts, 5 stale wording; no open OT items | read-only study (Sonnet) | 5-10 min | 4 min | 11:57-12:01 |
| 2026-12-13 | PRMAP5: map guard reads section-2 tables and gone folders; fails on fu21-j3 with 170 paths; fu21-prmap5 472cb6db6 | agent test fix (Sonnet) | 3-8 min | 1 min | 12:02-12:03 (agent reported 12:15; its clock was wrong, run took 60 s) |
| 2026-12-13 | PRMAP1: map pages 01-03 (52 deleted-file rows re-marked, J2W6/J2W1A closed, stricter guard 0 on its pages); fu21-prmap1 4e10fdbd5 | agent docs (Sonnet) | 3-8 min | 4 min | 12:02-12:06 |
| 2026-12-13 | PRMAP4: page 14 (7 gaps closed, 51 deleted paths marked) + claude/README.md (whats_new owner); fu21-prmap4 160fa361a | agent docs (Sonnet) | 3-8 min | ~4 min | 12:02-12:06 |
| 2026-12-13 | PRMAP2: map pages 04-06 (deleted rows marked, NO-MODE-EDITS-RUNNING/J2W6/QMLPROFILE-VJOY-PORT closed); fu21-prmap2 018922720 | agent docs (Sonnet) | 3-8 min | ~4 min | 12:02-12:06 |
| 2026-12-13 | PRMAP3: map pages 07-13 (66 deleted rows marked, ~40 paths, J2W6/J2W9B/DMEHOST/H23-QT-PICTURES/J2W1A/RUST-WINDOW-TOOLS closed); fu21-prmap3 b686bef86 | agent docs (Sonnet) | 3-8 min | ~6 min | 12:02-12:08 |
| 2026-12-13 | RECOUNT: program map README recount (S 1586, Q 183 with 05 CF-1, open gaps 134 -> 115, eleven crates, 2.0.0 log entry); fu21-j3 335816342 | agent docs (Sonnet) | 3-8 min | 3 min | 12:10-12:13 |
| 2026-12-13 | SPEC-FIX: 01 S152 (four Rust programs), 13 S38 (window_calls.rs), 14 S1 (eleven crates) + page 01 rows 60-61; fu21-specfix c75e37910 | agent docs (Sonnet) | 3-8 min | 2 min | 12:12-12:14 |
| 2026-12-13 | PKG-CHECK: package_native from fu21-j3 (exit 0, 123 MB, 62 names), check 4 Python zip pin matched, check 2 all plugins from the package (main + Input Tester), ctl ping ok | packaging checks (Sonnet) | no data; rough guess 5-10 min | 3 min | 12:12-12:15 |
| 2026-12-13 | PAL-ESC: one Esc closes the Command Palette (leaveTextOnEscape false on the search box), source pin + window_audit one Esc, live check old/new; fu21-palesc a72b8cb39 | agent fix (Sonnet) | 3-8 min | 3 min | 12:12-12:15 |
| 2026-12-13 | V-KOKORO: 28 Kokoro voices over the neural engine, speaker ids from the sherpa docs; found sherpa-onnx v2.x removed espeak-ng; nf-v-kokoro e4427a197 | agent feature (Sonnet), write-only | no data; guess 15-30 min | ~4 min | 12:17-12:20 |
| 2026-12-13 | V-DOWNLOAD: voice download owner (pins, checksum, tar.bz2 unpack with safety checks, cancel, remove), 22 tests, Fetch seam; nf-v-download 57acdbaad | agent feature (Sonnet), write-only | no data; guess 15-30 min | ~5 min | 12:17-12:22 |
| 2026-12-13 | MAP-TIDY: stale map leftovers (01 leave-text row, 14 K4 superseded, J2W1A-INSTALL, ENGINE-RUN (a), INPUT-TESTER-LINK closed, 13 CTL-TEST-MODE-VERSION gap; README 114 open); fu21-maptidy 5bde99ce0 | agent docs (Sonnet) | 3-8 min | ~3 min | 12:17-12:20 |
| 2026-12-13 | V-PIPER: sherpa-onnx loader (libloading, v1.13.8 layouts), neural engine shell, 16 Piper voices, 13 tests; nf-v-piper fc3ca1ef8 | agent feature (Opus), write-only | no data; guess 15-30 min | ~10 min | 12:17-12:27 |
| 2026-12-13 | PKG-2: window_audit 5/5, fmt/clippy clean, 22 Python guards, repackage, installer 2.0.0 built (70.4 MB, ISCC 21 s); PAL-ESC source pin failed (400-char window too short) | batch build + installer (Sonnet) | ~10 min (sum of rows) | 10 min | 12:16-12:26 |
| 2026-12-13 | V-PIPER follow-up: model-lock wait bounded at 12 s (fails to the Windows voice), 1 test; nf-v-piper de2160822 | agent fix (Opus) | 3-8 min | ~1 min | 12:27-12:28 |
| 2026-12-13 | V-OPTIONS: Voice Settings section (backend, model, QML, confirm, pointer), old voice row removed, golden hand-edited, Help + licences, ~20 tests; nf-v-options 0e7631e67 | agent feature (Sonnet), write-only | no data; guess 15-30 min | ~11 min | 12:17-12:28 |
| 2026-12-13 | Lead: PAL-ESC pin window 400->800, rerun window_loops_tests 4/4 (warm); merged fu21-maptidy | lead fix + test | ~2 min | 3 min | 12:27-12:30 |
| 2026-12-13 | Lead: uninstall 1.1.3 by hand (unins000 /VERYSILENT, exit 0, vJoy kept) + silent install 2.0.0 (exit 0, version.json and exe 2.0.0, no driver run, vJoy "same") | lead install | no data; rough guess 3-5 min | 2 min | 12:28-12:30 |
| 2026-12-13 | V-EDGE: Microsoft online engine (WinHTTP WebSocket, Sec-MS-GEC v2 token, frames, voice list cache, built-in 8 voices), 27 tests; nf-v-edge 2dd8c6fe9 | agent feature (Opus), write-only | no data; guess 15-30 min | ~14 min | 12:17-12:31 |
| 2026-12-13 | V-CORE: voice types, settings keys, speech owner (engine choice, fallback, Test voice), shared player, WinRT engine, app wiring, Cargo deps, golden hand-edit, ~21 tests; nf-v-core 074589604 | agent feature (Opus), write-only | no data; guess 15-30 min | ~15 min | 12:15-12:30 |
| 2026-12-13 | Lead: closed the batch 9 test program (pid 32228) with file.exit for the live test | lead step | seconds | <1 min | 12:30 |
| 2026-12-13 | Lead: tag v2.0.0-snapshot, merge 8 New features branches into fu21-j3 (3 conflicts: README counts ours, page 09 both lines, settings tests both kept) -> 52eefe0e5; live log window on side screen | lead merge | no data; rough guess 5 min | 4 min | 12:34-12:38 |
| 2026-12-13 | NF-NOTES: release-note draft for the New features (DRAFT-new-features.md), Esc line as "also since 2.0.0"; fu21-nfnotes d23654708 | agent docs (Sonnet) | 3-8 min | 1 min | 12:37-12:38 |
| 2026-12-13 | NF-MAP: New features on the program map (09 file list, 01/05/07/14 rows, README S 1603, open gaps 117, new gap TTS-PITCH-NOTE); fu21-nfmap af8b889a6 | agent docs (Sonnet) | 5-10 min | 6 min | 12:38-12:44 |
| 2026-12-13 | PITCH-NOTE: "Only Windows voices use Pitch." under the TTS editor Pitch row + source pin; fu21-pitchnote 6ece09da5 (gap was on fu21-nfmap, not on its base: reconcile at merge) | agent fix (Sonnet) | 3-8 min | 2 min | 12:46-12:48 |
| 2026-12-13 | REL-CHECK: hand-run Release check workflow (workflow_dispatch, contents read, reads assets + version resources) + 4 safety tests; fu21-relcheck 263d35c12 | agent CI (Sonnet) | rough guess 15-30 min | 1 min | 12:51-12:52 |
| 2026-12-13 | REL-STYLE: 2.0.0 notes + DRAFT-next in RecompLauncher style (### icon sections, renderer rule), RELEASING.md 11 steps, CHANGELOG.md; found release-exe.yml publishes without a draft; fu21-nfnotes 3e36b040d | agent docs (Sonnet) | rough guess 10-15 min | ~2 min | 12:51-12:53 |
| 2026-12-13 | WN-SPEC: proposed spec for the full changelog window (01 S183 reworded, S203-S203f, S204 switch, S121) + glossary rows + 7 questions; fu21-wnspec 707c9c7f6 | spec draft (Opus) | rough guess 10-20 min | ~5 min | 12:52-12:57 |
| 2026-12-13 | WN-SPEC2: What's New spec approved into page 01 (S183/S121 reworded, S203-S203f, S204), gap WHATS-NEW-CHANGELOG-UNBUILT, section 12 rows, glossary; fu21-wnspec 966d62e24 (README counts from the 2.0.0 base: recount at merge) | agent docs (Sonnet) | 3-8 min | 2 min | 12:58-13:00 |
| 2026-12-13 | Lead: combined docs branch fu21-pitchnote = nfmap + pitch note + wnspec (README 01: 214 S, 9 gaps; total 1611 S, 183 Q, 117 open), map guards 10 pass; 840c6258c | lead merge | rough guess 3 min | 4 min | 13:00-13:04 |
| 2026-12-13 | WN-DATA: found releases (date + notes) kept from the update check, FoundRelease/found_releases/on_found_releases_changed, the Show What's New switch + Options row, goldens, 7 tests; fu21-wn-data da62df8e7 | agent feature (Sonnet), write-only | rough guess 10-20 min | ~5 min | 13:00-13:05 |
| 2026-12-13 | NF-BUILD: 8 New features branches merged and built; 2 fix rounds (1 compile, fmt/clippy) all mechanical, Cargo.lock; every crate green (core 1339, os_win 380, ui 905/974, app 669 ...), lint clean, 25 guards, window guard 5/5; release build + nf_app | batch build (Sonnet) | rough guess 30-60 min | 32 min | 12:36-13:08 |
| 2026-12-13 | WN-WINDOW: What's New as the full list of versions (Changelog model, fold-out sections, tags, dates, Show more, found releases + Get Update, switch read at start), Released lines in 18 notes files, release_body.py, Help; fu21-wn-window 18e1a9214 | agent feature (Opus), write-only | rough guess 15-30 min | 9 min | 12:59-13:08 |
| 2026-12-13 | Lead: closed installed 2.0.0 (file.exit), started nf_app on early_profile for the listening test (pid 28476); merged fu21-pitchnote, fu21-nfnotes, fu21-wn-data, fu21-wn-window into fu21-j3 (no conflicts) | lead step | rough guess 3 min | 3 min | 13:09-13:12 |
| 2026-12-13 | WN-MAP: changelog window + update data on map pages 01 and 14 (settings 153); fu21-wnmap 97b2fc2a4 | agent docs (Sonnet) | 3-8 min | 3 min | 13:10-13:13 |
| 2026-12-13 | WN-BUILD: changelog + data + pitch note + notes style merged: 1 build round, 0 failures (core 1342, ui 920/989, app 669 ...), lint clean x5, 46 guards, window guard 5/5, release build + wn_app | batch build (Sonnet) | rough guess 15-30 min | 26 min | 13:09-13:35 |
| 2026-12-13 | Lead: user PC sound check (read-only: services, exclusive off, endpoint active, 5.1 16-bit default format vs stereo mix, standard APOs, no events); NVIDIA HDA restart needs a reboot (device in use); Sound panel opened | lead support | no data | 8 min | 13:30-13:38 |
| 2026-12-13 | PC restarted 13:39 (User32 1074: DeviceProperties.exe, "Hardware: Installation (Planned)", after the NVIDIA HDA restart left a reboot pending); state checked: work committed, MAP-BUILT resumed | lead incident | - | 3 min | 13:40-13:43 |
| 2026-12-13 | MAP-BUILT: built markers on the New features statements, 3 "not built" gaps closed (open 117 -> 114), section 11 lines run green; fu21-j3 7f8de1e1f (interrupted by the PC restart, resumed) | agent docs (Sonnet) | 3-8 min | ~4 min | 13:38-13:42 |
| 2026-12-13 | Lead: monitor sound incident: specs checked (LG stereo speakers), cause = Windows default format 5.1, fixed by the user (stereo); logged in claude/audits/2026-12-13-monitor-audio-5-1 | lead support | - | ~10 min | 13:42-13:52 |
| 2026-12-13 | REL-201: version 2.0.1 + notes (cdc9b979a), release build 3 min, package, installer 2.0.1 (70.6 MB) | release build + installer (Sonnet) | 8-10 min | 5 min | 14:01-14:06 |
| 2026-12-13 | Lead: silent install 2.0.1 over 2.0.0 (exit 0, version.json + exe 2.0.1, vJoy same, notes 2.0.1.md present) | lead install | ~2 min | 1 min | 14:06-14:07 |
| 2026-12-13 | Lead: handover snapshot 14:20 | lead records | rough guess 3 min | 3 min | 14:17-14:20 |
| 2026-12-13 | NF2-SPEC: spec for disconnected cards (03 S81 S86 S88 S90a S96, new S149, Q10) and Sensitivity from the card (05 S126 S155-S157 + D-NF2-UNDO), glossary, to-dos; fu21-nf2spec 0f0c1d3ef | spec (Sonnet) | 5-10 min | 3 min | 14:17-14:20 |
| 2026-12-13 | SENS: Sensitivity for a whole controller (sensitivity_open.js forDevice/forAxis, axis list, per-axis kept edits + Undo, backend axes call, own page model when the page is not on the device, Help) + tests; fu21-sens 2c0e92f12 | agent feature (Opus), write-only | 10-25 min | ~8 min | 14:15-14:23 |
| 2026-12-13 | DC: disconnected cards (setting display/status/show-disconnected, greyed Not connected cards from module folders, tick box after Compact view, menu with Sensitivity… and greyed items, Help) + 8 tests, goldens; fu21-dc 218b9ebc9 | agent feature (Sonnet), write-only | 5-15 min | 9 min | 14:17-14:26 |
| 2026-12-13 | SENS follow-up: unsaved-edits mark (italics + "edited", key line), 2 tests; fu21-sens 50327c6bf | agent fix (Opus) | 3-8 min | ~1 min | 14:24-14:25 |
| 2026-12-13 | DC follow-up: layout items usable on unplugged cards, Show disconnected a Home Undo step, 1 new test, Help; fu21-dc b77795531 | agent fix (Sonnet) | 3-8 min | ~1 min | 14:27-14:28 |
| 2026-12-13 | NF2-MAP: SENS and DC map lines on pages 03, 05, 14 (settings 154); fu21-nf2map cbdc683df | agent docs (Sonnet) | 3-8 min | 3 min | 14:27-14:30 |
| 2026-12-13 | DC fix: stale test expectation after the Undo-step follow-up; fu21-dc 11e5ad24f | agent test fix (Sonnet) | 2-5 min | <1 min | 14:43 |
| 2026-12-13 | SENS fix: the test counted wrong (3 real Undo steps, park/unpark add none); test now undoes them one by one; fu21-sens e59dd4017 | agent test fix (Opus) | 3-8 min | 1 min | 14:39-14:40 |
| 2026-12-13 | Lead: user test folder nf2_user from the NF2 release build (gremlin_app from j3/release, unchanged helpers from batch-wn-release; first try failed: j3/release held a non-Qt Input Tester), started on early_profile (pid 25364) | lead step | ~3 min | 4 min | 14:52-14:56 |
| 2026-12-13 | NF2-BUILD: both features: compiled first time; 2 stale test expectations fixed by writers; 1 look-cache flake (to-do 193); all crates green (ui 932/1001, app 669 ...), fmt/clippy clean x5, 51/52 guards (map guard waits for fu21-nf2map), window guard 5/5, release build batch-nf2-release | batch build (Sonnet) | 20-30 min | 27 min | 14:28-14:55 |
| 2026-12-13 | Lead: Sensitivity window flow mock-up (Pillow drawing, user OK) | lead mock-up | no data | 6 min | 14:58-15:04 |
| 2026-12-13 | SENS-UI-SPEC: new Sensitivity layout and Copy to other axes… in 05 S155-S156, glossary 5 rows; fu21-sensuispec be58141fa | spec (Sonnet) | 5-10 min | 3 min | 15:01-15:04 |
| 2026-12-13 | SENS-UI-SPEC follow-up: S159 Remove from <axis> neutral, S155 fold scroll; fu21-sensuispec 535104742 | spec (Sonnet) | 2-4 min | 2 min | 15:04-15:06 |
| 2026-12-13 | SENS-UI: Sensitivity window rebuilt to the mock-up (QML), Copy action + Apply-to removal (Rust, unbuilt), Response Curve editor fit, Help, 2 Rust + 6 Python tests, screenshots; not committed (user review) | agent redesign (Opus), live QML checks | rough guess 20-40 min | 18 min | 15:01-15:19 |
| 2026-12-13 | SENS-UI-SPEC follow-ups: S155 space rules (D-SENS-SPACE), S168 Response Curve editor fit, Stick Position heading + Stick/Output rows; fu21-sensuispec 180cb09a8 | spec (Sonnet) | 3-6 min | ~4 min | 15:20-15:24 |
| 2026-12-13 | SENS-UI: tooltips + commit; Sensitivity redesign, Copy, space fixes, RC editor fit; fu21-sensui 30a323221; found test_device_library_DD_menus.py ReferenceError (_needsDevice, StatusCard.qml, from DC); its --changed run started an unplanned cargo test on C: (deleted after; 935 pass) | agent redesign (Opus) | - | ~10 min | 15:35-15:45 |
| 2026-12-13 | SENS-UI-SPEC: helper notes as tooltips in S155; fu21-sensuispec b396246dc | spec (Sonnet) | 3-5 min | 2 min | 15:34-15:36 |
| 2026-12-13 | DC fix: test harness for the card menu did not carry the two new helper functions (not a program bug); harness + guard pin; fu21-dc 10d110c47 | agent test fix (Sonnet) | 5-10 min | <1 min | 15:48 |
| 2026-12-13 | SENS-MAP: redesign map lines on 05, 01, 14, glossary 2 words; fu21-sensmap bc8f61cfe | agent docs (Sonnet) | 3-8 min | ~3 min | 15:36-15:39 |
| 2026-12-13 | Lead: handover snapshot 15:46 | lead records | 3 min | 2 min | 15:44-15:46 |
| 2026-12-13 | Lead: user test copy SP/sens_user (gremlin_app built 15:40 from d71daf8a0 + unchanged helpers from batch-wn-release), old copy 25364 closed, new pid 8328 on early_profile; SENS-BUILD told not to start one | lead step | ~3 min | 3 min | 15:47-15:50 |
| 2026-12-13 | SENS-BUILD: Sensitivity rework + DC harness fix: 1 round, 0 failures (ui 935/1004, app 669 ...), lint clean x5, 269 Python guards, window guard 5/5 (after a USERPROFILE setup slip), release build batch-sens-release, sens_app | batch build (Sonnet) | 20-30 min | 22 min | 15:36-15:58 |
| 2026-12-13 | Lead: package + installer (still 2.0.1) from batch-sens-release, silent install over 2.0.1 (exit 0, vJoy same, new Sensitivity window present) | lead install | ~5 min | 3 min | 15:59-16:02 |
| 2026-12-13 | Lead: full handover 16:05 | lead records | 5 min | 4 min | 16:02-16:06 |
| 2026-12-13 | NOTES-GAPS: draft notes for the next version, 3 gaps closed (open 114 -> 111), to-dos 159/160 done, documents sweep (glossary, plans index); fu21-j3 b743dcfb9, 53818ac13, 94796371d | agent docs (Sonnet) | 10-15 min | ~5 min | 16:03-16:08 |
| 2026-12-12 | J3-OWN item 2g: merge rust-port 8n (response_curve / device_library_window / system_tray_python conflicts by hand; tray guard moved into system_tray.rs; QT-PROBE probe wired; 417 tests green) | lead-side merge | no data | 20 min | 22:35-22:46 |
| 2026-12-12 | J3-OWN2 item 1: DME-HOST install (hardware_world.rs, shim seams, Home photos) | agent (Sonnet) port | 58-67 min | ~35 min | 22:47-23:25 |
| 2026-12-13 | J3-OWN3: merge fu21-createdeco (D105/D106 renumber), fu21-ctrlpicker, fu21-mainfacts (+set_aliases, TMP-740 closed); one check round (clippy plain/qt/ui-qt, 452 tests, 4 guards, scripting tests); smoke (labels, alias) | merge + check | 40-60 min | ~22 min | 00:01-00:23 |
| 2026-12-13 | J3-OWN3 batch 2: merge modelreset, mainrun, dialogfix, uicontract, audiorefresh, rune2e; profile_qml::install line; 3 check rounds (495 tests, guards, clippy plain/qt/ui-qt); smoke (profile.load, run start/stop, Add Script) | merge + check | 40-60 min | ~75 min | 00:23-01:40 |
| 2026-12-13 | J3-OWN4: merge fu21-fixkeys, fixhl, cardphoto, checkbc (page-14 conflicts kept both); one check round (clippy plain/qt/ui-qt, 495 tests, 4 guards, checkbc tests); smoke (key names, Add Condition) | merge + check | 25-40 min | ~15 min | 01:55-02:03 |
| 2026-12-13 | J3-OWN5: fast-forward merge fu21-flakecond (logerrs + condition flake fix); check round (clippy plain/qt/ui-qt, 495 app tests, 865 ui lib tests, 4 guards); smoke (s2_all.xml, Button rows clicked) | merge + check | 25-35 min | ~7 min (02:36-02:43) |
| 2026-12-13 | J3-OWN6: merge 10 second-wave branches (4 document conflicts, 2 code conflicts, 2 merge fixes); J3 lines (bus, hooks, watchdog wire + test); coverage map and page 14; checks (clippy plain/qt app, core, ui plain/qt/pyext, os_win; 547 app, 869 ui lib, 1245 core lib tests; 5 guards) | merge + check | 25-40 min | ~22 min (05:44-06:06) |
| 2026-12-13 | Lead: merge fu21-j3 into rust-port (record conflicts union + dedupe), audits index, quick guards, push to GitHub | lead push | ~10 min | 10 min | 16:00-16:10 |
| 2026-12-13 | Lead: Sensitivity window cleanup mock-ups (3 pictures cut from live screenshots with Pillow, user asked "edit the image you snapped and do a mock up") | lead mock-up | no data | ~8 min | to 16:34 |
| 2026-12-13 | AUD-QML: Sensitivity window QML study (structure, sizing, live ball, Save/Cancel, plan impact) | agent study (Sonnet, read-only) | 5-10 min (guess) | 1.6 min | 16:36-16:38 |
| 2026-12-13 | AUD-MODEL: Sensitivity window rules/model study | agent study (Sonnet, read-only) | 5-10 min (guess) | 1.2 min | 16:36-16:37 |
| 2026-12-13 | AUD-BACKEND: Sensitivity backend, live feed, One end study | agent study (Sonnet, read-only) | 5-10 min (guess) | 1.7 min | 16:36-16:38 |
| 2026-12-13 | AUD-SPEC: Sensitivity spec/Help/glossary study vs the plan | agent study (Sonnet, read-only) | 5-10 min (guess) | 1.4 min | 16:36-16:38 |
| 2026-12-13 | Lead: Sensitivity audit write-up (claude/audits/2026-12-13-sensitivity-window-audit.md + mock-ups) | lead records | no data | ~5 min | 16:41-16:46 |
| 2026-12-13 | SENS-SPEC: D-SENS-CLEANUP into 05 S155/S156/S162, section 12, glossary (12 rows + 3 new), Help; 6 guard files 23 passed; fu22-sensspec b0fa0f468 | spec (Sonnet) | 3-10 min | 4 min | 16:48-16:52 |
| 2026-12-13 | SENS-GUI: Sensitivity window layout to the cleanup mock-ups (QML only: SensitivityWindow, Graph, RC liveDotShown), 12 off-screen screenshots on the sens_app build, qt.log clean; fu22-sensgui 9fa3da4d1 | agent redesign (Opus), live QML checks | 20-40 min (SENS-UI took 18) | 14 min | 16:48-17:02 |
| 2026-12-13 | SENS-MODEL: Save pre-checks every edited axis (no partial save for a missing button), axis-named reasons, 3 tests, golden text hand-edited; fu22-sensmodel f406a13d4 (unbuilt) | agent code (Sonnet), write-only | 15-25 min (guess) | 3 min | 17:07-17:10 |
| 2026-12-13 | SENS-SPEC follow-ups: visible Save note + one-axis Cancel wording (f876ec54a), Bind Button (e0dda287d) | spec (Sonnet) | 3-5 min | ~3 min | 17:00-17:10 |
| 2026-12-13 | SENS-MODEL follow-ups: kept-axis editor-open / row-gone pre-check (ba81f8c9c), refused reason held in saveProblem (2bf633bdf), 2 tests (unbuilt) | agent code (Sonnet), write-only | 5-10 min each | ~1 + ~2 min | 17:10-17:16 |
| 2026-12-13 | SENS-TIDY: editor partsShown instead of clipped copies, confirm cancelText "Keep editing", no QML axis prefix; 6 pictures, qt.log clean; fu22-sensgui e12002036 | agent code (Sonnet), live QML checks | 10-20 min (guess) | ~3-17 min (clock unclear) | 17:08-17:25 |
| 2026-12-13 | SENS-GAP: gap above the chart after axis switch (cleared Loader kept its old height, from the tidy commit) fixed, 14 pictures chart y=256 in every state, 1 test rewritten; fu22-sensgui 4da614ede | agent fix (Opus) root cause | 10-20 min (guess) | 3 min | 17:12-17:15 |
| 2026-12-13 | SENS-BUILD2: merge spec+model+gui, fmt fix, clippy clean, 42 targeted Rust tests, 71 Python guards (4 stale window tests rewritten), map pass 05/01, release build 1m54, deploy sens2_app, control-API smoke 15 shots all pass; fu22-sensbatch b64f35703 | batch build (Sonnet) | 20-30 min | 12 min | 17:15-17:27 |
| 2026-12-13 | Lead: closed installed 2.0.1 (file.exit, nothing unsaved), started test copy sens2_app on early_profile, normal mode (pid 13544) | lead step | ~3 min | 1 min | 17:28-17:29 |
| 2026-12-13 | CI-RUST: os_errors golden test no longer depends on the machine's message tables; fu22-cirust 08719bac7 | agent test fix (Sonnet) | 5-15 min (guess) | 2 min | 17:40-17:41 |
| 2026-12-13 | CI-CHECK: check job gets Qt + keeps RUSTUP_HOME/CARGO_HOME under the temp USERPROFILE; pipe test waits 20 s for success paths; fu22-cicheck 9c417501b | agent CI fix (Sonnet) | 10-20 min (guess) | 2 min | 17:40-17:42 |
| 2026-12-13 | Lead: to-do 159, 160, 192 removed (done), 193 status line, count table fixed | lead records | ~3 min | 3 min | 17:41-17:44 |
| 2026-12-13 | PKG-201 (first pass, notes-only tree): package --skip-cargo 8 s, drivers 17 s, installer 22 s, 65.3 MB, exe version 2.0.1; repackaging from fu22-release for the licence texts | release package + installer (Sonnet) | 5 min (REL-201) | 1 min | 17:43-17:45 |
| 2026-12-13 | REL-NOTES: 2.0.1.md covers all since 1.1.3 (2.0.0 folded in, file removed), fresh draft; fu22-relnotes af878e8ff | agent docs (Sonnet) | 5-10 min (guess) | ~1 min | 17:42 |
| 2026-12-13 | LICENCES: bzip2-1.0.6 allowed, 4 licence texts, deny check ok; fu22-cicheck 6df61ec2d | agent fix (Sonnet) | 5-10 min (guess) | 2 min | 17:42-17:44 |
| 2026-12-13 | PKG-201 (release branch fc70d5e01): package + installer 2.0.1, 65.3 MB | release package + installer (Sonnet) | 5 min | <1 min | 17:45 |
| 2026-12-13 | MAP-CHECK: pre-release full map check, gaps 111 -> 113, S158 Bind Button, no one-time code open; fu22-mapcheck 0caab0b49 | agent docs (Sonnet) | 10-20 min (guess) | 6 min | 17:42-17:48 |
| 2026-12-13 | VER-FIX: control API state/hello report version.json's version (Options.version), 1 test; fu22-verfix 326311ce0 (unbuilt) | agent code (Sonnet), write-only | ~5 min (guess) | 1.5 min | 17:46-17:48 |
| 2026-12-13 | MAP-CHECK follow-up: built marks, Bind Button renames (ab09667e4); lead closed SENSITIVITY-WINDOW-STALLED (user) | agent docs + lead | ~3 min | 3 + 2 min | 17:49-17:58 |
| 2026-12-13 | DOCS-201: root README for the native program, rust-port.md evening progress; fu22-docs 8733ae62d | agent docs (Sonnet) | 10-15 min (guess) | 3 min | 17:50-17:53 |
| 2026-12-13 | BUILD-201B: version-fix test corrected, 115 test_mode tests + targeted sets, clippy clean, release build 1m58, package + installer 2.0.1 (65.2 MB), off-screen smoke state/hello 2.0.1 | batch build (Sonnet) | 10-15 min | ~11 min | 17:49-18:00 |
| 2026-12-13 | Lead: silent install 2.0.1 over 2.0.1 (exit 0, version 2.0.1, notes 2.0.1 only, licences present), started installed program, gremlin-ctl state version 2.0.1 | lead install | ~2 min | 2 min | 17:58-18:00 |
| 2026-12-13 | CI2-FMT: cargo fmt os_errors.rs, pyright/ruff baseline regenerated (2 known Python-tool errors); fu22-ci2fmt 3452a424e | agent CI fix (Sonnet) | 5-10 min (guess) | <1 min | 18:17-18:18 |
| 2026-12-13 | CI2-CARGO: check job cargo fetch --locked before tests (offline cargo metadata); fu22-ci2cargo 0b26a5f47 | agent CI fix (Sonnet) | 10-15 min (guess) | 1 min | 18:17-18:18 |
| 2026-12-13 | CI2-FLAKY: watchdog test waits for the Input thread notes only; spec-tags test scans native once (57.7 s -> 0.5 s); fu22-ci2flaky d46f27223 | agent root cause (Opus) | 15-25 min (guess) | 7 min | 18:17-18:24 |
| 2026-12-13 | CI run 49184845094 on b597ff886: check + package green, rust job 1 failure (panic-hook test 5 s wait, backtrace slow on runner); lead fix 60 s bound | ci + lead fix | ~25 min | 16 min + 3 min | 18:24-18:44 |
| 2026-12-13 | CI run 49186745271 on f1fb2f00f: check + package green, rust job 1 failure (sound interrupt test, cancel b missing under load); panic-hook test passed | ci | ~25 min | 12 min | 18:42-18:54 |
| 2026-12-13 | CI3-SOUND: sound test fake close_within cancels like the real one (stop() race window, program unaffected), proof by scratch stall; fu22-ci3sound b57767915 | agent root cause (Opus) | 10-20 min (guess) | 3 min | 18:55-18:58 |
| 2026-12-13 | CI run 49188553561 on f62d4f54e: check + package green, rust job 1 failure (ssm_feeds hold still on after 60 s, app); sound tests passed | ci | ~25 min | 13 min | 18:58-19:11 |
| 2026-12-13 | CI4-SSM: SSM hold test f64 rounding at the 60 s boundary with a process-offset virtual clock; test checks 59.999 / 60.001; proof by pinned offset; fu22-ci4ssm 96d5755b8 | agent root cause (Opus) | 10-20 min (guess) | 8 min | 19:12-19:20 |
| 2026-12-13 | STRESS: 4 load rounds of the CI test commands (16, 4 and 2 cores); only the SSM hold test is timing-sensitive; window_audit fails on the j3 folder's exe every time (not timing) | load test (Sonnet) | 15-25 min (guess) | ~20 min | 19:12-19:32 |
| 2026-12-13 | CI run 49192705679 on e2f5793d5: check + package green, rust job 3 update tests (GREMLIN_OFFLINE=1 on CI, loopback tests never cleared it; hidden by earlier failures); lead fix + full local workspace run with CI env (all pass but window_audit local-Qt artefact) | ci + lead fix | ~25 min | 12 min + 8 min | 19:35-19:55 |
| 2026-12-13 | CI run 49194750930 on 868b586c0: GREEN (check 4m, package 12m, rust 30m) | ci | ~25 min | 30 min | 19:55-20:25 |
| 2026-12-13 | Release run 49198282050: build ok, stopped at the Defender scan (relative path -> hr 0x80508023, exit 2 read as a threat); reproduced locally, full-path fix, both targets scan clean | release workflow + lead fix | no data | 18 min + 5 min | 20:25-20:48 |
| 2026-12-13 | Release run 49200501611: PUBLISHED Gremlin-Platforms-R2 2.0.1 (Setup 65.2 MB + zip 50.7 MB, built from rust-port 080911e38; tag landed on the default branch head 7315bfa60) | release workflow | no data | 15 min | 20:44-21:00 |
| 2026-12-14 | Moved release tag Gremlin-Platforms-R2-2.0.1 from 7315bfa60 to 080911e38 (gh api ref update), pushed release workflow target_commitish fix, release rechecked | lead | ~2 min (guess) | 2 min | 04:08-04:10 |
| 2026-12-14 | Health shows an unplugged device's id: lead trace + gremlin-ctl profile check | lead trace | no data | ~6 min | 04:05-04:11 |
| 2026-12-14 | NAMES root-cause check: NAME-ROOT (Opus) traced EngineFacts -> references::device_name id fallback; NAME-AUDIT (Sonnet) 9 naming functions; NAME-LIVE (Sonnet) control API, Health + Search show the id; lead re-check | read-only agents x3 (parallel) | ~10 min (timings: agent batch) | ~9 min | 04:11-04:20 |
| 2026-12-14 | Names: checked the old Python naming order (binding_edit.device_name: alias, connected, module, stored, driver, id) and spec 10 S7 / 03 S73a / S130 / 04 S32a against the user's 'names come from the input module' | lead check | no data | ~6 min | 04:22-04:28 |
| 2026-12-14 | Names planning scouts: RENAME-FACTS (Sonnet; rename flow, where the name lives, notice, spec gaps) + UPSTREAM (Haiku; R13/develop naming, no alias, 'Unknown Joystick') | read-only scouts x2 (parallel) | 6-8 min | ~4 min | 04:23-04:27 |
| 2026-12-14 | NAMES-SPEC: 02 S151 (one naming rule), 10 S67 (rename flow), S68 (Reset name, new feature), S7 + 03 S131 + 04 S32a extended, gaps NAMES-ONE-PATH + RENAME-LIBRARY-ONLY, glossary x3; lead: 4 decisions, to-do 194/195; spec guards pass | agent docs (Sonnet) + lead | 3-8 min | ~5 min + 4 min lead | 04:30-04:36 |
| 2026-12-14 | Spec: name the device folder once (03 S3/S130/S131, 10 S67/S68, gap FOLDER-NAMED-ONCE, decision, glossary, to-do 194); spec checks 15 pass | lead docs | ~2 min (guess) | ~6 min | 04:40-04:46 |
| 2026-12-14 | Spec branch: name-once change undone at the user's word (folder rename stays as approved 2026-10-11) | lead | ~1 min | 1 min | 04:47-04:48 |
| 2026-12-14 | NAMES-E2E: 5 real-path s151 tests in app search_health/tests.rs (3 fail on old code, 2 guards), de663e278; not compiled (batch build) | agent fix (Sonnet) | 3-8 min | ~2 min | 04:50-04:52 |
| 2026-12-14 | NAMES-UI: ui sites are delegations; removed 2 'Unknown Joystick' fallbacks (condition editor, Sensitivity button), 2 tests fail on old code; 058167438; app shown_name impls passed to NAMES-APP | agent fix (Sonnet) | 3-8 min | ~2 min | 04:50-04:52 |
| 2026-12-14 | NAMES-CORE: health.rs target + row through references::device_name, Library-only rename saves the alias; 3 tests fail on old code; 3280b8059; 5 places left (search_query, pairing, history_profile, library_copy, input_monitor + modules.rs) needing app/port changes | agent fix (Sonnet) | 3-8 min | ~3 min | 04:50-04:53 |
| 2026-12-14 | NAMES-APP: ProfileHost::device_name (lend-aware one-rule helper), Engine.open_profile link, 9 app facts routed, alias-once in MainFacts, tests x6; eace49748; monitor/tester names not routed (wording decision) | agent fix (Opus) | 10-15 min | ~8 min | 04:50-04:58 |
| 2026-12-14 | NAMES round two: lead reads code for 10a/11a, writes contract R1-R5, starts 5 agents | lead planning | ~5 min | 8 min | 10:10-10:18 |
| 2026-12-14 | NAMES-E2E2: 10a real-path test (closed profile's stored name in Search) + each-profile-own-name test, not-a-guid test to spec; 789b66943; commands not piped | agent test (Sonnet) | 10-15 min | ~2 min | 10:18-10:20 |
| 2026-12-14 | NAMES-SPEC2: 02 S151 reworded (10a held profile, 11a Virtual button + monitor/tester/trace), 04 S81, decisions x2, round-one map lines; b111468b9; spec tests 9 pass | spec agent (Sonnet) | 10-15 min | ~2 min | 10:18-10:20 |
| 2026-12-14 | NAMES-LOCK: freeze check of ProfileHost::device_name (read only, Opus): no hang; one new latent ABBA (Engine.state -> slots vs slots -> run_active), fix routed to APP2; R5 constraint | audit (Opus) | 15-20 min | ~3 min (clock) | 10:19-10:22 |
| 2026-12-14 | NAMES-CORE2: builtin_name, references::device_name(held), Facts::device_name(guid, held), usages/search_index held, monitor + trace labels no 'Unknown device', golden 6 lines; b90c4bdcf; stopped on history/pairing/library_copy/search_query (need app/ui trait changes); ui fakes break | agent fix (Opus) | 10-15 min | ~6 min (clock) | 10:19-10:25 |
| 2026-12-14 | NAMES-APP2: ProfileHost/Engine device_name(guid, held), builtin default, module_sources namer (monitor/tester/trace by rule), editor_install + macro_world + main_health routed, condition joystick_present -> plugged, lock fix Engine::state; 1b3735ae1 | agent fix (Opus) | 10-15 min | ~7 min | 10:19-10:26 |
| 2026-12-14 | NAMES-R3UI: 3 ui Facts fakes take held; xbox page fake falls back to the id, golden 27 lines; d2bccede9 | agent fix (Sonnet) | 5-10 min | ~2 min | 10:27-10:29 |
| 2026-12-14 | NAMES-LOCK2: monitor/trace name lookups under wiring/receiver locks: no deadlock; latency risk (input thread waits on profile lock per event with Monitor/Trace on) -> NAMES-CACHE started | audit (Opus) | 15-20 min | ~4 min | 10:27-10:31 |
| 2026-12-14 | NAMES-CACHE: per-device name cache in ModuleSources (generation-guarded), cleared on device event, vJoy read-back, hot-plug re-read, set_open_profile, Config/Profile/DeviceNamesChanged; 5 tests; 0e59a1247 | agent fix (Opus) | 10-15 min | ~4 min | 10:31-10:35 |
| 2026-12-14 | NAMES-R3X: History by rule (HistoryRecorder over env, no slots), PairingPort::device_name, StickPort::device_name(held), Labels::device_name -> String, ProgramWords list gone; golden 92 lines; 48d72657c | agent fix (Opus) | 10-15 min | ~12 min | 10:27-10:39 |
| 2026-12-14 | NAMES-BUILD: merge build + fmt + 2 lint/compile fixes, clippy clean, core 1350, ui 941/1 fail, app 505/2 fail, app qt 678/10 fail (7 e2e shared index singleton), guards 30, old-code proof 5 fail-on-old / 2 guards, release 1m54, deploy batch-names-app, window guard 5/5 on deployed exe; 3266f1575 | batch build (Sonnet) | 20-30 min | ~20 min | 10:40-11:00 |
| 2026-12-14 | NAMES-R4UI: condition test env missing ui entry (test fake unwrap), test-only fix; 190ed905b | agent fix (Sonnet) | 3-8 min | ~1 min | 10:55-10:56 |
| 2026-12-14 | NAMES-R4APP: Engine::device_name non-id -> own text; xbox test to S151 step 3 > 5 (+ stored step on unplugged throttle); viewer test stores the name; d3df9fd80 | agent fix (Opus) | 5-10 min | ~2 min | 10:55-10:57 |
| 2026-12-14 | NAMES-R4E2E: s151 tests each build their own SearchIndex (global default index shared across tests), test-only; afd447e2b | agent fix (Opus) | 5-10 min | ~2 min | 10:55-10:57 |
| 2026-12-14 | NAMES-BUILD round 2: fmt/clippy clean, workspace 3822 pass (2 window_audit env-only under plain cargo test), app qt 688/0, search_health 22/22 both thread modes, guards 30, release 1m20, deploy batch-names-app, window guard 5/5 deployed | batch build (Sonnet, warm) | 10-15 min | 7 min | 10:57-11:04 |
| 2026-12-14 | NAMES-MAP: map records 02/10/README, gaps NAMES-ONE-PATH + RENAME-LIBRARY-ONLY closed, to-do 194 removed; guards 19 pass; 6036e8daa | map pass (Sonnet) | 10-15 min (rough guess) | ~2 min | 11:05-11:07 |
| 2026-12-14 | Lead: package --skip-cargo from j3 release + installer 2.0.1 (70.6 MB, ISCC 20 s) | lead package + installer | ~3 min (lead install row 12-13) | 1 min | 12:30-12:31 |
| 2026-12-14 | Lead: closed installed 2.0.1 (file.exit, nothing unsaved), silent install of names build (exit 0, exe hash = j3 gremlin_app.exe), started it | lead install | ~2 min | 1 min | 12:31-12:32 |
| 2026-12-14 | Lead live test (gremlin-ctl; MCP tool broken: pipe_wire import): Health names EVO R + EVO OT L (open + closed test2), no raw ids; Search "Gladiator" 79 uses; Input Tester shows vJoy Device 1/3; view and search box restored | lead live test | no timing data yet; rough guess 5 min | 2 min | 12:32-12:34 |
| 2026-12-14 | Lead: full-check planning, user data backup (336 MB robocopy, 1 min), brief, split, 8 agent briefs | lead planning | no timing data yet; rough guess 5 min | 3 min | 12:33-12:36 |
| 2026-12-14 | FULL-CHECK: 8 Sonnet agents (1 live installed, 7 off-screen test-mode copies), PASS/FAIL per spec page; slowest 14 min | live check agents x8 | 20 min each (WIN-AUDIT 16 min) | 4-14 min (live 4, runtime 7, devices 9, shell/osc 12, dme/profiles/actions 13-14) | 12:36-12:50 |
| 2026-12-14 | Lead: results merged (README ranked failures), real data folder diff vs backup (SSM devices off by design, config expose flags), stray Input Tester closed | lead apply results | no timing data yet; rough guess 5 min | 5 min | 12:47-12:52 |
| 2026-12-14 | Lead walk-through with the user: 10 issues + extras shown live on the user's PC (screens opened, test copies, edited pictures), decisions recorded, 3 findings withdrawn | lead walk-through | no timing data yet | ~150 min (user-paced) | 14:20-17:05 |
| 2026-12-14 | FX batch agents x11 (COND, LIB(+2 follow-ups), FOLDER, SCRIPTS, OSC, LOG, QML(+2), TEXT, NAMES, MAP(2 parts), DELETE) + FX-UNDO, no cargo | agent fix / root-cause agent | 5-20 min each | 1-7 min each (wall 17:07-17:28; UNDO 18:07-18:13) | 17:07-18:13 |
| 2026-12-14 | FC-BUILD round 1: fmt/clippy x3, workspace + qt suites, 5 failures sent back, release 1m48, deploy, window_audit 5/5, old-code proof 20 tests | batch build (Sonnet, warm) | ~25 min | 32 min | 17:28-18:00 |
| 2026-12-14 | FC-BUILD round 2: reruns green but goldens diff (stopped as told) + status bar test; ui_shim file-dialog test hung 12 min once (passes alone) | batch build | ~20 min | 25 min | 18:05-18:30 |
| 2026-12-14 | FC-BUILD round 3: goldens refreshed (TMP-996 removed), status bar layout fixed with test loop, undo merged, all green, release 1m14, deploy, audit 5/5, undo old-code proof | batch build | ~25 min | ~20 min | 18:25-18:44 |
| 2026-12-14 | Lead live tests: test copy (9 checks) + package/installer/silent install + installed-program re-check (About, Esc, devices, OSC rows, Health, Library status, log clean) | lead live test + install | no timing data yet; rough guess 15 min | ~20 min (spread) | 17:58-18:52 |
| 2026-12-14 | Release 2.0.2 prep: push, notes draft, version bump, REL-MAPCHECK agent (3 min), spec 01 S152/S193 + to-do 197 | lead release prep + map agent | no timing data yet; rough guess 20 min | ~25 min | 18:48-19:12 |
| 2026-12-14 | CI run 49433091369 on daf4d013f: rust + package green, check failed (4 ruff errors in new test_dialog_escape.py); lead fix | ci + lead fix | ~30 min | 24 min + 2 min | 18:52-19:17 |
| 2026-12-14 | CI run 49436815962 on 2634d29a3: GREEN (check, package, rust) | ci | ~30 min | ~26 min | 19:17-19:43 |
| 2026-12-14 | Release workflow 49440796173 (publish): 2.0.2 published, Setup 65.2 MB + zip 50.7 MB, tag on 2634d29a3 | release workflow | ~15 min (2.0.1: 15m16s) | 18 min | 19:44-20:02 |
| 2026-12-15 | Lead: compared 57 old local branches and 25 worktrees' unsaved edits with all of rust-port's history (2 read-only scripts) | lead check | no timing data yet | ~10 min | 03:36-03:46 |
| 2026-12-15 | Lead clean-up (user: "Delete all four"): 448 worktrees on C: (~3 min, C: 73.5 -> 331 GB free), 447 old local branches, old builds in E:\RustBuild + dist, build, native/target, rust/spike (E: +94.6 GB); j3 and sccache-cache kept; label fix kept as a patch, to-do 198 | lead clean-up | no timing data yet; rough guess 30-60 min | ~7 min | 03:51-03:58 |
| 2026-12-15 | Lead: size, memory and speed of 2.0.2 (user program read only + off-screen test copy, 2 scripts), Python figures from logs and audits | lead measurement | no timing data yet | ~8 min | 04:31-04:39 |
| 2026-12-15 | Real-stick timing test with the user: trace on, 51 s Run, report, trace off, audit updated | lead + user test | no timing data yet | ~4 min | 04:36-04:40 |
| 2026-12-15 | Processor-use test with the user: 75 s Run, trace off, outside sampler, audit updated | lead + user test | no timing data yet | ~5 min | 04:41-04:46 |
| 2026-12-15 | Per-thread processor-use test with the user: 42 s Run, outside sampler, code lead, audit updated | lead + user test | no timing data yet | ~7 min | 04:45-04:52 |
| 2026-12-15 | Lead: full GUI evaluation planning: method, test copy of 2.0.2, safety check, brief, split | lead planning | no timing data | 3 min | 08:10-08:13 |
| 2026-12-15 | Lead: real-PC part of the GUI evaluation (22 windows, 5 runs, map timing, Input Tester, data copy) | lead live test | no timing data | 20 min | 08:13-08:33 |
| 2026-12-15 | GUI evaluation round 1: 10 Sonnet testers, own off-screen copies, every reachable statement + screens | live check agents x10 | rough guess 30-60 min | 11-23 min each (DEVICES 11, DME 11, MODULES/OSC/TOOLS 17, HISTLIB 18, SHELL 20, RUN/PROFILES 21, ACTIONS 23) | 08:13-08:36 |
| 2026-12-15 | GUI evaluation round 2: 10 Sonnet testers for what round 1 did not reach | live check agents x10 | 12-25 min | 11-30 min each (ACTIONS-3 11, DME-C/ACTIONS-2 12, RUN-2 14, DME-B 21, DME-A/PROFILES-2 24, HISTLIB-2 28, MODULES-2/TOOLS-2 30) | 08:25-09:01 |
| 2026-12-15 | Lead: visible Esc check, re-checks, merged gripe list (~290 raw to 111 + 3 decisions) | lead review | no timing data | ~5 min writing, checks in between | 08:36-09:03 |
| 2026-12-15 | Lead alone: every gripe re-checked in fresh copies, a visible copy and the real PC (112 items: 3 removed, about 20 corrected, 1 added) | lead verification | rough guess 60-90 min | ~40 min | 09:05-09:40 |
| 2026-12-15 | Lead: build plan for the 110 approved changes of the 2.0.2 gripe list (four batches, files, spec texts, 3 questions) | plan | 20-30 min (guess) | 2 min | 16:49-16:51 |
| 2026-12-15 | Lead: gripe batch 1 contract, rules, base branch, 9 worktrees, 9 briefs | planning | no timing data yet | 2 min | 16:57-16:59 |
| 2026-12-15 | Gripe batch 1, E1: import and file choosers (2, 11, 13, 14), write-only | agent fix (Sonnet) | 15-25 min | 4 min | 16:59-17:03; follow-up for wires in 11 |
| 2026-12-15 | Gripe batch 1, A1: run, loading, scripts (1, 6, 22, 23, 24), write-only | agent fix (Sonnet) | 15-25 min | 4 min | 16:59-17:03 |
| 2026-12-15 | Gripe batch 1, S1: 17 spec texts, 16 decisions, glossary, Help (19 tests pass) | agent docs (Sonnet) | 10-20 min | 4 min | 16:59-17:03 |
| 2026-12-15 | Gripe batch 1, C1: actions and editors (D3, 7, 27, 28, 29, 117, 118, part of 53), write-only | agent fix (Sonnet) | 15-25 min | 5 min | 16:59-17:04 |
| 2026-12-15 | Gripe batch 1, E1 follow-up: duplicate import with wires and outputs, write-only | agent fix (Sonnet) | 8-12 min | 2 min | 17:03-17:05 |
| 2026-12-15 | Gripe batch 1, T1: 15 end-to-end tests (gripes1.rs), write-only | agent tests (Sonnet) | 15-25 min | 6 min | 16:59-17:05 |
| 2026-12-15 | Gripe batch 1, D1x: undo, pictures, library (8, 12, 112, part of 53), write-only | agent fix (Sonnet) | 15-25 min | 7 min | 16:59-17:06 |
| 2026-12-15 | Gripe batch 1, F1: OSC (9, 45, 46, 82), write-only | agent fix (Sonnet) | 15-25 min | 7 min | 16:59-17:06 |
| 2026-12-15 | Gripe batch 1, B1: vJoy holds and driver failure (D1, 114), write-only | agent new rule (Opus) | 15-25 min | 9 min | 16:59-17:08 |
| 2026-12-15 | Gripe batch 1, G1: Response Times trace row, 29 timed steps, mouse output in the trace (16 first half, part of 53), write-only | agent feature (Sonnet) | 20-30 min | 10 min | 16:59-17:09 |
| 2026-12-15 | Gripe batch 1, G1 follow-up: live pairing, card and first paint timed, own Points filter entry, write-only | agent follow-up (Sonnet) | 6-10 min | 2 min | 17:10-17:12 |
| 2026-12-15 | Gripe batch 1, Q1: independent re-trace of A1, C1, E1 (17 numbers), 3 real gaps | audit agent (Sonnet) | 10-15 min | 7 min | 17:05-17:12 |
| 2026-12-15 | Gripe batch 1, Q3: independent re-trace of Response Times (G1), 5 real gaps | audit agent (Sonnet) | 8-12 min | 1 min | 17:12-17:13 |
| 2026-12-15 | Gripe batch 1, R1: independent re-trace of the vJoy rules (B1), 4 gaps to fix | audit agent (Opus) | 10-15 min | 5 min | 17:09-17:14 |
| 2026-12-15 | Gripe batch 1, H1: unplug, folder by name, missing action (5, 10, 25), write-only; 5 and 10 sent on to X4 | agent fix (Sonnet) | 10-20 min | 5 min | 17:09-17:14 |
| 2026-12-15 | Gripe batch 1, Q2: independent re-trace of D1x, F1, T1, 5 gaps to fix | audit agent (Sonnet) | 10-15 min | 8 min | 17:07-17:15 |
| 2026-12-15 | Gripe batch 1, X3: 5 vJoy gaps from R1, write-only | agent fix (Sonnet) | 8-12 min | 2 min | 17:14-17:16 |
| 2026-12-15 | Gripe batch 1, X2: 7 trace gaps from Q3, write-only | agent fix (Sonnet) | 8-12 min | 2 min | 17:14-17:16 |
| 2026-12-15 | Gripe batch 1, X1: gaps from Q1 (29, 11, 24, 22, D3), write-only | agent fix (Sonnet) | 8-15 min | 3 min | 17:13-17:16 |
| 2026-12-15 | Gripe batch 1, X5: OSC gaps from Q2 (Bulk capture Axis at its cause, page gone, OSC events only to Home), write-only | agent fix (Sonnet) | 8-15 min | 1-2 min | 17:16-17:17 |
| 2026-12-15 | Gripe batch 1, X6: storage gaps from Q2 (pictures, failed Delete File, Restore Import, imported files), write-only | agent fix (Sonnet) | 10-15 min | 4 min | 17:16-17:20 |
| 2026-12-15 | Gripe batch 1, X4: 5 in containers, 10 by stored real numbers, axis-button holds at unplug, write-only | agent fix (Sonnet) | 10-15 min | 7 min | 17:15-17:22 |
| 2026-12-15 | Gripe batch 1, S2: spec finer points, map sections of 10 pages, Help (21 tests pass) | agent docs (Sonnet) | 10-15 min | 4 min | 17:22-17:26 |
| 2026-12-15 | Gripe batch 1, Q4: independent re-trace of H1, X1, X3, X4, X6 | audit agent (Sonnet) | 10-15 min | ~5 min | 17:25-17:30 |
| 2026-12-15 | Lead: live1.py, 15 Run checks, tried on a 2.0.2 copy (10 fail as expected) | lead test preparation | no timing data | ~4 min | 17:26-17:30 |
| 2026-12-15 | Gripe batch 1, X7: gaps from Q4 (auto-load retry, edit mark, twin folder numbers), write-only | agent fix (Sonnet) | 6-10 min | 2 min | 17:30-17:32 |
| 2026-12-15 | Gripe batch 1, X8: duplicate import with actions (cause not found by reading; found live by the lead) | agent fix (Sonnet) | 6-10 min | 4 min | 18:30-18:34 |
| 2026-12-15 | Gripe batch 1, X9: red icon for conditions and macro steps, write-only | agent fix (Sonnet) | 5-8 min | 2 min | 18:38-18:40 |
| 2026-12-15 | Lead: live checks of gripe batch 1 on two hidden copies (28 numbers; 5 faults found and fixed) | lead live test | ~20 min | 20 min | 18:23-18:43 |
| 2026-12-15 | Gripe batch 1, S3: spec, glossary, Help for Response Times wider and deeper (15 tests pass) | agent docs (Sonnet) | 4-8 min | 1 min | 18:51 |
| 2026-12-15 | Gripe batch 1, P1: freeze sampler (where the window thread is stuck), write-only; sent back once | agent feature (Sonnet) | 10-15 min | 5 min | 18:51-18:56 |
| 2026-12-15 | GG1-BUILD: batch builder for gripe batch 1 (10 branches merged, 36 first-run failures sorted, 4 real faults fixed, 4,213 tests green, old-code proof 11 of 15, two deploys) | batch build (Sonnet) | 15-35 min | 96 min | 17:22-18:58 |
| 2026-12-15 | Gripe batch 1, W1: windows, pages, profiles, Run, devices timed (45 steps), write-only | agent feature (Sonnet) | 10-20 min | 8 min | 18:51-18:59 |
| 2026-12-15 | Gripe batch 1, P1 follow-up: offsets only, sampling time not a late poster | agent follow-up (Sonnet) | 5 min | 1 min | 18:57 |
| 2026-12-15 | Gripe batch 1, Q5: second look at the freeze sampler and timed steps | audit agent (Sonnet) | 8-12 min | 5 min | 19:00-19:05 |
| 2026-12-15 | GG1-BUILD2: last round of batch 1 (compile, all suites, resolve_freeze fix, deploy) | batch build (Sonnet) | 20-35 min | 24 min | 19:00-19:24 |
| 2026-12-15 | Lead: final live checks, trace.log fault found and fixed, two builds and test runs | lead | no timing data | 17 min | 19:20-19:37 |
| 2026-12-15 | Gripe batch 1 end to end: 30 changes + Response Times wider and deeper (two agent build rounds, two lead builds) | batch, end to end | 45 min to 2 h 10 min | 2 h 40 min | 16:57-19:37 |
| 2026-12-15 | Lead: 2.0.3 number + notes + release build (1 min 50 s) | lead release build | 1-2 min build | 2 min | 19:42-19:44 |
| 2026-12-15 | Lead: package + installer 2.0.3 (70.7 MB, ISCC 23 s) | lead package + installer | 1-2 min | 1 min | 19:44-19:45 |
| 2026-12-15 | Lead: exit, backup, silent install of 2.0.3, failed start found (start folder write-protected, dill log), started from the Start menu entry | lead install | ~3 min | 4 min | 19:45-19:49 |
| 2026-12-15 | Lead: cause of the slow throttle map found (user's diagnostics, then read on the running program) | lead diagnosis | no timing data | 3 min | 19:53-19:56 |
| 2026-12-15 | Lead: slow map (2 fixes), start fault, Response Times behind its ticks, Logical Device button holds: code, tests, texts | lead fix (4 fixes, talk with the user between) | 3-8 min each | 20 min | 19:56-20:16 |
| 2026-12-15 | Lead: strict check, all suites (3,700 tests), old-code proof, release compile, test copy and live checks | lead checks | ~15 min | 15 min | 20:08-20:23 |
| 2026-12-15 | Gripe batch 2, 2A: window place, Esc, Paused tag, error box, saved messages (15, 17, 44, 51, 70, 87, 88, 108, 109), write-only | agent feature | 8-20 min | about 5 min | 20:25-20:30 |
| 2026-12-15 | Gripe batch 2, 2B: Home and Options items (18, 48, 49, 52, 68, 78, 89, 113), write-only | agent feature | 8-20 min | 7 min | 20:25-20:32 |
| 2026-12-15 | Gripe batch 2, 2C: Undo in Manage Modes, History (50, 86), write-only | agent feature | 8-20 min | 10 min | 20:25-20:35 |
| 2026-12-15 | Gripe batch 2, 2D: tool windows, vJoy Viewer (15, 19-21, 47, 58, 59, 66), write-only | agent feature | 8-20 min | about 5 min | 20:25-20:30 |
| 2026-12-15 | Gripe batches 2 and 3, 2S: spec, decisions, glossary | agent docs | 5-10 min | 6 min | 20:25-20:31 |
| 2026-12-15 | Gripe batch 3, 3A: mapping editor (30, 31, 65, 71, 73, 74; 33 stopped for a question) | agent feature | 8-20 min | 8 min | 20:25-20:33 |
| 2026-12-15 | Gripe batch 3, 3B: pictures and Print & Export (32, 34, 72) | agent feature | 8-20 min | 2 min | 20:25-20:27 |
| 2026-12-15 | Gripe batch 3, 3C: Device Library (36-38, 40, 54-56, 67, 74, 111) | agent feature | 8-20 min | 9 min | 20:25-20:34 |
| 2026-12-15 | Gripe batch 3, 3D: one search box everywhere (42, 105, 115) | agent feature | 8-20 min | 16 min | 20:32-20:48 |
| 2026-12-15 | Gripe batch 3, 3E: Search and Health (41, 43, 60) | agent feature | 8-20 min | 4 min | 20:25-20:29 |
| 2026-12-15 | Gripe batch 4, 4A: Module Setup (32, 35, 64, 80, 81) | agent feature | 8-20 min | 3 min | 20:32-20:35 |
| 2026-12-15 | Gripe batch 4, 4B: action panes (62, 83-85) | agent feature | 8-20 min | 3 min | 20:29-20:32 |
| 2026-12-15 | Gripe batch 4, 4C: macro, scripts, calibration (63, 77, 79, 107) | agent feature | 8-20 min | 4 min | 20:28-20:32 |
| 2026-12-15 | Gripe batch 4, 4D: Input Tester (91, 98, 110) | agent feature | 8-20 min | 3 min | 20:28-20:31 |
| 2026-12-15 | Gripe batch 4, 4E: plain texts (92-94, 99-101) | agent feature | 8-20 min | 9 min | 20:32-20:41 |
| 2026-12-15 | Gripe batch 4, 4E2: rest of 93 and 100 | agent follow-up | 5 min | 2 min | 20:42-20:44 |
| 2026-12-15 | Gripe batch 4, 4F: image names by table (95) | agent mechanical (Haiku) | 5-10 min | 5 min | 20:42-20:47 |
| 2026-12-15 | Gripe batch 4, 4G: greyed reasons, tabs, undo look (76, 102-104) | agent feature | 8-20 min | 5 min | 20:35-20:40 |
| 2026-12-15 | Gripe batch 4, 4S: texts and What's New | agent docs | 5-10 min | 5 min | 20:32-20:37 |
| 2026-12-15 | Gripe batches 2 to 4, 4S2: program map pass | agent docs | 5-10 min | 7 min | 20:49-20:56 |
| 2026-12-15 | GG2-BUILD2: batch 2 compiled, all suites | batch build | 20-35 min | 22 min | 20:33-20:55 |
| 2026-12-15 | Gripe batches 2 to 4, X1 to X4: gaps of the second looks (4 agents side by side) | agent fix | 3-8 min | 2-3 min each | 21:04-21:07 |
| 2026-12-15 | GG4-BUILD34: batches 2 to 4 together, goldens, all suites, deploy | batch build | 20-35 min | 45 min | 20:56-21:41 |
| 2026-12-15 | Lead: live checks of batches 2 to 4, fixes, window audit | lead checks + fixes | no timing data | 24 min | 21:43-22:07 |
| 2026-12-15 | Lead: final run of batches 2 to 4 (clippy, all suites, compile, window audit, 1,834 Python tests) | lead checks | ~15 min | 10 min | 22:07-22:17 |
| 2026-12-15 | Lead: last live checks (30, 31, 34, 44, 47, 63, 65, 66, 72, 98, 99, 110), two small fixes, rerun of the touched tests | lead checks + fixes | no timing data | 13 min | 22:17-22:30 |
| 2026-12-16 | Lead: the 7 answers to gripe batches 2 to 4 (code, spec, Help, tests, stored results, try-out) | lead fix (7 small changes) | 3-8 min each | 24 min | 04:18-04:42 |
| 2026-12-16 | Lead: final run of everything | lead checks | ~10 min | 10 min | 04:42-04:52 |
| 2026-12-16 | Lead: two unsteady tests made steady (shared folder, equal file times), suites repeated | lead fix | 3-8 min | 14 min | 04:52-05:06 |
| 2026-12-16 | Lead: the other wording slips (gripe 101; code, spec, Help, about 20 stored test answers, try-out, commit) | lead fix | 3-8 min each + ~10 min tests | about 50 min (two full runs) | 16:00-16:42 |
| 2026-12-16 | Two agents (Sonnet): to-do list checked against the Rust program, 43 items | agent review | 5-8 min | 2 and 3 min | 16:51-16:54 |
| 2026-12-16 | Lead: own axis names in Trace, menu words, 28 old branches, to-do list, plan 199, picture 195, full run | lead fix | 3-8 min each + ~10 min tests | ~30 min | 16:49-17:08 |
| 2026-12-16 | RESET (Sonnet): Reset Name written with tests and docs | agent feature | 3-8 min | 3 min | 17:10-17:13 |
| 2026-12-16 | Lead: live updates stop for hidden windows (measure, build, a C++ name clash found by measuring, measure again), Reset Name checked live + folder fix, commit | lead feature | ~40 min (rough guess) | 58 min (with a break for the stuck Alt key) | 17:10-18:07 |
| 2026-12-16 | Lead: full run with the Python tests alongside | lead checks | ~10 min | 7.5 min | 17:59-18:07 |
| 2026-12-16 | Lead: build from the committed code, package, installer 2.0.2 (70.9 MB, ISCC 22 s) | lead package + installer | rough guess 10 min with the install | 2.5 min | 19:38-19:41 |
| 2026-12-16 | Lead: exit, backup (341 MB), silent install of 2.0.2 over 2.0.3 (exit 0), start from the Start menu entry, check | lead install | ~3 min | 2 min | 19:40-19:42 |
| 2026-12-16 | Lead: 2.0.3 release prep: version, notes, full map check by script, Python tests (1834 passed) and lint in a clean checkout | lead release prep + map check | ~25 min (2.0.2 prep) | ~8 min | 20:46-20:54 |
| 2026-12-16 | CI run 49963252178 (2.0.3): rust job failed at Clippy, seen_tests compiled without qt_base; fixed; all CI Rust steps run locally | CI failure + lead fix | no data | 13 min | 20:55-21:08 |
| 2026-12-16 | CI run 49965036324 (2.0.3, after the fix): check, rust, package all green | CI | 28-36 min | 33 min | 21:08-21:41 |
| 2026-12-16 | Release workflow 49969671907 (publish): 2.0.3 published, Setup 65.5 MB + zip 51.1 MB, tag on e52da965a | release workflow | 18 min (2.0.2) | 18 min | 21:41-21:59 |
| 2026-12-17 | Lead: full check of Export / Import Device on the published 2.0.3: automatic tests (5 min), every step on screen, report | lead live check | no timing data | 30 min | 10:22-10:52 |
| 2026-12-17 | Export / Import code audit A1-A6, read only, in parallel (A4 Opus, the rest Sonnet): 5 to 8 min each | audit agents | 5-10 min | 8 min | 10:51-10:59 |
| 2026-12-17 | Lead: auditors' findings tried in the test copy (two further freezes proven, one crash not), merged report | lead live check + report | ~15 min (guess) | 8 min | 10:56-11:04 |
| 2026-12-17 | Export / Import fixes part 1, X1-X7 (7 agents side by side, code and tests without cargo) | agent feature/fix | 8-20 min | 3 to 17 min each | 11:31-11:48 |
| 2026-12-17 | Lead: part 1 merged, join fixes, build, all suites, stored answers, window audit, screen checks | lead join + checks | no timing data | 55 min | 11:48-12:43 |
| 2026-12-17 | Export / Import fixes part 2, Y1-Y3 (3 agents side by side) | agent fix | 3-8 min | 2 to 4 min each | 13:24-13:28 |
| 2026-12-17 | Y5: 51 switched-off window tests revived (47 pass, 4 stay off) | agent tests | no timing data | 7 min | 13:24-13:31 |
| 2026-12-17 | Y4: five files of switched-off window tests revived (45 pass, no program fault) | agent tests | no timing data | 15 min | 13:24-13:39 |
| 2026-12-17 | Lead: part 2 merged, all Rust tests (4,432) | lead checks | ~8 min | 8 min | 13:30-13:38 |
| 2026-12-17 | Lead: last marks, stored answers, build, deploy, Python tests, window tests, screen checks of part 2 | lead join + checks | no timing data | ~25 min | 13:34-13:58 |
| 2026-12-17 | Lead: plan for three faults, code audit of same-name sticks (five states on screen), program map, decisions, glossary, indexes | lead audit + docs | 5-10 min (review) | not clocked at the start | ended 14:18 |
| 2026-12-17 | B (Sonnet): Undo follows Save Profile As, 13 tests | agent fix | 3-8 min | 8 min | 14:22-14:30 |
| 2026-12-17 | C (Sonnet): a second stick takes its folder's "(2)" name, 8 tests | agent fix | 3-8 min | 7 min | 14:22-14:29 |
| 2026-12-17 | Lead: Copy window, Redo, joins, 4 + 4 failing tests, build, all suites, screen checks | lead fix + checks | ~35 min after the agents | 45 min | 14:21-15:06 |
| 2026-12-17 | Lead: audit of which files Undo changes, the fix for Undo of a Swap with tests, all suites, every case on screen, papers | lead audit + fix + checks | 3-8 min + ~35 min | 45 min | 15:06-15:52 |
| 2026-12-17 | Lead: package and installer from the merged code (70.9 MB, ISCC 36 s), backup (342 MB), silent install over 2.0.3 (exit 0, 8 s), start from the Start menu, check | lead package + installer + install | ~5 min (timings: 2.5 + 2 min) | 6 min | 16:09-16:15 |
| 2026-12-17 | Lead: release 2.0.4 prep: version, notes, full map check by script, installer (70.9 MB), install and check (What's New shows 2.0.4), lint and 1,835 Python tests in a clean checkout, push | lead release prep + map check | ~25 min | 10 min | 18:57-19:07 |
| 2026-12-17 | CI run 50198456027 (2.0.4): check, package, rust all green | CI | 28-36 min | 37 min | 19:07-19:44 |
| 2026-12-17 | Release workflow 50203899306 (publish): 2.0.4 published, Setup 65.6 MB + zip 51.3 MB, tag on 4ecb8e180 | release workflow | 18 min | 18 min | 19:46-20:04 |
| 2026-12-18 | Writing guide draft (claude/writing-guide.md, 33 before/after pairs from real text; lead alone) | docs | 3-8 min | ~10 min | 09:00 start by clock; research before it ~5 min |
| 2026-12-18 | Before/after pictures of the guide on the real screens (What's New, Help, Device Library; Qt text drawn on gremlin-ctl screenshots; lead alone) | lead mock-up | no timing data | ~5 min | 09:01-09:05 by clock |
| 2026-12-18 | Language audit: 10 read-only agents (QML x2, Rust x3, Help x3, What's New redraft of 18 versions, glossary), Sonnet | review / read-only study | 5-10 min (15 for Help, core) | ~25 min by agent reports (lead shell clock unreliable this morning) | Help agents read whole files (~25k words each); NEWS rewrote 436 entries |
| 2026-12-18 | Lead: brief, split, checks of 3 claims + 12-row spot check, combined README | lead docs | ~10 min | ~10 min | |
| 2026-12-18 | Language rewrite: 10 rewrite agents (Sonnet), then fix-up, guard test, long-sentence pass | agent rewrite | 10-25 min each (rough guess) | ~2-9 min each by agent clock | 09:26-09:46; 9 of 10 restarted once (worktrees cut from an old commit) |
| 2026-12-18 | Language rewrite: stored answers and frozen copies, 4 crate fixers, full runs (4,524 Rust, 1,838 Python, ~120 window tests), leftover strings | batch build | 20-45 min | ~165 min | 09:46-12:30; stored answers can't be regenerated (the Python program is gone), and three more wording sweeps each cost a rerun |
| 2026-12-18 | Lead: package + installer + backup + install of 2.0.4, twice (first, then with two texts corrected) | lead package + installer + install | ~6 min | 8 min + 5 min | 12:24-12:40 |
| 2026-12-18 | Release 2.0.5 prep (lead): version, notes, map check by script, package, installer, install and check, quick tests | lead release prep + map check | ~10 min | 8 min | 12:56-13:01 plus 2.0.4 put back on the PC |
| 2026-12-18 | CI run 50366802432 (2.0.5): check, package, rust all green | CI | 37 min | 31 min | 13:01-13:32 |
| 2026-12-18 | Release workflow 50372473525 (publish): 2.0.5 published, Setup 65.6 MB + zip 51.3 MB, tag on cd2b09dd4 | release workflow | 18 min | 19 min | 13:33-13:52 |
| 2026-12-18 | Audit for editing unplugged devices: 4 read-only agents + lead checks + plan file | review / read-only study | 5-10 min | 3 min (agents), ~12 min with the lead | Explore agents, Sonnet |
| 2026-12-18 | Four pictures for editing unplugged devices, on real screenshots (Device Bindings, Module Setup x2, card menu) + Sensitivity fault confirmed on screen | lead mock-up | ~5 min | ~8 min | |
| 2026-12-18 | Editing unplugged devices: compile fixes, twin-name fix, new window tests made to pass (11) | lead fixes + targeted tests | - | ~30 min | 14:33-15:04 |
| 2026-12-18 | Full suites for it: Rust 4557, Python 1838 (2.6 min), windows 130 + audit 5 (5 min) | full test run | ~15 min | ~14 min | 15:04-15:18, side by side |
| 2026-12-18 | Package + 2.0.5 installer, backup, silent install, live check on the real unplugged devices | installer and install | - | ~6 min | 15:18-15:24, approximate |
| 2026-12-18 | Audit: sharing devices between people, 3 read-only agents (Sonnet) | review / read-only study | 5-10 min | 2, 2 and 3 min | 15:23-15:27 |
| 2026-12-18 | Two-PC sharing test (6 routes, 2 scripts) + report | lead test | ~15-20 min (guess) | ~11 min | 15:23-15:34 |
| 2026-12-18 | Code audit before the sharing fixes: 3 read-only agents (Sonnet) + lead checks and 2 more PC B tests | review / read-only study | 5-10 min | 2-3 min (agents), ~7 min with the lead | 15:39-15:46, approximate |
| 2026-12-18 | Eight pictures for sharing devices, on real screenshots | lead mock-up | 5-10 min | ~10 min | approximate |
| 2026-12-18 | Sharing devices: spec, shared core and contract (lead) | lead planning + code | - | ~11 min | 16:02-16:12 |
| 2026-12-18 | Sharing devices: 8 agents side by side (3 Opus, 5 Sonnet) | agent feature / docs | 5-10 min each | 6-21 min each, 22 min in all | 16:12-16:34; S-LIB longest |
| 2026-12-18 | Sharing devices: merge, test fixes, two-PC test to green, Logical Device fault | lead merge + fixes | ~15 min | ~45 min | 16:22-17:13 |
| 2026-12-18 | Sharing devices: full suites (Rust 4648, Python 1838, windows 144 + audit 5), pictures | full test run | ~15 min | ~18 min | 17:05-17:23 |
| 2026-12-18 | Sharing devices: package, installer, backup, install, check | installer and install | ~6 min | ~5 min | 17:23-17:28 |
| 2026-12-18 | Sharing devices, the whole batch | whole batch | 75-100 min (estimate) | ~86 min | 16:02-17:28 |
| 2026-12-18 | CI run on the 2.0.6 push | ci | ~31 min | 38 min | 17:39-18:17, green |
| 2026-12-18 | Release workflow 2.0.6 (build + publish) | release | ~19 min | 12 min | 18:17-18:29 |
| 2026-12-19 | Library configurations: code analysis, 6 read-only agents (5 Sonnet, 1 Haiku) | review / read-only study | 5-10 min | 1-4 min each | 04:18-04:22 |
| 2026-12-19 | Library configurations: spec, decision, contract, worktrees (lead) | lead planning | - | ~7 min | 04:18-04:25, beside the analysis |
| 2026-12-19 | Library configurations: 9 builder agents side by side (approximate) | agent feature | 5-10 min each | 4-19 min each | 04:26-04:46 |
| 2026-12-19 | Library configurations: merge and first build (approximate) | lead merge + build | - | ~7 min | 04:41-04:48 |
| 2026-12-19 | Library configurations: 5 checking agents (reviews, look, speed, Help; approximate) | review | - | ~17 min | 05:06-05:23 |
| 2026-12-19 | Library configurations: fixes after the checks (approximate) | agent fix | 3-8 min per agent | ~31 min in all | 05:09-05:40 |
| 2026-12-19 | Library configurations: checks and fixes from the first build to the last fix (approximate) | whole batch step | - | ~52 min | 04:48-05:40 |
| 2026-12-19 | Library configurations resumed from the handover: read handover, plan, contract, spec, the three unfinished branches | lead planning | - | ~6 min | 06:14-06:20 |
| 2026-12-19 | Lead: finish cfg/active (model mark, bindings_home) and cfg/app, merge 4 branches into cfg/base | lead fixes | no timing data | ~5 min | 06:20-06:25 |
| 2026-12-19 | Lead: check (fmt, clippy) twice + release build 1m18 + deploy cfg-deploy3, twice | lead checks + build | 3-8 min (rough guess) | ~4 min | 06:23-06:29 |
| 2026-12-19 | Lead: Undo model fix (to-do 208), core and app Library tests, 2 test faults found and fixed | lead fixes + targeted tests | - | ~6 min | 06:26-06:34 |
| 2026-12-19 | PY-RUN (Sonnet): Python checks and lint, 1845 passed, 2 record guards | agent test run | ~15 min | 2 min | 06:32-06:34 |
| 2026-12-19 | LOOK (Sonnet): screenshots at 100/150/200 % against the approved pictures | agent look check | ~20 min | 13 min | 06:32-06:45 |
| 2026-12-19 | WIN-RUN (Sonnet): window tests on cfg-deploy3 (9 new, 23 Library, 143 others), 1 test fixed | agent test run | ~25 min | 18 min | 06:32-06:50 |
| 2026-12-19 | Lead: replays re-recorded and the diff read, full Rust run (4,722 tests, 6 min), lint fix | lead checks | 10-20 min (rough guess) | ~7 min | 06:35-06:42 |
| 2026-12-19 | Lead: three commits reworded (Spec lines), to-do guard | lead records | 3-5 min (rough guess) | ~2 min | 06:43-06:45 |
| 2026-12-19 | RECORDS (Sonnet): REVIEWS.md, PLAN.md status, map section 11 | agent records | ~8 min (lead release prep + map check) | 1 min | 06:47-06:48 |
| 2026-12-19 | Lead: window test 2 per the user's answer (9/9 pass), decision recorded | agent fix (lead) | ~5 min (agent fix) | ~3 min | 06:51-06:54 |
| 2026-12-19 | Package + 2.0.6 installer (71.3 MB, ISCC 22 s), backup, silent install, live check, restart from the shortcut | installer and install | ~6 min | ~3 min | 06:54-06:57 |
| 2026-12-19 | Lead: merge cfg/base into rust-port (2 list conflicts, both kept), record guards | lead merge | - | ~1 min | 06:56-06:57 |
| 2026-12-19 | Program plugins: code study, 6 read-only agents (Sonnet) | review / read-only study | 5-10 min | 2-5 min each | 05:53-05:58 |
| 2026-12-19 | Lead: merge plan/program-plugins into rust-port (1 timings conflict, both kept), to-do 205, guard tests | lead merge | a few min (rough guess) | ~5 min | 06:59-07:04 |
| 2026-12-19 | Lead: program plugins spec proposal (SPEC.md, page 15 S1-S27 + changes) | lead planning | 15-30 min (rough guess) | ~4 min | 06:59-07:03 |
| 2026-12-19 | Lead: program plugins build contract, workspace members, 10 worktrees | lead planning | - | ~6 min | 07:03-07:09 |
| 2026-12-19 | Program plugins step 1: 10 builder agents side by side (2 Opus, 8 Sonnet), no cargo | agent feature | 15-45 min each (rough guess) | 2-17 min each (FFI 2, ELITE-UI 3, LINK 3, EXAMPLE 4, QML 5, DOCS 5, CORE 7, VJOY 10, ELITE 10, HOST 17) | 07:11-07:28 |
| 2026-12-19 | Lead: merge 9 branches (no conflicts), validity reconcile, plugins folder setting, deploy script, check + clippy + partial Rust tests, 5 fixes, merge HOST | lead merge + fixes | - | ~8 min | 07:21-07:29 |
| 2026-12-19 | Program plugins: batch build (program, helper, ctl, tester, 2 plugin DLLs) + deploy | lead build | 3-6 min (rough guess) | 1m50 build, ~2 min with deploy | 07:30-07:31 |
| 2026-12-19 | Program plugins: full Rust run 1 (fmt, clippy, all tests): 8 failures + lint, fixed | full test run | 7-10 min | 10 min + ~4 min fixes | 07:32-07:46 |
| 2026-12-19 | FIX (Sonnet): three host gaps (hat press, pane check, running) | agent fix | 10-20 min (rough guess) | 2 min | 07:32-07:34 |
| 2026-12-19 | E2E (Sonnet): end-to-end plugins window test, 9 pass + 1 real bug found | agent test writing | 20-30 min (rough guess) | 11 min | 07:32-07:43 |
| 2026-12-19 | Program plugins: full Rust run 2: all pass | full test run | ~10 min | 9 min | 07:43-07:52 |
| 2026-12-19 | Program plugins: rebuild + Python (1851 pass, 1 QML fail) + audit + window tests (6 fail: Help chapter count) | full test run | ~25 min | 16 min | 07:52-08:08 |
| 2026-12-19 | Lead: lint, QML test and Help count fixes; window suite again (190, all pass); screenshots vs drawings | lead fixes + full window run | - | ~14 min | 08:08-08:22 |
| 2026-12-19 | Lead: Elite command table from EliteIntel's catalogue (download, converter rewritten for the real layout, 3 Rust tests + 1 window test updated, DLL rebuilt, plugin tests 20 + window 10 pass), rule 5 folder, records | lead fixes + targeted tests | few min (rough guess) | ~10 min | 16:09-16:19 |
| 2026-12-19 | Lead: plugin wording Turn On -> Enable (14 files: QML, Help, guide, 4 Rust messages, spec, glossary, decision), rebuild + redeploy (1 min 21 s), window tests 26 + Rust plugin tests 55 pass; living documents and handover | lead fixes + build + targeted tests | rebuild 5-10 min (from earlier rows) | ~13 min | 16:19-16:24 |
| 2026-12-19 | Gripe 3 research: 4 read-only agents (Sonnet) on how other Elite tools find the game + lead summary | review / read-only study | 5-10 min | 1-4 min (agents, by the shell clock), ~4 min with the lead | 16:38-16:42 |
| 2026-12-19 | Gripe 9 research: 3 read-only agents (Sonnet) on the words for catching a control + lead summary | review / read-only study | 5-10 min | 1-3 min (agents), ~5 min with the lead | 17:00-17:05 |
| 2026-12-19 | Plugins gripes + step 2: code study (7 read-only agents: 6 Sonnet, 1 Haiku) + editing research (1 Sonnet) | review / read-only study | 5-10 min | 1-12 min per agent; 17:18-17:33 with the lead | 17:18-17:33 |
| 2026-12-19 | Plugins gripes + step 2 build wave 1: 10 agents (A1 S 2 min, A2 Opus 18 min, A3 Opus 7 min, B1 Opus 9 min, B2 S 3 min, B3 S 2 min, C S ~2 min, D1 S 6 min, D2 S 2 min, F S 4 min) | agent build (no cargo) | rough guess 30-60 min | 2-18 min per agent; wave 17:52-18:10 | 17:52-18:10 |
| 2026-12-19 | Wave 2: FU (S, Find uses list + devices, ~4 min), E2E (S, 7 tests, 2 min), MAP (Haiku, 2 min); lead merges 13 branches with 3 small fixes, early compile 1 min 55 s, 0 errors | agent build + lead merge | - | ~12 min | 18:00-18:12 |
| 2026-12-19 | Batch build + checks for gripes + step 2: compile fixes (4), lint fixes (3), Python fixes (5), WFIX (S, 2 min, 5 window-test reads), window suite 11 min, installer 23 s, backup, silent install 6 s | full batch build + tests + install | build 5-10 + run ~10 + window 10-15 | ~33 min | 18:12-18:45 |
| 2026-12-19 | Gripe list 2 research: 3 read-only web agents (Sonnet) on Elite keybind tools, companion apps and player pain points | review / read-only study | 5-10 min | 1-2 min each by the clock | 19:00-19:02 |
| 2026-12-19 | Gripe list 2: final fixes (lead 3, W1 2 bugs, W2 no bug), installer, backup, install | lead fixes + install | - | ~25 min | 19:46-20:12 |
| 2026-12-19 | Control API batch 1 (10 build agents C1-C10, Sonnet, no cargo) | agent build, contract work | 20-40 min each | 4-12 min each by the clock | 20:00-20:25 |
| 2026-12-19 | Control API batch 2 (9 build agents D1-D9, Sonnet, no cargo) | agent build, contract work | ~45 min each (rough) | 1-16 min each by the clock | 20:41-20:57 |
| 2026-12-19 | Control API fixers (FIX1, FIX2, G1, F1, F3, H1, H2, K1, M1, N1, N2; targeted cargo allowed) | agent fix | 15-25 min | 2-15 min each | 20:41-21:40 |
| 2026-12-19 | User answers 1a-3a (E1 window size, E2 program.exit busy/discard, E3+E4 Qt fades off in test mode) | agent fix | 10-20 min | 2-12 min each | 20:52-21:04 |
| 2026-12-19 | Living documents sweep (L1, docs only) | docs agent | ~30 min | ~12 min | 21:18-21:30 |
| 2026-12-19 | Full Rust run (fmt, clippy x2, all tests) on both batches | test run | ~10 min | 4-9 min | 21:08-21:17, 21:22-21:26 |
| 2026-12-19 | Full window suite (plg-w2.sh test/parity_ui), 260+ tests | test run | ~15 min | 7.5-9.5 min | 20:36-20:46+, 21:27-21:35 |
| 2026-12-19 | Installer (plg-inst.sh) | package | ~1 min | ~1 min | 21:35-21:36 |
| 2026-12-20 | Control API reference: generator from `help` (test mode, 149 calls), reference, guard test (6), links in README, page 13, MCP README, CLAUDE.md release step (lead) | docs + tool + test | 3-8 min per agent, ~10 min with guard (timings.md: agent fix / feature / docs) | ~25 min (interleaved with the hang check) | 06:05-06:30 |
| 2026-12-20 | Code audit of plugins/base: 7 read-only agents (2 Opus, 5 Sonnet) + lead checks of the top findings + audit file | review / read-only study | 5-10 min | agents 2-5 min each, ~7 min with the lead | 06:39-06:46 |
| 2026-12-20 | Device Library freeze fix (LAYOUT, Opus): cause in LibraryCard.qml Column, one-line fix, window test hangs on old QML (3 of 3) and passes on new, Library window tests 48 pass | agent fix | 3-8 min (+ investigation) | 17 min | 06:34-06:51 |
| 2026-12-20 | Audit fixes: 10 parallel agents (HOST, APICORE, DATA, ELITE, PIPE Opus; INFO, TESTWIN, QML, CTL, DOCS Sonnet) + BYAPI (Opus) + 8 short follow-ups | agent fix / feature / docs | a batch of parallel agents ~10 min, more for the big ones | 4-17 min each (QML ~70 min with the 150% repro); all done 07:30 | 07:13-07:30 |
| 2026-12-20 | Lead: merge 11 branches, 6 cross-owner fixes, 4 compile/clippy rounds to clean | lead fixes + build | no row for this mix | ~10 min | 07:22-07:31 |
| 2026-12-20 | Python unit suite on the merge (under load from the Rust run) | quick tests | ~2 min | 2 min 14 s, 1969 pass, 5 fail (3 stale reference, 1 Help sentence, 1 guard-scanner catch) | 07:32-07:34 |
| 2026-12-20 | Audit fixes: Rust rerun after 7 fixes (fmt, clippy x2, 64 groups) + API reference refresh | full test run | ~15 min | ~3 min (warm) | 07:43-07:46 |
| 2026-12-20 | Window suite + behaviour tests on fx/merge, then behaviour alone | full window run | 10-15 min | 8 min 14 s + 42 s | 07:47-07:57 |
| 2026-12-20 | Lead: diagnostics complaint study (vJoy Viewer, Output View, Change Mode, Auto Mapping Tool vJoy 1), audit README and plan | review / read-only study | 5-10 min | ~5 min | 07:51-07:56 |
| 2026-12-20 | Lead: complaint follow-ups (his exports read, pill code check, 7 mock-ups on his screenshots, questions 1-8c recorded, to-do 211-212) | review / read-only study + mock-ups | no timing data for mock-ups; rough guess 10 min | ~80 min of conversation, lead work a few min per step | 07:56-09:17 |
| 2026-12-20 | SCRIPTS: 2 stale test_scripts.py tests (fail on the 2026-12-19 build too; 06 S10/S12) rewritten; fx/scripts 5db7e67d1 | agent fix (Sonnet, Python tests) | 3-8 min | 1 min | 10:21-10:22 |
| 2026-12-20 | LOADWATCH: pytest stall watch skips control calls waiting in pipe_wire; fx/loadwatch bd30d0232 | agent fix (Sonnet, Python tests) | 3-8 min | 1 min | 10:21-10:22 |
| 2026-12-20 | Behaviour suite on plugins/base after both fixes (214 passed, 7 skipped) | test run | ~1 min | 42 s | 10:23-10:24 |
| 2026-12-20 | VSPEC: vJoy Viewer batch spec (03, 02, 04, 07, 08, 01; S153-S159, S101-S102, S165, S140) | agent docs (Sonnet) | 3-8 min | 3 min | 10:24-10:27 |
| 2026-12-20 | Lead: picture 20 (Save Diagnostics) drawn on the real dialog, checked, sent | mock-up on real picture | no timing data; guess 5 min | ~5 min | 10:34-10:39 |
| 2026-12-20 | VSPEC2 + picture 20 + 9 code agents (RUNTIME, VIEWER, QUICKTAP, PILL, OUTPUTVIEW, HOMECARD, AUTOMAP, DIAGCOLLECT, DIAGDIALOG) | Rust port agents in parallel, no cargo | 5-10 min each | 1-13 min each (VIEWER 13) | 10:33-10:49 |
| 2026-12-20 | Wiring and fix agents (DIAGWIRE, AUTOUNDO, PILLNAME, VIEWFIX, OUTWIRE, MAPDOCS, E2E, DEADCODE, OLDPROOF, TESTVJOY, SAMEMODE, CLAIMRUN) | agent fix / docs | 3-10 min each | 1-9 min each | 10:41-11:35 |
| 2026-12-20 | Lead: merges, 4 compile and 3 lint rounds, merge fixes | lead checks | ~7 min | ~25 min | 10:49-11:01 |
| 2026-12-20 | Full Rust run (67 groups, 5,313 tests) on vw/merge | lead checks | 7-10 min | 9 min | 11:28-11:37 |
| 2026-12-20 | RUSTFIX (8 test-side failures, cargo in j3) | agent fix with cargo | 5-15 min | 11 min | 11:10-11:21 |
| 2026-12-20 | Window suite (289) + behaviour (214) on the final build | full window run | 9-10 min | 9 min 14 s + 42 s | 11:39-11:49 |
| 2026-12-20 | WINFIX + DIAGTEST + VIEWTEST + GREYTEST (8 new window tests, all test faults) | agent fix in parallel | 3-15 min | 1-8 min | 11:50-11:58 |
| 2026-12-20 | ACTAUDIT (672 controls, read-only) | audit agent | no data; guess 15 min | 6 min | 12:02-12:08 |
| 2026-12-20 | Final window run 289 passed; backup, installer 22 s, silent install 5 s, start via Explorer | full window run + install | 9 + 3-6 min | 8 min + 1 min | 11:59-12:09 |
| 2026-12-20 | Release 2.0.7: 4 CI runs (each ~20-37 min), all failed on checks not mirrored locally | CI | 37 min | ~2.5 h in total | 12:16-14:45 |
| 2026-12-20 | Action list: spec + contract (ACTSPEC), 13 code agents, sweep, RIGMENU, RESTART, ACTDOCS | agents in parallel | no data; guess 60-90 min | ~40 min writing (12:12-12:59) | 12:12-12:59 |
| 2026-12-20 | Action list: fixes (ACTFIX, ACTFIX2, PYFIX, EXITFIX, QMLPROP, SMOKEFIX, HWPRINT) and test rounds, incl. a PC freeze (~2 h 40 min lost) | agent fix + test runs | no data | ~5 h with the freeze | 12:59-17:45 |
| 2026-12-20 | Final check: window 317 + behaviour 214 + Python 1,978 + CI Rust steps, in parallel under a memory watch | full run | 10-12 min | 10 min | 17:45-17:52 |
| 2026-12-20 | Package, installer 20 s, silent install, start via Explorer | install | 3-6 min | 3 min (after a non-Qt rebuild trap) | 17:52-17:55 |
| 2026-12-20 | Elite crash after install: crash dump analysis (CRASHDUMP), reproduction (REPRO 5/5) | agents in parallel | no data | ~10 min | 17:59-18:09 |
| 2026-12-20 | Elite fixes in parallel: ELITEROWS (names + heading crash, 2 rounds), NOTFOUND, ELITETEST, CRASHSCAN, WINSMOKE | agent fix / test-only agents | 10-20 min each | 2-17 min each (ELITEROWS 22 min with the second round) | 18:03-18:25 |
| 2026-12-20 | Merge 5 branches + warm build (Rust plugin only) | batch build | 3-8 min | 1 min | 18:14-18:15 |
| 2026-12-20 | Fixes found by the new tests: DRVFIX, DEVINFOFIX, GUARDTEST, HWTEST, RECORDS2 (Sonnet) | agent fix / test-only / docs | 10-15 min | 1-5 min each | 18:16-18:21 |
| 2026-12-20 | Lead: stale-test fixes (Health pin, Elite device_check, Supercruise), Missing devices array fix | lead fix | no data | ~10 min | 18:15-18:25 |
| 2026-12-20 | Open-every-window + Elite window tests on the final build (66) | targeted test run | 1-2 min | 23 s | 18:24-18:25 |
| 2026-12-20 | Test conversion to-do 215: 9 agents (Sonnet), each its own files, before/after runs | agents in parallel | no data; guess 30-60 min | 3 min each for the first 5 (18:30-18:33) | 18:30- |
| 2026-12-20 | SPLIT-MAIN: qml/Main.qml 3381→2283, 7 pieces, before/after shots + 269 window tests on two copies (Opus) | agent split (QML window) | no data; guess 60-90 min | 32 min | 22:10-22:42 |
| 2026-12-20 | SPLIT-DME: DialogDeviceMappingEditor.qml 6114→3933, 11 parts, 6 shot pairs, 69 window tests x2 (Opus) | agent split (QML window) | no data; guess 60-90 min | 17 min | 22:10-22:27 |
| 2026-12-20 | SPLIT-ELITE: Elite Main.qml 3313→1947, 11 pieces + WindowActions, 8 shot pairs (Opus) | agent split (QML window) | no data; guess 60-90 min | 20 min | 22:10-22:30 |
| 2026-12-20 | SPLIT-STATUS: StatusPage.qml 1628→1232, 4 pieces, 5 shot pairs (Sonnet) | agent split (QML window) | no data; guess 60-90 min | 6 min | 22:14-22:20 |
| 2026-12-20 | SPLIT-PACK: DialogDevicePack.qml 1937→1244, 4 pieces, 4 shot pairs (Sonnet) | agent split (QML window) | no data; guess 60-90 min | 11 min | 22:14-22:25 |
| 2026-12-20 | SPLIT-SENS: SensitivityWindow.qml 1839→837, 18 pieces, 28 shot pairs (Sonnet) | agent split (QML window) | no data; guess 60-90 min | 12 min | 22:14-22:26 |
| 2026-12-20 | SPLIT-LIB: WindowDeviceLibrary.qml 1790→1254, 4 pieces, 8 shot pairs (Sonnet; waited 11 min for the shared unit-test lock) | agent split (QML window) | no data; guess 60-90 min | 24 min | 22:14-22:38 |
| 2026-12-20 | SPLIT-VKB: VkbRigEditor.qml 1994→1279, 9 QML + 3 JS, 19 shot pairs (Sonnet) | agent split (QML window) | no data; guess 60-90 min | 21 min | 22:14-22:35 |
| 2026-12-20 | SPLIT-AEM: ui action_editor_models.rs 6414→4143, 4 include! parts; gremlin_ui 1179 tests (Sonnet; cold gremlin_ui test build ~8 min) | agent split (Rust module) | no data; guess 60-90 min | 11 min | 22:20-22:31 |
| 2026-12-20 | SPLIT-DPK: core device_pack.rs 4514→234, 11 parts; core 1764 tests (Sonnet) | agent split (Rust module) | no data; guess 60-90 min | ~9 min | 22:26-22:35 |
| 2026-12-20 | SPLIT-CORETESTS: 6 core files' inline tests to <name>/tests.rs; core 1771 tests (Sonnet, warm build folder) | agent split (Rust tests move) | no data; guess 45-75 min | 3 min | 22:27-22:30 |
| 2026-12-20 | FIX-HWJUMP: Elite Show in Hardware scroll target (real bug, old-code proof) (Sonnet) | agent fix | 20-30 min (agent fix) | 13 min | 22:30-22:43 |
| 2026-12-20 | Lead: 11 merges (1 conflict), one-card test retarget, gremlin_ui qt_base lib tests (~5 min warm) | lead merge | no data | ~15 min | 22:30-22:46 |
| 2026-12-21 | GF-LIBRARY: 32.5 picture digest, gripe 38, 08 AU-64 export name with id, 33d one pack version, dup helpers, 2 QML + 4 Rust tests; not compiled (a4a433acb) | agent fix (several gaps, no cargo) | no data; not quoted | 15.5 min | 06:26-06:41 |
| 2026-12-21 | GF-RUNTIME: 32.2 plugin mode, 32.9 quick Stop/Run, 32.10 Xbox trace, 32.11 twin name, stale tester watch, pack temp folders, 32.15 test, 33k spec, set_switched removed; 9 new tests; not compiled (de4a62558) | agent fix (several gaps, no cargo) | no data; not quoted | 16 min | 06:26-06:42 |
| 2026-12-21 | MERGE-MAP: gf-gapdocs merge, 7 map pages line by line (Sonnet) | agent docs | 5-10 min | ~1 min | 06:45 |
| 2026-12-21 | GF-TRUTHY: 4 truthy copies to json_value::truthy, update.rs left (different rule) (Sonnet) | refactor | ~10 min (refactor 5-10) | <1 min | 06:47-06:48 |
| 2026-12-21 | FU-OSC: q40 a IPv6 zone in allow-list + test; osc.rs truthy is not a copy (Sonnet) | agent fix | ~15 min | ~1 min | 06:47-06:48 |
| 2026-12-21 | FU-SSM: stopped, 33h second half conflicts with 12 S43 (rows across USB ports) (Opus) | agent fix | ~20 min | ~1 min | 06:47-06:48 |
| 2026-12-21 | FU-PACK: q34 a saved answers, q43 a linkSize + test (Sonnet) | agent fix | ~15 min | ~1.5 min | 06:47-06:48 |
| 2026-12-21 | FU-SMALL: q41 note, q42 typed folder + test, q44/45 sentence + Help (Sonnet) | agent fix | ~15 min | ~1.5 min | 06:47-06:49 |
| 2026-12-21 | Lead: compile check after 7 merges (fmt + 3 clippy), 1 error fixed (OSC id in a test) | lead compile check | ~5-10 min | 4 min | 06:45-06:49 |
| 2026-12-21 | TAG-RETAG: 239 statements retagged to real tests, page 10 tags fixed, checker reads QML tests (Sonnet) | agent docs | ~15 min | ~2 min | 06:47-06:49 |
| 2026-12-21 | GF-UNDO: one Undo Import owner (core import_undo.rs), q35-39, 7 new tests; not compiled (4f9641950) (Opus) | agent feature (shared owner) | no data; not quoted | 13 min build + 3 min design | 06:26-06:29, 06:38-06:51 |
| 2026-12-21 | Lead: 5 merges, tag-retag line-by-line merge (script), S59b tag, G55/G56 order | lead merge | no data | ~4 min | 06:49-06:50 |
| 2026-12-21 | GF-DEVMAP: page size owner (new QML type), photo writer, one write_problem, Help Leader rows; G12 stopped (would change chip text); not compiled (5244951e1) (Opus) | refactor (several owners) | ~20 min | 8 min | 06:47-06:55 |
| 2026-12-21 | GF-EDITORAREA: py_float alias, OSC id copies, dead items, macro include! to mod, comments, truthy, review; not compiled (d3b46f4c9) (Opus) | refactor + review | ~20 min | 10 min | 06:47-06:57 |
| 2026-12-21 | FU-SSM: 33h second half option a, twin rows + 4 tests, golden edited by hand (73e83b345) (Opus) | agent fix | ~15 min | 4 min | 06:57-07:01 |
| 2026-12-21 | SCOUT-G12: two label producers compared, design proposed (read-only, Sonnet) | review / read-only study | 5-10 min | ~3 min | 07:00-07:03 |
| 2026-12-21 | TAG-HONEST: honest tags pages 01-13 (partly 291, UI only 120, none+to-do 35) + 79 missed retags (Sonnet) | agent docs | ~10 min | 5 + ~4 min | 06:59-07:04, 07:05-07:09 |
| 2026-12-21 | FIX-SIDEPANEL / FIX-TYPED / FIX-DIAG / FIX-EXPORT: 4 test fixes after the compile check (Sonnet/Haiku, shared warm build folder) | agent fix (test) | 5-10 min | 2-6 min each | 07:01-07:07 |
| 2026-12-21 | GF-G12: one mode chain + one binding text owner (core binding_text.rs), pool search text, 10 new tests; not compiled (2c7b2aa19) (Opus) | refactor (shared owner) | rough guess 15-25 min | 10 min | 07:04-07:14 |
| 2026-12-21 | FIX-DIAG follow-up: diagnostics backend saved texts scrubbed (Haiku) | agent fix (test) | ~5 min | 4 min | 07:07-07:11 |
| 2026-12-21 | GF-G12B: Search parent modes on core mode chain, dead pairing column (Sonnet) | agent fix | ~10 min | ~1 min | 07:14-07:15 |
| 2026-12-21 | SPLIT-UIWIN: search_window 1920->280, module_window 1821->182, main_window/backend 1636->137 (Sonnet) | agent split (Rust module) | 20-30 min | 4 min | 07:15-07:19 |
| 2026-12-21 | SPLIT-EDIT2: macro_tag 1843->103, sensitivity_window 1784->52, sensitivity_model 1763->354 (Sonnet) | agent split (Rust module) | 20-30 min | 6 min | 07:14-07:20 |
| 2026-12-21 | SPLIT-AEM: action_editor_models 4143->269, 9 bridges by editor family (Sonnet) | agent split (Rust bridge) | 20-30 min | 7 min | 07:14-07:21 |
| 2026-12-21 | SPLIT-BRIDGE: profile_qml_model, input_viewer_model, device_library_model impls by subject (Opus) | agent split (Rust bridge) | 20-30 min | 8 min | 07:14-07:22 |
| 2026-12-21 | SPLIT-CORE: config, search_index, os_errors, settings table by subject (Sonnet) | agent split (Rust module) | 20-30 min | 8 min | 07:14-07:22 |
| 2026-12-21 | SPLIT-LIBUI: device_library_window 1648->44, device_library_ops 1708->52, backends/modules 1697->404 (Sonnet) | agent split (Rust module) | 20-30 min | 11 min | 07:14-07:25 |
| 2026-12-21 | SPLIT-APP: shell/program 1855->840, diag_calls 1518->169, osc_host 1511->432, screen_saver_win 2143->79 (Sonnet) | agent split (Rust module) | 20-30 min | 11 min | 07:14-07:25 |
| 2026-12-21 | DOC-NOTES: What's New draft lines (Sonnet) | agent docs | ~10 min | ~1 min | 07:28-07:29 |
| 2026-12-21 | UI-SMALL: page_default on page_size, 3 unused QML methods removed; Undo retry stopped (rules differ) (Sonnet) | agent fix | 10-15 min | ~1 min | 07:28-07:29 |
| 2026-12-21 | DOC-HELP: Help vs today's changes, 7 updates (Sonnet) | agent docs | 10-15 min | 2 min | 07:28-07:30 |
| 2026-12-21 | DOC-RECORDS: 16 reports into the repo, indexes, to-do 226-228 (Sonnet) | agent docs | ~10 min | ~1 min | 07:28-07:29 |
| 2026-12-21 | DOC-MAP: map README counts (open gaps 151->99), AGENTS.md, 56 stale sizes (Sonnet) | agent docs | ~15 min | 6 min | 07:28-07:34 |
| 2026-12-21 | TAG-PARTLY: 28 of 52 partly tags named (Sonnet) | agent docs | ~15 min | 3 min | 07:28-07:31 |
| 2026-12-21 | SCOUT-SPINE: Delete Spine, no bug (+ right-click trace) (Sonnet) | read-only study | ~5 min | ~1 min | 07:30-07:32 |
| 2026-12-21 | GF-COPYUNDO analysis: 12 differences, stopped for questions 8-11 (Opus) | read-only study | n/a | ~2 min | 07:29-07:31 |
| 2026-12-21 | RETRY-OWNER: one picture removal retry in core picture_delete.rs (Sonnet) + lead fix: sharing violation counts as held | agent fix | 5-10 min | 2 min + 2 min lead | 07:31-07:35 |
| 2026-12-21 | FIX-UIQT: ui compile after the splits, bridges flat in src/, include! helpers to modules, ui 1309 tests (Opus) | agent compile fix | rough guess 20-40 min | 20 min | 07:26-07:46 |
| 2026-12-21 | FIX-APPOS: app/os_win/drivers compile after the splits (Sonnet) | agent compile fix | rough guess 15-30 min | 20 min | 07:26-07:46 |
| 2026-12-21 | GF-COPYUNDO build: Copy Undo on the one owner, 8a-11a + resolve id check (Opus) | agent feature | rough guess 45-60 min | 14 min | 07:32-07:46 |
| 2026-12-21 | Q19-PYERROR: editors' plain error type (Opus) | agent refactor | rough guess 20-30 min | 14 min | 07:28-07:42 |
| 2026-12-21 | REVIEW-CORE / REVIEW-UI: independent bug reviews of today's changes (Opus, read-only) | review | ~20 min | ~4 / ~7 min | 07:38-07:45 |
| 2026-12-21 | FIX-RUNQ/SSMCACHE/ELITETICK/PROBE/CONFIRM/UI-NITS/APPLOG, PYERR-B/C, PYRIGHT-CHECK, MERGE-DOCS, CI-MIRROR, SWEEP-PATHS, FIX-LIBTESTS, FIX-INSTALLER, ENTITY-DATA, SPINE-TEST (Sonnet) | agent fix / docs | 5-15 min | 1-6 min each | 07:34-07:50 |
| 2026-12-21 | PREP-PICTURES round 3: 55 "needs a state" pairs → 62 ready, 13 skipped (scripts only, not run) | prep | ~10 min | ~6 min | 08:19–08:25 |
| 2026-12-21 | SCOUT-OSERR2: trace six OS-error callers to the screen (read-only) | review | 5-10 min | ~4 min | 08:21–08:25 |
| 2026-12-21 | REVIEW-3: review of the error-word change on merge-pyerr (read-only) | review | 5-10 min | ~7.5 min | 08:18–08:26 |
| 2026-12-21 | OSERR-CALLERS-A: five places to plain_reason (no cargo) | fix | 3-8 min | 3 min | 08:24–08:27 |
| 2026-12-21 | COMMENTS-ACTIONS: 19 a comment rewording, actions crate, 66 files (Sonnet, no cargo) | agent docs | 3-8 min | 5 min | 08:24–08:29 |
| 2026-12-21 | FIX-REVIEW3: REVIEW-3's four low findings + 3 tests (Sonnet, no cargo) | agent fix | 3-8 min | 1 min | 08:28–08:29 |
| 2026-12-21 | REVIEW-OSERR: review of plain_reason helper + five callers (Sonnet, read-only) | review | 5-10 min | 3 min | 08:28–08:31 |
| 2026-12-21 | COMMENTS-OS: 19 a comments, 90 files in 6 crates (Sonnet, no cargo) | agent docs | 3-8 min | 7 min | 08:24–08:31 |
| 2026-12-21 | COMMENTS-ELITE: 19 a comments, scripting 8 files (Sonnet, no cargo) | agent docs | ~6 min | <1 min | 08:30–08:31 |
| 2026-12-21 | COMMENTS-POLISH: tidy 43 thin comment lines after 19 a (Sonnet, no cargo) | agent docs | 3-8 min | 1 min | 08:31–08:32 |
| 2026-12-21 | OSERR-FIXUP: REVIEW-OSERR findings, socket/mbcs/work-folder texts (Sonnet, no cargo) | agent fix | 3-8 min | ~1.5 min | 08:31–08:32 |
| 2026-12-21 | OSERR-CALLERS-B: 5 shown places to plain words + 4 tests (Sonnet, no cargo) | agent fix | 3-8 min | 2 min | 08:29–08:31 |
| 2026-12-21 | OSERR-CALLERS-C: device file read, profile save failure, History saved answer (Sonnet, no cargo) | agent fix | 3-8 min | 2 min | 08:32–08:34 |
| 2026-12-21 | OSERR-CALLERS-D: SSM elevated start, OSC network texts (Sonnet, no cargo) | agent fix | 3-8 min | 1 min | 08:33–08:34 |
| 2026-12-21 | SCOUT-PYFORM: sweep for Python-style text still shown (Sonnet, read-only) | review | 5-10 min | ~6 min | 08:32–08:38 |
| 2026-12-21 | OSERR-CALLERS-E: Reset work folder, Save Diagnostics answer, gremlin-ctl, 2 sweep hits (Sonnet, no cargo) | agent fix | 3-8 min | 1 min | 08:36–08:37 |
| 2026-12-21 | OSERR-HELPER: plain_reason owner + 7 tests + review fixes (Sonnet, core cargo) | agent feature | 3-8 min | 16 min | 08:22–08:38 |
| 2026-12-21 | FIX-APPTESTS: 3 app failures (2 goldens re-recorded after Copy Undo, 1 test race) (Sonnet, cargo) | agent fix | ~10 min | 9 min (6 min first build) | 08:29–08:38 |
| 2026-12-21 | COMMENTS-UI-A round 1: regex pass, 342 lines, 830 left (Sonnet) | agent docs | ~12 min | 2 min | 08:37–08:39 |
| 2026-12-21 | Lead: merge 8 branches into act/stage2, 5 conflicts settled by script | lead merge | — | ~4 min | 08:38–08:42 |
| 2026-12-21 | COMMENTS-UI-B round 1: 74 files, ~170 lines left (Sonnet) | agent docs | ~12 min | 3 min | 08:37–08:40 |
| 2026-12-21 | OSERR-CORE: Clear History text, option.set/get texts, busy from the error (Sonnet, no cargo) | agent fix | 3-8 min | 4 min | 08:36–08:40 |
| 2026-12-21 | COMMENTS-APP: 76 files, comment lines only (Sonnet) | agent docs | ~8 min | 4 min | 08:38–08:42 |
| 2026-12-21 | COMMENTS-UI-B2: ui m-z second round, 55 files (Sonnet) | agent docs | ~10 min | 2 min | 08:40–08:42 |
| 2026-12-21 | COMMENTS-CORE-B: core subfolders, 76 files, ~450 lines (Sonnet) | agent docs | ~12 min | 6 min | 08:37–08:43 |
| 2026-12-21 | TEXTS-A: 18/20/23 texts part 1, 31 files (Sonnet, no cargo) | agent fix | rough guess ~15 min | 7 min | 08:36–08:43 |
| 2026-12-21 | COMMENTS-APP2: app shell + tool hosts, 29 files (Sonnet) | agent docs | ~10 min | 2 min | 08:42–08:44 |
| 2026-12-21 | COMMENTS-CORE-A: core top-level, 87 files, 770→102 lines (Sonnet) | agent docs | ~12 min | 8 min | 08:37–08:45 |
| 2026-12-21 | SCOUT-OLDNAMES: old-code citations without the word Python (Sonnet, read-only) | review | 5-10 min | 2 min | 08:42–08:44 |
| 2026-12-21 | SCOUT-LIVINGDOCS: living documents check (Sonnet, read-only) | review | 5-10 min | 1-2 min | 08:43–08:44 |
| 2026-12-21 | TEXTS-B1: profile load words, OSC port text (Sonnet, no cargo) | agent fix | 3-8 min | 1 min | 08:44–08:45 |
| 2026-12-21 | WRITEPROB-ONE: one wording table for write/save failures + tests (Sonnet, core cargo) | agent fix | ~12 min | 6 min | 08:39–08:45 |
| 2026-12-21 | COMMENTS-UI-A2: ui action_editor/device_map/binding_pages, 74 files, 279→14 (Sonnet) | agent docs | ~12 min | 6 min | 08:39–08:45 |
| 2026-12-21 | DOC-TODO: 5 stale to-do/index lines (Sonnet) | agent docs | ~6 min | <1 min | 08:46 |
| 2026-12-21 | COMMENTS-TESTS-CORE: core test comments, 73 files, 243→35 (Sonnet) | agent docs | ~10 min | 2 min | 08:45–08:47 |
| 2026-12-21 | COMMENTS-TESTS-REST: other test comments, 165 files, 489→38 (Sonnet) | agent docs | ~12 min | 2 min | 08:45–08:47 |
| 2026-12-21 | COMMENTS-UI-A3: ui backends + a-l, 115 files, 496→13 (Sonnet) | agent docs | ~15 min | 8 min | 08:39–08:47 |
| 2026-12-21 | REVIEW-OSERR2: second error wave review (Opus, read-only) | review | 5-10 min | 5 min | 08:41–08:46 |
| 2026-12-21 | DIAG-TOKENS: zip placeholders follow the sentence, 24 a (Sonnet, no cargo) | agent fix | 3-8 min | 1 min | 08:46–08:47 |
| 2026-12-21 | COMMENTS-REVIEW: read-through and repair of 4 comment commits, 109 files (Sonnet) | agent docs | ~12 min | 3 min | 08:45–08:48 |
| 2026-12-21 | OLDNAMES-SMALL: old-code names in 9 small crates, 30 files (Sonnet) | agent docs | ~10 min | 2 min | 08:46–08:48 |
| 2026-12-21 | DOC-S98: Help + S98 follow the program, 25 a (Sonnet) | agent docs | 3-8 min | 1 min | 08:48–08:49 |
| 2026-12-21 | FIX-OSERR-CORE: per-kind setting words (exhaustive), vanished file not damaged (Sonnet) | agent fix | 3-8 min | 1 min | 08:48–08:49 |
| 2026-12-21 | OLDNAMES-UI-MZ: ui m-z old-code names, 73 files (Sonnet) | agent docs | ~15 min | 2 min | 08:49–08:51 |
| 2026-12-21 | OLDNAMES-APP: app old-code names, 60 files, 208 lines (Sonnet) | agent docs | ~12 min | 2 min | 08:49–08:51 |
| 2026-12-21 | TRUTHY-REST: truthy copies, 1 merged, 7 documented (Sonnet) | agent refactor | 5-10 min | 3 min | 08:48–08:51 |
| 2026-12-21 | SPEC-TIDY: decided lines into section 12 (Sonnet) | agent docs | ~6 min | 1 min | 08:50–08:51 |
| 2026-12-21 | FIX-OSERR-ACT: OSC log flood, HRESULT words, ctl path, bundle folder (Sonnet, no cargo) | agent fix | 3-8 min | 3 min | 08:48–08:51 |
| 2026-12-21 | OLDNAMES-TESTS: test-file old names, 115 files; quality pass partial (Sonnet) | agent docs | ~15 min | 4 min | 08:48–08:52 |
| 2026-12-21 | OLDNAMES-CORE: core old-code names, 109 files (Sonnet) | agent docs | ~15 min | ~3 min | 08:49–08:52 |
| 2026-12-21 | POLISH-UI-MZ: 52 thin docs rewritten, signal/notice checked (Sonnet) | agent docs | 3-8 min | 1 min | 08:51–08:52 |
| 2026-12-21 | OLDNAMES-UI-AL: ui a-l + backends old names, 86 files (Sonnet) | agent docs | ~15 min | 7 min | 08:48–08:55 |
| 2026-12-21 | TEXTS-B2: last approved texts 18 #4/#8-#11, 20 #4, sensitivity (Sonnet, no cargo) | agent fix | ~12 min | 3 min | 08:50–08:53 |
| 2026-12-21 | POLISH-APP: read ~210 app comment lines, 9 fixed (Sonnet) | agent docs | 3-8 min | <1 min | 08:53 |
| 2026-12-21 | TESTS-OP-REST: ~418 'old program' test comment lines read, 36 rewritten (Sonnet) | agent docs | ~12 min | 1 min | 08:53–08:54 |
| 2026-12-21 | TESTS-OP-CORE: 139 core test lines read, 35 rewritten (Sonnet) | agent docs | ~12 min | 1 min | 08:53–08:54 |
| 2026-12-21 | POLISH-CORE: read 777 core comment lines, 27 docs added/fixed, 9 broken sentences (Sonnet) | agent docs | ~10 min | 1 min | 08:53–08:54 |
| 2026-12-21 | POLISH-UI-AL: ~75 ui a-l comment fixes, all J1/J2 port markers gone from ui (Sonnet) | agent docs | ~10 min | 1-2 min | 08:53–08:54 |
| 2026-12-21 | SCOUT-PROPTEXT: 3 leftover texts traced, 2 reach the screen (Sonnet, read-only) | review | ~6 min | 3 min | 08:53–08:56 |
| 2026-12-21 | SCOUT-PICDIFF: expected picture differences for 62 pairs (Sonnet) | review | ~8 min | 2 min | 08:55–08:57 |
| 2026-12-21 | SCOUT-HELPTEXT: quotes of changed texts in Help/docs/release notes (Sonnet) | review | ~8 min | 2 min | 08:55–08:57 |
| 2026-12-21 | DOC-RELNOTES: What's New lines for today's texts + Help line (Sonnet) | agent docs | ~6 min | <1 min | 08:58 |
| 2026-12-21 | TEXTS-HISTSET: History setting restore texts, 26 a (Sonnet, no cargo) | agent fix | 3-8 min | 1-2 min | 08:57–08:58 |
| 2026-12-21 | TEXTS-PROPS: damaged action setting texts, one owner in props.rs, 26 a (Sonnet, no cargo) | agent fix | 3-8 min | 2 min | 08:57–08:59 |
| 2026-12-21 | MAP-NEW: map/doc guards on the merged tree, to-do 201 removed (Sonnet) | agent docs | ~10 min | 1 min | 09:00–09:01 |
| 2026-12-21 | HELD-UI: held ui files, 59 files, 269 lines (Sonnet, scripted) | agent docs | ~10 min | 1 min | 09:00–09:01 |
| 2026-12-21 | REVIEW-FIXES: review of 6 code-fix commits (Opus, read-only) | review | 5-10 min | 6 min | 08:55–09:01 |
| 2026-12-21 | HELD-APP: held app files, 35 files, 166 hits to 0 (Sonnet) | agent docs | ~10 min | 2 min | 09:00–09:01 |
| 2026-12-21 | HELD-CORE: held core files, 68 files, 317 hits to 0 (Sonnet) | agent docs | ~10 min | ~3 min (agent clock unclear) | 08:59–09:02 |
| 2026-12-21 | DOC-TESTNAMES: gone test names in live docs (Sonnet) | agent docs | ~6 min | 1 min | 09:01–09:02 |
| 2026-12-21 | POLISH-HELD-APP: 5 docs, 10 wraps (Sonnet) | agent docs | ~8 min | 1 min | 09:02–09:03 |
| 2026-12-21 | POLISH-HELD-UI: ~110 garbled/thin ui comments fixed, 30 wraps (Sonnet) | agent docs | ~10 min | 3 min | 09:01–09:04 |
| 2026-12-21 | POLISH-HELD-CORE: ~55 core comment fixes, 30 wraps (Sonnet) | agent docs | ~8 min | 2 min | 09:02–09:04 |
| 2026-12-21 | DOC-TIMINGS: rules of thumb re-checked against today's ~115 rows (Sonnet) | agent docs | ~6 min | <1 min | 09:04 |
| 2026-12-21 | REVIEW-MERGE: 33 merge commits checked, 4 small findings (Opus, read-only) | review | ~12 min | 5 min | 09:00–09:05 |
| 2026-12-21 | REVIEW-TEXTS: 5 text commits reviewed, 2 broken goldens + 3 wording points (Opus, read-only) | review | 5-10 min | 10 min | 08:55–09:05 |
| 2026-12-21 | FIX-RF: 3 test fixes, errno map, folder wording, busy rule, update truthy bug (Opus, no cargo) | agent fix | ~15 min | 4 min | 09:02–09:06 |
| 2026-12-21 | MERGE-PYERR: 5 branches merged, compile fixes, clippy clean, core/os_win/app tests (Sonnet, cargo) | merge | rough guess 20-30 min | 51 min | 08:15–09:06 |
| 2026-12-21 | FIX-TEXTOF: update settings Json text via py_repr::value_str + test (Sonnet, no cargo) | agent fix | ~6 min | <1 min | 09:13 |
| 2026-12-21 | FIX-RT: REVIEW-TEXTS 6 items + 27 a note reasons (Sonnet, no cargo) | agent fix | ~12 min | 7 min | 09:07–09:14 |
| 2026-12-21 | Whole-day review workflow: 3 reviewers + 3 skeptics, 20 findings, 14 confirmed (Sonnet/inherit) | review | ~10 min | 9.5 min | 09:15–09:24 |
| 2026-12-21 | FIX-WDR-UPDATE: Float/Hat plain text in update text_of (Sonnet, no cargo) | agent fix | ~5 min | <1 min | 09:25 |
| 2026-12-21 | FIX-WDR-UI: 5 ui review findings (Sonnet, no cargo) | agent fix | ~10 min | 1 min | 09:25–09:26 |
| 2026-12-21 | FIX-WDR-ACTIONS: axis-mode value, curve type 26 a, division text, guard doc (Sonnet, no cargo) | agent fix | ~8 min | 1 min | 09:25–09:26 |
| 2026-12-21 | FIX-WDR-APP: lazy History title, one plain_error_reason owner (5 copies), wiring note quotes (Opus, no cargo) | agent fix | ~15 min | 7 min | 09:25–09:32 |
| 2026-12-21 | Lead: check8 (compile check after the 08:40 merges) — fmt + clippy 1 found the into_owned error; left running and blocked PRECHECK-B2's build folder 09:47-10:04; stopped | lead compile check | ~15 min | stopped after 84 min | 08:40–10:04 |
| 2026-12-21 | MERGE-BIG: 16 branches merged, 119 clippy doc-indent fixes, test/golden fixes, clippy clean, crate tests pass except 2 FIX-RT + 3 outside (Sonnet, cargo) | merge | ~30 min | 81 min | 08:52–10:13 |
| 2026-12-21 | FINAL-MERGE: precheck-b2 into merge-big, leftovers, clippy x3 clean, all crate tests pass except 2 window_audit (need the build) (Opus, cargo) | merge | ~30 min | 34 min | 10:14–10:48 |
| 2026-12-21 | Python unit tests (3 parts) during the build: 6 failures; 4 fixed (proc_tree, reference regen, What's New lengths), 2 were the temp-home rustup env, 1 ctl passed on re-run | test + lead fix | 5-8 min | ~3 min + 4 min fixes | 10:50–10:57 |
| 2026-12-21 | End build: stage2-build.sh (release, 6 program crates) + deploy_batch | build | rough guess 10-20 min | 12 min | 10:49–11:01 |
| 2026-12-21 | Window audit against the end build: found Convert Spine and Delete Spine declared twice in the Device Mapping Editor; fixed (QML only, no rebuild), pin list updated, audit 8/8 | test + lead fix | rough guess 2-5 min | 15 min (7 min test compile) | 11:01–11:16 |
| 2026-12-21 | Open every window (script) on the new build: 1 warning = the Convert Spine duplicate in the stale deployed QML; re-deployed, 34 ok / 0 warnings | window check | ~8 min | 1 min + 1 min | 11:12–11:13 |
| 2026-12-21 | FIX-ELITE-TICK: Elite Allow-writing race in ReplyHandler.qml (Opus, QML only) | agent fix | 10-16 min | 3 min | 11:28–11:31 |
| 2026-12-21 | Window suite re-run (GREMLIN_TEST_PART_LIMIT=2400, deployed program): 442 passed, 1 failed (Elite tick), 2 skipped | full run (windows) | 11-12 min | 10.5 min | 11:27–11:38 |
| 2026-12-21 | FIX-ELITE-TICK round 2: same-object reassign never re-read the binding; new object each time (Opus, QML only, live diagnostics) | agent fix | 10-16 min | ~3 min | 11:39–11:41 |
| 2026-12-21 | Elite fix merged + redeployed; Elite and Plugins window tests 29 passed | lead check | ~3 min | 1 min | 11:41–11:42 |
| 2026-12-21 | DOC-LIVING: living documents check (1 Help quote, plans status, 2 to-do items, 1 What s New line) (Sonnet) | agent docs | 10-15 min | 3 min | 11:39–11:42 |
| 2026-12-21 | CI mirror first try: env slip (temp USERPROFILE broke cargo, no deployed program for window tests) | lead slip | - | 1 min | 11:41–11:42 |
| 2026-12-21 | CI mirror 2nd try: Python check job ok (unit 1-3, behaviour 214), parity_ui random order 8 failed/435 passed (order-dependent tests); Rust steps exit 101 = mirror script bug (relative log path inside native/), script fixed | CI mirror | ~25 min | 11 min | 11:43–11:54 |
| 2026-12-21 | CI mirror Rust: clippy x3 (dev profile) clean, cargo deny ok | CI mirror | ~10 min | 4 min | 11:58–12:02 |
| 2026-12-21 | CI mirror Rust: cargo test workspace + ui/shim (dev profile) all passed | CI mirror | rough guess 10-15 min | 6 min | 12:02–12:08 |
| 2026-12-21 | Picture compare shots (56 sheets; 7 recipes failed, never run before) | picture compare | rough guess 10-15 min | 2 min | 12:09–12:11 |
| 2026-12-21 | FIX-PICS: 7 picture recipes repaired, 6 shots added (Sonnet) | agent fix | ~12 min | 2 min | 12:11–12:13 |
| 2026-12-21 | Package + manifest check (46 passed) + installer 24 s | installer | 1-3 min | under 1 min | 12:13–12:13 |
| 2026-12-21 | PIC-REVIEW: 49 picture sheets checked (Sonnet, read-only) | picture review | rough guess 10 min | 2 min | 12:13–12:14 |
| 2026-12-21 | FIX-PICS parts 2-3 (Mapping Editor edit mode; L5, L6, G85, G101, Live Log) and FIX-PICS-ELITE (E03, E08, E09, P6/P6c) | agent fix | ~12-15 min | 2-5 min each | 12:14–12:21 |
| 2026-12-21 | Lead: Output View not-claimed look (question 1 b): spec S158, QML move, Help, new test (fails on old QML), 16 tests, quick tests, commit | lead fix | 3-8 min + ~2 min | ~12 min | 12:20–12:32 |
| 2026-12-21 | FIX-ORDER: 7 of 8 order-dependent window tests fixed (test files only; Sonnet), 1 not reproduced | agent fix | rough guess 25-30 min | 34 min | 11:58–12:32 |
| 2026-12-21 | Lead: Elite empty-area text (3 b): spec, QML, Help, new test (fails on old), 28 tests, installer rebuilt | lead fix + installer | 3-8 min + ~2 min | ~6 min | 12:24–12:30 |
| 2026-12-21 | Lead: Elite Hardware row anchors fix, merge FIX-ORDER, redeploy, unit tests 1315 passed, lint | lead fix + quick tests | - | ~4 min | 12:32–12:36 |
| 2026-12-21 | Random-order window run (seed 244066): 442 passed, 3 failed (order-dependent tests) | window suite | ~11 min | 11 min | 12:33–12:44 |
| 2026-12-21 | Lead: 2 Elite test order fixes + axis helper save; 4-seed check; behaviour 214 passed | lead fix + targeted tests | - | ~6 min | 12:44–12:50 |
| 2026-12-21 | FIX-ORDER2: axis editor tests (Device Pack left the stick claiming buttons only) (Sonnet) | agent fix | ~20 min | 2 min | 12:48–12:50 |
| 2026-12-21 | Random-order window run (seed 7): 444 passed, 1 failed (Elite banner) | window suite | ~11 min | 11 min | 12:50–13:01 |
| 2026-12-21 | FIX-ORDER3: Elite banner test timing race (Sonnet) | agent fix | ~20 min | 7 min | 13:01–13:08 |
| 2026-12-21 | Random-order window run (seed 11): 444 passed, 1 failed (Output Module Setup after a 3-min Elite test) | window suite | ~11 min | 11 min | 13:01–13:12 |
| 2026-12-21 | HANG-CHECK: seed-11 Output Module Setup failure: no hang (log stamps are run-relative), Xbox card left selected; test fixed (Opus) | agent investigation + fix | rough guess 25 min | 6 min | 13:13–13:19 |
| 2026-12-21 | Final random-order window run (seed 13): 445 passed, 0 failed | window suite | ~11 min | 11 min | 13:19–13:30 |
| 2026-12-21 | Installer rebuilt (manifest 46 passed), data backup (787 files, 335 MB), silent install 7 s, start via Explorer, log check | installer and install | 3-6 min | 2 min | 13:30–13:32 |
| 2026-12-21 | Push act/stage2 to origin rust-port (fast-forward aa889ccc1..8708f7789, 754 commits); CI run 50881698743 started | push | - | 1 min | 13:33 |
| 2026-12-21 | CI run 50881698743 (rust-port): package ok; check failed (to-do 226 format, fixed ca265c845); rust failed (pictures_match_python, runner only) | CI | ~50 min | 49 min | 13:33–14:22 |
| 2026-12-21 | CI-PICTURES: Qt test-thread panics now reach the test with text and place; picture asserts name their case; cause not found locally (Opus) | agent investigation | rough guess 30 min | 25 min | 14:26–14:51 |
| 2026-12-21 | FIX-226 (Xbox card selected opens Xbox Setup) (Sonnet) | agent fix | 3-8 min | 2 min | 16:23–16:25 |
| 2026-12-21 | PIC-TOLERANCE (picture test by pixels for processor-sensitive cases) (Sonnet) + lead hook removal | agent fix | rough guess 30 min | 12 + 5 min | 16:17–16:35 |
| 2026-12-21 | SCOUT-XBOX-OFF (read-only design trace) (Opus) | scout | rough guess 25 min | ~25 min | ~16:03–16:28 |
| 2026-12-21 | Xbox output switch batch: 6 agents XO-A..F (spec first), writing only | agents (parallel) | rough guess 25-35 min each | 2-8 min each | 16:46–16:53 |
| 2026-12-21 | Lead: merges, 3 small fixes, fmt + clippy x3, crate tests, action ids, release build 2m48, window tests 85, window audit 8, pictures | lead merge + build + tests | - | ~22 min | 16:48–17:10 |
| 2026-12-21 | Dev install: installer 28 s, backup, gremlin-ctl program exit, silent install 6 s, start via Explorer | dev build install | 2-3 min | 2 min | 17:08–17:10 |
| 2026-12-21 | Live window timing on the user's PC (gremlin-ctl + Response Times): 27 windows, then the repeated-question audit (AUDIT-REPEAT, Sonnet, read-only) | measurement + audit | rough guess 15 min | ~12 min | 17:26–17:38 |
| 2026-12-21 | Window-speed batch: 7 agents (WS-A owner, C editor/pages, D Home, E picker/HidHide, F Live Log, G docs, VIEWER-SPEED), writing only | agents (parallel) | rough guess 30-40 min each | 6-16 min each | 17:28–17:53 |
| 2026-12-21 | TR-ROWS (3 trace rows) + LL-REFRESH (Live Log add-and-drop) + LIVE-DUP (double lines, real, fixed) + WS-C file fix | agents (parallel) | rough guess 20-30 min | 3-8 min each | 17:54–18:06 |
| 2026-12-21 | Follow-ups FU-227..232 (6 agents) and test fixers FX-A/B/C | agents (parallel) | rough guess 15-30 min | 2-12 min each | 18:04–18:36 |
| 2026-12-21 | Lead: merges, compile fixes, clippy x3 rounds, crate tests (5153 + 1369 passed), release build, window audit 8 | lead merge + checks + build | - | ~50 min with waits | 17:53–18:49 |
| 2026-12-21 | Docs: DOC-LIVE (map + audit) and DOC-NOTES (What's New + Help) in parallel, lead to-do/timings | docs agents | rough guess 15-30 min | 4-5 min each | 18:53–18:59 |
| 2026-12-21 | Window tests 445/1 (Elite folder helper race, fixed in the test), installer 28 s, backup, quit, install 6 s, start, re-time 27 windows | window suite + install + measurement | ~11 + 2 + 5 min | 11 + 1 + 2 + 2 min | 18:49–19:06 |
| 2026-12-21 | FU-SHIM: to-do 231 shim dialog tests stall under load (cause in Qt's folder-list low-priority thread; shared dialog window, deterministic pending test, above-normal test priority) | agent fix (tests, load proof) | 3-8 min (table: agent fix); fix pass guessed 30-45 min | 43 min (28 cause + 15 fix) | 19:11–19:55 |
| 2026-12-21 | Lead: release 2.0.7 checks part A (fmt, clippy x3, workspace tests; all cached) | check | rough guess 25 min | 1 min | 19:40–19:41 |
| 2026-12-21 | Lead: release 2.0.7 part B (clippy x3, UI tests 1369, unit, build+deploy, window audit 8/8, window tests 446, installer + manifest 46) | check + build | rough guess 60-75 min | 19 min | 19:55–20:14 |
| 2026-12-21 | CI on rust-port for release 2.0.7 (run 50952083509: check, package, rust all green) | CI | ~44 min (last run) | 42 min | 20:15–20:57 |
| 2026-12-21 | Release workflow 2.0.7 (run 50958630648, build + publish) | release | ~12 min (last run) | 18 min | 20:57–21:15 |
| 2026-12-21 | Lead: install released 2.0.7 on the user's PC (backup 784 files, exit save, silent install 6 s, start via Explorer, What's New + device recovery checked) | install | ~5 min (earlier installs) | 5 min | 21:15–21:20 |
| 2026-12-22 | Memory audit workflow: 3 scouts + 4 measurers on test copies + Opus re-check + Opus write-up (9 agents) | measuring | rough guess 45–70 min | 48 min | 03:10–03:58 |
| 2026-12-22 | Memory trace planning study: 4 read-only scouts + Opus options (5 agents) | review | 10–15 min | 6 min | 03:58–04:04 |
| 2026-12-22 | Lead: data-folder incident (stop runs, tool fix + dry check, backup, exit save, targeted repair of library and plugin state, log copies, restart, checks, record) | fix | rough guess 3–5 min (repair only) | 12 min (repair 5) | 03:55–04:07 |
| 2026-12-22 | Diagnostics toolbox study: 4 scouts + 6 domain scouts + Opus catalogue + Opus skeptic (12 agents, one restart to widen) | review | 15–25 min | 17 min (04:04–04:21, incl. restart) | 04:04–04:21 |
| 2026-12-22 | QML toolset study: 3 scouts + Opus design + Opus skeptic (5 agents) | review | 15–25 min | 22 min | 04:31–04:53 |
| 2026-12-22 | Lead: choice list work (one list of record, sizes measured, web size lookups, picks recorded; many reshapes, see one-stable-list) | docs | – | ~60 min | 04:53–05:52 |
| 2026-12-22 | Lead: hand-over and settings record | docs | ~3 min | 3 min | 05:52–05:55 |
| 2026-12-22 | Build now batch: contract + 12 writers + merge + build + checks + picture compare (16 agents) | feature batch | rough guess 1.5–2.5 h | 80 min | 06:08–07:30 |
| 2026-12-22 | Build now fix round: 7 fixers + rebuild + recheck + installer (8 agents) | fix batch | ~30–45 min | 50 min | 07:28–08:18 |
| 2026-12-22 | Lead: dev install (backup, exit save, silent install, start, checks) + VMMap snapshot of the old copy | install | ~5 min | 4 min | 08:18–08:22 |
| 2026-12-22 | Tray memory measuring: 6 measurers + Opus report + Opus check (8 agents) | measuring | rough guess 40–70 min | 85 min | 08:20–09:45 |
| 2026-12-22 | Lead: remaining picked rows listed, SPEC-FUT draft started, five to-decide rows moved to picked (list change note) | docs | ~3 min (rough guess) | 6 min | 14:22-14:28, 14:28-14:31 |
| 2026-12-22 | SPEC-FUT: spec text draft for the 35 Future program rows + 7 scripts (47 statements, 23 settings, 5 pictures; ec9df79a2) | agent docs (Opus) | 10-15 min | 13 min | 14:24-14:37 |
| 2026-12-22 | Future spec check: 4 read-only lenses (Sonnet numbers, Opus list/code/safety) + Opus editor; 57 findings, 22 corrections, settings 24-46 added (9dec4685b) | review + docs | 10-20 min (rough guess) | 19 min | 14:38-14:57 |
| 2026-12-22 | Future map copy + pictures: SPEC-COPY (Sonnet, 3 min, est 3-8), PIC-A (Opus, 12 min) + PIC-B (Sonnet, 8 min), est 15-30 rough; 4ee32b1f7, 594ac3142 | docs + pictures | 15-30 min (rough guess) | 13 min | 15:03-15:16 |
| 2026-12-22 | FT-CONTRACT: Future build contract, 44 groups (b1c757989); stopped while making worktrees (lead made the rest), first writer workflow stopped (waves of 4 ignored the contract order) | agent plan/contract (Opus) | 10-16 min | ~16 min | 15:03-15:19 |
| 2026-12-22 | FX-OFFSCREEN: test copies off-screen (C runtime env), Input Tester same fix, one env owner, guard scan, map (5c521bb83, 59a8a18ad, c3f740ff3) | agent fix (Sonnet) | 3-8 min | 4 min + 2 short resumes | 15:17-15:21 |
| 2026-12-22 | Memory cuts round 2: M-SEG, M-FONTPIC, M-FONTLOG + CHECK-SEG, CHECK-FONT; FX-STALL/QTCAT/QTD + REVIEW-FX + 2 fixers (11 agents) | measuring + fix batch | 50-80 min (rough guess) | 64 min | 14:33-15:37 |
| 2026-12-22 | Future wave 1: 39 writers (9 Opus, 30 Sonnet, 7 at once) + 8 Opus reviews + 25 fixers + FT-SPEC map rows (72 agents, no cargo) | feature batch | 45-75 min (rough guess) | 72 min | 15:22-16:34 |
| 2026-12-22 | Lead: merge of 4 fix branches + contract + 39 wave-1 branches on mem/ft-merge (one map conflict by hand) | merge | ~4 min per 5-8 branches (rule of thumb) | ~12 min | 16:16-16:28 |
| 2026-12-22 | Future wiring + compile check: FT-WIRE (Opus, 20 min) + 9 builder runs + 8 fixers; fmt + 3 clippy clean (1b2c9a823) | merge + compile fix | 1-2 h (rough guess) | 37 min | 16:28-17:05 |
| 2026-12-22 | Future wave 2: TRACEUI, DIAGUI, DEBUGMENU, PLACESEAM, LOCKOWNERS, TESTER -> TESTERSIGN + QMLAOT, FT-GAPS triage, 2 Opus reviews, 2 fixers (13 agents) | feature batch | 30-50 min (rough guess) | 53 min | 17:07-18:00 |
| 2026-12-22 | Lead: merge wave 2 (8 branches; 5 map conflicts merged word by word, one lost README line restored after a line-set check) | merge | ~4 min per 5-8 branches | ~10 min | 17:58-18:08 |
| 2026-12-22 | Future gap tasks B3-B12 + B14 docs/map, 2 Opus reviews, 4 fixers, merge, clippy line 1 clean in 3 rounds; line 2 stopped on a moved C++ header (27 agents) | feature + compile batch | 30-60 min (rough guess) | 33 min | 18:08-18:41 |
| 2026-12-22 | Future compile finish: GX-MOVE (qml_debug_ready into gremlin_qt_tools) + lead one-line module fix + clippy lines 2, 3, 4, 1 clean (0f2ae63ca) | compile fix | 10-30 min (rough guess) | 18 min | 18:41-18:59 |
| 2026-12-22 | Answers batch: FA-SEGHEAP, FA-COND, FA-OPENIDS, FA-REPLAY, FA-PLUGNAME, FA-SPEC, PIC-GDI, PIC-SYM, INV-PIPE, INV-FLASH, STACK-CHECK + Opus review (12 agents; review: all ok) | mixed batch | 15-30 min (rough guess) | 22 min | 19:00-19:22 |
| 2026-12-22 | FA-CTLDROP (gremlin-ctl old commands branch) and FA-STACKS (smaller script stacks) | agent fix (Sonnet) | 1-4 / 3-8 min | 1 min each by the clock | 19:08, 19:19-19:20 |
| 2026-12-22 | Lead: merge 10 answer branches (word merge; 2 decision rows mixed and restored by hand) + compile check of the merged batch (4 clippy lines clean in 7 builder rounds, 30ff43dc1) | merge + compile | 15-30 min (rough guess) | 13 min | 19:23-19:36 |
| 2026-12-22 | GX-GUARDS: Python unit guards on the merged batch (12 failures fixed: map test tags, 25 long sentences, control API help entries, proc_tree, safe-save list, test times, to-do proof); 1490 passed (1fbafc9a1) | agent docs + unit run (Sonnet) | 10-15 min (rough guess) | 6 min | 19:36-19:42 |
| 2026-12-22 | Study fixes (answers 1-5): FX2-PIPE, FX2-TOOLS, FX2-FLASHUI, FX2-FLASHSTART, FX2-SPEC + Opus review (1 fix) + merge + compile (4 clippy lines clean first round, f780dc255) | fix batch | 25-45 min (rough guess) | 39 min | 19:41-20:20 |
| 2026-12-22 | Lead: mem/ft-merge merged into mem/tools in act-stage2 (no conflicts, 6972df429); overnight run started | merge | ~4 min | 1 min | 20:21 |
| 2026-12-22 | NT-TESTS: all five test lines on the merged Future batch (round 3) | test run | 20-45 min (rough guess) | 4 min | 21:16-21:20 |
| 2026-12-22 | NT-BUILD: release build + deploy_batch (act-stage2-deploy) | build | ~3 min | 2 min | 21:20-21:22 |
| 2026-12-22 | NT-PROG: window audit, parity_ui, call tests, rebuild (round 3) | test run | 10-15 min (rough guess) | 14 min | 22:22-22:36 |
| 2026-12-22 | NT-PICS: six approved pictures compared with test copies | agent picture compare | 10-15 min (rough guess) | 15 min | 22:36-22:51 |
| 2026-12-22 | NT-LIVE: start flash, idle connection, tray memory (n=3) | agent live checks | 15-20 min (rough guess) | 17 min | 22:36-22:53 |
| 2026-12-22 | NT-HELP: control API help refreshed from the built program | agent docs | ~2 min (rough guess) | 1 min | 22:36 |
| 2026-12-22 | NT-CL-FIX: picture and live fixes, rebuild, re-check | agent fix | 25-45 min (rough guess) | 28 min | 22:53-23:21 |
| 2026-12-22 | NT-RECORDS: handover section, audit commit, timing rows, to-do items | agent docs | 10-20 min (rough guess) | 6 min | 23:26-23:27 |
| 2026-12-22 | NT-INSTALL: backup, exit save, silent install, start, tray memory | agent install | rough guess 10-15 min | 3 min | 23:29-23:32 |
| 2026-12-22 | NT-POST: functional test of the installed build on test copies | agent functional test | 30-60 min (rough guess) | 29 min | 23:31-00:00 |
| 2026-12-23 | NT-LINT: ruff and pyright findings in the Future batch tools and tests | agent lint | rough guess 10-20 min | 3 min | 00:00-00:03 |
| 2026-12-23 | NT-RECORDS2: install, functional test and lint records, to-do items, timing rows | agent docs | 10-15 min (rough guess) | 7 min | 00:03-00:10 |
| 2026-12-23 | NF-EXPLAIN: fix to-do 244 (condition lists in explain), written without cargo | agent fix | rough guess 15 min | 14 min | 00:14-00:28 |
| 2026-12-23 | NF-MENU: fix to-do 246 (QML Debug Server refusal in test copy) | agent fix | rough guess 10 min | 2 min | 00:14-00:16 |
| 2026-12-23 | NF-FLOOD: fix to-do 247 (log flood target) | agent fix | rough guess 10 min | 1 min | 00:14-00:15 |
| 2026-12-23 | NF-STALL: fix to-do 248 (input heartbeat clock) | agent fix | rough guess 15 min | 11 min | 00:14-00:25 |
| 2026-12-23 | NF-REVIEW: review of the four fix branches | agent review | rough guess 10 min | 7 min | 00:28-00:35 |
| 2026-12-23 | NF-FIX2: review must-fixes (to-do heads, S144 undo) | agent fix | rough guess 5 min | 1-3 min each | 00:35-00:38 |
| 2026-12-23 | NF-MERGE: merge four branches, fmt, clippy, 3 compile fixes | agent merge | rough guess 10 min | 6 min | 00:36-00:42 |
| 2026-12-23 | NF-CHECK: build, full suites, window audit, four defect re-checks | agent check | rough guess 15-20 min | 14 min | 00:42-00:56 |
| 2026-12-23 | NF-RECORDS: night fixes handover subsection, timing rows | agent docs | rough guess 5 min | 3 min | 00:57-01:00 |
| 2026-12-23 | NF-FCHECK: 4 test fixes, build, full suites, window audit, end-to-end, hand checks | agent check | rough guess 20 min | 23 min | 01:41-02:04 |
| 2026-12-23 | NF-INSTALL: backups, package, installer build, silent install (refused, nothing changed) | agent install | rough guess 5 min | 2 min | 02:04-02:06 |
| 2026-12-23 | NF-FRECORDS: close to-do 239 (test copy screenshot at 2274 wide, picture swap), decisions, handover subsection, to-do lines | agent docs | rough guess 10-20 min | 5 min | 02:05-02:10 |
| 2026-12-23 | Lead's install of the fixed build (exit save, wait, silent install, start) | lead install | rough guess 5 min | 2 min | 02:08-02:10 |
| 2026-12-23 | NT-POST2: installed-build fixes check (85 of 85, 6 defects fixed) | agent test run | rough guess 15-30 min | 8 min | 02:11-02:19 |
| 2026-12-23 | NF-RECORDS3: handover subsection, post-install audit, to-do 243-248 removed, timing rows | agent docs | rough guess 5-10 min | 6 min | 02:20-02:26 |
| 2026-12-23 | Growing-buttons check: FIND-QML, FIND-RUST (Sonnet, read only) | read-only scout | 1-6 min | 1-2 min | 06:36-06:38; FIND-QML 28 candidates, FIND-RUST 1 |
| 2026-12-23 | Growing-buttons check: VERIFY-QML, VERIFY-RUST (Sonnet, read only) | independent code review | 3-7 min | 2-4 min | 06:37-06:41; whole workflow 2.2 min wall clock |
| 2026-12-23 | Show growing controls on test copies: SHOW-LIB, SHOW-SENS (Sonnet, one off-screen copy each) | agent test run | rough guess 10-20 min | 2-3 min | 06:44-06:46; workflow 2.5 min wall clock; lead's highlighting about 5 min |
| 2026-12-23 | T2 privacy check: PRIV-CODE (read), PRIV-RUN (test copy without logs) | read-only scout / agent test run | rough guess 10-15 min | 1-2 min | 06:53-06:55 |
| 2026-12-23 | T2 privacy check: PRIV-RUN2 (test copy with the user's logs, Python port of the check) | agent test run | rough guess 5-10 min | 6 min | 06:55-07:01; support.bundle alone took 82 s |
| 2026-12-23 | Prep briefs T1, T3-T6 (5 Sonnet agents, T1 on a test copy) plus VERIFY-PREP | read-only scout / agent test run / code review | 1-6 min each; T1 rough guess 10-15 min | about 7 min wall clock | 06:55-07:02 for the agents, verifier to about 07:02; T1's measuring took about 6 min |
| 2026-12-23 | Log files inventory: FIND-LOGUI, FIND-LOGHELP (Sonnet, read only) | read-only scout | 1-6 min | about 1 min | 07:29-07:30; 119 places |
| 2026-12-23 | Log settings impact: IMPACT-UI, -CODE, -API, -DOCS (Sonnet, read only) plus CRITIC | read-only scout / code review | 1-6 min each, critic 3-7 min | about 3 min wall clock | 07:32-07:35 by the workflow's own clock; agents reported up to 07:40 |
| 2026-12-23 | Log settings pictures: CAPTURE (test copy) and DRAW-OPTIONS, -LIVELOG, -TRACE, -LOGFILES, -TESTER (Sonnet) | agent test run / drawing | rough guess 20-30 min | about 8 min | 07:40-07:48; 13 pictures; the Input Tester couldn't be captured; the lead's checking about 5 min |
| 2026-12-23 | Log settings pictures 2: REDRAW-OPTIONS, -LIVELOG, -TRACE, TESTER-SHOT (Sonnet), and the lead's own Input Tester capture (two tries) | drawing / desktop capture | rough guess 10-15 min | agents 2 min; the lead's capture and drawing about 15 min | 07:52-08:10 |
| 2026-12-23 | Explainer demo on a test copy (EXPLAIN-DEMO, Sonnet) | agent test run | rough guess 10 min | 2 min | 08:15-08:16; the lead's highlighting 3 min |
| 2026-12-23 | Read the 08:50 hand-over and the rules after the cleared chat; found the tour build stopped (SPEC silent from 08:51:25, the clear at 08:52:17; nothing committed, no tour worktrees) | lead | no timing data yet; rough guess 3-5 min | 4 min | 08:52-08:56 |
| 2026-12-23 | T27: back up the data folder, close the program, remove the 4 test paths (and the 2 matching last-mode records) from configuration.json, start the program from its shortcut, check the log | lead | rough guess 3-5 min | 3 min | 08:57-09:00 |
| 2026-12-23 | BINDING-FLOW side session: read the hand-over (sections 4, 7), the notes, the concept picture and the design method; checked in the wiring code how a shared action keeps its memory and what a loop does (notes appended) | lead (design) | no timing data yet; rough guess 5 min | about 3 min | start not noted (about 08:59)-09:01 |
| 2026-12-23 | Restarted the tour build on the wrong belief that the clear had stopped it (duplicate run 08:58), stopped the duplicate at 09:01, checked its ten agents wrote nothing; armed a journal watcher; hand-over and memory updated; BINDING-FLOW handed to its own session | lead | no timing data yet | 4 min (the duplicate itself about 3 min) | 08:58-09:02 |
| 2026-12-23 | BINDING-FLOW: answer the user's "what do I lose without a new wire graph" (read Action::process, Condition All/Any, Merge Axis, Map to Logical Device and its hop limit, the registered action kinds, upstream develop and R13 with git) | lead (design) | no timing data yet; rough guess 5 min | about 3 min | about 09:03-09:06 |
| 2026-12-23 | BINDING-FLOW: A.1 one way or parallel (counted the files that read action lists: 54 program, 49 test, 97 test data) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 09:08-09:09 |
| 2026-12-23 | BINDING-FLOW: record A.1 (one way), confirm profiles stay, prepare A.2 (two wires into one box; upstream functor build read with git) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 09:13-09:12 |
| 2026-12-23 | Tour merge 1: GROW-SCROLL + NAMES-DOCTOR (no conflicts), compile check (fmt fixed 3 files; 4 clippy lines clean), 8 core + 57 app tests, 24 Python guards | merge + compile check, lead | merge ~4 min + check ~4 min | 5 min (check 4.5 min) | 09:03-09:08 |
| 2026-12-23 | Tour merge 2: PRIV (01 page word-merged), DIAG-CORE (one code conflict in diagnostics.rs; my first fix missed the CRLF line ends and the merge was committed with the markers, fixed in 1cbe14a8d), ROWLOOKUP; compile check clean, 74 os_win tests, 38 Python guards | merge + compile check, lead | ~8 min | 5 min (check 3.5 min) | 09:09-09:13 |
| 2026-12-23 | BINDING-FLOW: record A.2, check how a list passes one value in order (ours and upstream develop), prepare A.3 | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 09:17-09:14 |
| 2026-12-23 | BINDING-FLOW: record A.3, check loops (upstream Logical Device limit, Health), prepare A.4 | lead (design) | no timing data yet; rough guess 3 min | about 2 min | about 09:22-09:18 |
| 2026-12-23 | BINDING-FLOW: answer "why not b" for loops (read Macro, Map to vJoy Relative, Chain, Axis Delta) | lead (design) | no timing data yet; rough guess 3 min | about 2 min | about 09:25-09:20 |
| 2026-12-23 | BINDING-FLOW: record A.4 (loops through a Wait box), read Macro's stop rules (ours and upstream), prepare A.5 | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 09:27-09:23 |
| 2026-12-23 | BINDING-FLOW: record A.5 (Wait box stop rules), read Macro's press-while-running (ours and upstream), prepare A.6 | lead (design) | no timing data yet; rough guess 3 min | about 2 min | about 09:32-09:26 |
| 2026-12-23 | BINDING-FLOW: record A.6, close decision A, check mode / claim / pause (runtime, path record, glossary, Condition kinds, upstream), prepare B | lead (design) | no timing data yet; rough guess 5 min | about 6 min | about 09:36-09:29 |
| 2026-12-23 | BINDING-FLOW: answer "a vs c" for decision B (read mode inheritance override, the page's mode, Device Pack mode tree) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 09:44-09:35 |
| 2026-12-23 | BINDING-FLOW: draw decision B's three options (script in the concept picture's style, 3 pictures, checked) | drawing | rough guess 5-10 min (timings.md drawing rows: 2-15 min) | about 9 min | 09:37-09:38 |
| 2026-12-23 | BINDING-FLOW: record B, check the partial action-kind lists, each kind's lists, upstream's self-declaring actions; prepare C | lead (design) | no timing data yet; rough guess 5 min | about 5 min | about 09:50-09:43 |
| 2026-12-23 | Tour merge 3: LOGS-CORE + LOGS-UI (01 and 02 pages word-merged), compile check with 4 clippy errors and 3 warnings fixed by the lead (new app/src/log_settings.rs for the build without Qt, two type names, a mut, an import), five glued map bullets split, LOGS tests: core 35, os_win 10, helper 32, input tester 31, app 84 + Qt 39, ui 41, Python 30 (one safe-save guard entry added) | merge + compile fixes + tests, lead | ~8 min (merge + check) | 21 min (fixes 9 min, tests 10 min) | 09:25-09:46 |
| 2026-12-23 | BINDING-FLOW: record C, check the main window's rooms, tabs, toolbar and minimum width; prepare D | lead (design) | no timing data yet; rough guess 3 min | about 4 min | about 09:59-09:46 |
| 2026-12-23 | BINDING-FLOW: answer "why not its own window" (read the 26 tool windows' ToolWindowMemory, the Device Mapping Editor window, the draft-outdated guard) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 10:06-09:50 |
| 2026-12-23 | BINDING-FLOW: record D (own window), check History's save comparison and 08 S15; prepare E | lead (design) | no timing data yet; rough guess 3 min | about 5 min | about 10:08-09:51 |
| 2026-12-23 | BINDING-FLOW: answer the user's piece-sharing idea for E (read the glossary on Device Library configurations, Export/Import Device, Copy Setup) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 10:16-09:55 |
| 2026-12-23 | BINDING-FLOW: discussion on a separate layout file (checked action ids are per-profile UUIDs and Device Pack import renews taken ids) | lead (design) | no timing data yet; rough guess 3 min | about 4 min | about 10:19-09:58 |
| 2026-12-23 | DIAG-FIX (Opus): joined DIAG-UI to DIAG-CORE on tour/diag-fix (6 mismatches, 1 owner each), clippy 3 lines, os_win 76 + ui 43 + app 11 tests, 38 guards; cold build folder split-rust2 | agent fix with cargo (cross-group join) | 6-16 min | 30 min | 09:20-09:50; the first ui compile in a cold folder about 3 min |
| 2026-12-23 | REVIEW-DIAG (Opus, read only): 2 blockers, 10 should-fix, 6 nits on tour/diag-fix | independent code review | 4-7 min | 7 min | 09:51-09:58 |
| 2026-12-23 | TRACE-FIX (Opus): joined TRACE-CORE and TRACE-UI on top of the LOGS pair (snapshot line, one count, unplugged list, trace size owner, wiring, Clear Log), clippy 3 lines, core 209 + ui 55 + app (Qt) 45 tests, 227 guards | agent fix with cargo (cross-group join) | 6-16 min | 35 min | 09:26-10:01; compile and test passes about 20 min of it |
| 2026-12-23 | BINDING-FLOW: record copy-in pieces direction, restate E | lead (design) | no timing data yet; rough guess 2 min | about 2 min | about 10:22-10:08 |
| 2026-12-23 | BINDING-FLOW: record E, open E.2 pieces, check existing copy/paste (ours, upstream) and the Device Library's Send them to; prepare E.2.1 | lead (design) | no timing data yet; rough guess 3 min | about 4 min | about 10:24-10:11 |
| 2026-12-23 | BINDING-FLOW: draw pieces question 1's three options (script, 3 pictures, two rounds of fixes), memory updated for picture mock-ups | drawing | rough guess 10 min (timings.md drawing rows: 2-15 min; 9 min for decision B's three) | about 12 min | about 10:30-10:15 |
| 2026-12-23 | BINDING-FLOW: record E.2.1, check 10 S69 / the import plan / LibraryBefore; move drawing helpers to flowdraw.py (pictures unchanged, sha1); draw pieces question 2 (3 pictures, one fix round) | lead (design) + drawing | rough guess 10 min (timings.md drawing rows: 2-15 min) | about 12 min | about 10:44-10:19 |
| 2026-12-23 | BINDING-FLOW: answer the user's four questions on E.2.2 a (read LibraryBefore's picker and wording, Copy/Import Undo), redraw option a's picture (two fix rounds) | lead (design) + drawing | rough guess 8 min | about 10 min | about 10:55-10:24 |
| 2026-12-23 | BINDING-FLOW: answer the dry-run-with-missing-device question (read Map to vJoy build, Condition failures), draw the dry-run preview (2 fix rounds) | lead (design) + drawing | rough guess 8 min | about 9 min | about 11:05-10:28 |
| 2026-12-23 | BINDING-FLOW: record E.2.2, check the Device Library folder option and configuration fields; draw pieces question 3 (3 pictures, one fix round) | lead (design) + drawing | rough guess 10 min (timings.md drawing rows: 2-15 min) | about 9 min | about 11:12-10:31 |
| 2026-12-23 | DIAG-FIX2 (Opus): REVIEW-DIAG blocker 1 and should-fix 3-10, 11b, 13, 15, 17 on tour/diag-fix; clippy 3 lines, os_win 80 + ui 50 tests, 43 guards, 3 mutation proofs | agent fix with cargo (review findings, larger batch) | rough guess 20-35 min | 27 min | 10:00-10:27 |
| 2026-12-23 | DIAG-RUNNING (Opus): Health as a profile detail, the four Not read sections and scripts, last-run wiring, one diagnostics folder owner on tour/diag-running; clippy, app (Qt) 76 + os_win 3 tests, 43 guards, old-code proof of the health test; first build in j3b | agent fix with cargo | rough guess 15-30 min | 25 min | 10:00-10:25 |
| 2026-12-23 | BINDING-FLOW: answer the user's library idea (check glossary library names, upstream Library and plugins); draw the proposed library window (one fix) | lead (design) + drawing | rough guess 8 min | about 8 min | about 11:24-10:37 |
| 2026-12-23 | BINDING-FLOW: answer drag and drop (read ActionNode/ControlTree/Device Library drops, 13 S125-S127); draw two pictures (one fix round) | lead (design) + drawing | rough guess 10 min | about 11 min | about 11:30-10:40 |
| 2026-12-23 | BINDING-FLOW: the library docked in the Flow window with Pop out (checked the OSC Monitor's pop-out); two pictures, two fix rounds | lead (design) + drawing | rough guess 10 min | about 12 min | about 11:40-10:42 |
| 2026-12-23 | BINDING-FLOW: record E.2.3 (standalone Action Library + docked items), final library pictures; check Device Bindings drafts/Undo and the Device Mapping Editor's Undo; draw F question 1 (3 pictures) | lead (design) + drawing | rough guess 12 min | about 14 min | about 11:52-10:46 |
| 2026-12-23 | BINDING-FLOW: capture the Device Mapping Editor through gremlin-ctl (MCP tools broken), draw the Flow window on that screenshot (two fix rounds) | drawing / desktop capture | rough guess 15 min (timings.md: drawing / desktop capture row) | about 18 min | about 12:05-10:51 |
| 2026-12-23 | REVIEW-TRACE (Opus, read only): 1 blocker, 9 should-fix, 5 nits on tour/trace-fix | independent code review | 4-7 min | 11 min | 10:03-10:14 |
| 2026-12-23 | REVIEW-DIAG2 (Opus, read only): 0 blockers, 5 should-fix, 8 nits over tour/diag-fix + tour/diag-running, merge-tree check | independent code review | 4-7 min | 7 min | 10:28-10:35 |
| 2026-12-23 | TRACE-FIX2 (Opus): REVIEW-TRACE findings 1-14 (TraceSlot re-entry fix, dead code, one settings rule, snapshot golden back, map, Log Files test, LastSeen cache, Library fallback, PlainRow, askClear); clippy 3 lines, ui 58 + core 210 + app (Qt) 47 tests, 227 guards | agent fix with cargo (review findings) | rough guess 20-35 min | 28 min | 10:14-10:42 |
| 2026-12-23 | REVIEW-TRACE2 (Opus, read only): 0 blockers, 0 should-fix, 5 nits | independent code review | 4-7 min | 8 min | 10:43-10:51 |
| 2026-12-23 | Tour merge 4: tour/trace-fix into mem/tools (clean, f3d47a5c2) | merge, lead | ~4 min | 1 min | 10:52 |
| 2026-12-23 | BINDING-FLOW: MCP check (not a program bug; correction to the lead), record F.1, check the page Undo lists and upstream; prepare F.2 | lead (design) | no timing data yet; rough guess 5 min | about 8 min | about 12:28-10:55 |
| 2026-12-23 | gremlin MCP tools fixed for sessions in plugins-study: its tools/gremlin_mcp was the 2026-12-20 copy importing the deleted gremlin package; mem/tools copy brought over (5710000d2), self-test and gremlin_state pass | lead fix | no timing data yet | 4 min | 10:53-10:57 |
| 2026-12-23 | BINDING-FLOW: record F.2; read 04 S49 and the edit lock owner; draw F question 3's three running-state pictures on the editor base (two fix rounds) | lead (design) + drawing | rough guess 12 min | about 15 min | about 12:40-10:58 |
| 2026-12-23 | BINDING-FLOW: the user's "chart replaces the action editor" idea (map the tree editor's files and pages, upstream's tree, try a Device Bindings screenshot) | lead (design) | no timing data yet; rough guess 4 min | about 5 min | about 12:58-11:00 |
| 2026-12-23 | BINDING-FLOW: record F.3 (b) and close F; try to show and capture Device Bindings (API can't restore from the tray); look for existing page screenshots | lead (design) | no timing data yet; rough guess 5 min | about 7 min | about 13:03-11:03 |
| 2026-12-23 | Compile check 4 after the trace merge: fmt clean, 4 clippy lines clean, core 210 + ui 99 + app (Qt) 73 tests, 244 Python guards | compile check + targeted tests, lead | ~6-10 min | 11 min | 10:52-11:03 (beside 3 agent builds) |
| 2026-12-23 | BINDING-FLOW: find why the window couldn't be shown (code read), capture Device Bindings after the user raised it, draw the chart in the page (one fix round) | drawing / desktop capture | rough guess 15 min (timings.md: drawing / desktop capture row) | about 16 min | about 13:15-11:06 |
| 2026-12-23 | BINDING-FLOW: the user's small-pictures-on-rows idea (read binding_summary's role), drawn on the real Device Bindings page (one fix) | drawing | rough guess 10 min (timings.md drawing rows) | about 10 min | about 13:25-11:08 |
| 2026-12-23 | BINDING-FLOW: record the pages decision; read the path record, observers and axis rate; draw G's live-layer picture (one fix round) | lead (design) + drawing | rough guess 10 min | about 12 min | about 13:30-11:10 |
| 2026-12-23 | BINDING-FLOW: restyle the Flow pictures to the Device Mapping Editor's look (rulers, grey canvas, chip boxes, light wires), redraw two pictures | drawing | rough guess 10 min | about 9 min | about 13:45-11:13 |
| 2026-12-23 | BINDING-FLOW: naming question (glossary map / flow / wire checked) | lead (design) | no timing data yet; rough guess 3 min | about 3 min | about 13:50-11:14 |
| 2026-12-23 | BINDING-FLOW: record G; read the engine's build, output fakes and input table; draw H's dry-run picture (generator script, one fix) | lead (design) + drawing | rough guess 12 min | about 13 min | about 13:55-11:18 |
| 2026-12-23 | DIAG-FIX3 (Opus): REVIEW-DIAG2 findings 1-3, 5, 8, 10, 11 (trace-first check on the save worker, Running now off the window thread, Selection::of, Description pause, renamed copies); os_win 65 + ui 59 + app 58 tests, 8 mutation proofs | agent fix with cargo (review findings) | rough guess 20-30 min | 31 min | 10:39-11:10 |
| 2026-12-23 | DIAG-RUNNING2 (Opus): every Running now read safe off the window thread (HidHide 250 ms), the window state hop, real wiring test, owner pages | agent fix with cargo | rough guess 15-30 min | 24 min | 10:39-11:03 |
| 2026-12-23 | REVIEW-DIAG3 (Opus, read only): 0 blockers, 4 should-fix, 5 nits, merge-tree check | independent code review | 4-7 min | 6 min | 11:10-11:16 |
| 2026-12-23 | Lead: joined round 3 (word-merged map, README counts, S254 tag) | merge, lead | ~4 min | 2 min | 11:18-11:20 |
| 2026-12-23 | BINDING-FLOW: record H; read the Mapping Editor's arrange / select / find code; draw I's overview picture (generator, one fix round) | lead (design) + drawing | rough guess 12 min | about 12 min | about 14:08-11:22 |
| 2026-12-23 | BINDING-FLOW: record I; read the shared row menu and toolbar width rule; draw J's entry points on the real page (one fix) | lead (design) + drawing | rough guess 10 min | about 10 min | about 14:17-11:24 |
| 2026-12-23 | BINDING-FLOW: record J; read the spec page list, Help topics and glossary for clashes (dry run, link, preset, Wait); prepare K | lead (design) | no timing data yet; rough guess 5 min | about 7 min | about 14:25-11:27 |
| 2026-12-23 | BINDING-FLOW: record K; the logic helper question; draw the logic checker (generator, one fix round) | lead (design) + drawing | rough guess 10 min | about 11 min | about 14:36-11:30 |
| 2026-12-23 | BINDING-FLOW: record the logic helper; L question 1 (files in today's shape: version check and shipped files read) | lead (design) | no timing data yet; rough guess 4 min | about 6 min | about 14:42-11:32 |
| 2026-12-23 | TRACE-NITS (Opus): REVIEW-TRACE2 nits 1-5 (real-model Qt child-process test, queued nested steps, LastSeen reads only for joining devices, PlainRow keys, map counts); core 188 + ui 60 + app (Qt) 46 tests, 4 mutation proofs | agent fix with cargo + Qt child-process test | rough guess 15-25 min | 32 min | 10:53-11:25 |
| 2026-12-23 | REVIEW-NITS (Sonnet, read only): 1 should-fix (the nested-step bound counted waiting steps only), 4 nits | independent code review | 3-7 min | about 5 min | 11:25-11:30 |
| 2026-12-23 | Lead: the nested-step bound fix (counts the steps asked for per step), proof run (passes fixed, fails on the old counting), UI clippy; merge 5 tour/trace-nits (clean) | lead fix + merge | no timing data yet | 7 min | 11:26-11:33 |
| 2026-12-23 | BINDING-FLOW: the user's zip-and-clean-up converter, drawn as two window pictures (one fix round); L staging question kept open | lead (design) + drawing | rough guess 10 min | about 12 min | about 14:55-11:37 |
| 2026-12-23 | BINDING-FLOW: record the last approvals; write the final design document (outline sections 1-11, diagrams, decisions table, approved pictures); point to-do 249 at it | lead (design) | no timing data yet; rough guess 15 min | about 14 min | about 15:00-11:40 |
| 2026-12-23 | Compile check 5 after the trace-nits merge: fmt clean, 4 clippy lines clean, core 305 + ui 101 + app (Qt) 73 tests, 243 Python guards (the docs index guard fixed after: the finished BINDING-FLOW document) | compile check + targeted tests, lead | ~6-10 min | 9 min | 11:33-11:42 |
| 2026-12-23 | DIAG-FIX4 (Opus): REVIEW-DIAG3 2, 6, 7, 9, the collect rule, every save checks its zip, save progress, a stuck-busy fix; os_win 66 + ui 64 tests, 7 mutation proofs | agent fix with cargo (review findings) | rough guess 20-30 min | 30 min | 11:19-11:49 |
| 2026-12-23 | DIAG-RUNNING3 (Opus): engine facts kept on a failed hop, one window address owner, S254 profile scope (2 a), bundle reads Running now after its hop; app (Qt) 67 + os_win 66 tests | agent fix with cargo | rough guess 15-25 min | about 21 min | 11:19-11:40 |
| 2026-12-23 | REVIEW-DIAG4 (Opus, read only): 0 blockers, 3 should-fix, 5 nits, merge-tree | independent code review | 4-7 min | 5 min | 11:50-11:55 |
| 2026-12-23 | Lead: joined round 4 (map tags, gap line), merge 6 tour/diag-fix into mem/tools (word-merged spec lines checked), the countdown skips unplugged sticks with its test | merge + small fix, lead | ~8 min | 3 min | 11:56-11:58 |
| 2026-12-23 | BINDING-FLOW: the final screen set for review, 13 pictures (main window 2, editor 8, Action Library window 1, converter 2), one shared example, checked against decisions A-L (gates, vJoy numbers, starter flows, insert wording fixed) | drawing (script) + checks | rough guess 45-60 min | about 23 min | 11:42-12:05 |
| 2026-12-23 | Compile check 6 after the Save Diagnostics merge: fmt, 4 clippy lines, core 305 + os_win 94 + ui 165 + app (Qt) 120 tests, filter mutation proof, 244 Python guards | compile check + targeted tests, lead | ~10-14 min | 9 min | 11:58-12:07 |
| 2026-12-23 | Wave 2 wording groups (Sonnet, no cargo): W-DOCS 1 min (41 glossary rows, S160), W-UI 2 min (52 files), W-QML about 3 min (44 files), W-CORE 2 min (90 files), W-APP 3 min (85 files), W-HELP 4 min (11 Help files + tour Help) | comment rewording sweep / wording sweep | rough guess 10-25 min each | 1-4 min each | 12:07-12:11 |
| 2026-12-23 | Merge 7: the six wording branches into mem/tools (clean, d43edaead) | merge, lead | ~4 min | 1 min | 12:14 |
| 2026-12-23 | End prep (Sonnet x5): PICS-PREP 4 min (18 pairs, 15 recipes), WINDOWS-PREP 1 min, RELNOTES 3 min (What's New), TEST-SWEEP 3 min (6 behaviour pins), BUILD-COVER 2 min (all new files covered) | agent prep / read-only sweep | rough guess 5-25 min each | 1-4 min each | 12:11-12:15 |
| 2026-12-23 | Compile check 7 after the wave 2 wording merges: fmt changed 12 files, 4 clippy lines clean, full crate suites: workspace 5775/13 failed, ui 1503/7, app 1576/5 (17 distinct, all wording pins or TEST-FIX items) | compile check + full crate suites, lead | ~12-20 min | 11 min | 12:15-12:26 |
| 2026-12-23 | Side work (Sonnet x5): TRACE-KIND, MAP-CHECK (109 items), HELP-REVIEW, NOTES-REVIEW, then HELP-FIX and NOTES-FIX | agent docs / read-only reviews | rough guess 5-15 min each | 1-4 min each | 12:17-12:26 |
| 2026-12-23 | Merge 8: tour/help-fix and tour/trace-kind (clean) | merge, lead | ~2 min | 1 min | 12:26 |
| 2026-12-23 | WRITING-FIX (Sonnet): 19 Help + 9 What's New sentences split, one narrow test exception for the user's heading | docs agent | rough guess 6-12 min | 2 min | 12:27-12:29 |
| 2026-12-23 | MAP-FIX (Haiku): MAP-CHECK list on 11 pages (line counts, stale paths) | map pass from a given list | rough guess 8-15 min | 2 min | 12:27-12:29 |
| 2026-12-23 | Merge 9: tour/writing-fix and tour/map-fix (clean) | merge, lead | ~2 min | 1 min | 12:30 |
| 2026-12-23 | Lead: Python unit suite (1528 tests, 11 failed: 2 wait for the build, 2 shell environment, 7 fixed by the lead in 0e3b96c9e) and ruff/pyright baseline (new lint lines to fix before the full run) | test run + small fixes, lead | rough guess 3-6 min | 3 min | 12:31-12:34 |
| 2026-12-23 | TEST-FIX (Sonnet): the 6 behaviour pins (Options Logs page tests, action ids regenerated, ctl_option_answers and options_backend goldens); 31 + 55 + 33 tests pass | agent fix with cargo | rough guess 10-20 min | 20 min | 12:17-12:37 |
| 2026-12-23 | TRACE-KIND (Sonnet): USER trace kind "tick" -> "select" in core and commands.js (5 files) | rewording sweep | rough guess 5-10 min | 3 min | 12:17-12:20 |
| 2026-12-23 | Merge 10: tour/test-fix (clean, 0d4b4a478) | merge, lead | ~2 min | 1 min | 12:37 |
| 2026-12-23 | LINT-FIX (Sonnet): 18 lint lines in 9 test/tool files; record-script findings reported | lint pass | rough guess 8-15 min | 3 min | 12:37-12:40 |
| 2026-12-23 | Lead: merge 11 (lint-fix), record-script lint exemption widened (following 7bc4bce4d), 7 unused imports/variables; lint baseline 0 new | lint, lead | no timing data yet | 2 min | 12:38-12:40 |
| 2026-12-23 | GOLDEN-FIX (Sonnet): 14 wording pins in goldens and test literals (no program code changed); three suites green except TEST-FIX's three | agent fix with cargo | rough guess 12-20 min | 15 min | 12:26-12:41 |
| 2026-12-23 | Merge 12: tour/golden-fix (clean); Z: mapped in the user's terminal, hand-over copied to the shared drive for the Linux helper | merge + setup, lead | no timing data yet | 2 min | 12:40-12:42 |
| 2026-12-23 | GUARD-CHECK (Sonnet): the action guard was blind to QML action-list entries (60 declared ids unseen); scanner fixed with a test, list regenerated | agent fix with cargo | rough guess 8-15 min | 4 min | 12:38-12:42 |
| 2026-12-23 | Merge 13: tour/guard-check (clean) | merge, lead | ~1 min | 1 min | 12:43 |
| 2026-12-23 | Lead: helper box set up (shared folders on Z:, hand-over, first review with a source archive, status window line) | setup, lead | no timing data yet | 3 min | 12:42-12:44 |
| 2026-12-23 | SAVE-WORKER (Opus): your 4 a (Save gathers on its worker, each text read once, checked and written as checked), REVIEW-DIAG4 points 3-8, wording in the Save Diagnostics files; os_win 85 + ui 67 + app 75 tests, 7 mutation proofs | agent fix with cargo (thread move + privacy) | rough guess 30-45 min | 42 min | 12:07-12:49 |
| 2026-12-23 | W-TESTS (Sonnet): the remaining test pins for the wording; REVIEW-WORDING (Sonnet, read only): 3 blockers (old ids in parity tests), 5 should-fix, 7 nits | test sweep / review | rough guess 10-20 + 3-7 min | 2 min + about 1 min | 12:49-12:52 |
| 2026-12-23 | Lead: check 8 stopped (superseded), merge 14 (tour/w-tests with SAVE-WORKER, clean), fmt fix, the 10 old test ids, three control API help texts; check 9 started | merge + fixes, lead | no timing data yet | 6 min | 12:51-12:54 |
| 2026-12-23 | PROSE-A (Sonnet): checkbox prose on map pages 02-15; WORD-GUARD (Sonnet): test_checkbox_words.py guard with self-tests (289 hits before, 118 after, all page 01) | rewording sweep / guard test | rough guess 8-15 min each | 2 min each | 12:56-12:58 |
| 2026-12-23 | Merge 15: tour/prose-a and tour/word-guard (clean); 02 S41a reworded by the lead | merge, lead | ~2 min | 2 min | 12:59-13:00 |
| 2026-12-23 | FINAL-DOCS (Sonnet): page 01 counts and stale paths, section 3 owners, S212/S213/S240 words, README counts by deltas (01 S 251, gaps 29; total S 1884, 135 open) | map pass / docs | rough guess 10-20 min | 4 min | 12:53-12:57 |
| 2026-12-23 | Merge 16: tour/final-docs (clean); status format note for the box | merge, lead | ~2 min | 2 min | 13:00-13:02 |
| 2026-12-23 | Compile check 9 on the fully merged tour build: fmt clean, 4 clippy lines clean, full crate suites all green: workspace 5793/0, ui 1512/0, app 1582/0 | compile check + full crate suites, lead | ~12-20 min | 10 min | 12:53-13:02 |
| 2026-12-23 | PROSE-01 (Sonnet): page 01 checkbox prose (101 of 103 hits; 2 are the user's quoted words); lead: guard allow entry, map line, merge 17 | rewording sweep + lead | rough guess 5-12 min | 2 min + lead 3 min | 13:01-13:05 |
| 2026-12-23 | GAP-COUNT (Sonnet, read only): full recount of open gaps by the README rule, 139 against 135 shown, kept as claude/audits/2026-12-23-gap-recount.md | read-only scout | rough guess 6-12 min | 4 min | 13:01-13:05 |
| 2026-12-23 | Box review test-expectations applied by the lead: Help link, a parity pin, trace storage log words (7a922c2ac); HELP-LINK-GUARD started | lead fix | no timing data yet | 3 min | 13:06-13:07 |
| 2026-12-23 | HELP-LINK-GUARD (Sonnet): test_help_show_links.py, 171 links, 6 kinds, none broken; merge 19 + map line | test with a clear contract | rough guess 8-15 min | 2 min + lead 2 min | 13:07-13:09 |
| 2026-12-23 | Compile check 10 (fmt + 4 clippy lines) after SAVE-FIX, PROSE-01, HELP-LINK-GUARD merges: clean, one fmt change | compile check (clippy only) | ~4-8 min | 4 min | 13:10-13:14 |
| 2026-12-23 | NAMES-FIX (Sonnet, cargo j3b): naming guard sees wrapped squeezes, 2 copies moved, Seen::of cleans then falls back, 3 tests (mutation-proven), doctor shows Last run; merge 20 | agent fix with cargo | rough guess 12-20 min | 10 min | 13:08-13:18 |
| 2026-12-23 | GROW-FIX (Sonnet, QML, no cargo): Library test follows the new bar rule, bars on 8 more views, +1 policies removed, Copy title capped, disabled Remove tool tip, stronger guards; merge 21 | agent fix (QML) | rough guess 12-20 min | 4 min | 13:13-13:17 |
| 2026-12-23 | POSTBUILD-PREP (Sonnet): scratchpad/postbuild.sh, 7 after-build steps with limits, logs, summary, --dry-run | runner script | no timing data yet; rough guess 10-15 min | 2 min | 13:18-13:20 |
| 2026-12-23 | MAP-KEEPER (Sonnet): 5 a and 6 a in the spec (S254, S248, D-TOUR), SAVE-FIX map lines, 4 spec-vs-code doc fixes; merge 22 | docs agent | rough guess 8-15 min | 1 min + lead 1 min | 13:18-13:20 |
| 2026-12-23 | LIVING-DOCS (Sonnet): README, AGENTS.md, plan/audit indexes, todo (new item 250 TOUR-BUILD) against the tour build; merge 23 | docs agent | rough guess 10-18 min | 2 min + lead 1 min | 13:18-13:21 |
| 2026-12-23 | ROWLOOKUP-FIX (Sonnet, QML, no cargo): clicks pass keys in Search/Health/Plugins/Screen Saver/Input Viewer, line keys, ask/choices, matchRow wraps row_lookup, runOwn no longer throws; 38 + 4 tests, 8 mutation runs; merge 24 | agent fix (QML) | rough guess 12-20 min | 8 min | 13:13-13:21 |
| 2026-12-23 | PRIV-FIX (Sonnet, cargo j3): IPv6 and USB instance serials flagged, 9 known folders, 8.3 short names scrubbed, 3 nits; 545 os_win tests; merge 25 | agent fix with cargo | rough guess 15-25 min | 3 min | 13:18-13:21 |
| 2026-12-23 | NOTES-FIX (Sonnet): DRAFT-next.md against the box review (5 should-fix, nits), word guard catches lowercase run wording; merge 26 | docs agent | rough guess 8-14 min | 2 min | 13:21-13:23 |
| 2026-12-23 | COMPLETENESS (Sonnet, read only): T1-T29 25 done, 4 partly, 0 missing; leftovers routed | read-only scout | rough guess 12-20 min | 7 min | 13:18-13:25 |
| 2026-12-23 | SAVE-FIX2 (Sonnet, cargo split-rust2): worker panic guard, support.bundle gathers off the window thread, Qt-free save tests, two tests made to prove their names, dead collect deleted; merge 27 | agent fix with cargo | rough guess 20-30 min | 18 min | 13:08-13:26 |
| 2026-12-23 | WORDS-REST (Haiku): installer and Elite Dangerous plugin words, the word guard reads the installer and plugins; merge 28 | docs agent | rough guess 5-10 min | 1 min | 13:25-13:26 |
| 2026-12-23 | ACTION-GUARD2 (Sonnet): used-but-undeclared ids, malformed spec ids, computed-id prefixes; 9 new checks in action_guard.rs (plain rustc, source-only); merge 29 | test with a clear contract | rough guess 8-15 min | 6 min | 13:20-13:26 |
| 2026-12-23 | HELP-FIX (Sonnet): Help against the box review: words, Tag checkbox, Log settings and Log Files topics, profile-running words; merge 30 | docs agent | rough guess 10-15 min | 1 min | 13:25-13:26 |
| 2026-12-23 | LEFTOVERS (Sonnet, no cargo): T26 Library Before drop-down, T4 hardware_host squeeze, Module Setup and HidHide clicks by key; merge 31 | agent fix without cargo | rough guess 8-15 min | 1 min | 13:25-13:26 |
| 2026-12-23 | TICK-KEYS (Sonnet, no cargo): drivers/reset devices/TouchOSC selected keys, plugin willSelect, objectNames, golden file; merge 32 with one conflict resolved | agent fix without cargo | rough guess 10-18 min | 3 min | 13:24-13:27 |
| 2026-12-23 | TESTS-GAP (Sonnet): tst_long_name_cut.qml (6 cases, 6 mutation runs), a renamed-folder lookup test (unbuilt); merge 33 | test with a clear contract | rough guess 10-18 min | 8 min | 13:19-13:27 |
| 2026-12-23 | MAP-KEEPER2 (Sonnet): map lines from ROWLOOKUP-FIX, PRIV-FIX, NAMES-FIX, the box map-vs-code fixes, test tags; merge 34 | docs agent | rough guess 6-12 min | 3 min | 13:25-13:28 |
| 2026-12-23 | TICK-KEYS2 (Sonnet, no cargo): screen saver set_selected names, selectAll, 7 objectNames, the word guard's Qt/ms exemption narrowed; lead: S219/S231 wording; merge 35 | agent fix without cargo | rough guess 8-15 min | 1 min + lead 2 min | 13:29-13:31 |
| 2026-12-23 | MCP-FIX (Sonnet, no cargo): gremlin_trace_set sends trace.set's declared args (oos in, osc out, controls a list), trace.controls text names unplugged devices; merge 36 | agent fix without cargo | rough guess 6-12 min | 1 min | 13:30-13:31 |
| 2026-12-23 | MAP-KEEPER3 (Sonnet): S160 rule restored, S87/S88 without max_mb and with unplugged devices, map lines from 6 agents, 5 glossary rows; merge 37 | docs agent | rough guess 6-12 min | 4 min | 13:30-13:34 |
| 2026-12-23 | GROW-FIX2 (Sonnet, QML, no cargo): room for the scroll bar in ScrollView and JGListView, SensitivityWindow policy gone, header loop fixed, the growth guard widened (104 known hits held in a ratchet); merge 38 | agent fix (QML) | rough guess 10-20 min | 8 min | 13:28-13:36 |
| 2026-12-23 | ROWLOOKUP-FIX2 (Sonnet, no cargo): Screen Saver clicks by key, runOwn catches refusals only, choices fixed, bare groupKey heading, wake rows say selected; merge 39 (line ends checked) | agent fix without cargo | rough guess 10-18 min | 5 min | 13:32-13:37 |
| 2026-12-23 | ACTION-PINS (Sonnet, no cargo): the pin holds 1080 full ids (was 966; 137 bare ids moved, 251 added), new readers for helpers, rig_commands, control_menu pages; action_guard.rs split to 1208 lines; merge 40 (unbuilt) | test with a clear contract | rough guess 10-20 min | 10 min | 13:29-13:39 |
| 2026-12-23 | DOCTOR-FIX (Sonnet, cargo j3b): second copy keeps no marker and is no false crash, marker failures warn, crash-dump prune skips locked dumps and matches only its own names, prunes when the setting changes, test lock; merge 41 | agent fix with cargo | rough guess 15-25 min | 23 min | 13:21-13:44 |
| 2026-12-23 | PRIV-FIX2 (Sonnet, cargo j3b): serial rule only real device buses, words ending in version count, IPv6 needs a digit group, drive-root test pinned, 3 more known folders; 42 tests, mutation run; merge 42 | agent fix with cargo | rough guess 6-12 min | 3 min | 13:45-13:48 |
| 2026-12-23 | LOGS-FIX (Opus, cargo split-rust1): rotation moves the live log aside first, Log Files jobs on a worker, reopen after a failed open, own copy numbers only, last good settings, only logs listed, Clear re-checks; 14 tests, mutation runs; merge 43 with one test conflict resolved | agent fix with cargo | rough guess 25-40 min | 31 min | 13:18-13:49 |
| 2026-12-23 | MAP-KEEPER4 (Sonnet): map lines of DOCTOR-FIX, LOGS-FIX, PRIV-FIX2, ROWLOOKUP-FIX2, GROW-FIX2, ACTION-PINS; gaps DOCTOR-MARKER-PER-FOLDER, TESTER-LOG-FOLDER; merge 44 | docs agent | rough guess 6-12 min | 3 min | 13:57-14:00 |
| 2026-12-23 | TRACE-FIX3 (Sonnet, cargo j3): trace.log writer thread with one-step rollover, bad saved rows skipped, fold by block, cached file facts, last-seen off the window thread, ring slides; NOT merged: one app test it breaks goes to TRACE-FIX4 (Opus) | agent fix with cargo | rough guess 20-30 min | 38 min | 13:24-14:02 |
| 2026-12-23 | Pre-check 11a on snapshot bd29ada65 (j3b): fmt reflows 7 files, 1 clippy error (action_guard), workspace 5841/1, ui 1501/1 (one golden key), app 1602/0 | compile check + full crate suites | ~10-15 min | 14 min | 13:48-14:03 |
| 2026-12-23 | SAVE-FIX3 (Sonnet, cargo split-rust2): 5 a in state.txt and trace logs, unplugged-stick countdown, quick list first, failed listings shown, older copies for logs only, Running now only when chosen, dead save code deleted, tests split; merge 45 | agent fix with cargo | rough guess 20-35 min | 36 min | 13:27-14:03 |
| 2026-12-23 | Box job 22 sent: fix plans for the after-checkpoint items (user: a) | box study | no timing data yet; rough guess 15-25 min | - | 14:10- |
| 2026-12-23 | Box jobs 23 (growth triage) and 24 (BINDING-FLOW code map) sent (user: a, b and c) | box study | no timing data yet; rough guess 20-45 min | - | 14:12- |
| 2026-12-23 | Compile check 11 on mem/tools after SAVE-FIX3 (j3b): fmt reflowed 7 files, 4 clippy lines clean, workspace 5867/0, ui 1529/0, app 1605/0 | compile check + full crate suites | ~12-16 min | 11 min | 14:04-14:15 |
| 2026-12-23 | PRIV-FIX3 (Sonnet, cargo j3b): compressed letters-only IPv6 flagged again, version words narrowed; 44 os_win privacy/scrub tests; merge 46 | agent fix with cargo | rough guess 4-10 min | 2 min | 14:17-14:19 |
| 2026-12-23 | TRACE-FIX4 (Opus, cargo j3, on tour/trace-fix3): the RAW-line fault was an old order-dependent trace rate-limit bug (no line yet = time 0), fixed with a test; file_path/file_size never wait, file_sync is the one bounded wait; global tracer tests share a lock. Held for after the checkpoint (13 a) | agent fix with cargo | rough guess 12-25 min | 24 min | 14:03-14:27 |
| 2026-12-23 | SAVE-WAIT (Sonnet, cargo split-rust2): Save waits for the complete listing, tool tip Still finding files..., listing test pins it (mutation run); merge after the warm-up build | agent fix with cargo | rough guess 8-15 min | 16 min | 14:16-14:32 |
| 2026-12-23 | Checkpoint: release build (warm-up 3m52s + rebuild 2m12s), every window off-screen (36 ok, 0 failed, 21 s), re-check 11b, control API reference regenerated, safe-save list, unit 1593/0, lint clean | build + window run + quick tests, lead | rough guess 35 min | 13 min | 14:29-14:42 |
| 2026-12-23 | LINT-FIX (Haiku): 90 lint lines in today's new tests (annotations, line lengths) | mechanical fix | rough guess 5-10 min | 2 min | 14:39-14:41 |
| 2026-12-23 | Lead: hand-over section 11 (from HANDOVER-DRAFT), to-do 250, follow-ups, checkpoint tag | records | rough guess 10 min | 5 min | 14:40-14:42 |
| 2026-12-23 | BINDING-FLOW spec drafts: 10 Sonnet drafting agents (page 16 frame + 6 parts, changes 04/05, 06/08, 01/13 + glossary) then an Opus check (user: 19 a) | spec drafting | no timing data yet; rough guess 20-30 min | - | 14:56- |
| 2026-12-23 | BINDING-FLOW spec drafts: 10 Sonnet drafts (about 440 KB) + Opus check (15 blockers between drafts, 84 merged questions, 64 proposals) | spec drafting | rough guess 20-30 min | 20 min | 14:56-15:16 |
| 2026-12-23 | TRACE-FIX5 (Opus, cargo j3): writer stop at quit (1 s), Clear Log never waits on the window thread, file sizes before tracing starts, mem/tools merged in; 4 tests mutation-proven; then the trace fix merged into mem/tools (13 a) | agent fix with cargo | rough guess 20-35 min | 29 min | 14:48-15:17 |
| 2026-12-23 | MAP-KEEPER5 (Sonnet): map lines for the trace fix, SAVE-FIX3, SAVE-WAIT, PRIV-FIX3; merge | docs agent | rough guess 5-10 min | 2 min | 15:18-15:20 |
| 2026-12-23 | Compile check 12 after merging the trace fix (j3b): fmt clean, 4 clippy lines clean, workspace 5877/1 (sound race), ui 1533/0, app 1605/0 | compile check + full crate suites | ~12-16 min | 10 min | 15:17-15:28 |
| 2026-12-23 | SOUND-FIX (Opus, cargo j3b): the sound stop cancelled after releasing the list lock (a closed sound cancelled again); now cancels under the lock; deterministic test failed 5/5 on the old code, sound tests 20 runs clean; merge + map lines | agent fix with cargo | rough guess 10-20 min | 7 min | 15:47-15:54 |
| 2026-12-23 | Proposal review: 4 Sonnet agents (16 proposals each, from the drafts, design and spec) + lead check and table | read-only review | rough guess 6-12 min | 3 min + lead 6 min | 15:47-15:56 |
| 2026-12-23 | BINDING-FLOW final spec: 16 Sonnet writers (page 16 in 7 parts + pages 01/04/05/06/08/09/10/13 + glossary) -> assembler -> Opus accuracy review (user: 20 a) | spec writing | no timing data yet; rough guess 40-60 min | - | 16:10- |
| 2026-12-23 | BINDING-FLOW final spec written: 16 writers + assembler (page 16, 314 statements) + Opus accuracy review (14 blockers, 23 should-fix, 13 nits) | spec writing | rough guess 40-60 min | 33 min | 16:10-16:43 |
| 2026-12-23 | BINDING-FLOW spec fix round 1: 9 Sonnet fixers + README (Haiku) + Opus re-check (40 of 50 fixed, 10 partly; 8 new, 8 missed) | spec fix round | no timing data yet; rough guess 15-25 min | 16 min | 16:46-17:02 |
| 2026-12-23 | BINDING-FLOW spec fix round 2 (10 Sonnet + README) + Opus confirm (23 of 26 fixed) + lead's last 8 one-liners; spec merged into mem/tools | spec fix round + merge | no timing data yet; rough guess 10-20 min | 17 min | 17:04-17:17 |
| 2026-12-23 | BINDING-FLOW Stage 1 contract: 6 Sonnet scouts (6 min) + Opus architect (1,421 lines, 27 min) + Opus contract review (10 blockers, 11 should-fix groups, 21 min) | planning (contract) | no timing data yet; rough guess 30-45 min | 54 min | 17:19-18:13 |
| 2026-12-23 | Stage 1 contract scouts: 6 Sonnet read-only scouts (model, engine, registry, editor, pages, converter), reports 27-37 KB each | read-only scouts | part of the 30-45 min guess | 6 min | 17:19-17:25 |
| 2026-12-23 | Lead: re-read the hand-over (529 lines), CLAUDE.md and the memory rules after the compaction; checked the running workflow; journal watcher armed | lead: resume after compaction | no timing data yet; rough guess 3-5 min | 3 min | 17:34-17:37 |
| 2026-12-23 | Lead: the box baseline's 7 unit failures checked on the PC (4 real, 3 pass here); three stale guards fixed (save list, page 16 Doctor line, API reference regenerated) and their guards rerun | lead fix + targeted tests | no timing data yet; rough guess 5-10 min | 3 min | 17:56-17:59 |
| 2026-12-23 | Helper box job 25: the pre-Stage-1 baseline in its Windows VM (vm-suites.md steps 1-11 on 6ca31a182): 4 real unit failures, 2 likely-real parity failures, the rest VM-only | helper box: full suites in the VM | no timing data yet; rough guess 30-40 min | 27 min | 17:38-18:05 |
| 2026-12-23 | Helper box job 26: independent review of the Stage 1 contract (3 parts: 2 Sonnet + 1 Opus): 6 blockers, 29 should-fix, 17 nits, 4 new questions | helper box: read-only review | no timing data yet; rough guess 10-20 min | 13 min | 17:55-18:08 |
| 2026-12-23 | OPTSEARCH + TRACEROWS (2 Sonnet, no cargo): both stale parity tests (a sentence under a card read as a heading; the Live Log row's short name); merged | agent fix | 3-8 min (timings.md: agent fix) | 1 min each | 18:12-18:13 |
| 2026-12-23 | Stage 1 prep: PREMOVE-XML (profile_xml.rs 1,352 -> 4 files) and PREMOVE-ACTIONS (tempo helpers, validity tests + Linux #[path]) (Sonnet, pure moves, no cargo) | window/module split, pure move | 5-15 min (timings.md: pure move) | 2 min and 1 min | 18:17-18:19 |
| 2026-12-23 | Stage 1 prep: PICTURE-PREP (Sonnet: checklist for the 8 stage 1 pictures, 359 lines, 21 questions) and FIXTURE-LIST (Haiku: 165 text fixtures, 9 packs, 144 Rust files with inline old layout, 47 with no owner) | read-only scout | rough 8-15 min; 1-4 min | 3 min; under 1 min | 18:17-18:20 |
| 2026-12-23 | After-checkpoint fixes J3/J5/J13/J19, 8 writers (FX-PRIV, FX-LOG-LIMITS, FX-APPLOGS-TEST, FX-SETTINGS-TEST (Haiku), FX-SCROLLROOM, FX-SCROLLPY, FX-SCROLLBAR-TEST, FX-TESTGAP9; Sonnet, no cargo), then merged; FX-LOG-BACKOFF (Opus) + FX-TRACE-TEST still writing | agent fix batch | about 10 min (timings.md: batch of parallel agents) | 1-3 min each; merge 1 min | 18:21-18:31 |
| 2026-12-23 | Helper box job 27 (Save Diagnostics with and without Documents; a real crash found in the wait-chain read) and job 28 (compile gate of the two pre-moves: premove-xml OK, premove-actions fmt only) | helper box: investigation + gate | rough 10-20 min | 15 min and about 8 min | 18:13-18:28 |
| 2026-12-23 | WCT-CRASH (Opus, cargo os_win in j3b): the Save Diagnostics crash (Windows wait-chain open empties the session table when not calibrated; overlapping reads); a process-wide turn + SUSPEND_LOCK; 3 tests crashed the old code 3 of 3 | native crash root cause + fix with cargo | no timing data; rough guess 20-35 min | 15 min | 18:30-18:45 |
| 2026-12-23 | SAVE-RACE (Sonnet): the 4 Save Diagnostics parity tests wait for Save to be enabled | agent fix | 3-8 min (timings.md: agent fix) | 1 min | 18:30-18:31 |
| 2026-12-23 | FX-LOG-BACKOFF (Opus, no cargo): a refused log rotation waits 5 s (new log_file/backoff.rs, 4 writers) + TC-4; then FX-TRACE-TEST stopped at once (TC-17 needs two statements from the user) | agent fix | 5-15 min | 14 min + under 1 min | 18:21-18:36 |
| 2026-12-23 | MAP-KEEPER6 (Sonnet): map lines of 13 merged branches on pages 01, 09, 14 | docs agent | rough 5-10 min | 2 min | 18:36-18:38 |
| 2026-12-23 | After-checkpoint batch 2, first 7 of 13 groups (FX-PORT, FX-SCROLLROOM2, FX-RL, FX-LOGFILES, FX-API-DOCS, FX-DIAG-OSWIN, FX-RL-SMALL; Sonnet/Haiku, no cargo) + lead merge and two guard fixes (saved API help, TMP-985 path) | agent fix batch | about 10-15 min | 2-4 min each; lead 4 min | 18:39-18:47 |
| 2026-12-23 | TESTFIX-PARITY + TESTFIX-SCROLL (Sonnet): gate 30 B (Log Files list rows out of view), the box review T-2..T-7; merged | agent fix | 3-8 min (timings.md: agent fix) | 2 min and 1 min | 18:48-18:50 |
| 2026-12-23 | PRIV-FIX5 (Sonnet): box review R-1..R-4 (folder-end rule narrowed back to S240, log settings global put back in tests, a lost assert, S238/S240 cover the six forms); merged | agent fix | 3-8 min | 1 min | 18:49-18:50 |
| 2026-12-23 | After-checkpoint batch 2, groups 8-12 (FX-DOCTOR then FX-NAMES, FX-WORDS, FX-SPLITS (4 pure moves), FX-TRACE (Opus), FX-DIAG-UI (Opus)) + lead merge, CA-6 test parked (needs 13 S139), one tag fixed | agent fix batch | 5-15 min | 4-16 min each; lead 3 min | 18:39-18:57 |
| 2026-12-23 | Stage 1 contract fix round 1: CONTRACT-FIX (Opus, 93 findings from 3 sources, 1,421 -> 2,180 lines, 18 questions) + CONTRACT-CONFIRM (Opus: 3 blockers, 5 should-fix, 8 nits left) | planning (contract fix round) | no timing data; rough guess 30-50 min | 30 min + 14 min | 18:13-18:58 |
| 2026-12-23 | FX-DIAG-APP (Opus, no cargo): exports planned inside the profile lend and built after; the bundle failure logs why; Running now tests (A-SAVE-4 stopped) | agent fix | 5-15 min | 19 min | 18:39-18:58 |
| 2026-12-23 | Lead: gate fixes (FIGURE_ID visibility after the split, a real Windows error in a test, take/restore cfg), each rustfmt-checked and bundled for the box | lead fix | rough 2-5 min each | 4 min in all | 19:00-19:04 |
| 2026-12-23 | Stage 1 wave 0: FLOW (Opus, 17 min), UNDO (Opus, 21 min), REG (Sonnet, 3 min), FORMAT (Opus, 18 min), TESTKIT and HELP (Sonnet); then two merge batches with the lead's merge-only lines, checkpoint A fixes (merge mem/tools in, put_back rename, Result alias, while_let_loop) | Opus new shared owner / Sonnet contract work | 10-16 min Opus, 5-15 min Sonnet | 3-21 min each; checkpoint A green 19:38 | 19:02-19:38 |
| 2026-12-23 | SPEC-ANSWERS (Sonnet): the user's 18 Stage 1 answers into pages 04, 05, 06, 08, 13, 16 and the glossary | docs agent | rough 15-25 min | 4 min | 19:09-19:13 |
| 2026-12-23 | Contract fix round 2: CONTRACT-FIX2 (Opus, 20 min: every old-layout test file owned, question 19) + CONTRACT-CONFIRM2 (Opus: 13 items left, none in wave 0) | planning (contract fix round) | rough 15-25 min + 10-15 min | 20 min + 17 min (corrected 2026-12-24 from the work-flow review: was 39 min; 39 min is the fix and the confirm together, 19:00-19:39; the confirm alone was 19:21-19:39, 17.3 min) | 19:00-19:39 |
| 2026-12-23 | WCT-CRASH2 (Opus, cargo os_win in j3b): the second crash (a stack sample read an unloaded module's export table; ReadProcessMemory now); a test crashed the old code 5 of 5; proven in the box VM (10/10, 5/5, old code crashed) | native crash root cause + fix with cargo | rough 20-35 min | 25 min (+ box proof 14 min) | 19:08-19:50 |
| 2026-12-23 | LOGS-TC3 (Opus, cargo app qt in split-rust1): the log-copies test held the lock on the wrong test; test fix | test root cause with cargo | rough 20-35 min | 14 min (first build 3 min) | 19:08-19:22 |
| 2026-12-23 | Fix questions batch: 10 of 13 groups done (FQ-PRIV, LOGS, DIAG-OSWIN, DIAG-UI, DOCTOR, NAMES, SCROLL, WORDS, MEASURE, SPEC-FIXQ); 3 stopped (read the user's status question as theirs, or needed more files) and were restarted | agent fix batch | 3-8 min each | 1-4 min each | 19:30-19:35 |
| 2026-12-23 | PARITY4 (Sonnet): the 4 baseline parity failures, all test-side | agent fix | 3-8 min per item | 1 min | 19:40-19:41 |
| 2026-12-23 | FLOWREG-FIX (Sonnet): the box review part RF of REG and FLOW (loop_returns meaning, id normaliser, lane accessor, real-rule tests, offered_for order) | agent fix | rough 10-20 min | 3 min | 19:47-19:50 |
| 2026-12-23 | BINDING-FLOW Stage 1 wave 1 on the PC: 14 writers (Opus/Sonnet), no cargo; 13 committed by 19:58, CONVERT last | contract-driven agent write wave | rough 25-40 min | 31 min (wall; workflow 1,882 s) | 19:40-20:12 |
| 2026-12-23 | Box wave 1 fix round 2 (READERS, HEALTH, HISTORY, LIBRARY) after the box's Opus review (job 45) | agent fix on review findings | 5-10 min each (box's estimate) | 2-6 min each | 20:09-20:14 |
| 2026-12-23 | MAP-KEEPER8 (Sonnet): map lines for the after-checkpoint fixes on pages 01, 02, 09, 13, 14 + README | map keeper | rough 10-15 min | 6 min | 20:06-20:12 |
| 2026-12-23 | TRACE-WORDS (Haiku): trace.log older-copies wording in Help and three comments | agent fix | 3-8 min | 1 min | 20:06-20:07 |
| 2026-12-23 | Lead: gate 46 compile fix (TraceView Threading impl + import), two rounds through the box's VM gate | lead fix from gate output | 1-3 min each | 1 min each | 20:06-20:13 |
| 2026-12-23 | WAVE1-MERGE (Opus): 18 wave 1 branches into bf/stage1, merge-only lines, covered_by, seam fixes, literals, OT-8 lines; no cargo | many-branch integration merge | rough 20-35 min (no data) | 17 min | 20:14-20:31 |
| 2026-12-23 | PC wave 2 prep (6 Sonnet, read only): a file map and test plan per PC group | prep read | rough 8-15 min (no data) | 2-5 min each | 20:15-20:20 |
| 2026-12-23 | Box job 48: Opus review of the PC's 14 wave 1 branches (5 reviewers, by subject) | box review | box estimate | about 20 min; 21 blockers | 20:15-20:35 |
| 2026-12-23 | Box job 49: wave 2 prep for 10 groups (4 Sonnet) | prep read | box estimate | about 10 min | 20:15-20:25 |
| 2026-12-23 | Lead: three gate 46+47 test and lint fixes (check_result_for test-only, the trace date line test, the previous-run test's check) | lead fix from gate output | 1-3 min each | 2-3 min each | 20:21-20:30 |
| 2026-12-23 | Scout compile 1 (bf/stage1 89d73cbb5, j3 core+actions, j3b workspace + Qt crates) | warm cargo check of a merged branch | rough 10-15 min (no data) | 4.5 min (core+actions 17 s; workspace 14 s; ui qt 4 min, cold-ish) | 20:39:48-20:44:12 |
| 2026-12-23 | Scout compile 3 (scout copy past core and actions: workspace, ui qt, app qt in j3) | warm cargo check | rough 10-20 min | 4 min | 20:44:53-20:48:46 |
| 2026-12-23 | Scout 4: cargo test core + actions on the scout copy (j3) | test suites, warm | rough 6-12 min | 2.8 min (core 2 min of tests) | 20:51:47-20:54:33 |
| 2026-12-23 | Scout 5: fixture conversion (3 s) + core + actions tests again | conversion run + test suites | rough 6-10 min | 2.7 min | 20:55:03-20:57:45 |
| 2026-12-23 | PLUG-LIST (Opus, cargo app tests) + CHECK-PLUG-LIST: test.plug's listed came before the device list | test root cause with cargo | rough 20-35 min | 16 min + 6 min check | 20:37-20:59 |
| 2026-12-23 | Wave 2 on the PC: 6 writers (2 Opus, 4 Sonnet) each -> Opus check -> apply, no cargo | contract-driven write wave with check and apply | rough 25-40 min | 51 min wall (write 15-35 min, check 10-15, apply 5-12) | 21:20-22:11 |
| 2026-12-23 | Wave 2 on the box: 10 writers (3 Opus, 7 Sonnet), scratch compile checks | box write wave | box estimate | 20-45 min each; last at 22:05 | 21:20-22:05 |
| 2026-12-23 | Wave 2 addendum: 3 cluster architects -> integrator -> 2 reviews -> fixer (Opus) | contract addendum with review | rough 30-45 min | 84 min | 20:26-21:50 |
| 2026-12-23 | COMPILE-B (Opus, cargo j3): merge, clippy, fixture conversion (130 files), regenerated answers, tests 61 -> 19 | checkpoint compile round | rough 30-45 min | 47 min | 21:22-22:09 |
| 2026-12-23 | FX triage fixers (HOLDS, LIB, CONV, TESTS) -> check -> apply -> re-check | agent fix with checks | 3-8 min per item | 45 min wall for the 4 | 21:24-22:11 |
| 2026-12-23 | Independent Opus reviews of box wave 2 branches (7 groups) | adversarial review | about 15 min | 8-15 min each | 21:36-22:09 |
| 2026-12-23 | W2-CORE (Opus, cargo j3b) + check + apply; sync to the final addendum; device follow-up | core fixer | rough 15-25 min | 16 + 5 + 9 min; sync 6; device 7 | 21:20-22:20 |
| 2026-12-23 | Checkpoint B round 2: MERGE-B2 (5 branches, conflicts) then B2-MODEL + B2-FIXTURES (cargo) + checks | checkpoint compile round | rough 25-40 min | MERGE-B2 11 min; B2-MODEL 23 min; B2-FIXTURES 32 min; checks 5-8 min | 22:19-23:10 |
| 2026-12-23 | Wave 2 PC sync pass (6 groups) -> check -> apply -> re-check | sync to a final addendum | rough 10-20 min | sync 10-20; check 4-5; apply 6-8; re-check 2-4 | 22:16-22:42 |
| 2026-12-23 | Spec pass 3 (overnight decisions) + check + fix + re-check | spec pass | rough 15-25 min | 2 + 6 + 2 + 3 min (lead fix 4 min) | 22:27-22:46 |
| 2026-12-23 | GUARDS early (wave 3 tests) + check + 2 apply rounds + 2 re-checks | guard tests with simulation checks | rough 20-30 min | write 7; check 10; apply 20 + 12; re-checks 8 + 7 | 22:37-23:22 |
| 2026-12-23 | FX-ENGINE3 (Opus, cargo) + check | agent fix with cargo | 9-24 min (3 items) | 22 + 6 min | 22:17-22:45 |
| 2026-12-23 | B-FINAL: 3 merges + Round 6 (8 items) + core/actions to 0 failures, cargo | checkpoint merge and fix round with cargo | rough 20-30 min | 23 min | 23:12-23:35 |
| 2026-12-23 | CHECK-B-FINAL (Opus, read only) | adversarial check of a checkpoint | about 15 min | 11 min | 23:36-23:47 |
| 2026-12-23 | B-FOLLOW (Sonnet, cargo: one real-path test + nits) + re-check | agent fix with cargo | rough 10-15 min | 14 + 1 min | 23:38-23:53 |
| 2026-12-23 | Box job 70: checkpoint B gate on the VM (core + actions tests, clippy, fmt, native-check) | box checkpoint gate | no timing data yet | about 10 min (native-check 126 s) | 23:43-23:53 |
| 2026-12-24 | Box job 61: wave 0 fix round 2 (7 items, Opus, with 3 questions to the lead) | box agent fix with cargo | no timing data yet | about 25 min | 23:42-00:07 |
| 2026-12-24 | MAP-W2: wave 2 + early wave 3 map lines (23 branches) | map batch | rough 30-45 min | about 21 min | 23:45-00:06 |
| 2026-12-24 | J61-FOLLOW rounds 1-5 (ids canonical on every way in; add_inputs shared set; Device Pack apply on the one id list) + 5 re-checks, cargo | agent fix with cargo, multi-round | rough 20-30 min first round | rounds 5.5 + 7 + 12 + 24 + 16 min; checks 6 + 6 + 8 + 7 + 4 min (corrected 2026-12-24 from the work-flow review: was rounds 5 + 25 + 12 + 23 + 15 min, which added up to 111 min and cannot fit the chain's 97 min of wall time; round 2 took 7 min, not 25) | 00:05-01:42 |
| 2026-12-24 | CHECK-PLAN (check-every-function plan) + critic | study, read only | rough 30-40 + 15-20 min | 8 + 7 min | 00:02-00:16 |
| 2026-12-24 | CHECK-FIX fixtures + review | fixture writing | rough 15-25 + 10-15 min | 2 + 8 min | 00:27-00:37 |
| 2026-12-24 | SPEC-PASS4 + check + fix + re-check (+ lead's 3 fixes) | spec pass | rough 10-20 min | 2 + 4 + 1 + 3 min (lead 4 min) | 01:07-01:22 |
| 2026-12-24 | MAP-W2-FIX + re-check | map fix round | rough 10-15 min | 2 + 3 min | 00:15-00:20 |
| 2026-12-24 | Box job 69: wave 2 batches 8-12 merged (19 groups, checks after each) | box merge | no timing data yet | batch 8 5 min, 9 4 min, 10 12 min, 11 19 min, 12 5 min | 00:07-00:52 |
| 2026-12-24 | Lead compile check of bf/docs-end (fmt + 4 clippy lines, j3b, box stage1-c + mem/tools) | compile check | 10-20 min (j3b colder for this tree) | 5 min (the app line stopped early at the ui lints) | 02:06-02:11 |
| 2026-12-24 | Compile check pf/trial2 2366ed668 (fmt + 4 clippy) | compile check | 5-10 min | 5 min, 1 fault (gate test helper expect) | 05:08-05:13 |
| 2026-12-24 | Lead: queue filler set up (queue_watch.py, queue_filler.js, READY-QUEUE.md, memory) | lead tooling | rough guess 10-15 min | about 6 min | 05:24-05:30 |
| 2026-12-24 | Compile check pf/trial2 b17566b56 (texts + pf7 live + Q1 merges; fmt + 4 clippy, pf-text folder) | compile check | 5-10 min | 11 min, clean | 06:23-06:34 |
| 2026-12-24 | Trial build 3 chain (compile check + release build 2m12s + window audit/open-all 37 ok + dry run on the copy) | lead build + checks | 20-30 min | 10 min | 06:43-06:52 |
| 2026-12-24 | Trial build 4 (release, warm j3, pf/trial2 cebc16fc2) | lead build | 3-6 min | about 6 min | 07:03-07:09 |
| 2026-12-24 | Compile check of pf/trial2 cebc16fc2 (fmt + 4 clippy, j3 dev side) | lead compile check | 4-8 min | 8 min | 07:15-07:23 |
| 2026-12-24 | PY-SUITES-T3 (unit 55 s, parity 10 min, behaviour 94 s, against trial build 3) | agent test run | 20-30 min | 19 min | 06:53-07:12 |
| 2026-12-24 | RUST-SUITES-T3 (workspace + Qt features, pf-text warm) | agent test run | 25-35 min | 28 min | 06:53-07:21 |
| 2026-12-24 | DRYRUN-FIX-4 (compare tool learns the S314 carry) | agent fix | 5-10 min | 2 min | 06:53-06:55 |
| 2026-12-24 | PICCMP-T3 (picture compare on trial build 3, 40 shots) | agent picture compare | 10-15 min | 11 min | 06:56-07:07 |
| 2026-12-24 | QUICKTAP-3 + RECHECK (once_each two-pass, press-time test, Qt-feature clippy) | agent fix + check | 20-30 min | 26 min | 06:52-07:18 |
| 2026-12-24 | SPEC-S2-FIX + RECHECK (docs, 4 should-fix + 9 nits) | agent docs + check | 15-20 min | 19 min | 06:59-07:18 |
| 2026-12-24 | Hand-over section 22 + memory pointer | lead records | 3-5 min | 3 min | 07:17-07:20 |
| 2026-12-24 | XTHREAD (106 off-Qt-thread API calls audited, 1 unsafe fixed: tray.set; tray_trayed gated) + CHECK | agent audit + fix | 30-45 min (no data before; guess) | 47 min + check 6 min | 06:37-07:31 |
| 2026-12-24 | API-SAVE (profile.save / program.exit ask about unfinished boxes; 2 app builds of ~8 min) + CHECK | agent fix + check | 20-30 min | 39 min + check 4 min | 06:47-07:31 |
| 2026-12-24 | Trial build 5 (release, warm j3, pf/trial2 b4eef1928) | lead build | 3-6 min | about 5 min | 07:25-07:30 |
| 2026-12-24 | T5-CHECKS (trial 5: window audit 227 s + open-all 31 s, picture compare 37 shots, behaviour 71 s, parity 578 s; waits included) | agent checks | 40 min | 39 min | 07:27-08:06 |
| 2026-12-24 | RUST-SUITES-T5 (workspace + Qt features, a new worktree path in pf-text) | agent test run | 30 min | 17 min | 07:28-07:45 |
| 2026-12-24 | CHAIN-REFUSE + CHECK (the last converter change) | agent fix + check | 10-20 min | 11 min + 3 min | 07:42-07:57 |
| 2026-12-24 | LIVEFIX round 1 + CHECK | agent fix + check | 20-25 min | 14 min + 6 min | 07:27-07:48 |
| 2026-12-24 | Compile check of pf/trial2 800314790 (fmt + 4 clippy, pf-text, a new worktree path) | lead compile check | 8 min | 7.5 min | 08:03-08:10 |
| 2026-12-24 | Trial build 6 (release, warm j3, pf/trial2 e4d511223) | lead build | 3-6 min | 5 min | 08:13-08:18 |
| 2026-12-24 | Dry run 6 on a copy of the user's data (trial build 6; waited for a quiet minute, run 11 s, compare 2 s) | lead dry run | 5-10 min | 1 min after the wait (08:18 build end -> 08:19:53) | 08:18-08:20 |
| 2026-12-24 | AFTER-QT: the five after-Stage-1 branches' Qt parts (clippy + ui/app tests) in ONE shared target folder | agent test run | 30-45 min | 2h11m (a full rebuild per branch: worktrees sharing one folder rebuild or go stale) | 06:55-09:06 |
| 2026-12-24 | Compile check pf/trial2 f7d017d8f (+ app clippy rerun after an sccache C++ step failure) | compile check | 4-8 min | 9 min + 2.5 min rerun | 09:04-09:14, 09:17-09:20 |
| 2026-12-24 | MOCK-KIT: the reusable drawing kit (mockkit.py, KIT.md, a 17-line demo) | agent: tool build | rough guess 10-15 min | 3.5 min | 09:13-09:16 |
| 2026-12-24 | DESIGN-MOCK round 1+2: proposal D-1..D-4 (gates once per lane, View menu, shared box, split) without the kit | mock-up round (Opus) | rough guess | 11 min (4 pictures, ~2.7 min each) | 09:02-09:13 |
| 2026-12-24 | DESIGN-MOCK round 3: D-5, D-6 central box WITH the kit | mock-up round (Opus, kit) | 2-4 min per picture | 2.5 min (2 pictures, ~1 min each) | 09:19-09:21 |
| 2026-12-24 | Compile check pf/trial2 1e106de14 (rowsperf merge); fmt fix 6745ac055 | compile check | 4-8 min | 5 min | 09:17-09:22 |
| 2026-12-24 | LIVEFIX-4 + CHECK (gate words on the Mode gate, chart scroll width, 12 QML cases) | agent fix + check | 10-15 min | 30 min (23 + 6) | 09:08-09:38 |
| 2026-12-24 | TRACE-UI (ui qt_base suite x3 on 649c41ed1) + HIST-FLUSH + check | agent test run + fix | 20-30 min | TRACE 11 min; HIST-FLUSH 43 min; check 3 min | 08:54-09:40 |
| 2026-12-24 | EDIT-CONTRACT-2 + CHECK (8 should-fixes, 3 rulings, questions rewritten) | Opus contract revision + check | 10-15 min | 20 min (15 + 5) | 09:25-09:45 |
| 2026-12-24 | Trial 7 pre-build (release, pf/trial2 a58c97880, warm j3, build only) | release build (warm) | 5-15 min | 4 min | 09:46-09:50 |
| 2026-12-24 | API-SAVE-5 + CHECK (a real old-code proof, one box-name rule, records) | agent fix + check | 10-15 min | 21 min (17 + 4) | 09:30-09:51 |
| 2026-12-24 | Compile check pf/trial2 dbf8041a7 (apisave merge): workspace clippy red (unfinished_boxes unused without qt) -> fixed f14f81f0e + rerun clean; pre-build 2 release 3.5 min | compile check + fix | 4-8 min | 5 min + 2 min fix | 09:52-09:59 |
| 2026-12-24 | T7PRE-RUST (3 suites) + T7PRE-PY (deploy + unit/parity/behaviour) | agent test run | 20-30 / 25-40 min | 20 min / 13 min | 10:03-10:24 |
| 2026-12-24 | Compile check pf/trial2 03550c8ff (f8 + testmode + filesizes merges) | compile check | 4-8 min | 4 min, clean | 10:25-10:29 |
| 2026-12-24 | S2 pre-warm build on core-stack v3 (ui qt_base tests + app qt, new path, pf-conv) | build only | 15-25 min | 5 min (ui tests stopped on the known osc_inputs seam; app built) | 10:38-10:43 |
| 2026-12-24 | HIST-FLUSH-3 + TRAY-FLAKE-2 + Sonnet checks | agent fix + check | 10 min each | 9 + 6 min; 20 + 2 min | 10:28-10:52 |
| 2026-12-24 | EDIT PC writers (6) + review; round 2 (3 fixers) + review | writers no cargo + Opus reviews | 50-85 min wave | 22 min writers + 8 review; round 2 2 min + 3 review | 10:15-10:50 |
| 2026-12-24 | MERGE-C (checkpoint C, 540 commits, 7 conflicts) + CHECK | Opus merge + check | 30-45 min | 16 + 3 min, clean (ws 6739/2 known) | 10:39-10:58 |
| 2026-12-24 | WORDS-APPROVED + check (19 draft tags -> approved, D-WORDS-ROUND) | Sonnet docs + check | 10 min | 3 + 4 min | 11:01-11:08 |
| 2026-12-24 | Compile check fd95f1665 + TRIAL BUILD 7 (release, warm j3) + deploy | compile check + release build | 4-8 + 4-8 min | 3 + 2 min + deploy 2 min | 10:59-11:04 |
| 2026-12-24 | Trial 7 installer (package_native --skip-cargo from j3/release, manifest 46/46, build_installer.ps1) | installer build | 2-5 min | 2 min | 11:13-11:15 |
| 2026-12-24 | T7-CHECKS (window audit, open-all 37, picture compare 84 shots, dry run 7, unit/behaviour/parity, control API refresh) | agent checks | 40-50 min | 27 min | 11:05-11:32 |
| 2026-12-24 | S2-BATCH (11 branches onto v3b, 110 commits, build + tests) + CHECK | Opus batch merge + check | rough guess 60-90 min | 67 min + 4 min | 11:01-12:12 |
| 2026-12-24 | Lead swap: read brief + hand-over 22-24 + runbook + check plan, tell the box | lead reading | rough guess 5 min | 2 min | 12:13-12:15 |
| 2026-12-24 | Lead: Stage 1 install of trial 7 on the user's PC (A0 width baseline on the old copy 1300 px, exit save, backup 788 files 355 MB, silent install 7 s, files match the build, start via Explorer, update window waited for the main window, Not Now) | install | 2-5 min (timings.md: install) | 3 min | 12:16-12:19 |
| 2026-12-24 | Lead: merge box post-C 1 (987fbbd3b) + batch 13 (c2c040345) into pf/trial2 (both clean by merge-tree) -> ba2fe3a1a; compile check fmt + 4 clippy lines in warm j3: clean | merge + compile check | ~4 + 4-8 min | 1 + 5 min | 12:25-12:31 |
| 2026-12-24 | CHECK-LIVE (Sonnet): read-only checks on the user's installed program (A1-A7, F01, F21 read, F23, F24, T7-G, T7.38-39), 218 tool calls | agent live checks | 20-30 min (timings.md: NT-LIVE 17 min) | 6 min | 12:26-12:31 |
| 2026-12-24 | VJOY-LIVE (Sonnet): 12 of 13 real-vJoy steps on the user's program in an unsaved Untitled profile, 163 tool calls | agent live checks | rough guess 10-15 min | 6 min | 12:33-12:38 |
| 2026-12-24 | Lead: merge box post-C 2 (d89734987) into pf/trial2 -> 648d35666 (1 conflict: the box's plugin_host/tests/applier.rs vs trial 2's subject split; its one new test moved to binding_requests.rs); compile check fmt + 4 clippy: clean | merge + compile check | ~4 + 4-8 min | 4 + 2 min | 12:40-12:46 |
| 2026-12-24 | SCOUT-TOGGLE (Opus, read only): V-1 stuck Smart Toggle output + V-2 off tap not lit, traced to causes, fixes, failing tests, 2 spec questions | Opus trace | 10-15 min | 6 min | 12:40-12:46 |
| 2026-12-24 | FIX-SHARP (Sonnet, no cargo): 22 chart Text items QtRendering, guard extended (7 fail on old code), 16 S335 + D-16-SHARP-TEXT | Sonnet non-cargo fix | 5-10 min | 2 min | 12:45-12:46 |
| 2026-12-24 | CHECK-COPY (Sonnet): check plan part 1 on test copy A (F19, F02-F11, F16, F22, L, T7 rows), 164 tool calls; many steps not run | agent functional test | rough guess 60-90 min | 22 min | 12:26-12:48 |
| 2026-12-24 | CHECK-COPY-2 (Sonnet): check plan part 2 on test copy B (F12-F15, F17, F18, F20, F21, T7-D..K), 201 tool calls | agent functional test | rough guess 60-90 min | 21 min | 12:28-12:49 |
| 2026-12-24 | FIX-OPEN (Sonnet, no cargo): one device lookup for window.open + editor + data calls; 2 commits + follow-up | Rust fix without cargo | 10-15 min | 4 + 2 min | 12:46-12:52 |
| 2026-12-24 | FIX-PANELS (Sonnet, no cargo): items 5, 6, 16 + follow-ups C2-3, CP-22 (not a fault), 2 QML tests | QML/Rust fix without cargo | 10-15 min | 2 + 2 min | 12:45-12:53 |
| 2026-12-24 | FIX-API (Sonnet, no cargo): items 7, 8, 10, 15 (9 not a fault) | Rust fix without cargo | 15-20 min | 5 min | 12:46-12:51 |
| 2026-12-24 | stage1-fix-check-1 workflow: CHECK-SHARP pass, CHECK-PANELS fix-needed (Zoom to Fit/Selection, tests), VERIFY-17 (Opus) 4 tests written | Sonnet checks + Opus test writer | 10-15 min | 9 min | 12:48-12:57 |
| 2026-12-24 | Lead: VERIFY-17 proof run (cargo test 4 actions tests in warm j3): 3 fail as predicted, 1 passes | targeted cargo test | 2-5 min | 1 min | 12:58-12:59 |
| 2026-12-24 | SCOUT-REALPRESS (Opus, read only): real vs API press routes identical; cause later found by the user's picture (lit boxes use okFillDeep, gates okFill) | Opus trace | 10-15 min | 9 min | 12:57-13:06 |
| 2026-12-24 | FIX-FOUND (Sonnet, no cargo): "found: you pressed it" removed, outline kept, 16 S105, 1 new QML test | Sonnet non-cargo fix | 5-10 min | 8 min | 13:00-13:08 |
| 2026-12-24 | DATA (Sonnet, no cargo): Save asks first for replaced characters (window + API confirm), 5 tests, 04 S110a | Rust/QML fix without cargo | 6-10 min | 5 min | 13:07-13:12 |
| 2026-12-24 | FIX-HOLDS (Opus, no cargo): shared Chain per-press step, Tempo/Double Tap reset keep LeftHeld, 1 new test (fork joins twice); 2 edge questions | Opus fix without cargo | 15-25 min | 13 min | 12:59-13:12 |
| 2026-12-24 | Lead: merge box post-C 3 (5ee6245ef, H9 -1/-2) into pf/trial2 -> 0344280f8 (clean) | merge | ~1 min | 1 min | 13:14-13:15 |
| 2026-12-24 | stage1-fix-round-1 workflow: 11 Sonnet writers + checks (Opus for ENGINE) + 5 apply rounds, 27 agents, no errors | fix workflow | rough guess 30-45 min | 19 min | 12:55-13:14 |
| 2026-12-24 | MERGER (Sonnet): 5 conflicting fix branches into pf9/batch (spec rows, use lines, test blocks) | merge agent | 10-15 min | 14 min | 13:16-13:30 |
| 2026-12-24 | ENGINE2 (Sonnet, no cargo): axis window for later records, refresh events build no editor record, 2 tests | Rust fix without cargo | 10-15 min | 2 min | 13:16-13:18 |
| 2026-12-24 | Lead: compile check round 1 of pf9/batch (fmt + 4 clippy, warm j3): 11 errors from unbuilt writer code | compile check | 4-8 min | 4 min | 13:19-13:23 |
| 2026-12-24 | BUILD-FIX (Sonnet, cargo in warm j3): pf9/batch compile-clean in 4 rounds (path, cfg_attr, a test const, 3 register calls, 2 clippy lints, fmt over 26 files) | batch compile fixer | rough guess 15-30 min | 10 min | 13:23-13:33 |
| 2026-12-24 | FIX-GATEOPEN (Sonnet, no cargo): Module Setup opened from the editor is owned by the editor window, 1 QML test | QML fix without cargo | 5-10 min | 2 min | 13:25-13:27 |
| 2026-12-24 | GATES-MOVE (Opus, no cargo): every chart item movable + places, auto-arrange only by Tidy, free control box; 2 commits, 13 tests | Opus new feature without cargo | rough guess 25-45 min | 40 min | 13:05-13:45 |
| 2026-12-24 | SCOUT-LIBDRAG (Opus, test copy D): Library drag cause proven (hot spot), fix + QML test ready | Opus trace + test copy | 15-20 min | 19 min | 13:34-13:53 |
| 2026-12-24 | trial8-build-and-checks workflow: release build 2.5 min + deploy; Rust suites 7 fails (6 new); QML 5 new fails; post-build blocked by a running test copy; installer 1 min | build + suites + installer | rough guess 60-90 min | 18 min (post-build not run) | 13:37-13:55 |
| 2026-12-24 | GATES-MOVE follow-up (Opus, no cargo): first-layout places in the model, free boxes in packs/library, page 13 S190-S191; point 1 (lane-relative places) on hold in its own commit 3a0fc617b | Opus fix without cargo | 10-20 min | 11 min | 13:48-13:59 |
| 2026-12-24 | BUILD-FIX2 (Sonnet, cargo in j3): trial 8's 12 failures fixed or explained (6 Rust test/guard fixes, 1 old; 5 QML test-setup fixes), compile clean, QML 36/36 | batch test fixer | 20-40 min | 16 min | 13:54-14:10 |
| 2026-12-24 | Lead: compile check of pf9/libdrag in j3b (cold folder): stopped at one clippy lint in GATES-MOVE's undo_list.rs | compile check | 4-8 min | 4 min | 14:06-14:10 |
| 2026-12-24 | Lead: trial 8b release build (warm j3, 3 min 21 s) + deploy + installer (manifest 46/46, ISCC 39 s) from pf9/batch e4b1c5eb3 | release build + installer | 4-8 + 2-5 min | 5 min | 14:11-14:16 |
| 2026-12-24 | stage1-lights-and-canvas workflow: LIGHTSA (Opus) per-control lights, coloured ends, Setup rows lit/held/scrolled, View > Fade Highlights: pass; CANVASB (Sonnet) wheel zoom + no empty menu: fix-needed, applied (menu counts shown rows) | Opus + Sonnet writers, checks | rough guess 30-45 min | 33 min | 13:28-14:01 |
| 2026-12-24 | Lead: trial 8b every Rust test line (pf-conv folder, --no-fail-fast): 10,413 passed, 1 failed (profile_qml warnings, old: fails on trial 7's base too) | full Rust suites | 15-25 min | 13 min | 14:13-14:26 |
| 2026-12-24 | WORLD-VIEW (Sonnet, no cargo): the Flow Editor's own copy of the world view (pan, margin, no lane scroll), S338, 5 new tests | QML writer | rough guess 30-60 min | 9 min | 14:15-14:24 |
| 2026-12-24 | merge-postc4 workflow: MERGE-PC4 (Sonnet, cargo in s2-ui2) 4 conflicts + 1 merge fix, compile clean, core+actions green; CHECK-PC4 (Opus) no defect | merge + Opus check | rough guess 30-45 min | 21 min | 14:09-14:30 |
| 2026-12-24 | TRIAGE8 (Sonnet): trial 8's check failures: 2 new (gesture tests' unclaimed stick; stale API reference), rest old; installable | triage agent | 15-25 min | 8 min | 14:27-14:35 |
| 2026-12-24 | Lead: install trial 8b on the user's PC (backup 790 files, silent install 8 s, files match the build, start via Explorer, tray tip "Your files need updating.", update window fits its content, Not Now, back to the tray) | install | 2-5 min (timings.md: install) | 3 min | 14:34-14:37 |
| 2026-12-24 | AXIS2 (Sonnet, no cargo): the editor asks the one Significance rule; AXISMOVE's 5% rule and plumbing removed; tests rewritten | Rust/QML fix without cargo | 10-20 min | 2 min | 14:32-14:34 |
| 2026-12-24 | BUILD-FIX3 (Sonnet, cargo in j3b): GATES-MOVE line compile-clean in 2 rounds (large_enum_variant, test profile settings, free-box button) + pf9/batch merged | batch compile fix | 20-30 min | 34 min | 14:11-14:45 |
| 2026-12-24 | Lead: read hand-over after compaction, correct it, start MERGE9 workflow + GESTFIX + DIAGSCOUT + the trial 9 base Qt lines on the PC | lead planning | 5-10 min | 5 min | 14:36-14:41 |
| 2026-12-24 | GESTFIX (Sonnet, no cargo): parity gesture tests' stick claims Button 1 via ph.write_device + re-plug; 4/4 pass on 8b, 4 fail on old | test fix | 3-8 min | 2 min | 14:39-14:41 |
| 2026-12-24 | DIAGSCOUT (Sonnet, read-only + live proof): Save Diagnostics tour shots stop = the tour test's own 13 MB crash.log + 10 s wait; not a program fault | trace scout | ~8 min (TRIAGE8) | 7 min | 14:39-14:46 |
| 2026-12-24 | PICFIX (Sonnet, no cargo): lead's tour test: close + remove crash.log after the scanning shot; test_05 startswith + wait_save_enabled; 5/5 on 8b | test fix | 5-10 min | 2 min | 14:44-14:46 |
| 2026-12-24 | Lead: the box's trial 9 base 2d460a1f1 Qt lines on the PC (j3b): ui qt_base 1925/2, app qt 1817/2, QML 45/1 | Rust test lines (2) + QML | 15-25 min (RUST8) | 10 min | 14:40-14:50 |
| 2026-12-24 | Lead: early cargo check of WORLD-CORE's snapshot c6fbdef69 (3 lines, pf-conv): no errors | compile check | 6-10 min | 7 min | 14:42-14:49 |
| 2026-12-24 | KEYSFIX (Sonnet, no cargo): ShortcutList key width uses advanceWidth; new QML case passes but does NOT fail on the old code offscreen (real window check in trial 9) | agent fix | 3-8 min | 1 min | 14:54-14:55 |
| 2026-12-24 | check-trial8b workflow: C8-LIVE (6 min), C8-COPY (11 min), C8-COPY2 (8 min), each + a Sonnet verify | agent live + copy checks | 6-22 min each | 11 min wall | 14:46-14:58 |
| 2026-12-24 | C8-LIVE2 (Sonnet): live checks with additions on the user's flowtest.xml (stop Run, add, check 20/21/24/25/26/34/35, save at the user's word, Run again) | agent live checks | 10-15 min | 2 min | 14:56-14:58 |
| 2026-12-24 | WORLD-CORE workflow: Opus write (c6fbdef69, 26 min) + Opus check (fix-needed, 11 findings) + Opus apply (8c688a1c9, 16 min); 3 questions for the user | new design write + check + apply | rough guess 40-60 min | 56 min | 14:05-15:01 |
| 2026-12-24 | Lead: two mock-up pictures on the real editor screenshot (no bands + grid + mode tag; a labelled frame), script-drawn | mock-up pictures | 5-10 min | 4 min | 15:59-16:03 |
| 2026-12-24 | Lead: trial 9 release warm-up (j3b, pf9/trial9 423d2178a) | release build (warm) | 10-20 min | 4 min | 15:06-15:10 |
| 2026-12-24 | WORLD2 (Sonnet, no cargo): answers 2a (arrival_shifts owner; Device Pack, Library configuration, profile.import) + 3a (13 S125) + Sonnet check (no defect) | agent fix + check | 15-25 min | 8 min | 15:04-15:12 |
| 2026-12-24 | fix-trial8b-round workflow: F57 (Opus, 12 min: shared Tempo/Double Tap reset holds for the other source; 57B stopped for the user), FCHART (Sonnet, 8 min: 58, 60, 62; 67 not on trial 9), FPAGES (Sonnet, 2 min: 63, 64), each + Sonnet check (no defect) | agent fixes + checks | 10-30 min each | 12 min wall | 15:00-15:12 |
| 2026-12-24 | NOBANDS-SCOUT (Opus, read-only): the no-bands + grid/snap contract (281 lines), 5 questions | contract scout | 15-25 min | 12 min | 15:09-15:21 |
| 2026-12-24 | Lead: early compile + tests of the fix round (pf9/fixchk, j3b): 4 clippy lines clean, actions 536/0, ui flow_editor_window+gg4g 156/0, QML 4/4 | compile check + targeted tests | 8-15 min | 8 min | 15:16-15:24 |
| 2026-12-24 | F57B (Sonnet, no cargo) + Sonnet check: every resetting press holds until its release; 06 S191 reworded; 2 fail-first tests; lead fixed 2 nits | agent fix + check | 10-15 min | 2 min + 1 min | 15:33-15:36 |
| 2026-12-24 | Lead: behaviour suite (test/behaviour) on fixchk-deploy, temp home | behaviour suite | 3-8 min | 2.5 min | 15:43-15:45 |
| 2026-12-24 | Lead: full suites + release + deploy on pf9/fixchk (j3b) | 4 Rust lines + QML + release + deploy | 15-25 min | 15 min | 15:26-15:41 |
| 2026-12-24 | OCP-FIX (box, Sonnet): old-code proofs of the fix round's 10 new tests on 4a437d080: all fail on old | old-code proofs | rough guess 15-25 min | ~20 min | 15:28-15:48 |
| 2026-12-24 | trial9-pc-pieces workflow: MERGE9 (Sonnet, 38 min, 4 merges, 17+6+1+4 conflicted files, 4 merge fixes), CHECK9 (Opus, 15 min, 2 defects), APPLY9 (Sonnet, fixed 1) | merge + check + apply | 25-40 min | 71 min | 14:39-15:50 |
| 2026-12-24 | Lead: full suites + release + deploy + behaviour on the world-line snapshot (pf9-t9wchk, j3) | 4 Rust lines + QML + release + deploy + behaviour | 20-30 min | 24 min | 15:33-15:57 |
| 2026-12-24 | trial9-prep workflow: 6 Sonnet prep agents in parallel (dry run, spec drafts, what-to-check, words, What's New, mode-filter plan) | prep docs | 10-25 min each | 4 min wall | 15:59-16:03 |
| 2026-12-24 | int9-early-merge workflow: INT9 (Sonnet, 17 min: 5 merges, compile, 4 lines + QML) + INT9-C (Sonnet: no merge defect) | merge + suites + check | 30-50 min | 18 min | 15:49-16:07 |
| 2026-12-24 | FRAMES workflow: FRAMES (Opus, 29 min) + FRAMES-C (Opus, 20 min: 3 defects) + FRAMES-A | new item kind write + check + apply | 45-90 min | ~55 min | 15:14-16:09 |
| 2026-12-24 | Lead: 57B test follow-up + run map_to_vjoy tests (j3) + 2 map guard fixes on int9 | lead fix + targeted test | 5-10 min | 6 min | 16:05-16:11 |
| 2026-12-24 | trial9-world-merge workflow: WMERGE (Opus, 39 min: 6 conflicted files + the QML hand-off + 4 merge fixes), WCHECK (Opus: 2 defects), WAPPLY (Opus, 15 min: Tidy heights; paused box has no origin, per 3a) | merge + hand-off + check + apply | 40-60 min | 70 min | 15:03-16:13 |
| 2026-12-24 | Lead: early cargo check + tests of pf9/frames (j3): program compiles on 3 lines; core tests_frames.rs has type errors; QML frames pass | compile check | 8-15 min | 6 min | 16:10-16:16 |
| 2026-12-24 | frames-compile-fix workflow: FRAMESFIX (Sonnet, cargo in j3, 5 min: Result alias + fixture settings) + check | batch compile fix | 10-20 min | 5 min + check | 16:17-16:23 |
| 2026-12-24 | frames-insert-running workflow: FRAMES31 (Sonnet, 5 min: Insert > Frame while running; S60/S92/S338; QML fail-first) + check | agent fix + check | 3-8 min | 5 min + check | 16:30-16:36 |
| 2026-12-24 | OCP-T9 (box, Sonnet): old-code proofs of 50 new trial 9 tests | old-code proofs | rough guess 20-30 min | ~12 min | 16:38-16:50 |
| 2026-12-24 | trial9-final-b-early workflow: FINALB (Sonnet, 20 min: 4 merges, 1 QML seam fix, compile, suites) + FINALB-C (Sonnet: no merge defect) | merge + suites + check | 30-50 min | 21 min | 16:37-16:58 |
| 2026-12-24 | trial9-final-a workflow: FINALA (Opus, 29 min: 6 merges, 3 merge fixes, compile, suites), FINALA-C (Opus, 12 min: 1 spec-text defect), FINALA-A (5 min) | six-way merge + suites + check + apply | 45-75 min | 48 min | 16:13-17:01 |
| 2026-12-24 | nobands-qml workflow: NBQML (Opus, 20 min: FlowLane -> FlowItems, FlowModeTag, 15 QML files, tests), NBQML-C (Opus: 1 defect, the tag vs the found frame), NBQML-A (Opus, 10 min) | QML write + check + apply | 40-70 min | 40 min | 16:32-17:11 |
| 2026-12-24 | Lead: behaviour suite on part B's deploy (t9b-deploy) | behaviour suite | 3-8 min | 2 min | 17:11-17:13 |
| 2026-12-24 | Lead: trial 9 build, installer and post-build scripts (from trial 8b's; + behaviour step) | lead scripts | ~10 min | 6 min | 17:21-17:27 |
| 2026-12-24 | Lead: release build + deploy of pf9/t9 22d5692b0 (pf-conv) + behaviour suite | release build + behaviour | 10-20 min | 8 min | 17:19-17:27 |
| 2026-12-24 | trial9-parallel-prep-3: NBDRY dry merge + compile, MAPDOCS, WHATSNEW + 2 checks | merge+compile / docs agent | 15-25 / 2-4 min | (running) | 17:40- |
| 2026-12-24 | CTLMERGE: s2/central-optin onto pf9/t9d + compile + 3 targeted tests + Sonnet check | merge+compile | 20-40 min | 22 min | 17:19-17:41 |
| 2026-12-24 | trial9-parallel-prep-4: RELG release+behaviour, 3 read-only scouts | release build / scout | 6-17 / 1-6 min | (running) | 17:57- |
| 2026-12-24 | trial9-parallel-prep-3 (NBDRY dry merge+compile+tests, MAPDOCS, WHATSNEW, 2 checks) | merge+compile / docs | 15-25 / 2-4 min | 17 min wall (NBDRY 16, docs 2-5) | 17:40-17:57 |
| 2026-12-24 | modefilter-qml-and-help: MODEQML (Opus) + HELP9 (Sonnet) + 2 checks | design writer / docs | 30-50 / 2-4 min | 40 min wall (MODEQML 39, HELP9 ~15) | 17:21-18:01 |
| 2026-12-24 | trial9-parallel-prep-4: RELG release (2m51s) + behaviour (2m18s) + grid e2e; 3 scouts | release build / scout | 6-17 / 1-6 min | 7 min wall (RELG 7, scouts 1-3) | 17:56-18:03 |
| 2026-12-24 | CTLMERGE2: 5 branches onto pf9/t9d + compile + targeted tests (Opus) + Sonnet check | merge+compile | 20-40 min | 29 min wall (merge 22) | 17:43-18:12 |
| 2026-12-24 | trial9-parallel-prep-5: STAGE merge+compile, HELPFIX + check, MAPFIX | merge+compile / agent fix / docs | 8-12 / 6-13 / 2-4 min | (running) | 18:13- |
| 2026-12-24 | lead: full suites on pf9/t9g (4 lines + QML) + ui line re-run after a stale core build | full suites | 12-15 min | 13 min + 2 min re-run (+2 min lost to the stale build) | 18:01-18:19 |
| 2026-12-24 | trial9-parallel-prep-5: STAGE (6 merges + compile), HELPFIX + check, MAPFIX | merge+compile / agent fix / docs | 8-12 / 6-13 / 2-4 min | 7 min wall (STAGE 6, HELPFIX 1 + check 4, MAPFIX 1) | 18:13-18:20 |
| 2026-12-24 | FINALC: nbqml + frames onto pf9/t9 + hooks (Opus) + Opus check + Opus apply | multi-branch merge + compile + check + apply | 40-60 min | 66 min wall (merge 31, check 14, apply 22) | 17:13-18:20 |
| 2026-12-24 | PICFIX: picture compare stage1 mode, strict verdict, t9 recipes (Opus) + smoke + Sonnet check | tool job | no data, guess 20-40 min | 20 min write + 11 min check (smoke: stage1 167 s, tour 40 s) | 18:04-18:35 |
| 2026-12-24 | lead: full suites pf9/t9s (staging) | full suites | 12-15 min | 11 min + QML | 18:21-18:33 |
| 2026-12-24 | lead: release + behaviour pf9/t9s (j3b) | release build + behaviour | 6-17 min | ~7 min (behaviour 2m55s) | 18:27-18:34 |
| 2026-12-24 | TRACE11 (Opus) + check (Sonnet): 4 picture differences classified | read-only scout + check | 7-16 min | 9 min wall (trace 4, check 2) | 18:26-18:35 |
| 2026-12-24 | PRE-C (Opus) + PRE-S (Sonnet) pre-merges + 2 Sonnet checks | merge + QML/compile + tests | 15-30 min | 13 min wall (PRE-C 7, PRE-S 12) | 18:42-18:55 |
| 2026-12-24 | SPECMATCH (Sonnet) + check | docs agent + check | 5-12 min | 4 min + 2 min check | 18:39-18:45 |
| 2026-12-24 | PICFIX2 (Opus): picture standard, masks, PAUSE gate + Sonnet check | tool job | 20-30 min | 17 min + check | 18:39-18:58 |
| 2026-12-24 | lead: full suites of the box no-bands core a7e14ab94 (PC) | full suites | 12-15 min | 11 min + QML | 18:52-19:04 |
| 2026-12-24 | lead: part 1 PC half (app + qt_tools + QML) | half suites | 8-12 min | 6 min | 18:59-19:05 |
| 2026-12-24 | FINALM: final merge part 1 (Opus) + Opus check + Opus apply | multi-branch merge + compile + check + apply | 45-75 min | 44 min wall (23 + 13 + 7) | 18:21-19:05 |
| 2026-12-24 | lead: mode-filter Rust ui + app lines + QML (PC, pf-conv) | half suites | 8-12 min | 8 min | 19:05-19:13 |
| 2026-12-24 | part 1 full suites split: VM workspace + ui, PC app + qt_tools + QML | full suites split across machines | 12-15 min | PC 6 min; VM ~20 min (memory-limited) | 18:59-19:18 |
| 2026-12-24 | CSEL: 37 a central box selectable (Opus) + Opus check + Opus apply | design writer + check + apply | 25-45 min | 45 min wall (20 + 10 + 15) | 18:54-19:39 |
| 2026-12-24 | FINALM2: final merge part 2 (Opus) + Opus check + Opus apply | multi-branch merge + compile + check + apply | 45-75 min | 43 min wall (27 + 11 + 4) | 19:00-19:43 |
| 2026-12-24 | FINALM3: final merge part 3 (Opus) + Sonnet check + Sonnet apply | multi-branch merge + compile + check + apply | 45-75 min | 24 min wall (merge 23, check ~1, apply 0) | 19:43-20:07 |
| 2026-12-24 | Trial 9 triage TRACE-UI (Opus) + TRACE-TESTS (Sonnet) + Sonnet check | read-only study | rough 30-50 min | 21 min wall | 21:03-21:24 |
| 2026-12-24 | Gripe pass round 1: six writers CANVAS/INSERT (Opus), DRAWN/LIBRARY/BOXTEXT/TESTS (Sonnet), no cargo | parallel writers | 20-30 min | 23 min wall | 21:31-21:54 |
| 2026-12-24 | Gripe pass round 1 SPEC (Sonnet) + Opus CHECK | spec + check | 10-20 min | 11 min | 21:54-22:05 |
| 2026-12-24 | FIXA (Sonnet): 2 of 3 check faults | agent fix, no cargo | 10-15 min | ~1 min | 22:05 |
| 2026-12-24 | Gripe pass round 2: FOLLOW/FONTS (Opus), PANEL (Sonnet) + SPEC2/CHECK2 (Sonnet) | parallel writers + check | 25-40 min | 22 min wall | 21:57-22:19 |
| 2026-12-24 | MERGE (Opus, cargo j3): 8 branches, check fixes, dead code | multi-branch merge + compile | 45-75 min | 29 min | 22:21-22:50 |
| 2026-12-24 | Suites (3 folders) + release build + installer (script) | full suites + release | 15-25 min | 8 min | 22:51-22:59 |
| 2026-12-24 | Backup + silent install | install | 5-8 min | 1 min | 23:00 |
| 2026-12-24 | Post-build steps 1-8 on the deploy | post-build | ~20 min | 20 min | 23:00-23:20 |
| 2026-12-24 | FIXB (Sonnet): 9 of 11 overnight faults + rebuild | fix round | 30-45 min | 20 min | 23:21-23:41 |
| 2026-12-25 | SAVE (Opus, cargo j3b): saving with breaks (to-do 271) | feature writer with cargo | 40-60 min | 37 min | 05:02-05:39 |
| 2026-12-25 | CONTRACT (Opus, read-only): leaders split contract | contract | 10-15 min | 9 min | 05:18-05:27 |
| 2026-12-25 | Leaders PC writers CORE/EDITOR/CANVAS (Opus, cargo each) | parallel writers with cargo | 25-40 min | 27 min wall (20-27 each) | 05:41-06:08 |
| 2026-12-25 | MERGE2 (Opus, cargo j3): 6 branches + 4 extras + Health | multi-branch merge + compile | 60-90 min | 46 min | 06:10-06:56 |
| 2026-12-25 | Leaders suites (3 folders) + release + installer (script) | full suites + release | 15-25 min | 13 min | 06:51-07:04 |
| 2026-12-25 | Post-build steps 1-6,8 (no pictures) | post-build | ~18 min | 17 min | 07:08-07:25 |
| 2026-12-25 | GATES-STUDY (Opus, read-only) | study | 15-25 min | 9 min | 07:18-07:27 |
| 2026-12-25 | WRAP (Opus, cargo j3b): box wrap + Health rows | feature writer with cargo | 30-45 min | 43 min | 07:03-07:46 |
| 2026-12-25 | LEADFIX (Opus, own release build): 10 leader test failures | fix round with build | 30-45 min | 22 min | 07:26-07:48 |
| 2026-12-25 | ZOOM (Opus, cargo j3 + offscreen measure): every per-notch cost | audit + fix + measure | 45-60 min | 27 min | 07:24-07:51 |
| 2026-12-25 | MERGE3 (Opus, cargo j3): wrap + fix + zoom + Swap decision | multi-branch merge + compile | 25-40 min | 20 min | 07:52-08:12 |
| 2026-12-25 | CONTRACT2 (Opus, read-only): gates contract | contract | 15-20 min | 8 min | 08:02-08:10 |
| 2026-12-25 | Gates PC writers CORE-DATA/CORE-LAYOUT/QML (Opus, cargo each) | parallel writers with cargo | 30-45 min | 27 min wall | 08:13-08:40 |
| 2026-12-25 | MERGE4 (Opus, cargo j3): 6 branches + leftovers | multi-branch merge + compile | 60-90 min | 29 min | 08:41-09:10 |
| 2026-12-25 | PC suites (app, qt_tools, QML) on gates2 | suites | ~10 min | 5 min | 09:11-09:16 |
| 2026-12-25 | CHIPS (Sonnet, cargo j3): chip short names | small fix with cargo | 10-20 min | 5 min | 09:17-09:22 |
| 2026-12-25 | Gates release + installer + post-build (no pictures) | release + post-build | ~30 min | 22 min | 09:22-09:44 |
| 2026-12-25 | Fix pass PC writers F-RUST/F-QML (Opus, cargo each) | parallel writers with cargo | 30-45 min | 22 min wall | 10:22-10:44 |
| 2026-12-25 | STUDY-NEXT (Opus, read-only): LG11-LG13 root causes | study | 20-30 min | 10 min | 10:40-10:50 |
| 2026-12-25 | CONTRACT3 (Opus, read-only): next batch contract | contract | 15 min | 9 min | 11:13-11:22 |
**Recheck 2026-12-25 (the rows above):** Opus writers with their own cargo folder: 20-43 min (median ~25) against 25-45 guesses; Opus merges with compile and fixes: 20-46 min (median 29) against 25-90 guesses, so quote 20-45 min; read-only Opus studies and contracts: 8-10 min against 10-30 guesses, so quote 8-12 min; warm release + installer: 3-5 min; post-build without pictures: 17-20 min; the box's Sonnet writers (no cargo): about 15-25 min per batch of three.
| 2026-12-25 | MERGE7: View pass merge (7 branches) + fixes + all suites (Rename split out) | merge | 40-60 min | 29 min | 13:21-13:50 |
| 2026-12-25 | SPEC-TAGS: clear ~660 stale not-built tags (Sonnet, docs) | docs pass | 10-15 min | 4 min | 13:56-14:00 |
| 2026-12-25 | BUILT-AUDIT: every not-built statement vs code (Opus, read-only) | study | 15-25 min | 9 min | 13:43-13:52 |
| 2026-12-25 | V-FIX: View build post-build faults (3 program, many test, tick wording) incl. 3 release rebuilds (Opus, j3) | agent fix | 30-40 min | 50 min | 14:14-15:04 |
| 2026-12-25 | SMALL3: 147 status words + 148 old-layout test + 149 dead FlowPlan fields (Sonnet, j3) | agent fix | 25-35 min | 10 min | 15:13-15:23 |
| 2026-12-25 | ZL-STUDY: zoom-out drawing + layout commands (Opus, read-only, code only) | study | 20-30 min | 9 min | 15:31-15:40 |
| 2026-12-25 | MERGE8: small3 + box/rename, 5 conflicts, all suites (Opus, j3) | merge | 30-45 min | 17 min | 15:37-15:54 |
| 2026-12-25 | gates5 (View build) warm release + installer, j3 | build | 3-5 min | 2 min | 13:51-13:53 |
| 2026-12-25 | gates5 post-build (no pictures) | test run | 17-20 min | 20 min | 13:53-14:13 |
| 2026-12-25 | gates5 install (backup step failed: execution policy; script fixed) | install | 1 min | <1 min | 14:35 |
| 2026-12-25 | box: gates4 post-build triage (15 tests, 2 program faults) | box agent fix | 20-40 min | ~30 min | ~13:25-~13:55 |
| 2026-12-25 | box: Dry Run pictures D1-D6 + two correction rounds | box pictures | 20-30 min | ~10 + 4 + 3 min | ~14:00-14:22 |
| 2026-12-25 | box: VM + box cleanup (~183 GB) | box cleanup | ~10 min | ~20 min | ~14:40-15:00 |
| 2026-12-25 | box: Rename + Save (two Sonnet writers, combine, VM release + behaviour tests) | box writers | 45-65 min | ~150 min (VM disk full held builds ~40 min) | 14:03-16:35 box clock |
| 2026-12-25 | box: layout pictures L1-L4 | box pictures | 20-30 min | ~15 min | ~15:45-16:00 |
| 2026-12-25 | box: idea pictures I1-I6 (+ the user's device photo) | box pictures | 25-35 min | ~15 min | ~16:05-16:20 |
| 2026-12-25 | gates7 (final) warm release + installer, j3 | build | 3-5 min | 3 min | 15:55-15:58 |
| 2026-12-25 | gates7 install (BACKUP OK first) | install | 1 min | <1 min | 15:59 |
| 2026-12-25 | gates7 post-build (no pictures) | test run | 17-20 min | 22 min | 15:58-16:20 |
| 2026-12-25 | lead: push to GitHub (rust-port fast-forward 2,675 commits + mem/tools) | push | 2-5 min | ~2 min | 16:14-16:16 |
| 2026-12-25 | lead: what's only on the PC/box (839 refs, 235 worktrees) | lead check | ~10 min | ~12 min | ~16:30-16:42 |
| 2026-12-25 | lead: worktree clean-up 205 + 8 removed, 16 branches deleted | lead cleanup | 10-15 min | ~12 min | ~16:45-17:00 |
