# Stage 2 questions (56), readable version: ANSWERED

**ANSWERED by the user 2026-12-24 06:37: "all approved; Your Stage 2 questions (56), readable version", so every question takes its recommended option a).** This file is the record of exactly what was approved. Each question's source id is in its "Spec" / contract line; the checked list (2026-12-24-binding-flow-stage2-questions.md) numbers differently and is matched by contract id.

**How to answer:** "all as recommended", or by number (for example "12 b, 30 c, the rest as recommended").
The recommended option is always a). Each question says which spec statements it touches, and whether it changes one you approved.
These are drafts: only the first two groups (questions 8-19) have been through their accuracy check; the rest are being checked now. If a check later changes a question you've answered, I'll tell you which one and why.


## The Action Library's files

**1. What should a flow file (.gflow) keep its boxes in?**

   A flow file is how a saved flow is kept in the Action Library folder (one file per item of Mine and Imported) and how a flow is shared: Export Flow... writes one, Import Flow... or a drop from File Explorer reads one. Example: you save the Tempo box and two Map to vJoy boxes as "Short toggles, long repeats", export it and send the file to a friend. Nothing of it is built yet. The profile file is Extensible Markup Language (XML), version 17; a Device Pack holds its wires as JavaScript Object Notation (JSON) with each box as XML text. The file's layout is the hardest part of stage 2 to change later.

   - a) **(recommended)** XML, with each box written exactly as a version 17 profile writes it. In Notepad the file looks like a small profile: name, description, Level, numbered open ends, then the boxes (a built-in's file also holds its four texts after the boxes, never written by Export). The flow file shares the profile file's one reader and writer. Effort: none beyond contract A as drafted.
   - b) JSON, with each box inside as a piece of XML text, as a Device Pack does. In Notepad the boxes show as long escaped strings. Reader, writer, tests, sample file and the nine built-in flows' data files are written for JSON. Effort: no timing data; rough guess 3-8 min more for the store's writer.
   - c) A zip holding a small list of contents and the boxes. Notepad can't read it. Same parts as b) change, and the store gains a zip reader and writer. Effort: no timing data; rough guess 5-10 min more for the store's writer.

   *Why a):* it follows the profile layout the program already reads and writes, with no extra work.
   *Spec:* 16 S170, S180, S181, S182, S184, S186.

**2. How should a file in the Action Library folder say whether its item is in Mine or in Imported?**

   Mine and Imported are two of the four groups in the Action Library window's list. An item is in Mine when you saved it with Save as Flow... or made it with Duplicate to Mine, and in Imported when it came in through Import Flow... or a drop. Both kinds are files in one Action Library folder, which Show in Folder opens in File Explorer. Example: "Short toggles, long repeats" under Mine and "Toggle by mode" under Imported are both files in the same folder, and the program must know which group each belongs to. Not built yet.

   - a) **(recommended)** A small field inside each folder file naming Mine or Imported, never written into an exported file. A file you put in the folder by hand, with no such field, counts as Imported. You see one folder of .gflow files. The same folder-only part also holds the saved time that orders Mine and Imported. Effort: none beyond contract A as drafted.
   - b) Two subfolders, "mine" and "imported", inside the Action Library folder. You see two folders in File Explorer; a file put in by hand goes to whichever folder you chose. The store reads two folders, the field goes, and Move... carries both subfolders. Effort: no timing data; rough guess 3-8 min more for the store's writer. This may go against the approved "one .gflow file each in the Action Library folder" and "a folder of their own ... one file per item".

   *Why a):* it keeps one folder of files as the approved design says, with no extra work.
   *Spec:* 16 S170, S184; 10 S84.

**3. How should the files in the Action Library folder be named?**

   Show in Folder opens the Action Library folder in File Explorer, so you see the file names. Two items may share a name (the same name in Mine and Imported), Keep Both on Save makes "<name> (2)", and an Import whose name Imported or Mine already holds takes "(2)", "(3)". Example: you rename "Short toggles, long repeats" in Mine to "Gear toggle"; with a), its file becomes "Gear toggle.gflow". Not built yet. The Device Library already builds file names from names: characters Windows refuses become spaces, runs of spaces close up, spaces and dots at the end go, and the result is cut to 80 characters.

   - a) **(recommended)** Name the file from the item's name, renamed when the item is renamed, with the Device Library's rule, and " (2)", " (3)" before ".gflow" when a file of that name (compared without case) is already there. "Short / long press (copy)" becomes "Short long press (copy).gflow". You can recognise each file in File Explorer. Effort: none beyond contract A as drafted.
   - b) A random id as the file name, such as "3f2a9c1e-7b4d-4e10-9a55-0c8e2d6b1f47.gflow", made once; Rename changes only what is inside. You can't tell the files apart in File Explorer. The item's key and the naming rule change. Effort: no timing data; rough guess 3-8 min more for the store's writer.

   *Why a):* files stay recognisable in File Explorer, using a naming rule that already exists.
   *Spec:* 16 S170, S171, S172, S183, S186; 10 S57.

**4. Which mode names may a flow file hold?**

   When boxes are saved as a flow, their settings go with them. Some settings name modes: a Change Mode box's targets and a Condition's "current mode is ..." test. Example: you select a Change Mode box set to "Temporary: Landing" and a Map to vJoy box and use Save as Flow...; with a) the flow keeps "Landing", with b) the target is cleared and you pick it again after inserting. The mode lanes the boxes sat in are never kept either way. Two of the nine built-in flows, Mode shift and Cycle through modes, are built around a Change Mode box. Not built yet; the approved spec pulls two ways here.

   - a) **(recommended)** Keep every mode the boxes' own settings name, and drop only the mode lanes. If your profile lacks the mode, the box names a mode the Run ignores until you make it or pick another; its settings show the existing warning "Mode 'Landing' no longer exists. Pick another mode.", and the Before you insert box does not ask about it. Mode shift and Cycle through modes keep their modes. Effort: none beyond contract A as drafted.
   - b) Keep only the modes a Condition tests, and clear every Change Mode target when a flow is saved or exported. You must pick every Change Mode target after inserting; until then the box does nothing, shows "You haven't chosen a mode yet, so this action does nothing." and is listed in Health. Mode shift and Cycle through modes would ship with no modes, going against the starter-flow statement. The two mode flows are redrafted. Effort: no timing data; rough guess 3-8 min more for the store's writer, plus two drafts.

   *Why a):* it matches how the starter flows and the insert plan already expect Change Mode targets to travel.
   *Spec:* 16 S180, S184, S208, S209; 08 S64, S149; 05 S93. Changes a statement you approved: a) rewrites 16 S184's "no mode names except those a Condition tests" to also allow a Change Mode box's targets.

**5. What should a flow keep when one of its boxes tests another control on a stick?**

   A Condition box can test another control, for example "Button 5 of the T.16000M is held". Its settings hold that control and the stick's device id (the code Device Information shows, never the stick's name). Example: you save a Condition that tests Button 5 of your T.16000M and a friend with the same model inserts the flow; their stick may have a different device id (a Device Pack import rewrites its own stick's id for this reason). Not built yet. The approved words say "no controls, no device names", and the insert plan already lists "other devices".

   - a) **(recommended)** Keep the stick's device id in the box's settings; no name is ever written. Where no stick has that id, the box is inserted as saved and tests a stick that isn't there until you set the control again. Another device is not a reason to open the Before you insert box; when it opens for another reason, its plan lists "Uses another device: ...". Effort: none beyond contract A as drafted.
   - b) Clear the stick from such boxes when the flow is saved or exported. After inserting, the Condition tests nothing until you set the control again. Effort: no timing data; rough guess 3-8 min more for the store's writer.
   - c) Refuse Save as Flow for a selection that holds such a box, with a new reason, as it already refuses with "Select boxes first." You can't save that flow at all. Effort: no timing data; rough guess 5-10 min across contracts A and C.

   *Why a):* it keeps the box working on your own PC and needs no extra work; a) changes no words of the approved statement under contract A's reading.
   *Spec:* 16 S180, S184; 08 S64, S149 (a) goes against 16 S184 only if "no controls, no device names" is read as covering a tested control).

**6. What should Rename do when you type a name the same group already holds?**

   Rename... is on the menu of a Mine or Imported item in the Action Library window and the docked panel. Example: Mine holds "Short toggles, long repeats" and "Gear toggle", and you rename "Gear toggle" to "Short toggles, long repeats". Not built yet. The spec limits a name to one line of up to 40 characters, asks about a clash only on Save ("A flow called <name> is already in Mine." with Replace, Keep Both, Cancel), and gives an imported name the next free "(2)" without asking. The Device Library has no check for a name already used.

   - a) **(recommended)** Refuse the rename with the Save sentence, "A flow called Short toggles, long repeats is already in Mine." (or "... is already in Imported."), and change nothing; you pick another name. A built-in's name never counts. Names stay unique within Mine and within Imported (a file put in by hand, or added by Move..., can still repeat one). Effort: none beyond contract A as drafted.
   - b) Allow it, so Mine shows two rows called "Short toggles, long repeats". The control API (the way other programs and tests drive Gremlin) answers a call that names that row as bad arguments listing both keys. Effort: slightly less than a); no timing data.
   - c) Rename it to the next free name, "Short toggles, long repeats (2)", without asking, as Import does. Effort: 1-4 min more (timings.md: agent fix, Rust fixes without cargo).

   *Why a):* it reuses the approved clash sentence and keeps names unique in each group.
   *Spec:* 16 S171, S172, S183, S186, S210; 13 S124. Changes a statement you approved: a) and c) each add a rule to 16 S172; b) adds nothing.

**7. Are contract A's new sentences right?**

   These are messages you read in the Action Library window, the Import Flow... message and the program's log. Example: you drop three files onto the window and one was made by a newer version; the message says "Short toggles.gflow can't be imported: it was made by a newer version of the program." None of these sentences exists yet. The spec gives the form "<file> can't be imported: <reason>." and four reasons, but not their words. The table is contract A's part of the one words question that covers every group.

   | Where you read it | Contract A's words |
   |---|---|
   | Import message, reason 1 | "it isn't a flow file" |
   | Import message, reason 2 | "it is damaged" |
   | Import message, reason 3 | "it was made by a newer version of the program" |
   | Import message, reason 4 | "it uses an action this program doesn't have (<action>)" |
   | An item whose file was deleted by hand since the list was read | "That's no longer in the Action Library." |
   | Save or Rename with no name (through the control API) | "A flow needs a name." |
   | Log line for an unreadable folder file | "Action Library: <file> can't be read: <reason>; it is left out of the list." |
   | Rename to a name Imported already holds (only under question 6 a) | "A flow called <name> is already in Imported." |

   Existing words reused, so not new: "Built-in items are read-only.", "A flow called <name> is already in Mine.", "Only .gflow files can be added here.", the Device Library's Move... failure sentence, its can't-be-written sentence, and the program's existing plain reason for a file that can't be opened.

   - a) **(recommended)** As written in the table. Effort: none beyond contract A as drafted.
   - b) You word them; each is one line of program text, changed in one place. Effort: 1-4 min (timings.md: agent fix, Rust without cargo).

   *Why a):* the words follow the spec's own form and cost nothing extra.
   *Spec:* 16 S176, S178, S186, S187; 13 S179.

Not asked (already settled or for the lead): L-A1 flow file version number (for the lead, building choice); L-A2 where built-in flows are kept (for the lead, building choice); L-A3 who numbers open ends (for the lead, building choice); A-Q8 order of Mine and Imported (settled by 16 S154); A-Q6 how the window notices hand-placed files (settled by 16 S170, read again on focus); E-Q4 where a built-in's four texts live (answered by question 1's format).

---


## The Action Library window

**8. How should Rename... and Edit Description... work on a flow, in the Action Library window and in the docked panel?**

   A flow of your own (in Mine or Imported) can be renamed or given a new description from its right-click menu. For example, you right-click "Short toggles, long repeats" in Mine and pick Rename... to call it "Short toggles, long repeats (throttle)". The window has a details pane; the panel has only rows. Today none of this is built. The Device Library already does both in place, using the program's one shared Rename box.

   - a) **(recommended)** In place, as the Device Library does. In the window, Rename... (or F2) opens the shared Rename box on the name at the top of the details; Enter or a click away saves, Esc cancels, an empty name isn't saved. Edit Description... puts the cursor in the description. In the panel, Rename... opens the same box on the row, and Edit Description... opens the window on that item with its description ready to type. Effort: nothing extra.
   - b) A small Rename box and a small Edit Description box (one line of up to 40 characters, or a text area, with OK and Cancel), the same in the window and the panel. The program then has a second way to rename beside the shared Rename box. Effort: no figure in the source; rough guess 3-8 min more writing (timings.md: agent fix / feature).

   *Why a):* it matches the Device Library and the approved one-rename-box decision, with nothing extra to build.
   *Spec:* 16 S171, S172; 01 S135; 10 S73, S78. Linked: question 10 (under its b or c the panel part falls away) and question 12 (which box opens when the text is left out).

**9. Show in Folder is in a flow's menu, but the control API has no action for it; should one be added?**

   The menu of a flow in Mine or Imported (for example "Toggle by mode" in Imported) holds Show in Folder, which opens File Explorer on the Action Library folder where the flow's file is. Every menu row that does something must name a declared control API action, so tests and other programs can do what a click does; a guard test fails on a row without one. Today nothing is built, and the approved list of window actions has nine entries, none for Show in Folder.

   - a) **(recommended)** Add one action, "show in folder", that takes the row: a tenth window action. You see Show in Folder in the menu as approved. On a built-in it answers "A built-in has no file." (a built-in's menu doesn't show the row). Effort: nothing extra.
   - b) Leave Show in Folder out of the menu: a Mine or Imported item's menu holds six rows, and you open the folder in File Explorer by hand. One menu row and one action fewer. Effort: slightly less; rough guess under a minute.

   *Why a):* the menu stays as approved, and the Device Library and the Elite Dangerous plugin already have the same kind of action.
   *Spec:* 16 S171, S210; 13 S120, S127, S179. Changes 13 S179 and 16 S210, statements you approved. Linked: question 10 (under b) here the panel loses that row too).

**10. The docked panel's item menu has no actions in the spec for five of its rows; what should those rows do?**

   Right-clicking a row in the docked panel opens the same item menu as in the window: Use in Flow Editor, Duplicate to Mine, Rename..., Edit Description..., Export Flow..., Show in Folder and Delete.... For example, you right-click "Short toggles, long repeats" in the panel and pick Duplicate to Mine. Two rows (Use in Flow Editor, Export Flow...) already have actions under the editor. The other five (Duplicate to Mine, Rename..., Edit Description..., Show in Folder, Delete...) have none. Today the panel has no item menu.

   - a) **(recommended)** Add those five as the editor's own Action Library actions, each taking the row (Delete asks first). You use the panel's menu in place, as in the window. Effort: nothing extra (five more actions).
   - b) Those five rows open the Action Library window with that item selected, and you pick the same item again there (for Delete, the window asks). The window comes up first, then you do the work in it. No new actions. Effort: no figure in the source; rough guess 1-4 min of rework (timings.md: Sonnet non-cargo fixes).
   - c) The panel's menu holds only Use in Flow Editor and Export Flow...; the other five are only in the window. A shorter menu, no new actions. Also changes the Delete key in the panel. Effort: slightly less than a).

   *Why a):* it follows the approved menu, Delete-key and panel-actions statements; only the action list lacks the ids.
   *Spec:* 16 S171, S201, S210; 13 S176, S177, S178. Changes 13 S176, a statement you approved (c) also changes 16 S171 and S201). Linked: question 8 (its panel part applies only under a) here) and question 9 (under its b the panel loses Show in Folder too).

**11. When Level is set to Simple or Advanced, should the Plain actions still be listed?**

   Above the list, Level (Any, Simple, Advanced) narrows the list by the Simple or Advanced tag each flow carries. For example, you pick Level: Simple to see Toggle on press, Short / long press and the other simple flows. Plain actions (one row per kind of action, 27 today) have no Simple or Advanced tag. Today nothing is built, and the spec doesn't say what Level does to Plain actions.

   - a) **(recommended)** Level narrows the flows only; Plain actions stay listed whatever Level is picked, and Show (All, Actions, Flows) decides whether they show. With Level: Simple you see Plain actions (27) and the simple flows. Effort: as drafted.
   - b) Simple or Advanced hides every Plain action, so picking a Level shows flows only. One rule in the list builder and its test. Effort: the same; rough guess under a minute of difference.

   *Why a):* Plain actions carry no tag, so Level has nothing to say about them, and Show already controls them.
   *Spec:* 16 S152, S154, S156, S168. Linked: none.

**12. May the window's rename, describe, export and import actions be run without the name, text or file?**

   Tests and other programs (gremlin-ctl, the MCP server, plugins) drive the window through the control API. A click on Rename... has no new name yet; it opens the Rename box. The question is whether the action behind it may be called without the name (then it opens the same box) or must always be given one. The same holds for Edit Description... (the text), Export Flow... (the file) and Import Flow... (the file). The editor's own save, import and export already allow leaving the argument out.

   - a) **(recommended)** The name, text and file may be left out. Left out, the same box opens as on a click (Rename box, description, Windows Save box, Windows Open box); given, it is done at once with no box. A click and the control API run one function. Effort: as drafted.
   - b) They are required: a call without them is refused for bad arguments, and the click opens its box by a separate way, so the menu row and its action are no longer one function. This goes against the approved rule that an action runs what the click runs, unless each of the four rows gets a second action that only opens its box (four more ids). Effort: no figure in the source; rough guess 1-4 min of rework (timings.md: Sonnet non-cargo fixes).

   *Why a):* it keeps one function for click and API, as already approved, and matches the editor's own actions.
   *Spec:* 13 S119, S122, S127, S178, S179; 16 S210. Changes 13 S179, a statement you approved (the four arguments marked as optional). Linked: question 8 (which box opens when the text is left out); contract C owns the Save and Open boxes.

**13. Should the Plain actions group start closed in stage 2 (panel and window), as the spec and both approved pictures show, or open as the Stage 1 panel shows it?**

   The Plain actions group has one row per kind of action (27 today; fewer when Fits narrows them). In Stage 1 the docked panel shows only this group, open. In stage 2 the panel gains Built-in flows, Mine and Imported, and the new window lists the same four groups. Today the Stage 1 panel opens the group at first; a click folds it, and that isn't kept. The approved spec and pictures 09 and 11 show it closed at first with the others open. The contract's own pick was to keep it open.

   - a) **(recommended)** Closed at first in both the panel and the window, as the spec and pictures 09 and 11 show; Built-in flows, Mine and Imported start open. You see "Plain actions (27)" folded at the top and the flows under it; one click opens it. Differs from the contract as written: one value in the list builder and its two open-state tests change. Effort: rough guess 1-4 min (timings.md: Sonnet non-cargo fixes).
   - b) **(contract's pick)** Open at first in both, as the contract is written (the Stage 1 behaviour). You see up to 27 rows first and scroll past them to the flows. Differs from pictures 09 and 11. Effort: nothing extra.
   - c) Open at first in the panel only (as in Stage 1), closed in the window. The list builder gets a start value per place, plus tests. Differs from picture 09. Effort: rough guess 1-4 min (timings.md: Sonnet non-cargo fixes).

   *Why a):* it follows the approved statements and both pictures, and the window has no Stage 1 behaviour to keep. The contract's own pick was b), so the lead should confirm this reversal.
   *Spec:* 16 S154, S157. a) changes no statement; b) changes 16 S154 and, through it, S157 (statements you approved); c) changes 16 S157. Linked: none.

Not asked (already settled or for the lead): B-Q1 (one list builder for window and panel; for the lead, you see no difference), B-Q2 (how How it flows is drawn; for the lead, no visible difference), B-Q4 (where Show and Level are remembered; settled by 01 S262, Search's own setting), the plan study's group B question 5 (what Find matches for a Plain action; settled by 16 S153), B-Q10 (order of Mine and Imported; decided by the lead from 16 S154, newest first), A-Q6 (how the window notices files added by hand; settled by 16 S170, reads the folder again on focus), B-Q9 (the new sentences; merged into the one words question, not asked here).

---


## Save as Flow, Import and Export

**14. Should a flow's open ends be numbered by where their boxes are drawn on the chart now, moved or not?**

   When you save selected boxes as a flow, every connection coming in from outside becomes an open end, numbered 1, 2, and so on. Dropping the flow onto a control connects open end 1 to that control. Example: Tempo (on Button 3's path) and the Condition (on Button 2's path) are both selected; the Condition is drawn lower. Today a box you never moved has no saved place, and saved places of different bindings can't be compared. Save as Flow is not built yet.

   - a) **(recommended)** Number by where the box each open end leads into is drawn now; two ends into one box go top down by where their connections came from. Tempo, drawn higher, is open end 1. Effort: none extra.
   - b) Number by saved places only; boxes you never moved come after the moved ones, in layout order. Open end 1 may then sit on a box drawn lower or further right than open end 2. Effort: rough guess, a few minutes more of writing.

   *Why a):* the numbers match the chart you saved from and the numbers in How it flows.
   *Spec:* 16 S180 (user-approved, question 46 a). a) adds one sentence to it; b) changes it, because the ends would no longer always run "from the left of the chart to the right".

**15. Should the Save as Flow box say anything about controls you selected along with the boxes?**

   You can select a control's box (for example "T.16000M · Button 3") together with boxes. Controls are never part of a flow, so Save as Flow leaves the control out, and its connection into the first box still becomes an open end. The note box says "1 open end: where the connection into Tempo came from (Button 3's Claim)..." either way. Not built yet.

   - a) **(recommended)** Leave them out with no word. The note shows only the lines the spec gives. Effort: none extra.
   - b) Add a line: "1 control you selected isn't part of a flow." ("2 controls you selected aren't part of a flow." for more). Effort: rough guess, a few minutes.

   *Why a):* the spec already says controls are never part of a flow, so nothing needs adding.
   *Spec:* 16 S177, S181 (user-approved). b) changes S181, because it adds a line to the note.

**16. Should Name start with the first selected box's name however the Save as Flow box is opened, with "first" meaning the leftmost box (then the topmost)?**

   The box opens from File › Save as Flow..., the chart's right-click menu, the Mine heading's menu in the docked panel, and by dropping selected boxes onto Mine. Example: with Tempo, Smart Toggle, Map to vJoy, Map to Keyboard and Wait selected, Name starts as "Tempo" every way, and you type over it. "First" can't mean click order: a band drag and Select All keep no order, so the leftmost box, then the topmost, is used.

   - a) **(recommended)** Name starts with the first box's name from all four ways in. The box is the same every way. Effort: none extra.
   - b) Name starts empty from the menus and is filled only by the drop on Mine. The drop then opens the box differently from its menu row. Effort: rough guess, a few minutes.

   *Why a):* a drag is meant to be the same action as its button.
   *Spec:* 16 S178, S205; 13 S180 (user-approved). Both options add one sentence to S178; a) also gives S205's "first" its meaning.

**17. Are the new words of the Save as Flow note and the Import message right?**

   The spec gives the note's sentence for one open end only; more cases need words. Example: select Tempo and Wait but not Map to Keyboard between them. Tempo's open end comes from Button 3's Claim and Wait's from Map to Keyboard, so the note needs a sentence for two open ends. None of these words is in the program yet.

   - a) **(recommended)** All as written, in six places. Effort: none extra.
     - Several open ends: "2 open ends: where the connections into Tempo (Button 3's Claim) and into Wait (Map to Keyboard) came from."
     - No open end: "No open ends: nothing comes into these boxes from outside."
     - "(where)" for a control's path is its Claim gate, or its Mode gate when the path has no Claim gate (Xbox-only outputs); never the Pause gate. For a box you didn't select, its name, with the point if it has several: "Tempo (long)".
     - Counts: "1 open end", "2 open ends"; "1 connection to boxes you didn't select isn't kept." and "2 connections to boxes you didn't select aren't kept."
     - Import message, file of another kind: "x.zip: Only .gflow files can be added here.", one line per file, in the same message as the "<file> can't be imported: <reason>." lines.
     - Windows file boxes: titles "Import Flow" and "Export Flow"; file type "Flow files (*.gflow)".
   - b) Several open ends as one line each: "Open end 1: where the connection into Tempo came from (Button 3's Claim)." Can be combined with a) for the other rows. Effort: rough guess, a few minutes.
   - c) Name a control's path by the control only, "(Button 3)", and an unselected box by its name only, "(Tempo)". Can be combined with a) or b). Effort: rough guess, a few minutes.
   - d) You word them. Effort: rough guess, a few minutes once the words are given.

   *Why a):* it covers every case the note and message need, in the spec's own style.
   *Spec:* 16 S181, S186, S187 and picture 10 (user-approved). a) and b) change S181's one-sentence form; c) changes picture 10's "(Button 3's Claim)".

**18. Where should the Windows Open box of Import Flow... and the Save box of Export Flow... start?**

   Export Flow... opens the Save box with "<name>.gflow"; Import Flow... opens the Open box for .gflow files, where you can pick several. Example: you export to D:\Flows, then choose Import Flow.... Today every file box starts in the last folder used for its kind of file, remembered between sessions. The "exports" folder is shared by the Device Mapping Editor's PNG, JPG and PDF exports and by the Convert Files zip. Not built yet.

   - a) **(recommended)** A new remembered folder for flow files, shared by Import and Export in the docked panel and the Action Library window. The Open box starts in D:\Flows. Effort: none extra.
   - b) Use the folder already remembered for exports for both boxes. The Open box may start where a picture or PDF was last saved. Effort: none extra.

   *Why a):* flow files stay together instead of sharing a folder with pictures and PDFs.
   *Spec:* 16 S184, S185; 01 S143 (user decision 2026-10-09). a) changes 01 S143 by adding flow files to its list of kinds; b) changes no statement.

**19. When Save as Flow asks "A flow called <name> is already in Mine.", should Cancel take you back to the Save as Flow box with what you typed?**

   You choose Save with a name Mine already holds, and the program asks with Replace, Keep Both and Cancel. Example: Mine has "Tempo"; you typed Name "Tempo", a two-line Description and Simple, then decide on "Tempo short or long" and choose Cancel. Not built yet. The nearest question today, the template name clash in the Device Mapping Editor, closes everything on Cancel. The Windows Save box returns to the Save box on No.

   - a) **(recommended)** Cancel goes back to the Save as Flow box with Name, Description and Level as you left them; nothing is saved. Effort: none extra.
   - b) Cancel closes both boxes and nothing is saved; you open Save as Flow again and retype everything. Effort: rough guess, a few minutes.

   *Why a):* you can fix the name without losing what you typed, as the Windows Save box does.
   *Spec:* 16 S183; 01 S140 (user-approved). Both options add one sentence to S183 about Cancel.

Not asked (already settled or for the lead): Mine's order (the spec's S154 answers it); where Import and Export do their file work (decided in the Action Library store design); A-Q6, D-Q10, B-Q4, E-Q4 (settled in other contracts); the lead's five points (Keep Both's control-API answer name, one file per control-API import, which key a docked-panel drop uses, the box-drag owner, and Save with a name clash and no box open); and eight readings the contract takes without asking.

---


## Inserting a flow, and the drags

**20. How should one Undo take back the modes, Logical Device inputs and OSC inputs and targets that an insert made?**

   When a flow is inserted, the Before you insert box can create things the flow needs: a missing mode, and Logical Device inputs, OSC (Open Sound Control) inputs and OSC targets (each with a Create checkbox). Example: "Toggle by mode" is dropped on the T.16000M Button 4 box and the box creates the mode Landing; one Ctrl+Z should take back the boxes, the connection and the mode. Today the profile's one Undo list keeps boxes, bindings and connections, but not the list of modes. Logical Device and OSC inputs live in their own files, outside the profile.

   - a) **(recommended)** The step itself remembers the modes the insert made, and the Logical Device and OSC inputs and targets ride along as a second part of the same step, put back by their own owners (as the binding pages' layout part is today). Ctrl+Z once takes back all of it; Redo puts it all back. Effort: none beyond the contract as drafted; no time given.
   - b) The Undo record learns the modes only. Logical Device and OSC inputs and targets the insert made stay after Undo; the person removes them by hand. Then the box's line "One Undo takes the whole insert back." is untrue whenever such an input was made. Effort: less than a), about 1-4 min (timings.md: Agent fix / feature / docs).
   - c) A two-part step: boxes in one record, everything else in a second record, played back together. Looks the same as a) on screen; a second kind of step to write and test. Effort: about 10-16 min more (timings.md: "Opus new shared owner or feature").

   *Why a):* it keeps the promise of one Undo for the whole insert at no extra cost beyond the contract.
   *Spec:* 16 S88, S196, S198; 09 S200 (b) changes a statement you approved, and the closing line of 16 S197). Linked: 21, 27 (whether a target is ever in the second part). Upstream has no Undo list, so nothing to compare.

**21. Should every Undo step remember the modes it made, or only an insert's step?**

   This is the change behind question 20 a). For Undo to take back a mode the Before box made, either only the insert's own step remembers the modes it made, or every step remembers the profile's list of modes. Example: a later feature that adds a mode while editing a binding would have that mode removed by Ctrl+Z under b), and kept under a). Today no step in the one Undo list makes a mode, and no step holds modes.

   - a) **(recommended)** Keep today's behaviour for every other step: only the step "Insert <name>" remembers the modes it made, and Undo takes back just those (when nothing names them by then; a renamed mode still goes). A pin test keeps other steps as they are. Effort: the contract's plan.
   - b) Every step remembers the list of modes: Undo removes any mode any step made. Nothing visible changes today; later features get it without being asked; every step's record is a little larger. Effort: about the same as a) (no timing data yet; rough guess).

   *Why a):* nothing changes for other steps, and the spec only speaks of the insert.
   *Spec:* 16 S88, S198. Matters only under 20 a) or c). Upstream has no Undo list.

**22. How should a row of the Action Library be dragged, inside the Binding Flow Editor and from one window to another?**

   Each row of the Action Library window and of the editor's docked panel has a drag handle. Dropped on empty chart it inserts there; on a control's box it inserts and connects; on a control's row on a binding page in the main window the editor opens at that control with the item inserted. Example: dragging "Short / long press" from the Action Library window onto the T.16000M Button 4 row on Device Bindings. Today the docked panel drags Plain actions with a drag that stays inside the editor (a Stage 1 choice so no Windows drag could stall the program; a test pins it). The Library window and the page-row drop are not built, and the program shows no system drag today. A system drag can only be checked by hand in the built program.

   - a) **(recommended)** One system drag for every library-row drag (from the panel and the window, onto the chart, a control's box or a page row), carrying the item as a data type only this program reads. The same drag everywhere, with a highlight where it can land and a no-drop cursor elsewhere. The Stage 1 panel drag and its test are replaced; the drag is checked by hand. Effort: the contract's plan.
   - b) Two kinds of drag: in-window stays inside the editor, and only the Library window's rows use a system drag. A panel row then cannot be dropped on a page row, and dragging selected boxes onto Mine reaches only the panel's Mine heading. Narrows approved statements. Effort: one more agent job, 3-8 min (timings.md: Agent fix / feature / docs).
   - c) No drag between windows: no drop on a page row, and selected boxes can be dropped only on the panel's Mine heading. Changes approved statements. Effort: less than a).

   *Why a):* one consistent drag everywhere, as the spec says between windows.
   *Spec:* 16 S145, S200, S202, S203, S205, S207; 13 S164; gap BF-W2-13. b) narrows 16 S145, S205, S207; c) changes 16 S145, S202, S205, S207 and 13 S164 (all approved). Linked: 23. Upstream: develop drags rows only inside the main window; neither release has an Action Library.

**23. When a library item is dropped on a binding page's row, how should the page hand it to the Binding Flow Editor?**

   Dropping a library row onto a control's row on a binding page (Device Bindings, Keyboard, Logical Device or OSC) opens the editor at that control, in the mode the page shows, with the item inserted and connected (through the Before you insert box when a choice is needed). Example: "Toggle by mode" dropped on the T.16000M Button 4 row while Device Bindings shows Default. Today each page has one Insert action for its rows, whose item is always the tag of a kind of action; a library item's name is not taken. Not built yet.

   - a) **(recommended)** The page's own Insert action tells a kind from a library item by an exact kind tag; a library item opens the editor at that control and runs the editor's own insert. A script or test gets the editor's answer, including "asked" when the Before box opened. Rare edge: a flow named exactly like a kind's tag would be taken as the kind. Effort: the contract's plan.
   - b) The page asks the main window to open the editor, and the editor inserts on its own, outside the page's action. Same on screen; for scripts and tests the page's action answers before the Before box's question or a refusal is known. Goes against an approved statement. Effort: about the same (no timing data yet; rough guess).

   *Why a):* the page action answers the editor's refusals itself, as approved.
   *Spec:* 13 S125, S164; 16 S145, S146, S189, S207 (b goes against 13 S164, approved). Linked: 22; contract E's tests follow this answer. Upstream has nothing for this.

**24. When the Binding Flow Editor shows everything, which mode's lane does a dropped flow go into?**

   With View, Show Everything, the chart has one lane per mode (for example Default and Combat). A flow goes in the lane where it is dropped, and Use in Flow Editor places it in the current mode's lane (the mode the status bar shows). A drop point can be outside every lane. Example: "Short / long press" dropped below the Combat lane. Today a Plain action already goes in the lane under the drop point; with none under it, it connects to the control when one control is shown, and otherwise goes in the status bar's mode's lane. For flows it is not built yet.

   - a) **(recommended)** The lane under the drop point; with none under it, the mode the status bar shows. This is Stage 1's rule for Plain actions, used for flows. No spec change. Effort: one rule in the contract's editor insert.
   - b) Always the status bar's mode, wherever the flow is dropped. Changes an approved statement ("where it is dropped"). Effort: the same.

   *Why a):* it is the approved wording and Stage 1's existing rule.
   *Spec:* 16 S189, S191 (b changes S191, approved). No linked questions.

**25. Where should a flow's boxes land when the flow is connected to a control?**

   A flow keeps its boxes' places relative to each other. Dropped on empty chart, its top left goes where it was dropped. Dropped on a control's box (or inserted with Use in Flow Editor while one control is shown, or dropped on a page row), the drop point is the control's box itself. Example: "Short / long press" (three boxes) dropped onto the T.16000M Button 4 box. Today, for a Plain action, a box with no place is laid out left to right from the control; flows are not built yet. The approved words say the flow lands in its saved shape with its top left where it was dropped.

   - a) **(recommended)** The box the control connects to is laid out where a new box after that control goes (as a Plain action is today), and the other boxes keep their saved distances from it. The flow lands right of the control in its saved shape. Effort: the contract's plan.
   - b) Every saved place is dropped for a connected insert and the chart lays out every box. The saved shape is lost; a flow dropped on empty chart keeps its shape. Effort: the same or less.
   - c) The top left at the drop point itself (on the control's box), the rest by their saved places, as the approved words read. The first box covers the control until moved. Effort: the same.

   *Why a):* the flow stays readable beside the control and keeps its shape.
   *Spec:* 16 S99, S189, S191, S192. a) and b) change 16 S191 (approved): for a connected insert the top left is not where it was dropped. No linked questions.

**26. What may a control from the Setup tree be dropped on?**

   Dragging a control from the editor's left-hand Setup tree onto an open end makes the connection; dropped on empty chart it does nothing. After an insert the profile keeps no open end of its own: an open end nobody connected is the left-hand point of a box nothing reaches. Example: after inserting "Short / long press" on empty chart, dragging T.16000M Button 2 from the Setup tree onto the flow's first box. Not built yet: the Setup tree has no drag. Approved picture 09's Setup panel ends with "Drag a control onto the chart or onto an open end.", though the spec says a drop on empty chart does nothing.

   - a) **(recommended)** Any box's left-hand point, where connections come in; the Setup panel's line becomes "Drag a control onto an open end or a box's input." The refusals stay: a control that doesn't fit, and a loop without a Wait box. Adds to approved statements (any box, not only an open end) and changes picture 09's line (words go to the merged words question). Effort: the contract's plan.
   - b) Only the left-hand point of a box nothing reaches; a box with a connection already coming in shows the no-drop cursor. Keeps the spec's words; picture 09's line still loses "onto the chart". Effort: the same.
   - c) Keep each open end in the profile file as a new part of the box, so only those take the drop, even after something else connects. A profile file addition, read by other groups too; the box would get two new parts if another question's option is also chosen. Effort: one or two more agent jobs, about 1-4 min each (timings.md: Agent fix / feature / docs), plus tests in the batch build.

   *Why a):* a control can be connected to any box in one drag, matching the concept picture.
   *Spec:* 16 S63, S193, S204; 13 S172; decision 18. Upstream's profile file has no boxes or connections, so nothing to compare.

**27. What should happen to an OSC target that a flow's Send OSC box names and this profile lacks?**

   A Send OSC box sends to an OSC target (another program at a network address and port that OSC's file keeps). A flow keeps only its boxes, and the box holds the target's name and the message's OSC address, not the network address or port. The spec offers a Create checkbox for a missing target. Example: a flow made on another PC sends to the target "Mixer"; this PC's OSC page has no Mixer. Not built yet; for a Device Pack the program already lists such a target with "Send OSC goes to a target that isn't here, so it does nothing until you choose another: Mixer."

   - a) **(recommended)** The flow file also keeps the network address and port of each OSC target its boxes name; Save as Flow fills them in, and Create makes the target on insert. A flow exported with Export Flow... carries those addresses and ports to whoever gets the file. Effort: about 1-4 min of Rust in each of two groups (timings.md: Agent fix / feature / docs).
   - b) No Create for targets: the Before box says the target can't come with the flow (Device Pack's words), and the Send OSC box shows red until another target is picked. Changes approved statements (no Create checkbox for an OSC target). Effort: less than a).
   - c) Create makes a target with that name and no address, to be filled in on the OSC page. It sends nowhere until filled in. Effort: about the same as a) for the insert, nothing for the flow file groups.

   *Why a):* the created target works at once.
   *Spec:* 16 S194, S197; 09 S200; 08 S149 (b changes S197, 09 S200 and 08 S149, approved). Linked: flow file layout question, 20, 31. Upstream has no OSC.

**28. How should scripts and tests answer the Before you insert box through the control API?**

   The control API (the way scripts and the program's own tests drive the program) has one insert action. When the item needs a choice, the call answers "asked" and the Before box opens; a test then answers with the box's own actions, or the call gives the choice at once with sendTo (a vJoy device) and create (make the missing mode). Example: a test inserts "Toggle by mode" (sends to vJoy 4, tests the mode Landing) and wants vJoy 1 and Landing created in one call. Not built yet; Stage 1's insert takes only a Plain action's name and a place, and the API has no type for a list of pairs.

   - a) **(recommended)** sendTo as text such as "vJoy 4=vJoy 1" (several pairs joined by commas), create as one on/off switch for every Create checkbox (modes, Logical Device inputs, OSC inputs and targets), and four box actions: Send them to, Create, Insert, Cancel. One call can answer any Before box. Changes an approved statement (sendTo becomes pairs; create covers every checkbox). Five new actions in all. Effort: the contract's plan.
   - b) sendTo as one vJoy for every output asked about, create for modes only, plus the same four box actions. Keeps the approved words; a flow needing two different vJoys or a Logical Device input is answered through the box's actions. Effort: the same.
   - c) No choice arguments: tests always answer through the four box actions. Changes an approved statement (sendTo and create go). Effort: a little less.

   *Why a):* one call can answer any Before box.
   *Spec:* 13 S121, S177; 16 S210; gap BF-W2-7 (a, b and c change 13 S177, approved). Linked: 29. Upstream has no control API.

**29. What should the control API answer when an insert names an item that doesn't exist?**

   The insert takes the item by its shown name or its key. A script or test can pass a name no row has, for example "Toggle by mood"; someone using the mouse never meets this. Today the answer is "not run" with the reason "No Plain action is named Toggle by mood.", shown in the editor's status bar (no test reads that sentence). The spec says a name that matches no row is not_found, and names the Action Library's rows by that rule.

   - a) **(recommended)** (contract's b) not_found, as the spec says, with a sentence such as "Nothing in the Action Library is called Toggle by mood." (new words, for the merged words question). Changes Stage 1's answer, which today differs from the spec. Effort: about the same as b) (no timing data yet).
   - b) Keep Stage 1's "not run" with the reason "No Plain action is named <name>." (with flows in the list the sentence would need "item"). Goes against approved statements. Effort: the revised contract's plan.

   *Why a):* the spec decides it, and a difference between code and spec is fixed in the code.
   *Spec:* 13 S124, S176, S177; 16 S210 (b goes against 13 S124 and 16 S210, approved). Linked: 28. Upstream has no control API.

**30. Which actions count as "already using" a vJoy output when a flow is inserted?**

   The Before you insert box warns when the flow sends to an output another action already sends to: "Other actions of this profile use vJoy 1 too, so two inputs may press the same button." That warning alone opens the box. Example: "Short / long press" sends to vJoy 1 Button 1; in Default, T.16000M Button 3 already sends to vJoy 1 Button 1; the flow is dropped in Combat. Today the program's one "used" rule (used by the Auto Mapping Tool and a new Map to vJoy) counts bindings saved in one mode only; bindings a child mode inherits are not counted. The spec says "other actions of this profile".

   - a) **(recommended)** (contract's b) Every mode of the profile, as the spec says. The box opens whenever any action anywhere in the profile sends to that output, even in a mode never active at the same time. The one "used" rule is run for each mode. Effort: about the same as b) (no timing data yet; rough guess).
   - b) (contract's a) The mode the flow is dropped into and the modes it inherits from. The box opens only when a clash can happen in that mode. Changes approved statements ("this profile" becomes "this mode"); the "used" rule is extended to inherited bindings. Effort: about 1-4 min more of Rust (timings.md: Agent fix / feature / docs).
   - c) Only the mode the flow is dropped into, as the rule counts today. Changes the same statements, and a clash with a parent mode's binding is not warned about. Effort: the least.

   *Why a):* it is what the approved spec says.
   *Spec:* 16 S194, S195; 08 S149; 05 S115 (b and c change 16 S195 and 08 S149, approved). Linked: starter flows' vJoy buttons question; under a) a second starter naming vJoy 1 Button 1 opens the box in any mode. Upstream: develop's Auto Mapper counts the chosen mode only; Release 13 has none.

**31. Which missing things should a box show in red on the chart after an insert?**

   After an insert, a box can name something this profile or PC lacks. The spec says a Condition testing a mode the person chose not to create should stay and show red, and keys, network addresses and sounds arrive without a question, "red where it names something this PC lacks". Example: "Toggle by mode" inserted with Create the mode that is missing here cleared; its Condition box tests Landing, which the profile lacks. Today the chart marks a box red only when its output can't be sent (built in Stage 1); a loop gets an amber mark, and a box shows one mark at a time. The spec gives no words for the red reasons.

   - a) **(recommended)** Red, with a one-line reason on the box, for a missing tested mode, Logical Device input, OSC input, OSC target and sound file (the five reasons go to the merged words question). On the chart only; Health keeps counting outputs only. The contract proposes no mark for a key or network address and doesn't say why, although the spec names them. A box has one mark today, so the lead sets which shows when it has two. Effort: the contract's plan.
   - b) Only the tested mode is red, nothing else yet. Changes an approved statement ("red where it names something this PC lacks"). Effort: less than a).

   *Why a):* it covers what the approved spec lists as missing.
   *Spec:* 16 S195, S196, S197; 01 S273 (b changes 16 S197, approved). Linked: 20, 27, and the merged words question.

Not asked (already settled or for the lead): D-Q1 (how the check for a flow is built: a technical design choice for the lead), D-Q10 (settled by 09 S200: files changed in memory, marked `*`, saved with the next save), A-Q8 (settled by 16 S154: Mine's order, newest first), and the other questions removed by the cross-check (B-Q10, A-Q6, B-Q4, E-Q4: belong to other contracts).

---


## The starter set of flows

**32. What should happen if a starter flow can't be made from the program's actions the way its name suggests?**

   The Action Library will hold nine ready-made flows. You drag one onto a control and get copies of its boxes connected to it. Each may use only the actions the program already has, plus Wait. Most names match an action directly, but Throttle detents (keep the axis going to vJoy 1 and hold a button in a zone), Two-stage trigger and Hold to repeat a key need more thought. None of the nine exists yet; you see a picture of each before it is built.

   - a) **(recommended)** The lead builds the closest flow the existing actions allow, and its picture says plainly what it does (for example "one zone" if Throttle detents can hold a button in only one zone). You judge it in the picture. Approving a picture that falls short of its name accepts it against its words; renaming it (for example "Throttle detent (idle)") would change an approved name, and the picture would ask you. Effort: none beyond the plan.
   - b) Leave any flow that can't be built as named out of stage 2, to be added later. You would see fewer than nine rows under Built-in flows. Effort: less than the plan.
   - c) Add a new action for it. You would see a new kind of action in the Add Action list, the Insert menu and Plain actions (28 instead of 27). It is a new feature outside stage 2's plan. Effort: one Opus feature agent, 10-16 min (timings.md "Agent fix / feature", nearest kind), plus the spec change, the batch build and your look at its form first.

   *Why a):* it keeps the plan and the approved wording, and you decide on a picture of what each flow really does.
   *Spec:* 16 S167, S208, S209, gap BF-G39 (answer 43). b) changes S208 (approved); c) changes S209 and 05 S3 (both approved), and the 27 count in 05 S191 and 16 S127.

**33. Which modes should the built-in flows Mode shift and Cycle through modes switch to?**

   Mode shift holds the profile in another mode while the button is held; Cycle through modes moves to the next mode on each press. A built-in flow can't know your mode names. Example: Mode shift names a mode called "Shift", and you drop it on Button 4 in a profile whose modes are Default and Landing. Today, a Change Mode box naming a missing mode shows no mark on the chart; its settings warn "Mode 'Shift' no longer exists. Pick another mode.", and at the Run the mode stays and the log says so. Every option needs question A-Q9 answered a).

   - a) **(recommended)** The boxes name example modes, and Settings you'll want to change tells you to make those modes or pick your own. The flow inserts with no question; on a profile without the modes it does nothing until you make them or change the box. Effort: none beyond the plan.
   - b) The same, and the Before you insert box also offers to make the missing modes, with a "Create the mode that is missing here" checkbox, selected at first. Needs one more rule in group D's check, with its test. Effort: no timing data; rough guess a small addition to one writer (3-8 min per agent), plus the spec change.
   - c) The two flows also test the mode with a Condition box, so the Before you insert box offers to make it. Each flow gets boxes it doesn't otherwise need: the Condition, plus a button-only box in front (nearest is a Wait at its shortest, 10 ms). Effort: drafting only.

   *Why a):* no extra rules or boxes, and the warning in the box tells you what to do.
   *Spec:* 16 S184, S194, S196, S208, S209; 08 S149; 05 S93. a) changes S184 through A-Q9 a); b) changes S194 and 08 S149 (both approved). a) meets S209 only on a profile that has the modes. If A-Q9 is answered b), none of a), b) or c) works as written, so ask the two side by side.

**34. What should "naming vJoy 1 and a button" mean for a starter flow whose output isn't a vJoy button?**

   The text of each starter flow says its output boxes name vJoy 1 and a button you are told to change. That fits the button flows: Toggle on press ends sending vJoy 1 button 1. It doesn't fit all nine: Axis curve sends an axis (vJoy 1's X axis, say), Throttle detents sends an axis and probably a button, Hold to repeat a key sends a key (F5 in picture 11), and the two mode flows send nothing to vJoy.

   - a) **(recommended)** vJoy 1 and whatever the output sends: an axis for the axis flows, a named key for Hold to repeat a key, the modes for the two mode flows. You would see Axis curve send to vJoy 1's X axis, with Settings you'll want to change telling you to change the axis. Effort: none beyond the plan.
   - b) Every starter flow also sends a vJoy 1 button, so the wording stays as it is. Axis curve, Hold to repeat a key and the two mode flows each carry an extra Map to vJoy box pressing a button they don't need; the mode flows also need a box in front, since a Change Mode box has nothing leaving it. Effort: drafting only.

   *Why a):* each flow does only what it is for, with no spare boxes.
   *Spec:* 16 S208, S209. a) changes S209 (approved): it would read "naming what they send (vJoy 1 and the button or axis, a key, or the modes)".

**35. What should Two-stage trigger do?**

   On many sticks the trigger has two stages, a first click part-way and a second at full pull, and Windows sees them as two buttons. The starter flow Two-stage trigger fits one button only and has one open end for your control. Example: you drop it on your trigger, Button 1. A stick whose trigger already shows two buttons needs no flow: each button can be bound on its own. Not built yet; a Tempo box set to "Activate on press" already presses its short point at once, its long point after the "Long-press threshold (sec)", and lets go of both at the release.

   - a) **(recommended)** One button, by time: stage 1 (vJoy 1 button 1) at the press, stage 2 (button 2) added when the button is held past a set time; letting go lets go of both. Settings you'll want to change names the time and the two buttons. Effort: none beyond drafting.
   - b) A Condition box tests a second button of the same stick, meant to make stage 2 follow the stick's own second stage. But a Condition acts only when the trigger's own press or release reaches it, so stage 2 would never be sent; you would also pick the second button after inserting, and a button-only box must come first. Needs question A-Q10 answered a). Effort: drafting, plus A-Q10.
   - c) You describe what it should do before the lead drafts it. That one draft waits for your words. Effort: none beyond drafting, after your words.

   *Why a):* it works with what the program has today and fits any one button.
   *Spec:* 16 S167, S208, S209. No approved statement changes.

**36. Should the approved Action Library picture (picture 11) be redrawn?**

   Picture 11 is the approved drawing of the Action Library window, with Hold to repeat a key selected. The stage 2 build is checked against it side by side before install. The window isn't built yet. The picture differs from the spec and program in four places: (1) it lists ten built-in flows (including Axis with a precision button) where nine ship; (2) its Hold to repeat a key chart has a connection that can't be made, so the real flow needs another shape; (3) its Wait box reads "200 ms · while held" where the glossary says "200 ms · Hold"; (4) its third button reads "Export..." where the program says "Export Flow...".

   - a) **(recommended)** Redraw picture 11 once the nine starter pictures are approved: the nine-flow list, the approved Hold to repeat a key chart, the glossary's Wait caption and "Export Flow...". You approve one new picture. Effort: no timing data; rough guess 5-10 min for the lead, plus your look.
   - b) Keep picture 11 as it is and list the four differences as expected at the compare. No new picture. Effort: none.

   *Why a):* the picture you compare against then matches what is built, so the compare shows real problems only.
   *Spec:* 16 S154, S163, S164, S208, S209. a) changes S209's picture note (approved).

**37. Which vJoy buttons should the starter flows send?**

   Every starter flow that sends to vJoy names vJoy 1. If all start at button 1, inserting a second starter into the same profile (say Double tap for a second button after Toggle on press) opens the Before you insert box with "Other actions of this profile use vJoy 1 too, so two inputs may press the same button." That box offers another vJoy, not another button, so you would change the button in the flow's Map to vJoy box afterwards. The same sentence already exists in the Device Library's Before you copy box.

   - a) **(recommended)** Every flow starts at button 1 (and button 2 where it needs two); the Before you insert box handles a clash. The first starter inserts with no question on a profile that doesn't already send to vJoy 1 button 1; a second one opens the box. Settings you'll want to change tells you to change the button. Effort: none beyond the plan.
   - b) Each flow has its own buttons (for example Toggle on press button 1, Short / long press buttons 2 and 3), so no two starters share one. Starters insert side by side with no question, though one can still clash with your own bindings, and a vJoy with too few buttons shows that output red. Needs the nine drafts' button numbers, their texts and tests. Effort: drafting only.

   *Why a):* the box already exists for exactly this clash, and no flow needs odd button numbers. How often the box opens depends on question D-Q11; the more often it opens, the more b) is worth.
   *Spec:* 16 S194, S195, S209; 08 S149. No approved statement changes.

Not asked (already settled or for the lead): E-Q1 (who drafts the nine flows and how pictures are made: for the lead, no change the person sees; the lead drafts and a script draws the picture from the same file); E-Q9 (merge in one piece or two: for the lead, only the merge plan changes); E-Q4 (where a built-in flow's four texts live: settled, contract A's file layout already holds them); A-Q8 (Mine's order: settled by 16 S154, newest first).

---


## Preview (Stage 3)

Preview is not built yet (Binding Flow stage 3). Every "today" fact below means "not built yet" unless it says otherwise.

**38. How should the Not in Preview line name the profile's script bindings?**

   Script bindings are the bindings a profile's user scripts add when they load. They don't run in Preview, so the Not in Preview line under the would-send list names them and the Preview bar counts them. Example: a script rig.py that binds T.16000M Button 9 in mode Default. Today a script's bindings exist only once the script has loaded, and scripts load only when the profile starts. The profile keeps just the list of script files. Loading scripts for Preview would run their code, which could really send something.

   - a) **(recommended)** Until this profile has run, the line names each script file ("Script: rig.py · its bindings aren't in Preview"). After a Run has loaded the scripts, it names each binding's control and mode ("Script binding: T.16000M · Button 9 · Mode Default"), kept in memory only, so after a restart it names the files again. No script code runs for Preview. Before a Run the bar can count only script files; that count's words are not set yet. Effort: the draft's own work, nothing extra.
   - b) Preview loads the scripts in a closed-off copy and shows each binding's control and mode at once. The scripts' code then runs every time Preview starts or rebuilds, and a script that presses a key on load would press it. Goes against the approved rule that nothing Preview does reaches a real output. Effort: no timing data yet; rough guess 30-60 min of agent work plus a review.
   - c) Script bindings are left off the line; the bar gives only how many there are (known only after a Run). Effort: 1-4 min less (timings.md: agent fix).

   *Why a):* it keeps the approved safety rule (nothing reaches a real output) and still tells the person what Preview is not showing.
   *Spec:* 16 S247, S249; 06 S103; page 16 answer 60. Changes a statement you approved (S247: with a), before a Run the line names script files, not each binding's control and mode).

**39. Should moving boxes or Tidy rebuild Preview?**

   While Preview is on, the profile is stopped and the person can keep editing in the Binding Flow Editor. Each edit rebuilds Preview, which lets go of every held control. Example: the person clicks Button 3's control box so it says "held (click to release)" and watches a Wait loop repeat F5, then drags a box aside or picks Arrange › Tidy Everything. Today moving boxes, Tidy, Align and Distribute are already marked as move-only steps that change nothing a press does. The approved text says "Each edit should rebuild Preview".

   - a) **(recommended)** Preview rebuilds on every edit the Run would see (boxes, connections, settings, modes, bindings). Moving boxes, Tidy, Align and Distribute don't rebuild it, so the person can tidy while Button 3 is held and the Wait loop keeps going. Effort: the draft's own work.
   - b) Preview rebuilds on every Undo step, moves included (the approved wording, word for word). Dragging a box lets go of Button 3 and ends the loop. Effort: none extra.

   *Why a):* a layout move changes nothing a press does, so it should not wipe the held controls.
   *Spec:* 16 S215, S253; 04 S49. Changes a statement you approved (S253: "Each edit should rebuild Preview" would read "Each edit that changes what runs should rebuild Preview").

**40. When you set a button's state by hand in Preview, should that also press the button?**

   In Preview a Condition box tests controls, for example "Button 5 held?". Beside it the editor shows a line like "T.16000M · Button 5 (set by hand): held" with a drop-down, so the person can try both sides of the Condition even if Button 5 isn't connected or the stick isn't plugged in. If Button 5 has bindings of its own, it matters whether choosing "held" also presses it. Today a button's Toggled on state flips only when it is pressed during a Run. Clicking a control box presses it, and clicking again releases it.

   - a) **(recommended)** Setting a state by hand changes only what the Condition reads (Pressed, or Toggled on when the Condition tests that). For a button or key it runs no bindings; clicking the control box (or the press action of the control API) is the way to press. An axis is the exception: its value also moves the axis, so its own bindings run, as the slider's do. Effort: the draft's own work.
   - b) Choosing "held" is a press: it runs Button 5's own bindings too, and Toggled on follows presses only, so a Toggled on test is set by pressing the right number of times. Goes against the approved rule that an edit lets go of held controls but keeps hand-set states: under b) the two are the same thing. Effort: 1-4 min less (timings.md: agent fix).
   - c) As a), plus a separate on/off choice for Toggled on, in the drop-down and as a new `switched` argument of the control API's set action. Changes the approved argument list and the drop-down's held / not held choices. Effort: 1-4 min more (timings.md: agent fix).

   *Why a):* the person can test each side of a Condition without side effects, and hand-set states survive edits as approved.
   *Spec:* 16 S226, S227, S228; 13 S181; 05 S161; 02 S41a. Options b) and c) change statements you approved (S253; S181 and S228).

**41. How should the control API name a hat direction to press in Preview?**

   In Preview the person can press a hat direction (for example T.16000M hat 1 pushed north) and set a hat's direction by hand beside a Condition. Other programs and the program's tests do the same through the control API, which names a control by its device and control text, such as "button 3" or "hat 1". A hat's control text has no direction in it. Today the profile names the directions north, north-east, east, south-east, south, south-west, west, north-west and center. The approved API text says nothing for a hat.

   - a) **(recommended)** The control text carries the direction: "hat 1 north" for press and release, and the set action takes a direction word ("north", "center") as its value for a hat. Nothing changes for the person clicking. Effort: the draft's own work.
   - b) Press and release get an optional `direction` argument; the set action takes a direction word as its value, as in a). Nothing changes for the person clicking. Changes the approved argument list. Effort: 1-4 min more (timings.md: agent fix).

   Neither option says how a click on a hat's control box picks the direction: no approved picture shows a hat in Preview (listed for the lead).

   *Why a):* it adds direction words without changing the approved argument names.
   *Spec:* 16 S226, S228; 13 S181. Option b) changes a statement you approved (S181's arguments).

**42. Can a Logical Device control be pressed by hand in Preview?**

   The Setup tree on the left of the Binding Flow Editor lists the devices, the Logical Device and its controls among them. In Preview, double-clicking a control there presses it. The question is whether that works for a Logical Device control, such as its Button 1, whose bindings normally run when a Map to Logical Device box sends to it. Today, press-to-find (your Stage 1 answer 11 a) finds joystick buttons, axes and hats only, not keys or the Logical Device, yet Preview already lets the person press a key. A Map to Logical Device in Preview already drives that control's own bindings inside Preview.

   - a) **(recommended)** Yes, in Preview only: double-clicking the Logical Device control (or clicking its control box) presses it and runs its bindings inside Preview, as a Map to Logical Device does. Nothing leaves the program and the program's Logical Device values stay as they were. Effort: the draft's own work.
   - b) No, as for press-to-find: a Logical Device control is reached only through a Map to Logical Device box. Double-clicking it in the Setup tree only selects it and filters the chart, and clicking its control box doesn't press it either. Narrows the approved "a control in the Setup tree". Effort: 1-4 min (timings.md: agent fix).

   *Why a):* it follows the approved words for the Setup tree and is safe, since nothing leaves Preview.
   *Spec:* 16 S226, S229, S238; 06 S206; Stage 1 answer 11 a. Option b) changes a statement you approved (S229).

**43. Should Preview write the Run's warnings to the user log and the system log?**

   When the profile is built to run, the program writes warnings to the user log and the system log. Preview builds the profile the same way, and again after every edit, so it would write the same lines on every edit. Example: a loop with no Wait box gets one user-log line naming those boxes each time it is built. Today the Run writes a user-log line for such a loop, a system-log line for each unfinished box and each clash of box types, and a user-log line when a Logical Device loop is stopped at 8 hops. The Not in Preview line already names loops without a Wait and unfinished boxes. No statement says what Preview writes to the logs.

   - a) **(recommended)** Preview writes no log lines, so the logs don't fill with a copy for every edit. The loop and unfinished boxes are still told on the Not in Preview line; a clash of box types and a Logical Device loop stopped at 8 hops are told nowhere in Preview (a Run still writes them). Adds one statement. Effort: the draft's own work.
   - b) The same lines as a Run, on every build and rebuild. Effort: 1-4 min less (timings.md: agent fix).
   - c) The system log only, never the user log. Effort: about the same as a) (rough guess).

   *Why a):* the logs stay readable, and the person is still told what matters on the Not in Preview line.
   *Spec:* 06 S199; 16 S220, S247, S253. Adds a statement; changes none.

**44. What should a Macro's Open Sound Control (OSC) step do in Preview?**

   A Macro box can hold an Open Sound Control (OSC) step, which plays an OSC input as if a message had come from outside, for example the OSC input "Gear" set to 1. In a Run that drives the OSC input's own bindings, which can send to vJoy or keys. The question is whether Preview does the same inside Preview or only lists the step. Today, in a Run, the step drives that input's bindings. Approved: for the same presses Preview gives the same sends, in the same order and at the same times as the Run, and nothing Preview does leaves the program as an OSC message.

   - a) **(recommended)** (contract's b) The step is listed ("would play OSC input Gear = 1") and drives that OSC input's bindings inside Preview, as a Map to Logical Device does; what those bindings would send is listed too. Nothing leaves the program, the OSC Monitor stays empty, and the program's own OSC input values stay as they were. Adds one statement and changes none. Effort: rough guess 3-8 min more than the draft (timings.md: agent fix, 3-8 min per agent).
   - b) (contract's a) The step is only listed and drives nothing. The person sees the step but not what its bindings would send. Preview would send less than the Run for a macro with an OSC step. Effort: the draft's own work.

   *Why a):* it keeps the approved rule that Preview matches the Run, which b) breaks. Note the contract itself recommended b); a) is moved first because b) changes an approved statement.
   *Spec:* 16 S219, S238, S244, S245; 09 S159, S199. Option b) changes a statement you approved (S219).

**45. What should Preview do when another profile is opened, or when Preview's mode is renamed or deleted?**

   The Binding Flow Editor stays open when another profile is loaded, and while the profile is stopped a mode can be renamed or deleted in Manage Modes. Example: Preview is on in mode Combat, and the person loads another profile, renames Combat to Dogfight, or deletes Combat. Today the editor follows a new profile and follows a renamed mode, and a deleted mode closes its open box-settings dialog. Approved: Preview is on only while the Flow Editor is open, an edit keeps Preview's mode, and Preview starts in the Startup Mode. Nothing says what Preview does in these three cases.

   - a) **(recommended)** Opening another profile stops Preview, as closing the Flow Editor does (the would-send list is cleared). A renamed mode is followed (Preview stays on, now in Dogfight). A deleted mode puts Preview in the profile's Startup Mode. A rename and a delete are edits, so Preview also rebuilds and held controls are let go. Preview never runs a profile it wasn't started on. Adds a statement. Effort: the draft's own work.
   - b) Opening another profile rebuilds Preview on the new profile, in its Startup Mode; rename and delete as in a). Preview carries on with a profile it wasn't started on. Adds a statement. Effort: about the same as a) (rough guess).

   *Why a):* Preview stays tied to the profile it was started on, and the person turns it on again on purpose.
   *Spec:* 16 S214, S224, S253; 05 S30; 04 S44, S46, S52. Adds a statement; changes none.

**46. How many lines should the would-send list keep?**

   While Preview is on, the list under the canvas headed "WOULD SEND (nothing was sent)" shows what Preview would have sent, newest first, each line with its time and where it came from, for example "13:58:12.418 Key F5 press · Wait, round 3". A Wait loop set to repeat adds a line each round for as long as Preview is on. Today the approved text says what the list shows and that it is cleared when Preview stops or the Flow Editor closes, but sets no limit.

   - a) **(recommended)** The newest 1,000 lines; the oldest drop off. Plenty to read back, and the memory Preview uses stays bounded. Adds a limit. Effort: the draft's own work.
   - b) The newest 200 lines. Effort: the same (one number).
   - c) No limit: every line is kept until Preview stops, so a long loop keeps growing the memory Preview uses. Effort: the same.

   *Why a):* it keeps enough history to read and stops a long loop from growing memory without end.
   *Spec:* 16 S242-S248. Adds a limit; changes no statement.

**47. Which of picture 06's own words should Preview show on the boxes and lanes?**

   The approved Preview picture (06) shows some words the spec doesn't state. Under control boxes it shows three lines: Button 3 "held (click to release)", Button 2 "pressed (click)", Button 4 "click to press". The Combat lane title reads "Mode Combat · picked for Preview · inherits from Default", while its Mode gate says "active in Preview". The Default lane reads "Mode Default · inherited by Combat". Action boxes show "would press F5" and "would set Button 7 = on". Today the approved pictures set the scope, not each word, and the picture doesn't say how "pressed (click)" differs from "held".

   - a) **(recommended)** Two control-box lines only: "held (click to release)" while held and "click to press" while not (the picture's "pressed (click)" is read as the same held state, since one click presses and holds). Lane titles as the spec has them, with no "picked for Preview" and no "inherited by Combat". The Mode gate says "active in Preview" or "not active", and a Default gate that Combat inherits says "active (inherited by Combat)". Action boxes keep their "would ..." lines as the picture shows. A line recording those "would" words is added. Effort: the draft's own work.
   - b) Every word as picture 06 draws it, including "pressed (click)", "picked for Preview" and "inherited by Combat". "Pressed (click)" would need a meaning apart from "held", which you would give. Adds statements and changes the approved lane titles and gate words while Preview is on. Effort: 1-4 min more (timings.md: agent fix).
   - c) Only what the spec states: no "would ..." line on an action box except the red one for an output this PC can't send to; the person reads what would be sent only in the list under the canvas. Effort: 1-4 min less (timings.md: agent fix).

   *Why a):* it follows the approved words and keeps the picture's helpful "would ..." lines without inventing a second pressed state.
   *Spec:* 16 S69, S73, S226, S232, S246. Option b) changes statements you approved (S69 lane titles, S73 gate words).

Not asked (already settled or for the lead): F-1 (a box whose settings can't be read: settled by the spec, which keeps the box as written, leaves it out and lists it); "Not running" vs "Stopped" in picture 06 (settled by answer 81 a, the spec's "Stopped" is built); count of playing macros holding a Stop (the lead's choice, answered by reading the code); Preview's would-send sentences (merged into the one words question); the contract's six design choices F-L1 to F-L6 (for the lead); the other contracts' settled items A-Q6, A-Q8, B-Q4, B-Q10, D-Q10, E-Q4 (already decided by the spec).

---


## The logic checker and its hints (Stage 3)

**48. Should Health's "Used twice" and hint 3 count the same outputs, which means dropping keys, mouse buttons and OSC messages from Health?**

   Hint 3 is the amber ! on an output box when two controls in one mode set the same output. Example: in mode Combat, T.16000M Button 4 goes to vJoy 1 Button 5, and Default's Button 3 reaches vJoy 1 Button 5 too. The Health window's "Used twice" is meant to be the same finding. Today it also counts keys, mouse buttons and OSC messages, so two controls pressing F5 are tagged. Every released version counts them too. The editor's hints are not built yet.

   - a) **(recommended) (contract's b)** Health stops counting keys, mouse buttons and motion, and OSC messages. Health and hint 3 then count only vJoy, Logical Device and Xbox outputs. A Macro's joystick step stops counting too. You would see fewer Used twice lines in Health; this version counts differently from every released one. Health's tests, the Help line and the glossary row change. Effort: about 5 min more than the other options (no timing data yet; rough guess).
   - b) The editor keeps only vJoy, Logical Device and Xbox outputs; Health keeps tagging keys, mouse and OSC. Two controls pressing F5 are Used twice in Health but get no hint in the editor. Smallest effort.
   - c) Hint 3 counts what Health counts, keys, mouse and OSC included. A Map to Keyboard box would get the mark when another control presses the same key. Same effort as b).

   *Why a):* the editor and the Health window never disagree, as your approved answers say.
   *Spec:* 16 S263, S264; 01 S161, S196, S197, S275. Option a) changes statements you approved (01 S161, 01 S275, the glossary row "Health's checks"); b) changes 16 S264 and 01 S275; c) changes 16 S263.

**49. Where in the profile file is an ignored hint kept?**

   Right-clicking a hint's mark offers Ignore This Hint. An ignored hint loses its mark, stops counting in "Hints: n", and stays ignored after you save and reopen the profile. Example: you ignore the note on the Tempo fed by Button 3 and Button 6, and next time that Tempo has no mark. Not built yet. The profile file is version 17, and a box has no place for an ignored hint today, but a line the program doesn't know passes through a save unchanged.

   - a) **(recommended)** On the box itself: one short line per ignored kind of hint, as an addition to the version 17 layout. The ignore stays with the box when you move it or change its settings; a copy of the box (Duplicate, Save as Flow, insert, built-in flows, Device Pack export) starts with none. History and "same configuration" checks skip it. Effort: 1 new and 4 changed program files, about 12 tests.
   - b) One list for the whole profile, naming each box and kind. Looks the same to you, but every copy gives boxes new ids, so the renumbering part must also renumber this list or an ignore would point at the wrong box. About 3-5 min more than a) (no timing data yet; rough guess).
   - c) Raise the profile file to version 18, with a)'s line. Every version 17 file saved so far would be "old" to the reader. The largest effort (no timing data yet). Changes the approved "version 17" statements.

   *Why a):* the ignore travels with its box and needs no renumbering and no new version.
   *Spec:* 16 S3, S259, S269; 04 S25. Option c) changes 04 S25 and 16 S3, which you approved.

**50. How is the short pause before the "Nothing reaches this box" mark made?**

   Hint 4 marks a box that no connection reaches. A box you have just dropped is unreached until you connect it, so the mark appears only after the box has stayed unreached for a short pause after your last edit; otherwise every new Response Curve would flash a mark while you wire it. Something must count that pause, and the tests must never wait on a real timer. Not built yet.

   - a) **(recommended)** One timer in the chart restarts on every edit; when it runs out it tells the editor the hints have settled and the mark appears. Tests say "settled" directly and never wait. Smallest effort.
   - b) The editor stamps each edit with the program's clock and shows the mark once the pause has passed; tests move the test clock. A one-shot timer still wakes the chart at the due time. Looks the same to you; a little more effort than a).
   - c) No pause: the mark shows at once, so a new box shows the amber ! until you connect it. Changes an approved statement.

   *Why a):* it is the smallest way to get the approved pause, and a) and b) look the same to you.
   *Spec:* 16 S9, S82, S265, S266; proposal 43. Option c) changes 16 S266, which you approved.

**51. How long is that pause?**

   It is the wait from your last edit until "Nothing reaches this box" shows on an unreached box. The spec says "a short pause" and gives no number. Today the Flow Editor's lights already fade 2 seconds after a press. This question falls away if you pick c) in question 50.

   - a) **(recommended) (contract's b)** 2 seconds, the same as the lights' fade after a press; one timing you already know from the editor.
   - b) 1 second. The mark shows sooner but may appear while you are still reaching for the next connection.
   - c) 3 seconds.

   *Why a):* it matches a timing already in the editor.
   *Spec:* 16 S107, S266; proposal 43. This adds a number; no statement changes under any option.

**52. Which boxes get hint 2, "two controls feed this timing box"?**

   Hint 2 marks a Tempo, a Double Tap or a Macro that repeats while held when two or more controls feed it, because their presses mix in its one memory. A Smart Toggle shared by two controls never gets it. Example: the Tempo fed by Button 3 and Button 6 gets "Two controls feed this Tempo: their presses mix". Today the registry's fact "is a timing box" is true for Tempo, Double Tap, Macro and Wait, so it also covers Wait and every Macro whatever its Repeat setting; the spec names only a Macro with Repeat: Hold.

   - a) **(recommended) (contract's b)** Each of the 27 kinds declares one more fact, "two controls feeding it mix their presses": true for Tempo and Double Tap, true for a Macro only while its Repeat is Hold, false for all others, Wait included. A guard test fails if a new kind leaves it out. You would see exactly the spec's list. Effort: one Sonnet writer without cargo, 1-4 min (timings.md: "Rust fixes without cargo"), plus its merge step.
   - b) The checker uses "is a timing box", leaves Wait out by name, and reads a Macro's Repeat setting from the saved file. Looks the same, but a new timing kind must be added to the checker by hand. Smallest effort.
   - c) Use "is a timing box" as it is: a Wait box and every Macro fed by two controls also get hint 2. Changes an approved statement.

   *Why a):* the list is declared by each kind, so nothing is kept by hand.
   *Spec:* 16 S14, S49, S262; answers 12 and 62. Option c) changes 16 S262, which you approved. If you also pick a) in question 56, one writer group does both.

**53. Is Ignore This Hint an Undo step, and can it be used while the profile is running?**

   You right-click a mark and pick Ignore This Hint (or, with View > Show Ignored Hints on, Stop Ignoring This Hint). Two things are open: whether Edit > Undo takes an ignore back, and whether the menu item works while the profile runs. Your rule is that anything saved in the profile file is locked while it runs; the lock lets through only a box's place and the OSC page's feedback steps. An ignore is saved in the profile file, so the rule locks it. Not built yet.

   - a) **(recommended) (contract's c)** Not an Undo step, and greyed out while the profile runs, like every other change saved in the profile. Stop the profile to use it; Stop Ignoring This Hint is the way back; View > Show Ignored Hints still works while running. No statement changes.
   - b) Not an Undo step, and allowed while running, because an ignore changes nothing that runs. Makes a third place the lock lets through, against your words and your answer 1a.
   - c) An Undo step named "Ignore hint", greyed while running. Edit > Undo takes back the last ignore. As a) plus the step's name.

   *Why a):* it keeps the profile lock and your answer 1a as they are; the cost is stopping the profile first.
   *Spec:* 16 S269, S270; 04 S49. Option b) changes 04 S49, which you approved.

**54. Which box gets hint 3's mark, and what does the note say when three or more controls set one output?**

   When two controls set one output in a mode, the spec marks "the control the mode runs second". In picture 08 the mark is on Combat's own Button 4 box, with a note naming Button 3 inherited from Default; Button 3's box in the Default lane has no mark. But a mode has no order in which it runs its controls today, so that phrase has nothing to follow. The chart already has an order for going through hints: mode lanes top to bottom, then controls, then left to right. Not built yet.

   - a) **(recommended)** Use the chart's order: the first box of the group has no mark; every box after it gets one, its note naming each earlier control. Picture 08 as drawn, since Default's lane comes first.
   - b) Only the last box of the group in the chart's order gets the mark, naming all the others. With three controls on one output you see one mark.
   - c) Every box of the group gets a mark naming the others. Button 3's box in the Default lane is marked too, with a note about Combat.

   *Why a):* it matches picture 08 and the order the chart already uses.
   *Spec:* 16 S263, S273; 01 S275. Every option, a) included, changes 16 S263, which you approved: a) "each control after the first in the chart's order", b) "the last control in the chart's order", c) "each control".

**55. When a click on "Hints: n" goes to a hint that the filter hides, how far is the filter widened?**

   Each click on "Hints: n" in the status bar selects the next hint's box, brings it into view and shows its note. If you picked one control in the Setup tree, the status bar says for example "Showing: T.16000M (4 controls)", and the next hint's box may be hidden. The spec says the filter is widened to show it, as a view change only that is not an Undo step. The filter itself is built (picking a control shows its paths; View > Show Everything shows all); the hints are not.

   - a) **(recommended)** Switch to Show Everything. The status bar says "Showing: everything (...)" and the box is selected and in view; pick a control again to narrow it. One branch.
   - b) Switch to the hint's own control, as if you had picked it; a box nothing reaches has no control, so Show Everything for those. The view stays narrow but jumps from control to control. One branch, a little more.
   - c) Keep the filter and say "This hint is hidden by the filter." The click does not show the box. Changes an approved statement.

   *Why a):* simplest, and it always shows the box.
   *Spec:* 16 S63, S273, S274; answer 65. Option c) changes 16 S274, which you approved.

**56. For hint 5, do two ways out of one box that never fire on the same press count as "two paths"?**

   Hint 5 marks a box that one press reaches by two paths, so it runs twice. Some boxes send a press on by only one point at a time: a Condition's true or false, a Tempo's short or long, a Double Tap's single or double, a Chain's steps. Example: a Condition whose true and false both lead, through different boxes, to the same Map to vJoy for vJoy 1 Button 7. One press takes one side, so the box runs once, but a plain path count would say "runs twice". Other kinds, such as Dual Axis Deadzone and Hat as Buttons, send on by several points at once. Not built yet.

   - a) **(recommended) (contract's b)** Each kind declares a new fact, "one press leaves by one point", and the checker leaves out pairs of paths that split only at such a box. No "runs twice" note where a box cannot run twice. Same registry writer group as question 52 a) (one more line in each of the 27 kind files); alone, one Sonnet writer without cargo, 1-4 min (timings.md: "Rust fixes without cargo").
   - b) Count every pair of paths. The Condition example gets the hint, which ends "Fine if you meant it", and Ignore This Hint hides it. Smallest effort; no registry change.
   - c) Leave out pairs that split at any box with two or more points, with no registry change. A real "runs twice" after a Dual Axis Deadzone or a Hat as Buttons gets no hint. Small effort.

   *Why a):* no false "runs twice" notes, and the fact is declared by each kind.
   *Spec:* 16 S267; answer 2; proposal 9. Options a) and c) change 16 S267, which you approved ("through different paths" would leave out paths that split only where a box sends a press one way or the other).

Not asked (already settled or for the lead): the checker's place of running (page 16 section 3 settles it: runs when connections change, off the window's thread if slow); the order of Mine and Imported lists (16 S154); noticing a hand-placed file (16 S170); where Show and Level are remembered (01 S262); saving Logical Device and OSC files (09 S200); a built-in flow's four texts (contract A's format); the lead's own fixes (copies drop the ignored hint, who writes the shared editor files, registry group merge order); the two new control-API sentences go into the one merged words question.
