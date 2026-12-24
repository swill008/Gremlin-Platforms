page: 16
section: 2
- `ui/binding_pages/control_layout/flow_calls.rs` (changed; branch `s2/d-drag-left`; S2 group D-DRAG left, Spec: 16 S146; contract D 3.8): new pure `row_input(row)`, the bridge's `rowInput(row)`: what the row's control passes in the shown mode as an Action Library item's `fits` names it (`fits_word`: "button", "axis", "hat"; a key passes as a button; a mouse, virtual button or invalid type, a group row: ""). It reads the new `ProfileAccess::passed_type(guid, kind, id, mode)` (`control_layout/traits.rs`, default: the control's own type; `backends/layout_profile.rs`'s existing first-binding Treat as moved into its impl; `forward_profile!` in `binding_pages.rs` forwards it; the test kit's `FakePage` reads the setup's `passed`). `rowInput` is declared on `ControlLayoutModel` (`control_layout_model.rs`), driven by `BaseCall::RowInput` (`binding_pages/qt_base.rs`) and the test kit's call table (`testkit.rs`). `RowLibraryDrop`'s Fits check reads it.

page: 16
section: 2
- `qml/control_menu.js`, `qml/DeviceBindingsPage.qml`, `qml/LogicalPage.qml`, `qml/KeyboardPage.qml`, `qml/OscPage.qml` (changed; branch `s2/d-drag-left`; Spec: 13 S164; 16 S145, S147, S199, S207; contract D-Q4 a, risk 8): `<page>.row.insertItem {row, item}` checks the tag first: an `item` that is exactly a kind's tag (`isKindTag`: every kind of the ActionRegistry's `kindsJson`, read once) is the stage 1 Insert (`layout.insertItem`); anything else is an Action Library item: `FlowInsertOpen.useInFlowEditor(item, device, control, mode)` from the row's `editInFlow`, answering the editor's answer. Its `enabled` is unchanged. `ControlMenu.dropItem(page, key, rowKey, item)` runs the page's declared action through `Commands.runOwn` (the menu rows' path); each page answers its tree's `libraryItemDropped` with it.

page: 16
section: 2
- `qml/FlowSetupPanel.qml` (changed; branch `s2/d-drag-left`; Spec: 16 S204; contract D24): the foot line "Drag a control onto an open end or a box's connection point." (`flowSetupFoot`).

page: 16
section: 2
- `qml/ControlTreeDetailLine.qml` (new), `qml/ControlTree.qml` (changed; branch `s2/d-drag-left`; Spec: none (no behaviour change)): ControlTree's details line (the inline component `DetailLine`, the row's and the group's details) moved to its own file as it was; ControlTree 1316 -> 1247 lines (its guard: under 1,300).

page: 16
section: 11
- S2 group D-DRAG left (`s2/d-drag-left`; findings/s2-d-drag-left.md; each fails on cdf18538d unless named a pin): S146 rowInput [test: flow_calls/tests.rs::row_input_is_what_the_rows_control_passes_in_the_shown_mode, flow_calls/tests.rs::fits_word_names_every_input_type, test_row_bridges_source.py::test_the_base_declares_row_input_for_the_row_drop, tst_row_library_drop.qml::test_an_axis_item_fits_an_axis_row_only (pin)]; 13 S164, D-Q4 a [test: tst_row_insert_item.qml::test_a_library_item_opens_the_editor_and_inserts_it, tst_row_insert_item.qml::test_the_tag_check_comes_first, tst_row_insert_item.qml::test_a_kinds_tag_is_the_stage_1_insert (pin)]; S145, S207 [test: tst_row_insert_item.qml::test_a_row_drop_runs_the_pages_insert, test_list_pages_alike.py::test_a_library_item_dropped_on_a_row_runs_the_pages_insert]; S147, S199 [test: tst_row_insert_item.qml::test_nothing_runs_while_the_profile_is_running]; S204 foot line [test: tst_flow_setup_panel.qml::test_the_foot_line_says_how_a_control_is_connected]; the ControlTree split [test: test_control_tree_rows.py::test_control_tree_stays_under_the_size_limit, tst_row_library_drop.qml::test_the_rows_own_reorder_drag_still_works].

page: 16
section: 10
- **S2-D-DRAG-PAGE-HOOKS** (2026-12-24): the page hooks, `row.insertItem`'s library path, `rowInput` and the Setup foot line are built on `s2/d-drag-left`. Still open: B's Mine headings taking `application/x-gremlin-flow-selection` (the LIBWIN merge has program-code conflicts, so they are merge-only lines in findings/s2-d-drag-left.md), and the real system drags between windows (hand check, contract D risk 1).
