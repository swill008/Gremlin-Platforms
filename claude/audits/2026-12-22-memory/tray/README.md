# Tray memory study: what the program holds while minimized, and how to cut it (2026-12-22)

Written by M-REPORT from the six reports in this folder (09:13 to 09:20). Goal set by the user on 2026-12-22: lower the memory the program keeps while it is minimized to the tray (the user has Minimize to tray on), and secondly while it is shown. The measure is committed memory ("private bytes": memory Windows has promised to this program alone, whether it sits in RAM or not), not the working set (the part held in RAM). Figures are MiB (mebibytes, 1,048,576 bytes). "privWS" is the private working set. "n" is the number of repeats; a range is lowest to highest. "Estimate" and "unverified" mark anything not measured directly. Nothing in the program was changed by this study.

| File | Agent | What it measured |
|---|---|---|
| `USER.md` | M-USER | The user's own running copy (dev 2.0.7), shown and then in the tray, read only (n=1) |
| `BASELINE.md` | M-BASE | The Qt floor: Qt's own `qml.exe` with a bare window and with controls, drawn by the graphics card and by the processor (n=3) |
| `HEAP.md` | M-HEAP | Which code holds the heap, shown and in the tray, from Windows Performance Recorder (WPR) heap snapshots (n=2-3) |
| `PRIVATE-DATA.md` | M-PRIV | Who owns VMMap's "Private Data" in the tray, with two cause tests (n=3) |
| `QML.md` | M-QML | What QML (Qt Modeling Language, the language of the program's windows) keeps alive in the tray, and an unload test (n=3) |
| `SWITCHES.md` | M-SWITCH | Ten start settings, tray and shown (n=3 each) |

The earlier study of the same day is `../README.md`. Raw files are under `E:\RustBuild\mem\measure\` (one folder per agent), not in git.

**A correction to the starting facts.** Tool windows are destroyed when they close, not hidden: `qml/helpers.js:47-53` is the branch that raises a window that is still open, and closing deletes the window from the open list and destroys it (`helpers.js:103-112`). M-QML proved it: the QML object count is the same before and after opening and closing four tool windows (4,654 both times, n=3), and in the tray only the main window exists.

## 1. The tray (primary)

### 1.1 Totals

| State | Private MiB | privWS MiB | n | Source |
|---|---|---|---|---|
| User's copy, 60 s in the tray, about 3 min after start (no session) | 103.8 (VMMap); 107.6 (the program's own `perf.memory`) | 7.7 | 1 | `USER.md` |
| Test copies with the user's data, tray straight after start | 105.0-109.3 (three agents agree) | 9.4-15.4 | 3+3+3 | `SWITCHES.md`, `QML.md`, `PRIVATE-DATA.md` |
| Test copy with no data, tray | 94.4 | not recorded | 1 | `../README.md` |
| Test copies after a session (Device Library and Device Mapping Editor, or four tool windows, opened and closed) | 144.2-150.1 and 153.0-155.0 (two agents, different sessions) | 13.2-16.2 | 3+3 | `QML.md`, `HEAP.md` |
| User's previous copy in the tray, after a day of use | 126.6 | not recorded | 1 | `USER.md` |
| Qt floor with no graphics device (`qml.exe`, drawn by the processor, hidden) | 32.2 (bare window), 38.1 (controls, menu bar, 200-row list) | 13.3-18.4 | 3 | `BASELINE.md` |
| Qt floor with the graphics device kept (`qml.exe`, Direct3D 11, hidden or minimized) | 143.6-150.8 | 34.0-42.6 | 3 | `BASELINE.md` |

The tray release already in the program (01 S87, S199) is what makes the tray cheap: going to the tray drops the user's copy from 371 to 104 MiB (about 268 MiB) and destroys the graphics device, so the graphics driver's memory goes too. Plain minimizing (Minimize to tray off) releases nothing: 344.6 against 344.8 visible (n=3, `SWITCHES.md`), and a bare Qt window minimized or hidden also keeps everything (`BASELINE.md`). Nothing more is released after the first minute in the tray (60 s and 5 min agree within 0.4 MiB, `USER.md`; 60 s and 180 s within 0.05 MiB of live heap, `HEAP.md`). The right floor for the tray is therefore the floor with no graphics device, about 32-38 MiB, because our tray has already given the device back.

### 1.2 By memory type, against the floor (VMMap, MiB)

| Type | User's copy, fresh tray | Test copies, fresh tray | Test copies after a session | User's previous copy | Floor, no graphics device | Gap (user's fresh tray minus floor) |
|---|---|---|---|---|---|---|
| Heap | 61.0 | 65.6-66.6 | 90.7-98.5 | 77.5 | 4.7-9.4 | +52 to +56 |
| Private Data (memory asked of Windows directly) | 23.9 | 29.0-29.1 | 27.4-35.0 | 30.0 | 13.0-13.1 | +11 |
| Image private (program files' own changed pages) | 9.8 | about 9.5 (after-session runs) | 9.5 | 9.8 | 2.6-3.2 | +7 |
| Thread stacks | 9.1 (32-34 threads) | about 8.8 | 8.8 | 9.2 | 8.2-8.3 | +1 |
| Total | 103.8 | about 106-108 | 136.5-151.7 | 126.6 | 28.4-34.0 | +70 to +75 |

Sources: `USER.md`, `PRIVATE-DATA.md` section 2, `QML.md` section 3, `HEAP.md` section 1, `BASELINE.md`. The heap is the gap: about three quarters of it on a fresh tray, and nearly all of the growth after a session (+25 to +32 MiB of Heap and +3 to +6 of Private Data between the fresh and after-session test copies).

### 1.3 The heap in the tray, by owner

| Part | MiB | n | How measured | Source |
|---|---|---|---|---|
| **Free space the heap keeps committed**, fresh tray | about 26-33 by VMMap (Heap minus in use); about 39-43 by the program's own heap walk | 1+3+3 | `perf.memory` breakdown and VMMap; the two tools are not reconciled | `USER.md`, `PRIVATE-DATA.md`, `QML.md` |
| **Free space the heap keeps committed**, after a session | about 48-56 by VMMap and the debugger's free-block count (47.8-51.3); about 90 by the heap walk | 3+3 | same, plus `cdb !heap -s` | `HEAP.md`, `QML.md` |
| **In use**, fresh tray | 33.3-35.3 | 1+3+3 | heap walk ("allocated") | `USER.md`, `PRIVATE-DATA.md`, `QML.md` |
| **In use**, after a session | 42.6-42.8 (the session leaves about 9 MiB more in use; its owner is unverified) | 3 | heap walk | `QML.md` |
| ... fonts: an app font file held by a QML `FontLoader` (2.00), font file data held for DirectWrite (Windows' text drawing, 1.06), font engines' metric and kerning tables | 5.5-5.9 | 2 | WPR heap snapshots, after a session | `HEAP.md` |
| ... QML type system and compiled files (27,000-33,000 small allocations) | 5.0-5.4 | 2 | same | `HEAP.md` |
| ... QML's JavaScript engine (V4), the parts it allocates from the heap | 3.4-3.7 | 2 | same | `HEAP.md` |
| ... our own data: device library 1.3-1.6, profile XML tree 1.2, search index 0.3-0.6, rest 0.3 | 3.2-3.8 | 2 | same | `HEAP.md` |
| ... our stall-report name cache, only after a "not responding" stall (none in the user's log, so probably absent there; unverified) | 3.6-4.2 (plus about 1 of block overhead, estimate) | 2 | same | `HEAP.md` note 1 |
| ... other (Qt drawing leftovers incl. a 0.25 icon picture, Qt Quick 0.5, Windows libraries, drivers 0.2) | about 1.4 | 2 | same | `HEAP.md` |
| ... made in the first 1-3 s of start, before tracking could begin (Qt, Python and early program start-up) | about 15-24 (estimate: in-use total minus tracked) | - | not tracked | `HEAP.md` section 3 |

The two font allocations are probably the program's icon font, `bootstrap-icons.otf` (1.06 MiB on disk, loaded from `qrc:///BootstrapIcons` by `qml/BootstrapIcons.qml`), held once as Qt's read buffer and once as DirectWrite's copy; the 1.06 MiB allocation matches the file's size exactly, but the link is unverified. The program names 37 icons from that font (`qml/BootstrapIconsNames.qml`).

Pictures, the graphics driver and Qt's drawing machinery are fully released in the tray (pictures 18.3-18.9 shown to 0.3, drivers 17.8-18.1 to 0.2, `HEAP.md` 2b; every picture's reference count back to 0, `QML.md` section 5). Giving the free heap back was tried twice and failed: the C runtime's `_heapmin` (HeapCompact) changed private bytes by 0.0 (n=2, `HEAP.md`), and the program's own release (`perf.memory {release:true}`) changed it by +0.1 to +0.2 (n=5, `QML.md`; n=3, `PRIVATE-DATA.md`). The debugger shows the heap's fragmentation rising from 20-23 % shown to 38-39 % in the tray, which fits freed space scattered between live blocks, but that this is why it cannot be returned is unverified.

### 1.4 Private Data in the tray, by owner (`PRIVATE-DATA.md`, n=3)

| Owner | MiB | privWS MiB | How proven |
|---|---|---|---|
| Font tables held for Qt's DirectWrite font database: four or five 4 MiB blocks with Microsoft, Chinese and Japanese font data (YuGothic and others) | 18.7-18.9 | 0.0 | content read; started with Qt's GDI (Graphics Device Interface) font database instead, the blocks are gone |
| QML's JavaScript engine (V4): script stack 4.26, garbage-collector stack 2.01, object heap 3.06-3.12 (1.72 live) | 9.33-9.39 | 0.04 | the two stacks shrink to the size asked for with Qt's stack-size settings |
| Graphics driver block | 0.28 | 0.0 | block type |
| Windows thread blocks, hooks, small blocks | about 0.6 | about 0.15 | not traced |

None of it is in RAM in the tray (0.18-0.19 MiB in RAM for all of it), and none of it is our own Rust or C++ code. The floor's 13 MiB of Private Data is not split, so how much of our +11 to +16 is fonts and how much the script engine is an estimate (the floor also runs V4 with the same 6.3 MiB of stacks, so most of the gap is probably the extra font blocks).

### 1.5 Program files, thread stacks and QML objects

- **Image private, 9.5-9.8 MiB** (`USER.md`): `nvppex.dll` 3.7 (an NVIDIA library that stays loaded after the graphics device is released; it is not loaded in the floor drawn by the processor; why it stays is unverified), `python313.dll` 1.0 (the Python runtime is loaded at every start), the program's own .exe 0.7, `amdxn64.dll` 0.6, and about 3.5 in Qt and Windows libraries (not itemised).
- **Thread stacks, 8.8-9.2 MiB** for 32-34 threads: the same as the floor's 8.2-10.0. Nothing to gain.
- **QML objects, 2,268-2,269** (about 47 % of the 4,654-4,863 when shown; n=1 user, n=3 test): almost all the main window's frame (the menu bar about 580, of which 416 menu items; toolbar, Mode bar and footer buttons; message boxes; 244 accessibility helpers). No page, tool window or picture is left. Unloading the menu bar, header and footer in the tray (a QML-only test) cut them to 890 and freed 3.6 MiB of heap in use, but private bytes did not fall measurably: 145.7 (140.9-151.2) against 147.6 (140.3-155.5), n=3 each (`QML.md` section 3). The freed heap stays committed.

**In one sentence:** the fresh tray holds about 70 MiB above Qt's own floor, and that is about 26-43 MiB of freed heap Windows still counts against the program, about 24-30 MiB more heap in use than the floor (fonts, the QML type system, the script engine, our data and start-up), about 11-16 MiB more Private Data (mostly font tables, estimate), and about 7 MiB of program-file pages; each session with tool windows adds about 40-48 MiB more, almost all of it freed heap that is kept.

## 2. Shown (secondary)

| What | MiB | n | Source |
|---|---|---|---|
| User's copy, shown, 3 min after start | 371.4 (VMMap): Heap 157.8, Private Data 164.9, Image private 38.2, stacks 10.4; privWS 183.9; graphics card memory 159.7; 90 threads; 4,863 QML objects; window 2274x1482 | 1 | `USER.md` |
| Test copies, shown, 30 s after start | 337-347 | 3 | `SWITCHES.md` |
| Test copies, shown, after a session | 378.4-394.9 | 3+3 | `QML.md`, `HEAP.md` |
| Floor, Direct3D 11, controls window | 151.0 (Heap 30.8, Private Data 66.5, Image 40.0, stacks 10.0) | 3 | `BASELINE.md` |
| Floor, drawn by the processor, controls window | 36.1 | 3 | `BASELINE.md` |

Against the floor the user's shown copy is about 224 MiB higher: Heap +127, Private Data +98, Image and stacks about the same. The heap in use when shown is 68.0-68.2 MiB tracked: pictures 18.3-18.9, graphics driver 17.8-18.1, fonts 7.2-7.7, QML types 5.6-6.0, Qt's drawing machinery 4.2-5.3, script engine 3.6-3.9, our data about 3.5; plus 26.1-30.3 MiB of free blocks the heap keeps (`HEAP.md`). Private Data shown is mostly the graphics driver's working memory (the bare floor window already has 66-72) plus the same 19 MiB of font tables and 9.4 MiB of script engine; the rest grows with window size and textures (estimate; the earlier study measured 540 MiB for a 2953x1789 window against 347 for 1643x997). Image private (38-40) is the graphics driver files in both the program and the floor (`nvwgf2umx.dll` 25.0). Each open tool window adds 40-110 MiB, the Device Mapping Editor 180-241 (`../README.md`).

## 3. Ways to cut it, ranked by committed MiB saved in the tray, then shown

Effort quotes `claude/timings.md` "Rules of thumb" by kind; "end build" is its 2026-12-21 row (12 min) and "dev install" its 2026-12-21 row (2 min), both shared by every change in one batch. There is no rules-of-thumb kind for measuring runs: today's single-question measuring agents took 21-35 min by their own clocks, so measuring runs are quoted as "no timing data; rough guess 20-35 min".

**3.1 Run the program on Windows' segment heap. UNTESTED, biggest likely saving.**
- What changes for the user: nothing visible. The program's .exe gets a manifest setting (`heapType` `SegmentHeap`) that makes Windows use its newer heap, which returns freed memory to the system sooner. The .exe has no embedded manifest today (`HEAP.md`).
- Saving in the tray: estimate only, at most the freed-but-committed heap: about 26-43 MiB on a fresh tray and about 48-90 after a session. Shown: part of the 26-30 MiB of free blocks (estimate).
- Risk: allocation speed may change either way (unverified); Qt, the drivers and Python all use the process heap, so all of them move to it. Microsoft documents the setting for Windows 10 version 2004 and later (this PC is 10.0.26200; not checked here).
- Spec: 14-native (packaging, a new statement next to PACKAGING).
- Effort: test first without a build: a copied app folder with an external `gremlin_app.exe.manifest` (whether Windows honours the heap setting from an external manifest is unverified); no timing data; rough guess 20-35 min. If it works: one Rust agent fix without cargo, 1-4 min (timings.md: agent fix / feature / docs, 2026-12-21 note), plus the end build and dev install.

**3.2 Use Qt's GDI font database instead of DirectWrite. PROVEN saving, look untested.**
- What changes for the user: text is drawn through Windows' older GDI path. How it looks (smoothing, fallback for missing characters, colour emoji, variable fonts) was not compared.
- Saving: tray 82.2-85.0 against 106.7-108.6, that is **21.7 to 26.4 MiB less** (n=3 each, ranges apart); shown 20-25 MiB less; handles in the tray 497 against 1,172 (`PRIVATE-DATA.md` section 2).
- Risk: medium, every window's text. DirectWrite is what Qt 6.11.2 uses here by default (the program sets nothing).
- Spec: 01-app-shell, a new statement next to S221-S223 (graphics choices at start), and Help if it becomes a setting.
- Effort: a look comparison first (screenshots of the main window and two tool windows both ways, on a side screen; no timing data; rough guess 10-15 min); then one Rust agent fix without cargo 1-4 min and a spec and Help agent 3-8 min at the same time (timings.md: agent fix / feature / docs), plus the end build and dev install.

**3.3 Keep DirectWrite but stop it loading the Chinese and Japanese fonts. UNTESTED.**
- What changes for the user: nothing, if the cause can be avoided. The theory (unverified) is that a fallback lookup for a character the chosen font lacks makes DirectWrite load every Microsoft fallback font.
- Saving: estimate up to the 15-19 MiB of extra font tables, tray and shown, only if the cause is avoidable.
- Risk: low (finding the cause is read-only).
- Spec: none until a fix is chosen.
- Effort: a read-only scout 1-4 min (timings.md: read-only scout) and a measuring run with Qt's font logging (`qt.qpa.fonts`) on a test copy, no timing data; rough guess 20-35 min.

**3.4 Smaller script-engine stacks. PROVEN (n=1), small.**
- What changes for the user: nothing, unless a QML script recursed deeply; then "Maximum call stack size exceeded" would come sooner. Whether any program path comes close is unverified.
- Saving: 4.5 MiB committed in the tray and shown (script stack 4.26 to 1.26, collector stack 2.01 to 0.51, `PRIVATE-DATA.md`); no RAM saved (never in RAM in the tray).
- Spec: 01-app-shell, next to S221-S223.
- Effort: one Rust agent fix without cargo, 1-4 min (timings.md: agent fix / feature / docs), plus the shared end build.

**3.5 Subset the icon font. UNTESTED, small.**
- What changes for the user: nothing, if every icon the program uses is kept.
- Saving: estimate 2.5-3 MiB, tray and shown, if the two font allocations in 1.3 are the icon font (unverified).
- Risk: an icon left out shows as an empty box; a guard test can check every icon name.
- Spec: none (no behaviour change).
- Effort: testable without a build (a patched copy of `res` pointing `BootstrapIcons` at a subset file); making the subset needs the fontTools Python package, whose install needs your OK. One agent fix 3-8 min (timings.md: agent fix / feature / docs) plus a measuring run, no timing data; rough guess 20-35 min.

**3.6 Stop the stall-report name cache keeping its tables. Size MEASURED, fix untested.**
- What changes for the user: nothing; a stall report may take a moment longer to name addresses.
- Saving: 0 in a copy that never stalled (probably the user's); 3.6-4.2 MiB plus about 1 of overhead (estimate) for the rest of the run after any stall. It also stops a full copy of a module's name table on every lookup (`stall_report.rs:439`).
- Spec: 01 S112-S113 (no behaviour change); owner on 14-native.
- Effort: one Rust agent fix without cargo, 1-4 min (timings.md: agent fix / feature / docs), plus the shared end build.

**3.7 Unload the main window's menu bar, toolbar and footer in the tray. TESTED: no saving on its own.**
- What changes for the user: the bars are rebuilt when the window comes back (time not measured); Help's menu reveal (`MainHelp.qml:77,231`) and the minimum width while hidden would need changes.
- Saving: private 1.9 MiB lower, inside the spread (no measurable saving, n=3); heap in use 3.6 lower and privWS 2.4 lower, but the freed heap stays committed. Worth re-measuring only if 3.1 makes freed heap go back.
- Spec: 01 S87 (changed).
- Effort: one QML agent fix 3-8 min with a spec agent at the same time (timings.md: agent fix / feature / docs), plus the shared end build.

**3.8 Our own small holds. Do nothing for now.** The library load keeps a 0.23 MiB character copy (`pyjson::json_error_text`) and the profile XML reader keeps about 1.2 MiB of node copies (`HEAP.md` 2c); about 1.4 MiB together (estimate). Fold into a later clean-up.

**3.9 Tear down the whole QML engine in the tray. Not recommended now.** Keeping only the tray icon and the Rust core while hidden would free at most the QML share (types 5.0-5.4, script engine 3.4-3.7 plus 9.3 of Private Data, frame 3.6; about 21-22 MiB, estimate), and freed heap would stay committed unless 3.1 works. Showing the window would then repeat part of a start (the whole profiled run spent 1.8 s compiling and 1.3 s creating QML, `QML.md` section 5), and it changes 01 S87. No timing data for a change this size; rough guess 60-90 min end to end.

**3.10 Already tested, do nothing (SWITCHES.md, n=3 each, tray 60 s, default 105.0-109.3):**

| Setting | Tray MiB | Shown MiB | Verdict |
|---|---|---|---|
| `--release-hidden-graphics` (01 S221) | 105.9 | 336.0 | same as default |
| `QML_DISABLE_DISK_CACHE=1` | 107.3 | 337.2 | same |
| `QT_D3D_NO_SUBALLOC=1` | 106.8 | 336.2 | same |
| No depth and stencil buffers | 107.3 | 330.0 (about 7 lower, ranges apart) | tray same; shown gain small and drawing errors possible (unverified) |
| `QV4_MM_AGGRESSIVE_GC=1` | 116.1 | 348.5 | worse by about 8 |
| `--shared-graphics-device` (01 S222) | 292.2 | 438.5 | worse by about 185 in the tray |
| `QSG_RENDER_LOOP=basic` | 292.4 | 425.3 | worse; the tray release does not happen |
| Software drawing (01 S223) | 153.4 | 155.7 | +46 in the tray, -181 shown |
| `_heapmin` / HeapCompact in the tray | no change | - | `HEAP.md`, n=2 |

Also nothing to gain: thread stacks (at the floor), the script engine's object heap (live objects), and the NVIDIA and AMD helper libraries left loaded (3.7 and 0.6; not ours to unload).

**Shown only (secondary), ranked:**
1. Software drawing (exists, Options, 01 S223): -181 MiB shown (n=3) but +46 in the tray, and not dearer on the processor in a 60 s input test (5.5-5.9 % of one core against 6.6-6.8 %, n=2). For a user who keeps the program in the tray, leave it off.
2. Smaller decoded pictures (`sourceSize`, earlier study option C): up to 59 MiB while the Device Mapping Editor is open and about 9 at start (upper bound, measured by removing the pictures; the saving from capping is an estimate). It may also leave fewer freed fragments in the heap (`HEAP.md` section 4; unverified). Spec 07 S124, S140. Effort: one agent fix 3-8 min (timings.md: agent fix / feature / docs) plus a spec question first, the shared end build and a measuring run (rough guess 20-35 min).
3. The GDI font database (3.2): -20 to -25. The segment heap (3.1): part of 26-30 (estimate). Smaller stacks (3.4): -4.5.

## 4. What stays unexplained, and how to find it

1. **The heap figures disagree.** VMMap's Heap (61-98), the program's heap walk (74-134 committed) and the debugger (125-133) are not reconciled; large heap blocks may be listed by VMMap as Private Data (unverified). How: one copy, all three read in the same minute, plus the debugger's list of large ("virtual") heap blocks.
2. **About 15-24 MiB of heap in use was allocated in the first 1-3 s of start** and has no owner. How: heap tracing from the process's first instruction (`xperf -heap -PidNewProcess`, elevation needs unverified), or WPR's per-program heap setting, which writes a registry entry and needs your OK.
3. **Why freed heap is not returned.** Fragmentation is the leading theory (38-39 % in the tray), not proven. How: the segment heap test (3.1) answers it in practice; a debugger walk of the low-fragmentation heap's blocks would show whether a few live blocks pin each region.
4. **Which DirectWrite object holds the 4 MiB font blocks, and why Chinese and Japanese fonts load.** How: the font-logging run in 3.3, and VirtualAlloc stacks from an elevated `wpr -start VirtualAllocation -filemode` that you would run (the command is in `PRIVATE-DATA.md` section 4).
5. **The user's copy grew from about 104 fresh to 126.6 in the tray after a day** (Heap +16.5, Private Data +6.1). Test sessions leave +40-48, but which of your own actions leave it is not traced. How: tick Trace › Memory › Process (01 S214-S215) on your copy for a day; it writes a line at each tray in and out.
6. **The 9 MiB more heap in use after a session**: owner unverified (QML's cached compiled files of the opened windows is a guess). How: a WPR heap snapshot of a fresh tray against an after-session tray.
7. **Why `nvppex.dll` stays loaded** after the graphics device is released (3.7 MiB): unverified.
8. **The icon font link** (2.00 + 1.06 MiB, 1.3): unverified. How: a patched `res` copy pointing the font loader at another file, one measuring run.
9. **Off-screen 61 MiB against 94.4 hidden with no data** (`../README.md`): two measurements, not reconciled.
10. **M-PRIV's run r2 (257 MiB in the tray)** is probably explained: `HEAP.md` reports that r2 (pid 27684) started inside its window with Windows' allocation stack tracing switched on, and such copies held 439-447 MiB in the tray. Discard r2; that its 2,137 blocks of 64 KiB are the trace database is unverified.

Measuring side effects to remember: a VMMap snapshot adds 8.4-11.1 MiB and a `perf.memory {breakdown:true}` read adds 9-24 MiB to the copy it reads; take totals before either. Program gaps found on the way (not memory savings): the Qt categories Memory rule names `qt.qml.gc.allocator` but Qt 6.11.2's category is `qt.qml.gc.allocatorStats` (`native/crates/app/src/qt_categories.rs:26`, against 01 S219), and ticking it while the program runs gives no collector lines (they appeared only when set at start). Tool gaps: `tools/qml_profile.py` passes `--force`, which qmlprofiler 6.11.2 refuses, and gives the copy no resource folder; `tools/qtd_summary.py` reads fields as attributes that 6.11.2 writes as child elements; `tools/memory_parts.py` sizes windows in program units, so on a scaled screen they come out larger than asked.

## 5. Questions

1. **May an agent test the segment heap on a test copy?**
   This is the largest likely tray saving (up to about 26-43 MiB fresh and 48-90 after a session, estimate) and nothing else tried has given freed heap back. The test copies the app folder and adds a manifest file beside the .exe; no build, nothing changed on the PC. Effort: no timing data; rough guess 20-35 min.
   - a) Yes, run the manifest test on a copied app folder (recommended).
   - b) Yes, and if the manifest has no effect, also try Windows' per-program registry switch for the segment heap on the test copy's .exe, removed afterwards (a system setting).
   - c) Not now.

2. **What to do about the font database?** ANSWERED 2026-12-22 ~19:10 (user: "approve the GDI picture, on by default"): an Options switch, on by default, 01 S246 (D-MEM-CUTS-GDI).
   Qt's GDI font database is the largest proven saving (21.7-26.4 MiB in the tray, 20-25 shown, n=3), but how text looks with it was not compared.
   - a) First a look comparison (screenshots both ways on a side screen) together with a font-logging run that may show a narrower fix keeping DirectWrite; decide after (rough guess 20-35 min, no timing data) (recommended).
   - b) Switch to GDI now through a new statement in 01, then check the look on the end build.
   - c) Keep DirectWrite and do nothing.

3. **Smaller script-engine stacks (4.5 MiB committed, never in RAM)?**
   - a) Decide after questions 1 and 2 report, when the size of the bigger savings is known (recommended).
   - b) Set them now (1 MiB script stack, 512 KiB collector stack) with a test that the program's deepest QML path still runs.
   - c) Leave Qt's defaults.

4. **Unload the main window's bars in the tray?**
   On its own it saved nothing measurable in private bytes (n=3).
   - a) Not now; re-measure only if the segment heap makes freed heap go back (recommended).
   - b) Build it now through a change to 01 S87.

5. **Fix the stall-report name cache?**
   It holds 3.6-4.2 MiB for the rest of the run, but only after a stall.
   - a) Fix it in the next Rust batch (no behaviour change; 1-4 min agent plus the shared end build) (recommended).
   - b) Leave it.

6. **Subset the icon font (about 2.5-3 MiB, estimate)?**
   - a) Leave it until the bigger steps are done (recommended).
   - b) Measure it now with a patched `res` copy; making the subset needs the fontTools Python package installed (your OK).

7. **The gaps found on the way?**
   - a) Fix the Qt categories Memory rule name (a gap against 01 S219, no spec change) and the two QML profiling tools in one small batch, and record "collector lines appear only when the rule is set at start" as a known gap on page 01 for a later decision (recommended).
   - b) Record them only.

## 7. Second round, 14:33-15:37: segment heap and fonts (each claim re-measured by an independent checker)

Committed (private) MiB, tray 60 s, n=3 interleaved with default copies unless said. Files: `SEGMENT-HEAP.md` + `CHECK-SEGMENT-HEAP.md`, `FONTS-LOOK.md` + `fonts/`, `FONTS-CAUSE.md` + `CHECK-FONTS.md`.

| Variant | Tray fresh | Tray after a session | Shown fresh | Check |
|---|---|---|---|---|
| Default | 105.8 (102.8-107.5) | 146.8 (142.5-153.4) | 339.7 | re-measured: 105.0 / 146.5 / 343.8 |
| Segment heap (external manifest; heap signature ddeeddee proven with cdb) | 92.9 (-12.9) | 114.8 (-32.0) | 331.9 | confirmed: -12.9 / -31.9; shown -12.9 fresh, -35.5 after a session |
| Segment heap + GDI fonts + smaller script stacks | 66.4 (-39.4) | 88.4 (-58.4) | 308.9 | confirmed: 65.8 / 88.7 (n=2) |
| GDI font database alone | 81.9-85.5 | 123.9-127.2 | | confirmed (n=2): -22.5 fresh, -22.8 after a session |
| Program text limited to characters Segoe UI has (stand-in, DirectWrite kept) | 90.5-90.8 | 129.6-132.6 | | confirmed: -17.6 fresh, -17.0 after a session |

- **Look:** GDI draws the program's text pixel-identical to DirectWrite in 37 of 41 window pictures (the other 4 differ only in a path or the clock); Japanese, Greek and Cyrillic fall back correctly, colour emoji stay in colour, no boxes. FreeType looks different (lighter, other spacing) and saves less.
- **Cause of the font tables:** the program's own text uses 14 symbols Segoe UI lacks (128 uses: ⚠ ✓ ✕ ✗ ★ ☆ ✦ ⓘ ▦ ⌄ ▾ ▸ ▶ 🛡). The first one met makes Qt 6.11.2's DirectWrite database populate all 179 installed families (about 1 s at start); DirectWrite keeps each font's data in its in-process client cache (4 MiB blocks, stacks named from DWrite.pdb). The Device Mapping Editor's canvas fonts ("px sans-serif") set off the same pass on their own (checker's new proof).
- **Processor in the tray with the segment heap:** no rise above 0.2 points of one core; a rise of about 0.15 points is likely but not proven (checker).
- **Not reproduced:** "the segment heap keeps falling over time in the tray"; "GDI gains nothing over the symbol fix after a session" (the checker found GDI 3.5-9.9 MiB lower).
- **Found on the way (to look into):** (a) in both variants the control pipe stopped answering between 60 s and 210 s in the tray (threads 20-21 -> 15-16; process still alive) - cause unverified; (b) every test copy started on a named screen briefly showed one Qt window (Qt6112QWindowIcon at -11,-585, 1761x596) partly on the main screen before the program placed its window.

## 8. The user's answers (2026-12-22, ~18:58-19:16)

1 segment heap: yes ("1, OK"; 01 S245). 2 GDI text: an Options setting, on by default ("approve the GDI picture, on by default"; 01 S246; picture claude/plans/2026-12-22-memory-cut-pictures/options-interface-gdi-text.png). 3 smaller script stacks: first "not now" (to-do 237), then at ~19:20 "go ahead with the smaller stacks, as planned. I changed my mind": both stacks, 01 S247 (`SMALL-STACKS.md`). 4 symbols from the icon font: not now, kept as to-do 238 (pictures in claude/plans/2026-12-22-memory-cut-pictures/). 5 the control pipe that stopped answering in the tray, 6 the window shown briefly at start: being looked into (`PIPE-IN-TRAY.md`, `START-FLASH.md`).

- Studies for answers 5 and 6 (2026-12-22, 19:02-19:17): `PIPE-IN-TRAY.md` (the control pipe: any connection idle over 120 s, not the tray) and `START-FLASH.md` (the main window is created visible at its default size and placed about 0.25 s later).
- Live checks of the new build (2026-12-22, 22:36-22:53): `NEW-BUILD.md` (start flash, the idle control connection and the tray memory with segment heap, GDI text and smaller script stacks: 64.6 MiB fresh and 87.6 after a session, against 105.8 and 146.8; also the finding that `--test-screen DISPLAYn` matches no screen on this PC).
