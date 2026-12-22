# M2-WINDOWS: memory of pages and tool windows (2026-12-22)

Measured by M2-WINDOWS, 03:23 to 03:46. Tool: `tools/memory_parts.py` (unchanged). Figures are MiB (MB as 1,048,576 bytes). "Private" = private bytes (PrivateUsage); "privWS" = private working set as the tool computes it (share count <= 1 pages, not the Windows WorkingSetPrivate counter). Raw files: `E:\RustBuild\mem\M2-WINDOWS\run-A.jsonl`, `run-B.jsonl`, `run-C.jsonl`, `run-D.jsonl` (one JSON line per step), each with `.qtlog.txt`; `steps-A..D.json` are the step files, `console-*.txt` the printed tables, `analyse.py` and `analysis.txt` the evaluation (every number below comes from `analysis.txt`).

## Method

- Default backend (D3D11, adapter 0 RTX 4090), on-screen (`--platform windows`), copy of the user data (`E:\RustBuild\backup-2026-12-21-release`) with the recipe's safety steps, test mode, own temp home per run. Main window on DISPLAY5 (runs A, B) or DISPLAY6 (runs C, D); no window was ever listed on DISPLAY1.
- Four copies ran at the same time (and other measurers' copies besides). That does not change one process's private memory, but it slows steps down.
- Runs A, B, C: identical step file (3 repeats). Start row, 20 s idle, then 3 rounds of: 6 page changes (`view.home`, `view.deviceBindings`, `tools.logical`, `tools.oscMonitor`, `view.xboxOutput`, `view.home`), then 14 tool windows each opened (row 3 s after open), closed, 10 s wait, row (13 s after close); `close_all` + 10 s row at the round's end. Then tray in (row 3 s and 13 s after), tray out (3 s and 13 s after). Windows: deviceLibrary, deviceMappingEditor, options, search, health, history, liveLog, vjoyViewer, help.guide, help.whatsNew, screenSaverMode, help.about, deviceInfo, configureInput.
- Run D (1 repeat only): the other 11 window commands, no page steps, 3 rounds, tray: calibration, hidhide, xboxSetup, drivers, configureOutput, devicePack, autoMappingTool, manageModes, plugins.window, help.updates, help.diagnostics.
- Settle after a step was shorter than the 20 s asked for: 3 s after open (the "open" row), 13 s after close (the "closed" row; the program frees graphics after 1.5 s, Qt later). Later releases (over 13 s) are not seen. This is a deviation from the brief.
- "Cost" = private at the open row minus private at the row before the open (the previous window's closed row). "Left" = closed row minus that same row before. Ranges are min-max of the 3 repeats (run D: n=1, no spread).
- Not reachable: no command id exists for the Keyboard page or the Output View page, and `view.deviceBindings` shows whatever device the program had selected (not verified which). `tools.logical` and `tools.oscMonitor` are the page commands (not window commands) that were used for Logical Device and OSC (that they show those pages is unverified: only the memory rows were read, no screenshot). Input Tester excluded as asked.

## Baseline and tray

| Row | Private | privWS | handles | threads | repeats |
|---|---|---|---|---|---|
| Start (first row, 3 s after exit of start) | 400.5-402.8 (A 400.5, B 400.7, C 401.6, D 402.8) | 219-220 | 2303 | 107 | 4 |
| After 20 s idle | 346.7-349.0 | 165-167 | 2306 | 108 | 4 |
| Tray in, +3 s | 244-252 (A, B, C), 167 (D) | 7.9-8.4 | 1180 | 20 | 4 |
| Tray in, +13 s | 200-212 (A, B, C), 131 (D) | 11-12.5 | 1180 | 20 | 4 |
| Tray out, +3 s | 488-495 (A, B, C), 415 (D) | 192 | 2316 | 102 | 4 |
| Tray out, +13 s | 433-441 (A, B, C), 360.5 (D) | 131-139 | 2318 | 103 | 4 |

- The program releases about 53 MiB by itself in the first 20 s after start (400 to 347).
- Tray in cuts private to about half and privWS to about 8 MiB; tray out brings it back up and then it settles lower (+13 s). Before tray in (end of round 3) the A, B, C copies had 462-469 private / 258-272 privWS; 13 s after tray out they had 433-441 / 139. So a tray round trip lowered private by about 30 MiB and privWS by about 120 MiB (the privWS drop partly because the window's graphics are rebuilt on demand; whether they refill later is not measured). Run D: 370 before, 360.5 after.

## Pages (private MiB, mean of 3 runs (min-max); privWS in `analysis.txt`)

Pages have no close, so the figure is the level while on that page.

| Page | Round 1 | Round 2 | Round 3 |
|---|---|---|---|
| Home (first visit) | 371 (347-398; n=6 rows incl. the return visit) | 438 | 453 |
| Device Bindings | 374 (374-375) | 434 (433-434) | 452 (450-454) |
| Logical Device | 386 (384-387) | 440 (437-441) | 458 |
| OSC (`tools.oscMonitor`) | 394 (392-395) | 445 (440-449) | 462 |
| Xbox Output | 401 (400-401) | 451 (447-454) | 464 (463-466) |

In round 1 each new page is 7-12 MiB above the one before (371, 374, 386, 394, 401) and the first visit of Home is above the idle 347 by about 24. The page levels in rounds 2 and 3 are not page costs: they carry what the windows of the previous round left (see "Rounds"). Handles stay 2286-2322 and threads 94-108 on pages, so pages cost no windows or threads.

## Tool windows (private MiB; cost = open minus before; left = closed minus before)

Round 1 (cold) and the mean of rounds 2 and 3 (warm). A, B, C: n=3; D (marked *): n=1.

| Window | Cost r1 | Cost r2/r3 | Left r1 | Left r2/r3 | privWS cost | handles / threads added |
|---|---|---|---|---|---|---|
| Device Mapping Editor | 241 (230-248) | 221 / 221 | +20 (20-21) | +11 / +14 | 136-154 | 1078-1082 / 72 |
| Configure Output * | 110 | 87 / 106 | +3 | +2 / +1 | 28-43 | 1088 / 74 |
| Device Library | 106 (96-117) | 82 / 90 | +10 (4-13) | -4 / -7 | 23-42 | 1102-1109 / 76-78 |
| Configure Input | 100 (98-100) | 101 / 94 | -4 | +4 / +2 | 24-27 | 1086 / 74 |
| Hidhide * | 93 | 76 / 64 | +1 | +6 / +1 | 23-27 | 1080 / 73 |
| Live Log | 89 (83-92) | 80 / 80 | +4 | -10 / -9 | 22-31 | 1085 / 74 |
| Search | 84 (83-87) | 87 / 87 | -9 | +8 / +9 | 23-24 | 1078 / 72 |
| History | 79 (68-95) | 84 / 87 | +1 | +8 / +5 | 19-22 | 1078 / 72 |
| Health | 87 (86-87) | 73 / 73 | +6 | -12 / -7 | 21-34 | 1078 / 72 |
| Device Pack * | 81 | 79 / 81 | 0 | +2 / +9 | 27-30 | 1100 / 77 |
| Plugins * | 80 | 81 / 70 | -1 | +7 / -10 | 17-27 | 1070 / 71 |
| Calibration * | 78 | 69 / 70 | +10 | -4 / -1 | 22-32 | 1075-1080 / 72 |
| Options | 77 (77-78) | 78 / 73 | 0 | -5 / -12 | 23-27 | 1067-1070 / 70-72 |
| Help guide | 67 (63-70) | 77 / 76 | -3 | -4 / +10 | 24-28 | 1078 / 72 |
| vJoy Viewer | 76 (75-77) | 77 / 75 | +3 | +5 / -1 | 15-17 | 1023 / 55 |
| Screen Saver Mode window | 67 (64-70) | 70 / 66 | +1 | -1 / +1 | 23-26 | 1089 / 75 |
| Drivers * | 69 | 66 / 59 | -5 | +3 / -6 | 17-24 | 1072-1094 / 72-76 |
| Auto Mapping Tool * | 62 | 60 / 53 | -3 | -5 / 0 | 16-22 | 1075 / 72 |
| Manage Modes * | 67 | 65 / 58 | +4 | -2 / 0 | 14-23 | 1073 / 72 |
| What's New | 65 (61-67) | 67 / 57 | 0 | 0 / -7 | 18-25 | 1078 / 72 |
| Diagnostics * | 64 | 54 / 52 | +3 | -6 / -6 | 15-24 | 1070 / 71 |
| Device Info | 56 (54-57) | 55 / 55 | +1 | +1 / 0 | 14-15 | 1028 / 72 |
| Updates * | 49 | 45 / 46 | +1 | +2 / +6 | 17-20 | 1068 / 71 |
| Xbox Setup * | 47 | 46 / 47 | +2 | -3 / +7 | 18-23 | 1073 / 72 |
| About | 41 (40-42) | 42 / 38 | +5 | +7 / +3 | 16-20 | 1068 / 71 |

(Costs are listed from largest to smallest by cold cost where possible; the order of the middle group is within the spread.)

## What the numbers say

1. Cost while open: the Device Mapping Editor is by far the largest, about 220-240 MiB private and 136-154 MiB private working set. Next, a group of about 80-110 MiB: Configure Output, Device Library, Configure Input, Hidhide, Live Log, Search, History, Health, Device Pack, Plugins, Calibration, Options. Everything else is 40-77 MiB. About is the smallest (about 40 MiB). Every window adds about 1,030-1,110 handles and 55-78 threads (vJoy Viewer fewest, 55); the number is nearly the same for a 40 MiB and a 100 MiB window, so a fixed cost per window (its own scene graph and graphics) dominates apart from the Editor.
2. What stays behind after closing: handles and threads return to the level before opening (2284-2299 and 92-94 after each close, from 2286 and 94 before). In private bytes, 13 s after close the leftover is within about +/-12 MiB for every window; only the Device Mapping Editor leaves a measurable positive residue in all 3 rounds (+20, +11, +14 MiB, spreads 20-21, 9-14, 6-20) and the Device Library in round 1 (+10, spread 4-13). The rest is inside the repeat spread, so no other window leaves a proven residue.
3. Rounds: private at the end of each round (A / B / C): 429.5 / 427.4 / 426.8, then 444.5 / 441.6 / 441.9, then 467.5 / 462.3 / 468.6 (privWS 248/240/244, 255/240/242, 272/258/264). It is still rising +15 then +24 MiB per round at round 3 in all three repeats, so levelling off is NOT shown for the page + 14-window mix. Run D (windows only, 11 windows, no pages, n=1) ended its rounds at 365.9, 368.6, 369.6 (+2.7, +1.0): flat. Window leftovers summed over the 14 windows of A-C are +35 (round 1), +8 (round 2), +1 (round 3) MiB, so the windows themselves level off; the rise in rounds 2 and 3 therefore does not come from the sum of the window leftovers I measured. It sits between the rows (page changes and the Qt memory that is freed later than 13 s, or growth of something the windows share). I did not isolate which; that needs a run with pages only for 3 rounds (unverified).
4. Compared with the user's running copy (538 private / 302 privWS after 6 h): the test copies reached 462-469 private / 258-272 privWS after about 15 min of 3 rounds with all windows, same order of size.
5. The first 20 s after start fall from 400 to 347 private; so "private at start" overstates the settled idle level by about 53 MiB.
6. Tray: confirmed again. Private drops about 220 MiB (to about 245), privWS to 8 MiB, and after coming out settles 30 MiB below its pre-tray level (private) and 120 MiB below (privWS).

## Ranking

By cost while open: 1 Device Mapping Editor (221-241); 2 Configure Output (87-110, n=1); 3 Device Library (82-106); 4 Configure Input (94-101); 5 Hidhide (64-93, n=1); 6 Live Log (80-89); 7 Search, History, Health, Device Pack, Plugins, Calibration, Options (70-87).
By what remains after closing: 1 Device Mapping Editor (+11 to +20 each round, all 3 repeats); 2 Device Library round 1 only (+10); everything else not distinguishable from 0 (+/-12).

## Unverified / limits

- Rounds 2 and 3 are slightly separated from round 1 by the sequence order (all windows in the same order, pages before them): an order effect is not excluded.
- Run D has one repeat only; no spread. A-C windows have 3 repeats (spread is min-max).
- Closed rows are 13 s after the close, not 20 s; slower frees are not seen. Three-second open rows may miss growth after 3 s (e.g. a window that loads data after opening).
- Four copies ran at the same time and 4+ other copies of other measurers; private bytes should not depend on that, but the timing of Qt's late frees might.
- The page names for Logical Device and OSC are taken from the command ids, not from a screenshot; Keyboard and Output View pages were not measured (no command id). Device Bindings was measured for whatever device the program had selected, not a chosen stick.
- No fake stick input or Run was started, so nothing here includes input handling.
- Private working set is the tool's share-count calculation (see the recipe), not the Windows counter.
- Handles per window (about 1,080) are from the count differences between the open row and the row before it.
