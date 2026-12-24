page: 13
section: 2
- FIX-OPEN (2026-12-24, branch pf9/open; Spec: 13 S124, S143, S162): new `native/crates/core/src/device_match.rs` (the one match of a device by its id or its shown name by the naming rule: case and runs of spaces ignored; `find`, `refusal`, `is_id`); `window.open` resolves a `device` argument through it before any page or editor looks (`ui/src/window_plumbing/tools/window_calls.rs`, `Commands::devices`, `app/src/shell/window_calls.rs`, `ctl_calls.rs` `device_rows`); the Binding Flow Editor's `show_control` (`ui/src/flow_editor_window/setup.rs`), `devices.info` and the device export use it too; `qml/open_ids.js` finds a card by id only (its own name lookup is gone, `open_ids.js` leaves `MOVED` in `test/unit/test_row_lookup.py`).

page: 13
section: 10
- **DEVICE-NAME-SPACES** (2026-12-24, open; S124, 02 S151): the Device Bindings page's card label keeps a double space the naming rule (`naming::clean`) squeezes in `devices`, `device-map-last-device` and the History; matching now ignores the difference, the label is unchanged (the decision on the label is the user's).

page: 13
section: 11
- FIX-OPEN tests: `core/src/device_match.rs` (two-space name, id forms, missing, shared name), `ui/.../window_calls/tests.rs` (`window_open_resolves_a_device_by_id_or_shown_name`, `window_open_refuses_a_missing_device_as_not_found`), `test/behaviour/test_future_calls.py` (`test_window_open_refuses_a_device_that_is_not_there_as_not_found`, `test_window_open_takes_the_editor_by_the_devices_shown_name`).

page: 13
section: 2
- FIX-OPEN 2 (2026-12-24, branch pf9/open; Spec: 13 S71, S124, S143): `app/src/shell/data_calls/helpers.rs` `device_arg` (the `device` of `bindings.list` and every call through `key_of`, so `bindings.add`, `bindings.set` and the rest, goes through `device_match` over `World.devices` and the open profile's devices; a missing name is `not_found`); `data_calls.rs` (`World.devices`, `register` takes the device source), `claude/control-api-help.json` (the two `device` helps); tests `data_calls/tests.rs::a_device_argument_may_be_a_shown_name_and_a_missing_one_is_not_found` and `window_calls/tests.rs::window_open_by_a_twins_id_opens_the_twin_and_a_shared_name_is_bad_args`.
