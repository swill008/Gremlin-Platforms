# Language rewrite brief (2026-12-18)

Shared brief for the 10 rewrite agents. Approved by the user:
`claude/writing-guide.md` and decisions D-WRITING-GUIDE (claude/decisions.md):
1a "wires" → "actions" everywhere (on screen, messages, Help, glossary);
2a US spelling (gray, grayed out, color, center, license);
3a Help may drop lines that only describe old fixes and split "Check for
updates", "Import a device file" (into steps / the warning / Restore Import)
and the search box into their own topics, keeping every topic id and link
target working; 4a the 15 new texts in NEW-TEXTS.md are all approved;
5a release notes 1.0.30-1.1.3 get no summary; 6a the glossary takes the Input
Tester's on-screen title.

## Your job

Apply your area's audit list (`claude/audits/2026-12-18-language-audit/<AREA>.md`)
to the real files, plus the NEW-TEXTS.md rows in your files. Read the
writing guide, the glossary and your audit list first.

- **Facts never change.** A rewrite may change words, order and sentence
  shape, never what the program does or says happens. When a proposal in the
  list changes a fact (e.g. "not written" → "not imported"), keep the fact.
  If you can't tell, keep the old fact and list the row in your report.
- **Glossary words and on-screen names stay exact**, except the approved
  changes above ("wires" → "actions"; US spelling).
- **Keep placeholders, ids, object names, links, keys and HTML structure.**
  Change text only, never logic, layout or behaviour (new texts excepted,
  which add a line where the list says).
- **Rows marked Unsure:** apply only when the string is clearly shown to the
  reader; otherwise leave it and list it.
- **Tests that pin the old wording:** update them in the same change (Grep
  `test/` and `native/crates/**` for each old string you change). Do NOT
  edit `test/golden_files/*` or crate `testdata/` golden/expected files and
  do not touch `test/unit/frozen_backend.py`: the batch builder regenerates
  those. List the ones you expect to change.
- **Program map:** where a page in `claude/program-map/` quotes a string you
  changed word for word, update that quote (the DOCS agent does the glossary
  and style papers, not the map).

## Your branch and commit

You work in your own git worktree (on E:). When done, make ONE commit on
your branch. The message: a one-line summary, a blank line, what changed, then
`Spec: <page> <S refs>` for map pages you updated, or
`Spec: none (wording only, D-WRITING-GUIDE)`, then
`Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
Do not push, merge, rebase or switch branches.

## Rules (from the user's CLAUDE.md; follow exactly)

- **No builds:** do not run cargo or build anything. Rust builds happen once,
  later, in the batch build. Your report says which tests you changed and
  why they would fail on the old text.
- **Python tests you may run** (targeted only, for the files you changed),
  with a temporary home so nothing touches the user's real data:
  `USERPROFILE=E:/Claude/tmp/<AREA>-home PYTHONUNBUFFERED=1 <venv python> test/run_tests.py <test files> 2>&1 | python tools/agent_log.py <AREA>`
  (venv python:
  `/c/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe`).
  Every shell command you run is piped through `tools/agent_log.py <AREA>`.
  Never start the program or the Input Tester; never touch the user's running
  Gremlin-Platforms or `C:\Users\Stacie\Gremlin Platforms`.
- **Never walk the whole disk:** never run `find /`, `find /c` (or any
  `find`, `ls -R`, `grep -r`, `du`, `tree`) that starts at `/`, `/dev`,
  `/proc`, `/cygdrive` or a whole drive. Search only named folders, or use the
  Grep/Glob tools. (A whole-disk find blue-screened this PC four times.)
- **C: is for Windows only.** Write nothing on C:.
- **No artifacts.**
- **Change control:** behaviour is the approved spec in claude/program-map/.
  Wording follows D-WRITING-GUIDE (approved). Anything that would change
  behaviour: stop and list it; don't do it.
- **Temporary code has a removal plan:** you shouldn't need any. If you do,
  stop and report instead. Code made unused by your change is deleted.
- **Time budget:** in your prompt. Check in if you need more.
- **Final report:** start and end time (`date +%H:%M`), counts (rows applied,
  skipped and why), tests changed, golden files expected to change, rows
  needing the user, and your commit id.
