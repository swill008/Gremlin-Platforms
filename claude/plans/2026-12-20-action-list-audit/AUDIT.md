# Action list audit (to-do 214): what exists, what is missing, how to split it

Agent ACTAUDIT, 2026-12-20, 12:02 to about 12:12. Read-only: no program or test code changed, no cargo.
Question (user 2026-12-20, to-do 214): every button, menu item and link should have an API action, declared by the piece itself (id + arguments); `action.list {window}` and `action.run {window, action, args}`; a guard test that fails on any control without an action; data calls stay separate.

How the counts were made: a small brace-aware scan (script kept only in the scratchpad, not in the repo) over every `.qml` file under `qml/`, `action_plugins/`, `plugins/` and `theme/`. It counts elements by QML type name (Button, ToolButton, IconButton, DangerButton, JGToolButton, ConfigSectionButton, TesterButton, TabButton; CheckBox, Switch, RadioButton, CompactSwitch, IconCheckBox, TesterSwitch; ComboBox, SpinBox, Slider, TabBar and the JG/Tester/Label variants; MenuItem, ThemedMenuItem, Action, DropdownRow; MouseArea, TapHandler; Shortcut) and counts one as "named" when `objectName:` is set directly in that element. Limits (unverified effects): an element inside a Repeater or delegate is counted once but exists many times at run time; an `objectName` set from outside (a parent binding) is not seen; a MouseArea or TapHandler is counted whether or not it does anything (the real "links that act" are a subset, not counted exactly); the root element of a component file such as `IconButton.qml` is counted as a control although it is a definition, not a use; menu items written in JavaScript (not as QML elements) are not in the QML counts and are listed separately in section 2.

## 1. How the control API reaches the UI today

Files: `claude/control-api-reference.md` (2,757 lines, 149 headings; generated reference), `claude/program-map/13-control-api.md` (414 lines; spec S1-S113 and decisions).

| Path | What it does | Where | How it finds the thing |
|---|---|---|---|
| `commands`, `command.run {id}`, `window.open` | Runs a menu command by id as a click would. S17: only main-window commands (owner "main") and plugin commands (owner "plugins", S57); another window's command is "No command called ..." | List declared in `qml/main_commands.js` `commandList()`; registered by `Commands.defineAll(MainCommands.commandList(), "main")` at `qml/Main.qml:254`; bridge `_apiCommandList` / `_apiRunCommand` at `qml/Main.qml:204-217` (filter on owner); plugin ones at `qml/Main.qml:1382-1393` | by id |
| `window.list`, `window.open`, `window.close`, `window.read {details}`, `window.find`, `window.screenshot`, `window.popups`, `menu.read` | Reads windows, popups and menus | Rules `native/crates/ui/src/window_plumbing/tools.rs` (2,383 lines, Qt-free); Qt side `native/crates/ui_shim/src/window_tools.cpp` (1,144 lines) | class bits by Qt class name (`kClasses` at `window_tools.cpp:62`: QQuickAbstractButton, MouseArea, TextInput, TextEdit, Text, SpinBox, Loader, ComboBox, Slider, TabBar, PopupItem, Flickable) |
| `window.press {window, button}` | Presses a button or check box (queued, so a dialog does not hold the reply) | `tools.rs:1025` `press_call`: `cw::pick(tree.root, wanted, [Button, Check], ...)`; refuses a turned-off item | the argument is the item's **objectName or its shown text** (spec: "its text or objectName"); several matches give an error asking for an objectName (`tools.rs:174-225`) |
| `window.type {window, field, text}` | Types in a field and checks it kept the text | `window_tools.cpp` (section "window.close, window.press, window.type", line 852) | field objectName or placeholder/label text |
| `window.set {window, item, value}` | Sets a combo box, spin box, slider or tab bar through the control's own "user changed it" signal (S44) | `tools.rs` | item objectName |
| `window.click {at}`, `window.drag`, `window.key {keys, item?}`, `window.scroll`, `window.resize` | Raw mouse and keyboard events inside the program's own Qt window queue (S38-S41) | `tools.rs`, `window_tools.cpp` | an item by objectName or a point; window by shown title |
| `test.answer_dialog`, `test.fire_timers`, `test.*` | Test mode only: answer file/folder/print dialogs, fire timers, plug devices | `native/crates/app/src/test_mode.rs` | n/a |

Facts that matter for the action list:

- The API has **two** ways into a control: the menu command id (declared, stable, 47 `id:` entries in `qml/main_commands.js` today; the spec text still says "45 today", S17, which is the owner-"main" list shown to clients: unverified why the two differ, probably the two with `menu: false` / `palette: false`) and the **objectName-or-text search** (`window.press`, `window.set`, `window.type`). Nothing else is declared. Anything without an objectName is reached by shown text, which breaks when the text changes, is translated, repeats, or is an icon (S14 says a MouseArea counts as a button only with an objectName).
- `window.read` rows can miss a control's accessible name and a label beside a field (open gap CTL-READ-LABELS, spec page 13 section 10).
- Existing guards: `native/crates/app/tests/control_api_guard.rs` (every registered call has a spec line and an MCP tool; source-only, no Qt) and `native/crates/app/tests/window_audit.rs` (starts the built program, opens every window the command list reaches, reads each, fails on QML warnings, NaN or zero-size items). Neither checks that a control has an id or name.

## 2. Inventory per window and page (counts from the code)

Whole `qml/` folder: 203 `.qml` files (137 contain at least one counted control) plus 40 `.js` files.

| Kind | Count | With objectName |
|---|---|---|
| Buttons (all Button types) | 327 | 175 |
| Check boxes, switches, radio buttons | 136 | 85 |
| Combo boxes, spin boxes, sliders, tab bars | 66 | 37 |
| Menu items and Actions (QML) | 143 | 23 |
| **Controls that act (sum of the four rows)** | **672** | **320 (48 percent)** |
| MouseArea / TapHandler (clickable text, cards, links: only some act) | 128 | 13 |
| Menu / ThemedMenu / ContextMenu containers | 63 | 17 |
| Shortcut elements (keyboard-only actions) | 97 | 0 |
| Menu items that already name a menu command id (`ThemedMenuItem { command: ... }`) | 43 (all in `qml/Main.qml`, the menu bar) | not needed |
| QML Confirm questions (`Confirm.ask`, `qml/confirm.js`) | 50 calls in 29 files | |

By group (the files in each group are the ones the scan assigned; "named" = objectName set on the control; "command id" = the menu item already runs a menu command; reachable without layout knowledge = has a command id or an objectName):

| Group (window or page) | Files | Buttons / checks / inputs / menu items | Controls | Named | Command id | Reachable without layout knowledge | MouseAreas (named) | Shortcuts |
|---|---|---|---|---|---|---|---|---|
| 1 Main shell and Home (Main.qml menu bar, Status page and cards, Xbox cards, undo bar, What's New banner) | 17 | 33 / 2 / 1 / 46 | 82 | 19 | 43 | 62 (43 + 19) | 19 (3) | 4 |
| 2 Binding pages (Device Bindings, Logical Device, Keyboard, OSC page and tabs, find bar, tree, appearance panel, action pane and selectors) | 29 | 57 / 55 / 15 / 1 | 128 | 64 | 0 | 64 | 23 (0) | 9 |
| 3 Device Mapping Editor, Rig editor panels, Print/Export, Sensitivity window | 11 | 28 / 14 / 9 / 60 | 111 | 45 | 0 | 45 | 42 (5) | 51 |
| 4 Device Library, Device Pack, imported setup, Reset Devices | 20 | 25 / 18 / 15 / 21 | 79 | 49 | 0 | 49 | 9 (1) | 10 |
| 5 Options and settings pages (Options, Option* rows, Profile settings, Script Manager, Screen Saver Mode) | 15 | 34 / 12 / 7 / 0 | 53 | 40 | 0 | 40 | 1 (0) | 0 |
| 6 Setup and driver windows (Calibration, Module Setup, Output module, HidHide, Xbox Setup, Drivers, Auto Mapping Tool, Manage Modes) | 9 | 62 / 16 / 9 / 2 | 89 | 33 | 0 | 33 | 3 (2) | 12 |
| 7 Viewers, diagnostics, search, history, help, updates (vJoy Viewer, Input Tester, Live Log, Health, Search, History, Help, Update, Save Diagnostics, What's New) | 22 | 76 / 16 / 8 / 13 | 113 | 66 | 0 | 66 | 28 (2) | 10 |
| 8 Plugins window (`qml/WindowPlugins.qml`) | 1 | 1 / 0 / 0 / 0 | 1 | 1 | 0 | 1 | 2 (0) | 0 |
| 9 Shared components and dialogs (IconButton, DangerButton, ConfirmDialog, ErrorDialog, ...) | 13 | 11 / 3 / 2 / 0 | 16 | 3 | 0 | 3 | 1 (0) | 1 |
| **qml/ total** | **137** | **327 / 136 / 66 / 143** | **672** | **320** | **43** | **363 (54 percent)** | **128 (13)** | **97** |

Notes on the table:

- "Reachable without layout knowledge" counts only controls that have a stable handle (command id or objectName). The other 309 (46 percent) can be reached only by their shown text or by `window.click` at a point or an item found by layout, which is what the user wants to remove. Group 3 (Device Mapping Editor) has 60 menu items but only 9 named; its Insert/Arrange/Format/Edit menus are not QML items but a command list in JavaScript (below), so they are partly reachable only through the menu path.
- The Device Mapping Editor already has its **own** command table: `qml/rig_commands.js` (882 lines; `list(ed)`, `enabled(ed, id)`, `whyDisabled`, `run(ed, id)`, `info`, `applies`, `repeat`): 80 `_c("...")` lines plus ids generated from the shape, line, box and "around" tables, plus the Edit commands (`_EDIT`). It is a second per-window registry with ids, enabled rules and a runner, but the control API cannot reach it (S17 limits `command.run` to the main window's commands). Its right-click menu (`qml/rig_menu.js`, 1,044 lines) is built in JavaScript; the standard list context menu is built in `qml/control_menu.js` (259 lines) and used by Device Bindings, Logical Device, Keyboard and OSC pages (ContextMenu elements: OscPage 3, LogicalPage 2, KeyboardPage 2, DeviceBindingsPage 2, and one each in XboxPadCard, WindowPlugins, WindowDeviceLibrary, VkbRigEditor, StatusPage, StatusCard).
- Action-plugin editors (`action_plugins/*/*.qml`, loaded inside the Device Bindings page when an action is opened, not their own windows): 24 files; 18 buttons (3 named), 33 check boxes (0 named), 37 combo/spin/slider/tab (5 named), 4 menu items (3 named), 6 mouse areas (5 named). Controls 92, named 11 (12 percent). The Macro editor alone is 1 button / 8 checks / 11 inputs, none named.
- Theme styles (`theme/GremlinStyle`, `theme/Gremlin`): 52 style or base components, all definitions, none named, nothing to declare there. The ThemedMenuItem component (`theme/Gremlin/Menus/ThemedMenuItem.qml`) already has a `command:` property and "Listed in the window's command palette (Commands.defineFromMenu)", which is the existing hook for a declared item.

### Plugin windows (plugin_elite), separately

Files `plugins/elite-dangerous/ui/*.qml` (8 files) and `plugins/example/ui/Main.qml`; both plugins are loaded by the program's Plugins host and open their own windows (commands `plugin.open.<id>`, owner "plugins", S57).

| Plugin window file | Buttons | Checks | Inputs | Named |
|---|---|---|---|---|
| elite-dangerous/ui/Main.qml | 20 (14 named) | 5 (2) | 4 (2) | 18 of 29 |
| elite-dangerous/ui/ConflictsView.qml | 5 (5) | 0 | 0 | 5 of 5 |
| elite-dangerous/ui/InUseBox.qml | 3 (3) | 0 | 0 | 3 of 3 |
| elite-dangerous/ui/HardwareSection.qml | 2 (2) | 0 | 1 (1) | 3 of 3 |
| elite-dangerous/ui/MissingDevices.qml | 2 (2) | 0 | 0 | 2 of 2 |
| elite-dangerous/ui/SnapshotList.qml | 1 (1) | 0 | 0 | 1 of 1 |
| elite-dangerous/ui/CommandMenu.qml, CompareView.qml, PressPopup.qml | none counted | | | |
| example/ui/Main.qml | 5 (0) | 1 (0) | 0 | 0 of 6 |
| **Total** | **38 (27)** | **6 (2)** | **5 (3)** | **32 of 49 (65 percent)** |

The Elite plugin is already the best named code in the program (it was built with the control API in mind); the `example` plugin (a template people copy) has none, so it matters for a guard. Plugins also have their own calls (`plugins.call`, `plugins.list`, ...), so a plugin's actions could be declared in its `plugin.json` rather than in QML (unverified: not checked what `plugin.json` allows today). The existing guard `native/crates/app/tests/plugins_qml_guard.rs` is the place a "plugin control has an action" check would sit.

## 3. Existing patterns to build on

1. **`theme/Gremlin/Menus/commands.js` (226 lines, `.pragma library`)** is already a central command registry: `define(spec)`, `defineAll(specs, owner)`, `removeOwner(owner)`, `all()`, `get(id)`, `trigger(id)`, `withShortcuts()`; a spec has `id, text, group, shortcut, keywords, run, enabled, visible, checked, palette, owner`. The menu bar, shortcuts and Command Palette are all built from it, and owners already take their commands away when a page closes ("so a closing page can take its commands away"). This is the natural base: add an `args` declaration (name, type, required, choices) and a `window` (scope) to the spec, and let every window or page call `defineAll(list, ownerName)`. Today only `Main.qml` defines commands (two places, lines 254 and 1392); no other window does.
2. **`qml/main_commands.js`**: the model for "a list declared where the thing lives"; 47 commands with enabled and checked rules.
3. **`ThemedMenuItem { command: "id" }`**: a menu row that names its command; the guard idea "a menu item without a command is a gap" can start here (roughly 100 menu items, by subtraction 143 minus 43, in `Main.qml`, `DialogDeviceMappingEditor.qml`, `WindowDeviceLibrary.qml`, `DialogSearch.qml`, etc. that are `ThemedMenuItem` without `command:`).
4. **`qml/rig_commands.js`** (Device Mapping Editor): proves the per-window table works, including `enabled` and the reason a row is greyed (`whyDisabled`), which `action.list` should report as `enabled` + `reason`.
5. **`qml/confirm.js`** (`Confirm.ask(host, {title, text, undoable, action, onAccept})`, one open question per window): one place to make destructive actions answerable by an API argument.
6. **Rust side**: `native/crates/ui/src/window_plumbing/tools.rs` holds the call rules (Qt-free, with a `Seam` trait for tests) and `qml/Main.qml` holds a bridge (`Backend.setCommandBridge`, `_apiCommandList`, `_apiRunCommand`). `control_api_guard.rs` is the guard pattern to copy (source-only scan, fails when something new is added without its entry).

**Where the one owner sits (recommendation, not decided):** declaration and running in QML/JS (extend `commands.js`; the code that runs is the same code the click runs, so a click and an action cannot drift); the two calls `action.list` and `action.run` in Rust next to `command.run` (`window_plumbing/tools.rs` plus the bridge in `Main.qml`, generalised from "main window commands" to "commands of a named window"); the guard in Rust (`native/crates/app/tests/`), as two tests: (a) source scan, no Qt: every counted control type in `qml/**`, `plugins/*/ui/**` and `action_plugins/**` carries an action id (a new property such as `actionId:`, or a `command:`), or is on a short exemption list with a reason; (b) live, in the `window_audit.rs` style: for each window, `window.read` items that act appear in `action.list`. This keeps one list (the user's wording) and removes any second hand-written table. Changing `commands`/`command.run` S17 ("any menu command by id", only main) is a spec change: it needs the user's word first (change control).

## 4. Risks

- **Dialogs and confirmations.** 50 `Confirm.ask` calls in 29 files (`qml/confirm.js`); one question per window at a time, a second ask returns null. An action that opens a question needs an agreed rule: either `action.run` returns "asked" and a second action answers (`confirm.accept` / `confirm.cancel`, declared by ConfirmDialog), or `action.run` takes `confirm: "accept"|"cancel"|"ask"` (default `ask`, so a destructive action never runs by accident). File and folder dialogs: 2 `FileDialog`/`FolderDialog` elements in `qml`; `test.answer_dialog` already answers them in test mode only. The brief's example "binding output not found" is not a dialog in the code: it is a filter check box label in `qml/ControlFindBar.qml:175` (and a count piece in `qml/ControlTree.qml:276`), i.e. a normal check action; if a dialog by that name was meant, it was not found (unverified).
- **Destructive actions** (Delete, Clear, Clear Name, Remove, Reset Devices, Replace/Swap, Restore from History, Exit): the declaration needs a `destructive: true` flag and `undoable` (matches `Confirm.ask`'s `undoable`), so `action.list` shows them and the guard fails a destructive action with no flag. `file.exit` already exists as a command, so the API can end the program; the same permission mode rules as `command.run` should apply (S104 closed two back doors; a new generic call must not reopen them: option.set on HidHide setup is refused today, and `action.run` on those controls must be refused the same way).
- **Needs a selection or an open page first.** Many controls act on "the selected row", "the open action", or exist only on one Device Bindings tab (Home, Device Bindings, Logical, Keyboard, OSC, Output View, Xbox Output View are pages of one window, `uiState.currentRoom`). Actions need `enabled` + `reason` in `action.list` (as `rig_commands.js` `whyDisabled`) and a clear error when a selection is missing; selection itself is a data call or an action argument (`row`, `key`), which is a design choice for the user (listed under decisions, section 6).
- **Windows created on demand.** Tool windows are built by `openTool` / `openToolWith` in `qml/helpers.js` (tracked in `qml/window_registry.js`), Module Setup by `Main.qml`, plugin windows by the plugins host; 39 `Loader` elements; pages unload in the tray (`trayed`, `qml/Main.qml:196-200`). A closed window has no controls, so its actions cannot be listed from live objects: either `action.list {window}` opens it first (like `window.open`, which is `wait`-able) or the declaration lives in a static file per window that is readable without opening it (better for the guard and for tools; a QML-side list is read only after the window loads). Open question for the design: static manifest vs live registry.
- **Popups and menus.** Context menus and the Command Palette are Popups; the 2026-12-13 audit found the palette could not be closed through the API in one case (`claude/audits/2026-12-13-window-audit.md`; since then S53 `window.list` popups and S81 `window.popups`, `menu.read` exist; unverified whether closed). A menu item action must be runnable without opening the menu.
- **Dynamic controls.** Delegates (rows in lists, device cards, per-plugin items, Library rows) are many per declaration: an action needs a row argument, so the declaration is "action + args", not "one id per button". 128 MouseAreas/TapHandlers, of which only some act, need a hand pass: a link is not a type, so a scan cannot enforce it; the guard must key off `onClicked` / `onTapped` handlers (which this audit's scan could not count reliably) or a marker.
- **Keyboard-only actions** (97 `Shortcut` elements, 51 in the Device Mapping Editor): these are actions too; most duplicate a menu item. Decide whether they get actions or are exempt.
- **Hardware and driver actions** (Drivers, HidHide, Xbox Setup, Calibration, Run/Stop): they touch drivers and devices; test mode refuses real ones (the Input Tester "real launcher called from a test" message). The action list must respect the same layer rule and the test-mode guards.
- **Change control.** This adds a generalised call set to page 13 and changes S4/S5/S17; it needs spec text, Help (control API reference regenerated), the map and tests in the same batch. The count of agents below assumes spec first.
- **Stability.** Action ids become public (tools and tests depend on them): rename rules and a "ids never change" test are needed; the 54 percent of controls that already have an objectName have names that were never reviewed as public ids (unverified how many are duplicated across windows).

## 5. Proposed split into agents

Contract first (lead, before any agent): the declaration shape (`id`, `text`, `window`, `args: [{name, type, required, choices}]`, `enabled`/`reason`, `destructive`, `undoable`, `confirm`), the two call signatures (`action.list {window}`, `action.run {window, action, args, confirm?, wait?}`), the id naming rule (`<window>.<area>.<verb>`, for example `device_bindings.row.delete`), the exemption list format, and the guard rule. One owner per file; the lead keeps `theme/Gremlin/Menus/commands.js`, `Main.qml` bridge and the Rust call files.

| Agent | Files (owner) | Job | Counts | Rough effort (no timing data for this exact work; closest kind in `claude/timings.md`) |
|---|---|---|---|---|
| A0 core (lead + one agent) | `theme/Gremlin/Menus/commands.js`, `qml/Main.qml` bridge, `native/crates/ui/src/window_plumbing/tools.rs` (+ shim), spec page 13, reference | Registry extended with args/scope; `action.list`/`action.run`; spec S114+ (after the user's go); MCP tool | 2 calls, ~6 files | no timing data; rough guess 15-25 min (agent feature, 3-8 min per agent, but a new call family with spec and MCP tool) |
| B1 Main shell | Main.qml menu items, Status page and cards, Xbox cards, banners | declare 82 controls (43 already have command ids: add window scope and args only) | 82 controls, 39 to name | no timing data; rough guess 5-10 min (agent fix/feature 3-8) |
| B2 Binding pages | DeviceBindingsPage, LogicalPage, KeyboardPage, Osc*, ControlFindBar, ControlTree, ListAppearancePanel, control_menu.js | 128 controls + 23 mouse areas + the shared context menu | 128 | no timing data; rough guess 10-15 min (feature; large) |
| B3 Action editors | `action_plugins/**/*.qml` (24 files), TriggerMode, InputBehavior, ActionPane/Selector | 92 controls, 11 named; args like `row`, `index` | 92 | no timing data; rough guess 8-12 min |
| B4 Device Mapping Editor | DialogDeviceMappingEditor, Rig* panels, rig_commands.js, rig_menu.js, PrintExportWindow, VkbRig*, SensitivityWindow | 111 controls, 42 mouse areas, 51 shortcuts, 80+ rig command ids to expose through the new registry | 111 + rig table | no timing data; rough guess 10-20 min (the largest and riskiest; canvas drags stay `window.drag`, not actions) |
| B5 Device Library and packs | WindowDeviceLibrary, Library*, DialogDevicePack, DialogImportedSetup, DialogResetDevices | 79 controls; destructive and confirm rules | 79 | no timing data; rough guess 6-10 min |
| B6 Options and setup windows | Options, Option*, ProfileSettings*, ScriptManager, Screen Saver Mode, Calibration, Module Setup, Output module, HidHide, Xbox Setup, Drivers, Auto Mapping, Manage Modes | 142 controls; hardware/driver guards | 142 | no timing data; rough guess 10-15 min |
| B7 Viewers, diagnostics, help | vJoy Viewer, Input Tester (`qml/tester/`), Live Log, Health, Search (`qml/search/`), History, Help, Update, Save Diagnostics, What's New, Plugins window | 114 controls | 114 | no timing data; rough guess 8-12 min |
| B8 Plugins | `plugins/*/ui`, plugin host, `plugins_qml_guard.rs` | 49 plugin controls (17 unnamed); decide manifest vs QML; example plugin as template | 49 | no timing data; rough guess 5-8 min |
| T1 Guard tests | `native/crates/app/tests/` (new `action_guard.rs`, extends `window_audit.rs`) | source-scan guard (every counted control type has an action id or an exemption) and live check (action.list covers window.read) | 2 tests | no timing data; rough guess 8-12 min |
| T2 Test updates | tests that press by text or point | switch existing window/journey tests to `action.run` where an id now exists (sweep, not a rewrite) | (not counted) | no timing data; rough guess 10-20 min |
| D1 Spec, map, Help, reference | `claude/program-map/13-control-api.md`, other pages' section 11, `claude/control-api-reference.md`, Help | spec lines before code; map counts | | docs agent: 3-8 min (timings.md agent docs) |

Ten agents at the same time is the cap; B1-B8 plus T1 and D1 is 10 after A0 finishes its contract. Order: D1 + A0 first (spec, user's answer to the questions in section 6), then B1-B8 and T1 in parallel, then T2 after B groups merge. Left out: one agent per window inside a group (too many shared files, such as `control_menu.js` and the registry); the Rust call and registry work stays with A0 because both sides must change together; no work on the Rust-side windows (none are QML-free; tray menu in `window_plumbing/tray.rs` is a Rust menu, not counted here: unverified how many items it has).

End-to-end rough guess: A0 + D1 about 20 min, then the B groups in parallel about 15-20 min (limited by B4), then guard fixes, the batch build, tests and lead checks (timings.md: batch end to end is agents + lead checks and map about 5 min + quick tests + commit, plus one warm batch build per the Rust-builds-in-batches rule). No timing data exists for a change touching this many QML files, so treat it as a guess, not a quote.

## 6. Questions the user should decide (planning only; nothing started)

1. Where do declarations live: a static list per window that can be read without opening the window, or a live registry filled when the window loads (section 4, windows created on demand)? Recommendation: a live registry on top of `commands.js` for QML pieces plus `action.list {window}` opening the window first; a static manifest only if the guard needs it.
2. Does this change spec S4/S5/S17 ("commands lists only the main window's commands")? It must; the user's answer goes into the spec before code.
3. Do keyboard-only `Shortcut` elements (97) and canvas drags (Rig editor, curve handles) get actions, or stay exempt with `window.key` / `window.drag`?
4. How are destructive actions run: default `confirm: "ask"` that opens the question, or the API passes a flag that answers it?
5. Selection: do row actions take the row as an argument, or is selection a separate action?
6. Plugins: actions declared in `plugin.json` or in the plugin's QML?

## 7. The user's answers (2026-12-20, "all as recommended")

1. A live list built on `theme/Gremlin/Menus/commands.js`: each window adds its actions when it loads; `action.list {window}` opens a closed window first.
2. `commands` / `command.run` stay for the main menu; `action.list` / `action.run` are added for every window; 13 S4, S5 and S17 are updated to say so (at the start of the build, before code).
3. A shortcut that does what a button does reuses that button's action; a drag that sets a value gets an action with the value as an argument; `window.key` / `window.drag` stay for testing the key or drag itself.
4. Destructive actions: `action.run` asks the same question a click would (a test answers it), unless the call passes `confirm: true`, which answers Yes in one step and is logged.
5. Row actions take the row as an argument (e.g. `{row: "EVO R Button 5"}`); selecting a row is also its own action.
6. Plugins declare their actions in their own window code, the same way as the program's windows; the example plugin gets names on all its controls.

Next: a plan with times (contract agent, 8 window groups, guard, test and docs agents) for the user's OK; building is for the next release (to-do 214). Open check: WINFIX saw a "1 binding output not found" box catch a press (screenshot), while this audit found that text only as a filter check box (`ControlFindBar.qml:175`); settle it in the plan.
