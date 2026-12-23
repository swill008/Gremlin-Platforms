# Future batch: gap triage (FT-GAPS, 2026-12-22)

What the Future batch's writers, fixers and the wiring agent left open, sorted
into four kinds. Read against the merged branch `mem/ft-merge` at 9082c77a3
(all 42 `mem/ft-*` branches merged, plus the wiring 53bf598dd and three
compile-fix rounds). Nothing here is built; no cargo was run for this triage.

Sources:

- the wave-1 workflow journal (one result per writer and fixer: `contract_gaps`,
  `merge_lines`, `dependencies`, `notes`; 39 writers, 25 fixers, FT-SPEC);
- the wave-1 merge-lines summary (scratchpad `wave1_merge_lines.json`);
- FT-WIRE's report, "Lines not added" and "Behaviour choices to confirm";
- the contract, `claude/plans/2026-12-22-future-contract.md` (sections 4 and 9).

Kinds:

- **A** done or harmless (one line why);
- **B** code still to write: tasks with disjoint files, what to do, the statement;
- **C** a behaviour, wording or spec choice for the user (numbered questions);
- **D** a gap to record in the program map's section 10.

Counts: 15 B tasks (2 wait on a C answer), 14 C questions, 27 D entries (9 already on
the map, 2 of those need an update, 18 new), and about 150 A items.

Efforts below come from `claude/timings.md`: "Agent fix / feature / docs", Rust fixes
without cargo, 1-4 min per agent; Opus new shared owner or feature, 10-16 min. A batch
build, a full run and a picture compare come on top, as `timings.md` says.

## B. Code still to write

Each task owns its files; no file is in two tasks. Where a task needs one line in
another task's file, the line is named and the lead routes it.

### B1. Window placement: the Qt half and its wiring (FT-WINCTL must-fix 1, FT-ENV-2, FT-WIRE)

- Files: `native/crates/ui_shim/src/window_tools.cpp`,
  `native/crates/ui_shim/src/window_tools_ffi.rs`,
  `native/crates/ui_shim/include/gremlin_window_tools_shim.h`,
  `native/crates/ui/src/window_plumbing/tools/qt.rs`,
  `native/crates/app/src/shell/window_place_calls.rs` (+ its tests),
  `native/crates/app/src/shell/mod.rs`, `native/crates/app/src/shell/program.rs`.
- What:
  - In ui_shim, add `screens_json()` (a JSON array of `{name, x, y, width, height`
    from `availableGeometry`, `scale` from `devicePixelRatio`, `refresh`, `primary}`),
    `window_move(window, x, y) -> bool` (`QWindow::setPosition`) and
    `window_set_state(window, mode) -> bool` (0 hide, 1 showNormal, 2 showMinimized,
    3 showMaximized), with the ffi lines and the header.
  - Add a `QtPlace` that implements `place::PlaceSeam` in `tools/qt.rs`. Its windows and
    geometry reuse `QtSeam`'s `windows_json` and `window_geometry`.
  - Declare `#[cfg(feature = "qt")] pub(crate) mod window_place_calls;` in `shell/mod.rs`.
  - In `build_app`, call `window_place_calls::register_facts(seam.clone())` before
    `env_wiring::wire`. Its screens reader must read directly when it already runs on
    the main thread, never post to the main thread and wait (FT-ENV-2: `wire` runs
    there).
  - In the registration block, register `window_place_calls::register(api, program,
    test_mode, seam)`. The MCP tools `gremlin_window_move`, `gremlin_window_state` and
    `gremlin_screens_list` (`more_tools.py`) and `control_api_guard.rs`'s list already
    name these calls; today they call calls that are never registered.
  - Also in `program.rs`:
    - give the doctor's OSC check its source in `wire_doctor`, not only when
      `osc.diagnose` registers, so a Save Diagnostics zip made with the control API
      off still gets the OSC line (FT-WIRE behaviour choice 1);
    - once B4 is in, change the drivers reader to `doctor_checks::drivers::install
      (doctor_checks::drivers::windows_reader())` (FT-WIRE behaviour choice 2).
- Statements: 13 S142; 01 S238 (the environment's screens); 01 S236; 01 S237.
- Effort: 10-16 min (timings.md: Opus new shared owner or feature).

### B2. Condition reasons: "condition false" live, and in `binding.explain` (FT-PATH; after question 1)

- Files: `native/crates/actions/src/condition.rs` (+ tests),
  `native/crates/actions/src/tempo.rs`, `native/crates/actions/src/hat_buttons.rs`,
  `native/crates/core/src/wiring/actions.rs`,
  `native/crates/core/src/wiring/path_record.rs` (+ tests). With answer 1 a) also
  `native/crates/core/src/wiring/factory.rs` and the app file that builds the Run's
  Wiring.
- What:
  - In `Condition::pick`, when the false branch is chosen, call
    `gremlin_core::wiring::note_reason(Reason::ConditionFalse { condition })`, with the
    text that question 1 picks.
  - Add a defaulted trait method `fn explain(&self, value: &Value, inputs: &dyn
    InputState) -> Option<Reason> { None }` to `Action`. The containers pass it on (the
    shared container in `wiring/actions.rs`, Tempo, Hat Buttons). `Condition` answers it
    over its read-only `select()`. `Dispatch::explain` asks it, so a conditional binding
    no longer answers "ran" without testing the condition.
  - Close FT-PATH-REASONS (1) and (2) on page 06.
- Statements: 06 S196; 13 S147.
- Effort: 10-16 min (timings.md: Opus new shared owner or feature).

### B3. API row: no timing while unticked (FT-APIROW gap 5)

- Files: `native/crates/core/src/control.rs`, `native/crates/core/src/control/tests.rs`,
  `native/crates/app/src/api_row.rs` (+ tests), `native/crates/app/src/session_record.rs`
  (+ tests).
- What:
  - The program always has two call observers (the API row and the session recording).
    So today every call reads the monotonic clock twice, builds a `CallSeen` and clones
    the observer list, even with the API row unticked and nothing recording.
  - Give each observer an "is it listening now" check: for the API row, `row_on(Api)`;
    for the recording, "a recording runs". `dispatch` times the call and tells the
    observers only when one is listening; otherwise it does the one check.
  - Test: both observers added, row unticked and nothing recording; a call on a counting
    fake clock reads it no more often than with no observer.
- Statements: 13 S138 ("Unticked, one check per call"); 01 S225.
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B4. Doctor: the driver reads (FT-DOCTOR2, FT-WIRE behaviour choice 2)

- Files: `native/crates/os_win/src/driver_state.rs` (new, + `driver_state/tests.rs`),
  `native/crates/os_win/src/lib.rs`, `native/Cargo.toml` (windows feature
  `Win32_System_Services`), `native/crates/app/src/doctor_checks/drivers.rs` (+ tests).
- What:
  - Read each driver's Windows service state through the Service Control Manager
    (`OpenSCManagerW`, `QueryServiceStatusEx`; service names from
    `gremlin_helper::drivers::DRIVERS`).
  - Read the device problem code through the PnP manager (reuse
    `os_win::screen_saver_win::devnodes::device_status`, `CM_Get_DevNode_Status`).
  - Read whether Windows waits for a restart (the Component Based Servicing
    `RebootPending` and Windows Update `RebootRequired` keys, and
    `PendingFileRenameOperations`).
  - Add `drivers::windows_reader()`, which joins these with `facts_from_versions`. B1
    applies the one `program.rs` line.
  - Read only, through the Service Control Manager, the PnP manager and the registry.
    Never open a device handle, and never touch vJoy's control device: a raw open
    blue-screens this PC (vJoy issue #12). Unit tests use fakes only; the lead checks
    the real read at the batch build.
- Statement: 01 S237 ("Drivers: service state, device problem code, and a restart Windows
  is waiting for").
- Effort: 10-16 min (timings.md: Opus new shared owner or feature).

### B5. Doctor follow-ups: write-back, one counts-only owner, OSC privacy (FT-DOCTOR, FT-DOCTOR2, FT-OSCDIAG-2, FT-FILES)

- Files: `native/crates/core/src/doctor.rs`, `native/crates/core/src/config.rs`,
  `native/crates/core/src/config/writing.rs`, `native/crates/core/src/config/saving.rs`,
  `native/crates/app/src/doctor_checks/settings.rs` (+ tests),
  `native/crates/app/src/doctor_checks/profile.rs` (+ tests),
  `native/crates/app/src/osc_diagnose.rs` (+ tests).
- What:
  1. Add `Config::last_save_failure(&self) -> Option<String>`. It is set where
     `write_failure_told` is set and cleared on the next save that works. The settings
     check reports a failed write-back as a Problem with that reason.
     (`module_file_io::last_write_failure` is per thread, so the doctor's worker can't
     read it.) The read-only test stays; the folder probe goes, because the access check
     already tests the folder.
  2. Make one owner of the counts-only text, `doctor::counts_only(part, n, kind)`, giving
     for example "profile: 2 problems, not included". Use it from `profile.rs`,
     `settings.rs` and `osc_diagnose.rs`.
  3. The OSC doctor rows name the listen address and the senders' addresses whatever the
     scope. With `Scope.settings` false, give counts only. The zip's privacy check would
     otherwise list them as network addresses.
  4. `save_file` gets Config's own clock instead of `SystemClock` (FT-FILES; noted under
     FT-FILES-TOMOVE).
- Statements: 01 S236 (network details in full only with the part ticked); 01 S237;
  01 S242.
- Effort: 1-4 min each part (timings.md: Rust fix without cargo); about 10 min for the
  task.

### B6. OSC: the firewall rule read (FT-OSCDIAG-2, left for the lead)

- Files: `native/crates/os_win/src/net_facts.rs` (+ tests).
- What: `firewall_rule_for` / `rule_allows` must handle three cases:
  - an `App=` value with environment variables (`%ProgramFiles%` and the like) is
    expanded before it is compared;
  - a rule with no `App=` applies to every program;
  - a Block rule that matches gives `Some(false)`, and Block wins over Allow.
  Paths are compared without regard to letter case.
- Statement: 09 S194.
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B7. One safe save: the five new direct writes and the ten saves still to move (FT-FILES, TMP-1242)

- Files: `test/unit/test_one_safe_save.py`, `claude/plans/rust-port-temporary-code.md`
  (the TMP-1242 row only), `native/crates/core/src/library/disk.rs`,
  `native/crates/core/src/library_build.rs`,
  `native/crates/core/src/library_copy/disk.rs`,
  `native/crates/core/src/library_copy/helpers.rs`,
  `native/crates/core/src/library_profiles.rs`, `native/crates/core/src/recovery.rs`,
  `native/crates/core/src/plugins/state.rs`,
  `native/crates/core/src/screen_saver/device_disable.rs`,
  `native/crates/app/src/library_owners.rs`, `native/crates/app/src/library_store/pack.rs`.
- What:
  1. Five program writes that are new in this batch are on neither of the guard's lists.
     Checked by reading with the guard's own pattern: the guard fails today.
     - `app/src/doctor_checks/access.rs:75` and `app/src/doctor_checks/folders.rs:164`:
       the doctor's write check, one empty probe file made and removed.
     - `app/src/previous_run.rs:119`: the previous-run marker.
     - `app/src/session_record.rs:103`: a session recording in the diagnostics folder,
       never a data file (13 S148).
     - `os_win/src/crash_dump.rs:409`: the on-request dump of `program.dump`.

     Add each to `ALLOWED` with its reason.
  2. Move the ten `TO_MOVE` saves to `module_file_io::write_bytes(path, data, clock)`.
     Map `WriteError` to the caller's error. Plugin state's call and quit markers may go
     to `ALLOWED` as markers. Then remove the `TO_MOVE` list and its `TEMP (TMP-1242)`
     comment, and mark the TMP-1242 row removed.
- Statement: 01 S242.
- Effort: 1-4 min for part 1; part 2 is ten small moves, about 10 min (timings.md: Rust
  fix without cargo).

### B8. Start-up figure from the real process start (FT-STARTUP gap 1)

- Files: `native/crates/os_win/src/memory.rs`, `native/crates/app/src/startup.rs`
  (+ tests).
- What: make the existing `GetProcessTimes` reader in `memory.rs` public as
  `process_created() -> Option<SystemTime>`. The one start figure (`startup_figure`)
  then counts from the process creation time, with `process_entered()` as the fallback
  when it can't be read. Today the figure starts at `program::run`, which leaves out the
  loader's time before `main` (the Qt DLLs load before it).
- Statement: 01 S230 ("the time from the process start to that point is given as one
  figure").
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B9. `program.stacks`: frames named from the symbol files (FT-DUMPS, FT-DUMPS-2)

- Files: `native/crates/os_win/src/symbol_names.rs` (new, + tests),
  `native/crates/app/src/shell/dump_calls.rs` (+ tests). Its `pub mod symbol_names;`
  line in `os_win/src/lib.rs` belongs to B4's file: the lead routes it.
- What: name each `module+0xoff` frame through dbghelp (`SymInitializeW`,
  `SymLoadModuleExW`, `SymFromAddrW`, `SymGetLineFromAddrW64`) when the program's .pdb is
  beside the exe, the same way `tools/resolve_freeze.py` does offline. `named: true`
  then means the frame names. `how_to_name` appears only when a frame stays unnamed. The
  windows feature `Win32_System_Diagnostics_Debug` is already there.
- Statement: 13 S154 ("Frames are named from the program's symbol files when they are
  beside the exe").
- Effort: 10-16 min (timings.md: Opus new shared owner or feature).

### B10. Tests and guards (test-only)

- Files: `native/crates/ui/src/backends/diagnostics/tests.rs`,
  `native/crates/app/tests/control_api_guard.rs`, `test/behaviour/test_future_calls.py`,
  `native/crates/app/src/shell/cpu_calls/tests.rs`, `test/conftest.py`.
- What:
  1. The diagnostics backend test compares README.txt's text with
     `diagnostics_backend_expected.json`. README now has sizes and the computer-name
     sentence, so the test fails. Compare README by name and place only, as FT-ZIP did in
     `os_win/src/diagnostics/tests.rs` (FT-ZIP). The golden files stay as they are.
  2. A guard: every entry on `control_safe`'s safe list names a registered call and an
     argument that call takes (FT-APIROW gap 5).
  3. An end-to-end test: a `support.bundle` zip made after a `session.record` holds no
     `session-*.jsonl` (FT-REPLAY's request; 13 S148 "never added to Save Diagnostics").
  4. `a_real_busy_thread_is_named_first` can be outranked by another busy test in the
     same process. Assert that the busy thread is listed with a share above a floor, not
     that it is first (FT-THREADS-2).
  5. `scale_limit()` has no caller. Use it for conftest's per-test stall limit, so time
     limits stretch with the part count `run_tests.py` gives (FT-FLAKE-2 decision 2;
     the picked spec's "so limits scale").
- Statements: 01 S240; 13 S138; 13 S148; 13 S145; the flaky-test tools row.
- Effort: 1-4 min per item (timings.md: agent fix).

### B11. Small fixes in single files (FT-DEVHIST-2, FT-WINERR-2, FT-LOGSEARCH-2, FT-DOCTOR)

- Files: `native/crates/app/src/device_history.rs`,
  `native/crates/os_win/src/event_extract.rs`,
  `native/crates/app/src/shell/env_events_calls.rs`,
  `native/crates/app/src/shell/ctl_calls/log_calls.rs`,
  `native/crates/core/src/data_folder.rs`,
  `native/crates/app/src/doctor_checks/folders.rs`. With answer 3 a) also
  `native/crates/app/src/env_wiring.rs`; with answer 11 a) also
  `native/crates/app/src/doctor_checks/access.rs`.
- What:
  1. `Seen::line` pushes a `'\n'` and `start_records::append` turns it into a space, so
     every device-history line ends in a space. Drop the push.
  2. Point `event_extract::scrub_computer` and `env_events_calls`' COMPUTERNAME read at
     `privacy_check::COMPUTER` and `computer_names()`, and delete the copies.
  3. `log.since`'s description says that `line` is null when a file's start was not
     read.
  4. Add `DataFolders::kinds()`: each folder kind with its Options name and path.
     `ensure_data_folders` and the doctor's folders check use it, so one list remains
     (the `program.folders` answer keeps its own keys).
  5. (Answer 3 a) The environment's `screens` keeps each screen's own fields, not the
     window titles on it.
  6. (Answer 11 a) The access check stops testing the data folder again.
- Statements: 02 S154; 01 S238; 13 S155; 01 S236; 01 S237.
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B12. Window-open RESPONSE line: the window in the control column; trim outside the lock (FT-WINOPEN, FT-WINOPEN-2)

- Files: `native/crates/core/src/trace_response.rs` (+ `trace_response/tests`),
  `native/crates/ui/src/window_trace_model.rs` (+ tests).
- What: add `Tracer::response_line(part, control, detail)`. `open_event_in` writes the
  window's name in the control column, as contract 2.2's sample shows ("Options",
  then the steps); today it is "Response Times", with the name inside the text. Call
  the working-set trim after the guard is let go, not while it is held.
- Statements: 01 S229; 01 S232.
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B13. PLUGIN line: the plugin's shown name (FT-PLUGROW; after question 12, only with answer a)

- Files: `native/crates/app/src/plugin_host/mod.rs`,
  `native/crates/app/src/plugin_host/worker.rs`,
  `native/crates/app/src/plugin_host/events.rs`, `native/crates/app/src/plugin_trace.rs`
  (+ tests).
- What: `HostSetup` and `WorkerSetup` carry the plugin's shown name. Steps and drops
  write it in the control column.
- Statement: 15 S55.
- Effort: 1-4 min (timings.md: Rust fix without cargo).

### B14. Docs, Help and map (FT-WIRE, FT-DOCS, FT-OPENALL, FT-SPEC)

- Files: `claude/program-map/01-app-shell.md`, `02-devices-input.md`,
  `06-runtime-outputs.md`, `08-history-pack-automap.md`, `09-osc-sound-misc.md`,
  `13-control-api.md`, `15-plugins.md`, `claude/program-map/README.md`, `tools/README.md`,
  `tools/control_api_reference.py`, `qml/help/tools.js`.
- What:
  1. Map rows (sections 3-5) for what the wiring added in existing files. None of these
     are on the map today:
     - `Wiring::binding_ids`;
     - `Engine::live_explain`, `live_binding_ids` and `osc_routes`;
     - `test_mode/osc.rs` `read_osc_routes`;
     - `History::side_text`;
     - `data_calls::program_scripts`;
     - `program.rs` `ProgramDiff`, `wire_doctor`, `register_run_calls` and
       `register_diagnose_calls`.
  2. The section-10 entries of part D, with the README counts.
  3. `tools/README.md`: `load_guard.py` is used by `run_tests.py` and `flake_hunt.py`,
     not "the other tools".
  4. `control_api_reference.py`'s message line says that a request may carry the optional
     `client` (13 S138; contract 9.1).
  5. Help (`tools.js` about line 1211): Calls per window open gives the open steps. The
     call count is not built (gate 2, setting 37), so the "how many calls ... the ten
     most called" sentence goes, unless the batch build's check finds a hook.
  6. After the batch build (the lead; it needs the built program): run
     `python tools/control_api_reference.py --refresh` for the new calls, `now`,
     `client`, nullable `line` and the session file's format.
     `test_control_api_reference.py` fails until then.
- Statement: none (map upkeep, CLAUDE.md change control rule 6).
- Effort: 3-8 min (timings.md: agent docs).

### B15. One line for the lead: the plans index

- Files: `claude/plans/README.md`.
- What: add `` - `2026-12-22-future-gaps.md` — the Future batch's gap triage (FT-GAPS):
  A/B/C/D for every contract gap and line left for others ``.
  `test/unit/test_docs_index_covers_files.py` fails until it is there. This commit adds
  only the triage file, as asked.
- Effort: under 1 min (timings.md: agent docs).

## C. Questions for the user

1. **What does a Path line say when a Condition is false?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 7)]

   The Path row (06 S196) writes "not run: condition false (...)". FT-PATH left the
   bracket's text open. The real Condition has no text of its own on the input thread.
   The nearest existing words are the References list's "Condition: Button 3 of
   Throttle", which need the program's device names when the Run is built.

   - a) Use the References words: "not run: condition false (Condition: Button 3 of
     Throttle)". One owner of the wording; the Run's build gets the program's names (one
     new field). Effort 10-16 min (timings.md: Opus feature).
   - b) No bracket: "not run: condition false". The record already names the binding.
     Smallest change. Effort 1-4 min (timings.md: Rust fix without cargo).
   - c) The condition's number: "not run: condition false (condition 2 of 3)". New
     wording. Effort 1-4 min.

2. **When the start environments and the device history together pass 200 KB, which
   gives way?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 8)]

   02 S154 says the two files hold at most about 200 KB together and the oldest lines
   go first. 01 S238 keeps the last 20 starts. FT-ENV-2 changed the code so the
   environments file is never cut by the shared cap: it keeps its 20 starts, and the
   device history gets what is left (its newest line always stays). Contract 9.6 says
   the file written drops lines until both fit.

   - a) Keep FT-ENV-2's rule: the 20 starts always stay, and the device history uses the
     rest. Normal starts are a few KB each, so the two still fit; the spec and contract
     9.6 get one sentence each. No code.
   - b) Strict 200 KB: the environments file also drops its oldest starts when both
     would pass the cap, so fewer than 20 starts may be kept. Effort 1-4 min
     (timings.md: Rust fix without cargo).

3. **Do the screens in the start environment list the windows on each screen?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 9)]

   The environment section (01 S238) takes "the screens (13 S142)". `screens.list`'s
   shape also lists the window titles on each screen. FT-ENV-2 notes that titles in the
   environment make `env.changes` report a title change as a change of the PC, and
   carry titles into the zip.

   - a) The screens' own fields only (name, place, size, scale, refresh, primary).
     Effort 1-4 min (B11 item 5).
   - b) The whole `screens.list` answer, titles included.

4. **Does a USER line for a tab carry the control id?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 10)]

   Contract 2.3 shows `tab "Interface"`. The reviewer asked for one form for every
   kind, `<kind> <id> "<text>"`, so FT-USERACT-2 writes `tab <controlId> "Interface"`.

   - a) Keep the id, like every other kind (as built; no code).
   - b) Drop the id for tabs, as the contract's sample. Effort 1-4 min.

5. **What shape does the `commands` answer have now that it lists open ids?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 11)]

   13 S143 says `commands` "adds open_ids". The old answer was a bare list, so FT-OPENIDS
   made it an object `{commands, open_ids}`, and the wiring updated gremlin-ctl,
   `window_audit.rs` and the parity test.

   - a) The object `{commands, open_ids}` (as built; no code).
   - b) Keep the bare list, and give open ids from a new call `commands.open_ids`.
     Effort 1-4 min plus the readers' changes back.

6. **How do open ids reach the program, and what does `command.run` say for one?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 12)]

   Open ids ride in the main window's command list as rows with group
   `open-id:page|editor` (FT-OPENIDS: the Backend files were not theirs). So
   `command.run {id: "page.keyboard"}` answers `ran: false`, not `not_found`
   (gap FT-OPENIDS-RUN).

   - a) Two Backend calls, `open_id_list` and `run_open_id`. Open ids leave the command
     list, and `command.run` on one answers `not_found`. This is the clean design.
     Effort 10-16 min (timings.md: Opus feature).
   - b) Keep the bridge, and make `command.run` refuse `open-id:` rows with
     `not_found`. Effort 1-4 min.
   - c) Leave `ran: false`, and keep the gap.

7. **What is the replay expectation file, and can a replay write one?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 13)]

   `session.replay {expect}` (13 S148) compares the outputs with an expectation file;
   the spec names no format. FT-REPLAY chose JSON lines `{t_ms, output, value}`, as
   `test.read_outputs` lists them. Nothing writes such a file yet.

   - a) That format, and `session.replay {expect}` writes the file when it does not
     exist yet (record once, compare later). Effort 1-4 min.
   - b) That format, written by hand or by a test only (as built).

8. **How long may a replay outside test mode run?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 14)]

   `session.replay` has the 30 s call limit (LONG_TIMEOUT). A recording may be 30 min.
   Outside test mode the inputs play at their recorded times, so only about the first
   28 s play; then the replay lets go of what it holds and answers `timeout`.

   - a) The replay runs in the background: the call answers at once, and a
     `session.replay {status}` read (or `wait.until`) follows it to the end. The
     one-call lock is not held for minutes. Effort 10-16 min (timings.md: Opus feature).
   - b) A longer limit for this one call (31 min, as the MCP tool already waits).
     Effort 1-4 min.
   - c) Play the inputs back with no gaps. Timing is lost.

9. **Does a restart keep `--qml-debug-ready` and `--trim-after-close`?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 15)]

   `next_start_args` drops only `--qml-debug*`, `--qt-env`, `--asked-by` and
   `-qmljsdebugger`, so these two flags survive a restart, like the other test switches.
   01 S220's "never remembered" is about the server, not the ready flag.

   - a) Keep them across a restart, like the other test switches (as built).
   - b) Drop both at a restart. Effort 1-4 min.

10. **Are Redraws frames counted per page, or per window only?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 16)]

    01 S226 says the program counts "per window and per page" the frames, the longest
    frame and the pages built and torn down. FT-FRAMES counts frames per window and pages
    built and torn down per window; the page name is not kept (gap FT-FRAMES-PAGE).

    - a) Per window, with the page builds counted per window (as built). The spec
      sentence is read that way, and the gap closes.
    - b) Per page as well: `WindowFrames` gains a pages list. Effort 1-4 min plus the
      call shape.

11. **Should the doctor test the data folder's writing once or twice?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 17)]

    01 S236's folders check (FT-DOCTOR) and 01 S237's access check (FT-DOCTOR2) both
    make a probe file in the data folder. The doctor's list shows two lines for one
    fact.

    - a) Once: the folders check covers the data folders, and access adds the log
      folder and the administrator line. One sentence in S237. Effort 1-4 min
      (B11 item 6).
    - b) Both lines stay, as the spec has them.

12. **Is a PLUGIN line named by the plugin's id or its shown name?** [ANSWERED a, 2026-12-22, user: "7 thru 18 approved as recommended" (his 18)]

    15 S55: lines "named by its plugin or script". FT-PLUGROW writes the plugin id
    (e.g. `elite-dangerous`) in the control column, because the worker does not know the
    shown name. Scripts already show their names.

    - a) The shown name ("Elite Dangerous"). Effort 1-4 min (B13).
    - b) The id (as built).

13. **Does gremlin-ctl keep reading the old `commands` list?** [OPEN: the user asked "what is the impact if we drop it?" (his 19), 2026-12-22]

    The wiring kept gremlin-ctl's branch for a bare `commands` list beside the new
    object branch, because the frozen Python fixture `format_python.txt` still pins it.
    No program answers a list any more.

    - a) Keep it as a frozen test reference, listed so ("stays as a test reference
      until the user says so"). No code.
    - b) Drop the branch and update the fixture. Effort 1-4 min.

    ANSWERED b (user, 2026-12-22): the bare-list branch and the list fixture blocks are
    dropped; the object shape is covered by `commands_text_tests` in `format.rs`.

14. **Are the contract's other smallest readings right (section 9 items 1-5, 7-9)?** [ANSWERED a, 2026-12-22, user: "20, OK"]

    The contract's section 9 lists its smallest readings "for the user". They are built
    as written:
    - (1) the caller comes from an optional `client` field (gremlin-ctl sends
      `gremlin-ctl`, the MCP server `mcp`, else "unknown");
    - (2) "window actions" in a recording are the `window.*` calls;
    - (3) `bindings.stats` and `session.record` take `start` / `stop` / `read` flags;
    - (4) an overrun is a run longer than its period;
    - (5) the program passes `--qml-debug*`, `--qml-census` and `--test-home` to the
      tester, and `--memory-lines` is the tester's own;
    - (7) the `regex` crate (MIT or Apache-2.0);
    - (8) the doctor's drivers page is 06 and its profile page 04;
    - (9) `env.changes` counts starts back from the newest (0).

    Item 6 is question 2.

    - a) Confirm all eight as built.
    - b) Go through them one by one.

## D. Gaps to record in section 10

Already on the map (FT-SPEC, 9082c77a3); two need an update:

- 01 **FT-GATES**: add the gates and checks the contract and the reports name but the
  entry lacks:
  - (6) the Add Script file dialog reproduced with `test.answer_dialog` on a test copy
    (contract section 4, "Test automation gaps");
  - (7) FT-WINERR's Event Log providers and event ids, and whether Windows takes the one
    XPath query (6 providers, 21 ids), checked on the real PC; split it per rule if
    refused;
  - (8) FT-GFXSTATS's C++ read on a real window (with gate 1);
  - (9) compile and test-copy checks: FT-USERACT's `#[qml_singleton]` spelling and
    `Window.window` in the style files, FT-QMLDBG's `addToDebugServer` link symbol,
    FT-SYSTEM's real-window tests, `with_open` from worker threads (the doctor's
    profile reader and `ProgramDiff`);
  - (10) FT-DUMPREAD's naming of system modules from exports, and whether dumps carry
    the thread-names stream (24);
  - (11) FT-SCALE's reading that `window.read` row x is window-relative.

  Its "until the merge" sentence is stale: FT-STARTUP and FT-WINOPEN are merged, so the
  step-id test is re-checked at the batch test run.
- 09 **FT-OSC-BADCOUNT**: the `osc_net.rs` `note_bad` line is in (FT-OSCDIAG-2 applied
  it). Only the firewall half stays open, and B6 changes it.
- 01 FT-FRAMES-PAGE, FT-FILES-TOMOVE, FT-DOCTOR-ALLOWED; 02 FT-TESTER-WAVE2; 06
  FT-PATH-REASONS; 13 FT-QMLDBG-UNVERIFIED, FT-OPENIDS-RUN: as they are, until B2, B7
  and questions 6 and 10.

New (each open until the B task or answer named):

- 01 **FT-SAFE-SAVE-NEW** (S242): five new direct writes are on neither guard list, so
  `test_one_safe_save.py` fails (until B7 part 1).
- 01 **FT-SAFE-SAVE-CUT** (S242): the guard reads everything after a file's first
  inline `#[cfg(test)] mod x {` as test code, so a program write placed after it passes
  unseen. A false pass, never a false failure.
- 01 **FT-DOCTOR-DRIVERS** (S237): the drivers lines' service state, problem code and
  restart pending are `None` (until B4).
- 01 **FT-DOCTOR-WRITEBACK** (S237): "a setting the program could not write back" is a
  probe of the file and folder, not the last failed save (until B5).
- 01 **FT-DOCTOR-OSC-SCOPE** (S236): the OSC doctor lines give addresses and senders
  whatever the scope, and the doctor's OSC source is set only when the control API is on
  (until B5 and B1).
- 01 **FT-START-PROCESS** (S230): the start figure counts from `program::run`, not the
  process creation (until B8).
- 01 **FT-WINOPEN-LINE** (S229, S232): the window name is in the detail, not the control
  column; the trim runs while a guard is held (until B12).
- 01 **FT-DIAG-README-TEST** (S240): the ui diagnostics backend test compares README's
  old text and fails (until B10 item 1).
- 01 **FT-DIAGUI-PART** (S239): the `windows-errors` part is not in `PARTS`; it comes
  with FT-DIAGUI after its picture OK.
- 01 **FT-ENV-SCREENS** (S238): the environment's `screens` is null, because the facts
  `screens` section is not registered (until B1); then question 3.
- 01 **FT-ENV-QTDRAW** (S238): Qt's drawing method is read from the start variables
  (backend, render loop, quick backend; "default" where unset), not asked of Qt.
- 01 **FT-GFX-TITLE** (S231): `graphics_stats.cpp` copies `memory_walk.cpp`'s
  window-title rule (about 12 lines). One shared helper comes when FT-TESTER moves
  `memory_walk.cpp` to the shared Qt tools crate (wave 2).
- 01 **FT-FLAKE-SCALE** (flaky-test tools row): `scale_limit()` has no caller, so limits
  do not stretch yet (until B10 item 5).
- 06 **FT-PATH-AXISCOUNT** (S196): an axis event inside the axis rate limit builds no
  PATH line, with no "(N values between)" count. Observers still get every record.
- 13 **FT-APIROW-IDLE** (S138): with the API row unticked, each call still reads the
  clock twice and tells the observers (until B3).
- 13 **FT-WINCTL-QT** (S142): `window.move`, `window.state` and `screens.list` are not
  registered; the Qt half of `PlaceSeam` is missing. Their MCP tools and guard entries
  name calls the program does not have (until B1).
- 13 **FT-DUMPS-NAMES** (S154): `program.stacks` frames are never named from symbol
  files; the answer always gives `how_to_name` when a frame is a module offset (until
  B9).
- 13 **FT-E2E-UNCOVERED** (S138-S158): not driven end to end on a test copy:
  - the first difference against an expectation file (question 7);
  - `history.diff`'s success path (no way to make History entries on a test copy);
  - `binding.explain`'s "another mode";
  - the refusals outside test mode (`window.move` / `window.state` / `tray.set` /
    `session.replay` without `confirm`, `session.replay` with no Run, `osc.diagnose
    send_test`);
  - only one of the two tray branches runs per build;
  - `previous_exit.clean` is checked only to be a bool;
  - named fake screens through `screens.list`;
  - `run_command_id`'s API shield (a source-text test only);
  - the zip holding no `session-*.jsonl` (until B10 item 3).
- 13 **FT-OPENIDS-SENSITIVITY** (S143): `editor.sensitivity` counts as shown when the
  Sensitivity window is visible, whichever device it shows.
- 13 **FT-DIFF-IDS** (S150): nested action ids are skipped as meaningless when
  comparing. Not checked against a real profile with generated ids.

## A. Done or harmless

By group. "Merged" means the line or file is in 9082c77a3.

- **FT-ROWS**:
  - `trace/control.rs` initial values and `rows_sync` are merged (no other owner);
  - every Startup step is written whatever its length (S230 needs the split);
  - setting 38 is kept inside Response;
  - `startup_figure` writes once;
  - `Response.watched` became 16 bits (a ninth part);
  - Tick-all ticks nine parts;
  - `trace_read` and `trace_controls` needed no change;
  - the backend parts array got its two keys (FT-WIRE);
  - `RESPONSE_PARTS` is FT-TRACEUI's, after its picture (FT-GATES).
- **FT-APIROW**:
  - the safe list is (call, argument names), fail-safe;
  - a non-object `args` writes nothing;
  - the S8 names-only form;
  - a bad `client` counts as "unknown", not `bad_args`;
  - only top-level calls are told, and `api.batch` gives one line;
  - recursion is guarded and a panicking observer is logged;
  - the `t_ms` and `ms` rules;
  - the error text kept on S8 (it holds names, not values);
  - `with_caller` has no product user yet (plugins make no calls);
  - `action_calls.rs:143`'s line predates this batch;
  - the MCP client sends `client: "mcp"` (`server.py:139`) and gremlin-ctl sends
    `gremlin-ctl` (`ctl/src/client.rs:237`);
  - the reference line is B14.
- **FT-REPLAY**:
  - `Entry` reads and writes through `serde_json::Value` (works; serde is now there
    too);
  - replay timing follows the recorded `test.step_clock` calls;
  - let-go covers held buttons, hats and keys, not axes (as `perf.latency`);
  - hats are degrees and the extended-key split is fixed (FT-REPLAY-2);
  - args outside test mode keep only shown values;
  - `session.*` calls are never recorded or replayed;
  - `busy` within one second (per-second file names);
  - the calls exist only in the Qt program;
  - the MCP tools are in;
  - the format question is C7 and the time limit C8.
- **FT-PATH**:
  - `live_explain`, `live_binding_ids` and `Wiring::binding_ids` are merged
    (`test_mode/live.rs`, `wiring/runtime.rs`);
  - `Wiring::explain` is the contract's `Runtime::explain`;
  - the `ClaimStep` reading;
  - outputs as the profile names them;
  - `wants_path` read once at add;
  - the value encodings;
  - `OutOfRange` from the down state;
  - the serde dependency is in;
  - one `#[global_allocator]` in core's tests (only `path_record/tests.rs`);
  - the remaining reasons are B2, C1 and FT-PATH-REASONS.
- **FT-BSTATS**:
  - the `bindings` provider is wired;
  - `not_ready` / `busy` for start;
  - stop when not counting answers the last snapshot;
  - start and stop are not `.reads()`;
  - the `note` key;
  - BindingId JSON built by hand;
  - the observer is removed on a zero-delay timer;
  - the real-Wiring test is in `test_future_calls.py` (3 presses).
- **FT-FILES**:
  - the TMP-1242 row is in the tracker (its marker is the only `TEMP (TMP-n)` in the
    tree; 119 rows, none missing);
  - guarded append retries like the swap, and a refused append is not the save's
    failure;
  - the part is the caller's file stem, as the contract says;
  - FILE names `<folder>\<name>`, no user path;
  - `set_test_mode` is wired;
  - the settings temporary file name changed (the old-name test still passes);
  - the `ALLOWED` reasons are listed for the lead to read;
  - the unused `safe_write_bytes` re-export is gone (FT-WIRE).
- **FT-THREADS**:
  - `set_os_id_source` is wired in `run()`;
  - `call_every` counts through `threads::repeat`;
  - `ports.rs` and `engine_parts.rs` are merged;
  - the `ended` list rules;
  - the `perf.cpu` fields;
  - `not_kept` and the help text are in;
  - the clippy allow and `SystemClock` in tests (FT-THREADS-2);
  - the queue count back to 0 after a stop.
- **FT-TOOLFLAGS**:
  - `memory_lines` and `tester_args` are merged, and so is `tester_wiring/tests.rs`;
  - the argument helpers moved to core;
  - the `--test-home` reading;
  - the tester's line texts;
  - TesterLink's setter;
  - re-export cfgs;
  - wave 2 is FT-TESTER-WAVE2;
  - the restart question is C9.
- **FT-STARTUP**:
  - the existing `start.*` steps are kept;
  - drivers before devices (the code's order);
  - two clock reads once per start, not per event;
  - the Main.qml lines are merged;
  - `process_cmd_args` keeps its signature;
  - the process start is B8.
- **FT-WINOPEN**:
  - setting 37: no hook found, so no count (gate 2; Help is B14);
  - the double line is fixed by skipping the core call for open steps (FT-WINOPEN-2);
  - page opens use the same step ids;
  - the pages' window is "Main window", as FT-FRAMES names it;
  - trim follows only a tool window's close release, as contract 3 says;
  - the line and lock are B12.
- **FT-QMLDBG**:
  - the tests file;
  - S241's back end needs no new code;
  - the private declaration of `addToDebugServer` (gate 3);
  - the hang guard after a Qt refusal;
  - the smallest readings for `now`;
  - the ready Warning line;
  - the doctor outcomes;
  - the MCP tool takes `now` (`server.py:1909`);
  - Help names `--qml-debug-ready` (`getting_started.js`);
  - the map rows are in;
  - the refusal text mentions `now`.
- **FT-SYSTEM**:
  - a hidden top-level window (message-only windows get no broadcasts);
  - the extra exports;
  - the line texts follow the spec's example;
  - wake on RESUMEAUTOMATIC only, with the clock baseline renewed;
  - the dimmed state writes nothing;
  - `Win32_UI_HiDpi` is in;
  - the first display state is stored without a line (FT-SYSTEM-2);
  - `follow()`'s waits are bounded.
- **FT-DRILLS**:
  - where `test.stall` sleeps;
  - the answers carry `ms`;
  - the test-panic thread goes through the registry;
  - `test.display`'s defaults;
  - waits on `api.clock()`;
  - the `unknown_call` outside test mode comes from the registration's place;
  - `GLOBAL_TRACER_LOCK` is in the tray test (FT-WIRE).
- **FT-USERACT**:
  - the click path is traced (gate 4: `Commands.runOwn` and `Commands.trigger`);
  - `setUserTrace` and the shortcut kind are merged;
  - the line format, window and value ids;
  - the 1 s throttle;
  - `UserTrace.active()`;
  - no History by construction;
  - the tab question is C4.
- **FT-DUMPS**:
  - the on-request name `program-YYYYMMDD-HHMMSS[-n].dmp` (crash.list matches it);
  - `register` takes the folder and a source;
  - a thread can't sample itself;
  - the wait-chain text;
  - `program.dump` is not `.waits()` (contract flags);
  - the dump-type gate is met: FT-ZIP's `*.dmp` exclusion (`diagnostics.rs:960`) is in
    the same batch;
  - `sample_native_stack` is public;
  - the `how_to_name` hint matches `resolve_freeze.py`;
  - naming is B9.
- **FT-PREVRUN**:
  - the diagnostics folder is a parameter;
  - `last_start` is null on a clean start;
  - the `crash_line` and dump rules;
  - entry lines only;
  - `panics` from system.log;
  - compiled without qt;
  - `at_start` runs only when this copy holds the lock (FT-WIRE, as FT-PREVRUN-2 asked);
  - the doctor source text;
  - the `previous_exit` answer is merged.
- **FT-GFXSTATS**:
  - `json_struct!` instead of a serde derive;
  - `sampler.rs` edits are merged;
  - no source gives no key, an empty source gives "none reported";
  - the allocator contents;
  - match by title;
  - the render-thread read;
  - plurals;
  - the build include folder and `graphics: None` are merged (FT-WIRE).
- **FT-ENV**:
  - the `start_records` API;
  - efficiency mode from the program's own state;
  - `env.changes` gives `path, a, b`;
  - the computer name is never read here;
  - temp dirs in tests;
  - the environments file is not cut by the shared cap (FT-ENV-2; C2);
  - screens are B1 and C3.
- **FT-DEVHIST**:
  - the file name is now `start_records`' `device-history.log` (FT-DEVHIST-2);
  - the shared cap is in `start_records`;
  - names by `shown_name`;
  - the `since` and `device` rules;
  - the update-time stamps;
  - `iso_utc` is shared;
  - the trailing newline is B11.
- **FT-WINERR**:
  - `EventEntry` defined;
  - the device rule is a text filter;
  - crash dump names from Windows' folders;
  - `since` in whole days with an exact `capped`;
  - `Parts { folders }` is wired;
  - `Win32_System_EventLog` is in;
  - the channel limit fits LONG_TIMEOUT (FT-WINERR-2);
  - the computer-name copy is B11;
  - the XPath check is FT-GATES (7).
- **FT-DOCTOR2**:
  - `install` functions are wired (FT-WIRE `wire_doctor`);
  - `elevated` from `environment::is_administrator`;
  - outcomes, reachability, action-target rules;
  - counts-only wording;
  - check names and pages;
  - script lines gated on the profile scope (FT-DOCTOR2-2);
  - the modules are `pub(crate)` and registered in `register_all`;
  - the drivers are B4, write-back B5, the duplicate C11.
- **FT-DOCTOR**:
  - `register_all(doctor, &Program{...})`, with `started` = `process_entered()`;
  - the 2.13 additions;
  - a panicking check gives `FAILED_FIX`;
  - the `Report::text` format;
  - the copies and versions rules;
  - Log When Not Responding as a warning;
  - `doctor.run` is `.reads()` with LONG_TIMEOUT;
  - registered outside the API block (FT-WIRE);
  - the empty `ALLOWED` is FT-DOCTOR-ALLOWED;
  - `kinds()` is B11;
  - the counts-only owner is B5;
  - the probe is on B7's list.
- **FT-FRAMES**:
  - `forget`, `Frames`, `global`, the consts;
  - the tests file;
  - window names;
  - FRAMES page counts since the last line;
  - the loop-warning rule;
  - the input set;
  - `frame_ms`;
  - `perf.frames` for an unknown window;
  - the follower's lifetime;
  - per page is C10.
- **FT-ZIP**:
  - `Scope` from the doctor;
  - the `PrivacyReport` shape;
  - computer names from COMPUTERNAME;
  - the heuristics (IPv6 and UNC names are an FT-SPEC note);
  - `file_list`;
  - the README layout;
  - the `support.bundle` description now names the computer name and the privacy
    counts (`diag_calls/register.rs:285`);
  - the golden files stay as they are, and the ui test is B10.
- **FT-PLUGROW**:
  - the row writes calls made to plugins (plugins make no API calls today);
  - the script line from the engine's error text;
  - drops only for plugin events;
  - the name question is C12.
- **FT-OPENIDS**:
  - the id list and args, matched by shown name;
  - "shows" checked after the call, with `not_ready` otherwise;
  - `Commands::run(&Command, &Map)`;
  - `window.open {args}` help;
  - window_calls tests moved;
  - readers of `commands` are updated (`format.rs`, `window_audit.rs`, the parity test;
    FT-WIRE);
  - the shape is C5, the path C6, the frozen branch C13.
- **FT-WINCTL**:
  - `tray.set` waits with one hop to Qt's thread and a bounded settle;
  - `screens.list` uses the work area;
  - the `window.move` keep-inside rule;
  - `hidden` on a tool window;
  - `tray.set` is idempotent;
  - facts registration, tray liveness and the dead `PLACE_CALLS` list are fixed
    (FT-WINCTL-2);
  - the Qt half is B1.
- **FT-DIFF**:
  - `to_json()` instead of a serde derive;
  - History entry numbers as `history.list` places;
  - the path scheme;
  - the error codes;
  - the open profile's text from the adapter (`ProgramDiff`, merged);
  - `History::side_text` is merged;
  - the ids reading is FT-DIFF-IDS.
- **FT-FLAKE**:
  - the function names;
  - the guard only on a full run, with `--no-load-guard` and exit 3;
  - the 6144 MiB floor;
  - test copies found by command line;
  - the guard skips itself in CI (`GITHUB_ACTIONS`; `ci.yml` unchanged);
  - lint fixed (FT-FLAKE-2);
  - `scale_limit` is B10.
- **FT-LOGSEARCH**:
  - the `which` choices and defaults;
  - the `since` format;
  - the order;
  - line numbers, null when cut (FT-LOGSEARCH-2);
  - `.1` backups only;
  - the 1 MB pattern limit;
  - `regex` is in Cargo.toml and Cargo.lock (FT-WIRE);
  - the `ctl_calls.rs` registration is replaced (FT-WIRE);
  - pinned tests are re-checked at the batch test run;
  - the description is B11.
- **FT-OSCDIAG**:
  - the `last` format;
  - the `send_targets` shape;
  - the `target` forms (FT-E2E's `t-main` and `192.0.2.1` both fit);
  - `target` without `send_test` is `bad_args`;
  - `held_by` only when needed;
  - the doctor source global;
  - `.reads().waits()`;
  - the registry firewall store;
  - the `note_bad` line and `Win32_NetworkManagement_Ndis` are in;
  - port test hardened (FT-OSCDIAG-2);
  - the rule matching is B6, the scope B5.
- **FT-OPENALL**:
  - both `commands` shapes accepted;
  - window rows by `window: true`;
  - args via `--arg`;
  - "shows" = ok;
  - the QML error patterns;
  - the README line is in;
  - ruff's newer rules are left to the pinned ruff.
- **FT-BUNDLE**:
  - the doctor block ends at the first blank line, and `Report::text` has none inside
    (`doctor.rs:236-254`);
  - `_PREVIOUS` matches `previous_run`'s "did not end cleanly";
  - `logs/start-environments.jsonl` is `start_records::ENVIRONMENTS_FILE`;
  - rotated logs as `.N`;
  - lint fixed (FT-BUNDLE-2).
- **FT-SOAK**: `qml.objects.now` and `threads.list` fields; the thresholds and options;
  the census flag is removed and new windows are closed by title diff (FT-SOAK-2).
- **FT-MCP**:
  - `pipe_wire.py` unchanged;
  - `test_gremlin_mcp.py`'s minimal edits;
  - no tools for test-only calls;
  - `--selftest` before the mcp import;
  - arg names are rechecked against the real specs when B1 registers the placement
    calls;
  - client-side flag checks are left to the program;
  - per-call waits for `perf.cpu` and `session.replay` (FT-MCP-2);
  - `server.py` over 1,500 lines was noted by the reviewer, and nothing more is asked.
- **FT-DUMPREAD**: the function names; a best-effort wait chain; stack-scan frames,
  marked so; x64 only; build stamp check and crash context fixed (FT-DUMPREAD-2); the
  dbghelp check is FT-GATES (10).
- **FT-SCALE**: the existing calls; window rows by `window`; the cut-off rule (ellipsis
  removed, FT-SCALE-2); the scale written into the test home's settings, one copy per
  scale; the row-x reading is FT-GATES (11).
- **FT-DOCS**:
  - the reference is generated, not hand-edited (B14 item 6);
  - Help written from the spec (re-read at the batch build);
  - the `show:menu` link waits for FT-DEBUGMENU;
  - `tools/README.md` lines are in (one fix in B14);
  - What's New lines are in `release-notes/DRAFT-next.md`;
  - the Help tests need pytest-qt and run at the batch test run.
- **FT-E2E**:
  - the harness `Program.start(args)` change is merged (`harness.py:179`);
  - `commands` rows carry `window`;
  - the `qml.debug.start now` asserts;
  - `support.bundle` `name` ends .zip;
  - what is not driven is FT-E2E-UNCOVERED.
- **FT-SPEC**:
  - the map rows, test tags and doctor "none, because" lines are in (the lead reads the
    drafted reasons);
  - S241, S243 and S244 wait for their groups;
  - the wiring's new functions are B14.
- **FT-WIRE**:
  - every section 6.1 line is in except those it lists;
  - the dependencies are in;
  - the doctor is outside the API block, with the OSC source in B1;
  - the drivers reader is B4;
  - the Weak profile host link is FT-GATES (9);
  - `window_place_calls` is B1;
  - `condition.rs` is C1 and B2;
  - `RESPONSE_PARTS` waits for FT-TRACEUI;
  - `windows-errors` is FT-DIAGUI-PART;
  - the lines for others are all sorted above.
- **TMP entries**: every `TEMP (TMP-n)` marker in the tree has its tracker row (only
  TMP-1242 is new). The comment "(TMP-400)" in `app/src/tray_host/tests.rs:224`
  predates this batch (it is in b1c757989) and is not a TEMP marker. The tracker has no
  TMP-400 row, a pre-existing point for the lead.
- **Contract section 4 gates**:
  - gate 4 (S227's click point) is met by FT-USERACT's trace;
  - the FT-DUMPS and FT-ZIP same-batch condition is met;
  - gates 1-3 and 5 (Direct3D 11, the call-count hook, S157 on a test copy, latency)
    and the Add Script dialog stay for the batch build (FT-GATES);
  - the visible groups (FT-TRACEUI, FT-DIAGUI, FT-DEBUGMENU, FT-TESTERSIGN), FT-TESTER
    (wave 2) and the later groups (S243, S244) wait for the order the contract gives.
