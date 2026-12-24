# Stage 1 check plan: every function, live, through the gremlin MCP tools (CHECK-PLAN)

Written 2026-12-24 by CHECK-PLAN (read only on the repo). Sources read in E:/RustBuild/wt/act-stage2 (branch mem/tools):
claude/program-map/16-binding-flow.md (every "not built yet: BINDING-FLOW stage 1" statement), the same-day changes on
01, 05, 06, 08, 09, 13, 15, the stage 1 contract (3.1, 3.11, 3.12, 3.14) and questions file, the control API reference
(claude/control-api-reference.md) and tools/gremlin_mcp/README.md, and scratchpad/stage1/PICTURE-CHECKLIST.md.
Spec refs read "16 S24" = page 16 statement 24; "13 S172" = page 13; "01 S255" = page 01.

## 0. How to use this plan

### 0.1 Tools and the short names used below

| Short name | Real tool | Notes |
|---|---|---|
| LIST(w) | gremlin_actions {window: w} | lists a window's declared actions with enabled and reason (13 S121); opens the window when closed |
| ACT(w, id, args) | gremlin_action_run {window: w, action: id, args} | the answer is {ran: true} or {ran: false, reason}; add `wait: true` when the screen must settle |
| READ(w) | gremlin_window_read {window: w} | rows and texts; `details` for more |
| SHOT(w, name) | gremlin_window_screenshot {window: w, path: "E:/RustBuild/tmp/check-stage1/<name>.png"} | one picture per window or open menu; the lead looks at it, never a script judges the look |
| CALL(name, args) | gremlin_call {name, args} | any API call without its own tool (the contract promises tools for the new calls: use the tool when it exists, else CALL) |
| MENU(w, m) | gremlin_menu_read {window: w, menu: m} | reads a menu's rows with keys |
| ERR(w) | gremlin_window_errors {window: w} | expect none: QML errors on any window fail the step |
| LOG(n) | gremlin_log {which: "system", lines: n}, or gremlin_log_since after a gremlin_log_mark | reads the user log |

Other tools used: gremlin_windows, gremlin_window_open {id}, gremlin_window_close, gremlin_window_click, gremlin_window_press,
gremlin_window_set, gremlin_window_type, gremlin_window_key, gremlin_window_drag, gremlin_window_resize, gremlin_window_find,
gremlin_window_wait, gremlin_commands, gremlin_run_command {id}, gremlin_state, gremlin_profile_state, gremlin_profile_get,
gremlin_profile_load {path}, gremlin_profile_save, gremlin_run_start, gremlin_run_stop, gremlin_run_pause, gremlin_run_resume,
gremlin_modes_list, gremlin_modes_switch, gremlin_modes_add, gremlin_modes_rename, gremlin_modes_remove,
gremlin_bindings_list, gremlin_bindings_get, gremlin_bindings_add, gremlin_bindings_set, gremlin_bindings_remove,
gremlin_bindings_move, gremlin_bindings_stats, gremlin_actions_types, gremlin_binding_explain, gremlin_health_list,
gremlin_history_list, gremlin_search_query, gremlin_profile_diff, gremlin_undo / gremlin_undo_list / gremlin_redo (API
journal only, 13 S168), gremlin_input_simulate, gremlin_devices, gremlin_option_get / gremlin_option_set /
gremlin_options_list, gremlin_trace_on / gremlin_trace_off / gremlin_trace_set / gremlin_trace_read, gremlin_help_get,
gremlin_help_search, gremlin_whatsnew_list, gremlin_program_paths, gremlin_program_version, gremlin_library_list,
gremlin_device_export / gremlin_device_import, gremlin_outputs_recent.

Window names (13 S161): MAIN = the main window's title as `gremlin_windows` shows it (record it in A4); EDITOR = "Binding
Flow Editor"; CONV = "Update your files for the Binding Flow Editor". Stage 2's "Action Library" window must NOT exist
(F05.9). A box's settings dialog is not a window of its own for the API: while it is open its actions are listed under
EDITOR (13 S167).

### 0.2 Rules for the whole run

1. Never run find, ls -R, grep -r, du or tree from /, /dev, /proc, /cygdrive or a whole drive (vJoy blue-screens the PC).
2. Never press Delete Old Files (no real Recycle Bin on this check yet): where the update window offers it, press **Keep Them**
   (`convert.keepThem`). `convert.deleteOldFiles` is only LISTed to read its text and enabled state, never run.
3. Never save over a user file. Work only on the fixture profiles of section 1 (marked [COPY]). Before the first fixture load
   run `gremlin_profile_state`: if `unsaved` is true or a file is open that the user changed, stop and tell the lead; do not
   load. Note the user's open profile path (A2) and load it again at the end (F25.1).
4. Windows go on a side monitor (the main screen is an OLED): after each window opens, `gremlin_window_move {window, screen}`
   with a non-primary screen from `gremlin_screens_list`.
5. `gremlin_input_simulate` makes REAL outputs (13 S78). Fixtures send keys only to F24 (nothing uses it) and vJoy 1 buttons
   and axes that no game is reading; never a Key that types text, never Mouse buttons.
6. The first command after any window opens: ERR(w), expect none. Collect all errors in the fault list; do not stop.
7. Every fault is written as: id, what, where, spec ref, tool call and answer. The check never edits a spec statement.
8. Anything the API cannot do is marked [USER] (real hardware movement or a system drag) or [GAP] and collected in section 5.
9. Step marks: [ON THE USER'S PC ONLY] reads vJoy output, which a test copy can't (the test home's vJoy is a fake that records nothing; never `--real-vjoy`, A3a); [COPY] changes a profile or setting, so only on a copy or on the check fixture; [USER] needs the user;
   [FX-n] needs that fixture of section 1; [R] runs only with the profile running; [S] only while stopped.
10. Step format: `Fnn.m` call, then `-> expect`. "Read back" means a second read call, not trusting the first answer.
11. (critic) Shared data is real data even with a fixture open: OSC's inputs live in OSC's module file and the Logical Device's
    inputs in its module file (both shared by every profile, 09 S10, 08 S64), and the Device Library, History and recovery
    folders are the user's. OSC Add / Delete / Clear / Change Address, a Logical input made by an import's "Create" box, and
    `gremlin_library_save` / `copy` / `apply` / `swap` and `gremlin_history_restore` run ONLY on a test copy home (section 3C,
    U10). On the user's program those windows are read only.
12. (critic) Real outputs: a box the run adds (Map to Keyboard by `box.add` or Insert, Map to Mouse, an Xbox map) gets its
    output set to F24 or vJoy 1 at once, or is deleted, before any `gremlin_run_start` (rule 5). Before a Run, READ the
    profile's Map to Keyboard / Map to Mouse / Xbox boxes with `gremlin_bindings_list` and stop if any sends something else.

## 1. Fixtures (the lead writes them; never over a user file)

Where files go: the profile folder named by `gremlin_program_paths` (call it PROFILES). Names start with `check-stage1-`.
No committed version 17 profile exists on mem/tools (Grep for `<profile version="17"` over the repo's *.xml found none), so
every fixture is built through the API on the installed program, or written to the format of contract 3.1 by a short script
the lead keeps under E:/RustBuild/tmp/check-stage1/. Devices: the user's real plugged devices (`gremlin_devices`); call the
first joystick with at least 10 buttons and 3 axes DEV1, the next DEV2, the next DEV3. vJoy 1 is the output.

- FX-1 `check-stage1-pictures.xml` (the picture fixture, PICTURE-CHECKLIST section 0), on DEV1, modes Default and Combat
  (Combat inherits Default). Built in order with `bindings.add` then `bindings.connect`:
  (P2 dry run, 2026-12-24: the API has no setting for a Condition's tests, so set them in the box's dialog (`flowEditor.box.edit`, then the
  dialog's fields and OK) or write them into the file by hand; a Wait cannot connect to itself ("Not connected: a box can't connect to
  itself.", 16 S7), so every loop goes from the Wait to an EARLIER box; hat point names are North, East, South, West and Center, never
  up/Up/1; 16 S7, S48; contract 3.5.)
  Button 3 Mode Default: Tempo (300 ms) short -> Smart Toggle -> Map to vJoy 1 Button 5; long -> Map to Keyboard F24 -> Wait
  (200 ms, Hold) with the Wait's out connected back to the Map to Keyboard box (the one allowed loop).
  Button 2 Default: Condition (test: Button 5 held) true -> Map to vJoy 1 Button 7, false left empty.
  Button 5 Default: Condition (test: current mode is Combat) true -> Map to vJoy 1 Button 8; false -> Map to Keyboard F24.
  X Axis Default: Response Curve (gentle centre) out -> Map to vJoy 1 X Axis.
  Button 1 Default: one plain Map to vJoy 1 Button 1. Button 4 Combat only: Map to vJoy 1 Button 6.
  Button 6 Default: two bindings (Map to vJoy 1 Button 2, and Map to Keyboard F24) for the order checks.
  Button 7 Default: two controls into one Smart Toggle: Button 7 and Button 8 both connected to one Smart Toggle -> vJoy 1 Button 3.
  Button 9 Default: Merge Axis is not on a button; use Axis Y and Axis Z: Merge Axis (First axis Y, Second axis Z) -> vJoy 1 Y Axis.
  Button 10 Default: Chain with 3 steps (vJoy 1 Button 9, Key F24, vJoy 1 Button 10).
  Hat 1 Default: Hat Buttons 4-way, point North -> Map to Keyboard F24 (the point names are North, East, South, West, Center; 16 S48).
  One Condition-with-nothing-on-false for 16 S37: Button 11 Default: Wait (Hold) -> Condition (Button 5 held) true -> back to the Wait.
  Plus one box nothing reaches: a Map to vJoy left unconnected (drag it onto empty chart, F06.4).
- FX-2 `check-stage1-loop.xml`: version 17 with a loop of three connections and no Wait box (Map to Keyboard A -> Condition
  -> Map to Keyboard A), hand written to contract 3.1. Needed because the editor and the API refuse to make it (16 S24).
- FX-3 `check-stage1-unknown.xml`: FX-1's text with one box `<action id=... type="not-a-real-kind">` carrying one `<connect>`
  and one `<place>`, to the shape of contract 3.1 ("A box of a kind this program doesn't know", 16 S5).
- FX-4 `check-stage1-big.xml`: about 80 bindings over every plugged device (at least 60, 500 for S103 timing), two modes,
  74 in Default and 6 own in Combat; written by a script (a loop over `bindings.add` calls through `gremlin_api_batch`
  is the no-script way). Needs three plugged devices for the exact picture-07 numbers; with fewer devices the numbers in the
  status bar differ and the expected text uses the real counts [GAP: section 5].
- FX-5 old-layout test home (for F19/F20): the first start of the installed program already meets the user's own old-layout
  files (that is step F19.1, with the backup of the runbook's step 6 in place). For the full picture-12 content (3 profiles,
  5 configurations, 1 recovery copy, one shared Tempo for the amber line) a test copy home is needed: copy the backup
  (`E:\RustBuild\backup\<date-time>\`) into a new folder on E:, repoint every path in its configuration.json and check
  `program.paths` (memory: test-copy-data-paths). No existing repo file holds a shared Tempo (test/unit/xml/*.xml, all
  version 14, hold no Reference: checked), so the amber line needs one hand-written old-layout profile; the lead writes it from
  `test/unit/xml/profile_hierarchy.xml` (the one with a Tempo) by adding a second input that shares that action's id. [GAP]
- FX-6 an old-layout Device Pack outside the data folder: `test/golden_files/stores/samples/library/setup1.gmap` (number 2,
  old layout) copied to the Desktop folder of the test home, for F20.

## 2. Set-up (A)

- A1 `gremlin_option_get` with the key from `gremlin_options_list` for "Allow control from other programs" -> true. If false,
  nothing here can run: tell the lead.
- A2 `gremlin_state`, `gremlin_program_version`, `gremlin_program_paths`, `gremlin_profile_state` -> record version (stays 2.0.7),
  the user's open profile path, `unsaved`, PROFILES, the Device Library and recovery folders. `unsaved` must be false.
- A3a (test copy only, P2 dry run) A fresh `--test-home` has NO vJoy module file (its modules\ folder holds only "Test Stick" and "Logical Device"),
  so Health says "vJoy 1 has no Buttons", every Map to vJoy box shows the warning, every load says "binding outputs not found" and the fake vJoy
  records nothing. Give the home the vJoy module the way the existing test copies get it: start from a copy of the user's data folder made
  with `copy_user_data(home, data_from)` of tools/test_copy.py (it copies modules\ and repoints every path into the home), or copy only the
  vJoy module file from the user's modules\ folder into `<home>\Gremlin Platforms\modules\`, then check `program.paths` (nothing
  outside the home). Read back: `drivers.status` lists vJoy devices (not `[]`), Health has no "vJoy 1 has no Buttons". NEVER `--real-vjoy` for
  tests. The checks that need a real vJoy to send are marked "on the user's PC only" (F13.1, F13.2, F13.7, F13.13, F15.1-F15.5, F15.17,
  F15.18, F15.C3, F15.C4: they run on the installed program, which uses the real vJoy); in the test copy read key outputs (F24) through
  `outputs.recent`. (13 S136; test-mode rules.)
- A3 `gremlin_devices` -> record DEV1..DEV3 names and ids; `gremlin_xbox_pads`, `gremlin_vjoy_read` -> vJoy 1 present.
- A4 `gremlin_windows` and `gremlin_commands` -> record MAIN's title; the command list must hold `tools.bindingFlowEditor`
  (13 S162) and must NOT hold `tools.actionLibrary` (16 S143: stage 2).
- A5 `gremlin_log_mark {text: "stage1 check start"}`; `gremlin_trace_set` (its `rows` argument is an object, not a list: read the call's help for the shape) where the call allows, then
  `gremlin_trace_on`. Read back with `gremlin_trace_status`.
- A6 `gremlin_window_errors {all: true}` -> baseline of existing QML errors, to subtract later.
- A7 Screens: `gremlin_screens_list` -> pick the side monitor; used by rule 4.
- A8 Build the fixtures of section 1 that the group needs, as each group says [COPY].
- A0 (critic) BEFORE the stage 1 build is installed (2.0.7 still running; runbook step before the install): (a) MAIN's smallest
  width: `gremlin_window_resize {window: MAIN, width: 300, height: 900}` then `gremlin_window_state` -> the width it took (F01.10
  compares to it, 01 S256 "adds no width"); (b) `gremlin_perf_latency {device: DEV1, kind: "button", id: 1, count: 10, confirm: true}`
  with a 2.0.7 fixture where Button 1 maps only to vJoy 1 Button 1 (F13.11's baseline; claude/timings.md has no such figure). Without
  these two F01.10 and F13.11 can't be read back against anything: mark them [GAP] (section 5 item 18).
- A9 (critic) Before the first change: note every user value the run changes, to restore and read back in F25.1: the Add Action
  Menu option keys (F06.2, F17.2), MAIN's place and size (F01.10), and after the first open EDITOR's place, size, panel widths, pin,
  fold and Follow Presses (F01.13, F02.11, F14.5). Note the Recent list and the last-used profile (`gremlin_settings_get`): loading
  fixtures puts `check-stage1-` files on them, and the next start opens the last profile used (01 S9).

## 3. The functions

### F01 Ways in from the main window (16 S139-S144, S141, S149; 01 S255-S261; 13 S162)

- F01.1 [S] `gremlin_windows` -> EDITOR not in the list (nothing open yet).
- F01.2 [S] MENU(MAIN, "Tools") -> under Mapping, in order: Logical Device, Device Mapping Editor, Binding Flow Editor, Auto Mapping
  Tool, Manage Modes, Search..., Health...; no "Action Library" (16 S143); no "..." after Binding Flow Editor (01 S257). Note the order the
  picture compare listed (PICTURE-CHECKLIST section 2) differs only by Action Library, which must be absent.
- F01.3 `gremlin_run_command {id: "tools.bindingFlowEditor"}` -> {ran: true}; `gremlin_windows` -> EDITOR listed.
  `gremlin_window_open {id: "tools.bindingFlowEditor"}` also works (13 S162). ERR(EDITOR).
- F01.4 Run the same command a second time -> still ONE window titled EDITOR in `gremlin_windows` (16 S54, S141); nothing in it changed.
- F01.5 `gremlin_window_close {window: EDITOR}`, then F01.3 again -> opens with what it showed when closed (S141); the first ever
  open showed everything (F02.8).
- F01.6 Toolbar button: `gremlin_window_read {window: MAIN}` and find the toolbar item named "Flow Editor"; it comes right after
  "Mapping Editor" and before Device Library (16 S139). `gremlin_window_find {window: MAIN, item: "Flow Editor"}`.
- F01.7 Its tooltip: `gremlin_window_read {window: MAIN, details: true}` on that item -> "Binding Flow Editor: build bindings as boxes and
  connections, and watch them work". SHOT(MAIN, "toolbar").
- F01.8 Click it: `gremlin_window_click {window: MAIN, at: "Flow Editor"}` with EDITOR closed -> EDITOR opens (the button runs the same
  action as the Tools item, 13 S162). With EDITOR open -> raised, no second window.
- F01.9 The glyph: SHOT(MAIN) -> the lead looks for the diagram-3 icon or the share glyph. [USER approves the look]
- F01.10 Narrow window: `gremlin_window_resize {window: MAIN, width: <the smallest the program allows>, height: 900}` -> the toolbar
  buttons lose captions, Flow Editor keeps its icon (16 S140, 01 S256). Read the window's size back with `gremlin_window_state`: it
  must not be wider than before this build's smallest width of the previous version (the lead compares to 2.0.7's minimum). SHOT. Resize
  back afterwards.
- F01.11 Command Palette: `gremlin_window_key {window: MAIN, keys: "ctrl+k"}`, `gremlin_window_type` "flow", then with a second pass
  "connection", then "library" -> Binding Flow Editor listed each time (16 S144, 01 S259). The word "library" may also list the Device
  Library; Action Library must not appear. Escape closes it.
- F01.12 `gremlin_actions {window: MAIN}` -> `tools.bindingFlowEditor` listed with `enabled: true`; running it while the profile runs also
  works (F12.1).
- F01.13 Window memory: `gremlin_window_move {window: EDITOR, x, y, screen}` and `gremlin_window_resize` to a new size, close, reopen with
  F01.3 -> same size and place (16 S55, 01 S261). First-ever open is centred on the main window's screen (01 S261): [COPY] check on the
  test copy (F19 home) because the installed program has no earlier state.
- F01.14 Title bar: `gremlin_windows` -> EDITOR's title text is "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>" in the
  program's title scheme (16 S54; the version text follows 01 S57: compare with MAIN's title scheme) .

### F02 The editor window's frame (16 S54-S68, S56, S57-S61, S65)

- F02.1 With EDITOR open, SHOT(EDITOR, "frame") and READ(EDITOR) -> menu bar File, Edit, View, Insert, Arrange, Help in that order; left
  panel Setup; canvas with rulers on grey; right panel Action Library; status bar (16 S57; picture 03).
- F02.2 The right end of the menu bar reads "Stopped" with the profile stopped (16 S57). `gremlin_run_start` (F13) -> "Running";
  `gremlin_run_stop` -> "Stopped". There is no "Preview" word yet (stage 3, 16 S212): the lead notes if it is there.
- F02.3 MENU(EDITOR, "File") -> Close (Ctrl+W); "Save as Flow..." and "Import Flow..." must be ABSENT or greyed per 16 S58 ("Save as Flow"
  is a stage 2 item; Import Flow is never in File, 16 S185). Report what is there.
- F02.4 MENU(EDITOR, "Edit") -> Undo <name> (Ctrl+Z), Redo <name> (Ctrl+Y), Select All (Ctrl+A), Duplicate (Ctrl+D), Delete (Delete) with keys
  shown beside each (16 S58).
- F02.5 MENU(EDITOR, "View") -> Zoom In (Ctrl+=), Zoom Out (Ctrl+-), Reset View (Ctrl+0), Show Everything, Show Only the Picked Control,
  Follow Presses (a check box, clear), Setup (F6), Action Library (F7), Reset Panels (16 S59).
- F02.6 MENU(EDITOR, "Insert") -> Action... only (a submenu, F06.1); "Flow..." absent in stage 1 (16 S60: from stage 2).
- F02.7 MENU(EDITOR, "Arrange") -> Tidy Everything, Tidy Selection, Align Left/Top/..., Distribute Across, Distribute Down, Zoom to
  Selection (Ctrl+2), Zoom to Fit (Ctrl+1) (16 S100, S101); every Align and Distribute command the Device Mapping Editor has: compare the
  list with MENU(Device Mapping Editor's window, "Arrange") of the same build (07 S118, S134).
- F02.8 MENU(EDITOR, "Help") -> Help (F1), Keyboard Shortcuts... (Ctrl+K) (16 S60). `ACT(EDITOR, "flowEditor.help")` -> the Help window opens on the
  Binding Flow Editor topic (`gremlin_help_get {topic}`; the topic is an id such as `binding-flow-editor-about`, found with `gremlin_help_search`). `ACT(EDITOR, "flowEditor.shortcuts.open")` -> the Keyboard
  Shortcuts window lists the editor's keys (07 S133; 13 S169); close both.
- F02.9 LIST(EDITOR) -> every menu row above has a declared action (16 S61, 13 S119): ids `flowEditor.undo`, `flowEditor.redo`,
  `flowEditor.select.all`, `flowEditor.box.duplicate`, `flowEditor.delete`, `flowEditor.zoom`, `flowEditor.show.everything`, `flowEditor.show.control`,
  `flowEditor.followPresses`, `flowEditor.panel.fold`, `flowEditor.panel.reset`, `flowEditor.tidy.everything`, `flowEditor.tidy.selection`,
  `flowEditor.align`, `flowEditor.distribute`, `flowEditor.zoomToSelection`, `flowEditor.zoomFit`, `flowEditor.help`, `flowEditor.shortcuts.open`,
  `flowEditor.window.close`. Any menu row in F02.3-F02.8 without an id here is a fault (the guard 13 S127).
- F02.10 The shown name is the same everywhere (16 S56): `gremlin_help_search {text: "Flow window"}` -> no hit; READ every editor control
  text: the words "Flow window" appear nowhere; "Flow Editor" appears only on the toolbar and in "Edit in Flow Editor".
- F02.11 Panels: `ACT(EDITOR, "flowEditor.panel.pin", {panel: "setup", pinned: true})`, then `{panel: "library", folded: true}` with
  `flowEditor.panel.fold`; read back via READ(EDITOR). Drag a panel edge with `gremlin_window_drag` to resize; close and reopen -> width, pin and
  fold are as left (16 S55, S65). `ACT(EDITOR, "flowEditor.panel.reset")` -> default width, pin and open state. Press F6 and F7 with
  `gremlin_window_key` -> Setup and Action Library fold and unfold.
- F02.12 Narrow editor (`gremlin_window_resize` to 700 wide): the side panels give way to the canvas (16 S65). SHOT. Resize back.
- F02.13 Status bar: with FX-1 open and one control shown, READ the status bar -> "View 100%", the Showing text, "Mode Default", and the last
  change (16 S66); picture 03's example "Last change: Add connection Tempo (short) -> Smart Toggle" after F07.1.
- F02.14 Keyboard: `gremlin_window_key {window: EDITOR, keys: "ctrl+w"}` closes the window (16 S58); reopen.

### F03 The Setup panel (16 S62, S63, S66; 13 S169)

- F03.1 [FX-1] Open FX-1 (F25.2). READ(EDITOR) -> the Setup tree: every device with Buttons/Axes/Hats groups, Logical Device, Modes (Default, Combat
  (inherits Default)), Outputs (vJoy), and a Keyboard entry that lists keys that have bindings (16 S62). SHOT.
- F03.2 `ACT(EDITOR, "flowEditor.setup.filter", {filter: "all"})`, then "bound", then "notBound", reading the tree each time -> Bound lists
  only controls with a binding; Not bound lists controls with none and NO keys (16 S62).
- F03.3 `ACT(EDITOR, "flowEditor.setup.filter", {filter: "all", find: "Button 3"})` -> the tree narrows to Button 3 of each device; clear the find box with
  `gremlin_window_set` afterwards. Also type with `gremlin_window_type {window: EDITOR, field: "Find a control...", text: "Tempo"}` -> controls whose name or custom
  name matches.
- F03.4 `ACT(EDITOR, "flowEditor.setup.select", {row: "Button 3"})` (or `flowEditor.show.control {device: DEV1, control: "Button 3"}`) -> only Button 3's path
  shown in every mode lane; status bar "Showing: <DEV1> (n controls)" in the picture's wording (16 S63). The count text names the right counts.
- F03.5 `ACT(EDITOR, "flowEditor.show.everything")` -> status bar "Showing: everything (d devices, m modes, b bindings)" with the real counts from
  `gremlin_bindings_list` (count rows). `View > Show Only the Picked Control` (`flowEditor.show.control`) does what picking does.
- F03.6 [COPY] Pick a control with no binding in the shown mode (Button 12) -> its control box is drawn with an EMPTY out point and no binding is saved
  (`gremlin_bindings_list` unchanged, `gremlin_profile_state.unsaved` unchanged) (16 S62, S63; 04 S68).
- F03.7 [COPY] `ACT(EDITOR, "flowEditor.binding.add", {device: DEV1, control: "Button 12", mode: "Default", kind: "map-to-vjoy"})` (the exact `kind` from
  `gremlin_actions_types`) -> one binding with one box in ONE Undo step (16 S63); `gremlin_bindings_list` gains one row; `ACT(EDITOR, "flowEditor.undo")` takes back
  both (read back with `gremlin_bindings_list`: gone). Repeat with `to: <a box id>`.
- F03.8 Dragging a control from the tree onto empty chart does nothing (16 S63): `gremlin_window_drag {window: EDITOR, start: <tree row>, end: <empty chart>}` ->
  no change in `gremlin_bindings_list`. Dropping on an open end is stage 2 and must not exist: the tree's foot line "Drag a control onto the chart or onto an
  open end." (picture 03) is a question for the lead (PICTURE-CHECKLIST Q10), not a fault.
- F03.9 Keyboard entry: with FX-1 plus a key binding added through `gremlin_bindings_add {input: {type: "key", id: <key>}, ...}` [COPY] -> the Keyboard entry lists that key
  (16 S62).
- F03.10 Double-click on a tree control presses it in Preview: stage 3, must do nothing in stage 1 (note only).

### F04 Lanes, gates, inherited bindings, shared boxes, layout of unplaced boxes (16 S69-S76, S99, S104)

- F04.1 [FX-1] `flowEditor.show.everything`; READ and SHOT -> one lane per mode titled "Mode Default" and "Mode Combat · inherits from Default" in Manage Modes' order
  (`gremlin_modes_list`) (16 S69).
- F04.2 Per path: control box, then a "Mode: Default" gate saying "active" while the program's mode is Default, then a "Claim" gate saying "claimed: <device>" or "not
  claimed" (16 S70, S71). `gremlin_modes_switch {mode: "Combat"}` -> gates follow: Default's paths for controls Combat also has bindings for read "not active"; paths
  Combat inherits read "active (inherited by Combat)" (16 S73, S95). Switch back.
- F04.3 Claim gate on an Xbox-only path: [COPY] add a binding whose only output is an Xbox pad (`gremlin_bindings_add` with an Xbox map action, if a pad is plugged;
  `gremlin_xbox_pads`) -> no Claim gate on that path (16 S71). A path with a vJoy output as well shows the vJoy claim.
  (critic) Never press that control while running (rule 5: Xbox output is real); remove the binding (`flowEditor.undo`) before F12.
- F04.4 `ACT(EDITOR, "flowEditor.gate.open", {start: <a start id from bindings.list>, gate: "claim"})` -> Module Setup opens for that device (16 S72); close it. The gates are not deletable:
  `ACT(EDITOR, "flowEditor.select.box", ...)` on a gate id, then `flowEditor.delete` -> nothing deleted, no Undo step (`gremlin_undo_list` and the Edit menu text unchanged).
- F04.5 Combat's lane shows only its own bindings as boxes and the inherited ones as one dashed chip "Button 2, ... · inherited from Default" with "they run Default's paths above"
  (16 S74); SHOT (picture 03 item 5).
- F04.6 A box reached from two modes' bindings is drawn once in the lane of the first binding in Manage Modes' order, with the "shared" mark (16 S69): [COPY]
  `gremlin_bindings_add` a Combat binding on Button 13 and `gremlin_bindings_connect` (or CALL `bindings.connect`) its start to a Default box -> the box stays in Default's lane,
  the connection crosses, the mark shows. Undo it (API journal, F10.9).
- F04.7 Condition mode test labels (16 S76, S46): on Button 5's Condition the false point reads "any other mode" (the box holds only the mode test); after adding a second test
  (F09.14) the false label returns to "false".
- F04.8 Unplaced boxes are laid out automatically left to right: control, gates, steps by depth, outputs (16 S99). Close and reopen the editor twice and read the boxes'
  places with `gremlin_bindings_get {id}` (the `place` field absent for unmoved boxes): the picture is identical on every open (deterministic): two SHOTs compared by the lead.
- F04.9 Zoom out below 60%: `ACT(EDITOR, "flowEditor.zoom", {percent: 40})` -> boxes shrink to chips with titles only, the two gates become one dashed "Mode · Claim" chip, the
  inherited chip stays one chip; `{percent: 100}` -> settings lines return (16 S102). `{percent: 5}` and `{percent: 500}` are clamped to 10% and 400% (read the status bar).
- F04.10 A lane taller than the chart shows "Mode Default · 12 of 74 bindings shown (the lane scrolls)" style text and scrolls (16 S104): [FX-4] open it, show everything; READ
  the lane title (the counts follow the real data); `gremlin_window_scroll {window: EDITOR, item: <lane>, by: ...}` shows the rest.
- F04.11 Large profile does not freeze (16 S103): [FX-4] time `gremlin_profile_load` then `gremlin_window_open`; use `gremlin_perf_frames {window: EDITOR}` while scrolling with
  `gremlin_window_scroll`; record the frame rate and the load time. The accepted figure is set at the build and approved by the user [USER decides the figure].
- F04.12 Pause gate is stage 1 too (16 S75): [R] with the profile running, `gremlin_run_pause` -> a "Pause" gate is drawn on each path after Claim, and boxes that keep (D6: the "Pause" gate text has no objectName: find it by its text; after run.pause through the API, read the editor again or press a control until F7b (the editor redraws on a run-state change) is in.)
  running while paused (Pause/Resume, Load Profile) are marked; `gremlin_run_resume` -> the Pause gates go.

### F05 The docked Action Library panel, stage 1 part (16 S153-S160, S167, S189, S190, S199, S202-S203; 13 S176)

- F05.1 READ the right panel -> title "Action Library", pin and fold buttons, a Find box "Find an action or a flow...", the line "Fits: <control> (a button / an axis / a hat)", and ONE group
  "Plain actions (n)" (closed at first, 16 S154). No Open Library button, no Show or Level rows, no Built-in/Mine/Imported groups, no flow rows, no (i) buttons (16 S157, S161). A
  picture-03 difference (Open Library, Show, Level are drawn in the picture) is reported as picture against statement, per PICTURE-CHECKLIST Q9.
- F05.2 Count n: equals the number of kinds in Options > Actions > Add Action Menu that are not hidden (read with `gremlin_option_get` / `gremlin_actions_types`): 27 kinds minus any cleared.
- F05.3 `ACT(EDITOR, "flowEditor.library.filter", {find: "sequence"})` -> rows whose name or one-line "what it does" matches (Macro: "Plays a recorded sequence of key presses..."; a word only in a description, not a name; "repeat" matches only stage 2's built-in flows, 16 S153); `{find: ""}` restores. Also type into the Find box
  with `gremlin_window_type` (no button, narrows as typed, 16 S153).
- F05.4 Open the group (click the heading) -> rows under the headings Map to, Axis and Hat, Logic and Timing, Other, in Add Action Menu order, each row by the Add Action Menu's name; Wait is
  under Logic and Timing; Reference is absent (16 S156, S131; 05 S190).
- F05.5 Fits: pick Button 3 in the Setup tree (a button) -> line "Fits: Button 3 (a button)" and only kinds that accept a button; pick X Axis -> "Fits: X Axis (an axis)" and the list changes at once;
  pick a hat -> "(a hat)" (16 S159). Show everything (several controls) -> "Fits: any control" and nothing filtered.
- F05.6 `ACT(EDITOR, "flowEditor.library.filter", {fits: "any"})` -> "Fits: any control", every kind shows; pick another control: it stays off (16 S160); `{fits: "follow"}` or the second click
  returns to following (the exact arg word from `LIST`).
- F05.7 `ACT(EDITOR, "flowEditor.library.select", {row: "Tempo"})` -> the row is selected; a row click only selects.
- F05.8 [COPY] `ACT(EDITOR, "flowEditor.flow.insert", {item: "Map to Keyboard", onto: <the control box id of Button 12>})` with Button 12 shown -> one box inserted AND connected to the control, one
  Undo step (16 S189, S203); with `{x, y}` only -> inserted on empty chart with nothing connected (16 S202). A kind the control does not fit, e.g. `{item: "Response Curve", onto: <a button box>}` ->
  `{ran: false, reason}` or the status bar line "Response Curve doesn't fit Button 12: it takes an axis." (16 S190, 14 text); no Undo step.
- F05.9 Stage 2 parts are absent: `gremlin_windows` and `gremlin_actions {window: "Action Library"}` -> not_found or not_ready; `gremlin_commands` has no `tools.actionLibrary`;
  `LIST(EDITOR)` has no `flowEditor.library.open`, no `flowEditor.connection.fromSetup`, no `flowEditor.flow.save/import/export` (13 S176; contract 3.11). A stage 2 id present is a note.
- F05.10 Drag a row from the panel onto the chart with `gremlin_window_drag {window: EDITOR, start: <row>, end: <empty chart>}` -> the box appears (the drag is the same declared action as
  F05.8); onto a control's box -> inserted and connected; onto a place it can't land -> no change. [GAP: a system drag between windows (panel to a binding page row) can't be made by this tool; 16 S145 is stage 2 anyway].
- F05.11 [R] Profile running: the panel rows are greyed and `LIST(EDITOR)` shows `flowEditor.flow.insert` with `enabled: false`, reason "The profile is running." (16 S94, S199; 13 S175). Enter on a row does nothing.
- F05.12 Window memory: fold/pin/width of this panel are remembered, but Find starts empty each time (16 S158): type "x", close, reopen -> Find empty.

### F06 The Insert menu and adding, deleting, duplicating boxes (16 S9, S15, S60, S82, S134 area; 13 S174)

- F06.1 MENU(EDITOR, "Insert") -> the single row Action... opening a submenu with the first three quick adds, then Map to, Axis and Hat, Logic and Timing, Other, showing only kinds that fit the shown control; with
  no one control shown, every kind (16 S60; 05 S4, S6, S8).
- F06.2 Change the order: [COPY] `gremlin_option_set` on the Add Action Menu order/hide keys (found with `gremlin_options_list`, section Actions) and `gremlin_option_get` back; MENU again -> the
  Insert submenu, the panel's Plain actions and (F16.9) the row menu's Insert all follow (16 S51, S135). Restore the option.
- F06.3 [COPY] [FX-1] Show Button 1. `ACT(EDITOR, "flowEditor.box.add", {kind: "map-to-keyboard", after: <Button 1's first box>})` -> box added, connected after the control's first binding's other
  connections (16 S60; 13 S174); status bar "Last change: Insert Map to Keyboard" or the box's add name; `gremlin_bindings_get` shows the box and the connection.
  (critic) Button 1 is pressed later (F13.11, F18.4): set the new box's key to F24 with `gremlin_bindings_set` at once, or `flowEditor.undo` it (rule 12).
- F06.4 [COPY] `ACT(EDITOR, "flowEditor.box.add", {kind: "map-to-vjoy", x: 400, y: 300})` with several controls shown -> box on empty chart at that place with no connection; the box is kept (a
  box nothing reaches, saved with its `<lane>`; 16 S316 text for converted ones, contract 3.1). `gremlin_profile_get {part: "xml"}` contains `<lane mode=`.
- F06.5 `ACT(EDITOR, "flowEditor.select.box", {box: <label>})` then `flowEditor.box.duplicate` (or Ctrl+D via `gremlin_window_key`) -> an independent copy with the same settings and a new id, one Undo step,
  NOT connected; change the copy's setting with `bindings.set` and read the original: unchanged (16 S15). A label that matches several boxes: "<n> boxes are named <label>." (contract 3.14).
- F06.6 [COPY] Delete a middle box: select the Tempo of Button 3 and `ACT(EDITOR, "flowEditor.delete")` -> the Tempo and its connections go in ONE Undo step, with NO question; the boxes after it (Smart Toggle,
  Map to Keyboard...) stay in the profile (`gremlin_bindings_get`) and are saved (16 S9, S82). The hint "Nothing reaches this box" is stage 3: it must NOT be drawn; note if drawn. `flowEditor.undo`
  brings the whole thing back.
- F06.7 Delete a connection alone: F07.7.
- F06.8 `ACT(EDITOR, "flowEditor.select.all")` shows everything selected; `flowEditor.select.none` clears; `flowEditor.select.area {x, y, width, height}` selects the boxes and connections in a rectangle (drawn points).
  Dragging on empty canvas with `gremlin_window_drag` does the same (16 S82).
- F06.9 Reference is gone: `gremlin_actions_types` -> no "reference" kind, "wait" present with `can_create`; MENU(EDITOR, "Insert") has no Reference (16 S131; 13 S164).
- F06.10 [R] Running: `LIST(EDITOR)` shows `flowEditor.box.add`, `flowEditor.box.duplicate`, `flowEditor.box.delete`, `flowEditor.delete` all `enabled: false` with "The profile is running." and `ACT` of one answers
  `{ran: false, reason}` with no change (13 S174, S175); Insert menu greyed (16 S60).

### F07 Connections (16 S2, S6-S8, S19-S22, S24, S78-S81; 13 S172, S173)

- F07.1 [COPY] Draw a valid connection with the API: `ACT(EDITOR, "flowEditor.connection.add", {from: <Tempo's label>, point: "short", to: <Smart Toggle>})` -> `{ran: true}`; read back with
  `gremlin_bindings_get {id: <start>}` -> a `connections` entry from Tempo/short to Smart Toggle with the next `order` on that point; status bar "Last change: Add connection Tempo (short) -> Smart Toggle".
- F07.2 Draw by hand: `gremlin_window_drag {window: EDITOR, start: <point of box A>, end: <box B>}` -> same result as F07.1 (16 S78); and from the other end (box to point) works too.
- F07.3 Esc during a drag cancels: `gremlin_window_drag` cannot hold the drag; use `gremlin_window_click` mouse-down with the lower-level tool if present, else [GAP]. Mark [USER] for a person to confirm Esc.
- F07.4 Refusal: type. `ACT(EDITOR, "flowEditor.connection.add", {from: <X Axis control box>, to: <Tempo>})` -> `{ran: false, reason: "Not connected: Tempo takes a button, and X Axis is an axis."}` (16 S6, S80; 13 S173); no Undo step
  (the Edit menu's Undo name unchanged), `gremlin_bindings_get` unchanged, no message box (`gremlin_window_popups` empty).
- F07.5 Refusal: self. Connect a box to itself -> `{ran: false, reason}` with the self-refusal sentence of contract 3.5 (16 S7); nothing changes.
- F07.6 Refusal: different input type than the box already gets (16 S6): connect an axis control into a box already fed by a button -> refused with the already-gets sentence.
- F07.7 Refusal: loop. In FX-1 connect the Smart Toggle of Button 3's short path back into the Tempo -> `{ran: false, reason: "Not connected: that would make a loop without a Wait box."}` (16 S24, S80). Through the Wait
  box it is accepted: connect the Wait's out to the earlier Map to Keyboard box (FX-1 already holds this loop; confirm it is drawn dashed with a loop mark and the words "loops through the Wait box", 16 S79). SHOT.
- F07.8 While dragging, the line turns red and the reason shows at the pointer before release (16 S79). [GAP: needs a held drag; [USER] confirms]
- F07.9 Delete a connection: `ACT(EDITOR, "flowEditor.select.connection", {connection: <id>})` then `flowEditor.connection.delete` (or Delete key) -> that connection only; both boxes stay (16 S8); numbers on the point close
  the gap (16 S20); one Undo step "Delete connection ..."; `flowEditor.undo` restores it in its old place in the order.
- F07.10 Order numbers: on a point with two connections (Button 6 has two bindings; build two connections from one Tempo point) the numbers 1 and 2 show; a point with one connection shows no number (16 S20, S81). SHOT.
- F07.11 `ACT(EDITOR, "flowEditor.connection.moveEarlier", {connection: <2nd>})` -> it becomes 1, the other 2; read the `order` fields with `gremlin_bindings_get`; `moveLater` back; one Undo step each (16 S21).
  Run the order: with the profile running, both outputs go in order (F15.5).
- F07.12 `flowEditor.connection.add` with `to` a missing box -> `not_found`; with a point not on the box -> `bad_args`/`not_found` (13 S173).
- F07.13 [R] Running: `flowEditor.connection.add` `enabled: false`, "The profile is running." (13 S175).
- F07.14 Merge Axis / Dual Axis Deadzone share by a second connection: connect a second axis control into one Merge Axis box -> accepted (16 S16, S130); read both inputs in `gremlin_bindings_get`.
- F07.15 A connection into a Chain's numbered point, Hat Buttons' direction point, Split Axis's lower/upper, Axis Delta's positive/negative, Double Tap's single/double, Dual Axis Deadzone's first/second: for each kind add
  a box, `gremlin_actions_types {details: true}` lists `points`; the point names match 16 S48 exactly. [COPY] one `connection.add` per kind on the fixture; a wrong point name -> refused.

### F08 The control box: bindings of one control, Treat as, Note, order of starts (16 S21, S63, S85; 05 S193; 13 S172, S174)

- F08.1 [FX-1] A control with two bindings in the mode (Button 6) draws TWO control boxes, each with its own paths (16 S85, S118 for the rows). SHOT.
- F08.2 `ACT(EDITOR, "flowEditor.box.edit", {box: <control box>})` -> a settings dialog for the control box opens with Treat as, the virtual button settings, and Note (16 S85); title as 16 S128 for a control.
- F08.3 Change Note to "check" in the dialog (`gremlin_window_type`), press **OK** (`flowEditor.box.ok`) -> ONE Undo step named "Edit Button 6"; the row's Note on the page shows it (F16); `gremlin_bindings_get` note = "check".
  **Cancel** instead -> nothing changes.
- F08.4 Treat as with connections: [COPY] set Treat as to another kind in the dialog -> the question (05 S46) asks first; answer yes -> OK removes the connections out of the start in the same single step; `flowEditor.undo` returns them.
  Answer no -> nothing changes. Read back with `gremlin_bindings_get`.
- F08.5 A control whose Treat as is not its own kind carries a small label ("axis as button") beside its name (16 S85). SHOT.
- F08.6 `ACT(EDITOR, "flowEditor.binding.moveLater", {binding: <Button 6's first start>})` -> the starts swap order among the control's bindings in that mode; `gremlin_bindings_list` order and
  the page's row text follow (16 S21, S118); `moveEarlier` back; each is one named Undo step.
- F08.7 `gremlin_bindings_move {id: <start id>, to: 1}` (API, 13 S72; `to` counts from 0, so 1 is the second place, "'to' is 0 to n-1"; contract 3.1 counts a start's place from 1: read the text it answers and report a mismatch) -> orders the control's starts only; read back; `parent` and `selector` arguments -> `bad_args` naming the known ones (use CALL, since the tool has no such args).
- F08.8 [R] Running: the control box's dialog opens to read, **OK** is `enabled: false` "The profile is running." (13 S167).
- F08.9 Key (Keyboard) bindings: a key's start edited in the editor (05 S74) has no Treat as (13 S72 note).

### F09 A box's settings dialog (16 S23, S29-S35, S41-S45, S53, S83, S84, S87, S92, S127-S131; 05 S189-S196)

- F09.1 [FX-1] `ACT(EDITOR, "flowEditor.box.edit", {box: "Tempo"})` -> a dialog titled "Tempo · <DEV1> · Button 3 · Mode Default" (16 S128), the box stays outlined. READ it: fields label, **Activate on press** /
  **Activate on release**, then the form's own settings (Long-press threshold, Activate on) and the one-line note "Short press and Long press are this box's two connection points..." (05 S191); NO list of child actions,
  no "add an action here" area, no drop place (16 S129). SHOT (picture 04).
- F09.2 The status bar reads "Editing: Tempo (OK is one Undo step)" (16 S66); Edit menu Undo and Redo are greyed (`LIST(EDITOR)`: `flowEditor.undo`/`redo` `enabled: false`, 16 S84).
- F09.3 Not modal: with the dialog open, `ACT(EDITOR, "flowEditor.zoom", {percent: 70})`, `flowEditor.box.move {box: "Smart Toggle", x: 500, y: 200}`, and a scroll via `gremlin_window_scroll` all work (16 S84).
- F09.4 One dialog at a time: `ACT(EDITOR, "flowEditor.box.edit", {box: "Smart Toggle"})` while Tempo's is open -> answers that dialog again and changes nothing (13 S174); the Tempo dialog is raised (16 S84).
- F09.5 Edit and OK: set the threshold to 0.45 (`gremlin_window_set`), `ACT(EDITOR, "flowEditor.box.ok")` -> ONE Undo step named for the action; `gremlin_bindings_get` shows 0.45 (16 S83); the profile `unsaved` true.
- F09.6 Cancel: reopen, change, `flowEditor.box.cancel` -> unchanged. OK with nothing changed -> no Undo step (compare `gremlin_undo_list`? no: the shared list is not the API's; compare the Edit menu's Undo name before and after).
- F09.7 Moving a box while the dialog is open still lets OK work: open Tempo's dialog, change a value, `flowEditor.box.move` the same Tempo, then OK -> accepted, no "This input was changed while its action editor was open." (16 S53, S98).
- F09.8 Stale OK: open the dialog, change a value, then change the same input from outside the dialog with `gremlin_bindings_set {id: <tempo>, settings: {...}}` -> the chart follows; **OK** is refused with
  "This input was changed while its action editor was open." and nothing is written (16 S87). `gremlin_profile_state.settings_open` is true while edits are open, false after Cancel (13 S68).
- F09.9 A mode rename is not such a change: with a dialog open, `gremlin_modes_rename {mode: "Combat", name: "Fight"}` -> the dialog keeps its changes and its OK works, also after `gremlin_undo` of the rename (16 S87; 05 S29;
  04 S44). [COPY] rename back.
- F09.10 Delete the dialog's mode: `gremlin_modes_remove {mode: "Combat", confirm: true}` while a Combat box's dialog is open -> the dialog closes with "The mode Combat was deleted, so its action editor closed." (05 S29) [COPY].
- F09.11 Closing with edits: change a value then close the dialog by `gremlin_window_close` / the X -> the Save / Discard / Cancel question (05 S26); Discard leaves the profile as before (05 S27). Loading another profile
  with the dialog open closes it (05 S30); File > Save with a dialog open writes the profile and leaves the draft (05 S34).
- F09.12 Each form checked for the "own settings only" rule (16 S129): open the dialog for Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle and Hat Buttons (build one of each on the
  fixture through `gremlin_bindings_add`, [COPY]) and READ each: no child lists. Merge Axis and Dual Axis Deadzone show only **First axis** and **Second axis** with Record Inputs (no "+", no pick list, no **Use This Axis**) (16 S130).
  The ids `editor.mergeAxis.set.axis.first` and the three like it still exist in `LIST` (13 S166).
- F09.13 Chain: set **Steps** to 4 then back to 2 with connections on step 3 and 4 -> shrinking asks first (16 S23, 05 S49); the points on the chart are numbered 1..n. Hat Buttons 8-way to 4-way with a diagonal connected -> asks first (05 S49).
- F09.14 Condition mode test: in the Condition's dialog add the test "current mode is ..." -> it starts with the dialog's own mode chosen, never an empty list (16 S45); choose two modes; the Condition's box draws the test with the
  modes named (16 S76). All/Any joins it with other tests (16 S41). Rename a mode -> the test follows; delete a mode -> it is taken out; a test left with no mode is "unfinished": File > Save asks first and the Run leaves the Condition
  out (16 S44) [COPY]. A Change Mode box whose target is the deleted mode is NOT removed: it is kept with its warning mark and listed in Health
  (`gremlin_health_list`), and the Run leaves it out (04 S46; 16 S91).
- F09.15 Wait form: add a Wait (`gremlin_actions_types` lists "wait" under Logic and Timing; it is offered on buttons and keys, not on axes, 16 S29, S50). The form: wait time at least 10 ms (type 5 -> refused, the field shows the minimum),
  Repeat word choices Hold, Count, Toggle (16 S32); with no loop through the box the repeat setting is greyed (16 S31). New Wait box defaults: 200 ms, Hold, count 2 (contract 3.1).
- F09.16 Map to Mouse box nothing reaches: [COPY] add a Map to Mouse with no connection -> its dialog shows Button mode and all three Motion parts (05 S196); connect it to a button control -> only the button part.
  (critic) Connect it only to Button 12 (never pressed) and delete the box right after this step: a Run would click the real mouse (rules 5, 12).
- F09.17 Unknown kind: open FX-3 -> the unknown box shows with a "can't run" style mark and keeps its connections and place; File > Save, then `gremlin_profile_get {part: "xml"}` still has `type="not-a-real-kind"`, its `<connect>`
  and `<place>` unchanged (16 S5; 05 S69). Its dialog (double click) does not crash; ERR(EDITOR).
- F09.17a A box whose settings can't be read (a hand-edited copy of FX-1 with garbage in one box's `<settings>`, [COPY]): the file opens, the box is KEPT and marked
  "Box settings can't be read"; its hover/Why reads "This box's settings can't be read, so the profile doesn't run it." and the fix line "Open the box's settings and set them
  again, or remove the box."; Health lists it and the red Health number counts it; the Run leaves that box out and every other binding works (16 S5; 01 Health).
  Save writes the box's settings back as they were (not blanked).
- F09.18 A box with a problem shows the warning mark on the box and on its tag in the row's small path with the reason on hover (05 S45; 16 S122): add a Map to vJoy to a vJoy device number that doesn't exist (`bindings.set`) [COPY] -> red mark in
  both windows.
- F09.19 Shared box dialog: a box fed by two bindings (Button 7/8 into one Smart Toggle) shows "Shared with ..." and OK changes it for both (05 S62); the dialog edits a copy until OK (05 S63).
- F09.20 [R] Running: the dialog opens to read, greyed, no OK (05 S32); after `gremlin_run_stop` its OK works again with the kept changes (16 S92, "Run just runs").
- F09.21 The control API's editor ids for a dialog opened from the editor: `LIST(EDITOR)` while open lists the form's `editor.tempo.*` ids and `flowEditor.box.ok`/`cancel`; `LIST(MAIN)` does NOT list them (16 S52; 13 S167).
  `ACT(EDITOR, "<one editor.* id>", {...})` sets a field.

### F10 One Undo list (16 S77, S86, S88-S91, S93; 05 S35-S41, S127; 13 S168)

- F10.1 Every change names itself: after F07.1 the Edit menu reads "Undo Add connection Tempo (short) -> Smart Toggle" (MENU(EDITOR, "Edit")) and the status bar "Last change: ..." (16 S86).
- F10.2 `ACT(EDITOR, "flowEditor.undo")` -> the connection is gone; `flowEditor.redo` -> back; a new change after an Undo clears Redo (16 S91): `LIST(EDITOR)` `flowEditor.redo` becomes `enabled: false`.
- F10.3 One step per gesture: a move of three selected boxes (`flowEditor.select.area` then `flowEditor.box.move` for each box in ONE gesture is several calls; use `gremlin_window_drag` on one of three selected boxes) -> one step (16 S96); Tidy Everything
  of many boxes -> one step named "Tidy Everything"; Align, Distribute -> one step each (16 S89, S100, S101).
- F10.4 50 steps: [COPY] make 55 small changes (`flowEditor.connection.add` and `delete` pairs, or `box.move` calls); press Undo 60 times -> exactly 50 undo (16 S91); the 51st does nothing.
- F10.5 Shared with the pages: after a change in the editor, open the Device Bindings page (`gremlin_actions {window: MAIN, page: "bindings"}`) -> the Undo bar shows "Last change: <the same name>"; pressing the Undo bar's Undo (its declared action, from LIST(MAIN))
  takes the editor's change back and the editor's chart follows (16 S88). The other way: a page change (Rename a row: `bindings.row.rename` id from LIST(MAIN)) -> `flowEditor.undo` takes it back.
- F10.6 The pages' layout steps join the list in time order: make a group change, a name change and a wiring change; Undo three times in either window -> each reverses in the reverse order (16 S89; 05 S127). OSC page address change counts too (F16.14).
- F10.7 Open another profile (`gremlin_profile_load` of another fixture) -> both Undo lists empty (16 S91; 05 S37). Switching the device on a page does not clear the list (05 S37).
- F10.8 Mode deleted: make a step that names Combat (a Combat box's dialog OK) and a step on Default; [COPY] `gremlin_modes_remove {mode: "Combat", confirm: true}` -> only the parts naming Combat go; steps on Default stay; a step left with no part goes (16 S91, 04 S46).
- F10.8a Undo keeps a step it can't play: after F10.8, a step whose part can no longer be put back (its box or mode is gone) stays on the list and Undo answers "That change couldn't be put back."
  (the same text in the editor's status bar and the pages' Undo bar); it does not vanish, and the steps under it still undo (05 S39; contract CANT_PUT_BACK).
- F10.9 The API's journal does not mix: `gremlin_bindings_add` (one API step); `gremlin_undo_list` shows it; the editor's Edit > Undo does NOT take it back and the API's `gremlin_undo` does not take back an editor step (16 S90; 13 S168). The editor chart shows the
  API change at once.
- F10.10 [R] Undo while running: `LIST(EDITOR)` -> `flowEditor.undo` `enabled: true` only when the newest step is a move of boxes; after a wiring change made while stopped it is `enabled: false`, reason "The profile is running." (16 S93; 13 S168).
- F10.11 Undo never makes the profile unloadable (05 S40): an unfinished box (a Merge Axis with no axis) is left out of the step together with its connections: [COPY] insert a Merge Axis, Undo/Redo, `gremlin_profile_get {part: "xml"}` still loads (reload with `gremlin_profile_load`).
- F10.12 A box fed twice stays one box through Undo/Redo (05 S41): Button 7/8 into one Smart Toggle, delete the connection of Button 8, Undo -> the second connection returns into the SAME box id.

### F11 Places, Tidy, Align, Distribute, zoom, view (16 S96-S102; 08 S141)

- F11.1 `ACT(EDITOR, "flowEditor.box.move", {box: "Tempo", x: 300, y: 180})` -> `gremlin_bindings_get` shows `place {x: 300, y: 180}` for that box only; the profile is `unsaved` (16 S96); no recovery copy is written by the move
  (`gremlin_log_since` shows no "recovery" line, and the recovery folder from A2 got no new file after a wait of 70 s [COPY]) (16 S96, 05 S108).
- F11.2 History skips places (16 S97, 08 S141): save the profile once (a copy: `gremlin_profile_save` is allowed on FX-1 only), move a box, save again -> `gremlin_history_list {area: ...}` shows no new entry for the move; `gremlin_profile_diff {a: <saved copy>, b: <open>}` reports no
  difference for a place-only change.
- F11.3 `ACT(EDITOR, "flowEditor.tidy.everything")` -> boxes get saved places (`bindings.get`), one step named "Tidy Everything"; add a box and run it again -> existing boxes stay (16 S100). `flowEditor.tidy.selection` after `select.area` -> only those move.
- F11.4 `ACT(EDITOR, "flowEditor.align", {how: "left"})` and `"top"`, `ACT(EDITOR, "flowEditor.distribute", {how: "horizontal"})` and `"vertical"` (the program's words; "across"/"down" are refused) with three boxes selected -> aligned x or y values read back; each is one Undo step. The choices equal the Device Mapping Editor's
  list (`LIST` of both windows) (16 S101).
- F11.5 `flowEditor.zoomToSelection` (Ctrl+2) and `flowEditor.zoomFit` (Ctrl+1): the status bar zoom changes; keys `ctrl+=`, `ctrl+-`, `ctrl+0` via `gremlin_window_key` -> Zoom in/out/100% (16 S59, S101).
- F11.6 Places travel with the binding (16 S97): `gremlin_profile_export` to a copy path under E:, then `gremlin_profile_load` of the export -> same places. Device Pack: `gremlin_device_export` and `gremlin_device_import` into a copy of FX-1 -> places kept (08 S148). [COPY]
  (critic) If the import offers to create missing Logical Device inputs, clear that "Create" box (it writes the shared Logical Device module file, 08 S64; rule 11).
- F11.7 A box dropped at a point takes that point as its place (16 S99): F06.4 then `bindings.get` place equals the drop point minus the origin (13 S125). The `origin` field exists in the chart's data (13 S125).

### F12 While the profile is running: look, move, nothing else (16 S92-S95, S147; 04 S49)

- F12.1 [FX-1] `gremlin_run_start` (it takes no `wait`; read `gremlin_state` after it). `gremlin_run_command {id: "tools.bindingFlowEditor"}` and the toolbar click still open the editor (16 S147, 13 S162).
- F12.2 The running note reads only "The profile is running." (16 S92): READ(EDITOR); no other new message text.
- F12.3 LIST(EDITOR) -> `enabled: false` with that reason for: `flowEditor.connection.add/delete/moveEarlier/moveLater`, `flowEditor.box.add/delete/duplicate`, `flowEditor.delete`, `flowEditor.flow.insert`, `flowEditor.binding.add`, `flowEditor.box.ok`; `enabled: true` for the
  looking and moving ids (13 S169-S171, S175).
- F12.4 Moves and Arrange: `flowEditor.box.move`, `flowEditor.tidy.everything`, `flowEditor.align`, `flowEditor.distribute` work and make steps (16 S93, S100); `gremlin_bindings_list` unchanged.
- F12.5 `flowEditor.undo` is enabled only when the newest step is a move (F10.10).
- F12.6 Pick, filter, scroll, zoom, select, open a box's settings to read: all allowed (16 S92).
- F12.7 `gremlin_modes_switch {mode: "Combat"}` while running -> allowed; the editor's status bar mode and the gates follow (16 S95).
- F12.8 `gremlin_run_stop` -> the edit actions turn back to `enabled: true`, and the lights clear (16 S113).
- F12.9 Starting a Run with a loop file: F18.1.

### F13 The live layer (16 S105-S114, S107-S112; 06 S196, S201-S203; 13 S147)

Needs the profile running and presses: `gremlin_input_simulate {device: DEV1, kind: "button", id: 3, value: true}` then `value: false` (13 S78; outputs are real: FX-1 uses vJoy and F24 only).
- F13.1 [ON THE USER'S PC ONLY: needs the real vJoy] [R] [FX-1] Open EDITOR showing Button 3. `gremlin_input_simulate` press Button 3 and release after 100 ms (`gremlin_wait_until`). READ(EDITOR) / SHOT within 2 s -> the control, gates, Tempo, and the connection taken are green;
  the path not taken stays grey; Smart Toggle and Map to vJoy show "now on" / "vJoy 1 Button 5 = on" style words (16 S107; picture 05, lead decides wording per PICTURE-CHECKLIST Q14). A Tempo press shorter than 300 ms takes "short".
- F13.2 [ON THE USER'S PC ONLY: needs the real vJoy] Status bar: "Last press: Button 3 -> vJoy 1 Button 5 in <t> ms end to end" and, after the release, "Last release: ..." (16 S112); an axis move reads "Last move" (F13.7).
- F13.3 Fade: SHOT at 1 s and again at 3 s after the event -> lit at 1 s, grey at 3 s (2 s fade, no setting, 16 S107). A new event replaces the lights of the earlier one.
- F13.4 Hover a lit connection: `gremlin_window_click`-less hover is not in the tool list; use `gremlin_window_find` for the connection item and READ `details` for its tooltip -> "Tempo -> Smart Toggle · 0.02 ms" form (16 S111) [GAP: a hover tool; else [USER]].
- F13.5 Stop reason: press Button 2 (Condition, Button 5 not held) -> the Condition box is red with "Button 5 held? no" and the line "stopped here: Button 5 isn't held (nothing on false)" (16 S109); The stop words leave out the pressed binding's own device: a test on a control of the SAME device reads "Button 5 isn't held", and only a test on another device names that device (16 S109);
  `gremlin_binding_explain {device: DEV1, control: "Button 2"}` says the same words (16 S109;
  13 S147: "Condition -> true" connection names, the stop box and reason). Trace Path row (`gremlin_trace_read {points: ["Path"]}`) says the same.
- F13.6 Not run: switch mode to Combat and press a Default-only control -> the gate says "not run: another mode" (16 S109); pause (`gremlin_run_pause`) and press -> "not run: paused".
- F13.7 [ON THE USER'S PC ONLY: needs the real vJoy] Axis: `gremlin_input_simulate {kind: "axis", id: 1, value: 0.42}`, then 0.31 -> the labels 0.42 into the Response Curve and 0.31 out of it show (16 S110). Send 100 values quickly (a `gremlin_api_batch` of 100 simulate calls) -> the label updates no faster than
  Trace's axis rate (`gremlin_option_get` the axis-rate key; default 10 a second); after the last value the label ends on the real final value (16 S110; 06 S203). Count label changes by reading at 100 ms intervals with `gremlin_window_read`.
- F13.8 Count labels: Button 7 and Button 8 both feeding one Smart Toggle: press Button 7 -> Smart Toggle shows once; a fork that joins again (build one on a copy) -> "x2" on the joined box (16 S108). A Wait loop ("round 3") with Hold: press, hold 700 ms (rounds 200 ms),
  read "round 3" or higher; release (16 S108). A plain Wait with no loop shows no number (16 S108, questions 3 a).
- F13.9 Not running: stopped profile shows no lights from presses; `input.simulate` is refused ("not_ready") when stopped (13 S78) so presses can only come from the user [USER]: with the profile stopped the user presses a real button and the lead confirms no lights (16 S113).
- F13.10 No double count: `gremlin_bindings_stats {start: true}` then one press with the editor open and one with it closed, `bindings.stats {read}` -> each press counted once in both cases (16 S114; 06 S197, S201).
- F13.11 Cost with the editor closed (16 S114; 06 S202): `gremlin_perf_latency {device: DEV1, kind: "button", id: 1, count: 10, confirm: true}` with the editor closed vs open; the lead compares to the figure from the 2.0.7 baseline in claude/timings.md; large difference is a fault [GAP: baseline figure].
- F13.12 Closing the editor removes the observer: `gremlin_threads_list` or `gremlin_trace_read` shows no editor observer after close (06 S202) [GAP: the visible name of the observer is not in the spec; use `perf.latency` as F13.11].
- F13.13 [ON THE USER'S PC ONLY: needs the real vJoy] Lit path for a release after a mode change goes in the lane of the mode of the press (16 S95; 06 S38): press Button 3 in Default, `gremlin_modes_switch Combat`, release; the lit path is Default's lane.

### F14 Press to find and Follow Presses (16 S105, S106; 13 S169)

- F14.1 [R] With the editor open and everything shown, `gremlin_input_simulate` a press on Button 9 -> the Setup tree selects it, its path scrolls into view in every lane with one, is outlined and shows "found: you pressed it" (16 S105; picture 07). If simulate does not reach the
  finder (it enters above the driver but the finder reads the input cache), mark [GAP] and use [USER] real presses.
- F14.2 [S] Stopped profile: a REAL press by the user finds the control (16 S105: "whether the profile is running or not") [USER].
- F14.3 Keys and Logical Device don't find: press a key (`gremlin_input_simulate` has no keys; use `test` calls only in a test copy) [GAP] — joystick buttons, axes, hats find (F14.1 with an axis and a hat value).
- F14.4 Follow Presses off (default): show one control (Button 3), then press Button 9 -> the view does not change; the status bar names the control ("Button 9" in the bar, 16 S106). Show everything, press Button 9 -> found.
- F14.5 `ACT(EDITOR, "flowEditor.followPresses", {on: true})` then press Button 9 -> the view switches to Button 9 only; `{on: false}` back; the menu check box is read back with MENU (16 S106); the setting is remembered in the window memory, not the profile (16 S3 table).
- F14.6 Nothing saved changes: `gremlin_profile_state.unsaved` unchanged after pressing (16 S105).

### F15 Engine behaviour you can read from outside (16 S10-S14, S17-S22, S24-S28, S30-S40, S42-S43, S49; 06 S198-S203, S191, S193)

Use presses through `gremlin_input_simulate` (profile running) and read `gremlin_outputs_recent {kinds: ["vjoy", "keyboard"]}`, `gremlin_vjoy_read`, `gremlin_binding_explain`, `gremlin_trace_read`.
- F15.1 [ON THE USER'S PC ONLY: needs the real vJoy] One box one memory (16 S10, S11): Button 7 and Button 8 both feed one Smart Toggle: press/release Button 7 -> vJoy 1 Button 3 on; press/release Button 8 -> off (the same toggle flipped by either) (`gremlin_vjoy_read`).
- F15.2 [ON THE USER'S PC ONLY: needs the real vJoy] A release that reaches two bindings runs both (16 S12): build a fork that joins again on a copy; one press -> the joined box runs twice; read the two output records with `gremlin_outputs_recent`.
- F15.3 [ON THE USER'S PC ONLY: needs the real vJoy] Out point (16 S17, S18): X Axis through the Response Curve: the output equals the curve's changed value; a second connection from the control straight to a Map to vJoy (another axis) gets the unchanged value (compare two vJoy axes with `gremlin_vjoy_read`).
- F15.4 [ON THE USER'S PC ONLY: needs the real vJoy] Condition stop does not stop siblings (16 S22): a point with two connections, the first through a Condition that is false, the second to Map to vJoy -> the second still runs.
- F15.5 [ON THE USER'S PC ONLY: needs the real vJoy] Order (16 S19-S21): Button 6's two outputs; `gremlin_outputs_recent` shows the order of the sends equals the connection numbers; after `moveLater` the order reverses.
- F15.6 Tempo and Double Tap fed by two controls mix their presses (16 S14): connect Button 11 and 12 into one Tempo; a short press on one and a long press on the other -> one memory (read via `binding.explain`); no refusal; the logic checker hint is stage 3 (absent).
- F15.7 Wait box, Hold (16 S29-S33, S36, S38): FX-1 Button 3 long press holds 700 ms -> the key F24 repeats about every 200 ms (`gremlin_outputs_recent {kinds: ["keyboard"]}` times); release stops it within one round; a second press while running is ignored.
- F15.8 Count (16 S34, S38): set the Wait to Count 3 -> exactly 3 rounds then stop; a press during the loop queues one more play of 3 rounds.
- F15.9 Toggle (16 S35, S38): first press starts, the next press stops (without release dependence).
- F15.10 Stop ends loops (16 S36): start a Hold loop, `gremlin_run_stop` while held -> no more F24 records after the stop (wait 1 s, read `gremlin_outputs_recent`); `gremlin_run_start` again -> no loop running. A mode change leaves a loop running.
- F15.11 Loop ends when a round doesn't get back (16 S37): Button 11 (Wait -> Condition false -> nothing): ends after one round.
- F15.12 Release after mode change (16 S13, S43, S33): press Button 5 (Condition current mode is Combat) in Default... use Button 3 Hold: start, `modes_switch Combat`, release -> the loop stops (06 S38).
- F15.13 Pause (16 S39, S40, S49; 05 S95): [R] `gremlin_run_pause`; presses of Button 1 produce no output; a Pause/Resume-bound button still works; a new press that would start a Wait loop is dropped; a running loop continues and its Hold release still ends it.
  `gremlin_run_resume`. Boxes other than Pause/Resume/Load Profile do not run while paused.
- F15.14 Mode test (16 S41-S43, S46): Button 5 in Default -> false path (F24 key) records; switch to Combat -> true path (vJoy 1 Button 8); a Combat child sees "Combat" not "Default" (16 S42): add a mode test with only Default and switch to Combat -> false (inheriting does not count).
- F15.15 Unknown box (16 S5): [FX-3] run the profile, press the control whose path passes the unknown box -> the walk stops there; no crash; the boxes past it do not run; the log has no error beyond the expected line; Health lists it without hanging.
- F15.16 One failing box doesn't stop others (05 S81, S89): Chain with no steps connected does nothing, no error.
- F15.17 [ON THE USER'S PC ONLY: needs the real vJoy] Held vJoy counts per source (06 S191): Button 7 and 8 mapped to the same vJoy button; press both, release one -> still held; release the second -> released (`gremlin_vjoy_read`).
- F15.18 [ON THE USER'S PC ONLY: needs the real vJoy] Chain steps (05 S56, S89): FX-1 Button 10: three presses step through vJoy 1 Button 9, F24, vJoy 1 Button 10 in order.
- F15.19 Kept memory across modes (16 S13): toggle Smart Toggle on in Default, switch to Combat and back -> still on.

### F16 The four binding pages (16 S116-S138, S123-S126, S132-S136; 05 S12-S20, S126, S131, S138, S142; 09 S129-S135)

Pages: `gremlin_actions {window: MAIN, page: "bindings"}` then "keyboard", "logical", "osc" (page names from the first answer).
- F16.1 [FX-1] Device Bindings page for DEV1, mode Default: READ -> Button 1 row shows the plain chip (one Map to vJoy output) (16 S116); X Axis shows the small path "Response Curve ... -> [vJoy 1 . X Axis]" with the green bar (16 S117, S123); Button 3 shows the fork
  short/long with the Smart Toggle and Wait loop with a turn-back arrow and the word "repeats" (16 S117); Button 2 shows the Condition true branch; Button 5 the mode test. SHOT (picture 01). Texts per 16 S117; the settings words after the dot are a question for the lead (PICTURE-CHECKLIST Q1).
- F16.2 No small arrow at a row's left, no action tree under a row, no action pane beside the list (16 S124) on all four pages: READ each page; `LIST` has none of the removed ids (F21.5).
- F16.3 Button 6 (two bindings) shows two paths, one per line in the order of the starts; a control with four bindings shows three and "+1 more bindings" (16 S118) [COPY: add four bindings to Button 14]; hover shows all of them.
- F16.4 A path of more than six tags folds into "... +N" after the sixth with the whole path on hover (16 S119) [COPY: Chain with 8 boxes].
- F16.5 Small path equals on all four pages (16 S120): the same binding via Logical Device page (`gremlin_bindings_add` on a Logical Device input) and Keyboard page (a key), OSC page (an OSC input added with `gremlin_osc_*`? use the page's Add...) show the same tag words.
  (critic) Adding an OSC input or a Logical Device input writes OSC's / the Logical Device's module file, shared by every profile (rule 11): on the user's program use only an EXISTING OSC or Logical input for the binding; the Add... part runs only on the test copy (F16.C2).
- F16.6 It changes at once (16 S120): make a change in the editor, in Undo, with `gremlin_history_restore`, and with `gremlin_bindings_set`; READ the row after each -> new text (no re-open).
- F16.7 Hover picture (16 S121): `gremlin_window_find` the Button 3 row, then READ its hover popup (`gremlin_window_popups`) -> a small chart with Mode and Claim gates, the line "Double-click the row or press Enter to open it in the Binding Flow Editor." and a button **Edit in Flow Editor** (its action is `bindings.row.editInFlow` and does the same, 16 S121, S133). SHOT.
  Hover cannot be held by the tools: [GAP] [USER confirms the look].
- F16.8 Row menu (16 S132-S134; picture 02): open the right-click menu on Button 3 (`gremlin_window_click {window: MAIN, at: <row>, button: "right"}`) and `gremlin_menu_read` -> in order: Undo, Redo; Edit in Flow Editor (Ctrl+E shown), Insert (a submenu); Rename, Clear Name, History, Find uses...; Module Setup..., Appearance...;
  Delete actions... (red, last of these); the Group, Groups and Order sections below it as before. No "Add Action". Axis rows also hold Sensitivity... between Module Setup... and Appearance.... SHOT of the open menu (picture 02 differs: no Insert/Clear Name: statement wins).
- F16.9 Insert submenu on a row: same list, order and hiding as F06.1; choose Map to Keyboard on Button 1 [COPY] (`ACT(MAIN, "bindings.row.insertItem", {row: "Button 1", item: "map-to-keyboard"})`) -> ONE Undo step named "Insert Map to Keyboard"; the row's small path updates; the box is connected from the control's first binding after its other connections (16 S134).
  The shared Undo bar reads "Last change: Insert Map to Keyboard" (PICTURE-CHECKLIST P58). On a control with no binding in the mode it makes the first binding. A kind the control doesn't suit is refused with `why_not`.
- F16.10 [R] Running: the Insert menu is not shown and `insertItem` is `enabled: false`, "The profile is running." (13 S164, 16 S149).
- F16.11 Ways in from a row, each opens EDITOR at that control (16 S133, S136-S138, S142; 13 S163): `ACT(MAIN, "bindings.row.editInFlow", {row: "Button 3"})`, then the menu item, double-click (`gremlin_window_click {count: 2}`), Enter (`gremlin_window_key {keys: "enter", item: <row>}`), Ctrl+E
  (`gremlin_window_key {keys: "ctrl+e"}` with the row selected); each time EDITOR (already open) is raised and shows Button 3 only. Repeat on Keyboard (`keyboard.row.editInFlow`), Logical Device (`logical.row.editInFlow`) and OSC (`osc.row.editInFlow`) pages.
- F16.12 Several rows selected: Enter, Edit in Flow Editor and Insert act on the first selected control in list order and the editor shows only that control (16 S137).
- F16.13 A single click only selects; double-click on a group heading, the fold arrow and a name being renamed keep their old behaviour (16 S125, S136): click, READ that no window opened; double-click a group heading -> folds.
- F16.14 Settings that are not actions stay in the menu: OSC page Edit Settings... and Change Address..., Logical Device page Assign Hardware, Module Setup... (16 S125); OSC rows' own menu items (09 S135) stay.
- F16.15 Delete actions... (05 S48): [COPY] on Button 12 -> shared question, then the binding is cleared as one Undo step; `Undo` restores.
- F16.16 Find bar filters work as before (16 S123): Ungrouped, No bindings in this mode, Binding output not found; Appearance; group, order, Rename; live lights and bars on Device Bindings; jump to pressed input (05 S131) [R, simulate a press]; Clear Name clears a custom name (16 S132).
- F16.17 Row text of "Bindings" word and count (05 S142): "Bindings [n]" per row, n counts starts.
- F16.18 Output not found: the red warning with tooltip is on the tag in the small path and on the chip on a plain row (16 S122; 05 S138) [COPY: F09.18 fixture].
- F16.19 Keyboard page, Logical Device page: a key's binding is edited in the editor (05 S74); the OSC page has no Undo list of its own (09 S131): an OSC address change is a step on the shared list (F10.6); a new OSC input has no binding and shows the no-binding row (09 S130); OSC feedback rows are not action rows (09 S156).
  (critic) The OSC address change (also in F10.6) and the new OSC input change OSC's module file: test copy only (rule 11, F16.C2).
- F16.20 Page Undo bar: shows "Last change: ..." and its Undo takes back a change made in the editor (F10.5); the page opens without the old action pane in a 360 px narrow window: `gremlin_window_resize` MAIN to its minimum -> the page still works (05 S135).

### F17 Options: Add Action Menu (16 S51, S135; 05 S6, S8)

- F17.1 `gremlin_options_list` -> section Actions, group Add Action Menu keeps its name and place (01 S53). Reference is not in it, Wait is (16 S131).
- F17.2 [COPY] Hide a kind and move another with `gremlin_option_set`; read back with `gremlin_option_get`; F05.2, F06.1, F16.8 follow (F06.2 holds the steps). Restore afterwards.
- F17.3 The Options text uses "select", never "tick" (page 16 "Words": select, never "tick"; RB8; 01 S53; test_checkbox_words): READ the Options window; no "tick".

### F18 Health, Search, loop in a file, Help (16 S25-S27, S148; 01 S197, S269-S272; 06 S199, S200)

- F18.1 [COPY] [FX-2] `gremlin_profile_load` of the loop file -> opens WITHOUT hang (16 S27, 06 S200); `gremlin_health_list {check: "loop"}` -> one line "Loop without a Wait box" naming the boxes, `fix` "Open the Binding Flow Editor and route one connection through a Wait box, or remove it." (13 S74).
- F18.2 Health window: `gremlin_window_open {id: "tools.health"}`; READ -> a "Loop without a Wait box" check with a count in the sidebar, follows "Look in" (All profiles / This profile only); the ⚠ hover "These boxes loop without a Wait box, so the profile leaves them out."; the Why text (contract 3.14, 01 S271) (01 S270). The toolbar's red Health number includes the loop count (01 S197): READ MAIN's toolbar.
- F18.3 Open on that line: `ACT("Health", "<the line's open id>")` (id from LIST("Health")) -> the EDITOR opens at that control with the loop drawn (16 S148, 01 S272); another Health line keeps opening its binding page (01 S272).
- F18.4 Run a loop file (16 S26, 06 S199): `gremlin_run_start` -> the profile starts; only the loop's boxes are left out; every other binding works (press Button 1); `gremlin_log {which: "system"}` has one line "These boxes loop without a Wait box, so the profile leaves them out: <names> (<control>, Mode <mode>)." Stop. (D6: the line is in the USER log, not system.log: read it with log {which:"all", contains:"leaves them out"}; 16 S26, 06 S199.)
- F18.5 Search: `gremlin_search_query {query: "Tempo"}` finds the binding text and does not hang on the loop file (16 S27, 06 S200); the axis row warnings show without a hang (16 S27).
- F18.6 Help: `gremlin_help_get {topic}` for the editor topic, for each action's topic including Wait (05 S11); `gremlin_help_search {text: "Wait"}`; the Device Bindings help topic no longer talks about the action tree (device_bindings_actions rewritten). The Library help topic (stage 2) may be absent.
- F18.7 Glossary words: the glossary row "Stopped" for the run state (16 S57); the words "Flow window", "tick" and "Wire" (on screen) must not appear in any editor, row or menu text (16 S56; RB8): collect all READ texts of F01-F16 and look at them once.
- F18.8 History: a save with a changed binding makes an entry per input titled Added/Changed/Removed (08 S2); Before/After shows boxes and connections as readable lines (08 S30); a place-only change makes none (F11.2); a wiring loop through a Wait is compared without a hang (08 S143); `gremlin_history_restore` of an input puts it back as an unsaved change (08 S40) [COPY].
- F18.9 Search reads connections (16 S4): `gremlin_search_query` for a vJoy output used in a Tempo's far box finds the binding.
- F18.10 Device Library: Copy and Restore carry boxes, connections and places (10 S69, S79, S82): `gremlin_library_save` of FX-1's device configuration, `gremlin_library_get {key, part: "contents"}`; `gremlin_library_copy` to a second device; compare with `gremlin_profile_diff` (no place/id differences) [COPY].
  (critic) `gremlin_library_save` and `copy` write into the user's Device Library: run F18.10 on the TEST COPY only (rule 11); on the user's program only `gremlin_library_list` / `get` (read).
- F18.11 `gremlin_profile_diff {a, b}` of FX-1 vs FX-1 with one extra connection -> names boxes and connections, never ids or places (13 S150; 08 S146).
- F18.12 Auto Mapping Tool (08 S90, S95, S98): Tools > Mapping > Auto Mapping Tool on a copy makes Map to vJoy boxes; "Overwrite used inputs" removes boxes and connections it replaces and leaves no unused boxes behind [COPY]. Every box reached counts as using an input (08 S98).
- F18.13 Plugin Applier (15 S9; 13 S187): `gremlin_plugins_list`; if a plugin exists that applies bindings, its Undo is its own list (16 S90). [GAP if no plugin installed: use `bindings.connect` as the stand-in, F21.7.]

### F19 The "Update your files" window (16 S277-S317; 01 S263-S268; 13 S161, S184, S186; PICTURE-CHECKLIST section 7)

Two places to check it: the installed program's FIRST start on the user's real files (F19.1, unavoidable and already backed up by the runbook's step 6), and a test copy over FX-5 for the full picture content (F19.2 on). The window opens only when old-layout files exist
and never again once they are converted (16 S280); `LIST(CONV)` on a closed window answers `not_ready` (13 S161).
- F19.1 [USER decides] [COPY: the user's real data, backup in place] First start of the installed program: `gremlin_windows` -> CONV is listed BEFORE any profile loads (16 S277; `gremlin_profile_state` shows no profile or a new empty one). READ(CONV) -> title
  "Update your files for the Binding Flow Editor" (title bar "Gremlin-Platforms R2 1.1.0 - Update your files for the Binding Flow Editor", 01 S265); headings in order Profiles (n), Device Library configurations (n), Recovery copies (n), OSC (1) only if a Feedback row must change;
  empty headings left out; the two top sentences (16 S278). SHOT. The MCP pipe must answer at this moment: if it does not, record it as a fault (13 S161).
- F19.2 [FX-5] Test copy over FX-5 (started with `--test-home`, from explorer or the harness the lead names, never from a Claude shell for a copy that must outlive the session): CONV shows 3 profiles, 5 configurations (device name · configuration name, an autosaved
  one marked "autosaved"), 1 recovery copy ("<file> (recovery copy)") and, with a Feedback row, OSC (1) (16 S277, S313). A copy over a home with no old files never shows CONV (13 S186). SHOT (picture 12).
- F19.3 `LIST(CONV)` -> `convert.chooseZip`, `convert.saveZipAndConvert`, `convert.notNow`, `convert.showZipFile`, `convert.deleteOldFiles`, `convert.keepThem` with enabled states (13 S184): before conversion Save Zip and Convert enabled only with a usable zip path.
- F19.4 Zip path box: default `Gremlin Platforms old layout <date>.zip` in the person's Documents folder (16 S283). `gremlin_window_set` the path box to empty -> `saveZipAndConvert` `enabled: false` with one short line why (16 S284); a path in an unwritable folder (`C:\Windows\x.zip`) -> disabled with a line;
  a path inside the data folder's `Old layout (before Binding Flow)` folder -> disabled with its own line (16 S285). `ACT(CONV, "convert.chooseZip", {path: "E:/RustBuild/tmp/check-stage1/old-layout.zip"})` -> the path box shows it with no dialog.
- F19.5 Not Now: `ACT(CONV, "convert.notNow")` on the test copy -> every file unchanged (compare the test home's data folder file list before and after, listing only that named folder), the program starts with a NEW EMPTY profile and does NOT ask Forget It / Keep (16 S282, 01 S266);
  the old profile is still the last used; restart the copy -> CONV comes back (16 S280). [USER restarts the user's own program; the lead restarts the test copy]
- F19.6 Start minimized or at Windows start-up: the window does not open, the tray tooltip says "Your files need updating." (`gremlin_tray_state`), and CONV opens when the main window is opened (16 S281, 01 S264) [test copy, minimized start flag from the harness; GAP if the harness has none].
- F19.7 Zip and convert: `ACT(CONV, "convert.saveZipAndConvert")` -> progress "n of m" with the file name; during it `convert.notNow` and a second `saveZipAndConvert` do nothing and the window can't be closed (16 S294) (read at 100 ms intervals with `gremlin_window_read`).
- F19.8 Result (picture 13): READ(CONV) -> green "All 9 files were converted and checked." (n = the real count), "The originals are saved in <zip path> (<size>).", button **Show Zip File** (not "Show in Folder"), one row per file with a green check and "same controls, actions and outputs"; the FX-5 shared Tempo row shows
  the amber "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)" (16 S295, S297, S307); a file with no such case shows no extra words; lines for unused library actions kept as boxes and for "not carried over" inputs (16 S316, S317); dropped elements listed (16 S297). SHOT.
- F19.9 The zip: `ACT(CONV, "convert.showZipFile")` opens File Explorer on it [USER sees it]; the lead reads the zip's listing: unzip a COPY into E:/RustBuild/tmp/check-stage1/unzipped (new empty folder) with Python `zipfile` (arguments only) and check every original is there with its place under the data folder and its size (16 S286, S287);
  unzipping over a copy of the data folder gives back the old files byte for byte (16 S286).
- F19.10 The Old layout folder: originals moved into `Old layout (before Binding Flow)` in the data folder, converted files written under their old name in their old place (16 S289); the program never reads the Old layout folder again (restart: CONV does not list its files, 16 S280).
- F19.11 Converted files are version 17 and same meaning (16 S290, S292, S314): `gremlin_profile_load` of each converted profile (on the test copy), then `gremlin_profile_get {part: "xml"}` -> `<profile version="17">` with `<binding>` and `<connect>`; compare the controls, actions and outputs with the old file's by reading the zip's copy
  of the old text (the lead's own comparison) and with `gremlin_bindings_list` counts; a binding that held a Root label "Root" has no Note; another label became the Note (16 S315). `gremlin_profile_state.unsaved` is false right after the load (16 S293) and `gremlin_history_list` has no entry from the conversion (08 S144).
- F19.12 Same ids on repeat (16 S290): convert a second copy of the same old file in a second test home -> `gremlin_profile_get {part: "xml"}` texts are identical.
- F19.13 After the report: the question "The old files are no longer needed by this version. Delete them to clean up?", the small line "They are in the zip above. Keeping them does no harm: this version never reads them again.", the box naming `Old layout (before Binding Flow)\` with "n files · size · in your Gremlin Platforms data folder",
  a red **Delete Old Files...** and the main button **Keep Them** (16 S298). NEVER press Delete Old Files: `LIST(CONV)` shows `convert.deleteOldFiles` with `destructive: true`; read its text and state only. The question of 16 S299 (Delete / Cancel) is checked only by its words in the test copy's source if at all [GAP: 16 S299 cannot be exercised
  while Delete Old Files is not to be pressed; the lead reads the words from the spec and the window's own declared args via LIST].
- F19.14 `ACT(CONV, "convert.keepThem")` -> window closes, folder stays, the zip is untouched, the program continues to the main window and opens the last profile (now converted) (16 S300).
- F19.15 What's New after the window (01 S268): the bar shows on the main window AFTER CONV closes; the update check and once-only start messages wait until CONV is closed (`gremlin_whatsnew_list`, READ(MAIN)).
- F19.16 A file that fails (16 S296, S301): [COPY] on the test copy put a damaged old profile (truncate one copy of an old XML to half) in the TEST COPY's profile folder (critic: not PROFILES of section 1, which is the user's folder; read the copy's folder from `gremlin_program_paths` on the copy), start -> "7 of 9 files were converted and checked." style line with that file listed with a plain reason; the failed file stays old layout in its place; the clean-up question still shows and
  its Delete Old Files text says only the converted files' originals go (16 S301). The window then shows again at the next start for the failed file (16 S280).
- F19.17 A damaged zip or unwritable zip place (16 S287, S288): [COPY] point the zip path at a read-only folder on E: -> the window says so, nothing moved, buttons as before; a damaged zip is hard to make through the UI [GAP: only a unit test can: note the cargo test names from the contract].
- F19.18 Crash safety (16 S291): [GAP] kill the program during conversion on the test copy (`Stop-Process` of the copy's pid only) and restart -> each file is either whole version 17 or its original is still in the Old layout folder and listed again. Timing a kill inside a short conversion is hard: [USER agrees to a big FX-5 so it lasts seconds].
- F19.19 A shared Tempo/Smart Toggle with an OSC Feedback row (16 S311, S312): after converting FX-5 with a Feedback row, `osc` page's feedback row shows the first copy's name and "(+n copies)"; choosing another action replaces the list; OSC (1) was listed and OSC's module file was converted with the rest (16 S313).
- F19.20 Window position: centred on the main window's screen each time, no saved place (01 S265): read the window's place with `gremlin_window_state` after two openings.
- F19.21 Single file variant and "This file uses the old layout. Update it to open it." box: F20.

### F20 Old-layout files opened from elsewhere, and automatic loads (16 S303-S306, S302; 13 S185; 01 S267; 08 S151)

- F20.1 [test copy] `gremlin_profile_load {path: <an old-layout profile outside the data folder, e.g. a copy on the Desktop of the test home>}` -> `failed` with "This file uses the old layout. Update it to open it." and CONV does NOT open (16 S305, 13 S185). The same for `gremlin_profile_import` and `--profile` (log line, new empty profile; checked at the copy's start).
- F20.2 Through a window: File > Load Profile... (command id from `gremlin_commands`) with a file dialog is not drivable by these tools: [GAP] use the declared action of the load window if one exists in `LIST(MAIN)`; otherwise [USER] picks the old file by hand -> CONV opens with that ONE file listed, asks for the zip, reads it back, converts in its own place, with NO Old layout folder and no clean-up question (16 S303).
- F20.3 Not Now there -> nothing opens or changes, and the message "This file uses the old layout. Update it to open it." shows once with the **Update Files...** button; `ACT(MAIN, "message.updateFiles")` (13 S184) opens the window again (16 S304).
- F20.4 Auto-load for a program or game (16 S305): [GAP] needs a rule and a running program: [USER] only if the lead wants it; else read the spec words only. The control API's profile.load is covered by F20.1; the Load Profile action by a profile that runs it: GAP.
- F20.5 Device Pack in the old layout (`.gmap` number 2, FX-6): `gremlin_device_import {path: <FX-6>}` -> "This file uses the old layout. Update it to open it." (16 S303, 08 S151); the Import Device window path opens CONV for that one file [USER or declared action].
- F20.6 A pack newer than 3 is refused with "Update the program to import it." (08 S60) [GAP: needs a made-up number 4 pack: hand edit a COPY of a pack's number to 4 and import it].
- F20.7 Export Device writes number 3: `gremlin_device_export {device: DEV1, path: <copy path>}` then Python `zipfile` read of its `.gmap` -> format number 3 (08 S55, S60) [COPY].
- F20.8 History entry in the old layout (16 S302; 08 S145): the user's own History from 2.0.7 holds old-layout entries after the real first start: `gremlin_history_list` -> an old entry still lists; Before/After in the History window shows it as if new layout; `gremlin_history_restore {id, which: "before"}` of an old whole profile writes a copy in the new layout; of an
  old input puts the input back in the new layout [COPY, on a copy of the user's profile: restore only on FX-1-based test copy: make a History entry in a test copy home before conversion].
- F20.9 Library configurations: Device Library Make Active / Restore of an old-layout configuration opens CONV for that one file (16 S303) [needs the test copy with FX-5, UI-driven: use LIST of the Device Library window].

### F21 The control API and the declared action ids (13 S68, S71, S72, S74, S147, S150, S161-S188; 16 S149-S150; contract 3.11, 3.12)

- F21.1 `gremlin_actions {window: EDITOR}` -> the ids of contract 3.11 all present with text, `enabled`, `reason`, `destructive`, `undoable`, `shortcut`: `flowEditor.undo, redo, show.control, show.everything, setup.select, setup.filter, followPresses, zoom, zoomToSelection, zoomFit, panel.fold, panel.pin, panel.reset, help,
  shortcuts.open, window.close, gate.open, select.box, select.connection, select.area, select.all, select.none, box.move, align, distribute, tidy.everything, tidy.selection, connection.add, connection.delete, connection.moveEarlier, connection.moveLater, binding.add, binding.moveEarlier, binding.moveLater,
  box.add, box.delete, box.duplicate, delete, box.edit, box.set.label, box.set.activateOnPress, box.set.activateOnRelease, box.ok, box.cancel, library.select, library.filter, flow.insert`. List what is missing or extra. Check `checked` on `flowEditor.followPresses`, `shortcut` on Undo, Redo, Duplicate.
- F21.2 `gremlin_actions {window: MAIN}` -> `tools.bindingFlowEditor`, and per page `<page>.row.editInFlow`, `<page>.row.insertItem` for bindings, keyboard, logical, osc (13 S163, S164); not `tools.actionLibrary`.
- F21.3 `gremlin_actions {window: CONV}` while open lists the six `convert.*` ids; `message.updateFiles` is one of the message box's actions.
- F21.4 Arguments are checked: `ACT(EDITOR, "flowEditor.zoom", {percent: "abc"})` -> `bad_args` naming it; `ACT(EDITOR, "flowEditor.connection.add", {})` -> `bad_args` naming `from` and `to`; a row name matching two rows -> `bad_args` listing them (13 S122, S124).
- F21.5 Removed ids answer `not_found` (13 S166): `ACT(MAIN, "bindings.action.delete")`, `bindings.row.addAction`, `editor.binding.move`, `editor.node.add.sibling`, `editor.pane.ok`, `editor.selector.add.action`, `editor.bindingAction`, `editor.reference.share.action`, `editor.mergeAxis.add.mergeAxis`; and the `keyboard.action.*`, `logical.action.*`, `osc.action.*`
  ids. Spot check at least 10 of the 36. `gremlin_commands` has none of them.
- F21.6 `gremlin_bindings_list` (13 S71): each row is a start `{id, device, device_name, mode, input {type, id, name, custom_name}, actions (box names in connection order), inherited_from?}`; with `mode: "Combat"` a control that Combat inherits shows `inherited_from: "Default"` (16 S73). `gremlin_bindings_get {id}` -> `boxes: [{id, kind, name, properties, place?}]`,
  `connections: [{id, from {box, point}, to {box}, order}]`, no parent/selector/index (contract 3.12).
- F21.7 `gremlin_bindings_add {device, input, action: {type, settings}}` [COPY] -> a start with one box connected; answers `{id, box, changed, undo: true}`; `action.settings` that carries other actions -> `bad_args`. `bindings.connect {from, point?, to?, action?, order?}` (tool if present, else CALL) -> `{id, box?, changed, undo: true}`; a loop without a Wait box -> `refused`
  with "Not connected: that would make a loop without a Wait box."; wrong input type -> `refused` with the type sentence; unknown id -> `not_found`; both `to` and `action` -> `bad_args`; `order: 1` puts it first (13 S187). `bindings.disconnect {id}` -> removes that connection only; the boxes stay (13 S188). Each is one API journal step (`gremlin_undo_list`), and the editor chart shows each at once.
- F21.8 `gremlin_bindings_remove {id}` on a start removes it with the boxes only it reaches; on a box removes that box and its connections and the boxes after it stay (13 S72). `gremlin_bindings_set {id, settings, note, treat_as}` on a box; `treat_as` on a binding with connections needs `confirm: true`.
- F21.9 `gremlin_bindings_move {id, to}` orders starts only (F08.7); `gremlin_actions_types` -> each kind with `points` and `changes_value` (Response Curve and Axis Sensitivity `changes_value: true` with an `out` point; Condition `true`/`false`; Tempo `short`/`long`; Double Tap `single`/`double`; Dual Axis Deadzone `first`/`second`; Axis Delta positive/negative; Split Axis lower/upper; Chain numbered by `steps`;
  Hat Buttons one per direction; Merge Axis, Smart Toggle, Wait one point) and `wait` present, `reference` absent (16 S47, S48; contract 3.12).
- F21.10 `gremlin_profile_state` -> `settings_open` replaces `pane_open` (13 S68); true while a box dialog has edits (F09.8); `edit_locked` true while running.
- F21.11 `gremlin_binding_explain {device, control, value}` (13 S147): names each box, the connection in and out ("Condition -> true", "Tempo -> long"), where it stopped and why, and the round of a box that ran again; runs nothing (compare `gremlin_outputs_recent` before and after: unchanged).
- F21.12 `gremlin_bindings_stats {start}` / `{read}`: a binding is a start; counts per start (06 S197) (F13.10).
- F21.13 `gremlin_health_list {check: "loop"}` accepted as a check name (13 S74, F18.1).
- F21.14 `gremlin_profile_diff` / `gremlin_history_diff` names boxes and connections and never a place or id (13 S150; F18.11).
- F21.15 `window.open {id: "tools.bindingFlowEditor", args: {device: DEV1, control: "Button 3", mode: "Default"}}` through `gremlin_call {name: "window.open", args}` (the tool takes `id` only) shows that control; an unknown control -> `not_found`; one that several share -> `bad_args` listing them (13 S162).
- F21.16 `gremlin_window_read {window: EDITOR}` reads rows with the action id and `exempt` markers (13 S127): no acting control without an action: list controls in READ(EDITOR) that have no id and are not value controls: each is a fault.
- F21.17 The generated reference is current: `python tools/control_api_reference.py` output (regenerated by the runbook's postbuild) lists the 6 convert ids, the new calls `bindings.connect`, `bindings.disconnect`, and every new MCP tool (13 S83; guard control_api_guard.rs). Read-only: diff the regenerated text against `claude/control-api-reference.md`; note which new calls have no tool.
  (critic) NOT read-only: the tool always rewrites `claude/control-api-reference.md` (and with `--refresh` also `claude/control-api-help.json`, starting a test-mode copy). Run it only in the batch build's worktree, read `git diff --stat` of those two files, then put them back with `git checkout -- claude/control-api-reference.md claude/control-api-help.json`; or compare `gremlin_help` output with the committed reference instead (section 5 item 16).
- F21.18 `gremlin_window_read` `details` for the editor lists the box `origin` and `place` data the API names (13 S125, S170-S171): `flowEditor.select.area {x, y, width, height}` in drawn chart points selects the same boxes the drag would.

### F22 Save, load, round trip, recovery (16 S3, S5, S65, S96-S98; 05 S64-S67, S69, S107, S108)

- F22.1 [FX-1 copy] `gremlin_profile_save` (on the fixture only) then `gremlin_profile_get {part: "xml"}` -> `<profile version="17">`; `<binding id>`, `<connect id point to>` with `point="out"` on single-point boxes, `<place>` only on moved boxes, `<lane mode>` only on boxes nothing reaches (contract 3.1); no `<action-configuration>`, no `<root-action>`.
- F22.2 Reload and compare: `gremlin_profile_load` of the saved file then `gremlin_profile_get {part: "xml"}` -> identical text, and `gremlin_bindings_list` and `gremlin_bindings_get` for each start identical; `gremlin_profile_state.unsaved` false (16 S3; 05 S64).
- F22.3 Boxes nothing reaches are saved (05 S65): F06.4's loose box survives save and load; its connections too.
- F22.4 Unfinished boxes: save asks before leaving them out with their connections ("Save without them / Cancel", 05 S66): [COPY] a Merge Axis with no axis; `gremlin_profile_save` -> `{ran: false}` / the question via `gremlin_window_popups`; answer through the popup's declared action.
- F22.5 A connection to a missing box opens without a hang: [COPY] a fixture with `<connect to="no-such-id">` (hand edit) -> `gremlin_profile_load` succeeds with a warning "1 connection to a box this profile doesn't have was left out: ..." (05 S67; FIXTURES report); the file changes only at the next Save.
- F22.6 Other versions: `gremlin_profile_load` of a file with `<profile version="18">` (a copy edited) -> "This profile is of version 18; only version 17 can be read." (04 S25; contract 3.14).
- F22.7 Recovery copy (05 S108; 04 S94): [COPY] change FX-1, wait 70 s without saving; a recovery file appears in the recovery folder; the offer after a crash [GAP: kill needed; the lead kills only the test copy's pid]. Moves alone write none (F11.1).
- F22.8 Damaged: a profile with a broken connection opens; an Undo step that can't be read is kept and reported (05 S107) [GAP: needs a damaged journal; a unit test covers it].
- F22.9 Large profile: FX-4 saves and loads (F04.11).
- F22.10 Modes: `gremlin_modes_add`, `gremlin_modes_rename` change the Condition tests and Change Mode actions that name the mode (04 S44; 05 S71, F09.14).

### F23 What's New bar, Help topics and words (01 S268; 05 S11; 16 S56, S60)

- F23.1 After the update window (F19.15) the What's New bar shows; `gremlin_whatsnew_list` has the 2.0.7 entry with the new lines for the Binding Flow Editor (the lead reads the entry; the user decides its wording [USER]). No version bump (2.0.7 stays).
- F23.2 Help topics exist: `gremlin_help_get {topic}` for "Binding Flow Editor" (opened by F1), "Wait", each action; they use "connection", "box", "Plain actions", "Fits"; no "Reference" topic (05 S11). The Action Library topic is stage 2: absent is fine.
- F23.3 The row-menu and toolbar help lines: `gremlin_help_search {text: "Edit in Flow Editor"}` finds the Device Bindings help (rewritten).

### F24 Windows that must still open (regression of untouched windows)

- F24.1 `python tools/open_every_window.py` is the runbook's step; here only the lead's MCP pass: `gremlin_window_open` for each command in `gremlin_commands` that opens a window (Health, Search, Mapping Editor, Device Library, Logical Device, Trace, Options, Manage Modes, History) and ERR(w) for each: no QML error. The Device Mapping Editor's menus are unchanged after the shared
  side panel and shortcuts window changes (01 note on `SidePanel.qml`, `ShortcutsWindow.qml`; 16 S5 table): MENU(that window, "View") is as in 2.0.7, its Keyboard Shortcuts window lists only its own keys.
- F24.2 Options > Actions > Add Action Menu (F17); Options > Actions > Text to Speech holds one line "You'll find the voice settings in Voice Settings." with a button (01 S202).
- F24.3 The Sensitivity window (05 S152-S157): open from an axis row's menu; Save writes the axis binding as an Axis Sensitivity or Response Curve box and one Undo step per axis; reopening reads it back; Save on several axes is one step per axis (05 S127, S156) [COPY].

### F25 Finishing

- F25.1 Close EDITOR; `gremlin_profile_load` of the user's own profile noted in A2 (only if it was open); `gremlin_profile_state` -> same path and `unsaved` false; restore options changed in F06.2/F17.2 with `gremlin_option_set` from the values noted; `gremlin_trace_off`; `gremlin_run_stop` if running.
- F25.2 (used earlier as "open the fixture") `gremlin_profile_load {path: PROFILES/check-stage1-pictures.xml}` after rule 3's check.
- F25.3 `gremlin_window_errors {all: true}` minus the A6 baseline -> the final fault list; `gremlin_log {which: "errors", lines: 200}` -> the program's errors during the check.
- F25.4 Delete the check fixtures from PROFILES only when the lead says; they are the lead's own files (names start `check-stage1-`).
- F25.5 (critic) Put back every user value noted in A9 (options, MAIN and EDITOR place and size, panel widths, pin, fold, Follow
  Presses off) and READ each back (`gremlin_option_get`, `gremlin_window_state`, MENU(EDITOR, "View")). If no user profile was open
  at A2, tell the lead the last-used profile is now a fixture (01 S9) and that the Recent list holds `check-stage1-` files.
- F25.6 (critic) No check leftovers in the user's folders: the recovery folder from A2 holds no `check-stage1-` recovery copy (F22.7),
  OSC's and the Logical Device's module files are byte-identical to the runbook backup (`gremlin_program_paths` for their paths;
  compare with Python `filecmp`, arguments only), and the Device Library lists no `check-stage1` configuration. Remove nothing by
  hand: report to the lead.

## 3C. Checks added by the critic (critic)

Added 2026-12-24 by CHECK-PLAN-CRITIC after comparing the plan with every "(not built yet: BINDING-FLOW stage 1)" statement on
pages 01, 04, 05, 06, 08, 09, 10, 13, 15 and 16 and with the contract (3.11, 3.12, 3.13, 3.14). Each id names the group it runs
with (F02.C1 runs with F02); the same marks and rules apply, including rules 11 and 12.

- F01.C1 (critic) Ctrl+E does not clash (16 S115; 01 S260): open the Device Mapping Editor, select a mapping,
  `gremlin_window_key {window: <its title>, keys: "ctrl+e"}` -> Edit Mapping opens as in 2.0.7 and EDITOR is not opened or raised. On a
  binding page with NO row selected, Ctrl+E does nothing.
- F01.C2 (critic) Main window menus (01 S65, S66, S68): MENU(MAIN, "File"), "View", "Tools" -> the rows of 01 S65, nothing greyed in the
  main window, Binding Flow Editor only under Tools › Mapping. [R] the Command Palette still lists Binding Flow Editor while running.
- F02.C1 (critic) Greyed, not hidden, in the editor (01 S66; 16 S58-S60): [R] MENU(EDITOR, "Insert"), "Edit", "View" -> Insert, Delete and
  Duplicate are still listed and read as greyed; [S] with nothing selected, Delete and Duplicate are greyed. Record each row's enabled flag.
- F02.C2 (critic) No Apply or Discard for the chart (16 S77): READ(EDITOR) -> no Apply, Discard or Save-the-chart button; after F07.1 the
  change is in `gremlin_bindings_get` at once and the EDITOR and MAIN titles show `*` (04 S103).
- F02.C3 (critic) The chart's right-click menus (16 S15, S21, S81; 04 S76; contract 3.11 "the canvas right-click menu's rows"): the plan
  never opens them. `gremlin_window_click {window: EDITOR, at: <item>, button: "right"}` then `gremlin_menu_read` on (a) empty chart ->
  the Insert rows of F06.1 and the selecting/arranging rows; (b) an action box -> its settings, Duplicate, Delete; (c) a connection on a
  point with two connections -> Move Earlier, Move Later, Delete (Move Earlier greyed on the first); on a point with one connection no
  Move rows; (d) a control box -> Move Earlier, Move Later, its settings; (e) a gate -> no Delete. No "Save as Flow..." on any of them
  (stage 2, 16 S177). Each row runs a listed `flowEditor.*` id (no new ids). SHOT each open menu. [R] repeat (c): Move rows greyed.
- F02.C4 (critic) Point names beside the points (16 S68): READ(EDITOR) on Tempo, Condition, Chain, Hat Buttons and Split Axis boxes ->
  the labels "short"/"long", "true"/"false", 1..n, the directions, "lower"/"upper" equal `gremlin_actions_types {details: true}` points;
  a single-point box shows no point name.
- F04.C1 (critic) Inheritance over more than one level (04 S43): [COPY] `gremlin_modes_add {name: "Check3", parent: "Combat"}` -> lane
  "Mode Check3 · inherits from Combat"; Button 1 (Default only) is in Check3's inherited chip; [R] `gremlin_modes_switch Check3`, press
  Button 1 -> vJoy 1 Button 1 on (`gremlin_vjoy_read`). Remove Check3 afterwards.
- F05.C1 (critic) The 27 kinds under one set of names (05 S3; 16 S127): collect the names from `gremlin_actions_types`, the Insert ›
  Action submenu with no control shown, the panel's Plain actions, the row menu's Insert submenu (F16.8) and `gremlin_help_get` per
  action -> the same 27 names in the same spelling everywhere; Wait present, Reference absent.
- F05.C2 (critic) The docked panel is fully declared (16 S210): every control of the panel (Find box, Fits line, group heading, rows,
  pin, fold) has an id under the `flowEditor` key in LIST(EDITOR) (none under `actionLibrary`); `flowEditor.library.select {row: "No such
  action"}` -> `not_found`.
- F06.C1 (critic) Select by a label no box has (contract 3.14): `ACT(EDITOR, "flowEditor.select.box", {box: "No such box"})` ->
  `{ran: false}` with "No box is named No such box.".
- F06.C2 (critic) A deleted box is not in the file, Undo still has it (04 S14): after F06.6, `gremlin_profile_save` (FX-1) and
  `gremlin_profile_get {part: "xml"}` -> no Tempo on Button 3; `flowEditor.undo` -> it returns, and the next save writes it with its old
  id and place.
- F06.C3 (critic) Deleting into a shared box (04 S71): [COPY] `gremlin_bindings_remove {id: <Button 7's start>}` -> the shared Smart Toggle
  stays with the same id (Button 8 still reaches it); delete Button 8's connection into it with `flowEditor.connection.delete` -> the box
  stays, now reached by nothing. Undo both and read back.
- F07.C1 (critic) A refused drag says why in the status bar (05 S144): `gremlin_window_drag` from the Smart Toggle's out onto Button 3's
  Tempo -> READ the status bar: the loop sentence; `gremlin_window_popups` empty; the Edit menu's Undo name unchanged.
- F08.C1 (critic) The Note on the Keyboard page (05 S43): [COPY] give the key binding of F03.9 the Note "check-key" in its control box's
  dialog -> the Keyboard page's key row shows it; `gremlin_bindings_get` note equals it.
- F08.C2 (critic) Treat as needs its virtual button settings (04 S69): [COPY] a hand-edited copy of FX-1 where X Axis is treated as a button
  with its virtual button settings removed -> `gremlin_profile_load` refuses with a message; the open profile is unchanged.
- F09.C1 (critic) A draft is not unsaved work, and nothing changes until OK (04 S9; 05 S21, S22): right after a save of FX-1, open the
  Tempo's dialog and change the threshold without OK -> `gremlin_profile_state` `unsaved` false and `settings_open` true, no `*` in the
  titles, `gremlin_bindings_get` shows the old value. Then OK -> the dialog has closed (READ, `gremlin_window_popups`), `unsaved` true, `*`.
- F09.C2 (critic) A mode switch under an open dialog (05 S28; 06 S84): open a Default box's dialog, `gremlin_modes_switch {mode: "Combat"}`
  -> the dialog stays, its title still says "Mode Default"; change a value and OK -> the Default box changed and no Combat box did.
- F09.C3 (critic) All 27 forms open from their box (16 S127; F09.12 covers 10): [COPY] for each kind in `gremlin_actions_types`:
  `flowEditor.box.add {kind, x, y}`, `flowEditor.box.edit`, ERR(EDITOR) none, READ (no child list, no add-action area),
  `flowEditor.box.cancel`, `flowEditor.undo`. Map to Mouse and every output box are undone at once (rule 12).
- F09.C4 (critic) Wait's own ids and its caption (contract 3.11, 3.14): with a Wait's dialog open, LIST(EDITOR) lists its `editor.wait.*`
  ids (compare with WAIT's report); set Count through one of them with ACT; a new Wait box's caption reads "200 ms · Hold" and follows the
  change ("200 ms · Count").
- F09.C5 (critic) New Merge Axis and Dual Axis Deadzone names (05 S120): [COPY] add two of each -> "Merge Axis 1", "Merge Axis 2",
  "Dual Axis Deadzone 1", "Dual Axis Deadzone 2" (READ and `gremlin_bindings_get` names).
- F09.C6 (critic) A Condition on an axis keeps working after a load (05 S164): [COPY] X Axis -> Condition (X Axis above 0.5) true -> vJoy 1
  Button 4; [R] simulate 0.6 then 0.4 -> on then off; save, `gremlin_profile_load` the same file, repeat -> the same.
- F10.C1 (critic) Page layout steps wait for Save (05 S122): [COPY] rename a row on the Device Bindings page -> title `*`; load another
  profile -> the save-changes question; Discard -> the rename is gone after the reload.
- F11.C1 (critic) History: new ids and places are no change, order is (08 S3, S142): (a) a box's dialog OK with nothing changed, save ->
  no History entry; (b) F07.11's reorder, save -> one "Changed" entry for that input; (c) a change to the shared Smart Toggle of Buttons 7
  and 8, save -> one entry for EACH control (`gremlin_history_list`).
- F12.C1 (critic) Edits made while stopped take effect at the next Run (05 S101): set the Tempo threshold to 0.5 s while stopped,
  `gremlin_run_start`, a 400 ms press on Button 3 -> the short path (vJoy 1 Button 5), not F24.
- F15.C1 (critic) Tempo timers end at Stop (05 S91; 06 S30): [R] press and hold Button 3, `gremlin_run_stop` after 100 ms, wait 1 s ->
  no F24 record after the stop in `gremlin_outputs_recent`; `gremlin_run_start` -> nothing fires by itself.
- F15.C2 (critic) Unfinished boxes are left out at Run (05 S99): [COPY] a Merge Axis with no axis on one path; `gremlin_run_start` ->
  Button 1 still maps to vJoy 1 Button 1; nothing comes from the unfinished box; no error line in `gremlin_log`.
- F15.C3 (critic) [ON THE USER'S PC ONLY: needs the real vJoy] A Condition choosing between two branches joined into one output box (05 S80): [COPY] X Axis -> Condition (Button 5 held)
  true -> Axis Sensitivity A, false -> Axis Sensitivity B, both out -> one Map to vJoy 1 Z Axis (one box, two connections in); [R]
  simulate X 0.5 with Button 5 held and not held -> `gremlin_vjoy_read` Z follows A, then B.
- F15.C4 (critic) [ON THE USER'S PC ONLY: needs the real vJoy] Logical Device output only through its own boxes (06 S81): READ the Logical Device page; a Logical control fed by Assign
  Hardware with no boxes -> [R] simulate that hardware control -> no vJoy change from it (`gremlin_vjoy_read`, `gremlin_logical_read`).
  Use an existing Logical input only; making one is test-copy-only (rule 11).
- F16.C1 (critic) Nothing on the pages edits boxes (16 S126): LIST(MAIN) on each of the four pages -> the only box-editing ids are
  `<page>.row.insertItem` and Delete actions...; a double-click never opens a form (16 S127).
- F16.C2 (critic) OSC page, TEST COPY ONLY (09 S10, S12, S26, S27, S30, S197, S198; rule 11): Add... -> the new input is selected and
  nothing opens beside the list; its row reads "Button n - /address"; single click only selects; double-click or Enter -> EDITOR on it,
  also while running; Delete -> the shared question, then the input and its binding in every mode go as one step on the shared Undo list;
  Clear... -> asks, then one step; Undo restores; the OSC Appearance panel opens; a Feedback row opens in its own form with OK and Cancel
  (press Cancel). On the user's program the OSC page is READ only.
- F16.C3 (critic) Search and the usage readers follow connections (01 S164, S167): `gremlin_search_query {query: "vJoy 1 Button 5"}` (behind
  Button 3's Tempo short -> Smart Toggle) -> Button 3's binding is found; in the Search window select it and READ the detail pane ->
  the binding as boxes and connections; right-click -> Open, Open in Device Mapping Editor, Copy as text, Search for this target; Open goes
  where 01 S167 says. The Device Mapping Editor's wire label for DEV1 Button 3 and Home's bound name name that output too.
- F18.C1 (critic) The Library ignores places and ids, not order (08 S147; 10 S87), TEST COPY ONLY: save a configuration, move a box -> no
  "Edited since saved" and Compare shows no difference; reorder two connections on a point -> Compare shows it.
- F19.C1 (critic) Old files found by shape (16 S279, S306): the FX-5 home holds one profile each of version 14, 15 and 16 and one version 17
  profile -> CONV lists the three old ones and NOT the version 17 one; an old configuration and an old recovery copy are under their
  headings.
- F19.C2 (critic) What the converter makes of shared actions (16 S308-S310): add to FX-5 an old profile with (a) a shared Map to vJoy (no
  memory) -> after conversion ONE box with two connections in (`gremlin_bindings_get`); (b) a shared Chain holding a Tempo -> one copy per
  place, each with its own Tempo copy (different box ids); (c) no `reference` left in `gremlin_profile_get {part: "xml"}`. [GAP: hand-written
  fixture; no repo file holds one]
- F19.C3 (critic) A folder set outside the data folder (contract 3.13, question 7 a): on the test copy point the Profiles setting at
  E:/RustBuild/tmp/check-stage1/elsewhere/ holding one old profile -> listed, converted in its own place, the original only in the zip
  under `Profiles/...`, and no Old layout folder or clean-up question for it.
- F19.C4 (lead, 00:22) The user's real first start (F19.1) OVERNIGHT: read the window back (headings, counts, the two sentences),
  then press **Not Now** only. The lead does NOT convert the user's real files: that choice is the user's, in the morning
  (the program then starts with a new empty profile, as the spec says; every conversion check runs on the test copy).
  Never Delete Old Files. In the morning, if the user chooses: **Save Zip and Convert** (default zip path or one the user
  names), then **Keep Them**; then `gremlin_profile_state` -> the user's last profile is open, converted, `unsaved` false.
- F19.C5 (critic) An old Library configuration before conversion (10 S85): on the test copy after Not Now -> the Device Library does not
  make it active (or opens CONV for it, F20.9); after conversion it lists, compares and makes it active.
- F20.C1 (critic) Import Device into the open profile (08 S64, S68, S69, S71, S124; 04 S72): [COPY] on FX-1: export DEV1 with Default and
  Combat (F20.7), add one more box to Button 1 in Default, then Import Device of that pack through its window -> READ the red Replace /
  Cancel warning: each mode's wire counts here and in the pack; clear the "Create" box (rule 11); Replace -> DEV1's wires in both modes are
  replaced, other devices and modes unchanged after save and reload; a box another control still reaches stays; every box and connection
  id unique; places kept. Export with an unfinished box -> "Left out: 1 unfinished actions (...)". [R] Import is greyed and writes nothing.
  Moving an output to another vJoy (08 S70, S121) needs a second vJoy device: [GAP] if only vJoy 1 exists.
- F20.C2 (critic) History restore keeps a shared box shared (04 S73, S74), TEST COPY ONLY (rule 11): save, change the shared Smart Toggle,
  save; `gremlin_history_restore` Button 7's "before" -> the old setting goes back into the SAME box (Button 8 still connected, same id),
  the message names Button 8; places as saved.
- F20.C3 (critic) The plugin link survives (15 S10): [COPY] a hand-edited copy of FX-1 with `plugin-command` on Button 1's start -> load,
  move a box, save, Undo and Redo, Export Device and import it back -> the attribute is still on the start (`gremlin_profile_get`).
- F21.C1 (critic) The id scheme (13 S120): every new id in LIST(EDITOR), LIST(CONV) and LIST(MAIN) is `<window>.<verb>[.<object>]` in lower
  camelCase, with the window keys `flowEditor` and `convert`, never a shown title.
- F21.C2 (critic) `bindings.connect` keeps boxes through Undo (contract 3.12): connect, then `bindings.disconnect` -> the box left unreached
  stays; `gremlin_undo` twice and `gremlin_redo` twice -> the box is there each time with the same id.
- F21.C3 (critic) Stage 1 arguments of `flowEditor.flow.insert` (contract 3.11; 13 S177): `{item: "Map to vJoy", sendTo: 1}` and
  `{item: "Map to vJoy", create: true}` -> `bad_args` naming item, x, y, onto (record what it answers); no flow is offered.
- F22.C1 (critic) Unfinished boxes are never deleted by a check, and what follows them is saved (04 S11, S12): [COPY] a Merge Axis with no
  axis whose out goes to a Map to vJoy; load another profile -> the save-changes question -> Cancel -> the Merge Axis is still there; then
  Save without them -> the file has no Merge Axis and the Map to vJoy after it IS in the file.
- F22.C2 (critic) Order as the file has it (04 S31): [COPY] a hand-edited copy writing one point's connections as order 2 before order 1 ->
  load -> `gremlin_bindings_get` runs them by number; the output order follows the numbers [R].
- F22.C3 (critic) Loading another profile tidies the windows (04 S32): with a key selected on the Keyboard page, a box dialog open with no
  edits and EDITOR open, `gremlin_profile_load` another fixture -> the dialog closes, the key selection is cleared, EDITOR shows the new
  profile (title and Setup tree).

## 4. What needs the user (needs the real hand or the user's eye)

- U1 Real press of a control with the profile STOPPED: press to find (F14.2) and "no lights when stopped" (F13.9). `input.simulate` works only while running.
- U2 Esc cancels a drag, and the red line with the reason at the pointer while dragging a refused connection (F07.3, F07.8).
- U3 Hover pictures: the row hover picture with its button (F16.7), the connection's step time (F13.4): the tools cannot hold a hover; the lead reads whatever the READ details give and asks the user for the look.
- U4 Look and glyph approvals: toolbar glyph (F01.9), the whole look against `flow-dme-style.png`, picture compare sign-off (runbook step 4).
- U5 System drag between windows (panel row onto a binding row): stage 2, but the in-window drags of F05.10 are the only ones the tools can make.
- U6 Picking an old-layout file through the Windows file dialog (F20.2) if no declared action exists; auto-load for a game (F20.4).
- U7 A figure for "does not freeze" (F04.11) and the wording the lead cannot judge (What's New text F23.1, the update window's two top sentences, 16 S278: CONVWIN's text shown to the user at the compare).
- U8 Starting a copy of the program that must outlive the session (memory: start-gremlin-outside-claude): the lead asks the user, or uses the helper the lead names (F19.2).
- U9 Anything that needs more than DEV1 or a second or third plugged device (FX-4's exact counts) if fewer devices are plugged.
- U10 (critic) If no test copy can be reached (gap 6), the shared-data steps (F16.C2, the OSC parts of F10.6, F16.5 and F16.19,
  F18.10, F18.C1, F20.C2, F20.8) are SKIPPED and listed, never run on the user's program; the lead asks the user.
- U11 (critic) The buttons on the user's real update window (F19.C4) are the user's choice; the lead reads them back the user's way.

## 5. Gaps: functions the API or the tools cannot reach

1. Hover (F13.4, F16.7): the gremlin tool list has no hover; the lead may find the tooltip text in `window.read` `details` for some items only.
2. Held drags (F07.3, F07.8): `window.drag` is a complete drag from start to end; the red line and Esc cancel during a drag cannot be tested.
3. System drag and drop between windows: not available.
4. `bindings.connect` and `bindings.disconnect` (13 S187, S188): contract 3.12 promises a tool for each; the tool list in tools/gremlin_mcp/README.md (read on mem/tools) has none yet. Use `gremlin_call {name: "bindings.connect", args}` if the merged build still has none; a missing tool is a fault of the control-API guard.
5. `test.*` calls (`test.send_input`, `test.plug`, `test.answer_dialog`, `test.snapshot`, 13 S82) work only in a test copy and have no MCP tool. In the user's installed program the only press source is `input.simulate` (profile running, real outputs, plugged device only). Keys, the Logical Device and press-to-find through simulate are unproven (F14.1, F14.3).
6. A test copy needs its own pipe session. The plan assumes the lead can point the gremlin MCP at a copy (13 S136 `--test-home`) or run `gremlin-ctl` against it; `gremlin_program_paths` and `gremlin_program_version` on the copy prove which program answers. If the MCP server can only reach the user's program, F19.2-F19.20 and F20 run on the user's real first start only, and the amber shared-Tempo line is unchecked.
7. The preview (stage 3), Action Library window, Save as Flow, Import/Export Flow, Show/Level rows, Open Library, the hints count and "nothing reaches this box" hint are not in stage 1: the checks only confirm they are ABSENT or inert (F02.3, F02.6, F05.1, F05.9, F06.6).
8. The big fixture with 3 devices, 2 modes, 80 bindings (FX-4) is exact only with three plugged devices; the user's fake devices exist only in a test copy (`test.plug`).
9. Shared-Tempo old-layout fixture (FX-5): no repo file holds one; hand-written by the lead (F19.8).
10. Crash during conversion (F19.18) and damaged zip (F19.17): a unit-test job; the live check can only try a kill on a test copy.
11. A recovery copy offered after a crash (F22.7) needs a kill of a test copy.
12. Rust-only rules with no screen: "no Wait timer fires after Stop" (16 S36, covered by F15.10 through output records), the Logical Device 8-send limit unchanged by Wait (16 S28: [GAP] set up a Logical Device loop; `gremlin_logical_read`), the unknown box walk (F15.15) and the loop guard: covered by their cargo tests; the live check reads only outputs.
13. Plugin Applier (F18.13): only if a plugin is installed.
14. The user's real data must never be edited: every [COPY] step is only on the fixtures; the one unavoidable real-data step is the first start's conversion (F19.1).
15. The picture-against-statement questions (PICTURE-CHECKLIST section 9, Q1-Q21) are not faults: the lead lists them for the user; they are not re-listed here.
16. (critic) `tools/control_api_reference.py` (F21.17) always rewrites `claude/control-api-reference.md` (with `--refresh` also
    `claude/control-api-help.json`, and it starts a test-mode copy): it is not a read-only check. Run it in the batch worktree and put
    the two files back with git, or compare `gremlin_help` with the committed reference.
17. (critic) Timing reads: the 2 s fade (F13.3) and the 100 ms reads of F13.7 and F19.7 depend on the tool's round trip; when one READ
    takes over 1 s, the step is [USER] (watch) and its numbers are not proof.
18. (critic) Baselines: F01.10 (no added width) and F13.11 (cost with the editor closed) need the 2.0.7 figures of A0, taken before the
    install; once 2.0.7 is replaced they can't be taken, and the steps become [GAP].
19. (critic) No screen for: 05 S90 (Tempo, Double Tap, Smart Toggle and Wait timers run on the input thread) and 06 S94 (the loop guard's
    chain through a Logical Device across Wait rounds): cargo tests only.
20. (critic) 16 S200's drop highlight and no-drop cursor need a held drag (as gap 2): [USER].
21. (critic) Moving an output to another vJoy on import (08 S70, S121) needs a second vJoy device; with only vJoy 1 it is [GAP].
22. (critic) Converter cases with no fixture in the repo: shared memoryless action, shared Chain holding a Tempo, Reference to
    connection (16 S308-S310), and versions 15 and 16 (16 S279): hand-written by the lead (F19.C1, F19.C2).

## 6. Counts

(critic) Added by the critic: rules 11 and 12; set-up steps A0 and A9; 46 checks in section 3C (F01.C1-F22.C3); F25.5 and F25.6;
8 safety notes under F04.3, F06.3, F09.16, F11.6, F16.5, F16.19, F18.10 and F21.17, and the folder fix in F19.16; U10 and U11;
gap notes 16-22. The counts below are CHECK-PLAN's and leave these out.

25 function groups (F01-F25) plus the set-up A1-A8; 295 numbered steps in all (287 in the groups); 13 steps marked [USER] and 19 [USER] marks in all (section 4 lists 9 user items); 38 steps marked [COPY] (fixtures only, never a user file); 14 steps carry a [GAP]; 15 gap notes in section 5.

Recount by CHECK-PLAN-FIX2 (2026-12-24, after the dry-run corrections; counted by script, replaces the figures above): 25 function groups (F01-F25); set-up steps A0-A9 (11 lines, with the new A3a vJoy module step); 291 numbered steps in the groups (F01.1-F25.6, with F09.17a and F10.8a new) plus 46 critic checks in section 3C (F01.C1-F22.C3) plus 7 lead checks (L1-L7); 13 steps marked [USER]; 53 steps marked [COPY] (including the critic checks); 14 steps carry a [GAP]; 13 steps marked [ON THE USER'S PC ONLY] (they need the real vJoy); section 4 lists 11 user items (U1-U11); section 5 has 22 gap notes.

## Added by the lead (2026-12-24)
- L1 Device Bindings with NO device shown (in a TEST copy hide EVERY input card on Home with Hide Card / Hide Selected Cards: Keyboard, OSC and Logical Device cards always exist, so unplugging sticks is not enough; IDEA-NODEVICE): New Group, row moves and the
  page's control API calls make no layout step, and are greyed with the reason "Plug in a device to change its layout." (05 S122c, 01 S66; D1); Undo/Redo afterwards behave (D1's open point).
- L2 Keyboard page: name a key, delete it, change tab, add the key back, Undo, Redo: the key comes back WITH its name (D1 fix,
  16 S88).
- L3 Binding pages' Undo bar while a box settings dialog is open: greyed, tooltip "Close the box's settings to undo." /
  "...to redo." (05 S36); while running "Stop the profile to change this.".
- L4 Device Pack: re-import the same file after moving a box: "Import Ignored", the box stays where moved (08 S116, overnight A).
- L5 History: an input's entry; Restore puts its boxes back where they were (08 S141, overnight B).
- L6 Delete a mode whose Change Mode target or "current mode is" test names it: Undo afterwards skips the dropped parts; a Change Mode
  left with no target is kept with its warning and listed in Health (04 S46); a step that still can't be played is kept and answers "That change couldn't be put back." (05 S39).
- L7 In a TEST copy with every input card hidden on Home: View > Device Bindings: New Group and row edits greyed, 'Plug in a device to change its layout.'; Save says nothing about a lost layout (D1).

## Trial 7 additions (2026-12-24 11:15)

Written by CHECKLIST-T7 from the merges into pf/trial2 after about 05:30 and the box's checkpoint C (bf/stage1-c). Rows are numbered T7.n. "How" uses the short names of section 0.1 (LIST, ACT, READ, SHOT, CALL, ERR, LOG) and the gremlin MCP tools. [COPY] = a fixture or test copy only, never a user file. [hands-on] = only a hand on a real device (a real press or a real held drag) can check it; everything else is checked through the tools. Spec refs are the commits' Spec lines.

### T7-A History: Undo this run while History is writing (HIST-FLUSH; 08 S24, S97)
- T7.1 Undo this run says "History is still writing" and stays on: [COPY] run a profile that makes a run of many History entries, then at once `gremlin_window_open` History and press Undo this run (`gremlin_window_press`) while the list is still filling. See: the answer reads that History is still writing, NOT "This run can't be undone anymore."; the button stays enabled. Check: READ(History) text and `gremlin_log` (08 S97 busy answer).
- T7.2 Try again after the writer settles: wait until History stops growing (READ shows the same count twice, 3 s apart), press Undo this run again -> it undoes the run (the boxes come back as in L5). Check: READ(History), `gremlin_bindings_list`.
- T7.3 A refused undo says refused: Undo this run for a run that really can't be undone (an earlier Restore came after it): the answer says it can't be undone, which is a different text from T7.1 (08 S24). Check: READ(History).
- T7.4 Two History windows or a History window plus Restore in the same second: neither waits more than a few seconds and both answer (no hang; the handle goes to the oldest waiter first). Check: `gremlin_window_open` History, press Restore and Undo this run back to back, `gremlin_window_read` both, LOG shows no "not responding".

### T7-B Control API: saving asks first about unfinished boxes (APISAVE; 13 S20, S61, S69; 04 S11)
- T7.5 `gremlin_profile_save` on a profile with an unfinished box ([COPY]: insert a Merge Axis with no axis in a box's settings, OK): the answer is busy and names each box as "<box name> in <control> (<mode>): <first error>"; nothing is saved (`gremlin_profile_state` still `unsaved: true`, the file's time unchanged). Check: gremlin_profile_save, gremlin_profile_state, file time via Bash `stat`.
- T7.6 The same call with `without_unfinished: true`: saves as the window's "Save without them" does; the answer's `left_out` lists the same boxes; the saved XML (`gremlin_profile_get {part: "xml"}` after reload) lacks them. Check: gremlin_profile_save, gremlin_profile_load, gremlin_profile_get.
- T7.7 The window and the API agree: the box name in T7.5's answer is the name the Save question shows in the window (the label, else the action's own name, never a blank or an internal id). Check: `gremlin_run_command` for Save, READ the question's text next to T7.5's answer (box name rule, one owner).
- T7.8 `program.exit {save: true}` (CALL "program.exit") with an unfinished box answers busy naming the boxes and does not exit; with `without_unfinished: true` it saves and exits. [COPY] only; the program must be started again by the user (start it outside Claude). Check: CALL.
- T7.9 `program.restart` and `qml.debug.start` take the same flag: without it busy while a box is unfinished; `qml.debug.start {now: true}` together with `save`, `discard` or `without_unfinished` is bad_args before any other refusal. Check: CALL on a [COPY] profile; do NOT start the debug run on the user's own copy.
- T7.10 `profile.export {path}` follows the same rule: with an unfinished box it asks first (busy, names them); with `without_unfinished: true` it writes the copy and `left_out` lists them; the open profile keeps its path, unsaved mark and History (13 S69). Check: CALL "profile.export" to a path under E:/RustBuild/tmp/check-stage1/, then gremlin_profile_state.
- T7.11 gremlin-ctl and the MCP server take the flag: `gremlin-ctl profile.save --without-unfinished` (and the MCP tool's `without_unfinished` argument) behave as T7.6. Check: run gremlin-ctl from Bash with the flags named in `gremlin-ctl help profile.save`.
- T7.12 A failed or partial save's text: make the save fail ([COPY] a read-only target) -> the answer says what failed once, without repeating "The profile wasn't saved" twice, and a failed second look claims no removed boxes (13 S61). Check: gremlin_profile_save, LOG.
- T7.13 `profile.get` lists the unfinished boxes in the same "<name> in <control> (<mode>): <error>" form as T7.5. Check: gremlin_profile_get.

### T7-C Opening, Export and the file's characters (F8; 04 S110, 08 S155, 13 load_warnings)
- T7.14 A profile with bad UTF-8 and no declared encoding opens with the warning "Some characters in this file couldn't be read and were replaced." once (one sentence for every reader). [COPY] make a copy of a fixture and put a byte 0xE9 in a box name via Bash/python on the COPY; `gremlin_profile_load`. See: the warning in the answer's `load_warnings` list and in the user log, once per file. Check: gremlin_profile_load, gremlin_log.
- T7.15 That profile is never written back with the replaced characters: Save (`gremlin_profile_save`) answers that the file would lose characters (or keeps the original bytes) and the file on disk is byte-identical (Bash `cmp` against the copy made before). Check: gremlin_profile_save, `cmp`.
- T7.16 A profile with a declared encoding (XML header) other than UTF-8 opens with its characters right and no warning. [COPY]. Check: gremlin_profile_load, gremlin_bindings_list names.
- T7.17 `profile.load` answers `load_warnings` as a list (empty when none) both for a clean file and one with replaced characters; a failed `load_warnings` call counts as no warnings. Check: gremlin_profile_load twice.
- T7.18 Export refuses an unreadable gmap.json: [COPY] Export a Device Pack of a device whose gmap.json label file has replaced characters / is not valid text -> a refusal in Export's own words naming the file, and nothing is written (the target folder stays empty). Check: `gremlin_device_export`, Bash `ls` of the target folder.
- T7.19 Export of a good device is unchanged: same call writes the pack, and `gremlin_device_import` of it reads it back (08 S155). Check: gremlin_device_export, gremlin_device_import.
- T7.20 Recovery copies and History entries with replaced characters show the same one sentence (the same constant for every reader). Check: open Recovery/History for the T7.14 file, READ the warning text.

### T7-D Setup panel and live view words (LIVEFIX 1-4, 16 S62, S105, S108, S109)
- T7.21 The Setup filter reads "No actions" (the user's 10 a; glossary row 12), not "Not bound", in the Setup panel, Help, the What's New draft and any tooltip. Check: LIST(EDITOR) / READ(EDITOR) the panel; `gremlin_help_search {query: "Not bound"}` finds no old filter name; `gremlin_whatsnew_list`.
- T7.22 The live view's words stay inside their frame: run the profile ([R]) with a binding that stops (a Condition that fails). See: the stop's words sit in the found frame, the frame's bottom edge does not cross them, at zoom 100%, 60% and 35% and with the Segoe UI font. Check: `gremlin_window_set` zoom, SHOT(EDITOR) per zoom, the lead looks (16 S105).
- T7.23 Gate words follow the Pause gate: a binding with a Pause gate and a Mode gate shows the Mode gate's words after the Pause gate's words, in the same band under the row, never on top of the boxes or another label. Check: SHOT(EDITOR) while running (16 S108).
- T7.24 A loop's caption sits under its row, clear of the next row's boxes and found frames; rows are now 108 apart. Check: [COPY] a profile with a loop and two rows; SHOT(EDITOR); `gremlin_window_read` box positions show row y steps of 108.
- T7.25 The chart scrolls as far as anything drawn reaches: scroll to the bottom and right with the live words and a loop caption shown; the last caption is fully visible and nothing is cut. Check: `gremlin_window_drag` / `gremlin_window_set` scroll, SHOT(EDITOR) (16 S109).
- T7.26 Found frame edges keep clear of every other label at all three zooms (the loop line runs under the words, not through a stop frame). Check: SHOT(EDITOR) at 100/60/35 %.
- T7.27 QML errors: ERR(EDITOR) after T7.22-T7.26 is empty.

### T7-E Quick tap's lights (QUICKTAP; 16 S107, S112)
- T7.28 [hands-on] A quick tap (press and release in well under a second) on a button bound to a chain with a Tempo / Double Tap box: the live view keeps the press's lights (the path stays lit after the release long enough to see) and a joined tap shows each box's own last run. Check: a real press; with no hand, `gremlin_input_simulate` (press, then release 40 ms later) on a [COPY] profile while running, then SHOT(EDITOR) at once and READ(EDITOR) lit boxes.
- T7.29 A held press keeps its lights until the release, then they fade as in F20 (16 S112). Check: `gremlin_input_simulate` hold 2 s; [hands-on] for the real device feel.

### T7-F Device Bindings rows: one snapshot (ROWS-PERF; 07)
- T7.30 Open Device Bindings for a device with many controls (the real stick, or [COPY] a big profile): the page builds its rows in one pass; `gremlin_trace_on`, open the page, `gremlin_trace_read`: the step "Build the Device Bindings rows" appears once per build and covers the whole build (snapshot and leaves included), and the page's total time is not longer than trial 6's on the same profile. Check: gremlin_trace_on/read, gremlin_window_open.
- T7.31 No ask repeats: a build with an Output choice makes one ask only (never one per row); switching the device on the page rebuilds once. Check: trace counts of builds after one device switch (one build).
- T7.32 The rows are right: compare READ of the page against `gremlin_bindings_list` for the same device: same controls, same bindings, same Output choices, same warnings (no row lost or duplicated by the snapshot). Check: gremlin_window_read, gremlin_bindings_list.
- T7.33 Edits still refresh the page: rename a row, add a binding through `gremlin_bindings_add`; the page shows it at once without reopening. Check: READ before and after.

### T7-G Tray and threads (XTHREAD, TRAY-READER; 13 S153, S63, 01 S87)
- T7.34 A busy tray answers busy: while the tray is being changed (CALL "tray.set" twice quickly from two shell calls) the second answers the busy code with "The tray is busy; try again." and not not_ready. Check: CALL "tray.state" / "tray.set".
- T7.35 `tray.set` settles: CALL "tray.set" {minimized: true} then "tray.state": the state matches; and Minimize to tray still works by hand (the window leaves the taskbar and the tray icon shows). [hands-on] for the icon's look; the state check is by CALL.
- T7.36 The program does not crash when the tray is read from two threads: call "tray.state" in a loop of 50 while the window is minimized and restored by `gremlin_run_command` (the minimize/restore command ids from `gremlin_commands`); the program answers throughout (`gremlin_state` still answers) and LOG shows no crash line.
- T7.37 The "not responding" dump (if the program writes one in this test: only if a hang is forced, so [GAP], a cargo test covers it): its tray value reads "unknown" when unset. Not checked live.

### T7-H Opening a window by a device's id or shown name (BEH; 13 S124, S143)
- T7.38 `gremlin_window_open {id: "page.deviceBindings", args: {device: "<guid>"}}` opens that device's page: guid in any case and with or without braces, and by the shown name in any case; a device that isn't there answers not_found, not "isn't showing". Check: gremlin_devices for the guid and name, gremlin_window_open four ways, READ shows the same device.
- T7.39 The Binding Flow Editor's open takes the same device argument (id or shown name) and lands on the same device as `gremlin_bindings_list {device}`. Check: gremlin_window_open EDITOR with the argument.
- T7.40 Two devices with the same shown name (the stacked cards / twin devices): opening by the shown name answers which devices share it (13 S143) and opening by id picks the right one. [COPY] with two same-name devices; with real hardware only if the user has such a pair. Check: gremlin_devices, gremlin_window_open.
- T7.41 The loop step in the binding-flow tests: `bindings.connect` for a loop is drawn from a box with an out point (a Tempo or Smart Toggle), and a box with no out point answers a refusal with its reason (16 S124; LIST(EDITOR) reason text). Check: ACT(EDITOR, "flowEditor.connection.add") from a box without an out point.

### T7-I Converter: Chain, Tempo, Double Tap (convert; 16 S314, S296, S317) (the converter is frozen: these are the final cases)
- T7.42 A Chain whose step changes the value (a Range, Invert or other value changer in a Chain step) is refused and named in the conversion list: the CONV window lists the control and the box ("a value changer in a Chain step ... isn't converted"), the old file is kept and no half-converted box appears. Check: [COPY] a fixture with such a Chain, open CONV (`gremlin_window_open`), READ the list (16 S314).
- T7.43 A Chain without a value changer still converts to the same chain of connections as before, and a value changer in a Condition's step converts to connections (16 S314). Check: gremlin_profile_load of the converted copy, gremlin_bindings_get.
- T7.44 Tempo and Double Tap lists: a change one list handed to the other is refused and named; the converter remembers its carry answers (answer once, not again for the next control with the same shape; 16 S296). Check: CONV window read, count the questions asked.
- T7.45 The dropped-input line is in the user's words (16 S317): convert a fixture with an input that no longer exists; the CONV list line names the control and says it was left out, in the glossary's words. Check: READ(CONV), compare with the glossary.
- T7.46 Change Mode text after conversion: one missing mode reads "'A' isn't in this profile. Make it in Manage Modes or pick another mode."; two or more read "Modes 'A' and 'B' aren't in this profile. Make them in Manage Modes or pick another mode." Check: [COPY] a profile with Change Modes naming missing modes; READ(EDITOR) the box's warning and the Health window (`gremlin_health_list`).

### T7-J Pages, Undo and records after checkpoint C (cfix-gp, GP2, D9, D10)
- T7.47 Map to vJoy: a target that can't be sent shows the one label, marked with a warning sign ("⚠ ") in the Output choice and the Device Bindings row (16 S122, 05 S142). Check: [COPY] a binding to a vJoy button that doesn't exist; READ the row's Output text; SHOT.
- T7.48 Logical Device page: Assign Hardware to a control that is not on the page makes an Undo step with its name; Undo takes it back (05 S127). Check: ACT on the page's assign action, READ the Undo bar before and after, `gremlin_undo_list` stays unchanged (page steps are not API steps).
- T7.49 A deleted mode's Undo steps are dropped from the list and do not play back into it (16 S91; the F1 probe): [COPY] edit a Combat box, delete Combat (`gremlin_modes_remove {confirm: true}`), Undo repeatedly -> no step re-creates Combat parts; steps on other modes still undo. (Same as F10.8; confirm it passes with trial 7.) Check: gremlin_modes_remove, `flowEditor.undo`.
- T7.50 Container feedback: a container box with nothing inside reads "nothing inside yet" from the box's own connections, not from the unsaved draft: open a Container's settings, add nothing -> text shows; add a child box on the chart by a connection, reopen -> the text is gone. Check: READ(EDITOR) box text.
- T7.51 A fork's nested path line takes the row's look as bindings, with no "Overwriting binding" mark. Check: [COPY] a profile with a fork under a row; SHOT(EDITOR).
- T7.52 Health window: the two new checks are listed: a box whose settings can't be read, and a Change Mode with no mode (04 S46 area). Check: [COPY] make each case, `gremlin_health_list` shows both, READ the Health window text.
- T7.53 Confirm questions are found for any window that asks (a Window or an Item named): a question raised from a page is answered by its declared action; `LIST(window)` shows the question's actions. Check: raise a Delete question, ACT its answer. (A known gap: a question whose window was destroyed leaves a dead entry; not checked live.)

### T7-K Test mode and the control API reference (13 S189, records)
- T7.54 Test mode lists `test.recycle_bin` by its literal name: in a [COPY] started in test mode, `gremlin_commands`/the call list names it, and calling it answers (13 S189). Test mode is not turned on in the user's own copy. Check: gremlin_commands.
- T7.55 The control API reference matches the program: each call in `claude/control-api-reference.md` that this trial changed (profile.save, profile.export, profile.load, tray.state, tray.set, program.exit, window.open, History's Undo this run) appears in `gremlin_commands` / CALL "help" with the same arguments. Check: CALL "help", compare by eye to the reference.
- T7.56 What's New and Help follow the writing guide: `gremlin_whatsnew_list` shows lines for the quick tap, the conversion fixes, History's flush, the tray crash and the Device Bindings speed; each line is one short sentence and says "select", not "click". `gremlin_help_get` pages for the live view and the Setup filter use the glossary's words. Check: gremlin_whatsnew_list, gremlin_help_search.

### T7-L Not checkable live (cargo tests only)
- T7.57 File splits (plugin_host/tests.rs, profile_model/tests_undo.rs, ctl_calls/save_calls.rs, DetailLine.qml): pure moves, no behaviour. The full cargo run covers them. [GAP]
- T7.58 Test-only changes (History writer waits, Log Files parity, refused-run drain deadline, tray read test, golden files, fixtures, the one decoder's unit test): proven by the end-of-stage full test run, not by a screen. [GAP]

### T7 counts
58 rows (T7.1-T7.58): 2 marked [hands-on] (T7.28, T7.35 in part; T7.29 also needs a real hold for the feel), 2 [GAP] (T7.57, T7.58) plus T7.37 and T7.53 (partly) not live; the rest are checked through the MCP tools or gremlin-ctl.
