page: 16
section: 2
- S2 EDIT-QML (2026-12-24, branch `s2/edit-qml`; Spec: 16 S83-S92, S324-S328 (edit on the chart)): `qml/flow_values.js` (new, 225 lines): where each value part sits on a box (`partRects`, `valueAt`, the box's own lines at `FIRST_Y` 29 and 16 units apart), `nextKey` for Tab, `nudge` and `stepNote` for a number, `sharedNote`, `refusalOf`, `matching` and `moveRow` for a list; pure, the measure of a text is given in. `qml/FlowValueEditor.qml` (new, 241 lines): the in-place number and text field in screen pixels (Enter keeps, Esc cancels, focus loss keeps, Tab goes on, red frame and the note card). `qml/FlowValueList.qml` (new, 370 lines): the in-place list (used row grey with its note, not-claimed row dimmed with a red "(not claimed)" and not choosable, New Mode... with its name field, a find line over 12 rows, tooltips under the pointer, Treat as's question). `qml/FlowBoxesSettings.qml` (new, 326 lines): the several-box window with "(mixed)". `qml/flow_value_actions.js` (new, 192 lines): the declared ids of contract 4. `qml/treat_as.js` (new, 38 lines): the 05 S46 question's words, one owner. `qml/FlowBox.qml` (304 lines, was 230): the value lines, the box's own height, dotted underline on hover, TMP-1254's marker on the `line` read. `qml/flow_hit.js` (170, was 148): `nodeHeight`, `nodeAt` by a box's own height, `valueAt`; the connection points still use `layout.box.h`. `qml/InputBehavior.qml`: the question's fields come from `treat_as.js` (a pure move). `test/qml/gremlin_style/tst_flow_value_editor.qml` (new, 563 lines, 29 cases).

page: 16
section: 3
- Edit on the chart (EDIT-QML, branch `s2/edit-qml`): the value editors own no profile data. They read `node.box.lines` / `node.box.values` / `node.box.h` (a control box: `node.binding.lines`, `values`, `h`), ask the FlowEditor's `valueEdit`, `valueChoices`, `valueCheck`, `valueSet`, `valueCancel`, `boxesSet`, `boxOk`, `boxCancel` and keep only the open editor's text, list and error. `qml/treat_as.js` owns the Treat as question's words for the control box window and the box's in-place edit.

page: 16
section: 4
- Edit on the chart (EDIT-QML): the control API's window actions `flowEditor.box.value.edit`, `.choices`, `.check`, `.set`, `.cancel`, `flowEditor.boxes.edit` and `flowEditor.boxes.set`, declared in `qml/flow_value_actions.js` (13 S119); a click, a key (F2, Tab, Enter, Esc) and `action.run` run the same function.

page: 16
section: 10
- Edit on the chart (EDIT-QML, to merge): FlowCanvas, FlowLane, FlowCanvasMenu and WindowBindingFlowEditor are other owners' files, so the click on a value (`FlowBox.valueAt`), F2, the editor's place (`valueRect`), `valueEditing` and the window's three components are wired by the lead's merge lines (contract 2.3); until then the components are built and tested but not shown in the window.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_value_editor.qml` (EDIT-QML, 29 cases): Enter, Esc, focus loss, arrows and pages, red frame, Tab, same font at 25% and 400%, the list's used and not-claimed rows, New Mode..., a find line, Treat as's question and `confirm`, a box's lines and height, a click on a value, `a_taller_box_keeps_its_points`, the several-box window's "(mixed)", OK and Cancel.
