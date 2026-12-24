page: 16
section: 2
- NO-ACTIONS (2026-12-24, `pf8/help2`; Spec: 16 S62, the user's answer 10 a): the Setup panel's third filter shows **No actions** (`qml/FlowSetupPanel.qml`; the internal key `notBound` is kept: it is the `flowEditor.setup.filter` choice value, never shown, and the control API answers with the key, not the words); the Help topic (`qml/help/binding_flow_editor.js`), the What's New draft and the doc comment in `native/crates/ui/src/flow_editor_window/setup.rs` use the same word. The plugins' game-command **Not bound** is unchanged.

page: 16
section: 11
- Writing guide (2026-12-24, 16 S62): the two pending **Not bound** exceptions are gone from `ALLOW` in `test/unit/test_writing_guide_text.py`, so the guide test fails if a Gremlin input's filter says Not bound again.
