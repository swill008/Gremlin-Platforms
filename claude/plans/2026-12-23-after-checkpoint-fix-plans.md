# fix-plans: plans for the items queued after the tour checkpoint

- Job: fix-plans (job 22; owner approved, read only). Source: mem/tools 4bc44282c at /var/tmp/aibox-scratch/master/native-check/trees/4bc44282c/ (without the trace fix 3).
- Read-only review on the box, not built or run. Nothing was compiled; every "Wrong now" line was read in the 4bc44282c source (quoted). The lead's own items (D-series) were read and written by the lead's reader; the box's findings files (36) were turned into plans by three drafting readers (A, B, C), whose plans I spot-checked (SF3 closed at os_win/src/diagnostics.rs:935-946; the ROWLOOKUP-FIX2 and PRIV-FIX2 sub-items closed in the source; the doctor line text pinned at core/src/doctor/tests.rs:228).
- Findings files marked for after the checkpoint: all of /srv/ai/z/projects/program-plugins/findings/*.md as they stood at 14:06 plus none of the four running reviews (trace-fix3, save-fix3, doctor-fix, priv-fix2 had not landed a findings file when this was written). Items already closed in the source are listed under each part's "Closed already" with the file:line that shows it.
- Source warning: the follow-ups text is older than the source. In 4bc44282c these queued items are already built: SF3 (state.txt and trace.log scrubbed in the zip), the countdown with only an unplugged stick, diag.md's listing/older-copy/Running-now items, ROWLOOKUP-FIX2 (the Screen Saver clicks, runOwn catch, raw groupKey), GROW-FIX2 (SensitivityWindow policy, the guard's name shapes), PRIV-FIX2 (all of it), the ui diagnostics tests.rs split. What is still open is below.
- Counts: 124 plan rows (19 lead items in 14 plans, 105 in the box-findings parts). "Needs the user" is marked on each plan and listed in section "Questions for the user" at the end.
- Reading key: PC only (Qt) = app, ui, ui_shim, input_tester, qt_tools, QML, parity tests. Box = core, os_win, drivers, actions, helper, ctl, plugin_elite, plugin_example (cargo xwin check/clippy/fmt; core lib tests under Wine; actions and drivers also on Linux cargo).

## Summary table

| Item | Files | PC / box | Size | Model | Job |
|---|---|---|---|---|---|
| D-SAVE4a | os_win zip_write.rs, privacy_cache.rs, diagnostics.rs; ui save.rs (comment); 01-app-shell.md | box (ui comment PC) | small | Haiku | J2 |
| D-SAVE4b (limit needs the user) | app shell/diag_calls/bundle.rs, diag_calls/tests.rs | PC | medium | Opus | J8 |
| D-SAVE4c (words need the user) | app diag_source.rs; ui backends/diagnostics/preview.rs, preview_tests.rs | PC | small | Sonnet | J8 |
| D-SAVE4d | ui backends/diagnostics/tests/save_tests.rs, diagnostics_window.rs, diagnostics_model.rs | PC | small-medium | Sonnet | J9 |
| D-SAVE4e | os_win zip_write.rs, diagnostics.rs | box | small | Haiku | J2 |
| D-TESTERLOG (a/b needs the user) | app screens.rs, tester_wiring.rs; input_tester args.rs, log.rs, logfiles.rs, app.rs | PC | medium | Opus | J10 |
| D-THREADS-S2 | ui diagnostics_window.rs, diagnostics_model.rs, tests | PC | medium | Opus | J9 |
| D-THREADS-S3 | app diag_source.rs, pack_owners.rs, profile_host.rs (fallback) | PC | medium | Opus | J8 |
| D-DOCTOR-LASTRUN (area word needs the user) | app previous_run.rs; core doctor.rs, doctor/tests.rs; app doctor_checks/tests.rs | core box, app PC | small | Sonnet | J7 |
| D-LOGFILES-CLICK | qml/WindowLogFiles.qml; test/unit/test_row_lookup.py | PC (python guard on box if PySide6) | small | Haiku | J12 |
| D-SPLIT-TRACE-TESTS | core trace/tests.rs + tests/{settings,change_hook,selected_words}.rs | box | small | Haiku | J16 |
| D-SPLIT-HELP-TOOLS | qml/help/tools.js, new tools_live_log.js, program map | PC (box with PySide6) | small | Haiku | J16 |
| D-PORT-ACTIONS | actions/src/validity.rs | box (Linux cargo) | small | Haiku | J1 |
| D-PORT-DRIVERS | drivers/src/lib.rs, golden_tests.rs, dll.rs, hidhide_setup tests | box (Linux cargo) | small | Haiku | J1 |
| D-GLOSSARY G-1 (needs the user) | LiveLogTraceList.qml, help/tools.js, DRAFT-next.md | text box, QML PC | small | Haiku | J14 |
| D-GLOSSARY G-2 (needs the user) | LiveLogTrace.qml, DRAFT-next.md, DialogSaveDiagnostics.qml | text box, QML PC | small | Haiku | J14 |
| D-GLOSSARY G-9 | ui log_files_window.rs | PC | small | Haiku | J10 |
| D-GLOSSARY G-11 | qml/WindowLogFiles.qml | PC | small | Haiku | J12 |
| D-GLOSSARY G-7/8/10/12/nits (need the user) | getting_started.js, DRAFT-next.md, glossary.md, about 12 strings | mixed | small-medium | Haiku | J14 |
| A-DIAG-1 | os_win diagnostics.rs (read_text) | box | small | Sonnet | J2 |
| A-DIAG-2 (needs the user) | os_win file_rows.rs; ui preview.rs, tree.rs | os_win box, ui PC | small | Sonnet | J2 |
| A-DIAG-3 (needs the user) | app diag_source.rs | PC | small | Sonnet | J8 |
| A-DIAG-4 | os_win diagnostics.rs (pending) | box | small | Sonnet | J2 |
| A-DIAG-5 | os_win file_rows.rs; ui preview.rs | os_win box, ui PC | small | Sonnet | J2 |
| A-DIAG-6 (tie order needs the user) | ui tree.rs; preview.rs if measured | PC | small | Haiku/Sonnet | J9 |
| A-DIAG-7 | os_win tour_tests.rs; ui tree_tests.rs | box | small | Sonnet | J2 |
| A-DC-1 (needs the user) | app previous_run.rs and tests | PC | small | Sonnet | J7 |
| A-DC-2 | app doctor_checks/access.rs, folders.rs, tests | PC | medium | Sonnet | J7 |
| A-DC-3 | core doctor.rs; app access.rs | core box, access PC | small | Haiku | J7 |
| A-DC-4 | app previous_run.rs, doctor_checks/logs.rs, versions.rs | PC | small | Haiku | J7 |
| A-DC-5 (second half needs the user) | app previous_run.rs | PC | small | Sonnet | J7 |
| A-DC-6 (unproven) | app doctor_checks/folders.rs | PC | small | Sonnet | J7 |
| A-DC-7 (needs the user) | app doctor_checks/access.rs | PC | small | Haiku | J7 |
| A-DC-8 | app doctor_checks/tests.rs | PC | small | Haiku | J7 |
| A-LOG-1 | core log_file/backoff.rs (new), log_file.rs, log.rs; app qt_log.rs; input_tester log.rs | core box, others PC | medium | Opus | J5 |
| A-LOG-2 | core config/access.rs, log_file/limits.rs | box | small | Sonnet | J5 |
| A-LOG-3 | test/unit/test_debug_menu_log_files.py | PC | small | Haiku | J10 |
| A-LOG-4 (needs the user) | app screens.rs, tester_wiring.rs, log_files_host.rs, install.rs; input_tester log.rs | PC | medium | Opus | J10 |
| A-LOG-5 (needs the user) | ui log_files_window.rs | PC | small | Haiku | J10 |
| A-TRC-1 | core trace/state.rs | box | small-medium | Opus | J4 |
| A-TRC-2 (needs the user) | core trace/storage.rs | box | medium | Sonnet | J4 |
| A-TRC-3 | core trace/control.rs; ui trace_window/fold.rs | core box, ui PC | small | Opus / Haiku | J11 |
| A-TRC-4 ((c) needs the user) | core trace/state.rs; ui backends/trace.rs, trace_window.rs; app trace_targets/tree.rs | core box, rest PC | medium | Opus | J11 |
| A-TRC-5 | ui trace_window.rs; core trace/lines.rs | PC | medium | Opus | J11 |
| A-TRC-6 | none (zip side closed) | n/a | none | n/a | J4 |
| A-TRC-7 ((a),(b),(g) need the user) | core state.rs, storage.rs, switches.rs, rows.rs; ui choice.rs, tree.rs, tests; qml LiveLogTraceList.qml; test_trace_tab.py | mixed | small each | Sonnet / Haiku | J11 |
| A-SAVE-1 | ui tests checked_save.rs, save_tests.rs | PC | small | Haiku | J9 |
| A-SAVE-2 | ui backends/diagnostics.rs; app diag_calls/tests.rs | PC | small | Sonnet | J8 |
| A-SAVE-3 (needs the user) | ui diagnostics_window.rs | PC | small | Haiku | J9 |
| A-SAVE-4 | app diag_source.rs | PC | medium | Opus | J8 |
| A-SAVE-5 (needs the user, no change) | none | n/a | none | n/a | J9 |
| A-SAVE-6 | ui and app test files | PC | small | Haiku / Sonnet | J9 |
| RL-1 | test/unit/test_row_lookup.py, qml/DialogHardwareHide.qml, test/qml/gremlin_style/tst_row_clicks.qml | PC only | medium | Sonnet | J12 |
| RL-2 | native/crates/app/tests/action_guard/uses.rs, ids.rs | PC only | medium | Sonnet | J12 |
| RL-3 | theme/Gremlin/Menus/commands.js, test_row_lookup.py | PC only | small | Haiku | J12 |
| RL-4 | qml/row_lookup.js, test_row_lookup.py | PC only (node check on box) | small | Sonnet | J12 |
| RL-5 | qml/row_lookup.js, test_row_lookup.py | PC only (node check on box) | small | Sonnet | J12 |
| RL-6 | native/crates/ui/src/screen_saver_model.rs (test) | PC only | small | Sonnet | J12 |
| RL-7 | claude/program-map/12-screen-saver-mode.md, 13-control-api.md | box | small | Haiku | J15 |
| GF-1 | qml/JGListView.qml, tst_scroll_room.qml | PC only | medium | Sonnet | J13 |
| GF-2 | theme/GremlinStyle/ScrollView.qml, tst_scroll_room.qml | PC only | medium | Sonnet | J13 |
| GF-3 | test/qml/gremlin_style/tst_scroll_room.qml | PC only | small | Haiku | J13 |
| GF-4 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | medium | Sonnet | J13 |
| GF-5 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | small | Sonnet | J13 |
| GF-6 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | small | Sonnet | J13 |
| GF-7 | 8 + 11 QML files, theme/GremlinStyle/ScrollBar.qml (N1 not planned) | PC only | small | Haiku | J17 |
| HELP-1 | qml/help/tools.js, options_profile.js, test/unit/test_help_logs_words.py | box can run | small | Haiku | J14 |
| HELP-2 | native/crates/app/src/watchdog.rs | PC only | small | Haiku | J15 |
| CA-1 | claude/control-api-help.json, claude/control-api-reference.md | PC only (needs the build) | small | Haiku | J15 |
| CA-2 | diag_calls/register.rs, ctl_calls/log_calls.rs, tools/gremlin_mcp/server.py, 13-control-api.md | PC only (Python part box) | small | Haiku | J15 |
| CA-3 | test/unit/test_checkbox_words.py | box can run | small | Sonnet | J14 |
| CA-4 | qml/DialogLiveLog.qml | PC only | small | Haiku | J15 |
| CA-5 | 13-control-api.md, diag_calls/register.rs | PC only | small | Haiku | J15 |
| CA-6 | 13-control-api.md, test/unit/test_naming_rule.py, contract plan | box | small | Haiku | J15 |
| CA-7 | app trace_targets/tree.rs (measure only; needs the user) | PC only | small to measure, large to fix | Opus | J11 |
| CA-8 | app/src/host.rs, os_win/src/osc_net/sender.rs | os_win box, host.rs PC | small | Sonnet | J15 |
| RN-1 | release-notes/DRAFT-next.md | box | small | Haiku | J14 |
| W-1 | RELEASING.md, tools/README.md, test_checkbox_words.py | box can run | small | Haiku | J14 |
| W-2 | tools/soak.py, app/src/shell/profile_calls.rs, test_checkbox_words.py | soak box, Rust PC | small | Haiku | J14 |
| W-3 | ControlFindBar.qml, plugins/elite-dangerous/ui/CommandRows.qml, FolderRows.qml, 2 ui test files, 2 parity_ui tests | PC only | small | Haiku | J14 |
| W-4 | options_window/layout.rs, ProfileSettingsGeneral.qml (needs the user) | PC only | small | Sonnet | J14 |
| PRIV-N2 | os_win/src/privacy_check.rs, privacy_check/tests.rs | box | small | Sonnet | J3 |
| PRIV-N5 | privacy_check.rs, tests.rs | box | small | Haiku | J3 |
| PRIV-N6 | privacy_check.rs, osc_discovery/mdns.rs (visibility), tests.rs | box | small | Sonnet | J3 |
| PRIV-F6 | privacy_check.rs, tests.rs | box | small | Sonnet | J3 |
| PRIV-F8 | privacy_check.rs, tests.rs | box | small | Sonnet | J3 |
| PRIV-N10a | privacy_check.rs, diagnostics/scrub.rs (read only), tests.rs | box | small | Sonnet | J3 |
| PRIV-N1 | privacy_check.rs, tests.rs, 01 S240 | box (needs the user) | small | Sonnet | J3 |
| PRIV-N3 | diagnostics/scrub.rs, privacy_check.rs | box (needs the user) | medium | Sonnet | J3 |
| PRIV-N4 | privacy_check.rs | box (needs the user) | small | Sonnet | J3 |
| PRIV-N7 | privacy_check.rs | box (needs the user) | small | Sonnet | J3 |
| PRIV-N10b | privacy_check.rs | box (needs the user) | small | Sonnet | J3 |
| NAMES-SQUEEZE | 10 app/core/ui/input_tester files, test/unit/test_naming_rule.py | core+python box, rest PC | medium | Haiku | J6 |
| NAMES-HISTORY-NORM | core/src/history/helpers.rs, test_naming_rule.py | box | small | Haiku | J6 |
| NAMES-TESTS | test/unit/test_naming_rule.py, app/src/doctor_checks/tests.rs | python box, Rust PC | small | Sonnet | J7 |
| NAMES-WRAPPERS | core/src/naming.rs, fingerprint.rs, library.rs, device_zip.rs | box | small | Haiku | J6 |
| NAMES-HISTORY-UNNAMED | app/src/device_history.rs, 02 S154 | PC (needs the user) | small | Haiku | J6 |
| ROWLOOKUP-MOVE | 29 qml/js files, test/unit/test_row_lookup.py | PC | large | Sonnet | J18 |
| ROWLOOKUP-LIVE | test/parity_ui/test_trace_tab.py | PC | small | Sonnet | J11 |
| DIAGZIP-ESTIMATE | os_win/src/diagnostics/suggest.rs, tour_tests.rs | box (+ PC samples) | small | Sonnet | J2 |
| TC-3 | app/src/logs.rs (tests) | PC | small | Sonnet | J5 |
| TC-3b | core/src/settings_registry/tests.rs | box | small | Haiku | J5 |
| TC-4 | helper/tests/log_rotation.rs, input_tester/src/log.rs | helper box, tester PC | small | Haiku | J5 |
| TC-5 | test/unit/test_real_mode_guard.py, app/src/log_files_host.rs | python box, app PC | small | Haiku/Sonnet | J10 |
| TC-6 | app/src/shell/program/install.rs, tests | PC | medium | Sonnet | J10 |
| TC-7 | app/src/diag_source/running/tests.rs | PC | medium | Sonnet | J8 |
| TC-8 | test/qml/gremlin_style/tst_scroll_bar.qml | PC | medium | Sonnet | J13 |
| TC-9 | test/parity_ui (new), test_options_window.py, 2 python tests | PC | large | Sonnet | J19 |
| TC-10 | core/src/log_file/limits.rs (tests) | box | small | Haiku | J5 |
| TC-11 | input_tester/src/state/tests.rs | PC | small | Haiku | J10 |
| TC-12 | ui/src/backends/diagnostics/tests.rs | PC | small | Sonnet | J9 |
| TC-13 | ui/src/diagnostics_window/description.rs, description_tests.rs | PC | medium | Opus | J9 |
| TC-14 | os_win/src/diagnostics/scrub_tests.rs | box | small | Haiku | J3 |
| TC-15 | test/unit/test_checkbox_words.py | box | small | Sonnet | J14 |
| TC-16 | stall_report.rs, trace_response/tests.rs, trace/rows.rs, system_watch.rs, windows_errors_tests.rs, app/src/axis_refresh.rs | box, one PC | small | Haiku | J4 |
| TC-17 | core/src/trace/*, app/src/shell/qt_log.rs, tests | box + PC (needs the user) | small | Sonnet | J19 |
| QML-DISABLED-REASON | qml/DisabledReason.qml + 12 QML files, 6 test files | PC | medium | Haiku/Sonnet | J17 |
| QML-LAYOUT-POSITIONING | qml/ActionNode.qml, DialogHardwareHide.qml, others from qmllint, test/unit (new) | PC | medium | Sonnet | J17 |
| LINUX-P1 | scripting/src/variables.rs | box (Linux cargo) + PC | small | Sonnet | J1 |
| LINUX-P2 | drivers/src/tester_probe.rs | box | small | Haiku | J1 |
| LINUX-P3 | none (decision) | box | small | Haiku | J1 |
| DOCS-MAP | claude/program-map/01, 03, 10 | box | small | Haiku | J15 |
| SPEC-GUARD-TICK-IDS | test/unit/test_checkbox_words.py | box | small | Haiku | J14 |
| FILESIZE-NEAR | app/src/shell/device_calls.rs, ui/src/live_log_window.rs, core/src/trace_response.rs (+ new files) | app/ui PC, core box | medium | Haiku | J16 |

---------------------------------------------------------------------

# Plans

# Part D: the lead-named items
## The lead's named items (D-series; each verified in the 4bc44282c source)

Closed already (named in the follow-ups, checked in the source): the ui `backends/diagnostics/tests.rs` split (it is 504 lines now; the tests moved to `ui/src/backends/diagnostics/tests/*.rs`); the description box "one thread per key press" (`ui/src/diagnostics_window/description.rs:31-45` cancels the old pause timer before it starts one, so one timer lives at a time; whether `threads::timer` itself spends a thread per timer is UNPROVEN, see TC-13); glossary rows for Running now, the file-tree heading, Qt categories and the nine Response Times parts (`claude/glossary.md:361-365`); the release-note spellings "grayed" and "recognized" (DRAFT-next.md:75, :91 now use US spelling); SF3 (A-series note: `os_win/src/diagnostics.rs:935-946`).

### D-SAVE4a: five doc comments name save_checked, and the program map says the old path
- Wrong now: the save's real path is `save_checked_files` (`ui/src/backends/diagnostics/save.rs:105` calls it); `save_checked` is a wrapper nobody calls (`os_win/src/diagnostics/zip_write.rs:183` `pub fn save_checked(`). Doc comments still pointing at it: `os_win/src/diagnostics/privacy_cache.rs:80` "written as they are ([`super::save_checked`])", `privacy_cache.rs:244` "([`ZipTexts`], [`super::save_checked`])", `os_win/src/diagnostics/zip_write.rs:6` "([`save_checked`], DIAG-FIX3-LEFT 5)", `ui/src/backends/diagnostics/save.rs:10` "([`gremlin_os_win::diagnostics::save_checked`])", `os_win/src/diagnostics.rs:15` "[`write_plan_zip`] and [`save_checked`] read the files". Map: `claude/program-map/01-app-shell.md:283` and `:342`, `:470` name `save_checked` / `Plan::read_running_now` as the path; `:472` and the SAVE-WORKER line (`:189`) still say the bundle's state read is "through a 3 s hop".
- Spec: none (comments and map only; 01 S240 unchanged).
- Change: `os_win/src/diagnostics/zip_write.rs`, `privacy_cache.rs`, `diagnostics.rs`, `ui/src/backends/diagnostics/save.rs`: the five comments say `save_checked_files`. Map: one docs pass (claude/program-map/01-app-shell.md; the lead's docs pass owns it). Shares zip_write.rs and diagnostics.rs with D-SAVE4c.
- Test: `test/unit/test_doc_links_exist.py` (new, python, box): every intra-doc link in a `//!` or `///` line of `native/crates/os_win/src/diagnostics*` names a `pub fn`/`struct` that exists in the crate (regex over the sources). Fails today only if `save_checked` is deleted by D-SAVE4c without this item; with both done it passes. Honest note: a comment fix has no behaviour test; this guard is what keeps the pair honest. Alternative: `RUSTDOCFLAGS="-D rustdoc::broken_intra_doc_links" cargo xwin doc -p gremlin_os_win` on the box (box can run).
- Where: box can compile-check (os_win); `ui` comment is PC (comment only). Size: small. Model: Haiku.

### D-SAVE4b: support.bundle's collect has no bound any more
- Wrong now: `app/src/shell/diag_calls/bundle.rs:187-193` after the hop (which only takes the window state) the rest runs on the control call's own thread with no wait limit: `backend.gather_bundle(order)` (module files, History, device exports under the open profile's lock, doctor checks, Running now's stack sample) and `backend.save_bundle(plan, &shown)` (`:130`) have no deadline, while `let left = api.time_left(gremlin_core::control::DEFAULT_TIMEOUT); api.on_main("support.bundle", hop, Map::new(), left)?` bounds only the hop. The call's declared `timeout` (core/src/control.rs:338 `timeout: DEFAULT_TIMEOUT`) is a limit the caller sees, not one the work obeys. Program rule: every wait bounded.
- Spec: 13 S93 (support.bundle), 01 S212 (gathering off the window thread), the program's thread rule. Needs the user only for the limit's value: recommendation, keep the call's own limit (`api.time_left(DEFAULT_TIMEOUT)`, 10 s outside a call), which is what the old hop obeyed.
- Change: `app/src/shell/diag_calls/bundle.rs` `collect` and `support_bundle`: run `gather_bundle` and `save_bundle` on one `gremlin_core::threads::start` worker ("Support bundle") that sends its result over a channel; the call waits with `recv_timeout(api.time_left(DEFAULT_TIMEOUT))`; on a timeout the call answers `Code::Timeout` ("Diagnostics: collecting the facts took longer than the call allows; try again"), removes nothing the worker may still write (the reserved empty file stays owned by the worker: the worker removes it when it ends unsuccessfully). One owner: bundle.rs. No other item touches it. `app/src/shell/diag_calls/tests.rs` is shared with A-SAVE-2.
- Test: `rs:app::shell::diag_calls::tests::support_bundle_gives_up_when_the_collect_runs_long` (diag_calls/tests.rs): a backend whose `gather_bundle` blocks on a channel the test holds; the control API is built with a fake clock (the gremlin clock, no real sleep) whose time passes by the test's hand; assert the answer's code is "timeout", the data folder has no half zip and no empty reserved file, and the worker ends when the test lets the channel go. Fails today: `support_bundle` waits on `gather_bundle` forever (the test would hang; use the hop's `recv_timeout` on the test side so a hang fails instead).
- Where: PC only (app). Size: medium. Model: Opus (thread and wait).

### D-SAVE4c: the 3 s window count answers 0 when the window is busy
- Wrong now: `app/src/diag_source.rs:52` `const COUNT_LIMIT: Duration = Duration::from_secs(3);` and `:341-346` `fn window_count(&self) -> usize { crate::shell::window_calls::hop(&QtMainThread, COUNT_LIMIT, || { QtSeam.windows()... .count() }).unwrap_or(0) }`: a busy window thread makes the zip's README say 0 windows open, with nothing saying the count is unknown. The same source answers a failed picture hop in words (`:355-361` "the program's window thread didn't answer in time").
- Spec: 01 S254 / S251 (the zip says what the program is doing); a count that is "unknown" must not read as 0. Changes behavior (the text in the zip): the user decides the words. Recommendation: `Option<usize>`; the writer prints "Open windows: unknown (the window thread did not answer in 3 s)".
- Change: `app/src/diag_source.rs` `window_count` returns `Option<usize>`; the trait `DiagnosticsSource::window_count` (`ui/src/backends/diagnostics/preview.rs:106`, `preview_tests.rs:60`) and the caller that prints it change with it. Files: app/src/diag_source.rs (shared with A-DIAG-3 and A-SAVE-4: one agent), ui backends/diagnostics/preview.rs, preview_tests.rs, os_win writer of the count line (grep `window_count`).
- Test: `rs:app::diag_source::tests::a_busy_window_thread_gives_no_count_not_zero`: a `QtMainThread` fake whose hop times out; assert `window_count()` is `None` and the printed line says "unknown". Fails today: `unwrap_or(0)`.
- Where: PC only (app, ui). Size: small. Model: Sonnet.

### D-SAVE4d: two weak tests do not prove their names
- Wrong now: `ui/src/backends/diagnostics/tests/save_tests.rs:308` `the_hold_is_released_after_running_now_and_before_the_dialog_is_told` asserts only `told[0].1 == false` (tracing is off when the dialog is told) and `traced == [true]`; the old logic (hold dropped inside `save` before the closure queued the result) satisfies both, as the box's save-fix2.md item 2 showed. `save_tests.rs:225` `a_panic_in_the_save_worker_ends_the_save_with_a_failure_and_a_free_dialog` clears the busy flag by hand: `model.finish(saved.ok, &saved.line())` (line ~283), so it does not prove the real hand-off frees it.
- Spec: 01 S213 (the countdown's tracing goes back right after Running now is read), S212; nothing changes.
- Change: tests only, in `ui/src/backends/diagnostics/tests/save_tests.rs` (one owner). Hold test: one shared `Mutex<Vec<&str>>` event log; `TracedFacts::running_now` pushes "running_now", the `read` closure pushes "hold released" then drops the hold, `deliver` pushes "told"; assert the exact order `["running_now", "hold released", "told"]` and that "hold released" came before any `write` (the zip writing is after `read`, S213). Panic test: replace `model.finish(..)` with the production hand-off: move the `deliver` closure into a function `crate::diagnostics_window::deliver_to(model, saved)`? That function lives in the Qt model (`ui/src/diagnostics_model.rs`), so first extract the model's `finish` call into a Qt-free `fn finish_save(state: &mut SaveState, saved: &Saved)` in `ui/src/diagnostics_window.rs` that both the model and the test call (production change, small); then the test calls only that function and asserts `busy()` is false and the next `save_async` starts.
- Test (what fails today): the new order test fails against a mutant that moves `read()` after `deliver` (today's weak test passes it); the panic test fails against a mutant where `finish_save` forgets `busy = false`. Prove each by running the mutant once on the PC.
- Where: PC only (ui). Size: small-medium. Model: Sonnet. Shares diagnostics_window.rs with D-THREADS-S2.

### D-SAVE4e: write_plan_zip, write_zip_limited and save_checked are production dead code
- Wrong now: `os_win/src/diagnostics/zip_write.rs:22` `pub fn write_plan_zip` and `:27` `pub fn write_zip_limited` are called only from `os_win/src/diagnostics/tests.rs:435, :596, :799` and from each other; `zip_write.rs:183` `pub fn save_checked` has no caller anywhere (`grep -rn "save_checked\b" --include=*.rs` outside doc lines finds only its definition and the `pub use` at `os_win/src/diagnostics.rs:75`). They stay `pub` and re-exported, so no dead-code warning shows.
- Spec: none (no behavior).
- Change: `os_win/src/diagnostics/zip_write.rs`: delete `save_checked`; make `write_plan_zip` and `write_zip_limited` `#[cfg(test)] pub(super)` (tests keep using them); `os_win/src/diagnostics.rs:75` re-export only `save_checked_files, CheckedSave` (the test re-export gets `#[cfg(test)]`). Shares zip_write.rs and diagnostics.rs with D-SAVE4a and A-DIAG-1/4 (one agent: the os_win diagnostics group).
- Test: no runtime test; the proof is `cargo xwin check -p gremlin_os_win`, `clippy --all-targets -D warnings` and the core/os_win test build still compiling, and `RUSTFLAGS=-D dead_code cargo xwin check -p gremlin_os_win` (non-test) finding no `write_plan_zip` use. Name it so in the run.
- Where: box can compile-check (os_win). Size: small. Model: Haiku.

### D-TESTERLOG: tester.log goes to the user folder, the Log Files window and Save Diagnostics read the data folder (TESTER-LOG-FOLDER)
- Wrong now: `app/src/shell/program/screens.rs:161` `data_folder: &self.user_folder,` feeds `tester_wiring::TesterInputs::data_folder` (`tester_wiring.rs:82`, "The user data folder (`--gremlin-dir`)", used at `:499` for `AppHost::new(inputs.program_dir, inputs.data_folder, ..)`), so the tester gets `--gremlin-dir <user folder>` and writes `input_tester/src/log.rs:27-28` `gremlin_dir.join("tester").join(FILE_NAME)`. The readers use the data folder: `app/src/shell/program/install.rs:130` `tester: crate::diag_source::tester_dir(Path::new(&folders.data_folder()))` (`diag_source.rs:381-383` `data_folder.join("tester")`). With a moved data folder these two differ.
- Spec: 02 S116 ("`<data folder>\tester\tester.log`", map line 147 of 02-devices-input.md; gap TESTER-LOG-FOLDER, 02-devices-input.md:646). Needs the user for one thing the spec does not say: where `expected.json` and `result.json` live (S106-S107 say "`tester\`" with no root). Question for the user: (a) the whole `tester\` folder (expected.json, result.json, tester.log) follows the data folder (recommended: one folder, the Log Files window and Save Diagnostics already read it); (b) only tester.log moves.
- Change (a): `tester_wiring.rs` `TesterInputs` gets a second path `tester_root: &Path` = `folders.data_folder()` for `AppHost` and the `tester\` files; `--gremlin-dir` stays the user folder (the tester reads `configuration.json` and `logs\` there); `input_tester/src/args.rs` gains `--tester-root <dir>` (default: the gremlin dir) and `log.rs`/`logfiles.rs`/`app.rs` use `tester_root.join("tester")`; `screens.rs:161` passes the data folder as `tester_root`; the pass-on flags (`start_flags.rs:333 tester_args`) are untouched. One owner per file: screens.rs, tester_wiring.rs (program group); input_tester args.rs, log.rs, logfiles.rs, app.rs (tester group). Shared with A-LOG-4 (same item, planned there for the log_files_host side): do both in one agent.
- Test: `rs:app::tester_wiring::tests::a_moved_data_folder_gets_the_testers_files_there` (tester_wiring/tests.rs:141 area): build the wiring with data folder A and user folder B, assert the launch args hold `--gremlin-dir B` and `--tester-root A` and the link's expected.json path is under A\tester. `rs:input_tester::args::tests::tester_root_overrides_the_gremlin_dir_for_the_log` and `rs:input_tester::log::tests::the_log_follows_the_tester_root`. All three fail today (no such argument; the log is under the gremlin dir).
- Where: input_tester and app: PC only (Qt). Size: medium. Model: Opus (two programs, a launch contract).

### D-THREADS-S2: the check and list workers have no panic guard (the SF1 gap)
- Wrong now: `ui/src/diagnostics_model.rs:316-331` the "Diagnostics list" worker runs `let quick = first(); ... let listing = job(); handle.queue(...listing_arrived(listing))` and `:522-540` the "Diagnostics check" worker runs `let preview = job(&tell); handle.queue(...check_arrived(preview))`. A panic in `first()`, `job()` or the check leaves the model on "waiting" for the list and "checking" for the check for good: the tree never fills, the Save button stays dead, and nothing is told. The save worker has the guard (`ui/src/diagnostics_window.rs:261-296` `run_save`'s `Told` drop guard).
- Spec: 01 S252 (the list shows at once, the check waits); S240; program rule: a worker's failure is told. Same pattern as SF1 (save-worker.md SF1, closed for the save only).
- Change: `ui/src/diagnostics_window.rs`: two Qt-free functions beside `run_save`, `run_listing(first, job, deliver_quick, deliver)` and `run_check(job, tell, deliver)`, each with a drop guard that delivers a failure (`Listing::failure("the list could not be made")`, a check that "could not run") when it unwinds before delivering; `ui/src/diagnostics_model.rs` workers call them (a small edit at the two `Box::new(move || ...)` sites). One owner each: diagnostics_window.rs, diagnostics_model.rs. Shares diagnostics_window.rs with D-SAVE4d.
- Test: `rs:ui::diagnostics_window::tests::a_panic_in_the_list_job_tells_a_failure_and_a_panic_in_the_check_tells_a_failure` (ui/src/diagnostics_window/tests.rs): call `run_listing` with a `job` that panics inside `catch_unwind`, count `deliver` calls (exactly 1, a failure with a reason) and the same for `run_check`. Fails today: the functions do not exist and, in the model, nothing is delivered (assert on the extracted code, plus the model's "waiting" stays true in a model-level test on the PC).
- Where: PC only (ui, Qt model). Size: medium. Model: Opus.

### D-THREADS-S3: .gmap exports are built under the open profile's lock, and the window thread waits for it with no limit
- Wrong now: `app/src/diag_source.rs:83-122` `exports_of`: for each device `owners.with_profile(&mut |open| { built = Some(exporter.assemble(..)) })`, i.e. one Device Pack export per device runs inside `app/src/pack_owners.rs:~125` `self.profile.with_open(..)`, which is `profile_host.rs:534-` `with_slots` -> `lock(&self.slots)`, an unbounded mutex wait (the module comment, profile_host.rs:25-32, promises no lock is held across slow work). While the save worker builds exports (many devices, file reads) the window thread's own `with_open` calls (every UI edit) wait with no limit. Program rule: every wait bounded, and no blocking file I/O on the window thread (the thread that waits is the window's).
- Spec: 01 S212, S254 (no window-thread holds); program thread rules. Behavior of the zip stays the same, so no spec change; whether the snapshot may differ from the live profile by a moment is the user's call (it already does between devices).
- Change: take the open profile's wires once, under the lock, as a plain value, then build outside it: `pack_owners.rs` `with_profile` unchanged for other callers; `diag_source.rs` `exports_of` first calls a new `owners.profile_snapshot() -> Option<(String, ProfileModel clone or the export input)>` (a short `with_open` that clones what `assemble` needs; `ProfileModel` may not be `Clone`: then the fallback is `try_with_open_within(limit)` in `profile_host.rs`, a `try_lock` loop on the gremlin clock bounded by 2 s that answers "busy" and the device's export says "the profile was busy" in words). The clone route is recommended; check `ProfileModel: Clone` first (UNPROVEN, not read). Owners: diag_source.rs (shared with A-DIAG-3, A-SAVE-4, D-SAVE4c: one app/diag agent), pack_owners.rs, profile_host.rs (only for the fallback).
- Test: `rs:app::diag_source::tests::the_exports_do_not_hold_the_profile_while_they_build` (app/src/diag_source/tests.rs): a `PackOwners` fake whose `with_profile` records "locked"/"unlocked" and whose `export_world().known_devices()` lists 3 devices with an `assemble` that records "building"; assert no "building" falls between a "locked" and its "unlocked" (or, fallback route, that `with_profile` was entered once, not once per device). Fails today: "building" is inside every lock.
- Where: PC only (app). Size: medium. Model: Opus (lock design).

### D-DOCTOR-LASTRUN: the doctor line reads "Last run · Last run" and core hard-codes "previous-run"
- Wrong now: `app/src/previous_run.rs:368-371` registers `area: "previous-run", name: "previous-run"` and `:424-425` `area: "previous-run".to_owned(), check: "Last run".to_owned()`; `core/src/doctor.rs:162-171` `fn shown_area` special-cases the string "previous-run" to print the check's name, and `Report::text` prints `"{} · {}: {}"` with `shown_area(..)` then `line.check` (`doctor.rs:270-276`), so the pinned line is `ok       Last run · Last run: ...` (`core/src/doctor/tests.rs:228` asserts exactly that). The core knows one app's check id.
- Spec: 01 S236 ("Last run", checks named by what they look at), S233. Needs the user for one word: the area id people see before the check name and pass to `doctor.run {area}`. Recommendation: area "start" (a. "start · Last run: The last run ended cleanly."), (b) "logs", (c) keep "previous-run" and print no area when it is the same idea. The id is part of the control API (13 S139) so the user decides.
- Change: `app/src/previous_run.rs` area and the result's `area` become the chosen word, `name` becomes "Last run" (the registration's own name, no raw id); `core/src/doctor.rs` loses `shown_area` and prints `line.area` as every other check does; `core/src/doctor/tests.rs:217-229` rewritten; `app/src/doctor_checks/tests.rs:53` (the "shown as Last run" test) and `test/unit/test_naming_rule.py:119` (`'check: "previous-run"'` forbidden list stays; add the area check) follow. Owners: previous_run.rs (shared with A-DC-1, A-DC-4, A-DC-5: one agent), doctor.rs, doctor/tests.rs (core), doctor_checks/tests.rs (shared with A-DC-8), test_naming_rule.py (shared with NAMES-TESTS, NAMES-SQUEEZE).
- Test: `rs:core::doctor::tests::every_line_shows_its_area_then_its_check_and_no_special_case` (registers area "previous-run"-like ids and asserts the text prints `area` for all); `rs:app::previous_run::tests::the_last_run_line_has_a_readable_area` (asserts `check_result_for(..).area == "<word>"` and `check == "Last run"` and the Report text does not contain "Last run · Last run"). Fails today: the text contains "Last run · Last run".
- Where: core part: box can compile-check and run lib tests under Wine; app part PC only. Size: small. Model: Sonnet.

### D-LOGFILES-CLICK: WindowLogFiles.qml group rows pass the shown title to a row action
- Wrong now: `qml/WindowLogFiles.qml:335` `onClicked: Commands.runOwn(_win._actions, "logFiles.group.fold", { row: row.name })` and `:349-350` `onToggled: Commands.runOwn(_win._actions, "logFiles.group.select", { row: row.name, checked: row.check !== "all" })`; the file rows pass `row.key` (`:396`, `:446`). A group row has a key (`ui/src/log_files_window.rs:813-815` `"type": "group", "key": group.id(), "name": group.title()`). S124 (clicks pass the key) is not followed; WindowLogFiles.qml is not in the guard's list `_CLICKS_BY_KEY` (`test/unit/test_row_lookup.py:482-492`).
- Spec: 13 S124 (the row's key; one lookup, `qml/row_lookup.js`).
- Change: `qml/WindowLogFiles.qml:335, :350`: `row: row.key` (the actions accept key or title: `Group::named`, `log_files_window.rs:76-82`). `test/unit/test_row_lookup.py`: add "WindowLogFiles.qml" to `_CLICKS_BY_KEY`. Owner: WindowLogFiles.qml (shared with nobody now; GF-7 and the growth items may touch it: schedule after them), test_row_lookup.py (shared with RL-1, RL-3, RL-4, RL-5: one QML-click agent).
- Test: `test/unit/test_row_lookup.py::test_no_click_of_these_windows_passes_a_shown_name_as_the_row[WindowLogFiles.qml]` (the existing parametrised test, with the file added): fails today at lines 335 and 350 ("a click must pass the row's key: WindowLogFiles.qml:335 ...").
- Where: the test runs with PySide6 QtQml (`QJSEngine`; the box runs these python tests when PySide6 is installed there, else PC). QML change is PC to see on screen. Size: small. Model: Haiku.

### D-SPLIT-TRACE-TESTS: core/src/trace/tests.rs is 1,266 lines
- Wrong now: `native/crates/core/src/trace/tests.rs` 1,266 lines (limit 1,500 in the project's rule; the box's file-sizes.md plans pure moves). The file has three sections: the base tests (1-756), `// --- the settings (the old trace module register_options, _load, _save, keep_on) ---` at line 757, `// --- every setter fires the change hook (01 S146, T23) ---` at 1128, `// --- what is selected, in words (01 S185) ---` at 1209. `core/src/trace.rs:48` `mod tests;`.
- Spec: none (pure move; same test paths except the module name: map section 11 names `rs:core::trace::tests::<name>`: the names shift to `core::trace::tests::settings::<name>`, so the map's test tags need the new path, a docs follow-up).
- Change: `core/src/trace/tests.rs` keeps 1-756 and gains `mod settings; mod change_hook; mod selected_words;`; new files `core/src/trace/tests/settings.rs` (757-1127), `tests/change_hook.rs` (1128-1208), `tests/selected_words.rs` (1209-end); each starts `use super::*;` and the helpers they share in tests.rs become `pub(super)`. One owner: core/src/trace/tests*. After TRACE-FIX3 / A-TRC-1..7 touch the same tests: schedule last (their new tests land in the new files).
- Test: the same tests run: `cargo xwin test -p gremlin_core --lib trace::tests` on the box (Wine) lists the same count of tests before and after (count recorded in the run: 30 `#[test]` in the base file today plus those in the moved sections; compare `--list` output before/after). No behaviour change; the failing-first test is "the file is under the limit": `test/unit/test_file_sizes.py` if one exists (UNPROVEN; the box's file-sizes.md names the 1,200-line watch), otherwise the line count is the check.
- Where: box can compile-check and run (core lib under Wine). Size: small. Model: Haiku.

### D-SPLIT-HELP-TOOLS: qml/help/tools.js is 1,460 lines
- Wrong now: `qml/help/tools.js` 1,460 lines, one `topics()` returning one array (`:15 function topics() { return [`) of 43 topics (ids from `tools-viewers` at :18 to `tools-q-screen-stays-on` at :1450). The book is "one file per chapter" (`qml/help/index.js:6`).
- Spec: 01 S128 (the Help book; one file per chapter). Splitting a chapter over two files needs the index's rule kept: a file with `chapter` + `topics()` is a chapter. Recommendation (no spec change): keep `tools.js` as the chapter (header + `topics()`), move the Live Log Reader group into a helper library `qml/help/tools_live_log.js` (`.pragma library`, `function topics()` only, no `chapter` so `index.js` does not treat it as a chapter: `_modules()` lists chapters by name and `.import`s them, and the new file is imported only from tools.js). Moved topics: `tools-live-log` (:1028) through `tools-tech-hidhide` (the block ending before :1391, about 360 lines). `tools.js` `topics()` becomes `return [ ...first part... ].concat(ToolsLiveLog.topics(), [ ...the tools-q-* questions... ])` so the reading order stays (tools-q-* last).
- Change: `qml/help/tools.js` (cut and `.import "tools_live_log.js" as ToolsLiveLog`), new `qml/help/tools_live_log.js`. Owners: both new/changed files are this item's only; `HELP-1` (options_profile.js, tools.js lines 1131/1277 wording) and the glossary item G-1 (`tools.js:1131` "not plugged in") edit tools.js: schedule the split last and let them land first. `claude/program-map` must list the new file (`test/unit/test_program_map_covers_files.py:95` fails until it does: a docs line in the lead's pass).
- Test: `test/unit/test_help_topics_script.py` and `test_help_search.py`, `test_help_show_links.py` (the glob `HELP_DIR.glob("*.js")` now also reads the new file) pass unchanged; add `test/unit/test_help_chapter_order.py::test_tools_topics_keep_their_order_after_the_split`: loads the book (`help_book.load()`) and asserts the ordered topic-id list of chapter "tools" equals the 43 ids captured before the split (stored in the test). Fails today? No: this is a pure move, so it passes before and after (a pin, not a failing-first test); the failing-first part is `test_program_map_covers_files` which fails until the map names the new file.
- Where: needs QtQml for help_book (PC; or box if PySide6 present). Size: small. Model: Haiku (mechanical cut).

### D-PORT-ACTIONS: actions/src/validity.rs:676 #[path] inside mod tests does not build on Linux
- Wrong now: `native/crates/actions/src/validity.rs:675-677` `#[path = "../../../tests/common/mod.rs"]` / `mod common;` inside `mod tests {` (line 671): rustc resolves an inline module's #[path] through `src/validity/tests/`, which does not exist, and Linux does not fold the `..` lexically (box linux-cargo.md, should-fix 1: "couldn't find file crates/actions/src/validity/tests/../../../tests/common/mod.rs"). `cargo test -p gremlin_actions --lib` does not compile on Linux; on Windows it does.
- Spec: none (test plumbing).
- Change: `actions/src/validity.rs`: declare the file module outside the inline one: `#[cfg(test)] #[path = "../tests/common/mod.rs"] mod test_common;` before `mod tests`, and `use super::test_common as common;` inside it (the box verified: 439 passed). One owner: validity.rs.
- Test: `cargo test -p gremlin_actions --lib` on the box's Linux toolchain (the box ran this in linux-cargo.md; no Qt needed): fails to compile today, passes (439) after. Also `cargo xwin check -p gremlin_actions --tests` stays green.
- Where: box can compile-check and run (Linux cargo; actions has no Qt). Size: small. Model: Haiku.

### D-PORT-DRIVERS: drivers real_mode_tests needs cfg(all(test, windows))
- Wrong now: `native/crates/drivers/src/lib.rs:38-39` `#[cfg(test)]` / `mod real_mode_tests;`; `drivers/src/real_mode_tests.rs:11` `crate::hidhide::win::WinControl.open()` and `hidhide::win` is `#[cfg(windows)]` (hidhide.rs:1010-1011), so the lib test target fails with E0433 on Linux. (Also `:19` `XInputReader::load()`, Windows-only behaviour.)
- Spec: none; GUARD-FIX incident 2026-12-12 (the guard is a Windows guard; its test must keep running on Windows).
- Change: `drivers/src/lib.rs:38` `#[cfg(all(test, windows))] mod real_mode_tests;`. One owner: lib.rs. The remaining 4 Linux failures (dll.rs:176, golden_tests.rs:350/369, hidhide_setup tests.rs:665) are Windows assumptions in tests; gate each `#[cfg(windows)]` in the same pass (the two vjoy tests guard the real-DLL refusal: they must stay on Windows; say so in the comment), host_golden is not a Windows bug (follow-ups).
- Test: `cargo test -p gremlin_drivers --lib` on the box (Linux): does not compile today; after the gate 104 pass and the 4 Windows-assumption tests are gated, 0 fail. `cargo xwin check -p gremlin_drivers --tests` shows the guard test still compiled for Windows (assert with `cargo xwin test --no-run`).
- Where: box can compile-check and run. Size: small. Model: Haiku. Shares nothing with other items (drivers tester_probe.rs is LINUX-P2: different file).

### D-GLOSSARY: the wording items still open (box glossary.md, rechecked in the source)
Closed already: items 4, 5, 6 (rows added, glossary.md:361-365), item 3's spellings (US), item 12 stays UNPROVEN (below). Open items, one plan each; every one is a wording or text fix and all but G-9, G-11 need the user's words (SOUL/USER: no word invented). Tests: the text guards `test/unit/test_checkbox_words.py` (select/clear/checkbox words) and `test/unit/test_writing_guide_text.py` (Help, what's new and window text follow the guide) run on the box; add one line to each for the new case.
- G-1 (needs the user): `qml/LiveLogTraceList.qml:222` `text: "not plugged in"` (the chip), `qml/help/tools.js:1131` "marked <b>not plugged in</b>", `release-notes/DRAFT-next.md:91` "**Unplugged devices show in the Trace tab.** ... a \"not plugged in\" chip". Glossary row (`claude/glossary.md` line for the card tag): **Not connected**, "Unplugged" in the Instead-of list. Change: chip "Not connected"; Help and release note follow; the Rust sentence `ui/src/trace_window/tree.rs:250` "Not plugged in. Clear its checkboxes..." stays (a sentence). Test: a new case in `test_writing_guide_text.py` banning "Unplugged" as a heading and "not plugged in" as a chip in qml; fails today. PC for the QML chip, text tests box. Small. Haiku. Files: LiveLogTraceList.qml (shared with A-TRC-7 and RL), tools.js (shared with HELP-1 and D-SPLIT-HELP-TOOLS), DRAFT-next.md (shared with RN-1).
- G-2 (needs the user, words): `qml/LiveLogTrace.qml:490` `ToolTip.text: "Controls to trace (click to open, or drag)"`, `DRAFT-next.md:93` "that opens on a click.", `:113` "Clicks now reach the right row" (nit), `qml/DialogSaveDiagnostics.qml:97` `about: "The heading clicked; ..."`; glossary: "click" only in Help for a step on screen. Change: "(select to open, or drag)"; "that opens when you select it."; the other two the user's wording. Test: `test_checkbox_words.py` gains "click" as a banned word in qml `ToolTip.text`, `about:` and release notes (fails today at the 3 places). Small, Haiku, PC for QML.
- G-9: `ui/src/log_files_window.rs:684-685` `"The selected {} ({size}) go to the Recycle Bin.", if rows.len() == 1 { "file" } else { "files" }` reads "The selected file (2 MB) go to the Recycle Bin." Change: the verb follows the count ("goes"/"go"); also `:717, :722` "moved to the Recycle Bin" vs the glossary's "go to" (the user decides). Test: `rs:ui::log_files_window::tests::the_recycle_bin_sentence_agrees_with_the_count` (one file -> "goes", two -> "go"); fails today. PC only (ui). Small. Haiku. Shares log_files_window.rs with A-LOG-5.
- G-11: `qml/WindowLogFiles.qml:158` "...can't be deleted, but Empty clears it. Show opens a file." vs the glossary: Show = File Explorer with the file selected (and the same file's comment :21 already says "Show opens File Explorer on a file"). Change: "Show opens File Explorer with the file selected." Test: `test/unit/test_writing_guide_text.py` case: the Log Files window text contains "File Explorer" next to "Show"; fails today. Small. Haiku. Shares WindowLogFiles.qml with D-LOGFILES-CLICK.
- G-7, G-8 (need the user, new terms): "pictures" for device images (`DRAFT-next.md:65`, `qml/help/getting_started.js:722`: say "device images", glossary line for Device Image) and the window screenshot (`getting_started.js:717, :723` "picture of each open window", "window pictures": no glossary term, the user names it); "Report" as a part name (`DRAFT-next.md:73`, `getting_started.js:693`: the glossary retires "Report" for the zip). Needs the user for the two names; then 4 text edits and 2 glossary rows. Test: banned-word case in `test_writing_guide_text.py`. Small. Haiku. Files shared with HELP-1/RN-1 (getting_started.js is also touched by HELP-1? no; DRAFT-next.md is).
- G-10 (needs the user): "start the profile" has no approved sentence in the glossary; used in about 12 strings (`app/src/main_run.rs:414`, `ui/src/main_window/backend/run.rs:162`, `shell/bstats_calls.rs:70`, `diag_calls/latency.rs:21`, `test_mode/live.rs:353/423/467`, `qml/DialogLiveLog.qml:874`, `ProfileSettingsGeneral.qml:87`, `help/getting_started.js:226/252`, `help/tools.js:367`, `profile_calls.rs:114`). Options: (a) add "start the profile" as the approved sentence verb to the glossary row for Run/Stop (one line, recommended); (b) reword every string to "the profile must be running" / "Run" (12 edits across 3 owners). Decision first; (a) is one docs line and a `test_checkbox_words.py` allowance. Small (a) / medium (b). Haiku.
- G-12 (UNPROVEN): `qml/help/options_profile.js:65`, `home_devices.js:324, :427`, `getting_started.js:231`, `tools.js:1376` name the option **Device change behavior** and link `show:option/Device change behavior`; the source has no QML or Rust file with that label (grep of qml/ and native/: none; `test_help_show_links.py` resolves show links from a table, which is where to look). Plan: read where `test_help_show_links.py` resolves `option/<label>` and compare to the Options page's real label; if different, fix Help; if the same, add a glossary row. Needs the PC (read the Options page). Small. Haiku.
- G-nits (the user decides; one batch, Haiku): `shell/live_calls.rs:206` "always-execute", `help/device_bindings_actions.js:826` "toggled off", `diag_source/running.rs:197` "it is starting" (glossary: Running / Stopped), `log_files_window.rs:601` "Log files ({}, {})" heading, Select All / Clear All buttons in 6 QML files vs All / None, `DialogLiveLog.qml:205` "Log file settings", `DialogHardwareHide.qml:95/349` "HidHide Enabled", `getting_started.js:701` "Save..." button row. Each needs a glossary row or a rewording chosen by the user; no code change until then.

---------------------------------------------------------------------

# Part A: diag, doctor-crash, logs, trace, save
# Part A fix plans: diag, doctor-crash, logs, trace, save-worker, save-fix2

SRC = /var/tmp/aibox-scratch/master/native-check/trees/4bc44282c/ ; paths below are under SRC/native/crates/ unless they start with qml/ or test/. Everything was checked by reading the source (nothing built or run). "Needs the user" items change a statement or visible behavior.

Items NOT planned because the lead owns them: SAVE-FIX4 (save_checked docs, bundle DEFAULT_TIMEOUT, 3 s window count, two weak tests, write_plan_zip/write_zip_limited), tester log folder as a code change of the lead's gap list (see A-LOG-6: kept here only as a needs-the-user stub because logs.md S6 names it), threads S2/S3, the doctor "Last run" double (previous_run.rs:221-222 rename), WindowLogFiles.qml name click, subject splits, portability, glossary. Files shared with the lead are flagged "OVERLAP".

## Closed already (checked in SRC)

- diag 1 (listing waits for slow reads, S252): `ui/src/backends/diagnostics/preview.rs:165-196` `listing_first` shows the quick parts and leaves the slow parts as waiting parts; `ui/src/diagnostics_model.rs:316-331` queues `quick` before `job()`. Test `ui/src/backends/diagnostics/tests/listing.rs:73`.
- diag 2 (failed listing never says why): `preview.rs:207-213` returns `Listing::failure(...)`; `ui/src/diagnostics_model.rs:340-345` does the same when the worker does not start; `diagnostics_model.rs:429-445` shows it through `note_problem`. Tests `tests/listing.rs:176`, `ui/src/diagnostics_window/tests.rs:210`.
- diag 3 / doctor-crash n/a (older-copy rule hits profile, exports): `os_win/src/diagnostics/file_rows.rs:127-136` `has_older_copies` limits it to `logs/` and `tester/`; test `os_win/src/diagnostics/tour_tests.rs:974-1010` (Hornet-before-update.xml, Stick-before-1.gmap).
- diag 4 and doctor-crash 4, 5, 6 (prune stops at first failure, name too wide, tie order): `os_win/src/crash_dump/keep.rs:14-45` (exact name shape, `newest_first_key`), `:55-80` (`Pruned { removed, failed }`, keeps going). Tests keep.rs:163, :208, :228.
- diag 5 (Running now read when not chosen): `os_win/src/diagnostics.rs:577-583` `if self.has("logs") && self.wants(running_now::FILE_NAME)`; test `ui/src/backends/diagnostics/tests/listing.rs:189`.
- diag nit 1 (22 bytes per file): `os_win/src/diagnostics/suggest.rs:46-56` (`ZIP_END_BYTES` once per zip); test `tour_tests.rs:1021-1031`.
- doctor-crash 1 (two copies, false crash): `app/src/previous_run.rs:112-122,150-184` (`Shared(pid)`, one marker per data folder; the price is recorded for the user at the picture compare); test `previous_run/tests.rs:296`.
- doctor-crash 2 (marker can't be written): `previous_run.rs:63-72` `MarkerState::Failed`, `:204-214`, `:408-420`; tests `previous_run/tests.rs:355,375`.
- doctor-crash 3 (lowering "Crash dumps to keep" waits for next start): `previous_run.rs:277-299` `follow_dumps_kept`.
- doctor-crash tests: GLOBAL flake -> `previous_run.rs:99-102` `GLOBAL_TEST_LOCK`; at_start order test -> `previous_run/tests.rs:492` calls `at_start`; keep.rs cases (N larger, tie, locked dump) -> keep.rs tests :208, :228.
- logs B1 (rotate deletes copies before the live rename): `core/src/log_file/copies.rs:84-125` moves the log aside first, `place` leaves copies alone on failure; test copies.rs:226.
- logs B2 (Log Files window on the Qt thread): `ui/src/log_files_model.rs:3-8` and `ui/src/log_files_window.rs:332-337` run every job on `threads::start("Log files", ...)`.
- logs S1 (failed reopen ends the file log): `core/src/log.rs:170-175`, `app/src/shell/qt_log.rs:139-145` reopen when the handle is None.
- logs S2 (NotFound stops tester.log): `copies.rs:73-79` `gone_is_fine`; `input_tester/src/log.rs:117-121` ignores the rotate error.
- logs S3 (numbered_copies takes any digits): `copies.rs:46-52` `i64::from(n) <= COPIES.high`.
- logs S4 (one failed read answers defaults): `core/src/log_file/limits.rs:144-175` keeps the last good limits; test limits.rs:263.
- logs S5 (Other logs holds non-logs): `ui/src/log_files_window.rs:178-187,247-252` (`is_log_name`; a non-log is `continue`d).
- logs S7 (stale list): `log_files_window.rs:299-310` `run` classifies again and refuses rows that changed.
- logs S8 (locks held across file I/O): `core/src/trace/storage.rs:306-319` and `core/src/activity_log.rs:85-93` do the file work after the lock is let go.
- logs S6 Helper half: `app/src/log_files_host.rs:36-40` uses `gremlin_helper::cli::jobs_log()`.
- logs N2 (two is_dump rules): `log_files_window.rs:176-178` uses `gremlin_os_win::crash_dump::is_crash_dump`.
- logs test gaps T1, T2, T3: copies.rs:226 (refused rename), `previous_run/tests.rs:492` (at_start order), limits.rs:263 (failed read after a good one).
- save-worker SF1, SF2, SF5, SF6 T4, N4, N6 and save-fix2 per-finding table rows marked FIXED: still fixed in SRC (`ui/src/diagnostics_window.rs` `run_save`, `app/src/shell/diag_calls/bundle.rs:168-194`, `ui/src/backends/diagnostics/tests/save_tests.rs`).
- save-worker SF3 / save-fix2 should-fix 1 (state.txt and trace.log name the profile): `os_win/src/diagnostics.rs:935-946` `clean_text` runs `profile_line::hide_profile_name` unless `plan.profile_selected()`; applied to state.txt and every Logs text (`:1009-1014`); tests `os_win/src/diagnostics/tour_tests.rs:940-947`, `profile_line.rs:58-77`. (The lead's SF3 code item is therefore done; only the live-tracer part, A-TRC-6 below, is not.)
- trace 1 (countdown with only an unplugged ticked stick): `ui/src/backends/diagnostics.rs:105-117` `ticked_devices` keeps plugged-in sticks only; test `ui/src/backends/diagnostics/tests/trace_first.rs:391`.
- trace nit 6 (guard path in row_lookup.js): `qml/row_lookup.js:14` names `test/unit/test_row_lookup.py`.
- logs S1 of threads.md "check LOGS-FIX backs off": it does NOT back off, see A-LOG-1.
- Accepted by design, no plan: save-worker N7 / diag S252 same-second cache weakness (tested at `tour_tests.rs:515-583`, the save's check compares text); save-worker SF4 (.gmap and pictures unchecked: the user decided to keep it, 13:10); diag nit 2 (5:1 estimate guess, recorded as DIAG-CORE).

---------------------------------------------------------------------

## diag.md

### A-DIAG-1: A file that grows between the size read and the read can pass 8 MB
- Wrong now: `os_win/src/diagnostics.rs:910-915` `read_text`: `file.seek(SeekFrom::Start(size - max))` then `file.read_to_end(&mut data)` with no `take(max)`; a log that grows between `metadata` (`:906-908`) and the read is read whole to its new end.
- Spec: 01 S251 (the row says 8 MB at most) and S240. Behavior-neutral for the normal case.
- Change: `os_win/src/diagnostics.rs` `read_text` only: read through `file.take(max)` after the seek (or `take(max + slack)` when the file is under the cap, so the text kept is what the size column said). One owner: diagnostics.rs (also touched by A-DIAG-3's read; same function).
- Test: `os_win/src/diagnostics/tour_tests.rs`, `a_log_that_grew_after_the_size_read_is_still_cut_at_the_cap`: a `read_text` over a file longer than `max` whose size was given as smaller (call a split helper `read_tail(path, size, max)` made for the test) and assert the text holds at most `max` bytes plus the notice line. Fails today (`read_to_end` returns all of it), passes with `take`.
- Where: box can compile-check (os_win; core lib tests under Wine).
- Size: small. Model: Sonnet.

### A-DIAG-2: The size column hides the 8 MB cap (needs the user)
- Wrong now: `os_win/src/diagnostics/file_rows.rs:154` `row(plan, zip_name, meta.len().min(MAX_LOG_BYTES), &modified)`: a 2 GB log shows "8.0 MB" and the zip holds only its last 8 MB; nothing in the dialog says so.
- Spec: needs the user (S251 words are "the zip's real size", which is true; saying "last 8 MB only" adds text to the tree).
- Change: if approved: `FileRow` gets a `capped: bool` (file_rows.rs `FileRow`, `disk_row`), `ui/src/backends/diagnostics/preview.rs:tree_parts` passes it into `TreeFile`, `ui/src/diagnostics_window/tree.rs` shows "last 8 MB" in the Size cell. Owners: file_rows.rs (os_win), preview.rs and tree.rs (ui).
- Test: `os_win/src/diagnostics/tour_tests.rs` row of a 9 MB file has `capped == true` and a 1 KB file false; `ui/src/diagnostics_window/tree_tests.rs` the Size text says "last 8 MB". Both fail now (field does not exist).
- Where: os_win part box can check; ui/tree and QML text PC only (Qt).
- Size: small. Model: Sonnet.

### A-DIAG-3: History and module files are read whole, with no cap (needs the user)
- Wrong now: `app/src/diag_source.rs:319-330` `history_files`: `String::from_utf8_lossy(&std::fs::read(&p).ok()?)` of every `*.jsonl`; `:301-309` `module_files` the same for each `module.json`. They sit in the held plan for the dialog's life. Whether History caps its own file is unproven (the History owner was not read).
- Spec: needs the user (a cap changes what the zip holds; S212 says only "History").
- Change: first the evidence: ask the History owner (core history/) for its size cap. If none: `app/src/diag_source.rs` `history_files` and `module_files` read through the same tail rule as logs (a shared `read_tail` in os_win, from A-DIAG-1) with the "[only the last N KB of M KB]" line. One owner: diag_source.rs (app).
- Test: `app/src/diag_source/tests.rs` (or the existing diag_source test module): a 20 MB `x.jsonl` in the history folder yields at most the cap plus the note. Fails now (whole file).
- Where: PC only (app crate).
- Size: small. Model: Sonnet.

### A-DIAG-4: A chosen file that vanished leaves no word
- Wrong now: `os_win/src/diagnostics/file_rows.rs:149` `let meta = std::fs::metadata(path).ok()?;` drops a vanished row from the tree silently; at save time `pending()` just does not find a chosen name, so the zip and README lack it with no note (only an unreadable existing file gets `.not-read.txt`, `tour_tests.rs:758`).
- Spec: 01 S240 ("can't be read leaves its note"); adding a note is a new zip entry: needs the user for the wording.
- Change: `os_win/src/diagnostics.rs` `pending()` (the logs-folder listing at save time): for a chosen name no longer on disk add the same `.not-read.txt` style note ("<name> was gone when the zip was made"). Owner: diagnostics.rs (also A-DIAG-1, A-DIAG-5; same file, different functions).
- Test: `os_win/src/diagnostics/tour_tests.rs`, `a_chosen_log_removed_before_the_save_leaves_a_note`: select `logs/a.log`, delete it, save, assert the zip holds the note entry. Fails now (no entry).
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### A-DIAG-5: `files_by_part` swallows an unreadable logs folder
- Wrong now: `os_win/src/diagnostics/file_rows.rs:264-266` `std::fs::read_dir(dir).map(...).unwrap_or_default()`, while the save's `pending()` returns the error: the tree lists no log files and the check then says "the logs folder couldn't be read".
- Spec: 01 S251/S252 (list shows what the zip will hold). Behavior-neutral except the message.
- Change: `file_rows.rs` `logs_rows` returns the `io::Error`; `files_by_part` keeps it in `PartFiles.problem: Option<String>`; `ui/src/backends/diagnostics/preview.rs` `tree_parts` shows it as a row note or passes it to `Listing::failed`-style text. Owners: file_rows.rs (os_win), preview.rs (ui).
- Test: `os_win/src/diagnostics/tour_tests.rs`, `an_unreadable_logs_folder_is_told_by_the_listing`: point `plan.logs` at a path that is a file (still `is_dir` false) is not enough, so use a folder whose `read_dir` fails (a removed folder after the `is_dir` check via a plan hook, or on Windows a denied ACL); if not makeable on Wine, test the pure function `rows_from(read_dir_result)` with a given `Err`. Fails now (the error is dropped).
- Where: os_win box can check; ui text PC only.
- Size: small. Model: Sonnet.

### A-DIAG-6: Size sort ties and the doctor on every selection change
- Wrong now: `ui/src/diagnostics_window/tree.rs:412` `Column::Size => a.bytes.cmp(&b.bytes).then_with(|| by_name().reverse())`: ascending ties run Z to A, descending ties A to Z. Also `ui/src/backends/diagnostics/preview.rs:255-258` `backend.source.doctor_text(...)` runs the doctor for every selection change; its cost is unproven.
- Spec: needs the user for the tie order (display order; S251 says only "sort inside the part"). The doctor-per-change part: S252 says the check runs after a selection change; cost unproven, so measure first.
- Change: tree.rs `compare`: ties by name ascending in both directions (apply `.reverse()` to the whole order only for the primary key). For the doctor: first measure on the PC (a log line with elapsed time at preview.rs:255); only if slow, cache the doctor text per `Scope` in `Held`. Owner: tree.rs; preview.rs only if measured slow.
- Test: `ui/src/diagnostics_window/tree_tests.rs`, `equal_sizes_keep_name_order_in_both_directions`: two files of one size, sort Size ascending then descending, assert the pair is A, B both times. Fails now (Z, A on ascending).
- Where: PC only (ui; the tree rules are Qt-free so Rust tests also run on the PC build; box cannot compile ui).
- Size: small. Model: Haiku (tie rule), Sonnet (doctor cache if measured).

### A-DIAG-7: Weak or missing tests listed by diag.md
- Wrong now: `ui/src/diagnostics_window/tree_tests.rs:205-214` `the_total_is_the_zips_real_size` uses hand-set `packed` values and a hand-written `want`, so a wrong `zip_estimate`/`packed` ratio passes; no test writes a real zip and compares; no test for an empty logs folder listing, for a file over 8 MB (capped row) or for a file removed between list and save.
- Spec: 01 S251 ("the zip's real size").
- Change: tests only. `os_win/src/diagnostics/tour_tests.rs`: (a) `the_estimate_is_within_a_tenth_of_the_real_zip_for_logs_and_gmaps`: build a plan with a 2 MB log-like text and a 1 MB random `.gmap`, call `zip_estimate(&files_by_part rows)`, write the real zip with `write_entries`, assert `real <= estimate` and `estimate <= real * 1.5` (the 17:1 ratio was measured on real logs; use a repetitive log text); (b) `an_empty_logs_folder_still_lists_the_other_parts`; (c) `a_log_over_the_cap_lists_the_capped_size` (needs a sparse file of 9 MB; fine on tmp); (d) the vanished-file case is A-DIAG-4's test. Fails today only in the sense that these cases are unpinned; (a) fails if the ratio drifts.
- Where: box can compile-check (os_win tests under Wine).
- Size: small. Model: Sonnet.

---------------------------------------------------------------------

## doctor-crash.md

### A-DC-1: The dump named in the previous-run line may be an older crash's (needs the user)
- Wrong now: `app/src/previous_run.rs:437-440` `let dump = files_matching(logs, is_crash_dump).into_iter().next().map(|f| f.file);` has no time test, while the crash line below it is limited to `since`.
- Spec: needs the user: 01 S233 says "the newest crash dump", so naming only a dump newer than the marker's start changes the statement.
- Change: if approved: `unclean` keeps the dump only when its `FileInfo.time >= last_start` (both ISO local), else `dump: None` and the text says "none since then" (`check_result_for` already prints "none"). Owner: previous_run.rs. OVERLAP: the lead edits previous_run.rs:221-222 and :400 area (the Last run double); this edit is at :437.
- Test: `app/src/previous_run/tests.rs`: the existing test `a_left_marker_gives_not_clean_with_the_newest_dump_and_the_crash_line` (line 47) has dumps older than the start by design and locks the old behavior in; change it to give one old dump and one new dump and add `an_older_dump_is_not_named_for_this_crash`: marker start today, only a dump from last week, assert `dump == None`. Fails now (names the old dump).
- Where: PC only (app crate).
- Size: small. Model: Sonnet.

### A-DC-2: Two probe-file writers in the doctor, and the logs folder is tested twice
- Wrong now: `app/src/doctor_checks/folders.rs:146-158` `can_write` (`.gremlin-doctor-write-check-<pid>-<n>.tmp`) and `app/src/doctor_checks/access.rs:64-79` `folder_writable` (`.doctor-write-test-<pid>-<n>`): the same job twice; `folders.rs:109-117` `written_lines` loops `folders.kinds()` which includes `"logs"` (core/src/data_folder.rs:337) and `access.rs:121` `evaluate` tests `facts.logs` again, so an unwritable logs folder gives two Problems (S237: one line per fact). A failed `remove_file` is reported as "can't be written" (`folders.rs:156-157`, `access.rs:78`) although writing worked. Nothing sweeps a probe a crash left.
- Spec: 01 S237 ("one line for that fact").
- Change: keep ONE function: `folder_writable` in `app/src/doctor_checks/access.rs` (add "does not exist" first, a `PROBE_PREFIX` constant, and a result type `Writable::{Yes, YesButProbeLeft(String), No(String)}`); `folders.rs` `written_lines` calls it, skips the `"logs"` kind (access owns it), and a left-over probe is a Warning "a test file is left in the folder" not a Problem. Add a start-of-check sweep of files starting with `PROBE_PREFIX` (old pids only: not the current pid). Owners: access.rs (writes the function), folders.rs (calls it). Delete `can_write` and keep the folders tests' `PROBE_PREFIX` test (folders/tests.rs:116) pointing at the shared constant.
- Test: `app/src/doctor_checks/access/tests.rs`: `the_probe_leaves_nothing_behind` (like folders/tests.rs:116, for the shared prefix) and `a_probe_that_cannot_be_removed_is_a_warning_not_a_write_failure` (make the probe a read-only file in a folder on Wine/Windows, or take the pure mapping `classify(create, remove)` as a function and test it with given results); `app/src/doctor_checks/folders/tests.rs`: `the_logs_folder_is_told_once`: a data folder whose logs path is unwritable gives exactly one Problem across the whole doctor. Fails now (two Problems, "can't be written" for a removal failure).
- Where: PC only (app).
- Size: medium. Model: Sonnet.

### A-DC-3: The doctor lines show raw ids (area, and two check names)
- Wrong now: `core/src/doctor.rs:165-171` `shown_area` fixes only `"previous-run"`; `app/src/doctor_checks/settings_switch.rs:13` `AREA = "log-when-not-responding"` still prints `log-when-not-responding · Log When Not Responding`. `app/src/doctor_checks/access.rs:161` `name: "folders-writable"` and `:173` `name: "administrator"` are the names `run_one` (core/src/doctor.rs:174-185) shows for a panicked check.
- Spec: 01 S236 ("named by what it looks at"); 02 S151 for words.
- Change: `core/src/doctor.rs` `shown_area`: print only the check name for every area (the area stays in the JSON); or if the user wants the area kept, map `log-when-not-responding` to "Log When Not Responding" (once). `access.rs:161,173` names become "Logs folder writing" and "Administrator rights". The test in `app/src/doctor_checks/tests.rs:30-43` keeps asserting the raw area ids. Owners: core/src/doctor.rs; access.rs (also A-DC-2 edits this file: same owner, do both in one change).
- Test: `core/src/doctor.rs` tests `the_report_line_shows_the_check_name_not_the_area_id`: a Report with area "log-when-not-responding" prints no hyphenated id; and `app/src/doctor_checks/access/tests.rs`: the two `DoctorCheck.name` values contain a space. Fails now.
- Where: core part box can compile-check (core lib tests under Wine); access.rs part PC only.
- Size: small. Model: Haiku.

### A-DC-4: Smaller doctor text defects
- Wrong now: (a) `app/src/previous_run.rs:400` `"crash.list names the dumps and lines; send the dump only by choice."`: `crash.list` is a command name shown to people. (b) `app/src/doctor_checks/logs.rs:22` `const SOURCE: &str = "system.log (and system.log.1) since this start";` but the check reads every copy; `:189` `format!("{more} more different errors since this start.")` has no singular (`core` has `plural`); `:167` shows `HH:MM:SS` only (`last.get(11..)`), so an error from an earlier day shows no date. (c) `app/src/doctor_checks/versions.rs:62-66` `four_numbers`: `.filter_map(|p| p.trim().parse().ok())` drops a part like `7-rc1`, so `2.0.7-rc1` becomes `2.0.0.0`; whether `version.json` can hold a suffix is unproven.
- Spec: 01 S236/S237 (names and wording); 02 S151 for words.
- Change: (a) rewrite the fix text with plain words ("Save Diagnostics lists the crash dumps and lines; send a dump only if you choose to."). previous_run.rs: OVERLAP with the lead's Last run edit and A-DC-1/A-DC-5. (b) logs.rs: SOURCE "system.log and its older copies since this start", singular via `gremlin_core::...plural`, date when not today. (c) versions.rs: take the leading digits of each part (`7-rc1` -> 7); only if `version.json` can carry a suffix (ask the user or read RELEASING.md); otherwise leave. Owners: previous_run.rs, doctor_checks/logs.rs, doctor_checks/versions.rs, one file each.
- Test: `app/src/doctor_checks/logs/tests.rs`: `one_more_error_reads_in_the_singular` (asserts "1 more different error since"); `app/src/doctor_checks/versions/tests.rs`: `a_suffixed_version_is_still_compared_by_its_numbers`; `app/src/previous_run/tests.rs`: the fix text names no command (`!fix.contains("crash.list")`). Each fails now.
- Where: PC only (app).
- Size: small. Model: Haiku.

### A-DC-5: An unreadable marker is read as "clean" without a word
- Wrong now: `app/src/previous_run.rs:188` `Err(_) => stale = true,` after `fs::read_to_string(&path)`: a marker that exists but can't be read (sharing violation, permission) leaves `previous` clean and logs nothing; only NotFound should mean clean.
- Spec: 01 S233. Behavior: now says "clean" for an unknown state; change to a log line (Warning) at least, and "not known" in the doctor line: needs the user for the second half.
- Change: `previous_run.rs` `start_checking`: log `Could not read the previous-run marker: {error}` (Warning, system target) in that arm; optionally a `MarkerState::Unreadable` text on the doctor line (user decides). OVERLAP: previous_run.rs (A-DC-1, A-DC-4a, lead).
- Test: `app/src/previous_run/tests.rs`: `a_marker_that_cannot_be_read_is_logged` (make the marker a directory so `read_to_string` fails with a non-NotFound error; assert the Warning line and that the new marker still gets written). Fails now (no line).
- Where: PC only (app).
- Size: small. Model: Sonnet.

### A-DC-6: `is_inside` does not resolve junctions, links or short names (unproven)
- Wrong now: `app/src/doctor_checks/folders.rs:58-60` `comparable(path).starts_with(comparable(home))` over lowercase text from `std::path::absolute`; a data folder reached through a junction would be a false Problem "outside the data folder". UNPROVEN on Windows.
- Spec: 01 S236.
- Change: needs a Windows check first (PC). If confirmed: `folders.rs` `comparable` uses `std::fs::canonicalize` when the path exists, falling back to `absolute`. Owner: folders.rs (also A-DC-2: same file).
- Test: `app/src/doctor_checks/folders/tests.rs`, `a_folder_reached_through_a_link_is_inside` (Windows junction made with `mklink /J` in the test; skip is NOT allowed per the lessons file: make it `#[cfg(windows)]` and run on the PC). Fails now only if the junction case is real.
- Where: PC only.
- Size: small. Model: Sonnet.

### A-DC-7: The administrator line says Ok when the answer could not be read (needs the user)
- Wrong now: `app/src/doctor_checks/access.rs:125-142` `elevated_row`: `None => ("Whether the program runs as administrator could not be read.", "")` with `Outcome::Ok`.
- Spec: needs the user (S237 asks only for the fact; a Warning on an unknown shows an extra yellow line).
- Change: if approved: `elevated_row` returns `Outcome::Warning` for `None`. Owner: access.rs (A-DC-2, A-DC-3 same file).
- Test: `app/src/doctor_checks/access/tests.rs`: `an_unknown_administrator_answer_is_a_warning`. Fails now (Ok).
- Where: PC only.
- Size: small. Model: Haiku.

### A-DC-8: doctor test weaknesses
- Wrong now: `app/src/doctor_checks/tests.rs:30-43` lists areas only, so it passes with every check doing nothing; the "Last run" test at `:49-70` asserts `check` only, not the id.
- Spec: none (test quality).
- Change: tests only. `register_all` test also runs `doctor.run("folders")` and `doctor.run("access")` on the temp folder and asserts at least one `Ok` line each; the Last run test also asserts `.area == "previous-run"` stays the JSON id. Owner: doctor_checks/tests.rs.
- Test: itself; it fails if a check stops returning lines.
- Where: PC only.
- Size: small. Model: Haiku.

---------------------------------------------------------------------

## logs.md

### A-LOG-1: `rotate` is retried on every line while a rename is refused (the S1 back-off)
- Wrong now: the callers retry at each line: `core/src/log_file.rs:104` (`let _ = rotate(&self.path, limits.copies);`), `core/src/log.rs:181` (`let _ = log_file::rotate(path, limits.copies);`), `app/src/shell/qt_log.rs:155` (`let _ = log_file::rotate(&self.path, limits.copies);`), `input_tester/src/log.rs:117`. With the live rename refused, each line does close, a `read_dir`, a rename of the log aside (refused), a reopen; at Debug level that is hundreds a second on the logging thread (may be the GUI thread).
- Spec: 01 S249 (rotation by size); the retry rule is not stated. Behavior changes only in the failure path.
- Change: new small type in `core/src/log_file/backoff.rs` (one owner): `RotateRetry { failed_at: Option<Instant> }` with `fn may_try(&self, now: Instant) -> bool` (true when no failure or 5 s have passed) and `fn failed(&mut self, now)`, `fn done(&mut self)`; `Instant` passed in so a test needs no timer. Each of the four writers keeps one `RotateRetry` beside its file handle and calls it around `rotate`. Files: core/log_file/backoff.rs (new), core/log_file.rs, core/log.rs (core crate); app/src/shell/qt_log.rs (app); input_tester/src/log.rs (input_tester). One owner per file; none overlaps another item of mine.
- Test: `core/src/log_file/backoff.rs` tests: `a_refused_rotation_is_not_tried_again_for_five_seconds` (failed at t, may_try(t+4s) false, may_try(t+5s) true, `done` clears) and `core/src/log_file.rs` `a_refused_rotation_is_tried_once_not_per_line` (make the `.rotating` aside name a directory so the rename is refused; emit 50 lines; count attempts through a counter in the test double: 1, not 50). Fails now (50).
- Where: core part box can compile-check; qt_log.rs PC only (app); input_tester PC only.
- Size: medium. Model: Opus (the log writers are called from every thread; lock order matters).

### A-LOG-2: Four config locks and a logged error per log line
- Wrong now: `core/src/log_file/limits.rs:79-90` `Setting::read`: `config.exists(...)` then `config.value(...)` (two locks) for each of two settings at every line (four locks per line); a `load_now` between them can make `value` log an error inside a log write (`core/src/config/access.rs:75-83` makes and logs the error).
- Spec: none (internal); behavior-neutral.
- Change: `core/src/config/access.rs`: add `pub fn value_if_exists(&self, section, group, name) -> Option<Value>` (one `lock(&self.inner).data.get(&key).map(f)`); `limits.rs:79-90` `Setting::read` uses it. Owners: access.rs (Config), limits.rs.
- Test: `core/src/config/tests` (or `limits.rs` tests): `reading_a_missing_log_setting_logs_nothing` (capture log lines, `Setting::read` on an empty config returns the default and logs nothing) and `value_if_exists_takes_one_lock` (unit: returns None for a missing key without logging). Fails now (does not compile / two takes).
- Where: box can compile-check (core; core lib tests under Wine).
- Size: small. Model: Sonnet.

### A-LOG-3: Delete tests that count `Confirm.ask(` only (N5)
- Wrong now: `test/unit/test_debug_menu_log_files.py:66` `assert window.count("Confirm.ask(") == 2` passes if `_files.clearAll()` were wired straight to a button.
- Spec: 01 S250 (clear only after the question).
- Change: test only: assert `clearAll(`, `clearSelected(`, `emptyLog(` each occur once in `qml/WindowLogFiles.qml` and each inside an `onAccept: function()` body (parse the brace span after `onAccept`).
- Test: the strengthened assertion; add a second case on a doctored copy of the QML text (string replace to call `clearAll()` from `onClicked`) that must fail the check. Fails today only on that doctored text (the old assert would pass it).
- Where: PC only (python/QML tests).
- Size: small. Model: Haiku.

### A-LOG-4: Tester log and the Log Files window look in different folders (needs the user)
- Wrong now: `app/src/shell/program/screens.rs:161` `data_folder: &self.user_folder` is what the tester is given (so `input_tester/src/log.rs:34-36` writes `<profile>\Gremlin Platforms\tester\tester.log`), while `app/src/log_files_host.rs:110` `tester_dir: Some(crate::diag_source::tester_dir(&data_dir))` and `app/src/shell/program/install.rs:130` look in `<data folder>\tester` as 02 S116 says. With a moved data folder the window shows an empty Input Tester group.
- Spec: the code differs from 02 S116 (lead's "After the checkpoint, gap fix"); the fix would change where tester.log is written: needs the user.
- Change: if approved: give the tester a data folder (new `--gremlin-data-dir`) separate from the settings folder: `app/src/tester_wiring.rs` `TesterInputs`, `input_tester/src/log.rs` (`log_path(data)` and `settings_of` stays the profile folder) and the argument parsing in input_tester. Alternative: look in `<user folder>\tester` in the two readers (log_files_host.rs, install.rs) and change S116's words. The user picks.
- Test: `app/src/tester_wiring/tests.rs`: with a moved data folder the tester's log path is under it; `app/src/log_files_host/tests.rs`: `the_tester_group_finds_the_testers_log`. Fails now.
- Where: PC only (app, input_tester).
- Size: medium. Model: Opus (two programs, argument contract).

### A-LOG-5: Hand-made `-before-` files start selected in Log Files, and the first start deletes extra crash dumps (needs the user)
- Wrong now: (a) `ui/src/log_files_window.rs:244` `|| (file.name.to_lowercase().contains("-before-") && is_log_name(&file.name))` puts a hand-made backup log in Older logs; the opening selection includes the group, though S250 says only "the older copies". (b) `os_win/src/crash_dump/keep.rs:70-76` `remove_file` on the first start after the update removes dumps beyond 5 with no notice (logged at Info in system.log by `previous_run.rs:253-259`).
- Spec: needs the user for both (S250 reading; an upgrade notice).
- Change: if approved: (a) drop the `-before-` clause from `classify` so those files fall into Other logs (not preselected), or keep them Older but unselected at open; (b) one record line (Info) already exists; a one-time notice would be a new message: user decides. Owner: log_files_window.rs.
- Test: `ui/src/log_files_window/tests.rs`: `a_hand_made_before_copy_is_not_selected_at_open`. Fails now (selected).
- Where: PC only (ui).
- Size: small. Model: Haiku.

---------------------------------------------------------------------

## trace.md

### A-TRC-1: trace.log rotation destroys trace.log.1 and retries on every line
- Wrong now: `core/src/trace/state.rs:191-199`: `state.file = None; let older = older_path(&state.path); let _ = std::fs::remove_file(&older); let _ = std::fs::rename(&state.path, &older); if let Ok((file, size)) = open_append(&state.path) {...}`. When the rename is refused (another program holds trace.log), the older copy is already gone, nothing was rotated, `open_append` reopens the big file and the next line repeats all three calls under the tracer lock.
- Spec: 01 S248/S149 (one older copy of trace.log; TRACE-COPIES-OPEN is open).
- Change: `core/src/trace/state.rs` `write_file`: rename trace.log to `trace.log.rotating` first (error: keep going with the file as it is, remember `failed_at`), then replace `trace.log.1`, then move aside to `.1`; reuse `RotateRetry` from A-LOG-1 so a failure is retried after 5 s, not per line. If A-LOG-1 is not done first, a local `retry_after: Option<Instant>` in the same struct. Better: call `log_file::rotate(&path, 1)` (the shared function, already safe) instead of its own code; that also gives trace.log the numbered-copies rule. Whether trace.log should keep more than one copy is the open question TRACE-COPIES-OPEN: needs the user for more than one copy; one copy keeps today's behavior. Owner: state.rs (core).
- Test: `core/src/trace/tests.rs`: `a_refused_trace_rotation_keeps_the_older_copy`: trace.log over max, make `trace.log.rotating` a directory so the rename is refused, write lines, assert `trace.log.1` is still there and the rotation was tried once. Fails now (`.1` removed, tried per line).
- Where: box can compile-check (core; core lib tests under Wine).
- Size: small (using `log_file::rotate`), medium with the back-off. Model: Opus (tracer lock).

### A-TRC-2: A bad saved text stops the whole settings read, and the next change writes defaults over the unread rows (needs the user)
- Wrong now: `core/src/trace/storage.rs:84-96` `'read: { ... if !valid(&ticks) { log::error!(...); break 'read; } ... if !valid(&oos) { ...; break 'read; }`, then `persist` (`:180-248`) writes all 11 settings from memory: hidhide, Memory, Qt categories, rows are still the defaults and get written over the saved ones. The log line does not say which setting. The test `core/src/trace/tests.rs:921-945` pins it as intended.
- Spec: needs the user (the test pins today's behavior; a decision).
- Change: if approved: read each setting on its own (a bad one is skipped and logged by name: `Could not read the trace selections: <setting name>`); a setting that failed to read is not written by `persist` until the user changes it (keep a `bad: BTreeSet<&str>` in the state). Owner: storage.rs (core). Update test :921-945.
- Test: `core/src/trace/tests.rs`: `a_bad_out_of_step_text_does_not_cost_the_other_saved_rows` (bad `out-of-step`, saved hidhide + Memory; after `attach_config` hidhide and Memory are ticked; after a click `persist` does not overwrite the bad text but keeps the others). Fails now (the old test asserts the opposite).
- Where: box can compile-check.
- Size: medium. Model: Sonnet.

### A-TRC-3: The folded State block breaks when another line lands inside it
- Wrong now: `core/src/trace/control.rs:193-210` `write_section_lines`: `s.add(EVENT, STATE, &format!("State ({reason})"), ...)` in one lock hold, then a new `let mut s = self.state();` per section (`:204`), so a RAW/Window/Timing line can land between sections; `ui/src/trace_window/fold.rs:54` `if next.1 != STATE || starts_block(next) { break; }` then ends the block early: the folded line reads "State (11 lines)" and the rest show unfolded. `fold.rs:29-31` `block_id` is the first line's `HH:MM:SS.mmm` only, so two blocks with the same stamp open together.
- Spec: 01 S146-S150 (one State block); T11.
- Change: `control.rs` `write_section_lines`: collect every section's lines first (providers stay lock-free), then add the header and all lines in ONE `self.state()` hold. `fold.rs`: no change needed once contiguous; also make `block_id` include the line's index or date (follow-up, small): `fn block_id(time, ordinal)` is a separate change in fold.rs/trace_window.rs (UI crate). Owners: control.rs (core), fold.rs (ui).
- Test: `core/src/trace/tests.rs`: `the_state_block_is_contiguous`: register two providers; the first writes a RAW line through the tracer from inside the second provider's call (provider hook); assert the ring's State lines are adjacent. Fails now (a RAW line sits between). `ui/src/trace_window/tests/fold.rs`: `two_blocks_with_one_stamp_open_one_at_a_time`.
- Where: control.rs part box can compile-check; fold.rs/ui PC only.
- Size: small (core), small (ui). Model: Opus (lock design) for control.rs, Haiku for the ui id.

### A-TRC-4: Blocking file work on the window's thread and under the tracer lock
- Wrong now: (a) `qml/LiveLogTrace.qml:99-105` polls `view.refresh()` every 250 ms; `ui/src/trace_window.rs:605-641` `env.file_size()`, `env.older_is_file()`, `env.main_is_file()`, `env.older_size()` are up to four `stat` calls per tick on the Qt thread (`ui/src/backends/trace.rs:126-141`). (b) `app/src/trace_targets/tree.rs:59` `let found = read(&joined);` reads device-history.log and the Device Library on the thread that builds the list (the module comment at :23-26 says the window's). (c) `core/src/trace/state.rs:171-206` `write_file` does `write_all` (and the rotation calls) while the tracer's one Mutex is held, and `max_mb()` (`state.rs:161-169`) takes the settings lock twice per line with the tracer lock held.
- Spec: program rule (nothing slow on the window's thread, bounded waits); T-S4 in the lead's list "After LOGS-FIX and TRACE-FIX3" (Trace device tree reads on the window thread). (c) is a design change: needs the user.
- Change: (a) `core/src/trace/state.rs` keeps `main_size`/`older_size` (it knows `state.size`; update them where it opens and rotates) and exposes `Tracer::file_sizes()`; `ui/src/backends/trace.rs` `file_size`/`older_size` return those numbers and `main_is_file`/`older_is_file` derive from them; no file call on the Qt thread. (b) `app/src/trace_targets/tree.rs` `LastSeen::of` returns the held times at once and starts the read on a worker (`gremlin_core::threads::start("Trace last seen")`) when a device joins, then raises the list-changed hook; "unknown" shows meanwhile. (c) only after the user decides: queue lines in `add` and drain on a worker; `max_mb` read once per drain. Owners: state.rs (core), ui/src/backends/trace.rs, app/src/trace_targets/tree.rs. (a) and (b) are separate files, no overlap; (c) touches state.rs (also A-TRC-1).
- Test: (a) `core/src/trace/tests.rs`: `the_tab_reads_the_file_sizes_from_the_tracer`: write lines, assert `file_sizes()` equals the file's length with no `std::fs` call in the reader (the reader is a function over `&Tracer` only); `ui/src/trace_window/tests.rs`: the fake env counts calls; `refresh` makes none to a `stat`-style method (rename the trait methods to `file_state()`). (b) `app/src/trace_targets/tree/tests.rs`: `a_joining_device_does_not_read_on_the_building_thread` (the `read` closure records its thread id; assert it is not the caller's). Each fails now.
- Where: (a) core part box can check; ui/backends and app parts PC only.
- Size: medium. Model: Opus (threads).

### A-TRC-5: With a full ring the tab resets its list on every refresh and never asks to follow (unproven on screen)
- Wrong now: `ui/src/trace_window.rs:315-327` `TraceLines::show`: `if rows.len() >= old && rows[..old] == self.rows[..]` fails once the 5000-line ring pops its front, so each refresh with news pushes `ModelOp::Reset`; `:593` `if count > before { self.events.push(Event::LinesAdded) }`: with a full ring `count == before`, so the QML `onLinesAdded` follow never runs.
- Spec: 01 S146 (the tab follows the newest line). Visible fix; behavior-neutral by intent.
- Change: `ui/src/trace_window.rs`: track the ring's running number (`Tracer::added()`; if it does not exist, add `pub fn added(&self) -> u64` in core/src/trace/lines.rs) and when the ring moved by k and the view is unfiltered, emit `Remove` of the first k rows and `Insert` at the end, plus `LinesAdded`; a filtered or folded view keeps the compare. Owners: trace_window.rs (ui), core/src/trace/lines.rs (core; one small accessor).
- Test: `ui/src/trace_window/tests/` `a_full_ring_shifts_instead_of_resetting`: a fake env whose ring is full and moves by 2 lines; assert ops are Remove+Insert, no Reset, and `LinesAdded` fires. Fails now (Reset, no event).
- Where: PC only (ui); the accessor is box-checkable.
- Size: medium. Model: Opus.

### A-TRC-6: trace.log still names the open profile when The open profile is not selected? (closed for the zip, open for the live tracer text)
- Wrong now: not open for the zip (see Closed: `os_win/src/diagnostics.rs:935-946`). Left: the trace file on disk still holds `Profile: Hornet.xml, running` (it must; that is the user's own file, `app/src/trace_program.rs:59-63`). No change planned; this item is here so the lead can tick "SF3 trace.log covered": the zip copy is scrubbed by `clean_text`, tests `tour_tests.rs:940-947`. No work.
- Spec: 01 S254 5 a.
- Change: none.
- Test: none new.
- Where: n/a.
- Size: none.

### A-TRC-7: Smaller trace items
- Wrong now: (a) `core/src/trace/state.rs:55-69` writes a `--- date ---` line only when the day moves, and `clear_file` (`storage.rs:301-327`) and the rotation (`state.rs:191-199`) do not reset `last_date`: after Clear Log (T28) or a rotation the file starts with a line and no date. (b) `ui/src/diagnostics_window/choice.rs:83-85` `TraceRun::restore` calls `tick_device(&id, false)` = `Tracer::set_device(.., false)` = `s.ticks.remove(&device)` (`core/src/trace/switches.rs:37-47`), which also removes single controls ticked on the Trace tab during the countdown; the countdown's temporary ticks are saved at once (`persist`). (c) `core/src/trace/state.rs:305-307` `if pending.is_none() && self.osc_pending.len() >= MAX_KEYS { return None; }` drops a new OSC key's line when the table is full, though the OSC doc says blocked lines are never capped. (d) `qml/LiveLogTraceList.qml:131,180` `objectName: "traceRow_" + rowKind + "_" + rowText` and `"traceTick_" + _row.rowKind + "_" + _row.rowText` are not unique for two sticks (every stick's `traceTick_oos_Out-of-step check`). (e) `ui/src/trace_window/tests.rs:460-470` the fake `clear_file` sets `older = None`, opposite of S149 (5) (the real one keeps trace.log.1). (f) `core/src/trace/tests.rs:1188-1207` `no_setter_is_written_without_the_change_hook` passes if the text "run_hooks" appears anywhere in the body, comments included, and does not scan `clear_file`/`clear_view`. (g) `ui/src/trace_window/tree.rs:230` `i32::from(n > 0)` for an unplugged device with single ticks and no `all` gives check 1, and the QML sends `checked: check !== 2` (`LiveLogTraceList.qml:184-185`), so the first click turns "all" ON; a second click clears (unproven on screen). (h) `core/src/trace/rows.rs:77-79` `Row::bit` is `1 << self as u8` in an `AtomicU8` with no compile-time check for a ninth row.
- Spec: (a) needs the user (log format). (b) needs the user (restore behavior). (c) 01 S146-S150 OSC rate text; (d), (e), (f) test and naming only; (g) needs the user (click rule); (h) none.
- Change: (a) `last_date = None` in `clear_file` and on rotation. (b) `TraceRun` remembers the exact ticks it added (`added: Vec<(id, was_all)>`) and `restore` clears only the `all` flag it set: new `Tracer::set_device_all(key, false)` in switches.rs. (c) count the dropped OSC lines in a counter and write one "N OSC lines not shown (table full)" line when the table has room; or raise `MAX_KEYS` for OSC; user decides which. (d) add the row key to both objectNames (`"traceRow_" + rowKey`), update `test/parity_ui/test_trace_tab.py:198-209` to use them. (e) `st.older` keeps its value in the fake. (f) the test scans for `self.run_hooks()` calls with comments stripped, and adds `clear_file`/`clear_view` to its list. (g) user decides: first click on an unplugged partial device clears. (h) `const _: () = assert!(Row::ALL.len() <= 8);` in rows.rs. Owners: state.rs and storage.rs (core; OVERLAP with A-TRC-1 and A-TRC-2 on those files: do (a) and (c) in the same change as the owner of each file), switches.rs (core), choice.rs (ui, OVERLAP none), LiveLogTraceList.qml and test_trace_tab.py (PC), ui/src/trace_window/tests.rs and tree.rs, rows.rs.
- Test: (a) `core/src/trace/tests.rs` `a_cleared_trace_file_starts_with_the_date_again`; (b) `ui/src/diagnostics_window/choice_tests.rs` `a_countdown_restore_keeps_single_controls_ticked_on_the_tab`; (c) core `a_full_osc_table_still_counts_the_new_key`; (d) `test/parity_ui/test_trace_tab.py` `two_sticks_have_two_out_of_step_names`; (e) fixes a fake only; (f) `no_setter...` doctored-source case that must fail; (g) `ui/src/trace_window/tests/` the click rule; (h) compile-time. Each (a)-(d), (f), (g) fails on today's code.
- Where: (a), (b-core part), (c), (f), (h) box can compile-check; choice.rs, QML, python, ui tests, (e), (g) PC only.
- Size: small each, medium all together. Model: Sonnet (Haiku for (d), (e), (h)).

---------------------------------------------------------------------

## save-worker.md / save-fix2.md (should-fix and nits not already closed or owned by the lead)

### A-SAVE-1: The Save worker's Running-now-last order is pinned for five parts only
- Wrong now: `ui/src/backends/diagnostics/tests/checked_save.rs:236-264` asserts only `module_files`, `device_exports`, `history_files`, `windows_errors`, `window_screenshots` come before `running_now`; a read added after it (e.g. `doctor_text`, `snapshot_text`) passes. The bundle test `ui/src/backends/diagnostics/tests/save_tests.rs:136-147` checks `contains` only.
- Spec: 01 S213, S254 (Running now is read last, tracing goes back after it).
- Change: tests only: in both tests assert `asked.last() == Some(&"running_now")` (the gather's last read). Owner: checked_save.rs and save_tests.rs (ui tests; these two files are not in the lead's SAVE-FIX4 list of two weak tests as named; if the lead's two weak tests are these files, merge).
- Test: the two assertions; a doctored backend whose `doctor_text` is asked after `running_now` must fail them. Fails today (the five-part check accepts it).
- Where: PC only (ui).
- Size: small. Model: Haiku.

### A-SAVE-2: support.bundle's gather failure logs no reason, and the app's failed-collect test misses the real failure
- Wrong now: `ui/src/backends/diagnostics.rs:148-155` `plan_or_log`: `Err(_) => { log::error!("Diagnostics: collect failed"); None }` drops the reason (the dialog's `save.rs:155` logs it). `app/src/shell/diag_calls/tests.rs:745-759` `NoFacts` returns `None` from both `collect` and `gather_bundle`, so no test has `collect` Some and `gather_bundle` None (the real failure: the clock) and checks it stops before `create_dir_all` (`bundle.rs:126`).
- Spec: 13 S93 (the failure text is the same as before; an extra WARN line is a log line only).
- Change: `plan_or_log` takes the error and logs `Diagnostics: collect failed: {why}`; the existing parity expectations only list lines that must be present (save-fix2 nit 5 says an extra line should pass: verify on the PC). Owner: ui/src/backends/diagnostics.rs. Test owner: app diag_calls tests.
- Test: `app/src/shell/diag_calls/tests.rs`: `a_bundle_whose_gather_fails_makes_no_folder` (`collect` Some, `gather_bundle` None; assert the call fails with "collecting the facts failed" and the output folder was not created); `ui/src/backends/diagnostics/tests/save_tests.rs`: `the_bundle_failure_line_gives_the_reason`. Fails now (no folder check, no reason).
- Where: PC only (ui, app).
- Size: small. Model: Sonnet.

### A-SAVE-3: A panic in the save shows the write-failure wording (needs the user)
- Wrong now: `ui/src/diagnostics_window.rs:263-267` `failed()` = `backend.failure_text(dest)` = "... couldn't be written to <folder>: the zip couldn't be written there." (`os_win/src/diagnostics.rs:1258-1272`), though the folder was fine and a part's read panicked.
- Spec: needs the user (wording).
- Change: if approved: a second text "The zip couldn't be made (see the log)." used only by the panic guard in `run_save`; `failure_text` stays for a write failure. Owner: diagnostics_window.rs (ui).
- Test: `ui/src/backends/diagnostics/tests/save_tests.rs` (panic test, line 222-303) asserts the line says "see the log" and not "written there". Fails now.
- Where: PC only.
- Size: small. Model: Haiku.

### A-SAVE-4: Window pictures do file I/O on the window's thread
- Wrong now: `app/src/diag_source.rs:358` `crate::shell::window_calls::hop(&QtMainThread, SHOTS_LIMIT, move || grab_windows(&dir))` and `:148` `grab_windows`: per window a PNG encode, write, read and delete on Qt's thread, held up to the 20 s limit. Only with the pictures part ticked.
- Spec: 01 S213/S251 accept it; moving it is behavior-neutral for the zip. Needs the user only if the user wants it done now (it is a nit in save-worker N3).
- Change: grab each window to an in-memory image on the window's thread (`hop` returns `Vec<(title, QImage bytes)>`), encode and write on the worker. Owner: app/src/diag_source.rs (and the C++ shim only if the grab API returns a file; check `ui_shim`).
- Test: `app/src/diag_source/tests.rs`: `the_pictures_are_encoded_off_the_window_thread` (the encode function records its thread id; the hop closure returns raw data). Fails now (encode inside the hop).
- Where: PC only (app, Qt).
- Size: medium. Model: Opus.

### A-SAVE-5: Tracing stays on through the whole gather (needs the user)
- Wrong now: `ui/src/backends/diagnostics/save.rs` `save::save`: `read()` (which drops the `TraceHold`) comes after `gather()`, so the trace records the save's own reads (pictures hop up to 20 s, about 36 s of bounded hops in all).
- Spec: matches 01 S213/S254 ("tracing stays as it set it until Running now is read"). Needs the user only if the lead wants the hold to end sooner; no change proposed.
- Change: none.
- Test: none.
- Where: n/a.
- Size: none.

### A-SAVE-6: save-worker N8 test details
- Wrong now: `tests.rs:456` (T2) repeats the same assertions on `gathered()`; T6 `tests.rs:680` and T5 pass on old code (guards); T3 `tests.rs:1246` covers only a Disk text that grows, not a Text source or a vanishing file; `app/src/shell/diag_calls/bundle/tests.rs:131` and `threads/tests.rs:110` use `Box::leak(Box::new(Registry::new()))`; `app/src/diag_source/running/tests.rs:236` asserts an exact string that depends on no other test calling `set_backend_owner`; `app/src/shell/program_screens/tests.rs:178` repeats the line above it.
- Spec: none (test quality).
- Change: tests only, one pass: T3 gets a Text-source case and a vanished-file case (the zip holds the checked text / the note from A-DIAG-4); the leaks become a `static` or a `OnceLock<Registry>`; the exact-string test takes the owner it needs itself; remove the repeated line. Owner: each test file. Do after A-DIAG-4 for the vanished-file case.
- Test: the tests themselves; T3's new cases fail on a save that re-reads.
- Where: PC only (ui, app).
- Size: small. Model: Haiku (leaks, duplicate line), Sonnet (T3).

---------------------------------------------------------------------

## Table

| ID | files | PC/box | size | model |
|---|---|---|---|---|
| A-DIAG-1 | os_win diagnostics.rs (read_text) | box | small | Sonnet |
| A-DIAG-2 (needs the user) | os_win file_rows.rs; ui preview.rs, tree.rs | os_win box, ui PC | small | Sonnet |
| A-DIAG-3 (needs the user) | app diag_source.rs | PC | small | Sonnet |
| A-DIAG-4 | os_win diagnostics.rs (pending) | box | small | Sonnet |
| A-DIAG-5 | os_win file_rows.rs; ui preview.rs | os_win box, ui PC | small | Sonnet |
| A-DIAG-6 (tie order needs the user) | ui tree.rs; preview.rs if measured | PC | small | Haiku/Sonnet |
| A-DIAG-7 | os_win tour_tests.rs; ui tree_tests.rs | box | small | Sonnet |
| A-DC-1 (needs the user) | app previous_run.rs and tests | PC | small | Sonnet |
| A-DC-2 | app doctor_checks/access.rs, folders.rs, tests | PC | medium | Sonnet |
| A-DC-3 | core doctor.rs; app access.rs | core box, access PC | small | Haiku |
| A-DC-4 | app previous_run.rs, doctor_checks/logs.rs, versions.rs | PC | small | Haiku |
| A-DC-5 (second half needs the user) | app previous_run.rs | PC | small | Sonnet |
| A-DC-6 (unproven) | app doctor_checks/folders.rs | PC | small | Sonnet |
| A-DC-7 (needs the user) | app doctor_checks/access.rs | PC | small | Haiku |
| A-DC-8 | app doctor_checks/tests.rs | PC | small | Haiku |
| A-LOG-1 | core log_file/backoff.rs (new), log_file.rs, log.rs; app qt_log.rs; input_tester log.rs | core box, others PC | medium | Opus |
| A-LOG-2 | core config/access.rs, log_file/limits.rs | box | small | Sonnet |
| A-LOG-3 | test/unit/test_debug_menu_log_files.py | PC | small | Haiku |
| A-LOG-4 (needs the user) | app screens.rs, tester_wiring.rs, log_files_host.rs, install.rs; input_tester log.rs | PC | medium | Opus |
| A-LOG-5 (needs the user) | ui log_files_window.rs | PC | small | Haiku |
| A-TRC-1 | core trace/state.rs | box | small-medium | Opus |
| A-TRC-2 (needs the user) | core trace/storage.rs | box | medium | Sonnet |
| A-TRC-3 | core trace/control.rs; ui trace_window/fold.rs | core box, ui PC | small | Opus / Haiku |
| A-TRC-4 ((c) needs the user) | core trace/state.rs; ui backends/trace.rs, trace_window.rs; app trace_targets/tree.rs | core box, rest PC | medium | Opus |
| A-TRC-5 | ui trace_window.rs; core trace/lines.rs | PC | medium | Opus |
| A-TRC-6 | none (zip side closed) | n/a | none | n/a |
| A-TRC-7 ((a),(b),(g) need the user) | core state.rs, storage.rs, switches.rs, rows.rs; ui choice.rs, tree.rs, tests; qml LiveLogTraceList.qml; test_trace_tab.py | mixed | small each | Sonnet / Haiku |
| A-SAVE-1 | ui tests checked_save.rs, save_tests.rs | PC | small | Haiku |
| A-SAVE-2 | ui backends/diagnostics.rs; app diag_calls/tests.rs | PC | small | Sonnet |
| A-SAVE-3 (needs the user) | ui diagnostics_window.rs | PC | small | Haiku |
| A-SAVE-4 | app diag_source.rs | PC | medium | Opus |
| A-SAVE-5 (needs the user, no change) | none | n/a | none | n/a |
| A-SAVE-6 | ui and app test files | PC | small | Haiku / Sonnet |

File overlaps to schedule together: core/src/trace/state.rs (A-TRC-1, A-TRC-4c, A-TRC-7 a/c), core/src/trace/storage.rs (A-TRC-2, A-TRC-7a), app/src/previous_run.rs (A-DC-1, A-DC-4a, A-DC-5, and the lead's Last run rename), app/src/doctor_checks/access.rs (A-DC-2, A-DC-3, A-DC-7), app/src/doctor_checks/folders.rs (A-DC-2, A-DC-6), os_win/src/diagnostics.rs (A-DIAG-1, A-DIAG-4), os_win/src/diagnostics/file_rows.rs (A-DIAG-2, A-DIAG-5), app/src/diag_source.rs (A-DIAG-3, A-SAVE-4), app/src/shell/qt_log.rs and input_tester/src/log.rs (A-LOG-1, A-LOG-4).

---------------------------------------------------------------------

# Part B: row lookup, growth and scroll, help, control API, release notes, wording
# Part B fix plans (rowlookup x3, grow x3, help, control-api, release-notes, wording)

SRC = /var/tmp/aibox-scratch/master/native-check/trees/4bc44282c/ (all paths below are relative to it). Findings read: rowlookup, rowlookup-fix, rowlookup-fix2, grow-scroll, grow-fix, grow-fix2, help, control-api, release-notes, wording. Every "Wrong now" line was read in SRC. SRC already holds the ROWLOOKUP-FIX2 and GROW-FIX2 builds, so most of the followups' queued sub-items are closed (see "Closed already"); what is left is below.

Checks I ran on the box (stdlib python, scratch in /var/tmp/aibox-scratch/master/fix-plans-work/pB/): `test/unit/test_control_api_reference.py` functions (2 of 6 fail today, see CA-1); the growth guard's own functions over qml/ (104 flagged, 9 of them false alarms; 11 more Labels would be flagged by a stricter rule, see GF-4); a literal-string scan of Rust shell/test_mode and tools/gremlin_mcp with the checkbox-word matcher (5 hits, all real timer ticks, see CA-3).

File ownership across my blocks (one owner each): test/unit/test_row_lookup.py = RL-1, RL-3, RL-4, RL-5 (one agent, in that order); qml/row_lookup.js = RL-4, RL-5 (same agent); theme/Gremlin/Menus/commands.js = RL-3 only; test/unit/test_scroll_bars_and_growing_text_qml.py = GF-3, GF-4, GF-5, GF-6 (one agent); test/qml/gremlin_style/tst_scroll_room.qml = GF-1, GF-2 (one agent); qml/help/tools.js and qml/help/options_profile.js = HELP-1 only; test/unit/test_checkbox_words.py = CA-3, W-1, W-2 (one agent); claude/program-map/13-control-api.md = CA-2, CA-5, CA-6 (one agent); native/crates/app/src/shell/diag_calls/register.rs and tools/gremlin_mcp/server.py = CA-2 only; qml/DialogLiveLog.qml = CA-4 only.

## Rowlookup

### RL-1: the click-guard regex still has holes, and DialogHardwareHide still passes a shown title
- Wrong now: test/unit/test_row_lookup.py:452-456 `_CLICK_ROW_BY_NAME` needs `[^()]*?\brow:` (no parenthesis between the call and `row:`) and a name word from a deny list (`_lineNames|.label|info.name|.title|.device.name|_\w+.modelData.name|title,|row.name`). Not matched: `_act("a", { row: modelData.name })`, `row: c.name`, `row: String(x.name)`, `_act(f(), { row: x.label })`, `row: _win.titleOf(row)`. Real hit in a guarded file: qml/DialogHardwareHide.qml:702 `onClicked: _win._act("hidhide.device.setImage", { row: _win.titleOf(row) })` and :711 `{ row: _win.titleOf(row), on: checked }`; the file is in `_CLICKS_BY_KEY` (test_row_lookup.py:~482) and passes only because `titleOf` is not on the list. `_device()` (DialogHardwareHide.qml:53-60) takes the first title match, so two identical sticks with one title cannot be told apart.
- Spec: 13 S124 ("a click passes the row's key, never its shown name"). Same row as before, so no new behavior.
- Change: (a) test/unit/test_row_lookup.py: turn the matcher from a deny list into an allow list: a click's `row:` value must start with a key call (`_rowKey(`, `_lineKey(`, `String(`... of a key field, `pluginId`, `deviceGuid`, `.key`, `.id`, `instanceId`, `entryId`) or be a plain variable; list the allowed forms in one tuple. (b) qml/DialogHardwareHide.qml: clicks at :702 and :711 pass `String(row.instanceId)`; `_device(name)` (:53) tries `instanceId` first, then the title. Owner of DialogHardwareHide.qml: this block only. DialogHardwareHide stays in NOT_MOVED_YET (it keeps its own compare).
- Test: test_row_lookup.py `test_the_click_matcher_catches_every_shape` (parametrized snippets: the five missed shapes above must be found; the key forms must not be found) plus the existing per-file test `test_no_click_of_these_windows_passes_a_shown_name_as_the_row[DialogHardwareHide.qml]`, which fails today at :702/:711 and passes after (b). A QML check for two same-title devices: add to test/qml/gremlin_style/tst_row_clicks.qml one case that clicks the second of two same-title rows and gets that row's instance id.
- Where: PC only (Qt; the test uses QtQml).
- Size: medium. Model: Sonnet.

### RL-2: the action-id guard reads only `act("` and `runOwn(owner, "`; about 190 literal call sites are never checked
- Wrong now: native/crates/app/tests/action_guard/uses.rs:99-101 `used_ids` calls `call_literals(masked, "act", 0)` and `call_literals(masked, "runOwn", 1)` only; native/crates/app/tests/action_guard/ids.rs:127-130 skips a match when the character before `act(` is alphanumeric or `_`. So `_win._act("x.y")` is skipped. Counts in SRC (grep): 105 `_act("`, 49 `runAction("`, 32 `WindowActions.act(` (the id is argument 2), 0 `_do("`.
- Spec: 13 S124 / the action-guard promise "an id used but never declared is run by nothing" (01 S146). Guard only, no program change.
- Change: native/crates/app/tests/action_guard/uses.rs `used_ids`: use a table of (call name, argument index): `act` 0, `_act` 0, `runAction` 0, `runOwn` 1, `WindowActions.act` 2, `_do` 0. native/crates/app/tests/action_guard/ids.rs `call_literals`: drop the "previous character is `_`" skip when the name starts with `_`, keep it otherwise (so `xact(` is still not `act(`). Adding the forms may flag real undeclared ids at once; each flagged id is then either declared or fixed in the QML, and the pinned list decides (list them in the report, do not auto-add to action_ids.txt).
- Test: native/crates/app/tests/action_guard/uses.rs `fixtures` module: new test `the_underscore_and_runaction_forms_are_read`: a masked source with `_win._act("screenSaver.typo")`, `runAction("a.typo")`, `WindowActions.act(own, runs, "b.typo")` must give three used ids; today's code gives none, so the test fails before and passes after. Then `every_used_action_id_is_declared` on the real tree is the proof for the 190 sites.
- Where: PC only (app crate is not on the box's list).
- Size: medium. Model: Sonnet.

### RL-3: `_isRefusal` counts every `actionError` as a refusal, so a future `fail("failed", ...)` would be swallowed in a click
- Wrong now: theme/Gremlin/Menus/commands.js:622-626 `function _isRefusal(e) { if (e && e.actionError) return true; ... /^(not_found|bad_args):/ ...}`. `runOwn` (:736) rethrows only when this is false. `fail()` (:376-378) can carry any code (`failed`, `not_ready`). Today only `matchRow` (:387) throws one, so no effect yet.
- Spec: needs no statement; the lead's list says "catch refusals only, rethrow the rest" (followups, ROWLOOKUP-FIX2).
- Change: commands.js `_isRefusal`: `if (e && e.actionError) return e.code === "not_found" || e.code === "bad_args"`. One function; nothing else in the file.
- Test: test/unit/test_row_lookup.py (next to `test_run_own_throws_on_any_other_exception`): `test_run_own_throws_a_failed_action_error`: an action whose run does `throw Commands.fail("failed", "x")`; `runOwn` must throw it and `warned` stays 0. Fails today (it is answered and warned), passes after. Add a `not_found` case that must still be answered.
- Where: PC only (QJSEngine tests live with PySide6).
- Size: small. Model: Haiku.

### RL-4: `choices` can still list a name that finds several rows (a row with no key)
- Wrong now: qml/row_lookup.js:156-168 `choices`: the last line `return key.length ? key : n` returns the first name even when `_only` says it finds more than one row. Node (fix2 review): rows `[{name:['A','B']},{name:['C','A']},{key:'z',name:'B'}]` list `A` for row 0, and `A` fits two rows.
- Spec: 13 S124 (a listed word must find its own row); within the ask of ROWLOOKUP, no new accepted form.
- Change: qml/row_lookup.js `choices`: loop over all of the row's names (`_names(r, nameOf)`), return the first that `_only` accepts, then the key, then (last resort) the first name. Owner of row_lookup.js: RL-4 then RL-5, same agent.
- Test: test/unit/test_row_lookup.py `test_choices_use_a_later_name_when_the_first_is_shared`: rows `[{name:['A','B']},{name:['C','A']}]` must give `['B','C']`; today it gives `['A','C']` (A finds two rows), so it fails before and passes after. The existing `test_every_choice_finds_exactly_its_own_row` keeps passing.
- Where: PC only (QJSEngine) for the test; the JS itself can be run by node on the box as a quick check.
- Size: small. Model: Sonnet.

### RL-5: row_lookup.js small faults (key "exact" comment, `undefined` key, null name, `constructor` name, equal keys in the message)
- Wrong now: qml/row_lookup.js:10 "A key is exact" while :58-59 compares `key.toLowerCase() === want` (no case); :44 and :58 `String(keyOf(list[i]))` turns an undefined or null key into the text "undefined" / "null", so `lookup([{name:'X'}], 'undefined', ...)` finds the row (N2); :65 `String(names[j]).length` is 4 for a null name, then `_fold(null)` is "" so a blank wanted matches it (N3); :173 `var seen = {}` in `duplicates` never reports a name "constructor" or "__proto__" (N5); :85 equal keys list as "a, a" (N6).
- Spec: 13 S124.
- Change: qml/row_lookup.js: header comment says "A key matches without case, like a name"; a helper `_key(keyOf, row)` returning "" for undefined/null used at :44, :58, :85, :161; `_hasName(n)` = `n !== undefined && n !== null && String(n).length > 0` at :65; `Object.create(null)` for `seen`/`mine` in `duplicates` (:173-175). N1 does not change what is accepted (comment only); N2 and N3 stop two wrong matches (a bug fix, not a form anyone passed); the user need not decide.
- Test: test/unit/test_row_lookup.py: `test_an_undefined_key_is_not_the_text_undefined` (`lookup([{name:'X'}],'undefined',...)` gives `not_found`), `test_a_null_name_is_not_a_blank_name`, `test_duplicates_sees_a_name_called_constructor` (two rows named `constructor` give `["constructor"]`). Each fails on today's code and passes after.
- Where: PC only (QJSEngine); node check possible on the box.
- Size: small. Model: Sonnet.

### RL-6: Screen Saver programs: a repeated `kind:name` is refused for every click (S4 and S-3, UNPROVEN)
- Wrong now: qml/WindowScreenSaverMode.qml:76-81 `_rowKey` gives `"<kind>:<name>"` for a program, :88 `_programRows()` pools `programs.concat(system)`. If the lists can hold one kind and name twice, `lookup('PROCESS:Foo')` answers `bad_args: Several rows are called ...` for every click on that row (node, fix2 review). Whether the two lists can share a kind and name is unproven (no dedupe found).
- Spec: needs the user (a row id for programs would add a field to the model: changes behavior; the user decides).
- Change: step 1 only, proof, no behavior: a Rust test on the real programs list builder (native/crates/ui/src/screen_saver_model.rs, `programs` rows) that feeds a process and a service list and asserts no two rows share kind and name; if it holds, close this item; if it fails, ask the user.
- Test: ui crate test `programs_and_system_rows_never_share_kind_and_name` on real rows (not one sample); fails only if the data can collide.
- Where: PC only (ui crate).
- Size: small. Model: Sonnet.

### RL-7: map text for ROWLOOKUP-FIX2 (Screen Saver wake rows say selected; program key `<kind>:<name>`; a bare groupKey names one heading)
- Wrong now: claude/program-map/12-screen-saver-mode.md:137 `ssmWakeTick` → `setWakeTicked(id, ticked)`; the code has `ssmWakeSelect` and `setWakeSelected` (qml/WindowScreenSaverMode.qml:1206, native/crates/ui/src/screen_saver_model.rs:839). claude/plans/screen-saver-mode/contract-6.md:67 and :72 repeat the old names (a historic plan: leave it, add one "renamed 2026-12-23" line).
- Spec: the lead's final docs pass (followups "Final docs pass, map lines still to add").
- Change: program-map/12 :137 (and the line that lists the row object names); 13-control-api.md S124 text: add "a Screen Saver program row's key is `<kind>:<name>`" and "a bare groupKey names a heading when one heading has it". 13-control-api.md is shared with CA-2/CA-5/CA-6: same agent.
- Test: existing test/unit/test_program_map_*.py style check if any; otherwise grep test `ssmWakeTick` absent from claude/program-map (new, fails today).
- Where: box can do it (text only).
- Size: small. Model: Haiku.

## Grow and scroll

### GF-1: JGListView puts its bar in the layout as a child (R1); the room may be kept twice and the test cannot tell
- Wrong now: qml/JGListView.qml:19-27: `readonly property bool _inLayout: parent !== null && parent.hasOwnProperty("uniformCellSizes")`, `Layout.rightMargin: _inLayout && _bar.visible ? _bar.width : 0`, bar `parent: _inLayout ? view.parent : view`, `x: view.x + view.width`. A visible Item that is a child of a Layout is a layout item (own cell). 3 of the 10 uses sit in a ColumnLayout: InputConfiguration.qml:73, DialogCalibration.qml:461, OptionProfileAutoLoading.qml:272. test/qml/gremlin_style/tst_scroll_room.qml tests only a RowLayout and asserts `list.x + list.width <= bar.x`, which also passes if the layout placed the bar and the room is doubled.
- Spec: 09 S195 (bar must not cover the data); the pictures decide the layout, so a fix is "needs the user" (a layout change in 3 dialogs).
- Change: tests first, fix only if they fail. tst_scroll_room.qml: add a ColumnLayout case and a GridLayout/StackLayout parent case; assert the gap `bar.x - (list.x + list.width)` is 0 and the bar's cell is not a second layout cell (`bar.Layout.ignore` reads true, or the layout's `children` count of cells). If the gap is one bar width or the bar takes a cell: set `Layout.ignore: true` on the bar in JGListView.qml (only if the program's Qt has it; check on the PC) and test again. `_inLayout` should test `parent instanceof ... ` is not possible in QML; keep the property test and add the StackLayout case to show it overlays safely.
- Test: the new cases above in tst_scroll_room.qml (test_column_layout_keeps_no_double_room, test_bar_is_not_a_layout_cell). Fails today only if the double room is real (that is what this item proves).
- Where: PC only (Qt).
- Size: medium. Model: Sonnet.

### GF-2: style ScrollView `rightPadding` can flicker at the threshold and applies to all 28 uses (R2)
- Wrong now: theme/GremlinStyle/ScrollView.qml:19-21 `rightPadding: ScrollBar.vertical.policy !== T.ScrollBar.AlwaysOff && contentHeight > availableHeight ? ScrollBar.vertical.implicitWidth : 0`. A content whose height depends on its width (wrapping text, `width: availableWidth`) can flip: bar shows, content narrows, gets taller (stable); bar hides, content widens, gets shorter, bar hides (stable); at the edge both are self-consistent, so it may jump between two states depending on history. UNPROVEN (no Qt on the box).
- Spec: 09 S195; a program-wide look change the user sees at the picture compare ("needs the user" only if the test shows flicker).
- Change: tst_scroll_room.qml: add `test_scroll_view_with_wrapping_text_is_stable`: a ScrollView whose content is a Text with `wrapMode: Text.WordWrap` and `width: sv.availableWidth`, with a height tuned to sit at the threshold; resize by 1 px steps over 20 steps and assert `rightPadding` never alternates more than once (no loop warnings: `failOnWarning` is already on). If it flips: set the padding from `contentHeight > height` with a hysteresis flag held in a property updated only on size change. Same owner as GF-1 for the test file; ScrollView.qml owner: this block only.
- Test: as above; fails today only if the flicker is real.
- Where: PC only (Qt).
- Size: medium. Model: Sonnet.

### GF-3: the QML scroll-room tests use timer waits
- Wrong now: test/qml/gremlin_style/tst_scroll_room.qml `test_list_that_fits_keeps_no_room` and `test_scroll_view_that_fits_keeps_no_room` call `wait(100)` (a timer; USER.md: no timers in tests).
- Spec: none (test hygiene, user rule).
- Change: replace `wait(100)` with `waitForRendering(row)` / `waitForRendering(sv)` (a frame, not a timer) and then the compare; for "nothing to scroll" the compare on `size >= 1` of the bar is the real state: `tryCompare(bar, "size", 1)`.
- Test: the same two tests; they must still pass, and a mutation (rows: 50 in the "fits" case) must make them fail (check once, do not commit the mutation).
- Where: PC only (Qt).
- Size: small. Model: Haiku.

### GF-4: the growth guard's Label rule needs only a cut, and 9 of the 104 tolerated controls are false alarms
- Wrong now: test/unit/test_scroll_bars_and_growing_text_qml.py `_block_problems` (the `if kind.endswith("Label")` branch) fails a Label only when `_CUT` (elide, wrapMode, maximumLineCount) is missing; `Label { text: win._axisName; elide: Text.ElideRight }` returns []. An elide with no width limit cuts nothing in a layout. Ran the strict rule (cut AND `Layout.maximumWidth`/`maximumWidth`/`width:`/`Layout.fillWidth: true`): 11 more Labels in 11 files are flagged (ActionPane, ControlTree, DialogHelp, OscDiscoveryTab, OscImportDialog, OscOutputTab, ProfileSettingsVJoy, RigLayersPanel, RigPropsPanel, WindowDrivers, XboxPadCard). Separately 9 of the 104 flagged controls hold fixed words: `? "On" : "Off"`, `? "▸" : "▾"`, `_name.length + " / 40"` (LibraryPageImport:185, LibraryPageSave:161), `bsi.icons.rename` (DualAxisDeadzoneAction:164, MergeAxisAction:181), `iconName` (MacroAction:889), `modelData.changes ? "changes" : "stays"` (LibraryPageOutput:165), `deviceOpen(...) ? "▾" : "▸"` (LogicalPage:670), `modelData.enabled ? "On" : "Off"` (OscFeedbackSection:301).
- Spec: 09 S196 (a name never stretches a control); the ratchet counts are the tolerated state (D-GROWTH-WHEN-TOUCHED), so no QML changes here.
- Change: same test file only. (a) In `_block_problems` a Label needs a cut and (a width limit or `Layout.fillWidth: true`): `Layout.fillWidth` is accepted for a Label only, and the test says so in a comment. (b) Add to `_LITERAL` handling: a text whose value is a ternary of two quoted literals, `.length + "<literal>"`, or an icon name (`icons?.\w+` or `iconName`) counts as fixed text. (c) Recount `_KNOWN_UNFIXED`: expected net: 9 fewer controls (files drop: DialogHelp 3->2 ... take the numbers from the run) and up to 11 more for the stricter Label rule; the agent prints the new dict and pastes it. Add a split comment per entry? No: keep one dict.
- Test: the existing `test_the_growth_check_catches_every_shape_it_missed_before` gets `assert _block_problems("Label", "Label {\n text: win._axisName\n elide: Text.ElideRight\n}", "x")` (fails today, passes after) and `assert not _block_problems("Label", 'Label {\n text: _a ? "On" : "Off"\n}', "x")`.
- Where: box can run it (stdlib python; I ran the functions with `python3 -I`); the final pytest run is on the PC with the rest.
- Size: medium. Model: Sonnet.

### GF-5: the bar-policy guard only catches a `?` condition; `policy: root.barPolicy` or `policy: f()` passes
- Wrong now: test/unit/test_scroll_bars_and_growing_text_qml.py:`_BAR_HIDERS` = `AsNeeded|scrollbarAlwaysVisible|policy\s*:[^\n]*[+]\s*1\b|policy\s*:[^\n{}]*\?|policy\s*:[^\n]*\n\s*\?`. Not caught: `policy: root.barPolicy`, `policy: f()`, `policy: Qt.binding(function(){ ... })`, a condition with `?` mid-line on a second line, `policy: x + 2`. Tree today (grep): every `policy` is `ScrollBar.AlwaysOn/AlwaysOff` or the 6 known `?` ones (ControlTree:608, DialogDeviceInformation:73, MessageLine:78, RigPropsPanel:55, ContextMenu:556 and :706).
- Spec: 09 S195 ("a guard test fails when a list hides a bar that has something to scroll").
- Change: same test file: `_BAR_HIDERS` becomes `policy\s*:(?!\s*(?:T\.)?ScrollBar\.(?:AlwaysOn|AlwaysOff)\s*(?:$|\}|;))` plus the old words; `_OWN_POLICY_KNOWN` stays as it is (6 places), nothing else changes. Same owner as GF-4.
- Test: `test_the_scrolling_views_name_no_bar_policy_with_a_pixel_of_slack` gets `assert _BAR_HIDERS.search("policy: root.barPolicy")`, `assert _BAR_HIDERS.search("policy: f()")`, `assert not _BAR_HIDERS.search("policy: ScrollBar.AlwaysOn }")`. Fails today on the first two. The real-tree test must still pass (counts unchanged).
- Where: box can run it (stdlib).
- Size: small. Model: Sonnet.

### GF-6: `_SCROLLING_VIEWS` is a hard-coded list of six files with `>=` counts
- Wrong now: test/unit/test_scroll_bars_and_growing_text_qml.py `_SCROLLING_VIEWS = (("qml/tester/InputTester.qml", 4), ...)` (6 files) and `test_the_scrolling_views_have_the_shared_scroll_bar` `assert bars >= count`: a bar deleted in one view passes while another in the same file gains one; a new Flickable/ListView with no bar is invisible.
- Spec: 09 S195.
- Change: same test file: replace the list by a scan of `qml/`, `action_plugins/`, `theme/**` for blocks `Flickable|ListView|GridView|TableView|TreeView {` (the same brace walker as `_blocks`) that contain no `ScrollBar`, no `interactive: false` and no `implicitHeight/preferredHeight: contentHeight`. I ran exactly this rule over SRC: 0 hits, so it needs no exception list today. Keep a `_NO_BAR_KNOWN` ratchet dict (empty) for the future. The six-file counts go away.
- Test: new `test_every_scrolling_view_declares_a_bar` over the tree (passes today), and a self-test `_views_without_a_bar("ListView {\n model: 3\n}")` returns one hit (fails today: function does not exist), `_views_without_a_bar("ListView {\n ScrollBar.vertical: ScrollBar {}\n}")` returns none.
- Where: box can run it (stdlib).
- Size: small. Model: Sonnet.

### GF-7: leftover scroll-bar nits (redundant `AlwaysOn`, empty bar pairs, dead style code)
- Wrong now: (N2) `policy: ScrollBar.AlwaysOn` equals the style default at qml/MainModeBar.qml:172, qml/MainToolbar.qml:58, qml/DialogHistory.qml:728, qml/XboxDevice.qml:197, qml/DialogLiveLog.qml:527 and :540, qml/DialogHardwareHide.qml:627 and :822 (the guard allows AlwaysOn and the style's `visible` is `policy !== AlwaysOff && size < 1`, so AlwaysOn changes nothing: noise only). (N3) empty two-line pairs `ScrollBar.vertical: ScrollBar {` / `}` at qml/LibraryBindings.qml:148, LibraryCompare.qml:222, LibraryMap.qml:352, LibraryPageTidy.qml:104, OscImportDialog.qml:313, OscOutputTab.qml:114, OscServerTab.qml:128, OscSetupTabs.qml:163, PrintExportWindow.qml:462, RigOptionsPanel.qml:188, OscDiscoveryTab.qml:64. (N1) theme/GremlinStyle/ScrollBar.qml:47-60: the `active` state and its one transition now do what `visible` (:22) does; `contentItem` and `background` have `opacity: 0.0` and fade to 1.0.
- Spec: none; cosmetic. Removing the style code is the user's picture-compare call ("needs the user" only for N1: it touches the look of every bar).
- Change: N2 and N3: Haiku edits, one line each; QML files are owned by this block only (none are in another block of mine; DialogLiveLog.qml is CA-4's: do the :527/:540 lines in CA-4's pass or skip them). N1: leave to the redesign; not planned now.
- Test: none new (pure removal); the existing guards keep passing; `test_qml_pieces.py` counts must still match.
- Where: PC only (Qt files; the picture compare must show no change).
- Size: small. Model: Haiku.

## Help

### HELP-1: three small Help gaps in tools.js and options_profile.js
- Wrong now: (13) qml/help/tools.js:1041 Config tab: "`<b>Clear Log</b>` empties it after asking you." (the Debug tab line at :1051 and the Trace line at :1141 say "in place"); (12) tools.js:1053 "`<b>Diagnostic logs</b> ..., at the bottom of the tab, sets what gets written`" never names the five buttons (Off, ALL, Info, Warning, Error); (15) tools.js:1278 "The lines go to qt.log, not the trace, within its size limit." (the limit is now Options › Logs "Each log is up to (MB)"); (14) qml/help/options_profile.js:287 "It takes effect at once, except the logs folder, which takes effect at the next start." and :314 "A change to the logs folder takes effect at the next start." say the same thing twice.
- Spec: 01 S248/S249 (Options › Logs). Wording only.
- Change: tools.js:1041 add "in place, after asking you"; :1053 add "(Off, ALL, Info, Warning or Error)"; :1278 "within the size limit set by Each log is up to (MB) on Options › Logs"; options_profile.js:314 delete the second sentence (keep :287). Owner of both help files: this block.
- Test: test/unit/test_help_logs_words.py (new, stdlib): reads qml/help/tools.js and options_profile.js; asserts `"within its size limit"` is absent, the Config tab Clear Log line contains `in place`, and "next start" about the logs folder appears once in the Log settings topic. Fails today on all three.
- Where: box can run it (stdlib); the Help show-link checker `test_help_show_links.py` must still report 0 broken.
- Size: small. Model: Haiku.

### HELP-2: Rust comment still says "Options > General > Diagnostics"
- Wrong now: native/crates/app/src/watchdog.rs:14 `//! The option (Options > General > Diagnostics, off by default) takes effect at once:`. The setting is "Log When Not Responding" on Options › Logs (layout.rs:35).
- Spec: lead's list ("comment only").
- Change: watchdog.rs:14 comment: "Options > Logs > Log When Not Responding". Owner: this block.
- Test: none (comment); `cargo fmt` check only.
- Where: PC only (app crate).
- Size: small. Model: Haiku.

## Control API

### CA-1: regenerate claude/control-api-help.json and claude/control-api-reference.md after the build
- Wrong now: claude/control-api-help.json:3707 `"max_mb": {` and :3733 "Changes the Trace tab's ticks and numbers {devices?, controls?, oos?, rows?, max_mb?, axis_rate?, keep_on?}"; claude/control-api-reference.md:517, :2685, :2703, :2720, :2746, :2757, :2765 (7 lines with `max_mb`, "ticks", "ticked"). I ran test/unit/test_control_api_reference.py on the box: `test_the_saved_arguments_match_the_declared_ones` fails ("arguments no longer in the sources: ['max_mb']") and `test_the_reference_is_the_generated_one` fails (stale); the other 4 pass.
- Spec: 13 S87, S88, S160; postbuild.sh step 6 (the lead's list: after the build, in the redesign's first full build per question 10 a).
- Change: run `python tools/control_api_reference.py --refresh` (it starts a test-mode copy, so it needs the built program) AFTER CA-2 and CA-5 have changed the call help and the spec page; commit the two files together. No hand edits (the test says so). Owner of the two generated files: this block.
- Test: the two failing tests above are the proof; they pass after. Also check by eye in the new reference: `trace.set` has no `max_mb`, `trace.controls` has `selected`, `undo`/`redo` have `cleared`.
- Where: PC only (needs the built program).
- Size: small. Model: Haiku.

### CA-2: call help and spec still say "each connected device" and "and their backups"
- Wrong now: native/crates/app/src/shell/diag_calls/register.rs:70 `"What the Trace tab shows {device?}: each connected device with its controls, \` (it also lists unplugged devices with settings); tools/gremlin_mcp/server.py:1774 `"""The Trace tab's controls: each connected device's axes, buttons and hats`; native/crates/app/src/shell/ctl_calls/log_calls.rs:228 `.help("The system or trace log; all (search only: every log and its backup).")` (the search reads every older copy); claude/program-map/13-control-api.md S155 (line 358) "(the system, user, event, Live Log, trace and crash logs and their backups)" with no tour note, while S140 has one.
- Spec: 13 S88, S155, 01 S249.
- Change: register.rs:70 "each connected device with its controls, and each unplugged device that still has selected controls"; server.py:1774 the same words (docstring); log_calls.rs:228 "every log and its older copies"; 13-control-api.md S155 "and their older copies" plus `[changed 2026-12-23, D-TOUR-2026-12-23 (T28)]`. Owners: register.rs, server.py, log_calls.rs: this block only; 13-control-api.md shared with RL-7, CA-5, CA-6 (one agent).
- Test: test/unit/test_gremlin_mcp.py: `test_trace_controls_docstring_names_unplugged_devices` and `test_log_since_help_says_older_copies` (reads server.py and the help text from the saved list after CA-1); Rust: `diag_calls::tests` add an assert on `CallSpec` help text containing "unplugged". All fail today.
- Where: PC only (app crate), the Python part can run on the box.
- Size: small. Model: Haiku.

### CA-3: nothing guards call help, error strings or the MCP text against tick words coming back
- Wrong now: test/unit/test_checkbox_words.py `scan_all()` (the loop around lines 210-250) reads qml, plugins/*.json, qml/help, release notes, glossary and program-map only; not native/crates/app/src/shell, test_mode or tools/gremlin_mcp. I ran the matcher over every string literal there (not comments, not *tests.rs): 5 hits, all real timer ticks (`ssm.test` argument `tick`: device_calls.rs:301, :315, :1304; the plugins' `tick` call: plugin_calls.rs:705, :836), so the tree is clean today.
- Spec: 13 S160 (its test line says the names stay out of the call help).
- Change: test/unit/test_checkbox_words.py `scan_all`: add a Rust string-literal reader (reuse `_TOKEN`) for `native/crates/app/src/shell/**/*.rs` and `native/crates/app/src/test_mode/**/*.rs` (skip `tests.rs` and `/tests/`), and a Python one for `tools/gremlin_mcp/*.py`; add the five hits to `ALLOW_NEAR` with the reason "ssm.test tick argument" / "plugin tick call". Same agent owns W-1 and W-2 edits to this file.
- Test: new `test_matcher_reads_rust_and_mcp_strings`: a fake Rust text `help("Tick the box")` gives a hit; `help("the tick argument of ssm.test")` does not. Fails today (no reader), passes after; the real tree scan stays at 0.
- Where: box can run it (stdlib).
- Size: small. Model: Sonnet.

### CA-4: `liveLog.trace.select` says "True to follow it" and has no word for clear
- Wrong now: qml/DialogLiveLog.qml:219 `{ name: "checked", type: "bool", required: true, about: "True to follow it." }`. "Follow" is not a glossary word for choosing a control; the other renamed select actions say select/clear. The argument name `checked` (against `on` / `selected` elsewhere) is a separate API question.
- Spec: 13 S160 (about text people read). Wording of the `about` is within T21. Renaming the argument is "needs the user" (API change, no alias).
- Change: DialogLiveLog.qml:219 about: "True to select the control, false to clear it." Argument name unchanged. Owner: this block (see GF-7 note about :527/:540).
- Test: test/parity_ui/test_trace_tab.py (or the action-list test): `action.list` for `liveLog.trace.select` has an `about` that contains "select" and "clear" and not "follow". Fails today.
- Where: PC only (Qt).
- Size: small. Model: Haiku.

### CA-5: S93 and the `support.bundle` help miss two facts
- Wrong now: claude/program-map/13-control-api.md S93 (line 295) rule 2 says the answer's `profile` says whether the profile is the open one with unsaved changes or the saved file; native/crates/app/src/shell/diag_calls/bundle.rs:153 writes only `"open, with unsaved changes"` when a profile is included (the help at register.rs:~286 says "it is the open profile as it is now, unsaved changes included", so code and help agree and S93 is the odd one). `privacy` is `Value::Null` when the check could not run (native/crates/ui/src/backends/diagnostics/save.rs:130 `.map_or(serde_json::Value::Null, ...)`) and the call still answers ok; neither the help (register.rs:285-292) nor S93 says so.
- Spec: 13 S93. The profile string: needs the user (S93 or the code changes). The privacy sentence is wording.
- Change: (a) 13-control-api.md S93: add "`privacy` is null when the check could not run" and, once the user decides, fix rule 2 (default recommendation: edit S93 to say the profile is always the open profile as it is now). (b) register.rs help for `support.bundle`: add "privacy is null when the check could not run". Owners as in CA-2.
- Test: a Rust test in diag_calls tests: `support_bundle_help_mentions_null_privacy` (fails today); the profile string needs no test change.
- Where: PC only.
- Size: small. Model: Haiku.

### CA-6: doctor check names changed and the call spec says nothing about them; one S160 test-name slip
- Wrong now: claude/program-map/13-control-api.md S139 (line 340) says nothing about the `check` display names ("Reachable modes", "Action targets", "Log When Not Responding", "Program file versions", "Last run"); area `previous-run` stays (native/crates/app/src/previous_run.rs:369-370, :425). claude/plans/2026-12-23-tour-build-contract.md:124 names `test.screenSaver` where the call is `ssm.test` (S160 already says `ssm.test`).
- Spec: 13 S139.
- Change: S139 add one sentence: "`check` is the name the user reads; `area` is the stable id a script should filter on." Contract line 124: `ssm.test`. Owners: 13-control-api.md (shared, one agent), the contract file (this block only, a plan; the lead may prefer to leave it).
- Test: test/unit/test_naming_rule.py: assert S139 contains "area" next to "stable"; fails today.
- Where: box can do it (text).
- Size: small. Model: Haiku.

### CA-7: `trace.controls` and `trace.set` read files on the window thread (needs the user)
- Wrong now: native/crates/app/src/trace_targets/tree.rs `tree_devices` -> `LastSeen::of` reads device-history.log and asks the Device Library, on the thread that builds the list (`trace.controls` is `.main_thread()`). Bounded and cached; UNPROVEN frame stall.
- Spec: needs the user (answer arrives later or without `last_seen` first: changes behavior). TRACE-FIX3 item 4 in the lead's list is the same read; do not start before that item reports.
- Change: not planned. Prove first: measure with a large device-history.log in a core test (time `LastSeen::of`); report the number.
- Test: core test with a 50,000-line history file asserting the first read stays under a bound.
- Where: PC only (app) for the measurement; box can check core.
- Size: small to measure, large to fix. Model: Opus (threads).

### CA-8: `osc.send` refusal still reads "the profile isn't running"
- Wrong now: native/crates/app/src/host.rs:142 `return Some("the profile isn't running".to_owned());` and native/crates/os_win/src/osc_net/sender.rs:179 `"the profile isn't running".to_owned()`; the T29 rule gives `binding.explain`, `input.simulate`, `run.pause`, `perf.latency`, `session.replay` and `bindings.stats` the tail "Start the profile, then try again." Whether this text reaches a caller as the call's error is UNPROVEN.
- Spec: 13 S147 (wording). Same words, tail added: within the approved wording rule.
- Change: first a core/os_win test that asks `OscSender::refusal` through `osc.send` and shows the caller's text; if it reaches the caller, add the tail in both places (host.rs and sender.rs, one text constant in os_win used by both). Owners: host.rs, sender.rs: this block.
- Test: os_win unit test `osc_refusal_says_start_the_profile` on the sender: fails today.
- Where: sender.rs and the test: box can compile-check (os_win); host.rs: PC only.
- Size: small. Model: Sonnet.

## Release notes (release-notes/DRAFT-next.md)

### RN-1: two wording leftovers in the draft
- Wrong now: release-notes/DRAFT-next.md:19 "`program.restart` can take a checked list of Qt graphics settings, for the next start only." ("checked" is vague, release-notes finding item 10); :57 "unless the last run didn't end cleanly. Then the previous run's copies are selected too." (item 6: "run" for a program session next to the profile's Run; also the lead's note says the previous run's copies cannot be told apart because logs rotate by size, so the sentence promises more than the program does: needs the user). Also item 11 small gap: the notes do not say `trace.controls` now gives an unplugged device a name, never empty (trace_controls.rs, T24).
- Spec: needs the user for :57 (what Suggested really does after an unclean start: the lead's "for the user at the picture compare"); :19 and the T24 line are wording.
- Change: :19 "a checked list" -> "a validated list"; add to the Unplugged devices line (:91 is the lead's glossary job: skip that line) one new bullet after :107: "`trace.controls` always gives a device a name, an unplugged one too." :57 left as is until the user answers; if he wants it plain: "unless the program didn't end cleanly last time".
- Test: test/unit/test_checkbox_words.py already scans the draft (it stays clean); add one assert to test/unit/test_checkbox_words.py (same agent as CA-3): the draft does not contain "checked list". Fails today.
- Where: box can do it (text).
- Size: small. Model: Haiku.

## Wording

### W-1: RELEASING.md and tools/README.md still say tick / ticked for a checkbox
- Wrong now: RELEASING.md:3 "with **Publish** ticked" and :12 "with **Publish** ticked"; tools/README.md:78 "(or tick **Memory › QML objects** on the Trace tab)". GitHub's own checkbox is called "Publish"; the words people read should be "selected" ("with **Publish** selected").
- Spec: 13 S160 (select/clear for a checkbox); contract wave 2.
- Change: those three lines. Owner: this block.
- Test: test/unit/test_checkbox_words.py `scan_all` also reads RELEASING.md and tools/README.md (same agent as CA-3). Fails today on three hits.
- Where: box can run it.
- Size: small. Model: Haiku.

### W-2: tools/soak.py help and the system log line say "a Run"
- Wrong now: tools/soak.py:15 "optionally start a Run ... stop the Run", :135 docstring, :246 `help="start and stop a Run each round"`, :281 "input.simulate works only while a Run is on", :287 `run=" and a Run"`; native/crates/app/src/shell/profile_calls.rs:265 `log::warn!(target: "system", "The Run's engine did not follow the loaded profile in time.");` and the doc comment at :27.
- Spec: 13 S147 / glossary row for "the profile is running".
- Change: soak.py: "start and stop the profile each round", "only while the profile is running", `" and a profile run"`; profile_calls.rs:265 "The engine did not follow the loaded profile in time." (comment :27 "the engine"). Owners: soak.py this block; profile_calls.rs this block only.
- Test: test/unit/test_checkbox_words.py: add `\ba Run\b` (capital R, mid-sentence) to `_RUN_CASE` for `tools/soak.py` strings; fails today on :246 and :281. A Rust test is not needed for a log text (check by grep in the report).
- Where: soak.py: box can run; profile_calls.rs: PC only.
- Size: small. Model: Haiku.

### W-3: comments and test names that still say tick for a checkbox
- Wrong now: qml/ControlFindBar.qml:32 "// [{label, name, checked}]: one select each,"; plugins/elite-dangerous/ui/CommandRows.qml:33 "// Not bound box is ticked."; plugins/elite-dangerous/ui/FolderRows.qml:78 "// this is ticked (33b)."; native/crates/ui/src/gripes_gg4_x1_tests.rs:85 `.expect("Tick All")`; native/crates/ui/src/module_setup_gripes_tests.rs:71 `fn tick_all_and_clear_all_change_only_the_screen_in_one_step`; test/parity_ui/test_trace_tab.py and test_edit_unplugged.py:251,256 ("tick box"). Not touched: `tickAll` function names and `moduleTickAll` objectNames (identifiers), the OscPage.qml:991 "the tick" (a real timer tick).
- Spec: none (internal text; the contract keeps internal code names).
- Change: only the comments, the `expect` text and the test names above, nothing in identifiers that QML reads. Each file one owner: this block.
- Test: none new; existing tests must still pass (a renamed test needs its name in any list that pins test names: grep first).
- Where: PC only (ui crate and Qt).
- Size: small. Model: Haiku.

### W-4: the Options title "Refresh axes when the profile starts" (needs the user)
- Wrong now: native/crates/ui/src/backends/options_window/layout.rs:21 `"Refresh axes when the profile starts"` (key `refresh-axis-on-activation`, actions_global.rs:552); the old title "Refresh axes when Run starts" no longer finds the row by label (options_window.rs:279 `find_setting`, the Help link `show:option/...` follows, qml/help/options_profile.js:70). The key still works for `option.set`/`option.get` (unverified by me for the call path). The title is 6 characters longer (36 vs 30): width at the smallest Options size unchecked. Also qml/ProfileSettingsGeneral.qml:84-88 changed "Run" to "Starting the profile", so searching "Run" no longer finds the Startup Mode row.
- Spec: needs the user (a visible name that scripts type; unreleased, so the user may accept the break).
- Change: not planned until he answers: a) accept (record in D-TOUR), b) accept the old title as a second search word (Options search `explanation` text keeps "Run"). Picture compare: check the row at the narrowest Options window.
- Test: if (b): `test_options_search_finds_startup_mode_by_run` in test/parity_ui (fails today).
- Where: PC only (Qt, ui crate).
- Size: small. Model: Sonnet.

### W-5: the plugin answer field `willTick`
- Closed already (see below): no `willTick` is left in native or plugins.

## Not planned (judged no fix needed, with reason)
- rowlookup-fix2 N-4 and rowlookup-fix N-a/N-b/N-c: `lineKeys` is rebuilt per call (cost unproven, small lists); `#2` keys depend on order (by design); `ask` shows an ambiguous row enabled (decided in round 1).
- grow-fix2 G1a "the ratchet counts per file, so one fixed plus one new in the same file is invisible": minor, accepted by D-GROWTH-WHEN-TOUCHED (question 8 c).
- The ~104 tolerated controls and the ~35 lists that draw their own bar over rows: fix each window when it is next changed (question 8 c, gap GROWTH-RATCHET).
- Help item 8 (osc.js "Run start" is a real label qml/OscFeedbackSection.qml:62, :221): right today; follows if W-QML renames the label.

## Closed already (checked in SRC)
- ROWLOOKUP-FIX2 `device.choose` passes the shown name: qml/WindowScreenSaverMode.qml:460 `row: _win._rowKey(_cell.device), choice: _cell.choice`.
- `ignore` passes a name: qml/WindowScreenSaverMode.qml:415-416 `row: _win._rowKey(_rowItem.modelData), on: checked`; `_rowKey` :76-81 builds `<kind>:<name>`.
- `runOwn` swallows every exception: theme/Gremlin/Menus/commands.js:735-737 `if (!_isRefusal(e)) throw e` (the remaining actionError width is RL-3).
- `choices` lists a name that finds another row (the main cases): qml/row_lookup.js:153-168 uses `_only` (the keyless leftover is RL-4).
- Raw groupKey forms: qml/row_lookup.js:41-50 `_bareHeading`, :73.
- Click regex misses the line break: test/unit/test_row_lookup.py:452-453 `[^()]*?` and `code.count` over the whole text (the holes that remain are RL-1).
- rowlookup B1, S1, S2, S3, S5, S7 (Search clicks, line keys, ask, Plugins/Screen Saver clicks, Input Viewer guid, matchRow on the shared lookup): fixed in round 1, read in SRC (row_lookup.js `lineKeys`, `ask`; commands.js:381-388 `matchRow` calls `RowLookup.lookup`).
- GROW-FIX2 `SensitivityWindow.qml:727` own policy: qml/SensitivityWindow.qml:723-728 keeps only `ScrollBar.horizontal.policy: ScrollBar.AlwaysOff`.
- Bar draws over rows (JGListView and ScrollView): qml/JGListView.qml:15-27 and theme/GremlinStyle/ScrollView.qml:19-21 keep room; test/qml/gremlin_style/tst_scroll_room.qml exists (remaining risks are GF-1, GF-2).
- Growth guard text shapes (`win._axisName`, `modelData.name`, `model: names`), DangerButton/Switch/ToolButton, `Layout.fillWidth`/`preferredWidth` as a limit: test/unit/test_scroll_bars_and_growing_text_qml.py `_CONTROL`, `_NAMING`, `_LIMIT`, `_own_lines`, and `test_the_growth_check_catches_every_shape_it_missed_before`.
- grow-scroll B1 (tst_library_details AlwaysOn): no `AlwaysOn` in test/qml/gremlin_style/tst_library_details.qml. S3 policies with `+ 1`: no such `policy` left (grep). S4 Copy popup title and S6 greyed Remove tip: test_copy_title_is_cut_and_a_greyed_remove_has_its_tip exists. N4/N5 (stale S196 text, wrong page): no "not built yet" in 09 and the comments cite 09 (qml/JGListView.qml:15, theme/GremlinStyle/ScrollBar.qml:19).
- Help items 1-7, 9, 10, 11 (checked controls, Hidden Cards, Run/Stop words, "oldest copy is deleted", Log Files window group name and buttons, "About X MB"): no hit in qml/help/*.js for the old texts; options_profile.js:301 has the oldest-copy sentence, :328-341 the new window texts, getting_started.js:694 "About X MB". options_profile.js:51-90 General no longer lists Diagnostics. core/src/doctor.rs example "Data folders inside the data folder" is gone (no match).
- control-api item 1 (MCP `gremlin_trace_set`): tools/gremlin_mcp/server.py:1727-1760 has no `osc`, has `oos`. Items 2 and 3 (S160 wording, `ssm.test`, S87/S88 headings and the unplugged entry): claude/program-map/13-control-api.md:289-290 and :363.
- release-notes items 1-5, 7-9: DRAFT-next.md:79 and :81 (Trace file (trace.log) up to (MB), Clear Log, oldest copy, ranges), :105-107 (rename list, `max_mb`), :77 (Clear All Logs keeps in-use logs and records), "grayed out" and "tooltip" used, ellipsis written as the one character.
- wording items 1-3, 7: installer/gremlin_platforms.iss has no "you ticked"; plugins/elite-dangerous/ui/MapPanel.qml, CommandActions.qml have no tick text; `willTick` is gone from native and plugins; qml/help/device_library.js has no "Tag select".

## Table

| ID | files | PC/box | size | model |
|---|---|---|---|---|
| RL-1 | test/unit/test_row_lookup.py, qml/DialogHardwareHide.qml, test/qml/gremlin_style/tst_row_clicks.qml | PC only | medium | Sonnet |
| RL-2 | native/crates/app/tests/action_guard/uses.rs, ids.rs | PC only | medium | Sonnet |
| RL-3 | theme/Gremlin/Menus/commands.js, test_row_lookup.py | PC only | small | Haiku |
| RL-4 | qml/row_lookup.js, test_row_lookup.py | PC only (node check on box) | small | Sonnet |
| RL-5 | qml/row_lookup.js, test_row_lookup.py | PC only (node check on box) | small | Sonnet |
| RL-6 | native/crates/ui/src/screen_saver_model.rs (test) | PC only | small | Sonnet |
| RL-7 | claude/program-map/12-screen-saver-mode.md, 13-control-api.md | box | small | Haiku |
| GF-1 | qml/JGListView.qml, tst_scroll_room.qml | PC only | medium | Sonnet |
| GF-2 | theme/GremlinStyle/ScrollView.qml, tst_scroll_room.qml | PC only | medium | Sonnet |
| GF-3 | test/qml/gremlin_style/tst_scroll_room.qml | PC only | small | Haiku |
| GF-4 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | medium | Sonnet |
| GF-5 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | small | Sonnet |
| GF-6 | test/unit/test_scroll_bars_and_growing_text_qml.py | box can run | small | Sonnet |
| GF-7 | 8 + 11 QML files, theme/GremlinStyle/ScrollBar.qml (N1 not planned) | PC only | small | Haiku |
| HELP-1 | qml/help/tools.js, options_profile.js, test/unit/test_help_logs_words.py | box can run | small | Haiku |
| HELP-2 | native/crates/app/src/watchdog.rs | PC only | small | Haiku |
| CA-1 | claude/control-api-help.json, claude/control-api-reference.md | PC only (needs the build) | small | Haiku |
| CA-2 | diag_calls/register.rs, ctl_calls/log_calls.rs, tools/gremlin_mcp/server.py, 13-control-api.md | PC only (Python part box) | small | Haiku |
| CA-3 | test/unit/test_checkbox_words.py | box can run | small | Sonnet |
| CA-4 | qml/DialogLiveLog.qml | PC only | small | Haiku |
| CA-5 | 13-control-api.md, diag_calls/register.rs | PC only | small | Haiku |
| CA-6 | 13-control-api.md, test/unit/test_naming_rule.py, contract plan | box | small | Haiku |
| CA-7 | app trace_targets/tree.rs (measure only; needs the user) | PC only | small to measure, large to fix | Opus |
| CA-8 | app/src/host.rs, os_win/src/osc_net/sender.rs | os_win box, host.rs PC | small | Sonnet |
| RN-1 | release-notes/DRAFT-next.md | box | small | Haiku |
| W-1 | RELEASING.md, tools/README.md, test_checkbox_words.py | box can run | small | Haiku |
| W-2 | tools/soak.py, app/src/shell/profile_calls.rs, test_checkbox_words.py | soak box, Rust PC | small | Haiku |
| W-3 | ControlFindBar.qml, plugins/elite-dangerous/ui/CommandRows.qml, FolderRows.qml, 2 ui test files, 2 parity_ui tests | PC only | small | Haiku |
| W-4 | options_window/layout.rs, ProfileSettingsGeneral.qml (needs the user) | PC only | small | Sonnet |

---------------------------------------------------------------------

# Part C: privacy, names, tests, map, sizes, Linux
# Part C: fix plans (privacy, names, tests, map, spec, sizes, Linux, second check)

SRC = /var/tmp/aibox-scratch/master/native-check/trees/4bc44282c (read only). Findings were written against older sources (b812b2115, b856, a2d404717); every item below was re-checked in SRC.
Paths under native/crates/ unless they start with qml/, test/, claude/. "Bundle" = items that touch one file; give the bundle to ONE agent so the file has one owner.

Bundles (file owner):
- PRIV-BUNDLE: os_win/src/privacy_check.rs (+ privacy_check/tests.rs, tests only for these items) and os_win/src/diagnostics/scrub.rs: items PRIV-N2, PRIV-N5, PRIV-N6, PRIV-F6, PRIV-F8, PRIV-N10a. One Sonnet agent.
- NAMES-BUNDLE: test/unit/test_naming_rule.py is touched by NAMES-SQUEEZE, NAMES-HISTORY-NORM, NAMES-TESTS and NAMES-WRAPPERS; one agent owns that file, and the Rust files are separate owners.
- TESTS-BUNDLE-LOGS: TC-3, TC-3b, TC-4 touch app/src/logs.rs tests, core settings_registry/tests.rs, helper/tests/log_rotation.rs, input_tester/src/log.rs; the files are distinct, so they can run in parallel.

## Open items

### PRIV-N2: an allowed folder matches as a prefix followed by any non-alphanumeric character
- Wrong now: os_win/src/privacy_check.rs:643-646 (`path_hits`): `key.strip_prefix(a.as_str()).is_some_and(|rest| rest.chars().next().is_none_or(|c| !pytext::is_alnum(c)))`. So `C:\Program Files.bak\Secret\Stuff` and `C:\Windows.old\Users\StacieW\Desktop\x` are "fine" (priv-scrub N2: hits `[]`). Windows.old holds the old user's files after an upgrade.
- Spec: 01 S240 (the allowed folders are "the program's install folder, the Windows folder and Program Files"); Windows.old and Program Files.bak are not those folders, so the fix follows the statement. No user decision needed.
- Change: privacy_check.rs `path_hits` only: allowed when `rest` is empty, starts with `\` or `/`, or holds only trailing sentence marks (`.` `,` `;` `:` `!` `?`) so `C:\Windows.` at the end of a sentence stays quiet (the scan reads through `.`). Put the test of `rest` in a small pure helper `ends_the_folder(rest: &str) -> bool`.
- Test: os_win/src/privacy_check/tests.rs `an_allowed_folder_is_not_a_prefix_of_a_longer_folder_name`: `kinds(r"C:\Windows.old\Users\<user name>\Desktop\x", &allowed)` and `r"C:\Program Files.bak\Secret"` give one `FullPath`; `r"C:\Windows\System32\hid.dll"`, `r"C:\Windows."` and `r"C:\Program Files"` stay empty. Fails today because the `.` after the folder name is not alphanumeric, so the first two give `[]`.
- Where: box can compile-check (os_win; test under Wine or cargo xwin).
- Size: small. Model: Sonnet.

### PRIV-N5: an email whose local part became `(user)` (U+E000), and `stacie%40gmail.com`, are not flagged
- Wrong now: os_win/src/privacy_check.rs:345 `let local = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);` and :353 `let has_local = i > 0 && local(line[i - 1]);`. After `neutral` a `(user)` becomes U+E000, which `local` rejects, so `(user)@williamsonfamily.net` gives no hit (priv-scrub N5). Only state.txt passes text through `scrub_name`, so reach is small.
- Spec: 01 S240 ("an email address"). Within the statement.
- Change: privacy_check.rs `email_hits`: add the placeholder character (the `PLACEHOLDER` constant that `neutral` writes) to `local`. Leave the percent-encoded form (`%40`) out: no writer found; mention it in the doc note at the top of the file. Same file as PRIV-N2, N6, F6, F8: one owner.
- Test: privacy_check/tests.rs `a_scrubbed_local_part_is_still_an_email`: `kinds("(user)@williamsonfamily.net", &[])` gives `[Kind::Email]`; `"(user) wrote"` stays empty. Fails today (`[]`).
- Where: box can compile-check.
- Size: small. Model: Haiku.

### PRIV-N6: a DNS host name longer than COMPUTERNAME is not scrubbed or found
- Wrong now: os_win/src/privacy_check.rs:54-64 `computer_names()` reads only `COMPUTERNAME` (15 characters at most), so `host STACIES-GAMING-RIG.local` with COMPUTERNAME `STACIES-GAMING-` stays as written (word_edge after the name sees `R`). The full DNS name is read by os_win/src/osc_discovery/mdns.rs:282-293 (`GetComputerNameExW(ComputerNamePhysicalDnsHostname`), and that text reaches the log through the "Too long: '{instance}'" debug line.
- Spec: 01 S238 ("the computer name is replaced by `<computer name>`"); a host name that is the computer's name is the computer name. No decision needed.
- Change: os_win/src/privacy_check.rs: new `pub fn computer_names_with(name: &str, dns: Option<&str>) -> Vec<String>` (both names, two characters or more, longest first, no duplicates); `computer_names()` calls it with COMPUTERNAME and the DNS host name; make `host_name()` in osc_discovery/mdns.rs `pub(crate)` (touch only its visibility; mdns.rs has another owner) or repeat the three-line call in privacy_check.rs behind `#[cfg(windows)]`.
- Test: privacy_check/tests.rs `the_dns_host_name_is_scrubbed_before_the_short_one`: `scrub_computer("host STACIES-GAMING-RIG.local", &computer_names_with("STACIES-GAMING-", Some("STACIES-GAMING-RIG")))` gives `host <computer name>.local`. Fails today because `computer_names_with` does not exist, and with only the short name the text keeps `RIG`.
- Where: box can compile-check (the Windows call is exercised only on the PC).
- Size: small. Model: Sonnet.

### PRIV-F6: an EUI-64 / eight-byte hex value gives two findings
- Wrong now: os_win/src/privacy_check.rs:448-469: `ipv6_hits(line, out)` is called, then the MAC scan runs over the same line with no memory of what the IPv6 scan took. `ab:cd:ef:01:23:45:67:89` parses as IPv6 (has digits, eight groups) and also holds a six-pair MAC: two `NetworkAddress` (priv-fix F6).
- Spec: 01 S240 counts lines per kind; one address is one finding. No decision needed.
- Change: privacy_check.rs `network_hits` and `ipv6_hits`: let `ipv6_hits` return the spans it took (`Vec<(usize, usize)>`, as `word_hits` keeps `taken`), and skip a MAC whose span overlaps one.
- Test: privacy_check/tests.rs `an_eight_group_hex_run_is_one_address_not_two`: `kinds("ab:cd:ef:01:23:45:67:89", &[])` is `vec![Kind::NetworkAddress]` (len 1). A plain `00:1a:2b:3c:4d:5e` is still one. Fails today (len 2).
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### PRIV-F8: instance-serial forms still missed (`usb_id=USB\...`, lower-case bus)
- Wrong now: os_win/src/privacy_check.rs:566 `let ends = |c: char| c.is_whitespace() || "\"',;()[]<>".contains(c);` has no `=`, so `usb_id=USB\VID_3344&PID_412F\FF0123456789` makes the bus `usb_id=USB`; :588 `device_bus` needs capitals, so `usb\vid_3344&pid_412f\ff0123456789` gives `[]`. Also :547 the separator set for `serial` has no `.`, so `serial no. 123456` gives `[]`.
- Spec: 01 S240 ("text that looks like a serial number"). Within the statement; the check only warns.
- Change: privacy_check.rs `instance_serial_hits`: add `=` and `:` to `ends`; compare the bus with `to_ascii_uppercase()` in `device_bus`. In `serial_hits` accept a `.` after "no". Forward-slash form (`USB/VID_.../serial`): leave out (no writer; report.rs:111 writes `({usb_id})`).
- Test: privacy_check/tests.rs `instance_serials_after_an_equals_sign_or_in_lower_case_are_found`: the three inputs give one `Serial` each; `ROOT\HIDCLASS\0000`, `hkey\system\x` and `usb\vid_3344&pid_412f\7&2a3b4c&0&3` stay empty. Fails today (`[]`).
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### PRIV-N10a: the 8.3 form of Program Files (`C:\PROGRA~1\vJoy\...`) is flagged as a full path
- Wrong now: os_win/src/privacy_check.rs:298-311 `allowed_keys` compares the allowed folders as written and as scrubbed, never in the 8.3 form, so `C:\PROGRA~1\vJoy\x64\vJoyInterface.dll` gives `full_path` (priv-scrub N10).
- Spec: 01 S240 (Program Files, the Windows folder and the install folder are allowed): the short form is the same folder.
- Change: privacy_check.rs `allowed_keys`: for each allowed folder also push the key of `crate::diagnostics::short_path(folder)` (scrub.rs:60, already `pub`) when it returns `Some`. Same file as PRIV-N2: one owner.
- Test: privacy_check/tests.rs `the_short_form_of_an_allowed_folder_is_allowed_too`: with `allowed_keys_with` given the pair (`C:\Program Files`, short `C:\PROGRA~1`) a line `C:\PROGRA~1\vJoy\x.dll` gives no hit. Fails today (`full_path`). The pure helper takes the short form as an argument so the test needs no Windows file system.
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### PRIV-N1: the "version" rule hides every address after the word on the line
- Wrong now: os_win/src/privacy_check.rs:375-395 `version_earlier`: any word ending in "version" anywhere earlier on the line exempts every dotted number after it. `Gremlin version 1.2.3, OSC sender 192.168.1.5 blocked` and `{"version": 3, "osc": {"targets": ["192.168.1.5:9000"]}}` give `[]`; privacy_check/tests.rs:381 `assert!(kinds("Gremlin version 1.2.3, build 10.0.0.1", &[]).is_empty())` pins it.
- Spec: needs the user. 01 S240 now says "a dotted number counts as a version, not a network address, when the word 'version' appears earlier on its line" (D-TOUR-2026-12-23 T2, user "approved"). Narrowing it changes an approved statement.
- Change (if the user agrees, suggested option: exempt only the first dotted number after the word, and any number straight after `version`/`ver`/`v`/`build`/`release`): `version_earlier` returns the position of the word; `network_hits` exempts a number only when it is the first dotted run after that word. Update S240 and the test at tests.rs:381.
- Test: `a_second_dotted_number_after_a_version_word_is_still_an_address`: `kinds("Gremlin version 1.2.3.4, OSC sender 192.168.1.5 blocked", &[])` gives one `NetworkAddress`; `DriverVersion 2.1.9.1` stays empty. Fails today (empty).
- Where: box can compile-check.
- Size: small. Model: Sonnet (after the user decides).

### PRIV-N3: percent-encoded separators (`C%3A%5CUsers%5C...`) get past both
- Wrong now: os_win/src/diagnostics/scrub.rs:244-250 `path_parts` splits on `\` and `/` only; scrub.rs:254 `percent_char` decodes only inside the name match; privacy_check.rs:618 `drive_at` needs a literal `:`. `url=C%3A%5CUsers%5CStacie%20Williamson%5CDocuments%5Ctax.pdf` is unchanged with hits `[]`.
- Spec: needs the user. 01 S132 lists how a path is written ("with `\`, with `\\`, with `/`, and as a `file:///` address"); percent-encoded separators are not on it, and no writer of such a line was found. Recommendation: do not build; note the limit in the doc comment of scrub.rs.
- Change (only if wanted): scrub.rs `folder_len` reads `%5C`/`%2F` as separators; privacy_check.rs `neutral` decodes `%5C %2F %3A %20`.
- Test: `a_percent_encoded_path_is_scrubbed_and_checked`: the input above gives `<user folder>...` and no hit. Fails today.
- Where: box can compile-check.
- Size: medium. Model: Sonnet.

### PRIV-N4: NT device paths and UNC paths are not read by the path check
- Wrong now: os_win/src/privacy_check.rs:618-624 `drive_at` and :626 `path_hits` start only at `X:\`. `\Device\HarddiskVolume3\Users\<user name>\Documents\tax2026.pdf` and `\\nas-home\backup\<user name>\x.txt` keep the rest of the path with no hit (the user name is replaced; server name and share stay). The module note (line 21) says so.
- Spec: needs the user. S240 defines "a full path outside ..." without naming UNC; no writer of whole NT paths was found. Recommendation: leave, keep the note.
- Change (if wanted): `path_hits` also starts at `\\` + host + `\` and at `\Device\`; allowed list stays drive-based.
- Test: `a_unc_path_is_a_full_path`: `kinds(r"\\nas-home\backup\x.txt", &[])` gives one `FullPath`. Fails today.
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### PRIV-N7: MAC and Bluetooth addresses with no separator are not flagged
- Wrong now: os_win/src/privacy_check.rs:449-469 needs `:` or `-` between the six pairs, so `mac 001A2B3C4D5E` and `mac 001a.2b3c.4d5e` give `[]`.
- Spec: needs the user. A bare 12-digit hex run also matches hashes and ids, so a rule would add false alarms; no writer of these forms was found. Recommendation: do not build. If wanted, accept only the dotted three-group form and a bare run right after the word "mac".
- Test: `a_dotted_mac_is_an_address`: `kinds("mac 001a.2b3c.4d5e", &[])` gives one `NetworkAddress`. Fails today.
- Where: box can compile-check.
- Size: small. Model: Sonnet.

### PRIV-N10b: false alarms on normal text (four-part versions, masks, public folders, `PC`)
- Wrong now: `vJoy driver 2.1.9.1 installed` and `Gremlin Platforms 1.4.0.2 loaded` give `network_address` (privacy_check.rs:432-446 treats every in-range quad as an address unless a version word is near); `mask 255.255.255.0` too; `C:\Users\Public\Documents\x` and `C:\ProgramData\HidHide\x.log` give `full_path` (privacy_check.rs:643-646, allowed list is only the install, Windows and Program Files folders); `scrub_computer` swaps every whole word `PC` for `<computer name>` (privacy_check.rs:76-91 `swap`).
- Spec: needs the user. Each change moves what S240 reports or S238 replaces: (a) exempt a quad whose first number is under 10 or equal to 255 mask forms, (b) allow `C:\Users\Public` and `C:\ProgramData`, (c) skip computer names that are common words. Recommendation: (b) yes, (c) leave and tell the user once, (a) no.
- Test: one per chosen option, for example `c_users_public_is_not_a_private_path`: `kinds(r"C:\Users\Public\Documents\x", &allowed)` is empty. Fails today (`full_path`).
- Where: box can compile-check.
- Size: small each. Model: Sonnet (after the user decides).

### NAMES-SQUEEZE: move the device-name squeeze copies onto `naming::clean`
- Wrong now: test/unit/test_naming_rule.py:33-50 `_OTHER_OWNERS` still pins 17 files, each holding its own `split_whitespace().collect::<Vec<_>>().join(" ")` (the followups say 15; the list has grown by the four NAMES-FIX added). Checked by reading each. Copies that handle a device or shown NAME (move them):
  - app/src/history_host.rs:204 `fn collapsed(text)`
  - app/src/history_host/library_text.rs:17 inside `fn clean(value)`
  - app/src/library_store.rs:158 `fn collapsed(text)`
  - app/src/modules_world/store_calls.rs:250 `let collapsed = arg(0).split_whitespace()...` in "delete_device"
  - app/src/pack_owners.rs:101 `let folded = name.split_whitespace()...` in `resolve`
  - core/src/device_pack/values.rs:60 `pub(super) fn collapse(text)`
  - core/src/library_copy/plan.rs:271 `let mut target = target_name.split_whitespace()...` (the new device name)
  - core/src/module_folders.rs:199 `let collapsed = new_shown.split_whitespace()...`
  - ui/src/backends/modules/python_text.rs:83 `pub(super) fn collapsed(text)`
  - input_tester/src/pytext.rs:49 `norm_name`: `casefold(&text.split_whitespace()...)` (device name; becomes `casefold(&naming::clean(text))`)
  Not names (leave on the list, with a one-line reason each in the list comment): app/src/shell/options_calls.rs:509 (a search snippet), core/src/profile_model/modes.rs:145 (a MODE name, not a device), core/src/profile_xml.rs:881 (XML text compare), core/src/search_tags.rs:100 (search text), helper/src/runner.rs:187 (pnputil output), os_win/src/event_extract/rules.rs:226 (event text). core/src/history/helpers.rs is its own item (NAMES-HISTORY-NORM).
- Spec: 02 S151 (one naming rule: trim plus squeeze); the result is identical (same expression), so no behaviour change and no user decision.
- Change: each file above replaces its expression by `gremlin_core::naming::clean(..)` (inside core: `crate::naming::clean`); the small wrappers (`collapsed`, `collapse`) keep their names and signatures, so no caller changes. ONE owner per file; test_naming_rule.py is edited once at the end by the same agent: remove the ten files from `_OTHER_OWNERS`, and add the reason for the six left.
- Test: test/unit/test_naming_rule.py `test_only_the_naming_owner_squeezes_white_space` (existing; it fails once a file is removed from `_OTHER_OWNERS` while it still has the squeeze, and passes after the move; this is the proof for each file). Add one Rust case per crate only where a wrapper has no test: core/src/device_pack/values.rs `collapse(" A  B ") == "A B"`.
- Where: core files and the python guard: box. app/ and ui/ and input_tester/ files: PC only (Qt crates / not in the box set). Hand the core files to a box agent and the others to a PC agent; the guard list is edited last by whoever finishes.
- Size: medium (ten one-line swaps). Model: Haiku.

### NAMES-HISTORY-NORM: core/src/history/helpers.rs `norm()` onto `naming::clean`
- Wrong now: core/src/history/helpers.rs:50-56: `py_or_empty(v).split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['{', '}']).to_lowercase()`. The followups say moving it "changes what History shows". It does not: the squeeze happens first, then the brace trim and lower-case stay in the function, so `naming::clean(&py_or_empty(v)).trim_matches(['{','}']).to_lowercase()` returns the same string for every input.
- Spec: 02 S151; no change in behaviour (history compare text). No user decision. The lead's note can be corrected in the follow-ups file.
- Change: core/src/history/helpers.rs `norm` only; remove "core/src/history/helpers.rs" from `_OTHER_OWNERS` in test_naming_rule.py (the same agent as NAMES-SQUEEZE edits that file).
- Test: core/src/history (helpers' own test module) `norm_keeps_its_result_after_the_move`: record today's output for a handful of inputs (`" {AB12}  cd "`, `"{x}"`, `"a\t b"`, null) first, and assert the same strings after the swap (golden from today's code). Plus the guard test above: removing the file from `_OTHER_OWNERS` is red today (the file still holds the squeeze) and green after.
- Where: box can compile-check (core).
- Size: small. Model: Haiku.

### NAMES-TESTS: the guard's weak spots (substring "naming::clean", unasserted check names, `_flat` joins)
- Wrong now: (1) test/unit/test_naming_rule.py:94 `assert "naming::clean" in _text(rel)` and :98 for device_history.rs pass on a comment (names-doctor N3). (2) test_naming_rule.py:84-125 lists only the old check names that must not return; no assertion that the new names exist: "Data folder location", "Data folder writing", "Program file versions", "Reachable modes", "Action targets", "Plugin loading", "Script loading", "Settings file saving", "Setting limits", "Changed settings", "Driver list", "OSC" (names-doctor N4; they sit in app/src/doctor_checks/{folders,versions,profile,plugins,settings,drivers}.rs and osc_diagnose.rs, no test names them). (3) test_naming_rule.py:21-23 `_flat` strips all white space, so `...join("")` (a concatenation) also matches `_SQUEEZE` (names-fix nit).
- Spec: 01 S236 (checks named by what they look at), 02 S151. Tests only.
- Change: (1) search for `"naming::clean("`; (3) keep the literal: build the regex `split_whitespace\(\)\s*\.collect::<Vec<_>>\(\)\s*\.join\(" "\)` in `has_squeeze` instead of `_flat`. (2) in app/src/doctor_checks/tests.rs add a test that runs every registered check over a temp data folder and asserts the sorted set of `CheckResult.check` equals the list of the 20 current names (owner: the agent that owns doctor_checks/tests.rs). Python part and Rust part are separate owners.
- Test: (1)+(3) `test_a_comment_does_not_count_as_a_call` and `test_a_concatenation_is_not_a_squeeze`: has_squeeze(`.join("")`) is False; a file with only `// naming::clean` fails `test_device_history_writes_names_through_the_rule`. Fail today because the matcher accepts both. (2) `every_check_has_its_new_name` in the Rust file: fails today only if a name is mistyped, so its value is a tripwire (state this in the test comment).
- Where: Python part: box (pure `re`/`pathlib`). Rust part: PC only (app).
- Size: small. Model: Sonnet.

### NAMES-WRAPPERS: duplicate private `collapsed` wrappers and the second `naming` module
- Wrong now: core/src/fingerprint.rs:39 and core/src/library.rs:125 are the same function (`crate::naming::clean(value).to_lowercase()`); core/src/library.rs:130 `pub use crate::naming::clean;` has one outside user (core/src/device_zip.rs:32); core/src/library.rs also declares `mod naming;` (library/naming.rs: records and descriptions) beside `crate::naming`.
- Spec: none (clean-up, no behaviour change).
- Change: one `pub(crate) fn collapsed` in core/src/naming.rs named `clean_lower`; fingerprint.rs and library.rs call it; device_zip.rs imports `crate::naming::clean` and the `pub use` is deleted; rename library/naming.rs to `library/descriptions.rs` only if the lead agrees (touches `mod naming;` and its callers; otherwise leave and note it). Owner of naming.rs: this item only.
- Test: existing core tests for fingerprint and library compare (no new test needed); `clean_lower` gets one assert next to the existing `clean` test in naming.rs: `clean_lower(" VKB  Stick ") == "vkb stick"`. Fails today (function missing).
- Where: box can compile-check (core).
- Size: small. Model: Haiku.

### NAMES-HISTORY-UNNAMED: History writes "Unnamed device" for a blank name (beyond what was approved)
- Wrong now: app/src/device_history.rs:52-59: `shown = naming::clean(&shown_name)`, fallback to the driver name, then `gremlin_core::modules::or_unnamed(&name)`. Before NAMES-FIX a blank name was written as written ("" or padding). 02 S154 says only "the device's name (by the one naming rule, S151)".
- Spec: needs the user. It follows S151 step 7 (screens show "Unnamed device") but S154 does not say the history file does. Plan if the user says yes: add one sentence to 02 S154 ("a blank name is written as Unnamed device"); if no: drop `or_unnamed` and the second assert in `a_spaces_only_shown_name_falls_back_to_the_driver_then_unnamed`.
- Test: the existing test `a_spaces_only_shown_name_falls_back_to_the_driver_then_unnamed` already pins today's behaviour; it changes only if the user says no.
- Where: PC only (app).
- Size: small. Model: Haiku.

### ROWLOOKUP-MOVE: 29 QML files keep their own name compares (ratchet NOT_MOVED_YET)
- Wrong now: test/unit/test_row_lookup.py:56-88 `NOT_MOVED_YET` (29 files; the map says 30). Checked each file's line (`toLowerCase() ===`). Real row lookups (move): action_kinds.js:91, ActionNode.qml:116, DeviceBindingsPage.qml:215, DialogAutoMappingTool.qml:49, DialogCalibration.qml:95, DialogDeviceMappingEditor.qml:266, DialogHardwareHide.qml:57,74, DialogManageModes.qml:62, DialogOptions.qml:88, DialogResetDevices.qml:73, LibraryPageCopy.qml:109, LibraryPageSwap.qml:67, LibraryPageTidy.qml:55, LibraryProfiles.qml:38, main_commands.js:259, MainDevicePages.qml:87, open_ids.js:32, OptionActionSequenceOrdering.qml:83, OptionDeviceMapLibrary.qml:111,122, OptionProfileAutoLoading.qml:94,175, rig_commands.js:963, ScriptManager.qml:156, StatusPage.qml:88, WindowDeviceLibrary.qml:131,135, XboxDevice.qml:121, main_commands.js:43. Not row lookups (take off the list by rewording the compare, not by moving): ConfigGroup.qml:68,280 (a group title test), DialogConfigureModule.qml:659,810 (`deviceName.toLowerCase() === "keyboard"`), helpers.js:287 (default-value compare), control_menu.js:266 (a group title compare in a menu). theme/Gremlin/Menus/commands.js `matchRow` already calls `RowLookup.lookup` (commands.js:384-388): closed.
- Spec: 13 S124 / 01 S146 (T7: no window finds rows its own way; a name that fits several rows is refused). Moving a file changes behaviour only where two rows share a name (then it refuses): the user decided "fix each place when its window is next changed" for growth (Q8); for this ratchet the lead's list says "recorded, not in this build". Needs the user only to decide whether to do the whole list at once; recommended: move one window per commit when its window is next touched.
- Change: per file, replace the loop by `RowLookup.find(rows, wanted, keyOf, nameOf)` (qml/row_lookup.js API), import `"row_lookup.js" as RowLookup`; add the file to `MOVED` in test_row_lookup.py and remove it from `NOT_MOVED_YET`. Group by window family so one owner has all of one family: (A) Library pages: LibraryPageCopy/Swap/Tidy, LibraryProfiles, WindowDeviceLibrary; (B) Options: DialogOptions, OptionActionSequenceOrdering, OptionDeviceMapLibrary, OptionProfileAutoLoading; (C) device dialogs: DialogCalibration, DialogDeviceMappingEditor, DialogHardwareHide, DialogResetDevices, DialogManageModes, DialogAutoMappingTool, XboxDevice, ScriptManager, StatusPage; (D) main and menus: MainDevicePages, DeviceBindingsPage, ActionNode, action_kinds.js, main_commands.js, open_ids.js, rig_commands.js; (E) the four non-lookups. test_row_lookup.py has one owner (the lead or the last agent), because every family edits `MOVED` and `NOT_MOVED_YET`.
- Test: test/unit/test_row_lookup.py `test_the_moved_windows_use_the_shared_lookup` (parametrised over `MOVED`) and `test_a_file_that_moved_leaves_the_not_moved_list` already fail if a file is on the wrong list; add per family one QJSEngine case in the existing `js` fixture style: two rows with one name -> `find` throws `bad_args` (this is the behaviour the moved window now gets). Fails on today's code for a moved file because its own loop returns the first row, and the ratchet fails while the file stays on `NOT_MOVED_YET` but no longer matches.
- Where: PC only (QML, PySide6 tests).
- Size: large (29 files; five families of small/medium). Model: Sonnet.

### ROWLOOKUP-LIVE: a live "no two rows with one name" test for the Trace tree
- Wrong now: the only whole-tree check is Rust: ui/src/trace_window/tests/rows.rs:62 `every_row_has_its_own_key_and_name` over `three_sticks()` (a fake). Nothing reads the live Trace tab of the real program (TRACE-OOS-SAME-NAME came from a live run with several sticks). test/parity_ui/test_trace_tab.py has only per-row clicks.
- Spec: 13 S124 (a name that fits several rows is refused); 01 S146.
- Change: test/parity_ui/test_trace_tab.py: add a test that opens the Trace tab (`_open_trace(ui)`), reads every row item (the helper used by `_folded_state`, `_tick`), lower-cases the shown names of all rows that an action can name (rows with a key), and asserts they are unique; with at least two devices connected (the test program's fake devices, as `_click_tick` already uses). No source change.
- Test: `test_no_two_trace_rows_share_a_name` (above). It passes on today's code if the names are unique; it exists to fail if a row is added with a duplicate name. State this in the plan ("a tripwire, not a bug fix"). To show it can fail, add a second assert with a hand-made list: `names([("a","Out-of-step check"),("b","Out-of-step check")])` is not unique.
- Where: PC only (parity_ui).
- Size: small. Model: Sonnet.

### DIAGZIP-ESTIMATE: zip_estimate's 5:1 for text kinds is a guess
- Wrong now: os_win/src/diagnostics/suggest.rs:23-31: `"JSON lines" | "JSON" | "Text" | "Profile" => bytes.div_ceil(5),` with the comment "The text kinds are estimates between the two" (only Log 17:1 was measured, 12.6 MB to 0.73 MB).
- Spec: 01 S212/S251 (sizes shown in the dialog; the real total once the zip is written); the ratio is not in a statement.
- Change: suggest.rs `packed`: measure each kind once on real files from the PC (a profile XML, system.log JSON lines, settings JSON, a state text) with the same deflate level `zip_write.rs` uses, write the ratios as named constants with the date and the sample sizes in the comment. Add a calibration test that builds a synthetic file of each kind with realistic structure (the repo has test/unit/xml/profile_simple.xml for Profile) and checks the estimate is within 25 percent of the real deflated size from `zip_write.rs`.
- Test: os_win/src/diagnostics/tour_tests.rs `the_estimates_are_near_what_the_zip_writer_makes`: for each kind compute estimate and actual (`write_zip_limited` into a Vec); assert `|estimate - actual| * 4 <= actual`. Fails today for any kind whose 5:1 is more than 25 percent off (profile XML usually compresses about 10:1 or better; the number must be measured first, so run the measuring step on the PC and put the constants in the plan result).
- Where: box can compile-check; the sample files come from the PC (needs the user to supply a real system.log and a profile, or approve using the repo's samples).
- Size: small. Model: Sonnet.

### TC-3: Options > Logs numbers reach the program's logs through a path no test uses
- Wrong now: app/src/logs.rs:205 `crate::log_settings::set(config);` inside `logs::open`; the only program-logs test, logs.rs:343 `the_logs_follow_the_log_settings_while_written`, builds its own closure (`ProgramLogs::following(Arc::new(move || ...))`), and `ProgramLogs::new()` (logs.rs:78) takes `crate::log_settings::limits`. Delete line 205 and every test still passes, and Options > Logs would do nothing for system.log, user.log, qt.log or crash.log.
- Spec: 01 S248 (the four sizes take effect at once), S249.
- Change: tests only in app/src/logs.rs `mod tests`.
- Test: `opening_the_logs_installs_the_options_logs_numbers`: `logs::open(&dir, &config)` with `logs/copies` 3 and `logs/max-mb` 2 in the config, then `crate::log_settings::limits()` equals `Limits { max_bytes: 2 * MB, copies: 3 }`; a second case writes through `ProgramLogs::new()` until it rotates and counts `.1 .2 .3`. Fails if the `set` line is removed (limits stay default 1 MB / 1).
- Where: PC only (app).
- Size: small. Model: Sonnet.

### TC-3b: a saved out-of-range Logs value is never read through `Limits::from_config`
- Wrong now: core/src/settings_registry/tests.rs:262-269 says "A saved value out of range reads as the default" but sets `copies` to 3 (in range) and asserts `(1 MB, 3)`. Only the pure `Limits::of` has out-of-range cases.
- Spec: 01 S248 (ranges 1-1000, 1-10, 1-1000, 1-100).
- Change: tests only.
- Test: same file, `a_saved_value_out_of_range_reads_as_the_default`: set `copies` 99, `max-mb` 0 and `trace-max-mb` 5000, `crash-dumps` 0 in the config; `Limits::from_config` gives `(1 MB, 1)`; the crash-dump and trace getters give the defaults 5 and 5 MB. Fails today only if `from_config` clamps instead of defaulting; it is the pin the comment claims. Fix the old comment line too.
- Where: box (core lib tests under Wine).
- Size: small. Model: Haiku.

### TC-4: Max size from the settings file is never proven in the helper and Input Tester tests
- Wrong now: helper/tests/log_rotation.rs:22 and input_tester/src/log.rs:199 write `"max-mb": entry("1")`, which is the default; a reader that ignored `max-mb` passes both.
- Spec: 01 S249 (the helper and Input Tester logs follow Options > Logs).
- Change: tests only: use `"max-mb": entry("2")` and assert the current file grows past 1 MiB before it rotates and stays at or under 2 MiB.
- Test: the same two tests with a non-default size. Fails on a reader that ignores `max-mb` (it rotates at 1 MiB).
- Where: helper: box can compile-check; input_tester: PC only.
- Size: small. Model: Haiku.

### TC-5: Log Files window: real ports unguarded, program side untested
- Wrong now: test/unit/test_real_mode_guard.py:39-69 `_GUARDED` has no entry for app/src/log_files_host.rs (three `real_mode::refused()` in `show`, `recycle` and the `open_folder` closure) or ui/src/backends/diagnostics/show_file.rs (one, line 14). app/src/log_files_host.rs `mod tests` has one test (the helper log is "in use"); `empty()`, `same()`, `recycle()` have none.
- Spec: R-2 safety (real mode refuses real desktop effects); 01 S250 (listed, never removed; Recycle Bin only).
- Change: (1) `_GUARDED` gains `"app/src/log_files_host.rs": 3` and `"ui/src/backends/diagnostics/show_file.rs": 1` (counts re-checked on the box by `grep -c real_mode::refused`). (2) app/src/log_files_host.rs: tests for `same` and `empty`.
- Test: (1) existing test_real_mode_guard.py fails if a guard is removed (it fails today only after someone removes one, so write it as a mutation check in the plan: remove one guard in a scratch copy and see red). (2) `same_compares_without_case_and_with_either_slash`: `same(Path::new("C:/A/b.log"), Path::new(r"c:\a\B.LOG"))`; `empty_truncates_a_plain_file_in_place` on a temp file not owned by any log (goes through `std::fs::write(path, b"")`).
- Where: (1) box (python text test); (2) PC only (app).
- Size: small. Model: Haiku for (1), Sonnet for (2).

### TC-6: Save Diagnostics "Suggested after a crash" is not wired in any test
- Wrong now: app/src/shell/program/install.rs:165 `.with_last_run(Arc::new(crate::previous_run::last_run_clean)),`; ui/src/backends/diagnostics.rs:186 defaults `last_run_clean: Arc::new(|| true)`. Drop line 165 and every test passes; Suggested would never take the previous run's older copies after a crash (01 S251, S233).
- Spec: 01 S251, S233.
- Change: extract the backend construction from install.rs (the `backends::diagnostics::RustDiagnosticsBackend::new(...).with_last_run(...)` expression) into `fn diagnostics_backend(...) -> RustDiagnosticsBackend` so a test can build it; no behaviour change.
- Test: app/src/shell/program tests `the_diagnostics_backend_asks_the_previous_run`: set the previous-run record to "crashed" (`previous_run` test hook as in previous_run/tests.rs:122), build the backend with the extracted function, and assert the backend's suggested set (via its `suggested_after_crash` accessor or a listing with an older copy) includes the older copy; with a clean record it does not. Fails today if the line is dropped (default `true` leaves the copy out).
- Where: PC only (app).
- Size: medium. Model: Sonnet.

### TC-7: Running now sections read from the real program: contents unasserted
- Wrong now: app/src/diag_source/running/tests.rs:261-264 `match &of("osc").full { Err(why) => ..., Ok(text) => ... }` passes whichever answer arrives; sections `memory`, `health`, `last-run` are only required to be `Ok`, their text is never compared; `health()` Ok path (counts line plus one line per binding) is untested at app level.
- Spec: 01 S254.
- Change: tests only. In the same test file: register `osc.diagnose` (or its fake source) in the test so the outcome is one; assert `full("memory")` starts with the heading memory_calls gives; assert `of("last-run").short` matches "N crash dumps, M panics"; add a Health test with a profile that has two findings: short text "2 bindings with findings", full text names device, mode, input, action.
- Test: `the_running_now_sections_say_what_they_read` (new) and the strengthened `the_diag_running_now_sections_...`. Fails today only on a regression; the either/or can never fail now.
- Where: PC only (app).
- Size: medium. Model: Sonnet.

### TC-8: the scroll bar style change has no behavioural test
- Wrong now: theme/GremlinStyle/ScrollBar.qml visible state is `policy !== AlwaysOff && size < 1.0`; test/unit/test_scroll_bars_and_growing_text_qml.py:34-47 greps the source for `control.size < 1.0`; test/qml/gremlin_style has `tst_scroll_room.qml` (room for the bar) but no test that the bar shows.
- Spec: 09 S195.
- Change: tests only: new test/qml/gremlin_style/tst_scroll_bar.qml.
- Test: a Flickable with content taller than its height has `ScrollBar.vertical.visible === true` with no hover and no scrolling; content shorter than the height has it `false`; `policy: ScrollBar.AlwaysOff` hides it. Fails on a mutation `size <= 1.0` (short content shows the bar) or on the old `active &&` form (no bar until scrolled).
- Where: PC only (Qt test runner).
- Size: medium. Model: Sonnet.

### TC-9: QML source-text tests that nothing clicks
- Wrong now: test/unit/test_debug_menu_log_files.py:23-90 (4 tests, each `needle in qml_text`, for example `window.count("Confirm.ask(") == 2`); test/unit/test_scroll_bars_and_growing_text_qml.py:34-120 (`_LIMIT` counts any `width:` as a limit; last test is a list of `needle in src`). test/parity_ui has no test that drives Select, Clear, Empty, Show or Suggested in the Log Files window, or checks the four Options > Logs rows and ranges in the real window.
- Spec: 01 S250, S248; 09 S195-S196.
- Change: tests only: new test/parity_ui/test_log_files_window.py (open Debug > Log Files, select a file, Empty it through its action, check the size row; Clear via the bin only in test mode) and a case in test/parity_ui/test_options_window.py (four Logs rows, their ranges, change `Older copies to keep` and read it back). Tighten `_LIMIT` to `Layout.preferredWidth|maximumWidth|elide` and exclude `implicitWidth`.
- Test: each asserts a visible effect; fails on today's code only if the window's action is broken, so their value is end-to-end coverage (say so).
- Where: PC only (parity_ui).
- Size: large. Model: Sonnet.

### TC-10: a same-length settings change relies on the file's modified time
- Wrong now: core/src/log_file/limits.rs:233-258 `a_settings_file_is_read_again_when_it_changes` changes the size of the file text each time ("2" to "10"), so only the length branch of the `(len, modified)` stamp (limits.rs:160) is tested.
- Spec: 01 S249 (a change in Options reaches the helper and tester).
- Change: tests only.
- Test: `a_same_length_change_is_seen_when_the_time_changes`: write `settings("3","3")`, read; rewrite `settings("4","3")` (same length), set the modified time forward with `File::set_modified`, read: copies/size follow. Fails if the stamp used length only.
- Where: box (core tests under Wine; `set_modified` is std).
- Size: small. Model: Haiku.

### TC-11: the Input Tester log status test pins almost nothing
- Wrong now: input_tester/src/state/tests.rs:602-612 asserts `starts_with("tester.log ")` and `!contains("older copy")` only; the "points to Options" half is not asserted.
- Spec: 01 S115(02) changed part, S248.
- Change: tests only: assert `status` equals the exact text the source gives (read it from `log_status()` once and write it), and that it names "Options" and "Logs".
- Test: `the_tester_log_status_points_to_options_logs`. Fails today if the pointer text is dropped (not asserted now).
- Where: PC only (input_tester).
- Size: small. Model: Haiku.

### TC-12: the support bundle test uses its own fake list for the profile
- Wrong now: app/src/shell/diag_calls/tests.rs:671 `support_bundle_writes_one_zip_safely` asserts `profile/profile.xml` from the test's own fake `save_bundle` (lines 120-136), so it proves only that the flag is handed on. ui/src/backends/diagnostics/tests.rs `a_bundle_save_lists_and_counts_what_it_wrote` does not cover the profile.
- Spec: 01 S132 (the open profile is left out unless selected), S240.
- Change: tests only in ui/src/backends/diagnostics/tests.rs (it uses the real zip writer).
- Test: `a_bundle_save_holds_the_profile_only_when_chosen`: save with the profile part off and on; the zip entry names hold `profile/` only in the second. Fails if the writer ignored the flag.
- Where: PC only (ui).
- Size: small. Model: Sonnet.

### TC-13: Description tests wait on the real clock
- Wrong now: ui/src/diagnostics_window/description_tests.rs:34-58: `rx.recv_timeout(Duration::from_secs(10))`, `waited + Duration::from_millis(50) >= TYPING_PAUSE` and `rx.recv_timeout(TYPING_PAUSE * 2).is_err()`. `Description::set` (description.rs:31-45) starts a real `gremlin_core::threads::timer`. USER.md: no timers in tests.
- Spec: 01 S253 (the check waits for a pause in typing).
- Change: ui/src/diagnostics_window/description.rs: `set` takes the timer starter as a parameter (`impl FnOnce(Duration, Box<dyn FnOnce() + Send>) -> Result<TimerHandle, _>`) with the production call `gremlin_core::threads::timer`; the model passes it. Tests pass a fake starter that stores the callback and the cancel flag, and fire it by hand.
- Test: `a_typing_pause_ends_only_when_fired_and_a_new_key_cancels_the_old_one`: two `set` calls store two callbacks, the first is cancelled, firing the second runs `paused` once; `set` with the same text starts none; dropping the `Description` cancels. No sleeping. Fails today because `set` has no seam (does not compile).
- Where: PC only (ui).
- Size: medium. Model: Opus (threads and timers).

### TC-14: the known-folder tests read this PC's real folders
- Wrong now: os_win/src/diagnostics/scrub_tests.rs:104-132 `windows_known_folders_are_read_and_marked` loops over the real `known_folders()` and asserts `scrub_folders(path\a.txt) == mark\a.txt`; if two folders (Music and Videos) are redirected to one path the mark check fails; `assert!(found.iter().any(|(_, mark)| *mark == "<Documents>"))` depends on the account. The pure `known_folders_from` (scrub.rs:209) now exists.
- Spec: 01 S132.
- Change: tests only: keep one smoke test (the call returns and every mark is in `known_folder_marks()`), and move the scrub assertions to `known_folders_from(vec![...12 fake paths...])` with `scrub_folders`; add the "two marks, one path" case (the longer or first mark wins, no panic).
- Test: `known_folders_from_hides_each_under_its_mark_and_survives_a_shared_path`. Fails today only on a machine with a shared path; its value is that it no longer depends on the PC.
- Where: box can compile-check; runs under Wine.
- Size: small. Model: Haiku.

### TC-15: the checkbox-word test's exemptions and its blind spot for Rust
- Wrong now: test/unit/test_checkbox_words.py:57-63 `_REAL_TICK` still exempts any tick word with `NNN ms` within 50 characters, so "Untick Memory to stop it, 10 ms later" gives no hit; `scan_all()` reads qml, theme, qml/help, release notes, glossary and the spec but not Rust string literals (the Qt and Windows words come from native/ too, for example log lines).
- Spec: 13 S160, T21 (no tick words for checkboxes).
- Change: test only: delete the `\d+ ms` alternative (a timer tick next to a time stays exempt through the word `timer`/`clock`/`interval`); add a Rust scan: regex over native/crates/**/*.rs string literals (`"[^"\n]*\btick(?:ed|s)?\b[^"\n]*"`), skipping lines with `//` comments and the allow list `ALLOW_NEAR`.
- Test: `test_the_rust_strings_have_no_tick_words`: scans native/; first run lists the real hits (the setting key `debug/trace/ticks` in core/src/trace/switches.rs:79 is a comment and an internal key; list the others); plus `find_words("Untick Memory, 10 ms later")` returns a hit. Fails today (no hit).
- Where: box (pure Python). Run it first on the box to get the hit list before deciding what to fix (the fix list is a separate plan).
- Size: small. Model: Sonnet.

### TC-16: wording nits in doc comments and one wrong rename
- Wrong now: os_win/src/stall_report.rs:5 `//! when the main loop has not selected for 5 s` (the mass rename changed a heartbeat "ticked" to "selected"); grammar "an cleared" at core/src/trace_response/tests.rs:454, core/src/trace/rows.rs:7, os_win/src/system_watch.rs:7; os_win/src/diagnostics/windows_errors_tests.rs doc still says "Unticked"; app/src/axis_refresh.rs:17 `/// Options > General > Devices: "Refresh axes when Run starts".` (the option is "Refresh axes when the profile starts", ui backends/options_window/layout.rs:21); app/src/previous_run.rs doc strings that name `save_checked` are the SAVE-FIX3 lead's.
- Spec: none (comments only; the heartbeat is a real tick, so the word returns to "ticked").
- Change: five one-line comment edits; stall_report.rs back to "has not ticked for 5 s"; "a cleared"; "Cleared"; the axis_refresh comment to the new label. Files are each one owner (no other item of mine touches them).
- Test: none needed (comments); the build and fmt are the check; test_checkbox_words.py (TC-15) covers any tick-word wording.
- Where: os_win/core files: box; app/src/axis_refresh.rs: PC only.
- Size: small. Model: Haiku.

### TC-17: Trace file size and qt.log start behaviour were changed with no test and no statement
- Wrong now: (a) the old saved `debug/trace/max-mb` is no longer read (core/src/trace/storage.rs, options.rs): a user who set 25 MB gets 5 MB with no test that this is intended and nothing announced; trace.log keeps one older copy whatever "Older copies to keep" says (core/src/trace/state.rs:193 `older_path`; test core/src/trace/tests.rs:670 pins `.2` absent). (b) app/src/shell/qt_log.rs no longer moves a leftover qt.log aside at start (old `rotate(path, limit)` at open); app/src/shell/tests.rs:846 seeds "old run" but asserts nothing about it.
- Spec: needs the user. 01 S249 says "trace.log rotates at its own size (S149)", S101 and S249 say rotate while written; neither says what happens to an old saved 25 MB value or to the copy count of trace.log (TRACE-COPIES-OPEN, 01-app-shell.md map line 858).
- Change after the user answers: (a) either migrate the old value once to `logs/trace-max-mb` and test it, or state "the old value is dropped" in S249 and pin it with a test; (b) state in S101/S249 whether a start leaves an old qt.log to grow; pin the choice with the assert missing in tests.rs:846.
- Test: `a_saved_trace_size_from_the_old_key_is_used_or_dropped_by_decision` and `an_old_qt_log_is_left_or_rotated_at_start_by_decision` (assert the decided outcome). Both fail today (no assert on the outcome).
- Where: (a) box (core); (b) PC only (app).
- Size: small. Model: Sonnet (after the user decides).

### QML-DISABLED-REASON: `required property Item target` shadows the HoverHandler's own `target`
- Wrong now: qml/DisabledReason.qml:20 `    required property Item target` on a `HoverHandler` (qmllint property-override). 24 uses write `DisabledReason { target: _go; ... }` (qml/LibraryButtons.qml:101,141, UndoBar.qml:99-100, SensitivityBottomBar.qml, ProfileSettingsGeneral.qml, ProfileSettingsVJoy.qml, DevicePackImportPage.qml, DevicePackExportPage.qml, DialogManageModes.qml, DialogHardwareHide.qml, WindowScreenSaverMode.qml, ScriptManager.qml); test/unit/test_scroll_bars_and_growing_text_qml.py:339 matches `DisabledReason\s*\{\s*target:\s*_removeButton`; Rust QML-text tests in ui/src/layout_qml_tests.rs, gg4g_qml_tests.rs, gripes_answers_tests.rs, export_import_fix_tests.rs, device_pack_window/xi_fix_x5_tests.rs name it.
- Spec: none (no behaviour change: the handler's own `target` stays the parent, as the comment says it must).
- Change: rename the property to `control` in DisabledReason.qml (`wants` and `_tip.parent` read `control`) and in all 24 call sites; update the text matches in the python and Rust QML tests. One owner for the whole rename (it spans 12 QML files and 6 tests); do it when no other QML agent is running.
- Test: new test/qml/gremlin_style/tst_disabled_reason.qml: a disabled Button with `DisabledReason { control: btn; reason: "x" }` and the pointer over it shows a ToolTip with `x`; enabled shows none; empty reason shows none. It fails today because `control` is not a property (the file does not load).
- Where: PC only (Qt).
- Size: medium. Model: Haiku for the rename, Sonnet for the test.

### QML-LAYOUT-POSITIONING: width or height set on items inside a layout (16 qmllint warnings)
- Wrong now: the second check (Qt 6.11.2 qmllint) listed 16 `Quick.layout-positioning` warnings; the box now has no working qmllint (`/usr/bin/qmllint` is a Qt 5 stub, cannot exec). One is confirmed in SRC: qml/ActionNode.qml:431 inside a `ColumnLayout`: `height: _root.action && _root.action.lastInContainer ? Style.dp(15) : 0` (with `Layout.fillWidth: true`). DialogHardwareHide.qml has four more (not located: lines 285-286 `width/height: Style.dp(8)`, 561-562, 628, 653-654 are candidates).
- Spec: none (style, not errors); the change must keep the same size on screen.
- Change: for each warned item replace `width:`/`height:` by `Layout.preferredWidth`/`Layout.preferredHeight` (ActionNode.qml:431 becomes `Layout.preferredHeight`). First get the full list: run qmllint on the PC (tools/qt_fetch.py path) over the 296 QML files, with the program's qmldir import paths so only real warnings remain.
- Test: test/unit (python) `test_no_layout_children_set_their_own_size`: parse each QML file for an item directly inside `RowLayout`/`ColumnLayout`/`GridLayout` with `width:` or `height:` (a simple brace tracker) and list files; start with the confirmed ActionNode and the DialogHardwareHide lines in a `_KNOWN` set so it cannot grow (a ratchet, like NOT_MOVED_YET). Fails today because ActionNode.qml:431 is not in `_KNOWN`.
- Where: PC only (QML, qmllint, pictures).
- Size: medium. Model: Sonnet.

### LINUX-P1: gremlin_scripting `host_golden`: KeyError text on the Linux run
- Wrong now: scripting/src/variables.rs:711-713 `None => Err(PyKeyError::new_err(logical_identifier(py, &input_type, input_id)?.unbind()))`. PyO3's `new_err` passes a tuple object as the exception's argument LIST, and a namedtuple is a tuple, so on the box (Python 3.14) the error carries two arguments and prints `(<InputType.JoystickButton: 3>, 9)`; the golden says `Identifier(type=<InputType.JoystickButton: 3>, id=9)` (one argument). Lead says the test passes on the PC, so this is not a PC bug; it is a version-dependent behaviour (whether a tuple subclass is spread), real fragility, not a PC failure.
- Spec: none (golden = what Python prints); the fix does not change what the PC prints.
- Change: scripting/src/variables.rs: `PyKeyError::new_err((logical_identifier(py, &input_type, input_id)?.unbind(),))` (a one-element tuple; same idea at :706 `py.None()` only if the golden shows it: not in the differing keys, leave).
- Test: scripting/tests/host_golden.rs `the_host_answers_as_python_does_for_the_enums_rows_and_decorators` (existing; red on Linux today for `logical/saved/no_uid_nowhere/value`, `logical/saved/missing_number_nowhere/value`, `logical/live/deleted/value`, green on the PC); after the fix it is green on both. On the PC it must stay green (one-element tuple gives the same single argument).
- Where: box can run it on Linux (`cargo test -p gremlin_scripting`; the crate is not on the box's xwin list, so also run on the PC).
- Size: small. Model: Sonnet.

### LINUX-P2: the non-Windows `ansi_to_string` keeps NUL padding (not a PC bug)
- Wrong now: drivers/src/tester_probe.rs:174-177 `#[cfg(not(windows))] pub fn ansi_to_string(bytes: &[u8]) -> String { String::from_utf8_lossy(bytes).into_owned() }`; the Windows one (line ~478) cuts at the first NUL. input_tester/src/devices.rs:765 `snapshot_lists_dill_then_connected_pads` gets `"Warthog Stick\0\0\0"` on Linux. Only the stub; nothing on the PC. Also drivers/src/tester_probe.rs:9 `use core::ffi::c_void;` is used only inside `mod win`, so Linux warns "unused import".
- Spec: none.
- Change: drivers/src/tester_probe.rs: stub cuts at the first NUL (same three lines as the Windows function); move `use core::ffi::c_void;` into `#[cfg(windows)]` (or into `mod win`).
- Test: drivers unit `the_stub_cuts_at_the_first_nul`: `ansi_to_string(b"Warthog Stick\0\0\0") == "Warthog Stick"` and `ansi_to_string(b"\0abc") == ""`. Fails today (returns the padded text).
- Where: box (drivers builds on Linux; the input_tester test needs the PC and is only a side effect).
- Size: small. Model: Haiku.

### LINUX-P3: search_index `progress_is_announced_at_most_every_quarter_second` on Linux (not a bug)
- Wrong now: core/src/search_index/tests.rs:741 expects 5 announcements for a 300 ms step and gets 2 on Linux, because core/src/search_index/files.rs `py_path` and `xml_files` turn `/` into `\` and the Linux file system then reads no files (other search_index tests show 0 rows). A consequence of Windows paths, not a defect (the test uses a virtual clock).
- Spec: none.
- Change: none to the program. Mark all 36 gremlin_core Linux failures (script_list x10, search_index x8, os_errors x6, path-text x6, case-insensitive FS x5, zip header byte x1 in findings/linux-cargo.md), the 4 drivers failures (dll.rs:176, golden_tests.rs:350, :369, hidhide_setup tests.rs:665), the 2 input_tester args failures (args/tests.rs:47, :58) and the 4 plugin_elite game_folder failures as "Windows assumptions": the box's rule is `cargo xwin check` plus core tests under Wine, and the PC run is the one that counts (second check). Needs the user only if Linux `cargo test` should become a goal (then gate each with `#[cfg(windows)]`, medium work for about 50 tests).
- Test: none (no change).
- Where: box can compile-check (nothing to compile).
- Size: small (decision only). Model: Haiku.

### DOCS-MAP: one docs plan for the map items that are code-free (owned by the lead's docs pass)
- Wrong now (checked in SRC):
  - claude/program-map/01-app-shell.md:180 `tour_tests.rs` (12 tests when written, 21 now): real count is 27 `#[test]` in os_win/src/diagnostics/tour_tests.rs.
  - 01-app-shell.md:189 `save.rs` (110 lines when written, 140 now): real 174 lines (ui/src/backends/diagnostics/save.rs); `zip_write.rs` (204 now): real 194; `scrub.rs` (342 now): real 354 (3 percent, fine).
  - 01-app-shell.md:1109, :1130, :1139, :1143: names of tests "removed or renamed" are intentional; no action.
  - 10-device-library.md:237 S7 still carries "(not built yet: gap RENAME-LIBRARY-ONLY)" though Library::rename is built (core/src/library/tests/names.rs:87 `renaming_a_library_only_device_saves_the_users_name`).
  - 03-modules.md:636 note 40 still cites `test_store_folders::test_lookup_by_id_after_the_folder_was_renamed`, a Python test that no longer exists; cite the Rust name or say "ported".
  - 13-control-api.md S87 is already right; claude/control-api-reference.md:517, :2703, :2720, :2746-2757 still list `max_mb` for `trace.set`: regenerated at postbuild step 6 (the lead's list), nothing to hand-edit.
  - 27 "(not built yet: tour build ...)" tags (grep: 01 x19, 02 x1, 05 x1, 10 x1, 13 x5): stay until the redesign's first full build (user answer Question 10).
  - Closed by SRC and not needed: map-vs-code items 1 (CheckItem), 6 (three test files now named at 01-app-shell.md:195), 7 (path given at 02-devices-input.md:96), spec-vs-code 31 (14-native.md:421-422 both say built? not re-verified, check at the pass).
- Spec: none (docs only).
- Change: one agent, files claude/program-map/01-app-shell.md, 10-device-library.md, 03-modules.md only; recount `wc -l` and `grep -c "#\[test\]"` for the files above at the pass, after the last code merge; flip the tags at the same time as the lead's tag flip.
- Test: test/unit/test_program_map_covers_files.py and the map's count tests (existing guards) must stay green; no new test.
- Where: box (docs).
- Size: small. Model: Haiku.

### SPEC-GUARD-TICK-IDS: no guard test names the old action ids (spec-vs-code 30)
- Wrong now: claude/program-map/13-control-api.md:363 (S160) lists the old ids `copyTo.tick`, `drivers.tick`, `liveLog.trace.tick`, `osc.import.tick`, `resetDevices.tick`, `screenSaver.wake.tick`, `sensitivity.copyTo.tick`, `library.profiles.tickAll`, `moduleSetup.tickAll`, `osc.import.tickAll`, `osc.import.tickNone`; the cited tests (test_checkbox_words.py `test_matcher_flags_tick_words_for_checkboxes`, `test_no_tick_or_profile_running_words_in_reader_text`) scan words, not these ids. grep of native/, qml/, test/ finds none today, so nothing stops them returning.
- Spec: 13 S160 ("the old names go with no aliases").
- Change: tests only: test/unit/test_checkbox_words.py (same owner as TC-15) gets `test_the_old_tick_action_ids_are_gone`.
- Test: scans native/**/*.rs, qml/**, tools/**, test/** (not claude/) for the 11 ids and fails on a hit; add a mutation line in the plan result (write one id in a scratch copy and see red). Passes on today's tree; its job is the tripwire.
- Where: box (pure Python).
- Size: small. Model: Haiku.

### FILESIZE-NEAR: files near the 1,500 limit that need a split before they grow
- Wrong now (wc -l in SRC): native/crates/scripting/src/variables.rs 1,498 (not touched by the tour; 2 lines under the limit), qml/OutputModuleView.qml 1,479, native/crates/core/src/output.rs 1,472, qml/help/tools.js 1,460 (the lead plans its split), native/crates/core/src/search_query/pyre.rs 1,452, ui/src/action_editor_models/macro_editor.rs 1,429, helper/src/drivers.rs 1,427. Tour files: app/src/shell/device_calls.rs 1,314, ui/src/live_log_window.rs 1,325, core/src/trace_response.rs 1,226, qml/DialogSearch.qml 1,308, qml/WindowScreenSaverMode.qml 1,257, app/tests/action_guard.rs 1,208 (test limit 2,000).
- Spec: AGENTS.md / test/unit/test_file_sizes.py limit (1,500 program, 2,000 test). Pure moves, no behaviour change.
- Change (the three tour files the findings split, one owner each):
  - app/src/shell/device_calls.rs: new `app/src/shell/device_calls/hidhide.rs` (`HidHideExclusive`, `HIDHIDE_WAIT`, `RUNNING_NOW_WAIT`, `RUNNING_NOW_BUSY`, `watch_lock`, `saved_list`, `hidhide_now`, `hidhide_state`; about 170 lines) with `pub(crate) use hidhide::{hidhide_now, HidHideExclusive, RUNNING_NOW_BUSY};` (outside users: app/src/diag_source/running.rs and running/tests.rs); `hidhide_state` and `watch_lock` become `pub(super)`.
  - ui/src/live_log_window.rs: `live_log_window/entries.rs` (lines 27-263: `Entry`, consts, `file_name`, `html_rows`) and `live_log_window/input_monitor.rs` (`MonitorEnv`, `InputMonitor`, lines 1177-1322); `file_name`, `source_of`, `min_rank`, `join` become `pub(super)`; keep paths with `pub use`.
  - core/src/trace_response.rs: `trace_response/steps.rs` for `pub const STEPS` (the 236-line data table) with `pub use steps::STEPS;`.
  Nothing for DialogSearch.qml, WindowScreenSaverMode.qml or action_guard.rs (headroom 190 to 290 lines).
- Test: test/unit/test_file_sizes.py (existing) stays green; to prove the moves keep behaviour run the crate's whole suite before and after and compare the test counts (no new test). The plan result should add a ratchet: `test_no_program_file_is_over_1400` is NOT recommended (needs the user); instead list the files above in the lead's follow-ups as "split at the next change".
- Where: device_calls.rs and live_log_window.rs: PC only (app, ui); trace_response.rs: box.
- Size: medium (three small moves). Model: Haiku.

## Closed already (do not plan)
- PRIV-FIX2: USB serial rule too wide: os_win/src/privacy_check.rs:588-611 `device_bus` (list) and `device_hardware_id`; test privacy_check/tests.rs:393-410.
- PRIV-FIX2: "version" joined to a word (`DriverVersion`): privacy_check.rs:383-392 (`edge_before = !ends_with("con")`, `edge_after` any non-alphanumeric); test tests.rs:414-427.
- PRIV-FIX2: hex words as IPv6 (`ab::cd`, `dead::beef`): privacy_check.rs:513-519 `ipv6_shaped`; test tests.rs:429-441.
- PRIV-FIX2: `fd12::5.` at a sentence end: privacy_check.rs:488-492 (trailing dots cut) and :503-506 (trailing colon); test tests.rs:436-440.
- PRIV-FIX2: drive-root scrub test passes on old code: scrub_tests.rs:216-225 now calls the pure `known_folders_from` (scrub.rs:209-218) with `D:\`, `E:/` and `D:\Docs`.
- PRIV-FIX2: LocalAppData, Favorites, Links: scrub.rs:175-177 (12 known folders) and scrub_tests.rs:229-236.
- priv-scrub S1 IPv6 (privacy_check.rs:476-511), S2 USB serial in an instance id (privacy_check.rs:565-584), S3 known folders (scrub.rs:165-178), S4 8.3 short name (scrub.rs:44-73, :229-234), N8 `serial_no` (privacy_check.rs:541-545), N9 drive-root known folder (scrub.rs:212-214); priv-fix F1 (device_bus), F2 (ipv6_shaped), F3 (version_earlier), F4 (trailing dot), F5 (scrub_tests.rs:220), F7 (`<Local AppData>` mark).
- names-fix new item: ui/src/backends/hardware_host.rs:442 now `gremlin_core::naming::clean(device_name)`.
- names-doctor S1 (`has_squeeze`/`_flat`, test_naming_rule.py:21-27), S2 (app/src/device_history.rs:53-59), S3 (binding_edit.rs:479, :500 with a test), N2 (naming.rs doc lists real callers), N6 (core/src/doctor.rs example text).
- test-coverage 1 (select regex): test/unit/test_trace_rows_qml.py:86-90 reads `(?:select|toggleOpen)`; 2 (the `Qt` exemption removed: test_checkbox_words.py:57-63, the `ms` form remains: TC-15); `OscMonitorPanel.qml:198` (second check should-fix): qml/OscMonitorPanel.qml:198 now `_addMetric.advanceWidth`; qml/ListAppearancePanel.qml:696 now `"Copy from\ndevice…"` (escaped, not a raw break).
- test-expectations B1 (qml/help/options_profile.js:70 reads "Refresh axes when the profile starts"), B2 (action_ids consistent), B3/B4 (no `trace.tick`, `wake.tick` or "ticked when you pressed a key" left in test/ or native/), S2 (qml/DialogSaveDiagnostics.qml has no tick words), S3 (storage.rs has no "trace ticks"), S1 (claude/todo.md:317 reads "PLANNED"), N3 (rules.rs no longer says "a Run" in a message). Residual (needs the user, not planned): setting key `debug/trace/ticks` (core/src/trace/switches.rs:79, an internal and `expose` false key; renaming it would break saved settings).
- spec-vs-code 11 (Log When Not Responding is kept out of History): the statement now says so (01 S248: "except Diagnostic logs and Log When Not Responding, which stay out of History"; core/src/config/history_view.rs:15-20); 21-25 long-name cuts: test/qml/gremlin_style/tst_long_name_cut.qml:88-115 asserts the cut and the tip for Remove from <axis>.
- map-vs-code 1 (CheckItem): claude/program-map/01-app-shell.md:180 now says "CheckItem was deleted by DIAG-FIX"; 2-4 counts now carry "when written, N now" (01:161, :189) and only `tour_tests.rs` and `save.rs` are still off (DOCS-MAP); 6 (three test files named at 01-app-shell.md:195); 7 (02-devices-input.md:96 gives the app path).
- followups: theme/Gremlin/Menus/commands.js `matchRow` already uses `RowLookup.lookup` (commands.js:384-388).
- file-sizes: no program file is over 1,500 (largest: scripting/src/variables.rs 1,498) and no test file over 2,000 (core/src/config/tests.rs 1,978); only FILESIZE-NEAR stays.

## Needs the user (collected)
PRIV-N1, PRIV-N3, PRIV-N4, PRIV-N7, PRIV-N10b, NAMES-HISTORY-UNNAMED, ROWLOOKUP-MOVE (timing only), TC-17 (a and b), LINUX-P3 (only if Linux tests become a goal), DIAGZIP-ESTIMATE (sample files).

## Table
| ID | files | PC/box | size | model |
|---|---|---|---|---|
| PRIV-N2 | os_win/src/privacy_check.rs, privacy_check/tests.rs | box | small | Sonnet |
| PRIV-N5 | privacy_check.rs, tests.rs | box | small | Haiku |
| PRIV-N6 | privacy_check.rs, osc_discovery/mdns.rs (visibility), tests.rs | box | small | Sonnet |
| PRIV-F6 | privacy_check.rs, tests.rs | box | small | Sonnet |
| PRIV-F8 | privacy_check.rs, tests.rs | box | small | Sonnet |
| PRIV-N10a | privacy_check.rs, diagnostics/scrub.rs (read only), tests.rs | box | small | Sonnet |
| PRIV-N1 | privacy_check.rs, tests.rs, 01 S240 | box (needs the user) | small | Sonnet |
| PRIV-N3 | diagnostics/scrub.rs, privacy_check.rs | box (needs the user) | medium | Sonnet |
| PRIV-N4 | privacy_check.rs | box (needs the user) | small | Sonnet |
| PRIV-N7 | privacy_check.rs | box (needs the user) | small | Sonnet |
| PRIV-N10b | privacy_check.rs | box (needs the user) | small | Sonnet |
| NAMES-SQUEEZE | 10 app/core/ui/input_tester files, test/unit/test_naming_rule.py | core+python box, rest PC | medium | Haiku |
| NAMES-HISTORY-NORM | core/src/history/helpers.rs, test_naming_rule.py | box | small | Haiku |
| NAMES-TESTS | test/unit/test_naming_rule.py, app/src/doctor_checks/tests.rs | python box, Rust PC | small | Sonnet |
| NAMES-WRAPPERS | core/src/naming.rs, fingerprint.rs, library.rs, device_zip.rs | box | small | Haiku |
| NAMES-HISTORY-UNNAMED | app/src/device_history.rs, 02 S154 | PC (needs the user) | small | Haiku |
| ROWLOOKUP-MOVE | 29 qml/js files, test/unit/test_row_lookup.py | PC | large | Sonnet |
| ROWLOOKUP-LIVE | test/parity_ui/test_trace_tab.py | PC | small | Sonnet |
| DIAGZIP-ESTIMATE | os_win/src/diagnostics/suggest.rs, tour_tests.rs | box (+ PC samples) | small | Sonnet |
| TC-3 | app/src/logs.rs (tests) | PC | small | Sonnet |
| TC-3b | core/src/settings_registry/tests.rs | box | small | Haiku |
| TC-4 | helper/tests/log_rotation.rs, input_tester/src/log.rs | helper box, tester PC | small | Haiku |
| TC-5 | test/unit/test_real_mode_guard.py, app/src/log_files_host.rs | python box, app PC | small | Haiku/Sonnet |
| TC-6 | app/src/shell/program/install.rs, tests | PC | medium | Sonnet |
| TC-7 | app/src/diag_source/running/tests.rs | PC | medium | Sonnet |
| TC-8 | test/qml/gremlin_style/tst_scroll_bar.qml | PC | medium | Sonnet |
| TC-9 | test/parity_ui (new), test_options_window.py, 2 python tests | PC | large | Sonnet |
| TC-10 | core/src/log_file/limits.rs (tests) | box | small | Haiku |
| TC-11 | input_tester/src/state/tests.rs | PC | small | Haiku |
| TC-12 | ui/src/backends/diagnostics/tests.rs | PC | small | Sonnet |
| TC-13 | ui/src/diagnostics_window/description.rs, description_tests.rs | PC | medium | Opus |
| TC-14 | os_win/src/diagnostics/scrub_tests.rs | box | small | Haiku |
| TC-15 | test/unit/test_checkbox_words.py | box | small | Sonnet |
| TC-16 | stall_report.rs, trace_response/tests.rs, trace/rows.rs, system_watch.rs, windows_errors_tests.rs, app/src/axis_refresh.rs | box, one PC | small | Haiku |
| TC-17 | core/src/trace/*, app/src/shell/qt_log.rs, tests | box + PC (needs the user) | small | Sonnet |
| QML-DISABLED-REASON | qml/DisabledReason.qml + 12 QML files, 6 test files | PC | medium | Haiku/Sonnet |
| QML-LAYOUT-POSITIONING | qml/ActionNode.qml, DialogHardwareHide.qml, others from qmllint, test/unit (new) | PC | medium | Sonnet |
| LINUX-P1 | scripting/src/variables.rs | box (Linux cargo) + PC | small | Sonnet |
| LINUX-P2 | drivers/src/tester_probe.rs | box | small | Haiku |
| LINUX-P3 | none (decision) | box | small | Haiku |
| DOCS-MAP | claude/program-map/01, 03, 10 | box | small | Haiku |
| SPEC-GUARD-TICK-IDS | test/unit/test_checkbox_words.py | box | small | Haiku |
| FILESIZE-NEAR | app/src/shell/device_calls.rs, ui/src/live_log_window.rs, core/src/trace_response.rs (+ new files) | app/ui PC, core box | medium | Haiku |

Which linux-cargo items are real bugs: none is a PC bug. LINUX-P1 is real fragility (version-dependent KeyError arguments; fix is safe on both), LINUX-P2 is a real bug in a non-Windows stub only, LINUX-P3 is not a bug.

---------------------------------------------------------------------

# Agent jobs (side by side inside a wave: no shared file; waves in order, dependencies first)

How the groups were made: every plan names its files; items that share a file are in one job; where two plans share a file across jobs the later job is marked "after". Before a job starts, its agent re-reads the file lists of its plans against the other jobs of its wave (two plans in different parts, A/B/C/D, were written by different readers; the lists were compared for the overlaps below, but NAMES-SQUEEZE's "10 files" and TC-16's 6 files should be diffed against the rest at start). Each agent gets: the plan blocks, the source tree, the rule "a plan marked needs the user waits for his written answer" and, for PC-only plans, the note that the PC builds and runs the tests.

## Wave 0: box can check it, no dependencies (run all side by side)

| Job | Items | Files (owner) | Model | Check |
|---|---|---|---|---|
| J1 portability | D-PORT-ACTIONS, D-PORT-DRIVERS, LINUX-P1, LINUX-P2, LINUX-P3 | actions/src/validity.rs; drivers/src/lib.rs, golden_tests.rs, dll.rs, hidhide_setup tests, tester_probe.rs; scripting/src/variables.rs | Haiku (P1: Sonnet) | Linux cargo test of actions, drivers, scripting; cargo xwin check |
| J2 os_win diagnostics | A-DIAG-1, A-DIAG-4, A-DIAG-5 and A-DIAG-2 (os_win halves), A-DIAG-7 (os_win half), D-SAVE4a (os_win comments), D-SAVE4e, DIAGZIP-ESTIMATE | os_win/src/diagnostics.rs, diagnostics/zip_write.rs, privacy_cache.rs, file_rows.rs, suggest.rs, tour_tests.rs | Sonnet (D-SAVE4a/E Haiku) | cargo xwin check/clippy/fmt; core+os_win tests under Wine |
| J3 privacy check | PRIV-N2, N5, N6, F6, F8, N10a (no ask) then N1, N3, N4, N7, N10b (after the user's words), TC-14 | os_win/src/privacy_check.rs, privacy_check/tests.rs, diagnostics/scrub.rs, scrub_tests.rs, osc_discovery/mdns.rs (visibility only) | Sonnet | same as J2 |
| J4 core trace | A-TRC-1 (Opus), A-TRC-2 (after the user), TC-16 | core/src/trace/state.rs, storage.rs, rows.rs, other core test files named in TC-16 | Opus (A-TRC-1), Sonnet | core lib tests under Wine |
| J5 log rotation back-off | A-LOG-1 (Opus), A-LOG-2, TC-10, TC-4, TC-3, TC-3b | core/src/log_file/*, log.rs, config/access.rs, settings_registry/tests.rs; helper/tests/log_rotation.rs; app/src/shell/qt_log.rs, app/src/logs.rs (tests); input_tester/src/log.rs | Opus | core + helper box; app/input_tester parts PC |
| J6 names | NAMES-SQUEEZE, NAMES-HISTORY-NORM, NAMES-WRAPPERS (no ask), NAMES-HISTORY-UNNAMED (after the user) | the ten files in NAMES-SQUEEZE, core/src/naming.rs, fingerprint.rs, library.rs, device_zip.rs, history/helpers.rs; test/unit/test_naming_rule.py (one owner) | Haiku | python test on the box; core box; app/ui parts PC |
| J14a wording (text only) | HELP-1, CA-3, W-1, W-2 (python/doc halves), RN-1, TC-15, SPEC-GUARD-TICK-IDS, D-GLOSSARY text halves | qml/help/options_profile.js, tools.js (text only), RELEASING.md, tools/README.md, tools/soak.py, release-notes/DRAFT-next.md, claude/glossary.md, test/unit/test_checkbox_words.py, test_writing_guide_text.py (one owner) | Haiku | python guards on the box |
| J15a docs and API text | RL-7, CA-5, CA-6, DOCS-MAP, D-SAVE4a (map lines), HELP-2 | claude/program-map/*.md, native/crates/app/src/watchdog.rs (comment) | Haiku | map-coverage test on the box |

## Wave 1: after wave 0 (PC jobs; ordered by what they need)

| Job | Items | Files (owner) | Model | After |
|---|---|---|---|---|
| J7 doctor | A-DC-1..8, D-DOCTOR-LASTRUN, NAMES-TESTS (rust half) | app/src/previous_run.rs, doctor_checks/*, doctor_checks/tests.rs; core/src/doctor.rs, doctor/tests.rs | Sonnet | J6 (test_naming_rule.py is J6's: this job only reads it) |
| J8 app diag source and bundle | D-SAVE4b, D-SAVE4c, D-THREADS-S3, A-DIAG-3, A-SAVE-2, A-SAVE-4, TC-7 | app/src/diag_source.rs, diag_source/running*, pack_owners.rs, profile_host.rs, shell/diag_calls/bundle.rs, diag_calls/tests.rs; ui backends/diagnostics.rs (A-SAVE-2) | Opus | J2 |
| J9 ui diagnostics window | D-THREADS-S2, D-SAVE4d, A-SAVE-1, A-SAVE-3, A-SAVE-6, A-DIAG-2/5/6/7 (ui halves), TC-12, TC-13 | ui/src/diagnostics_window.rs, diagnostics_model.rs, diagnostics_window/{description,tree,preview...}.rs, backends/diagnostics/tests*, preview.rs | Opus (S2, TC-13), Sonnet | J2 (A-DIAG-2/5 os_win halves) |
| J10 tester folder and Log Files window | D-TESTERLOG (with A-LOG-4), A-LOG-5, D-GLOSSARY G-9, A-LOG-3, TC-5, TC-6, TC-11 | app/src/shell/program/screens.rs, install.rs, tester_wiring.rs, log_files_host.rs; input_tester args.rs, log.rs, logfiles.rs, app.rs, state/tests.rs; ui/src/log_files_window.rs; test/unit/test_debug_menu_log_files.py, test_real_mode_guard.py | Opus | J5 (input_tester log.rs); the user's answer on tester\ |
| J11 trace UI | A-TRC-3 (ui), A-TRC-4, A-TRC-5, A-TRC-7, CA-7, ROWLOOKUP-LIVE, D-GLOSSARY G-1 | ui/src/trace_window*.rs, backends/trace.rs, app/src/trace_targets/tree.rs, core/src/trace/{control,lines,switches}.rs (A-TRC-3/4/5/7 core halves), qml/LiveLogTraceList.qml, test/parity_ui/test_trace_tab.py | Opus / Sonnet | J4 (core trace files) |
| J12 row clicks | RL-1..RL-6, D-LOGFILES-CLICK, D-GLOSSARY G-11 | test/unit/test_row_lookup.py (one owner), qml/DialogHardwareHide.qml, WindowLogFiles.qml, theme/Gremlin/Menus/commands.js, qml/row_lookup.js, app/tests/action_guard/*, ui/src/screen_saver_model.rs (test), test/qml/gremlin_style/tst_row_clicks.qml | Sonnet (RL-3, D-LOGFILES-CLICK Haiku) | none |
| J13 scroll bar and growth guard | GF-1..GF-6, TC-8 | qml/JGListView.qml, theme/GremlinStyle/ScrollView.qml, test/qml/gremlin_style/tst_scroll_room.qml, tst_scroll_bar.qml, test/unit/test_scroll_bars_and_growing_text_qml.py | Sonnet | none |
| J15b control API | CA-1 (needs the build, last), CA-2, CA-4, CA-8 | claude/control-api-help.json, control-api-reference.md, diag_calls/register.rs, ctl_calls/log_calls.rs, tools/gremlin_mcp/server.py, qml/DialogLiveLog.qml, app/src/host.rs, os_win/src/osc_net/sender.rs | Haiku (CA-8 Sonnet) | the build (CA-1) |
| J14b wording (QML text) | G-2, G-7, G-8, G-10, G-12, G-nits, W-3, W-4 (after the user's words) | ControlFindBar.qml, plugins/elite-dangerous/ui/*.qml, LiveLogTrace.qml, DialogSaveDiagnostics.qml, getting_started.js, ProfileSettingsGeneral.qml, options_window/layout.rs, about 12 strings | Haiku (W-4 Sonnet) | J11 (LiveLogTrace.qml, LiveLogTraceList.qml), J12 (DialogHardwareHide.qml) |

## Wave 2: after wave 1 (touch many files or the same files as wave 1)

| Job | Items | Files | Model |
|---|---|---|---|
| J16 splits and size | D-SPLIT-TRACE-TESTS, D-SPLIT-HELP-TOOLS, FILESIZE-NEAR | core/src/trace/tests.rs and tests/*; qml/help/tools.js, tools_live_log.js, program map; app/src/shell/device_calls.rs, ui/src/live_log_window.rs, core/src/trace_response.rs | Haiku (mechanical cuts) |
| J17 QML sweeps | GF-7, QML-DISABLED-REASON, QML-LAYOUT-POSITIONING | 8 + 11 QML files, DisabledReason.qml + 12 files, ActionNode.qml, DialogHardwareHide.qml | Haiku / Sonnet |
| J18 row lookup move | ROWLOOKUP-MOVE (29 QML/JS files, five families; one family per sub-agent) | qml/*, theme/*, test_row_lookup.py (the ratchet) | Sonnet |
| J19 live tests | TC-9 (parity UI), TC-17 (after the user) | test/parity_ui, core/src/trace/*, app/src/shell/qt_log.rs | Sonnet |

Shared-file notes (the reason for the order): input_tester/src/log.rs (J5 then J10); test_naming_rule.py (J6 owns; J7 only appends its guard line after J6); test_checkbox_words.py and test_writing_guide_text.py (J14a owns); test_row_lookup.py (J12 owns; D-LOGFILES-CLICK is in it); app/src/diag_source.rs (J8 owns the whole file: A-DIAG-3, A-SAVE-4, D-SAVE4c, D-THREADS-S3); ui/src/diagnostics_window.rs (J9: D-SAVE4d and D-THREADS-S2 and A-SAVE-3); os_win/src/diagnostics.rs and zip_write.rs (J2: A-DIAG-1/4, D-SAVE4a/e); app/src/previous_run.rs (J7: A-DC-1/4/5 and D-DOCTOR-LASTRUN); core/src/trace/state.rs (J4 A-TRC-1/2, then J11's core halves); qml/help/tools.js (J14a text, then J16 split last); DRAFT-next.md (J14a owns it; G-1/G-2 edits go through J14a/J14b in order).

Model hints: Opus for threads, races, locks and a launch contract (A-LOG-1, A-TRC-1, D-SAVE4b, D-THREADS-S2, D-THREADS-S3, D-TESTERLOG, TC-13, CA-7); Sonnet for normal code and tests; Haiku for mechanical edits, comments, wording and file moves.

## Questions for the user (each plan marked "needs the user" waits for his written word; one question each, in his format when asked)

1. D-DOCTOR-LASTRUN: the word before "Last run" on the doctor line and in `doctor.run {area}` (recommend "start").
2. D-TESTERLOG: does the whole `tester\` folder (expected.json, result.json, tester.log) follow the data folder (recommended) or only tester.log?
3. D-SAVE4b: the wait limit of `support.bundle` (recommend the call's own limit); D-SAVE4c: the README words when the window count is unknown.
4. D-GLOSSARY: G-1 chip word "Not connected", G-2 tool tip and release-note words, G-7/G-8 names for the window picture and the zip's report part, G-10 whether "start the profile" becomes the approved sentence, G-12 (read the Options label on the PC first).
5. Part A needs-the-user items: A-DIAG-2, A-DIAG-3, A-DIAG-6 (tie order), A-DC-1, A-DC-5 (second half), A-DC-7, A-LOG-4, A-LOG-5, A-TRC-2, A-TRC-4(c), A-TRC-7 (a)(b)(g), A-SAVE-3, A-SAVE-5.
6. Part B needs-the-user items: RL-6 (Screen Saver program row id), CA-4 (the `liveLog.trace.select` argument name), CA-5 (support.bundle profile string vs 13 S93), CA-7 (window-thread reads behind trace.controls), W-4 (Options title), RN-1 (DRAFT-next.md line 57 promise).
7. Part C needs-the-user items: PRIV-N1, N3, N4, N7, N10b; NAMES-HISTORY-UNNAMED; TC-17; whether Linux `cargo test` becomes a goal (LINUX-P3); sample files for DIAGZIP-ESTIMATE.
