# Night functional test of the installed build (NT-POST, 2026-12-22 23:31 to 2026-12-23 00:00)

What was tested: the build installed at `%LOCALAPPDATA%\Programs\Gremlin-Platforms` (gremlin_platforms.exe 2.0.7, built 2026-12-23T05:11:22Z, the same bytes as `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`). Every check ran on test copies of that installed exe. The user's own copy was only read. Nothing was fixed, nothing was committed.

Raw files (not in git): `E:\RustBuild\mem\night\NT-POST` (helper `ntp.py`, homes under `homes\`, screenshots under `shots\`, pytest output `a1.txt` to `a4.txt`, call logs `homes\<copy>\calls.jsonl`).

## 1. Summary

- (a) The end-to-end file `test/behaviour/test_future_calls.py`, pointed at the installed exe: **82 of 82 passed** (0 failed, 0 skipped).
- (b) Hands-on, through the control API, screenshots and window clicks: most features worked as described. **Five defects** were found: 1, 2, 3, 4 and 5 in section 4. There are also minor findings and observations.
- The tray memory of a fresh test copy of the installed exe was **64.9 and 65.9 MiB** committed private bytes after 60 s in the tray (n=2). NEW-BUILD.md measured 64.6 MiB on the deploy build, and the old default was 105.8 MiB.
- The smaller script stacks (01 S247) and the segment heap are in the installed build, so to-do 237's reason ("not in the installed build") no longer holds.
- The user's copy was untouched. It was read at 23:32 and again at 23:58: pid 15396, 2.0.7, built 05:11:22Z, Run stopped, main window not shown (tray). The real data folder fingerprint was unchanged at every stop (11 stops).

## 2. (a) End-to-end file on the installed exe

`GREMLIN_BEHAVIOUR_PROGRAM=C:/Users/Stacie/AppData/Local/Programs/Gremlin-Platforms/gremlin_platforms.exe`, `--basetemp` under `E:\RustBuild\mem\night\NT-POST`.

The module fixtures `restarted`, `osc_echo` and `ready` each start their own copy and stay alive until the module ends. To keep at most 2 copies running, the file was run in 4 pytest processes:

| Part | Selection | Result | Time |
|---|---|---|---|
| a1 | everything except the 6 tests below | 76 passed, 6 deselected | 12.7 s |
| a2 | `restarted_copy`, `env_changes_compares`, `env_changes_refuses_a_start` | 3 passed | 1.8 s |
| a3 | `loopback_echo` (OSC diagnose send test) | 1 passed | 1.5 s |
| a4 | `qml_debug_start_now` (2 tests) | 2 passed | 1.3 s |

## 3. (b) Hands-on, feature by feature

The copies used:
- b1: off-screen, with a copy of the user's data from `E:\RustBuild\backup-2026-12-22-night\Gremlin Platforms`. It was restarted 4 times on the same home.
- b2: off-screen, with the behaviour seed (Test Stick and vJoy 1 modules).
- b3: off-screen, with the seed and `--qml-debug-ready`.
- s1, t1 and t2: on-screen, with the data copy. s1 was on "CF15T (1)" (DISPLAY5); t1 and t2 were on "CF15T (2)" (DISPLAY6).
- The Input Tester ran in its own test home.

| Feature | Result | Evidence |
|---|---|---|
| Trace tab: the 7 new rows (API, Redraws, Path, User actions, System, Plugin activity, Files) | **Worked**. Plugin activity was not exercised | Screenshot `04`: the rows are shown, unticked, after Qt categories; Response Times shows the 2 new parts (Calls per window open, Startup). Ticking by clicking: `trace.status` showed all 7 true (screenshot `05`). Lines seen: API (`{"kind":"call",...}`), FRAMES ("2 frames · longest 4.3 ms · pages built 0 · torn down 0"), USER ("button liveLog.trace.tick \"Tick a control\"", "button options.showSection \"Show Section\""), SYSTEM ("PC going to sleep", "PC woke up", "display TEST-SCREEN-9 changed: 1920x1080 at 100 % -> 1920x1080 at 125 %"), FILE ("profiles\test profile Gremlin Platforms.xml · 257,039 bytes · pid 34884 · test mode · ok"). PATH lines came on b2 (row below). The Trace tab showed the lines (screenshot `08`). After unticking by clicking: all 7 false, and 0 new lines on any of the 7 points, with power events, a profile save, clicks and a resize made after a marker. Plugin activity: the only plugin (Elite) is off in the data copy ("dll changed since you enabled"), and it was left off because it reads and writes the game's own files outside the test home. |
| Save Diagnostics window: parts, file list, privacy check | **Worked** | Screenshots `10` and `11`. There are 10 parts with sizes; Windows errors is off by default ("about 20 KB"). "Files in the zip (49)". "Privacy check: 65 lines may hold private details", with counts (user name 0, computer name 0, email 0, network address 1, serial 0, full path 66), places and the hint. The window is scrollable when it is taller than the screen (off-screen screen 800 px). |
| Save Diagnostics: Windows errors part | **Worked** | After ticking it, the list became 50 files. Saved through the window's Save… with `test.answer_dialog` into the home's diagnostics folder: the zip has `windows-errors.txt` (12,860 bytes, "Windows errors: 62 entries from the last 7 days (times are UTC)"). The API zip (`support.bundle`) has 49 files and no Windows errors part, because that call has no part argument. Neither zip contains the Windows user name or the computer name (0 hits in either zip). |
| `support.bundle` privacy answer | **Worked** | `privacy.counts` and `places` (kind, file, line) match the window. The text is never included. |
| `doctor.run` | **Worked** | 24 checks: 19 ok, 3 warning, 2 problem. Real ones: "Port 8001 is in use by gremlin_platforms.exe" (the user's copy holds it), the other running copies, and the profile's Health findings. `area` gives that area only. An unknown area is refused and the error lists the 13 areas. |
| `crash.list` and the previous-run record | **Worked** | After `program.dump`, `on_request` lists the dump. After `test.panic`: `crash_log` and `panics` show "Panic on Gremlin-Platforms: test-panic at crates\app\src\test_mode\drill_calls.rs:98:12". Clean exit: `previous_exit` is `{clean: true, last_start: null}` (last_start is only filled for an unclean exit, previous_run.rs `unclean`). After killing my own copy (pid 36284): `{clean: false, last_start: "2026-12-22T23:47:40", dump: null, crash_line: null}`, and doctor previous-run is a warning naming that start. |
| `env.changes` | **Worked** | With 1 start: not_ready "Fewer than two starts are recorded (1)". After restarts: `{a, b, differences: [], same: 24}`. `a: 5` is not_found and says how many starts are recorded. |
| `env.events` | **Worked** | 3 entries (Windows Update, Windows Error Reporting, Crash dump file) since 7 days back, `capped: true`, 95 ms. |
| `devices.history` | **Worked**, with an observation | `test.plug` then `test.unplug` 1.5 s apart: "arrived" and "removed" lines for "NT Pad Two"; `file_bytes` grew from 363 to 709. A plug and unplug about 0.3-0.5 s apart, each answered `settled: true, listed: true/false`, left no line at all (observation 6). |
| `screens.list` | **Worked** | 4 screens with Qt's names: "LG ULTRAGEAR+" (primary, scale 1.5), "CF15T (1)", "CF15T (2)", "LG TV SSCR2". Each screen lists its windows. x and y are physical; width and height are Qt's logical size (1536x816 for a 1920x1080 screen at 125 %), as Qt gives them. |
| `--test-screen` with Qt's name | **Worked** | `--test-screen "CF15T (1)"` logged "Test mode: windows open on the screen CF15T (1)". The main window and Options opened on DISPLAY5. Gap FT-SCREEN-NO-NAME (to-do 241) is only about DISPLAYn names. |
| `window.move` | **Worked** | `screen: "CF15T (2)"` moved the main window to DISPLAY6 (rect 139,2157 to 1782,3154). `x: 3300, y: 2250` gave y 2216, which keeps the window on the screen. Both forms together, or neither, is bad_args. An unknown window is not_found. |
| `window.state` | **Worked** | maximized, then normal, then minimized (to the tray, because Minimize to tray is on in the copy), then normal. `hidden` on the main window is refused ("nothing would be left on screen to bring it back. Use tray.set ..."). |
| `tray.set` and `tray.state` | **Worked** | `in`: trayed true and no visible window; `in` a second time: still trayed; `out`: shown again on DISPLAY5. A bad state is bad_args. `test.read_tray` gave `menu: []` (observation 7). |
| Open ids | **Worked** | `commands.open_ids` has 9 ids. `window.open` worked for page.home, page.osc, page.logicalDevice, page.xboxOutputView, page.deviceBindings (with `args.device`; without it: bad_args "needs args.device") and editor.sensitivity (it opened "Sensitivity — Test Stick"). An unknown id is not_found and names both lists. `command.run` on page.osc and on editor.sensitivity is not_found "No command called ...". page.keyboard: see nit 11. |
| `program.stacks` | **Worked** | 28 threads, 14 named, build_id 1467259F…, 333 ms. During a 4 s window stall it answered in 0.11 s, with the main thread in `WaitOnAddress`. The how_to_name note was checked: see minor finding 8. |
| `program.dump` | **Worked** | Without confirm it is refused, with the reason. With confirm: an 850,215-byte .dmp in the diagnostics folder, plus the note "never added to Save Diagnostics". `tools/resolve_freeze.py` reads it: 29 threads, handles by type, and no exception ("a requested dump"). |
| `perf.cpu` | **Worked** | `seconds: 2` answered in 2.05 s with the busiest thread first (Control API connection 1.6 %, main 0.8 %). It also answered during a window stall. |
| `threads.list` v2 | **Worked** | Every thread has os_id and cpu_s. There are 5 timers (runs, overruns), `input_queue {depth 0, highest 1}`, and `ended` holds the last 20, including "test-panic: panicked" after the drill (observation 15). |
| `log.since` search | **Worked** | `pattern` with `context: 1` returns lines newest first, with before and after. `which`, `since`, `searched` and `capped` are there. A bad regular expression is bad_args with the parser's message. |
| `bindings.stats` | **Worked** | A read before start says "not counting". After start, 3 taps of button 1 count as 6 runs (each press and each release is one run), 1 tap of button 3 as 2 runs, button 2 is in never_ran, and devices heard 8, dropped 0. Stop keeps the counts. Two forms at once is bad_args. |
| `binding.explain` on a false condition | **Failed** (defect 1) | Section 4. |
| Path row (PATH lines) | **Worked, but the content is wrong for a Condition** (defect 1) | It needs the control ticked too, as the Trace tab says. With it ticked: "Test Stick · button 1 = 1 · claim free · mode Default · binding 1 (Default) not run: condition false (Condition: Test Stick Button 2) · 0.00 ms". After untick: 0 new lines. |
| `session.record` | **Worked** | start gives path and ends_at; stop gives 12 entries. The header line is `{"format":"gremlin-session-1", ..., "note":"This file holds what was pressed and which calls were made."}`; kinds are header, input and call. |
| `session.replay`, test mode, expectation file | **Partly**: written works, compare is not repeatable (defect 2) | Section 4. |
| `session.replay`, background form with status | **Status form worked; the background replay could not be tested here** | `{status: true}` gives `{running: false, path: null, ...}`, `wait.until` on it is met after 1 poll, and `status` with `path` is bad_args. The background replay itself runs only outside test mode (confirm + a Run, input.simulate). A test copy is always in test mode, and the user's copy may not be driven, so it was not run. |
| `qml.debug.start` | **Worked** | In a test copy: the restart form is refused; `now` without `--qml-debug-ready` is refused (nit 12). In b3 with `--qml-debug-ready`: `now` without confirm is refused; `now` + confirm gives on, all services, 127.0.0.1:59213 (netstat: LISTENING, pid 3568), the log line "QML debug server on: ... asked by control API (qml.debug.start now)", and the main window's status bar says "QML debug server on" in gold (screenshot `20`). |
| Debug menu, QML Debug Server item | **Shown; clicking it in a test copy ends the copy** (defect 3) | Screenshot `14`: Debug menu = Live Log Reader, Tracing, QML Debug Server, Save Window State. Click result: section 4. |
| GDI text setting (01 S246) | **Worked** | The on-screen copy's system.log says "Drawing text with Windows GDI: Options › Interface › Draw text with Windows GDI (uses less memory) is on (Qt platform windows:fontengine=gdi)". The off-screen copy says "... not used: the program runs off-screen". The switch was clicked off in Options › Interface (`option.get` false). After a restart the log had no GDI line, only "Qt platform: windows" (DirectWrite). It was clicked on again, and after a restart the line was back. Screenshots `16` (GDI) and `18` (DirectWrite) are pixel-identical except the switch (diff box 1141,508 to 1197,534), as expected for Qt Quick text. `program.restart` is refused in test mode, so each "restart" was a stop and start on the same home. |
| Smaller script stacks (01 S247) | **Worked** | The on-screen copy's process environment (read from its PEB) has `QV4_JS_MAX_STACK_SIZE=1048576` and `QV4_GC_MAX_STACK_SIZE=524288`. Its default heap is the segment heap (signature 0xDDEEDDEE). |
| Fire drills | **Worked, except two** (defects 4 and 5) | `test.stall window 7500` wrote "Not responding for 5 s. Where every thread is:" and "Responding again after 8 s" to system.log (Log When Not Responding on). A 3-4 s stall is under the 5 s threshold, so nothing is written, as designed. `hello` answered in 0.0 s during a stall. `test.panic`: the thread is listed as panicked, plus the crash.log line. `test.power_event` and `test.display` gave SYSTEM lines. Bad thread, too many lines and bad scale are all bad_args. `test.log_flood`: defect 4. `test.stall input`: defect 5. |
| Input Tester tools and the QML debug sign | **Worked** | The installed `Gremlin Input Tester.exe --qml-debug --qml-census --memory-lines --test-home <home>`, started minimized and moved to DISPLAY6. Screenshot `19`: "QML debug server on" in gold at the bottom right. tester.log has "⚠ QML debug server on: services all, 127.0.0.1:56507" (netstat: LISTENING, pid 31360), the MEMORY lines at open ("private 63.8 MiB ...", "690 items · 334 texts ...") and at close ("private 184.7 MiB (+120.9) ..."), and the census ("QML objects · after closing ...: QQuickText (tester/InputTester.qml) 265 alive · 265 made · 0 ended", 20 lines). |
| Tray memory, fresh test copy of the installed exe, 60 s in the tray | **Worked**: 64.9 and 65.9 MiB | t1 and t2: fresh data copy, on DISPLAY6, 30 s shown (303.7 and 304.9 MiB private), then `tray.set in`, then 60 s. Committed private bytes 64.9 / 65.9 MiB, private working set 13.8 / 14.0 MiB, 21 threads, 498-499 handles, no visible window. This matches NEW-BUILD.md (fresh 64.6, range 64.4-64.8; old default 105.8). The user's copy showed 62.4 MB private at 23:31 (Get-Process, read only). |

## 4. Defects (most severe first)

1. **binding.explain and the Path line say a Condition's false branch did not run, but it runs and writes output.** Profile `condition_untimed.xml` (b2): button 1 has a Condition on button 2, with a false branch that maps to vJoy 1 button 2.
   - With button 2 up, a real press of button 1 writes vJoy 1 button 2 (`test.read_outputs` buttons `[2]`).
   - For that same state, `binding.explain {device: "Test Stick", control: "button 1", value: 1}` answers `ran: false, why: {kind: "condition_false", condition: "Condition: Test Stick Button 2"}`, `actions: []`, `outputs: []`.
   - The PATH line says "binding 1 (Default) not run: condition false (...)".
   - With button 2 down (true branch), explain gives `ran: true, actions: ["Condition"], outputs: []`. The Map to vJoy inside the branch and its output are not listed. No case lists any output.
   - The release lines say "ran · Condition" while the press line says "not run".
   - The behaviour test only checks a plain Map to vJoy binding, so it passes.
2. **session.replay: an expectation file written by one replay does not match the next replay of the same recording.** On b2, with `avjoy_map_to_vjoy.xml`, the Run was started and a recording was made of 2 taps of button 1 with `test.step_clock 80/120`. Each replay was preceded by `test.reset`. Output sequences (B = button write, a = axis 2 = 0.0 write):
   - During the recording: BaaaaaaaaBaaaaaaaaaaaaBaaaaaaaaBaaaaaaaaaaaa.
   - Replay 1 (`expect` written): the same sequence.
   - Replay 2: difference at t_ms 3. Outputs BaaaaaaaaBaaaaaaaaaaaaBaB.
   - Replays 3 and 4: difference at t_ms 1. Outputs BBBB.

   The axis-2 writes fade out over time after the Run start. The replay depends on that program state, so an unchanged recording reports a difference. The first try showed the same thing: the expectation file held 40 axis lines, and 5 more replays all differed at t_ms 1. The behaviour test makes one press and one release with a single step, so it does not see this.
3. **In a test copy, the Debug menu's QML Debug Server item ends the copy.** b1's system.log shows "Clicked '302,96' ... by API", then "Terminating Gremlin", then "Restarting: ...gremlin_platforms.exe ['--test-home', '...\homes\b1', '--qml-debug', '--asked-by=Debug menu (QML Debug Server)']", then "ERROR Restart failed: real ports are off (not the real program, or a test)". The process was gone and no new copy started.
   - `qml.debug.start` refuses the same restart form in test mode before doing anything; the menu item does not.
   - The order "terminate, then try to start the new copy" also means a failed restart leaves no program running.
   - The restart command did carry `--test-home`, so it was safe.
   - The item was not clicked in the user's copy (not allowed), so the real restart path was not checked.
4. **`test.log_flood` writes nothing to any file.** `{lines: 30000, seconds: 2}` answered `{"written": 30000}` after 2.0 s, but 0 lines "log flood line ..." are in any file of the home (all logs, logs.txt and program-output.txt checked).
   - Cause, read in code: `drill_calls.rs:130` logs at target "test", level Info. `logs.rs:91-97` (`by_target`) and `logs.rs:126-129` (`enabled`) pass only the system, user and event targets, or Warn and above.
   - So the drill never loads the log writer, which S144 says it should prove.
5. **An input-thread stall is not reported by Log When Not Responding (test copy).** On b2, with the Run going and Log When Not Responding on (`threads.list`: watchdog running, input running), `test.stall input` for 7 s and for 9 s wrote no "Input thread not responding" line.
   - During the stall, `program.ping` said input `answered: false, ms: 1922`, but `silent_ms: 0`. `threads.list` input `silent_ms` stayed 0 at about 1, 3 and 6 s.
   - Only the separate slow-call warning came: "Input thread call ...engine_pump...::deliver::{{closure}} took over 5.0 s".
   - The window-thread stall is reported correctly.
   - This is the test-mode input engine (`test_mode/engine_parts.rs` heartbeat). The real program's input thread was not checked.

## 5. Minor findings and nits

6. (Observation, plausible) A fake device plugged and unplugged about 0.3-0.5 s apart gets no device-history line. Each call answered `settled: true` with `listed: true`, then `listed: false`. The behaviour test's note says the list update waits 0.2 s per burst and needs `devices.rescan`. A stick that drops out for half a second is the case device history is for.
7. (Observation) In the on-screen copy, `test.read_tray` gives `menu: []` while the tray icon is shown. It is not checked whether the tray menu is really empty or just not read.
8. (Minor) program.stacks `how_to_name` says "Save this answer to a file and run: python tools/resolve_freeze.py <that file> ...". With gremlin-ctl's text output this names 76 of 76 program frames, using the deploy's matching gremlin_app.pdb. With the raw JSON answer (`--json`, or any client's JSON) it names 0, because `FRAME` in resolve_freeze.py needs the frame at the end of the line and JSON puts `",` after it. The names are Rust v0-mangled (for example `RNvCsemUTwTozsvm_11gremlin_app4main+0x1c46`).
9. (Minor; to-do 243, now verified) The privacy check counts README.txt line 40 "ok drivers · vJoy is healthy: Version 2.2.2.0." as a network address. It is the only network address in both zips.
10. (Nit) Every click in the Options section list writes the USER line `button options.showSection "Show Section"`; General and Interface give the same line, so it does not say which section. The contract's example has `tab "Interface"`.
11. (Nit) `window.open page.keyboard` in the user's data copy answers not_ready "'page.keyboard' isn't showing; it can't be shown now". The cause is the hidden Home card (`display/status/hidden-slugs` = "keyboard"), and the message does not say so. It opens in a fresh copy.
12. (Nit) Doctor drivers "Windows waits for a restart" answers result ok with the detail "Whether Windows waits for a restart could not be read.", so an unknown is shown as ok.
13. (Nit) In a test copy started without `--qml-debug-ready`, the two qml.debug.start refusals point at each other. The restart form says "(now: true is allowed)"; the now form says "without it, use the restart form", which test mode refuses.
14. (Nit) The on-screen test copy (Qt platform windows) writes "HidHide start skipped (off-screen)".

## 6. Observations (not defects)

15. `threads.list.ended` (last 20) is mostly "HidHide watch" entries: that thread starts and ends every 5 s, so other ended threads drop out of the list quickly.
16. The Live Log Reader draws 2-3 frames a second while idle on the Trace tab (its "1:14 running" clock), shown as one FRAMES line a second while Redraws is ticked.
17. qt.log/stderr: "QObject::connect: the SLOT() macro is used with a non-slot function: SensitivityWindowModel::refresh()" (and `onPaneChanged()`): "In Qt7 the SLOT() macro will work only for methods marked as slots". It is not checked whether this is new.
18. For future test runs: the copied configuration keeps the diagnostics save folder `E:\Users\<user>\Desktop`, which is outside the real data folder, so `copy_user_data` does not repoint it and `program.paths` does not list it. A Save… in a test copy would offer the user's Desktop. Here the dialog was answered with `test.answer_dialog` inside the home. The copied profile list also names profiles in `C:\Users\<user>\AppData\Local\Temp\...`, and the program refuses them in test mode ("outside the test home and is not used").

## 7. How it was run (safety)

- **Copies.** Each copy was started by `E:\RustBuild\mem\night\NT-POST\ntp.py`, built from `tools/test_copy.py`'s own parts: `check_home`, `copy_user_data` (repointed paths), `build_command` (`--test-home`, `--test-screen`) and `_clean_env`. test_copy's own `start()` was not used because a copy had to outlive one Python process. Homes were marked test homes under `E:\RustBuild\mem\night\NT-POST\homes`.
- **Paths and real data.** After every start, `program.paths` was checked: every folder was inside the home or the install folder (no refusal). The real data folder fingerprint (test_copy, leaving out logs, api and gremlin.lock) was taken at every start and compared at every stop: unchanged at all 11 stops.
- **Screens.** On-screen copies ran only on DISPLAY5 or DISPLAY6, with a guard process moving any shown window off DISPLAY1 or DISPLAY2: 0 moves in every run. Hidden Qt helper windows (not shown) sat at DISPLAY1 coordinates. The Input Tester was started minimized and moved to DISPLAY6 (NT-PICS's method).
- **Load.** At most 2 copies at a time (part (a) was split for this). Free RAM was 37 GB at the start.
- **Processes.** Only my own pids were stopped: one deliberate kill of pid 36284 (the unclean-exit drill), and b1 ended itself through defect 3. No copy, guard or tester is left. At 23:58 only the user's copy (pid 15396) runs.
- **The user's copy** was only read with gremlin-ctl state, program version and windows (files `user-copy-read.txt`, `user-copy-read-end.txt`).

## 8. Screenshots (`E:\RustBuild\mem\night\NT-POST\shots`)

01 Live Log Reader · 02-03 Trace tab · 04 new rows unticked · 05 ticked · 08 Trace lines · 09 after untick · 06-07 Options (off-screen) · 10-12 Save Diagnostics · 13 open id pages · 14 Debug menu · 16 Options Interface on-screen, GDI · 17 GDI switched off · 18 DirectWrite · 19 Input Tester QML debug sign · 20 main window "QML debug server on".
