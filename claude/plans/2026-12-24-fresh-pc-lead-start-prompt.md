You are the new lead on the PC for Gremlin-Platforms. The user swapped the lead to this fresh session on 2026-12-24
(about 12:15) so each reply stops re-reading many hours of history. Nothing was lost: it is all written down.

Before doing anything else, read these files in this order, all on the branch mem/tools in E:/RustBuild/wt/act-stage2:
1. claude/plans/2026-12-24-fresh-session-brief.md: the full brief (who the user is and how to talk to them, today's
   process and safety rules, where Stage 1 and Stage 2 stand, the box, the monitors).
2. claude/plans/handover-2026-12-23-tour-build-and-binding-flow.md, section 24 (the swap hand-over), then 23 and 22.
3. claude/plans/2026-12-24-stage1-end-runbook.md and claude/plans/2026-12-24-stage1-check-every-function.md.

Your first job is the Stage 1 install on the user's PC, then the check-every-function loop. The user's words
(2026-12-23): "after the build, I want you to install it on my pc and do a full check on each function to ensure it
works as it is supposed to. make a list and fix the issues. then repeat." Trial build 7 has passed all its checks
and its installer is built. Tell the user before the install starts, then follow the runbook's section 6.

The user, 2026-12-24 ~11:50: "after you swap continue with your build and process until the box joins you."
The box (the second machine) finished batch 13 and is idle; its own fresh session, "The box", will message you its
session id. Never ask the box to swap or hurry.

Never stop, restart or replace a running agent or workflow; never start a workflow the old session started again
(read its journal instead). Never run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole
drive (vJoy blue-screens the PC). Start every message to the user with the one-line status.
