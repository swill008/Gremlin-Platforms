# BINDING-FLOW spec: questions and proposals for the user (2026-12-23)

From the ten spec drafts and the Opus check (`claude/drafts/2026-12-23-binding-flow/`, CHECK.md). The numbers stay the same in every message until all are answered.

**How to answer:** "all as recommended" takes a) for every question and the Yes column for the proposals; or name the numbers to change (for example "17 b, P24 yes").

## FINAL answers (user, 2026-12-23 15:58: "ok, I accept your recommendatins and all of your selections.")

- **Questions 1-84:** a) for every question, with these two settled after discussion: **8 a** (retire the Reference action; the converter turns each Reference into a connection to the shared box or a copied box); **51: the Before box opens only when the item needs a choice** (a vJoy device this PC lacks, a mode the profile lacks, an output already in use); otherwise the drop simply happens and one Undo takes it back (this is option b as written below; the user took the lead's revised recommendation).
- **Proposals taken (37):** P1, P3, P4, P5, P6, P8, P9, P12, P13, P17, P18, P20, P23, P25, P27, P29, P30, P31, P32, P34, P37, P38, P39, P40, P41, P42, P43, P47, P48, P50, P51, P52, P53, P55, P58, P59, P60.
- **Already covered by an answer or a statement (11):** P11, P15, P16, P19, P21, P45, P49, P61, P62, P63, P64.
- **Not taken (16):** P2, P7, P10, P14, P22, P24, P26, P28, P33, P35, P36, P44, P46, P54, P56, P57.
- Consequences to write into the spec: P6 changes 06 S36 (D-06-PAUSE-UPSTREAM): while paused, only the path to a box that keeps running runs. P41 overrides the "pick list stays" part of answer 10 a: Merge Axis and Dual Axis Deadzone lose their pick lists; sharing is a second connection. P24 is NOT taken, so decision J stands (no Library toolbar button).

## Earlier answers (superseded by FINAL above)

- User: "all of these seem ok, im not sure about p17, 8 and 51", and "this also means I accept what you chose already, these are in addition to".
- **Questions:** a) for every question except **8** and **51**, which are open (discussed 15:4x).
- **Proposals accepted (45):** P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15, P16, P18, P19, P20, P21, P22, P23, P24, P26, P27, P28, P29, P30, P38, P40, P41, P42, P43, P49, P51, P52, P53, P55, P57, P59, P60, P61, P62, P63, P64. The lead's 24 Yes plus P2, P4, P6-P16, P19-P22, P24, P26-P28, P40, P41.
- **Proposal open:** P17. **Not taken:** the rest (P17 aside), unless asked later.
- Accepted proposals that change an earlier decision: P6 changes 06 S36 (D-06-PAUSE-UPSTREAM); P24 changes decision J (a toolbar button for the Action Library).

## Questions 1-84 (a) is recommended in each)

Each question names the draft questions it replaces. Option a) is recommended.

**Dropped as already decided:** frame Q1 and 01-13 Q7 (the other Undo scopes: correction 9); frame Q4 (correction 10 says
the row covers all copies; only "how" is open, question 79); pages Q8 (01 S65 lists Tools › Mapping); editor Q6 and 01-13
Q9 (places are skipped by `profile.diff` and Library compare: design section 12's list of first slices names them, and
the frame's BF-G19 carries them; say if you want this asked again).

### The model and the engine

1. **Wait with no loop through it** (model Q1, 04-05 Q13).
   - a) A plain delay for what follows; the repeat setting is greyed. Wait is offered on buttons and keys. Keeps A.5's three repeat choices.
   - b) A fourth choice, **No repeat** (Macro's Single, 06 S65), as the default. Adds a choice A.5 doesn't have.
   - c) Wait is allowed only inside a loop.
2. **One press or release reaching a box twice** (a fork that joins again; a release to both modes' bindings) (model Q3, 06-08 Q4).
   - a) It runs once per arrival, as A.2 reads; the checker may hint it later.
   - b) At most once per event.
   - c) Refuse the connection.
3. **What boxes with their own result pass on** (Merge Axis, Split Axis, Hat Buttons, Condition) (model Q4).
   - a) Each kind declares what each point passes; only Response Curve and Axis Sensitivity get an out point.
   - b) Every value-changing kind gets an out point.
4. **A deleted mode named in a mode test** (model Q5).
   - a) It is taken out; an empty test is unfinished.
   - b) It is kept in red and is false.
   - c) The delete is refused.
5. **Which press is "pressed again", and how many "rounds" are** (model Q6).
   - a) The control that started the loop; N rounds in all (as Macro's Count).
   - b) Any control that reaches the Wait box.
   - c) N more rounds after the first.
6. **Ending a loop from inside** (model Q7).
   - a) A round that doesn't get back to the Wait box ends the loop.
   - b) The loop goes on until its repeat setting ends it.
7. **A Wait loop during Pause** (model Q8, 04-05 Q12).
   - a) It goes on as a running macro does, a release still ends a while-held loop, and new presses are dropped (06 S36).
   - b) Pause stops every loop.
8. **The Reference action** (model Q9, 04-05 Q6). Retiring it reverses part of the approved "pages" decision ("the 31 forms stay").
   - a) Retire it: sharing is a second connection, Duplicate copies the box, and the converter turns each Reference into a connection.
   - b) Keep it unchanged.
9. **Points that change in number** (Chain's steps, Hat Buttons' directions, and Description's and Dual Axis Deadzone's lists) (model Q9, 04-05 Q10).
   - a) Each kind declares its points from today's lists; the settings form sets the count (Steps: 3; 4-way / 8-way), and removing a point that has connections asks first (as 05 S49).
   - b) A "+" point on the chart.
10. **A new Merge Axis** (frame Q8, model Q9; 05 S57-S59, S120).
    - a) Each new Merge Axis is its own box; sharing is a connection the person draws; the pick list stays until you say otherwise.
    - b) Keep "Reuse by default" (one box fed by two controls).
11. **A box fed by different input types** (model Q10, 06-08 Q6).
    - a) A connection that brings a type the box doesn't accept, or a different type from the one it already gets, is refused, with the reason.
    - b) Each arrival runs as its own type.
12. **More facts in each kind's declaration** (model Q11, converter Q9, library Q4).
    - a) Add "keeps a memory", "is a timing box" and a one-line "what it does", all covered by the guard test.
    - b) The converter, the checker and the library keep their own lists.
13. **Does "current mode is Default" hold in a mode that inherits Default?** (06-08 Q1; model N33.)
    - a) Only the running mode counts; list several modes to cover a family.
    - b) The running mode and its parents count.
14. **Wait rounds and the Logical Device's 8 hops** (06-08 Q2).
    - a) Each round continues the starting event's chain (as a macro step, 06 S94a); a real loop between controls still stops after 8.
    - b) Count every round.
15. **The reason record in a long loop** (06-08 Q5).
    - a) One record per round, marked "round N".
    - b) One record per press, capped at 200 steps.
16. **An action kind this program doesn't know** (04-05 Q11).
    - a) It is kept as written, with its connections and place, and passes nothing on.
    - b) It and its connections are dropped, with a warning.
17. **Connection numbers on screen, and how the order is changed** (model N16 and P1, editor N14 and Q4, 04-05 C16 and P1, 06-08 N3).
    - a) A number shows only on a point with two or more connections; right-click a connection › **Move Earlier** / **Move Later**.
    - b) A number on every connection.
    - c) No numbers; the order is in the point's menu.

### Editing in the Flow Editor

18. **Deleting a box, and boxes nothing reaches** (model Q2, editor Q4, 04-05 Q1 and Q3, library Q2 (iii)).
    - a) Delete removes the box and its connections as one Undo step, with no question. The boxes after it stay, are saved, and show the "nothing reaches this box" hint; an inserted flow's unconnected open end is kept and saved the same way.
    - b) Today's rule: delete what only it reached, and drop unreached boxes at Save.
    - c) a), with "Delete the boxes after it too?" each time.
    - d) Reconnect what came in to what went out, when there is one of each.
19. **Moving boxes: Undo while running, the unsaved mark, recovery copies** (frame Q3, editor Q10, 04-05 Q4; the design makes a move one Undo step).
    - a) A move is one Undo step and marks the profile unsaved, as designed. While the profile is running, Undo works only when the newest step is a move. A move writes no recovery copy by itself.
    - b) As a), but Undo is greyed while running (04 S49 as written).
    - c) Moves are not Undo steps. This changes design C1.
20. **The one Undo list: size, clearing, and the pages' own steps** (editor Q5, 04-05 Q8 and Q9; existing 05 S127, 06 S83, 09 S131).
    - a) 50 steps. It clears when another profile opens, and steps for a deleted mode are dropped. The pages' group, order and name steps, and the OSC page's address and settings steps, join the same list in time order; 06 S83 and 09 S131 change with it.
    - b) The same, but 200 steps.
    - c) The pages' layout steps keep a list of their own.
21. **The settings dialog and moving its box** (correction 6; editor N18 against 04-05 C31).
    - a) Not modal on the Flow Editor: the chart can be moved around and boxes moved while it is open; Undo and Redo wait.
    - b) Modal (then correction 6 arises only from a move through the control API).
22. **What the person sees when a connection is refused** (editor Q1; the wording of model N20 and 01-13).
    - a) It isn't made, and the status bar says why in one line, for example "Not connected: that would make a loop without a Wait box." The same sentence is the API's reason.
    - b) A message box each time.
    - c) Nothing.
23. **After Tidy, are boxes placed or automatic?** (editor Q3)
    - a) Tidy saves the result as places.
    - b) Tidy clears the places.
24. **The inheritance override in the spec, and the parent's gate** (editor Q2).
    - a) Add a statement ("a mode's own bindings for a control replace its parent's"); while a child mode is current, the parent's gate says "active (inherited by <child>)".
    - b) The same statement; the parent's gate says "not active".
25. **The zoom range and where boxes become chips** (editor Q7).
    - a) 10-400%; chips below 60%.
    - b) The Mapping Editor's 50-600%; chips below 75%.
26. **Does pressing a control change the filter?** (editor Q8)
    - a) It finds the control; it switches the filter only with **View › Follow Presses** (off by default).
    - b) It always switches.
    - c) It never switches.
27. **Which events light the path** (editor Q9).
    - a) Every event; the status bar says Last press, Last release or Last move.
    - b) Presses and axis moves only.
28. **The last axis value after the rate limit** (editor Q11).
    - a) The final value is sent once the rate window ends.
    - b) Values at the sample times only.
29. **Where Treat as, the virtual button settings and the Note are edited** (04-05 Q2).
    - a) In the control box's own settings dialog.
    - b) In a strip above the canvas.
30. **How many Binding Flow Editor windows** (frame Q5; pages N13 and 01-13 N1 already say one).
    - a) One: opening it again raises it and shows the new control (as 07 S1).
    - b) Several.
31. **What the toolbar button opens, and what the editor remembers** (pages N13 and Q9, 01-13 C1, N10 and Q2).
    - a) It opens as it was left (everything the first time); the row ways in show that row's control. It remembers its panels, size and place.
    - b) The control selected on the page in front, else everything.
    - c) Always everything.

### The binding pages and the ways in

32. **A single click on a row** (pages Q1; 04-05 C25 assumes a).
    - a) It selects the row only. Settings that aren't actions stay in the row menu.
    - b) It opens the Flow Editor.
    - c) A small pane stays for the non-action settings.
33. **A control with several bindings** (pages Q3).
    - a) Stacked, up to three, then "+N more bindings".
    - b) Folded to one line.
34. **A very long path on a row** (pages Q4).
    - a) It folds after about six tags into "… +N", with the whole path on hover.
    - b) The row grows.
35. **Dropping a plain action with several points, or a flow with several open ends, on a row** (pages Q5; library N33).
    - a) The first open end is connected to the control and the rest stay open (library N33).
    - b) Ask which one in the Before box.
36. **Dropping on a control with no binding in the page's mode** (pages Q6).
    - a) A binding is made in that mode; one Undo takes back both.
    - b) Refused, with a note.
37. **Enter or Edit in Flow Editor with several rows selected** (pages Q7).
    - a) Opens at the first selected control.
    - b) Opens showing everything.
38. **Options › Actions › Add Action Menu** (model Q9, pages Q2, library Q5, 04-05 Q7; 01 S53, 05 S6, S8).
    - a) It stays, and orders and hides the Insert menu and the library's Plain actions.
    - b) It goes.
39. **The Health number** (01-13 Q3).
    - a) A loop without a Wait box counts in the red toolbar number.
    - b) It shows in Health only.
40. **`bindings.move` and the MCP `gremlin_bindings_move`** (frame BF-G12; 01-13 C8).
    - a) `bindings.move {id, to}` orders a control's bindings only; `parent` and `selector` go (`bad_args` names the known ones); the MCP tool and gremlin-ctl follow.
    - b) `selector` becomes a box's point name.
41. **Save Diagnostics and the Action Library** (01-13 Q6).
    - a) Not included.
    - b) Included as a part.
42. **One owner for "two controls setting one output"** (preview P1, N29, N32; 01 S161, S197).
    - a) Health's owner holds the rule (Used twice); the checker asks it and draws the amber mark; Health keeps its list.
    - b) Two rules: the hint and Health's.

### The Action Library and flows

43. **Where the starter flows come from** (library Q11).
    - a) The lead drafts each from existing actions, and you see a picture of each before it is built.
    - b) The builder decides.
44. **Stage 1 and the Action Library** (library Q1, 01-13 Q1; the design tags R7 and R16 as stage 1 and R17-R20 as stage 2).
    - a) Stage 1 ships the docked panel with Plain actions, Find and Fits. Tools › Mapping › Action Library and the drop on a row come with stage 2 (01 S66: no item with nothing behind it).
    - b) Stage 1 adds boxes from the Insert menu only, with no panel.
    - c) The whole library in stage 1.
45. **The Action Library's folder** (frame Q2, library Q6 and N16, 01-13 Q5 and C5).
    - a) A fixed folder "Action Library" beside the Device Library's, moving with it, with no setting; the window re-reads it when it gets focus.
    - b) A setting in the Library window.
    - c) A setting in Options › Folders.
46. **What a flow holds** (library Q2 (i), (ii)).
    - a) Connections leaving the selection aren't kept, and the Save box says so. Each outside connection in gives its own open end.
    - b) Refuse to save until the selection is closed; one open end per box.
47. **The library in History** (library Q3).
    - a) No History; Delete says "This can't be undone."
    - b) History entries, and Delete can be restored.
48. **How a panel row opens the Library** (library Q7).
    - a) Its (i) button opens it; a click only selects.
    - b) A click opens it.
49. **What Simple / Advanced means** (library Q8).
    - a) A filter tag only.
    - b) Simple hides notes for advanced readers.
    - c) A switch for the whole editor.
50. **Links in a flow** (library Q9).
    - a) A flow never carries a link; every insert arrives "Not linked".
    - b) Mine keeps its links.
51. **Does the Before box open on every insert?** (library Q10, 06-08 N26)
    - a) Yes, as R19 and picture 09 read ("Inserting only adds ..." each time).
    - b) Only when there is something to ask, so a plain drag is one gesture. This departs from R19's plain reading.
52. **The lane for an insert when everything is shown** (library Q12).
    - a) The current mode's lane.
    - b) Always Default.
    - c) Ask.
53. **Where a flow's missing mode is created** (06-08 Q10).
    - a) Under Default, and the box says so.
    - b) Ask for the parent.
54. **Restoring an input that shares a box** (06-08 Q8).
    - a) The shared box stays one box; the entry's settings go back into it, and the message names the other control.
    - b) The input gets its own copy.
55. **The `.gmap` number** (06-08 Q9).
    - a) Raise it to 3, so 2.0.7 refuses new-layout packs.
    - b) Keep 2.

### Preview and the logic checker

56. **How Preview starts** (preview Q1, 01-13 Q8).
    - a) **View › Preview** (checkable), and the word Preview at the menu bar's right can be clicked; enabled only while the profile is stopped.
    - b) A Preview button in the status bar.
    - c) The first click on a control box.
57. **Starting the profile while Preview is on** (frame Q6, preview Q10, 06-08 Q3 and N16).
    - a) Preview stops first (controls let go, loops end), then the Run starts.
    - b) The start is refused until Preview is stopped.
58. **A loaded loop without a Wait box in Preview** (frame Q7; preview N5 assumes a).
    - a) The Run's rule: those boxes are left out and listed as not in Preview.
    - b) Preview refuses to start.
59. **Preview's first mode** (preview Q2).
    - a) The profile's startup mode.
    - b) The mode of the selected lane.
    - c) The toolbar's mode.
60. **Where script bindings are listed** (preview Q3).
    - a) A Not in Preview line at the end of the would-send panel, with a count in the bar.
    - b) A Script chip on each box.
    - c) Both.
61. **An edit while Preview is on** (preview Q4).
    - a) Held controls are let go and memory is forgotten; the mode and the by-hand states stay.
    - b) Everything resets.
    - c) Memory stays where the box still exists.
62. **Smart Toggle in the "timing box fed by two controls" hint** (preview Q5).
    - a) No: the hint covers Tempo, Double Tap and a Macro that repeats while held.
    - b) Yes, with Chain and every box with a memory.
63. **Which outputs count for "two controls setting one output"** (preview Q6).
    - a) Last-write-wins outputs, as Health's Used twice.
    - b) Keys, mouse and OSC as well.
64. **The status bar with no hints** (preview Q7).
    - a) Shows nothing.
    - b) Shows "Hints: 0".
65. **Hints for the whole profile or only what is shown** (preview Q8).
    - a) The whole profile; going to a hidden one widens the filter.
    - b) Only what is shown.
66. **The would-send list after Stop Preview** (preview Q9).
    - a) Cleared.
    - b) Kept until the next Preview.
67. **Logical Device sends in Preview** (new, from 1.20).
    - a) A Map to Logical Device in Preview drives that control's own bindings inside Preview, as the Run does (8-hop limit included), and is listed.
    - b) It is only listed.
68. **Release all and Wait loops** (new, from 1.19).
    - a) Release all lets go of held controls, so only while-held loops end; the other loops go on until Stop Preview.
    - b) Release all ends every loop.

### The converter

69. **What Not Now does to the last profile** (converter Q1, 01-13 Q4 and N22).
    - a) The program starts with a new empty profile and no Forget It question; the old file stays the last profile.
    - b) It is treated as a failed load.
    - c) The program quits.
70. **The window when the program starts minimized or at Windows start-up** (converter Q3).
    - a) It waits; the tray tooltip says "Your files need updating.", and the window opens with the main window.
    - b) It always opens.
71. **An old-layout file opened from outside the data folder** (converter N24 and P3, 04-05 Q5, 01-13 N24).
    - a) The same steps in the same window, with that one file listed: the zip, conversion in place, the check (picture 12, "the same way").
    - b) Converted in memory on open, the file unchanged until Save; a Device Pack's file is never rewritten.
    - c) Refused until converted.
72. **Delete after a failed file** (converter Q5).
    - a) Offered for the files that converted; the failed file's original stays.
    - b) Not offered until every file has converted.
73. **The sentence for an old file opened without converting** (converter Q2, 01-13 N23, converter C1, 04-05 C5).
    - a) One sentence everywhere, "This file uses the old layout. Update it to open it.", with an **Update Files…** button.
    - b) Only the error, with no button.
74. **Files the program opens by itself** (auto-load, the Load Profile action, `--profile`, the control API) (converter N26, 01-13 N22).
    - a) The window never opens. The unreadable-file error names the old layout (04 S38's once rule), and with `--profile` the program then starts with a new empty profile.
    - b) The window opens.
75. **The text of Delete Old Files' second question** (converter Q4).
    - a) The proposed text: how many files, how big, which folder, and that the zip stays.
    - b) The same, plus "You can't undo this."
76. **Originals moved or copied into the Old layout folder** (converter Q6).
    - a) Moved, as picture 13 shows.
    - b) Copied.
77. **History's old entries in Before / After and Compare** (converter Q7 against 06-08 Q7 and N23).
    - a) Converted in memory by the same converter for showing and comparing; the entry on disk is unchanged. No second reader, and Restore already needs the converter.
    - b) Shown as saved; comparing old with new says "saved in different layouts".
    - c) A line "Saved before the Binding Flow Editor; Restore converts it." and no lines.
78. **A shared action with a memory that holds actions with a memory** (converter Q8).
    - a) Every action with a memory on each path is copied per place.
    - b) Only the top box is copied.
79. **OSC Feedback rows after a split** (converter Q10 and Q11; correction 10 decided what, not how).
    - a) The converter writes every copy's id into the row, and the window lists **OSC (1)** and zips its file.
    - b) The copies carry "split from <old id>", and the OSC file is changed without being listed.
80. **Where the converter's statements live** (01-13 Q10).
    - a) Page 16, as design section 6 says; 01 and 04 cross-refer.
    - b) Page 04.

### Words

81. **The word at the editor's menu-bar right** (editor N2 and P1, preview N3).
    - a) **Running** / **Stopped** (glossary row 9).
    - b) **Not running**, the mode-header word (row 265).
82. **The export button** (library N10 and P2, 01-13).
    - a) **Export Flow…** everywhere.
    - b) **Export…**
83. **The converter's show button** (converter P2).
    - a) **Show Zip File** (glossary).
    - b) **Show in Folder** (picture 13).
84. **The hover button on a row** (frame, J's notes, pages N5).
    - a) **Edit in Flow Editor**, the same as the menu.
    - b) **Edit in Flow**.

## Proposals P1-P64, reviewed (2026-12-23, 15:56)

Each row was read from its draft, the design and the spec it touches (four review agents, checked by the lead). "My pick" is the lead's; "(changed)" marks a pick that differs from the lead's first list. "Your pick": Yes = you named it; "Yes (took mine)" = you accepted the lead's first list; — = not picked.

- **We differ, you Yes and me No:** P2, P7, P10, P14, P22, P24, P26, P28, P57
- **We differ, me Yes and not picked by you:** P25, P31, P32, P34, P37, P39, P47, P48, P50, P58
- **My picks that changed from my first list:** P4, P6, P8, P9, P10, P12, P13, P17, P20, P25, P27, P31, P40, P41, P44, P54, P57

| P | What it is | What you would see | Touches | Cost | My pick | Your pick | My reason |
|---|---|---|---|---|---|---|---|
| P1 | Draw the way back from a Wait box in its own style (dashed with a loop mark), and while a person drags a connection that would make a loop with no Wait box, show it red with the reason before they let go. | A loop-back is no longer a long ordinary line round other boxes, so it reads as a loop. Dragging toward a box that would close a bad loop turns the line red and says why on the cursor, instead of the refusal only appearing after the drop. | Builds on model N19-N20 (loop refused as drawn) and question 22 a) (status-bar sentence); design R4 and decision A.4. No earlier decision changed. | small to medium: no new window or setting; the chart's drawing code and a call to the model's existing loop test while hovering; a couple of drawing/refusal tests. | Yes | Yes (took mine) | The picture draws the loop-back as an unmarked rectangle, so the one loop the program allows is hard to spot, and the refusal of N20 would otherwise surprise people after the drop. The check already exists in the model, so this only calls it earlier. |
| P2 | Add a shortcut on the Wait box, 'Go back to: <box>', so a one-box loop can be made from the Wait settings instead of drawing a connection back. | The Wait settings would list the boxes before it and pick one; the program then draws the loop-back connection for the person. The file would still hold an ordinary connection. | Decision A.4 (loops are connections through a Wait box) and R4; none reversed, but it adds a second way to make one thing. | medium: a new control in the Wait settings form that edits the wiring (so it needs its own Undo step, refusal rules and a list of eligible boxes), help text, more tests. | No | Yes | It gives two ways to make the same loop, and the settings form would then edit connections, which the design keeps in the chart. Drawing one connection back is a single drag, and P1 makes that drag clearer. |
| P3 | Label the false point of a mode test 'any other mode' on the chart. | A Condition that tests 'current mode is Combat' shows its false point as 'any other mode' instead of an unlabelled point. | Model N32 (mode test true for any listed mode, joined with other tests by All / Any); decision B. | small: a label rule in the chart plus one drawing test; no setting, no file change. | Yes | Yes (took mine) | It explains the false point of a mode test with no new rule. It should show only when the Condition holds nothing but the mode test; with other tests joined by All or Any, a false result may have another cause. |
| P4 | Put the Wait action under the Logic and Timing heading in the Add Action list and the palette. | Wait appears next to Tempo, Double Tap and Condition in the menus and the library palette, not under a new heading. | Model N41 (statement already says it); 05 S8 (headings Map to / Axis and Hat / Logic and Timing). Approving it settles N41. | small: one declared heading in the Wait kind's own file; the registry takes any heading. | Yes (changed) | Yes | Wait is a timing box and Tempo and Double Tap already sit under that heading, so no other heading fits better. Approving it also removes the 'proposal inside a statement' problem in N41. |
| P5 | Make Wait's three repeat choices use Macro's exact words, and list them once in the glossary. | Wait's settings and the chart captions would read Macro's Count, Toggle and Hold instead of 'a set number of rounds / until pressed again / while held'. The same rule would have one wording in both actions. | Model N24-N27 and design R4/A.5 (which use the plain-sentence words); picture 06's 'while held' caption; 06 S65 (Macro's Single, Count, Toggle, Hold); glossary. | small: words only in the Wait form, Help and tests, plus one glossary row; no behaviour change. | Yes | Yes (took mine) | Wait copies Macro's repeat rules (re-press, Stop, mode change), so two wordings for one rule would mean two sets of help and tests. The person should still choose which set wins, since the design and picture currently use the longer words. |
| P6 | While the profile is paused, run only the path that leads to the box that keeps running (Pause and Resume, Load Profile), not the whole binding. | A binding with Pause and Resume and also a Map to vJoy fed from the same control would no longer fire the vJoy part during a pause. Today the whole sequence runs. | Reverses 06 S36 / D-06-PAUSE-UPSTREAM (user 2026-12-15, 'a', copy upstream, 'that whole sequence runs'); model N31 and N42; editor N11 (boxes marked as running while paused). | medium: the engine's pause rule, a spec change to 06 S36, help text, and tests for the changed path; the marking in the chart already exists. | Yes (changed) | Yes | The chart marks which boxes keep running while paused, so letting unmarked boxes in the same graph also run would make the picture say one thing and the engine do another. It reverses a recent decision, so the person must approve it knowingly. |
| P7 | Draw the route of a Map to Logical Device as a dashed connection to that control's own binding, with the hop count shown on hover. | The chart would show where a press goes next when an output sends to a Logical Device control, and where the 8-hop guard would stop it, instead of ending at the output box. | 06 S77, S81, S94, S94a (route and 8-hop limit stay); design connections-are-saved rule; question 67 (Preview). | large: a drawn but uneditable link that can cross lanes and filtered controls, layout and culling changes, a second kind of line, and tests for filtered or hidden targets. | No | Yes | It is not a real connection, so it adds a line the person cannot edit, and the target control may be outside the lane or the filter on screen. The route is already stated in the output's settings, and the existing loop warning names a loop between controls. |
| P8 | Mark a box that ran more than once for one press with a small '×3' or 'round 3' on the lit box. | In the live layer a box reached twice in one press, or inside a Wait loop, shows how many times it ran. Picture 06 already shows 'round 3' on Wait. | Question 2 a) (a box runs once per arrival) and question 15 a) (one record per round marked 'round N'); design G (live layer from the reason record). | small: the record already lists a box once per run; the live layer counts them; one test on a fixture with a diamond. | Yes (changed) | Yes | Because a box that is reached twice really runs twice (question 2 a), a lit box with no count would make a double toggle or double press look like a bug. The Wait 'round N' part is already covered by question 15. |
| P9 | Add a fifth logic hint: two connections from one control (or one event) reach the same box. | The status bar's hint count and the box's amber mark would flag, for example, a Smart Toggle that one press reaches by two paths and so flips twice. | Design R22 (four hints); question 2 a) ('the checker may hint it later'); preview-hints statements N-hints; hints never block. | small: one more rule in the checker, one help line, one fixture test; no setting. | Yes (changed) | Yes | Question 2 a) means this case really double-runs, and nothing else warns the person; a hint costs one rule. It should be limited to boxes with memory or outputs, so a deliberate join does not nag. |
| P10 | Merge consecutive moves of the same boxes into one Undo step. | After dragging the same box several times in a row, one Ctrl+Z would go back to where the first drag began, instead of one drag at a time. | Editor N27 (one Undo step per drag) and question 19 a) (moves are Undo steps); question 20 a) (50 steps). | small to medium: a merge rule in the Undo list, plus tests for when merging stops (another action in between, other boxes, time). | No (changed) | Yes | N27 already makes each drag one step, and the design has no keyboard nudge, so the 'six nudges' case does not exist. Merging separate drags would make Ctrl+Z undo more than the person did, and the 50-step list is generous enough. |
| P11 | Show the Device Mapping Editor's whole set of Align and Distribute commands in the Arrange menu, not only the four in the picture. | Arrange offers all Align and Distribute commands the Device Mapping Editor has, not just Align Left, Align Top, Distribute Across and Distribute Down. | Editor N31 (already says 'as the Device Mapping Editor's do'); 07 S118, S134. | small: reuse of the same command list and one test. | Already in | Yes | N31 already says Align and Distribute are the Device Mapping Editor's, and names the four only as examples with 'and the rest'; the picture is the minimum, not a limit. |
| P12 | Name the menu rows for Edit, View, Insert and Help, each with its shortcut shown. | The six menus the design names get actual rows: Edit (Undo, Redo, Select All, Delete), View (zoom, Show Everything, Show Only the Picked Control, Reset Panels, Fit), Insert (Action…, Flow…), Help (Help for this window), with keys. | Editor N2 (names the menus, not the rows); 07 S133 (shortcuts); design D and C5. | small: the rows are listed once and reused from the Device Mapping Editor's menu code; one test that each row runs its declared action. | Yes (changed) | Yes | The build cannot be tested or compared to the pictures without knowing the rows, so someone has to list them; doing it in the spec avoids a builder guess. |
| P13 | Check the Claim gate on a path that ends at an Xbox pad with a picture before the build. | One extra picture shows a path to an Xbox 360 output with only the control's own Claim gate, before the window is built. | The Xbox-output-has-no-claims rule (user memory and 03/06 spec); editor N7-N8 (Claim gate text); design C5 (pictures are scope). | small: one picture and one review step; no code. | Yes (changed) | Yes | All approved pictures show vJoy only, and Xbox output has no claims, so what the gate says there is genuinely unsettled; a picture first is the project's rule for new screens. |
| P14 | Change the Mode gate's words from 'active / not active' to 'current / not current'. | A lane's gate would read 'current' or 'not current' instead of 'active' or 'not active'; 'inherited from <mode>' stays. | Design R8 and the approved pictures (which say active / not active); glossary row 261 (rejects 'Current mode:' and 'Active mode' as header labels); model N32 ('current mode is …'). | small: words in the gate, tests and Help. | No | Yes | The approved pictures and R8 use 'active / not active', and the glossary rejects 'current mode' as a label, so this swaps one disputed word for another. The misreading claimed for a non-current lane is not clear: 'not active' there reads correctly. |
| P15 | Keep the lit path's 2-second fade fixed, and add a View option only if someone asks. | Nothing visible: the fade stays 2 seconds with no setting. | Editor N39 (fade 2 seconds after the press); design R14. | small (none): it is the way the statement already reads. | Already in | Yes | N39 already states a fixed 2 seconds and the tests use it; the proposal only says not to add a setting, which is the default. |
| P16 | Do not put a hint-count badge on the toolbar button. | Nothing visible: hints count only in the editor's status bar. | Design R22 (count in the status bar); question 39 a) (the red Health toolbar number counts a loop without a Wait box). | small (none): it is the way the design already reads. | Already in | Yes | R22 puts the hint count only in the status bar, and the toolbar's red number already belongs to Health, so a second badge was never part of the design. |
| P17 | Give the docked Action Library panel's "Fits: Button 3 (a button)" line a one-click way to switch the Fits filter off, so a flow made for an axis can still be found while a button is selected. | In the panel, the Fits line becomes clickable (for example "Fits: Button 3 (a button) x" or a toggle) and switches to "Fits: any control" so every item shows; clicking again goes back to following the selected control. Today the panel has no way to do this short of unselecting the control or opening the Library window. | Library draft N5 and N6 (the panel's Fits follows the picked control and 'filters nothing' only when several or no controls are shown); picture 03 and 09 (the Fits line); API ids actionLibrary.filter and flowEditor.library.filter already carry a fits argument. Depends on question 44 a) (the panel's Fits is stage 1 or 2). Reverses nothing. | small: one control on a line the panel already draws, no new window or setting; the filter argument already exists in the declared API; one test that the switch widens the list and a re-pick narrows it again. | Yes (changed) | open | The window has a Fits drop-down but the panel has only a fixed line, so inside the editor there is a dead end where the list hides items without a way to see them. You were unsure of this one; the cost is a single click target and it only matters when someone goes looking for an item that is hidden. |
| P18 | Help and the glossary list the window's names once (Binding Flow Editor, Flow Editor, Edit in Flow Editor) and no on-screen text or Help line ever says "Flow window". | Nothing new on screen; the three names stay as the design has them (window title, toolbar caption, row-menu item) and the word "Flow window" that crept into the draft notes never reaches a message, Help topic or tooltip. The glossary gets one row listing the three names and the forbidden variant. | Design decision K (the words); glossary rows added by changes-01-13 section 3; UI text follows glossary (approved 2026-10-02). None changed. | small: one glossary row, one Help sentence, and the existing wording-guard test covers the forbidden variant. | Yes | Yes (took mine) | A fourth variant in a message would read as a different window to the user, and the glossary rule already requires one name per thing. It costs one row. |
| P19 | Tidy Everything (and Tidy Selection) is one Undo step, however many boxes move. | Nothing further: the editor draft's N30 already says each Tidy is one Undo step named "Tidy Everything", and it works while the profile is running. One Ctrl+Z puts every box back. | 16-editor N30 and N31 (one Undo step per Tidy, Align and Distribute); design R9 and R13; question 19 a) (a move is one Undo step). None changed. | small, and already counted: it is part of the Tidy statement and its test. | Already in | Yes | Editor statement N30 already says it, so there is nothing left to approve or decide; the proposal only repeats it. |
| P20 | A new "current mode is ..." test on a Condition box starts with the mode shown in the editor's status bar already chosen, not an empty list. | When someone adds a mode test to a Condition, it already reads "current mode is Default" (or whichever mode the status bar shows) and works at once; they change or add modes from there. Without this the new test would be an empty list. | 05 S45 (an empty mode list is an unfinished condition), 04 S11-S12 (unfinished actions at Save and the question asked), 05 S116 (new checks start on Pressed: the same idea); design R5; question 13 a) (only the running mode counts). None changed. | small: one default value when the test is created and one test that a fresh test has the status-bar mode and is not unfinished. | Yes (changed) | Yes | Without a starting value every new mode test begins as an unfinished condition, which raises the Save question for a test the person had no way to finish yet. The mode on the bar is the least surprising start and matches how new checks already start on Pressed. |
| P21 | The small chart that appears when hovering a binding row says how many bindings the control has and which of them are inherited from a parent mode. | Little beyond what is already drawn: picture 01 shows "Button 3 - Mode Default - 1 binding" on the hover, the hover chart carries the Mode gate that reads "inherited from <mode>" (pages N5, editor N8), and question 33 a) puts "+N more bindings" on the row. The only thing not covered is a list of the control's other bindings in other modes. | 16-pages N3 and N5; 16-editor N8 and N10 (the Mode gate says active / not active / inherited from); question 33 a); picture 01. None changed. | small if only the count line is kept; medium if the hover must also list other modes' bindings (more data from the binding summary and a taller picture). | Already in | Yes | The count is in the approved picture, the inherited case is the Mode gate on the chart, and "+N more bindings" (question 33) covers extra bindings on the row. A separate list of other modes would duplicate the editor, which the same hover already opens. |
| P22 | Clicking the row's small path of tags (not just double-click, Enter or the hover button) opens the Binding Flow Editor. | A single click on the path part of a row would open the editor, while a click on the rest of the row only selects it. | Question 32 a) (a single click on a row only selects it; settings that are not actions stay in the row menu); pages N17 (double-click and Enter are the way); design J (the ways in). It would make a single click open a window, against question 32 a). | small to build, but it needs a second click rule on the row (path versus the rest of the row), a new declared start of the same action and tests for drag, rename and selection near the path. | No | Yes | You chose in question 32 that one click only selects. A part of the row where one click opens a window brings back the surprise that choice removed, and the hover button, double-click, Enter and the row menu already cover the way in. |
| P23 | Give the toolbar's Flow Editor button the tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work" and the Bootstrap Icons glyph diagram-3 (or share), checked in the shipped font at build. | Hovering the new toolbar button shows that sentence; the icon is a three-node picture from the same icon font as the other buttons (the picture shows a three-node icon). If diagram-3 is missing from the font, share is used. | 01 S58 (every toolbar button has a tooltip; icons come from gfx/bootstrap-icons.otf); design decision J and picture 02 note 1; 01 toolbar change C1. None changed. | small: a tooltip string, one glyph code checked against the font at build, and the existing toolbar test. | Yes | Yes (took mine) | Every other toolbar button has a tooltip, and the new button needs a real icon code before it can be built. This only picks them. |
| P24 | Add a toolbar button for the Action Library, in addition to the Flow Editor button. | A second new button on the main toolbar that opens the Action Library window, for people who want to browse examples without knowing the Tools menu. | Reverses design decision J (toolbar Flow Editor only, no Library button; Library from Tools > Mapping, the panel's Open Library and the (i) button); changes 01 S58; 01 S66 (no item with nothing behind it, so it could not show before stage 2); the toolbar width rule in Main.qml lines 87-105. | medium: a button that must hide until stage 2, one more caption to lose when the window is narrow, a smallest-window width check, a tooltip and icon, a declared action, and a test for each. | No | Yes | The Library is reached from the editor's panel and from Tools > Mapping, and the toolbar already costs width for ten buttons plus the new Flow Editor one; a stage 2 button would also be an item with nothing behind it until then. (You already accepted this one; my pick is No because it reverses J for a small convenience, so you may want to look at it again.) |
| P25 | Show a small "Treat as" label on the control's box (for example "axis as button") when the control is not used as what it is, and open its settings by double-click. | A control box whose Treat as is not the default carries a small label, so a person reading the chart can see that an axis is acting as a button. Without it the setting is visible only by opening the control box's settings dialog (question 29 a). | Question 29 a) (Treat as, the virtual button settings and the Note are edited in the control box's own settings dialog); 04 S69-S70 (Treat as, asked before changing on a binding that has connections); the Fits and Insert rules that depend on the behaviour (05 S4, S5). Picture 03 would show an extra label on some control boxes. None reversed. | small: a label drawn only when the value is not the default, read from the same binding start data; one picture check and one test. | Yes (changed) | — | Treat as decides which actions the control accepts and which items Fits shows, and the tree editor's header used to show it. With that header gone, the chart would hide the one setting that explains why a button-only box can sit on an axis. |
| P26 | Rename the row menu's "Delete actions..." to "Clear binding...". | The menu item that removes everything from a control's binding in the current mode would read "Clear binding..." instead of "Delete actions..."; the question it asks and the Undo step are as before. | 05 S126 and 05 S48 (the shared question); pages N16 (Delete actions... stays); 09 S135 (OSC menu); glossary row for the menu item and its Help text; tests that pin the old words. | small to medium: a words change, but the glossary, Help, the control API reason text, the four pages' menus and several tests that pin the current words all move together. | No | Yes | The word action stays the program's word for what a box is (Action Library, Plain actions, Insert), and the Mode and Claim gates are drawn, not saved, so what the item deletes is still the binding's actions. The rename would touch glossary, Help and pinned tests without changing what the item does. |
| P27 | Add an "Insert" submenu to the binding row's right-click menu (the same list as the editor's Insert menu) so one box can be added to a binding without opening the Flow Editor. | Right-click a row, choose Insert, and pick Map to vJoy (or any action that fits the control); the box is added to the control's binding in the page's mode, as one Undo step, and the row's small path updates. Today the row menu's Add Action does this, and the approved row menu replaces it with Edit in Flow Editor, which opens a window. | Design decision J (the row menu's Edit in Flow Editor replaces Add Action); 05 S4, S5, S6, S8 (what is offered and the quick adds; question 38 a keeps Add Action Menu ordering the Insert menu); 04 S49 (greyed while running); pages N16. Part reverses the 'Add Action is gone from the row menu' reading of J. It needs a rule for where the new box connects (the draft suggests the first open end). | medium: a submenu built from the existing Insert list, a rule for where the box connects, the same Fits and edit-lock checks, a declared action per page and tests on four pages; no new window. | Yes (changed) | Yes | The quickest everyday job, binding a button to a vJoy output, would otherwise need a window to open first, where today it is two clicks. The list and the order already exist, so this reuses them. (You already accepted this one.) |
| P28 | The row's small path lights up on the main binding pages while the profile is running, showing the path of the control that was pressed, as the Flow Editor does. | With the profile running and the main window showing a binding page, the tags of a row's small path would light for the last press, as the editor's chart does. | Design R14 and decision G (the live layer exists only while the editor is open, from the one reason record); 05 S131 (rows already tint a held input); correction 4 and 5 of design section 12 (one observer registry, axis rate limit); the memory-minimized goal (the main window shows no live observer today). | medium to large: a second permanent run observer for the main window (the editor's costs nothing when closed), a per-row light and fade, axis rate limiting for rows, and tests; it also adds work on the input thread whenever the page is open. | No | Yes | The rows already tint a held input, and the full path is one click away in the editor, which is the only place that asks for the reason record. A permanent observer for the main window would add per-press cost on every run for a decoration. |
| P29 | Ctrl+E as the shortcut for Edit in Flow Editor on the selected binding row. | Select a row and press Ctrl+E to open the Binding Flow Editor on that control, the same as Enter or the row menu. It is shown beside the menu item. | 01 S67 (the shortcut list: Ctrl+N, O, S, Shift+S, K, Shift+F, F1; this adds Ctrl+E); 01 S66 and S133-style rule that a command's shortcut shows beside it. Ctrl+E is already Edit Mapping inside the Device Mapping Editor window only (07 S135), so it does not clash in the main window. | small: one shortcut on the existing declared action, shown in the menu, plus one test and the line in S67 and Help. | Yes | Yes (took mine) | Enter and double-click are the only other ways to open it from the keyboard, and Ctrl+E means 'edit' in the Device Mapping Editor already, so the same chord stays consistent. It adds no new screen. |
| P30 | Health's Open button on a line about a loop without a Wait box opens the Binding Flow Editor on that control instead of the binding page. | In Health, a finding that says a loop has no Wait box has an Open that shows the editor with the loop drawn, where it can be fixed. Other Health lines keep opening the binding page. | 01 S197 and S208 (Health's checks and Open); question 39 a) (a loop without a Wait box counts in the red toolbar number); design R4 (a file with such a loop loads, Health names it, the Run leaves those boxes out); design J (the editor is the place to edit). | small: one routing case in Health's Open, using the editor's existing open-at-control action, plus one test. | Yes | Yes (took mine) | The binding pages' rows cannot draw a loop without a Wait box, so a page would show nothing to fix. Health's rule that Open goes to where the thing is shown points here. |
| P31 | Add extra Command Palette search words (flow, connection, library) to the Binding Flow Editor and Action Library commands. | Typing "connection" in Ctrl+K finds the Binding Flow Editor, and "flow" or "library" finds both commands, even though the names already hold most of those words. Without it the palette searches the command names only. | 01 S68 (the palette lists commands searched by words); 01 S65 (one command list; the command list already has a keywords field, as Options pages do since 2026-11-24); glossary N4 draft. None changed. | small: one keywords string on each of two commands and one palette search test. | Yes (changed) | — | The command list already supports keywords and the palette already finds Options by their words, so a person who types the idea (connection, boxes) rather than the name still lands on the editor. It adds one line each. |
| P32 | The new Tools > Mapping items (Binding Flow Editor, Action Library) have no "..." after their names. | The two menu entries read exactly as picture 02 draws them, matching Device Mapping Editor and Auto Mapping Tool beside them. Search... and Health... keep their dots; the older items are not touched. | 01 S65 (the Tools menu list; change C2 already writes the two names without dots); picture 02. None changed. | small: the words are already in the picture and the draft; the menu test just pins them. | Yes | — | The two items open a window at once with nothing to fill in first, like the Device Mapping Editor right next to them, and the approved picture shows them without dots. Tidying the older Search... and Health... is a separate job. |
| P33 | The row menu item would name the control, for example "Edit Button 3 in Flow Editor", instead of the plain "Edit in Flow Editor". | The row's right-click menu would read "Edit Button 3 in Flow Editor" with the row's own name in it. Otherwise it behaves the same. | Words in 05 S126 and the 'Edit in Flow Editor' name set in design decision K and P18. The drafter advises against it because Rename and History on the same menu don't name the row. | small: one menu string built from the row name; a longer menu width and one more glossary line. | No | — | You already clicked on that row, so the name adds nothing, and it would make this the one item on the menu that names the row. A fixed name also keeps the one-name-per-thing rule of P18. |
| P34 | Drop or replace the built-in Library flow "Axis with a precision button", because the Sensitivity window already makes the same thing. | The Action Library would not list a flow that rebuilds the Sensitivity window's Precision button in boxes. Either the flow is gone or it is swapped for a different Advanced axis flow. | 05 S155-S168 (Precision button, Normal and Precision curves); design E.2 (built-in flows). No earlier user decision names this flow. | small: one fewer built-in flow to write and test (or one different one). | Yes | — | Two places that build the same thing leave people asking which one to edit. The flow can come back later if it does something the Sensitivity window can't, such as changing a second box as well. |
| P35 | A flow would show a "Made by" line, as a Device Library configuration does, so an imported flow says who wrote it. | Each flow in the Action Library would carry a name of its maker and the date it came in, shown as a line under the flow's name. Imported flows would no longer be an anonymous pile. | 10 S73 (Made by on configurations); design E.2 and R18 (flow Export and Import). It adds a field to the flow file. | small to medium: one more field in the flow file and its Export and Import, one line in the window, tests for the field; it makes the file format a little larger. | No | — | Flows travel as files between a few people, and the name and description already say what a flow is. A field in the file format is better added once a real need shows up. |
| P36 | Rename the Library's top group from "Plain actions" to "Single actions". | The group heading in the Library window and in the editor's Insert menu would read "Single actions" instead of "Plain actions". | Words in design decision K and the glossary; the approved picture shows "Plain actions". Macro already uses "Single" for a repeat choice (06 S65), which would collide. | small: a word in the glossary, the pictures and the window. | No | — | "Single" is already the name of a Macro repeat choice, so it would be a second meaning for the same word. "Plain actions" matches the approved pictures. |
| P37 | Find in the Action Library would search the four description texts as well as the names, so typing "repeat" finds "Hold to repeat a key". | A search matches words in What it does and Where to use it, not only the flow's name. A person who does not know a flow's exact name can still find it. | Library statement N2 ("Find"); your rule that search means typing with instant results (memory: search-means-typing). No spec decision forbids it. | small: add the text fields to the search index; one test that a word from the text finds the flow. | Yes | — | Flow names are short and people think in what they want done, so names alone miss most searches. It costs almost nothing. |
| P38 | Double-clicking a row in the Library window inserts that flow or action into the editor, opening the editor if it is closed. | Double-click on a Library row does the same as dragging it onto the canvas or pressing Insert; the editor is opened or raised if it was closed. | Accepted by you on 2026-12-23. Follows the double-click rule of 10 S40 and the Library's insert flow in E.2. Library N31. | small: one gesture on the list that calls the existing insert. | Yes | Yes (took mine) | You accepted P38; the answers list shows it is in the approved set. |
| P39 | The Library window would remember Show and Level between openings, but not Fits. | Reopening the Library window shows the Show and Level you left. Fits always starts from the control you have picked. | 01-13 N11 (written as optional: remembers Show, Level and Fits and the last group); 01 S171 (Search remembers its filters). | small: two stored program settings and their reset. | Yes | — | Fits follows the picked control, so remembering it would show stale results for a different control. Show and Level are your own choices and should stick. Without this answer N11 stays open between three options. |
| P40 | Add two control API calls, bindings.connect and bindings.disconnect, so agents and the program plugin Applier can wire boxes the way the editor does. | Nothing visible in the windows. Agents and plugins can draw and remove a connection by call, so they can build a branching binding without clicking. | Accepted by you on 2026-12-23. 15 S9 (plugins get the same power as the editor); the control API list in 13; the shared builder with the plugin Applier. | medium to large: two API calls on the journal with Undo steps, error cases, shared builder, tests, Help text. | Yes (changed) | Yes | 15 S9 gives plugins the same power as the editor; with connections, a plugin or an agent cannot build a branching binding without these two calls. |
| P41 | Remove the Merge Axis and Dual Axis Deadzone pick lists (the "+", the list and Use This Axis); sharing becomes a second drawn connection. | The form for those two boxes would only keep First axis and Second axis. To share one box between two axes you draw a second connection into it. | Accepted by you on 2026-12-23. Reverses part of question 10 a), which says the pick list stays until you say otherwise. Touches 05 S57-S59, S120 and decision A.2 (one box, many connections in). | medium: removes a form feature in 05, updates the converter's one-box-per-place rule, and changes the tests that pin the list. | Yes (changed) | Yes | It follows from drawing sharing as a second connection; it overrides the "pick list stays" part of answer 10 a, which the spec must say in one line. |
| P42 | A hint's menu would have "Ignore this hint", kept on the box, and View › Show ignored hints would bring them back. | A hint you meant to leave (a Condition with nothing on false, for example) stops counting in "Hints: n" and stays quiet until you show ignored hints. | Accepted by you on 2026-12-23. Adds a saved field on the box in the profile (not in History); design helper row (logic checker, hints only). | medium: a saved field, a menu item, a View item, and tests for save and reload. | Yes | Yes (took mine) | You accepted P42; it keeps the status bar count honest. |
| P43 | A box nothing reaches is marked only after it has stayed unreached for a moment after the last edit, not while you are still wiring it. | A box just pulled out of the Library does not flash an amber warning while you connect it. The mark appears after a short pause or when you leave it. | Accepted by you on 2026-12-23. R22 (logic checker hint 4); the delay time is a build detail. | small: a short timer in the hint display; one test with a fake clock. | Yes | Yes (took mine) | You accepted P43; it removes flicker during normal wiring. |
| P44 | The Preview would-send list becomes a table with columns Time, Output and From that can be sorted, filtered and copied. | The list of what Preview would send looks like Search's results: columns, click to sort, copy as text, instead of plain lines. | R21 (a would-send list); 01 S161 and S167 (Search results). No earlier decision. | medium: a table view with sorting and copy, new tests, a bigger panel. | No (changed) | — | The list is a short log of what just happened, and plain lines in time order already answer the question. A sortable table is a bigger piece of work than the check it supports. |
| P45 | The word "Preview" at the menu bar's right is a click target that starts Preview. | Clicking Preview at the right of the menu bar starts it (when the profile is stopped), in addition to View › Preview. | Question 56 a) already says the word Preview at the menu bar's right can be clicked, enabled only while the profile is stopped. Design decision H. | small: one clickable item calling the same declared action. | Already in | — | Your a) answer to question 56 includes exactly this, so it is covered. |
| P46 | Show the word "Preview" fewer times if three feels like too many (bar, menu bar, status bar). | After build, the menu bar's Preview might be dropped, leaving two places. Nothing changes now. | Preview statement N3 and question 56 a), which keeps the menu bar word clickable. | small: remove one element if it turns out crowded. | No | — | It is only a maybe-later cleanup, and question 56 a) asks for the menu bar word as the start place. Judge it against the picture compare when built. |
| P47 | A double-click on a control in the Setup tree presses that control in Preview, as well as selecting it and filtering the chart to it. | When the editor's filter hides a control, you can still press it in Preview by double-clicking it in the Setup tree instead of clearing the filter first. | R21 (press by hand), design H; the Setup tree's double-click meaning today (select and filter). No earlier decision. | small: one more gesture on the tree calling the existing press action, plus a test. | Yes | — | Without it, a control that the filter hides can't be pressed at all, which leaves a hole in Preview. It reuses the press action that already exists. |
| P48 | Hovering "Hints: n" in the status bar shows "Next hint", as the click goes through the hints one by one. | A tooltip on "Hints: 4" says what a click does. Nothing else changes, since the design already says clicking goes through them. | Design helper row and R22 (a count in the status bar); the click behaviour is already in the design. | small: one tooltip text and a glossary line. | Yes | — | A one-word tooltip on "Hints: n" that says what the click does; no decision, so it costs nothing. |
| P49 | The update window's main sentence at the top says the old-layout files cannot be opened until they are converted. | A person with many profiles reads, in the first sentence, that none of them opens until converted, instead of finding it in a small line under the buttons. | Converter draft N2 already says two sentences at the top: bindings are saved as connections, these files use the old layout and must be converted before they can be opened, nothing changes until Save Zip and Convert. Picture 12 has the same fact in a small line. Design decision L. | small: words only, no new window, setting or test beyond the text check. | Already in | Yes (took mine) | The converter draft's N2 already puts that sentence at the top, so this only needs the picture compare to confirm the wording matches picture 12. |
| P50 | Add glossary rows for the converter's words: Old layout, Update your files, the Old layout (before Binding Flow) folder, Save Zip and Convert, Delete Old Files…, Keep Them. | Nothing on screen. The glossary names these words once, so Help and later pictures use them and do not invent 'migrate' or 'upgrade'. | claude/glossary.md; the rule that on-screen words come from the glossary (approved 2026-10-02). Converter N1-N22 use these words. | small: a few glossary rows, and the 01-13 draft has already written them. | Yes | — | The spec statements already use these words, and the rule is that on-screen words come from the glossary, so the rows should exist before the build or the words will drift. |
| P51 | Before converting any file, read the zip of the originals back and check that every file is in it with the right size. | If the zip is damaged or the drive is failing, the window says so and converts nothing. Normally it adds a few seconds before the progress starts. | Converter N7-N10 (zip, then convert), N19-N22 (Delete Old Files afterwards makes the zip the only copy); design section 7 (a failure never leaves a half state). | small: one read-back pass and one failure message, plus one test with a truncated zip. | Yes | Yes (took mine) | Delete Old Files is offered afterwards, and then the zip is the only copy, so a zip that was never proven readable is the one real way to lose a profile. |
| P52 | Do not allow the zip to be saved inside the Old layout (before Binding Flow) folder. | If the user picks a zip place inside that folder, the Save Zip and Convert button stays grey with a short line saying why. A zip anywhere else, including elsewhere in the data folder, is fine. | Converter N6, N7 (the path box and its reason line), N20 (Delete Old Files removes that whole folder). | small: one path check and one reason line. | Yes | Yes (took mine) | Delete Old Files removes that whole folder, so a zip saved inside it would be deleted along with the files it was meant to protect. |
| P53 | Delete Old Files… sends the Old layout folder to the Recycle Bin instead of removing it for good. | After Delete, the user can still get the folder back from the Recycle Bin. The disk space is only freed when the Recycle Bin is emptied. Picture 13 says only that it removes the folder. | Changes converter N20 (remove the folder). Matches the Log Files window (01 S250: cleared files go to the Recycle Bin, nothing is deleted outright). Picture 13's wording stays valid. | small: the program already has a move-to-Recycle-Bin call (app_shim::file_move_to_trash) used by Log Files; one test. | Yes | Yes (took mine) | The program already treats clean-ups this way in the Log Files window, so doing the same here is consistent and costs almost nothing. The question text must say the folder goes to the Recycle Bin. |
| P54 | Add a per-file 'what changed' list to the conversion report, for example 'Button 3: Tempo with 2 branches became 5 boxes and 6 connections'. | The report would list changes per file. As designed it shows only a check mark with 'same controls, actions and outputs', plus an amber line when a shared action with memory was split into copies. | Converter N16, N18 (the report lines), picture 13. The amber split line (N18, N32) already covers the one case where something was done by hand. | medium: the converter must record every structural change it makes, the window needs a longer list, and each line needs a test. | No (changed) | — | The read-back check already proves the controls, actions and outputs are the same, and the only case that differs (split copies) is already reported in amber; a full change list is a bigger build for a doubt that has no evidence yet. |
| P55 | Add a guard test that fails when a ONE-TIME (OT-n) comment in the code has no entry in claude/todo.md, like test_temporary_code.py does for TMP comments. | Nothing on screen. A converter piece without its tracker entry fails the tests, so the one-time code can be found and removed later. | CLAUDE.md one-time code rule (user 2026-10-11); the user's rule that one-time code is removed only when told (2026-11-20); proposed entry OT-8 in the converter draft section F. | small: one test file modelled on test_temporary_code.py. | Yes | Yes (took mine) | The converter spreads about ten hook comments across the code, and today nothing checks the pair that CLAUDE.md demands, so without the guard the removal list will quietly go stale. |
| P56 | Add a Quit choice next to Not Now in the update window. | At the first start the window would offer Quit as a third choice, for a person who does not want to convert and does not want to run the program on an empty profile. | Design section 7 (two buttons: Not Now and Save Zip and Convert); converter question 1 (answered a: Not Now starts with a new empty profile and shows the 'Update it to open it' line). | small: one button and one test, but it is a new choice the design and pictures 12 and 13 do not show. | No | — | Not Now already leaves the program usable and nothing is lost, and the window can be closed like any other, so nobody is stuck; the approved picture shows two buttons. |
| P57 | Write one History entry 'Converted to the Binding Flow layout' when a profile is converted. | History would show a line saying when a profile changed layout, which explains why older entries read differently. | Reverses converter N14 and 06-08 N21 (converting adds no History entry; opening a converted profile does not mark it changed). Touches 08 S1-S6 (what History keeps) and the user's rule that History records configuration changes only (2026-11-20). | medium: a new History entry kind, text, a restore rule, tests, and a decision on whether the converted file is a change at all. | No (changed) | Yes (took mine) | Conversion changes the layout of the file, not what the user configured, and the design plus two draft statements say it adds no entry; the explanation for older entries is better served by the converter report and the zip. |
| P58 | Check once that the Undo bar's wording for an insert ('Undo Insert flow "Toggle by mode"') reads correctly. | Nothing new is built. The lead looks at that one bar text during the picture compare. | 06-08 N32 (an insert is not a History entry; the Undo bar names it). 08 section on History tags. | small: one line in the picture-compare checklist. | Yes | — | It is a one-line check with no build cost, and a wrong word on an Undo bar is the kind of detail that only shows up if somebody is told to look. |
| P59 | Renumber the two later S164 statements on page 05 so each statement number is used once. | Nothing on screen. Page 05 currently has three statements numbered S164 (Condition input type, Response Curve Deadzone rows, action editor pane title); the second and third get new numbers and their cross-references follow. | 05-actions-editors.md S164 (three uses, lines 487, 488 and 655); references to S164 in other pages (01 S164 and D-05-S164 are separate). | small: map edit and a search for references; the pane-title statement is rewritten by the change anyway. | Yes | Yes (took mine) | Three statements with one number make 'Spec: 05 S164' lines ambiguous, and the pane-title one changes in this work anyway, so fixing the numbers costs almost nothing. |
| P60 | The program-map README gets page 16's row and the new counts when the spec is merged. | Nothing on screen. The README lists the new page and its statement counts. | Change-control rule 6 in CLAUDE.md (keep the whole map current); test_program_map_covers_files.py. | small: one README row and updated counts in the merge commit. | Yes | Yes (took mine) | The project rule says every batch updates the README counts, and the map guard test fails if the page is left off. |
| P61 | New code types that mean a connection carry a qualifier in their name, such as BoxConnection, because 'Connection' is already a type name elsewhere. | Nothing on screen. 'Connection' stays the word on screen, in Help and in the spec; only the code type names carry a qualifier. | Frame gap BF-G13; code map nit 14 (os_win pipe.rs, program_bus.rs and disabler.rs already have types called Connection). The glossary row 'connection' (CHECK 5.8) is to say 'in code with a qualifier'. | small: a naming rule in the build brief and a spec note, no behaviour. | Already in | Yes (took mine) | The frame already lists this as BF-G13, so the build will follow it; the proposal only needs the glossary row corrected as CHECK 5.8 says. |
| P62 | The Binding Flow Editor's window title follows S57 ('Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>'), checked against the pictures. | The title bar starts with the program name and version and uses a plain ' - ' between parts, like every other window, instead of the long dash the notes used. | 01 S57 (window title form); decision-wise the notes' title form is replaced by S57's form. The pictures do not show the editor's title bar. | small: one text, one test. | Already in | Yes (took mine) | CHECK 3.30 settled it as S57's form and the draft statement N13 already uses it, so nothing remains but a look at the built window. |
| P63 | Moving a box makes no recovery copy by itself; the move is saved with the next ordinary save. | Dragging a box around for a minute no longer writes dozens of recovery copies. The profile is still marked unsaved and the move is one Undo step. | Question 19 (answered a: a move is one Undo step, marks the profile unsaved, writes no recovery copy by itself); gap BF-G20; design C1 and decision on places never reaching History (06-08 N18). | small: one rule for the recovery writer and one test. | Already in | Yes (took mine) | Question 19 option a) was answered and already contains exactly this sentence. |
| P64 | There is one Binding Flow Editor window for the whole program; opening it again raises it and shows the newly chosen control. | Clicking 'Edit in Flow Editor' on another row does not open a second window; the existing window comes forward and shows that control. | Question 30 (answered a: one window, as 07 S1); pages N13 and 01-13 N1 already say one; the glossary names for the window. | small: the window is single-instance like the other editor windows. | Already in | Yes (took mine) | Question 30 option a) was answered and both page drafts already state one window. |
