# REL-MAPCHECK: full program-map check before release (2026-12-14, at 952c62caf)
Start 18:49. Method as `2026-12-13-prerelease-map-check/findings.md`: counts recomputed by script from sections 8 and 9 (unique ids, letter-suffixed ones separate), section 10 read for every 2026-12-14 entry, section 2 compared with the files added today, guards run with the Poetry venv Python. Only map text, counts and stale marks were edited; no spec statement changed.

## Counts (README before / after)
| Page | S | Q | Gaps |
|---|---|---|---|
| 01 | 214 / 214 | 16 / 16 | 8 |
| 02 | 153 | 19 | 13 |
| 03 | 162 | 21 | 5 |
| 04 | 103 | 21 | 5 |
| 05 | 188 | 24 / 23 | 3 |
| 06 | 117 | 19 | 5 |
| 07 | 164 | 19 | 24 |
| 08 | 130 | 21 | 4 |
| 09 | 202 | 20 | 10 |
| 10 | 71 / 72 | 0 / 1 | 0 |
| 12 | 47 | 0 | 13 |
| 13 | 56 | 2 | 2 |
| 14 | 8 | 0 | 21 |
| Total | 1615 / 1616 | 183 / 182 | 113 |

- 10 S: S68 (Reset name, written today, not built yet) was not counted. 10 Q: Q1 (decided, dropped) is on the page; struck and decided items count.
- 05 Q: section 9 holds Q1-Q23; Q4 and Q10 are entered twice, counted once (as S163/S164 are). The table said 24 and the total 183, one too high.
- Gaps: the column adds to 113. Not recounted entry by entry (many entries are prose); today's changes were checked one by one (below) and are net zero against the README's own account (113 after fu24-fc-batch).

## 2026-12-14 gaps
All 19 fu24-fc gaps (01 ABOUT-R1, ESC-ERROR-DIALOG; 02 NAMES-API-DEVICES, NAMES-DELETE-DEVICE-DIALOG; 03 DEVICE-FOLDER-RESTART-DUP; 04 SCRIPT-ABSOLUTE-PATH; 05 CONDITION-EMPTY-SAVED, LOG-INPUT-ITEM-CHANGED-KEYERROR, LOG-MACRO-AXIS-MODE; 08 four; 09 OSC-ROW-LAST-SEEN, OSC-HELD-AT-STOP; 10 RENAME-LIBRARY-ONLY, HISTORY-RENAME-OLD-NAME, LIBRARY-STATUS-ELIDED, LIBRARY-UNDO-WORDING) and 02 NAMES-ONE-PATH say "fixed" / "closed" with their tests and "live re-tested" where the batch was. `test/unit/test_dialog_escape.py` exists. 09 OSC-LAST-SEEN-UPTIME-TEST-MODE is the one new open gap, counted. 10 has two RENAME-LIBRARY-ONLY entries, the first points to the later one (both closed).

## Stale marks
Fixed:
 - 03 Q10 (line 685) and the README row 03: "not built yet: batch NF2" for Not connected cards; built 2026-12-13 (the statements S81, S86, S96 already say so).
 - Built today but no built mark / test tag: 09 S10 (D-OSC-ROW-NUMBERS; now "built 2026-12-14" with the `rs:` test), 01 S74 (test_dialog_escape.py), 04 S86 (change line for decision 7a and the `rs:` test). 02 S151 and 10 S67/S67a already had both.
 - README: counts above and one check paragraph.
Section 2: the only file added today is `test/unit/test_dialog_escape.py` (named on page 01 line 812); the guard test passes. No other new files.

## Left for the user or the lead (not edited)
 - "Live check pending" (2026-12-13, NF-BUILD) is still written on Voice Settings (01 S202 rows, 05 S182, 09 S181-S193 and rows, 14 voice rows) and on the sub-option / Find pool filter lines (01 line 732, 07 line 72). Only the Kokoro download and playback is recorded as tried. Close them when the user has tried them.
 - 10 S68 (Reset name) and D-NEW-RESET-NAME: "not built yet" is correct (to-do 195 planned).
 - 14-native S1 and section 2 Python rows listed by the last check (A1, A4, A8: deleted Python paths still read as live in section 2; S152 PyInstaller wording; "ten crates") were not in this task and are not changed here; A4/A8 are spec statements and need the user's answer.

## Guards (Poetry venv Python, after the edits)
test_program_map_covers_files, test_spec_line, test_todo_items_have_proof, test_spec_test_tags: 15 passed.
