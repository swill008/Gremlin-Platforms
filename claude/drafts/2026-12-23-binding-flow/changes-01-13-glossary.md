# BINDING-FLOW spec draft: changes to page 01, page 13 and the glossary (changes-01-13-glossary)

Started 14:56, finished 15:20 (clock times of this session). Draft only: nothing in the repo was changed.
Sources read: `claude/plans/2026-12-23-binding-flow.md` (all), its notes, the code map, final pictures 02, 03, 06, 11, 12, 13, `program-map/README.md` idea, pages 01 and 13 (the statements cited below), `glossary.md`, `writing-guide.md`.

Conventions in this draft:

- N1, N2, ... are new statements; the lead gives them real S numbers. Every one carries the tag
  `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage <n>)`.
  To keep the text short the tag is written once in a table row next to each statement ("Tag" column of section 1.0); the lead pastes it on the statement.
- C1, C2, ... are changes to existing statements: the current text is quoted, then the new text, then why.
- Page 16 (the Binding Flow Editor and Action Library page, written by another part of this workflow) owns what the editor, the library, Preview, the checker and the converter do. This part writes only what 01, 13 and the glossary must say about them: how they are reached, how their windows behave as windows, what Health says, when the converter appears, and what the control API offers.
- Where a statement leans on page 16, it says "(16: ...)" without a number, because the numbers are not assigned.

Tag table (decision letters are the design's, section 8):

| Used for | Letter | Stage |
|---|---|---|
| toolbar, Tools menu, palette | J | 1 for the Flow Editor; 2 for the Action Library item |
| window list, window memory | D (and E.2 for the Action Library) | 1 for the Flow Editor and the converter window; 2 for the Action Library window |
| Health | A.4-6 (loops), E.2.2 (red items after an insert) | 1 for loops; 2 for the red items |
| converter at the first start | L | 1 |
| control API | J (every way in is a declared action), F (editing), E.2 (drags), H (Preview), logic helper | stage of the gesture's feature |
| glossary | K | 1 (Preview rows and Action Library words arrive with their stages, but the glossary is written once) |

---

## 1. Page 01 (app shell)

### 1.1 Toolbar and menus (section 8, "Main window", S58 to S68)

**C1. S58 (the toolbar).** Current text, the part that names the order: "The toolbar, left to right: Home, Run, vJoy Viewer (...), **Input Tester** (...), **Search** (...), **Mapping Editor** (map icon, U+F47F; tooltip "Device Mapping Editor: Open a blank device map"; opens a blank Device Mapping Editor), Device Library (...), Logical Device, Options." (Health sits after Search by S197, so today's order is Home, Run, vJoy Viewer, Input Tester, Search, Health, Mapping Editor, Device Library, Logical Device, Options; picture 02 shows exactly this plus the new button.)

New text: add one sentence at the end of S58: "**Flow Editor** sits right after Mapping Editor (an icon of boxes joined by a connection; tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work"; opens the Binding Flow Editor, or raises it when it is open, as N1 says)."
Why: decision J; picture 02 note 1. The icon is a Bootstrap Icons glyph chosen at build (see Proposals, P1).

**N1.** The toolbar's **Flow Editor** button opens the Binding Flow Editor, and raises it if it is already open. There is one Binding Flow Editor window; opening it again never makes a second one. [J, stage 1] (16: what it shows when it opens) Touches: S58, S145.

**N2.** The Tools › Mapping menu lists **Binding Flow Editor**, right after **Device Mapping Editor**. It opens the window as N1 says. [J, stage 1] Touches: S65.

**N3.** The Tools › Mapping menu lists **Action Library**, right after **Binding Flow Editor**. It opens the Action Library window, or raises it when open. [J, stage 2] Touches: S65, S66.

**C2. S65 (menus from one command list).** Current text, the part that names Mapping: "Mapping (with **Search…**, S157 ...)". (Picture 02 shows the Mapping menu today as Logical Device, Device Mapping Editor, Auto Mapping Tool, Manage Modes, Search…, Health… with the two new items between Device Mapping Editor and Auto Mapping Tool.)
New text: add after that sentence: "Mapping also has **Binding Flow Editor** and **Action Library**, after Device Mapping Editor (N2, N3)." The command ids are `tools.bindingFlowEditor` and `tools.actionLibrary` (S120 pattern, main window keeps menu command ids).
Why: J. The items have no "…" because they open a window with no further input (as Device Mapping Editor and Health in the picture; only Search… has one today, a historical difference).

**N4.** The Command Palette (Ctrl+K) finds **Binding Flow Editor** and **Action Library** by their names and by the words "flow", "connection" and "library", because they are rows of the one command list. [J, stages 1 and 2] Touches: S65, S68.

**N5.** The shared row menu of the four binding pages (Device Bindings, Keyboard, Logical Device, OSC) has **Edit in Flow Editor** in the place where **Add Action** is today; it opens the Binding Flow Editor showing that row's control (16). **Add Action** is gone from the row menu. Undo, Redo, Rename, History, Find uses…, Module Setup… (where it is today), Appearance… and Delete actions… stay as they are. [J, stage 1] Touches: S65 (one command list), 05 (the row menu's statements; the page-05 part of this workflow cites it), 09 S135 (the OSC page's menu lists **Add Action**: it becomes **Edit in Flow Editor** there too), glossary rows 133 and 156.

**N6.** Double-clicking a binding row, or pressing Enter on a selected row, does what **Edit in Flow Editor** does for that row. [J, stage 1]

**N7.** Dropping an Action Library item on a binding row opens the Binding Flow Editor on that row's control with the item inserted, after the "Before you insert" box if something is missing (16 and 10 S69). [J, E.2, stage 2] Touches: S119 (it has its own declared action, 13 N11).

**N8.** Each of the ways in (N1, N2, N3, N5, N6, N7) is a declared control-API action (13 N1 to N12). [J, stage 1; N3 and N7 at stage 2]

Stage gap (see Question 1): R16 puts all the ways in in stage 1, but the Action Library is stage 2 (R17). N3 and N7 are therefore tagged stage 2, and S66 ("menus show only what can be used now; nothing is greyed out") means the Action Library item must not appear before stage 2.

**S67 (shortcuts).** No new shortcut. (Proposal P2 offers one.)

### 1.2 Windows: list and memory

**C3. S145 (tool windows remember their place).** Current text: "Tool windows (Module Setup, Device Library, Print / Export and every window that remembers its place) should reopen with their whole frame ... inside the work area of the screen they land on ... The first time a tool window opens (no saved place yet), or when its saved screen is gone, it opens centred on the main window's screen; after that its saved place is used."
No change to the text. Add nothing to S145 itself; the two new windows are "windows that remember their place", so S145 covers them. The new statements below say so once, so a test can name them.

**N9.** The **Binding Flow Editor** and the **Action Library** are tool windows that remember their size and place like the others (`ToolWindowMemory`, names `bindingFlowEditor` and `actionLibrary`). S145 holds for both: the first open is centred on the main window's screen, later opens use the saved place, the whole frame stays inside the work area, and the minimum size is never larger than that work area. [D, E.2; stage 1 for the editor, stage 2 for the library] Touches: S145, S6 (the saved place must survive the start's purge of unused settings: both window names are registered before it).

**N10.** The Binding Flow Editor also remembers, in the program's settings and not in the profile: whether its Setup panel and its Action Library panel are pinned or folded, and the panel widths. It does not remember what it shows (one control or everything): that comes from the way in (N1, N5). [D, stage 1] (16: the rest of what it remembers; see Question 2.) Touches: S6, S171 (Search remembers in the same way).

**N11.** The Action Library window also remembers its filters (Show, Level, Fits) and the last picked item's group; these are program settings. [E.2, stage 2] — only if the user agrees, see Proposal P3; otherwise the window reopens with all filters cleared. (Left in the draft because Search does the same, S171; page 16 may keep or drop it.)

**N12.** The update-your-files window (the converter, N27) is a window with no saved place: it opens centred on the main window's screen each time, because it appears only at a start (N26). [L, stage 1]

**N13.** Window list: the control API's window keys (01 "Action list", 13 S120) gain `flowEditor` (title "Binding Flow Editor"), `actionLibrary` (title "Action Library") and `convert` (title "Update your files for the Binding Flow Editor"). The Binding Flow Editor's docked Action Library panel is part of the `flowEditor` window, not a window of its own. [D, J; stages 1, 2, 1] Touches: 13 S120.

Window titles follow S57: "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>" (the notes wrote "Binding Flow Editor — <profile file>" with a long dash; S57 wins: program name and version first, then the window's own title; see P4).

### 1.3 Health (S197, S208, S211)

Health today has four checks as checkboxes with counts (S197: **Binding output not found**, **Used twice**, **No bindings**, **Not plugged in**), a fifth part **Not linked** that is not a fault and not counted on the toolbar (S208), and a **Plugins** part that is not one of the four (S211).

**N14.** Health has a check **Loop without a Wait box**. It lists every binding whose boxes make a loop with no Wait box in it. This can only happen with a file that was made or changed outside the program: the Binding Flow Editor refuses to draw such a connection (16). The line shows the ⚠ on the binding's action; the ⚠ reads, on hover, "These boxes loop without a Wait box, so the profile leaves them out." [A.4-6, stage 1] Touches: S197.

**N15.** The profile still loads when it holds such a loop. Health names the loop as N14 says, and the Run leaves out only the boxes that are in the loop; every other box and binding runs. (Today a loop fails the whole Wiring build: 06 changes, the page-06 part of this workflow cites this statement.) [A.4-6, stage 1] Touches: S197, 06 (engine).

**N16.** The Why panel for a loop line says what is wrong and what to do, in the glossary's words: "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it." The Why panel's right-click menu keeps **Open**, **Change target…**, **Remove binding…** and **Copy as text**; for a loop line **Change target…** is not offered (there is no target to change). [A.4-6, stage 1] Touches: S197.

**N17.** The check is a checkbox with its count like the other four, in the Look in choices of S197 (All profiles or This profile only), and the line at the top counts it like the others. [A.4-6, stage 1] Whether it counts in the red toolbar number: Question 3.

**N18.** After a flow is inserted with an item left "as it is, shown red" (10 S69, 16), the red output is a **Binding output not found** line in Health like any other, and counts as one. [E.2.2, stage 2] Touches: S197 (no change to the check itself; the statement is here so a test can name it).

**N19.** Health does not show the Binding Flow Editor's hints (a Condition with nothing on false, a timing box fed by two controls, two controls setting one output, a box nothing reaches). Those stay in the editor, never block anything, and appear as a count in the editor's status bar. Health keeps only the faults that stop a binding from working. [logic helper, stage 3] Touches: S197.

**C4. S197 (Health).** Current text, the part to change: "...and the four checks as checkboxes with counts: **Binding output not found**, **Used twice**, **No bindings**, **Not plugged in**".
New text: "...and the five checks as checkboxes with counts: **Binding output not found**, **Used twice**, **No bindings**, **Not plugged in**, **Loop without a Wait box** (N14)". The sentence "One owner, `gremlin/health.py`, holds the four rules" becomes "the five rules" and its owner is the Rust Health owner (the Python file name is stale since the J3 gate; not part of this change, noted for the lead). "shows in red the number of bindings whose output isn't found" is untouched until Question 3 is answered.
Why: A.4-6. Glossary row 195 is changed to match (section 3).

### 1.4 The converter at the first start (S9 and the start-up list)

The converter's own behaviour (what it lists, what it converts, the check, the zip, the clean-up) is page 16 / 04. These statements say only when it appears and what the start does around it.

**N20.** When the program starts on a version that reads bindings as connections and it finds files in the old layout (profiles, Device Library configurations and recovery copies, in the data folder), it shows the window **Update your files for the Binding Flow Editor** (N27) before it opens any profile and before it shows the main window's normal content. [L, stage 1] Touches: S9, S10, S183.

**N21.** While the window is open and while any file stays unconverted, the program does not open that file: a profile in the old layout is not loaded and no Device Library configuration in the old layout is made active. Nothing is changed in any file until the person chooses **Save Zip and Convert**. [L, stage 1]

**N22.** **Not Now** closes the window and leaves every file as it is. The window comes back at the next start. The program starts normally with a new empty profile (see Question 4 for this choice); S9's question **Forget It / Keep** is not asked, because the last profile did not fail: it is waiting to be converted, and the program keeps it as the last profile. `--profile` naming an old-layout file behaves the same way: new empty profile, with one line in the log. [L, stage 1] Touches: S7, S8, S9.

**N23.** Opening an old-layout profile or Device Pack by hand after **Not Now** (File › Load Profile…, Import Device…, Recent) says "This file is in the old layout. Update your files first." with a button that opens the update window. [L, stage 1] (wording needs the user's OK, see Question 4)

**N24.** The window does not appear again once every old-layout file has been converted or the person has chosen **Keep Them**/**Delete Old Files…** (16). A file outside the data folder (a Device Pack on the desktop) is converted when it is opened, with the same steps (the zip of its original too); that never shows this start-up window. [L, stage 1] Touches: 08 S64, 10 S69.

**N25.** The converter's one-time code is tracked as one-time code (CLAUDE.md "Unreleased program"): an OT entry in `claude/todo.md` and `# ONE-TIME (OT-n)` comments; it stays until the user says to remove it. [L, stage 1] Touches: 01 section 10 (known gaps), CLAUDE.md.

**N26.** At a start where both the update window and the What's New banner (S183) apply, the update window comes first; the banner shows after it, on the main window. The update check and the other once-only start messages (S11) wait until the update window is closed. [L, stage 1] Touches: S11, S183.

**N27.** The window is called **Update your files for the Binding Flow Editor**. It has the file list (grouped Profiles, Device Library configurations, Recovery copies), the zip's place with **Choose…**, **Not Now** and **Save Zip and Convert**; after the work it shows each file with what the check found, **Show in Folder**, **Delete Old Files…** and **Keep Them**. (Picture 12 and 13; page 16 owns the behaviour behind each.) [L, stage 1] Touches: 13 N13 (its actions).

**N28.** **Save Zip and Convert** does nothing, and says why in the window, when the chosen zip's place can't be written or no place is chosen; nothing is moved or converted. [L, stage 1] (This follows from "converting can't start without the zip" in the design; written out so it can be tested.)

### 1.5 Where files and folders are named

**C5. S124 (data folders).** Current text, the part that names folders: "Each folder (profiles, modules, scripts, export, logs, history, plugins) can be chosen in Options → Folders ...; the Device Library's folder is chosen in Device Library Settings (10 S37)".
New text, only if Question 5 is answered a): add "The Action Library's items and flows are kept in a folder beside the Device Library's folder, called **Action Library**, one file per item (16); it has no setting of its own." If the user answers b): add "**Action Library** to the Options → Folders list".
Why: the design says "one file per item in its own folder beside the Device Library's" (C9) and does not say how the folder is chosen.

**N29.** The old files are moved to one folder named **Old layout (before Binding Flow)** in the data folder when **Save Zip and Convert** runs (picture 13). It is not one of the folders Options → Folders names, and the program never reads it. [L, stage 1] Touches: S124, S5. (If page 16 owns this, drop it here.)

**S212 (Save Diagnostics parts).** No change in the draft; Question 6 asks whether the Action Library's items belong in Save Diagnostics (a "Device exports" style part).

---

## 2. Page 13 (control API)

The action list (S118-S128) is the way every gesture is declared: a window declares its actions when it loads (S119), ids are `<window>.<verb>[.<object>]` (S120), `action.list` records carry args, enabled, reason, destructive, undoable (S121), arguments are checked first (S122), row arguments name rows by what the user sees (S124), values are data, never screen points (S122, S125), a guard test fails on a control with no action (S127).

### 2.1 What stays the same

- S118-S124, S126-S128: no text change. The new windows follow them.
- **S70 (Undo).** Kept as it is, per correction 9 of the design. Its four scopes stay: `api` (the journal of the API's own binding changes), `modes`, `library`, `search`. There is no new scope for the binding edits the person makes in the Binding Flow Editor or on the binding pages; those use the one Undo list in the profile model, reached only through their window's own Undo actions (S119, S125: `flowEditor.undo` and `flowEditor.redo` run what the Edit menu and Ctrl+Z run; the binding pages' Undo bar has its own, as today). S70's sentence "a page's Undo is not reachable" through the `undo` call still holds: a bare `undo` never reaches the editor's list. [correction 9, F, stage 1] (Question 7 asks whether to add a scope.)

**N30.** Every `bindings.*` write (S72) is one step of the API's journal (scope `api`), exactly as today, even though the profile model now keeps its own Undo list for the person's edits. A step of the person's list and a step of the API journal never mix: undoing one does not undo the other. [correction 9, stage 1] Touches: S70, S72.

### 2.2 New declared actions (the list for N8, 13 S119-S127)

All ids below are proposals following S120. Arguments follow S122: boxes and connections are named by their id (as `bindings.get` gives them, N31) or by the shown label when exactly one has it, never by a point on the screen (S124's rule, made for rows, applies to boxes: a label several boxes share is `bad_args` naming their ids). A refusal that depends on the arguments (a loop, a bad place) answers `{ran: false, reason}` with the sentence the person would read (S118); an edit while the profile is running is refused as in 04 S49 (moves excepted).

**N-A. Ways in** (window `main`, page `bindings` and the other three pages, `actionLibrary`) [J, stage 1; stage 2 for the library ones]

| Id | Args | What it does | Declared by |
|---|---|---|---|
| `tools.bindingFlowEditor` | none | N2, also the toolbar button N1 | main (command list) |
| `tools.actionLibrary` | none | N3 | main |
| `bindings.row.editInFlowEditor` | `row` | N5, N6: opens the editor on that row's control | each binding page (`bindings`, `keyboard`, `logical`, `osc`) |
| `bindings.row.dropFlow` | `row`, `item` | N7: inserts a library item (action or flow, by its shown name or key) on a row, with the Before box first; destructive: false, undoable: true | each binding page |

**N-B. Showing** (window `flowEditor`) [J, I, stage 1]

| Id | Args | What it does |
|---|---|---|
| `flowEditor.show.control` | `device`, `control` (and `mode?`) | shows one control, as Setup's tree or press to find does |
| `flowEditor.show.everything` | none | shows everything ("Show everything" in the status bar) |
| `flowEditor.setup.select` | `row` | selects a row in the Setup tree (S124: `<window>.select {row}`) |
| `flowEditor.setup.filter` | `filter` (choice: all, bound, notBound), `find?` | Setup's All / Bound / Not bound and Find a control… |
| `flowEditor.pressToFind` | `on` | the press to find switch (R13) |
| `flowEditor.zoom` | `percent` | the zoom |
| `flowEditor.zoomToSelection`, `flowEditor.zoomFit` | none | Arrange / View items |
| `flowEditor.panel.fold` | `panel` (choice: setup, library), `folded` | fold or unfold a side panel |
| `flowEditor.panel.pin` | `panel`, `pinned` | pin a side panel |

**N-C. Selecting and moving** [R13, F; stage 1]

| Id | Args | What it does |
|---|---|---|
| `flowEditor.select.box` | `box`, `add?` (bool, add to the selection) | click on a box (Ctrl+click adds) |
| `flowEditor.select.connection` | `connection` | click on a connection |
| `flowEditor.select.area` | `x`, `y`, `width`, `height` (the chart's own units, the same numbers the boxes' places use) | drag-to-select |
| `flowEditor.select.all`, `flowEditor.select.none` | none | |
| `flowEditor.box.move` | `box`, `x`, `y` | S125: a drag that sets a place has an action taking the place as data. Allowed while the profile is running (04 S49's added line). Does not make an open settings editor's OK fail as changed (design correction 6) |
| `flowEditor.align`, `flowEditor.distribute` | `how` (choice) | Arrange |
| `flowEditor.tidy.everything`, `flowEditor.tidy.selection` | none | Arrange › Tidy Everything / Tidy Selection; allowed while running (the view only, design F) |

**N-D. Editing** (refused while the profile is running, except moves and Tidy) [F, stage 1]

| Id | Args | What it does |
|---|---|---|
| `flowEditor.connection.add` | `from` (box id or label), `point?` (the out point's name; default the box's only point), `to` (box id or label), `order?` | draws a connection; a loop without a Wait box answers `{ran: false, reason: "This would make a loop with no Wait box in it."}` and changes nothing (R4) |
| `flowEditor.connection.delete` | `connection` | deletes a selected connection; destructive: false (one Undo takes it back) |
| `flowEditor.connection.reorder` | `connection`, `order` | changes the numbered order on one out point (R3) |
| `flowEditor.connection.moveEnd` | `connection`, `end` (from or to), `target`, `point?` | drag of a connection's end onto another box |
| `flowEditor.connection.fromSetup` | `control` (a Setup row), `target` (an open end or a box) | drag from Setup to an open end or a box's input |
| `flowEditor.box.add` | `kind` (an action tag from `actions.types`), `x?`, `y?`, `after?` | Insert menu; the new box has no place unless given (laid out automatically) |
| `flowEditor.box.delete` | `box` | destructive: true (asks S123's question when it removes connections the person drew), undoable |
| `flowEditor.box.edit` | `box` | double-click: opens that action's own editor (OK / Cancel); the editor's own actions are declared by the form's window per design correction 7 and name the Binding Flow Editor as their window |
| `flowEditor.undo`, `flowEditor.redo` | none | Edit menu, Ctrl+Z, Ctrl+Y (S125) |
| `flowEditor.openSettingsEditor.ok`, `...cancel` | — | covered by the form's own declared actions, not new ids |

**N-E. Flows and the library** (window `flowEditor`, window `actionLibrary`) [E.2, R17-R20, stage 2]

| Id | Args | What it does |
|---|---|---|
| `flowEditor.flow.save` | `name`, `description`, `level?` (simple or advanced) | Save as Flow… of the selected boxes into Mine (see Proposal P5 for the name and description step) |
| `flowEditor.flow.insert` | `item`, `x?`, `y?`, `onto?` (a control's box) | inserts a library item (drag from the docked panel); the Before box (N-F) comes first |
| `flowEditor.flow.import` | `path` | Import Flow… in the editor's File menu; the file picker's own answer is `path` |
| `flowEditor.flow.export` | `item`, `path` | Export Flow… |
| `actionLibrary.select` | `row` | selects an item (S124) |
| `actionLibrary.filter` | `show?` (all, actions, flows), `level?` (any, simple, advanced), `fits?` (a control or "any control"), `find?` | the Find box, Show, Level and Fits |
| `actionLibrary.useInFlowEditor` | `row` | the button **Use in Flow Editor** |
| `actionLibrary.duplicateToMine` | `row` | **Duplicate to Mine** |
| `actionLibrary.export` | `row`, `path` | **Export…** |
| `actionLibrary.importFlow` | `path` | **Import Flow…** |
| `actionLibrary.delete` | `row` | deletes one of Mine or Imported; destructive: true (asks S123's question), never a Built-in (greyed with the reason "Built-in items are read-only.") |
| `actionLibrary.openFromEditor` | none | the docked panel's **Open Library** (in the `flowEditor` window, id `flowEditor.library.open`) |
| `flowEditor.library.filter`, `flowEditor.library.select` | as `actionLibrary.filter`, `.select` | the docked panel's Find, Show, Level, Fits, Plain actions |
| `flowEditor.library.dropOnChart` | `item`, `x`, `y` | S125: the drag as a value action |
| `flowEditor.library.dropOnControl` | `item`, `box` | drag onto a control's box |
| `flowEditor.mine.saveSelection` | `name`, `description` | dragging selected boxes onto the library's Mine (the same action as `flowEditor.flow.save`; one action, two ways to start it, S125) |
| `message.*` for the **Before you insert …** box | — | the box is a message window with its own declared actions (S123 `message.yes` etc.) plus its own per-row choices: `insertBefore.sendTo {item, target}`, `insertBefore.create {item, on}`, `insertBefore.leaveRed {item}`, `insertBefore.insert`, `insertBefore.cancel` (10 S69's box, `qml/LibraryBefore.qml`, already has its own declared actions for Copy and Restore; the same ones serve here with the title "Before you insert …") |

**N-F. Preview and hints** [H, logic helper, stage 3]

| Id | Args | What it does |
|---|---|---|
| `flowEditor.preview.start`, `flowEditor.preview.stop` | none | Start / Stop Preview (the button **Stop Preview** is drawn; how it starts is Question 8); refused while the profile is running with "The profile is running." (glossary words) |
| `flowEditor.preview.mode` | `mode` | the Preview bar's Mode list |
| `flowEditor.preview.press`, `flowEditor.preview.release` | `control` | click a control box to press it, again to release it |
| `flowEditor.preview.set` | `control`, `value` (a number for an axis, held or not held for a button) | sets any control a Condition tests, connected or not, and an axis slider |
| `flowEditor.preview.releaseAll` | none | **Release all** |
| `flowEditor.hints.next`, `flowEditor.hints.previous` | none | clicking "Hints: N" in the status bar goes through them |
| `flowEditor.hints.list` | none | reads the hints (the answer is data, like `health.list`) |

**N-G. Live layer** [G, stage 1] Looking and picking while the profile is running are actions with no edits: `flowEditor.select.*`, `flowEditor.show.*`, `flowEditor.pressToFind`; all other actions above are `enabled: false` with the reason "The profile is running." (the S206 tooltip words), except `flowEditor.box.move` and `flowEditor.tidy.*`.

**N-H. The converter window** (window `convert`) [L, stage 1]

| Id | Args | What it does |
|---|---|---|
| `convert.chooseZip` | `path` | **Choose…**; sets the zip's place (a dialog is not opened when `path` is given) |
| `convert.saveZipAndConvert` | none | **Save Zip and Convert**; refused with N28's sentence when no usable zip place is set |
| `convert.notNow` | none | **Not Now** |
| `convert.showInFolder` | none | **Show in Folder** |
| `convert.deleteOldFiles` | none | **Delete Old Files…**; destructive: true, asks the second question (S123: `message.yes`, or `confirm: true`) |
| `convert.keepThem` | none | **Keep Them** |

**N-I. The drags the design names** (S125's rule: each drag has an action with its value as data, and `window.drag` stays for testing the drag itself) [E.2, R20]
Library item to chart = `flowEditor.library.dropOnChart`; library item to a control's box = `flowEditor.library.dropOnControl`; Setup control to an open end = `flowEditor.connection.fromSetup`; selected boxes to Mine = `flowEditor.mine.saveSelection`; a `.gflow` file to the library = `actionLibrary.importFlow {path}`; a library item to a binding row = `bindings.row.dropFlow`. Each is the same action as its button or menu item (13 S125, "one action, several ways to start it").

**C6. S125 (shortcuts and drags).** Current text: "A drag that sets a value (a curve handle, a slider-like handle, a deadzone, a chip's size or place in the Device Mapping Editor) has an action that takes the value as an argument (for example `deviceMap.chip.move {row, x, y}`)."
New text: add after the example: "The Binding Flow Editor's drags are the same: moving a box is `flowEditor.box.move {box, x, y}`, drawing a connection is `flowEditor.connection.add {from, point?, to}`, moving a connection's end is `flowEditor.connection.moveEnd {...}`, dropping a library item is `flowEditor.library.dropOnChart {item, x, y}` or `flowEditor.library.dropOnControl {item, box}`; the chart's coordinates are the saved places, never screen points."
Why: R20 says "every drag the same action as its button (13 S125)"; the arguments are listed in N-C to N-E.

**N31.** The editor's canvas is built from retained shapes, not controls, so the S127 source-scan guard cannot see them. The guard test gains a third check for the Binding Flow Editor: every gesture named in the design's R9, R13, R16, R20, R21 has a declared action in the window's `action.list`, found by a pinned list kept with the S120 id list; and the editor's QML that handles a press, a drag or a drop on the canvas sets `actionId` or `noAction` like any other control. [J, S127, stage 1] Touches: S127.

### 2.3 Binding calls whose shapes change (S71, S72, S74, S147)

The model changes from lists of action ids to boxes and connections (R1). These changes are forced by that; no new capability is added except where named.

**C7. S71 (binding reads).** Current text, parts that change: "each row {id (the root action's id), device, device_name, mode, input {type, id, name, custom_name}, actions (the names), inherited_from?}" and "`bindings.get {id}` (R) answers the row plus the whole action tree {id, type, parent, selector, index, properties} with the stored property names".
New text: the row keeps its fields; `id` is the binding's id (the binding start's id, not an action's id); `actions` is the names of the boxes the binding reaches, in connection order. `bindings.get {id}` answers the row plus `boxes` [{id, kind, name, properties, place? {x, y}}] and `connections` [{id, from {box, point}, to {box}, order}]; the fields `parent`, `selector` and `index` are gone (they described lists). `actions.types` gains, for each kind, its connection points (`points`: names, numbered sets as `{set: "steps"}`) and `changes_value`, from the action registry (R6), and lists the new **Wait** and Condition's `current mode is …` test fields.
Why: the lists are replaced by connections everywhere (R1, A); the registry is the one source of the kinds (C).

**C8. S72 (binding writes).** Current text, parts that change: "`bindings.add {device, input, mode?, action: {type, settings?}, behavior?, note?, replace?}` adds a binding with one action of that type"; "`bindings.remove {id}` removes a binding or one action (shared actions stay shared, 04 S71)"; "`bindings.move {id, to, parent?, selector?}` moves a binding to place `to` in its input, or an action inside its parent (`selector` names the parent's list, default its actions)."
New text:
- `bindings.add` is unchanged: it adds one box, connected from the binding start (a binding with one action, as today). The answer adds the new box's id.
- `bindings.remove {id}` removes a binding, or one box (with its connections; a box another binding still uses stays, as 04 S71 says for shared actions, now "a box with connections in from another binding").
- `bindings.move {id, to}` moves a binding to place `to` in its input only; its `parent` and `selector` arguments are removed because there are no lists to move within (the box's place on the chart is not a "move" of the binding: it is `flowEditor.box.move`, not an API data call).
- (Proposal P6 offers `bindings.connect` and `bindings.disconnect` for agents and the plugin Applier. They are NOT written in the statements.)
- Each still answers {id, changed, undo: true}, writes one API journal step (N30), and shares one builder with the plugin Applier (15 S9), which builds boxes and connections.
Why: R1; the `nested_actions_are_refused` test (today "nested actions are refused") becomes "a binding with more than one box is refused by `bindings.add`", since add stays one action.

**C9. S74 (`health.list`).** Current text: "`health.list {check?, limit?}` answers the Health findings of the open profile, each with its binding, check, label, detail and fix".
New text: add "`check` also takes `loop` (**Loop without a Wait box**, N14); a loop finding's `fix` is "Open the Binding Flow Editor and route one connection through a Wait box, or remove it.""
Why: N14.

**C10. S147 (`binding.explain`).** Current text, the part that changes: "It uses the same reason record as the Path row (06 S196), including its naming of the list a Condition ran ("Condition (true actions)" or "Condition (false actions)")."
New text: "It uses the same reason record as the Path row (06 S196), which now names each box and the connection taken (for a Condition, "Condition (true)" or "Condition (false)" is the connection the record followed); a box's out point and the stop and its reason are named as the editor's live layer shows them."
Why: R14 makes the one reason record connection-aware; the refusal while the profile is stopped stays (S147's own change of 2026-12-23).

**N32.** Reading the profile's model through `profile.diff` and `history.diff` (S150) skips box places: two profiles that differ only in where boxes sit on the chart answer "no difference". [E, stage 1] Touches: 08 S15 (History skips places), 13 S150. (Needs the design's "History skips places" applied to the diff calls; the design names `profile.diff` in the code map but not in a requirement; see Question 9.)

**N33.** `bindings.add`, `bindings.set`, `bindings.remove` and `bindings.move` on a profile whose files are still in the old layout answer `not_ready` with the update window's sentence (N23). [L, stage 1]

### 2.4 Window list and test copies

**N34.** `window.list` and `window.read` name the new windows by the titles in N13 (S6 names windows by their shown title; S53 lists popups). `window.open` accepts the open ids `tools.bindingFlowEditor` and `tools.actionLibrary` (S143), and a way in that opens the editor on a control takes `{device, control}` as its arguments. `action.list {window: "Binding Flow Editor"}` on a closed window opens it first, as S119 says for others. [J, stages 1 and 2] Touches: S119, S143.

**N35.** The update window (`convert`) opens by itself at a start (N20); in a test copy (S136) started with `--test-home` over a home with old-layout files it shows too, and is answered by its declared actions (N-H) with no click. A test copy started over a home with no old-layout files never shows it. [L, stage 1] Touches: S136.

**S120 (window keys).** `<window>` keys listed there gain `flowEditor`, `actionLibrary`, `convert` (N13). The pinned id list test file gains every id of 2.2.

**S128 (clients).** `gremlin-ctl actions "Binding Flow Editor"` and `gremlin_actions` reach the new window as any other; no change to the text. The generated reference and Help's control API topic list the new ids.

---

## 3. The glossary (decision K)

Format of the file: `| Idea | Use | Instead of (today) |`, with refs in square brackets and the decision tag; rows are grouped by subject, no strict order. The rows below are ready to paste. Rows that change an existing row say so.

| Idea | Use | Instead of (today) |
|---|---|---|
| The window that edits bindings as boxes joined by connections (BINDING-FLOW, 16) [D-BINDING-FLOW (D, K), 2026-12-23] | **Binding Flow Editor** (window title; Tools › Mapping › **Binding Flow Editor**; the window's own title bar "Binding Flow Editor - <profile file>"); toolbar caption **Flow Editor**, by the same pattern as Device Mapping Editor → **Mapping Editor**; row menu **Edit in Flow Editor**; in running text "the Flow Editor" after the first use | Flow Map Editor ("map" means device maps and **Map to …**), Binding Flow, Flow view, Flow chart, Wiring editor, Tree editor |
| A line joining two boxes in the Binding Flow Editor [D-BINDING-FLOW (K), 2026-12-23] | **connection** (on screen, in Help, in the spec and in code); "draw a connection", "delete a connection", "a connection leaves a point"; the numbered order of connections leaving one point | link ("Link…" / Linked / Not linked means choosing a program or profile, row 256, and "Link this action" is rejected, row 147), wire (the wiring layer's code word), line, arrow, edge |
| The place on a box where a connection leaves | **out point** for a value-changing box (Response Curve, Axis Sensitivity); other points are named by their branch (**short**, **long**, **true**, **false**, a step's number) | port, pin, socket, output (taken: output means where an action sends) |
| A saved group of boxes and connections, kept in the Action Library [D-BINDING-FLOW (K, E.2), 2026-12-23] | **flow**: **Save as Flow…**, **Import Flow…**, **Export Flow…**; the file is **.gflow**; the library's filter **Flows** | piece, snippet, template (taken by device map templates, **.gtemplate**, row 177), preset (rejected, rows 79 and 251), macro (an action), group |
| The spot in a flow where a connection came in from outside it [D-BINDING-FLOW (K, E.2), 2026-12-23] | **open end** (drawn as a hollow circle; a control dragged from Setup onto it connects it) | dangling connection, loose end, free end, orphan, stub |
| The standalone window and the docked panel with ready-made actions and flows [D-BINDING-FLOW (K, E.2), 2026-12-23] | **Action Library** (window title; Tools › Mapping › **Action Library**; the panel heading in the editor); groups **Built-in**, **Mine**, **Imported**; filters **Find**, **Show** (**All**, **Actions**, **Flows**), **Level** (**Any**, **Simple**, **Advanced**), **Fits**; the first group **Plain actions**; buttons **Open Library**, **Use in Flow Editor**, **Duplicate to Mine**, **Export…**, **Import Flow…**. "Library" alone still means the Device Library | Library (alone), Palette, Toolbox, Presets, Snippets, Templates, Favourites |
| What the Action Library shows for one item (16) | headings **What it does**, **Where to use it**, **How it flows**, **Settings you'll want to change**; "Built-in · Simple · fits a button · a flow of 2 boxes with 1 open end · read-only" | Description, Usage, Diagram |
| Trying the logic by hand with the profile stopped [D-BINDING-FLOW (K, H), 2026-12-23] | **Preview** (extends row 95, which names the Sensitivity window's not-sending view): in the Binding Flow Editor the bar reads "**Preview: nothing is sent to vJoy, keys, sounds or programs.**"; buttons **Release all** and **Stop Preview**; the list **WOULD SEND** with the note "(nothing was sent)"; the status bar's "Preview · Mode <name>" | Dry run (rejected at row 95), Test, Simulation, Test mode, Test now (Screen Saver Mode's, row 342), Run (a state) |
| The loop action [D-BINDING-FLOW (K, A.4-6), 2026-12-23] | **Wait** (an action; a Wait box); its setting **Repeat**: **while held**, **a set number of rounds**, **until pressed again**; its time "200 ms · while held"; the note on a loop's frame "loops through the Wait box" | Loop (as the action's name), Repeat (as the action's name), Delay, Pause (an existing action: **Pause** / **Resume**), Sleep, Timer |
| Automatic arrangement of the boxes [D-BINDING-FLOW (K, I), 2026-12-23] | **Tidy Everything**, **Tidy Selection** (Arrange menu); also **Align**, **Distribute**, **Zoom to Selection**, **Fit**; "boxes without a place are laid out automatically" | Auto layout, Clean up, Auto-arrange, Organize, Arrange all |
| The Condition's new test [D-BINDING-FLOW (K, B), 2026-12-23] | **current mode is …** (one or several modes, or **Any**), next to the existing tests; saved as the Condition's own setting | Mode check, In mode, Mode is, Mode condition |
| A place a mode's, claim's or pause's rule is drawn in a path [D-BINDING-FLOW (B), 2026-12-23] | **Mode gate** (shows **active**, **inherited from <mode>** or **not active**), **Claim gate**; both dashed and read-only; **Pause** shows only while paused. A mode's lane: "Mode <name>", "inherits from <mode>" | Mode box, Mode filter, Claim check, switch |
| The editor's hints about likely mistakes (stage 3) [D-BINDING-FLOW (logic helper), 2026-12-23] | **hint** (an amber mark on a box, a note on hover); the status bar "**Hints: N**"; hints never stop saving, running or Preview. Health's faults are not hints | Warning, Error, Problem (Health's word), Issue, Lint |
| What a press did, drawn in the editor while the profile is running [D-BINDING-FLOW (G), 2026-12-23] | "the profile is running"; **lit** connections and boxes (they fade after 2 seconds); a stop with its reason ("not run: condition false"); the end-to-end time in the status bar | Run (as a state), Live view, Active, Highlight, Trace (the Trace tab keeps its word) |
| Choosing a box's settings from the chart [D-BINDING-FLOW (F), 2026-12-23] | double-click a box (or **Edit Settings…** on its menu) opens that action's own editor with **OK** / **Cancel**; "select", "clear" and "checkbox" as everywhere (never tick) | Properties, Configure, Apply |
| The one-time conversion of old files (L; 01, 04) [D-BINDING-FLOW (L, K), 2026-12-23] | window title **Update your files for the Binding Flow Editor**; the layout before it is the **old layout**; buttons **Choose…**, **Not Now**, **Save Zip and Convert**, **Show in Folder**, **Delete Old Files…**, **Keep Them**; the folder **Old layout (before Binding Flow)**; per-file line "same controls, actions and outputs"; "All 9 files were converted and checked." | Migrate, Upgrade, Import, Backup, Restore (a History word), Legacy, Compatibility |
| A box with several connections in (A.2) [D-BINDING-FLOW (A.2), 2026-12-23] | "runs each time any connection brings it something, with that connection's value", one memory; "one memory" in the editor's Help. **Shared with …** stays on an action editor opened for a box used by several bindings (row 146 is unchanged) | Link this action, reference copy, merge |

Changes to existing rows:

- **Row 95 (Preview).** Extend "Use": add "also the Binding Flow Editor's Preview bar (see the new row above)"; no change in the "Instead of" words.
- **Row 133 (Adding to a macro).** Current text: "**Add Step** (other "Add Action" buttons all add an action, so they stay)". New text: "**Add Step** (the binding pages' **Add Action** menu item is now **Edit in Flow Editor**; other "Add Action" buttons, for example an action editor's own list, stay as they are)". Why: N5.
- **Row 156 (the OSC page's menu).** The list "…**Add Action**, **History**…" becomes "…**Edit in Flow Editor**, **History**…" (N5).
- **Row 195 (Health's checks).** Add **Loop without a Wait box** (the boxes of a profile make a loop with no Wait box, so the profile leaves them out); "Instead of": add Cycle, Circular, Infinite loop.
- **Row 146 (a shared action).** No change; the design's "shared" appears only as "Shared with …" and the converter line "1 shared Tempo kept as 2 boxes".

Words to avoid, one line to copy into the "Instead of" column of the first row if the lead wants them in one place: link, wire, Dry run, Flow Map Editor, piece, snippet, template, preset, tick, Run (as a state), Dry-run, Test now (belongs to Screen Saver Mode).

---

## Proposals for the user (where I see a better design; NOT written into the statements)

P1. **Toolbar icon and tooltip.** The pictures show a three-node icon. I would pick the Bootstrap Icons glyph `diagram-3`, or `share` if the first is not in the shipped font, checked at build; tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work". Why: S58 says every icon comes from `gfx/bootstrap-icons.otf`; I have not checked the font for either name.

P2. **A shortcut for the Flow Editor.** None is drawn. A shortcut for **Edit in Flow Editor** on the selected row (for example Ctrl+E) would match "Enter on a row" for people who already navigate by keys; Enter on a row stays. Why: the toolbar has none, so power users only have double-click and Enter; Ctrl+K already finds the command.

P3. **Library window remembers its filters.** I wrote N11 as optional. Search remembers its filters (S171) and it costs one line, but the library's filters are narrow (Show, Level, Fits). Alternative: reopen clean each time. I recommend remembering Show and Level only, not Fits, because Fits follows the picked control.

P4. **Window title.** The notes wrote the title with a long dash. S57 puts the program name and version first and a plain " - " between. I followed S57 in N13; the user should check this against the approved pictures (the pictures do not show the title bar of the editor).

P5. **Save as Flow… needs a form.** The design says the item has a name and a description (the library shows "the description you gave when saving") but no picture shows the form. I would use one small dialog titled **Save as Flow** with Name (up to 40 characters, like a Configuration, glossary row 322), Description, Level (Simple / Advanced), and a line stating "3 boxes, 1 open end". This is already page 16's job, but the control API ids (`flowEditor.flow.save {name, description, level}`) depend on it.

P6. **Two data calls for connections.** Today an agent can build a binding with `bindings.add` (one action), but not a Condition with a true box and a false box, which was possible through `settings` lists in some kinds. After the change an agent could build nothing branching through the API except by driving the editor's actions (N-D). I would add `bindings.connect {binding, from, point?, to, order?}` and `bindings.disconnect {connection}` as ordinary API journal steps, sharing the builder with the plugin Applier. Why: agents and program plugins (15 S9) get the same power as the editor, with no click. Effort: no timing data for an API call this size; rough guess 2-3 agents' work inside Stage 1. NOT written; only if the user wants it.

P7. **Health Open for a loop line.** The binding page rows cannot draw a loop without a Wait box, so Health's **Open** on a loop line should open the Binding Flow Editor on that control instead of the binding page. I did not write it because the design is silent; it follows the rule "Open goes to where the thing is shown". Proposal: yes.

P8. **Palette words.** N4 gives extra search words (flow, connection, library). The palette searches by words already; adding keywords per command is a small change. Alternative: names only. Either works.

P9. **The picture's menu item names.** Picture 02 shows the new Mapping items without "…". It is consistent with Device Mapping Editor and Health in the same menu but Health… and Search… have it. The existing menu is inconsistent. I would leave the new items without "…" (they open at once) and not touch the older ones.

P10. **The first-start window and "Not Now" every start.** If a person keeps choosing Not Now, the program starts with an empty profile every time and the converter returns every time. I would add a link-like third choice **Quit** next to Not Now only if the user thinks people will be stuck; the design lists only two buttons. I left it out.

---

## Questions for the user

1. **The Action Library's menu item, drop and button arrive in stage 2, but R16 lists all the ways in in stage 1.** What should stage 1 show?
   - a) (recommended) Stage 1 has the toolbar button, Tools › Mapping › Binding Flow Editor, Edit in Flow Editor, double-click and Enter; Action Library item, the drop on a row and the docked panel arrive with stage 2. Why: S66 says menus show only what can be used now, so an item with nothing behind it can't be there.
   - b) Stage 1 shows the Action Library item and opens an empty window. Why not: breaks S66 and puts a window with nothing in it in front of the user.

2. **What does the Binding Flow Editor show when the toolbar button opens it, and what does it remember?**
   - a) (recommended) It opens as it was left (one control or everything, scroll and zoom), the first time with Show everything; the other ways in (the row menu, double-click, Enter, a drop) show that row's control. It remembers only panel state and size and place (N10).
   - b) The toolbar button shows the control selected on the page that is open, if any, else everything. Why not: the toolbar is used from every page, and most pages have no selected control.
   - c) It never remembers what it shows; always Show everything from the toolbar.

3. **Does a loop without a Wait box count in the red number on the toolbar's Health button?** Today the number counts only bindings whose output isn't found (S197), not Used twice or Not linked.
   - a) (recommended) Yes: the Run leaves those boxes out, so the binding doesn't fully work, the same kind of fault as a missing output.
   - b) No: keep the number as it is; the loop shows in Health only. Why: the number then still means exactly one thing.

4. **What does the program show when the person chooses Not Now and the last profile is in the old layout (N22, N23)?**
   - a) (recommended) A new empty profile, no Forget It question, the old file stays the last profile, the window comes back next start; opening an old file by hand says "This file is in the old layout. Update your files first." with a button to the window.
   - b) The program starts with no profile, in a locked state, until converted. Why not: nothing in the design describes that state.
   - c) Not Now quits the program. Why not: the design says Not Now "leaves everything as it is", not that the program ends.

5. **How is the Action Library's folder chosen?** The design says "its own folder beside the Device Library's".
   - a) (recommended) A fixed folder named **Action Library** beside the Device Library's folder; it moves when the Device Library's folder does; no setting of its own.
   - b) Its own setting in Options › Folders, default inside the data folder. Why: consistent with profiles and modules, but one more setting before the library is used.
   - c) A setting in Device Library Settings (10 S37) like the Device Library's folder.

6. **Does Save Diagnostics (S212) include the Action Library's items, the way it includes the device exports?**
   - a) (recommended) No: flows aren't needed to find a program problem; a flow that causes one is in the profile that holds it.
   - b) Yes, as a part "Action Library (items and flows)" with its size.

7. **Should the control API's `undo` get a scope for the person's binding edits (S70)?**
   - a) (recommended) No; S70 is unchanged, per the design's correction 9. The editor's Undo is reached through `flowEditor.undo` and the pages' own Undo actions.
   - b) Yes, a scope `bindings` for the model's one Undo list. Why: a test could undo what a person did without opening a window; against it, a bare `undo` would then reach a list the user may be looking at, which S70 forbids.

8. **How does Preview start?** The pictures show **Stop Preview** and the bar, but not what starts it. The control API needs one start action (`flowEditor.preview.start`).
   - a) (recommended) A **Preview** button in the editor's status bar or View menu (**View › Start Preview**), enabled only while the profile is stopped; the bar then appears.
   - b) Preview starts at the first click on a control box while the profile is stopped. Why not: a click that presses a control in Preview is the same gesture as selecting the box.

9. **Do `profile.diff` and `history.diff` (13 S150) skip box places (N32)?** The design says History skips places (08 S15 and E); it does not name the diff calls.
   - a) (recommended) Yes, the same comparison skips them, so one rule serves History, the diff calls and Library compare.
   - b) No: diffs show places as changes. Why not: moving a box would show as a change in every comparison, which the design rejects for History.

10. **Where do the converter's own statements live?** They are page 16's or page 04's. If page 04 holds them (it owns the profile file and its versions, correction 2), N20 to N29 here keep only the trigger and the window list and the rest moves there.
   - a) (recommended) Page 04 holds what is converted and how it is checked; page 01 holds only when the window appears (N20, N22, N26) and its window rules (N12, N13).
   - b) Page 16 holds everything about the converter and 01 cross-refers.

---

## Tests the statements need

One line each (names are suggestions; the lead and the test writers choose the final ones).

- N1: toolbar Flow Editor opens one window; pressed again raises it, no second window (`window.list` count stays 1).
- N2, N3, N4: the command list holds `tools.bindingFlowEditor` and `tools.actionLibrary`; the palette finds them by name and by "flow"; the Action Library command is absent before stage 2 (S66 guard).
- N5: the shared row menu has Edit in Flow Editor and no Add Action on all four pages (one test per page); Undo, Redo, Rename, History, Find uses…, Appearance…, Delete actions… stay; fails on today's menu.
- N6: double-click and Enter on a row both run `bindings.row.editInFlowEditor` (same action id in the trace).
- N7: dropping a library item on a row opens the editor on that control with the item inserted (stage 2).
- N8 and N31: the guard fails on a canvas handler with no `actionId` or `noAction`; the pinned id list matches the declared ids; every gesture of R9, R13, R16, R20, R21 has an id.
- N9: both windows reopen at the saved place, centred on the main screen at the first open, inside the work area; their names survive the start's purge (S6).
- N10: pinned/folded panel state survives a restart; what is shown does not.
- N12: the update window opens centred and saves no place.
- N13, N34: `window.list` and `action.list` name the three new windows by title and key; `action.list` on a closed one opens it first.
- N14, N15, N16, N17: a profile file with a loop and no Wait box loads; Health lists exactly those bindings; the Run runs every other binding and leaves only the loop's boxes out (fails today: the whole Wiring build fails); the Why text; the check's checkbox and count.
- N18: an inserted flow left red gives a Binding output not found line.
- N19: a hint (a Condition with nothing on false) never appears in Health and never blocks save, Run or Preview.
- N20, N21, N22, N23, N24, N26, N28: a data folder with old-layout files shows the update window before any profile opens; nothing is opened or changed until Save Zip and Convert; Not Now starts a new empty profile with no Forget It question and returns next start; `--profile` of an old file behaves the same; opening an old file by hand says the sentence; the What's New banner waits for the window; no usable zip place means nothing is moved.
- N25: the OT entry exists and every `# ONE-TIME (OT-n)` comment has a todo line (the existing one-time guard).
- N29: after conversion the old files are in the folder "Old layout (before Binding Flow)"; the program never reads it.
- N30: a `bindings.*` write is one API journal step; undoing it leaves the person's Undo list as it was, and the reverse.
- S70 (C kept): `undo {scope: api}` reaches only the journal; a bare `undo` never reaches the editor's list (the existing `undo_scopes` test stays green; add one that makes a person's edit first).
- 2.2, every id: a test per table that `action.list` shows the id with its args, `action.run` does what the click does (box move, connection add / delete / reorder, tidy), a loop refusal answers `{ran: false, reason}` and changes nothing, an edit while the profile is running is refused except moves and Tidy, and a bad box label that several boxes share is `bad_args` naming their ids.
- `flowEditor.connection.add`: a loop through a Wait box is allowed, without one refused (fails today, no such action).
- `convert.*`: with `--test-home` over old-layout files the window shows, `convert.chooseZip {path}` and `convert.saveZipAndConvert` convert and check every file; `convert.deleteOldFiles` asks (S123) and with `confirm: true` removes only the old-layout folder; `convert.keepThem` leaves it.
- C7, C8 (S71, S72): `bindings.get` answers `boxes` and `connections` and no `parent` / `selector` / `index`; `bindings.add` adds one box connected from the binding start; `bindings.remove` removes a box with its connections and keeps one another binding uses; `bindings.move` rejects the removed arguments with `bad_args` naming the known ones; `actions.types` lists points and `changes_value`, and lists Wait.
- C9 (S74): `health.list {check: "loop"}` returns the loop findings with their fix; an unknown `check` is still `bad_args`.
- C10 (S147): `binding.explain` names boxes and the connection taken, and still refuses while the profile is stopped with the S147 sentence.
- N32: `profile.diff` of two profiles that differ only in places answers no difference.
- N33: a `bindings.*` write on an old-layout profile answers `not_ready`.
- Glossary: the glossary guard test (if one exists for new rows) passes; a word scan of the new on-screen text fails on "link", "wire", "tick", "Dry run".
