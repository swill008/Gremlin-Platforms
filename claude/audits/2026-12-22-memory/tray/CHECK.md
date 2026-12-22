# M-CHECK: independent check of the tray memory study (2026-12-22, 09:21 to 09:45)

Checked by M-CHECK against `README.md` in this folder (M-REPORT, commit 0929ef383) and the six reports beside it. Six claims were picked (the tray parts and the top savings), and each was re-measured on fresh test copies. Raw files behind the other agents' figures were re-read as well.

Method:
- Test copies of dev 2.0.7 (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`), each started through `tools/memory_parts.py` `Run`, which uses `tools/test_copy.py --test-home`.
- Each copy had a fresh home under `E:\RustBuild\mem\measure\M-CHECK\<run>\home` with the user's data copied from `E:\RustBuild\backup-2026-12-22-devinstall`. `program.paths` was checked before any step, and the real-data fingerprint guard raised nothing.
- Main windows were on DISPLAY5 or DISPLAY6, alternated between runs. At most two copies ran at once.
- Steps: start, 30 s settle, then minimize to the tray (Minimize to tray on). The row was read 60 s after tray-in.
- The order of reads was chosen so no read inflates the next one: totals first, then VMMap, then `perf.memory {breakdown:true}`. Section 3 shows why this order matters.
- Units: "Private" is committed private bytes (PrivateUsage) and "privWS" is the private working set. Both are in MiB.

Driver scripts: `check.py`, `xr.py`, `rounds.sh` and `summ.py`, all in `E:\RustBuild\mem\measure\M-CHECK\`. Raw files per run: `rows.jsonl`, `calls.json`, `tray60.mmp`, and `tray60.heap_s.txt` for the xr runs.

## 1. Verdicts

| # | Claim in README.md | My measurement (n=3 unless said) | Verdict |
|---|---|---|---|
| 1 | Fresh tray with the user's data: 105.0-109.3 private | 106.7, 108.6, 107.4 (106.7-108.6). privWS 14.8-15.0. The two xr copies, same method: 108.7, 108.7 | **CONFIRMED** |
| 2 | After a session: 144.2-150.1 and 153.0-155.0; a session adds about 40-48 | Device Library and Device Mapping Editor each opened 5 s and closed, then 30 s settle: 154.9, 143.8, 143.9 (143.8-154.9). privWS 12.2-12.6. Shown before the tray: 379.9-403.9. Added against the fresh tray: mean 39.9, range 35.2-48.2 | **CONFIRMED** (the low end of the added range is about 35, not 40) |
| 3 | 1.2, by type: test copies' fresh tray Heap 65.6-66.6, Private Data 29.0-29.1, total "about 106-108" (VMMap) | VMMap read first (n=5, with xr): Heap 55.4-58.3, Private Data 28.5-29.7, Image 9.5, Thread Stack 8.7-8.8, total 103.1-105.2 | **REFUTED for the Heap figure.** Private Data is confirmed. The cited snapshots (`M-PRIV\r1,r3,r4\tray-a.mmp`) sum to 112.8-113.9, not 106-108. They were taken after a `perf.memory {breakdown}` call (`privrun.py` calls it before VMMap), and that call adds about 9-10 MiB of Heap (section 3). The user's own Heap of 61.0 does not look inflated: its VMMap total (103.8) is 3.8 below its own private reading, the same offset as my uninflated copies (3.5-3.6) |
| 4 | 1.3: freed heap that stays committed, fresh tray "about 26-33 by VMMap, about 39-43 by the program's own heap walk"; after a session "48-56 by VMMap, about 90 by the heap walk" | Fresh tray: VMMap Heap minus allocated = 22.2-24.3 (n=3), and 23.7-24.5 on the xr copies. The debugger (`cdb !heap -s`, read before any other tool) shows process-heap Free 23.4 and 24.7 (n=2, fragmentation 34-35 %). After a session: 44.8-54.7 (VMMap Heap 86.9-98.1 minus allocated 42.1-43.4) | **REFUTED for 39-43 and about 90.** The 26-33 is also a little high (see below) |
| 5 | 3.2: Qt's GDI font database saves 21.7-26.4 in the tray (n=3) | GDI: 82.4, 86.2, 83.1 (82.4-86.2) against the default's 106.7-108.6. Saving 20.5-26.2 range to range, 22.4-24.3 paired by round, 23.7 mean. Private Data 11.6 in all three (default 29.4-29.7). Four-MiB Private Data regions: 2 holding 4.46 (default 6-7 holding 22.2-22.6). Heap 49.7-53.5. Handles 476-496 (default 1151-1173) | **CONFIRMED** |
| 6 | 3.4: smaller V4 (QML JavaScript engine) stacks save 4.5 MiB committed (n=1) | `QV4_JS_MAX_STACK_SIZE=1048576` with `QV4_GC_MAX_STACK_SIZE=524288`. The stack blocks were 1.26 + 0.51 in all three runs (default 4.26 + 2.01): exactly 4.50 less each time. Private Data 24.0-24.3 (default 29.4-29.7). Total private 104.3, 97.4, 102.3 (97.4-104.3), but the total is noisy because Heap varies 51.3-58.3. privWS 13.7-15.1, no change | **CONFIRMED** as a 4.5 MiB block saving, now n=3. A total-private saving of that size cannot be resolved inside the heap's spread |

Detail on claim 4: what the README calls "the program's own heap walk" is not a walk. `perf.memory` reads Windows' `HeapSummary` counters (`native/crates/os_win/src/memory/heaps.rs:37`), and those counters cannot be committed private memory:
- **Fresh tray.** `HeapSummary` committed (75.6-76.4) plus VMMap's Private Data, Image and Stack comes to 123.2-124.3. That is more than the process's whole committed private bytes (106.7-108.6).
- **After a session.** The same sum is 184.3-190.1, against 143.8-154.9.
- **Three tools on the same fresh copy (xr-1, xr-2).** They disagree: VMMap Heap 57.8 / 58.3, debugger Commit 67.4 / 70.5, `HeapSummary` committed 75.0 / 78.1.
- **The free figures.** VMMap and the debugger agree on about 22-25 MiB of free heap on a fresh tray.

Consequence for 3.1, the segment heap: its upper bound should read about 22-25 MiB on a fresh tray and about 45-55 after a session, not "26-43" and "48-90". It is still an estimate, and still untested.

## 2. Not re-measured, and why

- **3.1, segment heap.** Not run. Testing it is the user's question 1 in README section 5, and running it here would decide that question for them. Read-only checks:
  - Neither `gremlin_app.exe` (deploy) nor the user's `gremlin_platforms.exe` has an embedded manifest (no `<assembly` bytes in either file).
  - No external `.manifest` file sits beside either .exe.
- **3.3, avoiding the Chinese and Japanese fonts.** Untested in the report too; it is part of the user's question 2a. One new observation: after a session there are 8-9 four-MiB Private Data regions holding 26.4-27.2, against 6-7 holding 22.2-22.6 on a fresh tray. So a session appears to add about one more 4 MiB font block (+4-5 MiB). This fits the README's "+3 to +6 of Private Data", but whether the new block holds font data is unverified (content not read).
- **3.7, unloading the main window's frame.** Not re-run. It needs a patched QML copy and was outside the time budget.

## 3. Measuring side effects (corrects README's last paragraph of section 4 and `PRIVATE-DATA.md` section 4)

| Read | Private before → after | n | Source |
|---|---|---|---|
| VMMap snapshot | +0.0. In 12 runs the private reading at the next call equalled the tray60 row; in the xr runs it was 108.7 → 108.7 | 12 + 2 | `*/calls.json`, `xr-*/rows.jsonl` |
| `cdb -pvr !heap -s` (noninvasive) | +0.0 (108.7 → 108.7) | 2 | `xr-*/rows.jsonl` |
| `perf.memory {breakdown:true}`, first call | +9.8 and +8.7. All of it is VMMap Heap (57.8 → 67.6 and 58.3 → 67.1); privWS +36 to +38 | 2 | `xr-1`, `xr-2` |
| `perf.memory {breakdown:true}`, second call | +0.1 | 2 | same |

- "A VMMap snapshot adds 8.4-11.1 MiB" is **REFUTED**. In `privrun.py` the breakdown call ran just before each snapshot, so the rise came from the breakdown.
- `HeapSummary`'s committed and allocated figures were identical in the first and second breakdown calls (75.0 / 33.25 and 78.09 / 34.59), even though the first call had just added about 9 MiB of Heap. They do not track that growth.

## 4. Other checks

- **Tool windows are destroyed on close: CONFIRMED by reading the code.** `qml/helpers.js:47-53` raises a window that is still open. The close path is lines 103-112: the `closing` handler deletes the `_openWindows` entry, then `Qt.callLater` calls `window.destroy()`.
- **Qt categories Memory rule name: CONFIRMED.** `native/crates/app/src/qt_categories.rs:26` has `qt.qml.gc.allocator=true`. The deployed `Qt6Qml.dll` contains `qt.qml.gc.allocatorStats` and `qt.qml.gc.statistics` but no `qt.qml.gc.allocator` category of its own.
- **Stall-report cache: CONFIRMED by reading the code.** There is a static `EXPORTS` map (`native/crates/os_win/src/stall_report.rs:428`), and `module_exports` returns `found.clone()` on every lookup (line 439). The cache's size was not re-measured, because that needs a stall.
- **Icon font: PARTLY CONFIRMED.**
  - `res/gfx/bootstrap-icons.otf` is 1,112,868 bytes (1.06 MiB). That matches the 1.06 MiB DirectWrite allocation exactly.
  - The 2.00 MiB `FontLoader` read buffer does not match the file's size. What it is remains unverified.
  - New observation: the same font is registered twice. Once at start by `QFontDatabase::addApplicationFont` (`native/crates/ui_shim/src/app.cpp:140`), and once by the QML `FontLoader` (`qml/BootstrapIcons.qml:13`, source `qrc:///BootstrapIcons` from `qml/Main.qml:753`, also `qml/ScriptManager.qml:174`).
  - Whether both registrations keep a copy in memory is unverified. The start-up one falls inside the untracked first seconds of `HEAP.md`.
- **Discard M-PRIV r2: CONFIRMED as labelled.**
  - `M-PRIV\r2\rows.jsonl` has pid 27684, with 487.3 private at start.
  - Its home folder was created at 08:22:58.96, inside the window HEAP.md gives for the stack-trace flag (08:22:56-08:23:18, HEAP.md's own clock).
  - That the 64 KiB blocks are the trace database stays unverified.
- **Raw files behind other figures: match.**
  - `M-SWITCH\default-r1..3.jsonl`: tray 105.0, 109.1, 109.3.
  - `M-PRIV\r1,r3,r4` default 106.7, 108.6, 107.7; `r7,r9,r10` GDI 82.2, 85.0, 84.0; `r8` small stacks 101.8.
  - `M-HEAP\N1..N3` tray60 155.0, 153.6, 153.0.
  - `M-USER\tray60.mmp`: 103.8 total, Heap 61.0, Private Data 23.9.
  - `user-old-tray.mmp`: 126.6.
  - `M-BASE\results.json`: matches its table.
- **Small correction.** In SWITCHES.md, the row the README cites as "tray 60 s" (`tray_wait`) is about 90 s after tray-in. Its `tray_in` row is at 30 s. The two rows are identical, so no figure changes.

## 5. Housekeeping

- **GFlags.** There is no `Image File Execution Options\gremlin_app.exe` key (`reg query` and PowerShell `Test-Path` both say so), and none for `gremlin_platforms.exe`. That key is where `gflags /i` stores the flags, so `+ust` is not set. The system-wide `Session Manager\GlobalFlag` is 0.
  - `gflags.exe /i` itself could not be run: it needs elevation, and an elevated start produced no output.
  - Nothing was changed.
- **Test copies.** All 14 of mine ended by their own `program.exit`; none was killed. After the last run the only Gremlin process running is the user's own `gremlin_platforms.exe` (pid 30560, started 08:19:05), which was not touched. No VMMap, cdb or qml.exe is left running.

## 6. What the README should change (for M-REPORT or the lead)

1. **Section 1.2, column "Test copies, fresh tray".** Use Heap 55.4-58.3 and total 103.1-105.2 (VMMap read first, n=5), or mark the 65.6-66.6 as taken after a breakdown call.
2. **Section 1.3 and "In one sentence".** The freed-but-committed heap is about 22-25 MiB on a fresh tray (VMMap and the debugger agree) and about 45-55 after a session. Drop the 39-43 and "about 90" figures, which come from `HeapSummary` and are not committed private memory.
3. **Section 1.3 wording.** Call the source "`HeapSummary` counters (`perf.memory` breakdown)", not "the program's own heap walk".
4. **Section 3.1 and question 1.** Change the saving's upper bound to about 22-25 MiB fresh and about 45-55 after a session (estimate).
5. **Measuring side effects.** The breakdown call adds about 9-10 MiB, all of it Heap. VMMap and the noninvasive debugger add nothing.
6. **Section 3.5.** Add that the icon font is registered twice (`app.cpp:140` and the QML `FontLoader`), and that the 2.00 MiB buffer is not the font file's size (unverified).
