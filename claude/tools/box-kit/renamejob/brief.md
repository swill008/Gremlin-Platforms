# RENAME + SAVE-IN-EDITOR: the box's two writers (r-names, r-save)
Approved by the user (via the PC lead, 2026-12-25): "117 ok" to start now, on decisions 100 a, 101 a, 105 a (re-scoped), 106 a.
THE USER'S WORDS (quote exactly in spec tags):
- "it should show the the system name unless its been renamed, then the custom name." / "so this wuld need one owner."
- "when I hit save on the bindign flow editor I expect the renames to be saved then as well."
- "use the programs exisitng buttons for the save or you have unsaved data. 1a" (the same popup and red buttons the program already uses)
THE LEAD'S DESIGN: /var/tmp/aibox-scratch/master/renamejob/design.md (read it fully; it names files and lines).
BASE: pf9/gates6 bf14f5904 (src/pc-gates6-base.bundle, needs 1c18f401b). Clone READY: /var/tmp/aibox-scratch/master/renamejob/<you>/repo, branch box/<you>.
SPLIT (no file is written by both):
- r-names: design parts 1 (one owner of names: held_layouts.rs, Module Setup joining it (driver_input_window.rs, module_model/driver_input.rs, DialogConfigureModule.qml), the map's Rename…/Clear Name rows in FlowCanvasMenu.qml and FlowSetupMenu.qml, the ids flowEditor.control.rename / clearName (in the editor's action files, action_ids.txt, test_flow_editor_ids.py), the box title + small line, chips) and its tests in part 3 (the first four bullets), and the golden.json updates if touched.
- r-save: design part 2 (File › Save Profile + Ctrl+S in FlowMenuBar.qml running the program's existing save action; the close dialog in WindowBindingFlowEditor.qml using the program's EXISTING unsaved-changes dialog; closing never loses changes) and its tests in part 3 (the last two bullets), plus ALL of part 4 (spec pages 16, 05, 03 with the user's words; close gap G-16-LG17-RENAME; glossary/Help if needed). Spec describes r-names' work too: read the design for what it adds.
If you must touch a file the other writer owns, don't: SendMessage "main" with the exact change.
RULES:
- Reuse what fits from the PC's set-aside WIP: /srv/ai/z/projects/program-plugins/review/rename_wip/ (rename_wip.patch, control_names.rs, tests_control_names.rs).
- No AI changes behaviour beyond the design. Any new on-screen sentence: list it in your report (for the user's words round). If the design doesn't decide something: SendMessage "main" with lettered options.
- Fail-first: each new test fails on bf14f5904 and passes after; say why per test.
- Build and test on the VM (fmt, clippy -D warnings on core/ui/app as touched, the touched suites, guards, QML, the touched behaviour tests against a release build the harness's way): `ssh -i /srv/ai/secrets/win11-build_ed25519 -o BatchMode=yes builder@192.168.122.232` (key only as -i, never print it; PowerShell via -EncodedCommand; the VM blocks .ps1). Clone the bundle on the VM (scp it plus src/pf9-gates4.bundle for the 1c18f401b history) to D:\src\<you>, target D:\target-<you>. Claim before EVERY heavy command: `bash /var/tmp/aibox-scratch/master/limits/claim.sh vm <you>`; exit 1 = WAIT and retry, never go ahead. Env notes: /var/tmp/aibox-scratch/master/t9fix/brief.md; the release/behaviour harness was used last in /var/tmp/aibox-scratch/master/g4fix (D:\src\g4fix).
- Commit with 'Spec: <page> S...' lines and 'Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>'. No conflict markers, no file over 1,500 lines, no temporary code. Never push.
- NEVER /usr/bin/python3 or python3, not even --version; use uv (`uv run --python 3.12 --with pytest==9.1.1 --with pytest-qt==4.5.0 --with PySide6==6.11.2 ...`). Never `find /`. Kill only by PID. No stdin-reading commands. Scratch only under /var/tmp/aibox-scratch/master/renamejob/<you>/ and D:\tmp\<you>.
- The user's weekly use is high: work efficiently, no helpers. Report (about 12 lines): head, start/end clock, test counts, every new on-screen sentence, anything you could not do, why each new test fails on the base.
