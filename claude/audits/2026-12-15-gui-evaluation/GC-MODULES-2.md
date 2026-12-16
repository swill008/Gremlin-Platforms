# GC-MODULES-2: leftovers of page 03 (Modules) and page 09 (OSC), program 2.0.2

Start 08:31, end about 09:03 (test copy GC-MODULES-2, off-screen, own home). Scripts moved to `E:\GuiCheck\GC-MODULES-2\py` at the coordinator's request. They always lived in my own folder (only `drv.py` is imported from `E:\GuiCheck`, unchanged), so no result was re-run.
Counts (statements): PASS 36, FAIL 8, NOT TESTABLE 17, NOT REACHED 6. Screens: `E:\GuiCheck\GC-MODULES-2\shots\`.

## The two unproven gripes

**GC-MODULES twin gripe ("Test Stick (3)" reads another stick's folder): PROVEN, and not only test ids.**
Repeat: sticks 03 and 04 both named "Test Stick", old folders "Test Stick" (id 01) and "Test Stick (2)" (id 02) exist. Save 03's Module Setup: its folder becomes "Test Stick (3)" (the free names are taken) while 03 is shown as "Test Stick". Stick 04 is shown as "Test Stick (3)". Its card then reads "1 button 1 axis" (03's claims) and its Module Setup shows 03's ticks; Calibration opened from 04's card lists 03's 3 axes. Ids are all different; only the shared device name and the number clash matter, so a real HID twin with a new id hits it. Cause (read, branch not proven): `find_device_dir` falls back by name to the folder called "Test Stick (3)" (`native/crates/core/src/modules.rs:1288-1308`), and `may_use` (`:1216-1224`) allows it whenever one side is "name:"-keyed; the id filter `guid_filter` (`:850-872`) turns a twin's id stale when the name given is not the driver name. Reproduced twice.

**GC-OSC-2 (OSC input added since the last Run not matched while stopped): TRUE in the normal program.** The receiver's rows reload only at construction (`native/crates/app/src/osc_host.rs:606`) and at Run start (`test_mode.rs:1784`, the engine the program uses). The code that would reload them on the OSC-file notices, `OscListenPart` (`screen_ports.rs:268-296`), is constructed only in its test (`screen_ports/tests.rs:281`); `library_wiring.rs:431` `reload_internal` is empty. Same root gives my new FAIL below (import of an OSC pack not shown).

## Gripes, worst first

**GC-MODULES-2-1. Bug, medium. Twin card reads another twin's file** (above). Fix: look the folder up by id only; never take a folder whose id belongs to another device.

**GC-MODULES-2-2. Bug, medium. Device Pack Import of an OSC pack does not reach the OSC page.** Export OSC (pack holds the 16 inputs), Clear OSC inputs, Save Profile, Import Device onto OSC, Replace. The file on disk gets the inputs, the OSC page keeps showing none (also after Run and Stop and reopening the page); they appear only after a restart. A later edit and Save Profile would write the empty list over them (not tried). Also on the first try, with the import window at its small default size and the sections not opened, the file got no inputs; after enlarging the window and opening the sections it did (once each, not proven which cause). Spec 08 S72a/S47.

**GC-MODULES-2-3. Bug, medium. Browse for File imports over unsaved ticks without asking** (S61). The question exists only for the "Import from" box (`qml/DialogConfigureModule.qml:711-719`); Browse for File goes straight to `importModuleFile` (`:793-797`). Test: tick a control, Browse for File, import: done, ticks replaced.

**GC-MODULES-2-4. Bug, low-medium. Bulk capture ignores the window's mode.** Add window set to Axis, Bulk capture on, Listen, send `/by1/a` 0.5, `/by1/b` 0.25, `/by1/c` 0.9: three Button inputs were made (twice). A single capture in Axis mode correctly makes an Axis. Spec S19 "each with the window's settings". Start at `native/crates/core/src/osc_bulk.rs:83-100`.

**GC-MODULES-2-5. Bug, low. A failed Delete File leaves a History line.** File held open by another program: the card says it could not delete (good), the file stays, but "Autosave: module file deleted" is in History and the Device Library shows "2 saved setups" for the device (S63).

**GC-MODULES-2-6. Bug, low-medium. Unplugged twin loses its card.** Folder "Test Stick (3)" (id 03, its device.json name still "Test Stick") has no Not connected card while a stick named "Test Stick" is plugged in; the same with the first twin earlier. S96 says every device with a folder has a greyed card.

**GC-MODULES-2-7. Awkward, low. Auto Mapping Tool:** after Rename in the Device Library it still lists the old name (the module file's "device" field is not renamed); rows with the same shown name are merged into one (`native/crates/ui/src/backends/auto_mapping.rs:95-102`), which hides one of two twin folders.

**GC-MODULES-2-8. Wording, low.** TouchOSC import result "Added 4, skipped 0 / label (LABEL): not an input, skipped" contradicts itself. Pack export says "File size: about 1.2 KB" and writes 884 bytes. Companion check keeps the old line "There is no Companion target" after Add Companion until Check is pressed again. "Saved to the profile." also covers the OSC file. Bulk capture shows "Parameters: 0.20000000298023224".

**GC-MODULES-2-9. Could not prove / observation.** (a) A name typed in a Module Setup row and followed by Return was not saved; Tab or clicking another field saved it (window.key may not reach the field the way a real key does). (b) A file marked target/output on a stick: card and Module Setup show its claims, Run sends nothing, Calibration omits it (S11/S19/S20 hold at Run, screens disagree; only by hand edit). (c) "Sensitivity..." is missing from the card menu of sticks with No module (S88 says every input module card with an axis). (d) Multi-select needs Ctrl/Shift click, which the test API cannot press.

## Coverage

| S | Result | Evidence |
|---|---|---|
| 03 S1-S6 | see GC-MODULES; S4 PASS, S2 PASS for stale id | stale-id folder not used; folder without id used by name; twin FAIL (-1) |
| S7 | PASS | folder renamed "vJoy 2": vJoy 1 shows no module |
| S8 | NOT REACHED | needs a twin export; pack of OSC/other worked |
| S9 | PASS | stale id folder "Stale Stick" ignored for the stick |
| S11 | PASS | target/output marked stick sends nothing; source passes; Marked cards stay input cards |
| S12 | PASS | outside edit of vJoy file read after the (test) clock passed 1 s (clock only moves with step_clock) |
| S18 | PASS | stick plugged in during Run gets its folder claims |
| S19 | PASS | "Old Output" (dest, bound to Test Stick) does not block it; output-marked stick gets no claim |
| S20 | PASS with 9(b) | Run, Setup, Calibration agree for normal files; twin FAIL |
| S21, S31, S33 | NOT REACHED / NOT TESTABLE | S21 not run; S31 and S33 need a driver-open counter the test API lacks |
| S38 | PASS | Output setup from a stick card opens vJoy 1; Input setup from vJoy card opens a stick |
| S38a | NOT TESTABLE | vJoy cannot be unplugged in test mode |
| S42 | PASS | name on unclaimed row not saved, claimed saved |
| S48 | NOT TESTABLE | no way to make the read-back differ |
| S51 | PASS | History button shows only that twin's saves |
| S60 | PASS | damaged import: "That file could not be read." in red |
| S61 | FAIL | -3 |
| S63 | FAIL | -5 |
| S68 | PASS | read-only file: save refused, old file whole, no temp file, no History line |
| S76 | NOT TESTABLE | no read counter; test clock |
| S77 | FAIL | -1 |
| S87 | PASS | card size kept after its file was deleted; hide kept by name |
| S89 | FAIL | -1 (Calibration of twin opens other twin) |
| S93 | NOT TESTABLE | output cards have no Delete Device (S88/Q18 wins) |
| S94a, S95, S97, S98 | PASS | one "Deleted Plain Stick" entry; profile left unsaved with the Save note; its Module Setup closed; Library lists it with saved setups |
| S96 | FAIL | -6 |
| S101 | NOT TESTABLE | card item disabled for an unplugged stick with tooltip; "shown when it connects" not reachable |
| S103 | NOT TESTABLE | boxes clamp to neighbours; file route needs the curve format |
| S117 | PASS | Save Appearance writes `view` to the vJoy file; leaving asks Cancel/Discard/Save; Reset and Copy buttons present, not run |
| S119 | PASS (with -7) | lists inputs with claims + vJoy |
| S120 | PASS | "Also claim" added claims 4-6, axis 3, hat 1; damaged vJoy file is simply not listed, untouched |
| S121 | PASS | Device Bindings names friendly names (Rudder, Alpha, Beta) |
| S122 | PASS | vJoy Viewer: "vJoy 1 Z (not claimed)" |
| S123, S125 | NOT TESTABLE | need held unsaved layouts / a real key press |
| S124 | PASS | name changed outside meanwhile is kept, only the changed name written |
| S126 | PASS | vJoy card updated at once after the Auto Mapping Tool wrote claims |
| S127 | PASS | card kept old counts after an outside edit |
| S131 | PASS | rename renames folder; locked folder refused with reason, nothing changed |
| S144 | PASS | question lists "Test Stick · Button 1 -> Xbox 360 2 · A (Default)"; Yes keeps bindings, card shows the warning |
| S145 | PASS | pad 2 binding sends nothing, log "Not sent: Xbox 360 2 is off in Xbox Setup" |
| 09 S14 | PASS | same address selects the existing input |
| S19 / S20 (OSC) | S19 FAIL (-4, per-address and 0.3 s dedupe PASS), S20 PASS (untick stops) |
| S93 (OSC) | NOT TESTABLE | test mode keeps the loopback socket open, a message sent while folded still showed |
| S122 (OSC Companion) | PASS | Copy for Companion text with address, port, UDP, press/release |
| S119/S120/S144 (OSC) | PASS | Add Companion says added / ready; Custom variable row `/custom-variable/gremlin_mode/value`, text, mode; check lines |
| S135 Order By Address | PASS | sorted inside the type groups (buttons then axes) |
| S146 | NOT TESTABLE | no Ctrl/Shift click in the API |
| S159, S163 | NOT REACHED | condition and script editors not driven |
| S162 | PASS (with -8) | fader, XY (two axes), button added; label skipped |
| 08 S72a | FAIL | -2 (pack carries the inputs: PASS) |
| GC-OSC-2 | TRUE | see above |

## Already known
To-do 196 test clock; GC-MODULES-19 stale status-bar text (seen again).

## What works especially well
Delete Device: three clear steps, one History entry, save-the-profile note. Xbox pad-count question names every affected binding. Rename refuses a locked folder with the reason. Module save is atomic.
