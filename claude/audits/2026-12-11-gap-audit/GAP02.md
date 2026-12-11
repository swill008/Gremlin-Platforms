# GAP02: page 02 (Devices and input) known gaps, checked 2026-12-11

Open gaps only; gaps already fixed, done, won't fix or closed were skipped (DL1, KEY-NAME-ORDER, UP-*, G1-G12, G14-G24, HH-INUSE-1, D2G1, D2G3, TX1, TW-XBOX-SLOT, STRESS-05, H1, AUD-DEVNAMES, AUD-DEVNAMES-VIEWER, DEVICE-FOLDERS, AU-64, DEV12). DIRECTINPUT-128 is marked fixed; its one remaining point (button 128 / hat 4 pressed) is carried by DILL2-HANDS-ON.

### 02 UP-VIEWER-OUTPUT-POLL — vJoy Viewer output chips read by a 50 ms poll
Verdict: VALID
Proof: gremlin/ui/pair_live.py:70-72 `self._vjoy_poll.setInterval(50)`; `_poll_vjoy` (line 141) reads only the current `output.vjoy_state(vid)`, so a press shorter than one poll is never seen.

### 02 SWITCHED-ON-LIVE — Switched on state untried live
Verdict: USER
Proof: needs a live try with the user's own buttons (paired with page 05 SENSITIVITY-WINDOW-LIVE).

### 02 G13 — HidHide scan on the main thread; hands-on timing check left
Verdict: USER
Proof: code checked under GL-134 (no change needed); only the hands-on timing check on the user's PC remains.

### 02 IT-HANDS-ON — Input Tester checked off-screen only
Verdict: USER
Proof: hands-on check with real HidHide Block/Allow modes, the second exe and the installed copy.

### 02 DILL2-HANDS-ON — dill2 items not yet tried on hardware
Verdict: USER
Proof: button 128 / hat 4 pressed, plug/unplug, pads not present on this PC; all need the user's hardware.

### 02 IT-RESTART-HANDS-ON — tester restart banner and warnings
Verdict: USER
Proof: needs the real tester, HidHide and a real access-denied line.

### 02 DX-HANDS-ON — layout change, Reset list and tester follow, off-screen only
Verdict: USER
Proof: needs a real Xbox pad changing layout and real plug/unplug.

### 02 TW-TWIN-NAME — expected.json windows_name carries the twin name
Verdict: VALID
Proof: gremlin/input_tester_link.py:233 `"windows_name": str(dev.name)`; dev.name becomes `f"{name} ({number})"` for a twin at gremlin/device_initialization.py:166 (`_name_twins`); shown as the Windows name at gremlin/input_tester/model.py:477 `sub = row.windows_name`. The gap's "matching doesn't use it" is not quite right: compare.py:252-257 uses VID/PID plus name as the last fallback (after device path and Device ID). Noted on the page.

### 02 TW-HANDS-ON — twin pads by device path, checked off-screen only
Verdict: USER
Proof: needs the user's twin pads.

### 02 AUD-THREADS-09 (residual) — stale stop_watch after a fresh start
Verdict: VALID
Proof: gremlin/input_tester_link.py:579-582 `if not running(): stop_watch(); return` with no `run == _run` check; stop_watch (line 537) always bumps `_run`, cancels the timer and unhooks, so a `launch(fresh=True)` between the check and the call loses its watch. Reasoned from code; no test written (no program runs in this audit).

### 02 STRESS-06 (residual) — threaded Hardware Hide load
Verdict: STALE
Proof: the remaining part is H1 (to-do 92), marked WON'T FIX by the user 2026-10-10 (row below it on the page). Closed in place.

### 02 RESET-HANDS-ON — Reset Devices permission prompt, declined prompt, game holding the stick
Verdict: USER
Proof: this PC never shows the prompt (ConsentPromptBehaviorAdmin = 0); hands-on only.

### 02 AU-58 — OSC empty-state text
Verdict: USER
Proof: OSC parked by the user.

### 02 APP5, APP13 — OSC listener port
Verdict: USER
Proof: OSC parked by the user.

### 02 Things nothing owns: stale HidHide photo links
Verdict: FIXED
Proof: gremlin/ui/hidhide.py:292 `forget_devices` (called at each scan, gremlin/device_initialization.py:548) and `_forget_unlisted_photos` (line 311, called at line 780); commit a7fdaf0b "Final phase: full test plan, missing tests, fixes for what they found"; test test_fix_X2.py::test_hidhide_photo_and_link_of_a_forgotten_device_go PASSED 2026-12-11.

### 02 Things nothing owns: B5 default profile, open for the live check
Verdict: USER
Proof: code present (gremlin/ui/backend.py:350 `_no_profile_action`, line 357 `_autoload_missing`); no live check of it is recorded in claude/timings.md (the 2026-11-23 live checks were mode-release only).

### 02 Things nothing owns: synthetic events
Verdict: STALE
Proof: lead decision 2026-12-11: an ownership note, not a defect. Closed 2026-12-11 (gap audit), not a concern: Event.synthetic is read where needed (gremlin/types.py:768, 797); no fault shown.
