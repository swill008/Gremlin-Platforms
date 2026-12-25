page: 16
section: 2
- GATES contract (2026-12-25, `review/gates/2026-12-25-gates-contract.md`; Spec: 16 S372-S378 and the changed S57, S61, S68, S70-S72, S75, S77, S82, S93, S96, S97, S99-S102, S109, S324, S364, S366-S368, S371; not built yet): six writers, each with its own files. CORE-DATA: `core/src/flow/gate_leader.rs` (new: `GateCut`, `GateLeader`, `GateLeaders`, `GateSizes`, the `<gate-leader>` XML) and `core/src/flow/gate_leader/tests.rs` (new); `core/src/profile_model/gate_leader_edit.rs` (new: `detach_gate_end`, `move_gate_end`, `rejoin_gate_end`, `delete_gate_leader`, `draw_gate_leader`, `set_gate_look`) and `core/src/profile_model/tests_gate_leader_edit.rs` (new); changed: `flow.rs` (`Size` moves in; `SavedSize`, `MIN_SIZE`), `flow/items.rs` (`gate_leader_id`, `gate_leader_of`), `flow/xml.rs`, `flow/places.rs`, `profile_xml/`, `flow_layout/joined.rs`, `profile_model/mod.rs`, `profile_model/flow_edit.rs` and every `Binding {` and `FreeControl {` literal.

page: 16
section: 2
- GATES, LAYOUT: `core/src/profile_model/size_edit.rs` (new: `resize_item`, `reset_sizes`, `reset_all_sizes`) and `core/src/profile_model/tests_size_edit.rs` (new); `core/src/flow_layout/tests_sizes.rs` (new: sizes in the rows, columns and Tidy) and `core/src/flow_layout/tests_central_concept.rs` (new: `arrange_join`, trunks, even points); changed: `flow_layout.rs` (`LayoutInput.sizes`, `Laid.sizes`, `sizes_of`, `gate_home`), `flow_layout/arrange.rs`, `central.rs`, `order.rs`, `lanes.rs`, `arrival.rs`. RUN: no new file; changed `flow/of_profile.rs`, `flow/graph.rs` (`has_claim_gate`, `gate_cut`), `wiring/graph/build.rs`, `wiring/path_record.rs` (`Reason::GateDetached`), `binding_summary/gates.rs`, `central.rs`, `doctor_profile.rs`, `health/boxes.rs`.

page: 16
section: 2
- GATES, EDITOR: `ui/src/flow_editor_window/sizes.rs` (new: `resizeItem`, `resetSizes`, `resetAllSizes` and their Undo steps) and `ui/src/flow_editor_window/tests_sizes.rs` (new); `ui/src/flow_editor_window/gate_leaders.rs` (new: the gate branch of the leader calls) and `ui/src/flow_editor_window/tests_gate_leaders.rs` (new); changed: `flow_editor_model.rs`, `flow_editor_window.rs` (fields), `leaders.rs`, `chart.rs`, `central_json.rs`, `central_edits.rs`, `wraps.rs`, `box_lines.rs`, `binding_pages/control_layout/hover.rs`, `app/src/shell/bstats_calls.rs` (`gate_leaders` in `bindings.get`).

page: 16
section: 2
- GATES, CANVAS: `qml/FlowResizeHandles.qml` (new: the eight handles of the one selected item); `test/qml/gremlin_style/tst_flow_gate_leaders.qml`, `tst_flow_resize.qml` and `tst_flow_chips.qml` (new); changed: `qml/flow_cull.js`, `flow_leaders.js`, `flow_hit.js`, `flow_drag.js`, `flow_central.js`, `flow_values.js`, `FlowGate.qml`, `FlowCentralGate.qml`, `FlowBox.qml`, `FlowItems.qml`, `FlowCanvas.qml`, `FlowInheritedChip.qml`.

page: 16
section: 2
- GATES, MENUS AND TESTS: `qml/FlowCanvasMenu.qml` (a box's **Reset Size** is its first row, then a divider), `qml/FlowMenuBar.qml` (**Arrange › Reset All Sizes** after **Tidy Selection**), `qml/flow_actions.js` (`flowEditor.box.resize`, `flowEditor.box.resetSize`, `flowEditor.size.resetAll`; `hasSizes`, `canResetSize`), `native/crates/app/tests/data/action_ids.txt`, `native/crates/ui/src/flow_actions_qml_tests.rs::the_size_actions_call_the_editor_and_read_the_charts_sizes`, `qml/help/binding_flow_editor.js` (the topic Make a box bigger or smaller); behaviour tests `test/behaviour/test_flow_gate_leaders.py`, `test_flow_gate_leaders_carry.py`, `test_flow_resize.py` and `test_flow_central_concept.py` (new) and changes to `test_flow_central_gates.py`, `test_flow_central_select.py`, `test_trial9_editor_line.py` and `test_trial9_stage1_fixes.py`.

page: 16
section: 3
- GATES (2026-12-25, S372-S378): a gate's leaders are the path's `GateLeaders` (`core/flow/gate_leader.rs`), saved as `<gate-leader>` on the `<binding>` and owned by `profile_model/gate_leader_edit.rs`; a size is a `SavedSize` on the item's own `<place>` (`w`, `h`) and owned by `profile_model/size_edit.rs`; the cut is compared (`strip_places` keeps it), a look, a free end and a size are layout. `FlowGraph::gate_cut` and `has_claim_gate` are the one owner of the cut and of S71's Xbox-only rule.

page: 16
section: 4
- GATES (S372-S375): drag a handle of the selected item (`FlowResizeHandles.qml`, `flowEditor.box.resize`); right-click a box, **Reset Size** (`flowEditor.box.resetSize`); **Arrange › Reset All Sizes** (`flowEditor.size.resetAll`); press on a control's out point while its Mode leader is whole takes that leader's output end (`flowEditor.leader.moveEnd` with `<start>/into-mode`).

page: 16
section: 5
- GATES (S376, S109, 06 S196, 04 S111): the Run builds no link from a cut start (`wiring/graph/build.rs`) and its record says `Reason::GateDetached` in the words of 16 S109 (`wiring/path_record.rs`, `binding.explain`); Health's Unfinished and loose parts names the cut binding (`doctor_profile.rs`); `bindings.get` gives `gate_leaders` (13 S161).

page: 16
section: 10
- **GATES-NOT-BUILT** (2026-12-25, the gates pass; S68, S70-S72, S75, S77, S82, S93, S96, S97, S99-S102, S109, S324, S364, S366-S368, S371-S378; D-16-GATES-LEADERS, D-16-GATES-RESIZE, D-16-GATES-CENTRAL, D-16-GATES-CHIPS): the six writers' code and tests are written to the contract and checked at the one batch build after they merge (no cargo before it, by the batch rule); until then every tag "not built yet: gates pass" stands and the new tests are only compiled with `py_compile`.

page: 16
section: 11
- GATES (2026-12-25; S68-S378 as named on each tag): behaviour, `test/behaviour/test_flow_gate_leaders.py` (new, 15 cases: the chart and `bindings.get` list the gate leaders, a whole path runs as before, a cut stops the press and `binding.explain` says why for the Claim and the Mode gate, a rejoin runs again, a deleted leader stays cut until drawn again, no skipping gates, a leader goes only to its own gate, the press on the out point takes the Mode leader, a cut is a History entry and a look or free end is not, Undo of each, a look works while running and a cut is refused, an Xbox-only path ignores its Claim cut, a cut child-mode binding keeps the parent out, Health names it), `test_flow_gate_leaders_carry.py` (new, 5 cases: the saved `<gate-leader>` and a load, History Restore, the Swap and its backup, a Device Pack with the cut and the sizes, a saved flow with neither), `test_flow_resize.py` (new, 11 cases: one Undo step named for the box, only the sides given, the minimum, a gate and a central box, no History entry, while running, saved and loaded, Tidy keeps sizes, Reset Size, Reset All Sizes and the Arrange row, the three ids), `test_flow_central_concept.py` (new, 6 cases: trunks and even points, a saved height spreads them, a Claim box beside the Mode box, no box in the region, one Undo step, the chips' full names), and one case each in `test_flow_central_gates.py` (the fold, the "not connected" row), `test_flow_central_select.py`, `test_trial9_editor_line.py` and `test_trial9_stage1_fixes.py`; unit, `test_flow_editor_ids.py` (`SIZE_IDS`, the Arrange row), `test_help_binding_flow.py::test_the_help_names_resizing_reset_size_and_the_gate_leaders`; Rust, `flow_actions_qml_tests.rs::the_size_actions_call_the_editor_and_read_the_charts_sizes`. None has run yet (no cargo, no program build before the batch); each fails on the base `pf9/leaders2` (no `box.resize`, no `into-mode` leader, no `size` in the chart).
