# Gap audit 2026-12-11: page 08 (History, Device Pack, Auto Mapping Tool)

Agent GAP08. Section 10 of `claude/program-map/08-history-pack-automap.md`, every gap still marked open. Already-closed gaps (1-7, 10, 15-17, 19, 21, 23-26, 29-42, 45, 46, AU-41, the struck tracker lines) were skipped. The "Things nothing owns" list is notes on files with no clean-up, not gaps, and was left as it is.

Counts: VALID 5, FIXED 10, STALE 2, USER 0, UNPROVEN 0.

### 08 gap 8 — Restore of an input or a whole profile is not recorded at once
Verdict: FIXED
Proof: Q1 was decided as "change the glossary and help text". `claude/glossary.md:249` ("an input's actions go back into the open profile unsaved and are recorded at the next Save Profile; a whole-profile restore writes a copy next to the profile, which is not recorded (08 Q1)") and `qml/help/tools.js:609-615`; commit d43efe0d "Test-session fixes: History window that stays still, Restore Import, ...".

### 08 gap 9 — Restore of a module file ignores the device-to-file rule
Verdict: FIXED
Proof: `gremlin/ui/history_model.py:599-616` `_restore_target` uses `store.dir_of_id(key)`; `:648` `path = store.module_file_in(folder)`; `:685` `store.write_text(path, text, "History")`. Test `test_history_device_folders.py::test_restore_after_a_rename_finds_the_folder_by_its_id` PASSED.

### 08 gap 11 — Limits applied once per session
Verdict: FIXED
Proof: Q11 was decided as "accept, and say checked at start". `joystick_gremlin.py:938` and `:945` both say "Checked at start."

### 08 gap 12 — History window parses the files on the UI thread
Verdict: VALID (reduced)
Proof: `gremlin/ui/history_model.py:1050-1055` `@QtCore.Slot() def reload(self): self._all = history.entries()`, called from `qml/DialogHistory.qml:108`; `gremlin/history.py:597-640` `_lines` reads and parses the whole file when nothing is cached. Later reads are cached by stat or read only the new lines. The time for a 20 MB file was not measured.

### 08 gap 13 — Moving the history folder leaves old entries behind
Verdict: FIXED
Proof: Q10's second option was built: `joystick_gremlin.py:857-861` "The history of every saved change. Changes saved before the folder is moved stay in the old folder."

### 08 gap 14 — History filters of the Device Mapping Editor and Device Bindings
Verdict: FIXED
Proof: the text already said "Q16 done" but was not struck. `qml/DeviceBindingsPage.qml:632-634` `if (path.length) w.profile = path`; tests `test/unit/test_history_filter_device_mapping_editor.py` and `test/unit/test_history_filter_profile.py` exist.

### 08 gap 18 — "Also claim" keeps going after a failed write
Verdict: FIXED
Proof: `gremlin/modules/auto_mapping_tool.py:137-144` returns `current` and leaves `dest["claim"]` unchanged when not saved; `gremlin/auto_mapping_tool.py:136-150` skips unclaimed outputs with `_NOT_CLAIMED`. Test `test_stage1_history_pack.py::test_also_claim_with_an_output_file_that_cant_be_written` PASSED (asserts no vJoy targets and "not claimed" in the report).

### 08 gap 20 — Device Pack edits profile.inputs and device_database directly
Verdict: STALE
Proof: the named lines only read: `device_pack.py:2401` `for item in profile.inputs.get(uid, []) or []`, `:2407` `if uid not in profile.device_database.devices:`, `:2532` `profile.inputs.get(uid, [])`. Changes go through `profile.drop_inputs` / `add_inputs` / `remember_device` (`profile.py:1879`, `:1933`, `:1943`). A search of `device_pack.py` for assignment, `pop` or `setdefault` on `inputs` or `devices` finds nothing.

### 08 gap 22 — Two Undo Import systems
Verdict: VALID
Proof: `gremlin/modules/store.py:2986` `_file_import_undo: dict[tuple[str, str], dict] = {}`; `gremlin/ui/device_pack.py:2565` `_last_import: dict | None = None`.

### 08 gap 27 — Help says pieces "replace"; checks are merged
Verdict: FIXED
Proof: Q3 decided "keep adding, change the help". `qml/help/home_devices.js:538` "Import adds the file's checked controls and never unchecks one of yours."; `qml/DialogDevicePack.qml:416` "Checked controls are added, not replaced (08 Q3)."; commit 1a95e169.

### 08 gap 28 — peekPackDeviceById builds the whole zip on the UI thread
Verdict: FIXED
Proof: `gremlin/ui/hardware_profile.py:1343-1393` estimates the size from `stat()` of the module file and pictures; docstring "the .gmap is built only by Export (08 S49, GL-196 ...)"; commit 31861922.

### 08 gap 43 — OSC rows in a .gmap filtered by uid text match; no test
Verdict: VALID
Proof: `gremlin/modules/device_zip.py:211-221` `if not isinstance(row, dict) or str(row.get("uid") or "") in text`; the only test of `only_modes` is `test/unit/test_b2_zip.py:289`, with no OSC rows. Whether the match is ever wrong was not tried.

### 08 gap 44 — build_gmap on the export worker calls store.match_known_device
Verdict: VALID (lead decision 2026-12-11: unlocked reads from the worker break the program thread rules; no failure reproduced)
Proof: `device_zip.py:139` calls `store.match_known_device`, which on the worker reads `device_initialization.physical_devices()` / `vjoy_devices()` (`store.py:2427-2436`) and iterates `current_profile.device_database.devices.values()` inside `known_devices` (`store.py:2553-2559`, wrapped in `except Exception`). No lock, but no failure shown; a size change during iteration would be swallowed and that profile's rows dropped. Marked still open on the map page.

### 08 gap 47 — Restore Import may list a re-made device-photo.png as changed
Verdict: FIXED
Proof: `device_pack.py:1700-1725` `_take_device_photo` takes the picture only when its key matches the background left, so it is current and not remade. Test `test_device_photo_carry.py::test_restore_import_puts_this_devices_picture_back_current` (calls `undo_import()` without force after the maker runs; asserts ok and `not host.drew(there)`) PASSED.

### 08 tracker AU-118 — close in the tracker
Verdict: FIXED
Proof: the tracker was archived 2026-11-21 (CLAUDE.md working standard 2); the Device Pack half is tested by `test_stage1_history_pack.py:611` `test_a_wire_import_that_fails_partway_puts_everything_back`.

### 08 tracker AU-64 — pack export file name goes by the device's own name
Verdict: VALID
Proof: `qml/DialogDevicePack.qml:875` `_save.currentFile = _win.exportHint(_win.exportDeviceName())`; `:159` returns the row's `name` (not `label`); `gremlin/ui/hardware_profile.py:1329` `store.shown_name_of(name, self._device_guid)` with `_device_guid = ""` (`:870`), so no alias or twin name.

### 08 "Decisions waiting" — F1, F3, A2, A3
Verdict: STALE
Proof: `claude/system-maps.md:36`, `:38`, `:41`, `:42` record all four "As recommended (2026-10-06)". F1, F3 and A3 are built (gaps 1, 5, 2). A2 ("Restore for every input using it") was not checked for a build; the lead may want a separate gap for it.
