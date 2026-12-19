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

## Planning only, no code: several configurations per device in the Library (user, 2026-12-18 evening)
It replaces the online device repository for now: "I dont want to do github I want to keep it local for now. we can work that out at a later date."
The user's words: "the date as you have, description, and I can add/edit as necessary on the import or when I save to the library. one is my active device and the rest are stored". "I want items and configurations in the library to be dedicated intentional operation."
Proposed to the user: no version numbers; a description box on save and on import (filled in from the sender's, may be blank); created and imported dates always shown, not editable; one Active configuration per device, "edited since saved" when the stick changed; Make Active in place of Restore to This Stick; an import never becomes active by itself; Save Configuration to Library… also on the Home card menu.
Asked, NOT answered (a is recommended in each):
1. Edits to the active one when another is made active: a) ask (save as new, replace, don't save); b) switch, safety copy only.
2. Somebody else's configuration for a model the user owns: a) the import asks which stick, or a separate device; b) always its own row, as today.
3. Bindings on Make Active: a) into the open profile; b) the profile they came from, as today.
4. Automatic safety copies (autosaves): a) a view of their own; b) under each device, as today.
Next: the answers, a picture of the window and the boxes, the user's OK, then spec (10) and code on their word.
