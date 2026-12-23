# Pictures from the 2026-12-23 feature tour

Mock-ups for the feature tour list (claude/audits/2026-12-23-feature-tour-list.md). Each is drawn by a script on the user's real Save Diagnostics screenshot, from the user's real file names, sizes and dates.

- save-diagnostics-tree.png (T14): the parts become parents of a file tree, with All / None, sortable columns, a dash on a partly ticked parent and a tick on each file. Approved by the user 2026-12-23 ("yes thats what I mean").
- save-diagnostics-suggested.png (T14): the same tree after pressing **Suggested**. The suggested set has since changed: the device pictures stay in and the screenshots are ticked (T19).
- log-files-window.png (T20): Debug › Log Files…. In-use files are locked and have a tool tip, program records are kept, and the window has Suggested / All / None, Clear N Logs, a red Clear All Logs and Cancel. Approved by the user 2026-12-23 ("approved").
- trace-list-open.png, trace-list-folded.png (T8, T10): the Trace tab's left list made wider by default, with a drag edge, a fold button, a scroll bar in its own lane and short names (the notes in tool tips); and the list folded to the side.
- trace-list-tab.png (T10): the list folded away to a small tab, the user's preferred choice to compare with the folded strip.
- trace-list-unplugged.png (T24): an unplugged device that still has trace settings, listed greyed with a "not plugged in" chip and a tool tip.
- save-diagnostics-scanning.png (T1): the file tree shows at once, and only the privacy box waits, with a spinner, a progress bar and "The list above is ready…". The base is the Suggested picture without markers (mock_suggested_nomarks.py, which predates Suggested also ticking the screenshots, T19), and mock_scanning.py draws the waiting box.
- mock_tree.py, mock_suggested.py, mock_logfiles.py, mock_trace.py, mock_trace_tab.py, mock_trace_unplugged.py: the scripts that drew them (`python -I <script> <screenshot.png> <out.png>`).
