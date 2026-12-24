page: 13
section: 2
- BEH-FIX-2 (2026-12-24, branch pf8/beh; Spec: 13 S124, S143; the S143 line (a device argument is its id or its shown name) was approved by the user, 'all approved as recommended', question 12 a of the 07:45 list), section 2 (files): changed `qml/open_ids.js` (`_deviceCard`: an open id's `device` argument is the device's id (guid, any case, braces or not) through Main.qml's `_cardForGuid` (the card-by-id owner MainDevices.qml and MainGoTo.qml use; it finds a card stacked under another too; the card's direction must match), else its shown name through `row_lookup.js` (13 S124); it kept its own lookup before and answered not_ready for the guid). The same lookup serves `page.deviceBindings`, `page.outputView` and `editor.sensitivity`. `open_ids.js` leaves `NOT_MOVED_YET` and joins `MOVED` in `test/unit/test_row_lookup.py`.

page: 13
section: 11
- `test/behaviour/test_future_calls.py` `test_window_open_finds_a_device_page_by_the_devices_id_or_its_shown_name` (branch pf8-beh; 13 S124, S143): `window.open page.deviceBindings` shows the Test Stick's page given its guid, the guid in capitals, or its shown name in lower case; fails on the old `open_ids.js` (the guid answered not_ready). It also un-blocks `test_binding_flow::test_edit_in_flow_editor_opens_the_editor_at_the_row` and `::test_insert_from_a_row_adds_one_box_without_the_editor`, which open the page by the guid.

page: 16
section: 11
- `test/behaviour/test_binding_flow.py` `test_bindings_connect_and_disconnect_are_one_api_step_each` (branch pf8-beh; 13 S187, 16 S24, S48): the box joined after the Tempo is a Smart Toggle (one point, out), so the loop step is drawn from a box that has an out point and is refused with the 16 S24 sentence. It joined a Map to vJoy box before, which has no point (16 S48), so the program rightly refused "Not connected: Map to vJoy has no point out." first.

page: 13
section: 10
- **BEH-FIX-3-GAP** (2026-12-24, open; BEH-FIX-3, pf8/beh; 13 S124, S143): a shown name that two devices share is refused by the one shared lookup (`row_lookup.js`), but the refusal reaches the caller of `window.open` as `not_ready` ("isn't showing"), not as S124's `bad_args` with the names that fit. The bridge that carries `open_ids.js`'s answer back (Main.qml's `_apiOpenIdRun` and Backend's open-id call) answers only true or false, so it has no reason to give. To-do: the bridge that carries the answer back needs a refusal reason (a text next to the false), so the caller is told "name fits several devices" with `bad_args`. No test drives the refusal yet: the harness's devices cannot be given one shown name (a card's name is its module folder's name, folders are unique, and a user's alias is not applied to a card of the test devices), so the case is untested end to end; `test/unit/test_row_lookup.py` covers the lookup's refusal itself. A test comes with the fix, on a harness that can name two devices alike.

page: 13
section: 11
- `test/behaviour/test_open_id_devices.py` `test_a_device_card_stacked_under_another_is_opened_by_its_id` (branch pf8-beh; 13 S124, S143): on a home where the Test Stick's card is stacked under a second card (the card stacks setting `second_stick+test_stick`), `window.open page.deviceBindings` by the Test Stick's guid shows its page; fails on the open_ids.js of `e25368f3e` (not_ready: `pileLeaders` leaves a stacked card out); proven 2026-12-24 against a copy of trial 5's res with that file swapped in. The file is a new one because `test_future_calls.py` is at the 1,500-line limit.
