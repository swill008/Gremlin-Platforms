# Page 16, section 8, part 2: the editor window (DRAFT 16-editor)

Started 14:56, finished about 15:20 (clock, 2026-12-23). Covers R7-R14, components C4-C6, corrections 5, 6 and 9 of
`claude/plans/2026-12-23-binding-flow.md`. Only this file was written; the repo is untouched.

Tag **T** on every statement below means: `[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage 1)`,
with the decision letter shown after the T. All of this part is stage 1 (R7-R14 are stage 1 in section 4 of the design).

Existing statements read and cited (page + S number): 04 S49 (edit lock), 04 S42 (a mode inherits from a mode), 04 S46a (Manage Modes' Undo),
05 S24, S25, S32, S35 (OK does nothing when unchanged, Delete, lock on the pages, Undo 50 steps), 06 S38 (a release after a mode change),
06 S196 and S197 (reason record, counters), 07 S55a (one mouse gesture is one Undo step), S58 and S163 (Press to find), S94 (zoom),
S99 and S128-S131 (side panels), S118, S134, S136 (Align, Distribute, menus, Select All), S133 and S135 (shortcuts, menu bar),
08 S15 (History skips places), 01 S143 (the shared Undo bar), 01 S148 (Trace's axis rate), 13 S70 (Undo scopes), S119-S127 (declared actions,
drags with arguments), S147 (`binding.explain`), S150 (`profile.diff`).

## A. Statements

### The window and its look (R7, C5; decision D and the approved look)

- **N1** The Binding Flow Editor should be its own window, titled "Binding Flow Editor — <profile file>", that can be moved and resized and
  left open while the rest of the program is used. It should remember its size and place like the other tool windows. T (D)
  Touches: 01 (the tool windows that share the saved size and place; the lead names the S), 07 S99 (the Mapping Editor, the model window).
- **N2** The window should have the Device Mapping Editor's frame: a menu bar (**File**, **Edit**, **View**, **Insert**, **Arrange**, **Help**),
  a left panel, a canvas with rulers on a grey background, a right panel and a status bar. The right end of the menu bar should say **Running** while the profile is
  running and **Not running** while it isn't (see Proposal 1). T (D, approved look)
  Touches: 07 S135 (menu bar order), S133 (every menu command has a shortcut shown beside it), 13 S119-S127 (every command and drag is a declared action).
- **N3** The left panel, **Setup**, should hold a box **Find a control…**, the filters **All**, **Bound** and **Not bound**, and a foldable tree of every device
  with its controls, the Logical Device, the modes and the outputs (vJoy). Picking a control in the tree should show only that control's paths on the
  canvas, in every mode, and the status bar should say what is shown ("Showing: T.16000M (4 controls)"). **Not bound** should list the controls that have no binding.
  Dragging a control from the tree onto the canvas or onto an open end is part of the library and flow statements (R20). T (D, I)
  Touches: 05 (the control tree on the binding pages, the same names), 01 S158 (Search's words for where things are).
- **N4** The right panel should hold the Action Library's items (what it shows and how an item is used belongs to the library part of page 16, R17-R20). The two side
  panels should be built like the Device Mapping Editor's: each can be pinned and folded, can be resized by its inner edge, remembers its width, pin and open
  state, and gives way to the canvas in a narrow window. T (D)
  Touches: 07 S99, S128-S131 (the rules these panels copy); the library statements of page 16 part 3.
- **N5** The status bar should show, left to right: the zoom ("View 100%"), what is shown ("Showing: …"), the mode ("Mode Default"), then the last change
  ("Last change: Add connection Tempo (short) → Smart Toggle") or, while the profile is running, the last press and its time (N44). While a box's settings are open
  it should say "Editing: <action> (OK is one Undo step)". T (F, G)
  Touches: 01 S143 (the shared Undo bar's "Last change: …" wording), 07 S135.
- **N6** Boxes should be drawn like the Device Mapping Editor's chips (dark, fully rounded, a light outline), with the name on top and the box's settings line under it.
  Connections should be light lines between small round connection points; green, red and blue should be used only for state (lit, stopped, selected). A box with
  several connection points (Tempo's short and long, a Condition's true and false) should name them beside the points. T (D, approved look)
  Touches: 07 (the look of chips), 05 (the declared connection points, C2).

### Modes, gates and claims on the canvas (R8, decision B)

- **N7** Each mode should be a lane on the canvas, titled "Mode <name>", or "Mode <name> · inherits from <parent>" when it has a parent. A binding should be drawn
  in the lane of the mode it lives in. T (B)
  Touches: 04 S42 (a mode inherits from a mode).
- **N8** Every path should start with its control, then two gates, then its boxes. The first gate, **Mode**, should say **active** when the path's mode is the
  profile's current mode, **not active** when it isn't, and **inherited from <mode>** where a child mode runs its parent's path (N10). The second gate, **Claim**,
  should say "claimed: <device>" or "not claimed". T (B)
  Touches: 06 S196 (the reason record already says "another mode" and the claim result), 03 S36 (claims are Module Setup's, not the profile's).
- **N9** The gates should be read-only and drawn dashed. They should not be saved in the profile, can't be deleted or given connections, and are not Undo steps; they
  are drawn from the profile's modes, the claims in Module Setup and the state of the Run. Double-clicking a **Claim** gate should open Module Setup for that device. T (B)
  Touches: 03 (Module Setup, claims), 04 S49 (nothing "saved in the profile" here, so the lock doesn't concern the gates).
- **N10** Inheritance should work as it does today: for a control a child mode has its own bindings for, they run and the parent's don't; for a control it has
  none for, the parent's run. The child's lane should show the inherited bindings as one dashed chip that names the controls ("Button 2, Button 3, X Axis · inherited from
  Default", "they run Default's paths above") and show only its own bindings as boxes. T (B)
  Touches: 04 S42. No S states the override today (the code is `wiring/runtime.rs`); see Question 2.
- **N11** While the profile is paused, a **Pause** gate should be drawn on each path after Claim, and each box that keeps running while paused (Pause / Resume, Load Profile
  and any kind its declaration says keeps running) should be marked. While the profile isn't paused no Pause gate is drawn. T (B)
  Touches: 06 (Pause / Resume; "paused" is a reason in S196), 05 (the registry's "keeps-running-while-paused", R6).
- **N12** A Condition's test "current mode is …" (page 05's part) should be drawn on its box like its other tests, so a path that splits by mode further along can be
  read on the canvas. T (B)
  Touches: 05 (Condition, the mode test).

### Editing at once, one Undo step each (R9, decision F)

- **N13** A change to the wiring should take effect on the open profile the moment it is made, with no Apply or Discard for the chart. The changes are: drawing a
  connection, deleting a connection, reordering the connections that leave one point, adding a box (from the library or from Insert), deleting a box, dropping a library
  item, and moving boxes (N27). Each should be one Undo step with a name. T (F)
  Touches: 05 S24, S25 (the pages' OK and Delete become steps of the same list, N20), 07 S55a (one gesture is one step; the model).
- **N14** A connection should be drawn by dragging from a box's connection point to another box (or the other way); selected by clicking it; deleted with Delete or
  **Edit › Delete**. The connections that leave one point should show their numbers and the user should be able to change the order they run in (A.3). The exact gesture for
  reordering is not fixed by the design: see Question 4. T (F, A.3)
- **N15** Double-clicking a box, or pressing Enter on a selected box, should open that action's own settings editor (the one Device Bindings uses today), titled
  "<action> · <control> · Mode <mode>", while the box stays outlined. **OK** should apply the settings as one Undo step, **Cancel** should change nothing, and **OK** with nothing
  changed should make no step (05 S24). The settings editor should hold only the action's own settings: what used to be its lists (Tempo's short and long press, a Condition's true
  and false) are the box's connection points, connected on the canvas. T (F; C10 and correction 11 for the last sentence)
  Touches: 05 S24, S25, and the per-action forms.
- **N16** A change should be named so Undo shows what it will take back. **Edit › Undo** and **Edit › Redo** (Ctrl+Z, Ctrl+Y, as in the Device Mapping Editor) should read
  "Undo <name>" and "Redo <name>", and the status bar should show "Last change: <name>". T (F)
  Touches: 07 (Edit › Undo / Redo, Ctrl+Z / Ctrl+Y), 01 S143.
- **N17** While a box's settings editor is open, an edit made in another window to the same input (a Device Bindings page, Manage Modes, History's Restore) should show in the chart,
  and **OK** should be refused with "This input was changed while its action editor was open." (today's text and rule). The chart should follow every change made elsewhere while it is open. T (D, F)
  Touches: 05 S24, 08 (History Restore), 04 S46a (Manage Modes' edits).
- **N18** Moving a box while its settings editor is open should not make that editor's **OK** fail as "changed" (correction 6): a place is not part of what the draft compares. T (E, correction 6)
  Touches: 08 S15 (places are left out of History for the same reason).

### One Undo list (R10, C4, correction 9)

- **N19** The profile model should own one Undo list for the person's own binding edits. The Binding Flow Editor and the four binding pages (Device Bindings, Keyboard, Logical Device,
  OSC) should use it: Ctrl+Z in either window takes back the latest change made in either, and each step's name says where it was made. T (F.2, correction 9)
  Changes 05 S35 (C1 below).
- **N20** A step in the list should be one wiring change (N13), one **OK** in a box's settings, one Delete of an action on a page, or one move (N27). T (F)
  Touches: 05 S24, S25, S35.
- **N21** The program-driven Undo scopes should stay as they are: the control API's own journal (`undo {scope: api}`), the plugin Applier's Undo, Search's binding fix and Manage Modes' Undo. A change
  made by one of them should show in an open chart but should not become a step in the shared list, and Ctrl+Z in the editor should not take it back. T (correction 9)
  Touches: 13 S70 (unchanged; its text names exactly these scopes), 15 S9 (the plugin Applier), 04 S46a (Manage Modes' Undo).
- **N22** The shared list should keep 50 steps, and a new change should clear Redo (the numbers and the clearing rule: Question 5). T (F.2)
  Touches: 05 S35 (50 steps per page today).

### While the profile is running (R11, F.3)

- **N23** While the profile is running, the Binding Flow Editor should let the user look: pick a control, filter, scroll, zoom, select, press a control to find it (N36), open a box's
  settings to read them, and see the lights (N37-N46). Nothing saved in the profile should change, except moving boxes and tidying (N24). The controls that would edit (drawing, deleting, dropping,
  **OK** in a settings editor, Insert) should be greyed or do nothing, with no new message text; the running note should read only "The profile is running." T (F.3)
  Touches: 04 S49 (the lock, kept), 05 S32.
- **N24** While the profile is running, moving boxes and the Arrange commands that only move boxes (Tidy Everything, Tidy Selection, Align, Distribute) should still work, because a
  box's place is saved in the profile but is not part of the Run. T (F.3)
  Changes 04 S49 (C2 below).
- **N25** While the profile is running, the Action Library's rows in the docked panel should be greyed (nothing can be dragged in). T (F.3)
  Touches: the library statements of part 3.
- **N26** Switching modes should stay allowed while running, as 04 S49 says. The status bar's mode and the Mode gates (N8) should follow the current mode as it changes. T (F.3, B)
  Touches: 04 S49 (switching modes), 06 S38 (a release after a mode change still reaches the bindings of the mode of the press; its lit path is that mode's lane).

### Places (R12, decision E, correction 6)

- **N27** A box should have a saved place (x, y) once the user has moved it. A move should be one Undo step per drag, made when the mouse is let go (several selected boxes moved
  together are one step). A box nobody has moved should have no saved place and should be laid out automatically (N29). T (E)
  Touches: 07 S55a, 08 S15 (N28).
- **N28** A box's place should be saved on the box, in the profile and inside flows, so it keeps its place when its flow or binding travels (profile Export, a Device Library configuration, Restore,
  a Device Pack). History should skip places: a move should make no History entry, and a save in which only places changed should record nothing. A move should still change the open profile, saved
  when the profile is saved. T (E)
  Changes 08 S15 (C3 below). Touches: 08 (Export / Import Device, `.gmap`), 10 (configurations, Copy, Restore), 13 S150 (Question 6).

### Layout and drawing (R13, C6, decision I)

- **N29** Boxes with no place should be laid out automatically, left to right inside each mode lane: first the control, then its gates, then each step by its depth from the control, then
  the outputs, ordered so that connections cross as little as possible. The same profile should always give the same layout, and boxes that have a place should stay where they are. A box dropped
  on empty canvas should take the place where it was dropped. T (I, C6)
- **N30** **Arrange › Tidy Everything** should lay out every box in the shown lanes as N29 does, and **Tidy Selection** only the selected boxes. Each should be one Undo step and should work while
  the profile is running (N24). What happens to the saved places afterwards is Question 3. T (I)
- **N31** **Arrange** should also offer Align and Distribute on the selected boxes, as the Device Mapping Editor's do (Align Left, Align Top and the rest, Distribute Across, Distribute Down),
  **Zoom to Selection** and **Zoom to Fit**. Each Align and Distribute should be one Undo step. T (I)
  Touches: 07 S118, S134 (Align and Distribute), S94 (zoom).
- **N32** Dragging on empty canvas should select the boxes and connections inside the rectangle (band select), Select All should select everything shown, and Delete should remove the selection as one
  step. Deleting a box should remove it and every connection to or from it; boxes that were reached only through it stay (Question 4). T (I, F)
  Touches: 07 S136 (Select All), 05 S25.
- **N33** Zoomed out, a box should shrink to a chip with its title only, and a path's gates should shrink to one dashed "Mode · Claim" chip; a lane's inherited bindings stay one dashed chip. Zoomed in,
  boxes should show their settings line. The zoom where this changes is Question 7. T (I)
- **N34** Only the boxes and connections in view should be drawn, so a profile with hundreds of bindings stays responsive; scrolling or zooming should draw the rest as soon as it comes into view. T (I)
- **N35** When a lane shows only part of its bindings, the status bar or the lane title should say how many are shown ("12 of 74 bindings shown"). T (I; seen in picture 07)

### Press to find (R13)

- **N36** With the editor open, pressing a control on a device should find it: select it in the **Setup** tree, bring its path into view in every lane that has one, outline it, and write "found: you pressed it"
  beside it. It should work whether the profile is running or not, and should change nothing saved. Whether it also changes what is filtered is Question 8. T (I)
  Touches: 07 S58, S163 (Press to find on the Mapping Editor), 02 (the input cache that carries presses to windows).

### The live layer (R14, decision G, corrections 5)

- **N37** While the Binding Flow Editor is open, the program should add one observer of presses, and closing the window should remove it; with no editor, Trace's Path row and `binding.explain` unchanged,
  the program should do no extra work per press. T (G)
  Touches: 06 S196 ("one check per event when none listens"), 13 S147.
- **N38** The live layer should be built from the one reason record, the same record that feeds Trace's Path row and `binding.explain`, made to name the boxes and connections a press took. For the same press,
  the chart's stop reason and the Path row's reason should say the same words. T (G)
  Changes 06 S196 (C4 below). Touches: 13 S147.
- **N39** The last press should be lit: its control, gates, boxes and the connections it took in green; the boxes and connections it didn't take stay grey. The light should fade out 2 seconds after the press, and a
  new press should replace the lights of the earlier one. T (G)
- **N40** Where a press stopped, the box should turn red and give the reason in words from the reason record: for example "stopped here: Button 5 isn't held (nothing on false)"; where a binding didn't run at
  all, the reason is on its Mode or Claim gate ("not run: another mode", "not run: paused"). T (G)
  Touches: 06 S196 (its list of reasons).
- **N41** For an axis, the value should show on the lit connections as a small label (0.42 into a Response Curve, 0.31 out of it). Updates reaching the editor should never be more than Trace's axis rate (01 S148: 0.1
  to 50 a second, 10 by default), however fast the axis moves, and the last value should always end up shown (Question 11). T (G, correction 5)
  Touches: 01 S148, 06 S196 ("axes at the axis rate limit").
- **N42** The program, not the window, should apply that rate: axis events beyond the rate should not build a path record for the editor at all. T (correction 5)
- **N43** Hovering a lit connection should show that step's time ("Tempo → Smart Toggle · 0.02 ms"). T (G)
  Touches: 06 S196 ("the time between steps").
- **N44** The status bar should show the last press and its whole time, end to end ("Last press: Button 3 → vJoy 1 Button 5 in 0.06 ms end to end"). T (G)
- **N45** While the profile isn't running the chart should show no lights from presses, and stopping the profile should clear the lights. (Preview lights its own presses with the same layer: page 16 part 3.) T (G)
- **N46** Showing the live layer should not change what any press does or what reaches the outputs, and should not count a press twice in the binding counters (06 S197). T (G)

## B. Changes to existing statements

**C1: 05 S35** (Undo and Redo of the binding pages).
- Current: "Undo/Redo should step back and forward through each OK and each Delete, 50 steps." (each page has its own list)
- New: "Undo/Redo should step back and forward through each change to the wiring, each OK and each Delete, 50 steps. The list belongs to the profile, so Device Bindings, Keyboard, Logical Device, OSC and the Binding Flow Editor share one (page 16 N19)."
- Why: decision F.2. A change to the connections can cross controls and devices (one box with several connections in), so a snapshot per page can't take it back.

**C2: 04 S49** (the edit lock). Add after the "Not locked, because they are not saved in the profile: ..." sentence:
- New sentence: "Moving a box in the Binding Flow Editor, and the Arrange commands that only move boxes, stay allowed while a Run is going: a box's place is saved in the profile but is not part of the Run, like the OSC page's feedback steps."
- Why: decision F.3, line approved by the user 2026-12-23.

**C3: 08 S15** (what History records).
- Current: "Only the settings the user chooses ... should be recorded; window sizes and places, internal memory and HidHide's automatic picture links should not."
- New: add "the places of boxes in the Binding Flow Editor" to the "should not" list.
- Why: decision E (a place is saved in the profile; a move makes no History entry).

**C4: 06 S196** (the reason record). Add that each step names its box and the connection taken, a stop names its box, and the record can also be wanted by the editor's observer, not only the Path row. The engine part owns the wording; listed so N38 has its partner.

## C. Proposals for the user (better designs; not in the statements)

1. **Status word.** The pictures (and the real Device Mapping Editor) say **Not running**. Glossary row 9 lists "Not Running" as rejected and uses **Running** / **Stopped**. N2 follows the pictures; "Stopped" is the glossary's word. One word to change.
2. **Moves in the Undo list.** Six nudges of one box become six steps and bury the wiring changes below them. Merge consecutive moves of the same boxes into one step, so Ctrl+Z after nudging goes back to where it started.
3. **Align commands.** The picture shows only Align Left, Align Top, Distribute Across and Distribute Down. N31 says "as the Device Mapping Editor's", which has more; show the whole set for consistency.
4. **Menu rows.** The design names the menus, not their rows. I would give **Edit**: Undo, Redo, Select All, Delete; **View**: zoom commands, Show Everything, Show Only the Picked Control, Reset Panels, Fit; **Insert**: Action…, Flow…; **Help**: Help for this window. Each with its shortcut shown (07 S133).
5. **Claim gate to Xbox.** Xbox output has no claims, so a path to a pad has the stick's Claim gate only. This looks right but the pictures only show vJoy; confirm with a picture before the build.
6. **Mode gate words.** "active / not active" is easy to misread on a lane that isn't current. "current / not current" would match "current mode is …".
7. **A refused connection** could flash red for a moment and vanish with a one-line status note (Question 1).
8. **The 2 s fade** is fixed. A View option (1-10 s) would cost one setting; leave it fixed until someone asks.

Left out because the design is silent and a guess would be a new decision: cut / copy / paste of boxes; keyboard nudging of boxes; a "Follow presses" toggle's name (Question 8); the ids of the editor's declared actions (C12 is another part); the exact zoom range.

## D. Questions for the user (real gaps)

1. **What does the user see when a connection is refused?** The design says a loop without a Wait box is "refused as drawn", and the registry says which inputs a box accepts (button, axis, hat), but not what the person sees.
   - a) (recommended) The connection isn't made, and the status bar says why in one line ("Not connected: that would make a loop without a Wait box." / "Not connected: Tempo takes a button, and X Axis is an axis."). Silent refusal leaves people guessing; a status line needs no window.
   - b) A small message box each time (interrupts a drag).
   - c) Nothing.
2. **Is the inheritance override in the spec at all, and what does the parent's gate say?** I found 04 S42 (a mode inherits) but no statement that a mode's own bindings for a control replace the parent's; only the code says it. Also, when the child mode is current, what does the Mode gate on the parent's own path say?
   - a) (recommended) Add an S: "a mode's own bindings for a control replace its parent's; the parent's run for controls the mode has none for". The parent's gate says "active (inherited by Combat)" while the child is current.
   - b) Add the S, and the parent's gate says "not active" (simplest; the inherited chip in the child lane tells the story).
3. **After Tidy, are the boxes placed or automatic?**
   - a) (recommended) Tidy saves the result as places. The layout stays put when new boxes are added, and Tidy can be run again any time.
   - b) Tidy clears the places (boxes become automatic again): the chart always matches the layout rule, but adding a box can move the others.
4. **Deleting a box in the middle of a path, and the gestures.** The design lists draw, select, delete, reorder and move, but not the keys, and not what Delete does to the boxes after the deleted one.
   - a) (recommended) Delete removes the box and all its connections as one step; the boxes after it stay, unreached. Reorder: right-click a connection › **Move Earlier / Move Later**, with numbers drawn on the connections. Keys: Delete, Enter (settings), Esc (cancel a drag).
   - b) Deleting a box reconnects what came into it to what left it, when there is one of each. Helpful for a straight chain, surprising for a split.
5. **How long is the shared Undo list, and when does it clear?** Today each page keeps 50 steps, drops steps when a mode is deleted and rewrites them when the profile changes underneath.
   - a) (recommended) 50 steps in all (05 S35 and 13 S70 say 50). It clears when another profile opens; steps that can't apply any more (a deleted mode) are dropped as today.
   - b) A larger limit (200), since moves and each connection are steps now.
6. **Do places show in `profile.diff` and the Library's Compare?** The design says History skips them; the code map also lists `profile.diff` (13 S150), the Library's compare and the stale-draft check.
   - a) (recommended) All skip places, so "what differs" never reports a box that only moved.
   - b) `profile.diff` shows places as their own line ("5 boxes moved"); History still skips them.
7. **At what zoom do boxes shrink to chips, and what is the zoom range?** The Mapping Editor zooms 50-600% (07 S94); picture 07 is at 35%.
   - a) (recommended) 10% to 400%; boxes turn to chips below 60%.
   - b) The Mapping Editor's range (50-600%) with chips below 75%; Zoom to Fit may then not fit a large setup.
8. **Does pressing a control change what is filtered?** The first notes (Q2) said the chart "can follow the control being pressed"; the design's press to find only finds and outlines.
   - a) (recommended) When everything is shown, pressing finds it (scroll, outline). When one control is shown, pressing a different one switches to it only if **View › Follow Presses** is on (off by default).
   - b) Pressing always switches the filter to the pressed control.
   - c) Pressing never changes the filter; a control not shown is only named in the status bar.
9. **Which events light the path?** The design says "the last press", but a release, an axis move and a hat change are events too (a release reaches Map to vJoy to let go).
   - a) (recommended) Every event on a control lights its path, and the status bar says "Last press", "Last release" or "Last move".
   - b) Only presses and axis moves light; releases never do.
10. **Are moves Undo steps while the profile runs?** 04 S49 says Undo does nothing for a step that would change the profile; a move changes a place.
    - a) (recommended) Moves are steps even while running; Undo while running is available only when the newest step is a move, and greyed when it is a wiring change. The list stays in order.
    - b) Moves are never Undo steps (drag it back).
11. **When an axis stops moving, is the last value shown?** A rate limit can drop the final event and leave a stale value on the lit connection.
    - a) (recommended) The final value is sent once the rate window ends, so the label ends on the real value.
    - b) Only values at the sampling times show (may end a little stale; it fades after 2 s anyway).

## E. Tests the statements need

- N1-N2: the window opens through its declared action, remembers size and place, shows the six menus, and Running / Not running follows the profile.
- N3: picking a control filters; All / Bound / Not bound; Find a control narrows the tree; the status bar names what is shown.
- N4: the right panel pins, folds and keeps its width (as 07's side panel tests).
- N5: the status bar's parts after a change, while a box's settings are open, and while running.
- N6: a box with two connection points names both (checked through the window read).
- N7-N8: lanes in Manage Modes' order with the parent's name; the Mode gate says active / not active / inherited as the current mode changes; the Claim gate text.
- N9: gates can't be selected, deleted or connected; double-click on Claim opens Module Setup; the profile file holds no gate.
- N10: a child mode with its own Button 4 runs it and not the parent's; for Button 2 it runs the parent's; the lane shows one dashed inherited chip naming the controls.
- N11: the Pause gate appears only while paused; Pause / Resume and Load Profile boxes are marked.
- N12: a Condition box with a mode test shows its modes.
- N13: each wiring change takes effect on the engine's next press with no Apply, and is one named step.
- N14: connect, select, delete, reorder; a refused connection (loop without Wait) makes no step.
- N15: OK is one step, Cancel none, OK unchanged none; the settings form shows no list.
- N16: the Edit menu reads "Undo <name>"; the status bar names the last change.
- N17: an edit from Device Bindings while a settings editor is open refuses OK with the old text; the chart shows the edit.
- N18: move the box with its editor open, then OK, applies; fails on the old code if a place is part of the draft's fingerprint.
- N19-N20: a change on Device Bindings and one in the editor are taken back in order by Ctrl+Z in either window; fails on today's per-page lists.
- N21: an `undo {scope: api}` change shows in the chart but Ctrl+Z in the editor doesn't take it back; 13 S70's scopes unchanged.
- N22: the 51st change drops the oldest; a new change clears Redo.
- N23, N25: while running, draw / delete / drop / OK / Insert do nothing with no new text; the library rows are greyed; look and pick work; "The profile is running." is the only note.
- N24: a move and a Tidy while running change the saved place and nothing else; the Run is unaffected.
- N26: a mode change while running moves the status bar's mode and the gates.
- N27-N28: a move saves a place, unmoved boxes have none; a place survives Save, Export, Restore, Device Pack and a flow insert; History records no entry for a move or a place-only save; the profile counts as changed.
- N29: layout is deterministic (same profile, same places, twice); moved boxes stay; a dropped box takes its drop place; crossings no more than a fixed fixture's.
- N30-N31: Tidy Everything / Selection, Align, Distribute, Zoom to Selection / Fit each make one step and work while running.
- N32: band select, Select All, Delete (a box and its connections).
- N33, N35: below the zoom threshold boxes are chips and gates one chip; the "12 of 74 shown" text.
- N34: off-screen boxes are not drawn (a count of drawn items on a large fixture).
- N36: pressing a control with the profile stopped and running finds and outlines it and changes nothing saved.
- N37, N45, N46: one observer exists while the editor is open and none after it closes; no lights while stopped; the binding counters (06 S197) count each press once.
- N38: for the same press, the Path row and the chart give the same stop words; the record names boxes and connections.
- N39-N40: a press lights the taken path and greys the rest; fades at 2 s (fake clock); a Condition stop is red with its reason; "another mode" and "paused" reasons on the gate.
- N41-N42: 1000 axis events in a second at rate 10 give at most 10 updates and end on the last value (correction 5; fails on today's `dispatch.rs:354`, which builds a record for every event).
- N43-N44: a step time on hover and the end-to-end time in the status bar come from the record's step times.
- Pictures: the editor opened through the control API on a test copy at the user's size, compared with approved pictures 03, 04, 05 and 07 before any install.
