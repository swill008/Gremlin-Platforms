# Gap-fix wave (2026-12-21) — read before you start

Also read E:\RustBuild\audit-port-cleanup\RULES.md and follow it (safety, live log, no cargo,
quick own tests only, change control, Spec line, program map, no temporary/dead code).

The user approved, 2026-12-21 ("approved as recommended", questions 30-33): close/retire the
fixed and gone gaps; fix the maintainability gaps; fix 16 real bugs; and these decisions —
33a hide the OSC claim boxes; 33b add an "allow writing to this folder" choice for a typed
Elite folder; 33c refuse a numeric OSC feedback row aimed at a mode name, with a message;
33d one Device Pack version number (2); 33e merge the two Undo Import systems into one owner;
33f accept the editor skew/snap differences; 33g leave the planned shapes parked; 33h Screen
Saver Mode matches controllers by device instance; 33i keep the stale full-screen state as a
note; 33j scrub folder paths in the diagnostics zip too; 33k keep "a failed vJoy check is
tried again" and write it into the spec; 33l one hands-on checklist in claude/todo.md.

The audit evidence (file:line for every gap) is in E:\RustBuild\audit-port-cleanup\review\
AUDIT-GAPS-A.md, AUDIT-GAPS-B.md, AUDIT-GAPS-C.md — your brief names your items.

For every BEHAVIOUR change: spec first (update the statement on its program-map page and add
a section-12 decision line "2026-12-21: <what> (user, question 3x)"), then a test that fails on
today's code (say in your report why it fails on the old code), then the fix, then close the
gap in section 10 (struck through, "fixed 2026-12-21", the test name). Commit line
`Spec: <page> <refs>`. For behaviour-neutral fixes: a test that pins today's output first
where text must stay identical; commit line `Spec: none (no behaviour change)`.

Your worktree is branched from act/stage2. Edit only your brief's files; list anything else
you need for the lead. QML changes: test on a copy of E:\RustBuild\act-stage2-deploy with
your qml/ (and plugins/ ui) overlaid, GREMLIN_BEHAVIOUR_PROGRAM=<copy>/app/gremlin_app.exe
GREMLIN_RESOURCE_DIR=<copy>/res — only your windows' parity_ui files; delete the copy when done.
Report: per item what changed, the tests and why they fail on the old code, anything you're
unsure compiles, files touched, start/end times.
