# Rust port handover, 2026-12-12 06:55 (read this first after compaction)

Earlier handover: claude/plans/rust-port-handover-2026-12-11.md (worktree method, contracts, per-agent notes, timeline lines up to 06:43). Full status: claude/plans/rust-port.md "Progress (2026-12-12)" (stage table A-J, screen list) — update it at each commit batch.

## Where main is
- Branch rust-port, HEAD a6068f6a (batch 5l), main tree E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms. LAST PUSH 620d08ac (batch 3). Everything after is LOCAL: batches 4, 5a-5l, packaging, plans, stage J decisions. Do NOT push: user rule "CI once at the very end of the port"; no build/install per batch either — build, silent install, live test, then one push + one CI at the end.
- Stage H in main: screens 1-24 all (every page, Device Mapping Editor, all 28 action editors, Sensitivity window). Left: screen 25 (main window) and 26 (window plumbing), OSC's OscDeviceManagementModel + OscBulkCapture (wait for screen 25's Rust InputIdentifier).
- Stage I: tools/package_native.py full layout + check_folder + test_package_manifest.py merged; real build only at the end (verify windeployqt --dir on the Rust library, qt.conf, trim on real output, a PC without the VC++ runtime, fetch_python download). Qt6Charts.dll required (H25 links Qt Charts).
- Stage J: plan claude/plans/rust-port-stage-j.md; user decisions (all option a) in its "Decisions" 1-9 (TESTMODE, CRASH, PYSPEC, HANDOVER owner-by-owner facades, WINDOW-TESTS onto control API, TRAY Qt tray via ui_shim, PY-SOURCES frozen reference copy, SECOND-COPY as is, CRATES WinHTTP / mdns-sd / rodio / windows SpeechSynthesis) and page 01 s12 line. Contract: claude/plans/rust-port-j0-contract.md on branch fu21-j0 (e7e82cd4) — NOT yet merged into main; J1 agents branch from it.

## Agents running now (SendMessage ids)
| Agent | id | Copy / branch | Doing | Notes |
|---|---|---|---|---|
| MERGE-TOOLS | a036de0ca3cfda76e | main tree | merge fu20-h25tools (Tools 0b661a0f, WindowPlacement 2002f384) | leave staged; lead commits as batch 5m |
| H25-LISTENER | a04a07a1ee29399da | wt/listener fu21-listener (from 90bdb924) | InputListenerModel → Rust, plain maps; move Keyboard keyCodes + Search listener + ~12 tests | first agent on E:\RustBuild + sccache |
| H25 | a05cb0b09d00382c0 | wt/h25 fu20-h25 | Backend on Rust: BackendRules Cell/RefCell (59530245), model + facade built, converting ~25 tests; frozen Python Backend copy for the re-entrancy test; then (separate agent) wrap-point moves onto rust_objects.wrap/adopt | decisions: setCommandBridge keeps the two QJSValue functions; not the signal redesign |
| H26 | aa019cd429a1246a7 | wt/h26 fu20-h26 | window plumbing: done titles, memory_release, leave_text, tray_memory, window_trace (5e146354, 2dfef21e, 04359a9d); now: match Python on 2 error paths (tray 400 ms timer raise; Save Window State text after main window destroyed), then control_windows (byte-identical control API replies) | system_tray goes to its own agent later |
| J1-B | a0c1eb5282b779406 | wt/jB fu21-jB (from e7e82cd4) | stage J notice hub replacing gremlin.signal; facade | merges first in J1 |
| J1-F | a7852cc8b1433ded5 | wt/jF fu21-jF (from e7e82cd4) | stage J settings/History/logs facades, owner by owner | |
Pre-approved by the user: delete each finished running agent's C:\Users\Stacie\AppData\Local\Temp\<name>_t build folder when it finishes (h26_t, jF_t, jB_t; h25tools_t already deleted). The main tree keeps native/target.

## Branches ready, not yet in main
- fu21-j0 e7e82cd4 (J0 contract + skeletons; feature split qt_base/pyext/qt) — merge before J2; J1 branches are built on it.
- fu21-crates (approved crates: mdns-sd 0.22.1, rodio 0.23.0 minimal features, windows features Win32_Networking_WinHttp + Foundation + Media_SpeechSynthesis + Storage_Streams; cargo deny ok; native/licenses/mdns-sd.txt, rodio.txt) — groups C and I branch from it (or merge it into j0 first).
- fu20-labels (RACE-LABELS, paused nearly done), fu20-macroosc (paused) — load-test checks parked to the end-of-port pass.

## Queue (start as build slots free; cap ~6 heavy builds)
1. After MERGE-TOOLS: commit batch 5m; delete nothing in main tree.
2. When H25 finishes: merge fu20-h25 straight into main; run test_leaks (it fails on main since 1f5bef58: Device/DeviceListModel shells grow; H25's Rust Device models passed it). Then a wrap-point agent: move rust_ui.wrap (What's New, Update, Device Library, pane model), new_device_photo_maker, new_hardware_profile, rust_install.py:3178/3190 owner wrap onto rust_objects.wrap/adopt, one stale-wrapper/double-delete test each; then test/rust_*.py wrappers.
3. When H25's InputIdentifier is in main: OSC OscDeviceManagementModel + OscBulkCapture (contract in the 2026-12-11 handover H15 notes).
4. H25-LISTENER → merge straight into main.
5. H26 → merge; then system_tray agent (Opus).
6. Stage J1 remaining groups from fu21-j0 (+ fu21-crates for C and I): E stores, C runtime, I network, A shell, G OS jobs, H Qt pictures/windows (incl. H23-QT-PICTURES), T tests (window/journey tests onto control API), DOC (spec/map/Help); D Profile+Library after E merges. Merge order per contract: B, F, E, C, A, G, H, I, T, DOC. J1-B and J1-F merge into main when green (merge fu21-j0 first).
7. J2: the 31 screen backends — give each agent 4-5 related screens in one copy (fewer cold builds), not 8-per-wave single screens.
8. J3: parity gate (behaviour suite both programs, goldens, window tests via control API, live check), then the switch; reword 01 S100/S98a/S182 then.
9. End-of-port pass: the parked load checks (labels timer, Macro OSC app test, screen_saver::disabler 'status reader broke' under load, TEST-SIGNAL-RECEIVERS-GREW helper warnings), stage I real build, silent install, live test, push, one CI run, fix CI.

## Rules learned tonight (also in memory / scratchpad wt_rules.md)
- Heavy builds max ~6 at once; at most one CPU-load race agent and only when few builds run (2026-12-12 freeze). Memory: pc-load-limits.
- All agent build output on E:\RustBuild\<name> (CARGO_TARGET_DIR), never C: Temp (C: hit 5.7 GB). Memory: builds-on-e-drive.
- sccache 0.20.1 (GitHub release, sha256 ca500a01139e9af8d5f5a5e69b6a0dd941ed79ed3399a91cc35bba484fe732fa) at E:\Tools\sccache\sccache.exe; cache E:\RustBuild\sccache-cache; agents export RUSTC_WRAPPER, SCCACHE_DIR, SCCACHE_CACHE_SIZE=80G, CARGO_INCREMENTAL=0. Next: try caching MSVC C++ too (CC/CXX through sccache) on the next agent; make it the rule if it works and is faster.
- Speed rules (in wt_rules.md): merge finished branches straight into main one at a time (no pre-merge copy); after a fix re-run only affected tests, full list once before commit; load-test checks wait for the end.
- Drives: C: (CT1000P1, 1 TB NVMe), D: (Samsung 990 EVO Plus 4 TB NVMe), E: (Crucial P3 Plus 4 TB NVMe) — all SSD.
- Decisions I may take myself (internal design, no visible change) and did tonight: Backend Cell/RefCell; setCommandBridge faithful; InputListenerModel plain maps; OSC nested notices / per-role dataChanged; matching Python's error paths (deleted objects raise the same RuntimeError to excepthook); test helpers keep wrappers alive.
- Python bugs found by the port and fixed (all with section 10 lines): Keyboard first load; key with no actions lost at Save when no module file (Keyboard + Device Bindings, store had_file); OSC card throttle race (S176); Macro deleted while recording kept the highlight hold; plus Rust-side: large action ids (python_int_magnitude), NaN knot crossing, restored curve id, Device Bindings page load after the editor merge (Gremlin.ActionPlugins imports).

## Messages to the user
Status line first; split table (with Model column) when starting agents; numbered questions with option a recommended and effort; spell out acronyms; no artifacts; times only from claude/timings.md (log every agent's row).

## Update 06:58
- H26 finished (fu20-h26: 5e146354, 2dfef21e, 04359a9d, c3052d1f, 55966253): 6 of 7 window-plumbing modules on Rust/C++ incl. control_windows (byte-identical control API replies, 20 tests). Left: system_tray (own Opus agent). Remaining small differences: tray-timer RuntimeError logged without Python's traceback frames (slot_overflow precedent); pressed item deleted before its queued click assumes type QQuickItem in the message (unmeasured); window.open still finds Backend through QQmlEngine in Python. h26_t build folder deleted (pre-approved). Merge fu20-h26 straight into main after MERGE-TOOLS (map lines: 13 s2 remove control_windows.py + add windows.rs, frozen_control_windows.py, cw_* functions, register_window_api_calls/window_call_*/WindowError; 01 frozen_tray_memory.py, frozen_memory_release.py, plus H26's earlier page 01 lines).
- 07:02 H26-TRAY started (id abb6269631fd9c56e, wt/tray fu21-tray from 55966253; E:\RustBuild\tray; also trials sccache for C++ via CC/CXX).
- 07:05 batch 5m committed locally 6912ca47 (Tools + WindowPlacement; this handover file committed). MERGE-H26 (id a1e2113d44e6e282a) merging fu20-h26 into main (staged; lead commits as 5n).
- 07:08 build-jobs cap (CARGO_BUILD_JOBS=3) was added then REMOVED at the user's request (user: "I do not want you to do that"); builds use cargo's default (all threads).
- 07:10 J1-B (fu21-jB 3ae3e594) decisions: Queued notices posted before unsubscribe still delivered (match PySide); contract text in rust-port-j0-contract.md must be updated by the lead when fu21-j0 merges (section on notice hub rules: 'removed before its queued notice runs is not called' -> 'a Queued notice posted before the unsubscribe still runs, as PySide does'); J1-B wires attach_hub()/notice_close(); test_owner_notices_viewers 3/24 fails on the J0 base - J1-B checks main.
- 07:15 user: builds keep full threads (no job cap, no priority change); load is limited by the number of building agents (~6) and load-test agents wait for the end.
- 07:20 next map pass: page 01 gained gap WINDOW-PLUMBING-SMALL-DIFFERENCES (README gap count not bumped); page 01/09 test-list lines still name old owners in places.
- 07:22 batch 5n committed locally 284de8ef (window plumbing 6/7). MERGE-J0 (id a32722f19344868fb) merging fu21-j0 + fu21-crates into main and updating the contract's queued-notice rule. After it: start J1 groups from main (not from e7e82cd4).
- 07:30 J1-F decisions: keep deferred_write in Python; RustConfig per Configuration in hybrid; Python quirks kept (same object = change). History -> separate agent (J1-F2) when a slot frees. Check on main: test_batch2_b5a_screens (_pane_shadow), test_cant_send_all (xbox initial property) — failed in J1-F's run on the J0 base.
- 07:35 batch 5o committed locally b2e021e2 (J0 contract + crates in main). J1-E (id ab861f930eabde1b0, wt/jE fu21-jE from b2e021e2) started: OSC file, Logical Device file, module store facades. MERGE-J0 done (id a32722f19344868fb).

## Snapshot 07:45 (for compaction; supersedes the "Agents running now" table above)
Main: rust-port HEAD b2e021e2 (batch 5o), all local since 620d08ac; do not push until the end of the port.
Commits tonight after 5l: 5m 6912ca47 (Tools + WindowPlacement), 5n 284de8ef (window plumbing 6/7), 5o b2e021e2 (J0 contract + crates; qt_base/pyext/qt split; proc_tree fix).
In main now: stage H screens 1-24 complete; screen 25 parts Tools + WindowPlacement; screen 26 six of seven parts (system_tray left); stage I packaging script; stage J contract + libraries.

Running agents (SendMessage ids):
| Agent | id | Copy | State |
|---|---|---|---|
| H25 | a05cb0b09d00382c0 | wt/h25 fu20-h25 | Backend on Rust + facade; 37 test files converted, none dropped; frozen Backend re-entrancy test passes; final 126-file triage ~100 done; then pyright/clippy/map (02, 14) and commit; then merge straight into main; run test_leaks after merge (fails on main since 1f5bef58, RUST-TEST-LEAKS-DEVICE-SHELLS) |
| H25-LISTENER | a04a07a1ee29399da | wt/listener fu21-listener | InputListenerModel → Rust plain maps; Keyboard keyCodes + Search listener + ~12 tests |
| H26-TRAY | abb6269631fd9c56e | wt/tray fu21-tray | system_tray on Rust/C++; trialling sccache for C++ (CC/CXX) |
| J1-B | a0c1eb5282b779406 | wt/jB fu21-jB (from e7e82cd4) | notice hub done (3ae3e594); now: queued notices posted before unsubscribe still run (match PySide), wire attach_hub() after rust_ui.load() + notice_close() at quit with a live test, bare-disconnect guard, check test_owner_notices_viewers 3/24 on main |
| J1-F | a7852cc8b1433ded5 | wt/jF fu21-jF (from e7e82cd4) | settings owner done; now activity log logs.txt (CRLF), then system/user/event.log and trace.log; History goes to a separate agent |
| J1-E | ab861f930eabde1b0 | wt/jE fu21-jE (from b2e021e2) | OSC file, Logical Device file, module store facades (closes RUST-OSC-FILE-WRITERS) |
C: Temp build folders still to delete when their agent finishes (user pre-approved): jB_t, jF_t. New agents build on E:\RustBuild\<name>.

Next to start (as slots free, ~6 heavy builds max; user: builds keep full threads, no job cap, no priority change):
1. J1-F2: History facade (gremlin/history.py → core::history; ~45 test files poke internals; ~20 host callbacks).
2. Wrap-point moves onto rust_objects.wrap/adopt (after H25 merges): rust_ui.wrap users, new_device_photo_maker, new_hardware_profile, rust_install owner wrap; one stale-wrapper/double-delete test each; then test/rust_*.py wrappers.
3. OSC OscDeviceManagementModel + OscBulkCapture (after H25's InputIdentifier is in main).
4. J1 groups C (runtime; sound + speech), I (network; WinHTTP updater, mdns-sd), A (shell; crash dump D-RUST-J-CRASH; qt.log), G (OS jobs; second-copy check as is), H (Qt pictures H23-QT-PICTURES + windows), T (window/journey tests onto control API), DOC (spec/map/Help); then D (Profile + Library) after E merges. Merge order B, F, E, C, A, G, H, I, T, DOC.
5. J2 screen backends: 4-5 related screens per agent.
6. J3 parity gate + switch; reword 01 S100, S98a, S182.
7. End of port: parked checks (labels timer wt/labels, Macro OSC app test wt/macroosc, screen_saver::disabler under load, TEST-SIGNAL-RECEIVERS-GREW, test_batch2_b5a_screens _pane_shadow, test_cant_send_all xbox, page 01 README gap count), stage I build, silent install, live test, push, one CI, fix CI.

Speed results so far: direct merges 8-19 min (were 33-73 min with pre-merge copies); sccache at 40% hits (C++ 44%, Rust 7% while filling).
User asked tonight: full status (given), why screen-by-screen (explained; carry on), speed-ups (sccache approved; direct merges, targeted re-runs, parked load checks), disk (cleaned; E:), build threads (leave as is).
- 07:50 J1-B done (fu21-jB: 3ae3e594, 4561c379, 6f15f49d, acde3d14): merge straight into main next (first of J1). jB_t deleted. FIX-VIEWER2 (main tree) fixing the 5e regression: install_viewer at hardware_profile import -> double model reset on logicalDeviceModified (test_owner_notices_viewers 3/24); plus a generic install-twice test over _DEFAULT_ORDER.
- 07:55 J1-F2 History facade started (id a78653f78700c2aa6, wt/jF2 fu21-jF2 from 4cb9187a, Opus). FIX-VIEWER2 id a5ffae8339294b2a2 (main tree).
- MODEL RULE (user 2026-12-12, "so it doesn't happen again"): every Agent call passes `model` explicitly. Leaving it out inherits Opus; that is how 5 contract-work agents (LISTENER, TRAY, J1-E, J1-F, FIX-VIEWER2) ran on Opus. Sonnet for facades, screen ports, merges, known-cause fixes, map passes from a list (Haiku if purely mechanical); Opus only for new design, races/threads, root-cause hunts. Running agents were left to finish (user: "just let them finish").
- Clock correction: handover lines labelled 07:30-07:55 were written with wrong clock labels; real starts from task files: J1-F 06:16, LISTENER 06:37, TRAY 06:44, J1-E 07:13, J1-F2 and FIX-VIEWER2 07:22.
- 07:27 H25-LISTENER done (fu21-listener f52161f1, from 90bdb924): merge into main after J1-B. Follow-up (Python bug exposed, fix test-first in both): listener currentInput label shows one U+FFFF per input and stale text on reopen.
- 07:30 J1-F stopped after owners 1-2 (fu21-jF 85abec2b settings, b7786697 logs.txt). Waiting on a ruling: system/user/event.log need a Rust rotating writer + Python handler subclass; touches configure_logger (group A's file) and test_final_01.py:422 (asserts type(event) is logging.FileHandler). trace.log (1586-line trace.py) not started: own agent after the ruling. jF_t (C: Temp) to delete once J1-F's background work ends.
- 07:30 H25 done (fu20-h25 e61cd73a; test_leaks green on its tree): merge into main after J1-B and listener (MERGE-JB, Sonnet, main tree, merges one at a time, lead commits each). After the H25 merge, run on main: action_matrix/test_matrix_misc.py (34 failed on H25's tree) and test_batch2_b5a_screens. Route H25's _edit_lock_owner() one-liner in rust_install.py to the wrap-point agent. Qt Charts now linked: check the packaging lists.
- 07:30 started (all with model passed explicitly): MERGE-JB (Sonnet, main tree), J1-G OS jobs (Sonnet, wt/jG fu21-jG from 4cb9187a, E:\RustBuild\jG), J1-I network (Sonnet, wt/jI fu21-jI, E:\RustBuild\jI).
- 07:33 USER APPROVED (q: J1-F logs) option a: J1-F (Opus, resumed) moves system/user/event.log to a Rust rotating writer + Python handler subclasses; may edit joystick_gremlin.py configure_logger (tell group A) and test_final_01.py:417/422 (check behaviour, not class). trace.log -> new Sonnet agent AFTER J1-F's writer lands (reuse it).
- 07:35 H26-TRAY done (fu21-tray e01a79b4): stage H screen 26 complete (7/7). Merge queue for MERGE-JB: J1-B, listener, H25, tray (page 01 map lines in its report: add system_tray.cpp, system_tray_python.rs, gremlin_ui_system_tray.h, window_plumbing/tray.rs, frozen_system_tray.py; remove gremlin/ui/system_tray.py; owner SystemTray + rust_install._SystemTrayBackend; entry new_system_tray/release_system_tray; test list). Differences kept: tray-icon warning without stack frames; ctypes OSError path gone (test_os_error_warns dropped); WM_COMMAND wParam > 2^31 masked (never sent). sccache: do NOT set CC/CXX (breaks cc-rs); RUSTC_WRAPPER alone already caches C++ (2537 hits).
