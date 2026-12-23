# Build contract: the 2026-12-23 feature-tour changes

The user said "go ahead and start the changes we already worked out of the tour" on 2026-12-23. Every decision is in
`claude/audits/2026-12-23-feature-tour-list.md` (T1-T29), with the approved pictures in
`claude/plans/2026-12-23-tour-pictures/` and `claude/plans/2026-12-23-log-settings-pictures/`. This file fixes the
**work groups**, **who owns which files** and the **interfaces between groups**, so the groups can work at the same
time. If a group needs a file another group owns, it asks the lead and does not edit it.

## Order

1. **Wave 0, SPEC (docs only, on mem/tools):** writes the spec statements, decisions, map lines and glossary rows for
   every approved item, and fills in the "Spec refs" table at the end of this file. The code groups start after it.
2. **Wave 1, ten code groups (below):** each works in its own worktree on its own branch. Each makes the worktree
   itself with `git worktree add E:\RustBuild\wt\tour-<name> -b tour/<name> mem/tools`, run in
   `E:\RustBuild\wt\act-stage2`.
3. **The lead merges** each branch into mem/tools, with `merge_branches.sh`, then a compile check (fmt and the four
   clippy lines).
4. **Wave 2, WORDING:** T21 (tick → select / clear, and "checkbox") and T29 ("the profile is running", which also
   covers T6's message). It runs over every file, so it goes **after** wave 1 is merged.
5. **One build, one full run, the window audit, end-to-end calls, and a picture compare** against the approved
   pictures. Then the user sees screenshots before any install. **Nothing is pushed.**

## Rules for every group (from .claude/CLAUDE.md and the memory rules)

- Never run `find /`, `find /c` or any find, ls -R, grep -r, du or tree from `/`, `/dev`, `/proc`, `/cygdrive` or a
  whole drive: it blue-screens this PC through vJoy. Search named folders, preferably with the Grep and Glob tools.
- **No cargo in wave 1.** The lead builds once, in batches. Write the code and the tests, and say for each new test
  why it fails on today's code. The Python guard tests (`test/unit/...`) may be run with the Poetry Python:
  `C:/Users/Stacie/AppData/Local/pypoetry/Cache/virtualenvs/joystickgremlin-4UY8FelE-py3.13/Scripts/python.exe`.
- One owner per job; new pieces declare themselves (no hard-coded lists of kinds); add a guard test that fails when
  something new bypasses the owner.
- Files stay under 1,500 lines, split by subject. `os_win/src/diagnostics.rs` (1,364) and `ui/src/trace_window.rs`
  (1,214) are near the limit: put new code in new files beside them.
- Any temporary code gets a `TEMP (TMP-n)` comment and an entry in `claude/plans/rust-port-temporary-code.md`. Code
  made unused by a change is deleted in that change.
- Each commit message has `Spec: <page> <S refs>` (from the table below) and ends with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Update the program map's section 2 (files), 3 (owns),
  10 (gaps) and 11 (tests) for every file you add or change.
- Every shell command is piped:
  `PYTHONUNBUFFERED=1 <command> 2>&1 | python E:/RustBuild/wt/act-stage2/tools/agent_log.py <GROUP>`.
- No artifacts, no push, no install, no change in `C:\Users\Stacie\Gremlin Platforms`, and C: only for Windows.
- Report the start and end clock time, the files changed, the tests added (and why each fails on today's code), and
  anything left over.

## Groups, files and interfaces

| Group | Items | Owns (only these change) |
|---|---|---|
| PRIV | T2 | `os_win/src/privacy_check.rs` (+ new files beside it); the scrub functions in `os_win/src/diagnostics.rs` (`scrub_*`, `user_folders`, `user_names`), moved into a new `os_win/src/diagnostics/scrub.rs` |
| DIAG-CORE | T1 (engine), T14 (file rows, Suggested rule), T15 (README text), T16, T17, T19 | `os_win/src/diagnostics.rs` parts, file list, readme, sizes (not the scrub), new files under `os_win/src/diagnostics/` |
| DIAG-UI | T1 (screen), T14, T15 (box), T22 | `qml/DialogSaveDiagnostics.qml` (+ new QML beside it), `ui/src/diagnostics_window/*`, `ui/src/backends/diagnostics*` |
| TRACE-CORE | T11 (row list), T12 (count), T23, T24 (data), T28 (trace.set, trace size option, Clear empties) | `core/src/trace.rs`, `core/src/trace/*`, `app/src/trace_program.rs`, `app/src/trace_targets.rs`, `app/src/shell/diag_calls/trace_controls.rs`, `register.rs` lines for trace |
| TRACE-UI | T7 (Trace clicks, Out-of-step names), T10, T11 (folded State), T12 (status text), T24 (rows), T25, T28 (Trace tab and Debug tab parts) | `qml/LiveLogTrace.qml`, `qml/DialogLiveLog.qml` (+ new QML beside them), `ui/src/trace_window.rs`, `ui/src/trace_model.rs`, `ui/src/backends/trace.rs`, `ui/src/live_log_window.rs` (Clear Log stays as is) |
| ROWLOOKUP | T7 (shared lookup, the other 11 windows, guard) | new `qml/row_lookup.js`; `qml/ControlTree.qml`, `qml/RigLayersPanel.qml`, and the row lookups of the 11 windows from ac5b98d5b (not LiveLogTrace.qml or DialogLiveLog.qml: TRACE-UI switches those to the shared lookup) |
| LOGS-CORE | T28 (engine) | `core/src/log_file.rs`, `core/src/log.rs` (SystemLog), `app/src/logs.rs`, `app/src/shell/qt_log.rs`, `helper/src/cli.rs` (log only), `input_tester/src/log.rs`, `os_win/src/crash_dump.rs` (dump keep-N), `app/src/previous_run.rs`, the settings registry entries for the logs keys, the log readers (`app/src/doctor_checks/logs.rs` reading lines only, `app/src/shell/ctl_calls/log_calls*.rs`) |
| LOGS-UI | T20 + T28 (screens) | new Log Files window (QML + ui model + backend + Recycle Bin call), the Debug menu's **Log Files…** command in `qml/main_commands.js`, `ui/src/backends/options_window/layout.rs` (the Logs page; General and Folders changes), `qml/ConfigGroup.qml` if needed, `qml/tester/LogsView.qml` |
| NAMES-DOCTOR | T4, T5 | `core/src/binding_edit.rs`, new `core/src/naming.rs` (the one cleaning step), `core/src/fingerprint.rs`, `core/src/library.rs`, `core/src/modules/files.rs` (the squeeze helpers become one), `app/src/device_history.rs`; `app/src/doctor_checks/*` names and details (not the reading lines in `logs.rs`), `app/src/shell/osc_diagnose.rs` names |
| GROW-SCROLL | T8, T26 | `theme/GremlinStyle/ScrollBar.qml` (and any list that sets `AsNeeded`), `qml/LibraryPageActive.qml`, `qml/SensitivityBottomBar.qml`, `qml/SensitivityHeader.qml`, new guard tests |

### Interfaces

- **DIAG-CORE → DIAG-UI** (in `os_win::diagnostics`; DIAG-UI uses only these):
  - `files_by_part(&ZipPlan) -> Vec<PartFiles>`, where `PartFiles { id, label, fixed: bool /* the report, always included */, files: Vec<FileRow> }` and `FileRow { name, kind /* "Log", "Older log", "Text", "JSON lines", "Marker", ... */, modified /* "YYYY-MM-DD HH:MM" */, bytes, older: bool }`.
  - `suggested(&[PartFiles], last_run_clean: bool) -> Vec<(part_id, file_name)>`. Suggested ticks: this run's logs and the newest trace, settings, devices, module files, device exports with pictures, History, the vJoy report, the open profile, Windows errors and the window screenshots. It leaves out the older copies unless the last run didn't end cleanly; then it ticks the previous run's copies.
  - `zip_estimate(&[FileRow]) -> u64`: the zip's real size, from each kind's measured packing (logs about 17 times smaller; .gmap and pictures don't shrink).
  - `PrivacyCache` keyed by (path, size, modified) with `check(texts, progress: &dyn Fn(done_bytes, total_bytes, &str))`: a tick only checks what's new.
  - `readme(..., description: &str)`: the user's text first, under "Please describe your issue here".
  - A "Running now" file and the trace-first extra rows (Path, User actions, System for the countdown, then the user's ticks put back).
- **DIAG-UI screen:** the tree (parts as parents with a tick, a dash or nothing; files as children), the columns Name, Type, Date and Size (click to sort, files sorted inside each part), **Suggested / All / None**, opening on Suggested with a blue edge while the ticks match, the file list at once with the privacy box waiting (spinner, progress bar, "The list above is ready…"), the "Please describe your issue here" box, and **Show Zip File** (Explorer with the zip selected).
- **TRACE-CORE → TRACE-UI:**
  - `Tracer::on_change` fires for every setter (device and control ticks, Out-of-step, every row, the numbers).
  - `TraceProgram::device_counts() -> { plugged, unplugged }`.
  - The tree's device list includes unplugged devices that still have trace settings: `{ uid, name /* through the one naming rule, never empty */, connected: bool, last_seen: Option<"YYYY-MM-DD HH:MM"> }`.
  - The snapshot's "Selected on the Trace tab: …" line asks every row for its own label.
  - `trace.set` and `trace.controls` drop `max_mb`; the trace size is the option `logs/trace-max-mb` (owned by LOGS-CORE).
  - The trace's Clear empties trace.log in place and leaves trace.log.1 alone.
- **ROWLOOKUP → TRACE-UI and others:** `qml/row_lookup.js` provides `find(rows, nameOrKey, keyOf, nameOf)`, which returns the one row or throws `"not_found: No row called '<x>'."` or `"bad_args: Several rows are called '<x>': <keys>."`. A guard test fails when a window defines its own row lookup, and when two rows in one tree share a name.
- **TRACE-UI:**
  - Clicks pass the row's **key** (for example `oos:<device uid>`), never its shown name. Out-of-step rows are named `<device> / Out-of-step check`.
  - The left list: wider by default so every name shows, a drag edge (width remembered), folding to a **tab**, the scroll bar in its own lane, and short names with their notes as tool tips.
  - The State block as one folded line "State (N lines) ▸"; the status "0 plugged in · 1 not plugged in"; unplugged devices greyed with a "not plugged in" chip and a tool tip; Points "Points: 18 of 19 ▾" with the hidden ones in a tool tip.
  - The Trace Options ▾ loses Max size to "Log file settings: see Options › Logs"; its Clear button is named **Clear Log** with the same question as the others; Show Trace File and the Debug tab's Open Logs Folder become **Log Files…**; "(one older copy kept)" goes. The Debug tab's level buttons and both Clear Log buttons **stay**.
- **LOGS-CORE → LOGS-UI and TRACE-CORE:**
  - Option keys in the settings registry, group "logs": `logs/max-mb` (1-1000, default 1), `logs/copies` (1-10, default 1), `logs/trace-max-mb` (1-1000, default 5), `logs/crash-dumps` (1-100, default 5).
  - The logs folder setting keeps its key but shows on the Logs page; Diagnostic logs and Log When Not Responding keep their keys.
  - `log_file::copies(path) -> Vec<PathBuf>` (newest first) is the one helper every reader uses.
  - Every program log rotates while written: system, user, crash (at the **next start**, after the previous-run check), Qt, Device Helper, Input Tester. Crash dumps keep the newest N, pruned after the previous-run check reads them.
- **LOGS-UI:**
  - The Options **Logs** page as in picture 1b. General loses Diagnostics, and Folders loses Logs folder.
  - The Log Files window as in `7-log-files-window-after.png`: groups, Suggested / All / None, Clear N Logs, the red Clear All Logs, Cancel, **Show** per row, **Empty** for logs in use, Open Logs Folder, and Recycle Bin after asking. Program records stay locked.
  - Debug › **Log Files…** right below Live Log Reader.
  - The Input Tester's Logs tab: the pointer line "Log file settings: see Gremlin-Platforms Options › Logs", with Open folder kept and "(one older copy kept)" gone.
- **NAMES-DOCTOR:** `naming::clean(&str) -> String` (trim, and squeeze runs of white space to one space, keeping case) is used by the one naming rule and by every former squeeze helper (the lower-casing ones call it, then lower-case). The device history names devices through the rule. A guard test fails when a device name is shown or written without the rule. Doctor checks are named by what they look at; the always-ok lines that were false are fixed; "previous-run" becomes "Last run".
- **GROW-SCROLL:** a list with more to scroll always shows its bar (the style's default), with a guard test. A button or drop-down whose text holds a name or a list cuts with "…" and shows the full text in a tool tip, with a guard test. It applies to the four T26 places; Points is TRACE-UI's.

## Wave 2, WORDING (T21, T29 and T6's message; written by the lead 2026-12-23 09:50)

Starts after wave 1 is merged into mem/tools (including tour/diag-fix and tour/trace-fix). It changes
words only: no behaviour, no layout. Each group works in its own worktree
`E:\RustBuild\wt\tour-w-<name>` on branch `tour/w-<name>`, cut from mem/tools, with no cargo.

**The rules (glossary rows 253 and 361, spec 13 S160, decision D-TOUR-2026-12-23):**
- T21: in everything people read or type (screens, messages, tool tips, Help, the control API's call
  names, arguments, answer fields and help), choosing something with a checkbox or check mark is
  **select** / **selected**, taking the check away is **clear** / **cleared**, the box is a
  **checkbox**, and counts read "N selected". Never tick / ticked / untick / unticked / tick box.
  **Timer ticks and internal code names keep their words** (Rust and QML identifiers, private
  property names, `tick` of a timer, log targets).
- T29: in sentences, **the profile is running** / **start the profile** / **stop the profile**;
  **Run** and **Stop** only for the buttons and the states that bear those names. "Needs a Run",
  "No Run", "Start the Run", "while Run is on" and the like go. T6's message (13 S147) becomes
  "The profile isn't running. Start the profile, then try again."
- A changed on-screen text keeps its length class (no new growing controls, 09 S196).

**API rename table (decided by the lead under the T21 rule; the old names go, no aliases: the
program is unreleased):**

| Today | New |
|---|---|
| `copyTo.tick`, `drivers.tick`, `liveLog.trace.tick`, `osc.import.tick`, `resetDevices.tick`, `screenSaver.wake.tick`, `sensitivity.copyTo.tick` | `copyTo.select`, `drivers.select`, `liveLog.trace.select`, `osc.import.select`, `resetDevices.select`, `screenSaver.wake.select`, `sensitivity.copyTo.select` |
| `library.profiles.tickAll`, `moduleSetup.tickAll`, `osc.import.tickAll` | `library.profiles.selectAll`, `moduleSetup.selectAll`, `osc.import.selectAll` |
| `osc.import.tickNone` | `osc.import.clearAll` |
| `trace.controls` answer field `ticked` (and any other answer field or argument named tick/ticked) | `selected` |
| unchanged (timer ticks) | `test.screenSaver` argument `tick`; the plugins' pushed call `tick` |

**Groups (one owner per file):**

| Group | Owns |
|---|---|
| W-QML | `qml/**` except `qml/help/`; `theme/**`; `action_plugins/**` (the action declarations' ids per the table) |
| W-HELP | `qml/help/**`: the T21/T29 words, plus the Help for the tour changes (Options › Logs, Debug › Log Files…, the Save Diagnostics tree with Suggested / All / None, the description box and Show Zip File, the Trace tab folding to a tab, Clear Log, Log Files… buttons, unplugged devices, the Points count; `options_profile.js` still lists Diagnostics under General; `tools.js` still describes qt.log, Max size, Clear Trace File… and Show Trace File) |
| W-UI | `native/crates/ui/**` (strings, model texts, their tests and goldens inside the crate) |
| W-APP | `native/crates/app/**` (incl. `app/tests/data/action_ids.txt` and the control API registry's call help), `native/crates/os_win/**`, `native/crates/input_tester/**`, `native/crates/helper/**`, `native/crates/ctl/**`, `tools/gremlin_mcp/**` |
| W-CORE | `native/crates/core/**`, `native/crates/actions/**`, `native/crates/drivers/**`, the other crates not named above |
| W-DOCS | `claude/glossary.md` (the older rows that still say tick), program-map statements that quote a renamed string or API name (13 S160 gets the table's names), `README.md` and `AGENTS.md` if they quote them |
| W-TESTS (after the others) | `test/**` outside the crates: parity_ui, unit, behaviour, golden_files; it updates what the other groups' reports list as pinned |

Each group lists in its report every string and name it changed that a test or another group's
file pins. `claude/control-api-help.json` and `claude/control-api-reference.md` are regenerated by
the lead after the build (`tools/control_api_reference.py --refresh`).

## Spec refs (filled in by SPEC)

| Item | Page and S refs |
|---|---|
| T1 | 01 S252, S240 (the check after the list, cached per file), S212 |
| T2 | 01 S132, S240; gap PRIVACY-PLACEHOLDER-PATH |
| T4 | 02 S151 (S154 unchanged); gap NAMES-DEVICE-HISTORY |
| T5 | 01 S236, S237, S233 ("Last run"); gap DOCTOR-FALSE-OK |
| T6 | 13 S147 (keeps refusing; the wording is wave 2, with T29) |
| T7 | 01 S146 (1); 13 S124 (S119 unchanged); gap TRACE-OOS-SAME-NAME |
| T8 | 09 S195 |
| T10 | 01 S146 (4) |
| T11 | 01 S185 (1, 2); gap TRACE-ROW-LIST-FIXED |
| T12 | 01 S185 (3), S149 (2) |
| T14 | 01 S251, S212 |
| T15 | 01 S253 |
| T16 | 01 S213 |
| T17 | 01 S254 |
| T18 | none (not wanted; recorded in 01 section 12, D-TOUR-2026-12-23) |
| T19 | 01 S251 (real size, pictures kept, screenshots in Suggested) |
| T20 | 01 S250, S65 |
| T21 | glossary row "Choosing something with a checkbox or check mark"; 13 S160 (wave 2) |
| T22 | 01 S253 |
| T23 | 01 S146 (2); 13 S87; gap TRACE-HOOK-SILENT (13) |
| T24 | 01 S146 (3); 13 S88; 02 S151; gap TRACE-CONTROLS-NULL-NAME (13) |
| T25 | 01 S149 (1); 09 S196 |
| T26 | 09 S196; 10 S81; 05 S159 |
| T28 | 01 S248, S249, S250, S40, S42, S55 (unchanged), S96, S100, S101, S112, S124, S149 (3-5), S233; 02 S115, S116; 13 S87, S88, S140; gap TRACE-COPIES-OPEN (waits for the user) |
| T29 | glossary row "The profile while Run is on, in sentences" (rule already there); decision 01 section 12 D-TOUR-2026-12-23; 13 S147 (wave 2) |
| All | gap TOUR-2026-12-23-UNBUILT (01) until every "(not built yet: tour build ...)" tag reads built |
