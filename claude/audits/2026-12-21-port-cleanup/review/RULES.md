# Rules for every clean-up agent (2026-12-21) — read before you start

Context: the user (2026-12-21): "this is about maintainability and tidying up the code, also to
clean up from the port from Python to Rust, so we need to be thorough and check it all."
The Rust/QML port is finished; the old Python program is retired (reference/python, its
tests and generators were deleted this morning). The four read-only sweep reports are in
claude/audits/2026-12-21-port-cleanup/ (SWEEP-RUST, SWEEP-QML, SWEEP-TOOLS, SWEEP-SIZE):
read the parts your brief names.

Safety (required):
- Never run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole
  drive (walking /dev blue-screens this PC through the vJoy driver). Search only named
  folders, or use the Glob/Grep tools. Keep every file on E:, never C:.
- No artifacts, no push, no install, never start the installed Gremlin program. Stop only
  processes you started. Tests use the runner's temp USERPROFILE only.

Live output (required): pipe every shell command through
`PYTHONUNBUFFERED=1 <command> 2>&1 | P E:/RustBuild/wt/act-stage2/tools/agent_log.py <NAME>`
where P = /c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe
(use P for Python and pytest; pytest -v). Set TMP=E:/RustBuild/tmp TEMP=E:/RustBuild/tmp.
Before any command expected over 3 min, log `<NAME>: <step>, expect ~N min, why`.

Testing (user, 2026-12-21: "wait until the end to do the full run and testing"):
- Do NOT run cargo or build anything (the lead compiles once per batch). Check Rust by
  reading: every `use`, visibility, path, and that nothing left is unused (clippy runs
  with -D warnings: an unused import or item fails CI).
- Run only quick tests of the files you change (targeted pytest files, or
  `P test/run_tests.py <file>`); never a whole suite, never test/parity_ui or
  test/behaviour as a whole. The full run happens once at the very end.
- Don't touch tools/pyright_baseline.json (the lead refreshes it at the end).

Change control (project .claude/CLAUDE.md, required):
- The approved spec is claude/program-map/ (section 8 statements, section 12 decisions).
  If your change would add, change or remove what the program does, STOP and report;
  never change a spec statement unless your brief says the user approved that change.
- Every commit touching program code (qml/, action_plugins/, dill/, vigem/, vjoy/,
  theme/, native/, plugins/) has a line `Spec: <page> <refs>` or
  `Spec: none (no behaviour change)`.
- Keep the program map current: new or moved program files go in section 2 of their
  page (test/unit/test_program_map_covers_files.py checks it); edit only the lines you
  need, other agents edit other lines of the same pages.
- No temporary code. Code made unused by your change is deleted in the same commit. No
  dead code. Unreleased program: no legacy compatibility.
- Pure moves stay pure: no renames visible outside the module, same public paths
  (re-export where needed), no logic change.

Finish: one commit on your branch, message ending with the Co-Authored-By line your brief
gives. Report: what changed (files, line counts before/after), what you left and why,
anything you are unsure compiles, tests run with results, commit hash, start and end
clock times (`date +%H:%M`).
