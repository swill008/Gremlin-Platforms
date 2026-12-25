# Gates design pass: the box's three writers (CORE-RUN, UI-RUST, TESTS+SPEC+MENUS)
Approved by the user (via the PC lead, 2026-12-25): 29 a, 30 b, 31 a, 33 a, 34-44 "approved as recommended", 47 a, 48 a, 46 a, 49 a; and "lets not do another build until all of these changes are in and merged so we do this on one run".
READ FIRST, fully:
- THE CONTRACT: /srv/ai/z/projects/program-plugins/review/gates/2026-12-25-gates-contract.md. Work STRICTLY to it: your files only (section 1), its shapes, calls, ids (section 2), its seams (section 3). The PC writes CORE-DATA, CORE-LAYOUT and QML at the same time; never touch their files.
- The decisions: review/gates/2026-12-25-gates-as-boxes-study.md section 4. The approved pictures: review/gates/gates-sheet.png and G1-central.png.
BASE: pf9/leaders2 a9e14cddf (src/pf9-leaders2.bundle, sha256 6ebd84f317dd959133930e2b99f1865c21ee10b2460a4cc4ac55424474389fcd). Your clone is READY: /var/tmp/aibox-scratch/master/gatesjob/g-<you>/repo, branch box/g-<you>.
RULES:
- The contract's batch rule: nobody runs cargo. The code is checked at the one batch build after all six merge. So write carefully against the contract's names (other writers' types don't exist yet), and read the real code around every change. Python tests: py_compile only (uv); doc guards may be run with uv.
- Commit with 'Spec: <page> S...' lines and 'Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>'. No conflict markers, no file over 1,500 lines (page 16 already is: don't make it worse than needed), no temporary code.
- The user's weekly use is at 91%: work efficiently, read only what you need, no helpers, short final report (about 10 lines).
- If the contract doesn't decide something: SendMessage "main" with lettered options; never invent behaviour.
- NEVER /usr/bin/python3 or python3, not even -I; use uv (`uv run --python 3.12 --with pytest==9.1.1 --with pytest-qt==4.5.0 --with PySide6==6.11.2 ...`) or the Edit tool. Never `find /`. No stdin-reading commands. Scratch only under /var/tmp/aibox-scratch/master/gatesjob/g-<you>/.
- Report to main when done: branch head, what's in it, any seam you depended on, checks run.
