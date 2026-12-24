page: 16
section: 2
- S2 group A LIBHOST (2026-12-24, branch `s2/a-libhost`; Spec: 16 S170, S174, S175, S176, S179; 10 S36, S84; 01 S124, S212): `native/crates/app/src/action_library_host.rs` (new, 50 lines; `install_action_library`: the Action Library's store over the program's folders, version, places, the built-ins, the S176 log line and `Topic::ActionLibraryChanged`) with `action_library_host/tests.rs` (new, 341 lines: the real-path tests); changed: `core/src/data_folder.rs` (`action_library_dir`, `DataFolders::action_library_dir`; not in `kinds()`, no setting), `core/src/notices.rs` (`Topic::ActionLibraryChanged`, in neither `Topic::ALL` nor `Topic::EVENTS`, like `ModeShown`), `app/src/library_wiring.rs` (`ProgramLibrary::action_library`; `move_folder` runs the store's `follow_move`, `undo_move`, `finish_move` around the Device Library's folder setting), `app/src/test_mode/rig_calls.rs` (`test.paths` answers `actionLibrary`), `os_win/src/diagnostics/action_library_tests.rs` (new, 115 lines: the S212 guard); `app/src/main.rs` has the `mod action_library_host;` line (merge-only).

page: 16
section: 10
- **S2-A-STORE-HOST closed** (2026-12-24; S170, S175, S176, 10 S84): the store is installed by `app/src/action_library_host.rs` (`s2/a-libhost`); the folder rule, the change notice, the Move... hook, `test.paths` and the S212 guard are in. Still open for B: the window's focus call to `reload()` and passing `Topic::ActionLibraryChanged` on as its own Qt signal (the topic is not in `Topic::ALL`, so the signal object of the ui crate does not carry it).

page: 16
section: 11
- S2 group A LIBHOST (`s2/a-libhost`; app tests run with `--features gremlin_app/qt`): S170, S176 [test: rs:app::action_library_host::tests::the_installed_store_reads_the_folder_beside_the_device_library, rs:app::action_library_host::tests::the_change_notice_follows_each_change]; S175 [test: rs:app::action_library_host::tests::the_library_works_while_the_profile_is_running]; S174 (last sentence), S179 [test: rs:app::action_library_host::tests::the_library_writes_nothing_to_history_and_changes_no_profile]; the topic [test: rs:core::notices::contract_tests::action_library_changed_is_plain_and_neither_a_signal_nor_an_event].

page: 10
section: 11
- S2 group A LIBHOST (`s2/a-libhost`; S84): the Action Library's folder sits beside the Device Library's and follows Move... [test: rs:core::data_folder::tests::the_action_library_sits_beside_the_device_library, rs:core::data_folder::tests::the_action_library_has_no_setting_and_no_folders_row, rs:app::action_library_host::tests::moving_the_device_library_moves_the_action_library, rs:app::action_library_host::tests::the_copy_result_leaves_the_closure_for_finish_move, rs:app::action_library_host::tests::a_move_inside_the_same_parent_leaves_the_action_library_where_it_is].

page: 01
section: 11
- S2 group A LIBHOST (`s2/a-libhost`; S124, S212): as page 10 S84 [test: rs:app::action_library_host::tests::moving_the_device_library_moves_the_action_library]; S212: no part of Save Diagnostics takes the Action Library (a guard) [test: rs:os_win::diagnostics::action_library_tests::no_part_of_save_diagnostics_takes_the_action_library].

page: 13
section: 11
- S2 group A LIBHOST (`s2/a-libhost`; S137): `test.paths` answers `actionLibrary` [test: rs:app::test_mode::test_home::tests::test_paths_names_the_action_library].
