# BINDING-FLOW spec draft: changes to page 04 (Profile and modes) and page 05 (Actions and editors)

Draft for the lead. Started 14:56, written 14:59 to 15:20 (clock times at the end). Nothing in the repo was changed.

Sources read: the design (all sections), its notes, the approved pictures 02 and 04 (the others only through the design's text), pages 04 and 05 section 8 (and the heads of 9-12), the writing guide, the glossary rows for "shared action" (146) and Preview.

## How to read this draft

- **Cn** is a change to an existing statement: its current text (quoted; long tails of test and history tags are left out and marked "[tags unchanged]"), the new text, and why.
- **Nn** is a new statement; the lead gives it its real S number.
- Tag for every item: `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage <n>)`. For a change I write `[changed 2026-12-23, ...]` with the same text and keep the old wording as `(was: ...)`.
- Decision letters are the design's section 8: A model (A.2 one memory, A.3 out points and order, A.4-A.6 loops and Wait), B modes / mode test, C action declarations, D window, E places, E.2 flows, F editing / Undo / edit lock, "pages" (small pictures, tree editor removed), G live layer, H Preview, I layout, J ways in, K words, "helper" logic checker, L converter.
- Stages: 1 = foundation, editor, converter; 2 = Action Library and flows; 3 = Preview and the logic checker.
- Duplicate S numbers on page 05: S164 is used three times (Condition input type, Response Curve Deadzone rows, pane title). I write "S164 (pane title)" for the third. See Proposals, item 9.

---

# Part 1: page 04, Profile and modes

### C1. 04 S1 (what the profile holds)

Current: "It should hold the modes, the actions on every input, the Profile Settings and the list of scripts, and save them only on Save / Save As."

New: "It should hold the modes, the bindings on every input (the boxes of each binding, the connections between them and each box's place in the Binding Flow Editor), the Profile Settings and the list of scripts, and save them only on Save / Save As."

Why: A and E. A binding is boxes joined by connections, saved in the profile; a place is saved on the box. Touches: 05 S64, S65.

### C2. 04 S9 (a draft is not unsaved work)

Current: "It should not count an open editor draft as unsaved work."

New: "It should not count an open editor draft (a box's settings dialog in the Binding Flow Editor, or an action editor on a binding page) as unsaved work."

Why: F. Settings still open in a draft with OK / Cancel. Touches 05 S21, S33.

### C3. 04 S11 and S12 (unfinished actions at Save)

Current S11: "It should, before a save, list unfinished actions (with their first error) and let the user cancel or "Save without them"; a save leaves them out of the file and out of the open profile."

New S11: "... a save leaves them out of the file and out of the open profile, and leaves out their connections with them; a box that was fed only through an unfinished box stays, with an open end where the connection was." (see Question 3 for the deleted-neighbour rule; this sentence assumes option a)

Why: A. Unfinished boxes now have connections. S12 ("never delete unfinished actions when it only checks for unsaved changes") stays as it is; say "boxes" where it says "actions" in the lead's wording pass.

### C4. 04 S14 (what is written)

Current: "It should write only the actions an input uses; deleted, replaced and draft actions stay in memory (for Undo) but not in the file."

New: "It should write every box that belongs to a binding, with its connections and its place if it has one; deleted, replaced and draft boxes stay in memory (for Undo) but not in the file. A box nothing reaches is a box of the binding it was placed in, so it is written (the logic checker hints at it, Stage 3)."

Why: A, helper. The design lets a box stand with nothing reaching it (the checker's "a box nothing reaches" hint), so it has to be saved or work in progress is lost on every Save. This is Question 1; the text assumes a). Touches 05 S65.

### C5. 04 S25 (file versions)

Current: "It should read profile versions 14, 15 and 16 and refuse others with a message; it writes version 16, which has no Logical Device rows and no `<osc-device>` (S2). ... No backup copy, no note, and opening doesn't mark the profile changed." [rest unchanged]

New: "It should read profile version 17 and refuse others with a message; it writes version 17, which holds boxes and connections instead of action lists and has no Logical Device rows and no `<osc-device>` (S2). A file in the old layout (versions 14, 15 and 16) is not read by the program itself: the one-time converter reads it (page 16, converter) and writes version 17. A file the converter has not converted says so in the refusal message. A file elsewhere than the data folder is converted when it is opened (page 16)."

Why: A, L; code map corrections 2 and 3 (the converter reads 14 and 15 as well as 16; packs and Library configurations carry no version, so the converter finds the old layout by its list tags). The "no backup copy, no note, doesn't mark changed" tail applies to version 17 loads; for a converted-on-open file see Question 5. Touches 04 S23 (load failure message), S100 (repair notice).

### C6. 04 S26 and S67 neighbours (a missing box, and loops, at load)

Current S26: "It should finish loading (refuse with a message, never hang) when an action names a child action that is missing."

New S26: "It should finish loading, never hang, when a connection names a box that is missing: the connection is left out and the profile says so once (05 S67). A file that holds a loop with no Wait box in it still loads; Health names the boxes, and the profile leaves those boxes out when it runs, with the rest running as usual."

Why: R4, section 7. Today a loop fails the whole build at depth 64; the design changes that to leaving out only those boxes. Touches 05 S67, S144 (new text), 06 (engine; the lead's other draft).

### C7. 04 S31 (order in memory)

Current: "It should keep the action order of the file in memory, and keep actions already in the library (Device Pack) before them."

New: "It should keep the numbered order of the connections that leave each point, as the file has it, and keep boxes already in the profile (Device Pack, an inserted flow) before new ones."

Why: A.3. The order is saved as a number on each connection; it is the run order.

### C8. 04 S44 and S46 (mode rename and delete)

Current S44 (list of what a rename moves): "... inputs, Change Mode targets (also a running Cycle), script mode settings ..., Startup Mode, ..." [rest unchanged]

New: add "the modes in a Condition's **current mode is …** test" to the list of things a rename moves; and "a mode lane's name in the Binding Flow Editor".

Current S46 (delete): "It should, on delete, move every child mode up one level, delete the mode's inputs and the actions only they used, ..."

New: "... delete the mode's inputs and the boxes only they reached, and take the mode out of every **current mode is …** test; a test left with no mode is unfinished (05 S45)."

Why: B. The mode test names modes, so it follows rename and delete like Change Mode targets. The "boxes only they reached" wording follows Question 3. Touches 05 S71, N10.

### C9. 04 S49 (the edit lock) — the approved line

Current (the part that changes): "While a Run is going, nothing saved in the profile can be edited, and the profile must be stopped first. This covers bindings and actions (the Device Bindings, Keyboard, OSC and Logical Device pages, every action editor and the Sensitivity window, including a Change Mode action's target), modes (...) and profile settings (...). The controls that would edit are greyed out or do nothing, with no new message text; ..."

New, first sentences: "While the profile is running, nothing saved in the profile can be edited, and the profile must be stopped first. The one exception is the place of a box in the Binding Flow Editor: moving boxes and tidying the view (Tidy Everything, Tidy Selection, Align, Distribute) work while the profile is running, because a place is saved in the profile but is not part of what runs; moving a box changes nothing a press does. (The OSC page's feedback steps are the other place the lock lets something through.)"

And in the list of what is covered: "bindings and actions (the Device Bindings, Keyboard, OSC and Logical Device pages, the Binding Flow Editor, every action editor and the Sensitivity window, ...)". In the list of what is not locked, add: "the Action Library window and its Mine and Imported items (they are not saved in the profile); inserting an item into the profile is locked."

Add: "In the Binding Flow Editor, while the profile is running, looking, picking, filtering and pressing a control to see its path work; drawing, deleting and reordering connections, adding and deleting boxes, inserting flows and a box's settings are greyed out or do nothing, with no new message text; the Action Library's rows are greyed for dragging in; the one running note reads only "The profile is running."."

Why: F (F.3 b, approved by the user, "04 S49 line approved"). Preview is not available while the profile is running (N24). Touches 05 S32, S36, S101, 06.

### C10. 04 S68 and S69 (input items, the root action)

Current S68: "It should keep one input item per device, input and mode; an input with no actions is not written to the file."

New S68: "It should keep one binding start per device, input and mode; a binding start with no connections out of it and no boxes placed for it is not written to the file."

Current S69: "It should keep each binding's root action and behaviour ("Treat as"); an axis or hat treated as a button needs its virtual button settings or the profile is refused."

New S69: "It should keep each binding's start (the control's box, with its numbered connections out) and behaviour ("Treat as"); an axis or hat treated as a button needs its virtual button settings or the profile is refused."

Why: A. The hidden root action is replaced by the binding start. Where "Treat as" is changed is Question 2 (the tree editor's header held it). Touches 05 S46, S43, N7.

### C11. 04 S70 (Treat as)

Current: "It should ask before changing "Treat as" on a binding that has actions."

New: "... on a binding that has connections out of its start."

Why: A. Words only.

### C12. 04 S71 (delete, sharing)

Current: "It should remove a deleted action and its children from the library unless another input uses them; a shared action stays."

New: "It should, when a box is deleted, remove it and every connection to and from it. A box that another binding's connections still reach is not affected. What happens to boxes that were reached only through the deleted box is Question 3; this text assumes they stay, with an open end where the connection was (a)."

Why: A, A.2. "Children" no longer exist: there are no lists, only connections. Today's "shared action stays" becomes the plain rule that a box with several connections in is one box (A.2); deleting one binding's connection to it never deletes it. Touches 05 S47, S58-S63, glossary row 146 ("shared").

### C13. 04 S72 (ids)

Current: "It should give actions added twice (Device Pack, History) new ids so they never clash."

New: "It should give boxes and connections added twice (Device Pack, History, an inserted flow) new ids so they never clash; a box keeps its place when it gets a new id."

Why: E, E.2, R18. Stage 2 for flows; Stage 1 for the rest.

### C14. 04 S73 and S74 (snapshots)

Current S73: "It should take a snapshot of any input (unfinished actions left out of the snapshot and of their parents), and refuse a snapshot it can't read before changing anything."

New S73: "It should take a snapshot of any input: its binding start, every box and connection reachable from it, and their places (unfinished boxes left out with their connections); and refuse a snapshot it can't read before changing anything. A snapshot that reaches a box shared with another input keeps that box shared."

Why: A. Places ride along (E); History's comparison skips them (08 S15). S74 ("keep an action another input still uses (shared stays shared) and keep ids") only needs "box" for "action".

### C15. 04 S75 (pick lists)

Current: "It should offer in pick lists and Reuse only actions an input uses, plus the one being edited, and show a draft copy instead of its original."

New: "It should offer in pick lists (Merge Axis, Dual Axis Deadzone, Reference if it stays) only boxes a binding reaches, plus the one being edited, and show a draft copy instead of its original."

Why: A. See Question 6 about Reference.

### C16. 04 S76 (order)

Current: "It should let bindings on one input be reordered by drag."

New: "It should let the connections leaving one point, and the bindings of one input, be put in a different order; the order is shown as a number on each connection and is the order they run in."

Why: A.3. The gesture belongs to page 16; this statement keeps the rule that the order is the user's. Touches 05 S80.

### C17. 04 S8 / S17 (places and unsaved marks)

No text change until Question 4 is answered (does moving a box make the title show `*`, and is it an Undo step). The draft rule I propose: "Moving a box counts as an edit (the title shows `*`; it is one Undo step) but makes no History entry (08 S15)."

---

# Part 2: page 05, Actions and editors

## A. Which actions exist and which are offered

### C20. 05 S3 (the built-in actions)

Current: "The built-in actions are part of the program: the 29 built-in actions are the only ones, and nothing can add one or replace one by name, tag or QML type."

New: "The built-in actions are part of the program: the 29 built-in actions plus **Wait** are the only ones, and nothing can add one or replace one by name, tag or QML type. Each action declares itself once, in its own file: its tag, shown name, heading, accepted inputs (button, axis, hat), connection points, whether it changes the value, and whether it keeps running while the profile is paused. The program's list of actions, the rules, the Insert menu, the Action Library, Help, Health and the row summaries all read those declarations. A test fails for an action with no declaration, and for a declaration with no action."

Why: R6, C. If the Reference action goes (Question 6) the count is 29 with Wait replacing it. Touches 05 S1, S11.

### C21. 05 S4, S5, S9, S10 (what is offered where)

Current S4: "Add Action should list only actions that suit the input's behaviour (axis, button, hat, key)." S5: "A key, and an axis or hat treated as a button, should be offered the button actions." S9: "Map to vJoy should be offered only when at least one vJoy device can be an output." S10: "Text to Speech should be offered for buttons and keys."

New S4: "The Binding Flow Editor's Insert menu, the canvas menu and the Action Library's **Fits** filter list only the actions that suit the control being edited (axis, button, hat, key); with Fits off the library lists everything. Add Action is gone from the row menu (it is **Edit in Flow Editor**, 02 S?, page 16)."

S5, S9, S10 stay, with "offered" meaning offered by those three places.

Why: pages, J, R17. Touches 01 (toolbar and menus), page 16.

### C22. 05 S6 and S8 (Add Action menu order and the right-click menu)

Current S6: "Add Action should follow the order and hiding set in Options > Actions > Add Action Menu; Root is never listed." S8: "The action's right-click menu should offer the first three actions of that order as quick adds and the rest under Map to / Axis and Hat / Logic and Timing / Other, matching the Options list."

New: see Question 7. Draft text assuming a): "The Insert menu and the canvas menu follow the order and hiding set in Options > Actions > Add Action Menu: the first three as quick adds, the rest under Map to / Axis and Hat / Logic and Timing / Other. The Action Library's Plain actions list uses the same headings."

Why: C. The design says the registry feeds "the palette, menus" but does not say whether the Options list survives.

### C23. 05 S11 (Help topics)

Current: "Every action should have a Help topic."

New: "Every action, Wait included, has a Help topic, and the Binding Flow Editor and the Action Library have their own."

Why: K, section 6 (Help). Touches 01 Help list.

## B. The binding rows (Device Bindings, Keyboard, Logical Device, OSC)

### C24. 05 S14-S17 (rows and children)

Current S16: "Each child row should name the action type and where it goes (vJoy output label, keys, mouse button or "Motion", profile/program/sound file name, mode)." S17: "Containers (Chain, Tempo, Condition, Double Tap, Smart Toggle, Description, Reference) should show the actions inside them; an empty container shows as an empty sequence."

New S16: "A binding's row shows its output chip as today when the binding is plain (one output and nothing else). Any other binding shows a small path of tags built from the binding summary: the kinds of the boxes in order, forks as splits with the name of each connection point (short / long, true / false), joins back into one output, and a repeat as the sign for repeats. Each tag names the action type and where it goes, as the output chip does today (vJoy output label, keys, mouse button or "Motion", profile/program/sound file name, mode)."

New S17: replaced by N5 (hover chart) and N6 (opening the editor). The rows no longer show the actions inside containers as child rows; the tree editor is removed from the four pages.

Why: "pages" (R15). The row text has one owner, the binding summary (`binding_summary.rs`). Touches 05 S142 (C48).

### C25. 05 S20-S34 (the action pane)

The action pane beside the list goes (R15, "the tree editor is removed; the 31 per-action settings forms stay"). Each current statement and what happens:

- **S20** "Clicking a parent row, a child row or Add Action should open the action editor beside the list ..." → "Clicking a row selects it. **Edit in Flow Editor** (row menu), a double-click or Enter on a row, the toolbar's **Flow Editor** button and dropping an Action Library item on a row open the Binding Flow Editor at that control (page 16). A box's settings open from the box (N4)." [J, pages]
- **S21** "Edits in the pane should not change the input until OK." → "Edits in a box's settings dialog do not change the binding until OK." (stays, new subject)
- **S22** "OK should write the pane's actions onto the input, keep the profile unsaved until File > Save, and keep the pane open on a fresh copy unless "Close pane after OK" is selected." → "OK writes the box's settings, as one Undo step, keeps the profile unsaved until File > Save, and closes the dialog." The "Close pane after OK" setting is gone (see S23).
- **S23** "Close pane after OK and the pane width should be remembered between sessions." → removed (statement retired); the Flow Editor's panels, zoom and window place are remembered as every tool window's (page 14 `ToolWindowMemory`).
- **S24** "OK with nothing changed should do nothing (no Undo step)." → stays for the settings dialog.
- **S25** "Removing every action in the pane then OK should clear the input, as an Undo step." → retired; deleting the boxes of a binding is one Undo step per delete (C32); the row menu's **Delete actions…** clears the whole binding as one step after the shared question (S48).
- **S26** "Closing the pane (X), opening another input, leaving the page, Load, New or Quit with unsaved pane changes should ask Save / Discard / Cancel ..." → stays, for a box's settings dialog that has unsaved changes: closing it with X, closing the Flow Editor, Load, New or Quit asks Save / Discard / Cancel.
- **S27** Discard / X with no changes leaves the profile exactly as before → stays ("Cancel" in the dialog).
- **S28** "Changing the toolbar Mode should close a pane with no changes; a pane with changes stays and OK writes to its own input and mode, named "(in <mode>)"." → "Changing the mode on the bar does not close a box's settings dialog; its title names the box, the control and the mode it belongs to ("Tempo · T.16000M · Button 3 · Mode Default"), and OK writes to that box."
- **S29** rename / delete of the pane's mode → rename: the dialog follows; delete: the dialog closes and says "The mode X was deleted, so its action editor closed." (both only while stopped, 04 S49).
- **S30** "Loading another profile should close an open pane." → stays for the dialog and for the Flow Editor window's open controls (it follows the new profile).
- **S31** "The list's Delete should be hidden and refused for the input open in the pane." → retired (the dialog is modal on its window; Delete is in the row menu on the page).
- **S32** "While the profile runs, editing should be locked (pane contents greyed, Undo/Redo off)." → "see 04 S49 (C9)."
- **S33, S34** (a draft never makes the profile look unsaved; saving with the dialog open leaves the draft untouched) → stay.

Why: pages, F. Edge case (design section 7): a stale draft is refused as today: "This input was changed while its action editor was open." Touches 04 S9 (C2), 05 S164 (pane title), 05 Q8, Q11 (section 9 items in Part 3).

### C26. 05 S164 (pane title), S135

Current S164 (pane title): "The action editor pane's title is followed by the mode it belongs to, in small grey letters: for example "Map to vJoy in Default mode" (the mode's name)..."

New: "A box's settings dialog is titled with the action, the device, the control and the mode ("Tempo · T.16000M · Button 3 · Mode Default"). A binding page's row editor beside the list no longer exists." Stays "mode it was opened for" when the mode on the bar changes.

Current S135: "When the list (min 360), the open action pane (min 420) and the Appearance panel (360) don't fit side by side, the Appearance panel closes; ..."

New: "... the list (min 360) and the Appearance panel (360) don't fit side by side ..." The action pane is gone; the rest of S135 stays.

## D. Undo and Redo

### C30. 05 S35 (Undo and Redo)

Current: "Undo/Redo should step back and forward through each OK and each Delete, 50 steps." [tags unchanged] and as changed by S127 (one Undo for OK, Delete and layout changes).

New: "The profile model owns one Undo list for bindings, used by the Binding Flow Editor and the four binding pages. Each change to the connections (draw, delete, reorder), each box added or deleted, each insert of a flow, each OK in a box's settings and each Delete actions… is one named step; **Undo** and **Redo** are in the Binding Flow Editor's Edit menu (Ctrl+Z, Ctrl+Y) and the shared Undo bar on the pages, and the last change is named in the Flow Editor's status bar and the pages' bar ("Last change: ..."). Ctrl+Z in either window takes back the latest change from either. The list keeps 50 steps."

Why: R9, R10, F (F.1, F.2), correction 9. The "50 steps" figure is carried over; the design is silent about it (Question 8). Touches 05 S127, 04 S46a (Manage Modes keeps its own list, unchanged).

### C31. 05 S36-S41 and S127

- **S36** "Undo/Redo should wait while an action is open in the pane, and while the profile runs." → "Undo and Redo wait while a box's settings dialog is open (the dialog is modal on its window; on the binding pages the dialog opens over the page), and while the profile is running (04 S49)." The move of a box while running: Question 4.
- **S37** "Opening another device or profile should start with no steps." and S127 "layout steps survive a profile load (as 06 S83); switching device clears all steps" → "The list belongs to the open profile: opening or loading another profile starts with no steps, and switching the device on a page does not clear it (the list is not per page)." Why: F.2, the list is owned by the profile model. Whether the groups / order / names steps (module-file data, 05 S122a) go into the same list is Question 9.
- **S38** "A step whose mode was renamed should follow the rename; a step for a deleted mode should be dropped." → stays (also a step that names a mode in a mode test).
- **S39** "A step that can't be played should stay and say "That change couldn't be put back."" → stays.
- **S40** "Undo should never make the profile unloadable; an unfinished Merge Axis, Deadzone or Reference placeholder is left out of the step." → "an unfinished box is left out of the step together with its connections".
- **S41** "Undo should keep a shared action shared (the same object for both inputs)." → "Undo keeps a box with several connections in as one box (its one memory)."
- **S127** "One Undo covers OK, Delete, the Sensitivity window's Save and Remove (one step per axis written, S156, S159) and layout changes ..." → the first part stays on the one list (the window's pieces are boxes and connections now, C47); the layout part is Question 9.

Why: R10, F.2.

## E. Editing inside an action

### C32. 05 S42-S50 and S56

- **S42** (label), **S44** (press/release switches; both off shows "This action is off, so it never runs."), **S50** (Response Curve type keeps points) → stay, in the box's settings dialog.
- **S43** "The binding's free text is the **Note** (root action label); it shows on the Device Bindings list's input row and on the Keyboard page's key row." → "... the Note (the binding start's label); it is edited in the control box's settings (Question 2) and shows ..."
- **S45** "An action with a problem should show a warning or error icon with the reason on hover; an error means Save will leave it out and asks first ("Save without them")." → "A box with a problem shows the warning or error mark on the box in the Binding Flow Editor and on its tag in the row's small path, with the reason on hover; an error means Save will leave it out with its connections and asks first. The mark follows every change in the open settings dialog at once (as 05 S45 says today)." A Condition with an unfinished condition, **including a "current mode is …" test with no mode**, counts as an error (04 C8).
- **S46** "Changing "Treat as" should ask first when the binding has actions, and remove them on yes." → "when the binding has connections out of its start, and remove them on yes" (04 C11).
- **S47** "Deleting an action in an editor should remove it and its children from the profile unless another input uses it; moving it keeps it." → "Deleting a box removes it and its connections; moving a box (its place) keeps everything." Plus the Question 3 rule for boxes downstream.
- **S48** "Removing a binding with actions should ask first." → stays (row menu **Delete actions…**).
- **S49** "Hat as Buttons 8 way -> 4 way should ask before dropping a direction that has actions." → "... a direction that has connections out of it."
- **S56** "Chain's empty sequences and their order should survive save and reload." → "Chain's numbered connection points and the connections on them, in order, survive save and reload; a step with nothing on it stays." How a step is added or removed: Question 10.

Why: A, R9, R15.

## F. Shared actions

### C33. 05 S57-S63 and S120

The "shared action" is now plain: one box with several connections in (A.2). The statements keep their rules, in these words:

- **S57** "The Merge Axis and Deadzone lists should offer the one being edited, the new one from "+", and those an input uses; never deleted or replaced ones; a pane copy hides its original." → "The Merge Axis and Dual Axis Deadzone pick lists offer the one being edited, the new one from "+", and the boxes a binding reaches; never deleted or replaced ones; a settings draft hides its original." (Kept as a picker in the settings dialog, see Proposals 4.)
- **S58, S59** ("+" makes a new instance; choosing an existing one keeps its own name) → stay.
- **S60** "Reference should let you share an existing action of the same input type ... or Duplicate it" and **S60a, S60b, S61** (the Reference list) → Question 6.
- **S62** "OK on an action two inputs share should change it for both." → "OK on a box that connections from more than one binding reach changes it for all of them: it is one box with one memory." (A.2)
- **S63** "Picking a shared action in the pane should edit a copy until OK." → stays for the dialog.
- **S120** "A new Merge Axis or Dual Axis Deadzone added with Add Action should join the first instance there is ..." → "... inserted with the Insert menu or dropped from the Action Library ..." Rest unchanged: **Use This Axis** takes the axis whose actions are open.
- The settings dialog shows **Shared with …** (glossary row 146) for a box that connections from more than one binding reach.

Why: A.2, the glossary's "shared". Touches 04 S71 (C12).

## G. Saving and loading

### C34. 05 S64-S71

- **S64** "Every action should survive save and load for every input type it supports." → "Every action, with its connections, its numbered order and its place, survives save and load for every input type it supports."
- **S65** "Save should write only actions an input uses (...)" → see 04 C4.
- **S66** "Save should ask before leaving out unfinished actions (Save without them / Cancel)." → stays; "unfinished boxes" and 04 C3.
- **S67** "A profile naming a missing child action should open (no hang); the missing child is dropped on save." plus the message "1 action is missing from this profile and was left out: Button 3 (Default)." → "A profile with a connection to a missing box opens; the connection is left out in memory and the same message is said once per load, naming the control and mode; the file changes only at Save."
- **S68** "A Play Sound or Load Profile whose file is missing should not stop the profile opening; ..." → unchanged.
- **S69** "A profile with an action type this program doesn't have should open; the unknown action is kept unchanged (saved back as it was, ...)." → "... the unknown box is kept unchanged with its connections and place (saved back as it was; a point it has that this program doesn't know is kept as a raw connection)." Question 11.
- **S71** "Changing a mode's name should update Change Mode actions that name it." → "... and the **current mode is …** tests that name it" (04 C8).

## I. At run

### C35. 05 S80 and S80a (value passing)

Current S80: "Each binding should run its actions in order; a value changed by Response Curve (and Split Axis) is what later actions see."

New S80: "A press goes along the connections of its binding. Connections leaving one point run in the order of their numbers. A box with several connections in runs each time any of them brings it something, with that connection's value. A box that changes the value (Response Curve, Axis Sensitivity) has an **out** point, and the changed value goes only along the connections from that out point; boxes on other points get the value as it arrived."

Current S80a: "A value changed inside a Condition's TRUE or FALSE list is what the actions after the Condition in the same list see (unlike Split Axis, Q10). So a Condition can choose between two Axis Sensitivity actions and the outputs follow it once."

New S80a: "A Condition has a true point and a false point and passes nothing on after them. To choose between two Axis Sensitivity boxes and send one output, connect the out point of each to the same output box: the output box has two connections in, one memory, and runs once for the one that fired."

Why: A.2, A.3. Split Axis: Q10's decision stays: Split Axis's change stays inside its two points (05 Q10 recommended it; it is in the "was code only" state). Touches 05 S152, S153, N16 (Sensitivity pieces), 06 (the engine).

### C36. 05 S81, S89-S92, S95, S99, S101

- **S81** "One failing action should not stop the other actions or release handling for that input." → "... the other boxes on other connections ..."
- **S89** "Chain should check its timeout on a press only and release the step that was pressed; with no sequences it does nothing." → "with no steps connected it does nothing".
- **S90, S91** (timers on the input thread; cancelled at Stop) → add Wait to the list: "Tempo, Double Tap, Smart Toggle and Wait".
- **S92** "A macro should stop with Stop ..." → stays; and N2 adds the same for Wait loops.
- **S95** (Pause) → the "input with Pause and Resume or Load Profile keeps working" part reads from the declaration "keeps running while paused" (C20). A Wait loop already running when the profile is paused: Question 12.
- **S99** "Run should not run unfinished actions." → "... unfinished boxes; boxes in a loop with no Wait box are left out too (04 C6); the rest runs."
- **S101** "Edits made while stopped take effect at the next Run; nothing is edited while running." → "... except the places of boxes (04 C9)."
- **S107** "Damaged: a profile with a broken action reference opens; ..." → "a broken connection".

## M. Device Bindings page on the shared base

### C37. 05 S121, S126

- **S121** "The Device Bindings page should be built in the style of the Logical Device page, on the shared pieces (`control_layout.py`, `ActionPane.qml`, `ControlTree.qml`, ...) ..." → the shared pieces lose the action pane and the tree editor (ActionPane, ActionNode, RootActionNode, ActionDragDropArea, InputItemBinding, InputItemBindingConfigurationHeader); the four pages keep the list, groups, Find bar and Appearance, and show small paths (C24).
- **S126** "Rows work as on the Logical Device page: clicking a row opens the pane; the right-click menu holds **Add Action**, **History**, **Delete** and **Rename**; axis rows also hold **Sensitivity…** ..." → "clicking a row selects it; double-click or Enter opens the Binding Flow Editor at that control; the right-click menu holds Undo, Redo, **Edit in Flow Editor** (replacing Add Action), Rename, History, Find uses…, Module Setup…, Appearance… and Delete actions…; axis rows also hold Sensitivity… ..." (picture 02).

Why: J, R16. Touches 01 (toolbar button, Tools › Mapping), page 16.

### C38. 05 S137, S138, S142

- **S138** "On the source device's page ... each action row whose Map to vJoy can't be sent (S137), nested ones in Condition, Chain, Tempo and macros included, shows the red ⚠ with the same tooltip; ..." → "... each row whose binding holds a Map to vJoy that can't be sent shows the red ⚠ on that tag of its small path (and on the output chip of a plain binding), with the same tooltip; in the Binding Flow Editor the box shows it."
- **S142** "... shows, after the input's name, its **Bindings**: the word "Bindings", then the count "[n]" ..., then one code-style box per target" → stays for a plain binding; a non-plain binding shows the small path in place of the targets' boxes, after the same word and count (C24). The count and targets come from the same boxes as before.

### C39. 05 S144 (no move into a child)

Current: "An action can't be moved into its own child (a container dropped onto one of its own descendants is refused), and a move to a container that doesn't exist leaves the action where it was (upstream 86ea050c)."

New: "A connection that would make a loop with no Wait box in it is refused as drawn; a connection to a box that doesn't exist is not made. A loop through a Wait box is allowed."

Why: A.4. There are no containers to drop onto; the same intent is the loop rule (04 C6). Gap noted: this text replaces upstream-sync behaviour with a new rule.

## N. Axis Sensitivity (the window's own pieces)

### C40. 05 S154, S156, S157, S160 (pieces the window writes and reads)

- **S156** "Precision on: a Condition testing the button (**Pressed** for Hold, **Toggled on** for Toggle; S161) with Axis Sensitivity (Precision) in TRUE and Axis Sensitivity (Normal) in FALSE, then the outputs once (S80a)." → "Precision on: a Condition testing the button ... with a connection from its true point to Axis Sensitivity (Precision) and from its false point to Axis Sensitivity (Normal), and a connection from the out point of each to the axis's outputs, which run once (C35)."
- **S157** (recognising its own pieces: "a Condition with one button or key test whose TRUE and FALSE lists each hold one Axis Sensitivity or one Response Curve") → "... whose true and false points each have one connection to an Axis Sensitivity or a Response Curve, whose out points go to the outputs".
- **S154** and **S160** keep their words; only "the Condition's lists" becomes "points" where it says lists.

Why: A.3. Touches the Sensitivity window's tests.

## O. Section 12 style items of page 05 not changed

S163 (Response Curve live dot), S166-S181 (the Sensitivity window's own Undo, the Response Curve editor), S182-S187 (Text to Speech, Play Sound, Link…, Map to vJoy button hats, Xbox off) are about a box's settings and stay as they are; they open from a box in the Binding Flow Editor as they do from the pane today.

---

# Part 3: new statements

Each: `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (X)] (not built yet: BINDING-FLOW stage n)` as noted.

- **N1. The Wait action.** Wait waits at least 10 milliseconds, then passes on along its connection. Its settings are the wait time (at least 10 ms) and a repeat: **while held**, **a number of rounds**, or **until pressed again**. Wait is offered on buttons and keys (Question 13). [R4, A.4, A.5; stage 1]
- **N2. A loop goes round only through a Wait box.** The loop goes round again after each wait: while held, it stops when the control that started it is released, even after a mode change (as a Hold macro does, 06 S38); with a number of rounds it stops after the last round; with until pressed again, the next press of the control stops it. Stopping the profile ends every loop at once (as 05 S92). A mode change does not stop a loop. A Condition box inside the loop can end it early. [A.5; stage 1]
- **N3. A press while a Wait loop is running** follows Macro's rules: while held, the press is ignored (only the release of the control that started it stops it); until pressed again, the press stops it; a number of rounds, the press is queued and the rounds play once more after the current ones. [A.6; stage 1]
- **N4. A box's settings.** Double-click on a box, or Enter on a selected box, opens the settings of its action in that action's own editor, as a dialog with OK and Cancel; the box stays outlined. OK applies the settings as one Undo step; Cancel changes nothing. The status bar names what is being edited. The dialog's title is C26's. [R9, F.1; stage 1; picture 04]
- **N5. The row's small picture on hover.** Hovering over a non-plain row shows a small chart of its binding with **Edit in Flow Editor** beside it. [pages, R15; stage 1]
- **N6. Ways to open the editor from a row.** Double-click or Enter on a row, **Edit in Flow Editor** in the row menu, and dropping an Action Library item on a row all open the Binding Flow Editor at that control, the last with the item inserted (page 16, which owns the editor's statements). Each is a declared control-API action (13 S119-S127). [J, R16; stage 1, the drop stage 2]
- **N7. The control's box.** A binding's start in the editor is the control's box. Its settings (double-click) hold "Treat as", the virtual button settings an axis or hat treated as a button needs, and the Note (Question 2). [A, pages; stage 1]
- **N8. Container settings forms.** The settings forms of Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle and Hat Buttons keep only their own settings. What used to be lists inside them (true / false, short / long, single / double / short / long, positive / negative, lower / upper, the Chain's steps, one per Hat direction, Smart Toggle's and Merge Axis's one list) are the box's connection points, connected on the chart. The form shows a line that says so ("Short press and Long press are this box's two connection points: connect them on the chart."). [C, correction 11; stage 1; picture 04]
- **N9. Connection points.** A box's connection points are named by its declaration (C20); some actions have a numbered set (Chain's steps) or one per direction (Hat Buttons); a value-changing box has an **out** point. A connection starts at a point and ends at a box. [A, A.3, C; stage 1]
- **N10. Condition: "current mode is …".** A Condition can test **current mode is …**: one or several modes, with **Any** (true when the current mode is any of them). It follows a rename and a delete (04 C8); an empty list is an unfinished condition (05 S45). A new mode test starts on the mode shown on the bar (my detail; small, not decided, see Proposals 6). [R5, B; stage 1]
- **N11. Modes in the editor.** Each mode is a lane with a drawn Mode gate (active / inherited from … / not active). Claim and Pause are drawn, read-only gates. None is saved as a box. A binding in a mode that inherits it is shown in the child lane and runs from the parent when the child has none, as today (04 S43). (Statement owned by page 16; kept here as a pointer so 04 S43 is cross-referenced.) [B, R8; stage 1]
- **N12. Loops at load.** (04 C6 holds the text.)
- **N13. Places.** A box's place is saved on the box once it has been moved; History's comparison skips places (08 S15); unplaced boxes (new, converted, imported) are laid out automatically; a place rides with the box into Export, a Library configuration, Restore, a Device Pack and a flow. [E, I; stage 1]
- **N14. Unreached boxes.** A box nothing reaches is kept and saved (04 C4) and shown in the editor. [helper; stage 1, the hint stage 3]
- **N15. Inserting a flow into a binding.** An inserted flow's boxes join the binding; its **open end** is where a connection came in from outside; dropping a control from the Setup tree on an open end connects it. Statement owned by page 16; here only: the insert is one Undo step, and nothing is replaced (04 C13). [E.2, R18-R20; stage 2]
- **N16. One memory.** A box with several connections in is one live box with one memory: two controls feeding one Smart Toggle flip the same toggle. Separate memories mean two boxes. [A.2; stage 1]
- **N17. Open settings and a changed binding.** While a box's settings are open and the box is changed from another window, the editor follows; OK on a stale draft is refused with "This input was changed while its action editor was open." (as today). [section 7; stage 1]
- **N18. Moving boxes while the profile is running** (04 C9 holds the text; listed so this page cross-refers it from S36 and S101). [F.3; stage 1]
- **N19. Action Library items and the Add Action menu.** Plain actions in the Action Library are the same actions the Insert menu offers. [R17; stage 2]

---

# Part 4: sections 10, 11, 12 (and 2-5, 9) changes

## Page 04

### Section 10 (known gaps), new entries
- **BINDING-FLOW-04-MODEL** (open, not built, stage 1; D-BINDING-FLOW A, E): code differs from S1, S14, S25 (reads 14-16, writes 16, no connections, no places), S31, S68, S69, S71, S72, S73, S75, S76. Fix starts with a failing test per statement (Part 5).
- **BINDING-FLOW-04-LOCK** (open, stage 1, F.3): S49 has no moving-boxes exception; the edit lock (`profile_model/load.rs` `editing_locked`) refuses moves. Test first: a move while the profile is running passes, a connection edit is refused.
- **BINDING-FLOW-04-MODETEST** (open, stage 1): S44 and S46 don't know the mode test.
- **BINDING-FLOW-04-LOOPLOAD** (open, stage 1): a loop in a file fails the whole build at depth 64 (`wiring.rs:16-17`) instead of leaving only those boxes out.
- Existing gap 3 "Code differs ... 0" etc. are untouched.

### Section 11 (tests), new rows
BINDING-FLOW (04): version 17 round trip with connections, order and places; the loaded-loop rule; the lock's exception; snapshot carries places and History skips them; delete and rename reach the mode test; shared box stays one box (list in Part 5).

### Section 12 (review), new rows
| S1, S14, S25, S31, S68, S69, S71, S73, S76 | 2026-12-23 (D-BINDING-FLOW A, A.2, A.3, E; user: the BINDING-FLOW design): bindings are boxes and connections, saved in version 17, replacing the action lists; places are saved on boxes and skipped by History; the converter reads 14-16 (L). Not built. |
| S49 | 2026-12-23 (D-BINDING-FLOW F.3; user: option b "the Flow window follows 04 S49 plus moving boxes and tidying the view"): one line added to S49: a box's place passes the lock. Not built. |
| S26, S44, S46 | 2026-12-23 (D-BINDING-FLOW A.4, B): loops load, Health names them; the mode test follows rename and delete. Not built. |

### Sections 2, 3, 4, 5, 9 (housekeeping for the lead)
- Section 2 (files): add `core/src/profile_model/` connections and the one Undo list, `profile_xml.rs` version 17, `binding_summary.rs`; the tree editor QML files to be removed.
- Section 3 (owns): the profile owns boxes, connections, places and the one binding Undo list; section 4 rows "Device Bindings page: add / delete / reorder binding" and "edit actions in a binding" become the Flow Editor's; section 5: History (skips places), Device Pack and Library carry places and connections.
- Section 9: no old question changes, but Q6-Q8 of page 05 (below) are touched.

## Page 05

### Section 9 (questions), items superseded
- Q4 (a new key has no binding to add to) and Q5 (Keyboard page edits the live profile): the pages no longer edit; both retire into the Flow Editor.
- Q8 (pane OK after another tool changed the input): replaced by N17's stale-draft refusal.
- Q11 (a pane open while the profile runs: read-only, "Stop to edit"): the pane is gone; the settings dialog is greyed while the profile is running (04 C9).
- Q12 (Chain's "remove sequence" leaves its actions in the library): replaced by removing a connection point deleting its connections (C32, S56).
- Q18 (unused code: catalog quick editor, `addSequence`, ...): the tree editor's removal covers it; no dead code left.
- Q10 (Split Axis changes the value in place): decided as recommended, and now the Split Axis has no out point, so its change stays inside its two points (C35).

### Section 10 (known gaps), new entries
- **BINDING-FLOW-05-PANE** (open, stage 1): the action pane and the tree editor still exist (about 1,470 QML lines, four pages); S20-S34 are rewritten in C25. Test first: no page opens a pane; every page's row menu has Edit in Flow Editor.
- **BINDING-FLOW-05-DECLARE** (open, stage 1): the seven partial lists of kinds (run factory, profile rules, `qml/action_kinds.js`, `usages.rs`, `profile_model/actions.rs`, the shown names in `actions/validity.rs` and `binding_summary.rs`) are not one registry (C20); `action_kinds.js` keeps its control-API part (correction 7).
- **BINDING-FLOW-05-VALUE** (open, stage 1): the Condition's lists pass the value to later actions (S80a today); no out point.
- **BINDING-FLOW-05-WAIT** (open, stage 1): there is no Wait action; the Condition has no mode test.
- **BINDING-FLOW-05-UNDO** (open, stage 1): each page has its own Undo list (`control_layout/state.rs:40, 97-98`).
- **BINDING-FLOW-05-SENS** (open, stage 1): the Sensitivity window writes and reads Condition lists (S156, S157).
- **BINDING-FLOW-05-DUP164** (map bug, any time): S164 is used three times; renumber the two later ones (Proposals 9).

### Section 11 (tests), new rows: see Part 5.

### Section 12 (review), new rows
| S3, S4-S11 | 2026-12-23 (D-BINDING-FLOW C, J; user): one declaration per action kind; Insert menu and Action Library replace Add Action. Not built. |
| S14-S17, S20-S34, S121, S126, S138, S142 | 2026-12-23 (D-BINDING-FLOW pages; user, "the binding pages show small pictures, editing happens in the Flow window"): rows show small paths; the action pane and tree editor are removed; each box's settings open as a dialog with OK / Cancel. Not built. |
| S35-S41, S127 | 2026-12-23 (D-BINDING-FLOW F.2; user): one Undo list owned by the profile model. Not built. |
| S57-S63, S120 | 2026-12-23 (D-BINDING-FLOW A.2): a shared box is one box with several connections in; one memory. Not built. |
| S80, S80a, S144 | 2026-12-23 (D-BINDING-FLOW A.2, A.3, A.4): out points, numbered order, loops only through a Wait box. Not built. |
| S154-S160 | 2026-12-23 (D-BINDING-FLOW A.3): the Sensitivity window's pieces are connections. Not built. |
| N1-N3 | 2026-12-23 (D-BINDING-FLOW A.4-A.6): the Wait action and Macro's repeat, stop and re-press rules. |

---

# Part 5: tests the statements need

(one line each; each must fail on today's code)

1. N16 / S62: two controls flip one Smart Toggle (today: two memories).
2. S80: connections leaving one point run in their numbered order; reorder changes the run order.
3. S80, S80a: out-point value goes only along the out connections; Condition's two Axis Sensitivity boxes into one output run it once.
4. N1: Wait below 10 ms refused or raised to 10; Wait repeat while held / rounds / until pressed again, on the fake clock.
5. N2: release ends a held loop after a mode change; Stop ends every loop; a mode change doesn't stop one.
6. N3: a press while a Wait loop runs: ignored / stops / queued, by repeat kind.
7. S144 (new): a loop without a Wait box is refused as drawn; with a Wait box it is allowed.
8. S26 (new): a file with a loop without Wait loads; Health names it; the Run leaves only those boxes out.
9. N10: Condition mode test: any-of-several, follows rename, delete, empty list is unfinished.
10. S25: version 17 round trip; version 16 refused with the converter message; a version 14 or 15 file likewise.
11. S1, S14, N13: places saved on boxes, History comparison skips them, a place rides with Export, Restore and a Device Pack.
12. S49: moving a box while the profile is running passes; every other Flow Editor edit is refused; Undo grey while running; Preview not offered.
13. S35-S37, S127: one Undo list shared by the Flow Editor and the pages; Ctrl+Z in either takes back the latest; switching device doesn't clear; loading a profile clears.
14. S16, S142: row text from the binding summary: plain = output chip; fork, join, repeat tags; ⚠ on the tag that can't be sent (S138).
15. S126: Edit in Flow Editor on all four pages; double-click and Enter open the editor at that control; no tree editor on any page (no dead code).
16. N4, S21-S24: a box's settings open and close with OK / Cancel; OK one Undo step; unchanged OK does nothing; a stale draft is refused.
17. N8: each of the 10 container forms keeps only its own settings; their points exist in the declaration.
18. S3, C20: the guard test (an action with no declaration, a declaration with no action; points).
19. S56, S49 (Hat as Buttons): numbered points and per-direction points survive save and load; 8 to 4 asks.
20. S71, S47: delete a box removes its connections; the Question 3 rule (a or b) on its downstream boxes.
21. S73, S74: a snapshot keeps a shared box shared and carries places.
22. S156, S157: the Sensitivity window writes and recognises its pieces as connections.
23. S67, S107, S69: a missing box, a broken connection and an unknown action kind load, keep what they can, and say so once.
24. S43 and N7: the Note and "Treat as" edited in the control box's settings (Question 2).
25. S4, S6: Fits and the menu order follow Options (Question 7).
26. 04 S44, S46: rename and delete reach the mode test; 04 S72: ids new on insert, place kept.

---

# Proposals for the user (not written into the statements)

1. **Keep the numbered connection order out of sight until it matters.** The design shows a number on every connection (A.3). A number on a connection that is the only one leaving its point is noise; show the number only on a point with two or more connections. Same behaviour, a calmer chart.
2. **A "Treat as" chip on the control's box.** Since the tree editor's header (which held Treat as, the virtual button settings and the Note) is going, the control's box could show its Treat as as a small label ("axis as button") and open those settings on double-click. See Question 2; this is the picture, the question is the rule.
3. **Rename "Delete actions…" in the row menu to "Clear binding…".** With boxes and connections, "actions" is wrong for a whole binding that also has a mode gate; "Clear binding" says what happens. Words only, glossary check needed (K).
4. **Drop the Merge Axis / Dual Axis Deadzone pick lists.** Because one box can have several connections in (A.2), sharing one Merge Axis between two axes is just drawing a second connection into it. The "+", the pick list and **Use This Axis** could go, along with S57-S59 and S120, and the form keeps only First axis and Second axis. This is simpler and gives a picture, but it removes a form the user has. Keep it as written until the user says.
5. **One "Undo" for a whole Tidy.** Tidy Everything moves every box; it must be one named step ("Tidy Everything"), not one per box. (Written as the draft rule; say if you want something else.)
6. **The new mode test starts on the current mode.** The design gives no starting value; "the mode shown on the bar" is the least surprising (as 05 S116 starts new checks on Pressed). Small, recorded for your OK.
7. **Show the same row picture while the profile is running.** The editor lights the last press (R14); the row's small path could light the same path for the control that was pressed (the rows already tint a held input, 05 S131). Extra, small; leave out unless you want it.
8. **Keep "Add Action" as a word on the row menu's submenu.** The picture replaces Add Action with Edit in Flow Editor, which opens a window. A user who only wants to add a Map to vJoy to a new button loses a one-step route. An **Insert ▸** submenu on the row menu (the same list as the editor's Insert menu) would add the box with no window. This is better only if you want the quick route; it is not in the design.
9. **Renumber the two later S164s on page 05** (the Deadzone rows and the pane title) when page 05 is edited; the pane title one changes anyway (C26).
10. **The status bar line "Hints: n"** (design, helper) could double as a button that selects the next hinted box; the design says "clicking goes through them", so this is only a wording check: "Hints: 4" with "Next hint" on hover.

---

# Questions for the user

Only gaps the design leaves open. Option a) is my recommendation.

1. **Is a box nothing reaches kept in the file?** The logic checker names "a box nothing reaches", so such a box can exist, but the design doesn't say whether Save writes it (04 C4, N14), and which mode lane it belongs to.
   - a) Kept and saved; it belongs to the binding and mode lane where it was placed. Why: no work is lost on a Save, and the checker's hint then makes sense.
   - b) Not saved (as today's unused library actions): it disappears at Save, with the same "Save without them" question when there is any.

2. **Where are "Treat as", the virtual button settings and the Note edited, now that the tree editor's header is gone?** The header held all three (04 S69, S70; 05 S43, S46, S49).
   - a) In the control box's own settings dialog (double-click the control's box), like every other box. Why: one gesture for everything on the chart.
   - b) In a small strip above the canvas for the picked control.

3. **When a box is deleted, what about the boxes only it led to?** Today a deleted action takes its children with it (04 S71).
   - a) They stay, each left with an open end where the connection was; the checker hints at any that nothing reaches. Why: the user deletes what they selected; nothing disappears unseen, and Undo is one step either way.
   - b) They are deleted too unless something else reaches them (today's rule).

4. **Is moving a box an Undo step, and does it make the title show `*`?** (04 C17, C9). A place is saved in the profile; History skips it. While the profile is running, Undo and Redo are greyed (04 S49).
   - a) A move is an Undo step ("Move 3 boxes"; Tidy is one step) and marks the profile unsaved; no History entry. Why: it is saved in the file, so Save must be offered; and an accidental drag can be undone when stopped.
   - b) A move marks the profile unsaved but is not an Undo step.
   - c) Neither; a place is saved only with the next real change.

5. **A file in the old layout opened from outside the data folder: converted in memory, or refused until the converter has run?** The design says "files elsewhere convert when opened" (C11) and the converter window says old files can't be opened until converted (notes, 04 C5).
   - a) Converted in memory on open, with one message, the file unchanged until Save; the original stays as it was until the user saves over it, and Save As to another name leaves it untouched. Why: that is what "convert when opened" says; nothing is lost until a save.
   - b) As a), but the first Save keeps a zip of the original beside it.
   - c) Refused with the converter's message until the converter has run on it.

6. **What happens to the Reference action?** It lets one input share or duplicate an action (05 S60-S61). Sharing is now a second connection into a box; duplicating is a copy (the design's insert makes copies). It was never built to run.
   - a) Retire it; **Share** is a connection, **Duplicate** is copy and paste of selected boxes. Why: one way to share, and the registry stays without an action that runs as nothing.
   - b) Keep it unchanged.

7. **Does Options › Actions › Add Action Menu stay?** It sets the order and hiding for the menu that Add Action used (05 S6, S8).
   - a) Stays; it orders the Insert menu and the Action Library's Plain actions list. Why: nothing the user set up is lost.
   - b) Removed; the Action Library's Simple / Advanced and Fits filters take its place.

8. **Does the Undo list keep 50 steps?** The design doesn't say.
   - a) Yes, 50, as 05 S35.
   - b) More (a flow insert and a Tidy are bigger than a single OK).

9. **Do the groups, order and name changes of the pages (module-file data, 05 S122a, S127) go into the one Undo list?** The design says the profile model owns the one binding list (R10, correction 9) but S127 today also counts layout steps in the same Undo.
   - a) Yes: the pages' Undo bar undoes the latest of either, in one order. Why: the user sees one Undo bar and one order; two lists on one page would confuse.
   - b) No: layout steps keep their own list on the page, a second Undo for layout (Edit menu: "Undo layout change").

10. **How are a Chain's steps and a Hat Buttons direction set added or removed?** The old Chain form managed its sequences; the new points are on the chart (N8).
    - a) The box's settings form has the count ("Steps: 3", Hat Buttons: 4-way / 8-way), the form adds or removes points, and removing one that has connections asks first. Why: it keeps today's form and today's question (05 S49).
    - b) Points are added by dragging a connection onto the box's "+" point on the chart.

11. **An action kind this program doesn't know (05 S69): what about its connections?** Its points are unknown.
    - a) The box is kept as raw XML with its connections and place unchanged; it passes nothing on at run time. Why: nothing is lost.
    - b) The box and its connections are dropped with the warning.

12. **A Wait loop that is running when the profile is paused (Pause action, 05 S95, 06 S36).**
    - a) The loop keeps running until its own stop rule (as a running macro does), and a release heard while paused still stops a while-held loop. Why: matches Macro; the registry's "keeps running while paused" flag is false for Wait so new presses are ignored.
    - b) Pausing stops every loop.

13. **Which inputs is Wait offered on, and is there a "once" (no repeat) setting?** The design gives three repeats (while held, a number of rounds, until pressed again) and no plain delay.
    - a) Buttons and keys only, and a fourth repeat choice **No repeat** (a plain delay, the default), so Wait is also the delay box a Tempo-less binding needs. Why: without it, a plain delay needs a loop setting that isn't one.
    - b) Buttons and keys only, three repeats only; a plain delay is a one-round Wait.

---

Written 14:56 (start) to the clock time shown by the last command; file: `E:\Claude\claude\s\386170182178\scratchpad\spec-drafts\changes-04-05.md`.
