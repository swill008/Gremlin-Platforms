page: 16
section: 2
- CANVASB (`pf9/canvasb`; Spec: 16 S336, S337): `qml/FlowCanvas.qml` (`_wheel`: plain wheel zooms, Ctrl scrolls up and down, Shift across; `_menuHit`: a place outside every lane takes the nearest lane), `qml/FlowCanvasMenu.qml` (`openFor` never opens a menu with no shown rows), `theme/Gremlin/Menus/ContextMenu.qml` (`hasShownRows`, the one rule for "would show a row"), `qml/FlowShortcuts.qml` (Mouse group), `qml/help/binding_flow_editor.js` (the wheel line).

page: 16
section: 11
- Covered from 2026-12-24 (D-16-WHEEL-ZOOM, S336; D-16-NO-EMPTY-MENU, S337): `tst_flow_canvas.qml` (`test_the_plain_wheel_zooms_ctrl_scrolls_shift_scrolls_across`, `test_a_menu_with_no_rows_never_opens_and_the_chart_menu_works_right_of_the_boxes`).; also `test_while_running_no_blank_menu_opens_on_chart_connection_or_pending`, `test_the_chart_menu_is_open_right_of_the_boxes_and_below_the_last_lane`.
