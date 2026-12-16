# GC-HISTLIB-2: History, Export / Import Device, Device Library (what GC-HISTLIB did not reach), 2.0.2, own off-screen copy

Start 08:31, end 08:59 (`date +%H:%M`). Own copy `E:\GuiCheck\GC-HISTLIB-2` (fresh home; Test Stick, vJoy 1; Right Stick and Small Stick plugged with test.plug).
Scripts: `E:\GuiCheck\GC-HISTLIB-2\py\*.py` (helper `hlx.py`), crafted packs and test files in `work\`, shots in `shots\`.
Counts (48 statements asked for): PASS 37, FAIL 3 (S61, S77, S34), NOT TESTABLE 5 (S39, S50, S70, S72a, S72b), NOT REACHED 3 (S69, S72, S79).
Tool note for the lead: other agents also write `E:\GuiCheck\h2.py`, `t0-t5.py`, `h1.py` in the shared folder (my first helper file was overwritten mid-run; I moved to my own `py\` folder). The same may have overwritten some of theirs.

## Gripes (worst first)

**GC-HISTLIB-2-1** Bug, medium. Export / Import Device, Restore Import. Importing the same file a second time (the module file matches) still replaces the saved Restore Import state, so Restore Import afterwards only goes back to the state after the FIRST import, never to the device as it was before. 08 S77 says an import that matches or writes nothing keeps the previous Undo Import. Steps: set Test Stick's claim to buttons 1-3, import `merge1.gmap` onto Test Stick (claim becomes 1,2,3,4,5,60), import the same file again, press Restore Import: the claim stays 1,2,3,4,5,60 (same on Small Stick). The original survives only in `imported\module <date>.json`. Same on a failed import: a read-only module.json gives "The module file or its pictures could not be written, so nothing was replaced." (correct, S76 holds) but leaves three new backup copies in `imported\`. Certainty: reproduced 2 times. Fix: do not start a new undo state or backup when the written bytes equal what is there.

**GC-HISTLIB-2-2** Bug, medium. Device Library, Copy / Swap, profile list. A saved profile that cannot be read (hl3.xml cut off mid-file) is simply missing from "Bindings go into these profiles"; nothing names it, in the dialog, the result or `system.log`. 10 S34 says it is named and left unchanged while the others still change (the others did change correctly). Steps: damage a saved profile that has Test Stick bindings, select Test Stick, Copy to Another Stick. Shot: none (text list read twice). Certainty: reproduced 2 times. Fix: list it greyed with "can't be read" and name it in the result.

**GC-HISTLIB-2-3** Bug, medium (code evidence, not proven live). 08 S61 wants a missing vJoy driver said as soon as the file is opened, in the output module's own wording. The window only ever says "vJoy 5 isn't set up in the vJoy driver, so wires to it won't do anything. Add it in Configure vJoy." (shown correctly for a missing device). `native/crates/app/src/library_wiring.rs:212` `vjoy_driver_problem()` always returns an empty pair, so a missing driver would produce the same "isn't set up" text for a driver that is not installed. With `test.set_driver vjoy missing` no note appeared for vJoy 1 (the test devices stay listed), and with `test.set_driver vigem missing` no Xbox note appeared for a pack with a map-to-xbox action (could not prove: no Xbox output file in my crafted pack). Fix: return the driver's own problem text there.

**GC-HISTLIB-2-4** Bug, medium. Device Library "Remove from Library" then Undo (re-proof). Reproduced 2 times: Zed Dev (imported twice, so it has `imported\module <date>.json` and `imported\pictures\...`). After Undo `module.json` is back (CRLF bytes differ, content equal) and the pictures are back, but the four `imported\` files (the module file before the last import and the pictures it replaced) are gone. What the user loses: the only copy of the device's settings from before the last import (S73 promises it is kept), and the question before Remove does not say this ("Its folder here (settings, map, pictures) goes too"). Steps: import a file onto an existing device twice, Library > Remove from Library, Undo, compare folder. Certainty: high.

**GC-HISTLIB-2-5** Bug, medium (re-proof of "seen once", now seen twice). A Device Library window left open while Delete Device is run from Home (card right-click > Device > Delete Device > Continue > Delete Device > OK) keeps showing the deleted device as "Bg Copy / No saved setups" and the status line "15 saved setups" (3 s later too); closing and reopening shows "Deleted, 1 saved setup" and "16". Shot: `shots/lib_after_del.png`. Certainty: reproduced 2 times (once here, once by GC-HISTLIB).

**GC-HISTLIB-2-6** Awkward, medium (extends GC-HISTLIB-6). Export / Import Device: after ANY failed open (newer file, too big, unreadable output file, missing module.json, empty file) the previously opened file stays on screen with Import enabled, so a user can import the old file by mistake. Now shown for 9 of 9 failure cases (`b1.py`). Also the message does not name the file.

**GC-HISTLIB-2-7** Wording / Missing, low-medium. Options > Folders > History folder. After Select, new entries still go to the old folder and the History window still lists the old entries until the program is restarted; after a restart only the new folder is used (S26, S27 hold then). The row says "Changes saved before the folder is moved stay in the old folder" but, unlike the Logs and Data folder rows, not "Takes effect on the next start". Also the Options window at 700 px high cannot reach the Select button of this row (the last row is below the window; I had to resize the window to 950).

**GC-HISTLIB-2-8** Missing, low-medium. A failed module-file save (read-only file) shows "Save Failed / Not written. It is still only on this screen." with no reason, no file name, and nothing in `system.log` (S13 holds: no entry, file unchanged). Steps: set module.json read-only, Input Module Setup, change a name, Save Module.

**GC-HISTLIB-2-9** Wording, low. History, a part of the profile (modes, scripts, Profile Settings): "This part can't be restored on its own. Restore the profile's save below it in the list." The save is listed ABOVE the part in the list (shot `shots/s46a.png`: "Saved hl1.xml (the modes)" over "Changed the modes").

**GC-HISTLIB-2-10** Wording, low. Error texts show program internals: "The kept copy of the input can't be read: not well-formed (invalid token): line 1, column 15" (History S41); "...is damaged (it is not valid JSON (Expecting property name enclosed in double quotes: line 1 column 3 (char 2)))" (import S78); "Its bindings/outputs/vJoy 1.json could not be read (Expecting property name...)" (S110); "This file is too big to read: it unpacks to 64 MB and the most is 64 MB." (a file just over the limit; rounding); Library import: "big70.gmap is not a device file (.gmap) it can read. This file is too big to read..." and for a file with no module.json "no_mod 2026-12-15 085721.gmap was written but could not be read back." (names a file the user never made).

**GC-HISTLIB-2-11** Awkward / Looks, low. History: restoring an input of another profile asks "Restore? Puts this input's actions in hl1.xml back..., into the open profile" and only after Restore shows the refusal "Open hl1.xml first." in small text at the very bottom edge of the pane (`shots/s40.png`). The question should not be asked (or the button off) when the profile is not the open one. A whole-profile restore into another folder asks twice with the same title "Restore?" (spec text for the second one is correct).

**GC-HISTLIB-2-12** Awkward, low. Restore Import where one file cannot be put back says "Restored the device as it was before the import. Test Stick\module.json could not be put back." (a contradiction) and Restore Import then disappears, so it cannot be retried after the file is writable again.

**GC-HISTLIB-2-13** Awkward, low. Export / Import Device: the device list (Put it on / Export device) is read when the window opens; a stick plugged in while it is open is not offered (`window.set` says "Small Stick isn't in packImportDevice"). The Export list shows both "vJoy 1" and "vJoy Device..." (could not prove they are the same device twice; the test vJoy has two names).

**GC-HISTLIB-2-14** Looks, low. Import tab at the default 860x780 size: the section list shows only 3 of 5 sections (Input module, Device map, Map settings); Wires and vJoy 1 are hidden under the Import button with no scroll bar visible (`shots/s77.png`; at height 1100 all five show). I could not prove whether the list scrolls.

**GC-HISTLIB-2-15** Awkward, low. "As a new device" with a file whose device id is already on this machine: the question says "Import makes a new device folder, Test Stick" (the name typed in the box, "Bg Copy", is not used), and only after Import comes "Nothing was imported: Test Stick already has a device folder, Test Stick." Shot `shots/newdev.png`. Expected: say so before asking, or use the typed name.

**GC-HISTLIB-2-16** Awkward, low. Device Library: Export... is enabled for Keyboard, Logical Device and OSC but only says after the click "OSC has no settings here now: copy one of its saved setups instead." (Save to Device Library... is greyed with no reason, known GC-HISTLIB-14.)

## Coverage

### 08 History
| S | Result | Evidence |
|---|---|---|
| S4 | PASS | "Saved hl1.xml (the modes)", "(Profile Settings, the scripts)", one entry each ("Changed the modes", "Changed Profile Settings", "Changed the scripts") |
| S5 | PASS (note) | 26 whole-profile entries: 5 oldest lose before/after; 21 stay whole after the first save after restart (prune runs before the new entry is added) |
| S7 | PASS | Save As hl3.xml with a change: recorded under hl3.xml, before = hl2.xml text (BOM aside). Save As with unchanged text records nothing |
| S8 | PASS | DME saves keep a picture once by content (`history\files\<sha1>.png`, 2 pictures = 2 files across 5 saves) |
| S9 | PASS | zoom out, grid, zoom to fit then Save: no new entry (`ui` changed in the file) |
| S10 | PASS | adding a rectangle: one entry in area Device Mapping Editor, none in Module files |
| S13 | PASS | read-only module.json: no entry, bytes unchanged (gripe 8) |
| S14 | PASS | imports created `imported\` copies; no entry names them; stray recovery/templates/imported/edit-tmp folders and a stale copy inside a device folder are not listed as devices |
| S22 | PASS | friendly names with U+2028, U+2029 imported: file has the escaped form, 2 new lines = 2 new entries, window lists them |
| S26, S27 | PASS (after restart, gripe 7) | new folder got `profile.jsonl`; window showed only the 2 new entries |
| S40 | PASS (gripe 11) | "Open hl1.xml first." |
| S41 | PASS (gripe 10) | crafted entry with unreadable before: "It couldn't be put back"; profile not changed (unsaved: no) |
| S42 | PASS | "The mode 'Gone Mode' isn't in the profile."; nothing changed |
| S45a | PASS | entry naming another folder: asks with the spec text, Write Here button; Cancel wrote nothing, Write Here wrote the copy there |
| S46 | PASS (gripe 9) | message pointing to the save |
| S47 | PASS | pruned entry: "There is no version from before this change to put back." button off; the after link answers "...from after..."; nothing written |
| S48 | PASS (Created); Deleted NOT REACHED | "Created the module file of vJoy 1": Restore to before off, text says no version before |

### 08 Export / Import Device
| S | Result | Evidence |
|---|---|---|
| S60 | PASS (gripe 6) | gmap.json version 3 / app 9.9.9: "This file was made by a newer Gremlin-Platforms (version 9.9.9). Update the program to import it." (also in Library import). A "pack.format" in module.json is not read |
| S61 | FAIL (code evidence) / PASS for a missing vJoy device | gripe 3; vJoy 5 note shown on open |
| S65 | PASS | target buttons 1-3, axis 1; pack 3,4,5,60 + axis 2: result 1,2,3,4,5,60 and axes 1,2 |
| S66 | PASS | onto Small Stick: before import "Small Stick doesn't have Hat 1, Button 60: those are left out."; result repeats it; claim 3,4,5 |
| S67 | PASS (note) | name for unchecked button 61 left out and said. A pack name for axis 1 (checked on the device, not in the pack's checked set) replaced the device's own name ("Pitch" to "PackPitch") |
| S69 | NOT REACHED | needs a profile diff of actions; not done |
| S70 | NOT TESTABLE | needs a second vJoy device (only vJoy 1 exists) |
| S71 | PASS | modes Combat (parent Default) and Orphan (parent NoSuchParent): "NoSuchParent isn't in this profile, so Orphan was put under Default. Created Combat, Orphan." |
| S72 | NOT REACHED | no Logical Device pack built |
| S72a, S72b | NOT TESTABLE | OSC is not in the Export list; Library Export on OSC says "OSC has no settings here now" (OSC inputs not set up in this copy, GC-OSC area) |
| S75 | PASS (pictures only) | export of Test Stick carries `pictures/bg1.png` (a background layer), `device-photo.png`, pic1, pic2 and the background node. Appearance not checked |
| S76 | PASS | read-only module.json: "...so nothing was replaced", file unchanged, Restore Import still offered, asks "These files changed after the import: ..." and restored the original. Leftover backups, gripe 1 |
| S77 | FAIL | gripe 1. Import is off when every section is unticked (no way to import nothing) |
| S78 | PASS (gripe 10) | damaged module.json: "Nothing was imported: ... Choose Start Fresh on the device's card first (the damaged file is kept)." file untouched |
| S79 | NOT REACHED | no way to make a wire import fail partway |
| S81 | PASS | offered after import; gone after the window is closed and reopened |
| S82 | PASS | opening another file ended it |
| S83 | PASS | other profile loaded: "Restored the device as it was before the import. Another profile is open now, so the wires were not put back." |
| S84 | PASS (gripe 12) | "Test Stick\module.json could not be put back." |
| S85 | PASS (existing-file case) | Module File > Browse for File, then Undo: "Undone. The previous module file was put back." (no-module-before case NOT REACHED) |
| S110 | PASS (gripe 10) | 70 MB: "This file is too big to read: it unpacks to 70 MB and the most is 64 MB."; output file not JSON / not an object refuses the whole file (window and Library alike) |
| S113 | PASS | background picture and node carried and put back as a new device (`bgcopy.gmap` with another id) |
| S114 | PASS | History restore of a device-map save with pictures deleted: bg1, pic1, pic2 back byte-identical (md5) |

### 10 Device Library
| S | Result | Evidence |
|---|---|---|
| S29 | PASS | Keyboard, Logical Device and OSC rows have no Copy / Swap buttons; Swap's other-stick list excludes the stick itself. Xbox NOT REACHED (no Xbox row) |
| S33 | PASS | swap: open profile hl1 changed in memory only (file md5 equal, unsaved), hl2 and other saved on disk; the Swapped entry lists "Saved hl2.xml (14 inputs)", "Saved other.xml (2 inputs)" |
| S34 | FAIL | gripe 2 |
| S38 (Tidy removal) | PASS | edited library.json (dates 2026-01-05, 02-05 (own save), 06-01, 10-20; deleted Bg Copy with no setups); at 6 months the list showed the 2 old autosaves and Bg Copy; nothing changed until Remove from Library; then the 2 files and the device went, "My old own save" and the 2-month-old autosave stayed; months box refuses 0. (My `window.click` on the dialog's red button did nothing, `window.press` worked: test-tool quirk, not counted) |
| S39 | NOT TESTABLE | dropping a file from outside needs an OS drag; `window.drag` only moves between items of the window |
| S50 | NOT TESTABLE | `window.click` has no Ctrl or Shift (native/crates/ui/src/window_plumbing/tools.rs: click args are window, at, button, count); Shift+Down in the list did not extend the selection |

## Re-proofs asked for
1. "The open Library window doesn't follow a Delete Device from Home": reproduced (gripe 5).
2. "Remove then Undo loses the imported folder's recovery copy": reproduced, and something the user needs is lost: the previous module file and pictures from before the last import (gripe 4).

## Already known
- GC-HISTLIB-6 (failed open keeps the old file; now extended, gripe 6), -7 wording "Not a valid zip." (empty and truncated files still say it), -12 (CRLF on Library restore), -14 (disabled controls without reason), -19d (Export folder "Device packs"), -23 (log "Folder of X looked up without its device id" also appears on every Import onto Test Stick and Small Stick).

## Works well
- Restore of device-map saves puts back every picture byte-identical; the pack carries and restores background pictures.
- Import refuses clearly for newer, oversized and damaged files, and a failed write replaces nothing.
- Missing-mode import says exactly what it created and where an orphan mode went.
- Tidy Library shows what it would remove and removes nothing until confirmed; an own save is never offered.
