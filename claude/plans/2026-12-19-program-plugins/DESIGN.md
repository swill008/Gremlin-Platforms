# Program plugins: the design (2026-12-19)

Status: DESIGNED with the user and checked against the code (`code/README.md`, which corrects six points). NOT approved to build (user, 2026-12-19: "dont start the actual build until I approve it"). No spec yet. To-do 205. How each point came about, with the user's words and the sources: STUDY.md. Drawings: `drawings/` (open in a browser; sketches with made-up keys; where they and this page differ, this page is right).

## 1. The plugin system
- A plugin is a folder in the plugins folder: a DLL with a small public C interface (JSON in and out) and the QML files of its window, which Gremlin draws in its own engine. One plugin per program.
- A **Plugins** menu: the Plugins window, and each plugin that is on. The window (drawing 1) lists them with name, version, maker and state (On, Off, Needs update); the details say what it can do, which files it reads; Open, Turn on / Turn off, Open plugins folder, Remove….
- Anyone may make plugins. Each is off until turned on; the question (drawing 2) says a plugin is a program that can do anything the user can, with maker, version and file; Cancel is the main button. A changed file asks again. A plugin in use when Gremlin crashed is off at the next start, and Gremlin says so.
- A plugin made for another interface version is not loaded and says "Needs update".
- A plugin never changes the profile itself: it hands Gremlin a command, Gremlin makes the binding, with Undo in the plugin's window; History shows it with the next Save Profile.
- For other makers: a guide and an example plugin, with the layout rules of section 5.

## 2. Elite Dangerous: Commands (drawings 3 and 4)
- Reads the keybinds Elite uses: `StartPreset.4.start` names one file per area (General, Ship, SRV, On Foot); a name can be one of the game's own files.
- Tabs for the four areas; inside, Elite's own groups in its own order, folding; a closed group says its count and what is in it; Find, Open All, Close All.
- A command shows what it is bound to. Pick it, press a control, **Map to Control**: Gremlin adds Map to Keyboard or Map to vJoy (with the modifier) to the open profile, ticking the vJoy output when it isn't ticked and saying so, in the chosen mode. A command with nothing Gremlin can send is shown, not offered. A command on a vJoy hat direction or on half a vJoy axis is offered for a button too: Map to vJoy learns to press one hat direction, and to hold one half of an axis, from a button (user, 2026-12-19, answer 1b and "include the half axis command too"; `code/README.md`).
- A control that already does something: shown, and asked: add beside it, or replace.
- The binding's Note becomes the command's name. The binding remembers plugin and command.
- **vJoy Order…**: the user confirms once which of Elite's vJoy numbers is which vJoy device.
- The file changed in the game: the plugin lists the bindings that no longer match and offers to update them.

## 3. Shared keybinds
- The word is **keybinds**, never scheme. The game's own and imported ones (name, from whom, date); one is **Active**.
- **Import Keybinds…** opens **Choose your controls** (drawings 6 and 7), which can be left and finished later.
  - Hardware: each device in the file with its number of commands, and which of the user's it goes to; chosen for the user only when it is the same model. Keyboard and mouse need no choice. vJoy in somebody's file is "their own remapping".
  - Area tabs, each with its number of differences and "Use Alex's keybinds for Ship"; rows: Command, Now, theirs, Your control.
  - A command the user mapped before keeps its control. Others: press one, or take the recommendation, or skip.
- **Recommendations** ("Recommended: Button 12"), only for the chosen stick: the profile's other modes, other profiles, the Library's configurations of the stick, other imported keybinds of people with the same stick; most often found first, then newest; also worked out from bindings made by hand. The "?" says how it was found. A control taken in the same area has the tag **In use** and isn't taken by Use All.
- **Compare** (drawing 5) is laid out as the Device Library's: Compare with, Only what's different, Changed / Added / Removed.
- **Make Active** (drawing 8) shows what changes in the open profile and asks what to do in Elite: add the file and switch Elite to it; only add the file; change nothing. The amber "Before you make it active" box says the consequences. Commands without a control are listed, not a hindrance.

## 4. Writing to Elite (only by Make Active, only after the warning)
- Elite must be closed. A copy of its keybinds folder is kept first. The user's files are never changed. The added file gets its own name, inside and outside ("Custom" is taken). Undo takes the file and the switch back.
- Each stick that isn't here becomes one of our vJoy devices with the same button, hat and axis, because Elite rejects a whole file that names a device it doesn't know. A control chosen for commands in two areas gets the same vJoy button in both.

## 5. Look
Roomy: sections with a heading, space and one job; one line per row; a "?" on each section heading and on rows that have something to explain (the program's one tooltip; the "?" is one shared piece). What the user must know stays on the screen. Small window: sections stack and scroll.

## 6. Two steps
1. The plugin system, the Elite plugin's Commands page, Map to vJoy pressing a hat direction and holding half an axis from a button, the guide and the example.
2. Shared keybinds: import, Choose your controls, recommendations, Compare, Make Active with writing to Elite.

## 7. To be checked with the user in the game
Elite takes an added file and the switch; it sees vJoy buttons above 32 or not; which number it gives each vJoy device.
