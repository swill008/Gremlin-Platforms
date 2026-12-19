# Making a program plugin for Gremlin-Platforms

This guide is for people who want to add support for another program (a game, for example) to Gremlin-Platforms. The **Example plugin** that comes with Gremlin-Platforms is the working copy of everything below: `plugins/example/` (the manifest and the window) and `native/crates/plugin_example/` (the DLL's source, in Rust). Start by copying it.

## What a plugin is

A program plugin adds support for one other program to Gremlin-Platforms. It is a folder with three parts:

- a **DLL** with four small functions in the C language (JSON text in, JSON text out),
- the **QML files** of its window, and
- a **manifest**, `plugin.json`, that says who made it and what it does.

A plugin is not an action and not a script. The actions stay built into Gremlin-Platforms. A plugin is a way to **make bindings**: it shows the user the commands of its program, and when the user picks a command and presses a control, the plugin hands Gremlin a request ("add this binding"). Gremlin makes the binding through the same code the Device Bindings page uses.

**A plugin can do anything the user can.** Its DLL is a program that runs inside Gremlin-Platforms. It can read the user's files, send keys and load other DLLs. Gremlin does not run a plugin in a sandbox and nothing in this guide makes it one: the window's limited view of Gremlin (below) stops mistakes, not a plugin that means harm. That is why every plugin is **off** until the user turns it on, and why the question that turns it on names the plugin, its maker, its version and its DLL. Write your manifest and your window so the user can see what the plugin does.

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
  "dll": "my_game.dll",
  "qml": "ui/Main.qml",
  "timeoutMs": 2000
}
```

- `interface`: the interface version the plugin was made for. Today it is `1`.
- `id`, `name`, `version`, `maker`, `description`: shown in the Plugins window and in the question that turns the plugin on.
- `can`: what the plugin can do, one sentence each. The Plugins window shows them.
- `reads`: the files and folders the plugin reads. List every one. `%VARIABLES%` are allowed. Say nothing here that the plugin doesn't do, and read nothing it doesn't say.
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

## The window

Your `qml` file is loaded by Gremlin in a context of its own. It sees one object, **`plugin`**, and the pieces Gremlin offers plugins. It does not see `backend` and the program's other objects (they are empty in a plugin window). Say it once more: that is a guard against mistakes, not a sandbox.

### The `plugin` object

- Properties: `pluginId`, `name`, `version`, `profileRunning`, `canUndo`, `busy`.
- `call(method, argsJson)` returns a request id. The answer comes later in the signal `answered(requestId, replyJson)` (the window never waits).
- `pressControl()` listens for the next control the user presses on any device (refused while the profile runs: the press would also do what it is bound to). The signals are `controlPressed(json)` and `pressRefused(text)`. `cancelPress()` stops listening.
- `previewBindings(json)` says what a binding request would add, without adding it. `addBindings(json)` adds it. `undo()` takes the last change back.
- `modes()`, `vjoyDevices()` and `linkedBindings()` list the profile's modes, the vJoy devices and the bindings that carry your plugin's link.
- `openDataFolder()` opens the plugin's data folder.
- The signal `profileChanged()` tells you the open profile changed.

### The shared pieces

`import Gremlin.Shared` and `import Gremlin.Style` give you the same pieces the program's windows use: `SectionHeading` (with `help`), `HelpMark`, `StatePill`, `DangerButton`, `LibraryCard`, `LibraryButtons`, `LibraryWarnings`, `EmptyState`, `IconButton`, `JGText`, `PointerTip`, `FoldingList`, `EscapeCloses` and `ToolWindowMemory`. Use `Style` for colours, spacing (`Style.dp(n)`) and font sizes, so your window follows the user's theme and UI scale. Don't set your own colours.

- `ToolWindowMemory { host: _root; name: "plugin-<id>" }` makes the window remember where it was.
- `EscapeCloses { host: _root }` closes the window with Esc.
- `FoldingList` shows a long list in folding groups with headings that stay on top, and makes only the rows you can see.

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
- Don't read or write anything it doesn't list in `reads` (or its own data folder).
- Don't call out to the network without saying so in `can`.
- Don't start threads that call back into Gremlin. There are no callbacks: Gremlin never gives the plugin a function to call.
- Don't keep Gremlin waiting: finish each call inside the time limit.
- Don't put game fields on profiles. A plugin is a way to make bindings; nothing in Gremlin is sorted or tagged by game.
- Don't load other DLLs from outside its folder. A DLL next to yours is found; the rest of the user's folders aren't searched.

## Installing it and turning it on

1. Put the plugin's folder in the plugins folder inside the data folder (Options › Folders › Plugins).
2. Choose **Plugins › Plugins…**. The window lists every plugin it finds.
3. In the Plugins window, pick the plugin and read what it can do and which files it reads.
4. Choose **Turn On**. Gremlin asks first and names the plugin, its maker, its version and its DLL file. **Cancel** is the main button.
5. A plugin that is on has its own item in the **Plugins** menu that opens its window.

A plugin is off the first time Gremlin sees it. When its DLL file changes, it is off again and asks again. **Remove…** sends the plugin's folder to the Recycle Bin.

The Example plugin comes with Gremlin-Platforms, off, in the plugins folder beside the program.

## Interface versions and "Needs update"

The interface version is the number `gremlin_plugin_interface_version` returns. Today it is 1. When Gremlin has a different number, the plugin isn't loaded: the Plugins window shows **Needs update** with the version the plugin has and the one Gremlin has, and nothing else is called. A plugin that stays on version 1 keeps working while Gremlin has version 1. When the interface changes, build the plugin again against the new `gremlin_plugin.h`, change `interface` in `plugin.json` and the number the function returns.

## Testing your plugin

- Make the DLL, put the folder where it goes and turn it on.
- Check each reply with a tool you trust before the window uses it: the Example's tests (`native/crates/plugin_example/src/tests.rs`) call each method and check the JSON that comes back.
- Don't test against the real plugins folder. Gremlin-Platforms's own tests use a temporary folder and a switch that allows loading a test DLL only from there.
