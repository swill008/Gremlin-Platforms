# Questions 2026-12-24 ~15:25 (PC clock): the world plane (WORLD-CORE) and the trial 8b fix round

Asked in the chat by pc-lead. Answers in the user's words, with the clock.

1. When a mode's band gains or loses a row, do the bands below move? a) (recommended) the bands below move as whole
   blocks with what's inside them, in the same Undo step (16 S99 "never moves it" -> "never moves it within its band");
   b) nothing moves by itself; Tidy lines it up (changes 16 S69). OPEN. The user asked "what is a band? is it a block?"
   (answered: a band is a mode's starting strip, today's lane; "as a block" = a band moved together with its items).
2. Where do places land when items come from another profile (Device Pack, Device Library configuration; 16 S97,
   08 S148)? ANSWERED ~15:33: "2a" = the incoming items keep their shape and move as one block onto the first free
   rows of their own mode's band; Restore and a whole-profile import keep their points.
3. 13 S125 and `origin`: ANSWERED ~15:33: "3a" = 13 S125 becomes "every place in the chart's data is a world point,
   and a move sends the drawn point (a gate's, less its control box's)".
4. (from the box's f8b, FIX-LIST 61) health.list's loop fix text = the Why panel's two sentences (01 S271), 13 S74's
   quote changed (a, recommended) / keep one sentence, correct 13 S74's quote only (b). OPEN.
5. (from the box's f8b, FIX-LIST 65) "vJoy 9 is not Found." capital F is the approved glossary wording (rows 150-151,
   04 S2a): a) no change (recommended) / b) lower-case everywhere. OPEN.
6. (asked ~15:38 after the user: "I dont see why we need a band, can the graphics not be driectly deposited onto the
   map? or is the band the formatting lane so to speak? Im not following") Should the map have mode bands at all?
   a) (recommended) keep bands as starting strips with the mode's name (the user's "start out straight and in lanes");
   question 1 still open; b) no bands: one blank map, new items on the first free row at the bottom or where dropped,
   each control box shows its mode; question 1 goes away. Pictures of both offered (5-10 min). OPEN.
7. (from the box's f8b, FIX-LIST 59, NOT YET ASKED: waits until the band subject is settled) a control box's Move
   Earlier/Later at the ends: 16 S21 has no words. a) (recommended) "It is already the first binding." / "It is already
   the last binding." (the connection's pattern), rows hidden at the ends like the connection's today; b) as a, but both
   the connection's and the control box's rows show greyed with the reason as the tip; c) "It is already this control's
   first binding." / "...last binding.".
   ANSWERED ~15:45: "I would like to inherit the mappijng editor snap and grids and use that for alignment, with no
   bands. we can have a starting point and use that for a blank canvas or use the center?" = b) NO BANDS, plus the
   Device Mapping Editor's grid and snap (a copy, per the user's earlier copy rule) for alignment. Question 1 is void.
   The lead's plan (asked, NOT approved yet): copy qml/rig_snap.js for the Flow Editor; View: Grid > Show Grid
   (Ctrl+'), Size; Snap to Grid (Ctrl+Shift+'); Snap to Entities (Ctrl+Shift+;) with guide lines; Ctrl during a drag
   turns snapping off; Align/Distribute/Tidy stay; 2a restated without bands: incoming items keep their shape and land
   as one block on the first free rows below everything. Effort rough guess 45-90 min.
8. (asked ~15:46) Where does the map start / where do new items go? a) (recommended) top left; new rows go down below
   the lowest item from the left edge; b) the centre. OPEN.
9. (asked ~15:46) Without bands, how is a binding's mode shown? a) (recommended) a small mode-name tag on each control
   box when the profile has more than one mode; b) a colour per mode with a key. OPEN.
(Chat numbering: these were asked as questions 7 and 8; item 59's wording question is queued as the next number.)
APPROVED ~15:48: "approved as recommended" = the no-bands plan above as written, question 8 (chat 7) a) top left,
new rows go down below the lowest item from the left edge; question 9 (chat 8) a) a mode-name tag on each control box
when the profile has more than one mode. Questions 4, 5 and item 59's wording stay open (approval scope).
10. (asked ~15:52, chat question 9) Which extras go into the no-bands build? ANSWERED ~15:55: "lets add them all, so
    how do you suggest we do that?" = all four: new items land on the grid, View > Show Only a Mode, ruler guides
    (copied from the Mapping Editor), labelled frames. The lead's plan (asked, NOT approved yet): step 1 no bands (PC,
    Opus); step 2 grid + snap + guides + land on grid in NEW files (the box); step 3 labelled frames (PC) after pictures
    and answer 11; step 4 Show Only a Mode after step 1; step 5 wiring, merge, compile, check. Rough guess 1.5-2.5 h
    wall. Pictures first for frames and the mode tag (5-10 min).
11. (chat 10) When do frames go in? a) (recommended) trial 9 if ready before its build, else trial 10; b) trial 9
    waits for them. OPEN.
12. (chat 11) Moving a frame: a) (recommended) boxes fully inside at drag start move with it; Ctrl moves the frame
    alone; b) the frame moves alone. OPEN.
APPROVED ~15:58: "ok approved as recommended" = the five-step plan (question 10), question 11 a) frames join trial 9
if ready before its build, else trial 10; question 12 a) boxes fully inside a frame at drag start move with it, Ctrl
moves the frame alone. (The user's ~15:56 "addd these as well" pasted the three extras already in the plan.)
Pictures first: the labelled frame and the mode tag, on a real screenshot of the user's editor.
13. (chat 12, ~16:03) Are the two pictures right (claude/audits/2026-12-24-no-bands-pictures/)? ANSWERED ~16:08:
    "approved" = a) build them as shown: no band, the Mapping Editor's grid, the mode tag on a control box when 2+
    modes; a labelled frame you draw (Insert > Frame), selected with resize handles, dragging carries the boxes fully
    inside it, Ctrl+drag moves the frame alone, double-click the label renames it, nothing is forced into a frame.
14-18. (chat 13-17, asked ~16:26, from NOBANDS-SCOUT's contract) ANSWERED ~16:28: "approved as recommended" = all a):
    13 a dropped item on empty map belongs to the status bar's (current) mode, no binding until connected;
    14 the inherited chip (16 S74) stays as one movable item with its mode tag, first among that mode's rows;
    15 Tidy Selection lays its items in rows from the selection's current top left;
    16 grid settings (show, size, snap) are program-wide like Follow Presses / Fade Highlights; ruler guides are saved
       with the profile's layout like box places (a move is an Undo step; History skips it);
    17 Tidy leaves one empty row between modes.
CLOCK NOTE: the times in this file's ANSWERED/APPROVED lines ('~15:25' to '~16:28') ran ~70 min ahead of the PC clock (real: ~14:15-15:20).
RESTATED (~15:31 PC clock, the user: "restate the open questions"), chat numbers:
 4 (FIX-LIST 61) loop fix text: a) API = the Why panel's two sentences, 13 S74 quote changes (rec) / b) keep one, fix the quote. OPEN.
 5 (FIX-LIST 65) capital F: a) no change, glossary wording (rec) / b) lower-case everywhere. OPEN.
 18 (FIX-LIST 59) Move Earlier/Later at the ends: a) (rec, changed from the box's a because of 07 S135 "items that can't
    be used turn grey and stay in the menu; they no longer come and go") control box AND connection rows stay, greyed, reason
    as the tip, "It is already the first binding." / "...last binding."; b) the same words, hidden at the ends as connections
    do today; c) "...this control's first binding.". OPEN.
 19 (57B) one press reaching an on-press Tempo twice leaves its long button set: a) (rec) every reset's press holds until
    that control's next release; changes 06 S191's lost-release clause; b) keep. OPEN.
ANSWERED (~15:33 PC clock): "approved as recommended" = 4 a, 5 a, 18 a, 19 a. Build: 61 (4a) and 59 (18a) on the box's f8b;
65 closed (not a fault, the glossary's words); 57B (19a) on the PC (F57B writer, pf9/f57b off pf9/f57).
20-22. (chat 20-22, ~15:40, from the box's GRID writer) The user asked "guides are not grpahically drawn, so what are we
    disussing?" (the lead explained ruler guides vs smart guides), then ~15:45: "thats fine, just makeing sure we were
    talking the same thing. approved as recommended" = 20 a) Undo words "Add Guide", "Move Guide", "Delete Guide";
    21 a) defaults as the Mapping Editor: Show Grid, Snap to Grid, Snap to Entities on, size 8; 22 a) bring Show Guides
    (Ctrl+;) and Clear Guides (one Undo step). Sent to the box's GRID writer.
11 CHANGED (~15:52 PC clock): the user: "then include the labled frames as well. wait until its all done before we build it."
    = trial 9 waits for the labelled frames too; no trial 9 build until every piece is merged, compiled and tested.
23. (chat 23, ~15:55, from the box's s2beh) Can the control API's set-value commands accept numbers, on/off values and
    objects? ANSWERED ~15:56: "approved as recommended" = a) a new arg type "value" for box.value.set / boxes.set `to`;
    13 S121's list gains "object" and "value" (D-13-ARG-VALUE). Sent to the box.
24. (chat 24, ~16:00) Prep work + Show Only a Mode dims or hides? ANSWERED ~16:01: "approved as recommended" = the six
    prep jobs (merge dry run, spec/Help drafts for no bands + Show Only a Mode, trial 9 what-to-check list, new-words list,
    What's New draft lines, the Show Only a Mode plan) and 24 a) DIMMED: the other modes stay visible but faint and can't
    be clicked; frames always stay normal.
25-30. (chat 25-30, ~16:06, from the prep: MODEFILTER-CONTRACT.md and WORDS-T9.md in claude/plans/2026-12-24-trial9-prep/)
    ANSWERED ~16:08: "approved as recommended" = 25 a) the Show Only a Mode choice is kept program-wide like Follow
    Presses; a mode the profile lacks = all modes; Show Everything leaves it alone (the submenu's first row is "All
    Modes"); 26 a) the control API still acts on a dimmed box (only clicks, area select, Select All and Ctrl+click skip
    dimmed items); 27 a) Tidy Everything tidies everything shown, dimmed too; 28 a) a frame drag carries only the normal
    boxes inside; 29 a) an unknown-kind box keeps its "can't run" mark (16 S5 stays; supersedes the 13:20 "no extra mark");
    30 a) the new sentences in WORDS-T9.md approved as written, into the glossary at the next spec pass (the one
    central-box fragment's full sentence asked from the box; it joins the list when it comes).
32. (chat 32, ~16:30, the box held the glossary row because WORDS-T9.md suggested "Show All Modes" while the lead's
    question 30 said "All Modes") What is the submenu's first row called? ANSWERED ~16:31: "approved as recommended"
    = a) "All Modes" (View > Show Only a Mode > All Modes). Sent to the box's GLOSS.
31. (chat 31, ~16:12, FRAMES-A's FRAMES-RUNNING-INSERT) Can you draw a new frame while the profile runs? ANSWERED ~16:33:
    "approved as recommended" = a) only the Insert > Frame row works while running; 16 S60 and S92 name frames as layout.
33. (chat 33, ~16:35) The lead's overnight calls 13 S20 (profile.save refuses with unfinished boxes, names them;
    without_unfinished saves without them) and 13 S61 (program.exit {save:true} asks first; without_unfinished / discard),
    marked "to be shown to the user", shown now. ANSWERED ~16:36: "approved as recommended" = a) both as written. The box
    applies them (+ S69, S314 already user-tagged) to section 8 in post-C 8 and deletes the two fragments.
34. (chat 34, ~17:00) Delete the stray empty poetry venv a checker made on C:? ANSWERED ~17:01 "approved as recommended"
    = a) deleted (gremlin-platforms-8APMvfeE-py3.13; the project venv untouched).
35. (chat 35, ~17:02, from the box's e2e writers) Can the control API read the Binding Flow Editor's chart data?
    ANSWERED ~17:03 "approved as recommended" = a) window.read on the editor answers a top-level `flowEditor` key with its
    chart JSON (read-only, one owner); 13 S42 gains the sentence (D-13-FLOW-READ). The box builds it (box/flowread).
36. (chat 36, ~17:05, FINAL-A's contradiction 1) Does a configuration from this same profile (the Swap's automatic
    backup, Make Active) keep its places? ANSWERED ~17:07 "approved as recommended" = a) the Swap's automatic backup puts
    its boxes back where they were, like a restore; configurations from another profile still land as one block (2a);
    Restore Import keeps places either way.
37. (chat 37, FINAL-A's contradiction 2) Is a central box selectable? ANSWERED ~17:07 "approved as recommended" = a)
    selectable like any box: a click selects it, area select and Align include it, Delete splits it back into gates (as
    Split into Gates does); 16 S72 changes (the user's earlier "I want all boxes to be movable and selectable").
38-42. (chat 38-42, ~17:38, the words round 2: claude/plans/2026-12-24-trial9-prep/WORDS-T9b.md, sent as a file)
    38 the mode tag's words: a) (rec) just the mode's name "Combat" (fix the glossary's "Mode Combat") / b) "Mode Combat".
    39 the status bar with Show Only a Mode: a) (rec) "Showing: ..." + " · Combat only, other modes dimmed" / b) " · mode Combat only".
    40 Help: a) (rec) "dimmed" / b) "faint".
    41 grid action names: a) (rec) "Tell the Grid Settings"; "Add/Move/Delete a Guide"; "Grid Size" stays / b) keep.
    42 approve the rest of WORDS-T9b as written (Help drafts rows 1-4, 11, 21, 22, 28; "Select a box, a connection or a
       frame to delete."; "That gate is part of a central box."; "The profile has one mode."; Undo "Clear Guides"; API
       help lines): a) (rec) yes / b) say which. OPEN.
    ANSWERED ~17:40: "approved as recommended" = 38 a (the tag is just the mode's name; the glossary row fixed), 39 a
    (status bar: "Showing: ..." + " · Combat only, other modes dimmed"), 40 a ("dimmed" in Help), 41 a ("Tell the Grid
    Settings"; "Add a Guide", "Move a Guide", "Delete a Guide"; "Grid Size" stays), 42 a (the rest of WORDS-T9b approved
    as written; into the glossary with the trial 9 merge).
43. (chat 43, 17:45 PC clock) OPEN-WORD-1, the inherited chip's second line with no bands ("they run Default's paths above"; nothing is above now):
    a) (rec) "they run Default's paths" / b) "they use Default's bindings" / c) keep. ANSWERED: "approved as recommended" = 43 a.
44. (chat 44, 17:58 PC clock) A press-to-find zoom (16 S105, the user's earlier zoom-to-fit "a") can go below 60%, where S102's chip look hides
    the central box's state, count and words (the box proved it: a 778 x 744 window, Button 3, View 100% -> 55%).
    a) (rec) zoom out to fit but never below 60%; if the paths still don't fit, show the control box and the start of its path / b) keep (down to 10%, chips). ANSWERED: "keep it as is for now." = 44 b (to-do 269 keeps a) for later).
    The box's test-side fix (open the test editor at 1600 x 1000) goes ahead either way.
45. (chat 45, 18:22 PC clock) Dragging a box by its value line (e.g. "Output" on a Map to vJoy box) moves the box AND opens that value's
    editor, which stays open after the move (found by the box's grid test). a) (rec) a press that turns into a drag only moves the box; a value
    opens only on a click without moving / b) keep. ANSWERED: "approved as recommended" = 45 a.
46-47. (chat, 18:32 PC clock) The picture 11/09 differences (claude/audits/2026-12-24-trial9-picture-compare/, PICTURE11-GAPS.md):
    items 2 (9 built-in flows) and 3 (Hold to repeat = one Macro) are the user's own later decisions (16 S208 / P34; the 10:22 set's question 10 a); item 4 (the Landing row) is built, the test's flow had no mode test.
    46 the Action Library window's "Use in Flow Editor" button (spec 16 S164, S189, 13 S179; planned for D2, never added to the window): a) (rec) add it in trial 9 (button first, double-click, Enter, control API action, Help; 6-13 min) / b) leave it out for now. OPEN.
    47 when "Other actions of this profile use vJoy N too" shows in Before you insert: a) (rec) only when a moved output lands on a button, axis or hat the profile already sends to (S194's rule) / b) whenever the profile uses that vJoy at all (as picture 09 draws it). Either way plan.rs needs one change (it counts the flow's own actions today). OPEN.
    (~18:35, the user: "the current images of the program will be the standard. the program has changed alot since then. so lets update the tests to accpet the current images. do you have any commnets or suggestions that I dont see?")
48. Where the new standard pictures come from: a) (rec) the trial 9 build's post-build shots, accepted by the user after the live check / b) today's t9g shots. OPEN.
49. (replaces 46) Use in Flow Editor in the Action Library window: a) (rec) add it in trial 9 / b) take it out of the window's spec (docked panel + drag keep it). OPEN.
50. A later build differing from the standard: a) (rec) the install pauses, side-by-sides to the user, accepted shots become the standard, rejected go on the fix list; live areas masked / b) any difference stops the install, standard updated only on the user's word. OPEN.
    47 still OPEN.
51. (18:36 PC clock) 16 S99's "laid out once, when first shown": nbcore's B1 fix gives every item the full layout places a first place, also items a one-control view doesn't show, so adding a binding there can't move hidden items. Effect: showing one control writes places for every unplaced item at the next save (never marks the profile changed; History/diff skip places).
    a) (rec) accept: S99 gains "an item gets its first place when any view first lays it out, shown or not" + its own test / b) revert to "when first shown" and find another way (more work). OPEN.
    ANSWERED ~18:38, the user: "lets leave the current program as it is and update the spec to match it. Agreed to use the current program. I will change it later anyway after i test it. so for now lets match the current program. thoughts?"
    = 47: keep the program's rule, spec reworded to it; 48: the standard is the current program's screens (lead: from the trial 9 build, accepted after the live check); 49 b (no Use in Flow Editor in the window; spec: docked panel + drag); 51 a (code stays; S99 gains the first-place line). 50 still OPEN.
52. Width of the "match the program" spec update: a) (rec) only the differences found (S164, S189, 13 S179, S194, S99, S209 note, a decision line retiring the drawings), each tagged with the user's words and listed in one to-do / b) sweep the whole spec. OPEN.
    (~19:05, the user: "I want to change this: ... I want the box to save profiles with errors etc. any that work, work. thoese that dont, dont. suggestons? thoughts?" then "lets discuss it, dont just change it or code it.")
53. An unfinished box while the profile runs: a) (rec) does nothing and the path stops there / b) skipped, the press passes on. OPEN.
54. Seeing unfinished boxes: a) (rec) the red error mark + its first problem in the tip + Health; Save says nothing / b) the same + a status bar note when the Run starts. OPEN.
55. When: a) (rec) first job after the trial 9 build / b) in trial 9 (60-90 min rough guess, the build moves back as much). PARKED with 53-54: "lets save it as a todo." (~19:08) -> to-do 271.
56. (19:09 PC clock; the user: "can we not run these seprate? in taht case and run more than one?" then "that was discussion, not a decision yet") Running full test suites in parallel.
    Cause on record: two cargo test runs at once in ONE build folder made plugin_elite fail ("Access is denied": a run replacing the plugin's file while the other runs it). Today: full suites in different folders ran beside filtered runs with no Elite failure; two workspace lines (both with Elite) in different folders at once is NOT yet proven.
    a) (rec) one full suite per build folder, never two in one folder; prove it once on part 3's suites / b) keep one full suite at a time on the PC / c) a) plus a trace of the Elite tests for any shared temp path, with a test-only fix. ANSWERED ~19:12: "approved" = 56 a.
    (~19:26 the user: "let them finish" -> the build rehearsal resumed (wf_17eea42e-506) and the box's CHECKLIST restarted.)
58. (19:22) Words round 3: claude/plans/2026-12-24-trial9-prep/WORDS-T9c.md (rows 27-98: Show Only a Mode, the Help fixes, 41 What's New lines; 37 a placeholder): a) (rec) approve as written / b) say which to change. OPEN.
    ANSWERED ~20:00: "a" = 58 a (words round 3, claude/plans/2026-12-24-trial9-prep/WORDS-T9c.md, approved as written; the glossary rows go on box/gloss).
59. (~20:24) The drop fix (box/negdrop b4f5f290f) into trial 9? a) (rec) merge + test + warm rebuild before the post-build (15-20 min) / b) next build. ANSWERED ~20:27: "approved as recommended" = 59 a.
60. (~21:03) One read-only investigation of the drag, the zoom/pan, and the post-build failures? a) (rec) yes / b) drag + zoom first / c) leave it. ANSWERED "a" (~21:04).
61. (~21:09) Instead of the Before you insert popup (gripe G3): a) (rec) insert at once with sensible defaults + a short status bar note of what was changed (e.g. "vJoy 4 isn't on this PC: its actions now send to vJoy 1", "Created the mode Landing"); one Undo takes the drop back / b) insert and change nothing (error marks) / c) popup only for a missing vJoy. ANSWERED "a" (~21:10). Changes 16 S194-S196 (and the box's words, picture 09) when built; on the gripe fix list.
    REVISED ~21:12, the user: "lets just do this instead: a) Recommended: insert at once with sensible defaults," then "we dont need the other fluff" = insert at once with sensible defaults; NO status bar note, no popup; (Undo as always).
63. (~21:30) The Action Library layout (G5, picture G5-now-vs-proposed.png): details + diagram LEFT, list RIGHT, no top band, 1.3x text, the diagram fills the left side. Open: the user went on to the filter block (64) first.
64. (~21:40) The Show / Level / Fits block (G5): a) (rec) A, a label column with stretched rows / b) C, compact: Show and Level on one row, Fits below / c) B, labels above. ANSWERED "I like c" (~21:45) = option C (compact). The full window with C: claude/audits/2026-12-24-trial9-gripes/G5-proposed-with-C.png.
    63 ANSWERED (~21:55): "ok that is approved for that screen." = the Action Library layout as drawn in claude/audits/2026-12-24-trial9-gripes/G5-proposed-C2.png (details + diagram left at 1.3x, list right, no top band, Find + Import Flow… on one row, compact filters C, 20 px space above the list and above Settings). On the gripe fix list; coded when the user says build. Changes the Action Library's spec page/picture when built.
65-67 (~21:25, plan 2026-12-24-trial9-gripe-pass.md). ANSWERED "approved" (~21:29) = 65 a (zoom/pan the Mapping Editor's way: smooth zoom at the pointer, free pan until a fifth stays on screen, no scroll bars; changes 16 S101, S104, S338, 07 S159), 66 a (a box grows taller for more lines; point labels clear of their lines), 67 a (the whole Library row drags; a click selects). The user before: "so yes we will build all of these in this pass." Writers started ~21:31 (wf trial9-gripe-pass).
68. (~21:40) G7: when you move a different control, does the map switch to it? a) (rec) yes, like Device Bindings / b) only the list highlights. ANSWERED (~21:42): "approved, we can make this an option in the flow editor settings. for the map switching or not." = a) as the default, with an option in the Binding Flow Editor's settings to turn the map switching off (the list's highlight and scroll follow Options > Input highlighting as on Device Bindings, 05 S131). Written after CANVAS (shares WindowBindingFlowEditor.qml).
69. (~22:08) G9, the editor's Action Library side panel (picture claude/audits/2026-12-24-trial9-gripes/G9-panel-proposed3.png): boxed buttons; Show and Level on ONE row at normal sizes and gaps; Fits under it; the scroll bar in its own strip; the panel opens 27 px wider (its width can be dragged; the user ~22:03 "the action library is adjustable, just have the window fit"); narrower than the row, Level wraps to its own line. ANSWERED "yeah. i like that" (~22:09) = approved. Written with G7 and G8 after LIBRARY.
70. (~22:15) G6, how to centre box text: a) (rec) top to bottom (the lines as a block in the middle, equal space above and below), left-aligned as now / b) both ways. ANSWERED "a" (~22:16). Rides on BOXTEXT's branch after it reports.
71. (~22:18) G10, map text sizes: the user: "lets add an option for text font size as well, for the diffrent styles of text in the viewer." then "maybe not percentages, lets use what ever font size it is now as default, then smaller and lower font sizes that are approprate" = per kind of map text (box titles, box details, point labels, small notes) a list of real font sizes: today's size (marked default) plus sensible smaller and larger steps; in the Binding Flow Editor's settings (beside the 68 map-switching option). (Lead read "smaller and lower" as smaller and larger; told the user.)
72. (~22:19) This build or later? a) (rec) this build (with G6's box sizing) / b) later. ANSWERED "a" (~22:20).
    NOTE (21:57 PC clock): the ~times written for 63-72 ran ahead of the clock; the real times were about 21:15-21:56.
    (21:57) The user: "these should be in a new menu for options, so we have a place to put them." = the Binding Flow Editor gets its own Options menu holding the map switching (68) and Text Size (box titles, box details, point labels, small notes; 71) with Reset Text Sizes.
78. (~22:14) The open program's unsaved changes before the install: a) save / b) discard / c) install in the morning. The user: "I have closed the program" (they closed it themselves).
79. (~22:14) Faults found overnight: a) (rec) fix only clear faults (the program not doing what was approved, no spec change) in one round, rebuild, reinstall with a fresh backup; the rest listed / b) list only. ANSWERED "79 ok." = a.
80. (~22:14) Picture differences on screens changed on purpose: a) (rec) don't block the install; side-by-sides kept for the user's accept/reject in the morning; only unplanned differences are faults / b) every difference a fault. ANSWERED "80 a".
    The user (~22:13): "well im goign to bed. so you are approved to install the build and then run tests on the build to verify its functions. make a list of any faults."
81. (22:20) The weekly limit overnight (89% at 22:19; resets 2026-12-26 05:00Z = 25 Dec ~23:00 local; extra usage off): a) (rec) check usage before each big step; stop new agents at 97%, finish or safely stop the step, record where things stand; long tests as plain scripts / b) also an hourly timer / c) no limit. ANSWERED "a, but have all work done by 99%. I have a ultra acount so 1% is still a big chunk." = a with the line at 99%: all work finished by 99% (stop starting agents early enough that everything is done and recorded by 99%).
