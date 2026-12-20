DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)


**You can now keep several configurations for each stick, add support for other programs with plugins, and drive nearly everything from outside the program.** One configuration is active and the rest are stored, so nothing changes on your stick until you choose. The vJoy Viewer now follows your modes, and the program's checks and diagnostics are easier to read.

### ✨ New Features

- **Keep several configurations for one stick.** A configuration is a stored copy of a stick's settings and bindings. Save as many as you like, give each a name and a description, and choose which one the stick uses with **Make Active**.

- **Look inside a configuration before you use it.** The new tabs **Overview**, **Bindings**, **Device Map** and **Compare** show what a configuration holds. **Compare** lists every difference from another configuration, tagged Changed, Added or Removed.

- **Choose what happens to your edits.** When you switch to another configuration, the program asks whether to save your edits as a new configuration, replace the old one, or drop them.

- **Edit bindings from the Device Library.** **Edit Bindings…** opens Device Bindings for the stick. For a stored configuration, the **Make Active** page opens first.

- **Choose who an imported file is for.** **Import Device…** now asks which of your sticks the file belongs to, or lets you keep it as a separate device. It's only stored until you make it active.

- **Plugins add support for other programs.** The new **Plugins** menu opens the **Plugins** window, where you enable a plugin, open its window, or remove it. Every plugin is off until you enable it, and it asks first.

- **Elite Dangerous: Commands.** The first plugin lists Elite's commands by area and group, and shows what each is bound to in Elite. Pick a command, press a control, and **Map to Control** adds the binding, with **Undo**. **vJoy Order…** checks that Elite's vJoy numbers match yours.

- **Use someone else's Elite keybinds.** **Import Keybinds…** is in the Elite window, with **Make Active**. Under **Their hardware**, choose which of your sticks stands for each of theirs, and every command follows. Each row shows **theirs → mine**, and a single row can be changed with **Press to Bind Control**.

- **Rebind in Elite…** Right-click a command to change its key, mouse button, vJoy button or stick button in Elite's own keybinds file. Gremlin keeps a backup of the files it changes, and **Undo** puts them back.

- **Right-click menus in the plugin windows.** Commands, group headings and the plugin list have menus: **Find uses…**, **Go to Binding**, **Remove Binding**, **Copy Name**, **Copy Key**, **Open All** and more.

- **Elite's game folder is found for you.** Gremlin looks in every Steam library, Epic and the Frontier launcher. The new **Game folder** setting shows what it found in grey, and a folder you type wins.

- **A button can point a vJoy hat or move half an axis.** On a button, **Map to vJoy** can set a **Direction** for a hat or use **Button moves the axis to** for an axis. Two neighbouring directions held together give the diagonal.

- **Elite's keybinds are watched in the background.** When Elite saves its keybinds, the plugin reloads them, even with its window closed. If a file changes outside Gremlin, it takes a snapshot, and **Restore** puts one back. You can turn this off in the plugin.

- **Find what's missing in Elite.** The filter "Not bound" lists the commands with nothing bound in the game. **Missing devices** names sticks your keybinds use that aren't plugged in, and explains Elite's error log. **Conflicts** lists controls two commands share.

- **One Hardware section for every keybinds.** It shows which devices the keybinds use, with a drop-down of your own devices for each. **Reset to Default** puts the drop-downs back, and **Apply** moves your own binds with a backup and **Undo**.

- **Plugins can tell you things.** A plugin's notice shows at the bottom of the main window and in a new **Plugins** part of **Health**, until you dismiss it.

- **More for plugin makers.** Plugins can use the program's file dialog, ask Gremlin to watch folders, hear when the profile starts or a device changes, and run a timer. The plugin guide covers each.

- **Nearly every button and menu has a control call.** Other programs and scripts can now do what you do with the mouse. They can drive windows, edit bindings and modes, use Undo, and save and swap configurations. They can also export devices, set up modules and claims, and read live inputs, the log and the trace. Edits made this way show in **History** marked "(by API)". The full list is in `claude/control-api-reference.md`.

- **A test mode for checking the program.** In its test mode the program can plug and unplug test devices, send test input and read what was sent out. Changes can then be tested without touching your real sticks.

- **The vJoy Viewer follows your modes.** It shows the bindings of the mode you are in, with **Change Mode** chips and a hats row. Buttons that move an axis get axis rows. A child mode that sends nothing for a button replaces its parent's, exactly as at run time.

- **A mode pill shows where you are.** The main **Mode** box, the Device Mapping Editor and the Xbox Output View show the current and previous mode. They also say whether it is held and what caused the change.

- **Claim what your bindings use.** The Output View lists outputs your bindings send to but that aren't claimed, with a **Claim** button, and it works while a profile runs. The Home vJoy card says **No output module yet**, or **⚠ n outputs used but not claimed · Claim**.

- **Auto Mapping Tool undo.** The tool lists every vJoy, even one with no output module, and makes the module for you. One run is one entry in **History**, and **Undo this run** takes it back.

- **Choose what goes into Save Diagnostics.** A tick list shows the nine parts with their sizes and the total of what is ticked. **Trace for [2] minutes first, then save** counts down while it records.

### 🔧 Improvements

- **Everything opens in the pane, not in boxes.** Saving, importing, making active, copying, swapping, changing the vJoy output, tidying and the settings are pages on the right. If you typed something, the program asks before you leave a page.

- **Clearer Plugins window.** The **Open** button now says **Settings**, and the plugin's details are one box for each part instead of a box for every line. It also shows which files a plugin can change.

- **Elite window.** The setting is now **Elite's Bindings folder**. The header says **Folder found** or **Folder not found**. When the bindings can't be read, the list says **Bindings Not Found**. The new **Check** button in **vJoy Order…** follows what a moved control is bound to.

- **Elite window.** The command list has separate **Keyboard** and **Controller** columns, and mouse buttons go in **Controller**. It opens on **General**, then on the last tab you used. **Compare** says what to pick. **Open Folder** shows each folder in Explorer.

- **Plugins window.** The list is narrower and the details are bullet lists, so all four sections fit without scrolling.

- **A control that is already used.** An amber box names the command and lets you choose **Use Anyway**, **Change Mine** or change the other command.

- **A tidier button row.** One row runs along the bottom of the details. The main button comes first, the less-used ones go under **More**, and the red one is at the far right.

- **vJoy Viewer.** Button chips read like "v2 30" for a second vJoy, and quick taps show for a moment. The hats row reads "Hat 1".

- **Plugins window.** It opens at 1280 x 980 so every section shows without scrolling.

- **Control API reliability.** A call that waits on the program is no longer counted as a stall. An interrupted call no longer mixes up later answers, and **device.export** won't overwrite a file unless you ask.

### 🔄 Changed

- **"Saved setup" is now "configuration".** **Save to Device Library…** is now **Save Configuration to Library…**, **Restore to This Stick…** is **Make Active**. Autosaves are now **Autosaved Configurations**, folded under their stick.

### 🐛 Fixes

- **Device Library no longer freezes.** Opening the Device Library could hang the program; it now stays responsive.

- **The Overview tab's name is no longer cut off.** Tab labels show whole at larger scales, and descriptions, the Health page and the plugin lists fit their width.

- **The control API's MCP server starts from the right path**, and a plugin path with slashes is read correctly.

- **Elite snapshots and moves are steadier.** Snapshots number from 1, **Make Active** and moves read the files once, and **Not moved** and clashes are reported correctly.

- **Claim works while a profile is running.** The Output View's **Claim** button is no longer disabled during a Run.

- **A script that can't load stops the Run** instead of running half loaded.

- **Mode changes that change nothing are no longer recorded.**
