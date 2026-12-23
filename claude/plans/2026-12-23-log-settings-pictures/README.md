# Pictures: all log settings in one place, the full change (2026-12-23, tour list T28)

Before and after pairs for each screen the full change touches, drawn on real screenshots of an off-screen test copy with a copy of the user's data (CAPTURE; workflow log-settings-pictures, 07:40-07:48). The numbers match the table of moving buttons in the chat of 2026-12-23. The pictures show the proposal and are not approved. **Approved (user, 2026-12-23): "the rest look good", with the Debug tab's level buttons kept.** **Revised (2026-12-23, user):** the Clear buttons stay (every Clear empties the log in place; the trace's button becomes Clear Log), and log settings get their own page, Options › Logs. Pictures 1, 2, 3 and 6 were redrawn and 1b and 8 added. Picture 4 (Config tab) was dropped because that tab no longer changes. The Input Tester was captured by the lead (lead_shot2.ps1). The tester ran on a test home, mover2.ps1 moved its window off the main screen within 50 ms to DISPLAY2, which has the same scaling, the Logs tab was clicked with a message posted to the window, the window was copied from the screen, and the tester was closed. The real data folder was unchanged.

- 1b-options-logs-page.png: the new Options › Logs page, with Logs folder (1), Diagnostic logs and Log When Not Responding (2), and the four new rows.
- 8-input-tester-logs.png: the Input Tester's Logs tab: Open folder stays (10); "(one older copy kept)" goes from its status bar and the link line is added (11).
- 1-options-general.png: Diagnostics (2) becomes a Log files section with Logs folder (1) and the new rows. The row titles and help lines are placeholders.
- 2-options-folders.png: the Logs folder row (1) leaves Folders.
- 3-livelog-debug.png: only Open Logs Folder (6) changes, becoming Log Files…. The Diagnostic logs level buttons stay so the level can be changed live while the log runs (user, 2026-12-23), and Clear Log stays.
- 5-trace.png: Show Trace File (7) becomes Log Files…; "(one older copy kept)" (9) is removed from the status bar.
- 6-trace-options.png: Max size (4) and the trace file sizes with Clear Trace File… (8) leave the Options ▾ popup; a link line takes their place.
- 7-log-files-window-after.png: the Log Files window reworked: Show and Empty per file, Open Logs Folder, copies .1 … .N. The .2 and .3 rows illustrate "Keep 3"; their sizes are taken from the user's -before- files.
- draw_*.py, mock_logfiles_after.py: the scripts. They read the CAPTURE screenshots in E:\RustBuild\mem\impact\pics\CAPTURE.
