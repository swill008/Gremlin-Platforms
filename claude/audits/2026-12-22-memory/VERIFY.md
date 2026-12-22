# V-CHECK: independent check of the memory findings (2026-12-22)

Checked by V-CHECK, 03:50-03:58. Read RECIPE, GPU, OWNERS, M1-M4. Re-measured 5 copies (run together, so 5 concurrent copies) with a copy of M3-DATA's patched tool (`E:\RustBuild\mem\V-CHECK\mp_v.py`, which rewrites the copied configuration's `C:\Users\Stacie\Gremlin Platforms` paths to the copy's own folder; see finding 0). Settle 30 s before every row (the measurers used 3, 13, 20 or 23 s). Default D3D11 on the RTX 4090 unless marked. Raw: `E:\RustBuild\mem\V-CHECK\<run>.jsonl` and `.out.txt`. Figures are MiB private bytes (PrivateUsage) unless marked; privWS = the tool's share-count private working set.

## 0. Safety finding first: test copies wrote into the user's real data folder

The unpatched tool (`tools/memory_parts.py`, used by A-TOOL, M1, M2, M4) copies `configuration.json` as is. In the user's backup every folder setting points at the real folder: `global/files/data-folder`, `logs-folder`, `modules-folder`, `profiles-folder`, `history-folder`, `device-library-folder`, `plugins-folder`, `scripts-folder`, `export-folder`, `internal/last-profile`, `recent-profiles` (all `C:\Users\Stacie\Gremlin Platforms\...`). Only M3-DATA's copy rewrote them. Evidence read (read-only) in the real folder:

- `logs\logs.txt` (38 lines, last write 03:43): its first lines are a copy reading the real profile (`READ | Profile | from_xml | c:\users\stacie\gremlin platforms\profiles\test profile gremlin platforms.xml`) and `READ | Live Log | start | ...\logs\logs.txt | cleared`, so a test copy cleared the user's real Live Log file. The rest are lines from M1 homes (`E:\RustBuild\mem\M1-GFX\...`) and M2 homes (`e:\rustbuild\mem\m2-windows\home-a/b/c\...`).
- `logs\system.log` ends `2026-12-22 03:49:08 INFO Terminating Gremlin`, `Profile stopped (test profile Gremlin Platforms)`; the user's copy (pid 28880) is still running, so a test copy (time matches M4's exit) writes the real system log.
- `device library\library.json` changed at 03:34: compared with the backup it now holds three fake test-stick ids `7E57000100017E577E57000000000001` (03:34:08), `7E57000200027E577E57000000000002` and `...0003` (03:25:19). These are test-mode fake sticks (M4 plugged "Stick A"/"Stick B" at about 03:25). Strong evidence a test copy wrote them; which copy is unverified.
- `plugins\plugins-state.json` changed at 03:17: `elite-dangerous` `"on": true` in the backup is now `"on": false`. 03:17 falls in A-TOOL's runs (03:11-03:25); likely a test copy (native plugin DLLs refuse in test mode), unverified.
- `configuration.json` changed at 03:43:11. Against the backup only 6 values differ: window-x/y/width, tool-rows, tool-windows and `screen-saver-mode/enabled` (backup True, now False). The test-copy values (power-off-on False, hidhide-on-start False, tool-windows `{}`) are NOT there, so a whole-file save from a test copy is not shown; the user's own copy may have saved it. Whether Screen Saver Mode was switched off by the user or by a copy: unverified. `history\settings.jsonl` has no record of it.
- My own runs (patched paths) added 0 lines to the real logs.txt and system.log.

Not repaired (V-CHECK may write only this file). The lead should tell the user and ask before restoring anything; and fix `prepare_home` in the tool to rewrite every path under the real data folder (M3's patch) before any further run.

## 1. Claims re-measured

| Claim (who) | My numbers (settle 30 s) | Verdict |
|---|---|---|
| Fresh full-data start, visible D3D11 on an AMD-driven screen is about 344-347 (M1, M3) | 343.7 (D5), 345.0 (D6), 343.4 (D5); n=3, spread 1.6 | CONFIRMED |
| User data costs about 107-112 at start (M3: 344 vs 232) | empty 237.2 (n=1) vs full 343.4-345.0 (n=3): about 107 | CONFIRMED |
| Hidden in the tray, D3D11 falls to 150-157 and "about 50 MiB of Qt/driver state stays" (M1, 20 s) | 105.0 and 106.2 (full, n=2); 94.4 (empty, n=1). M1's own off-screen full-data start is 104.6. | First part CONFIRMED in direction, size REFUTED: the release continues past 20 s (M2 at 13 s: 200-212; M4 at 23 s: 113-115; mine at 30 s: 105). Hidden at 30 s equals the off-screen level, so nothing measurable stays. |
| Graphics share of a visible window about 190-240 (M1) | 344 - 105 = about 239 (n=2, spread under 2) | CONFIRMED at the high end (240) |
| GPU driver DLLs | In every tray row `amdxx64.dll` and `nvwgf2umx.dll` are no longer loaded; they reload on tray out (all 4 D3D11 runs) | New, measured: hiding unloads both driver stacks |
| Data cost is mostly visible-only | Hidden: full 105-106 vs empty 94.4, about 11 (n=1 empty) vs about 107 visible | New: about 90% of the "modules cost" goes away when hidden, so it sits in graphics/scene-graph memory tied to the visible window, not in data structures (n=1, which structure is unverified) |
| Software backend start about 154, does not free private bytes when hidden (M1) | start 155.2, tray 153.2, tray out 157.2 (n=1); privWS 131 to 13.5 when hidden | CONFIRMED (private stays; it is only paged out) |
| Device Mapping Editor costs about 221-241 while open (M2, row 3 s after open) | open 557.7 and 565.7 over 343.4 and 382.7: +214 and +183 (n=1, 30 s after open) | CONFIRMED in size (180-215 at 30 s) |
| Editor leaves +11 to +20 each time it closes (M2, 13 s) | First close +39 over start (382.7), second close +6.9 (389.6) (n=1) | UNCLEAR: a first-open one-time cost (about 40) is shown; a repeating residue per open is not shown at 30 s (7 is inside the +/-12 spread) |
| AMD D3D driver loads only when a D3D11/D3D12 window is on an AMD-driven screen (M1) | Not re-measured. M1 raw start rows checked: `amdxx64` present in all 15 DISPLAY5/6 D3D11/D3D12 rows, absent in all 3 DISPLAY2 rows, all OpenGL, software and off-screen rows | CONFIRMED from raw (not re-run). Why the user's copy on DISPLAY1 has it: still unexplained |
| No growth with input, 550 events/s for 15 min (M4) | Not re-run (24 min). Raw `M4-GROWTH\run.jsonl`: input rows are 356.2-356.4 on-screen and 114.2-114.4 trayed | CONFIRMED from raw, n=1; a Run with actions, real devices or open windows is not covered |

## 2. Spreads and concurrency

- Start rows agree across 5 concurrent copies (mine), 4 concurrent (M3) and M1's runs: 343-347 everywhere. Concurrency did not skew private bytes.
- What did skew results is the settle time, not concurrency: the tray rows run 200-212 (13 s), 154-157 (20 s), 113-115 (23 s), 105 (30 s). Every "after hiding" or "after close" figure in M1, M2, M4 is an upper bound. M2's 3 s "open" and 13 s "closed" rows have the same problem; M2's per-round rise (+15, +24) may partly be frees not yet done.
- M2's "start 400, falls to 347 in 20 s": consistent with mine (30 s start rows are 343-345).

## 3. Do the parts add up to the user's copy?

User's copy (pid 28880, read only with Get-Process, no handle into its memory): 538.5 at about 03:11 (C-GPU), 568.1 at 03:51 (my one read). Private WS 302 is from the task text (not re-read).

| Part | MiB private | Source |
|---|---|---|
| Program with no data, hidden or off-screen | about 61 (empty off-screen, A-TOOL n=2) to 94 (empty hidden, mine n=1) | measured |
| User data while hidden | about 11 | mine, n=1 |
| Visible window graphics + data-driven scene graph | about 240 | mine, n=2 |
| = fresh visible idle | 343-347 | measured, many runs |
| Tool window/page use left behind | +115-120 after 3 full rounds of all windows and pages (M2, 13 s settle, upper bound); editor first open +39 (mine) | measured |
| = heavy use | about 460-470 | M2 |
| Still unexplained | about 70-100 (538 to 568 minus 460-470) | — |

Not covered by any run and possible in the user's copy: its window is on DISPLAY1 at a different size (1531x1025 rect against 1643x997 physical on the test screens; M1 showed window size moves memory a lot: 540 vs 347 at start), both driver stacks loaded at once (AMD device present), real devices and a real Run with actions, Python started by the editor or scripts (OWNERS item 4, unmeasured), 6.5 hours of uptime. The user's copy rose 538.5 to 568.1 in about 40 minutes while M4 showed no growth under fake input; the cause is unverified (the user may have used it; not checked).

## 4. Stray processes

At 03:50 and again at 03:54 the only gremlin processes were the user's: 28880 `gremlin_platforms.exe` (parent 4212, started 2026-12-21 21:19:08) and 28072 `Gremlin Device Helper.exe` (parent 28880, 21:19:09). No `gremlin_app.exe` from `E:\RustBuild\act-stage2-deploy` was left by any measurer; I stopped nothing. My 5 copies all exited by the tool (exit 0).

## 5. Unverified / not done

- Same-size DISPLAY2 run (card vs window size), a straddling-window test for the AMD stack in the user's copy, longer settles (60 s+), repeats of the empty and software runs (n=1), a pages-only 3-round run to explain M2's rise.
- Which exact copy wrote each file in finding 0 (attribution is by timestamps and content).
