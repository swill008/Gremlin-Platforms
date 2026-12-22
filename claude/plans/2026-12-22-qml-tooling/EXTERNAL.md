# External tools for finding Qt / QML / Qt Quick memory (Q-EXT, 2026-12-22)

Read-only study, 04:35 to about 04:42. Installed status was checked on this PC with where.exe, Get-Command and named folders only
(C:\Program Files, C:\Program Files (x86), C:\Qt\Tools, %LOCALAPPDATA%\Programs, the Windows Kits Debuggers folder).
Vendor facts below are "from knowledge, unverified" (no web tools were used). Installed-here facts are verified by the checks named.

Context: the program has all QML debugging services in app\qmltooling but never calls QQmlDebuggingEnabler; the decision is that every
service is available, off by default, started on request, local only, shown while on, ended at exit (see the Q-series notes in this folder).
The measured memory facts are in claude/audits/2026-12-22-memory/README.md.

## Summary table

| Tool | Installed here | Checked by |
|---|---|---|
| Qt Creator | NO | where.exe qtcreator: not found; C:\Qt\Tools missing; only C:\Qt\6.11.2 exists under C:\Qt |
| GammaRay | NO | where.exe gammaray: not found; no C:\Program Files\KDAB |
| RenderDoc | NO | where.exe renderdoccmd: not found; C:\Program Files\RenderDoc missing |
| NVIDIA Nsight Graphics | NO | where.exe ngfx not found; C:\Program Files\NVIDIA Corporation holds only FrameViewSDK, NVIDIA App, NvContainer, NvTelemetry, Installer2, vGPU Licensing |
| PIX on Windows | NO | C:\Program Files\Microsoft PIX missing; pixwin not found |
| Sysinternals VMMap / RAMMap | NO | where.exe vmmap, rammap: not found (Get-Command also empty) |
| UMDH / GFlags | NO | C:\Program Files (x86)\Windows Kits\10\Debuggers is missing (Windows Kits\10 has only App Certification Kit, bin, Include, Lib, etc.) |
| Windows Performance Recorder (WPR) | YES | C:\Windows\System32\wpr.exe, version 10.0.26100.9818 |
| Windows Performance Analyzer (WPA) | NO | where.exe wpa not found; no Windows Performance Toolkit folder |
| WinDbg (Store "WinDbg Preview") | YES | Get-AppxPackage Microsoft.WinDbg; C:\Users\Stacie\AppData\Local\Microsoft\WindowsApps\WinDbgX.exe |
| Visual Studio Diagnostic Tools | NO (Build Tools only) | C:\Program Files (x86)\Microsoft Visual Studio\2022 holds only BuildTools; no devenv.exe |
| heaptrack | NO, and Linux only | not applicable on Windows |
| qmlprofiler.exe (Qt) | YES | C:\Qt\6.11.2\msvc2022_64\bin\qmlprofiler.exe |

So the only external tools ready today: qmlprofiler.exe, WPR (recorder only, no analyzer), WinDbgX. Everything else needs a download (not done).

## Per tool

### 1. Qt Creator (QML Profiler and QML debugger/inspector)
- Shows: Timeline, Flame Graph, Statistics, Memory Usage (JavaScript heap, QObject-based allocations tracked by the profiler's memory events),
  Pixmap Cache (image/texture sizes loaded through QQuickPixmap), Scene Graph (render timings), plus a QML debugger and the QML Inspector
  (live object tree, property edit). It does NOT show native heap call stacks or per-D3D-resource GPU memory.
- Memory relevance: Pixmap Cache is the direct view of the Device Mapping Editor full-size picture decoding; Memory Usage shows JS heap growth and
  allocation counts per QML type while ~100 MiB of device pages build.
- Qt 6.11 / MSVC / D3D11: works (Qt Creator is the reference client for the qmltooling plug-ins). The Qt Creator version must match the Qt major line; unverified which release to use for 6.11.
- Attach: launch from Creator (it adds -qmljsdebugger) or, with the program's own enabler, connect over TCP to localhost (startTcpDebugServer) or the local socket (connectToLocalDebugger).
- Licence: GPL/LGPL open-source or commercial; from knowledge, unverified.
- Installed: no. qmlprofiler.exe (which is installed) covers the same data recording without the GUI; the Creator GUI can load its .qtd traces.

### 2. GammaRay (KDAB)
- Shows: Qt object tree, QML item/binding views, scene-graph view and render-pipeline details, texture/pixmap views, resource and signal views,
  plus a QML type/context inspector. Good for "which QObjects/items exist and who owns them", not for native heap stacks.
- Qt 6 support: yes in current releases; whether it supports 6.11.2 exactly is unverified. Needs a GammaRay build matching the compiler/Qt (MSVC 2022 x64).
- Attach: launches the target or injects into a running Qt process (injector DLL); the injected DLL runs inside our process (this is a load of foreign code, same class of risk as the QML debugger).
- Licence: GPL v2+ / commercial; from knowledge, unverified. Installed: no.

### 3. RenderDoc
- Shows: Direct3D 11 frame capture: every texture, render target, swap chain buffer and buffer with size, format and (on the Resource Inspector) usage history.
  Our per-window D3D11 devices appear as separate captures per window; it gives GPU-side resource inventory, not process private bytes.
- D3D11: yes, a first-class API. Qt Quick RHI on D3D11 works with it.
- Attach: launch under RenderDoc or inject into a running process (the UI's "Inject into Process"); capture on F12. Injection hooks the D3D DLLs.
- Licence: MIT; from knowledge, unverified. Installed: no.

### 4. NVIDIA Nsight Graphics
- Shows: D3D11/12 frame debugger and GPU Trace; per-resource listing and some GPU memory info; needs an NVIDIA GPU (the PC has the NVIDIA App installed, so an NVIDIA GPU is likely; unverified which model).
- Attach: launch or attach to a process; free download under NVIDIA licence (from knowledge, unverified). Installed: no. Overlaps RenderDoc; RenderDoc is simpler.

### 5. PIX on Windows
- Shows: GPU captures and timing captures. Supported on Direct3D 12 only (D3D11 not supported for captures; from knowledge, unverified). Our app uses D3D11, so PIX is not useful here unless Qt's RHI is switched to D3D12 (QSG_RHI_BACKEND=d3d12), which would change what is measured.
- Licence: free from Microsoft, closed. Installed: no.

### 6. Sysinternals VMMap and RAMMap
- VMMap: per-process address space by type (Private data, Heap, Stack, Image, Mapped file, Shareable, Page table) with committed/working set; can show heap list and,
  with its trace option, allocation call stacks when launched under VMMap (it traces VirtualAlloc/heap calls of a process it starts). Shows the D3D/driver private and
  mapped-file totals that a 40-240 MiB tool-window cost is made of; cannot name Qt objects.
- RAMMap: system-wide physical memory by use (Process private, Mapped file, Standby, Modified, Driver Locked); useful to separate private from shared/cached.
- Both work on Windows 11, no Qt knowledge needed. Attach: run on an existing process (snapshot), or launch-under for call stacks. Licence: free, closed (Sysinternals EULA). Installed: no.

### 7. UMDH and GFlags (Debugging Tools for Windows)
- UMDH takes user-mode heap snapshots with allocation call stacks and diffs two snapshots by stack: the classic way to find native heap growth with stacks.
  Needs GFlags "Create user mode stack trace database" (gflags /i <exe> +ust) for the image, then umdh -p:<pid> -f:out.txt twice and umdh a.txt b.txt.
  Needs symbols (our .pdb files, and Qt's .pdb if present in the Qt install; unverified whether Qt 6.11.2 msvc2022_64 ships pdbs).
- Sees Win32 heap allocations only (HeapAlloc/new/malloc via the UCRT heap), not VirtualAlloc or GPU driver memory directly.
- Works on Windows 11 x64. Licence: part of the Windows SDK (free). Installed: no (Windows Kits\10\Debuggers is absent). The Store WinDbg is installed but does not include umdh/gflags.
- Cost: enabling +ust slows the target heavily and raises its memory; only for a test copy.

### 8. Windows Performance Recorder / Analyzer (WPR / WPA)
- WPR (installed) records ETW traces: Heap and VirtualAlloc tracing profiles, GPU activity, CPU, Virtual Memory profile. Heap tracing is enabled per process image
  (wpr -start Heap ... with the image registered), giving allocation stacks that WPA opens as "Heap Allocations" and "VirtualAlloc" graphs; GPU video memory events via the GPU profile.
- WPA (analyzer, not installed) is required to read the .etl; it ships in the Windows Performance Toolkit of the Windows ADK (not present here) or as a Store app; unverified which route fits this PC.
- Attach: system-wide recording, no injection; targets selected at record time. Licence: part of Windows / ADK, free. Heavy but the least intrusive native-stack option.

### 9. Visual Studio Diagnostic Tools (Memory Usage)
- Shows: native heap snapshots with allocation stacks and diffs between snapshots, plus live process memory graph; requires debugging under Visual Studio.
- Installed: no. Only Visual Studio 2022 Build Tools exist (C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools, no devenv.exe); Community edition is free for individuals (licence terms from knowledge, unverified).

### 10. WinDbg (installed, Store version) as a bonus
- Open a full dump or attach: !heap -s, !address -summary (virtual memory by type), !heap -stat, plus our pdbs. With UMDH-style stack database it can show !heap -p -a for allocations.
  Useful as a no-download way to get !address -summary and per-heap totals, which break private bytes into Heap / VirtualAlloc / Image. Cannot name QML objects.
- Attach: File > Attach to process, or open a .dmp (procdump or Task Manager "Create dump file"; Task Manager is installed with Windows).

### 11. heaptrack
- Linux only (uses LD_PRELOAD); not usable on Windows. The closest Windows equivalents are UMDH, WPR heap tracing, VMMap trace and Visual Studio memory snapshots.

## What would answer the planned questions
- "What are the ~100 MiB of QML pages from the 16 device modules?": qmlprofiler (installed) recording memory + creating + pixmapcache; a Creator load of the trace is the nicer viewer.
  Native side: WinDbg !address -summary before/after opening a page (installed), or UMDH before/after (needs download).
- "What does each Direct3D 11 window cost?": RenderDoc capture per window (texture/render-target sizes) plus VMMap/RAMMap for the process bytes; WPR GPU profile as installed alternative.
- Order of value if downloads are approved: 1 Qt Creator (GUI for the profiler we already have), 2 RenderDoc, 3 VMMap, 4 Windows SDK Debugging Tools (UMDH, GFlags) and WPA, 5 GammaRay.

## Caveats
- Nothing here was downloaded, installed or run; no web pages were consulted, so licences and version support are from knowledge, unverified.
- Injection tools (GammaRay, RenderDoc) load foreign DLLs into the program; use only on a test copy, consistent with the "local, off by default, shown while on" rule.
