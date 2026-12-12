# Rust port handover, 2026-12-11 19:00

> 2026-12-12 06:55: continued in claude/plans/rust-port-handover-2026-12-12-b.md (read that first).

Written by the lead before a context compaction. Read this first when resuming.

## Where the repo is

- Branch `rust-port`. Pushed: `5297a58f` (batch 2), after `48400c11` and `2637c3c7` (CI Qt fixes: qt_fetch skips
  missing add-ons; unpacks into `<out>/<version>/<compiler>`).
- CI on 5297a58f: Rust job green (first time past the Qt step). Python job: 2 failures, both handled in batch 3:
  `test_raw_input_listeners` (guard now allows `gremlin/ui/rust_install.py` for Calibration's raw axes, test edited)
  and `test_ssm_replug::test_second_try_switches_it_on` (agent CI-REPLUG investigating: flake or bug).
- **Batch 3 is uncommitted in the main tree** (~270 changed files): `git reset --soft origin/rust-port` was done so
  `run_tests.py --changed` sees everything. Commit it as ONE batch commit when the checkpoint passes.
- Do NOT commit `tools/scan_selftest.py` or `tools/monitor_keep_off_test.log` (untracked, user's).
- `E:\lct` (1.7 GB cargo build cache left by LIVE-CHECK): the safety check blocked deleting it; the user was asked
  to run `Remove-Item -Recurse -Force E:\lct`.
- Live probes the LIVE-CHECK agent wrote were moved out of the repo to
  `C:\Users\Stacie\AppData\Local\Temp\claude\906eff5ad66bc77c\92da7f9b-4d46-40ac-95ec-690942d95479\scratchpad\live\probes\`.

## How parallel work runs (worktrees)

- Agents work in git worktrees under `...\scratchpad\wt\<name>` on branches `fu*-<name>`, made from snapshot
  commits of the main tree (`GIT_INDEX_FILE` temp index + `git add -A` + `write-tree` + `commit-tree`; never touches
  the real index or branch). Rules for them: `...\scratchpad\wt_rules.md`, `rust_rules.md`, `py_rules.md`.
- To bring an agent's work in: commit in its worktree (`git add -A -- . ':!gremlin/gremlin_ui.pyd'` then commit;
  check the commit actually happened), then in the main tree `git diff --binary <branch>~1 <branch> -- <paths> > p`
  and `git apply --3way p`. **Check the branch tip is the agent's commit, not the snapshot**, or the patch is the
  whole snapshot (happened once with H7; git refused it, nothing changed). Testdata compared byte for byte must be
  copied from the worktree (line endings) and listed in `.gitattributes` with `-text`.
- After merging UI-crate work, rebuild `gremlin/gremlin_ui.pyd` (`poetry run python tools/build_ui.py`, with
  `export PATH="$HOME/.cargo/bin:$PATH"`) before any Python test; a stale .pyd makes every off-screen test fail.
- The 3-minute cron (ce70b2bd) asks for parallel-work checks; keep ~7-10 agents.

## Agents running at 19:00

| Agent | Where | Job |
|---|---|---|
| SWAP-SCRIPTS | main tree | User-approved (Q10 a, D-10-SWAP-SCRIPT-REFS, spec 10 S27 already updated): Swap's warnings list script variables, Python + Rust (`core::health::device_references`), tests |
| CI-REPLUG | main tree | DONE: real Python bug — `Journal.load()` set a journal aside as `.bad` on a transient Windows PermissionError during the swap; now retried (`_read`), new failing-first test; Spec 12 S22. pyright_baseline still to re-run |
| RACE-F01 (Opus) | main tree | `test_final_01::test_s3_s78_s81_restart...` failed once in the full run: control_api.attach_ui reached the window before its Backend existed — possible start-up race |
| W-MAP31 | main tree | Map pass for GAP-SSM, CONFIGFLAGS fix, APP-INPUT, GAP-LIBHIST, GAP-EDIT, LINT-PKG (+ macro_osc path) |
| H8 | wt\h8 (fu11-h8) | Screen 8: Drivers window + driver prompt on the Rust UI backend |
| APP-OSC | wt\apposc (fu13-apposc) | OSC host in the app, action_state clear/read, macro delay from settings |
| GAP-EDIT (follow-up) | wt\gapedit (fu10-gapedit) | rollback exactness, orphaned children (profile_xml filter), Library.create + draft_set_behavior, builders skip unfinished actions |

## Update 23:58

- Batch 5a committed LOCALLY as 2679c069 (Auto Mapping Tool, Scripts page, Sensitivity rules). Branch is 2 ahead of origin, not pushed.
- Worktrees still to merge (batch 5b): h15 OSC, h16 Live Log/Trace/Diagnostics, h17 vJoy Viewer (+rest running), h19 Xbox page, h22 Modules (model running), h23 Device Mapping Editor (model running), h23b Device Pack, h24 action editors (rules + EditNoted; models not started), h24b binding pages (H24-LAYOUT-A running).

## Update 23:01: usage limit hit (~22:20), agents stopped mid-work

All running agents stopped at ~22:20 on the weekly usage limit (resets 11pm America/Chicago). Their work is saved in their worktrees; resume each with SendMessage (same agent) rather than starting new ones:
- MERGE-B5A (main tree, partial merge of h18/h20/h21 staged, no conflict markers) - resumed 23:01.
- H15 (wt/h15): was implementing direct delivery for the OSC models, then OscServer/ModuleSetupLink/Feedback/BulkCapture/CompanionCheck/DeviceManagement.
- H16-MODEL (wt/h16): was writing diagnostics tests and race tests.
- H19 (wt/h19): part b2 follow-up (queue hop, lights timing, pytext lower) not started or partial.
- H22-MODEL (wt/h22): was writing the main cxx-qt model file.
- H23 (wt/h23): Device Mapping Editor rules, was on edit.rs.
- H23B (wt/h23b): export side port to core, was on the core golden generator.
- H24-LAYOUTS (wt/h24b): was on the keyboard golden generator.
- wt/h24c (branch fu19-h24c from fu19-h24) created for a Condition agent, not started; H24-ACTIONS's remaining work: Condition, Macro, Reference, the partial models (Map to Xbox, Hat Buttons, Merge Axis/Dual Axis Deadzone pick lists).

## Update 22:12

- Batch 4 committed LOCALLY as fd58624a (Device Library, Screen Saver Mode, Search, Health on Rust; pyfloat owner). Not pushed. Branch is 1 ahead of origin.
- Batch 5 screens running in worktrees from 620d08ac (see Batch 5 section). They will need merging onto fd58624a (expect ui registration and rust_install.py conflicts; keep blocks whole).
- Optional tidy: search_window/testdata/expected.json (6.4 MB) and health_window/testdata/expected.json (3.1 MB) could be gzipped like binding_edit.

## No CI until the end of the port (user, 2026-12-11 21:40)

"dont do ci until the very end of the port. thats a waste of time". Commit batches locally, do NOT push (a push starts CI), don't watch CI. At the very end: push once, run CI, fix, report. Batch 3's run 48924650329 was cancelled.

Also (user, 2026-12-11 21:45): "each build does not need a build and install. do that at the end as well." Per batch: quick tests + local commit only. At the very end: build, silent install, live test, then push + CI.

## End of port list (CI-related)

- Batch 3 CI (before cancel): Rust `test_mode::tests::an_unfinished_action_is_left_out_of_the_run` failed on CI only: the fixture `test/behaviour/profiles/key_loopback.xml` gets CRLF in CI's checkout and the test searched across a line break. Fixed locally (the test normalises line endings; passes with a CRLF copy of the fixture); goes in the batch 4 local commit.

## Update 21:22

- Batch 3 COMMITTED and pushed: 620d08ac. CI run 48924650329 started 21:21 (batch 2 CI took 37 min). Live test passed on the installed build before the commit.
- MERGE-B4 (Opus, main tree) is merging wt/h14, wt/h13, wt/h10 into the main tree as batch 4 (uncommitted); see the Batch 4 section.

## Update 19:05 (after compaction)

- DONE and in the main tree: SWAP-SCRIPTS (Python `swap_devices.device_references` + Rust `health::script_rows`,
  golden row, map 10/14), W-MAP31 (map 14/12/10/README; lead fixed page 12 lines 66/175 to 0x0B), RACE-F01 (not a
  race: leftover Rust update state from test_audit2_coverage; test_final_01 stubbed `update_model.start_pending_install`).
- Started 19:03: LINT-68 (Sonnet, main tree: fix the new pyright errors) and UPD-RESET (Sonnet, main tree:
  test-only reset of `ui/src/update.rs` global state + autouse fixture; rebuilds the .pyd).
- Still running in worktrees: H8, APP-OSC, GAP-EDIT follow-up.

## App wiring list (the app crate must call these; collected from agent reports)

APP-WIRE (2026-12-11): the test-mode app uses none of these (it builds the wiring from `profile_xml::read`, with no `ProfileModel`/`LoadContext`); they are stage J calls, recorded as RUST-STAGE-J-WIRING in `claude/program-map/14-native.md` section 10. Unfinished actions are already left out at Run by each builder's own `validity::` check (test `an_unfinished_action_is_left_out_of_the_run`). Also: SSM-REST callers (`hid_report_scan::scan_real`, `power_requests::list_requests`/`set_ignored`) and MODFILE-IO (`ModuleStoreHooks`, `ModuleHistoryEnv`, `History::shared`); INPUTSTATE-UUID needs none.

- GAP-EDIT: `gremlin_actions::validity::rules()` into `LoadContext.rules`; `note_outside_edit()` where Python calls `note_edit()` outside profile.py; fill `CreateEnv`.
- XBOX-PADS: build `DllXbox` with `with_own_pads`; feed `note_device` from the device list; read/write `global/internal/own-xbox-pads`; connect core `controller_activity`'s own-pad flag.
- GTEMPLATE: app-side `TemplateEnv` over the module store + `templateExists` check, calling `core::device_zip::template::import_gtemplate` (RUST-GTEMPLATE-WIRE).
- SSM-WATCH: done by the lead (RealDisablerSeams::watch returns the real watch).
- H5-STORE (blocked): History::shared in the app + module_file_io/history_modules (MODFILE-IO porting the core parts).

## Follow-ups noted (not started)

- core `config.rs` type-error text differs from Python's ("expected ... got ..." vs Python's "expted: 'PropertyType.Int' got '<class ...>'") - found by H23; fix in core with a golden case.

- Python Search regex: a repeat count of 2^32 or more raises an uncaught OverflowError (not a pattern error); fix Python to report it as a pattern error (test first), then match Rust's text.

- Python `search_index._read_pack`: a pack with a corrupt deflate stream raises an uncaught `zlib.error` (Python fails on that pack); Rust reports "Bad CRC-32". Fix Python to give a reason, test first, then match Rust's wording to it.
- Clippy: `core/src/action_write.rs:143` (expect on Option) and `core/src/py_repr.rs:149` (chunks_exact) from GMAP-DIFFS / H14 work in progress.

- Merge note: `test/golden_files/make_pytext_tables.py` and `core/src/pytext.rs` changed in BOTH the main tree (decimal table, HIDHIDE-VER) and wt/h14 (upper table, H14-RULES 1b); also `core/src/library.rs` (OSC-REST main, H14 short_id). Merge by keeping both tables, then regenerate and check every table is byte-identical.

- Merge note: wt/h13 adds core `pyfloat.rs` (copy of `python_float` from main `wiring.rs`) and `pytime.rs`; after merging, make `wiring.rs` use `crate::pyfloat::python_float` and delete its private copy.

## Batch 4 (screens in worktrees)

- wt/h10 (fu18-h10): also Health window done (h11 part a/b) + Search refusal log fix. Follow-ups: Search and Health golden generators import deleted Python models (freeze copies in testdata, as h13); map: 01 drop gremlin/ui/health_model.py, add health_*.rs; 14 files. Search window done (4c90986f, 13ece25f); SKIP 9587e46f (snapshot wiring.rs fix, main is right). Follow-ups: edit-refusal log line must match Python's (warning + traceback as Python logs it); map lines (01 sections 2/3, 14 new files); record 01 section 10 Python gap: `queryError` is never set (Python's parse records bad regex in Query.error) - a Python gap, after the port (D-RUST-PY-GAPS-AFTER-PORT).
- wt/h13 (fu17-h13): SSM rules a/a2/a3 + model b (03471632) done. Follow-ups: listener/config/device-change delivery one event-loop pass later (match Python: at once); last-away read per status not per row read; failed saves/thread starts logged without Python's traceback (match); program-row conversion failure text and Wake PC log order (match); the golden generator gen_golden.py imports the removed Python class (keep a copy of the old class in testdata so it regenerates); build_ui.py ignores CARGO_TARGET_DIR (copy step fails); map lines (12 sections 2/4/10, 14). Merge: core pyfloat.rs + pytime.rs; wiring.rs to use pyfloat.
- wt/h14 (fu16-h14): Device Library rules + model + 2-3b done. Merge: page 10 section 2 must drop gremlin/ui/device_library_model.py (deleted) and add device_library_ops.rs, rust_install relay, threads.track, test_device_library_rust_parity.py; page 14 GIL helper + clock seam. Wanted: core `clock::program()` / `set_program()` so the model uses the program clock (one-line switch). GIL-FIX is porting the with_gil helper to main for batch 3. Merge: pytext upper table vs main's decimal table; library.rs short_id.

## Batch 5 (screens 15-24 in worktrees from 620d08ac)

- wt/h16 (fu19-h16): Live Log/Trace/Diagnostics/Debug mode done (b6850b01). At merge fix: zip worker thread via threads.track (Python sees the name, as H14); 'could not start' log with Python's traceback form; openFolder failure as Python's OSError log; deleted Debug view (Python raised). At merge, switch to shared owners: str.isdigit -> core pytext digit table, py_int -> core pyfloat::python_int, UnicodeDecodeError text -> core pyjson::utf8_error_text.
- wt/h19 (fu19-h19): Xbox page done (d25c4019, 4e4da5bf, 5d1f6e8a). Note: no re-entrancy 'busy' guard on its direct deliveries (Screen Saver port has one); add if a path re-enters. Map: 02 l.50, 06, 03 l.255, 14.
- wt/h18 (fu19-h18): Auto Mapping Tool done (9055eece). Map: page 08 drop auto_mapping_tool_modules.py, add the Rust files; 03 line 42, 02 device-change list.
- wt/h20 (fu19-h20): Scripts page done (b08d1459). Note for page 04: QML role `type` renamed `variableType` (cxx-qt 0.10 can't name a property `type`; internal, no visible change); InputListener `plainEvents` used by the two script recorders. Map: new files, drop gremlin/ui/script.py.
- wt/h15 (fu19-h15): OSC Monitor, card, Listening text, Server, Companion, Feedback models on Rust (3f4457a9, 4a4b1431, 59b1deed, 9d571c9c, 1a9ced81). OscDeviceManagementModel + OscBulkCapture wait for row 25 (InputIdentifier); OscLayoutModel waits for H24 layouts; OscModuleSetupLink stays Python until the Options registry moves. Map items in its report (page 09 removals/additions, page 14).
- wt/h21: Sensitivity rules done; part b waits for H24-ACTIONS ResponseCurveModel; a2 follow-up running.
- wt/h15 OSC page, wt/h19 Xbox page, wt/h22 Modules, wt/h24 action editors, wt/h24b layouts: running.

## Worktree notes for the batch 5 merge

- wt/h24m (fu19-h24m): Macro editor rules + a Python bug fix (gremlin/ui/util.py MacroRecorder.start resets the last-event time; test_macro_recorder_first_pause.py; page 05 section 10 MR-pause). At merge run test_osc_macro.py (not run in the worktree: no built module there).
- wt/h24c (fu19-h24c): Condition and Reference rules done (9a7381ce, edadd12d) incl. Python fix ConditionModel.removeCondition disposes the editor (test_condition_removed_editor.py; page 05 AE-condition-1). At merge: run the condition Python tests (not run in the worktree), move py_int_base/natural_key to core.

- wt/h23b (fu19-h23b): core device_pack/export.rs + DevicePackModel done. Follow-ups: (1) zip deflate bytes differ from Python's zlib (sizeText can show 3.9 vs 4.0 KB, visible) - decided (lead): switch flate2/zip to the C zlib backend (libz-sys, zlib licence) so bytes match Python 3.13's zlib; verify with the export golden comparing bytes; (2) convert the remaining Device Pack Python tests (test_b2_PACK, test_handson_G3_device_pack, test_stage1_history_pack, test_final_08, smokes); (4) at merge: export worker thread via threads.track so Python sees its name (G3 test was relaxed - restore its thread-name and threads.running() checks); (3) the agent killed a main-repo test run (PID 57484 ~23:25) - rule added to wt_rules.md.

- Merge note (H23): long-form vjoy_dest/xbox_dest are private copies in core/src/usages/actions.rs; move into core dest_text.rs (one owner).

## Binding page layout models (screen 24 part 2b): decided design (lead, 2026-12-11 23:26)

H24-LAYOUT-MODEL found the engine can't run under Qt as written (ControlLayout holds a mutable borrow across a whole slot and calls Python inside it; publish changes rows before RowsInserted/Removed). Decided (internal design, no visible change; follows the accepted Device Library pattern): engine in a RefCell; a step's events queued and sent in order after the borrow is released, before the slot returns; one engine hook for row events carrying the changed rows, the Qt model keeping its own copy of shown rows for begin/end brackets; re-entrant calls during a step skipped (matching Python's ignore-while-writing; other skips logged); pane InputItemModel stays Python (pointer passed back). Split: A shared base + profile backend (first), then B Logical, C Keyboard, D Hardware, E test helper + 62 test files, F race tests. Before A: merge the main tree's latest commit into fu19-h24b so the batch-4 helpers (scripts.cpp, screen_saver_live.cpp, with_gil, pyfloat) are there. EditLock already done (1b28cf0a).

## Batch 3 checkpoint, still to do

0. Agents disagree on pyright_baseline (0 new vs 52-54 new): run it once yourself after all merges and the .pyd rebuild, and fix what's real.

1. Merge H8, APP-OSC, GAP-EDIT follow-up, SWAP-SCRIPTS, CI-REPLUG/RACE-F01 fixes; rebuild gremlin_ui.pyd.
2. `cargo fmt --all`; `cargo clippy --workspace --all-targets --locked -- -D warnings`;
   `cargo test --workspace --locked --no-fail-fast`; `cargo deny --all-features check licenses advisories bans sources`.
3. `poetry run python tools/pyright_baseline.py` (0 new; at 19:35 it reported 68 NEW errors from today's merged work — run it, list the files, give them to a lint agent); Python quick tests
   (`GREMLIN_TEST_PART_LIMIT=2400 poetry run python test/run_tests.py --changed`; ~10 min) — use the Poetry python.
4. Build + silent install + live test (standing approval): `tools/build_ui.py`, `pyinstaller -y --clean
   joystick_gremlin.spec`, `installer/build_installer.ps1`, then `dist\Gremlin-Platforms-R2-1.1.3-Setup.exe
   /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /LOG=...`; start the installed program if setup
   didn't; test with the INSTALLED `gremlin-ctl.exe` (the MCP gremlin tools speak protocol 1 and are refused).
5. Commit (Spec lines: 01 S40 S44 (Options on Rust), 02 Reset Devices/Drivers S-refs from H8, 10 S27
   (D-10-SWAP-SCRIPT-REFS), 12 S34 (CONFIGFLAGS fix), 14-native, plus the agents' suggestions) and push; watch CI.

## Decisions today (all recorded on the program map)

- D-RUST-PACKAGING (all option a), D-RIG-GOLDEN-REMAKE (done: 9 PNGs re-made), D-RUST-LIVE-AT-END then
  D-RUST-LIVE-SELF (lead runs every live check with no button press; done, LIVE-CHECK.md), D-10-SWAP-SCRIPT-REFS.
- User directive: fix every gap this port introduced (differences from Python) now, not list them; finish the
  not-yet-ported parts too; live checks needing a real press at the very end.
- Bugs found and fixed in both programs: Update retry flag (H4); autosave files left on lowering the limit;
  CONFIGFLAGS 0x0A→0x0B (12 S34). Journal read during a swap set aside as damaged (12 S22, CI-REPLUG). Rust-only bugs fixed: Map to Keyboard/Macro VK 0; XInput struct layout.

## Open questions for the user

- Rust test mode RECORDS sound, speech, OSC sends and command starts; Python test mode really performs them
  (spec 13 S32 lists only joystick/vJoy/ViGEm/keys/mouse/clock as faked). Options: a) record in both (change
  13 S32, Python test mode fakes them too — recommended, tests never touch the PC); b) keep the difference.
- HidHide live findings: ADD/CLR_SESSION_BLACKLIST fail with error 87 (installed driver 1.4.181 vs installer
  1.5.230 — cause unverified); version answers differ (driver file vs registry).

## Remaining work after batch 3

- Open gaps on page 14 (W-MAP31 will refresh the list): RUST-SSM-WATCH (device_watch.py), action write hook (each
  Rust action writes itself as Python does: RUST-GMAP-DIFFS rest), RUST-LOG-ONCE-VJOY, RUST-LD-CHAIN-ONLY-OWN-SENDS,
  RUST-PROFILE-NOTE-OUTSIDE (app), app wiring of config/trace/data_folder/history/recovery/SSM (calls listed in the
  agents' reports and module headers), RUST-H3-PY-LEFT, RUST-H5-STORE, UI-module log to system.log, HTML entities.
- Stage H: screens 9-26 (HidHide next; the biggest last). Stage J: the real Rust program. Live end session.

## Update 01:05 (2026-12-12)
- Batch 5b committed locally as 4ea34acc (not pushed; CI only at the end): Live Log/Trace/Diagnostics/Debug mode (h16), Xbox page (h19), Device Pack (h23b), config texts, disabler test race, qt_app helper (no bare QCoreApplication in tests), pack exception lines, Python pack slots removed.
- fu19-m1517 = h15 (OSC) + h17 (vJoy Viewer) combined on batch 5a; MERGE-1517 is merging it into main (staged, uncommitted). RACE-OSCCARD works in wt/m1517 on the OSC card flood test.
- Worktrees still running: h22 (Modules: merge 5a + close 4 diffs), h23 (Device Mapping Editor HardwareProfile a4/b/c; drop PackSlots at merge since 5b has the Rust Device Pack), h24 (action editors: host+registry+QML done 1483763c; Response Curve next), h25 (main window rules done; InputIdentifier Qt object next), h24L/h24K/h24H (Logical/Keyboard/Hardware page models on the shared base 7f57da24).
- Ownership: gremlin/ui/profile.py and sensitivity_window.py belong to the h24 action-editor agent.
- 01:51: batch 5c (OSC + vJoy Viewer, merge of fu20-m1517) committed locally as 59c7e7e8. Next main merge: fu20-m22 (Modules on 5b) when PREMERGE-22 finishes; RACE-OSCCARD's fix (on fu20-m1517) merges after.
- 02:22 queue for main after MERGE-22: fu20-m1517 (RACE-OSCCARD 4de31b3e, OSC card throttle), fu20-pipe (6ef51bd2 pipe test), fu20-pykbd (4f0142e7 Python Keyboard first load; re-check test_row_bindings/test_rows_cant_send there, they failed in its worktree with a borrowed pyd). Map lines: 05 s10 Keyboard first-load (both programs), 09 S176 StopThrottle + Python bug note, 14 is_accepting.
- 02:34 batch 5d committed locally as 815ba27a (Modules). MERGE-5E (main tree): merges fu20-m1517 race fix, fu20-pipe, fu20-pykbd + fixes the 5c regression (Rust ViewerDeviceModel backend installed only in joystick_gremlin.py -> test_device_mapping_editor_window fails). Open flake to investigate later: app osc_feedback::tests::a_file_change_that_arrives_after_stop_starts_no_poll failed once in a workspace run.
- 03:02 queue for main after MERGE-5E: fu20-oscfb (c31f9cdf, osc_feedback test Hold helper; map 14 s11 line in RACE-OSCFB report).
- 03:32 queue for main: fu20-kbdsave (4f… store had_file fix + c209e43e test; Spec 05 S133). Map: 05 s10 SJ-01 regression line (KBD-SAVE report); 03 store.py entry + gap 31 wording 'had a file when the layout was held; a never-created file is made at Save (S133)'.
- 03:39 ACT-D done (fu20-actD 5f07cb55). Map 05 s10 line: Macro editor deleted while recording kept the highlight hold (Python too); fixed in Rust, test_macro_rust_parity.py.
- 03:42 queue for main (after AUDIT-INSTALL commit): fu20-m24main 55a0cf12 (binding pages on 5e; map lines in PREMERGE-24M report), then fu20-osclayout (built on h24H — merge after), fu19-h23 94efd786 (+ fu20-spacekey when done), fu20-actD 5f07cb55 and the other act groups when done.
- 03:48 batch 5f committed locally 845301d4 (install_defaults one owner; store had_file fix). MERGE-24 merging fu20-m24main into main.
- 04:01 fu20-spacekey done (on top of fu19-h23 94efd786): merge it instead of fu19-h23 into main (it contains h23). Map lines in SPACEKEY report (07, 09, 11, 14).
- 04:03 batch 5g committed locally 68e87de3 (binding pages). MERGE-23 merging fu20-spacekey (Device Mapping Editor) into main. Then: fu20-osclayout (needs re-merge onto main: it's on 59c7e7e8+h24H), action editors (fu19-h24 group A, fu20-actBD, fu20-actC, actmouse, actld) after they finish, H25.
- 04:05 group A done on fu19-h24 (1d4edebc). Action-editor combine order: fu20-actBD (+LEAK-EDITORS fix) + fu19-h24 + fu20-actC + fu20-actmouse + fu20-actld -> then onto main.
- 04:08 LEAK-EDITORS: no leak (Python grows the same). Follow-up for the action-editor combine: test/rust_axis_pair.py and test/rust_macro.py should delete kept owners at test end so TEST-SIGNAL-RECEIVERS-GREW stays quiet.
- 04:14 TEST-SIGNAL-RECEIVERS-GREW on Merge Axis/Dual Axis Deadzone/Macro helper tests: test-only, Python grows the same (LEAK-EDITORS). A simple owner-delete fixture didn't clear them (HELPER-OWNERS). Parked: revisit in the end-of-port test pass.
- 04:19 batch 5h committed locally (Device Mapping Editor). Next main merges: fu20-actmain (group A on 5g, PREMERGE-A) -> then action-editor combine (actBD+mouse+ld, actC) -> osclayout -> H25.
- 04:29 OSC layout done on fu20-osclayout (32e06eec, on 5g). Merge into main after MERGE-ACTA.
- 04:38 batch 5i committed locally 2c932b76 (action editors group A). H21B started (Sensitivity window model, wt/h21b from 2c932b76).
- 04:51 flaky under load: test_rust_hardware_profile::test_the_labels_timer_restarts_and_fires_once_after_the_edits (100 ms labels timer). Queue an Opus race check when a slot frees.
- 05:07 batch 5j committed locally d793d373 (OSC layout). Flake: gremlin_app test_mode::tests::a_macro_osc_step_plays_the_input_through_the_app failed once under load -> RACE-MACROOSC.
- 05:34 H25 decisions (lead, internal): BackendRules -> Cell/RefCell, no borrow across host calls; setCommandBridge keeps the two QJSValue functions (faithful; the signal redesign would change Main.qml = not done); wrap-point moves to a separate agent later. Merge note: build.rs links Qt Charts (check packaging qt_keep.txt).
- 05:36 PACK-3 done (fu20-pack): package_native.py full layout + check_folder, manifest test; end build must verify windeployqt --dir, qt.conf, trim on real output, runtime-less PC, fetch_python download. Merge into main with map lines (01/14) and packaging plan progress note.
- 05:50 queue (one load loop at a time, when builds are few): screen_saver::disabler tests fail under load again ('status reader broke' + wait_idle 10 s), pass alone - a second timing case beyond RACE-DISABLER's fix; plus the paused RACE-LABELS (wt/labels, nearly committed) and RACE-MACROOSC (wt/macroosc).
- 05:55 InputListenerModel (screen 25) waits for the action editors (PREMERGE-ACTALL) to reach main; then a fresh agent from main: Rust listener + race test, move Keyboard keyCodes + Search listener + ~12 tests to plain maps.
- 05:57 H26 (fu20-h26 5e146354): 3 of 7 done; continuing tray_memory, window_trace, control_windows; system_tray -> own agent later. Map 01 lines 64/67/69, 184/737/841 in H26 report.
- 06:16 H21B done (fu20-h21b 0798a3d6): merge into main after MERGE-ACTALL. Map: 05 s2 drop sensitivity_window.py, add sensitivity_model.rs, sensitivity_python.rs, sensitivity_live.cpp, test/rust_sensitivity.py, testdata/py_model.py; 14 entry; 01 rust_install backend.
- 06:30 disk: deleted 14 finished build folders in C:\Users\Stacie\AppData\Local\Temp (user yes); C: 5.7 -> 127.5 GB free. New rule: every agent CARGO_TARGET_DIR under E:\RustBuild\<name>.
- 06:32 user pre-approved deleting the C: Temp build folders of the agents still running when each finishes: h26_t, h25tools_t, jF_t, jB_t (and the main tree's own target stays). Delete each when its agent's branch is merged/finished.
- 06:36 speed-ups applied (lead): direct merges into main, targeted re-runs, load-test checks parked to the end-of-port pass. sccache waits for the user's yes.
- 06:40 sccache 0.20.1 (GitHub release, sha256 ca500a01…732fa matched) at E:\Tools\sccache; cache E:\RustBuild\sccache-cache; agent rules updated (RUSTC_WRAPPER, SCCACHE_DIR, CARGO_INCREMENTAL=0).
- 06:43 fu20-h25tools done (0b661a0f Tools, 2002f384 WindowPlacement): merge straight into main after MERGE-H21. test_leaks fails on main base 1f5bef58 (Device/DeviceListModel shells grow) — H25's Rust Device/DeviceListModel passed test_leaks; check after the H25 merge.
