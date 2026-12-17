DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

**Export / Import Device is now safe to rely on.** A full check of exporting and importing devices found freezes, files that were overwritten, and actions that still pointed at the wrong stick or vJoy. All of it is fixed.

### 🔧 Improvements

- **Reasons for Files That Can't Be Opened**: when a device file can't be opened, the window now names the file and says why, for example that it was made by a newer version, is too big, is empty or isn't a device file. Nothing is open afterward.
- **Stop the Profile to Import**: while a profile runs, Import and Restore Import are grey, and a tooltip says "Stop the profile to import." A refused import now writes nothing: no backup in the Device Library and no History entry.
- **Export Tells You What It Left Out**: after Export, the message names actions that weren't finished and images that couldn't be read. With no profile open, the window says that no actions will be in the file.
- **Warning Before You Replace**: the warning now lists the Logical Device and OSC inputs the import will add, other devices the actions use, actions that run a program, play a sound or load a profile, and Change Mode actions to modes that aren't here.
- **Honest File Size**: the size shown for Export now counts the module file, images, output modules and actions for the modes you tick, and it changes when you tick or untick a mode.

### 🔄 Changed

- **Imported Actions Follow the Stick**: an action in the file that names the exported stick now names the stick you import onto. An action that names another device keeps it, and the warning says "Uses another device".
- **Moved Outputs Take Every Action**: when an output is moved to another vJoy or Xbox pad, every action follows, also inside Macro steps and Conditions. Two outputs moved onto the same vJoy are refused.
- **More Travels in the File**: Send OSC targets, keyboard keys you chose, images kept outside the device's folder, and the Logical Device and OSC inputs that Conditions and Macro steps use now go into the file and come back on import.
- **Import Ignored Wording**: the popup now reads "Importing "name.gmap" would change nothing on the device", and it also appears for a module file that was only saved in a different order by another window.
- **Change vJoy Output Moves Everything**: in the Device Library it now also moves Macro steps and Conditions that name the old vJoy. Only your own scripts still need a look by hand, and the window says which.
- **vJoy Names**: a connected vJoy is always called "vJoy 1", "vJoy 2" and so on in Export / Import Device, and its Home card exports its own file.

### 🐛 Fixes

- **Freezes When Importing**: importing the OSC file, a Logical Device file, or a file onto a stick with unsaved Device Bindings changes froze the program and lost unsaved work. The program no longer waits for itself while a profile is in use.
- **Names With a Dot**: "Throttle v2.1" was saved as "Throttle v2.gmap", over another file. The name is now kept and .gmap is added, and the program asks before it replaces a file you didn't choose.
- **Big Devices**: a device over 64 MB replaced your good file with one that couldn't be opened. Export now refuses first and keeps the old file.
- **Stale Window**: opening another profile, or plugging in, renaming or deleting a device, now reaches the open window. Export no longer writes a file without actions and says it worked.
- **Restore Import After Save As**: Restore Import now still takes the actions out after Save As, and it removes the folder a new device made. It also tells you when something couldn't be put back, instead of saying Restored.
- **Imports Reported as Successes**: an import whose files were written but whose actions weren't is now shown in red and says which part is missing. Inputs added to OSC or the Logical Device are taken back if the import fails.
- **Double Click on Replace**: a double click imported twice, so Restore Import only went back to the first import. It now imports once.
- **Name Box and Lists**: the name box now starts with the file's device name for a device this PC doesn't have, a new twin appears in the lists, and the chosen device stays after an import.
- **Freezes in the Trace**: Response Times now records a freeze while it lasts, so one that never ends is in trace.log too.
- **Copy to Another Stick With Many Modes**: the modes were all in one row, so most of them, Tick All and the arrow of the To list were cut off. The modes now go onto new lines, and a long list scrolls.
- **Undo After Save Profile As**: in the Device Library, Undo of a Copy, Swap or Change vJoy Output said "Undone" but left the open profile changed if you had saved it under a new name. It now puts the bindings back and names the profiles.
- **Undo of a Swap**: Undo could swap the sticks in a profile file the swap was never saved in, for example after you discarded it. It now leaves such a file alone and says so.
- **Two Sticks With the Same Name**: a second stick that was imported or set up while the first was unplugged shared its Home card. It now gets its own card, with "(2)" after its name.
- **Raw Error Text**: messages such as "(os error 32)" no longer show in the window; the plain reason does.
- **Help**: the Export / Import Device topics now describe what happens during a Run, why a file can't be opened, that the profile must be saved to keep the actions, and the output name box.
