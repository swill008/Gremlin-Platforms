page: 16
section: 2
- `core/flow_layout/arrival.rs` (new; `arrival_shifts`, `Arriving`), `core/profile_model/arrival.rs` (new; `ProfileModel::place_arrivals`), `core/device_pack/wires.rs` `apply_wires`, `app/shell/data_calls/profile.rs` `profile.import` (branch pf9/world2; 16 S97; 08 S148; D-16-WORLD-CANVAS, "2a, 3a" question 2 a): the places of items that come from another profile (a Device Pack, a Device Library configuration, an import of bindings) are points on that profile's world plane, so before `add_inputs` the incoming starts, boxes and free control boxes of one mode keep their shape and move as one block (the same offsets, a gate measured from its control box) onto the first free row of their own mode's band here, below the items already drawn and over none (`arrival_shifts`: the target's view of everything, a row of `ROW` at a time, never sideways); `place_arrivals` reads a box's mode from its `<lane>` or the first incoming start that reaches it. Restore, Restore Import, Undo and a whole-profile import never call it, so they keep their points. `device_zip/collect.rs` (export) is unchanged: it writes the source's points.

page: 16
section: 3
- Where the places of arriving items land (D-16-WORLD-CANVAS): `flow_layout::arrival_shifts` is the one owner; every carrier calls `ProfileModel::place_arrivals` before it adds.

page: 16
section: 10
- **WORLD-BAND-ROOM** (still open, 2026-12-24; question 1 whether the bands below move when one grows is the user's): the arrival block lands on the band's first free row and does not grow the band (the bands come from the layout with no places), so a block can sit below its band's drawn extent until question 1 is answered.
- **WORLD-ARRIVAL** (closed 2026-12-24, user: "2a, 3a", question 2 a): where places from another profile land; closed by pf9/world2. A gate's moved place is carried inside its block and counted as covering its own cell.

page: 16
section: 11
- `native/crates/core/src/device_pack/tests/arrival.rs` (new, 3 tests; branch pf9/world2; 16 S97; 08 S148): `a_device_pack_lands_its_block_on_the_first_free_row_of_its_own_band`, `a_library_configuration_lands_its_boxes_and_free_control_box_as_one_block`, `a_restore_keeps_the_points_as_they_were_saved`. Changed to the new landing: `device_pack/tests/connections.rs` (`an_exported_file_imports_with_new_ids_and_the_same_flow`, `a_free_control_box_travels_with_its_device`), `device_pack/tests/flow_import.rs` (`an_import_gives_taken_boxes_connections_and_starts_new_ids_and_keeps_places`), `app/shell/data_calls/tests_connections.rs` (`export_and_import_carry_the_flow`).

page: 08
section: 2
- `core/flow_layout/arrival.rs`, `core/profile_model/arrival.rs`, `core/device_pack/wires.rs` (pf9/world2; 08 S148; 16 S97): a Device Pack or Device Library configuration's places land as one block on the first free row of their mode's band; see page 16.
