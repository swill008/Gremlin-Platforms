# Wave 3 agents (2026-12-21 06:47) — read before you start

1. Read and follow E:\RustBuild\audit-port-cleanup\RULES.md (safety, live log through
   tools/agent_log.py <NAME>, NO cargo/build, quick own tests only, change control, Spec line,
   program map, no temporary/dead code) and E:\RustBuild\audit-port-cleanup\review\GAPFIX-RULES.md
   (spec first for behaviour changes, a test that fails on today's code, section 10/11/12 updates).
2. Your worktree is E:\RustBuild\wt\<your branch>, cut from 0b15d8f95 (act/stage2 with gf-diag,
   gf-ssm, gf-elite, gf-editor, gf-library, gf-runtime merged). Work and commit only there.
   Never run git stash, checkout, reset or rebase. One commit at the end, message ending with
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and the `Spec:` line.
3. Edit only the files your brief names. If you need another file, list it in your report for
   the lead instead. Other agents running at the same time:
   FU-PACK, FU-OSC, FU-SMALL, FU-SSM, GF-DEVMAP, GF-EDITORAREA, GF-TRUTHY, TAG-RETAG, GF-UNDO
   (GF-UNDO owns core import_undo.rs, device_pack/undo.rs, module_import.rs, device_pack.rs
   apart from the MAP_VIEW_KEYS list).
4. The user's approvals for your items are quoted in your brief ("approved as recommended").
   Anything beyond them that changes behaviour: STOP and report.
5. Never run find / ls -R / grep -r / du / tree from /, /dev, /proc, /cygdrive or a whole drive
   (it blue-screens this PC through the vJoy driver). Search named folders only. Files on E: only.
6. Report: start/end clock (`date +%H:%M`), per item what changed, each new test and why it fails
   on the old code, anything you are unsure compiles (exact file:line), saved answers (goldens)
   that need re-recording when the lead compiles, files touched, commit hash.
