DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)


### 🔧 Improvements

- **Screen Saver Mode: two sticks of the same model.** Each one gets its own row in the **Devices** list, so you can choose differently for each. A single stick keeps one row in any USB port.

- **Screen Saver Mode and the Windows permission prompt.** A permission prompt (UAC) no longer holds the countdown. Controllers on the **Devices** tab are matched by their own device, not only by model.

- **Undo Import in Module Setup does a full undo.** The menu item reads "Undo the Import". It removes the pictures and the device folder the import added, and follows a device folder you renamed. If the file was saved again since the import, it asks first.

- **Save Diagnostics hides your folders.** The user, data and Device Library folder paths are replaced in the saved files (with `<user name>` and `<Device Library folder>`), and the Save Diagnostics dialog says so. A folder error there is now in plain words too.

- **Plugins window lists a typed Elite folder.** Type an Elite **Bindings folder** and tick **Allow writing to this folder**. Writing works at once, even for a new folder. The folder shows under the files the plugin can change.

- **Device Mapping Editor pool search finds more.** Searching the pool matches keys, descriptions and what a control does in every mode, shown as one text.

- **Device Mapping Editor details.** The Width/Height link is kept for each device. The side panels keep their width at any UI scale, and the **Leader** menu has **Convert Spine** and **Delete Spine**. Undo, Redo, grid, group and bring-forward keys no longer fire while you type in a box.

- **OSC allowed senders.** An IPv6 zone on an entry (the part after %) is ignored when matching.

- **Xbox output trace.** Xbox writes show OUTPUT and BLOCKED lines in the trace, like vJoy.

- **Device Pack.** A pack keeps the twin-numbered device name, and the map view's Width/Height link travels with it. Old temporary folders left by a pack preview are removed when the program starts.

- **Copy Undo and Make Active Undo do a full undo.** They also remove the pictures, folders and an empty sounds folder the Copy or Make Active added. If a file was saved again since, they ask first ("Undo the Copy?" / "Undo Make Active?") before changing it.

- **Questions work with the control API.** Module Setup's **Undo Import** asks before it overwrites a changed file. A program driving the control API now gets the automatic answer to such questions.

- **Messages and logs use the program's own words.** Failures no longer show Python error names. This covers the "could not start" box, the Tools window, the Scripts page, Device Pack import, the Input Tester and the Logical Device page. Start-up notes and restore messages now name the input or control. That covers the OSC input note, the Logical Device control note and History restores, settings included. It also covers profile-load messages and damaged action settings, in the Run's start box and in the Macro editor.

- **Windows file and network errors in plain words.** For example "another program has it open", or "access was refused, because it's read-only or the program isn't allowed to write there". This covers Reset Devices, Drivers, OSC Server ports and sending, and the Updates download. It also covers Module Setup delete, TouchOSC import, History put-back and Device Library Move. Save's "not written" line, Save Diagnostics folder errors and Play Sound read the same way. The full Windows text still goes to the log.

- **The "could not start" box shows the message alone.** The kind of error is in its details.

- **An unexpected error shows no box.** The details go to system.log, and crash.log records a sudden close. **Help › Save Diagnostics…** collects both.

- **Auto Mapping with no profile open** says "No profile is open, so Auto Mapping can't run."

- **The Input Tester says "The Input Tester isn't available."** everywhere, and the program no longer tells you to run a build command.

- **Control API refusals are plain sentences.** The refusals of option.set and option.get read as sentences in gremlin-ctl and MCP.

- **Device Library: "can't save there" reads the same everywhere.** The reason for a folder that can't be written is worded alike in every window.

- **Print preview keeps the page's shape.**

- **Internal clean-up.** Many large program files were split by subject (no program file is now over 1,500 lines), and duplicate code now has one owner. Nothing you see changes.

- **Xbox output switch.** Xbox Setup has an **Xbox output** switch. Off unplugs every Xbox pad, and the Xbox card shows **Off**.

- **Fewer Xbox pads unplug at once.** Lowering the number of Xbox pads unplugs the extra pads straight away, also during a Run.

- **Map to Xbox warning.** It shows a red warning when the ViGEmBus driver is missing or Xbox output is off.

- **Output Module Setup for Xbox.** With the Xbox card selected, **Tools › Device Setup › Output Module Setup** opens Xbox Setup.

- **Output View: Bound but not claimed.** The section has a red title and a blue **Claim** button, right under the buttons.

- **Elite: an empty area.** An area with no commands says "These keybinds have no commands in this area."

- **Faster windows.** vJoy Viewer, Live Log, Device Mapping Editor, Home cards, Device Bindings, the vJoy picker and HidHide open and update faster.

- **Live Log adds lines during a Run.** It adds new lines instead of redrawing them all, and no longer shows new lines twice.

- **Response Times has three new rows.** In the **Trace** tab you find **Device answers per build**, **Lists and cards** and **Live Log (read and draw)**. The last is unticked at first.

### 🐛 Fixes

- **A plugin's binding goes into the mode you are looking at**, not always the first mode.

- **Quick Stop and Run no longer make the status flicker.**

- **Two sticks of the same model keep their own Windows names.**

- **Device Library: a changed picture counts as edited.** When no profile could be changed, the message names each profile and why.

- **Export's default file name** is asked together with the device, so it matches the device you exported.

- **Run then Stop quickly** no longer shows a stale "start failed" box.

- **A refused Run or Stop** leaves the status right, and the control API answers at once instead of waiting.

- **Screen Saver Mode: two sticks of the same model** keep working after you unplug and replug one.


- **Delete Spine in the menu bar** acts on the spine you right-clicked.
