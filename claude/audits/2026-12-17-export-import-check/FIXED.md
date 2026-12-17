# Export / Import Device: every issue and what was fixed (2026-12-17)
State: built and tested on branch xi-int (from rust-port); not merged, not installed, not released. Seen = made to happen on 2.0.3 and gone in the new build on screen (test copy with the user's data). Test = an automatic test that fails on the old code, not tried on screen.

| No. | Issue | Fix | Proof |
|---|---|---|---|
| 1 | Importing OSC froze the program | Messages to other parts wait until the profile is free | Seen |
| 2 | Opening another profile left the old mode list; Export wrote no wires | The open window follows profiles, modes and devices | Seen |
| 3 | vJoy 1 card opened "vJoy Device" | Each vJoy is "vJoy N" everywhere; the extra row is gone | Seen |
| 4 | Keyboard keys were dropped | Listed by name and imported | Seen |
| 5 | Name box empty, Import grey | Filled with the device's name from the file | Seen |
| 6 | No reason when a file can't be opened | File name and reason | Seen |
| 7 | Many modes pushed Export out of the window | The modes scroll in their own box | Seen |
| 8 | Import Ignored missed unchanged files | Contents are compared, not the text | Seen |
| 9 | Import did nothing during a Run, without a word | Import and Restore Import grey with the reason | Seen |
| 10 | Save As broke Restore Import | The profile is known by its own number | Seen |
| 11 | Importing Logical Device froze when its page was open | As 1 | Seen |
| 12 | Importing onto a stick with unsaved row changes froze | As 1 | Seen |
| 13 | Other parts waited during an import | PARTLY: Input Monitor and Trace no longer wait; Search and the recovery copy still do for a moment | Test |
| 14 | "Throttle v2.1" overwrote "Throttle v2.gmap" | The whole name is kept; asks before replacing | Seen |
| 15 | Over 64 MB destroyed the old file | Refused before writing, with the size | Seen |
| 16 | Copied actions kept reading the old stick | They follow the new stick; another device is named | Seen: 0 of 128 left |
| 17 | Moving to another vJoy left Macro steps and Conditions behind | Every action follows | Seen: 40 of 40 moved |
| 18 | A double click imported twice | One import per click | Seen |
| 19 | The output name box showed an old name | Shows what the import uses | Seen |
| 20 | Custom OSC targets weren't in the file | They travel and are added | Test |
| 21 | Logical Device and OSC inputs of Conditions and Macros were forgotten | Found, listed and made | Test |
| 22 | Unfinished actions were dropped silently | Left out and said after Export | Test |
| 23 | Images outside the device folder were dropped | Copied into the file; unreadable ones are said | Test |
| 24 | Actions on a vJoy used as an input weren't exported | Exported | Test |
| 25 | Calibration of an axis that isn't chosen vanished | Said in the report | Test |
| 26 | Moving to another Xbox pad left wires behind; modules found by a guessed name | Wires follow; modules found by number | Test |
| 27 | OSC inputs an import made weren't heard | Heard at once | Test |
| 28 | Inputs came back after Restore Import | Gone from the program too | Seen (Logical Device) |
| 29 | Restore Import left an empty folder | Removed | Seen |
| 30 | A failed import left half of it behind | All put back | Test |
| 31 | Errors during Restore were hidden | Named, and it can be tried again; a renamed folder is found | Test |
| 32 | A half-done import was shown as a success | Shown as a failure | Test |
| 33 | A refused import left an autosave | Nothing is written | Seen |
| 34 | A twin was missing from the lists | Listed with its own id | Test |
| 35 | "Exporting..." could stay for good; the result was lost when the window closed | Ends with a message; kept for the next window | Test, except the breakdown itself |
| 36 | The Replace question was cut off | It scrolls; the last lines stay in view | Seen |
| 37 | Contents cut off in a small window | Everything fits at 720 x 640 | Seen |

Gripes: G1 refusals come first (seen); G2 no profile open is said; G3 moved outputs and new OSC inputs listed (seen / test); G4 the size is the real one (seen); G5 grey buttons give a reason; G6 a card's device is only the first suggestion; G7 twins keep their own name; G8 PARTLY: "Put it on" keeps its device and the scroll bar covers no text, a long report still takes room from the list; G9 the message stays when the tab changes, the Note is cleared; G10 buttons can be reached with Tab; G11 wording and zoom (seen); G12 wire sentences are worked out on this PC (seen); G13 programs, sounds and profiles are named (seen: a profile); G14 a file in use isn't called damaged; G15 shared actions stay shared, images with the same name get a free name; G16 memory, image names, log line; G17 Help corrected. Not marked "seen": built, not looked at on screen.

## Still open
- 13 and G8: the rest as above.
- Three of the 18 revived window tests are outdated and fail (two look for the old card menu, one doesn't wait for the stick); the program is right in the damaged-file case.
- New: Change vJoy Output in the Device Library has the same fault as 17 (it moves only Map to vJoy). Not changed.
- New: Response Times writes nothing about a freeze that never ends.
- Two copies of the program's own checks before the merge: the Python tests once more, the map's gap entries closed.
