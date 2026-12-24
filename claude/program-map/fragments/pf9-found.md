page: 16
section: 2
- FOUND-NO-WORDS (`pf9/found`; Spec: 16 S105, D-16-FOUND-NO-WORDS): `qml/FlowLane.qml` draws the found path's green outline only (the words item `flowBoxFound` and its backing `flowBoxFoundBacking` are gone); `qml/FlowCanvas.qml` loses `foundText`, `foundFont`, `foundWordsWidth` and the `_foundProbe` measuring item; `qml/FlowLive.qml` loses `foundText`; `qml/flow_cull.js` loses `FOUND_GAP`, `FOUND_PAD`, `foundWordsRight()` and the `foundW` and `zoom` parameters of `chartRight()`; `native/crates/ui/src/flow_editor_window/lights.rs` loses `FOUND_TEXT` (`found_json` is `{device, control}`); Help (`qml/help/binding_flow_editor.js`) describes the outline only.

page: 16
section: 11
- `tst_flow_canvas.qml` `test_found_outlines_the_control_with_no_words` (S105; no `flowBoxFound` or backing item and no item showing the old words); `tst_flow_lane_words.qml` and `tst_flow_canvas_view.qml` no longer pin the words; `flow_editor_window/tests.rs` `press_found_sets_found_json` expects `{device, control}`; `test/unit/test_sharp_text.py` counts one Text in `FlowCanvas.qml` (branch pf9-found).
