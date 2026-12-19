# Study S-MENU: right-click menus and the "Press a control" popup for plugin windows (gripe 8)

Read-only study, 2026-12-19, worktree `E:\RustBuild\wt\plg-merge` (branch `plugins/base`). Nothing was edited.

## 1. How the program's shared right-click menu works

- **The menu is a QML module, not a context property or singleton.** `theme/Gremlin/Menus/ContextMenu.qml`
  (a `Popup`) is in the QML module `Gremlin.Menus` (`theme/Gremlin/Menus/qmldir`, `ContextMenu 1.0`).
  Any QML file imports it with `import Gremlin.Menus` (or `as Menus`). The engine already has `theme/` on
  its import path (`engine_create(import_paths…)`, `ui_shim/src/app.cpp:203`). There is no Rust or C++
  registration to add.
- **`MenuModel` is also in that module**, as a `.pragma library` JS file: `MenuModel 1.0 menu_model.js`
  (`Commands 1.0 commands.js` beside it). Builders: `MenuModel.menu(kind, title, quick, sections, header)`,
  `.section(key, title, items)`, `.action(text, run, enabled, {danger, hint, keepOpen, tip, shownOff})`,
  `.toggle`, `.pick`, `.number`, `.entry`. Null rows and empty sections are dropped. Rows with `enabled:
  false` are hidden unless `shownOff: true` (that keeps a greyed row visible and its `tip` shows why),
  which is exactly what the "Rebind in Elite… (greyed, Comes in a later version)" row needs.
- **Use:**
  ```
  ContextMenu { id: _menu; build: function() { return MenuModel.menu("kind", "Title", [rows…], [sections…]) } }
  _menu.openAt(item, x, y)      // point in item's coordinates
  ```
  `build` is called on each open and after each choice. It opens at the pointer, flips and goes to a second
  column near the window edge, and Up/Down/Enter/Esc work. `closePolicy` is `CloseOnEscape |
  CloseOnPressOutside`, so Esc closes the menu first. The menu reopens the last-used section per `kind`.
  A menu with only `quick` rows (no sections) is a plain list, so the three approved menus need no sections.
- **Trigger pattern** (`InputViewerCard.qml:76,329`): a `MouseArea { acceptedButtons: Qt.RightButton;
  onClicked: (mouse) => { remember what was clicked; _menu.openAt(area, mouse.x, mouse.y) } }`. The clicked
  thing is stored in properties the `build` function reads (`_menuTitle`, `_menuKey`, …).
- **`qml/control_menu.js`** is not needed here. It is the four list pages' shared builder
  (`standardMenu` for Device Bindings, Logical Device, Keyboard, OSC: Undo/Redo, Group, Order rows, Row,
  Appearance…). It imports `helpers.js` (program-only: `mainWindow()`), so it is not for plugin windows.
  Its two reusable ideas: `findUsesItem`/`openSearch` (calls `Helpers.mainWindow().openSearch(text)` ->
  the main window's Search), and the `ControlMenu.actionMenu` shape. Pages with simple menus (`LibraryButtons`
  "More", `InputViewerCard` chip menu, `DialogManageModes`) build `MenuModel.menu(...)` directly.
- **No program objects inside the menu pieces.** `ContextMenu.qml`, `MenuSurface.qml`, `MenuRowBackground.qml`,
  `menu_model.js`, `commands.js` use none of `backend`/`uiState`/`signal`/... (searched). They need
  only `Gremlin.Style` tokens (`Style.menu*`, `Style.dp`, `Style.iconFont`), which a plugin window already imports.

## 2. Can a plugin window use it? Yes, today, with no change

- `engine_open_plugin_window` (`ui_shim/src/app.cpp:323`) makes the window with `QQmlComponent(e, file)` in the
  **same engine** and a child `QQmlContext` that adds `plugin` and shadows only `backend`, `uiState`, `signal`,
  `windowTrace`, `memoryRelease`, `devicePhotoMaker` with null. Imports (`Gremlin.Menus`, `Gremlin.Style`,
  `Gremlin.Shared`) are resolved by the engine, not the context, so they work in a plugin window.
- **Proof that it already works:** `Gremlin.Shared` contains `LibraryButtons` (`qml/LibraryButtons.qml`), which
  does `import Gremlin.Menus` and uses a `ContextMenu` + `MenuModel.menu` for its More menu; the Elite plugin
  window and the Plugins window already use it. So `Gremlin.Menus` is reachable from plugin windows and the
  guard has no rule against it.
- **The guard** (`native/crates/app/tests/plugins_qml_guard.rs`) enforces only:
  1. `"?"` / `'?'` drawn in no QML file but `qml/HelpMark.qml` (scans `qml`, `theme`, `plugins`).
     So the new popup/menu must not draw a "?"; use `HelpMark` if a question mark is wanted.
  2. `theme/Gremlin/Shared/qmldir` lists exactly the 14 contract pieces (`const SHARED` list; test
     `shared_module_lists_the_contract_pieces_and_they_stand_alone`), each file exists, type name equals file
     name, and none of them uses `backend`, `uiState`, `signal.x`, `windowTrace`, `memoryRelease`,
     `devicePhotoMaker`. It does not look at imports, so importing `Gremlin.Menus` is allowed.
  Nothing forbids a plugin from importing `Gremlin.Menus` directly.
- **Two ways to get it, cleanest first**

  **A (recommended): import `Gremlin.Menus` directly, no new shared pieces, no guard change.**
  Elite's `ui/Main.qml` adds `import Gremlin.Menus`, a `ContextMenu` per menu and `MenuModel` rows.
  The `plugin` bridge supplies the data (`plugin.call`, `linkedBindings`, ...). Nothing else changes.
  Menu actions that need the program (Find uses…) go through the bridge (below). Cost: each plugin
  repeats the small trigger code. Fits the contract: "the pieces of the program a plugin's window may use"
  already includes the Gremlin.Menus module through `LibraryButtons`.

  **B: add shared pieces to `Gremlin.Shared`** so every plugin gets the same behaviour: a
  `PluginMenu.qml` (a `ContextMenu` with the plugin-window defaults: `parent` the window overlay,
  `openAt` helper, `rows` property) and a `PressPopup.qml` (section 3). Needed changes:
  1. New files `qml/PluginMenu.qml`, `qml/PressPopup.qml` (each `import Gremlin.Menus`, `Gremlin.Style`; no
     program objects).
  2. Two lines in `theme/Gremlin/Shared/qmldir`: `PluginMenu 1.0 ../../../qml/PluginMenu.qml`,
     `PressPopup 1.0 ../../../qml/PressPopup.qml`.
  3. `plugins_qml_guard.rs`: grow `const SHARED: [&str; 14]` to `[&str; 16]` with the two names
     (the test compares the qmldir list to it exactly). Also CONTRACT.md section 5's list and
     the program map page (a guard `test_program_map_covers_files` needs new `qml/` files on the map).
  4. No ui_shim, Rust bridge or context change.
  The shared `ContextMenu` itself should not be copied: `PluginMenu` would only wrap it.
  B is worth it only if the second plugin needs it. Today only Elite has windows with menus, so choose A for the
  first build and promote to B when a second plugin wants it (cheap: moving code).

- **Things a plugin menu cannot do by itself (need the bridge, not the menu):**
  - *Find uses…*: `ControlMenu.openSearch` calls `Helpers.mainWindow().openSearch(...)`; plugin windows have no
    `Helpers`. Need a bridge method (e.g. `plugin.findUses(text)`) that the host answers by opening the main
    window's Search with the text (the same `openSearch` the pages call). Not present in `plugin_bridge.rs`
    (searched: the bridge has `call`, `pressControl`, `cancelPress`, `previewBindings`, `addBindings`, `undo`,
    `linkedBindings`, `modes`, `vjoyDevices`). **To add:** a bridge slot plus a port method in `plugins_port.rs`.
  - *Go to Binding*: same, needs a bridge method that selects the binding in the main window.
  - *Copy Name / Copy Key*: no bridge needed if a small QML `TextEdit` trick (`selectAll(); copy()`) is
    used, but a bridge `copyText` is cleaner. A test must keep the clipboard safe (memory rule "Qt tests
    assert offscreen").
  - *Send Once* (send the key once): goes to the plugin's own code via `plugin.call`.
  - *Remove Binding*: `plugin.call`/host port (there is `undo` and `linkedBindings` today, no remove).
  The menu rows are only labels + `run` callbacks; every program-side action is a bridge method.

- **Esc and the plugin window.** `EscapeCloses` (`qml/EscapeCloses.qml`) is a `Shortcut { sequences:
  [StandardKey.Cancel]; onActivated: host.close() }` and Elite's `Main.qml:38` uses it. Its own comment says an
  open menu or list closes first; `ContextMenu` has `CloseOnEscape`. That is Qt's popup-claims-Escape rule for
  shortcuts; it is the established pattern here, and a test must prove Esc on an open menu leaves the window open.

## 3. Existing popups that wait for a press, and Esc conventions

| Where | What it is | Esc |
|---|---|---|
| `qml/InputListener.qml` (shared, Backend `InputListenerModel`) | `Popup` (dim, modal, `closePolicy: Popup.NoAutoClose`) with a label "Press a key or button. Hold Esc to stop." + the heard input + a **Cancel** button; a state machine enables the listener while the popup is open; closing ends listening | **Hold Esc 1 s** (the listener's own Esc timer, `input_listener.rs`); a plain Esc is recorded as a key |
| `qml/KeyboardPage.qml:508` (`_listen`) | the same shape for Add Key: "Press a key. Hold Esc to stop." + Cancel | hold Esc |
| `qml/DialogSearch.qml` Listen (`toggleListen`, `escapePressed()`) | a toggle button; "Esc stops listening." line | Esc stops listening first, then clears the box, then closes the window; `leaveTextOnEscape` property makes the window own Esc |
| `qml/OscAddDialog.qml` (`startListen`/`stopListen`) | a listen box inside the dialog | Esc via the dialog |
| Elite `ui/Main.qml:338-366,798-807,974` | no popup: the **Press a control…** button becomes **Cancel**; the bridge's `pressControl` / `cancelPress` | the window's `EscapeCloses` closes the whole window |

Two different listeners matter:
- The program's pages use `InputListenerModel` (Backend), which hears **keys** too, so a plain Esc is a key and "Hold Esc"
  is the stop.
- The plugin bridge listens for `["axis", "button", "hat"]` only (`plugin_bridge.rs:292`), so a keyboard Esc is **not**
  heard by it. A plain Esc can therefore be a normal QML key and cancel at once, as the user asked ("Esc to cancel").
  Hold-Esc is not needed. A joystick that sends Esc is not heard either (keys are not listened for).
  `pressControl` is refused while the profile runs (`press_refused`).

**Proposed `PressPopup`** (new, in `Gremlin.Shared` if B, or inline in Elite's `Main.qml` if A):
- `Popup`: `modal: true`, `dim: true`, `anchors.centerIn: Overlay.overlay`, `focus: true`,
  `closePolicy: Popup.CloseOnEscape` (not `NoAutoClose`, so Esc closes it, as every popup), no outside-click close
  (a click outside shouldn't cancel mid-press; optional).
- Text: **Press a control…** (title) and a smaller line **Esc to cancel** (user, 2026-12-19). It is the window
  styling; no "?" (guard), no Cancel button needed (Esc and a small × or Cancel are optional).
- `onOpened: plugin.pressControl()`; `onClosed: plugin.cancelPress()`; on `controlPressed` it calls its owner
  with the control and closes itself (calling `cancelPress` again is harmless, `cancel_press` takes the listener
  out if present). Show `press_refused` text in the popup (running profile) or close and show the reason.
- Esc handling: the popup is modal and takes focus, and `CloseOnEscape` closes it; the window's `EscapeCloses`
  shortcut must not also fire. A test must prove the window stays open after the Esc that closes the popup
  (same assertion as for the menu).
- The popup replaces the **Press a control…**/**Cancel** buttons' wait state (Main.qml `_pressFor`), so the
  existing `startPress(purpose)` / `cancelPress()` / `_pressed(c)` stay as the owners, and the popup is only the
  view of `_pressFor !== ""` (`visible` bound to it; Esc/close calls `cancelPress()`).
  Reuse for **Bind Control…** (now) and **Rebind in Elite…** (step 2, with a different message such as
  "Press a key…", the popup takes `title` and `purpose` properties).

## 4. Plugins window (`qml/WindowPlugins.qml`, a normal program window)

- Imports already include `Gremlin.Backend`, `Gremlin.Menus` (line 11), `Gremlin.Style`; `Commands` is used (line 120).
  `MenuModel` is `Gremlin.Menus`'s JS singleton (`MenuModel.menu(...)` as in `OscPage.qml`; add no import).
  So no new import: `import Gremlin.Menus` is there.
- The list: `ListView { id: _list }` (line 205), the delegate `Rectangle { id: _row; … HoverHandler; TapHandler }`
  (lines 221-296) with `readonly property var info`. The row's existing `TapHandler` picks the row.
- **Change (all in `WindowPlugins.qml`):**
  1. Add a `TapHandler { acceptedButtons: Qt.RightButton; onTapped: (point) => { _list.currentIndex = _row.index;
     _list.forceActiveFocus(); _win._menuInfo = _row.info; _menu.openAt(_row, point.position.x, point.position.y) } }`
     inside the delegate (a right click picks the row first; the left-button `TapHandler` is unchanged. The default
     `acceptedButtons` is left button only, so the two do not conflict).
  2. Add `property var _menuInfo: null` and the menu: `ContextMenu { id: _menu; build: function() { var i = _win._menuInfo; return i ? MenuModel.menu("plugin", i.name, [ … ]) : MenuModel.menu("plugin", "", []) } }`
     with the rows the user approved:
     - **Settings** `-> _win.openIt(i)`, enabled `i.state === "on"`, `{shownOff: true, tip: "Turn the plugin on first."}`
       (the same as the button's tip; and the button is renamed Settings in gripe 1).
     - **Enable** / **Disable**: `i.state === "on" ? MenuModel.action("Disable", () => _win.turnOff(i)) : MenuModel.action("Enable", () => _win.turnOn(i), i.state !== "needsUpdate", {shownOff: true, tip: "This plugin needs an update before it can be enabled."})`
     - **Open Plugin's Folder**: needs a per-plugin folder open. `info.folder` exists; the model has
       `openPluginsFolder()` (all plugins). **To add:** `plugins.openFolder(pluginId)` (or reuse `open_local_folder(folder)` in `app.cpp:269` through a model method). Check `PluginsModel` (Rust, `native/crates/ui/…plugins_model*`) before adding.
     - **Remove…** `-> _win.removeIt(i)`, `{danger: true}`.
  3. Rows and the button bar use the same functions (`openIt`, `turnOn`, `turnOff`, `removeIt`), so there is one
     owner for each action (the "one way in" rule noted at line 119).
  4. Esc: the window uses `EscapeCloses`; the `ContextMenu` closes first on Esc.
- The menu rows duplicate the button bar's `items` (lines 489-499). To keep one definition, make a function
  `_win._actions(info)` returning `[{id, text, enabled, tip, kind}]` that both `LibraryButtons.items` and the menu
  read (menu: `MenuModel.action(a.text, () => _win._do(a.id, info), a.enabled, {shownOff: true, tip: a.tip, danger: a.kind === "danger"})`). That keeps the two lists from drifting.

## 5. Elite window: the command row and the group heading

- Elite's `ui/Main.qml` imports `Gremlin.Shared` + `Gremlin.Style`; it needs `import Gremlin.Menus` (A) or the shared
  `PluginMenu` (B). The rows (`FoldingList` from Gremlin.Shared) are the command list; check `qml/FoldingList.qml`
  for where the row and heading delegates are built and how a right click can reach them (a `rowComponent` or a
  signal like `rowRightClicked`). If it has none, a small addition to the shared `FoldingList` (one signal
  carrying the item and the pointer position) is the one shared change; the guard does not forbid that.
  (Not read in this study: `FoldingList.qml`, and Elite's list delegate around `Main.qml:600-780`. Check before building.)
- **Command row menu** (user 2026-12-19): *Map to Control… / Bind Control…* (opens the **Press a control…** popup;
  the **Map to Control…** wording follows gripe 9, now **Press to Bind Control**), *Find uses…* (bridge), *Go to
  Binding* (only when mapped; bridge), *Remove Binding* (only when mapped; bridge), *Send Once*, *Copy Name*,
  *Copy Key*, *Rebind in Elite…* (greyed with `{shownOff: true, tip: "Comes in a later version"}`).
  Use `enabled` flags + `shownOff` for the greyed row; the mapped-only rows are `null` (dropped) when unmapped.
- **Group heading menu:** *Open All*, *Close All*, *Close Other Groups* (act on the `FoldingList`'s open state;
  needs the list's open-state API; read `FoldingList.qml` first).

## 6. What must change (summary by owner)

| Owner / file | Change | Needed for |
|---|---|---|
| `qml/WindowPlugins.qml` | right-click `TapHandler`, `_menuInfo`, `ContextMenu` with Settings, Enable/Disable, Open Plugin's Folder, Remove…; one `_actions(info)` shared with the buttons | Plugins window menu |
| `PluginsModel` (Rust, ui crate) | `openFolder(pluginId)` (open that plugin's folder) | Open Plugin's Folder |
| `plugins/elite-dangerous/ui/Main.qml` | `import Gremlin.Menus`; command-row and group-heading `ContextMenu`s; `PressPopup`; the right-click handlers | Elite menus and popup |
| `qml/FoldingList.qml` (Gremlin.Shared) | maybe: a right-click signal on rows and headings (and Open/Close All API) | Elite menus |
| `plugin_bridge.rs`, `plugins_port.rs` | slots for Find uses… / Go to Binding / Copy text (and Remove Binding if the host has none) | menu actions that reach the main program |
| `qml/PluginMenu.qml`, `qml/PressPopup.qml`, `theme/Gremlin/Shared/qmldir`, `plugins_qml_guard.rs` `SHARED`, CONTRACT.md, program map | only if option B | shared pieces |
| Tests | Esc on a menu/popup leaves the window open; right click picks the row; the greyed row has its tip; the popup calls `pressControl` on open and `cancelPress` on Esc; guard test still green | |

## 7. Facts not verified (label, do not build on them)

- That Qt's `Shortcut` (`EscapeCloses`) does not also fire when an open `Popup` with `CloseOnEscape` takes the Esc.
  The comment in `EscapeCloses.qml` and `DialogSearch.qml` suggest it, but no test here proves it for a plugin
  window; write one.
- `FoldingList.qml` and `PluginsModel` internals (not opened).
- Whether the bridge has any slot beyond those found by search in `plugin_bridge.rs` (only the signal/slot lines
  at lines 16-80 and 265-325 were read).

Effort: no timing data for a menu-only QML batch; rough guess for the Plugins window menu alone: small (one QML file
plus one model method); the Elite menus and popup are the larger part (QML + 3-4 bridge slots + tests).
