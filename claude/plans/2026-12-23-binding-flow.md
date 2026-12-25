# BINDING-FLOW: the Binding Flow Editor (design)

To-do 249 (tour list T30). Designed with the user on 2026-12-23, one question at a time; every decision is the
user's. Working notes (the full trail, findings with file references, rejected options):
[2026-12-23-binding-flow.notes.md](2026-12-23-binding-flow.notes.md). Pictures:
[2026-12-23-binding-flow-pictures/](2026-12-23-binding-flow-pictures/).

**Status:** designed and approved, pictures approved (the user, 2026-12-23: "the images are approved"), corrected
against the code (section 12); not built. Building waits for the user's word, in the separate "New features" batch, in
three stages (section 10), after the spec pages (page 16 and the changes) are written and approved.

**Spec questions and answers (keep; we come back to them):** [../drafts/2026-12-23-binding-flow/QUESTIONS.md](../drafts/2026-12-23-binding-flow/QUESTIONS.md): the 84 questions and 64 proposals from the ten spec drafts and the Opus check, each proposal with what it changes, its cost and the lead's reason, and the user's FINAL answers (2026-12-23: all as recommended; 8 a, retire the Reference action; 51, the Before box only when a choice is needed; 37 proposals taken, 16 not). The drafts themselves: [../drafts/2026-12-23-binding-flow/](../drafts/2026-12-23-binding-flow/).

**Design at a glance:** bindings stop being lists of actions and become a graph of boxes joined by **connections**,
saved in the profile. A new window, the **Binding Flow Editor** (toolbar **Flow Editor**), is the one place to edit
them, drawn in the Device Mapping Editor's look; the binding pages show small pictures of each binding and open the
editor to change it. A standalone **Action Library** holds ready-made actions and **flows** (saved groups of boxes),
docked in the editor for drag and drop. While the profile runs the editor lights the path each press takes; while it
is stopped, **Preview** runs the real engine with fake outputs so the logic can be worked by hand. A **logic checker**
gives hints. A one-time converter moves existing files to the new layout, zipping the originals.

## 1. Problem and motivation

A binding today is a tree of actions edited in a list (Device Bindings' tree editor). It is hard to see what a
control really does: which branch a press takes, where a Tempo or a Condition splits, what an action shared between
controls means, why a press did nothing. The user wants to **build bindings visually and watch them work, as one
tool**: see the flow, change a box, see the result at once; and to test the logic without the hardware or vJoy.

## 2. Goals and non-goals

Goals:

- One graphical editor for all bindings, filling its own window: a foldable setup tree, a canvas showing everything
  or one control, movable boxes, selectable and deletable connections, actions placed from a docked library.
- Full editing through the existing per-action editors and one Undo list.
- A live view while running (the path a press took, where it stopped and why, values and times) and **Preview** while
  stopped (press by hand, nothing sent).
- Ready-made actions and flows in an Action Library, shareable as files.
- Hints about likely mistakes that never block.
- Existing profiles keep working after a one-time, checked conversion.

Non-goals (section 11 has the full list and why): a guided builder (later), flows that stay linked to their source,
loops without a Wait box, editing while running (except moving boxes), compatibility readers kept for good.

## 3. Current state (what the code does today)

- **Bindings are trees of library actions.** The profile keeps every action once in its action library; a
  container's lists (Condition true / false, Chain steps, Tempo short / long, …) hold action ids
  (`core/src/profile_model/library.rs`, about line 141). Actions can already be shared, nested ones too
  (`actions.rs::reachable` with a seen-set, actions.rs:182-199; `inputs.rs::users_of`, inputs.rs:234-240;
  `library_ops.rs::shared_with`, library_ops.rs:282-309; glossary row 146, spec 04 S71).
- **A shared action has a memory per place.** The run builds a fresh run object for every reference
  (`wiring/factory.rs` `build_id`, 353-385; `build`, 302-329); upstream develop does the same (functors per place).
- **No loop guard.** A loop stops the build at depth 64 (`wiring.rs:16-17`, factory.rs:310-315) and fails the whole
  Wiring build (`wiring/runtime.rs:212-214`). The Logical Device cuts a loop between controls after 8 sends
  (`MAX_HOPS`, wiring.rs:19-20; 06 S94).
- **A list passes one value along in order** (`ActionSequence::process`, `wiring/actions.rs:103-112`); Response Curve
  and Axis Sensitivity change it for the actions after them.
- **No single list of action kinds:** the run factory (`factory.rs:135`), the profile model's rules
  (`profile_model/validity.rs:224-231`) and `qml/action_kinds.js` each hold part.
- **Editing:** Device Bindings edits an action in a draft and commits on OK (`ui/src/binding_pages/control_layout/
  pane.rs:25-29, 93-100`); each page keeps its own Undo list (`control_layout/state.rs:40, 97-98`); History records
  whole saves, comparing them item by item (`history_profile` `record_save` / `changes`); window places are not
  recorded (08 S15).
- **The edit lock:** one owner (ProfileHost's `editing_locked`, `profile_model/load.rs:178-190`); nothing saved in the
  profile can be edited while a Run goes (04 S49); the OSC page's feedback steps are the one pass
  (`control_layout/traits.rs:215-217`).
- **The live path:** the reason record (`wiring/path_record.rs`; 06 S196, 13 S147) is built for Trace's Path row,
  for `binding.explain` and for any observer that wants it; observers run on the input thread and cost one check per
  event when none listens (`wiring/observe.rs`); axis lines follow Trace's axis rate, 0.1-50 a second, default 10
  (`core/src/trace.rs:87-90`). The record is flat (names, no boxes or connections).
- **A Run-free engine is already possible:** `Wiring::build` (runtime.rs:108-114), `Outputs::recording()` and
  `HostRecorder` (`core/src/output.rs:1-9, 574-700`), `InputStateTable` (`wiring/state.rs:82, 290`); the tests run
  bindings this way (`wiring/tests/context.rs:151-157`).
- **Pages and windows:** the four binding pages (Device Bindings, Keyboard, Logical Device, OSC) share one tree editor
  (ActionPane, ActionNode, RootActionNode, ActionDragDropArea, InputItemBinding, InputItemBindingConfigurationHeader,
  about 1,470 QML lines) and one right-click menu (`qml/control_menu.js`). The row text has one owner
  (`core/src/binding_summary.rs`). 26 tool windows share `qml/ToolWindowMemory.qml`; the Device Mapping Editor is a
  canvas editor in its own window with chips, layers, align / distribute, drag-to-select, zoom to selection and press
  to find (`qml/VkbRigEditor.qml`, `rig_*.js`), but nothing lays boxes out automatically.
- **Bringing bindings in:** the Device Library's Copy and Restore warn and ask from one plan (10 S69;
  `core/src/device_pack/plan.rs:33`; `qml/LibraryBefore.qml`, "Send them to", Create ticks).
- **The profile file** carries a format version (now 16) and refuses unreadable versions
  (`core/src/profile_xml.rs:20, 314-327`).

## 4. Requirements

Stage in brackets (section 10). Priorities: all (must) unless marked.

**Model and engine**

- [R1] **Connections replace lists** [1] — A binding is boxes (controls, actions, outputs) joined by connections, saved
  in the profile (format version 17). Every reader of the old lists moves to connections in one batch.
- [R2] **One box, one memory** [1] — A box with several connections in is one live object; it runs each time any
  connection brings it something, with that connection's value. Separate memories mean two boxes.
- [R3] **Out points and order** [1] — Value-changing boxes (Response Curve, Axis Sensitivity) get an out point and
  pass the changed value only along their own connections; connections leaving one point run in a numbered order the
  user can change.
- [R4] **Loops only through a Wait box** [1] — A connection that would make a loop without a Wait box in it is
  refused as drawn. The new **Wait** action (at least 10 ms) repeats while held / a set number of rounds / until
  pressed again; a press while it runs follows Macro's rules; stopping the profile ends every loop; a mode change
  doesn't. A file that somehow holds a loop without a Wait box still loads: Health names it and the Run leaves those
  boxes out.
- [R5] **Mode test** [1] — The Condition box can test "current mode is …" (several modes with Any).
- [R6] **Action declarations** [1] — Each action kind declares itself once in its own file (tag, shown name, heading,
  accepted inputs, connection points, changes-the-value, keeps-running-while-paused); one registry feeds the run, the
  rules, the palette, menus, Help, Health and the summary; a guard test fails on an undeclared kind.

**The editor**

- [R7] **Its own window** [1] — The Binding Flow Editor, built like the other tool windows, in the approved look
  (section 5, C5); a Setup tree (left), the canvas with rulers and mode lanes, the Action Library's items docked
  (right), a status bar.
- [R8] **Mode, claim, pause** [1] — Modes are lanes with a drawn Mode gate (active / inherited from … / not active);
  Claim and Pause are drawn, read-only gates; none are saved boxes. Inheritance and its override are as today.
- [R9] **Editing** [1] — Wiring changes take effect at once, one named Undo step each (Edit menu, Ctrl+Z, the last
  change in the status bar); a box's settings open in that action's own editor with OK / Cancel.
- [R10] **One Undo list** [1] — The profile model owns one Undo list for bindings, used by the editor and the binding
  pages.
- [R11] **While running** [1] — Looking, picking, filtering and pressing work; nothing saved changes, except moving
  boxes and tidying the view (one line added to 04 S49). The library's rows are greyed.
- [R12] **Places** [1] — A box's place is saved on the box (in the profile and inside flows) once it is moved; History
  skips places; unplaced boxes are laid out automatically.
- [R13] **Layout and drawing** [1] — Automatic left-to-right layout per mode lane; Arrange: Tidy Everything / Tidy
  Selection, Align, Distribute, Zoom to Selection / Fit; simplified chips when zoomed out; off-screen boxes not
  drawn; press to find.
- [R14] **Live layer** [1] — While running and the editor is open: the last press lit (fading after 2 s), a stop
  with its reason, axis values on lit connections at Trace's axis rate, a step's time on hover, the end-to-end time in
  the status bar, all from the one reason record made connection-aware.

**Pages and ways in**

- [R15] **Small pictures on the rows** [1] — The four binding pages show a plain binding's output chip as today and
  any other binding as a small path of tags (forks, joins, ↺ repeats), from the binding summary; hovering shows a small
  chart; the tree editor is removed; the 31 per-action settings forms stay.
- [R16] **Ways in** [1] — Toolbar **Flow Editor**; Tools › Mapping › Binding Flow Editor and Action Library; the row
  menu's **Edit in Flow Editor** (replacing Add Action); double-click or Enter on a row; dropping a library item on a
  row opens the editor there with the item inserted. Each is a declared control-API action.

**Library and flows**

- [R17] **Action Library** [2] — A standalone window with ready-made actions and flows, Built-in / Mine / Imported,
  Simple / Advanced, Fits, and for each item what it does, where to use it, how it flows and the settings to change;
  the same items docked in the editor; one file per item in its own folder beside the Device Library's.
- [R18] **Flows** [2] — Save as Flow… (selected boxes and connections, with places, and an open end where a
  connection came in from outside); Import Flow… / Export Flow… (`.gflow`); inserting copies with new ids.
- [R19] **Before you insert** [2] — Inserting shows the Device Library's box from the same plan (Send them to, Create,
  leave as it is shown red); Cancel changes nothing; one Undo takes the insert back; nothing is replaced.
- [R20] **Drag and drop** [2] — Library item → chart or onto a control's box (inserted and connected); Setup control
  → an open end; selected boxes → the library's Mine (saved as a flow); a `.gflow` file → the library (imported);
  every drag the same action as its button (13 S125). (should) A starter set of built-ins (section 10).

**Preview and hints**

- [R21] **Preview** [3] — While the profile is stopped: the real engine built on its own with fake outputs; press by
  hand, set any control a Condition tests (connected or not), pick the mode, see a "would send" list; nothing leaves
  the program; Change Mode and Pause act on Preview only; script bindings listed as not in Preview.
- [R22] **Logic checker** [3] — Hints that never block: a Condition with nothing on false, a timing box fed by two
  controls, two controls setting one output, a box nothing reaches; a count in the status bar.

**Existing files**

- [R23] **Converter** [1] — At the first start of the new version, a window lists every old-layout profile, Device
  Library configuration and recovery copy; the user picks where the zip of the originals goes (required); each file is
  converted and read back (the same controls, actions and outputs); the user may then delete the old files or keep
  them. History entries convert when restored; files elsewhere convert when opened. Shared actions with memory become
  one box per place so behaviour is kept. One-time code, tracked.

## 5. Proposed design

The work attaches to the owners that exist: the profile model gains connections and an Undo list; the run engine
follows connections; the reason record, the Device Pack plan, the binding summary and the control-API action list are
extended, not copied. New owners: the action registry, the layout, Preview, the logic checker, the Action Library
store, the converter, and the editor window.

```mermaid
flowchart LR
  subgraph Core
    REG[Action registry<br/>declarations, connection points]
    PM[Profile model<br/>boxes, connections, places<br/>version 17, Undo list, edit lock]
    ENG[Engine (Wiring)<br/>follows connections<br/>one memory per box, Wait]
    PR[Reason record<br/>connection-aware]
    LAY[Layout]
    CHK[Logic checker]
    PRV[Preview<br/>Wiring::build + output fakes]
    SUM[Binding summary<br/>small paths]
    PLAN[Device Pack plan<br/>Before box]
    LIBS[Action Library store<br/>items, flows .gflow]
    CONV[Converter, one-time]
  end
  subgraph UI
    FE[Binding Flow Editor window]
    PG[Binding pages<br/>rows with small paths]
    LW[Action Library window]
    CW[Conversion window]
  end
  REG --> PM
  REG --> ENG
  PM --> ENG --> PR
  PR -->|observer, rate-limited| FE
  PM --> LAY --> FE
  PM --> CHK --> FE
  PM --> PRV --> FE
  PM --> SUM --> PG
  PG -->|Edit in Flow Editor| FE
  LIBS --> LW
  LIBS -->|docked items| FE
  LIBS --> PLAN --> PM
  CONV --> PM
  CW --> CONV
  FE -->|edits, Undo| PM
```

```mermaid
sequenceDiagram
  participant Dev as Device
  participant Eng as Engine (input thread)
  participant Rec as Reason record
  participant Obs as Editor observer
  participant Can as Canvas
  Dev->>Eng: press (Button 3)
  Eng->>Rec: build the record: boxes, connections taken, stops with reasons, step times
  Rec->>Obs: path (only while the editor is open)
  Obs->>Can: through a channel, axes at Trace's axis rate
  Can->>Can: light the path, show values, fade after 2 s
```

### Level 1: how the parts work together

Opening the editor reads the profile model's boxes and connections; boxes without a place are laid out by the layout
owner. An edit is an operation on the profile model (add / remove / reorder a connection, add / delete a box, move a
box, insert a flow); each is one step in the model's Undo list, refused by the edit lock while running except moves.
A box's settings are edited in the action's existing editor, whose OK becomes one step. The engine builds from
connections; the action registry says which points each kind has and how its value flows. While running, the editor
adds one run observer; the reason record, now naming boxes and connections, lights the canvas. While stopped,
Preview builds the same engine with output fakes and an input table the user drives. The logic checker reads the
model after each change. The Action Library store holds items and flows; inserting one goes through the Device Pack
plan and its Before box, then becomes one model edit. The binding pages read the binding summary's small paths and
hand editing to the editor.

### Level 2: components

**C1 Profile model: boxes, connections, places (version 17)**

- *Responsibility:* the one owner of what a binding is.
- *Data shape:*

  | Item | Fields |
  |---|---|
  | box | id; kind (an action tag, or a control, or an output); settings (as today's action element); place (x, y), optional |
  | connection | id; from (box id, point name); to (box id); order (number, for several connections leaving one point) |
  | binding start | control (device, control, mode); its connections out, numbered |
  | Wait box | wait time (≥ 10 ms); repeat (while held / rounds N / until pressed again) |
  | Condition | as today, plus test "current mode is" with a list of modes |

- *Interface:* add / remove / reorder connection, add / delete box, move box, insert flow, all checked against the
  registry's points and the loop rule (refuse a loop without a Wait box), all through the edit lock (moves pass), each
  one Undo step; queries for users of a box and boxes nothing reaches.
- *Files:* `native/crates/core/src/profile_model/` (library.rs, actions.rs, inputs.rs, library_ops.rs, load.rs),
  `core/src/profile_xml.rs` (version 17).

**C2 Action registry**

- *Responsibility:* one declaration per kind; the list everything else reads.
- *Interface:* per kind: tag, shown name, heading, accepted inputs (button / axis / hat), connection points (named,
  a numbered set such as Chain's steps, one per direction for Hat Buttons, "out" for value changers),
  changes-the-value, keeps-running-while-paused. A guard test fails on a builder without a declaration or the reverse.
- *Files:* each `native/crates/actions/src/<kind>.rs`; the run factory (`core/src/wiring/factory.rs`), the rules
  (`profile_model/validity.rs`), `qml/action_kinds.js` (replaced by the registry), Help lists, Health and summary names.

**C3 Engine (Wiring)**

- *Responsibility:* run what the connections say.
- *Design:* build one run object per box (not per reference); a box runs on each arrival with that connection's value;
  connections leaving a point run in order; value changers pass their result on their out point; Wait boxes use Run
  timers on the input thread's clock (as Macro); Change Mode, Pause as today.
- *Reason record:* each step names its box and the connection taken, the stop and its reason, the time per step.
- *Files:* `core/src/wiring/` (factory.rs, runtime.rs, dispatch.rs, actions.rs, path_record.rs, observe.rs),
  `native/crates/actions/src/` (containers lose their lists; Wait is new; Condition gains the mode test).

**C4 Undo list**

- *Responsibility:* one Undo list for binding edits, in the profile model; the pages and the editor show it (the
  shared Undo bar on pages; Edit menu and status bar in the editor).
- *Files:* replaces the per-page lists in `ui/src/binding_pages/control_layout/` (state.rs, undo.rs, pane.rs).

**C5 Binding Flow Editor window**

- *Responsibility:* the editor, in the approved look: the Device Mapping Editor's frame (menu bar File, Edit, View,
  Insert, Arrange, Help; pinned and foldable left and right panels; rulers; grey canvas; status bar), chip-shaped boxes,
  light connections, dashed drawn gates.
- *Parts:* Setup tree (Find a control…, All / Bound / Not bound); canvas with mode lanes, filtering (one control or
  everything, in the status bar), editing gestures, live layer, hints, Preview bar and hand controls; the docked
  Action Library panel (Open Library, Find, Show filters, Fits, Plain actions); status bar (zoom, what is shown, mode,
  last change or last press, running note).
- *Files:* new QML window and Rust backend under `qml/` and `native/crates/ui/src/`; built on `ToolWindowMemory`;
  patterns (not components) from `qml/VkbRigEditor.qml` and `rig_*.js`; connections as retained shapes.

**C6 Layout**

- *Responsibility:* places for boxes nobody placed: per mode lane, left to right (controls, each step by depth,
  outputs), ordered for few crossings; Tidy on request. Deterministic, in core.

**C7 Preview**

- *Responsibility:* run the real engine on the open profile with nothing leaving the program.
- *Design:* `Wiring::build` + `Outputs::recording()` + `HostRecorder` + an `InputStateTable` the user drives; its own
  mode; the real clock; the same observer and record as the live layer; a "would send" list. Only while the profile
  is stopped; an edit rebuilds it.

**C8 Logic checker**

- *Responsibility:* hints from the connections after each change: a Condition with nothing on false; a timing box fed
  by two controls; two controls setting one output; a box nothing reaches. Never blocks. Broken outputs stay Health's.

**C9 Action Library and flows**

- *Responsibility:* the store (one file per item in a folder beside the Device Library's; Built-in read-only,
  Duplicate to Mine), the standalone window (list, explanations, a looking-only chart), the docked panel, flows
  (save, insert, import, export `.gflow`), inserting through the Device Pack plan and its Before box
  (`core/src/device_pack/plan.rs`, `qml/LibraryBefore.qml`).

**C10 Binding pages**

- *Responsibility:* rows show small paths (from `core/src/binding_summary.rs`, rewritten for connections), a hover
  picture, and hand editing to the editor; the shared row menu (`qml/control_menu.js`) turns Add Action into Edit in
  Flow Editor; the tree editor is removed from all four pages.

**C11 Converter (one-time)**

- *Responsibility:* move version-16 files to version 17 once. Lists become numbered connections; a shared action with
  memory becomes one box per place; without memory, one box with several connections in. The window: list, zip
  (required, the user picks where), convert and read back each file (same controls, actions, outputs), report, then
  Delete Old Files… (asks again) or Keep Them. History entries convert when restored; files elsewhere when opened.
- *Tracking:* an OT entry in `claude/todo.md` and `# ONE-TIME (OT-n)` comments in the same commit; kept until the user
  says to remove it.

**C12 Control-API actions**

- Every gesture and way in is a declared action (13 S119-S127): opening the editor, editing in it, inserting, saving
  a flow, Preview, Tidy, and so on, with arguments for drags (13 S125). The row menu items already carry ids.

## 6. Affected areas and integration points

| Area | Files (main ones) |
|---|---|
| Profile model, file format | `native/crates/core/src/profile_model/*`, `core/src/profile_xml.rs` |
| Every reader of the old lists | about 90 program files (29 in actions, 30 in core, 8 in app, 23 in ui), about 150 test text files and 29 binary packs (section 12, correction 1) |
| Engine and reason record | `core/src/wiring/*`, `native/crates/actions/src/*` |
| Action kinds | `actions/src/*` declarations, `wiring/factory.rs`, `profile_model/validity.rs`, `qml/action_kinds.js` |
| History | `core/src/history_profile` (skip places), `app/src/profile_host.rs` |
| Undo and edit lock | `ui/src/binding_pages/control_layout/*`, `profile_model/load.rs` |
| Binding pages | `qml/DeviceBindingsPage.qml`, `KeyboardPage.qml`, `LogicalPage.qml`, `OscPage.qml`, `qml/control_menu.js`, the tree editor QML (removed), `ui/src/binding_pages/*`, `ui/src/action_tree_editors*` |
| Row text | `core/src/binding_summary.rs` |
| Toolbar and menus | `qml/MainToolbar.qml`, the Tools menu, command list |
| Insert plan | `core/src/device_pack/plan.rs`, `core/src/library_copy.rs`, `qml/LibraryBefore.qml` |
| New | the editor window, layout, Preview, logic checker, Action Library store and windows, converter and its window |
| Spec | new page 16 "Binding Flow Editor and Action Library"; changes on 01, 04 (including the 04 S49 line), 05, 06, 08, 13; README counts |
| Help, glossary | new `qml/help/binding_flow_editor.js`, `action_library.js`; `device_bindings_actions.js` rewritten; glossary rows (section 8, K) |

## 7. Edge cases and error handling

- **A loop without a Wait box** is refused as drawn; one arriving in a file loads, Health names it, the Run leaves
  those boxes out (instead of today's failed build).
- **A timing box fed by two controls** mixes their presses in one memory: allowed, the checker hints.
- **A Wait loop and a re-press:** while held, ignored; until pressed again, stops; rounds, queued (Macro's rules).
- **Release after a mode change** still stops a held loop (as 06 S38 for Macro).
- **Edits while running** are refused by the edit lock with no new text (04 S49), except moving boxes.
- **An edit from another window** while the editor is open: the editor follows; a stale draft is refused as today
  ("This input was changed while its action editor was open.").
- **Inserting a flow** that names a vJoy this PC doesn't have or a mode the profile lacks: the Before box (send
  elsewhere, create, or leave it red); nothing is replaced; one Undo takes it back.
- **Preview** with a missing device: nothing is needed, the user sets states by hand; outputs only listed.
- **A file that fails conversion** stays in the old layout, listed with the reason; its original is in the zip.
- **Not Now** on the converter leaves files unopened in the old layout; the window returns at the next start.
- **A shared action with memory** in an old file becomes one box per place, so it behaves as before.
- **Large setups:** automatic layout, simplified chips when zoomed out, off-screen boxes not drawn, filtering.
- **Script bindings** are not in Preview (listed).

## 8. Design decisions and alternatives

| # | Decision (user's choice) | Alternatives rejected, and why |
|---|---|---|
| A | A new graph of connections in the profile, replacing the lists everywhere in one batch | the profile's lists with sharing (loses one memory across controls, loops); a bridge or both models (two owners, temporary code) |
| A.2 | One box = one memory; runs on each arrival | a memory per incoming connection (invisible in a chart); wait-for-all joins (Condition with All already does it) |
| A.3 | Out points for value changers; numbered order | a shared value along a point's connections (hidden effects); no order (unpredictable) |
| A.4-6 | Loops only through a Wait box; Macro's repeat, stop and re-press rules | refuse all loops (loses custom repeats); any loop with a step cap (instant spins) |
| B | Modes stay where bindings live (lanes, drawn gates); Condition gets a mode test | mode as a saved box anywhere (loses automatic override, redesigns pages and Device Packs) |
| C | Each action kind declares itself; one registry | a central table (shared file); a fourth partial list |
| D | Its own window | a page in the main window (hides the rest); a switch in Device Bindings |
| E | Places on each box, in the profile and in flows; History skips them | a layout file beside the profile (ids change on import); per PC |
| E.2 | Flows copied in; selected boxes with open ends; the Before box on insert; a standalone Action Library docked in the editor, drag and drop | linked flows; flows carrying controls; whole bindings only; insert with no questions; the Device Library or palette only |
| F | Wiring at once with one Undo list in the profile model; settings in the action's own editor; while running look only, moving boxes allowed (04 S49 line approved) | chart-wide drafts with Apply; settings on the box; a list per window; strict S49; edits waiting for the next start |
| pages | Rows show small pictures; editing in the editor; the tree editor removed | the chart inside each page; keeping both editors |
| G | The live layer from the one reason record, made connection-aware | step times always shown; lights only |
| H | Preview on the real engine with fakes | the explainer's what-would-run (no memory, timers, loops; ruled out); the real Run muted |
| I | Automatic left-to-right layout, Tidy, Align, simplified chips, culling, press to find | a fixed row per control; no automatic layout |
| J | Toolbar Flow Editor, Tools › Mapping, Edit in Flow Editor, double-click, drop on a row | fewer ways in; no toolbar button |
| K | Words: Binding Flow Editor / Flow Editor, connection, flow, Preview, Wait, open end, Action Library, Tidy, current mode is …; spec page 16 | "link" (taken by Link… / Linked); "wire" (code word for the wiring layer); "Dry run" (rejected in the glossary; Preview is the program's word); "Flow Map Editor" ("map" means device maps and Map to …) |
| helper | The logic checker (hints only) | the guided builder (later); a "what fires when" table (Preview covers it); hover explanations (the library covers it) |
| L | A one-time converter with a zip of the originals, a check and an optional clean-up; three stages | no converter (profiles remade by hand); a second reader for good; one build; two stages |

Upstream Joystick Gremlin has nothing like this: R13 kept actions inside their containers; today's develop has a
library with id lists, a tree editor and no chart, no loop guard and no mode test (checked with git; notes, decisions
A and B).

## 9. Testing strategy

- **Model:** connections round-trip through the file (version 17); the loop rule (refused without Wait, allowed with
  it); sharing; users of a box; places saved and skipped by History's comparison; the edit lock (refused while
  running, moves pass).
- **Engine:** one memory per box (two controls flip one Smart Toggle); order on one point; out points carry changed
  values; Wait loops on the fake clock (rounds, while held, until pressed again, re-press rules, Stop ends, mode
  change doesn't); the mode test; a loaded loop without Wait leaves only those boxes out. Each test fails on today's
  code (lists, per-place memory, no Wait).
- **Registry:** the guard test (undeclared kind, undeclared point).
- **Reason record and live layer:** a press records boxes and connections; the observer receives it; the axis rate
  limits updates.
- **Preview:** nothing reaches the real outputs (fakes record); hand states drive Conditions; Change Mode stays inside.
- **Converter:** every old fixture converts and reads back with the same controls, actions and outputs; shared
  stateful actions split per place; the zip holds the originals; a failing file stays old; delete removes only the
  old-layout folder. Old-shape fixtures are kept only for these tests.
- **Pages:** small paths from the binding summary; the row menu's Edit in Flow Editor on all four pages; the tree
  editor gone (no dead code).
- **Library and flows:** save / insert / import / export; the Before box choices; one Undo for an insert; drag and
  drop as declared actions.
- **Checker:** each hint on a small fixture; none blocks saving, running or Preview.
- **End to end and pictures:** the editor opened through the control API on a test copy; screenshots compared with
  the approved pictures (below) before any install; the test data converted by the converter itself.

## 10. Rollout and migration

- **Three stages,** each merged, built, installed as a dev build and checked by the user before the next (the user's
  choice). Rough sizes (no timing data for a feature this size; timings.md batch figures): Stage 1 foundation, editor,
  converter ≈ 45-55 agents, ~5-6 batches, rough 3-6 h (was ≈ 33 agents and 2-4 h before the code map, section 12); Stage 2 Action Library and flows ≈ 11 agents, rough 1-1.5 h; Stage 3
  Preview and the logic checker ≈ 8 agents, rough 1 h.
- **Stage 1:** R1-R16, R23. **Stage 2:** R17-R20 with a starter set of built-ins (editable later): Toggle on press,
  Short / long press, Double tap for a second button, Hold to repeat a key, Mode shift, Cycle through modes, Axis curve
  (gentle center), Axis with a precision button, Throttle detents, Two-stage trigger. **Stage 3:** R21-R22.
- **Migration:** the one-time converter (R23), tracked as one-time code; profiles move from version 16 to 17.
- **Spec first:** page 16 and the changed pages written and approved before code (change control); the 04 S49 line
  (moving boxes while running) is already approved; the glossary rows from decision K.
- **Not before the user's word:** no build, no install, no push. Building is in the "New features" batch.

## 11. Out of scope

- **The guided builder** (answer questions, get boxes): later, once the editor has been used.
- **Linked flows** (profiles following one flow file): flows are copied in.
- **Loops without a Wait box**, and Logical Device loops beyond today's 8-send limit.
- **Editing while running,** other than moving boxes and tidying.
- **A second reader of the old layout** kept for good; the converter is one-time and removable.
- **A "what fires when" table** and **hover explanations** for every box: Preview and the library cover them.
- **Joins that wait for all inputs:** the Condition with All covers it.
- **Converting History's records in place:** old entries convert when restored.


## 12. Corrections from the code map (2026-12-23)

The Linux helper mapped this design against the code (read only: [2026-12-23-binding-flow-code-map.md](2026-12-23-binding-flow-code-map.md)).
Its 11 findings are folded in as technical corrections; none changes the behaviour the requirements list (the user,
2026-12-23: "they seem to be technical and not behavior based", then "a" to questions 14-18).

| # | Correction | Requirement it serves |
|---|---|---|
| 1 | The old lists have about 90 program readers (29 actions, 30 core, 8 app, 23 ui), about 150 test text files and 29 binary `.gmap` / `.zip` packs; Stage 1 grows to ≈ 45-55 agents (section 10) | R1 |
| 2 | The converter also reads format versions 14 and 15 (`profile_xml.rs` READABLE_VERSIONS), not only 16; map 04:71 is corrected with it | R23, C11 |
| 3 | Device Packs and Library configurations carry no profile format version: the converter finds the old layout by its shape (the list tags) | R23, C11 |
| 4 | Preview gets its own observer registry (today one program-wide `OBSERVERS` list, `wiring/observe.rs`), so its presses never reach the binding counters (06 S197) or Session Record | R21, C7 |
| 5 | The live layer limits axis updates itself to Trace's axis rate (today a path observer gets every axis event, `dispatch.rs:354`), with a test | R14 |
| 6 | A box's place is kept outside the action's settings (or skipped by the draft fingerprint, `library_ops.rs` `binding_fingerprint`), so moving a box never makes an open settings editor's OK fail as changed | R12, F |
| 7 | `qml/action_kinds.js` keeps its control-API part (lines 33-255, the editors' declared actions); only its list of kinds moves to the registry, and a form opened in the Flow Editor names that window | R6, C2, C12 |
| 8 | The registry replaces seven partial lists, not three (also `usages.rs` `children_of` and `leaf_actions`, `profile_model/actions.rs` `child_behavior`, the shown names in `actions/validity.rs` and `binding_summary.rs`); the guard test covers all seven | R6, C2 |
| 9 | One Undo list for the person's own binding edits in the editor and the pages; the program-driven scopes stay as today (the control API's `undo {scope: api}` journal, the plugin Applier, Search, Manage Modes; 13 S70 unchanged) | R10, C4 |
| 10 | When the converter splits a shared Tempo or Smart Toggle into one box per place, an OSC Feedback row that named it covers all the copies and is on when any is on, as today (09 S157, S158) | R23, C11 |
| 11 | The 10 container settings forms (Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle, Hat Buttons) keep only their own settings; their child lists are part of the tree editor that goes, and their branches are the box's connection points | R15, C10 |

The code map also lists where Stage 1 should start: the action registry with its guard test, one observer registry per
run, seen-sets in the two graph walks without a loop guard (`action_analysis.rs:146`, `usages.rs:276`), Preview's
engine with no window, places skipped by History, `profile.diff`, Library compare and the stale-draft check, the
converter's old-layout detector, and the spec pages first.

## Approved pictures

- **Final screen set, for the user's review (2026-12-23):** `2026-12-23-binding-flow-pictures/final/`, 13 pictures
  showing the new program only (no before / after), in the approved look with the final words, checked against
  decisions A-L. **Approved by the user (2026-12-23): "the images are approved".** Where an earlier picture and this
  set differ, this set is current.
  - `01-main-window-device-bindings.png`, `02-main-window-ways-in.png` (main window: rows, toolbar, row menu, Tools)
  - `03-flow-editor-editing.png`, `04-flow-editor-box-settings.png`, `05-flow-editor-running.png`,
    `06-flow-editor-preview.png`, `07-flow-editor-overview.png`, `08-flow-editor-hints.png`,
    `09-flow-editor-insert-flow.png`, `10-flow-editor-save-flow.png` (the Binding Flow Editor)
  - `11-action-library-window.png` (the Action Library window)
  - `12-converter-before.png`, `13-converter-after.png` (the one-time converter)
  - Drawn by `finaldraw.py` (shared frame and one example profile) and `final_*.py`; what the check changed is in
    the notes, "Final screens for review".
- `2026-12-23-binding-flow-pictures/flow-dme-style.png` — **the approved look** the editor is built from (the user,
  2026-12-23), drawn on `dme-reference-editing.png` (the real Device Mapping Editor, 2.0.7).
- Behaviour pictures in that look: `g-live-layer.png` (live layer), `h-dry-run.png` (Preview; drawn before the word
  "Preview" was chosen), `i-overview.png` (layout), `hints-logic-checker.png` (hints), `f3-option-b.png` (moving boxes
  while running, drawn before the restyle).
- On the real Device Bindings page (`device-bindings-reference.png`): `rows-with-small-paths.png` (the rows),
  `j-entry-points.png` (ways in).
- Library and flows: `e2-7-flow-panel.png`, `e2-7-library.png` (concept style), `e2-5-drag-flow.png`,
  `e2-5-drag-library.png`, `e2-2-option-a.png` (the Before box), `e2-1-option-a.png` (a flow's open end).
- Converter: `convert-1-before.png`, `convert-2-after.png`.
- Earlier concept-style pictures show behaviour only; their look is superseded by the approved one.
