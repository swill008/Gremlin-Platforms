> History (2026-12-21): the Python program is no longer maintained; nothing in this log will be fixed in Python. Kept as a record.

# Python bug log (bugs the Rust port found in the Python program)

Decision 13 of stage J (D-RUST-J-PY-BUG-LOG, user 2026-12-12; `claude/plans/rust-port-stage-j.md`, "Decisions"): the Python program on `rust-port` is no longer changed. Every Python bug the port finds is recorded here, so it can be applied in the main Python repository. This file is the list; it replaces fixing the Python code on this branch.

Entries are newest first (by the time of the fixing commit). Each has: id; title; status; affects; symptom and how to trigger it; cause (file and function, with the line at the pre-port commit where the code existed there); the fix, with the diff from the rust-port commit; the test; the spec page and statement.

**Pre-port commit** (the last pure-Python commit, parent of the first rust-port commit 42047191): `23a1a322`. "Affects" says "main Python repo" when the faulty code is present at `23a1a322` and "hybrid-only" when it came from a port batch (new files such as `gremlin/test_api.py`, `gremlin/ui/rust_install.py`, `gremlin/ui/rust_action_editors.py`, the Rust `InputIdentifier`); hybrid-only entries need no action in the main repo.

**Count (2026-12-12):** 55 entries: 30 affect the main Python repository (22 fixed in Python on rust-port, 2 logged only because they were fixed on the Rust side only: MR-RECORDING-DELETE, RACE-OSCCARD) and 9 are hybrid-only regressions from port batches (the MAIN-HEALTH-* entries, FAM3-SET-DRIVER-VJOY and the three CRASH-* entries, open). A short list of bugs not traced to code is at the end. New bugs are added at the top.

## How to apply an entry in the main Python repository

1. Check the entry's "affects" line and that the file exists in the main repo.
2. Take the code hunk: `git -C <rust-port checkout> show <commit> -- <path> | git apply --3way` from the main repo (paths match for every entry marked "main Python repo" whose file is not listed as moved; the diffs below are exactly those hunks, trimmed to the listed paths). Where a commit also holds port-only files (`rust_install.py`, `native/`), apply only the paths shown.
3. Take the test the same way (`git show <commit> -- <test path>`); entries without a test hunk give the test's name and what it must check. Run it first on the old code: it must fail, then pass with the fix.
4. Entries whose status says "logged only for Python" were fixed on the Rust side only; the text under "fix" says how to do it in Python.
5. Commit in the main repo with its own `Spec:` line (the spec ref in each entry).

Not every hunk applies without a hand edit: line numbers drift, and files that the port split (the condition editor) or rewrote (`gremlin/history.py`) are described in the entry.


## PY-TRAY-AUTO-QUIT: with Minimize to tray on, the program can quit by itself after the X hides it

- **Status:** logged only, found by F-TRAYCLOSE (fu21-ftrayclose, 2026-12-13, user report on the Rust program); not fixed in Python (decision 13); fixed in Rust
- **Affects:** main Python repo (`gremlin/ui/system_tray.py` `SystemTrayIcon.eventFilter` hides the main window on the X; nothing sets `QGuiApplication.setQuitOnLastWindowClosed(False)` or `QCoreApplication.setQuitLockEnabled(False)`)
- **Symptom / how to trigger:** with Minimize to tray on, press X (the window hides to the tray), then let any other window close (for example Help > About) or any Qt part release its event-loop lock: Qt sees no visible window and quits the program (exit code 0, "Terminating Gremlin"), though the user asked only to hide it.
- **Cause:** Qt's two automatic quits (last window closed, quit lock) stay on while the only window is hidden in the tray.
- **Fix:** the tray turns both off while it is installed and restores them when it is released (Rust: `native/crates/ui/src/system_tray.cpp` `gremlin_ui_st_install_filters`); the program then quits only on File > Exit, the tray's Exit, or X with Minimize to tray off.
- **Test:** `rs:ui::system_tray::tests::a_window_hidden_to_the_tray_keeps_the_program_running_until_asked_to_quit`.
- **Spec:** 01 S85, S86 (TRAY-X-QUITS, closed)
## PY-OPTIONS-RAW-NAMES: Options window shows raw setting names, not the glossary titles

- **Status:** logged only, found by F-UI17 (2026-12-13); fixed in Rust only (decision 13)
- **Affects:** main Python repo (`gremlin/ui/option.py` `OptionsWindowBackend` rows for settings that have no title of their own show the setting's key text)
- **Symptom / how to trigger:** open Options. 13 rows read as the raw setting names instead of the titles spec 01 S42 / S45 and `claude/glossary.md` want: "Keep alive" and "Allow other programs" (rows of the General tab) and the 11 Screen Saver Mode rows. The spec wants real names (the KEY_TITLES titles).
- **Cause:** the Python backend builds the row title from the setting key where `KEY_TITLES` has no entry used by that path.
- **Fix:** Rust (fu21-fui17, commit 1e972bbf9) uses the KEY_TITLES name for each of the 13 rows. The golden `test/golden_files/options_backend.json` (13 rows, `name` and `title`) was hand-edited to match; it now differs from what the Python program answers on purpose. Regenerating it with `make_options_backend.py` would undo this (the generator carries a note). In the main Python repo, give those 13 settings their KEY_TITLES titles in `option.py`, then regenerate the golden.
- **Test:** `rs:ui::backends::options_window::tests` (golden-driven; row names).
- **Spec:** 01 S42, S45

## PY-XBOX-TARGET-DEFAULT-DEAD: Map to Xbox's per-input-type default target is never used when a profile is read

- **Status:** logged only, found by XBOX-DEFAULT (fu21-xboxdefault, 2026-12-12); not fixed (decision 13); no effect a user can see
- **Affects:** main Python repo (`action_plugins/map_to_xbox/__init__.py` `MapToXboxData._from_xml` picks `_default_target(self.behavior_type)` for a missing, empty or unknown `xbox-target`; `gremlin/profile.py` `Library._parse_xml_action` builds the action as a button action first and `Library.bind_behavior` gives it the binding's type afterwards, through `load_behavior_type`, which does not pick a target again)
- **Symptom / how to trigger:** a saved Map to Xbox action on an axis or hat binding whose `xbox-target` is missing, empty or unknown reads as A, not as Left Stick X (axis) or DPad (hat), the defaults `_default_target` has for those types. Python's own editor always writes the target, so only a hand-edited file shows it.
- **Cause:** same order of events as PY-LOADED-ACTION-TYPE: `_from_xml` runs before the binding's type is known.
- **Fix:** not needed for the port: the Rust walk (`usages::actions::xbox_target_of`) gives A for every binding type, as Python's loaded action does. Whoever fixes it in Python later must change the Rust owner and its golden (`usages_xbox_default.xml`) with it.
- **Test:** `rs:core::usages::tests::rows_and_finds_match_python` (fixture `usages_xbox_default.xml`, 4 binding types x 5 targets) and `xbox_target_defaults_to_a_and_normalises_a_good_one`.
- **Spec:** 14 S10 (VIEWERAPP-XBOX-LABEL, closed; D-RUST-XBOX-TARGET-DEFAULT)

## PYBUG-SSM-STOP-WHILE-STARTING: quitting while the elevated Device Helper is starting leaves a helper running

- SENS-SYMMETRIC-INMEMORY (SENS-JOIN, 2026-12-12; found reading the Sensitivity window's golden): `action_plugins/response_curve/model.py` `_fill` sets `curve._is_symmetric` without mirroring the points, so a curve the window writes with the Symmetric flag and points that are not mirrored is read back as it is while the action is in memory, and mirrored (`spline.is_symmetric` setter, `_enforce_symmetry`) once the profile is saved and loaded again; likewise `AxisSensitivityData` keeps a shape word outside `SHAPES` set in memory but loads it as "center". Not reachable from the window's own controls (its Symmetric curves are mirrored, its words come from the lists). Not fixed (main Python repo, after the port); the Rust window reads the stored text (page 14 SENS-JOIN, differences D73).
- **Status:** logged only, found by SSM-REAL (fu21-ssmreal 658a6160, 2026-12-12); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/device_disable.py` `DeviceDisabler.stop_helper` only quits an already-connected helper; `_start` and `_connect` never check `_wanted` after the stop)
- **Symptom / how to trigger:** quit (or anything that calls `stop_helper`) while the helper is starting, for example while the UAC prompt is open: the start thread keeps waiting up to 60 s, and a helper that connects after the stop is pinged and kept, never told to quit, and runs until Gremlin's process ends.
- **Cause:** `stop_helper` handles only a connected helper; the connect wait does not look at the stop flag.
- **Fix:** the connect wait checks the stop flag and returns; a connection arriving after the stop is told to quit under the same lock and not kept. Tests (fail on the old code): `rs:core::screen_saver::disabler::tests::quit_while_the_helper_waits_to_connect_ends_the_wait_and_keeps_no_helper` and `a_helper_that_connects_after_quit_is_told_to_quit_and_not_kept`.
- **Spec:** 12 S25 ("the helper ends with the program")

## PY-ACTTREE-LOOP: the program freezes for good after a drag that puts an action inside itself through a shared action

- **Status:** logged only, found by ACT-HOSTS (fu21-acthosts 8652a9c3, 2026-12-12); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/ui/profile.py` `InputItemBindingModel._is_descendant_of` and `_create_action_models` (lines 474 and 308 at 23a1a322; the move check calls `_is_descendant_of` at line 466))
- **Symptom / how to trigger:** binding root [Tempo X, Chain C(0: [X])]; drag C into X's "short" container: the program freezes and never recovers.
- **Cause:** `_is_descendant_of` walks only the drop target's own path, so it passes the move; `_create_action_models` then loops forever on the cycle.
- **Fix:** refuse the move when the source can already reach its new parent. Test (fails on the old code): that move is refused and the tree still builds. Rust pin: `rs:core::action_tree::tests::a_move_that_would_put_an_action_inside_itself_is_refused`.
- **Spec:** none

## PY-ACTTREE-ROOT-LAST: reading `lastInContainer` on a root editor raises AttributeError (latent)

- **Status:** logged only, found by ACT-HOSTS (2026-12-12); not fixed (decision 13). No QML reads it today. Text from the lead's report; Rust gives the same error
- **Affects:** main Python repo (`is_last_action_in_container` -> `get_child_actions(None, None)`; `is_last_action_in_container` at `gremlin/ui/profile.py` line 561 and `lastInContainer` at `gremlin/ui/action_model.py` line 225 at 23a1a322)
- **Symptom / how to trigger:** reading `lastInContainer` on a root editor raises `AttributeError: 'NoneType' object has no attribute 'index'`.
- **Cause:** `is_last_action_in_container` calls `get_child_actions(None, None)` for the root.
- **Fix:** return True (or False) for the root without calling `get_child_actions`.
- **Spec:** none

## PY-STORE-READ-DURING-SWAP: a module-file read during another thread's save can answer an empty module

- **Status:** logged only, found by TEST-HYG (fu21-testhyg, 2026-12-12); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/modules/store.py`: a module-file read while another thread's save swaps the file in with `os.replace`)
- **Symptom / how to trigger:** for an instant the read gets `FileNotFoundError` or `PermissionError` (Windows) and answers `{}`, so a page shows an empty module; a probe with six parallel stress copies gave 271 not-found and 14 access-denied errors in one run.
- **Cause:** the read does not allow for the swap window between the old file going and the new one being in place.
- **Fix:** retry the read a bounded number of times on those two errors during a swap. Test (fails on the old code): a reader thread reading while a writer saves in a loop never sees `{}`. Rust pins: `rs:core::store_host::tests::a_read_during_a_swap_never_comes_back_empty` and `a_read_tries_again_only_for_the_swaps_two_refusals_and_only_so_long`.
- **Spec:** none

## PY-FRIENDLY-NOT-OBJECT: a module file's non-object `claim.friendly` breaks the Keyboard and Device Bindings page load

- **Status:** logged only, found by PG-K (fu21-pgK 55a43395, 2026-12-12); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/modules/store.py` `friendly_name` at line 1034 and `friendly_name_for` at line 1153 at 23a1a322; the report says about line 1029)
- **Symptom / how to trigger:** a module file with `"claim": {"friendly": ["x"]}` (or a string or a number) raises `AttributeError: 'list' object has no attribute 'get'` from `store.friendly_name` / `friendly_name_for`, which breaks the Keyboard and Device Bindings page load.
- **Cause:** `(names or {}).get(...)` after only a truthiness check.
- **Fix:** `names if isinstance(names, dict) else {}`. Test (fails on the old code): write that file, assert `friendly_name(...) == ""`. Rust pin: `a_friendly_that_is_not_an_object_reads_as_no_names_where_python_raised`.
- **Spec:** none

## HELD-NORMALIZE-LAYOUT-NON-LIST: `store.normalize_layout` raises or splits on a damaged layout

- **Status:** logged only, found by PG-H (fu21-pgH, 2026-12-12); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/modules/store.py` `normalize_layout`, which loops `for name in raw.get("groups") or []` and `for key in raw.get("order") or []`)
- **Symptom / how to trigger:** (verified by running, per the report) `"layout": {"groups": 5}` or `"order": 7` in a device's module.json gives `TypeError: 'int' object is not iterable` from `set_pending_layout` / `read_layout` when the Device Bindings page opens or edits; `"groups": "ab"` gives groups `["a","b"]`; `"order": "xy"` gives `["x","y"]`.
- **Cause:** `groups` and `order` are iterated without checking that they are lists.
- **Fix:** read `groups` and `order` only when they are lists, else empty. Test (fails on the old code): `normalize_layout({"groups": 5}) == {"groups": [], "order": [], "group_of": {}}`; the same for `{"order": 7}`, `{"groups": "ab"}` and `{"order": "xy"}`. Rust pin: `rs:core::held_layouts::tests::normalize_keeps_only_what_a_layout_may_hold`.
- **Spec:** none

## PY-UNDO-MODE-QUOTES: Undo Delete Mode's "can't be put back" text is wrapped in quote marks

- **Status:** logged only (found by the QML-PROFILE agent, 2026-12-12; fu21-flaky/J2 profile screens); not fixed in Python (decision 13). Text from the lead's report; Rust differs on purpose
- **Affects:** main Python repo (`ModeHierarchyModel.undoDelete` at `gremlin/ui/profile.py` line 1075 and `GremlinError.__str__` at `gremlin/error.py` line 39-40 exist at 23a1a322)
- **Symptom / how to trigger:** In Manage Modes, delete the mode "Landing", add a new "Landing", then press Undo Delete Mode: the notification, the return text and the system log show "The mode 'Landing' can't be put back: ..." wrapped in quote marks.
- **Cause:** `ModeHierarchyModel.undoDelete` uses `str(e)` and `GremlinError.__str__` returns `repr(self.value)`, which adds the quotes.
- **Fix:** use `e.value` for the log line, the notification and the return value. Test: delete a mode, add one of the same name, call `undoDelete()`, assert the result does not start with a quote.
- **Spec:** none (not traced to a spec statement)

## PY-ERROR-TEXT-QUOTES: every on-screen error text built with `str(GremlinError)` is wrapped in quote marks

- **Status:** logged only (lead, 2026-12-13, from PARITY's error.py parity test); not fixed in Python. User decision 2026-12-13 (option a): Rust shows the plain text on purpose. Widens PY-UNDO-MODE-QUOTES to every caller.
- **Affects:** main Python repo: `GremlinError.__str__` at `gremlin/error.py` line 39-40 returns `repr(self.value)`. Callers that show it: `gremlin/ui/control_layout.py` line 1105 (Rename Group notification), `gremlin/ui/profile.py` line 1083 (Undo Delete Mode), `gremlin/ui/osc_device_model.py` lines 322, 390 and 481 (OSC add and TouchOSC refused texts); log lines built with f"{e}" too.
- **Symptom / how to trigger:** rename a control group to a name already used: the notification reads 'A group ...' with quote marks.
- **Cause:** `__str__` uses `repr`.
- **Fix:** `__str__` returns `self.value` (one change at the owner, covers every caller). Test: `str(GremlinError("plain")) == "plain"`.

## HISTORY-HOST-LIBRARY-TEXT-CRASH: A damaged saved list makes the History window fail in `history_text`

- **Status:** logged only (found by the History host agent, 2026-12-12; fu21-histhost); not fixed in Python (decision 13). Text from the lead's report; Rust differs on purpose
- **Affects:** main Python repo (`gremlin/device_library.py` `history_text`, line 392 at 23a1a322; `for rec in doc.get("devices") or []` at line 409 and `item.get("exists")` at line 419 have no type checks)
- **Symptom / how to trigger:** a damaged saved list ("devices": 5, or a files item that is a string) makes the History window fail with TypeError or AttributeError.
- **Cause:** `history_text` iterates `doc.get("devices")` and calls `item.get("exists")` without checking that they are a list and objects.
- **Fix:** skip anything that is not a list or object ("No devices." when none). Test: `history_text({"text": '{"devices": 5}'}) == "No devices."` and `history_text({"files": ["x"]}) == ""`.

## J2W9A-UPDATE-PATH-NO-LOCK: Two concurrent saves of one module file lose one change

- **Status:** logged only (found by the J2-W9A agent, 2026-12-12; fu21-j2w9a); not fixed in Python (decision 13). Text from the lead's report; the Rust owner is fixed
- **Affects:** main Python repo (`gremlin/modules/store.py` `update_path`, line 755 at 23a1a322: it reads the file, calls `change`, writes it back, with no lock; the only lock in the file is `_dirs_lock` for the folder map)
- **Symptom / how to trigger:** two threads that save the same module file at once (each reads fresh, edits, writes) can end with only one of the two changes in the file.
- **Cause:** `update_path` has no lock around the read-change-write.
- **Fix:** fixed on the Rust side with one edit lock in `StoreHost` (the core test now asserts that all 40 concurrent changes land). In Python: hold one lock (per file or one for the store) around the read, `change` and the write, with a test of 40 threads first.

## J2W9A-WRITE-CLAIM-STAT-OUTSIDE-TRY: `_ModulesBackend.write_claim` reads `path.stat().st_size` outside its try

- **Status:** logged only (found by the J2-W9A agent, 2026-12-12; fu21-j2w9a); not fixed in Python (decision 13). Text from the lead's report
- **Affects:** hybrid-only (`gremlin/ui/rust_install.py` does not exist at 23a1a322)
- **Symptom / how to trigger:** a module file that vanishes between the write and the `stat` raises out of the slot.
- **Cause:** `path.stat().st_size` is read outside the `try` that guards the write.
- **Fix:** none applied; move the `stat` into the try and treat a missing file as an error the slot reports.

## J2W9A-LOGICAL-PICTURE-NODES-NOT-LIST: `_put_logical_picture` raises AttributeError for a non-list `nodes`

- **Affects:** main Python repo (`gremlin/ui/module_model.py` `_put_logical_picture`, line 500 at 23a1a322: `nodes = doc.setdefault("nodes", [])`)
- **Symptom / how to trigger:** on a Logical Device file whose `nodes` is not a list, `doc.setdefault('nodes', [])` returns the non-list and the following list call raises `AttributeError`, not the `OSError` the Undo step reports.
- **Cause:** `setdefault` does not check the type of an existing value.
- **Fix:** none applied; check `isinstance(nodes, list)` and raise `OSError` as the step's other failures do, with a test first.

## J2W8-HISTORY-RESTORE-THING-NONE-KIND: `history_restore._thing` formats a None kind into the key

- **Status:** logged only (found by the J2-W8 agent, 2026-12-12; fu21-j2w8); no fix needed. Text from the lead's report
- **Affects:** main Python repo (`_thing` is at `gremlin/ui/history_model.py` line 94 at 23a1a322; on rust-port it is in `gremlin/history_restore.py`)
- **Symptom / how to trigger:** a History entry whose kind is None gets a key like `profile|None|...`; the entries still fold as they should, so nothing is visible.
- **Cause:** `_thing` formats the kind with an f-string, so None becomes the text "None".
- **Fix:** none needed (harmless). The Rust History backend matches it on purpose.

## FEED-INPUT-MONITOR-TWO-CLOCK-READS: `input_monitor._entry` reads the clock twice

- **Status:** logged only (found by the J2-W5 feed agent, 2026-12-12; fu21-feed); not fixed (decision 13). Text from the lead's report
- **Affects:** main Python repo (`gremlin/input_monitor.py` line 103 at 23a1a322: `stamp = time.strftime("%H:%M:%S") + f".{int(time.time() * 1000) % 1000:03d}"`)
- **Symptom / how to trigger:** near a second boundary an Input Monitor entry can show the old second with the new milliseconds (for example 12:00:00.002 for a moment that was 11:59:59.999 plus a little).
- **Cause:** `_entry` reads the clock twice: `time.strftime('%H:%M:%S')` and `int(time.time()*1000) % 1000`.
- **Fix:** take one `time.time()` and format both parts from it. Test: a clock that steps between the two reads (the entry's seconds and milliseconds must come from the same instant). The Rust `core::input_monitor` reads the clock once, which differs from Python on purpose.

## FAM4-IMAGE-KEY-NOT-REREAD: A hand-edited module.json that loses its deviceImage key is not re-read

- **Status:** logged only, found by agent FAM-4 (fu21-fam4, 2026-12-12); not fixed (decision 13). Text from the lead's report, details not re-checked
- **Affects:** main Python repo (the `deviceImage` key and `module_model.py` image code exist at 23a1a322: `gremlin/modules/store.py` DEVICE_IMAGE_KEY, `gremlin/ui/module_model.py`)
- **Symptom / how to trigger:** Add Image on a Home card, delete the `deviceImage` key from the module file by hand while the program runs, then right-click the card: it still offers Change / Remove Image.
- **Cause:** the card's state is cached, and the module-folder watcher does not re-read it.
- **Fix:** none applied; the card should re-read the module file when the watcher reports a change, with a test first.

## FAM4-CHOOSE-IMAGE-STILL-LISTED: The Choose Image window is still listed about 2 s after test.answer_dialog answers it

- **Status:** logged only, found by agent FAM-4 (fu21-fam4, 2026-12-12); not fixed (decision 13). Text from the lead's report, details not re-checked (seen once)
- **Affects:** not checked against 23a1a322 (the `Choose Image` dialog exists there: `qml/StatusPage.qml`, `qml/DialogConfigureModule.qml`; `test.answer_dialog` is hybrid-only)
- **Symptom / how to trigger:** after `test.answer_dialog` answers the Choose Image dialog, the window list still shows it for about two seconds.
- **Cause:** not analysed.
- **Fix:** none applied.

## FAM4-HANG-TOOL-DEVICE-PHOTO: The test hang tool ends a test that waits more than 5 s for a regenerated device photo

- **Affects:** test tooling, main Python repo (`test/conftest.py` hang tool exists at 23a1a322)
- **Symptom / how to trigger:** a test that waits longer than 5 s for a regenerated device photo is ended by the hang tool with "stuck inside C code".
- **Cause:** the photo is regenerated in a way that blocks the thread for longer than the hang tool allows; not analysed further.

## CRASH-EXIT-SEGFAULT: The process ends with a segfault at exit in test_macro_rust_parity

- **Status:** open, found by agent CRASH (2026-12-12); not fixed (decision 13: no Python program changes on rust-port). Text from the lead's report, details not re-checked
- **Affects:** hybrid-only (the Rust page wrapping exists only on rust-port)
- **Symptom / how to trigger:** a process that runs test_macro_rust_parity ends with a segmentation fault at exit.
- **Cause:** `rust_ui.wrap` calls `setParent` and `shiboken6.delete` on an object the Rust side owns.
- **Fix:** none applied. Whoever fixes it writes the failing test first.
- **Spec:** none (hybrid-only)

## CRASH-CHARTS-QAPPLICATION: QtCharts needs a QApplication but a bare QCoreApplication exists at collection

- **Affects:** hybrid-only (test collection; a golden generator imported from native/ makes the app at import)
- **Symptom / how to trigger:** a QML chart shown after a module created a bare QCoreApplication at collection ends the test part in an access violation; QtCharts needs a QApplication.
- **Cause:** a module imported at collection makes the process's one application as a QCoreApplication; pytest-qt's qapp then hands that out.

## CRASH-GIL-AFTER-EXPORT: A GIL error follows Export

- **Affects:** hybrid-only (`native/crates/ui/src/module_python.rs`, `_PythonHardwareProfile.profilePhotoUrl`)
- **Symptom / how to trigger:** after an Export the program reports a GIL error.
- **Cause:** `module_python.rs` calls `_PythonHardwareProfile.profilePhotoUrl` without holding the GIL.

## FAM3-SET-DRIVER-VJOY: `test.set_driver vjoy` does not reach `output.vjoy_driver_found`

- **Status:** open, found by agent FAM-3 (fu21-fam3, 2026-12-12); not fixed (decision 13: no Python program changes on rust-port). Reported by the lead; details below are what the report said, not yet re-checked
- **Affects:** hybrid-only (the test API's `set_driver` is `gremlin/test_api.py` on rust-port; it does not exist at 23a1a322)
- **Symptom / how to trigger:** the control API call `test.set_driver` with the driver `vjoy` does not change what `output.vjoy_driver_found` reports, so a test that fakes a missing or present vJoy driver this way sees no change in the program's vJoy check.
- **Cause:** not yet analysed; `gremlin/test_api.py` (`set_driver`) sets a fake that `output.vjoy_driver_found` does not read.
- **Fix:** none applied. Whoever fixes it should make `vjoy_driver_found` read the same fake `set_driver` sets, with a test first (set the driver to missing, read the check).
- **Spec:** 13 (test API)

## J1D2-RECOVERY-UNFINISHED: A recovery copy and the Run's copy of a profile with an unfinished action inside another cannot be read back

- **Status:** fixed on rust-port in 0a11392f (2026-12-12 11:54); Python and Rust, test first
- **Affects:** main Python repo (`Library.to_xml` / `Profile._xml_text` / `ProfileRecovery.tick` / `code_runner.profile_snapshot` exist at 23a1a322 unchanged)
- **Symptom / how to trigger:** Build a profile where an unfinished action (for example a Play Sound with no file) sits inside another action (a Chain). The recovery copy written while editing leaves the unfinished action out of its text, so its parent cannot be resolved: after a crash, Restore says "The unsaved edits could not be read." The Run's own copy has the same flaw: starting the profile says "Could not run the profile."
- **Cause:** `gremlin/profile.py` `Library.to_xml` writes only `is_valid()` actions, and `Profile._xml_text` used it for every purpose. `gremlin/profile_recovery.py` `ProfileRecovery.tick` (line 71 at 23a1a322) and `gremlin/code_runner.py` `profile_snapshot` (line 884, `ElementTree.fromstring(open_profile._xml_text())`) both read that text back.
- **Fix:** `Library.to_xml(used, keep_unfinished=False)` and `Profile._xml_text(keep_unfinished=False)` can write the unfinished actions too (`BaseClass.to_xml(keep_invalid=...)` already exists at 23a1a322, `base_classes.py:271`). `ProfileRecovery.tick` writes the text made with `keep_unfinished=True`; `profile_snapshot` reads that text and then calls `copy.library.prune_for_save()` so the Run still sees what a save would write.
- **Spec:** 04 S94 (recovery copy / Restore)

Fix diff (`git show 0a11392f -- gremlin/code_runner.py gremlin/profile.py gremlin/profile_recovery.py`):

````diff
diff --git a/gremlin/code_runner.py b/gremlin/code_runner.py
index 1e198222..e4a7f9ad 100644
--- a/gremlin/code_runner.py
+++ b/gremlin/code_runner.py
@@ -885,3 +885,5 @@ def profile_snapshot(open_profile: profile.Profile) -> profile.Profile:
     """
-    root = ElementTree.fromstring(open_profile._xml_text())
+    # Read with its unfinished actions, then pruned as a save prunes: left out
+    # of the text, their parents couldn't be read (J1D2-RECOVERY-UNFINISHED).
+    root = ElementTree.fromstring(open_profile._xml_text(keep_unfinished=True))
     for node in root.findall("./scripts"):
@@ -893,2 +895,3 @@ def profile_snapshot(open_profile: profile.Profile) -> profile.Profile:
     copy.scripts = open_profile.scripts
+    copy.library.prune_for_save()
     return copy
diff --git a/gremlin/profile.py b/gremlin/profile.py
index 397cab02..14bf9e45 100644
--- a/gremlin/profile.py
+++ b/gremlin/profile.py
@@ -1445,3 +1445,5 @@ class Library:
 
-    def to_xml(self, used: set[uuid.UUID] | None = None) -> ElementTree.Element:
+    def to_xml(
+        self, used: set[uuid.UUID] | None = None, keep_unfinished: bool = False
+    ) -> ElementTree.Element:
         """Returns an XML node encoding the content of this library.
@@ -1452,2 +1454,5 @@ class Library:
         use, so deleted, replaced and draft actions don't reach the file).
+        keep_unfinished: unfinished actions are written too (a recovery
+        copy and the Run's copy, which must read back whole:
+        J1D2-RECOVERY-UNFINISHED).
 
@@ -1457,5 +1462,9 @@ class Library:
         node = ElementTree.Element("library")
-        for action in [n for n in self._actions.values() if n.is_valid()]:
+        for action in [
+            n for n in self._actions.values() if keep_unfinished or n.is_valid()
+        ]:
             if used is None or action.id in used:
-                node.append(action.to_xml())
+                written = action.to_xml(keep_invalid=keep_unfinished)
+                if written is not None:
+                    node.append(written)
         return node
@@ -1801,4 +1810,6 @@ class Profile:
 
-    def _xml_text(self) -> str:
-        """The profile as pretty XML text, exactly as to_xml writes it."""
+    def _xml_text(self, keep_unfinished: bool = False) -> str:
+        """The profile as pretty XML text, exactly as to_xml writes it.
+        keep_unfinished: with the unfinished actions an input uses, so the
+        text reads back whole (a recovery copy, the Run's copy)."""
         root = ElementTree.Element("profile")
@@ -1820,3 +1831,3 @@ class Profile:
         # memory for Undo) and editor drafts stay out of the file.
-        root.append(self.library.to_xml(self.actions_in_use()))
+        root.append(self.library.to_xml(self.actions_in_use(), keep_unfinished))
         root.append(self.modes.to_xml())
diff --git a/gremlin/profile_recovery.py b/gremlin/profile_recovery.py
index c80e3cbd..8832c71b 100644
--- a/gremlin/profile_recovery.py
+++ b/gremlin/profile_recovery.py
@@ -83,6 +83,9 @@ class ProfileRecovery:
             return
-        if self._written.get(target) == text and target.is_file():
+        # The copy keeps the unfinished actions, so it reads back whole
+        # (J1D2-RECOVERY-UNFINISHED): left out, their parents couldn't be read.
+        copy = profile._xml_text(keep_unfinished=True)
+        if self._written.get(target) == copy and target.is_file():
             self._seen = seen
             return
-        if self._write(target, getattr(profile, "fpath", None), text):
+        if self._write(target, getattr(profile, "fpath", None), copy):
             self._seen = seen
````

- **Test:** `test/unit/test_profile_recovery.py` (two tests, both failed on the old code). Note: the tests load the fixture `native/crates/core/src/profile_model/testdata/ops_in.xml`, which holds unfinished actions inside others; in the main repo, copy that file next to the test (or build a small profile in the test) and change `_UNFINISHED`.

Test diff (`git show 0a11392f -- test/unit/test_profile_recovery.py`):

````diff
diff --git a/test/unit/test_profile_recovery.py b/test/unit/test_profile_recovery.py
index 8613045e..3c557dee 100644
--- a/test/unit/test_profile_recovery.py
+++ b/test/unit/test_profile_recovery.py
@@ -250 +250,46 @@ def test_app_clean_close_removes_the_copy(run: dict) -> None:
     assert run["after-close"] is False
+
+
+# J1D2-RECOVERY-UNFINISHED (2026-12-12, fixed in both programs): a profile with an
+# unfinished action inside another (a Play Sound with no file in a Chain) left the
+# unfinished action out of its copy, so the parent couldn't be read back and Restore
+# said "The unsaved edits could not be read.".
+_UNFINISHED = (
+    _HERE.parents[1] / "native/crates/core/src/profile_model/testdata/ops_in.xml"
+)
+
+
+def test_a_copy_of_a_profile_with_an_unfinished_action_inside_reads_back(
+    tmp_path: Path,
+) -> None:
+    p = Profile()
+    p.from_xml(_UNFINISHED)
+    assert p.library.unfinished_actions(), "the fixture holds unfinished actions"
+    p.settings.macro_default_delay = 0.5
+    first = profile_recovery.ProfileRecovery(lambda: tmp_path / "recovery")
+    first.tick(p)
+    # The next session (after a crash) offers the copy and Restore reads it back,
+    # unfinished actions and all, as it was being edited.
+    later = profile_recovery.ProfileRecovery(lambda: tmp_path / "recovery")
+    opened = Profile()
+    opened.from_xml(_UNFINISHED)
+    assert later.offer_for(_UNFINISHED) is not None
+    restored = later.restore(_UNFINISHED, opened)
+    assert restored is not None
+    assert restored.settings.macro_default_delay == 0.5
+    assert restored.library.unfinished_actions() == p.library.unfinished_actions()
+    assert restored.has_unsaved_changes()
+
+
+def test_the_runs_copy_of_a_profile_with_an_unfinished_action_inside_runs() -> None:
+    from gremlin import code_runner
+
+    p = Profile()
+    p.from_xml(_UNFINISHED)
+    before = p._xml_text()
+    copy = code_runner.profile_snapshot(p)
+    # The Run leaves the unfinished actions out, as a save does; the open profile keeps
+    # them.
+    assert copy.library.unfinished_actions() == []
+    assert p._xml_text() == before
+    assert p.library.unfinished_actions()
````

## OSC-ROWS-INFID: An OSC input with an infinite `id` stops the whole OSC load

- **Status:** fixed on rust-port in 413965a0 (2026-12-12 11:49); Python and Rust, test first
- **Affects:** main Python repo (`gremlin/osc_rows.py` line 536 at 23a1a322 has the narrower except)
- **Symptom / how to trigger:** An OSC module file with an input whose `"id"` is `Infinity` (or `-Infinity`) makes `OscRows.load_dict` raise `OverflowError`; no OSC row after it loads.
- **Cause:** `gremlin/osc_rows.py` `OscRows.load_dict`: the per-input `except (GremlinError, AttributeError, TypeError, ValueError)` does not cover `OverflowError` (`int(float('inf'))`).
- **Fix:** Add `OverflowError` to that except: the input is skipped, named in `load_warnings` and kept in `unreadable`, like any unreadable entry.
- **Spec:** 09 AD1 (OSC keeps unreadable rows at Save, in their places)

Fix diff (`git show 413965a0 -- gremlin/osc_rows.py`):

````diff
diff --git a/gremlin/osc_rows.py b/gremlin/osc_rows.py
index 77703b08..e9663734 100644
--- a/gremlin/osc_rows.py
+++ b/gremlin/osc_rows.py
@@ -535,3 +535,9 @@ class OscRows:
                 )
-            except (GremlinError, AttributeError, TypeError, ValueError) as error:
+            except (
+                GremlinError,
+                AttributeError,
+                TypeError,
+                ValueError,
+                OverflowError,
+            ) as error:
                 skipped.append((index, entry))
````

- **Test:** `test/unit/test_osc_rows_infinite_id.py` (new file).

Test diff (`git show 413965a0 -- test/unit/test_osc_rows_infinite_id.py`):

````diff
diff --git a/test/unit/test_osc_rows_infinite_id.py b/test/unit/test_osc_rows_infinite_id.py
new file mode 100644
index 00000000..91d2e70c
--- /dev/null
+++ b/test/unit/test_osc_rows_infinite_id.py
@@ -0,0 +1,27 @@
+# -*- coding: utf-8; -*-
+# SPDX-License-Identifier: GPL-3.0-only
+"""An OSC input whose "id" is an infinite number is an input that can't be read: it is
+skipped, named and kept, like every other unreadable entry (found by the Rust port's
+rows golden, OSC-ROWS; the load used to stop with an OverflowError).
+
+Spec: 09 AD1 (OSC keeps unreadable rows at Save, in their places).
+"""
+
+from __future__ import annotations
+
+from gremlin.osc_rows import OscRows
+
+
+def test_an_infinite_id_skips_that_input_and_the_rest_load() -> None:
+    rows = OscRows()
+    entries = [
+        {"label": "/a", "id": float("inf")},
+        {"label": "/b"},
+        {"label": "/c", "id": float("-inf")},
+    ]
+    rows.load_dict({"inputs": entries})
+    assert [r.label for r in rows.rows()] == ["/b"]
+    assert [place for place, _ in rows.unreadable] == [0, 2]
+    assert len(rows.load_warnings) == 2
+    assert "cannot convert float infinity to integer" in rows.load_warnings[0]
+    assert not rows.dirty
````

## MAIN-HEALTH-READ-OUTPUTS: test.read_outputs answers before the keyboard sender thread has sent the keys an input queued

- **Status:** fixed on rust-port in c8aafd8d (2026-12-12 11:41)
- **Affects:** hybrid-only (not in the main Python repo): `gremlin/test_api.py` does not exist at 23a1a322; it was added by stage B (9b4f0b2b). The sender thread and `keyboard._sender_busy` / `_sender_cond` are older, but nothing in the main repo reads outputs this way.
- **Symptom / how to trigger:** `test/behaviour/test_map_to_keyboard.py::test_key_combination` failed about 1 run in 9: the key list read was short, or a key showed up in the next read.
- **Cause:** `gremlin/test_api.py` `_read_outputs` read the recorder at once; keys an input sends go out on the keyboard sender thread after `test.send_input` has answered.
- **Fix:** `_read_outputs` first calls `_settle_keys()` (a bounded wait for `keyboard._sender_busy` to reach 0).
- **Spec:** 13 S32 (test mode), page 13 line TEST-READ-KEYS-RACE

Fix diff (`git show c8aafd8d -- gremlin/test_api.py`):

````diff
diff --git a/gremlin/test_api.py b/gremlin/test_api.py
index 6ecac817..46dd7371 100644
--- a/gremlin/test_api.py
+++ b/gremlin/test_api.py
@@ -25,3 +25,4 @@ pipe's format):
   test.reset, in order), Xbox pads, and keys and mouse input sent since
-  the last test.reset.
+  the last test.reset; answers once the keys still being sent have been
+  sent.
 - test.step_clock {ms}: moves the fake clock; code waiting in
@@ -1047,2 +1048,5 @@ def _read_outputs(_args: dict) -> dict:
     assert _vjoy is not None and _vigem is not None and _sent is not None
+    # Keys an input sent go out on the keyboard sender thread, after
+    # test.send_input answered: wait for them (bounded) before reading.
+    _settle_keys()
     sent = _sent.read()
````

- **Test:** `test/unit/test_test_api.py::test_read_outputs_waits_for_the_keys_still_being_sent`.

Test diff (`git show c8aafd8d -- test/unit/test_test_api.py`):

````diff
diff --git a/test/unit/test_test_api.py b/test/unit/test_test_api.py
index ee0526af..00d1e898 100644
--- a/test/unit/test_test_api.py
+++ b/test/unit/test_test_api.py
@@ -697 +697,34 @@ def test_enable_installs_the_recorders_only_in_test_mode() -> None:
     assert run_command._launcher is None  # noqa: SLF001
+
+
+def test_read_outputs_waits_for_the_keys_still_being_sent(
+    monkeypatch: pytest.MonkeyPatch,
+) -> None:
+    """The keys an input sends go out on the keyboard sender thread, after
+    test.send_input has answered: a read must not return before they are in
+    what it reads (test_key_combination failed about 1 run in 9)."""
+    from unittest import mock
+
+    from gremlin import keyboard
+
+    sent = mock.Mock()
+    sent.read.side_effect = lambda: {"keyboard": [], "mouse": []}
+    monkeypatch.setattr(test_api, "_sent", sent)
+    monkeypatch.setattr(test_api, "_vjoy", mock.Mock(read=lambda: {}))
+    monkeypatch.setattr(test_api, "_vigem", mock.Mock(read=lambda: {}))
+    with keyboard._sender_cond:
+        monkeypatch.setattr(keyboard, "_sender_busy", 1)
+
+    def finish() -> None:
+        time.sleep(0.15)
+        with keyboard._sender_cond:
+            keyboard._sender_busy = 0
+
+    worker = threading.Thread(target=finish)
+    worker.start()
+    started = time.monotonic()
+    test_api._read_outputs({})  # noqa: SLF001
+    waited = time.monotonic() - started
+    worker.join(2)
+    assert waited >= 0.1, waited
+
````

## MAIN-HEALTH-WINDOW-OPEN: window.open always answered "The menu commands aren't ready yet"

- **Affects:** hybrid-only: `gremlin/ui/rust_install.py` (`_w_backend`) does not exist at 23a1a322; it came with batch 6a (main window Backend on Rust, 07c726fe).
- **Symptom / how to trigger:** Every `window.open` call of the control API answered that the menu commands are not ready, since batch 6a.
- **Cause:** `_w_backend` read the QML context's `backend`, which is now the Rust object and has no `command_list` for Python.
- **Fix:** `_w_backend` returns the application's Python Backend (`QGuiApplication.instance().backend`).
- **Spec:** 13 (WINDOW-OPEN-RUST-BACKEND)

Fix diff (`git show c8aafd8d -- gremlin/ui/rust_install.py`):

````diff
diff --git a/gremlin/ui/rust_install.py b/gremlin/ui/rust_install.py
index b893bc97..e750f305 100644
--- a/gremlin/ui/rust_install.py
+++ b/gremlin/ui/rust_install.py
@@ -11794,17 +11794,10 @@ def _w_pick(window: int, name: str, kinds: tuple[str, ...], what: str) -> int:
 def _w_backend(given: object) -> Any:  # noqa: ANN401
-    """The program's Backend: given, else the QML engines' "backend"."""
+    """The program's Backend (its Python face, which has command_list and
+    run_command_id): given, else the application's `backend`. The QML
+    context's "backend" is the Rust object, which Python can't call by name."""
     if given is not None:
         return given
-    from PySide6 import QtGui, QtQuick
-
-    for window in QtGui.QGuiApplication.topLevelWindows():
-        if not isinstance(window, QtQuick.QQuickWindow) or not window.title().strip():
-            continue
-        engine = QtQml.qmlEngine(window)
-        if engine is None:
-        value = engine.rootContext().contextProperty("backend")
-        if value is not None:
-            return value
-    return None
+    from PySide6 import QtGui
+
+    return getattr(QtGui.QGuiApplication.instance(), "backend", None)
 
````

- **Test:** `test/unit/test_profile_settings.py::test_initial_value_boxes_are_reachable_by_the_api`.

## MAIN-HEALTH-EDITOR-VIEW-IDENTIFIER: A Rust editor's Python face wrapped an InputIdentifier as an ObjectView, so its fields read as None

- **Affects:** hybrid-only: `gremlin/ui/rust_action_editors.py`, `gremlin/ui/input_identifier.py` and the Rust `InputIdentifier` (H25 part b) do not exist at 23a1a322.
- **Symptom / how to trigger:** Map to Logical Device (`logicalInputIdentifier`), Merge Axis and Dual Axis Deadzone (axes): `input_identifier.fields` read `None, None, None`.
- **Cause:** `rust_action_editors._view` wrapped every QObject property value that is not a plain `QtCore.QObject` subclass in `ObjectView`.
- **Fix:** `_view` hands an object whose `metaObject().className()` is `InputIdentifier` back as itself.
- **Spec:** 05 (EDITOR-VIEW-IDENTIFIER)

Fix diff (`git show c8aafd8d -- gremlin/ui/rust_action_editors.py`):

````diff
diff --git a/gremlin/ui/rust_action_editors.py b/gremlin/ui/rust_action_editors.py
index 6b234ddd..20b3fae1 100644
--- a/gremlin/ui/rust_action_editors.py
+++ b/gremlin/ui/rust_action_editors.py
@@ -555,3 +555,10 @@ def _view(value: object) -> object:
     if isinstance(value, QtCore.QObject):
-        return value if type(value) is not QtCore.QObject else ObjectView(value)
+        # An InputIdentifier (Rust, H25 part b) is read by gremlin.ui.input_identifier,
+        # which wants the QObject itself.
+        if (
+            type(value) is not QtCore.QObject
+            or value.metaObject().className() == "InputIdentifier"
+        ):
+            return value
+        return ObjectView(value)
     if isinstance(value, list):
````

- **Test:** `test/unit/action_matrix/test_ld_pick.py`, `test_matrix_axis.py`, `test_matrix_outputs.py`.

## MAIN-HEALTH-INPUT-FIELDS-CORE: AxisRef.of (core code) imported gremlin.ui, which the core/UI guard forbids

- **Affects:** hybrid-only: at 23a1a322 `action_plugins/axis_pair.py` has no `input_identifier` import (it came with H25 part b, 573a80d8).
- **Symptom / how to trigger:** `test/unit/test_core_imports_no_ui.py` failed; core code could not run without the UI package.
- **Cause:** `action_plugins/axis_pair.py` `AxisRef.of` imported `gremlin.ui.input_identifier` to read an identifier's three parts.
- **Fix:** The reader moved to a new core module `gremlin/input_fields.py` (`is_identifier`, `fields`, `Fields`); `gremlin.ui.input_identifier` re-exports it.
- **Spec:** 02 (INPUT-FIELDS-CORE)

Fix diff (`git show c8aafd8d -- action_plugins/axis_pair.py gremlin/ui/input_identifier.py`):

````diff
diff --git a/action_plugins/axis_pair.py b/action_plugins/axis_pair.py
index e98df445..cc04dcda 100644
--- a/action_plugins/axis_pair.py
+++ b/action_plugins/axis_pair.py
@@ -34,5 +34,5 @@ class AxisRef(EditNoted):
         # The one reader of an identifier QObject (others give their attributes).
-        from gremlin.ui import input_identifier
+        from gremlin import input_fields
 
-        return cls(*input_identifier.fields(source))
+        return cls(*input_fields.fields(source))
 
diff --git a/gremlin/ui/input_identifier.py b/gremlin/ui/input_identifier.py
index efb66615..df6afe70 100644
--- a/gremlin/ui/input_identifier.py
+++ b/gremlin/ui/input_identifier.py
@@ -25,3 +25,3 @@ from PySide6 import QtCore
 
-from gremlin import rust_ui
+from gremlin import input_fields, rust_ui
 from gremlin.error import GremlinError
@@ -31,3 +31,3 @@ from gremlin.ui import rust_objects
 
-Fields = tuple[uuid.UUID | None, Any, Any]
+Fields = input_fields.Fields
 
@@ -117,32 +117,4 @@ def make(
 
-def is_identifier(obj: object) -> bool:
-    """obj is one of the Rust identifiers."""
-    # The Rust class has the `fields` property; a Python class of the same name (a
-    # frozen test reference) does not.
-    return (
-        isinstance(obj, QtCore.QObject)
-        and obj.metaObject().className() == "InputIdentifier"
-        and obj.metaObject().indexOfProperty("fields") >= 0
-    )
-
-
-def fields(obj: Any) -> Fields:  # noqa: ANN401
-    """The three parts of an identifier; any other object that has
-    device_guid, input_type and input_id (an AxisRef) gives its own."""
-    if not is_identifier(obj):
-        return (
-            getattr(obj, "device_guid", None),
-            getattr(obj, "input_type", None),
-            getattr(obj, "input_id", None),
-        )
-    guid, kind, id_kind, number, ext = obj.property("fields")
-    return (
-        uuid.UUID(guid) if guid else None,
-        InputType.to_enum(kind) if kind else None,
-        None
-        if id_kind == "none"
-        else (int(number), ext == "1")
-        if id_kind == "key"
-        else int(number),
-    )
+is_identifier = input_fields.is_identifier
+fields = input_fields.fields
 
````

- **Test:** `test/unit/test_core_imports_no_ui.py`.

## MAIN-HEALTH-OFFSCREEN-HOOK-AT-IMPORT: An off-screen app installed a real keyboard hook at import

- **Affects:** hybrid-only: caused by the TMP-6 `install_viewer()` that runs when `gremlin.ui.hardware_profile` is imported (a port batch); at 23a1a322 `_no_hooks_offscreen()` already runs at `joystick_gremlin.py:1072`, before any such import.
- **Symptom / how to trigger:** Every off-screen smoke script installed a real keyboard hook on the PC.
- **Cause:** Importing `gremlin.ui.hardware_profile` made the first `EventListener` (which starts the hooks) before `_no_hooks_offscreen()` ran.
- **Fix:** `joystick_gremlin.py` imports `gremlin.windows_event_hook` and switches the hooks off before the imports that make the listener (`running_offscreen` and `_no_hooks_offscreen` moved up).
- **Spec:** 01 (OFFSCREEN-HOOK-AT-IMPORT), 01 S22

Fix diff (`git show c8aafd8d -- joystick_gremlin.py`):

````diff
diff --git a/joystick_gremlin.py b/joystick_gremlin.py
index 88f9da93..b12e134e 100644
--- a/joystick_gremlin.py
+++ b/joystick_gremlin.py
@@ -120,4 +120,46 @@ os.environ["QT_FILE_SELECTORS"] = ",".join(
 
+
+def _platform_argument(argv: list[str]) -> str | None:
+    """The value of a -platform (or --platform) argument, if there is one."""
+    for i, arg in enumerate(argv[:-1]):
+        if arg in ("-platform", "--platform"):
+            return argv[i + 1]
+    return None
+
+
+def running_offscreen() -> bool:
+    """True when the program runs off-screen (tests, screenshot checks).
+
+    The one check for everything that reaches outside the program's own
+    windows: keyboard and mouse hooks, Windows message boxes, closing
+    another copy, HidHide, the tray icon. Once Qt has started, the platform
+    it started on decides; before that, the -platform argument or
+    QT_QPA_PLATFORM. Either can be a fallback list ("offscreen;minimal"),
+    where Qt starts on the first entry, and options after ':'
+    ("offscreen:configfile=...") don't count.
+    """
+    app = QtCore.QCoreApplication.instance()
+    if isinstance(app, QtGui.QGuiApplication):
+        return app.platformName() == "offscreen"
+    platform = _platform_argument(sys.argv)
+    if platform is None:
+        platform = os.environ.get("QT_QPA_PLATFORM", "")
+    first = platform.split(";", 1)[0]
+    return first.split(":", 1)[0].strip().lower() == "offscreen"
+
+
+def _no_hooks_offscreen() -> None:
+    """Off-screen, no keyboard or mouse hook is installed on the PC."""
+    if running_offscreen():
+        gremlin.windows_event_hook.enabled = False
+
+
+# A module that installs a Rust page at import (TMP-6) makes the first EventListener,
+# which starts the hooks: off-screen they must be off before any of them loads.
 if _startup_failure is None:
     try:
+        import gremlin.windows_event_hook
+
+        _no_hooks_offscreen()
+
         import gremlin.util
@@ -232,37 +274,2 @@ def exception_hook(
 
-def _platform_argument(argv: list[str]) -> str | None:
-    """The value of a -platform (or --platform) argument, if there is one."""
-    for i, arg in enumerate(argv[:-1]):
-        if arg in ("-platform", "--platform"):
-            return argv[i + 1]
-    return None
-
-
-def running_offscreen() -> bool:
-    """True when the program runs off-screen (tests, screenshot checks).
-
-    The one check for everything that reaches outside the program's own
-    windows: keyboard and mouse hooks, Windows message boxes, closing
-    another copy, HidHide, the tray icon. Once Qt has started, the platform
-    it started on decides; before that, the -platform argument or
-    QT_QPA_PLATFORM. Either can be a fallback list ("offscreen;minimal"),
-    where Qt starts on the first entry, and options after ':'
-    ("offscreen:configfile=...") don't count.
-    """
-    app = QtCore.QCoreApplication.instance()
-    if isinstance(app, QtGui.QGuiApplication):
-        return app.platformName() == "offscreen"
-    platform = _platform_argument(sys.argv)
-    if platform is None:
-        platform = os.environ.get("QT_QPA_PLATFORM", "")
-    first = platform.split(";", 1)[0]
-    return first.split(":", 1)[0].strip().lower() == "offscreen"
-
-
-def _no_hooks_offscreen() -> None:
-    """Off-screen, no keyboard or mouse hook is installed on the PC."""
-    if running_offscreen():
-        gremlin.windows_event_hook.enabled = False
-
-
 def _message_box(text: str, title: str, flags: int) -> int:
````

- **Test:** `test/unit/test_audit3_startup.py::test_the_app_built_off_screen_installs_no_hook_hidhide_or_tray`.

## KBD-REDO-LAST-ACTION: A key only the profile lists vanishes at Undo then Redo of its last action's Delete

- **Status:** fixed on rust-port in cc21080e (2026-12-12 11:24; also in merge e3b2510e); Python and Rust, test first
- **Affects:** main Python repo (`Library.snapshot` at `gremlin/profile.py:1033` and `ControlLayoutModel._snapshot` at `gremlin/ui/control_layout.py:670` exist at 23a1a322). `gremlin/ui/rust_install.py` does not: skip that hunk.
- **Symptom / how to trigger:** Keyboard page (or any layout page): a key that only the profile lists (not in the layout's order) stays on the page, empty, after the Delete of its last action; Undo brings the action back; Redo of the Delete makes the key vanish.
- **Cause:** `Library.snapshot(item)` returns `None` for an input with no actions, so the Undo step's "after" is `None`, and `Library.restore(None)` takes the input out of the profile.
- **Fix:** `Library.snapshot(item, keep_empty=False)`: with `keep_empty=True` an input in the profile that has no actions gives a snapshot with no actions (restore keeps the input); `None` only means the input is not in the profile. The pages' Undo steps (`ControlLayoutModel._snapshot`) ask for `keep_empty=True`.
- **Spec:** 05 S35, S127

Fix diff (`git show cc21080e -- gremlin/profile.py gremlin/ui/control_layout.py gremlin/ui/rust_install.py`):

````diff
diff --git a/gremlin/profile.py b/gremlin/profile.py
index 397cab02..80445ba8 100644
--- a/gremlin/profile.py
+++ b/gremlin/profile.py
@@ -1072,6 +1072,14 @@ class Library:
 
-    def snapshot(self, item: InputItem | None) -> dict | None:
+    def snapshot(self, item: InputItem | None, keep_empty: bool = False) -> dict | None:
         """An input and its actions as XML ({"input", "actions"}); None
-        when it has no actions. restore() puts it back."""
-        if item is None or not item.action_sequences:
+        when it has no actions. restore() puts it back.
+
+        keep_empty: an input in the profile that has no actions gives a
+        snapshot with no actions (restore() of it keeps the input), and None
+        means it isn't in the profile (restore() of None takes it out). The
+        pages' Undo steps ask for it: a key the Keyboard page lists only
+        because the profile has it must stay after Undo and Redo of its last
+        action's Delete (KBD-REDO-LAST-ACTION).
+        """
+        if item is None or not (item.action_sequences or keep_empty):
             return None
diff --git a/gremlin/ui/control_layout.py b/gremlin/ui/control_layout.py
index 4cdf3490..d80cff35 100644
--- a/gremlin/ui/control_layout.py
+++ b/gremlin/ui/control_layout.py
@@ -669,3 +669,7 @@ class ControlLayoutModel(QtCore.QAbstractListModel):
         profile = self._profile()
-        return profile.library.snapshot(item) if profile is not None else None
+        return (
+            profile.library.snapshot(item, keep_empty=True)
+            if profile is not None
+            else None
+        )
 
diff --git a/gremlin/ui/rust_install.py b/gremlin/ui/rust_install.py
index b893bc97..7341cc97 100644
--- a/gremlin/ui/rust_install.py
+++ b/gremlin/ui/rust_install.py
@@ -6960,3 +6960,3 @@ class _LayoutProfileBackend:
             return None
-        copy = profile.library.snapshot(item)
+        copy = profile.library.snapshot(item, keep_empty=True)
         return None if copy is None else json.dumps(copy)
````

- **Test:** `test/unit/test_keyboard_layout.py::test_a_profile_only_key_stays_after_its_last_actions_delete_undo_and_redo` (uses the test file's `page`, `_profile`, `_keys`, `_items`, `key_row` helpers; in the main repo the page is the Python `KeyboardLayoutModel`).

Test diff (`git show cc21080e -- test/unit/test_keyboard_layout.py`):

````diff
diff --git a/test/unit/test_keyboard_layout.py b/test/unit/test_keyboard_layout.py
index 1320aa84..afb1f7c0 100644
--- a/test/unit/test_keyboard_layout.py
+++ b/test/unit/test_keyboard_layout.py
@@ -223,2 +223,30 @@ def test_delete_takes_only_this_modes_actions_and_undo_puts_them_back(
 
+def test_a_profile_only_key_stays_after_its_last_actions_delete_undo_and_redo(
+    page: RustKeyboardPage,
+) -> None:
+    """KBD-REDO-LAST-ACTION: a key only the profile lists (not in the layout's
+    order) stays on the page, empty, after the Delete of its last action; Redo
+    of that Delete gives exactly what the Delete gave (Library.restore of an
+    input with no actions must keep the input, not drop it)."""
+    profile = _profile()
+    _must(
+        profile.get_input_item(
+            dill.UUID_Keyboard, InputType.Keyboard, A, "Default", True
+        )
+    ).add_item_binding()
+    page.setMode("Default")
+    assert _keys(page) == [key_row(A)]
+    assert page.deleteAction(key_row(A), 0)
+    assert _keys(page) == [key_row(A)]
+    assert len(_items(A)) == 1 and not _items(A)[0].action_sequences
+    page.undo()
+    assert _keys(page) == [key_row(A)]
+    assert len(_items(A)[0].action_sequences) == 1
+    page.redo()
+    assert _keys(page) == [key_row(A)]
+    assert len(_items(A)) == 1 and not _items(A)[0].action_sequences
+    page.undo()
+    assert len(_items(A)[0].action_sequences) == 1
+
+
 def test_delete_shows_only_where_it_does_something(page: RustKeyboardPage) -> None:
````

## J1F2-HISTORY-RECORD-COPY: An edit made after history.record() leaks into the entry already recorded

- **Status:** fixed on rust-port in 2459c287 (2026-12-12 09:40; J1-F2 follow-up). There the Rust owner copies `before`/`after` when recorded; the Python writer was replaced, so there is no small Python hunk to take.
- **Affects:** main Python repo (`gremlin/history.py` `_make` at 23a1a322 stores `before` and `after` by reference, line 165-166)
- **Symptom / how to trigger:** A caller records an entry and then edits the object it passed (for example inside a History group, which is written when it ends): the entry on disk shows the later edit, not what was recorded.
- **Cause:** `gremlin/history.py` `_make(...)` puts the caller's `before` / `after` objects into the entry dict as they are; the writer thread serialises them later (`_write_group`).
- **Fix:** Take a copy when recording. For the main repo: in `_make` use `"before": copy.deepcopy(before)` and `"after": copy.deepcopy(after)` (the same for `group_entry` parts if they hold live objects). Not applied as a diff: the rust-port commit rewrote history.py onto the Rust owner (`History::shared`), whose `record` copies the values.
- **Spec:** 08 section 10 (J1-F2 line, closed 2026-12-12)

- **Test:** `test/unit/test_history_facade.py::test_an_edit_after_recording_never_reaches_the_entry` (it uses that file's `store` fixture and `_wait_for_writer`; it fails on 4cb9187a's Python writer):

````python
def test_an_edit_after_recording_never_reaches_the_entry(store: Path) -> None:
    """Page 08 section 10 (J1-F2): an entry keeps what was recorded. The
    Python writer of 4cb9187a wrote the objects as they were at write time,
    so an edit made after record() (here inside a group, written when it
    ends) leaked into the earlier entry."""
    after = {"value": 1}
    token = history.begin_group("Changed it", "settings")
    history.record("settings", "Changed it", {}, None, after)
    after["value"] = 2
    history.end_group(token)
    _wait_for_writer()
    history.flush()
    found = [e for e in history.entries("settings") if e["title"] == "Changed it"]
    assert [e["after"] for e in found] == [{"value": 1}]
````

## J1H-COLOR-NONFINITE: The eyedropper's color_at raises for a NaN or infinite point

- **Status:** fixed on rust-port in c20b3c21 (2026-12-12 09:10); Python and Rust, test first
- **Affects:** main Python repo (`gremlin/ui/hardware_profile.py:972` at 23a1a322)
- **Symptom / how to trigger:** `color_at(window, float('nan'), y)` (or inf) raises `ValueError` / `OverflowError` out of the eyedropper.
- **Cause:** `gremlin/ui/hardware_profile.py` `color_at`: `int(x * ratio)` sat outside the `try`.
- **Fix:** Make the two `int()` calls inside a `try` that answers `""` on `ValueError` / `OverflowError`.
- **Spec:** 07 (H23); 14 section 10 J1H-COLOR-NONFINITE

Fix diff (`git show c20b3c21 -- gremlin/ui/hardware_profile.py`):

````diff
diff --git a/gremlin/ui/hardware_profile.py b/gremlin/ui/hardware_profile.py
index 04c5c79f..8856a057 100644
--- a/gremlin/ui/hardware_profile.py
+++ b/gremlin/ui/hardware_profile.py
@@ -750,4 +750,7 @@ def color_at(window: QtCore.QObject, x: float, y: float) -> str:
     ratio = image.devicePixelRatio() or 1.0
-    px = int(x * ratio)
-    py = int(y * ratio)
+    try:
+        px = int(x * ratio)
+        py = int(y * ratio)
+    except (ValueError, OverflowError):
+        return ""  # not a number, or infinite: no pixel there
     if not (0 <= px < image.width() and 0 <= py < image.height()):
````

- **Test:** `test/unit/test_color_at_nonfinite.py` (new, 3 cases).

Test diff (`git show c20b3c21 -- test/unit/test_color_at_nonfinite.py`):

````diff
diff --git a/test/unit/test_color_at_nonfinite.py b/test/unit/test_color_at_nonfinite.py
new file mode 100644
index 00000000..00b953bc
--- /dev/null
+++ b/test/unit/test_color_at_nonfinite.py
@@ -0,0 +1,29 @@
+# -*- coding: utf-8; -*-
+# SPDX-License-Identifier: GPL-3.0-only
+
+"""The eyedropper's colour at a point that is not a number: the empty answer
+(J1H-COLOR-NONFINITE: int(nan) and int(inf) raised out of color_at)."""
+
+from __future__ import annotations
+
+import pytest
+from PySide6 import QtGui, QtQuick
+
+from gremlin.ui import hardware_profile
+from test.qt_app import app
+
+
+class _Grabber(QtQuick.QQuickWindow):
+    def grabWindow(self) -> QtGui.QImage:  # noqa: N802 - Qt's name
+        image = QtGui.QImage(4, 3, QtGui.QImage.Format.Format_RGB32)
+        image.fill(QtGui.QColor(0x33, 0x66, 0xCC))
+        return image
+
+
+@pytest.mark.parametrize("value", [float("nan"), float("inf"), float("-inf")])
+def test_a_point_that_is_not_finite_gives_the_empty_answer(value: float) -> None:
+    app()
+    window = _Grabber()
+    assert hardware_profile.color_at(window, 1, 1) == "#3366CC"
+    assert hardware_profile.color_at(window, value, 1) == ""
+    assert hardware_profile.color_at(window, 1, value) == ""
````

## J2W1A-HEALTH-CACHE-AFTER-RESET: Health keeps results worked out across a reset

- **Status:** fixed on rust-port in 218f31a4 (2026-12-12 08:38); found by the Rust Health backend's race test
- **Affects:** main Python repo (`gremlin/health.py` line 288 at 23a1a322)
- **Symptom / how to trigger:** A device comes or goes (`health.invalidate()` on another thread) while `results()` is working out the rules: the answer worked out from the old device list is cached and served until the next reset.
- **Cause:** `gremlin/health.py` `results`: computes outside the lock, then stores `_cached = worked` whatever happened in between.
- **Fix:** A `_generation` counter that `_drop()` raises; `results` remembers it before computing and caches only when it is unchanged (the answer still goes to that caller).
- **Spec:** 01 S197 (D-01-HEALTH)

Fix diff (`git show 218f31a4 -- gremlin/health.py`):

````diff
diff --git a/gremlin/health.py b/gremlin/health.py
index 142238ca..60b19f8c 100644
--- a/gremlin/health.py
+++ b/gremlin/health.py
@@ -199,2 +199,4 @@ _cached: Results = MappingProxyType({})
 _listeners: list[Callable[[], None]] = []
+# Counts the resets: results worked out before one are not kept after it.
+_generation = 0
 
@@ -225,5 +227,6 @@ def _current_index() -> SearchIndex:
 def _drop() -> None:
-    global _cached_rows, _cached
+    global _cached_rows, _cached, _generation
     _cached_rows = None
     _cached = MappingProxyType({})
+    _generation += 1
 
@@ -284,6 +287,11 @@ def results(rows: Iterable[SearchRow] | None = None) -> Results:
             return _cached
+        generation = _generation
     worked = compute(snapshot)
     with _lock:
-        _cached_rows = snapshot
-        _cached = worked
+        # A reset while the rules ran (a device came or went) means what they
+        # read may be old: the answer goes to this caller only, and the next
+        # read works it out again.
+        if generation == _generation:
+            _cached_rows = snapshot
+            _cached = worked
     return worked
````

- **Test:** `test/unit/test_health.py::test_a_reset_while_the_rules_run_is_not_kept`.

Test diff (`git show 218f31a4 -- test/unit/test_health.py`):

````diff
diff --git a/test/unit/test_health.py b/test/unit/test_health.py
index f08ee495..463917b4 100644
--- a/test/unit/test_health.py
+++ b/test/unit/test_health.py
@@ -183,2 +183,31 @@ def test_results_are_cached_and_recomputed_when_the_index_changes() -> None:
 
+def test_a_reset_while_the_rules_run_is_not_kept(
+    monkeypatch: pytest.MonkeyPatch,
+) -> None:
+    """A device coming or going while the rules are worked out (invalidate on
+    another thread, made to happen here from inside the first plugged-in
+    question) means what they read may be old: that answer must not be kept
+    and served until the next reset (found by the Rust Health backend's race
+    test, J2-W1A)."""
+    asked: list[str] = []
+    state = {"first": True}
+
+    def plugged(guid: str, name: str) -> bool:
+        asked.append(guid)
+        if state["first"]:
+            state["first"] = False
+            health.invalidate()  # the reset, during the working-out
+        return True
+
+    monkeypatch.setattr(health, "_plugged", plugged)
+    health.attach(_Index([_row(1)]))  # type: ignore[arg-type]
+    health.results()
+    seen = len(asked)
+    health.results()
+    assert len(asked) > seen, "the answer worked out across a reset was kept"
+    after = len(asked)
+    health.results()
+    assert len(asked) == after, "the answer worked out cleanly is kept"
+
+
 def test_reads_from_threads_get_one_whole_copy() -> None:
````

## G-OSC-DISC-RACE: OSC discovery drops a device reported while the ServiceBrowser starts

- **Status:** fixed on rust-port in 9fb9c316 (2026-12-12 08:15)
- **Affects:** main Python repo (`gremlin/osc_discovery.py:216` at 23a1a322)
- **Symptom / how to trigger:** A device announced at the moment Find is switched on is not listed (a later update would show it).
- **Cause:** `_apply` assigned `_browser` after `ServiceBrowser()` returned, and `_on_change` ignores events while `_browser` is None; zeroconf's own thread can call the handler inside the constructor.
- **Fix:** `_browser = _STARTING` (a placeholder object) before the constructor; reset to `None` and re-raise if it fails.
- **Spec:** 09 D-09-OSC-DISCOVERY

Fix diff (`git show 9fb9c316 -- gremlin/osc_discovery.py`):

````diff
diff --git a/gremlin/osc_discovery.py b/gremlin/osc_discovery.py
index 07c639f1..39b146ad 100644
--- a/gremlin/osc_discovery.py
+++ b/gremlin/osc_discovery.py
@@ -72,2 +72,4 @@ _browser: Any = None
 _found: dict[str, dict] = {}
+# _browser while ServiceBrowser() is being made (handlers may already be called).
+_STARTING: Any = object()
 
@@ -220,3 +222,9 @@ def _apply(announce: bool, port: int, host: str, find: bool) -> None:
     if find and _browser is None:
-        _browser = _lib.ServiceBrowser(_zc, SERVICE_TYPE, handlers=[_on_change])
+        # Set first: zeroconf's thread may report a device before the constructor ends.
+        _browser = _STARTING
+        try:
+            _browser = _lib.ServiceBrowser(_zc, SERVICE_TYPE, handlers=[_on_change])
+        except BaseException:
+            _browser = None
+            raise
     if not find and _browser is not None:
````

- **Test:** `test/unit/test_osc_discovery.py::test_a_device_reported_while_the_browser_starts_is_kept` (failed on the old code).

Test diff (`git show 9fb9c316 -- test/unit/test_osc_discovery.py`):

````diff
diff --git a/test/unit/test_osc_discovery.py b/test/unit/test_osc_discovery.py
index c0f6c7f4..69ba4159 100644
--- a/test/unit/test_osc_discovery.py
+++ b/test/unit/test_osc_discovery.py
@@ -289 +289,34 @@ def test_found_signal_arrives_on_main_thread(
         signal.oscDevicesFound.disconnect(slot)
+
+
+def test_a_device_reported_while_the_browser_starts_is_kept(
+    fake: SimpleNamespace, monkeypatch: pytest.MonkeyPatch
+) -> None:
+    """zeroconf's thread can report a device before ServiceBrowser() returns (the Rust
+    port, native/crates/os_win osc_discovery.rs, keeps it; the handler used to drop it
+    because _browser was still None)."""
+    name = "Early._osc._udp.local."
+
+    class EagerBrowser(FakeBrowser):
+        def __init__(
+            self, zc: FakeZeroconf, type_: str, handlers: list | None = None
+        ) -> None:
+            super().__init__(zc, type_, handlers)
+            zc.remote[name] = FakeInfo(
+                type_, name, addresses=[bytes([10, 0, 0, 7])], port=7
+            )
+            self.fire(name, "Added")
+
+    monkeypatch.setattr(
+        disc,
+        "_lib",
+        SimpleNamespace(
+            Zeroconf=FakeZeroconf, ServiceBrowser=EagerBrowser, ServiceInfo=FakeInfo
+        ),
+    )
+    disc.set_find(True)
+    settle()
+    assert disc.found() == [{"name": "Early", "host": "10.0.0.7", "port": 7}]
+    disc.set_find(False)
+    settle()
+    assert disc.found() == []
````

## J1-G-1: device_reset._run_batch leaves its temp folder behind when the script cannot be written

- **Status:** fixed on rust-port in 5eaa0ef8 (2026-12-12 08:07); Python and Rust, test first
- **Affects:** main Python repo (`gremlin/device_reset.py:347` at 23a1a322)
- **Symptom / how to trigger:** A device id the ANSI code page cannot hold makes `_run_batch` raise `UnicodeEncodeError` and the `gremlin_reset_*` temp folder stays on disk.
- **Cause:** `gremlin/device_reset.py` `_run_batch`: the script file was opened and written before the `try ... finally: shutil.rmtree(folder)`.
- **Fix:** Move writing the script and the result file inside the `try`.
- **Spec:** 14 J1-G-1 (closed regression line; no user-visible change)

Fix diff (`git show 5eaa0ef8 -- gremlin/device_reset.py`):

````diff
diff --git a/gremlin/device_reset.py b/gremlin/device_reset.py
index 69fa0da2..ae117a0a 100644
--- a/gremlin/device_reset.py
+++ b/gremlin/device_reset.py
@@ -346,10 +346,10 @@ def _run_batch(
     result_path = ntpath.join(folder, "result.txt")
-    with open(script, "w", encoding="mbcs", newline="") as fh:
-        fh.write(_batch_text(ids, result_path, command))
-    # mkdtemp's folder only lets SYSTEM, Administrators and the file's owner
-    # in. A result file made by the elevated cmd is owned by Administrators,
-    # which this (unelevated) process can't read, so make it here first and
-    # let the batch append to it.
-    open(result_path, "w", encoding="mbcs").close()
     try:
+        with open(script, "w", encoding="mbcs", newline="") as fh:
+            fh.write(_batch_text(ids, result_path, command))
+        # mkdtemp's folder only lets SYSTEM, Administrators and the file's owner
+        # in. A result file made by the elevated cmd is owned by Administrators,
+        # which this (unelevated) process can't read, so make it here first and
+        # let the batch append to it.
+        open(result_path, "w", encoding="mbcs").close()
         launch(script, folder)
@@ -362,3 +362,4 @@ def _run_batch(
         # Best effort: a file the elevated cmd left (owned by Administrators)
-        # may not go; that's fine.
+        # may not go; that's fine. Also runs when the script can't be written
+        # (an id the ANSI code page can't hold), so no folder is left behind.
         shutil.rmtree(folder, ignore_errors=True)
````

- **Test:** `test/unit/test_device_reset_core.py::test_batch_folder_is_removed_when_the_script_cannot_be_written`.

Test diff (`git show 5eaa0ef8 -- test/unit/test_device_reset_core.py`):

````diff
diff --git a/test/unit/test_device_reset_core.py b/test/unit/test_device_reset_core.py
index c0b004f3..e1fa4705 100644
--- a/test/unit/test_device_reset_core.py
+++ b/test/unit/test_device_reset_core.py
@@ -325 +325,33 @@ def test_all_absent_never_calls_runner(
     assert out[0].outcome == "not_found"
+
+
+def test_batch_folder_is_removed_when_the_script_cannot_be_written(
+    monkeypatch: pytest.MonkeyPatch,
+) -> None:
+    """J1-G gap: an id the ANSI code page can't hold failed before the cleanup
+    started and left the gremlin_reset_* folder behind."""
+    import tempfile
+
+    made: list[str] = []
+    real_mkdtemp = tempfile.mkdtemp
+
+    def recording(*args: object, **kwargs: object) -> str:
+        folder = real_mkdtemp(*args, **kwargs)  # type: ignore[arg-type]
+        made.append(folder)
+        return folder
+
+    def unencodable(*args: object, **kwargs: object) -> str:
+        # What the ANSI code page does with an id it can't hold (which ids it
+        # can't hold depends on the machine's code page).
+        raise UnicodeEncodeError("mbcs", "\U0001f600", 0, 1, "invalid character")
+
+    monkeypatch.setattr(tempfile, "mkdtemp", recording)
+    monkeypatch.setattr(device_reset, "_batch_text", unencodable)
+    launched: list[str] = []
+    with pytest.raises(UnicodeEncodeError):
+        device_reset._run_batch(
+            ["USB\\x"], lambda script, folder: launched.append(script)
+        )
+    assert launched == []
+    assert len(made) == 1
+    assert not os.path.exists(made[0])
````

## J1-G-2: process_paths._filetime raises for a start time before 1970 or after the year 3000

- **Affects:** main Python repo (`gremlin/process_paths.py:117` at 23a1a322)
- **Symptom / how to trigger:** A process whose start time the local clock cannot show makes `OSError` / `OverflowError` escape `running_programs`.
- **Cause:** `gremlin/process_paths.py` `_filetime`: `utc.astimezone()` raises outside Windows' local-time range.
- **Fix:** Wrap the conversion in `try` and answer `None` (unknown start time) on `OSError`, `OverflowError`, `ValueError`.
- **Spec:** 14 J1-G-2

Fix diff (`git show 5eaa0ef8 -- gremlin/process_paths.py`):

````diff
diff --git a/gremlin/process_paths.py b/gremlin/process_paths.py
index 925c97e2..7e1e4252 100644
--- a/gremlin/process_paths.py
+++ b/gremlin/process_paths.py
@@ -113,6 +113,11 @@ def _filetime(ticks: int) -> datetime.datetime | None:
         return None
-    utc = datetime.datetime(1601, 1, 1, tzinfo=datetime.UTC) + datetime.timedelta(
-        microseconds=ticks // 10
-    )
-    return utc.astimezone().replace(tzinfo=None)
+    try:
+        utc = datetime.datetime(1601, 1, 1, tzinfo=datetime.UTC) + datetime.timedelta(
+            microseconds=ticks // 10
+        )
+        return utc.astimezone().replace(tzinfo=None)
+    except (OSError, OverflowError, ValueError):
+        # Before 1970 or after the year 3000 the C runtime can't make a local
+        # time: an unknown start time, as when it can't be read.
+        return None
 
````

- **Test:** `test/unit/test_process_paths_filetime.py` (new).

Test diff (`git show 5eaa0ef8 -- test/unit/test_process_paths_filetime.py`):

````diff
diff --git a/test/unit/test_process_paths_filetime.py b/test/unit/test_process_paths_filetime.py
new file mode 100644
index 00000000..542bb1a0
--- /dev/null
+++ b/test/unit/test_process_paths_filetime.py
@@ -0,0 +1,30 @@
+# -*- coding: utf-8; -*-
+# SPDX-License-Identifier: GPL-3.0-only
+"""A process start time the local clock can't show is unknown (J1-G gap)."""
+
+from __future__ import annotations
+
+import pytest
+
+from gremlin import process_paths
+
+
+@pytest.mark.parametrize(
+    "ticks",
+    [
+        1,  # 1601: before 1970
+        9,
+        10,
+        2650467743990000000,  # year 9999
+        3000000000000000000,  # past datetime's range
+    ],
+)
+def test_filetime_out_of_range_is_unknown(ticks: int) -> None:
+    assert process_paths._filetime(ticks) is None
+
+
+def test_filetime_in_range_is_a_local_time() -> None:
+    got = process_paths._filetime(133500000000000000)
+    assert got is not None
+    assert got.year == 2024
+    assert process_paths._filetime(0) is None
````

## MR-RECORDING-DELETE: A Macro editor deleted while recording keeps the input highlight held for ever

- **Status:** logged only for Python: fixed in the Rust Macro editor (5f07cb55, 2026-12-12 03:38; closed on page 05 as MR-recording-delete). The Python model was not changed.
- **Affects:** main Python repo (`gremlin/ui/util.py` `MacroRecorder.start` calls `shared_state.hold_input_highlighting` at line 403 at 23a1a322; the Macro action model deleted mid-recording never releases it)
- **Symptom / how to trigger:** Delete a Macro action while it is recording: the highlight hold (`_highlight_holder`) is never released, so input highlighting stays held.
- **Cause:** The Python macro model's deletion path does not stop the recorder / release the hold.
- **Fix:** Release the hold (stop the recorder) when the editor is deleted while recording. The Rust fix is in `native/crates/ui/src/action_editor_models/macro_editor.rs`; no Python hunk exists. The commit's Python hunk (`action_plugins/macro/model.py`, `_deliver` / `_keep_orphan`) is only the bridge that keeps parity with the old queued-event behaviour and does not apply to the main repo.
- **Spec:** 05 S117; page 05 section 10 MR-recording-delete

- **Test:** `test/unit/test_macro_rust_parity.py` (hybrid-only parity test; a main-repo test would delete the editor while `MacroRecorder` is recording and check `shared_state` holds).

## SJ-01-NO-MODULE-FILE: Keyboard (and Device Bindings): a key added when the device has no module file is lost at File > Save

- **Status:** fixed on rust-port in 131c7771 (2026-12-12 03:30); found by journey j11 seed 4
- **Affects:** main Python repo (`gremlin/modules/store.py` `set_pending_layout` at line 1123 and `save_pending` at 23a1a322)
- **Symptom / how to trigger:** With no Keyboard module file yet: Add Key, then File > Save: the held layout is dropped ("module file is gone") and the key is lost after reopening. Device Bindings shared the bug.
- **Cause:** `store.save_pending` dropped every held layout whose module file did not exist, and `write_layout` returned False for a missing file.
- **Fix:** `set_pending_layout` records `had_file` (whether the file existed when the change was held); `save_pending` makes the file at Save when it did not exist (`write_layout(..., create=True)` goes through `store.update`); a file that vanished after being held is still reported.
- **Spec:** 05 S133

Fix diff (`git show 131c7771 -- gremlin/modules/store.py`):

````diff
diff --git a/gremlin/modules/store.py b/gremlin/modules/store.py
index 26967c6c..36303b65 100644
--- a/gremlin/modules/store.py
+++ b/gremlin/modules/store.py
@@ -1008,2 +1008,3 @@ def write_layout(
     names: dict[str, str] | None = None,
+    create: bool = False,
 ) -> bool:
@@ -1012,6 +1013,8 @@ def write_layout(
     key. layout None leaves the layout as it is (names only). False when the
-    device has no module file or it is damaged (said in the error dialog);
+    device has no module file (unless create: it is made, with its folder, as
+    every first write does) or it is damaged (said in the error dialog);
     raises OSError when the write failed."""
     path = _layout_path(guid, device_name)
-    if path is None or not path.is_file():
+    make = create and bool(device_name) and (path is None or not path.is_file())
+    if not make and (path is None or not path.is_file()):
         return False
@@ -1030,2 +1033,5 @@ def write_layout(
 
+    if make:
+        return update(device_name, guid, change, who)
+    assert path is not None
     return update_path(path, change, who)
@@ -1093,2 +1099,7 @@ def _file_names(guid: str, device_name: str) -> dict[str, str]:
 
+def _file_exists(guid: str, device_name: str) -> bool:
+    path = _layout_path(guid, device_name)
+    return path is not None and path.is_file()
+
+
 def set_pending_layout(
@@ -1108,2 +1119,5 @@ def set_pending_layout(
         "names": {},
+        # The module file is made at Save when it didn't exist when this
+        # change was first held (05 S133); one that vanished since is said.
+        "had_file": _file_exists(guid, device_name),
     }
@@ -1168,4 +1182,5 @@ def save_pending(who: str = "Device Bindings") -> int:
     one write (one History entry each). Returns how many files were written.
-    A device whose file is gone or damaged (said in the error dialog) is
-    dropped; a failed write stays held and its OSError is raised after the
+    A device with no file yet gets one (05 S133). A device whose file is gone
+    (it had one when the change was held) or damaged (said in the error
+    dialog) is dropped; a failed write stays held and its OSError is raised after the
     others were tried."""
@@ -1176,3 +1191,8 @@ def save_pending(who: str = "Device Bindings") -> int:
         path = _layout_path(entry["guid"], entry["device_name"])
-        if path is None or not path.is_file():
+        never_made = (
+            not entry.get("had_file", True)
+            and bool(entry["device_name"])
+            and entry["layout"] is not None
+        )
+        if not never_made and (path is None or not path.is_file()):
             _pending.pop(key, None)
@@ -1194,2 +1214,3 @@ def save_pending(who: str = "Device Bindings") -> int:
                 names=entry["names"] or None,
+                create=never_made,
             ):
@@ -1855,2 +1876,3 @@ def _layer_refs(doc: object) -> set[str]:
         return refs
+
     def walk(value: object) -> None:
````

- **Test:** `test/unit/test_keyboard_layout.py::test_a_key_is_kept_when_the_keyboard_has_no_module_file_yet`; for Device Bindings `test/unit/test_device_bindings_layout_held.py` (commit c209e43e).

Test diff (`git show 131c7771 -- test/unit/test_keyboard_layout.py`):

````diff
diff --git a/test/unit/test_keyboard_layout.py b/test/unit/test_keyboard_layout.py
index 4855f423..893e180e 100644
--- a/test/unit/test_keyboard_layout.py
+++ b/test/unit/test_keyboard_layout.py
@@ -374,2 +374,24 @@ def test_a_key_with_no_actions_is_kept_at_save_and_reopen(
 
+def test_a_key_is_kept_when_the_keyboard_has_no_module_file_yet(
+    page: KeyboardLayoutModel, modules: Path, tmp_path: Path
+) -> None:
+    """SJ-01 regression (journey j11 seed 4): with no Keyboard module file,
+    File > Save made the file and kept the added key (05 S133)."""
+    import json
+
+    from gremlin.modules import store
+
+    assert not store.module_file("Keyboard", str(dill.UUID_Keyboard)).exists()
+    _add(page, A)
+    assert store.has_pending()
+    again = _save_and_reopen(tmp_path / "p.xml")
+    try:
+        assert _keys(again) == [key_row(A)]
+        written = store.module_file("Keyboard", str(dill.UUID_Keyboard))
+        doc = json.loads(written.read_text(encoding="utf-8"))
+        assert doc["layout"]["order"] == [f"key:{A[0]}"]
+    finally:
+        again.deleteLater()
+
+
 def test_discard_drops_an_unsaved_added_key(
````

Test diff (`git show c209e43e -- test/unit/test_device_bindings_layout_held.py`):

````diff
diff --git a/test/unit/test_device_bindings_layout_held.py b/test/unit/test_device_bindings_layout_held.py
index 5d05d4ad..db05ca4e 100644
--- a/test/unit/test_device_bindings_layout_held.py
+++ b/test/unit/test_device_bindings_layout_held.py
@@ -199,2 +199,23 @@ def test_missing_file_at_save_is_said(device: Path, notes: list) -> None:
 
+def test_device_with_no_file_yet_gets_one_at_save(
+    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, notes: list
+) -> None:
+    """05 S133 pattern on Device Bindings: no module file when the layout was
+    held; File > Save makes it and the layout is read back."""
+    folder = tmp_path / "modules"
+    folder.mkdir()
+    monkeypatch.setattr(store, "folder", lambda: folder)
+    monkeypatch.setattr(history_modules, "note_write", lambda *a, **k: None)
+    store.discard_pending()
+    try:
+        assert not store.module_file(NAME, GUID).is_file()
+        store.set_pending_layout(GUID, HELD, None, NAME)
+        assert store.save_pending() == 1
+        assert not store.has_pending()
+        assert not [n for n in notes if n[0] == "error"]
+        assert store.read_layout(GUID, NAME) == store.normalize_layout(HELD)
+    finally:
+        store.discard_pending()
+
+
 def test_hardware_page_drops_steps_on_replaced() -> None:
````

## KBD-FIRST-LOAD: The Keyboard page opens without the saved groups and key order, and the next edit overwrites the file

- **Status:** fixed on rust-port in 4f0142e7 (2026-12-12 02:21); also closed in the Rust model
- **Affects:** main Python repo (`gremlin/ui/keyboard_layout.py` at 23a1a322)
- **Symptom / how to trigger:** Open the Keyboard page after a start: saved groups and order are missing; the next edit writes the partial store over the module file.
- **Cause:** Nothing loaded the Keyboard store at start-up (only a Discard or a replaced file did).
- **Fix:** `KeyboardLayoutModel.__init__` calls `_STORE.load()` before its first `_rebuild()`.
- **Spec:** 05 S131

Fix diff (`git show 4f0142e7 -- gremlin/ui/keyboard_layout.py`):

````diff
diff --git a/gremlin/ui/keyboard_layout.py b/gremlin/ui/keyboard_layout.py
index 170cc9b2..8fb3e3e7 100644
--- a/gremlin/ui/keyboard_layout.py
+++ b/gremlin/ui/keyboard_layout.py
@@ -421,2 +421,5 @@ class KeyboardLayoutModel(ControlLayoutModel):
         )
+        # Nothing else loads the store at start-up (05 S131): without this the
+        # page opened empty and the next edit wrote that over the file.
+        _STORE.load()
         self._rebuild()
````

- **Test:** `test/unit/test_keyboard_first_load.py` (new).

Test diff (`git show 4f0142e7 -- test/unit/test_keyboard_first_load.py`):

````diff
diff --git a/test/unit/test_keyboard_first_load.py b/test/unit/test_keyboard_first_load.py
new file mode 100644
index 00000000..1459db52
--- /dev/null
+++ b/test/unit/test_keyboard_first_load.py
@@ -0,0 +1,73 @@
+# -*- coding: utf-8; -*-
+# SPDX-License-Identifier: GPL-3.0-only
+
+"""The Keyboard page shows the module file's groups and key order the first
+time it opens, and a first edit keeps them in the file (05 S131).
+
+Nothing else loads the store at start-up (only a Discard or a replaced file
+does), so the page opened empty and the next edit wrote that partial store
+over the file.
+
+Spec: 05 S131.
+"""
+
+from __future__ import annotations
+
+import json
+from collections.abc import Iterator
+from pathlib import Path
+
+import pytest
+
+from gremlin import shared_state
+from gremlin.modules import store
+from gremlin.profile import Profile
+from gremlin.ui.keyboard_layout import KeyboardLayoutModel, keyboard_store
+from test.unit._device_folders import put_module
+
+LAYOUT = {"groups": ["Fn"], "order": ["key:30"], "group_of": {"key:30": "Fn"}}
+
+
+@pytest.fixture
+def opened(
+    qapp: object, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
+) -> Iterator[Path]:
+    folder = tmp_path / "modules"
+    folder.mkdir()
+    monkeypatch.setattr(store, "folder", lambda: folder)
+    path = put_module(folder, "Keyboard", {"name": "Keyboard", "layout": LAYOUT})
+    old = shared_state.current_profile
+    shared_state.current_profile = Profile()
+    store.discard_pending("")
+    # A start-up store: nothing loaded.
+    keyboard_store().__init__()
+    try:
+        yield path
+    finally:
+        store.discard_pending("")
+        keyboard_store().load()
+        shared_state.current_profile = old
+
+
+def test_first_open_shows_the_saved_groups(opened: Path) -> None:
+    model = KeyboardLayoutModel()
+    try:
+        assert [g["name"] for g in model.groups] == ["", "Fn"]
+    finally:
+        model.endPane()
+        model.deleteLater()
+
+
+def test_first_edit_keeps_the_saved_groups_in_the_file(opened: Path) -> None:
+    model = KeyboardLayoutModel()
+    try:
+        keyboard_store()._names[30] = "Fire"
+        keyboard_store()._save()
+        store.save_pending()
+        layout = json.loads(opened.read_text(encoding="utf-8"))["layout"]
+        assert layout["groups"] == ["Fn"]
+        assert layout["order"] == ["key:30"]
+        assert layout["group_of"] == {"key:30": "Fn"}
+    finally:
+        model.endPane()
+        model.deleteLater()
````

## RACE-OSCCARD: OSC card line: a late throttle timer shows a second line within 250 ms

- **Status:** logged only for Python: fixed in the Rust rules in 4de31b3e (2026-12-12 02:03; `CardStatus::on_message`, `Effect::StopThrottle`). The commit's only Python change is the test.
- **Affects:** main Python repo (`gremlin/ui/osc_card_status.py` exists at 23a1a322; the frozen copy is `native/crates/ui/src/osc_monitor_window/testdata/frozen_osc_card_status.py`)
- **Symptom / how to trigger:** Under CPU load the Home OSC card flooded with messages shows lines closer than the 250 ms throttle (7 changes in 1.15 s, gaps of 0-15 ms).
- **Cause:** A message that shows at once (throttle window over) does not stop a throttle timer that is still armed; the stale timer's queued call then shows the next message a few ms later.
- **Fix:** When a message is shown at once, stop the armed throttle timer (and move the throttle stamp). Rust: `CardStatus::on_message` returns `Effect::StopThrottle`. Python: in `OscCardStatus`'s incoming-message handler, call `self._throttle_timer.stop()` on the immediate-show path.
- **Spec:** 09 S176

- **Test:** `test/unit/test_osc_card_status.py` (flood test waits for the real-time timer and counts the window from when the line showed); the Rust test is a stepped-clock flood with late timer delivery.

Test diff (`git show 4de31b3e -- test/unit/test_osc_card_status.py`):

````diff
diff --git a/test/unit/test_osc_card_status.py b/test/unit/test_osc_card_status.py
index d54f0d08..f61877a3 100644
--- a/test/unit/test_osc_card_status.py
+++ b/test/unit/test_osc_card_status.py
@@ -15,2 +15,3 @@ from __future__ import annotations
 
+import time
 from typing import Any
@@ -120,3 +121,9 @@ def test_flood_is_throttled_to_250ms_showing_newest(
     seen: list[str] = []
-    s.changed.connect(lambda: seen.append(s.text))
+    shown_at: list[float] = []
+
+    def changed() -> None:
+        seen.append(s.text)
+        shown_at.append(time.monotonic())
+
+    s.changed.connect(changed)
     _msg(rt, "/a", 1)
@@ -127,6 +134,15 @@ def test_flood_is_throttled_to_250ms_showing_newest(
     assert seen == ["From 192.168.1.20: /a 1"]
-    rust_osc.pump(400)
+    # The throttle's timer runs in real time: wait for it (a busy PC makes it late),
+    # then check what it showed and that it kept 250 ms after the first line.
+    deadline = time.monotonic() + 5.0
+    while len(seen) < 2 and time.monotonic() < deadline:
+        rust_osc.pump(20)
+    rust_osc.pump(100)
     assert seen[-1] == "From 192.168.1.20: /a 49"
     assert len(seen) == 2
-    # After the throttle window a message shows at once again.
+    assert shown_at[1] - shown_at[0] >= 0.249, shown_at
+    # After the throttle window a message shows at once again. The window counts
+    # from when /a 49 showed (its timer can come late on a busy PC), not the pumps.
+    while time.monotonic() - shown_at[-1] < 0.3:
+        rust_osc.pump(20)
     _msg(rt, "/a", 50)
````

## AE-CONDITION-1: A removed Joystick condition's editor keeps following device names

- **Status:** fixed on rust-port in 9a7381ce (2026-12-11 23:29)
- **Affects:** main Python repo, but in other files: at 23a1a322 the code is in `action_plugins/condition/condition.py:766` (`signal.deviceNamesChanged.connect(self._follow_names)`) and `action_plugins/condition/__init__.py:291` (`removeCondition`); `action_plugins/condition/model.py` (where the commit's hunk is) is a port-era split of those files, so apply the idea by hand.
- **Symptom / how to trigger:** Remove a Joystick condition: its editor still emits `statesChanged` and logs "No device with guid ... exists" for each unplugged stick.
- **Cause:** `removeCondition` drops the data condition but not its wrapper model, whose `deviceNamesChanged` connection stays alive.
- **Fix:** `removeCondition` pops the wrapper from the model table and calls a new `dispose()`; `JoystickConditionModel.dispose()` disconnects `_follow_names`.
- **Spec:** 05 S140

Fix diff (`git show 9a7381ce -- action_plugins/condition/model.py`):

````diff
diff --git a/action_plugins/condition/model.py b/action_plugins/condition/model.py
index 24afd3c4..9f44eeae 100644
--- a/action_plugins/condition/model.py
+++ b/action_plugins/condition/model.py
@@ -245,2 +245,5 @@ class AbstractConditionModel(QtCore.QObject):
 
+    def dispose(self) -> None:
+        """The condition left the list: its editor stops following anything."""
+
     def _on_changed(self, what: str) -> None:
@@ -374,2 +377,6 @@ class JoystickConditionModel(AbstractConditionModel):
 
+    def dispose(self) -> None:
+        if shiboken6.isValid(self):
+            signal.deviceNamesChanged.disconnect(self._follow_names)
+
     def _joystick(self) -> ca.JoystickCondition:
@@ -544,3 +551,10 @@ class ConditionModel(ActionModel):
 
-        del self._data.conditions[index]
+        conditions = self._data.conditions
+        removed = conditions[index] if -len(conditions) <= index else None
+        del conditions[index]
+        # Its editor no longer follows device names (a removed Joystick
+        # condition kept logging for an unplugged stick).
+        gone = self._condition_models.pop(id(removed), None)
+        if gone is not None:
+            gone.dispose()
         note_edit()
````

- **Test:** `test/unit/test_condition_removed_editor.py::test_a_removed_condition_editor_stops_following_names` (new).

## MR-PAUSE: The Macro recorder's first pause of a second recording is measured from the previous recording

- **Status:** fixed on rust-port in 13174a68 (2026-12-11 23:28); found by the Rust Macro editor golden
- **Affects:** main Python repo (`gremlin/ui/util.py` `MacroRecorder`, `_last_event_time` at lines 371 and 563 at 23a1a322)
- **Symptom / how to trigger:** With record timings on, the first step of a second recording gets a pause measured from the last step of the first recording.
- **Cause:** `MacroRecorder.start` did not reset `_last_event_time`.
- **Fix:** `start` sets `self._last_event_time = 0`.
- **Spec:** 05 S116 (spec silent on pauses; section 10 MR-pause)

Fix diff (`git show 13174a68 -- gremlin/ui/util.py`):

````diff
diff --git a/gremlin/ui/util.py b/gremlin/ui/util.py
index 917f6f42..d9378a5f 100644
--- a/gremlin/ui/util.py
+++ b/gremlin/ui/util.py
@@ -399,2 +399,4 @@ class MacroRecorder:
         self._axis_recordings = {}
+        # A new recording has no step before its first one, so no pause.
+        self._last_event_time = 0
         self._is_recording = True
````

- **Test:** `test/unit/test_macro_recorder_first_pause.py::test_second_recording_has_no_pause_before_its_first_step` (new).

Test diff (`git show 13174a68 -- test/unit/test_macro_recorder_first_pause.py`):

````diff
diff --git a/test/unit/test_macro_recorder_first_pause.py b/test/unit/test_macro_recorder_first_pause.py
new file mode 100644
index 00000000..b26e00ac
--- /dev/null
+++ b/test/unit/test_macro_recorder_first_pause.py
@@ -0,0 +1,58 @@
+# -*- coding: utf-8; -*-
+
+# SPDX-License-Identifier: GPL-3.0-only
+
+"""A new recording starts without a pause: the first step of a second recording
+is not timed from the last step of the first one (found by the Rust port's
+Macro editor golden, 05 section 10)."""
+
+from __future__ import annotations
+
+from types import SimpleNamespace
+
+import pytest
+
+import gremlin.ui.util as ui_util
+from gremlin.macro import PauseAction
+from gremlin.types import InputType
+
+
+class _Signal:
+    def connect(self, callback: object) -> None:
+        pass
+
+    def disconnect(self, callback: object) -> None:
+        pass
+
+
+def test_second_recording_has_no_pause_before_its_first_step(
+    monkeypatch: pytest.MonkeyPatch,
+) -> None:
+    listener = SimpleNamespace(
+        keyboard_event=_Signal(), mouse_event=_Signal(), joystick_event=_Signal()
+    )
+    monkeypatch.setattr(
+        ui_util, "event_handler", SimpleNamespace(EventListener=lambda: listener)
+    )
+    monkeypatch.setattr(ui_util.shared_state, "hold_input_highlighting", lambda h: None)
+    monkeypatch.setattr(
+        ui_util.shared_state, "release_input_highlighting", lambda h: None
+    )
+    now = [1_000_000_000]
+    monkeypatch.setattr(ui_util, "time", SimpleNamespace(monotonic_ns=lambda: now[0]))
+    steps: list[object] = []
+    recorder = ui_util.MacroRecorder(steps.append)
+    marker = object()
+
+    recorder.start([InputType.Keyboard], True)
+    recorder._append_recorded(marker)  # type: ignore[arg-type]
+    recorder.stop()
+    assert steps == [marker]
+
+    now[0] += 60_000_000_000
+    steps.clear()
+    recorder.start([InputType.Keyboard], True)
+    recorder._append_recorded(marker)  # type: ignore[arg-type]
+    recorder.stop()
+    assert not any(isinstance(s, PauseAction) for s in steps)
+    assert steps == [marker]
````

## BATCH3-SEARCH-READ-RACE: Search index: an older read of a part can replace a newer one; a problem can be listed twice

- **Status:** fixed on rust-port in 620d08ac (2026-12-11 21:21), found by the Rust port of the Search index
- **Affects:** main Python repo (`gremlin/search_index.py`)
- **Symptom / how to trigger:** Two quick saves can leave the first save's rows in the index; a re-read running when a build starts can list the same unreadable file twice.
- **Cause:** Reads of a part (`_reread`, `_add`, the open profile's refresh) stored their result in whatever order they finished.
- **Fix:** Each read takes a ticket when it starts (`_ticket`); `_take_file` refuses a result older than the one shown; `_note_problem` records a part's problem once; the open part survives a build restart.
- **Spec:** 01 S157, D-01-SEARCH-INDEX

Fix diff (`git show 620d08ac -- gremlin/search_index.py`):

````diff
diff --git a/gremlin/search_index.py b/gremlin/search_index.py
index 0eb00a6e..77a4d548 100644
--- a/gremlin/search_index.py
+++ b/gremlin/search_index.py
@@ -346,2 +346,7 @@ class SearchIndex:
         self._generation = 0
+        # Read order: each read of a part takes a ticket when it starts; an
+        # older read never replaces a newer one (01 S157, 2026-12-11).
+        self._tickets = 0
+        self._open_ticket = 0
+        self._file_tickets: dict[str, int] = {}
         self._idle = threading.Event()
@@ -420,3 +425,4 @@ class SearchIndex:
             sources = dict(self._sources)
-            self._parts = {}
+            # The open part stays: the newest open rows win by ticket.
+            self._parts = {k: v for k, v in self._parts.items() if k == "open"}
         self._stop = threading.Event()
@@ -440,2 +446,3 @@ class SearchIndex:
         debounced by the caller); None: no open profile."""
+        ticket = self._ticket()  # taken while the caller holds the profile
         rows: list[SearchRow] = []
@@ -451,2 +458,5 @@ class SearchIndex:
         with self._lock:
+            if ticket < self._open_ticket:
+                return
+            self._open_ticket = ticket
             self._open_key = key
@@ -456,2 +466,22 @@ class SearchIndex:
 
+    def _ticket(self) -> int:
+        with self._lock:
+            self._tickets += 1
+            return self._tickets
+
+    def _take_file(self, path: Path, ticket: int, rows: list[SearchRow]) -> bool:
+        """Sets a file's part unless a newer read of it is shown (lock held)."""
+        key = refs.path_key(path)
+        if self._file_tickets.get(key, 0) > ticket:
+            return False
+        self._file_tickets[key] = ticket
+        self._parts[f"file:{key}"] = rows
+        return True
+
+    def _note_problem(self, shown: str, problem: tuple[str, str] | None) -> None:
+        """A part's problem is recorded once (lock held)."""
+        self._unreadable = [u for u in self._unreadable if u[0] != shown]
+        if problem is not None:
+            self._unreadable.append(problem)
+
     def file_saved(self, path: Path | str) -> threading.Thread | None:
@@ -467,9 +497,8 @@ class SearchIndex:
     def _reread(self, path: Path) -> None:
+        ticket = self._ticket()
         rows, problem = self._file(path) if path.is_file() else ([], None)
-        shown = str(path)
         with self._lock:
-            self._parts[f"file:{refs.path_key(path)}"] = rows
-            self._unreadable = [u for u in self._unreadable if u[0] != shown]
-            if problem is not None:
-                self._unreadable.append(problem)
+            if not self._take_file(path, ticket, rows):
+                return
+            self._note_problem(str(path), problem)
             self._assemble()
@@ -519,3 +548,4 @@ class SearchIndex:
                     return
-                self._add(generation, f"file:{refs.path_key(path)}", *self._file(path))
+                ticket = self._ticket()
+                self._add(generation, path, ticket, *self._file(path))
                 if clock.monotonic() - last >= _NOTIFY_EVERY_S:
@@ -532,3 +562,3 @@ class SearchIndex:
                     rows, problem = [], (name, str(exc) or type(exc).__name__)
-                self._add(generation, f"source:{name}", rows, problem)
+                self._add(generation, name, 0, rows, problem)
         finally:
@@ -554,3 +584,4 @@ class SearchIndex:
         generation: int,
-        part: str,
+        part: Path | str,
+        ticket: int,
         rows: list[SearchRow],
@@ -558,2 +589,4 @@ class SearchIndex:
     ) -> None:
+        """A build's part: a file (Path, with its read ticket) or a source
+        (its name)."""
         with self._lock:
@@ -561,5 +594,8 @@ class SearchIndex:
                 return
-            self._parts[part] = rows
+            if isinstance(part, Path):
+                if self._take_file(part, ticket, rows):
+                    self._note_problem(str(part), problem)
+            else:
+                self._parts[f"source:{part}"] = rows
+                self._note_problem(part, problem)
             self._done += 1
````

- **Test:** `test/unit/test_search_index.py`: `test_two_quick_saves_keep_the_second_saves_rows`, `test_a_build_reading_a_file_loses_to_a_newer_save`, `test_reread_running_when_a_build_starts_lists_the_problem_once`.

Test diff (`git show 620d08ac -- test/unit/test_search_index.py`):

````diff
diff --git a/test/unit/test_search_index.py b/test/unit/test_search_index.py
index f7d70029..654a8241 100644
--- a/test/unit/test_search_index.py
+++ b/test/unit/test_search_index.py
@@ -418 +418,88 @@ def test_refresh_sources_reads_a_source_again(folder: pathlib.Path) -> None:
     assert len([r for r in index.rows() if r.source_name == "Plug"]) == 2
+
+
+# --- read order: an older read never replaces a newer one (01 S157, 2026-12-11) ---
+
+
+def _hold_calls(
+    index: SearchIndex,
+    plan: dict[tuple[str, int], tuple[threading.Event, threading.Event]],
+) -> dict[str, int]:
+    """Replaces index._file: the n-th read of a file named in `plan` says it
+    has started (first event), waits until released (second), then answers
+    with rows whose input id is the call's number and, for bad.xml, a
+    problem."""
+    calls: dict[str, int] = {}
+    guard = threading.Lock()
+
+    def fake(path: pathlib.Path) -> tuple[list[SearchRow], tuple[str, str] | None]:
+        with guard:
+            calls[path.name] = number = calls.get(path.name, 0) + 1
+        held = plan.get((path.name, number))
+        if held is not None:
+            held[0].set()
+            assert held[1].wait(_WAIT_S)
+        problem = (str(path), "broken") if path.name == "bad.xml" else None
+        return [] if problem else [_row(number, source_name=path.stem)], problem
+
+    index._file = fake  # type: ignore[method-assign]
+    return calls
+
+
+def test_two_quick_saves_keep_the_second_saves_rows(folder: pathlib.Path) -> None:
+    index = _index(folder)
+    started, release = threading.Event(), threading.Event()
+    _hold_calls(index, {("a.xml", 1): (started, release)})
+    first = index.file_saved(folder / "a.xml")
+    assert first is not None
+    assert started.wait(_WAIT_S)
+    second = index.file_saved(folder / "a.xml")
+    assert second is not None
+    second.join(_WAIT_S)
+    assert not second.is_alive()
+    release.set()  # the first read ends last
+    first.join(_WAIT_S)
+    assert not first.is_alive()
+    assert [r.input_id for r in index.rows() if r.source_name == "a"] == [2]
+
+
+def test_a_build_reading_a_file_loses_to_a_newer_save(folder: pathlib.Path) -> None:
+    index = _index(folder)
+    started, release = threading.Event(), threading.Event()
+    _hold_calls(index, {("a.xml", 1): (started, release)})
+    index.build(open_profile=None)  # its read of a.xml waits
+    assert started.wait(_WAIT_S)
+    saved = index.file_saved(folder / "a.xml")
+    assert saved is not None
+    saved.join(_WAIT_S)
+    release.set()
+    assert index.wait(_WAIT_S)
+    assert [r.input_id for r in index.rows() if r.source_name == "a"] == [2]
+
+
+def test_reread_running_when_a_build_starts_lists_the_problem_once(
+    folder: pathlib.Path,
+) -> None:
+    index = _index(folder)
+    re_started, re_release = threading.Event(), threading.Event()
+    build_started, build_release = threading.Event(), threading.Event()
+    _hold_calls(
+        index,
+        {
+            ("bad.xml", 1): (re_started, re_release),
+            ("bad.xml", 2): (build_started, build_release),
+        },
+    )
+    reread = index.file_saved(folder / "bad.xml")
+    assert reread is not None
+    assert re_started.wait(_WAIT_S)
+    index.build(open_profile=None)
+    assert build_started.wait(_WAIT_S)
+    re_release.set()  # the re-read writes after the build's reset...
+    reread.join(_WAIT_S)
+    assert not reread.is_alive()
+    build_release.set()  # ...and the build then reports the same file
+    assert index.wait(_WAIT_S)
+    bad = str(folder / "bad.xml")
+    assert [p for p, _ in index.status()["unreadable"]].count(bad) == 1
+
````

## BATCH3-SEARCH-REGEX-OVERFLOW: Search: a regex repeat count of 2**32 or more raises an uncaught OverflowError

- **Status:** fixed on rust-port in 620d08ac
- **Affects:** main Python repo (`gremlin/search_query.py` `parse`)
- **Symptom / how to trigger:** Typing `a{4294967296}` as a regular expression raises out of the query parser instead of showing "Not a valid pattern".
- **Cause:** `re.compile` raises `OverflowError`, and `parse` caught only `re.error`.
- **Fix:** `except (re.error, OverflowError)`.
- **Spec:** 01 S157-S170 (S169 error line)

Fix diff (`git show 620d08ac -- gremlin/search_query.py`):

````diff
diff --git a/gremlin/search_query.py b/gremlin/search_query.py
index 897ff324..7fe5313f 100644
--- a/gremlin/search_query.py
+++ b/gremlin/search_query.py
@@ -334,3 +334,3 @@ def parse(
                 pattern = _compile(value, case, word, regex)
-            except re.error as err:
+            except (re.error, OverflowError) as err:  # a repeat of 2**32+ overflows
                 return Query(text, (), case, word, regex, f"Not a valid pattern: {err}")
````

- **Test:** `test/unit/test_search_query.py::test_huge_repeat_count_is_a_bad_pattern_not_a_crash`.

Test diff (`git show 620d08ac -- test/unit/test_search_query.py`):

````diff
diff --git a/test/unit/test_search_query.py b/test/unit/test_search_query.py
index 6ca81bc9..688da9a4 100644
--- a/test/unit/test_search_query.py
+++ b/test/unit/test_search_query.py
@@ -76,2 +76,10 @@ def test_bad_regex_gives_error_not_crash() -> None:
 
+def test_huge_repeat_count_is_a_bad_pattern_not_a_crash() -> None:
+    """A repeat count of 2**32 or more made re.compile raise OverflowError."""
+    q = sq.parse("a{4294967296}", regex=True)
+    assert q.error.startswith("Not a valid pattern: ")
+    assert q.terms == ()
+    assert sq.match(row(), q) is None
+
+
 def test_exact_beats_word_start_beats_contiguous_beats_scattered() -> None:
````

## BATCH3-SEARCH-PACK-DEFLATE: A saved-setup pack with a corrupt deflate member raises zlib.error

- **Affects:** main Python repo (`gremlin/device_library.py` `_read_pack`)
- **Symptom / how to trigger:** The pack fails with an uncaught `zlib.error` instead of the reason "It is damaged."
- **Cause:** `_read_pack` did not catch `zlib.error`.
- **Fix:** Import `zlib` and answer "It is damaged." on `zlib.error`.
- **Spec:** 01 S157-S170; 10 (damaged pack, S60 in the code comment)

Fix diff (`git show 620d08ac -- gremlin/device_library.py`):

````diff
diff --git a/gremlin/device_library.py b/gremlin/device_library.py
index 9ab60309..daca9bd6 100644
--- a/gremlin/device_library.py
+++ b/gremlin/device_library.py
@@ -46,2 +46,3 @@ import uuid
 import zipfile
+import zlib
 from collections.abc import Callable, Iterator
@@ -1376,2 +1377,5 @@ def _read_pack(data: bytes | Path) -> dict | str:
             return got
+    except zlib.error:
+        # A member's deflate stream is corrupt: a damaged member (S60).
+        return "It is damaged."
     except (OSError, ValueError, RecursionError, zipfile.BadZipFile, KeyError) as exc:
````

- **Test:** `test/unit/test_device_library_LS_store.py::test_a_pack_with_a_corrupt_deflate_member_says_it_is_damaged`.

Test diff (`git show 620d08ac -- test/unit/test_device_library_LS_store.py`):

````diff
diff --git a/test/unit/test_device_library_LS_store.py b/test/unit/test_device_library_LS_store.py
index dcb61411..6c71f686 100644
--- a/test/unit/test_device_library_LS_store.py
+++ b/test/unit/test_device_library_LS_store.py
@@ -582 +582,19 @@ def test_the_open_profiles_bindings_are_read_in_memory(lib: dict) -> None:
     assert shared_state.current_profile is opened
+
+
+def test_a_pack_with_a_corrupt_deflate_member_says_it_is_damaged() -> None:
+    """A member whose deflate stream is corrupt raised zlib.error out of
+    _read_pack; it gives the same reason as any other damaged member."""
+    import io
+    import json
+    import zipfile
+
+    head = json.dumps({"format": "gremlin-device", "version": 1, "device": "Stick"})
+    out = io.BytesIO()
+    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as zf:
+        zf.writestr("gmap.json", head + " " * 200)
+    data = bytearray(out.getvalue())
+    # The first member's compressed bytes start after its 30-byte header + name.
+    start = 30 + len("gmap.json")
+    data[start] = 0xFF  # block type 3 is not valid deflate
+    assert library._read_pack(bytes(data)) == "It is damaged."
````

## BATCH3-HELPER-OP-UNHASHABLE: Device helper: a list or dict `op` raises TypeError

- **Affects:** main Python repo (`gremlin/device_helper_protocol.py` `check_request`)
- **Symptom / how to trigger:** `gremlin_device_helper.handle` raises `TypeError: unhashable type` for a non-text operation although the handler is meant never to raise.
- **Cause:** `check_request` looked the op up in a dict (`op not in _NEEDED_STATE`).
- **Fix:** A non-string op is an unknown operation ("error": "unknown operation", each id "refused: unknown operation").
- **Spec:** 12 (unknown-operation statement; HELPER-OP-UNHASHABLE)

Fix diff (`git show 620d08ac -- gremlin/device_helper_protocol.py`):

````diff
diff --git a/gremlin/device_helper_protocol.py b/gremlin/device_helper_protocol.py
index 7d14f758..a499f720 100644
--- a/gremlin/device_helper_protocol.py
+++ b/gremlin/device_helper_protocol.py
@@ -85,4 +85,5 @@ def check_request(req: dict, journal: dict) -> tuple[list[str], dict[str, str]]:
             continue
-        if op not in _NEEDED_STATE:
-            if op in OPS:
+        # A non-string op (list, dict: unhashable) is an unknown operation.
+        if not isinstance(op, str) or op not in _NEEDED_STATE:
+            if isinstance(op, str) and op in OPS:
                 refused[key] = f"refused: {op} takes no devices"
````

- **Test:** `test/unit/test_ssm_helper.py::test_non_string_op_answers_unknown_operation`.

Test diff (`git show 620d08ac -- test/unit/test_ssm_helper.py`):

````diff
diff --git a/test/unit/test_ssm_helper.py b/test/unit/test_ssm_helper.py
index 9997603c..90827906 100644
--- a/test/unit/test_ssm_helper.py
+++ b/test/unit/test_ssm_helper.py
@@ -124,2 +124,22 @@ def test_check_bad_shapes_never_raise() -> None:
 
+@pytest.mark.parametrize("op", [[1], {"a": 1}, 5, None])
+def test_non_string_op_answers_unknown_operation(
+    op: object, tmp_path: pathlib.Path, caplog: pytest.LogCaptureFixture
+) -> None:
+    """A list or dict op (unhashable) answers like any unknown operation
+    instead of raising (fixed 2026-12-11)."""
+    allowed, refused = protocol.check_request({"op": op, "ids": ["X"]}, {})
+    assert allowed == [] and refused == {"X": "refused: unknown operation"}
+    runner = FakeRunner()
+    with caplog.at_level("WARNING"):
+        got = helper.handle({"op": op, "ids": ["X"]}, tmp_path / "j.json", runner)
+    assert got == {
+        "ok": False,
+        "results": {"X": "refused: unknown operation"},
+        "error": "unknown operation",
+    }
+    assert f"Unknown operation {op!r}" in caplog.text
+    assert runner.calls == []
+
+
 def test_protocol_imports_nothing_from_the_program() -> None:
````

## BATCH3-SSM-CONFIGFLAGS: Screen Saver Mode read the wrong device property, so "disabled while still running" never fired

- **Status:** fixed on rust-port in 620d08ac (gap fix: the code differed from the spec); Python and Rust
- **Affects:** main Python repo (`gremlin/device_disable.py` `device_status`: `CM_DRP_CONFIGFLAGS = 0x0A`)
- **Symptom / how to trigger:** A device disabled by pnputil that waits for a restart (ConfigFlags disabled bit set, still running) is not seen as disabled, so enabling it is skipped.
- **Cause:** 0x0A is `CM_DRP_DRIVER`; ConfigFlags is `CM_DRP_CONFIGFLAGS` = 0x0B.
- **Fix:** Module-level `CM_DRP_CONFIGFLAGS = 0x0B`.
- **Spec:** 12 S34, D-12-CONFIGFLAGS-FIX

Fix diff (`git show 620d08ac -- gremlin/device_disable.py`):

````diff
diff --git a/gremlin/device_disable.py b/gremlin/device_disable.py
index b046c8aa..56aefc58 100644
--- a/gremlin/device_disable.py
+++ b/gremlin/device_disable.py
@@ -130,8 +130,20 @@ class Journal:
         self.entries: dict[str, dict[str, str]] = {}
 
+    def _read(self) -> object:
+        """The file's JSON; a PermissionError (Windows refuses a read while
+        another thread swaps the file in) is retried for a bounded time."""
+        gone = threading.Event()
+        for _ in range(SWAP_TRIES - 1):
+            try:
+                with open(self.path, encoding="utf-8") as fh:
+                    return json.load(fh)
+            except PermissionError:
+                clock.wait(gone, SWAP_RETRY_S)
+        with open(self.path, encoding="utf-8") as fh:
+            return json.load(fh)
+
     def load(self) -> Journal:
         try:
-            with open(self.path, encoding="utf-8") as fh:
-                data = json.load(fh)
+            data = self._read()
         except FileNotFoundError:
             data = {}
@@ -201,4 +213,10 @@ StatusReader = Callable[[str], str]
 
 
+# The ConfigFlags device property (cfgmgr32.h CM_DRP_CONFIGFLAGS, 0x0B): 12 S34 counts
+# a device as disabled while its ConfigFlags disabled bit is set. 0x0A (read here until
+# 2026-12-11) is CM_DRP_DRIVER, so a disable waiting for a restart was never seen.
+CM_DRP_CONFIGFLAGS = 0x0B
+
+
 def device_status(device_id: str) -> str:
     """ "enabled" | "disabled" | "not present", read from Windows'
@@ -214,5 +232,4 @@ def device_status(device_id: str) -> str:
     DN_HAS_PROBLEM = 0x00000400
     CM_PROB_DISABLED = 22
-    CM_DRP_CONFIGFLAGS = 0x0A
     CONFIGFLAG_DISABLED = 0x00000001
     cfg = ctypes.WinDLL("cfgmgr32")
````

- **Test:** `test/unit/test_ssm_disable.py::test_device_status_reads_the_configflags_property`.

## CI-REPLUG: The device journal is set aside as .bad when Windows refuses a read during the swap

- **Status:** fixed on rust-port in two commits: e72ac15a (2026-12-11 15:31, the writer's swap) and 620d08ac (2026-12-11 21:21, the reader); test first
- **Affects:** main Python repo (`gremlin/device_disable.py` `Journal.load`, line 130 at 23a1a322, moves the file to `.bad` on any `OSError`)
- **Symptom / how to trigger:** A re-plug test (and, rarely, real use) loses the journal: `Journal.load()` hits a transient `PermissionError` while another thread swaps the file in with `os.replace`, treats it as damaged and moves it to `devices.json.bad`; the journal reads as empty.
- **Cause:** Both sides of the swap fail on Windows while the other holds the file: `Journal.save` (`os.replace`) and `Journal.load` (`open`).
- **Fix:** `Journal._swap_in` retries `os.replace` and `Journal._read` retries the read on `PermissionError`, for a bounded time (`SWAP_TRIES = 40`, `SWAP_RETRY_S = 0.025`, `clock.wait`), then raises as before.
- **Spec:** 12 S22

Fix diff (`git show e72ac15a -- gremlin/device_disable.py`):

````diff
diff --git a/gremlin/device_disable.py b/gremlin/device_disable.py
index 04b7fe3f..b046c8aa 100644
--- a/gremlin/device_disable.py
+++ b/gremlin/device_disable.py
@@ -117,2 +117,7 @@ def key_path() -> str:
 
+# Journal.save: tries (and the gap between them) to swap the new file in.
+SWAP_TRIES = 40
+SWAP_RETRY_S = 0.025
+
+
 class Journal:
@@ -159,2 +164,15 @@ class Journal:
             os.fsync(fh.fileno())
+        self._swap_in(temp)
+
+    def _swap_in(self, temp: str) -> None:
+        """os.replace, retried for a bounded time: on Windows it is refused
+        (PermissionError) while the helper, or a virus scanner, has the
+        journal open for reading at that moment."""
+        gone = threading.Event()
+        for _ in range(SWAP_TRIES - 1):
+            try:
+                os.replace(temp, self.path)
+                return
+            except PermissionError:
+                clock.wait(gone, SWAP_RETRY_S)
         os.replace(temp, self.path)
````

Fix diff (`git show 620d08ac -- gremlin/device_disable.py`):

````diff
diff --git a/gremlin/device_disable.py b/gremlin/device_disable.py
index b046c8aa..56aefc58 100644
--- a/gremlin/device_disable.py
+++ b/gremlin/device_disable.py
@@ -131,6 +131,18 @@ class Journal:
 
+    def _read(self) -> object:
+        """The file's JSON; a PermissionError (Windows refuses a read while
+        another thread swaps the file in) is retried for a bounded time."""
+        gone = threading.Event()
+        for _ in range(SWAP_TRIES - 1):
+            try:
+                with open(self.path, encoding="utf-8") as fh:
+                    return json.load(fh)
+            except PermissionError:
+                clock.wait(gone, SWAP_RETRY_S)
+        with open(self.path, encoding="utf-8") as fh:
+            return json.load(fh)
+
     def load(self) -> Journal:
         try:
+            data = self._read()
         except FileNotFoundError:
@@ -202,2 +214,8 @@ StatusReader = Callable[[str], str]
 
+# The ConfigFlags device property (cfgmgr32.h CM_DRP_CONFIGFLAGS, 0x0B): 12 S34 counts
+# a device as disabled while its ConfigFlags disabled bit is set. 0x0A (read here until
+# 2026-12-11) is CM_DRP_DRIVER, so a disable waiting for a restart was never seen.
+CM_DRP_CONFIGFLAGS = 0x0B
+
+
 def device_status(device_id: str) -> str:
@@ -215,3 +233,2 @@ def device_status(device_id: str) -> str:
     CM_PROB_DISABLED = 22
     CONFIGFLAG_DISABLED = 0x00000001
````

- **Test:** `test/unit/test_ssm_replug.py` (e72ac15a) and `test/unit/test_ssm_disable.py::test_a_journal_busy_for_a_moment_is_read_again_not_set_aside` (620d08ac).

Test diff (`git show e72ac15a -- test/unit/test_ssm_replug.py`):

````diff
diff --git a/test/unit/test_ssm_replug.py b/test/unit/test_ssm_replug.py
index 2441bb7b..732f3c9b 100644
--- a/test/unit/test_ssm_replug.py
+++ b/test/unit/test_ssm_replug.py
@@ -364 +364,19 @@ def test_other_controllers_reload_while_one_is_watched(
     assert not dd.devices_switching()
+
+
+def test_the_journal_save_waits_while_a_reader_has_the_file_open(
+    tmp_path: Path,
+) -> None:
+    """Windows refuses the swap while the helper (or a scanner) reads the
+    journal; the save retries for a bounded time instead of failing."""
+    journal = dd.Journal(str(tmp_path / "screen saver mode" / "devices.json"))
+    journal.set(PAD, "Pad", dd.DISABLED)
+    journal.save()
+    journal.set(PAD, "Pad", dd.ENABLED)
+    reader = open(journal.path, encoding="utf-8")
+    threading.Timer(0.2, reader.close).start()
+    try:
+        journal.save()
+    finally:
+        reader.close()
+    assert dd.Journal(journal.path).load().state(PAD) == dd.ENABLED
````

Test diff (`git show 620d08ac -- test/unit/test_ssm_disable.py`):

````diff
diff --git a/test/unit/test_ssm_disable.py b/test/unit/test_ssm_disable.py
index 73692389..cebea303 100644
--- a/test/unit/test_ssm_disable.py
+++ b/test/unit/test_ssm_disable.py
@@ -50,4 +50,4 @@ class FakeConn:
         try:
-            with open(self.journal_file, encoding="utf-8") as fh:
-                journal = json.load(fh)
+            # Read as the program does: retried while a swap is under way.
+            journal = dd.Journal(self.journal_file)._read()
         except FileNotFoundError:
@@ -547,2 +547,27 @@ def test_atomic_save_survives_crash_before_replace(
 
+def test_a_journal_busy_for_a_moment_is_read_again_not_set_aside(
+    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
+) -> None:
+    """Windows refuses a read (PermissionError) while another thread swaps
+    the file in; that is not a damaged journal: read again, keep the file."""
+    path = tmp_path / "j.json"
+    journal = dd.Journal(str(path))
+    journal.set(KB, "Keyboard", "disabled")
+    journal.save()
+    real_open = open
+    refused = [2]
+
+    def busy_open(file: object, *args: object, **kwargs: object) -> IO[str]:
+        if file == str(path) and refused[0]:
+            refused[0] -= 1
+            raise PermissionError(13, "Permission denied")
+        return real_open(file, *args, **kwargs)  # type: ignore[call-overload]
+
+    monkeypatch.setattr("builtins.open", busy_open)
+    assert dd.Journal(str(path)).load().state(KB) == "disabled"
+    monkeypatch.undo()
+    assert path.exists()
+    assert not (tmp_path / "j.json.bad").exists()
+
+
 def test_unreadable_journal_is_kept_aside(tmp_path: Path) -> None:
@@ -832,3 +857,3 @@ class _FakeCfg:
     ) -> int:
-        assert prop == 0x0A  # CM_DRP_CONFIGFLAGS
+        assert prop == 0x0B  # CM_DRP_CONFIGFLAGS (cfgmgr32.h; 0x0A is CM_DRP_DRIVER)
         if self.flags is None:
@@ -853 +878,10 @@ def test_device_status_reads_the_disabled_flag(
     assert dd.device_status(MIC) == expected
+
+
+def test_device_status_reads_the_configflags_property() -> None:
+    """12 S34: a device counts as disabled by its ConfigFlags disabled bit, so the
+    status read asks Windows for CM_DRP_CONFIGFLAGS (cfgmgr32.h: 0x0B), not
+    CM_DRP_DRIVER (0x0A)."""
+    from gremlin import device_disable
+
+    assert device_disable.CM_DRP_CONFIGFLAGS == 0x0B
````

## D-10-SWAP-SCRIPT-REFS: Swap Devices ignored script variables bound to a control the other stick lacks

- **Status:** fixed on rust-port in 620d08ac (user approved option a, 2026-12-11); Python and Rust
- **Affects:** main Python repo (`gremlin/swap_devices.py` `device_references`)
- **Symptom / how to trigger:** Swap's warnings did not list script variables whose bound control the other stick does not have.
- **Cause:** `device_references` walked scripts through the same code as actions, which does not read a script variable's private device fields.
- **Fix:** After the action rows, one row per script variable bound to a stick control (`device_guid`, `input_type`, `input_id`), labelled `Script <name>: <variable>`.
- **Spec:** 10 D-10-SWAP-SCRIPT-REFS

Fix diff (`git show 620d08ac -- gremlin/swap_devices.py`):

````diff
diff --git a/gremlin/swap_devices.py b/gremlin/swap_devices.py
index c0b498d3..f60efda3 100644
--- a/gremlin/swap_devices.py
+++ b/gremlin/swap_devices.py
@@ -101,6 +101,2 @@ def device_references(
     ]
-    holders += [
-        (f"Script {getattr(s, 'name', '') or ''}".strip(), s)
-        for s in getattr(profile.scripts, "scripts", [])
-    ]
     for label, holder in holders:
@@ -110,2 +106,18 @@ def device_references(
             found.append((label, *ref))
+    # Script variables keep their device in private fields the walk above
+    # doesn't read (D-10-SWAP-SCRIPT-REFS): after the action rows, one per
+    # variable bound to a stick control.
+    for script in getattr(profile.scripts, "scripts", []):
+        for name, variable in script.variables.items():
+            device = getattr(variable, "device_guid", None)
+            kind = kind_of(getattr(variable, "input_type", None))
+            number = getattr(variable, "input_id", 0)
+            if (
+                isinstance(device, uuid.UUID)
+                and kind in ("button", "axis", "hat")
+                and isinstance(number, int)
+                and number > 0
+            ):
+                label = f"Script {getattr(script, 'name', '') or ''}".strip()
+                found.append((f"{label}: {name}", device, kind, number))
     return found
````

- **Test:** `test/unit/test_device_library_LW_swap.py::test_references_list_script_variables`, `::test_plan_lists_a_script_variable_the_other_stick_lacks`.

Test diff (`git show 620d08ac -- test/unit/test_device_library_LW_swap.py`):

````diff
diff --git a/test/unit/test_device_library_LW_swap.py b/test/unit/test_device_library_LW_swap.py
index 6fb2bfa8..ae714f01 100644
--- a/test/unit/test_device_library_LW_swap.py
+++ b/test/unit/test_device_library_LW_swap.py
@@ -70,4 +70,11 @@ def sticks(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path) -> dict:
         # The device's photo: the bottom background picture (07 S127).
-        "nodes": [{"id": "bg", "kind": "draw", "shape": "image",
-                   "plane": "background", "src": photo}],
+        "nodes": [
+            {
+                "id": "bg",
+                "kind": "draw",
+                "shape": "image",
+                "plane": "background",
+                "src": photo,
+            }
+        ],
     }
@@ -412 +419,59 @@ def test_other_sticks_keep_the_real_module_file_lookup(sticks: dict) -> None:
     assert store.module_file("Some other stick", other).name == "module.json"
+
+
+# --- script variables (S27, D-10-SWAP-SCRIPT-REFS) ---------------------------------
+
+_SCRIPT_PROFILE = (
+    pathlib.Path(__file__).resolve().parents[2]
+    / "native/crates/core/tests/testdata/profile_script_variable.xml"
+)
+_SCRIPT_FILE = (
+    pathlib.Path(__file__).resolve().parents[1] / "behaviour/scripts/follow_and_tick.py"
+)
+
+
+def _script_profile(tmp_path: pathlib.Path) -> pathlib.Path:
+    """A profile whose script has Follow on Left stick Button 12 and Switch on
+    Right stick Button 2 (Right has no Button 12)."""
+    path = tmp_path / "script_profile.xml"
+    text = _SCRIPT_PROFILE.read_text(encoding="utf-8")
+    path.write_text(text.replace("SCRIPT_PATH", str(_SCRIPT_FILE)), encoding="utf-8")
+    return path
+
+
+def _open_script_profile(
+    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
+) -> gremlin.profile.Profile:
+    """Opened as the current profile: the script's Mode variable reads it."""
+    profile = gremlin.profile.Profile()
+    monkeypatch.setattr(shared_state, "current_profile", profile)
+    profile.from_xml(_script_profile(tmp_path))
+    return profile
+
+
+def test_references_list_script_variables(
+    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
+) -> None:
+    profile = _open_script_profile(tmp_path, monkeypatch)
+    refs = swap_devices.device_references(profile)
+    rows = [(label, str(device).upper(), kind, n) for label, device, kind, n in refs]
+    assert rows == [
+        ("Script Instance 1: Follow", LEFT_ID.upper(), "button", 12),
+        ("Script Instance 1: Switch", RIGHT_ID.upper(), "button", 2),
+    ]
+
+
+def test_plan_lists_a_script_variable_the_other_stick_lacks(
+    sticks: dict, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
+) -> None:
+    profile = _open_script_profile(tmp_path, monkeypatch)
+    plan = library_swap.plan_swap(
+        LEFT, RIGHT, ["bindings"], [pathlib.Path(profile.fpath)]
+    )
+    text = "\n".join(plan["warnings"])
+    assert (
+        "Script Instance 1: Follow in script_profile refers to Left stick Button 12"
+        in text
+    )
+    assert "Right stick has no Button 12" in text
+    assert "Switch" not in text
````

## PARITY-FIX-REFRESH-ORDER: Refresh axes at Run start: one macro per axis, so the order varied

- **Status:** fixed on rust-port in 620d08ac (PARITY-FIX); no test of its own was found in that commit
- **Affects:** main Python repo (`gremlin/input_refresh.py` `RefreshPhysicalInputs.refresh_axes`)
- **Symptom / how to trigger:** Axes re-sent at Run start / mode change could reach the bindings in any order (each macro ran on its own thread).
- **Cause:** One `macro.Macro()` and one `run_macro` per axis.
- **Fix:** All axes in one macro, in order, with `PauseAction(0.0)` between steps, run once.
- **Spec:** 06 S8, 02 S42 (page 02 PARITY-FIX)

Fix diff (`git show 620d08ac -- gremlin/input_refresh.py`):

````diff
diff --git a/gremlin/input_refresh.py b/gremlin/input_refresh.py
index 75eb41f5..f7d8bb1f 100644
--- a/gremlin/input_refresh.py
+++ b/gremlin/input_refresh.py
@@ -31,3 +31,6 @@ class RefreshPhysicalInputs:
         devices = device_initialization.input_devices()
-        macro_manager = macro.MacroManager()
+        # One macro, played in order: a macro each would play on threads of
+        # their own and could reach the bindings in any order. The pauses of
+        # 0 s keep the default delay out from between the steps.
+        refresh = macro.Macro()
         for dev in devices:
@@ -48,4 +51,5 @@ class RefreshPhysicalInputs:
                     continue
-                action = macro.Macro()
-                action.add_action(
+                if refresh.sequence:
+                    refresh.add_action(macro.PauseAction(0.0))
+                refresh.add_action(
                     macro.JoystickAction(
@@ -54,2 +58,3 @@ class RefreshPhysicalInputs:
                 )
-                macro_manager.run_macro(action)
+        if refresh.sequence:
+            macro.MacroManager().run_macro(refresh)
````

- **Test:** none found in the commit.

## AUTOSAVE-LIMIT-FILES: Lowering "autosaves kept per stick" left the dropped autosaves' pack files on disk

- **Status:** fixed on rust-port in 99410d75 (2026-12-11); Python and Rust
- **Affects:** main Python repo (`gremlin/device_library.py` `set_settings`)
- **Symptom / how to trigger:** After lowering the limit in Device Library Settings, the older autosaves left the list but their pack files stayed in the library folder.
- **Cause:** `set_settings` called `_apply_limits(doc)` and ignored the list of removed files it returns.
- **Fix:** Keep `removed = _apply_limits(doc)` and call `_remove_files(removed)` once the list without them is written.
- **Spec:** 10 S19 (D-10-AUTOSAVE)

Fix diff (`git show 99410d75 -- gremlin/device_library.py`):

````diff
diff --git a/gremlin/device_library.py b/gremlin/device_library.py
index 5e4d8ddb..9ab60309 100644
--- a/gremlin/device_library.py
+++ b/gremlin/device_library.py
@@ -624,2 +624,3 @@ def set_settings(values: dict) -> None:
         return
+    removed: list[Path] = []
     with _editing("Changed the Device Library's settings") as doc:
@@ -632,3 +633,5 @@ def set_settings(values: dict) -> None:
             ]
-        _apply_limits(doc)
+        removed = _apply_limits(doc)
+    # Only once the list without them is written (S19).
+    _remove_files(removed)
 
````

- **Test:** `test/unit/test_device_library_FX_gaps.py::test_lowering_the_limit_removes_the_dropped_autosaves_files`.

## PY-RENAME-SCRIPT-NOT-FOUND: renaming a script that is not in the list raises AttributeError

- **Status:** logged only, found by SCRIPTS-OWN (fu21-scripts, 2026-12-12); not fixed (decision 13)
- **Affects:** main Python repo (`gremlin/profile.py` `ScriptManager.rename_script`)
- **Symptom / how to trigger:** rename a script that is not in the list: raises `AttributeError: 'NoneType' object has no attribute 'name' and no __dict__ for setting new attributes`, where `index_of` raises a `GremlinError` for the same case.
- **Cause:** `_find_instance` returns `None` and the code then does `script.name = new_name`.
- **Fix:** raise `GremlinError(f"Unable to find script {path} with name '{old_name}'")`.
- **Test (fails on the old code):** rename a script that is not there and expect the GremlinError text (golden step "rename Nobody" in test/golden_files/make_scripts_owner_expected.py).
- **Spec:** 04 S86
- **Rust pin:** `script_list::tests::renaming_a_script_that_is_not_there_says_what_index_of_says` (Rust differs on purpose)

## PY-SCRIPT-DUPLICATE-LABEL: a script with two variables of the same name fails to load

- **Status:** logged only, found by SCRIPTS-OWN (fu21-scripts, 2026-12-12; reproduced); not fixed (decision 13)
- **Affects:** main Python repo (`gremlin/user_script.py` `Script._take_module`)
- **Symptom / how to trigger:** a user script declaring two variables with the same name fails to load with `AttributeError: 'BoolVariable' object has no attribute 'label'`.
- **Cause:** the duplicate-name log line reads `value.label`, which no variable class has.
- **Fix:** use `value.name`.
- **Test (fails on the old code):** load a script with two variables named `X`; expect it to load (and the duplicate logged).
- **Spec:** 04 S85
- **Rust pin:** `script_list::tests::a_name_made_twice_keeps_its_first_place_and_the_last_data` (Rust differs on purpose)

## PY-BOOL-VARIABLE-NOT-BOOL: a bool script variable holding 1 stops the profile from saving

- **Affects:** main Python repo (`gremlin/user_script.py` `BoolVariable.to_xml`)
- **Symptom / how to trigger:** a bool variable holding `1` counts as valid, but saving raises `ProfileError: Property 'value' has wrong type, got '<class 'int'>' for 'PropertyType.Bool'`, so the profile does not save.
- **Cause:** `is_valid` uses `in [True, False]` (1 == True passes), while `create_property_node` requires a real bool.
- **Fix:** write `bool(value)`.
- **Test (fails on the old code):** set `variable.value = 1` and call `to_xml`; expect `True` written, no error.
- **Spec:** 04 S86
- **Rust pin:** `script_list::tests::a_bool_holding_one_is_written_as_true_where_python_failed_the_save` (Rust differs on purpose)

## PY-HIDHIDE-WATCH-DEVICE-CHANGE-MID-CHECK: a device change during a HidHide watch check ends that pass early

- **Status:** logged only, found by HH-WATCH (fu21-hhwatch 0f8adb806, 2026-12-12); not fixed (decision 13)
- **Affects:** main Python repo, `gremlin/hidhide_watch.py` `device_changed` (sets the module global `_rows = None`) with `_not_hidden` -> `_stick_rows`
- **Symptom:** a device change arriving while a watch check is between reading the rows and `_stick_rows` ends that pass with the debug line "HidHide watch failed" and skips its standing warnings until the next tick.
- **Cause:** `_not_hidden` reads the global `_rows` again after `device_changed` cleared it and passes `None` to `_stick_rows`, which raises.
- **Fix:** take a local copy of the rows for the whole pass and do not store rows read before a device change. Test (fails on the old code): call `device_changed()` between the rows read and `_stick_rows`; the pass still finishes with its warnings.
- **Spec:** none. Rust pin: `rs:drivers::hidhide_watch::tests::a_device_change_during_a_check_is_not_lost`

## PY-LOADED-ACTION-TYPE: An action read from a saved profile keeps the Button input type, so an axis or hat Condition acts like a button after a restart

- **Status:** logged only, found by EARLY-BUGS from commit 99410d75 (fixed on rust-port in 99410d75, 2026-12-11, C-TYPE, Python and Rust, test first); not re-fixed in the main repo
- **Affects:** main Python repo (`gremlin/profile.py` `Library._parse_xml_action` creates each loaded action with `tag_map[type_key]()` (line 1432 at 23a1a322), so `AbstractActionData.__init__` sets `_behavior_type = InputType.JoystickButton` (`gremlin/base_classes.py` line 151); `InputItemBinding.from_xml` (line 2194 at 23a1a322) reads the binding's `behavior` but never gives it to the actions)
- **Symptom / how to trigger:** Make a Condition on an axis binding (or a hat binding), save the profile, restart the program and load it. The Condition now works like a button's: it is evaluated only on press and release, not on every move (axis) or every push (hat), so it does not switch lists as soon as its test changes (05 S145). The same Condition made in the editor in the same session works correctly. Any action that reads `behavior_type` after a load is affected, the Condition's `process_event` match at `action_plugins/condition/__init__.py` line 92 included.
- **Cause:** `_behavior_type` of a loaded action is the constructor default (Button); the file only stores the type on the binding (`<behavior>`), and nothing copies it to the root action or the actions inside it. The editor sets it through `set_behavior_type` when it creates an action, so only loaded profiles go wrong.
- **Fix:** After a binding is read, give its root action and every action inside it the binding's type, without the side effects of `set_behavior_type`:
  - `AbstractActionData.load_behavior_type(behavior)`: sets `_behavior_type` without calling `_handle_behavior_change`.
  - `AbstractActionData.child_behavior(behavior)`: returns `behavior`; `AxisDeltaData` and `HatButtonsData` override it to return `InputType.JoystickButton`, since their children are button actions as the editor makes them.
  - `Library.bind_behavior(root, behavior, where)`: walks the root and its children (`_children` reads `get_actions()[0]`), calls `load_behavior_type(...)` on each, and uses `child_behavior` for the next level. An action shared by bindings of different types (only a hand-edited file) keeps the first type and is logged once as a system warning.
  - `InputItemBinding.from_xml`: after the behavior is read, `if self.behavior is not None: self.input_item.library.bind_behavior(self.root_action, self.behavior, self.input_item.descriptor())`.

  Apply with `git show 99410d75 -- gremlin/profile.py gremlin/base_classes.py action_plugins/axis_delta/__init__.py action_plugins/hat_buttons/__init__.py | git apply --3way` (these four paths only).
- **Test (fails on the old code):** `test/unit/test_loaded_action_input_type.py` (`test_condition_on_an_axis_and_a_hat_takes_their_type`, `test_hat_buttons_holds_button_actions`, `test_axis_delta_holds_button_actions`, `test_an_action_shared_by_two_input_types_keeps_the_first`, `test_load_does_not_change_the_saved_file`) and `test/behaviour/test_condition_axis_hat.py` (axis and hat Conditions after a load). Both files exist on rust-port. The behaviour test uses `test/behaviour/profiles/` and the fake-clock test mode, so in the main repo keep only the unit test, or adapt the behaviour test.
- **Spec:** 05 S164 (decided 2026-12-11, user "approved" (1a); D-05-S164)
- **Rust pin:** `native/crates/core/src/profile_model/tests.rs` `loaded_actions_take_their_bindings_input_type`

## MODEL-RESET-PY: a device model whose reload raises leaves its reset open

- **Status:** logged only, found by MODEL-RESET (2026-12-13) in the Rust port's J3 smoke run; fixed in Rust (`device_model.rs`, `device_list_model.rs`); not re-fixed in the main repo
- **Affects:** `gremlin/ui/device.py` `Device._set_guid` (only `ValueError` is caught between `beginResetModel` and `endResetModel`) and `DeviceListModel._reload_devices` (nothing is caught).
- **Symptom:** after a device read raises anything else, Qt logs "beginResetModel called on Device(...) without calling endResetModel first" at the next change and the views may keep a stale list.
- **Fix:** close the reset in a `finally` (Rust: always `endResetModel`, then report the error).
- **Spec:** none.

## PY-DME-WATCHER-ROW: opening Insert › Shape (or Line) in the Device Mapping Editor can freeze the program

- **Status:** logged only, found by F-SHAPE (2026-12-13, behaviour walk C FAIL F1); fixed on rust-port in the shared QML file; not re-fixed in the main repo. Not run in the Python program: the QML file and Qt (6.11.2) are the same, so the same freeze is expected there (unverified).
- **Affects:** `qml/DialogDeviceMappingEditor.qml` `buildCommandMenus` (`watch(m)`: `_cmdWhyComp.createObject(m.contentItem, { list: m.contentItem })`) and `_cmdWhyComp` (`anchors.fill: parent`).
- **Symptom:** after File › Edit Mapping, opening a command submenu (Insert › Shape, Insert › Line) sends the main thread to 100 % and the window stops answering.
- **Cause:** a Qt Quick Controls Menu adds every item created in its list (its `contentItem`) to its rows, so the watcher was laid out as a row while it filled the list it was laid out in; the ListView's layout never settles.
- **Fix:** create the watcher on the popup's item (`m.contentItem.parent`) and anchor it to the list (`anchors.fill: list`). Test (fails on the old code): open Insert › Shape off-screen and read the window with details within a bounded wait.
- **Spec:** 07 S121, S134 (no behaviour change). Rust pin: `native/crates/app/tests/window_audit.rs` `the_editor_insert_submenus_open_and_the_program_keeps_answering`

## Found by the port, not yet fixed or not traced to code

- PY-SHARED-VJOY-TYPE (CHECK-BC 2026-12-13, J3-SMOKE2 finding B; logged only): a Map to vJoy shared by inputs of different types (only a hand-edited file has one; the golden `test/golden_files/profile/actions_all.xml` `7073f0f2` is an axis action under Axis Delta, Merge Axis and a Button) is rewritten by merely opening its action pane and pressing OK: `action_plugins/map_to_vjoy/MapToVjoyAction.qml` starts `VJoySelector.initialize(vjoyDeviceId, actionBehavior, vjoyInputId)` with the behaviour of the place the pane shows it in (button inside Axis Delta, 05 S164), the picker answers `selectionChanged(1, "button", 3)` and the QML sets `vjoyInputType = "button"`; OK then saves the shared action as a button with `button-inverted` False and drops its axis mode and scaling, for every input that uses it. Rust matches (not a Rust difference). Fix idea, not done: write the type back only when the user picked something (not on `initialize`), or when the saved type already is the behaviour's.

- SEARCH-QUERYERROR-PY (page 01 section 10, 2026-12-11, found by H10): Search's `queryError` is never set; `search_query.parse` records a bad regex in `Query.error` but the Search model never passes it on, so a bad pattern shows no error line (S169). Open in both programs (fix both after the port, D-RUST-PY-GAPS-AFTER-PORT). Main Python repo affected.
- Update retry flag (H4, handover 2026-12-11): after a failed Try Again the retry flag stayed set, so a later plain Check for Updates for that version downloaded without asking. Fixed on the Rust side (`rs:ui::update::tests::a_plain_check_after_a_failed_try_again_offers_and_does_not_download`); the Python `update_model.py` was removed in 5297a58f and the Python code was not traced for this log. Affects the main Python repo if its update model has the same flag; not verified.
- Listener `currentInput` label (handover 2026-12-12-b, H25-LISTENER): one U+FFFF per input and stale text on reopen; follow-up "fix test-first in both" was sent; no fixing commit was found.
- QML TabBar binding loop (SSM-LIST 2026-12-12): opening the Screen Saver Mode window logs `WindowScreenSaverMode.qml:402:9: QML TabBar: Binding loop detected for property "implicitWidth"`. The QML file is the same file both programs load (`qml/WindowScreenSaverMode.qml`, the `ssmTabs` TabBar), so Python's program shows it too; read from the shared QML, not run in Python (no Python hybrid testing). Not changed here (QML is frozen on the port). Test: `test/parity_ui/test_screen_saver_window.py::test_the_window_logs_no_qml_warnings` (strict xfail "shared QML warning; not a Rust difference"). Real cause (W-LOOP2, 2026-12-13, seen live): the style's `TabBar.qml` `implicitWidth` sums the tabs' widths, and the tabs are `_tabs.width / 3`, so the bar's implicitWidth depends on its own width; a layout hint (`Layout.preferredWidth`) does not break it. The Python program has the identical QML and loop. Fixed in the shared file: the bar sets `implicitWidth: parent.width` and the tabs are `_tabs.parent.width / 3`; the Python repo can take the same change.
- Rust-only bugs (no Python counterpart): Map to Keyboard / Macro VK 0, XInput struct layout, large action ids, NaN knot crossing (page 05 SENSITIVITY-WINDOW-PORT), restored curve id.
- Examined by EARLY-BUGS on 2026-12-12: the Python changes in the early port commits b167d75b, a3d6a242, e72ac15a, 9b4f0b2b and 99410d75; PY-LOADED-ACTION-TYPE is the only new entry. Two points stayed unclear and are not entries: the key/endpoint file permissions hardening and the control API's refusal of NaN / Infinity.
