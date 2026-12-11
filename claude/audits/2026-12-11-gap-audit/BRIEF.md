Repo: E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms (Windows, Git Bash). Job: audit the KNOWN GAPS (section 10) of the program-map page(s) you own against today's code, with PROOF for every verdict. Time budget about 10 min; check in if you need more.

User (2026-12-11): "now do the same audit for the map gaps" (same as the to-do audit: "ensure any claims are valid with proof. if the claim is not valid or stale remove it. I want to track only valid concerns.").

The map keeps closed gaps as history and its counts include them, so you CLOSE IN PLACE, never delete:
- Skip gaps already closed (struck through, "Closed", "fixed", "done").
- For each gap that is still marked open, decide one verdict:
  - VALID: still a real problem today. Proof: file:line with the quoted code, or a test you ran that fails. Edit the gap: append " (checked 2026-12-11, gap audit: still open; proof <file:line or test>)".
  - FIXED: fixed in code. Proof: commit hash + subject, test name, or file:line showing the fix. Edit: strike through the gap's title/claim with ~~...~~ (in the page's existing closed-gap style) and append " Closed 2026-12-11 (gap audit): <proof>."
  - STALE: no longer applies (the code, feature or file it names is gone or replaced, or the claim is wrong). Edit like FIXED but "Closed 2026-12-11 (gap audit), no longer applies: <reason with proof>."
  - USER: only the user can settle it (an open question, a planned feature such as SENSITIVITY-FROM-CARD or DISCONNECTED-CARDS, a hands-on or live check on the user's hardware, "untried live"). Edit: append " (checked 2026-12-11, gap audit: waits for the user — <why>)". Never close these.
  - UNPROVEN: you cannot show it either way: leave the gap unchanged; list it in your verdict file with what you checked. The lead decides.
- Do not change section 8 spec statements or section 12 decisions. If a gap is a place where code differs from a spec statement, it is VALID until the code matches.
- Keep the page's style and line endings (check with `file`); full plain sentences.

Also write your verdict file claude/audits/2026-12-11-gap-audit/<AGENT>.md (create the folder if missing): per open gap
```
### <page> <gap id or number> — <short title>
Verdict: VALID | FIXED | STALE | USER | UNPROVEN
Proof: <file:line + quoted code, commit hash + subject, test + result, or reason>
```
At the end run the map guards with the Python below: test/unit/test_program_map_covers_files.py and test/unit/test_spec_test_tags.py (pytest -v -p no:randomly).

Rules (required):
- Never run `find /`, `ls -R /`, `grep -r` or `du` from `/`, `/dev`, `/proc`, `/cygdrive` or a whole drive: it blue-screens this PC through the vJoy driver. Search only named repo folders, or use Grep/Glob.
- Pipe every shell command through the log tool: `PYTHONUNBUFFERED=1 <command> 2>&1 | python tools/agent_log.py <AGENT>` (pytest with -v). Python: `C:\Users\Stacie\AppData\Local\pypoetry\Cache\virtualenvs\joystickgremlin-4UY8FelE-py3.13\Scripts\python.exe`; run only single targeted tests, never a whole folder; tests never load real vJoy. Do not start the program; no artifacts; no commits (the lead commits).
- Final report: start and end time (`date +%H:%M`), counts per verdict, any gap you were unsure about, and changes needed in files you don't own. Brief.
