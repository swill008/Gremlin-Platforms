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
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 16 S294; 13 S61): `qml/ConvertFilesWindow.qml` `hasUnsavedWork()` answers `!_files.canClose`, so `program.exit` answers `busy` naming the update window while it converts instead of ending the program mid-run.

page: 16
section: 11
- Q1FIX-SAVE (2026-12-24, S294): `test/qml/gremlin_style/tst_convert_files_window.qml` `test_it_tells_program_exit_it_is_busy_only_while_it_converts` (red on 81274781b: "Property 'hasUnsavedWork' ... is not a function"), `test/unit/test_windows_say_unsaved_work.py::test_the_update_window_answers_busy_while_it_converts`; the guard `test_every_window_that_asks_before_closing_tells_program_exit` is green again.

page: 13
section: 10
- **Q1-CONV-S61** (open, 2026-12-24; Q1FIX-SAVE; S61, 16 S294; for the lead and the user): `program.exit` while the update window converts now answers `busy`, but in S61's words, "Unsaved changes in ... "Update your files for the Binding Flow Editor"", although the window has no unsaved changes: it is converting. With `discard: true` the quit still goes ahead mid-conversion (16 S291 keeps each file whole or its original in the Old layout folder). The words, and whether discard may end a conversion, are not decided.

page: 16
section: 2
- Q1FIX-SAVE (2026-12-24, `pf7/q1-save`; Spec: 16 S289, S291): `core/converter/run.rs` `keep_earlier`: when a second conversion moves an original into the Old layout folder where an earlier run's original of the same place still is (the person put an old-layout file back where a converted one was), the earlier one is first renamed `<name> (earlier n).<ext>` (first free number), so the move never replaces it; the place's own name stays the original of the file now in the place, which Delete Old Files checks and a stopped run reads back.

page: 16
section: 11
- Q1FIX-SAVE (2026-12-24, S289, S291): `rs:core::converter::tests::files::a_second_conversion_of_the_same_place_keeps_the_earlier_original` (red on 81274781b: the earlier original was replaced, `good (earlier 1).xml` missing).
