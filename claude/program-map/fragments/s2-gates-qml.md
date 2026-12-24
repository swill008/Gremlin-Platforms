page: 16
section: 2
- `qml/FlowCentralGate.qml` (new, 171 lines; branch s2-gates-qml): a gate several paths pass, drawn once (central box, D-6): dashed box, title / state / count, numbered points on both sides, a differing path's words beside its point, lights and hover on points, title only below 60%.

page: 16
section: 2
- `qml/flow_central.js` (new, 163 lines; branch s2-gates-qml): pure helpers for the central boxes: `gatesOf`, `throughOf`, `outOf`, `rowPieces` (pieces 1-2 of a path's line), `hitAt`, `pieceAt`, `routeRound` (an Xbox-only path goes round a Claim box), `rects`.

page: 16
section: 3
- The central boxes' drawing and hit kinds (`central`, `centralPoint`, `row`), the pieces of a path's line before its first connection, and a path's own Pause gate (`FlowGate.qml`, `flow_cull.js` `gatesOf`) are QML's; every word is Rust's.

page: 16
section: 4
- `flow_cull.js` `visible()` makes `central` and `pieces` per lane; `hitAt()` answers `central`, `centralPoint` and `row` after boxes and before a path's own gates; `pathOf()` starts a connection at the last gate's right point (`Central.outOf`).

page: 16
section: 10
- **GATES-QML-MERGE** (2026-12-24, open; S70-S73, S75, S102, S107, S109): the merge-only lines of the central boxes in `FlowLane.qml`, `FlowCanvas.qml`, `flow_drag.js`, `flow_lights.js`, `FlowBox.qml` and the `_AT_LEAST` row of `test/qml/test_qml_pieces.py` are the lead's (contract 4.3); until they are merged `FlowLane.qml` still passes the deleted `FlowGate.paused`.

page: 16
section: 11
- `test/qml/gremlin_style/tst_flow_central_gates.qml` (new, 13 cases; branch s2-gates-qml): the central boxes' points, words, lights, hover, hits, zoomed-out title, paused Pause box, Xbox-only routing and a path's own Pause gate; `tst_flow_lane_words.qml` gains the Pause gate's column and reason (2 cases).
