# Action list contract (to-do 214): shapes, owners and the agent split

Agent ACTSPEC, 2026-12-20. Spec first: `claude/program-map/13-control-api.md` S115-S128 (S4, S5, S17, S15, S53 changed; decision D-13-ACTION-LIST; gap ACT-LIST) and `claude/program-map/15-plugins.md` S42. Every statement is "(not built yet: to-do 214)". The audit and the user's six answers: `AUDIT.md` (section 7). Nothing here is built.

Rules for every agent of this batch (pass them on): the change-control section of `.claude/CLAUDE.md` (spec first, a `Spec: 13 S1xx` line in each commit, map sections kept current), the "Temporary code has a removal plan" rule (TMP-n comment plus an entry in `claude/plans/rust-port-temporary-code.md`; code a change makes unused is deleted in that change; this design needs no temporary code), no artifacts, live logs through `tools/agent_log.py <AGENT>`, no cargo (the batch builder builds once), never `find` / `ls -R` / `grep -r` / `du` / `tree` from `/`, `/dev`, `/proc`, `/cygdrive` or a whole drive, worktrees and builds on E:. Each agent reports, per new test, why it fails on the old code.

## 1. The declaration API (`theme/Gremlin/Menus/commands.js`, `.pragma library`)

One registry, the existing one, extended. Today's functions (`define`, `defineAll`, `removeOwner`, `get`, `all`, `trigger`, `withShortcuts`, `search`, `defineFromMenu`) keep working for the menus and the palette. New functions:

| Function | What it does |
|---|---|
| `openWindow(win, key) -> token` | Called by a window in `Component.onCompleted`. `win` is the QML Window object (its `title` is read live, so a changing title is fine); `key` is the window's stable key (S120). Answers an owner token, e.g. `"w7"`. Several open copies of one window (two Device Mapping Editors) get separate tokens with the same key. |
| `closeWindow(token)` | Called when the window closes or is destroyed (`onClosing` and `Component.onDestruction`, whichever comes first; a second call does nothing). Removes the window and every action of the token and of its pages. |
| `defineActions(owner, specs)` | Adds a window's or a page's actions. `owner` is the token (window actions) or `token + "/" + page` (a page or an action editor loaded inside the window, e.g. `"w1/keyboard"`, `"w1/editor"`). Each spec becomes a record (below). Throws on a duplicate id inside one window. |
| `removeOwner(owner)` | Unchanged; a page or editor calls it with its own owner when it unloads. |
| `listActions(title, page) -> object` | For the bridge. Finds the open window whose title matches (casefold, as the window tools match titles); `page` shows that page first (main window). Answers `{window, key, actions: [record data]}` or `{error, code}` (`not_found`, `not_ready`). |
| `runAction(title, id, args, confirm) -> object` | For the bridge. Checks the id, the declared args (S122) and `enabled`; runs; answers `{ran: true, result?}`, `{ran: true, asked: "<question title>"}` (a question opened, S123), `{ran: false, reason}`, or `{error, code}`. |
| `windowKeys() -> [ {key, title, token} ]` | The open windows that declared actions (for the guard's live check and `action.list`'s "opens it first"). |

A spec (what a window writes; `run` is the same function the control's click calls):

```js
{ id: "library.delete",            // S120: <window>.<verb>[.<object>]
  text: "Delete",                  // what the control shows
  page: "",                        // optional: main window page key
  args: [ { name: "row", type: "string", required: true,
            about: "The device's shown name.", choices: function() { return [...] } } ],
  enabled: function(args) { return ... },   // optional, default always
  reason:  function(args) { return "Select a device first." },  // sentence when not enabled
  destructive: true, undoable: false,       // S123; destructive means its click asks a question
  checked: function() { return ... },       // on/off actions only
  shortcut: "Delete",                        // optional; a Shortcut element reuses the action (S125)
  run: function(args) { ... return result } // the click's own function
}
```

A record (what `action.list` answers per action): `{id, text, window (the key), page?, args: [{name, type, required, choices?, about}], enabled, reason?, destructive, undoable, checked?, shortcut?}`. `type` is one of `string`, `int`, `number`, `bool`, `choice` (with `choices`). `choices` and `enabled` / `reason` / `checked` are evaluated when listed.

Controls: the style controls (`theme/GremlinStyle/Button.qml`, `ToolButton.qml`, `TabButton.qml`, `RoundButton.qml`, `CheckBox.qml`, `Switch.qml`, `RadioButton.qml`, `MenuItem.qml`, `ItemDelegate.qml`) and the program's own control components that do not derive from them get two properties: `property string actionId: ""` and `property string noAction: ""` (the reason a control has no action, S127). A MouseArea or TapHandler that acts declares them inline (`property string actionId: "home.card.open"`). A `ThemedMenuItem { command: "id" }` already names its action. A control's handler calls its action rather than a copy of the code (`Commands.runAction` through the window's token helper, see below), so a click and an action cannot drift; a delegate passes its row (`{row: model.name}`).

Helper for windows (in `commands.js`): `runOwn(token, id, args)` runs one of the window's own actions from a click (no title lookup, no confirm flag), so `onClicked: Commands.runOwn(_actions, "library.delete", {row: model.name})`.

Questions (S123), `qml/confirm.js`: `Confirm.ask(host, opts)` gains `Confirm.autoYes(host)` (one-shot: the next `ask` on that window answers Yes at once and returns the title) and `Confirm.openTitle(host)` (the question open now, or ""). `runAction` with `confirm: true` sets `autoYes` before `run`, clears it after, and the bridge logs "answered Yes: <title>"; without `confirm`, it answers `asked` when `openTitle` is set after `run`. `confirm: true` on a record without `destructive` is `bad_args`. The program's message boxes (`ErrorDialog.qml`, `ConfirmDialog.qml`, `DismissibleDialog.qml`, `TextInputDialog.qml`) declare `property string popupKind: "message"` (S117) and their buttons' actions `message.yes`, `message.no`, `message.ok`, `message.cancel`, `message.save`, `message.discard` (as their buttons are) on the window that shows them; `DismissibleDialog` honours `autoYes` as Save is not Yes: its `autoYes` answers its first (default) choice, and the record says which.

Page and window keys (S120): `main` (menu commands keep their ids), pages `home`, `bindings`, `logical`, `keyboard`, `osc`, `outputView`, `xboxView`, the action editor inside Device Bindings `editor`; windows `library`, `devicePack`, `importedSetup`, `resetDevices`, `deviceMap`, `printExport`, `sensitivity`, `deviceMapOptions`, `options`, `profileSettings`, `scripts`, `screenSaver`, `calibration`, `moduleSetup`, `hidhide`, `xboxSetup`, `drivers`, `driverPrompt`, `autoMapping`, `modes`, `shortcuts`, `viewer` (vJoy Viewer), `tester` (Input Tester), `liveLog`, `oscMonitor`, `health`, `search`, `history`, `help`, `update`, `diagnostics`, `whatsNew`, `about`, `deviceInfo`, `plugins`; plugin windows `plugin.<pluginId>`. The message boxes use `message` (their actions are listed in the window they show in). An agent that finds a window not in this list picks a key by the same pattern and reports it.

## 2. The Rust side

| Piece | File (owner) | What |
|---|---|---|
| Calls `action.list`, `action.run` | `native/crates/app/src/shell/action_calls.rs` (new) | Registers both calls (S118, declared args S26: `window` text, `page` text optional; `action` text, `args` object optional, `confirm` bool optional, `wait` flag), registered from `shell/program.rs`'s block next to `ctl_calls::register`. Forwards to the main window's Backend rules as `command.run` does (`backend_call(p, "action_list" / "action_run", ...)`). The refusal list: calls `ctl_calls::is_displays_off_command` (made `pub(crate)`, and given the action ids too) in the one place both look up (S104, S118). Unit tests in the file's `tests` module with a fake backend. |
| Refusal list shared | `native/crates/app/src/shell/ctl_calls.rs` | `is_displays_off_command` becomes `pub(crate) fn is_refused_command(id)` covering command and action ids; `command_run` calls it as today. |
| Program registration | `native/crates/app/src/shell/program.rs` | one line: `action_calls::register(&api, parts)`. |
| Backend rules | `native/crates/ui/src/main_window/backend.rs` (+ `backend/tests.rs`) | `set_action_bridge(list_set, run_set)`, `action_bridge(host)`, `api_action_list(host, args)`, `api_action_run(host, args)`: argument checks, the JS bridge call, errors turned into `CallError` codes (`not_found`, `not_ready`, `bad_args`, `failed`); `api_calls()` lists four calls. |
| Qt bridge | `native/crates/ui/src/backend_model.rs` | `setActionBridge(list_fn, run_fn)` invokable keeping the two JS functions, as `setCommandBridge`; dispatch names `action_list`, `action_run`, `action_bridge`. |
| QML bridge | `qml/action_bridge.js` (new, code-behind for Main.qml) | `apiActionList(title, page)` and `apiActionRun(title, id, argsJson, confirm)`: call `Commands.listActions` / `runAction`, return JSON text. Main.qml adds exactly: `import "action_bridge.js" as ActionBridge` and, next to `backend.setCommandBridge(...)` (line 262), `backend.setActionBridge(ActionBridge.apiActionList, ActionBridge.apiActionRun)`; plus `_actions = Commands.openWindow(_root, "main")` in its `Component.onCompleted`. (Main.qml itself belongs to B1, which adds these lines.) |
| Window read fixes (S115-S117) and the `action` field (S127) | `native/crates/ui/src/window_plumbing/windows.rs`, `tools.rs`, `tools_tests.rs`, `native/crates/ui_shim/src/window_tools.cpp` | S115: keep a text row that has an objectName (both `read_items` and `detail_rows`); S116: `checked` only on check rows, `selected` only where the item has `selected` / `highlighted` / `current`, `value` only on value controls, `placeholder` only on fields; S117: `popupKind` from the Qt class (QQuickMenu `menu`, QQuickToolTip `tooltip`, QQuickDialog `message`, a ComboBox's popup `list`) else the popup's own `popupKind` property, else `popup`; also on `window.list` rows (S53) and `window.popups` (S81); `window.wait {popup}` accepts a kind; S127: every row gives `action` (the item's `actionId`, "" when none). |
| Clients | `native/crates/ctl/src/cli.rs` (+ its words/help files), `tools/gremlin_mcp/server.py`, `test/unit/test_gremlin_mcp.py`, `native/crates/app/tests/control_api_guard.rs` | `gremlin-ctl actions <window> [page]`, `gremlin-ctl action <window> <id> [json] [--confirm]`; MCP `gremlin_actions`, `gremlin_action_run` (destructive hint); the guard's list gets both calls. |

## 3. The guard (S127)

1. **Source scan** `native/crates/app/tests/action_guard.rs` (new; no Qt, no program start; the `control_api_guard.rs` / `plugins_qml_guard.rs` style). Walks `qml/`, `action_plugins/`, `plugins/*/ui/` and `theme/Gremlin/` (uses only; the files that define a control, `theme/GremlinStyle/*.qml` and each component's root element in its own file, are not uses). A brace-aware scan finds each element of a counted type: Button, ToolButton, RoundButton, TabButton, IconButton, DangerButton, JGToolButton, ConfigSectionButton, TesterButton, CheckBox, Switch, RadioButton, CompactSwitch, IconCheckBox, TesterSwitch, MenuItem, ThemedMenuItem, DropdownRow, Action; MouseArea and TapHandler only when the element has an `onClicked`, `onTapped`, `onPressed`, `onDoubleClicked` or `onReleased` handler (a link that acts). Each must contain, directly in its own block, `actionId:` (a non-empty string literal, or a binding for delegates), `command:` (a menu item), or `noAction: "<reason>"` with a reason of at least three words. Fails listing `file:line type`. A second test checks every literal `actionId` / `command` follows S120's pattern (`^[a-z][A-Za-z0-9]*(\.[a-z][A-Za-z0-9]*)+$`) and that the same id is not declared by two windows. A third test reads `native/crates/app/tests/data/action_ids.txt` (the pinned list, S120) and fails when an id in it is no longer declared anywhere; the lead fills the file at the batch merge from the declared ids. Exemptions are on the control (`noAction`), never in a list in the test (design for change).
2. **Live check** in `native/crates/app/tests/window_audit.rs` (extended, same program start): for every window it opens, `action.list` answers without error; every `window.read` row of kind button or check with an `action` gives an id that is in that window's list; a row of kind button or check with neither `action` nor a name on the `noAction` side fails (the shim reports `noAction` as `exempt: true`, added to S127's row fields by WINREAD); ids are unique per window.

## 4. The split

Per-file ownership; the lead keeps nothing but the merge, `claude/program-map/README.md` counts and `claude/todo.md`. Every B agent: declares its windows' actions (S119-S125), sets `actionId` on every acting control (or `noAction` with a reason), gives every acting control an objectName where it has none, writes the window's key in `openWindow`, and adds a Rust or parity test per window group (below). B agents write to the contract in section 1 without waiting for ACTCORE (no build until the batch).

| Agent | Files (owner) | Job | Why parallel / why one | Effort |
|---|---|---|---|---|
| ACTCORE | `theme/Gremlin/Menus/commands.js`, `theme/Gremlin/Menus/CommandPalette.qml` (`popupKind: "palette"`), `theme/GremlinStyle/{Button,ToolButton,TabButton,RoundButton,CheckBox,Switch,RadioButton,MenuItem,ItemDelegate}.qml`, `qml/confirm.js`, `qml/action_bridge.js` (new), `qml/{ConfirmDialog,ErrorDialog,DismissibleDialog,TextInputDialog}.qml`, shared components `qml/{IconButton,DangerButton,JGToolButton,ConfigSectionButton,CompactSwitch,IconCheckBox,JGSpinBox,JGTextField,LabelValueComboBox,NumericalRangeSlider,HelpMark,SearchBox,FilePicker,FileLinks,SidePanel,ConfigSection,ConfigGroup,EscapeCloses}.qml`, `native/crates/app/src/shell/action_calls.rs` (new), `shell/ctl_calls.rs`, `shell/program.rs`, `native/crates/ui/src/main_window/backend.rs`, `backend/tests.rs`, `native/crates/ui/src/backend_model.rs`; a JS unit test of the registry if the repo has a QML/JS test runner, else Rust tests in `action_calls.rs` and `backend/tests.rs` | the registry, the bridge, the two calls, questions | one agent: the JS registry, the bridge and the Rust calls must agree field by field | no timing data; rough guess 15-25 min |
| WINREAD | `native/crates/ui/src/window_plumbing/windows.rs`, `tools.rs`, `tools_tests.rs`, `native/crates/ui_shim/src/window_tools.cpp` (and its ffi/header if a field is added) | S115, S116, S117, the `action` and `exempt` row fields | independent of the registry: reads properties only | no timing data; rough guess 8-15 min |
| ACTCLI | `native/crates/ctl/src/cli.rs` and its words/help files, `tools/gremlin_mcp/server.py`, `test/unit/test_gremlin_mcp.py`, `native/crates/app/tests/control_api_guard.rs` | S128 clients | only the call names and args (this contract) | no timing data; rough guess 5-10 min |
| ACTGUARD | `native/crates/app/tests/action_guard.rs` (new), `native/crates/app/tests/data/action_ids.txt` (new, empty header; the lead fills it), `native/crates/app/tests/window_audit.rs` | S127 source scan, id pattern, pinned list, live check | its own files; the scan runs on whatever the B agents leave, so it is written now and run at the merge | no timing data; rough guess 8-12 min |
| B1 MAIN | `qml/Main.qml` (incl. the bridge lines of section 2), `qml/main_commands.js`, `qml/{StatusPage,StatusCard,XboxPadCard,XboxDevice,Xbox360Face,XboxDriverCheck,UndoBar,WhatsNewBanner,DeviceMapCard,DeviceThumb,MessageLine,RunningNote,NotConnectedNote,UnlinkedNote,ModeBadge,StatePill,PageLoader,OutputModuleView,MainFailure}.qml`, `qml/helpers.js`, `qml/window_registry.js` | main window and pages home, outputView, xboxView; window opening by action (S119 "opens it first", the parent's open actions with `{device}`) | own files | no timing data; rough guess 8-12 min |
| B2 BIND | `qml/{DeviceBindingsPage,LogicalPage,KeyboardPage,OscPage,OscAddDialog,OscDiscoveryTab,OscFeedbackEditor,OscFeedbackSection,OscImportDialog,OscMonitorPanel,OscOutputTab,OscServerTab,OscSetupTabs,WindowOscMonitor,ControlFindBar,ControlTree,ListAppearancePanel,PageAppearance,InputConfiguration,InputItemBinding,InputItemBindingConfigurationHeader,InputListener,LogicalDeviceSelector,FoldingList,RenameField,JGListView}.qml`, `qml/control_menu.js` | pages bindings, logical, keyboard, osc; the shared row context menu; row actions with `{row}` and `bindings.select` (S124) | own files | no timing data; rough guess 10-15 min |
| B3 EDIT | `action_plugins/**/*.qml` (24 files), `qml/{ActionPane,ActionSelector,ActionNode,RootActionNode,ActionDragDropArea,DragDropArea,DropMarker,TriggerMode,InputBehavior,UnknownAction,HatDirectionSelector,VJoySelector,ScriptConfiguration}.qml`, `qml/action_kinds.js` | the action editor (`editor` owner `token/editor`), drags that set a value (curve, deadzone) as actions with the value (S125) | own files | no timing data; rough guess 8-12 min |
| B4 MAP | `qml/DialogDeviceMappingEditor.qml`, every `qml/Rig*.qml`, every `qml/rig_*.js` (incl. `rig_commands.js`, `rig_menu.js`), `qml/{PrintExportWindow,VkbRigEditor,VkbRigFace,SensitivityWindow,SensitivityWindowGraph,DeviceMapOptionsWindow,DevicePhotoHost,ShortcutsWindow,ShortcutList}.qml`, `qml/sensitivity_open.js` | `rig_commands.js` becomes the window's declaration (`defineActions(token, RigCommands.actions(ed))`, its `enabled` / `whyDisabled` as `enabled` / `reason`), no second table; the 51 shortcuts reuse actions; chip drags as `deviceMap.chip.move {row, x, y}` | own files; the largest | no timing data; rough guess 12-20 min |
| B5 LIB | `qml/WindowDeviceLibrary.qml`, every `qml/Library*.qml`, `qml/{DialogDevicePack,DialogImportedSetup,DialogResetDevices}.qml`, `qml/device_library_open.js` | Library tabs and rows, packs, Reset Devices (destructive, S123) | own files | no timing data; rough guess 6-10 min |
| B6 SET | `qml/{DialogOptions,OptionActionSequenceOrdering,OptionDeviceMapLibrary,OptionEntryCard,OptionHighlightSpeed,OptionLogLevel,OptionProfileAutoLoading,OptionStatusCards,OptionUiScale,OptionVoiceSettings,OptionVoiceSettingsPointer,OptionWindowsScale,ProfileSettingsGeneral,ProfileSettingsVJoy,ScriptManager,WindowScreenSaverMode,DialogCalibration,DialogConfigureModule,DialogHardwareHide,DialogXboxSetup,WindowDrivers,DialogDriverPrompt,DialogAutoMappingTool,DialogManageModes}.qml` | Options and setup windows; hardware and driver actions keep their test-mode refusals (S123 last sentence) | own files | no timing data; rough guess 10-15 min |
| B7 VIEW | `qml/{DialogInputViewer,InputViewerCard,AxesStateSeries,HatView,HeldLight,DialogLiveLog,LiveLogTrace,DialogHealth,DialogSearch,DialogHistory,DialogHelp,HelpSearchBar,DialogUpdate,DialogSaveDiagnostics,WindowWhatsNew,DialogAbout,DialogDeviceInformation,WindowPlugins,HintsTooltip,PointerTip}.qml`, `qml/tester/*.qml`, `qml/search/*.qml`, `qml/help_links.js`, `qml/help_search.js` | viewers, diagnostics, search, history, Help, updates, What's New, Plugins window | own files | no timing data; rough guess 8-12 min |
| B8 PLUG | `plugins/elite-dangerous/ui/*.qml`, `plugins/example/ui/Main.qml`, the plugin makers' guide (15 S12; the agent finds its file) | 15 S42: plugin windows declare in their own code; example plugin named throughout | own files | no timing data; rough guess 5-8 min |
| ACTTEST | `test/parity_ui/test_action_list.py` (new); existing parity tests that read `selected`, `popup` names or press by text where S116/S117 change the answer (sweep: grep `"selected"`, `"popup"` under `test/parity_ui/`) | end-to-end on the real path: list and run in a closed window (opens first), a page action, a disabled action's reason, a row action, `confirm` absent (asked) and `confirm: true` (logged), the `message` popup kind on the profile-load notice, a named empty text row | test files only | no timing data; rough guess 10-15 min |
| ACTDOCS | `claude/program-map/13-control-api.md` sections 2, 3, 4, 5, 11 (not section 8, written here), `claude/program-map/15-plugins.md` sections 2, 11, the map pages of the windows the B agents touch (section 4 entry points: one line each), `claude/control-api-reference.md` (regenerated with `tools/control_api_reference.py`), Help (`qml/help/getting_started.js`, `qml/help/options_profile.js`: the control API topic), `claude/plans/README.md` line | docs and map | own files | docs agent: 3-8 min (timings.md agent docs) |

Ten at once is the cap: start ACTCORE, WINREAD, ACTCLI, ACTGUARD and B1-B6 (10); B7, B8, ACTTEST and ACTDOCS start as the first four finish (ACTCLI and WINREAD are the shortest). ACTTEST must wait for nothing (it writes to the spec and this contract), but it shares the cap.

Left out: one agent per window inside a group (the groups share `control_menu.js`, the rig tables and the Library pieces); the tray menu (`native/crates/ui/src/window_plumbing/tray.rs`, a Rust menu, its items are main menu commands already); a static per-window manifest (answer 1 chose the live list). The switch of existing tests from text presses to `action.run` (audit T2) waits until the merge.

End-to-end rough guess (no timing data; rough guess): the agents in two waves about 25-35 min (limited by ACTCORE and B4), then the merge and one warm batch build with the full suites and the old-code proofs, the lead's map check and the pinned id list, the build-install-test check (memory: build, install, test before CI), and the commit: about 60-90 min in all.

## 5. Settled: "1 binding output not found" is a box

Both exist. WINFIX's box is real: when a profile loads, `native/crates/ui/src/main_window/backend.rs` `cant_send_notice` (line 1089) builds "<device>: 1 binding output not found." and the load (line 1172-1179) emits `notify` with the title "Open Profile"; `qml/Main.qml` shows it in `_notificationDialog` (an `ErrorDialog`, a plain `Popup`, line 1924), which sits over the main window and takes the next click. The parity tests `test/parity_ui/test_output_view_not_claimed.py:73-86` and `test_home_cards.py:114-123` answer it by finding a popup row with that text and pressing OK. Separately, "Binding output not found" is the Find bar's filter check box (`qml/ControlFindBar.qml:175`), the appearance panel's flags (`ListAppearancePanel.qml:290, 307`), a tree count piece (`ControlTree.qml:276, 299`) and the Health toolbar tooltip (`Main.qml:2350`). Under this design the box is a `message` popup (S117) and its OK is the `message.ok` action (S123), so a test neither guesses its text nor mistakes a tooltip for it.

## 6. Small decisions taken here (report to the user)

1. The API version stays 2 although S116 leaves out fields that do not apply (the program is unreleased and its clients change in the same batch).
2. `action.list {window, page}` shows the page first (the page form of answer 1's "opens a closed window first"); without `page` it lists the window's actions and the page shown now.
3. Value controls (fields, combo boxes, spin boxes, sliders, tab bars) keep `window.set` / `window.type` and are not in the guard; an action is declared for one only when its change does more than set the value (open question 1 in the report).
4. Exemptions live on the control (`noAction: "<reason>"`), not in a list in the test.

## As built: ACTCORE (2026-12-20)

Names as in section 1, with these additions and differences:

1. **Bridge functions take one JSON argument.** The Backend's C++ JavaScript call passes one
   argument, so `ActionBridge.apiActionList(requestJson)` gets `{"window", "page"}` and
   `apiActionRun(requestJson)` gets `{"window", "action", "args", "confirm"}`; both answer JSON
   text. Main.qml's lines are unchanged: `import "action_bridge.js" as ActionBridge`,
   `backend.setActionBridge(ActionBridge.apiActionList, ActionBridge.apiActionRun)`,
   `_actions = Commands.openWindow(_root, "main")`.
2. **Rust rules take the JavaScript side as a parameter:** `api_action_list(host, js, args)`,
   `api_action_run(host, js, args)`, `action_bridge(js)`, with `trait ActionJs` in
   `main_window/backend.rs`; `backend_model.rs` handles `action_list` / `action_run` /
   `action_bridge` in `call_inner` over the two functions it keeps (no `BackendHost` change, so
   no other host files change). `BackendRules::api_calls()` stays at two: it is only the golden
   replay of Python's registrations; the real registration is `shell/action_calls.rs`.
3. **`action_calls::register(api, backend_address, test_mode)`** (not `parts`: `Parts` is
   moved into `ctl_calls::start`); `shell/mod.rs` gains the module line. `ctl_calls`:
   `is_refused_command` (was `is_displays_off_command`), `DISPLAYS_OFF_REFUSED` and
   `backend_call_at` are `pub(crate)`.
4. **Extra `commands.js` functions:** `tokenOf(win)`, `defineMessage(win, specs)` (a message
   box's actions, owner `token/message`), `fail(code, sentence)` and
   `matchRow(items, wanted, nameOf, keyOf)` (S124 row matching that throws not_found /
   bad_args), `setWindowOpener(fn)` (the window registry hands over `fn(name) -> bool`
   opening a closed window by its title; until it does, `action.list` on a closed window is
   not_found), `setQuestions(q)`, `countActions(owner)`.
5. **A run may answer a bad row** by throwing `Commands.fail(code, sentence)` or returning
   `{error: sentence, code}` (B5's shape); both become that error code.
6. **Optional `visible` on an action** (function or bool): listed as `visible` when declared.
   A window's own menu item for one of its actions sets `actionId` with its own `shown` /
   `enabled` bindings and calls `runOwn`; `ThemedMenuItem { command: }` is only for the main
   menu's commands (its `refresh()` reads `Commands.get`, which holds no window actions).
7. **Pages:** `action.list {page}` calls the window's `showPage(pageKey)` (a function on the
   Window object, B1 adds it to Main.qml; `false` means no such page). A window without it
   answers bad_args "has no pages".
8. **Main menu commands** are listed as the main window's records (owners `main` and
   `plugins`, as `_apiCommandList`); a command may add `destructive`, `undoable` and `reason`
   to its spec in `main_commands.js`.
9. **Questions (confirm.js):** `autoYes(host, answer)` arms one answer (`"yes"` or
   `"discard"`) for the synchronous run of one action (not per window: the run is
   synchronous, so a question asked during it is its own); `takeAutoYes(title)`,
   `takeAnswered()`, `clearAutoYes()`, `seq()`, `openSince(mark)`, `openTitle(host)`,
   `noteOpen(box, host, title)`, `noteClosed(box)`. An auto-answered question runs its Yes
   follow-up synchronously, before `action.run` answers. `runAction` answers `answered:
   "<title>"` with confirm (Rust logs "API: action.run <window> <id> confirm: true, answered
   Yes: <title>") and `asked: "<title>"` without. **A window's own question box** (not
   `Confirm.ask`, e.g. Device Pack's `_warn`) joins in the same way: before opening, `var a =
   Confirm.takeAutoYes(title)`; "yes"/"discard" means answer it now; otherwise open it and call
   `Confirm.noteOpen(box, host, title)` / `Confirm.noteClosed(box)`.
10. **DismissibleDialog:** `confirm: true` answers Save on Save / Discard (lead's decision),
    Yes otherwise; Discard only with an action argument `answer: "discard"` declared by the
    action (runAction passes it to `autoYes`), or by running `message.discard` after `asked`.
    Its actions: `message.save` (ask) / `message.yes` (confirm, choose) / `message.ok`
    (result), `message.discard`, `message.cancel`. ConfirmDialog: `message.yes`,
    `message.cancel`. ErrorDialog: `message.ok`, `message.copyDetails`. TextInputDialog:
    `message.ok {text?}`, `message.cancel`, `message.option`.
11. **Not built here (not in ACTCORE's files):** `actionId` / `noAction` on
    `theme/Gremlin/Menus/ThemedMenuItem.qml` (root `T.MenuItem`) and `DropdownRow.qml` (root
    `T.ItemDelegate`): they don't derive from the style controls, so they need the two
    properties too; `MenuModel.action(..., opts.actionId)`; `LibraryButtons` copying
    `item.actionId`. The acting controls inside the shared components `SearchBox`,
    `SidePanel`, `FileLinks`, `ConfigGroup`, `HelpMark`, `EscapeCloses` have no `actionId` /
    `noAction` yet.
