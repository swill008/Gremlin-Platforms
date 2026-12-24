# BINDING-FLOW Stage 1: end-of-stage runbook (lead, overnight)

When the box returns src\from-box-bf-stage1-c.bundle (checkpoint C, the C cleanup, job 65, batch 13 = wave 3):

1. Fetch: git -C E:/RustBuild/wt/act-stage2 fetch -f Z:/projects/program-plugins/src/from-box-bf-stage1-c.bundle +bf/stage1-c:bf/stage1-c
   Read findings\stage1-c-report.md: every batch's commit, the cleanup commits, failures left by owner.
2. Merge mem/tools INTO the result (the spec pass, records, plug fix live only there) in a worktree on E:, e.g.
   git worktree add -b bf/stage1-end E:/RustBuild/wt/bf-stage1-end bf/stage1-c; merge_branches.sh mem/tools.
   Then MAP's final pass (bf/map-w2 + CHECK-MAP-W2 + every report): merge bf/map-w2, flip a stage 1 tag to built ONLY
   with a recorded pass (W3-ADDENDUM-FINAL (a)); README counts; the full map check.
3. Checkpoint D (whole workspace): cargo check/clippy (4 lines, compile_check.sh's), fmt, every Rust test, the Python
   unit/parity_ui/behaviour suites (python test/run_tests.py --random-order on the PC, 6 parts ~7 min, or the box's VM),
   the QML runner, the guards (test_removed_names, test_flow_names, test_no_old_layout_fixtures, test_temporary_code at
   the J3 gate: TMP-1243 must be closed).
4. One release build (adapt /e/RustBuild/stage2-build.sh to the new worktree: cargo build --release ... in j3, then
   tools/deploy_batch.py), then postbuild.sh (window audit, open every window, parity_ui, behaviour, unit, the control API
   reference regeneration: tools/control_api_reference.py, picture compare against PICTURE-CHECKLIST.md at the user's
   size: pictures are scope, not pixels; any missing screen stops the install).
5. Installer (adapt /e/RustBuild/stage2-inst.sh: package_native.py, manifest check, build_installer.ps1). Version stays
   2.0.7 (no bump until the user says done). No push, no release.
6. Install on the user's PC (their answer 10 a):
   - back up the data folder first (copy the user's Gremlin Platforms data folder to E:\RustBuild\backup\<date-time>\, verify
     the copy's file count and size);
   - keep the previous installer (dist\ copy of 2.0.7's last Setup.exe) so the old version can be put back;
   - close the user's copy: gremlin-ctl program exit save; wait for gremlin_platforms.exe AND its Device Helper to end;
   - Start-Process -Wait Setup.exe /SILENT /LOG=...; wait for the log's "Installation process succeeded";
   - start it with explorer.exe on E:\RustBuild\tmp\gremlin-start-min.lnk (never from a Claude shell);
   - windows off the main OLED screen (DISPLAY6 or another side monitor).
7. The check-every-function loop (stage1-install-and-check-loop memory): through the gremlin MCP tools, open every window
   and run every function against the spec (page 16 stage 1 statements first, then each page's touched statements); list
   each fault (what, where, spec ref); fix (a fixer per fault group), rebuild, reinstall, repeat until clean.
8. Morning list for the user: claude/plans/2026-12-23-binding-flow-stage1-questions.md (answers, the overnight decisions,
   "Taken as recommended overnight"), what was installed, what was checked, faults found and fixed, anything left.

## Prepared 00:05 (scripts ready, nothing run)
- Build: bash /e/RustBuild/stage1-build.sh (from stage2-build.sh; worktree E:/RustBuild/wt/bf-stage1-end, j3, deploy to
  E:/RustBuild/stage1-deploy/app and /res).
- Post-build checks: bash /e/Claude/claude/s/386170182178/scratchpad/postbuild-s1.sh [--dry-run] (window audit, open
  every window, parity_ui, behaviour, unit, control API reference, picture compare; logs in scratchpad/postbuild-s1/).
- Installer: bash /e/RustBuild/stage1-inst.sh (package_native.py, manifest check, build_installer.ps1; pdb to
  E:/RustBuild/stage1-pdb).
- Backup: powershell -File E:/RustBuild/stage1-backup.ps1 (data folder C:/Users/Stacie/Gremlin Platforms, 340 MB, all
  chosen folders are inside it; copy + count/size check; refuses while the program runs).
- Previous installer kept: E:/RustBuild/backup/installers/Gremlin-Platforms-R2-2.0.7-Setup-act-stage2-2026-12-23.exe.
- The program is NOT running on the user's PC now (00:04), so the control API is off until it is started after the
  install (explorer.exe on E:/RustBuild/tmp/gremlin-start-min.lnk); check Options > General > Allow control from other
  programs is still on (configuration.json) before the check loop.
- Check plan: scratchpad/stage1/CHECK-EVERY-FUNCTION.md (CHECK-PLAN workflow wn84mnemk).
- 00:07: allow-other-programs is True in configuration.json (control API will be reachable once the program starts).
- about 00:15: the box does NOT merge map-w1 at batch 13. Step 2 here merges bf/map-w2 (which contains map-w1) into the result
  and resolves the 11 map hunks with stage1's tag repoints (CHECK-MAP-W2 should-fix 1; MAP-W2-FIX lists the right side per
  hunk; 08:399 S98 takes stage1's test name). 16-binding-flow.md was 1,472 lines: watch the 1,500 limit at the final pass.
- about 00:18 (lead decision, for the morning list): at the user's real first start of the new build, read the Update your
  files window back and press **Not Now**; the user's own files are NOT converted overnight (their choice in the morning;
  the backup exists either way). Every conversion check runs on a test copy.
- Before closing 2.0.7 for the install: start it (explorer.exe, the -min shortcut) only if needed for A0's two baselines
  (main window's smallest width, press latency) per CHECK-EVERY-FUNCTION.md A0; it is not running now.
- Check plan: CHECK-EVERY-FUNCTION.md, 840 lines, 25 groups + 46 critic checks; rules 11 (shared data on a test copy only)
  and 12 (outputs to F24 / vJoy 1 only before any Run).
- about 00:38: check fixtures ready in E:/RustBuild/tmp/check-stage1/ (README.md): FX-2 loop (+ literal variant, F24 only),
  FX-3 unknown kind, FX-4 make_big.py (reads gremlin_devices' answer; skips unplugged and vJoy rows), FX-5 shared Tempo
  OLD (expected "1 shared Tempo kept as 2 boxes", one box per place). Replace the placeholder device ids AND the device
  name "Stick" with DEV1's before use. F19.2 counts and the OSC feedback row still come from the backup test-copy home.
- Map merge trap (CHECK-MAP-W3 should-fix 3): the README Total line conflicts between mem/tools and bf/map-w2. Do NOT
  hand-add deltas: RECOUNT every page's S statements and open gaps from the merged tree with a script, and write those.
  (CHECK-MAP-W3's figure for the merged S total was 2314, from the two branches' deltas.) Move page 04 section 11's
  "MAP-W3: S109 test tags" note onto S109 at the merge.
- S/Q recount script: python E:/Claude/claude/s/386170182178/scratchpad/stage1/tools/count_s_q.py <repo> (unique S ids in section 8, Q in section 9, struck and lettered included). On mem/tools 2026-12-24 it gives Total S 2314, Q 183 (matches CHECK-MAP-W3's merged figure). Gaps still need the page-by-page rule (README FIX-README).
- 02:04: DOCS PREP started early on the PC: bf/docs-end (E:/RustBuild/wt/bf-docs-end) = the box's stage1-c at
  3c6f96331 + mem/tools (2a035dd94; one conflict, 08 S98) + bf/map-w2 (DOCS-END workflow w1yphrjx1 resolves 20 map hunks).
  Code merged cleanly (merge-tree showed only map conflicts). At the end: merge the box's FINAL bf/stage1-c INTO
  bf/docs-end (or the reverse) so only the box's later commits are new; then the final map pass for F1-F5 + batch 13.
- 02:11 compile check of bf/docs-end (box 3c6f96331 + mem/tools): fmt clean; 0 compile errors (no E codes); the only clippy
  findings are the 10 group lints that existed at 3c6f96331 and the box has fixed since (FORMS-A/B action_editor_backend.rs:250
  and simple_support.rs:161, macro_tag port, PAGEBACK test_world replace + steps.rs x2, ROWS-RUST's 4 complex types).
  The app qt line stopped at the ui lib's lints, so app itself is first linted at the box's C or at the end. Log:
  E:/RustBuild/tmp/docs-end-compile.log.
- 02:14 cargo check app + input tester (qt, all targets) on bf/docs-end: 0 errors, 1 known warning (page_world, fixed by PAGEBACK 2027a2066 on the box); check_result_for is gone (mem/tools 57da65ac7 merged). So mem/tools' code compiles against wave 2.
- AFTER THE INSTALL (user's answer on the box, 04:09): turn Windows Update back on in the build VM (paused to 2026-12-31 10:09 UTC + policy NoAutoUpdate=1; undo in the box's notes\decisions.md, 2026-12-24 04:09).
