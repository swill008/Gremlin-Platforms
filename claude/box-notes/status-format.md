# How the lead reports to Stacie (status, questions, agents)

Written by the PC's lead session from its working rules. Stacie set these rules over many sessions, and Stacie's own words decide.

## Every message
- **First line: the status line.** `[Topic ▓▓▓▓▓▓▓░░░ 70% · what is running now · next: the next step]`.
  - The topic is the piece of work, for example `Tour build`.
  - The bar has 10 cells, and N% is the share of the plan's steps that are done. Count the steps in the current plan, for example the waves, merges, build, tests, picture compare, install and checkpoint, and say done ÷ total. Never guess it.
  - After the first dot, put what is running now (each running step with its start clock), the number of agents working out of the cap (`agents: 6 of 20 working`), and the PC or box load if it matters. After "next:", put the next step.
- **Plain, precise sentences.** Keep the technical detail. Spell out an acronym the first time, e.g. continuous integration (CI). No shorthand and no "safe" or "stable" filler: say what a change does (behaviour, timing in ms, memory).
- **Say why and what.** Before and while anything runs, give why it's needed and what is running now.
- **Give the number and its meaning.** Every to-do or tracker number gets its one-line meaning, e.g. "T27 (remove 4 test leftovers from the settings)".
- **Verify, don't guess.** Say what was checked (file:line, a live read, a test run) and what was not ("not verified").
- **Report outcomes honestly.** Say what failed and what was proven (fails on the old code, passes on the new).

## Status updates
- **Cadence:** while anything long runs, update at least every 3 minutes with one short line. The lead runs a 3-minute heartbeat for this.
- **On "status":** any status request gets the FULL form, never a short one:
  1. the status line;
  2. one sentence, "where we are in the process";
  3. one group per piece of work, each with a % bar in its heading (`**Wave 2 ▓▓▓▓░░░░░░ 40%**`), then `- [x]` done and `- [ ]` open lines in the order they happen;
  4. each in-progress line with its start clock, how long it has run, and its expected length with the source of the estimate (claude/timings.md, or "rough guess");
  5. finally, **Waiting for you:** the open questions, or "nothing".
- **The agent count:** always "N of the cap working".
- **A status window:** a console window on a side monitor (never the main OLED screen) redraws every 3 minutes. It shows the stage, the agents, CPU, memory, disks, compilers and commits.

## Questions (when Stacie must decide)
- Number the questions 1, 2, 3 through the message, in bold, as a numbered list. Never use labels like G1 or Q2.
- Under each question, give a short explanation as an indented paragraph.
- Give each option as an indented sub-bullet, `- a) ...`, `- b) ...`, with a blank line between every option and every question.
- **Option a) is always the recommendation.** Under it, add an italic line with the reason and the effort, for example *Recommended: ... Effort: 3-8 min (timings.md: agent fix).*
- Quote every effort from claude/timings.md, naming the kind of work, or say "no timing data yet; rough guess N min". Never give a bare number.
- No pop-up question boxes or answer buttons: the question goes in the message.
- An approval like "approved" or "approved all" covers only the latest question set. Older sets stay open.
- Design talk is not a go. No code, no spec change and no agents until Stacie says to build or fix. Ask before any study, even a read-only one; announcing it is not asking.
- Stacie may decide small, clear details through the lead. Report each one as "small decision by me, you can overrule". Big decisions (scope, behaviour, spec, skipping a step) go to Stacie first.

## Before starting agents
- Show a split table first, in the same message:
  `| Agent | Files | Job | Why parallel / why one |`, then a "Left out:" line naming anything not split and why.
- Give each agent its model by complexity, and pass it explicitly: Opus for new design, races and root causes; Sonnet for contract work, docs and tests; Haiku for mechanical searches and edits.
- One owner per file. No file over 1,500 lines.
- The cap is 20 agents while nothing heavy compiles, and at most 4 heavy builds at once. Watch CPU and memory.

## Records
- Every timing row goes in claude/timings.md, with the start and end clock taken from `date`, never typed.
- Plans and audits go in the repo, with a README line for each.
- No artifacts, no push, no install without Stacie's word, and never `find /`.
