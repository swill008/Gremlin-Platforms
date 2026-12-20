DRAFT, not approved: lines for the next release (the version is not decided yet; the user decides the number). When it is decided, rename this file to <version>.md and make its first line "## What's new in <version>".

## What's new in (next version)


**You can now keep several configurations for each stick and look inside any of them.** One is active and the rest are stored, so nothing changes on your stick until you choose.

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

### 🔧 Improvements

- **Everything opens in the pane, not in boxes.** Saving, importing, making active, copying, swapping, changing the vJoy output, tidying and the settings are pages on the right. If you typed something, the program asks before you leave a page.

- **Clearer Plugins window.** The **Open** button now says **Settings**, and the plugin's details are one box for each part instead of a box for every line. It also shows which files a plugin can change.

- **Elite window.** The setting is now **Elite's Bindings folder**. The header says **Folder found** or **Folder not found**. When the bindings can't be read, the list says **Bindings Not Found**. The new **Check** button in **vJoy Order…** follows what a moved control is bound to.

- **Elite window.** The command list has separate **Keyboard** and **Controller** columns, and mouse buttons go in **Controller**. It opens on **General**, then on the last tab you used. **Compare** says what to pick. **Open Folder** shows each folder in Explorer.

- **Plugins window.** The list is narrower and the details are bullet lists, so all four sections fit without scrolling.

- **A control that is already used.** An amber box names the command and lets you choose **Use Anyway**, **Change Mine** or change the other command.

- **A tidier button row.** One row runs along the bottom of the details. The main button comes first, the less-used ones go under **More**, and the red one is at the far right.

### 🔄 Changed

- **"Saved setup" is now "configuration".** **Save to Device Library…** is now **Save Configuration to Library…**, **Restore to This Stick…** is **Make Active**. Autosaves are now **Autosaved Configurations**, folded under their stick.
