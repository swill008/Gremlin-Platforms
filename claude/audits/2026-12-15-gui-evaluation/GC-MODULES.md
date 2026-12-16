# GC-MODULES: function test and screen evaluation of page 03 (Modules), program 2.0.2

Start 08:13, end about 08:35 (clock of `date`, test copy GC-MODULES). Screens are in `E:\GuiCheck\GC-MODULES\shots\`.
Counts (statements, grouped as in the table below): PASS 52, FAIL 4, PARTIAL / could not prove 5, NOT TESTABLE 6, NOT REACHED 14.

NOT TESTABLE through the test API: S27 / S24-key / S26 (a real Windows key press cannot be injected; `window.key` only reaches QML), S34 (no vJoy-in-use switch), S35 (only checked that Stop works), S112/S127 outside edits timing, S16 vJoy read-back.

## Gripes, worst first

**GC-MODULES-1. Bug, medium. Xbox Output View: pad sections do not follow a profile change while the page is open.**
Screen: Xbox Output View (`view.xboxOutput`). After loading a profile with Map to Xbox while the empty page was open, the header said "Driven by: [Test Stick]" but the body still said "No Xbox controller has a binding yet." The reverse also happens: File > New while the pad section was shown leaves "Xbox 360 1 ... 13 controls bound / Test Stick" with the header saying "[nothing]". Leaving the page and coming back fixes it.
Steps: open the page, `profile load` a profile with Map to Xbox (or `file.new`); compare header and body. Done twice, both directions. Shots: `xov1.png`, `xov2.png`, `xov3.png`.
Expected: S139/S140 (list follows the bindings notices), S118a (header follows; it does). Certainty: high. Fix: make the pad sections reload on the bindings notice that the header already hears.

**GC-MODULES-2. Bug, medium. A twin stick can read another stick's module (folder name collision).**
Steps (test mode): the Test Stick (id ...01) is unplugged and a stick of the same name comes back with a new id (...02); on Save its folder becomes "Test Stick (2)" because "Test Stick" is held by the old id. Plug a second stick of that name (id ...03): it is shown as "Test Stick (2)" and its card and Module Setup read the folder "Test Stick (2)" that belongs to id ...02. Both cards then show "1 button 1 axis 1 hat" and Module File > Browse for File imported into that same folder. Shot: `home_twin2.png` (two cards, same counts). Also: the old unplugged id's card and its red image disappeared (same card key), with Show disconnected on.
Expected: S2, S5, S6, S77, S132: a stale or other id never pulls in another device's file; each twin its own folder. Certainty: medium (sequence needs a re-plugged stick with a new id; test ids are sequential, real ones are not, but the rule collision is by name so a real HID stick that returns with a new id would hit it). Fix: when a device is shown as "<name> (2)", look its folder up by id only and never fall back to a folder whose stored id belongs to another device.

**GC-MODULES-3. Bug, medium. Keyboard and OSC cards with no module file have no Add Image... in the card menu.**
Right-click the Keyboard or OSC card on a fresh copy: the Device section lists only Import Device..., Reset Card Layout, Delete Device. Module Setup of the same device does offer Add Image.... Cause (read): `qml/StatusCard.qml:738-741` passes `isModule && damaged === ""` as enabled, and the menu hides disabled items. Stick cards with no module (after Start Fresh) behave the same.
Expected: S88 / S137 / gap 45 (approved 2026-10-12): "On a Keyboard or OSC card that has no module file yet, Add Image... creates the module file." Certainty: high. Shots: `menu_kbd_dev.png`.

**GC-MODULES-4. Awkward, medium. Module File dialog: the import report is a wall of text, and at the default window size the Undo link is not visible.**
Import a 64-button stick's file into a 12-button stick: the report lists "Button 13, Button 14 ... Button 64" (52 names, 20 lines). The dialog grows taller than the 980x640 window, the Close button sits on top of the report and the Undo link (which is the only way to undo, S59) is off screen. At 980x1000 it is visible (`mf_import_tall.png`); at 640 it is not (`mf_import.png`).
Expected: S59 Undo reachable; S56 "name the ones left out" (a count and a short list would do). Certainty: high. Fix: say "52 buttons and 3 axes were not copied (this device does not have them)" and let the report scroll.

**GC-MODULES-5. Wording / Awkward, medium. A damaged module file is explained badly where the user works.**
(a) Module Setup of a stick with a damaged file opens as if the stick had no module: all boxes empty, no word "damaged", no Start Fresh. (b) Save then shows "Save Failed: Not written. It is still only on this screen." and, a moment later, a second dialog "Error" on the main window: "Nothing was saved: the module file Test Stick\module.json is damaged (it is not valid JSON (Expecting property name enclosed in double quotes: line 1 column 31 (char 30))). ..." (c) Start Fresh's question repeats that parser text. The card itself says it well (red "Module file damaged - inputs blocked").
Expected: S64 text, S65. Shots: `dmg_ms.png`, `dmg_save.png`, `sf1.png`. Certainty: high. Fix: one dialog, no parser text (keep it for Copy Details), and a banner in Module Setup.

**GC-MODULES-6. Awkward, medium. Calibration: icon-only buttons and unlabelled boxes.**
Each axis has a reset icon and a save icon with no text and no tooltip (`DialogCalibration.qml:553-571`), four value boxes with no labels (lowest, center low, center high, highest; `:489-543`), and two bars with no labels (raw and calibrated). A new user cannot tell which button saves one axis. Shot: `cal1.png`. Certainty: high. Fix: tooltips "Reset this axis" / "Save this axis", small captions under the boxes and bars.

**GC-MODULES-7. Awkward, medium-low. Module Setup has no "claim all / clear all".** A 64-button stick means 64 clicks or 64 presses. Shot `ms_new.png`. Certainty: high.

**GC-MODULES-8. Awkward, low. Every successful Save opens a "Saved - Saved to the module file." box that needs an OK click.** The status bar already says it. Shots `ms_after_save.png`. Certainty: high.

**GC-MODULES-9. Looks, low. Module Setup bottom buttons jump.** Cancel / Save Module sit next to Undo/Redo on first open and jump to the right edge once "Last change:" text appears (`ms_reopen.png` then `ms_unchecked.png`). Done twice. Fix: keep the text area's width.

**GC-MODULES-10. Awkward, low. Module Setup of an unplugged stick** opens with an empty list and the text "No controls reported. For a stick, check that Windows sees it (Set up USB game controllers)", not saying the device is unplugged or that the saved claims are not shown (S88 says "view only"). Save then gives the right sentence (S46 passes). Certainty: medium (screen `ms_unp_save.png` shows the text behind the dialog).

**GC-MODULES-11. Wording, low. Picture words differ.** Stick/Keyboard/OSC: "Device Image", "No picture for this device. Add Image...". vJoy: no heading, "No photo for this module. Import image..." (lower case i) with button "Import Image...". Home cards say "No photo" (card with a module) and "No module photo" (others). Calibration, Module Setup and menus use "Image". Glossary rule: one word.

**GC-MODULES-12. Awkward, low. Module File dialog:** "Import from" is an empty box with no placeholder when there is nothing to import (`modfile.png`); after Delete File there is no message and the old claims and names stay visible behind the dialog until it closes (`delfile2.png`). Certainty: high.

**GC-MODULES-13. Looks / Awkward, low. OSC Module Setup at 980x640:** the Output tab's Targets box and the Server tab's last check box are cut off at the bottom, the claims panel above wastes 200 px on the stick text (known AU-58 for the text), and the Discovery tab has two check boxes with no explanation (`ms_osc_Discovery.png`, `ms_osc_Output.png`). Certainty: high.

**GC-MODULES-14. Looks, low. The Appearance panel is open the first time** on the Xbox Output View, vJoy Output View and Device Bindings, covering a third of the page and cutting the pad list (`xov2.png`, `dbl2.png`). Certainty: medium (could be a remembered state of this copy; the copy is fresh).

**GC-MODULES-15. Looks, low. Empty Xbox Output View:** a dangling divider in the page bar and a full-height scroll bar with nothing to scroll (`xov_missing.png`). Same scroll bar track in an empty Calibration (`cal_none.png`).

**GC-MODULES-16. Awkward, low. Compact view takes the Output View button off vJoy and Xbox cards** (only double-click or the menu are left); the OSC, Logical, vJoy and Xbox cards share one joystick icon (`compact_single.png`). Certainty: medium for the icon (S73 says it follows the Device Library rows; not compared).

**GC-MODULES-17. Wording, low.** Layout "Stacked" (two lists) clashes with "Stack Selected Cards"; "INPUT MODULES" / "OUTPUT MODULES" in capitals; the "Layout" label is smaller and greyer than Compact view and Show disconnected (`lay_side.png`); the thick side-by-side divider touches "OUTPUT MODULES"; tooltip "Home screen" for the Home button.

**GC-MODULES-18. Awkward, low. Delete Device's two dialogs flip the button order** ("Cancel | Continue", then "Delete Device | Cancel"). Texts and the three steps are fine (S90). Shots `del1.png`, `del2.png`.

**GC-MODULES-19. Awkward, low. Stale status-bar text:** "The module file was not written." stays after a failed save for the rest of the session; "Saved the module file to E:\...\module.json" shows a long path (`home_twin.png`, `sf1.png`).

**GC-MODULES-20. Bug, low. One Xbox pad-count change (1 to 3) wrote five History lines:** "Xbox pads: 3" plus "Created the module file of Xbox 360 2" and "...3", each twice (`history/modules.jsonl`). S142/S69 say one entry. Certainty: medium (read from the history file, not the History window).

**GC-MODULES-21. Awkward, low. Card menus:** all sections start collapsed after every start (Module Setup needs two clicks); Stack / Hide Selected / Reset Size of Selected are missing (not greyed) with no selection; Hide Card and Unhide are not Undo steps although Hide Selected Cards is (spec S136 says so; the difference is surprising); hidden cards leave no sign on Home (only the empty-space menu lists them).

**GC-MODULES-22. Could not prove.** (a) Xbox Setup always showed "ViGEmBus driver found" whatever `test.set_driver` set, and **Test ViGEmBus** shows no result (test mode may not feed this window; `native/crates/ui/src/xbox_device_window.rs:340`). (b) Return on a clicked Home card did nothing in two tries (S79; double-click works); `window.key` may not reach the card's key handler.

**GC-MODULES-23. Looks, low.** The "Not connected" badge on a card is about 10 px; "Not saved" in Calibration is 11 px; Output View bar values "+0.26" are about 9 px (`unplugged_on.png`, `cal_ext.png`, `ov_run.png`).

## Coverage (S numbers)

| S | Result | Evidence |
|---|---|---|
| S1-S4, S6 | PASS (folder by id, fallback by name) but see -2 | twin and re-plug runs, device.json ids |
| S5 | PASS | second stick "Test Stick (2)" kept |
| S7-S9 | NOT REACHED | needs a vJoy with another id |
| S10 | PASS | vJoy and Xbox are on the output side of Home |
| S11, S12 | NOT REACHED | file edits outside; S127 said to be ignored |
| S13 | PASS | unclaimed axis 1 sent nothing during Run |
| S14 | PASS | stick with no module / damaged: "inputs blocked" |
| S15, S16, S17 | NOT TESTABLE | no OSC/Logical event injection here; vJoy read-back not tried |
| S18 | NOT REACHED | plug during Run not done |
| S19-S21 | NOT REACHED | |
| S22 | PASS | card red, test: damaged file blocked |
| S23-S25, S27 | S23 / S24 PASS (all ticked when never saved); S25 NOT REACHED; S27 NOT TESTABLE | `ms_kbd.png` |
| S26 | NOT TESTABLE | |
| S28 | PASS | only claimed outputs sent (axis 2, button 5 after claim) |
| S29 | PASS | each blocked output logged once per Run |
| S30 | PARTIAL | red card line seen; Map to vJoy ⚠ in the editor not in my area |
| S31, S33 | NOT REACHED | |
| S32 | PASS | Xbox card has no module / claims |
| S34, S35 | NOT TESTABLE | |
| S36 | PASS | claim saved during Run took effect at once (0.26 on axis 2) |
| S37 | PASS | card menu and Tools menus |
| S38, S38a | NOT REACHED | |
| S39 | PASS | Xbox Setup... instead of Module Setup |
| S40 | PARTIAL | the unsaved-changes prompt appeared when opening another device |
| S41 | PASS | press ticks, lights and scrolls (axis, hat) |
| S42, S124 | NOT REACHED | |
| S43 | PASS | Undo/Redo through ticks, names, presses |
| S44, S45 | PASS | saved file, id in device.json |
| S46 | PASS | "Plug in Test Stick to change its setup. Nothing was saved." (-10 for the screen) |
| S47 | PASS | "Save Module and Profile" with a profile file; one dialog |
| S48 | NOT REACHED | |
| S49 | PASS | Cancel with unsaved ticks asks (Cancel / Discard / Save) |
| S50 | PASS | Esc and Return did nothing |
| S51 | NOT REACHED | History button not opened |
| S52 | PASS | Add / Change / Remove Image visible; saved image shown on the card; Cancel path not done |
| S137 | PARTIAL / FAIL | Module Setup yes; card menu missing for no-module Keyboard/OSC (-3) |
| S53 | PARTIAL | stick text for OSC is gap AU-58 (known) |
| S53a-S53d | OPENING ONLY | four tabs open, see -13 |
| S53c | NOT REACHED | |
| S123, S125 | NOT REACHED | |
| S54 | PASS | "(not saved yet)" after Delete File |
| S55-S57 | PASS (S57 refusals NOT REACHED) | import copied, kept file |
| S58 | PASS | previous file in the device's imported folder |
| S59 | PASS but see -4 | Undo "put the previous file back" |
| S60, S61 | NOT REACHED | |
| S135 | NOT REACHED | |
| S62 | PASS | confirm text, autosave in Device Library |
| S63 | NOT REACHED | |
| S64 | PARTIAL | right sentence, but see -5 |
| S65, S66 | PASS | red card text, Start Fresh asks and keeps `module.json.bad-...` |
| S67 | PASS | Home stayed usable with a damaged file |
| S68 | NOT REACHED | |
| S69 | PASS for deletes and Start Fresh; Xbox count see -20 | modules.jsonl |
| S70, S71 | PASS | Keyboard, OSC, Logical always shown |
| S72 | PASS | "No module" |
| S73, S73a | PASS | photo, claimed counts, Driven by, last; compact thumbnail; count line only on stick/vJoy/Xbox |
| S74 | PASS | "last: Axis 2" |
| S75, S75a | PASS | Driven by followed the profile load |
| S76, S77 | NOT REACHED / see -2 | |
| S78, S78a | PASS | claimed counts; red outline "⚠ 5 binding outputs not found" during Run |
| S79 | PARTIAL | double-click yes; Enter not proven (-22) |
| S80 | PASS | right-click keeps the selection |
| S81, S138 | PASS | drag reorders, order kept after restart |
| S82 | PASS | Hide Card, Hidden Cards, Unhide All Cards |
| S83 | PASS | corner drag, minimum 220 wide, Reset All Card Sizes; 1080 limit NOT REACHED |
| S84 | PASS | stack, raise, Unstack menu items |
| S85 | PASS | reset |
| S86 | PASS | Compact, Show disconnected, Layout kept across restart |
| S87 | NOT REACHED | |
| S136 | PASS | Ctrl+Z steps; menu pair; Show disconnected is a step |
| S88 | PARTIAL | menus match for stick, Keyboard, OSC, vJoy, Xbox, Logical, unplugged (greyed with a tooltip), damaged; see -3 |
| S89 | NOT REACHED | |
| S90, S90a, S90b | PASS | three steps, red confirm, result |
| S91, S92 | PASS | autosave in `device library`, folder removed |
| S93, S94a, S95, S97 | NOT REACHED | |
| S96, S149 | PASS | greyed "Not connected", place kept, hides with the box |
| S98 | NOT REACHED | |
| S99, S108 | PASS | calibration saved to the module; Run use not checked |
| S100 | PASS | "No connected input module." |
| S101 | NOT REACHED | |
| S102 | PASS | Extrema and Center capture from first value |
| S103 | NOT REACHED | spin boxes stop at their neighbour (cannot reach the case) |
| S104-S106, S109-S114 | S105 / S106 PASS (Save per axis, Undo, redo); S107 PASS; others NOT REACHED | `cal_ask.png` |
| S115, S116, S118 | PASS | vJoy Output View shows claimed controls live; header Driven by |
| S117 | NOT REACHED | Appearance saving not tried |
| S118a | PASS for the header, FAIL for the sections (-1) | |
| S139, S140 | PARTIAL | sections, chips, list, Show only bound controls seen; red driver line not seen (-22) |
| S119, S120, S121, S122, S126 | NOT REACHED | other areas |
| S128-S130, S132, S133 | PARTIAL | folders with `device.json`; see -2 |
| S131 | NOT REACHED | rename is in the Device Library |
| S141, S143 | PASS | Xbox Setup opens, count 1-4, Cancel leaves 1, one Xbox card |
| S142 | PASS (modules made) with -20 | `Xbox 360 2`, `Xbox 360 3` folders |
| S144, S145 | NOT REACHED | needs a pad 2 binding |
| S146, S147, S148 | PASS | selection box, Hide Selected / Reset Size of Selected present; click empty clears |

## Already known (not gripes)

- OSC Module Setup shows the stick empty-state text and instructions: AU-58 (spec gap, `qml/DialogConfigureModule.qml:587-589`).
- vJoy card shows all device counts until the vJoy has a module: S78 / Q8 note in section 8.
- Card resize limits in raw pixels at UI scale: gap 48 (not checked).
- "Driven by: [name]", vJoy names, OSC rows: settled.

## What works especially well

- Pressing a stick control claims it, lights its row and scrolls to it; Undo/Redo and the unsaved prompt are solid.
- Claims saved during a Run apply at once, with a clear note and a "Save Module and Profile" button.
- Delete Device, Start Fresh and Delete File keep an autosave or the old file and say so; nothing was lost in any test.
- Home keeps card order, size, layout and Compact / Show disconnected across restarts; unplugged cards are greyed with a reason on each disabled menu item.
- The Home red outline and "binding outputs not found" line found the unsendable bindings at once.
