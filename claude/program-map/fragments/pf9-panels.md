page: 16
section: 10
- **PF9-PANELS** (2026-12-24, fixed on branch pf9/panels; S105, S154): the Action Library's Plain actions group is sent closed at first (library_panel.rs); an unpinned open side panel's width is left out of the chart's "into view" rectangle (FlowCanvas coveredLeft/coveredRight, set by WindowBindingFlowEditor).

page: 07
section: 10
- **PF9-SHORTCUTS** (2026-12-24, fixed on branch pf9/panels; S133): the Keyboard Shortcuts list's rows stop at its scroll bar and a long key text wraps (ShortcutList.qml).

page: 16
section: 11
- `native/crates/ui/src/flow_editor_window/tests_library.rs`: `plain_actions_is_closed_at_first` (S154; added, branch pf9-panels).
