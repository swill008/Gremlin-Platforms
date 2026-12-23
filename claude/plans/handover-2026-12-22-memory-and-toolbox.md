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

### Install and functional test
Not done. The install result is empty: no install of the new build on the user's PC was made, the backup folder E:\RustBuild\backup-2026-12-22-night was not used, and claude/audits/2026-12-22-night-functional-test.md does not exist. So 2.0.7 on the user's PC is still the Build now dev install of 08:18 (backup E:\RustBuild\backup-2026-12-22-devinstall). To-do 237 stays open because the smaller stacks are not in the installed build (they are in the deployed build and confirmed there).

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
