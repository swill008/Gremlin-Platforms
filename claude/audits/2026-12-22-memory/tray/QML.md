# Tray memory: what QML keeps alive, and what unloading would save (M-QML, 2026-12-22)

Measured by M-QML, 08:20 to 08:52 (clock times per run below). Goal: the committed memory (private bytes) of the program while it is minimized to the tray. Program: dev 2.0.7, `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`, default drawing (Direct3D 11), test copies started through `tools/memory_parts.py`'s `Run` (which starts them through `tools/test_copy.py` with `--test-home`, a fresh home under `E:\RustBuild\mem\measure\M-QML\homes\`), data copied from `E:\RustBuild\backup-2026-12-22-devinstall` by `test_copy.copy_user_data`, `program.paths` checked before any step, main window on DISPLAY5 or DISPLAY6, Minimize to tray on.

Figures are MiB (1,048,576 bytes). "Private" = private bytes (committed, Windows' PrivateUsage). "privWS" = private working set as `memory_parts.py` counts it (pages with share count 1). Every row is taken after a 30 s settle; tray rows 60 s after tray-in. "n" = repeats, "spread" = lowest to highest.

Raw files (not in git): `E:\RustBuild\mem\measure\M-QML\runs\` (`<run>.json` = every row, census answer, `window.list`, VMMap summary, `perf.memory`; `<run>.jsonl` = memory rows; `<run>-tray.mmp` = VMMap snapshots), `analysis.txt` (from `analyse.py`), `session-memory.qtd` and `session-memory.summary.txt` (QML profile). Scripts: `run_qml.py` (one copy: start, session, tray, census, VMMap, `perf.memory`), `prof_launch.py` + `prof_drive.py` (profile), `qtd_parse.py`, `analyse.py`, all in `E:\RustBuild\mem\measure\M-QML\`.

The session (every run that says "session"): Home page, then open and close Device Library, Device Mapping Editor (it opened on "VKBSim NXT SEM THQ FSM.GA"), Options and Live Log (3-6 s open, 3 s after each close), Home again, 30 s settle, tray in, 60 s.

## 0. Answer first

1. **Tool windows are already destroyed on close, not hidden.** The premise "hidden, not destroyed (qml/helpers.js:47-53)" does not hold for this build: lines 47-53 are the branch that raises a window that is still open. Closing runs `window.closing.connect` (helpers.js:103), which deletes the `_openWindows` entry (107) and calls `window.destroy()` a moment later (112). The census proves it: the QML object count after the session is exactly the count before it (4654 = 4654, n=3), and in the tray `window.list` lists only the main window. So the destroy-on-close patch has nothing to change: `res-destroy` was left identical to the deploy `res` (checked with `diff -rq`) and was not run, because it would be the unpatched run.
2. **In the tray, QML keeps 2269 objects (n=3, no spread), almost all of them the main window's frame**: the menu bar (ThemedMenuItem, MainMenuBar, ThemedMenu, MenuRowBackground, about 580 objects), the toolbar, Mode bar and footer (Button, JGToolButton, ToolButton), the message boxes (DismissibleDialog, Popup, ErrorDialog) and attached objects. No page and no tool window is left.
3. **Unloading the menu bar, header and footer in the tray (a QML-only patch, tested) cuts the tray's QML objects from 2269 to 890 (-61 %) but does not measurably lower private bytes**: 145.7 (140.9-151.2) against 147.6 (140.3-155.5), n=3 each, the spreads overlap. What it does free is about 3.6 MiB of heap allocations (process heap allocated 40.2 against 43.8, n=3, spreads 0.1) and 2.4 MiB of private working set (11.4 against 13.8, spreads do not overlap). The freed heap stays committed.
4. **The real tray cost of a session is heap that is freed but stays committed, not QML objects.** The same tray, with and without the session (census off, n=3 each): 146.7 (144.2-150.1) against 107.1 (106.6-107.5) private, so the session leaves about 40 MiB in the tray. QML objects in the tray are identical (2269) in both. The process heap: committed 132.7 (130.6-135.0), allocated 42.7 (42.6-42.8) after the session; committed 76.2 (75.8-76.4), allocated 33.8 (33.7-33.8) without it. So the session leaves about 56 MiB more committed heap of which only about 9 MiB is still in use: about 47 MiB is free heap that Windows' heap keeps committed. Across the six census runs the process heap holds 134 MiB committed with 40-44 MiB allocated: about 90 MiB committed but free (estimate: two tools, see section 4).
5. **The memory release (01 S199, `perf.memory {release:true}`) does not touch it**: private before 159.7, after 159.9 (n=2 unpatched), 161.3 and 161.4 (n=3 patched); +0.1 to +0.2.
6. **Pictures are not held in the tray**: the QML profile shows every picture's reference count back to 0 and the picture cache count 0 at the end of the session (18 picture files, largest decoded sizes add up to 80.7 MiB while they were shown).

## 1. Private memory in the tray

| What | Private MiB | privWS MiB | n | Spread (private) | Source file |
|---|---|---|---|---|---|
| Start, visible, 30 s settle (census on) | 340.0 | 163.1 | 3 | 336.1-344.0 | `runs/u1..u3.json` |
| After the session, visible, 30 s (census on) | 386.8 | 208.5 | 3 | 378.4-394.9 | `runs/u1..u3.json` |
| **Tray 60 s after the session, unpatched (census on)** | **147.6** | **13.8** (13.1-14.4) | 3 | 140.3-155.5 | `runs/u1..u3.json` |
| **Tray 60 s after the session, menu bar + header + footer unloaded (census on)** | **145.7** | **11.4** (10.9-11.7) | 3 | 140.9-151.2 | `runs/t1..t3.json` |
| Tray 60 s after the session, unpatched, census off | 146.7 | 13.2 (12.9-13.5) | 3 | 144.2-150.1 | `runs/nc-session*.json` |
| Tray 60 s, no session (tray right after start), census off | 107.1 | 9.8 (9.4-10.6) | 3 | 106.6-107.5 | `runs/nc-nosession*.json` |
| Earlier study, full data, tray, no session (for comparison) | 105.0-106.2 | 7-12 | 2 | | `../README.md` |
| User's old copy in the tray (VMMap, for comparison) | 126.6 | | 1 | | `../README.md` task facts |

The census itself costs nothing measurable: census on 147.6 (n=3) against census off 146.7 (n=3) (same session).

## 2. QML objects (census)

`qml.objects.now {top:60}` (counts every object now) and `qml.objects {since:true, top:60}` after a mark set right after the start row. Totals are the program's own totals; the per-file split adds up the 60 largest type-and-file rows only (1942 of the 2269 objects unpatched, about 85 %).

| What | Objects, unpatched | Objects, tray-unload patch | n | Spread | Source file |
|---|---|---|---|---|---|
| Visible, after start | 4654 | 4663 | 3 + 3 | 0 | `runs/u*.json`, `runs/t*.json` (`now_start`) |
| Visible, after the session (4 tool windows opened and closed) | 4654 | 4663 | 3 + 3 | 0 | `now_session` |
| Tray 60 s | **2269** | **890** | 3 + 3 | 0 | `now_tray` |
| Made since the mark and still alive in the tray | 4 (3 QSGDefaultRenderContext, 1 QQuickVector3DValueType) | 4 (same) | 3 + 3 | 0 | `since_tray` |

The 3 render contexts: made on the render thread; the census counts 2872 objects made or ended on other threads as unclassified, so whether those 3 really live on is unverified.

Tray, by QML file (unpatched, n=3, no spread): engine and attached objects 878, ThemedMenuItem.qml 416, Button.qml 96, ScrollBar.qml 70, DismissibleDialog.qml 64, ToolTip.qml 63, MainMenuBar.qml 53, MenuRowBackground.qml 52, JGToolButton.qml 50, ThemedMenu.qml 48, Popup.qml 33, ToolButton.qml 20, PointerTip.qml 20, Main.qml 17, MainPageHost.qml 13, ThemedMenuBarItem.qml 12, MainToolbar.qml 9.

Tray with the patch: engine and attached 386, Button.qml 93, DismissibleDialog.qml 64, ScrollBar.qml 56, Popup.qml 33, Main.qml 29, DebugFrame.qml 18, MainPageHost.qml 16, MainPageTitle.qml 14, ErrorDialog.qml 12. What is left is the message boxes and the page host's empty loaders. A message box (popupKind message) was open in the main window after the session in every run (`windows_after_session`); which notice it was is not read (unverified).

Session churn (made and ended between the mark and the tray, top files, u1): ThemedMenuItem.qml 1904 (menus built on open), DeviceMapMenuParts.qml 444, RigLayersPanel.qml 404, LiveLogTrace.qml 382, MenuRowBackground.qml 238, DeviceMapChipsSide.qml 167, LibraryBindings.qml 150; all of them ended (alive 0).

## 3. The tray-unload experiment (QML only, no build)

Patched copy: `E:\RustBuild\mem\measure\M-QML\res-trayunload` (a copy of the deploy `res`; only `qml/Main.qml` changed), used through `GREMLIN_RESOURCE_DIR`. The change: the main window's `menuBar`, `header` and `footer` each became a `Loader { active: !_root.trayed; sourceComponent: ... }`, and the four lines that read `_toolbar` and `_modeBar` from outside (Main.qml:88, 104-105, 774) read them through the header loader's item with a fallback. Pages already unload in the tray (01 S87, `MainPageHost.qml:51` and the `_configLive` loaders), so nothing more was needed for pages. No QML error in any patched run's `logs/qt.log`.

Not tested: coming back from the tray (the bars are rebuilt then; how long that takes and whether the menu shows the right state); Help's menu reveal (`MainHelp.qml:77,231` reads `_root.menuBar`, which would be the Loader, not the menu bar); the window's minimum width while trayed (falls to the fixed 1300 dp while the header is unloaded).

| What | Unpatched | Tray-unload patch | Difference | n | Source file |
|---|---|---|---|---|---|
| Tray private, MiB | 147.6 (140.3-155.5) | 145.7 (140.9-151.2) | -1.9, spreads overlap: no measurable saving | 3 + 3 | `runs/analysis.txt` |
| Tray privWS, MiB | 13.8 (13.1-14.4) | 11.4 (10.9-11.7) | -2.4, spreads apart | 3 + 3 | `runs/analysis.txt` |
| QML objects in the tray | 2269 | 890 | -1379 | 3 + 3 | `runs/analysis.txt` |
| Process heap allocated, MiB | 43.8 (43.7-43.9) | 40.2 (40.1-40.2) | -3.6 | 3 + 3 | `perf.memory {breakdown}` |
| Process heap committed, MiB | 134.4 (131.9-135.9) | 134.2 (133.2-134.6) | none | 3 + 3 | `perf.memory {breakdown}` |
| VMMap total private, MiB | 143.9 (136.5-151.7) | 142.1 (137.3-147.6) | within spread | 3 + 3 | `runs/*-tray.mmp` |
| VMMap Heap | 93.3 (90.7-98.5) | 92.5 (89.9-94.7) | within spread | 3 + 3 | same |
| VMMap Private Data | 32.3 (27.4-35.0) | 31.3 (26.2-34.6) | within spread | 3 + 3 | same |
| VMMap Image (private) | 9.5 | 9.5 | none | 3 + 3 | same |
| VMMap Thread Stack | 8.8 | 8.8 | none | 3 + 3 | same |

Reading: the frame's QML objects are worth about 3.6 MiB of heap, but freeing them while hidden does not give the memory back to Windows, because the heap keeps the freed blocks committed (section 4). On its own this patch is not worth a spec change for private bytes; it would only count together with a heap give-back.

## 4. Where the tray's private bytes are: heap committed but not in use

| What | Private / committed MiB | Allocated (in use) MiB | n | Spread | Source file |
|---|---|---|---|---|---|
| Process heap, tray, after the session (census on, both variants) | 134.3 committed | 40-44 | 6 | committed 131.9-135.9 | `perf.memory {breakdown:true}` in `runs/u*.json`, `runs/t*.json` |
| Process heap, tray, after the session, census off | 132.7 committed | 42.7 | 3 | committed 130.6-135.0, allocated 42.6-42.8 | `runs/nc-session*.json` |
| Process heap, tray, no session, census off | 76.2 committed | 33.8 | 3 | committed 75.8-76.4, allocated 33.7-33.8 | `runs/nc-nosession*.json` |
| VMMap Heap + Private Data, tray, unpatched (taken before the breakdown) | 125.6 | | 3 | Heap 90.7-98.5, Private Data 27.4-35.0 | `runs/u*-tray.mmp` |

- Estimate: the process heap holds about 80-90 MiB that is committed (counted in private bytes) but not allocated. Two tools agree on the order but not exactly: VMMap (before the breakdown) shows Heap + Private Data 125.6 MiB; the program's own heap walk shows 134 MiB committed and 44 allocated. That Private Data is heap is an assumption (large heap blocks are separate VirtualAlloc regions that VMMap may list as Private Data): unverified.
- The session adds about 56 MiB committed heap (132.7 against 76.2) but only about 9 MiB allocated (42.7 against 33.8), n=3 each, spreads under 5 MiB committed and 0.2 allocated. Without a session the heap still holds about 42 MiB committed but free (76.2 against 33.8). What the 9 MiB still in use is (for example the QML engine's cached compiled files of the windows that were opened) is unverified.
- Measuring side effect: `perf.memory {breakdown:true}` raised private bytes by 9-24 MiB in every run (tray row 147.6 mean, `perf.memory {release}` read just after the breakdown 159.7 mean, n=2 unpatched; 145.7 against 161.3, n=3 patched). Any figure taken after a breakdown call is too high; every tray figure in this file was taken before it.

## 5. The QML profile (start-up and the session)

One run, n=1: `qmlprofiler` with the memory preset (memory, pixmapcache, creating, compiling; the profiler set only, `--qml-debug=profiler`), 66 s from start to `program.exit`, same session, test copy with the user's data at `homes\prof`. The copy ran off-screen (the launch path gives no `--test-screen`), so nothing was drawn and there was no tray; creation, compiling and the picture cache still run off-screen. Recording: `runs/session-memory.qtd` (19.7 MB, 271,065 ranges); summary `runs/session-memory.summary.txt`.

Tool problems found (not fixed; tools are not mine to change in this job):
- `tools/qml_profile.py launch` passes `--force`, which Qt 6.11.2's qmlprofiler refuses ("Unknown option 'force'"), so it writes an empty file. It also starts the copy with no `GREMLIN_RESOURCE_DIR` and no working folder, and the program then cannot find `qml/Main.qml`. `prof_launch.py` reuses the tool's own command without `--force`, with the deploy `res` and the app folder as working folder.
- `tools/qtd_summary.py` reads event fields as XML attributes; qmlprofiler 6.11.2 writes them as child elements (`<type>`, `<filename>`, `<details>`), so every table comes out empty. `qtd_parse.py` reads the child elements (same self-time method).

Creation cost per QML file (self time, all creations in the run, top rows): VkbRigFace.qml 365.5 ms (50 creations), unknown file 288.3 ms, Label.qml 214.8 ms (2156), ThemedMenuItem.qml 80.7 ms (5364), Main.qml 32.9 ms (159.7 ms including children), RigOptionsPanel.qml 26.2 ms, DeviceMapCard.qml 20.5 ms, StatusPane.qml 16.5 ms, DeviceMapCanvas.qml 14.8 ms (408.5 ms including children), Button.qml 13.0 ms (1150). Total creation self time 1310 ms over 28,097 creations.

Compile cost (self time, once per file): VkbRigEditor.qml 52.6 ms (359.3 ms including what it pulls in), RigLayersPanel.qml 37.9, Main.qml 33.1 (669.9 including), ListAppearancePanel.qml 27.4, OutputModuleView.qml 26.9, DialogDeviceMappingEditor.qml 23.6 (346.1 including), WindowDeviceLibrary.qml 20.8 (269.1 including). Total compile self time 1761 ms over 261 files.

Pictures (picture cache): 18 files; the 10 device photos are 1187x1447 to 1756x1170, 6.6-10.3 MiB each decoded (w x h x 4 of the largest size seen), 80.7 MiB together; 2-4 loads each. At the end of the session every picture's reference count and the cache count are 0. The pictures are therefore not what the tray keeps; they are part of what the Device Mapping Editor and Home cost while shown (see `../README.md` option C).

QML JavaScript heap: net 9.0 MiB of heap pages and 4.4 MiB of small items over the run (no large items).

## 6. What this means for the tray target

- QML objects in the tray: at most about 3.6 MiB of heap in use (the frame) and nothing from tool windows, pages or pictures. Unloading the frame frees that 3.6 MiB inside the process but does not lower private bytes on its own.
- The lever is the heap: about 47 MiB of freed-but-committed heap left by an ordinary session (about 42 MiB more without one), and about 80-90 MiB in all (estimates, section 4). Ideas to test next (none tested here, all unverified): give freed heap back to Windows on tray-in (for example `HeapCompact` on the process heap, or the C runtime's `_heapmin`), or run the program on Windows' segment heap (a manifest setting, `heapType` `SegmentHeap`, which decommits freed memory sooner); together with the frame unload above. The segment heap can be tried without a build only through a per-program Windows registry setting, which changes system settings and needs the user's OK.
- Trimming the QML engine's cache of compiled files on tray-in (`QQmlEngine::trimComponentCache`) might return part of the 9 MiB still in use after a session (unverified).

## Clock times

| Run | Start | End | What |
|---|---|---|---|
| u1 | 08:22:04 | 08:24:41 | unpatched, census, VMMap |
| u2, t1 | 08:26:03 | 08:29:14 | unpatched / tray-unload |
| u3, t2 | 08:30:03 | 08:33:15 | unpatched / tray-unload |
| t3 + profile | 08:34:29 / 08:35:5x | 08:37:37 / 08:37:05 | tray-unload / qmlprofiler |
| nc-session, nc-nosession | 08:37:42 / 08:37:48 | 08:40:48 / 08:40:21 | census off |
| nc-nosession-2, nc-session-3 / nc-nosession-3 | 08:40:39 / 08:43:12 | 08:43:12 / 08:46:18 / 08:45:46 | census off repeats |
| nc-session-4 | 08:47:10 | 08:50:18 | census off repeat |

One slip: at 08:40:45 three of my copies ran for about 15 s (a repeat pair was started before nc-session had ended); the newest (nc-session-2) was stopped by its own pid at once and is not used.
