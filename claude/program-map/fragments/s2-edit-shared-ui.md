page: 16
section: 2
- `native/crates/ui/src/backends/flow_shared.rs` (new, 48 lines; branch `s2/edit-shared-ui` on the box's `s2/edit-decl` `5be7a48a8`; S2 group EDIT-SHARED, ui part; Spec: 16 S325, 09 S200; contract edit-on-the-chart 3.8): `SharedItemsWorld`, what an in-place edit of a shared item (a Send OSC target's host and port, a Logical Device input's name, never its kind: question 2 a) changes in the program before the profile's lock: `edit_shared` (in memory; the step's `SharedChange`, naming only the item edited) and `restore` (the FlowEditor page restore, the insert world's own); `install`, `uninstall`, `installed`. The app's world is `app/flow_editor_host/shared_world.rs`.

page: 16
section: 2
- `native/crates/app/src/flow_editor_host/shared_world.rs` (new, 61 lines) and `shared_world/tests.rs` (new, 339 lines) (branch `s2/edit-shared-ui`; S2 group EDIT-SHARED, app part; Spec: 16 S325, 09 S200; contract edit-on-the-chart 3.8, 6.1): `AppSharedWorld`, the `SharedItemsWorld` over the program's one Logical Device rows and OSC rows (`ProgramOwners.logical` / `.osc`) through the same `OutsideOwners` the insert world (D-OWNERS' `insert_world.rs`) makes through, so the FlowEditor place has one page restore and a Redo's note stays where the insert world reads it; `install(owners, outside)` installs nothing (one log line) over owners that aren't the program's.

page: 16
section: 3
- S2 group EDIT-SHARED, ui and app parts (2026-12-24), section 3 (owns): nothing new is held. A shared item edited from a box stays its owner's (the OSC rows' targets list; the Logical Device rows' user label and its rule), in memory until the next File › Save Profile; the editor reaches them only through the insert world's `OutsideOwners` (one FlowEditor page restore, contract edit-on-the-chart 6.1).

page: 16
section: 4
- S2 group EDIT-SHARED, ui and app parts (2026-12-24), section 4 (entry points, code): `backends::flow_shared::{install, uninstall, installed}` and `SharedItemsWorld::{edit_shared, restore}` (EDIT-RULES' `value_set` of a shared value calls them before the profile's lock); `flow_editor_host::shared_world::install(owners, outside)`, called from `shell/program/screens.rs` after the insert world's install.

page: 16
section: 10
- **S2-EDIT-SHARED-WIRING** (2026-12-24, open; S325): the shared items world is written but not wired. `pub mod flow_shared;` (`ui/backends.rs`), `pub(crate) mod shared_world;` (`app/flow_editor_host.rs`) and the install line in `shell/program/screens.rs` are the lead's merge-only lines, and that line needs the `OutsideOwners` D-OWNERS' `insert_world::install` builds, which it doesn't hand back yet. It compiles only with the box's `core/flow_insert/shared_edit.rs` (`SharedEdit`, `SharedChange`, `OutsideOwners::edit_shared`) merged.

page: 16
section: 11
- S2 group EDIT-SHARED, app part (`s2/edit-shared-ui`; plain `cargo test -p gremlin_app flow_editor_host::shared_world`; each fails on `5be7a48a8`, which has no shared items world): S325, 09 S200 [test: rs:app::flow_editor_host::shared_world::tests::a_target_edited_from_a_box_is_in_memory_and_the_next_save_writes_it, rs:app::flow_editor_host::shared_world::tests::a_logical_name_edited_from_a_box_is_undone_and_redone_where_it_is]; contract edit-on-the-chart 6.1, one FlowEditor restore [test: rs:app::flow_editor_host::shared_world::tests::the_restore_is_the_insert_worlds_so_a_redos_note_reaches_it, rs:app::flow_editor_host::shared_world::tests::only_a_world_over_the_programs_rows_is_installed].
