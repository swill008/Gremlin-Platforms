# Questions after the checkpoint (one stable list, 2026-12-23)

**Answered 2026-12-23 19:29, the user: "all 50 questions approved as recommended."** Every question's a) holds. The work is done by the FQ groups on their own branches (claude/timings.md rows "FQ-*").

These are the decisions the after-checkpoint fixes could not make on their own. The fixes that needed no answer are done: they were written on their branches, checked by reading and formatting only, and wait for the batch build. What is left here changes a spec statement, a visible word, or a behavior the user should choose. The numbers below stay fixed while you answer: question 14 is always question 14, in every message, even after others are answered. Each question names the plan item ids in brackets, so you can find the longer text in `claude/plans/2026-12-23-after-checkpoint-fix-plans.md`. Effort figures come from `claude/timings.md` and name the kind they come from. Nothing in this file has been built or run yet; an answer only starts the work, and every code change still goes through the next batch build.

Words used: the glossary's select and clear (never tick), and "the profile is running". Acronyms are spelled out once: MAC (media access control) address, UNC (Universal Naming Convention) path, DNS (Domain Name System) host name, OSC (Open Sound Control), NT (Windows NT) device path.

## Privacy check

**1. Should the privacy check stop treating every dotted number after the word "version" as a version?** [PRIV-N1]

   Today `os_win/src/privacy_check.rs:375-395` (`version_earlier`) exempts every dotted number that comes after any word ending in "version" on the same line. So `Gremlin version 1.2.3, OSC sender 192.168.1.5 blocked` raises no finding, and the test at `privacy_check/tests.rs:381` pins that. Page 01 S240 now says a dotted number counts as a version, not a network address, "when the word 'version' appears earlier on its line" (approved as T2 in D-TOUR-2026-12-23), so narrowing it changes an approved statement. For you: a real network address that shares a line with a version word would be reported instead of slipping through.

   - a) Narrow it: only the first dotted number after the version word (and a number straight after `ver`, `v`, `build` or `release`) is a version; later ones are addresses. Update S240 and the test at `tests.rs:381`.

     *Recommended: the check exists to catch an address that leaks, and one version word on a line should not hide a second number · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21), then compiled in the next batch build.*

   - b) Keep the rule as approved; every dotted number after a version word on the line stays exempt.

**2. Should the privacy check and the scrub learn percent-encoded paths such as `C%3A%5CUsers%5C...`?** [PRIV-N3]

   Today `os_win/src/diagnostics/scrub.rs:244-250` splits paths on `\` and `/` only, and `privacy_check.rs:618` needs a literal `:` after the drive letter, so `url=C%3A%5CUsers%5C<user%20name>%5C...` is neither scrubbed nor reported. Page 01 S132 lists how a path is written ("with `\`, with `\\`, with `/`, and as a `file:///` address"); percent-encoded separators are not on it. No program writer of such a line was found. For you: building it costs a medium change in two files for a form nothing in the program writes.

   - a) Do not build it; write the limit in the doc comment of `scrub.rs` (question 6 is where you can ask for S132 to say it).

     *Recommended: no writer of this form exists, so the code would guard nothing real · Effort: 0 min of program work; a comment edit is under 1 min (timings.md: Rust fixes without cargo).*

   - b) Build it: `folder_len` reads `%5C` and `%2F` as separators, and `neutral` decodes `%5C %2F %3A %20`. Effort: 3-8 min (timings.md: agent fix).

**3. Should the privacy check read UNC paths (`\\nas-home\backup\...`) and NT device paths (`\Device\HarddiskVolume3\...`) as full paths?** [PRIV-N4]

   Today `privacy_check.rs:618-626` (`drive_at`, `path_hits`) starts a path only at a drive letter, so the user name inside such a path is replaced but the server name and share stay and no finding is raised. The module note at line 21 says so. Page 01 S240 says "a full path outside" the allowed folders without naming UNC. No writer of whole NT paths was found.

   - a) Leave it and keep the note.

     *Recommended: nothing in the program writes these forms · Effort: 0 min.*

   - b) Build it: `path_hits` also starts at `\\` + host + `\` and at `\Device\`; the allowed list stays drive-based. Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).

**4. Should the privacy check flag a MAC address written with no separator (`001A2B3C4D5E`, `001a.2b3c.4d5e`)?** [PRIV-N7]

   Today `privacy_check.rs:449-469` needs `:` or `-` between the six pairs. A bare twelve-digit hex run also matches hashes and ids, so a rule would add false alarms. No writer of these forms was found.

   - a) Do not build it.

     *Recommended: false alarms on hashes outweigh a form nothing writes · Effort: 0 min.*

   - b) Build only the dotted three-group form and a bare run right after the word "mac". Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).

**5. Which false alarms of the privacy check should be removed?** [PRIV-N10b]

   Today these give a finding: a four-part driver version such as `vJoy driver 2.1.9.1 installed` (reported as a network address), a mask `255.255.255.0`, the folders `C:\Users\Public\...` and `C:\ProgramData\...` (reported as private full paths), and the word `PC` replaced by `<computer name>` (`privacy_check.rs:76-91`). Each change moves what S240 reports or S238 replaces.

   - a) Allow `C:\Users\Public` and `C:\ProgramData` as not private; leave the version quads, masks and the word `PC` as they are, and I tell you once that `PC` is replaced.

     *Recommended: these two folders hold nothing of the user's, and the other three need guesses about meaning · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Do (a) and also exempt a quad whose first number is under 10 and mask forms.
   - c) Change nothing.

**6. Should S240 and S238 name two forms the privacy fixes already cover (the 8.3 short form of an allowed folder, and the DNS host name)?** [PRIV-R4, PRIV-N10a, PRIV-N6]

   Built and closed on page 01: `C:\PROGRA~1\...` is allowed like `C:\Program Files`, and the computer's full DNS host name is replaced before the short COMPUTERNAME. S240 says only that the install folder is compared "as the scrub writes it", and S238 says "the computer name is replaced". The fixes follow the intent, so this is only about whether the statements say so in words.

   - a) Add one clause to each statement naming the two forms.

     *Recommended: the spec then matches the code and a later change cannot silently drop them · Effort: 1-4 min (timings.md: Rust fixes without cargo, docs only).*

   - b) Leave them implied.

## Logs and trace

**7. When the old saved Trace "Max size" (`debug/trace/max-mb`) exists, should it be carried over or dropped?** [TC-17 (a)]

   Today `core/src/trace/storage.rs:96-97` reads only `global/logs/trace-max-mb` (default 5 MB). A person who saved 25 MB under the old Trace option now gets 5 MB with no word. `trace/tests.rs:857` pins that the old key is never written; nothing pins what happens to a value saved under it. Page 01 S248 says the new key "replaces the Trace options' Max size" but not whether the old value moves. The project rule is no legacy compatibility by default for an unreleased program.

   - a) Drop it. Add to S248: "The Trace options' old saved Max size (`debug/trace/max-mb`) is not read; trace.log starts at the Options > Logs value (default 5 MB)." Add the test `a_saved_trace_size_from_the_old_key_is_dropped`.

     *Recommended: unreleased, no old profiles to carry over, and no one-time code to track · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Copy it once to `logs/trace-max-mb` and then ignore it. This is one-time code and needs an OT entry in `claude/todo.md`. Effort: 3-8 min (timings.md: agent fix).

**8. At start, should a leftover qt.log be left alone or rotated first?** [TC-17 (b)]

   Today `app/src/shell/qt_log.rs:102-113` (`QtLog::open`) opens for append and does not rotate at start; a leftover file is appended to and rotates at its first write over the size. Page 01 S101 now says qt.log "rotates while it is written... not only at start", which can be read either way. `app/src/shell/tests.rs:846-851` seeds an "old run" file but asserts nothing about it.

   - a) Leave it: add to S101 "At start an existing qt.log is left as it is and appended to; it rotates at its first write over the size (S249)", and add the missing assert.

     *Recommended: matches what the code does and the rotation rule in S249 · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Rotate at start when the file is over the size, before the first line. Effort: 3-8 min (timings.md: agent fix).

**9. Should trace.log keep as many older copies as "Older copies to keep of each log" says?** [TRACE-COPIES-OPEN, A-TRC-1]

   Today trace.log keeps exactly one older copy, `trace.log.1`, whatever the Options > Logs number is (`core/src/trace/file_io.rs`; tests at `trace/tests.rs:670` and `:683` pin one copy). The approved trace design "leaves trace.log.1 alone" (S149); whether trace.log follows the shared number was never asked (page 01 gap TRACE-COPIES-OPEN). For you: with one copy, the Options number does nothing for the trace.

   - a) Follow the shared number, like every other log, by using the one shared `log_file::rotate`. Update S149 and S249 ("trace.log rotates at its own size" stays; its copies follow the number).

     *Recommended: one rule for every log is easier to explain and the shared rotate is already safe against a refused rename · Effort: 3-8 min (timings.md: agent fix).*

   - b) Keep one older copy and say so on the Options > Logs row's note.

**10. After a refused rotation, should every log wait the same time before trying again?** [LOG-BACKOFF-TWO-TIMES, A-LOG-1]

   Today every other log (system.log, user.log, qt.log, tester.log and the Device Helper's log) tries again 5 seconds after a refused rotation (`log_file::RETRY`, `core/src/log_file/backoff.rs`), while trace.log waits 60 seconds (`ROTATE_BACKOFF` in `core/src/trace/file_io.rs`). The spec states no interval for either, and I did not find why trace.log uses 60 seconds.

   - a) Use one shared time, 5 seconds, by moving the trace onto the shared `RotateRetry`.

     *Recommended: one owner for the rule; a refused rename is usually another program holding the file for a short time · Effort: 3-8 min (timings.md: agent fix).*

   - b) Keep both and record the two times in S249.
   - c) Use one shared time that you name (for example 60 seconds).

**11. After Clear Log or a rollover, should trace.log start with a date line?** [A-TRC-7 (a)]

   Today `core/src/trace/state.rs:55-69` writes a `--- date ---` line only when the day changes, and neither Clear Log nor the rollover (done on the writer thread, `file_io.rs:539`) resets that, so the file starts with a time line and no date. A reader of a rolled file cannot tell which day it covers.

   - a) The writer writes the date line first in a new or emptied trace.log.

     *Recommended: every file then stands alone · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep today's behavior.

**12. What should the Save Diagnostics countdown clear when it ends?** [A-TRC-7 (b)]

   Today `ui/src/diagnostics_window/choice.rs:83-85` ends by calling `tick_device(&id, false)`, which clears the device's whole selection, including single controls you selected on the Trace tab during the countdown. The countdown's temporary selections are also saved at once. For you: a control you selected yourself can disappear when the countdown ends.

   - a) Clear only the "all" flag the countdown set, using a new `Tracer::set_device_all`; your own single selections stay.

     *Recommended: the countdown should undo only what it did · Effort: 3-8 min (timings.md: agent fix).*

   - b) Keep today's behavior.

**13. What should the first click on a partly selected unplugged device do on the Trace tab?** [A-TRC-7 (g)]

   Today `ui/src/trace_window/tree.rs:230` shows an unplugged device with single controls selected as partly selected, and the QML sends `checked: check !== 2` (`LiveLogTraceList.qml:184-185`), so the first click selects all and only the second clears. Its note says "Not plugged in. Clear its checkboxes...". Not yet seen on screen.

   - a) The first click clears it, since the device can't be traced and its sentence asks you to clear it.

     *Recommended: matches the note shown with the device · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Behave like a plugged-in device: the first click selects all.

**14. Where should the Input Tester's `tester\` files live when the data folder is moved?** [D-TESTERLOG, A-LOG-4, TESTER-LOG-FOLDER]

   Today the program gives the tester `--gremlin-dir <user folder>` (`app/src/shell/program/screens.rs:161`), so `tester.log` is written under the user folder, but the Log Files window and Save Diagnostics read `<data folder>\tester` (`install.rs:130`, `log_files_host.rs:110`). With a moved data folder the Input Tester group is empty. Page 02 S116 says `<data folder>\tester\tester.log`; S106 and S107 say `tester\expected.json` and `tester\result.json` with no root.

   - a) The whole `tester\` folder (expected.json, result.json, tester.log) follows the data folder. The tester gets a new `--tester-root` argument; `--gremlin-dir` stays the user folder for configuration.json and logs. Three tests are named in the plan.

     *Recommended: one folder, and the readers already look there · Effort: 10-16 min (timings.md: Opus new shared owner or feature; two programs and a launch contract).*

   - b) Only tester.log moves to the data folder; expected.json and result.json stay where they are.
   - c) Leave the writer and change the two readers to look in `<user folder>\tester`; S116's words change.

**15. Should a hand-made `-before-` backup log start selected in the Log Files window?** [A-LOG-5 (a)]

   Today `ui/src/log_files_window.rs:244` puts a log whose name contains `-before-` in Older logs, and the opening selection includes that group, though S250 says only "the older copies" are selected at open.

   - a) Drop that clause so such files fall into Other logs (not selected at open).

     *Recommended: a file you made by hand should not be selected for removal · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep them in Older logs but not selected at open.
   - c) Leave it.

**16. Should the first start after an update tell you that extra crash dumps were removed?** [A-LOG-5 (b)]

   Today `os_win/src/crash_dump/keep.rs:70-76` removes crash dumps beyond the number to keep (5) on the first start after the update; the only record is one Info line in system.log (`previous_run.rs:253-259`). A one-time notice would be a new message.

   - a) Leave it: the log line is the record.

     *Recommended: unreleased program with no old installs; a notice would be dead code soon · Effort: 0 min.*

   - b) Add a one-time notice with words you choose.

**17. Which words should the Log Files window use for sending files to the Recycle Bin?** [G-9 remainder]

   Built: the Clear question's verb now agrees with the count ("The selected file (2 MB) goes to the Recycle Bin"). Still open: `ui/src/log_files_window.rs:717` and `:722` say "moved to the Recycle Bin", while the glossary says "go to".

   - a) Use "go to the Recycle Bin" (goes for one file) everywhere, as the glossary says.

     *Recommended: one phrase, matching the glossary · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Change the glossary to allow "moved to the Recycle Bin" for the finished message.

## Save Diagnostics

**18. How long may the `support.bundle` call wait while it collects?** [D-SAVE4b]

   Today `app/src/shell/diag_calls/bundle.rs:187-193` runs `gather_bundle` and `save_bundle` on the call's own thread with no limit; only the hop that takes the window state is bounded. The call's declared `timeout` (`core/src/control.rs:338`, 10 s outside a call) is a limit the caller sees, not one the work obeys. The program rule is that every wait is bounded. Page 13 S93 and 01 S212 apply. I could not verify whether a collect with device exports and the stack sample finishes inside 10 seconds on a slow PC.

   - a) Run the collect on one worker and wait for the call's own limit (`api.time_left(DEFAULT_TIMEOUT)`); on a timeout answer "Diagnostics: collecting the facts took longer than the call allows; try again" and remove nothing the worker may still write.

     *Recommended: it keeps the limit the old hop already obeyed · Effort: 10-16 min (timings.md: Opus new shared owner or feature; thread and wait).*

   - b) Same worker, but a longer fixed limit that you name (for example 40 seconds, about what the dialog's own bounded steps add up to).

**19. What should the zip say when the window count could not be read in 3 seconds?** [D-SAVE4c]

   Today `app/src/diag_source.rs:341-346` answers 0 when the window thread does not answer (`unwrap_or(0)`), so the zip's README says 0 windows are open. The same source already says "the program's window thread didn't answer in time" when a picture hop fails (`:355-361`). Page 01 S251 and S254: the zip says what the program is doing.

   - a) Print "Open windows: unknown (the window thread did not answer in 3 s)"; the count becomes `Option<usize>`.

     *Recommended: an unknown count must not read as 0 · Effort: 3-8 min (timings.md: agent fix).*

   - b) Keep printing 0.
   - c) Use other words that you give.

**20. Should the Size column say when a log is cut at 8 MB?** [A-DIAG-2]

   Today `os_win/src/diagnostics/file_rows.rs:154` shows `meta.len().min(MAX_LOG_BYTES)`, so a 2 GB log shows "8.0 MB" and the zip holds only its last 8 MB; nothing in the dialog says so. S251's words are "the zip's real size", which is true.

   - a) Show "last 8 MB" in the Size cell of a capped file (a `capped` flag from the row to the tree).

     *Recommended: the person sees why the number is smaller than the file · Effort: 3-8 min (timings.md: agent fix).*

   - b) Leave it.

**21. Should the History and module files be cut at a size when the zip is made?** [A-DIAG-3]

   Today `app/src/diag_source.rs:319-330` and `:301-309` read every `*.jsonl` and every `module.json` whole (`std::fs::read`), and hold them for the life of the dialog. Whether History caps its own file is unproven (its owner was not read). S212 says only "History".

   - a) First find out whether History caps its file; if not, read these with the same tail rule as logs and the note "[only the last N KB of M KB]".

     *Recommended: the zip and the dialog's memory stay bounded for an old install · Effort: 3-8 min (timings.md: agent fix), plus a short read of the History owner first.*

   - b) Leave them whole.

**22. What should the zip say when a log you selected disappeared before the save?** [A-DIAG-4, A-SAVE-6]

   Today `file_rows.rs:149` drops a vanished row from the tree silently, and at save time the zip and README simply lack it. Only an unreadable existing file gets a `.not-read.txt` note (`tour_tests.rs:758`). The vanished-file test case of A-SAVE-6 waits on this answer.

   - a) Add a note entry `logs/<name>.not-read.txt` saying "`<name>` was gone when the zip was made", the same style as the unreadable-file note.

     *Recommended: same style as the existing note, so the person can see what is missing · Effort: 3-8 min (timings.md: agent fix); the A-SAVE-6 test follows in the same pass.*

   - b) Add one line to README.txt only, no extra entry.
   - c) Leave it.

**23. When the logs folder can't be listed, should the whole file tree fail or only the Logs part?** [A-DIAG-5]

   Built on branch `fx/diag-oswin`: if one part's folder can't be listed, `listing()` in `ui/src/backends/diagnostics/preview.rs` returns a failure for the whole tree ("The files couldn't be listed: ..."). The cost is that you can no longer save the other parts with Logs cleared, as you could before.

   - a) Show the tree with a note on the Logs part, so the other parts can still be selected and saved.

     *Recommended: a person whose logs folder is broken is exactly the person who needs to send the other files · Effort: 3-8 min (timings.md: agent fix).*

   - b) Keep what was built: the whole tree shows as failed, with the reason.

**24. In the Size sort, which way should equal sizes be ordered?** [A-DIAG-6]

   Today `ui/src/diagnostics_window/tree.rs:412` breaks ties with the name reversed, so ascending size lists ties Z to A and descending lists them A to Z. S251 says only "sort inside the part".

   - a) Ties by name A to Z in both directions.

     *Recommended: the order of equal rows then never looks random · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep today's order.

**25. Which real files should set the zip size estimate's ratios?** [DIAGZIP-ESTIMATE]

   Today `os_win/src/diagnostics/suggest.rs:23-31` estimates JSON lines, JSON, text and profile files at 5:1; only logs were measured (17:1). The constants must come from measuring real files with the zip writer's deflate level. The step needs sample files; I would read them only, never change them.

   - a) I measure the repo's `test/unit/xml/profile_simple.xml` and your real `system.log` (read only), write the ratios as named constants with the date and sample sizes, and add the test `the_estimates_are_near_what_the_zip_writer_makes`.

     *Recommended: real data, nothing copied out of your folders · Effort: no timing data yet for measuring real files; rough guess 3-8 min (timings.md: agent fix).*

   - b) You supply sample files for me to measure.
   - c) Keep the 5:1 guess.

**26. What words should appear when a Save Diagnostics worker fails inside?** [A-SAVE-3, D-THREADS-S2]

   Today a panic in the save shows the write-failure sentence "... couldn't be written to <folder>: the zip couldn't be written there." (`os_win/src/diagnostics.rs:1258-1272`), though the folder was fine. The list and check workers now tell a failure too (built): "The files couldn't be listed: an internal error (see the log)." and "The privacy check couldn't run: an internal error (see the log)." (constant `WORKER_FAILED` in `ui/src/diagnostics_window.rs`, copying glossary row 271).

   - a) Add a second save text "The zip couldn't be made (see the log)." for the panic guard only, and keep the two built texts.

     *Recommended: the message then names the real cause and matches the other two · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep the write-failure sentence for a save panic; keep the two built texts.
   - c) Use words you give for all three.

**27. How should window pictures stop doing file work on the window's thread?** [A-SAVE-4]

   Today `app/src/diag_source.rs:358` and `:148` (`grab_windows`) encode, write, read and delete a PNG per window on the Qt thread, up to the 20-second limit, only when the pictures part is selected. The fix needs files outside the diagnostics group: `grab_window` saves straight to a file (`ui_shim/src/window_tools.cpp:1042`, `window_tools_ffi.rs:64`, the seam at `ui/src/window_plumbing/tools/seam.rs:70`). Separately, the Memory section of the Running now file is written as one long line because `memory()` joins lines with no line end (`running.rs:260`); that bug needs no answer and goes to whoever owns `running.rs` (with the `health_section` extraction that lets the Health OK path be tested).

   - a) Route the shim and seam to their owners with one contract: `ui_shim` gets `grab_window_image(window) -> QImage` (null when gone), the seam gets `grab_image`, and `diag_source.rs` grabs on the window thread and encodes on the worker with no temporary folder. Unproven: whether a `QImage` can be sent to another thread here.

     *Recommended: one clean change instead of two · Effort: 10-16 min (timings.md: Opus new shared owner or feature), across three owners.*

   - b) A partial fix in `diag_source.rs` only: folder making, the file read and the delete move to the worker; the PNG encode and write stay on the window thread, and this is rewritten once (a) lands. Effort: 3-8 min (timings.md: agent fix).

**28. Should tracing stay on until Running now is read?** [A-SAVE-5]

   Today the countdown's tracing hold ends after `gather()` and `read()` (`ui/src/backends/diagnostics/save.rs`), so the trace records the save's own reads, with up to about 36 seconds of bounded hops in all. This matches S213 and S254 ("tracing stays as it set it until Running now is read"). No change is proposed.

   - a) Keep it as it is.

     *Recommended: it is the approved statement · Effort: 0 min.*

   - b) End the hold before the window-picture hop, so the save's own reads are not traced; S213 changes.

## Doctor

**29. Should the doctor's "Last run" check keep the area id `previous-run`?** [D-DOCTOR-LASTRUN]

   The printed line was fixed on branch `fx/doctor` (A-DC-3): the report line now shows only the check's name, so it reads "Last run: ..." and no longer "Last run · Last run". What remains is the area id, `previous-run` (`app/src/previous_run.rs:368-371`), which stays in the JSON answer and in `doctor.run {area}` (13 S139), and the test `doctor_checks/tests.rs` asserts it. The first plan recommended renaming it to "start" before the line was fixed.

   - a) Keep `previous-run` as the stable script id.

     *Recommended: the text no longer prints it, so renaming would only break scripts · Effort: 0 min.*

   - b) Rename the area to "start".
   - c) Rename the area to "logs".

**30. Should the "Last run" line name only a crash dump from that crash?** [A-DC-1]

   Today `previous_run.rs:437-440` names the newest crash dump in the folder with no time test, while the crash line below it is limited to this crash. A dump from last week can be named for a crash today. Page 01 S233 says "the newest crash dump".

   - a) Name a dump only if it is newer than the start of the unclean run; otherwise the line says "none since then". Change S233 and the existing test `a_left_marker_gives_not_clean_with_the_newest_dump_and_the_crash_line`.

     *Recommended: the line should not point at an older crash · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep S233 as written.

**31. What should the doctor say when the previous-run marker exists but can't be read?** [A-DC-5]

   Today `previous_run.rs:188` treats any read error as "clean" with no log line; only "not found" should mean clean. The first half, a Warning line in system.log, needs no answer and goes with this. The second half is what the doctor line says.

   - a) Log the Warning and show "The last run's state is not known." on the doctor line.

     *Recommended: an unknown state should not read as clean · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Log the Warning only; the doctor line stays "clean".

**32. Should the administrator line be a Warning when the answer can't be read?** [A-DC-7]

   Today `app/src/doctor_checks/access.rs:125-142` (`elevated_row`) answers Ok ("Whether the program runs as administrator could not be read.") when the answer is unknown. A Warning adds one yellow line.

   - a) Make it a Warning.

     *Recommended: Ok should mean it was checked · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Keep Ok.

## Names and History

**33. Should History's compare text use the shared naming rule (`naming::clean`)?** [NAMES-HISTORY-NORM]

   `core/src/history/helpers.rs:50-56` squeezes white space itself, then trims braces and lower-cases. The plan's claim is that moving the squeeze onto `naming::clean` gives the same string for every input, because the brace trim and lower-case stay in `norm`. The follow-up note said it "changes what History shows"; the plan says it does not. Page 02 S151 (one naming rule). For you: no visible change if the claim holds; a golden test records today's output first.

   - a) Move it, remove the file from `_OTHER_OWNERS` in `test_naming_rule.py`, and add `norm_keeps_its_result_after_the_move`.

     *Recommended: one naming rule with no exceptions, and the golden test proves nothing changed · Effort: 1-4 min (timings.md: Rust fixes without cargo, 2026-12-21).*

   - b) Leave it as is.

**34. Should the History file write "Unnamed device" for a blank device name?** [NAMES-HISTORY-UNNAMED]

   Today `app/src/device_history.rs:52-59` falls back to the driver name and then to "Unnamed device" (`or_unnamed`); before the naming fix a blank name was written as written. Page 02 S154 says only "the device's name (by the one naming rule, S151)". Screens already show "Unnamed device" (S151 step 7).

   - a) Yes: add to S154 "a blank name is written as Unnamed device".

     *Recommended: the same word on screen and in the file · Effort: 1-4 min (timings.md: Rust fixes without cargo, docs only).*

   - b) No: `or_unnamed` goes, with the second assert in `a_spaces_only_shown_name_falls_back_to_the_driver_then_unnamed`.

## Scroll bars

**35. Should the list's scroll bar stop taking a layout cell of its own?** [GF-1, SCROLL-DOUBLE-ROOM]

   Today `qml/JGListView.qml:19-27` puts its bar into a layout as a child, so inside a layout it is a layout item with its own cell. The three tests, now removed from `tst_scroll_room.qml` (kept in `git show 4a9d81e27^:test/qml/gremlin_style/tst_scroll_room.qml` lines 88-166), failed on the real tree: in a 300x200 column layout the list was 188 high instead of 200; in a row layout it was 271 wide instead of 288 (two bar widths of room, not one); in a one-column grid the room was never kept. Page 09 S195 says the bar must not cover the data. The fix changes the layout of three dialogs: InputConfiguration, DialogCalibration and OptionProfileAutoLoading. I could not confirm that this Qt has `Layout.ignore`.

   - a) Fix it now: put the three tests back as the failing proof, then stop the bar taking a cell (`Layout.ignore: true`, or the equivalent that works here). Check the three dialogs against the pictures.

     *Recommended: the bug is measured, not guessed · Effort: 3-8 min (timings.md: agent fix) plus a Qt test run and the picture compare on the PC.*

   - b) Keep today's layout and drop GF-1.

## Words

**36. Should the chip for an unplugged device read "Not connected"?** [D-GLOSSARY G-1]

   Today `qml/LiveLogTraceList.qml:222` shows "not plugged in" on the chip, `qml/help/tools.js` (now `tools_live_log.js`, line 1131 before the split) says "marked **not plugged in**", and `release-notes/DRAFT-next.md:91` says "a \"not plugged in\" chip". The glossary already approves **Not connected** for the card tag (row 69; "Unplugged" is in its Instead-of list). The sentence at `ui/src/trace_window/tree.rs:250` ("Not plugged in. Clear its checkboxes...") stays, because it is a sentence.

   - a) Change the chip to "Not connected"; Help and the release note follow. Add a banned-word case to `test_writing_guide_text.py`.

     *Recommended: the glossary already says so · Effort: 1-4 min (timings.md: Rust fixes without cargo, text and QML).*

   - b) Keep "not plugged in" on the chip and add it to the glossary as an allowed chip word.

**37. Should the word "click" go from tool tips and release notes where the glossary says select?** [D-GLOSSARY G-2]

   Today `qml/LiveLogTrace.qml:490` has the tool tip "Controls to trace (click to open, or drag)", `DRAFT-next.md:93` says "that opens on a click." and `:113` "Clicks now reach the right row", and `qml/DialogSaveDiagnostics.qml:97` says "The heading clicked; ...". The glossary allows "click" only in Help for a step on screen.

   - a) "(select to open, or drag)"; "that opens when you select it."; the other two in your words, which I will propose in one line each for you to approve. Add "click" as a banned word in QML `ToolTip.text`, `about:` and release notes.

     *Recommended: follows the select / clear rule you approved · Effort: 1-4 min (timings.md: Rust fixes without cargo, text and QML).*

   - b) Leave the words and allow "click" in these four places.

**38. What should the program call the window screenshots, the device images and the zip's report part in Help and the release notes?** [D-GLOSSARY G-7, G-8]

   Today `DRAFT-next.md:65` and `qml/help/getting_started.js:722` say "pictures" for device images (the glossary says **Device Image**), `getting_started.js:717` and `:723` say "picture of each open window" and "window pictures" (no glossary term), and `DRAFT-next.md:73` and `getting_started.js:693` use "Report" as a part name (the glossary retires "Report" for the zip). I did not check which zip part "Report" names.

   - a) "device images" for the first; "window screenshots" for the second; and "README" (the file's own name, README.txt) for the third if that is what the part is. Two glossary rows and four text edits.

     *Recommended: each word already exists in the program or the file names · Effort: 1-4 min (timings.md: Rust fixes without cargo, text only).*

   - b) You give the three names.

**39. Is "start the profile" an approved phrase?** [D-GLOSSARY G-10]

   The glossary row for the profile while Run is on (row 253) says "the profile is running" and "stop the profile", with Run and Stop only for buttons and states. "Start the profile" has no approved sentence, yet about 12 strings use it: `app/src/main_run.rs:414`, `ui/src/main_window/backend/run.rs:162`, `shell/bstats_calls.rs:70`, `diag_calls/latency.rs:21`, `test_mode/live.rs:353/423/467`, `qml/DialogLiveLog.qml:874`, `ProfileSettingsGeneral.qml:87`, `help/getting_started.js:226/252`, `help/tools.js:367`, `profile_calls.rs:114`. The soak tool's words avoid it until you answer.

   - a) Add "start the profile" to the glossary row as the approved verb phrase, with an allowance in `test_checkbox_words.py`.

     *Recommended: it reads naturally and pairs with "stop the profile" · Effort: 1-4 min (timings.md: Rust fixes without cargo, one docs line).*

   - b) Reword all 12 strings to "the profile must be running" or "Run". Effort: 3-8 min (timings.md: agent fix), across three owners.

**40. Does Help name the option "Device change behavior" correctly?** [D-GLOSSARY G-12]

   Help names the option **Device change behavior** and links `show:option/Device change behavior` at `qml/help/options_profile.js:65`, `home_devices.js:324` and `:427`, `getting_started.js:231` and `tools.js:1376`. No QML or Rust file has that label (nothing found by search), and `test_help_show_links.py` resolves show links from a table. Unproven: the label may live in a table, not a file.

   - a) Read the Options page in the running program; if the label differs, fix Help to match; if it is the same, add a glossary row.

     *Recommended: it settles a fact before any edit · Effort: 1-4 min (timings.md: read-only scout), needs the program running.*

   - b) Leave it.

**41. Which of the small wording nits should be fixed?** [D-GLOSSARY G-nits]

   Each needs a glossary row or a reword you choose: `shell/live_calls.rs:206` "always-execute"; `help/device_bindings_actions.js:826` "toggled off"; `diag_source/running.rs:197` "it is starting" (glossary: Running or Stopped); `log_files_window.rs:601` the heading "Log files ({}, {})"; Select All and Clear All buttons in six QML files against All and None; `DialogLiveLog.qml:205` "Log file settings"; `DialogHardwareHide.qml:95` and `:349` "HidHide Enabled"; `getting_started.js:701` "Save..." button row.

   - a) I propose one reworded line for each nit in a single list for you to approve before any edit.

     *Recommended: no word gets invented without your approval · Effort: 1-4 min (timings.md: read-only scout) to write the list.*

   - b) Leave them all.

**42. What should the Options title "Refresh axes when the profile starts" do for people who search "Run"?** [W-4]

   Today `native/crates/ui/src/backends/options_window/layout.rs:21` has the title "Refresh axes when the profile starts" (key `refresh-axis-on-activation`); the old title "Refresh axes when Run starts" no longer finds the row by label (`options_window.rs:279`), and `qml/ProfileSettingsGeneral.qml:84-88` now says "Starting the profile", so searching "Run" no longer finds the Startup Mode row. The key still works for `option.set` and `option.get` (not verified by the reader). The new title is 36 characters against 30; its width at the smallest Options size is unchecked.

   - a) Keep the new title and also accept the old words as search words (the row's explanation text keeps "Run"); check the row at the narrowest Options window at the picture compare.

     *Recommended: nothing breaks for someone who searches the old word · Effort: 3-8 min (timings.md: agent fix).*

   - b) Accept the new title as it is and record it in D-TOUR.

**43. How should the release note describe what Suggested does after an unclean last run?** [RN-1]

   Today `release-notes/DRAFT-next.md:57` says "unless the last run didn't end cleanly. Then the previous run's copies are selected too." "Run" there means a program session, next to the profile's Run, and the previous run's copies cannot be told apart, because logs rotate by size, so the sentence promises more than the program does. What the code does (tested in TC-6): after a crash Suggested also selects the older copies.

   - a) Reword it to what happens: "...unless the program didn't end cleanly last time. Then the older copies are selected too."

     *Recommended: it says only what the program does · Effort: 1-4 min (timings.md: Rust fixes without cargo, text only).*

   - b) Leave the sentence.

## Other

**44. Which profile does `support.bundle` write: always the open one, or the saved file when there are no unsaved changes?** [CA-5 (a)]

   Page 13 S93 rule 2 says the answer's `profile` says whether it is the open profile with unsaved changes or the saved file. The code (`bundle.rs:153`) writes only "open, with unsaved changes", and the call's help (`register.rs`) says "the open profile as it is now, unsaved changes included". The privacy sentence ("`privacy` is null when the check could not run") is already added.

   - a) Change S93 to say the profile is always the open profile as it is now.

     *Recommended: matches the code and the help · Effort: 1-4 min (timings.md: Rust fixes without cargo, docs only).*

   - b) Change the code to write the saved file or the open one, as S93 says. Effort: 3-8 min (timings.md: agent fix).

**45. May page 13 S139 gain one sentence saying which name a script should filter the doctor by?** [CA-6]

   Page 13 S139 (`doctor.run {area?}`) says nothing about the `check` display names ("Reachable modes", "Action targets", "Log When Not Responding", "Program file versions", "Last run"). The sentence would read: "`check` is the name the user reads; `area` is the stable id a script should filter on." The guard test `test_naming_rule.py::test_the_call_spec_says_which_name_a_script_filters_on` is written and stays red until the sentence is in.

   - a) Add the sentence.

     *Recommended: a spec change is the only way the guard can go green, and it states what is already true · Effort: 1-4 min (timings.md: Rust fixes without cargo, docs only).*

   - b) Leave S139 as it is and remove the guard.

**46. Should the `liveLog.trace.select` argument keep the name `checked`?** [CA-4]

   The about text now reads "True to select the control, false to clear it." The argument is `checked` (`qml/DialogLiveLog.qml:219`), while other select actions use `on` (`ignore`, `hidhide.device.setImage`) and `logFiles.group.select` uses `checked` too, so the names are already mixed. Renaming is an API change with no alias (unreleased).

   - a) Keep `checked`.

     *Recommended: the names are mixed already, and a rename would touch QML, tests, the MCP tool and the reference for no new meaning · Effort: 0 min.*

   - b) Rename it to `on`, with no alias. Effort: 3-8 min (timings.md: agent fix).

**47. Should the file reads behind `trace.controls` and `trace.set` be measured?** [CA-7, A-TRC-4 (b)]

   Today `app/src/trace_targets/tree.rs` `LastSeen::of` reads `device-history.log` and asks the Device Library on the thread that builds the list (`trace.controls` runs on the main thread). It is bounded and cached; a frame stall is unproven. The fix would change the answer (it arrives later or without `last_seen` first).

   - a) Measure first: a core test with a 50,000-line history file, report the time; no behavior change.

     *Recommended: nothing is changed on a guess · Effort: no timing data yet for measuring; rough guess 3-8 min (timings.md: agent fix); a fix would be large.*

   - b) Leave it.

**48. What should `screens.list` give for a screen Qt does not name?** [FT-SCREEN-NO-NAME]

   Today Qt's off-screen platform (every test copy) names its one screen "", so `screens.list` answers `name: ""` and `window.move {screen}` refuses it ("screen must be a screen's name"). On Windows Qt names each screen (`\\.\DISPLAY1`). The end-to-end test already checks the refusal on a test copy; not blocking.

   - a) Leave it: only test copies are affected.

     *Recommended: no real screen is unnamed · Effort: 0 min.*

   - b) Give an unnamed screen a stable name such as "screen 1". Effort: 3-8 min (timings.md: agent fix).

**49. Should Linux `cargo test` become a goal?** [LINUX-P3]

   About 50 tests fail on Linux only because they assume Windows: 36 in gremlin_core (script list, search index, error text, path text, case-insensitive files, one zip header byte), 4 in drivers, 2 in the Input Tester's arguments and 4 in the Elite Dangerous plugin's game folder. None is a PC bug. The checks that count are the PC run and `cargo xwin check` with the core tests under Wine.

   - a) No: record them as Windows assumptions and keep the PC run as the check.

     *Recommended: no change to the program and no test gated for a platform the program does not ship on · Effort: 0 min.*

   - b) Yes: gate each test with `#[cfg(windows)]`. Effort: no timing data yet; rough guess 10-16 min for about 50 tests (timings.md: Opus new shared owner, nearest kind).

**50. Should the 29 QML files that still compare names their own way move to the shared row lookup now?** [ROWLOOKUP-MOVE]

   Today `test/unit/test_row_lookup.py:56-88` (`NOT_MOVED_YET`) lists 29 files; about 25 are real row lookups in four families (Library pages, Options, device dialogs, main window and menus) and four are not row lookups and only need their compare reworded. Moving a file changes behavior only where two rows share a name: it then refuses (13 S124). Earlier you decided to fix growth places when a window is next changed.

   - a) Move one window per commit, when its window is next changed.

     *Recommended: each move is checked against the window's own picture, as with the growth places · Effort: 0 min now.*

   - b) Do all the families now, one agent each. Effort: no timing data yet; rough guess 15-35 min (nearest kind: window split, timings.md).
