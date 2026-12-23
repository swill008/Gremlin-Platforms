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

## Queued for agents (13:27), start when the owner is free
- After SAVE-FIX2: SF3 code (5 a), the countdown traces no stick when the only selected device is unplugged (box trace.md: choice.rs:57 vs switches.rs:50), and the box diag.md should-fix list (listing waits for exports/Event Log/Running now before showing files, S252; a failed listing never shows its reason; the older-copy rule hides -before-/.old/.bak profiles and exports from Suggested; Running now read when not chosen; weak tests).
- After DOCTOR-FIX: the doctor line reads "Last run · Last run: ..." and core hard-codes "previous-run": rename the registration at previous_run.rs:221-222 (box names-fix.md should-fix 2).
- After LOGS-FIX: WindowLogFiles.qml:335 passes a shown name to a row action.
- After LEFTOVERS: GROW-FIX2 (box grow-fix.md): the bar draws over row content; SensitivityWindow.qml:727 keeps its own policy; the growth guard still passes text: win._axisName, modelData.name and model: names, skips DangerButton and Switch, and takes Layout.fillWidth / preferredWidth as a limit.
- After SAVE-FIX2, TRACE-FIX3 and HELP-FIX: subject splits the box suggested (ui backends/diagnostics/tests.rs 1,360; core trace/tests.rs 1,266; qml/help/tools.js 1,460 near the 1,500 limit).
- With the Linux build answer: portability fixes the box found (actions/src/validity.rs:676 #[path] inside mod tests; drivers/src/lib.rs:38 real_mode_tests needs cfg(all(test, windows))). host_golden passes on the PC (check 9), so its Linux failure is not a Windows bug.
- For the user at the picture compare: two small caps GROW-SCROLL added that nobody asked for (Library Before output drop-down 360 dp, a case shown to be a false alarm; ControlFindBar find-type drop-down 240 dp); "the previous run's copies" cannot be told apart because logs rotate by size, and -before- copies are never Suggested even after an unclean run (box diag.md); the crash-dump cap (logs/crash-dumps, 1-100, default 5) was built though the approval quote does not name it; TRACE-COPIES-OPEN (whether trace.log follows Older copies to keep); the Options window title grew 6 characters (screenshot).

- After TICK-KEYS2 (it holds the Screen Saver QML): ROWLOOKUP-FIX2 (box rowlookup-fix.md): WindowScreenSaverMode.qml:455 device.choose passes _cell.device.name and :410-411 ignore has no key for programs; the click-guard regex misses both (row: on the line after _act(); commands.js:722-730 runOwn now swallows every exception, not only refusals (catch refusals only, rethrow the rest); row_lookup.js choices can list a name that finds another row, and test_choices_list_a_key_where_the_name_is_shared pins it; raw groupKey forms like open|p are not_found now.
- After LOGS-FIX and TRACE-FIX3 (box threads.md, glossary.md): rotate() runs on every log line on every thread while a held-open log keeps failing (S1: check LOGS-FIX backs off); check and list workers have the SF1 panic gap (S2, diagnostics_model.rs:316-322, 522-537: SAVE-FIX3 area); .gmap exports are built under the open profile's lock while the window thread waits with no limit (S3: diag_source.rs, pack_owners.rs, profile_host.rs); the Trace device tree reads device-history.log and the Library on the window thread (S4: TRACE-FIX3 item 4); the description box starts one thread per key press (description.rs:30-43); words: LiveLogTraceList.qml:222 "not plugged in" vs glossary "Not connected", log_files_window.rs:530 "The selected file (2 MB) go to", LiveLogTrace.qml:490 tooltip "click", DRAFT-next.md:91 "Unplugged devices", "recognised" and "greyed" in the notes.
- For the user later: the glossary has no sentence form for "start the profile" (about 12 strings use it; box glossary.md).

- Next free build folder: PRIV-FIX2 (box priv-fix.md): the USB serial rule flags any three-part capitalised backslash text (ROOT\HIDCLASS\0000, HKLM\SYSTEM\..., DCS\Config\...): only real instance ids; "version" joined to a word (DriverVersion 2.1.9.1, "programVersion": "1.4.0.2") is flagged again as an address; hex words (ab::cd, dead::beef) count as IPv6 and fd12::5. at a sentence end is missed; the drive-root scrub test passes on the old code; LocalAppData, Favorites and Links are not known folders. The scrub still writes USB serials into the zip and the check warns: that matches S240 (the check flags them; the scrub is for user names).
- After SAVE-FIX3 (box save-fix2.md): check SAVE-FIX3 covered SF3 in trace.log too (the tracer writes the profile name whenever tracing turns on with a profile open, core trace/control.rs:193-210, app trace_program.rs:59-63; S254 5 a covers Program snapshot lines in the zip); five doc comments still name save_checked (now save_checked_files); the bundle collect is no longer cut off at DEFAULT_TIMEOUT (put the bound back: bounded waits) and the window count is a 3 s hop that gives 0 when the window is busy; the_hold_is_released_after_running_now_and_before_the_dialog_is_told passes on the old logic and the panic test clears busy by hand (make both prove their names). Map: 01-app-shell.md:280,466,467 still say support.bundle collects on the window thread and name read_running_now; map entries for SAVE-FIX2's new files and 5 tests.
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
