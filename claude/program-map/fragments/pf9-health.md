page: 01
section: 3
- Health's loop sentence (pf9/health, 2026-12-24): `core/src/health/loops.rs` owns "Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it." (01 S271's wording) once, as `FIX`; the Why panel's words are `loops::panel()` (reason + `FIX`); the Health window's Action column shows the loop's boxes on the row that carries a loop line (`ui/src/backends/health.rs`, `with_loop_boxes`).

page: 04
section: 3
- A Change Mode naming modes the profile doesn't have (pf9/health, 2026-12-24, 04 S46): `actions/src/change_mode.rs::missing_modes` is the one rule; `core/src/health/boxes.rs` owns the sentence (`missing_modes_text`) and the Health check `modeNotInProfile` (`MISSING_MODE`, ninth in `CHECKS`, counted in the toolbar number); the box's own warning (`action_feedback.rs`) and the chart's box mark (`ui/src/flow_editor_window/chart.rs`) read the same two functions.

page: 04
section: 10
- **BF-HEALTH-DIALOG** (2026-12-24, open; 04 S46): the box settings dialog (`qml/FlowBoxSettings.qml`) shows no `userFeedback`, so a Change Mode's missing-mode warning is not shown in it; owned by the box settings dialog group (EDACT).

page: 04
section: 11
- 04 S46 (missing modes): [test: rs:core::health::boxes::tests::a_change_mode_naming_missing_modes_is_one_line_with_its_sentence, rs:app::main_health::tests::a_change_mode_naming_missing_modes_is_listed_and_counts]; 01 S197, S271: [test: rs:core::health::loops::tests::the_check_has_its_label_and_fix, rs:ui::backends::health::tests::the_row_carrying_a_loop_line_shows_the_loops_boxes_in_its_action_column].
