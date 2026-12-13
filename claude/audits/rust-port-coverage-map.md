# Rust port: Python to Rust coverage map (2026-12-13)

Written 2026-12-13 by COVERAGE-MAP (user approved), on branch fu21-coverage (from fu21-j3 dc359ea99). Docs only: nothing was built or run, and no program code was changed. It is the J3 checkpoint's checklist: every Python program file on this branch has one row, with its Rust owner, a status, the parity proof and the open items.

Scope: every `*.py` under `gremlin/` and `action_plugins/`, plus `joystick_gremlin.py` and `input_tester.py`, from `git ls-files` (268 files; the lead's estimate was about 266). Rows are grouped by the program-map page that owns the subsystem. Rust paths are under `native/crates/` unless they start with `test/` or `claude/`. "G" paths were written out in full (`test/golden_files/...`).

## Summary

| Status | Files |
|---|---|
| ported | 198 |
| hybrid-only | 49 |
| frozen test reference | 0 |
| data side | 9 |
| not ported / gap | 6 |
| not needed | 6 |
| **Total** | **268** |

The "frozen test reference" count is 0 on purpose: the frozen copies are the `testdata/frozen_*.py` files inside `native/crates/**` and `test/unit/frozen_*.py` (tracker TMP-31, TMP-32), which are outside this scope. Every Python file marked ported or hybrid-only here is still in the tree, because the golden generators (`test/golden_files/make_*.py`) import them until the user answers the delete list question 1 (D-RUST-J-PY-SOURCES keeps a frozen copy under `reference/python/` after J3, not made yet).

Unverified rows (status or owner marked "unverified", reason in the row): 26. They are listed at the end of this section.

### Not ported / gap rows (J3 checklist item 1)

| Python file | What is missing | Open items |
|---|---|---|
| `gremlin/trace_timing.py` | not ported / gap (unverified: nothing outside trace.rs and its tests calls `timing`; the per-hop stamps and the 10 s summary of trace_timing.py have no Rust caller found) | to confirm with the lead |
| `gremlin/validate.py` | not ported / gap (unverified: report-only rule checks that the Python tests run after every test (page 01 line 83); no Rust owner and no decision that drops it found) | ask whether it is a test tool (then not needed) or a program feature |
| `gremlin/watchdog.py` | not ported / gap (Log When Not Responding: stall detection, wait chain and stack samples; page 14 says "the watchdog is not wired"; stage-j section 2a names it as a port) | page 14 s10 (window state note); stage-j group F |
| `gremlin/device_paths.py` | not ported / gap (the HID instance path owner does not exist; TMP-318) | TMP-318 (open); the hid_path trait is answered with "" in app/src/tester_wiring.rs |
| `gremlin/osc_tosc.py` | not ported / gap (TouchOSC `.tosc` import: `touchosc_rows`, `touchosc_preview`, `import_touchosc`; page 14 OSC-ROWS-NOT-MOVED, open) | OSC-ROWS-NOT-MOVED (page 14 s10) |
| `gremlin/ui/osc_bulk.py` | not ported / gap (unverified: capture exists, the bulk skip logic found nowhere; page 14 OSC-ROWS-NOT-MOVED lists the Listen and Bulk capture slots as the runtime's) | OSC-ROWS-NOT-MOVED |

Not in this list but related, because the Python file is marked ported while a part of it is open: `gremlin/auto_mapping_tool.py` (the mapper run, TMP-83), `gremlin/profile_switch.py` (TMP-760), `gremlin/mode_manager.py` and `gremlin/mode_delete.py` (TMP-661), `gremlin/edits.py` and `gremlin/logical_device.py` (R20), `gremlin/trace_watch.py`, `gremlin/modules/device_class.py` (the `devices` control call, D95). See their rows.

### Parity proof: none found (J3 checklist item 2)

Ported or data-side rows for which no golden, parity test, behaviour test or smoke was found that names the file's behaviour.

| Python file | Note |
|---|---|
| `gremlin/error.py` | none found |
| `gremlin/log_level.py` | none found as its own test |
| `gremlin/util.py` | none found as one test |
| `gremlin/modules/device_class.py` | none found |
| `gremlin/modules/hardware.py` | none found |
| `gremlin/common.py` | none found |
| `gremlin/ui/unknown_action_model.py` | none found |
| `gremlin/ui/util.py` | none found |
| `gremlin/osc_persist.py` | none found |

### Parity proof: Rust unit tests only (weaker, J3 checklist item 3)

These have Rust tests but no golden or other file generated from Python was found: `gremlin/threads.py`, `gremlin/trace_targets.py`, `gremlin/device_helpers.py`, `gremlin/input_refresh.py`, `gremlin/process_monitor.py`, `gremlin/windows_event_hook.py`.

### Unverified rows

| Python file | Why unverified |
|---|---|
| `gremlin/error.py` | unverified: owner matched by name only |
| `gremlin/log_level.py` | unverified: matched by a doc comment and the setting; not read line by line |
| `gremlin/threads.py` | unverified: owner matched by name and doc comments |
| `gremlin/trace_timing.py` | unverified: nothing outside trace.rs and its tests calls `timing`; the per-hop stamps and the 10 s summary of trace_timing.py have no Rust caller found |
| `gremlin/trace_watch.py` | unverified: owner found by comments in modules.rs; the watch's own lines not compared |
| `gremlin/util.py` | unverified: 1162 lines with no single owner; not checked function by function |
| `gremlin/validate.py` | unverified: report-only rule checks that the Python tests run after every test (page 01 line 83 |
| `gremlin/ui/model_factory.py` | unverified: not on the tracker; the Rust program registers its types in program_types::install |
| `gremlin/ui/type_aliases.py` | unverified: not on the tracker or the delete list; PySide6 type helpers |
| `gremlin/event_helpers.py` | unverified: matched by a comment only |
| `gremlin/input_fields.py` | unverified: describes the Rust `InputIdentifier` QObject fields for Python; not on the tracker |
| `gremlin/input_tester/steam.py` | unverified: matched by name `steam_running` |
| `gremlin/modules/device_class.py` | unverified: matched by doc comments only; page 14 notes the ModulePairingPort has no Rust owner for `device_class` |
| `gremlin/modules/gate.py` | unverified: matched by `gate_sources` |
| `gremlin/modules/hardware.py` | unverified |
| `gremlin/base_classes.py` | unverified: 864 lines of base types matched through several Rust files |
| `gremlin/types.py` | unverified: 867 lines of enums and data types; not checked one by one |
| `gremlin/common.py` | unverified: matched by one comment |
| `gremlin/ui/unknown_action_model.py` | unverified: matched by one string |
| `gremlin/ui/action_models.py` | unverified: Python registry tag to model; not named on the tracker, TMP-4 is the nearest row |
| `gremlin/ui/util.py` | unverified: 428 lines of mixed helpers, matched in several files |
| `gremlin/fsm.py` | unverified: the Python helper class `FiniteStateMachine` has no Rust twin; the actions that used it are ported |
| `gremlin/osc_persist.py` | unverified: functions spread over several Rust files |
| `gremlin/ui/osc_bulk.py` | unverified: capture exists, the bulk skip logic found nowhere; page 14 OSC-ROWS-NOT-MOVED lists the Listen and Bulk capture slots as the runtime's |
| `gremlin/device_key.py` | unverified: matched by name |
| `action_plugins/common.py` | unverified: shared helpers matched in several action files |

## How the statuses were decided

Sources read, all named files: `claude/program-map/01` to `14` (section 2 file lists, section 3 owners, section 10 gaps and section 11 test lists, with page 14 searched by name, not read line by line, because it is 770 KB), `claude/plans/rust-port-hybrid-delete-list.md`, `claude/plans/rust-port-temporary-code.md` (the tracker), `claude/plans/rust-port-stage-j.md` (sections 2 and 3, decisions 1 to 14), `claude/audits/rust-port-differences.md` (D and R numbers), `test/golden_files/` and the `testdata/` and `tests/` folders in `native/crates`. The two smoke result files named in the task are not on this branch: they are on branch `rust-port` (commit 744b9ab9e), and were read with `git show`; the J3-SMOKE3 result is at the end of the second file.

1. **Rust owner.** Taken in this order: the program map page (section 2 and 3), page 14 blocks, the tracker, then a search of `native/crates` for the Python file path (Rust doc comments such as "Python `gremlin/x.py`" name their source in most files), then for the Python class and function names. A match by a comment or one name only is marked "unverified".
2. **ported.** A Rust owner exists with the behaviour. The Python file is still in the tree (see the note under the summary table).
3. **hybrid-only.** The file is on the delete list (`rust-port-hybrid-delete-list.md` section A, or a TMP row 1 to 7, 34, 36, 40 to 46, 49, 51), or its job is only to host or call a Rust screen from PySide6 (the `action_plugins/*/model.py` stubs, which only register a Rust editor model). Where a facade has a Rust owner the owner is named, so the behaviour is also counted as ported.
4. **data side.** The nine `action_plugins/*/model.py` files that still hold data functions the Rust editor calls (Macro, Condition, Response Curve, Map to Logical Device, Reference, Send OSC, Map to Xbox, Map to Keyboard, Merge Axis), decided by the count of `def` lines (4 or more) in the file.
5. **not ported / gap.** No Rust owner found after the search above, or the page or the tracker says the part is not built. Each row says what is missing.
6. **not needed.** Empty package markers, and `gremlin/gc_guard.py` (Python's cycle collector; stage-j section 2a and D-RUST-J-PYSPEC).
7. **Parity proof.** The test that compares Rust with Python: a golden from `test/golden_files/` (made by a `make_*.py` generator running Python), a `testdata/` golden inside a crate, a `*_vs_python.rs` test, or a smoke result. The existence of the golden files was checked by name; I did not run any test, so "proof" means the test exists, not that it passes today.
8. **Open items.** TMP rows from the tracker (status in brackets where the row is not open), D and R numbers from the differences list, and page 14 section 10 names. D numbers were matched by subsystem keyword, since the list rarely names Python files; check the D row text before relying on one.

## The map

### 01 App shell (55 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/__init__.py` (3) | none (package marker, 3 lines) | not needed (empty package marker; Rust crates have no equivalent) | n/a | none |
| `gremlin/activity_log.py` (111) | core/src/activity_log.rs, app/src/activity.rs (facade ui/src/facade/activity_log.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/activity_log_expected.json; test/unit/test_activity_log_facade.py | TMP-33, TMP-34 |
| `gremlin/binding_edit.py` (425) | core/src/binding_edit.rs, ui/src/backends/binding_edits.rs | ported | core/src/binding_edit/testdata (2 files) and tests | none |
| `gremlin/config.py` (657) | core/src/config.rs, core/src/settings_registry.rs (+ table.rs) (facade ui/src/facade/config.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/config_facade_expected.json, test/golden_files/settings_registry_expected.json; core/src/config.rs and settings_registry/tests.rs | TMP-33, TMP-34; page 14 s10 RUST-CFG-CALLER-HOOKS (narrowed); D91 |
| `gremlin/deferred_write.py` (130) | core/src/config.rs (`defer_saves`, `flush`), app/src/activity.rs (`flush_all`) | hybrid-only (`hold` marker; deferred saves live in `core::config`) | none found as its own test (covered through config and activity-log goldens; unverified) | TMP-49 (marker at `hold`) |
| `gremlin/diagnostics.py` (398) | os_win/src/diagnostics.rs, app/src/diag_source.rs, ui/src/diagnostics_model.rs | ported | test/golden_files/diagnostics_expected.json, test/golden_files/diagnostics_rows_expected.json, test/golden_files/diagnostics_backend_expected.json; os_win/src/diagnostics/tests.rs | TMP-93 (`no_window_state`), TMP-61; D-J3-DIAG-VERSIONS (accepted); D2 and D3 removed |
| `gremlin/error.py` (103) | core/src/error.rs (unverified: only `GremlinError`-style error text found, not checked line by line) | ported (unverified: owner matched by name only) | none found | none |
| `gremlin/error_report.py` (76) | os_win/src/crash_dump.rs (crash.log line plus minidump), core panic hook in core/src/log.rs | ported (decision D-RUST-J-CRASH: minidump plus one crash.log line; Python's faulthandler text is not copied) | os_win/src/crash_dump/tests.rs | 01 S100 to be reworded at J3 (D-RUST-J-PYSPEC); thread-exception hook: unverified |
| `gremlin/gc_guard.py` (115) | none | not needed (Python's cycle collector only; Rust has none. stage-j section 2a rows 22-23 and decision D-RUST-J-PYSPEC) | n/a | 01 S98a to be reworded at J3 |
| `gremlin/health.py` (345) | core/src/health.rs, ui/src/backends/health.rs, ui/src/health_model.rs, ui/src/health_window.rs | ported | core/src/health/testdata (2 files) and tests; ui/src/backends/health/tests.rs | TMP-10, TMP-90 (stand-in open profile) |
| `gremlin/log_feed.py` (165) | core/src/log_feed.rs, ui/src/backends/live_log.rs | ported | test/golden_files/log_feed_expected.json, test/golden_files/live_log_backend_expected.json; core/src/log_feed/tests.rs | D75, D76 |
| `gremlin/log_file.py` (87) | core/src/log_file.rs, core/src/log.rs (facade ui/src/facade/log_file.rs) | hybrid-only (Python facade over the Rust owner) | Rust unit tests in core/src/log_file.rs; no Python golden found (unverified) | TMP-33, TMP-34 |
| `gremlin/log_level.py` (69) | core/src/log_feed.rs (level names), core/src/settings_registry/table.rs | ported (unverified: matched by a doc comment and the setting; not read line by line) | none found as its own test | none |
| `gremlin/log_once.py` (36) | actions/src/log_once.rs, core/src/run_scope.rs (`kept_until_next_run`) | ported | core `run_scope::tests::kept_values_survive_stop_and_drop_at_run_start` | D70 (sound host warnings) |
| `gremlin/notice.py` (99) | core/src/notices.rs, core/src/notices/hub.rs | ported | test/golden_files/notice_order.json; core/src/notices/tests.rs | none |
| `gremlin/qt_log.py` (240) | app/src/shell/qt_log.rs, os_win/src/stderr_pipe.rs | ported | os_win/src/stderr_pipe/tests.rs; app/src/shell/tests.rs | none |
| `gremlin/rust_ui.py` (91) | none (loader of the Rust module into PySide6) | hybrid-only (delete list A, TMP-2) | n/a | TMP-2 |
| `gremlin/search_index.py` (696) | core/src/search_index.rs, ui/src/backends/search.rs | ported | core/src/search_index/testdata (2 files) and tests; ui search backend golden (testdata) | TMP-12 (search_python.rs) |
| `gremlin/search_query.py` (675) | core/src/search_query.rs (+ pyre.rs, pychars.rs, suggest.rs) | ported | core/src/search_query/testdata (8 files) and tests | D84 (regex) |
| `gremlin/settings_layout.py` (529) | ui/src/backends/options_window/layout.rs, app/src/program_history.rs | ported | test/golden_files/options_backend.json; test/golden_files/settings_registry_expected.json | none |
| `gremlin/signal.py` (151) | core/src/notices.rs + notices/hub.rs (facade ui/src/facade/notices.rs, ui/src/signal_object.rs) | hybrid-only (the file is the Python side of the hub; hub stays) | test/golden_files/notice_order.json | TMP-5, TMP-24 |
| `gremlin/text_diff.py` (124) | core/src/text_diff.rs | ported | test/golden_files/text_diff_expected.json | none |
| `gremlin/threads.py` (630) | core/src/threads.rs | ported (unverified: owner matched by name and doc comments) | core threads unit tests (bounded waits); no Python golden found | ERR-TEXT removed |
| `gremlin/trace.py` (1581) | core/src/trace.rs, ui/src/backends/trace.rs | ported | core/src/trace.rs tests; test/golden_files/trace_backend_expected.json (UI side); frozen_trace_model.py | page 14 s10 RUST-TRACE-CALLER-HOOKS (narrowed) |
| `gremlin/trace_targets.py` (76) | app/src/trace_targets.rs | ported | app unit tests in trace_targets.rs; no golden found | none |
| `gremlin/trace_timing.py` (377) | core/src/trace.rs has the TIMING channel (`timing`, `timing_on`, closing summary) | not ported / gap (unverified: nothing outside trace.rs and its tests calls `timing`; the per-hop stamps and the 10 s summary of trace_timing.py have no Rust caller found) | none found | to confirm with the lead |
| `gremlin/trace_watch.py` (266) | core/src/modules.rs (out-of-step watch, `OUT_OF_STEP` in core/src/trace.rs) | ported (unverified: owner found by comments in modules.rs; the watch's own lines not compared) | core modules tests (`test_stop_rest_is_not_out_of_step` port, modules.rs:3872) | none |
| `gremlin/ui/__init__.py` (3) | none (package marker, 3 lines) | not needed (empty package marker) | n/a | none |
| `gremlin/ui/backend.py` (871) | ui/src/backend_model.rs, ui/src/backends/main_backend.rs, ui/src/main_window/backend.rs | hybrid-only (Python face of the Rust Backend) | test/golden_files/main_backend_expected.json, test/golden_files/edit_lock_expected.json; smoke 2 (Device Bindings, Run) | TMP-6, TMP-41, TMP-8; TMP-83 |
| `gremlin/ui/backend_host.py` (350) | ui/src/backends/main_backend.rs, app/src/main_window.rs | hybrid-only (delete list A) | test/golden_files/main_backend_expected.json | TMP-42 |
| `gremlin/ui/debug_mode.py` (96) | ui/src/debug_mode_model.rs, ui/src/backends/debug_mode.rs | ported | test/golden_files/debug_mode_expected.json | none |
| `gremlin/ui/folder_memory.py` (120) | ui/src/folder_memory.rs, ui/src/folder_memory_model.rs | ported | test/golden_files/folder_memory_expected.json; ui/src/folder_memory/tests.rs | none |
| `gremlin/ui/highlight_option.py` (65) | ui/src/option_models.rs, ui/src/backends/option.rs | ported | ui/src/backends/option/tests.rs | none |
| `gremlin/ui/live_debug.py` (114) | ui/src/live_debug_model.rs, ui/src/live_log_window.rs | ported | test/golden_files/live_log_backend_expected.json; ui/src/live_log_window/tests.rs | D75 |
| `gremlin/ui/log_option.py` (85) | ui/src/option_models.rs, ui/src/backends/option.rs | ported | ui/src/backends/option/tests.rs; test/golden_files/options_backend.json | TMP-6 (marker) |
| `gremlin/ui/model_factory.py` (170) | ui/src/program_types.rs (`install`) | hybrid-only (unverified: not on the tracker; the Rust program registers its types in program_types::install) | none found | flag 9 (delete list) |
| `gremlin/ui/option.py` (381) | ui/src/options_window.rs, ui/src/options_window_model.rs, ui/src/backends/options_window.rs, app/src/options_host.rs | ported | test/golden_files/options_backend.json, test/golden_files/ctl_option_answers.json; smoke 2 (Options, Scripts page) | D53, D94 (R29) |
| `gremlin/ui/rust_install.py` (12316) | every screen backend in ui/src/backends/*.rs and app/src/*_wiring.rs | hybrid-only (delete list A) | the per-screen goldens `test/golden_files/*_backend*.json` were made from it (generators import it, flag 5) | TMP-1; flag 5, 6 |
| `gremlin/ui/rust_objects.py` (92) | none (Rust objects made from Python) | hybrid-only (delete list A) | n/a | TMP-46 |
| `gremlin/ui/search_model.py` (97) | ui/src/search_model.rs, ui/src/search_window.rs | ported | ui search tests; smoke (Search window) unverified | TMP-12, TMP-92 (removed) |
| `gremlin/ui/shell_option.py` (81) | ui/src/backends/options_window.rs, app/src/options_host.rs (named in options_host.rs docs) | ported | test/golden_files/options_backend.json | none |
| `gremlin/ui/trace_model.py` (78) | ui/src/trace_model.rs, ui/src/trace_window.rs, ui/src/backends/trace.rs | ported | test/golden_files/trace_backend_expected.json; ui/src/trace_window/testdata/ (frozen_trace_model.py, gen_golden.py) | none |
| `gremlin/ui/type_aliases.py` (68) | none (PySide6 `QmlElement` aliases) | hybrid-only (unverified: not on the tracker or the delete list; PySide6 type helpers) | n/a | none |
| `gremlin/ui/ui_scale_option.py` (107) | ui/src/option_models.rs, ui/src/backends/option.rs | ported | test/golden_files/options_backend.json; ui/src/backends/option/tests.rs | TMP-6 (marker), TMP-54 (Python test) |
| `gremlin/ui/ui_state.py` (140) | ui/src/ui_state_model.rs, ui/src/main_window/ui_state.rs | hybrid-only (delete list A) | ui crate tests; smoke 2 | TMP-43 |
| `gremlin/ui/update_model.py` (223) | ui/src/update.rs, ui/src/update_model.rs, ui/src/backends/update.rs, ui/src/whats_new.rs | ported | test/golden_files/update_backend.json, test/golden_files/whats_new_backend.json | TMP-6 (marker); D60 |
| `gremlin/ui/window_placement.py` (522) | ui/src/window_placement.rs, ui/src/window_placement_model.rs, app/src/tool_hosts/placement.rs | ported | ui/src/window_placement/tests.rs | TMP-15 (window_placement_python.rs); D83 |
| `gremlin/ui/windows_scale_option.py` (55) | ui/src/option_models.rs, ui/src/backends/option.rs | ported | ui/src/backends/option/tests.rs (`windows_scale_disabled_reads_python_truthy_texts`) | none |
| `gremlin/updater.py` (225) | core/src/updater.rs, os_win/src/http.rs (+ proxy.rs, url.rs), core/src/data_folder.rs | ported | core updater tests; os_win/src/http/tests.rs; test/golden_files/update_backend.json (UI) | TMP-6 (marker); D5, D31, D60; RUST-UPDATER-NET (page 14); accepted J1-I rows (table 1) |
| `gremlin/util.py` (1162) | spread over core/src/pytext.rs, pyfloat.rs, data_folder.rs, fingerprint.rs, os_win/src/process_paths.rs and others | ported (unverified: 1162 lines with no single owner; not checked function by function) | none found as one test | none |
| `gremlin/validate.py` (562) | none found | not ported / gap (unverified: report-only rule checks that the Python tests run after every test (page 01 line 83); no Rust owner and no decision that drops it found) | none found | ask whether it is a test tool (then not needed) or a program feature |
| `gremlin/watchdog.py` (846) | none: the setting `log-when-not-responding` exists (core/src/settings_registry/table.rs) and the Options row is shown, but nothing reads it | not ported / gap (Log When Not Responding: stall detection, wait chain and stack samples; page 14 says "the watchdog is not wired"; stage-j section 2a names it as a port) | none found | page 14 s10 (window state note); stage-j group F |
| `gremlin/window_state.py` (139) | ui/src/window_plumbing/state.rs, ui/src/backends/window_trace.rs | ported | ui/src/window_plumbing/state/tests.rs | D83, D96; TMP-93 |
| `gremlin/write_failure.py` (53) | os_win/src/diagnostics.rs, core/src/library_build.rs, ui/src/device_map/hardware.rs (three copies) | ported | core/src/device_pack/export_tests.rs; app/src/pack_owners/tests.rs | page 14 s10 difference (f): three Rust copies, one shared owner recommended |
| `joystick_gremlin.py` (1574) | app/src/shell/{mod,startup,quit,instance,dialogs,program,qt_app,qt_log,ctl_calls,window_calls}.rs, app/src/main.rs, app/src/runtime/*.rs | hybrid-only (the PySide6 shell; its behaviour is app::shell) | test/golden_files/shell_expected.json, test/golden_files/settings_registry_expected.json, test/golden_files/runtime_order_expected.json; app shell tests; live smokes J3-SMOKE 1 to 3 (claude/audits/2026-12-12-j3-smoke-results.md, 2026-12-13-j3-smoke2-results.md, on branch rust-port) | TMP-7, TMP-80, TMP-81, TMP-83, TMP-37, TMP-38, TMP-52; D1, D91; delete list A |

### 02 Devices and input (44 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/device_aliases.py` (283) | core/src/device_aliases.rs, app/src/device_names.rs, app/src/alias_port.rs (facade ui/src/facade/device_aliases.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/device_aliases_expected.json | TMP-50, TMP-51, TMP-300, TMP-740 (removed); TMP-311 |
| `gremlin/device_forget.py` (87) | core/src/device_forget.rs (facade ui/src/facade/device_forget.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/device_forget_expected.json | TMP-50, TMP-51, TMP-311 (`forget` is a loud log line in the library wiring) |
| `gremlin/device_helper_protocol.py` (106) | core/src/device_helper_protocol.rs, helper/src/protocol.rs | ported | test/golden_files/helper_vectors.json; helper/tests/vectors.rs, session.rs | none |
| `gremlin/device_helpers.py` (142) | ui/src/input_listener/significance.rs (`Significance`, used by relay and window) | ported | ui/src/input_listener tests; no Python golden found (unverified) | TMP-810 removed |
| `gremlin/device_initialization.py` (657) | app/src/runtime/devices.rs, app/src/runtime/device_env.rs | ported | test/golden_files/device_init_expected.json | TMP-39 (dead_code allows on readers), RUST-DRV-NO-DLL-TEST closed |
| `gremlin/device_paths.py` (173) | none: `hid_path` is a trait (drivers/src/hidhide_watch.rs, app/src/tester_wiring.rs) and the app answers "" | not ported / gap (the HID instance path owner does not exist; TMP-318) | none found | TMP-318 (open); the hid_path trait is answered with "" in app/src/tester_wiring.rs |
| `gremlin/device_reset.py` (455) | os_win/src/device_reset.rs (+ report.rs), ui/src/reset_devices_model.rs | ported | test/golden_files/device_reset_expected.json, test/golden_files/reset_devices_backend.json; os_win/src/device_reset/tests.rs | TMP-96, TMP-94 (removed); R4 removed |
| `gremlin/device_reset_log.py` (90) | os_win/src/device_reset/report.rs | ported | os_win/src/device_reset/tests.rs; test/golden_files/device_reset_expected.json | TMP-94 (removed) |
| `gremlin/driver_jobs.py` (580) | helper/src/jobs.rs, helper/src/runner.rs, helper/src/serve.rs | ported | test/golden_files/helper_vectors.json; helper/tests/{vectors,session,log_format,real_runner_guard}.rs | none |
| `gremlin/drivers.py` (1008) | helper/src/drivers.rs, drivers/src/{dill,vjoy,vigem,hidhide}.rs, ui/src/drivers_model.rs | ported | test/golden_files/drivers_backend.json, test/golden_files/driver_abi.json; helper tests | D61, D100 (R28: frozen file names runtime 14.44, installer bundles 14.52), TMP-1-era backends |
| `gremlin/event_handler.py` (916) | core/src/wiring.rs (dispatch, hot-plug), drivers/src/events.rs, app/src/runtime/*, app/src/listener_host.rs | ported | test/golden_files/runtime_order_expected.json; wiring tests; smoke 2 (Run: output follows input) | D89 (test hot-plug, open: needs ruling) |
| `gremlin/event_helpers.py` (71) | core/src/wiring.rs (`ModeChangeActions`) | ported (unverified: matched by a comment only) | core wiring tests | none |
| `gremlin/hid_report_scan.py` (516) | os_win/src/hid_report_scan.rs | ported | ssm_scan.json (test/golden_files/ssm_scan.json); os_win/src/hid_report_scan/tests.rs | none |
| `gremlin/hidhide_driver.py` (1174) | drivers/src/hidhide.rs, ui/src/hidhide_window.rs | ported | test/golden_files/hidhide_backend.json | D63 (partial), D31 |
| `gremlin/hidhide_setup.py` (570) | drivers/src/hidhide_setup.rs | ported | test/golden_files/hidhide_setup_expected.json; drivers/src/hidhide_setup/tests.rs | TMP-95 (`NoPhotos`) |
| `gremlin/hidhide_watch.py` (485) | drivers/src/hidhide_watch.rs | ported | test/golden_files/hidhide_watch_expected.json; drivers/src/hidhide_watch/tests.rs | D102; TMP-318 (hid_path) |
| `gremlin/input_cache.py` (719) | core/src/device_database.rs | ported | test/golden_files/device_database_expected.json | D47, D48, D49; R19 (driver name) |
| `gremlin/input_fields.py` (50) | none | hybrid-only (unverified: describes the Rust `InputIdentifier` QObject fields for Python; not on the tracker) | none found | none |
| `gremlin/input_monitor.py` (163) | core/src/input_monitor.rs, ui/src/backends/live_log.rs | ported | test/golden_files/input_monitor_expected.json; core/src/input_monitor/tests.rs | D76 |
| `gremlin/input_refresh.py` (60) | app/src/axis_refresh.rs | ported | app unit tests in axis_refresh.rs; no golden found | none |
| `gremlin/input_tester/__init__.py` (11) | input_tester/src/lib.rs | not needed (docstring only, 11 lines) | n/a | none |
| `gremlin/input_tester/compare.py` (609) | input_tester/src/compare.rs | ported | input_tester/src/compare/tests.rs; test/golden_files/compare.py (golden generator) | none |
| `gremlin/input_tester/devices.py` (587) | input_tester/src/devices.rs | ported | input_tester/src/app/tests.rs | none |
| `gremlin/input_tester/log.py` (101) | input_tester/src/log.rs | ported | input_tester tests | none |
| `gremlin/input_tester/logfiles.py` (158) | input_tester/src/logfiles.rs | ported | input_tester tests | none |
| `gremlin/input_tester/model.py` (1078) | input_tester/src/state.rs, qt_model.rs, app.rs | ported | input_tester/src/state/tests.rs | none |
| `gremlin/input_tester/result.py` (62) | input_tester/src/result.rs | ported | input_tester tests | none |
| `gremlin/input_tester/steam.py` (61) | drivers/src/tester_probe.rs (process list), input_tester/src/compare.rs (`steam_running`) | ported (unverified: matched by name `steam_running`) | input_tester/src/app/tests.rs | none |
| `gremlin/input_tester_link.py` (627) | os_win/src/input_tester_link.rs (+ real.rs), app/src/input_tester_link.rs, ui/src/input_tester_link_model.rs | ported | test/golden_files/input_tester_link_expected.json; os_win/src/input_tester_link/tests.rs | D54; TMP-94 (removed), TMP-258 |
| `gremlin/input_thread.py` (235) | core/src/input_thread.rs | ported | core input_thread tests | none |
| `gremlin/key_names.py` (21) | core/src/keys.rs, app/src/editor_world.rs | ported | test/golden_files/key_tables.json; editor_worlds::macro_world::tests::keys_are_looked_up_in_the_programs_one_table | none |
| `gremlin/keyboard.py` (552) | core/src/keys.rs, os_win/src/key_layout.rs, os_win/src/sendinput.rs | ported | test/golden_files/key_tables.json | smoke 2 finding A (test mode used the null key layout though D-J3-TEST-KEY-LAYOUT says keep this PC layout; whether it is fixed was not checked here) |
| `gremlin/pairing.py` (255) | core/src/pairing.rs (facade ui/src/facade/pairing.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/pairing_expected.json, test/golden_files/device_map_pairing_expected.json; core/src/pairing/tests.rs | TMP-50, TMP-51 |
| `gremlin/process_monitor.py` (135) | app/src/options_host.rs (`ProgramProcesses`), os_win/src/process.rs | ported | app/src/options_host unit tests; no golden found | none |
| `gremlin/process_paths.py` (220) | os_win/src/process_paths.rs | ported | test/golden_files/process_paths_expected.json; os_win/src/process_paths/tests.rs | none |
| `gremlin/ui/device.py` (47) | ui/src/device_model.rs, device_list_model.rs, axis_series_model.rs, axis_calibration_model.rs | hybrid-only (`DeviceModuleMarker` only) | none | TMP-40 |
| `gremlin/ui/device_models.py` (241) | ui/src/device_models_python.rs (Python side), ui/src/device_model.rs | hybrid-only (delete list A) | ui crate tests | TMP-45 |
| `gremlin/ui/device_names.py` (48) | app/src/device_names.rs, core/src/device_aliases.rs | ported | test/golden_files/device_aliases_expected.json; app/src/device_names/tests.rs | TMP-6 (marker), TMP-300 |
| `gremlin/ui/input_identifier.py` (185) | ui/src/input_identifier_model.rs | hybrid-only (delete list A) | ui/src/**/testdata/frozen_input_identifier (test/unit/frozen_input_identifier.py) | TMP-44, TMP-31 |
| `gremlin/ui/input_tester_model.py` (57) | ui/src/input_tester_link_model.rs | ported | test/golden_files/input_tester_link_expected.json | none |
| `gremlin/ui/module_pairing.py` (242) | core/src/module_pairing.rs, ui/src/input_viewer_window.rs | ported | test/golden_files/module_pairing_expected.json; core/src/module_pairing/tests.rs | D46 |
| `gremlin/ui/viewer_devices.py` (126) | ui/src/input_viewer_model.rs, app/src/viewer_owners.rs, app/src/viewer_world.rs | ported | app/src/viewer_owners/tests.rs; core module_pairing golden test/golden_files/module_pairing_expected.json | D44 D45 D46 D74 (viewer rows) |
| `gremlin/windows_event_hook.py` (478) | os_win/src/event_hook.rs | ported | os_win/src/event_hook.rs tests; no golden found | hook feeds not all wired: TMP-662 |
| `input_tester.py` (84) | input_tester/src/main.rs, args.rs, app.rs (the `gremlin_input_tester` crate) | ported (the Rust crate replaces the entry point; the file goes with the Python sources, TMP-7 row, stage J) | input_tester/src tests (app/tests.rs, state/tests.rs, compare/tests.rs) | delete-list question 3: does it stay as a reference |

### 03 Modules (22 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/auto_mapping_tool.py` (316) | ui/src/auto_mapping_tool_window.rs, ui/src/tools_window.rs (the mapper's run: app/src/main_window.rs `run_mapper`) | ported (the window); the mapper run is open | ui tools tests | TMP-14, TMP-83 (`AppTools::run_mapper` still answers loudly); D66 |
| `gremlin/modules/__init__.py` (6) | core/src/modules.rs | not needed (package docstring, 6 lines) | n/a | none |
| `gremlin/modules/auto_mapping_tool.py` (147) | ui/src/auto_mapping_tool_modules.rs, ui/src/backends/auto_mapping.rs | ported | ui/src/backends/auto_mapping tests; golden unverified | D66 |
| `gremlin/modules/calibration.py` (207) | core/src/modules.rs, ui/src/calibration.rs, ui/src/module_calibration_model.rs | ported | test/golden_files/calibration_expected.json | R13 (calibration fallback and OSC friendly names not wired) |
| `gremlin/modules/claim.py` (181) | core/src/modules.rs, core/src/dest_text.rs | ported | test/golden_files/modules_backend_expected.json; core modules tests | D62, R13 |
| `gremlin/modules/device_class.py` (246) | app/src/library_store.rs (`device_kind`, `can`), core/src/fingerprint.rs | ported (unverified: matched by doc comments only; page 14 notes the ModulePairingPort has no Rust owner for `device_class`) | none found | page 14 (viewer, `devices` call): `device_class.can` for the control API `devices` is not ported (D95) |
| `gremlin/modules/device_zip.py` (785) | core/src/device_zip.rs (+ template.rs), core/src/device_pack/new_device.rs | ported | core/src/device_zip testdata (71 files) and template_tests.rs | D7 (picture order), R2/R3 removed |
| `gremlin/modules/gate.py` (74) | app/src/module_sources.rs (`gate_sources`), core/src/modules.rs | ported (unverified: matched by `gate_sources`) | app/src/module_sources tests | none |
| `gremlin/modules/hardware.py` (65) | app/src/main_facts.rs (`device_info`), app/src/runtime/devices.rs | ported (unverified) | none found | TMP-83 (`hardware.device_info` was loud in the first smoke; wired since J3-OWN3: unverified) |
| `gremlin/modules/ids.py` (36) | core/src/modules.rs, core/src/fingerprint.rs | ported | core fingerprint/modules tests | none |
| `gremlin/modules/inputs.py` (156) | core/src/wiring.rs (input state), app/src/outputs.rs | ported | core wiring tests | none |
| `gremlin/modules/module_file.py` (180) | core/src/module_file_io.rs | ported | core/src/module_file_io testdata (2 files) and tests | D14 |
| `gremlin/modules/output.py` (1465) | core/src/modules.rs (`OutputModule`), core/src/output.rs, app/src/outputs.rs, app/src/xbox_wiring.rs, drivers/src/vjoy_output.rs, xbox_output.rs | ported | test/golden_files/output_module_devices_expected.json, test/golden_files/driver_abi.json; core modules tests | D62, D65, RUST-VJOY-READBACK closed |
| `gremlin/modules/pack_checks.py` (79) | core/src/device_zip.rs (`PackMembers`, 64 MB refusal) | ported | core/src/device_zip/tests.rs | none |
| `gremlin/modules/registry.py` (334) | core/src/modules.rs, core/src/module_store.rs | ported | test/golden_files/modules_backend_expected.json | D62 |
| `gremlin/modules/runtime.py` (270) | core/src/modules.rs, app/src/runtime/mod.rs | ported | test/golden_files/runtime_order_expected.json | none |
| `gremlin/modules/store.py` (3156) | core/src/module_store.rs, core/src/store_host.rs, core/src/stores.rs, app/src/library_store.rs (facade ui/src/hardware_store.rs) | hybrid-only (module store facade, TMP-36 / TMP-21); behaviour ported | test/golden_files/map_store_expected.json, test/golden_files/module_folders_expected.json, test/golden_files/module_pictures_expected.json; core module_store/testdata | TMP-21, TMP-35, TMP-36, TMP-59, TMP-319, D14, D15, D80 |
| `gremlin/modules/store_bridge.py` (46) | ui/src/facade/py_bridge.rs | hybrid-only (delete list A, TMP-36) | n/a | TMP-35, TMP-36 |
| `gremlin/modules/wiring.py` (136) | core/src/dest_text.rs, ui/src/device_map/chips.rs | ported | core/src/dest_text testdata (2 files) | none |
| `gremlin/ui/module_model.py` (861) | ui/src/module_model.rs, module_window.rs, backends/modules.rs | ported | test/golden_files/modules_backend_expected.json; smoke 1 and 2 (Home cards, photo) | TMP-11 (module_python.rs); TMP-319 |
| `gremlin/ui/output_modules.py` (374) | ui/src/output_devices_model.rs, core/src/output_devices.rs | ported | test/golden_files/output_module_devices_expected.json | D85 |
| `gremlin/ui/xbox_maps.py` (19) | ui/src/xbox_device_window.rs (`xbox_maps_for_item` port, line 283), ui/src/backends/xbox_page.rs | ported | test/golden_files/xbox_page_backend_expected.json | D103 |

### 04 Profile and modes (26 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/action_analysis.py` (184) | core/src/action_analysis.rs | ported | core/src/action_analysis testdata (1) | D42 |
| `gremlin/axis_names.py` (45) | core/src/dest_text.rs | ported | core/src/dest_text testdata (2 files) | none |
| `gremlin/base_classes.py` (864) | core/src/wiring.rs, core/src/action_write.rs, actions/src/lib.rs (Action trait), actions/src/action_feedback.rs | ported (unverified: 864 lines of base types matched through several Rust files) | actions/tests/registry.rs; core wiring tests | none |
| `gremlin/binding_summary.py` (247) | core/src/binding_summary.rs, ui/src/binding_catalog.rs | ported | core/src/binding_summary testdata (3 files) | none |
| `gremlin/common.py` (100) | core/src/pytext.rs (`input_to_ui_string`) | ported (unverified: matched by one comment) | none found | none |
| `gremlin/edits.py` (52) | core/src/profile_model (`note_edit`, `edit_action_unnoted`), app/src/profile_host.rs | ported | core profile_model/tests_ops.rs | R20 / D72 (callers outside profile.py: logical_device, osc_device_model, user_script, action editors; open) |
| `gremlin/logical_device.py` (959) | core/src/logical_device.rs, logical_rows.rs, logical_store.rs, core/src/wiring.rs (`LogicalDevice::from_rows`) | ported | test/golden_files/logical_rows_expected.json, test/golden_files/logical_file_facade_expected.json, test/golden_files/logical_page_backend_expected.json, test/golden_files/logical_page_links_expected.json | RUST-LD-HUGE-NUMBERS (accepted), D30, D72/R20 |
| `gremlin/logical_device_file.py` (197) | core/src/logical_store.rs (facade ui/src/facade/logical_store.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/logical_file_facade_expected.json | TMP-35, TMP-36 |
| `gremlin/logical_loop.py` (146) | core/src/wiring.rs (loop guard, `chain_of`) | ported | core wiring tests | page 14 s10 note: Rust guard differs for events sent through macros (chain of every Logical Device send; read from page 14; unverified whether still open) |
| `gremlin/mode_delete.py` (45) | ui/src/profile_qml/modes.rs, core/src/profile_model/modes.rs | ported | ui profile_qml tests; test/golden_files/profile_qml_expected.json | TMP-661 |
| `gremlin/mode_manager.py` (527) | core/src/wiring.rs (`ModeManager`, mode stack, cycle), ui/src/profile_qml/modes.rs | ported (running-stack rename and stored last mode open) | core wiring tests; actions change_mode tests | TMP-661 (open: no mode manager for rename/drop/follow in the Rust program); RUST-CYCLE-PER-ACTION closed |
| `gremlin/profile.py` (2879) | core/src/profile_model/{mod,actions,library_ops,modes,scripts,settings,validity}.rs, core/src/profile_xml.rs, app/src/profile_host.rs | ported | test/golden_files/profile/{actions_all,devices_mixed,empty,raw_xml}.xml, test/golden_files/profile_sections/*, core/src/profile_model/testdata (35 files; make_profile_model_edits.py), actions/tests/save_drafts.rs; smoke 2 (Save, reopen) | D56, D57, D72/R20 (edit counting outside profile.py), TMP-90, TMP-97 (stand-in open profiles) |
| `gremlin/profile_recovery.py` (203) | core/src/recovery.rs, app/src/profile_host.rs | ported | test/golden_files/stores/samples/recovery/*; core recovery tests | D57; page 14 RUST-RECOVERY-WIRING |
| `gremlin/profile_switch.py` (38) | app/src/main_run.rs (`run_profile`), actions/src/load_profile.rs, app/src/test_mode.rs (`load_requested`) | ported (engine-only; the window hand-off is open) | app test_mode tests | TMP-760 (open: user question 10, Load Profile through the window, spec 04 row 104) |
| `gremlin/references.py` (234) | core/src/references.rs | ported | core/tests/device_references_golden.rs; core references tests | none |
| `gremlin/sensitivity_shape.py` (166) | core/src/binding_summary.rs (Sensitivity window's pieces, lines 254 on), ui/src/sensitivity_window.rs | ported | core binding_summary tests; smoke 2 section 3 (Sensitivity window) | D105 |
| `gremlin/shared_state.py` (114) | app/src/profile_host.rs (`ProfileHost`), app/src/profile_port.rs, ui/src/binding_pages/live_follow.rs, app/src/main_run.rs (highlight hold) | ported | app profile_host tests; test/golden_files/main_backend_expected.json; smoke 2 finding D (lead note: matches Python) | TMP-90, TMP-97 |
| `gremlin/swap_devices.py` (241) | core/src/profile_model/mod.rs (`SwapDevicesResult`), core/src/library_swap.rs | ported | core/tests/device_references_golden.rs; core profile_model tests | none |
| `gremlin/tree.py` (218) | core/src/action_tree.rs | ported | core/src/action_tree testdata (1) and tests | D33, D82 |
| `gremlin/types.py` (867) | core/src/event.rs, actions/src/props.rs, core/src/pytext.rs (enums spread across crates) | ported (unverified: 867 lines of enums and data types; not checked one by one) | golden profile files cover the enum names | none |
| `gremlin/ui/action_model.py` (472) | ui/src/action_editors/base.rs, ui/src/action_editors.rs | ported | ui/src/action_editors/testdata/base_golden.json (gen_base.py) | none |
| `gremlin/ui/profile.py` (1545) | ui/src/profile_qml.rs (+ action_tree, bindings, buttons, modes, selection, settings), ui/src/profile_qml_model.rs | ported | test/golden_files/profile_qml_expected.json; smoke 2 (Device Bindings) | D32, D33, D82; TMP-83 (Gremlin.Profile port installed by J3-OWN3; smoke 2 still logs the TODO line at start) |
| `gremlin/ui/unknown_action_model.py` (31) | ui/src/action_editor_backend.rs (title "Unknown Action") | ported (unverified: matched by one string) | none found | none |
| `gremlin/unknown_action.py` (132) | core/src/profile_model/validity.rs, core/src/action_tree.rs, actions/src/action_feedback.rs | ported | core profile_model tests; golden profile `actions_all.xml` | none |
| `gremlin/usages.py` (398) | core/src/usages.rs (+ usages/actions.rs) | ported | core/src/usages testdata (4 files) and tests | none |
| `gremlin/user_script.py` (2021) | scripting/src/{variables,decorators,services,plugins,macros,key,io,proxies}.rs, app/src/scripts.rs, core/src/profile_model/scripts.rs | ported | test/golden_files/script_api.json, test/golden_files/script_host_parts.json, test/golden_files/scripts_owner_expected.json; scripting/tests/services.rs; smoke 2 section 4 (Scripts page) | D87, D88, D106, R12 (script host partial parts), RUST-SCRIPT-HOST-PARTIAL; TMP-35 (osc files in `scripts`) |

### 05 Actions and editors (71 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `action_plugins/__init__.py` (3) | none (package marker, 3 lines) | not needed (empty package marker) | n/a | none |
| `action_plugins/axis_delta/__init__.py` (183) | actions/src/axis_delta.rs, actions/src/gmap_write/axis_delta.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/axis-delta.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-AXIS-DELTA-BUTTON-VALUE closed |
| `action_plugins/axis_delta/model.py` (32) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/axis_delta.py | TMP-4 |
| `action_plugins/axis_pair.py` (96) | ui/src/action_editors/axis_pair.rs, app/src/editor_world.rs | ported | axis_pair_golden.json | none |
| `action_plugins/axis_sensitivity/__init__.py` (163) | actions/src/axis_sensitivity.rs, actions/src/gmap_write/axis_sensitivity.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/axis-sensitivity.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | D105 (Sensitivity window reading back) |
| `action_plugins/axis_sensitivity/model.py` (36) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/axis_sensitivity.py ; smoke 2 section 2/5 opened this editor | TMP-4 |
| `action_plugins/chain/__init__.py` (174) | actions/src/chain.rs, actions/src/gmap_write/chain.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/chain.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-CHAIN-CLOCK closed |
| `action_plugins/chain/model.py` (26) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/chain.py | TMP-4 |
| `action_plugins/change_mode/__init__.py` (286) | actions/src/change_mode.rs, actions/src/gmap_write/change_mode.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/change-mode.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | TMP-661 (mode manager); RUST-CYCLE-PER-ACTION closed |
| `action_plugins/change_mode/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/change_mode.py | TMP-4 |
| `action_plugins/common.py` (162) | actions/src/axis_common.rs, actions/src/props.rs, actions/src/map_to_vjoy.rs | ported (unverified: shared helpers matched in several action files) | actions gmap goldens and action unit tests | none |
| `action_plugins/condition/__init__.py` (335) | actions/src/condition.rs, actions/src/gmap_write/condition.rs, actions/src/condition.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/condition.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | R5 removed (draft conditions); D41, D92; TMP-481 |
| `action_plugins/condition/comparator.py` (167) | actions/src/condition.rs | ported | actions/src/condition/tests.rs; condition goldens | D41 (condition editor differences) |
| `action_plugins/condition/condition.py` (992) | actions/src/condition.rs | ported | actions/src/condition/tests.rs; actions/tests/save_drafts.rs; smoke 2 (keyboard condition failed in test mode: finding A) | D41, D92; R5 removed |
| `action_plugins/condition/model.py` (537) | ui/src/action_editors/condition.rs, action_editor_backend/condition.rs, app/src/editor_worlds/condition_world.rs; ui/src/action_editors/testdata/condition_golden.json | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/condition_golden.json, testdata/condition.json (frozen copy testdata/frozen_models/condition.py); smoke 2 section 2 for the editors it opened | TMP-4 |
| `action_plugins/description/__init__.py` (118) | actions/src/description.rs, actions/src/gmap_write/description.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/description.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/description/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/description.py | TMP-4 |
| `action_plugins/double_tap/__init__.py` (294) | actions/src/double_tap.rs, actions/src/gmap_write/double_tap.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/double-tap.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-PROPS-ONLY-DAR closed |
| `action_plugins/double_tap/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/double_tap.py | TMP-4 |
| `action_plugins/dual_axis_deadzone/__init__.py` (259) | actions/src/dual_axis_deadzone.rs, actions/src/gmap_write/dual_axis_deadzone.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/dual-axis-deadzone.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/dual_axis_deadzone/model.py` (39) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/dual_axis_deadzone.py | TMP-4 |
| `action_plugins/hat_buttons/__init__.py` (280) | actions/src/hat_buttons.rs, actions/src/gmap_write/hat_buttons.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/hat-buttons.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/hat_buttons/model.py` (47) | ui/src/action_editors/simple.rs (table-driven editor), action_editor_backend/hat_buttons.rs | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/hat_buttons.py | TMP-4 |
| `action_plugins/load_profile/__init__.py` (172) | actions/src/load_profile.rs, actions/src/gmap_write/load_profile.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/load-profile.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | TMP-760 (open; user question 10) |
| `action_plugins/load_profile/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/load_profile.py | TMP-4 |
| `action_plugins/macro/__init__.py` (317) | actions/src/macro_action.rs, actions/src/gmap_write/macro_action.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/macro.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | D40 (edit counting part removed), D104; RUST-MACRO-* closed; TMP-662 (recorder hooks) |
| `action_plugins/macro/model.py` (597) | ui/src/action_editors/macro.rs, action_editor_models/macro_editor.rs, action_editor_backend/macro_tag.rs, app/src/editor_worlds/macro_world.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/macro_golden.json, testdata/macro.json (frozen copy testdata/frozen_models/macro.py); smoke 2 section 2 for the editors it opened | TMP-4, TMP-6 |
| `action_plugins/map_to_keyboard/__init__.py` (141) | actions/src/map_to_keyboard.rs, actions/src/gmap_write/map_to_keyboard.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/map-to-keyboard.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-KEY-VK closed; smoke 2 finding A (key layout in test mode) |
| `action_plugins/map_to_keyboard/model.py` (73) | ui/src/action_editors/map_to_keyboard.rs, action_editor_backend/map_to_keyboard.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/map_to_keyboard_golden.json (frozen copy testdata/frozen_models/map_to_keyboard.py) | TMP-4 |
| `action_plugins/map_to_logical_device/__init__.py` (409) | actions/src/map_to_logical_device.rs, actions/src/gmap_write/map_to_logical_device.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/map-to-logical-device.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | TMP-480 (control picker Qt class, open); RUST-LD-REENTRY accepted |
| `action_plugins/map_to_logical_device/model.py` (227) | ui/src/action_editor_backend/map_to_logical_device.rs, ui/src/control_picker_model.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/control_picker_golden.json, map_to_logical_device/tests.rs (frozen copy testdata/frozen_models/map_to_logical_device.py); smoke 2 section 2 for the editors it opened | TMP-4 |
| `action_plugins/map_to_mouse/__init__.py` (315) | actions/src/map_to_mouse.rs, actions/src/gmap_write/map_to_mouse.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/map-to-mouse.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-MOUSE-MANAGER, RUST-MOUSE-MODE-STOP closed |
| `action_plugins/map_to_mouse/model.py` (40) | ui/src/action_editors/simple.rs (table-driven editor), action_editor_backend/map_to_mouse.rs | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/map_to_mouse.py | TMP-4 |
| `action_plugins/map_to_vjoy/__init__.py` (323) | actions/src/map_to_vjoy.rs, actions/src/gmap_write/map_to_vjoy.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/map-to-vjoy.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | RUST-VJOY-READBACK closed; Python bug PY-SHARED-VJOY-TYPE (claude/audits/python-bug-log.md; Rust matches Python) |
| `action_plugins/map_to_vjoy/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/map_to_vjoy.py ; smoke 2 section 2/5 opened this editor | TMP-4 |
| `action_plugins/map_to_xbox/__init__.py` (265) | actions/src/map_to_xbox.rs, actions/src/gmap_write/map_to_xbox.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/map-to-xbox.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-XBOX-TARGET-DEFAULT closed; D43, D103 removed |
| `action_plugins/map_to_xbox/model.py` (121) | ui/src/action_editors/simple.rs, action_editor_backend/map_to_xbox.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/simple_golden.json (frozen copy testdata/frozen_models/map_to_xbox.py) | TMP-4 |
| `action_plugins/merge_axis/__init__.py` (303) | actions/src/merge_axis.rs, actions/src/gmap_write/merge_axis.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/merge-axis.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-AXIS-VALUE-U32 closed |
| `action_plugins/merge_axis/model.py` (83) | ui/src/action_editors/axis_pair.rs, simple.rs, action_editor_backend/merge_axis.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/axis_pair_golden.json (frozen copy testdata/frozen_models/merge_axis.py) | TMP-4 |
| `action_plugins/pause_resume/__init__.py` (146) | actions/src/pause_resume.rs, actions/src/gmap_write/pause_resume.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/pause-resume.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/pause_resume/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/pause_resume.py | TMP-4 |
| `action_plugins/play_sound/__init__.py` (161) | actions/src/play_sound.rs, actions/src/gmap_write/play_sound.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/play-sound.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-SOUND-DIFFS (accepted) |
| `action_plugins/play_sound/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/play_sound.py | TMP-4 |
| `action_plugins/reference/__init__.py` (109) | actions/src/reference.rs, actions/src/gmap_write/reference.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/reference.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/reference/model.py` (177) | ui/src/action_editors/reference.rs, action_editor_backend/reference.rs, action_editor_models/reference_model.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/reference_golden.json, rest_reference.json (frozen copy testdata/frozen_models/reference.py) | TMP-4 |
| `action_plugins/response_curve/__init__.py` (289) | actions/src/response_curve.rs, actions/src/gmap_write/response_curve.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/response-curve.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | RUST-BEZIER, RUST-CURVE-BUILD-EARLY closed; D35, D36, D37 (removed), D105 |
| `action_plugins/response_curve/model.py` (306) | ui/src/action_editors/response_curve.rs, curve.rs, curve_json.rs, action_editor_backend/response_curve.rs, app/src/editor_worlds/curve_world.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/response_curve_golden.json, rest_curve.json (frozen copy testdata/frozen_models/response_curve.py); smoke 2 section 2 for the editors it opened | TMP-4, TMP-6 |
| `action_plugins/root/__init__.py` (117) | actions/src/gmap_write/root.rs, core/src/action_tree.rs (root is a container) | ported | actions/tests/gmap_write.rs, registry.rs | none |
| `action_plugins/root/model.py` (28) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/root.py | TMP-4 |
| `action_plugins/run_command/__init__.py` (179) | actions/src/run_command.rs, actions/src/gmap_write/run_command.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/run-command.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-SPLIT-COMMAND closed |
| `action_plugins/run_command/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/run_command.py | TMP-4 |
| `action_plugins/send_osc/__init__.py` (288) | actions/src/send_osc.rs, actions/src/gmap_write/send_osc.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/send-osc.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-MACRO-OSC closed |
| `action_plugins/send_osc/model.py` (129) | ui/src/action_editors/send_osc.rs, action_editor_backend/send_osc.rs | data side (Python data functions the Rust editor reads and writes through; Python editor shell is hybrid-only) | ui/src/action_editors/testdata/send_osc_golden.json (frozen copy testdata/frozen_models/send_osc.py) | TMP-4 |
| `action_plugins/smart_toggle/__init__.py` (198) | actions/src/smart_toggle.rs, actions/src/gmap_write/smart_toggle.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/smart-toggle.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-FEEDBACK-STATE closed |
| `action_plugins/smart_toggle/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/smart_toggle.py | TMP-4 |
| `action_plugins/split_axis/__init__.py` (161) | actions/src/split_axis.rs, actions/src/gmap_write/split_axis.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/split-axis.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | none |
| `action_plugins/split_axis/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/split_axis.py | TMP-4 |
| `action_plugins/tempo/__init__.py` (292) | actions/src/tempo.rs, actions/src/gmap_write/tempo.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/tempo.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. | RUST-FEEDBACK-STATE closed |
| `action_plugins/tempo/model.py` (26) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/tempo.py | TMP-4 |
| `action_plugins/text_to_speech/__init__.py` (163) | actions/src/text_to_speech.rs, actions/src/gmap_write/text_to_speech.rs | ported | actions/tests/gmap_write.rs (actions/testdata/gmap_in/text-to-speech.xml and gmap_out hold its Python-made case), actions/tests/registry.rs (27 Python tags), unit tests in the action's .rs file. Golden profile actions_all.xml. Off-screen smoke 2 section 2/3/5 opened this editor. | TMP-663 (speech availability answers true) |
| `action_plugins/text_to_speech/model.py` (29) | ui/src/action_editors/simple.rs (table-driven editor) | hybrid-only (stub of 26 to 47 lines that registers the Rust editor; delete list A, TMP-4) | ui/src/action_editors/testdata/simple_golden.json (gen_simple.py) and frozen_models/text_to_speech.py ; smoke 2 section 2/5 opened this editor | TMP-4 |
| `gremlin/axis_shaping.py` (177) | actions/src/math.rs, ui/src/sensitivity_window.rs | ported | test/golden_files/axis_math.json | D105 |
| `gremlin/plugin_manager.py` (212) | actions/src/plugin_table.rs, actions/src/lib.rs (`register_all`) | ported | test/golden_files/plugin_table_expected.json; actions/tests/registry.rs (checks the 27 Python tags) | none |
| `gremlin/spline.py` (645) | actions/src/math.rs, ui/src/action_editors/curve.rs | ported | test/golden_files/axis_math.json; response_curve tests | RUST-BEZIER closed |
| `gremlin/ui/action_models.py` (121) | ui/src/action_editor_backend/registry.rs | hybrid-only (unverified: Python registry tag to model; not named on the tracker, TMP-4 is the nearest row) | ui/src/action_editor_backend/tests.rs | TMP-4 |
| `gremlin/ui/axis_pair_view.py` (201) | ui/src/action_editors/axis_pair.rs, action_editor_backend/axis_pair.rs | ported | ui/src/action_editors/testdata/axis_pair_golden.json (gen_axis_pair.py, frozen_axis_pair_view.py) | none |
| `gremlin/ui/control_layout.py` (1651) | ui/src/binding_pages/control_layout.rs, control_layout_model.rs, backends/layout_profile.rs | ported | test/golden_files/logical_page_backend_expected.json, test/golden_files/keyboard_page_backend_expected.json, test/golden_files/hardware_page_backend_expected.json | D22-D30, D97; TMP-26 |
| `gremlin/ui/keyboard_layout.py` (30) | ui/src/binding_pages/keyboard_layout.rs, keyboard_qt.rs, keyboard_layout_model.rs | ported | test/golden_files/keyboard_page_backend_expected.json | D23, D26, D27 |
| `gremlin/ui/live_follow.py` (71) | ui/src/binding_pages/live_follow.rs | ported | ui binding_pages tests | none |
| `gremlin/ui/rust_action_editors.py` (780) | ui/src/action_editor_host.rs, action_editor_backend.rs (Rust side) | hybrid-only (delete list A) | n/a | TMP-4, TMP-9 |
| `gremlin/ui/util.py` (428) | mixed: file URL to path in ui (Qt `toLocalFile`), printing in ui_shim, recent profiles in app/src/shell | ported (unverified: 428 lines of mixed helpers, matched in several files) | none found | none |

### 06 Runtime and outputs (10 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/action_state.py` (132) | actions/src/action_state.rs | ported | app::test_mode::tests::the_action_states_are_cleared_at_run_start_and_stop | none |
| `gremlin/audio_player.py` (283) | os_win/src/sound.rs, actions/src/play_sound.rs, app/src/runtime/hosts.rs | ported | test/golden_files/sound_expected.json; os_win/src/sound/tests.rs | RUST-SOUND-DIFFS and D-RUST-J-CRATES (accepted); TMP-83 (AUDIO-REFRESH wired 2026-12-13) |
| `gremlin/clock.py` (39) | core/src/clock.rs | ported | core clock tests | none |
| `gremlin/code_runner.py` (1022) | app/src/main_run.rs, app/src/test_mode.rs, core/src/wiring.rs, app/src/runtime/mod.rs | ported | test/golden_files/runtime_order_expected.json; smoke 2 section 6 (Run start/stop, output follows input, failed start) | TMP-83 (partly closed by MAIN-RUN), TMP-37, TMP-38 |
| `gremlin/fsm.py` (111) | actions/src/{double_tap,tempo,smart_toggle}.rs hold their own state machines (`Transition` in double_tap.rs) | ported (unverified: the Python helper class `FiniteStateMachine` has no Rust twin; the actions that used it are ported) | actions unit tests | none |
| `gremlin/macro.py` (1496) | actions/src/macro_action.rs, core/src/output.rs, app/src/osc_host.rs, scripting/src/macros.rs | ported | test/golden_files/script_api.json (script macros); actions macro tests; actions/testdata/gmap_in/macro*; smoke 2 (Macro editor) | D104, RUST-MACRO-KEY-VK closed, TMP-662 (recorder hooks) |
| `gremlin/macro_raw.py` (73) | actions/src/macro_action.rs, actions/src/gmap_write/macro_action.rs | ported | actions/tests/gmap_write.rs | none |
| `gremlin/run_scope.py` (442) | core/src/run_scope.rs | ported | core run_scope tests | none |
| `gremlin/sendinput.py` (497) | os_win/src/sendinput.rs, core/src/output.rs, actions/src/map_to_mouse.rs | ported | os_win sendinput tests; RUST-MOUSE-MODE-STOP closed | RUST-SENDINPUT-WAIT (stage-j shutdown) |
| `gremlin/tts.py` (230) | os_win/src/speech.rs (+ winrt.rs), actions/src/text_to_speech.rs | ported | test/golden_files/speech_expected.json; os_win/src/speech/tests.rs; smoke 2 section 5 | TMP-663 (`EditorSources::speech` answers true), D-RUST-J-CRATES |

### 07 Device Mapping Editor (4 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/ui/device_map_labels.py` (179) | ui/src/device_map/labels.rs | ported | ui/src/device_map/labels/tests.rs | none |
| `gremlin/ui/device_map_options.py` (598) | ui/src/device_map/options.rs, ui/src/device_map_options_model.rs | ported | ui/src/device_map/options/tests.rs | TMP-6 (marker) |
| `gremlin/ui/device_photo.py` (121) | ui/src/device_map/photo.rs, ui/src/device_photo_model.rs, ui/src/qt_picture_probe.rs | ported | ui/src/device_map/photo/tests.rs; core/src/module_pictures testdata and test/golden_files/module_pictures_expected.json; smoke 2 section 1 (Home photo) | TMP-6 (marker); D67, D68, D80; R26 (MOD-PICS probe, open until J3) |
| `gremlin/ui/hardware_profile.py` (948) | ui/src/device_map/{mod,hardware,edit,delete,chips,pictures,photo_url,space_key}.rs, ui/src/backends/hardware_host.rs, map_store.rs, ui/src/hardware_profile_model.rs | ported | test/golden_files/hardware_host_expected.json, test/golden_files/hardware_page_backend_expected.json, test/golden_files/map_store_expected.json, test/golden_files/device_map_pairing_expected.json | TMP-6, TMP-21, TMP-26; D15, D67, D80/R26, D86 |

### 08 History, Device Pack, Auto Mapping (5 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/device_pack.py` (3198) | core/src/device_pack.rs (+ describe, export, new_device, undo, xml_error), ui/src/device_pack_window.rs, app/src/pack_owners.rs | ported | test/golden_files/pack_backend_expected.json; core/src/device_pack testdata (34 files); app/src/pack_owners/tests.rs | TMP-58, TMP-62, TMP-312 (autosave); D7, D9, D98 |
| `gremlin/history.py` (663) | core/src/history.rs (+ history/files.rs), app/src/history_host.rs (facade ui/src/facade/history.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/history_facade_expected.json, test/golden_files/stores/samples/history/*; core/tests/history_golden.rs | TMP-48, TMP-49; D16, D17; accepted History queue-time stamp |
| `gremlin/history_modules.py` (186) | core/src/history_modules.rs | hybrid-only (Python facade over the Rust owner) | core/src/history_modules testdata (2 files) | TMP-49 |
| `gremlin/history_profile.py` (44) | core/src/history_profile.rs | hybrid-only (Python facade over the Rust owner) | core/src/history_profile testdata (1 file) | TMP-49 |
| `gremlin/history_restore.py` (862) | core/src/history.rs (`describe`, `restore`), app/src/history_host.rs, ui/src/backends/history.rs | ported | test/golden_files/history_describe.json, test/golden_files/history_window_backend_expected.json | not on the tracker (delete list says "check"); D16 |

### 09 OSC, sound, misc (15 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/osc.py` (2028) | core/src/osc.rs, core/src/osc_device.rs, os_win/src/osc_manager.rs, os_win/src/osc_net.rs, app/src/osc_host.rs | ported | test/golden_files/osc_vectors.json; os_win osc_manager tests; app/src/osc_host/tests.rs | D59, RUST-OSC-SOCKETS closed |
| `gremlin/osc_companion_check.py` (145) | core/src/osc_companion_check.rs, ui/src/osc_companion_window.rs | ported | core/src/osc_companion_check testdata (1); test/golden_files/osc_companion_backend_expected.json | none |
| `gremlin/osc_device_file.py` (359) | core/src/osc_files.rs, app/src/osc_files_env.rs (facade ui/src/facade/osc_files.rs) | hybrid-only (Python facade over the Rust owner) | test/golden_files/osc_files_facade_expected.json; core/src/osc_files testdata (1) | TMP-35, TMP-36; D71; RUST-OSC-FILE-WRITERS closed |
| `gremlin/osc_discovery.py` (363) | os_win/src/osc_discovery.rs (+ mdns.rs) | ported | os_win/src/osc_discovery/tests.rs (checked against python-zeroconf 0.147.0) | accepted J1-I-MDNS-UNMEASURED rows; D6 removed |
| `gremlin/osc_feedback.py` (766) | app/src/osc_feedback.rs | ported | test/golden_files/osc_feedback_python_steps.json, test/golden_files/osc_feedback_backend_expected.json; app/src/osc_feedback/tests.rs | RUST-OSC-FEEDBACK-PORT closed |
| `gremlin/osc_output.py` (405) | os_win/src/osc_net.rs, app/src/runtime/hosts.rs, actions/src/send_osc.rs | ported | osc_vectors.json (test/golden_files/osc_vectors.json) | TMP-82 (LiveOsc real hosts) |
| `gremlin/osc_pattern.py` (151) | core/src/osc.rs (pattern compile), app/src/osc_host.rs | ported | test/golden_files/osc_vectors.json | none |
| `gremlin/osc_persist.py` (74) | app/src/modules_world.rs, app/src/device_map_world.rs, app/src/viewer_world.rs, actions/src/condition.rs (`resolve_osc_reference`) | ported (unverified: functions spread over several Rust files) | none found | TMP-315, TMP-317 (removed) |
| `gremlin/osc_rows.py` (551) | core/src/osc_rows.rs | ported | test/golden_files/osc_rows_expected.json; core/src/osc_rows/tests.rs | D10, D11, D12, D13 |
| `gremlin/osc_tosc.py` (274) | none: core/src/osc_device_model.rs says the TouchOSC reader is not there | not ported / gap (TouchOSC `.tosc` import: `touchosc_rows`, `touchosc_preview`, `import_touchosc`; page 14 OSC-ROWS-NOT-MOVED, open) | none found | OSC-ROWS-NOT-MOVED (page 14 s10) |
| `gremlin/osc_traffic.py` (163) | os_win/src/osc_traffic.rs, ui/src/osc_monitor_window.rs | ported | os_win osc_traffic tests | none |
| `gremlin/ui/osc_bulk.py` (115) | os_win/src/osc_manager.rs has `listen_bulk`; the Add dialog's skip and debounce logic (`start_bulk`, `on_bulk_learned`) has no named owner | not ported / gap (unverified: capture exists, the bulk skip logic found nowhere; page 14 OSC-ROWS-NOT-MOVED lists the Listen and Bulk capture slots as the runtime's) | none found | OSC-ROWS-NOT-MOVED |
| `gremlin/ui/osc_device_model.py` (928) | core/src/osc_device_model.rs, ui/src/backends/{osc_layout,osc_card,osc_py,osc_support}.rs, ui/src/osc_card_model.rs | ported | test/golden_files/osc_page_backend_expected.json; core/src/osc_device_model/tests.rs | D10, D11, D12, D29, D72/R20 |
| `gremlin/ui/osc_feedback_model.py` (281) | ui/src/osc_feedback_model.rs, osc_feedback_window.rs, backends/osc_feedback.rs | ported | test/golden_files/osc_feedback_backend_expected.json; ui/testdata frozen_osc_feedback_model.py (test/golden_files/frozen_osc_feedback_model.py) | TMP-140 |
| `gremlin/ui/osc_option.py` (87) | ui/src/osc_server_model.rs, osc_server_window.rs, osc_setup_link_model.rs, backends/osc_server.rs | ported | test/golden_files/osc_server_backend_expected.json | none |

### 10 Device Library (5 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/device_library.py` (2647) | core/src/library.rs (+ record, library_build, library_json), app/src/library_host.rs, library_store.rs, library_owners.rs, ui/src/device_library_window.rs | ported | test/golden_files/library_backend_expected.json, test/golden_files/library_history_expected.json, test/golden_files/library_import_text_expected.json; core/src/library/record/tests.rs; app/src/library_host/tests.rs | TMP-56, TMP-59, TMP-64, TMP-310, TMP-311, TMP-312, TMP-314 (removed); D19, D20, D21 |
| `gremlin/library_copy.py` (1430) | core/src/library_copy.rs | ported | core/src/library_copy testdata (13 files) | D20 |
| `gremlin/library_profiles.py` (512) | core/src/library_profiles.rs | ported | core/src/library_profiles testdata (3 files) | none |
| `gremlin/library_swap.py` (553) | core/src/library_swap.rs | ported | core library_swap tests | none |
| `gremlin/library_undo.py` (197) | core/src/library.rs, ui/src/device_library_ops.rs | ported | ui/src/device_library_ops/tests.rs | none |

### 12 Screen Saver Mode (8 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/controller_activity.py` (201) | core/src/screen_saver/controller_activity.rs | ported | core screen_saver tests | D90 |
| `gremlin/device_disable.py` (1188) | core/src/screen_saver/device_disable.rs, disabler.rs, os_win/src/screen_saver_win.rs | ported | core/src/screen_saver/disabler/tests.rs | none |
| `gremlin/device_key.py` (57) | core/src/fingerprint.rs (`DeviceKey`), ui/src/screen_saver_window.rs | ported (unverified: matched by name) | core screen_saver tests | none |
| `gremlin/device_watch.py` (262) | os_win/src/device_watch_win.rs | ported | os_win/src/device_watch_win/tests.rs | none |
| `gremlin/power_requests.py` (509) | os_win/src/power_requests.rs | ported | os_win/src/power_requests/tests.rs | none |
| `gremlin/screen_saver_mode.py` (3160) | core/src/screen_saver.rs, os_win/src/screen_saver_win.rs, app/src/ssm.rs (+ window.rs), ui/src/screen_saver_window.rs | ported | test/golden_files/ssm_backend_expected.json, test/golden_files/ssm_start_expected.json, test/golden_files/ssm_scan.json; core/src/screen_saver/tests.rs | D50, D51, D52, D64, D90, D99; R24, R25, R30; RUST-SSM-REST (app wiring) |
| `gremlin/startup_entry.py` (177) | os_win/src/startup_entry.rs | ported | test/golden_files/startup_entry_expected.json; os_win/src/startup_entry/tests.rs | D1, D53 |
| `gremlin/ui/screen_saver_mode_model.py` (1260) | ui/src/screen_saver_model.rs, screen_saver_state.rs, screen_saver_window.rs, backends/screen_saver/program.rs | ported | test/golden_files/ssm_backend_expected.json | D51, D99 |

### 13 Control API (3 files)

| Python file (lines) | Rust owner | Status | Parity proof | Open items |
|---|---|---|---|---|
| `gremlin/control_api.py` (1419) | core/src/control.rs, ctl crate (cli, client, format, help), app/src/shell/ctl_calls.rs, app/src/server.rs | ported | test/golden_files/control_answers.json, test/golden_files/ctl_option_answers.json; ctl/tests/{e2e,format_vs_python,help_vs_python,json_errors_vs_python}.rs | D93, D94 (R29), D95 (R31); RUST-CTRL-WIRING (normal mode, J3), TMP-81, TMP-500 |
| `gremlin/pipe_wire.py` (948) | core/src/wire.rs, os_win/src/pipe.rs | ported | test/golden_files/pipe_wire_handshake.json; os_win/tests/pipe_interop_python.rs | none |
| `gremlin/test_api.py` (1444) | app/src/test_mode.rs (+ screens.rs, main_run.rs), drivers/src/fakes.rs, core/src/clock.rs | ported | app/src/test_mode tests; smokes 2 and 3 | D89, D95; TMP-38, TMP-140 |

## Guard test (later)

Not written now. A unit test (for example `test/unit/test_python_rust_coverage.py`) could keep this map honest, the same way `test_program_map_covers_files.py` keeps the program map complete:

1. Run `git ls-files "gremlin/*.py" "action_plugins/*.py" joystick_gremlin.py input_tester.py` and take the set of paths (the same scope as this file).
2. Parse this file's tables: every line starting with `| \`` and holding a `.py` path in the first cell; strip the line count in brackets. Take the status cell and the "not ported / gap" rule below.
3. Fail when a program file has no row ("add a row for X"), when a row names a path that is no longer in `git ls-files` and the status is not a deleted-at-J3 status, or when a path appears twice.
4. Fail when a status cell does not start with one of the six statuses, or when "not ported / gap" has an empty open-items cell.
5. At the J3 gate (the same flag file as `test_temporary_code.py`, `claude/plans/rust-port-j3-gate.flag`) also fail on any "not ported / gap" row and any "parity proof: none found" row; before the flag exists the test only checks 1 to 4.

When the Python sources move to `reference/python/` after J3, the test reads that folder instead of `git ls-files`.

