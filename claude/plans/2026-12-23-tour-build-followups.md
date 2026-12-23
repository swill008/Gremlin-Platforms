# Tour build: follow-ups from the group reports (lead's list)

## Lead wiring at the merges
(app tests: run with --features gremlin_app/qt, or most of them are not built)
- Final merge: `ui/src/backends/diagnostics/tests.rs:446` Device literal gets `connected: true, last_seen: None`; `TracerControl::all_devices` (ui/src/backends/diagnostics.rs) skips devices with `connected == false` (TRACE-FIX notes 1, 2).
- TRACE merge: `trace_program::set_connected_devices` after `set_open_profile` in app/src/shell/program/screens.rs (code ready in wire_connected.rs.txt).
- LOGS merge: `.with_last_run(...)` on `RustDiagnosticsBackend::new` in app/src/shell/program/install.rs plus `last_run_clean()` in app/src/previous_run.rs (DIAG-UI note 5).
- LOGS-CORE must register global/logs/trace-max-mb, max-mb, copies, crash-dumps (TRACE-CORE note 1, LOGS-UI); check the keys agree.
- Regenerate claude/control-api-help.json and control-api-reference.md (trace.set lost max_mb).
- Program map README counts (+1 gap DIAG-UI-NEEDS-CORE, LOGS-UI-LEFT, others).
- Flip "(not built yet: tour build wave 1)" spec tags after the build and the picture compare.

## Living documents before any install
- Help: qml/help/options_profile.js line 78 lists Diagnostics under General; Help needs Options › Logs and Log Files… (LOGS-UI).
- app/src/watchdog.rs module comment says "Options > General > Diagnostics" (comment only).
- core/src/doctor.rs doc-comment example "Data folders inside the data folder" (NAMES-DOCTOR, cosmetic).

## For the user at the picture compare
- Spec 01 S149 says Clear Log is "disabled when there is no trace file"; it is now disabled whenever trace.log is empty, also when only trace.log.1 exists (lead's small decision; spec text needs the user's word).
- The Trace tab's "Log file settings" link opens Options and pulses the trace size row (TRACE-FIX).
- Clear N Logs is grey as in picture 7, while 01 S140 says every destructive button is red (LOGS-UI).
- The Input Tester's pointer line is plain text, not the link in picture 8 (the tester can't open Options) (LOGS-UI).
- The "Please describe your issue here" box sits below the privacy box and above "Trace for"; no picture shows it (DIAG-UI).
- GROW-SCROLL: the ellipsis and tool tip on Sensitivity Remove and Library Replace, the Trace list's bar lane.

## Recorded, not in this build
- NAMES-DOCTOR: 15 squeeze copies in other owners' files, pinned in test_naming_rule.py _OTHER_OWNERS; hardware_host.rs:442 should use naming::clean.
- ROWLOOKUP: 30 other QML files keep their own name compares (ratchet NOT_MOVED_YET); theme/Gremlin/Menus/commands.js matchRow could use row_lookup.js; a live "no two rows with one name" test for the Trace tree belongs with TRACE-UI.
- DIAG-CORE: zip_estimate's 5:1 for text kinds is a guess.
