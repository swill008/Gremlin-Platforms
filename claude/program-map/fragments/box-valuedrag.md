page: 16
section: 2
- VALUEDRAG (`box/valuedrag` off `pf9/t9c` `820fbc777`; Spec: 16 S83, S324, the user's answer to question 45 a, 2026-12-24): `qml/FlowCanvas.qml` (the press keeps the value it landed on, `_pressValue`; the release runs `flowEditor.box.value.edit {box, value}` only when the box move never started, flow_drag.js `START_PX`, the box drag's own threshold; a press that turns into a drag only moves the box; F2, Tab and Escape unchanged).

page: 16
section: 11
- Covered from 2026-12-24 (question 45 a; S83, S324): `tst_flow_value_drag.qml` (4: the press point is on the value; a drag from a value moves the box and opens no editor, fails on the old code; a click opens it after the select; Ctrl+click and a running profile open nothing).
