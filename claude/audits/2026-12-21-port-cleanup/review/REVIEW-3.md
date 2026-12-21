# REVIEW-3: the "program's own error words" change (13 a), 2026-12-21

Read-only review of merge-pyerr a1b137ec3 (pyerr-a, -d, -e, -f, screen-words merged). No high-severity bug. Findings:

1. Medium: the start-up failure box (app shell/start_steps.rs:313 `From<CallFailed>`, shell/dialogs.rs:144-157) now shows
   `<what>: <message>` ("internal: Run isn't available. ...", "not_ready: ..." for a call error with a code). Page 01 section 12
   says both "the start-up failure summary changed" and "nothing a window shows changed". Asked the user (question 23).
2. Low: ui main_window/error.rs:108 `MainError::from_answer` loses the code "refused" (what word = control API code). No effect today. Fix: FIX-REVIEW3.
3. Low: ui backends/layout_profile.rs:156 `raise` turns Keyboard, Mouse, MissingImplementation, VJoy* and Plugin errors into
   `PageError::Refused`, so Rename Group would notify for them. Fix: FIX-REVIEW3 restores the old split.
4. Low: app library_owners.rs:324 an empty refusal shows "refused: ". Fix: FIX-REVIEW3, fallback "The Device Library couldn't make that change."
5. Low: ui whats_new.rs:121 log line lost the file path. Fix: FIX-REVIEW3.
6. Note: main_window/backend/profile_files.rs:61 `SaveIssue::Failed { class }` still uses "PermissionError" as a cause key (kept on purpose per the map).

Checked fine: control API shape unchanged (core control.rs untouched); all 16 call_error sites keep their codes; no QML, plugin,
MCP or gremlin-ctl reader of `.error.class`; Python tests independent of class names; new variants match the old class checks;
Import window, Play Sound, profile load sentence, Rename Group, Library Move texts unchanged; six screen-words changes match 17 a.
