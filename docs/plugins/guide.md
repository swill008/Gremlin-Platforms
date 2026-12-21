# Making a program plugin for Gremlin-Platforms

This guide is for people who want to add support for another program (a game, for example) to Gremlin-Platforms. The **Example plugin** that comes with Gremlin-Platforms is the working copy of everything below: `plugins/example/` (the manifest and the window) and `native/crates/plugin_example/` (the DLL's source, in Rust). Start by copying it.

## What a plugin is

A program plugin adds support for one other program to Gremlin-Platforms. It is a folder with three parts:

- a **DLL** with four small functions in the C language (JSON text in, JSON text out),
- the **QML files** of its window, and
- a **manifest**, `plugin.json`, that says who made it and what it does.

A plugin is not an action and not a script. The actions stay built into Gremlin-Platforms. A plugin is a way to **make bindings**: it shows the user the commands of its program, and when the user picks a command and presses a control, the plugin hands Gremlin a request ("add this binding"). Gremlin makes the binding through the same code the Device Bindings page uses.

**A plugin can do anything the user can.** Its DLL is a program that runs inside Gremlin-Platforms. It can read the user's files, send keys and load other DLLs. Gremlin does not run a plugin in a sandbox and nothing in this guide makes it one: the window's limited view of Gremlin (below) stops mistakes, not a plugin that means harm. That is why every plugin is **off** until the user enables it, and why the question that enables it names the plugin, its maker, its version and its DLL. Write your manifest and your window so the user can see what the plugin does.

## Where the files go

```
plugins/
  my-game/
    plugin.json        the manifest
    my_game.dll        the DLL (the name is in the manifest)
    ui/
      Main.qml         the window (the path is in the manifest)
    data/              files your plugin keeps for itself (optional)
```

Gremlin looks in two places. Plugins that come with the program sit in the `plugins` folder beside the program. Plugins the user adds sit in the `plugins` folder inside the data folder (Options › Folders › Plugins). A plugin's own files go in its folder. If the same id is in both places, the one that came with the program is used, and the Plugins window says so.

The folder's name and the plugin's `id` must be the same. An id uses lower-case letters, digits and hyphens (1 to 40 characters).

## plugin.json

```json
{
  "interface": 1,
  "id": "my-game",
  "name": "My Game: Commands",
  "version": "1.0.0",
  "maker": "Your name",
  "description": "One or two sentences on what the plugin is for.",
  "can": ["One sentence for each thing it can do."],
  "reads": ["%LOCALAPPDATA%\\MyGame\\Bindings"],
  "writes": ["%LOCALAPPDATA%\\MyGame\\Bindings"],
  "watch": ["%LOCALAPPDATA%\\MyGame\\Bindings"],
  "tickSeconds": 60,
  "events": ["running", "devices", "profile"],
  "dll": "my_game.dll",
  "qml": "ui/Main.qml",
  "timeoutMs": 2000
}
```

- `interface`: the interface version the plugin was made for. Today it is `1`.
- `id`, `name`, `version`, `maker`, `description`: shown in the Plugins window and in the question that turns the plugin on.
- `can`: what the plugin can do, one sentence each. The Plugins window shows them.
- `reads`: the files and folders the plugin reads. List every one. `%VARIABLES%` are allowed. Say nothing here that the plugin doesn't do, and read nothing it doesn't say.
- `writes`: the files and folders the plugin asks Gremlin to change (see "Changing a game's files" below). List every one, with `%VARIABLES%` as in `reads`; leave it out, or empty, when the plugin changes no files. The Plugins window shows it under "Files it can change", and the question that enables the plugin says "It can change: …".
- `writesTyped`: `{"folder": "<settings key>", "allow": "<settings key>"}`, for a folder the user types into your plugin's own settings (kept in `settings.json` in your data folder). Gremlin writes files directly in that folder only while your settings hold `true` under the `allow` key and the folder under the `folder` key; offer the user a tick box for it, off at first, and clear it when the folder changes. Leave it out when `writes` names every folder you change.
- `watch`: folders Gremlin watches for you, `%VARIABLES%` allowed; leave it out when you don't need it (see "Calls Gremlin makes by itself").
- `tickSeconds`: call `tick` every this many seconds, for a plugin that needs a timer; leave it out for none.
- `events`: which program events you want to hear: `running`, `devices` and `profile`; leave it out for none.
- `dll`: a file name in the plugin's folder (no path).
- `qml`: the window's main file, as a path inside the folder.
- `timeoutMs`: how long one call may take (2000 if you leave it out, at most 30000).

## The C interface

The interface is in `native/plugin_abi/gremlin_plugin.h`. All four functions are `extern "C"`. Every string is UTF-8 and ends with a zero byte.

```c
uint32_t    gremlin_plugin_interface_version(void);        // returns 1
const char* gremlin_plugin_call(const char* request_json); // the reply belongs to the plugin
void        gremlin_plugin_free(const char* reply);        // frees what call returned
void        gremlin_plugin_shutdown(void);                 // just before the DLL is unloaded
```

- Gremlin calls `gremlin_plugin_interface_version` first. If the number isn't the one Gremlin has, the plugin shows **Needs update** and nothing else is called.
- `gremlin_plugin_call` takes one request and returns one reply. The reply belongs to the plugin. Gremlin copies it and hands the pointer back to `gremlin_plugin_free`. Gremlin never frees your memory itself, and you never free Gremlin's: whoever made it frees it.
- Gremlin calls your plugin from one thread, one call at a time. It is never the thread of the window. Your code needs no locks for that, but a call that takes too long is cut off from the user's point of view (see Time limits).
- A crash or a hang in your DLL is a crash or a hang of Gremlin-Platforms. If Gremlin ends while a call is running, the plugin is off the next time Gremlin starts and the user is told.

### Requests and replies

A request:

```json
{ "id": 17, "method": "list_commands", "args": { "area": "ship" } }
```

A reply that worked, and one that didn't. `text` is a plain sentence the user will read, so write it for them:

```json
{ "id": 17, "ok": true,  "result": { } }
{ "id": 17, "ok": false, "error": { "code": "not_found", "text": "There is no command of that name." } }
```

## The methods Gremlin calls

Gremlin makes exactly these calls itself. Everything else is between your window and your DLL.

| Method | When | Arguments | Result |
|---|---|---|---|
| `start` | First, after the DLL loads | `{"interface": 1, "dataFolder": "<path>", "testMode": false, "programVersion": "2.0.2"}` | anything (the Example returns its name and version) |
| `stop` | Last, before `gremlin_plugin_shutdown` | none | `{}` |

`dataFolder` is a folder just for your plugin. Keep your own files there, not next to the DLL. `testMode` is true only when Gremlin-Platforms itself is being tested; a plugin can use it to allow methods that must never run for a real user (the Example's `sleep` works only then).

Your window may call any other method name you define. The Example has `echo`, `list_commands` and `make_binding`.

### Calls Gremlin makes by itself

These calls reach your plugin while it is enabled, with its window closed too. Gremlin queues them on your plugin's thread, joins one with an equal one still waiting, doesn't count them as the plugin being busy, and holds each to `timeoutMs`. Your plugin never calls Gremlin back: it answers.

| Method | When | Arguments | Result |
|---|---|---|---|
| `files_changed` | A folder in `watch` changed | `{"paths": ["<path>", ...]}` | `{"changed": bool, "notices": [...]}` (both optional) |
| `tick` | Every `tickSeconds`, when nothing else is queued | `{}` | the same |
| `event` | A program event you listed in `events` | `{"kind": "running", "running": true}`, `{"kind": "devices", "plugged": [...], "unplugged": [...]}` or `{"kind": "profile"}` | the same |

- **Folder watching.** Every 2 seconds Gremlin looks at the files in each `watch` folder (name, size and modified time). It reports a change only after two looks agree, so a file that is still being written isn't reported half done. A file Gremlin writes for you (see "Changing a game's files") doesn't count as a change.
- **Events.** `running` means the profile started or stopped. `devices` lists the devices plugged in and out. `profile` means the open profile changed.
- **Notices.** Any reply may carry `"notices": [{"level": "info", "text": "..."}]`. The level is `info` or `warning`. Gremlin shows the newest as a line at the bottom of the main window, with your plugin's name, and keeps all of them in Health's **Plugins** part until the user dismisses them. Write plain text of one or two sentences (at most 300 characters); nothing is formatted. A notice is not a History entry.

### Time limits

Each call has a time limit (`timeoutMs`). When your DLL doesn't answer in time, the window gets a reply with the code `timeout` and the text "The plugin did not answer in time.", Gremlin stops calling the plugin, and the Plugins window shows it as not answering. The call itself can't be cancelled, so keep calls short and keep any slow work (reading a big file) to something you can do in a few seconds.

## The binding request

`make_binding` in the Example shows the shape. Your window sends the request to Gremlin with `plugin.addBindings(json)`:

```json
{
  "input": { "device": "<device guid>", "kind": "button", "id": 5 },
  "mode": "Default",
  "replace": false,
  "note": "Landing Gear",
  "link": { "plugin": "my-game", "command": "LandingGear" },
  "actions": [
    { "type": "map-to-keyboard", "keys": [ { "scanCode": 29, "extended": false },
                                           { "scanCode": 38, "extended": false } ] }
  ]
}
```

- `input` is the control the user pressed, as the window got it from `controlPressed`. `kind` is `button`, `axis` or `hat` (a hat adds `direction`).
- `mode` is optional: the mode shown in Device Bindings. Leave it out for the current one.
- `replace` is `false` to add beside what the control already does, `true` to replace it. Ask the user first when the control already does something.
- `note` is the command's name. The user can change it.
- `link` says which plugin and which command the binding came from. Gremlin keeps it as plain data on the binding; nothing in Gremlin reads a game's meaning into it. A binding keeps working when the plugin is off or removed.
- `actions`: `map-to-keyboard` (modifier keys first; keys are scan codes) or `map-to-vjoy`. A vJoy action names the vJoy device (`vjoy`), `kind` (`button`, `hat` or `axis`) and `id`. A hat output adds `direction` (`north`, `north-east`, `east`, `south-east`, `south`, `south-west`, `west`, `north-west`); an axis output adds `buttonEnd` (`upper` or `lower`) to move the axis to one end while the button is held.

A plugin never changes the profile itself. Gremlin makes the binding, refuses while the profile runs, shows what it did in History at the next save, and the window's **Undo** takes it back.

## Changing a game's files

A plugin never writes a file itself. When it needs to change a game's file (for example a keybinds file), it plans the change and hands the plan to Gremlin, which does the writing:

1. The plugin builds a plan: for each file, its path, the complete new bytes (base64) and the hash it expects to find now, plus a short label for History. It makes the new bytes with an exact-text patch, so every byte outside the part it changes stays the same (byte order mark, line endings, comments).
2. The window sends the plan with `plugin.applyFiles(planJson)`, which returns a request id at once. The work runs off the window thread, one job at a time, and the reply arrives later in the signal `filesDone(requestId, replyJson)`: `{"ok": true, "backup": "<name>"}`, or `{"ok": false, "error": "..."}`.
3. Gremlin first copies only the files being changed to the plugin's data folder, under `backups\<yyyy-MM-dd_HH-mm-ss>\` with a `backup.json`, and keeps the last 30. It then writes the files, reads each back and checks it (the hash, then your plugin's `verify` method with the path and bytes). If anything doesn't match, it puts the backup straight back and replies with the error.
4. A write is one entry in History (kind `plugin-file`). `plugin.undoFiles()` (also answered by `filesDone`) and **Restore** in History put the backup back.

Writing is allowed while the game runs, and Gremlin shows no notice for it. That is Gremlin's choice for the user's own game files, and a plugin should still be careful: a game may rewrite a file you changed. Write the new file first and switch the game to it last, so that a failure leaves the game on its old settings. Only list in `writes` what you really change.

## The window

Your `qml` file is loaded by Gremlin in a context of its own. It sees one object, **`plugin`**, and the pieces Gremlin offers plugins. It does not see `backend` and the program's other objects (they are empty in a plugin window). Say it once more: that is a guard against mistakes, not a sandbox.

### The `plugin` object

- Properties: `pluginId`, `name`, `version`, `profileRunning`, `canUndo`, `busy`.
- `call(method, argsJson)` returns a request id. The answer comes later in the signal `answered(requestId, replyJson)` (the window never waits).
- `pressControl(kinds)` listens for the next control the user presses on any device (and, when `kinds` asks for them, keyboard keys and mouse buttons) (refused while the profile runs: the press would also do what it is bound to). The signals are `controlPressed(json)` and `pressRefused(text)`. `cancelPress()` stops listening.
- `previewBindings(json)` says what a binding request would add, without adding it. `addBindings(json)` adds it. `undo()` takes the last change back.
- `modes()`, `vjoyDevices()` and `linkedBindings()` list the profile's modes, the vJoy devices and the bindings that carry your plugin's link.
- `openDataFolder()` opens the plugin's data folder.
- `applyFiles(planJson)` and `undoFiles()` write and take back files you planned (see "Changing a game's files"). Each returns a request id; the reply comes in the signal `filesDone(requestId, replyJson)`.
- `openPath(path)` opens an existing folder in Explorer and replies `{"ok": true}` or `{"ok": false, "text": "..."}`. `pathExists(path)` says whether a path exists, so a button can be grayed out.
- The signal `profileChanged()` tells you the open profile changed.

### The shared pieces

`import Gremlin.Shared` and `import Gremlin.Style` give you the same pieces the program's windows use: `SectionHeading` (with `help`), `HelpMark`, `StatePill`, `DangerButton`, `LibraryCard`, `LibraryButtons`, `LibraryWarnings`, `EmptyState`, `IconButton`, `JGText`, `PointerTip`, `FoldingList`, `EscapeCloses` and `ToolWindowMemory` and `FilePicker`. Use `Style` for colours, spacing (`Style.dp(n)`) and font sizes, so your window follows the user's theme and UI scale. Don't set your own colours.

- `ToolWindowMemory { host: _root; name: "plugin-<id>" }` makes the window remember where it was.
- `EscapeCloses { host: _root }` closes the window with Esc.
- `FilePicker { mode: "open"; title: qsTr("Import"); nameFilters: ["Keybinds (*.binds)"]; onPicked: (selected) => ... }` is the program's own file dialog. Call `open()`; `picked` gives you the chosen file, and the dialog remembers its folder. Use it instead of asking for a typed path.
- `FoldingList` shows a long list in folding groups with headings that stay on top, and makes only the rows you can see.

### The window's actions

Every button, menu item, link and check box in your window that does something has an **action**, so the program's control API (`action.list`, `action.run`) and gremlin-ctl can do it without a click. You declare them in your own window code, the same way the program's windows do. The example plugin (`plugins/example/ui/Main.qml`) is the template; copy its pattern.

1. `import Gremlin.Menus` (it gives you `Commands`).
2. When the window loads, open it and declare the actions; when it closes, take them away:

   ```qml
   property string _actions: ""
   Component.onCompleted: {
       _actions = Commands.openWindow(_root, "plugin." + plugin.pluginId)
       Commands.defineActions(_actions, _declare())
   }
   onClosing: Commands.closeWindow(_actions)
   Component.onDestruction: Commands.closeWindow(_actions)
   ```
3. An action is `{ id, text, args?, enabled?, reason?, destructive?, undoable?, checked?, shortcut?, run }`:
   - `id` is `plugin.<pluginId>.<verb>[.<object>]`, each part in lower camelCase (so a plugin id with a hyphen, such as `elite-dangerous`, becomes `eliteDangerous`). Ids are public: never reuse one for another job.
   - `text` is what the control shows. `run(args)` is the function the control's click also calls, so a click and an API call cannot drift.
   - `enabled(args)` is the same rule that grays the control; `reason(args)` is the sentence that says what is missing ("Press a control first.").
   - `args` declares arguments (`name`, `type` of `string`, `int`, `number`, `bool` or `choice`, `required`, `about`, `choices`). An action on a row of a list takes `row`: the row's shown name, matched without case.
   - `destructive: true` for an action that removes or replaces something (Remove Binding, Rebind, Restore), with `undoable` saying whether Undo takes it back. `checked()` is for on/off actions (give `value` as an argument).
4. Each control names its action with `actionId: "plugin.<pluginId>.<verb>"` and its click calls the action: `onClicked: _root.act("control.press")`, where `function act(id, args) { return Commands.runOwn(_actions, "plugin.<pluginId>." + id, args || ({})) }`.
5. A control that truly has no action says why: `noAction: "Closes the help popup only."` (at least three words). Value controls (text fields, drop-down lists, number boxes, sliders) stay as they are and need neither.
6. Give every control an `objectName` so tests and `window.read` can name it.

The program's guard test fails on a plugin button, menu item, link or acting check box with neither an `actionId` nor a `noAction`.

### The look

Every plugin window follows the same rules, so a user who knows one knows them all:

1. **Sections.** Each section has a heading (`SectionHeading`), space around it and one job.
2. **One line per row.** If a row needs more, put it behind the "?".
3. **A "?" on every section heading** (`help:`), and on any row with something to explain. The text is one to three short sentences: what the section is for and what to do. Use `HelpMark` and `SectionHeading`'s `help`; don't make your own tooltip.
4. **What the user must know stays on the screen.** A warning, a refusal or the reason a command can't be offered is a line in the window, not only behind a "?".
5. **Small windows and big UI scales.** The sections stack and the window scrolls. Nothing shrinks.
6. **The program's words.** Say Run and Stop for the profile, bindings, controls, modes, Undo, Map to Control. Plain full sentences, contractions allowed, no exclamation marks.

## What a plugin must not do

- Don't change the profile any other way than a binding request. Don't write to the user's profile, Library or Gremlin's own files.
- Don't read anything it doesn't list in `reads` (or its own data folder), and don't change anything it doesn't list in `writes`. Never write a game's file yourself: hand the plan to `applyFiles`.
- Don't call out to the network without saying so in `can`.
- Don't start threads that call back into Gremlin. There are no callbacks: Gremlin never gives the plugin a function to call.
- Don't keep Gremlin waiting: finish each call inside the time limit.
- Don't put game fields on profiles. A plugin is a way to make bindings; nothing in Gremlin is sorted or tagged by game.
- Don't load other DLLs from outside its folder. A DLL next to yours is found; the rest of the user's folders aren't searched.

## Installing it and turning it on

1. Put the plugin's folder in the plugins folder inside the data folder (Options › Folders › Plugins).
2. Choose **Plugins › Plugins…**. The window lists every plugin it finds.
3. In the Plugins window, pick the plugin and read what it can do, which files it reads and which files it can change.
4. Choose **Enable**. Gremlin asks first and names the plugin, its maker, its version and its DLL file. **Cancel** is the main button.
5. A plugin that is on has its own item in the **Plugins** menu that opens its window.

A plugin is off the first time Gremlin sees it. When its DLL file changes, it is off again and asks again. **Remove…** sends the plugin's folder to the Recycle Bin.

The Example plugin comes with Gremlin-Platforms, off, in the plugins folder beside the program.

## Interface versions and "Needs update"

The interface version is the number `gremlin_plugin_interface_version` returns. Today it is 1. When Gremlin has a different number, the plugin isn't loaded: the Plugins window shows **Needs update** with the version the plugin has and the one Gremlin has, and nothing else is called. A plugin that stays on version 1 keeps working while Gremlin has version 1. When the interface changes, build the plugin again against the new `gremlin_plugin.h`, change `interface` in `plugin.json` and the number the function returns.

## Testing your plugin

- Make the DLL, put the folder where it goes and enable it.
- Check each reply with a tool you trust before the window uses it: the Example's tests (`native/crates/plugin_example/src/tests.rs`) call each method and check the JSON that comes back.
- Don't test against the real plugins folder. Gremlin-Platforms's own tests use a temporary folder and a switch that allows loading a test DLL only from there.
