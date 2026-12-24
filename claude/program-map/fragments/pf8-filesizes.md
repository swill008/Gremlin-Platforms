page: 15
section: 2
- PF8-FILESIZES (2026-12-24, `pf8/filesizes`; Spec: none (no behaviour change)): the plugin host's tests, `native/crates/app/src/plugin_host/tests.rs` (2,018 lines, over the 2,000-line test limit), are split by subject into `native/crates/app/src/plugin_host/tests/`: `mod.rs` (548; the fake plugin, loader and world, the rig and the shared helpers), `host.rs` (132; call limits, crash markers, turning on and off, Remove, the shown folder), `binding_requests.rs` (377; the Applier's binding requests), `control_targets.rs` (214; control targets, find uses, go to binding, remove, devices), `program_calls.rs` (326; tick, push, coalescing, the folder watch, program events), `audit_fixes.rs` (244; the 2026-12-20 audit fixes) and `worker_loads.rs` (211; late load, timer, merged device events, the shown mode). Pure moves: no test renamed, changed or dropped (42 tests moved; the `[test: ...]` tags now read `app::plugin_host::tests::<file>::<name>`).

page: 16
section: 2
- PF8-FILESIZES (2026-12-24, `pf8/filesizes`; Spec: none (no behaviour change)): `native/crates/core/src/profile_model/tests_undo.rs` (1,592 lines, counted as a program file, over its 1,500-line limit) keeps the list basics and the page, mode and capture tests (791) and declares four subject files in `native/crates/core/src/profile_model/tests_undo/`: `lock_tests.rs` (160; the Undo list while the profile runs and while a settings dialog is open), `round2_tests.rs` (164; job 61 wave 0 fixes, round 2), `page_step_tests.rs` (248; a profile change and a page's layout in one step, Discard's reach) and `mode_and_change_tests.rs` (254; a held step and a mode rename, `ModelChange::inputs`, steps naming the modes boxes' settings name). Pure moves: 24 tests moved, none renamed, changed or dropped; the `[test: ...]` tags now read `core::profile_model::tests_undo::<file>::<name>`.

page: 15
section: 11
- PF8-FILESIZES (`pf8/filesizes`; Spec: none (no behaviour change)): `cargo test -p gremlin_app --features qt --bins plugin_host::` lists the same 69 test names before and after the split of `plugin_host/tests.rs`; no new test.

page: 16
section: 11
- PF8-FILESIZES (`pf8/filesizes`; Spec: none (no behaviour change)): `cargo test -p gremlin_core --lib profile_model::` lists the same 186 test names before and after the split of `tests_undo.rs`; no new test.
