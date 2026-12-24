page: 16
section: 2
- SHARP-TEXT (`pf9/sharp`; Spec: 16 S335; 07 S158): `qml/FlowBox.qml`, `FlowConnection.qml`, `FlowGate.qml`, `FlowLane.qml`, `FlowInheritedChip.qml` draw every chart Text with `renderType: Text.QtRendering`; `FlowCanvas.qml` does the same for its hidden measuring items `_titleProbe` and `_foundProbe`. Guard: `test/unit/test_sharp_text.py` (`_CHART_TEXT`).

page: 16
section: 11
- Covered from 2026-12-24 (D-16-SHARP-TEXT, S335): `test_sharp_text.py` (`test_chart_text_uses_qt_rendering`, `test_chart_measuring_items_use_qt_rendering`: every chart Text in the six Flow files uses `Text.QtRendering`).
