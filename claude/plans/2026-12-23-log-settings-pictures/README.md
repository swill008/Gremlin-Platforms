# Pictures: all log settings in one place, the full change (2026-12-23, tour list T28)

Before and after pairs for each screen the full change touches, drawn on real screenshots of an off-screen test copy with a copy of the user's data (CAPTURE; workflow log-settings-pictures, 07:40-07:48). The numbers match the table of moving buttons in the chat of 2026-12-23. The pictures show the proposal and are not approved. The Input Tester's Logs tab couldn't be captured safely: it has no screenshot call, and showing it on screen would risk the OLED main monitor.

- 1-options-general.png: Diagnostics (2) becomes a Log files section with Logs folder (1) and the new rows. The row titles and help lines are placeholders.
- 2-options-folders.png: the Logs folder row (1) leaves Folders.
- 3-livelog-debug.png: the level buttons (3) become a link line; Clear Log and Open Logs Folder (6) become one Log Files… button.
- 4-livelog-config.png: Clear Log (5) becomes Log Files…; a link line is added.
- 5-trace.png: Show Trace File (7) becomes Log Files…; "(one older copy kept)" (9) is removed from the status bar.
- 6-trace-options.png: Max size (4) and the trace file sizes with Clear Trace File… (8) leave the Options ▾ popup; a link line takes their place.
- 7-log-files-window-after.png: the Log Files window reworked: Show and Empty per file, Open Logs Folder, copies .1 … .N. The .2 and .3 rows illustrate "Keep 3"; their sizes are taken from the user's -before- files.
- draw_*.py, mock_logfiles_after.py: the scripts. They read the CAPTURE screenshots in E:\RustBuild\mem\impact\pics\CAPTURE.
