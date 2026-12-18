# Sharing a device with another person: code audit and two-PC test (2026-12-18)

User: "ensure that an imported profile provided by another person can be imported and saved to the library and be integrated correctly ... share devices across the program."

Program: the local build of 2.0.5 with D-OFFLINE-EDIT (f9f4b2f59). **All of it is fixed in 2.0.6 (D-SHARE-DEVICES, see FIXED.md).** Three read-only auditors (SH-LIB, SH-IN, SH-SAFE) and two simulated PCs in test mode.

**PC A**: a copy of the user's modules and test profile; the real VKBsim Gladiator EVO R (36 inputs, map, images) plus five modes with Merge Axis, Conditions, Logical Device, keyboard, Macro and a Run Command. **PC B**: a clean PC; the same model with another Windows id, 1 vJoy (64 buttons, 2 hats).
Scripts: `pc_a_export.py.txt`, `pc_b_import.py.txt` (tests for test/parity_ui; they need the user's backup folder).

## What happened (Seen = run on PC B, buttons 1, 2 and 29 pressed while the profile ran)

| Route on PC B | Result |
|---|---|
| Device Library › Import Device | Saved as a setup with "From Sam's device file", the note, map, images, 6 modes |
| Library › Copy to B's own stick | WORKS: every input and every reference inside actions follows; buttons come out |
| Export / Import Device, "Onto an existing device" (B picks it) | WORKS |
| Export / Import Device, the choice ticked by itself ("As a new device"), same model plugged in | FAILS: a second stick "(2)" with PC A's id; buttons do nothing |
| The same, imported before the stick is plugged in | FAILS: the bindings stay on PC A's id after plugging in; buttons do nothing |
| Library › Restore to This Stick (B's stick is set up here) | FAILS: says "Restored.", but no bindings come along |

## Faults

| No. | Fault | Proof |
|---|---|---|
| 1 | B owns the same model: the window ticks "As a new device" (describe.rs:1332 asks only for PC A's id; the search by name in DialogDevicePack.qml:813 never runs) | Seen |
| 2 | Imported before plugging in: the folder follows the new id by name (modules.rs find_device_dir), the profile's bindings don't; no message | Seen |
| 3 | Restore of an imported setup leaves out the bindings without a word: the file has no profile path (library_copy.rs:1291-1314) | Seen |
| 4 | Library Copy doesn't warn or help: missing Logical Device inputs aren't made, a vJoy B doesn't have isn't named, programs aren't named. Import does all three (copy_inner builds Selection with no outputs and create_logical false) | Seen: no warning box, 6 Logical Device bindings dead; with vJoy 2 as target 36 dead |
| 5 | Run Command: only the program is shown, not its arguments, so "cmd.exe" looks harmless (pack_refs.rs:133) | Seen |
| 6 | Network addresses of Send OSC targets and typed keys (Macro, Map to Keyboard) aren't shown before importing | Code |
| 7 | The Library's own export adds a second, unfiltered copy of the device folder (`exact/`): doubles the images, keeps the Windows id and would carry any other file in the folder; Export / Import Device doesn't | Seen |
| 8 | An image outside the device folder that can't be read leaves its full path, with the Windows user name, in the file | Code, checked by the lead (device_zip.rs:1672-1689) |
| 9 | Images keep their hidden details (camera, place) | Code |
| 10 | Two different sticks of one model from two people land under one device in the Library | Code |
| 11 | A vJoy button or axis B's vJoy doesn't have isn't named (only a missing vJoy is) | Code |
| 13 | Copy in the Library while a profile runs: the stick's file changes, the open profile doesn't, and the message starts with "Copied." | Seen |
| 12 | A dishonest file size in the zip isn't capped while the Library reads it (stores.rs:1483), so a hostile file could use up memory | Code, not tried |

Paths in Run Command, Play Sound and Load Profile stay in the file by design (the action needs them) and can hold the sender's Windows user name.

## Right
- The exported file of Export / Import Device held no user name, path or image details of the user (the real Gladiator R).
- Modes are made, Conditions, Merge Axis and other references follow to B's stick, outputs' modules come along, missing Logical Device inputs are made (Import).
- Passing a file on from the Library keeps it byte for byte, with Made by and Note.
- Very deeply nested (damaged) files are refused in both routes; the program keeps running (SH-SAFE finding 4, not confirmed).
- User scripts can't travel in a device file; a note with HTML shows as plain text in the Library.
- A false alarm: the first export held the wrong stick because the test clicked while the list was still sliding.

## Upstream (Joystick Gremlin r13 and develop)
Neither has a device file or a device library. Its develop version has Swap Devices (gremlin/swap_devices.py), so a whole profile would be shared and moved to the other stick by hand.
