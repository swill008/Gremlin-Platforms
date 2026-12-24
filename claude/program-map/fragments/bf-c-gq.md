page: 16
section: 2
- CFIX-GQ split (`bf/c-gq`, 2026-12-24; Spec: none, no behaviour change): `qml/DetailLine.qml` (76; new): a control row's details line (pieces with " · " between, wrapped or cut with "…" and every piece in its tip), moved as is out of `qml/ControlTree.qml` (1242), where it was the inline `component DetailLine`; the tree's two `DetailLine { }` uses are unchanged. Keeps ControlTree under the 1300-line guard of `test/unit/test_control_tree_rows.py` (1311 on the job 69 tree: pf/trial2's 1299 plus 3217c8d3a's reveal guard).
