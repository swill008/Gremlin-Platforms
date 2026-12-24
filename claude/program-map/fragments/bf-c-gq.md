page: 16
section: 2
- CFIX-GQ split (`bf/c-gq`, 2026-12-24; Spec: none, no behaviour change): `qml/DetailLine.qml` (76; new): a control row's details line (pieces with " · " between, wrapped or cut with "…" and every piece in its tip), moved as is out of `qml/ControlTree.qml` (1242), where it was the inline `component DetailLine`; the tree's two `DetailLine { }` uses are unchanged. Keeps ControlTree under the 1300-line guard of `test/unit/test_control_tree_rows.py` (1311 on the job 69 tree: pf/trial2's 1299 plus 3217c8d3a's reveal guard).

page: 01
section: 10
- **CONFIRM-DEAD-ENTRY** (open, 2026-12-24, CFIX-GQ `bf/c-gq`; S140): `qml/confirm.js` keeps a question in its open-questions list (`_open`) when the question's window is destroyed while it is open (neither confirmed nor cancelled runs, so `_forget` does not): no user-facing effect found; the open-questions list keeps a dead entry. No fix. Seen in `test/qml/gremlin_style/tst_treat_as_question.qml`, whose words case read that entry until it took the newest one (297a69fb6).
