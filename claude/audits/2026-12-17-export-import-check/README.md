# Export / Import Device: full function check of 2.0.3 (2026-12-17)

**The merged list with the code audit is REPORT.md.**
The published 2.0.3 zip, off-screen test mode, a copy of the user's data (real devices, maps and images; pretend vJoy 1 and Test Stick), driven through the real window; files compared by content. User's data unchanged (87 files hashed before and after). Automatic tests run too, all passing. Nothing was fixed here.

## Faults
1. FREEZE: importing OSC.gmap freezes the program for good (4 of 4; as new and onto the existing OSC; not the test clock). `PackOwners::with_profile` holds the open profile's lock (`ProfileHost::lend`) while the import writes OSC's file; `OscFiles::reloaded` sends OscDeviceReloaded; `search_health::follow_osc` calls `with_open(refresh_osc_items)` on the same lock. Stack taken with Log When Not Responding and the release .pdb. Likely the same with other writers of OSC's file under a lent profile (Device Library Restore, Restore Import): not tested. Also: the Response Times trace had no freeze entry after 25 s of a freeze that never ends.
2. STALE MODES: with the window open while another profile is opened, the mode ticks stay the old profile's; Export writes the file without wires and says "Wrote". A device plugged in meanwhile isn't listed either. (`refreshExport` runs only on a device or tab change.)
3. vJoy FROM A HOME CARD: `known_devices` lists a live vJoy by its Windows name as an extra row "vJoy Device" with its id; `rowFor` matches the card's id to it. Export Device… says "This device has no module file yet."; Import Device… writes a new device "vJoy Device" although the box says vJoy 1. The row is also in the user's real list (the card not clicked there).
4. KEYBOARD KEYS: the file holds `claim.keys`; the import list has no row for them and the import drops them silently.
5. NAME BOX EMPTY: for a device not on this PC, "Name of the new device" stays empty (`openFile` uses suggestedName, not importName as `setTarget` does), so Import is grey with no reason.
6. REASONS LOST: the window always says "X can't be read. Nothing is open."; the core's own reasons (newer program S60, too big S110, empty / not a device file S79a) are thrown away since S115.
7. MANY MODES: the mode ticks push Export… off the window (43 modes: y 2123 of 780) with no scroll bar.
8. IMPORT IGNORED (S116) rarely shows on the first import of an unchanged file: file text is compared, so layout, id capitals and name spaces count. The second time it is right.
9. DURING A RUN: an import that changes the profile asks the question, then does nothing and says nothing; the note says "Changes here take effect the next time it starts." (04 S49: only "The profile is running.").
10. SAVE AS after an import: Restore Import says another profile is open and leaves the wires.

## Smaller points
- Imports that can't work (same device as new, a stick file onto a vJoy) ask first and refuse after. - An output moved to vJoy 4 is still listed as "vJoy 2" among what is replaced. - File size leaves out output modules and wires (560 KB said, 1005 KB written). - "Zoom: 2.434893891201736%". - After an import the message leaves almost no room for the list and its scroll bar covers text; "Put it on" falls back to "(the name typed below)". - A locked file's message ends "(os error 32).". - A focused text field turns white. - A file with nothing to import (Xbox 360 2) leaves Import grey with no reason.

## Works
Export of 14 devices (images byte for byte, settings complete except boundName/boundGuidLocal by design); modes, Made by, Note; file names, overwrite, read-only, locked, inside modules, Cancel; import into an empty second PC; 128 inputs with 23 action types in 43 modes (same meaning after saving); missing modes with parents; Create missing Logical Device inputs on and off; moving to another vJoy; a smaller stick; twins; 11 kinds of broken file refused with nothing changed; paths that leave the folder ignored; Restore Import exact (files byte for byte, the preview image is drawn again), also after a plain Save, its question for changed files, its end; Esc and Enter.

## Not tested
Windows' own file window, Show Folder, real sticks plugged in, actions not in the sample profiles (sound, voice, OSC, Run Command, scripts) through the window.
