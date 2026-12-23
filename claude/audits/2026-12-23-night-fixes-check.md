# Night fixes check on the installed build (NT-POST2, 2026-12-23 02:11 to 02:20)

What was tested: the build installed at `%LOCALAPPDATA%\Programs\Gremlin-Platforms` (gremlin_platforms.exe 2.0.7, built 2026-12-23T08:02:48Z, which is 02:02:48 local time; the lead installed it at 02:09). Every check ran on test copies of that installed exe. The user's own copy was only read. Nothing was fixed and nothing was committed.

It re-checks the six defects found by NT-POST the same night (`claude/audits/2026-12-22-night-functional-test.md` section 4 and minor finding 9; to-do 243-248).

Raw files (not in git) are in `E:\RustBuild\mem\night4\NT-POST2`:
- the helper `ntp2.py` (NT-POST's `ntp.py` with this run's folders);
- the checks script `hc.py`, with its results in `results-<check>.json`;
- the `program.ping` drills `ping_stall*.py` / `.json`;
- the pytest output `a1.txt` to `a4.txt`;
- the screenshots in `shots\`;
- the copy's call log `homes\b1\calls.jsonl`.

## 1. Summary

- (a) The end-to-end file `test/behaviour/test_future_calls.py`, pointed at the installed exe: **85 of 85 passed** (0 failed, 0 skipped). This includes the new tests for the fixes: the Condition false actions, the two-tap replay, the input stall heartbeat, the log flood, the privacy counts and the QML debug refusal.
- (b) **All six defects are fixed in the installed build**: to-do 243, 244, 245, 246, 247 and 248 (section 3).
- There is one new minor finding, which is older than the fixes: during an input-thread stall, `program.ping` does not keep to its `timeout_s`. It answers after the limit plus 5 s (section 4).
- The user's copy was untouched: pid 34260, 2.0.7, built 08:02:48Z, Run stopped, main window not shown (tray). Its committed private bytes were **61.7 MiB at 02:12:24** and **62.2 MiB at 02:18:47**. The real data folder fingerprint was unchanged at the stop.

## 2. (a) End-to-end file on the installed exe

`GREMLIN_BEHAVIOUR_PROGRAM=C:/Users/Stacie/AppData/Local/Programs/Gremlin-Platforms/gremlin_platforms.exe`, `--basetemp` under `E:\RustBuild\mem\night4\NT-POST2`.

The file was split into 4 pytest processes, as NT-POST did, so that at most 2 copies ran at a time. Each of the module fixtures `restarted`, `osc_echo` and `ready` starts its own copy beside the session copy.

| Part | Selection | Result | Time |
|---|---|---|---|
| a1 | everything except the 6 tests below | 79 passed, 6 deselected | 15.6 s |
| a2 | `restarted_copy`, `env_changes_compares`, `env_changes_refuses_a_start` | 3 passed | 1.8 s |
| a3 | `loopback_echo` (OSC diagnose send test) | 1 passed | 1.5 s |
| a4 | `qml_debug_start_now` (2 tests) | 2 passed | 1.3 s |

The tests that cover the fixes all passed:
- `test_a_condition_with_false_actions_ran_them_live_and_in_explain`
- `test_session_replay_of_two_taps_with_clock_steps_matches_every_time`
- `test_test_stall_on_the_input_thread_silences_its_heartbeat_in_real_time`
- `test_test_log_flood_writes_the_lines_and_refuses_too_many`
- `test_support_bundle_answers_privacy_counts_and_places_not_text`
- `test_qml_debug_start_in_a_test_copy_refuses_the_restart_form`

## 3. (b) The six fixes, checked by hand

Copy b1 was used for every check:
- off-screen;
- data from a copy of `E:\RustBuild\backup-2026-12-23-fixes\Gremlin Platforms`, with the behaviour seed's Test Stick and vJoy 1 modules added on top;
- one setting changed: `global/general/log-level` set to Warning, the program's default (`logs.rs` DEFAULT_LEVEL). The user's data has Info, and at Info the flood check would prove nothing.

`settings.get` confirmed Warning, and Log When Not Responding was on (from the user's data). The two profiles were copied from `test/behaviour/profiles` into the home.

| To-do | Defect (NT-POST) | Result now | Evidence |
|---|---|---|---|
| 244 | binding.explain and the Path line said a Condition with false actions "not run" | **Fixed** | Profile `condition_untimed.xml`, Run going, button 2 up. `binding.explain {device: "Test Stick", control: "button 1", value: 1}` answers binding 1 `ran: true, why: ran`, actions `["Condition (false actions)", "Map to vJoy"]`, outputs `["vJoy 1 button 2"]`. Explaining wrote nothing (`test.read_outputs` buttons `[]`). A real press then wrote `[2]`. With button 2 down: `["Condition (true actions)", "Map to vJoy"]`, outputs `["vJoy 1 button 1"]`. The Path lines (control and Path row ticked), press and release in both cases: "button 1 = 1 · claim free · mode Default · binding 1 (Default) ran · Condition (false actions), Map to vJoy · vJoy 1 button 2 · 0.00 ms", then "= 0 ... ran · Condition (false actions) ...", then "= 1 ... Condition (true actions), Map to vJoy · vJoy 1 button 1", then "= 0 ..." the same. No line says "not run". |
| 245 | session.replay: the expectation file written by one replay did not match the next replay | **Fixed** | Profile `avjoy_map_to_vjoy.xml`, Run going. The audit's recording: 2 taps of button 1 with `test.step_clock` 80 and 120. `test.reset` before each replay. Replay 1: `expect: written`, no difference. Replays 2, 3, 4 and 5: `expect: compared`, `difference: null`, `tolerance_ms: 10`. The raw output sequences still change from replay to replay (BaaaaaaaaB… on replays 1-2, BBBB on replays 3-5), as NT-POST saw. The compare now leaves out writes of an unchanged value, so these are no difference. The expectation file holds 4 lines (vJoy 1 button 5 on/off at t_ms 0, 1, 3, 5). A changed expectation (first line's value changed) still gives a difference at t_ms 0, so the compare still catches a real change. |
| 246 | In a test copy, the Debug menu's QML Debug Server item ended the copy | **Fixed** | Menu opened with `window.click` "Debug"; it lists Live Log Reader, Tracing, QML Debug Server, Save Window State (screenshot `01`). After the click on QML Debug Server, the copy (pid 27644) is still running and answers `hello`, and the Run keeps going. A message is shown (screenshot `02`): title "Error", text "The QML Debug Server menu item (it restarts the program) is refused in test mode; the test harness starts the program again itself." `qml.debug.status` is `on: false`. system.log after the marker has only "Clicked '323,96' ... by API" and no "Terminating Gremlin", "Restarting" or "Restart failed" line (0 in the whole file). After OK, `state` was normal. |
| 247 | test.log_flood wrote nothing to any log file | **Fixed** | At the default level (Warning), `test.log_flood {lines: 30000, seconds: 2}` answered `{written: 30000}` after 2.0 s. All 30,000 lines are in system.log (13,030) and system.log.1 (16,970). The log rolled over during the flood. The lines look like "2026-12-23 02:15:32    WARNING log flood line 16971 of 30000". No flood line went to any other file. |
| 248 | An input-thread stall was not reported by Log When Not Responding | **Fixed** | Run going, `threads.list` watchdog running, input running. `test.stall {thread: input, ms: 7000}` (it took 7.0 s). system.log after the marker: "Input thread call ...settle_input::{{closure}} took over 2.0 s" (02:16:07); "Input thread not responding for 6 s. Where every thread is:" with the thread list and the input thread's stack (02:16:10); "Input thread responding again after 7 s" (02:16:12). `program.ping`'s recent_stalls shows "Input thread stall began: no heartbeat for 6 s" and "stall ended after 7 s". `threads.list` input `silent_ms` now grows in real time. In a second drill (9 s) it read 2,075, 4,075, 6,075 and 8,075 at 2, 4, 6 and 8 s; NT-POST saw 0. |
| 243 | The privacy check counted "Version 2.2.2.0" as a network address | **Fixed** | Two marker lines were added with `log.mark`: "ok drivers · vJoy is healthy: Version 2.2.2.0." and "OSC peer at 192.168.1.23 port 8000". `support.bundle` then made a 50-file zip, and the privacy counts include network_address 2. Both places are the two 192.168.1.23 lines in logs/system.log (the marks were written twice, see the note below). None of the 3 lines with "Version 2.2.2.0" is counted. That includes the real one in README.txt line 36, "ok       drivers · vJoy is healthy: Version 2.2.2.0." (written by the doctor), and the two marks. Other counts: user name 0, computer name 0, email 0, serial 0, full path 61. |

Note: the marks were written twice because the first privacy run stopped on a mistake in my script, after the marks and before `support.bundle`. That makes 2 address lines and 2 marked version lines, not 1 of each. Every one of them was judged correctly.

## 4. New finding (minor, older than the fixes)

1. **During an input-thread stall, `program.ping` does not keep to its time limit: it answers after the limit plus about 5 s.** The help says `timeout_s` is "How long to wait for both threads together (default 2)". Measured on b1:

   | Stall | `timeout_s` | Sent at | Answered after | Answer |
   |---|---|---|---|---|
   | 14 s | 2.0 | 0.5 s | 7.0 s | input `answered: false, ms: 7002` |
   | 14 s | default (2) | 7.5 s | 6.5 s | `answered: false, ms: 6497` (cut short when the stall ended) |
   | 9 s | default (2) | 1.0 s | 7.0 s | `answered: false, ms: 7000` |
   | 9 s | 1.0 | 8.0 s | 1.0 s | `answered: true, ms: 998` (the stall ended within the limit) |

   The main thread answered at once in every case. Cause, read in code and not proven by a test:
   - `shell/diag_calls/threads.rs` `ping` calls `ProgramHealth::input_answers(left)`, which is `Engine::settle_input(limit)` (`test_mode/engine_pump.rs:382`).
   - `settle_input` first waits `call_wait(limit)` and then always calls `settle_keys()` (`test_mode/engine_parts.rs:599`).
   - `settle_keys` waits again: `input.call_wait(|| (), INPUT_WAIT)`, with `INPUT_WAIT` = 5 s (`test_mode.rs:109`).

   So a stalled input thread costs the limit plus 5 s, and the reported `ms` includes the extra 5 s.

   This is older than the fixes: NT-POST's 1,922 ms came from a 0.5 s ping sent about 6 s into an 8 s stall, so that ping was cut short when the stall ended. `crate::test_mode::Engine` is also the engine the real program uses, but normal mode was not checked. A script that uses `program.ping` to tell a stuck input thread from a dead program waits 7 s instead of 2.

## 5. Nits

2. The refusal message for the QML Debug Server item has the title "Error", and its text says "the test harness starts the program again itself". This copy was started by hand, so no harness would start it again. The refusal also writes no line to system.log; only the click line is there.
3. (Observation) The data copy opens with a message for the user's profile: "VKBSim NXT SEM THQ FSM.GA: 59 binding outputs not found. VKBsim Gladiator EVO R: 36." It comes from the user's own profile and devices, which are not plugged in for a test copy. It is not a defect of the fixes.

## 6. How it was run (safety)

- **Copies.** b1 was started by `E:\RustBuild\mem\night4\NT-POST2\ntp2.py` (NT-POST's `ntp.py` with this run's base folder and data source). It is built from `tools/test_copy.py`'s own parts: `check_home`, `copy_user_data` (repointed paths), `build_command` (`--test-home`) and `_clean_env`. The home is a marked test home under `E:\RustBuild\mem\night4\NT-POST2\homes`. The pytest copies were started by the behaviour harness (`test_copy.build_command`, with `RealDataGuard`).
- **Paths and real data.** After the start, `program.paths` was checked: every folder was inside the home or the install folder. The real data folder fingerprint (test_copy, leaving out logs, api and gremlin.lock) was the same at b1's stop as at its start, and each pytest copy's guard passed.
- **Screens.** Every copy was off-screen, so no window opened on any screen.
- **Load.** At most 2 copies at a time: b1 alone, and at most the session copy plus one module copy in pytest.
- **Processes.** Only my own pid was stopped: b1, pid 27644, through `program.exit`. No copy is left. At 02:18:47 only the user's copy (pid 34260) runs.
- **The user's copy** was read with gremlin-ctl only (state, program version and windows), and its memory was read by pid with `tools/memory_parts.measure`, which opens the process with query and read rights only. Readings are in `user-copy-read.txt`:

  | Time | Committed private | Private working set | Working set | Threads | Handles |
  |---|---|---|---|---|---|
  | 02:12:24 | 61.7 MiB | 13.9 MiB | 24.5 MiB | 30 | 815 |
  | 02:18:47 | 62.2 MiB | 15.9 MiB | 30.5 MiB | 29 | 812 |

  The peak working set was 229.7 MiB both times. The copy was in the tray, with the Run stopped.

## 7. Screenshots (`E:\RustBuild\mem\night4\NT-POST2\shots`)

01 Debug menu open (off-screen copy b1) · 02 after clicking QML Debug Server: the refusal message, copy still running.

Not done here: the audits README line for this file. The file is not committed, as the brief asked.
