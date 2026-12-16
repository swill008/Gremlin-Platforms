# GC-HISTLIB: History, Export / Import Device, Auto Mapping Tool, Device Library (2.0.2, own off-screen copy)

Start 08:13, end 08:30 (`date +%H:%M`). Spec: 08-history-pack-automap.md section 8, 10-device-library.md section 8.
Copy: `E:\GuiCheck\GC-HISTLIB` (test stick plus plugged "Right Stick", "Small Stick"; profile `hl1.xml` = avjoy_map_to_vjoy).
Screenshots: `E:\GuiCheck\GC-HISTLIB\shots\`. Test-mode notes: saves made through `profile.save` are tagged "(by API)" in History (13 S7, not a gripe;
I used `run-command file.save` for the real path where it mattered). `test.answer_dialog` answers queue first-in first-out (an unused answer is
used by the next file dialog; this once misled me, not a program fault). `window.click` has no Ctrl/Shift, so multi-select cannot be driven.

Counts (statement groups below): PASS 74, FAIL 10, NOT TESTABLE 9, NOT REACHED 21.

## Proofs that restore and import give back the same files (content compared)
- History Restore of a whole profile ("before" of a save): written copy `hl1 (history ... before).xml` is byte-identical (cmp) to the profile text before that save.
- History Restore of an input ("Added the actions of Test Stick Button 3"), then Save: profile file byte-identical to the file before the Auto Mapping step.
- History Restore before / after of a module-file save (Test Stick): after "before" the friendly name went back; after "after" the module.json md5 equals the md5 taken before (identical bytes).
- History Restore of a Delete Device record (Small Stick): device.json and module.json md5 identical to the files before the delete.
- Export then Import Onto an existing device (after changing a name): module.json equals the exported file plus this machine's bound id/name (S56 holds: export has no bound id); only the changed name differs, as expected. Restore Import: module.json byte-identical to the file before the import. As a new device: folder made, wires in; Restore Import removed the folder.
- Library Undo of Copy (target had no file: file removed, Redo identical bytes), Undo of Swap (both module.json md5 identical), saved-setup Export (byte-identical to the library file).
- Not byte-identical: Library "Remove from Library" then Undo, and Library Restore / Copy write module.json with CRLF line endings where the program's own saves use LF (content identical after stripping CR). See GC-HISTLIB-12.

## Gripes (worst first)

**GC-HISTLIB-1** Bug, high at 150 %. Device Library, saved setup or device selected, UI scale 150 %. The details pane buttons Swap with Another Stick, Change vJoy Output, Export and Delete sit below the bottom of the window (y 811-919 in a 780 px window); Copy is half hidden under the status bar. The window cannot be made smaller than its opening size, and the pane does not scroll, so these buttons cannot be reached except through the right-click menu. Steps: Options > Interface > Ignore Windows display scaling on, UI scale 150, restart, Tools > Device Setup > Device Library, click a saved setup. Expected: every control reachable at 70-200 % (task brief; 10 S3). Shot: `shots/sc150_lib2.png`, `sc_DeviceLibrary.png`. Certainty: reproduced twice with coordinates from `window read details`. Fix: let the details pane scroll or raise the window's minimum height with the scale.

**GC-HISTLIB-2** Bug, medium. History at 150 %. The window opens 1140 px wide but the right pane is laid out wider: "Show full before/after" sits at x 1299 (off the window), "Restore to after this change" runs to x 1263 and the explaining sentence is cut ("...as it was befo"). Steps: scale 150, restart, Tools > History, pick any change. Expected: S28-S38 reachable. Shot: `shots/hl_a.png`. Certainty: reproduced twice. Fix: wrap the button row or make the window's width follow the scale.

**GC-HISTLIB-3** Bug (layout), medium. Device Library Settings dialog (Settings > Device Library Settings...). The dialog frame is only 143 px high: "Keep the newest 10 autosaves per stick" is half hidden behind the OK / Cancel buttons, and "Copy and Swap tick by default" and "Library folder / Move..." are drawn below the frame, outside the dialog. The controls still respond to clicks (I toggled Calibration), but it looks broken. Steps: open it twice, same result. Shot: `shots/st1.png`. Cause: `qml/DialogLibrarySettings.qml:57` puts a ColumnLayout in the Dialog with no implicit height (popup item height 0 in `window read details`). Fix: give the dialog an implicitHeight / use contentItem.

**GC-HISTLIB-4** Bug, medium. Copy to Another Stick, preview warning. The warning box says "What Small Stick has isn't known, so nothing could be checked." for a connected stick, and lists nothing. Pressing Copy then does know the stick: the result lists "Left out controls Small Stick doesn't have: Button 9 ... Axis 8, Hat 1, Hat 2", and Swap's dialog also knows Right Stick's controls. So the preview (10 S23, S66) fails to warn up front. Steps: select a saved setup, double-click, pick another connected stick. Shot: `shots/c1.png`, `c2.png`, `c3.png`. Certainty: reproduced for Right Stick and Small Stick. Probable owner: `native/crates/core/src/device_pack.rs:1263` `device_limits` compares the ids only by case and spaces, while `library_copy.rs:404` `same_stick` normalises; the preview passes an id form that does not match the live list. Could not prove for real hardware (test sticks only). Fix: use the same normalised key in `device_limits`.

**GC-HISTLIB-5** Awkward / Looks, medium. Copy, Swap and Restore result lines list every missing control one by one ("Button 9, Button 10, ... Button 64, Axis 3, Axis 6 ..."): a 6-line block that fills a third of the window and pushes the details buttons out of sight. The Swap dialog's warning box has the same wall of text in a small font. The Auto Mapping Tool already abbreviates ("buttons 4-64"). Steps: Copy Test Stick's setup to a 2-axis, 8-button stick. Shot: `shots/c3.png`, `s1.png`, `s3.png`. Certainty: reproduced 4 times. Fix: write ranges ("Buttons 9-64") and cap the message height.

**GC-HISTLIB-6** Bug, medium. Export / Import Device, Import tab. When the chosen file cannot be opened, the previously opened file stays on screen with the Import button enabled, so a user can import the old file believing it is the new one. The message names no file. Steps: open a good .gmap, then Choose File and pick a damaged file. Shot: `shots/bad_garbage.png`. Certainty: reproduced twice. Fix: clear the open file on failure and name the file in the message.

**GC-HISTLIB-7** Wording, medium. Export / Import Device error messages: a damaged file says "Not a valid zip."; a wrong zip says "This is not a device folder file: it has no gmap.json." Spec 08 S79a asks for "This file can't be read" and says "file", not "zip"/internal names. Shot: `shots/bad_garbage.png`. Certainty: reproduced 2 times each.

**GC-HISTLIB-8** Bug, medium. Delete key on a saved setup does nothing (10 S55: Delete on a selected setup runs Delete..., asking first). On a device row it works. Steps: Device Library, click a saved setup row, press Delete (tried on three rows, nothing opens). The right-click Delete... and the details button work. Certainty: reproduced 3 times. Fix: route Delete from the setup rows too.

**GC-HISTLIB-9** Bug, medium, seen once. Device Library window left open while Delete Device is run from Home: the list still showed Small Stick as "Not connected, 5 saved setups" and the status bar "12 saved setups" after the delete finished; after closing and reopening it showed "Deleted" and 13 setups. Steps: open Library, Home card right-click > Device > Delete Device, Continue, Delete Device, OK. Expected: 10 S59/S51 follow at once. Certainty: seen once (could not prove the second time). Shot: `shots/dl1.png`, `dl2.png`.

**GC-HISTLIB-10** Looks, low-medium. Library Swap: "Swapped." is shown in red error styling because the result carries warnings. A successful swap reads as a failure. Shot: `shots/s3.png`. Fix: use normal colour for the first sentence, a warning colour only for the notes.

**GC-HISTLIB-11** Looks, low. Export / Import Device and other message bars: the bottom bar is cut off, its text sits on the lower edge and black space is left under it (bar 32 px, close button 48 px). Shots `shots/e3.png`, `e5.png`, `bad_garbage.png`. Reproduced on every message. Also the bar's text stays ("Wrote ...") when switching to the Import tab.

**GC-HISTLIB-12** Bug (small), low. Library Undo of "Remove from Library" gives back module.json with CRLF line endings (bytes differ from the original, content equal) and does not bring back the `imported\` recovery copy; Library Restore/Copy also write CRLF where History's restore and the program's own saves write LF. Steps: Remove Small Stick, Undo, md5 compare (`GC-HISTLIB/before_remove.txt` vs `after_undo.txt`). Certainty: reproduced 3 times (remove-undo, copy, restore). 10 S52 says Restore puts every piece back. Could not prove the recovery copy has to come back.

**GC-HISTLIB-13** Missing feedback, low. Renaming in the Device Library gives no message (the line still shows "Device Library Settings saved." from an earlier action); an empty name closes the box silently (10 S67 (1) asks for "Type a name."; known from 2026-12-14 as "PASS with note", still so). Reproduced twice.

**GC-HISTLIB-14** Awkward, low. Disabled controls with no reason: Library details Export... and Delete Saved Setups... (greyed, no tooltip); the Change button in Change vJoy Output when there is only one vJoy (no text such as "No other vJoy device"); the Device menu opens as nothing at all when no row is selected; Export / Import Device Import button disabled with no hint when "Name of the new device" is empty, and the box is not filled with the file's device name ("Brand New Stick"). Shots `l1.png`, `v1.png`, `n1.png`.

**GC-HISTLIB-15** Wording, low. History Before/After show program words: "Minimize to tray: False / True" (Options shows a tick), "Map to vJoy (vjoy device id 1, vjoy input id 3, vjoy input type button, button inverted False)". Shot `shots/h4.png`, `h16.png`.

**GC-HISTLIB-16** Awkward, low. History, a module-file entry: three different saves are all titled "Saved Test Stick: checked controls and names" (names only changed), and the Before/After view starts with about 70 unchanged lines; the changed line is at the very bottom (Next Change jumps to it). 08 S30 asks for "a module file's changed parts". Shot `shots/h12.png`, `h13.png`. A short "Changed the name of Axis 1: Roll to Pitch" line would do.

**GC-HISTLIB-17** Looks, low. History "Show" box is too narrow: "Module file" and "Device Map..." are cut ("Module files", "Device Mapping Editor"). Shot `shots/h10.png`. Also while searching, "N found" appears under the box and the Show / Refresh / Clear row jumps down 10 px; a failed search shows both "Nothing matches" and "No saved changes to show." (shots `h21.png`, `h22.png`). With pending new changes on an empty list the bar says "5 new changes" over "No saved changes to show." (`h1.png`).

**GC-HISTLIB-18** Looks, low. Library status bar at 1180 px: once a change exists, "Last change: ..." is cut with an ellipsis and the folder label is cut at its left ("...y folder: E:\..."); at 150 % too (`shots/l5.png`, `sc_DeviceLibrary.png`). A long unbroken name runs past the History list edge (`shots/run_h.png`). The Library search placeholder is cut at 150 % ("(Ctrl...").

**GC-HISTLIB-19** Wording, low. (a) "File > Load Profile" in History's whole-profile message against "File › Save Profile" elsewhere; (b) History says "Put back Test Stick/module.json" / "Put back into the open profile" while the Library Undo now says "Restored" (D4 wording); (c) autosave names: "Autosave: before Restore of Autosave: before Import Device Test Stick" (a doubled "Autosave:", cf. 14a B) and "before Import Device Test Stick" reads like a stick name; (d) Options > Folders > Export folder says "Device packs saved from the program" (08 S79a: "file"); (e) Library View menu "Not Connected" against chip "Not connected"; "Open Module Setup..." has an ellipsis, "Open Device Mapping Editor" none; (f) Restore dialog title `Restore "Autosave: ..." ...` has a stray "..."; (g) saved-setup details repeat the name ("Kept automatically (Autosave: before Undo)"); (h) the Delete Device flow asks twice (a long dialog with a blue "Continue", then "Delete Small Stick?"); the long one is not red; (i) "Swapped 8 input(s)".

**GC-HISTLIB-20** Looks, low. Export / Import Device: the unselected tab ("Import" / "Export") is dim grey and looks disabled, not clickable (shot `e1.png`, `i2.png`); "Note" placeholder is cut ("For whoever imports it (o..."); on the Import tab "Put it on [Test Stick]" and the text box below it show the same name twice and the box changes the combo to "(the name typed below)" after an import; the Show Folder button has another height than Export...; the Import tab shows a large black void before a file is chosen; its caption "Windows name in the file. The device you choose below is the one that is written." is hard to follow.

**GC-HISTLIB-21** Awkward, low. Auto Mapping Tool: before any vJoy module file exists the Output module list is empty with no explanation ("No output module selected" with nothing to select); a full-height grey scrollbar is drawn on both lists although nothing scrolls (`shots/a0.png`, `a3.png`).

**GC-HISTLIB-22** Looks, low. Library rows for OSC and the Logical Device use the same joystick glyph as sticks (`shots/l0.png`).

**GC-HISTLIB-23** Log, low. System log: "Folder of Small Stick looked up without its device id" (WARNING) after Copy and Swap (08:19, 08:20): the folder is found by name there (cf. 6a). Everything else in `system.log` and `qt.log` was only test-mode lines.

## Coverage

### 08 History (S1-S48)
| S | Result | Evidence |
|---|---|---|
| S1 | PASS | `history\profile.jsonl`, `modules.jsonl`, `settings.jsonl` written, nothing in the profile |
| S2 | PASS | "Added/Removed the actions of Test Stick Button 3 in Default" at Save only |
| S3 | PASS | Save after Restore recorded only the changed input |
| S4 | NOT REACHED | modes / scripts / Profile Settings entries |
| S5 | NOT REACHED | needs more than 20 saves |
| S6 | PASS (with note) | a re-save with an unchanged profile after Output Module Setup still made "Saved hl1.xml" at 08:14: the text differed from the hand-copied sample, so not provable |
| S7 | NOT REACHED | Save As |
| S8 | PASS | Delete Device record restored files + (Library entries); DME pictures NOT REACHED |
| S9, S10 | NOT REACHED | DME view-only saves (GC-DME) |
| S11 | PASS | "Created the module file of vJoy 1", then "Saved vJoy 1: checked controls and names" |
| S12 | PASS | "Deleted the module file of Fresh Stick" after Restore Import |
| S12a | PASS | Library actions are entries; Restore of "Deleted Small Stick" worked |
| S12b | PASS | dialog text as spec, Cancel default, refused while Run (button off), left one red "History cleared" entry, files folder emptied |
| S13 | NOT REACHED | write failure |
| S14 | NOT REACHED | recovery copies |
| S15 | PASS | "Changed UI scale", "Changed Ignore Windows display scaling" recorded; window sizes not |
| S16 | PASS | two option changes within 1 s made one entry |
| S17 | PASS | "Changed Minimize to tray" |
| S18, S19 | PASS | profile entries aged 200 days were removed at the first entry after restart (8 to 6 lines) |
| S20 | NOT REACHED | |
| S21 | PASS | half line appended to settings.jsonl: skipped, next entry on its own line |
| S22 | NOT REACHED | |
| S23, S24 | PASS (quit) | quit with unsaved profile asked, wrote the Save entry; no hang. Bounded wait NOT TESTABLE |
| S25 | NOT TESTABLE | second copy |
| S26, S27 | NOT REACHED | folder move |
| S28 | PASS | day headings, title, time, area, folded rows "2 changes" / "3 changes" open to rows (shows N-1 children, see note) |
| S28a | PASS | restore adds a tag not a row; "N new changes · Show"; selection kept |
| S29 | PASS | all five areas and search tried (`h10`, `h21`); combo too narrow (GRIPE 17) |
| S30, S30a | PASS | readable lines for input, module file, settings, whole profile ("The whole profile (10 KB)") |
| S31 | PASS | Input Module Setup History: "Only Test Stick" |
| S32 | NOT REACHED | id spelling |
| S33 | PASS | "Only Test Stick" line and Show All |
| S34 | PASS | Tools > History from the menu shows everything while a filtered window was open |
| S35 | PASS | |
| S36 | FAIL (spec text) | empty text is "No saved changes to show." ok; nothing picked reads "Pick a change to see what restoring it does." not S36's text (S30a era text, spec not updated) |
| S37 | PASS | picking the same change again re-reads |
| S38 | PASS | one main button, link "Restore to after this change", asks first |
| S39, S39a | PASS | tags "Restored", "Reapplied", record "Restored: ..." not stacked (jsonl `of` field) |
| S40 | NOT REACHED | other-profile refusal |
| S41, S42 | NOT REACHED | unreadable input / deleted mode |
| S43 | PASS | device files back, byte-identical |
| S44 | PASS | setting back at once |
| S45 | PASS | copy next to the profile with date/time/Before; byte-identical |
| S45a | NOT REACHED | |
| S46 | NOT REACHED | |
| S47 | NOT REACHED | |
| S48 | NOT REACHED | "Created"/"Deleted" button state |

### 08 Export / Import Device (S49-S114)
| S | Result | Evidence |
|---|---|---|
| S49, S49a | PASS | one window, `.gmap`; Home card Export/Import greyed for an unplugged stick (see 03 note below) |
| S50, S51 | PASS | list holds connected + module devices; Right Stick: "This device has no module file yet." |
| S52 | NOT REACHED | damaged module file |
| S53 | PASS | "Default (5)" ticked |
| S54, S55 | PASS | gmap.json: madeBy, note, version, app, exportedAt, modes. Mode parent not shown for Default (could not prove) |
| S56 | PASS | no boundGuid/boundName in the exported module.json |
| S57 | PASS | name without extension got .gmap; Save only offers via test answer |
| S58 | NOT TESTABLE | Show Folder opens Explorer |
| S59, S59a | PASS | sections Input module / Wires / vJoy 1; Onto existing chosen for a known device, As a new device for a new id |
| S59b | PASS | "Import as a New Device?", plain Import, folder made, Restore Import removed it |
| S59c, S62 | PASS | existing-device path |
| S60 | NOT REACHED | newer file (my crafted file carried this program's version, so the message could not be judged) |
| S61 | NOT REACHED | missing driver |
| S63 | NOT REACHED | |
| S64 | PASS | red Replace / Cancel with counts "5 here, 5 from the file", backup note, profile-on-disk note |
| S65-S67, S69-S72b | NOT REACHED | detail merge rules |
| S66 | NOT REACHED | |
| S68 | PASS | wires replaced in Default only |
| S73 | PASS | previous module kept as `imported\module <date>.json` |
| S74 | PASS | profile "unsaved" after import |
| S75, S113, S114 | NOT REACHED | backgrounds (GC-DME) |
| S76-S79 | NOT REACHED | failure paths |
| S78 | NOT REACHED | |
| S79a | FAIL | messages say "zip", "gmap.json" (GRIPE 7); rest says "file" |
| S79b | PASS | blank line between files and wires part |
| S80 | PASS | Restore Import for both targets, byte-identical |
| S81, S82 | NOT REACHED | |
| S83, S84 | NOT REACHED | |
| S84a | PASS | confirm text says how to take it back |
| S85 | NOT REACHED | Module Setup import Undo |
| S86 | PASS | Delete Device kept "stick deleted" autosave (`Autosave 082700.gmap`), message "An autosave was kept" |
| S87 | PASS | library folder under the data folder |
| S88 | NOT REACHED | Delete File |
| S89 | NOT REACHED | |
| S100 | PASS | note on History, Auto Mapping Tool and Export / Import while Run |
| S106, S106a | PASS | one row per device (twin ids NOT TESTABLE with two real identical sticks) |
| S107 | PASS | export wrote, result with size; busy state not seen (instant) |
| S108 | NOT REACHED | |
| S110 | NOT REACHED | 64 MB limit |
| S111, S112 | PASS | one `.gmap` named after the device |

### 08 Auto Mapping Tool (S90-S109)
| S | Result | Evidence |
|---|---|---|
| S90 | PASS | made actions to the same number, in Default |
| S91 | PASS | "No output module left for Test Stick: select more outputs, or turn on Combine..." |
| S92 | PASS | "Skipped vJoy 1 axes 3, 6-8: not claimed by the output module." |
| S93 | PASS (not proven) | toggle ran; claim result not verified in file |
| S94 | PASS | "4 inputs kept their actions"; used outputs skipped |
| S95 | PASS | confirm "Replace the actions in mode Default?" with Replace Actions / Cancel (stopped at the dialog) |
| S96 | NOT REACHED | remembered after reopening: Overwrite showed off on reopen after I closed with it off |
| S97 | PASS | text says in memory only, "load the profile again to undo" |
| S98 | NOT REACHED | nested actions |
| S99 | PASS | only vJoy modules listed |
| S101 | PASS | vJoy 1 appeared in the list after its module file was made; unplugged Small Stick stays listed |
| S102 | PASS | Esc does not close it (or Export / Import) |
| S103 | PASS | "actions" wording |
| S104 | PASS | red / green line tint, word tint, Next / Previous Change |
| S105 | PASS | ticks kept after Create |
| S109 | PASS | "Skipped vJoy 1 buttons 5-6: already used by another input in this mode" |

### 10 Device Library (S1-S68)
| S | Result | Evidence |
|---|---|---|
| S1 | PASS | menus File, Edit, Device, View, Settings, Help match; Device menu empty with no selection (GRIPE 14); Edit Undo/Redo labels generic |
| S2 | PASS | opens from Tools and toolbar button; card menu open on card NOT REACHED |
| S3 | PASS | chips, search, list, divider |
| S4 | PASS | counts, limit, size, folder (cut text, GRIPE 18) |
| S5 | PASS | search by name, "hl1", autosave reason; Ctrl+F / Esc NOT REACHED |
| S6 | PASS | Connected / Not connected / Deleted / INTERNAL INPUTS |
| S6a | NOT REACHED | |
| S7 | PASS | rename shows on list and History; Home name sync NOT REACHED |
| S8 | PASS | name, description, state, inputs, last seen |
| S9 | NOT REACHED | old folder |
| S10 | PASS | caret, newest first, save mark and autosave mark |
| S11 | PASS | Holds lines, photo preview, Activity list |
| S12 | PASS | Save to Device Library dialog: per profile, one setup |
| S13 | PASS | renaming an autosave made it "Was an autosave, now yours" |
| S14 | PASS | Export Saved Setup writes `.gmap`, byte-identical |
| S15 | PASS | confirms name what goes; Remove from Library on Not connected; Clear Setup (connected) NOT REACHED |
| S16-S18 | PASS | autosaves for Copy, Swap, Undo, Import, Restore, stick deleted; Delete File NOT REACHED |
| S19 | PASS | set 3: older autosaves removed |
| S20, S20a | NOT REACHED | |
| S21 | PASS | Delete Device keeps autosave, no "Save a copy" question |
| S22 | PASS | To list = plugged sticks only, "Only sticks plugged in now are listed." |
| S23 | FAIL | warning box says "isn't known" (GRIPE 4) |
| S24 | PASS | ticked modes replace; unneeded controls left out and listed |
| S25 | PASS | autosave then Undo (and Redo) identical |
| S26-S28 | PASS | Swap exchanged module files, Undo restored both identically; the warnings in both directions are a wall of text (GRIPE 5) |
| S29 | NOT REACHED | refusals |
| S30-S32 | NOT TESTABLE | needs a second vJoy (only vJoy 1 exists; Change disabled) |
| S33, S34 | NOT REACHED | other profiles; the profile `hl1 (history ...)` listed with unticked default |
| S35 | PASS | File > Import Device added "Brand New Stick" as Not connected, message "Device file added as a saved setup." |
| S36 | FAIL | settings dialog garbled (GRIPE 3); the keep count and default ticks do work |
| S37 | PASS | folder `device library` under data folder |
| S38 | PASS (list) | Tidy dialog opens, "Nothing to tidy."; removal NOT REACHED (minimum 1 month, items are new) |
| S39 | NOT TESTABLE | drag and drop |
| S40 | PASS | double-click opened Copy with the setup as From |
| S41 | PASS | Undo/Redo of Copy, Swap, Remove, Restore, rename |
| S42 | PASS | F1 opens Help on the Device Library chapter with View Full Help |
| S43 | PASS | right-click selects then opens; Menu key / Shift+F10 NOT REACHED |
| S44-S46 | PASS | menus for device, saved setup, (empty-space menu NOT REACHED) |
| S47 | PASS | red delete items, state in the title; tooltips NOT REACHED |
| S48 | PASS | Restore to This Stick |
| S49 | PASS | Keep This Autosave |
| S50 | NOT TESTABLE | Ctrl/Shift click not available |
| S51 | PASS | Library actions in History; Restore of "Deleted Small Stick" worked |
| S52, S53 | PASS (S52 FAIL in detail, GRIPE 12) | Remove, Undo; Undo/Redo buttons in menu title and status bar |
| S53a | PASS | "Last change: ..." / "Undone: ..." |
| S54 | NOT REACHED | message Undo link |
| S55 | FAIL | Delete key on a saved setup does nothing (GRIPE 8); on a device row it asks |
| S56 | NOT REACHED | |
| S57 | NOT REACHED | unreadable row |
| S58-S59 | NOT REACHED | viewers following |
| S60-S63 | PASS | every saved setup is a `.gmap` (Library files) |
| S64, S65 | PASS | 40 dp thumbnail and 58 dp rows |
| S66 | NOT REACHED | divider memory |
| S67, S67a | PASS | folder not renamed for a stick without one; Undo/Redo of rename; empty name silent (GRIPE 13) |
| S68 | NOT REACHED | Reset name |

## Already known
- D1 Library status bar: size now shows in full ("Library: 3.3 KB") but the "Last change" and folder text get cut (GRIPE 18).
- D4 Library Undo message: now one sentence, "Undone. Restored the Device Library change; later changes stay." plus the file lines; holds.
- D5 Auto Mapping "4 inputs kept their actions": holds.
- 3a History "Renamed X to Y" with the old name: holds ("Renamed Right Stick to Left/Stick...").
- 14a B doubled "Autosave:": a related nesting remains (GRIPE 19c).
- 5a / 6a (rename of a Library-only stick, duplicate folder after restart): not retested here; GRIPE 23's log line points to by-name lookups still used by Copy and Swap.

## Works especially well
- Restore, Import and Undo give back the same bytes for profiles, module files and Delete Device (proofs above); Restore always asks first and says what comes back.
- Before / After view with red and green line tints and Next / Previous Change is clear.
- Library Undo / Redo (Copy, Swap, Remove, Restore) works through the autosaves and keeps its own autosave.
- Clear History dialog says exactly what goes; the Auto Mapping Tool reports skipped ranges with true reasons.
