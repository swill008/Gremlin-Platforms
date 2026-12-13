# MAP-REL: full program-map check on fu21-j3 (read-only; nothing edited)
Start 11:57, end see report. Checked tip fa1262f5a ("Version 2.0.0 ...").
Method: pages and README read with `git show fu21-j3:<path>`; counts recomputed by script; section 2 paths compared with `git ls-tree -r fu21-j3` (3873 files); TMP statuses from claude/plans/rust-port-temporary-code.md (116 removed, 2 kept: TMP-31, TMP-32, none open).
Coverage check: every .rs / Cargo.toml / qml / theme / action_plugins file IS named in some section 2 (0 uncovered, same rule as test_program_map_covers_files). Nothing missing from the map.

## (A) Wrong facts a user or agent would act on

A1. Section 2 lists deleted Python files as live files, with line counts. `gremlin/`, `joystick_gremlin.py`, `input_tester.py`, `joystick_gremlin.spec`, `tools/build_input_tester.py`, `action_plugins/*/model.py` no longer exist on fu21-j3 (only `reference/python/` holds frozen copies). Paths named in section 2 with no "removed/deleted" wording near them:
 - 02-devices-input: 37 rows (lines 17, 20-30, 34-41, 43, 45-48, 54, 62-73), e.g. `gremlin/event_handler.py (916...)`, `gremlin/hidhide_driver.py`, `dill/__init__.py` (dill/ has only dill.dll and PROVENANCE.md), `vigem/ids.py`, `input_tester.py`.
 - 05-actions-editors: 37 rows (13-28, 39, 49-71, 87-93), e.g. `gremlin/plugin_manager.py`, `gremlin/profile.py`, `action_plugins/macro/model.py`, `joystick_gremlin.py` (65).
 - 08-history-pack-automap: 16 rows (13-15, 20-22, 24-25, 27-31, 36-37, 45): `gremlin/history.py` is described as "the facade over the Rust owner", `gremlin/device_pack.py`, `native/crates/ui/src/python.rs` (the Rust file is gone too).
 - 01-app-shell: lines 20, 27, 30, 31, 32, 59 (`joystick_gremlin.py`, `gremlin/ui/option.py`, `gremlin/diagnostics.py`, `gremlin/trace.py`, `gremlin/ui/trace_model.py`, `joystick_gremlin.spec`).
 - 03-modules: 16, 20, 22 (`gremlin/modules/registry.py`, `module_model.py`, `hardware_profile.py`); 04: 12 (`gremlin/ui/profile.py`); 06: 13, 34 (`event_helpers.py`, `logical_device_file.py`); 07: 12, 14; 10: 39 (`gremlin/device_library.py`); 12: 27 (`gremlin/screen_saver_mode.py`).
 - Other rows with a "removed" word somewhere in the line (page 03 17/26/27/29, 04 15/16/18, 06 21-23/26/35, 09 14/24/28/45, 10 40/42) are mostly the same: the file is gone but the row reads as current for the part before the word.
 True: none of these files is in the J3 tree. Proposed edit: one pass per page that either (a) moves each row to a "Replaced by (record only)" list that points to the Rust owner and the `reference/python/...` copy, or (b) rewrites it to start "Deleted at the J3 gate (GATE-DEL, 2026-12-13); Rust owner: <file>". Add one line to the map README header: "Python paths in section 2 are a record unless the row says they exist; `reference/python/` holds frozen copies." Needs the user's OK only if rows carry spec content (they do not; section 8 is untouched).

A2. The guard cannot catch A1. `test/unit/test_program_map_covers_files.py::test_every_path_a_files_section_names_exists` checks only bullet lines `- \`path\`` (pages 02, 05, 08 use table rows `| \`path\` |`, never checked) and drops any path whose first folder is not a repo top-level folder (`gremlin/` is gone, so every `gremlin/...` bullet is skipped). Proposed: also read table rows, and treat `gremlin/`, `joystick_gremlin.py`, `input_tester.py` as "must carry removed/deleted wording" (or add them to a known-deleted list).

A3. 01-app-shell line 169 (section 4, "Rust program start" row): "normal mode stops with 'not built yet' until its runtime is written (TMP-82); Main.qml cannot load yet (page 14, J3-MAIN-QML)". TMP-82 is `removed` in the tracker; the program runs normally on fu21-j3. Edit: drop both clauses ("normal mode runs the real runtime; Main.qml loads").

A4. 01-app-shell S152 (line 511) and line 59: "three programs ... from one PyInstaller build"; `joystick_gremlin.spec` described as the build. True: tools/package_native.py builds four Rust programs (gremlin_app, Gremlin Input Tester, Device Helper, gremlin-ctl) with no PyInstaller and no spec file. This is a section 8 statement: per change control, tell the user and update the spec with their answer (do not edit silently). Section 2 line 59 can be marked deleted without a decision.

A5. 04-profile-modes line 347 (gap NO-MODE-EDITS-RUNNING "open, spec changed, code not yet") and line 458 (decision row for S49: "Not built yet (MODE-LOCK ... EDIT-LOCK the rest)"). True: commits 14e6d4a4c (MODE-LOCK) and 392978066 (EDIT-LOCK: "nothing saved in the profile is edited while a Run goes (04 S49)") are in fu21-j3. Edit: close the gap and change the row to "built 2026-12-13 (MODE-LOCK, EDIT-LOCK)". Also claude/todo.md line 147 (item 172, RUST-APPROVED-BUILDS) still says the mode lock and hook feeds "are not built yet"; HOOK-A (page 14 line 1681, a8da98213) and the locks are built.

A6. Gaps marked open that J3 closed (all say "open until J3" / "the app installs at J3" and J3 has happened). Verify each, then close or re-word:
 - 13-control-api line 170 RUST-WINDOW-TOOLS: "gremlin_app.exe has no windows yet, so it registers none of the window calls". True: app registers them (`native/crates/app/src/shell/ctl_calls.rs`; page 14 line 217 already says "gap RUST-WINDOW-TOOLS closed"). Close.
 - 03-modules line 534 J2W6: "ModulesBackend ... is not built". True: `program_screens.rs:217` builds the Rust `ModulesBackend`; page 14 line 1039 says J2W6-STORE-PICTURES CLOSED. Close.
 - 06-runtime-outputs lines 429-430 (J2W6 install at J3; QMLPROFILE-VJOY-PORT "app answers it at J3"); 06 line 504 and 01 line 707 and 08 line 456 (J2W1A-INSTALL "the hybrid still installs the Python backends"): there is no hybrid on fu21-j3. Close or reword.
 - 07-device-mapping-editor lines 474-476 (J2W6, J2W9B, DMEHOST "open until J3"), 581 (H23-QT-PICTURES "Qt picture work still runs as Python module functions reached from Rust"): Python is gone. Close or reword.
 - 14-native: line 605 RUST-PACK-IMPORT-WIRE ("nothing in the app implements PackStore or PackWorld"): `impl PackStore for LibraryStore` (app/src/library_store.rs:694) and `PackWorld` (library_wiring.rs:107) exist. Line 622 RUST-MODULES-APP-CALLS (VJoyDevices implemented, app/src/outputs.rs:120), 607 RUST-GTEMPLATE-WIRE, 651 RUST-STAGE-J-WIRING, 664 J1-I-NOT-WIRED, 650 RUST-H5-STORE, 522 RUST-PKG-PYD-DLLS ("pyd" packaging; no pyd in the package any more, see package_native.py header), 641 RUST-H3-PY-LEFT ("the four Python option files stay"), 510 RUST-SCRIPT-HOST-PARTIAL. Line 1120 says "normal mode's runtime ... is not built (TMP-82)" and "window.open/close ... answer 'not built' (TMP-81)"; both TMP rows are removed. Page 14's log-style sections (HOOK-A, TMP-WIRES, F-* ) are dated records and fine; only the section 10 "open" entries and section 3 "(not built yet)" cells matter. Section 3 cells at 14:225, 288, 291, 370, 371 say the Search/Health screens, `EditEnv` Rust side and the Screen Saver app wiring are "not built yet"; Search and Health are built (F-SEARCH, J2 wave 1, page 14 line 1957).

A7. claude/README.md line 40: "`gremlin/whats_new.py` reads the `release-notes/<version>.md` files". File is gone; the reader is `native/crates/ui/src/backends/whats_new.rs`. Edit: name that file (or say "the program").

A8. 14-native S1 (line 482) and README row 14: "ten crates" / S1 names 8 crates (`core, os_win, drivers, actions, scripting, ui, ui_shim, app`). `native/Cargo.toml` has 11 members: also `ctl`, `helper`, `input_tester`. S1 is a section 8 statement: needs the user's OK; README row wording ("ten" -> "eleven") is a plain count fix.

## (B) Stale counts

B1. Statements (S) recounted by script from section 8 (struck statements count, as the README's own totals do). README says / true:
 - 01: 203 / 204;  03: 160 / 161;  09: 186 / 189;  13: 51 / 56 (S1-S56; the page grew in the window-tool and test-mode batches).
 - Unchanged and correct: 02 152, 04 103, 05 187, 06 117, 07 163, 08 130, 10 69, 12 47, 14 8.
 - Total S: 1576 -> 1586. (If a retired/duplicate rule is used the user knows of, check S163/S164 on page 05, which appear twice in section 8; I counted unique IDs, giving the README's 187 for page 05.)
B2. Questions (Q): all 13 pages match the README (182 total). Page 13's Q1, Q2 are struck but still counted, as the rule says.
B3. Open gaps (README: 134, per page 8/13/7/6/6/6/27/4/9/0/13/2/33). Cannot be confirmed mechanically; after A6 closes the J2W6 / J2W1A / J2W9B / DMEHOST / RUST-WINDOW-TOOLS / NO-MODE-EDITS-RUNNING / PackStore entries, the counts drop by roughly 1 (03), 1 (04), 2 (06), 3 (07), 1 (13), 2-6 (14), 1 (01), 1 (08). The README itself says "the next full map check should confirm it page by page"; this check could not, because many section 10 entries are prose bullets without a status word. Suggest the closing pass recounts with the rule in README line 107.
B4. claude/README.md: reference/python "264 files" is right (264 .py in FILES.txt; 265 files with FILES.txt itself). No change.
B5. Section 2 line counts for Python files (e.g. "(916 ...)", "(2640 lines ...)") are moot once A1 is done; the Rust rows' counts were not re-read with wc (not done in this read-only pass).

## (C) Stale wording

C1. Words in section 2/3/5 notes that now describe the past as the present: "hybrid" (01: 9, 13: 5, 14: 50, others 1-2), "PySide6" (01: 7, 13: 1, 14: 15, README 1), "Python program" (14: 34, 03: 2, 08: 2, 02/04/10/13/README: 1 each), "bridge" (14: 24, 01: 6, 05/07/13: 3). Page 14 uses them historically (per batch); on pages 01-13 each hit in a section 2/3/4/5 cell should say "was ..." or be dropped. Spot checks: 01 line 34 ("system_tray_python.rs (TMP-16) is only the hybrid's Python backend" - file is deleted, TMP-16 removed), 13 line 26 ("the hybrid's entry window_tool_call in window_plumbing_python.rs (TMP-16 file) registered by gremlin/ui/rust_install.py" - both files deleted), 02 line 38 ("TMP-51 facade over core/src/device_aliases.rs ... gremlin_ui.RustDeviceAliases" - removed).
C2. TMP refs: no page cites a TMP number that is still open (only TMP-31 and TMP-32 are `kept`). Refs that look unknown (TMP-400, TMP-71, TMP-761, TMP-661 etc.) are substrings of larger numbers in line text, not tracker refs. No action beyond C1.
C3. Page 12 gaps SSM-HELPER-NOT-BUILT (285), SSM-WAKE-PC-NOT-BUILT (291), SSM-PARENT-IN-USE-NOT-BUILT (293): titles say "NOT-BUILT" but entries are closed; fine. Page 01 line 659 "was: written, not built yet" is closed. No edit.
C4. Map README header (lines 6-100) is a very long change log; item to be aware of: it never states that section 2 Python paths are historical (see A1).
C5. claude/README.md "One-time code" wording: row `claude/todo.md` says "including the open one-time code entries"; todo.md on fu21-j3 has no "One-time code" section at all (see OT list below). Edit: drop the phrase or restore the section.

## One-time code (OT-n) on fu21-j3
- claude/todo.md has NO "One-time code" section and no OT-n entries (only a stale mention at line 116: "OT-2 and OT-2b is tracked in item 109"; there is no item 109 in the file). CLAUDE.md says these entries live there since the tracker was archived 2026-11-21.
- `git grep "ONE-TIME (OT"` over native/, qml/, tools/, theme/, action_plugins/: no hits. The Python files that carried the markers were deleted at J3.
- The archived tracker (claude/archive/2026-11-21-tracker/issues/OT-REMOVAL.json, status "done; OT-2/2b/6/7 open until the user says") lists the last open ones:
  - OT-2: old device map photo -> bottom background picture (reads maps saved before 2026-10-11). Python `planes_once.py`; claude/plans/rust-port.md decision 6 says "OT-2, OT-2b, OT-6, OT-7 removed before the port, not ported (user's direction)". Status: not in the Rust program.
  - OT-2b: on-disk conversion of old maps (same decision). Not in the Rust program.
  - OT-6: R1 installer copy. Not in the Rust program.
  - OT-7: removal of the R1 Start-menu folder. Page 01 S152 says it "was removed 2026-12-11, D-RUST-OT-REMOVED".
  - OT-1, OT-3, OT-4, OT-5 were removed 2026-11-20.
- So there are no open OT entries to list before this release, but the user should confirm the port dropping OT-2/2b (a second person uses the program; memory note "keep OT converters until the user directs removal") was their decision (D-RUST-OT-REMOVED is the cited decision). Proposed: add an empty "One-time code" section to todo.md saying "none open at 2.0.0" so the rule's source of truth exists.
