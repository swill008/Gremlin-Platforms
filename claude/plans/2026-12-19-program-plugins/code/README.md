# Code study for the program plugins (2026-12-19)

Read only, against the code at f5dc9bc76 (rust-port plus the Library configurations batch, before its end). NOT approved to build: the user, 2026-12-19: "dont start the actual build until I approve it". Line numbers move; the names are what to look for.

| File | What it covers |
|---|---|
| `host.md` | Loading a DLL, crash and hang, storage, threads, a first C interface |
| `window.md` | The plugin's window in our engine, menus, shared pieces, long lists |
| `bindings.md` | Making a binding from a game command, the link, key names, vJoy |
| `find.md` | Recommendations, sticks, pressing a control, file changes, processes |
| `share.md` | Reuse from the Library, Elite's XML, Undo and History, writing outside |
| `rules.md` | Spec statements, words, guard tests, documents, tests |

Verdict: nothing in the code stops the design. Step 1 is mostly new but standard work; step 2 is the bigger and riskier half, because it writes outside our folders.

## Corrections to the design
1. "With Undo and History": there is no general Undo of the open profile (Device Bindings keeps its own 50 steps, Search and the Library each have their own), and History records profile SAVES, not edits (`ProfileHistory::record_save`). So the plugin window has its own Undo, built as the Library's: one change through `ProfilePort::batch` (`library_profiles.rs`), with the inputs as they were kept for Undo. History shows it with the next Save Profile. Adding a file to Elite and switching it is a History entry of its own, with a new restore kind.
2. The link "this binding is Landing Gear of plugin elite-dangerous": a property on the binding's root action. Load, save and Undo keep an unknown property; export, Library Copy and configurations DROP it (checked by the lead: `gmap_write/root.rs` writes the root from its known parts). So the root's writer must carry it, with a test for every road. It is neutral data (plugin id + command id); nothing in the program reads a game's meaning into it.
3. A button can't press a hat DIRECTION on vJoy today, nor hold half an axis (Map to vJoy writes a hat only from a hat; `map_to_vjoy.rs`). The user's file has 8 commands on hat directions (power distribution and the four panels) and 1 on half an axis; Elite's own presets have 4 to 12. From a real hat they work. Step 2 avoids it where we choose the output: a button gets a vJoy button. For step 1 the user chose b) (below): Map to vJoy learns to press a hat direction from a button, built with this feature; and, asked next ("include the half axis command too"), to hold half an axis from a button.
4. A new Map to vJoy sends nothing when its output isn't ticked (claimed) in the vJoy's output module. The plugin has to look, and tick it (`write_claim`, as the Auto Mapping Tool can). Asked below.
5. "Press a control" is taken from the one shared listener (`ui/src/input_listener/relay.rs`); while a profile runs the press also does what it is bound to. So choosing controls is refused while the profile runs, as Copy and Make Active are.
6. Words: "command" is already the Command Palette's, "in use" already means open in another program. In the plugin's window "Commands" is fine with a glossary row; elsewhere in the program "game command". The tag on a control that is taken says "Used in Ship" in place of "In use".

## What is there already
`QQmlApplicationEngine` loads QML from disk, so a plugin's files can be shown with the tool windows' own placement and Esc rules; the amber box, card, button row, pill and the showing half of Compare need no Library; the Search index reads every profile and configuration with stick, mode, input, keys and vJoy outputs; the shared input listener; `ProfilePort::batch`; atomic writes that wait for a busy file (`module_file_io::write_bytes`); driver loading by full path and the real-mode guard.

## What has to be built
Step 1: a loader in the drivers crate (the one place for such unsafe code) and a Qt-free owner (manifest, on/off, hash, interface version) in core; one thread per plugin with a deadline; a marker file "this plugin is in a call", so a crash turns it off; the `plugins` folder; a shared QML module for the pieces a plugin may use (today a file outside `qml/` sees none of them); the window host with one bridge object and a visible message when a plugin's QML doesn't load (today: only the log); the "?" piece; a folding list with headings that stay; the Plugins menu and window; the Elite plugin (reader, names table, key table, vJoy Order, Commands page); the link property; recommendations aren't needed yet; the guide and the example.
Step 2: keybinds store, import, stick matching with the VID and PID remembered when a stick is seen (today known only while plugged in; Elite writes VID then PID, such as 231D0200 for VKB), recommendations with how often and how recent, Choose your controls, Compare for commands, the exact-text patching of a .binds copy (our XML writer would change its format), the writer for Elite's folder (backup, closed-game check, read back, Undo, History kind).

## Risks, worst first
| Risk | What lowers it |
|---|---|
| A plugin can do anything and can take Gremlin down | The turn-on question, off at first, asks again when the file changes, off after a crash, its own thread and deadline; the guide never promises a sandbox |
| Elite refuses our copy or the switch | One hand-made test file in the game BEFORE step 2 is built; nothing of the user's is changed; Undo |
| Wrong vJoy: Elite's number isn't ours | vJoy Order is confirmed by the user once by pressing; the plugin warns when devices change |
| Wrong key on another keyboard layout | Elite's names taken as places on the keyboard and checked against Help.txt; a test for every name; about 35 names without a counterpart are shown as such |
| The link gets lost on one road | A test per road: save, export, import, Copy, Swap, configuration, Undo, Search |
| A stranger's file is hostile or huge | Size and element limits, no DTD, the import page shows what it holds |
| Plugin QML reaches our objects by accident | Its own context with only the bridge; the guide lists what may be used |
| Old decision D-RUST-PLUGINS-DROPPED (2026-12-11) and the fixed menu order (01 S13, S65, S124, S125) | A new decision row and changed statements, shown to the user with the spec |
| GPL and MIT sources (EliteIntel's catalogue, EdBindings) | Named in the notices; the catalogue's licence fits ours |

## Order, when the user says build
0. Two short checks in the game with the user (an added file, the switch) and one on vJoy buttons above 32; nothing is built for it.
1. Spec (a new map page 15 and the changed statements), shown to the user.
2. Step 1 with a contract first: loader and owner; QML module, host, "?" and list; Plugins menu and window; Elite reader with tables; binding, link and Undo; Map to vJoy pressing a hat direction and holding half an axis from a button (answer b and the half axis); tests that drive the real program with a small test plugin and a fake Elite folder; Help, guide and example. About 7 agents.
3. Build, full tests, installed, tried by the user.
4. Step 2 the same way: keybinds store and import; sticks and recommendations; Compare and Choose your controls; writing to Elite with Undo and History; tests; Help. About 6 agents.
It starts only after the Library configurations batch is finished: both touch Main.qml, the Library pieces and device_zip.

Tests never use the user's Elite folder: the plugin gets its folder from a setting, and test mode refuses the real one.

Effort: no timings for a plugin system. From the two nearest batches (sharing devices 86 min; Library configurations over 90 min) a rough guess: step 1 110-170 min, step 2 150-240 min, with build and install, without the in-game checks.

## Decided by the lead (small, reported to the user)
Loader in the drivers crate; plugin state in its own file, not in the settings table; imported keybinds in the plugin's own data folder; a turned-off or removed plugin leaves its bindings working; map page 15; help texts behind a "?" at most three sentences (the writing guide's two is for ordinary tooltips).

## Answers (user, 2026-12-19: "lets save that a feature we will implement", "2, a")
- The feature WILL be built, later, on the user's word. Not approved to start.
- A vJoy output that isn't ticked: the plugin ticks it and says so under "What will be added".
- Commands on a hat direction, for a button (user, 2026-12-19: "lets do 1b with this change"): b) teach Map to vJoy to press a hat direction from a button, as part of this feature (step 1), not as a separate feature. Options were a) show them with the reason behind the "?" and leave them to a hat (was recommended), b) this. Still planning only: nothing starts until the Library configurations work is finished and the user says build.

## Map to vJoy: a hat direction from a button (answer b)
- What: a Map to vJoy whose output is a hat gets a direction (one of the 8, set in its editor) and accepts a button: press sets that direction, release centres the hat. Today the hat target writes only from a hat (`map_to_vjoy.rs`, `if let InputValue::Hat(direction)`), so a button does nothing.
- Then the Elite plugin offers the 8 hat-direction commands in the user's file (power distribution, the four panels) for a button like any other command.
- To work out with the spec, not decided: what two buttons on directions of the same hat do at once (diagonal, or last wins); the property name and its default (none = today's hat-from-hat); the editor's look (picture first).
- Touches: Map to vJoy action (`actions/src/map_to_vjoy.rs`, its validity rule and `gmap_write` writer with a golden case), its editor QML, spec pages 05 (actions and editors) and 06 (runtime outputs), Help. Its own agent in step 1, beside the plugin agents; no files shared with them except the Elite plugin calling it.
- Effort: no timing data for this kind; rough guess 20-40 min of the step 1 batch, not counted in the 110-170 min above.

## Map to vJoy: half an axis from a button (user, 2026-12-19: "include the half axis command too")
- What: a Map to vJoy whose output is an axis gets a way for a button to hold one half of it: press moves the axis to that end (+ or -, set in its editor), release puts it back to the middle. Today `absolute` ignores a button and `relative` only ramps by `axis-scaling` per tick (`map_to_vjoy.rs`), so Elite's button command on half an axis (such as `Pos_Joy_RXAxis`; 1 in the user's file, more in Elite's presets) can't be sent faithfully.
- Then the Elite plugin offers those commands for a button too; together with the hat directions, every command on a vJoy control in the user's file can be offered.
- To work out with the spec, not decided: whether it is a new axis mode or a setting of the existing ones; whether the end is always full (+1/-1) or a chosen value; what happens when the same vJoy axis is also driven by a real axis or by the other half's button; the editor's look (picture first).
- Touches the same files as the hat change (Map to vJoy action, validity, `gmap_write` writer and golden case, editor QML, spec pages 05 and 06, Help), so the same agent does both.
- Effort: no timing data for this kind; rough guess 15-30 min more for that agent, on top of the hat change's 20-40 min.
