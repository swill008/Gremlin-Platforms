# Memory audit: what uses Gremlin-Platforms' memory (2026-12-22)

Front page of the 2026-12-22 memory study of 2.0.7. Written by W-WRITE from the files in this folder; where they disagree, the independent check in `VERIFY.md` wins. Every figure was measured on test copies of the same code as the installed 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\`), started in test mode with a copy of the user's data, unless it is marked "estimate" or "unverified". Figures are in MiB (mebibytes of 1,048,576 bytes; Task Manager writes these as MB). "Private" is private bytes (Windows' PrivateUsage: memory only this program has committed). "privWS" is the private working set (the part of that memory that is actually held in RAM), counted by the tool from page share counts, not Windows' own counter. "n" is the number of repeats; the spread is the lowest to highest value.

| File | What it holds |
|---|---|
| `RECIPE.md` | How to start a safe test copy on a side screen, the safety proof from code, the tool's command lines, first proof runs |
| `GPU.md` | Which graphics card drives which screen, graphics card memory of the user's running copy |
| `OWNERS.md` | Code read: which parts of the program could hold memory (pictures, windows, logs, Python, threads, graphics) |
| `M1-graphics.md` | The graphics share: eight drawing setups, three repeats each |
| `M2-windows.md` | Every page and tool window: cost while open and what stays after closing |
| `M3-data.md` | The user's data: full, empty, and full minus one part at a time |
| `M4-growth.md` | 15 minutes of fake stick input at 550 events a second, then in the tray |
| `VERIFY.md` | The independent re-measure (V-CHECK) and a safety finding |

## Safety finding first (from VERIFY.md, section 0)

The first version of the tool copied the user's `configuration.json` unchanged, and that file points every folder setting at the real `C:\Users\Stacie\Gremlin Platforms` folder. Test copies started through it (A-TOOL, M1, M2, M4) therefore read the real profile and wrote into the real folder: one cleared the real Live Log file (`logs\logs.txt`), copies wrote lines to the real `logs\system.log`, three fake test sticks (ids starting `7E570001`, `7E570002`, `7E570003`) were added to the real `device library\library.json`, and the Elite Dangerous plugin was switched off in the real `plugins\plugins-state.json` (the last one is likely a test copy, unverified). Screen Saver Mode is now off in the real `configuration.json`; whether the user or a copy did that is unverified. Only M3's patched copy of the tool and V-CHECK's runs rewrote the paths, and they wrote nothing into the real folder. Nothing has been repaired. The user decides whether to restore these files from `E:\RustBuild\backup-2026-12-21-release`. `tools/memory_parts.py` `prepare_home` must rewrite every path under the real data folder (M3's patch) before the tool is run again.

## 1. What uses the memory, in plain words

A fresh start with the user's data, the main window visible and idle, settles at about 344 MiB of private memory after about 30 seconds (it starts near 400 and lets about 55 go in the first 20 seconds). About 240 MiB of that exists only while the window is visible: it is the drawing machinery (Qt's Direct3D 11 drawing, the graphics card driver's working memory and the screen buffers) together with the visible pages that are built from the user's device modules. When the window hides to the tray, the program lets all of it go and falls to about 105 MiB, and it builds it again when the window comes back. Of the remaining 105 MiB, the program itself with no data (Qt, the program code's own memory, the Python runtime that is loaded at every start) is about 61 MiB with no window at all and about 94 MiB hidden in the tray (two different measurements, not reconciled), and the user's data costs only about 11 MiB while hidden (n=1). The user's data looks expensive on screen (about 107 MiB more than an empty home) because nearly all of it is the visible pages drawn for the 16 device modules; the 29 pictures are only about 9 MiB of that at start, but about 59 MiB while the Device Mapping Editor is open. Each tool window costs 40 to 110 MiB while it is open (the Device Mapping Editor 180 to 240), almost all of which is given back when it closes, because every window has its own drawing surface and about 72 threads. The logs, the history, the search index, the plugins and stick input do not use any measurable memory: 15 minutes of input at 550 events a second added 0.2 MiB. The program already uses Qt 6 (6.11.2), so moving to Qt 6 is not an available saving. The user's running copy (568 MiB at 03:51) is higher than any test copy after heavy use (460 to 470 MiB); the last 70 to 100 MiB is not explained yet.

## 2. The parts

| Part | Private MiB | privWS MiB | Confidence | Source |
|---|---|---|---|---|
| Program with no data, no window (off-screen start) | 61.1-61.2 (n=2) | not recorded | measured, not re-checked | `RECIPE.md` |
| Program with no data, hidden in the tray, 30 s settle | 94.4 (n=1) | not recorded | measured once | `VERIFY.md` |
| User's data while hidden (full 105-106 minus empty 94.4) | about 11 | not recorded | measured once (the empty side is n=1) | `VERIFY.md` |
| Full data, hidden in the tray, 30 s settle | 105.0-106.2 (n=2) | 7-12 (M1 n=3 at 20 s; M4 n=1 at 23 s) | CONFIRMED by V-CHECK | `VERIFY.md`, `M1-graphics.md`, `M4-growth.md` |
| Visible window: drawing plus the pages built from the data (visible idle minus hidden) | about 239 (n=2, spread under 2) | about 150 (derived: 164 minus about 11) | CONFIRMED by V-CHECK | `VERIFY.md` |
| ... of which the user's data on screen (full minus empty, visible) | about 107 (full 343-345 n=3, empty 237 n=1; M3: 344 vs 232, n=3) | 62 (n=3) | CONFIRMED by V-CHECK | `VERIFY.md`, `M3-data.md` |
| ... of which the modules folder (16 device folders) | about 99 (n=3) | about 52 (n=3) | measured, not re-checked | `M3-data.md` |
| ... of which the 29 pictures, at start | about 9 (n=3, ranges nearly touch) | none shown | measured, borderline | `M3-data.md` |
| Fresh visible idle, full data, default Direct3D 11 (D3D11), 30 s settle | 343-347 (many runs, spread under 4) | 164-166 | CONFIRMED by V-CHECK | `VERIFY.md`, `M1-graphics.md`, `M3-data.md` |
| Start peak, first 3 s (falls to about 347 within 20 s) | 400.5-402.8 (n=4) | 219-220 | measured, consistent with V-CHECK | `M2-windows.md` |
| Device Mapping Editor while open | +180 to +241 (M2 n=3 at 3 s; V-CHECK 183 and 214 at 30 s, n=1 each) | +136 to +154 | CONFIRMED by V-CHECK (size) | `M2-windows.md`, `VERIFY.md` |
| ... of which the pictures while the editor is open | about 59 (n=3, ranges do not overlap) | about 26 | measured, not re-checked | `M3-data.md` |
| Any other tool window while open | +40 (About) to +110 (Configure Output) | +14 to +43 | measured (n=3; 11 windows n=1) | `M2-windows.md` |
| Left after the editor's first close | +39 (n=1) | not recorded | measured once; a repeating leftover per open is not shown | `VERIFY.md` |
| After 3 rounds of every page and 14 windows (13 s settle, an upper bound) | 462-469 (n=3) | 258-272 | measured, not re-checked | `M2-windows.md` |
| Growth with stick input, 15 min at 550 events/s | +0.2 (30 samples, n=1 run) | falls slightly | CONFIRMED from raw by V-CHECK | `M4-growth.md`, `VERIFY.md` |
| Logs, history, search index, plugins, other profiles, tester | under 4 (within spread, n=3) | under 4 | measured, not re-checked | `M3-data.md` |
| Graphics card memory of the user's copy (video memory, mostly not in private bytes) | 195 (167 dedicated, 21 shared; 3 samples, spread 0) | n/a | measured, not re-checked | `GPU.md` |
| Graphics driver program files in the user's copy (shared, file-backed, not private) | about 290 (NVIDIA and AMD) | n/a | measured once | `GPU.md` |
| The user's running copy | 538.5 (03:11), 568.1 (03:51) | 302 (task text, not re-read) | measured once each | `GPU.md`, `VERIFY.md` |
| Still unexplained in the user's copy | about 70-100 | unknown | unverified | `VERIFY.md` |

Things that move the numbers (all from `M1-graphics.md`, n=3): window size (a 2953x1789 pixel window starts at 540 against 347 for 1643x997), the drawing setup (start: software 154, D3D11 347, OpenGL 457, D3D12 525), and the settle time after a step (tray rows read 200-212 at 13 s, 113-115 at 23 s, 105 at 30 s, so every "after hiding" or "after closing" row with less than 30 s settle is an upper bound).

## 3. Fix options, biggest saving first

Effort figures quote `claude/timings.md` "Rules of thumb" and name the kind; "end build" is its row of 2026-12-21 (End build, 12 min) and "dev install" its row of 2026-12-21 (Dev install, 2 min). Today's measuring agents took 17-27 minutes each by their own clock times; `timings.md` has no "memory measurement" kind yet.

**Option A. Nothing to build: hide the window to the tray when it is not in use.**
- What it is: the tray release that already exists (01 S87, S199). Hiding drops a visible idle copy from about 344 to about 105 MiB and releases everything drawn, both graphics drivers included; showing it again builds it back.
- Saves: about 240 MiB while hidden (CONFIRMED, n=2 at 30 s).
- Risk or behaviour change: none; it is today's behaviour.
- Spec: 01-app-shell S87, S199 (unchanged).
- Effort: none.

**Option B. A setting to draw with the processor instead of the graphics card ("software drawing", on or off).**
- What it is: start Qt with its software drawing backend (`QT_QUICK_BACKEND=software`) when a new Options setting is on; the default stays Direct3D 11.
- Saves (measured, n=3, M1): visible idle 154 against 347 (about 190 MiB); with three tool windows open 303 against 759 (about 455 MiB); after closing them 231 against 410 (about 180 MiB). Costs more when hidden: software keeps its memory in the tray (153 at 30 s n=1, 227 at 20 s n=3) against 105 for Direct3D 11, so a user who keeps the program in the tray loses about 50-120 MiB.
- Risk or behaviour change: drawing moves to the processor; its speed and processor load were not measured (unverified), and the 01 S205 response limits must hold. How it looks (text, smoothing, transparency effects) was not compared (unverified). Qt picks the backend once per start, so the setting would apply after a restart (unverified for this program). A new feature through the spec.
- Spec: 01-app-shell, a new statement next to S87/S199 and a new Options row; Help.
- Effort: about 25-30 min end to end: one Opus feature agent 10-16 min (timings.md: agent fix / feature / docs, Opus new feature) with a spec and Help agent at the same time 3-8 min (timings.md: agent fix / feature / docs), end build 12 min, dev install 2 min. A speed and look check: no timing data; rough guess 10 min.

**Option C. Make the Device Mapping Editor's pictures smaller in memory.**
- What it is: give the five picture items that load at full size a `sourceSize` capped at their shown size times the screen's pixel ratio (`VkbRigFace.qml:228`, `VkbRigEditor.qml:1099`, `DialogConfigureModule.qml:685`, `OutputModuleView.qml:713`, `Xbox360Face.qml:37`, as `StatusCard.qml:262` already does), and replace the editor's fixed 4000-pixel limit (`RigDrawItem.qml:24`, none of the user's pictures reach it) with a limit based on the screen.
- Saves: the upper bound is about 59 MiB while the editor is open and about 9 MiB at start (measured by removing all 29 pictures, n=3). What capping would save is an estimate, unverified: about 5 MiB per 1728x1152 picture shown in a 600x400 area.
- Risk or behaviour change: pictures drawn from a smaller copy can look softer when zoomed in; the 4000-pixel change alters what the editor shows when zoomed, a spec decision for the user. Print and export keep the original (`fullResolution`).
- Spec: 07-device-mapping-editor S124 (the 4000-pixel rule) and S140; 03-modules gap 44 (tray release of card pictures, still open).
- Effort: one agent fix 3-8 min (timings.md: agent fix / feature / docs) plus a spec question first if S124 changes; end build 12 min and a measuring run (no timing data; 17-27 min today) to prove the saving.

**Option D. Find out why the modules cost about 90 MiB on screen (investigation, no fix yet).**
- What it is: the modules folder holds 0.1 MB of non-picture files yet adds about 90 MiB while visible (about 6 MiB per device folder) and only about 11 MiB when hidden, so it sits in what the visible pages build per device, not in data. Which page or item holds it is unverified.
- Saves: unknown until traced.
- Risk or behaviour change: none (read and measure only).
- Spec: none until a fix is chosen.
- Effort: a read-only scout 1-4 min (timings.md: read-only scout) and a measuring run with modules added one at a time (no timing data; 17-27 min today).

**Option E. Explain the user's copy's last 70-100 MiB (investigation).**
- What it is: test copies never went above about 470 MiB; the user's copy is at 568. Not yet covered: its window on DISPLAY1 at its own size, both graphics drivers loaded at once (its AMD device is unexplained: its window is on an NVIDIA screen), real devices and a real Run with actions, the Python runtime's own size, and 6.5 hours of uptime. It rose 30 MiB in 40 minutes while M4 showed no growth under fake input; the cause is unverified.
- Saves: unknown.
- Risk: none (measuring only; the user's copy may be read only with Get-Process, never attached to).
- Spec: none.
- Effort: no timing data; rough guess 20-30 min for one measuring agent.

**Option F. Pin the graphics card or avoid the AMD driver (recommend doing nothing).**
- What it is: Qt already draws on the NVIDIA card (adapter 0) by default; forcing it changes nothing (346 against 347). The AMD driver loads only when a window is on an AMD screen (DISPLAY5 or DISPLAY6). Forcing the AMD card costs more (374 private, privWS 319 against 166).
- Saves: nothing measured; the cost of the second driver in private memory was not isolated.
- Risk: none if left alone. Spec: none. Effort: none.

**Option G. Trim the working set after a tool window closes (small).**
- What it is: call the existing `gremlin_ui_trim_working_set()` (today only used for the tray) after a tool window is closed.
- Saves: lowers the RAM held (working set), not private bytes; estimate tens of MiB of RAM, unverified. The pages come back when touched.
- Risk: a short slowdown the next time the released pages are used.
- Spec: 01-app-shell S199 (adds a step to the release).
- Effort: one Rust agent fix without cargo 1-4 min (timings.md: agent fix / feature / docs, 2026-12-21 note), then end build 12 min.

**Option H. Small parts (recommend doing nothing).**
- The Qt message list (20,000 lines, estimate 2-4 MiB), the system log list (estimate 1-3 MiB), thread stack size (estimate under 10 MiB, risk of stack overflow), the Python runtime (`python313.dll` is loaded at every start even with no scripts, M3 n=27; its size was not measured). None was shown to matter; measure the Python runtime under option E before deciding.

Not worth it (measured, M1 n=3): Direct3D 12 (525 at start, 1,409 with three windows), OpenGL (457, keeps 320 when hidden) and Vulkan (446, n=1) all use more than the default Direct3D 11.

## 4. Upstream comparison (checked with git in `E:\RustBuild\wt\act-stage2`, remote `upstream`)

Upstream R13 (`upstream/r13`, last commit 2021-11-27) is the old PyQt5 widgets program with no Qt Quick scene graph, so most of this does not apply to it. Upstream develop (`upstream/develop`, last commit 2026-11-23) is a PySide6 Qt Quick program.

| Option | What upstream did |
|---|---|
| A. Tray | R13 has a minimize-to-tray setting (`gremlin/config.py:410`). Develop hides the window (`gremlin/ui/system_tray.py:273`, `self._window.hide()`) but has no graphics release or working-set trim (no `setPersistentGraphics`, `releaseResources` or `SetProcessWorkingSetSize` anywhere). Ours goes further. |
| B. Software drawing | Upstream forced it from 2022 (`1c8de9444` 2022-05-14, kept on `upstream/r14` `jg_qml.py:162`, "to prevent flickering on variable refresh rate displays"), replaced it with forced OpenGL on 2025-11-30 (`691ac2033`), and commented that out on 2026-01-06 (`7a495b4a7` "Disable old Qt setup aspects which may no longer be required"), so develop uses Qt's default today. It never had a setting to choose. |
| C. Pictures | Develop sets `sourceSize` only on icons (`style/qml/Kobold/Composites/ActionRow.qml:64`, `Foundation/AppIcon.qml:24`). Upstream has no Device Mapping Editor (no match for it in develop). |
| D, E. Investigation | Upstream's memory work is on leaks in its Python layer: `02a280e80` (2026-10-24) "Work around PySide6 memory leak" (a factory so objects QML creates get a parent and are freed; PYSIDE-1407; studied in `claude/plans/memory-qml-factory.md`), `9602a510c` (2026-10-24) objects released on profile load, `66bb24777` (2026-10-25) selection models reused, `9fb7147b3` (2026-10-26) "Reduce memory usage spikes and gc" (`gc.collect()` after a profile load, a new `ObjectLoader.qml`), `d3f55d9b9` (2026-10-26) leaky vJoy calls made once. Our program is Rust and C++ with no PySide6, so the PySide6 leak does not apply; our release step (01 S199) already does the JavaScript collection and component cache trim. |
| F. Graphics card | Develop sets no adapter (no `QT_D3D_ADAPTER_INDEX`); same as ours. |
| G. Trim after close | Not in upstream (no working-set call in develop). |
| H. Small parts | Not compared (upstream is a Python program; its log and thread setup were not checked). |

## 5. The reusable measuring tool, and a trace proposal

`tools/memory_parts.py` (507 lines, standard library and ctypes) starts one test copy in test mode with its own temporary home, optionally with a safe copy of the user's data (`--data-from`), places it on a side screen, runs a list of steps through the control pipe (open and close windows, change pages, tray in and out, fake stick input at a set rate) and writes one JSON line per step: private bytes, private working set, handles, threads, loaded modules and graphics driver modules, and the screen of every window. Options choose the drawing setup (`--rhi`, `--adapter`, `--software`). Command lines are in `RECIPE.md`. Before its next use it needs two changes: rewrite every real data-folder path in the copied configuration (the safety finding above), and a default settle of 30 s instead of 3 s (section 2).

Proposal only, not approved and not built: following the rule in 01 S205 for reusable measuring tools, add a **Memory** row to the trace (Debug › Live Log › Trace, under Timing next to Response Times), unticked by default, with "off means off" (nothing read or kept unless tracing is on and the row is ticked). It would read the program's own process (no test copy needed) and write one line per window open, window close, page change and tray in or out, 30 seconds after the step: private bytes, private working set, handles, threads and the change since the step before, plus the graphics card memory per card and whether the NVIDIA and AMD drivers are loaded. That would show on the user's own copy which window or page leaves memory behind and where the unexplained 70-100 MiB comes from (option E). Effort if approved: one Opus feature agent 10-16 min (timings.md: agent fix / feature / docs, Opus new feature) with a spec and Help agent 3-8 min at the same time, then end build 12 min.
