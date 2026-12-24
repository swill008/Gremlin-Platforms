page: 15
section: 2
- PF8-FILESIZES (2026-12-24, `pf8/filesizes`; Spec: none (no behaviour change)): the plugin host's tests, `native/crates/app/src/plugin_host/tests.rs` (2,018 lines, over the 2,000-line test limit), are split by subject into `native/crates/app/src/plugin_host/tests/`: `mod.rs` (548; the fake plugin, loader and world, the rig and the shared helpers), `host.rs` (132; call limits, crash markers, turning on and off, Remove, the shown folder), `binding_requests.rs` (377; the Applier's binding requests), `control_targets.rs` (214; control targets, find uses, go to binding, remove, devices), `program_calls.rs` (326; tick, push, coalescing, the folder watch, program events), `audit_fixes.rs` (244; the 2026-12-20 audit fixes) and `worker_loads.rs` (211; late load, timer, merged device events, the shown mode). Pure moves: no test renamed, changed or dropped (42 tests moved; the `[test: ...]` tags now read `app::plugin_host::tests::<file>::<name>`). At the merge of the box's checkpoint C (MERGE-C, 2026-12-24) the box's own split of the same file (`plugin_host/tests.rs` plus `tests/applier.rs`, `31f10a4d1`) was dropped for this one; the box's only change to the tests (`crate::test_registry::ensure_registry()` in place of `gremlin_actions::registry::install()`, `6a7e11df8`) is carried into `mod.rs` (`desk`) and `worker_loads.rs`, and the box's `tests::applier::` tags follow the test to its file here.

page: 16
section: 2
- PF8-FILESIZES (2026-12-24, `pf8/filesizes`; Spec: none (no behaviour change)): the PC's split of `native/crates/core/src/profile_model/tests_undo.rs` into `tests_undo.rs` plus four `*_tests.rs` files was dropped at the merge of the box's checkpoint C (MERGE-C, 2026-12-24), which had already split the same file by subject into `native/crates/core/src/profile_model/tests_undo/` (`7ef54245c`) and added tests to it after: `mod.rs` (163; the module doc, imports, constants and shared helpers), `list.rs` (384), `modes_and_lock.rs` (309), `put_back.rs` (301), `mode_names.rs` (487), `combined.rs` (260), `model_change.rs` (110) and `round2.rs` (169). The box's split is the one kept: every file is under the 1,500-line limit, one subject per file, and it holds all 58 tests (the 46 both sides had plus the box's 12 new ones); the `[test: ...]` tags read `core::profile_model::tests_undo::<file>::<name>` with the box's file names.

page: 15
section: 11
- PF8-FILESIZES (`pf8/filesizes`; Spec: none (no behaviour change)): `cargo test -p gremlin_app --features qt --bins plugin_host::` lists the same 69 test names before and after the split of `plugin_host/tests.rs`; no new test.

page: 16
section: 11
- PF8-FILESIZES (`pf8/filesizes`; Spec: none (no behaviour change)): the PC's undo split is replaced by the box's (see section 2); MERGE-C's sorted name diff of `profile_model/tests_undo/` gives the box's 58 names, none lost or doubled, and every one of the PC's 46 names is among them; no new test from this batch.
