DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)


### 🔧 Improvements

- **Screen Saver Mode: two sticks of the same model.** Each one gets its own row in the **Devices** list, so you can choose differently for each. A single stick keeps one row in any USB port.

- **Screen Saver Mode and the Windows permission prompt.** A permission prompt (UAC) no longer holds the countdown. Controllers on the **Devices** tab are matched by their own device, not only by model.

- **Undo Import in Module Setup does a full undo.** It removes the pictures and the device folder the import added, and follows a device folder you renamed. If the file was saved again since the import, it asks first.

- **Save Diagnostics hides your folders.** The user, data and Library folder paths are replaced in the saved files, and the Save Diagnostics dialog says so.

- **Plugins window lists a typed Elite folder.** When you type an Elite **Bindings folder** and tick **Allow writing to this folder**, it shows under the files the plugin can change.

- **Device Mapping Editor pool search finds more.** Searching the pool matches keys, descriptions and what a control does in every mode, shown as one text.

- **Device Mapping Editor details.** The Width/Height link is kept for each device. The side panels keep their width at any UI scale, and the **Leader** menu has **Convert Spine** and **Delete Spine**. Undo, Redo, grid, group and bring-forward keys no longer fire while you type in a box.

- **OSC allowed senders.** An IPv6 zone on an entry (the part after %) is ignored when matching.

- **Xbox output trace.** Xbox writes show OUTPUT and BLOCKED lines in the trace, like vJoy.

- **Device Pack.** A pack keeps the twin-numbered device name, and the map view's Width/Height link travels with it. Old temporary folders left by a pack preview are removed when the program starts.

- **Internal clean-up.** Many large program files were split by subject, and duplicate code now has one owner. Nothing you see changes.

### 🐛 Fixes

- **A plugin's binding goes into the mode you are looking at**, not always the first mode.

- **Quick Stop and Run no longer make the status flicker.**

- **Two sticks of the same model keep their own Windows names.**

- **Device Library: a changed picture counts as edited.** When no profile could be changed, the message names each profile and why.

- **Export's default file name** is asked together with the device, so it matches the device you exported.
