# Language audit brief (2026-12-18)

Shared brief for the 10 read-only audit agents. The user approved
`claude/writing-guide.md` on 2026-12-18 and asked for an audit of every line
the reader sees against it. Nothing in the program changes in this step.

## Your job

Read your area's files and list every reader-facing line that does not follow
`claude/writing-guide.md`, with a proposed rewrite that does. Read the whole
guide first (sections 1-8), then `claude/glossary.md` (the words to use).

- Reader-facing means: window text, buttons, menus, labels, messages,
  warnings, errors, tooltips, empty-list text, status lines, History lines,
  Help, What's New. NOT reader-facing: log lines (system.log, trace.log,
  `log::`/`tracing` macros), code comments, test files, internal error
  variants never shown, ids and object names.
- Lines that already follow the guide: leave out. Buttons and labels that are
  glossary words: leave out unless they break the guide (e.g. a vague verb).
- Never change a glossary word or an on-screen name in a proposal; keep bold
  on-screen names exactly as on screen. If you think a glossary word itself is
  wrong, put it under "Glossary questions", not in the table.
- Keep placeholders (`%1`, `{name}`, `" + name + "`) and say where they go.
- Follow the guide's choices: everyday contractions including can't/don't;
  "you" everywhere; "we" ONLY in What's New; sentences under 25 words,
  most under 20; paragraphs at most 3 sentences; no filler (please, simply,
  just, easily, basically, note that, in order to); no exclamation marks;
  messages = what happened, why (if it helps), what to do now.

## Output (your one file)

Write ONLY your file `claude/audits/2026-12-18-language-audit/<AREA>.md`:

```
# <AREA>: language audit
Files: <list or range>  ·  Started HH:MM  ·  Ended HH:MM
Counts: <N> lines checked · <M> findings (messages a, tooltips b, ...) · <K> new texts proposed

## Findings
| # | Where (file:line) | Kind | Today | Proposed | Guide rule |
|---|---|---|---|---|---|

## New text proposed
(places with no text today where the guide's "empty lists" rule would add a
line; same columns; each needs the user's approval on its own)

## Pinned by tests
(for on-screen text only: strings from your table that appear in test files,
with the test file names; grep test/ and native/crates/**/tests*)

## Glossary questions
## Unsure (shown to the reader or not?)
```

Kind is one of: button, menu, label, message, warning, error, tooltip, empty,
status, history, help, whats-new.

## Rules (from the user's CLAUDE.md; follow exactly)

- **Read-only.** Do not edit any file except your own audit file. No git
  commands that change anything (no commit, add, checkout, stash). Do not
  start, stop or control Gremlin-Platforms or any program; do not build.
- **Never walk the whole disk:** never run `find /`, `find /c` (or any
  `find`, `ls -R`, `grep -r`, `du`, `tree`) that starts at `/`, `/dev`,
  `/proc`, `/cygdrive` or a whole drive. Search only named folders, or use
  the Glob/Grep tools. (A whole-disk find blue-screened this PC four times.)
- **C: is for Windows only.** Write nothing on C:.
- **No artifacts:** never publish or update any artifact or page.
- **Live output:** if you run any shell command, pipe it:
  `PYTHONUNBUFFERED=1 <command> 2>&1 | python tools/agent_log.py <AREA>`.
  Prefer the Read/Grep/Glob tools, which need no shell.
- **Change control:** the program's behaviour is the approved spec in
  `claude/program-map/`; this audit proposes wording only and changes no spec.
  If a proposal would change what the program does (not only its words),
  put it under "Unsure" and say why.
- **Temporary code:** not applicable (you write no code); never add any.
- Time budget: the brief you were given says it. Check in if you need more.
- In your final report: your start and end time, the counts line, and the
  5 findings that matter most to a reader.
