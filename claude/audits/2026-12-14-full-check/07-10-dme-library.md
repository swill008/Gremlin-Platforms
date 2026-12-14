# Full check 2026-12-14: Device Mapping Editor (07) and Device Library (10)

Agent FC-DME. Start 12:36, end 12:49 (clock `date +%H:%M`). Build `E:\RustBuild\batch-names-app`, resources `E:\RustBuild\batch-names-res`.
Setup: own off-screen copy (QT_QPA_PLATFORM=offscreen), USERPROFILE `scratchpad\fc\FC-DME\home`, `--test-api`, driven with gremlin-ctl.
Test Stick built in, "Twin Stick" plugged with `test.plug` (each plug gets a new id). Profile `p1.xml` = `test/behaviour/profiles/avjoy_map_to_vjoy.xml`.
The first copy quit at 600 s (GREMLIN_TEST_HANG_LIMIT, "session limit passed"); I restarted it once with 1500 s on the same home.
Screenshots: `scratchpad\fc\FC-DME\shots\`. Only this file was written in the repo.

Result: 22 PASS, 6 FAIL, 9 NOT TESTABLE / not reached (of the spec statements touched; most of 07 S42-S132 and 10 S12-S41 were not reached in 13 min).

## Results

| Spec ref | What I did | Result | Evidence |
|---|---|---|---|
| 07 S1 | Opened by Tools > Mapping command; one window | PASS | `windows` lists one "Device Mapping Editor" |
| 07 S2 | Opened with no device | PASS | "Choose a device from the File menu."; no map file written (modules folder had no map) |
| 07 S3 | File > Device lists devices, tick on shown one | PASS | `Test Stick` checked=yes |
| 07 S4 | vJoy not in File > Device | PASS | list: Keyboard, Logical Device, OSC, sticks |
| 07 S5 | Unplug shown stick: cover text | PASS | "Connect Twin Stick to see its device map." |
| 07 S5 (load itself on replug) | Replugged with `test.plug` | NOT TESTABLE | test.plug gives a new id (…03 then …04), so it is a different device; the editor stayed on the old id |
| 07 S11 | Device with no background (Twin Stick) | PASS | empty black map (shots/dme13.png) |
| 07 S14-S16 live chips | Needs input presses | NOT REACHED | |
| 07 S19 | File > Edit Mapping | PASS | pool + Layers appear, no prompt |
| 07 S20 | Moved/placed chips, Ctrl+S | PASS | message "Saved to the module file."; module.json has chips, friendly names, hotFx/chipFx (X 60% -> chipFx 0.6) |
| 07 S25 | Moved chip, File > Cancel | PASS | "Unsaved Changes" with Cancel / Discard / Save |
| 07 S26 | Discard | PASS | chip back at saved place, window back to view-only |
| 07 S40 | Edit > Background > Add Picture (answer_dialog, 64x64 PNG) | PASS with note | "Added to the background. Undo takes it away."; after Save `pictures/pic.png` copied, node `"plane": "background"`; `pictures/device-photo.png` written (S157) |
| 07 S45 | Pool lists unplaced controls | PASS | Button 1.. Hat 2; placed chips leave pool |
| 07 S51-S52, S48, S47, S49 | Delete, groups, chip-only, two-row names | NOT REACHED | |
| 07 S59 | Edit > Mirror Layout | PASS | chips swapped sides, pictures not flipped, "Mirrored left to right. Undo puts it back." |
| 07 S61 | Edit > Reset Layout | PASS | asks first: "Reset the layout?" ... "Ctrl+Z brings the layout back." (did not confirm) |
| 07 S10 | Rename the stick; editor uses new folder | PASS | after rename, Module file path ends `modules\Beta Stick\module.json`, title "Device Mapping Editor - Beta Stick" |
| 07 save and reopen | Closed window, reopened, chose Test Stick | PASS | chips, leader and background picture all back (shots/dme12.png) |
| 07 S13, S28, S32-S38, S42-S44, S62-S66, S70-S132 | print/export, templates, recovery copies, labels, layers filters | NOT REACHED | time |
| 10 S1/S2 | Opened Library with Tools > Device Setup > Device Library | PASS | window, menus File/Edit/Device/View/Settings/Help |
| 10 S3 | Filter chips + search box + list + details | PASS | shots/lib1.png |
| 10 S4 | Status bar counts, limit, size, folder | PASS with cosmetic fault | "5 devices ... Autosaves: newest 10 per stick  Library: 400 bytes"; the size is cut to "Libra..." at 1100 px wide (shots/lib2.png) |
| 10 S6, S64, S65 | Rows: connected / not connected, thumbnail, name, count | PASS (but see F3) | photo thumbnail for Test Stick, glyph for others, "No saved setups" |
| 10 S8 | Select device shows name, description, state, inputs, last seen | PASS | "Connected · No saved setups / Inputs: 64 buttons, 6 axes, 2 hats / Last seen now" |
| 10 S7, S67 (connected) | F2 then typed "Ace Stick", Enter | PASS for folder/alias, FAIL for History text | folder `modules\Test Stick` -> `Ace Stick`, `device.json` name updated, alias in `devices/display/aliases`, Library record renamed |
| 10 S67 (5) History line | Read History window | FAIL | see F1 |
| 10 S7/S59 names everywhere (connected) | Home card, Device Bindings title, DME File > Device and window title, Search (profile p1), History | PASS | Home "Ace Stick"; Device Bindings title "Ace Stick"; DME list "Ace Stick"; Search "Ace" -> "5 uses in 1 profile", heading "Ace Stick", old name finds nothing |
| 10 S7 names in Health | Health window with no problems | NOT TESTABLE | "0 problems in 0 profiles"; no problem to show a name |
| 10 S67 (1) empty name | Rename box emptied, Enter | PASS with note | nothing changes, box closes, no "Type a name." message (the shared RenameField ignores an empty name before the model sees it) |
| 10 S67 (2) name taken | Renamed a second stick to "Beta Stick" (already used) | see F2 | folder "(2)" rule not reached because the rename did nothing |
| 10 S7/S67 Library-only device | Twin Stick (module saved, unplugged, record without id) renamed to "Beta Stick" and later "Gamma Stick" | FAIL | see F2 |
| 10 S5 Library search box | typed p1, Beta, Twin, Default | PASS | p1 and Default find the device holding the saved setup; Beta/Twin find by name |
| 10 S12 | Device > Save to Device Library, ticked p1 | PASS | "Saved to the Device Library.", "1 saved setup" |
| 10 S15, S47, S52, S53 | Remove from Library on a Not connected device, then Edit > Undo | PASS | confirm names what goes ("Its folder here ... goes too", "restore it from Tools > History"); folder removed; Undo brought back row and `Twin Stick/module.json` |
| 10 S51 History | Library changes listed in History | PASS | "Renamed ... in the Device Library" at 12:40 |
| 10 aliases survive restart | Restarted the app on the same home | PASS | Home card and list still "Beta Stick" |
| 10 folder rename refusal (file open) | Needs a file held open in another program | NOT TESTABLE | |
| 10 S68 Reset name | Future feature | NOT TESTED (not built) | |
| 10 S14-S41 (export, autosaves, copy/swap/vJoy, tidy, settings) | | NOT REACHED | time |

## Failures

F1. History/status line names the new name twice (10 S67 step 5, wrong result, cosmetic but it is the user's record).
- Steps: Device Library, select a connected device "Test Stick", F2, type "Ace Stick", Enter. Open Tools > History.
- Expected: "Renamed X to Y in the Device Library" with X the old name (10 S67).
- Actual: "Renamed Ace Stick to Ace Stick in the Device Library" (also the Library status bar "Last change:" and the `history/modules.jsonl` title). A second rename (Ace to Beta) gave "Renamed Beta Stick to Beta Stick". The one rename of a Library-only device gave the right old name ("Renamed Twin Stick to Beta Stick"), so the connected-device path takes the old name after the alias/folder step has already changed it. Unverified owner: `native/crates/core/src/library.rs` `rename` (the title is built after `set_alias`), or `ui/src/backends/device_library.rs` "rename".

F2. Rename of a Library-only (Not connected) device does nothing visible (10 S7, S67; the RENAME-LIBRARY-ONLY gap is not closed for this case) (wrong result).
- Steps: plug Twin Stick, open it in the Device Mapping Editor, Edit Mapping, move a chip, Ctrl+S (creates `modules\Twin Stick`). `test.unplug` it. In the Library the row is "Twin Stick, Not connected". Select it, pencil, type "Gamma Stick", Enter (also tried "Beta Stick").
- Expected: name saved as alias, module folder renamed, row, Home card and Device Bindings read the new name.
- Actual: History and "Last change" say "Renamed Twin Stick to Gamma Stick in the Device Library" and `library.json` record name becomes "Gamma Stick", but the row still reads "Twin Stick", the Home card still "Twin Stick", the folder `modules\Twin Stick` is not renamed and no alias is saved. The record has `"guid": ""` (no device id), so no alias can be keyed; the record name and the shown name now disagree. Unverified owner: `core/src/library.rs` `rename` / `core/src/device_aliases.rs` `set_alias` (record created without the id when the device is unplugged after its first save).

F3. After a restart, a renamed plugged-in device gets a second, duplicate module folder and loses its picture (03 S130, 10 S64) (wrong result).
- Steps: rename Test Stick to Beta Stick (folder `Beta Stick` with a background photo), quit, start again with Test Stick plugged in.
- Expected: one folder per device, still named Beta Stick.
- Actual: a new folder `modules\Test Stick` (own `module.json`, no pictures) is created at start; log "Device folders Beta Stick and Test Stick have the same id" (WARNING); the Library row for Beta Stick shows the joystick glyph instead of its red/blue photo (shots/lib21.png vs lib1.png). The Device Mapping Editor still opened the `Beta Stick` file. Unverified owner: the start-up folder creation in `core/src/module_folders.rs` (looks up by the Windows name, not by id plus alias).

F4. A QML warning after saving a background picture (cosmetic, log noise).
- Steps: Add Picture to Background, Ctrl+S, move a chip, File > Cancel > Discard.
- Actual qt.log: `VkbRigFace.qml:228:5: QML QQuickImage: Cannot open: ...modules/cache/edit/<id>/added/pic.png` (the face still points at the edit's temporary copy after it is gone). Unverified owner: `qml/VkbRigFace.qml` source binding at the end of an edit.

F5. After Edit > Undo of a Library remove, the message line repeats itself (cosmetic).
- Actual: "Undone.  Restored that Device Library change; later changes stay. Put back Twin Stick/module.json. Restored that Device Library change; later changes stay." (shots/lib21.png).

F6. File > Exit (run-command file.exit) left the process running (possible hang; one observation).
- Steps: with Device Library, Device Mapping Editor (view-only) and a profile open, `run-command file.exit`. Log shows the API closing but no "Terminating Gremlin"; the process was still alive and responding 10 s later; I stopped my own process. Not repeated, so unconfirmed; an unseen quit question is also possible.

Other observations (not failures):
- Add Picture to Background leaves the new picture selected (handles and "Picture: pic.png" in Properties) while the status says Foreground; 07 S116 says the background cannot be selected in Foreground mode. Probably the "just added" selection; worth a look.
- A stray "Open Profile" dialog was open twice (after `profile load` and after a restart) and blocked all clicks in the Library until closed; I did not find what opened it (may be my own key presses reaching the main window).
- Status bar of the Library cuts "Library: <size>" to "Libra..." at 1100 px.
- Every API call is logged as WARNING in system.log (154 lines); only relevant to a test run.
- Main-window status bar still reads "Saved the module file to ...\Test Stick\module.json" after the folder was renamed (stale text).

## Not testable / not reached
- Replug picks up the map by itself (07 S5, S8): test.plug gives a new id each time.
- Live chips lighting (07 S14-S16): needs presses; `test.send_input` was not tried.
- Folder rename refused because a file is open (10 S67 step 2): needs a file held open in another program.
- Health showing a renamed device: Health had no problem lines.
- Reset name (10 S68): not built.
- Not reached in the time: 07 S12 damaged file, S32-S38 recovery copies, S62-S66 clipboard/paste (clipboard rules), S70-S74 labels, S75-S80 copy and templates, S82-S93 print and export, S94-S101 view/options, S102 layer filters, S111-S132 planes and panels; 10 S14-S41 and S43-S63 beyond the checks above.
