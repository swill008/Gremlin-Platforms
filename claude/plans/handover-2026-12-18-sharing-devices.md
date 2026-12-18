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

## Release 2.0.6 (user, 2026-12-18 17:33: "do a github release", "ensure all living doucments are updated and documented")
Done: version 2.0.6, `release-notes/2.0.6.md`, map check, all living documents, commit cc6a41f94, pushed to `rust-port` at 17:39.
CI run 50411950286 was running when this was written (check, package, rust; about 31 min). Background command of the lead: `gh run watch 50411950286`, log `E:\RustBuild\ci-206.log`.

Left, in order:
1. CI green? `gh run view 50411950286`. Red: find the cause, fix it with a test, push, wait again.
2. `gh workflow run release-exe.yml --ref rust-port -f publish=true` (about 19 min), then `gh run watch`.
3. Check the release: `gh release view Gremlin-Platforms-R2-2.0.6` (Latest, notes, Setup exe and zip named 2.0.6, tag on the released commit).
4. Records: timings rows (CI, release workflow), a new `release-notes/DRAFT-next.md` ("DRAFT, not approved: ..." as the first line, see git show cc6a41f94^:release-notes/DRAFT-next.md), this section; commit locally.
5. Tell the user it is out, with the link. DON'T install it on their PC: they test the updater (installed: the local 2.0.5 build of 17:26).
Already authorised by the user: steps 1-4. Commits made after cc6a41f94 (records only) stay local until the next push.

## New idea, planning only: a repository of devices (user, 2026-12-18 17:45)
"can I have a reposistory of devices with decriptions so I can pick and choose which one I woudl like to install? Im curious if that woudl be difficult to implemetn with what we have now. thoughts?"
Answered: yes, not difficult. Have: the .gmap with Made by and Note, download with a checksum (`core/src/updater.rs`, `os_win/src/http.rs`), the Library's import, warnings, Undo. Missing: a list to browse and a place for the files. Picture given: a page **Browse Devices** in the Device Library (image, name, description, maker, date, numbers of controls, what it uses; search; filters by brand, type, "fits a stick I own"; never by game); **Get** adds it to the Library; files in a public GitHub repository whose script builds the list. The hard part is who checks strangers' files.
Asked, NOT answered (a is recommended in each):
1. Who at first: a) anyone browses, only the user adds; b) anyone submits, the user approves each.
2. How devices are added: a) the user uploads the .gmap on GitHub and the list updates itself; b) a Publish… button with a GitHub sign-in.
3. A newer version of a listed device: a) "Newer version available", the user chooses; b) nothing.
Next if they like it: code audit, a picture of Browse Devices, then spec; no code before their go.
