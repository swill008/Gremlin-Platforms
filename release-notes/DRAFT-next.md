DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

**This version stops several ways of losing unsaved work, makes a running profile let go of its outputs when it should, and opens the device map of a large controller without freezing.** It also starts with Windows again, and adds Response Times to Trace. These are the first changes from a full check of 2.0.2.

### ✨ New Features

- **Response Times in Trace**: Trace has a new Response Times row that times each step of opening maps, windows, pages and profiles, starting a profile and finding devices. While it is traced, trace.log also records where the program was stuck when it stopped responding. Nothing is measured unless Tracing is on and one of its four parts is ticked.
- **Device Image, Background Image and Map Image**: the three kinds of image now have their own names. Add, change or remove a card's **Device Image**; add a **Background Image** behind the chips; and import, paste or reset a **Map Image** on the map.
- **Reset Name**: right-click a device you renamed in the Device Library and choose Reset Name to take your name off it. Its folder and the Library go back to the device's own name, and Edit › Undo puts your name back.
- **Less Work While Hidden**: while a window is minimized or in the tray, its live bars and presses are no longer updated, so the program uses less of the processor. Your outputs keep running, and the window is right at once when you open it again.
- **Choose a Device by Name**: on Device Bindings, click the device's name to open a list of the devices and pick one. The arrows still step to the previous or next device.
- **Mode in the Action Pane Title**: the title of the action pane now says which mode it belongs to, in small grey letters, such as "in Default mode".
- **Tick All and Clear All**: Module Setup now has Tick All and Clear All at the bottom right, and each is one Undo step.
- **Cancel While Recording a Key**: recording a key or button now has a Cancel button, and the box says "Press a key or button. Hold Esc to stop."
- **Messages in the Status Bar**: the Device Mapping Editor now shows its messages in the status bar at the bottom right, red for a failure, until your next action or device. A failed export shows in the Print & Export window.
- **Search Box Tags**: every search box now has a Tag tick. With it on, Enter turns your text into a tag, a second Enter opens the result, and a tag matches exactly. The ×, a double-click or Esc clears everything.
- **Paused Tag**: the status bar now shows a yellow Paused tag beside Running while the profile is paused.
- **Undo in Manage Modes**: adding, renaming, changing Inherits from and deleting a mode can now be undone and redone, one step each, also with Ctrl+Z and Ctrl+Y.
- **Calibration Labels**: the bars are named Raw and Calibrated, the boxes Lowest, Center from, Center to and Highest, and each axis's buttons have tooltips.
- **Reasons for Greyed Controls**: rest the pointer on a greyed control, such as in Options during a Run, Manage Modes, Reset Devices, Test now, Library Export or Undo, and a tooltip says why it can't be used.

### 🔧 Improvements

- **Shared vJoy Buttons**: when two inputs press the same vJoy button through Map to vJoy, the button now stays pressed until both let go.
- **Shared Logical Device Buttons**: when two inputs press the same Logical Device button, it now stays pressed until both let go. The same goes for everything it drives, such as a vJoy button, a key or a macro.
- **OSC Inputs Work at Once**: a new or changed OSC input now shows life and works in a running profile before you save.
- **Add OSC Window**: the window now stays open with what you typed, and says what is wrong, when an address is refused or already used.
- **Import Ignored**: importing a file that would change nothing now says Import Ignored, and your earlier Restore Import is kept.
- **Same-Named Controllers**: a new controller now takes over a saved device folder by name only when its buttons, axes and hats match and the folder's own controller isn't plugged in.
- **Stopped Profiles Say Why**: when a profile stops because a controller was unplugged, a notice now names the controller.
- **Red Error Icons**: the red icon in an action now disappears as soon as the field is fixed.
- **Esc Closes More Windows**: Esc now closes Device Information, HidHide and the Device Library.
- **Window Place Is Remembered**: a window's size and place are saved half a second after you move or resize it, so Exit and restarts keep them.
- **Home Follows Options**: Compact view, Show disconnected and Show devices without a module, changed in Options, now reach the open Home page at once.
- **HidHide Buttons**: Add Program and Remove keep working with the switch off, and the yellow sentence is shorter.
- **One Driver Version**: HidHide, Xbox Setup and Drivers now show the same driver version, the installer's number.
- **vJoy Viewer Shows Connected Devices**: only connected devices have a card. A card goes when its device is unplugged and returns in its old place, and with none the viewer says "No connected device sends to vJoy." The bars start at the stick's real position, and cards with long names keep their blue bars clear of the names.
- **Debug Frame and Run Log**: the red debug frame now follows Diagnostic logs at once, and "Profile started / stopped" is in the log at the default level.
- **Xbox Output View and Keyboard Card**: the Xbox Output View follows a newly loaded profile, and the Keyboard card offers Add Device Image without a module.
- **Merge Axis and Dual Axis Deadzone**: the buttons beside the two axes now say "Use This Axis", because they take the axis whose actions you are editing.
- **Map Stays Still in Background Mode**: the Chips panel no longer folds when you edit the background, so the map keeps its place and size.
- **Unnamed Devices and Mode Lists**: a device with no name shows as "Unnamed device", and mode lists sort without regard to capitals.
- **Options Cleaned Up**: the internal device map folder setting is hidden, a new History folder's row says it takes effect on the next start, and the OSC page of Options is gone because OSC Setup opens its Module Setup.
- **HidHide and Device Information Open Wider**: HidHide opens high enough to show Programs and its list, and Device Information opens wide enough for the whole Device ID and full names, with a dash for a Joystick ID that doesn't exist.
- **Longer Names on Home Cards**: Home cards now cut a name only when it really doesn't fit.
- **Fewer Saved Boxes**: a save that works no longer opens a Saved box that needs OK; the status bar says it. A failed save still opens its box.
- **Auto-load Entry**: the entry now has one line labeled Program and one labeled Profile.
- **Repair Message and Command Palette**: a repaired damaged profile now says what was repaired when it opens, and the Command Palette opens the Options page its words belong to.
- **Error Box Fits Its Text**: the error box is as tall as its text and scrolls when the text is long, and the load notices use the same box.
- **Scrolling and Room**: the details and right panes, the Properties panel, import and copy reports and the Options window now scroll or grow when their buttons don't fit, and the Find box, Search and the Live Log Reader can't be made smaller than their contents.
- **Device Mapping Editor Menus**: the View menu shows every key, menu items that can't be used turn grey instead of vanishing, and every item works out whether it applies each time its menu opens.
- **Where Windows Open**: the Device Mapping Editor and the Device Library open on the device used last, and from a Home card on that card's device.
- **Dropped Chips**: where a chip covers its own hotspot, the chip takes the drag and the right-click.
- **Device Library Details**: the open Device Library follows a delete at once, the copy preview shows what a plugged-in stick has, an unreadable profile is named and left unchanged, Undo and Redo sit side by side, and profiles copied in while the program runs are found.
- **Background Mode and Print Area**: the map stays still at its zoom when Background mode opens, Show Print Area goes back to how it was when Print & Export closes, and a file that isn't an image is refused with a message.
- **Missing vJoy Driver Named**: a file that needs a vJoy driver you don't have now names it when it is opened.
- **Binding Menu and Search**: Change target and Remove binding show from the first right-click, matched letters are highlighted in search results, and the Search box stays black with a blue border while you type.
- **Module Setup and the Mapping Editor Explain Damage**: a damaged module file is now explained in Module Setup and the Device Mapping Editor themselves.
- **Macro and Screen Saver Layout**: in the macro editor Hat, Timings and Start Recording move to a second line when the row is too narrow, and a long Screen Saver Mode status line wraps.
- **OSC Module Setup Window**: the window is now titled OSC Module Setup, opens tall enough for the whole Server tab, and its intro says what the tabs hold.
- **Scripts Rows**: each row shows the script's file name first with the instance name small under it, and the path and buttons have tooltips.
- **Plainer Words**: errors say "The file is empty." or "This isn't a profile file." instead of program text, a failed save names the file and the reason, History shows Off, On and "vJoy 1 · Button 3", one axis name is used everywhere, and deleting a Logical Device control says "Its actions and the bindings that use it go with it."
- **OSC Feedback Values**: the feedback values are now Off value and On value, the TouchOSC import counts what it skipped, and the actions say Follow (required) and Volume (%).
- **Input Tester**: it now says Gremlin-Platforms, says when a vJoy stick is only unplugged, and its Follow input switch is blue like the others.
- **Easier to Read**: tabs that aren't picked in Export / Import Device and the Live Log Reader are light grey, Undo and Redo, the Not connected tag, the Output View numbers and the rulers are larger, and scroll bars show only when there is something to scroll.

### 🔄 Changed

- **Scripts That Can't Load**: a profile with a script that can't load no longer runs without it. Run now stays off, and an error box names the script and the reason.
- **Failing vJoy Driver**: when a script or a Condition meets a vJoy error, the profile now pauses and shows an error box.
- **Missing Actions**: a profile that names a missing action now opens without it and says what was left out. The file changes only when you save.

### 🐛 Fixes

- **Slow Device Maps**: the Device Mapping Editor froze for about three seconds each time it opened the map of a controller with many vJoy bindings, and for over a second when you left it. It read all bindings again for every control, and built each map twice.
- **Start with Windows**: the program didn't start when Windows started it, or from any other folder it can't write to. It showed Could not load dill.dll. It now always works in its own folder.
- **Start Error Box**: when a driver file can't be loaded, the error box now gives Windows' own reason.
- **Load Profile and Unsaved Work**: the Load Profile action replaced the open profile even when it had unsaved changes. It now waits and shows a notice.
- **Load Profile and Damaged Files**: loading a profile that can't be read stopped the running one. The running profile now carries on.
- **Undo After Renaming a Mode**: Undo and Redo put a binding back under the mode's old name, where it was lost from view. They now use the new name.
- **Map Images**: Undo after saving a map brought it back without its image. Images are now kept until you leave Edit.
- **Undo of a Removed Device**: Undo now also brings back the backup copies in the device's imported folder.
- **Folders With Spaces**: folders and files chosen in Options and for auto-load were saved with %20 in place of spaces. They now keep their spaces.
- **Browse for File**: in Module Setup it now asks before it replaces unsaved ticks.
- **Export / Import Device**: after a file failed to open, the earlier file stayed ready to import. The window now empties and names the file that failed.
- **Scripts and Mode Changes**: a script that held a vJoy button wasn't told of the release after a mode change, so the button stayed down. It now gets the release.
- **Smart Toggle**: a latched Smart Toggle was let go by a release in another mode. It now ends only with a tap in its own mode, or at Stop.
- **Unplugged Axes**: Merge Axis and Dual Axis Deadzone kept using an unplugged controller's last position. The axis now centers when the controller is unplugged.
- **Damaged Conditions**: a vJoy condition with nothing filled in could close the program, and a condition with no test could stop a profile from running. Both now count as unfinished.
- **Lists and the Keyboard**: choosing an existing Merge Axis, Dual Axis Deadzone or Reference with Enter had no effect. It now works like the mouse.
- **Response Curve**: the X box of an end point kept a number that had been refused. It now shows the point's real value.
- **Empty Macro Steps**: a Logical Device or OSC step is no longer added when there is nothing to choose.
- **OSC Card, Change and Bulk Capture**: the Home card now updates its last input, a Change input no longer stays on Pressed, and Bulk capture now makes axes when Axis is chosen.
- **OSC in Trace**: when no input matches a message with a pattern as its address, Trace now says so, instead of saying that exact addresses are needed.
- **Plainer Words**: messages name an axis the same way everywhere (X Axis, Slider 1, or your own name), a damaged module file or an unreadable OSC message is described in plain words, and the technical reason is in the log.
- **Trace and the Log**: Trace now shows mouse output, a failed Delete File no longer leaves a History entry, and the + in Merge Axis no longer writes error lines.
