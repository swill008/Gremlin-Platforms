page: 16
section: 2
- S2 group B LIBCORE (2026-12-24, branch `s2/b-libcore`; Spec: 16 S151-S175, S201, S210; 13 S179; 01 S262): `native/crates/ui/src/action_library_window.rs` (new, 385 lines): the Action Library window's rules with no Qt, `LibraryWindow` (`new`, `list_json`, `details_json`, `menu_json`, `select`, `set_filter`, `start_fits`, `toggle_group`, `reload`, `duplicate`, `rename`, `describe`, `delete_question`, `delete`, `show_in_folder`; no import or export, the lead's B-2), shared with the docked panel.

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/rows.rs` (new, 605 lines): the one row builder of the window and the panel (`groups`, B-Q1 a), `RowKey` (`plain:<tag>`, else A's `ItemKey` text), the Show, Level and Fits filters, the window's and the panel's row JSON, the row lookup by key or shown name (16 S210), and `offered(input)`, the one owner of the offered kinds (moved from `flow_editor_window/edits.rs`).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/details.rs` (new, 181 lines): the details (16 S162, S164-S166): the facts line, the four sections, a Plain action's lines and box, the S2-2 buttons (Use in Flow Editor lands at D2).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/how_it_flows.rs` (new, 224 lines): the read-only How it flows chart JSON (16 S163, S165; B-Q2 a), laid out by `flow_layout::lay_out` with one made-up start per open end in one lane, the box line from `flow_editor_window::chart::lone_box_line`.

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/menu.rs` (new, 141 lines): the item menu of the window (6 / 2 / 0 rows at S2-2) and the panel (7 / 3 / 1) with each row's action (16 S171, S175; B-Q5 a, B-Q6 a).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/runs.rs` (new, 174 lines): each action's store call and its answer ("" done, a sentence, `{row, key}`, `{error, code}` per contract A 4), the Delete question's words.

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/memory.rs` (new, 37 lines): Show and Level kept in `tool-rows` under `action-library` (01 S262, B-Q4 a); Fits at open from the editor's shown control (16 S155).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/action_library_window/tests/` (new: `mod.rs` 367 lines, the fake env over A's store in a temporary folder; `rows.rs` 362, `details.rs` 201, `how_it_flows.rs` 156, `menu.rs` 134, `runs.rs` 202, `memory.rs` 66).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`): `native/crates/ui/src/backends/action_library.rs` (new, 55 lines): `ActionLibraryEnv` (the store, the settings, the Show in Folder port, the hub, a provided `running()` reading the Binding Flow Editor's env) with `install`, `uninstall`, `env` (the lead's B-1).

page: 16
section: 2
- S2 group B LIBCORE (branch `s2/b-libcore`, merge-only lines): `flow_editor_window/edits.rs` `offered` now calls `action_library_window::rows::offered` (a pure move); `flow_editor_window.rs` `pub(crate) mod library_panel;` and `pub(crate) mod chart;`; `flow_editor_window/chart.rs` `lone_box_line` (the editor's box line with no profile); `ui/lib.rs` `pub mod action_library_window;`; `ui/backends.rs` `pub mod action_library;`.

page: 16
section: 10
- **S2-B-PLAIN-WORDS** (2026-12-24, open; S171, S172, S174): a Plain action named in `actionLibrary.describe`, `.delete` or `.showInFolder` answers Rename's "A Plain action can't be renamed." (contract B 4.1 "as rename", main's answer Q2 a). It reads oddly for Delete and Show in Folder; the words wait for the lead or the user (`action_library_window::runs::PLAIN_OTHER`, one constant). Only the API meets it: no menu or button offers these for a Plain action.

page: 16
section: 11
- S2 group B LIBCORE (`s2/b-libcore`, 23 ui tests in `native/crates/ui/src/action_library_window/tests/`, plain `cargo test -p gremlin_ui` with no features; each fails on the A head 03fc73022, where `action_library_window` doesn't exist, so the tests don't build): S154 [test: rs:ui::action_library_window::tests::rows::the_list_has_four_groups_with_counts_in_order, rs:ui::action_library_window::tests::rows::builtins_keep_their_order_and_mine_and_imported_keep_the_stores]; S146, S167 [test: rs:ui::action_library_window::tests::rows::every_row_carries_fits_plain_ones_too]; S156 [test: rs:ui::action_library_window::tests::rows::the_plain_rows_keep_the_heading_order]; S153 [test: rs:ui::action_library_window::tests::rows::find_matches_the_name_and_the_four_texts]; S152, S168 [test: rs:ui::action_library_window::tests::rows::show_level_and_fits_narrow_one_list_and_the_counts_follow]; S210 [test: rs:ui::action_library_window::tests::rows::every_row_has_a_key_and_a_shared_name_still_has_two_keys, rs:ui::action_library_window::tests::rows::a_row_key_is_plain_or_a_store_key, rs:ui::action_library_window::tests::runs::the_store_errors_map_to_codes]; S162 [test: rs:ui::action_library_window::tests::details::a_builtins_facts_line_and_sections, rs:ui::action_library_window::tests::details::a_flow_of_mine_shows_its_description_and_always_how_it_flows]; S165 [test: rs:ui::action_library_window::tests::details::a_flow_of_mine_shows_its_description_and_always_how_it_flows, rs:ui::action_library_window::tests::how_it_flows::open_ends_are_hollow_circles_with_their_numbers]; S166 [test: rs:ui::action_library_window::tests::details::a_plain_action_shows_heading_fits_and_points_and_no_chart]; S164 (S2-2 part) [test: rs:ui::action_library_window::tests::details::the_buttons_of_a_flow_and_of_a_plain_action]; S163 [test: rs:ui::action_library_window::tests::how_it_flows::open_ends_are_hollow_circles_with_their_numbers, rs:ui::action_library_window::tests::how_it_flows::a_loop_through_wait_is_drawn_as_the_editor_draws_it, rs:ui::action_library_window::tests::how_it_flows::saved_places_keep_their_shape_and_others_are_laid_out]; S171 (S2-2 part) [test: rs:ui::action_library_window::tests::menu::the_menu_rows_of_each_kind_of_item, rs:ui::action_library_window::tests::runs::a_plain_action_answers_renames_sentence_on_describe_delete_and_show_in_folder]; S175 [test: rs:ui::action_library_window::tests::menu::library_work_goes_on_while_the_profile_is_running, rs:ui::action_library_window::tests::runs::delete_removes_the_file_after_the_answer]; S172 [test: rs:ui::action_library_window::tests::runs::rename_takes_one_line_of_40_and_a_builtin_is_read_only]; S173 [test: rs:ui::action_library_window::tests::runs::duplicate_selects_the_copy]; S174 [test: rs:ui::action_library_window::tests::runs::delete_removes_the_file_after_the_answer]; S155 [test: rs:ui::action_library_window::tests::memory::show_and_level_are_kept_and_fits_and_find_are_not]. Nine rules removed one at a time (Plain open, no Level filter, no loop mark, no Plain fits, the selection not moving on Delete, nothing kept, no "read-only", Show in Folder on a built-in, Gone as bad_args) each fail a test (findings/s2-b-libcore.md). `a_plain_action_answers_renames_sentence_on_describe_delete_and_show_in_folder` is a pin of the words point S2-B-PLAIN-WORDS.

page: 01
section: 11
- S2 group B LIBCORE (`s2/b-libcore`; S262): Show and Level kept in `tool-rows` under `action-library`, Fits and Find not [test: rs:ui::action_library_window::tests::memory::show_and_level_are_kept_and_fits_and_find_are_not].

page: 13
section: 11
- S2 group B LIBCORE (`s2/b-libcore`; S179, S121, S124, rules part): the window's answers and refusals [test: rs:ui::action_library_window::tests::runs::rename_takes_one_line_of_40_and_a_builtin_is_read_only, rs:ui::action_library_window::tests::runs::the_store_errors_map_to_codes, rs:ui::action_library_window::tests::rows::every_row_has_a_key_and_a_shared_name_still_has_two_keys]; the ids themselves are LIBWIN's (`qml/action_library_actions.js`).
