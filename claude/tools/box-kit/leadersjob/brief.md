# Leaders (to-do 272 + 271): the box's three writers (MENUS, TESTS, SPEC)
Approved by the user (via the PC lead, 2026-12-25): every decision in the files below. "lets split the work and get this done quickly."
READ FIRST, fully:
- THE CONTRACT: /srv/ai/z/projects/program-plugins/review/leaders/2026-12-25-leaders-contract.md. Work STRICTLY to it: your files only (section 1), its shapes, ids, calls and saved form (section 2). The PC writes CORE, EDITOR and CANVAS at the same time; never touch their files.
- The user's words and decisions L1-L15: review/leaders/todo-272.txt and todo-271.txt.
- The approved pictures: review/leaders/leaders-sheet.png and leaders-sheet2.png (L4 = the right-click menu, L5 = the menu bar's Leader menu, names from the Mapping Editor's rig_menu.js; "Color", never "Colour").
BASE: branch pf9/breaks, bundled by the PC to /srv/ai/z/projects/program-plugins/src/pf9-breaks.bundle. Until it lands, read the contract and the code at pf9/t9final3 (clone /var/tmp/aibox-scratch/master/leadersjob/read, read-only). main tells you when your clone at the base is ready: /var/tmp/aibox-scratch/master/leadersjob/<you>/repo, branch box/l-<you>. Don't commit before that.
RULES:
- Commit with 'Spec: 16 ...' lines and 'Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>'. No conflict markers, no file over 1,500 lines, no temporary code.
- The user's weekly use is at 89%: work efficiently, read only what you need, no extra helpers, short reports (about 10 lines).
- If the contract doesn't decide something: SendMessage "main" with lettered options; never invent behaviour.
- NEVER /usr/bin/python3 or python3, not even -I; use uv (`uv run --python 3.12 --with ...` with the poetry.lock pins: pytest==9.1.1 pytest-qt==4.5.0 PySide6==6.11.2) or the Edit tool. Never `find /`. Kill only by PID. No stdin-reading commands. Scratch only under /var/tmp/aibox-scratch/master/leadersjob/<you>/ (and D:\tmp\l-<you> on the VM).
- VM (only MENUS needs it, for QML tests, id tests and flow_actions_qml_tests.rs): `ssh -i /srv/ai/secrets/win11-build_ed25519 -o BatchMode=yes builder@192.168.122.232`; the key only as -i, never print it; PowerShell via -EncodedCommand. Clone from D:\src\p3suite (has 22d5692b0's history), fetch the bundle after scp; own target D:\target-l-<you>. Claim before every heavy command: `bash /var/tmp/aibox-scratch/master/limits/claim.sh vm l-<you>` (exit 1 = wait, never fall through). The env other VM runs used: /var/tmp/aibox-scratch/master/t9fix/brief.md.
- Report to main when done: branch head, what's in it, the checks run. main bundles.
