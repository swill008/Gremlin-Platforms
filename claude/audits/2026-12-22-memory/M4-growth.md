# M4-GROWTH: memory growth during a Run with input

2026-12-22, 03:23-03:50. One test copy, run once (n=1). Raw lines: `E:\RustBuild\mem\M4-GROWTH\run.jsonl` (console copy `run.out.txt`; a 20 s trial `quick.jsonl`). Patched tool copy: `E:\RustBuild\mem\M4-GROWTH\memory_parts_m4.py`; step file `steps-full.json`.

## Method
- Program: `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe --test-api`, test mode, own temp home, user's data copy (`backup-2026-12-21-release` through the recipe's safety steps), D3D11 on the RTX 4090 (default), main window on DISPLAY5 showing Home. All windows stayed on DISPLAY5 (guard moves checked).
- Patch to a copy of `tools/memory_parts.py` (original untouched): ROOT fixed to the repo; `call` first parameter renamed (`_n`) so `name=` can be passed; new step `setup` (plugs two fake sticks "Stick A" and "Stick B", each 6 axes, 32 buttons, 1 hat, then `run.start`); new step `growth` (round-robin over the two sticks of axis, axis, button, hat events through `test.send_input`, paced to a target rate, a memory row every 30 s).
- Input: 550 events/s target, achieved 549.5-550.0/s on every sample (counted by calls sent; 495,000 events in 15 min). Memory read with the tool's `measure` (private bytes = PrivateUsage; private working set = pages with share count <= 1, not the Windows WorkingSetPrivate counter).
- Sequence: start, plug, Run, 15 min input (sample 30 s), stop input, wait 2 min (two samples), tray in, tray out, tray in, 5 min input while trayed (sample 30 s). The "minimized" phase is the tray: with minimize-to-tray on (the tool sets it), minimizing hides the window into the tray. A plain minimize (tray option off) was not measured.
- Other measurers' test copies ran at the same time (4 other gremlin_app processes seen); this does not change one process's private memory. The user's own copy (pid 28880) was never touched; it showed 444,948 K in tasklist at the start and 452,164 K at the end (tasklist working set, not private).

## Results (MiB, n=1, one run; spread over samples given)

| Phase | Private bytes | Private working set | Handles | Threads |
|---|---|---|---|---|
| start (Home, before sticks) | 401.6 | 221.3 | 2,282 | 107 |
| 2 sticks plugged, Run started | 356.7 | 177.7 | 2,289 | 108 |
| input 30 s | 356.4 | 177.5 | 2,268 | 99 |
| input 450 s (mid) | 356.3 | 175.3 | 2,268 | 94 |
| input 900 s (last sample 870 s) | 356.4 | 168.5 | 2,256 | 91 |
| input stopped | 356.4 | 168.6 | 2,256 | 91 |
| idle +2 min | 356.4 | 166.6 | 2,256 | 91 |
| tray in (3 s / 23 s later) | 146.3 / 114.9 | 7.0 / 7.2 | 1,146 | 17 |
| tray out (3 s / 23 s later) | 400.8 / 346.6 | 176.9 / 124.3 | 2,279 / 2,284 | 99 / 100 |
| tray in again (3 s / 18 s later) | 140.0 / 112.9 | 10.6 / 10.8 | 1,146 | 17 |
| trayed, input 30 s | 114.3 | 15.1 | 1,156 | 20 |
| trayed, input 300 s (last sample 270 s) | 114.4 | 15.4 | 1,146 | 16 |
| trayed, input stopped | 114.4 | 15.5 | 1,146 | 16 |

Private bytes during the 15 min of input: min 356.2, max 356.4, spread 0.2 MiB over 30 samples. Trayed input: 114.2-114.4, spread 0.2 MiB over 9 samples. Private working set during input drifted down (177.5 to 168.5 MiB; the working set 325.9 to 298.5) with no growth in private bytes.

## What the numbers say
- Private bytes did not climb with input or time: +0.2 MiB at most over 15 minutes at 550 events/s (495,000 events), and +0.1 MiB over 5 more minutes trayed. Extrapolated per hour (labelled extrapolation, from a flat 15 min line, not measured): at most about +0.8 MiB/hour on-screen, about +0.3 MiB/hour trayed. Within the noise of the readings; no leak shown at this load.
- Threads and handles did not climb either; they fell during the first minutes (threads 108 to 91, handles 2,289 to 2,256) and stayed.
- Plugging two sticks and starting the Run lowered private bytes from 401.6 to 356.7 (-45 MiB) and private working set by 44 MiB. Cause not investigated (unverified).
- Tray: entering it drops private bytes to 113-115 MiB (-243 MiB from 356) and private working set to 7-11 MiB; handles 2,256 to 1,146, threads 91 to 17. Leaving it came back to 347-401 MiB (not the pre-tray 356 at once: 401 three seconds after, 347 after 23 s, so the value after tray out is not exactly the same as before; one repeat only).
- The memory stays at the same level whether input flows or not, so input handling itself allocates no lasting memory here.

## Unverified / limits
- n=1 for every row; the requested 3 repeats were not possible in the time budget (the sequence takes 24 min). Spread is within one run only; across runs the earlier proof runs showed up to 45 MiB between runs on window-open rows.
- Whether the user's profile has bindings on the fake sticks: not checked, so the events may have gone through the input path with no actions run. Memory growth from running actions (macros, vJoy writes, the Live feed or other windows open) is not covered.
- The 6 h figure of the user's running copy (538 MB private, 302 MB private working set) was given in the task, not measured here; this run does not reproduce growth, so that growth probably needs a different cause (open windows, real device events, real vJoy, time past 25 min); unverified.
- Plain minimize without the tray option was not measured; the tray phase stands in for "minimized".
- Fake input comes through the control pipe, not the real joystick driver path (a real device's reading thread is not exercised).
- Extrapolations are from 15 and 5 minute lines only.
