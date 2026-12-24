DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)

### ✨ New Features

- **Follow the program's memory on the Trace tab.** The new **Memory** row has four checkboxes: **Process**, **Windows**, **Breakdown** and **QML objects**. It writes a MEMORY line at each window, page and tray change. A line gives private memory, memory in RAM, graphics memory for each card, threads, handles and processor use. Each window's lines show its pictures, and which of them are decoded bigger than they're shown.

- **See what Qt itself says about memory and speed.** The new **Qt categories** row has **Memory** and **Speed** checkboxes. When they are selected, Qt's own lines go into qt.log. If `QT_LOGGING_RULES` is set outside the program, the row's tip says it overrides the checkboxes.

- **Draw with the processor.** The new **Draw with the processor (software)** setting, under **Options › Interface**, saves memory while windows are shown. It uses more processor, and the program keeps more memory while it's in the tray. It takes effect after a restart.

- **Less memory in the tray.** The new **Draw text with Windows GDI (uses less memory)** setting, under **Options › Interface**, is on at first. It draws the program's text through Windows GDI (Graphics Device Interface) instead of DirectWrite, which saves memory while the program is in the tray. Text looks the same in most windows. It takes effect after a restart.

- **Memory in the diagnostics zip.** **Save Diagnostics** now includes a Memory section, read when you save.

- **Read the program's memory from outside.** The call `perf.memory` answers the program's memory now. It can add each window, a breakdown by kind, or a memory release with the numbers before and after. The calls `facts.keep` and `facts.compare` keep what the program can read and list the differences. The calls `qml.objects` and `qml.objects.now` count QML objects by type and file.

- **Find memory problems with Qt's tools.** The program can run Qt's QML debug server, with `--qml-debug` or `qml.debug.start`. It's off at first and listens on this PC only. It says so while it's on. `program.restart` can take a validated list of Qt graphics settings, for the next start only.

- **Test graphics savings.** The start options `--release-hidden-graphics` and `--shared-graphics-device` let you try giving back a closed tool window's graphics memory, or drawing every window through one graphics device.

- **Start a test copy that can't touch your files.** The start option `--test-home <folder>` starts a copy that keeps everything in that folder and stays offline. The call `test.paths` shows where each file is kept.

- **Seven new rows on the Trace tab.** **API** follows each control call. **Redraws** counts how often each window draws and warns about a window that draws without input. **Path** says why a binding did or didn't run. **User actions** lists the buttons, menu items, checkboxes, tabs and shortcuts you use. **System** follows sleep and wake, displays, lock and unlock, Remote Desktop and clock jumps. **Plugin activity** follows each plugin's events and calls. **Files** lists each save of a data file. All start cleared and cost nothing while cleared.

- **Two new Response Times parts.** **Calls per window open** splits each window's opening time into steps. **Startup** splits the program's start into its parts, and works with **Keep tracing on after a restart**.

- **A doctor for the program.** The call `doctor.run` runs a checklist of the program: folders, versions, drivers, plugins, logs, the last run, settings, profile findings and more. Each check answers ok, warning or problem, with what to do. The same list is at the top of README.txt in every diagnostics zip.

- **The program remembers how it last ended.** If the program didn't end cleanly last time, the next start writes one warning to system.log. The call `crash.list` lists the crash dumps. Ask `state` whether the program last ended cleanly. Use `program.stacks` to see where every thread is now, and `program.dump` to write a crash dump on request.

- **See what changed on this PC.** The program keeps a short record of devices arriving and leaving and of the PC's set-up at each start. The calls `devices.history` and `env.changes` read them, and `env.events` reads a short list of Windows errors.

- **Control more of the windows.** The calls `window.move`, `window.state`, `screens.list`, `tray.set` and `tray.state` move and change the program's windows and the tray. `window.open` now opens any page or editor by its id.

- **Find slow or stuck parts.** The call `threads.list` now gives each thread's processor time, its timers and the input queue. The call `perf.cpu` names the busiest threads. Use `perf.frames` to count redraws. Use `binding.explain` to see why a binding would or wouldn't run. Use `bindings.stats` to count how often each binding ran.

- **Record and replay a session.** The call `session.record` keeps what was pressed and which calls were made. The call `session.replay` plays it back. The calls `profile.diff` and `history.diff` list what differs between two profiles or two History entries.

- **Check OSC.** `osc.diagnose` reads why a game may not hear OSC: the port, what holds it, the firewall rule and the senders seen.

- **Search the logs.** `log.since` can now search all the logs for a pattern.

- **More in Save Diagnostics.** The dialog lists the files in the zip with their sizes. A privacy check counts the lines that may still hold a user name, computer name, email address, network address, serial number or full path. A new **Windows errors** part adds a short list of Windows errors from the last 7 days. Your computer's name is now replaced by `<computer name>`.

- **QML Debug Server in the Debug menu.** The menu item turns the server on or off with a restart. While it's on, a gold line, **QML debug server on**, shows in the main window and in the Input Tester.

- **The Input Tester takes the memory options.** It now accepts `--qml-debug`, `--qml-census` and `--test-home`, and `--memory-lines` writes its memory figures to tester.log. New start options `--qml-debug-ready` and `--trim-after-close` are for testing.

- **Claude's Gremlin tools.** A self-check, `python -m tools.gremlin_mcp.server --selftest`, and a tool for any call by name. New tools check that every window opens, sweep the UI scales and soak a test copy for hours. Others hunt flaky tests, read a diagnostics zip and read crash dump files.

- **The Binding Flow Editor.** A new window shows a binding as boxes joined by connections: the control, its actions and its outputs. Open it with the new **Flow Editor** button on the toolbar or **Tools › Mapping › Binding Flow Editor**. You can also use **Edit in Flow Editor** on any binding row (or Enter, a double press of the mouse button or Ctrl+E). It has a **Setup** tree with a find box and the filters **All**, **Bound** and **No actions**. It also has a canvas with one lane for each mode, and a status bar. It opens as you left it and remembers its size, place and panels.

- **Draw connections.** Drag from one box's point to another box to join them. A box with several connections coming in is one box with one memory. Several connections can leave one point, and they run in a numbered order that you can change with **Move Earlier** and **Move Later**. A connection that can't be made is refused with one line in the status bar saying why. Delete removes the chosen boxes and connections as one step, and the boxes after them stay.

- **The Wait action.** **Wait** (under **Logic and Timing**) waits at least 10 ms. A connection that goes back to an earlier box is allowed only when a Wait box is on the way round. Its repeat setting uses the Macro's words **Hold**, **Count** and **Toggle**. Nothing else is held up while it waits, and every loop ends when the profile stops.

- **Test the mode in a Condition.** A Condition can test **current mode is ...** with one mode or several. The test uses the mode the program is in when it runs. When it is the only test, the false point reads **any other mode**.

- **Merge Axis and Dual Axis Deadzone are one box for each use.** Their settings keep only **First axis** and **Second axis**, each set by pressing the axis. Two axes share one box when you draw a second connection into it.

- **See a press travel.** While the profile is running, the editor lights the control, gates, boxes and connections a press took in green, and fades them after 2 seconds. A box that ran more than once shows "×3", or "round 3" in a Wait loop. A press that stopped turns its box red and says why. An axis shows its value on the lit connections, and hovering a connection shows its time. The status bar shows the last press and its whole time.

- **Gates show who may run.** Each path starts with its control, then a **Mode** gate (active, not active, or inherited from the parent mode) and a **Claim** gate. While the profile is paused a **Pause** gate shows too. A mode that inherits shows its inherited bindings as one dashed chip.

- **Follow a press.** Press a control on a device and the editor finds it in the Setup tree and in every lane. **View › Follow Presses** also switches the chart to that control.

- **Tidy and arrange.** **Tidy Everything**, **Tidy Selection**, Align, Distribute, **Zoom to Selection** and **Zoom to Fit** are in the **Arrange** menu. A box keeps the place you gave it, in the profile, in a flow, and when a binding is copied. The canvas zooms from 10% to 400%, and a profile with hundreds of bindings opens and scrolls without freezing.

- **Small paths on the binding pages.** On Device Bindings, Keyboard, Logical Device and OSC, a row with more than one plain output shows a small path of its boxes. A fork shows each point named, for example short and long. After three paths it says "+N more bindings". Hover a row to see its picture, the gates and **Edit in Flow Editor**.

- **Duplicate a box.** **Duplicate** (Ctrl+D, or the box's context menu) makes an independent copy of a box and its settings.

- **Update your files.** At the first start, the window **Update your files for the Binding Flow Editor** finds the files in the old layout. These are profiles, Device Library configurations, Device Packs, recovery copies and OSC files. **Save Zip and Convert** first saves every original in a zip and reads it back. Then it converts each file and checks it again. The originals go to an **Old layout (before Binding Flow)** folder. **Delete Old Files…** sends that folder to the Recycle Bin. **Not Now** changes nothing. An old file opened later offers **Update Files…**.

- **Loop without a Wait box in Health.** A profile that holds such a loop opens, and Health names the boxes in a line of its own. When it runs, only those boxes are left out.

- **The control API reaches the new editor.** Every menu row, button and drag in the Binding Flow Editor is a declared control action. Examples are `flowEditor.box.duplicate` and `flowEditor.binding.add`. `bindings.list` now gives each input's custom name and where it is inherited from. Settings forms opened in the editor are registered under its window name.

- **Test copies get a fake Recycle Bin.** In a test copy started with `--test-home`, **Delete Old Files…**, **Clear Log Files** and a plugin's Remove use a fake Recycle Bin. It is kept inside the test folder, never the real one.

### 🔧 Improvements

- **Save Diagnostics shows its file list at once.** Only the privacy check waits, with a spinner, a progress bar and a line saying the list above is ready. Each file is checked once, so selecting or clearing a file only checks what is new.

- **Save Diagnostics is one tree.** Each part (Logs, Settings, Devices, Module files, Device exports, History and more) is a row, and its files are inside it. Select or clear any file, or use **All** and **None**. **Suggested** leaves out older log copies, unless the program didn't end cleanly last time. Then the older copies are selected too. It also selects the window screenshots. The dialog opens on **Suggested**, and the button's blue edge shows while your choices match it.

- **Describe your issue in Save Diagnostics.** The text box **Please describe your issue here** is written at the top of README.txt.

- **A Running now file in the zip.** It holds what the program is doing at the moment you save. That is its state, threads and input queue, where each thread is, memory, health findings and the last run. It also holds the crash list, HidHide, screens, plugins and scripts, and the OSC check. Parts with profile, settings or network details are in full only when that part is selected.

- **Trace for N minutes watches more.** During the countdown the Path, User actions and System rows are on too. So are the devices selected on the Trace tab, or every plugged-in device when none is selected. The countdown never selects an unplugged device. Your own selections are put back afterwards.

- **The saved zip's real size shows in the dialog,** so you can see it fits one upload. The device exports keep their device images.

- **Show Zip File.** After saving, this button next to "Diagnostics saved to…" opens File Explorer with the zip selected.

- **Every save runs the privacy check.** The check looks at what the zip holds just before it is written. The result line says what it found, for example "Privacy check: 3 lines may hold private details." The save always goes ahead. A save that gathers its files no longer freezes the window.

- **The profile's name and path are written only when asked.** In Save Diagnostics they go into the Running now file only when **The open profile** is selected. Otherwise that file says only that a profile is open and whether it is running.

- **The Report part cannot be cleared.** README.txt and versions.json are always in the zip.

- **Privacy check finds the install folder in every form.** Paths written with \, \\ inside JSON, / or file:/// are all recognised. A folder inside a path is read as part of the path. Windows folders such as Desktop, Documents and Downloads are replaced with `<Desktop>`, `<Documents>` and so on. A dotted number counts as a version when the word "version" is earlier on the line.

- **Debug › Log Files… clears old logs.** The new window lists every log with its details. **Suggested** (which selects the older copies), **All** and **None** select files. **Clear N Logs** removes the selected ones. A red **Clear All Logs** removes every log file that isn't in use. It keeps the logs the program is using and the program's own records, which the program reads. **Cancel** closes the window. Logs the program is using can't be selected, and a tooltip says why. Cleared files go to the Recycle Bin after asking.

- **Clear Log on the Trace tab is grayed out while trace.log is empty.** It replaces **Clear Trace File…**. It empties trace.log in place and keeps trace.log.1, and asks first. The trace file's size (**Max size**) moved from the Trace options to Options › Logs.

- **A new Options › Logs page.** It holds the Logs folder, Diagnostic logs and Log When Not Responding. It also holds **Each log is up to (MB)** (1 to 1000, 1 at first). Next is **Older copies to keep of each log** (1 to 10, 1 at first). Next is **Trace file (trace.log) up to (MB)** (1 to 1000, 5 at first). Last is **Crash dumps to keep** (1 to 100, 5 at first). Under them it says, "When a log is full, the oldest copy is deleted." The Diagnostics group left General, the Logs folder left Folders and the trace size moved here. Changes go into History, except Diagnostic logs and Log When Not Responding.

- **Every log rotates while it is written.** These logs are system.log, user.log, qt.log, device_helper.log, tester.log and crash.log. They use the size and number of copies you chose (.1 is the newest). crash.log rotates at the next start. Only the newest crash dumps are kept. The doctor, the log calls, Search and Save Diagnostics read every copy. Every Clear Log empties its file in place and deletes nothing.

- **More in the Log Files window.** A log in use has **Empty** instead of a checkbox, and every row has **Show**. An **Open Logs Folder** button opens the folder, and the program's own records are listed locked. In the Live Log Reader, the Debug tab's Open Logs Folder and the Trace tab's Show Trace File became **Log Files…**.

- **The Trace tab list is easier to use.** It opens wider so every name shows, and it can be dragged to a new width. Its scroll bar has its own lane, and long notes show in tooltips. It folds away to a tab. A list with more to scroll always shows its bar, in every window.

- **The Trace tab is live.** Every change to the trace settings shows at once, including changes made through the control calls or by the Save Diagnostics countdown.

- **Unplugged devices show in the Trace tab.** A device that is not plugged in but still has trace settings is listed under the plugged-in ones, grayed out, with a "Not connected" chip. Its checkboxes can be cleared. When all are cleared, the device leaves the list, and a tooltip gives when it was last seen.

- **The State lines are folded.** When tracing starts, its block of about 25 lines shows as one line, "State (N lines)", that opens when you select it. trace.log keeps every line.

- **One count of selected devices.** The trace snapshot and the status bar give the same count, for example "0 plugged in · 1 not plugged in", and the snapshot line reads "Selected on the Trace tab: ...".

- **The Points button stays one size.** It shows a count such as "Points: 18 of 19", with a tooltip naming the points that are cleared, instead of growing with every name.

- **Long names no longer stretch buttons.** A button or drop-down whose text holds a name or a list stays within its space. It cuts the text with "…" and shows the whole text in a tooltip. This covers a long user name, a long configuration name in the Replace choice and a long axis name in the Sensitivity header.

- **Plain wording when a profile must be running.** Where a call or button needs the profile to be running, the program now says "the profile must be running" in full sentences.

- **One list of Undo steps for bindings.** The Binding Flow Editor and the four binding pages share it, with 50 steps. Ctrl+Z in either takes back the latest change made in either, and each step says what it takes back, for example "Undo Add connection". A change that leaves a box's settings as they were adds no step.

- **A box's settings window stays open beside the chart.** You can scroll, zoom and move boxes while it is open, and OK still works after a move. Nothing counts as a profile change until OK. While it is open, the binding pages' Undo and Redo are grayed with "Close the box's settings to undo.".

- **Control boxes hold their own settings.** **Treat as**, the virtual button settings and the Note are edited in the control box's own window. A control with several bindings in a mode has one control box for each.

- **Run is never blocked.** Pressing Run while a box's settings window is open no longer blocks it: your changes stay, and OK works again once the profile stops.

- **While the profile is running** you can look, scroll, zoom, select, move boxes and change modes. The library items are grayed.

- **An id is one id however it is written.** Braces, capitals and no hyphens all mean the same id. This holds in a profile file, a copy, History's Restore, a Device Pack, the Library and the control API. Boxes added from outside get new ids so nothing already in the profile is replaced.

- **Names stay the same across the program.** Each kind of action has one name, one heading and the same connection points. They are the same in the Insert menu, the rows' small paths, Search, Health and Help. Options › Actions › Add Action Menu still orders and hides the kinds.

### 🔄 Changed

- **Select and clear instead of tick and untick.** Checkboxes and choices now say select, selected, clear and cleared, in the windows, the Help and the control call names. The old names have no aliases. The renamed calls: `copyTo.tick`, `drivers.tick`, `liveLog.trace.tick`, `osc.import.tick`, `resetDevices.tick`, `screenSaver.wake.tick` and `sensitivity.copyTo.tick` are now `.select`. `library.profiles.tickAll`, `moduleSetup.tickAll` and `osc.import.tickAll` are now `.selectAll`. `osc.import.tickNone` is now `osc.import.clearAll`. The `trace.controls` answer field `ticked` is now `selected`.

- **The trace file's size is no longer set with `trace.set`.** `trace.set` no longer takes `max_mb`. Set the option `logs/trace-max-mb` with `option.set` instead.

- **Device names lose their extra spaces.** Names are trimmed and squeezed to single spaces everywhere, including Device history, so " VKBsim Gladiator EVO R " reads "VKBsim Gladiator EVO R".

- **The doctor names each check by what it looks at.** For example "Log When Not Responding", "vJoy driver" and "Last run". Each result says what was found, so a warning no longer reads like a healthy line. Three lines that were always ok, and wrong, are fixed.

- **The tree editor is replaced.** The four binding pages keep their lists, filters, groups and Rename, but a row opens the Binding Flow Editor for its control. Selecting a row only selects it. Their context menu now reads **Undo**, **Redo**, **Edit in Flow Editor**, **Insert**, **Rename**, **Clear Name**, **History**, **Find uses…**, **Module Setup…**, **Appearance…** and **Delete actions…**. Settings such as **Change Address…** stay in the menu.

- **Insert is a submenu.** It lists only the kinds that fit the control: the first three, then **Map to**, **Axis and Hat**, **Logic and Timing** and **Other**.

- **Settings forms show only the action's own settings.** Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle and Hat Buttons no longer hold child actions. The Chain's **Steps** and Hat Buttons' **4-way / 8-way** set how many points the box has.

- **Out points.** Response Curve and Axis Sensitivity pass their changed value only along the connections that leave their **out** point.

- **While the profile is paused** only Pause and Resume and Load Profile run from a press. Other boxes in the same binding don't.

- **Sensitivity Save makes one step for each axis.** Saving on several axes gives one Undo step per axis, and its Save waits while a box's settings window has changes not applied.

- **Help › Keyboard Shortcuts… (Ctrl+K)** lists the editor's shortcuts.

- **Trace line for OSC feedback.** A row that names several copies of a box reads "action <first id> (+n copies)".

- **The Device Bindings page opens faster with many bindings.** A profile with a lot of bindings no longer makes the page wait before it shows.

### 🗑️ Removed

- **The binding tree editor and its action pane.** No row has the small arrow that unfolded actions, and no pane stands beside the list.

- **The Reference action.** It is gone from every menu, the Action Library and the Add Action Menu. To use one box from two places, connect both places into it, or use **Duplicate** for an independent copy.

- **The Merge Axis and Dual Axis Deadzone pick list, "+" and Use This Axis.**

### 🐛 Fixes

- **The Out-of-step check could not be changed on the Trace tab.** Clicks now reach the right row, and each Out-of-step row is named after its stick.

- **`trace.controls` names every device.** A device that is not plugged in but still has trace settings gets a name too, never an empty one.

- **Undo after deleting a mode keeps the rest.** Only the parts of a step that name the deleted mode go. A step whose boxes still exist keeps its other parts.

- **Moving a box no longer makes OK fail** in an open settings window with "This input was changed while its action editor was open.".

- **A quick tap keeps its lights.** When a press and its release come almost together, the live view shows the lights of the press beside the lights of the release.

- **A value changer inside a Condition now converts.** A profile that has one inside a Condition is converted to connections when you update your files.

- **The exit command waits for a conversion.** While the update window is converting your files, `program.exit` answers that the program is busy, and the program does not end.

- **Every save flushes to the disk first.** The temporary file and the History file are written through to the disk before the swap or the next line. A power cut can't leave half a file.

- **Recovery copies are never written over unread.** A second conversion of the same place keeps the earlier original.

- **The tray no longer crashes the program.** A second thread read the tray's state while it was changing. The flags other threads read are now safe to read.
