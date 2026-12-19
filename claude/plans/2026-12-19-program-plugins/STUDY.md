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

## More answers (user, 2026-12-19: "all as recommended, the windows look ok")
4. A control that already does something: the plugin window shows what is there and asks to add beside it or replace it.
5. The binding's Note becomes the command's name; the user can change it.
6. When a key changes in the game, the plugin lists the bindings that no longer match and offers to update them; nothing changes until the user says so.
The three windows drawn in the chat are approved: Plugins (list and details), the turn-on question, the Elite Dangerous window (find, press a control, Map to Control).

## Shared keybinds (user, 2026-12-19)
"also remember others share keybinds so we would also import keybinds and use imported keybinds to swap between difffrent control schemes etc."
- "Keybinds" are one keybind file: the game's own, or one imported from someone else and kept by the plugin with a name, who it is from and a note.
- A binding made from a command remembers the plugin and the command (never only the key), so making other keybinds active looks every command up again. Answer 6 needs the same.
- Switching shows first what changes, what stays and which commands the new keybinds have nothing for; one History entry, Undo.
- Gremlin and the game must use the same keybinds, or the keys sent are wrong. Putting a shared file into the game's folder is WRITING there: the user's earlier answer was read only, so this is asked, not assumed.
- A shared file names its owner's sticks: commands bound only to a device that isn't here are shown as such.
- Not checked: whether Elite lists a new file in its Bindings folder without a restart, and what it does with devices that are missing.
- Words (user, 2026-12-19: "lets not call it a scheme, since we dont use that in this program naming. lets say this window is a compare windows?"): never "scheme". A file's content is **keybinds** ("Alex's keybinds"); the tab is **Compare**, laid out as the Device Library's Compare (10 S79: "Compare with", "Only what's different", now and other side by side, Changed / Added / Removed); **Make Active** and the tag **Active** as for configurations.

## Shared keybinds into Elite (user, 2026-12-19: "1, c we will be able to do both with a warning, using the currrent porgrams warning style. 2, ok")
7. Both ways, each after a warning: add the shared file to Elite's folder (the user picks it in Elite's Controls menu), or add it and switch Elite to it. This replaces "read only" for these two actions only.
8. Make Active in the plugin changes the open profile, after showing the differences; one History entry, Undo.
Found:
- `StartPreset.4.start` has four lines in this order: General, Ship, SRV, On Foot (SudoKrondor/EliteIntel docs, "settled 2026-10-19"; the SRV line also confirmed in characterecho-sean/ed-unofficial-patch). It REPLACES the "isn't checked yet" above.
- So the user's On Foot commands come from KeyboardMouseOnly, the other three from Custom: the plugin reads each command from the file of its own area, never from one file.
- Each line holds the name inside the file (`PresetName`), and that must be the file's name without version and extension: a shared file called Custom must be given its own name, in both places. EliteIntel's test: a file renamed like that was taken by the game.
- The user already has a "Custom": a shared "Custom" must never overwrite it.
Rules: nothing is written while EliteDangerous64.exe runs; a copy of the bindings folder is kept first; an existing file is never changed; Undo puts StartPreset back.
EliteIntel is GPL-3.0 (like this program) and has the fullest notes on these files.
Warning style: the amber box "Before you ..." (`qml/LibraryWarnings.qml`) with bullet lines on the page, then the main button.
- A keybind file that names a device Elite has no entry for (by name, in `DeviceMappings.xml`) is REJECTED WHOLE by the game, which falls back to keyboard and mouse in all four areas (EliteIntel, direct test 2026-09-22; not tried here). So every device name in a shared file is checked against the game's `DeviceMappings.xml` before the file is added.
- Open question to the user: what to do with such a file (asked 2026-12-19).
Live checks needed with the user before this part is called done: Elite takes an added file and the switch; what it does with a shared file made for other sticks.

## Somebody else's stick in shared keybinds (user, 2026-12-19)
"we expect this to occur as we are looking at keybinds and control methods, we have the ability to map the control scheme in use to ours, yes? so how should we show the user that an unknown stick is in the import? So maybe something like, unknown control is detected, would you like to remap the current keybind? etc.. thoughts?"
This replaces the question about taking such bindings out or refusing the file: they are remapped.
Proposed (not answered yet):
- In the copy that is added for Elite, each stick that isn't here becomes one of our vJoy devices with the same button, hat and axis (their Joystick Joy_5 -> vJoy 1 Joy_5). Elite then knows every device in the file, so it doesn't reject it, and Gremlin can send every command.
- In Gremlin: a command the user mapped before keeps the user's control (looked up by command). The others are listed, and the user presses a control for each, or skips it.
- Text: "This file uses 2 sticks you don't have" with the stick's name when Elite's DeviceMappings.xml has one ("ThrustMasterWarthogJoystick"), else its number.
Facts: the game's Warthog preset has 92 commands on a stick and no key, its X56 preset 88. Help.txt names Joy_1 to Joy_32 only: buttons above 32 are to be tested. The user's own keybinds use vJoy buttons up to 29, hats and axes on two vJoy devices; other keybinds may use the same ones, as only one set is active at a time.
Limits: a file with more sticks than there are vJoy devices, or with controls the vJoy device doesn't have, is listed and not guessed.

## Suggestions (user, 2026-12-19)
"if we have additional profiles and other keybinds that do have the exisitng keybound, we can suggest that? say something like, use xxx key? [found in xxx keybind?] that way as we have more data we can suggest common used keybinds that have been bound to the current hardware/stick?"
Proposed (not answered yet):
- For a command without a control, look for the same command on the SAME stick (by device id, else the same model), in this order: the open profile's other modes; the user's other profiles; the Library's configurations of the stick; other imported keybinds whose file names that stick itself.
- A binding made with the plugin carries its command. One made by hand can be worked out: it sends L, and the keybinds say L is Landing Gear; shown as "probably", because the key may have meant something else then.
- The one found most often comes first, then the newest. Each says where it was found. A control that is already used in this mode is shown with what it does now and isn't taken by Use All.
- Nothing is applied by itself. Only files on this PC are read; nothing is sent anywhere.
- The program already searches every profile (the Search index): its reader is the one to use.

## The question mark (user, 2026-12-19: "we can add more context with a tool tip, that way it doesnt crowd the gui. with an questionmark?")
- One line per command; a "?" beside the suggestion opens the program's usual tooltip with where it was found, where it was on the other person's stick, why "Probably", or what uses the control now. It can be reached with the keyboard too.
- What the user must know before pressing Use stays on the screen (writing guide: a tooltip is never the only place an essential fact lives): the word "Probably" and the tag "In use".
- The program has no "?" like this today (checked in qml/ 2026-12-19): it becomes one shared piece over the one tooltip owner, so other windows can use it later.

## Hardware from and to (user, 2026-12-19: "im thinking this needs to show what hardware was detected in the keybind, and what hardware you are applying the changes to")
- Top of the page: every device named in the keybinds with how many commands it has, and beside each the user's own device it is applied to (a choice; Connected / Not connected). Title: Choose your controls for "X" (replaces "This file uses 2 sticks you don't have").
- The choice is made for the user only when the same model is here; otherwise it waits ("Choose a stick").
- The list below has both names as column headings: the control on their device, the control on the user's. Suggestions look at the chosen stick. A control pressed on another of the user's sticks is taken too, and the row names that stick.
- Keyboard and mouse need no choice. The picture of the user's stick comes from its module.
- vJoy in somebody's keybinds means they use a remapper: the file can't say which real stick is behind it, so it is shown as "vJoy 1 (their own remapping)".

## Room and help (user, 2026-12-19: "now we have a lot of room for GUI, so lets make sure not to cramp things too much. we can put help text for each section as well in the tool tips.")
Layout rules for every plugin window we make, and for the guide for other makers:
- The window opens large; each section has its own heading, clear space around it and one job (Hardware, then Commands). One line per row with room above and below; no second small line under a row when a "?" can hold it.
- Every section heading has a "?" with one to three short sentences: what the section is for and what to do. Rows have one only when there is something to explain.
- At a smaller window or a larger UI scale the sections stack and scroll; nothing shrinks to fit.
- "Skip the Rest" moves out of the button row (the list's own menu): Continue, Use All Suggestions, Cancel stay.

## Tabs for Elite's four areas (user, 2026-12-19: "we proabbly need to add tabs to this as elite has the 4 sections you discussed earlier. that way we can edit here or point out any diffrences")
- Tabs General, Ship, SRV, On Foot (Elite's own names and order) in the Commands, Compare and Choose your controls pages, each with its number of differences ("Same" when none). Hardware stays above the tabs: it is for all four.
- Each tab: "Use Alex's keybinds for Ship" (StartPreset has a line per area, so an area can be taken or left), "Only what's different", and the rows Command, Now, Alex's, Your control. The control is changed there.
- The user's file by area (names table): General 92 commands, Ship 173, SRV 49, On Foot 59; 49 aren't given an area in that table and need a second source (EliteIntel's ActionCatalog, GPL-3.0) and a check in the game.
- 62 of the 124 keys, buttons and axes in the user's file do something in more than one group (Q is Thrust Left in the ship and Open Access Panel on foot). So a control mapped for one command also does what that key does in the other areas: normal and often wanted, and said in the row's "?".
- When one control should send DIFFERENT keys per area, Gremlin has to know the area: by a Gremlin mode per area. The game writes `Status.json` (flags for ship, SRV, on foot), so the mode could follow by itself later. Asked, not decided.

## Long lists: folding groups and wide rows (user, 2026-12-19: "these lists are goign to be very long, can we use fold etc to help with that for grouping? how do the other programs list this? maybe wider rows?")
How others do it: elite-dangerous-bindings: one flat table with Area and Category columns, text filter, filters, sorting. EliteIntel: a row of tabs (All, General, Ship, SRV, On Foot, ...) over one grid, search, Show Unassigned; folding groups were in its earlier design and were replaced (its docs, 2026-11-06).
Ours:
- Groups inside each tab, from the names table (Ship 17: Flight Rotation 9, Flight Thrust 9, Alternate Flight Controls 6, Flight Throttle 13, Flight Landing Overrides 18, Flight Miscellaneous 7, Targeting 14, Weapons 5, Cooling 1, Miscellaneous 18, Mode Switches 14, Headlook 7, Multi-crew 14, Fighter Orders 8, Full Spectrum System Scanner 16, Detailed Surface Scanner 13, Mouse 1; SRV 6 groups, General 7, On Foot 2). To be checked against Elite's own Controls screen: the same names and order as the game.
- A closed group shows its count and what is in it ("Same", "2 different", "1 to do"). Open at first: the groups with something to do; the rest closed; what the user opened stays so while the window is open. Find opens the groups with a match. Open All / Close All as elsewhere in the program.
- On Foot has one group of 53: split it further when the game's screen does.
- The table takes the full width, rows about 48 dp high, the headings stay at the top while scrolling; only visible rows are made.

## Answers (user, 2026-12-19)
9. The Choose your controls page opens right after an import and can be left and finished later ("1, ok").
10. Keybinds can be made active with commands still without a control; the warning lists them ("2, ok").
11. Suggestions also come from bindings made by hand, and the word is RECOMMENDED, not probably ("3, yes, and lets use the word recommended, not probably"). It replaces "Use Button 12?" and "Probably Button 7" in the drawings: "Recommended: Button 12"; the "?" says how it was found; the tag "In use" stays.
12. Areas and modes ("4, that depends in game, I dont see why that matters here"): the user is right, the question is dropped. Elite decides by where the player is which command a key or button does; one vJoy button can be bound to a command in each area in Elite's own file, so Gremlin only sends the button. Gremlin makes no modes for areas. In the copy Gremlin adds, a control chosen for commands in two areas gets the SAME vJoy button in both, so one press is right everywhere.
- Evidence: 62 of 124 keys and buttons in the user's own file already work that way; EliteIntel's in-game tests (2026-07-30) found the rebind screen doesn't count a key used in two areas as a conflict, with one unconfirmed doubt about Ship and SRV. Within an area the game does see conflicts between groups: the page says when a control is taken in the SAME area ("In use").

## Elite's own groups (found, no screenshots needed from the user)
Source: SudoKrondor/EliteIntel `EliteDangerous-ActionCatalog.md` and `ActionCatalog.json` (GPL-3.0 like this program; made from EdBindings, MIT, and checked against screenshots of the game's Controls screen, 2026-05). It names all 422 of the user's commands with area, group, order and in-game name, so it replaces the first names table as the main source and settles the 49 without an area. Its authors call it good, not proven perfect.
General: Interface Mode, Galaxy Map, Camera Suite, Free Camera, Holo-Me, Playlist, Store Camera, System Colonisation Facility Placement. Ship: 17 groups as listed above. SRV: 6. On Foot: On Foot, On Foot Mode Switches, On Foot Miscellaneous, On Foot Emotes.
