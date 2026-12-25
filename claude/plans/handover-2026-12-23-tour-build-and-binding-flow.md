# Hand-over, 2026-12-23 08:50: the feature-tour build is running, and the BINDING-FLOW design is in progress

Read this first after a compaction or a cleared chat. It is written so that a fresh session can pick up exactly where
this one stopped. Everything is in worktree `E:\RustBuild\wt\act-stage2`, branch **mem/tools**, local only and
**never pushed**. The session's own folder, `E:\RustBuild\wt\plugins-study`, is not touched.

## 1. Where things stand, in one paragraph

This morning the user toured the new tool features on their installed copy. The tour produced a list of 30 items,
T1-T30, all decided (`claude/audits/2026-12-23-feature-tour-list.md`). At 08:4x the user said "start the changes we
already worked out of the tour", so a build of the approved items is **running in a background workflow**: wave 0
writes the spec, then ten code groups work on their own branches. At the same time the user is **designing a new
feature, BINDING-FLOW** (a graphical binding flow chart, to-do 249). Its design is at **decision A**, waiting for the
user's answer. The user then asked for this hand-over because the chat is being cleared.

## 2. The running build (check this first)

- **Workflow:** task `wls2exhnm`, run id `wf_240b9a0c-9cf`, name "tour-build-wave-0-1". It was started at about 08:45.
  - Script: `C:\Users\Stacie\.claude\projects\E--RustBuild-wt-plugins-study\6e77d552-aaea-4575-bc01-4be0f708d7d1\workflows\scripts\tour-build-wave-0-1-wf_240b9a0c-9cf.js`
  - Journal, one result line per finished agent:
    `C:\Users\Stacie\.claude\projects\E--RustBuild-wt-plugins-study\6e77d552-aaea-4575-bc01-4be0f708d7d1\subagents\workflows\wf_240b9a0c-9cf\journal.jsonl`.
    **Read it before assuming anything.** Each line is `{"type":"result","result":...}`. Parse it with `json.loads`.
    If you print, use `sys.stdout.reconfigure(encoding='utf-8')`, because `python -I` ignores PYTHONIOENCODING.
  - Resume, if it stopped: `Workflow({scriptPath: <script>, resumeFromRunId: "wf_240b9a0c-9cf"})`.
- **The contract every agent follows:** `claude/plans/2026-12-23-tour-build-contract.md` (commit 9c786526f). It holds the
  waves, the ten groups and the files each owns, the interfaces between groups, the rules, and a "Spec refs" table that
  SPEC fills in.
- **Wave 0, SPEC (Opus):** commits docs straight on mem/tools in act-stage2: program-map statements tagged
  D-TOUR-2026-12-23, glossary rows, and the spec-refs table.
- **Wave 1, ten code groups:** each made its own worktree, `E:\RustBuild\wt\tour-<group>` on branch `tour/<group>`, from
  mem/tools after SPEC's commit. The groups are PRIV, DIAG-CORE, DIAG-UI (Opus), TRACE-CORE, TRACE-UI (Opus), ROWLOOKUP,
  LOGS-CORE (Opus), LOGS-UI (Opus), NAMES-DOCTOR and GROW-SCROLL. **None runs cargo.** Each reports its commits, files,
  tests (with why each fails on the old code), interface notes and anything left over.
- **What the lead does next, in order:**
  1. Read the journal. Note each group's leftovers and interface notes, and check that the interfaces agree with each other.
  2. **Merge** the branches into mem/tools with `E:\Claude\claude\s\697978981186\scratchpad\merge_branches.sh tour/<a> tour/<b> …`.
     It word-merges text conflicts under `claude/` and prints NOT VERBATIM lines; check every one of them, because word
     merges have mixed up table rows before. It stops on a code conflict: fix those by hand. Merge in small groups and
     compile-check after each.
  3. **Compile check after each merge** (memory compile-check-after-merge): `cargo fmt` and the four clippy lines:
     - `--workspace`
     - `-p gremlin_ui -p gremlin_ui_shim --features gremlin_ui/qt_base`
     - `-p gremlin_app -p gremlin_input_tester --features gremlin_app/qt,gremlin_input_tester/qt`
     - `-p gremlin_qt_tools --features gremlin_qt_tools/qt`

     All four take `--all-targets --locked -- -D warnings`. The environment: `source /e/RustBuild/j3env.sh` (CARGO_TARGET_DIR=E:/RustBuild/j3, sccache) plus
     `RUSTUP_HOME='C:\Users\Stacie\.rustup' CARGO_HOME='C:\Users\Stacie\.cargo'`, with the Qt bin folder on PATH.
     Compile errors go to a small fixer agent, or back to the group.
  4. **Wave 2, WORDING** (a new workflow): T21 (tick → select / clear / checkbox, everywhere people read or type,
     including API names such as `liveLog.trace.tick` → `liveLog.trace.select`, but not internal code names and not
     timer ticks) and T29 (say "the profile is running", "start the profile", "stop the profile"; "Run" and "Stop" only
     for the buttons and states, as glossary D-WRITING-GUIDE already says; T6's message becomes for example "The profile
     isn't running. Start the profile, then try again."). Run 4-5 agents by file group, after wave 1 is merged.
  5. **Build:** `/e/RustBuild/stage2-build.sh` → `E:\RustBuild\act-stage2-deploy\app` and `\res`. Then the full Rust and
     Python suites (only through `cargo test`; the window_audit tests need
     `GREMLIN_WINDOW_AUDIT_EXE=E:/RustBuild/act-stage2-deploy/app/gremlin_app.exe` and
     `GREMLIN_RESOURCE_DIR=E:/RustBuild/act-stage2-deploy/res`), the window audit, `test/parity_ui --parts 3` with a temp
     USERPROFILE, and `test/behaviour/test_future_calls.py` with GREMLIN_BEHAVIOUR_PROGRAM.
  6. **Picture compare:** screenshot every changed window on an off-screen test copy and compare it with the approved
     pictures (section 6). **Show the user before any install** and ask for the install. Installing on the user's PC
     always needs their word: memory no-release-until-told. For how to install, follow memory install-wait-for-setup-log.
  7. Records: timing rows in `claude/timings.md`, the tour list's status per item, to-dos, the map check, and this hand-over.
- **Not in the build, waiting for the user:** **T27**. Remove 4 test-run profile paths from the user's real
  `C:\Users\Stacie\Gremlin Platforms\configuration.json`, two Claude scratchpad demo profiles and two
  `…\Temp\gremlin_*_check.xml`, after a backup. Asked twice and not answered yet.

## 3. The tour list: what was decided (the full text is in the list file)

- **Done:** T3 (the old Python `crash.log` moved to the Recycle Bin; a copy is in `E:\RustBuild\backup-2026-12-23-fixes`);
  T9 (no fault: the user had unticked the boxes); T13 (no change). The stuck tick from T7 was switched off on the user's
  copy through `trace.set`.
- **To build (wave 1):** T1, T2, T4, T5, T7, T8, T10, T11, T12, T14-T20, T22-T26, T28. **Wave 2:** T21, T29 and T6's message.
- **Important specifics the agents must get right** (also in the contract):
  - T7 and T10: clicks by row id through a shared `qml/row_lookup.js`, and the Trace list folding to a **tab** (not the strip).
  - T14 and T19: Save Diagnostics shows a tree with Suggested / All / None. Suggested ticks the screenshots and keeps the
    device pictures in the exports.
  - T22: a **Show Zip File** button.
  - T28 (all decided, the full sweep):
    - a new **Options › Logs page** (picture 1b): Logs folder, Diagnostic logs, Log When Not Responding, "Each log is up
      to (MB)" 1, "Older copies to keep of each log" 1, "Trace file (trace.log) up to (MB)" 5, "Crash dumps to keep" 5,
      and the sentence "When a log is full, the oldest copy is deleted.";
    - General loses Diagnostics, and Folders loses Logs folder;
    - the Debug tab **keeps** its level buttons ("so it can be changed live while the log runs");
    - every Clear button **empties in place** (the trace's is renamed **Clear Log** and leaves trace.log.1 alone);
    - Open Logs Folder and Show Trace File become **Log Files…**;
    - the Log Files window has Show per row, Empty for logs in use, Open Logs Folder, and the Recycle Bin after asking;
    - crash.log rotates **at the next start, after the previous-run check**; crash dumps keep the newest N;
    - `trace.set` loses `max_mb`; log settings go into History; the Input Tester gets the pointer line.
  - T26: the one-size rule for buttons and drop-downs whose text holds a name or a list. Confirmed wrong today: Points
    (T25), the Library's "Replace … with my edits", and the Sensitivity window's Remove button and axis name. The
    Library "Send them to" drop-down was a false alarm.
- **T30:** BINDING-FLOW, the new feature (section 4). It is not part of this build.

## 4. BINDING-FLOW design (to-do 249): where we are

The user's direction: the explainer (binding.explain) stays a troubleshooting tool and is **not** this feature's base.
Design it now, so that it can join "one large run".

- **Method:** the design-doc-writer skill: one question at a time, recommended option first as a), evidence from the code.
- **Files:**
  - working notes `claude/plans/2026-12-23-binding-flow.notes.md` (append-only; read it fully first);
  - the final document `claude/plans/2026-12-23-binding-flow.md` (not written yet; it is written at the end, following
    the skill's outline in `.claude/skills/design-doc-writer/references/document_outline.md` of the plugins-study worktree);
  - the concept picture `claude/plans/2026-12-23-binding-flow-pictures/flow-concept.png` (drawn by `mock_flow.py`).
- **Phase 0 answers:**
  - Q1: both building and watching live.
  - Q2, revised by the user: a full node editor filling the program window. A foldable setup tree is on the left. The
    canvas shows a full overview or is filtered to one control. Every box is movable, links are selectable, editable and
    deletable, and actions are placed from a palette and linked by drawing lines.
  - Q3: a Flow view on the Device Bindings page, reached by a **new main-window button** and a **right-click item**.
  - Q4: full editing, through the existing editors and History.
  - Q5: **both**: an editor with no live lights while the profile is stopped, **and** a **dry run** (press a control and
    see the path it would take, with nothing sent to vJoy).
- **Grounding findings** (5 explorers; raw `E:\RustBuild\mem\impact\flow-grounding.json`; summarised in the notes):
  - bindings are trees of library actions;
  - Device Bindings edits go through `ControlLayout` begin_pane / commit_pane;
  - History records whole saves;
  - EditLock stops edits while the profile runs;
  - no single list of action kinds exists;
  - mode, claim and pause aren't actions;
  - the live PathRecord reaches RunObservers on the input thread;
  - a dry run needs a build-only wiring;
  - the device-map editor has pan, zoom and drag patterns but isn't a node editor;
  - nothing stores layout today.
- **Checked while discussing A:** the profile already **shares actions**, nested ones included. Every action is one
  library entry, and container lists hold `<action-id>` references: `core/src/profile_model/library.rs`,
  `actions.rs::reachable` (seen-set), `inputs.rs::users_of`, `library_ops.rs::shared_with`; glossary row 146, spec 04 S71.
  So the file is already a directed graph of shared actions. **No loop guard was found**: the chart must refuse a link
  that would make a loop. Not checked yet: how the run engine treats the memory of a shared Tempo or Smart Toggle.
- **The decision tree**, in the order the user accepted:
  - A: what a line means;
  - B: mode, claim and pause boxes;
  - C: one owner for the list of actions and their kinds;
  - D: where it lives (a view inside Device Bindings, or its own page; it shows the whole setup);
  - E: box positions (saved where, and whether a move counts as a profile change and goes into History);
  - F: editing gestures, undo and the edit lock;
  - G: the live layer (an observer, the axis rate limit, timing detail);
  - H: the dry run (build-only wiring, a mode picker, held inputs, script bindings);
  - I: drawing and layout (retained lines, auto-layout, zoom);
  - J: entry points (toolbar width, a page hook for the right-click item);
  - K: the spec page, Help and glossary;
  - L: the scope of the first build.
- **Waiting for the user, decision A:** "What should a drawn line mean?"
  - **a) recommended:** the profile's own structure plus the middle way. Lines are the existing lists; a second line into
    a box shares it, nested or not; loops are refused; joining actions such as "All of / Any of" come later.
  - b) the profile's own structure only.
  - c) a new graph of wires in the profile, with a new engine and readers.

  The user said backwards compatibility is no longer a concern, so this was weighed on its merits (table in the chat and
  notes). Ask it again when the user is back, then continue with B.

## 5. State of the PC and the program

- The user's copy runs the 02:02 build of dev 2.0.7, installed 02:09, started with `--start-minimized`. It was pid 34260
  this morning; check it again by command line (no `--test-home`).
- `gremlin-ctl` is at `E:/RustBuild/act-stage2-deploy/app/gremlin-ctl.exe`. The Gremlin MCP tools failed today with "No
  module named 'gremlin'": use gremlin-ctl.
- Backups: `E:\RustBuild\backup-2026-12-22-night` and `E:\RustBuild\backup-2026-12-23-fixes` (each holds the data folder
  and the previous Setup.exe).
- No monitors run now. A live agent-log viewer window is open ("Agent logs (memory)", PowerShell pid 12692, following
  `E:\RustBuild\wt\act-stage2\.agent-logs\all.log`).
- Things learned about the user's data:
  - a hidden unplugged device `2e8681b0-a954-11f1-8001-444553540000`, first seen 2026-12-16 17:25 and unnamed, still has
    "all" and Out-of-step selected; T24's build will show it;
  - the EVO R's Out-of-step check is off;
  - the Gladiator sticks were plugged in at 05:11.
- **Capturing the Input Tester safely** (used today): `E:\RustBuild\mem\impact\pics2\TESTER-SHOT\lead_shot2.ps1` with
  `mover2.ps1`. The process is per-monitor DPI aware; a 50 ms mover sends the window to DISPLAY2, which has the same 150%
  scale as the main screen; the tab is clicked with a PostMessage; CopyFromScreen captures it; the tester is closed by
  pid. Stop the mover by pid afterwards; it was left running twice.
- The picture tools: `claude/audits/2026-12-23-growing-pictures/highlight.py` (dims the rest, outlines in orange, adds a
  note), the mock scripts in `claude/plans/2026-12-23-tour-pictures/` and
  `claude/plans/2026-12-23-log-settings-pictures/`, and the pictures' own README files.

## 6. Approved pictures (the picture compare uses these)

- `claude/plans/2026-12-23-tour-pictures/`:
  - save-diagnostics-tree.png (T14, approved);
  - save-diagnostics-suggested.png (it predates the screenshots being ticked);
  - save-diagnostics-scanning.png (T1, approved);
  - log-files-window.png (T20, approved);
  - trace-list-open.png and trace-list-tab.png (T10, approved: the tab);
  - trace-list-unplugged.png (T24, approved).
- `claude/plans/2026-12-23-log-settings-pictures/` (T28, approved: "the rest look good", with the Debug tab keeping its
  level buttons): 1b-options-logs-page, 1-options-general, 2-options-folders, 3-livelog-debug (redrawn: only Open Logs
  Folder changes), 5-trace, 6-trace-options (Clear Log), 7-log-files-window-after, 8-input-tester-logs.
- No picture exists yet for T11 (the folded State line), T15 (the describe box), T22 (Show Zip File) or T25 (the Points
  count). Show the user screenshots of these before installing.

## 7. How to talk to the user (memory rules that came up all day)

- Start with the status line `[Topic ▓▓▓░░ N% · …]`.
- Number the questions 1, 2, 3 in bold; put the recommended option first as a); give an effort from `claude/timings.md`
  or call it a rough guess. Never use the wrap_up ask or buttons; put the questions in the message.
- Show the split table before starting agents.
- Use pictures (on real screenshots where possible) for anything on screen. The user wants an image whenever a screen is
  being discussed: "text can be very difficult to describe".
- Verify, don't guess: say what was checked in the code, live or on a test copy, and what wasn't.
- Never `find /`. C: is for Windows only. No push, no install without the user's word, no artifacts. Use test copies off
  the main screen (OLED).
- Records go in the repo: the tour list, audits, plans, timings. Commit records as you go, with
  `git commit -- <paths>` while agents share the worktree.

## 8. Update 09:02 (after the cleared chat)

- **The build did NOT stop when the chat was cleared.** The run `wf_240b9a0c-9cf` (task wls2exhnm, owned by the cleared
  chat) kept going: SPEC committed aca3f82b0 at 08:59:24, and the ten groups started at 08:59:49 in `E:\RustBuild\wt\tour-*`.
  Its agents' transcript files are written late (SPEC's showed 08:51:25 while it worked until 08:59), so a file's time is no
  proof that an agent stopped. The run reports to the cleared chat, so its results reach no one by themselves: **watch its
  journal** (path in section 2). The lead's watcher is `E:\Claude\claude\s\386170182178\scratchpad\watch_tour.py`.
- A second copy of the build (`wf_aac6d0b3-754`, task wvhq2hx1o) was started at 08:58 on the wrong belief that the first had
  stopped. It was stopped at 09:01. Its ten agents only read files and ran `git status`; none wrote, committed or changed a
  worktree (checked in their transcripts).
- **T27 done** at 08:58 (user "3, ok"): backup `E:\RustBuild\backup-2026-12-23-t27` (788 files, identical), program closed,
  the 4 paths and the two matching last-mode records removed, program started from its Start menu shortcut, clean log.
  The program now runs as pid 26972 (parent explorer.exe), with no `--start-minimized`.
- **BINDING-FLOW moved to its own session** at the user's request: "BINDING-FLOW design (to-do 249)",
  `local_20f02f9b-33a9-437e-8822-cd41ff906184`, sharing act-stage2. It owns the notes, the final design document, the
  pictures folder and the to-do 249 lines. The lead no longer carries decision A.
- Next for the lead: unchanged from section 2 (read results, merge in small groups, compile check, wave 2, build, tests,
  picture compare, show the user).

## 9. State at 10:01 (read first after a compaction)

- **Wave 1 is finished** (all 11 agents of run wf_240b9a0c-9cf, 08:49-09:24). Merged into mem/tools, compile-checked
  and tested: GROW-SCROLL, NAMES-DOCTOR, PRIV, DIAG-CORE, ROWLOOKUP, LOGS-CORE, LOGS-UI (lead compile fixes f8e1819af:
  new `app/src/log_settings.rs`; ed2cf97c5 safe-save guard entry; 1cbe14a8d finished a conflict that a CRLF slip had
  committed with its markers).
- **Not merged yet, each being joined by a fixer** (the halves were written to different interfaces):
  - Save Diagnostics: branch `tour/diag-fix` (worktree `tour-diag-fix`) = DIAG-UI joined to DIAG-CORE (DIAG-FIX), then
    REVIEW-DIAG found 2 blockers + 10 should-fix (`E:\Claude\claude\s\386170182178\scratchpad\review_diag.md`). Round 2
    (workflow wf_d334ea9e-c7e, task wsx81ccwv, from 10:00): DIAG-FIX2 on `tour/diag-fix` (zip and dialog, build folder
    split-rust2) and DIAG-RUNNING on `tour/diag-running` (worktree `tour-diag-running`, Running now's sections, the
    Health section's privacy scope, last-run wiring; build folder j3b), then REVIEW-DIAG2 over both. Merge both into
    mem/tools after that review.
  - Trace tab: branch `tour/trace-fix` (worktree `tour-trace-fix`) = TRACE-CORE + TRACE-UI joined on top of the LOGS pair
    (workflow wf_102579c5-db1, task w489ygesp, from 09:26; build folder split-rust1), then REVIEW-TRACE.
  - At the last merge: the `trace_window::Device` literal in `ui/src/backends/diagnostics/tests.rs` needs
    `connected: true, last_seen: None` (TRACE-UI's new fields; the diag fixers don't own that change).
- **Wave 2 (wording)** is planned in the contract (section "Wave 2", 77226f7b4): seven groups and the API rename table.
  It starts once diag and trace are merged.
- **Follow-ups from every report:** `claude/plans/2026-12-23-tour-build-followups.md` (lead wiring, living documents,
  things to show the user at the picture compare, recorded-not-built).
- **Small decisions by the lead, told to the user:** the API rename table; Clear Log is enabled only when trace.log has
  content; a failed privacy check says "The privacy check couldn't run: <reason>.".
- Watchers: `scratchpad\watch_fixers.py` (3-minute heartbeat). The old run's results were read from its journal.

## 10. State at 12:06

- Merged into mem/tools and compile-checked: every wave 1 group, the Trace tab (TRACE-FIX, TRACE-FIX2, TRACE-NITS
  + the lead's nested-step bound), Save Diagnostics (four fix rounds, each reviewed; merge 3334db2a5). The countdown's
  unplugged-stick filter is the lead's (uncommitted until compile check 6 passes).
- User answers today, all in the spec: S149 (Clear Log while trace.log has content), S254 (the profile's name and path
  need The open profile), S240/S253 (every save checks its zip, then reports), S212 (Save gathers off the window's
  thread). The gremlin MCP tools are fixed for sessions in plugins-study (5710000d2).
- Next: wave 2 (script `E:\Claude\claude\s\386170182178\scratchpad\wave2.js`: six wording groups + SAVE-WORKER for 4 a and
  REVIEW-DIAG4's points, then W-TESTS, then REVIEW-WORDING), merge, compile, one build, the full suites, the picture
  compare, screenshots to the user, install only on the user's word, then a local checkpoint tag.
- **BINDING-FLOW (to-do 249, T30): designed, not built, handed back to the lead.** The user (11:45): "before we begin the
  binding flow design. I want this current build to finish and to be a check point. after that we can discuss the new
  design." Design `claude/plans/2026-12-23-binding-flow.md`, notes beside it, 13 final screens in
  `claude/plans/2026-12-23-binding-flow-pictures/final/`, the design session's hand-over note
  `C:\Users\Stacie\AppData\Local\Claude-Data\claude_pzs8sxrjxfjjc\side-session-notes\local_caf21793-e9a4-4dc6-ade0-ac41d4bce98c\2026-12-23-binding-flow-handover.md`.
  The user is reviewing the 13 screens. Lead's part at build time: spec page 16 and pages 01/04/05/06/08/13, the
  glossary rows (decision K), Help, the converter's ONE-TIME entry.

## 11. State at 14:45: the tour build's local checkpoint

### 11.1 What the checkpoint is

The user closed the tour build out at 13:41 ("for now, we need to close this out, so we can do the redesign that is
waiting") and answered question 10 with "a" at 13:57. The checkpoint is therefore a local one (no push, no install):

- The code, with every group merged into mem/tools.
- The quick tests: cargo fmt, the four clippy lines, the Rust crate suites, the changed Python tests, the lint
  baseline, and the helper box's Windows compile check (11.3).
- ONE build, and every window opened off-screen (postbuild.sh step 2).

**Not checked at the checkpoint** (all of them move to the BINDING-FLOW redesign's first full build): the window audit,
parity_ui, the behaviour test, the picture compare, the screenshot review, and any install. The control API reference
(claude/control-api-reference.md, control-api-help.json) was regenerated from the checkpoint build (186 calls), because
the unit suite needs it. The
"(not built yet: tour build ...)" tags in the spec stay until that build. Nothing from this build is installed on the PC.

Results:

- Checkpoint tag: `checkpoint-tour-2026-12-23` (local only, nothing pushed) on the mem/tools commit that adds this
  section; `git rev-parse checkpoint-tour-2026-12-23` gives it.
- The ONE build: release, a warm-up at 14:29 (3m52s) and the rebuild after SAVE-WAIT at 14:33-14:35 (2m12s), deployed
  by deploy_batch to E:\RustBuild\act-stage2-deploy (app, res). Nothing installed.
- Every window opened off-screen (postbuild.sh step 2, 14:37): ok 36, warnings 0, failed 0, skipped 13 (Options pages,
  the QML debug server restart, the update check; each with its reason). Evidence: E:\RustBuild\tmp\postbuild-open-windows.
  The first try stopped after 3 s on a script fault (the `commands` reply is an object since FT-OPENIDS), fixed in the script.
- Compile check 11 (14:04-14:15, mem/tools after SAVE-FIX3): fmt reflowed 7 files (committed f96abcca5), the 4 clippy
  lines clean, workspace 5,867 passed, ui 1,529, app 1,605, 0 failed. Re-check 11b (14:33-14:38, after PRIV-FIX3 and
  SAVE-WAIT): fmt clean, os_win and ui clippy clean, ui 1,529 passed; os_win 582 passed and 1 failed under the full
  PC load (sound::tests::interrupt_cancels_the_sound_playing, a timing test; it passed 3 of 3 alone, untouched today).
  The helper box's Windows check on abcc48ee2: 8 non-Qt crates check, clippy and fmt clean; core's tests under Wine
  2,025 passed, 0 failed. Python: the unit suite's 4 failures were the control API reference (regenerated) and the
  safe-save list (zip_write.rs); then the unit suite passed in full at 14:42 (1,593 passed, 0 failed); lint baseline "No new errors" after LINT-FIX (7630f4719: annotations and line lengths in today's new tests). Pre-check 11a on bd29ada65 (13:48-14:03)
  found 7 files to reflow, 1 clippy error (fixed in 38f1ddd40), one golden key (fixed in 16d5c6825); the last
  merge since then is SAVE-FIX3 (4bc44282c, 14:04).

### 11.2 What was built after section 10 (every merge since 12:06)

Wave 2, wording (12:07-12:14, merged 12:14, no cargo):
- W-DOCS, W-UI, W-QML, W-CORE, W-APP, W-HELP: checkboxes are "selected / cleared" and "select / clear" (T21), "the
  profile is running" (T29, T6), in about 330 files and Help; glossary rows and the API rename table (13 S160).
- TRACE-KIND (12:17, merge 12:26): the USER trace line kind "tick" is "select" in core and commands.js.
- HELP-FIX, WRITING-FIX (12:26-12:30): leftover nouns, new Help notes, 19 Help and 9 What's New sentences split.
- MAP-FIX (12:30): the map check's list on 11 pages.

Tests and lint after the wording (12:31-12:43):
- TEST-FIX (12:37): six behaviour pins (Options Logs page, action ids, two goldens). LINT-FIX (12:40): 18 lint lines.
  GOLDEN-FIX (12:42): 14 wording pins. GUARD-CHECK (12:43): the action guard now reads a window's action-list
  entries (60 declared ids had been unseen).

Save Diagnostics:
- SAVE-WORKER (12:49): Save gathers every part on its own worker and checks the very texts it writes; with W-TESTS
  (12:52) and the old test ids (12:54).
- SAVE-FIX (13:08): support.bundle saves through the checked save. SAVE-FIX2 (13:26): a panicking save worker still
  ends the save; support.bundle gathers off the window's thread; two tests made to prove their names.
- SAVE-FIX3 (14:04, merge 4bc44282c): no profile name without The open profile (5 a), quick file list first,
  older copies only for logs, failed listings shown, the unplugged-stick countdown, dead save code deleted.

Words and guards:
- PROSE-A, PROSE-01, WORD-GUARD (12:58-13:05): checkbox prose on all map pages and test_checkbox_words.py.
- WORDS-REST, TICK-KEYS, TICK-KEYS2 (13:26-13:31): installer and plugin words, seen keys "select", Screen Saver and
  the Drivers, Reset Devices and OSC import clicks, the narrowed timer-tick exemption.
- HELP-LINK-GUARD (13:09): test_help_show_links.py (171 links, none broken). ACTION-GUARD2 (13:26) and ACTION-PINS
  (13:39): the pin holds 1080 full ids, nine new checks, guard split by subject.
- MCP-FIX (13:31): gremlin_trace_set sends exactly trace.set's arguments.

Clicks, names, scrolling:
- ROWLOOKUP-FIX (13:22) and ROWLOOKUP-FIX2 (13:37): a window's clicks pass the row's key, never a shown name;
  Screen Saver clicks by key; runOwn catches refusals only; wake rows say "selected".
- NAMES-FIX (13:19): the naming guard sees wrapped squeezes; device_class and history use naming::clean.
- GROW-FIX (13:19) and GROW-FIX2 (13:37): scroll bars with room, the growth guard widened (104 known places held in a
  ratchet), Remove tool tip. LEFTOVERS (13:27): Library Before drop-down, Module Setup and HidHide clicks by key.
  TESTS-GAP (13:27): tst_long_name_cut.qml.

Privacy, logs, doctor:
- PRIV-FIX (13:22): IPv6 and USB instance serials flagged, nine known folders, 8.3 short names scrubbed.
- PRIV-FIX2 (13:48): false alarms removed (device buses only, version words, hex words).
- LOGS-FIX (13:49): rotation never loses a copy, Log Files work off the window's thread, last good settings kept
  after a failed read (question 9). DOCTOR-FIX (13:45): one previous-run marker per live copy, marker failures told,
  crash-dump keep fixes.

Records: MAP-KEEPER 1-4, FINAL-DOCS, LIVING-DOCS, NOTES-FIX, MAP lines for every group above; the tour completeness
check (T1-T29: 25 done, 4 partly at 13:25, none missing) and the gap recount are audits (11.5).

After 14:05: PRIV-FIX3 (14:19): a letters-only compressed IPv6 address is flagged again (the box found PRIV-FIX2 lost
it), version words narrowed. SAVE-WAIT (14:33, answer 12 a): Save waits for the full file list, tool tip "Still finding
files…". MAP-KEEPER4 (14:00): the map lines of the last six agents.

Held back (answer 13 a): the trace fix, branch tour/trace-fix3 (TRACE-FIX3 20a60d5ec + TRACE-FIX4 29e332e65), is NOT in
the checkpoint; it merges first thing after it (11.5).

### 11.3 The Linux helper box "master"

What it is: a Linux PC with a Ryzen 9 9950X3D, reached from Windows as the share \\aibox\z (drive Z:). It was set up at
12:42-12:44 and runs read-only jobs on source archives; it edits nothing in the repo.

What it did today:
- About 30 independent reviews of the tour build's groups and of each fix round, finding 8 blockers that the PC's tests
  had missed: three in test-expectations (a Help link, old API ids in parity tests, a wording pin), the Search click by
  name (rowlookup), a QML test still pinning the old scroll bar (grow-scroll), two in logs (rotation could lose every copy;
  Log Files I/O on the window's thread), and a lost IPv6 catch (priv-fix2). Every finding file is on the share
  (Z:\projects\program-plugins\findings\); the SAVE-WORKER review is kept as claude/audits/2026-12-23-box-save-worker-review.md.
- Three read-only studies at the close-out (user: "a", then "send all of these, a b and c"): the after-checkpoint fix
  plans (claude/plans/2026-12-23-after-checkpoint-fix-plans.md), the growth triage (claude/audits/2026-12-23-growth-triage.md)
  and the BINDING-FLOW code map (claude/plans/2026-12-23-binding-flow-code-map.md).
- A qmllint pass (two QML fixes made: OSC Monitor width, ListAppearancePanel line break) and a second core-test check
  (the rmtree-text test is Windows-only).
- The Windows compile check (live since 13:47, user: "we can do work now"): cargo-xwin 0.25 with clang-cl 21 against the
  real MSVC libraries checks core, os_win, drivers, actions, helper, ctl and the two plugins for x86_64-pc-windows-msvc,
  with clippy and fmt, and runs core's tests under Wine, in about 90 s per archive. The Qt crates (ui, app, Input
  Tester, qt_tools) still build only on the PC.
- A Windows 11 virtual machine (win11-build, 12 processors, 24 GB) on the 90-day evaluation copy: the ISO
  (8,225,329,152 bytes, SHA-256 BC3F2408…0E38, the same on both sides) was copied to Z:\projects\program-plugins\vm\; its
  install is running on the box; the user does the licence step.
- Research on building the program on Linux. host_golden passes on the PC, so its Linux failure is not a Windows bug;
  the portability fixes it found are queued (11.5).

What the user decided (relayed through the helper, 13:36-13:38): question 7 was "1, set it up while we do the virtual
machine, 90 days is plenty for what we are doing. we have more work comming." So: set up the Windows compile check now,
and plan a Windows virtual machine on the box on the 90-day evaluation copy of Windows. The privacy gap fixes stay:
"3a, Yes, keep them all" (D-TOUR-2026-12-23).

How to use it: put a source archive in `Z:\...\src\`; review diffs go in `review\`; the helper writes its results in
`findings\` (one .md per job, e.g. save-worker.md, priv-fix.md, grow-fix.md); it sends a message when each job lands.
Give each job a one-line brief in the lead's box_job.txt form (what to review, which archive, which diff).

### 11.4 The user's answers today, numbered as asked

5. (asked 13:11) State.txt names the open profile's file when The open profile is not selected: "5 a" (spec S254; SF3
   built). SF4 (pictures and .gmap exports unchecked) stays as it is (user 13:10).
6. "6 a": Options > Logs page (spec S248). The user's exact words are in D-TOUR-2026-12-23, not repeated here.
7. (through the helper, 13:36) The Windows compile check now plus a Windows virtual machine on the 90-day copy; the
   privacy fixes kept: "1, set it up while we do the virtual machine, 90 days is plenty ..." and "3a, Yes, keep them all".
8. (13:40) "c": a growth place is fixed when its window is next changed (D-GROWTH-WHEN-TOUCHED; gap GROWTH-RATCHET on
   page 09). The user looks at it again at the checkpoint.
9. (13:51) "a": a log settings read that fails for a moment keeps the last good values (02 S116).
10. (13:57) "a": the checkpoint is what 11.1 says.
11. (14:10) "a", then (14:12) "send all of these, a b and c": the three box studies in 11.3.
12. (14:15) "a": Save Diagnostics' Save waits for the full list (S252, D-TOUR-2026-12-23).
13. (14:21) "a": the trace fix stays out of the checkpoint and merges first after it.

### 11.5 Open for after the checkpoint

The redesign's first full build (claude/plans/2026-12-23-tour-build-followups.md, "Living documents"):
- Flip the "(not built yet: tour build ...)" tags; close the merged gaps (DOCTOR-FALSE-OK, NAMES-DEVICE-HISTORY, the
  "awaiting merge" ones); set the README Gaps column from the recount (139 open against 135 shown; per-page
  differences in claude/audits/2026-12-23-gap-recount.md).
- The window audit, parity_ui, the behaviour test, the picture compare, screenshots; install on the user's word.
- Map lines still owed: SAVE-FIX3, PRIV-FIX3, SAVE-WAIT, and the trace fix when it merges (lists in the follow-ups file).

Fixes (queued; the box's fix plans give each a file:line plan, a failing test and an order in 3 waves of side-by-side
jobs, with 7 questions for the user: claude/plans/2026-12-23-after-checkpoint-fix-plans.md):
- FIRST: merge the trace fix (tour/trace-fix3) with its open items: no writer stop, so every quit after tracing waits
  2 s; Clear Log still waits up to 5 s for the writer on the window thread; until tracing is first on, the Trace tab
  shows empty trace.log numbers (a TRACE-FIX3 regression). TRACE-FIX4 found the old RAW-line fault (an axis's first
  value held near program start) and fixed it there.
- SAVE-FIX4 (the box's save-fix2 review): trace.log also names the profile; five doc comments say save_checked; put the
  bundle's bound back; two tests that must prove their names. Delete write_plan_zip and write_zip_limited (test-only now).
- Doctor "Last run · Last run" double (previous_run.rs:221-222); WindowLogFiles.qml:335 passes a shown name.
- Tester-folder gap TESTER-LOG-FOLDER (screens.rs:161 vs S116); DOCTOR-MARKER-PER-FOLDER.
- Threads: rotate() back-off, check and list workers' panic gap, .gmap exports under the profile lock, Trace tree reads
  on the window thread, a thread per key press in the description box. Glossary words (LiveLogTraceList "not plugged
  in", "The selected file (2 MB) go to", tooltips).
- Portability: actions/src/validity.rs:676 #[path] in tests; drivers/src/lib.rs:38 real_mode_tests cfg; qmllint nits.
- Subject splits: ui backends/diagnostics/tests.rs, core trace/tests.rs, qml/help/tools.js (near the 1,500 limit).
- GROWTH-RATCHET (104 places: 29 real, 75 false hits, the guard printing the wrong line for 29; claude/audits/2026-12-23-growth-triage.md),
  ROWLOOKUP's remaining files, the naming squeeze copies, zip_estimate's 5:1.
- The os_win sound timing test fails under full PC load (interrupt_cancels_the_sound_playing).

Questions and points for the user (at the redesign's first full build):
- The second copy started with Continue keeps no marker, so its crash is not reported next start (DOCTOR-FIX).
- The Save tree total says "About ..." while Save works from the quick list (SAVE-FIX3); "the previous run's copies"
  cannot be told apart (logs rotate by size); -before- copies are never Suggested even after an unclean run.
- The crash-dump cap (logs/crash-dumps, 1-100, default 5) was built though the approval does not name it; two small caps
  GROW-SCROLL added; TRACE-COPIES-OPEN; the Options window title grew 6 characters.
- history/helpers.rs strips braces: moving it onto naming::clean changes what History shows.
- Clear N Logs is grey (picture 7) while S140 says destructive buttons are red; the Input Tester's pointer line is plain
  text; the description box's place; the Log Files tool tips use the shared delay.
- The glossary has no sentence form for "start the profile" (about 12 strings).
- Records: the follow-ups file, claude/audits/2026-12-23-tour-completeness.md, 2026-12-23-gap-recount.md and
  2026-12-23-box-save-worker-review.md.

### 11.6 Next

The BINDING-FLOW redesign (to-do 249, T30): the design is finished in claude/plans/2026-12-23-binding-flow.md with its
13 final screens in claude/plans/2026-12-23-binding-flow-pictures/final/. The helper box's code map
(claude/plans/2026-12-23-binding-flow-code-map.md) lists 11 places where today's code disagrees with the design, for the
design discussion. The user (11:45) wanted this build to finish
as a checkpoint first, then "discuss the new design". After the checkpoint tag: discuss it with the user, then the build
(spec page 16 and pages 01/04/05/06/08/13, glossary rows, Help, the converter's ONE-TIME entry), which is also the full
build that runs the checks 11.1 lists as not done.

## 12. State at 16:05: BINDING-FLOW after the checkpoint

- The trace fix (tour/trace-fix3 with TRACE-FIX4 and TRACE-FIX5) and the sound stop race fix are merged into mem/tools
  after the checkpoint; compile check 12 was green apart from the sound race, now fixed.
- BINDING-FLOW (to-do 249): the 13 pictures are approved ("the images are approved"; the user: the screens are scope,
  variance is fine, better designs welcome); the box's code map's 11 findings are folded into the design as technical
  corrections (design section 12); ten spec drafts and an Opus check are in claude/drafts/2026-12-23-binding-flow/.
- **The spec questions and answers to come back to:** claude/drafts/2026-12-23-binding-flow/QUESTIONS.md. 84 questions
  and 64 proposals (each proposal with what it changes, what it touches, its cost, the lead's pick and reason, the
  user's pick), and the user's FINAL answers (2026-12-23 15:58: "ok, I accept your recommendatins and all of your
  selections."): a) on every question, 8 a (retire Reference), 51 the Before box only when a choice is needed, 37
  proposals taken. Linked from to-do 249, the design, the plans index and claude/README.md.
- Next: write the final spec pages from the drafts and the answers (page 16 and the changes to 01, 04, 05, 06, 08, 09,
  10, 13 and the glossary), check them, show them to the user, then Stage 1 on the user's word. A worktree
  E:\RustBuild\wt\spec-bf (branch spec/binding-flow) is ready for that and holds no changes yet.

## 13. State at 17:25: BINDING-FLOW spec merged, Stage 1 contract running

**Read this first after a compaction.** mem/tools in E:\RustBuild\wt\act-stage2 (local only, never pushed). The
checkpoint tag `checkpoint-tour-2026-12-23` is the fallback.

Done since section 12:
- **The BINDING-FLOW spec is written and merged** (4de35c0c1, from branch spec/binding-flow): new page
  `claude/program-map/16-binding-flow.md` (314 statements: model and engine S1-S53, editor S54-S115, pages and ways in
  S116-S150, Action Library and flows S151-S210, Preview and hints S211-S276, converter S277-S314; every one tagged
  stage 1, 2 or 3 and "not built yet"), and changes to pages 01, 04, 05, 06, 08, 09, 10, 13, 15, the glossary and the
  map README. Checked by an Opus accuracy review (14 blockers, 23 should-fix, 13 nits), two fix rounds, an Opus
  re-check and a final confirm; the last eight one-liners were fixed by the lead; every "16 S<n>" reference resolves.
  Records: `claude/drafts/2026-12-23-binding-flow/` (the ten drafts, CHECK.md, QUESTIONS.md with the user's FINAL
  answers, ACCURACY-REVIEW.md, RECHECK.md, CONFIRM.md).
- **The lead's small decisions in the spec** (recorded in page 16 section 12; the user may overrule): a box nothing
  reaches is kept in History where it was placed (04 S14); the OSC Feedback form opens from the feedback row's own Open
  or double-click / Enter; pane refusals now name a box's settings dialog; a missing Logical Device or OSC target opens
  the Before box, a missing Change Mode target does not (05 S93); one row id `<page>.row.insertItem {row, item}`; Save
  as Flow… in File, Import Flow… on the panel and the window; Duplicate on Edit (Ctrl+D) and the box menu; 01 S66's
  second exception (the Binding Flow Editor greys items, as the Device Mapping Editor does); the library drafter's
  details stand; a Setup control dropped on an empty chart does nothing.
- **The user said "go" (17:18) to Stage 1** (R1-R16, R23: foundation, editor, converter). To-do 249 is OPEN.

Running now (do NOT start it again; a cleared or compacted chat does not stop a workflow, see the memory
cleared-chat-keeps-workflows):
- **Workflow "binding-flow-stage1-contract"**, task w0m7fwtj9, run wf_199ef883-477, started 17:19. Script:
  C:\Users\Stacie\.claude\projects\E--RustBuild-wt-plugins-study\5d59b056-30e8-4cb8-8f95-a2b70ab67a22\workflows\scripts\binding-flow-stage1-contract-wf_199ef883-477.js;
  journal: ...\subagents\workflows\wf_199ef883-477\journal.jsonl. Six Sonnet scouts (reports in
  E:\Claude\claude\s\386170182178\scratchpad\stage1\SCOUT-*.md), then an Opus ARCHITECT writing
  `claude/plans/2026-12-23-binding-flow-stage1-contract.md` (waves, groups with their own files, exact shared types,
  XML names, registry fields, QML properties, action ids, tests, cargo plan, temporary / one-time code plan, merge plan,
  agent count and effort), then an Opus CONTRACT-REVIEW (E:\Claude\claude\s\386170182178\scratchpad\stage1\CONTRACT-REVIEW.md).

Next steps, in order:
1. When the workflow ends: read the contract and the review; fix the review's blockers in the contract (lead edit or
   one Opus fixer); commit the contract and add its line to claude/plans/README.md.
2. Message the user (status line first) with the split table from the contract (Agent | Files | Job | Why parallel)
   and the "Left out" line, then start wave 0 (the action registry and declarations, the profile model's boxes /
   connections / places and format 17, the Undo list type) as workflows, each agent in its own worktree
   E:\RustBuild\wt\bf-<group> on branch bf/<group> from mem/tools; at most 4 cargo users at once (build folders
   E:\RustBuild\j3, j3b, split-rust1, split-rust2); the helper box can compile-check non-Qt crates (cargo xwin) and
   run whole suites in its Windows VM (bundle: Z:\projects\program-plugins\src\mem-tools.bundle; guide: review\vm-suites.md).
3. Merge each finished group with E:\Claude\claude\s\386170182178\scratchpad\merge_branches.sh, compile check after
   merges (fmt + 4 clippy lines; the check scripts run_check_*.sh in the scratchpad), and a box review of each diff.
4. At the end of Stage 1: one build (bash /e/RustBuild/stage2-build.sh), postbuild.sh (window audit, every window,
   parity_ui, behaviour, unit, control API reference, picture compare against the 13 approved pictures: scope, not
   pixels), screenshots to the user, install only on the user's word.

Also done this afternoon: the held trace fix (TRACE-FIX3/4/5) and the sound stop race fix are merged; the after-
checkpoint fix plans (claude/plans/2026-12-23-after-checkpoint-fix-plans.md, 19 jobs, 7 questions for the user) wait;
the helper box's Windows VM builds the whole program (cold 5 m, warm 1.5-2 m) and runs the suites. The user's working
rules for this stretch: keep the box busy, use up to 20 agents when nothing heavy builds, status line with "agents N of
20", real reasons in every recommendation, pictures are scope (variance and better designs welcome), upstream
comparisons are left out for BINDING-FLOW (unique to us).

## 14. State at 20:16: Stage 1 wave 1 written, merging

**Read this first after a compaction.** Two worktrees matter: E:\RustBuild\wt\act-stage2 (branch mem/tools: records,
spec, the after-checkpoint fixes; local only) and E:\RustBuild\wt\bf-stage1 (branch bf/stage1: the Stage 1
integration branch). Lead records for Stage 1: E:\Claude\claude\s\386170182178\scratchpad\stage1\LEAD-CHECK.md
(every lead decision, merge point and merge-time follow-up: read it before any merge), plus the box reports there
(from-box-bf-*.md, BOX-REVIEW-WAVE1.md).

Done since section 13:
- The Stage 1 contract `claude/plans/2026-12-23-binding-flow-stage1-contract.md` (fix round 3, 5f9b230a8); the user
  answered all 21 questions "a" (18 at 19:08, 19-21 at 19:53; in the spec, 2694dfe96 and earlier).
- The 50 after-checkpoint questions (`claude/plans/2026-12-23-after-checkpoint-questions.md`) answered "all a" at
  19:29; their fixes merged into mem/tools (crashes WCT-CRASH/WCT-CRASH2 proven, TRACE-FOLLOW, scroll bar, logs,
  parity); MAP-KEEPER8 (cf54690a1) and TRACE-WORDS (459a6efb3) merged. Gate 46+47 (box) re-running on 717be42f4
  after two lead compile fixes (TraceView Threading).
- Wave 0 merged; checkpoint A green (tag bf-s1-a); UNDO-FIX, FLOWREG-FIX, FORMAT-FIX merged.
- Wave 1 written: 14 PC groups (workflow wf_854f3345-63f, journal has every report) and 4 box groups, each fixed
  after the box's Opus review (readers 3e5daeb6a, health 280642e7e, history 76f3d3001, library 0cc3b1a9e).

Running now (do NOT start again):
- WAVE1-MERGE (Opus), workflow task wpgzc2kxa, run wf_08ad792b-4f9: merges the 18 branches into bf/stage1 (HISTORY
  after CONVERT), adds merge-only lines, FlowGraph::covered_by, the deleted-function callers, plugin_command literals,
  the OT-8 lines. No cargo.
- PC wave 2 prep (6 Sonnet, read only), task w7ypicu17, run wf_3d879621-a5d: files
  E:\Claude\claude\s\386170182178\scratchpad\stage1\prep\<GROUP>.md for EDFRAME, EDCANVAS, FORMS-QML, SHELL,
  ROWS-QML, ROWS-BRIDGE.
- Box: job 48 review of the 14 PC wave 1 branches (findings\review-wave1-pc.md), job 49 wave 2 prep for its 10 groups
  (EDBACK, CONTROLBOX, CONVWIN, FORMS-A, FORMS-B, ROWS-RUST, PAGEBACK, OSC, API, APPREAD; findings\w2prep-<group>.md),
  gate 46+47 on 717be42f4.
- SLOT-CHECK monitor (5 min; re-arm at each 30-min expiry).

Next steps, in order:
1. After WAVE1-MERGE: a compile fixer with cargo (one build folder, E:\RustBuild\j3) on bf/stage1 until core and
   actions compile and their tests pass; fold in job 48's blockers; R-4 (08 S98 in core/profile_model/library_ops.rs)
   to a fixer; then the fixture conversion (`cargo test -p gremlin_core --test convert_fixtures -- --ignored`) and
   FIXTURES; then send bf/stage1 as a bundle for checkpoint B on the box.
2. Wave 2: 16 code groups (box: the 10 above; PC: the 6 above) plus E2E, CARRY, PINS (already on bf/e2e, bf/carry,
   bf/pins); briefs get the prep files and LEAD-CHECK decisions; then checkpoint C (whole workspace compiles).
3. Wave 3 (REMOVE, FIXTURES, GUARDS, MAP), checkpoint D; then one build, every suite, window audit, picture compare
   on a quiet VM.
4. The user's word (19:31): install on their PC after the build (backup the data folder, silent install, wait for the
   setup log), check every function against the spec, list faults, fix, rebuild, repeat.

User rules added this stretch: status updates use the waves as parents with their groups as children (20:09); the box
is not free; lead directs the PC/box split flexibly and keeps a load on the PC; a "yes" to the PC counts for the box's
work too (quote the words when relaying).

## 15. State at 21:25: overnight, wave 2 writing, checkpoint B next

**Read this first after a compaction.** The user went to bed at 21:15 after "all approved as recommended" to Stage 1
questions 1-10 (claude/plans/2026-12-23-binding-flow-stage1-questions.md). Memory overnight-authority-2026-12-23:
take each new question's recommended option (mark "taken as recommended overnight" in the spec and that file's last
section; list them in the morning); feature removal or safety changes still wait; install on the user's PC once the
end-of-stage build passes its suites and the picture compare (backup first, keep the previous installer).

Branches: bf/stage1 (E:\RustBuild\wt\bf-stage1) at 92d2c9243 = wave 0 + wave 1 + fixes from the box (fix-actions,
fix-convert) and the PC (fix-model, fix-readers) + the lead's profile_diff lifetime fix 71faaeb15. bf/fix-engine
(F-ENGINE) still in its apply step: merge it next. scout/b (E:\RustBuild\wt\bf-scout) is THROWAWAY (stubs), never merge.
Lead records: E:\Claude\claude\s\386170182178\scratchpad\stage1\ (LEAD-CHECK.md, WAVE1-PC-BLOCKERS.md, W2-ANSWERS-
OVERNIGHT.md, LATE-WAVE2-ITEMS.md, WAVE2-COMPILE-LIST.md, scout5/FAILURES.md: the 52 core + 15 actions failures left
after the fixture run on the scout copy).

Running (do NOT restart):
- Wave 2 PC: workflow w2ph31hr1 (run wf_a2e5c0d8-f0d): EDFRAME, EDCANVAS, FORMS-QML, SHELL, ROWS-QML, ROWS-BRIDGE, each
  write -> Opus check -> apply, worktrees E:\RustBuild\wt\bf-<group>, branches bf/<group> off 92d2c9243.
- Wave 2 box: 10 groups (EDBACK, API, ROWS-RUST, CONTROLBOX, APPREAD, FORMS-A, FORMS-B, PAGEBACK, CONVWIN, OSC); bundles
  come back as src\from-box-bf-<group>.bundle.
- Wave 2 addendum review (wxbj136jk, run wf_6c373416-4ab): ADD-CHECK, ADD-COMPLETE, then ADD-FIX; send its changes to
  all 16 writers as a follow-up (box: message; PC: an apply agent per group).
- F-ENGINE apply (wh0q2kisb, run wf_c9b2ed2e-49e). MAP-W1 + check (wbgkf5k3q). SPEC-ANSWERS2 + check (way3t94up, on
  spec/answers2 from mem/tools). Box: job 55 triage (findings\scout5-triage.md), 56 hand conversions (bf/fix-fixtures),
  58 PLUG-LIST gate (fx/plug-list c2c2a2875).

Next, in order:
1. Merge bf/fix-engine into bf/stage1; COMPILE round (Opus, cargo j3): core+actions compile and clippy -D warnings
   (warnings listed in WAVE1-PC-BLOCKERS.md), run the fixture conversion for real, merge bf/fix-fixtures, regenerate
   N/app/tests/data/action_ids.txt, then the failing tests by owner (box triage), fixers in parallel (j3b, split-rust1,
   split-rust2), then box checkpoint B (job 60). Job 61 (box): wave 0 fixes round 2 (LEAD-CHECK "Job 57").
2. Merge spec/answers2 and fx/plug-list (after its gate) into mem/tools, then mem/tools into bf/stage1.
3. Wave 2 merges (contract section 9 order + addendum section 5), checkpoint C (whole workspace), wave 3 (REMOVE,
   FIXTURES, GUARDS, MAP; box's W3-ADDENDUM-FINAL.md with L1-L4 all a), checkpoint D.
4. End: one build, every suite, window audit, picture compare; then install overnight (answer 10 a) and the
   check-every-function loop; morning list for the user (overnight decisions; Q7 held: Run keeps its prompt).

## 16. State at 22:30: wave 2 written and reviewed; checkpoint B round 2 running

**Read this first after a compaction** (then section 15 for the overnight rules). The user is asleep (overnight
authority, memory overnight-authority-2026-12-23); question 7 was answered by them at 21:30 (Run just runs).

Lead records (E:\Claude\claude\s\386170182178\scratchpad\stage1\): WAVE1-PC-BLOCKERS.md (every wave 1 decision, Rounds
2-5), W2-SYNC.md (every wave 2 merge item, C cleanup list), MERGE-ONLY-LINES.md (the box's ordered 205-line merge list),
SEAM-B1.md (the page-restore seam), SPEC-PENDING.md (spec edits for the next spec pass), W2-ANSWERS-OVERNIGHT.md, the
reports (PC-W2-REPORTS.md, w2box/*.md, REV-W2-*.md, COMPILE-B-REPORT.md, ...).

Branches (all fetched into act-stage2):
- bf/stage1 (E:\RustBuild\wt\bf-stage1): wave 0+1, the wave 1 fixes, COMPILE-B's round (002901326: clippy clean but
  one rename, 130 fixtures converted, answers regenerated, 19 failures left). MERGE-B2 is merging bf/fx-flow, fx-holds,
  fx-lib, fx-tests, fx-conv into it now (workflow wywbwbj0j, run wf_d66f9778-1f8), then B2-MODEL and B2-FIXTURES.
- bf/fx-engine3 (FX-ENGINE3, workflow wgm3ko5md): one rate-window deadline, nested Wait rounds, reset_point; merge after.
- bf/w2-core 6703d0f87: W2-CORE synced to the final addendum plus PagePart.device; merges FIRST at the wave 2 merge.
- Box wave 2 heads (all review-fixed): osc 179c6dfae, appread a41820ce4, controlbox a14c11fcb, forms-a 529307ffb,
  forms-b f4cf7a98b, convwin 798e47c2d, api dfef71619, edback bc0b9baf6, rows-rust 9b2bad314, pageback bb61489f2.
- PC wave 2: bf/edframe, edcanvas, forms-qml, shell, rows-qml, rows-bridge, now in their SYNC pass (workflow w507r07uq);
  test groups bf/e2e, bf/carry, bf/pins (written earlier).
- mem/tools: records, spec answers merged (85084600b), plug fix merged (5bf2ead12), the wave 2 addendum committed (1e4d077f2).

Next, in order:
1. When checkpoint B round 2 ends: merge B2-MODEL, B2-FIXTURES and FX-ENGINE3 into bf/stage1; core+actions clippy and
   tests clean = checkpoint B; bundle bf/stage1 to the box (src\bf-stage1.bundle) for its run 6 and job 61 (wave 0 fixes
   round 2, LEAD-CHECK "Job 57"); the box gates checkpoint B.
2. The wave 2 merge into bf/stage1: W2-CORE first, then contract section 9's batches with MERGE-ONLY-LINES.md and W2-SYNC.md;
   then the C cleanup fixer (W2-SYNC "C cleanup" items 1-10); checkpoint C = the whole workspace compiles (VM).
3. A spec pass (SPEC-PENDING.md) and a MAP pass (bf/map-w1 + CHECK-MAP-W1.md + every report's map lines).
4. Wave 3 (W3-ADDENDUM-FINAL.md, L1-L4 a), checkpoint D, the end-of-stage build, suites, picture compare; then the
   overnight install (answer 10 a) and the check-every-function loop; the morning list in the questions file.

## 17. State at 23:45: checkpoint B met; the box merges wave 2

**Read this first after a compaction** (then 16 and 15). Checkpoint B is met on bf/stage1 d8b5b1119 (local tag bf-s1-b):
core lib 2351/0, core integration 9/0, actions lib 433/0, actions integration 59/0, clippy/fmt/guards clean
(B-FINAL-REPORT.md). CHECK-B-FINAL (workflow w6evbccu1) may still report; a follow-up goes on top and to the box before
its batch 8.

The BOX now does (plan change 22:32, LEAD-CHECK.md): job 70 = the checkpoint B gate on Windows; job 61 = the wave 0 fixes
round 2 (review\JOB61.md) on bf/job61; job 69 = the REAL wave 2 merge on bf/stage1-c (W2-CORE first, job 61 before batch
8, batches 8-12 in contract section 9's order with merge-only-lines.md (192 lines) and W2-SYNC.md), then the C cleanup
(W2-SYNC items 1-17 and 23), checkpoint C (whole workspace + both Qt lines, clippy, every test, the QML runner, the U1 a
regenerations), then job 65 (server.py split), then batch 13 (wave 3: REMOVE, the items 18-22 fixer, FIXTURES, GUARDS,
map-w1) on the lead's go. It returns ONLY src\from-box-bf-stage1-c.bundle + findings\stage1-c-report.md.

All bundles sent: the 10 box groups, the PC's 6 (from-pc-bf-*), E2E/CARRY/PINS, W2-CORE (6703d0f87), the wave 3 branches
(remove 4e8f4f4b0, guards 1770fc622, fixtures f2a3e42a2) and map-w1 (da2e2280d).

On the PC: MAP-W2 (workflow w74qhlfip) writes the wave 2 + early wave 3 map lines on bf/map-w2 (off bf/map-w1).
mem/tools holds the records and the spec (overnight decisions in the spec, 0e4e65a5f); mem/tools must be merged into
bf/stage1-c when it comes back (the spec pass lives on mem/tools only).

Next: fetch from-box-bf-stage1-c.bundle; check its report; merge mem/tools into it; the end-of-stage build (one build,
every suite, window audit, picture compare against claude/plans PICTURE-CHECKLIST.md in the scratch); then the overnight
install (backup the data folder, keep the previous installer, silent install, wait for the setup log) and the
check-every-function loop; the morning list (claude/plans/2026-12-23-binding-flow-stage1-questions.md, its last section).

## 18. State at 01:27 (2026-12-24): wave 2 merged on the box; the C cleanup running

**Read this first after a compaction** (then 17, 16, 15). The box (job 69) merged ALL wave 2 batches 8-12 into
bf/stage1-c (3c6f96331, then cleanup commits to c59f037c9+): the whole workspace compiles (ui qt_base, app qt, the
no-features build, non-Qt), action_guard green (53/0). The C cleanup runs as five box fixers F1-F5 (LEAD-CHECK.md last
lines: F1 NoteEdit/EditNoted removed, gate on a real change; F2 to_json + one axis setter; F3 the fake Recycle Bin
(13 S189, test.recycle_bin); F4 one settings-have-edits fact owned by core ProfileModel, hub topic from the Lent drop,
one Qt signal on ControlLayoutModel; F5 window key, comparator picker, What's New intro, then ModeShown on F4).
The box's merge order: F3, F1, F2, F4, F5, F5b, job61-follow (with the caller mapping), item 14, the C regenerations
(throwaway capture patches recorded under claude/audits/2026-12-23-binding-flow-stage1/), item 4 renames, git am of
src\mem-tools-57da65ac7.patch, then checkpoint C.

On the PC: bf/job61-follow (ids canonical on every way in through flow::xml::for_each_id; add_inputs(.., shared) ->
AddedInputs; Device Pack apply on the one id list, module file written last) is on its LAST round (5); bundle it as
src\from-pc-bf-job61-follow.bundle with round 5's caller mapping table. bf/edcanvas 2642cdc6c (noAction) sent.
bf/map-w2 4ec61b969 holds the wave 2 map; the PC merges it into the box's result (11 hunks: stage1's tag repoints win,
except the S33 tag) with the map pass: SPEC-PENDING.md's map items (S109 test tags, test.recycle_bin on 13 sections 2/4,
README counts, gap lines).
mem/tools: spec pass 4 merged (2976b6b69: 04 S109, 13 S189, 05 S21/S24/S155, 13 S58(4), 15 S9), the morning list
(questions file, last sections) holds every overnight decision. Check fixtures in E:/RustBuild/tmp/check-stage1/; the check
plan in the scratch stage1/CHECK-EVERY-FUNCTION.md; the runbook stage1/STAGE1-END-RUNBOOK.md (backup script
E:/RustBuild/stage1-backup.ps1; previous installer kept in E:/RustBuild/backup/installers; first start: Not Now).

## 19. State at 03:43 (2026-12-24): box finishing C; PC picture fixes round 2

**Read this first after a compaction** (then 18, 17). The box's bf/stage1-c holds wave 2 + the C cleanup F1-F5, F5b,
job61-follow, bf/docs-end (all of mem/tools + the map, merged into the box tree), D1, D2, the mode-names patch, item 14;
still to come there: the CARRY patches (scratch stage1/carry-fix/, shared in src\carry-fix\), D1's page gate, the D1 proof of
the last Undo step (pre-decided rule, LEAD-CHECK), the C regenerations, item 4 renames, then checkpoint C runs.
The box's base for PC work: box/stage1-c-pf-base = a022898f3.
PC: the TRIAL build (stage1-trial-deploy) + trial picture compare found 19 UI faults + 1 safety item (PICCMP-S1-TRIAL.md,
PICCMP-S1-REVIEW.md). Round 1 (pf/text, pf/lib, pf/conv, pf/view) merged as pf/all 8f1f92f87 (E:/RustBuild/wt/pf-all);
round 2 (pf2/cc, pf2/lights, pf2/graph, pf2/lc; PF2-BRIEF.md) running (workflow wig940tki). Then: merge round 2 into
pf/all, bundle pf/all for the box (after its C regenerations; the 5 ROWS-RUST goldens then regenerated by trim script),
rebuild the trial (stage1-trial-build.sh, with the box's final tree) and re-run the picture compare (test_piccmp_stage1.py,
prepared for the re-run by PICCMP-PREP).
mem/tools: spec passes 4 and 5 merged (9bb5b7ae7); the morning list holds every overnight decision and the waiting
questions (one SAFETY question waits for the user: refuse a typed zip outside the test home in test mode).

## 20. State at 05:07 (2026-12-24): the user is awake and answering; PF rounds nearly done; the box finishing C

**Read this first after a compaction** (then 19, 18). The user woke and has been answering: every overnight decision, the 25 later
ones, the six after-Stage-1 ideas, the zip refusal in test copies, the stop words, the fast-axis label, the Change Mode targets on a
mode delete and keeping unreadable boxes: all recorded on mem/tools (questions file's last sections; spec tagged with the user's
words). OPEN with the user right now: (1) a Change Mode left with no target after a mode delete: "unfinished" drops it on SAVE, so the
lead recommends (b) keep it, warn, and list it in Health (the box held that part); (2) dry-run the conversion on a COPY of the user's
real profiles on the PC after trial build 2 (recommended yes). The user also delegated the work-flow study's choices to the lead.

PC branches (E:/RustBuild/wt/...): pf/trial2 69f6115b1+ = the box's green 103e3724c + every PF round merged so far (pf/all, pf2/*,
pf3/*, pf4/axis, pf4/walk, pf2/zipfence, bf/c-d1); still to merge into it: pf5/fixes (run.rs value_out, hat words, Wait round light,
gate drop-area), pf4/words (the stop words), pf6/owndev (pressed stick's name), pf4/startorder (the Add Action Menu wipe fix, round 2
running), pf6/texts (Help + glossary text). Then: compile check, trial build 2 (/e/RustBuild/stage1-trial2-build.sh +
scratch postbuild-s1-trial2.sh), the picture compare re-run (scratch pictures/test_piccmp_stage1.py, prepared), and the bundle of
pf/trial2 for the box after its C regenerations. docs/base = pf/trial2 + mem/tools merged (DOCS-RESOLVE), then spec/pass6 and
map/final (workflow wuc4gc0nv). after/* branches (to-do 251-256, NOT merged until after Stage 1). Audits: HELP-AUDIT, GLOSSARY-AUDIT,
WHATSNEW-DRAFT in the scratch stage1/; the glossary rows go to the user as a proposal file. Work-flow study: scratch workflow-study/.

The box (Master (fresh 10)): C chain = merges done to 29b0aca2b+ (splits, D1, D2, D3, mode-names, orphan-box, job 65), the ui/app
regenerations running (after D1's shared test init), then SF7 (the Undo reasons in Style.qml), PF bundle, ROWS goldens, item 4
renames, control-API refresh, checkpoint C. Box fixers: G1 (action.list enabled, F7b run-state redraw), G2 (ControlTree.qml:613),
G3 (Wait help, version 18 message), D5 (F4 Undo after API set), job 61 writer (P1 Undo rules done; Change Mode targets on delete,
core part only until the user answers), D3 helper (keep unreadable boxes). Studies: S2-PLAN + Stage 2 contracts, Q1 suites on
deploy-c, Q2 speed and memory vs 2.0.7, Q3 damaged files. P4 batch 13 trial merge.
Then: checkpoint C on the box; batch 13 (wave 3) and checkpoint D; the final build, suites, picture compare; the install (backup,
Not Now) and the check-every-function loop (scratch stage1/CHECK-EVERY-FUNCTION.md); the after-install list (Windows Update back on
in the build VM).

## 21. State at 05:31 (2026-12-24): trial build 2 built and window-checked; picture compare, dry-run fixes and docs merge running

**Read this first after a compaction** (then 20, 19). The user is awake and answering. Nothing is installed yet; no push, no release,
no version bump. Rules in force: the overnight authority (memory overnight-authority-2026-12-23) plus the user's "your decision" on the
work-flow study. Ask the user only for questions that need them, each with a recommendation (a) first).

### The user's answers since section 20 (all recorded on mem/tools with their tags)
- 04 S46: a mode delete takes the mode out of Change Mode targets (0ad6d2bc8); a Change Mode left with NO target is KEPT, saved with
  its connections, shows its warning and is listed in Health, NOT unfinished (f23cd1f6f, "approved as you recommended").
- 16 S5: a box of a known kind whose settings can't be read is kept as written, not run, marked, listed in Health; every save keeps it.
- Yes to a conversion dry run on a COPY of the user's data folder after trial build 2.
- Work-flow study: the user delegated it ("this is your decison"); items 3 (an early trial build, try once in Stage 2) and 11 (map
  fragments) approved as recommended. Decisions: claude/audits/2026-12-24-workflow-study/DECISIONS.md.
- "set up the queue filler" (done, see below).

### The lead's calls since section 20 (each follows a rule in force; for the user's next list: scratch stage1/SPEC-PENDING.md)
- Box P1 Undo rules: shape (a) flips (the delete changed the box); shape (b) uses the approved "a box nothing holds after the play
  goes"; the API journal and the Applier's Undo use the same owner (play_journal_change); rollbacks stay play_change (13 S70 note).
- D3b (unreadable boxes): texts "Box settings can't be read" / "This box's settings can't be read, so the profile doesn't run it." /
  "Open the box's settings and set them again, or remove the box."; counts in the red Health number; the named reason after Stage 1
  (to-do 257).
- D5: Undo keeps a step it can't play ("That change couldn't be put back."), 05 S39 in force, both lists.
- F8 dropped: the plain "made by a newer version" words stay (D-GG4-PLAIN-FILE-ERRORS + 04 2026-12-21 q13a win over 04 S25's sentence;
  S25 to be aligned). Zoom to Selection follows the F1 enabled rule.
- Regeneration calls: 1-4 taken; C and D(i) only if the kinds keep a memory (16 S307 vs S309); D(ii) (a dropped input), D(iii) and B
  to the D7 diagnoser; A to a FORMS-A fixer; E regenerate snapshots in today's layout. Item A: C1 is a real fault (an editor on a
  filled container says it's empty) -> fixer; C2 take (contract line 632, 05 S62); C3 put the writes back if setButtonCount exists.
- 06 S13 / 01 S195 aligned with 04 S49 ("The profile is running.", the decision wins), to be shown to the user.
- Q2 speed baseline: deploy-967 now, the 2.0.7 release build only after checkpoint C.

### PC branches (E:/RustBuild/wt/...)
- pf/trial2 81274781b = box 103e3724c + every PF round 1-6 (pf/all, pf2/*, pf3/*, pf4/axis, walk, words, startorder, pf5/fixes,
  pf6/owndev) + fb6bb1060. Trial build 2 = E:/RustBuild/stage1-trial2-deploy (05:24), window audit + open-every-window PASS (37 ok).
- pf6/texts (TEXT-FIX rounds 1-3; round 3 running): the Help + glossary text fixes; merged at the final merge.
- docs: docs/base 69282b4b3 (trial 2 + mem/tools resolved); spec/pass6 7286dee3f; map/final 2dc85d268; DOCS-MERGE (running) merges
  map/final + mem/tools into spec/pass6 and writes the SPEC-PENDING items after 05:00.
- tools/map-frag (E:/RustBuild/wt/map-frag): tools/apply_map_fragments.py, tools/count_s_q.py, fragments/README.md; round 2 running.
  When it lands: edit .claude/CLAUDE.md rule 6 (and AGENTS.md if it has the rule) to "each agent writes its entries as a fragment
  file on its branch; one map owner applies them with tools/apply_map_fragments.py after the merge" (user-approved item 11).
- after/* side branches (to-do 251-256): NOT merged until after Stage 1.
- Scratch tools: E:/RustBuild/stage1-dryrun*.ps1/py (DRYRUN-FIX running, then a safety re-check; then the real dry run on a copy).

### The box (Master (fresh 10))
C chain on 791335f97+ (regenerations being reviewed; P1 99a01cb24, D3 170b5d46c, mode-delete 545844b7a + 791335f97, API orphan
96dcbbfb3); fixers G1 (F1 + Distribute + F7b = D6 Pause/Resume redraw), G2, G3 (F3 taken, F8 dropped), D5 (keep unplayable steps),
D3b, D7 (converter copies/drops), GA (item A), FIXTURES (E); then checkpoint C, batch 13 (trial merge clean: P4), checkpoint D.
Studies: Q1 suites on deploy-c, Q2 speed/memory, Q3 damaged files; Stage 2 contracts A and G done, B, D, F running, C, E next
(their questions wait for Stage 2 planning: claude/plans/2026-12-24-binding-flow-stage2-plan-study.md).

### Working method added tonight (also in memory)
- Work-flow speed-ups adopted (memory workflow-speedups-adopted): brief template (callers, crates, "every X" inventory, real-path
  test), trace scouts before a fault batch, spec check at brief time, writer checklist, overlay check, fix a red base first, separate
  target folders for old-code proofs, re-measured times in timings.md.
- Queue filler (memory queue-filler): scratch READY-QUEUE.md (approved work only; "- [~] STARTED" when started), queue_watch.py
  Monitor (QUEUE LOW at <=2 open), queue_filler.js (Sonnet, proposals to READY-QUEUE-PROPOSED.md, the lead checks each line).
  Give its note the box's assigned list (run 1 proposed work already sent to the box).
- Monitors to re-arm after a compaction: slot_check.py (SLOT-CHECK, prints the queue under 10 agents), queue_watch.py, the load
  guard (cargo builds > 4, clippy's child not counted, or < 8 GB free). The status window (scratch status_window.ps1, side
  monitor) saves E:/RustBuild/tmp/pc-status-samples.csv every 30 s.

### Next
1. As each running piece reports: merge pf6/texts and the docs branches; apply the map-fragment tool and edit CLAUDE.md rule 6.
2. Picture compare result (PICCMP-S2): fix any still-open fault through a PF round.
3. The real dry run on a COPY of the user's data folder (after DRYRUN-FIX's re-check passes): report the compare to the user.
4. Checkpoint C on the box, then the final merge (box stage1-c + PF rounds + texts + docs), the final build, every suite, the picture
   compare, the installer; then the install on the user's PC (backup with E:/RustBuild/stage1-backup.ps1, keep the previous installer,
   Not Now at the first start, wait for the setup log) and the check-every-function loop (scratch stage1/CHECK-EVERY-FUNCTION.md);
   then turn Windows Update back on in the box's build VM.

### Added 05:38: the user's answers on more approved work ("all approved as recommended")
1. The overnight rule stays in force for the rest of Stage 1, daytime too: take the recommended option, mark it, and bring a batch
   list about every 2 hours (feature removal and safety still wait).
2. Read-only scouts and checks that serve approved work start without asking.
3. Stage 2 is written on side branches now and merged only after Stage 1 is installed and checked. First comes ONE question list
   (S2-QUESTIONS workflow, claude/plans/2026-12-24-binding-flow-stage2-questions.md; the box adds "## QUESTIONS" to each contract),
   then group A once its contract is checked.
4. Questions come in batches, hourly or at 5; blockers at once.
5. 16 S317: every dropped input is listed, a nameless one by its control (4b2ac414e; the box's D7 commits the patch).
The map-fragment tool is merged (2fc41988f) and CLAUDE.md rule 6 and AGENTS.md now say agents write fragments.

## 22. State at 07:18 (2026-12-24): Stage 1 fix rounds finishing; trial builds 3 and 4 built; Stage 2 being written; the PC kept full

**Read this first after a compaction** (then 21, 20). No question is open with the user. Nothing installed, no push, no release,
no version bump. Rules in force: the overnight rule extended to the rest of Stage 1 (take the recommended option, mark it, batch list
about every 2 hours; feature removal and safety still wait); scouts and checks that serve approved work start without asking;
questions in batches (hourly or at 5; blockers at once).

### The user's answers since section 21 (all recorded on mem/tools)
- 05:47: quick tap keeps the press's lights (16 S107/S112; reason proven by TAPLIGHT: a Smart Toggle's press sends, its release
  stops, so the release replaced the output's lights) - CONFIRMED 06:18 "approve 1a"; program.exit waits for a conversion even with
  discard (13 S61); the shared save flushes before its swap (01 S242).
- 06:00 set: overnight rule extended; scouts for approved work; Stage 2 written on side branches; questions in batches; 16 S317 lists
  every dropped input.
- 06:03: a value changer inside a Condition converts to connections (16 S314) - the dry run on a COPY of the user's data had refused
  their "test profile Gremlin Platforms.xml" (Normal/Precision Axis Sensitivity in a Condition); trial build 3's dry run: it CONVERTS.
- 06:40: ALL 56 Stage 2 questions as recommended (record claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md).
- 07:1x: the 07:05 batch (claude/plans/2026-12-24-batch-list-0705.md) approved: the Stage 2 words table with all 12 alternatives
  (claude/plans/2026-12-24-binding-flow-stage2-words-table.md); 16 S317's line "Button 3 in mode Default wasn't carried over, because
  none of its actions led anywhere."; the lead's 16 calls since 05:00 confirmed.
- PC load (06:53-07:16): "keep the heavy build work going ... it needs to stay steady"; the build limit is DYNAMIC, not 4; memory may
  go to 8 GB unless spiking; judge CPU on a short window (builds last minutes). See memory keep-heavy-builds-steady, pc-load-limits,
  cpu-measure-averaged.

### PC branches (E:/RustBuild/wt/...)
- pf/trial2 cebc16fc2 = box 103e3724c + PF rounds 1-7 + texts + Q1 fixes + pf8/tray + pf8/convert f51f3e37e + pf7/q1-save + pf8/boxadd.
  Trial build 3 = E:/RustBuild/stage1-trial3-deploy (d2e62afd7): windows 37 ok; dry run on the copy: both profiles convert.
  Trial build 4 = E:/RustBuild/stage1-trial4-deploy (cebc16fc2), its window checks queued (they abort while test copies run).
- Still in rounds (merge each into pf/trial2 when its check passes): pf8/convert (CONVERT-CHAIN-2: Tempo/Double Tap/hang fixes),
  pf8/taplight (QUICKTAP-3), pf8/rowsperf (ROWS-PERF-2: 500-binding page 778 -> 533 ms), pf8/apisave (API-SAVE: the API's save no
  longer drops unfinished boxes silently), pf8/xthread (XTHREAD: every off-Qt-thread API call audited), pf8/f8 (F8-ENC on the box's
  shared sentence aa55c1796; then the W3 display parts and the 'old layout' version check), pf8/boxadd done.
- Docs: spec/stage2-answers (E:/RustBuild/wt/spec-s2) 00d56acb4 + SPEC-S2-FIX; spec/pass6 + docs merges; map fragments on every
  branch (claude/program-map/fragments/, tools/apply_map_fragments.py, CLAUDE.md rule 6).
- after/* (six, to-dos 251-256): built on the box (core/actions), Qt parts by AFTER-QT; NOT merged until after Stage 1.
- Running on the PC (workflows): RUST-SUITES-T3 + PY-SUITES-T3 + DRYRUN-FIX-4 (pc-fill-0653), AFTER-QT + PICCMP-T3 (heavy-fill-0659),
  the lead's compile check of cebc16fc2 in j3 (bcrlmf5vq), the rounds above, SPEC-S2-FIX.

### The box (Master (fresh 10))
C chain on bf/stage1-c b086d8124 (+ PF merged) with SF7, G1-G4, D3b, D5, D7, D8, GA, GE, GH, GI, Undo round 2 (5 patches),
H9 (+ second commit), cline-wording; post-C batch 1: W1 (3f9ac96f4), W2 (8e44f0bbd), W3 (Q3b items, running); job e: checking the
PC's pf/trial2-b bundle (cebc16fc2) in Wine + VM, then merging it into stage1-c. Stage 2 (side branches, merged only after Stage 1
is installed): STORE done (s2/a-store 03fc73022), LIBHOST in the VM, C-CUT, D-CORE, D-PLAN, B1 LIBCORE running; Stage 3 F/G
briefs; reviews: the one-piece review of W1/W2/W3/H9/pf7/q1-save; damaged-file round 3 (merge onto a device, OSC, Logical Device,
History restore); the page-golden checker. The VM is managed dynamically (add a builder under a 75% 3-min average, step back over 95%).

### Monitors to re-arm after a compaction
- slot_check.py (SLOT-CHECK, prints the ready queue under 10 agents);
- queue_watch.py (QUEUE LOW when <=2 startable items and <10 agents);
- util_monitor.sh (PC UTILISATION: CPU averaged over every full minute, judged on 2 minutes; dynamic limit in
  E:/RustBuild/tmp/build-limit.txt, start 4, max 8; raise under 75% with 14 GB+ free, lower over 95% / under 8 GB / memory
  falling fast; log E:/RustBuild/tmp/pc-utilisation.csv). The old fixed-4 load guard is RETIRED.
- the status window (scratch status_window.ps1 on the side monitor; restart it if closed).

### Next
1. Merge each pf8 branch as its check passes; compile check; trial build 5; the final dry run on the copy; the picture compare.
2. The box's C chain lands (checkpoint C), then the final merge (box stage1-c + PF/pf8 rounds + docs + mem/tools), the final build,
   every suite, the picture compare, the control API reference refresh, the installer.
3. The install on the user's PC (backup, Not Now at the first start, wait for the setup log), then the check-every-function loop
   (scratch stage1/CHECK-EVERY-FUNCTION.md); then Windows Update back on in the box's VM.
4. Batch lists to the user about every 2 hours (scratch stage1/SPEC-PENDING.md holds the items).
- (07:20 addendum) spec/stage2-answers is at 15d909410; its recheck found my Before-box-id call wrong: revert 13 S177 to question 28 a) (the editor's own four new ids flowEditor.before.*), and mark the now-approved words table's words as approved (scratch SPEC-PENDING.md 07:2x line, READY-QUEUE "DOCS (now)").

## 23. State at about 10:45 (2026-12-24): Stage 1 merging checkpoint C for trial build 7; Stage 2 written on side branches; the living documents brought up to date

This section is the newest. Read it first, then 22 and 21. Times are Central. Facts not checked again here are labelled.

### Stage 1 (the Binding Flow Editor's first stage)
- Branch pf/trial2 is the Stage 1 line. Since midnight it has taken 119 first-parent commits, mostly "Merge pfN/xxx into trial 2" for the PF rounds (pf2 to pf8). The last one at 10:24 is 03550c8ff (pf8/filesizes: two test files split by subject, pure moves).
- What landed this morning, in plain terms: the converter rounds (a value changer inside a Condition, Tempo and Double Tap lists, a Chain whose step changes the value is refused and named; the converter is now frozen by the user's word at 07:45), the live view's words and scrolling (LIVEFIX), one snapshot and one ask per Device Bindings build (ROWS-PERF), the API save rule (every API, gremlin-ctl and MCP way to write the profile asks first through one api_save), the tray crash fix (a second thread read the tray's RefCell; every tray-lock wait is bounded), the quick tap keeping its lights, the Help and What's New draft following the writing guide, the Setup filter reading "No actions", and the file-size splits.
- Checkpoint C (the box's bf/stage1-c chain) is being merged into pf/trial2 now, for trial build 7. The box's merges into bf/stage1-c reached forms, controlbox, edback, edframe, edcanvas, appread and api (job 69).
- What follows, in order: the merge settles; compile check (clippy and fmt); trial build 7; the final dry run on a test copy; the picture compare against the approved pictures; every suite; the control API reference refresh; the installer. Then the install on the user's PC (backup first, Not Now at the first start, wait for the setup log). Then the check-every-function loop (scratch stage1/CHECK-EVERY-FUNCTION.md): check, list, fix, rebuild, repeat. Nothing is installed or pushed without the user's word.

### Stage 2 (written on side branches, merged only after Stage 1 is installed and checked)
- All 56 Stage 2 questions were answered "as recommended" (claude/plans/2026-12-24-binding-flow-stage2-questions-answered.md; the list is 2026-12-24-binding-flow-stage2-questions.md).
- PC side branches (local, in the main repo): s2/b-libways (694b8d80e) and s2/b-libpanel (17ca54205) for the Action Library; s2/c-ui (9486fd14b); s2/pc-qt-trial (c2e39693d); the in-place editing set s2/edit-values, s2/edit-rules, s2/edit-qml, s2/edit-shared-ui, s2/edit-e2e; the central-box and gates set s2/gates-chart, s2/gates-qml, s2/gates-e2e. GATES-LAYOUT is on s2/gates-layout (9bc4d1ec2, not a local branch here; its known gap is DF-84). Branch tips move; read git for the current ones.
- The helper box (remote box-s2v3) holds s2/core-stack-v3 at 958b15e2e (merge of s2/d-edit: insert an Action Library flow from the editor, the Before you insert box). A v3b is still to come from the box.
- The plans: the two contracts (claude/plans/2026-12-24-binding-flow-edit-on-chart-contract.md and ...-central-gates-contract.md), the mock-ups (claude/plans/2026-12-24-edit-on-screen-mockups/), and the central-box ideas the user parked (audits/2026-12-24-central-box-more-places.md, to-do 260). Live axis values on lines are "not now" (to-do 261).
- Nothing in Stage 2 is merged into pf/trial2.

### The user's answers today
The records are claude/plans/2026-12-24-questions-0745.md, -0805.md, -0825.md, -0855-editing.md, -0926-central-gate-box.md and -1022-editing-gates-flows.md. In short: edit values right on the chart (proposal C), the central box for shared gates, the starter flows picked at 10:22. The deferred-fixes list (DF-1 to DF-84, to-do 262) and the words round (W1-W92, to-do 263, waits for the user's answer) are the two lists of what is still open; both are linked from claude/README.md and claude/plans/README.md.

### The user's process rules (memory)
- lean-rounds-and-briefs: short rounds and lean briefs.
- quote-approval-in-briefs: every brief quotes the user's approval it relies on.
- Earlier standing rules still hold: no push or CI until the user says, no install without the user's word, agents without cargo, dynamic build limit, side monitor for windows.

### Monitors and notes (all in E:/Claude/claude/s/386170182178/scratchpad)
- slot_check.py (the 5-minute slot check), queue_watch.py (fires at 2 or fewer open READY-QUEUE items; the queue file is READY-QUEUE.md, with READY-QUEUE-PROPOSED.md for proposals) and util_monitor.sh (CPU and memory; sets E:/RustBuild/tmp/build-limit.txt). Re-arm them in a new session; they stop with the old one.
- Notes: stage1/LEAD-CHECK.md (the lead's checks) and stage1/SPEC-PENDING.md (items for the next batch list to the user).

### For the next lead session
- Do not restart, stop or replace any running workflow or agent. A cleared chat keeps its workflows running; read their journal files instead (agent transcript times lag by minutes).
- Do not start a study or agent run on your own; announcing is not asking.
- Keep the user's PC data folder (C:/Users/Stacie/Gremlin Platforms) untouched; use test copies on E:.

## 24. SWAP HAND-OVER, written 11:22 (2026-12-24), updated at the swap: READ THIS FIRST in the fresh lead session

The user swaps BOTH lead sessions (this PC's and the box's) at the same time, with no work running (memory lean-rounds-and-briefs, rule 4). The box's own hand-over: Z:\projects\program-plugins\findings\handover-2026-12-24-1200-the-box.md. Never restart a job the old session started; read its journal (C:/Users/Stacie/.claude/projects/E--RustBuild-wt-plugins-study/5d59b056-30e8-4cb8-8f95-a2b70ab67a22/subagents/workflows/<run>/journal.jsonl).

**The box may swap first** (the user, ~11:25: "if the box finishes and goes idle before you, I will swap the box and let you know"). Its fresh lead session may have a new bridge address: find it with ListAgents (the old one was bridge:session_019nw5XxqcR8PZr2AnBrGLnd, "Master (fresh 10)"), and never send work to the old address. The box's new session reads findings\handover-2026-12-24-1200-the-box.md and the j69 merger's /var/tmp/aibox-scratch/master/j69/work/HANDOVER.md.

**The box (11:40):** batch 13 is finishing (head 9e74276c8; its first bundle, sha256 3f50c147..., has the merges and 3 test-only fixes but is not fully tested): the full unit and cargo workspace tests, a deploy to D:\deploy-b13 with parity and behaviour, test_share_devices test_8 (stalled twice alone) and the help-text rows (no time estimate: the box reports when it is done). The user asked the box to hand over to a fresh session named "The box"; the box sends its session id when done. Use that session from then on.

**Swap order (the user, ~11:47):** "the box will not swap until batch 13 is done. so dont ask it to if you swap before it does." The PC may swap first. If so, never ask the box to swap or hurry; it swaps itself after batch 13 and sends the id of its fresh session, "The box". Until then, keep talking to the current box session. The user (~11:50): "after you swap continue with your build and process until the box joins you." The PC's plan needs nothing from batch 13: the install and check loop run on trial 7 (which has no batch 13), and the Stage 2 batch is on the box's core stack. Batch 13 (the old tree editor's removal, the old-layout fixtures, the guards) merges into pf/trial2 when the box sends its final bundle, before the next trial build if it is ready by then.

**First job in the fresh session: the Stage 1 install on the user's PC, then the check-every-function loop.** The user's word (2026-12-23): "after the build, I want you to install it on my pc and do a full check on each function ... make a list and fix the issues. then repeat."
- What is installed: trial build 7, pf/trial2 fd95f1665 (all Stage 1 fixes plus the box's checkpoint C, 844d3b43b) and T7-CHECKS' control API reference refresh commit (if it made one). Deploy: E:/RustBuild/stage1-trial7-deploy. Installer (built 11:15, NOT installed): E:/RustBuild/installers/trial7/Gremlin-Platforms-R2-2.0.7-Setup-trial7-fd95f1665.exe (sha256 a339292379dbe834...; a copy is in E:/RustBuild/wt/pf-trial2/dist/). The previous installer is kept: E:/RustBuild/backup/installers/Gremlin-Platforms-R2-2.0.7-Setup-act-stage2-2026-12-23.exe. Version stays 2.0.7; no push, no release, no version bump.
- The steps: claude/plans/2026-12-24-stage1-end-runbook.md, section 6 (backup with E:/RustBuild/stage1-backup.ps1; keep the previous installer; close the user's copy with gremlin-ctl program exit save and wait for gremlin_platforms.exe AND the Device Helper to end; Start-Process -Wait Setup.exe /SILENT /LOG=...; wait for "Installation process succeeded"; start with explorer.exe on E:/RustBuild/tmp/gremlin-start-min.lnk, never from a Claude shell; Not Now at the first start; windows off the main OLED screen). Tell the user before it starts.
- The check plan: claude/plans/2026-12-24-stage1-check-every-function.md (its rows plus T7.1-T7.58; T7.28, T7.29, T7.35 are hands-on). One item to look at: the old qml/RootActionNode.qml names a missing type RootModel (qml_types_guard); confirm no shipped window loads it (T7-CHECKS step 1 says).
- T7-CHECKS' results (11:05-11:32, run wf_76b11d64-490): ALL PASS for the install. Windows: audit 8/8, open-all 37 ok / 0 failed, no QML load errors; RootActionNode.qml is reached only from the dead ActionPane/InputConfiguration loop (no shipped window loads it; batch 13's REMOVE deletes it). Picture compare 8/8 tests, 84 shots, diffs vs trial 5 only as designed: "No actions" in the Setup filter; the overview lane now reads "30 of 74 bindings shown (the lane scrolls)" (16 S104's tall lane scrolls; tell the user when showing the install); "Gremlin Platforms data folder" without a hyphen. Dry run 7: "All 2 files were converted and checked", both SAME (changed as designed), SOURCE UNTOUCHED (771 files). Python: unit 10 failed (2 NEW: the Wait Help sentence is 26 words, fixed by the box's post-C 1 help-guide; test_row_lookup's ActionNode.qml, removed by batch 13), behaviour 2/281 (5 merge_axis FIXED; 25 old-layout OSC reds as before), parity 199 = trial 6's 198 + 1 load flake that passes alone. Control API reference refreshed and committed on pf/trial2 e326b9ec5 (docs only; the installed program is fd95f1665's build).

**The box's post-C 1** (fetched as refs/remotes/box-postc1/bf/stage1-c, head 987fbbd3b, sha256 6272aec4...): C + trial2-d + the server.py MERGE-FIX + help-guide (only the Wait sentence) + relflake (scripts build turn) + the control API refresh with without_unfinished. It is NOT in trial 7 (pf/trial2 fd95f1665). After the install, merge it into pf/trial2 (expect conflicts in the control API reference files: keep the newest refresh; help files: keep pf8/help2's wording, the box's Wait sentence wins), then batch 13 and the post-C V2 batch (V2e) when the box sends them. Its results vs C: unit 1775/6 (the 1 NEW is the recycle_bin constant the PC fixed in 5919c2f91), parity/behaviour 212 STILL (old layout, batch 13), app 1767/0.

**Stage 2 (side branches; merged only after Stage 1 is installed and checked; Stage 3 waits for the user's Stage 2 check).**
- The batch: s2/batch in E:/RustBuild/wt/s2-batch (build folder E:/RustBuild/pf-conv), on the box's v3b 03afaadcb, with s2/pc-qt-trial, the box's LIBWIN, s2/edit-* and s2/gates-* merged and the merge-only lines applied. S2-BATCH DONE 12:08, head 840f08782: ui 1799/16 (14 SAME as the base, 2 NEW that are design questions: read S2-BATCH's report in run wf_3d067b2b-86a's journal), app 1596/3 SAME, core 2644/0, QML 37/... CHECK-S2-BATCH (12:08-12:12): no blockers. The Stage 2 batch's next items, for the fresh session (Stage 2, side branch, no user question needed unless noted):
  1. Smart Toggle's box shows no value line when no delay is stored (contract 3.2 line 359 gives "one memory · 0.50 s"): EDIT-VALUES' table::segments fix, then re-pin chart/tests.rs:157; Tempo's pin at ui/src/flow_editor_window/tests.rs:945 is just out of date ("750 ms · press" is right): update it.
  2. Merge the newer box tips: box-libwin2 42841a252 (WITH C-UI: actionLibrary.export and importFlow, which fixes test_the_window_declares_its_nine_ids_once_each), box-s2v3c 688980d6b (edit-fu: install returns OutsideOwners overlaps 2082c0fbf, merge with care), box-ddrag cdf18538d and box-pagenote d0dda95de.
  3. Fold the 14 QML files named only in fragments into the map pages (test_program_map_covers_files).
  4. TMP-1254 stays open until merge step 3 (How it flows to box_lines); How it flows has only usage facts, so step 3 needs a design call (ask the user). The J3 gate stays red on TMP-1243 and TMP-1254; test_spec_line fails on the two old commits (f2d3c36b8, 788ddbbbd) by design.
  5. on_notice closes an open value on any profileChanged (contract 2.3 says only when its box goes or another profile opens): a fault to fix.
  6. Not run yet: the behaviour and E2E tests (need a built program), the old-code proofs, the canvas test for a binding held at Mode. Logs: E:/RustBuild/tmp/s2-batch-*.log. Still to merge onto it: the box's v3c (688980d6b = v3b + edit-fu: curve_type Card; insert_world::install returns OutsideOwners, keep screens.rs's _outside_owners and pass it to shared_world::install), LIBWIN's WITH C-UI commit and D-DRAG when the box sends them. The box's LIBWIN WITH C-UI (refs/remotes/box-libwin2/s2/b-libwin, head 42841a252, sha256 7aa30cb0...) replaces the earlier LIBWIN in the batch: it merges s2/c-ui and adds the window's Import Flow…, Export and the .gflow drop. At the batch merge keep the pc-qt-trial resolution "stick_of deleted for the cut's first_end_stick" (the box found save_flow still calls stick_of and overwrites first_end_stick, make_flow.rs:127/:213/:253). The box's D-DRAG (refs/remotes/box-ddrag/s2/d-drag cdf18538d, sha256 8eaba296...; findings\s2-d-drag.md): row drops, the Setup control drag and the selection drag; it also merges into the batch (take v3b's osc_inputs line for its test literal). NOT built and needing owners' files: the four pages' onLibraryItemDropped lines and control_menu.js's row.insertItem; the rowInput bridge (flow_calls.rs, control_layout_model.rs, qt_base.rs, testkit.rs; until then a row refuses every Library item); the Setup foot line; B's Mine headings accepting the selection drag. ControlTree.qml is over its 1,300-line guard (1316; 1311 on the base already): split it by subject. Cross-window drags need a hand check in the built program. The box's page note (refs/remotes/box-pagenote/s2/page-note d0dda95de: the four binding pages show the Redo's note) also merges into the batch. Two guard reds of C-UI's own: map coverage of flow_make_actions.js, FlowFileBoxes, FlowMakeFlows, FlowSaveAsFlow, GflowDrop (apply the fragment to the pages), and FlowSaveAsFlow.qml:209 (a Label cut with no width limit). Known items for the batch: the READY-QUEUE lines "S2-BATCH known items" (E:/Claude/claude/s/386170182178/scratchpad/READY-QUEUE.md).
- The user's answers: claude/plans/2026-12-24-questions-0926-central-gate-box.md, -1022-editing-gates-flows.md (all a, plus question 11: no live axis numbers, to-do 261), and the plans 2026-12-24-binding-flow-edit-on-chart-contract.md and -central-gates-contract.md. Spec: spec/stage2-answers (E:/RustBuild/wt/spec-s2) head 7fc451190.

**Records.** Words: claude/plans/2026-12-24-words-round.md (all approved; W87, the Action Library Help chapter, is shown with the Library window pictures before the Stage 2 merge). Deferred fixes for the user's later fixing session: claude/plans/2026-12-24-deferred-fixes.md (DF-1 to DF-86; to-do 262). The user's process rules: memory lean-rounds-and-briefs (rounds only for shipped-program faults; Sonnet checks small fixes; exact-statement briefs; 20-line reports; ask before off-path studies, no token counts) and quote-approval-in-briefs (every brief quotes the user's approval words).

**Monitors to re-arm** (scratchpad E:/Claude/claude/s/386170182178/scratchpad): slot_check.py, queue_watch.py, util_monitor.sh; notes LEAD-CHECK.md and SPEC-PENDING.md; queue READY-QUEUE.md.

## 25. State at about 13:55 by the PC clock (written as "15:55"; the lead's time labels after ~13:30 ran about 2 hours ahead) (2026-12-24): trial 7 installed; check loop round 1 fixed in pf9/batch; trial 8 built, its test failures being fixed; Stage 2 next

Read this first in a fresh session (then 24). The lead session "pc-lead" (fresh at 12:15) did this.

**Installed on the user's PC:** trial 7 (pf/trial2 fd95f1665) at 12:17 (backup E:\RustBuild\backup\gremlin-data-20261224-1217;
Not Now at the first start: the user's 2 profiles are still old layout). Trial 8 is NOT installed yet.

**The user's answers today (all recorded):** claude/plans/2026-12-24-questions-1235-check-loop.md, -1350-fix-round.md,
-1325-gates.md, -1340-replaced-characters.md, -1350-lights.md, -1425-wheel.md, -1540-central-box.md, and the restated list
claude/plans/2026-12-24-approvals-confirmed-1420.md (confirmed "approved"). Items taken as recommended: scratch
stage1/SPEC-PENDING.md (13:20-15:55 lines) for the next batch list. The fix list: E:/RustBuild/tmp/check-stage1/FIX-LIST.md
(items 1-53); check results FAULTS-LIVE/VJOY/COPY/COPY2.md; what-to-check for the user claude/audits/2026-12-24-trial8-what-to-check.md.

**Branches (local, repo E:/Users/Stacie/Documents/GitHub/Gremlin-Platforms, worktrees E:/RustBuild/wt/pf9-*):**
- pf/trial2 0344280f8 = trial 7 + e326b9ec5 + the box's post-C 1, batch 13, post-C 2, post-C 3 (merged by the lead today).
- pf9/batch (pf9-batch) 2db3f8cb0 = pf/trial2 + 19 fix branches + BUILD-FIX's compile fixes + gateopen: TRIAL 8 was built
  from it (deploy E:/RustBuild/stage1-trial8-deploy, installer E:/RustBuild/installers/trial8/...-trial8-2db3f8cb0.exe,
  sha256 e79578d7...). Trial 8's checks: Rust 7 fails (6 new: control_api_guard profile.save confirm not declared,
  gremlin-ctl help, device_class guard in setup.rs, trace_response createComponent in MainWindows.qml, health loop column,
  gripes_batch2a window; profile_qml warnings unsure/old), QML 5 new fails (test stand-ins/offscreen warnings, one chart
  number). BUILD-FIX2 (Sonnet, cargo in j3) is fixing them on pf9/batch now; then re-run the post-build checks
  (scratch postbuild-s1-trial8.sh; it refuses while any gremlin_app.exe test copy runs: copy A was stopped 15:50), a new
  release build + installer, the install (backup first, runbook section 6), and fill the what-to-check list.
- pf9/lights (pf9-lights) c06d2e475 = pf9/batch + pf9/gates (GATES-MOVE: every chart item movable, free control box);
  GATES-MOVE is still adding 3 follow-ups on pf9/gates (lane-relative places, first-layout places kept in the model, free
  boxes in Device Library/Device Packs, page 13 lines). On top: workflow wf_99bfa232-a3a (LIGHTSA: per-control lights,
  coloured ends, Setup rows lit/held/scrolled, View > Fade Highlights; CANVASB: plain wheel zooms, no empty menu) running;
  pf9/libdrag 7a98c62fb (the Library drag drops under the pointer, test proven) is done.
- Trial 9 = pf9/batch (fixed) + pf9/gates (+ follow-ups) + pf9/lightsa + pf9/canvasb + pf9/libdrag + the box's post-C 4
  + Stage 2 (s2/batch, owned by the box until it sends it back) + the central box change (only when chosen: the user
  ~15:40; Stage 2 design to write at the merge). The box's merge preview: Z:\projects\program-plugins\findings\
  s2-onto-pf9-batch-preview.md (Pause a, F8 one constant + kind Repaired; gate legs vs central gates waited for the
  central-box answer: now "only when I choose it").

**The box (The box, bridge:session_019nw5XxvFxnXPWh3C7nd3pd):** post-C 4 f063d71eb ready to bundle; s2/batch step B
c4bf5e746; lightsc (early compile of pf9/lights); maxis waits for a quiet VM. VM disk cleaned 14:40 with the user's yes.

**Monitors:** PC UTILISATION (util_monitor.sh, re-arm every 30 min); status window (DISPLAY6) and the agent log window
(DISPLAY5) are open (scratch E:/Claude/claude/s/919146358888/scratchpad/log_window.ps1).

## 26. COMPACTION HAND-OVER, PC clock ~14:30 (2026-12-24): read this first

**The user's open item:** "install trial 8b when the checks pass" (their word). Trial 8b = pf9/batch e4b1c5eb3 (the fix
batch + BUILD-FIX2's test fixes), deploy E:/RustBuild/stage1-trial8b-deploy, installer
E:/RustBuild/installers/trial8b/Gremlin-Platforms-R2-2.0.7-Setup-trial8b-e4b1c5eb3.exe (sha256 0764ccd95d47...).
Its checks: Rust all lines 10,413 passed, 1 failed (profile_qml warnings: OLD, fails on trial 7's base too); QML 36/36.
The post-build program checks on trial 8 (log E:/RustBuild/tmp/postbuild-trial8-run1.log, steps 2-5 and 7) just finished:
open every window PASS, future_calls PASS, parity_ui FAIL, unit FAIL, picture compare FAIL (4 diag tour shots: test_01
diag scanning, 02 suggested, 03 tree, 05 show zip). NEXT: read each failure, decide NEW (from the fix round) vs OLD
(trial 7's known: unit 10 incl. Wait Help sentence and ActionNode.qml; parity 199 = 198 + 1 flake), fix any NEW one, then
install 8b (runbook section 6: backup E:/RustBuild/stage1-backup.ps1; the user's program is CLOSED now (it ended normally
at 13:36); Setup /SILENT /LOG; wait for "Installation process succeeded"; start via explorer.exe on
E:/RustBuild/tmp/gremlin-start-min.lnk; Not Now; windows off the main OLED), then fill
claude/audits/2026-12-24-trial8-what-to-check.md's Result column and send it to the user.

**The user's rules today (memory):** plan with the user before any NEW change (plan-only-until-told, updated twice today);
discussion never pauses approved work; keep both machines loaded with approved work at once; the box's VM cleanup:
the box sends the lead the list, the lead checks nothing needs it, then it deletes (box-vm-build-output-cleanup).
Answers today: claude/plans/2026-12-24-questions-*.md (1235 check loop, 1350 fix round, 1325 gates, 1340 replaced
characters, 1350 lights (items 1-6), 1425 wheel, 1540 central box (+ Pause after Claim), 1615 world canvas (+ zoom to fit
far paths)), approvals restated: 2026-12-24-approvals-confirmed-1420.md. Items taken as recommended: scratch
E:/Claude/claude/s/386170182178/scratchpad/stage1/SPEC-PENDING.md (13:20 onward). The lead's time labels after ~13:30
in some records ran ~2 h ahead (clock note added).

**Trial 9 = everything for "move to stage 2" (the user):**
- Stage 1 line pieces on the PC (worktrees E:/RustBuild/wt/pf9-*), all written and checked unless noted:
  pf9/gatesfix (GATES-MOVE 62bc0bd9a, 6c4001246, follow-up 990b03ac1 (NOT the held 3a0fc617b) + pf9/libdrag 7a98c62fb;
  BUILD-FIX3 (agent, cargo in j3b) is making it compile with pf9/batch merged in); pf9/lightsa 2fe051651 (LIGHTS: per-
  control lights, bright ends, held stays lit, Setup scroll, Fade Highlights) + AXISMOVE (agent, running: axis active at
  5%/1 s from controller-movement-pct); pf9/canvasb 4e8f8592c (wheel zooms, no empty menu); pf9/worldview 9fcebd70d (the
  Flow Editor's own copy of the map editor's world view: pan, margin, no lane scroll, S338; zoom out to fit far paths);
  pf9/world (WORLD-CORE workflow wf_4bbc4282-dc5 running: places on one world plane, bands, S69/S96/S99/S100/S104).
  pf9/postc4 (MERGE-PC4 workflow wf_976d2c79-0cf running: post-C 4 onto pf/trial2, a second independent resolution).
- The box: box/trial9-merge 1ce012665 (src/box-trial9-merge.bundle, sha 557f9eb3...) = pf9/batch e4b1c5eb3 + post-C 4
  f6b7d0171 + s2/batch (0ad3b98ff + 2e24e2d6e), compiles no-Qt; its VM Qt lines and QML running; ctl (central box opt-in:
  only when chosen; Pause central box after a joined Claim; place = a world point) goes in last; ocp (old-code proofs for
  s2/batch); s2int item 6 (release + behaviour/E2E on D:\deploy-s2b).
- Assembly plan: take box/trial9-merge as the base, merge the PC's Stage 1 line pieces above (gatesfix, lightsa,
  canvasb, worldview, world), resolve, compile (all four lines), Rust + QML suites, post-build checks, installer; install
  after the user checks trial 8b. The S104/S336 "tall lane first" wording must follow the world canvas at that merge.
- FIX-LIST: E:/RustBuild/tmp/check-stage1/FIX-LIST.md (items 1-55). Converter frozen items are named there, not fixed.

**Running now (never stop them):** agents BUILD-FIX3, AXISMOVE; workflows WORLD-CORE (wf_4bbc4282-dc5), MERGE-PC4
(wf_976d2c79-0cf); Monitor PC UTILISATION (util_monitor.sh; re-arm on expiry; it reports UNDER-USED: fill the PC with
approved heavy work when it does). The status window (DISPLAY6) and the agent log window (DISPLAY5) are open.
- 14:31 AXISMOVE done: pf9/lightsa 317aca8cb (axis active at controller-movement-pct within 1 s; FlowEditor.controllerMovementPct from the Options setting). TRIAGE8 (agent) started: classify trial 8's parity/unit/picture failures NEW vs OLD -> E:/RustBuild/tmp/check-stage1/TRIAGE8.md; install 8b only if no NEW program fault. WORLD-VIEW follow-up done: pf9/worldview 9fcebd70d.
- 14:35 MERGE-PC4 done: pf9/postc4 f2ff4e069 + merge fix bd48c0acd (post-C 4 onto pf/trial2): Opus check found no defect; the same resolutions as the box's box/trial9-merge (F8 one constant, Repaired kind); compile clean, core 2566/0 + actions 443/0. It is the independent second resolution; the trial 9 base stays box/trial9-merge.
- ~14:40 (PC clock) addendum: ONE axis rule for highlighting = Significance (ui/src/input_listener/significance.rs; the
  user: "we need to have one rule and it should be the Significance, the joy press was to highlight and select functions.
  not the same thing."); Module Setup's joy_press (35%) stays. AXIS2 (agent) is replacing AXISMOVE's 5% rule on
  pf9/lightsa (317aca8cb -> next commit) and removing its controller-movement-pct plumbing. The lead's compile check of
  pf9/lightsa 317aca8cb runs in j3 on worktree pf9-uiline (log E:/RustBuild/tmp/compile-uiline.log); a merge of
  pf9/worldview into pf9-uiline was aborted (conflicts in 16-binding-flow.md and test_qml_pieces.py: resolve at the
  trial 9 assembly). Box answers taken today: post-C 5 Q1 a (KEPT_OLD_ON_PURPOSE for W1 F6 data), test_times b (24 VM
  times; whole file refreshed from CI at the final push); trial 9 merge: missing-mode reason fixed at the owner (c:
  is_unreadable doesn't count a missing mode). Still running: BUILD-FIX3 (pf9/gatesfix, j3b), WORLD-CORE workflow
  (pf9/world), TRIAGE8 (trial 8's failures -> TRIAGE8.md), AXIS2; box: tm9 trial 9 merge (Qt lines on the VM), ctl
  central box, ocp old-code proofs, s2int item 6, pcq post-C 5. NEXT for the lead: TRIAGE8's verdict -> install 8b
  (the user's "install trial 8b when the checks pass"); then assemble trial 9 on box/trial9-merge + the PC's line pieces.
- 14:37 TRIAL 8b INSTALLED on the user's PC (backup E:\RustBuild\backup\gremlin-data-20261224-1434, 790 files; log E:\RustBuild\tmp\install-trial8b-20261224-1434.log; installed exe = trial8b deploy, built 20:14Z); tray tip now 'Your files need updating.' (item 10 works); the update window is 900x438, fitting its content (item 11 works); Not Now; back in the tray. AXIS2 done: pf9/lightsa 4982b43a9 (+ a 1 s HIT_GAP_MS so a swept axis isn't re-found every step: AXIS2's own detail). TRIAGE8: E:/RustBuild/tmp/check-stage1/TRIAGE8.md (gesture tests need their stick to claim its buttons: a test fix per 03 S13; the API reference needs regenerating).
- 14:38 CORRECTION to the ~14:40 addendum: the trial 9 missing-mode red was NOT a program fault (the box re-read it: s2's mode_test fixture had no logical-operator, so the box really is unreadable); the lead answered b): a test-only fixture fix + two guard tests (a missing-mode Condition with an operator shows the missing-mode sentence and is not in Health's unreadable list; a truly unreadable box is still marked). No core change. The lead's compile check of pf9/lightsa 317aca8cb (pf9-uiline) stopped at gremlin_core: GATES-MOVE's large_enum_variant in undo_list.rs (fixed on pf9/gatesfix by BUILD-FIX3), so lightsa's own code is checked at the trial 9 merge. BUILD-FIX3 done: pf9/gatesfix 220b1300c (pf9/batch merged; fmt + 4 clippy lines clean; named tests green). Trial 9 worktree made: E:/RustBuild/wt/pf9-trial9, branch pf9/trial9 = box/trial9-merge 1ce012665.
- 14:41 STARTED: workflow trial9-pc-pieces (wf_4a6cb9a1-3b9: MERGE9 merges gatesfix, lightsa, canvasb, worldview onto pf9/trial9 = the box's 2d460a1f1 (fetched, sha bffae5dc...), compile in j3, CHECK9 Opus, APPLY9); GESTFIX (pf9/gestfix, worktree pf9-gestfix: parity gesture tests give the stick an input module); DIAGSCOUT (read-only: why the Save Diagnostics tour shots stop at 'Privacy check:'); lead's qt9base.sh (the box's 2d460a1f1 ui qt_base + app qt + QML in j3b, worktree pf9-t9base, log E:/RustBuild/tmp/qt9base.log; results to Z review\t9base-qt-reds-2d460a1f1.md). Sent the box review\pf9-batch-reds-e4b1c5eb3.md (trial 8b's reds: the one OLD profile_qml test).
- 14:43 GESTFIX done: pf9/gestfix 38625e9b4 + 0a55a1458 (test only; 4/4 on 8b). The user (14:42), on trial 8b: "button presses do not highlight both rows when both buttons are pressed." = FIX-LIST 51 (each control and its Setup row lit on its own), written on pf9/lightsa 2fe051651 (FlowSetupPanel lit map from FlowCanvas.litControls), in trial 9, not in 8b. The user: "I dont have a list. provide it" -> the what-to-check list given in chat + sent. Lead's early compile of WORLD-CORE's snapshot c6fbdef69 (cargo check, no -D warnings) in pf-conv, worktree pf9-worldchk, log E:/RustBuild/tmp/worldchk.log (a gatesfix merge there conflicted in core flow_layout.rs: aborted; resolve at the trial 9 world merge).
- 14:46 The box: box/trial9-merge DONE at 2d460a1f1 (findings/box-trial9-merge.md): no-Qt reds STILL 1 (the OLD profile_qml) + 11 Wine-only; NEW 2 = core flow_layout tests_central.rs:478/:560 (s2 cases written at ROW 80, pf9's ROW is 108: test numbers only; the merger of ctl's branch renumbers them); FIXED 2 (Pause redraw, missing mode); 1 load flake make_flow :442. Box Qt/QML lines: the PC's qt9base run (review\t9base-qt-reds-2d460a1f1.md, to write when it ends). s2int's behaviour reds on s2/batch alone: judged on the merged pf9/trial9 build (answer a); the PC runs the behaviour suite there. tm9's VM folders D:\src\tm9, D:\target-tm9 on the box's next clean-up list.
- 14:48 DIAGSCOUT done: the 4 Save Diagnostics tour shots fail because the lead's tour test (scratch 386170182178/pictures/test_piccmp_tour.py) writes a 13 MB crash.log for the scanning shot and then waits 10 s on a ~35 s scan; the program writes the lines (diagnostics_window/preview.rs:108, diagnostics_window.rs:50-62); no program fault. PICFIX (agent) fixing the tour test (close + remove crash.log after the scanning shot) and re-running shots 01-05 on 8b. The guard's RealDataChanged note = the user's own running program writing its data folder.
- 14:52 The box: maxis final behaviour run on D:\deploy-c2 (post-C 1): test_merge_axis 6/6; tray.set passed; the whole suite's only reds are OSC old-layout fixtures (batch 13's FIXTURES converts them; check on pf9/trial9's behaviour run). The PC's qt9base: ui qt_base 1925/2 (OLD profile_qml + history a_flush_beside_a_busy_writer... 'all 120 marked items written within the bound', under 3 builds' load: 3 alone re-runs queued, log E:/RustBuild/tmp/hist-rerun.log). World early compile: no-Qt line compiles (cargo check).
- 14:58 PICFIX done: the lead's tour test (scratch 386170182178/pictures/test_piccmp_tour.py, backup .bak-1446) passes 5/5 on 8b (shots in E:/RustBuild/tmp/picfix-3/out). The user (~14:55): "you run the tests. I dont knwo how to run the tests you want." -> workflow check-trial8b (wf_88fcfb9e-6be): C8-LIVE (read-only on the user's program), C8-COPY (copy8a), C8-COPY2 (copy8b), each verified; results RESULTS8B-*.md -> fill the what-to-check Result column. The box: free room -> a) fix jobs as they come, b) the post-C 5 behaviour suite on D:\deploy-c5; the PC will bundle pf9/trial9 for the box's VM Qt lines.
- 15:00 The box: post-C 5 bundle src/from-box-bf-postc5.bundle (f6b7d0171..7984ffab3, sha 2937149c..., fetched to refs/remotes/box-c5): batch 13 merged af8fd18fb + e5478b84f (KEPT W1 F6 files) + 7984ffab3 (24 VM test times). Box checks: clippy 4x0, ws 6787/1, ui 1768/1, app 1769/0 (profile_qml STILL). Merge into pf9/trial9 AFTER MERGE9 (the two test commits are the new part). The box: s2int adds 4 fragment-only files to page 16's Files (docs-only s2/batch delta, new head to come).
- 15:02 The box: s2/batch final = 0029ff7b5 (src/from-box-s2-batch.bundle, sha 745e7e15..., fetched to refs/remotes/box-s2/s2/batch): docs-only +1 line on 2e24e2d6e (page 16 section 2 lists RowLibraryDrop.qml, FlowSelectionDrag.qml, flow_insert_open.js, ControlTreeDetailLine.qml). Merge into pf9/trial9 after MERGE9 with post-C 5. s2int's report: findings/s2-batch-box.md (55 behaviour reds + 15 unit reds by name; judge them on pf9/trial9's runs).
- 15:05 qt9base END: ui qt_base 1925/2 (OLD profile_qml + history flush, rerunning alone), app qt 1817/2 NEW (library_owners saved answer lacks outputs[].inUse; profile_calls a_refused_run_ends_the_call_at_once got run:running), QML 45/1 NEW (tst_flow_lane_words 12/1) -> review\t9base-qt-reds-2d460a1f1.md, sent to the box as fix jobs. World snapshot: cargo check clean on 3 lines; early tests running (pf-conv, log E:/RustBuild/tmp/worldtests.log). MERGE9: 4 merges done (77345cfd5, f6ad3cf43, b8de500fa, 156b1ab78) + 2 merge fixes; compile round 2 at 14:51.
- 15:08 History flush test passes alone 3/3 (3.6 s each): a load timing red, not a fault; no box job. C8-LIVE done (RESULTS8B-C8-LIVE.md): works 1, 2-4, 5, 18, 23; in part 20, 50 (main window staying behind needs the user's eye); DOESN'T 6 (short keys wrap: 'Ctrl+ / Z'); not checkable read-only 21, 22, 24, 25-26, 34-35 (copies do them). KEYSFIX (agent) on pf9/keysfix (off pf9/batch): ShortcutList.qml key width. World snapshot early tests running.
- 15:14 KEYSFIX done: pf9/keysfix f4d51339b (advanceWidth); its test does not fail on the old code offscreen, so FIX-LIST 56 is checked on the real window in trial 9's live check. The user: "you can stop my profile and check these" (15:08) and "you can add them that is fine" (15:12): the lead stopped the Run (~15:10), opened the editor on CF15T (1); C8-LIVE2 (agent) adds a Tempo, a missing-mode Change Mode and a missing vJoy output as UNSAVED changes, checks 20, 21, 24, 25, 26, 34, 35, undoes them to unsaved false and starts the Run again.
- 15:16 The user: "leave it in my test profile so I have something to play with. so save it for me" -> C8-LIVE2 told (SendMessage, not restarted): keep the three additions in flowtest.xml, undo only other check changes, SAVE through the program, confirm unsaved false, then start the Run.
- 15:20 TRIAL 8b CHECK DONE: what-to-check filled (claude/audits/2026-12-24-trial8-what-to-check.md, c4754fc67): works 1, 2-4, 5, 10-13, 18, 19, 21-23, 29-31, 37, 45; doesn't 6, 16, 17 (shared Tempo/Double Tap hold); in part 20, 24, 25, 26, 34, 35; needs the user 50. New FIX-LIST 57-67. flowtest.xml KEPT and saved (Tempo + Change Mode to Default + Map to vJoy 9 Button 30 on EVO R Button 1), Run running. Fix round started: workflow fix-trial8b-round (wf_249def80-0ef): F57 (Opus, pf9/f57), FCHART (58, 60, 62, 67, pf9/fchart), FPAGES (63, 64, pf9/fpages), each + Sonnet check, all off pf9/trial9 4a437d080; the box: 59, 61, 65, 66 on box/trial9-merge; KEYSFIX (56) done. World snapshot early tests (pre-merge): core 2534/7, QML flow canvas/marks 2 reds: E:/RustBuild/tmp/worldtests.log (judge after the world merge).
- 15:25 WORLD-CORE DONE: pf9/world c6fbdef69 + apply 8c688a1c9 (stale places, hover frame, chip first place, Tidy keeps free boxes; spec rows marked). Not built. Open for the user (asked 15:25): Q1 band grows/shrinks (a make room, changes S99 / b nothing moves, changes S69); Q2 places from another profile (a shift onto own band's free rows / b keep); Q3 13 S125 origin (a change wording / b put origin back). NEXT: after MERGE9, a world merge job: merge pf9/world into pf9/trial9 (flow_layout.rs conflict with the gates line) + WORLD-VIEW-QML hand-off (flow_drag.js, FlowLane.qml, FlowCanvas.qml, flow_cull.js and 5 QML tests read the new chart JSON: no size/origin), compile, tests, Opus check.
- 15:28 STARTED workflow trial9-world-merge (wf_f5354aef-d74): WMERGE (Opus) merges pf9/world 8c688a1c9 onto 4a437d080 in NEW worktree E:/RustBuild/wt/pf9-t9world (branch pf9/t9world), does the WORLD-VIEW-QML hand-off, compiles in pf-conv (script compile_check_t9world.sh), tests; WCHECK (Opus); WAPPLY. Later: merge pf9/t9world into pf9/trial9 after MERGE9. The box: f8b (59, 61, 65, 66) on box/f8b; t9fix (3 base reds) on box/t9fix.
- 15:35 The user: "2a, 3a" (world questions 2 and 3). Record claude/plans/2026-12-24-questions-1525-world-core.md. Workflow world-answers-2a-3a (wf_32f26ffa-341): WORLD2 (Sonnet) on pf9/world2 (off 8c688a1c9, worktree pf9-world2): places from another profile land as one block on their band's first free rows (Device Pack, Device Library configuration); 13 S125 wording; + Sonnet check. Merge into pf9/t9world after WMERGE. Open: world Q1, box Q4 (loop fix text), Q5 (capital F).
- 15:50 The user approved the no-bands plan as recommended (record 2026-12-24-questions-1525-world-core.md). NOBANDS-SCOUT (Opus, read-only) writes E:/RustBuild/tmp/check-stage1/NOBANDS-CONTRACT.md. The NOBANDS writer starts on pf9/t9world AFTER WMERGE/WAPPLY and WORLD2 end (same files: one writer at a time), merging pf9/world2 first. Still open with the user: Q4 (loop fix text), Q5 (capital F), item 59 wording (queued).
- 16:03 Pictures sent (claude/audits/2026-12-24-no-bands-pictures/: no bands + grid + mode tag; labelled frame 'Throttle'), waiting for the user's OK before the frames writer. Release warm-up of trial 9 (423d2178a) in j3b compiled clean in 3m 37s. The lead opened and closed the user's editor for the screenshot.
- 16:05 WORLD2 done: pf9/world2 bd0497978 (flow_layout::arrival_shifts, ProfileModel::place_arrivals; carriers apply_wires + profile.import; 16 S97, 08 S148, 13 S125 worded; fragment pf9-world2.md). Check: no defect; expected positions unconfirmed until built. NOTE: built with bands ('first free row of its own band'); the no-bands writer restates it as 'first free rows below everything'. Merge pf9/world2 into pf9/t9world after WMERGE.
- 16:08 Fix round (PC) done: pf9/f57 88ea6c388 (57: tempo::LeftHeld::reset holds a reset's press for another source; 3 old tests had hidden it with probe taps), pf9/fchart 3dc025d71 (58 view goes left of start by coveredLeft + re-shows a found path when a panel opens; 60 unknown box mark = unknown_note(kind), check vs glossary; 62 point words above the line; 67 guard only), pf9/fpages e5f6541b5 (63 Change Mode settings name the missing mode via userFeedback; 64 UndoBar shows the off reason while held). OPEN for the user: 57B (one press reaching an on-press Tempo by two connections leaves its long button set; fixing changes 06 S191's 'reset after a release was lost' clause: a) every reset's press holds for its source / b) keep). All built later in trial 9.
- 16:12 The user approved the pictures ("approved"). STARTED workflow labelled-frames (wf_bd44b268-58c): FRAMES (Opus) on pf9/frames (off pf9/world2 bd0497978, worktree pf9-frames): new files where possible, shared-file hooks listed for the step 5 wiring; FRAMES-C (Opus) check; FRAMES-A apply. Grid/snap/guides/land-on-grid (step 2, the box) waits for NOBANDS-CONTRACT.md (scout still running). Then: no bands (step 1, after WMERGE), Show Only a Mode (step 4, after step 1), wiring (step 5).
- 16:15 Lead: early compile + tests of the fix round (pf9/fixchk = bcc2e5386 + f57 + fchart + fpages + gestfix; keysfix only conflicts on test_qml_pieces.py counts, left out) in j3b, log E:/RustBuild/tmp/fixchk.log.
- 16:20 The box: post-C 5 behaviour suite GREEN on D:\deploy-c5 (306 passed, 4 skipped, 0 failed): every OSC old-layout red FIXED (findings/post-c5-behaviour.md). VM clean-up 3 done under the user's rule (lead OK'd): D:\target-s2b-int debug+release, D:\target-tm9 debug, D:\target-lights debug removed; D: 26.5 -> 59.7 GB free (+33.2 GB); D:\deploy-s2b kept. Told the user.
- 16:25 NOBANDS-SCOUT done: E:/RustBuild/tmp/check-stage1/NOBANDS-CONTRACT.md (281 lines) + LEAD ADDENDUM (ruler guides IN, the scout had left them out; new items on the grid; small decisions: import block to the left margin, drops snap to the grid, grid 8, renames LaneBox->ModeGroup, lanes->modes). Asked the user chat questions 13-17 (drop mode; inherited chip S74; Tidy Selection anchor; where grid settings and guides are kept; Tidy gap between modes).
- 16:28 The user: "approved as recommended" to chat questions 13-17 (all a). Contract + addendum final. NEXT: the box's GRID writer (step 2) starts now on pc-t9world.bundle (2d460a1f1..pf9/t9world b6fdda40e, sha 347e646d...); the PC's NOBANDS writer (step 1) after WMERGE ends.
- 16:32 The box: GRID started (Opus writer on box/grid off b6fdda40e). post-C 6 (V batch) applied, head e56d53134, 3 golden reds (library_owners 107 + pack_owners: V1 C1; osc_layout walk_3 step 58: V2 renumber) -> lead answered a) regenerate only those leaves if exactly the approved rule's effect, list every changed value, else stop; then bundle.
- 16:35 FIXCHK: the trial 8b fix round (f57, fchart, fpages, gestfix on bcc2e5386) compiles clean on all 4 clippy lines; actions 536/0 (F57's overlapping-presses test passes), ui flow_editor_window + gg4g 156/0 (unknown mark, Change Mode missing-mode), QML flow_canvas/chart_marks/shared_pieces 4/4. keysfix only conflicts on test_qml_pieces.py counts.
- CLOCK NOTE (15:26 PC clock): the lead's addendum labels from '15:20' to '16:38' in this file (and the 2026-12-24-questions-1525-world-core.md answer times ~15:25-16:28) ran about 1 h 10 min AHEAD of the PC clock; real times are those minus ~70 min (e.g. '16:38' = ~15:26). timings.md rows use tool/agent clock reads and are right.
  (Precisely: the drift starts at the '14:52' line (~10 min ahead) and grows to ~70 min by '16:38'; use the timings.md rows and agent reports for real times.)
- 15:27 SLOT-CHECK armed (the user asked; standing rule keep-ten-agents-busy): Monitor on scratch 919146358888/slot_check2.py every 5 min (PC agents writing, the box's newest shared-folder file, READY-QUEUE.md with 8 open items); copies in claude/plans/2026-12-24-pc-lead-tools/. Re-arm every 30 min with util_monitor. Asked the box to keep review\box-load.md current.
- 15:28 The box has room (review\box-load.md live: 6 of 14 helpers; box 0/4 builds, VM 2/4). Sent OCP-FIX (old-code proofs of the fix round's new tests on 4a437d080; bundle src\pc-fixchk.bundle sha 121c2259...) and a heads-up: NOBANDS's Rust core part (contract sections 1-3, 5) goes to the box after WMERGE ends; the PC keeps the QML part.
- 15:30 The box: FIX-LIST 66 fixed (box/f8b 6ea580ff2, src/box-f8b.bundle sha 3c9928d3..., fetched to refs/remotes/box-f8b): outputs.held also answers vjoy {device: [buttons]} (app test_mode/live.rs Engine::live_held); summary text updated; fail-first test; VM app live 19/0. 59, 61, 65 wait on the user. Docs-pass nit: S77's [test:] list. The API reference test was already stale on 2d460a1f1 (regen at the end).
- 15:35 F57B done: pf9/f57b f81c5da61 (tempo::LeftHeld::reset: every resetting press holds for its own source until its release; a release-reset still only sets; 06 S191 reworded with the user's answer) + lead's nit commit (S99 line rejoined, doc comments). Tests reasoned, not run: confirm at the trial 9 build. Merge pf9/f57b (not pf9/f57) into trial 9.
- 15:37 FIXFULL (trial 9 line + fix round, no world) Rust: ws 7234/4 (library_owners saved answer = box t9fix job 1; tests_central x2 = the known ROW renumber after ctl; profile_qml OLD), ui qt_base 1939/2 (history flush = load timing; profile_qml OLD), app qt 1818/1 (library_owners; NOTE profile_calls a_refused_run_ends_the_call_at_once PASSES here, red on 2d460a1f1: tell t9fix), qt_tools 9/0. No new reds from the PC's merge or the fix round. QML + release + deploy still running.
- 15:38 The box (pcq, post-C 6 goldens): A exactly V1 C1 (pack_owners 11 calls, library_owners 107-145 module.json claim); B a visible C1 effect (saved setups copied from a claimed module now 'hold setup'); C exactly V2 renumber (osc walk_3 step 58); NOT explained: swap calls 117/120 leave 4 module files matching no claim variant (empty claim on Twin stick). Lead: Q1 a (bundle now, goldens listed; a helper diagnoses the swap vs C1; regenerate C); Q2 a IF the setups really carry the claim and 'holds' = parts carried (spec row), else b (fault). Tell the user about the Library answer change once confirmed.
- 15:39 The box: central-box opt-in DONE (s2/central-optin 63bc19484, src/s2-central-optin.bundle sha 029bfbf4..., fetched to refs/remotes/box-ctl): only when chosen; Pause central box after a joined Claim; world_origin = fixed top-left of the first band (LANE_HEAD): NOTE the no-bands change must re-point this origin (TOP). test_flow_central_gates.py rewritten but not run (needs a deploy). New sentences for the words round (findings/s2-central-optin.md). Box GRID asked 3 user questions (chat 20-22: guide Undo words, grid defaults, Show/Clear Guides), asked.
- 15:40 The box: post-C 6 bundle src/from-box-bf-postc6.bundle (7984ffab3..47a5dc2d4, sha 1c2a9701..., 33 commits: the V batch + plugin_host split + 3 small). Red and listed: library_owners, pack_owners, osc_layout goldens (swp diagnosing the swap path; pcq capturing osc 58-99 for post-C 7). Merge into trial 9 after MERGE9 with post-C 5.
- 15:43 FIXFULL END: QML 2 reds (tst_flow_lane_words 12/1, tst_flow_setup_panel 4/1: both seen on the base before); release + deploy OK (E:/RustBuild/fixchk-deploy). Behaviour suite started on it (log E:/RustBuild/tmp/behfix.log). World-line snapshot full suites (t9wfull): line 1 shows NEW ui reds vs fixfull (lights axis, tests_central x2, tests_items gate x2): E:/RustBuild/tmp/check-stage1/T9W-REDS.md, to give WMERGE's apply or the next writer.
- 15:47 BEHAVIOUR on the trial 9 line + fix round (fixchk-deploy): 337 passed, 9 failed, 13 errors. Vs the box's 55: FIXED 33 (all OSC, merge_axis 5, binding_flow 3), STILL 22 (central_gates 6 = until ctl merges; edit_in_place 9 'has no point out' / ''to' must be text'; make_flows 4; action_library 2; library_panel 1), NEW 0. -> review\t9-behaviour-reds.md; the 16 non-central STILL reds sent to the box as fix jobs.
- 15:49 OCP-FIX (box) done: all 10 new tests of the trial 8b fix round FAIL on the pre-fix 4a437d080 (review\ocp-fixround.md): the 4 F57 engine tests, the unknown-mark test (E0425 on old code, then a behaviour fail with one use line), the Change Mode missing-mode test, the 2 found-path/panel QML cases, the point-names QML case, the Undo bar QML case. The fix round's proof is complete. Git rerere turned on in the repo (rerere.enabled, autoupdate) so early merge resolutions are reused. Integration branch pf9/int9 (off pf9/fixchk) made for an early merge of post-C 5+6, s2 docs, f8b, f57b, keysfix.
- 15:49 STARTED workflow int9-early-merge (wf_164833e0-b77): INT9 (Sonnet) merges box post-C 5+6 (47a5dc2d4), s2 docs (0029ff7b5), f8b (6ea580ff2), pf9/f57b, pf9/keysfix into pf9/int9 (off pf9/fixchk), compiles + full suites in j3b; INT9-C checks the resolutions (rerere records them for the real trial 9 merge). The box: post-C 7 in progress (OSC golden exactly V2, c-plugflake 1000 ms, docs-pass-1, OT-8 move); sent it the map fragment tool (review\map-fragment-tool\, from mem/tools 0112b1c18).
- 15:51 MERGE9 workflow DONE: pf9/trial9 e4e99e4dc (gatesfix, lightsa, canvasb, worldview merged; fixes cd264b5a4, 4a437d080, 423d2178a, bcc2e5386, e4e99e4dc). Contradictions: (1) Stage 2's system drag replaced the Action Library drag fix 7a98c62fb (tst_flow_library_drag.qml dropped): item 53 needs a live check on trial 9; (2) S63 empty-chart drop: both kept (drop on a box's way in connects; on empty chart places a free control box); (3) DEFECT: Stage 2 draws a Mode gate once per lane (automatic), but per-start gate items stay selectable and invisible. The user's later answer 'make a central box only when I choose it' (box s2/central-optin 63bc19484) removes the automatic drawn-once; the lead's decision (follows the approved design, no new behaviour): at the ctl merge, a gate joined into a CHOSEN central box has no per-path item; the central box is the one selectable, movable item (Move Central Box). (4) the lights' two deleted lane-words tests stay gone; (5) FIXED e4e99e4dc: a free box's new binding uses the drawn box heights; its fail-first test is still to write (give to NOBANDS: next_row with heights). Base reds confirmed on 2d460a1f1: tests_central x2, FlowLaneWords live words, test_flow_editor_ids x3 (_place vs _boxPoint).
- 15:51 The user CHANGED answer 10/11: "then include the labled frames as well. wait until its all done before we build it." -> trial 9 waits for frames; build only when everything is merged, compiled and tested. The box: t9fix DONE (box/t9fix d11d747bb, src/box-t9fix.bundle sha 9246f0ac..., fetched): library_owners golden gains inUse (stale golden, e32225ad9 / 16 S195); profile_calls = load flake in fill_input_queue (no change, follow-up listed); tst_flow_lane_words follows s2's Pause shape. Test-only.
- 15:52 The box post-C 7: docs-pass-1 843ab3b98, OT-8 move 791df95ea, OSC golden d9d030809, c-plugflake 67a62bb72. Map fragments: sent count_s_q.py (review\map-fragment-tool\, sha 88af76dc...); answered a): 3 blank-line fixes, 2 duplicate fragments deleted, 15+3 applied with the tool; the 2 section-8 blocks (pf8-apisave block 1, pf8-convert block 3) come to the lead in review\section8-blocks.md for change-control handling.
- 15:57 SLOT-CHECK re-armed (now reads the box's review\box-load.md: 7 of 14 helpers). Sent the box a test-only fix: fill_input_queue race (profile_calls flake), src\box-qflake.bundle. WAPPLY (the world merge's fix round) running.
- 15:59 STARTED workflow trial9-prep (wf_d41fe569-877), 6 parallel Sonnet agents writing only their own files in E:/RustBuild/tmp/check-stage1/: DRYRUN (T9-MERGE-DRYRUN.md), SPECDRAFT (SPEC-DRAFTS-T9.md), CHECKLIST9 (TRIAL9-WHAT-TO-CHECK.md), WORDS (WORDS-T9.md), WHATSNEW (WHATSNEW-T9-DRAFT.md), MODEPLAN (MODEFILTER-CONTRACT.md, 24 a: dimmed).
- 16:02 The box: s2/batch old-code proofs DONE (findings/s2-batch-old-code-proofs.md): 309 new tests: 128 fail on old, 1 hangs (counts), 170 don't compile there, 10 pass (9 guards/pins by design; 1 test-quality fault: actions every_declared_number_is_dumped_for_the_form_pin writes its own dump) -> the box fixes that test (compare with the committed pin).
- 16:03 BEHWORLD (world-line snapshot deploy): 337 passed, 9 failed, 13 errors: exactly the same 22 names as the non-world line (0 new from the world merge).
- 16:04 trial9-prep DONE: files in claude/plans/2026-12-24-trial9-prep/ (+ NOBANDS-CONTRACT.md). Dry run: int9, t9fix clean; t9world 4 files (take t9world; e4e99e4dc obsolete); world2 3 files; ctl 8 files (~15 hunks; its fixed world origin swaps to the world core's at the merge: lead + test); frames 9 files (cut before int9's splits: keep the split files, add only frame actions; FRAMES-MERGE origin; carried-drag containment needs world points). No-bands after ctl; rebase frames onto it; grid; mode filter after frames. Asked the user chat questions 25-30 (mode filter 4, unknown-box mark, the new-words list).
- 16:05 The box: (1) the central-box fragment 'the central boxes were changed since' is log-only (undo_record.rs:937/773; the person sees 16 S90's existing words): no user-facing words, drop it from the words round. (2) swp: the Library window change is CONFIRMED as V1 C1's intended effect: a saved setup from a claimed module carries the claim (applying it restores it), and 10 S11 defines holds as the parts it carries; the swap is explained (Python's own library_swap.py gives our bytes on C1's inputs; CRLF vs LF); 135 leaves classified, 0 unexplained; goldens committed on box/swp -> src/box-swp.bundle. Told the user.
- 16:06 The box: pinfix DONE (box/pinfix 8501cde6b on s2/batch, src/box-pinfix.bundle sha f8dfbc67..., fetched): the box_values pin test reads the committed pin; a separate ignored writer; fail-first. Docs nit: comment lines 71-72.
- 16:09 INT9 DONE (pf9/int9): 5 merges (box post-C 5+6 d1f740f2c with 3 hand files; s2 docs; f8b; f57b; keysfix), compile clean, reds = known + one NEW from 57B (a_reset_after_a_dropped_release_holds_nothing pinned the old rule): the lead rewrote it to 06 S191 on pf9/f57b (a82454dde; map_to_vjoy 63/0 run in j3 = F57/F57B tests now actually RUN and PASS) and merged it (6729440ce); the 2 base guard reds fixed on int9 (c70028191: flow_world.js on page 16's Files; EDFRAME tag renamed). FRAMES workflow DONE (pf9/frames 3c7981285 + apply; read the apply result). The box: central_gates x7 = a fixture missing <macro-default-delay> (fix on box/ctlbeh); no reader change (no legacy). NOBANDS base after WAPPLY.
- 16:10 FRAMES-A done: pf9/frames f3e9f587a (boxes move on screen during a frame drag; Delete takes frames while running; dead code removed; 2 QML + 1 Rust test). Asked the user chat question 31 (Insert > Frame while running: a) the row alone works, S60/S92 name frames as layout). Lead small decision: the empty-selection Delete reason becomes 'Select a box, a connection or a frame to delete.' (at the wiring step). Early compile + frames tests of pf9/frames in j3 (log E:/RustBuild/tmp/frameschk.log).
- 16:13 WORLD MERGE DONE: pf9/t9world e0824d13c (merge e66203246; QML hand-off 904137377; fixes b575d20e8, b6fdda40e, acdf2668a, 4465547e5 Tidy heights, 0ddff165b paused box: no origin, the move sends the drawn point per 3a, e0824d13c fmt). Gaps: WORLD-ABOVE-ORIGIN (an item moved above/left of the origin can't be scrolled to: no bands + top-left start makes it the no-bands writer's), S125-WORLD-WORDING (13 S125/S171 wording: pf9/world2 has 3a's words). Made pf9/t9 (worktree pf9-t9) off pf9/trial9 e4e99e4dc for the final assembly (FINAL-A next).
- 16:13 STARTED workflow trial9-final-a (wf_f91f3fd8-a26): FINALA (Opus) merges int9, t9fix, pinfix, t9world, world2, ctl onto pf9/trial9 in pf9/t9 (pf-conv), fixes the known test-only reds (ROW renumber, startup-mode fixture, lights shape, gate ids, _boxPoint), central box: no per-path item for a joined gate + world-point place; FINALA-C (Opus) check; FINALA-A apply. NOBANDS waits for it.
- 16:16 The box's nobands-ctl-notes.md (central box x no bands): the lead decided its 5 questions all a) as consequences of approved answers (contract LEAD ADDENDUM 3). ctlbeh: the central gates fixture loads now but 7/7 fail (no central box drawn from the fixture's <central-box>): the box is tracing it.
- 16:17 FRAMESCHK: pf9/frames program code compiles (3 lines); only core profile_model/tests_frames.rs has type errors (written without cargo); QML frames pass. STARTED workflow frames-compile-fix (wf_03511f0a-43b): FRAMESFIX (Sonnet, cargo in j3) + Sonnet check.
- 16:17 The box: central box FAULT found end to end: with the fixture fixed (box/ctlbeh c4a38d726, fetched), 7/7 central-gates behaviour tests fail: the editor draws per-path gates and NO central box although <central-box> is saved (the gap is between the model document and the chart JSON in the real program: central_json.rs:135). The box's ctl writer finds the cause with a program-level fail-first test; follow-up delta on s2/central-optin. Lead: FINAL-A goes on (a).
- 16:18 The box: swap goldens DONE (box/swp 7430b2d55, src/box-swp.bundle sha acaea86d..., fetched): library_backend_expected.json (135 leaves by cause) + pack_backend_expected.json (16 places); VM library_owners 18/0, pack_owners 11/0. pcq takes them into post-C 7 with the OSC golden, so post-C 6's three golden reds go green. (The user was already told the Library holds change is confirmed.)
- 16:22 FRAMES compile + tests DONE: pf9/frames 33b3f2938 (test-only: Result alias, fixture <settings>); core frames 16/0, ui frames 6/0, flow_actions_qml 6/0, profile_model 215/0, QML frames pass. Frames are now compiled and run, ready for the merge after no bands. Note: j3's ui build script cache was stale (touch crates/ui/build.rs).
- 16:23 Sent the box GLOSS: glossary rows for WORDS-T9.md (approved 30 a) on box/gloss off 2d460a1f1 -> src\box-gloss.bundle.
- 16:27 The box: central box fault was in the TEST (s2/central-optin ad38974aa, fetched: opened on one control's path; read without details; Pause needed a press): behaviour 7/7 PASS on D:\deploy-ctl. Lead: Pause/Resume/mode switch during a Run must show in the chart AT ONCE (fix job to the box, fail-first, program level); 2 nits. GLOSS done (box/gloss 13becf8e2, fetched): 36 rows; lead correction: the off row is 'All Modes' (as told to the user), re-bundle.
- 16:29 Fetched: box/gloss 39df22cb1 (off row 'All Modes', question 32 a) and post-C 7 bf/stage1-c df502495d (OSC golden, c-plugflake, docs-pass-1, OT-8 move, fragment tool + 101 entries, swap goldens; post-C 6's three reds FIXED; still red: profile_qml, control_api_reference, j3_gate). The two section-8 fragment blocks are already on post-C 7's pages (13 without_unfinished x11; 16 S314 Chain clause): the box deletes the duplicate fragments. Note: 13 S20/S61's clauses were the lead's calls 'to be shown to the user' (they are on the SPEC-PENDING taken-as-recommended list).
- 16:30 Correction: the section-8 blocks (pf8-apisave S20/S61/S69, pf8-convert S314) were NOT on the pages (the lead's count was whole-page). S69 + S314 (user-tagged) applied by the box; S20 + S61 shown to the user (question 33) and approved; the box applies all four in post-C 8 and deletes the fragments. Frames 31 a fix running (workflow frames-insert-running wf_4aeef3bb-533).
- 16:32 STARTED: the box's no-bands RUST CORE (base src\pc-t9.bundle = pf9/t9-nbbase d30865f7a, sha a3501818..., contract + ADDENDUM 1-3 + drafts) and the PC's workflow nobands-qml (wf_a536eaa3-354: NBQML Opus on pf9/nbqml off d30865f7a, against the contract's JSON shape and the box's review\nobands-json.md). FINAL-A: all 6 merges + fmt done (d30865f7a), suites running. The box f8b DONE (box/f8b 950c93174, fetched): 66, 61 (loops::FIX = 01 S271's two sentences; 13 S74 changed), 59 (greyed with 'It is already the first/last binding.'; 16 S21), 65 closed. Nit commit coming.
- 16:33 post-C 8 FETCHED (refs/remotes/box-c8/bf/stage1-c 5162af390): the 4 section-8 clauses applied (13 S20, S61 (question 33 a), S69; 16 S314 Chain clause), both fragments deleted; guards 76/76. Small follow-up: drop the fragment lead-ins; S314 clause gets its [test:] tag.
- 16:34 f8b FINAL fetched (box/f8b abed3671b: + test tags 13 S77, 01 S271; fragment citation). The base red tag 16:1320 is fixed on int9 (c70028191), so it goes at the merge.
- 16:35 The box published review\nobands-json.md (modes; bindings with mode index + tag; one flat central list; boxes[].mode). nbcore Q1 (how Rust learns the grid for next_row/imports): lead decided a) flowEditor.grid.snap {on,size} from QML, in memory only, never saved; core snap_up rounds up (follows the user's approved 'new items land on the grid'; answer 16's program-wide/no-profile-change holds; 13 S169 gets the id). Recorded + reported.
- 16:35 post-C 9 FETCHED (refs/remotes/box-c9/bf/stage1-c 3d978f2a4): lead-ins dropped, S314 clause test tag; guards 34/34. pcq free.
- 16:35 Frames 31 a DONE: pf9/frames 918c1ba89 (Insert menu stays on while running, Action... greyed, Frame works; 16 S60, S92, S338 tagged; Help; QML fail-first; Rust pin). Check: no defect.
- 16:36 Grid to Rust, one design: box/grid declares flowEditor.grid.snap {on,size} (flow_actions.js; set_snap_grid -> ProfileModel::set_new_item_grid, memory only; flow::grid::on_grid rounds drops to nearest, 16 S340); nbcore adds only snap_up for first places (next_row, arrival_shift). NBQML must not add a second sender.
- 16:37 STARTED workflow trial9-final-b-early (wf_5d800043-b27): FINALB (Sonnet) merges box post-C 9 (3d978f2a4), gloss (39df22cb1), f8b (abed3671b), ctl test fixes (ad38974aa) onto d30865f7a in pf9/t9b; compile + suites in j3b; FINALB-C check; rerere records for the real merge.
- 16:38 Sent the box: OCP-T9 (old-code proofs of WORLD-CORE, WORLD2, WAPPLY, F57B, frames tests; bundle src\pc-frames.bundle sha a49a8d2a...) and a read-only accuracy pass on TRIAL9-WHAT-TO-CHECK.md group G (Stage 2) -> review\trial9-check-list-review.md.
- 16:40 qflake FETCHED (box/qflake cd4eea0fc): the queue-full test helper waits for its hold to run (test-only, cfg(test)); fail-first by a probe; 5/5 under load.
- 16:44 Box VM clean-up 4 (the user's rule; lead checked): a) target-swp, target-ocpfix, target-ocp, target-f8b (after 15 min), target-beh5 (debug+release only, ~17.7 GB); target-c kept. Tell the user when done.
- 16:46 Box VM clean-up 4 DONE: D: 18.4 -> 33.3 GB (~15 GB freed): target-swp, target-ocpfix, target-ocp debug; target-beh5 release; target-f8b debug (after 15 min). target-c and in-use folders untouched. Told the user.
- 16:49 The box: a NEW load flake seen once: app library_host::tests::a_library_change_while_a_profile_loads_lands_on_one_profile_whole (tests.rs:214). t9fix traces it with a probe; a test fault -> box/libflake; a real program race -> lettered options first.
- 16:51 OCP-T9 (box): 50 new tests: 33 fail on old, 13 don't compile there (accepted), 4 pass on old (1 proves its real parent; 1 no-behaviour refactor pin; 1 guard; the lead's rewritten 57B test is a guard: 57B is proven by its other two). 2 more being run on the VM (menus rule lines, export_and_import).
- 16:53 FIX-LIST 68 (the box): a REAL race: a Library change meant for one profile could land in memory on a profile loaded at the same moment (core library_profiles.rs apply_one/apply_open check and edit under two locks). Lead: fix a) (check the path inside apply_open's own lock; else write the saved file) on box/libflake; a fix under the check loop (restores the pinned rule), no user question. Tell the user.
- 16:57 Sent the box E2E: behaviour tests for frames, grid, no bands, Show Only a Mode (test/behaviour, against trial 9's deploy; marked where not built) -> src\box-e2e.bundle. FINAL-B merged its 4 pieces (054a3fbac) and is building; NBQML committed 950923b5c (check running); FINAL-A fixed 2 known reds (783063de3, 03abd3458), check running.
- 16:58 FINAL-B early DONE: pf9/t9b 4c9df9f90 (post-C 9 42dbf0b7f, gloss 5c91007bf, f8b 1e5002163 (f8b's lane_title dropped: no owner after the world plane), ctl test fixes 054a3fbac; merge fix 4c9df9f90: Move Earlier/Later rows shownOff only while editing, so no menu opens while running (16 S21; consistent with 49 'no blank menu' and 18 a)). Compile clean. Suite reds UNVERIFIED: workspace 7253/67 because two test runs shared j3b at once: plugin_elite x64 fail 'settings could not be saved (Access is denied. (os error 5))', library_store x2, device_pack restore_import x1 = likely the concurrent runs; the final full suite must run alone. ctl's new guard test needs a claiming fixture (told the box). A checker made an empty poetry venv on C: (7.1 MB, pip only, created 16:57): ask the user before deleting.
- 16:58 The box: Pause/Resume-at-once BUILT (d530e523d: LiveNews::RunChanged; flow_editor_host::live tells each open window; main_run on_activity_changed; no core/engine change; 16 S75/S95/S107-S113 read: a fix) + 988ac85ba (behaviour test without the press workaround; asserts no Pause gate before Pause); fixture commit coming; behaviour re-run on D:\deploy-ctl. Lead: part B suites re-run alone in j3b (log E:/RustBuild/tmp/t9bfull.log).
- 16:59 The user: "approved as recommended" (question 34 a): the lead deleted the stray empty venv C:\Users\Stacie\AppData\Local\pypoetry\Cache\virtualenvs\gremlin-platforms-8APMvfeE-py3.13 (7.1 MB, pip only, made by FINALB-C at 16:57); the project venv joystickgremlin-4UY8FelE-py3.13 untouched. The box's e2e-modefilter asks how tests read the editor's chart data (no read key exists; window.read details has no dim/opacity): asked the user question 35 (spec 13 change).
- 17:02 FINAL-A DONE: pf9/t9 d97ff1e4c (merges 02381792b int9, 4ac1d70bd t9fix, 93d697fa2 pinfix, fe9ea0986 t9world, ad1bf7acf world2, 264afcd1f central-optin (world_origin turn removed; a joined gate has no item); fixes d30865f7a fmt, 783063de3 tests_central at ROW 108, 03abd3458 _boxPoint; d97ff1e4c map gap). Suites: ws 7308/9, ui 1955/2, app 1820/4, qt_tools 9/0; QML 47/47; guards 20/20. NEW reds (2a arrival): core device_pack restore_import (import lands 20 up), app library_store x2 (Swap autosave Make Active lands below). Lead decisions: 13 S171 + S125 clause follow 3a (the drawn point) (to the box's nbcore); arrival_shifts must pass the drawn heights (nbcore); box.move must refuse a joined path gate id + guard test (ctl). Asked the user: 36 (does a same-profile configuration, the Swap backup, keep its places?), 37 (is a central box selectable? 16 S72 says a click selects nothing).
- 17:07 ctl Pause/Resume-at-once FETCHED (s2/central-optin 3175fc1a2: d530e523d program fix, 988ac85ba behaviour test without the press, 3175fc1a2 claim-seam fixture): central gates 7/7 with no press. Follow-up asked (a): Run while paused calls run_changed + a wiring test + drop-based unwatch. box/ctl-gatemove (joined gate box.move refusal) on 22d5692b0 coming.
- 17:09 OCP-T9 COMPLETE: 52 tests: 35 fail on old, 13 don't compile (accepted), 4 pass (explained); the last two (menus rule lines; export_and_import_carry_the_flow) fail on old. Box VM clean-up 5 (the user's rule; lead checked): D:\target-ocpt9 (8.6 GB, debug+release, after 15 min). e2e tests: grid passed check; frames/no-bands/mode filter small fixes, then bundle.
- 17:09 box/e2e FETCHED (536fa0735, sha 5043a33b...): test_flow_frames.py (8), test_flow_grid.py (7), test_flow_no_bands.py (8), test_flow_mode_filter.py (8), one seam chart() = window.read(title)['flowEditor']; nothing run yet (features not built). Not covered by the API: dim click/drag, real Ctrl-drag, Library drop (QML tests).
- 17:12 NOBANDS QML DONE: pf9/nbqml 950923b5c + b135cea7a (FlowItems one layer; FlowModeTag one owner; central Repeater moved; drops send their point, Rust takes the status bar's mode; flow.insert keeps its clamp at 0; FlowBox value line QtRendering (S335); test_flow_editor_ids pins _boxPoint). Check defect fixed: the tag no longer lifts the found frame into the row above (P05b); the frame's top line passes behind the tag. Lead decision: keep a) (the approved picture's tag position; a look detail). Small open points for the wiring step: a found path brought to the view's top can cut its tag; box culling ignores the tag's room; the Help still says 'lane'; WORLD-ABOVE-ORIGIN.
- 17:13 STARTED workflow trial9-final-c (wf_b9a2df69-15b): FINALC (Opus) merges pf9/nbqml b135cea7a + pf9/frames 918c1ba89 onto pf9/t9 22d5692b0 in pf9/t9c (j3), wires the frames hooks (frames layer first at world 0,0; movedPlace for every item; containment in world points; frames never dim), the Delete reason; FINALC-C; FINALC-A.
- 17:14 Box VM clean-up 6 (the user's rule; lead checked): D:\target-c debug+release (46.3 GB) after 15 min: post-C 9 is the last bf/stage1-c batch; later fixes go onto the trial 9 line. Three box jobs were waiting on VM disk (s2beh's release build, libflake's checks, flowread's cold debug build). flowread's box side done (56041c9b8 test, 109315d03 feature).
- 17:15 Box VM clean-up 6 DONE: D:\target-c debug+release cleared; D: 17.8 -> 59.7 GB (~41.9 GB freed). flowread and s2beh stay on the VM (warm trees). Told the user.
- 17:15 The user: "its not my rule" about the box's VM clean-up: it was the box's proposal the user approved (~14:30, "a"); call it "the clean-up rule you approved" (memory updated).
- 17:16 The user: "irs yours. remember you are the one who deciddes if you need it": the box's VM clean-up rule is the LEAD's (I decide whether the data is needed; the user is told afterwards). Memory updated.
- 17:17 The box: tst_flow_setup_panel's last case is a teardown timing race (an animation driver still running), shown whenever FlowGuides.qml is in the folder; lead: a) a test-only fix on the box (box/panelflake).
- 17:17 BEHT9B (behaviour on part B's deploy): 341 passed, 12 failed, 7 errors: central gates 4/7 now (3 red: another_mode..., pause_draws... (needs the Pause-at-once fix d530e523d, not in t9b), nothing_of_the_box_is_saved...; ctl's 7/7 run was on its own deploy with all its fixes); the 16 s2beh reds unchanged (the box fixing). Re-run on the final build.
- 17:19 The user: "you can run compile jobs as well. are you? and if you are not, why not?" Honest answer: no compile had run since 17:11 (the lead waited for the box's no-bands core instead of starting independent compiles). STARTED: release build + deploy of pf9/t9 22d5692b0 in pf-conv then the behaviour suite (t9_release.sh, log E:/RustBuild/tmp/t9rel2.log); workflow ctl-merge-t9d (wf_e149cb26-738): CTLMERGE (Sonnet) merges s2/central-optin 3175fc1a2 onto pf9/t9 in pf9/t9d (4 conflicted Rust files), compile + tests in j3b. FINALC compiles in j3 next.
- 17:22 The user: "is there work that can be done in parrallel? or is eveything left coding? what about prep work etc?" STARTED workflow modefilter-qml-and-help (wf_e256488c-1c6): MODEQML (Opus, pf9/modeqml off pf9/nbqml: Show Only a Mode's QML against the contract's names dim/modeFocus/setModeFocus) + HELP9 (Sonnet, pf9/helpt9 off pf9/frames: Help for no bands, mode tags, Show Only a Mode), each + check. The box: Show Only a Mode's Rust side queued after nbcore. Lead: trial 9 scripts written (E:/RustBuild/stage1-trial9-build.sh, stage1-inst-t9.sh, scratch postbuild-s1-trial9.sh with a step 8 behaviour suite; WT defaults to /e/RustBuild/wt/pf9-t9final); copies in claude/plans/2026-12-24-pc-lead-tools/.
- 17:24 Fetched: box/ctl-gatemove 2a33f8177 (joined gate box.move refusal 'That gate is part of a central box.' + guards), box/panelflake 7467bc558 (setup panel teardown). Central gates on t9b alone: another_mode passes (order/timing in the full run); nothing_saved fails because the save adds world-plane first places (<place> per binding), not the central box: the box fixes the test (strip places; no <flow-layout>/<central-box>) -> review\ctl-t9b-failures.md. Words list: + 'That gate is part of a central box.', + 'Select a box, a connection or a frame to delete.'.
- 17:26 panelflake FINAL fetched (box/panelflake 00e4a253b: cleanup() waits for the window teardown; the old wait(50) removed). target-ocpt9 not cleared (D: at 57 GB; the box clears it when room is short; approved).
- 17:27 GRID DONE (box/grid a4a400880, src\box-grid.bundle sha 5b20c6ec..., fetched; 9 commits, 35 files): View > Show Guides (Ctrl+;), Clear Guides, Grid > Show Grid (Ctrl+') + Size, Snap to Grid (Ctrl+Shift+' / Ctrl+"), Snap to Entities (Ctrl+Shift+; / Ctrl+:); program-wide, defaults on, 8; guides saved as <place guide=...> (History skips), Undo 'Add/Move/Delete Guide', 'Clear Guides'; 10 ids incl. flowEditor.grid.snap; 16 S59, S339, S340, 13 S169, S171. Lead calls: drops follow 07 S142 (Ctrl skips snapping); the pending box's first place has one owner (nbcore's next_row); Ctrl read as in the Mapping Editor. New words listed. S339/S340 renumber at the merge if taken.
- 17:28 STARTED workflow grid-merge-t9g (wf_469dab5e-ca7): GRIDMERGE (Sonnet) merges box/grid a4a400880 onto pf9/t9 22d5692b0 in pf9/t9g, compiles in s2-ui2 (the 4th warm folder), grid tests; check. Running on the PC: FINALC (j3), CTLMERGE (j3b), release+behaviour of t9 (pf-conv), MODEQML + HELP9 (no cargo).
- 17:29 BEHT9 (behaviour on the final branch so far, E:/RustBuild/t9-deploy): 342 passed, 11 failed, 7 errors: central gates 5/7 (another_mode now passes; pause_draws needs d530e523d (CTLMERGE); nothing_saved = the first-places test seam the box fixes); the 16 s2beh reds unchanged (the box fixing). Nothing new.
- 17:30 ctl Pause follow-up FETCHED (s2/central-optin b50d7af6d: Run while paused tells the window; wiring test; drop-based watch for tests; fail-first). Asked: make the wiring test exact (serial/test-only sink). Merge b50d7af6d (+ tighten delta) after CTLMERGE.
- 17:32 FIX-LIST 68 DONE (box/libflake 96e195f48, fetched): apply_open checks the open path inside its own lock, else apply_saved(path); fail-first core + app (a real load in the gap); library_host race 5/5 under load. Plans/audits README index lines added for today's files (26136acd8). STARTED workflow trial9-prep-2 (wf_1c6d1057-aaa): MAPCHECK, WORDS2, CHECK9B.
- 17:33 Sent the box e2e2: behaviour tests for 37 a (central box selectable; Delete splits) and 36 a (Swap backup keeps places; another profile lands as a block; Restore Import keeps) -> src\box-e2e2.bundle.

## 27. COMPACTION HAND-OVER, PC clock ~17:35 (2026-12-24): read this first (supersedes 26's "next")

**Where we are:** trial 8b is INSTALLED on the user's PC (14:37) and was CHECKED (what-to-check list filled,
claude/audits/2026-12-24-trial8-what-to-check.md); its faults became FIX-LIST 56-68, all fixed (see below).
Trial 9 = "move to stage 2 ... test the full product" + everything the user added today. The user: "then include
the labled frames as well. wait until its all done before we build it." => NO trial 9 build until EVERY piece below
is merged, compiled and tested. Every answer of the day: claude/plans/2026-12-24-questions-1525-world-core.md
(1-37, all "approved as recommended"; clock note: its times ran ~70 min ahead). Prep files:
claude/plans/2026-12-24-trial9-prep/ (merge dry run, NOBANDS-CONTRACT.md + addenda 1-3 + ANSWERS,
MODEFILTER-CONTRACT.md, SPEC-DRAFTS-T9.md, TRIAL9-WHAT-TO-CHECK.md (box-checked), WORDS-T9.md (approved 30 a),
WHATSNEW-T9-DRAFT.md, ocp-t9.md). Scratch copies of the same in E:/RustBuild/tmp/check-stage1/.

**The final line:** pf9/t9 (worktree E:/RustBuild/wt/pf9-t9) at 22d5692b0 = final A (int9 [fix round 57/57B,
58, 60, 62-64, 66, keys, gestfix; box post-C 5+6; s2 docs; f8b 66] + box t9fix + pinfix + the world plane
(pf9/t9world) + world2 (2a/3a) + central-box opt-in 63bc19484, world_origin turn removed, joined gate has no item;
fixes 783063de3, 03abd3458, d97ff1e4c) + final B early (box post-C 7-9, glossary 39df22cb1, f8b 59/61/65,
ctl test fixes ad38974aa; merge fix 4c9df9f90) + qflake. Compiles clean on all 4 clippy lines. Clean suites on
t9b (= the same minus FINAL-A's 3 commits): ws 7313/7, ui 1958/2, app 1822/2, qt_tools 9/0, QML 47/47.
Known reds left: library_store x2 + device_pack restore_import (=> 36 a, nbcore), tests_central_optin guard
(=> 3175fc1a2), profile_qml (OLD). Behaviour on t9-deploy: 342/11/7 (central gates 5/7; 16 s2beh reds).
Bundle for the box: src\pc-t9-final.bundle (d30865f7a..22d5692b0).

**Running now (never stop them; each reports):**
- PC workflows: trial9-final-c (wf_b9a2df69-15b: FINALC Opus, pf9/t9c = t9 + pf9/nbqml b135cea7a (no-bands
  QML) + pf9/frames 918c1ba89 (labelled frames, 31 a) + the frames hooks wired; j3); ctl-merge-t9d (wf_e149cb26-738:
  CTLMERGE, pf9/t9d = t9 + s2/central-optin 3175fc1a2 (Pause/Resume at once); j3b); grid-merge-t9g
  (wf_469dab5e-ca7: GRIDMERGE, pf9/t9g = t9 + box/grid a4a400880; s2-ui2); modefilter-qml-and-help
  (wf_e256488c-1c6: MODEQML Opus on pf9/modeqml off pf9/nbqml, Show Only a Mode QML against the contract's names
  dim/modeFocus/setModeFocus/flowEditor.show.mode/allModes; HELP9 on pf9/helpt9 off pf9/frames, the Help for no
  bands/tags/mode filter); trial9-prep-2 (wf_1c6d1057-aaa: MAPCHECK -> MAP-CHECK-T9.md, WORDS2 -> WORDS-T9b.md
  (new words since 30 a: ASK the user to approve them), CHECK9B -> updates TRIAL9-WHAT-TO-CHECK.md and
  WHATSNEW-T9-DRAFT.md in E:/RustBuild/tmp/check-stage1/).
- Monitors: PC UTILISATION (util_monitor.sh, task bwr0y2rnr) and SLOT-CHECK (scratch 919146358888/
  slot_check2.py, task b98ba2gns; reads Z review\box-load.md and READY-QUEUE.md); re-arm each every 30 min.
- The box (bridge:session_019nw5XxvFxnXPWh3C7nd3pd): nbcore (no-bands RUST core on box/nobands-core, + 36 a
  (the Swap's automatic backup and Restore Import keep places), 13 S171/S125 per 3a, arrival heights, snap_up;
  then the mode-filter RUST side queued: dim, modeFocus, setModeFocus); s2beh (the 16 Stage 2 behaviour reds;
  question 23 a: a "value" arg type); ctl (37 a: a central box selectable, Delete splits; the wiring test made
  exact); flowread (35 a: window.read's flowEditor key; FRAMES-API-READ stays open for the wiring merge);
  grid's drop/Ctrl change (07 S142); e2e2 (behaviour tests for 36 a, 37 a). Box VM disk: clean-up rule is the
  LEAD's (I decide whether data is needed; the user is told after); target-ocpt9 approved, not yet cleared.
- FETCHED box pieces waiting for the merge: box/grid a4a400880 (in GRIDMERGE), s2/central-optin b50d7af6d
  (3175fc1a2 in CTLMERGE, then b50d7af6d + the tighten delta), box/ctl-gatemove 2a33f8177 (+ d96606e9b
  nothing_saved test fix), box/panelflake 00e4a253b, box/libflake 96e195f48 (FIX-LIST 68), box/e2e 536fa0735
  (31 behaviour tests for frames/grid/no bands/mode filter; read through chart() = window.read flowEditor).

**Next, in order (the ready queue: scratch 919146358888/READY-QUEUE.md):**
1. As FINALC lands: one writer for the 3 small no-bands QML gaps (WORLD-ABOVE-ORIGIN: items above/left of the
   origin must be reachable; a found path at the view's top cuts its tag; box culling ignores the tag's room).
2. When nbcore lands: merge nbcore into pf9/t9c, then CTLMERGE's t9d, GRIDMERGE's t9g (the pending box's first
   place: nbcore's next_row is the one owner; chart.rs:918's snap goes), the ctl follow-ups, gatemove, panelflake,
   libflake, flowread, e2e, then MODEQML + the box's mode-filter Rust, HELP9. Renumber any S-number clash
   (frames S336-S340, grid S339/S340). Apply map fragments (MAP-CHECK-T9.md). Compile, full suites ONE run at a
   time (two runs at once broke plugin_elite), QML, guards, behaviour incl. the e2e files.
3. Then: tools/control_api_reference.py --refresh; DRAFT-next.md lines from WHATSNEW-T9-DRAFT.md; the words
   round 2 (WORDS-T9b.md) to the user; set WT=<final worktree> and run E:/RustBuild/stage1-trial9-build.sh,
   postbuild-s1-trial9.sh (scratch 386170182178; it has a behaviour step 8 and the fixed tour test),
   stage1-inst-t9.sh (installer to E:/RustBuild/installers/trial9/). Install only when the user says (they
   said for 8b "install trial 8b when the checks pass"; ask for 9), backup first (stage1-backup.ps1).
4. After the install: the live check with the check list, plus FIX-LIST 6/56 (the Keyboard Shortcuts keys) on the
   real window, item 53 (Stage 2's Library drag) live, item 50 (the main window stays behind) with the user.

**The user's rules today (memory has them):** plan with the user before any NEW change; first line of a reply
says when the user's message answers a question ("That answers question N ..."); one subject per message;
questions numbered, recommended a), with effort; no wrap_up buttons; keep both machines loaded (the user asked
twice: run compile jobs and prep in parallel, never idle-wait); the clean-up rule is the LEAD's; never 'poetry run'
on C: (a checker made a venv there; deleted at the user's word).
- 17:35 trial9-prep-2 DONE (copies in claude/plans/2026-12-24-trial9-prep/): MAP-CHECK-T9.md (fragment tool refuses pf8-api2.md block 4: a stray blank line; README S counts behind (2316 vs 2321); t9c adds frames as S341-S345 + D-16-FRAMES; grid S339/S340; D-16-NO-BANDS block not yet written (nbcore/SPEC-DRAFTS must add it); helpt9 carries an old frames copy numbered S336-S340: keep only its Help change at the merge; box-e2e needs section 11 lines); WORDS-T9b.md (32 rows for the user's words round 2; clashes: the glossary's mode tag 'Mode Combat' vs the picture's 'Combat'; the status bar wording for Show Only a Mode undecided; 'Snap to Grid's grid' label odd); TRIAL9-WHAT-TO-CHECK.md + WHATSNEW-T9-DRAFT.md updated (answers 31-37, grid menu, Pause at once, 68, e2e marks). Living documents: hand-over 27, newest-handover memory, MEMORY.md trimmed (23.4 KB), to-do 265-268, timings rules rechecked, plans/audits README index lines; the program README/AGENTS.md need no change (no Flow Editor text).
- 17:36 box/grid updated to 15d098b6e (fetched): a Setup drop with Ctrl held keeps its point (the drag payload's snapOff); an Action Library row always snaps (Qt's drop event has no keys: known limit GRID-DROP-CTRL in S340). Merge these 2 commits onto pf9/t9g after GRIDMERGE.
- 17:37 NOBANDS CORE bundled by the box (box/nobands-core 7954723e5, fetched; 55 files; core 2849/0, ui 1752/14 = base + 1 load flake; app tests on the VM); Opus check running: DON'T MERGE until its verdict. Lead answers: Q1 a (a plain import lands as a block; a Restore Import step keeps places), Q2 a (negative drop = no point, gap NOBANDS-NEG-DROP; put to the user later with WORLD-ABOVE-ORIGIN). Load flake test fix to the box. Sent the user WORDS-T9b.md with questions 38-42.
- 17:40 STARTED trial9-parallel-prep-3 (wf_7dda585e-835) at the user's 'is there work that can be done in parrallel? ... what about prep work etc?': NBDRY (dry-run merge of nbcore 7954723e5 onto pf9/t9c in pf9/nbdry, compile in pf-conv, targeted tests), MAPDOCS (pf9/t9map: pf9-api2 blank line, D-16-NO-BANDS block, e2e section 11 fragment), WHATSNEW (pf9/t9wn: DRAFT-next.md lines with the 38-42 words); Sonnet checks of the docs. WORDS-T9b.md copied to the box's review folder for 42 a (box/gloss: 38 a done 8392249bd). Util monitor re-armed (bhi05ja9a).
- 17:41 FETCHED box/gloss 7ec7d01dd (words round 2 in the glossary; row 28 left until HELP9's Help says 'dimmed' per 40 a).
- 17:43 CTLMERGE done (pf9/t9d e18b8358c: central-optin 3175fc1a2 merged keeping t9's RunState live news; main_run's on_activity_changed now sends it; ui flow_editor_window 168/0, app flow_editor_host 10/0, lights 32/0; Sonnet PASS). STARTED ctl-merge2-t9d (wf_afb39517-d2e, Opus + Sonnet check): b50d7af6d, ctl-gatemove 2a33f8177, libflake 96e195f48, panelflake 00e4a253b, s2beh 8337ab57f onto pf9/t9d in j3b. Fetched box/grid 0dad3118e (41 a), box/e2e2 17e193f62, box/s2beh 8337ab57f.
- 17:50 GRID line: pf9/t9g ee40e0087 (= GRIDMERGE 56e06d657 + box/grid 0dad3118e + a merge fix). Compile clean (fmt + 4 clippy, s2-ui2); QML grid/snap/setup_panel/canvas 5/5. LEAD SLIP: my first merge commit 8d3dc4abb left conflict lines in test/qml/test_qml_pieces.py (my CRLF-blind regex didn't match and I didn't re-check); caught by the QML run, fixed in ee40e0087. Lesson: git grep for conflict markers before every merge commit. Fetched: box/scanfix e038ba643, s2/central-optin cb2168d0d (tighten delta; adapt to RunState names), box/gloss 3f474c808 (43 a).
- 17:53 Merged box/flowread f434b3177 onto pf9/t9g (de823f331, clean; compile check running). Box had 11 free helpers: gave it e2e3 (word guards + check-list e2e lines) and apifix (box.value.check error pass-through; wait.until state), base src\pc-t9g.bundle de823f331.
- 17:57 STARTED trial9-parallel-prep-4 (wf_178c214c-537) at the user's 'is there work that can be done in parrallel? ... prep work etc?': RELG (release build of pf9/t9g in pf-conv/release -> t9g-deploy, behaviour suite + box/e2e test_flow_grid.py), FMPLAN (FINAL-MERGE-PLAN.md conflict map), PKGCHECK (PKGCHECK-T9.md: deploy/installer carry the new QML files, drop FlowLane), PICPREP (PICTURE-COMPARE-T9.md). Outputs in E:/RustBuild/tmp/check-stage1/.
- 17:57 prep-3 DONE: NBDRY (pf9/nbdry e9b4751eb = t9c 4107ded5a + nbcore 7954723e5: 2 conflicts (chart.rs doc+bounds keeps frames' grow_bounds; page 16 S60 + decision tables), no merge fix, clippy clean x4; core flow 63/0, frames 6/0, ui flow_editor 178/1 (tests_central_optin one_controls_view: fails on t9c alone; fixed by the box's ctl test on t9d), app library_store 28/0, restore_import 1/0, QML 48/0). MAPDOCS pf9/t9map af80fe2a4 (+ D-16-NO-BANDS.md block outside the repo: the fragment tool can't carry section 12; 3 other fragments make --check refuse: final-merge items). WHATSNEW pf9/t9wn ac9ef6ce0 + the lead's fix da6719db0 (3 check defects).
- 18:02 modefilter-qml-and-help DONE: MODEQML pf9/modeqml a466a2aac (Opus 39 min; tst_flow_mode_dim 9 + tst_flow_mode_menu 7; flow_view_memory.js new; check PASS), bundled to the box (src/pc-modeqml.bundle) for its Rust side. HELP9 pf9/helpt9 c82fae349 (check's one defect 'Fade Highlights does not exist' was false: it grepped mem/tools; S59 has it). Final-merge Help fixes queued: faint->dimmed (40 a), status bar example (39 a), 2 long Frames sentences, take only Help files. Q44 answered b (keep the zoom; to-do 269). STARTED lead full suites on pf9/t9g in s2-ui2 (t9g_full.sh, ~12-15 min).
- 18:04 prep-4 DONE: RELG (pf9/t9g release 2m51s, deploy t9g-deploy; behaviour 341/12/7: the same as t9 + central_gates another_mode (the zoom cause); box/e2e grid 5/2: profile written at byte 387 + a Snap-off drag still on a grid -> box traces); FMPLAN (FINAL-MERGE-PLAN.md: t9g 10 conflicts keep both; t9d none; nbcore 7 incl. guides.rs add/add + snap_up/on_grid duplicate -> box merges pc-t9g in its fix round, flow::grid owns rounding (lead); modeqml already = nbqml in t9c? CHECK: modeqml a466a2aac has new commits); PKGCHECK (packaging picks up qml/ by folder; edits: test_sharp_text FlowLane entry, FlowLane test files, map entries); PICPREP (postbuild never runs the Binding Flow compare; no recipes for mock-1/mock-2, Stage 2 09-11; weak verdict). STARTED trial9-picture-compare-prep (wf_65f479fc-d62, PICFIX Opus + check).
- 18:06 CTLMERGE2 DONE (Opus 22 min + Sonnet PASS): pf9/t9d 33b3942ae (b50d7af6d, ctl-gatemove 2a33f8177, libflake, panelflake, s2beh 8337ab57f; live.rs ported onto RunState; generated API files kept ours -> regen at the end). ui 267/0, core 290/0, app 172/2 (library_store x2 = the known place drift that nbcore ab37b1908 fixes), QML 48/0, test_temporary_code J3-gate base red. Note: an open editor hears Pause/Resume twice in a real Run (engine_input + on_activity_changed; harmless, no redraw on the second). Lead then merged s2beh 8c547afd4 + scanfix e038ba643 (b4f27b686); compile check + release build + behaviour on pf9/t9d running in j3b (t9d_release.sh).
- 18:07 Box VM disk: target-ocpt9 debug\ cleared (D: 32.8 -> 40.1 GB); lead OK'd clearing D:\target-grid (10.3 GB, old grid writer target; grid fixes use target-gridfix). Corrected the box again: the clean-up rule is the lead's. Grid reds early read (unverified): the drag didn't move at all; byte 387 = world-plane first places (test-side, like nothing_saved).
- 18:13 STARTED trial9-parallel-prep-5 (wf_b992cd46-df5) at the user's third 'is there work that can be done in parrallel? ...': STAGE (pf9/t9s = t9g + t9d + gloss + e2e + e2e2 + sharpfix + saveflake; compile in pf-conv, no suites), HELPFIX (pf9/helpt9: merge t9g's Help, faint->dimmed 40 a, status bar 39 a, 2 long Frames sentences, 37 a lines; Sonnet check), MAPFIX (pf9/t9map: pf9-engine2 block 3 -> paste file, pf8-histflake + s2-edit-decl duplicates removed). Fetched box/saveflake 917d27413, box/sharpfix 0944813b4 (FlowBox value text Qt rendering: real blur fix). Trial 8b has NO press-to-find zoom-out (built from e4b1c5eb3 14:06; 9fcebd70d is 14:26): check list line E4 added for the user's own look on trial 9.
- 18:15 GAPS (WORLD-ABOVE-ORIGIN per S104 grow up/left, found-path tag room, culling tag room) given to the BOX (its helpers free; PC writers busy) on src/pc-t9c.bundle 4107ded5a; NEG-DROP after nbcore. Fetched box/e2e3 a279d0893 (5 word guards + 32 check-list tests; 11 rows not API-drivable). FINALC-A still applying its check (FlowCanvas/frames files) and waiting for the lead's test slot.
- 18:18 Fetched s2/central-optin c3987a648 (complete central_gates test, 7/7 on the VM). Gave ctl the last central-box merge: box/t9d-ctl off src/pc-t9d.bundle b4f27b686 (+ c3987a648 with cb2168d0d adapted to RunState, + ctl-gatemove a1dbff6f6/d96606e9b). Grid ui test line: reproducible compile failure = a stale core build in s2-ui2 (core not rebuilt after the grid merge); touched core lib.rs and re-running.
- 18:19 Grid line ui tests (core rebuilt): 1965/2, both known (tests_central_optin one_controls_view: fixed on t9d; profile_qml OLD). The full run's ui line had linked a STALE core build (no flow::grid) in s2-ui2 although clippy passed: the full-suite scripts now touch core/src/lib.rs first (as the stage1 build scripts do). pf9/t9g full suites: ws 7332/5, ui 1965/2, app 1823/2, qt_tools 9/0, QML 49/0: all reds known.
- 18:20 prep-5 DONE: STAGE pf9/t9s 99b28ed24 (6 clean merges, clippy x4, QML 50/0); HELPFIX pf9/helpt9 0a49f4292 (+ merge of t9g 55958b5f4; Sonnet PASS; new Help words go to a words round 3 before install); MAPFIX pf9/t9map f5aaa10f1 (fragment tool passes). Final merge is now: t9c (FINALC) + t9s + box/t9d-ctl + nbcore (fixed, with t9g in) + modeqml + helpt9 + box/gaps + e2e3 + t9map + t9wn + mode-filter Rust + apifix + the grid e2e fixes.
- 18:20 FINALC DONE (wf_b9a2df69-15b, 66 min wall): pf9/t9c 820fbc777 (nbqml + frames + hooks; frames renumbered S341-S345; Delete's reason with frames; FINALC-A: Insert > Frame below the lowest item 7bfcfd24d, inner frames in inside d9fbe9d59, record commit for fb92d5092's missing lines). Known reds only (one_controls_view, tst_flow_setup_panel driver, J3 gate, map coverage until fragments apply). Lead decisions on its 2 questions: 1 a (keep history, the record commit stands), 2 a (test_spec_line stays as is for merges). Left for the core merge: build_with keeps frames + grow_bounds; frames rely on Chart.items + Laid::saved_places; frames above/left of origin join WORLD-ABOVE-ORIGIN (box/gaps). NEXT: the final merge part 1 (FINALM) onto pf9/t9final.
- 18:22 t9d behaviour (release of b4f27b686): 358 passed, 2 failed (central_gates another_mode + nothing_saved: both fixed in the box's coming box/t9d-ctl), the 16 s2beh reds GONE (was 342/11/7). Grid e2e reds = test faults (byte 387 = first places; the third drag grabbed the value line, which opened the value editor): box fixing the tests. STARTED FINALM (wf_54fe30c2-962: final merge part 1 on pf9/t9final = t9c + t9s + modeqml + helpt9 + e2e3 + t9map + t9wn + cleanups; Opus + Opus check + apply; j3) and lead full suites on pf9/t9s (pf-conv). Asked the user question 45 (a drag that starts on a value line also opens the value editor).
- 18:24 Q45 a (the user): a press that turns into a drag only moves the box; a value opens on a click. Given to the box as valuedrag on src/pc-t9c.bundle (refreshed to 820fbc777).
- 18:25 PICFIX DONE (wf_65f479fc-d62, Opus 20 min + Sonnet PASS): picture tools in scratch 386170182178/pictures: stage1 mode (test_piccmp_stage1 + new test_piccmp_t9: Stage 2 pictures 09/10/11 + NEEDS T9 mock-1/mock-2 + user-eyes shots), strict verdict piccmp_verdict.py, EXPECTED-DIFFS trial 9 section, postbuild step 7b (420 s). Smoke on t9g: PASS with --allow-needs (167 s), FAIL without (as it should). Differences found vs approved picture 11 (Action Library window): no 'Use in Flow Editor' button, 'Built-in flows (9)' vs 10, 'Hold to repeat a key' is one Macro box (picture: Map to Keyboard + Wait); picture 09's 'It tests the mode Landing' row not reproduced. -> trace job TRACE11.
- 18:29 FOUND (by the box's valuedrag writer): spec/stage2-answers (59 commits: Stage 2 answers, 16 S318-S334, words round W1-W92 tags, spec passes 3-5) and spec/pass6 (48 commits) were NEVER merged into the trial 9 line (pf9/t9 defines S300-S317 + S335-S338 only). STARTED trial9-spec-merge (wf_1a05c5f5-cf0, SPECMERGE Opus + Opus check) onto pf9/t9spec off t9c 820fbc777. valuedrag spec -> b (S324 wording in findings; lead applies at the merge). The user wants the 4 picture differences drawn side by side ('these i will look at to see if they need to be done vs the current program ... use the grapics kit the box ...'): sent the box the approved pictures + the program's shots (review/pic-compare-t9/); no fix until the user compares; TRACE11 keeps running to explain each.
- 18:33 STAGING pf9/t9s results: full suites ws 7345/4, ui 1973/1, app 1828/2, qt_tools 9/0 (ALL reds known: library_store x2 + restore_import = nbcore fixes; profile_qml OLD); behaviour 362/42/8: every failure in a file for a piece not on t9s (frames 8, central_select 8, mode_filter 8+8 err, no_bands 9, swap_backup 4) or fixed by a fetched branch (central_gates 3 -> box/t9d-ctl; grid 2 -> box/e2e b082f433b). No unexpected red. Trace of the picture differences: 1 GAP (Use in Flow Editor, q46), 2+3 superseded by the user's own decisions, 4 recipe (fixed in test_piccmp_t9.py: the flow now tests the mode Landing), extra UNCLEAR (q47). Box redrawing picture 11 (36 a).
- 18:40 The user: 'agreed' = 50 a + 52 a. Memory picture-compare-before-install rewritten (the program's accepted screens are the standard; a difference pauses the install). STARTED match-program-spec-and-pictures (wf_ae02f1f1-4cc): SPECMATCH (draft SPECMATCH-T9.md: S164, S189, 13 S179, S194/S196, S99, S209 note, D-16-PROGRAM-IS-THE-STANDARD, to-do 270 list) + PICFIX2 (Opus: picture-standard folder, take/accept/reject, masked compare, PAUSE verdict + installer stop, NEW-STANDARD first run; throwaway smoke). Fetched box/gaps aea679ede, box/apifix 1af73c9d3 (lead keeps the wait.until last-slice change). nbcore re-check: one blocker (window.read expected lanes) being fixed; S99 first-place line = 51 a.
- 18:42 STARTED trial9-stage2-premerge (wf_1405bc5f-a1a): PRE-C (Opus) pf9/t9c2 = t9c + box/gaps + box/valuedrag (QML; valuedrag and FINALC-A frame code moved onto gaps' world<->content helpers where they map pointer positions); PRE-S (Sonnet) pf9/t9s2 = t9s + box/t9d-ctl + box/apifix + box/e2e b082f433b (compile in pf-conv, targeted tests). Part 2 then merges t9c2 + t9s2 + nbcore + t9spec + mode-filter Rust instead of 8 separate branches.
- 18:45 The box was near idle (1 of 14 helpers; the user asked it why it wasn't asking for work). Gave it ORIGINFIX (GRID-ORIGIN, FRAMES-ABOVE-ORIGIN), REDS (3 long-standing reds: trace, test fixes, program faults to the lead), E2E4 (negative world point, 51 a, apifix, 49 b/47 as is, A3 from repo fixtures).
- 18:50 nbcore READY: box/nobands-core a7e14ab94 (fetched; chart read on the no-bands chart, reference regenerated, 51 a S99 line + test; core 2861/0, ui 1762/13 base). Box started the mode-filter Rust on it; 37 a after.
- 18:51 REDS: tst_flow_setup_panel's red = box/panelflake (already on t9final); tst_shortcut_list_bar 'Ctrl+W' = a PROGRAM fault (key column from a separate TextMetrics, 1 px narrow -> wraps): lead a) fix on box/redshortcut (FIX-LIST 6/56's own aim; faults aren't 'matched'). Fetched box/e2e4c b5987bcaf.
- 18:54 USER CORRECTION (~18:53): 'why is this not shared? you have been puttin this on the box and not you. this is questionable.' / 'You had the box run all of these and the pc for none. so why cant both boxes run them? what do we have to do make that happen?' Memory pc-shares-coding-and-builds.md saved. Changes: PC took 37 a (pf9/central-select off a7e14ab94, wf_2427d373-ac1: Opus + Opus check + apply; ctl stood down); PC runs full suites on the box's no-bands core (NBFULL, s2-ui2) and the box's new e2e tests on t9s-deploy (E2ECHK, worktree pf9-e2echk = t9s + e2e3 + e2e4c + e2e4w + e2e4a3); from part 1 on, full suites split by line VM (workspace + ui) / PC (app + qt_tools).
- 18:55 PRE-MERGES DONE (13 min wall, both Sonnet checks PASS): pf9/t9c2 5b95fdff7 (gaps + valuedrag + Insert > Frame drawing area on the world<->content helpers: FRAMES-ABOVE-ORIGIN closed, new failing-first QML test; QML 49/0); pf9/t9s2 bb24df83f (t9d-ctl + apifix + e2e fixes; clippy x4 clean; targeted tests all green incl. one_controls_view). Started release + behaviour of t9s2 (j3b). Told the box ORIGINFIX = GRID-ORIGIN only.
- 18:56 E2ECHK (the box's e2e3/e2e4* on t9s-deploy): 21 passed, 10 failed, 19 errors; 11 setups = a FIXTURE fault (the shared fixture saves an unfinished Map to Keyboard / Play Sound -> save refused by design, 13 S20/S61) -> box fixes e2e3; the rest expected on t9s (mode filter, no-bands core, apifix not on t9s). The user corrected the lead: the box's VM builds the whole program (memory pc-shares-coding-and-builds.md fixed).
- 18:57 match-program jobs DONE: SPECMATCH-T9.md (draft; check's 3 notes: S2-E-PICTURES lives in fragments/s2-e-core.md line 7 -> close it there; the 10 a quote is from claude/plans/2026-12-24-questions-1022-editing-gates-flows.md:25; to-do number 270 on mem/tools) -> apply after SPECMERGE at part 2. PICFIX2 (17 min, check PASS): piccmp_standard.py take/accept/reject/compare, masks.json, verdict exit codes 0 PASS / 1 FAIL / 3 PAUSE / 4 NEW-STANDARD, postbuild 'POSTBUILD STOP', picture_gate.sh; the lead appended the gate to stage1-inst-t9.sh (installer may build; install waits for PASS).
- 19:00 STARTED final merge part 2 EARLY (wf_55459e36-481, FINALM2 Opus + Opus check + apply) on pf9/t9final2 off pf9/t9final-p1 31bdd8cb4: t9c2 + t9s2 + nbcore a7e14ab94 + t9spec (if done) + SPECMATCH wording + valuedrag S324 + S99 tags; compile in s2-ui2 after NBFULL. Part 1's own fix round (FINALM-A) merges in after. Bundled part 1 (src/pc-t9final-p1.bundle) for the VM's half of its full suites (workspace + ui); PC half (app + qt_tools + QML) running in pf-conv (worktree pf9-t9fchk).
- 19:02 SPECMERGE DONE: pf9/t9spec 0d5a39855 (spec/pass6 + spec/stage2-answers; 13 S190 -> S192; counts 2350 S / 183 Q). Opus check: 5 fails (S112 double marker; S70/S72/S75/S99 still say gates combine by themselves - the central opt-in and 37 a have no spec text + no section 12 block; 04 S110a note; README gap total 199 -> 203; hunk counts in records) -> part 3 spec fixes (SPECMERGE-CHECK.md). Box: HELPAUDIT done (review/HELP-AUDIT-T9.md, 18 Help lines + missing lines), redshortcut def51b6b7 ready. User asked to DISCUSS saving unfinished boxes (no code): questions 53-55 asked.
- 19:03 t9s2 behaviour: 367 passed, 37 failed, 8 errors: every failure in a file for a piece not on t9s2 (frames, central select, mode filter, no bands, swap backup); central_gates and grid now pass. Box: SPECFIX draft + helpfix (HELP-AUDIT A/B) + gloss row 289 (49 b) given.
- 19:05 RESULTS: nbcore a7e14ab94 full suites on the PC: ws 7351/2, ui 1970/2 (one_controls_view + profile_qml: both fixed on other branches), app 1825/0 (library_store pair green), qt 9/0. Part 1 PC half (app + qt + QML): app 1828/2 (library_store pair: nbcore fixes), qt 9/0, QML 53/0; VM half running. box/modefilter 0db172e6a passed its Sonnet check (39 a status text; dim changes no place/Undo); lead: select_connection accepts dim connections (26 a) -> box commit. PC running modefilter's ui + app lines (pf-conv; the VM is under its memory floor). Fetched box/gloss ca399b5cb (row 289 for 49 b; Open Library looseness -> one more commit).
- 19:07 FINAL MERGE PART 1 DONE: pf9/t9final 108c8c970 (merge 23 min; Opus check 13 min; apply 7 min: the Help menu table + a new guard that it names every menu row; map fragments). FINALM caught git rerere replaying WRONG cached resolutions (t9g side only, frames dropped) in profile_xml/mod.rs, read.rs, tester_wiring/tests.rs, chart.rs, and redid them by hand. The lead DISABLED rerere (rerere.enabled false, autoupdate false) in the shared repo at ~19:07; part 2 was already merging (its Opus check recomputes and proves both sides survive). NEEDS LEAD from part 1: DRAFT-next.md wording (PC WNFIX running), API reference regen (part 3), FlowCentralGate.qml text without Qt rendering (box sharpgate). PC also running modefilter's ui + app lines.
- 19:09 Box VM clean-up done (lead's call): D: 20.0 -> 75.1 GB (55.1 GB; six folders; target-t9fix after its own 15-min check). SPECFIX draft passed its Sonnet check (review/SPECFIX-T9.md); lead's calls: keep S70's built-detail sentence (match the program), keep S75's L20, S110 clause '(S110a)'. HELPFIX in check (box/helpfix d46c5b276). box/modefilter 828820c2f (select_connection takes dim connections). Question 56 (parallel suites) asked; the box holds its practice.
- 19:11 Q56 a (the user 'approved'): full suites one per build folder, several at once; never two in one folder; part 3 is the proof. WNFIX (pf9/wnfix 46c063599) + the lead's check fixes dacdaeb0d (Show Grid on at first; 'with the mode's name alone'; 'can't be selected or pressed'; F2 and the gate's menu instead of click words); writing guide 10/10. Fetched box/helpfix d46c5b276 (+ the vJoy line coming), box/sharpgate 61870d0ba, SPECFIX-T9.md final.
- 19:13 Mode-filter Rust on the PC (pf9-mfchk at 0db172e6a): ui 1980/2 (the two old reds, fixed on other branches), app 1825/0, QML 49/0. Q56 confirmed by the user ('that is correct'): parallel suites one per folder, Elite included; only Elite errors get re-run alone.
- 19:15 Part 1 release + behaviour (j3/release, t9final-p1-deploy): 387 passed, 45 failed, 9 errors (4m31s). Expected for part 1: its QML is no-bands while its Rust chart is still banded (the core comes in part 2), so central_gates 7, central_select 8, no_bands 9, mode_filter 8, swap_backup 4 can't pass yet; grid 2 + editor_line 9 errors are the old e2e versions (fixed in t9s2 / e2e3 4f9534bb2). Judge on part 2/3. PRE3 (wf_7c3a6267-ba4) running.
- 19:16 Part 1 full suites COMPLETE (split PC/VM): VM workspace 7358/4 (library_store x2 + restore_import: nbcore fixes; profile_qml: redprofileqml fixes; Elite 16/16 green), VM ui 1980/1 (profile_qml); PC app 1828/2 (library_store), qt 9/0, QML 53/0. Nothing new.
- 19:19 At the user's 'do we still have open capacity that we can fill with work or preparing for?': STARTED trial9-build-rehearsal (wf_17eea42e-506): REHEARSE (post-build on t9final-p1-deploy, throwaway standard tmp/picstd-rehearsal), PKGREHEARSE (installer build from part 1 into tmp/installer-rehearsal, never run), APIDRY (control API reference dry regen into tmp/api-rehearsal), RUNBOOK (TRIAL9-RUNBOOK.md). Box: CHECKLIST (TRIAL9-WHAT-TO-CHECK final scope + e2e coverage + one-pass order) and WORDS3 final pass.
- 19:20 The user: 'lets not do the pre merge. I dont see how that will help. and im low in tokens to use.' STOPPED PRE3 (wf_7c3a6267-ba4); part 3 merges its pieces directly. Memory tokens-low-lean-mode.md: critical path only.
- 19:21 Q57 a (the user 'a'): STOPPED the build rehearsal (wf_17eea42e-506) and asked the box to stop CHECKLIST; kept: FINALM2 (part 2), CSEL (37 a), the box's WORDS3. Lean mode.
- 19:22 The user: 'if they have stopped the close them. if they didnt let it finsh' -> the build rehearsal stopped again (wgjsatw4e) and closed; the box's CHECKLIST stays closed; running on: FINALM2 (part 2), CSEL (37 a), the box's Help section C lines. WORDS-T9c sent to the user (question 58).
- 19:23 The user: 'wait you closed what? I was talking about the rehersal... only'. The lead had wrongly also closed the box's CHECKLIST; restarted it (the user's 19:26 'let them finish' stands for it). The build rehearsal stays closed (it had been stopped when the user asked).
- 19:26 The user: 'then do the box check list and the post build rehersal.' Box CHECKLIST restarted; PC REHEARSE alone (wf_2a40f61a-d70, Sonnet, throwaway standard tmp/picstd-rehearsal, part-1 deploy). The other 3 rehearsal parts stay closed.
- 19:29 Box CHECKLIST done (review/TRIAL9-WHAT-TO-CHECK.md: updated + new lines, each line's covering test or 'eyes', 10-group walk ~3 h). The user: 'ok continue as you were, when I chat with you is mostly just conversation.' Approved path continues (part 2 -> part 3 -> suites -> trial 9 build); new jobs need the user's explicit word.
- 19:30 The user: 'you can stop your timers to save on tokens.' Stopped the util monitor (b9lct7jsb) and the slot check (bakvsnuv6); do NOT re-arm them while tokens are low (overrides the re-arm note in newest-handover).
- 19:37 The user: 'lets do these while we wait: [NEG-DROP] [double Pause/Resume news] have the box do it, its has more processing power.' Box jobs negdrop + pausenews off src/pc-t9final2.bundle 0013c4124 (part 2 head). Part 3 merges them.
- 19:40 37 a DONE (wf_2427d373-ac1, 45 min wall): pf9/central-select bb38cfbc4 (central/<id> is one more chart item: click, area, Select All, Align, Distribute, move, Delete splits; 9 ui + core + QML tests failing on a7e14ab94; clippy x4 clean). Part 3 notes: move its FlowLane.qml lines into FlowItems.qml; dim.rs central ids must be central/<id> (CSEL-C 21).
- 19:43 FINAL MERGE PART 2 DONE (wf_55459e36-481, 43 min wall): pf9/t9final2 2c75fb888 (t9c2 + t9s2 + nbcore + t9spec + spec matched + check fixes; one D-16-NO-BANDS block incl. the grid rows; clippy x4 clean; core 716/0, ui 293/0, app 150/0, window audits 11/0, QML 54/0; library_store + restore_import now green). NEXT: final merge part 3 (FINALM3).
- 19:43 STARTED final merge part 3 (wf_a13b88aa-9af: FINALM3 Opus + Sonnet check + Sonnet apply, lean) on pf9/t9final3 off 2c75fb888: part 1 fix commit, modefilter, central-select (FlowLane->FlowItems lines, dim central/<id>), originfix cherry-picks, redshortcut, redprofileqml, sharpgate, helpfix, e2e3/e2e4*, gloss, wnfix, negdrop/pausenews if bundled, SPECFIX, QML count guard, fragments applied + README counts; compile + tests in j3.

## 28. HAND-OVER, PC clock ~19:50 (2026-12-24): read this first (supersedes 27's "next")

**Where we are:** all trial 9 coding is written. Final merge parts 1 and 2 are DONE; part 3, the LAST merge, is RUNNING. After it: full suites, then the trial 9 build, the post-build, the user's look at the pictures, words round 3, the installer, and the install on the user's word.

**Branches (shared repo E:/RustBuild/wt/pf-trial2):**
- pf9/t9final 108c8c970 = part 1 (worktree pf9-t9final).
- pf9/t9final2 2c75fb888 = part 2 = part 1 + pf9/t9c2 + pf9/t9s2 + box/nobands-core a7e14ab94 + pf9/t9spec (Stage 2 spec merge) + the "match the program" spec wording (worktree pf9-t9final2).
- pf9/t9final3 = PART 3, being made by workflow wf_a13b88aa-9af (FINALM3 Opus + Sonnet check + Sonnet apply; worktree pf9-t9final3; j3). It takes in:
  - part 1's fix commit;
  - box/modefilter 828820c2f;
  - pf9/central-select bb38cfbc4 (37 a), with 2 known fixes: its FlowLane.qml lines move into FlowItems.qml, and dim.rs must insert central/<id>;
  - box/originfix as CHERRY-PICKS 01909eaa0, 8c6673032, 6fa8af995, 99bf86099;
  - box/redshortcut def51b6b7, redprofileqml b34c2f298, sharpgate 61870d0ba, helpfix e3dbab6d8, e2e3 4f9534bb2, e2e4c/e2e4w/e2e4a3, gloss 82500cf15, pf9/wnfix 407284d67;
  - negdrop and pausenews, if bundled by then;
  - SPECFIX-T9.md (review/) + the S110 clause;
  - the QML count guard fix;
  - the map fragments applied for real + README counts.
- The box is writing negdrop (a drop above or left of the map's start lands at its point) and pausenews (Pause/Resume news once) off src/pc-t9final2.bundle 0013c4124, at the user's "lets do these while we wait ... have the box do it". If they land after part 3, they go in as one small merge.

**Found by the post-build rehearsal (19:26-19:48, on part 1's deploy) and still to fix before the build passes post-build** (its step 5 runs ALL test/unit; the merges only ran targeted guards):
- test_flow_names: "tick" in ui flow_editor_window/values.rs:158;
- test_one_safe_save: action_library/store/move_with.rs:52 writes without the shared save;
- test_colour_tokens: FlowGrid.qml and FlowGuides.qml use colour literals;
- test_lock_callouts, test_naming_rule, test_checkbox_words x2, test_writing_guide_text x2 (the DRAFT-next part is fixed by wnfix);
- test_control_api_reference: stale (regenerate with tools/control_api_reference.py --refresh from the built program);
- test_program_map_covers_files: part 3 applies the fragments.
The lead started the full test/unit run on pf9-t9final2 (task bu786tg5d) to list them exactly. Then split the fixes between the PC and the box.
Rehearsal script notes: postbuild-s1-trial9.sh:56 REPO defaults to pf9-t9final (set WT to the final worktree); line 3 has a stale comment.

**After part 3:**
- full suites split by build folder, several at once (the user's 56 a; the Elite tests re-run alone only if they error): VM = workspace + ui lines, PC = app + qt_tools + QML;
- bundle part 3 for the VM;
- release build: E:/RustBuild/stage1-trial9-build.sh with WT=/e/RustBuild/wt/pf9-t9final3 and TD=E:/RustBuild/j3;
- control API reference regen + commit, then rebuild;
- postbuild-s1-trial9.sh (WT set). Its picture steps end NEW-STANDARD: show the user the contact sheets; accept or reject with pictures/piccmp_standard.py and the user's words; picture_gate.sh must then say PASS;
- words round 3: the user approves review/WORDS-T9c.md (question 58, OPEN);
- stage1-inst-t9.sh (installer; its gate line says NOT PASSED until the picture gate passes);
- back up the user's data, install only on the user's explicit word, then their live check: claude/plans/2026-12-24-trial9-prep/TRIAL9-WHAT-TO-CHECK.md (10-group walk, ~3 h estimate).

**The user's rules today (in memory):**
- Plan with the user first. Their chat is mostly conversation: approved work continues, but new jobs, stops and plan changes need their EXPLICIT word ("stop fucking just acting", ~19:31).
- Tokens are LOW: critical path only; Sonnet where safe; short messages; the monitors are stopped, so don't re-arm them.
- Coding and builds are shared PC/box (the box's VM builds the whole program).
- The picture standard is the program's own accepted screens.
- Match the program for the found differences (to-do 270); to-do 271 is parked (saving unfinished boxes).
- The 37 a, 44 b, 45 a, 47, 49 b, 50 a, 51 a, 52 a and 56 a answers are in the questions file (1-58).
- git rerere is OFF in the shared repo (it replayed wrong resolutions).
- 19:50 Unit guards on pf9/t9final2 (full test/unit): 1983 passed, 12 failed: J3 gate (expected), control_api_reference (regen at build), writing_guide x2 (wnfix in part 3), and 8 guard reds -> box/guardfix (checkbox_words x2, flow_names tick, colour_tokens FlowGrid/FlowGuides, lock_callouts, naming_rule, one_safe_save move_with.rs, todo_items_have_proof) off src/pc-t9final2.bundle 2c75fb888. Merge it after part 3.
- 19:54 Fetched box/pausenews caaa7db61 (one owner: Engine::after sends the run-state news; on_activity_changed only updates the footer; exact-count test red on 0013c4124; app 64/0). test_flow_central_gates.py runs in the final build's behaviour step (post-build step 8), not separately (tokens). Merge after part 3 with guardfix (and negdrop when ready).
- 19:54 guardfix question 1 (lead, small detail): the control API reply key 'ticked' -> 'selected' (glossary word; unreleased, no compat); fix test_flow_edit_in_place.py:353 and every other reader. Other guard fixes: FlowGrid Qt.alpha(Style.onColor), Style.moveGuide token, move_with.rs LOCK-OK + ALLOWED entry, box_values test helper via naming::clean, todo.md 251-257 statuses.
- 20:06 AFTER PART 3, merge in one small step: box/guardfix b60037968, box/pausenews caaa7db61, box/gloss 32c9560bc (words round 3 rows, 58 a; Built-in flows), box/negdrop (when ready). Then full suites (VM + PC), release build, API regen, post-build, the user's picture look, installer.
- 20:08 FINAL MERGE PART 3 DONE (wf_a13b88aa-9af, 24 min + check PASS + apply none): pf9/t9final3 759c272d9; the lead then merged box/guardfix, box/pausenews, box/gloss 32c9560bc (row 289 conflict: kept part 3's richer rows) -> 89b90370a. negdrop not in yet. FULL SUITES: PC (t9f3_pc.sh in j3: compile x4, app, qt_tools, QML, test/unit) and VM (workspace + ui, src/pc-t9final3.bundle). Then release build (stage1-trial9-build.sh WT=/e/RustBuild/wt/pf9-t9final3 TD=E:/RustBuild/j3), API regen, post-build, the user's picture look, installer.
- 20:17 Final branch 89b90370a on the VM: workspace 7401/0 (Elite included), ui 2007/0, run side by side in separate folders (56 a proven, no Elite trouble). PC half still running.
- 20:19 Final branch PC half: clippy x4 clean, app 1832/0, qt_tools 9/0, test/unit 1995/2 (control API reference = regen at build; J3 gate = expected); QML 53/1 -> tst_flow_value_editor's rows still used 'ticked' after guardfix's rename: fixed on pf9/t9final3 (lead), the file passes. ALL GREEN with the VM's half. NEXT: release build.
- 20:19 TRIAL 9 RELEASE BUILD STARTED: stage1-trial9-build.sh WT=/e/RustBuild/wt/pf9-t9final3 (02b8d00a3) TD=E:/RustBuild/j3 -> E:/RustBuild/stage1-trial9-deploy (out: scratch t9build.out). Then API reference regen (docs only, the program doesn't read it), postbuild-s1-trial9.sh with WT set, the user's picture look, installer.
- 20:25 Q59 a: merged box/negdrop (78fc23acb; test count canvas_view 21) + map applied, the old open gap line removed (3901f469f). Running negdrop_chk.sh: compile x3 + editor + core flow tests + QML + map guards, then the warm trial 9 rebuild + deploy.
- 20:38 Drop fix checks: fmt + clippy x3 clean, editor 212/0, core flow 245/0, QML 54/0, map guards (one tag format fixed b01911bc3). TRIAL 9 REBUILT with the drop fix (warm 2m02s) -> E:/RustBuild/stage1-trial9-deploy. Control API reference regenerated from it (189 calls, ff881a065; test 8/0). POST-BUILD STARTED (postbuild-s1-trial9.sh, WT=/e/RustBuild/wt/pf9-t9final3; out: scratch postbuild_t9.out); the picture steps should end NEW-STANDARD for the user's look.
- 20:49 TRIAL 9 INSTALLED on the user's PC at the user's word ('while the checks are going, go ahead and build and install the program.', ~20:44): installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-ff881a065.exe (sha256 cf78e0cc...; manifest check 0; the picture gate said NOT PASSED: installed anyway on the user's explicit word, the pictures come after); the user's program was already NOT running when the install began (gremlin-ctl found none; earlier it was PID 1520); backup E:/RustBuild/backup/gremlin-data-20261224-2048 (790 files, 355,502,072 bytes, OK); silent install log E:/RustBuild/tmp/install-trial9-20261224-2048.log 'Installation process succeeded'; started via explorer.exe on gremlin-start-min.lnk (PID 13708, exe built 20:35). Post-build still running on the deploy.
- 21:03 POST-BUILD on trial 9 (ended 20:59): behaviour 441/13 + 1 error; picture tour NEW-STANDARD (16 shots), stage1 FAIL (4); parity_ui 3 failed + 11 errors; unit 2 failed (one is the J3 gate). The user found: the Action Library drag onto the map never drops (drags start; the API insert works); the zoom/pan clamps and re-centres (wants zoom at the pointer + panning past the edges like the Mapping Editor). Q60 a: STARTED trial9-triage (wf_0f2ea23c-178: TRACE-UI Opus (drag + zoom/pan), TRACE-TESTS Sonnet (every post-build failure), Sonnet check), read-only -> TRIAGE-UI.md + TRIAGE-TESTS.md; fixes only on the user's word.

## 29. HAND-OVER, PC clock ~21:08 (2026-12-24): read this first (supersedes 28)

**TRIAL 9 IS INSTALLED on the user's PC** (20:49, at the user's word "while the checks are going, go ahead and build and install the program."):
- branch pf9/t9final3 = parts 1-3 + guardfix + pausenews + gloss + negdrop (59 a) + map + reference regen ff881a065;
- installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-ff881a065.exe;
- backup E:/RustBuild/backup/gremlin-data-20261224-2048;
- install log E:/RustBuild/tmp/install-trial9-20261224-2048.log ("succeeded").
The picture gate had not passed: there is no standard yet, and the stage1 picture run FAILED (4).

**Full suites on the final branch: all green.**
- VM: workspace 7401/0, ui 2007/0.
- PC: app 1832/0, qt_tools 9/0, QML 54/0 after one test fix (tst_flow_value_editor used "ticked"), test/unit (only the J3 gate and the reference before its regen).

**POST-BUILD on the installed build (ended 20:59):**
- behaviour 441 passed, 13 failed, 1 error;
- picture tour NEW-STANDARD (16 candidate shots), stage1 FAIL (4);
- parity_ui 3 failed + 11 errors;
- unit 2 failed.
Output: scratch 919146358888/postbuild_t9.out.

**The user's GRIPE LIST has started:** claude/plans/2026-12-24-trial9-gripes.md.
- G1 the Library drag never drops;
- G2 zoom/pan clamps and re-centres (they want zoom at the pointer and panning past the edges, like the Mapping Editor);
- G3 they don't want the Before you insert popup ("I thought we removeed that": the records show it was approved in the Stage 2 answers; discuss what instead);
- G4 the post-build failures.

**RUNNING:** trial9-triage (wf_0f2ea23c-178), read-only:
- TRACE-UI (Opus): G1 + G2 -> E:/RustBuild/tmp/check-stage1/TRIAGE-UI.md;
- TRACE-TESTS (Sonnet): G4 -> TRIAGE-TESTS.md;
- then a Sonnet check.
NO FIXES until the user decides each one.

**State of the PC:** the user's program is trial 9, running (started 20:49 via the shortcut). The lead cancelled a Before you insert box once through the API (insert.cancel); nothing was added to the profile. The box is idle; the monitors are off (tokens low).

**The user's rules (memory):**
- discuss first; new jobs, fixes and stops only on their EXPLICIT word;
- tokens are low: lean;
- coding and builds are shared PC/box;
- parallel suites run one per build folder (56 a); the Elite tests are re-run alone only if they error;
- the picture standard is the program's accepted screens (50 a);
- match the program for found differences (to-do 270);
- to-do 271 is parked;
- answers 1-60 are in the questions file.
- 21:58 GRIPE PASS round 1 written (wf_2b54d398-a1d, 21:31-21:54): pf9/g12-canvas 7e610a9a3 (G1.1 drop rule + G2 zoom/pan Mapping Editor model, no scroll bars), pf9/g3-insert b58eb3979 (G3 no Before box), pf9/g4-gate 91e21dd75 (G1.3 placed boxes drawn in the one-control view + gate box_named), pf9/g5-library a6b4f68b7 (G5 window + whole-row drag), pf9/g6-boxtext d754d96c8 (G6 box heights + labels), pf9/g4-tests a9d6a56ae (14 test fixes); SPEC (pf9/gspec) + Opus CHECK still running. ROUND 2 started (wf_7e1c9878-161): pf9/g7-follow on g12-canvas (G7 follow the moved control), pf9/g10-fonts on g6-boxtext (70 a centring + G10 text sizes + the editor's new Options menu), pf9/g9-panel on g5-library (G8 scroll strip + G9 one-row filters); then SPEC2 + CHECK2. The user confirmed in Show Everything that the drops/inserts had worked (boxes hidden in the one-control view). NEXT: merge all 9 branches + gspec onto pf9/t9final3 -> compile check -> release build -> suites (PC + VM) -> behaviour + picture compare (program idle) -> installer -> backup -> install (on the user's word as before).
- 22:08 Round 1 finished (spec pf9/gspec eed4f903e; Opus CHECK 21:54-22:05: all six branches merge; one conflict in test/qml/test_qml_pieces.py (keep both lines); faults: DRAWN order.rs E0382 borrow after move; LIBRARY 3 QML test cases wrong; INSERT dead code in core flow_insert/plan.rs (needs_choice, before_json, title, closing); Help binding_flow_editor.js:466 still describes the box + map must mark FlowInsertBefore.qml deleted (for SPEC2/lead)). FIXA (Sonnet) started on g4-gate, g5-library, g3-insert.
- 22:10 FIXA done: pf9/g4-gate a0c01327d (order.rs heads.iter().copied()), pf9/g5-library 385a64004 (3 QML test fixes, unrun); INSERT's dead core code (plan.rs needs_choice/before_json/title/closing + ~25 test assertions) NOT done: needs a compiler-driven pass at the batch build (cargo allowed there).

## 30. OVERNIGHT PLAN, PC clock 22:16 (2026-12-24): read this first (supersedes 29's "next")
The user went to bed (~22:13): "you are approved to install the build and then run tests on the build to verify its functions. make a list of any faults." 79 a = fix only CLEAR faults (approved behaviour, no spec change) in ONE round, rebuild, reinstall with a fresh backup; the rest listed. 80 a = intended picture changes (Action Library window, side panel, boxes, no scroll bars) don't block; side-by-sides kept for the user's morning accept/reject; only unplanned differences are faults. The user closed the program themselves (78).
Steps:
1. Round 2 (wf_7e1c9878-161) finishes: FOLLOW (pf9/g7-follow on g12-canvas), FONTS (pf9/g10-fonts on g6-boxtext), PANEL (pf9/g9-panel 5da717f10 on g5-library), SPEC2 (pf9/gspec), CHECK2.
2. MERGE onto pf9/t9final3 (ff881a065) as pf9/t9gripe (worktree E:/RustBuild/wt/pf9-t9gripe): g7-follow (has g12-canvas), g10-fonts (has g6-boxtext), g9-panel + g5-library 385a64004 (FIXA test fixes), g3-insert, g4-gate a0c01327d, g4-tests, gspec. Known conflict: test/qml/test_qml_pieces.py keep both lines. Then the compile check with cargo in E:/RustBuild/j3 (fmt, clippy x4), fix compile errors, INSERT's dead core code (flow_insert/plan.rs needs_choice/before_json/title/closing + their test asserts), QML tests via the qml runner, map guards; Help binding_flow_editor.js:466 (Before box sentence) + the map marking qml/FlowInsertBefore.qml deleted if SPEC2 missed them.
3. Full suites, one per build folder (56 a): workspace, ui, app + qt_tools + QML + test/unit (scratch t9b_full.sh pattern; touch crates/core/src/lib.rs first).
4. Release build: E:/RustBuild/stage1-trial9-build.sh WT=/e/RustBuild/wt/pf9-t9gripe TD=E:/RustBuild/j3 -> deploy; control API reference regen if test says so; installer: E:/RustBuild/stage1-inst-t9.sh (WT set) -> copy to E:/RustBuild/installers/trial9b/.
5. Backup: PowerShell & E:\RustBuild\stage1-backup.ps1 (BACKUP OK). Install: Start-Process <exe> /SILENT /LOG=E:\RustBuild\tmp\install-trial9b-<time>.log -Wait, then wait for "Installation process succeeded" and the Device Helper to end. Start via explorer.exe E:\RustBuild\tmp\gremlin-start-min.lnk.
6. postbuild: scratch 386170182178 postbuild-s1-trial9.sh with WT=/e/RustBuild/wt/pf9-t9gripe (behaviour, picture compare, parity_ui, unit). Program idle (the user is asleep).
7. Fault list: claude/plans/2026-12-24-trial9-gripes.md section "Overnight test faults"; one fix round for clear faults (79 a) then steps 4-6 again.
- 22:20 USAGE RULE (81): check mcp__ccd_session_mgmt__get_usage before each big step; all work done and recorded by 99% weekly (the user: "have all work done by 99%"); long tests as plain scripts, not agents.
- 22:24 ROUND 2 DONE (wf_7e1c9878-161): pf9/g7-follow b73dfba22, pf9/g10-fonts bf1ac5875, pf9/g9-panel 5da717f10, pf9/gspec a962ab625 (SPEC2). CHECK2: 6 points (follow switch with two owners, View > Follow Presses still there, env.rs + test_qml_pieces conflicts, PANEL on the old LIBRARY head, panel width not wired). FOR THE USER (morning): FOLLOW's Run rule: a control the map already shows is still found during a Run (S105); a control it doesn't show is found only when highlighting isn't held (Device Bindings' rule, 05 S131) - confirm. Usage 89%. MERGE (Opus, cargo in j3) started 22:24 -> pf9/t9gripe in E:/RustBuild/wt/pf9-t9gripe with the CHECK2 fixes + INSERT dead code + compile/clippy/targeted tests.
- 22:52 MERGE DONE (22:21-22:50, Opus, cargo in j3): pf9/t9gripe fd87f67de (8 merges + 1 fix commit): fmt clean, clippy x4 0/0, targeted cargo 260+260+20+53, QML 55 files pass, unit targeted + API reference (current) pass; J3 gate expected. For the user: 13 S169 edited (flowEditor.option.followSwitch replaces flowEditor.followPresses); FlowPlan fields read only by tests now (name, boxes, control, under, facts, other_devices, lost_osc_targets): remove or keep?; panel width timing unproven (check on the installed build). Lesson: run_tests.py --changed runs its own non-Qt cargo test into native/target (322 behaviour/parity reds from that build, not the code; 11 GB deleted); tests_t9final.sh needs --bins for gremlin_app. STARTED 22:52 scratch gripe_overnight.sh: suites (j3b workspace, s2-ui2 ui, pf-conv app+qt_tools+QML) + release build j3 -> stage1-trial9-deploy -> installer (installers/trial9/...-fd87f67de.exe).
- 23:01 SUITES (22:51-22:59, 3 folders at once + release build): workspace 7415/1, ui 2021/1 (the same test both times: backends::history::tests::a_flush_beside_a_busy_writer_takes_turns_and_writes_everything_queued; passes alone 3/3 = timing under 4 builds' load, file untouched by this pass), app 1832/0, qt_tools 9/0, QML 55/0. Release build + deploy (stage1-trial9-deploy) OK; manifest 46/0; installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-fd87f67de.exe (sha256 ead6d96d...9dad). Picture gate: stop (no compare of this build yet; 80 a: does not block). BACKUP E:/RustBuild/backup/gremlin-data-20261224-2300 (790 files, BACKUP OK). INSTALLED 23:00 (log E:/RustBuild/tmp/install-trial9b-20261224-2300.log, succeeded). The program is NOT started yet: the post-build picture compare stops if the real data folder changes while it runs; start it via the shortcut after the post-build. Post-build started 23:01.
- 23:24 POST-BUILD done (23:00-23:20): behaviour 448/5 (was 13), parity 471/2 + 11 errors, unit 2 failed (spec test tags + J3 gate), gremlin_ctl e2e 7/1, pictures tour NEW-STANDARD, stage1 1 fail (the deleted Before box shot). Fault list F1-F12 in 2026-12-24-trial9-gripes.md. Usage 89%. FIXB (Sonnet, the one fix round, 79 a) started 23:24 on pf9/t9gripe; then the lead reinstalls (fresh backup) and starts the program via the shortcut.

## 31. MORNING HAND-OVER, PC clock 23:45 (2026-12-24): read this first (supersedes 30)
DONE OVERNIGHT: the gripe pass G1-G10 is INSTALLED (pf9/t9gripe f8ced518a, 23:40; backup gremlin-data-20261224-2340; the program started 23:41 via the shortcut, no window errors). Suites: workspace 7415/1, ui 2021/1 (History timing test, passes alone), app 1832/0, qt_tools 9/0, QML 55/0. Post-build + fix round: see 2026-12-24-trial9-gripes.md "Overnight test faults" + "Fix round" (F1 program fixed; 7 test faults fixed; F3, F12 expected).
FOR THE USER IN THE MORNING:
1. Pictures (80 a): candidate contact sheets in E:/RustBuild/picture-standard/candidates/tour-piccmp-run-231452/sheets and .../stage1-piccmp-flow-stage1-trial9-deploy-231520-231519/sheets; accept/reject with piccmp_standard.py (commands in each VERDICT.md: E:/RustBuild/tmp/piccmp-run/VERDICT.md, E:/RustBuild/tmp/piccmp-flow-stage1-trial9-deploy-231520/VERDICT.md) on the user's words; then picture_gate.sh should PASS.
2. Questions: F6 (swap backup test: trace next round?), F8 (convert the old-layout test profile with Update Files, or skip the test?), FlowPlan fields read only by tests (remove or keep?), 13 S169 edit (flowEditor.option.followSwitch) to tell the user, FOLLOW's Run rule (a control the map shows is found during a Run; one it doesn't show only when highlighting isn't held) to confirm, and check the side panel opens at its new width.
3. The user's own test of the installed program (TRIAL9-WHAT-TO-CHECK.md walk + the gripe fixes).
Usage at 23:45: 89% weekly (2x holiday); resets 25 Dec ~23:00 local. Lean mode: one agent at a time, scripts for builds/tests.
Branches kept (worktrees on E:): pf9-t9gripe (installed), pf9-g* writer worktrees (merged; remove once the user is happy).
- 05:02 (2026-12-25) LEADERS + SAVE-WITH-BREAKS PASS (to-dos 271 + 272; the user: "approved. lets build that."): SAVE (Opus, cargo in j3b) writing to-do 271 on pf9/breaks (from pf9/t9gripe f8ced518a); the box drawing leaders pictures L1-L4 (review/leaders). Next: the user approves the pictures -> the leaders writer (one agent at a time; Opus) on top of pf9/breaks -> one spec check -> build (scripts) -> install on the user's word. Usage 89%.
- 05:20 (2026-12-25) the user: "lets split the work and get this done quickly." -> CONTRACT (Opus, read-only) writing claude/plans/2026-12-25-leaders-contract.md (file ownership + shapes) while SAVE finishes; then 6 writers at once on branches from pf9/breaks: CORE (Opus), EDITOR (Opus), CANVAS (Opus), MENUS (Sonnet), TESTS (Sonnet), SPEC (Sonnet); then MERGE (Opus, cargo) -> build scripts -> install on the user's word. No separate check agent (the merge compile + suites are the check). Usage 89%.
- 05:30 CONTRACT done (05:18-05:27): claude/plans/2026-12-25-leaders-contract.md. Lead-reportable small details it decided: weight default 1.5 (Mapping Editor list), empty colour = theme line colour, Add Straight/Curved Spine set both halves, detach puts the end 40 units off, Reconnect on a both-free leader attaches the nearer end, Copy Format leaves spines out, Arrange keeps spines and free ends, free-ended leaders don't travel in a Device Pack or saved flow (like frames), a leader gesture saves its end boxes' places. The box asked to write MENUS, TESTS, SPEC (box/l-menus, box/l-tests, box/l-spec) from pf9/breaks once bundled; the PC writes CORE, EDITOR, CANVAS. Waiting for SAVE to commit (64 files uncommitted at 05:28).
- 05:42 SAVE DONE (05:02-05:39): pf9/breaks b60d13e3f (to-do 271): Save keeps unfinished/loose boxes, no question; Run skips them; control API without_unfinished gone; chart red mark for unfinished boxes; suites core 2872, actions 460+, ui 1997, app 1664, ctl 39 pass. Gaps: SAVE-HEALTH (Health doesn't name unfinished boxes: given to CORE with words "Unfinished box: <box> on <control> - <first problem>"), SAVE-GMAP (the .gmap Device Library keep/Export still leaves unfinished boxes out, 08 S124: FOR THE USER). Bundle src/pf9-breaks.bundle for the box (MENUS, TESTS, SPEC). PC writers CORE (j3), EDITOR (s2-ui2), CANVAS (pf-conv) started 05:41 (wf_ac68fece-661) on pf9/l-core, l-editor, l-canvas. L16 (program-added boxes land in their row) NOT in CORE's brief: waits for the user's answer to L17 (when); add at the merge if 17 a.
- 05:50 ZOOM SLOWNESS DIAGNOSED (the user: "the map is slow with all the items drawn on it", "zooming right now it sems"): with Show Everything (131 rows), zooming gave 1-3 frames/s for ~13 s, six main-thread freezes of 515-698 ms, CPU 85-100% of a core; each frame drew in <=31 ms; the freeze samples sit in DWrite.dll (DirectWrite text shaping) under Qt6Gui/Qt6Quick text layout = every box text re-laid out at a new font size on each zoom notch. Proposed fix (question 20 a, open): lay text out once at its normal size and scale it with the map (Qt's scalable text rendering). Trace settings restored (tracing off, redraws/response-times rows off).
- 06:12 PC writers done (05:41-06:08): CORE pf9/l-core a4ec89992 (workspace compiles, clippy clean, 24 new tests; Health lines exist in core but the Health window is not wired: no owner, given to MERGE), EDITOR pf9/l-editor 6a3ad9c47 (compiled against a stand-in of CORE's API; real check at merge), CANVAS pf9/l-canvas 503124294 (tst_flow_leaders 15/15; 4 older menu tests wait for MENUS). Box: box/l-tests 5d70a8e2d, box/l-spec 485f30aad (+ Help-table fix), box/l-menus 2ba87daae; bundle asked. L23 a. Next: MERGE (Opus, cargo) of the six + extras L16 (row placement), L20 (zoom: text scaled with the map), L21 (text wraps; control name as title), L22 (no "your control"), the Health window wiring, tst_flow_text_sizes 'font of null'.
- 06:10 box bundle fetched (sha 8af5f00c...; refs/remotes/box-leaders/l-menus 2ba87daae, l-tests 5d70a8e2d, l-spec a30e397ef). MERGE2 (Opus, cargo in j3) started: pf9/leaders in E:/RustBuild/wt/pf9-leaders from pf9/breaks + the six branches + extras L16, L20, L21, L22, the Health window wiring (check 'Unfinished and loose parts'), tst_flow_text_sizes. Usage 90%.
- 06:25 the user: "build it and install it when ready." = after MERGE2: suites + release build + installer (scripts), behaviour tests, backup, silent install, start via the shortcut; picture differences on screens changed on purpose don't block (80 a carried); report faults.
- 06:56 MERGE2 DONE (06:10-06:56): pf9/leaders 9a3278ce1: six merged; L16, L20 (cause: chip title re-sized 10/zoom px on every box per notch), L22, Health check 'Unfinished and loose parts' done; L21 half (control name title + device line + … with tool tip; the WRAP not done: Rust heights don't measure text = gap G-16-L21-WRAP for the user); Health rows for parts no binding reaches not done (G-04-UNFINISHED-NO-ROW). fmt/clippy clean; cargo core 2900, actions 460, ui 311, app 471, guards pass; QML 25 files 385 pass. STARTED suites + release + installer (scratch leaders_build.sh).
- 07:04 the user: "a" (26: start L24/L25 now). WRAP (Opus, cargo in j3b after the lead's workspace suite) on pf9/l-wrap from pf9/leaders 9a3278ce1: wrap long box lines by measured heights (G-16-L21-WRAP), Health 'in <mode>' rows (G-04-UNFINISHED-NO-ROW). The current build (leaders_build.sh) continues to its install; WRAP goes in a small follow-up install.
- 07:08 LEADERS BUILD: suites workspace 7453/0, ui 2036/0, app 1830/0, qt_tools 9/0, QML 56/0; installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-9a3278ce1.exe. The user closed the program; BACKUP E:/RustBuild/backup/gremlin-data-20261225-0706 (790 files, OK); INSTALLED 07:06 (log E:/RustBuild/tmp/install-leaders-20261225-0706.log succeeded); started 07:07 via the shortcut. Post-build steps 1-6, 8 (no pictures: the user is using the program) started 07:08 (scratch postbuild_leaders.out). Picture compare later when the program is idle.
- 07:48 WRAP DONE (07:03-07:46): pf9/l-wrap b804fb174: L24 box lines wrap by measured rows (flowEditor.measuredRows; view state, no profile change), max two rows then …; NOT for gates (fixed gate heights in core: the Claim example still cut; gap narrowed to gates). L25 Health 'in <mode>' rows done (a both-free leader goes on the profile's first mode, D-04-L25-MODE-ROW). Not checked: tst_flow_library_panel 'ActionLibrary is not a type' in the runner; the Health fix action on an in-mode row; Help.
- 07:50 LEADFIX DONE (07:26-07:48): pf9/l-fix 84797efb3: 2 program faults fixed (Reconnect menu row sent -1,-1 -> NaN, flow_leader_actions.js:108; Paste Format set every segment -> segment 0 only, leaders.rs:1197), 7 test faults fixed; behaviour leaders files 44/1. Open: tool tip guard = delete qml/FlowBox.qml:145 'ToolTip.delay: 500' (WRAP's file; at the merge); FOR THE USER: a loose leader and the Swap backup (a: stays with its start where a Swap moves it, the backup carries none (rec) / b: the backup carries it); related gap: ProfileModel::drop_inputs (inputs.rs:137) leaves loose leaders of removed starts until the next load.
- 07:58 the user: "ok" (45 a): next design pass (LG1 gates as boxes + LG3 central layout per the user's concept + every box resizable + Reset Size/Reset All Sizes + gate text wrap): pictures first: the box draws G1-central, G2-resize, G3-gate-break (review/gates). Then approval -> contract -> writers (PC + box). MERGE3 (pf9/leaders2: WRAP + LEADFIX + ZOOM + the Swap decision) still running -> build -> reinstall (the user closes the program first).

## 32. HAND-OVER, PC clock 08:05 (2026-12-25): read this first (supersedes 31)
INSTALLED NOW: the leaders build pf9/leaders 9a3278ce1 (07:06; backup gremlin-data-20261225-0706). Saving with breaks (to-do 271) + leaders (272, L1-L23) + row placement + text fit + no "your control" + Health "Unfinished and loose parts".
RUNNING: MERGE3 (Opus, j3) -> pf9/leaders2 = pf9/leaders + pf9/l-wrap b804fb174 (L24 box wrap, L25 Health in-mode rows) + pf9/l-fix 84797efb3 (Reconnect NaN, Paste Format seg 0, 7 test fixes) + pf9/l-zoom 56633bc0c (zoom 206 -> 20 ms/step) + FlowBox ToolTip.delay removed + L32 a (Swap: loose leader stays with its start; backup carries none; drop_inputs removes loose leaders). NEXT: build (scratch leaders_build.sh pattern with WT=pf9-leaders2) -> the user closes the program -> backup -> install -> post-build (no pictures while the user uses the program).
NEXT DESIGN PASS approved (46 a; pictures claude/audits/2026-12-25-gates/): LG1 gates as real boxes (34-44 a) + LG3 central layout per the user's concept (29 a), every box resizable (30 b, 31 a), Tidy keeps sizes + Reset All Sizes (33 a), gate text wrap. CONTRACT2 (Opus) writing claude/plans/2026-12-25-gates-contract.md; then 3 PC + 3 box writers from pf9/leaders2.
Gripe list: claude/plans/2026-12-25-leaders-gripes.md (LG1-LG4; LG4 menu leftover strip not researched yet). Open for the user: the picture contact sheets (last night's), 82-85 (old-layout test profile, Swap test trace, unused insert fields (MERGE2 kept FlowPlan fields?), Run-follow rule), the .gmap export of unfinished boxes (SAVE-GMAP), G-16-L20-CUT-CHIPS.
Usage 91% at 08:00 (resets 25 Dec 23:00); everything done by 99%. Agents: one-at-a-time rule relaxed by the user for this work ("lets split the work and get this done quickly"); scripts for builds/tests.
- 08:07 49 a: G1 v2 (100% with full names + zoomed-out chips) approved. The gates design pass builds after CONTRACT2 + MERGE3 (+ the follow-up reinstall). Hold lifted by the user's answers.
- 08:09 the user: "lets not do another build until all of these changes are in and merged so we do this on one run." = NO follow-up build of pf9/leaders2; the gates design pass writers branch from pf9/leaders2; one merge of everything -> one build -> one install.
- 08:13 MERGE3 DONE (07:52-08:12): pf9/leaders2 a9e14cddf (WRAP + LEADFIX + ZOOM + tooltip + L32 a: drop_inputs removes loose leaders; side effect: an Undo of Make Active / Device Pack import / Library undo / mode removal does not bring those loose leaders back). Suites targeted all pass; behaviour tests at the batch build. GATES WRITERS start: bundle src/pf9-leaders2.bundle for the box (CORE-RUN, UI-RUST, TESTS+SPEC+MENUS); PC: CORE-DATA (j3), CORE-LAYOUT (j3b), QML (pf-conv) on pf9/g-coredata, g-corelayout, g-qml.
- 08:28 BOX GATES WRITERS DONE: box-gates.bundle (sha 76fb4af1...): box/g-corerun 4f95ce624, box/g-uirust 56c15e316, box/g-tests 25233856a (no cargo). New on-screen words for the next words round: "That item has no size to change.", "Select a box first.", "Name a side to resize: w or h.", the central row "· not connected". Off-list edits accepted: bindings_read.rs, how_it_flows.rs sizes line. Map fragments in claude/program-map/fragments/box-g-tests.md. Waiting for the PC writers (CORE-DATA, CORE-LAYOUT, QML).
- 08:40 the user: "approved: Four new on-screen sentences appeared that you haven't approved yet" = APPROVED: "That item has no size to change.", "Select a box first.", "Name a side to resize: w or h.", the central row "· not connected".
- 08:40 PC GATES WRITERS DONE (08:13-08:40): pf9/g-coredata 745a598dc (head needs CORE-LAYOUT's size_edit.rs), pf9/g-corelayout a56919e0a (needs CORE-DATA's types), pf9/g-qml f85c22ef2 (left: no … when a saved height is too small; central chip titles can still be cut; pointer not changed over a handle; snap targets use layout width). MERGE4 next: pf9/leaders2 + 6 branches -> pf9/gates; then ONE build + install (the user closes the program).
- 09:11 MERGE4 DONE (08:41-09:10): pf9/gates2 2edbc0a23 (pf9/gates was an older ON-HOLD branch, left alone): six merged, open items done (sized gate home, no Claim gate refusal + test, map, resize pointer, central chip titles never cut), core 2950, actions 538, ui 319, app 60 + shell 462, guards, QML 61 all pass. FOR THE USER: action chip short text (test expects "Map · vJoy 1 B7"; program writes "Map to vJoy · vJoy 1 · Button 7"; no short-kind rule for other kinds). Suites: box VM workspace + ui; PC app + qt_tools + QML (pf-conv) + release build after the chip answer.
- 09:16 PC suites on pf9/gates2: app 1831/0, qt_tools 9/0, QML 61/0. Box VM: workspace + ui running. Question 52 (the chip short names list, drafted in chat) open; question 51 a.
- 09:22 BOX VM suites on pf9/gates2 2edbc0a23: workspace 7524 passed / 1 failed (app test_mode::tests::runtime_and_pump::the_module_layers_notices_and_the_programs_triggers_go_through_the_hub: 7 vs 6 under load; passes alone, module 30/30 = load flake, follow-up), UI 2058/0. CHIPS writing. Next: release build + installer + behaviour tests, then the user closes the program, then install.
- 09:22 CHIPS DONE (09:17-09:22): pf9/gates2 2a7e2d8a5: each action kind declares short_name (27 kinds); a plugin's kind shows its full title (action_registry::chip_name); short_controls in box_lines.rs; 3 tests; spec 16 S102 + D-16-CHIP-SHORT-NAMES. STARTED gates_build.sh: release build (j3) -> installer -> post-build steps 1-6, 8 (behaviour incl. the 37 new tests).
- 09:29 THE SINGLE BUILD INSTALLED: pf9/gates2 2a7e2d8a5 (installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-2a7e2d8a5.exe); the user closed the program; BACKUP E:/RustBuild/backup/gremlin-data-20261225-0929 (790 files, OK); install log E:/RustBuild/tmp/install-gates2-20261225-0929.log succeeded; started via the shortcut. Post-build (behaviour etc.) still running on the test deploy.
- 10:22 the user: "thats enough for this build cycle. lets do as before and go ahead and build it." FIX PASS started on pf9/gates2 2a7e2d8a5: PC F-RUST (Opus: LG8 auto-adjust push + toggle key, LG10 same-type same-size resize, LG7 resized central re-layout), PC F-QML (Opus: LG6 lines to chip edges, LG9/55 menu rows from abilities + guard, LG10/LG8 QML side incl. Alt and the Options row, LG7 drawing), BOX F-TESTS (its VM builds and runs the 13 failing behaviour/parity tests; fixes tests; reports program faults). Then MERGE5 (+ spec) -> build -> install.
- 10:44 FIX PASS PC writers done (10:22-10:44): pf9/f-rust 708f6e3dc (make_room.rs chain push, flow-editor-auto-adjust key, resize_item(id,x,y,w,h,invert) does push + same-kind selection + central re-lay; gates are their own kind for multi-resize, lead's small detail), pf9/f-qml 94fc2087e (LG6, LG7 drawing, LG8 Options row + Alt, LG9/55 menu rows from abilities + guard, LG10 handles on the selection). SEAM to reconcile at MERGE5: QML assumed resizeItem(id,x,y,w,h,selection,invert) + autoAdjust/setAutoAdjust; Rust built resizeItem(...,invert) with selection implicit + option via optionsJson/setOption: follow Rust; check finishResize's origin subtraction for gates. Waiting for the box's F-TESTS.
- 11:03 BOX F-TESTS DONE: refs/remotes/box-ftests/f-tests 98fab4834 (3 program fixes: detach a gate leader into a central box (gate_leaders.rs central_off_point), canResetSize bare central id (qml/flow_actions.js), Save as Flow keeps a box's size (action_library/cut.rs); 9 test fixes incl. the lh.open_fold helper (also fixes the known Swap backup places test); device image not reproduced = load flake). MERGE5 next: f-rust + f-qml + box f-tests + the drop fix (66 a) + spec.

## 33. HAND-OVER, PC clock 11:15 (2026-12-25): read this first (supersedes 32)
INSTALLED: the single build pf9/gates2 2a7e2d8a5 (09:30; backup gremlin-data-20261225-0929): leaders + saving with breaks + follow-ups (wrap, Health rows, zoom 206->20 ms, leader fixes, Swap) + the gates design pass (gate leaders, central concept, every box resizable, Reset Size / Reset All Sizes, chips with full names and approved short names 51 a/52 a).
RUNNING: MERGE5 (Opus, j3) -> pf9/gates3 = pf9/gates2 + pf9/f-rust 708f6e3dc (Auto-Adjust make_room chain push + flow-editor-auto-adjust + Alt invert; same-type selection resize; resized central re-lay) + pf9/f-qml 94fc2087e (chip lines reach chips; FlowCanvasMenu rows from abilities + guard; Options row; handles on the selection) + refs/remotes/box-ftests/f-tests 98fab4834 (3 program fixes + 9 test fixes; the 13 post-build failures pass on the box) + the DROP FIX 66 a (qml/flow_insert_actions.js: empty onto = no box; every Action Library drop on empty map failed silently since 23 Dec) + spec. THEN: build (gates_build.sh pattern, WT=pf9-gates3) -> the user closes the program -> backup -> install -> post-build (no pictures while the user uses it).
NEXT BATCH (72 a "yes": started now on the box while the PC builds): CONTRACT3 (Opus) writing claude/plans/2026-12-25-next-batch-contract.md; then 4 box writers N-HIT (chip hit areas, 67-68 a), N-UNBOUND (one definition, Show Unbound Items 69-70 a, Setup Unbound group 64 a), N-LAYOUT (Reset Layout 62 a, presets 63/65 a in Arrange + map menu + Setup menu, Default Layout), N-TESTS (+ failed drop message 71 a, spec, Help). Box bundles: src/pf9-gates2b.bundle (2a7e2d8a5) + src/pf9-fixpass.bundle (f-rust, f-qml). Catch-up merge after this install.
Gripes: claude/plans/2026-12-25-leaders-gripes.md (LG1-LG16, answers to 72). Studies: gates-as-boxes, next-cycle (LG11-13 root causes).
Usage 93% at 11:13 (resets 25 Dec 23:00 local); context 83%.

## 34. HAND-OVER, PC clock 11:45 (2026-12-25): read this first (supersedes 33)
INSTALLED: pf9/gates2 2a7e2d8a5 (09:30; backup gremlin-data-20261225-0929).
MERGE5 DONE (11:03-11:32): pf9/gates3 b78f99f9c (worktree E:/RustBuild/wt/pf9-gates3) = gates2 + pf9/f-rust (Auto-Adjust make_room, same-type resize, central re-lay) + pf9/f-qml (chip edges, FlowCanvasMenu rows from abilities + guard, Options row, handles on the selection) + box f-tests (3 program + 9 test fixes) + seam reconciled to Rust (resizeItem(id,x,y,w,h,invert); option via optionsJson/setOption) + DROP FIX 66 a (flow_insert_actions.js empty onto = no box; QML test fails on the old file; behaviour test test_flow_drop_empty_map.py) + page 16 decisions D-16-LG6..LG11. Tests: core 2959, actions 460, ui 338, app 489/1 (data_calls count flake, passes alone), guards, QML 62/62.
RUNNING 11:45: scratch gates3_build.sh: release build (j3) -> installer (installers/trial9/...-b78f99f9c.exe) -> post-build steps 1-6,8. THEN: ask the user to close the program -> backup (stage1-backup.ps1) -> silent install -> start via the shortcut -> report the post-build.
BOX: the next batch, four Sonnet writers N-HIT, N-UNBOUND, N-LAYOUT, N-TESTS on box/n-base 4c8a8d0db (gates2 + f-rust + f-qml), contract claude/plans/2026-12-25-next-batch-contract.md, answers 62-77 all a; bundle src/box-next.bundle when done -> catch-up merge onto pf9/gates3 (or its successor) -> next build.
RULES ADDED TODAY (memory): flag rework when a change touches in-progress work; every status has a line per machine with IDLE since hh:mm; give the box its reading at the first minute of a batch so it never waits on the PC; one build per cycle (the user); split across PC and box; usage 93% at 11:13, all done by 99%.
LIVING DOCUMENTS updated 11:40: timings rows 24-25 Dec + a recheck line; audits README (4 folders); to-dos 271 (done), 272 (done), 273-277 open (morning questions 82/84/85, load flakes, picture contact sheets, LG4 menu strip, J3 rows); gripe list LG1-LG16 with answers to 77; plans README lines for every new plan.
- 11:42 INSTALLED pf9/gates3 b78f99f9c (the user: "you are supposed to install when ready. and not stop me from testing."; the program was already closed): backup gremlin-data-20261225-1141 (790 files OK), log install-gates3-20261225-1141.log succeeded, started via the shortcut. Post-build still running on the test deploy.
- 12:07 78 a + 79 a (all the right-click rows) for the next build cycle; LG18 View dropdown 89 a, 90 a: the box drawing V1-V3 (review/layout), VIEW-STUDY (Opus, read-only) -> claude/plans/2026-12-25-view-dropdown-study.md. PC idle otherwise until the box's batch lands (then the catch-up merge: box-next + 78/79 rows + the 3 small test fixes).

## 35. HAND-OVER, PC clock 12:20 (2026-12-25): read this first (supersedes 34)
INSTALLED: pf9/gates3 b78f99f9c (11:42; backup gremlin-data-20261225-1141): everything through the fix pass + the drop fix. Its post-build (11:36-11:54): behaviour 540/2 (frame drag expected; NEW test_flow_resize::test_the_three_size_ids_are_declared), parity only the F8 errors, unit NEW test_flow_make_flows_qml::test_the_menu_and_chart_rows_run_flow_save + test_writing_guide_text::test_help_text_follows_guide (+ J3). The new drop test passed.
BOX: next batch written (N-HIT, N-UNBOUND, N-LAYOUT, N-TESTS; answers 62-77 a), merged on the box as box/n-all, being built and tested on its VM; bundle src/box-next.bundle to come.
NEXT (when the bundle lands): ONE catch-up merge on the PC: pf9/gates3 + box/n-all + the right-click rows 78 a and 79 a (Undo/Redo with step names, Cut/Copy/Paste Here/Duplicate, Select Same Kind, Show in Setup, Zoom to Selection, Copy/Paste Format for boxes (size), Copy/Paste Settings, Align/Distribute, New Frame from Selection, Save Selection as Flow, History… and Rename on control boxes; each only where it applies) + the 3 small test fixes above -> build -> install as soon as ready (rule: install-when-ready).
THEN the View design pass (LG18; 89-99 a all approved; pictures approved 91 a; study claude/plans/2026-12-25-view-dropdown-study.md: Shown::Picked, views.rs, a <views> profile section like frames, 7 writers V-SPEC, V-CORE-FILTER, V-CORE-SAVE, V-UI, V-SETUP (PC), V-QML, V-TESTS (box); rough 105-165 min) from the catch-up base: contract first; give the box its reading at minute one.
RULES today (memory): flag rework when a change touches in-progress work; per-machine status lines with IDLE since; install when ready; one build per cycle; give the box its reading at the start; usage ~94%, all done by 99%.
Gripe list: claude/plans/2026-12-25-leaders-gripes.md (LG1-LG18, answers to 99). To-dos 273-277 open.
- 12:27 BOX NEXT BATCH bundled: refs/remotes/box-next/n-all 5def27c2b (core 2970/0, ui 2069/0, clippy clean, 8 QML on the VM; Default Layout wired; out-of-contract edits listed for acceptance; spec drafts 16 S63, S379-S385, 13 S193, Help topic, glossary row for the words round). MERGE6 (Opus, j3) started: pf9/gates4 = gates3 + n-all + right-click rows 78/79 + the 3 small test fixes + the box's base QML reds; then build + install when ready. View contract ready (claude/plans/2026-12-25-view-contract.md) for after.

## 36. HAND-OVER, PC clock 13:08 (2026-12-25): read this first (supersedes 35)
MERGE6 DONE (12:27-13:03): pf9/gates4 1c18f401b = gates3 + box/n-all (next batch 62-77) + right-click rows 78/79 (all but Rename: gap G-16-LG17-RENAME, needs the user: the map titles a control box by its system label) + the 3 small test fixes + spec (16 S386-S390, S373, 13 S194; box drafts kept). Tests: core 2972, actions 460, ui 367, app 490, guards, QML 66/66, unit only J3.
STARTED 13:08: scratch gates4_build.sh (release j3 -> installer -...-1c18f401b.exe -> post-build 1-6,8). INSTALL WHEN READY (rule): if the program is open, say once it needs closing and install as soon as it is closed.
VIEW PASS STARTED 13:08 from pf9/gates4 (bundle src/pf9-gates4.bundle): PC writers V-CORE-FILTER, V-CORE-SAVE, V-UI, V-SETUP, V-SPEC (worktrees E:/RustBuild/wt/pf9-v-*), box writers V-QML, V-TESTS; contract claude/plans/2026-12-25-view-contract.md; then MERGE7 -> build -> install.
WORDS ROUND pending for the user: the new menu words + messages + Undo names (MERGE6 report), "Unbound item" glossary row, Help topic "Unbound items and layouts", spec drafts 16 S63 S379-S385 13 S193; two choices: rename the row to "Save Selection as Flow…"? Ctrl+X/C/V for Cut/Copy/Paste Here?
- 13:15 INSTALLED pf9/gates4 1c18f401b (catch-up: box next batch + right-click rows): backup gremlin-data-20261225-1315 (OK), log install-gates4-20261225-1315.log succeeded, started via the shortcut. Box View bundle landed: refs/remotes/box-view/v-all c9b1ead4f (v-qml 93459e2d8, v-tests 5b5fadd42). PC View writers still running (wf_695d45b8-58d); then MERGE7 (gates4 + 5 PC View branches + box v-all + LG19 rename rows) -> build -> install.

## 37. HAND-OVER, PC clock 13:25 (2026-12-25): read this first (supersedes 36)
INSTALLED: pf9/gates4 1c18f401b (13:15; backup gremlin-data-20261225-1315): the box's next batch (chip hits, Show Unbound Items, Unbound group, Reset Layout + presets + Default Layout, failed-drop message) + the right-click rows 78/79 (no Rename). Its post-build was running at 13:15 (scratch postbuild_gates4.out): read it and list faults.
RUNNING: MERGE7 (Opus, j3) -> pf9/gates5 = gates4 + PC View branches (v-corefilter b53df43b0, v-coresave 187889d2b, v-setup 2c34b1533, v-ui bd4a63aa4, v-spec 2982d1e64) + box/v-all c9b1ead4f (v-qml, v-tests) + RENAME (LG19: Rename…/Clear Name on control boxes in the map and Setup menus through the one name owner; custom name as the title, "system · device" below) + tests_unbound.rs fix. MERGE7 does NOT build: the lead then runs gates5_build.sh (copy of gates4_build.sh with gates4 -> gates5) and installs when ready.
WORDS ROUND pending: MERGE6's menu words/messages/Undo names; "Unbound item"; Help "Unbound items and layouts"; spec drafts; "Save Selection as Flow…" rename?; Ctrl+X/C/V?; the View pass's words (V-SPEC drafts; glossary Overview vs the Device Library tab).
Box idle since ~13:15. Usage ~95%; context ~97%: COMPACTION NEAR.

## 38. HAND-OVER, PC clock ~13:45 (2026-12-25): read this first (supersedes 37)
MERGE7 running: pf9/gates5 = View pass only (Rename moved out: 104 a needs its own batch; MERGE7 writes that batch's contract in its report). Box triaging the gates4 post-build failures (box/g4-fix -> src/box-g4fix.bundle). NEXT: when MERGE7 reports -> merge box/g4-fix (if ready) -> build gates5 (copy gates4_build.sh) -> install when ready.
NEW DECISIONS: 106 a (LG20): File › Save Profile (Ctrl+S) in the editor via the program's existing save action + the program's existing unsaved-changes dialog when closing the editor. OPEN: 105 Rename re-scope (keep the waiting path saved by Ctrl+S; Module Setup shows waiting names and never drops them) vs the full 104 a rewrite (2-3 h); 103 Dry Run (the spec's Preview was never built: build as "Dry Run" with a Setup toggle + right-click › Inject, own design pass).
Gripes: claude/plans/2026-12-25-leaders-gripes.md (LG1-LG20). Context full: compaction next.
- 13:40 the user clarified 106/105: "use the save methods we already use so the program looks and feels the same. so the popup, the red buttons etc ... when I hit save on the bindign flow editor I expect the renames to be saved then as well." = 106 a confirmed (the program's own save and its own unsaved-changes popup with its red buttons) + 105 a re-scoped: renames wait like every edit and are saved by that Save (Ctrl+S in the editor = the program's Save Profile); Module Setup shows waiting names and never drops them. Next cycle. 107 (audit of not-built statements) open; 103 (Dry Run = the never-built Stage 3 Preview) open.
- 13:43 107 a (the user: "yes I want a audit first. then we will discuss it."): BUILT-AUDIT (Opus, read-only) checking every "not built yet" spec statement against pf9/gates4 -> claude/audits/2026-12-25-not-built-audit.md. Then discuss with the user (103 Dry Run waits for it).

## 39. COMPACTION HAND-OVER, PC clock ~13:55 (2026-12-25): read this first (supersedes 38)
INSTALLED: pf9/gates4 1c18f401b (13:15; backup gremlin-data-20261225-1315): leaders + saving with breaks + gates pass + fix pass + drop fix + the box's next batch (chip hits, Show Unbound Items, Unbound group, Reset Layout + presets + Default Layout, failed-drop message) + right-click rows 78/79 (no Rename).
RUNNING (background agents; notifications will arrive):
- MERGE7 (Opus, j3): pf9/gates5 (worktree E:/RustBuild/wt/pf9-gates5) = gates4 + the View pass (PC v-corefilter b53df43b0, v-coresave 187889d2b, v-setup 2c34b1533, v-ui bd4a63aa4, v-spec 2982d1e64 + box/v-all c9b1ead4f) + tests_unbound.rs fix. VIEW PASS ONLY: Rename moved out (MERGE7 writes the Rename batch contract in its report). MERGE7 does NOT build.
- BOX: triaging gates4's post-build failures (11 next-batch behaviour tests + resize reset-all + device image + diagnostics + help menu table) on box/g4-fix -> src/box-g4fix.bundle.
- BUILT-AUDIT (Opus, read-only): every "not built yet" spec statement vs the code -> claude/audits/2026-12-25-not-built-audit.md. The user wants to discuss it ("yes I want a audit first. then we will discuss it").
NEXT: when MERGE7 + box g4-fix land: merge g4-fix onto gates5 (or MERGE7's head), copy scratch gates4_build.sh to gates5_build.sh (gates4 -> gates5), run it (release j3 -> installer -> post-build 1-6,8), INSTALL WHEN READY (rule), report.
NEXT CYCLE (decided): Rename + Save-in-editor (LG19/LG20): 106 a File › Save Profile (Ctrl+S) in the editor = the program's own save + its own unsaved-changes popup with the red buttons; 105 a re-scoped: one owner of names = the waiting list (HeldLayouts pending names), which the map, Device Bindings, Keyboard AND Module Setup all write to and read from; Save writes everything incl. renames; Module Setup shows waiting names and never drops them; custom name as the title, "system · device" below (100 a, 101 a); Rename…/Clear Name in the map and Setup right-click menus. The user confirmed it's accepted ("is it accepted now?" -> yes).
DRY RUN DISCUSSION (open, questions 108-111 just asked; recommended a each): the spec's Preview (16 S211-S256, "not built yet: BINDING-FLOW stage 3", 80 statements) = the user's Dry Run. 108 name "Dry Run" everywhere; 109 a Dry Run toggle at the top of the Setup panel (beside the View dropdown) + View › Dry Run; 110 driven by real controllers AND injected input (nothing sent); 111 right-click Inject › Press / Release / Press and Release / Set Value… on control boxes and Setup controls, only while Dry Run is on. Then pictures, size, build.
OTHER OPEN: words round (MERGE6's menu words/messages/Undo names, "Unbound item", Help "Unbound items and layouts", spec drafts, "Save Selection as Flow…"?, Ctrl+X/C/V?, the View pass words incl. "Overview" vs the Device Library tab); to-dos 273-277.
RULES (memory): flag rework on any change touching in-progress work; per-machine status lines with IDLE since; install when ready; one build per cycle; give the box its reading at minute one; check the code, not the spec, before saying something exists (the Preview mistake); usage ~95-96%, everything done by 99%.
Gripe list: claude/plans/2026-12-25-leaders-gripes.md (LG1-LG20; answers up to 107).
- 13:50 MERGE7 done 13:21-13:50: pf9/gates5 83c00a62d = gates4 + View pass (no conflicts; tests_unbound declared+fixed; FlowViewPicker noAction; Help 'Unbound (N)'; map files). Tests: core 2996, actions 538, ui 385, app 490, action_guard 53, control_api_guard 11, QML 67, py guards 62, all pass. Rename NOT in it (next cycle, re-scoped 105 a; MERGE7's set-aside WIP: scratch rename_wip/ — built on the waiting path, which IS the re-scoped design: reusable). gates5 build started 13:50 (scratch gates5_build.sh -> gates5_build.out); install when the installer is ready.
- 13:56 box (g4 triage): Setup header 'Unbound (N)' counts ROWS (a dropped flow of 3 boxes = 1 row) as built; N-TESTS expected boxes. Triage keeps rows (test fixed, comment). For the words round: ask the user rows vs boxes (boxes = small change in ui unbound.rs group_json + test).
- 13:57 116 a (the user: "116 ok"): 'Unbound (N)' counts ROWS, as built; the box's triage fix (test to rows) stands. 115 a: SPEC-TAGS (Sonnet) clearing stale tags on pf9/spec-tags (from gates5).
- 13:58 box g4 triage DONE: refs/remotes/box-g4fix/g4-fix 6d4e6e690 (bundle sha a4601308.. verified; 7 files +84/-20; merges cleanly onto gates5). 12 TEST faults fixed (menu order, chips off-view, chip drawn width, frame rect shape, Top to Bottom scope, folded Setup panel); 2 PROGRAM faults fixed: the option-off drop note (contract 5 a sentence 'Added as an unbound item; Options › Show Unbound Items shows it.' was not wired: ui edits.rs note_hidden_drop + unbound.rs ADDED_UNBOUND) and Help 'Layout ›'/'Default Layout ›' arrows dropped. Parity device_image + diagnostics not reproduced (load flakes; to-do 274). Goes into the next cycle's merge. Box idle since ~13:58.
- 14:00 SPEC-TAGS done 13:56-14:00: pf9/spec-tags e619956cf (from gates5): ~660 stale tags cleared; 76 Stage 3 statements still 'not built yet'; S263/S264/01 S275/06 S201/16 S49 'built in part'; S326 dropped (D-16-STALE-TAGS quoting '115, ok'); page 13 ids updated; gap BINDING-FLOW-01-UNBUILT narrowed to Stage 3. Docstring test_flow_edit_in_place.py:333 still names S326 (harmless). Goes into the next cycle's merge.
- 14:01 Dry Run: 112 a, 113 a, 114 a (the user: "112, ok / 113, ok but shoudl that mean a start and stop point? is there a use case for that? / 114, ok"). 114 a = SPEC CHANGE approved: 16 S217 bar words, S245 (sounds/speech/commands really run per Options › Dry Run; OSC off by default; Load Profile never), S247 'Not in Dry Run', S249 (vJoy/Xbox/keys/mouse never leave). 118 asked: a Start Point that remembers its Inject + Run Section (F5). The user asked to go through the whole feature again.
- 14:03 117 a (the user: "117 ok"): the box writes RENAME + SAVE-IN-EDITOR on box/rename from pf9/gates6 bf14f5904 (= gates5 + box/g4-fix + pf9/spec-tags; worktree E:/RustBuild/wt/pf9-gates6; bundle src/pc-gates6-base.bundle sha b62ec3eb..; WIP copied to review/rename_wip/). Design: one owner = HeldLayouts waiting names; Module Setup joins (reads waiting names, renames through the owner, its save never drops them); map Rename…/Clear Name (FlowCanvasMenu + FlowSetupMenu, Device Bindings' editor, one Undo, flowEditor.control.rename/clearName); File › Save Profile (Ctrl+S) = existing save; close with unsaved work = existing dialog. Returns src/box-rename.bundle. Then PC: merge onto gates6, compile check, build (gates6_build.sh), install when ready.
- 14:03 118 a (the user: "118 ok"): Start Point (Set as Start Point in the Inject menu, one at a time) + Run Section (F5) in the Dry Run bar; not saved. Dry Run design settled (108-114, 118). Pictures asked of the box (second helper, review/dryrun/, 6 screens). Next: pictures -> user -> size check -> its own cycle. The logic checker discussion is next (the user: "the logic checker will be next").
- 14:09 123 b (the user: "just a simple sentance: Dry Run: nothing is sent to vJoy, Xbox, keys or the mouse."): the Dry Run bar's sentence is fixed, exactly that; what runs shows in Options › Dry Run and the WOULD SEND list ('ran' marks). Approved on-screen words.
- 14:14 gates5 (View build) post-build: 31 failed / 562 passed behaviour+unit. Already fixed by box/g4-fix (in gates6): resize reset-all, 11 next-batch, help menu table. NEW: test_flow_views x16 ('no flowViews item': likely folded Setup panel, box's blind ASSUMED names); central_gates nothing-saved + grid profile-unchanged (views saving?); guards: checkbox_words x2 + flow_names ('tick' words in the View code), row_lookup, growing text (FlowViewPicker?), help topic links; pipe_wire -Infinity (pre-existing?). V-FIX (Opus, j3) on pf9/v-fix from gates6 bf14f5904. The gates5 installer stays queued for install when Gremlin closes (install-when-ready; faults listed).
- 14:14 the user approved the Dry Run pictures D1-D6 ("approved, unless you have comments?" with the contact sheet). Comments raised as 129-132 (lit colour = the live view's lights; WOULD SEND header now that sounds/commands run; Options › Dry Run as menu rows not a dialog; Stop Point stops before the box). Logic checker 119-128 still open (the app's auto-reply wrongly guessed the image was the checker list).
- 14:16 129 b (the user: "I like the colors chosen, it shows a new mode. so that is a good visual aid."): Dry Run keeps the drawn colours (amber lit paths + bar, cyan Start, magenta Stop, red would-send). SPEC CHANGE to 16 S239 (Dry Run's lights differ from the live view's, on purpose: 'it shows a new mode'). Knock-on: the checker's 'Check this' mark (125 a) must not be amber; propose another colour when 125 is answered. 130-132 open.
- 14:18 the user: "have the box correct the image in accordance with your statments. then we will review it again." = picture corrections per 130 a (header 'WOULD SEND'), 131 a (Options › Dry Run › 3 checkable rows, help as hover notes), 132 a (Stop Point stops BEFORE its box), + one loop row at a time. Sent to the box; review again after. 130-132 count as the drafts the user will re-review in the pictures.
- 14:22 the user: "113 is approved" (read as 133 a: the corrected Dry Run pictures approved; 130 a header 'WOULD SEND', 131 a Options › Dry Run › rows, 132 a Stop Point stops before its box). Dry Run DESIGN SETTLED (108-118, 123 b, 129 b, 130-132 a). Not started building; asked.

## 40. HAND-OVER, PC clock ~14:35 (2026-12-25): read this first (supersedes 39)
INSTALLED (user's PC): pf9/gates4 1c18f401b (13:15). QUEUED: the View build pf9/gates5 83c00a62d (installer E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-83c00a62d.exe); scratch install_gates5.sh is waiting in the background for Gremlin to close, then backup -> silent install -> start via the shortcut (output scratch install_gates5.out).
RUNNING:
- BOX: RENAME + SAVE-IN-EDITOR (two Sonnet writers r-names, r-save) on box/rename from pf9/gates6 bf14f5904 -> src/box-rename.bundle. Design in section 39 + the 14:0x lines (one owner = HeldLayouts waiting names; Module Setup joins; map Rename…/Clear Name; File › Save Profile (Ctrl+S) = existing save; close with unsaved work = existing dialog).
- PC: V-FIX (Opus, j3) on pf9/v-fix from pf9/gates6: the View build's post-build faults (test_flow_views x16 'no flowViews item' = likely folded Setup panel + the box's ASSUMED names; central_gates nothing-saved + grid profile-unchanged (views saving?); guards checkbox_words x2, flow_names ('tick' in the View code), row_lookup, growing text, help topic links; pipe_wire -Infinity (pre-existing?)).
BASE pf9/gates6 (worktree E:/RustBuild/wt/pf9-gates6) = gates5 + box/g4-fix 6d4e6e690 (12 test faults + 2 program faults fixed) + pf9/spec-tags e619956cf (~660 stale tags cleared; only Stage 3 'not built'; S326 dropped).
NEXT: when box/rename and pf9/v-fix land -> merge both onto pf9/gates6 (MERGE8; watch page 16 and FlowSetupMenu/FlowCanvasMenu seams) -> compile + suites + guards + QML -> copy scratch gates5_build.sh to gates6_build.sh (gates5 -> gates6) -> build -> INSTALL WHEN READY -> post-build -> report.
PARKED: DRY RUN, design settled + pictures approved: claude/plans/2026-12-25-dry-run-design.md (to-do 278). Pick up after the token reset (2026-12-26 05:00 UTC) and only on the user's word. LOGIC CHECKER discussion open (to-do 279; questions 119-122, 124-128 in that file's section 9).
DECIDED TODAY (after section 39): 105 a re-scoped + 106 a (Rename/Save, accepted), 107 a audit (only Stage 3 unbuilt), 115 a tags, 116 a Unbound (N) counts rows, 117 a box writes Rename+Save, Dry Run 108-118 / 123 b / 129 b / 130-133 a, 135 a park.
OPEN: words round (MERGE6 menu words/messages/Undo names, "Unbound item", Help "Unbound items and layouts", spec drafts, "Save Selection as Flow…"?, Ctrl+X/C/V?, View pass words incl. "Overview" vs the Device Library tab, the box's drop note sentence, the Rename/Save sentences when the box reports); to-dos 273-277, 279.
USAGE: 96% at 14:23; everything done by 99% (user). Lean: one agent per job, no extras.
- 14:32 Logic checker decided 119-122 + 124-128 a and parked with Dry Run (to-do 279; design file section 9; LG22). Size answered: about a third of Dry Run (rough guess). The user asked what tidying up remains.
- 14:35 View build pf9/gates5 83c00a62d INSTALLED (log E:/RustBuild/tmp/install-gates5-20261225-1435.log, succeeded) and started (PID 27172) — BUT the backup step failed (PowerShell execution policy via bash) and the script didn't stop. Last good backup: gremlin-data-20261225-1315. Script fixed (Bypass -File + stop without BACKUP OK); the final build's install takes the next backup.
- 14:48 the user started gripe list 2 (record only): claude/plans/2026-12-25-gripe-list-2.md.
- 14:59 box cleanup (the user: "check with the box and let it clean up its folders if it is asking to." / "but only the ones you dont need"): VM D: was 14.9 GB free (under the 22 GB floor; r-names' VM builds blocked). Approved: VM debug/release in 14 finished job folders (~77.5 GB; keep target-r-names, target-g4fix, deploy-g4fix, D:\src); box w1fix/<job>/target of 13 merged jobs (~72 GB); box old clones (~160 GB) only if clean and every branch head is in a fetched bundle (skip + list otherwise; care with tm9, f8b). Keep list: renamejob, g4fix, limits, image kit incl. dryrun.py, xwin, qt, e2e, t9fix, pp-target, native-check.
- 14:59 box r-save DONE (box/r-save ea8655ca9e, 14:07-14:22 box clock): File › Save Profile (Ctrl+S) first File row via new declared id flowEditor.profile.save (main window's own save, shared saveThen in MainProfileSave.qml); close with unsaved work = the program's Unsaved Changes popup with Save / Don't Save (closes, changes stay in the open profile) / Cancel (DismissibleDialog ask() takes an optional middle word). Spec 16 S394-S396 + D-16-RENAME-SAVE (gap G-16-LG17-RENAME closed), 05 S197 (+S26/S129), 03 S162. WORDS for the round: popup 'You have unsaved changes in the current profile. If you close this window now, they stay in the open profile, but they aren't on disk until you save.', 'Don't Save', 'Save Profile'. Caveat: its behaviour tests ran on the older deploy-g4fix with the new QML copied (VM disk); re-run on the real build at MERGE8. r-names still writing.
- 15:02 box cleanup DONE: VM D: 14.9 -> 81.6 GB (debug/ in 12 folders; deploy-nbcore + target-cfix-gp skipped: no CACHEDIR.TAG); box (a) build output 152 -> 222 GB; box (b) 65 clean, fully-bundled clones removed, 220 -> 266 GB. 71 clones (~136 GB) KEPT (unsent branch heads or uncommitted edits; list Z:/projects/program-plugins/review/box-cleanup-skipped.txt; incl. tm9, w2, f8b (F8, to-do 273 q82), ocp/ocpt9, gaps originfix-frames). Lead: leave the skipped ones (plenty of room).
- 15:02 box r-names DONE (box/r-names 10322666d0, 14:03-15:02 box clock): one owner = HeldLayouts waiting names for Module Setup (shows waiting names, renames/Undo through the owner, its Save writes the device's waiting names then clears), the map, Device Bindings, Keyboard; a claim write no longer drops waiting names. Map + Setup row Rename…/Clear Name (Device Bindings' 'Your name' editor), one Undo step, ids flowEditor.control.rename/clearName; title = custom name + small line '<system name> · <device>'. VM: core 2999, ui 1931, app 1665, action_guard 53, flow guards 56, QML 63/67 (4 base reds: box_text, chips, lane_words, value_editor = V-FIX area?), clippy/fmt clean. Not run: behaviour on a release. WORDS: Rename…, Clear Name, '<system name> · <device>', 'Undo Rename Button 1 (Device Bindings)', 'This control can't be renamed.', 'This control has no name of its own.', 'The layout changed elsewhere; your unsaved layout changes for X were dropped.' GAPS: OSC's and Xbox output's own name files don't join the owner; a Module Setup rename for a device with no module file waits for its own Save. Next on the box: combine into box/rename + release build + touched behaviour tests, then bundle.
- 15:03 the box's kept-clones list copied to claude/audits/2026-12-25-box-cleanup/box-cleanup-skipped.txt; to-do 280 added (decide per clone later; f8b holds the F8 work for 273 q82, linked).
- 15:05 V-FIX DONE 14:14-15:04: pf9/v-fix 06ad08a8b (on gates6). Program faults fixed: viewsJson unreadable by window.read (FlowViewPicker text), viewsJson stale zoom (refresh on view_changed), switching back lost the pan (FlowCanvas.placeView). Test faults fixed (window size, row way in, start key, serial rule, two-device test -> Rust test). 'tick' -> check/select/clear everywhere incl. action id flowEditor.overview.check, Setup JSON key, spec 16 S55 S59 S63 S66 S105 S106 S346 S391-S393, 13 S169, glossary 552. row_lookup, picker label width, Help Views link. pipe_wire -Infinity = load timeout in tools/gremlin_mcp (not program; to-do 274). Tests: core 2996, ui 2095 (1 history timing flake, to-do 274), action_guard 53, QML 67, py guards 225 (J3 only), behaviour 189 (frame drag only). Overlap with box: WindowBindingFlowEditor.qml 1 line. WORDS: 'Showing: nothing selected', 'Select or Clear in the Overview', 'No checkbox state x.', Help Views text. QUESTION 147 (gap G-16-VIEW-STATUS-ONE-DEVICE): clearing every device -> 'Showing: nothing selected'? control-api-help.json refresh at postbuild step 6. Deploy folder now holds the v-fix build. NEXT: MERGE8 = pf9/v-fix + box/rename when its bundle lands.
- 15:09 147 a (the user: "147, ok"): the status bar reads 'Showing: nothing selected' whenever nothing at all is drawn, whichever checkboxes caused it (closes gap G-16-VIEW-STATUS-ONE-DEVICE). Small: goes into MERGE8 (tonight's build) with a test. 148-150 asked (82 test-only now; 84 after reset; 85 option with GL1 tabs after reset).
- 15:13 148 a ("148, ok do it now.") + 149 ("149, lets do it now.") + 147 a: SMALL3 (Sonnet, j3) on pf9/small3 from pf9/v-fix: status 'nothing selected' when nothing drawn; test_vjoy_viewer_complaint presses message.updateFiles on its private copy (test only); FlowPlan test-only fields removed. Goes into MERGE8. 150: the user explained it as jump to the tab/row/button whenever a control moves or is pressed; today (code): follows buttons and hats only (not axes), paused while the profile runs (live_follow may_follow, 03 S114), and S106 opens the control's VIEW (replacing the main screen). 151 asked.
- 15:15 151 adjusted by the user: "I dont want it to work when the profile is running becuase then it work be swtiching while im playing games." = following stays PAUSED while the profile runs (as today, 03 S114). Remaining 151 a parts (no second option; axes past a small threshold; with GL1 tabs switch to/open the control's tab, open its Setup row, outline its box; after the reset) restated for confirmation.
- 15:23 GL2 design agreed ("ok, agreed"): one option Switch the Map to the Control You Move: today's press-following + axis movements via the input significance owner (JoystickInputSignificant: more than a third of travel; first reading only starts the record); never while the profile runs; any different control (same device too) moves the map + highlights; the same control already shown doesn't re-jump; with GL1 tabs switch to/open its tab, open its Setup row. Build after the reset with GL1.
- 15:24 SMALL3 DONE 15:13-15:23: pf9/small3 dd3581737 (on pf9/v-fix). 147: status.rs 'Showing: nothing selected' when no device shown (S66; D-16-VIEW-STATUS-ONE-DEVICE; test clearing_every_device_reads_nothing_selected). 148: test_vjoy_viewer_complaint now converts its private copy at start-up through the Update Files window (convert.chooseZip / saveZipAndConvert / keepThem; no message.updateFiles for profile.load), 11/11 pass on the deploy; testdata untouched. 149: FlowPlan dead fields removed (name, boxes, control, under, lost_osc_targets, other_devices, facts; plan_flow 'at'; flow_facts; PlanFacts vjoy_controls/osc_targets_lost/other_devices; plan_lines vjoy_controls + LinkPlace), 6 tests removed. core 2990, ui flow_editor_window 322 + insert_flow 16, clippy/fmt clean, guards OK (J3 only). MERGE8 = pf9/small3 (contains v-fix) + box/rename.
- 15:37 box/rename bundle fetched: refs/remotes/box-rename/rename 273ec52f6 (sha 8d085847..; 64 files +1933/-81; = r-names + r-save + ids/S122a tag + harness close_all Don't Save). Box checks: ui 1931, app 1665, behaviour 122/17 (the 17 = base reds already fixed by V-FIX). MERGE8 (Opus, j3) started on pf9/gates7 (worktree E:/RustBuild/wt/pf9-gates7) = pf9/small3 + box-rename/rename; 5 conflicts (tick->check vs rename). Then: lead builds gates7 (copy gates5_build.sh -> gates7), install when ready with the FIXED backup step (install_gates5.sh -> install_gates7.sh), post-build. Box idle; told to delete its r-names-base comparison build.
- 15:54 MERGE8 DONE 15:37-15:54: pf9/gates7 ed1a739b3 (merge of small3 + box/rename; conflicts resolved with V-FIX words; page 16 RENAME + SAVE map entry; control-api-reference regenerated). Tests: core 2993, ui 2111, app bins 525, action_guard 53, control_api_guard 11, QML 68, py guards 193 (J3 only). Build started (scratch gates7_build.sh); install_gates7.sh (backup enforced) runs when the installer is ready.
- 15:58 gates7 INSTALLER READY 15:58 (E:/RustBuild/installers/trial9/Gremlin-Platforms-R2-2.0.7-Setup-trial9-ed1a739b3.exe). Picture gate 'NOT PASSED' as for every build today (no compare run while the user uses the program; 80 a pictures don't block; install-when-ready). install_gates7.sh is waiting for Gremlin to close (PID 8920), backup enforced. Post-build running on the test copy. GL7: the user 'have the box build each of these so I can see them' -> pictures I1-I6 asked of the box (review/ideas/).
- 15:59 FINAL BUILD INSTALLED 15:59:39: pf9/gates7 ed1a739b3 (log E:/RustBuild/tmp/install-gates7-20261225-1559.log); BACKUP OK first: E:/RustBuild/backup/gremlin-data-20261225-1559 (790 files); started via the shortcut (PID 36012). Post-build still running on the test copy.
- 16:07 GL7 159-164 a saved ("ok lets save all of these as well."). To-do 281 = gripe list 2 (GL1-GL7), parked for after the reset.
- 16:15 PUSHED at the user's word ("let push it as a normal push, this program is not released so this build is fine to push. its fine if ci fails. i just want to make sure all of our work is online"): pf9/gates7 ed1a739b3 -> origin/rust-port (fast-forward from cef49c1cb; 2,675 commits); mem/tools -> origin/mem/tools (new branch). Local rust-port in the main checkout (aa889ccc1) NOT moved (it's the user's working copy). CI may run; failures accepted by the user.
- 16:21 gates7 post-build DONE: parity_ui 467 passed / 1 failed (device_image: known flake, to-do 274) / 16 errors; behaviour 88 passed + frame drag (expected) + trial9_editor_line b1; unit all pass except J3 (expected). ONE CAUSE for the 16 parity errors + b1: 'Binding Flow Editor - <profile>.xml stayed open; it may be asking about unsaved changes' = the new Save-in-editor close question (106 a) blocks the tests' editor close; the box's harness fix (parity_ui close_all answers Don't Save) doesn't cover these tests' close path. TEST fault, no program change; fix after the reset (to-do 282).
- 16:30 168 a ("168 yes"): PUSHED items 2-7: rust-port ed1a739b3..1b5b6ff5b (control API reference), mem/tools 7b84a8c01..994a8be04 (build scripts, box notes, box kit, 20 Dec mock-ups, records). 169 a ("169, if we dont need them, then yes."): deleted 16 local branches + their worktrees (heads, for a restore via the reflog: act/merge bc8d18bc7, act/oscfix 6ff598ac4, after/after-describe 0140de9f4, after-golden 21525b76f, after-modes 5e49b3e93, after-nodevice 7ecdf7e94, after-registry 393eb5dcf, after-winkey 8f5751925, bf/carry-fix 4f9f5cbc0, pf8/guards 409fc3798, pf9/e2echk 0faebc98c, pf9/gates 3a0fc617b, pf9/nbdry e9b4751eb, pf9/postc4 bd48c0acd, pf9/t9p3pre f8cbabf51, scout/b fd38b412e) + refs/remotes/box-view/v-all. Kept: pf/trial2, plan/program-plugins, the old frozen experiment. Worktrees now 219.
- 16:34 136 a ("136 ok"): worktree clean-up running (scratch wt_cleanup.sh -> wt_cleanup.log): removes only worktrees that are clean AND whose HEAD is on GitHub (origin rust-port/mem/tools/Gremlin-Platforms/develop); keeps pf-trial2, act-stage2, pf9-gates7, plugins-study, the main checkout, the frozen experiment, anything unsaved or not on GitHub; branches kept. Then the words-round list + final hand-over. 165 asked about room: box 264 GB, VM ~79 GB free; recommended leaving the warm folders.
- 16:36 165 a ("165 ok, leave it."): the box keeps today's merged copies and both warm VM build folders until the post-reset work is done (no space pressure).

## 41. END-OF-DAY HAND-OVER, PC clock ~17:00 (2026-12-25): read this first (supersedes 40)
INSTALLED on the user's PC: pf9/gates7 ed1a739b3 (15:59; backup E:/RustBuild/backup/gremlin-data-20261225-1559, BACKUP OK) = Stage 1 + 2 + leaders + gates + fix passes + drop fix + the box's next batch + right-click rows + View pass + V-FIX + SMALL3 (147/148/149) + Rename + Save in the editor. Its post-build: all good except one TEST cause (17 tests can't close the editor past the new close question: to-do 282), the frame-drag test (expected), J3 (expected), device_image flake (274).
GITHUB (pushed at the user's word, 16:15 and ~16:45): origin/rust-port = 1b5b6ff5b (gates7 + the regenerated control API reference); origin/mem/tools = 994a8be04 (records incl. build scripts, box notes, box kit, pictures). Records commits after 994a8be04 are LOCAL ONLY (the user: "ask me before uploading anything"). The main checkout E:/Users/Stacie/Documents/GitHub/Gremlin-Platforms still has local rust-port at aa889ccc1 (the user's working copy; not moved).
TIDY-UP DONE: 16 old branches deleted (heads in the 16:45 line above); 205 merged+clean worktrees removed (branches kept; log scratch wt_cleanup.log); 14 worktrees kept: pf-trial2, act-stage2 (records), pf9-gates7 (final line), plugins-study (this session), the main checkout, the frozen experiment, and 8 with trivial unsaved edits (act-libfix whitespace, pf9-gates2/3/4/5 + pf9-leaders regenerated control-API files, precheck-b2 test outputs, tests-op-core one test line). E: 676 GB free. Box: cleaned (~183 GB), keeps today's copies + warm folders till after the reset (165 a); 71 kept clones (to-do 280).
PARKED for after the token reset (reset 2026-12-26 05:00 UTC), each needs the user's word to start:
- Dry Run (to-do 278; claude/plans/2026-12-25-dry-run-design.md; pictures claude/audits/2026-12-25-dryrun/).
- Logic checker (279; same file, section 9; pictures still to make).
- Gripe list 2 GL1-GL7 (281; claude/plans/2026-12-25-gripe-list-2.md; pictures 2026-12-25-layouts/, 2026-12-25-ideas/): view tabs, follow presses + axes, Setup headings, zoom-out lines, Top to Bottom, four layout patterns, six map tools.
- Test close-question fix (282); words marked approved in spec/glossary + MERGE6's 8 messages (283); flakes (274); picture sheets (275); menu strip LG4 (276); J3 rows (277); the box's kept clones (280).
OPEN QUESTIONS: 139, 140, 142-146 (more tab ideas, GL1); 170-172 DECIDED a ("approved"; next batch, to-do 283); 173 a ("a"): the 8 trivially-dirty worktrees removed too (branches kept). Worktrees now 6: the main checkout, act-stage2, pf-trial2, pf9-gates7, plugins-study, the frozen experiment. E: 679 GB free.
WORDS ROUND: approved ("approved the word list"): claude/plans/2026-12-25-words-round.md.
RULES ADDED TODAY (memory): ask before uploading anything; install-when-ready backup must confirm BACKUP OK (Bypass -File); flag rework; per-machine status; check the code not the spec before saying a feature exists.
BOX SESSION (2026-12-25 17:25): the box is now bridge:session_01QYbG4s7snwEUrNz1rC12Cw (replaces session_019nw5XxvFxnXPWh3C7nd3pd).
