# BINDING-FLOW spec: questions and proposals for the user (2026-12-23)

From the ten spec drafts and the Opus check (`claude/drafts/2026-12-23-binding-flow/`, CHECK.md). The numbers stay the same in every message until all are answered.

**How to answer:** "all as recommended" takes a) for every question and the Yes column for the proposals; or name the numbers to change (for example "17 b, P24 yes").

## Answers (user, 2026-12-23)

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

## Proposals P1-P64 (better designs found while drafting; none is in a statement)

| P | Proposal | Lead's view | Why |
|---|---|---|---|
| | **Model and engine** | | |
| P1 | Draw the loop-back connection in its own style, and show a red preview while a loop without a Wait box is being dragged (model P2, editor P7). | Yes | makes the one allowed kind of loop visible while drawing |
| P2 | **Go back to: <box>** on the Wait box for the common one-box loop; it is still a connection in the file (model P4). | Leave out for now | not needed for the design to work; can come later |
| P3 | Label a mode test's false point "any other mode" (model P5). | Yes | reads better than an unlabelled false point |
| P4 | Put Wait under **Logic and Timing**. model N41 already has it in a statement: take it out of N41 or approve it (model P3). | Leave out for now | not needed for the design to work; can come later |
| P5 | Wait's settings use Macro's exact repeat words, listed once in the glossary (frame P6). | Yes | one set of repeat words in the whole program |
| P6 | While paused, run only the path to the box that keeps running, not the whole binding. This changes 06 S36 (D-06-PAUSE-UPSTREAM) (06-08 P1). | Leave out for now | not needed for the design to work; can come later |
| P7 | Draw the Logical Device route as a dashed connection to that control's binding, with the hop count on hover (06-08 P2). | Leave out for now | not needed for the design to work; can come later |
| P8 | Mark a box that ran again with "×3" or "round 3" (06-08 P3). | Leave out for now | not needed for the design to work; can come later |
| P9 | A fifth hint: two connections from one control reach one box (06-08 P4). | Leave out for now | not needed for the design to work; can come later |
| | **The editor** | | |
| P10 | Merge consecutive moves of the same boxes into one Undo step (editor P2). | Yes | a drag that moves boxes in steps is one change to the person |
| P11 | Show the Device Mapping Editor's whole Align and Distribute set (editor P3). | Yes | the same tools as the Device Mapping Editor the look comes from |
| P12 | The menu rows for Edit, View, Insert and Help, each with its shortcut (editor P4). | Leave out for now | not needed for the design to work; can come later |
| P13 | Check the Claim gate on an Xbox path with a picture before the build (editor P5). | Leave out for now | not needed for the design to work; can come later |
| P14 | Mode gate words "current / not current" (editor P6). | Leave out for now | not needed for the design to work; can come later |
| P15 | Keep the 2-second fade fixed; a View option only if someone asks (editor P8). | Leave out for now | not needed for the design to work; can come later |
| P16 | No hint badge on the toolbar button (frame P3). | Leave out for now | not needed for the design to work; can come later |
| P17 | A one-click way to switch Fits off (frame P7). | Leave out for now | not needed for the design to work; can come later |
| P18 | Help and the glossary list the window's names once (Binding Flow Editor, Flow Editor, Edit in Flow Editor); never "Flow window" (frame P2). | Yes | one name per thing |
| P19 | One Undo step for a whole Tidy. editor N30 already says this, so nothing is left to decide (04-05 P5). | Leave out for now | not needed for the design to work; can come later |
| P20 | A new mode test starts on the mode shown on the bar (04-05 P6). | Leave out for now | not needed for the design to work; can come later |
| | **Pages and ways in** | | |
| P21 | The hover picture says how many bindings there are and which are inherited (pages P1). | Leave out for now | not needed for the design to work; can come later |
| P22 | A click on the row's small path opens the editor (pages P2). | Leave out for now | not needed for the design to work; can come later |
| P23 | The toolbar tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work", with the Bootstrap icon `diagram-3` (or `share`), checked in the font at build (pages P4, 01-13 P1). | Yes | a toolbar button needs a tooltip and an icon |
| P24 | A toolbar button for the Action Library (library P1; J decided none; pages P6 asks to confirm that). | Leave out for now | not needed for the design to work; can come later |
| P25 | A "Treat as" chip on the control's box (04-05 P2). | Leave out for now | not needed for the design to work; can come later |
| P26 | Rename the row menu's **Delete actions…** to **Clear binding…** (04-05 P3). | Leave out for now | not needed for the design to work; can come later |
| P27 | An **Insert ▸** submenu on the row menu, to add one box without opening the window (04-05 P8). | Leave out for now | not needed for the design to work; can come later |
| P28 | The row's small path lights while the profile is running (04-05 P7). | Leave out for now | not needed for the design to work; can come later |
| P29 | A shortcut (Ctrl+E) for **Edit in Flow Editor** (01-13 P2). | Yes | a shortcut for the most used way in |
| P30 | Health's **Open** on a loop line opens the Flow Editor (01-13 P7). | Yes | Health points to the place where the fix is made |
| P31 | Extra Command Palette keywords (flow, connection, library) (01-13 P8). | Leave out for now | not needed for the design to work; can come later |
| P32 | The new Mapping items have no "…" (01-13 P9). | Leave out for now | not needed for the design to work; can come later |
| P33 | "Edit Button 3 in Flow Editor": the drafter advises against it (pages P5). | Leave out for now | not needed for the design to work; can come later |
| | **Library and flows** | | |
| P34 | "Axis with a precision button" overlaps the Sensitivity window: keep it only if it does more, or replace it (library P4). | Leave out for now | not needed for the design to work; can come later |
| P35 | **Made by** on flows (library P5). | Leave out for now | not needed for the design to work; can come later |
| P36 | "Single actions" instead of "Plain actions" (library P6). | Leave out for now | not needed for the design to work; can come later |
| P37 | Find also searches the four texts (library P7). | Leave out for now | not needed for the design to work; can come later |
| P38 | A double-click on a row in the Library window inserts it (library P3). | Yes | the usual double-click meaning in a list |
| P39 | The Library window remembers Show and Level, not Fits (01-13 P3). | Leave out for now | not needed for the design to work; can come later |
| P40 | `bindings.connect` and `bindings.disconnect` API calls for agents and the plugin Applier (01-13 P6). | Leave out for now | not needed for the design to work; can come later |
| P41 | Drop the Merge Axis and Dual Axis Deadzone pick lists; sharing is a drawn connection (04-05 P4; see question 10). | Leave out for now | not needed for the design to work; can come later |
| | **Preview and hints** | | |
| P42 | **Ignore this hint**, kept on the box, with View › Show ignored hints (preview P2). | Yes | hints that are right but not wanted stop nagging |
| P43 | Mark "a box nothing reaches" only after a moment, not while it is being wired (preview P3). | Yes | no warning flicker while a connection is being drawn |
| P44 | The would-send list as a table with columns (preview P4). | Leave out for now | not needed for the design to work; can come later |
| P45 | The Preview word at the menu bar's right as the place to start it (preview P5; part of question 56). | Leave out for now | not needed for the design to work; can come later |
| P46 | Fewer "Preview" words if three feel like too many (preview P6). | Leave out for now | not needed for the design to work; can come later |
| P47 | A double-click on a Setup control presses it in Preview (preview P7). | Leave out for now | not needed for the design to work; can come later |
| P48 | "Next hint" on hover of "Hints: n" (04-05 P10). | Leave out for now | not needed for the design to work; can come later |
| | **The converter** | | |
| P49 | The window's main sentence says that the files can't be opened until converted (frame P5). | Yes | says why the window is there |
| P50 | Glossary rows for the converter's words (converter P1; 01-13's glossary rows already draft them). | Leave out for now | not needed for the design to work; can come later |
| P51 | Read the zip back before converting anything (converter P4). | Yes | proves the zip can be read before any file changes |
| P52 | Don't allow the zip inside the Old layout folder (converter P5). | Yes | the zip must not be deleted with the old folder |
| P53 | Send the deleted folder to the Recycle Bin (converter P6). | Yes | a deleted folder can be got back |
| P54 | A per-file "what changed" list in the report (converter P7). | Leave out for now | not needed for the design to work; can come later |
| P55 | A guard test for `ONE-TIME (OT-n)` comments, like `test_temporary_code.py` (converter P8; see 4.8). | Yes | the one-time code rule, guarded like temporary code |
| P56 | A **Quit** choice next to Not Now (01-13 P10). | Leave out for now | not needed for the design to work; can come later |
| P57 | A History entry "Converted to the Binding Flow layout" (06-08 P6). | Yes | History shows when a profile changed layout |
| P58 | Check the Undo bar's wording for an insert once (06-08 P7). | Leave out for now | not needed for the design to work; can come later |
| | **Housekeeping (no behaviour)** | | |
| P59 | Renumber page 05's two later S164s (04-05 P9). | Yes | housekeeping |
| P60 | The README gets page 16's row and counts at the merge (frame P10). | Yes | housekeeping |
| P61 | New type names carry a qualifier, such as `BoxConnection` (model P6; already frame BF-G13). | Yes | housekeeping |
| P62 | The window title follows S57; check it against the pictures (01-13 P4; finding 3.30). | Yes | housekeeping |
| P63 | A move makes no recovery copy by itself (frame P1; part of question 19). | Yes | housekeeping |
| P64 | One editor window (frame P8; question 30). | Yes | housekeeping |
