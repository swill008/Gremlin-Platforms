page: 16
section: 10
- **PF9-PANELS** (2026-12-24, fixed on branch pf9/panels; S105, S154): the Action Library's Plain actions group is sent closed at first (library_panel.rs); an unpinned open side panel's width is left out of the chart's "into view" rectangle (FlowCanvas coveredLeft/coveredRight, set by WindowBindingFlowEditor).

page: 07
section: 10
- **PF9-SHORTCUTS** (2026-12-24, fixed on branch pf9/panels; S133): the Keyboard Shortcuts list's rows stop at its scroll bar and a long key text wraps (ShortcutList.qml).

page: 16
section: 11
- `native/crates/ui/src/flow_editor_window/tests_library.rs`: `plain_actions_is_closed_at_first` (S154; added, branch pf9-panels).

page: 16
section: 11
- `test/qml/gremlin_style/tst_shortcut_list_bar.qml` (new; key column ends before the bar) and `tst_flow_canvas.qml` `test_bring_into_view_leaves_out_the_part_under_a_panel` (S105); `options_window/tests.rs` the Add Action Menu write sends ConfigChanged, `flow_editor_model.rs` `the_window_follows_the_options` (S135); branch pf9-panels.

page: 16
section: 2
- `qml/FlowCanvas.qml` (branch pf9-panels): `coveredLeft` / `coveredRight`, `_visibleWidth()`; Zoom to Fit and Zoom to Selection use the visible width (16 S105).

page: 07
section: 2
- `qml/ShortcutList.qml` (branch pf9-panels): rows stop at the scroll bar; a long key text wraps in at most 55% of the row (S133).
