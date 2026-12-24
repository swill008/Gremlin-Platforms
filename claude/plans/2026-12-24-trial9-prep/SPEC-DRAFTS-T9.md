# SPEC-DRAFTS-T9: spec and Help wording for no bands and Show Only a Mode (SPECDRAFT, 2026-12-24, PC clock 15:59 to 16:2x; drafts only, nothing applied)

Sources read: page 16 on pf9/t9world (`claude/program-map/16-binding-flow.md`), `NOBANDS-CONTRACT.md` sections 1-8 and both lead addenda, the questions record
(`claude/plans/2026-12-24-questions-1525-world-core.md`, answers 6-9, 13-17, 20-22, 2a/3a, 24), the Help source on t9world
(`qml/help/binding_flow_editor.js`, `qml/help/flow_action_kinds.js`, `qml/help/device_mapping_editor.js`). The frames' and the grid's statements are left to their writers.
Clock note from the record: its "~15:xx / ~16:xx" times ran about 70 minutes ahead of the PC clock, so the tags below carry the user's words and no clock.

The user's words used in the tags (from the record):
- W1 (answer 6, asked ~15:38): "I dont see why we need a band, can the graphics not be driectly deposited onto the map? or is the band the formatting lane so to speak? Im not following"
- W2 (answer 7/6 b): "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no bands. we can have a starting point and use that for a blank canvas or use the center?"
- W3: "approved as recommended" (top left; new rows go down below the lowest item from the left edge; a mode-name tag on each control box when the profile has more than one mode)
- W4 (answers 13-17): "approved as recommended" (13 a dropped item on empty map belongs to the status bar's mode, no binding until connected; 14 the chip stays one movable item with its mode tag, first among that mode's rows; 15 Tidy Selection lays its items in rows from the selection's current top left; 16 grid settings program-wide, ruler guides saved with the profile layout; 17 Tidy leaves one empty row between modes)
- W5 (answer 2a): incoming items from another profile "keep their shape and move as one block" (restated without bands: "land as one block on the first free rows below everything"); Restore and a whole-profile import keep their points.
- W6 (answer 24): "approved as recommended" = Show Only a Mode DIMS: the other modes stay visible but faint and can't be clicked; frames always stay normal.
- W7 (earlier, kept): "my idea is to have a blank canvas and they start out straight and in lanes but can be freely moved anywhere" (D-16-WORLD-CANVAS row 1; "in lanes" is now superseded by W2).

Tag form used below: `[changed 2026-12-24, user: <words>, D-16-NO-BANDS]` and `(was: ...)`, appended before the existing `(not built yet ...)` marker, as page 16 does today.

## Part 1. Page 16 statements the no-bands change rewrites

Word rule for all of them: "band" and "lane" as a place on the chart go away. "Lane" stays only as the file element `<lane mode binding>` (04 S14), which is a box's mode and binding in the file, not a drawn strip. "Band" stays only for the area-select rubber band (16 S82).

### 1.1 Full rewrites (the six the contract names)

**S69, current:** "Each mode should have a titled starting band on the canvas, "Mode <name>" (or "Mode <name> · inherits from <parent>"), in Manage Modes' order. A binding's items start in the band of the mode they live in, in straight rows, and can then be moved anywhere on the canvas. The canvas is one world plane, as in the Device Mapping Editor, with no wall at a band's edge. An item moved outside its band still shows its mode on its Mode gate. A box reached from bindings of two modes should be drawn once, in the lane of the first binding that reaches it in Manage Modes' order (or in its own `<lane mode>` when no binding reaches it); the other mode's connection crosses into that lane, and the box carries the "shared" mark."

**S69, proposed:** "The canvas should be one blank world plane, as in the Device Mapping Editor, with no mode bands or lanes. The map starts at its top left. A binding's items start in straight rows going down from there and can then be moved anywhere on the canvas, with no wall anywhere. When the profile has more than one mode, each control box should show a small tag with its mode's name; with one mode there is no tag. An item moved anywhere still shows its mode on its tag and on its Mode gate. A box reached from bindings of two modes should be drawn once, with the first binding that reaches it in Manage Modes' order (or with its own `<lane mode>` when no binding reaches it); the other mode's connection crosses to it, and the box carries the "shared" mark." [changed 2026-12-24, user: "I dont see why we need a band, can the graphics not be driectly deposited onto the map?" / "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no bands." / "approved as recommended", D-16-NO-BANDS] (was: each mode has a titled starting band, "Mode <name>", in Manage Modes' order, and a binding's items start in the band of their mode)
Keep the earlier `[new ...]`, `[changed 2026-12-23 ...]` and D-16-WORLD-CANVAS tags as they are.

**S99, current (the parts that change):** "Items with no place should be laid out once, when they are first shown, in straight rows in their mode's band, left to right: first the control, then its gates, ... A box dropped on empty canvas should take the place where it was dropped; a box inserted after another ... should take the place just right of the box it follows ..., without moving anything else; a new binding's control box and gates go on a new row in their band."

**S99, proposed:** "Items with no place should be laid out once, when they are first shown, in straight rows going down from the top left of the map, left to right: first the control, then its gates, then each step by its depth from the control, then the outputs, ordered so that connections cross as little as possible. Each binding's items are one block, and the blocks follow in Manage Modes' order, then the profile's order. The same profile should always give the same layout. [unchanged: From then on an item moves only when the user moves it or chooses Tidy (16 S100) ... never marking the profile changed by themselves.] A new binding with no place, and anything else with no place and no drop point, should go on the next free row below the lowest item on the map, starting at the left edge; when Snap to Grid is on, that point is on the grid. A box dropped on empty canvas should take the place where it was dropped (on the grid when Snap to Grid is on); a box inserted after another (Insert, a Plain action dropped on a control's box) should take the place just right of the box it follows (the first row down that nothing covers), without moving anything else." [changed 2026-12-24, user: "with no bands. we can have a starting point and use that for a blank canvas" / "approved as recommended" (the map starts top left; new rows go down below the lowest item from the left edge), D-16-NO-BANDS] (was: in straight rows in their mode's band; a new binding's control box and gates went on a new row in their band)
Detail to state in the D-16-NO-BANDS block, not in S99: the first layout runs in two passes (blocks whose control box already has a place lay out their unplaced boxes from that point; blocks with no place go below the lowest drawn item), so "the lowest item" includes everything that already sits.

**S100, current:** "**Arrange › Tidy Everything** should lay out every item in the shown bands as 16 S99 does, putting them back in straight rows in their mode's band (the boxes, the gates back in their columns after their control box, each inherited chip at the left of its row), and **Tidy Selection** only the selected items. ..."

**S100, proposed:** "**Arrange › Tidy Everything** should lay out every shown item as 16 S99 does, putting them back in straight rows going down from the top left of the map, in Manage Modes' order and then the profile's order, with one empty row between one mode and the next (the boxes, the gates back in their columns after their control box, each inherited chip first among its mode's rows, at the left of its row), and **Tidy Selection** only the selected items, in rows from the top left of where the selected items are now, moving nothing else. [rest unchanged: each saved as places, one Undo step named "Tidy Everything" or "Tidy Selection", while running.] Tidy never moves a free control box and never covers one (D-16-FREE-CONTROL)." [changed 2026-12-24, user: "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no bands." / "approved as recommended" (answers 15 and 17: Tidy Selection from the selection's top left; one empty row between modes), D-16-NO-BANDS] (was: every item in the shown bands, back in rows in its mode's band)
Note for the writer: while only one control is shown, Tidy Everything lays out the items of that view from the same top-left anchor as Tidy Selection (the contract's question 3 a). Say so in the block's Details.

**S74, current:** "A child's lane should show only its own bindings as boxes, and the bindings it inherits as one dashed chip that names the controls ("Button 2, Button 3, X Axis · inherited from Default", "they run Default's paths above")."

**S74, proposed:** "A child mode's own bindings should be drawn as boxes, and the bindings it inherits as one dashed chip that names the controls ("Button 2, Button 3, X Axis · inherited from Default", "they run Default's paths above"). The chip is one movable item with its mode's tag; before it is moved it is laid out first among its mode's rows." [changed 2026-12-24, user: "approved as recommended" (answer 14: the inherited chip stays one movable item with its mode tag, first among that mode's rows), D-16-NO-BANDS] (was: a child's lane showed only its own bindings as boxes and the inherited ones as one dashed chip in the lane)
"Their paths above" in the chip's second line: check the word "above" still holds with no bands (the parent's paths are no longer reliably above). Proposed replacement: "they run Default's paths" (a question for the writer to confirm with the glossary; marked OPEN-WORD-1).

**S104, current:** "A band shows all its bindings. The canvas grows to wherever its items are, and scrolls and zooms as one plane." (with the removed per-lane scrolling text struck through)

**S104, proposed:** "The canvas should show all the bindings. It grows to wherever its items are, and scrolls and zooms as one plane." [changed 2026-12-24, user: "with no bands" / "approved as recommended", D-16-NO-BANDS] (was: a band shows all its bindings)
Keep the struck-through old clause as it is.

**S59, current:** "The **View** menu should offer **Zoom In** (Ctrl+=), **Zoom Out** (Ctrl+-), **Reset View** (Ctrl+0, 100%), **Show Everything**, **Show Only the Picked Control**, **Follow Presses** (a checkbox, 16 S106), **Fade Highlights** (a checkbox, selected by default, 16 S107), **Setup** (F6) and **Action Library** (F7) ... and **Reset Panels** ... Keys follow the Device Mapping Editor's (07 S133); the two Show rows, Follow Presses and Fade Highlights have none (picks and checkboxes have none there)."

**S59, proposed (no bands part; the Show Only a Mode row is part 2 below):** insert after Fade Highlights: "**Grid** › **Show Grid** (Ctrl+') and **Size**, **Snap to Grid** (Ctrl+Shift+') and **Snap to Entities** (Ctrl+Shift+;), with guide lines while an item is dragged, as in the Device Mapping Editor (07 S133, S142, S159); holding Ctrl during a drag turns snapping off for that drag; the Size picks have no key." and change the last sentence to "the Show rows, Follow Presses, Fade Highlights and the Size picks have none". [changed 2026-12-24, user: "I would like to inherit the mappijng editor snap and grids and use that for alignment" / "approved as recommended" (answer 21: the same defaults as the Mapping Editor: Show Grid, Snap to Grid and Snap to Entities on, size 8; answer 22: Show Guides (Ctrl+;) and Clear Guides also brought over), D-16-NO-BANDS] (was: no grid rows)
Note: the grid's writer owns the exact wording of the Grid, Show Guides and Clear Guides rows (answers 20-22); this draft only places the row. Touches: 07 S133, S142.

### 1.2 Wording-only changes ("lane" and "band" to "mode" or "the map")

Each is a clause change inside a longer statement; the rest of the statement stays. Tag each with `[changed 2026-12-24, user: "with no bands" / "approved as recommended", D-16-NO-BANDS]` and "(was: ...)".

| Statement | Current clause | Proposed clause |
|---|---|---|
| S3 | "each mode lane's inherited chip's (with the modes, `<place mode>`)" | "each mode's inherited chip's (with the modes, `<place mode>`)" |
| S42 | "not the mode of the lane the binding is drawn in" | "not the mode the binding lives in" |
| S60 | "else placed in the current mode's lane" | "else placed on the next free row (16 S99), in the current mode" |
| S63 | "A free control box is drawn as a control box with an empty out point, in the mode lane it was dropped in" | "... drawn as a control box with an empty out point, with the status bar's mode (16 S66) and that mode's tag; it has no binding until its first connection" (answer 13 a) |
| S96 | "(a box, a gate or a lane's inherited chip)" and "the inherited chip's is saved with its lane" | "(a box, a gate or a mode's inherited chip)" and "the inherited chip's is saved with its mode" |
| S102 | "a lane's inherited bindings stay one dashed chip" | "a mode's inherited bindings stay one dashed chip" |
| S105 | "bring its path into view in every lane that has one" | "bring its path into view in every mode that has one" |
| S189 | "placed in the current mode's lane with its open ends left open" | "placed on the next free row (16 S99), in the current mode, with its open ends left open" |
| S191 | "in the lane of the mode where it is dropped" | "in the status bar's mode (16 S66), at the point where it is dropped" (answer 13 a) |
| S232 | "The mode lanes and the paths a mode inherits should follow Preview's mode: the lane for Preview's mode says "active in Preview" and the lane for another mode says "not active"" | "The modes and the paths a mode inherits should follow Preview's mode: the mode tag of Preview's mode says "active in Preview" and the tag of another mode says "not active"" (stage 3) |
| S273 | "(mode lanes top to bottom, controls, then left to right)" | "(by mode in Manage Modes' order, then the profile's order of controls, then left to right)" |
| S335 | "lane titles" | "mode tags" |
| S336 | text names "a band shows all its bindings and the canvas scrolls as one plane" in a quoted cause | "the canvas scrolls as one plane" (written to match S104; the t9world text is read, not copied: the writer checks it on the merged line) |
| S337 | "including the space right of the last box and below the last lane, ... using the lane nearest by height" | "including any empty point on the map, ...; the mode of an Insert from this menu is the status bar's mode (answer 13 a)" (drop "using the lane nearest by height": every empty point is a chart hit) |
| S338 | no change needed | (unchanged) |

Decision-table rows to mark "(changed by D-16-NO-BANDS)": the row "52 | An insert while everything is shown goes into the current mode's lane" (proposed text: "... goes on the next free row, in the current mode"); the row "17 | A box reached from two modes' bindings is drawn once, in the lane of the first binding that reaches it ... (S69)" (proposed: "drawn once, with the first binding that reaches it ..."); the row "15 | a): a lane is drawn at most as tall as the chart's visible height ..." (already "removed by D-16-WORLD-CANVAS"; add "and no lanes: D-16-NO-BANDS"); the row of D-16-NO-EMPTY-MENU ("a right-click outside every lane takes the nearest lane so Insert is offered": add "(changed by D-16-NO-BANDS: any empty point is a chart hit)"). Page 16 section 11's mode-top-to-bottom wording in the I-row ("automatic left-to-right layout per mode lane", Decision I row 1372) gets "(changed by D-16-NO-BANDS)" only.

### 1.3 The decision blocks to edit

**D-16-WORLD-CANVAS** (keep it; mark, do not delete): row 1's "start out straight and in lanes" gets "(changed by D-16-NO-BANDS: no lanes, no bands)"; Details' "each mode has a titled starting band", "an item outside its band keeps its mode", "the origin is the top left of the first band", "a band's extent is its title row, ...", "the view of one control is the view of everything with the rest left out (the same bands and places)", "Tidy puts an inherited chip at the left of its row" and the places "measured from a binding's band or a lane's top" are each followed by "(changed by D-16-NO-BANDS)". The 2a/3a lines (answers 2a and 3a) are kept; 2a gets "(restated without bands, D-16-NO-BANDS Q4)".

**New block D-16-NO-BANDS** (after D-16-WORLD-CANVAS; record `claude/plans/2026-12-24-questions-1525-world-core.md`):

| Q | Decision (the user's words) |
|---|---|
| 1 | W1 and W2 (above): no mode bands; one blank map; the Device Mapping Editor's grid and snap copied for alignment. |
| 2 | W3: the map starts at its top left; new rows go down below the lowest item from the left edge (the centre was the other choice). |
| 3 | W3: a small mode-name tag on each control box when the profile has more than one mode (the other choice was a colour per mode with a key). |
| 4 | W5 restated: items from another profile (Device Pack, Device Library configuration, an import of bindings) keep their shape and land as one block on the first free rows below everything; Restore and a whole-profile import keep their points. |
| 5 | W4 answer 13: a box or control dropped on empty map takes the status bar's mode and has no binding until connected. |
| 6 | W4 answer 14: the inherited chip stays one movable item with its mode tag, first among that mode's rows. |
| 7 | W4 answers 15, 17: Tidy Selection from the selection's top left; Tidy Everything leaves one empty row between modes. |
| 8 | W4 answer 16: grid settings are program-wide (with Follow Presses and Fade Highlights); ruler guides are saved with the profile's layout like box places (a move is an Undo step; History skips it). |
| Details | Decided by the writer (NOBANDS): the placement rule is `flow_layout`'s one path for every view (the view of one control and a row's hover picture are the view of everything with the rest left out); a mode's one Mode gate joins all its drawn paths wherever they were moved; the chart's data has `modes` and top-level `bindings` with `mode` and `tag` (no lanes, no band rectangles); the tag is made in Rust and is empty with one mode; an import block's left edge goes to the left margin; a drop and a new row snap to the grid when Snap to Grid is on. |

Clause "Touches" for the block: 13 S169 (the grid ids), 13 S174 (a point is any world point), 08 S148 (one block below everything), 07 S133 and S142 (copied, not shared).

## Part 2. New statements: View > Show Only a Mode

Numbers: the next free number on t9world is S318, but other writers (frames, grid, guides) are adding statements at once; the merger assigns numbers. They are labelled N1 to N5 here. Tag for all: `[new 2026-12-24, user: "approved as recommended" (answer 24 a: Show Only a Mode dims, the other modes stay visible but faint and can't be clicked, frames always stay normal), D-16-SHOW-MODE]` (not built yet: trial 9) [test: to be written].

- **N1** The **View** menu should offer **Show Only a Mode**, a submenu with one row for each mode, in Manage Modes' order, beside **Show Everything** and **Show Only the Picked Control** (16 S59). Picking a mode should dim every item that belongs to another mode, and the status bar should say what is shown ("Showing: mode Combat (other modes dimmed)"). **Show Everything** should clear it and show every mode at full strength. The row of the picked mode shows a check; with no mode picked no row is checked. The row names (and their order) follow Manage Modes and update when a mode is added, renamed or deleted.
- **N2** A dimmed item should stay visible but faint, and should not take clicks: it can't be selected, dragged, connected, opened (a double-click does nothing) or dropped on; the pointer passes over it as over empty chart (a right-click on it offers the chart's own menu, 16 S337); Select All and a rubber-band select take only the items that are not dimmed. A **frame** (the labelled boxes of the frames feature) should always be drawn at full strength and stay clickable, whatever mode is shown. An item belongs to the mode of its binding, a free control box or a pending box to its own mode, a gate to its control box's mode, the central gates to their own mode, an inherited chip to its child mode; a box reached from bindings of two modes (the "shared" box, 16 S69) counts as the picked mode's when any of those bindings is the picked mode's.
- **N3** Show Only a Mode should change only how the chart is painted, not what the chart holds: it should move no item, write no place, make no Undo step and mark no change in the profile; the layout stays the view of everything (16 S99). Connections between a dimmed item and a full-strength one are drawn faint where they leave the dimmed one. Live lights on dimmed items (16 S105 to S107) should be shown faint too.
- **N4** Show Only a Mode should be kept for the whole program, like Follow Presses and Fade Highlights (not in the profile), and restored when the Binding Flow Editor opens. If the mode it names no longer exists, the editor should open showing everything. It is combined with the shown control of S63 as a second filter: Show Only the Picked Control narrows what is drawn; Show Only a Mode dims what is drawn for the other modes. Picking a control keeps the mode that is picked, and Show Everything clears both.
- **N5** Show Only a Mode should work while the profile is running (looking, 13 S169), and its control API id `flowEditor.show.mode {mode}` (`mode` empty or omitted = every mode, as Show Everything) should be declared and allowed while running, beside `flowEditor.show.everything` and `flowEditor.show.control` (13 S169). Touches 13 S169 and `test/unit/test_flow_editor_ids.py`.

Questions to mark for the lead (small; recommended answers are in the drafts above, so the user need not be asked unless the lead prefers):
1. N4 "saved program-wide": the contract's "shown" state is already kept in the tool-row state `binding-flow-editor` (filter, followPresses, fadeHighlights, shown). Recommendation: keep the picked mode there too (consistent with answer 16's program-wide grid). Alternative: not saved, back to Everything on every open.
2. N2 "shared box counts as the picked mode's when any of its bindings is": alternative is the first binding's mode only (where it is drawn). Recommendation: the "any" rule, so a box the picked mode runs is never faint.
3. N3 "live lights faint on dimmed items": alternative is no lights on dimmed items at all.
4. N1 status bar words: proposed "Showing: mode Combat (other modes dimmed)"; the glossary check is open.
5. Show Only a Mode while one control is picked (N4): proposed to combine; alternative is that picking a mode clears the picked control.

## Part 3. Help text (`qml/help/binding_flow_editor.js`, plain words)

Ids kept where possible. The topic id `binding-flow-editor-lanes` is used in `related` by `binding-flow-editor-setup`, `binding-flow-editor-move-and-tidy` and `binding-flow-editor-live`; renaming it to `binding-flow-editor-modes` needs those three updated and the Help id guard checked (the contract's choice; this draft keeps the id to cut churn and says so).

### 3.1 `binding-flow-editor-lanes` (title kept, body and bullets rewritten)

Title: "Modes, gates and claims on the chart"
Body: "<p>The chart is one blank map. Each binding starts as a row of boxes, and the rows go down from the top left in Manage Modes' order. You can move any box anywhere.</p>"
`_see`:
- "When the profile has more than one mode, each control box shows a small tag with its mode's name, for example \"Combat\". With one mode there is no tag."
- "Every path starts with its control, then two dashed gates, then its boxes."
- (unchanged) "The <b>Mode</b> gate says \"active\" when the path's mode is the current mode, and \"not active\" when it isn't. A path a child mode inherits reads \"active (inherited by &lt;child&gt;)\"."
- (unchanged) "The <b>Claim</b> gate says \"claimed: &lt;device&gt;\" or \"not claimed\". Double-click it to open Module Setup for that device."
- "A child mode's own bindings are drawn as boxes. The bindings it inherits are one dashed chip, with the mode's tag, that names the controls. You can move the chip like a box."
- (unchanged) "While the profile is paused, a <b>Pause</b> gate is drawn on each path, and the boxes that keep running while paused are marked."
`_good`: keep its three bullets and add:
- "A box that two modes' bindings both reach is drawn once, with the first mode in Manage Modes' order that reaches it, and it carries the \"shared\" mark."
- "A box you drop on an empty part of the map belongs to the mode shown in the status bar. It has no binding until you connect it."
related: unchanged.

### 3.2 `binding-flow-editor-move-and-tidy` (body and bullets)

Body: "<p>Drag boxes to put them where you want. A box you haven't moved is laid out for you, in rows going down from the top left of the map. The control comes first, then its gates, each step by its depth, then the outputs. A new binding goes on the next free row below the lowest box, from the left edge.</p>"
`_how` changes:
- "Choose <b>Arrange › Tidy Everything</b> to lay out every box in rows from the top left, one mode after the next with an empty row between them, or <b>Tidy Selection</b> to line up only the selected boxes in rows from where they are now."
- add: "Use <b>View › Grid</b>, <b>Snap to Grid</b> and <b>Snap to Entities</b> to line boxes up. Hold <b>Ctrl</b> while dragging to skip snapping." (the wording of the Device Mapping Editor's Help, `device_mapping_editor.js` lines 198-210: "View › Grid has Show Grid (Ctrl+') and the grid's Size", "View › Snap to Grid (Ctrl+Shift+')", "View › Snap to Entities (Ctrl+Shift+;) snaps to the edges and middles of other items, with guide lines", "Hold Ctrl while dragging to skip snapping")
- the Zoom bullet and the wheel bullet stay.
`_good` changes: keep all; add "The grid is only a guide on screen. Grid, Snap to Grid and Snap to Entities are kept for the program, not for each profile." and "Items that come from another profile (a Device Pack or a Device Library configuration) keep their shape and land together on the first free rows below everything. Restore and importing a whole profile keep every box where it was saved."
Grid, guides and frames paragraphs beyond these two lines are owned by the grid and frames writers; they extend this topic, not replace these lines.

### 3.3 New topic: `binding-flow-editor-show-mode` (section: watch; after `binding-flow-editor-lanes`)

Title: "Show only one mode"
Body: "<p>Use <b>View › Show Only a Mode</b> to look at one mode's bindings without the others in the way. The other modes stay on the chart, faint, so you keep your bearings.</p>"
`_how`:
- "Choose <b>View › Show Only a Mode</b>, then the mode. Its row shows a check."
- "Choose <b>View › Show Everything</b> to bring every mode back to full strength."
`_see`:
- "Boxes, gates and chips of the other modes turn faint. You can't click, select, drag or connect them; clicks go to the empty map. Frames stay as they are."
- "The status bar says what is shown, for example \"Showing: mode Combat (other modes dimmed)\"."
`_good`:
- "Show Only a Mode changes how the chart looks, not what it holds. It moves nothing, makes no Undo step and doesn't change the profile."
- "A box that the picked mode also reaches is drawn at full strength, even if another mode's binding reaches it too."
- "It works while the profile is running, and the lights on faint boxes are faint too."
- "The picked mode is kept for the whole program, like Follow Presses and Fade Highlights, and is cleared if that mode is deleted."
- "<b>Show Only the Picked Control</b> is a separate choice: it narrows the chart to one control's paths. You can use both."
related: ["binding-flow-editor-lanes", "binding-flow-editor-setup", "modes-modes"]

### 3.4 `binding-flow-editor-window` (the menu table and the notes)

- View row: "<b>Zoom In</b> (Ctrl+=), <b>Zoom Out</b> (Ctrl+-), <b>Reset View</b> (Ctrl+0), <b>Show Everything</b>, <b>Show Only the Picked Control</b>, <b>Show Only a Mode</b>, <b>Follow Presses</b>, <b>Fade Highlights</b>, <b>Grid</b>, <b>Snap to Grid</b> (Ctrl+Shift+'), <b>Snap to Entities</b> (Ctrl+Shift+;), <b>Setup</b> (F6), <b>Action Library</b> (F7), <b>Reset Panels</b>" (the grid, guide and frame writers finish the grid and guide rows; this draft shows where they sit.)
- `_good` add: "<b>Show Only a Mode</b> opens a list of the modes. See " + _link("show-mode", "Show only one mode") + "."
- In `binding-flow-editor-about`, `binding-flow-editor-window` the sentence "a chart with rulers" stays.

### 3.5 Other Help edits

- `binding-flow-editor-setup`: its `related` keeps `binding-flow-editor-lanes`; add `binding-flow-editor-show-mode`. Its text "The chart shows its paths in every mode" stays true.
- `binding-flow-editor-live`: "brings its path into view in every lane that has one" becomes "brings its path into view in every mode that has one".
- `qml/help/flow_action_kinds.js`: "not the mode of the lane the binding is drawn in" becomes "not the mode the binding lives in" (lines near 149).
- `qml/help/device_mapping_editor.js`: no change (copied from, not shared).
- Keyboard Shortcuts window (`FlowShortcuts.qml`): add the row "Skip snapping" with "Ctrl while dragging" and the grid keys; no row for Show Only a Mode (a pick has no key, 07 S133).

## Part 4. Notes for the merger and the writers

- Statement numbers N1 to N5 are labels only. Page 16's section 11 (tests) gets one line per new statement; `test_spec_line.py` needs each program commit's `Spec:` line to name them.
- Frames' and grid's statements: not drafted here, as asked. Part 1 only places the grid row in S59 and the grid sentences in Help 3.2; their writers own the wording.
- D-16-SHOW-MODE is a new decision block; its row 1 is answer 24 a (W6). Details: the dimming is paint only (N3); frames are exempt; a mode is saved program-wide (N4, open to the lead's question 1).
- Page 13: S169 gains `flowEditor.show.mode` (N5) and the four grid ids; S174 changes "a point" to "any world point".
- Page 16 section 10 (map gaps): WORLD-BAND-ROOM is void (the user's answer 6 b); WORLD-ARRIVAL's band note and WORLD-HELP close with the Help change in Part 3. Add a new open item SHOW-MODE-DIM (check the dimming at every zoom and with live lights) until the build is checked.
- The Help `related` and `_link` ids above were read on pf9/t9world; check them again on the merged line (WMERGE and the f8b branch both touch `binding_flow_editor.js`).
