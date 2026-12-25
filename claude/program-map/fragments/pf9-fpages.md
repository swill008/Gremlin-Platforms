page: 05
section: 2
- `qml/UndoBar.qml` (trial 9, FPAGES item 64, 05 S36): while both buttons are held for a reason (`undoOffTip` set, nothing to undo or redo) the bar's text is that reason, not "Last change: ..."; a greyed button's `ToolTip.text` is its off reason, not the step's name.

page: 05
section: 2
- `action_plugins/change_mode/ChangeModeAction.qml` (trial 9, FPAGES item 63, 04 S46): a `changeModeMissingMode` label under the mode boxes shows the model's own warnings (`userFeedback` type 2 or more, from `action_feedback`, the words of `health::boxes::missing_modes_text`), so a target mode the profile lacks is named in the box's settings.

page: 05
section: 11
- FPAGES (trial 9): [test: rs:ui::gg4g_qml_tests::a_change_mode_box_names_its_missing_mode_in_its_settings (63), qml:gremlin_style/tst_shared_pieces.qml::test_undo_bar_gives_the_reason_while_held (64; fails on the old bar: text stayed "Last change: ...", tool tip text stayed the step)]
