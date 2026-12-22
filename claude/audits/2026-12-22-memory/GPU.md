# C-GPU scout: graphics cards and graphics memory (2026-12-22)

Read-only. Target: the user's running gremlin_platforms.exe (pid 28880, 2.0.7). Scripts and raw output: `E:\RustBuild\mem\C-GPU\` (disp/gpu/vq .ps1 and .out). Repeats: 3 samples, 2 s apart; every figure was identical across the 3 repeats (spread 0.0), so it is a single steady state, not a long-run average.

## 1. Display to card (EnumDisplayDevices, cb set)
| Display | Card (DeviceString) | Flags |
|---|---|---|
| DISPLAY1 (primary, OLED) | NVIDIA GeForce RTX 4090 | 0x5 attached + primary |
| DISPLAY2 | NVIDIA GeForce RTX 4090 | 0x1 attached |
| DISPLAY3, DISPLAY4 | NVIDIA GeForce RTX 4090 | 0 (no monitor) |
| DISPLAY5, DISPLAY6 | AMD Radeon(TM) Graphics | 0x80001 attached (+ mirroring-driver bit 0x80000) |
| DISPLAY7-9 | AMD Radeon(TM) Graphics | 0x80000 (no monitor) |
Win32_VideoController also lists a "Virtual Desktop Monitor" adapter. RTX 4090 AdapterRAM 4 GiB is the WMI 32-bit cap, not real (nvidia-smi: 24564 MiB total).

## 2. Program windows (pid 28880)
Only one visible top-level window: "Gremlin-Platforms R2 2.0.7 - test profile ..." rect 853,295..2384,1320, on DISPLAY1 = RTX 4090. The other 11 windows are hidden (_q_titlebar, Qt helper, DIEmWin, IME) and sit at x -1365 (DISPLAY2 area; GetMonitorInfo reported DISPLAY1 for them). No tool window was open at the time of the scan; none was on DISPLAY5/6 (AMD).

## 3. Graphics memory of pid 28880 (Get-Counter "GPU Process Memory", 3 repeats, spread 0)
LUID mapping (matched by size): luid 0xf953 = RTX 4090 (adapter total 3,174 MiB vs nvidia-smi 3,165 MiB used); luid 0x114e5 = AMD Radeon (adapter total 37 MiB). 0x1149a is a third adapter, 0 MiB (unidentified).
| Card | Dedicated | Shared | Total Committed |
|---|---|---|---|
| RTX 4090 | 164.8 MiB | 0.2 MiB | 172.5 MiB |
| AMD Radeon | 2.1 MiB | 20.6 MiB | 22.7 MiB |
| Sum | 166.9 MiB | 20.8 MiB | 195.2 MiB |
nvidia-smi lists the pid as type C+G; its per-process memory column is N/A on this driver (WDDM), so the perf counter is the only per-process source. "GPU Engine" utilisation was 0 for all engines in all 3 samples (idle window); the process has engine instances on both luids (3d on both), so both cards have a device created by the process. Which card renders the main window: it is on DISPLAY1 (NVIDIA) and NVIDIA holds 98.7 percent of the dedicated memory, so NVIDIA (inferred, utilisation was 0 so not measured directly).
Note: GPU Process Memory counts video memory; it is mostly not part of the process's private bytes (dedicated VRAM is not in the working set). Shared Usage is system RAM the GPU may use, partly counted in the process's mapped/private memory (unverified how much).

## 4. Process memory by kind (VirtualQueryEx, PROCESS_QUERY_INFORMATION|VM_READ, 3 repeats, spread 0)
Committed private 490.1 MiB; mapped 447.1 MiB; image 517.1 MiB; reserved (address space only) 6,554 MiB. Process counters: working set 434.4 MiB, PrivateMemorySize64 538.5 MiB (differs from the walk because the 2 numbers are read at slightly different moments and PrivateMemorySize64 counts all private commit including page-file backed mapped sections; not reconciled). Only one private region is 16 MiB or larger (17.9 MiB).
Image (517 MiB) is dominated by GPU driver user-mode modules (ModuleMemorySize): nvgpucomp64.dll 105.7, nvwgf2umx.dll 86.0, amdxx64.dll 47.7, AMDXN64.DLL 39.1, nvppex.dll 7.2, amdenc64.dll 1.4, nvspcap64.dll 1.4, NvMemMapStoragex.dll 1.4 = about 290 MiB of driver code. Qt: Qt6Core 9.9, Qt6Gui 9.2, Qt6Quick 6.3, Qt6Qml 5.1. Image is file-backed and mostly shared, so it counts in the working set only for touched pages (how much of it is resident was not measured). Which of the 490 MiB private or 447 MiB mapped belongs to the drivers could not be told by this walk (allocation-base proximity was not computed): unverified. The many small allocations are not attributable from here.

## 5. How Qt 6.11.2 picks the card (what could be verified locally)
Verified (strings in C:\Qt\6.11.2\msvc2022_64\bin): Qt6Gui.dll contains QT_D3D_ADAPTER_INDEX, QSG_RHI_PREFER_SOFTWARE_RENDERER, "adapter found", "adapter LUID for physical device is"; Qt6Quick.dll contains QSG_RHI_BACKEND, QSG_RHI_PREFER_SOFTWARE_RENDERER, QSG_RHI_HDR, QSG_RHI_DEBUG_LAYER, QSG_INFO, QSG_RENDER_LOOP. QSG_D3D12_ADAPTER does not exist in this Qt. No docs folder is installed (C:\Qt\6.11.2\doc missing) and the headers do not hold the variables, so the behaviour below is from Qt knowledge, not read locally:
- Default backend on Windows is D3D11 (QSG_RHI_BACKEND=d3d11|d3d12|vulkan|opengl|software overrides). Unverified here.
- QRhiD3D11 enumerates DXGI adapters; unless QT_D3D_ADAPTER_INDEX=n is set (or the application imports its own device) it takes the first adapter (index 0) that is not the software "Basic Render" adapter. Which of the two cards is DXGI index 0 was not enumerated here.
- QSG_RHI_PREFER_SOFTWARE_RENDERER=1 asks for a software/WARP adapter.
The program's own code does not set a backend or adapter: no QSG_*/QT_D3D_* or setGraphicsApi in native/crates/ui_shim/src/app.cpp; the only setGraphicsApi call is the offscreen test seam in window_grab.cpp (Software, refused unless the platform is offscreen). So the card used is Qt's default.

## What the numbers say
- Graphics memory held by the program: about 195 MiB (167 dedicated + 21 shared), of which 165 MiB on the RTX 4090.
- The AMD iGPU holds only about 23 MiB, but it costs a second driver stack: amdxx64.dll + AMDXN64.DLL = 87 MiB of image, plus its private heap (not measured). Ways to test whether it can be avoided (not tried, would need a started test copy): QT_D3D_ADAPTER_INDEX pinned to the NVIDIA index, then compare the VirtualQuery totals and the loaded-module list. The AMD driver may also be loaded by DXGI/DWM enumeration regardless of Qt (unverified).
- Hidden-window/system-memory effect of the 447 MiB mapped total is the biggest unexplained part: likely driver and D3D shared sections (unverified).
Start 03:11, end see report.
