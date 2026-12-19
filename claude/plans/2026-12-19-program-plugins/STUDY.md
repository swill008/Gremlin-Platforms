# Program plugins: study (2026-12-19)

Status: PLANNING, no spec or code. To-do 205 (PROGRAM-PLUGINS). Not approved to build.

## The user's words
- "Program plugin support - we can take in other programs keybinds and then map our controls by reading their keybind files. the plugins would be one per application, such as: DCS, Star Citizen and Elite Dangerous."
- "my idea of the plugin suppport is dlls and we have a new menu and feature which shows the plugin and what it can do etc, decritions etc. then that plugin opens its own window gui etc so it becomes its own mini offshoot."
- "for now lets do just read only, and we can do start with elite dangerous. do a study and search the internet to see if anyone has attemped this or has a keybind reader. if so that is our start."

## Has anyone done this
Nobody found that reads a game's keybinds to make a remapper's bindings. Readers and viewers exist:
| Project | Licence | What it gives |
|---|---|---|
| marwatk/elite-dangerous-bindings (TypeScript, pushed 2026-12-11) | own work Unlicense, third-party parts MIT (notices in its LICENSE) | `public/data/actions.json`: name, group, category for every command; `keys.json`; `docs/prior-art.md` (format facts, other tools' bugs). Covers 422 of 422 commands of the user's file |
| richardbuckle/EDRefCard (Python, archived 2024) | MIT | the original name table; 369 of the user's 422 |
| DRA6N/EDBV, RealOfficialTurf/EDRefKB, trasa/EliteBinding | MIT | name, area and key-name tables; a small C# reader |
| andrewdsmith/edxlc (Rust) | GPL | reads 12 fixed commands with serde; no modifiers, no vJoy number: an example, not a base |
| Rexeh/joystick-diagrams (Python, active) | GPL-2.0 (check "or later" before taking code) | the nearest design: one plugin per game with name, version, icon, settings, a plugins page, trust question, signing. Shows bindings, doesn't make them |
Upstream Joystick Gremlin (develop c479d342c, 2026-11-23): no reader of any game's keybinds (git grep). JoystickGremlinEx: not checked in its code.
The web editor and its tables say they were written by AI: names are to be checked against the game.

## The user's own file (read only, 2026-12-19)
`%LOCALAPPDATA%\Frontier Developments\Elite Dangerous\Options\Bindings\Custom.4.2.binds`, last written by the game; the chosen presets are in `StartPreset.4.start`, four lines: Custom, Custom, Custom, KeyboardMouseOnly (which line is which area isn't checked yet). KeyboardMouseOnly is in the game's own folder, `Products\elite-dangerous-odyssey-64\ControlSchemes`.
422 commands: 263 bound, 159 not. 71 use vJoy, 175 only the keyboard, 16 only the mouse, 32 both vJoy and keyboard. 12 modifiers. `MouseGUI` is in the file twice (the game logs it too).
Button command: `Primary` and `Secondary`, each Device, Key and optional Modifier; axis: `Binding`, Inverted, Deadzone.

## To prove first
- Elite counts vJoy devices from 0 in its own order (`DeviceIndex`): which number is vJoy 1 must be shown to the user and confirmed, never assumed.
- Keys are places on the keyboard by name (`Key_A`, `KeyboardLayout` in the file): needs a table to Gremlin's keys, checked with a non-US layout.
- A command bound only to a physical stick, or to nothing, can't be sent by Gremlin: shown, not offered.

## DLL with its own window: the three ways
1. DLL with a small C interface (JSON in and out) and its window as QML files in the plugin's folder, shown by Gremlin's own engine: looks like the program, survives our Qt updates, can be written in any language. A crash in the DLL still takes the program down.
2. DLL with its own Qt: must be built against the very same Qt version (Qt refuses others), so each of our Qt updates breaks every plugin.
3. A separate program over the control API: a crash can't hurt Gremlin, but it is not a DLL and needs its own copy of the look.
Facts: Rust has no stable interface between separately built DLLs, so 1 and 2 need the C interface anyway. The program already loads driver DLLs by full path (`native/crates/drivers/src/dll.rs`) and limits the DLL search to its own folder and System32 (`os_win/src/dll_search.rs`).
A DLL can do anything the user can: plugins are installed by hand, off until the user turns each one on.

## The user's answers (2026-12-19)
1. A plugin DLL does the work through a small C interface; its window is QML in its own folder, drawn by Gremlin (way 1).
2. Anyone's plugins are allowed: placed in a plugins folder, with a warning before one is turned on.
3. The first version lists, searches and maps a command to a control.

## What answer 2 adds
- The C interface is public: it needs a version number, a written guide and an example plugin, and Gremlin says plainly when a plugin was made for another version.
- Each plugin is off until turned on; the warning names the plugin, its maker and its folder. A changed DLL (its hash) asks again.
- A plugin that was running when Gremlin crashed is off at the next start, and Gremlin says so.
- A plugin never touches the profile itself: it hands Gremlin a command, Gremlin makes the binding, with Undo and History.
- The plugin's QML runs inside our engine, so it can reach what that engine offers: what it may use has to be limited and checked before the design is final.
