# M3-DATA: how much of the program's memory is the user's data

Written by M3-DATA, 2026-12-22 (03:23-03:50). Raw JSONL, per-run output, the patched tool and the aggregation script are in `E:\RustBuild\mem\M3-DATA\` (27 files `<config>-r<n>.jsonl` and `.out.txt`, `memory_parts_m3.py`, `mkpatch.py`, `one.sh`, `steps.json`, `agg.py`, `agg.txt`).

## Method

- Program: `E:\RustBuild\act-stage2-deploy\app\gremlin_app.exe` (same code as installed 2.0.7), test mode (`--test-api`, `GREMLIN_TEST_API=1`), `QT_QPA_PLATFORM=windows` on DISPLAY5 or DISPLAY6 (alternating), default graphics (D3D11, NVIDIA RTX 4090 adapter 0, checked in the start row), own fresh home per run under `E:\RustBuild\mem\M3-DATA\h-<config>-r<n>`. Every run exited by `program.exit` (exit 0); all window rows were on DISPLAY5/DISPLAY6, none on DISPLAY1.
- Tool: `tools/memory_parts.py` through a PATCHED COPY (`memory_parts_m3.py`; the original is untouched). Patch, three things: (1) `--drop <part>` removes one part from the copied data right after the copy; (2) the copied `configuration.json` stored C:\Users\Stacie\Gremlin Platforms\... paths (profiles folder, scripts folder, `last-profile`); the copy rewrites them to the copy's own data folder, so the test copy auto-loads the copy's profile and never touches the real folder; (3) each row also lists loaded modules named `python*`.
- Data source: `E:\RustBuild\backup-2026-12-21-release` (the recipe's full user copy), through the recipe's safety steps (no devices.json, Screen Saver Mode and start-with-Windows off, saved window places cleared).
- Configurations, 3 repeats each (27 runs, 4 at a time in parallel; other measurers also ran, which does not change one process's private memory): `empty` (no data), `full`, and `full` minus one part: `no-pictures` (every image file, 29 files, 10.09 MB, anywhere in the copy: modules, device pictures, hidhide_photos), `no-modules` (whole modules folder), `no-history`, `no-profiles-other` (only `test profile Gremlin Platforms.xml` kept, it is `last-profile`, auto-loaded), `no-plugins`, `no-scripts`, `no-tester`.
- Steps (same list every time): start; Home (`view.home`); open Device Library; open Device Mapping Editor (both open); close all; wait 15 s more (`settle after close`). Settle 20 s before every row (so 35 s before the last).
- Figures: MiB, mean (min-max) of 3 repeats. Private bytes = Windows PrivateUsage. Private working set = the tool's own count from `K32QueryWorkingSet` share counts (pages with share count <= 1), not the Windows WorkingSetPrivate counter.

## Sizes on disk (the user's copy; the live folder reports the same figures)

| Part | MB on disk | Files |
|---|---|---|
| modules (16 device folders incl. hidhide_photos, configuration, imported) | 10.17 | 59 |
| image files (all in modules, plus 0 in device library) | 10.09 | 29 |
| device library (`library.json` only, no pictures in this folder) | 0.002 | 1 |
| history | 0.08 | 4 |
| profiles (2 files: test profile 0.26 MB, test2 0.25 MB) | 0.48 | 2 |
| plugins | 0.32 | 15 |
| scripts | 0 (empty) | 0 |
| tester | 0.45 | 3 |
| configuration.json | 0.06 | 1 |

The device library pictures live under `modules\<device>\pictures` and `modules\hidhide_photos`, not in `device library\`. So "pictures removed" is the image files inside modules.

## Results, private bytes (MiB, n=3, mean (min-max))

| config | start | Home | open Device Library | open Device Mapping Editor | close all | settle after close |
|---|---|---|---|---|---|---|
| empty | 232 (232-233) | 232 (231-233) | 326 (324-328) | 428 (427-429) | 274 (269-283) | 270 (270-271) |
| full | 344 (340-347) | 343 (339-346) | 453 (446-457) | 665 (660-669) | 394 (389-397) | 397 (391-401) |
| no-pictures | 335 (326-341) | 334 (325-340) | 436 (426-444) | 606 (596-612) | 380 (374-388) | 374 (364-380) |
| no-modules | 245 (241-249) | 244 (241-249) | 338 (334-341) | 439 (436-442) | 281 (276-290) | 282 (277-291) |
| no-history | 343 (337-346) | 342 (336-345) | 449 (439-455) | 665 (656-670) | 395 (389-402) | 397 (392-402) |
| no-profiles-other | 347 (346-348) | 346 (345-347) | 456 (453-459) | 669 (666-672) | 398 (396-399) | 399 (397-400) |
| no-plugins | 346 (345-348) | 346 (344-348) | 454 (453-457) | 670 (666-673) | 401 (397-406) | 400 (398-403) |
| no-scripts | 347 (347-347) | 346 (346-346) | 451 (449-454) | 669 (666-672) | 402 (400-404) | 400 (392-404) |
| no-tester | 347 (347-347) | 346 (346-346) | 457 (452-460) | 671 (668-674) | 400 (396-403) | 398 (391-402) |

## Results, private working set (MiB, n=3, mean (min-max))

| config | start | Home | open Device Library | open Device Mapping Editor | close all | settle after close |
|---|---|---|---|---|---|---|
| empty | 102 (102-102) | 102 (102-102) | 145 (143-147) | 199 (198-199) | 141 (139-145) | 139 (139-140) |
| full | 164 (158-168) | 163 (157-167) | 213 (207-217) | 354 (349-359) | 214 (208-218) | 214 (209-218) |
| no-pictures | 175 (167-180) | 174 (166-179) | 217 (208-224) | 328 (320-334) | 214 (208-220) | 209 (201-214) |
| no-modules | 112 (111-113) | 112 (111-113) | 155 (155-155) | 207 (205-209) | 147 (146-150) | 147 (146-150) |
| no-history | 162 (156-165) | 161 (155-164) | 208 (200-212) | 352 (343-357) | 213 (207-218) | 213 (207-218) |
| no-profiles-other | 165 (164-166) | 164 (164-165) | 216 (214-218) | 356 (355-358) | 215 (214-217) | 215 (214-217) |
| no-plugins | 165 (164-166) | 165 (163-166) | 212 (210-214) | 354 (353-354) | 218 (217-221) | 216 (214-217) |
| no-scripts | 166 (165-167) | 165 (164-166) | 210 (209-212) | 353 (353-354) | 216 (216-217) | 214 (210-216) |
| no-tester | 166 (165-168) | 166 (164-168) | 216 (212-220) | 356 (355-357) | 216 (216-217) | 214 (210-218) |

## What the numbers say

1. The user's data costs about 112 MiB private bytes at start (full 344 vs empty 232), 237 MiB with the Device Mapping Editor open (665 vs 428), and 127 MiB after closing (397 vs 270). Private working set: 62 MiB at start, 155 MiB with the editor open, 75 MiB after close.
2. Almost all of it is the modules folder. Removing it takes 99 MiB off the start (245 vs 344), 226 MiB off the open editor (439 vs 665) and 115 MiB off the settled close (282 vs 397); the result lands within about 13 MiB of the empty home on every row.
3. Removing the 29 image files alone saves about 9 MiB at start (335 vs 344; the ranges 326-341 and 340-347 nearly touch), 17 MiB with the Device Library open, 59 MiB with the Device Mapping Editor open (606 vs 665, ranges do not overlap), and 23 MiB after close (374 vs 397). So pictures are a visible but minor share (about 10-25% of the modules cost, bigger when the editor is open). The rest of the modules cost (about 90 MiB at start) is not the picture bytes.
4. Not proportional to size on disk: the modules folder is 10.17 MB, 10.09 MB of it images, yet the non-image part (about 0.1 MB: configuration, device maps) goes with about 90 MiB of private bytes. Cost per module folder, not per MB (16 folders, about 6 MiB each at start) fits, but the cause was not traced (unverified).
5. History, other profiles, plugins, scripts and tester: no effect. Every difference to `full` is within 4 MiB private (344 vs 343-347), inside the run-to-run spread (about 5-10 MiB per row, up to 15 MiB on close rows). `no-scripts` removed an empty folder, so it was expected to be 0.
6. Scripts and Python: the user's profile has no scripts (`<scripts/>` in both profiles; `scripts` folder empty; no `scripts.list` in the data). `python313.dll` is nevertheless loaded in all 27 runs, including the empty home and including the start row, so Python is loaded by the program itself, not because of the user's data. How large its heap is was not measured (unverified). Removing the data does not remove it.
7. Window rows (open/close) cost the same with and without data on top of the data's own share: opening the Device Mapping Editor adds 196 MiB (empty, 232 -> 428 in total from start incl. library) vs 321 MiB with the full data, so the editor's cost grows with the number of modules/pictures (unverified why; likely it builds a map and pictures for every device).
8. Compared with the user's running copy (538 MiB private bytes / 302 MiB private working set after 6 h, read from the task text, not from the process): a fresh full-data start with default graphics is 344 MiB (private working set 164 MiB), and one open-close cycle of the two windows leaves 397 MiB. The rest of the 538 is not explained by data.

## Stays unverified

- Why modules cost about 6 MiB each beyond their file size (which structure holds it); no per-module trace was done.
- Whether pictures are the part that grows with use (the editor delta drops by 59 MiB without them; no per-picture cost was measured).
- The private working set before the first row is a count with a different method than Windows' own counter; use it for relative comparison only.
- No Run was started, no fake input was sent, no Tools > History open: only the listed steps. Plugins were not opened (the plugin window was never started), so their cost when used is not covered.
- The 538/302 MB figures of the user's copy come from the task text; I did not read that process.
- Run-to-run spread on the open/close rows is larger than on start; gaps under about 15 MiB between configurations are not proven. Pictures at start (9 MiB) are borderline.
- Other measurers ran copies at the same time; the 4 parallel runs of this job also loaded the CPU. Private bytes should not depend on that, but timing of the delayed release after close might.
