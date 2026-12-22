# Windows segment heap and the combined cuts: tray memory (2026-12-22, 14:35 to 15:10)

Measured by M-SEG on the dev 2.0.7 program (`E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe`). Question: does Windows' segment heap (Windows' newer heap, which returns freed memory to the system) lower the committed memory, above all in the tray, where 22-25 MiB of freed heap stays committed on a fresh tray and about 45-55 after a session (`CHECK.md`, claim 4)? Nothing in the program or in the deployed folder was changed. Units are MiB (1,048,576 bytes). The measure is committed private bytes (Windows' `PrivateUsage`). "privWS" is the private working set (the part held in RAM). "n" is the number of copies; ranges are lowest to highest.

## 1. Method

- **The segment-heap copy.** `E:\RustBuild\act-stage2-deploy\app` and `res` were copied to `E:\RustBuild\mem\measure\M-SEG\app-seg` and `...\res`. `gremlin_app.exe` has no embedded manifest (`mt.exe -inputresource:gremlin_app.exe;#1` answers "the specified resource type cannot be found"; `CHECK.md` found no `<assembly` bytes either), and no external one existed. So the copy got an external `gremlin_app.exe.manifest` with `<heapType xmlns="http://schemas.microsoft.com/SMI/2020/WindowsSettings">SegmentHeap</heapType>` inside `<application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>`. The exe itself was not edited. The per-program registry setting was not used (not approved).
- **The default copy** is the unchanged deploy exe. **The combination copy** is the segment-heap copy with `QT_QPA_PLATFORM=windows:fontengine=gdi` (Qt's GDI font database) and `QV4_JS_MAX_STACK_SIZE=1048576`, `QV4_GC_MAX_STACK_SIZE=524288` (smaller script-engine stacks).
- **Every copy** was started through `tools/memory_parts.py` `Run` (which uses `tools/test_copy.py --test-home`), in its own home under `E:\RustBuild\mem\measure\M-SEG\runs\<tag>\home`, with a copy of `E:\RustBuild\backup-2026-12-22-devinstall` as data. `program.paths` was checked by the tool before any step, and again afterwards in all 18 `calls.json` files: every folder is inside the copy's own home, the copied program folder or the copied `res`; none is under `C:\Users\Stacie\Gremlin Platforms`. The real-data fingerprint guard (`test_copy.RealDataGuard`) wrapped every run and raised nothing.
- **Two kinds of copy per variant.** *Fresh*: start, 30 s settle, read ("shown"), minimize to the tray, wait 60 s, read ("tray fresh"). *Session*: start, 30 s settle, read, Device Library and Device Mapping Editor each opened 5 s and closed, 30 s settle, read ("shown after session"), tray, 60 s, read ("tray after session"). All reads are process counters (`PrivateUsage`, private working set); no VMMap and no `perf.memory {breakdown}` call was made before a read, so the 9 MiB breakdown rise does not enter the figures.
- **Order.** Two copies at a time, one on DISPLAY5 and one on DISPLAY6 (main screen never used; every first read shows the window on its side screen), different variants paired in the same round, eight rounds in an interleaved order (`rounds.sh`) after one proof round of a default and a segment copy (those two are counted as the first fresh copy of each). Free RAM was 39 GB at the start. 14:39 to 14:57 for the 16 round copies, plus two proof copies before them.
- **Processor use.** The program's user plus kernel processor seconds (`GetProcessTimes`) over the last 30 s of the 60 s tray wait, as a share of one core. Then a longer check: two default and two segment-heap copies, 180 s window (30 s to 210 s in the tray).
- **Clean session.** Every copy's `system.log` was read: no ERROR line and no stall, "not responding", panic or crash line in any of the 18; the 18 logs differ from each other only in time stamps and call counters (the 6 default session copies, the 6 segment-heap ones and the 6 combination ones have the same lines, 24 lines per fresh copy and 46 per session copy). No "Test mode" warning is new.

## 2. Heap-type proof

Non-invasive debugger attach (`cdb.exe -pv -p <pid>`, symbols only from the local cache `C:\ProgramData\Dbg\sym`, no downloads), reading the process heap handle at `PEB+0x30` and the 32-bit signature at `heap+0x10`, then `qd` (detach). Both copies were in the tray, 60 s after tray-in.

| Copy | PEB.ProcessHeap | dd heap+0x10 | Means |
|---|---|---|---|
| Default (`p-def`, pid 31556) | `0x00000194_2aa00000` | `ffeeffee` | NT heap |
| Segment-heap copy (`p-seg`, pid 26660) | `0x00000297_de000000` | `ddeeddee` | segment heap |

The external manifest was honoured on this Windows (10.0.26200): nothing else about the two copies differs, so the lower figures below are due to the heap type. The attach left the numbers alone (93.1 before and 93.2 after the attach for the segment copy; 102.8 and 102.8 for the default). Raw: `runs/p-seg/cdb.txt`, `runs/p-def/cdb.txt`. The combination copies were not attached; they use the same exe and manifest (not proven for them one by one).

## 3. Results

| Variant | Tray fresh (private) | Tray after session (private) | Shown, fresh copies (private) | Processor in the tray (30 s window) | n | Raw data |
|---|---|---|---|---|---|---|
| Default | 105.8 (102.8-107.5) | 146.8 (142.5-153.4) | 339.7 (336.3-341.6) | 0.5 % (0.4-0.6) | 3 fresh + 3 session | tray fresh 107.5, 107.2, 102.8; tray after session 144.5, 153.4, 142.5; shown 341.2, 341.6, 336.3; shown after session 396.9, 401.5, 393.7 |
| Segment heap | 92.9 (92.5-93.2) | 114.8 (113.5-116.3) | 331.9 (331.5-332.5) | 0.8 % (0.5-1.1) | 3 + 3 | tray fresh 93.1, 93.2, 92.5; after session 113.5, 116.3, 114.4; shown 331.5, 332.5, 331.5; shown after session 356.8, 364.0, 357.1 |
| Segment heap + GDI fonts + small script stacks | 66.4 (65.3-67.6) | 88.4 (88.0-88.6) | 308.9 (304.3-317.7) | 0.7 % (0.4-1.2) | 3 + 3 | tray fresh 67.6, 66.2, 65.3; after session 88.6, 88.4, 88.0; shown 317.7, 304.8, 304.3; shown after session 328.2, 327.8, 326.9 |

Means with ranges in brackets. "Shown" is the start row of the three fresh copies of each variant (30 s after start, before any session); the start rows of the three session copies agree: default 343.3-349.9, segment 334.5-341.2, combination 303.8-306.0. Per-copy rows are in `runs/<tag>/rows.jsonl`; the table script is `summ.py`. Pairing note: the rounds paired different variants (and sometimes different modes), so a given default copy was not always beside a given segment copy; the ranges do not overlap in any column, so that does not change the answer.

Savings against the default (mean against mean; the ranges do not overlap in any column):

| Column | Segment heap alone | All three cuts together |
|---|---|---|
| Tray fresh | -12.9 (-10 to -15 range against range) | -39.4 |
| Tray after session | -32.0 (-27 to -40) | -58.4 |
| Shown, fresh | -7.8 | -30.8 |
| Shown after session | -38.1 (default 393.7-401.5 against 356.8-364.0) | -69.8 |

Notes on the table:
- **Longer in the tray the segment heap keeps falling.** In the four 180 s copies (private read at 210 s in the tray): default 104.9 and 102.4, segment heap 82.9 and 89.1 (both with 15-16 threads). So after 3.5 minutes the segment-heap copy is about 19 MiB lower than the default, against 12.9 at 90 s (60 s is the plan's figure; the 210 s values are n=2 each and the step from 60 s is a single comparison of different copies; unverified as a trend). The default copy does not fall with time (`USER.md`: 60 s and 5 min agree within 0.4).
- **Processor.** 30 s windows are small counts (0.1 to 0.3 processor-seconds) and the segment copies read 0.1 to 0.5 points higher on average. The 180 s windows, which are six times longer, give default 0.77 and 0.60 %, segment heap 0.68 and 0.74 % of one core (1.08-1.39 against 1.22-1.33 processor-seconds): no difference. Conclusion: no rise visible; the measurement cannot resolve a difference below about 0.2 points.
- **The segment heap does not release everything:** the fresh tray is still 93 against the Qt floor of 32-38 in `README.md` 1.1, and the combination 66.
- **Private working set in the tray is somewhat higher** with the segment heap: fresh 13.8-17.5 (default 14.9-15.2), after a session 14.6-21.1 (default 12.0-12.9), and 18.9-20.4 for the combination after a session. That is memory held in RAM, a few MiB; the committed total falls, the part in RAM may rise by up to about 8 MiB after a session. Cause not investigated.

## 4. What it means

- Windows' segment heap works here, with no code change: one manifest file or one resource in the exe. It lowers the tray's committed memory by about 13 MiB fresh and about 32 MiB after a session (12 % and 22 %), and the shown program by about 8 MiB fresh and 38 MiB after a session. It does not reach the upper bound set in `CHECK.md` (22-25 and 45-55): about half of the freed heap stays.
- All three cuts together take the tray to 66 fresh and 88 after a session, a saving of 39 and 58 MiB (37 % and 40 %). The cuts are about additive: segment heap 12.9, GDI fonts 23.7 and the stacks 4.5 from `CHECK.md` add up to 41 against the 39.4 measured.
- The README's section 3.1 effort for the real change: nothing in the Rust code is needed; the manifest goes into the build (resource or `.manifest` merged into the exe by the build; where, and its spec statement 14-native, are for the lead).

## 5. Risks

- **Allocation speed and start time were not measured** (only memory and the processor in the tray). Qt, the graphics drivers and Python all use the process heap, so all of them moved to the segment heap in these copies and ran cleanly through a start, two tool windows and the tray (no error line in any of the 12 segment-heap and combination logs); that is not a long-run or a Run-mode (live input) test.
- **Not tested:** a Run with real or fake device input, the full set of tool windows, a long session, the installed (signed) exe, the Device Helper, Gremlin Input Tester and gremlin-ctl programs (the manifest applies to `gremlin_app.exe` only; they were not started).
- **Higher private working set** in the tray (section 3).
- **Third-party code:** the segment heap changes behaviour for code that relies on the NT heap's internals (some debugging tools and heap-checking tools; `!heap` output differs). None was seen here.
- The external manifest depends on the file sitting next to the exe and on Windows reading it; a build would embed it instead, and that variant was not tested (the embedded form is the one Microsoft documents; an embedded manifest is also what makes Windows ignore an external one).

## 6. Unverified points

- The 210 s figures (n=2 each) and whether the fall in time is real.
- The memory type that the segment heap saves (VMMap Heap, Private Data, or both): no VMMap was taken here.
- Why the private working set is higher.
- Whether the saving holds on the user's own copy (their data and days of use; the previous copy of the user was 126.6 after a day of use) and on other Windows builds; Microsoft documents the setting for Windows 10 version 2004 and later (read from memory; not checked here).
- Whether the combination copies run with the segment heap (the same exe and manifest as the proven copy, not attached with the debugger).

Raw files: `E:\RustBuild\mem\measure\M-SEG\` (`seg.py`, `rounds.sh`, `cpu.sh`, `summ.py`, `runs\<tag>\rows.jsonl`, `calls.json`, `cdb.txt`, `<tag>.out`). Not in git.
