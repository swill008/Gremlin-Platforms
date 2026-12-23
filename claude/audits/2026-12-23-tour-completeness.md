# COMPLETENESS check of T1-T30 against mem/tools (read only)

Started 13:18, ended 13:23 (mem/tools moved while reading: GROW-FIX and NAMES-FIX merged 13:19; the tree read is at 1040ea76b / da2bb0a35 and later).

Method: git log --merges d0de85d82..mem/tools; contract groups; a script that reads every spec statement the contract's "Spec refs" table names and checks each `[test: ...]` tag against `fn` names in native/ and `def` names in test/ (all tags found; none missing except wildcard `the_doctor_*`, which is a glob); greps for the code, Help (qml/help/*.js), release-notes/DRAFT-next.md and the follow-ups file.

Legend: spec = statement exists with the user's answer; tests = tags exist; help = qml/help; notes = DRAFT-next.md.

| Item | Status | Merged (group) | Spec | Tests | Help | Notes | Evidence / open |
|---|---|---|---|---|---|---|---|
| T1 | DONE | diag-core, diag-ui, save-fix, save-worker | 01 S252 (line 746), S240 | S252 11 tags exist | getting_started.js:696,698 | DRAFT "Save Diagnostics shows its file list at once" | qml/DiagnosticsPrivacyBox.qml, os_win/src/diagnostics/privacy_cache.rs. SAVE-FIX2/SF3 touch Save Diagnostics (see list below). |
| T2 | PARTLY | priv (09:09) | 01 S132 (761), S240 (736) with `<Desktop>` | tests in os_win privacy_check/tests.rs and diagnostics/scrub_tests.rs (doubled-backslash case, line 255) | getting_started.js:726 | DRAFT "Privacy check finds the install folder in every form" | PRIV-FIX still running (tour/priv-fix has no commits yet); gap PRIVACY-PLACEHOLDER-PATH still open in 01 line 859 until it lands. |
| T3 | DONE | none (no code, by the user's word) | none needed | none | none | none needed | crash.log moved to the Recycle Bin by the lead (list T3). |
| T4 | PARTLY | names-doctor (09:03), names-fix (13:19) | 02 S151 (521), S154 | S151 has 6 tags, all exist (they are written with backticks in the page, so the first script missed them; names exist) | none for device names (modes.js is about mode names) | DRAFT "Device names lose their extra spaces" | core/src/naming.rs `clean`, app/src/device_history.rs uses it. 18 squeeze copies stay on `_OTHER_OWNERS` in test/unit/test_naming_rule.py:39-58. `ui/src/backends/hardware_host.rs` (a device-name path) still has its own squeeze (followups "Recorded, not in this build"). |
| T5 | DONE | names-doctor, names-fix | 01 S236 (732), S237, S233 ("Last run") | S236 has 11 tags (9 exact + glob `the_doctor_*`); doctor_checks/tests.rs:53 | getting_started.js:451 names the call only | DRAFT "The doctor names each check by what it looks at" | NAMES-FIX touches it (counted once, below). |
| T6 | DONE | w-app (wave 2) | 13 S147 (348) "isn't running ... Start the profile" | 2 of 3 tags exact, all exist | options_profile.js, osc.js, tools.js | DRAFT "Plain wording when a profile must be running" | app/src/test_mode/live.rs:353. Gap: claude/control-api-help.json:142 still says "Needs a Run." (regenerate after build, followups). |
| T7 | DONE | rowlookup (09:09), trace-ui, trace-fix | 01 S146 (667), 13 S124 (325) with qml/row_lookup.js | test/unit/test_row_lookup.py exists; core/ui trace tests name "<device> / Out-of-step check" (ui/src/trace_window/tests/rows.rs:74) | tools.js | DRAFT Fixes "The Out-of-step check could not be changed" | S124 uses the "(tests: ...)" form, not `[test: ...]`, so the page has no tag for row_lookup (nit). ROWLOOKUP-FIX is running (see list). |
| T8 | DONE | grow-scroll (09:03), grow-fix (13:19) | 09 S195 (596) | test/unit/test_scroll_bars_and_growing_text_qml.py (8 tests) | home_devices.js, tools.js | DRAFT "A list with more to scroll always shows its bar" (inside the Trace list line) | theme/GremlinStyle/ScrollBar.qml:17-20. GROW-FIX covers it. |
| T9 | DONE | no change (not a fault) | none needed | none | none | none | list says not a fault. |
| T10 | DONE | trace-ui, trace-fix | 01 S146 (4) | S146 1 exact tag; test/unit/test_trace_rows_qml.py, test/parity_ui/test_trace_tab.py | tools.js:1129 | DRAFT "The Trace tab list is easier to use" | qml/LiveLogTraceList.qml (new, 318 lines). Spec S146 has one test tag for four parts (thin). |
| T11 | DONE | trace-core, trace-ui | 01 S185 (805) | ui/src/trace_window/tests/rows.rs:345-375; S185 itself has no `[test:]` tag (0 tags) | tools.js:1135 | DRAFT "The State lines are folded" | ui/src/trace_window/fold.rs. Gap: S185 line has no test tag (tests exist in the ui crate). |
| T12 | DONE | trace-core | 01 S185 (3), S149 (2) | app/src/trace_program.rs:167 test text "Selected on the Trace tab: 1 plugged in · 1 not plugged in" | tools.js | DRAFT "One count of selected devices" | |
| T13 | DONE | no change | none needed | none | none | none | list says both filters stay. |
| T14 | DONE | diag-core, diag-ui | 01 S251 (745) | 9 tags exist | getting_started.js, home_devices.js, options_profile.js | DRAFT "Save Diagnostics is one tree" | SAVE-FIX/SAVE-FIX2/SF3 touch it. |
| T15 | DONE | diag-core, diag-ui | 01 S253 (747) | 8 tags exist | getting_started.js | DRAFT "Describe your issue in Save Diagnostics" | os_win/src/diagnostics/readme_top.rs. |
| T16 | DONE | diag-core, diag-fix | 01 S213 (709) | 14 tags exist | getting_started.js, tools.js | DRAFT "Trace for N minutes watches more" | os_win/src/diagnostics/trace_rows.rs. |
| T17 | DONE | diag-core, diag-running | 01 S254 (748) | 14 tags exist | getting_started.js:710 | DRAFT "A Running now file in the zip" | os_win/src/diagnostics/running_now.rs. SF3 (profile name only when "The open profile" selected) touches it. |
| T18 | DONE | not wanted, nothing to build | recorded in D-TOUR-2026-12-23 | none | none | none | |
| T19 | DONE | diag-core | 01 S251 (real size, pictures kept, screenshots in Suggested) | tour_tests.rs `the_screenshots_row_takes_every_picture` | getting_started.js | DRAFT "The saved zip's real size shows in the dialog" | `zip_estimate` in os_win/src/diagnostics/suggest.rs. Followups: zip_estimate's 5:1 for text kinds is a guess (DIAG-CORE). |
| T20 | DONE | logs-ui (09:25) | 01 S250 (744), S65 (599) | S65 5 tags exist; S250 tag form not parsed (1 tag); test/unit/test_debug_menu_log_files.py | options_profile.js, tools.js | DRAFT "Debug > Log Files... clears old logs" | qml/WindowLogFiles.qml, qml/main_commands.js. Open: LOGS-UI-LEFT gap (01 line 862); "Clear N Logs" grey, while 01 S140 says destructive buttons are red (followups, user decision). |
| T21 | DONE (with 2 notes) | w-qml, w-ui, w-app, w-core, w-help, w-docs, w-tests, word-guard | 13 S160 (361), glossary row 361 | test/unit/test_checkbox_words.py | none left (only encoder "ticks" in tools.js:1321, allowed) | DRAFT "Select and clear instead of tick and untick" | No tick wording left in QML strings or Help. Notes: (a) the guard scans text only, so data keys named `ticked` stay in `ui/src/drivers_model.rs:307`, `ui/src/reset_devices_model.rs:230`, `core/src/osc_device_model/tosc.rs:103`, hidhide_watch; S160 says "any other answer field named tick/ticked becomes selected", so if `window.read` shows these keys they break S160; (b) the S160 tag still reads "(not built yet: tour build wave 2 ...)". |
| T22 | DONE | diag-ui | 01 S253 | tags exist | getting_started.js | DRAFT "Show Zip File" | |
| T23 | DONE | trace-core, trace-fix | 01 S146 (2), 13 S87 (287) | 13 S87 tags are written with backticks; names exist as `rs:app::shell::diag_calls::tests::...` | tools.js | DRAFT "The Trace tab is live" | core/src/trace/control.rs `on_change`. |
| T24 | DONE | trace-core, trace-ui, trace-fix | 01 S146 (3), 13 S88, 02 S151 | tags exist; app/src/trace_targets/tree.rs:266 `"Unnamed device"` | tools.js | DRAFT "Unplugged devices show in the Trace tab" | |
| T25 | DONE | trace-ui | 01 S149 (1), 09 S196 | ui/src/trace_window.rs:523 `points_text` ("N of 19") | tools.js:1128 | DRAFT "The Points button stays one size" | |
| T26 | PARTLY | grow-scroll, grow-fix (13:19) | 09 S196 (597), 10 S81, 05 S159 | test_scroll_bars_and_growing_text_qml.py pins three of the four places (`test_the_user_named_texts_cut_with_dots_and_a_tool_tip` lists LibraryPageActive, SensitivityBottomBar, SensitivityHeader) | tools.js, getting_started.js mention tool tips | DRAFT "Long names no longer stretch buttons" | Fourth place, the Device Library Before page's output drop-down (`qml/LibraryBefore.qml:149-153`): it has `Layout.maximumWidth: Style.dp(360)` but no `elide` and no ToolTip with the full name, and no test pins it. theme/GremlinStyle/ComboBox.qml has no elide or ToolTip. S196 says every such control cuts with "..." and shows a tool tip. |
| T27 | DONE | the lead edited the user's settings (no code) | none needed | none | none | none | list says done 08:58. |
| T28 | PARTLY | logs-core, logs-ui (09:25), trace-core | 01 S248 (742), S249 (743), S250, S96, S100, S101, S112, S124, S149; 02 S115, S116; 13 S140 | S249 12 tags, S116, S140 tags exist; S248 and S250 have 1 tag each in a form the script did not parse; S124 (01) has no tag | options_profile.js, getting_started.js, tools.js (Options > Logs, crash dumps) | DRAFT "A new Options > Logs page", "Every log rotates while it is written", "More in the Log Files window", "Clear Log on the Trace tab..." | LOGS-FIX is running. Open: gap TRACE-COPIES-OPEN (01 line 862-ish: trace.log.1 vs "older copies to keep", waits for the user); the crash dump cap `logs/crash-dumps` (1-100, default 5) is built (core/src/log_file/limits.rs) but the user's quote left it out, so it is not approved (list T28). 01 S124 and S248 still carry "(not built yet ...)". Stale comment: app/src/watchdog.rs:14 "Options > General > Diagnostics". |
| T29 | DONE | w-qml, w-ui, w-app, w-help | glossary row 253; 13 S147, S160 | test_checkbox_words.py (also checks "Needs a Run", "No Run", "Start the Run") | none left | DRAFT "Plain wording when a profile must be running" | Greps find no "Needs a Run" / "Start the Run" in qml or native strings (one code comment, os_win/src/event_hook.rs:635). Stale: claude/control-api-help.json:142. |
| T30 | MISSING by design | not in this build (to-do 249; user 11:45: after this build) | claude/plans/2026-12-23-binding-flow.md | none | none | none | Not part of the tour build. |

## Counts

- DONE: 25 (T1, T3, T5, T6, T7, T8, T9, T10, T11, T12, T13, T14, T15, T16, T17, T18, T19, T20, T21, T22, T23, T24, T25, T27, T29; T3, T9, T13, T18, T27 need no code)
- PARTLY: 4 (T2, T4, T26, T28)
- MISSING: 0 of T1-T29; T30 is not part of the build by the user's word.

## Gaps (one line each: item, what is missing, where it goes)

1. T2: PRIV-FIX has no commit yet; gap PRIVACY-PLACEHOLDER-PATH stays open (01 line 859). Goes: tour/priv-fix, then close the gap.
2. T4: 18 other squeeze copies stay on the `_OTHER_OWNERS` list; `ui/src/backends/hardware_host.rs` (a device-name path) should use `naming::clean`; `core/src/history/helpers.rs` also strips braces (user question later). Goes: followups "Recorded, not in this build" (already listed) or a small NAMES batch.
3. T26: the Library Before output drop-down (`qml/LibraryBefore.qml:149`) has a width cap only, no "..." and no tool tip with the full name, and no test pins it. Goes: qml/LibraryBefore.qml plus the needle list in test/unit/test_scroll_bars_and_growing_text_qml.py.
4. T28: the crash dump cap (`logs/crash-dumps`) is built without the user's approval (his quote left it out). Goes: ask the user at the picture compare (followups "For the user") before it is released.
5. T28: TRACE-COPIES-OPEN waits for the user (trace.log.1 vs "Older copies to keep"). Goes: followups "For the user at the picture compare" (not yet listed there).
6. T28: LOGS-FIX running; stale comment `app/src/watchdog.rs:14`. Goes: followups (already listed as comment only).
7. T6/T29: `claude/control-api-help.json:142` still reads "Needs a Run."; the file also still holds `max_mb` twice (trace.set). Goes: regenerate with `tools/control_api_reference.py --refresh` after the build (followups already lists it).
8. T21: `ticked` data keys in `ui/src/drivers_model.rs:307`, `ui/src/reset_devices_model.rs:230`, `core/src/osc_device_model/tosc.rs:103`, `drivers/src/hidhide_watch` are not covered by the guard (it scans text only). Goes: decide whether they are "answer fields" (S160) or internal; if answer fields, rename and extend test_checkbox_words.py. Not listed in followups.
9. T21: the 13 S160 and S147 tags still read "(not built yet: tour build wave 2 ...)" though wave 2 is merged. Goes: the flip-the-tags step after the build (followups "Living documents").
10. T7: spec 13 S124 has no `[test: ...]` tag for `test/unit/test_row_lookup.py` (it uses a "(tests: ...)" form); T11: 01 S185 has no `[test:]` tag although tests exist (ui/src/trace_window/tests/rows.rs); 01 S248, S250 and S124 tag forms should be rechecked by the guard test. Goes: map page 01 and 13.
11. T10: S146 carries one test tag for four behaviours (list width, drag, tab, scroll lane); consider naming the QML/parity tests (test_trace_rows_qml.py, test_trace_tab.py). Goes: map page 01 S146.
12. "(not built yet: tour build wave 1)" tags remain on 18 statements in 01, 3 in 13, and one each in 10, 05 and 02, plus gap TOUR-2026-12-23-UNBUILT. Goes: flip after the build and picture compare (followups already lists it).
13. Followup open items not tied to one T: Log Files "Clear N Logs" grey vs 01 S140 red; Input Tester pointer line is plain text, not the link; description box position; SF3 question 5; the tool tip delay decision (all in followups "For the user at the picture compare").

## Fixes running now that touch an item (do not count twice)

- NAMES-FIX: T4, T5 (branch tour/names-fix, merged into mem/tools 13:19, 8bc2a4e03).
- GROW-FIX: T8, T26 (tour/grow-fix, merged 13:19, 2f09e4234; the 13:20 Records commit logs its timing row).
- SAVE-FIX2 and SF3: T-Save Diagnostics group = T1, T14, T15, T17, T19, T22 (tour/save-fix merged 13:08; tour/save-fix2 sits at the merge commit with no own commits yet; SF3 is the profile-name rule for state.txt / Running now, question 5 asked 13:11).
- ROWLOOKUP-FIX: T7 (tour/rowlookup-fix has no commits of its own beyond a Records commit).
- LOGS-FIX: T28, T20 (tour/logs-fix has no commits yet).
- PRIV-FIX: T2 (tour/priv-fix has no commits yet).
- Also present, not in the brief's list: TESTS-GAP, LIVING-DOCS, MAP-KEEPER worktrees (map-keeper merged 13:20).
