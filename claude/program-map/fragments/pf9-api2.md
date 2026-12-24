page: 13
section: 2
- Control calls fixes (2026-12-24, branch pf9/api2; Stage 1 check items 29-33): `native/crates/app/src/shell/profile_calls.rs` (`profile.load` always answers `load_warnings`, a list, and works Health out for the new profile first), `native/crates/app/src/test_mode/engine_calls.rs` (the same list), `native/crates/app/src/shell/data_calls/bindings_write.rs` (the move's History words count places from 1), `native/crates/app/src/main_health.rs` (`count` and `open_findings` settle the open rows first), `native/crates/core/src/search_index/notify.rs` (`SearchIndex::settle_open`).

page: 08
section: 2
- Control calls fixes (2026-12-24, branch pf9/api2; item 31): `native/crates/core/src/device_pack/apply.rs`: `PackImport::refusal` (asked before the autosave) now also gives a file's own refusals (newer program, no device name, nothing chosen) through one `early_refusal` that `apply_zip_steps` uses too, so a refused `device.import` writes no History line.

page: 13
section: 11
- Control calls fixes (2026-12-24, pf9/api2): [test: rs:app::shell::profile_calls::tests::profile_load_reads_the_file_once_and_leaves_the_runs_copy_to_the_window, rs:app::shell::data_calls::tests_connections::bindings_move_says_places_from_one, rs:core::search_index::tests::settling_the_open_profile_does_not_wait_for_the_delay, rs:core::device_pack::tests::import_core_fixes::refusals_the_import_makes_are_asked_before_the_autosave]

- Tests (main_health/tests.rs, shell/profile_calls/tests.rs): `HealthCount::count`, `open_findings` and `profile_load` settle a waiting profile notice (`pending_notice_over`; `set_test_program_health` is a test-only per-thread count for `program_health()`).
