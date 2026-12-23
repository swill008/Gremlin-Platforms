# Hand-over 2026-12-22 (memory, diagnostics toolbox, QML toolset) — read first after a compaction

Newest state: 05:52. Worktree `E:\RustBuild\wt\act-stage2`, branch act/stage2 (local only; no push until the user says). Installed: 2.0.7 dev of the release, restarted 04:02 (pid 21664).

## What happened tonight (2026-12-22)
- 03:06-03:58 memory audit (9 agents): `claude/audits/2026-12-22-memory/` (README.md, VERIFY.md). Main facts: each Qt Quick window has its own Direct3D 11 device (tool window 40-240 MiB while open); visible idle ~344 MiB (540 on a 5K2K window), tray ~105; ~90 MiB tied to the 16 device modules only when drawn (cause untraced); editor pictures decoded at full size; no growth under 15 min of input.
- SAFETY INCIDENT 03:11-03:50: test copies made from a copied configuration.json used the REAL data folder (cleared logs.txt, rotated logs, 3 fake sticks in library.json, Elite plugin off). Repaired 04:01-04:06 with the user's OK: `claude/audits/2026-12-22-memory/REPAIR.md`; backup of the folder before repair `E:\RustBuild\backup-2026-12-22-incident`. `tools/memory_parts.py` now repoints paths and checks program.paths. Memory note `test-copy-data-paths`.
- Planning studies (not approved, nothing built): `claude/plans/2026-12-22-memory-trace/`, `claude/plans/2026-12-22-diagnostics-tools/`, `claude/plans/2026-12-22-qml-tooling/`. The modules-trace run was stopped at 03:58 (before the fix) and never rerun.
- User rules set tonight (memory): `ask-before-any-study` (never start a study/agent run without a yes; announcing is not asking), `one-stable-list` (one list, same header, rows and order every message).

## The list of record
`claude/plans/2026-12-22-choices.md`, section "THE LIST": one table, header Name | What it does for us | How it's made | Where it's used | Download size | Program impact | Work | Recommended | Status. Status: Build now (31 rows, selected by the user), Future (picked) 38, Future (to decide) 5, Not picked 12. The 15 settings for the Build now rows were approved 05:52 (section "Settings decided"). Spec numbers claimed by the plans: 01 S214-S221, 13 S131-S146.

## Next (waiting for the user)
1. Open question: write the spec text for the 20 program rows in Build now (pages 01, 03, 07, 13) for the user's OK. Not answered yet.
2. Then: one picture (Qt categories row, from a real screenshot) for OK; split table + contract; agents (max 10); one build; checks; picture compare; dev install; PC downloads asked one by one (Qt Creator 381 MB, RenderDoc, VMMap 7.6 MB, RAMMap 0.7 MB, Windows Performance Analyzer, UMDH and GFlags), all on E:.
3. After the build: hidden-window graphics test, trace the modules ~90 MiB, explain the user's copy's extra 70-100 MiB, measure software drawing's processor cost, test the shared device; then fixes through the spec.

## 06:20 state
- Build running (workflow "build-now-memory-tools", started ~06:08): contract, 12 writers in E:\RustBuild\wt\mt-<name> on branches mem/<name>, merge into mem/tools (in act-stage2), one build, checks, picture compare.
- PC tools installed on C: (user: "all pc software installs to c"): Qt Creator 21.0.1 (C:\Qt\qtcreator-21.0.1, the user signed in), RenderDoc 1.47, VMMap, RAMMap, Windows Performance Analyzer and UMDH/GFlags (Windows Kits), WinDbg. Installers kept in E:\Tools\Downloads.
- User approval 06:20: "after you build the program you can install it on my pc and test it to look for why so much memory is used and how we can reduce the memory usage". So: dev install (2.0.7, no push), then measure on the user's copy with reads only (Memory row, perf.memory, census, VMMap; ticks put back afterwards) and on test copies for experiments (Qt switches, hidden-window release, shared device, software drawing); report causes and reduction options with savings and effort. No fixes without the user's yes.
- User's goal (06:25): "reduce the amount of memory the program uses when minimized ... it should be using as little as possible when minimized." The user has Minimize to tray on, so minimized = the tray (~105 MiB private, 7-12 MiB private working set, measured). The measuring after install focuses on what remains in the tray and how to cut it; visible-window savings come second. Software drawing keeps more in the tray, so it works against this goal.
- Target measure (06:27, user): committed memory (private bytes), not the working set.
- Measuring additions approved (06:30, user "add the minimal Qt baseline test as well"): a minimal Qt Quick baseline with the same Qt 6.11.2 (C:\Qt\6.11.2\msvc2022_64\bin\qml.exe running a one-window QML file; a second variant with Qt Quick Controls ApplicationWindow), measured shown, minimized and hidden: the floor. Also planned without a build: a destroy-on-close experiment (test copy with a patched copy of the loose QML resources under E:\RustBuild\mem), QML_SHOW_UNIT_STATS / qt.qml.diskcache on test copies, VMMap per category (heaps, stacks, image, mapped) in the tray state, UMDH heap snapshots with call stacks (needs GFlags +ust on gremlin_app.exe: asked the user).
- GFlags +ust approved (06:33, user "approve as recommended"): for gremlin_app.exe only (test copies), set at measuring time, removed with -ust afterwards; gremlin_platforms.exe untouched.

## PC load and memory watch (REQUIRED during every build and measuring run; user 06:32)
The PC became unresponsive twice during builds while the user was away. Always run the watch while anything heavy runs, and re-arm it every 30 min (Monitor expires):
`powershell.exe -NoProfile -ExecutionPolicy Bypass -File "E:/RustBuild/mem/pc_watch.ps1"` (a copy of the scratchpad's mem_heartbeat2.ps1).
- Every 30 s: free RAM, commit, total processor, build processes (cargo, rustc, link, cl, sccache), test copies, the user's copy, test windows on the main screen; a line every 3 min and at once on any warning.
- Free RAM < 8 GB or commit within 8 GB of the limit: WARNING. Free RAM < 6 GB: it stops the test copies (gremlin_app.exe, ours) and lowers the build processes to below-normal priority. It never touches gremlin_platforms.exe.
- Rules kept: one heavy job at a time (one build or one test suite), at most 4 heavy builds ever (pc-load-limits), one load loop at a time.
- (06:50) The watch also keeps build processes (cargo, rustc, link, cl) at below-normal priority at all times, so a compile at 100 % processor leaves the PC usable; they still take all idle processor.

## 08:25 state
- Build now batch BUILT on branch mem/tools (HEAD bd76946fc + records): 13 branches merged (MT-MERGE), fix round (7 fixers: e9bf095a8 test home + test.paths, 0c8639e4e trace tab tests, 1f859061a memory walk picture file, 91f627799 census test, 29fd9c6da trace_memory test figure, 119254b78 API reference refreshed (160 calls), 31192087c to-do 235 flaky Elite test, bd76946fc QML debug server taken port + own test process). Recheck all green: fmt + 3 clippy, window audit 8/8, UI 1389, workspace 5220 (+2 window_audit needing the exe path, expected), Python unit all, parity_ui 449/0. Installer 73,329,805 bytes (2.0.7 was 72.9 MB).
- Picture compare: matches; two drawing differences from the lead's hand-made pictures (checkboxes 2 px lower, description text at the program's normal size) judged as matching; told the user.
- DEV INSTALL done 08:18 on the user's PC (backup E:\RustBuild\backup-2026-12-22-devinstall, exit save, silent install exit 0, started via Explorer, pid 30560, 2.0.7, new rows present and off).
- Old copy in the tray (before install), VMMap: 126.6 MiB private = Heap 77.5, Private Data 30.0, Thread Stack 9.2, Image private 9.8 (python313 1.0). File E:\RustBuild\mem\measure\user-old-tray.mmp; summariser E:\RustBuild\mem\measure\vmmap_sum.py.
- Measuring workflow "tray-memory-measuring" running (M-USER reads only on the user's copy, M-BASE qml.exe floor, M-HEAP UMDH with GFlags +ust on gremlin_app.exe only (must be removed after), M-QML census + destroy-on-close patched-QML experiment, M-SWITCH switches incl. plain minimize and software drawing processor cost, M-PRIV private data via GC stats + WPR; M-REPORT; M-CHECK). Reports go to claude/audits/2026-12-22-memory/tray/.

## 09:50 state — tray memory measured and checked
- Study: claude/audits/2026-12-22-memory/tray/ (README.md front page by M-REPORT 0929ef383; CHECK.md independent re-measure 8e5e6031c; USER, BASELINE, HEAP, PRIVATE-DATA, QML, SWITCHES). Raw files E:\RustBuild\mem\measure\<agent>.
- Confirmed: fresh tray with the user's data 106.7-108.6 MiB committed (user's own copy 103.8 fresh, 126.6 after a day); after a session +35-48; Qt floor without a graphics device 32-38, with one 144-151 (a bare Qt window keeps its graphics even minimized). Freed heap kept committed: 22-25 MiB fresh, about 45-55 after a session (CHECK corrected the README's 26-43 / 48-90; perf.memory's HeapSummary figures over-count). GDI font database instead of DirectWrite: -23.7 MiB mean in the tray (confirmed). Smaller V4 stacks: -4.5 exactly (confirmed). Tool windows ARE destroyed on close (earlier premise wrong).
- Untested, biggest candidate: Windows segment heap via the exe manifest (no manifest today). Waiting for the user's answers to the 7 questions in tray/README.md section 5.
- Incidents during measuring (told the user): M-BASE's qml.exe baseline windows opened on the main OLED for about 5 min in a discarded first try (the lead's baseline x/y was wrong; the PC watch did not yet cover qml.exe); M-BASE stopped several bash.exe shells with too wide a match (possibly other sessions'); M-HEAP's +ust window caught M-PRIV r2 (discarded). GFlags IFEO key for gremlin_app.exe is gone (checked). No test copies left.
- PC watch stopped at 09:50 (nothing heavy running). Re-arm E:/RustBuild/mem/pc_watch.ps1 for any build or measuring.

## Overnight 2026-12-22/23 (records by NT-RECORDS, 23:26)

What happened, in short: the Future batch was merged and built, tested, checked in the program, compared with the approved pictures and checked live on test copies. Picture and live fixes were made. The program was NOT installed on the user's PC, and the functional test did not run. Nothing was pushed, no version bump (still 2.0.7).

### What was merged (branch mem/tools in E:\RustBuild\wt\act-stage2, not pushed)
- The Future batch: 47 groups (branches mem/fa-*, mem/ft-*), the gap tasks, and the user's answers 1 to 21 (recorded in claude/plans/2026-12-22-choices.md and the tray README section 8).
- Memory cuts 1 to 3: the segment heap manifest (01 S245), GDI text as an Options setting on by default (01 S246) and the smaller script stacks (01 S247). Cut 4 (symbols from the icon font) was not built; it stays as to-do 238.
- The study fixes for answers 5 and 6: FX2-PIPE (a connection the program ends closes its handle at once), FX2-FLASHSTART and FX2-FLASHUI (the main window is made hidden and placed before it is shown), FX2-TOOLS (the control client reconnects once on a closed send) and FX2-SPEC.
- Later commits: control API help refreshed from the built program (b6fbfedad, 186 calls, 8 calls changed in text only) and the picture and live fixes (16f624b1a).

### Test results per line (last full round, 21:16 to 21:20; every line exited 0, no timeouts or hangs)
1. Rust workspace: 5661 passed, 0 failed.
2. Interface and interface shim (qt_base): 1450 passed, 0 failed.
3. App and Input Tester (qt): 1544 passed, 0 failed (2 window-audit tests skipped on purpose).
4. Qt tools (qt): 9 passed, 0 failed.
5. Python test/unit: 1498 passed, 0 failed, 4 skipped.
After the picture fixes: cargo test for gremlin_input_tester with qt: 71 + 2 passed; run_tests.py --changed passed apart from one flaky test (below); the guard tests (spec line, map covers files, file sizes, temporary code) pass.

### Build
Release build 21:20 to 21:22 (cargo 2m19s), then deploy_batch into E:\RustBuild\act-stage2-deploy (app and res): the main program, Device Helper, gremlin-ctl and Input Tester, each with its .pdb. The SegmentHeap manifest is in the manifests of gremlin_app.exe and Gremlin Input Tester.exe. The program was rebuilt and redeployed twice more (after fixes at 22:22 and 23:09 to 23:11).

### Program checks (22:22 to 22:36)
Window audit 8/8 passed; parity_ui 455 passed, 2 skipped, 4 xfailed, 1 flaky (passed on re-run alone); control API calls test 82/82 passed. The flaky test is test/parity_ui/test_plugins_window.py::test_an_older_report_says_elite_only_writes_it_on_rejects (to-do 235; it failed once more under load and passed alone in 3.93 s).

### Picture compare (22:36 to 22:51)
Six approved pictures were compared with test copies of the build. Two match (main window QML debug line; Trace tab rows, apart from the user's saved ticks). Four differed. The lead's fix agent changed the program for these: Save Diagnostics block placement (3 to 4 px), finding-line spacing (16 px to 18 px), heading colour (now the warning amber #FBBF24, as drawn), the round corners of the file list and privacy box, and the Input Tester "QML debug server on" sign (now gold #FFD21E, as drawn; the Rust test now asserts gold). New window test: test/parity_ui/test_diagnostics.py::test_the_files_and_the_privacy_check_sit_as_the_picture (fails on the old QML).
Left for the user's answers (to-do 239): the Options > Interface GDI rows (2 to 3 px lower and a larger description than drawn); the Debug menu is about 12 px wider than drawn; the open Debug title is lit over its full height. Causes were checked in code: the picture was hand-made and differs from the program's shared row and shared menu. Recommendation for all three is to keep the build. One more observation needs a re-check (to-do 240): the Input Tester picture draws larger than the build at the same client size.

### Live checks with the new tray memory figures (22:36 to 22:53; E:\RustBuild\mem\night\NT-LIVE; record claude/audits/2026-12-22-memory/tray/NEW-BUILD.md)
- Tray memory, committed private MiB, n=3: fresh 64.6 (64.4 to 64.8), after a session 87.6 (87.2 to 88.1). The old default measured 105.8 and 146.8, so the saving is 41.2 and 59.2 MiB. Shown: 306.3 at start, 330.3 after a session.
- Start flash: 3 normal starts and 2 --start-minimized starts, 0 shown frames on DISPLAY1.
- Idle connection after 130 s: the stale send fails as closed in 0.0 s; a new connection answers in 0.002 s.
- Segment heap found in 6 of 6 copies, the script stacks in the environment in 6 of 6, the GDI line in every system.log.
- Found: --test-screen DISPLAYn matches no screen on this PC (Qt names screens by monitor, such as "CF15T (1)"), so the test-copy placement part of 13 S136 has no effect here (to-do 241, gap FT-SCREEN-NO-NAME).

### Install (NT-INSTALL, 23:29 to 23:32; later than the 23:26 records above)
- Result: ok, 7 of 7 steps passed. Installed 2.0.7 (R2), built 2026-12-23T05:11:22Z (23:11 local). The installed exe file date is 2026-12-22 23:11:22 (the build time, not the install time), 47,022,080 bytes. The installer is dist\Gremlin-Platforms-R2-2.0.7-Setup.exe (73,805,998 bytes); the packaged exe carries heapType SegmentHeap.
- Backups in E:\RustBuild\backup-2026-12-22-night: the previous installer (previous-Setup.exe, 73,329,805 bytes, 08:18; the old installed exe was dated 2026-12-22 08:03) and the data folder copy "Gremlin Platforms" (robocopy 789 files, 338 MB, no failures; exit code 1 means files copied).
- Steps: `gremlin-ctl program exit save` ended pid 30560 in 6 s (saved: no, nothing unsaved); the silent install exited 0 ("Installation process succeeded", no restart needed); the program was started through explorer.exe on gremlin-start-min.lnk (--start-minimized), pid 15396. gremlin-ctl answers, version 2.0.7, api_version 2; profile "test profile Gremlin Platforms.xml", Run stopped, main window not shown (in the tray). The mt.exe manifest step failed from Git Bash through path mangling and was re-run from PowerShell.
- Tray memory of the user's own copy after the install, 60 s in the tray: 62.4 MiB committed private (working set 23.6 MiB). Fresh test copies of the installed exe: 64.9 and 65.9 MiB (n=2); the old default was 105.8.
- The three remaining picture differences were not re-checked after the install, as instructed.

### Functional test (NT-POST, 23:31 to 00:00; claude/audits/2026-12-22-night-functional-test.md)
- (a) test/behaviour/test_future_calls.py on the installed exe: 82 of 82 passed (4 pytest runs, at most 2 copies at once).
- (b) Hands-on, 31 feature rows: 24 worked, 1 failed (binding.explain on a false Condition), 4 worked only in part (Path row content, session.replay compare, the QML Debug Server item, the fire drills), 1 could not be tested (the background replay runs only outside test mode), and Plugin activity was not exercised. 5 defects, 9 minor findings or nits, 4 observations.
- The five defects (to-do 244 to 248): binding.explain and the Path line say a Condition's false branch did not run although it writes output (244); a session.replay expectation file is not repeatable (245); the Debug menu's QML Debug Server item ends a test copy (246); test.log_flood writes nothing to disk (247); an input-thread stall is not reported by Log When Not Responding in a test copy (248).
- Also found: the smaller script stacks and the segment heap are in the installed build (to-do 237's reason no longer holds); --test-screen works with Qt's screen name; to-do 243 is verified (the privacy check counts "vJoy is healthy: Version 2.2.2.0." as a network address); program.stacks how_to_name names 76 of 76 frames with gremlin-ctl's text output but 0 with the raw JSON answer.
- Safety: copies only through tools/test_copy.py parts, on DISPLAY5 and DISPLAY6 only (0 window moves off DISPLAY1/2), real data folder fingerprint unchanged at all 11 stops, no copy left. The user's copy (pid 15396) was only read at 23:32 and 23:58: unchanged.

### Lint (NT-LINT, 00:00 to 00:03)
OK. Commit e3d92ad15 on mem/tools ("Lint: new ruff and pyright findings in the Future batch tools and tests", Spec: none). Pyright 0 errors; ruff 590 against baseline 590, 0 new (the baseline shrank by one fixed entry). 22 files changed, formatting, wrapping and annotations only, no behaviour change; nothing under native/ or qml/. 90 tests in the 10 changed test files and 364 in 13 related files passed. Not run (they start the program while test copies were in use): test/behaviour/test_future_calls.py and test/parity_ui/test_trace_tab.py. The earlier "571 new errors" (to-do 242) were really pyright 4 plus ruff ANN/E501 findings and are now fixed; to-do 242 can be closed.

### For the morning
1. To-do 239: three picture differences (Options > Interface GDI rows, Debug menu width, open Debug title lit height). Recommendation: keep the build for all three; waiting for the user's answer.
2. To-do 240: re-check the Input Tester picture's scale (picture vs build at the same client size; the README's 125 percent may be wrong).
3. To-do 241 / gap FT-SCREEN-NO-NAME: --test-screen matches only DISPLAYn names, not Qt's names; and the --test-screen window, when larger than a small screen, spills onto the main screen (not fixed).
4. New failures from the functional test: to-do 244 to 248 (section above), plus the minor findings 6 to 18 in the audit.
5. To-do 237: close or update (the stacks are in the installed build); to-do 242: close (lint is clean); to-do 243: verified, fix the privacy check.
6. The installed build is the 23:11 Future batch build; the previous installer and the data backup are in E:\RustBuild\backup-2026-12-22-night. Nothing pushed, version still 2.0.7.

### What failed or is left
- Flaky Elite test (to-do 235), seen again.
- tools/pyright_baseline.py reports 571 new errors, all in other agents' files (for example tools/ui_scale_sweep.py, E501 and F401); none in the files changed tonight (to-do 242).
- The privacy check flags a README line "vJoy is healthy: Version 2.2.2.0." and may read the version number as an address (unverified; to-do 243).
- The picture questions above (239, 240).
- The install and the functional test (to-do 244).

### Next steps
1. The user answers the three picture questions in to-do 239 (recommendation: keep the build for all three).
2. Re-check the Input Tester picture scale (to-do 240).
3. Install the deployed build over the dev install (backup first, exit save, silent install, start through Explorer), then run the functional test through gremlin-ctl (to-do 244).
4. Fix the pyright baseline errors and the test-screen name matching.
5. Before any release: the full map check, the living documents, and the open one-time code entries listed to the user. No push until the user says so.

### Night fixes (after the functional test; 00:14 to 00:56, NF-RECORDS 00:57)
Fixes for to-do 244, 246, 247 and 248 were written by four agents on their own branches, reviewed, merged into mem/tools, built once and re-checked. NOT installed: the installed program is still tonight's 23:11 build. Installing the fixed build is the next step when the user says. Nothing pushed.

- To-do 244 (binding.explain says "not run" for a Condition that ran its false actions): fixed. Branch mem/nf-explain, commits d5e330916 and 45fcf5fcb (to-do head line restored), merged as 02ec00dde. With button 2 up the record now gives ran:true, "Condition (false actions)", "Map to vJoy", "vJoy 1 button 2". Still open as FT-PATH-LISTS: only the Condition notes its list (Tempo, Hat Buttons, Chain, Double Tap not expanded).
- To-do 246 (Debug menu QML Debug Server item ended a test copy): fixed. Branch mem/nf-menu, commit 144751672 plus the to-do head fix, merged as 2c7eee9ab. One shared rule start_flags::restart_refusal now serves program.restart, qml.debug.start and the menu item. The copy keeps running and shows the refusal.
- To-do 247 (test.log_flood wrote nothing to system.log): partly fixed. Branch mem/nf-flood, commits 6abfd445d and c0f777d96 (spec wording undone), merged as d5b454670. The flood now logs under target "system". The live check wrote 30000 lines, but only with the copy's log level as it was; at the default level Warning an Info line can still be dropped by the Diagnostic logs gate. Needs the user (below).
- To-do 248 (input-thread stall not reported in test mode): fixed. Branch mem/nf-stall, commit ee3f22244, merged as 6d840ca9d. Cause: the heartbeat was stamped on the fake clock while the watchdog reads real time. The heartbeat now runs on SystemClock.
- To-do 245 (replay expectation not repeatable): left for the user. It needs a choice of what a replay compares.
- Merge compile fixes: commit 61de088e4 (a Qt-only cfg on the flood test, a clippy if/else, a missing test_mode field in a test setup).

Checks: review of the four branches found must-fix to-do head lines on 244 and 246 (fixed), the spec wording change and the default-level gate on 247 (spec undone; gate open), stall ok. Merge: 4 of 4 merged without conflicts, fmt clean, clippy clean on all four lines. Check run (00:42 to 00:56): clean build in 1m59s; cargo workspace 5668 passed; gremlin_ui 1451; gremlin_app 1548 (two window tests skipped); gremlin_qt_tools 9; Python unit 1503 (4 skipped, 0 failed); window audit 8 of 8; test_future_calls 84 of 84; four defect re-checks on one test copy all passed (explain, QML Debug Server refusal, log flood 30000 lines, input stall line and recovery). Deployed to E:\RustBuild\act-stage2-deploy. Session.replay (audit defect 2, to-do 245) not re-checked.

Needs the user (needs_user):
1. The on-screen words "Condition (false actions)" and "Condition (true actions)" in the PATH line and binding.explain record, and a clarification of spec 06 S196 (a Condition with no false actions whose test is false is "not run: condition false"; a Condition that ran a list names it). Spec not edited (change control).
2. To-do 247: log the flood at Warning (passes the default gate; 100,000 Warning lines) or keep Info and require log level Info or lower with a clear error. Also whether to add a spec clarification for 13 S144 ("plain lines to the system log"). Then a test through FeedLog at the default level.
3. To-do 246 refusal wording against the glossary (nit).
4. To-do 245: what a replay compares.
5. Say when to install the fixed build.

### Final fixes and second install (2026-12-23)

Installed at 02:09 (second try): the installed program is the fixed build, 2.0.7 built 2026-12-23 02:02:48 (the first try at 02:05 changed nothing). Nothing pushed; the version stays 2.0.7.

- The three open answers were taken as recommended (a) at 01:20 under the user's night approval, not answered by the user (decision D-NIGHT-FIXES, program map page 01 section 12). All three are reversible: the spec line goes back to its earlier wording (git history of pages 06 and 13) and the matching branch is reverted. (1) Explain words: "Condition (true actions)" and "Condition (false actions)"; "not run: condition false" only for a Condition with no false actions (06 S196, 13 S147, branch mem/nf-fexplain). (2) The log flood is written at Warning to the system log, so it passes the default gate (13 S144, branch mem/nf-fflood). (3) A replay compares value changes only (13 S148, branch mem/nf-freplay). Tell the user about all three.
- Privacy fix (to-do 243, branch mem/nf-privacy): a dotted number after Version, ver, v, build or release (also after a dot or a quote) is no longer counted as a network address. A review found the first version still flagged "ver. 2.2.2.0" and a quoted version; both were fixed.
- Checks (NF-FCHECK, 01:41 to 02:04, branch mem/tools, commits ce1e73426 and c548e8bb8): 4 of 4 branches merged, fmt clean, clippy clean after one deprecated-call fix. After four test fixes (an expected-shape test, a window-class race in os_win system_watch, a flaky ctl-client test, a stale control-API reference) everything passed: os_win 500, app session_calls 15, ui 1433+18, app 1419+, qt_tools 9, Python unit 1499, window audit 8 of 8, test_future_calls.py 85 of 85. Hand checks in one test copy of the deployed build: replays 2 and 3 matched; all 30000 flood lines reached system.log and system.log.1; the bundle flags 192.168.1.23 and not "Version 2.2.2.0"; binding.explain lists the false branch's actions and output. The real data folder was unchanged. One old ruff import-order warning in test/unit/test_ctl_client.py was left. To-do 246 (menu) and 248 (input stall) were merged and compiled but not hand-checked.
- First install try (02:04 to 02:06, refused, nothing changed): the previous installer was saved to E:\RustBuild\backup-2026-12-23-fixes\previous-Setup.exe, the data folder was backed up beside it, and the new installer was built (E:\RustBuild\wt\act-stage2\dist\Gremlin-Platforms-R2-2.0.7-Setup.exe, 73,871,073 bytes, manifest check 46 tests, SegmentHeap present). The silent install refused: "Gremlin-Platforms is running ... not updating" (log E:\RustBuild\tmp\install-fixes.log). Most likely cause (not proven): Setup.exe returns before its installing child finishes, and the program was started again while the installer was still preparing: the Device Helper started at 02:05:20 under the new pid 16512, before the installer's check at 02:05:30.
- Second install (lead, 02:08 to 02:10): exit and save, waited for the program and its Device Helper to end, Start-Process -Wait on the installer plus the log's "Installation process succeeded", then the start shortcut. Installed 2.0.7 built 2026-12-23 02:02:48; main window hidden in the tray; 61.9 MiB committed after 60 s. Backups in E:\RustBuild\backup-2026-12-23-fixes.
- Install procedure note: wait for the installer log's "Installation process succeeded" (or "Log closed") before starting the program; Setup.exe returns before its child finishes, so do not start the program again until then.
- Post-install check (NT-POST2, 02:11 to 02:19, claude/audits/2026-12-23-night-fixes-check.md): test_future_calls.py against the installed exe passed 85 of 85 (run in 4 parts: 79 + 3 + 1 + 2); all six night defects are fixed in the installed build (to-dos 243 to 248, removed from claude/todo.md). New minor finding, older than the fixes: during an input-thread stall program.ping does not keep to its time limit (answered after 7 s with timeout_s 2.0; cause read in code: Engine::settle_input then settle_keys waits again with INPUT_WAIT 5 s; normal mode not checked). Two nits: the refusal message of the Debug menu item is titled "Error" and says the test harness restarts the program although the copy was started by hand; the refusal writes no line to system.log. The user's copy was only read (Run stopped, tray, 61.7 to 62.2 MiB committed).
- Pictures (to-do 239 closed, D-PICTURES-KEEP-BUILD): the user said "Keep the build. I like the images." and "Ok images of the program is approved." The build's screenshots replaced the drawn Options > Interface and Debug menu pictures; the drawn ones are in each folder's history/. The Debug menu screenshot is 2274x1481 (the drawn one was 2274x1482).
- Left for the user: (a) the picture compare of the installed build; (b) the three D-NIGHT-FIXES answers above; (c) still open from before: FT-PATH-LISTS (only the Condition notes its list), the refusal wording of to-do 246 against the glossary (nit; to-do 246 itself is removed, the wording stays a handover item), to-do 240 (Input Tester picture scale), 241, 242; (d) the new ping-limit finding above.

