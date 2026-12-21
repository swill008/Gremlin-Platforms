# Python-style errors, round 2 (user 2026-12-21, question 13 a, "approved as recommended")

Read RULES.md, WAVE3-RULES.md and .claude/CLAUDE.md (change control; "Files stay small and
split by subject": no file over 1,500, new code in its own small module, report line counts).
No cargo: other agents are fixing compile errors in act-stage2.

Q19-PYERROR did the editors (commit 4dc8b99d1, branch merged into your base): read
native/crates/ui/src/editor_error.rs and that commit first and follow the same design.
- One plain error type per area (its own small file), variants named by what happened,
  Display = the program's own log text "<what>: <detail>". Delete the old PyError type and every
  helper only it used (no dead code).
- Reword Python-style DETAIL texts in your files into plain words (e.g. "'NoneType' object has no
  attribute 'index'" -> say what was missing; "badly formed hexadecimal UUID string" -> "not a
  valid device id"). Log lines and saved answers change; NOTHING shown on screen changes — if a
  text reaches the screen, keep it exactly and say so in the report.
- Update saved answers (goldens) for the changed log/error strings only; list each file and the
  kinds of change (old prefix -> new).
- Spec: section 2/3 lines on the pages owning your files; a section-12 row
  "2026-12-21: ... (user, question 13 a)". One commit, `Spec: <page> (question 13 a)`.
- Report: files, line counts before/after, saved answers changed, anything unsure to compile
  (file:line), start/end clock.
Never run find/ls -R/grep -r from /, /dev, /proc or a whole drive.
