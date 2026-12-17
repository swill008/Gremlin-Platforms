# Export / Import Device 2.0.3: all failures and gripes (2026-12-17)
Merged from the screen test (README.md, faults 1-10) and the code audit (audit-A1.md to audit-A6.md, six read-only auditors, then checked by the lead). Nothing is fixed yet. **Seen** = the lead made it happen in the published 2.0.3 (test copy). **Code** = traced in the code by an auditor, not made to happen. IDs in brackets lead to the detail.

## Failures
### A. The program freezes (any unsaved work is lost). One cause: the open profile stays locked during the whole import, and something told about the new file asks for the profile again (A4-1 to A4-3)
| No. | What | Proof |
|---|---|---|
| 1 | Importing OSC, always | Seen, 4 of 4 |
| 11 | Importing Logical Device while its page is open (or the OSC page with a Logical Device feedback row) | Seen / Code |
| 12 | Importing onto any stick whose Device Bindings page has an unsaved row change that the file overwrites | Seen |
| 13 | Other threads wait during an import, also the input thread when the Input Monitor or Trace is on (A4-4) | Code, plausible |

### B. Data is lost or wrong
| No. | What | Proof |
|---|---|---|
| 2 | Opening another profile, or plugging in, renaming or deleting a device, doesn't reach the open window; Export then writes a file without wires and says it worked (A3-4, A3-5) | Seen |
| 14 | A name with a dot is cut: "Throttle v2.1" is saved as "Throttle v2.gmap" and overwrites that file without asking (A2-2, A6-2) | Seen |
| 15 | A device over 64 MB: Export replaces the good old file with one that can't be opened, then says it failed, without the reason (A2-1) | Seen |
| 16 | Import onto another stick: Merge Axis, Dual Axis Deadzone, Conditions and Macro steps still read the OLD stick; nothing says so (A1-2, A5-1) | Seen: 8 inputs of 128 |
| 17 | Moving wires to another vJoy changes only Map to vJoy; Macro steps and Conditions stay on the old vJoy, and their vJoy isn't put in the file (A1-1, A5-2) | Seen: 40 references |
| 4 | The Keyboard's chosen keys are dropped (A1-11) | Seen |
| 3 | vJoy cards: Export finds no file, Import makes "vJoy Device"; the import itself renames any vJoy, so hiding the extra row isn't enough (A4-6) | Seen |
| 18 | A double click on Replace imports twice, so Restore Import only goes back to the first import (A3-2) | Seen: two backups |
| 19 | An output name typed for one file still shows when the file is opened again, but the import uses the file's own (A3-3) | Seen |
| 20 | Custom OSC targets aren't in the file: Send OSC does nothing on another PC, and nothing says so (A5-5) | Code |
| 21 | Logical Device inputs used by Conditions, Macro steps and Merge Axis aren't created or announced (A5-3); OSC inputs used by Conditions and Macros aren't in the file (A5-4) | Code |
| 22 | Unfinished actions are left out silently but their wires are kept, so an import can replace working wires with empty ones (A5-6) | Code |
| 23 | Images outside the device's own folder, missing or unreadable ones are left out; Export still says "Wrote" (A2-3, A2-4) | Code |
| 24 | Actions on a vJoy used as an input are never exported (A4-8) | Code |
| 25 | Calibration of an axis that isn't chosen is dropped without a word (A1-9) | Code |
| 26 | An Xbox output moved to another pad may not take its wires (A5-10); an output module found by its guessed name may be left out (A2-5) | Code, plausible |
| 27 | OSC inputs an import creates aren't heard until a Run or another OSC edit (A4-9) | Code |

### C. Restore Import and failed imports
| No. | What | Proof |
|---|---|---|
| 10 | After Save As the wires aren't taken out; the check is the file's path, so an unsaved profile also matches any other unsaved one (A1-5) | Seen / Code |
| 28 | After restoring a Logical Device or OSC file that was new, its inputs stay in the program and the next save writes them back (A4-5) | Seen |
| 29 | The folder made for a new name stays after Restore Import (A1-8) | Seen |
| 30 | An import that fails halfway leaves files, modes or OSC inputs behind (A1-3, A1-4, A4-10) | Code |
| 31 | Errors while restoring are hidden; it still says "Restored" (A1-6); a device folder renamed since breaks it (A1-7) | Code |
| 32 | "Nothing written for the wires" is still shown as a success (A1-19, A6-3, A6-8) | Code; seen once |
| 33 | An import that is refused during a Run still leaves an autosave in the Device Library and a copy in History (A6-1) | Seen |
| 34 | A twin imported as new without wires is missing from the window's lists (A4-7) | Code |
| 35 | If the background export breaks, "Exporting…" stays until the window is reopened; closing or quitting during an export hides the result (A3-8, A4-11, A4-12) | Code |

### D. The window
| No. | What | Proof |
|---|---|---|
| 5 | Name box empty for a device this PC doesn't have, Import grey without a reason | Seen |
| 6 | The reason a file can't be opened is thrown away (newer program, too big, empty) | Seen |
| 7 | Many modes push Export out of the window | Seen |
| 36 | The Replace question is cut off with "…" when there are many modes; the lines about saving and Restore Import are lost (A3-1) | Seen |
| 37 | At its smallest size (720 wide) the contents need about 845 and are cut off at the right (A3-21) | Seen, off-screen only |
| 8 | "Import Ignored" misses the first import of an unchanged file (A1-13) | Seen |
| 9 | During a Run: question, then nothing happens and nothing is said; the yellow note is the wrong text (A3-16) | Seen |

## Gripes
- G1 Impossible imports ask first and refuse afterwards; only spaces as a name turns Import on.
- G2 Export with no profile open writes no wires and says nothing (A6-5).
- G3 The question lists a moved output under its old name; OSC inputs to be created aren't listed (A6-4).
- G4 File size leaves out wires and output modules (560 KB said, 1005 KB written).
- G5 Grey buttons give no reason (A3-11).
- G6 From a Home card, every later file is forced onto that card's device (A3-13).
- G7 Editing the name box makes a twin into the first twin; twins get the same file name (A3-14, A3-18, A6-6).
- G8 After an import "Put it on" falls back to "(the name typed below)", and the message covers the list; its scroll bar covers text.
- G9 Changing the tab removes "Wrote …" and Show Folder; the Note stays for the next device (A3-17).
- G10 No keyboard use: the buttons can't be reached with Tab (A3-12).
- G11 Wording: "The device you choose below" also for a new device; "Export sends the whole device" with modes unticked; "Zoom: 2.434893891201736%"; "(os error 32)"; Keyboard inputs listed as "Control N" (A2-10).
- G12 The list says "(no output module)" from the PC that made the file (A5-9); the report names modes in reverse (A5-11).
- G13 The window doesn't say that a file brings a Run Command, a sound file or a Load Profile path (A5-7), or a Change Mode to a mode that isn't here (A5-8).
- G14 A locked module file is called damaged and points to Start Fresh (A2-9).
- G15 Importing a file in parts copies shared actions (A1-16); an image of the same name replaces the one here (A1-17).
- G16 Memory for a refused export isn't given back (A3-9); weak guards for image names like NUL and deep files (A2-7, A2-14); the log line "looked up without its device id" (A4-13).
- G17 Help promises the reason for a refused file, says a failed import is fully undone, and leaves out the Run rule, saving to keep the wires, and the name box (A6).

## Checked and dropped
- A crash from an image path with "%" (A2-6): not in two tries; the unsafe code is there, worth one line.
- A second Import as new making "(2)" (A3-7): refused for the same device. - Old output names after opening a different file (A3-3, first half): right on screen. - Device Library Restore, Copy, Swap, Delete and History Restore: no freeze by the code (A4).

## Why the tests didn't catch it
The app-level tests use stand-ins for the OSC and Logical Device owners, so nothing listens and nothing can freeze; the 17 window tests carry an outdated "expected to fail" mark and guard nothing; several recorded answers pin the old Python program's faults (the "vJoy Device" row, the cut file name). Missing tests: audit-A6.md.

## Where the approved spec contradicts itself (the user decides)
1. S115 (always "can't be read") against S60, S79a and S110 (give the reason).
2. 08 S100 ("take effect the next time it starts") against 04 S49 (only "The profile is running.").
3. 08 S59b / S71 (refused, stop the profile first) against 04 S49 (no new message text).
4. S116 says "already on this device" also for a file made for another device.

## Fix order proposed
1. The freezes (1, 11, 12, 13) at one place, the profile's owner (A4's shared fix). 2. Files overwritten or written without wires (2, 14, 15). 3. Actions that point to the wrong stick or vJoy (16, 17, 20-22). 4. vJoy identity and Keyboard keys (3, 4). 5. Restore Import (10, 28-33). 6. The window (5-9, 18, 19, 36, 37) and the gripes. Tests with the real owners come with each.
