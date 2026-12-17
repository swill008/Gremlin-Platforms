# Shared brief: code audit of Export / Import Device (Gremlin-Platforms 2.0.3)
Gremlin-Platforms is a joystick remapper (Rust + Qt/QML). Tools > Export / Import Device saves a device's folder (module.json, map, images), its wires (bindings with actions) per mode, and the output modules they use, in one `.gmap` zip, and imports it as a new device or onto an existing one. The user wants every failure and gripe in this feature logged; they are fixed LATER. You REPORT ONLY.

Repo (read only): E:\Users\Stacie\Documents\GitHub\Gremlin-Platforms, branch rust-port. Rust under native/crates (core, app, ui, actions). Approved behaviour: claude/program-map/08-history-pack-automap.md (S49-S116 plus decisions in section 12; a decision beats a statement), 03-modules.md, 04-profile-modes.md (S49: no profile edits during a Run).
Read first what is ALREADY KNOWN: claude/audits/2026-12-17-export-import-check/README.md (10 faults + smaller points from a live test). Don't report those again, but DO say if you find their exact cause, a wider reach, or a second place with the same fault.

## Rules
- Change nothing except your own report file. No cargo, no builds, no tests run, no git writes, no artifacts, no other agents. Never start the program, never touch C:\Users\Stacie\Gremlin Platforms.
- NEVER run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole drive: it blue-screens this PC. Use Glob/Grep or named folders.
- Pipe every shell command: `PYTHONUNBUFFERED=1 <command> 2>&1 | python tools/agent_log.py <AGENT>` (run from the repo root). Prefer Read/Grep/Glob.
- Verify every finding in the code end to end: follow callers and callees before you write it down; look for the guard elsewhere that would make it harmless. Unsure = mark PLAUSIBLE and say what would settle it. No padding: a short true list beats a long one. Say also what you checked and found right.
- The program is unreleased-style: no wishes for old-file compatibility. Not a style review.
- Time guess 5-10 min; note start and end with `date +%H:%M`.

## Report file: claude/audits/2026-12-17-export-import-check/audit-<AGENT>.md
For each finding: ID (<AGENT>-1...), FAILURE (wrong result, loss, crash, freeze) or GRIPE (annoyance, wording, layout), CONFIRMED (traced) or PLAUSIBLE, file:line, what the user does and what goes wrong (concrete), why (the code), the spec statement if any, the smallest fix idea, and why existing tests miss it. Worst first. Then "Checked and right" in a few lines. Final message: the list of IDs with one line each, start/end time.
