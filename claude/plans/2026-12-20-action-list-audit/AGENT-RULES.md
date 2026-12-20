# Rules every action-list batch (to-do 214) agent follows (from .claude/CLAUDE.md and the user)

- Read first: `claude/plans/2026-12-20-action-list-audit/CONTRACT.md` (your files, shared
  names), the spec statements named in your brief (claude/program-map/), and the pictures
  in `claude/audits/2026-12-20-vjoy-viewer-complaint/mockups/` named in your brief.
  Build what the spec and pictures say; if something isn't covered, don't invent it:
  report it.
- Edit only the files the contract gives you. Need another? Stop and report.
- Never run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole
  drive (that blue-screens this PC through the vJoy driver). Use Glob/Grep on named
  folders. Files on E:, never C:.
- **No cargo.** Rust builds go in batches; the lead builds once. Write the code and its
  tests carefully (read the surrounding code and the existing tests, match their
  patterns). In your report, say for each new test why it fails on the old code.
- QML changes get a window test under `test/parity_ui/` (look at the existing ones);
  you may run Python window tests only if they don't need a new build (most do: then
  just write them).
- Python you can run: PY=/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe.
  Pipe every shell command: `PYTHONUNBUFFERED=1 <cmd> 2>&1 | "$PY" E:/RustBuild/wt/plg-merge/tools/agent_log.py <AGENT>`.
  Run ruff on Python you change and `"$PY" tools/pyright_baseline.py`.
- On-screen words come from claude/glossary.md. No artifacts.
- Program-code commits have `Spec: <page> <S refs>`; end every commit message with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Commit on your branch, never push.
- Temporary code gets a `TEMP (TMP-n)` comment and an entry in
  claude/plans/rust-port-temporary-code.md; code your change makes unused is deleted
  now. Threads via the program's thread helpers, bounded waits.
- Update the program map pages for the files you touch (section 2 files, 3 owns, 11
  tests) only if your brief says so; otherwise list the map changes needed in your report.
- Report: files changed, commit hash, each new test and why it fails on the old code,
  anything not built or unclear, start and end clock times (`date +%H:%M`).
