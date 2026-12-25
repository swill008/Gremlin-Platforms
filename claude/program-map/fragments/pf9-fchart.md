page: 16
section: 2
- PF9-FCHART (2026-12-24, `pf9/fchart`; Spec: 16 S5, S20, S68, S105): `qml/FlowCanvas.qml` lets the view go left of the world's start by what an open unpinned left panel covers (`_clampAcross`, used by `_scrollTo`, the sideways wheel and the middle-drag pan) and, when a panel opens or closes over a found path, brings that path out from under it (`_coverChanged`); `qml/FlowBox.qml` draws a point's name just above its connection's first stretch instead of centred on it; `native/crates/ui/src/flow_editor_window/chart.rs` `box_json` gives a box of a kind the program lacks an error mark with `unknown_note(kind)`.

page: 16
section: 11
- PF9-FCHART (`pf9/fchart`; Spec: 16 S5, S20, S68, S105, S21): QML `tst_flow_canvas_view.qml` `test_a_found_path_comes_out_from_under_a_panel_that_opens` and `test_the_view_goes_left_of_the_start_by_what_a_left_panel_covers`; `tst_flow_chart_marks.qml` `test_the_point_names_sit_clear_of_the_lines`; `tst_flow_canvas.qml` `test_a_right_click_on_a_connection_opens_its_menu_not_insert` (a guard: passes on the old code); Rust `chart/tests_unknown.rs` `an_unknown_kind_box_carries_the_cant_run_mark` (written, not built: no cargo in this round).
