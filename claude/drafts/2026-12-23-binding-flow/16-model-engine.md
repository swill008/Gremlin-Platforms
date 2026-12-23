# Page 16, section 8, part 1: the model and the engine (DRAFT)

Draft for the lead. Scope: R1-R6 (connections replace lists; one box, one memory; out points and order; loops only
through a Wait box; the mode test; action declarations and the registry), components C1-C3, the edge cases of the
design's section 7 that concern them, and corrections 1, 6 and 8 of its section 12. Started 14:56, ended 14:59 (shell clock).

Tag used on every new statement (shortened below as "TAG"):
`[new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage 1)`.
Every statement here is stage 1. Statements are numbered N1, N2, ...; the lead assigns the real S numbers.
Page references are `page S number`, read from `claude/program-map/` in act-stage2.

Words used: Binding Flow Editor / Flow Editor, connection, flow, Wait, open end, Action Library, "current mode is ...".
"Box" is the design's word for a control, action or output on the chart. "Point" is a place on a box where
connections leave (Tempo's short and long, Condition's true and false, "out").

---

## A. Connections: what a binding is (R1, C1; decision A, A.1)

**Opening and saving**

- **N1** It should treat a binding as boxes (a control, actions and outputs) joined by connections, saved in the
  profile, and no binding should hold a list of actions any more. TAG (A) Touches 04 S71, 05 S17, 05 S65.
- **N2** It should let a connection run from a named point on one box to another box, let one point have several
  connections leaving it, and let one box have several connections coming in. TAG (A, A.2) Touches 05 S60.
- **N3** It should write connections in the profile file at format version 17 and read back exactly the boxes,
  connections, settings and places it wrote. TAG (A) Reading the older layouts is the converter's (R23), not this
  page's. Touches 04 (the profile file statements).
- **N4** It should have no program code that reads or writes an old action list once the change is in, apart from the
  one-time converter: the pages' row text, Search, Health, History's comparison, Device Pack and Library copy and
  restore, the control API's binding calls, the plugin Applier, the Sensitivity window, the Logical Device links,
  Auto Mapping and the action editors all work from connections. TAG (A.1; correction 1: about 90 program files, 29
  in actions, 30 in core, 8 in app, 23 in ui; about 150 test text files and 29 binary packs) Touches 05 S60, S65,
  S67; 08 S15; 13 S70, S72, S150.
- **N5** It should not keep a second way to store or run a binding beside connections, and not a bridge between the
  two. TAG (A.1; "one way"; no temporary code, CLAUDE.md) Touches nothing else; this records the user's choice of
  A.1 a).

**What the model refuses**

- **N6** It should refuse a connection whose box can't take what arrives, using the accepted inputs the registry
  declares (N36): a button, an axis or a hat. The refusal changes nothing. TAG (A, C) Touches 05 S4, S5, S164.
- **N7** It should never delete a box when a connection is deleted: deleting a connection removes that connection alone. TAG (A) Touches 05 S47. (Deleting a box: see Question 2.)
- **N8** It should refuse a connection from a box to itself, and any connection that makes a loop with no Wait box in
  it (N24), whichever way the connection is made: drawn in the Flow Editor, inserted with a flow, set by the control
  API or the plugin Applier. TAG (A.4) Touches 13 S72.

## B. One box, one memory (R2; decision A.2)

- **N9** It should make a box that has several connections coming in one live object with one memory: it runs each
  time any of those connections brings it something, with the value that connection brings. TAG (A.2) Touches 04 S71,
  05 S41, S62.
- **N10** It should let two controls feed one Smart Toggle, so that a press of either flips the same toggle. A box
  that needs a separate memory for each place is two boxes. TAG (A.2)
- **N11** It should run a box twice when one press reaches it by two different paths (for example, through a fork that
  joins again), once for each arrival, in the order of N15. TAG (A.2; see Question 3)
- **N12** It should keep a box's memory when the mode changes, and let a release that arrives after a mode change
  reach the boxes the press went through (06 S38). TAG (A.2, A.5) Touches 06 S38.
- **N13** It should still send one press of a timing box fed by two controls through its one memory, so Tempo, Double
  Tap and a repeating Macro see both controls' presses mixed. It allows this and does not refuse it; the logic
  checker hints (page 16, checker part). TAG (A.2; edge case in section 7) Touches 05 S145.

## C. Out points and order (R3; decision A.3)

- **N14** It should give a value-changing box (Response Curve, Axis Sensitivity) an **out** point, and pass the
  changed value only along the connections that leave that out point. Every other point passes the value as it came
  in. TAG (A.3) Touches 05 S80a, S153, S160 and 06 (the path of a value).
- **N15** It should run the connections that leave one point in a numbered order, one after another, each box
  finishing its work for that arrival before the next connection runs. TAG (A.3) Touches 05 S80a.
- **N16** It should show that number on each connection, give a new connection the next number, close the gap when a
  connection is deleted, and let the person change the order (one named Undo step). TAG (A.3; the gesture is the
  editor part's) Touches nothing else.
- **N17** It should not let one connection's stop (a Condition that is false with nothing on false, a box that fails)
  keep the other connections leaving the same point from running. TAG (A.3)
- **N18** It should give a box with its own result (Merge Axis, Split Axis, Hat Buttons, Condition) the same rule it
  has today: each of its points passes what that kind declares for it. TAG (A.3, C; see Question 4)

## D. Loops only through a Wait box (R4; decisions A.4, A.5, A.6)

**The rule**

- **N19** It should allow a loop only when every way round it passes a Wait box. TAG (A.4)
- **N20** It should refuse a connection that would make a loop with no Wait box in it, as it is drawn: nothing
  changes, and the person is told why. Proposed words: "That connection would make a loop. Put a Wait box in the
  loop first." TAG (A.4; wording to approve) Touches 05 S66.
- **N21** It should open a file that holds a loop with no Wait box, and say so in Health, in a line of its own that
  names the boxes (proposed name: **Loop without Wait**; to approve against the glossary). The Run leaves the boxes
  of that loop out and runs the rest of the profile. TAG (A.4; edge case; was: a loop fails the whole Wiring build at
  depth 64) Touches 05 S67, S99; 01 S197 (Health).
- **N22** It should keep Logical Device's own limit as it is: a loop between controls stops after 8 sends, with the
  warning of 06 S94. A Wait box does not change it. TAG (A.4) Touches 06 S94, S94a (no change).

**The Wait box**

- **N23** It should offer a **Wait** action with a wait time of at least 10 ms, and refuse a smaller time in its
  settings. While it waits, no other binding, timer or macro is held up: it runs on the input thread's own timers,
  as a Macro's waits do (06 S100). TAG (A.4, A.5) Touches 05 S92; 06 S65, S100.
- **N24** It should let the Wait box's repeat setting be one of **While held**, **A set number of rounds** or **Until
  pressed again**, the same three ways a Macro repeats (06 S65). TAG (A.5; see Question 1 for what it repeats)
- **N25** It should, with **While held**, go on round after round until the control that started it is released, and
  stop on that release even after a mode change (06 S38). TAG (A.5, A.6) Touches 06 S38.
- **N26** It should, with **A set number of rounds**, run the loop's boxes that many times in all and then stop.
  TAG (A.5; "in all" is a detail decided here, as a Macro's Count does; see Question 6)
- **N27** It should, with **Until pressed again**, go on until the control that started it is pressed again.
  TAG (A.5; see Question 6)
- **N28** It should end every loop at once when the profile stops, and let a mode change leave loops running. TAG
  (A.5) Touches 05 S92, 06 S20.
- **N29** It should let a box inside the loop end it early: when a Condition in the loop is false with nothing on its
  false point, that round ends there and no further round starts. TAG (A.5; see Question 7)
- **N30** It should treat a press that reaches a Wait box whose loop is already running as Macro does: with **While
  held** it is ignored (only the release of the control that started it stops the loop); with **Until pressed
  again** it stops the loop; with **A set number of rounds** it is queued, and the rounds play once more after the
  current ones. TAG (A.6) Touches 05 S92, 06 S65.
- **N31** It should, when the profile is paused, let a Wait loop already running go on and not start a new one from a
  press that arrives during the pause, as macros and waiting timers do (06 S36). TAG (A.4; follows 06 S36; see
  Question 8) Touches 06 S36, S37.

## E. The mode test (R5; decision B)

- **N32** It should let a Condition test **current mode is ...** with one mode or several, true when the current mode
  is any of the modes listed. The test sits in the Condition beside its other tests and joins with them through the
  Condition's own All / Any. TAG (B) Touches 05 S116, S145, S146.
- **N33** It should take "current mode" to mean the mode the program is in when the Condition runs, not the mode of
  the lane the binding was drawn in. A binding a mode inherits sees the mode that is current. TAG (B; code map part B)
  Touches 04 S44.
- **N34** It should keep a Condition's release on the branch its press took, mode test included, even when the mode
  has changed in between. TAG (B) Touches 05 S145.
- **N35** It should rename a mode in every mode test that names it, and take a deleted mode out of the tests that
  name it. A test left with no mode is unfinished: Save asks first, and the Run leaves the whole Condition out (05
  S66, S99). TAG (B, C; deleted-mode rule: see Question 5) Touches 04 S44, S46; 05 S38, S66, S99.

## F. Action declarations and the registry (R6, C2; decision C; correction 8)

- **N36** It should have each action kind declare itself once, in its own file: its tag, shown name, palette
  heading, accepted inputs (button, axis, hat), connection points, whether it changes the value, and whether it
  keeps running while the profile is paused. TAG (C) Touches 05 S4, S6, S7.
- **N37** It should declare connection points as named points (Condition's **true** and **false**, Tempo's **short**
  and **long**, Double Tap's four, Axis Delta's positive and negative, Split Axis's lower and upper), a numbered set
  (Chain's steps), one point for each direction (Hat Buttons), one point (Merge Axis, Smart Toggle), and **out** for
  the value changers (N14). TAG (C; Dual Axis Deadzone, Description and Reference: see Question 9)
- **N38** It should feed everything that needs to know the kinds from the one registry: the run, the profile model's
  rules and templates, the Action Library's and the Flow Editor's palette and insert menu, the Help lists, Health,
  Search's binding text and the shown names. TAG (C; correction 8: seven partial lists today, the run factory, the
  profile model's rules, `qml/action_kinds.js` (its kinds and headings only), `usages` `children_of`,
  `usages` `leaf_actions`, `child_behavior`, and the shown names in the actions' rules and the binding summary)
  Touches 05 S4, S6; 01 S164.
- **N39** It should have no other list of action kinds, their names or their connection points anywhere in the
  program, and let a new kind appear in all of those places by declaring itself. TAG (C)
- **N40** It should fail a guard test when a kind can be built and has no declaration, when a declaration has no
  builder, when a declared connection point is one the builder doesn't handle, or when a builder handles a point no
  declaration names. The guard covers all seven lists of N38. TAG (C; correction 8)
- **N41** It should put the Wait action under **Logic and Timing** and the Condition's mode test among the
  Condition's test kinds, both declared the same way as the other kinds. TAG (C; the heading is a proposal, see
  Proposals) Touches 05 S4.
- **N42** It should read "keeps running while the profile is paused" from the declaration (Pause and Resume and Load
  Profile say yes; every other kind, Wait included, says no), instead of a separate check. TAG (C) Touches 06 S36.
- **N43** It should keep `qml/action_kinds.js`'s control-API part (the editors' declared actions); only its list of
  kinds moves to the registry. A settings form opened in the Binding Flow Editor registers its control-API actions
  under that window's name, not the main window's. TAG (C; correction 7) Touches 13 S119, S125, S127.

## G. A box's place and an open settings editor (E; correction 6; belongs here for the model)

- **N44** It should keep a box's place (x, y) outside the box's settings, or leave it out of the settings' stale-draft
  comparison, so that moving a box never makes OK in that box's open settings editor fail with "This input was
  changed while its action editor was open." TAG (E, F; correction 6) Touches 05 Q8 (stale draft), S26.
  Cross-reference for the other drafter: the same skip is needed in History's comparison (08 S15), `profile.diff`
  (13 S150) and the Library's "same configuration" text (10); this statement is only the editor's OK.

---

## Existing statements that change (current text, new text, why)

1. **04 S71** now reads: "It should remove a deleted action and its children from the library unless another input
   uses them; a shared action stays."
   New: "It should remove a deleted box and its connections; a box that other connections still reach stays, and a box
   no connection reaches stays as a box with a hint until it is deleted (see Question 2)."
   Why: there are no children lists; sharing is several connections into one box (N9).
2. **05 S17** now reads: "Containers (Chain, Tempo, Condition, Double Tap, Smart Toggle, Description, Reference)
   should show the actions inside them; an empty container shows as an empty sequence."
   New: "A box with connection points shows each point on the chart; a point with no connection stays empty and
   visible."
   Why: the tree goes (R15); the points are the container's branches (correction 11).
3. **05 S60** now reads: "Reference should let you share an existing action of the same input type (both inputs
   use the same action) or Duplicate it (an independent copy of it and everything inside)."
   New: depends on Question 9 (recommended: Reference goes; the same sharing is a second connection into the
   existing box, and Duplicate is Duplicate on the box).
   Why: a connection into an existing box is the sharing.
4. **05 S65** now reads: "Save should write only actions an input uses (deleted, replaced and draft ones stay in
   memory for Undo)."
   New: "Save should write every box in the profile and every connection; boxes deleted in this session stay in
   memory for Undo only."
   Why: the logic checker's hint "a box nothing reaches" (R22) means such a box is kept (Question 2).
5. **05 S67** now reads: "A profile naming a missing child action should open (no hang); the missing child is
   dropped on save." (with its load notice, "1 action is missing from this profile and was left out: ...")
   New: the same for a connection that names a box the file doesn't hold: it opens, says so once per load, leaves
   the connection out in memory, and the file changes only at Save.
6. **05 S80a** now reads: "A value changed inside a Condition's TRUE or FALSE list is what the actions after the
   Condition in the same list see (unlike Split Axis, Q10). So a Condition can choose between two Axis Sensitivity
   actions and the outputs follow it once."
   New: "A Condition can choose between two Axis Sensitivity boxes by connecting its true point to one and its false
   point to the other, and joining their out points to one output box, which runs once, for the branch that ran."
   Why: A.3, value travels only along out connections; this is the example in the design's pictures.
7. **05 S99** now reads: "Run should not run unfinished actions. ... A Condition with an unfinished condition ...
   is left out whole at Run; the rest runs."
   New: add: "A loop with no Wait box is left out in the same way, the boxes of that loop only (N21)."
8. **05 S164** now reads: "Every action works as the kind of input its binding is on, also after a profile is
   loaded." New: a box takes the input type of the connections that reach it; see Question 10.
9. **06 S38** now lists the actions a release after a mode change reaches ("Map to vJoy, ... Smart Toggle, Double
   Tap, Condition, Hat Buttons ..."). New: add **Wait** loops held by a control (N25).
10. **06 S36** now says what goes on while paused ("macros, waiting Tempo, Double Tap and Smart Toggle timers ...").
    New: add "a Wait loop already running" (N31).
11. **05 S92** now reads: "A macro should stop with Stop (every step checks; Pause and repeat delay end at once)
    ...". New: add "and every Wait loop" (N28).
12. **04 S44 / S46** (rename, delete a mode) list what moves with a mode. New: add "Condition mode tests" (N35).
13. **05 S4 / S6** (Add Action lists only suitable actions; follows Options > Actions > Add Action Menu; Root never
    listed): the list is now the declared accepted inputs and headings (N36); where the menu appears moves to the
    Flow Editor's insert menu and the docked Action Library (see Question 8).

Touched but unchanged in meaning (checked): 04 S49 (the lock; moves of boxes pass, the editor part's line), 05 S41
and S62 (OK on a shared action changes it for every user: it now means a box with several connections in), 05 S145
(a Condition's release follows its press), 06 S94 and S94a (Logical Device's 8-send limit), 06 S100 (the input
thread), 09 S157 and S158 (the OSC Feedback rows; the converter part decides), 06 S196 and 13 S147 (the reason
record becomes connection-aware: the live-layer part).

---

## Edge cases of section 7 that this part covers

- A loop without a Wait box: N8, N20, N21.
- A timing box fed by two controls: allowed, N13 (the hint is the checker's).
- A Wait loop and a re-press: N30.
- A release after a mode change still stops a held loop: N25, N12.
- A shared action with memory in an old file becomes one box per place: the converter's (R23, C11, correction 10);
  this page only says one box has one memory (N9).

---

## Proposals for the user (not written into the statements)

1. **Show a connection's number only where it matters.** The pictures show no numbers. Show them only on a point that
   has two or more connections, and put the order list in the point's right-click menu, so the chart stays clean.
2. **Name the loop-back on the chart.** The picture draws the way back from Wait as a long rectangle round other
   boxes. A distinct style (dashed, with a loop mark) and a red preview while dragging a connection that would make
   a loop with no Wait, with the reason on the cursor, would explain the refusal of N20 before it happens.
3. **Put Wait under Logic and Timing** (N41); the registry would take any other heading without a code change.
4. **A "Repeat from" shortcut on the Wait box.** Instead of drawing a connection back, the Wait box could offer **Go
   back to: <box>** for the common one-box loop. It would still be a connection in the file; only the drawing is
   easier. Not written in, because it adds a second way to draw one thing.
5. **Mode test negation.** The Condition's false point already means "not these modes", so "current mode is not ..."
   needs no new test. The chart could label the false point of a mode test "any other mode" to say so.
6. **Code names.** "Connection" is already a type name in the os_win pipe, the program bus and Screen Saver's helper
   (code map, nit 14): new types should carry a qualifier such as `BoxConnection`. A code point, not a spec one.

---

## Questions for the user

1. **What does the Wait box repeat, and what does it do with no loop?**
   The design gives Wait a wait time and a repeat setting (while held, a set number of rounds, until pressed again).
   The pictures draw a connection from Wait back to an earlier box (Map to Keyboard F5 → Wait 200 ms, while held →
   back to F5). The design doesn't say what the repeat setting does when no connection goes back, or whether Wait
   without a loop is allowed.
   - a) Recommended: the repeat setting applies only to a loop the person has drawn through the Wait box (round =
     once round the loop). With no loop, Wait is a plain delay for what follows it, and the repeat setting is greyed
     out. This follows Macro's idea of a delay, and the rule "a loop needs a Wait" still holds.
   - b) Wait always repeats whatever is before it, and a drawn loop is just the route it uses.
   - c) Wait is allowed only inside a loop (a Wait outside one is refused).

2. **What happens to the boxes after a deleted box, and to a box nothing reaches?**
   Today deleting an action deletes its children unless another input uses them (04 S71, 05 S47). With connections a
   deleted box may leave boxes behind it that nothing reaches. The logic checker's hint "a box nothing reaches"
   means such boxes can exist in the file.
   - a) Recommended: deleting a box deletes the box and its connections only; boxes it fed stay, shown with the
     "nothing reaches this box" hint, and Save keeps them. One Undo step undoes it. Nothing disappears unseen.
   - b) Deleting a box also deletes every box only it reached (today's behaviour), and a box nothing reaches is
     dropped at Save.
   - c) a) for the box, with a question box "Delete the boxes after it too?" each time.

3. **Does a box run twice when one press reaches it by two paths?**
   Decision A.2 says a box runs each time a connection brings it something. When a fork joins again (a Condition
   cannot do this, but a Chain or two plain connections can), a Map to vJoy button would be pressed twice and
   released twice by one press.
   - a) Recommended: it runs twice, once per arrival, in connection order, as A.2 reads (N11). The logic checker
     could hint it later.
   - b) A box runs at most once for one press; a second arrival is ignored.
   - c) Refuse a connection that would join two paths of one press in one box.

4. **Which values do the boxes with their own result pass on?**
   A.3 names only Response Curve and Axis Sensitivity as value changers. Merge Axis passes the merged value to its
   children, Split Axis and Hat Buttons pass their own results, and today's Condition passes the value on
   (05 S80a).
   - a) Recommended: each of those kinds declares what each of its points passes (in the registry), exactly as it
     does today, and only the two named kinds get a separate **out** point.
   - b) Give all value-changing kinds an out point and pass nothing along their other points.

5. **What does a deleted mode do to a mode test?**
   04 S46 deletes a mode's own bindings. A Condition in another mode may still list that mode in its test.
   - a) Recommended: the mode is taken out of the list; if the list is then empty, the test is unfinished (N35).
   - b) The test keeps the deleted name, shown red, and is false.
   - c) Refuse to delete a mode a mode test names, listing the Conditions.

6. **Which press counts as "pressed again", and how many are "rounds"?**
   A Macro's toggle stops when its own binding is pressed again, and its Count plays the steps that many times in
   all (06 S65). A Wait box can be reached by several controls (A.2).
   - a) Recommended: "pressed again" is a press of the control that started the loop; "N rounds" is N times in all,
     as Macro's Count (N26, N27).
   - b) "Pressed again" is a press by any control that reaches the Wait box.
   - c) The same as a), but "N rounds" is N more times after the first.

7. **How does a loop end from inside?**
   The design says a Condition in the loop can end it early. The Condition's false point with no connection ends
   that round's path. It doesn't say whether the next round then still starts.
   - a) Recommended: a path that ends without reaching the Wait box ends the loop (N29): the loop only goes on while
     each round gets back to the Wait box.
   - b) The loop goes on regardless, until its repeat setting ends it.

8. **Does a Wait loop go on while the profile is paused?**
   06 S36 lets macros and waiting timers already under way go on during a pause and drops new presses.
   - a) Recommended: the same for Wait (N31).
   - b) Pause stops Wait loops as well (and they don't restart on Resume).

9. **What happens to the Reference, Description and Dual Axis Deadzone kinds, and to Add Action's order?**
   Reference exists to share one action between inputs (05 S60). With one box and several connections in, a second
   connection does the same job. Description and Dual Axis Deadzone hold a list today and need point names.
   Options > Actions > Add Action Menu orders and hides the Add Action list (05 S6), which goes with the tree editor.
   - a) Recommended: Reference is removed as a kind (the converter turns it into a connection to the shared box;
     Merge Axis's reuse by default becomes the same); Description and Dual Axis Deadzone declare one point each from
     their lists; the Add Action Menu setting orders and hides the Action Library's **Plain actions** list and the
     Flow Editor's insert menu.
   - b) Keep Reference as a box that stands for another box.
   - c) Remove the Add Action Menu setting as well.

10. **What input type does a box have when a button and an axis both feed it?**
    05 S164 says an action works as the input type of its binding, and today a shared action keeps the first
    binding's type (the run factory's `bound` record). With one box and several connections in, two controls of
    different types could reach it.
    - a) Recommended: the box's type is set by the first connection into it, and a connection of another type is
      refused (N6), with the reason shown.
    - b) Allow it; the box treats each arrival as that connection's type.

11. **Which more facts should an action declare?**
    R6's list has no "keeps memory between presses" and no "is a timing box". The converter (a shared action with
    memory becomes one box per place) and the logic checker (a timing box fed by two controls) both need them, and
    today the converter would have to hold its own list of kinds, which breaks C.
    - a) Recommended: add both to the declaration, the guard test covers them, and the Flow Editor can mark a box
      that has memory.
    - b) Keep them out of the registry and give the converter and the checker their own lists.

---

## Tests the statements need

- N1-N3: a profile with connections round-trips through version 17 (boxes, connections, settings, places); a file
  with the old lists is not written.
- N4: a guard test that fails when program code outside the converter names an old list tag or calls an old list
  function; and each carrier (Search, Health, History compare, Device Pack, Library copy, control API calls, plugin
  Applier, Sensitivity window, Logical Device links, Auto Mapping) has one test on a profile with connections.
- N5: no second reader exists (covered by N4's guard).
- N6: a connection from a button path into a box that accepts only axes is refused with no change.
- N7: deleting a connection leaves both boxes in the profile.
- N8: a self-connection, a drawn loop, an inserted flow, an API call and an Applier edit that would make a loop with
  no Wait box are each refused with no change; the same with a Wait box is accepted.
- N9, N10: two buttons into one Smart Toggle flip one toggle (fails on today's per-place memory).
- N11: a fork that joins again runs the joined box twice, in connection order.
- N12: a release after a mode change reaches the same boxes; the box's memory survives the change.
- N13: two controls into one Tempo mix their presses in one memory; no refusal.
- N14: a Response Curve passes its changed value only along out connections; a sibling on another point gets the
  value as it arrived.
- N15-N17: order on one point follows the numbers; changing the order changes the run; deleting a connection closes
  the gap; one connection's stop doesn't stop the others.
- N18: Merge Axis, Split Axis, Hat Buttons and Condition pass what their declarations say.
- N19, N20: a loop through a Wait box is accepted and one without is refused, with the message.
- N21: a loaded file with a loop and no Wait box opens, Health names the boxes, the Run leaves out only those, and
  the rest runs (fails on today's whole-build failure at depth 64).
- N22: Logical Device's 8-send limit is unchanged (the existing tests stay).
- N23: a Wait time under 10 ms is refused; a Wait does not block another binding (fake clock).
- N24-N27: on the fake clock, While held stops on release, also after a mode change; a set number of rounds plays
  that many times in all; until pressed again stops on the second press.
- N28: Stop ends every loop at once; a mode change doesn't.
- N29: a Condition false with nothing on false ends the loop.
- N30: a press during a running loop: ignored (while held), stops it (until pressed again), queued (rounds).
- N31: a running loop goes on while paused; a press during the pause starts none.
- N32: the mode test is true for any listed mode; combined with another test by All and Any.
- N33: a binding inherited by Combat sees Combat as the current mode, not Default.
- N34: a release goes to the branch its press took after a mode change.
- N35: a rename follows into the test; a deleted mode is taken out; an empty test is unfinished, Save asks and the
  Run leaves the Condition out.
- N36-N40: the guard test, failing on each of the four mismatches and on each of the seven lists naming a kind or
  point the registry lacks.
- N41, N42: the Wait action and the mode test appear in the palette and the Condition's test list from their
  declarations only; Pause and Resume and Load Profile run while paused and Wait doesn't.
- N43: a form opened in the Flow Editor registers its actions under that window's name; the control-API part of
  `action_kinds.js` still works.
- N44: with a box's settings editor open, moving the box and then pressing OK is accepted.
