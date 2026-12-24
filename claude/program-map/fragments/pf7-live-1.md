page: 16
section: 2
- PF7-1 (2026-12-24, `pf7/live-1`; Spec: 16 S110): `qml/FlowConnection.qml` draws a lit axis connection's value as a framed chip (`flowConnectionValue`, its words `flowConnectionValueText`, new) just left of the in point of the box the value goes into, instead of plain text at the middle of the line.

page: 16
section: 11
- PF7-1 (`pf7/live-1`; Spec: 16 S110): the 3 cases of `test/qml/gremlin_style/tst_flow_connection_value.qml`, through the real `FlowCanvas.qml` and `FlowLane.qml` on the live view's axis path (X Axis, Mode and Claim gates, Response Curve, Map to vJoy): the value sits just left of the in point of the box it goes into, centred on the line (0.42 on Claim -> Response Curve, 0.31 on Response Curve -> Map to vJoy); it is clear of the Claim gate drawn over the line, "-1.00" too; it is a framed chip (lit green frame, filled, fully rounded) and a connection the event did not take shows none. All 3 fail on 81274781b, where the value was plain text at the middle of the line, between the Mode and Claim gates (live view F2).

page: 16
section: 10
- **PF7-F2-ZOOM** (2026-12-24, open; S102, S110; for the lead): the connection value chip (`qml/FlowConnection.qml` `flowConnectionValue`) has a fixed 10-unit font, so it shrinks with the chart (about 3.5 px at 35%), as the inherited chip did before F4; `FlowConnection` gets no zoom from `FlowLane.qml` or `FlowCanvas.qml`. A `10 / zoom` font would not fit the 40 units between the Claim gate and the next box below about 80%, so a fix needs a decision (hide the value in chip mode, or let it grow over the gap).
