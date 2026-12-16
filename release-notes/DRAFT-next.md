DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

**This version stops several ways of losing unsaved work, makes a running profile let go of its outputs when it should, and opens the device map of a large controller without freezing.** It also starts with Windows again, and adds Response Times to Trace. These are the first changes from a full check of 2.0.2.

### ✨ New Features

- **Response Times in Trace**: Trace has a new Response Times row that times each step of opening maps, windows, pages and profiles, starting a profile and finding devices. While it is traced, trace.log also records where the program was stuck when it stopped responding. Nothing is measured unless Tracing is on and one of its four parts is ticked.

### 🔧 Improvements

- **Shared vJoy Buttons**: when two inputs press the same vJoy button through Map to vJoy, the button now stays pressed until both let go.
- **Shared Logical Device Buttons**: when two inputs press the same Logical Device button, it now stays pressed until both let go. The same goes for everything it drives, such as a vJoy button, a key or a macro.
- **OSC Inputs Work at Once**: a new or changed OSC input now shows life and works in a running profile before you save.
- **Add OSC Window**: the window now stays open with what you typed, and says what is wrong, when an address is refused or already used.
- **Import Ignored**: importing a file that would change nothing now says Import Ignored, and your earlier Restore Import is kept.
- **Same-Named Controllers**: a new controller now takes over a saved device folder by name only when its buttons, axes and hats match and the folder's own controller isn't plugged in.
- **Stopped Profiles Say Why**: when a profile stops because a controller was unplugged, a notice now names the controller.
- **Red Error Icons**: the red icon in an action now disappears as soon as the field is fixed.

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
- **Map Pictures**: Undo after saving a map brought it back without its picture. Pictures are now kept until you leave Edit.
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
- **Trace and the Log**: Trace now shows mouse output, a failed Delete File no longer leaves a History entry, and the + in Merge Axis no longer writes error lines.
