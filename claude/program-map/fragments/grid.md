page: 16
section: 2
- GRID (`box/grid`; Spec: 16 S59, S339, S340; 13 S169, S171; D-16-NO-BANDS): the Flow Editor's own copy of the Device Mapping Editor's grid, snap and ruler guides (copied by the user's choice, 2026-12-24: not shared). `qml/flow_snap.js` (new, about 240 lines, pure: `snapWorld`, `snapPlace`, `guides`, `guided`, `_nearLine` from `rig_snap.js`; `guideAt`, `withHeld`, `droppedOnRuler` from `rig_rulers.js`; `gridStep`, `SIZES`, `DEFAULT_SIZE`), `qml/FlowGrid.qml` (new, from `RigGrid.qml`: the grid behind the items, over the view only), `qml/FlowGuides.qml` (new, from `RigGuides.qml` and the guide gestures: a move's snap and guide lines, the ruler guides drawn and dragged out, moved and dropped back, a drop's top left on the grid), `native/crates/core/src/flow/grid.rs` (new: `Guides`, the `<inputs><place guide>` layout entries, `on_grid`), `native/crates/core/src/profile_model/guides.rs` (new: `guides`, `set_guides`, `new_item_grid`), `native/crates/ui/src/flow_editor_window/grid.rs` (new: `guide_add`, `guide_move`, `guide_remove`, `guides_clear`, `set_snap_grid`); marked GRID hooks in `qml/FlowCanvas.qml`, `profile_xml` (mod, read, write), `profile_model/undo_record.rs`, `flow_editor_window.rs`, `flow_editor_window/chart.rs` (`guides` in chart_json, the pending place), `flow_editor_model.rs`; `WindowBindingFlowEditor.qml` (the program-wide settings, kept with the view), `flow_actions.js` (9 ids), `FlowMenuBar.qml`, `FlowKeys.qml`, `FlowShortcuts.qml`, `qml/help/binding_flow_editor.js` (topic `binding-flow-editor-grid`).

page: 16
section: 11
- Covered from 2026-12-24 (D-16-NO-BANDS, S59, S339, S340): `tst_flow_snap.qml` (8, the pure snap math), `tst_flow_grid.qml` (10: a move on the grid, Ctrl skips it, a ruler guide snaps and Show Guides off doesn't, a drop on the grid, guides out of both rulers, moved and dropped back, a press elsewhere goes to the chart, the grid drawn while on), `rs:core::flow::grid::tests` (4), `rs:core::profile_model::tests_guides` (5: round trip, an old profile unchanged, one Undo step, while running, History and profile.diff skip it), `rs:ui::flow_editor_window::tests_grid` (5), `test_flow_editor_ids.py` (the 9 ids and the View rows).

page: 13
section: 11
- Covered from 2026-12-24 (D-16-NO-BANDS, S169, S171): the grid and guide ids `flowEditor.grid.show`, `grid.size`, `snap.grid`, `snap.entities`, `guides.show`, `guides.clear`, `guide.add`, `guide.move`, `guide.remove` in `test_flow_editor_ids.py` and `action_ids.txt`.

page: 16
section: 10
- **GRID-DROP-CTRL** (2026-12-24, known limit; S340, 07 S142): Ctrl held at a drop skips the grid snap only for a control dragged from **Setup** (the row's own mouse events give the keys); a row dragged from the Action Library always snaps, because its drag is a system drag and Qt's drop event (DragEvent, Qt 6.11.2) has no keyboard modifiers.
