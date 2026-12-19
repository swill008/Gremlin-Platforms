# Handover: unplugged devices and sharing devices (2026-12-18)

Read this after a compaction; the newest handover wins over older ones.

## Where things stand
- **2.0.6 is the release that holds both features** (release steps: RELEASING.md). Released 2026-12-18.
- Both batches are merged into `rust-port`; no agent branch or worktree is left.
- The user's PC runs a build called 2.0.5 that already has both features (installed 2026-12-18 17:26 from the merged code). The updater will offer 2.0.6: the user tests the updater, so don't install it for them.
- Backups of the user's folder: `E:\RustBuild\backup-2026-12-18-offline`, `E:\RustBuild\backup-2026-12-18-sharing`. Installers kept in `E:\RustBuild\installers\`.

## What was decided
- D-OFFLINE-EDIT: `claude/plans/2026-12-18-edit-unplugged-devices-plan.md`.
- D-SHARE-DEVICES: `claude/plans/2026-12-18-sharing-devices/PLAN.md` (the user's words and answers), pictures beside it; faults and proof in `claude/audits/2026-12-18-sharing-devices/` (REPORT.md, FIXED.md).

## Told to the user, not answered yet
- The import question keeps the full list of what gets replaced above the programs (08 S64); picture 2 had a short summary.
- Restore works only for a setup of that very stick; somebody else's goes by Copy to Another Stick.

## Not tried
- Sharing between two real PCs with real sticks (tested with two simulated PCs).

## Tools
- Build env `source /e/RustBuild/j3env.sh`; one cargo build at a time. `/e/RustBuild/share-{check,run,build,win,w,py}.sh` point at a worktree `E:\RustBuild\wt\share-base` that is gone: copy them with another name and path for the next batch.
- "Permission denied" on a compiler file (gremlin_ui) is a passing lock: run it again.
- The gremlin MCP tools fail while an untracked `gremlin` folder lies in the main checkout; use the installed `gremlin-ctl`.

## Release 2.0.6: DONE (2026-12-18 18:29)
Published from cc6a41f94, marked Latest, Setup exe and zip attached: https://github.com/swill008/Gremlin-Platforms/releases/tag/Gremlin-Platforms-R2-2.0.6
CI run 50411950286 and release run 50416891631 are green. Not installed on the user's PC: they test the updater (installed: the local 2.0.5 build of 17:26). Commits after cc6a41f94 are records only and stay local until the next push.

## BUILDING: several configurations per device in the Library (D-LIB-CONFIGS, user 2026-12-19: "go ahead and build it")
**Continued in `handover-2026-12-19-library-configurations.md`** (stopped and saved 2026-12-19 06:13). Program plugins (to-do 205): branch `plan/program-plugins`, `handover-2026-12-19-program-plugins.md` there.
Decisions, pictures and what is left out: `claude/plans/2026-12-19-library-configurations/PLAN.md` (read it first). Order: code analysis (audit folder of the same name), spec (10, 03, 08, glossary), contract, parallel build, one batch build and suites, pictures against the mock-ups, map and living documents, installer, install, live test, commit. No push or release without the user's word.

## Library configurations (D-LIB-CONFIGS), where it stands (2026-12-19)
Built on `cfg/*` branches (model, window, active, app, e2e, gold, docs, dfinal) and merged on `cfg/base` (last merge 6930cee96). Worktrees under `E:\RustBuild\wt\cfg-*`, scripts `E:\RustBuild\cfg-*.sh`. Two reviews, a look check, a speed check and a Help check are done and their fixes merged (`claude/audits/2026-12-19-library-configurations/REVIEWS.md`); one finding is open: pictures compared by name only (to-do 207). Left: the final full run, the installer, the install, the merge of `cfg/base` into `rust-port`. No push or release without the user's word. To-do 205 (program plugins) is planned in another session.
