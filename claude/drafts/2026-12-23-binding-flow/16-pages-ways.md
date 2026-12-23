# DRAFT: page 16 section 8, part 3: the binding pages and the ways in (R15, R16, C10, C12, corrections 7 and 11)

Author: agent 16-pages-ways. Started 14:56, finished 15:10 (clock of the PC, 2026-12-23).
Read: the design (all), its notes, the code map, pictures 01 and 02 (`final/`), the README, page 07 (model), writing-guide, glossary rows, and the existing statements cited below (05 S4, S6, S8, S20, S26, S31, S121, S126, S131, S137, S138, S164; 09 S129, S135; 06 S79-S84; 01 S58, S157; 04 S49; 13 S119-S127).
Nothing in the repo was changed. Statement numbers N1, N2, ... are this draft's; the lead assigns real S numbers.

Tag used on every new statement (shortened here as TAG): `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage 1)`. All statements in this part are stage 1 (R15, R16).

Decision letters used: pages (the "pages" row of the decisions table, decided 2026-12-23 ~13:30), J (ways in), K (words), F.3 (while running), F.2 (one Undo list), C (declarations).

---

## A. New statements for page 16, section 8

### The small pictures on the rows (R15, C10)

- **N1** On Device Bindings, Keyboard, Logical Device and OSC, a control row whose binding is one plain output should show that output as its chip, as today. TAG (pages). Touches: 05 S126 (rows), 05 S121 (the shared list pages).
- **N2** A control row whose binding is anything more than one plain output should show a small path instead: one tag for each box, a fork drawn as a split with its connections named (short / long, true / false), a join drawn as the branches meeting again at one output, and a loop through a Wait box drawn as a turn-back arrow with the word "repeats". TAG (pages, A, K). Touches: 05 S126.
- **N3** A control with more than one binding should show one small path for each binding, in the order of its connections out of the control (06 and 16 N-order statement owned by the engine part). TAG (pages, I). Touches: 05 S126. (How they sit on the row, stacked or folded, is open: question 3.)
- **N4** The small path should read the same on all four pages, come from the one place that words a binding (the binding summary), and change at once when the binding changes, whether the change was made in the Flow Editor, by Undo, by History restore or from another window. TAG (pages, C). Touches: 05 S126; 08 History restore statements (no change to their text).
- **N5** Hovering a row should show a small picture of that binding's chart, with its Mode and Claim gates drawn, a button **Edit in Flow Editor**, and the line "Double-click the row or press Enter to open it in the Binding Flow Editor." TAG (pages, J). Touches: 05 S126.
- **N6** The row shouldn't have the small arrow that unfolded the action tree under it, and no tree of actions should show under any row. TAG (pages). Touches: 05 S20, S31, S131 (changes below).
- **N7** The tree editor (the action pane's tree, its action rows, the drag handles that moved actions inside it, and the action row menu) should be gone from all four pages. Nothing else should edit a binding's boxes on a page: one place edits them, the Binding Flow Editor. TAG (pages, F.3 pages decision). Touches: 05 S8, S20, S26, S121, S131 (changes below); 13 S127 (the guard); `action_ids.txt` (N20).
- **N8** The 31 action settings forms should stay as they are and open from a box in the Binding Flow Editor, with OK and Cancel as today; OK is one Undo step. They shouldn't open from the pages. TAG (pages, F.1). Touches: 05 S26 (the unsaved-change question moves to the form), 16 editing statements (owned by the editor part).
- **N9** The ten forms of actions that hold other actions (Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis, Chain, Smart Toggle, Hat Buttons) should show only that action's own settings. They shouldn't show a list of child actions, an "add action here" area or a place to drop actions; the branches they had (true / false, short / long, steps, directions) are connection points on the box in the Flow Editor. TAG (pages, C, correction 11). Touches: 05 S20, S60, S67, S99 (the "child" wording); 05 S164 (axis conditions: no change).
- **N10** A form opened from the Flow Editor should say the Flow Editor window is its window to the control API, and should carry its title with the mode it belongs to, as the pane does today (05 S164). TAG (C12, correction 7). Touches: 05 S164 (pane title), 13 S119, S120.
- **N11** A Map to vJoy (or other output) box that can't be sent should show the red "⚠ <control>" and the same tooltip on its tag in the row's small path, as the action row did. Nested ones count. TAG (pages). Touches: 05 S137, S138 (changes below).
- **N12** The row menu, Find bar, filters (**Ungrouped**, **No bindings in this mode**, **Binding output not found**), groups, order, Appearance, live lights and bars, and Rename should work as today on all four pages. Only what they did through the tree is different. TAG (pages). Touches: 05 S19, S121, S125, S126, S131.

### The ways in (R16, J, C12)

- **N13** The toolbar should have a button **Flow Editor** (a small icon of boxes joined by connections), right after **Mapping Editor**. It should open the Binding Flow Editor at the control selected on the page in front; when no control is selected it should open the editor showing everything. The window should be one window: pressing it again brings it to the front. TAG (J). Touches: 01 S58 (change below), 01 S157 (Search: the model for "one window").
- **N14** When the main window is too narrow for the toolbar captions, the **Flow Editor** button should lose its caption with the others and keep its icon. It should not widen the smallest window the program allows beyond what the icon-only toolbar already needs. TAG (J). Touches: 01 S58 and the width rule in `Main.qml`.
- **N15** **Tools › Mapping** should list **Binding Flow Editor** and **Action Library**, between **Device Mapping Editor** and **Auto Mapping Tool**. Both should be found by the Command Palette (View ›). TAG (J). Touches: 01 (the Tools menu entries, as 01 S157 does for Search; the Tools menu list itself isn't a numbered statement: see question 8).
- **N16** The shared row menu on all four pages should have **Edit in Flow Editor** where **Add Action** was (after Undo and Redo, before Rename). It should open the Binding Flow Editor at that row's control. **Undo**, **Redo**, **Rename**, **History**, **Find uses…** and **Delete actions…** (Device Bindings' wording) stay. TAG (J). Touches: 05 S126 (change below), 09 S135 (change below), 06 S79-S84 (the Logical Device page takes the shared menu: no text change), 05 S4 and S6 (changes below).
- **N17** Double-clicking a control row, or pressing Enter with a control row selected, should do what **Edit in Flow Editor** does. Double-clicking a group heading, the fold arrow or a name being renamed should keep doing what it does now. TAG (J). Touches: 01 S141 (Enter and Esc in boxes: no change), 05 S126.
- **N18** Dropping an item from the Action Library window onto a control row should open the Binding Flow Editor at that control and insert the item there, connected to the control, in the mode the page shows. The insert should show the **Before you insert** box first when something is missing, be one Undo step, and replace nothing (16 insert statements). A row the item doesn't fit (an axis item on a button row, by the item's **Fits**) shouldn't take the drop. While the profile is running the drop should do nothing (04 S49). TAG (J, E.2.2, R20). Touches: 04 S49; 05 S4 (the "suits the input" rule, moved to Fits).
- **N19** The Binding Flow Editor should open the same way from every way in above, and a way in made while the profile is running should open it for looking and moving only (04 S49, F.3): the button, **Tools › Mapping**, **Edit in Flow Editor**, double-click and Enter stay available; the drop does not. TAG (J, F.3). Touches: 04 S49 (with the approved moving-boxes line); 05 S126 ("hidden while the profile runs" is Sensitivity's rule only).
- **N20** Every way in should be a declared control-API action, with one action for each thing it does and the click, shortcut, double-click, Enter and drop all starting that same action (13 S125). Proposed ids (S120 form): `tools.bindingFlowEditor` (toolbar button and **Tools › Mapping** entry: one action, two ways), `tools.actionLibrary`, `bindings.row.editInFlow {row}`, `keyboard.row.editInFlow {row}`, `logical.row.editInFlow {row}`, `osc.row.editInFlow {row}` (the menu item, hover button, double-click and Enter), and `bindings.row.insertItem {row, item}`, `keyboard.row.insertItem`, `logical.row.insertItem`, `osc.row.insertItem` (the drop; `item` is the library item's shown name, S124). Each has its line in `action_ids.txt`, and `enabled` / `reason` as 13 S121 says. TAG (J, C12). Touches: 13 S119, S120, S121, S122, S124, S125, S127.
- **N21** The action ids that belonged to the tree editor should be removed in the same change, since an id is only removed by a spec change (header of `action_ids.txt`): `bindings.action.delete`, `bindings.action.open`, the `keyboard.action.*`, `logical.action.*` and `osc.action.*` ids, the four `<page>.row.addAction`, `editor.binding.move`, `editor.binding.remove`, `editor.node.*` (6), `editor.pane.*` (4) and `editor.selector.add.action` (25 in all, code map "Pages"). TAG (pages, C12). Touches: 13 S120 (ids are public and never reused), S127.

---

## B. Changes to existing statements (current text, new text, why)

1. **01 S58** (the toolbar). Current (the relevant part): "**Mapping Editor** (map icon, U+F47F; tooltip "Device Mapping Editor: Open a blank device map"; opens a blank Device Mapping Editor), Device Library (journals icon …), Logical Device, Options."
   New: "... opens a blank Device Mapping Editor), **Flow Editor** (a boxes-and-connections icon; tooltip names the Binding Flow Editor; opens it at the selected control, N13), Device Library (…), Logical Device, Options."
   Why: R16, picture 01 note 1, decision J.
2. **05 S126** (rows on the Device Bindings page). Current: "the right-click menu holds **Add Action**, **History**, **Delete** and **Rename**; axis rows also hold **Sensitivity…** …". New: "the right-click menu holds **Edit in Flow Editor**, **History**, **Delete actions…** and **Rename** ...". Also "clicking a row opens the pane" becomes "clicking a row selects it" (question 1). Why: pages decision, J.
3. **05 S20.** Current: "Clicking a parent row, a child row or Add Action should open the action editor beside the list; a parent opens all the input's actions, a child only that one." New: removed (replaced by N6, N7, N16, N17). Why: no tree, no child rows, no pane.
4. **05 S26** (Save / Discard / Cancel with unsaved pane changes). Current: "Closing the pane (X), opening another input, leaving the page, Load, New or Quit with unsaved pane changes should ask Save / Discard / Cancel …". New: the question belongs to an open settings form (OK / Cancel; N8) and to Load, New and Quit when a form is open; closing a pane and "opening another input" go, as the pane goes. Why: F.1 (settings forms keep OK / Cancel); needs the lead's check of the Rust owner, because the pane also holds Close pane after OK (09 S129).
5. **05 S31** (Delete hidden for the input open in the pane). Current text kept in spirit: with no pane, the rule has nothing to guard; **Delete actions…** is simply available. New: removed or worded "Delete actions… should work on the selected rows".
6. **05 S8** (the action's right-click menu with quick adds and Map to / Axis and Hat / Logic and Timing / Other). Current: as quoted. New: removed with the action rows. The same headings and quick adds move to the Flow Editor's Insert menu (question 2).
7. **05 S4** ("Add Action should list only actions that suit the input's behaviour") and **05 S6** ("Add Action should follow the order and hiding set in Options > Actions > Add Action Menu; Root is never listed"). Current: as quoted. New: the same rules for the Flow Editor's Insert menu and the library's **Plain actions** and **Fits** (owned by the editor and library parts), and the row menu no longer lists actions. Why: question 2 (this draft keeps the Options setting working).
8. **05 S121** ("built in the style of the Logical Device page, on the shared pieces (… `ActionPane.qml`, `ControlTree.qml` …): one action pane and one draft/Undo implementation for both pages"). New: the shared pieces lose `ActionPane`; one Undo list for binding edits lives in the profile model (16, F.2), shown by the pages' Undo bar. Why: pages decision, F.2.
9. **05 S131** ("Live lights/bars and jump-to-pressed-input are an optional decoration of the shared tree"). New: "... of the shared list". The wording "tree" in S131 means the control list (ControlTree), which stays; the action tree is the part that goes. Only the word needs care, not the behaviour.
10. **05 S137, S138** (the red "⚠ <control>" on an action row; "each action row whose Map to vJoy can't be sent ..., nested ones ... included"). Current: shown on action rows. New: shown on the output tag of the row's small path and on the box in the Flow Editor (N11). Why: the action rows go.
11. **05 S164** (second one: "The action editor pane's title is followed by the mode it belongs to"). New: the same for a settings form opened from a Flow Editor box (N10).
12. **09 S135** (OSC right-click menu: "... **Add Action**, **History**; then the sections …") and 06 S79-S84 / glossary row 156 (the shared menus). New: **Edit in Flow Editor** instead of **Add Action**. **09 S129** ("... the shared action pane (draft, OK, Close pane after OK, width, unsaved prompt, locked while running)") loses the action pane for actions; what the OSC page's own pane holds besides actions is question 1.
13. **13 S119-S127** do not change; **S120** gains the new ids and loses the 25 (N20, N21). Why: C12.
14. **Glossary** (K): new rows for Binding Flow Editor, Flow Editor, connection, flow, Preview (exists, row 95), Wait, open end, Action Library, Tidy, Edit in Flow Editor; row 156 and 166 (menus) lose **Add Action** from these pages. "Add Action" itself stays for the Macro editor's neighbours (row 133 says other Add Action buttons stay): check whether any is left.

---

## C. Proposals for the user (better designs; none written into the statements above)

1. **Show the number of bindings and the mode on the small path's hover picture.** The picture says "Button 3 · Mode Default · 1 binding", which is fine for the first binding; for a control with bindings in several modes (inherited ones too) the hover could say which are inherited. Why: with the tree gone, the row is the only place that shows the other modes without opening the editor.
2. **Make the row's whole small path a button that opens the editor** (click on the path, not only a double-click). Why: double-click and Enter are hidden; the path is the thing the eye is on. Low cost; it would be one more declared start of the same action.
3. **Keep a one-line "3 boxes" count when a path is too long for the row.** The design says "a small path of tags" but not what happens with a binding of twenty boxes. Proposed: after about six tags the path folds to "… +N more" with the full path on hover. The design leaves a long path open (question 4).
4. **Name the toolbar button "Flow Editor" with a tooltip that gives the full name and what it does** ("Binding Flow Editor: build and watch bindings as boxes and connections"). The design gives the caption but no tooltip; every other button has one (01 S58). Wording only.
5. **Let the row menu's Edit in Flow Editor show the control's name** ("Edit Button 3 in Flow Editor")? Not proposed for building: the menu's other items (Rename, History) don't name the row, so it would be the odd one. Listed only because the user asked for better designs: I'd keep the plain name.
6. **Tools menu order.** Picture 02 puts the editor and library after Device Mapping Editor. That is fine; but the Action Library will also be reached from the editor's docked panel (**Open Library**), so no toolbar button for it is right (design J has none). The notes (E.2.3) said "from the toolbar" too, which J replaced; confirm the toolbar stays with one new button.

## D. Questions for the user (real gaps)

1. **What does a single click on a row do now that there is no pane?** Today it opens the action pane beside the list (05 S20, S126), and the pane also holds more than the action tree on some pages (the OSC page's own pane; the Logical Device page's Assign Hardware and input settings; the pane title with the mode).
   - a) **(recommended)** A click selects the row only (nothing opens); settings that are not actions (OSC **Edit Settings…**, Logical Device's Assign Hardware, Module Setup…) stay in the row menu as they are. Why: it matches the design's "tree editor removed, forms stay", and the row menu already holds those.
   - b) A click opens the Flow Editor at that control. Why not: it would open a second window on every click and break selecting rows to rename or group.
   - c) Keep a small pane for the non-action settings. Why not: the design removes the pane's parts (ActionPane, InputItemBinding…Header) in one go.
2. **Does Options › Actions › Add Action Menu (the order and hiding of the action list, 01 S53, 05 S6) still work?** Its menu is gone from the row.
   - a) **(recommended)** Yes: the Flow Editor's Insert menu and the library's **Plain actions** use the same order and hiding, and the setting keeps its name and place. Why: one owner of "which actions are offered, in what order", and nothing is thrown away.
   - b) The setting goes with the menu (and its Options page); the library's order is its own. Why not: removes a setting the user made on purpose.
3. **A control with several bindings: stacked or folded on the row?** The design says "one small path for each binding" and leaves "stacked or folded" as a build detail (notes I.1 and pages).
   - a) **(recommended)** Stacked, each on its own line, up to three, then "+N more bindings" (hover shows all). Why: rows stay readable and nothing is hidden by default.
   - b) Folded: one line with the first binding and "[3]"; unfold by clicking the Bindings count. Why not: hides logic the page is meant to show.
4. **A very long path.** What does a row do with a binding of many boxes?
   - a) **(recommended)** Fold after about six tags into "... +N", with the whole path in the hover picture (proposal 3).
   - b) Let the row grow taller as needed. Why not: a Setup of 56 buttons would get uneven.
5. **Dropping a library item on a row when the item has more than one open end, or no open end.**
   - a) **(recommended)** One open end: connect it to the control. More than one: connect the first and leave the rest as open ends, shown in the editor and counted by Preview's hints. None (it starts with its own control box, if the library has such items): not accepted by the row. Why: the design says "inserted and connected" for one control; the rest needs a rule.
   - b) Ask which end in the **Before you insert** box. Why not: the box is for what is missing on this PC, not wiring.
6. **Dropping on a control that has no binding in the mode the page shows.**
   - a) **(recommended)** The binding is made (a start with its connections) in the mode the page shows, as Add Action did; Undo takes both back in one step.
   - b) Refused with a note. Why not: today's Add Action made a binding on an empty control, so refusing would lose it.
7. **Enter or Edit in Flow Editor with several rows selected.**
   - a) **(recommended)** Opens at the first selected control (in the list's order) and shows only that control, as for one row. Why: the editor filters to one control or everything; there is no "several".
   - b) Opens showing everything. Why not: the user asked for the control they were on.
8. **Where is the Tools menu's list of entries written?** I found no numbered statement on page 01 that lists Tools › Mapping (only S157 for Search, S144 for OSC Monitor, `main_commands.js` in section 2). Is a new statement on page 01 wanted (the lead's call), or should N15 live only on page 16 with the 01 list left to `commands.js`? Recommended: a) N15 on page 16 and a one-line cross-reference on 01 beside S157.
9. **Opening the editor with no control selected.** (N13 says "showing everything"; the design says the button "opens it at the selected control" and the filter can be everything.) Recommended: a) as N13 says; b) open at the last control looked at (needs a stored value). Confirm a).

## E. Tests the statements need

- N1/N2: binding summary gives a chip for one plain output and a path for forks, joins and Wait loops (Rust, against each of the five example bindings in picture 01).
- N3: two bindings on a control give two paths in the connections' order.
- N4: the path changes after an edit, Undo, History restore and an edit from another window (model test plus row model test).
- N5: hover picture and button exist on all four pages; the button is a declared action (action guard).
- N6/N7: the four pages build without the tree editor files; a guard test that none of the removed QML files or the 25 ids remain (`test_list_pages_alike.py:96` flips from pinning ActionPane to forbidding it).
- N8: a settings form opened from a box does OK / Cancel, one Undo step; it does not open from a page.
- N9: each of the 10 container forms shows only its own settings and no child list (one QML test per form; the old tests that pinned the lists change).
- N10: a form opened in the Flow Editor names the Flow Editor window to the control API (13 S119), and its title carries the mode.
- N11: a Map to vJoy that can't be sent shows red ⚠ and the tooltip on the row's tag.
- N12: Find, filters, groups, order, Appearance, live lights and Rename still pass their existing tests with the tree gone.
- N13/N14: the toolbar button exists after Mapping Editor, opens one window, loses its caption when narrow, and the minimum width rule still holds (`Main.qml` test, `window_audit.rs` opens the window with no QML warnings, NaN or zero sizes).
- N15: Tools › Mapping lists both entries in order; the Command Palette finds them.
- N16: the shared row menu on all four pages has **Edit in Flow Editor** and not **Add Action** (`control_menu_harness.qml`, `test_list_pages_alike.py:46`).
- N17: double-click and Enter on a control row open the editor; on a group heading they do not.
- N18: a drop on a row inserts and connects in the page's mode, shows the Before box when needed, is one Undo step, is refused when the item doesn't fit, and does nothing while running (each fails on today's code, which has no drop target on rows).
- N19: while the profile is running, each way in except the drop opens the editor; no edit gets in (04 S49 line).
- N20/N21: every control above has an action (`action_guard.rs`, `control_api_guard.rs`); `action_ids.txt` has the new lines and none of the 25 removed; each way starts the same action (a test that the menu item, Enter, double-click and hover button all report the same action id).
