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
