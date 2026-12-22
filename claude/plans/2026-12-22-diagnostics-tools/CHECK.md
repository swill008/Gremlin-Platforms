# Skeptic check of the diagnostics toolbox catalogue (D-SKEPTIC, 2026-12-22)

Read-only check of `IDEAS.md` in this folder, 04:18 to 04:21 by the machine clock. Paths are in
`E:\RustBuild\wt\act-stage2`; `N` = `native/crates`. Each proposal was tested against the code and
`claude/control-api-reference.md` (not only `HAVE.md`), the pain lines it cites, its cost and the project rules
(off means off for Trace rows, no artifacts, History is configuration only, the layer rule, Xbox output has no
claims, no legacy compatibility, temporary code has a removal plan, program files under 1,500 lines).
"Unverified" marks anything I did not read. Verdicts: KEEP, CHANGE (how), DROP (why).

## 1. Facts found that correct or settle IDEAS.md

1. **A test-home marker already exists.** `TEST_HOME_MARKER = "gremlin-test-home.marker"` and
   `is_marked_test_home` (`N/app/src/test_mode/snapshots.rs:278-285`); snapshots refuse an unmarked home
   (`N/app/src/test_mode/rig_calls.rs:116-126`); the behaviour harness writes it (`test/behaviour/harness.py:69`, `:200`)
   and so does `tools/memory_parts.py:58`; a test already checks that `support.bundle` stays inside the test home
   (`N/app/src/shell/diag_calls/tests.rs:703`). Neither HAVE.md nor IDEAS.md mentions it. G1 should build on it.
2. **The device-library folder does go through the folder owner.** `library_dir` uses `"device-library-folder"`
   through `configured_child` (`N/core/src/data_folder.rs:190-191`). The list IDEAS.md cites at `:285-292` is a
   test helper's key list (`fn folders` in the tests, `:281-292`), not the owner's list. The "unverified" in
   IDEAS.md item 1 is settled: yes.
3. **The last-profile reader** is among `N/core/src/library_profiles.rs`, `N/app/src/shell/start_steps.rs` and
   `N/app/src/shell/program/start_window.rs` (grep for last/recent profile; exact function unverified).
4. **`health.list` is not program health.** `CHECKS` are profile-content checks: "the four checks over the rows of
   a profile" (`N/core/src/health.rs:3-4`, `:28-34`: notFound, usedTwice, noBindings, notPlugged, notLinked). IDEAS.md
   item 7 calls them the doctor's first checks; they fit only as one "profile" section.
5. **The trace already has a section registry.** `register_snapshot(section, provider)` for the State snapshot
   (`N/core/src/trace/control.rs:155-165`, 01 S146-S150). O2 would be a second registry of named sections.
6. **`test.snapshot` / `test.restore` already exist** (file snapshots of the test home, reference near `:2087`), so
   the name `diag.snapshot` would clash in meaning.
7. **A log-view precedent exists.** `N/app/src/shell/ctl_calls/log_calls.rs:4`: "decision 5a: errors are a view of the
   existing `log` call, `which: "errors"`, not a call of its own". `log.since` already follows a rotation into `.1`
   (`:10-11`, `:181-183`).
8. **`program.ping` does not give stacks**; S92 says they "are not promised" and stay in system.log
   (reference `:1532-1546`). So A3 is new. The sampler walks after resuming each thread, "so nothing that may take a
   lock runs while it is stopped" (`N/os_win/src/stall_report.rs:11-13`), and frames are named "by the nearest
   function their module exports" (`:15-16`): a Rust frame is often not its real name without the .pdb.
9. **On-demand dump is nearly there.** `dump_into` already accepts no exception pointers (`N/os_win/src/crash_dump.rs:370-388`);
   flags today are `MiniDumpNormal | MiniDumpWithThreadInfo | MiniDumpWithUnloadedModules` (`:384`).
   `SetThreadDescription` appears nowhere under `N` (grep), so the thread-name gap is real.
10. **Spec numbers.** Page 01's highest is S213 and page 13's is S130 (grep of the bold S numbers); with the Memory
    plan's S214 and S131, drafts from 01 S215 and 13 S132 are correct.
11. **File sizes.** `tools/gremlin_mcp/server.py` is 2,306 lines (Python is outside the 1,500 guard,
    `test/unit/test_file_sizes.py:16`, but AGENTS.md:150 says a new feature gets its own module, never appended to a
    big file); `N/os_win/src/diagnostics.rs` 1,239; `N/ctl/src/cli.rs` 1,120; `N/app/src/shell/window_calls.rs` 762
    (has its own `register`, `:246`; `window.resize` at `:417`, `:436`).
12. **Agent count arithmetic.** The Memory plan has 7 agents (`claude/plans/2026-12-22-memory-trace/OPTIONS.md:154-164`),
    so Batch A is 7 + 3 = 10. The summary line "5 Memory agents + 3 new = 10" is wrong; IDEAS.md:193 has it right.

## 2. Verdicts, ranked items

| # | Item | Verdict | Reason and evidence |
|---|---|---|---|
| 1 | G1 test-home fence + `test.paths` | CHANGE | Key the fence off the existing marker (`snapshots.rs:278-285`), not a new "is it the Windows profile folder" test: test mode with an unmarked home refuses to start, which covers the real folder and any other. Put the fence in `DataFolders` (`data_folder.rs:52`, fallback `:95`), which already owns all nine keys including `device-library-folder` (`:190-191`). Pain fit is exact (PAIN.md:44-55). Effort 3-8 min stands. |
| 2 | G2 `--test-home`, resource search, `tools/test_copy.py` | CHANGE | Make `--test-home` the one way and remove the `USERPROFILE` override from the harnesses in the same change (no legacy, two ways otherwise: `harness.py:115-155`, `memory_parts.py`). `test_copy.py` also takes a hash of the real data folder before and after and fails on any change (a canary for tools that bypass the program, which the fence cannot see). Resource search fix is right (`paths.rs:16-29` only walks parents). The Memory tool needs real windows on a side screen, so the `--screen N` exception in the draft is needed, not optional. |
| 3 | A1 `window.move` / `window.state` / `screens.list` | KEEP | No move call exists (reference has only `window.resize`, `window_calls.rs:417`). Pain is real (PAIN.md:62-65, 10 ms guard thread). Put it in a new file beside `window_calls.rs`; where its registration lands is unverified. |
| 4 | A2 `tray.set` + normal-mode tray read | CHANGE | `tray_host.rs` (454 lines) has no public hide/show function found by grep, so the call cannot "only call into" it without editing it, and MEM-HOOKS owns that file in Batch A. Give A2 to MEM-HOOKS, or stagger TB-WIN after it. |
| 5 | S1 client coverage and self-check | CHANGE | Keep `gremlin_call`, `qt.log`/`hello`/`help` tools and `--selftest` (the 2026-12-19 failure, PAIN.md:115-117). Put them in a new module, not in the 2,306-line `server.py`. Drop the new gremlin-ctl words from the "now" list: `gremlin-ctl call` already reaches every call (HAVE.md:90); words are convenience, and MEM-API already owns "ctl words" in Batch A (OPTIONS.md:162), a file clash with TB-PY. |
| 6 | A3 `program.stacks` | CHANGE | New and safe by design (fact 8). But frames are nearest-export names, so the claimed "30-120 min to a few minutes" holds only if the answer is resolved with the .pdb: resolve in-process (dbghelp, as `tools/resolve_freeze.py` does) or say in the answer how to resolve it. Windows wait chains do not see Rust mutexes (unverified which mutex type the program uses), so the 12-13 same-thread deadlock (PAIN.md:33) would still need ST11. |
| 7 | O1 `doctor.run` | CHANGE | Keep the registry and guard test. Do not describe `health.list` as its first checks: they are profile checks (fact 4); register them as one "profile" section and keep the Health window as is. Add the missing checks below (known-noise errors, other running copies). Each check must read through its owner: driver checks through the output modules / `drivers.status`, never vJoy directly (layer rule). `SUMMARY.txt` and generated parts go in a new module, not `diagnostics.rs` (1,239 lines). |
| 8 | O2 facts / snapshot / compare + `env.report` | CHANGE | Build it on the existing `register_snapshot` registry (`trace/control.rs:155-165`), giving each section a structured form, a privacy class and a bundle flag, so the trace State snapshot and `diag.facts` are one owner, not two. Rename `diag.snapshot` (clashes with `test.snapshot`, fact 6), e.g. `facts.keep` / `facts.compare`. MEM-API already owns `trace_program.rs` (OPTIONS.md:162), so it is the right owner. Computer name joins the scrub (`diagnostics.rs:235`, `:303`). |
| 9 | S2 previous-run record + `crash.list` | KEEP | After question 4. A marker file is not a Trace row, so off-means-off is not broken, but say it in the spec. |
| 10 | A4 `log.search` | CHANGE | Make it a view of `log.since` (optional `after`, add `since` time, pattern, `which: "all"`), following decision 5a (`log_calls.rs:4`), not a third log call. Same effort. |
| 11 | R1 API journal row | KEEP | Argument values off by default except a declared safe list; write its line in the O3 session format from day one so recording needs no second format. Control owner location unverified. |
| 12 | T1 fire drills | KEEP | Test mode only, bounded. Note it does not fix the known-noise pain it cites (PAIN.md:118-119); see missing item 5. |
| 13 | R2 Path row + `binding.explain` | CHANGE | Move out of "now" into its own batch with `perf.latency` before and after: it touches the input hot path (`wiring.rs`, not read), and its cited cost (DOMAIN-INPUT-OUTPUT.md:47-50) is a scout's guess, not a recorded pain (PAIN.md has no "button does nothing" case). The reason field must have no claim step for Xbox outputs (Xbox output has no claims). Effort 10-16 min is likely low for a hot-path change; rough guess. |
| 14 | A5 `program.dump` + thread names + richer flags | KEEP | After question 5. Cost is lower than stated: `dump_into` already handles a dump without an exception (fact 9). Thread names are a real gap (no `SetThreadDescription`). Dump size unverified. |
| 15 | A6 `threads.list` v2 + `perf.cpu` | CHANGE | Fold rank 30's per-device queue depth into it (same counters). Always-on counters are not a Trace row, but they change spec 13 S91; question 6 stands. |
| 16 | T2 flake and load tools | CHANGE | Split the to-do 233 pipe-wait change out: it is a bug fix to `pipe_wire.py:624`, which goes to the numbered fix queue, not a toolbox feature (new-features batch rule). Keep `flake_hunt.py`, part-count export and the load guard (PAIN.md:35, :101-110). |

## 3. Verdicts, later items (ranks 17-35)

| # | Verdict | Reason |
|---|---|---|
| 17 Redraws row + `perf.frames` | KEEP, rank higher | Serves pains 1 and 4 (PAIN.md:34 layout loop; :77-86 unnamed slow window), ranked 1 and 4 by D-PAIN. |
| 18 System row + power/display drills | KEEP | Pain at PAIN.md:31. |
| 19 `devices.history`, `env.changes` | CHANGE | `env.changes` is an O2 facts set kept at each start and compared; build it as that, not a separate journal format. |
| 20 O3 record and replay | KEEP | Later; share R1's line format. |
| 21 Doctor round two | KEEP | Each check through its owner (layer rule). |
| 22 Bundle manifest and leak scan | KEEP | Dialog change needs a picture first. |
| 23 `bundle_report.py` | KEEP | Reads O2 JSON. |
| 24 `tools/dump_stacks.py` | CHANGE | Extend `tools/resolve_freeze.py` (exists, HAVE.md:55) to read .dmp files instead of a new script. |
| 25 `soak.py` | KEEP | Load-test announcement rule applies. |
| 26 `ui.audit`, scale sweep | KEEP | to-do 210. |
| 27 Data row | KEEP | Correctly later; the several writers are as cited in IDEAS.md:156 (not re-read). |
| 28 `env.events` | KEEP | Own tick, scrubbed. |
| 29 Plugins row | KEEP | |
| 30 `bindings.stats`, queue depth | CHANGE | Queue depth merges into item 15; `bindings.stats` stays. |
| 31 `profile.diff`, `data.check` | KEEP | |
| 32 `perf.startup` | CHANGE | Make it a Response Times part (parts list `N/core/src/trace_response.rs:174-195`), not a separate call and row. |
| 33 `osc.diagnose` | KEEP | |
| 34 UI snapshot sets etc. | KEEP | |
| 35 grab-bag | CHANGE | Pull `perf.calls` (ST14) and slow lock waits (ST11) up: they answer pains 4 and 1 (15,700 calls found by audit; the 12-13 deadlock). ST13 changes log behaviour: spec first. |

Not recommended list (IDEAS.md section 2.3): all agreed, no change.

## 4. Batch A check

- **File clashes not resolved in IDEAS.md:** `tray_host.rs` (A2 vs MEM-HOOKS, see item 4); gremlin-ctl words
  (TB-PY's `cli.rs`/`help.rs` vs MEM-API's "ctl words", OPTIONS.md:162); call registration for `test.paths`,
  `window.move` and `tray.set` (MEM-API owns `diag_calls/register.rs`; whether these register there, in
  `window_calls.rs:246` or in test mode is unverified). The split table must name the owner of each.
- Widening MEM-API to an Opus O2 owner makes it a third long pole beside MEM-CORE and MEM-WALK; wall time stays
  10-16 min (timings.md:11, Opus new shared owner), so the 45-90 min end-to-end figure holds.

## 5. Generality and overlap

- The five owners are general; two pairs should share one form: R1 journal and O3 sessions (one line format);
  O4 "environment at each start" and O2 facts (one kept set per start).
- Areas with no tool in the catalogue: the other program files (Device Helper, Input Tester, gremlin-ctl itself:
  no stacks, no doctor; only "exe versions agree" in item 7); UI automation gaps (missing item 8).

## 6. Missing: pains with no proposal

1. **Open any page or editor by id** (PAIN.md:66-70, T6): no command id for the Keyboard or Output View page; no
   editor-open call. Not in IDEAS.md.
2. **"Start and open every window" gate before the CI mirror** (PAIN.md:101-104, T13; the 2.5 h CI loop). Not in IDEAS.md.
3. **User-action journal** as a Trace row (PAIN.md:136, T10; which button the user meant, PAIN.md:92). Must be a
   Trace row, never History (History is configuration only). Not in IDEAS.md (R1 is API calls only).
4. **Call counts and open-path timers on every window** (PAIN.md:75-86, T7-T8; pain rank 4): only `perf.calls` in the
   rank 35 grab-bag.
5. **Known-noise baseline**: errors logged at every start hide new ones (PAIN.md:118-119, the stale TMP-83 ERROR). A
   doctor check "errors since start: none expected", with any allowed line citing its to-do, is missing.
6. **Running copies and their homes** (HAVE.md:61, :100): `program.instances` or a doctor check listing other running
   copies and which data folder each uses. Directly relevant to tonight's incident.
7. **Real-data canary**: hash the real data folder before and after any agent session (added to item 2 above).
8. **UI automation gaps**: `window.set` cannot set a two-handle range slider (to-do 223, PAIN.md:71);
   `test.answer_dialog` did not answer the Add Script file dialog (PAIN.md:70).
9. **Rust lock owners in a freeze** (PAIN.md:33, T2): Windows wait chains do not show Rust mutex owners; ST11 is the
   only proposal and sits at rank 35.
