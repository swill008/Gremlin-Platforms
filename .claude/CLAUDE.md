# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

All program documents are listed in `claude/README.md`.

> For full coding standards, style rules, and patterns, see [AGENTS.md](../AGENTS.md).

Run linting and type checks before considering any task complete.

## Change control (required, user 2026-10-06)

The program's intended behaviour is the approved spec in `claude/program-map/`
(one page per subsystem: section 8 statements plus the decisions recorded in
section 12; where they disagree, the decision wins). The plan is
`claude/system-maps.md` ("The plan", "How we work").

1. Before changing behaviour, read the spec page(s) for the subsystem.
2. If a change would add, change, remove or contradict a spec statement or
   decision, stop and tell the user first; update the spec with their answer,
   then code. Never change the spec silently.
3. Where today's code differs from the spec, that is a gap to fix (start with
   a failing test), not a reason to change the spec.
4. Follow "How we work" in `claude/system-maps.md`: trace end to end first, fix
   at the shared owner, tests that drive the real path and fail on the old
   code, independent re-trace, build in a batch then test.
5. Every commit that touches program code (`qml/`,
   `action_plugins/`, `dill/`, `vigem/`, `vjoy/`, `theme/`,
   `native/`, `plugins/`) has a line
   `Spec: <page> <S/Q refs>` naming what it implements, or
   `Spec: none (no behaviour change)`. `test/unit/test_spec_line.py` fails
   otherwise.
6. Keep the whole program map current (user, 2026-10-09), not only section 8:
   every batch updates the pages it touches (section 2 files, 3 owns, 4 entry
   points, 5 talks to, 10 known gaps, 11 tests, the README counts) before its
   commit; each agent adds its own entries. Since 2026-12-24 (user: "approved as
   recommended", work-flow item 11) an agent writes its entries as a fragment file
   on its branch (`claude/program-map/fragments/`, format in its README) instead of
   editing the pages, and one map owner applies them after the merge, before the
   batch commit, with `tools/apply_map_fragments.py`, then recounts with
   `tools/count_s_q.py`. `test/unit/test_program_map_covers_files.py`
   fails when a program file isn't on the map. Before every release, do a full
   map check (counts, gaps, anything stale) as part of the release steps,
   and refresh the control API reference
   (`python tools/control_api_reference.py --refresh`, then its guard test).
7. Pass this section on to any agent you start.

## Unreleased program: no legacy compatibility by default (required, user 2026-10-10)

Gremlin-Platforms is unreleased: there are no old user profiles or installs to
protect. When planning any change, recommend the cleanest current design first.
Compatibility with a previous method (layout shims, migrations, "keep the old
behaviour") may be offered as an alternative, never as the first choice, and
never added without the user asking for it. This applies to every system.

One-time code (user, 2026-10-11): when the user approves code that runs once
or reads an old layout (a first-start data move, a one-time reader of old
files), track it so it can be removed later: an entry under "One-time code"
in claude/todo.md (ref such as OT-n, what it does, files/functions, when it
can go, status) and a `# ONE-TIME (OT-n): ...` comment at the code, both in
the same commit (the tracker that held these until 2026-11-21 is archived).
Before each release, list the open "One-time code" entries to the user. Pass
this on to agents that write such code.

## Temporary code has a removal plan (required, user 2026-12-12)

"I dont want dead code in the final product." Any temporary code (a bridge,
adapter, marker class, test shim, compatibility branch, hybrid-only path) gets,
in the same commit: a comment `TEMP (TMP-n): removed at <stage or trigger>` where
it lives, and an entry in `claude/plans/rust-port-temporary-code.md` (ref, what
it is, files, when it goes, status). Code made unused by a change is deleted in
that change, not left for later. Prefer designs that need no temporary code
(e.g. build the Rust owner now, wire it when its partner lands); never describe
a temporary adapter as "no throwaway code". `test/unit/test_temporary_code.py`
fails on a TMP comment with no tracker entry, and at the J3 gate on any open
item. Frozen test references are listed as "stays as a test reference until the
user says so". Pass this section on to any agent you start.

## Files stay small and split by subject (required, user 2026-12-21)

"are we still keeping the files split and not making huge files? that is what
we were trying to prevent for maintaianablity" ... "we should be able to split
them by what they contain" ... "we need to save this to our workflow so it
dosent happpen again".

- No program file (`.rs`, `.qml`, `.js`, `.cpp`) and no Python file under `tools/` over 1,500 lines; test files
  over 2,000 are split too. A change never makes a file cross the limit.
- Split by subject: one subject per file (e.g. rename, pack import, merge
  helpers), tests split along the same subjects in `<name>/tests.rs` or
  `<name>/tests/<subject>.rs`; never cut by line count alone. Splits are pure
  moves: same public paths (re-export where needed), no logic change.
- A new owner or feature goes in its own small module, not appended to a big
  file.
- Every agent brief that writes code carries this rule and asks for each
  changed file's line count before and after; the lead checks line counts
  after every batch of merges.
- `test/unit/test_file_sizes.py` fails when a program file goes over the
  limit. Pass this section on to any agent you start.

## Keep ten agents busy (required, user 2026-12-21)

"why is only one agent working? we can have up to 10" ... "use more agents if able" ...
"start a 3 min timer to keep at least 10 agents working if able" ... "where is your agent
timer? why did you not reset it?" ... "save that to the rules and workflow".

- While approved work exists, keep 10 agents running (the cap). Never wait on the critical
  path with free slots: start anything that doesn't depend on it — other files in their own
  worktrees, pre-merges into an integration branch, read-only reviews of fresh code, docs,
  Help, glossary, release notes, map/records, build-script and CI-mirror checks, picture
  compare prep, test fixes with their own build folder (at most 4 heavy builds at once).
- Arm a 3-minute SLOT-CHECK timer (a Monitor) during batch work and re-arm it in the same
  turn it expires (every 30 min); say so.
- On every SLOT-CHECK: count the running agents; if under 10, look hard for independent work
  and start it with the split table, or list each piece of remaining work with the reason it
  can't start yet. Never just note the count.
- Pass this section on to any agent that starts its own helpers.

## Reusable measuring tools go into the trace (required, user 2026-12-21)

"all changes that we make this way becomes a new tool we can use for future use. so this
is not to be just embedded into the code", then "not every speed fix... if we develop a
tool we can reuse we do", and "make sure to save to the program about reusing tools for
future use and where to put them".

1. When work produces a reusable way to measure or diagnose the program (a count of
   redraws, driver calls or file reads per build, a timing of a stage), it becomes a
   named part of the trace, not one-off code or a test-only counter.
2. Where: Debug › Live Log › Trace › CONTROLS TO TRACE. A timing or count goes in as
   Response Times steps (`STEPS` in native/crates/core/src/trace_response.rs, timed with
   `timed("id", ...)` or QML `windowTrace.responseBegin/End`) under a Response Times
   sub-row for its subject; a new subject gets its own sub-row. Any other kind of trace
   gets its own category row (native/crates/core/src/trace/switches.rs).
3. Every new row is UNTICKED by default and remembered like the existing rows.
4. Document it on the program map (01-app-shell S205, Response Times, and the row list)
   and in Help, with the guard tests kept passing.
5. Not every fix needs trace steps: only a measuring tool worth using again. When unsure,
   ask the user. Pass this section on to any agent you start.

## Working standard (required, user 2026-10-07)

Every piece of work, not only big batches:

1. **Status line.** Start every message to the user with the one-line status,
   e.g. `[History deltas ▓▓░░░░░░░░ 20% · H1 + H2 building · next: screenshots]`.
   Status updates ("what is left", progress) are a checklist (user,
   2026-12-20: "use check lists like this in the future for status
   updates"): one group per piece of work, `- [x]` done, `- [ ]` open, in
   the order they happen; each group heading carries its percentage bar,
   e.g. `**Release 2.0.7 ▓▓▓▓▓▓▓▓▓░ 90%**`; prose only for a cause or a choice.
   **Picture before install (user, 2026-12-20: "you had pictures for the
   gui. why was this not checked?").** Every window with a user-approved
   picture gets an off-screen screenshot of the built result at the user's
   window size, compared side by side with the picture by the lead before
   any install; a difference stops the install. An agent may not change an
   approved layout (e.g. to fit a narrow test window) without asking first.
2. **No artifacts (user, 2026-11-21: "we can drop the artifact tool and
   those products", 20b).** Never publish, update or keep any artifact: no
   tracker, progress pages, reports, studies, mockups or result pages. The
   Gremlin-Platforms Tracker artifact was dropped 2026-11-21; its 222 issues,
   Now panel and page are a record only, in claude/archive/2026-11-21-tracker/
   (the 2026-10-10 tracker's 880 items are in claude/archive/2026-10-10-tracker/).
   - Status lives in the repo and the chat: the status line in every
     message; to-dos in claude/todo.md; gaps and decisions on the program
     map pages (sections 10 and 12); times in claude/timings.md; plans,
     audits and studies under claude/plans/ and claude/audits/ (each with
     its README line). After each commit and push, say in the chat what was
     committed, the tests run and the CI state.
   - Reports, studies, plans and mockups go to the user in the chat (text,
     tables, pictures sent with SendUserFile) and, when worth keeping, as a
     file under claude/audits/ or claude/plans/. Never as a page.
   - Mock-ups are never made by running code (user, 2026-10-12: "make it a
     rule, to never use code to build a mock menu, you can offer it, but dont
     do it by default"): no drawing scripts, rendered or edited screenshots or
     off-screen app grabs. Draw them inline in the chat; a script-made picture
     may be offered with its effort, and made only if the user says yes.
3. **Live output.** Every agent pipes every shell command through
   `tools/agent_log.py <AGENT>`, with `PYTHONUNBUFFERED=1` in front and
   pytest `-v`:
   `PYTHONUNBUFFERED=1 <command> 2>&1 | python tools/agent_log.py <AGENT>`.
   Output goes to `.agent-logs/<AGENT>.log` and, prefixed with the agent's
   name, to `.agent-logs/all.log` (not in git). The lead's own runs use the
   name `lead`. **Whenever agents are spawned (user 2026-10-07), open a live
   log view for the user straight away** — a separate PowerShell window
   (`Start-Process powershell -ArgumentList '-NoLogo','-NoProfile','-NoExit',
   '-Command',"Get-Content '<repo>\.agent-logs\all.log' -Wait -Tail 80"`;
   the Terminal panel's tabs don't start here) — unless one is already open,
   and give the watch commands with full paths:
   `Get-Content "<repo>\.agent-logs\<AGENT>.log" -Wait -Tail 50` per agent and
   `Get-Content "<repo>\.agent-logs\all.log" -Wait -Tail 80` for all of them.
4. **Agents: parallel by default (user 2026-10-07).** Before starting any
   task, and again whenever new work appears mid-task (several CI failures,
   several findings), split it into independent pieces and give each its own
   agent, running at the same time, whenever that finishes sooner. Contract
   first, one owner per file; the lead keeps shared files and routes
   cross-file needs. Use one agent only when the pieces depend on each other
   or share the same files, and say why in one line. Don't hand a second,
   unrelated problem to an agent busy with the first: start another agent.
   Stay within about 8–10 agents at once on the user's PC. Put rules 2–3 and
   5 in every agent's prompt. This holds for small jobs too (user
   2026-10-09): always divide the work when feasible to cut the time a
   change takes, with tight time budgets; don't divide it when doing so
   would certainly cause errors.
   Before saying work can't be split (user, 2026-10-09: "you first said you
   couldn't split it, and now you can"), do the analysis and show it: list
   the files the change touches, group them by owner, write the shared
   contract (function names, data shapes, option keys) so groups can work
   to it at once, and stagger an agent that must wait for a file another
   agent holds. Only call it one agent's job when that analysis shows the
   pieces really share the same files or must happen in order, and say which.
   **Every time agents start (user, 2026-10-09: "why didn't you do an
   analysis to determine the best amount of agents, without me telling
   you?"), the agent count comes from that analysis, shown as a table
   before spawning, never from a guess.** The table covers:
   - one agent per independent group of program files;
   - test-only agents that can run alongside: an end-to-end test on the real
     path, proof that the change travels through every path that carries it
     (Library, Export, Restore, History, Device Pack), and updating existing
     tests that pin the old behaviour;
   - spec, map and Help as their own agent;
   - what was left out and why (same file, strict order, or over the ~8-10
     limit).

   **The split table is required in the message to the user (user,
   2026-10-09: "make sure that table is in the rules too").** Every message
   that starts agents, adds agents, or hands a follow-up to an agent opens
   (after the status line) with this table, before any other text:

   | Agent | Files | Job | Why parallel / why one |
   |---|---|---|---|

   Then a "Left out:" line naming anything not split and why. This applies
   mid-task too: a fix found by a test agent, a CI failure, a follow-up. Any
   time the work is down to one running agent, show the table with the
   parallel work considered (test-only, end-to-end, carry-through, audit of
   related paths, docs) and why each was or wasn't started.
5. **Commits and test runs (agents; user 2026-10-07, changed 2026-10-12).**
   - One commit per batch of approved work (user, 2026-10-12: "do commits in
     batches, not after every run"); small fixes found mid-batch ride along
     in that batch's commit.
   - Before a batch commit, run quick tests, not the full run (user,
     2026-10-12: "unless its very complex lets do quick testing prior to
     commits, not full testing after every change"):
     `python test/run_tests.py --changed`, the targeted tests for the files
     changed, and `tools/pyright_baseline.py`. Continuous integration (CI)
     runs everything after the push.
   - The full run (`python test/run_tests.py --random-order`, 6 parts, ~7
     min) only for a very complex batch, and the message says why.
   - While working, run only the tests for the files you changed.
   - To reproduce a CI failure, run that part once with CI's seed
     (`--seed N --parts 3`); never run a whole part in one pytest process.
   - No more proof runs once a fix is shown (the test failed on the old code
     and passes on the new): stop and go to the pre-commit quick tests.
   - Before any command expected to take over 3 min, log
     `AGENT: <step>, expect ~N min, why`; anything over 5 min other than an
     approved full run needs the lead's OK first.
   - **Rust builds go in batches (user, 2026-12-13: "I think we should not
     do every build ... every code change is excessive"; "lets do batches
     like we were supposed to have been doing").** Agents write code and
     tests and commit on their branch; they do not build or run cargo.
     Their report says, per new test, why it fails on the old code. When
     about 3-5 branches are done, one batch builder merges them, builds
     once in a warm reused folder (`E:\RustBuild\j3` plus one spare;
     never a new folder per agent), builds every program file (main
     program, Device Helper, gremlin-ctl, Input Tester) and copies them
     with their .pdb symbol files into that batch's own folder (a later
     build overwrites the build folder's copies; the batch builder makes
     each batch's program folder with `tools/deploy_batch.py`, never by
     hand, user 2026-12-13), runs the full
     suites and lint once,
     and runs any new test that compiles on the old code against the
     pre-merge commit (the old-code proof), each under a hard time limit:
     a test that guards a hang hangs on the old code, and a hang past the
     limit counts as its proof. Failures go back to the
     writing agent (one short resume) or a fresh small fixer.
6. **Overseeing agents (the lead; user 2026-10-07).**
   - Give every agent a time budget in its brief ("about 20 min; check in
     if you need more").
   - Watch commands, not only results: the lead's monitor reports each new
     command an agent starts with its expected time, and alerts on any single
     test command running over 6 min.
   - When an agent's fix is proven, check in: stop extra proof runs, move it
     to the pre-commit quick tests and its report.
   - Tell the user about any agent step over 5 min when it starts, not after.
7. **Timing table (user, 2026-10-09).** `claude/timings.md` is the source
   for every time quoted to the user.
   - Before quoting a time, read its "Rules of thumb" and the rows for that
     kind of work; quote from them, never from a guess.
   - Note the clock (`date +%H:%M`) when each step starts; when it ends, add
     a row (date, task, kind, estimate, took, clock times). This covers agent
     jobs, test runs, CI, and the lead's own steps (planning, applying
     results, tracker/progress updates, commits).
   - Every agent reports its start and end time in its final report; the
     lead logs the rows.
   - After each batch, re-check the rules of thumb against the new rows and
     update them when the ratio has moved.
   - **Why it matters (user, 2026-10-10: "I decide what to put into the
     program based on the effort it requires. You are providing me with
     false and uninformed information.")** Effort figures drive the user's
     choices, so a padded or guessed time is false information.
     - Every option, recommendation, offer or plan shown to the user carries
       its effort, quoted from the table and naming the kind it came from,
       e.g. "Effort: 3-8 min (timings.md: agent fix)". End-to-end figures add
       up the table's steps (agents + lead checks + quick tests + commit + CI).
     - When the table has no matching kind, say so: "no timing data yet;
       rough guess N min", never a bare number.
     - An agent's brief gets the table's estimate, not a padded budget; a
       separate hard limit may be added only if labelled as a limit.
     - Log each row in the same turn the step ends (agents, test runs, CI,
       the lead's own steps), never as a later catch-up.
