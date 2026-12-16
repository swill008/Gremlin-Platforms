# GC-DEVICES: devices, hot plug, naming, HidHide, viewers (page 02)

Start 08:13, end 08:24 (off-screen test copy, own user folder E:\GuiCheck\GC-DEVICES). Screenshots: E:\GuiCheck\GC-DEVICES\shots\.
Counts (by statement group, see coverage table): PASS 22, FAIL 2 (S68/S111 Add Program, S151 blank-named device), NOT TESTABLE 40+ (reasons below), NOT REACHED 6.

## Gripes, worst first

**GC-DEVICES-1** Bug, medium. Home card, Device Bindings page. A device whose driver name is blank (test.plug name "   ") has a card and a page with NO title at all. Device Information shows its id as the name (the S151 last step), Home card and Device Bindings title show nothing. Steps: test.plug name "   " (3 spaces); open Home (card with empty title, shots/home0.png) and Device Bindings, click Next input module until the title is empty (shots/db3.png). Also, after unplugging the selected stick the page moves to this device (first physical by id) and shows the empty title (shots/db4.png). Expected: S151, one rule, id only as the last step, "no screen keeps a fallback of its own". Reproduced 3 times. Real drivers with blank names are rare, so the severity is medium at most. Fix: make Home card title and Bindings title read the same rule answer as Device Information.

**GC-DEVICES-2** Bug, medium. HidHide window, Programs. With "Gremlin-Platforms controls HidHide" OFF the amber note says the settings "can't be changed", HidHide Enabled and Allow/Block list are disabled, and "Add Input Tester to the list" is disabled, but **Add Program** and every row's **Remove** still work (OtherGame.exe was added with control off, shots/hh8.png). Spec S68 (settings can't be changed until control is on) and S111 ("Add Input Tester ... same way as Add Program (so it needs control on)"). Code: qml/DialogHardwareHide.qml:591 `enabled: _hh.installed` (Add Program) vs the tester button, and :701 Remove has no enabled rule. Reproduced twice. Fix: enable Add Program and Remove only while control is on, or change the note and spec to say the list is saved but not applied.

**GC-DEVICES-3** Awkward, medium. HidHide window at its default size 720x640: the Programs list (rows, Remove buttons) starts at y=679, below the window bottom (hh3 state; read details: "Gremlin Input Tester" row y=679). The whole page scrolls only (Flickable AsNeeded, qml/DialogHardwareHide.qml:117-126), the scroll bar is not visible, and the Devices list above takes the space. A user adding a program sees nothing happen. Could not prove the wheel scroll works (no wheel call in the API); minimum height is 480. Fix: show a scroll bar always, or give Programs a fixed share, or open taller.

**GC-DEVICES-4** Looks, low-medium. Device Information at its default and minimum size (1000x300): the Device ID column is cut off ("7E570001-0001-7E57-7E57-0000000..."), a horizontal scroll bar sits over the last visible row, and no vertical scroll bar is shown with many devices (shots/di0.png, di4.png). The code comment says the cut-off was fixed with sideways scrolling, but the default width (1000) is smaller than the content (1060, qml/DialogDeviceInformation.qml:31,53). Fix: default/minimum width 1080+ or shrink the Name column.

**GC-DEVICES-5** Wording/Looks, medium-low. Axis names differ between screens for the same axis. Test Stick axis 6: Device Bindings row "Z Rotation"; Input Module Setup "Axis 6"; vJoy Viewer "Axes over time" legend "Axis 1 ... Axis 8" while its bars say "X", "Y" (shots/ms0.png, vv6.png). S150 says every axis name comes from one table. Module Setup shows numbers only; could not prove it is intended (Input names = "Numerical and Label" in Options). Fix: use the table everywhere or say why not.

**GC-DEVICES-6** Missing, low-medium. A Run that a device change stops (Device change behavior = Stop) shows only "Status: Stopped"; no notice, no log line at the default level, no reason (reproduced twice, shots/stopmode.png; system.log empty of it). The user does not learn that plugging in a stick stopped the profile. Fix: one status line or notice "Stopped: a controller was plugged in".

**GC-DEVICES-7** Awkward, low. Device Bindings has no device picker: only < > arrows with the tooltip "Next input module" cycle through all devices in an order that is not alphabetical (Test Stick, Keyboard, OSC, then the rest). With 36 devices it took 14-40 clicks to reach one. Home cards are the other way in. Also the tooltip says "input module" where the page says Device Bindings and devices. Fix: make the title a drop-down list of devices.

**GC-DEVICES-8** Missing, low. vJoy Viewer: after the stick is unplugged its card still shows "Test Stick ● Running" with a bright green border and the live bars at the last value; nothing says it is not connected (shots/vv4.png). ("Running" is the wiring being active, qml/InputViewerCard.qml:122.) Expected by comparison: Home says "Not connected". Fix: dim the card and say "Not connected".

**GC-DEVICES-9** Looks, low. vJoy Viewer: "vJoy 1 Z" / "vJoy 1 Y" labels are small mid-blue (#3e65ff) on black, contrast about 3:1; button chips "1 | 5", "2 | —" have no legend for hardware | vJoy and for the dash (shots/vv2.png, vv3.png). Empty state is one plain grey line in the top-left corner without a heading or button: "No input module sends to a vJoy output yet. Save an input module and add Map to vJoy actions in Device Bindings." ("Save an input module" is jargon; shots/vv0.png).

**GC-DEVICES-10** Awkward, low. Disabled "Reset Devices…" (HidHide, Devices header) has no tooltip or text saying why (it needs a plugged-in USB game controller, S124); tooltip property is empty. Also Device Information long names are elided ("...nie…") with no tooltip, and "Bulk Stick 1, 10, 11, 12 ..." sort as text, not by number (S1 says "sorted by name", so low).

**GC-DEVICES-11** Looks, low, could not prove. Device Information/Home: Japanese name "ジョイスティック 日本語 コントローラー" draws some glyphs as empty boxes (コントローラー partly). Probably the off-screen font set (QT_QPA_FONTDIR); not proven on a real PC. Same screen: id-named device shows lower-case id in Name but upper-case in Device ID.

**GC-DEVICES-12** Awkward, low, could not prove. Esc does not close Device Information, vJoy Viewer or HidHide (API key press; may not reach a shortcut). Logical Device add-inputs spin boxes have 8 px arrows (shots/lg4.png); "No hardware writer" filter wording is unclear. Logical Device empty state offers only "Right-click here" (no button) unlike the Keyboard page's Add Key....

## Coverage (page 02 section 8)

| S | Result | Evidence |
|---|---|---|
| S1 | PASS (minor, gripe 10) | devices list: physical sorted by name, vJoy last |
| S2, S9 (Xbox pad marks), S20-S23 | NOT TESTABLE | test rig cannot add Xbox pads, vJoy devices or left-out vJoy; Device Info lists vJoy Device 1 |
| S3 | PASS | Home: card per stick, vJoy 1, Xbox, built-ins |
| S4, S5, S6, S7, S36 | NOT TESTABLE | scan failure and 10 s lock cannot be made in test mode |
| S8 | NOT REACHED | no list-unchanged probe |
| S9 | PASS (columns, "Device ID"); Xbox/left-out marks not testable | shots/di2.png; gripe 4 |
| S10 | NOT REACHED | Input names option not varied |
| S11-S18 | PASS | twins (2),(3), plain name, (2) alone stays (2), same names after restart (configuration.json twin-device-names); same-id replug not possible in rig |
| S19, S24 | NOT TESTABLE | needs real vJoy |
| S25-S27 | PASS | 25 sticks in 2 s gave one settled list; no flapping |
| S28 | PASS | unplug with button held: vJoy button released, axis read centred (vjoy axis 3 0.7 to 0) |
| S29 | NOT TESTABLE | rig gives a new id on every replug |
| S30 | PASS | Save refused, "Plug in Test Stick to change its setup. Nothing was saved.", work kept (shots/ms2.png) |
| S31 | NOT REACHED | |
| S32 | PASS (gripe 6) | Stop stops, Ignore keeps running, Reload keeps running |
| S33 | PASS with FAIL on title | page moved to first physical device; its title was empty (gripe 1) |
| S34 | NOT TESTABLE | no HID device list in test mode |
| S35 | NOT TESTABLE | Auto Mapping Tool is another agent |
| S37-S39 | NOT REACHED | calibration and Info line not driven |
| S40, S43, S44 | NOT TESTABLE by screen | internal; Module Setup "press a control" claimed Button 3 (PASS for that path) |
| S41, S41a | NOT REACHED | |
| S42 | PASS | axis 0.6 sent before Run; Run start sent 0.6 to vJoy axis 3 |
| S45-S53 | NOT TESTABLE | keyboard and mouse hooks are off in test mode |
| S54-S60 | other agents | |
| S61-S65 | NOT TESTABLE | Listen needs keyboard hook or a Listen button reachable by API (Module Setup press-a-control passed) |
| S66-S71 | PASS for the screen | all off on a new install (S72 PASS), control gate OK except Add Program (FAIL, gripe 2); real HidHide changes NOT TESTABLE (off-screen never changes HidHide, S80) |
| S67 | NOT TESTABLE | set_driver hidhide=missing changes the Drivers window ("not installed") but not the HidHide window ("driver found"): rig gap (ui/src/backends/hidhide.rs:496 does not read test_drivers) |
| S73-S76, S81-S82 | NOT TESTABLE | no HID devices in test mode ("No HID devices reported.") |
| S72, S74 empty state, S77 | PASS / NOT TESTABLE | Test HidHide gives no feedback in test mode |
| S78 | NOT REACHED | |
| S79, S83 | NOT REACHED | |
| S84-S90a | other agent (Options auto-load) | |
| S91-S93, S138-S142 | NOT TESTABLE | hooks, dill load, exit are not visible |
| S94 | PASS | "Device ID" shown |
| S95-S98, S112-S114, S118 | NOT TESTABLE | need real HidHide and a running tester |
| S99-S109, S115-S123, S134-S136, S146-S149 | NOT TESTABLE | Input Tester is a separate exe; test mode never starts it and the brief forbids starting programs outside start.sh. tools.inputTester only wrote tester\expected.json (checked: hidhide, hidhide_changed_at, sticks, no console window) |
| S105, S106 | PASS (file content) | expected.json lists each stick with instance_ids, expect; hidhide mode/cloak right |
| S110 | PASS in test mode | writes expected.json, starts nothing |
| S111 | FAIL (gripe 2) / PASS | Add Input Tester disabled until control on; Last Status "never run" shown on its own line |
| S124-S133, S137, S144, S145 | NOT TESTABLE | button disabled without a USB game device; Reset Devices window exists but cannot be opened (static text read: warning and footer wording fine) |
| S143 | NOT TESTABLE | rig cannot change a layout |
| S150 | FAIL (gripe 5) | Axis N vs table names |
| S151 | FAIL (gripe 1) | twin, long, non-English, vJoy Device 1 correct everywhere checked; blank name not |

Other screens checked: Logical Device page (add inputs, Undo/Redo work; adds up to 99 per click; 10 axes allowed), Device Information (live follows plug/unplug), unplug while Device Bindings, vJoy Viewer, Module Setup, HidHide shown. UI scale 150 % could not be applied by the API (option set 150 stored but windows unchanged) so NOT REACHED. Smallest size: vJoy Viewer min 800x500 fine; Device Information min width 1000 (gripe 4); HidHide 720x640 (gripe 3).

## Already known
None of the todo items seen again. vJoy 1 naming, "Driven by: [nothing]" left out as settled.

## Works well
Twin naming is stable across restarts; hot plug bursts settle cleanly; unplug during Run centres axes and releases buttons; Save refusal and Unsaved Changes dialogs are clear; Remove Program confirm text adapts to Block/Allow mode; Logical Device Undo/Redo and a visible "Last change" line.
