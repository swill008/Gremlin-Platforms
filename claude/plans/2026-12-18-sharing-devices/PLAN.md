# Sharing devices between people: plan (2026-12-18)

Status: answers approved; pictures 1-8 sent, waiting for the user's approval; nothing built. Audit: `claude/audits/2026-12-18-sharing-devices/` (REPORT.md, AUDIT-BEFORE-FIXES.md).

## Approved (user, 2026-12-18)
"approve all" (first six, all a):
1. Export / Import Device ticks "Onto an existing device" with the stick chosen, when exactly one stick here has the file's name.
2. A stick plugged in after the import: ask once "Use the imported setup for this stick?"; Yes moves the setup and bindings.
3. Library Copy and Restore give the same warnings and choices as Import.
4. Restore of a device file's setup puts its bindings in the open profile, and says so.
5. Before importing: programs with their arguments, network addresses, typed keys.
6. Nothing personal leaves the PC (no extra folder copy, no user paths, no hidden photo details).

Files, in the user's words: "sounds should be packaged up when chosen and kept in the sticks local profile. so on owner pc and the donor ... this should be true for everthing related to the stick. so if something is added etc, it becomes part of the stick folder and then sent via the export." "on the export, the file path stated <user> full path, then ... the person importing it can ... chose to link the file, then or at another time ... the program just ignores a broken unlinked program."
"approve all as recommend" (last three, all a): imported programs always start unlinked, also when the same path exists here; Link… in the action and a "Not linked" list in Health; a path outside the user folder is kept, with the user name replaced wherever it appears (`E:\Users\<user>\Tools`). Load Profile travels as `<profiles>\name.xml` and is linked the same way.

## Decided by the lead (small)
- Keyboard, OSC and Logical Device inputs keep their sounds in their own folders.
- A sound copied into a folder stays there when its action is deleted (Undo and other profiles may use it); Export takes only the sounds the exported actions use.
- "Not linked" isn't counted in the red number of Health: it isn't a fault.
- The stick's Windows id stays in the file: a file finds its own stick by it.

## From the audit, part of the batch
Library Undo takes back everything a Copy makes; Copy and Restore are refused while a profile runs; a guard and a test before Library records get the file's id ("Remove from Library" finds folders by name); vJoy controls this PC lacks are named; a hard read limit for zips; a guard test that every file an action names is either kept in the stick's folder or linked; the two-PC test becomes permanent.

## Pictures
1 import window, 2 import question, 3 Library copy, 4 plug-in question, 5 Run Command not linked, 6 Play Sound, 7 Health, 8 Library restore.

## Order
Pictures approved, spec (02, 03, 04/05, 08, 10) with decision row, contract and split table, build in parallel, one batch build and all suites, on-screen check, installer, install. No push or release.
