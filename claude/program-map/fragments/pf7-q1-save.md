page: 01
section: 2
- Recovery copies' folder, one owner (2026-12-24, Q1FIX-SAVE, `pf7/q1-save`; Spec: 04 S94, 16 S277): `core/src/data_folder.rs` gains `DataFolders::recovery_dir()` (`recovery` in the data folder, not set in Options, not made by the lookup); `app/src/search_health.rs` (the open profile's `ProfileRecovery`) and `core/src/converter/plan.rs` (the update window's scan) ask it instead of joining the name, so `test_package_manifest.py` no longer reads plan.rs's `root.join("recovery")` as an install folder.

page: 01
section: 4
- `DataFolders::recovery_dir()` (2026-12-24, Q1FIX-SAVE): the profiles' recovery copies' folder, the one place the name is joined.

page: 01
section: 11
- Q1FIX-SAVE (2026-12-24): `rs:core::data_folder::tests::recovery_dir_is_the_data_folders_recovery` (a pin: the default and a chosen data folder, nothing made); `test/unit/test_package_manifest.py::test_every_root_folder_the_program_loads_is_in_the_package_lists` green again (red on 81274781b: `recovery` from plan.rs).

page: 13
section: 2
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 13 S189): `app/test_mode/fake_bin.rs` numbers each item `<n> <name>` from one more than the highest number already in `<test home>\Recycle Bin` (`next_number`), so a later start over the same test home never replaces an earlier item; on ALLOWED in `test/unit/test_one_safe_save.py` (test mode only: a rename into the test home's own Recycle Bin folder, and the tests' marker file).

page: 13
section: 11
- Q1FIX-SAVE (2026-12-24, S189): `rs:app::test_mode::fake_bin::tests::a_later_start_over_the_same_home_never_replaces_an_earlier_item` (red on 81274781b: the second start's `1 system.log` replaced the first's).

page: 01
section: 2
- The converter's files through the shared save (2026-12-24, Q1FIX-SAVE, `pf7/q1-save`; Spec: S242; 16 S291): `core/src/module_file_io.rs` gains `write_part` (a part file the caller names, written whole and flushed before it returns, one FILE line naming the caller; an open Windows refuses for a moment waits like a swap), `rename_guarded` (the swap made public: a failed rename is tried again after each of `SWAP_WAITS`, every rename under the read gate) and `flush_to_disk` (moved from `core/src/converter/plan.rs`, which no longer opens files); `app/src/converter_host.rs` `RealFs` (now over the program's clock: `RealFs::new`, `RealPorts::new`) writes, flushes and renames through them. The converter's order (write the part, flush, read back and check, rename; a failure removes the part and keeps the original) is unchanged.

page: 01
section: 4
- `module_file_io::{write_part, rename_guarded, flush_to_disk}` (2026-12-24, Q1FIX-SAVE): the converter's part files and renames (16 S291); `rename_guarded` is also the shared save's own swap.

page: 01
section: 11
- Q1FIX-SAVE (2026-12-24, S242): `rs:core::module_file_io::tests::a_guarded_rename_waits_out_a_refusal` (Windows: refused every time it fails with both files as they were; let go, one wait), `rs:core::module_file_io::tests::write_part_writes_the_whole_file_and_waits_out_a_refusal`, `rs:core::module_file_io::tests::flush_to_disk_keeps_the_bytes_and_refuses_a_missing_file` (pins), `rs:core::file_trace::tests::a_converter_part_file_gives_one_file_line_naming_the_part`, and the guard `test/unit/test_one_safe_save.py::test_the_converter_writes_through_the_shared_save` (red on 81274781b).

page: 16
section: 2
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 01 S242; 16 S291): `app/converter_host.rs` `RealFs` writes each part file with `module_file_io::write_part`, flushes it with `module_file_io::flush_to_disk` and renames with `module_file_io::rename_guarded`, so an original or part file another program holds for a moment is waited out instead of failing the file; `converter::flush_to_disk` moved to `module_file_io::flush_to_disk` (`converter/plan.rs`, `converter/mod.rs`).

page: 16
section: 4
- Q1FIX-SAVE (2026-12-24): `converter::flush_to_disk` is now `module_file_io::flush_to_disk`; the real port is `RealPorts::new(clock)` over `RealFs::new(clock)` (`app/converter_host.rs`).

page: 16
section: 11
- Q1FIX-SAVE (2026-12-24; 01 S242, 16 S291): `rs:app::converter_host::tests::an_original_held_for_a_moment_is_waited_out_and_converted` (Windows; red on 81274781b: the file failed with "The converted file couldn't be saved"), `test/unit/test_one_safe_save.py::test_the_converter_writes_through_the_shared_save`.

page: 14
section: 11
- Q1FIX-SAVE (2026-12-24, SAFETY-REAL-MODE): `test/unit/test_real_mode_guard.py` `_GUARDED` follows c54ab7bb1 (the Recycle Bin's one owner): `app/src/log_files_host.rs` 2 (File Explorer, open a folder) and `app/src/recycle_bin.rs` 1 (the Recycle Bin). Proof by mutation on 81274781b: with recycle_bin.rs's guard removed the scan fails `{'app/src/recycle_bin.rs': (0, 1)}`.

page: 16
section: 2
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 16 S294; 13 S61): `qml/ConvertFilesWindow.qml` `busyReason()` answers "The files are being converted." while `!_files.canClose` (else ""), so `program.exit` answers `busy` with those words, even with `discard: true`, instead of ending the program mid-run; the window has no `hasUnsavedWork()` (it has no unsaved work).

page: 16
section: 11
- Q1FIX-SAVE (2026-12-24, S294; 13 S61): `test/qml/gremlin_style/tst_convert_files_window.qml` `test_it_tells_program_exit_it_is_busy_only_while_it_converts` (red on 882ffc298: "Property 'busyReason' ... is not a function"; on 81274781b the window had neither question), `test/unit/test_windows_say_unsaved_work.py::test_the_update_window_answers_busy_while_it_converts` (red on 882ffc298: no `busyReason()`); the guard `test_every_window_that_asks_before_closing_tells_program_exit` counts `busyReason()` as telling `program.exit`.

page: 13
section: 10
- **Q1-CONV-S61** (closed 2026-12-24, SAVE-2; S61 changed 2026-12-24, user: "approved as recommended" (05:47); 16 S294): `program.exit` while the update window converted answered `busy` in S61's unsaved words, "Unsaved changes in ... "Update your files for the Binding Flow Editor"", and with `discard: true` it ended the program mid-conversion. Now the window says it is busy through `busyReason()`, which `program.exit` (and `program.restart`) asks before the discard check: `busy` with "The files are being converted." whatever the flags, and the program is not ended.

page: 16
section: 2
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 16 S289, S291): `core/converter/run.rs` `keep_earlier`: when a second conversion moves an original into the Old layout folder where an earlier run's original of the same place still is (the person put an old-layout file back where a converted one was), the earlier one is first renamed `<name> (earlier n).<ext>` (first free number), so the move never replaces it; the place's own name stays the original of the file now in the place, which Delete Old Files checks and a stopped run reads back.

page: 16
section: 11
- Q1FIX-SAVE (2026-12-24, S289, S291): `rs:core::converter::tests::files::a_second_conversion_of_the_same_place_keeps_the_earlier_original` (red on 81274781b: the earlier original was replaced, `good (earlier 1).xml` missing).

page: 13
section: 2
- A window's busy reason (2026-12-24, SAVE-2, `pf7/q1-save`; Spec: S61, 16 S294): `ui_shim/src/window_tools.cpp` `busy_windows_json()` (header `gremlin_window_tools_shim.h`, bridge `window_tools_ffi.rs`) asks each shown window's QML `busyReason()` and lists the sentences that aren't empty; `ui/src/window_plumbing/tools/qt.rs` `busy_reasons()`; `app/src/shell/ctl_calls/program_calls.rs` `Unsaved.busy`, filled by `real_unsaved`, is checked in `end_program` before the save/discard checks, so `program.exit`, `program.restart` and `qml.debug.start` answer `busy` with those words whatever the flags; `qml/ConvertFilesWindow.qml` answers through `busyReason()` instead of `hasUnsavedWork()`.

page: 13
section: 4
- QML `busyReason()` (2026-12-24, SAVE-2; S61): a window that can't let the program end now, whatever is discarded, returns its sentence ("" when it isn't busy); `program.exit` asks it through `busy_windows_json()` / `busy_reasons()`. Today only the update window (`ConvertFilesWindow.qml`) has one.

page: 13
section: 11
- SAVE-2 (2026-12-24, S61): `rs:app::shell::ctl_calls::tests::a_busy_window_keeps_the_program_from_ending_even_with_discard` (`program.exit` with no flag, `discard: true` and `save: true`, and `program.restart {discard: true}`, all `busy` with "The files are being converted."; old-code proof by mutation: with the `found.busy` check taken out of `end_program` the test fails at its first call, which answers the old words "Unsaved changes in "Update your files for the Binding Flow Editor"; ..."), `rs:ui_shim::window_tools_ffi::tests::a_busy_window_gives_its_reason` (a shown window's sentence; a hidden one and "" give none; `busy_windows_json` did not exist on 882ffc298).

page: 01
section: 2
- The shared save flushes before the swap (2026-12-24, SAVE-2, `pf7/q1-save`; Spec: S242, changed 2026-12-24): `core/src/module_file_io.rs` `write_bytes`, `write_bytes_named` and `write_bytes_unnoted` go through `save_steps` over the private `SaveDisk` (the real one, `Disk`: `File::create`, `sync_all` on the same handle, `rename_guarded`): the temporary file is written, flushed to the disk and closed before it is swapped in; a flush that fails is the save's failure, with the old file as it was and no temporary file left. The settings writer (`config/writing.rs`) and History's whole files (`history/files.rs` through `write_bytes_unnoted`) use it, so they are flushed too. History's guarded append (`append_guarded`) has no temporary file and no swap: it adds the lines in place at the end, never rewrites the earlier ones,. SAVE-3 (2026-12-24, S242): `append_guarded` (History's lines) flushes the file after the append too, through `AppendDisk`; test `a_guarded_append_is_flushed_after_the_write`.

page: 01
section: 10
- **SAVE-2-APPEND** (closed, 2026-12-24, SAVE-3; S242): History's append-only files (`module_file_io::append_guarded`) are now flushed to the disk after the write (`File::sync_all`), the user's "for every data file" answer (01 S242); a flush that fails is the append's failure. Test `module_file_io::tests::a_guarded_append_is_flushed_after_the_write`.

page: 01
section: 11
- SAVE-2 (2026-12-24, S242): `rs:core::module_file_io::tests::the_shared_save_flushes_the_temporary_file_before_the_swap` (a recording disk over the real one: create, write, flush, swap, the new bytes in place and no temporary file; a failed flush keeps the old file and leaves no temporary file). Old-code proof by mutation (the seam is new): with the flush taken out of `save_steps` the steps are create, write, swap, the old code's order, and the test fails.

page: 13
section: 2
- SAVE-4 (2026-12-24, `pf7/q1-save`; Spec: S61): `ui_shim/src/window_tools.cpp` `busy_windows_json()` and `unsaved_windows_json()` ask a window only for the QML functions it has (`indexOfMethod` before each `invokeMethod`: `busyReason`, `hasUnsavedWork`, `displayUnsaved`, `deviceMappingEditorNeedsLeave`), so `program.exit` no longer logs Qt's "No such method" for each window that lacks one (the main window has no `hasUnsavedWork`; the update window has none of the three).

page: 13
section: 11
- SAVE-4 (2026-12-24, S61): `rs:ui_shim::window_tools_ffi::tests::a_window_without_busy_reason_gives_none_and_logs_nothing` (a plain window: `busy_windows_json` and `unsaved_windows_json` both "[]" with no Qt message; red on 888207486: three "No such method" lines from `unsaved_windows_json`) and `a_busy_window_gives_its_reason`.

page: 01
section: 11
- SAVE-4 (2026-12-24, S242): `rs:core::module_file_io::tests::a_guarded_append_is_flushed_after_the_write` (the failing-flush half also checks the file is `one\ntwo\n`, nothing rewritten).
