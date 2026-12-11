# Gap audit 2026-12-11: page 12 (Screen Saver Mode), agent GAP12

Open gaps in section 10 of claude/program-map/12-screen-saver-mode.md, checked against the code on 2026-12-11. Already closed gaps (struck through, "closed", "fixed", "Closed") were skipped: SSM-DISABLE-FREEZE, SSM-HELPER-NOT-BUILT, SSM-WAKE-PC-NOT-BUILT, SSM-PARENT-IN-USE-NOT-BUILT, SSM-PARENT-REVERT, SSM-BATCH4-UNCONFIRMED, SSM-TEST-PRESS-1, VIGEM-UPDATE-1, SSM-OFF-NOW-SETTLE and every struck-through entry.

Counts: VALID 6, FIXED 1, STALE 1, USER 12, UNPROVEN 0.

### 12 SSM-MAIN-THREAD-PAUSE — window pauses while the displays are kept off
Verdict: USER
Proof: Only the window itself pausing remains (bindings run on the input thread since 06 S100). It was seen live on the user's PC while Windows switched the displays' power; no test reproduces it, so a live check is needed.

### 12 SSM-HELPER-EDGE-UNTRIED — S24 recovery and S23 unplugged retry untried live
Verdict: USER
Proof: Covered by tests with a faked runner only; needs a live try on the user's PC.

### 12 SSM-TV-FIX-UNTRIED — started screen saver counted as running, untried with the TV
Verdict: USER
Proof: The fix is in the code: gremlin/screen_saver_mode.py:381-394 `screen_saver_running()` returns True while `self._saver_process.poll() is None`; test_ssm_core.py::test_started_screen_saver_counts_as_running_while_windows_says_no. The live try with the TV connected is the user's.

### 12 SSM-WAKE-PC-UNTRIED — Wake PC tab untried live
Verdict: USER
Proof: The tab is still built (qml/WindowScreenSaverMode.qml, gremlin/screen_saver_mode.py `_wake` list in `note_input`, :1475-1500). The listed checks are hands-on on the user's devices.

### 12 SSM-PARENT-IN-USE-UNTRIED — "in use now" untried live
Verdict: USER
Proof: qml/WindowScreenSaverMode.qml:1075-1078 still shows `"in use now"`; the live check is the user's.

### 12 SSM-DDC-IGNORED — LG OLED ignores DDC/CI power mode
Verdict: STALE
Proof: No DDC, SetVCPFeature or dxva2 anywhere in gremlin/, qml/ or tools/ (grep 2026-12-11). The program never uses DDC/CI, so the monitor fact is no open concern. Closed in place as history.

### 12 SSM-HARDWARE — actions, elevated scans and full-screen hold untried from the installed program
Verdict: USER
Proof: The S6 actions and the S7 hold have since run live (closed gaps SSM-BATCH4-UNCONFIRMED and SSM-SAVER-HELD-POWER-OFF on the same page). The elevated Refresh Programs and Ignore this program (S13, S14) have no live run recorded.

### 12 SSM-SERVICE-UNTESTED — Ignore this program for a service row
Verdict: USER
Proof: gremlin/power_requests.py:37 `PROCESS, DRIVER, SERVICE = "PROCESS", "DRIVER", "SERVICE"`, handled the same way as drivers; needs a PC with a [SERVICE] request.

### 12 SSM-UAC-HOLD — a UAC prompt counts as locked
Verdict: VALID
Proof: gremlin/screen_saver_mode.py:440 `return name.value.lower() != "default"`: any input desktop other than Default, the secure desktop of a User Account Control prompt included, counts as locked.

### 12 SSM-BATCH3-UNCONFIRMED — S18 and S19 not checked on the user's PC
Verdict: USER
Proof: The build part is done: S18 names from gremlin/screen_saver_mode.py:791-793 `_devnode_name` ("bus-reported name ... else its friendly name"), S19 `hold_program` at :203. Only the live check is left.

### 12 SSM-TV-IGNORES-OFF — some screens ignore SC_MONITORPOWER
Verdict: USER
Proof: A property of the user's screens; code cannot show it either way.

### 12 SSM-CLOSED — nothing protects the screen while Gremlin is closed
Verdict: VALID
Proof: joystick_gremlin.py:1427 `gremlin.ui.screen_saver_mode_model.start()`: the mode runs only inside the program's process (by design, S2, S9).

### 12 SSM-STUCK-PRESENTATION — a stale full-screen state holds the countdown
Verdict: VALID
Proof: gremlin/screen_saver_mode.py:409-411 `if shell32.SHQueryUserNotificationState(ctypes.byref(state)) != 0: return False` / `return state.value in _QUNS_FULLSCREEN`: Windows' answer alone decides.

### 12 SSM-PROGRAM-INPUT — program-sent input keeps the clock at 0
Verdict: VALID
Proof: gremlin/screen_saver_mode.py:2520 `_trace("last reset by: input sent by a program")`; test_ssm_core.py::test_trace_reset_source_on_change_only shows input with no device resetting the clock.

### 12 DRV-3 — helper driver jobs untested on real drivers
Verdict: USER
Proof: gremlin/driver_jobs.py:14 "the real one is blocked under pytest"; only a run on real drivers (user's PC or the test machine) settles it.

### 12 SSM-RESTART-SOURCE — S16a "input after action" line ends with its source
Verdict: FIXED
Proof: gremlin/screen_saver_mode.py:2360 `_trace(f"input after action: countdown restarts (by {by})")`; test_ssm_core.py::test_restart_line_names_same_mouse_as_last_traced, ::test_restart_line_names_program, ::test_restart_line_unknown_device_name: 3 passed (2026-12-11). The entry had no open part left.

### 12 SSM-WAKE-CAUSE — S42 untried with the displays kept off
Verdict: USER
Proof: The code is present: gremlin/screen_saver_mode.py:494 `device_part`, :710 `device_part_of_path`, :1530 `last_seen`, :1537 `watch_controllers`. The live try is the user's.

### 12 CONTROLLER-HOLD-LIVE — S7b untried with the user's sticks
Verdict: USER
Proof: Needs a live try with the user's sticks.

### 12 CONTROLLER-HOLD-TWIN-IDS — same vendor and product id also ignored
Verdict: VALID
Proof: gremlin/controller_activity.py:176 `if own or (vid, pid) in self._ignored:`; `set_ignored` (:94-102) keeps only VID/PID pairs.

### 12 SSM-DEVICE-SAME-NUMBERS — one row with a set of numbers takes every device with them
Verdict: VALID
Proof: gremlin/ui/screen_saver_mode_model.py:686-687 `if len(same) <= 1: return same[0] if same else None`; the name is read only when several rows share the numbers (:688).
