page: 13
section: 2
- BEH-FIX (2026-12-24, branch pf8/beh; Spec: 13 S124, S143), section 2 (files): changed `qml/open_ids.js` (`_deviceCard`: an open id's `device` argument is the device's id (its guid, any case, braces or not) or its shown name without case, the id first; it was the shown name only, so `window.open {id: page.deviceBindings, args: {device: <guid>}}` answered not_ready "isn't showing; it can't be shown now" while `bindings.list` and the Binding Flow Editor's open take the guid). The same lookup serves `page.deviceBindings`, `page.outputView` and `editor.sensitivity`.

page: 13
section: 11
- `test/behaviour/test_future_calls.py` `test_window_open_finds_a_device_page_by_the_devices_id_or_its_shown_name` (branch pf8-beh; 13 S124, S143): `window.open page.deviceBindings` shows the Test Stick's page given its guid, the guid in capitals, or its shown name in lower case; fails on the old `open_ids.js` (the guid answered not_ready). It also un-blocks `test_binding_flow::test_edit_in_flow_editor_opens_the_editor_at_the_row` and `::test_insert_from_a_row_adds_one_box_without_the_editor`, which open the page by the guid.

page: 16
section: 11
- `test/behaviour/test_binding_flow.py` `test_bindings_connect_and_disconnect_are_one_api_step_each` (branch pf8-beh; 13 S187, 16 S24, S48): the box joined after the Tempo is a Smart Toggle (one point, out), so the loop step is drawn from a box that has an out point and is refused with the 16 S24 sentence. It joined a Map to vJoy box before, which has no point (16 S48), so the program rightly refused "Not connected: Map to vJoy has no point out." first.
