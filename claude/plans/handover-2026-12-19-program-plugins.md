# Handover: program plugins (2026-12-19, updated 18:45)

## State
- Step 1 is BUILT on branch `plugins/base` (worktree `E:\RustBuild\wt\plg-merge`), cut from rust-port after the Library configurations merge. Local only: not merged into rust-port, not pushed, not installed. Built and deployed to `E:\RustBuild\plg-deploy` (app + res) for tests only.
- Approved by the user 2026-12-19: the spec ("approve as recommended", SPEC.md part D all a) and "go ahead without it" (the Map to vJoy editor without a picture). Earlier answers: 2a (the plugin ticks the vJoy output and says so), 1b (Map to vJoy presses a hat direction from a button) and "include the half axis command too".
- Afternoon of 2026-12-19 (user back):
  - "1, ok": the Elite command table is made from EliteIntel's ActionCatalog.json (422 commands in 35 groups; data from ED:Bindings, MIT, `licenses/edbindings.txt`). PLG-CATALOGUE closed. Commit fc255c2d9.
  - "2, ok": `plugins/` added to rule 5 of `.claude/CLAUDE.md`. Same commit.
  - Wording: a plugin is **enabled** / **disabled** (D-PLUGINS-ENABLE-WORD; "ok, thats approved"): buttons Enable / Disable, the question "Enable “<name>”?" with the button Enable, the program's messages and History ("Plugin <name> enabled"). The state shown stays On / Off (lead's small decision). Changed in QML, Help, the guide, the release notes draft, the glossary, page 15, decisions, and four Rust messages (so a rebuild).
- Spec: `claude/program-map/15-plugins.md` (S1-S21 built, S22-S27 step 2 not built), 05 S185-S186, 06 S195; decisions D-PROGRAM-PLUGINS, D-VJOY-BUTTON-HAT-AXIS, D-PLUGINS-ENABLE-WORD.
- Plan papers in `claude/plans/2026-12-19-program-plugins/`: DESIGN.md, SPEC.md, CONTRACT.md (the build contract), code/ (the code study), STUDY.md, drawings/.
- The planning session's chat: `C:\Users\Stacie\.claude\projects\E--Users-Stacie-Documents-GitHub-Gremlin-Platforms\ce70103a-1e4a-458f-b691-db19965c6cfa.jsonl`.

## Checks done (2026-12-19)
- Morning, whole step 1: Rust fmt, clippy -D warnings, every crate's tests: all pass. Python lint (no new errors in this batch's files; the 20 in `test/unit/test_library_window_pages.py` were already on rust-port), 1852 unit and QML tests pass. Window audit pass; all window tests (190) pass, 4 xfail as before.
- Look: screenshots of the Plugins window, the turn-on question and the Elite window (1400x900) against drawings 1-4: match, except the question's look (PLG-TURN-ON-LOOK).
- Afternoon: Elite plugin tests (25) and plugins window tests (10) pass with the new table. After the Enable wording change: rebuilt and redeployed; plugins and Help window tests 26, core plugin tests 43, app plugin tests 12, guard tests 11 pass; fmt clean; no new lint errors.

## Waiting for the user
1. Trying it (the test copy is `E:\RustBuild\plg-deploy\app`), then the merge into rust-port and the install (no install without the user's word).
2. The in-game checks before step 2 (PLG-INGAME).

The Enable question keeps the program's usual question box (user, 2026-12-19: "keep the usual question box"; PLG-TURN-ON-LOOK closed). The user is trying the test copy (`E:\RustBuild\plg-deploy\Start-Gremlin-plugins-test.cmd`, which sets GREMLIN_RESOURCE_DIR to `plg-deploy\res`).

## Open gaps (page 15 section 10)
PLG-INGAME, PLG-STEP2, PLG-HELPTXT, PLG-AREA-GUESS, PLG-MODE; note PLG-GEN-BRIDGE. Window test W15 in `claude/plans/rust-port-window-tests.md` (no API call for a plugin call from outside its window).

## Clean-up after the merge
Agent worktrees `E:\RustBuild\wt\plg-*` (ffi, core, host, qml, elite, eliteui, example, vjoy, link, docs, fix, e2e) and their `plg/*` branches; `plg-merge` once merged; the `E:\RustBuild\wt\plugins-study` worktree and `plan/program-plugins` (already merged into rust-port); the download folder `E:\RustBuild\dl-eliteintel`.

## Evening 2026-12-19: gripes 1-11, step 2 and Rebind in Elite built and INSTALLED
- The user tried step 1 and made a gripe list (`claude/audits/2026-12-19-plugins-gripes/README.md`, 11 items, all answered), asked for research (detection, wording, how tools write Elite's keybinds: `research/`), then "do all of the plan" with Elite key editing ("as long as you have a backup its fine").
- Plan: `claude/plans/2026-12-19-program-plugins/gripes/` (studies, ANSWERS.md, CONTRACT.md, pictures/). Spec: page 15 S1-S29 (S28 Rebind in Elite, S29 menus and the press popup), 01 S209 (Search rows carry neutral plugin facts); decisions D-PLUGINS-GRIPES-1, D-PLUGINS-STEP2-MAIN-WINDOW, D-PLUGINS-WRITE-OWN-FILE.
- Built by 14 agents (13 branches g/*, merged into plugins/base) plus lead fixes. Checks: every Rust test, fmt, clippy over every crate; Python 1,852; window tests 192 (4 xfail as before; the 5 plugin window failures were test reads, fixed in 8d12f854c).
- INSTALLED on the user's PC at 18:43 on the user's word ("when done, install it on my pc so I can test it. close my gremlin first."): installer E:\RustBuild\plg-deploy2\Gremlin-Platforms-R2-2.0.6-Setup.exe (version kept 2.0.6), data backup E:\RustBuild\backup-2026-12-19-plugins (775 files). Not merged into rust-port, not pushed.
- Waiting for the user: the in-game test (PLG-INGAME: Rebind and Make Active write Elite's files after a backup; stick names PLG-STICK-NAMES; whether Elite rewrites the file PLG-ELITE-REWRITE; button numbers from 1, mouse 4/5); then the merge into rust-port.
- Clean-up later: worktrees E:\RustBuild\wt\g-* and plg-*, their branches, E:\RustBuild\plg-deploy (old test copy), E:\RustBuild\dl-eliteintel.

## 2026-12-19 20:12: gripe list 2 (16 items) built and INSTALLED
- Gripe list 2: claude/audits/2026-12-19-plugins-gripes-2/README.md; plan and contract: claude/plans/2026-12-19-program-plugins/gripes2/. Built by 8 agents (+ W1 fixes: two real bugs, Hardware section empty until the folder was set, Not bound counted everything), merged on plugins/base.
- Checks: Rust all pass (app 827), clippy/fmt clean, Python 1,852, plugin window tests 24/24; the full window suite's last run was still going at the install (the user said "go ahead and install it"); the 3 non-plugin failures of the run before were load timing (W2: they pass alone and together).
- Installed 20:12 on the user's word ("install when finished", then "go ahead and install it"): installer E:\RustBuild\plg-deploy2\Gremlin-Platforms-R2-2.0.6-Setup-g2.exe; data backup E:\RustBuild\backup-2026-12-19-plugins2.
- Next: control API batch 1 (claude/plans/2026-12-19-control-api/CONTRACT-1.md; 10 agents a/c1..c10 running), then batch 2 (Tier 2). Open: whether plugin notices count in Health's red number (built: no; one switch); Plugins window "Where it is" needs a scroll at the default size (fits at the user's size, to check).

## 2026-12-19 20:50 HANDOVER (compaction): control API batch 1 testing, batch 2 building
User decisions in force: install ONCE after the last batch (batch 2) is finished and tested ("wait until the end of the last batch"); then back up the data folder, close Gremlin, silent install, start via Explorer. No merge into rust-port, no push. Questions always in ascending order. Status line + 3-minute status updates while work runs.

### Where things are
- Main branch for this work: `plugins/base` in E:\RustBuild\wt\plg-merge. Gripe list 2 is installed (20:12). Control API batch 1 (CONTRACT-1, 10 agents c1-c10) is MERGED into plugins/base, plus FIX1 (954a73648: clippy, info_calls test set-up, actions.types bug) and the spec-tag fixes (a542e883b, 7a1c210cd).
- Batch 1 checks so far: Python 1,914 pass; Rust: shell 116 + test_mode 158 pass after FIX1; clippy/fmt clean after FIX1. Running at handover: (a) full window suite on a fresh build (lead background task; output E:\RustBuild\tmp\api-wtest.txt; started ~20:46); (b) FIX2 agent (plugins/base, in progress): wait.until spec S63 aligned to the code (what = a read call + field/equals...) and gremlin-ctl `wait until` words rewritten; window.screenshot CallSpec gains `item`/`margin`; gremlin_ctl test `json_mode_writes_the_error_as_json_too` (help_vs_python.rs:228). Not yet run after FIX1/FIX2: a full Rust run (bash /e/RustBuild/plg-run2.sh).
- Batch 2 (CONTRACT-2, answers "all as recommended" in PROPOSAL.md): integration worktree E:\RustBuild\wt\b-merge (branch b/merge, from plugins/base at 9ea…/after FIX1) with b/d2 (options+Help), b/d4 (packs+Library), b/d6 (Logical/Xbox reads), b/d7 (MCP tools; batch 1 MCP args fixed), b/d8 (spec S85-S113, D-CONTROL-API-2), b/d9 (26 end-to-end tests) merged. An early compile runs there in the spare target dir E:\RustBuild\j3b (CARGO_TARGET_DIR=E:/RustBuild/j3b; output E:\RustBuild\tmp\b2-compile.txt). Still building at handover: D1 diag (b-d1), D3 devices (b-d3, reset onto FIX1 tree), D5 profile parts (b-d5, reset onto FIX1 tree; told to add D4's undo scope `pack` lines and clear the journal after a confirmed import).
- Next steps: merge b/d1, b/d3, b/d5 into b-merge (expect one-line conflicts in shell/mod.rs and program.rs registration — keep all); compile in j3b; fix; then merge b/merge into plugins/base once batch 1's window run is done and FIX2 merged; full Rust run + Python + window suite; fill batch 2 test tags on page 13 (`rs:` form, real test names; S85-S113 say "(test tags filled at the merge)"); recheck D7's batch 2 MCP argument names against the real CallSpecs (list in D7's report: trace.set args, perf.latency, support.bundle, scripts.set, modes.*, calibration.*, device.*); then installer (bash /e/RustBuild/plg-inst.sh), backup, install, start; update handover, to-do 205, timings.
- Open items to tell the user: Plugins window "Where it is" needs scrolling at the default size (fits at the user's size); program.exit uses a direct exit so the main window position isn't saved and tool windows with unsaved edits aren't asked (gap on page 13); window animations: Qt popup/scroll-bar transitions not switched off in test mode; three safety details C10 added beyond the answers (bindings.set treat_as needs confirm; window.close_all test mode only; history.restore outside_ok/discard) — not yet raised with the user.
- Worktrees to clean up after everything is merged: E:\RustBuild\wt\{g-*, h-*, a-c*, b-d*, b-merge, plg-*} and their branches; E:\RustBuild\plg-deploy (old copy); backups E:\RustBuild\backup-2026-12-19-plugins{,2}.

### 20:55 user answers (all as recommended) + overnight plan
Answers 1a-7a recorded in claude/plans/2026-12-19-control-api/PROPOSAL.md. User: "install when finished, ensure all living doucments are updated when finsihed" — install overnight WITHOUT asking once every suite passes (backup, close Gremlin, silent install, start via Explorer), then a written report. Agents E1 (Plugins window default size), E2 (program.exit save position / busy unless discard), E3 (Qt animations off in test mode) working on plugins/base. After batch 2 merges and all suites pass: living-documents sweep (program map counts and pages, Help vs program, README, AGENTS.md, plan/audit indexes, to-do 205, timings, handover, memory) BEFORE the install.
