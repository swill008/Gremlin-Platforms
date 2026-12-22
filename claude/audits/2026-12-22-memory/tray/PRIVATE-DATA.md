# What the ~30 MiB "Private Data" is in the tray (M-PRIV, 2026-12-22 08:20-08:41)

Measured by M-PRIV on test copies of dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`), each started through `tools/memory_parts.py` (which starts through `tools/test_copy.py --test-home`) with a fresh home under `E:\RustBuild\mem\measure\M-PRIV\rN\home`, the user's data copied from `E:\RustBuild\backup-2026-12-22-devinstall`, main window on DISPLAY5 (one run on DISPLAY6), "Minimize to tray" on. `program.paths` was checked at every start (all folders inside the run's own home); the real-data fingerprint guard raised nothing. Every copy was stopped by its own pid; at most 2 ran at once.

"Private" is committed private bytes (Windows PrivateUsage; VMMap "Private"); "privWS" is the private working set (the part held in RAM). MiB = 1,048,576 bytes. Tray rows are taken 60 s after entering the tray, start rows 30 s after start. "Private Data" is VMMap's name for memory a program asked Windows for directly (VirtualAlloc), not through a heap.

## Short answer

The ~29-30 MiB of Private Data in the tray is held by two owners:

1. **Font data, about 18.7-18.9 MiB.** Four or five 4 MiB blocks hold OpenType font tables (name strings such as "Microsoft supplied font...", script tags such as `latndflt` and `cyrldflt`, and data from YuGothic and other Chinese and Japanese fonts). They come from Qt's DirectWrite font database: started with Qt's GDI font database instead (`QT_QPA_PLATFORM=windows:fontengine=gdi`), the blocks are gone and the whole program uses 21.7-26.4 MiB less in the tray (n=3 each).
2. **The QML script engine (V4), about 9.3-9.4 MiB.** This is its script stack (4.26 MiB), its garbage-collector stack (2.01 MiB) and its object heap (3.06-3.12 MiB). The two stacks were proven by start switches: with smaller stacks the blocks shrink to the size asked for.

All of it is out of RAM in the tray: privWS is 0.18-0.19 MiB for the whole 29 MiB. It counts against committed memory, not RAM. Graphics drivers hold 0.28 MiB of it. None of it is the program's own Rust or C++ code (that code allocates from the heap, which VMMap counts as "Heap"). The rest, about 0.6 MiB, is Windows thread blocks, hook pages and small blocks.

## 1. Private Data in the tray, by owner (VMMap snapshot 60 s after tray-in)

| What | Private MiB | privWS MiB | n | Spread | Source file |
|---|---|---|---|---|---|
| All Private Data, DISPLAY5 | 28.99, 29.06, 29.05 | 0.18-0.19 | 3 | 28.99-29.06 | `M-PRIV\r1,r3,r4\tray-a.mmp` (`privdata.py`) |
| All Private Data, DISPLAY6 | 27.4 | 0.18 | 1 | - | `M-PRIV\r5\tray-a.mmp` |
| All Private Data, the user's old copy (for comparison) | 30.04 | 0.61 | 1 | - | `E:\RustBuild\mem\measure\user-old-tray.mmp` |
| **Font table data** (Qt DirectWrite font database; 4-5 blocks reserved at 4 MiB each, no module pointers inside) | 18.72, 18.86, 18.85 | 0.00 | 3 | 18.72-18.86 | `r1,r3,r4\tray-a.mmp` by block shape; content read on r5 (17.17, `strs.py`, `census.py`) and r6 |
| ... same blocks in the user's old copy (by shape, content not read) | about 19.2-19.3 | 0.00 | 1 | - | `user-old-tray.mmp` |
| **V4 script stack** (4 MiB + 256 KiB, read-only guard pages at both ends) | 4.26 | 0.00 | 3 (+r5, user) | 0 | proven: `QV4_JS_MAX_STACK_SIZE=1048576` makes it 1.26 (`r8\tray-a.mmp`) |
| **V4 garbage-collector stack** (2 MiB + guards) | 2.01 | 0.00 (0.09 after a collection) | 3 (+r5, user) | 0 | proven: `QV4_GC_MAX_STACK_SIZE=524288` makes it 0.51 (`r8`) |
| **V4 object heap** (JavaScript and QML objects in 64 KiB chunks) | 3.12, 3.06, 3.06 | 0.04 (2.49 after a collection) | 3 (+r5 3.06) | 3.06-3.12 | 10,755-11,962 pointers into Qt6Qml.dll and Qt6Quick.dll (`census.py`, r5-r7); the GC line says "Allocated 3173632 bytes in 41 chunks" (r3) |
| Graphics driver block (write-combined) | 0.28 | 0.00 | 3 (+user) | 0 | protection WC; which driver: unverified |
| Windows thread blocks (estimate: 25-26 pages in a 2 MiB area at a low address, about one per thread, 20-22 threads) | 0.16-0.17 | 0.12 | 3 | - | `privdata.py` |
| Other small blocks (79 below 64 KiB, one 64 KiB RWX, one 8 MiB reserve) | about 0.43 | about 0.03 | 3 | - | owners unverified; the DisplayFusion hook DLL (`C:\Program Files\DisplayFusion\Hooks\AppHook64_...dll`) is loaded in every copy |

Summed by owner (DISPLAY5, n=3):

| Owner | Private MiB | privWS MiB |
|---|---|---|
| Qt font cache (DirectWrite font database data, held by dwrite.dll for Qt6Gui) | 18.7-18.9 | 0.0 |
| QML script engine V4 (stacks 6.27, heap 3.06-3.12) | 9.33-9.39 | 0.04 |
| Graphics drivers | 0.28 | 0.0 |
| Our code (Rust, C++, QML files) directly | 0 (its allocations are in "Heap") | 0 |
| Other (Windows thread blocks, hooks, small) | about 0.6 | about 0.15 |

How the font blocks were named (no allocation stacks, see section 4): their content was read from my own test copy r5 in the tray. Each starts with the same header with a running number (1 to 5). Each holds font table strings and UTF-16 name strings from Microsoft fonts ("YUGOTHB.TTC", "Version 2407.024", "es-es_tradnl") and no pointers into any program file (0-19 matches in 4 MiB, against more than 10,000 in the V4 heap). In the same tray the program has Chinese and Japanese font files mapped: mingliub.ttc 35.4, simsunb.ttf 20.9, msjh.ttc 20.4, msyh.ttc 18.8, simsun.ttc 17.5 and msyhbd.ttc 16.1 MiB (perf.memory breakdown, file-backed and shared, not private). With the GDI font database most of them are no longer mapped (simsun.ttc stays), and VMMap's mapped-file total in the tray falls from 415.5 to 76.9 MiB. Which DirectWrite object holds the blocks is unverified.

## 2. Cause tests (whole program, tray 60 s, VMMap at the same point)

| Copy | Tray private MiB | Tray privWS MiB | n | Spread | VMMap Private Data | VMMap Heap | Handles in tray | Start (visible, 30 s) private / privWS | Source |
|---|---|---|---|---|---|---|---|---|---|
| Default (Qt's DirectWrite font database), DISPLAY5 | 106.7, 107.7, 108.6 | 14.7-15.4 | 3 | 1.9 | 29.0-29.1 | 65.6-66.6 | 1172-1173 | 340.8-341.5 / 164.8-167.1 | `r1,r3,r4\rows.jsonl` |
| Default, DISPLAY6 | 106.4 | 15.1 | 1 | - | 27.4 | 66.4 | 1173 | 342.6 / 163.0 | `r5` |
| `QT_QPA_PLATFORM=windows:fontengine=gdi` (GDI font database) | 82.2, 85.0, 84.0 | 15.1-15.6 | 3 | 2.8 | 11.6-11.7 | 60.5-62.1 | 495-497 | 316.8-320.5 / 143.5-144.4 | `r7,r9,r10` |
| `QV4_JS_MAX_STACK_SIZE=1048576`, `QV4_GC_MAX_STACK_SIZE=524288` | 101.8 | 15.3 | 1 | - | 22.85 (stacks 1.26 + 0.51) | - | 1173 | 332.8 / 163.5 | `r8` |

- GDI font database against default: **21.7 to 26.4 MiB less in the tray** (82.2-85.0 against 106.7-108.6, n=3 each, the ranges do not overlap). Of that, 17.4 MiB is Private Data and 4-6 MiB is Heap. It is also 20-25 MiB less while visible. The RAM held in the tray is the same (privWS 15 for both), because these blocks are already out of RAM in the tray. In the GDI copies, one block of 1.33-1.41 MiB with the same shape is left; it is probably DirectWrite font data still used for drawing text (unverified, content not read).
- Smaller V4 stacks: −4.5 MiB of Private Data at block level (4.26→1.26, 2.01→0.51), n=1. The stacks are never in RAM in the tray (privWS 0).
- How the text looks with the GDI font database (font list, fallback for missing characters, colour emoji, variable fonts) was **not compared: unverified**.

## 3. perf.memory {release:true} and the GC lines

`perf.memory {release:true}` in the tray (after the VMMap snapshot) took 33-45 ms and released nothing more. The tray-in release had already run.

| Run | Before private / privRAM | After private / privRAM |
|---|---|---|
| r1 | 116.6 / 51.8 | 116.6 / 54.7 |
| r3 | 117.1 / 51.2 | 117.0 / 54.2 |
| r4 | 117.8 / 52.9 | 117.8 / 55.8 |
| r7 (GDI) | 93.6 / 62.2 | 93.6 / 62.5 |

The second call in each run also gave the same before and after. privRAM rises by about 3 MiB because the collection reads the V4 heap back into RAM (V4 heap privWS 0.04 → 2.49).

GC lines (r3, rules given at start through `QT_LOGGING_RULES`; `r3\home\Gremlin Platforms\logs\qt.log`). Every line came from `qt.qml.gc.allocatorStats`:

| Time | When | Allocated (chunks) | Regular items before → after | Took |
|---|---|---|---|---|
| 08:26:07-09 | start (3 runs) | 0.86 MiB (8) → 2.29 (29) → 3.34 (46) | → 2.36 MiB | 0.4-5.0 ms |
| 08:26:40 | tray-in release | 3.34 MiB (46) | 2.37 → 1.90 MiB, 5 chunks freed | 7.2 ms |
| 08:27:42 | perf.memory release | 3.03 MiB (41) | 1.90 → 1.72 MiB, 1 chunk freed | 9.6 ms |
| 08:28:16 | second release | 2.96 MiB (40) | 1.72 → 1.72 MiB, nothing freed | 11.2 ms |

Live V4 objects in the tray are 1.72 MiB in 40 chunks. 2,269 QML objects exist in the tray (`qml.objects.now`; the largest groups are 244 `QQuickAccessibleAttached` and 156 + 156 for `ThemedMenuItem.qml`).

## 4. Tool findings (for the lead)

- **WPR not recorded.** `wpr -start VirtualAllocation -filemode` answered "Access is denied" (it needs an elevated start). The session's permission check blocked starting it elevated, so there is no `va.etl` and no allocation stacks. `xperf.exe`, `wpa.exe` and `wpaexporter.exe` are present in `C:\Program Files (x86)\Windows Kits\10\Windows Performance Toolkit`; wpaexporter needs a `.wpaProfile` to export the VirtualAlloc table, and none was written. The owners above come from VMMap blocks, the content of my own copies' memory (pointer census and strings) and two start-switch tests. To get stacks: the user (or a session allowed to start wpr elevated) runs `wpr -start VirtualAllocation -filemode`, one tray session, then `wpr -stop E:\RustBuild\mem\measure\M-PRIV\va.etl`.
- **The Qt categories Memory row gives no GC lines when ticked at run time.** In r1 (row `qt-categories/memory` ticked, tracing on, then `perf.memory {release:true}`), qt.log got 0 lines. In r3 (the same rules given at start), qt.log got 6 GC blocks. So the V4 memory manager reads the category when the engine is made (observed; Qt source not read). Also, the program's Memory set names `qt.qml.gc.allocator` (`native/crates/app/src/qt_categories.rs:26`), but Qt6Qml.dll 6.11.2's category is **`qt.qml.gc.allocatorStats`**, the one that printed every line. `qt.qml.gc.statistics` printed nothing during the run. The DLL's other GC categories are `qt.qml.gc.forcedRuns`, `qt.qml.gc.stateTransitions` and `qt.qml.gc.stepExecution`.
- `qt.categories` is not in this build ("No call 'qt.categories'"). `trace.on` without a category ticked every trace category in the test home.
- **VMMap changes what it measures.** Each snapshot added 8.4-11.1 MiB private and 35-37 MiB privWS to the copy (rows `after_vmmap_a`; 46-63 MiB privWS where my content reads followed). The Private Data blocks were identical before and after, so the table above holds; rows after a snapshot are not comparable with `tray_in_60s`.
- **One unexplained run (r2, DISPLAY6, n=1).** In the tray it held 257.3 MiB, with 2,137 committed 64 KiB Private Data blocks (133.6 MiB, 133.4 in RAM) that the release did not free; it also started at 487.3 instead of about 341. r5 on the same screen did not repeat it (106.4, one such block). The copy had ended before its memory could be read, so the owner is unknown (unverified).
- Side note outside Private Data: perf.memory's breakdown in the tray shows the process heap at 75.2-76.4 MiB committed but only 33.3 MiB allocated (n=3), so about 42 MiB of the "Heap" figure is free space the heap keeps.

## 5. What could lower it (nothing changed; each needs the user's decision through the spec)

1. **Qt's GDI font database**, set by the program at start (today it is only the `QT_QPA_PLATFORM` platform option used here): measured −21.7 to −26.4 MiB in the tray and about −21 to −25 MiB visible (n=3). Risk: Qt's font list and fallback come from GDI instead of DirectWrite, and how text looks was not compared (unverified). A narrower option: find out why the DirectWrite database loads the Chinese and Japanese fonts (probably the fallback for a missing character; unverified) and avoid that.
2. **Smaller V4 stacks** (`QV4_JS_MAX_STACK_SIZE`, `QV4_GC_MAX_STACK_SIZE`; neither is on the `--qt-env` allow list): −4.5 MiB committed (n=1), no RAM saved. Risk: deep script recursion reaches "Maximum call stack size exceeded" sooner.
3. The V4 object heap (about 3 MiB, 1.7 MiB live) is real objects: nothing to gain there.

## Files

Raw data: `E:\RustBuild\mem\measure\M-PRIV\r1`-`r10` (`rows.jsonl`, `calls.json`, `tray-a.mmp` at 60 s in the tray, `tray-b.mmp` after the release, `home\...\logs\qt.log`), and the console output `rN.out`. Scripts, all in that folder: `privrun.py` (one run), `privdata.py` (Private Data blocks of an .mmp), `census.py` (pointers into modules), `strs.py` (strings in the 4 MiB blocks) and `peek.py`. Runs: r1, r3, r4 default on DISPLAY5; r2 and r5 default on DISPLAY6; r6 off-screen (content check only); r7, r9, r10 GDI font database; r8 small V4 stacks.
