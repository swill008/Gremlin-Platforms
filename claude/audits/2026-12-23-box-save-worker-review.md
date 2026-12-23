# SAVE-WORKER review findings

- Commit: e72fbf7eb (SAVE-WORKER). Diff: review/save-worker.diff. Spec: review/save-worker-spec.md.
- Source: archive mem-tools-41b661238, read at /var/tmp/aibox-scratch/master/pp-sw/ (paths below are under native/crates/).
- Read-only review on the box, not built or run. Nothing was edited.
- Method: three reviewer reports (threads, tests/dead/countdown, privacy) were each re-checked against the source, finding by finding. Verdict per finding: CONFIRMED (lines read), WRONG, or UNPROVEN.
- Not reported (known open): support.bundle still checks separately from its write (SAVE-FIX); no progress text while gathering.
- Counts: blocker 0, should-fix 6, nit 8.

---------------------------------------------------------------------

## BLOCKER

None found.

## SHOULD-FIX

### SF1. A panic in the save worker leaves the dialog busy for good (reviewer C1) - CONFIRMED
- ui/src/diagnostics_model.rs:244-262 (`start_save` worker closure); core/src/threads.rs:253-262 (`start_counted`); ui/src/diagnostics_window.rs:292, 317, 327.
- What I read: `gremlin_core::threads::start` does catch panics. `start_counted` wraps `f` in `panic::catch_unwind(AssertUnwindSafe(f))`, sets `guard.panicked`, and logs "<thread> ended by a panic: ...". It does not report the panic to the caller and has no hook the dialog can use.
- Tracing is restored: `read` is a by-value parameter of `save::save` (save.rs:67-75) holding the `TraceHold`, so the unwind drops it. (Also `hold` was moved into `read` at diagnostics_model.rs:243.)
- But `handle.queue(move |model| model.finish(saved))` (diagnostics_model.rs:259) is after the call that panicked, so it never runs. `busy` is cleared only by `finish` (diagnostics_window.rs:327) or by a failed `start_save` (:317). Nothing else clears it. I found no catch_unwind in diagnostics_model.rs or diagnostics_window.rs.
- Case: a part's read panics during `gather` (exports building, doctor checks, the Event Log read, the pictures). The log has one line. The dialog's privacy box keeps its spinner (`previews.save_started()`, diagnostics_model.rs:688). `save_async` returns false at diagnostics_window.rs:292 for every later Save. There is no result line. The person must close and reopen the dialog.
- Why it is more exposed now: this diff moved the exports, History, module files, Event Log, pictures, doctor and profile reads from the window's thread into this worker. A panic there used to be a different failure.
- Fix (suggestion, not a diff: I am not sure of the exact lines): in the closure at diagnostics_model.rs:~248, wrap the `backend.save_selected(...)` call in `catch_unwind(AssertUnwindSafe(..))`, and map a panic to the same `Saved { ok: false, message: backend.failure_text(&dest), check: None }` used for `None`. Then `finish` always runs. No test covers it; add one with a backend whose `save_selected` panics.
- Changes behavior: a panic would now show "couldn't be written" instead of a stuck dialog. The user decides.

### SF2. support.bundle still runs the slow collect on the window's thread, and its comment says otherwise (reviewer threads F1) - CONFIRMED
- app/src/shell/diag_calls/bundle.rs:158-186, ui/src/backends/diagnostics.rs:270-280, os_win/src/diagnostics.rs:~714-797, app/src/diag_source.rs.
- Chain, each line read: `collect` (bundle.rs:161) -> `api.on_main("support.bundle", hop, ..)` (:181, runs the handler on Qt's thread; core/src/control.rs:892-905) -> `backend.collect(include_profile)` (:170) -> `RustDiagnosticsBackend::collect` (ui diagnostics.rs:270-279: `default_ticked()` + optional profile, `self.zip_plan`) -> `diagnostics::collect_parts` (:224) with `self.source`, the raw `ProgramDiagSource`, not `held()`.
- `default_ticked` (os_win diagnostics.rs:165) is every PARTS entry with `ticked: true`: logs, settings, devices, modules, exports, history, vjoy_report (PARTS lines 112-144). screenshots, profile and windows-errors are `ticked: false` (:149-160), so they are not read here.
- What `collect_parts` calls on that thread, and whether it does file I/O:
  | Call (diag_source.rs) | Does file I/O? |
  | `module_files` :301 | Yes: `read_modules` lists the folder, then `std::fs::read` of each `module.json`. |
  | `history_files` :315 | Yes: `read_dir` of history, `std::fs::read` of every .jsonl (whole files). |
  | `device_exports` :311 -> `exports_of` :85-115 | Builds a .gmap per device with a file (`PackExport::assemble`, `owners.with_profile`). Reads the module store; I did not read `assemble`, so the exact I/O is UNPROVEN, but it is the dialog's slowest part. |
  | `doctor_text` :211 -> `doctor::global().run` | Yes: runs every registered check. access.rs:73-78 and folders.rs:150-156 create and remove a probe file (a write); logs.rs:61 opens a log and reads its tail; settings.rs:67 reads file metadata. |
  | `snapshot_text` :293 -> `state_text` | In memory plus a process-memory query (no file). |
  | `vjoy_report` :337 | No: reads the cached device list. |
  | `window_count` :341 | No file; it runs inline because it is already on the window's thread. |
  | `logs_dir`, `settings_path`, `tester_dir`, `devices`, `versions`, `folders`, `recent_lines`, `window_state` | Paths or memory only. |
  The logs, settings and tester files themselves are read later (in `entries()`), on the control thread, not here.
- The doc comment at bundle.rs:158 ("the plan is collected on the window's thread (the open profile and the window state)") understates this: the window's thread also reads every module file and History file, builds every .gmap, and runs all doctor checks, including two that write and delete a probe file.
- Not a deadlock: the wait is `api.time_left(DEFAULT_TIMEOUT)` (bundle.rs:180). A job that already started keeps running after the caller gives up, and its plan is then discarded ("nothing was collected", bundle.rs:182-184). The window's thread stays held for the whole read.
- This is the same slow work the diff moved off the window's thread for the dialog's Save.
- Fix options: (a) change how it behaves: take on the window's thread only `held(false)` plus the selection (as `SaveOrder::take`), then gather on the control thread, as the dialog does; (b) only correct the comment at bundle.rs:158 to say the default parts are read there, and record it as a known gap. Changes behavior (a): the user decides. (b) is comment-only and I am sure of the intent, not the lines, so no diff.

### SF3. state.txt names the open profile's file when "The open profile" is not selected (reviewer privacy F1) - CONFIRMED (spec reading is a decision)
- os_win/src/diagnostics.rs:1119-1129 (state.txt, under `if plan.has("logs")`, no profile test); ui/src/trace_window.rs:1015-1037 `program_snapshot`: `"Profile: {name}, running|not running"` where `name = path_name(profile_path)` (or "Untitled.xml").
- Case: logs ticked, "The open profile" not. The zip holds `state.txt` with `Profile: Hornet.xml, running`, while running-now.txt (S254 answer 2a) says only "A profile is open; it is running." (running.rs:`state`, gated by `Needs::Profile`, running_now.rs:25, 59-60).
- The comment at diagnostics.rs:1124 says the file name is "scrubbed as a file name": this only removes the user name from a path. A profile name like `Hornet.xml` stays.
- Whether it breaks the spec: S236 says lines that hold profile, settings or network details are in full only when that part is selected; S254's new text speaks only of Running now's State section. So it is inside S236 by its aim, outside S254 by its words. The trace log lines of the same Program snapshot section very likely carry the same line (reviewer's view; I did not read core/src/trace/control.rs, UNPROVEN).
- Fix (suggestion): blank or reduce the "Profile:" line in state.txt to "A profile is open; it is running." when `!plan.has("profile")`. Changes behavior: the user decides.

### SF4. .gmap exports and window pictures are written with no check and no profile gate (reviewer privacy F2) - CONFIRMED (pre-existing; decision)
- os_win/src/diagnostics.rs:1204-1229 (`binary_parts`, `binary_entries`); zip_write.rs:100-104; app/src/diag_source.rs:82-84 ("the open profile's wires go in as they are now").
- Only the entry names go through `clean_name`. The bytes are never given to `check_and_read` and never scrubbed. The doc comment says .gmap files are "already cleaned of the user's names by Export", which covers the user name, not the computer name or the folders.
- Case: "The open profile" not selected, but a device with a module is exported: its .gmap carries the open profile's bindings for that device. A window picture of the main window can show the profile name and path.
- It is not from this commit. This diff does keep it as is, and the spec's "every written text was checked" holds only because binaries are "not text". Reviewer says S251 now puts the pictures in Suggested: I did not verify that (UNPROVEN); the row exists (file_rows.rs:26, 296).
- Fix: at least say in the privacy box that pictures and exports are not checked; or leave the profile wires out of the export when the profile part is not selected. Changes behavior: the user decides. No diff.

### SF5. Countdown order: no test reaches the real hold plumbing or the failure paths (reviewer tests T5) - CONFIRMED
- ui/src/diagnostics_model.rs:236-250, 659-676; ui/src/backends/diagnostics/save.rs:67-75; tests.rs:939 (`a_trace_first_save_reads_running_now_before_tracing_goes_back`, built by the test with its own `hold_tracing()` at :983).
- The code is correct on every path I read (see "Checked, no issue" 3). But the model's `start_save`/`countdown_tick` need cxx-qt and no test runs them, and save.rs:62 promises "`read` is told either way, so a countdown always ends" with no test for: a non-`SaveOrder` plan, `gather` returning Err, and (after SF1) a panic.
- Fix: a save.rs test with a `read` closure that records its call, over (a) a plan of another type, (b) a source whose `now()` is None, (c) `gather` panicking. Test-only, no behavior change.

### SF6. Two tests are weaker than their names (reviewer tests T1, T4) - CONFIRMED
- T1 ui/src/backends/diagnostics/tests.rs:1162 `the_window_threads_part_of_a_save_reads_no_file_and_no_event_log`: fails on the old code (the window's thread would have read logs_dir, module_files, ... at :1200). But it sees only calls that go through `DiagSource`/`Noted`: a `std::fs` read added to `SaveOrder::take`, `held` or `HeldState::read` would pass. `save_quietly` runs on the test thread (:1214), so it cannot tell "asked in `gather` on a worker" from any other thread. The name says "no file".
- T4 os_win/src/diagnostics/tour_tests.rs:584 `a_saves_check_reads_each_text_once_and_checks_that_text`: nothing counts reads. It pins the hash check (the same key with different text is re-checked, :617-640) and that `ZipTexts` holds the checked text. The last block (:660-675) calls `save_checked` on an unchanged file, so a `write_entries` that re-read the file would pass; "written = checked" is pinned only by T3 (ui tests.rs:1246) in the other crate.
- Fix: in T4, change the file between `check_and_read` and the write and call `write_entries` on the returned texts, or add a read counter; in T1, record `std::thread::current().id()` in `Noted` and assert `window_state` is the only call on the test thread when `take` runs. Test-only.

## NIT

### N1. Tracing stays on through the whole gather (reviewer C2, threads F3) - CONFIRMED
- save.rs:67-75, diagnostics_model.rs:243-250. `read()` (which drops the `TraceHold`) comes after `gather()`, so the trace records the save's own reads, including the pictures hop (up to 20 s, diag_source.rs:51) and up to about 36 s of bounded hops in all (reviewer's sum: 3 + 20 + 3 + 10 + 0.25 s; I confirmed the 20 s picture limit and the sequential order on the worker, not the other limits).
- This matches S213/S254 ("tracing stays as it set it until Running now is read"). It changes what the trace file holds, so it is reported only. The trace file's text is read after `read()` (check_and_read), so no write is lost.

### N2. Order depends on `read_running_now` being the last line of `gather` (reviewer C3) - CONFIRMED
- save.rs:52 is the last statement; nothing asserts it. A part added after it would be read with tracing already back. Add a test that the last entry of `asked` is "running_now" among the gather reads (T1's `asked` is an ordered Vec).

### N3. Window pictures do file I/O on the window's thread (reviewer F2) - CONFIRMED (spec accepts it)
- app/src/diag_source.rs:355-366 `hop(&QtMainThread, SHOTS_LIMIT, grab_windows)`. After the job starts, Qt's thread is held until it ends, whatever the 20 s limit says: per window a PNG encode and write, a read, a delete (reviewer's detail of `grab_windows` :148-167; I did not read those lines). Only a Save with the pictures part ticked. Possible fix: grab to an in-memory image on the window's thread, encode and write on the worker.

### N4. `os_win::diagnostics::collect` has no non-test caller (reviewer dead code) - CONFIRMED
- os_win/src/diagnostics.rs:~697-707. My grep finds only os_win/src/diagnostics/tests.rs:279. `RustDiagnosticsBackend::collect` (ui diagnostics.rs:270) rebuilds the same list. Pre-existing; this diff edits its neighbours and its doc. Delete it and port the test, or route `RustDiagnosticsBackend::collect` through it.

### N5. The "collect failed" branch is now unreachable from the real backend (reviewer dead code) - CONFIRMED
- ui/src/diagnostics_window.rs:307-311 runs when `env.collect` is false. `ModelEnv::collect` (diagnostics_model.rs:219-224) calls `collect_parts`, which now always returns `Some(Box::new(SaveOrder))` (ui diagnostics.rs:299-301). Only test backends return false. Keep for the trait, or note it. Also `save::save` (save.rs:75-79) drops the `Err(String)` reason from `gather` and logs a fixed text; keep the reason in the log line.

### N6. Trait default `save_selected` writes an unchecked zip (reviewer privacy F5) - CONFIRMED
- ui/src/diagnostics_window.rs:192-205: `read(); self.save(plan, dest)` with `check: None`. The real backend overrides it (ui diagnostics.rs `save_selected` -> `save::save`), and the model calls only `save_selected`. A future backend that does not override gets an unchecked zip. Make it required or have it say so.

### N7. Dialog check reuses a result by path+size+mtime(seconds) (reviewer privacy F4) - CONFIRMED, effect limited to the dialog's box
- os_win/src/diagnostics/privacy_cache.rs:31-43 (`as_secs`), :200 (`check_plan`: `self.kept(k)` with no text test). A log rewritten in the same second to the same size shows the old result in the privacy box. The save does not use this path: `check_and_read` calls `kept_for` (:154) which also requires an equal hash of the text. Tests: T4 pins that. No zip can hold unchecked text through it.

### N8. Test details (reviewer T2, T3, T6-T9) - CONFIRMED, minor
- T2 (tests.rs:456) does not pin the change (same assertions on `gathered()`); T6 (:680) and T5 pass on the old code (they guard, not pin); T3 (:1246) covers only a Disk text that grows, not a Text source or a vanishing file; T8 (bundle/tests.rs:179) checks that running-now.txt is listed, not its text, and `Box::leak(Registry::new())` leaks; running/tests.rs:236 asserts an exact string that depends on no other test calling `set_backend_owner` (only main_window.rs:517 does, outside tests); program_screens/tests.rs:178 repeats the line above it.

---------------------------------------------------------------------

## Reviewer findings checked and dropped or downgraded

- privacy F3 (Running now error text and `last-run` bypass the part gate): UNPROVEN. running_now.rs:64 does write `Couldn't be read: {why}` in full for a section that needs Profile or Settings (confirmed), and `last-run` is `Needs::Nothing` with `previous_run::panic_lines` (previous_run.rs:375-379, lines containing " Panic on "). Whether either can hold a profile name or address is not shown: the error strings seen are generic. Not reported as a finding; worth one line in a later review if a section's error can quote a profile.
- privacy F6 (FNV-1a 64 as cache identity): WRONG as a finding. Accidental collision is negligible, and a deliberate one is the accepted limit (R-2). Not reported.
- tests T7 (`read_running_now` as a method): CONFIRMED, fine; the trait default no-op is untested (covered by N8).
- threads: "bundle's `.waits()` call runs `read_running_now` on the control thread": CONFIRMED (bundle.rs:185 is after `on_main` returns).

## Checked, no issue

1. What the window's thread reads in a dialog Save:
   - ui/src/diagnostics_model.rs:219-224 -> ui/src/backends/diagnostics.rs:299-301 `collect_parts` -> save.rs:31-36 `SaveOrder::take`: `held(true)` (diagnostics.rs:234-238, Arc clones) and `HeldState::read` (preview.rs:46-54): one call, `source.window_state()`.
   - `window_state()` in memory plus Qt property reads only (reviewer traced diag_source.rs:42-48 -> window_plumbing state_text; I did not re-read the C++). No file, no Event Log.
   - `start_save` (diagnostics_model.rs:230-263) takes the plan and the countdown hold and starts the worker through `gremlin_core::threads::start` (:177); nothing else.
2. Hops from the worker: bounded, no lock held while waiting, no path where Qt's thread waits for the worker except `threads::shutdown` at quit (2 s, app/src/main.rs:518, logs "Threads still running"): reviewer's trace of diag_source.rs:341, 355; running.rs:34, 72-77; window_place_calls.rs:149-168; device_calls.rs:69-77, plus my reading that `progress_teller` (diagnostics_model.rs:195-209) and `handle.queue` only queue. `PrivacyCache.store` (privacy_cache.rs:123-137) is locked only for map get/insert. Not found: a deadlock.
3. Countdown and `TraceHold` order (every path ends with tracing back, and Running now is read first wherever a zip is made):
   - normal: `read()` at save.rs:74 after `gather` (Running now at :52).
   - worker fails to start: the closure and its hold are dropped (threads.rs:260-275), `start_save` false, `countdown_tick` drops the slot (:672).
   - `start_save` returns false before taking the hold (no plan): the hold stays in `env.countdown`, dropped at diagnostics_model.rs:665-672.
   - not a `SaveOrder`, or `gather` Err: `read()` runs before `gathered?` (save.rs:74-75).
   - panic: the unwind drops `read` (tracing back; the dialog stays busy, see SF1).
   - window closed mid-save: the worker holds the hold; `handle.queue` fails quietly (diagnostics_model.rs:259).
   - Close during the countdown: `stop_countdown` -> `end_countdown` drops the run (diagnostics_model.rs:~630-639); Close after zero: no-op, the worker's `read()` restores.
4. Privacy of every written text (dialog Save):
   - `save_checked` (zip_write.rs:140-158) writes only `texts.entries()` from `check_and_read` (privacy_cache.rs:249-310); `write_part` (zip_write.rs:55-93) reads no file for text. README is built from the read texts, checked, and inserted first (privacy_cache.rs:~303-307). Each Disk text is read once; the key is taken before the read; a kept result stands only with an equal text hash (`kept_for`, :154-156; `result`, :159-173). Text is scrubbed in `Pending::read` before the check and the write (reviewer traced diagnostics.rs:928-1005).
   - Profile details: Running now is gated by `Scope { profile: plan.has("profile") && plan.wants_any("profile/") }` (os_win diagnostics.rs:1131-1134; running_now.rs:50-66) and its State short text names no profile (running.rs:~190-205). `profile_of` runs only when the profile is ticked (diagnostics.rs:722-726). The doctor scope (diagnostics.rs:752-755, `on("profile")`) and Running now's scope agree, because `gather` sets `only_files` from the same files that made `parts` (`zip_selection`, preview.rs:174-181; save.rs:45-47). window-state.txt carries no profile name (reviewer read window_plumbing/trace.rs:231-300; I found no title or path in the part of window_trace_model.rs:530-600 I read).
   - Exceptions: SF3 (state.txt) and SF4 (binary entries).
5. Dead code: `DiagnosticsBackend::save`, `RustDiagnosticsBackend::write`, `os_win::diagnostics::save`/`write_plan_zip`/`write_zip_limited`, `RustDiagnosticsBackend::collect` and `read_running_now` all have a live non-test caller (support.bundle: bundle.rs:137, 170, 185). `check_plan` (preview.rs:~234), `check_and_read`, `ZipTexts`, `save_checked`, `SaveOrder::{take,gather}`, `save::save`, `HeldState.pictures` are each live on the dialog path. `PROGRAM_SOURCE`, `set_program_source`, `program_source`, `program_user_names` and the old `write_zip` have no references left (reviewer's grep; I did not re-run it for each).

## Not checked (needs a build or more than a read)

- Nothing was built or run: no compile, clippy (-D warnings; unused `Weak`/`Arc` imports in diag_source.rs and install.rs not checked), no test run. Whether the listed tests fail on the old code is by reading, not by running it.
- cxx-qt behavior: the countdown, `qt_thread().queue`, and the window closing during a save; the QML (`onClosing`, `stopCountdown`, whether Close is disabled while busy, so whether SF1 can be worked around by the user).
- Qt-side cost of the window-thread reads (`wt_read`, property reads of `trayed`/`uiState`) and the real duration of any hop.
- `PackExport::assemble` and the doctor checks' own I/O beyond the lines named in SF2; every doctor check's output for a profile name; the contents of panic lines and of the trace log's Program section (SF3, privacy F3).
- Whether Suggested selects the window pictures (S251) and what text tells the person the pictures and exports are not checked.
- Windows-only behavior: the Event Log read, HidHide, vJoy driver reports, file-time resolution of the mtime key.
- privacy.md was complete when read (no waiting was needed).
