# Fix wave (2026-12-21) — read before you start

Also read E:\RustBuild\audit-port-cleanup\RULES.md and follow it (safety, live log, no cargo,
quick own tests only, change control, Spec line, program map, no temporary/dead code).

The user: "check the code for maintainability and ensure the sweep met the intent ... clean out
unused code, maintainability and tidy the code. also catch any issues and fix them along the way."
The review findings are in E:\RustBuild\audit-port-cleanup\review\ (REVIEW-SPLITS-QML.md,
REVIEW-TESTS.md, REVIEW-DOCS.md, REVIEW-UNUSED.md) — your brief names which items are yours.

Your worktree is branched from `fix-base` (act/stage2 522abb32c + RUSTDEAD's dead-code removal).

DO NOT TOUCH (another agent, EDFIX, is fixing the action-editor rework's compile errors there;
these get their tidy-up in a later wave): native/crates/ui/src/action_editor_host*,
action_editor_models*, action_editor_backend*, action_editors/**, action_editors.cpp,
native/crates/app/src/editor_worlds/**, native/crates/app/src/shell/data_calls/undo.rs,
native/crates/app/src/test_mode/engine_parts.rs. If a fix of yours needs one of these, list it
for the lead instead.

Only behaviour-neutral fixes unless your brief says the user approved a change. One commit (or
a few logical ones) on your branch. Report: what you fixed (counts + files), what you left and
why, anything you are unsure compiles, tests run, start/end times.
