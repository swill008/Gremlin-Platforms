page: 16
section: 2
- EDIT-E2E (2026-12-24, `s2/edit-e2e`; Spec: 16 S83-S92, S324-S328): `test/behaviour/test_flow_edit_in_place.py` (new, ~480 lines; the program in test mode on a temporary home with an OSC module file of two targets: lines, set, Undo and Redo, a shared Mixer address saved in one write, Map to vJoy's used and not-claimed rows, New Mode, the running refusal, the several-box window, F2 Tab Esc, the control box's Note and Treat as), `test/unit/test_flow_value_ids.py` (new, ~100 lines; the seven ids of contract section 4 in `qml/flow_value_actions.js` once each and in `action_ids.txt`, the several-box menu row), `test/unit/test_flow_value_steps.py` (new, ~190 lines; each declared Number's step, range and decimals equal its form field, from `native/crates/app/tests/data/box_values.json`).

page: 16
section: 3
- EDIT-E2E owns no program behaviour: it pins the ids of `qml/flow_value_actions.js` (EDIT-QML) and the numbers declared in the registry (EDIT-DECL) against the forms' own fields.

page: 16
section: 4
- EDIT-E2E drives only the control API: `window.open`, `action.run` of `flowEditor.box.value.edit / choices / check / set / cancel` and `flowEditor.boxes.edit / set`, `window.key`, `profile.save`, `history.list`, `health.list`.

page: 16
section: 10
- **EDIT-E2E-DUMP** (2026-12-24, open; S324; for the lead): `test_flow_value_steps.py` reads `native/crates/app/tests/data/box_values.json`, which no Rust test writes yet. Its shape is fixed in the test's docstring (`{"values": [{kind, key, step, min, max, decimals}]}`, in the form's units, not scaled); the dump test belongs to EDIT-VALUES or the batch build, in the pattern of `write_action_ids`.
- **EDIT-E2E-PACK** (2026-12-24, open; S324; for the lead): the carry-through of an edited shared address into a Device Pack export (contract 5.6) has no control API call to drive, so the test covers the saved profile, the module file and History's entry only.

page: 16
section: 11
- EDIT-E2E (`s2/edit-e2e`; Spec: 16 S83-S92, S324-S328): 11 behaviour tests in `test_flow_edit_in_place.py` (each fails on the old code: none of the `flowEditor.box.value.*` ids exists, a box shows one line), 5 in `test_flow_value_ids.py` (fail: `flow_value_actions.js` and the ids do not exist), 3 in `test_flow_value_steps.py` (2 fail: no dump; the reader's own test passes today).
