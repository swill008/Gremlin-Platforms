page: 05
section: 2
- `qml/control_menu.js` (`_undoWhy`: a page's Undo / Redo action says why it is off, 05 S36: the Run, an open box settings dialog, else nothing to put back), `qml/UndoBar.qml` (a greyed button shows its reason, not the step tooltip), `qml/BindingPathLine.qml` (a chip's red mark is drawn once, 16 S122), `native/crates/ui/src/page_undo_chip_tests.rs` (Stage 1 check CP-10, CP-19).

page: 05
section: 11
- `native/crates/ui/src/page_undo_chip_tests.rs`: `a_greyed_page_undo_gives_the_settings_or_run_reason`, `a_greyed_undo_button_has_no_step_tooltip`, `a_cant_send_chip_is_marked_once` (source reads; all fail on the old sources).
