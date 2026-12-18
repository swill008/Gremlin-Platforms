# Handover: unplugged devices and sharing devices (2026-12-18)

Read this after a compaction; the newest handover wins over older ones.

## Where things stand
- **2.0.6 is the release that holds both features** (release steps: RELEASING.md). See "Release" below for how far it is.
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

## Release
(filled in when it is out)
