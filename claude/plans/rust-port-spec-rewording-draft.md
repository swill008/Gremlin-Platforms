# Rust port, J3 gate: draft spec rewording (01 S100, S98a, S182)

Written 2026-12-12 by DOCS-J3. DRAFT ONLY: the spec pages are not edited. Change control (`.claude/CLAUDE.md`): a change to
a spec statement needs the user's approval first, then the page is updated, then the code. The user approved rewording these
three statements at J3 in principle (decisions D-RUST-J-CRASH, D-RUST-J-PYSPEC, `claude/plans/rust-port-stage-j.md`
"Decisions" 2 and 3, all option a, 2026-12-12); the exact words below are not approved yet.

Source: `claude/program-map/01-app-shell.md` lines 502 (S182), 511 (S98a), 513 (S100). Page 01 line 902 already records the
decisions. The "current text" is copied as it stands (tags kept, so the diff is readable).

## S100: crash file

Current text (line 513):

> - S100 A hard crash in native code should write every thread's stack to crash.log in the logs folder, appending so an earlier crash is kept. [user decision: crash.log in the logs folder] [test: test_error_report.py::test_the_crash_log_is_turned_on_in_the_logs_folder]

Proposed wording:

> - S100 A hard crash in native code (Qt, a driver, a Windows call) should write a minidump file `crash-<time>.dmp` in the logs folder and one line in crash.log that names it, appending to crash.log so an earlier crash is kept. The dump holds every thread's stack; the build's debug symbols (`.pdb` files, kept by the continuous integration (CI) run, never installed) are what a developer reads it with. A Rust panic is not a hard crash: it is logged to system.log by the panic hook. [user decision: crash.log in the logs folder; changed at J3, D-RUST-J-CRASH, user 2026-12-12] [test: `crash_dump` tests in `native/crates/os_win/src/crash_dump/tests.rs`, named by the J3 batch] (was: Python's faulthandler wrote every thread's stack as text to crash.log)

Why:

- Python's `faulthandler` no longer exists once Python is not the program. `native/crates/os_win/src/crash_dump.rs` (its header names D-RUST-J-CRASH and S100) already writes `crash-<time>.dmp` through `SetUnhandledExceptionFilter` and one `crash.log` line, appending, and allocates no Rust heap inside the filter (a test counts allocations).
- The old words promised "every thread's stack to crash.log". A minidump holds every thread's stack, but not as text in `crash.log`: the statement must say where the stacks are now.
- Open points for the user (unverified here): (1) whether a user who has no debugger gets enough from the dump; the stage J plan said the text option b was rough 30 to 60 minutes and riskier inside a crashing process. (2) The file name pattern `crash-<time>.dmp`: the exact time format is in `crash_dump.rs`, the statement should not copy it unless the user wants it pinned. (3) Whether old dumps are cleaned up (no rule exists today; the logs folder's size rules are another statement). (4) The test tag: the Python test named in the current text goes at J3 with `test_error_report.py`'s hybrid parts; the Rust test in `crash_dump/tests.rs` is the new reference, but the exact test names should be checked by the J3 batch before the tag is written.

## S98a: errors in window code and QML warnings

Current text (line 511):

> - S98a Errors in Python code run by windows (slots, and property getters that QML reads) and QML warnings should reach system.log and qt.log in the installed (windowed) program, not only a console. [added 2026-12-06, user: "add the features into the program for tracing"; contract `claude/plans/curve-smooth-and-tracing-contract.md`, D-05-SMOOTH-CURVE] [test: test_error_capture.py::test_a_qml_type_error_reaches_qt_log] [test: test_error_capture.py::test_qml_reports_errors_from_python_it_called_in_qt_log] [test: test_error_capture.py::test_python_errors_reach_both_logs]

Proposed wording:

> - S98a Errors in the code that backs the windows (a failed call from QML into the program, a panic in a window's code) and QML's own warnings should reach system.log and qt.log in the installed (windowed) program, not only a console: Qt's messages, including QML warnings and binding errors, go to qt.log (S101); a panic in window code is logged to system.log by the panic hook. [added 2026-12-06, user: "add the features into the program for tracing"; contract `claude/plans/curve-smooth-and-tracing-contract.md`, D-05-SMOOTH-CURVE; reworded at J3, D-RUST-J-PYSPEC, user 2026-12-12] [test: shell tests for the Qt log in `native/crates/app/src/shell/qt_log.rs` and `shell/tests.rs`, and the control API window check, named by the J3 batch] (was: errors in Python code run by windows)

Why:

- "Python code run by windows (slots, and property getters)" names Python internals. In the Rust program the window's code is Rust models (cxx-qt objects) and QML. The stage J plan's own text (section 8, question 3a): "errors in window code and QML warnings reach system.log and qt.log". The proposal keeps that and adds what is checkable in the code today.
- Checked in the code: `native/crates/app/src/shell/qt_log.rs` implements S101 and cites S98a: Qt's messages and the C library's error stream go to `qt.log` through the error-stream pipe, with the marker line "qt.log: capturing Qt messages". `native/crates/ui_shim/src/app.cpp` installs Qt's message handler (`qInstallMessageHandler`).
- Not verified (the user or a J3 test should confirm before the words are final): that a QML warning reaches `system.log` as well as `qt.log` (the Python version wrote both, the test names say "reach_both_logs"); the Rust code read for this draft shows `qt.log` only. If the Rust program writes QML warnings to qt.log only, the statement should say "qt.log" for QML warnings and "system.log" for window-code errors, as drafted; if it writes both, say "both". Also unverified: what a Rust model does when a slot panics inside a Qt call (the panic hook logs it; whether the process continues is not read here).
- Script errors stay as today (they are not window code): the stage J plan says so.

## S182: threads hand over often

Current text (line 502):

> - **S182** **Threads hand over often.** Before the input thread starts, the program sets Python's thread switch interval to 0.5 ms (default 5 ms), so the input thread is not kept waiting while the window runs Python: measured no CPU cost, worst input wait under a busy window 53 ms to 1.8 ms, the window's own Python about 7% slower only while both are busy. [2026-11-19, lead's decision under the user's approval "you are approved to make decisions otherwise"; claude/plans/fix-plans/switch-interval.md, queue-wait-after-freeze.md] [test: test_switch_interval.py] [kept 2026-11-20, user: "3 a": kept once the OSC trace test failure with it on is explained]

Proposed wording:

> - **S182** **The input thread never waits on the window.** The window's code and the input thread are separate Rust threads that share no lock the other holds across a wait, so a busy window does not delay an input. Scripts are the only code that takes Python's global interpreter lock (GIL); the program takes it only on the input thread, only for a scripted input, and holds no other lock while it does. [2026-11-19, lead's decision under the user's approval; claude/plans/fix-plans/switch-interval.md, queue-wait-after-freeze.md; kept 2026-11-20, user: "3 a"; reworded at J3, D-RUST-J-PYSPEC, user 2026-12-12] [test: the input-thread-blocked tests of S181 (`test_input_thread_ui_blocked.py`'s successors on the Rust program), and `native/crates/scripting` GIL tests, named by the J3 batch] (was: the program set Python's thread switch interval to 0.5 ms)

Why:

- Python's switch interval (`sys.setswitchinterval`) is a Python-interpreter setting for the case "the window runs Python while the input thread waits". In the Rust program the window does not run Python at all, so the setting has nothing to tune; keeping the old words would describe code that no longer exists (and `test_switch_interval.py` goes with the hybrid).
- The goal behind S182 (an input never waits for the window; measured worst wait 1.8 ms) is what S181 ("Controls keep working while the window is busy or not responding") already states for the whole program. The proposal keeps the goal and states the rule that now delivers it, as in the stage J plan: "the input thread never waits on the window's code; scripts take the GIL only for scripted inputs".
- Checked in the code: `native/crates/scripting/src/lib.rs` header says it is the only crate that takes the GIL, only inside `ScriptHost`, and that a waiting thread holds no GIL.
- Option b of the stage J plan (question 3b) was: drop S182 and keep S98a for script errors only. Under the user's 2026-11-20 "3 a" the statement was deliberately kept, so dropping it is a user decision; the draft keeps it.
- Open points: (1) the "measured" numbers (53 ms to 1.8 ms, 7%) are Python-program measurements and do not carry over; the proposal leaves them out, but no Rust measurement of the same case exists in the repository (`claude/timings.md` and `tools/latency_report.py` were not read for this draft). If the user wants the numbers kept, a Rust measurement is needed first. (2) "share no lock the other holds across a wait" is what the plan's threading rule says (J0 contract, "no Rust lock is held across a Python call"); no test is named for it here. (3) The overlap with S181 means S182 could instead be merged into S181: that is the user's call (a spec restructure).

## What else the DOC pass should re-read (not drafted here)

- 01 line 39 (`gremlin/qt_log.py` description) and line 128 (test list) name S98a, S101 and Python files: they go with the Python sources (the program map's file lists drop deleted files, stage J plan section 5).
- 01 S101 text ("moves to qt.log.1 at start once over 1 MB ...") is program-level and matches `shell/qt_log.rs` (MAX_BYTES, CAP_BYTES, MARKER): no rewording expected; only its test tags change.
- Other statements that name Python internals are for the DOC agent's list (stage J plan question 3: "and any others the DOC agent finds"); this draft does not search the other 15 pages.
- Section 12 of page 01 gets one decision line per reworded statement, using the approved text.
