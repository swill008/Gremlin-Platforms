# Tour build: follow-ups from the group reports (lead's list)

## Lead wiring at the merges
- After wave 2: the USER trace line kind word "tick" (core/src/trace_user.rs UserKind::Tick, sent by theme/Gremlin/Menus/commands.js) is read on the Trace tab; rename it to "select" in both together (W-CORE note; T21).
- After DIAG round 4 merges: one agent moves the whole Save gathering (device exports, History, module files, Windows Event Log) onto the save worker; the window shows progress (user 11:24, 4 a; spec S212 changed in 42b21bde7).
- DIAG merge: S254 (user "approved" 2 a, 10:46): the Running now State section writes the open profile's name and path only when The open profile is selected; otherwise "a profile is open" and whether it is running. Code in os_win running_now.rs / app diag_source/running.rs after DIAG-RUNNING2, with a test.
(app tests: run with --features gremlin_app/qt, or most of them are not built)
- Final merge: `ui/src/backends/diagnostics/tests.rs:446` Device literal gets `connected: true, last_seen: None`; `TracerControl::all_devices` (ui/src/backends/diagnostics.rs) skips devices with `connected == false` (TRACE-FIX notes 1, 2).
- TRACE merge: `trace_program::set_connected_devices` after `set_open_profile` in app/src/shell/program/screens.rs (code ready in wire_connected.rs.txt).
- LOGS merge: `.with_last_run(...)` on `RustDiagnosticsBackend::new` in app/src/shell/program/install.rs plus `last_run_clean()` in app/src/previous_run.rs (DIAG-UI note 5).
- LOGS-CORE must register global/logs/trace-max-mb, max-mb, copies, crash-dumps (TRACE-CORE note 1, LOGS-UI); check the keys agree.
- Regenerate claude/control-api-help.json and control-api-reference.md (trace.set lost max_mb).
- Program map README counts (+1 gap DIAG-UI-NEEDS-CORE, LOGS-UI-LEFT, others).
- Flip "(not built yet: tour build wave 1)" spec tags after the build and the picture compare.

## Living documents before any install
- Help pass (with the box's help findings): qml/help/options_profile.js line 78 lists Diagnostics under General; it is on Options › Logs now (LIVING-DOCS 13:20). The control API reference (claude/control-api-reference.md, control-api-help.json) is stale after the renamed ids and trace.set losing max_mb: postbuild.sh step 6 regenerates it.
- After the build and picture compare: flip the "(not built yet: tour build ...)" tags (the box's spec-vs-code list), close the gaps now merged (DOCTOR-FALSE-OK, NAMES-DEVICE-HISTORY and the other "awaiting merge" ones), then set the README Gaps column from a full recount by its own rule (GAP-COUNT 13:05: 139 open against 135 shown, per-page lists and the arguable calls in E:\Claude\claude\s\386170182178\scratchpad\gap_count.md; copy that file into claude/audits/ with the pass).
- Help: qml/help/options_profile.js line 78 lists Diagnostics under General; Help needs Options › Logs and Log Files… (LOGS-UI).
- app/src/watchdog.rs module comment says "Options > General > Diagnostics" (comment only).
- core/src/doctor.rs doc-comment example "Data folders inside the data folder" (NAMES-DOCTOR, cosmetic).

## For the user at the picture compare
- NAMES-FIX (13:18): the wider naming guard found more squeeze copies, now on its allow list (core history/helpers.rs, profile_xml.rs, search_tags.rs, os_win event_extract/rules.rs). history/helpers.rs also strips braces, so moving it onto naming::clean changes what History shows: a question for the user later, not part of this build. device_class/tests.rs keeps its own squeeze (test code).
- Question 5 (asked 13:11): SF3, state.txt names the open profile's file ("Profile: Hornet.xml, running") when The open profile is not selected. SF4 (pictures and .gmap exports unchecked): stays as it is (user 13:10), recorded in D-TOUR-2026-12-23.
- Small decision by the lead: the Log Files window's two tool tips lost their own 500 ms delay and use the shared tool tip delay (test_one_tooltip; behaviour, not wording; the Linux helper flagged it).
- ~~Spec 01 S149 Clear Log wording~~: answered 10:46 (1 a), S149 updated in 12edbeb28.
- The Trace tab's "Log file settings" link opens Options and pulses the trace size row (TRACE-FIX).
- Clear N Logs is grey as in picture 7, while 01 S140 says every destructive button is red (LOGS-UI).
- The Input Tester's pointer line is plain text, not the link in picture 8 (the tester can't open Options) (LOGS-UI).
- The "Please describe your issue here" box sits below the privacy box and above "Trace for"; no picture shows it (DIAG-UI).
- GROW-SCROLL: the ellipsis and tool tip on Sensitivity Remove and Library Replace, the Trace list's bar lane.

## Recorded, not in this build
- qmllint (Linux helper, 2026-12-23): qml/DisabledReason.qml:20 a target property shadows the handler's own; qml/ListAppearancePanel.qml:696 a raw line break in a string literal (both older than today, nits).
- NAMES-DOCTOR: 15 squeeze copies in other owners' files, pinned in test_naming_rule.py _OTHER_OWNERS; hardware_host.rs:442 should use naming::clean.
- ROWLOOKUP: 30 other QML files keep their own name compares (ratchet NOT_MOVED_YET); theme/Gremlin/Menus/commands.js matchRow could use row_lookup.js; a live "no two rows with one name" test for the Trace tree belongs with TRACE-UI.
- DIAG-CORE: zip_estimate's 5:1 for text kinds is a guess.
