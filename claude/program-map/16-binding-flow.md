# 16. Binding Flow Editor and Action Library

Not built yet (BINDING-FLOW, to-do 249, tour list T30). Designed with the user on 2026-12-23, one question at a time; the spec drafts were checked and every open question and proposal was answered the same day (section 12). Design: `claude/plans/2026-12-23-binding-flow.md`; notes: `claude/plans/2026-12-23-binding-flow.notes.md`; code map: `claude/plans/2026-12-23-binding-flow-code-map.md`; approved pictures (scope, not pixels): `claude/plans/2026-12-23-binding-flow-pictures/final/` (13 pictures). Mapped against the code at 4bc44282c. Line numbers drift; re-check them before a step starts. Stage 1 is R1-R16 (the docked panel with the Plain actions, Find and Fits is in stage 1; the Action Library window, the Tools item **Action Library** and the drop on a row move to stage 2: answer 44) and R23; stage 2 is R17-R20; stage 3 is R21-R22 (design section 10). Statements and gaps carry their stage.

Words (decision K): Binding Flow Editor / Flow Editor, connection, flow, Preview, Wait, open end, Action Library, Tidy, "current mode is ...". Select / clear / checkbox, never "tick". "The profile is running", never "Run" as a state. The status is **Running** / **Stopped** (answer 81).

## 1. Purpose

A binding today is a list of actions edited in a tree. The Binding Flow Editor makes a binding a set of boxes (controls, actions, outputs) joined by connections, saved in the profile, and gives it one window in which to build it and watch it work.

Parts, each owned once (the part of section 8 that states each is named in brackets):

- the **connections** in the profile (format version 17), which replace every action list, with one memory per box, out points for value-changing boxes, numbered order, and loops only through the new **Wait** action [model];
- the **Binding Flow Editor** window: a Setup tree, a canvas with a lane per mode, and the Action Library's items docked at the side, drawn in the Device Mapping Editor's look [editor];
- the **live layer** (the path a press took, lit while the profile is running) and **Preview** (the real engine with nothing sent, while the profile is stopped) [editor, preview];
- the **Action Library** (ready-made actions and flows) and **flows** (saved groups of boxes, shared as `.gflow` files) [library];
- the **logic checker** (hints that never block) [preview];
- the binding pages' **small pictures** (the tree editor goes) and the **ways in** [pages];
- the **one-time converter** for files in the old layout [converter].

The page also owns, as a set, the action declarations (the registry, R6), the Wait action and the Condition's "current mode is ..." test as new behaviour. The action pages (05) keep each action's own settings form. The engine rules (one memory per box, order, out points, Wait loops, the mode test) are stated once, in section 8.1; pages 05 and 06 keep only their changed existing statements and refer here. The observer, its axis rate and Preview's own observers are stated once, on page 06; this page refers to them.

## 2. Files

Paths start with `core/`, `actions/`, `app/`, `ui/` meaning `native/crates/<crate>/src/`; `qml/` is the repository's `qml/`.

**Existing owners the design extends (not copied)**

- Profile model, the one owner of what a binding is: `core/profile_model/library.rs` (268; `insert_action` 129, `remove_action` 162, `move_action` 179, `bind_behavior` 221), `actions.rs` (262; `child_ids`, `is_container`, `container_ids`, `clear_containers`, `child_behavior` 107, `reachable` 182), `inputs.rs` (317; `users_of` 235), `library_ops.rs` (1206; `shared_with` 282, `clone_action` 327, `open_draft` 474, `commit` 694, `binding_fingerprint` 444-455, `DRAFT_OUTDATED` 17), `load.rs` (`set_edit_lock` 184, `edits_locked` 189, `refuse_edit` 196), `mod.rs` (865), `modes.rs` (587-597, the mode-parent loop refusal: the precedent for the connection loop rule), `validity.rs` (291; the rules, one of seven partial kind lists).
- Profile file: `core/profile_xml.rs` (1352; `CURRENT_VERSION` 20, `READABLE_VERSIONS` 22 = 14, 15, 16, `read_root` 314, version gate 321). Version 17 is the connections shape.
- Engine: `core/wiring.rs` (16-20, `BUILD_DEPTH_LIMIT`, `MAX_HOPS`), `core/wiring/factory.rs` (479; `register` 135, `build` 302, `build_id` 353), `runtime.rs` (593; `Wiring::build` 112, `set_outputs` 400, `process_event` 541), `actions.rs` (347; trait `Action` 20-70, `ActionSequence::process` 103-112), `dispatch.rs` (652; 56-70 the Logical Device hop limit, 345-389 the path record), `callbacks.rs` (`path_actions` 151), `observe.rs` (152; `OBSERVERS` 53-58), `path_record.rs` (740), `state.rs` (`InputStateTable` 82, 290), `core/output.rs` (1472; `Outputs::recording` 1011, `recording_with_host` 1045, `HostRecorder` 600).
- Action kinds: each `actions/<kind>.rs` (`action_plugins/` holds 27 forms today, one per kind including Reference; with Reference gone and Wait added there are 27 actions a person can add and 27 settings forms, counted once from the code: `action_plugins/` and the tags in `actions/tests/common/mod.rs`; 05 S3, 05 S191 and 16 S127 use that number); containers lose their lists (`condition.rs`, `tempo.rs`, `chain.rs`, `double_tap.rs`, `split_axis.rs`, `merge_axis.rs`, `axis_delta.rs`, `hat_buttons.rs`, `smart_toggle.rs`, `dual_axis_deadzone.rs`) and their write hooks `actions/gmap_write/*`; value changers `response_curve.rs`, `axis_sensitivity.rs`; Wait copies the repeat rules of `macro_action.rs` (1156); `actions/validity.rs` (1399, too near the 1,500-line limit to take more).
- The Reference action goes (answer 8): `actions/reference.rs`, `actions/gmap_write/reference.rs`, `ui/action_editor_models/reference_model.rs`, `ui/action_editor_backend/reference.rs` (415 lines; `library.adopt` at 8 and 37), `action_plugins/reference/ReferenceAction.qml`, and every list that names it.
- The other six partial kind lists the registry replaces: `core/usages.rs` `children_of` (162-200) and `leaf_actions` (276-298), `profile_model/actions.rs` `child_behavior` (107), the shown names in `actions/validity.rs` (602-617) and `core/binding_summary.rs` `action_name` (48), and `qml/action_kinds.js` lines 12-31 only (lines 33-255, the editors' control-API declarations, stay).
- Row text: `core/binding_summary.rs` (528; rewritten for connections, adds a small path per binding).
- Binding pages: `qml/DeviceBindingsPage.qml` (870), `KeyboardPage.qml` (584), `LogicalPage.qml` (797), `OscPage.qml` (1263), `qml/control_menu.js` (564; Add Action becomes Edit in Flow Editor, with an Insert submenu), `ui/binding_pages/*` (`control_layout/pane.rs`, `state.rs`, `undo.rs`, `events.rs`, `hardware_layout.rs` 1155, `keyboard_layout.rs`, `logical_layout.rs`, `osc_layout/*`).
- Tree editor (removed): `qml/ActionPane.qml`, `ActionNode.qml`, `RootActionNode.qml`, `ActionDragDropArea.qml`, `InputItemBinding.qml`, `InputItemBindingConfigurationHeader.qml`, `InputConfiguration.qml`, `ActionSelector.qml`; `ui/action_tree_editors.rs`, `ui/profile_qml/action_tree.rs`, `ui/profile_qml/bindings.rs`, `core/action_tree.rs`. The 10 container settings forms (`action_plugins/{condition,tempo,double_tap,split_axis,axis_delta,dual_axis_deadzone,merge_axis,chain,smart_toggle,hat_buttons}/*Action.qml`) lose their child-list sections; Merge Axis and Dual Axis Deadzone also lose their pick lists (the "+", the list and Use This Axis: proposal 41); the other forms stay as they are.
- Edit lock and Undo: `app/profile_host.rs` (1356; `editing_locked` 259, 517-520), `ui/binding_catalog.rs` `EditLock`, `control_layout/traits.rs` 215-217 (the one existing pass, the OSC feedback steps), `qml/UndoBar.qml`. The pages' own layout steps (group, order and name steps; the OSC page's address and settings steps; 05 S127, 06 S83, 09 S131) join the one list (answer 20). Program-driven scopes that stay as they are: `app/api_journal.rs`, the plugin Applier (`app/plugin_host/apply.rs`), Search's, Manage Modes' (`core/profile_model/modes.rs`).
- History and diffs: `core/history_profile.rs` (compare 267-298, `changes` 372), `core/profile_diff.rs` (333), `core/library_contents/canon.rs` (269-272), `app/profile_host.rs` `HistoryRecorder::record_save`.
- Insert plan and Before box: `core/device_pack/plan.rs` (`Plan` 32), `core/library_copy/plan.rs` (`plan_copy` 352, `copy` 571), `qml/LibraryBefore.qml` (215), `core/device_pack/files.rs` (176-183, new ids on import), `core/device_pack/undo.rs` (`undo_import` 78), `core/import_undo.rs`.
- Ways in: `qml/MainToolbar.qml` (213; Mapping Editor caption 169-170), `qml/main_commands.js` (125-141, Tools > Mapping), `theme/Gremlin/Menus/commands.js`, `qml/Main.qml` (87-89, 103-105, the toolbar width rule).
- Window pattern (patterns, not components): `qml/ToolWindowMemory.qml` (50), `qml/DialogDeviceMappingEditor.qml` (1052), `qml/VkbRigEditor.qml` (1272), `qml/rig_align.js`, `rig_hit.js`, `rig_find.js`, `rig_history.js`.
- Control API: `app/shell/data_calls*.rs`, `app/shell/path_calls.rs`, `native/crates/app/tests/data/action_ids.txt` (1086 lines; 36 ids go (S150), each new id gets a line), `app/tests/action_guard.rs`, `control_api_guard.rs`; the MCP tool `gremlin_bindings_move` and `gremlin-ctl` follow `bindings.move` (answer 40).
- Health and Search: Health's owner holds the rule "two controls setting one output" (Used twice, 01 S161, S197; answer 42) and counts a loop without a Wait box (answer 39); Search reads connections.
- Device Pack format: the `.gmap` format number goes from 2 to 3 so 2.0.7 refuses new-layout packs (answer 55).
- Glossary rows 95 (Preview), 146 (shared), 345 (Wire), 359 (Test now); Help `qml/help/device_bindings_actions.js` (rewritten) and `help/tools.js` (1460: too long to take the new entries).

**New owners (working names; the lead and the build agents fix them)**

- Action registry: one declaration per kind in each `actions/<kind>.rs`, one registry module, guard test in `native/crates/actions/tests/`. A declaration also says "keeps a memory", "is a timing box" and a one-line "what it does" (answer 12), and a kind's points (answer 9).
- Connections in the profile model: new modules beside `library_ops.rs` (not inside it: 1206 lines), including the one Undo list for bindings (50 steps) and the loop rule.
- Layout (C6): a new core module, deterministic, tested without Qt.
- Logic checker (C8): a new core module (not `health.rs`, 1146 lines); it asks Health's owner for "two controls setting one output".
- Preview engine (C7): a new core module that builds `Wiring` with `Outputs::recording_with_host` and an `InputStateTable`, with its own observer registry.
- Action Library store (C9): items and flows, one file per item, `.gflow` read and write, in a fixed folder named "Action Library" beside the Device Library's, moving with it (no setting: answer 45; `app/library_wiring.rs` 718 names the Device Library's).
- Converter (C11): a new module (`core/converter/`, working name) and its window qml/ConvertFilesWindow.qml (working name), with the old-layout detector (entry points: code map table L); one-time code, tracked as OT-8 (working number; the lead confirms).
- One-time guard test (proposal 55): `test/unit/test_one_time_code.py` (working name), modelled on `test_temporary_code.py`: fails on a `ONE-TIME (OT-n)` comment with no entry under "One-time code" in `claude/todo.md`.
- UI: the Binding Flow Editor window and backend (`qml/`, `ui/src/`), the Action Library window (its own file: `WindowDeviceLibrary.qml` is 1269 lines), the conversion window; Help topics qml/help/binding_flow_editor.js, `action_library.js`; glossary rows from decision K and proposal 50.
- Type names carry a qualifier (`BoxConnection` or `FlowConnection`, not `Connection`): `os_win/src/pipe.rs:486` and `app/src/program_bus.rs:61` already use the bare word.

Tests are listed by subject in section 11.

## 3. What it owns

| Data / state | Where | Who else may change it |
|---|---|---|
| Boxes and connections of every binding (box id, kind, settings, place; connection id, from box and point, to box, order; a binding's start with its numbered connections out) | the profile file, version 17, through the profile model | nobody: every edit is an operation on the profile model (add, remove, reorder a connection; add, delete, move a box; insert a flow), checked against the registry and the loop rule |
| A box's place (x, y), optional | on the box in the profile and inside each flow | the editor's move and Tidy only; skipped by History, `profile.diff`, the Library's same-configuration text and the draft fingerprint; saved with the next ordinary save |
| The loop rule (a connection that would make a loop without a Wait box is refused, with one sentence that is also the API's reason; the run build checks again) | the profile model's connection add | nobody |
| The one Undo list for the person's own binding edits (50 steps; cleared when another profile opens; the parts of steps that name a deleted mode dropped (16 S91); the pages' layout steps included, in time order) | the profile model; shown by the editor's Edit menu and status bar and by the binding pages' Undo bar | the editor and the pages use it; the program-driven scopes (control API `undo {scope: api}`, the plugin Applier, Search, Manage Modes) keep their own lists |
| The action registry (tag, shown name, heading, accepted inputs, connection points, changes-the-value, keeps-running-while-paused, keeps a memory, is a timing box, one-line what it does) | one declaration per kind in the kind's own file | the guard test fails on an undeclared kind or point or a mismatch in any of the seven lists. "Keeps running while paused" means the box runs from a press while the profile is paused; a Wait loop already running goes on |
| One run object per box and its memory | the engine (`Wiring`) | nobody |
| The reason record made connection-aware (boxes, connections taken, stops with reasons, step times, one record per Wait round marked "round N") | `core/wiring/path_record.rs` | Trace's Path row, `binding.explain`, the live layer and Preview read it |
| Automatic places for unplaced boxes | the layout module | nobody; only Tidy asks again, and Tidy saves its result as places |
| Preview's own engine, mode, held states, "would send" list and "Not in Preview" list | the Preview module, in memory; cleared by Stop Preview | nobody; nothing is saved |
| Logic hints | the checker, worked out when the connections change | nobody; never saved |
| A hint's "Ignore This Hint" mark | on the box in the profile (skipped by History) | the editor's hint menu and **View > Show Ignored Hints** |
| The editor's view (panels, size, place, last filter, Follow Presses, Show Ignored Hints) | the window memory (`ToolWindowMemory`) | the editor |
| Action Library items and flows (Built-in read-only; Mine; Imported) | one file per item in the Action Library folder beside the Device Library's | the Action Library window and the docked panel; no History, Delete says "This can't be undone." |
| The Library window's Show and Level | program settings | the Library window (Fits is never remembered) |
| Converter state (the list of old files, the zip, the Old layout folder, the check results) | the conversion window and its module; one-time code | nobody |
| A binding page's small path of tags | `core/binding_summary.rs` | the pages only read it |

## 4. Entry points

Stage 1 unless noted.

| User action / trigger | Handler | Function(s) |
|---|---|---|
| Toolbar **Flow Editor** (beside Mapping Editor) (R16, J) | `qml/MainToolbar.qml` | opens or raises the one Binding Flow Editor as it was left (everything the first time); a declared control-API action |
| Tools > Mapping > **Binding Flow Editor** (stage 1) and **Action Library** (stage 2); the Command Palette finds them | `qml/main_commands.js`, `commands.js` | open or raise each window; declared actions; **Ctrl+E** is the shortcut for Edit in Flow Editor (proposal 29) |
| A binding row's right-click menu **Edit in Flow Editor** (replaces **Add Action**) and an **Insert** submenu with the same list as the editor's Insert menu, on Device Bindings, Keyboard, Logical Device and OSC | `qml/control_menu.js` `standardMenu` | declared actions, for example `bindings.row.editInFlow {row}`; the Insert submenu adds one box to the control's binding in the page's mode as one Undo step (proposal 27) |
| Double-click or Enter on a binding row (the first selected row when several are selected); **Edit in Flow Editor** in the row's hover picture; a single click only selects | the four pages' rows | the same action; opens the editor at that control |
| A library item dropped on a binding row (stage 2) | the rows' drop area | opens the editor at that control with the item inserted (through the Before box only when the item needs a choice); one declared action with the item as argument (13 S125); a control with no binding in the page's mode gets one in that mode (one Undo takes back both) |
| Press a control (profile running, or Preview) | the observer / Preview | the editor finds the control and outlines it; it switches its filter to that control only with **View > Follow Presses** (off by default) |
| Setup tree: pick a control, **Find a control...**, **All / Bound / Not bound**; a double-click on a control presses it in Preview (proposal 47) | the editor's Setup panel | filters the canvas to one control or shows everything |
| Canvas gestures: draw, select, delete, reorder (**Move Earlier** / **Move Later**) a connection; add, move, delete a box; drop a library item; a box's settings (its own action editor, OK / Cancel, not modal on the editor) | the editor | each a declared action; each wiring change is one named Undo step; a refused connection says why in the status bar |
| Arrange menu: **Tidy Everything**, **Tidy Selection**, Align, Distribute, **Zoom to Selection**, Fit | the editor | the layout module and the editor's arrange code |
| Edit menu Undo / Redo (Ctrl+Z); the pages' Undo bar | the one Undo list | takes back or redoes the latest binding change from either window; while the profile is running Undo works only when the newest step is a move |
| **View > Preview** (checkable) and the word Preview at the menu bar's right (enabled only while the profile is stopped); click a control box to press it and click again to release it; an axis slider; held / not held for any control a Condition tests; mode picker; **Release all**; **Stop Preview** (stage 3) | the editor | the Preview engine; declared actions (R21); starting the profile stops Preview first |
| **Save as Flow...** (selected boxes); **Import Flow...**; **Export Flow...**; inserting; double-click on a Library row; drag and drop (library item to chart or control box; Setup control to an open end; selected boxes to **Mine**; a `.gflow` file to the library) (stage 2) | the editor, the Action Library window and the docked panel | the Action Library store; inserting goes through the Device Pack plan and opens the Before box only when the item needs a choice; each drag is the same declared action as its button |
| The docked panel's **Fits** line (one click switches Fits off and back) (proposal 17); a panel row's (i) button opens the Library | the editor's panel | the filter argument of the declared library action |
| Status bar hint count ("Hints: N", shown only when there are hints; tooltip "Next hint") (stage 3) | the editor | goes through the hints one by one; a hint's menu has **Ignore This Hint** |
| Health's **Open** on a loop-without-Wait line | Health | opens the Binding Flow Editor on that control (proposal 30) |
| First start of the new version with old-layout files | start-up steps (`app/shell/start_steps.rs`) | opens the conversion window: **Not Now** (the program starts with a new empty profile), **Save Zip and Convert**, then **Delete Old Files...** (to the Recycle Bin) or **Keep Them**; a minimized or Windows start-up start waits (tray tooltip "Your files need updating.") and the window opens with the main window |
| Opening an old-layout file from elsewhere (a Device Pack on the desktop, a profile on another drive), or restoring an old History entry | the readers in code map table L (`profile_xml.rs` `read`, `device_zip/wires.rs`, `history/restore.rs`) | the same window with that one file listed; the unreadable-file error "This file uses the old layout. Update it to open it." with an **Update Files...** button; auto-load, the Load Profile action, `--profile` and the control API never open the window |
| Control API | `app/shell/*` | every gesture and way in is a declared action (13 S119-S127), with arguments for drags (13 S125); `bindings.connect` and `bindings.disconnect` for agents and the plugin Applier (proposal 40); `bindings.move {id, to}` orders a control's bindings only; 36 ids go (25 of the tree editor, `editor.bindingAction`, 2 of the Reference form, 8 of the pick lists; S150, BF-G12) |

## 5. Talks to

| Direction | Other subsystem | How |
|---|---|---|
| reads / writes | Profile model and file (page 04: S49 the edit lock, S71 shared actions, the format version) | boxes, connections and places; version 17; the one Undo list; the moving-boxes pass in the edit lock; 04 S49 also lets Undo take back a move while running |
| reads | Action pages (page 05) | the registry replaces the kinds list; the Add Action menu (05 S4, S6, S8; Options > Actions > Add Action Menu stays and orders the Insert menu and the library's Plain actions), the pane (S20, S26), Reference (retired; S60), unfinished actions (S99) and an action's input type (S164) change; Merge Axis and Dual Axis Deadzone lose their pick lists; the other settings forms stay, ten without their child lists |
| calls | Run engine (page 06) | one run object per box; follows connections; Wait on the input thread's clock; the loop guard (S94) and a release after a mode change (S38) stay; the reason record (S196) and the binding counters (S197); while paused only the path to a box that keeps running runs (06 S36, D-06-PAUSE-UPSTREAM, changed by proposal 6) |
| observes | Run observers (06, 13 S147) | one observer while the editor is open; Preview has its own registry so its presses never reach the counters or Session Record |
| builds | Output fakes (`Outputs::recording`, `HostRecorder`) | Preview only |
| calls | Device Pack plan and Before box (page 10 S69; 08 S64, S137, S139) | inserting a flow shows the same box from the same plan, only when the item needs a choice |
| calls | History (page 08 S15, S30) | History skips places; the binding Undo list is separate from History; an old entry is converted in memory for showing and comparing and by Restore |
| calls | Device Library (page 10) and Device Packs (page 08) | configurations and packs carry boxes, connections and places; they have no profile version, so the converter finds the old layout by its shape; `.gmap` number 3 |
| reads | Modules, Claim and Module Setup (page 03) | the Claim gate is drawn read-only from setup; a double-click on it opens Module Setup |
| reads | Modes (page 04) | lanes and the Mode gate are drawn from the mode tree; a mode rename reaches the Condition's "current mode is ..." list as it reaches Change Mode; a deleted mode is taken out of the test |
| calls | OSC Feedback (page 09 S157, S158) | a Feedback row names an action id; the converter writes every copy's id into the row of a split box |
| reads | Device Mapping Editor (page 07) | the look and patterns, and the shared side panel and shortcuts window (`SidePanel.qml` and `ShortcutsWindow.qml` lose their Device-Mapping-Editor-only words; that editor works as before); one window as 07 S1 [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 5 a)] |
| calls | Control API (page 13 S119-S127, S147, S150) | every way in is a declared action; `binding.explain` and `profile.diff` follow the new shapes |
| calls | App shell (page 01) | toolbar, Tools menu, Command Palette, start-up steps, Help topics, Health (counts and names a loaded loop without a Wait box, and "two controls setting one output"), Search (reads connections); Save Diagnostics leaves the Action Library out |
| calls | OSC page (09 S12, S118, S129-S131, S135) and Device Library (10 S69, S79, S82) | the pane and Add Action go with the tree editor; the OSC page's steps join the one Undo list; the Library's copy and restore take the new shapes |
| calls | Glossary and Help | new rows (decision K, proposal 50) and topics |

Doctor checks: none, because what can go wrong here is in the open profile, not in the PC's set-up: a loop without a Wait box and a connection to a missing box are told by Health (S25, S148) and when the profile loads (S5, S27), and files in the old layout get the one-time update window (S277).

## 6. Threads and timers

- The editor, the Action Library window, the conversion window and the pages run on the main (GUI) thread. Editing calls the profile model on the main thread.
- Run observers are called on the input thread with no lock held (06 S100). The editor's observer queues the reason record to the Qt thread through a channel (precedent: `app/test_mode/main_run.rs` `RunEvents`) and limits axis updates itself to Trace's axis rate (0.1-50 a second, default 10), sending the final value once the rate window ends (BF-G7); a path observer is today given every axis event.
- A `Wiring` is single-threaded and the record's notes are thread-local. Preview runs its own `Wiring` on the input thread while the profile is stopped (or on one thread started through `gremlin_core::threads`), with `run_due_timers` called on that thread; its timers use the real clock. Starting the profile ends Preview first (controls let go, loops end).
- Wait boxes are Run timers on the input thread's clock, as Macro's waits are (`macro_action.rs`); Preview's Wait loops use the same machinery on Preview's `Wiring`. A Wait round continues the starting event's chain, so the Logical Device's 8-send limit is unchanged.
- Layout and the logic checker run when the connections change, not on every press (the "nothing reaches this box" mark waits a moment after the last edit: proposal 43). If either is slow on a large setup it moves off the main thread (to confirm in the build).
- The converter runs once, at start-up, before the main window opens a profile (or with it when the program starts minimized): it zips, reads the zip back, converts and reads back file by file and reports progress. It does not run on the input thread.
- A box's settings dialog is not modal on the editor: the editor's chart stays live while it is open.
- With no editor open and no Preview, no new timer or observer runs on the Run's input path: one check per event, as today (`observe.rs`).

## 7. Rule breaks

The rules: one owner per job, pieces declare their own references, no dead code, no temporary code without a removal plan, unreleased so no legacy readers, files under 1,500 lines, nothing skips a layer. Each row is what the design would break unless handled; section 10 carries the work.

| # | Rule | Where | What | Status |
|---|---|---|---|---|
| RB1 | One owner for the list of action kinds | seven partial lists today (section 2) | the registry must replace all seven; the guard test covers all seven | designed (R6, C2); gap BF-G10 |
| RB2 | One owner for a press's path | `dispatch.rs`, `path_record.rs` | the live layer and Preview must not copy the reason logic; the record is made connection-aware in its one owner | designed (G) |
| RB3 | One owner for the observer registry | `observe.rs` `static OBSERVERS` | Preview's presses would reach the binding counters and Session Record | gap BF-G6 |
| RB4 | One owner for Undo of binding edits | pages, API journal, plugin Applier | three more Undo lists exist than the design names (the API journal, the plugin Applier, Search's and Manage Modes'); they stay (13 S70 unchanged), and the pages' layout steps join the one list (answer 20) | gap BF-G3 |
| RB5 | No temporary code | the converter and its old-layout fixtures | one-time code, tracked as an OT entry and `ONE-TIME (OT-n)` comments, guarded by a test (proposal 55); old-shape fixtures kept only for the converter's tests | designed (C11) |
| RB6 | Files under 1,500 lines | `library_ops.rs` 1206, `profile_host.rs` 1356, `output.rs` 1472, `actions/validity.rs` 1399, `profile_xml.rs` 1352, `health.rs` 1146, `OscPage.qml` 1263, `ControlTree.qml` 1202, `help/tools.js` 1460, `WindowDeviceLibrary.qml` 1269 | none can take the new code; each new owner is its own module or file | gap BF-G14 |
| RB7 | Words in code: "connection" is a type name elsewhere | `os_win/src/pipe.rs:486`, `program_bus.rs:61` | new types carry a qualifier (`BoxConnection`); the glossary row says "connection" on screen, in Help and in the spec, and "in code with a qualifier" | gap BF-G13 |
| RB8 | Words on screen: no "tick"; "the profile is running" | `test_checkbox_words.py`; the approved pictures say "Create ticks" in the Before box; 01 S53 now says "select" | the box reads "Create the mode that is missing here" with a checkbox; 01 S53 says "select" (it no longer says "tick") | gap BF-G15 |

## 8. Behaviour spec

### 8.1 The model and the engine

**Connections: what a binding is**

- **S1** It should treat a binding as boxes (the control's box, action boxes and output boxes) joined by connections, saved in the profile, and keep no list of actions inside any box. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, A.1)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S2** It should let a connection run from a named point on one box to another box, let several connections leave one point, and let several connections arrive at one box. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S3** It should write a profile's boxes, connections, settings and places in the profile file at format version 17, and open the file again with exactly those boxes, connections, settings and places. Reading the older layouts is the converter's (16 S279 and S290). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S4** It should work from connections in every place that shows or carries a binding, so a binding made of connections reads the same everywhere: the binding pages' rows, Search's binding text, Health, History's comparison, a Device Pack, a Library configuration (copy and restore), the control API's binding calls, the plugin Applier, the Sensitivity window, the Logical Device links, Auto Mapping and every action editor. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.1)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S5** It should keep an action kind this program doesn't know, with its connections and its place, exactly as written when the profile is opened and saved again; the box passes nothing on. The Run's walk stops at it: a Pause box only past an unknown box does not open the path, and a box past it is not in that binding's reach for the Run. What reads the file (save, History, Library, summaries, health, gates, usages) goes past an unknown box, so nothing is lost. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; A-9; the lead's round 5 item S4); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A; question 16)] (not built yet: BINDING-FLOW stage 1) [test: to be written] A box of a known kind whose settings can't be read (a hand-edited or damaged file) is kept the same way: as it was written, with its connections and place, not run, marked with a problem and listed in Health ("a box whose settings can't be read"); every save, an autosave included, keeps it. [changed 2026-12-24, user: "approved as recommended" (05:04, the Change Mode target and unreadable box questions)]

**What the model refuses**

- **S6** It should refuse a connection into a box that can't take what arrives, and a connection that brings a different input type (button, axis or hat) from the one the box already gets. A box takes the input type of the connections that reach it. The refusal changes nothing and says why in one line (see 16 S24 for the form). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A, C; question 11)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S7** It should refuse a connection from a box to itself, with the same one-line reason. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S8** It should, when a connection is deleted, remove that connection alone and keep both boxes. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A; question 18)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S9** It should, when a box is deleted, remove that box and the connections to and from it, and nothing else, as one Undo step, with no question. The boxes that came after it stay in the profile, are saved, and show the logic checker's "nothing reaches this box" hint (16 S265, which comes with stage 3). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A; question 18 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**One box, one memory**

- **S10** It should make a box that has several connections coming in one live box with one memory: it runs each time any of its connections brings it something, with the value that connection brings, and does not wait for its other connections. A test that needs two controls at once is a Condition with All. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S11** It should let two controls feed one Smart Toggle, so that a press of either flips the same toggle. A box that needs a separate memory for each place is two boxes. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S12** It should run a box once for each arrival: when one press or release reaches a box by two connections (a fork that joins again, or a release that reaches both modes' bindings), the box runs twice, in the order of 16 S19. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2; question 2)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S13** It should keep a box's memory when the mode changes, and let a release that arrives after a mode change reach the boxes the press went through (06 S38). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2, A.5)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S14** It should allow a timing box (Tempo, Double Tap, a Macro that repeats while held) to be fed by two controls, and send both controls' presses through its one memory, mixed. It doesn't refuse this; the logic checker hints at it (16 S262). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S15** It should have no Reference action. To use one box from two places, connect both places into that box; **Duplicate** (the Edit menu, Ctrl+D, and the box's right-click menu; the control-API action is `flowEditor.box.duplicate {box}`, 13 S174) makes an independent copy of the box and its settings. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2; question 8 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S16** It should make each new Merge Axis and each new Dual Axis Deadzone its own box. Their settings keep only First axis and Second axis: there is no pick list, no "+" and no **Use This Axis**. Two axes share one box by a second connection the person draws into it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2; question 10 a, P41)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**Out points and order**

- **S17** It should give Response Curve and Axis Sensitivity an **out** point, and pass the changed value only along the connections that leave that point. Every other point, and the boxes beside the changer, get the value as it arrived. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3; question 3 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S18** It should give a box with its own result (Merge Axis, Split Axis, Hat Buttons, Condition) the rule it has today: each of its points passes what that kind declares for it. Only Response Curve and Axis Sensitivity get a separate **out** point. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3, C; question 3 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S19** It should run the connections that leave one point one after another in a numbered order, lowest first, each box finishing its work for that arrival before the next connection runs. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S20** It should give a new connection the next number on its point and close the gap when a connection is deleted. A number shows on the chart only on a point with two or more connections. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3; question 17 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S21** It should let the person change the order on a point with the connection's right-click menu items **Move Earlier** and **Move Later**, each one named Undo step. A control box's right-click menu should hold **Move Earlier** and **Move Later** too: they move that start among the control's bindings in the mode (S85). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3; question 17 a)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 10 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S22** It should not let one connection's stop (a Condition that is false with nothing on false, a box that fails) keep the other connections that leave the same point from running (06 S35). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S23** It should let the settings form of a kind whose number of points changes set that number: the Chain's **Steps** and Hat Buttons' **4-way / 8-way**, the two kinds whose forms set how many points the box has (S129); each point was a list of actions before. Removing a point that has connections asks first, as 05 S49 does for a Hat Buttons direction that has actions. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; question 9 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**Loops only through a Wait box**

- **S24** It should allow a loop of connections only when every way round it passes a Wait box. A connection that would make a loop with no Wait box in it is refused, whichever way it is made: drawn in the Flow Editor, inserted with a flow, set by the control API or made by the plugin Applier. Nothing changes, and the reason is one line in the form "Not connected: that would make a loop without a Wait box." It shows in the editor's status bar (16 S80) and is the control API's reason. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 22 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S25** It should open a profile file that holds a loop with no Wait box, and say so in Health in a line of its own, **Loop without a Wait box**, that names the boxes. The line counts in the red number on the toolbar (01 S197). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 39 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S26** It should, when the profile runs, leave out only the boxes that form such a loop and run the rest of the profile. A connection into a left-out box brings it nothing, and the program writes one line in the user log naming the boxes. The Run's walk stops at an unknown box (S5), so the Run does not leave out the boxes of a cycle that closes only through an unknown box; Health (S25) goes past an unknown box and still names it as a loop. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; A-9); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S27** It should open such a file, show the axis row's warnings and build Search's binding text without hanging, however the connections loop. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S28** It should keep Logical Device's own limit as it is: a loop between controls stops after 8 sends, with the warning of 06 S94, and a Wait box doesn't change it. Each round of a Wait loop continues the chain of the event that started the loop, as a macro step does (06 S94a), so the rounds of one held loop never add up to the 8. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 14 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**The Wait box**

- **S29** It should offer a **Wait** action, on buttons and keys, with a wait time of at least 10 ms, and refuse a smaller time in its settings. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4, A.5; question 1 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S30** It should not hold anything else up while a Wait box waits: another binding, timer or macro goes on, because Wait runs on the input thread's own timers, as a Macro's waits do (06 S100). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S31** It should treat a Wait box with no loop through it as a plain delay for what follows it, and grey out its repeat setting. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 1 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S32** It should give the Wait box's repeat setting Macro's words: **Hold**, **Count** and **Toggle** (06 S65). A round is once round the loop. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5; P5)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S33** It should, with **Hold**, go on round after round until the control that started the loop is released, and stop on that release even after a mode change (06 S38). The control whose press started the loop (the first press while no loop runs) owns it, also when other controls feed the same box: only its release ends Hold, and any press that reaches the box stops a Toggle loop (S38). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5, A.6)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 13 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S34** It should, with **Count**, run the loop that many times in all and then stop, as Macro's Count does. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5; question 5 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S35** It should, with **Toggle**, go on until the control that started the loop is pressed again. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5; question 5 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S36** It should end every loop at once when the profile stops, and start the next Run with no loop running. A mode change leaves loops running. No Wait timer fires after Stop. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S37** It should end the loop when a round doesn't get back to the Wait box, for example when a Condition in the loop is false with nothing on its false point: that round ends there and no further round starts. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.5; question 6 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S38** It should treat a press that reaches a Wait box whose loop is already running as Macro does: with **Hold** it is ignored (only the release of the control that started the loop stops it); with **Toggle** it stops the loop; with **Count** it is queued, and the rounds play once more after the current ones. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.6)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**While the profile is paused**

- **S39** It should, while the profile is paused, let a Wait loop already running go on, as it does a running macro and a waiting timer, drop a new press that would start one, and still let the release of the control that started a **Hold** loop end it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; question 7 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S40** It should, while the profile is paused, run only the path to a box that keeps running (Pause and Resume, Load Profile) and that box. The other boxes of the same binding don't run. This changes 06 S36 (see "Existing statements that change"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; P6, which changes D-06-PAUSE-UPSTREAM)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**The mode test**

- **S41** It should let a Condition test **current mode is ...** with one mode or several, true when the current mode is any of the modes listed. The test sits among the Condition's other tests and joins with them through the Condition's own All / Any. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S42** It should take "current mode" to mean the mode the program is in when the Condition runs, not the mode of the lane the binding is drawn in. A binding that a mode inherits sees the mode that is current. Only the running mode counts: a mode that inherits Default doesn't count as Default, so the test lists both to cover the family. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; question 13 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S43** It should send a Condition's release to the connection its press took, the mode test included, even when the mode has changed in between (05 S145). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S44** It should rename a mode in every mode test that names it, and take a deleted mode out of the tests that name it. A test left with no mode is unfinished: Save asks first, and the Run leaves the whole Condition out (05 S66, S99). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; question 4 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S45** It should start a new mode test with the mode of the box's settings dialog already chosen (the mode in its title, 16 S128, which stays when the bar's mode changes), so a new test is never an empty list. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; P20)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 14); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: with the mode shown in the Flow Editor's status bar already chosen) [test: to be written]
- **S46** It should label the false point of a Condition **any other mode** on the chart when the Condition holds only the mode test. With other tests joined by All or Any it keeps its plain label. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; P3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**Action declarations**

- **S47** It should give each kind of action one shown name, one palette heading, one list of accepted inputs (button, axis, hat) and one list of connection points, and show the same ones everywhere the program names a kind: the Insert menu and the Flow Editor's palette, the rows' small paths, Search's binding text, Health, the Help lists and the refusal of a connection that doesn't fit. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; question 12 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S48** It should name each kind's connection points: named points (Condition's **true** and **false**, Tempo's **short** and **long**, Double Tap's **single** and **double**, Dual Axis Deadzone's **first** and **second**, Axis Delta's positive and negative, Split Axis's lower and upper), a numbered set (the Chain's steps), one point for each direction (Hat Buttons), one point (Merge Axis, Smart Toggle, Wait), and **out** for the value changers (16 S17). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 1 and 12 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] (was: Double Tap's four, no points named for Dual Axis Deadzone)
- **S49** A press should run while the profile is paused only for Pause and Resume and Load Profile; every other kind, Wait included, should not run (16 S40). Each kind should show a one-line description of what it does in the Action Library, and the logic checker's hints should know which boxes keep a memory and which are timing boxes. The facts the registry declares for each kind are listed in section 3. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; question 12 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S50** It should list the Wait action under **Logic and Timing**, and the Condition's mode test among the Condition's test kinds, in every place that lists kinds. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; P4)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S51** It should let **Options › Actions › Add Action Menu** keep ordering and hiding the kinds, now in the Insert menu and in the Action Library's **Plain actions** list (05 S6, S8). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; question 38 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S52** It should keep the control API's declared editor actions working for a settings form opened in the Binding Flow Editor, and register them under that window's name, not the main window's (13 S119, S125, S127). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; correction 7)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

**A box's place and an open settings editor**

- **S53** It should let a box be moved while its settings editor is open, and still accept OK in that editor: a box's place is not part of its settings, so moving a box never makes OK fail with "This input was changed while its action editor was open." The settings dialog is not modal on the Flow Editor. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E; correction 6; question 21 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### 8.2 The editor window

#### The window and its look (R7, C5; decision D and the approved look)

- **S54** The Binding Flow Editor should be its own window that can be moved and resized and left open while the rest of the program is used. Its title bar should follow the program's window titles (01 S57): "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>". There should be one Binding Flow Editor window for the whole program: opening it again raises it and shows what was asked for (the ways in: 16 S141 and S142). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D; question 30 a, P62)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 01 S57, 07 S1 (the same one-window rule), 01 S58 and S65 (how it is opened).
- **S55** The window should remember its size and place like the other tool windows (01 S145), and should remember, in the program's settings and not in the profile, whether each side panel is pinned or open and each panel's width. What it shows when it opens (everything the first time, then as it was left; the row ways in show that row's control) is 16 S141 and S142. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D; question 31 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 01 S145, 16 S141 and S142.
- **S56** The window's name should be written the same everywhere: **Binding Flow Editor** in its title, menus, messages, tooltips and Help; **Flow Editor** only as the toolbar button's caption and inside the row menu's **Edit in Flow Editor**. No on-screen text, message, tooltip or Help line should say "Flow window". The glossary should list the three names once. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (K; P18)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: `claude/glossary.md`, 01 S58, 05 S126.
- **S57** The window should have the Device Mapping Editor's frame: a menu bar (**File**, **Edit**, **View**, **Insert**, **Arrange**, **Help**), a left panel, a canvas with rulers on a grey background, a right panel and a status bar. The right end of the menu bar should say **Running** while the profile is running and **Stopped** while it isn't (the **Preview** word beside **Stopped** is 16 S212). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, approved look; question 81 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S135 (menu bar order), 01 glossary row 9 (Running / Stopped).
- **S58** The **File** menu should offer **Save as Flow…** (from stage 2, 01 S66; greyed unless boxes are selected; what it does is 16 S178) and **Close** (Ctrl+W); **Import Flow…** is not in it (16 S185). The **Edit** menu should offer **Undo <name>** (Ctrl+Z), **Redo <name>** (Ctrl+Y), **Select All** (Ctrl+A), **Duplicate** (Ctrl+D; the box's right-click menu has it too) and **Delete** (Delete). Each row's key should be shown beside it and in the Keyboard Shortcuts window (07 S133, S100). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D; P12)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S133, S135.
- **S59** The **View** menu should offer **Zoom In** (Ctrl+=), **Zoom Out** (Ctrl+-), **Reset View** (Ctrl+0, 100%), **Show Everything**, **Show Only the Picked Control**, **Follow Presses** (a checkbox, 16 S106), **Setup** (F6) and **Action Library** (F7) to show or fold the two panels, and **Reset Panels**, which puts the panels' width, pin and open state back. Keys follow the Device Mapping Editor's (07 S133); the two Show rows and Follow Presses have none (picks and checkboxes have none there). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D; P12)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S94, S99, S133.
- **S60** The **Insert** menu should offer **Action…**, a submenu of the kinds that fit, in the Add Action Menu's order (the first three, then **Map to**, **Axis and Hat**, **Logic and Timing**, **Other**; a row inserts that kind, connected after the shown control's first binding when one control is shown, else placed in the current mode's lane; 13 S174), and, from stage 2 (01 S66), **Flow…** (the list it opens is the library part's: 16 S154 and S156); they are greyed while the profile is running (16 S92; 01 S66). The **Help** menu should offer **Help** (F1), which opens the Help topic for this window, and **Keyboard Shortcuts…** (Ctrl+K), which opens the Keyboard Shortcuts window (07 S133, S100; 13 S169). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D; P12)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 12); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 13); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: **Action…** opened the library part's list; the Help menu offered only **Help** (F1)) [test: to be written]
  Touches: 07 S135 (Help F1), 16 S154 and S156.
- **S61** Every menu row, every button and every drag in the editor should be a declared control-API action, so the control API's action list shows them and an agent can do what a person does (13 S119-S127). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 13 S119-S127, 13 S161-S186 (the editor's action ids: `flowEditor.*`).
- **S62** The left panel, **Setup**, should hold a box **Find a control…**, the filters **All**, **Bound** and **Not bound**, and a foldable tree of every device with its controls, the Logical Device, the modes, the outputs (vJoy) and a **Keyboard** entry that lists the keys that have bindings (**Not bound** lists no keys). Typing in the box should narrow the tree. **Not bound** should list the controls that have no binding. Picking one should draw its control box with an empty out point (S63). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, I)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 9 a)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 11); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 (the control tree on the binding pages, the same names), 01 S158.
- **S63** Picking a control in the Setup tree should show only that control's paths on the canvas, in every mode, and the status bar should say what is shown ("Showing: T.16000M (4 controls)"). **View › Show Everything** should show every path again ("Showing: everything (3 devices, 2 modes, 80 bindings)"); **View › Show Only the Picked Control** should do what picking does. Dragging a control from the tree onto an open end is 16 S204; dropped on empty chart it does nothing (detail decided by the lead, 2026-12-23). Picking a control that has no binding in the shown mode should draw its control box with an empty out point; the binding is not saved until something is connected (04 S68). Dragging from that point, or **Insert** after it, should make the binding as one Undo step, the drag's connection or the inserted box included (`flowEditor.binding.add` with `to` or `kind`, 13 S172). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, I)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 9 a)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 6); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S64** The right panel should hold the Action Library's items (what it shows and how an item is used is the library part: 16 S157). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S157.
- **S65** The two side panels should be built like the Device Mapping Editor's: each can be pinned and folded, can be resized by its inner edge, remembers its width, pin and open state (S55), and gives way to the canvas in a narrow window. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S99, S128-S131.
- **S66** The status bar should show, left to right: the zoom ("View 100%"), what is shown (S63), the mode ("Mode Default"), then the last change ("Last change: Add connection Tempo (short) → Smart Toggle") or, while the profile is running, the last event and its time (16 S112). While a box's settings are open it should say "Editing: <action> (OK is one Undo step)". The hint count and Preview's words in the bar are 16 S218 and S271; the hint count is shown only here, never as a badge on the toolbar button. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F, G; P16 already covered)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 01 S143 (the shared Undo bar's "Last change: …" wording), 07 S135.
- **S67** Boxes should be drawn like the Device Mapping Editor's chips (dark, fully rounded, a light outline), with the name on top and the box's settings line under it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, approved look)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 (the look of chips).
- **S68** Connections should be light lines between small round connection points. Green, red and blue should be used only for state (lit, stopped, selected). A box with several connection points (Tempo's short and long, a Condition's true and false) should name them beside the points. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, approved look)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 (the declared connection points, C2).

#### Modes, gates and claims on the canvas (R8, decision B)

- **S69** Each mode should be a lane on the canvas, titled "Mode <name>", or "Mode <name> · inherits from <parent>" when it has a parent, in Manage Modes' order. A binding should be drawn in the lane of the mode it lives in. A box reached from bindings of two modes should be drawn once, in the lane of the first binding that reaches it in Manage Modes' order (or in its own `<lane mode>` when no binding reaches it); the other mode's connection crosses into that lane, and the box carries the "shared" mark. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 17 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S42 (a mode inherits from a mode).
- **S70** Every path should start with its control, then two gates, then its boxes. The first gate, **Mode: <name>**, should say **active** when the path's mode is the profile's current mode and **not active** when it isn't, except that a path a child mode inherits reads "active (inherited by <child>)" (S73); the words "active / not active" stay as drawn in the approved pictures. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; P14 not taken)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 06 S196 (the reason record already says "another mode").
- **S71** The second gate, **Claim**, should say "claimed: <device>" or "not claimed". It should not be drawn on a path that ends only at an Xbox pad, because Xbox output has no claims; a path with a vJoy output as well shows the vJoy claim. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 14 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 03 S36 (claims are Module Setup's, not the profile's). On a path that ends only at an Xbox pad the gate is not drawn (S71; the Xbox part of gap BF-G38 is closed).
- **S72** The gates should be read-only and drawn dashed. They should not be saved in the profile, can't be deleted or given connections, and are not Undo steps; they are drawn from the profile's modes, the claims in Module Setup and the state of the profile. Double-clicking a **Claim** gate should open Module Setup for that device. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 03 (Module Setup, claims), 04 S49 (nothing "saved in the profile" here).
- **S73** A mode's own bindings for a control should replace its parent's, and for a control it has no bindings for the parent's should run (as today: `wiring/runtime.rs`). While a child mode is current, the Mode gate on a parent's path that the child inherits should say "active (inherited by <child>)"; the gate on a parent's path for a control the child has its own bindings for should say "not active". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; question 24 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S42 (this is the statement of the override the spec lacked).
- **S74** A child's lane should show only its own bindings as boxes, and the bindings it inherits as one dashed chip that names the controls ("Button 2, Button 3, X Axis · inherited from Default", "they run Default's paths above"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S42.
- **S75** While the profile is paused, a **Pause** gate should be drawn on each path after Claim, and each box that keeps running while paused (Pause / Resume, Load Profile and any kind its declaration says runs from a press while paused) should be marked. While the profile isn't paused no Pause gate is drawn. While paused only the path that leads to a box that keeps running runs (page 06 S36, D-06-PAUSE-UPSTREAM). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; P6)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 06 S36, S196 ("paused" is a reason), 05 (the registry's flag, R6).
- **S76** A Condition's test "current mode is …" (page 05's part) should be drawn on its box like its other tests, with the modes it names. The false point of a mode test should be labelled as 16 S46 says (**any other mode** only when the Condition holds nothing but the mode test). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (B; P3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 (Condition, the mode test).

#### Editing at once, one Undo step each (R9, decision F)

- **S77** A change to the wiring should take effect on the open profile the moment it is made, with no Apply or Discard for the chart. The changes are: drawing a connection, deleting a connection, reordering the connections that leave one point, adding a box (from the library or from Insert), deleting a box, dropping a library item, and moving boxes (16 S96). Each should be one Undo step with a name. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 S24, S25, 07 S55a (one gesture is one step).
- **S78** A connection should be drawn by dragging from a box's connection point to another box (or the other way), selected by clicking it, and deleted with **Delete** or **Edit › Delete**. Pressing Esc during a drag should cancel it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F, A.3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S79** The connection a Wait box sends back to an earlier box should be drawn in its own style, dashed with a loop mark, so the one loop the program allows can be seen. While a connection that would make a loop with no Wait box in it is being dragged, the line should turn red and the reason should show at the pointer before the mouse is let go. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4; P1)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S24 (the refusal rule is the model part's).
- **S80** A connection the program refuses should not be made, and the status bar should say why in one line, for example "Not connected: that would make a loop without a Wait box." or "Not connected: Tempo takes a button, and X Axis is an axis." No message box and no step is made. The same sentence should be the control API's reason. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; question 22 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S24, 16 S6, 13 `bindings.connect` (P40).
- **S81** The connections that leave one point should run in an order that the user can change. A number should show on a point that has two or more connections, and right-clicking a connection should offer **Move Earlier** and **Move Later**. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.3; question 17 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S19 and S21.
- **S82** **Delete** should remove the selected boxes and connections as one Undo step, with no question. Deleting a box should remove it and every connection to or from it; the boxes after it stay, are saved, and show the "nothing reaches this box" hint (16 S265; the hint comes with stage 3 and shows its mark only after a short pause, not while the box is being wired, P43). Dragging on empty canvas should select the boxes and connections inside the rectangle, and **Edit › Select All** should select everything shown. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F, I; question 18 a, P43)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S136 (Select All), 05 S25, 16 S193 (an inserted flow's unconnected open end is kept the same way).
- **S83** Double-clicking a box, or pressing Enter on a selected box, should open that action's own settings editor (the one Device Bindings uses today), titled "<action> · <device> · <control> · Mode <mode>" (16 S128), while the box stays outlined. **OK** should apply the settings as one Undo step, **Cancel** should change nothing, and **OK** with nothing changed should make no step (05 S24). The dialog should show the box's label (a text field) and **Activate on press** and **Activate on release** above the form. The settings editor should hold only the action's own settings: what used to be its lists (Tempo's short and long press, a Condition's true and false) are the box's connection points, connected on the canvas. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; C10 and correction 11 for the last sentence)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 3 and 4 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 S24, S25, and the per-action forms.
- **S84** The settings editor should not block the Binding Flow Editor: while it is open, the chart can be scrolled and zoomed and boxes can be moved. **Edit › Undo** and **Redo** should be greyed (01 S66) until it is closed. Only one settings editor should be open at a time: a double-click, or Enter, on another box should bring the open one to the front and change nothing until it is closed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; question 21 a)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 4); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 S36 (the dialog is not modal on the editor).
- **S85** **Treat as**, a control's virtual button settings and its Note should be edited in the control box's own settings dialog (double-click the control box). A control with several bindings in a mode has one control box for each, each with its own **Treat as**, virtual button settings and Note; the starts are ordered (S21). The dialog should keep its changes until **OK**: **OK** writes **Treat as**, the virtual button settings and the Note as one Undo step ("Edit Button 3"), **Cancel** drops them, and a yes to the Treat as question (05 S46) removes the connections with that **OK**. The dialog's **OK** and **Cancel** are otherwise the box dialog's own. A control box whose **Treat as** is not the control's own kind should carry a small label beside its name, for example "axis as button". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; question 29 a, P25)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 2 a)] [changed 2026-12-23, user: 'approved as recommended' (Stage 1 contract question 19 a: each binding's start is drawn as the control's box with its own settings dialog)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 1); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) (was: the dialog's OK and Cancel are the box dialog's own (the contract's "edits at once" is not used)) [test: to be written]
  Touches: 04 S69-S70 (Treat as; asked before changing on a binding that has connections), 05 S4, S5.
- **S86** A change should be named so Undo shows what it will take back. **Edit › Undo** and **Edit › Redo** should read "Undo <name>" and "Redo <name>", and the status bar should show "Last change: <name>". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 (Edit › Undo / Redo), 01 S143.
- **S87** While a box's settings editor is open, an edit made in another window to the same input (a Device Bindings page, Manage Modes, History's Restore) should show in the chart, and **OK** should be refused with "This input was changed while its action editor was open." (today's text and rule). While the editor is open the chart should follow every change made elsewhere. A mode rename is not such a change: an open settings dialog follows it (04 S44), keeps its changes, and its **OK** is not refused, also after the rename's Undo. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; MODEL S-4, N-3); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (D, F)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 S24, 08 (History Restore), 04 S46a (Manage Modes' edits).

#### One Undo list (R10, C4, correction 9)

- **S88** The profile should own one Undo list for the person's own binding edits. The Binding Flow Editor and the four binding pages (Device Bindings, Keyboard, Logical Device, OSC) should use it: Ctrl+Z in either window takes back the latest change made in either, and each step's name says where it was made. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.2, correction 9; question 20 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Changes 05 S35, S127, 06 S83, 09 S131 (the changed text is on those pages).
- **S89** A step in the list should be one wiring change (16 S77), one **OK** in a box's settings, one Delete, one move of boxes, Tidy, Align or Distribute (16 S96, 16 S100, 16 S101), and the binding pages' own changes: group, order and name changes, and the OSC page's address and settings changes, in the order they were made. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F; question 20 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 05 S24, S25, S127.
- **S90** The program-driven Undo scopes should stay as they are: the control API's own journal (`undo {scope: api}`), the plugin Applier's Undo, Search's binding fix and Manage Modes' Undo. A change made by one of them should show in an open chart but should not become a step in the shared list, and Ctrl+Z in the editor should not take it back. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (correction 9)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 13 S70 (unchanged; its text names exactly these scopes), 15 S9, 04 S46a.
- **S91** The shared list should keep 50 steps, and a new change should clear Redo. It should be emptied when another profile opens, and when a mode is deleted, the parts of a step that name it should be dropped. A part names a mode when its input or lane is in that mode or one of its boxes' settings names it (a Change Mode target, a Condition's "current mode is" test); the parts that name the deleted mode go, a part whose connections lead to a dropped or missing box goes with them, and a step left with no part goes; this is the same split a page Discard makes (06 S83, forget_page_steps). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.2; question 20 a)] [changed 2026-12-23, taken overnight (job 61 item 2, U2-4): drop only the parts that name the deleted mode (was: drop the whole step)] (not built yet: BINDING-FLOW stage 1) [test: to be written] [changed 2026-12-24, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; job 61 item 2 / D1); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written] (was: and when a mode is deleted, the parts of a step that name it should be dropped: a step whose boxes all still exist keeps its other parts, the same split a page Discard makes (06 S83), and a step left with no part goes.)
  Touches: 05 S35, 04 S46.

#### While the profile is running (R11, F.3)

- **S92** While the profile is running, the Binding Flow Editor should let the user look: pick a control, filter, scroll, zoom, select, press a control to find it (16 S105), open a box's settings to read them, and see the lights (16 S107). Nothing saved in the profile should change, except moving boxes and tidying (16 S93). The controls that would edit (drawing, deleting, dropping, **OK** in a settings editor, **Insert**) should be greyed or do nothing, with no new message text; the running note should read only "The profile is running." Run just runs: an open box settings dialog keeps its changes, and its **OK** works again once the profile stops [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3)] [changed 2026-12-23, user, 21:30: "7 approved as recommended, Run just runs", D-BINDING-FLOW-STAGE1-ANSWERS2 question 11] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S49 (the lock, kept; its one text is 04 S49), 05 S32.
- **S93** While the profile is running, moving boxes and the Arrange commands that only move boxes (Tidy Everything, Tidy Selection, Align, Distribute) should still work, because a box's place is saved in the profile but is not part of what runs. **Undo** should work while the profile is running only when the newest step is a move of boxes; it should be greyed when the newest step is a wiring change, and the list stays in order. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3; question 19 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S49 (the one text is 04 S49, which also holds the Undo sentence).
- **S94** While the profile is running, the Action Library's rows in the docked panel should be greyed (nothing can be dragged in). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S157.
- **S95** Switching modes should stay allowed while the profile is running, as 04 S49 says. The status bar's mode and the Mode gates (16 S70) should follow the current mode as it changes. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3, B)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 04 S49, 06 S38 (a release after a mode change still reaches the bindings of the mode of the press; its lit path is that mode's lane).

#### Places (R12, decision E, correction 6)

- **S96** A box should have a saved place once the user has moved it. A move should be one Undo step per drag, made when the mouse is let go (several selected boxes moved together are one step), and should mark the profile as changed. A move should not write a recovery copy by itself: it is saved with the next ordinary save. A box nobody has moved should have no saved place and should be laid out automatically (16 S99). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E; question 19 a, P63)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S55a, 08 S15.
- **S97** A box's place should be saved on the box, in the profile and inside flows, so it keeps its place when its flow or binding travels (profile Export, a Device Library configuration, Restore, a Device Pack). History, `profile.diff`, the Device Library's Compare and the check that an open settings editor is out of date should all skip places: a move should make no History entry, a save in which only places changed should record nothing, and "what differs" should never report a box that only moved. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E, correction 6)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 08 S15 (the one text that keeps places out of History), 10 (configurations, Copy, Restore), 13 S150, 08 (Export / Import Device, `.gmap`).
- **S98** The rule of S53 about the fingerprint: a place is not part of what the editor compares. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E, correction 6)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 08 S15, 05 S24.

#### Layout and drawing (R13, C6, decision I)

- **S99** Boxes with no place should be laid out automatically, left to right inside each mode lane: first the control, then its gates, then each step by its depth from the control, then the outputs, ordered so that connections cross as little as possible. The same profile should always give the same layout, and boxes that have a place should stay where they are. A box dropped on empty canvas should take the place where it was dropped. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I, C6)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S100** **Arrange › Tidy Everything** should lay out every box in the shown lanes as 16 S99 does, and **Tidy Selection** only the selected boxes. Each should save the result as places, so the layout stays put when boxes are added and Tidy can be run again any time. Each should be one Undo step named "Tidy Everything" or "Tidy Selection", however many boxes move, and should work while the profile is running (16 S93). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I; question 23 a, P19 already covered)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S101** **Arrange** should also offer every Align and Distribute command the Device Mapping Editor has (Align Left, Align Top, Distribute Across and Distribute Down among them, 07 S118, S134), **Zoom to Selection** (Ctrl+2) and **Zoom to Fit** (Ctrl+1). Each Align and Distribute should be one Undo step. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I; P11 already covered)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S118, S133, S134, S94.
- **S102** The canvas should zoom from 10% to 400%. Zoomed out below 60%, a box should shrink to a chip with its title only, a path's two gates should shrink to one dashed "Mode · Claim" chip, and a lane's inherited bindings stay one dashed chip; zoomed in, boxes should show their settings line again. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I; question 25 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S94 (the Device Mapping Editor zooms 50-600%).
- **S103** A profile with hundreds of bindings should open and scroll without the window freezing: only the boxes and connections in view are drawn, and scrolling or zooming draws the rest as soon as it comes into view. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: the figure for "without freezing" is not set; it is fixed at the build as a test figure (boxes and frames per second on a named large fixture, for example 500 bindings) and the user approves it then.
- **S104** When a lane has more bindings than are drawn, its title should say how many are shown ("Mode Default · 12 of 74 bindings shown (the lane scrolls)") and the lane should scroll to show the rest. A lane should be drawn at most as tall as the chart's visible height less the next lane's title row; a taller lane scrolls inside itself. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I; seen in picture 07)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 15); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### Press to find (R13)

- **S105** With the editor open, pressing a control on a device should find it: select it in the **Setup** tree, bring its path into view in every lane that has one, outline it, and write "found: you pressed it" beside it. It should find joystick buttons, axes and hats only, not keys or the Logical Device. It should work whether the profile is running or not, and should change nothing saved. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 11); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 07 S58, S163 (Press to find on the Mapping Editor), 02 (the input cache that carries presses to windows).
- **S106** Pressing a control should switch what is shown to that control only while **View › Follow Presses** is selected (clear by default). With it clear, pressing a control that isn't shown should name it in the status bar and find it only when everything is shown. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (I; question 26 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### The live layer (R14, decision G, correction 5)

- **S107** Every event on a control (a press, a release, an axis move or a hat change) should light its path while the editor is open: the control, gates, boxes and connections it took in green, the boxes and connections it didn't take staying grey. The light should fade out 2 seconds after the event, with no setting for the time, and a new event should replace the lights of the earlier one. The status bar should say "Last press", "Last release" or "Last move" (16 S112). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G; question 27 a, P15 already covered)] (not built yet: BINDING-FLOW stage 1) [test: to be written] A release that comes less than half a second after its press keeps the press's path lit beside its own, so a quick tap shows what the press reached; a slower release replaces the press's lights as above. [changed 2026-12-24, user: "approved as recommended" (05:47)]
  Touches: 06 S196 (the reason record; its one text is 06 S196).
- **S108** A box that ran more than once for one press (reached twice, or inside a Wait loop) should show a small count on its lit box ("×3" or, for a Wait loop, "round 3"). Only a Wait box in a loop should number its rounds; the later send of a plain Wait delay (no loop) is a record of its own and shows no number. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G; P8)] [changed 2026-12-23, user: "all approved as recommended" (Stage 1 question 3), D-BINDING-FLOW-STAGE1-ANSWERS2] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 16 S12, 16 S28.
- **S109** Where a press stopped, the box should turn red and give the reason in words from the reason record: for example "stopped here: Button 5 isn't held (nothing on false)"; where a binding didn't run at all, the reason is on its Mode or Claim gate ("not run: another mode", "not run: paused"). For the same press, the chart's stop reason and Trace's Path row should say the same words. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1) [test: to be written] The words are the test's own ("Button 5 isn't held"), leaving out the binding's own device; the Path row writes "not run: Button 5 isn't held" (06 S196). [changed 2026-12-24, user: "approved as recommended" (questions 2 and 3 of the 04:20 set)]
  Touches: 06 S196 (the list of reasons and the one record that feeds both; its one text is 06 S196), 13 S147 (`binding.explain`).
- **S110** For an axis, the value should show on the lit connections as a small label (0.42 into a Response Curve, 0.31 out of it). The labels should be updated no more often than Trace's axis rate (01 S148: 0.1 to 50 a second, 10 by default), however fast the axis moves, and when the axis stops the label should end on the real final value, with the values each box passed on and the time (06 S203: while the editor is open each axis event in a window builds its record and the newest is sent). [changed 2026-12-24, user: "approved as recommended" (questions 2 and 3 of the 04:20 set)] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G, correction 5; question 28 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 01 S148, 06 S196 ("axes at the axis rate limit"; the rate is applied by the program, 06 S203).
- **S111** Hovering a lit connection should show that step's time ("Tempo → Smart Toggle · 0.02 ms"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 06 S196 ("the time between steps").
- **S112** The status bar should show the last event and its whole time, end to end ("Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G; question 27 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] For such a quick tap the status bar says "Last press and release: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end". [changed 2026-12-24, user: "approved as recommended" (05:47)]
- **S113** While the profile isn't running the chart should show no lights from presses, and stopping the profile should clear the lights. (Preview lights its own presses with the same drawing: 16 S239.) [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S114** Showing the live layer should not change what any press does or what reaches the outputs, and should not count a press twice in the binding counters (06 S197). With no Binding Flow Editor open, a press should cost nothing extra (the observer and its rate are page 06's, 06 S201-S203; checked by `perf.latency`). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (G; correction 5)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 06 S196, S197, 13 S147.

#### A way in that belongs to the editor's window rules

- **S115** Pressing **Ctrl+E** with a binding row selected on a binding page should open the Binding Flow Editor on that row's control, the same as Enter and the row menu's **Edit in Flow Editor**. The key should be shown beside the menu item. It does not clash with the Device Mapping Editor's Ctrl+E (Edit Mapping), which works only inside that window. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P29)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
  Touches: 01 S67 (the shortcut list), 05 S126 (the row menu), 07 S135.

### 8.3 The binding pages and the ways in

#### A. The small pictures on the rows

- **S116** On Device Bindings, Keyboard, Logical Device and OSC, a control row whose binding is one plain output (one output box, nothing else) should show that output as its chip, as today. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S117** A control row whose binding is anything more than one plain output should show a small path in place of the chip: one tag for each box, in order; a fork drawn as a split with each connection point named (short / long, true / false); a join drawn as the branches meeting again at one output; and a loop through a Wait box drawn as a turn-back arrow with the word "repeats". Each tag names the action and where it goes, as the chip does today (vJoy output label, keys, mouse button or "Motion", profile, program or sound file name, mode). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, A, K)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S118** A control with more than one binding should show one small path for each binding, each on its own line, in the order of the control's bindings in the mode (16 S21: the order Move Earlier and Move Later change), each binding's path in the order of its connections. After three it should show "+N more bindings", and hovering the row shows all of them. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, I; question 33 a)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 2 a)] [changed 2026-12-23, user: 'approved as recommended' (Stage 1 contract question 19 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S119** A small path of more than about six tags should fold into "… +N" after the sixth, and hovering the row shows the whole path. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages; question 34 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S120** The small path should read the same on all four pages, and should change at once when the binding changes, whether it was changed in the Binding Flow Editor, by Undo, by a History restore or from another window. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, C)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S121** Hovering a control row should show a small picture of that binding's chart with its Mode and Claim gates drawn, a button **Edit in Flow Editor**, and the line "Double-click the row or press Enter to open it in the Binding Flow Editor." The button does what the row menu's **Edit in Flow Editor** does (16 S133). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; question 84 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S122** A Map to vJoy (or other output) box that can't be sent should show the red "⚠ <control>" with the same tooltip on its tag in the row's small path, nested ones included; on a plain binding the chip shows it. In the Binding Flow Editor the box shows it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S123** The Find bar and its filters (**Ungrouped**, **No bindings in this mode**, **Binding output not found**), groups, order, Appearance, the live lights and bars, and Rename should work on all four pages as they do today. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### B. The tree editor goes; the settings forms stay

- **S124** No row on the four pages should have the small arrow that unfolded the action tree, no tree of actions should show under a row, and no action pane should stand beside the list on any of the four pages. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S125** Clicking a row should select it and nothing else. Settings that are not actions (the OSC page's **Edit Settings…** and **Change Address…**, the Logical Device page's **Assign Hardware**, **Module Setup…**) stay in the row menu. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages; question 32 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S126** Nothing on the four pages should edit a binding's boxes except the row menu's **Insert** (16 S134), its **Delete actions…**, and (stage 2) the drop of a library item on a row (16 S145). Every other edit is made in the Binding Flow Editor. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, F.3, P27)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S127** The action settings forms should stay as they are, 27 of them (Reference's form goes and Wait's comes, 16 S131), and each should open from its box in the Binding Flow Editor with OK and Cancel as today; OK should be one Undo step. A form should not open from a page. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, F.1; question 8 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S128** A form opened from the Binding Flow Editor should be titled with the action, the device, the control and the mode it belongs to (for example "Tempo · T.16000M · Button 3 · Mode Default"), and should stay on that mode when the mode on the bar changes. The control API should know the form's actions as actions of the Binding Flow Editor's window. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C12; correction 7)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S129** The settings forms of the ten actions that held other actions (Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle, Hat Buttons) should show only that action's own settings: no list of child actions, no "add an action here" area and no place to drop actions. The branches they had (true / false, short / long, steps, directions) are connection points on the box in the Binding Flow Editor. Settings that set how many points a box has (Chain's steps, Hat Buttons' 4-way and 8-way) stay in the form, and making the number smaller asks first when a point that goes has connections (05 S49; 16 S23). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; correction 11; question 9 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S130** The Merge Axis and Dual Axis Deadzone forms should keep only **First axis** and **Second axis**: no "+", no pick list, no **Use This Axis**. Each of the two axes should be set with the press-to-pick listener (**Record Inputs**, then move the axis; `qml/InputListener.qml`); the control API's `editor.mergeAxis.set.axis.first` and the three like it keep their ids and take `device` and `axis`. Two controls share one of these boxes by a second connection into it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2; P41; question 10)] [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; wave 2 question 5); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S131** The Reference action should be gone: it is not in the Insert menus, the row menu's **Insert**, the Action Library or Options › Actions › Add Action Menu, and it has no settings form (no **Share this action** / **Duplicate this action**, no pick list). Sharing a box is a second connection into it, Duplicate copies the box (16 S15), and a profile that held a Reference is converted by 16 S310. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.2; question 8 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### C. The row menu and the ways in

- **S132** The right-click menu shared by the four pages should hold, in this order: **Undo**, **Redo**; **Edit in Flow Editor**, **Insert**; **Rename**, **Clear Name**, **History**, **Find uses…**; **Module Setup…** (where it is today), **Appearance…**; and **Delete actions…** (red, the last of these items; the Group, Groups and Order sections stay below it, as today). Axis rows also hold **Sensitivity…** between Module Setup… and Appearance…, as today. **Add Action** is gone. The OSC page's own rows (09 S135) stay. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, P27)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 6 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S133** **Edit in Flow Editor** should open the Binding Flow Editor showing that row's control (16 S142). The menu item should show its shortcut (16 S138). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; question 84 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S134** **Insert** should be a submenu listing the actions that fit the row's control, in the order and with the hiding of S135, with the first three as quick adds and the rest under **Map to**, **Axis and Hat**, **Logic and Timing** and **Other**. Choosing one should add that box to the control's binding in the mode the page shows, connected from the control's first binding (n = 1) after that binding's other connections (as the drop does, 16 S192 and S203), as one Undo step named "Insert <action>", and the row's small path should update. On a control with no binding in that mode it makes the first binding. It isn't shown while the profile is running (01 S66, 04 S49). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P27)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 2 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S135** Options › Actions › Add Action Menu should keep its name and place, and its order and hiding should set the order of the Binding Flow Editor's Insert menu, the row menu's **Insert** and the Action Library's **Plain actions** (05 S6; 01 S53). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (C; question 38 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S136** Double-clicking a control row, or pressing Enter with a control row selected, should do what **Edit in Flow Editor** does. Double-clicking a group heading, the fold arrow or a name being renamed should keep doing what it does now. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S137** With several rows selected, Enter, **Edit in Flow Editor** and **Insert** should work on the first selected control in the list's order, and the Binding Flow Editor should show only that control. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; question 37 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S138** Ctrl+E should work as S115 says, on all four pages. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P29)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S139** The toolbar should have a button **Flow Editor** right after **Mapping Editor**, with the Bootstrap Icons glyph diagram-3 (share, if the shipped font lacks it) and the tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P23)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S140** When the main window is too narrow for the toolbar's captions, the **Flow Editor** button should lose its caption with the others and keep its icon, and it should not make the smallest window the program allows wider than the icon-only toolbar already needs. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S141** There should be one Binding Flow Editor window. The toolbar button and **Tools › Mapping › Binding Flow Editor** should open it as it was left (showing everything the first time) with its panels, size and place remembered; when it is already open, they bring it to the front and change nothing in it. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, D; questions 30 a, 31 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S142** Every way in made from a row (the row menu, the hover button, double-click, Enter, Ctrl+E) should open the window at that row's control; when the window is already open it should be brought to the front and show that control. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; questions 30 a, 31 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S143** **Tools › Mapping** should list **Binding Flow Editor** and then **Action Library**, between **Device Mapping Editor** and **Auto Mapping Tool**, with no "…" after them. The **Action Library** item should not appear before stage 2 (01 S66). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P32; question 44 a)] (not built yet: BINDING-FLOW stage 1 for Binding Flow Editor, stage 2 for Action Library) [test: to be written]
- **S144** The Command Palette (Ctrl+K) should find **Binding Flow Editor** and **Action Library** by their names and by the words "flow", "connection" and "library". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J; P31)] (not built yet: BINDING-FLOW stage 1 for Binding Flow Editor, stage 2 for Action Library) [test: to be written]
- **S145** Dropping an item from the Action Library onto a control row should open the Binding Flow Editor at that control and insert the item there, connected to the control, in the mode the page shows: the first open end of a flow gets the connection and any other stays open (16 S192 and S203). The **Before you insert** box should show first only when the item needs a choice (16 S194). The insert should be one Undo step and should replace nothing. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, E.2.2; questions 35 a, 51)] (not built yet: BINDING-FLOW stage 2) [test: to be written]
- **S146** A row that the item doesn't fit (an axis item on a button row, by the item's **Fits**, 16 S167) should not take the drop and should show the no-drop cursor. On a control with no binding in the page's mode, the drop should make the binding in that mode, and one Undo should take back the binding and the insert. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, E.2.2; question 36 a)] (not built yet: BINDING-FLOW stage 2) [test: to be written]
- **S147** While the profile is running, every way in to the Binding Flow Editor (the button, **Tools › Mapping**, **Edit in Flow Editor**, double-click, Enter, Ctrl+E, the hover button) should open it for looking and moving boxes only (04 S49), and a drop on a row should do nothing. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (F.3, J)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S148** In Health, **Open** on a **Loop without a Wait box** line should open the Binding Flow Editor at that control with the loop shown; **Open** on any other line should keep opening its binding page (01 S197). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (A.4-6; P30)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### D. Every way in is a declared action

- **S149** Each way in should be a declared control-API action, with one action for each thing it does; the click, shortcut, double-click, Enter, hover button and drop all start the same action (13 S125). The ids (13 S120 form) are `tools.bindingFlowEditor` (the toolbar button and the Tools item), `tools.actionLibrary` (stage 2), `bindings.row.editInFlow {row}`, `keyboard.row.editInFlow {row}`, `logical.row.editInFlow {row}`, `osc.row.editInFlow {row}` (the menu item, hover button, double-click, Enter and Ctrl+E), and `bindings.row.insertItem {row, item}`, `keyboard.row.insertItem`, `logical.row.insertItem`, `osc.row.insertItem` (one id on every page: `item` is an action kind at stage 1 (its `type` from `actions.types`, 13 S164; the row menu's **Insert**) or an Action Library item's shown name at stage 2 (the drop); there is no `insertBox`). Each has its line in `action_ids.txt` and its `enabled` and `reason` as 13 S121 says: while the profile is running `insertItem` is disabled with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (J, C12)] (not built yet: BINDING-FLOW stage 1) [test: to be written]
- **S150** The ids that belonged to the tree editor and to the removed forms should be removed in the same change, since an id is removed only by a spec change (the header of `action_ids.txt`): `bindings.action.delete`, `bindings.action.open`, the `keyboard.action.*`, `logical.action.*` and `osc.action.*` ids, the four `<page>.row.addAction`, `editor.binding.move`, `editor.binding.remove`, `editor.node.*` (6), `editor.pane.*` (4), `editor.selector.add.action` (25 ids), `editor.bindingAction` (the open id of a binding's action pane; the open id of the Binding Flow Editor at a control takes its place, 13 S162), the Reference form's `editor.reference.share.action` and `editor.reference.duplicate.action`, and the ids of the child lists and of the Merge Axis and Dual Axis Deadzone pick lists that the forms of S129 and S130 no longer have. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (pages, C12)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

### 8.4 The Action Library and flows

#### A. The window and the docked panel

- **S151** The program should have one **Action Library** window. It should open from Tools › Mapping › Action Library (the
  Command Palette finds it), from the **Open Library** button of the Binding Flow Editor's docked panel, and from the (i)
  button on a row of that panel. Opening it again raises the same window (one window, as 07 S1), and opening it from (i)
  selects that row's item. It should remember its size and place like the other tool windows. [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2, J)] (not built yet: BINDING-FLOW stage 2) [test: to be written]
  Touches: 01 S65 (the Tools menu row; its one text is 01 S65), 07 S1, 13 S119.

- **S152** The window should show a list on the left and the details of the selected item on the right. Above the list it
  should have a box **Find an action or a flow...**, **Show** (**All**, **Actions**, **Flows**), **Level** (**Any**,
  **Simple**, **Advanced**) and **Fits** (**any control**, **a button**, **an axis**, **a hat**); at the top right it should
  have the button **Import Flow...**. Find, Show, Level and Fits should all narrow the same list, and the counts in the group
  headings (S154) should follow them. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2;
  question 82)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 11.

- **S153** **Find** should narrow the list as the user types, with no button, and match an item's name and the four texts of
  its details: **What it does**, **Where to use it**, **How it flows** and **Settings you'll want to change**. Typing
  "repeat" should find "Hold to repeat a key" through its text. For a Plain action it should match the name and the one-line
  "what it does"; for a flow of the user's own, the name and its description. [new 2026-12-23, user: the BINDING-FLOW design
  and its answers, D-BINDING-FLOW (E.2; P37)] (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for flows)
  [test: to be written]

- **S154** The list should have four groups, each a folding heading with its count: **Plain actions (n)**, **Built-in flows
  (n)**, **Mine (n)** and **Imported (n)**. Plain actions should be closed at first and the others open. A row should show a
  drag handle, the name and a **Simple** or **Advanced** tag (a Plain action has no tag). A name too long for the row should
  be cut with "..." and show in full on hover (as 09 S91). Built-in flows should stay in the order of S208; Mine and Imported
  should list the newest first (last saved, duplicated or imported on top). (detail decided by the lead, 2026-12-23) [new 2026-12-23, user: the BINDING-FLOW design
  and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 11.

- **S155** The window should remember **Show** and **Level** between openings and start with **Find** empty. **Fits** should
  start as the kind of control the Binding Flow Editor is showing (a button, an axis or a hat) when it shows one control,
  and as **any control** otherwise; it should not be remembered. [new 2026-12-23, user: the BINDING-FLOW design and its
  answers, D-BINDING-FLOW (E.2; P39)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S156** **Plain actions** should list one row for every kind of action that Options › Actions › Add Action Menu offers, in
  that list's order, by the name the Add Action Menu shows, under that kind's heading (Map to, Axis and Hat, Logic and
  Timing, Other). An action the user cleared there should not show; a new kind of action should show with no change to the
  Library. Plain actions are not flows: a row has no Level tag, no Mine or Imported version, and fits the inputs the action
  accepts. It is the Flow Editor's palette: dragging a row onto the chart places that action (S202 to S207). [new 2026-12-23, user:
  the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 38 a)] (not built yet: BINDING-FLOW stage 1)
  [test: to be written] Touches: 05 S6 and 01 S53 (the Add Action Menu list).

- **S157** The Binding Flow Editor should dock the same items in its right-hand panel, titled **Action Library**, built like
  the Device Mapping Editor's side panels (pin, fold, a drawer left ajar, a width the user sets; 07 S128-S131). It should
  show **Open Library**, the **Find** box, **Show** and **Level** as in S152, one line **Fits: <control> (a button / an axis /
  a hat)**, the four groups of S154, and at the foot the line "Drag a row onto the chart or onto a control's box. (i): more in
  the Library." In stage 1 the panel should show the **Find** box, the **Fits** line and the **Plain actions** group only.
  [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 44 a)] (not built yet:
  BINDING-FLOW stage 1 for Find, Fits and Plain actions; stage 2 for the rest) [test: to be written] Pictures 03, 09, 10.

- **S158** The panel's fold, pin and width should be remembered like the Mapping Editor's panels (07 S128); its **Find**,
  **Show** and **Level** should not be remembered and should start as **Find** empty, **Show** All, **Level** Any. [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1 for
  fold, pin, width and Find; stage 2 for Show and Level) [test: to be written]

- **S159** In the panel, **Fits** should follow the control picked in the Setup tree or filtered to in the chart: a button, an
  axis or a hat control should show only the items that fit it, and picking another control should change the list at once.
  With several controls shown, or none picked, it should read "Fits: any control" and filter nothing. [new 2026-12-23, user:
  the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1) [test: to be
  written] Pictures 03, 09.

- **S160** The panel's **Fits** line should be clickable: a click should switch the filter off, so the line reads "Fits: any
  control" and every item shows; a second click should return to following the picked control (S159). Switching it off should
  hold while the user picks other controls, until the second click. [new 2026-12-23, user: the BINDING-FLOW design and its
  answers, D-BINDING-FLOW (E.2; P17)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S161** A row in the panel should have an (i) button that opens the Action Library window with that item selected (S151). A
  single click on the row should only select it; hovering it should show a one-line card, the first sentence of the item's
  **What it does**. In stage 1, where there is no window, a row should have no (i) button. [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 48 a)] (not built yet: BINDING-FLOW stage 2) [test: to
  be written] Pictures 03, 09.

#### B. What the Library shows about an item

- **S162** Selecting a row in the window should show, on the right: the item's name; one line of facts (its origin
  **Built-in**, **Mine** or **Imported**; **Simple** or **Advanced**; what it fits; for a flow "a flow of n boxes with n open
  ends"; "read-only" for a built-in); then four sections, **What it does**, **Where to use it**, **How it flows** and
  **Settings you'll want to change**; then the buttons of S164. A section with no text should be left out; **How it flows**
  should always be there for a flow. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 11.

- **S163** **How it flows** should draw the flow's boxes and connections in the Binding Flow Editor's look, for looking only:
  nothing in it can be moved, selected or connected. Every open end should be drawn as a hollow circle with the words "open
  end" and a number badge, and a box with a note should have a number badge. The badges should be explained in a numbered
  list beside the chart ("1 your control connects here", "2 presses the key (change it)", "3 waits, then goes round again
  while held"). A loop through a Wait box should be drawn as the editor draws it. [new 2026-12-23, user: the BINDING-FLOW
  design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 11.
  Touches: 16 S67 and S68.

- **S164** The buttons under the details should be **Use in Flow Editor**, **Duplicate to Mine** and **Export Flow...** for a
  flow, and **Use in Flow Editor** only for a Plain action. A button that can't be used should be greyed with its reason (13
  S121); **Use in Flow Editor** while the profile is running should say "The profile is running." [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 82 a)] (not built yet: BINDING-FLOW stage 2) [test: to
  be written] Picture 11 draws the third button as "Export..."; the program says **Export Flow...** everywhere.

- **S165** Each built-in flow should come with its own written explanation in the program's words: **What it does**, **Where
  to use it**, **How it flows** (the numbered notes of S163: what to connect, what to change, what loops) and **Settings
  you'll want to change**. For a flow of the user's own (Mine or Imported) the description given when it was saved should
  show under **What it does** and the other text sections should be left out; the chart should still show its open ends,
  numbered. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 43 a)] (not built
  yet: BINDING-FLOW stage 2) [test: to be written]

- **S166** A Plain action's details should show its name, its heading, what it does in one line, the inputs it fits (button,
  axis, hat) and its connection points, and no **How it flows** chart, only the box with its points. [new 2026-12-23, user:
  the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 12 a)] (not built yet: BINDING-FLOW stage 2)
  [test: to be written]

- **S167** **Fits** should be worked out, not typed in per item. A Plain action should fit the inputs it accepts. A flow
  should fit an input when every box its open ends lead into accepts it: a flow of boxes that take only an axis fits an
  axis, and one that takes both a button and an axis fits either. A flow with no open end should fit any control. [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1 for
  Plain actions, stage 2 for flows) [test: to be written] Touches: the accepted inputs of 16 S47.

- **S168** **Simple** and **Advanced** should be a tag on each flow, set by the writer of a built-in and chosen by the user
  when saving their own. They should only filter the list and change nothing else. (The Sensitivity window's **Basic /
  Advanced**, 05 S155, is a different switch.) [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW
  (E.2; question 49 a)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

#### C. Built-in, Mine and Imported

- **S169** **Built-in** flows should ship with the program, read-only: they can't be renamed, edited, deleted or moved, and
  they have no file in the Action Library folder. **Duplicate to Mine** should make an editable copy. [new 2026-12-23, user:
  the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S170** **Mine** and **Imported** items should be kept as one `.gflow` file each in the **Action Library folder**. The
  folder is named "Action Library", sits beside the Device Library's folder (by default `<data folder>\action library` beside
  `device library`) and moves with it when the Device Library's folder is moved; it has no setting of its own. The window
  should read the folder again whenever it gets focus, so a file put there by hand shows. An item is in Mine when the user
  saved or duplicated it and in Imported when it came in through Import Flow...; the same item is never in both. [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 45 a)] (not built yet:
  BINDING-FLOW stage 2) [test: to be written] Touches: 10 file table (the Library's folders).

- **S171** An item of Mine or Imported should have a menu (right-click on its row in the window and in the docked panel, or
  the Menu key or Shift+F10 on the selected row) holding **Use in Flow Editor**, **Duplicate to Mine**, **Rename...**, **Edit
  Description...**, **Export Flow...**, **Show in Folder** and **Delete...**. A built-in's menu should hold **Use in Flow
  Editor**, **Duplicate to Mine** and **Export Flow...**; a Plain action's menu **Use in Flow Editor** only. [new 2026-12-23,
  user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be
  written]

- **S172** **Rename...** should take one line of up to 40 characters (as a configuration's name, 10 S73) and **Edit
  Description...** any length. Both should work on Imported items as on Mine. (detail decided by the lead, 2026-12-23) [new 2026-12-23, user: the BINDING-FLOW design
  and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S173** **Duplicate to Mine** should add a copy to Mine named "<name> (copy)" ("<name> (copy 2)" and so on when that is
  taken), with the same description, Level and boxes, and select it. It should work on a built-in, an imported item and one
  of Mine; a Plain action can't be duplicated. (detail decided by the lead, 2026-12-23) [new 2026-12-23, user: the BINDING-FLOW design and its answers,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S174** **Delete...** should ask first, naming the item, in the program's shared question (01 S140): "This can't be
  undone." and should then remove the item's file. Nothing the Library does should be written to Tools › History; **Export
  Flow...** is the way to keep a copy. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2;
  question 47 a)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S175** The Library's own files should not be locked while the profile is running: browsing, Find, Duplicate to Mine,
  Rename, Edit Description, Delete, Export Flow, Import Flow and Save as Flow should all work, because they change no saved
  profile (as the Device Library, 04 S49). Only putting an item into the profile is locked (S199). [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]
  Touches: 04 S49.

- **S176** An item's file that can't be read (damaged, not a flow file, or from a newer version of the program) should be
  left out of the list with one line in the log and kept on disk, as an unreadable `library.json` row is (10 S57); the
  window should say nothing more. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not
  built yet: BINDING-FLOW stage 2) [test: to be written]

#### D. Making, importing and exporting flows

- **S177** **Save as Flow...** should be on the chart's right-click menu when boxes are selected, in the editor's File menu
  with the same rule (S58), and in the docked panel's heading menu for Mine. It should be disabled with the reason
  "Select boxes first." when nothing but controls and the drawn Mode, Claim and Pause gates is selected, because those are
  never part of a flow. It should work while the profile is running. [new 2026-12-23, user: the BINDING-FLOW design and its
  answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Pictures 10.

- **S178** **Save as Flow...** should open a box titled **Save as Flow** with **Name** (one line up to 40 characters,
  required), **Description** (any length; it becomes the flow's **What it does**), **Level** (**Simple** or **Advanced**,
  **Advanced** at first) and the line "Saved to Action Library > Mine (export it from there to share it)", then the note box of
  S181, **Cancel** and **Save**. **Save** should add the flow to Mine at once, in the docked panel too, and select it. (detail decided by the lead, 2026-12-23) [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test:
  to be written] Picture 10.

- **S179** **Save as Flow** should change nothing in the profile: no Undo step, no History entry, and the profile should not
  be marked as changed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet:
  BINDING-FLOW stage 2) [test: to be written]

- **S180** A flow should hold the selected boxes with their settings and, where they were moved, their places; the
  connections between selected boxes with their numbers (16 S20); and one **open end** for every
  connection that came into a selected box from outside the selection (from a control, a drawn gate or an unselected box).
  Two outside connections into one box should give two open ends. The open ends should be numbered 1, 2, ... from the left
  of the chart to the right, and from the top down for ones level with each other. [new 2026-12-23, user: the BINDING-FLOW
  design and its answers, D-BINDING-FLOW (E.2; question 46 a)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S181** A connection that leaves the selection to a box that isn't selected should not be kept in the flow. The note box in
  Save as Flow should say so: "n open end(s): where the connection into <box> came from (<where>). Whoever inserts the flow
  connects their own control there. Nothing in the profile changes." and, when there are any, "n connection(s) to boxes you
  didn't select aren't kept." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 46
  a)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 10 draws the first sentence.

- **S182** A flow should never hold a link to a program or a profile. A Run Command or Load Profile box in a flow should keep
  only the path as written, and when the flow is inserted that box should show the path with **Link...** and "Not linked"
  until the user links it, as a device file's do (08 S137, 05 S184), whoever made the flow. [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 50 a)] (not built yet: BINDING-FLOW stage 2) [test: to
  be written]

- **S183** Saving a flow with the name of one already in Mine should ask "A flow called <name> is already in Mine." with
  **Replace**, **Keep Both** and **Cancel**. **Keep Both** should save the new one as "<name> (2)"; **Replace** should put the
  new flow in the old one's place (its place in Mine's order stays) and say "This can't be undone." (01 S140). Names are not
  unique across groups: a built-in and an imported flow may share a name. (detail decided by the lead, 2026-12-23) [new 2026-12-23, user: the BINDING-FLOW design and
  its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S184** **Export Flow...** should write one flow to a file the user names, `<name>.gflow`, in the Windows Save box starting
  in the last folder used. The file should hold what S180-S182 say (name, description, Level, boxes, settings, places,
  connections, open ends), the program's version and the flow format's version, and nothing of the profile it came from (no
  controls, no device names, no mode names except those a Condition tests, no vJoy numbers except those the boxes name). It
  should work on a built-in too. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question
  82 a)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S185** **Import Flow...** (the button at the top right of the Action Library window and the panel's menu) should open the Windows Open
  box for `.gflow` files, read each chosen file and add one item per file to **Imported**, selecting it. It should only
  store: no profile changes, no Before box (that comes at insertion, S194), and it should work while the profile is running.
  [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage
  2) [test: to be written]

- **S186** A `.gflow` file that can't be imported (not a flow file, damaged, a newer format than this program reads, or one
  naming an action this program doesn't have) should add nothing and say why in one message naming the file: "<file> can't be
  imported: <reason>." With several files, the readable ones should be added and each unreadable one named. A name already used
  in Imported or Mine should take the next free "(2)", "(3)" and not be asked about. (detail decided by the lead, 2026-12-23) [new 2026-12-23, user: the BINDING-FLOW
  design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

- **S187** Dropping `.gflow` files from File Explorer onto the Action Library window or its docked panel should import them as
  S185 and S186 say. A dropped file of any other kind (`.gmap`, `.zip` and so on) should not be read and should say "Only .gflow
  files can be added here." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 2) [test: to be written] Touches: 10 S39 (the same rule for a dropped `.zip`).

- **S188** A flow should not stay linked to its source. Inserting copies the boxes in; a later change to the library item, or
  its deletion, should never reach a profile, and an edit in the profile should never reach the library item. To change a
  flow, the user inserts it, edits the boxes and uses Save as Flow... (S183). [new 2026-12-23, user: the BINDING-FLOW design
  and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]

#### E. Putting a flow or an action into the profile

- **S189** **Use in Flow Editor** (the button of S164, the menu item of S171, Enter on a row in the panel, or a double-click on
  a row in the window) should open the Binding Flow Editor if it is closed, or raise it, and insert the item there. The item
  should be connected to the control the editor is showing when it shows one control, and placed in the current mode's lane
  with its open ends left open when it shows everything. It should do what dropping the row onto that control's box does
  (S203). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; P38; question 52 a)] (not built
  yet: BINDING-FLOW stage 1 for Enter on a Plain action in the panel; stage 2 for the window) [test: to be written]

- **S190** An item that doesn't fit the control (S167) should be refused: nothing changes and the status bar says "<name>
  doesn't fit <control>: it takes <a button / an axis / a hat>." [new 2026-12-23, user: the BINDING-FLOW design and its
  answers, D-BINDING-FLOW (E.2; question 22 a)] (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for flows)
  [test: to be written]

- **S191** Inserting a flow should add copies of its boxes with new ids to the profile, in the lane of the mode where it is
  dropped. The boxes should keep the places they have in the flow relative to each other, so the flow lands in the shape it
  was saved in with its top left where it was dropped; boxes with no saved place should be laid out as 16 S99 says. The connections between them should come with their numbers. Inserting the same flow twice should give two
  sets of boxes, each with its own memory. Inserting should replace nothing and remove nothing. [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) [test: to be written]
  Touches: 06 (one box, one memory), 08 (places are not recorded in History: its one text is 08 S15).

- **S192** Dropped onto a control's box, or inserted with **Use in Flow Editor** while one control is shown, the flow's open
  end number 1 should get a connection from that control's first binding (n = 1, made when there is none), numbered after that binding's other connections; any other open end
  should stay open. Dropped onto empty chart, or onto an open end of another flow, nothing should be connected. [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 35 a)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 2 a)] (not built yet:
  BINDING-FLOW stage 2) [test: to be written]

- **S193** An open end that nobody connects should stay on the chart, be saved in the profile like any other box's
  connections, show the editor's "nothing reaches this box" hint (16 S265, which comes with stage 3) and never stop the profile from being
  saved or run. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 18 a)] (not
  built yet: BINDING-FLOW stage 2) [test: to be written]

- **S194** Inserting a flow should open the box **Before you insert "<name>"** only when the flow needs a choice from the
  user: an output it sends to a vJoy device this PC doesn't have; a mode it tests that the profile doesn't have; an output
  that another action of the profile already sends to (the same vJoy button, axis or hat); or a Logical Device input, OSC input
  or OSC target it names that the profile doesn't have (S197). Otherwise the drop should simply
  happen, with no box, and one Undo should take it back (S198). A Plain action is placed with its default settings and should
  never open the box. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 51)] (not
  built yet: BINDING-FLOW stage 2) [test: to be written] Picture 09 shows the box with all its parts. Touches: 10 S69,
  08 S64.

- **S195** The box should say, for an output this PC doesn't have, "vJoy 4 isn't on this PC, and 1 action sends to it." with
  **Send them to** (this PC's vJoys, those the profile doesn't use first; the last choice, the original vJoy shown "(not on
  this PC)", leaves the actions as they are, and they show red until fixed and are counted by Health). For an output already
  in use it should say "Other actions of this profile use vJoy 1 too, so two inputs may press the same button." and offer the
  same **Send them to** choice, with the vJoy the flow names chosen at first when this PC has it. [new 2026-12-23, user: the
  BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 51)] (not built yet: BINDING-FLOW stage 2) [test: to be
  written] Picture 09.

- **S196** For a mode the flow tests that the profile doesn't have, the box should say "It tests the mode Landing, which this
  profile doesn't have." with a checkbox **Create the mode that is missing here**, selected at first. A mode that is created
  should be made under Default, and the box should say so. When the checkbox is cleared the test should stay and show red.
  [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; question 53 a)] (not built yet:
  BINDING-FLOW stage 2) [test: to be written] Picture 09.

- **S197** The box should always end with the line "Inserting only adds: copies of the flow's n boxes, connected to
  <control> where you dropped it. Nothing in your profile is replaced. One Undo takes the whole insert back.", and have
  **Cancel**, which changes nothing, and **Insert**. A flow with items shown red can still be used in Preview (16
  S246). A Logical Device input, an OSC input or an OSC target that the flow names and the profile lacks is a case that
  needs a choice, so the box lists it with a **Create** checkbox (08 S149, 09 S200, 10 S69), and **Insert** adds what is selected.
  A key, a network address or a sound should arrive without a question, red where it names something this PC lacks,
  and a program should arrive "Not linked" (S182). [new 2026-12-23, user: the BINDING-FLOW design and its answers,
  D-BINDING-FLOW (E.2; question 51)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 09.

- **S198** One insert should be one named step in the profile's one Undo list: "Insert <name>". Undo should take back every
  box and connection it added and every mode and vJoy choice the Before box made; Redo should put them back. This should hold
  with and without the Before box. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2;
  question 51)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Touches: 16 S88, 10 S41.

- **S199** An insert, and any drop that would insert, should be refused while the profile is running, with no new text (04
  S49): the panel's rows should be greyed and can't be dragged in, the window's **Use in Flow Editor** should be greyed with
  "The profile is running.", and Enter and a double-click should do nothing. [new 2026-12-23, user: the BINDING-FLOW design
  and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1 for the panel's Plain actions, stage 2 for the
  rest) [test: to be written] Touches: 04 S49.

#### F. Drag and drop

- **S200** The Binding Flow Editor should accept the drags of S202 to S207, each with the same effect as the button or menu item that
  does the same thing, and each should show a drop target (a highlight) over a place it can land and the no-drop cursor
  elsewhere. A drop anywhere else should do nothing. [new 2026-12-23, user: the BINDING-FLOW design and its answers,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1 for Plain actions, stage 2 for the rest) [test: to be written]
  Touches: 13 S125.

- **S201** The buttons should stay as a second way and be reachable without a mouse: the list and the panel move with the
  arrow keys, Enter uses the row (S189), the Menu key and Shift+F10 open its menu (as 10 S43), and Delete asks to delete a Mine
  or Imported item (S174). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 2) [test: to be written]

The drags (statements S202 to S207, one each):

- **S202** A library row (from the panel or the window; the drag starts at its drag handle) dropped onto **empty chart**
  should insert the item there (S191) with nothing connected. Between windows the drag is a system drag, as the action rows of
  Device Bindings are today. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 1 for a Plain action, stage 2 for a flow) [test: to be written]

- **S203** A library row dropped onto a **control's box** should insert and connect it in one move (S192), through the Before
  box when it has a choice to ask (S194). A Plain action should be placed and connected the same way, and refused the same way
  when it doesn't fit (S190). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 1 for a Plain action, stage 2 for a flow) [test: to be written]

- **S204** A control dragged from the **Setup tree** onto an **open end** should make the connection; a control that doesn't
  fit the box the open end leads into is refused as S190 says. (The Setup tree onto empty chart does nothing: S63.) [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW
  stage 2) [test: to be written]

- **S205** **Selected boxes** dropped onto **Mine** (the panel's Mine heading or the window's Mine) should open **Save as
  Flow** (S178) with **Name** filled with the first selected box's name; the flow is saved when the user chooses **Save**. (detail decided by the lead, 2026-12-23) [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  [test: to be written]

- **S206** A **`.gflow` file** from File Explorer dropped onto the window or the panel should import it (S187). [new
  2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  [test: to be written]

- **S207** A library row dropped onto a **control's row on a binding page** should open the Binding Flow Editor at that
  control with the item inserted and connected, through the same Before box when it has a choice to ask. [new 2026-12-23,
  user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; J)] (not built yet: BINDING-FLOW stage 2) [test: to be
  written] Touches: 16 S145.

#### G. The starter set

- **S208** The program should ship these nine built-in flows, in this order, with these tags: **Toggle on press** (Simple,
  fits a button), **Short / long press** (Simple, button), **Double tap for a second button** (Simple, button), **Hold to
  repeat a key** (Simple, button), **Mode shift** (Advanced, button), **Cycle through modes** (Advanced, button), **Axis curve
  (gentle centre)** (Simple, axis), **Throttle detents** (Advanced, axis) and **Two-stage trigger** (Advanced, button). The
  design's tenth flow, **Axis with a precision button**, should not ship: the Sensitivity window already makes it (05
  S155-S168). The list may be added to later. [new 2026-12-23, user: the BINDING-FLOW design and its answers,
  D-BINDING-FLOW (L; P34)] (not built yet: BINDING-FLOW stage 2) [test: to be written] Levels and order from picture 11 and
  the design's section 10.

- **S209** Each starter flow should be made only of actions the program already has (and Wait), have one open end for the
  user's control and all four texts of S165, and do what its name and its **What it does** say when it is inserted on a fitting
  control and the profile runs, with its output boxes naming vJoy 1 and a button that **Settings you'll want to change**
  tells the user to change. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 43 a)]
  (not built yet: BINDING-FLOW stage 2) [test: to be written] Picture 11 ("Hold to repeat a key": Map to Keyboard F5, then Wait
  200 ms while held, back to the key).

#### H. Control API

- **S210** Every control of the Library window and of its docked panel, and every drag of S202 to S207, should be a declared action
  (13 S119-S127). The window's key is `actionLibrary`; the panel's actions belong to the Binding Flow Editor's key. Rows are
  named by the name shown (13 S124); a name matching several rows (the same name in Mine and Imported) is `bad_args`, listing
  them. The actions are: select a row; use in the Flow Editor; duplicate; rename; edit description; export (the file as an
  argument); import (the file as an argument); delete (destructive, asks as 13 S123); save as flow (name, description and
  level as arguments, with the selected boxes); insert (the item and, when wanted, the control, the mode and the output
  choices); connect a control to an open end; and switch the panel's Fits filter. An insert that needs a choice opens the same
  Before box a drag would, and a test answers it with the box's own actions as for Copy and Restore. [new 2026-12-23, user:
  the BINDING-FLOW design and its answers, D-BINDING-FLOW (E.2; P17)] (not built yet: BINDING-FLOW stage 1 for the panel's
  Plain actions, Find and Fits; stage 2 for the rest) [test: to be written] Touches: 13 S119-S127, `tests/data/action_ids.txt`.
  The ids are 13 S176 and S179.

### 8.5 Preview and the logic checker

#### Preview: starting and stopping

- **S211** **View › Preview** in the Flow Editor should be a checkable item: selecting it starts Preview and clearing it stops Preview. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 56 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S212** The right end of the Flow Editor's menu bar, which shows **Running** or **Stopped** (16 S57), should also show the word **Preview** after it ("Stopped · Preview"). Clicking the word starts Preview, and the word is shown highlighted while Preview is on. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, K; questions 56 a, 81 a; P45)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S213** While the profile is running, **View › Preview** and the word **Preview** should be greyed with the reason "The profile is running." (the one running note of 04 S49), and the Flow Editor should show its live view instead (16 S107). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 56 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S214** Preview should be on only while the Flow Editor is open: closing the Flow Editor stops Preview. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S215** Stopping Preview (**Stop Preview**, clearing **View › Preview**, closing the Flow Editor, or starting the profile) should let go of every control Preview holds, end every Wait loop and every timer Preview has running, and forget Preview's memory (what each box remembers). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, K)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S216** Starting the profile while Preview is on should stop Preview first, as S215 says, and then start the profile. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 57 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: where it says it is on

- **S217** While Preview is on, a bar across the top of the canvas should read "Preview: nothing is sent to vJoy, keys, sounds or programs." and hold the **Mode** drop-down, **Release all** and **Stop Preview**. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, K)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S218** While Preview is on, the Flow Editor's status bar should show "Preview · Mode <name>" and "Last: <what Preview would have sent last>" (for example "Last: Key F5 (Wait, round 3)"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, K)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: what it runs

- **S219** For the same presses, Preview should give the same sends, in the same order and at the same times, as the Run: the same actions, one memory for each box, and the same Tempo, Double Tap, Smart Toggle, Macro and Wait timing on the real clock (16 S10). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S220** Preview should be built from the open profile the way the Run is built, so it leaves out what the Run leaves out: an unfinished box, and the boxes of a loop that has no Wait box (16 S26; Health names such a loop, 01 S197). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 58 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S221** When the open profile can't be built for Preview at all, the Flow Editor's status bar should say what happened, why and what to do (the form of the writing guide), and Preview should not turn on. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S222** Preview should need neither the controllers nor the output devices: a binding on a controller that isn't plugged in is worked by hand like any other (03 S150), and a Map to vJoy for a vJoy this PC doesn't have still runs in Preview and is listed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S223** Preview should keep its own state apart from the program's: starting, using and stopping Preview should leave the program's current mode, its pause, the input state the Sensitivity window reads (05 S162), the Toggled on states (02 S41a) and what a later Run remembers exactly as they were, and a Run started after Preview should start from nothing, as it does today. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; correction 4)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S224** Preview should start in the mode a Run of the profile would start in (the Startup Mode, 04 S52). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 59 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S225** Preview should start with no control held, nothing remembered, and every Toggled on state off. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: working the logic by hand

- **S226** With Preview on, clicking the control box of a button, a key or a hat direction should press that control, and clicking it again should release it; a "held" line under the box's name says which. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S227** With Preview on, the control box of an axis should show a small slider: moving the slider sets the axis, and the value rides along the lit connections. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S228** Preview should let you set, by hand, the state of any control a Condition tests (Toggled on or Pressed, 05 S161), whether or not that control has a connection to anything. Beside such a Condition the editor should show a line such as "T.16000M · Button 5 (set by hand): held" with a drop-down for the state (held or not held for a button or a key, a value for an axis, a direction for a hat), and the Condition's test should use that state. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S229** With Preview on, double-clicking a control in the Setup tree should press that control in Preview (and release it on the next double-click), in addition to selecting it and filtering the chart to it, so a control the filter hides can still be pressed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; P47)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S230** The **Mode** drop-down in the Preview bar should list the profile's modes and set Preview's own mode. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S231** A Condition's "current mode is ..." test should, in Preview, read Preview's mode and never the program's current mode (16 S42). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 13 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S232** The mode lanes and the paths a mode inherits should follow Preview's mode: the lane for Preview's mode says "active in Preview" and the lane for another mode says "not active" (the words for an inherited lane: 16 S73). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S233** **Release all** should let go of every control Preview holds by hand, and the releases that follow should show in the would-send list. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S234** **Release all** should end a Wait loop set to **Hold** and leave a Wait loop set to **Count** or **Toggle** going until **Stop Preview**, because a release ends only a Hold loop in a Run (16 S33). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 68 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S235** **Change Mode** inside Preview should change Preview's mode only and leave the program's current mode as it was; a Change Mode to a mode the profile lacks is ignored, as in a Run (05 S93). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S236** **Pause** and **Resume** inside Preview should pause and resume Preview only and leave the program's pause as it was; while Preview is paused it should follow the Run's pause rules (06 S36, 16 S39 and S40). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; P6)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S237** A Wait loop should go on in Preview as it does in a Run, for its repeat setting (**Hold**, **Count** or **Toggle**), and a mode change should not end it (16 S36). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S238** A Map to Logical Device in Preview should drive that control's own bindings inside Preview as the Run does, the 8-hop limit included (06 S94, S94a), and should be listed in the would-send list. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 67 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: what it shows

- **S239** Preview should light the path each press takes with the same lights as the live view (16 S107): the lit connections, the box where the path stopped with its reason, the values on lit connections, and the fade 2 seconds after the press. It should read the same reason record as the Path row (06 S196) through Preview's own observers. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, G)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S240** A Wait box that is lit in Preview should show which round it is on, for example "round 3", and a Wait loop should give one reason record for each round (06 S196). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 15 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S241** An axis moved by hand in Preview should light the path at most as often as Trace's axis rate (01 S148) and should always end on its last value (16 S110). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H, G)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S242** Under the canvas, the Flow Editor should show a list headed "WOULD SEND (nothing was sent)" while Preview is on, newest line first. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S243** Each line of the would-send list should show the time to the millisecond, what would have been sent ("vJoy 1 Button 7 = on", "Key F5 press") and where it came from ("Button 2 → Condition (true)", "Wait, round 3"). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S244** The would-send list should cover every output: vJoy, keyboard, mouse, Xbox, Logical Device, Send OSC, Play Sound, Text to Speech, Run Command and Load Profile. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S245** Send OSC, Play Sound, Text to Speech, Run Command and Load Profile should only be listed in Preview, worded as "would ..." (for example "would play ..."), and Load Profile should not load anything. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S246** An output this PC can't send to (a vJoy it doesn't have) should show, in the would-send list and on its box, in red as "would send here · vJoy 4 isn't on this PC". Health stays the owner of a missing output (01 S197), and a Condition on a control that isn't there is set by hand (S228), so it doesn't stop the path. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S247** The would-send panel should end with a line **Not in Preview** that names each script binding (its control and mode) and each box Preview leaves out (S220) with the reason, and the Preview bar should show how many there are (for example "2 script bindings aren't in Preview"). Script bindings should not run in Preview (06 S103). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; questions 58 a, 60 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S248** The would-send list should be cleared when Preview stops and when the Flow Editor closes. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 66 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: nothing leaves the program

- **S249** Nothing Preview does should reach a real output: no vJoy button or axis, key, mouse move, Xbox button, sound, speech, OSC message, program or profile change should leave the program, and no real output should be held or released. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S250** Presses made in Preview should not be counted by the binding counters (06 S197), recorded by Session Record, shown in Trace's Path row (06 S196), counted in the figure `perf.latency` measures (13 S90) or shown in the OSC Monitor (page 09). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; correction 4)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S251** A press made in Preview should not change what OSC Feedback or a Home card shows for an action's state (09 S157, S158), and a macro that plays in Preview should not hold up a later Run's Stop (06 S32). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; correction 4)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: editing while it is on

- **S252** While Preview is on the profile is stopped, so the Flow Editor and the Action Library should stay editable (04 S49 does not apply). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S253** Each edit should rebuild Preview: the held controls are let go, the Wait loops and timers end and the memory is forgotten as S215 says, and Preview stays on with its mode and the states set by hand kept. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H; question 61 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S254** An edit should leave the lines already in the would-send list as they are. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written] (the draft did not say; recorded as a small detail decided in this part)
- **S255** Preview should not change the profile: its held controls, hand-set states, mode and would-send list should not be saved in the profile, should not be in History and should not mark the profile as changed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### Preview: ways in

- **S256** Each Preview gesture should be a declared control-API action (13 S119, S120, S125, S127): `flowEditor.preview.start` and `flowEditor.preview.stop` (**View › Preview**, the word **Preview**, **Stop Preview**), `flowEditor.preview.mode` (argument `mode`), `flowEditor.preview.press` and `flowEditor.preview.release` (arguments `device` and `control`; a click on a control box and a double-click in the Setup tree), `flowEditor.preview.set` (arguments `device`, `control` and `value` or `held`; the hand-set state and the axis slider) and `flowEditor.preview.releaseAll` (**Release all**). Starting Preview while the profile is running is refused with "The profile is running." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### The logic checker: what hints are

- **S257** The Flow Editor should check the open profile's connections and show hints about likely mistakes, and a hint should never stop anything: not editing, saving, starting the profile, or Preview. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S258** The checker should work out its hints when the connections change (an edit, an Undo, a Redo, a profile opened) and not on every press, so presses made in a Run or in Preview never change a hint. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S259** Hints should not be saved in the profile and should not be in History, with one exception: an ignored hint (S269) is kept in the profile. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P42)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S260** A hint should show as an amber **!** mark on the box it is about, with the hint's sentence as a note when you hold the pointer over the mark; selecting the mark's box should keep the note on screen. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### The logic checker: the five hints

- **S261** Hint 1, **a Condition with nothing on false**: the Condition's box should get a mark with the note "When the test is false nothing happens: nothing is connected to false." The Condition's test and its true side may be anything. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S262** Hint 2, **a timing box fed by two controls**: a Tempo, a Double Tap or a Macro that repeats while held, with connections from two or more different controls, should get a mark with the note "Two controls feed this <box name>: their presses mix (they share one memory). Fine if you meant it." A Smart Toggle fed by two controls gets no hint, because a shared toggle is a normal use. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; question 62 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S263** Hint 3, **two controls setting one output**: when two different controls in the same mode, inheritance counted, set the same vJoy button, axis or hat, Logical Device control or Xbox button or axis, the output box of the control the mode runs second should get a mark with a note that names the other control and where it comes from, for example "In Combat, vJoy 1 Button 5 is also set by Button 3 (inherited from Default): two controls may fight over it." Keys, mouse buttons and OSC messages are not counted. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; questions 42 a, 63 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S264** Hint 3 and Health's **Used twice** (01 S161, S197) should be the same finding, so the editor and the Health window never disagree about which bindings use one output twice. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; question 42 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S265** Hint 4, **a box nothing reaches**: a box with no connection leading to it from any control, directly or through other boxes, should get a mark with the note "Nothing reaches this box: no connection comes in." [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S266** The mark for a box nothing reaches should appear only after the box has stayed unreached for a short pause after the last edit, so a box just dropped on the chart does not show a mark while it is being connected. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P43)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S267** Hint 5, **one press reaching a box twice**: when two or more connections from one control, through different paths in the same mode, reach the same box that keeps a memory or sends an output, the box should get a mark with the note "One press reaches this box by two paths, so it runs twice. Fine if you meant it." A box that keeps no memory and sends nothing gets no hint. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; question 2 a; P9)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S268** The checker should add no hint for a binding whose output isn't found, a binding with no actions or a control that isn't plugged in; Health keeps those three checks (01 S197) and the checker repeats only Used twice (S264). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; question 42 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

#### The logic checker: ignoring, counting and going through hints

- **S269** A hint's mark should have a menu (right-click) with **Ignore This Hint**. An ignored hint should lose its mark and stop counting in the status bar, and it should be kept in the profile on that box and that kind of hint, as a saved change that makes no History entry and marks the profile as changed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P42)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S270** **View › Show Ignored Hints** should be a checkable item that shows the marks of ignored hints again, greyed; with it selected, the mark's menu should offer **Stop Ignoring This Hint** in place of **Ignore This Hint**. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P42)] (not built yet: BINDING-FLOW stage 3) [test: to be written] (the way back is this part's detail: an ignore with no way to undo it would be a trap)
- **S271** The Flow Editor's status bar should show "Hints: <n> (click to go through them)", counting the hints of the whole open profile that are not ignored, and nothing at all when there are none. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; questions 64 a, 65 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S272** Holding the pointer over "Hints: <n>" should show the tooltip "Next hint". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; P48)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S273** Each click on "Hints: <n>" should select the next hint's box, bring it into view and show its note, in the order of the chart (mode lanes top to bottom, controls, then left to right), and the click after the last hint should start again at the first. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S274** A click that goes to a hint whose box the filter hides should widen the filter to show it, as a view change only that is not an Undo step. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper; question 65 a)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S275** Hints should be the same with Preview on: Preview's presses do not change them, and a hint's mark shows beside the lit path. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper, H)] (not built yet: BINDING-FLOW stage 3) [test: to be written]
- **S276** Each hint gesture should be a declared control-API action (13 S119, S120): `flowEditor.hints.next` and `flowEditor.hints.previous` (a click on "Hints: <n>"), `flowEditor.hints.list` (reads the hints as data, as `health.list` does), `flowEditor.hints.ignore` (argument `hint`; **Ignore This Hint** and **Stop Ignoring This Hint**) and `flowEditor.hints.showIgnored` (**View › Show Ignored Hints**). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (helper)] (not built yet: BINDING-FLOW stage 3) [test: to be written]

### 8.6 The one-time converter

#### The window and when it comes

- **S277** It should open a window titled **Update your files for the Binding Flow Editor** at a start of the program, before the last profile is opened (01 S9) and before any profile can run, when the data folder, or a folder the program's settings name (Profiles, the Device Library, recovery copies, the modules folder with OSC's file), wherever it points, holds at least one file in the old layout. It should list them under headings, each with its count: **Profiles (n)**, **Device Library configurations (n)** (each shown as device name · configuration name, an autosaved one marked "autosaved"), **Recovery copies (n)** (04 S94) and **OSC (1)** (S313). A heading with no files should be left out, and with no old-layout file the window should not open. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 71)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 7 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 01 S9, 04 S94, 10 S72-S74, picture 12.

- **S278** It should say in two sentences at the top of the window that bindings are now saved as connections, that these files use the old layout and have to be converted before they can be opened, and that nothing changes until the person chooses **Save Zip and Convert**. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; P49)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 12.

- **S279** It should find an old-layout file by its shape and not by a format number, so that profiles of version 14, 15 and 16, Device Library configurations, Device Packs, recovery copies and OSC's module file in the old layout are all found. A file already in the new layout should never be listed or converted. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; design section 12 corrections 2 and 3)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 04 S25, 08 S55 (a `.gmap` carries the program's own pack number, not the profile's), 10 S60.

- **S280** It should come back at every start while any file is left that is still in the old layout, or was moved out of its place and not yet converted (S289, S291), and it should not list the files in the **Old layout (before Binding Flow)** folder that were converted. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 12; design section 7.

- **S281** When the program is started minimized to the tray or by Windows start-up, it should not open the window; the tray tooltip should say "Your files need updating.", and the window should open when the person opens the main window. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 70)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S282** **Not Now**, or closing the window, at a start should leave every file as it is and start the program with a new empty profile, without the Forget It / Keep question of 01 S9. The old profile should stay the last profile used, and the window should come back at the next start (S280). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 69)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 01 S7-S9.

#### Step 1: the zip

- **S283** The window should show, under "Save the original files as a zip, in case you want to go back to an older version:", a path box with the suggested name `Gremlin Platforms old layout <date>.zip` in the person's Documents folder and a **Choose…** button that opens a normal Save dialog; the person may type or choose any other place. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 12. A test copy suggests its own home's Documents folder and refuses a zip outside the test home (13 S137). [changed 2026-12-24, user: "then approved as recommended" (the test-copy zip question, 04:14)]

- **S284** **Save Zip and Convert** should be greyed out while the path box is empty or the place can't be written to, and one short line should say which. Nothing is moved or converted until it is chosen. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 12, legend 2.

- **S285** **Save Zip and Convert** should also be greyed out, with a line saying why, when the chosen zip is inside the **Old layout (before Binding Flow)** folder, because **Delete Old Files…** would remove the zip with the files. A zip anywhere else in the data folder is allowed. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; P52)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S286** It should put every original into the zip, each with its place under the data folder, so that unzipping the zip over the data folder puts the old files back exactly as they were. A file in a folder set outside the data folder goes in under its folder's name (`Profiles/…`, `Device Library/…`), as S303 says. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 7 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Notes L (user, ~14:55: "in case they want to go back to an older version").

- **S287** Before it converts anything, it should read the zip back and check that every original is in it with the right size. If the zip is damaged or short, the window should say so, and nothing should be moved or converted. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; P51)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S288** If the zip can't be written (no space, no access), the window should say so, change nothing, and leave the buttons as they were. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Design section 7 (a failure never leaves a half state).

- **S289** Once the zip has been read back, it should move the originals into one folder called **Old layout (before Binding Flow)** in the data folder, and write each converted file under its old name in its old place. A file in a folder set outside the data folder, and a last profile anywhere else, follows S303 instead: converted in its own place, with no Old layout folder and no clean-up. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 76)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 7 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13. Touches 08 S45 (a whole profile is written as a copy, never over another file: the old file has been moved away first).

#### Step 2: convert and check

- **S290** It should convert the files one after the other: lists become numbered connections, and each file is written in the new layout (profile format version 17, 16 S3). The boxes are written in the order the old file held them (its library, then its wires), each copy right after the box it was copied from, so two conversions of one file differ in nothing. A connection's id, and a copy's, is made from the link itself (the box ids it joins, the point and the position), so the same link gives the same id even in files converted apart, and the same old file always gives the same ids. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; D-B2, D-1 b); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; A)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 04 S25 (changed below).

- **S291** A crash or a power cut during the conversion should never leave a file half written or lost: each file is either whole in the new layout or its original is still in the Old layout folder, and the next start lists it again (S280) and goes on. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S292** It should check each converted file by reading it again and comparing it with the original: the same controls, the same actions (the same kinds with the same settings) and the same outputs. A file counts as converted only when the check passes. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 12, legend 3.

- **S293** Opening a converted profile should not mark it changed, and a conversion should add no History entry; History keeps what it has. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 04 S25, 08 S1.

- **S294** The window should show progress while it converts (the file being done and "n of m") and should not accept **Not Now**, closing or a second click until it is done. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### Step 3: the report

- **S295** When every file passed the check, the window should show **All n files were converted and checked.** in green, then "The originals are saved in <zip path> (<size>).", and a **Show Zip File** button that shows the zip in File Explorer. Each file should be listed with a green check mark and "same controls, actions and outputs". [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 83)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13.

- **S296** When a file fails (it can't be read, or its check doesn't pass), the program should leave that file in the old layout in its old place, list it with the reason in plain words, and say how many were converted ("7 of 9 files were converted and checked."). The failed file's original is also in the zip. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13, legend 1; design section 7.

- **S297** Where the converter kept a behaviour by hand, the line for that file should say so in amber after "same controls, actions and outputs", for example "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)", counting the copies made. A file with no such case should show no extra words. The report should also list every element it drops because the new layout has no place for it (for example an unknown element at the top of a file, such as the `<name>` of a recovery-copy fixture, dropped with a line in the report), by file. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; job 55 note 1); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13, legend 2; S307-S310.

#### Step 4: Delete Old Files or Keep Them

- **S298** After the report, the window should ask "The old files are no longer needed by this version. Delete them to clean up?", with the small line "They are in the zip above. Keeping them does no harm: this version never reads them again.", a box naming the folder **Old layout (before Binding Flow)\** with "n files · size · in your Gremlin Platforms data folder", a red **Delete Old Files…** button and the main button **Keep Them**. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13, part 3.

- **S299** **Delete Old Files…** should ask once more: "Delete the old files? n files (size) in Old layout (before Binding Flow) go to the Recycle Bin. They also stay in the zip at <zip path>." with **Delete** and **Cancel**. **Delete** should send that folder, and nothing else, to the Recycle Bin and close the window; **Cancel** should leave the window as it was. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 75; P53)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 08 S12b (a clean-up question names exactly what goes), 01 S250 (clean-ups go to the Recycle Bin).

- **S300** **Keep Them** should close the window and leave the folder where it is. It is the main button. The program never reads anything in that folder again, and the zip is untouched. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Picture 13.

- **S301** When a file failed (S296), the clean-up question should still be offered, for the files that were converted and checked; **Delete Old Files…** should remove only their originals and leave the failed file's original where it is, and the window should say so. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 72)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### Old-layout files that turn up later

- **S302** A History entry in the old layout should be kept as it was saved on disk, and shown in Before / After and compared with other entries as if it had been saved in the new layout. Restoring an old whole profile should write a copy in the new layout, and restoring an old input should put the input back in the new layout. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 77)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 08 S5, S30, S38, S39, S45, S45a. Page 08's statements named here do not say how an old entry is converted; this is the only statement that says an old entry is converted.

- **S303** When a person opens a file in the old layout from outside the data folder (a Device Pack on the desktop, a profile on another drive, a configuration someone sent) through a window (File › Load Profile…, Import Device…, Make Active, Restore), the program should open the same window with that one file listed, ask for the zip, read it back, convert the file in its own place and check it. Its original goes into the zip only: no Old layout folder is made, and no clean-up question follows. A file that the start scan (S277) finds in a folder the settings name outside the data folder, and a last profile anywhere else, goes the same way, its original in the zip under its folder's name (`Profiles/…`, `Device Library/…`). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 71)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 7 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 08 S64, S137, 10 S76, 01 File › Load Profile. Needs the profile stopped (04 S49).

- **S304** **Not Now** or closing the window for a file opened later should open nothing and change nothing, and the program should say once, where the person was working, "This file uses the old layout. Update it to open it.", with an **Update Files…** button that opens the window again. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 73)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S305** A profile the program opens on its own (auto-load for a game or program, the Load Profile action, the command line, the control API) should never open the window. It should give the unreadable-file error, which says "This file uses the old layout. Update it to open it.", once per profile and program for auto-load and every time for a start by the person (04 S38); with `--profile` the program should then start with a new empty profile and put one line in the log. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 74)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 04 S38, 13 (control API load).

- **S306** A recovery copy in the old layout that the program would offer after a crash (04 S94) should be converted with the other files at the start; one found later outside the data folder should be handled as in S303. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

#### Shared actions with memory: one box per place

- **S307** When an old file holds one action used in several places (04 S71) and that action keeps a memory of its own, the converter should make one box for each place, each with the action's settings, so each place behaves as it did before. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; A.2)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Design section 3 (the run built a fresh object per use) and section 7. Touches: 04 S71, 05.

- **S308** When that shared action holds other actions that keep a memory (a Chain step that is a Tempo, say), the copy made for each place should carry its own copies of those too, so no memory is shared between places that did not share it before. An action with no memory below it is not copied. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 78)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S309** When an old file holds one shared action that keeps no memory (a Map to vJoy, a key), the converter should make one box with several connections coming in, because both places wrote the same output control, so the held flag and the loop describe that control and every press gives the same output. For a Map to vJoy and a Map to Logical Device, each input into the shared box holds as its own source (06 S191, S193); a shared key box counts no holds. [changed 2026-12-23, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; D-A2); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; A.2)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 15 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Design C11.

- **S310** The converter should turn each Reference in an old file into a connection: into the shared box when that action keeps no memory (S309), or into a box copied for that place when it keeps one (S307, S308). The Reference action should no longer exist in the new layout. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 8 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 05 S17, S60.

#### OSC

- **S311** When the converter splits a shared Tempo or Smart Toggle into one box per place, an OSC Feedback row that named it should cover all the copies and be on when any copy is on, as it is today. The OSC Feedback editor shows such a row with the first copy's box name and "(+n copies)"; choosing another action replaces the list with that one action, and a clean keeps the list. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 79, correction 10)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 11 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 09 S157, S158 (changed below).

- **S312** The converter should write every copy's id into the Feedback row, so a copy the person makes later is not covered (the row is shown as S311 says). [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 79)] [changed 2026-12-23, user: 'all are approved as recommended' (Stage 1 contract question 11 a)] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S313** The window should list **OSC (1)** when a Feedback row has to change; OSC's module file is then zipped, moved and converted with the others, and the other OSC settings in it stay as they were. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L; question 79)] (not built yet: BINDING-FLOW stage 1) [test: to be written] Touches: 09 S48, 08 S72a, S72b.

#### What the converter must not do

- **S314** It should not change what a binding does in any way other than those S297 reports: the same controls, actions and outputs, and the same result for every press. [new 2026-12-23, user: the BINDING-FLOW design and its answers, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1) [test: to be written] The user chose "behaviour kept exactly" (notes L.1). A value changer (a Response Curve, Axis Sensitivity or Merge Axis) inside a Condition, with actions after the Condition, is converted to connections, not refused: the actions after the Condition are connected from the end of each branch, and from the Condition directly where a branch changes nothing, so the Axis Sensitivity window's own Normal / Precision layout converts; the converter keeps its check that the result matches the old one, and a case it can't prove the same is still refused with the reason (S296). [changed 2026-12-24, user: "approved as recommended" (06:05; the dry run on a copy of the user's data found their profile refused)]

#### What the converter keeps, drops and reports (Stage 1 answers)

- **S315** It should drop a binding's top action label when it is exactly the old program's default "Root", and keep any other label as the binding's Note, so a converted binding shows no Note that nobody typed. [new 2026-12-23, user: "all approved as recommended" (Stage 1 question 1), D-BINDING-FLOW-STAGE1-ANSWERS2] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S316** It should keep each library action that no binding used as a box nothing reaches, drawn where it was placed, and list it in the report. The "Nothing reaches this box" hint (S265) arrives with stage 3; until then the box is drawn without it. Such a box never runs: the engine builds only what a binding reaches. [new 2026-12-23, user: "all approved as recommended" (Stage 1 question 2), D-BINDING-FLOW-STAGE1-ANSWERS2] (not built yet: BINDING-FLOW stage 1) [test: to be written]

- **S317** It should list each input that has no binding that reaches anything in the report as "not carried over": by its name or OSC id, and one with neither by its control and mode (for example "Button 3 in mode Default wasn't carried over, because none of its actions led anywhere.") [changed 2026-12-24, user: "approved as recommded" (07:12; the plainer line; was: "Input not kept (its bindings reach nothing): button 3 in mode Default")], because the file writer writes no input without a binding (04 S68) and normal saves do not change; the original is in the zip and the Old layout folder. [new 2026-12-23, user: "all approved as recommended" (Stage 1 question 4), D-BINDING-FLOW-STAGE1-ANSWERS2] (not built yet: BINDING-FLOW stage 1) [test: to be written] [changed 2026-12-24, user: "all approved as recommended" (05:37): list every dropped input, a nameless one by its control] (was: It should list each input that has a name or an OSC id but no binding that reaches anything, by name in the report as "not carried over", ...)

## 9. Questions for the user

None open. The 84 questions raised by the drafts and the 64 proposals were all answered on 2026-12-23; the answers are in section 12 (the user's words quoted there). Anything the answers settled sits in a section 8 statement or in a gap in section 10.

## 10. Known gaps

All open at the start (nothing is built). Stage in brackets. Each is one open risk from the code map (finding numbers are the code map's), with the answer that settled how it is to be handled where there is one.

- **BF-G1** [1] The 10 container forms (Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle, Hat Buttons) place the tree editor's own components for their child lists (`ActionNode`, `ActionDragDropArea`) and call the child-list functions behind them (`ui/action_editor_group_b_bridge.rs` `remove_action` and others). They lose those sections when the tree editor goes; their branches become the box's connection points (the number of points comes from each form's own setting, answer 9). Counted in Stage 1 (finding 1; design correction 11).
- **BF-G2** [1] The old lists have about 90 program readers (29 actions, 30 core, 8 app, 23 ui), about 150 test text files and 29 binary `.gmap` / `.zip` packs, not the 54 / 49 / 97 first counted. The batch switches every one together with no bridge; Stage 1 is about 45-55 agents (finding 2; correction 1).
- **BF-G3** [1] "One Undo list for bindings" (R10) is the person's own edits in the editor and the pages, 50 steps, cleared when another profile opens, with the pages' group, order and name steps and the OSC page's address and settings steps joined in time order. Three other lists stay: the control API's journal (`app/api_journal.rs`, `undo {scope: api}`, 13 S70), the plugin Applier's Undo, and Search's and Manage Modes'. 05 S127, 06 S83 and 09 S131 change with the list, and 04 S49's line is worded so Undo works while running only when the newest step is a move (finding 3; correction 9; answers 19, 20).
- **BF-G4** [1] The converter reads versions 14, 15 and 16 (`READABLE_VERSIONS`), not only 16. Map page 04 said "version 15 ... reads 14 and 15"; it is corrected (finding 4; correction 2).
- **BF-G5** [1] Device Packs and Library configurations carry no profile format version (`device_zip/wires.rs` 271-277; a pack label carries the pack number, `GMAP_VERSION`, 2, not the profile's version, `device_pack/read.rs` 290-295). The converter finds the old layout by the list tags; the `.gmap` number goes to 3 (finding 5; correction 3; answer 55).
- **BF-G6** [1] One program-wide observer registry (`OBSERVERS`, `observe.rs` 53-58); every `Wiring` reports to it. While Preview runs, the binding counters (`binding_stats.rs` 152, 06 S197) and Session Record's input tap (`session_record.rs` 153, 278) would hear Preview's presses. Each wiring needs its own registry, the program's as the default (finding 6; correction 4; first slice 2).
- **BF-G7** [1] A path observer is given every axis event: `path_begin` builds a record for every event once any observer wants one (`dispatch.rs` 354); the rate check is only for the Path row's line (`path_row_due`, 361-382). The live layer needs its own axis-rate limit, sending the final value after the window, and a test (finding 7; correction 5; answer 28).
- **BF-G8** [1] A box's place on the action element would change the draft fingerprint (`library_ops.rs` 444-455, `binding_fingerprint`), so moving a box while a settings editor is open would make OK fail with "This input was changed while its action editor was open." The settings dialog is not modal (answer 21), so the place lives outside the fingerprinted text, or the fingerprint skips places (finding 8; correction 6; first slice 5).
- **BF-G9** [1] `qml/action_kinds.js` is more than the list of kinds: lines 33-255 hold the editors' declared control-API actions (`attach(item, type, specs, key)`, imported by 28 QML files). A form opened in the Binding Flow Editor must name that window's key, or the control API looks for it in the main window (finding 9; correction 7).
- **BF-G10** [1] The registry replaces seven partial lists, not three (section 2). The guard test covers all seven and the added facts (keeps a memory, is a timing box, what it does); `actions/validity.rs` (1399 lines) cannot take the Wait box's and the mode test's rules (finding 10; correction 8; answer 12).
- **BF-G11** [1] Splitting a shared Tempo or Smart Toggle into one box per place changes OSC Feedback: today "on if any of them is on" works across every instance registered under one action id (`action_state::read`, 09 S157, S158), and Feedback rows name an action id (`app/osc_feedback.rs` 149, 370-372; the rows live in OSC's module file). Decided (correction 10; answer 79): the converter writes every copy's id into the row, and the window lists **OSC (1)** and zips its file. The pack's action-state rows follow a box that gets a new id on a Device Pack import (not on a flow insert: a flow carries no OSC rows).
- **BF-G12** [1] 36 control-API action ids go (25 of the tree editor, `editor.bindingAction`, 2 of the Reference form and 8 of the pick lists; 16 S150) (the 25: `bindings.action.delete/open`, `keyboard.action.*`, `logical.action.*`, `osc.action.*`, the four `*.row.addAction`, `editor.binding.move/remove`, `editor.node.*` (6), `editor.pane.*` (4), `editor.selector.add.action`; `action_ids.txt` says an id is removed only by a spec change, which this page is). `bindings.move {id, to}` orders a control's bindings only; `parent` and `selector` go (`bad_args` names the known ones), and the MCP tool `gremlin_bindings_move(parent, selector)` and `gremlin-ctl` follow (answer 40). New ids: `bindings.connect`, `bindings.disconnect` (proposal 40).
- **BF-G13** [1] "Connection" is already a type name (`os_win/src/pipe.rs` 486, `program_bus.rs` 61); new types carry a qualifier (nit 14).
- **BF-G14** [1] Files near the limit (RB6): each piece of new code needs its own file; `VkbRigEditor.qml` (1272) is a pattern, not a base (code map "Shared files" table, table D).
- **BF-G15** [1] The approved pictures say "Create ticks" in the Before box; on screen the word is a checkbox ("Create the mode that is missing here", after `LibraryBefore.qml` 206-211), and `test_checkbox_words.py` fails on "tick" (code map table K). 01 S53 now says "select".
- **BF-G16** [1] Graph walks with no seen-set or depth: `action_analysis.rs` `extract_sequences` (146-200) and `usages.rs` `leaf_actions` (276-298). UNPROVEN (read, not run): a damaged file with a loop could hang the axis row's warnings (GUI thread, `ui/profile_qml/bindings.rs` 18) or overflow the stack in Search's binding text. The comment at `action_analysis.rs` 143-145 says "the loader leaves such actions out"; no such code was found (nit 13; first slice 3). A statement in section 8.1 says a damaged file with a loop never hangs either (CHECK 2.2).
- **BF-G17** [1] The tree editor's loop guard (`core/action_tree.rs` `reaches`, 717-739, 761: "Moving action {moved} there would put it inside itself") goes with the tree; the profile model has no guard (`insert_action` checks nothing). The connection rule must be in the model before the tree goes (nit 12).
- **BF-G18** [1] One box with several connections in (A.2) needs shared ownership. Children are `Box<dyn Action>` and every trait method (`waits_for_end`, `reset`, `work_out_centred`) recurses through them, so a Wait loop would recurse forever unless these walk a graph with a seen-set. `path_actions` copies a shared child once per path, so a graph with many joins grows fast (table A, risks). A box reached twice by one event runs twice (answer 2).
- **BF-G19** [1] History's compare keeps every attribute except `id` (`history_profile.rs` 267-298), `profile.diff` skips only `id` (`profile_diff.rs` 333), the Library's same-configuration text includes attributes (`canon.rs` 269-272): each must skip places, each with its own test (decision E; first slice 5). 08 S15 names only window places, so it changes to name box places.
- **BF-G20** [1] Two layout stores: Device Bindings' row layout (groups, order, names) is saved with File > Save Profile in the module files (`core/held_layouts.rs`, `load.rs` 173) while box places go in the profile. Decided (answer 19): a move is one Undo step and marks the profile unsaved, but writes no recovery copy by itself (table E, risks).
- **BF-G21** [1] A mode rename or delete must reach the Condition's "current mode is ..." list as it reaches Change Mode (`profile_model/actions.rs` 143 `rename_target_modes`, 161 `rename_named_value`; `app/api_journal.rs` `follow_mode`, `forget_mode`); a deleted mode is taken out and an empty test is unfinished (answer 4) (table B).
- **BF-G22** [1] Merge Axis is "Reuse by default" when added (`profile_model/validity.rs` 235-241); under A.2 that becomes one box with several connections in. Decided (answer 10, proposal 41): each new Merge Axis is its own box and the pick lists of Merge Axis and Dual Axis Deadzone go; sharing is a second drawn connection (table C, risks).
- **BF-G23** [3] Preview needs a build-only wiring: `start_run` (`app/test_mode/engine_run.rs` 104-200) bundles the build with the Run's side effects (`action_state::clear`, module reload, keep-alive, OSC reload, scripts, sinks, trace tap). A builder error fails the whole build (`factory.rs` 310-315), so Preview needs the same per-box "left out" rule as the Run (table H; answer 58).
- **BF-G24** [3] Global state Preview can touch: `action_state` `REGISTRY` (cleared only at Run start and Stop) and `macro_action.rs` 622 `PLAYING` (a count across all threads; what waits on it was not checked, UNPROVEN). A Preview macro could hold up a later Run's Stop. Needs a check and a test (table H).
- **BF-G25** [3] `output.rs` is 1472 lines; Preview's fakes must not add to it (table H).
- **BF-G26** [1] The live layer's thread hand-off: no ui-crate observer exists today (the only ones are `binding_stats.rs` 275 and `session_record.rs` 278); the editor needs a queued hand-off to the Qt thread (table G).
- **BF-G27** [1] `BindingId.n` (`observe.rs` 151, a binding's place among its input's bindings) is what `bindings.stats` reports by; connections must keep it stable (table G).
- **BF-G28** [2] `WindowDeviceLibrary.qml` is 1269 lines, so the Action Library window is its own file (the drop-a-file pattern is at `WindowDeviceLibrary.qml` 1173). Decided (answer 45): the Action Library's folder has no setting; it is a fixed folder beside the Device Library's and moves with it.
- **BF-G29** [1] `ControlTree.qml` (1202 lines) has no double-click or Enter handler today; the row ways in add both (table J).
- **BF-G30** [1] About 150 text fixtures and 29 binary packs hold the old layout. The converter itself converts the test data at build time; old-shape fixtures stay only for the converter's tests (design section 9).
- **BF-G31** [1] Map line 04:71 and the Python-era rows of section 3 on several pages still name `gremlin/*.py` owners; the pages the design changes (01, 04, 05, 06, 08, 09, 10, 13) are brought to the Rust owners as they are touched (code map "Not checked").
- **BF-G32** [1] Not checked in the code map, carried until read: whether today's editors let you share a nested action through the UI (only Reference's `library.adopt`, `ui/action_editor_backend/reference.rs` (415 lines; `library.adopt` at 8 and 37), was seen, not traced); the behaviour and QML tests were not run; the 13 pictures were listed there, not viewed (the picture compare before install covers the look).
- **BF-G33** [1] The Reference action is retired (answer 8), which reverses part of the approved "pages" decision ("the 31 forms stay"): its files go (section 2), 05 S60 and the pick/Duplicate rows change, and the converter turns each Reference into a connection to the shared box or a copied box. The count of kinds and forms is 27, counted once from the code (section 2).
- **BF-G34** [1] Pages the drafts change that the design's section 6 and the README change list do not name: 09 (S12, S118, S129-S131, S135, S158), 10 (S69, S79, S82) and 15 (S9, PLG-PANE-CHECK; BF-G40). Both lists gain them at the merge (CHECK 4.6). 09 S12, S118 and S130 are rewritten with the tree editor's removal (CHECK 4.2); done.
- **BF-G35** [1] 06 S36 changes (proposal 6): while the profile is paused only the path to a box that keeps running runs, not the whole binding (D-06-PAUSE-UPSTREAM, user 2026-12-15, is changed by the user's answer). The registry's keeps-running-while-paused flag and the editor's marking of such boxes agree with it.
- **BF-G36** [1] Page 05 has three statements numbered S164 (Condition input type, Response Curve Deadzone rows, the action editor pane title); the second and third are renumbered and their references follow (proposal 59).
- **BF-G37** [1] The one-time guard test (proposal 55) and the OT-8 entry in `claude/todo.md` (which has no "One-time code" section yet) come in the same commit as the converter; the open OT entries are listed to the user before each release.
- **BF-G38** [1] A picture check before the build (proposal 13): the Xbox part is CLOSED 2026-12-23 (user: 'all are approved as recommended', Stage 1 contract question 14 a): the Claim gate is not drawn on a path that ends only at an Xbox pad (S71), so no picture of it is needed. One check at the picture compare (proposal 58): the Undo bar's wording for an insert.
- **BF-G39** [2] The starter flows ship as the design's list (design section 10), minus "Axis with a precision button", which the Sensitivity window already builds (proposal 34): the lead drafts each from existing actions and the user sees a picture of each before it is built (answer 43).
- **BF-G40** [1] The plugin Applier refuses an add while a page's action pane has unsaved edits (15 PLG-PANE-CHECK, `plugins_port::install_pane_check` in `control_layout_model.rs`, `register_live` and `any_pane_has_edits` in `binding_pages/qt_base.rs`). The panes go with the tree editor (S131), so the check becomes the settings-dialog check of 13 S58 (4): a box's settings dialog in the Binding Flow Editor has edits not applied (05 S21, S33), the same refusal for the Applier and the control API (15 S9). Page 15 (S9, PLG-PANE-CHECK) changes with it, and is named in BF-G34's list.

## 11. Size and test coverage

Not built, so nothing is counted yet. The tests the design calls for (design section 9) and the parts' tests, by subject. Each engine test must fail on today's code. The statements' own test tags are filled at the merge.

- **Model:** connections round-trip through the file at version 17 (boxes, connections, settings, order, points, places; the old lists are not written); the loop rule (refused without a Wait box by a drawn connection, an inserted flow, an API call and an Applier edit; allowed with one; the refusal sentence is the API's reason); a connection that brings a type the box does not accept is refused; sharing; users of a box; places saved and skipped by History's comparison, `profile.diff`, the Library's same-configuration text and the draft fingerprint; the edit lock (refused while the profile is running, moves pass; moving a box never makes an open settings editor's OK fail); an unknown action kind is kept as written; a damaged file with a loop never hangs the axis row's warnings or Search's binding text.
- **Engine:** one memory per box (two controls flip one Smart Toggle; a fork that joins again runs the joined box twice, in connection order); order on one point and changing it; out points carry the changed value only along their connections; Wait loops on the fake clock (rounds in all, Hold, Count, Toggle by the control that started it, a press while it runs, Stop ends it, a mode change doesn't, a round that doesn't get back ends the loop, a Wait round continues the Logical Device's chain, a running loop goes on while paused); the mode test (several modes, any of them, only the running mode counts, rename, delete); a loaded loop without a Wait box leaves out only those boxes; while paused only the path to a box that keeps running runs (06 S36).
- **Registry:** the guard test (an undeclared kind or point; a mismatch in any of the seven lists; the added facts).
- **Reason record and live layer:** a press records boxes and connections; the observer hears it; the axis rate limits updates and ends on the last value; one record per Wait round; no observer after the editor closes; the binding counters count each press once.
- **Editor:** one window; the toolbar opens as it was left; Follow Presses off by default; Undo steps (50, cleared on profile open, the pages' steps in time order, Undo while running only for a move); a refused connection says why; Tidy saves places; zoom 10-400% with chips below 60%; the Setup tree; the Fits switch.
- **Preview:** nothing reaches the real outputs (the fakes record; a guard over every kind in the registry); hand states drive Conditions; Change Mode and Pause stay inside Preview; its presses never reach the binding counters or Session Record; starting the profile ends Preview; Release all lets go of held controls only; a Map to Logical Device drives that control's bindings inside Preview with the 8-hop limit; script bindings listed as not in Preview; an edit lets go of held controls and forgets memory; double-click on a Setup control presses it.
- **Converter:** every old fixture converts and reads back with the same controls, actions and outputs; shared stateful actions split per place (every action with a memory on each path); each Reference becomes a connection or a copy; the zip holds the originals and is read back before anything converts; the zip is refused inside the Old layout folder; a failing file stays old; Delete Old Files sends only the Old layout folder to the Recycle Bin and keeps the zip; versions 14, 15 and 16 convert; a Device Pack or configuration is found by its shape; Not Now starts with a new empty profile; auto-load, the Load Profile action, `--profile` and the control API never open the window; an old History entry converts in memory and by Restore; OSC Feedback rows follow split boxes; a pack written with `.gmap` number 3 is refused by a reader of number 2 (2.0.7).
- **One-time guard (proposal 55):** a `ONE-TIME (OT-n)` comment with no entry in `claude/todo.md` fails the test.
- **Pages:** small paths from the binding summary; **Edit in Flow Editor** and the Insert submenu on all four pages; Enter and double-click; the tree editor gone (no dead code; the 36 ids gone from `action_ids.txt`); Merge Axis and Dual Axis Deadzone have no pick lists.
- **Library and flows:** save, insert, import, export; Find searches the four texts; the Before box opens only when the item needs a choice and is the same plan as Copy and Restore; one Undo for an insert; every drag the same declared action as its button; the Library window remembers Show and Level but not Fits; the Library is left out of Save Diagnostics.
- **Checker:** each hint on a small fixture (a Condition with nothing on false, a timing box fed by two controls, two controls setting one output, a box nothing reaches, and the fifth hint: two connections from one control reach one box with a memory or an output); none blocks saving, running or Preview; **Ignore This Hint** is saved on the box and skipped by History.
- **End to end and pictures:** the editor opened through the control API on a test copy; screenshots compared with the 13 approved pictures before any install; the test data converted by the converter itself.
- Guards that must keep passing or be updated: `test_program_map_covers_files.py` (each new file on the map), `test_spec_line.py`, `test_file_sizes.py`, `test_checkbox_words.py`, `test_naming_rule.py`, `native/crates/app/tests/action_guard.rs` and `control_api_guard.rs`, `window_audit.rs`, `test_list_pages_alike.py` (changes: ActionPane no longer on every page), `test_temporary_code.py`.

## 12. Review (user, 2026-12-23)

The user decided one question at a time on 2026-12-23 and approved the pictures ("the images are approved"). The rows below are the user's words from the notes where the notes have them. Where a decision and a section 8 statement disagree, the decision wins. The user then answered every question and proposal from the spec drafts (see "Answers" below); section 8 is built from those answers. Nothing is built before the user's word (the separate "New features" batch).

**D-BINDING-FLOW** (to-do 249; design `claude/plans/2026-12-23-binding-flow.md`; user, 2026-12-23):

| Letter | Decision (the user's choice, in their words where the notes have them) | Rejected |
|---|---|---|
| A (A.1) | "lets go with a, this still allow profiles etc, correct?" One way: connections replace the lists everywhere, switched in one batch, no bridge. Profiles stay; only how actions connect inside them changes. Earlier: "I dont want to be bound by my design if I will loose functionality in this case. so what do I loose by not doing a new wire? backwards compatibilty is not a concern, this program is unreleased." | a bridge (TMP-n); both models for good |
| A.2 | a): a box with several connections in runs each time any connection brings it something, with that connection's value; one live object, one memory; separate memories mean two boxes; "both at once" stays a Condition with All | a memory per incoming connection; wait-for-all joins |
| A.3 | a): value-changing boxes (Response Curve, Axis Sensitivity) get an out point; connections leaving one point run in a numbered order the user can change | a shared value along a point; no order |
| A.4 | "why not option b?", then b): loops only through a Wait box, in the first build; a connection that would make a loop without a Wait box is refused as drawn; a file holding one still loads, Health names it, the Run leaves those boxes out | refuse all loops; any loop with a step cap |
| A.5 | a): Wait has a wait time of at least 10 ms and a repeat setting copied from Macro (while held, a set number of rounds, until pressed again); stopping the profile ends every loop at once; a Condition in the loop can end it early; a mode change doesn't | while held only; a mode change stops loops |
| A.6 | a): a press while a loop runs copies Macro: ignored while held; stops it for until-pressed-again; queued for a set number of rounds | restart; ignore all |
| B | a): mode stays where a binding lives (a lane with a drawn Mode gate: active / inherited from ... / not active); Claim and Pause are drawn read-only gates; none saved as boxes; the Condition gains "current mode is ..." (several modes with Any); inheritance as today | no mode test; mode as a saved box |
| C | a): each kind declares itself once in its own file; one registry feeds the run, the rules, the palette, menus, Help, Health and the summary; a guard test fails on an undeclared kind | one central table; a fourth partial list |
| D | "so why not its own window? its own window seems better here, so it can be moved and other functions of the program can be accessed while you are working on it." The Binding Flow Editor is its own window on the 26-window pattern | a page; a switch in Device Bindings |
| E | a): an optional place (x, y) on each box, in the profile and inside flows; written once a box is moved; unplaced boxes laid out automatically; History skips places. On sharing: "id like to copy it in, inherhit it. so a" (flows are copied in) | a layout file beside the profile; per PC |
| E.2 | E.2.1 a): a flow holds the selected boxes and connections with an open end where a connection came in from outside; controls are never in a flow. E.2.2 a): inserting shows the Device Library's Before box from the same plan; Cancel changes nothing; one Undo takes the insert back; "if it doesnt have the item that is missing, can it just be listed in red?" (leave it as it is). Refined by answer 51: the box opens only when the item needs a choice. E.2.3: "the library has actions, flows etc evething for the wiring. the flow chart has these items docked so it can be dragged onto the flow chart. the library has more information and discussion etc. thats the big picture"; and "Im also thinking we can do a drag and drop? this would limit button clicks and menus." | linked flows; whole bindings only; insert with no questions; a pop-out panel |
| F.1 | a): wiring changes take effect at once, one named Undo step each; Undo / Redo in the Edit menu (Ctrl+Z); the status bar names the last change; a box's settings open in that action's own editor with OK / Cancel (not modal on the editor: answer 21) | a chart-wide draft with Apply; settings on the box |
| F.2 | a): one Undo list for bindings, owned by the profile model, used by the editor and the Device Bindings pages (50 steps, the pages' layout steps included: answer 20) | a list per window; no Undo in Flow |
| F.3 | b): while the profile is running the editor follows 04 S49 (look, pick, filter, press and see the path lit), plus boxes can be moved and the view tidied; one line added to 04 S49 (approved); Undo works while running only when the newest step is a move (answer 19). The user's words that led to it: "right now Im thinking this flow chart design is going to replace the action editor that is currently in use. this is the graphical repersentation of the bindings and should be the primary way of doing it." | strict S49; edits waiting for the next start |
| Pages | "im thinking that we can have small graphical repersentation of the bindings and if we need to edit them it will open the flow chart editor. so maybe small tags inline on the rows, simple illistrations?" Decided a): rows show small pictures, editing is in the Flow Editor, the tree editor is removed; the per-action settings forms stay, except that the Reference action is retired (answer 8) and Merge Axis and Dual Axis Deadzone lose their pick lists (proposal 41) | the chart inside each page; keeping both editors |
| G | a): one observer while the editor is open; the reason record made connection-aware; the last press lit and fading after 2 s; a stop shown with its reason; axis values at Trace's axis rate; a step's time on hover; the end-to-end time in the status bar | step times always shown; lights only |
| Name | "so Binding Flow Editor then" (toolbar caption Flow Editor); the window title follows 01 S57's form "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>" (proposal 62, already covered) | Flow Map Editor; Binding Flow |
| H | a): Preview is the real engine with output fakes while the profile is stopped. "the dry run should allow me to test the logic yes? not necesarly the input [hardware] and output [vjoy for example]. but I should be able to work the logic yes?" The user drives inputs by hand; its own mode; a "would send" list | the explainer's what-would-run; the real Run muted |
| Look | "did you already save this image as the style that we are to build this from?" The approved look is `flow-dme-style.png` (the Device Mapping Editor's frame, chip-shaped boxes, light connections, dashed drawn gates) | the concept-style pictures |
| I | a): automatic left-to-right layout per mode lane; Tidy Everything / Tidy Selection; Align, Distribute, Zoom to Selection / Fit; simplified chips when zoomed out; off-screen boxes not drawn; press to find | a fixed row per control; no automatic layout |
| J | a): toolbar Flow Editor; Tools > Mapping > Binding Flow Editor and Action Library (the Action Library item comes with stage 2: answer 44); the row menu's Edit in Flow Editor; double-click or Enter; drop a library item on a row (stage 2); each a declared control-API action. Added by proposals 27 and 29: an Insert submenu on the row menu and Ctrl+E. Proposal 24 (a toolbar button for the Action Library) is not taken, so there is no Library toolbar button | fewer ways in; no toolbar button |
| K | a): the words in the first list of this page; a line between boxes is a connection ("link" is taken by Link... / Linked; "wire" is the wiring layer's code word); Preview follows the Sensitivity window; a spec page 16 plus changes on 01, 04, 05, 06, 08, 13 (and 09, 10, 15: BF-G34) | "link", "wire", "Dry run", "Flow Map Editor" |
| Helper | b): the logic checker: "it doesnt stop anything just gives hints. we will build a later once we have a better feel for what we are creating." (the guided builder is later) | a guided builder now; a "what fires when" table; hover explanations |
| L | first "b", then "lets do a actually": a) the one-time converter. Refined: "I recommedn in the converter we gather them up and put them into a zip file the user chooses to save. incase they want to go back to an older version. once that is done and all is verifed as converted sucesfully the user has a choice to delete the old unecessary files". Approved: "both approved. dont build yet." Three stages | no converter; a second reader for good; one build; two stages |

Corrections from the code map, folded in 2026-12-23 ("they seem to be technical and not behavior based", then "a" to questions 14-18): the 11 findings of design section 12, carried here as BF-G1 to BF-G11 where they leave work open.

**Answers (user, 2026-12-23).** First answer: "all of these seem ok, im not sure about p17, 8 and 51", and "this also means I accept what you chose already, these are in addition to". Final answer (15:58): "ok, I accept your recommendatins and all of your selections." That is option a) for every question 1-84, with two settled after discussion: **8 a** (retire the Reference action) and **51** (the Before box opens only when the item needs a choice; the user took the lead's revised recommendation, which is option b as written). Where an answer and a section 8 draft disagreed, the answer decides.

| Q | Answer |
|---|---|
| 1 | Wait with no loop through it is a plain delay for what follows; the repeat setting is greyed; Wait is offered on buttons and keys; A.5's three repeat choices only |
| 2 | One press or release reaching a box twice runs it once per arrival (A.2); the checker may hint it (proposal 9) |
| 3 | Each kind declares what each point passes; only Response Curve and Axis Sensitivity get an out point |
| 4 | A deleted mode is taken out of a mode test; an empty test is unfinished |
| 5 | "Pressed again" is the control that started the loop; N rounds in all (as Macro's Count) |
| 6 | A round that does not get back to the Wait box ends the loop |
| 7 | A Wait loop goes on during Pause as a running macro does; a release still ends a while-held loop; new presses are dropped (06 S36) |
| 8 | Retire the Reference action: sharing is a second connection, Duplicate copies the box, and the converter turns each Reference into a connection to the shared box or a copied box (this reverses part of the approved "pages" decision) |
| 9 | Each kind declares its points from today's lists; the settings form sets the count (Steps: 3; 4-way / 8-way); removing a point that has connections asks first (as 05 S49) |
| 10 | Each new Merge Axis is its own box; sharing is a drawn connection; "the pick list stays" is overridden by proposal 41 (the pick lists go) |
| 11 | A connection that brings a type the box does not accept, or a different type from the one it already gets, is refused, with the reason |
| 12 | A declaration also holds "keeps a memory", "is a timing box" and a one-line "what it does", all covered by the guard test |
| 13 | "Current mode is Default" holds only for the running mode; list several modes to cover a family |
| 14 | Each Wait round continues the starting event's chain (a macro step, 06 S94a); a real loop between controls still stops after 8 |
| 15 | The reason record is one record per round, marked "round N" |
| 16 | An action kind the program does not know is kept as written, with its connections and place, and passes nothing on |
| 17 | A number shows only on a point with two or more connections; right-click a connection > **Move Earlier** / **Move Later** |
| 18 | Delete removes the box and its connections as one Undo step with no question; the boxes after it stay, are saved and show the "nothing reaches this box" hint; an inserted flow's unconnected open end is kept and saved the same way |
| 19 | A move is one Undo step and marks the profile unsaved; while the profile is running Undo works only when the newest step is a move; a move writes no recovery copy by itself |
| 20 | 50 steps; cleared when another profile opens; steps for a deleted mode dropped; the pages' group, order and name steps and the OSC page's address and settings steps join the same list in time order; 06 S83 and 09 S131 change with it |
| 21 | A box's settings dialog is not modal on the Flow Editor: the chart and boxes can be moved while it is open; Undo and Redo wait |
| 22 | A refused connection is not made, and the status bar says why in one line ("Not connected: that would make a loop without a Wait box."); the same sentence is the API's reason |
| 23 | Tidy saves its result as places |
| 24 | A statement says a mode's own bindings for a control replace its parent's; while a child mode is current, the parent's gate says "active (inherited by <child>)" |
| 25 | Zoom 10-400%; boxes become chips below 60% |
| 26 | Pressing a control finds it; the filter switches only with **View > Follow Presses** (off by default) |
| 27 | Every event lights the path; the status bar says Last press, Last release or Last move |
| 28 | The final axis value is sent once the rate window ends |
| 29 | Treat as, the virtual button settings and the Note are edited in the control box's own settings dialog |
| 30 | One Binding Flow Editor window; opening it again raises it and shows the new control (as 07 S1) |
| 31 | The toolbar button opens as it was left (everything the first time); the row ways in show that row's control; the editor remembers its panels, size and place |
| 32 | A single click on a row selects the row only; settings that are not actions stay in the row menu |
| 33 | A control with several bindings shows them stacked, up to three, then "+N more bindings" |
| 34 | A very long path folds after about six tags into "... +N", with the whole path on hover |
| 35 | Dropping a plain action with several points, or a flow with several open ends, on a row connects the first open end to the control; the rest stay open |
| 36 | Dropping on a control with no binding in the page's mode makes a binding in that mode; one Undo takes back both |
| 37 | Enter or Edit in Flow Editor with several rows selected opens at the first selected control |
| 38 | Options > Actions > Add Action Menu stays and orders and hides the Insert menu and the library's Plain actions |
| 39 | A loop without a Wait box counts in the red Health number on the toolbar |
| 40 | `bindings.move {id, to}` orders a control's bindings only; `parent` and `selector` go (`bad_args` names the known ones); the MCP tool and gremlin-ctl follow |
| 41 | Save Diagnostics does not include the Action Library |
| 42 | Health's owner holds the rule "two controls setting one output" (Used twice); the checker asks it and draws the amber mark; Health keeps its list |
| 43 | The lead drafts each starter flow from existing actions and the user sees a picture of each before it is built |
| 44 | Stage 1 ships the docked panel with Plain actions, Find and Fits; Tools > Mapping > Action Library and the drop on a row come with stage 2 (01 S66: no item with nothing behind it) |
| 45 | The Action Library's folder is a fixed folder "Action Library" beside the Device Library's, moving with it, with no setting; the window re-reads it when it gets focus |
| 46 | Connections leaving a saved selection are not kept, and the Save box says so; each outside connection in gives its own open end |
| 47 | The library has no History; Delete says "This can't be undone." |
| 48 | A panel row's (i) button opens the Library; a click only selects |
| 49 | Simple / Advanced is a filter tag only |
| 50 | A flow never carries a link; every insert arrives "Not linked" |
| 51 | The Before box opens only when the item needs a choice (a vJoy device this PC lacks, a mode the profile lacks, an output already in use); otherwise the drop simply happens and one Undo takes it back (option b; departs from R19's plain reading) |
| 52 | An insert while everything is shown goes into the current mode's lane |
| 53 | A flow's missing mode is created under Default, and the box says so |
| 54 | Restoring an input that shares a box: the shared box stays one box; the entry's settings go back into it; the message names the other control |
| 55 | The `.gmap` number is raised to 3, so 2.0.7 refuses new-layout packs |
| 56 | Preview starts from **View > Preview** (checkable) and from a click on the word Preview at the menu bar's right; enabled only while the profile is stopped |
| 57 | Starting the profile while Preview is on stops Preview first (controls let go, loops end), then the Run starts |
| 58 | A loaded loop without a Wait box in Preview follows the Run's rule: those boxes are left out and listed as not in Preview |
| 59 | Preview's first mode is the profile's startup mode |
| 60 | Script bindings are listed on a Not in Preview line at the end of the would-send panel, with a count in the bar |
| 61 | An edit while Preview is on lets go of held controls and forgets memory; the mode and the by-hand states stay |
| 62 | The "timing box fed by two controls" hint covers Tempo, Double Tap and a Macro that repeats while held (not Smart Toggle) |
| 63 | "Two controls setting one output" counts last-write-wins outputs, as Health's Used twice |
| 64 | The status bar shows nothing when there are no hints |
| 65 | Hints cover the whole profile; going to a hidden one widens the filter |
| 66 | The would-send list is cleared by Stop Preview |
| 67 | A Map to Logical Device in Preview drives that control's own bindings inside Preview, as the Run does (8-hop limit included), and is listed |
| 68 | Release all lets go of held controls, so only while-held loops end; other loops go on until Stop Preview |
| 69 | Not Now: the program starts with a new empty profile and no Forget It question; the old file stays the last profile |
| 70 | A minimized or Windows start-up start waits; the tray tooltip says "Your files need updating."; the window opens with the main window |
| 71 | An old-layout file opened from outside the data folder goes through the same steps in the same window with that one file listed (zip, conversion in place, the check) |
| 72 | Delete Old Files is offered for the files that converted; a failed file's original stays |
| 73 | One sentence everywhere, "This file uses the old layout. Update it to open it.", with an **Update Files...** button |
| 74 | Auto-load, the Load Profile action, `--profile` and the control API never open the window; the unreadable-file error names the old layout (04 S38's once rule); with `--profile` the program starts with a new empty profile |
| 75 | Delete Old Files' second question says how many files, how big, which folder, and that the zip stays |
| 76 | The originals are moved into the Old layout folder (picture 13) |
| 77 | History's old entries are converted in memory by the same converter for showing and comparing; the entry on disk is unchanged |
| 78 | Every action with a memory on each path of a shared action is copied per place |
| 79 | The converter writes every copy's id into the OSC Feedback row, and the window lists **OSC (1)** and zips its file |
| 80 | The converter's statements live on page 16; 01 and 04 refer to them |
| 81 | The word at the editor's menu-bar right is **Running** / **Stopped** |
| 82 | The export button reads **Export Flow...** everywhere |
| 83 | The converter's show button is **Show Zip File** |
| 84 | The row's hover button reads **Edit in Flow Editor**, the same as the menu |

**Proposals (user, 2026-12-23, final list).** Taken (37): P1 draw the way back from a Wait box in its own style and show a red preview and reason while a connection that would make a bad loop is dragged; P3 label a mode test's false point "any other mode" (only when the Condition holds nothing but the mode test); P4 Wait under Logic and Timing; P5 Wait uses Macro's exact repeat words, listed once in the glossary; P6 while paused only the path to a box that keeps running runs (changes 06 S36, D-06-PAUSE-UPSTREAM); P8 a box that ran more than once for a press is marked "x3" or "round 3"; P9 a fifth hint: two connections from one control reach one box with a memory or an output; P12 the menu rows of Edit, View, Insert and Help are named with their shortcuts; P13 a picture of the Claim gate on an Xbox path before the build; P17 a one-click switch for the panel's Fits filter; P18 Help and the glossary list the window's names once, and no text says "Flow window"; P20 a new "current mode is ..." test starts on the mode shown on the bar; P23 the toolbar tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work" with the glyph diagram-3 (or share), checked in the font at build; P25 a small "Treat as" label on a control box whose value is not the default; P27 an Insert submenu on the row menu; P29 Ctrl+E for Edit in Flow Editor; P30 Health's Open on a loop-without-Wait line opens the editor; P31 extra Command Palette keywords (flow, connection, library); P32 the new Mapping items have no "..."; P34 drop or replace the built-in flow "Axis with a precision button"; P37 Find searches the four texts; P38 a double-click on a Library row inserts it; P39 the Library window remembers Show and Level, not Fits; P40 `bindings.connect` and `bindings.disconnect`; P41 the Merge Axis and Dual Axis Deadzone pick lists go (overrides the "pick list stays" part of answer 10); P42 **Ignore This Hint**, kept on the box, with **View > Show Ignored Hints**; P43 a box nothing reaches is marked only after a moment; P47 a double-click on a Setup control presses it in Preview; P48 the tooltip "Next hint" on "Hints: n"; P50 glossary rows for the converter's words; P51 the zip is read back before anything converts; P52 the zip may not be saved inside the Old layout folder; P53 Delete Old Files sends the folder to the Recycle Bin; P55 a guard test for `ONE-TIME (OT-n)` comments; P58 one check of the Undo bar's wording for an insert; P59 the two later S164s on page 05 are renumbered; P60 the README gets page 16's row and counts.

Already covered by an answer or a statement (11): P11 (Align and Distribute are the Device Mapping Editor's), P15 (the 2-second fade is fixed), P16 (no hint badge on the toolbar button), P19 (one Undo step for a whole Tidy), P21 (the hover picture), P45 (the word Preview at the menu bar's right: answer 56), P49 (the conversion window's main sentence says files cannot be opened until converted), P61 (type names carry a qualifier), P62 (the window title follows 01 S57), P63 (a move writes no recovery copy: answer 19), P64 (one window: answer 30).

Not taken (16): P2 a "Go back to" shortcut on the Wait box; P7 a dashed Logical Device route on the chart; P10 merging consecutive moves into one Undo step; P14 "current / not current" words on the Mode gate; P22 a click on the row's small path opening the editor; P24 a toolbar button for the Action Library (so decision J stands); P26 renaming **Delete actions...** to **Clear binding...**; P28 the row's small path lighting while the profile is running; P33 naming the control in the row menu item; P35 a "Made by" line on flows; P36 "Single actions" for "Plain actions"; P44 the would-send list as a sortable table; P46 fewer "Preview" words; P54 a per-file "what changed" list in the conversion report; P56 a **Quit** choice next to Not Now; P57 a History entry "Converted to the Binding Flow layout".

| Q | Decision |
|---|---|
| Section 9 | none open: all 84 questions and 64 proposals answered 2026-12-23 |
| Details decided by the lead (record and report, 2026-12-23) | The Action Library lists Mine and Imported newest first (S154); a name is up to 40 characters (S172, S178); Duplicate to Mine names the copy "<name> (copy)" (S173); Save as Flow starts at Level **Advanced** (S178); a name already in Mine asks Replace / Keep Both / Cancel and Keep Both makes "<name> (2)" (S183); an imported name already used takes the next free "(2)" without asking (S186); the Name of Save as Flow from a drop is filled with the first selected box's name (S205); a Setup control dropped on empty chart does nothing (S63, S204) |
| 06 S36 | changed by proposal 6 (D-06-PAUSE-UPSTREAM): while paused only the path to a box that keeps running runs |
| 04 S49 | one line added (decision F.3) and Undo of a move while running (answer 19) |


**D-BINDING-FLOW-STAGE1-ANSWERS** (user, 2026-12-23 19:08: "all are approved as recommended"; the 18 questions of section 12 of `claude/plans/2026-12-23-binding-flow-stage1-contract.md`; each answer is that question's a)):

| Q | Decision |
|---|---|
| 1 | Double Tap has two points, **single** and **double** (S48; 05 S191 follows) |
| 2 | Each binding has its own start (control box) with its own Treat as, virtual button and Note; the starts of one control in one mode are ordered; 04 S68 reads "one input entry per device, input and mode", 06 S197 "a binding is one start of a control in a mode"; Insert and a dropped Plain action connect from the first binding and make one when there is none (S118, S134, S192, S85 follow) |
| 3 | The box dialog shows the label and **Activate on press** / **Activate on release** above the form (ids `flowEditor.box.set.label`, `.activateOnPress`, `.activateOnRelease`; S83) |
| 4 | New ids `flowEditor.window.close`, `flowEditor.box.ok`, `flowEditor.box.cancel`, `message.updateFiles`, `flowEditor.gate.open` (13 S169, S174, S184) |
| 5 | The editor shares the Device Mapping Editor's side panel and shortcuts window (section 5) |
| 6 | **Delete actions…** is the last of the listed row-menu items; Group, Groups and Order stay below it (S132) |
| 7 | The start scan covers every folder the settings name; files outside the data folder follow S303 under their folder's name (S277, S286, S289, S303) |
| 8 | Connecting a control from the Setup tree (`flowEditor.connection.fromSetup`) comes with stage 2 (13 S172) |
| 9 | Picking a control with no binding draws its control box with an empty out point, not saved until connected; `flowEditor.binding.add {device, control, mode}` makes the binding as one Undo step (S62, S63; 13 S172) |
| 10 | The control box's right-click menu has **Move Earlier** and **Move Later** (`flowEditor.binding.moveEarlier`, `.moveLater`; S21; 04 S76) |
| 11 | An OSC Feedback row naming several copies shows the first copy's box name with "(+n copies)"; another action replaces the list; a clean keeps it (S311, S312) |
| 12 | Dual Axis Deadzone's points are **first** and **second** (S48) |
| 13 | The control whose press started a Wait loop owns it: only its release ends Hold; any press reaching the box stops a Toggle loop (S33) |
| 14 | The Claim gate is not drawn on a path that ends only at an Xbox pad; a path with a vJoy output shows the vJoy claim (S71); gap BF-G38's Xbox part closed |
| 15 | A shared Map to vJoy and Map to Logical Device stay one shared box (S309), because both places wrote the same output control |
| 16 | A box no binding reaches gets no History entry until a connection reaches it; adding and deleting it are still Undo steps (08 S142) |
| 17 | A box reached from two modes' bindings is drawn once, in the lane of the first binding that reaches it in Manage Modes' order, the other connection crossing, with the shared mark (S69) |
| 18 | In stage 1 only `flowEditor.library.select`, `flowEditor.library.filter {find?, fits?}` and `flowEditor.flow.insert` are declared; `show`, `level` and `flowEditor.library.open` come with stage 2 (13 S176) |
| 19-21 | (user, 2026-12-23 19:53: "approved as recommended") 19: S118 orders a control's paths by its bindings (the order Move Earlier and Move Later change), each binding's path by its connections, and S85 gives each binding's start its own settings dialog; 20: the plugin link (15 S10) is an attribute `plugin-command` on the binding's start; 21: the old-layout Python comparison tests of binding edits (READERS) and of History (HISTORY) are dropped, replaced by version 17 tests, the refusal texts still compared with Python |

**D-BINDING-FLOW-STAGE1-ANSWERS2** (to-do 249; the questions are in `claude/plans/2026-12-23-binding-flow-stage1-questions.md`; user, 2026-12-23 21:15: "all approved as recommended", with questions 9 and 10 asked in the chat; question 11, wave 2 question 7, at 21:30):

| Q | Answer (the user's choice) |
|---|---|
| 1 | a): the converter drops a label that is exactly the old default "Root" and keeps any other label as the Note (S315). Rejected: keep "Root" as the Note on every converted binding. |
| 2 | a): library actions no binding uses are kept as boxes nothing reaches and listed in the converter's report; they never run (S316). Rejected: leave them out and list them as not carried over. |
| 3 | a): only a Wait box in a loop numbers its rounds; a plain delay's later send is its own record with no number (16 S108, 06 S196). Rejected: number every delayed send. |
| 4 | a): the file writer stays as it is (04 S68); the converter lists each input that has a name but no binding in its report as not carried over (S317). Rejected: save an input with a name or OSC id even with no binding. |
| 5 | a): a test rule, not program behaviour: where the old Python program's recorded answer shows the old format, the new program gives the answer again, each change is checked to touch only the old-format parts (any other change is a fault and is never accepted), the tests are renamed, and every case is kept. Rejected: drop only the old-format cases; drop each such test whole. No section 8 statement changes. |
| 6 | a): a test rule, not program behaviour: for the "unknown sections are dropped on save" test, Python's recorded text is kept and only its version number is changed to 17; anything else that differs is a fault in the new program. Rejected: record the new program's answer; drop the test. No section 8 statement changes. |
| 7 | a): a Map to Mouse box that nothing reaches shows the Button mode and all three Motion parts until a connection gives it a type, then only that type's part (05 S196). Rejected: show none of the type parts until connected. |
| 8 | a): the glossary wins where the built program's word differs; the program text or the Help is changed to the glossary's word, and every difference is listed for the user (the glossary's header). Rejected: each difference comes to the user as a spec change first. |
| 9 | a) (chat): each new question's recommended option is taken overnight and marked "taken as recommended overnight" in the spec and the questions file, then listed for the user in the morning; a question that would remove a feature or change a safety rule waits (see D-BINDING-FLOW-STAGE1-OVERNIGHT, question 7). |
| 10 | a) (chat): the program is installed on the user's PC overnight once the end-of-stage build passes its suites and the picture compare, with the data folder backed up first and the previous installer kept. A process decision: no section 8 statement. |
| 11 | a) (chat, user 21:30: "7 approved as recommended, Run just runs"): wave 2 question 7: Run just runs. An open box settings dialog keeps its changes and its OK works again once the profile stops (S92 greys it while the profile runs). The question "Save or discard the open settings first?" is not asked, and 06 Q6's question is dropped (06 Q6 and G12 reworded). Rejected: b) Run asks "Save or discard the open settings first?" (the held S318, deleted). Not built yet: BINDING-FLOW stage 1. |

**D-BINDING-FLOW-STAGE1-OVERNIGHT** (the wave 2 addendum's 15 questions, question 16 (from W2-ANSWERS-OVERNIGHT), and the P3 rows (the lead's decisions from the stage 1 reviews); `claude/plans/2026-12-23-binding-flow-stage1-wave2-addendum.md` section 7 (a file on the mem/tools branch that lands with its merge); each taken as recommended overnight under the user's answer 9 at 21:15 and listed for the user in the morning; to be confirmed; question 7 was answered by the user at 21:30, see D-BINDING-FLOW-STAGE1-ANSWERS2 question 11):

| Q | Taken as recommended overnight; to be confirmed |
|---|---|
| 1 | a): the control box dialog keeps its changes until OK (one Undo step "Edit <control>"; Cancel drops them) (16 S85). |
| 2 | a): every Sensitivity Save and Remove is one step per axis on the one Undo list, however the window was opened (05 S156, S35). |
| 3 | a): the Python-recorded replays are kept and only what the spec removes is trimmed, with a small script run once by each group (the script is kept with the stage's records under `claude/audits/`; the trimmed test files are committed), consistent with question 5. A test rule: no section 8 statement. |
| 4 | a): one settings dialog at a time in the Binding Flow Editor (16 S84; 13 S174). |
| 5 | a): the First axis and Second axis rows use the press-to-pick listener (`qml/InputListener.qml`); there is no Use This Axis button (16 S130, 05 S120). |
| 6 | a): `flowEditor.binding.add {device, control, mode, to?, kind?}`: with `to` it also connects, one Undo step (16 S63; 13 S172). |
| 7 | Not taken overnight: the user answered it at 21:30 (D-BINDING-FLOW-STAGE1-ANSWERS2 question 11): a) Run just runs. |
| 8 | a): Undo puts that device's layout back in its own saved layout, whichever device is shown (05 S37). |
| 9 | a): the Appearance settings that still act are kept and renamed for the rows that remain; the ones with nothing left are dropped (05 S125a; 09 S30). |
| 10 | a): `bindings.list` gives `input.custom_name` and `inherited_from` in stage 1 (13 S71). |
| 11 | a): the Setup tree lists a Keyboard entry with the keys that have bindings; pressing a control on a device finds joystick buttons, axes and hats only, not keys and not the Logical Device (16 S62, S105). |
| 12 | a): Insert > Action... is a submenu of the kinds that fit, in the Add Action Menu's order (16 S60; 13 S174). |
| 13 | a): Help > Keyboard Shortcuts... (Ctrl+K), id `flowEditor.shortcuts.open` (16 S60; 13 S169). |
| 14 | a): a new "current mode is" test starts on the dialog's own mode (16 S45; 05 S195). |
| 15 | a): a lane is drawn at most as tall as the chart's visible height less the next lane's title row; taller lanes scroll (16 S104). |
| 16 | a): 13 S125, S170, S171, S174: a box's place is the saved place where a box is named (`bindings.get`, `flowEditor.box.move`); a point with no box yet (`select.area`, `box.add {x, y}`, a drop) is a drawn chart point; the canvas sends drawn minus the box's `origin`. Why: one number system per id, no mixing (wave 2 question 16 a). |
| P3-1 | 06 S191, S193 (+ 16 S309): a hold's source is the box plus the binding start the event came through, so two inputs into one shared box count as two sources. Why: one shared box serves many bindings now, and one number for the box counted them as one. |
| P3-2 | 06 S30, S191 (+ section 12): a timer that fires at Stop still sends its outputs, Logical Device sends and requests are dropped; Stop fires such timers in rounds until none is left, at most 16 (STOP_FIRE_ROUNDS), a longer chain is cut and logged. Why: a Tempo or Axis Delta release set at Stop must not leave a button down, and no timer may outlive its Run. |
| P3-3 | 16 S87 (04 S44): an open settings dialog follows a mode rename and its Undo, and its OK is not refused. Why: a rename is not another editor's change to the input. |
| P3-4 | 13 S71: `actions.types` rows use the keys `type` and `settings`, as the code does (the spec said `tag` and `fields`). Why: a wording fix, the control API keeps its names. |
| P3-5 | 08 S98: a Macro's vJoy steps count as using a vJoy output; a vJoy or control number of 0 or below is not counted. Why: S98 names what is inside Macros. |
| P3-6 | 16 S5, S26: the Run's walk stops at an unknown box; readers of the file go past it. Why: the box passes nothing on when running, but nothing may be lost when saving. |
| P3-7 | 16 S277-S317 (S290, S297, S309): the converter writes boxes in the old order, makes connection and copy ids from the link, and lists every element it drops. Why: two conversions of one file must be identical, and nothing may be dropped unseen. |
| P3-8 | 10 S79: a curve box (a Linear curve too) is the Sensitivity part, kept apart from what is beside or after it; a Linear curve equals no curve when nothing is beside it. Why: a changed output after a curve is a Bindings row, a changed curve is a Sensitivity row only (FX-LIB a). |
| P3-9 | 06 S83, 05 S122a (+ contract `push_page_step` gains `device`): "all of them on Discard" (05 S122a, the user's 06 S83 words) stays; a single device's held layout dropped on its own (S122b's newer file, or `discard_pending(guid)` from a setup import) drops only that device's page steps. Why: the other devices' steps are still valid. 05 S123 is about a filter, not Discard, and is unchanged. |

[changed 2026-12-24, taken as recommended overnight under the user's answer 9 ("all approved as recommended", 21:15; job 61 item 2 / D1); confirmed by the user 2026-12-24 04:50 ("ok, all are approved as recommended"), D-BINDING-FLOW-STAGE1-OVERNIGHT] S91: a part names a mode when its input or lane is in that mode or one of its boxes' settings names it (a Change Mode target, a Condition's "current mode is" test); a part whose connections lead to a dropped or missing box goes with the parts that name the deleted mode. Easy to reverse: change that sentence and its test.
