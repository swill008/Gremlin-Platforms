# M-SWITCH: settings that might cut memory (tray first), 2026-12-22

Start 08:20, end 09:15 (budget 35 min; overran because 30 runs at about 3 min each take about 45 min on two copies). Test copies of the dev 2.0.7 build with the user's data copied from `E:\RustBuild\backup-2026-12-22-devinstall` (through the tool, never the real folder; no failures, no crashes, no killed copies in any run; Qt logs searched for crash/fatal: none). Two copies at a time on DISPLAY5 and DISPLAY6.

Method: `tools/memory_parts.py`'s own `Run` class driven by `E:\RustBuild\mem\measure\M-SWITCH\driver.py`. Same session per run: start (30 s settle), main window to the tray (30 s, then 60 s after tray-in = the row `tray_wait`), then shown again (30 s). Figures are committed private bytes first, private working set beside it. n=3 per row; the spread is min-max of the three private values. Raw lines: `E:\RustBuild\mem\measure\M-SWITCH\<set>-r<1..3>.jsonl`. Aggregate script `agg.py` in the same folder.

Sets: the Qt switches were passed as `--qt-env` (the program's checked list); software drawing as `QT_QUICK_BACKEND=software` (the start flag path of the tool, the same effect the Options setting has; the setting itself was not toggled: unverified that they are identical); plain minimize with `global/general/minimize-to-tray` set false through `option.set` (the window was verified minimized: rect -32000,-32000 in the rows).

## Results (private MiB, privWS MiB, n=3)

| set | step | private MiB (mean) | privWS MiB (mean) | n | spread private (min-max) | source |
|---|---|---|---|---|---|---|
| aggr-gc | start | 358.6 | 176.5 | 3 | 350.6-368.4 | aggr-gc-r1..3.jsonl |
| aggr-gc | tray_in | 116.1 | 17.9 | 3 | 115.2-116.6 | aggr-gc-r1..3.jsonl |
| aggr-gc | tray_wait | 116.1 | 18.7 | 3 | 115.3-116.6 | aggr-gc-r1..3.jsonl |
| aggr-gc | shown | 348.5 | 131.3 | 3 | 346.6-350.4 | aggr-gc-r1..3.jsonl |
| basic-loop | start | 340.7 | 162.9 | 3 | 335.8-346.2 | basic-loop-r1..3.jsonl |
| basic-loop | tray_in | 292.4 | 14.2 | 3 | 288.5-295.8 | basic-loop-r1..3.jsonl |
| basic-loop | tray_wait | 292.4 | 15.0 | 3 | 288.5-295.8 | basic-loop-r1..3.jsonl |
| basic-loop | shown | 425.3 | 133.4 | 3 | 409.2-456.7 | basic-loop-r1..3.jsonl |
| d3d-no-suballoc | start | 344.2 | 164.2 | 3 | 339.0-350.1 | d3d-no-suballoc-r1..3.jsonl |
| d3d-no-suballoc | tray_in | 106.7 | 14.8 | 3 | 105.6-108.6 | d3d-no-suballoc-r1..3.jsonl |
| d3d-no-suballoc | tray_wait | 106.8 | 15.3 | 3 | 105.5-108.8 | d3d-no-suballoc-r1..3.jsonl |
| d3d-no-suballoc | shown | 336.2 | 121.4 | 3 | 334.4-337.6 | d3d-no-suballoc-r1..3.jsonl |
| default | start | 346.3 | 164.9 | 3 | 337.8-351.8 | default-r1..3.jsonl |
| default | tray_in | 107.8 | 14.7 | 3 | 105.0-109.3 | default-r1..3.jsonl |
| default | tray_wait | 107.8 | 15.4 | 3 | 105.0-109.3 | default-r1..3.jsonl |
| default | shown | 337.2 | 121.5 | 3 | 334.3-339.6 | default-r1..3.jsonl |
| no-depth-stencil | start | 337.8 | 163.9 | 3 | 332.0-345.6 | no-depth-stencil-r1..3.jsonl |
| no-depth-stencil | tray_in | 107.3 | 14.3 | 3 | 106.9-107.8 | no-depth-stencil-r1..3.jsonl |
| no-depth-stencil | tray_wait | 107.3 | 15.2 | 3 | 106.9-107.8 | no-depth-stencil-r1..3.jsonl |
| no-depth-stencil | shown | 330.0 | 120.7 | 3 | 328.2-331.6 | no-depth-stencil-r1..3.jsonl |
| no-disk-cache | start | 341.7 | 163.3 | 3 | 337.2-348.0 | no-disk-cache-r1..3.jsonl |
| no-disk-cache | tray_in | 107.3 | 14.9 | 3 | 107.1-107.7 | no-disk-cache-r1..3.jsonl |
| no-disk-cache | tray_wait | 107.3 | 15.2 | 3 | 107.0-107.6 | no-disk-cache-r1..3.jsonl |
| no-disk-cache | shown | 337.2 | 122.3 | 3 | 336.1-337.9 | no-disk-cache-r1..3.jsonl |
| release-hidden | start | 343.0 | 164.7 | 3 | 339.8-349.1 | release-hidden-r1..3.jsonl |
| release-hidden | tray_in | 105.9 | 14.2 | 3 | 104.0-107.6 | release-hidden-r1..3.jsonl |
| release-hidden | tray_wait | 105.9 | 15.1 | 3 | 104.1-107.6 | release-hidden-r1..3.jsonl |
| release-hidden | shown | 336.0 | 120.2 | 3 | 334.9-337.0 | release-hidden-r1..3.jsonl |
| shared-device | start | 340.8 | 162.4 | 3 | 338.3-345.9 | shared-device-r1..3.jsonl |
| shared-device | tray_in | 292.2 | 14.0 | 3 | 289.7-295.8 | shared-device-r1..3.jsonl |
| shared-device | tray_wait | 292.2 | 15.0 | 3 | 289.6-295.8 | shared-device-r1..3.jsonl |
| shared-device | shown | 438.5 | 132.9 | 3 | 427.3-447.8 | shared-device-r1..3.jsonl |
| software | start | 154.6 | 130.8 | 3 | 153.0-155.7 | software-r1..3.jsonl |
| software | tray_in | 153.5 | 13.5 | 3 | 152.5-154.6 | software-r1..3.jsonl |
| software | tray_wait | 153.4 | 13.7 | 3 | 152.4-154.6 | software-r1..3.jsonl |
| software | shown | 155.7 | 86.9 | 3 | 155.2-156.6 | software-r1..3.jsonl |
| tray-off-minimize | start | 344.8 | 165.5 | 3 | 342.0-349.7 | tray-off-minimize-r1..3.jsonl |
| tray-off-minimize | tray_in | 344.7 | 165.7 | 3 | 341.9-349.6 | tray-off-minimize-r1..3.jsonl |
| tray-off-minimize | tray_wait | 344.6 | 165.7 | 3 | 341.8-349.5 | tray-off-minimize-r1..3.jsonl |
| tray-off-minimize | shown | 377.2 | 165.5 | 3 | 358.0-390.8 | tray-off-minimize-r1..3.jsonl |

## Reading

- Tray, default: 107.8 MiB private (105.0-109.3), privWS 15.4. None of the settings below beats this in the tray.
- `--release-hidden-graphics`: 105.9 (104.1-107.6): same as default within the spread. No saving.
- `--shared-graphics-device`: 292.2 (289.6-295.8) in the tray, about +185 against default, and 438.5 when shown (+101). Worse in every row; no crash seen in 3 runs.
- `QSG_RENDER_LOOP=basic`: 292.4 (288.5-295.8) in the tray, +185; shown 425.3 (409.2-456.7). Worse: the tray release does not take place.
- Software drawing: tray 153.4 (152.4-154.6), +46 against default; but shown 155.7 against 337.2 (-181) and the start row 154.6 against 346.3. Tray cost, window gain (as the setting's own description says).
- `QV4_MM_AGGRESSIVE_GC=1`: tray 116.1 (115.3-116.6), +8, privWS 18.7. Worse in the tray; shown 348.5 (+11). No saving.
- `QML_DISABLE_DISK_CACHE=1` 107.3, `QT_D3D_NO_SUBALLOC=1` 106.8, `QSG_NO_DEPTH_BUFFER=1`+`QSG_NO_STENCIL_BUFFER=1` 107.3: all within the default's spread in the tray (default 105.0-109.3); shown rows also within a few MiB (the last is about 7 lower shown: 330.0 against 337.2, spread ranges 328.2-331.6 against 334.3-339.6, not overlapping; n=3, small).
- Plain minimize with Minimize to tray OFF: the window is minimized but nothing is released: 344.6 private (341.8-349.5), privWS 165.7, same as visible (344.8). The tray release (about 237 MiB private) happens only through Minimize to tray. Restored: 377.2 (358.0-390.8), +33 against default shown (spread wide).

## Processor cost of software drawing (window about 3687x2059 px on DISPLAY2, not 2560x1080: the tool sizes the window in program units and the display scale made it larger; Home page; fake stick input about 275 events/s measured by the sender, 60 s; CPU time of the copy from its process times; n=2; machine has 16 logical processors)

| Mode | idle 20 s (% of one core) | input 60 s (% of one core) | input, % of all cores | events/s | source |
|---|---|---|---|---|---|
| default | 0.47, 0.94 | 6.80, 6.56 | 0.42, 0.41 | 277 | cpu-default-r1/r2.cpu.json |
| software | 0.31, 0.62 | 5.89, 5.52 | 0.37, 0.35 | 278 | cpu-software-r1/r2.cpu.json |

CPU reading: software drawing was not dearer on the processor in this test (input: 5.5-5.9% of one core against 6.6-6.8% for the default; idle 0.3-0.6 against 0.5-0.9). The input figure includes the copy's own work for each fake event (control call), which dominates. Unverified: that Home visibly redrew from the fake input (not read from the screen); the window was larger than the asked 2560x1080. Private memory in this larger window: default 547.6, software 286.4 (n=1 each, row `home` in cpu-*-r1.jsonl).

## Not covered

`QV4_MM_AGGRESSIVE_GC=1` only on test copies as asked. The Options software-drawing setting itself and `program.restart qt_env` were not used (the start-time equivalents were). The user's own copy was not touched.
