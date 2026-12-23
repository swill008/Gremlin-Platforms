# Where the program deals with log files today (2026-12-23, tour list T28)

The user asked (2026-12-23) for every place that deals with log files, so that it can all be gathered in one place and other places point there ("see Options for log file settings"). Two read-only agents listed it, FIND-LOGUI (screens, menus, Options, Input Tester) and FIND-LOGHELP (Help, glossary), at 07:29-07:30. The kinds are: manage_files (sizes, copies, clearing, opening the folder or a file), read_logs (viewing lines), what_is_logged (levels and switches) and explains_files (text about the files).

| Kind | Where | What | File |
|---|---|---|---|
| explains_files | Glossary: Input Tester's own log file | "Tester log (file tester.log, one older copy tester.log.1)" | `claude/glossary.md:51` |
| explains_files | Glossary: Save Diagnostics dialog sentence | "This saves one zip to send with a problem report. Tick what goes in it." | `claude/glossary.md:275` |
| explains_files | Glossary: Save Diagnostics trace-first tick | "Trace for [2] minutes first, then save" | `claude/glossary.md:266` |
| explains_files | Glossary: The log window (Debug menu) | "Live Log Reader, tabs Config / Debug / Input Monitor / Trace" | `claude/glossary.md:21` |
| explains_files | Glossary: Windows errors part | "Windows errors (unticked by default)" read into a Save Diagnostics part | `claude/glossary.md:359` |
| explains_files | Glossary: privacy check row | "privacy check (counts per kind, first few lines); the list of files with their sizes" | `claude/glossary.md:360` |
| explains_files | Glossary: recent events row | "recent events (in the zip as recent-window-events.txt; written out after a Not responding dump)" | `claude/glossary.md:232` |
| explains_files | Glossary: state snapshot row | "state snapshot (the trace's State lines; state.txt in Save Diagnostics)" | `claude/glossary.md:351` |
| explains_files | Glossary: the zip of logs for a problem report | "Save Diagnostics...; a tick per part ... done: Diagnostics saved to [path]" | `claude/glossary.md:22` |
| explains_files | Help > Getting Started > Error messages | "writes the details to system.log in the logs folder. ... crash.log in the same folder records where it stopped." | `qml/help/getting_started.js:671` |
| explains_files | Help > Getting Started > Error messages | "Earlier crashes are kept in crash.log. Save Diagnostics collects system.log, crash.log and the other files" | `qml/help/getting_started.js:672` |
| explains_files | Help > Getting Started > Save diagnostics | "A crash dump (a .dmp file) is never added to the zip, because it can hold file names and profile data." | `qml/help/getting_started.js:717` |
| explains_files | Help > Getting Started > Save diagnostics (Windows errors tick) | "...blue screens and the names and dates of crash dump files" | `qml/help/getting_started.js:710` |
| explains_files | Help > Getting Started > Save diagnostics for a problem report | "the program's logs, with trace.log when you have used Tracing, the device history and what the program saw at its last starts" | `qml/help/getting_started.js:700` |
| explains_files | Help > Getting Started > start failure (could not start box) | "The details name the kind of error, show the last lines of the error and give the logs folder." | `qml/help/getting_started.js:638` |
| explains_files | Help > Options > Diagnostic logs (topic intro) | "The program writes what it does to log files. They help when you report a problem." | `qml/help/options_profile.js:283` |
| explains_files | Help > Tools > Input Tester log file | "it writes tester.log in the tester folder of the program's data folder." | `qml/help/tools.js:530` |
| explains_files | Help > Tools > Input Tester log file (Save Diagnostics) | "Save Diagnostics includes the tester's logs, what this program expects it to see and its last result." | `qml/help/tools.js:535` |
| explains_files | Help > Tools > Input Tester log file (rotation) | "The log grows up to 1 MB. Then one older copy, tester.log.1, is kept." | `qml/help/tools.js:531` |
| explains_files | Help > Tools > Live Log Reader > Debug tab (qt.log rotation) | "At start-up, qt.log moves to qt.log.1 once it's over 1 MB. It grows by at most 5 MB a session." | `qml/help/tools.js:1064` |
| explains_files | Help > Tools > Trace (Save Diagnostics) | "Save Diagnostics... includes trace.log." | `qml/help/tools.js:1147` |
| explains_files | Help > Tools > Trace (where lines go, rotation) | "The lines go to trace.log in the Logs folder. At its Max size, the program keeps one older copy, trace.log.1." | `qml/help/tools.js:1142` |
| explains_files | Help > Tools > Trace rows (slow program advice) | "turn Tracing on ... Then choose Help > Save Diagnostics... and send the zip." | `qml/help/tools.js:1218` |
| explains_files | Help > Tools > trace (let it happen again) | "Let it happen again, then send trace.log, or use Save Diagnostics." | `qml/help/tools.js:1021` |
| explains_files | Help, Getting started: Save diagnostics topic | how to save the zip; lists logs with trace.log; says a crash dump (.dmp) is never added; Windows errors part names crash dump file names | `qml/help/getting_started.js:678,685-717,770` |
| explains_files | Help, Getting started: the command-line table | --memory-lines row (tester.log); gremlin-ctl support bundle row (diagnostics zip); gremlin-ctl call crash.list row (crash dumps, crash.log, system.log | `qml/help/getting_started.js:387,446,452` |
| explains_files | Help, Getting started: troubleshooting | system.log in the logs folder (blocked outputs); start-failure box gives the logs folder; unexpected error goes to system.log, crash.log records a sud | `qml/help/getting_started.js:584,638,671-673` |
| explains_files | Help, Input Tester | Logs tab list (tester.log, trace.log, system.log, dill_debug.log); tester.log written in the tester folder, grows to 1 MB then tester.log.1 kept; Save | `qml/help/tools.js:510-512,530-535` |
| explains_files | Help, Live Log Reader | Config Clear Log; Debug tab logs (system.log, user.log, event.log, qt.log), Clear Log, Log When Not Responding, qt.log moves to qt.log.1 over 1 MB and | `qml/help/tools.js:1041-1084` |
| explains_files | Help, Live Log Reader, Trace tab | Max size (trace.log, 1 to 1000 MB, 5 MB first), Clear Trace File…, Show Trace File, trace.log in Logs folder with one older copy trace.log.1, Save Dia | `qml/help/tools.js:1021,1131-1147` |
| explains_files | Help, Live Log Reader, Trace tab rows | mentions of Save Diagnostics zip, perf.memory, qt.log limit, trace.log only (not Live) for traces and OSC lines | `qml/help/tools.js:1218,1247,1265,1269,1291,1328` |
| explains_files | Help, Logical device | loop notice: one warning goes to user.log | `qml/help/logical_device.js:333` |
| explains_files | Help, Options (profile) | last two checks also write a warning to user.log | `qml/help/options_profile.js:449` |
| explains_files | Help, Options (profile/Diagnostics) | Diagnostic logs topic: log files written, Off keeps errors in system.log, Log When Not Responding writes to system.log, logs folder change takes effec | `qml/help/options_profile.js:78,283-302,368` |
| explains_files | Input Tester, Logs tab, note line | tester.logNote text (last 512 KB only, file not found, kept in memory only; from Rust) | `qml/tester/LogsView.qml:180-193` |
| explains_files | Live Log Reader, Config tab | path label showing the file path of logs.txt (_log.path) above the view | `qml/DialogLiveLog.qml:565` |
| explains_files | Live Log Reader, Debug tab, line above view | "Live: every line the program logs, as it happens (the files keep the Diagnostic logs level)" / "Live stopped. Showing this session." / the log file p | `qml/DialogLiveLog.qml:696-699` |
| explains_files | Live Log Reader, Trace tab, options popup | note "Up to N MB kept: trace.log plus one older copy" | `qml/LiveLogTrace.qml:383-384` |
| explains_files | Live Log Reader, Trace tab, status bar | "In Save Diagnostics" | `qml/LiveLogTrace.qml:919` |
| explains_files | Live Log Reader, Trace tab, toolbar | tooltip on the clear-view button: "Empty this view (trace.log keeps every line)" | `qml/LiveLogTrace.qml:314` |
| explains_files | Save Diagnostics dialog, file preview | files list title, file names and sizes, check rows, 'more' line and hint, all from the Rust preview (filesTitle, name, size, checkTitle, more, hint) | `qml/DialogSaveDiagnostics.qml:156,186,193,226,297,309` |
| explains_files | Save Diagnostics dialog, top note | "This saves one zip to send with a problem report. Tick what goes in it. Your user name and computer name are replaced by <user name> and <computer na | `qml/DialogSaveDiagnostics.qml:122` |
| manage_files | Glossary: File pickers row | "Choose Logs Folder" (file picker title) | `claude/glossary.md:140` |
| manage_files | Glossary: Trace row | "trace.log; Clear Trace File... (empties trace.log and deletes trace.log.1, asks first); Max size (rolls over to trace.log.1: 1-1000 MB)" | `claude/glossary.md:32` |
| manage_files | Help > Getting Started > gremlin-ctl commands | "gremlin-ctl support bundle ... Saves the same diagnostics zip as Save Diagnostics, in the program's diagnostics folder" | `qml/help/getting_started.js:446` |
| manage_files | Help > Options > Change where files are kept | "A change to the logs folder (Show me) takes effect at the next start." | `qml/help/options_profile.js:368` |
| manage_files | Help > Options > Diagnostic logs (notes) | "A change to the logs folder takes effect at the next start." | `qml/help/options_profile.js:302` |
| manage_files | Help > Tools > Trace options (Clear Trace File) | "Clear Trace File... deletes trace.log and its older copy after asking you, and clears the view." | `qml/help/tools.js:1132` |
| manage_files | Help > Tools > Trace options (Max size) | "Max size sets how big trace.log may grow, from 1 to 1000 MB (5 MB at first)." | `qml/help/tools.js:1131` |
| manage_files | Help > Tools > Trace options (Show Trace File) | "Show Trace File opens trace.log." | `qml/help/tools.js:1134` |
| manage_files | Help menu | menu item "Save Diagnostics…" (search keywords "zip logs report problem support") | `qml/main_commands.js:227` |
| manage_files | Input Tester, Logs tab, toolbar | button "Open folder" (shown when tester.logFolder is set) | `qml/tester/LogsView.qml:164-169` |
| manage_files | Live Log Reader, Config tab | button "Clear Log" (clears logs.txt after asking; action id liveLog.config.clearLog; asks via Confirm at line 244 with action "Clear Log") | `qml/DialogLiveLog.qml:135,244,584` |
| manage_files | Live Log Reader, Debug tab | button "Show Log File" (only after Live stopped; disabled reason "Only after Live has stopped.") | `qml/DialogLiveLog.qml:156,706` |
| manage_files | Live Log Reader, Debug tab, bottom right | red button "Clear Log" (shown as "Clear View" for a Live session; disabled reason "Pick one log first; All logs is not cleared at once.") | `qml/DialogLiveLog.qml:164-166,783` |
| manage_files | Live Log Reader, Debug tab, bottom right | button "Open Logs Folder" | `qml/DialogLiveLog.qml:168,790` |
| manage_files | Live Log Reader, Debug tab, bottom right | button "Save Feed…" (only for a Live session; disabled reason "Only a Live session can be saved.") | `qml/DialogLiveLog.qml:170-174,801` |
| manage_files | Live Log Reader, Debug tab, bottom right | button "Save Diagnostics…" (same as Help menu item) | `qml/DialogLiveLog.qml:176,808` |
| manage_files | Live Log Reader, Trace tab, confirmation question | title "Clear Trace File", text "This deletes trace.log and its older copy, trace.log.1.", red button "Clear Trace File" | `qml/LiveLogTrace.qml:68-72` |
| manage_files | Live Log Reader, Trace tab, error box | "The program couldn't clear the trace file: <error>. Close any program that has it open, then try again." | `qml/LiveLogTrace.qml:706` |
| manage_files | Live Log Reader, Trace tab, options popup | "Max size" label with MB box (1 to 1000 MB) | `qml/LiveLogTrace.qml:372-380` |
| manage_files | Live Log Reader, Trace tab, options popup | heading "Trace file" with detail text (_root.view.fileDetail, from Rust) | `qml/LiveLogTrace.qml:396-399` |
| manage_files | Live Log Reader, Trace tab, options popup | red button "Clear Trace File…" with tooltip "Delete trace.log and its older copy (asks first)" (disabled reason "There is no trace file.") | `qml/LiveLogTrace.qml:406-409 (action DialogLiveLog.qml:204-2` |
| manage_files | Live Log Reader, Trace tab, status bar | file status label (_root.view.fileText, from Rust, e.g. "trace.log 2.0 MB of 5 MB (one older copy kept)") | `qml/LiveLogTrace.qml:913-915` |
| manage_files | Live Log Reader, Trace tab, toolbar | button "Show Trace File" | `qml/LiveLogTrace.qml:319 (action DialogLiveLog.qml:203)` |
| manage_files | Options page (Rust-built rows) | the "Logs folder" row with its picker (kind log, "Choose Logs Folder"); the row label and Log When Not Responding row come from the Rust option list,  | `qml/ConfigGroup.qml:210,261-266` |
| manage_files | Save Diagnostics dialog (title) | title "Save Diagnostics" and file-picker title "Save Diagnostics" | `qml/DialogSaveDiagnostics.qml:34,419` |
| manage_files | Save Diagnostics dialog, bottom | "Save…" button, total size text, "Saving…", result message, "Close" | `qml/DialogSaveDiagnostics.qml:370,376,387,397,407` |
| manage_files | Save Diagnostics dialog, parts list (Logs part is here) | tick-boxes with part labels and sizes, shown from the Rust model (modelData.label / modelData.size); the logs part label and size come from native cod | `qml/DialogSaveDiagnostics.qml:139,145` |
| read_logs | Glossary: Input Tester's log view | "tabs Devices and Logs; Log picker: Tester log (tester.log), Gremlin trace.log, Gremlin system.log, DirectInput reader (dill_debug.log); Follow, Find, | `claude/glossary.md:50` |
| read_logs | Glossary: Watching every log line as it happens | "Live ... All logs in the Log list; Start empty, Clear View, Save Feed..., Show Log File" | `claude/glossary.md:23` |
| read_logs | Help > Getting Started > a controller output does not work (still stuck) | "look in system.log in the logs folder. It notes each blocked output once. Logs folder ... in Options tells you where" | `qml/help/getting_started.js:584` |
| read_logs | Help > Getting Started > gremlin-ctl commands (crash.list) | "Lists the crash dumps, the lines of crash.log and the panic lines of system.log, newest first" | `qml/help/getting_started.js:452` |
| read_logs | Help > Tools > Input Tester > Logs tab (Log picker) | "Tester log (tester.log): each device the tester tried to open, and what happened." | `qml/help/tools.js:510` |
| read_logs | Help > Tools > Input Tester > Logs tab (Log picker) | "Gremlin trace.log and Gremlin system.log: this program's trace and system log." | `qml/help/tools.js:511` |
| read_logs | Help > Tools > Input Tester > Logs tab (Log picker) | "DirectInput reader (dill_debug.log): the log of the part that reads your sticks." | `qml/help/tools.js:512` |
| read_logs | Help > Tools > Live (Show Log File) | "If you stop Live, the lines stay on screen. Show Log File goes back to the file." | `qml/help/tools.js:1084` |
| read_logs | Help > Tools > Live Log Reader > Debug tab (Qt tab) | "Qt (qt.log): messages from the program's window toolkit, each with the time." | `qml/help/tools.js:1046` |
| read_logs | Help > Tools > Live Log Reader > Debug tab (log tabs) | "Debug shows the diagnostic logs in the Logs folder. System (system.log) ... Scripts (user.log) and Events (event.log)" | `qml/help/tools.js:1043` |
| read_logs | Input Tester, Logs tab, status/empty text | tester.logStatus text with "Following"; "No warnings in this log." / "This log is empty." | `qml/tester/LogsView.qml:272,291` |
| read_logs | Input Tester, Logs tab, toolbar | label "Log" and a picker listing the sources (tester.log, Gremlin trace.log, Gremlin system.log, dill_debug.log; labels from tester.logSources) | `qml/tester/LogsView.qml:67-79` |
| read_logs | Input Tester, Logs tab, toolbar | "Follow" switch, "Find…" box with line count, "Show" picker (All / Warnings), "Copy" button | `qml/tester/LogsView.qml:80-163` |
| read_logs | Live Log Reader, Debug tab | Log box choices "All logs", "System", "Scripts", "Events" (and "Qt" in a second list); label "Log" | `qml/DialogLiveLog.qml:624,639-649` |
| read_logs | Live Log Reader, Debug tab | Show box (level filter) label "Show" | `qml/DialogLiveLog.qml:657` |
| read_logs | Live Log Reader, Debug tab, Live switch | "Live" and "Start empty" toggles with tooltip "Clears the view when Live starts." (about the view, mentions no file; kept for context) | `qml/DialogLiveLog.qml:138,141,614-619` |
| read_logs | Live Log Reader, Debug tab, big-file row | "Showing the last N KB of a large file." and button "Load Whole File" (disabled reason "The whole file is shown already.") | `qml/DialogLiveLog.qml:160,724,731` |
| read_logs | Live Log Reader, Debug tab, status text | "No file yet" / "N entries" / "N of M entries" | `qml/DialogLiveLog.qml:711` |
| what_is_logged | Debug menu | command "Save Window State" (comment: writes main window state to system.log; no shown log words) | `qml/main_commands.js:206` |
| what_is_logged | Glossary: How much the program writes to its log files | "Diagnostic logs (Off / ALL / Info / Warning / Error)" | `claude/glossary.md:26` |
| what_is_logged | Glossary: Logical Device loop row | "notice and user-log warning ... once per Run" | `claude/glossary.md:110` |
| what_is_logged | Glossary: Screen Saver Mode journal row | "the journal (file devices.json ...); each device's state as the log shows it" | `claude/glossary.md:226` |
| what_is_logged | Glossary: Tracing OSC row | "(repeated; further lines not shown until the next Run)" error-line capping in the trace | `claude/glossary.md:36` |
| what_is_logged | Glossary: Writing the main window's state to system.log | "Save Window State (Debug menu; also in the Save Diagnostics zip as window-state.txt)" | `claude/glossary.md:231` |
| what_is_logged | Glossary: Writing where the program is stuck | "Log When Not Responding (Options > Diagnostics; off by default)" | `claude/glossary.md:27` |
| what_is_logged | Glossary: changed layout row | "changed layout (system.log and Trace EVENT ...)" | `claude/glossary.md:55` |
| what_is_logged | Glossary: control from other programs row | mentions system log lines "API: <call> ..." (log line wording only) | `claude/glossary.md:30` |
| what_is_logged | Help > Getting Started > Error messages (unclean end) | "The next start then writes one warning to system.log with that run's start time and the newest crash dump." | `qml/help/getting_started.js:673` |
| what_is_logged | Help > Getting Started > command-line table (gremlin-ctl / --memory-lines) | "writes the process and window memory lines to tester.log at each window it opens and closes" | `qml/help/getting_started.js:387` |
| what_is_logged | Help > Getting Started > gremlin-ctl commands (program.dump) | "program.dump writes a crash dump on request" | `qml/help/getting_started.js:456` |
| what_is_logged | Help > Logical Device > loop between controls | "one warning goes to user.log" | `qml/help/logical_device.js:333` |
| what_is_logged | Help > Options > (warnings list) | "The last two also write a warning to user.log." | `qml/help/options_profile.js:449` |
| what_is_logged | Help > Options > Diagnostic logs (Log When Not Responding) | "when the program freezes for 5 seconds, it writes where it got stuck to system.log" | `qml/help/options_profile.js:293` |
| what_is_logged | Help > Options > Diagnostic logs (levels) | "Off: nothing except errors, which still go to system.log." (levels list lines 286-292) | `qml/help/options_profile.js:287` |
| what_is_logged | Help > Options > General (section overview) and Diagnostics line | "Diagnostics: Diagnostic logs and Log When Not Responding. See Diagnostic logs" | `qml/help/options_profile.js:78` |
| what_is_logged | Help > Tools > Input Tester log file (memory lines) | "the tester writes MEMORY lines to tester.log at each window it opens and closes ... Without --gremlin-dir, it writes nothing" | `qml/help/tools.js:534` |
| what_is_logged | Help > Tools > Live (red button) | "shows every line the program logs as it happens, at full detail. The files keep the Diagnostic logs level." | `qml/help/tools.js:1072` |
| what_is_logged | Help > Tools > Live Log Reader > Debug tab (Diagnostic logs control) | "Diagnostic logs, at the bottom of the tab, sets what gets written. It's the same setting as in Options." | `qml/help/tools.js:1052` |
| what_is_logged | Help > Tools > Live Log Reader > Debug tab (Log When Not Responding) | "system.log records when the program stops responding for 5 seconds." | `qml/help/tools.js:1059` |
| what_is_logged | Help > Tools > Red debug mode | "red frame and a DEBUG badge ... while Diagnostic logs is ALL, Live runs or Tracing is on" | `qml/help/tools.js:1340` |
| what_is_logged | Help > Tools > Trace OSC | "OSC lines go only to the Trace tab and trace.log, never to Live." | `qml/help/tools.js:1328` |
| what_is_logged | Help > Tools > Trace rows (Memory row) | "The lines go to qt.log, not the trace, within its size limit." | `qml/help/tools.js:1269` |
| what_is_logged | Help > Tools > Trace rows (User actions/Files rows) | "The lines go to the Trace tab and trace.log only, never to History." | `qml/help/tools.js:1291` |
| what_is_logged | Live Log Reader, Debug tab, bottom left | label "Diagnostic logs" with the Off / ALL / Info / Warning / Error buttons (OptionLogLevel); same setting as Options > General > Diagnostics | `qml/DialogLiveLog.qml:763,766` |
| what_is_logged | Live Log Reader, Debug tab, note | "Diagnostic logs are off, so nothing new is written. Pick a level below to turn them on, or use Live." | `qml/DialogLiveLog.qml:687` |
| what_is_logged | Live Log Reader, Trace tab, Qt categories row tip | "Qt's own memory and speed lines, written to qt.log" (and "QT_LOGGING_RULES is set outside the program and overrides these ticks") | `qml/LiveLogTrace.qml:477-478` |
| what_is_logged | Live Log Reader, Trace tab, left note | "The program remembers your ticks. Tracing starts off each time the program starts unless Keep tracing on after a restart is ticked..." (about tracing | `qml/LiveLogTrace.qml:677-679` |
| what_is_logged | Options > General > Diagnostics (and Debug tab, bottom left) | row "Log Level" with buttons Off / ALL / Info / Warning / Error; action text "Log Level" about "How much the program writes to the log." | `qml/OptionLogLevel.qml:33-36,55` |
| what_is_logged | Options > General > Diagnostics, Off button tooltip | "The program writes nothing to the log except errors, which go to system.log." | `qml/OptionLogLevel.qml:65` |
| what_is_logged | Save Diagnostics dialog, trace row | "Trace for [n] minutes first, then save" tick-box plus note "Traces the devices ticked on the Trace tab, or every device when none is ticked. Do the s | `qml/DialogSaveDiagnostics.qml:326,344,353` |
