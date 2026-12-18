# Handover: Export / Import Device fixes (2026-12-17, about 13:45)

**RELEASED 2026-12-17 20:04 as 2.0.4 (tag on 4ecb8e180). Nothing left open here.**

**DONE 2026-12-17 14:02: everything below is finished and merged into rust-port (local). Open: push, install and release on the user's word; the new findings in FIXED.md "Still open".**

## Where things stand
- **2.0.3 is released** (2026-12-16, tag on e52da965a). The user's PC runs the installed 2.0.3; it still has the import freeze. Don't touch it or `C:\Users\Stacie\Gremlin Platforms`.
- Main checkout `E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms`, branch `rust-port`: has the audit and the contract, local commits only, NOT pushed since e52da965a.
- **All fixes are on branch `xi-int`, worktree `E:\RustBuild\wt\xi-int`** (about 30 commits ahead of rust-port; nothing merged into rust-port yet).
- Agent branches/worktrees `xi-x1..x7`, `xi-y1..y5` under `E:\RustBuild\wt\`: x1-x7, y1, y2, y3 and y5 are merged into xi-int. **y4 (revived window tests) was still working**: merge it when its report comes, then remove all xi-* worktrees and branches.

## The user's decisions (all "Approved as recommended")
- First set: 1a name the file and the reason; 2a Import and Restore Import grey while a profile runs, tooltip "Stop the profile to import."; 3a refuse over 64 MB before writing.
- The three pictures of the window (modes scroll in a box, the question scrolls, Import during a Run): approved.
- "I dont want to do one or two at a time. we need to do them in batches." Second set: 1a Change vJoy Output moves Macro steps and Conditions too; 2a controls the new stick lacks stay on the map; 3a Search and the recovery copy may still wait during an import (number 13 stays partly fixed, accepted).
- Nothing is pushed, installed or released until the user says so.

## Papers
- `claude/audits/2026-12-17-export-import-check/`: REPORT.md (37 failures, 17 gripes), FIXED.md (issue, fix, proof; needs the second part added), README.md (first screen test), audit-A1..A6.md.
- `claude/plans/export-import-fixes-contract.md`: decisions 1-24, owners, data shapes. Spec: 08 S117-S135, S73, S82; 10 S30, S31; 01 S205; decisions.md D-XI-FIXES and D-XI-FIXES 2. What's New lines are in release-notes/DRAFT-next.md; the version stays 2.0.3 until the user decides.

## State of the batch (10 items)
1 Change vJoy Output: written, merged, not yet tried on screen. 2 long report (three lines) and 3 failed open keeps Restore Import: written, merged, not yet seen. 4 yellow note in History and Auto Mapping: written. 5 Response Times freeze that never ends: written, not tried. 6 and 7 revived tests: y4, y5. 8 screen checks: done for 20, 21, 22, 23, 24, 27, 34, G6, G7, G8, G9, G10 (34 and G8 led to small fixes, see again after the build); still to do: Copy, Swap and Change vJoy Output in the Device Library; tests only: 13, 25, 26, 30, 31, 32, 35. 9 spec, Help, What's New: written. 10 full tests and merge: running / to do.

## Running when this was written
`bash /e/RustBuild/xi-run.sh > /e/RustBuild/xi-run.log` (fmt, clippy twice, all Rust tests) on xi-int with y1-y3. Read the log: `grep -E "^== |^error|-->|FAILED" /e/RustBuild/xi-run.log`. Expected small trouble: y1 edited goldens by hand (core library_copy testdata co1, co2 `_profile.xml`), y2's two new QML tests never ran.

## What is left, in order
1. Fix what that run finds. 2. y5 is merged: 47 of 51 tests pass, no program fault; 4 Screen Saver tests stay marked because the test mode lacks a tool for them. Merge y4; also take the outdated WINDOW_CALLS mark off `test_trace_tab.py` and `test_one_help_window.py` (nobody was given them) and run them; then that constant in j3_pending.py can go. Any FAULT they report goes to the user in one list, not one by one. 3. Build the programs (command in `/e/RustBuild/final9.sh`, worktree xi-int), deploy with `tools/deploy_batch.py --target-dir E:/RustBuild/j3/release --out E:/ExportCheck/new/app --res E:/ExportCheck/new/res --repo E:/RustBuild/wt/xi-int`, copy `app/screen.json` to `new/app`. 4. Screen checks of the second part (a long import report, a file that can't be opened after an import, Change vJoy Output with a Macro and a Condition, Copy, Swap, the twin's name, the yellow notes). 5. Window audit, the 18 tests of test_device_pack_window.py, Python tests (`pytest -q test/unit test/qml/test_qml_pieces.py`), lint in a clean checkout (`tools/pyright_baseline.py`; the main checkout shows 64 false errors from its leftover `gremlin/` folder). 6. Update FIXED.md, timings.md (agents' times of both parts are NOT logged yet), map README counts. 7. `git merge --ff-only xi-int` into rust-port, remove the worktrees. 8. Report to the user; ask before install, push or release.

## Tools
- Build env: `source /e/RustBuild/j3env.sh` (warm folder E:/RustBuild/j3, one build at a time). `/e/RustBuild/xi-run.sh` = lint and all Rust tests.
- Screen test copies (never on C:): `E:\ExportCheck`: `bash reset.sh` (fresh copy of the user's data, paths rewritten to E:, copy 1 = `home`, lib.py), `start2.sh` + `lib2.py` (copy 2 = empty PC, `home2`), `stop2.sh home|home2` (stops only mine). Scripts n1.py (freezes), n2.py (data faults), n4.py (window), g1.py/g2.py (OSC targets, missing inputs, left out), g3.py (gripes), i22.py (vJoy card). Always `. ./py.sh` first (UTF-8). `before.json`/`hash.py`: proof that the user's real folder is unchanged.
- Window tests: `GREMLIN_BEHAVIOUR_PROGRAM=E:/ExportCheck/new/app/gremlin_app.exe GREMLIN_RESOURCE_DIR=E:/ExportCheck/new/res`.
- A log window of mine (conhost pid 19220) is open on a side monitor, and a background `tail` copies the x1-x7 logs; close both at the end. Delete `E:\ExportCheck` only after the user's word.

## Noted, not to fix unasked
- The import report says "The map uses an image that was not ticked" also when the image isn't in the file.
- Copy in the Device Library could say "files copied, bindings not" when only the wires are refused.
- An unplugged twin imported as new got no card on Home until a restart (not checked after one).
- The release notes of 2.0.3 don't mention the import freeze.
