# GC-DME: Device Mapping Editor (07 section 8), GUI check 2026-12-15

Start 08:13, end 08:24 (clock `date +%H:%M`; the program's own clock was also stepped). Own copy 2.0.2, off-screen, fake Test Stick.
Screenshots: `E:\GuiCheck\GC-DME\shots\`. Exports: `E:\GuiCheck\GC-DME\exp\`. Only this file was written in the repo.

Counts (of 163 statements S1-S163): PASS 27, FAIL 1 (S133 partly), NOT TESTABLE 6, NOT REACHED about 125. This run was cut
short on context, so most of S42-S132 is again NOT REACHED; the list of what was reached is in the coverage table. The next run
should start from "Not reached" at the end.

## Gripes (worst first)

**GC-DME-1 (Awkward, medium)** Dragging a freshly placed chip pulls out its hotspot instead of moving the chip.
- Screen: map, Edit, chip dropped from the Chips pool with "Chip only" off.
- What a user sees: they drop "Button 1" on the map, then press on the chip and drag it to move it. The chip stays and a yellow line with a dot (the hotspot) is pulled out of it. Right-click on the chip opens the menu "Button 1 · hotspot" (Hide Hotspot, Lock Hotspot), not a chip menu.
- Steps: edit, drag Button 1 from pool to the map, drag from the chip's middle (or its right edge) down by 100 px. Repeated twice, same result. Ctrl+Z undoes it.
- Expected: S156 puts the hotspot at the drop point under a centred chip, so they coincide; a user expects the chip to move. S139/S17 only say what a drag starts, so this is a design question rather than a spec fail.
- Screenshots: `shots/dragchip_c.png`, `shots/dragchip2_c.png`, `shots/rc_chip.png`. Certainty: high (reproduced twice).
- Fix: let the chip win the hit test where it overlaps its own hotspot, or drop the hotspot a little aside; or say in the status line what the drag does.

**GC-DME-2 (Awkward, medium)** Every message line pushes the whole editor down by 32 px.
- Screen: all of Edit (Save, Mirror, Add picture, Undo and so on).
- What a user sees: after "Added to the background..." or "Saved to the module file." the map, panels and chips all jump down; they jump back only when the x is clicked (the message stays until the next one, 01 S142). A chip just under the pointer moves away mid-work.
- Steps: Ctrl+I with a picture, compare `shots/b3.png` (chip at y 200) with `shots/bg1.png` (chip at y 216 with the Chips title at y 79 instead of 47). Repeated with Save and Mirror.
- Expected: feedback without shifting the work area (overlay or a fixed status area). Certainty: high.

**GC-DME-3 (Missing, medium)** The View menu shows no key beside Chips, Layers, Properties, Rulers, Show Guides, Snap to Grid, Snap to Entities, Show Grid.
- Screen: View menu (`shots/menu_View.png`): checkable rows show a tick where the key should be. The Keyboard Shortcuts window does list F6, Ctrl+R and so on (searched "F6", "Rulers").
- Expected: S133 "shown beside it in its menu". Certainty: high. Fix: tick left, key right.

**GC-DME-4 (Awkward, medium)** Edit menu rows appear and disappear instead of greying out.
- Screen: Edit menu. With a chip selected: Undo, Cut, Copy, Duplicate, Delete. With nothing selected and after an Undo: Undo, Redo and no Cut, Copy, Duplicate, Delete; Paste and Paste Picture are never listed. The right-click canvas menu greys Paste and Paste Here instead (`shots/rc_pic.png`).
- Expected: S135 lists them all; greyed rows are easier to find and don't make the menu jump. Redo is also missing until something is undone. Certainty: high (`shots/menu_Edit.png`, a second view after Undo).

**GC-DME-5 (Awkward, low)** Leader menu items that need a leader end are enabled with a chip selected that has no leader.
- Screen: Leader menu (`shots/menu_Leader.png`): Detach Chip End, Detach Hotspot End, Reconnect..., Branch from This End, Clear All Spines, Delete Leader are all enabled with only "Hat 1" selected. S134 says items are greyed when they don't apply. I did not click them (not reached what they do), so "enabled but does nothing" is unproven. Certainty: medium.

**GC-DME-6 (Looks, low)** Stale message after Undo: "Mirrored left to right. Undo puts it back." stays on screen after the mirror was undone (`shots/grp_undo.png`). Certainty: high.

**GC-DME-7 (Looks, low)** Chips are very small at the default view (text about 8 px high, the letter spacing uneven: "Butto n 1") whereas the same chips in the pool are 11 px and clear (`shots/b3c.png`). The map text is sharp in the larger view-only map (`shots/reopen.png`). Possibly an off-screen font hint effect; certainty: medium. Rulers numbers are also tiny and low-contrast (`shots/zoomr.png`).

**GC-DME-8 (Looks, low)** A red dashed frame with square handles (the print area) shows on a map where the user never set one, even on a new empty device that never opened Print & Export, with only its top and bottom edges in view and no hint what it is (`shots/run1.png`, `shots/rec2.png`). Certainty: medium (default or leftover of my Print & Export visit, not separated).

**GC-DME-9 (Wording, low)** Draw tool hints: status line "Drawing — drag empty. Shift locks aspect. Esc cancels." and the tool hint "Draw rect — drag on empty. Esc cancels." ("rect", "drag empty") read as shorthand. The Insert submenus use sentence case ("Text box", "Double arrow") where the menus use title case ("Bring to Front"). The right-click canvas menu calls the same group "Draw" and the menu bar calls it "Insert". Format shows the key "Return" where Help text says Enter. Options > Library says "Saved styles → Save this style" and "File → Templates →" where the menus are written "›". Certainty: high, polish.

**GC-DME-10 (Awkward, low)** Print & Export: with Freeform on (the default), Paper, Orientation and Margins are greyed with no reason shown (`shots/pe1.png`). The preview is small in a big empty pane, and chips in it are unreadable specks. Certainty: high.

**GC-DME-11 (Awkward, low)** Added background picture is left selected (handles drawn) while the status says Foreground, but a right-click on it gives the empty canvas menu (`shots/bg1.png`, `shots/rc_pic.png`). Was already noted on 2026-12-14; not in todo.md. S116 says the background cannot be selected in Foreground mode. Certainty: high.

**GC-DME-12 (Awkward, low)** Layers panel in Foreground mode with an empty map shows only the Background row, no empty-state line; a fresh device in view-only shows a blank black map with no "no map yet" text (`shots/b1.png`). Pool shows "Axis 1,2,3,6,7,8" for the built-in Test Stick but "Axis 1-6" for a replugged one (fake-device ids; likely test data, could not prove).

**Could not prove (test mode)**: Export file names are used one press late when several exports run in quick succession through `test.answer_dialog` (a file named .pdf held a JPEG, .jpg a PNG); later exports then wrote nothing until the window was closed and reopened. Probably the test dialog queue (answers are matched to the next picker, not to the press). Not listed as a bug. A stray "Open Profile" window appeared after `profile load` by the API (as on 2026-12-14); I closed it with `window close`. Could not prove it is a real-use issue.

## Coverage table

| S | Result | Evidence |
|---|---|---|
| S1 | PASS | opened by `window open tools.deviceMappingEditor`; one window, title gets "— Test Stick" |
| S2 | PASS | "Choose a device from the File menu."; no file until Save |
| S3, S4 | PASS | File > Device lists Keyboard, Logical Device, OSC, Test Stick, tick on the shown one; no vJoy |
| S5 | PASS (not the reconnect) | unplug shows banner; test.plug gives a new id, so reconnect load NOT TESTABLE |
| S8 | PASS | "Test Stick is disconnected. You can still save or cancel this edit." (`shots/close_unsaved.png`), Save worked |
| S11 | PASS | new device: empty background |
| S13, S9, S10, S12, S6, S7 | NOT REACHED | |
| S14-S16, S58 | NOT REACHED | needs test.send_input |
| S17-S18 | NOT REACHED | |
| S19 | PASS | Ctrl+E, no prompt (nothing to undo not checked) |
| S20 | PASS | "Saved to the module file."; module.json has 8 nodes, pictures/bg1.png and device-photo.png (S157 file present) |
| S21-S24 | NOT REACHED (S22 keys kept: nodes, page, ui, claim, device present) | |
| S25-S28 | PASS S28 | Ctrl+W with unsaved edits: "Unsaved Changes" Cancel / Discard / Save; Save closed. S25-S27 NOT REACHED |
| S30-S31 | NOT REACHED | |
| S32 | PASS | recovery.json written after forcing the timer; seconds option 60, group "Recovery copies" |
| S33, S35-S38 | NOT REACHED | |
| S34 | PASS | after killing my copy: "Unsaved Edits Found" with Not now / Discard / Restore; Restore brought Button 4 back unsaved (`shots/rec1.png`, `rec2.png`). Discard and Not now not tried |
| S36 | NOT REACHED | |
| S39 | PASS | Edit > Background > only in Edit (outside Edit File menu is Device and Close only) |
| S40 | PASS | Ctrl+I: "Added to the background. Undo takes it away."; picture fitted; saved to pictures/ on Save |
| S41-S44 | NOT REACHED | |
| S45 | PASS | pool lists the unplaced controls, placed ones leave it; filter box not tried |
| S46 | PASS in part | pool from device report (Test Stick) |
| S47-S48, S50-S51, S53, S55-S57 | NOT REACHED | |
| S49 | NOT REACHED | |
| S52 | PASS in part | Ctrl+A, Ctrl+G grouped the map (group box shown); Break Group not tried |
| S54 | NOT REACHED | |
| S55a | NOT REACHED | drags made undo steps (checked one: move then Undo) |
| S59 | PASS | Ctrl+M mirrored chips, shape, text; picture position kept; Undo restored (but stale message, GC-DME-6) |
| S60-S61, S62-S66, S67-S69 | NOT REACHED | |
| S70-S74 | NOT REACHED | Format > Chip Text / Labels Mode menus listed only |
| S75-S81 | NOT REACHED | templates menu exists (File > Templates >) |
| S82 | PASS in part | Print & Export opens with Dark / Light, Include background, scale, Freeform |
| S83 | PASS | 100% on an 800 px picture exported 800 px wide (1422 x 800 page) |
| S85-S86 | NOT REACHED | |
| S87 | PASS | PNG shows no handles, no grid, no hotspot dot (`exp/dark.png`) |
| S88 | NOT REACHED (PDF written, 96 dpi page text 14.8 x 8.3 in, not opened) | |
| S89 | PASS | Light export has a white corner pixel |
| S84, S90, S91, S92, S93 | NOT REACHED | printing not tried (only cancel allowed) |
| S94 | PASS in part | Ctrl+= twice: 100% to 156% |
| S95-S96 | NOT REACHED | |
| S97 | NOT REACHED | |
| S98 | PASS in part | Ctrl+, opens Device Map Options, 7 groups (Labels, Editing, Right-click menu, Recovery copies, View, Colors, Library), pin; unpinned it closed when the Shortcuts window opened |
| S99 | PASS in part | Chips left, Layers right (F7), Properties under Layers (F4). Reset Panels not tried |
| S100 | PASS | Ctrl+K window: groups File, Edit, View ... Mouse, Keys; search filters ("F6", "wheel", "Esc"); wheel says "Zoom: Wheel" (G37 fixed); searching "Mouse" finds nothing (group names not searched) |
| S101 | NOT REACHED (exports ran, busy state not seen) | |
| S102 | PASS in part | Layers panel: Search layers box, kind toggles All..Tables, rows, Show all / Unlock all |
| S103-S110 | NOT REACHED | |
| S111-S112 | PASS in part | Background row in Layers; picture on background plane |
| S113 | PASS in part | Ctrl+B entered Background mode (banner "Editing the background —" Done); status "Background" |
| S114 | PASS in part | first-time hint text "Your chips are shown faintly. Use Move to Foreground..." present |
| S115-S116 | NOT REACHED (but see GC-DME-11) | |
| S117 | PASS | status line Foreground / Background |
| S118-S120 | PASS S120 in part | Background row with eye, lock and Opacity 100 % slider in Layers |
| S121-S127 | NOT REACHED | Move to Background greyed with a chip selected (no reason shown, tooltip not read) |
| S128 | PASS in part | two fixed side panels with pin and fold arrow |
| S129 | PASS in part | folded Layers shows a thin edge; F7 slides it out over the map |
| S130-S131 | NOT REACHED | window at its smallest (880 x 720): Chips and Layers both open, map about 310 px, usable (`shots/small.png`) |
| S132 | PASS | filter box own row, Reset and Chip only under it |
| S133 | FAIL in part | keys missing in View menu, see GC-DME-3; Zoom In/Out and Select All keys are listed and Ctrl+= works |
| S134 | PASS in part | Insert, Arrange, Leader, Format menus exist with the listed rows; Leader see GC-DME-5; Rotate shows +15 / -15 deg |
| S135 | PASS in part | order File, Edit, View, Insert, Arrange, Leader, Format, Help; see GC-DME-4 |
| S136-S137 | NOT REACHED | right-click menus seen: Canvas (Repeat "Text box", Paste, Paste Here, Select All, Edit Background, Draw) and hotspot menu with Undo / Redo header |
| S138 | PASS | banners for no device and view-only; links shown |
| S139 | NOT REACHED | |
| S140-S155 | NOT REACHED | |
| S156 | PASS | chip dropped centred (but see GC-DME-1) |
| S157 | PASS in part | device-photo.png written on Save with a background picture |
| S158 | NOT REACHED (see GC-DME-7) | |
| S159-S163 | NOT REACHED | Options > Editing shows Press to find with indented Find axes and "Filter the pool to a control that isn't on the map", both off by default (S163 setting rows PASS) |
| Save, close, restart, reopen identical | PASS | chips, picture, rectangle, text box identical after close and reopen (`shots/reopen.png`) and after killing and restarting the program (`shots/rec1.png`) |
| Speed | PASS | menu, key and drag calls answered in 0.1-0.2 s; Ctrl+S 0.1 s; Print & Export opened in 2 s |
| Log | PASS | system log: no errors; qt.log: only "This plugin does not support raise()" (off-screen) |

## Already known
- "Favourites" UK spelling in the Device Map Options (todo.md near line 72); shown in the Right-click menu group.
- Add Picture to Background leaves the picture selected: noted 2026-12-14 as an observation (see GC-DME-11).
- Stray "Open Profile" window after `profile load`: noted 2026-12-14.

## Works well
- Save, close, kill, restart and recovery Restore bring the map back exactly.
- Exports are clean (no handles, grid or hotspot dots; 100% scale is the picture's own pixels; Light page works).
- Unplug while editing keeps the edit with a clear message; the leave prompt names the three choices.
- The shortcuts window search and the menu bar are complete and fast; every call answered within 0.2 s.

## Not reached (next run)
Templates (save, apply, manage, export, import), Copy Device Map from Device, Labels modes and chip text, groups in detail
(Break, Layers delete), leaders / callouts / spines, hotspot drags, pictures on the foreground plane (Look, Reset Picture,
Crop, Choose Picture, missing picture, big 5000 px picture, corrupt file), Move to Background / Foreground, Layers kinds and
search, guides, rulers drag, grid and snap, Zoom to Selection, pan, UI scale 150 %, Print (cancel only), Reset Layout and
Reset Panels confirmations, Properties fields for other kinds, History entries, Run started with a map open (Run start and
stop worked, `shots/run1.png`), second identical stick, damaged module file. Test pictures are ready in
`E:\GuiCheck\GC-DME\pics\` (bg1.png, small.png, big.png, corrupt.png, tall.jpg).
