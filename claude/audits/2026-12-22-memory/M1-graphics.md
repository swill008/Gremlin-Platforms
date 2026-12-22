# M1-GFX: graphics share of the program's memory (2026-12-22)

Measured by M1-GFX, 03:23-03:40. Raw JSONL (24 runs, one file per run, plus `.qtlog.txt` Qt lines) and scripts: `E:\RustBuild\mem\M1-GFX\` (`<config>-r<1..3>.jsonl`, `run_cfg.sh`, `jobs*.txt`, `steps-gfx.json`, `summarize.py`, patched tool `mp_gfx.py`). All figures MiB, n = 3 runs each, [min-max] spread. Private bytes = PrivateUsage; private WS = the tool's share-count method (not the Windows WorkingSetPrivate counter).

## Method
- Tool `tools/memory_parts.py` (RECIPE.md), not edited. A copy `mp_gfx.py` has three patches: (1) ROOT fixed to the repo, (2) each row also reads the read-only counters `\GPU Process Memory(pid_<own pid>*)\*` (dedicated, shared, total committed per adapter luid; luid 0xf953 = RTX 4090, 0x114e5 = AMD Radeon, matched as in C-GPU), (3) a step flag `"quiet":true` skips the row.
- Each run: fresh home, user data copy (`E:\RustBuild\backup-2026-12-21-release` through the recipe's safety steps), test mode, `--settle 20`. Steps: start; open Device Library, Device Mapping Editor, Options (no rows); row "3 windows open"; `close_all` row "closed"; tray_in (minimize with minimize-to-tray on = hidden, the program releases graphics); tray_out.
- 8 configurations x 3 repeats, 4 runs at a time (other measurers' copies also ran; private memory of one process is not changed by that, timing is). The user's pids 28880 / 28072 were not touched (only their counters were listed once with Get-Counter while testing the counter path; no handle opened).
- Configurations: off-screen; default backend with window on DISPLAY2 (NVIDIA screen); default on DISPLAY5 (AMD screen); `QT_D3D_ADAPTER_INDEX=0` and `=1` on DISPLAY5; `QSG_RHI_BACKEND=d3d12` and `opengl` and `QT_QUICK_BACKEND=software` on DISPLAY6 (AMD screen).
- Confound, honest: the window on DISPLAY2 came out 2953x1789 physical pixels, the ones on DISPLAY5/6 1643x997 (the same saved size in device-independent pixels, a different display scale). So DISPLAY2 vs DISPLAY5/6 differences are window size AND card, not the card alone. Compare cards only through the DISPLAY5 rows (default vs adapter 0 vs adapter 1).

## Results (private bytes / private WS)
| Configuration (rhi, adapter used, screen) | start | 3 windows open | closed | tray_in (hidden) | tray_out |
|---|---|---|---|---|---|
| off-screen (software scene graph) | 104.6 [104.1-105.1] / 83.4 | 211.7 [210.6-212.6] / 189.9 | 175.9 [174.4-178.4] / 152.7 | no tray off-screen | |
| default D3D11, NVIDIA, DISPLAY2 (big window) | 540.2 [538.8-541.3] / 254.9 | 1225 [1198-1240] / 659 | 594.5 [592.5-596.7] / 308.6 | 156.7 [154.9-159.8] / 10.9 | 598.7 [595.0-602.0] / 226.0 |
| default D3D11, NVIDIA (adapter 0), DISPLAY5 | 346.8 [345.4-348.4] / 165.8 | 759.3 [757.9-762.1] / 398.2 | 410.0 [406.3-412.0] / 224.8 | 156.8 [155.8-158.1] / 12.1 | 397.7 [395.9-400.1] / 138.2 |
| forced adapter 0, DISPLAY5 | 346.4 [345.4-348.4] / 164.8 | 759.1 [758.6-760.0] / 397.8 | 405.1 [398.8-408.5] / 222.4 | 154.3 [150.5-156.6] / 12.1 | 395.9 [390.0-399.7] / 137.8 |
| forced adapter 1 (AMD), DISPLAY5 | 374.3 [373.6-374.7] / 318.8 | 738.5 [734.8-745.6] / 662.8 | 434.5 [433.7-435.2] / 374.3 | 151.6 [148.4-155.8] / 10.6 | 406.2 [404.5-408.0] / 260.0 |
| D3D12, NVIDIA, DISPLAY6 | 524.9 [523.5-525.7] / 297.6 | 1409 [1408-1410] / 871 | 604.9 [600.1-612.9] / 361.0 | 154.3 [152.9-155.8] / 10.8 | 576.0 [573.8-577.4] / 267.7 |
| OpenGL (NVIDIA 616.56), DISPLAY6 | 456.7 [450.8-460.4] / 296.3 | 883.5 [867.6-898.0] / 566.9 | 626.3 [621.2-635.2] / 440.1 | 319.3 [315.6-322.9] / 10.9 | 544.9 [537.4-551.8] / 206.7 |
| software (`QT_QUICK_BACKEND=software`), DISPLAY6 | 154.1 [151.3-156.3] / 130.1 | 303.2 [299.5-306.0] / 278.2 | 230.8 [230.1-231.2] / 205.2 | 227.1 [222.3-229.9] / 8.6 | 211.2 [206.0-214.4] / 91.5 |

Spread is small (under 5 MiB on most cells; OpenGL up to 30 MiB, "3 windows open" on DISPLAY2 up to 42 MiB). Gaps under about 10 MiB between settings are not proven.

## GPU Process Memory counters (MiB, dedicated / shared / total committed, mean of 3)
| Configuration | RTX 4090 (0xf953) | AMD (0x114e5) | after tray_in |
|---|---|---|---|
| default, DISPLAY2 (big window) | 267.8 / 2.9 / 271.5 | none (no AMD device) | 0 |
| default or adapter 0, DISPLAY5 | 101.6 / 14.6 / 129.7 | 1.5 / 31.2 / 32.7 | 0 / 0 |
| adapter 1, DISPLAY5 | none | 2.1 / 161.7 / 163.9 | 0 |
| D3D12, DISPLAY6 | 175.7 / 146.2 / 322.0 (327.7 after close) | 2.2 / 44.5 / 46.7 | 0 / 0 |
| OpenGL, DISPLAY6 | 101.8 / 58.4 / 160.3 (180.9 after close) | none | 7.6 / 71.9 / 79.5 (not released) |
| software, off-screen | none | none | none |
Counters did not change from start to closed (D3D11: 129.7 both), so the three tool windows add no graphics memory that stays after they close; the growth while open (about +410 private) is released on close except about 60 MiB over the start value.

## Why both AMD and NVIDIA drivers load
Verified from the 24 runs:
1. Qt's D3D11 backend always lists all three adapters in its log ("Adapter 0 NVIDIA RTX 4090, 1 AMD Radeon, 2 Basic Render") and uses index 0 = NVIDIA by default, whatever screen the window is on (default and adapter-0 rows are identical, within 1 MiB).
2. Loading the AMD user-mode D3D driver (`amdxx64.dll`, `atidxx64.dll`, `amdenc64.dll`) happens exactly when the window is on an AMD-driven screen and the backend is D3D11 or D3D12 (default, adapter 0, adapter 1, D3D12 on DISPLAY5/6). With the window on DISPLAY2 (NVIDIA screen) these three are not loaded. OpenGL and software on DISPLAY6 do not load them either. Together with the second GPU counter entry (AMD device, 32.7 MiB, mostly shared) that appears only for windows on an AMD screen, the evidence says: a window on an AMD screen makes the swap chain/DWM path create an AMD device, so the user's copy loads both stacks if its window (or a tool window) is on DISPLAY5/6.
3. `AMDXN64.DLL` and `amdihk64.dll` load in every on-screen run, even the software backend; they do not load off-screen. Unverified mechanism: AMD's hook DLL injected into every process that uses the display, not anything the program asks for.
4. Forced adapter 1 loads no NVIDIA module at all (no nv* DLLs, no NVIDIA counter): so NVIDIA is loaded only because Qt renders on adapter 0, not by enumeration.
5. The user's running copy (C-GPU): its one window is on DISPLAY1 (RTX 4090), yet it has an AMD device (22.7 MiB) and loads amdxx64. The scout saw only DISPLAY1 for the visible window; the hidden helper windows were at x -1365 (DISPLAY2 area). Why the AMD device exists there was NOT identified (possible: it was once on or crossed an AMD screen, a tool window was on one, or a window straddled screens; unverified). DISPLAY1 is on the same card as DISPLAY2, so by the table above this should not need AMD.
Cost of the second stack, measured as far as it can be: the AMD side holds 32.7 MiB in counters (31 shared) and amdxx64 + AMDXN64 are about 87 MiB of image (C-GPU, ModuleMemorySize, mostly file-backed). Its private-bytes cost was not isolated (no run differs only in the AMD stack because the DISPLAY2 window size differs).

## What the numbers say
- The backend is the biggest lever. Start, private bytes (same user data, AMD screen window): software 154, D3D11 347, OpenGL 457, D3D12 525. Software has about 200 MiB less than D3D11 with 3 windows open (303 vs 759) and about 180 less after closing (231 vs 410), but it draws on the CPU (speed not measured) and does not free memory when hidden (227 in tray).
- D3D12 costs about 180 MiB more than D3D11 at start and 650 more with 3 windows open (1409 vs 759). D3D11 is the right default; OpenGL keeps 320 MiB when hidden and 626 after closing the windows.
- Choosing the AMD adapter does not save private bytes (374 vs 347 at start, 739 vs 759 open) and moves memory into the working set (private WS 319 vs 166 at start): the iGPU uses system RAM (162 MiB shared). Not a saving.
- Window size matters: the big window on DISPLAY2 holds 268 MiB dedicated against 102 on the small one, private 540 vs 347 at start.
- Hidden in the tray, D3D11 and D3D12 fall to 150-157 private (private WS 11-12) from 346-540, and all graphics counters go to 0. Returning rebuilds to 396-599 (the 3 tool windows were closed first). So the whole graphics share of a started, visible D3D11 window is about 190 MiB private (347 vs 157 hidden) at a 1643x997 window. Off-screen start is 105; hidden on-screen is 150-157, so about 50 MiB of Qt/driver state stays after tray_in.
- Of the 395-410 closed-and-visible D3D11 figure, 156 is the floor, so about 240 MiB is graphics/swap-chain/driver memory that exists only while a window is visible.

## Unverified / not done
- The user's copy has a window on DISPLAY1 but both drivers; the cause was not found (cannot attach to it). A test with a window straddling or opened once on DISPLAY5 and then moved to DISPLAY2 was not run.
- DISPLAY2 vs DISPLAY5 card effect is confounded by window size (above). A same-size run on DISPLAY2 was not made.
- Minimized without tray (minimize-to-tray off) was not measured; "hidden" here is the program's tray state (minimize-to-tray on). Software and OpenGL tray results are one step each, n=3.
- Mechanism of the `amdihk64`/`AMDXN64` load, whether `QSG_RHI_PREFER_SOFTWARE_RENDERER` helps, Vulkan, and speed/CPU cost of the software backend were not measured.
- The private WS column is the tool's share-count estimate; "3 windows open" rows were taken 20 s after the third window opened, not at peak.
- No program code was changed; the program has no setting to choose the backend or adapter (C-GPU: Qt defaults), so any change would be a new feature through the spec.
