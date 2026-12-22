# CHECK-SEG: independent check of SEGMENT-HEAP.md (2026-12-22, 15:09 to 15:36)

Checked by CHECK-SEG against `SEGMENT-HEAP.md` (M-SEG). The job was to try to refute its headline claims by re-measuring them on my own test copies, and to re-check its heap-type proof. Units are MiB (1,048,576 bytes). "Private" is committed private bytes (Windows' `PrivateUsage`), the target figure. "privWS" is the private working set. Ranges run lowest to highest. "Paired" means the default and the segment-heap copy ran in the same round, side by side.

## 1. Method

- **My own copies** are in `E:\RustBuild\mem\measure\CHECK-SEG\`:
  - `app-nom` is a byte-identical copy of `E:\RustBuild\act-stage2-deploy\app` with no manifest. It is my default.
  - `app-seg` is the same copy plus my own `gremlin_app.exe.manifest` (`heapType` `SegmentHeap`).
  - `res` is one copy of the deploy `res`, shared by both.
  - So my default and segment-heap copies differ only by the manifest file. This also rules out the folder as a cause, which M-SEG's default (the deploy folder itself) could not.
  - `gremlin_app.exe` has the same SHA-256 (`c84149bf…a0e2`) in the deploy folder, in both of my copies and in M-SEG's `app-seg`. M-SEG's `app-seg` differs from the deploy folder only by its manifest (`diff -rq`).
- **Combination copies** use `app-seg` with `QT_QPA_PLATFORM=windows:fontengine=gdi`, `QV4_JS_MAX_STACK_SIZE=1048576` and `QV4_GC_MAX_STACK_SIZE=524288`.
- **Starting copies.** Every copy was started through `tools/memory_parts.py` `Run`, which uses `tools/test_copy.py --test-home`.
  - Each copy had its own home under `runs\<tag>\home`, with data copied from `E:\RustBuild\backup-2026-12-22-devinstall`.
  - `Run.start` checked `program.paths` before any step. No path in any of the 18 `calls.json` files is under `C:\Users\Stacie\Gremlin Platforms`.
  - The real data folder was fingerprinted before and after each copy (`test_copy.RealDataGuard`). It was the same every time, and the guard raised nothing.
- **Steps** are the same as M-SEG's:
  - Start, then a 30 s settle, then the "shown" read.
  - Session copies only: Device Library and Device Mapping Editor each opened for 5 s and closed, then a 30 s settle, then the "shown after session" read.
  - Then into the tray, wait 60 s, then the "tray" read.
  - All reads are process counters. No `perf.memory` and no VMMap call was made. The debugger ran only after the tray read.
- **Rounds.** Nine rounds, two copies at a time, one on DISPLAY5 and one on DISPLAY6, swapping screens between rounds:
  - three fresh pairs and three session pairs (one default and one segment-heap copy in each pair);
  - two combination rounds (n=2 fresh and n=2 session);
  - one long pair (one default and one segment-heap copy, read at 60 s and again at 210 s in the tray, in the same copy).
  - Free RAM was 37.2-39.3 GB at every start.
- **Processor.** User plus kernel processor seconds (`GetProcessTimes`) were read at tray-in, at +30 s and at +60 s. This gives two windows: 30-60 s (M-SEG's window) and 0-60 s. The long pair also gives 60-210 s.
- **Heap type.** A non-invasive `cdb -pv` attach (symbol path `srv*C:\ProgramData\Dbg\sym` only, with the `_NT_SYMBOL_PATH` variables removed, so nothing could be downloaded), made after the tray read, on one default, one segment-heap and one combination copy. Commands: the signature at `poi(PEB+0x30)+0x10`, `dt` of both heap structures' signature fields, then `!heap -s`.
- **Scripts:** `chk.py`, `rounds.sh`, `long.sh` and `summ.py`. Raw files are under `runs\<tag>\` (`rows.jsonl`, `calls.json`, `cdb.txt`, and the logs in `home`). They are not in git.

## 2. Verdicts

| # | Claim (SEGMENT-HEAP.md) | Verdict | My figures | Its figures |
|---|---|---|---|---|
| 1 | The external manifest is honoured and the heap type changes. The exe has no embedded manifest. | **CONFIRMED**, with stronger proof | Default pid 4976: signature `ffeeffee`, and `!heap -s` lists NT heaps only (process heap Commit 70,444 K, Free 26,291 K). Segment pid 37828: `ddeeddee`, and `!heap -s` lists the process heap plus 4 more heaps as segment heaps (process heap Committed 42,564 K). `dt` puts `_HEAP.SegmentSignature` and `_SEGMENT_HEAP.Signature` both at +0x10. The exe holds 0 `<assembly` or `heapType` bytes (ASCII and UTF-16). The attach changed private by 0.0 (default) and 0.0 (segment) | pids 31556 `ffeeffee` and 26660 `ddeeddee`. Attach effect 0.0-0.1 |
| 2 | (Its unverified point) The combination copies run on the segment heap | **CONFIRMED** (newly proven) | Combination pid 38540: `ddeeddee`, with the same 5 segment heaps (process heap Committed 38,776 K). GDI fonts are active: 476-479 handles in the tray against 1,151-1,176 for the default (CHECK.md's GDI signature is 476-496) | not attached |
| 3 | Tray fresh: the segment heap cuts about 13 | **CONFIRMED** | Default 105.0 (104.1-105.8), segment 92.1 (90.8-92.8), n=3 each, ranges apart. Paired cuts 11.5, 14.2 and 13.0, mean 12.9 | 105.8 (102.8-107.5) and 92.9 (92.5-93.2). Cut 12.9 |
| 4 | Tray after a session: the segment heap cuts about 32 | **CONFIRMED** | Default 146.5 (143.6-149.6), segment 114.6 (114.4-114.7), n=3 each. Paired cuts 29.0, 31.5 and 35.2, mean 31.9 | 146.8 (142.5-153.4) and 114.8 (113.5-116.3). Cut 32.0 |
| 5 | Combination, tray fresh: 66.4, a cut of 39 | **CONFIRMED** | 65.8 (65.2-66.4), n=2. Cut 39.2 against my default | 66.4 (65.3-67.6), n=3. Cut 39.4 |
| 6 | Combination, tray after a session: 88.4, a cut of 58 | **CONFIRMED** | 88.7 (88.5-88.9), n=2. Cut 57.8 | 88.4 (88.0-88.6), n=3. Cut 58.4 |
| 7 | Shown: the segment heap saves 8 fresh and 38 after a session | **PARTLY CONFIRMED** (direction yes; the fresh figure is larger in mine) | Fresh: default 343.8 (339.6-346.2), segment 330.9 (329.4-331.8). Cut 12.9, paired 14.4, 10.2 and 14.1: every pair is above 8. After a session: 391.3 (380.8-397.7) against 355.8 (353.8-358.9). Cut 35.5, paired 38.8, 27.0 and 40.9. Combination shown: 309.3 (308.7-309.9) fresh and 327.2 (326.8-327.5) after a session | Cut 7.8 fresh (339.7 against 331.9) and 38.1 after a session. Combination 308.9 and 327.6 |
| 8 | The segment heap gets about half of CHECK.md's upper bound (22-25 fresh, 45-55 after a session), and the three cuts add up (12.9 + 23.7 + 4.5 = 41, against 39.4 measured) | **CONFIRMED** (arithmetic, with my figures) | 12.9 of 22-25, and 31.9 of 45-55. 12.9 + 23.7 + 4.5 = 41.1, against 39.2 measured. GDI alone and the stacks alone were not re-measured (CHECK.md's figures) | as stated |
| 9 | The processor in the tray does not rise; differences under about 0.2 points cannot be resolved | **PARTLY CONFIRMED** (no rise above 0.2 points, but a small rise is likely) | In 6 of 7 same-round pairs the segment copy read higher. 0-60 s window: default 0.66 % (0.29-0.94), segment 0.83 % (0.55-1.09), n=7 each, +0.17 points. 30-60 s window: 0.60 (0.21-0.89) against 0.74 (0.36-1.04), +0.14. 150 s window (n=1 each): 0.47 against 0.64 % (0.70 against 0.95 processor-seconds). That is about 0.1 processor-second more per minute. Not proven (sign test 6 of 7, p about 0.13), and tiny either way | 30 s: 0.5 and 0.8 %. 180 s: 0.77 and 0.60 against 0.68 and 0.74 %. "No rise visible" |
| 10 | The private working set in the tray is a few MiB higher with the segment heap | **CONFIRMED** | After a session: segment 14.3, 14.8 and 20.3, against default 12.6, 13.1 and 13.2. Combination 20.2-20.4. Fresh is mixed: segment 13.9-17.6 against 15.0-15.4 (n=4 each) | 14.6-21.1 against 12.0-12.9 |
| 11 | The segment heap keeps falling with time in the tray (210 s copies 82.9 and 89.1, different copies, unverified) | **NOT REPRODUCED** (n=1, but in the same copy) | Same copy, 60 s to 210 s in the tray: segment 93.1 to 92.6 (-0.5), default 104.0 to 104.1. At 210 s the cut is 11.5, not about 19 | 82.9 and 89.1 against 104.9 and 102.4, read only at 210 s |
| 12 | The sessions ran cleanly, and the logs are identical between the variants | **CONFIRMED** | No ERROR or CRITICAL line, and no stall, not-responding, panic or crash line, in any of my 18 `system.log` files. Five pairs compared after removing times and numbers (default/segment fresh and session, default/combination session): 0 lines differ. Each session log has 5 `window.close … No window called '…'` API warnings. They come from the driver closing Device Mapping Editor side windows that had already closed, and appear in every variant and in M-SEG's logs too | none in 18 logs |
| 13 | Incidents: "every copy was stopped by its own program.exit (no kills)" | **REFUTED** for its 4 processor copies | `M-SEG\cpu-def-1.out`, `cpu-def-2.out`, `cpu-seg-1.out` and `cpu-seg-2.out` each end with `killed pid … after 30.0 s` (pids 29156, 17180, 14980, 34832). program.exit did not end them, and the tool killed each by its own pid. My 2 long copies were killed the same way (pids 2140 and 5860). Its 18 main copies and my 16 round copies all ended by program.exit (exit code 0). Not in its report either: every copy, its and mine, had one window shown briefly on DISPLAY1 that the screen guard moved at once (`guard_log`: `Qt6112QWindowIcon (-11, -585, 1761, 596) on DISPLAY1`, 1 move per copy) | "no kills" |
| 14 | Real-data check: the guard raised nothing, and no `program.paths` entry is under the real data folder | **CONFIRMED** for my 18 copies | Fingerprint identical before and after every copy. `program.paths` checked before any step, and no path is under `C:\Users\Stacie\Gremlin Platforms` | the same for its 22 copies |

## 3. Notes

- **My default matches its default.** My default is a copy of the deploy folder, theirs is the folder itself, and the figures agree: tray fresh 105.0 against 105.8, after a session 146.5 against 146.8. So the folder plays no part, and the manifest alone explains the cut.
- **The debugger's heap figures overstate the cut.** `!heap -s` shows the process heap's committed memory 27 MiB lower on the segment heap (68.8 against 41.6). The process's total private memory is only 11.5 lower in the same pair. CHECK.md already found that the debugger's NT-heap Commit reads above VMMap's Heap. Where the rest goes is unverified; no VMMap was taken.
- **Side finding (cause unverified): the control pipe stops answering after a longer time in the tray.** It happened in both variants, so it is not a segment-heap effect.
  - In all 6 copies left 3.5-4 minutes in the tray (M-SEG's 4 processor copies and my long pair), `system.log` has no API line after the last call at 60 s, and `program.exit` did not end the copy.
  - In my long pair, the 210 s memory read was taken at about 15:33:07 (from the process counters, which need no pipe). Its row was written at 15:33:47, after the row's `qt.log` pipe call returned. That gap is the client's 40 s call timeout. The kill followed at 15:34:17, after the tool's 30 s exit wait. So the pipe call almost certainly timed out (inferred from the file times; the error itself is swallowed by `Run.record` and was not logged).
  - The process was still using the processor (0.47-0.64 % of one core). Threads fell from 20-21 to 15-16 in both variants.
  - Whether the program's main thread or only its control pipe stopped is not known. The lead may want to look at this as a possible program problem in the tray.
- **The processor reading differs from M-SEG's in kind, not in size.** M-SEG's 180 s windows showed no difference. My pairs lean +0.14 to +0.17 points for the segment heap, which is below M-SEG's stated resolution. "Does not rise" is too strong; "no rise above about 0.2 points of one core" holds.

## 4. Incidents (mine)

- At most 2 copies of mine ran at once. Windows were on DISPLAY5 and DISPLAY6 (every read shows the main window there). Each copy had the one brief DISPLAY1 window that the guard moved (section 2, row 13).
- 16 copies ended by their own `program.exit`. The 2 long copies (pids 2140 and 5860) were killed by their own pid, through `Run.stop`, after `program.exit` did not end them in 30 s.
- I stopped nothing else. A `gremlin_app.exe` with pid 37624 (not mine) was running at 15:34. I did not touch it. The user's `gremlin_platforms.exe` (pid 30560) was not touched.
- I changed nothing in the deploy folder, the registry, GFlags or Image File Execution Options. Nothing was downloaded, nothing was built, and nothing was committed.
