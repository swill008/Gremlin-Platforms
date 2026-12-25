page: 16
section: 2
- `qml/FlowConnection.qml`, `qml/FlowGate.qml`, `qml/FlowCanvas.qml`, `qml/FlowLane.qml` (gone since pf9/nbqml: renamed `qml/FlowItems.qml`), `qml/flow_cull.js` (branch pf9/chart; check items 25 and 26): an order number sits past its point's name (`pointLabel`, `pointLabelOf`); each gate draws the short line into it (`flowGateLeg`, `gatesOf` `legX`) and a control's connections leave the last gate (`lastGateOut` in `pathOf`).

page: 16
section: 10
- **CP-11-MARK** (open, 2026-12-24, pf9/chart; spec question): the unknown-kind box is drawn as any box (title is the kind's text, no mark). 16 S5 gives it no mark or words, so none was drawn; a mark ("can't run") is a new statement, to be asked: a) leave as is (recommended: the box shows its saved name, S5 holds), b) add a mark and its words to S5.

page: 16
section: 10
- **C2-16-OPEN** (open, 2026-12-24, pf9/chart; look): the black rounded shapes in running pictures are at the same screen places (x 233-268, y 331, 438, 835) in pictures with different chart scrolls, so no chart item draws them (the chart starts at x 286); not found in the chart QML. Candidate owners: the Setup panel's list scroll bar and tooltips, `SidePanel.qml`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_chart_marks.qml` (new, 3 cases; branch pf9/chart; Spec: 16 S68, S70, S71, S81): the order number clear of the point name; each gate has a line into it; a control's connection leaves the last gate.
- `test/qml/test_qml_pieces.py` (shared file, one line): `_AT_LEAST` gains `gremlin_style/tst_flow_chart_marks.qml: 3` (the guard `test_every_qml_file_has_a_minimum` needs every tst file listed).
