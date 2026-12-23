# DRAFT: page 16 frame (claude/program-map/16-binding-flow.md), sections 1-7 and 9-12

Written 2026-12-23 by the 16-frame drafter (started 14:56). Draft only: nothing in the repo is changed. The lead assigns real S numbers and pastes this into the page; the other five drafts write section 8.

Sources read: design `claude/plans/2026-12-23-binding-flow.md` (R1-R23, C1-C12, section 7 edge cases, decisions A-L, section 12 corrections), the notes, the code map, the approved pictures (03 and 12 viewed), `program-map/README.md`, page 07 as the model, `claude/writing-guide.md`, the glossary rows the design names. Spec numbers cited below (04 S49, S71; 05 S4, S6, S20, S26, S60, S99, S164; 06 S38, S94, S100, S196, S197; 08 S15, S64, S137, S139; 09 S157, S158; 10 S69; 13 S70, S119-S127, S147, S150) are the ones the design and code map name; the other drafts re-read those pages and own the exact cross-references in section 8. File names and line numbers are the code map's (tree 4bc44282c, 2026-12-23); re-check before a step starts.

Words (decision K): Binding Flow Editor / Flow Editor, connection, flow, Preview, Wait, open end, Action Library, Tidy, "current mode is ...". Select / clear / checkbox, never "tick". "The profile is running", never "Run" as a state.

---

# Binding Flow Editor and Action Library

Not built yet (BINDING-FLOW, to-do 249, tour list T30). Designed with the user on 2026-12-23, one question at a time. Design: `claude/plans/2026-12-23-binding-flow.md`; notes: `...binding-flow.notes.md`; code map: `...binding-flow-code-map.md`; approved pictures: `claude/plans/2026-12-23-binding-flow-pictures/final/` (13 pictures). Mapped against the code at 4bc44282c. Line numbers drift; re-check them before a step starts. Stage 1 is R1-R16 and R23, stage 2 is R17-R20, stage 3 is R21-R22 (design section 10); statements and gaps carry their stage.

## 1. Purpose

A binding today is a list of actions edited in a tree. The Binding Flow Editor makes a binding a set of boxes (controls, actions, outputs) joined by connections, saved in the profile, and gives it one window in which to build it and watch it work.

Parts, each owned once:

- the **connections** in the profile (format version 17), which replace every action list, with one memory per box, out points for value-changing boxes, numbered order, and loops only through the new **Wait** action;
- the **Binding Flow Editor** window: a Setup tree, a canvas with a lane per mode, and the Action Library's items docked at the side, drawn in the Device Mapping Editor's look;
- the **live layer** (the path a press took, lit while the profile is running) and **Preview** (the real engine with nothing sent, while the profile is stopped);
- the **Action Library** (ready-made actions and flows) and **flows** (saved groups of boxes, shared as `.gflow` files);
- the **logic checker** (hints that never block);
- the binding pages' **small pictures** (the tree editor goes) and the **ways in**;
- the **one-time converter** for files in the old layout.

The page also owns, as a set, the action declarations (the registry, R6), the Wait action and the Condition's "current mode is ..." test as new behaviour. The action pages (05) keep each action's own settings form.

## 2. Files

Paths start with `core/`, `actions/`, `app/`, `ui/` meaning `native/crates/<crate>/src/`; `qml/` is the repository's `qml/`.

**Existing owners the design extends (not copied)**

- Profile model, the one owner of what a binding is: `core/profile_model/library.rs` (268; `insert_action` 129, `remove_action` 162, `move_action` 179, `bind_behavior` 221), `actions.rs` (262; `child_ids`, `is_container`, `container_ids`, `clear_containers`, `child_behavior` 107, `reachable` 182), `inputs.rs` (317; `users_of` 235), `library_ops.rs` (1206; `shared_with` 282, `clone_action` 327, `open_draft` 474, `commit` 694, `binding_fingerprint` 444-455, `DRAFT_OUTDATED` 17), `load.rs` (`set_edit_lock` 184, `edits_locked` 189, `refuse_edit` 196), `mod.rs` (865), `modes.rs` (587-597, the mode-parent loop refusal: the precedent for the connection loop rule), `validity.rs` (291; the rules, one of seven partial kind lists).
- Profile file: `core/profile_xml.rs` (1352; `CURRENT_VERSION` 20, `READABLE_VERSIONS` 22 = 14, 15, 16, `read_root` 314, version gate 321). Version 17 is the connections shape.
- Engine: `core/wiring.rs` (16-20, `BUILD_DEPTH_LIMIT`, `MAX_HOPS`), `core/wiring/factory.rs` (479; `register` 135, `build` 302, `build_id` 353), `runtime.rs` (593; `Wiring::build` 112, `set_outputs` 400, `process_event` 541), `actions.rs` (347; trait `Action` 20-70, `ActionSequence::process` 103-112), `dispatch.rs` (652; 56-70 the Logical Device hop limit, 345-389 the path record), `callbacks.rs` (`path_actions` 151), `observe.rs` (152; `OBSERVERS` 53-58), `path_record.rs` (740), `state.rs` (`InputStateTable` 82, 290), `core/output.rs` (1472; `Outputs::recording` 1011, `recording_with_host` 1045, `HostRecorder` 600).
- Action kinds: each `actions/<kind>.rs` (27 kinds); containers lose their lists (`condition.rs`, `tempo.rs`, `chain.rs`, `double_tap.rs`, `split_axis.rs`, `merge_axis.rs`, `axis_delta.rs`, `hat_buttons.rs`, `smart_toggle.rs`, `dual_axis_deadzone.rs`) and their write hooks `actions/gmap_write/*`; value changers `response_curve.rs`, `axis_sensitivity.rs`; Wait copies the repeat rules of `macro_action.rs` (1156); `actions/validity.rs` (1399, too near the 1,500-line limit to take more).
- The other six partial kind lists the registry replaces: `core/usages.rs` `children_of` (162-200) and `leaf_actions` (279-290), `profile_model/actions.rs` `child_behavior` (107), the shown names in `actions/validity.rs` (602-617) and `core/binding_summary.rs` `action_name` (48), and `qml/action_kinds.js` lines 12-31 only (lines 33-255, the editors' control-API declarations, stay).
- Row text: `core/binding_summary.rs` (528; rewritten for connections, adds a small path per binding).
- Binding pages: `qml/DeviceBindingsPage.qml` (870), `KeyboardPage.qml` (584), `LogicalPage.qml` (797), `OscPage.qml` (1263), `qml/control_menu.js` (564; Add Action becomes Edit in Flow Editor), `ui/binding_pages/*` (`control_layout/pane.rs`, `state.rs`, `undo.rs`, `events.rs`, `hardware_layout.rs` 1155, `keyboard_layout.rs`, `logical_layout.rs`, `osc_layout/*`).
- Tree editor (removed): `qml/ActionPane.qml`, `ActionNode.qml`, `RootActionNode.qml`, `ActionDragDropArea.qml`, `InputItemBinding.qml`, `InputItemBindingConfigurationHeader.qml`, `InputConfiguration.qml`, `ActionSelector.qml`; `ui/action_tree_editors.rs`, `ui/profile_qml/action_tree.rs`, `ui/profile_qml/bindings.rs`, `core/action_tree.rs`. The 10 container settings forms (`action_plugins/{condition,tempo,double_tap,split_axis,axis_delta,dual_axis_deadzone,merge_axis,chain,smart_toggle,hat_buttons}/*Action.qml`) lose their child-list sections; the other 21 forms stay as they are.
- Edit lock and Undo: `app/profile_host.rs` (1356; `editing_locked` 259, 517-520), `ui/binding_catalog.rs` `EditLock`, `control_layout/traits.rs` 215-217 (the one existing pass, the OSC feedback steps), `qml/UndoBar.qml`. Program-driven scopes that stay as they are: `app/api_journal.rs`, the plugin Applier (`app/plugin_host/apply.rs`), Search's, Manage Modes' (`core/profile_model/modes.rs`).
- History and diffs: `core/history_profile.rs` (compare 267-298, `changes` 372), `core/profile_diff.rs` (333), `core/library_contents/canon.rs` (269-272), `app/profile_host.rs` `HistoryRecorder::record_save`.
- Insert plan and Before box: `core/device_pack/plan.rs` (`Plan` 32), `core/library_copy/plan.rs` (`plan_copy` 352, `copy` 571), `qml/LibraryBefore.qml` (215), `core/device_pack/files.rs` (176-183, new ids on import), `core/device_pack/undo.rs` (`undo_import` 78), `core/import_undo.rs`.
- Ways in: `qml/MainToolbar.qml` (213; Mapping Editor caption 169-170), `qml/main_commands.js` (125-141, Tools > Mapping), `theme/Gremlin/Menus/commands.js`, `qml/Main.qml` (87-89, 103-105, the toolbar width rule).
- Window pattern (patterns, not components): `qml/ToolWindowMemory.qml` (50), `qml/DialogDeviceMappingEditor.qml` (1052), `qml/VkbRigEditor.qml` (1272), `qml/rig_align.js`, `rig_hit.js`, `rig_find.js`, `rig_history.js`.
- Control API: `app/shell/data_calls*.rs`, `app/shell/path_calls.rs`, `native/crates/app/tests/data/action_ids.txt` (1086 lines; 25 ids go, each new id gets a line), `app/tests/action_guard.rs`, `control_api_guard.rs`.
- Glossary rows 95 (Preview), 146 (shared), 328 (Wire), 342 (Test now); Help `qml/help/device_bindings_actions.js` (rewritten) and `help/tools.js` (1460: too long to take the new entries).

**New owners (working names; the lead and the build agents fix them)**

- Action registry: one declaration per kind in each `actions/<kind>.rs`, one registry module, guard test in `native/crates/actions/tests/`.
- Connections in the profile model: new modules beside `library_ops.rs` (not inside it: 1206 lines), including the one Undo list for bindings and the loop rule.
- Layout (C6): a new core module, deterministic, tested without Qt.
- Logic checker (C8): a new core module (not `health.rs`, 1146 lines).
- Preview engine (C7): a new core module that builds `Wiring` with `Outputs::recording_with_host` and an `InputStateTable`, with its own observer registry.
- Action Library store (C9): items and flows, one file per item, `.gflow` read and write, in a folder beside the Device Library's (`app/library_wiring.rs` 718 names the Device Library's).
- Converter (C11): a new module and its window, with the old-layout detector (entry points: code map table L).
- UI: the Binding Flow Editor window and backend (`qml/`, `ui/src/`), the Action Library window (its own file: `WindowDeviceLibrary.qml` is 1269 lines), the conversion window; Help topics `qml/help/binding_flow_editor.js`, `action_library.js`; glossary rows from decision K.
- Type names carry a qualifier (`BoxConnection` or `FlowConnection`, not `Connection`): `os_win/src/pipe.rs:486`, `app/src/program_bus.rs:61` and `core/screen_saver/disabler.rs:90` already use the bare word.

Tests are listed by subject in section 11.

## 3. What it owns

| Data / state | Where | Who else may change it |
|---|---|---|
| Boxes and connections of every binding (box id, kind, settings, place; connection id, from box and point, to box, order; a binding's start with its numbered connections out) | the profile file, version 17, through the profile model | nobody: every edit is an operation on the profile model (add, remove, reorder a connection; add, delete, move a box; insert a flow), checked against the registry and the loop rule |
| A box's place (x, y), optional | on the box in the profile and inside each flow | the editor's move and Tidy only; skipped by History, `profile.diff`, the Library's same-configuration text and the draft fingerprint |
| The loop rule (a connection that would make a loop without a Wait box is refused) | the profile model's connection add; the run build checks again | nobody |
| The one Undo list for the person's own binding edits | the profile model; shown by the editor's Edit menu and status bar and by the binding pages' Undo bar | the editor and the pages use it; the program-driven scopes (control API `undo {scope: api}`, the plugin Applier, Search, Manage Modes) keep their own lists |
| The action registry (tag, shown name, heading, accepted inputs, connection points, changes-the-value, keeps-running-while-paused) | one declaration per kind in the kind's own file | the guard test fails on an undeclared kind or point |
| One run object per box and its memory | the engine (`Wiring`) | nobody |
| The reason record made connection-aware (boxes, connections taken, stops with reasons, step times) | `core/wiring/path_record.rs` | Trace's Path row, `binding.explain`, the live layer and Preview read it |
| Automatic places for unplaced boxes | the layout module | nobody; only Tidy asks again |
| Preview's own engine, mode, held states and "would send" list | the Preview module, in memory | nobody; nothing is saved |
| Logic hints | the checker, worked out when the connections change | nobody; never saved |
| Action Library items and flows (Built-in read-only; Mine; Imported) | one file per item in the Action Library's folder beside the Device Library's | the Action Library window and the docked panel |
| Converter state (the list of old files, the zip, the old-layout folder, the check results) | the conversion window and its module; one-time code | nobody |
| A binding page's small path of tags | `core/binding_summary.rs` | the pages only read it |

## 4. Entry points

| User action / trigger | Handler | Function(s) |
|---|---|---|
| Toolbar **Flow Editor** (beside Mapping Editor) (R16, J) | `qml/MainToolbar.qml` | opens or raises the Binding Flow Editor; a declared control-API action |
| Tools > Mapping > **Binding Flow Editor** and **Action Library**; the Command Palette finds them | `qml/main_commands.js`, `commands.js` | open or raise each window; declared actions |
| A binding row's right-click menu **Edit in Flow Editor** (replaces **Add Action**) on Device Bindings, Keyboard, Logical Device and OSC | `qml/control_menu.js` `standardMenu` | declared action, for example `bindings.row.editInFlow {row}` |
| Double-click or Enter on a binding row; **Edit in Flow** in the row's hover picture | the four pages' rows | the same action |
| A library item dropped on a binding row | the rows' drop area | opens the editor at that control with the item inserted (through the Before box when something is missing); one declared action with the item as argument (13 S125) |
| Press a control (profile running, or Preview) | the observer / Preview | the editor selects and filters to that control (press to find) |
| Setup tree: pick a control, **Find a control...**, **All / Bound / Not bound** | the editor's Setup panel | filters the canvas to one control or shows everything |
| Canvas gestures: draw, select, delete, reorder a connection; add, move, delete a box; drop a library item; a box's settings (its own action editor, OK / Cancel) | the editor | each a declared action; each wiring change is one named Undo step |
| Arrange menu: **Tidy Everything**, **Tidy Selection**, Align, Distribute, **Zoom to Selection**, Fit | the editor | the layout module and the editor's arrange code |
| Edit menu Undo / Redo (Ctrl+Z); the pages' Undo bar | the one Undo list | takes back or redoes the latest binding change from either window |
| Preview bar: start Preview (profile stopped); click a control box to press and release; an axis slider; held / not held for any control a Condition tests; mode picker; **Release all**; **Stop Preview** | the editor | the Preview engine; declared actions (R21) |
| **Save as Flow...** (selected boxes); **Import Flow...**; **Export Flow...**; inserting; drag and drop (library item to chart or control box; Setup control to an open end; selected boxes to **Mine**; a `.gflow` file to the library) | the editor, the Action Library window and the docked panel | the Action Library store; inserting goes through the Device Pack plan and the Before box; each drag is the same declared action as its button |
| Status bar hint count ("Hints: N") | the editor | goes through the hints one by one |
| First start of the new version with old-layout files | start-up steps (`app/shell/start_steps.rs`) | opens the conversion window: **Not Now**, **Save Zip and Convert**, then **Delete Old Files...** or **Keep Them** |
| Opening an old-layout file from elsewhere (a Device Pack on the desktop), or restoring an old History entry | the readers in code map table L (`profile_xml.rs` `read`, `device_zip/wires.rs`, `history/restore.rs`) | the converter's detector, then the same steps |
| Control API | `app/shell/*` | every gesture and way in is a declared action (13 S119-S127), with arguments for drags (13 S125); 25 old tree-editor ids go (BF-G12) |

## 5. Talks to

| Direction | Other subsystem | How |
|---|---|---|
| reads / writes | Profile model and file (page 04: S49 the edit lock, S71 shared actions, the format version) | boxes, connections and places; version 17; the one Undo list; the moving-boxes pass in the edit lock |
| reads | Action pages (page 05) | the registry replaces the kinds list; the Add Action menu (05 S4, S6), the pane (S20, S26), Reference's sharing (S60), unfinished actions (S99) and an action's input type (S164) change; the settings forms stay, ten without their child lists |
| calls | Run engine (page 06) | one run object per box; follows connections; Wait on the input thread's clock; the loop guard (S94) and a release after a mode change (S38) stay; the reason record (S196) and the binding counters (S197) |
| observes | Run observers (06, 13 S147) | one observer while the editor is open; Preview has its own registry so its presses never reach the counters or Session Record |
| builds | Output fakes (`Outputs::recording`, `HostRecorder`) | Preview only |
| calls | Device Pack plan and Before box (page 10 S69; 08 S64, S137, S139) | inserting a flow shows the same box from the same plan |
| calls | History (page 08 S15) | History skips places; the binding Undo list is separate from History |
| calls | Device Library (page 10) and Device Packs (page 08) | configurations and packs carry boxes, connections and places; they have no profile version, so the converter finds the old layout by its shape |
| reads | Modules, Claim and Module Setup (page 03) | the Claim gate is drawn read-only from setup; a double-click on it opens Module Setup |
| reads | Modes (page 04) | lanes and the Mode gate are drawn from the mode tree; a mode rename or delete reaches the Condition's "current mode is ..." list as it reaches Change Mode |
| calls | OSC Feedback (page 09 S157, S158) | a Feedback row names an action id; split boxes need the rule in BF-G11 |
| reads | Device Mapping Editor (page 07) | the look and patterns only; no shared components |
| calls | Control API (page 13 S119-S127, S147, S150) | every way in is a declared action; `binding.explain` and `profile.diff` follow the new shapes |
| calls | App shell (page 01) | toolbar, Tools menu, Command Palette, start-up steps, Help topics, Health (names a loaded loop without a Wait box), Search (reads connections) |
| calls | Glossary and Help | new rows (decision K) and topics |

## 6. Threads and timers

- The editor, the Action Library window, the conversion window and the pages run on the main (GUI) thread. Editing calls the profile model on the main thread.
- Run observers are called on the input thread with no lock held (06 S100). The editor's observer queues the reason record to the Qt thread through a channel (precedent: `app/test_mode/main_run.rs` `RunEvents`) and limits axis updates itself to Trace's axis rate (0.1-50 a second, default 10), because a path observer is today given every axis event (BF-G7).
- A `Wiring` is single-threaded and the record's notes are thread-local. Preview runs its own `Wiring` on the input thread while the profile is stopped (or on one thread started through `gremlin_core::threads`), with `run_due_timers` called on that thread; its timers use the real clock.
- Wait boxes are Run timers on the input thread's clock, as Macro's waits are (`macro_action.rs`); Preview's Wait loops use the same machinery on Preview's `Wiring`.
- Layout and the logic checker run when the connections change, not on every press. If either is slow on a large setup it moves off the main thread (to confirm in the build).
- The converter runs once, at start-up, before the main window opens a profile: it zips, converts and reads back file by file and reports progress. It does not run on the input thread.
- With no editor open and no Preview, no new timer or observer runs on the Run's input path: one check per event, as today (`observe.rs`).

## 7. Rule breaks

The rules: one owner per job, pieces declare their own references, no dead code, no temporary code without a removal plan, unreleased so no legacy readers, files under 1,500 lines, nothing skips a layer. Each row is what the design would break unless handled; section 10 carries the work.

| # | Rule | Where | What | Status |
|---|---|---|---|---|
| RB1 | One owner for the list of action kinds | seven partial lists today (section 2) | the registry must replace all seven; the guard test covers all seven | designed (R6, C2); gap BF-G10 |
| RB2 | One owner for a press's path | `dispatch.rs`, `path_record.rs` | the live layer and Preview must not copy the reason logic; the record is made connection-aware in its one owner | designed (G) |
| RB3 | One owner for the observer registry | `observe.rs` `static OBSERVERS` | Preview's presses would reach the binding counters and Session Record | gap BF-G6 |
| RB4 | One owner for Undo of binding edits | pages, API journal, plugin Applier | three more Undo lists exist than the design names | gap BF-G3 |
| RB5 | No temporary code | the converter and its old-layout fixtures | one-time code, tracked as an OT entry and `# ONE-TIME (OT-n)` comments; old-shape fixtures kept only for the converter's tests | designed (C11) |
| RB6 | Files under 1,500 lines | `library_ops.rs` 1206, `profile_host.rs` 1356, `output.rs` 1472, `actions/validity.rs` 1399, `profile_xml.rs` 1352, `health.rs` 1146, `OscPage.qml` 1263, `ControlTree.qml` 1202, `help/tools.js` 1460, `WindowDeviceLibrary.qml` 1269 | none can take the new code; each new owner is its own module or file | gap BF-G14 |
| RB7 | Words in code: "connection" is a type name elsewhere | `os_win/src/pipe.rs:486`, `program_bus.rs:61`, `disabler.rs:90` | new types carry a qualifier | gap BF-G13 |
| RB8 | Words on screen: no "tick"; "the profile is running" | `test_checkbox_words.py`; the approved pictures say "Create ticks" in the Before box | the box reads "Create the mode that is missing here" with a checkbox | gap BF-G15 |

## 8. Behaviour spec

(Written by the other drafts and merged by the lead. Six parts, in this order: 1. model and engine (connections, one memory per box, out points and order, Wait and loops, the Condition's mode test, action declarations; R1-R6, R8); 2. the editor window (R7, R9-R13: Setup tree, canvas, lanes, gates, places, layout, Arrange, edit lock, Undo); 3. the live layer and Preview (R14, R21); 4. the pages' small pictures and the ways in (R15, R16); 5. the Action Library, flows, the Before box, drag and drop (R17-R20) and the logic checker (R22); 6. the converter (R23). The frame adds no statement of its own.)

## 9. Questions for the user

None of these has an answer in the design. Each is in "Questions for the user" at the end of this draft, with options.

- **Q1** The control API's Undo of binding changes, the plugin Applier's and Search's stay separate lists (design correction 9). Is that the intent?
- **Q2** Where does the Action Library's folder live, and is it a new setting?
- **Q3** Does moving a box make an Undo step, and does each move mark the profile unsaved and write recovery copies?
- **Q4** When a shared Tempo or Smart Toggle becomes one box per place, which boxes does an OSC Feedback row cover?
- **Q5** How many Binding Flow Editor windows can be open?
- **Q6** What does starting the profile do while Preview is on?
- **Q7** Does Preview leave out a loaded loop without a Wait box, as the Run does?
- **Q8** What does a new Merge Axis do under one memory per box (today it is shared by default)?

## 10. Known gaps

All open at the start. Stage in brackets. Each is one open risk from the code map (finding numbers are the code map's).

- **BF-G1** [1] The 10 container forms (Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle, Hat Buttons) place the tree editor's own components for their child lists (`ActionNode`, `ActionDragDropArea`) and call the child-list functions behind them (`ui/action_editor_group_b_bridge.rs` `remove_action` and others). They lose those sections when the tree editor goes; their branches become the box's connection points. Counted in Stage 1 (finding 1; design correction 11).
- **BF-G2** [1] The old lists have about 90 program readers (29 actions, 30 core, 8 app, 23 ui), about 150 test text files and 29 binary `.gmap` / `.zip` packs, not the 54 / 49 / 97 first counted. The batch switches every one together with no bridge; Stage 1 is about 45-55 agents (finding 2; correction 1).
- **BF-G3** [1] "One Undo list for bindings" (R10) is only the person's own edits in the editor and the pages. Three other lists stay: the control API's journal (`app/api_journal.rs`, `undo {scope: api}`, 13 S70), the plugin Applier's Undo, and Search's and Manage Modes'. The spec for R10 and 13 S70 must say so (finding 3; correction 9). See Q1.
- **BF-G4** [1] The converter reads versions 14, 15 and 16 (`READABLE_VERSIONS`), not only 16. Map page 04 line 71 still says "version 15 ... reads 14 and 15" and is out of date (finding 4; correction 2).
- **BF-G5** [1] Device Packs and Library configurations carry no profile format version (`device_zip/wires.rs` 271-277; a pack label's format is the program's version, `device_pack/read.rs` 290-295). The converter finds the old layout by the list tags (finding 5; correction 3).
- **BF-G6** [1] One program-wide observer registry (`OBSERVERS`, `observe.rs` 53-58); every `Wiring` reports to it. While Preview runs, the binding counters (`binding_stats.rs` 152, 06 S197) and Session Record's input tap (`session_record.rs` 153, 278) would hear Preview's presses. Each wiring needs its own registry, the program's as the default (finding 6; correction 4; first slice 2).
- **BF-G7** [1] A path observer is given every axis event: `path_begin` builds a record for every event once any observer wants one (`dispatch.rs` 354); the rate check is only for the Path row's line (`path_row_due`, 361-382). The live layer needs its own axis-rate limit and a test (finding 7; correction 5).
- **BF-G8** [1] A box's place on the action element would change the draft fingerprint (`library_ops.rs` 444-455, `binding_fingerprint`), so moving a box while a settings editor is open would make OK fail with "This input was changed while its action editor was open." The place lives outside the fingerprinted text, or the fingerprint skips places (finding 8; correction 6; first slice 5).
- **BF-G9** [1] `qml/action_kinds.js` is more than the list of kinds: lines 33-255 hold the editors' declared control-API actions (`attach(item, type, specs, key)`, imported by 28 QML files). A form opened in the Binding Flow Editor must name that window's key, or the control API looks for it in the main window (finding 9; correction 7).
- **BF-G10** [1] The registry replaces seven partial lists, not three (section 2). The guard test covers all seven; `actions/validity.rs` (1399 lines) cannot take the Wait box's and the mode test's rules (finding 10; correction 8).
- **BF-G11** [1] Splitting a shared Tempo or Smart Toggle into one box per place changes OSC Feedback: today "on if any of them is on" works across every instance registered under one action id (`action_state::read`, 09 S157, S158), and Feedback rows name an action id (`app/osc_feedback.rs` 149, 370-372; the rows live in OSC's module file). The copies get new ids, so a row follows only the copy that kept the old id. The design says the row covers all copies; how is not decided (finding 11; correction 10). See Q4.
- **BF-G12** [1] 25 control-API action ids go with the tree editor (`bindings.action.delete/open`, `keyboard.action.*`, `logical.action.*`, `osc.action.*`, the four `*.row.addAction`, `editor.binding.move/remove`, `editor.node.*` (6), `editor.pane.*` (4), `editor.selector.add.action`; `action_ids.txt` says an id is removed only by a spec change). `bindings.move {parent, selector}` and the MCP `gremlin_bindings_move(parent, selector)` name a list position and need a decision on what they become (code map, table A carriers and Pages table).
- **BF-G13** [1] "Connection" is already a type name (`os_win/src/pipe.rs` 486, `program_bus.rs` 61, `disabler.rs` 90); new types carry a qualifier (nit 14).
- **BF-G14** [1] Files near the limit (RB6): each piece of new code needs its own file; `VkbRigEditor.qml` (1272) is a pattern, not a base (code map "Shared files" table, table D).
- **BF-G15** [1] The approved pictures say "Create ticks" in the Before box; on screen the word is a checkbox ("Create the mode that is missing here", after `LibraryBefore.qml` 194-197), and `test_checkbox_words.py` fails on "tick" (code map table K).
- **BF-G16** [1] Graph walks with no seen-set or depth: `action_analysis.rs` `extract_sequences` (146-200) and `usages.rs` `leaf_actions` (276-298). UNPROVEN (read, not run): a damaged file with a loop could hang the axis row's warnings (GUI thread, `ui/profile_qml/bindings.rs` 18) or overflow the stack in Search's binding text. The comment at `action_analysis.rs` 143-145 says "the loader leaves such actions out"; no such code was found (nit 13; first slice 3).
- **BF-G17** [1] The tree editor's loop guard (`core/action_tree.rs` `reaches`, 717-739, 761: "Moving action {moved} there would put it inside itself") goes with the tree; the profile model has no guard (`insert_action` checks nothing). The connection rule must be in the model before the tree goes (nit 12).
- **BF-G18** [1] One box with several connections in (A.2) needs shared ownership. Children are `Box<dyn Action>` and every trait method (`waits_for_end`, `reset`, `work_out_centred`) recurses through them, so a Wait loop would recurse forever unless these walk a graph with a seen-set. `path_actions` copies a shared child once per path, so a graph with many joins grows fast (table A, risks).
- **BF-G19** [1] History's compare keeps every attribute except `id` (`history_profile.rs` 267-298), `profile.diff` skips only `id` (`profile_diff.rs` 333), the Library's same-configuration text includes attributes (`canon.rs` 269-272): each must skip places, each with its own test (decision E; first slice 5).
- **BF-G20** [1] Two layout stores: Device Bindings' row layout (groups, order, names) is saved with File > Save Profile in the module files (`core/held_layouts.rs`, `load.rs` 173) while box places go in the profile. Each box move calls `note_edit`, so the profile shows unsaved changes and recovery copies are written (table E, risks). See Q3.
- **BF-G21** [1] A mode rename or delete must reach the Condition's "current mode is ..." list as it reaches Change Mode (`profile_model/actions.rs` 143 `rename_target_modes`, 161 `rename_named_value`; `app/api_journal.rs` `follow_mode`, `forget_mode`) (table B).
- **BF-G22** [1] Merge Axis is "Reuse by default" when added (`profile_model/validity.rs` 235-241); under A.2 that becomes one box with several connections in. The spec must say what a new Merge Axis does (table C, risks). See Q8.
- **BF-G23** [3] Preview needs a build-only wiring: `start_run` (`app/test_mode/engine_run.rs` 104-200) bundles the build with the Run's side effects (`action_state::clear`, module reload, keep-alive, OSC reload, scripts, sinks, trace tap). A builder error fails the whole build (`factory.rs` 310-315), so Preview needs the same per-box "left out" rule as the Run (table H). See Q7.
- **BF-G24** [3] Global state Preview can touch: `action_state` `REGISTRY` (cleared only at Run start and Stop) and `macro_action.rs` 622 `PLAYING` (a count across all threads; what waits on it was not checked, UNPROVEN). A Preview macro could hold up a later Run's Stop. Needs a check and a test (table H).
- **BF-G25** [3] `output.rs` is 1472 lines; Preview's fakes must not add to it (table H).
- **BF-G26** [1] The live layer's thread hand-off: no ui-crate observer exists today (the only ones are `binding_stats.rs` 275 and `session_record.rs` 278); the editor needs a queued hand-off to the Qt thread (table G).
- **BF-G27** [1] `BindingId.n` (`observe.rs` 151, a binding's place among its input's bindings) is what `bindings.stats` reports by; connections must keep it stable (table G).
- **BF-G28** [2] `WindowDeviceLibrary.qml` is 1269 lines, so the Action Library window is its own file (the drop-a-file pattern is at `WindowDeviceLibrary.qml` 1173); the Action Library's folder has no setting yet (`app/library_wiring.rs` 718 is the Device Library's). See Q2.
- **BF-G29** [1] `ControlTree.qml` (1202 lines) has no double-click or Enter handler today; the row ways in add both (table J).
- **BF-G30** [1] About 150 text fixtures and 29 binary packs hold the old layout. The converter itself converts the test data at build time; old-shape fixtures stay only for the converter's tests (design section 9).
- **BF-G31** [1] Map line 04:71 and the Python-era rows of section 3 on several pages still name `gremlin/*.py` owners; the pages the design changes (01, 04, 05, 06, 08, 13) are brought to the Rust owners as they are touched (code map "Not checked").
- **BF-G32** [1] Not checked in the code map, carried until read: whether today's editors let you share a nested action through the UI (only Reference's `library.adopt`, `ui/action_editor_backend/reference.rs` 400, was seen, not traced); the behaviour and QML tests were not run; the 13 pictures were listed there, not viewed (the picture compare before install covers the look).

## 11. Size and test coverage

Not built, so nothing is counted yet. The tests the design calls for (design section 9), by subject. Each engine test must fail on today's code. The statements' own test tags are filled at the merge.

- **Model:** connections round-trip through the file at version 17; the loop rule (refused without a Wait box, allowed with one); sharing; users of a box; places saved and skipped by History's comparison, `profile.diff`, the Library's same-configuration text and the draft fingerprint; the edit lock (refused while the profile is running, moves pass).
- **Engine:** one memory per box (two controls flip one Smart Toggle); order on one point; out points carry the changed value; Wait loops on the fake clock (rounds, while held, until pressed again, a press while it runs, Stop ends it, a mode change doesn't); the mode test; a loaded loop without a Wait box leaves out only those boxes.
- **Registry:** the guard test (an undeclared kind or point; all seven lists).
- **Reason record and live layer:** a press records boxes and connections; the observer hears it; the axis rate limits updates.
- **Preview:** nothing reaches the real outputs (the fakes record); hand states drive Conditions; Change Mode and Pause stay inside Preview; its presses never reach the binding counters or Session Record.
- **Converter:** every old fixture converts and reads back with the same controls, actions and outputs; shared stateful actions split per place; the zip holds the originals; a failing file stays old; Delete Old Files removes only the old-layout folder; versions 14, 15 and 16 convert; a Device Pack or configuration is found by its shape.
- **Pages:** small paths from the binding summary; **Edit in Flow Editor** on all four pages; the tree editor gone (no dead code; the 25 ids gone from `action_ids.txt`).
- **Library and flows:** save, insert, import, export; the Before box choices; one Undo for an insert; every drag the same declared action as its button.
- **Checker:** each hint on a small fixture; none blocks saving, running or Preview.
- **End to end and pictures:** the editor opened through the control API on a test copy; screenshots compared with the 13 approved pictures before any install; the test data converted by the converter itself.
- Guards that must keep passing or be updated: `test_program_map_covers_files.py` (each new file on the map), `test_spec_line.py`, `test_file_sizes.py`, `test_checkbox_words.py`, `test_naming_rule.py`, `native/crates/app/tests/action_guard.rs` and `control_api_guard.rs`, `window_audit.rs`, `test_list_pages_alike.py` (changes: ActionPane no longer on every page), `test_temporary_code.py`.

## 12. Review (user, 2026-12-23)

The user decided one question at a time on 2026-12-23 and approved the pictures ("the images are approved"). The rows below are the user's words from the notes where the notes have them. Where a decision and a section 8 statement disagree, the decision wins. Section 8 is not approved yet; nothing is built before the user's word (the separate "New features" batch).

**D-BINDING-FLOW** (to-do 249; design `claude/plans/2026-12-23-binding-flow.md`; user, 2026-12-23):

| Letter | Decision (the user's choice, in their words where the notes have them) | Rejected |
|---|---|---|
| A (A.1) | "lets go with a, this still allow profiles etc, correct?" One way: connections replace the lists everywhere, switched in one batch, no bridge. Profiles stay; only how actions connect inside them changes. Earlier: "I dont want to be bound by my design if I will loose functionality in this case ... backwards compatibilty is not a concern, this program is unreleased." | a bridge (TMP-n); both models for good |
| A.2 | a): a box with several connections in runs each time any connection brings it something, with that connection's value; one live object, one memory; separate memories mean two boxes; "both at once" stays a Condition with All | a memory per incoming connection; wait-for-all joins |
| A.3 | a): value-changing boxes (Response Curve, Axis Sensitivity) get an out point; connections leaving one point run in a numbered order the user can change | a shared value along a point; no order |
| A.4 | "why not option b?", then b): loops only through a Wait box, in the first build; a connection that would make a loop without a Wait box is refused as drawn; a file holding one still loads, Health names it, the Run leaves those boxes out | refuse all loops; any loop with a step cap |
| A.5 | a): Wait has a wait time of at least 10 ms and a repeat setting copied from Macro (while held, a set number of rounds, until pressed again); stopping the profile ends every loop at once; a Condition in the loop can end it early; a mode change doesn't | while held only; a mode change stops loops |
| A.6 | a): a press while a loop runs copies Macro: ignored while held; stops it for until-pressed-again; queued for a set number of rounds | restart; ignore all |
| B | a): mode stays where a binding lives (a lane with a drawn Mode gate: active / inherited from ... / not active); Claim and Pause are drawn read-only gates; none saved as boxes; the Condition gains "current mode is ..." (several modes with Any); inheritance as today | no mode test; mode as a saved box |
| C | a): each kind declares itself once in its own file; one registry feeds the run, the rules, the palette, menus, Help, Health and the summary; a guard test fails on an undeclared kind | one central table; a fourth partial list |
| D | "so why not its own window? its own window seems better here, so it can be moved and other functions of the program can be accessed while you are working on it." The Binding Flow Editor is its own window on the 26-window pattern | a page; a switch in Device Bindings |
| E | a): an optional place (x, y) on each box, in the profile and inside flows; written once a box is moved; unplaced boxes laid out automatically; History skips places. On sharing: "id like to copy it in, inherhit it. so a" (flows are copied in) | a layout file beside the profile; per PC |
| E.2 | E.2.1 a): a flow holds the selected boxes and connections with an open end where a connection came in from outside; controls are never in a flow. E.2.2 a): inserting shows the Device Library's Before box from the same plan; Cancel changes nothing; one Undo takes the insert back; "if it doesnt have the item that is missing, can it just be listed in red?" (leave it as it is). E.2.3: "the library has actions, flows etc evething for the wiring. the flow chart has these items docked so it can be dragged onto the flow chart. the library has more information and discussion etc. thats the big picture"; and "Im also thinking we can do a drag and drop? this would limit button clicks and menus." | linked flows; whole bindings only; insert with no questions; a pop-out panel |
| F.1 | a): wiring changes take effect at once, one named Undo step each; Undo / Redo in the Edit menu (Ctrl+Z); the status bar names the last change; a box's settings open in that action's own editor with OK / Cancel | a chart-wide draft with Apply; settings on the box |
| F.2 | a): one Undo list for bindings, owned by the profile model, used by the editor and the Device Bindings pages | a list per window; no Undo in Flow |
| F.3 | b): while the profile is running the editor follows 04 S49 (look, pick, filter, press and see the path lit), plus boxes can be moved and the view tidied; one line added to 04 S49 (approved) | strict S49; edits waiting for the next start |
| Pages | "im thinking that we can have small graphical repersentation of the bindings and if we need to edit them it will open the flow chart editor. so maybe small tags inline on the rows, simple illistrations?" Decided a): rows show small pictures, editing is in the Flow Editor, the tree editor is removed, the 31 settings forms stay | the chart inside each page; keeping both editors |
| G | a): one observer while the editor is open; the reason record made connection-aware; the last press lit and fading after 2 s; a stop shown with its reason; axis values at Trace's axis rate; a step's time on hover; the end-to-end time in the status bar | step times always shown; lights only |
| Name | "so Binding Flow Editor then" (toolbar caption Flow Editor) | Flow Map Editor; Binding Flow |
| H | a): Preview is the real engine with output fakes while the profile is stopped. "the dry run should allow me to test the logic yes? not necesarly the input [hardware] and output [vjoy for example]. but I should be able to work the logic yes?" The user drives inputs by hand; its own mode; a "would send" list | the explainer's what-would-run; the real Run muted |
| Look | "did you already save this image as the style that we are to build this from?" The approved look is `flow-dme-style.png` (the Device Mapping Editor's frame, chip-shaped boxes, light connections, dashed drawn gates) | the concept-style pictures |
| I | a): automatic left-to-right layout per mode lane; Tidy Everything / Tidy Selection; Align, Distribute, Zoom to Selection / Fit; simplified chips when zoomed out; off-screen boxes not drawn; press to find | a fixed row per control; no automatic layout |
| J | a): toolbar Flow Editor; Tools > Mapping > Binding Flow Editor and Action Library; the row menu's Edit in Flow Editor; double-click or Enter; drop a library item on a row; each a declared control-API action | fewer ways in; no toolbar button |
| K | a): the words in the first list of this draft; a line between boxes is a connection ("link" is taken by Link... / Linked; "wire" is the wiring layer's code word); Preview follows the Sensitivity window; a spec page 16 plus changes on 01, 04, 05, 06, 08, 13 | "link", "wire", "Dry run", "Flow Map Editor" |
| Helper | b): the logic checker: "it doesnt stop anything just gives hints. we will build a later once we have a better feel for what we are creating." (the guided builder is later) | a guided builder now; a "what fires when" table; hover explanations |
| L | first "b", then "lets do a actually": a) the one-time converter. Refined: "I recommedn in the converter we gather them up and put them into a zip file the user chooses to save. incase they want to go back to an older version. once that is done and all is verifed as converted sucesfully the user has a choice to delete the old unecessary files". Approved: "both approved. dont build yet." Three stages | no converter; a second reader for good; one build; two stages |

Corrections from the code map, folded in 2026-12-23 ("they seem to be technical and not behavior based", then "a" to questions 14-18): the 11 findings of design section 12, carried here as BF-G1 to BF-G11 where they leave work open.

| Q | Decision |
|---|---|
| Section 9 | open: Q1-Q8 wait for the user's answers |

---

# Proposals for the user (not written into any statement)

You said the screens are works in progress and variance from the pictures is fine. These are places where something could be better; none is in the statements.

1. **Moving boxes while the profile is running (F.3) and "unsaved changes".** Every drag step marks the profile unsaved and writes recovery copies (BF-G20). Proposal: a move is saved with the next ordinary save and makes no recovery copy by itself; the spec says only that places never reach History. Why: a person dragging a box for a minute should not produce dozens of recovery copies. (This is also Q3.)
2. **Names for the window.** The window is "Binding Flow Editor", the toolbar says "Flow Editor", the row menu says "Edit in Flow Editor", and the notes also say "Flow window". Proposal: Help and the glossary list the first three together once and no text uses "Flow window". Why: one more variant in a message would read as a different window.
3. **Hint count.** Hints stay in the editor's status bar. Proposal: do not add a hint badge to the toolbar button. Why: Health already counts broken outputs there, and a second badge would crowd the toolbar's width rule (`Main.qml` 87-105).
4. **Zoomed-out gates (picture 07).** The picture merges a path's gates into one dashed "Mode · Claim" chip. Proposal: the spec says only that gates stay dashed and read-only at every zoom, and leaves the merge to the build and the picture compare.
5. **Conversion window text.** "Not Now" leaves every old-layout profile unopenable until converted (picture 12 says so in a small line). Proposal: say it in the main sentence ("These files can't be opened until they are converted"), so a person with many profiles isn't surprised that none opens. Words only.
6. **Wait and Macro words.** Wait copies Macro's repeat rules. Proposal: Wait's settings form uses Macro's exact wording for the three repeat choices, and the glossary lists them once. Why: the same rule in two sets of words invites a bug report.
7. **Fits filter.** Picture 03 shows the docked library fixed to "Fits: Button 3 (a button)". Proposal: a one-click way to switch Fits off, so a flow written for an axis can still be found while a button is selected.
8. **One editor window.** Proposal: one window for the whole program; opening it again raises it and filters to the new control (see Q5).
9. **Merge Axis.** Proposal: a new Merge Axis is always its own box; sharing is drawn as a second connection (see Q8). Why: today's "Reuse by default" hides the sharing the chart is meant to show.
10. **Page 16 and the README.** The README table gets one row at the merge; its S, Q and gap counts and the "open gaps" definition (open gaps only) apply, so the 32 gaps above count as open.

# Questions for the user

Only real gaps the design leaves open. Option a) is recommended.

1. **Other Undo lists (BF-G3).** The design makes one list for the person's own binding edits (the editor and the pages) and leaves the control API's `undo {scope: api}`, the plugin Applier's Undo, Search's and Manage Modes' as they are (13 S70 unchanged).
   - a) Keep them separate, as designed. Why: they take back changes made by programs and other windows, not by the person at the editor; merging would let Ctrl+Z undo a plugin's write.
   - b) Make the API's and the plugin's changes steps in the one list as well. Why not: it changes 13 S70 and the plugin Applier.

2. **The Action Library's folder (BF-G28).** The design says "its own folder beside the Device Library's".
   - a) No new setting: a folder named "Action Library" next to the Device Library folder, moving with it. Why: one place to back up, nothing new in Options.
   - b) A new setting with its own folder picker in Options. Why: more control, one more setting to keep.

3. **Moving a box while the profile is running (BF-G20).**
   - a) A move is not an Undo step and makes no recovery copy by itself; it is saved with the next save. Why: a move is not a change in behaviour.
   - b) Each move is one Undo step like every other change, and Undo while running is refused except for moves. Why: a mis-drag should be undoable; the cost is many steps in the list.

4. **OSC Feedback after the converter splits a shared Tempo or Smart Toggle (BF-G11).**
   - a) A Feedback row that named the action covers all its copies and is on when any is on, as today (the design's correction 10); the converter rewrites the row to name every copy.
   - b) The row names only the copy that kept the old id; the conversion report says so and the person re-picks. Why not: a silent loss of behaviour.

5. **How many editor windows.**
   - a) One: opening again raises it and filters to the new control. Why: one Undo list, one live layer, one observer.
   - b) Several, one per control. Why not: two windows editing one profile double the observer and layout work.

6. **Starting the profile while Preview is on.** The design says Preview works only while the profile is stopped.
   - a) Starting the profile ends Preview first; the status bar says "Preview stopped: the profile is running". Why: nothing is lost; Preview's state isn't saved.
   - b) Refuse the start until Preview is stopped. Why not: it blocks the program's main action.

7. **A loaded loop without a Wait box (BF-G23).** Health names it and the Run leaves those boxes out. Should Preview?
   - a) Yes, the same rule, shown in Preview's list as "not in Preview: a loop without Wait". Why: Preview is the Run's engine with fakes, so it follows the Run's rules.
   - b) Preview refuses to start until the loop is fixed.

8. **A new Merge Axis (BF-G22).** Today it is shared by default; under one memory per box that means one box fed by two controls.
   - a) Each new Merge Axis is its own box; sharing is a connection the person draws. Why: the chart shows the sharing instead of hiding it.
   - b) Keep "reuse by default" and draw the shared box.

# Tests the statements need

One line each; the section 8 drafts add the exact statement names.

- A connection round-trips through the file at version 17, with its order, points and places.
- A connection that would make a loop without a Wait box is refused; with a Wait box it is allowed.
- A loaded loop without a Wait box loads, Health names it, and only those boxes are left out of the Run (and of Preview, if Q7 is a).
- Two controls connected to one Smart Toggle flip one memory (fails on today's per-place memory).
- Connections leaving one point run in their numbered order, and the order can be changed.
- A Response Curve's changed value goes only along its out point's connections.
- Wait: rounds, while held, until pressed again, a press while it runs, Stop ends it, a mode change doesn't (on the fake clock).
- The Condition's "current mode is ..." with several modes and Any; it follows a mode rename and delete.
- The registry guard fails on an undeclared kind, an undeclared point, or a mismatch in any of the seven lists.
- Moving a box while the profile is running passes the edit lock; any other edit is refused; moving a box never makes an open settings editor's OK fail.
- A box's place is skipped by History, `profile.diff`, the Library's same-configuration text and the draft fingerprint.
- One Undo list serves the editor and the four pages; the API's, Applier's, Search's and Manage Modes' lists are unchanged.
- The reason record names the boxes and connections taken, the stop and its reason, and step times; the live layer's axis updates follow Trace's axis rate.
- Preview's presses never reach the real outputs, the binding counters or Session Record; Change Mode and Pause stay inside Preview; script bindings are listed as not in Preview.
- The layout is deterministic and puts unplaced boxes left to right per lane; Tidy changes only unplaced or selected boxes.
- Inserting a flow shows the Before box from the same plan, adds copies with new ids, replaces nothing, and one Undo takes it all back.
- Save as Flow, Import Flow, Export Flow and the `.gflow` file round-trip; an open end appears where a connection came in from outside.
- Every drag does the same declared action as its button (13 S125).
- Each of the four logic hints fires on a small fixture and none blocks saving, running or Preview.
- The binding summary gives a plain binding's chip as today and a small path of tags for any other, including forks, joins and repeats.
- **Edit in Flow Editor** is on the shared row menu of all four pages; the tree editor files and the 25 ids are gone.
- The converter converts every old fixture (versions 14, 15, 16; packs and configurations by shape) and reads each back with the same controls, actions and outputs; the zip holds the originals; a failing file stays old; Delete Old Files removes only the old-layout folder; OSC Feedback follows the split boxes.
- End to end: the editor opens through the control API on a test copy, and its screenshots match the 13 approved pictures before any install.
