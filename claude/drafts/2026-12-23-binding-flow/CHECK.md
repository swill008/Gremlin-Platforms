# CHECK: adversarial read of the BINDING-FLOW spec drafts

SPEC-CHECK (Opus), 2026-12-23. Started 15:02, ended 15:16 (shell clock). Read: the ten drafts in this folder, the design
`claude/plans/2026-12-23-binding-flow.md` (A-L, R1-R23, sections 7 and 12), its notes (decisions B, E.2.3, F.2, F.3, J,
pages), the code map (findings 1-15), and the program-map pages in E:\RustBuild\wt\act-stage2 (01 S9, S53, S58, S65,
S161, S197; 04 S25, S26, S32, S49, S71; 05 S3, S20, S35, S126, S127; 06 S36, S65, S80-S84; 07 S1; 09 S12, S118,
S129-S135; 13 S70; 15 S9; glossary rows 9, 95, 110, 265). Nothing else was changed.

**Levels.** Blocker = the lead must settle it before merging (it contradicts a design decision or correction, two drafts
say different things about one behaviour, or an unchanged statement would be left contradicting a changed one).
Should-fix = wording, a reference, a duplicate that says the same thing, or a statement in the wrong form.

Draft names are shortened: frame, model (16-model-engine), editor, pages (16-pages-ways), library (16-library-flows),
preview (16-preview-hints), converter, 04-05, 06-08, 01-13.

---

## 1. Statements that contradict a design decision, or add behaviour the design does not have

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 1.1 | frame | Q3 a), Proposal 1 | Recommends "a move is not an Undo step". The design says a move is one: Level 1 "an edit is an operation (... move a box ...); each is one step in the model's Undo list", C1 "move box ... each one Undo step". editor N27 and 04-05 Q4 a) follow the design. | Drop "not an Undo step". What is really open: Undo of a move while the profile is running (04 S49 says Undo does nothing for a step that changes the profile) and whether each move writes recovery copies (BF-G20). Merged question 19. | blocker |
| 1.2 | frame; 01-13 | Q1; Q7 | Ask whether the API's, the plugin Applier's, Search's and Manage Modes' Undo stay separate. Correction 9 already decided it (user "a" to 14-18): they stay, 13 S70 unchanged. | Drop both questions; keep editor N21 and 01-13 "S70 kept" / N30 as the statements. | should-fix |
| 1.3 | frame | Q4 (option b) | Option b ("the row names only the copy that kept the old id") contradicts correction 10 (a Feedback row covers all the copies, on when any is on). | Drop frame Q4; keep only how it is done (converter Q10, Q11 = merged question 79). | blocker |
| 1.4 | 06-08 | N31 | Insert while running is greyed "with the tooltip 'Stop the profile to insert.'". Design section 7: "Edits while running are refused by the edit lock with no new text (04 S49)"; library N35 says no new text. | No new text: greyed, the one running note "The profile is running." (library N35). | blocker |
| 1.5 | 01-13 | Q1 a) | Puts the docked Action Library panel, Tools › Mapping › Action Library and the drop on a row in stage 2. The design puts "the Action Library's items docked (right)" in R7 [1] and "Tools › Mapping › ... Action Library" and the drop in R16 [1]; library Q1 a) recommends the opposite (a stage-1 panel with Plain actions). The design's own stage tags disagree (R7/R16 [1] against R17-R20 [2]). | One question (merged 44) that says the design's tags disagree; recommend library Q1 a). | blocker |
| 1.6 | 04-05 | Q5 a) | Recommends that an old file opened from outside the data folder is "converted in memory, the file unchanged until Save". Design R23/C11 and picture 12 (as quoted by the converter draft): "converted when you open it, the same way"; converter N24 has the window, the zip and conversion in place. | Merged question 71; recommend converter N24; in-memory as option b) (also converter P3). | blocker |
| 1.7 | changes-04-05 C31 (05 S36) | S36 | "the dialog is modal on its window". Correction 6, model N44 and editor N18 rest on moving a box while its settings editor is open; a modal dialog on the editor makes that impossible from the chart. | Merged question 21 (recommend not modal on the Flow Editor; Undo/Redo wait while it is open). | blocker |
| 1.8 | 06-08 | N16 | "Starting the profile ends Preview first" written as a statement; the drafter notes the design doesn't say it; frame Q6 and preview Q10 ask it. | Remove from N16 until merged question 57 is answered. | should-fix |
| 1.9 | 06-08 | N23 | "A file in the old layout is converted in memory before it is compared" adds an old-layout path for `profile.diff`; the design has only "convert when restored / when opened". | Hold until merged question 77 is answered. | should-fix |
| 1.10 | converter | N26 | Auto-load, the Load Profile action, the command line and the control API never open the window: design silent, no question. 01-13 N22 says something else for `--profile` (new empty profile plus a log line, not the unreadable-file error). | Merged question 74; one rule for both drafts. | should-fix |
| 1.11 | converter | N5 | The minimized-start rule is written as a statement while its Question 3 is open. | Keep it only in merged question 70. | should-fix |
| 1.12 | 01-13 | N4 | Adds palette keywords "flow", "connection", "library": not in the design (the same idea is its own P8). | N4 says only that the palette finds both by name; keywords stay a proposal. | should-fix |
| 1.13 | 01-13 | N11 | A statement written "only if the user agrees". | Move to Proposals (P3 there). | should-fix |
| 1.14 | 01-13 | table N-D `flowEditor.box.delete` | "destructive: true (asks S123's question ...)" adds a confirmation; editor N32 deletes the selection as one Undo step with no question. | destructive: false, undoable; or ask the user (part of merged question 18). | should-fix |
| 1.15 | 01-13 | C8 (13 S72) | Decides that `bindings.move` loses `parent` / `selector`, with no question; frame BF-G12 says it needs a decision; the MCP tool `gremlin_bindings_move(parent, selector)` and gremlin-ctl are not named. | Merged question 40; name the MCP tool and gremlin-ctl in the change. | should-fix |
| 1.16 | model; 04-05 | Q9 a); Q6 a) | Both recommend retiring the Reference action. That reverses part of the approved "pages" decision ("the 31 per-action settings forms stay", R15). | The question must say it changes an approved decision (merged question 8). | should-fix |
| 1.17 | model; 04-05; 06-08; editor | N16; C16 (04 S76); N3; N14 | "show that number on each connection" / "the number shown on them": the design (R3, A.3) says only that the order is numbered and can be changed; the pictures draw no numbers (model P1). 04-05 P1 wrongly says "The design shows a number on every connection". editor N14 says numbers on the connections leaving one point. | One statement: the order is numbered and can be changed; how it shows is merged question 17. | should-fix |
| 1.18 | library | N3, N17, N18, N20, N22, N25, N28, N31, N37d, N38 ("drafter's detail") | Behaviour the design doesn't have, written into statements: newest-first order, Imported editable, 40-character names, "(copy)" names, unreadable files left out with a log line, Level defaults to Advanced, Replace / Keep Both / Cancel, automatic "(2)" on import, refusal wording, the Name prefilled, the keys. | One "details decided" block for the user's OK (record and report); N20, N25 and N28 change what a person sees, so ask them. | should-fix |
| 1.19 | preview | N13 | "Release all and Stop Preview end it" for every Wait loop. In a Run a release ends only a while-held loop (model N25-N27). | Merged question 68. | should-fix |
| 1.20 | preview | N16 | Lists Logical Device among would-send outputs but doesn't say whether a Map to Logical Device in Preview drives that control's own bindings (06 S81, the 8-hop chain, S94) as the Run does. | Merged question 67. | should-fix |
| 1.21 | 04-05 | Part 3 N10 | "A new mode test starts on the mode shown on the bar (my detail)" sits inside a statement. | Proposals only (04-05 P6). | should-fix |
| 1.22 | 01-13 | Q10 a) | Recommends that the converter's statements live on page 04. Design section 6 and K: "new page 16"; the frame and converter drafts put it on page 16 (part 6). | Recommend b) (page 16; 01 and 04 cross-refer). Merged question 80. | should-fix |
| 1.23 | 04-05 | C3 (04 S11), C12 (04 S71) | "with an open end where the connection was": K and E.2.1 define open end as where a connection came in from outside a flow. This gives the word a second meaning, and it settles merged question 18 early. | Say "a box nothing reaches" (the checker's words) until question 18 is answered. | should-fix |

## 2. Requirements, edge cases and corrections with no statement

Every requirement, edge case and correction has at least one statement. Coverage (first owner listed):

| Item | Statements |
|---|---|
| R1-R6 | model N1-N44 (also 04-05 C1-C16, 06-08 N1-N11) |
| R7-R14 | editor N1-N46 (also 06-08 N12-N14) |
| R15-R16 | pages N1-N21 (also 01-13 N1-N8, 04-05 C24-C38) |
| R17-R20 | library N1-N41 (also 06-08 N26-N30) |
| R21-R22 | preview N1-N33 |
| R23 | converter N1-N36 (also 01-13 N20-N29) |
| Section 7, 13 edge cases | loop refused / loads: model N8, N20, N21; timing box by two controls: model N13, preview N28; re-press: model N30; release after a mode change: model N25; edits while running: editor N23 (but see 1.4); edit from another window: editor N17; insert with a missing vJoy or mode: library N34; Preview with a missing device: preview N6; failed conversion: converter N17; Not Now: converter N4, N25; shared action with memory: converter N29; large setups: editor N33-N35; script bindings: preview N18 |
| Corrections 1-11 | 1 model N4; 2 converter N3, C1; 3 converter N3; 4 preview N7, N20, 06-08 N12; 5 editor N41-N42, 06-08 N14; 6 model N44, editor N18; 7 model N43, pages N10; 8 model N38-N40; 9 editor N21, 01-13 N30; 10 converter N33; 11 pages N9, 04-05 N8 |

Gaps that remain:

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 2.1 | all | — | `bindings.move` and the MCP `gremlin_bindings_move` (frame BF-G12) have no statement or question; only 01-13 C8 decides it silently (1.15). | Merged question 40. | should-fix |
| 2.2 | frame; 06-08 | BF-G16, BF-LOOP-BUILD | The code map's first slice (seen-sets in `action_analysis.rs` and `usages.rs`) is only a gap. Its behaviour is checkable: a damaged file with a loop never hangs the axis row's warnings or Search's binding text. | Add one statement (page 16 part 1 or 06) with that wording. | should-fix |

## 3. Two drafts saying different things about one behaviour, or one behaviour stated twice

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 3.1 | editor C2; library C3; 04-05 C9 | 04 S49 | Three rewrites of 04 S49. editor C2 keeps "while a Run is going" (5.1); 04-05's test 12 says "Undo grey while running", editor Q10 a) recommends Undo of a move while running. | One text: 04-05 C9 plus library C3's Action Library sentence; the Undo part from merged question 19. | blocker |
| 3.2 | model N9-N35; 06-08 N1-N11; 04-05 Part 3 N1-N3, N9, N10, N16 | — | The engine rules (one memory, order, out points, Wait loops, the mode test) are stated three times with small differences (04-05 N1 "a number of rounds", model N26 "in all", 06-08 N3 "a box that fails does not stop the connections after it"). | One owner: page 16 part 1 (the frame's section 1 says page 16 owns Wait and the mode test). Pages 05 and 06 keep only their changed existing statements and cross-refer. | blocker |
| 3.3 | model change 1; 04-05 C12; editor N32; model N7; 04-05 C32 (05 S47) | 04 S71, 05 S47 | Different texts: "a box no connection reaches stays as a box with a hint" against "an open end where the connection was". | One text after merged question 18. | blocker |
| 3.4 | model change 6; 04-05 C35 | 05 S80a | 04-05: a Condition "passes nothing on after them"; model N14: every point other than out passes the value as it came in. | Use the model's text. | blocker |
| 3.5 | pages change 1, N13, Q9; 01-13 C1, N10, Q2 | 01 S58 | pages: the toolbar opens the editor "at the control selected on the page in front"; 01-13 Q2 b) rejects exactly that and recommends "as it was left". The tooltips differ too. | Merged question 31; one S58 text with one tooltip. | blocker |
| 3.6 | converter N24; 01-13 N24 | — | converter: a file from elsewhere opens the window with that one file listed; 01-13: it "never shows this start-up window". | One rule after merged question 71. | blocker |
| 3.7 | converter Q7; 06-08 Q7, N23 | 08 S30 | Opposite recommendations: converter shows an old entry as saved and Compare says "saved in different layouts"; 06-08 converts it in memory and shows the new lines. | Merged question 77. | blocker |
| 3.8 | library Q10 a); 06-08 N26 | — | library: the Before box only when it has something to ask; 06-08: "opens the moment the flow is dropped". | Merged question 51. | blocker |
| 3.9 | frame Q2; library Q6, N16; 01-13 Q5, C5 | 01 S124 | frame and 01-13 recommend no setting for the Action Library folder; library recommends a setting, and N16 says "default". | Merged question 45; N16 waits. | blocker |
| 3.10 | model Q1; 04-05 Q13, N1 | — | Wait without a loop: model a) "a plain delay, repeat greyed"; 04-05 a) "a fourth choice, No repeat". | Merged question 1. | blocker |
| 3.11 | editor C1; 04-05 C30 | 05 S35 | Two rewrites; editor counts moves as steps (N20), 04-05 leaves moves to its Q4. | One text after merged questions 19 and 20. | should-fix |
| 3.12 | editor N37, N41-N42; 06-08 N12-N14; preview N20 | 06 | The observer while the editor is open, its axis rate and Preview's own observers are stated twice. | Page 06 owns them (06-08 N12-N14); page 16 cross-refers. | should-fix |
| 3.13 | editor C4; preview C2; 06-08 S196 | 06 S196 | Three changes. | One text: 06-08's plus preview C2's last sentence. | should-fix |
| 3.14 | preview C1; 06-08 S197 | 06 S197 | Two changes. | 06-08's text. | should-fix |
| 3.15 | model change 4; 04-05 C4 | 04 S14, 05 S65 | The same rule twice, both resting on an open question. | One text after merged question 18. | should-fix |
| 3.16 | model changes 5, 7, 8-13; 04-05 C6, C8, C21, C22, C26, C34, C36; 06-08 S36, S38; pages changes 6, 7, 11; library C5 | 04 S26, S44, S46; 05 S4, S6, S8, S67, S92, S99, S164; 06 S36, S38; 01 S53 | Each is changed by two or three drafts. | The lead keeps one text for each (the fuller one), the others cross-refer. | should-fix |
| 3.17 | pages change 2, N16; 04-05 C37; 01-13 N5 | 05 S126 | Three different row-menu lists. Decision J (notes, 14:25): "Undo, Redo, Rename, History, Find uses…, Module Setup…, Sensitivity…, Delete actions… stay". | One list, J's, on 05 S126; the others cross-refer. | should-fix |
| 3.18 | pages changes 3-10; 04-05 C25, C37, C38 | 05 S20, S26, S31, S121, S131, S137, S138 | Two drafts change the same pane statements; 04-05 C25 writes "Clicking a row selects it" while pages Q1 asks it. | 04-05's texts with pages' 09 S129 note; S20 waits for merged question 32. | should-fix |
| 3.19 | library C1; 01-13 C2, N2, N3; pages N15, Q8 | 01 S65 | The same Tools › Mapping change three times. pages Q8 says no statement lists Tools › Mapping, but 01 S65 does. | 01-13 C2's text; drop pages Q8. | should-fix |
| 3.20 | pages N13; 01-13 N1; frame Q5 | — | One editor window is a statement in two drafts and a question in the frame. | Merged question 30 (recommend one window, as 07 S1), then one statement. | should-fix |
| 3.21 | editor C3; 06-08 S15; library ("not changed on purpose") | 08 S15 | Two changes; library says "08 S15 already says places aren't recorded", but S15 names only window places. | 06-08's change; correct library's note. | should-fix |
| 3.22 | library C4; 01-13 C6 | 13 S125 | Two added sentences. | library's general rule plus 01-13's examples. | should-fix |
| 3.23 | converter C1; 04-05 C5; converter N25; 01-13 N23 | 04 S25 | Two rewrites and three wordings for an old file: "This profile uses the old layout. Update it to open it." / "This file uses the old layout. Update it to open it." / "This file is in the old layout. Update your files first." | One text, one sentence (merged question 73). | should-fix |
| 3.24 | model N21; 01-13 N14, C4, glossary row 195 | 01 S197 | Health's check is "Loop without Wait" in one draft and "Loop without a Wait box" in the other. | "Loop without a Wait box" (01-13, glossary). | should-fix |
| 3.25 | model N20; editor Q1 a); 01-13 `flowEditor.connection.add` | — | Three refusal sentences for a loop. | One sentence, shown on screen and given as the API's reason (merged question 22). | should-fix |
| 3.26 | pages N20; frame section 4; 01-13 N-A | 13 S120 | Ids differ: `bindings.row.editInFlow`, `keyboard.row.editInFlow`, `*.row.insertItem` against `bindings.row.editInFlowEditor` and `bindings.row.dropFlow` "declared by each page". | One set. pages' per-page ids follow S120 and J's example `bindings.row.editInFlow`. | should-fix |
| 3.27 | frame section 4; preview N8; 01-13 N-F | — | frame: "click a control box to press and release"; preview and 01-13: a click presses, a second click releases. | The frame follows preview N8. | should-fix |
| 3.28 | preview N1; 01-13 N-F | — | Preview refused while running: "The profile is running. Stop it to use Preview." against "The profile is running.". | 01-13's, the one running note of 04 S49. | should-fix |
| 3.29 | editor N33; frame Proposal 4 | — | editor writes the zoomed-out "Mode · Claim" chip as a statement; the frame proposes leaving it out of the spec. | Pick one. Leaving it to the build and the picture compare is the smaller statement. | should-fix |
| 3.30 | editor N1; 01-13 N13 (S57), glossary row | 01 S57 | Title "Binding Flow Editor — <profile file>" against "Gremlin-Platforms R2 1.1.0 - Binding Flow Editor - <profile file>". | S57's form. | should-fix |
| 3.31 | 01-13 | N10 against its own Q2 a) | N10: the editor does not remember what it shows; Q2 a): it opens as it was left. | Align after merged question 31. | should-fix |
| 3.32 | library N10, P2; 01-13 glossary row, `actionLibrary.export` | — | "Export Flow..." against "Export…". | Merged question 82. | should-fix |
| 3.33 | model | N42 against N31 | Wait declares "keeps running while paused: no" (N42), yet a running Wait loop goes on while paused (N31). It reads as a contradiction. | Name the flag for what it means ("runs from a press while paused"), in R6's list too. | should-fix |
| 3.34 | pages Q5; library N33 | — | Several open ends: library states "open end 1 is connected"; pages asks it. pages Q5 also says "Preview's hints" (they are the logic checker's), and its "no open end" case can't happen for a flow (E.2.1: controls are never in a flow). | library N33 stays; pages Q5 shrinks to a plain action with several points (merged question 35). | should-fix |
| 3.35 | 01-13 N20-N29; converter N1-N10, Q1 | — | The converter's start, window, folder and Not Now are written twice. | Page 16 (converter) owns them; 01 keeps only when the window appears and its window rules (N12, N13, N20, N22, N26). | should-fix |
| 3.36 | library N34-N36; 06-08 N26-N30 | — | The Before box for an insert is written twice. | Page 16 (library) owns it; page 08 keeps the S64 and S132 changes and a cross-reference. | should-fix |
| 3.37 | model N33; 06-08 Q1 | — | model states that "current mode" is the running mode on an inherited path; 06-08 asks it. | One place, after merged question 13. | should-fix |

## 4. Changed statements that now contradict unchanged ones

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 4.1 | none (editor N19; 04-05 C30, C31 S37) | 06 S83, 09 S131, 05 S127 | Nobody changes 06 S83 (Logical Device page Undo: 50 steps, kept across profile loads, dropped on mode delete, Discard and a file read) or 09 S131 (OSC page Undo for every page change, including address and settings edits). The one list "belongs to the open profile: opening another profile starts with no steps" (04-05 C31). | Add both to merged question 20 and change them in the same batch. | blocker |
| 4.2 | none | 09 S12, S118, S130 | Unchanged: Add… opens the input "in the shared action pane"; "no action pane" with nothing selected; a new OSC input shows "No actions and Add Action (row, menu and pane)". The pane and Add Action go (pages, J). | Rewrite: Edit in Flow Editor and no pane. Add these to pages change 12. | blocker |
| 4.3 | none | 04 S32, 06 S84 | "close open action panes when another profile loads"; "close the action editor ... OK should go to the pane's own mode". | Reword for a box's settings dialog (04-05 C25 S29/S30 give the words). | should-fix |
| 4.4 | preview N29, N32; 01-13 N19 | 01 S161, S197 | Hint 3 ("two controls setting one output") is Health's Used twice (preview P1), while N32 and 01-13 N19 say the checker never repeats Health. | Merged question 42 (one owner for the rule). | should-fix |
| 4.5 | frame section 2; 04-05 C20; library Q5 | 05 S3 | Counts differ: 05 S3 says 29 built-in actions; the frame says 27 kinds (`actions/<kind>.rs`); the notes say "Plain actions (27)"; R15 says 31 forms; 04-05 writes "29 plus Wait". | The lead counts once, and every draft uses that number. | should-fix |
| 4.6 | 06-08; library; converter | 09 S129, S135, S158; 10 S69, S79, S82 | The drafts also change pages 09 and 10. Design section 6 and the README list only 01, 04, 05, 06, 08 and 13. | Add 09 and 10 to design section 6 and the README change list. | should-fix |
| 4.7 | converter | C2 (09 S158) | "When a Device Pack import or inserting a flow gives a box a new id, the pack's action-state rows follow". A flow carries no OSC rows. | Drop "or inserting a flow". | should-fix |
| 4.8 | 01-13 | Tests, N25 | "the existing one-time guard": there is none. `test/unit` has only `test_temporary_code.py`; converter P8 proposes one. | Drop the claim or take converter P8. | should-fix |
| 4.9 | library | C5 | Keeping 01 S53 keeps its existing word "tick" (`test_checkbox_words.py`). | Say "select" when S53 is touched. | should-fix |

## 5. Words against decision K or the glossary

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 5.1 | editor | C2 (04 S49 line) | "while a Run is going": "Run" used as a state. | "while the profile is running" (as 04-05 C9). | should-fix |
| 5.2 | editor N2, P1; preview N3 | — | "Running / Not running" at the menu bar's right end, "Not running · Preview". Glossary row 9: the status is Running / Stopped, and "Not Running" is rejected. Row 265 allows "Not running" only as the mode header. | Merged question 81. | should-fix |
| 5.3 | 04-05 | section 12 rows (04 S49; 05 S14-S34) | Notes paraphrases are put in quotes as the user's words ("the Flow window follows 04 S49 ...", "editing happens in the Flow window"), and "Flow window" is not a K word. | Quote only words the notes quote from the user; otherwise write "decided a)". | should-fix |
| 5.4 | 04-05 | C3, C12 | "open end" given a second meaning (1.23). | As 1.23. | should-fix |
| 5.5 | frame section 4; pages N5; 04-05 N5; notes J | — | The hover button is "Edit in Flow" in the frame and J's notes, and "Edit in Flow Editor" in pages and 04-05. | Merged question 84. | should-fix |
| 5.6 | converter N16, P2; 01-13 N27, glossary row | — | "Show in Folder" (picture 13) against the glossary's "Show Zip File". | Merged question 83. | should-fix |
| 5.7 | model N24; 04-05 N1; glossary row (01-13) | — | Wait's repeat words differ: "A set number of rounds" against "a number of rounds". Macro's own words are Single, Count, Toggle and Hold (06 S65). | One set in the glossary row (frame P6). | should-fix |
| 5.8 | 01-13 | glossary row "connection" | "(on screen, in Help, in the spec and in code)" against RB7 / BF-G13 (code types carry a qualifier). | "in code with a qualifier (`BoxConnection`)". | should-fix |

No draft uses "link", "wire", "Dry run" or "Flow Map Editor" for the new things. "wire" stays only for the Device Pack's existing word (06-08 S49), and "link" only in its Link… / Not linked sense (library N24).

## 6. Statements a person cannot check against the running program

| # | Draft | N or S | Problem | Fix | Level |
|---|---|---|---|---|---|
| 6.1 | model N4, N5, N36, N39, N40, N43; 04-05 C20 (05 S3, second half); converter N28, N32; 01-13 N25, N31; editor N42; 06-08 N13 (the queue); preview N25 ("reads the same chart") | — | Code structure, tests or process (one declaration per file, no second reader, a guard test, where the rate limit sits, the OT entry): nothing in the running program shows them. | Move them to section 7 (rule breaks), section 11 (tests) or the OT entry. Keep the visible effect as the statement, for example "a press with no editor open costs nothing extra", measured by `perf.latency`. | should-fix |
| 6.2 | editor | N34 | "Only the boxes in view are drawn": checkable only by a count. | Give a figure (boxes and frame rate on a named large fixture), or move it to tests. | should-fix |
| 6.3 | converter | N12 | "a temporary file, then a swap" is the method. | Keep the visible part ("a crash leaves each file whole, old or new"); put the method in section 6. | should-fix |
| 6.4 | pages, preview, editor, 04-05, 01-13 | headers | The end times they report (15:08, 15:10, 15:20) are later than their files were written (14:58-15:01); at 15:07 the clock hadn't reached them. | timings.md uses the file times or the lead's clock, not these. | should-fix |

---

## Questions for the user (merged, deduplicated)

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

---

## Proposals for the user (merged, deduplicated; none is in a statement)

Model and engine
1. Draw the loop-back connection in its own style, and show a red preview while a loop without a Wait box is being dragged (model P2, editor P7).
2. **Go back to: <box>** on the Wait box for the common one-box loop; it is still a connection in the file (model P4).
3. Label a mode test's false point "any other mode" (model P5).
4. Put Wait under **Logic and Timing**. model N41 already has it in a statement: take it out of N41 or approve it (model P3).
5. Wait's settings use Macro's exact repeat words, listed once in the glossary (frame P6).
6. While paused, run only the path to the box that keeps running, not the whole binding. This changes 06 S36 (D-06-PAUSE-UPSTREAM) (06-08 P1).
7. Draw the Logical Device route as a dashed connection to that control's binding, with the hop count on hover (06-08 P2).
8. Mark a box that ran again with "×3" or "round 3" (06-08 P3).
9. A fifth hint: two connections from one control reach one box (06-08 P4).

The editor
10. Merge consecutive moves of the same boxes into one Undo step (editor P2).
11. Show the Device Mapping Editor's whole Align and Distribute set (editor P3).
12. The menu rows for Edit, View, Insert and Help, each with its shortcut (editor P4).
13. Check the Claim gate on an Xbox path with a picture before the build (editor P5).
14. Mode gate words "current / not current" (editor P6).
15. Keep the 2-second fade fixed; a View option only if someone asks (editor P8).
16. No hint badge on the toolbar button (frame P3).
17. A one-click way to switch Fits off (frame P7).
18. Help and the glossary list the window's names once (Binding Flow Editor, Flow Editor, Edit in Flow Editor); never "Flow window" (frame P2).
19. One Undo step for a whole Tidy. editor N30 already says this, so nothing is left to decide (04-05 P5).
20. A new mode test starts on the mode shown on the bar (04-05 P6).

Pages and ways in
21. The hover picture says how many bindings there are and which are inherited (pages P1).
22. A click on the row's small path opens the editor (pages P2).
23. The toolbar tooltip "Binding Flow Editor: build bindings as boxes and connections, and watch them work", with the Bootstrap icon `diagram-3` (or `share`), checked in the font at build (pages P4, 01-13 P1).
24. A toolbar button for the Action Library (library P1; J decided none; pages P6 asks to confirm that).
25. A "Treat as" chip on the control's box (04-05 P2).
26. Rename the row menu's **Delete actions…** to **Clear binding…** (04-05 P3).
27. An **Insert ▸** submenu on the row menu, to add one box without opening the window (04-05 P8).
28. The row's small path lights while the profile is running (04-05 P7).
29. A shortcut (Ctrl+E) for **Edit in Flow Editor** (01-13 P2).
30. Health's **Open** on a loop line opens the Flow Editor (01-13 P7).
31. Extra Command Palette keywords (flow, connection, library) (01-13 P8).
32. The new Mapping items have no "…" (01-13 P9).
33. "Edit Button 3 in Flow Editor": the drafter advises against it (pages P5).

Library and flows
34. "Axis with a precision button" overlaps the Sensitivity window: keep it only if it does more, or replace it (library P4).
35. **Made by** on flows (library P5).
36. "Single actions" instead of "Plain actions" (library P6).
37. Find also searches the four texts (library P7).
38. A double-click on a row in the Library window inserts it (library P3).
39. The Library window remembers Show and Level, not Fits (01-13 P3).
40. `bindings.connect` and `bindings.disconnect` API calls for agents and the plugin Applier (01-13 P6).
41. Drop the Merge Axis and Dual Axis Deadzone pick lists; sharing is a drawn connection (04-05 P4; see question 10).

Preview and hints
42. **Ignore this hint**, kept on the box, with View › Show ignored hints (preview P2).
43. Mark "a box nothing reaches" only after a moment, not while it is being wired (preview P3).
44. The would-send list as a table with columns (preview P4).
45. The Preview word at the menu bar's right as the place to start it (preview P5; part of question 56).
46. Fewer "Preview" words if three feel like too many (preview P6).
47. A double-click on a Setup control presses it in Preview (preview P7).
48. "Next hint" on hover of "Hints: n" (04-05 P10).

The converter
49. The window's main sentence says that the files can't be opened until converted (frame P5).
50. Glossary rows for the converter's words (converter P1; 01-13's glossary rows already draft them).
51. Read the zip back before converting anything (converter P4).
52. Don't allow the zip inside the Old layout folder (converter P5).
53. Send the deleted folder to the Recycle Bin (converter P6).
54. A per-file "what changed" list in the report (converter P7).
55. A guard test for `ONE-TIME (OT-n)` comments, like `test_temporary_code.py` (converter P8; see 4.8).
56. A **Quit** choice next to Not Now (01-13 P10).
57. A History entry "Converted to the Binding Flow layout" (06-08 P6).
58. Check the Undo bar's wording for an insert once (06-08 P7).

Housekeeping (no behaviour)
59. Renumber page 05's two later S164s (04-05 P9).
60. The README gets page 16's row and counts at the merge (frame P10).
61. New type names carry a qualifier, such as `BoxConnection` (model P6; already frame BF-G13).
62. The window title follows S57; check it against the pictures (01-13 P4; finding 3.30).
63. A move makes no recovery copy by itself (frame P1; part of question 19).
64. One editor window (frame P8; question 30).
