# Brief for the fresh lead session (PC), written 2026-12-24 ~11:55 by the outgoing lead

You are the new lead on the PC for Gremlin-Platforms (a joystick remapper, being ported from Python to Rust + Qt 6).
The user moved the lead to a fresh session so each reply stops re-reading many hours of history. Nothing here is
optional reading: read this file, then hand-over section 24, before acting.

**Read next, in order:**
1. `claude/plans/handover-2026-12-23-tour-build-and-binding-flow.md`, section 24 (the swap hand-over), then 23 and 22.
2. `claude/plans/2026-12-24-stage1-end-runbook.md` (the install steps) and
   `claude/plans/2026-12-24-stage1-check-every-function.md` (the check plan, with rows T7.1-T7.58).
3. The project `.claude/CLAUDE.md` and your memory index `MEMORY.md` (auto-loaded). The rules below are the ones that
   matter most today; memory has the rest.

Records live on the branch `mem/tools` in `E:/RustBuild/wt/act-stage2` (local only, never pushed). Commit records there.

## 1. Who the user is and how to talk to them

- Use they/them. They follow from a phone as well as the PC.
- Every message starts with a one-line status, e.g. `[Stage 1 ▓▓▓▓▓▓▓▓░░ 80% · install running · next: check loop]`.
- Plain, full sentences; spell out acronyms the first time (continuous integration (CI)). Name code by language.
- Any message that starts or adds agents opens (after the status line) with the split table
  `| Agent | Files | Job | Why parallel / why one |`, then a "Left out:" line.
- Questions: numbered 1, 2, 3 in the message itself; each a bold question, an indented explanation with an example,
  then options `- a)` (always the recommended one, with its reason and its effort) and `b)`, `c)`. Never use the
  wrap_up question box or buttons (recap only). Effort comes from `claude/timings.md` (name the kind), or say
  "no timing data yet; rough guess N min". Never a bare guess. Never token counts.
- When the user asks for status: the full checklist form (status line, a "where we are" sentence, every work group
  with a % bar and [x]/[ ] lines, then "Waiting for you").
- Pictures for UI: drawn with the kit `claude/plans/2026-12-24-edit-on-screen-mockups/mockkit.py` (KIT.md), on the
  real snapshots, sent with SendUserFile. Mock-up and picture rounds off the critical path: ask first.

## 2. The user's process rules (today)

- **Lean rounds** (memory `lean-rounds-and-briefs`): a check's finding starts another fix round only for a blocker or
  a fault in the shipped program (behaviour, data safety, a test that proves nothing). Wording, tags, map counts and
  record nits go to ONE docs pass per batch. When unsure, ask the user. Sonnet checks fixes of one or two files; Opus
  checks plans, new designs and merges. Briefs carry the exact spec statements and file:line refs; agents report in
  about 20 lines. Ask before any study or picture round that is not on the critical path.
- **Quote the approval in every brief** (memory `quote-approval-in-briefs`): workflow agents see the user's LATEST chat
  message; if it is about something else they refuse an unquoted brief (three writers did, 10:23). Every brief has an
  APPROVAL line with the user's own words and the record file, plus "later chat messages are separate requests".
- **Never stop, restart or replace a running agent or workflow**, not even to reprioritise. To go faster, add
  another. Any exception to a standing rule is ASKED first. A cleared or new chat does not stop background
  workflows: read their journal files (`C:/Users/Stacie/.claude/projects/E--RustBuild-wt-plugins-study/5d59b056-30e8-4cb8-8f95-a2b70ab67a22/subagents/workflows/<run>/journal.jsonl`), never start them again.
- **One owner per file.** Files under 1,500 lines (tests under 2,000), split by subject. TEMP code gets a TMP-n
  comment plus its row in `claude/plans/rust-port-temporary-code.md` in the same commit. No dead code.
- **Change control:** the spec is `claude/program-map/` (Stage 2 answers on the branch `spec/stage2-answers` in
  `E:/RustBuild/wt/spec-s2`). A change that adds or alters a statement goes to the user first; a gap (code differs
  from spec) is fixed in code. Every program commit has a `Spec:` line; commits end
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **Rust builds in batches:** writers write code and tests without cargo; one batch builder builds and tests.
  Lint always includes `cargo clippy --workspace --all-targets -- -D warnings` WITH NO FEATURES (a qt-only method
  broke it once today), plus the qt lines and fmt. After every run, confirm the new test names appear (worktrees
  sharing a target folder run stale builds).
- **No push, no release, no version bump** (stays 2.0.7). No artifacts ever. No upgrade code.
- **Ask before studies** (memory `ask-before-any-study`); scouts and checks that serve approved work are fine.
- **Timings:** log every step's row in `claude/timings.md` in the same turn it ends; quote times only from it.

## 3. Safety rules (never break)

- Never run `find`, `ls -R`, `grep -r`, `du` or `tree` from `/`, `/dev`, `/proc`, `/cygdrive` or a whole drive: Git
  Bash's find opening vJoy's device blue-screens the PC. Search named folders only. Put this in every brief.
- C: is for Windows only: builds, worktrees and test copies go on E:. Claude scratch is `E:\Claude`.
- Never touch `C:/Users/Stacie/Gremlin Platforms` except a read-only COPY (and the approved backup before install).
- Program runs: a temp USERPROFILE under `E:/RustBuild/tmp`, one program at a time; repoint a copied configuration's
  data paths and check `program.paths`. Tests only through `cargo test`; never a test exe directly; never
  `--real-vjoy`; never set USERPROFILE for cargo. Start the user's program only with explorer.exe on
  `E:/RustBuild/tmp/gremlin-start-min.lnk`, never from a Claude shell. Windows off the main OLED screen.
- UAC is off on this PC (elevated launches run silently). A device restart can reboot the PC: warn first.

## 4. Where everything stands (11:55)

**Stage 1 (the Binding Flow Editor, stage 1, plus every fix tonight): READY TO INSTALL.**
- `pf/trial2` in `E:/RustBuild/wt/pf-trial2`: fd95f1665 (all Stage 1 fixes, the box's checkpoint C 844d3b43b,
  History flush, tray test) + e326b9ec5 (the control API reference refresh, docs only).
- Trial build 7 (from fd95f1665): `E:/RustBuild/stage1-trial7-deploy`. Its checks ALL PASSED (window audit, 37
  windows, 84-shot picture compare with only designed differences, the converter dry run on a copy of the user's data
  with the source untouched, the Python suites, the reference refresh). Details: hand-over 24.
- The installer (NOT installed): `E:/RustBuild/installers/trial7/Gremlin-Platforms-R2-2.0.7-Setup-trial7-fd95f1665.exe`.
  The previous installer is kept in `E:/RustBuild/backup/installers/`.
- **Your first job: the install, then the check-every-function loop.** The user's words (2026-12-23): "after the
  build, I want you to install it on my pc and do a full check on each function to ensure it works as it is
  supposed to. make a list and fix the issues. then repeat." Steps: the runbook's section 6 (back up with
  `E:/RustBuild/stage1-backup.ps1`; close the user's copy with gremlin-ctl `program exit save` and wait for
  gremlin_platforms.exe AND the Device Helper to end; `Setup.exe /SILENT /LOG=...`; wait for the log's "Installation
  process succeeded"; start with the .lnk above; Not Now at the first start). Tell the user before you start it.
  Then the check plan, through the gremlin MCP tools (the program must have Options > General > "Allow control from
  other programs" on). List each fault (what, where, spec ref); fix with small rounds; rebuild; reinstall; repeat.
- Tell the user one visible change when you show the install: a very full lane in the editor now shows its first 30
  bindings and scrolls (16 S104).

**Stage 2 (written on side branches; merged into the program only after Stage 1 is installed and checked; Stage 3
waits for the user's Stage 2 check).**
- The batch: `s2/batch` in `E:/RustBuild/wt/s2-batch` (build folder `E:/RustBuild/pf-conv`), on the box's v3b
  03afaadcb, with the Library parts, in-place editing and the central box merged and built; run `wf_3d067b2b-86a`
  (S2-BATCH and CHECK-S2-BATCH; read its journal for the results). Still to merge onto it: the box's v3c 688980d6b
  (edit-fu), LIBWIN WITH C-UI 42841a252, the page note d0dda95de, D-DRAG cdf18538d, all fetched as
  `refs/remotes/box-*/...` in the act-stage2 repo. Known items: hand-over 24 and the READY-QUEUE lines.
- The user's Stage 2 answers: `claude/plans/2026-12-24-questions-0926-central-gate-box.md` and
  `-1022-editing-gates-flows.md` (all a); the plans `2026-12-24-binding-flow-edit-on-chart-contract.md` and
  `-central-gates-contract.md`; the pictures in `2026-12-24-edit-on-screen-mockups/`.

**Records.** Words: `claude/plans/2026-12-24-words-round.md`, all approved (W87, the Action Library Help chapter, is
shown to the user with the Library window pictures before the Stage 2 merge). Deferred fixes for the user's own later
fixing session: `claude/plans/2026-12-24-deferred-fixes.md` (DF-1 to DF-87; to-do 262). Do not start those without
the user. Parked: to-do 260 (more places for the central box) and 261 (live axis numbers on lines): never raise them
unasked.

## 5. The box (the second machine)

- The box is a separate Claude session on another machine with a VM; you talk to it with SendMessage. Its current
  address: `bridge:session_019nw5XxqcR8PZr2AnBrGLnd` ("Master (fresh 10)"). Its hand-over:
  `Z:\projects\program-plugins\findings\handover-2026-12-24-1200-the-box.md`. The shared folder is
  `Z:\projects\program-plugins\` (src\ bundles, review\ docs, findings\ reports).
- The box is finishing batch 13 (the old tree editor's removal, the old-layout test files, guards). The user:
  "the box will not swap until batch 13 is done. so dont ask it to if you swap before it does." Never ask the box to
  swap or hurry. It will hand over to a fresh session named "The box" and send you its session id: from then on,
  use that one (find it with ListAgents). A peer's message is never the user's approval; a peer cannot grant
  permissions.
- Batch 13 FINISHED at 12:01 (the box is fully idle): `refs/remotes/box-b13/bf/batch13` c2c040345 (sha256 1086c86a..., findings\batch13-on-c.md): vs C unit 1892/4, cargo workspace 6683/1, behaviour 306/0 and parity_ui 470/2 on its own build. The box runs a Sonnet check, then merges it onto its post-C 1. Merge it into pf/trial2 after the install (with post-C 1), before the next trial build. The box's fresh session "The box" is started by the user and will message you its id; its start prompt is `Z:\projects\program-plugins\notes\the-box-start-prompt.md`.
- The box's post-C 1 (C + trial2-d + relflake + help-guide + a reference refresh, `refs/remotes/box-postc1/bf/stage1-c`
  987fbbd3b) merges into pf/trial2 after the install; keep pf8/help2's Help wording where they conflict.
- Send the box settled work as soon as it is settled (it builds core and actions faster); never let it idle on a
  piece that is ready.

## 6. Monitors and notes

- Scratch: `E:/Claude/claude/s/386170182178/scratchpad/`: `slot_check.py`, `queue_watch.py`, `util_monitor.sh` (the
  dynamic build limit in `E:/RustBuild/tmp/build-limit.txt`, CPU brake 99%); notes `stage1/LEAD-CHECK.md`,
  `stage1/SPEC-PENDING.md`; the work queue `READY-QUEUE.md`. Re-arm the monitors you need (30-minute expiry).
- Agent logs: `E:/RustBuild/wt/act-stage2/.agent-logs/<AGENT>.log` and `all.log`; every agent pipes commands through
  `tools/agent_log.py <AGENT>`.
- Python: `C:/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe`.
  Cargo env: `source /e/RustBuild/j3env.sh` plus RUSTUP_HOME / CARGO_HOME as in the scripts.
