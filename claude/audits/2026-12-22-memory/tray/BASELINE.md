# M-BASE: Qt 6.11.2 floor (qml.exe), 2026-12-22

Run 08:20-08:46. Program: `C:\Qt\6.11.2\msvc2022_64\bin\qml.exe`, files in `E:\RustBuild\mem\baseline` (window.qml, controls.qml with Universal style, menu bar, 200-row list). Hidden variants (hide themselves after 5 s) and scripts: `E:\RustBuild\mem\measure\M-BASE` (run.py, results.json, *.mmp, vmm.txt). Windows were placed on DISPLAY5 (physical 3300,2250; the QML x/y of 2600,1760 does NOT land on DISPLAY5, see notes).

Method: shown = 30 s after start; minimized = same process, ShowWindow(SW_MINIMIZE), 60 s; hidden = separate process, window.visible=false at 5 s, 30 s settle. Private bytes = GetProcessMemoryInfo PrivateUsage; private WS = perf counter WorkingSetPrivate. n=3 each, mean (min-max). One VMMap snapshot per state per config (first repetition).

## Private bytes (committed) and private working set, MiB

| what | backend | state | private MiB | private WS MiB | n | spread (private) |
|---|---|---|---|---|---|---|
| window.qml | default (RHI D3D11) | shown | 143.8 | 34.1 | 3 | 141.6-146.4 |
| window.qml | default | minimized | 143.6 | 34.0 | 3 | 141.4-146.2 |
| window.qml | default | hidden | 143.7 | 35.0 | 3 | 142.8-144.9 |
| window.qml | software | shown | 31.3 | 12.0 | 3 | 30.7-32.3 |
| window.qml | software | minimized | 31.1 | 11.9 | 3 | 30.5-32.1 |
| window.qml | software | hidden | 32.2 | 13.3 | 3 | 31.1-33.8 |
| controls.qml | default | shown | 151.0 | 42.4 | 3 | 149.3-153.2 |
| controls.qml | default | minimized | 150.8 | 42.3 | 3 | 149.1-153.0 |
| controls.qml | default | hidden | 150.1 | 42.6 | 3 | 148.6-151.1 |
| controls.qml | software | shown | 36.1 | 16.7 | 3 | 35.8-36.4 |
| controls.qml | software | minimized | 35.9 | 16.6 | 3 | 35.5-36.2 |
| controls.qml | software | hidden | 38.1 | 18.4 | 3 | 36.4-39.6 |

Source: `E:\RustBuild\mem\measure\M-BASE\results.json`.

## VMMap by type (MiB private, one snapshot each; PrivateBytes sum differs a little from PrivateUsage)

| config | total | Private Data | Heap | Thread Stack | Image private | source |
|---|---|---|---|---|---|---|
| window default shown | 143.3 | 71.8 | 22.5 | 9.6 | 39.4 | window-default-shown.mmp |
| window default min | 143.1 | 71.8 | 22.5 | 9.5 | 39.4 | window-default-min.mmp |
| window default hidden | 140.5 | 67.4 | 24.1 | 9.6 | 39.4 | window-default-hidden.mmp |
| window software shown | 28.6 | 13.0 | 4.7 | 8.3 | 2.6 | window-software-shown.mmp |
| window software min | 28.4 | 12.9 | 4.7 | 8.2 | 2.6 | window-software-min.mmp |
| window software hidden | 28.9 | 13.0 | 5.0 | 8.3 | 2.6 | window-software-hidden.mmp |
| controls default shown | 147.3 | 66.5 | 30.8 | 10.0 | 40.0 | controls-default-shown.mmp |
| controls default min | 147.1 | 66.4 | 30.8 | 9.9 | 40.0 | controls-default-min.mmp |
| controls default hidden | 145.4 | 64.9 | 30.5 | 10.0 | 40.0 | controls-default-hidden.mmp |
| controls software shown | 34.0 | 13.1 | 9.4 | 8.3 | 3.2 | controls-software-shown.mmp |
| controls software min | 33.8 | 13.0 | 9.4 | 8.2 | 3.2 | controls-software-min.mmp |
| controls software hidden | 34.0 | 13.1 | 9.2 | 8.3 | 3.2 | controls-software-hidden.mmp |

Image private in the default (GPU) runs, by DLL (window default shown): nvwgf2umx.dll (NVIDIA D3D user-mode driver) 25.0, amdxx64.dll 4.5, nvppex.dll 3.7, nvgpucomp64.dll 3.3, amdxn64.dll 0.6, Qt DLLs about 0.2 each.

## Findings

- A bare Qt Quick window with the GPU (RHI default) costs about 144 MiB private; the Controls page about 151 MiB. These are the floor for any Qt Quick program here.
- About 100 MiB of that floor is graphics driver and graphics device state, not Qt objects: Private Data 66-72 MiB (driver allocations) plus 37 MiB private in the NVIDIA/AMD driver DLLs. Software drawing (QT_QUICK_BACKEND=software) is 31 MiB (window) and 36 MiB (controls): about 113 MiB less.
- Minimizing a window changes nothing in committed memory (143.8 to 143.6, 151.0 to 150.8). Hiding it (visible=false) frees about 0-4 MiB at most (VMMap total 143.3 to 140.5; private bytes by counter 143.7, no change). Neither state releases the graphics device. So a program that is in the tray cannot get below this floor by minimizing or hiding; only releasing or not creating the graphics device (software drawing, or tearing down the window/device) lowers it. Whether destroying the window and device really frees the driver memory was not tested here (unverified).
- Qt Quick Controls Universal plus menu bar plus a 200-row list adds about 7 MiB (default) / 5 MiB (software) over the bare window, mostly Heap (+8 / +5 MiB).
- Compared with the user's tray copy (126.6 MiB private; Heap 77.5, Private Data 30.0): the program's own heap is far above the floor (77.5 vs 22-31); Private Data on the user's copy (30.0) is lower than this floor's 66-72, which suggests the driver allocations differ by state or monitor (see next point).
- Placement changed the number: an earlier, discarded run (window straddling the main screen, 2 samples, window.qml default) gave about 91 MiB private (89-93) shown/minimized/hidden, against 144 on DISPLAY5. Cause not verified (different graphics adapter or driver path per monitor is a theory only). Treat the floor as 91-144 MiB depending on where the window is, and use the same screen for any comparison.

## Notes and caveats

- The QML x:2600 y:1760 does not land on DISPLAY5: it opened at about physical 2439,1615 (mostly on the main screen DISPLAY1) at the Qt scale factor. Physical monitor rectangles (per-monitor aware): DISPLAY5 3200,2160-5120,3240; DISPLAY6 0,2160-1920,3240; DISPLAY1 0,0-5120,2160; DISPLAY2 -3840,0-0,2160. This run moved each window with SetWindowPos to 3300,2250 right after it appeared (a brief appearance on the main screen is possible). The baseline files in E:\RustBuild\mem\baseline should be changed or moved the same way before reuse.
- About 5 minutes of the first (discarded) attempt had windows on the main screen (DPI mismatch in my placement code); no data from it is used except the 91 MiB observation above.
- The hidden variants set `Qt.application.quitOnLastWindowClosed = false` so qml.exe stays alive; all 12 hidden runs stayed alive.
- Slip: while stopping my own first run I also stopped several bash.exe processes by a too-wide command-line match; no other program files were touched.
