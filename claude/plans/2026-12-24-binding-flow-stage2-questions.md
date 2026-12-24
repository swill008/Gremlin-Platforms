# BINDING-FLOW stages 2 and 3: every question for the user, in one list (2026-12-24)

**What this list is.** Every open question about the Action Library, flows, Preview and the logic checker (BINDING-FLOW stages 2 and 3), each with a recommendation, so they can all be answered in one sitting before the contracts are finished and the writing starts. It joins the questions of the seven contract drafts (A to G, in `Z:/projects/program-plugins/findings/`), with the cross-check of the seven drafts (`s2-crosscheck.md`) and the plan study (`claude/plans/2026-12-24-binding-flow-stage2-plan-study.md`). Each contract's questions were written, then checked by a second agent, against the approved spec on this copy (`claude/program-map/`, page 16 and the pages a question names), the glossary, the approved pictures and the code of the trial build (`E:/RustBuild/wt/pf-trial2`, where Stage 1 is built and nothing of stages 2 and 3 is). Upstream lines were checked with git on Joystick Gremlin Release 13 (R13) and today's develop. This list replaces the first draft of this file (55 questions, none answered).

**Your approval (2026-12-24):** "all approved as recommended": Stage 2 is written on side branches, and merged only after Stage 1 is installed and checked. Nothing in this list is decided, built or committed yet.

**How to answer.** "All as recommended" is fine, or name the exceptions by number and letter, for example "all as recommended except 12 b and 31 c". In every question the recommended option is a). Where a contract recommended another letter, the options were put in a new order, and the question's "Where this comes from" line says which contract letter each option was.

**Order.** The groups are in build order: A (the store and the .gflow file), B (the Action Library window and the docked panel), C (Save as Flow, Import and Export), D (inserting and the drags) and E (the nine built-in flows) are stage 2; F (Preview) and G (the logic checker) are stage 3. Questions are numbered 1 to 55 through the whole list. Question 55 gathers the new words of every group; answer it last, because some of its rows exist only under some answers.

**Pictures.** Where a question is about a screen, it names the approved picture, all in `claude/plans/2026-12-23-binding-flow-pictures/final/`: 05-flow-editor-running.png, 06-flow-editor-preview.png, 08-flow-editor-hints.png, 09-flow-editor-insert-flow.png (the docked panel, the drop on Button 4 and the Before you insert box), 10-flow-editor-save-flow.png (the Save as Flow box) and 11-action-library-window.png (the Action Library window). No approved picture shows the item menu, a hat in Preview or the control API (application programming interface: the way other programs and the program's own tests drive it).

**Each question's parts, in this order.** What it's about (with an example); What is true today (checked in the code of the trial build); a "Changes ..." line where a question needs one (most options also say inside them what they change); the options, with any note on them just after; Linked questions (by their numbers here); Where this comes from (the contract id, such as A-Q1, and the spec statements); Upstream, where an option touches something upstream also has.

**How the spec is named.** "16 S184" means statement S184 on page 16 of the program map (the approved spec in `claude/program-map/`). The pages named here: 01 the main window and shared pieces, 02 devices and input, 04 profiles and modes, 05 actions and their editors, 06 the Run and outputs, 08 History, Device Packs and the Auto Mapping Tool, 09 OSC (Open Sound Control), sound and the rest, 10 the Device Library, 13 the control API and 16 the Binding Flow Editor. "Answer 63" or "design answer 46 a" is one of your answers recorded in page 16 section 12; "proposal 43" is one of the proposals taken in the same section.

**Effort.** No contract gives a time for an answer: each is written to every a), so a) costs nothing extra unless it says so. Other options quote `claude/timings.md` where a kind of work matches, and otherwise say "rough guess" or "no timing data yet".

**Recommended answers that change a statement you approved** (each question has its own "Changes ..." line): 4 (16 S184), 6 (adds a rule to 16 S172), 8 (13 S179, 16 S210), 9 (13 S176), 11 (13 S179), 16 (01 S143), 23 (16 S191), 24 (16 S204, 13 S172 and picture 09's line), 25 (13 S177), 27 (adds to 16 S184), 29 (16 S197, for keys and network addresses), 32 (16 S209), 34 (16 S209's picture note), 36 (16 S247), 37 (16 S253), 46 (01 S161, 01 S275 and the glossary row "Health's checks"), 52 (16 S263, under every option), 54 (16 S267) and 55 (16 S181, and the program's existing warning for a Change Mode box's missing mode, which no statement holds). Recommended answers that add a sentence or a number and change no words: 13 (16 S180), 15 (16 S178), 17 (16 S183), 38 (16 S228's drop-down gains on and off beside a Toggled on test), 39 (13 S181's hat words), 41, 42, 43, 44, 45, 47 (a new line in the version 17 file) and 49. Two depend on a reading: 5 (only if 16 S184's "no controls, no device names" covers a control a Condition tests) and 30 (approving a picture that falls short of a flow's name accepts it against 16 S209's words).

**Stage 1 behaviour.** Three questions ask about Stage 1 behaviour that a first draft had changed without asking: 12 (the Plain actions group: Stage 1 builds it open today, while the spec and both pictures start it closed), 19 (which Undo steps remember modes) and 26 (the answer for a name that matches nothing). Question 20 a) replaces Stage 1's in-window panel drag, a Stage 1 lead decision.

**Answer side by side.** 4 with 31 (31 relies on 4 a); 28 with 35; 1 with 27 (27 a adds a part to the file 1 lays out); 15 with 20; 24 c with 47 a (both add a part to a box in the profile file); 46 with 52; 50 with 54 (one registry writer for both a's).

**At the end:** question 55 (the new words), "Design choices I made" (the lead's choices, each with why; you may overrule any), "Left with the contracts" (fixes that need no choice from you), the readings the contracts take where the spec is silent (say if one is wrong), and "Already settled by your spec or answers".

---

## A. The Action Library store and the .gflow file (stage 2)

Contract A: `s2-contract-A-library-store.md`. Six questions; contract A's words question (A-Q12) is in question 55.

1. **What should a flow file (.gflow) keep its boxes in?**

    What it's about: a flow file is how a saved flow is kept in the Action Library folder (one file for each item of Mine and Imported) and how a flow is shared: Export Flow... writes one, and Import Flow... or a drop from File Explorer reads one. The person never sees the inside of the file unless they open it in a text editor such as Notepad. Example: the person selects the Tempo box and the two Map to vJoy boxes of Button 3, uses Save as Flow... with the name "Short toggles, long repeats", then picks Export Flow... on that row in Mine and sends "Short toggles, long repeats.gflow" to a friend. The layout of that file is the one part of stage 2 that is hard to change later: once people have saved flows, a different layout needs a reader for the old files.

    What is true today: nothing of the flow file is built yet. The profile file is Extensible Markup Language (XML), version 17, with one reader and one writer in the program, and the boxes inside a flow are the same boxes a profile holds. A Device Pack (.gmap) is a zip whose list of wires is JavaScript Object Notation (JSON), with each box inside it as a piece of XML text. The spec says what a flow holds (16 S180, S181, S182), what an exported file holds (16 S184: name, description, Level, boxes, settings, places, connections, open ends, the program's version and the flow format's version, and nothing of the profile), and the four reasons a file can't be imported (16 S186). It does not say how the file is laid out. All of these carry the tag "user: the BINDING-FLOW design and its answers" (user-approved), S186 with a detail decided by the lead; all are "not built yet: BINDING-FLOW stage 2".

    - a) (recommended) XML, with each box written exactly as a version 17 profile writes it. Opened in Notepad, the file looks like a small profile: the flow's name, description and Level, its numbered open ends, then the boxes (a built-in's file also holds its four texts after the boxes, never written by Export; this is why E-Q4 is not asked: see Already settled). The build plan stays as contract A has it: the flow file shares the profile file's one reader and writer (the profile writer gains one small public function and writes profiles exactly as before). Effort: none beyond contract A as drafted, which is written to a).
    - b) JSON, with each box inside as a piece of XML text, the way a Device Pack holds its wires. Opened in Notepad, the boxes show as long escaped strings. In the build plan, the flow file's reader and writer, their tests, the sample file and the nine built-in flows' data files are written for JSON; the flow type and the store calls don't change. Effort: no timing data for a format change; rough guess 3-8 min more for the store's writer.
    - c) A zip holding a small list of contents and the boxes. Opened in Notepad, the file can't be read. In the build plan, the same parts as b) change, and the store gains a zip reader and writer. Effort: no timing data; rough guess 5-10 min more for the store's writer.

    Linked questions: question 2 (where a folder file says Mine or Imported) and question 3 (file names) build on this layout. Question 27 (OSC target addresses) adds a part to this file under its option a), after the boxes; under a) here that part is one more XML element. Design choice A-Q2 (the flow format's own version number, below) is part of the same layout. E's nine built-in flows are written in whatever layout this answer picks.

    Where this comes from: contract A question A-Q1 (the plan study's group A question 1); 16 S170, S180-S182, S184, S186; contract A risk 1.

    Upstream: Joystick Gremlin R13 has no file for a saved group of actions, and its profile file is XML (version 9). Today's develop keeps a list of actions inside each profile file (XML, version 17, the layout this program reads) and has no separate file for sharing them. So upstream has nothing like a flow file, and a) follows upstream's profile layout.

2. **How should a file in the Action Library folder say whether its item is in Mine or in Imported?**

    What it's about: Mine and Imported are two of the four groups in the Action Library window's list (and in the Binding Flow Editor's docked panel). An item is in Mine when the person saved it with Save as Flow... or made it with Duplicate to Mine, and in Imported when it came in through Import Flow... or a drop. Both kinds are files in the one Action Library folder, which Show in Folder (on an item's menu) opens in File Explorer. Example: picture 11 shows "Short toggles, long repeats" under Mine and "Toggle by mode" under Imported; both are files in `<data folder>\action library`, and the program must know which group each file belongs to.

    What is true today: not built yet. 16 S170 says Mine and Imported items are "one .gflow file each in the Action Library folder" and that the same item is never in both; 10 S84 says the folder holds one file per item. 16 S184 says an exported file holds nothing of the profile it came from. All three are user-approved (the BINDING-FLOW design; 16 S170 and 10 S84 come from its design answer 45 a) and not built yet.

    - a) (recommended) A small field inside each folder file naming Mine or Imported. It is never written into an exported file, so a shared file says nothing of where it sat. A file the person puts in the folder by hand, with no such field, counts as Imported. The person sees one folder of .gflow files in File Explorer. The build plan stays as contract A has it; the same folder-only part also holds the saved time that orders Mine and Imported (A-Q8, under Already settled). Effort: none beyond contract A as drafted.
    - b) Two subfolders, "mine" and "imported", inside the Action Library folder. The person sees two folders in File Explorer, and a file put in by hand goes to whichever folder they chose. In the build plan, the store reads two folders, the origin field goes, and Move... carries both subfolders. Effort: no timing data; rough guess 3-8 min more for the store's writer. This may go against 16 S170's "one .gflow file each in the Action Library folder" and 10 S84's "a folder of their own ... one file per item" (both user-approved).

    Linked questions: question 1 (the field is one more element of the file under question 1 a). The settled order of Mine and Imported (A-Q8, under Already settled) uses the same folder-only part for its saved time.

    Where this comes from: contract A question A-Q4 (the plan study's group A question 4); 16 S170, S184; 10 S84; contract A section 3.2 and reading f. Picture 11 (11-action-library-window.png) shows the Mine and Imported groups.

    Upstream: nothing for this. Neither R13 nor today's develop has an Action Library folder or saved flows; develop's only list of actions is the one inside each profile file.

3. **How should the files in the Action Library folder be named?**

    What it's about: Show in Folder (on the menu of a Mine or Imported item, 16 S171) opens the Action Library folder in File Explorer, so the person sees the file names. Two items may share a name (the same name in Mine and Imported, 16 S210), while Keep Both on Save makes "<name> (2)" (16 S183) and an Import whose name Imported or Mine already holds takes "(2)", "(3)" (16 S186). Example: the person renames "Short toggles, long repeats" in Mine to "Gear toggle"; with a), its file in the folder becomes "Gear toggle.gflow".

    What is true today: not built yet. The Device Library already builds folder and file names from names: characters Windows refuses in a file name (such as / and :) become spaces, runs of spaces close up to one, spaces and dots at the end go, and the result is cut to 80 characters (built: `library::file_name`; the 80-character cut is 10 S57). 16 S170, S171, S172 and S183 are user-approved (S172 and S183 with details decided by the lead) and not built yet; none says how a folder file is named. Only 16 S184 names a file: Export offers "<name>.gflow" in the Save box.

    - a) (recommended) From the item's name, renamed when the item is renamed, with the Device Library's rule: characters Windows refuses become spaces, runs of spaces close up, the name is cut to 80 characters, and " (2)", " (3)" go before ".gflow" when a file of that name (compared without case, as Windows compares them) is already in the folder. "Short / long press (copy)" made with Duplicate to Mine becomes "Short long press (copy).gflow". The person can recognise each file in File Explorer. The build plan stays as contract A has it. Effort: none beyond contract A as drafted.
    - b) A random id as the file name, such as "3f2a9c1e-7b4d-4e10-9a55-0c8e2d6b1f47.gflow", made once; Rename changes only what is inside the file. The person can't tell the files apart in File Explorer. In the build plan, the item's key and the naming rule change, and Rename writes only the content. Effort: no timing data; rough guess 3-8 min more for the store's writer.

    Linked questions: question 6 (Rename with a name the group already holds: under a) here, two items of one name would still get two files, "Gear toggle.gflow" and "Gear toggle (2).gflow").

    Where this comes from: contract A question A-Q5 (the plan study's group A question 5); 16 S170, S171, S172, S183, S186; 10 S57; contract A section 3.6.

    Upstream: nothing for this. Neither R13 nor today's develop keeps saved flows in files of their own.

4. **Which mode names may a flow file hold?**

    What it's about: when boxes are saved as a flow, their settings go with them (16 S180). Some settings name modes: a Change Mode box's targets (the modes it switches to), and a Condition's "current mode is ..." test. 16 S184 says an exported file holds "no mode names except those a Condition tests". Example: the person selects a Change Mode box set to "Temporary: Landing" and a Map to vJoy box and uses Save as Flow... With a), the saved flow keeps "Landing" as the Change Mode box's target; with b), the target is cleared and the person picks it again after inserting the flow. The mode lanes the boxes sat in (the binding's own mode) are never kept either way. Two of the nine built-in flows, Mode shift and Cycle through modes (16 S208), are built around a Change Mode box in E's drafts (Temporary and Cycle).

    What is true today: flows are not built yet. In the program now, a Change Mode box keeps its target modes by name as its own settings, and a Condition's "current mode is ..." test keeps its modes as its own setting. A Device Pack already carries Change Mode targets: its import plan lists the modes a Change Mode goes to that won't be in the profile (built; 08 S64 lists "modes a Change Mode action names that aren't here"). 08 S149 (the plan for inserting a flow) says "a Change Mode target the profile lacks is not a reason" to ask, because the Run ignores it (05 S93). 16 S180, S184, S208, S209 and 08 S149 are user-approved (the BINDING-FLOW design) and not built yet. 16 S209 says each starter flow does what its name says when it is inserted on a fitting control and the profile runs. So the approved spec pulls two ways: 08 S149 and 16 S209 expect a flow to keep Change Mode targets, while 16 S184's words keep only the modes a Condition tests.

    Changes 16 S184 (user-approved): with a), "no mode names except those a Condition tests" would read "no mode names except those the boxes' own settings name (a Condition's test, a Change Mode box's targets)".

    - a) (recommended) Keep every mode the boxes' own settings name, and drop only the mode lanes. The person who inserts the flow gets the Change Mode box with its target; if their profile lacks that mode, the box names a mode the Run ignores until they make it or pick another (05 S93), its settings show the program's existing warning "Mode 'Landing' no longer exists. Pick another mode." (built; checked in the code), and the Before you insert box does not ask about it (08 S149). Mode shift and Cycle through modes keep their modes. The build plan stays as contract A has it (the step that makes a flow fit to keep keeps every setting). Effort: none beyond contract A as drafted.
    - b) Keep only the modes a Condition tests, and clear every Change Mode target when a flow is saved or exported. The person must pick every Change Mode target after inserting such a flow; until then the box does nothing (05 S93: an empty Switch, Cycle or Temporary does nothing), shows its warning "You haven't chosen a mode yet, so this action does nothing." and is listed in Health (04 S46: your answer of 2026-12-24 05:09 on a Change Mode box left with no target). Mode shift and Cycle through modes would then ship with no modes, which goes against 16 S209 for those two flows. In the build plan, the step that makes a flow fit to keep clears Change Mode targets, and E's two mode flows are redrafted. Effort: no timing data; rough guess 3-8 min more for the store's writer, plus E's two drafts.

    Linked questions: question 31 (which modes Mode shift and Cycle through modes name; its option b changes 16 S194 and 08 S149). Ask them side by side: question 31's recommended a) relies on a) here, which changes 16 S184, so question 31 a) is "no spec change beyond question 4 a)". Question 5 (a box that names a stick) is the same kind of question for devices.

    Where this comes from: contract A question A-Q9 (its risk 2); 16 S180, S184, S208, S209; 08 S64, S149; 05 S93; cross-check section 7.2 (mode names in a flow).

    Upstream: nothing decides this, because upstream has no flow file. R13's Switch Mode keeps its mode by name, and today's develop's Change Mode keeps its target modes by name inside the profile, as this program does.

5. **What should a flow keep when one of its boxes tests another control on a stick?**

    What it's about: a Condition box can test another control, for example "Button 5 of the T.16000M is held". Its settings then hold that control and the stick's device id (the code Device Information shows as Device ID, never the stick's name). The device id is the GUID (globally unique identifier) that Windows' DirectInput gives that one stick (02 S94); it names the stick, not its model, so two sticks of the same model have two ids, which is why the program tells such twins apart by their Windows device path as well (02 S105). 16 S184 says an exported file holds "no controls, no device names". Contract A reads "no controls" as the binding's own controls (they become open ends, 16 S180) and "no device names" as names only, so a box's own settings may keep the id. Example: the person saves a Condition box that tests Button 5 of their T.16000M; a friend who imports the flow and inserts it has a T.16000M too. A friend's stick of the same model has another device id. A Device Pack deals with this for its own stick: on import, an action that names the stick the pack was exported from is changed to name the stick it is imported onto, and an action that names any other stick keeps it (08 S120). Contract A has nothing like this for flows (option d below).

    What is true today: flows are not built yet. In the program now, a Condition that tests another control keeps the stick's id as its own setting, and no box setting holds a device name. On a Device Pack import, the question before it lists other devices the actions use ("Uses another device: ...", 08 S64), and the plan for inserting a flow lists "other devices" too (08 S149). 16 S180, S184 and 08 S149 are user-approved (the BINDING-FLOW design) and not built yet; 08 S64 is user-approved and built, with its flow part not built yet.

    Contract A's a) changes no words of 16 S184 (user-approved) under its reading; if "no controls, no device names" is read as covering a control a Condition tests, a) goes against 16 S184. 08 S149 (user-approved) already lists "other devices" for an inserted flow, which only happens if a flow may name a stick.

    - a) (recommended) Keep the stick's device id in the box's settings; no name is ever written. On the PC it was saved on, the Condition tests the same control. Where no stick has that id (for example a friend's stick of the same model with another id), the box is inserted as saved and tests a stick that isn't there until the person sets the control again; another device is not one of 16 S194's reasons to open the Before you insert box, and when the box opens for another reason its plan lists "Uses another device: ..." (08 S149, as for a Device Pack, 08 S120). The build plan stays as contract A has it. Effort: none beyond contract A as drafted.
    - b) Clear the stick from such boxes when the flow is saved or exported. After inserting, the Condition tests nothing until the person sets the control again. In the build plan, the step that makes a flow fit to keep clears that setting. Effort: no timing data; rough guess 3-8 min more for the store's writer.
    - c) Refuse Save as Flow for a selection that holds such a box, with a reason (new words), as Save as Flow... already refuses with "Select boxes first." (16 S177). The person can't save that flow at all. In the build plan, the Save as Flow box (contract C) gains the refusal and its words. Effort: no timing data; rough guess 5-10 min across contracts A and C.
    - d) As a), and the Device Pack's rule as well (08 S120): the flow also keeps the id of the stick its open end 1 came from, and when it is inserted on a control, a box that tests that same stick is changed to test the stick of the control it is inserted on; a box that tests any other stick keeps its id. A friend who drops the flow on their own T.16000M gets a Condition that tests their T.16000M's Button 5. In the build plan, the flow file gains the stick's id (one more element under question 1 a), and group D's insert rewrites the matching ids. Adds a rule to the insert (16 S191, user-approved); under contract A's reading an id is not a device name, so 16 S184 keeps its words. Effort: no timing data; rough guess 3-8 min more across contracts A and D. Not the recommendation because no built-in flow needs it (question 33 left out its option that tests a second button) and contract A is written to a); choose it if you share flows between sticks of the same model.

    Linked questions: question 4 (mode names) is the same kind of question for modes.

    Where this comes from: contract A question A-Q10 (its risk 3); 16 S180, S184, S191; 08 S64, S120, S149; 02 S94, S105; cross-check section 7.2 (a box that names a stick). Options a) to c) are contract A's; d) was added for this list, from 08 S120.

    Upstream: nothing for this, because upstream has no flow file. R13's and today's develop's conditions keep the tested stick by its id inside the profile, as this program does.

6. **What should Rename do when the person types a name the same group already holds?**

    What it's about: Rename... is on the menu of a Mine or Imported item in the Action Library window and in the docked panel (16 S171). Example: Mine holds "Short toggles, long repeats" and "Gear toggle", and the person renames "Gear toggle" to "Short toggles, long repeats".

    What is true today: not built yet. 16 S172 sets only the length of a name (one line, up to 40 characters) and says Rename works on Imported items as on Mine. 16 S183 asks about a clash only on Save ("A flow called <name> is already in Mine." with Replace, Keep Both and Cancel), and 16 S186 gives an imported name the next free "(2)" without asking. 16 S183 also says names are not unique across groups (a built-in and an imported flow may share a name). 16 S210 and 13 S124 say a name that several rows share is refused by the control API (application programming interface: the way other programs and tests drive Gremlin) as bad arguments, listing the rows' keys; a row's key always works. 16 S172, S183 and S186 are user-approved (the BINDING-FLOW design, with details decided by the lead); 16 S210 is user-approved; all are not built yet. The Device Library does not refuse a configuration name that is already used (checked in the code: there is no such check).

    Changes 16 S172 (user-approved design, detail decided by the lead): a) and c) each add a rule to it; b) adds nothing.

    - a) (recommended) Refuse the rename with 16 S183's own sentence, "A flow called Short toggles, long repeats is already in Mine." (or "... is already in Imported." for an Imported item), and change nothing; the person picks another name. A built-in's name never counts. Names stay unique within Mine and within Imported, as Save and Import already keep them (a file put in the folder by hand, or added beside others by Move... (group A reading i, below), can still repeat a name). The build plan stays as contract A has it (the store's Rename checks the group). The "in Imported" sentence is new words, listed in question 55. Effort: none beyond contract A as drafted.
    - b) Allow it, so Mine shows two rows called "Short toggles, long repeats". The control API answers a call that names that row as bad arguments listing both keys, as 16 S210 and 13 S124 already say. In the build plan, the store's Rename has no group check. Effort: slightly less than a); no timing data.
    - c) Rename it to the next free name, "Short toggles, long repeats (2)", without asking, as Import does (16 S186). In the build plan, the store's Rename uses Import's naming rule. Effort: 1-4 min more (timings.md: agent fix, Rust fixes without cargo).

    Linked questions: question 3 (file names: under question 3 a), each item still has its own file whatever this answer is). Question 55 (the words).

    Where this comes from: contract A question A-Q11; 16 S171, S172, S183, S186, S210; 13 S124; cross-check section 1.6 (16 S210's rule covers several rows in any groups, with Mine and Imported as its example). Picture 11 (11-action-library-window.png) shows the Mine and Imported rows.

    Upstream: nothing for this. Neither R13 nor today's develop has an Action Library.

## B. The Action Library window and the docked panel (stage 2)

Contract B: `s2-contract-B-library-window.md`. Six questions; contract B's words (B-Q9) are in question 55. Pictures: 09 (the docked panel) and 11 (the window).

7. **How should Rename... and Edit Description... work on a flow in the Action Library window and in the docked panel?**

    What it's about: a flow of the person's own, in Mine or Imported, can be renamed and given a new description from its menu (right-click its row, or the Menu key or Shift+F10). For example, the person right-clicks "Short toggles, long repeats" in Mine and picks Rename... to call it "Short toggles, long repeats (throttle)", or picks Edit Description... to say which stick it was made for. The menu is on the row in the Action Library window and on the row in the Binding Flow Editor's docked panel. The window has a details pane on the right (the name at the top, the facts line, What it does); the panel has no details pane, only its rows.

    What is true today: not built yet; the Action Library window doesn't exist, and the Stage 1 panel has no item menu. The spec: 16 S171 puts Rename... and Edit Description... in the menu in both places, and 16 S172 says Rename... takes one line of up to 40 characters "as a configuration's name" (10 S73) and Edit Description... any length (both user-approved, the BINDING-FLOW design; S172's "on Imported items as on Mine" is a detail decided by the lead). The spec doesn't say whether either works in place or in a box. The Device Library, built, does both in place: Rename... (or F2) opens the program's one shared Rename box on the item's name (01 S135, user decision D-01-ONE-RENAME, which says every rename done in place uses that one box), and Edit Description puts the cursor in the description in the details pane (10 S78, user-approved).

    - a) (recommended) In place, as the Device Library does: the shared Rename box is an edit field drawn over the name itself, not a separate window (01 S135). In the window, Rename... (or F2) opens it on the name at the top of the details; Enter or a click away saves, Esc cancels, an empty name isn't saved. Edit Description... puts the cursor in the description under What it does. In the panel, Rename... opens the same Rename box on the row itself, and Edit Description... opens the Action Library window on that item with its description ready to type. Build plan: as the contract is written. Effort: as drafted, nothing extra.
    - b) A separate small Rename dialog and a separate small Edit Description dialog (a window of their own over the list, holding a one-line field of up to 40 characters, or a text area, with OK and Cancel), the same in the window and in the panel. The person sees a separate dialog in both places. Build plan: two new small dialogs; the window's details and the panel change; the program then has a second way to rename beside the shared Rename box. Effort: the contract gives none; rough guess 3-8 min more writing (timings.md: agent fix / feature).

    Linked questions: question 9 (under its b or c the panel's Rename... and Edit Description... go to the window, and this question's panel part falls away); question 11 (under its a, the rename and describe actions given no text open the same box or field that a) or b) here chooses).

    Where this comes from: contract B, question B-Q3 (the plan study's group B question 3). Spec 16 S171, S172; 01 S135; 10 S73, S78. Picture 11 (11-action-library-window.png: the name and What it does in the details pane).

    Upstream: Joystick Gremlin R13 renames a mode with a Rename button that opens a small box asking for the new name; today's develop does the same in Manage Modes ("Rename existing mode") and in Merge Axis and Dual Axis Deadzone ("Rename action"). Neither has an Action Library or saved flows.

8. **Show in Folder is in a flow's menu, but the control API has no action for it; should one be added?**

    What it's about: the menu of a flow in Mine or Imported (for example "Toggle by mode" in Imported) holds Show in Folder, which opens File Explorer on the Action Library folder (by default the "action library" folder beside the "device library" folder in the data folder), where the flow's .gflow file is. Every menu row that does something must name a declared action of the control API (application programming interface), so that tests and other programs can do what a click does; a guard test fails on a row that has none.

    What is true today: not built yet. The spec: 16 S171 puts Show in Folder in the menu of a Mine or Imported item (user-approved, the BINDING-FLOW design). 13 S179 lists the window's actions, nine of them (select, filter, use in Flow Editor, duplicate to Mine, rename, describe, export, import, delete), with none for Show in Folder; 16 S210's list of the Library's actions has none either; and 13 S120 says the ids of S162-S186 are the whole set for these windows (all user-approved, the BINDING-FLOW design; S120's id rules date from the 2026-12-20 action list audit, its "whole set" sentence from the BINDING-FLOW design). 13 S127 is the guard (user-approved, 2026-12-20). Elsewhere in the program today, built: the Elite Dangerous plugin's keybinds menu has a Show in Folder row with its own declared action that takes the row, and the Device Library's Open Library Folder and the Device Pack's Show Folder are declared actions. The draft reads Show in Folder as opening the folder, not picking out the file in it (contract reading h), the same as the Device Library's folder button and the Elite Dangerous plugin's Show in Folder, which also opens the file's folder without picking out the file.

    Changes 13 S179 and 16 S210 (user-approved) under a); 16 S171 (user-approved) under b).

    - a) (recommended) Add one action, "show in folder", that takes the row: a tenth window action. The person sees Show in Folder in the menu, as 16 S171 says; on a built-in the action answers "A built-in has no file." (a built-in's menu doesn't show the row). Build plan: as the contract is written. 13 S179 gains a tenth id, and 16 S210's list of actions gains it. Effort: as drafted, nothing extra.
    - b) Leave Show in Folder out of the menu: a Mine or Imported item's menu holds six rows, and the person opens the folder in File Explorer by hand. Build plan: one menu row and one action fewer. Changes 16 S171. Effort: slightly less; rough guess under a minute of writing.

    Linked questions: question 9 (under its a, the panel's menu gets the same row as its own action; under b) here that one goes too, leaving four).

    Where this comes from: contract B, question B-Q5 (its risk 7). Spec 16 S171, S210; 13 S120, S127, S179. No approved picture shows the item menu.

    Upstream: upstream has nothing for this. Neither Release_13 nor develop has an Action Library, a Show in Folder item or a control API (checked with git).

9. **The docked panel's item menu has no actions in the spec for five of its rows; what should those rows do?**

    What it's about: in the Binding Flow Editor's docked panel (titled Action Library, on the right), right-clicking a row of Mine or Imported, or the Menu key or Shift+F10 on it, opens the same item menu as in the window: Use in Flow Editor, Duplicate to Mine, Rename..., Edit Description..., Export Flow..., Show in Folder and Delete.... (A built-in's menu holds Use in Flow Editor, Duplicate to Mine and Export Flow....) For example, the person right-clicks "Short toggles, long repeats" in the panel and picks Duplicate to Mine. The panel's actions belong to the Binding Flow Editor's key, not the Action Library window's. Two of the rows already have actions under the editor's key (Use in Flow Editor runs the editor's insert, Export Flow... runs the editor's export). The other five (Duplicate to Mine, Rename..., Edit Description..., Show in Folder and Delete...) have none.

    What is true today: not built yet; the Stage 1 panel has no item menu. The spec: 16 S171 puts the full menu on the row "in the docked panel" too; 16 S201 says the Menu key, Shift+F10 and Delete work in the list and the panel; 16 S210 says every panel control is a declared action under the editor's key, and its list of the Library's actions already names duplicate, rename, edit description and delete (all three user-approved, the BINDING-FLOW design). 13 S176 names only three panel actions: select, filter and open (user-approved, the BINDING-FLOW design, changed by answer 18 a of the Stage 1 questions). The editor's insert and export are 13 S177 and S178. So a) below follows 16 S171, S201 and S210; only 13 S176's list (and Show in Folder, question 8) lacks the ids.

    Changes 13 S176 (user-approved) under a); 16 S171 and S201 (user-approved) under c).

    - a) (recommended) Add those five as the editor's own Action Library actions (duplicate to Mine, rename, edit description, delete, which asks first, and show in folder), each taking the row. The person uses the panel's menu in place, as in the window, and Delete on a selected panel row asks first (16 S201). Build plan: as the contract is written: five more actions under the editor's key. Changes 13 S176 (user-approved). Effort: as drafted, nothing extra.
    - b) Those five rows open the Action Library window with that item selected, and the person picks the same item again there (Rename..., Delete... and so on; for Delete, the window asks). The person sees the window come up first, then does the work in it. Build plan: no new actions; the five rows all run the panel's open action (13 S176) with the row; the panel's actions file and the panel change. Effort: the contract gives none; rough guess 1-4 min of rework (timings.md: Sonnet non-cargo fixes).
    - c) The panel's menu holds only Use in Flow Editor and Export Flow...; the other five are only in the window. Build plan: a shorter panel menu, no new actions. Changes 16 S171 (user-approved), and the Delete key in the panel (16 S201, user-approved). Effort: slightly less than a).

    Linked questions: question 7 (its panel part applies only under a) here); question 8 (under its b, Show in Folder goes from the panel too, leaving four actions).

    Where this comes from: contract B, question B-Q6 (its risk 7). Spec 16 S171, S201, S210; 13 S176, S177, S178. Picture 09 (09-flow-editor-insert-flow.png: the docked panel; it doesn't show the menu).

    Upstream: upstream has nothing for this. Neither Release_13 nor develop has a Binding Flow Editor, an Action Library or a control API (checked with git).

10. **When Level is set to Simple or Advanced, should the Plain actions still be listed?**

    What it's about: above the list in the Action Library window, and in the docked panel, Level (Any, Simple, Advanced) narrows the list by the Simple or Advanced tag each flow carries. For example, the person picks Level: Simple in the window to see Toggle on press, Short / long press and the other simple flows. Plain actions (one row per kind of action, 27 kinds today) have no Simple or Advanced tag.

    What is true today: not built yet; the Stage 1 panel has no Level. The spec: 16 S152 says Find, Show, Level and Fits all narrow the same list and the group counts follow; 16 S154 and S156 say a Plain action has no tag; 16 S168 says Simple and Advanced only filter the list (all user-approved, the BINDING-FLOW design). None of them says what Level does to Plain actions.

    - a) (recommended) Level narrows the flows only; Plain actions stay listed whatever Level is picked, and Show (All, Actions, Flows) decides whether they show. With Level: Simple the person sees Plain actions (27) and the simple flows. Build plan: as the contract is written. Effort: as drafted.
    - b) Simple or Advanced hides every Plain action, so picking a Level shows flows only. Build plan: one rule in the list's builder and its test. Effort: the same; rough guess under a minute of difference.

    Linked questions: none.

    Where this comes from: contract B, question B-Q7. Spec 16 S152, S154, S156, S168. Pictures 09 and 11 (the Level row).

    Upstream: upstream has nothing for this (no Action Library in Release_13 or develop).

11. **May the window's rename, describe, export and import actions be run without the name, text or file?**

    What it's about: tests and other programs (gremlin-ctl, the Model Context Protocol (MCP) server, plugins) drive the Action Library window through the control API. A click on Rename... has no new name yet: it opens the Rename box. The question is whether the action behind it may be called without the name (then it opens the same box, as the click does) or must always be given one. The same holds for Edit Description... (the text), Export Flow... (the file) and Import Flow... (the file).

    What is true today: not built yet for the Action Library. The spec: 13 S179 writes rename {row, name}, describe {row, description}, export {row, path} and importFlow {path} without saying the last argument may be left out, and 16 S210 says "export (the file as an argument); import (the file as an argument)" (both user-approved, the BINDING-FLOW design). 13 S119 says an action runs the same function the control's click calls, and 13 S122 refuses a call that lacks a required argument (both user-approved, 2026-12-20). For the editor's own save, import and export, 13 S178 already says "With path or name given no dialog is opened", so there the argument may be left out (user-approved). Elsewhere today, built: the Device Library's rename action takes only the row and opens the Rename box; the Elite Dangerous plugin's keybinds Export... action takes the file as an optional argument (given, it writes the file; left out, the Save box opens). 13 S119 nearly decides this: the Rename... menu row must name an action whose run is what its click does, and the click opens the box, so only S179's wording is open.

    Changes 13 S179 (user-approved) under a) and, through four more ids, under b).

    - a) (recommended) The name, text and file may be left out. Left out, the same box or field opens as on a click (the Rename box, the description, the Windows Save box, the Windows Open box); given, it is done at once with no box. A click and the control API run one function, as 13 S119 says. Build plan: as the contract is written. Changes 13 S179 (user-approved): those four arguments are marked as ones that may be left out, as 13 S178 says for the editor. Effort: as drafted.
    - b) They are required: a call without them is refused for bad arguments (13 S122), and the click opens its box by a way of its own, so the menu row and its action are no longer one function. Goes against 13 S119 (user-approved), unless each of the four menu rows gets a second action that only opens its box (four more ids: a change to 13 S179, user-approved), so the guard (13 S127) still finds an action for each row. Build plan: the window's actions file and its tests change. Effort: the contract gives none; rough guess 1-4 min of rework (timings.md: Sonnet non-cargo fixes).

    Linked questions: question 7 (which box or field opens when the text is left out). Contract C owns the Save and Open boxes that export and import open when the file is left out.

    Where this comes from: contract B, question B-Q8 (its risk 6). Spec 13 S119, S122, S127, S178, S179; 16 S210. No picture (this is the control API).

    Upstream: upstream has nothing for this. Neither Release_13 nor develop has a control API or an Action Library (checked with git).

12. **Should the Plain actions group start closed in stage 2, in the docked panel and in the window, as the spec and both pictures show, or open as the Stage 1 panel builds it today?**

    What it's about: the Plain actions group, one row per kind of action under Map to, Axis and Hat, Logic and Timing and Other (27 kinds today; fewer when Fits narrows them, for example "Fits: Button 4 (a button)"). In Stage 1 the Binding Flow Editor's docked panel (titled Action Library, on the right) shows only this group. In stage 2 the panel gains Built-in flows, Mine and Imported below it, and the new Action Library window lists the same four groups. Contract B's first draft started Plain actions closed without asking; the cross-check flagged that as a change to Stage 1, so contract B's revision 1 keeps the group open at first in both the panel and the window (one list builder serves both), asks this question and recommends keeping it open. This list recommends closed instead, because the approved spec and both approved pictures start it closed.

    What is true today: Stage 1, as built on the trial build, opens the Plain actions group at first (checked in the code); a click folds it, and that is not kept when the editor closes. The window doesn't exist yet. The spec: 16 S154 says the list has four groups and "Plain actions should be closed at first and the others open"; 16 S157 says the panel shows "the four groups of S154" and, in stage 1, the Plain actions group only (both user-approved, the BINDING-FLOW design). Approved picture 11 draws the window with "Plain actions (27)" closed and Built-in flows, Mine and Imported open. Approved picture 09 draws the panel with Plain actions closed and Built-in flows open, but it also draws Mine (0) and Imported (1) closed, where S154 says every group but Plain actions starts open. Stage 1's open group is not a gap: in stage 1 the panel shows Plain actions only (S157), not S154's four groups. Keeping it open once there are four groups changes S154, and the window, which Stage 1 never had, has no Stage 1 behaviour to keep.

    Changes 16 S154 (user-approved) under b), and 16 S157 (user-approved) under c); a) changes nothing.

    - a) (recommended) Closed at first in both the panel and the window, as S154 and S157 say and both pictures draw it; Built-in flows, Mine and Imported start open, as S154 says and picture 11 draws them. The person sees "Plain actions (27)" folded at the top and the flows under it; one click opens the group. In the panel this differs from picture 09 for Mine and Imported, which the picture draws closed: the spec wins over the picture, and the stage 2 picture compare lists that difference as expected. Build plan: differs from contract B as written: one value in its list builder and its two tests of the open state change (the ones its risk 9 names), and contract B is updated to it. Effort: rough guess 1-4 min (timings.md: Sonnet non-cargo fixes).
    - b) Open at first in both the panel and the window, as contract B's revision 1 is written (what the Stage 1 panel does today). The person sees up to 27 rows first and scrolls past them to reach Built-in flows, Mine and Imported, in the narrow panel and in the window. Build plan: as the contract is written. Changes 16 S154 and, through it, S157; differs from pictures 09 and 11. Effort: as drafted, nothing extra.
    - c) Open at first in the panel only (as the Stage 1 panel does today), closed in the window (S154, picture 11). Build plan: the list builder gets a start value per place, plus its tests. Changes 16 S157 (the panel's groups are "the four groups of S154"); differs from picture 09. Effort: rough guess 1-4 min (timings.md: Sonnet non-cargo fixes).

    Linked questions: none.

    Where this comes from: contract B risk 9 (revision 1's question, which has no id; its a) "keep Stage 1's behaviour" is b) here, its b) "closed, as 16 S154 and S157 say" is a) here; c) is new), raised by the cross-check's Stage 1 behaviour changes, row 1. Spec 16 S154, S157. Picture 09 (09-flow-editor-insert-flow.png) for the panel; picture 11 (11-action-library-window.png) for the window's list.

    Upstream: upstream has nothing for this. Neither Release_13 nor develop has an Action Library or a Binding Flow Editor (checked with git).

## C. Save as Flow, Import Flow and Export Flow (stage 2)

Contract C: `s2-contract-C-make-flows.md`. Five questions; its two words questions (C-Q4, C-Q5) are in question 55. Picture: 10 (the Save as Flow box).

13. **Should a flow's open ends be numbered by where their boxes are drawn on the chart now, whether or not you ever moved them?**

    What it's about: when you save selected boxes as a flow (Save as Flow... on the chart's right-click menu, in the File menu, on the Mine heading's menu in the docked panel, or by dragging the boxes onto Mine), every connection that came into the selection from outside becomes an open end, and the open ends are numbered 1, 2, ... The number matters later: when someone drops the flow onto a control's box, open end 1 is the one connected to that control and the others stay open (16 S192); How it flows in the Library window shows the same numbers (16 S163). Example, on picture 10's profile: select Tempo and Smart Toggle on Button 3's path, and the Condition on Button 2's path. The Condition sits in the same column as Tempo, lower down. Tempo gets an open end (from Button 3's Claim) and so does the Condition (from Button 2's Claim). Under a), Tempo's is open end 1 because it is drawn higher. Under b), if you once moved the Condition and never moved Tempo, the Condition's would be open end 1 and Tempo's open end 2, although Tempo is drawn above it.

    What is true today: in the built Stage 1 editor, a box you never moved has no saved place and the chart lays it out by itself (16 S99); a box you moved keeps a saved place, and that saved place is counted from the top of its own binding's band, so the saved places of boxes from two bindings can't be compared, while the drawn places can. Nothing of Save as Flow is built yet. The spec: 16 S180 says the open ends "should be numbered 1, 2, ... from the left of the chart to the right, and from the top down for ones level with each other" (user-approved: the BINDING-FLOW design, design answer 46 a). It doesn't say which place a never-moved box has. One side effect of a): the drawn place depends on what the chart shows (one control or everything), so the same selection saved from the two views can number open ends that sit in different bindings differently; inside one binding it never differs. Contract A warns that handing over saved places only would make every never-moved box tie.

    - a) (recommended) Number them by where the box each open end leads into is drawn now, moved or laid out; two open ends into one box go top down by where their connections came from. You see numbers that match the chart you saved from, and the same numbers in How it flows. Build plan: what contract C is written to; nothing changes. Adds to 16 S180 (user-approved: the BINDING-FLOW design, design answer 46 a): one sentence saying an open end counts where the box it leads into is drawn now, and two into one box go top down by where their connections came from; no existing words change. Effort: none extra.
    - b) Number them by saved places only; boxes you never moved come after the moved ones, in the chart's layout order. You may then see open end 1 on a box drawn lower or further right than open end 2. Build plan: the numbering rule in group C's cut (the step that copies the selected boxes and their connections out of the chart into a flow, changing nothing in the profile) and one of its tests change; group A's sorting stays as it is. Changes 16 S180 (user-approved: the BINDING-FLOW design, design answer 46 a): the open ends would no longer always run "from the left of the chart to the right" as the chart draws them. Effort: rough guess, a few minutes more of group C's writing.

    Linked questions: design choice A-Q7, below (which part of the program owns the numbering code). This question is asked either way; only which part does the numbering depends on A-Q7. (The cross-check says this question "only matters under A-Q7 a"; it matters under b too, since whoever numbers needs drawn or saved places.)

    Where this comes from: contract C, C-Q1 (its section 3.1 rule 4 and risk 1); the plan study's group C question 1; contract A's risk 4; cross-check 7.2 ("Open-end numbering"); 16 S180, S99, S163, S192. Picture 10 shows a selection with one open end only, so it doesn't show the numbering.

14. **Should the Save as Flow box say anything about controls you selected along with the boxes?**

    What it's about: you can select a control's box (for example "T.16000M · Button 3" at the left of its path) together with boxes, by Ctrl+click, by dragging a band around them or with Select All. Controls are never part of a flow, so Save as Flow leaves the control out, and its connection into the first box still becomes an open end. Example: select Button 3's control box and Tempo with the four boxes after it (picture 10), then right-click › Save as Flow.... The note box says "1 open end: where the connection into Tempo came from (Button 3's Claim). Whoever inserts the flow connects their own control there. Nothing in the profile changes." either way. The question is whether it should also say that Button 3 was left out.

    What is true today: in the built Stage 1 editor, a click, Ctrl+click, a band drag or Select All can select boxes and controls' boxes; the drawn Mode and Claim gates can't be selected. Save as Flow is not built yet. The spec: 16 S177 says Save as Flow... is disabled with "Select boxes first." when nothing but controls and drawn gates is selected, "because those are never part of a flow"; 16 S181 gives the note box's words, and they don't mention controls (both user-approved: the BINDING-FLOW design; S181 from design answer 46 a).

    - a) (recommended) Leave them out with no word. The note shows only 16 S181's lines. Build plan: nothing changes. Effort: none extra.
    - b) Add a line to the note: "1 control you selected isn't part of a flow." ("2 controls you selected aren't part of a flow." for more; contract C writes it "n control(s) you selected aren't part of a flow."). Build plan: one more note line and one test in group C; the line joins question 55's table of new words. Changes 16 S181 (user-approved): adds a line to the note. Effort: rough guess, a few minutes.

    Linked questions: question 55 (under b the new line is one more of its words).

    Where this comes from: contract C, C-Q2 (its section 3.8 a); the plan study's group C question 3; 16 S177, S180, S181; picture 10 (its note 1: "Controls are never part of a flow.").

15. **Should Name start with the first selected box's name however the Save as Flow box is opened, with "first" meaning the leftmost box (and the topmost of those level with it)?**

    What it's about: the Save as Flow box opens from four places: File › Save as Flow..., the chart's right-click menu, the Mine heading's menu in the docked panel, and dropping the selected boxes onto Mine (the panel's Mine heading or the Action Library window's Mine). Example: with picture 10's five boxes selected (Tempo, Smart Toggle, Map to vJoy, Map to Keyboard, Wait), under a) Name starts as "Tempo" whichever way you open the box, and you type over it ("Short toggles, long repeats" in the picture). "First selected" can't mean the order you clicked in: a band drag and Select All keep no order (the program sorts the boxes by their internal ids), so contract C takes the leftmost box, then the topmost.

    What is true today: not built yet. In the built Stage 1 editor, Ctrl+click keeps the order of the clicks, but a band drag and Select All sort the selection by the boxes' internal ids. The spec: 16 S205 says the drop on Mine fills Name "with the first selected box's name" and doesn't say what "first" is (user-approved: the BINDING-FLOW design; the Name detail decided by the lead, 2026-12-23, section 12). 16 S178 gives the box's parts and doesn't say what Name holds when the box opens from a menu (user-approved). 13 S180 says each drag is the same action as its button, and names the drop of selected boxes on Mine as the same Save as Flow action as the menu rows (user-approved). Picture 10 shows the box after a name was typed, so it doesn't show what Name held when it opened.

    - a) (recommended) Name starts with the first box's name (the leftmost, then the topmost) from File, the right-click menu, the Mine heading's menu and the drop. The box is the same every way, which is what 13 S180 asks of a drag and its button. Build plan: what contract C is written to. Adds to 16 S178 (user-approved): one sentence on what Name holds when the box opens; no existing words change, and S205's "first" gets its meaning. Effort: none extra.
    - b) Name starts empty from the menus and is filled only by the drop on Mine. The drop then opens the box differently from its menu row, against 13 S180's "the same action as its button". Build plan: group C's box data and two of its tests change, and group D's drag calls a different opening. Adds to 16 S178 (user-approved): one sentence that Name starts empty when the box opens from a menu. Effort: rough guess, a few minutes.

    Linked questions: question 20 (how a drag from one window to another works): the drop onto the Action Library window's Mine is a drag between windows, so under question 20 b (only the Library window's rows use a drag between windows) or 20 c (no drag between windows) only the docked panel's Mine heading takes the selected boxes. The cross-check found that neither contract C nor contract D built this drag, and gave it to group D.

    Where this comes from: contract C, C-Q3 (its section 3.2 and risk 5); cross-check 5.2 item 3 (add the meaning of "first"); 16 S178, S205; 13 S180; picture 10.

16. **Where should the Windows Open box of Import Flow... and the Windows Save box of Export Flow... start?**

    What it's about: Export Flow... (in the Action Library window, and on an item's menu in the docked panel) opens the Windows Save box with the name "<name>.gflow"; Import Flow... (the button at the top right of the Action Library window, and the docked panel's menu) opens the Windows Open box for .gflow files, where you can pick several. Example: you export "Short toggles, long repeats" to a folder D:\Flows, and later choose Import Flow... in the Library window. Under a), the Open box starts in D:\Flows. Under b), it starts wherever you last saved an export: a picture or a Portable Document Format (PDF) file of a device map (Export PNG, JPG or PDF in the Device Mapping Editor; PNG and JPG are picture file types) or the Convert Files window's zip of the original files, because those boxes share the "exports" folder today.

    What is true today: every file and folder box in the program opens in the last folder used for its kind of file, remembered between sessions (01 S143, user decision 2026-10-09, D-01-SHARED-PIECES). 01 S143 names seven kinds (Device Packs, pictures, profiles, scripts, exports, module files, logs); the built program remembers ten (those seven plus diagnostics, templates and "other"). The "exports" folder is used today by the Device Mapping Editor's Export PNG, Export JPG and Export PDF boxes and by the Convert Files window's "Save the original files as a zip". No Open box in the program takes several files at once yet. The spec: 16 S184 says Export's Save box starts "in the last folder used"; 16 S185 doesn't say where Import's Open box starts (both user-approved: the BINDING-FLOW design). Not built yet.

    - a) (recommended) A new remembered folder for flow files, shared by Import Flow... and Export Flow... in the Binding Flow Editor's docked panel and in the Action Library window. Build plan: group C adds the one kind of file. Changes 01 S143 (user decision 2026-10-09, D-01-SHARED-PIECES): adds flow files to its list of kinds. Effort: none extra.
    - b) Use the folder already remembered for exports, for both boxes. Build plan: no new kind; group C's two file boxes use the exports folder. Changes no statement. Effort: none extra.

    Linked questions: none.

    Where this comes from: contract C, C-Q6 (its section 2.2); 16 S184, S185; 01 S143.

    Upstream: Release 13 remembers no folder: each file box opens in a fixed place (Load Profile, Save Profile and the template box in the user's profile folder; the program, sound and Python module pickers at C:\). Today's develop remembers none either: its Save Profile and Load Profile boxes set no starting folder, so the window toolkit's (Qt's) own default is used. Neither has flow files or an Import or Export of flows.

17. **When Save as Flow asks "A flow called <name> is already in Mine.", should Cancel take you back to the Save as Flow box with what you typed?**

    What it's about: you choose Save in the Save as Flow box with a name that Mine already holds, and the program asks with Replace, Keep Both and Cancel. Example: Mine has a flow called "Tempo"; you typed Name "Tempo", a two-line Description and chose Simple, then decide you'd rather call it "Tempo short or long" and choose Cancel.

    What is true today: not built yet, and no question in the program offers Replace and Keep Both together (contract C reuses the program's three-button question, the one that asks "Unsaved Edits Found"). The nearest one today is the Device Mapping Editor's Save Layout as Template...: a name already used asks "A template called <name> exists. Replace it with this layout?" with Replace and Cancel, and because the name box has already closed by then, Cancel leaves nothing open, as b) would. The spec: 16 S183 gives the three buttons, says Keep Both saves "<name> (2)" and Replace puts the new flow in the old one's place and says "This can't be undone." (01 S140); it doesn't say where Cancel leaves you (user-approved: the BINDING-FLOW design; the details decided by the lead, 2026-12-23). The Windows Save box works as a) does: No on its "already exists, replace it?" question returns to the Save box.

    - a) (recommended) Cancel goes back to the Save as Flow box with Name, Description and Level as you left them; nothing is saved. You change the name and choose Save again, or Cancel the box. Build plan: what contract C is written to. Adds to 16 S183 (user-approved): one sentence on Cancel; no existing words change. Effort: none extra.
    - b) Cancel closes both boxes and nothing is saved; to try another name you open Save as Flow again and type everything again. This is how the template name box above works today. Build plan: group C's part of the editor and one end-to-end test. Adds to 16 S183 (user-approved): one sentence on Cancel; no existing words change. Effort: rough guess, a few minutes.

    Linked questions: none.

    Where this comes from: contract C, C-Q7 (its section 3.6); 16 S183; 01 S140.

## D. Inserting a flow or an item, and the drags (stage 2)

Contract D: `s2-contract-D-insert-and-drags.md` (revision 1). Twelve questions; the words part of D-Q12 and D's other new sentences are in question 55. Picture: 09 (the drop on Button 4 and the Before you insert box).

18. **How should one Undo take back the modes, the Logical Device inputs and the OSC inputs and targets that an insert made?**

    What it's about: when a flow is inserted, the Before you insert box can make things the flow needs: a mode the flow tests (the checkbox Create the mode that is missing here, 16 S196), and Logical Device inputs, OSC (Open Sound Control) inputs and OSC targets the profile lacks (each with a Create checkbox, 16 S197 and 09 S200). Example: the flow "Toggle by mode" is dropped on the T.16000M Button 4 box; the box creates the mode Landing under Default; pressing Ctrl+Z once should take back the three boxes, the connection and the mode Landing. Modes live in the profile, but Logical Device inputs and OSC inputs and targets live in their own module files, outside the profile.

    What is true today: the profile's one Undo list (16 S88) keeps, for each step, the boxes, the controls' bindings and their connections, but not the profile's list of modes (checked in the code). Manage Modes keeps an Undo of its own. The binding pages already give one step a second part for their own layout (group, order and name changes), which the page puts back itself. Inserting a flow is not built yet. The spec: 16 S198 says Undo should take back "every box and connection it added and every mode and vJoy choice the Before box made", with and without the box; 09 S200 says one Undo takes back "the boxes, the connections and the OSC inputs and targets that the insert added". Both are user-approved.

    - a) (recommended) The step itself remembers the modes the insert made, and the Logical Device inputs and the OSC inputs and targets ride along as a second part of the same step, put back by their own owners the way the binding pages' layout part is today. Ctrl+Z once takes back all of it, and Redo puts all of it back. The build plan stays as contract D has it: group D's core changes the Undo record, and its editor part adds the outside part. Effort: none beyond contract D as drafted; the contract gives no time.
    - b) The Undo record learns the modes, but there is no second part: Logical Device inputs and OSC inputs and targets that an insert made stay after Undo, and the person removes them on the Logical Device or OSC page. Changes 09 S200 (user-approved: one Undo takes back "the OSC inputs and targets that the insert added"), and the box's closing line from 16 S197 (user-approved), "One Undo takes the whole insert back.", is then untrue whenever the insert made a Logical Device or OSC input. In the build plan the outside part is not written. Effort: less than a), by the outside part's share of one agent's job, about 1-4 min of Rust written without cargo (timings.md: Agent fix / feature / docs).
    - c) A two-part step: the boxes in one record and everything else in a second record, played back together. On screen the same as a). The difference is only in the build: a) reuses the two-part step the binding pages already use today, while c) is a new kind of step that core (the part of the program that holds the profile and its Undo list) has to learn. In the build plan a second kind of step to write and test in core. Effort: about 10-16 min more (timings.md: Agent fix / feature / docs, "Opus new shared owner or feature").

    Linked questions: question 19 (whether every step, or only an insert's step, remembers modes) applies under a) and c). Question 27 (whether an OSC target can be created at all) decides whether a target is ever in the second part. D-Q10, under Already settled (Logical Device and OSC files are changed in memory, marked `*`, and saved with the next save), is how the second part leaves those files.

    Where this comes from: contract D question D-Q2 (section 3.6, risk 6); the plan study's group D question 2; 16 S88, S196, S198; 09 S200; approved picture 09 (note 5: "as one Undo step").

    Upstream: upstream Joystick Gremlin has no Undo list. Release 13 has none, and today's develop has none either (the word appears only in code comments about other things and in a demo menu of the style playground). Neither has OSC. Develop has a Map to Logical Device action but nothing that creates Logical Device inputs from an insert. So upstream has nothing for this.

19. **Should every Undo step remember the modes it made, or only the step of an insert?**

    What it's about: the change behind question 18 a). For an insert's Undo to take back a mode the Before box made, either the insert's own step remembers the modes it made, or the Undo record keeps the profile's list of modes for every step (and Undo then removes any mode that wasn't there before the step and that nothing names any more). The person meets it only through Ctrl+Z and Ctrl+Y (Redo). Example: a later feature that adds a mode while editing a binding (for example a "new mode" choice in a Condition's settings) would have that mode taken away by Ctrl+Z together with the edit under b), and kept under a).

    What is true today: Stage 1's Undo record holds no modes for any step (checked). No step in the one Undo list makes a mode today (checked: the binding pages, Sensitivity and the Binding Flow Editor are the only places that make steps; Manage Modes, the Device Pack import and the Device Library's Copy and Restore make modes through their own paths). The spec says what an insert's Undo takes back (16 S198, user-approved) and nothing about other steps. Contract D's first draft made every step keep the modes without asking (cross-check, "Stage 1 behaviour a draft changes without asking", row 3); its revision 1 (the lead's decision that such changes become questions) keeps Stage 1's behaviour and asks this in its section 3.4.

    - a) (recommended) Keep Stage 1's behaviour for every other step: only the step "Insert <name>" remembers the modes it made, and its Undo takes back just those (when nothing names them by then; a mode renamed after the insert still goes). Nothing changes for any other step. In the build plan the insert hands its made modes to its own step, and the record of other steps stays as it is (a pin test keeps it so). Effort: the contract's plan (the revised contract is written to this a)).
    - b) Every step remembers the list of modes (the contract's first draft): Undo removes a mode any step made. Nothing visible changes today, because no other step makes modes, but every later feature that makes a mode in a step gets this without being asked. In the build plan one rule for all steps, and every step's record is a little larger. Effort: about the same as a) (no timing data yet; rough guess).

    Linked questions: question 18 (this matters only under question 18 a) or c)).

    Where this comes from: added by the cross-check (section 5.3, row 3); contract D section 3.4's question (revision 1), section 2.2 (the Undo record row), its test that other steps still leave their modes on Undo (section 5.2) and risk 7 (e); 16 S88, S198. Contract letters: the same as section 3.4's question (a keep Stage 1's behaviour, b every step).

    Upstream: upstream has no Undo list (Release 13 and develop), so it has nothing for this.

20. **How should a row of the Action Library be dragged, inside the Binding Flow Editor and from one window to another?**

    What it's about: each row of the Action Library window and of the editor's docked Action Library panel has a drag handle. Dropped on empty chart, the item is inserted there (16 S202); on a control's box, it is inserted and connected (S203); on a control's row on a binding page in the main window, the editor opens at that control with the item inserted (S207, S145). Example: dragging "Short / long press" from the Action Library window onto the T.16000M Button 4 row on Device Bindings. The Action Library window, the editor and the main window are three separate windows.

    What is true today: Stage 1's docked panel drags its Plain actions with a drag that stays inside the editor's window and carries no data of its own. That was a lead's choice in Stage 1, so that no Windows drag could stall the program, and a Stage 1 test pins it. Gap BF-W2-13 records that this drag had not been tried in a built program when the gap was written (page 16 section 10 on pf-trial2). The Action Library window and the drop on a page row are not built yet. 16 S202 (user-approved) says "Between windows the drag is a system drag, as the action rows of Device Bindings are today": the old action pane's code still has such a drag (Windows' own drag carrying a data type of the program's own, `application/x-gremlin-sequence`), but no page opens that pane any more since Stage 1's new rows, and Stage 1's removal list deletes its files (checked), so the program shows no system drag today. A system drag runs Windows' own drag loop, which the program's test tools can't drive, so the drag itself can only be checked by hand in the built program.

    - a) (recommended) One system drag for every library-row drag (from the panel and from the window, onto the chart, a control's box or a page row), carrying the item as a data type only this program reads. The person sees the same drag everywhere, with a highlight where it can land and the no-drop cursor elsewhere. The risk Stage 1 avoided comes back: while a system drag runs, the program's windows are inside Windows' own drag loop until the drop or Esc, and the program's test tools can't reach that loop, so a drag that never ended would hold the windows (the Run is on a thread of its own, 06 S205, and goes on). Contract D adds no guard in code for this; it handles the risk by checking: every drop runs a declared action that is tested without the drag, and the drag itself, Esc during it included, is checked by hand in the built program before it is installed. If that check shows a stall, it comes back to you with b) as the way out. In the build plan the Stage 1 panel drag and its test are replaced (a Stage 1 lead decision reversed); each drop is tested through the action it runs, and the drag itself is checked by hand in the built program (BF-W2-13 widened). Effort: the contract's plan.
    - b) Two kinds of drag: the in-window drag stays inside the editor (the test tools can drive it), and only the Library window's rows use a system drag. A row of the docked panel can then not be dropped on a binding page's row. Narrows 16 S145 and S207 (user-approved), whose "library row" is a row of the panel or the window (S202). The drag of selected boxes onto Mine (16 S205) is then also in-window, so it reaches only the panel's Mine heading and the Library window's Mine takes no drop: narrows 16 S205 (user-approved) too. In the build plan two drag paths to keep, and the Stage 1 test stays. Effort: one more agent job, 3-8 min (timings.md: Agent fix / feature / docs).
    - c) No drag between windows: the Library window offers only its buttons, the drop on a page row is not built, and selected boxes can be dropped only on the panel's Mine heading. Changes 16 S145, S202, S205 and S207 and the drop part of 13 S164 (user-approved). Effort: less than a).

    Linked questions: question 21 (what the page row does with the drop). The drag of selected boxes from the chart onto Mine (16 S205) also crosses windows; the lead gave it to group D (contract D revision 1), and it follows this answer, as b) and c) say. Contract B's rows hold the drag handle, so B's row code follows it too.

    Where this comes from: contract D question D-Q3 (sections 2.3 and 3.8, risks 1 and 7 (b)); the plan study's group D question 3; 16 S145, S200, S202, S203, S207; gap BF-W2-13; approved pictures 09 and 11 (the rows with their drag handles).

    Upstream: Release 13 drags only inside one list (the Macro action's steps). Today's develop drags the action sequence rows of Device Bindings with Windows' own drag carrying a "sequence" data type, inside the main window: the pattern 16 S202 points at. Neither drags between windows, and neither has an Action Library.

21. **When a library item is dropped on a binding page's row, how should the page hand it to the Binding Flow Editor?**

    What it's about: 16 S207 and S145: dropping a library row onto a control's row on a binding page (Device Bindings, Keyboard, Logical Device or OSC) opens the editor at that control, in the mode the page shows, with the item inserted and connected, through the Before you insert box when the item needs a choice. Example: "Toggle by mode" dropped on the T.16000M Button 4 row while Device Bindings shows Default.

    What is true today: each page has one Insert action for its rows (13 S164, user-approved), the row menu's Insert. Today its item is always the tag of a kind of action (for example "map-to-vjoy"); a library item's name is not taken (checked). 13 S164 (user-approved) says that at stage 2 the item may be a library item's shown name, and that the page's action itself then opens the editor on that control, inserts the item as the editor's insert does and answers the same refusals ({ran: false, reason}); it doesn't say how the action tells a kind from a library item, or how it gets the editor to do it. Not built yet.

    - a) (recommended) The page's own Insert action tells a kind from a library item by an exact kind tag; a library item opens the editor at that control and runs the editor's own insert. A script or test that runs the page's Insert gets the editor's answer, including "asked" when the Before box opened. The one rare edge: a flow named exactly like a kind's tag ("map-to-vjoy") would be taken as the kind. In the build plan one opener shared with Use in Flow Editor. Effort: the contract's plan.
    - b) The page asks the main window to open the editor, and the editor inserts on its own, outside the page's action. On screen the same; for scripts and tests the page's action answers before the Before box's question or a refusal is known. Goes against 13 S164 (user-approved), whose page action answers the editor's refusals itself. Effort: about the same (no timing data yet; rough guess).

    Linked questions: question 20 (the drag that brings the item). Contract E's behaviour tests insert its flows through the page's Insert with a flow's name (cross-check seam E-2), so they follow this answer.

    Where this comes from: contract D question D-Q4 (sections 3.7 and 4, risk 8); the plan study's group D question 4; 13 S125, S164; 16 S145, S146, S189, S207.

    Upstream: upstream has nothing for this: Release 13 and develop have no Action Library, no control API and no drop of an item on a row.

22. **When the Binding Flow Editor shows everything, which mode's lane does a dropped flow go into?**

    What it's about: with View › Show Everything, the chart has one lane for each mode (for example Default and Combat). 16 S191 says a flow goes "in the lane of the mode where it is dropped", and 16 S189 says Use in Flow Editor with everything shown places it "in the current mode's lane", the mode the status bar shows. A drop point can be outside every lane, for example below the last one. Example: "Short / long press" dropped below the Combat lane.

    What is true today: Stage 1 already does this for a Plain action (checked): it goes in the lane under the drop point at that place; with no lane under it, it is connected to the control when one control is shown, and otherwise it goes in the status bar's mode's lane. For flows it is not built yet. Both statements are user-approved.

    - a) (recommended) The lane under the drop point; with none under it, the mode the status bar shows. No spec change: S191 for drops, S189 for Use in Flow Editor and Insert › Flow.... It is Stage 1's rule for Plain actions, used for flows. Effort: one rule in group D's editor insert (contract).
    - b) Always the status bar's mode, wherever the flow is dropped. Changes 16 S191 (user-approved): "where it is dropped". Effort: the same.

    Linked questions: none.

    Where this comes from: contract D question D-Q5 (detail 3.10 i); the plan study's group D question 5; 16 S189, S191.

23. **Where should a flow's boxes land when the flow is connected to a control?**

    What it's about: a flow keeps its boxes' places relative to each other (16 S191). Dropped on empty chart, its top left goes where it was dropped. Dropped on a control's box (or inserted with Use in Flow Editor while one control is shown, or dropped on a page row), the drop point is the control's box itself, so the flow's top left would sit on the control. Example: "Short / long press" (three boxes) dropped onto the T.16000M Button 4 box.

    What is true today: not built yet for flows. A Plain action dropped on a control's box today gets no place of its own and is laid out by the chart after the control (checked; 16 S99 lays out boxes with no place left to right from the control). 16 S191 (user-approved) says the flow lands "in the shape it was saved in with its top left where it was dropped".

    Changes 16 S191 (user-approved) under a) and b): for a connected insert the top left is not where it was dropped.

    - a) (recommended) The box the control connects to (the one open end 1 leads into) is laid out where a new box after that control goes, as a Plain action is today, and the other boxes keep their saved distances from it. The flow lands to the right of the control in its saved shape. In the build plan one step of group D's core insert and its tests. Effort: the contract's plan.
    - b) Every saved place is dropped for a connected insert, and the chart lays out every box (16 S99). The shape the flow was saved in is lost; a flow dropped on empty chart keeps its shape. Effort: the same or less.
    - c) The top left at the drop point itself (on the control's box), the rest by their saved places: 16 S191's words as written. The first box covers the control until it is moved. Effort: the same.

    Linked questions: none.

    Where this comes from: contract D question D-Q6 (section 3.4 step 3); 16 S99, S189, S191, S192; approved picture 09 (the drop on Button 4).

24. **What may a control from the Setup tree be dropped on?**

    What it's about: 16 S204: dragging a control from the Setup tree (the editor's left-hand panel) onto an open end makes the connection; dropped on empty chart it does nothing (16 S63). After an insert, the profile keeps no open end of its own: an open end nobody connected is the left-hand point of a box nothing reaches (your design answer 18: page 16 section 12, the Answers table, row 18; the glossary keeps "open end" for the spot in a flow, and calls this "a box nothing reaches"). Example: after inserting "Short / long press" on empty chart, dragging T.16000M Button 2 from the Setup tree onto the flow's first box.

    What is true today: not built yet: the Setup tree has no drag (checked). Approved picture 09's Setup panel ends with the line "Drag a control onto the chart or onto an open end.", but 16 S204 and S63 (user-approved) say a drop on empty chart does nothing; today's program shows no such line. The design's concept picture e2-5-drag-flow (not one of the 13 approved pictures) says "onto an open end (or any box's input)".

    - a) (recommended) Any box's left-hand point, where connections come in, so a control can be connected to any box this way; the Setup panel's line becomes "Drag a control onto an open end or a box's input." The refusals stay: a control that doesn't fit (S190) and a loop without a Wait box. Adds to 16 S204 and 13 S172 (user-approved: "the box the open end leads into"): any box, not only an open end; and changes picture 09's line (the words go to question 55). Effort: the contract's plan.
    - b) Only the left-hand point of a box nothing reaches (an open end as the checker means it); a box that already has a connection coming in shows the no-drop cursor. Keeps 16 S204's words; picture 09's line still loses "onto the chart" and becomes "Drag a control onto an open end." (the words go to question 55). Effort: the same.
    - c) Keep each open end in the profile file as a new part of the box, so only those take the drop, even after something else connects to that box. A profile file addition, read by groups A and G too. Effort: one or two more agent jobs, about 1-4 min each of Rust written without cargo (timings.md: Agent fix / feature / docs), plus their tests in the batch build.

    Linked questions: question 47 a) also adds a part to the box in the profile file (the ignored hint); with c) here as well, the box gets two new parts.

    Where this comes from: contract D question D-Q7 (risks 5 and 9); 16 S63, S193, S204; 13 S172; design answer 18 (page 16 section 12, the Answers table, row 18); the glossary row "open end"; approved picture 09; concept picture e2-5-drag-flow.

    Upstream: only c) touches another part of the program (the profile file). Upstream's profile file (Release 13 and develop) has no boxes or connections, so it has nothing to compare; the rest is the editor's own.

25. **How should scripts and tests answer the Before you insert box through the control API?**

    What it's about: the control API (application programming interface: the way scripts and the program's own tests drive the program) has one insert action, flowEditor.flow.insert (13 S177). When the item needs a choice, the call answers "asked" and the Before box opens; a test then answers it "with the box's own actions", or the call gives the choice at once with sendTo (a vJoy device) and create (make the missing mode). Example: a test inserts "Toggle by mode" (it sends to vJoy 4 and tests the mode Landing) and wants vJoy 1 and Landing created in one call.

    What is true today: not built yet. Stage 1's insert action takes only a Plain action's name and a place (checked). The control API's argument types are text, whole number, number, on/off and choice (13 S121); there is no type for a list of pairs (gap BF-W2-7 (a), page 16 section 10 on pf-trial2: adding a type is a spec change). The Before box has no actions of its own in the editor yet. 13 S177 (user-approved) names sendTo as "a vJoy device" and create as "make the missing mode".

    - a) (recommended) sendTo as text such as "vJoy 4=vJoy 1" (several pairs joined by commas), create as a single on/off switch that answers all the box's Create checkboxes at once (on selects every one, off clears every one: modes, Logical Device inputs, OSC inputs and targets), and four box actions: Send them to, Create, Insert and Cancel. One call can answer any Before box. Changes 13 S177 (user-approved): sendTo becomes pairs and create covers every Create checkbox. In the build plan 5 new actions (the four box actions and the Setup tree's connection, question 24). Effort: the contract's plan.
    - b) sendTo as one vJoy for every output asked about, create for modes only, and the same four box actions. Keeps 13 S177's words; a flow that needs two different vJoys or a Logical Device input is answered through the box's actions. Effort: the same.
    - c) No choice arguments: tests always answer through the box's four actions. Changes 13 S177 (user-approved): sendTo and create go. Effort: a little less.

    Linked questions: question 26 (what the same call answers for a name that matches nothing).

    Where this comes from: contract D question D-Q8 (section 4); 13 S121, S177; 16 S210; gap BF-W2-7.

    Upstream: upstream has nothing for this: Release 13 and develop have no control API.

26. **What should the control API answer when an insert names an item that doesn't exist?**

    What it's about: flowEditor.flow.insert takes the item by its shown name or its key. A script or test can pass a name no row has, for example "Toggle by mood". Someone using the mouse never meets this: a dragged row always has a name.

    What is true today: Stage 1 answers "not run" with the reason "No Plain action is named Toggle by mood." and shows that sentence in the editor's status bar (checked; no test reads that sentence today). Contract D's first draft changed the answer to the control API's error not_found without asking (cross-check, "Stage 1 behaviour a draft changes without asking", row 2); its revision 1 (the lead's decision that such changes become questions) keeps Stage 1's refusal as its a) and asks this at the end of its section 3.6. 13 S124 (user-approved 2026-12-20) says a name that matches no row is not_found, and 13 S176 and 16 S210 (user-approved) name the Action Library's rows by S124's rule.

    - a) (recommended) not_found, as 13 S124 says for a name that matches no row, with a sentence such as "Nothing in the Action Library is called Toggle by mood." (new words, in question 55; the contract gives none). Changes Stage 1's answer, which today differs from 13 S124. Effort: about the same as b) (the contract's plan with its first draft's answer; no timing data yet).
    - b) Keep Stage 1's behaviour: "not run" with the reason "No Plain action is named <name>." (with flows in the list too, the sentence would need "item" for "Plain action"). Goes against 13 S124's not_found and 16 S210 (both user-approved). Effort: the revised contract's plan.

    This list differs from the revised contract here: 13 S124, S176 and 16 S210 decide it, and under change control a difference between today's code and the spec is fixed in the code. The contract keeps Stage 1's answer so that the Stage 1 tests that pin it and the end-to-end (E2E) tests that read that sentence stay, but no test reads it today (checked).

    Linked questions: question 25.

    Where this comes from: added by the cross-check (section 5.3, row 2); contract D section 3.6, step 1 and its question (revision 1); 13 S124, S176, S177; 16 S210. Contract letters: this a) is the contract's b); this b) is the contract's a).

    Upstream: upstream has nothing for this (no control API in Release 13 or develop).

27. **What should happen to an OSC target that a flow's Send OSC box names and this profile lacks?**

    What it's about: a Send OSC box sends to an OSC target, another program reached at a network address and port that OSC's file keeps. A flow keeps only its boxes, and a Send OSC box holds the target's name and the message's OSC address, not the target's network address or port. 16 S197 and 09 S200 offer a Create checkbox for a missing target. Example: a flow made on another PC sends to the target "Mixer"; this PC's OSC page has no Mixer.

    What is true today: not built yet. The Send OSC box holds the target's id and name, the message's OSC address, its values and its input range, but no network address or port (checked). For a Device Pack the program already lists such a target with "Send OSC goes to a target that isn't here, so it does nothing until you choose another: Mixer." (checked). Contract A's flow file has no place for targets.

    - a) (recommended) The flow file also keeps the network address and port of each OSC target its boxes name; Save as Flow fills them in, and Create makes the target on insert. In the build plan group A's flow file gains a part (written only when the flow has Send OSC boxes), group C's Save as Flow fills it, and group D's check reads it. A flow exported with Export Flow... then carries those network addresses and ports to whoever gets the file. Effort: about 1-4 min of Rust written without cargo in each of groups A and C (timings.md: Agent fix / feature / docs). Adds to 16 S184 (user-approved; found while merging this list): an exported file would also hold each named OSC target's network address and port, which S184's list of what the file holds does not name.
    - b) No Create for targets: the Before box says the target can't come with the flow, in the Device Pack's words above, and the Send OSC box shows red until the person picks another target. Changes 16 S197, 09 S200 and 08 S149 (user-approved): no Create checkbox for an OSC target. Effort: less than a).
    - c) Create makes a target with that name and no address, to be filled in on the OSC page. The target exists but sends nowhere until it is filled in. Effort: about the same as a) for group D, nothing for groups A and C.

    Linked questions: question 1 (the flow file's layout, which gains the part under a)); contract C's Save as Flow (fills it under a)); question 18 (Undo takes back a created target); question 29 (the red mark for a target that is missing).

    Where this comes from: contract D question D-Q9 (risk 5); cross-check section 1.5; 16 S194, S197; 09 S200; 08 S149.

    Upstream: upstream has no OSC (Release 13 and develop), so it has nothing for this.

28. **Which actions count as "already using" a vJoy output when a flow is inserted?**

    What it's about: the Before you insert box warns when the flow sends to an output another action already sends to: "Other actions of this profile use vJoy 1 too, so two inputs may press the same button." (16 S195), and that alone opens the box (S194). The question is which actions count. Example: "Short / long press" sends to vJoy 1 Button 1; in Default, T.16000M Button 3 already sends to vJoy 1 Button 1; the flow is dropped in Combat.

    What is true today: the Device Library's Copy and Restore box says "Other actions of this configuration use ..." (checked). The program's one "used" rule, which the Auto Mapping Tool and a new Map to vJoy use, counts the bindings saved in one mode only; bindings a child mode inherits from its parent are not counted (checked in the code: the contract's "inherited ones included" is not what that rule does today). 16 S195 and 08 S149 (user-approved) say "other actions of this profile".

    - a) (recommended) Every mode of the profile, as 16 S195 and 08 S149 say. The box opens whenever any action anywhere in the profile sends to that output, even in a mode that is never active at the same time. In the build plan the one "used" rule is run for each mode. Effort: about the same as b) (no timing data yet; rough guess).
    - b) The mode the flow is dropped into and the modes it inherits from (contract D-Q11 a). The box opens only when a clash can happen in that mode. Changes 16 S195 and 08 S149 (user-approved): "this profile" becomes "this mode". In the build plan the one "used" rule is extended to inherited bindings. Effort: about 1-4 min more of Rust written without cargo (timings.md: Agent fix / feature / docs).
    - c) Only the mode the flow is dropped into, as the one "used" rule counts today. Changes 16 S195 and 08 S149 (user-approved) in the same way, and a clash with a parent mode's binding is not warned about. Effort: the least.

    Linked questions: question 35 (which vJoy buttons the starter flows send). Under a), a second starter flow that names vJoy 1 Button 1 opens the Before box in any mode; under b) or c) only in the same mode. Contract E's tests that insert a starter with no Before box then need a profile where nothing else uses that output (cross-check seam E-3).

    Where this comes from: contract D question D-Q11 (risk 5); cross-check section 5.2 item 1; 16 S194, S195; 08 S149; 05 S115; approved picture 09 (note 3). Contract letters: this a) is the contract's b); this b) is the contract's a); this c) is new, from the code check.

    Upstream: today's develop's Auto Mapper counts vJoy outputs used in the chosen mode only (its code comment: "vJoy mapping from other modes is considered unused."); Release 13 has no Auto Mapper. Neither has a box like Before you insert.

29. **Which missing things should a box show in red on the chart after an insert?**

    What it's about: after an insert, a box can name something this profile or this PC lacks. 16 S196: a Condition testing a mode the person chose not to create "should stay and show red". 16 S197: keys, network addresses and sounds arrive without a question, "red where it names something this PC lacks". Example: "Toggle by mode" inserted with Create the mode that is missing here cleared: its Condition box tests Landing, which isn't in the profile.

    What is true today: the chart marks a box in red only when its output can't be sent (for example a vJoy this PC doesn't have), using Health's rule (checked; built in Stage 1). Nothing else is marked red (a box in a loop gets an amber warning mark instead, and a box shows one mark at a time). Health counts a red output as Binding output not found (01 S273). 16 S196 and S197 (user-approved) ask for red but give no words. S197 names keys and network addresses as well as sounds, but a key and a network address are not things a PC can lack in a way the program can see: the program sends a key by its code whatever keyboard is plugged in (a key the keyboard layout has no name for is shown as, for example, "Key 30" and is still sent), and it can't know whether a network address answers without sending to it. Contract D gives no reason of its own; this is this list's reading.

    Changes 16 S197 (user-approved) under a): keys and network addresses arrive without a question and are never red; under b) sounds are never red either.

    - a) (recommended) Red, with a one-line reason on the box, for a tested mode, a Logical Device input, an OSC input, an OSC target and a sound file that are missing (the five reasons go to question 55). No mark for a key or a network address, for the reason above. These marks are on the chart only; Health keeps counting outputs only. In the build plan one new rule that the chart reads beside Health's output check. A box has one mark today; which reason shows when a box has two is a design choice below ("Design choices I made", group D). Effort: the contract's plan.
    - b) Only the tested mode is red (S196), nothing else yet. Changes 16 S197's "red where it names something this PC lacks" for everything it names. Effort: less than a).

    The contract's c) ("the user words them") is question 55, so it is not repeated here.

    Linked questions: question 18 (a cleared Create leaves the red), question 27 (whether a target can be missing after an insert), and question 55 (the five reasons).

    Where this comes from: contract D question D-Q12, its behaviour part (risk 5); 16 S195, S196, S197; 01 S273; approved picture 09 (notes 2 and 4: "it shows red until fixed", "untick to leave it red").

## E. The starter set: the nine built-in flows (stage 2)

Contract E: `s2-contract-E-starter-set.md`. Six questions. Picture: 11 (the Action Library window).

30. **What should happen if a starter flow can't be made from the program's actions the way its name suggests?**

    What it's about: the Action Library's Built-in flows group will hold nine ready-made flows (16 S208). A person drags one onto a control's box in the Binding Flow Editor, or selects it and uses Use in Flow Editor, and gets copies of its boxes connected to that control. Each starter flow may use only the actions the program already has, plus Wait (16 S209). Most names match an action directly: Toggle on press (Smart Toggle), Short / long press (Tempo), Double tap for a second button (Double Tap), Axis curve (gentle centre) (Response Curve), Mode shift (Change Mode's "Temporarily switch to mode") and Cycle through modes (Change Mode's "Cycle through these modes"). Three need more thought. Throttle detents is read (contract E, risk 2; neither the spec nor the design says more than the name) as keeping the throttle axis going to vJoy 1 and also holding a button while the throttle sits in a zone, such as its idle zone; no action does that by itself. Two-stage trigger has no action of its own either (question 33). Hold to repeat a key needs a loop through a Wait box. One rule shapes all three: the first box of a flow decides what it fits (16 S167), so Throttle detents must start with a box that takes only an axis, and the button flows with a box that takes only a button.

    What is true today: none of the nine exists yet (not built yet: BINDING-FLOW stage 2). Two of today's actions are the likeliest pieces for the hard ones. A Condition box can already test whether an axis, the control's own axis included, is "between" two values, which is what a detent zone needs; but a Condition takes any kind of input, so it can't be the first box of a flow that must fit only an axis. A Tempo box set to "Activate on press" already presses its short point at once and its long point too when the button is held past its "Long-press threshold (sec)", and lets go of both at the release, which is what Two-stage trigger by time needs. A control's own box can already treat an axis as a button between two limits (Treat as, with its virtual button settings: 16 S85, 05 S193), so a second binding of the throttle could hold a button in one zone; but that is a setting of the control's box, not a box a flow can hold, and a flow file holds no controls (16 S184), so a starter flow can't bring it with it. Whether a draft gives exactly what its name promises is known only once the lead drafts it. 16 S208 (the nine, their order and tags) and 16 S209 (only existing actions and Wait, one open end, all four texts) are user-approved ("the BINDING-FLOW design and its answers"; S209 from design answer 43 a). Gap BF-G39 records your answer 43: the lead drafts each flow from existing actions and you see a picture of each before it is built.

    - a) (recommended) The lead builds the closest flow the existing actions allow, and its picture says plainly what it does; you judge it in the picture. You would see nine pictures, each with its What it does in plain words; a flow that falls short of its name says so there (for example, if Throttle detents can hold a button in only one zone, its What it does says one zone). The build plan does not change: the lead's drafts and your look at the pictures come before the writer starts. 16 S209 (user-approved) asks that each flow do what "its name and its What it does" say, so approving a picture that falls short of its name accepts that flow against those words; giving it a name that fits instead (for example "Throttle detent (idle)") would change 16 S208's name (user-approved), and the picture would ask you. Effort: none beyond the plan (contract E).
    - b) Leave any flow that can't be built as named out of stage 2, to be added later. You would see fewer than nine rows under Built-in flows. In the build plan, the list and count checks follow the shorter list. Changes 16 S208 (user-approved): "these nine built-in flows" would ship as fewer until a later stage. Effort: less than the plan.
    - c) Add a new action for it. You would see a new kind of action in the Add Action list, the Insert menu and the panel's Plain actions (28 instead of 27). In the build plan, a new action (its run code, its settings form, its line in the action list, its Help and its tests) is added outside stage 2's plan; it is a new feature. Changes 16 S209 (user-approved): "made only of actions the program already has (and Wait)", and 05 S3 (user-approved): "the 27 built-in actions ... are the only ones"; the count of 27 in 05 S191 and 16 S127 follows. Effort: one Opus feature agent, 10-16 min (timings.md "Agent fix / feature": "Opus new shared owner or feature"; no row for a whole new kind of action, so this is the nearest kind), plus the spec change, the batch build and your look at its form first.

    Linked questions: question 33 decides what Two-stage trigger does; question 34 (picture 11) depends on how Hold to repeat a key is drafted. Under c), the Plain actions count in the Library (contract B's rows) and picture 11's "Plain actions (27)" change.

    Where this comes from: contract E question E-Q2 (its risk 2 and section 3.3); the plan study's group E question 2; 16 S167, S208, S209; gap BF-G39 (answer 43); picture 11 (11-action-library-window.png).

    Upstream: neither R13 nor today's develop has flows or built-in flows. For a throttle detent, R13 lets an axis's action container act as a "virtual button" between a lower and an upper limit, and today's develop has an action of its own for it, Virtual Button (it takes an axis or a hat and turns a range into a button). This program keeps R13's form as a setting of the control's box (Treat as with its virtual button settings, 16 S85, 05 S193), which a flow can't carry; develop's Virtual Button is not one of its 27 kinds. Under c), develop's Virtual Button is the model for a new action.

31. **Which modes should the built-in flows Mode shift and Cycle through modes switch to?**

    What it's about: Mode shift holds the profile in another mode while the button is held (a Change Mode box set to "Temporarily switch to mode"); Cycle through modes moves to the next mode on each press (a Change Mode box set to "Cycle through these modes"). A Change Mode box names its modes, but a built-in flow can't know a person's mode names. Example: Mode shift names a mode called "Shift", and you drop it on Button 4 of your stick in a profile whose modes are Default and Landing.

    What is true today: the two flows are not built yet. In the program now, a Change Mode box naming a mode the profile doesn't have carries no mark on the Binding Flow Editor's chart (a box there is marked only for an output it can't send to, or a loop); its settings form shows the warning "Mode 'Shift' no longer exists. Pick another mode." (the program's words, written for a deleted mode). When the profile runs, the mode stays as it is and the log gets the line "Mode 'Shift' is not in the profile: the mode was not changed." (05 S93, an older statement with no user tag). The Before you insert box (not built yet) asks about a mode only when the flow tests it with a Condition: 16 S194 and S196 (user-approved, design answers 51 and 53 a), and 08 S149 (user-approved), which says a Change Mode target the profile lacks "is not a reason" because the Run ignores it. Group D's planned red marks (question 29), for modes, also cover only a mode a Condition tests. So contract E's words "the inserted flow shows red until you make the modes" are not what the code or the plans do: under a) below, the inserted flow looks finished on the chart, warns only inside the Change Mode box's settings, and does nothing until you make the modes or pick your own. 16 S209 (user-approved) says each starter flow should do what its name says when it is inserted and the profile runs. 16 S184 (user-approved) lets a flow file hold "no mode names except those a Condition tests"; question 4 (contract A-Q9) asks whether a Change Mode box's own modes may stay.

    Depends on question 4 a), which changes 16 S184 (user-approved): for a) here to work, a flow file must keep a Change Mode box's modes.

    - a) (recommended) The boxes name example modes, and Settings you'll want to change tells you to make those modes or pick your own in the Change Mode box. You would see the flow insert with no question; on a profile without the modes it does nothing until you make them or change the box; the box's settings say "Mode 'Shift' no longer exists. Pick another mode." (question 55 rewords it for a mode the profile never had) and the log says why at the Run. In the build plan, only the two drafts and their texts; the behaviour tests use a test profile that has the modes. No spec change beyond question 4 a)'s change to 16 S184, but a) reads 16 S209's "do what its name says when it is inserted" as holding on a profile that has the modes; b) and c) are the options that make it hold on any profile. Effort: none beyond the plan (contract E).
    - b) The same, and the Before you insert box also offers to make the missing modes a Change Mode box switches to, with the same "Create the mode that is missing here" checkbox, selected at first. You would see the box open on a profile without "Shift", offering to make it under Default. In the build plan, one more rule in group D's check of what a flow needs, with its test, and the box's line for it. Changes 16 S194 and 08 S149 (both user-approved). Effort: no timing data for this rule; rough guess a small addition to one of group D's writers (timings.md "Agent fix / feature": 3-8 min per agent), plus the spec change.
    - c) The two flows also test the mode with a Condition box, so the Before you insert box offers to make it (16 S196). You would see the box open on a profile without the mode, and each of the two flows would have boxes it doesn't otherwise need: the Condition, and, because a Condition takes any input and so can't be a button flow's first box (16 S167), a button-only box in front of it that passes the press on (the nearest is a Wait box at its shortest, 10 ms). In the build plan, the two drafts only. No change to 16 S194 or 08 S149; the Change Mode boxes' own modes still need question 4 a). Effort: none beyond drafting.

    Linked questions: question 4: under its b), every Change Mode target is cleared when a flow is saved or exported, so the two flows would ship with no modes and none of a), b) or c) works as written (each inserted Change Mode box would then show "You haven't chosen a mode yet, so this action does nothing." and be listed in Health, as 04 S46 says for a box left with no target: user-approved 2026-12-24 05:09); ask the two side by side. Question 29 (which missing things show red) marks no Change Mode box's mode under any option, so under a) here the two flows are not marked on the chart. Question 32: the two mode flows send nothing to vJoy. Question 55 has a row for the Change Mode box's warning, which today is written for a deleted mode ("no longer exists") and would also be shown for a mode the profile never had.

    Where this comes from: contract E question E-Q3 (its risk 5); the plan study's group E question 3; 16 S184, S194, S196, S208, S209; 08 S149; 05 S93; picture 09 (09-flow-editor-insert-flow.png) for the Before you insert box.

    Upstream: neither R13 nor today's develop has flows or a Before you insert box. When a mode change names a mode the profile lacks, R13 writes "The mode ... does not exist or has no associated callbacks" to the log and stays in its mode, as this program does (05 S93); today's develop's mode switch does not check that the profile has the mode.

32. **What should "naming vJoy 1 and a button" mean for a starter flow whose output isn't a vJoy button?**

    What it's about: 16 S209 says each starter flow's output boxes name vJoy 1 and a button that Settings you'll want to change tells you to change. That fits the button flows: Toggle on press ends in a Map to vJoy box sending vJoy 1 button 1, and its text says to change the button. It doesn't fit all nine: Axis curve (gentle centre) ends in a Map to vJoy box sending an axis (vJoy 1's X axis, say), Throttle detents sends an axis and probably a button, Hold to repeat a key ends in a Map to Keyboard box and sends a key (F5 in picture 11), not anything to vJoy, and Mode shift and Cycle through modes send nothing to vJoy (a Change Mode box has nothing leaving it).

    What is true today: not built yet. 16 S209 is user-approved (design answer 43 a).

    Changes 16 S209 (user-approved): with a), "naming vJoy 1 and a button" would read "naming what they send (vJoy 1 and the button or axis, a key, or the modes)".

    - a) (recommended) vJoy 1 and whatever the output sends: an axis for the axis flows; Hold to repeat a key names its key, and the two mode flows name their modes (question 31). You would see Axis curve send to vJoy 1's X axis (for example), with Settings you'll want to change telling you to change the axis. In the build plan, one data check reads "vJoy 1" on every Map to vJoy box and the matching word in the text (and "key" for a Map to Keyboard box, contract E 5.1). Effort: none beyond the plan (contract E).
    - b) Every starter flow also sends a vJoy 1 button, so S209 stays word for word. You would see Axis curve, Hold to repeat a key and the two mode flows each carry an extra Map to vJoy box pressing a button the flow doesn't need; the two mode flows would also need a box in front of the Change Mode box, because a Change Mode box has nothing leaving it and the flow has one open end, so something else must come first and lead to both. In the build plan, the drafts of Axis curve, Throttle detents, Hold to repeat a key and the two mode flows, and one data check. Effort: drafting only.

    Linked questions: question 31 (the modes the two mode flows name); question 35 (which button numbers the flows send).

    Where this comes from: contract E question E-Q5 (section 3.4 d, risk 5, and its disagreement 3 with the plan study); 16 S208, S209.

33. **What should Two-stage trigger do?**

    What it's about: on many sticks the trigger has two stages, a first click part-way and a second at full pull, and Windows sees them as two buttons (for example Button 1 and Button 6). The starter flow Two-stage trigger fits one button and has one open end for your control (16 S208, S209), so it gets one button only. Example: you drop it on your trigger, Button 1. (A stick whose trigger already shows two buttons needs no flow for it: each button can be bound on its own.)

    What is true today: not built yet. A Tempo box set to "Activate on press" already behaves as a) describes: its short point gets the press at once, its long point gets the press too when the button is held past the "Long-press threshold (sec)", and letting go lets go of both. 16 S208 tags this flow Advanced, fits a button (user-approved).

    - a) (recommended) One button, by time: stage 1 (vJoy 1 button 1) at the press, and stage 2 (button 2) added when the button is held past a set time; letting go lets go of both. You would see a two-stage trigger on any button, with Settings you'll want to change naming the time and the two buttons. In the build plan, that one draft. Effort: none beyond drafting.
    - b) You describe what it should do before the lead drafts it. In the build plan, that one draft waits for your description. Effort: none beyond drafting, after your words.

    Left out: contract E's own b), a Condition box that tests a second button of the same stick so that stage 2 follows the stick's own second stage. It can't work: a Condition picks its way only when the trigger's own press or release reaches it and does not act when the tested button changes later, and on a two-stage trigger the second click comes after the first, so at the press the second button is not yet held and stage 2 would never be sent.

    Linked questions: question 30 (a flow that can't be built as named).

    Where this comes from: contract E question E-Q6 (its risk 2); 16 S167, S208, S209. Contract letters: this a) is the contract's a); this b) is the contract's c); the contract's b) is left out, for the reason above.

    Upstream: neither R13 nor today's develop has flows or built-in flows. Both have the Tempo setting a) would use: R13's Tempo container offers "Activate on" press or release, and today's develop's Tempo action with Activate on press sends the short actions at the press, adds the long ones at the threshold and lets go of both at the release, as this program's Tempo does.

34. **Should the approved Action Library picture (picture 11) be redrawn?**

    What it's about: picture 11 is the approved drawing of the Action Library window, with Hold to repeat a key selected. The stage 2 build is checked against it side by side before it is installed.

    What is true today: the window is not built yet. Picture 11 differs from the spec and the program in four places (contract E counts the first two of these four; the last two were found for this list):

    - it lists ten built-in flows ("Built-in flows (10)", with Axis with a precision button), but 16 S208 ships nine and drops that one;
    - its How it flows chart for Hold to repeat a key runs from the open end into Map to Keyboard (F5), then into Wait (200 ms) and back to Map to Keyboard; a Map to Keyboard box has nothing leaving it, so that connection can't be made, and a Wait box on a loop sends each round after the wait, so the real draft must take another shape to press the key at once as its What it does says ("it presses a key, waits 200 ms, and presses it again");
    - its Wait box reads "200 ms · while held", where the glossary's chart caption is "200 ms · Hold" ("while held" was dropped from Wait's words on 2026-12-23);
    - its third button reads "Export...", where the program says Export Flow... everywhere (16 S164 already notes this one).

    16 S209's own note describes picture 11's chart ("Map to Keyboard F5, then Wait 200 ms while held, back to the key"). The Stage 1 contract left picture 11 for stage 2's picture compare.

    Changes 16 S209's picture note (user-approved): with a), the note would describe the approved Hold to repeat a key picture instead.

    - a) (recommended) Redraw picture 11 once the nine starter pictures are approved: the nine-flow list, the approved Hold to repeat a key chart, the glossary's Wait caption and Export Flow..., before the stage 2 picture compare. You would see one new picture 11 to approve. In the build plan, one picture redraw by the lead before the compare, and S209's note corrected. Effort: no timing data for a picture redraw; rough guess 5-10 min for the lead, plus your look.
    - b) Keep picture 11 as it is and list the four differences as expected at the compare. You would see no new picture; the compare report would list the four. In the build plan, only the compare's list of expected differences. Effort: none.

    Linked questions: question 30 (how Hold to repeat a key is drafted decides the redrawn chart).

    Where this comes from: contract E question E-Q7 (its risk 4); the Stage 1 contract, section 9; 16 S154, S163, S164, S208, S209; the glossary row "The loop action and its repeat words"; picture 11 (11-action-library-window.png).

35. **Which vJoy buttons should the starter flows send?**

    What it's about: every starter flow that sends to vJoy names vJoy 1 (16 S209). If all of them start at button 1, then inserting a second starter into the same profile (say Double tap for a second button after Toggle on press) finds vJoy 1 button 1 already in use and opens the Before you insert box with "Other actions of this profile use vJoy 1 too, so two inputs may press the same button." (16 S195). That box offers another vJoy (Send them to), not another button, so you would keep vJoy 1 and change the button in the flow's Map to vJoy box after inserting.

    What is true today: not built yet: there is no Before you insert box. The same line, with "configuration" for "profile", is already in the Device Library's Before you copy box ("Other actions of this configuration use vJoy 1 too, so two inputs may press the same button."), and 08 S149 says the plan behind it also serves inserting a flow. 16 S194 and S195 are user-approved (design answer 51).

    - a) (recommended) Every flow starts at button 1 (and button 2 where it needs two); the Before you insert box handles a clash. You would see the first starter insert with no question on a profile whose own bindings don't send to vJoy 1 button 1 (on one that does, the box opens for the first starter too), and a second one that sends to the same button open the box; each flow's Settings you'll want to change tells you to change the button. In the build plan, no change. Effort: none beyond the plan (contract E).
    - b) Each flow has its own buttons (for example Toggle on press button 1, Short / long press buttons 2 and 3, and so on), so no two starters share one. You would see starters insert side by side with no question between them, though one can still clash with your own bindings, and a vJoy set up with fewer buttons than the highest number used would show that output red (08 S149 lists the vJoy buttons a vJoy lacks). In the build plan, the nine drafts' button numbers, their Settings you'll want to change texts and the behaviour tests. Effort: drafting only.

    Linked questions: question 28 (which actions count as "already using" a vJoy output). Question 28 recommends what 16 S195 says, every mode of the profile (contract D had recommended the mode the flow is dropped into and the modes it inherits from, which the cross-check found goes against S195's words). Under question 28 a), a) here opens the box for every second starter on button 1 anywhere in the profile; under question 28 b), only for one dropped into the same mode as the first, or into a mode that inherits from the first one's mode. The more often the box would open, the more b) here is worth.

    Where this comes from: contract E question E-Q8 (its risk 6, and section 3.4 e); cross-check sections 3 (seam E-3), 5.2 and 7.2; 16 S194, S195, S209; 08 S149; picture 09 (09-flow-editor-insert-flow.png).

## F. Preview (stage 3)

Contract F: `s2-contract-F-preview.md`. Ten questions; F-Q1 is settled by the spec, and F-Q11 (the words) is in question 55. Pictures: 06 (Preview) and 05 (running).

36. **How should the Not in Preview line name the profile's script bindings?**

    What it's about: script bindings are the bindings a profile's user scripts add when they load. They don't run in Preview, so the Not in Preview line at the end of the would-send list names them and the Preview bar gives their count, so the person knows what Preview is not showing. Example: a profile with the script rig.py, which binds T.16000M Button 9 in mode Default.

    What is true today: Preview is not built yet. A script's bindings exist only once the script has loaded, and scripts load only when the profile starts: the Run runs each script's own code then, and what the script registers becomes its bindings; a script that can't load stops the Run before it starts. The profile keeps only the list of script files and their settings, not their bindings. 16 S247 (user-approved, answer 60 a): the Not in Preview line "names each script binding (its control and mode)", and the bar shows how many ("2 script bindings aren't in Preview"); script bindings don't run in Preview (06 S103). Loading the scripts for Preview would run their code, and a script that sends something when it loads would really send it, which 16 S249 (user-approved) rules out.

    Flag: Changes 16 S247 (user-approved): with a), until the profile has been run, the line names each script file instead of each binding's control and mode.

    - a) (recommended) Until this profile has run, the line names each script file ("Script: rig.py · its bindings aren't in Preview"); once a Run of this profile has loaded the scripts, it names each binding's control and mode from that Run's list ("Script binding: T.16000M · Button 9 · Mode Default"), kept in memory. No script code runs for Preview. Kept in memory means not saved: after the program restarts, the line names the script files again until the next Run, and if rig.py was changed since that Run the line shows that Run's bindings. Before a Run the bar can count only the script files; contract F doesn't word that count, and question 55 does. Build plan: the draft is written to it (the Preview host keeps the last Run's list of script bindings; the editor words the line). Effort: the draft's own work, nothing extra.
    - b) Preview loads the scripts in a closed-off copy to learn their bindings. The person sees each binding's control and mode at once, as S247 says, but the scripts' code runs every time Preview starts or rebuilds, and nothing can stop a script's own effects (a script that presses a key when it loads would press it). Goes against 16 S249 (user-approved, nothing Preview does reaches a real output) for any script that sends when it loads. Build plan: a new way to load scripts outside a Run, with its own safety tests. Effort: no timing data yet; rough guess 30-60 min of agent work plus a review.
    - c) Script bindings are left off the line, and the bar gives only how many there are (known only after a Run of the profile). Also changes 16 S247 (user-approved). Build plan: a little less than a). Effort: 1-4 min less (timings.md: agent fix).

    Linked questions: F-Q1, under Already settled (an unreadable box is named on the same line); question 55 (the line's and the bar's words; group F reading e, below: one count per kind).

    Where this comes from: contract F, question F-Q2 (its section 3.1, what Preview is built from). Spec 16 S247, S249; 06 S103; page 16 answer 60. Picture 06-flow-editor-preview.png, note 7 ("script bindings are not in Preview"; the picture shows no Not in Preview line).

    Upstream: upstream has no Preview or dry run (no match for one in Release 13 or today's develop). Release 13 runs a profile's scripts (its user plugins) only when the profile starts: each script file is imported then, and what it registers becomes its bindings. Today's develop also runs a script's code when the profile is read, to learn the script's variables, and again when the profile starts. Neither lists a script's bindings before a run.

37. **Should moving boxes or Tidy rebuild Preview?**

    What it's about: while Preview is on, the profile is stopped, so the person can go on editing in the Binding Flow Editor, and each edit rebuilds Preview, which lets go of every control held in Preview. Example: the person clicks T.16000M Button 3's control box so that it says "held (click to release)" and watches a Wait loop repeat F5, then drags a box aside or picks Arrange › Tidy Everything to tidy the chart.

    What is true today: Preview is not built yet. Moving boxes, Tidy Everything, Tidy Selection, Align and Distribute are Undo steps, and the program already marks them as move-only steps: that is how the running lock lets them through while the profile runs. 04 S49 (user-approved): "a place is saved in the profile but is not part of what runs, so moving a box changes nothing a press does". 16 S253 (user-approved, answer 61 a): "Each edit should rebuild Preview": the held controls are let go, the Wait loops and timers end and the memory is forgotten, and Preview stays on with its mode and the states set by hand kept.

    Flag: Changes 16 S253 (user-approved): "Each edit should rebuild Preview" would read "Each edit that changes what runs should rebuild Preview".

    - a) (recommended) Preview rebuilds on every edit the Run would see (boxes, connections, settings, modes, bindings); moving boxes, Tidy, Align and Distribute don't rebuild it. The person can tidy the chart while Button 3 is held, and the Wait loop keeps going. Build plan: the draft is written to it (the editor skips the rebuild for a move-only step). Effort: the draft's own work.
    - b) Preview rebuilds on every Undo step, moves included (16 S253 word for word). Dragging a box lets go of Button 3 and ends the loop. Build plan: one check fewer. Effort: none extra.

    Linked questions: question 43 (what else rebuilds or stops Preview).

    Where this comes from: contract F, question F-Q3; the cross-check, section 5.2 item 4 (a) goes against S253's "each edit", said in the question). Spec 16 S215, S253; 04 S49. Picture 06-flow-editor-preview.png, note 6 ("an edit rebuilds Preview").

38. **When you set a button's state by hand in Preview, should that also press the button?**

    What it's about: in Preview a Condition box tests controls, for example "Button 5 held?". Beside such a Condition the editor shows a line such as "T.16000M · Button 5 (set by hand): held" with a drop-down, so the person can try both sides of the Condition even when Button 5 isn't connected to anything or the stick isn't plugged in. If Button 5 also has bindings of its own, it matters whether choosing "held" there also presses Button 5 and runs those bindings. A Condition can also test Toggled on (on or off, flipped by each press) instead of Pressed.

    What is true today: Preview is not built yet. Today a button's Toggled on state flips only when it is pressed while the profile is running, and is off when a Run starts (02 S41a; glossary row 84). 16 S228 (user-approved): Preview lets the person set by hand the state of any control a Condition tests (Toggled on or Pressed, 05 S161), with a drop-down (held or not held for a button or a key, a value for an axis, a direction for a hat), and the Condition's test uses that state. 16 S226 (user-approved): clicking a control box presses it and clicking it again releases it. 13 S181 (user-approved) gives the control API (application programming interface: how other programs and the program's tests drive this one) the actions `flowEditor.preview.press` and `flowEditor.preview.set {device, control, value?, held?}`, with `held` for a button.

    Adds to 16 S228 (user-approved) under a): beside a Toggled on test the drop-down offers on and off, where S228 lists held or not held for a button; no words change.

    - a) (recommended) Setting a state by hand changes only what the Condition reads: Pressed, or Toggled on when the Condition tests Toggled on. Beside a Pressed test the drop-down offers "held" and "not held" (16 S228); beside a Toggled on test it offers "on" and "off" (new words, question 55). The control API's set action keeps its one `held` argument, read the same way: `held: true` means held for a Pressed test and on for a Toggled on test. For a button or a key it runs no bindings; clicking the control box (or the press action) is the way to press. An axis is the exception: its value both sets the state and moves the axis, so the axis's own bindings do run, as the slider's do (16 S227). The person can try each side of the Condition without Button 5's own bindings running. Build plan: the draft is written to it (Preview's hand-set states, and a way to set Toggled on by hand). Effort: the draft's own work.
    - b) Choosing "held" is a press: it runs Button 5's own bindings too, and Toggled on follows presses only, so a Toggled on test is set by pressing Button 5 the right number of times. Goes against 16 S253 (user-approved), which lets go of held controls on an edit but keeps the states set by hand: under b) the two are the same thing, so an edit would also clear Button 5's hand-set state (and Release all would too, group F reading a, below). Build plan: a little less (no hand-set Toggled on). Effort: 1-4 min less (timings.md: agent fix).
    - c) As a) on screen, but the control API gets a separate `switched` argument for Toggled on, so a script names which state it sets instead of `held` standing for both, and can set Pressed and Toggled on of the same button apart when one Condition tests both. Changes 13 S181's arguments (user-approved). Build plan: one more argument and its pin test. Effort: 1-4 min more (timings.md: agent fix).

    Linked questions: question 39 (the same set action's value for a hat); question 55 (the drop-down's on and off); group F reading a, below (Release all leaves the states set by hand as they are).

    Where this comes from: contract F, question F-Q4 (sections 3.1 `HandState`, 4). Spec 16 S226, S227, S228; 13 S181; 05 S161; 02 S41a. Picture 06-flow-editor-preview.png, note 3 (the Button 5 line).

39. **How should the control API name a hat direction to press in Preview?**

    What it's about: in Preview the person can press a hat direction (for example T.16000M hat 1 pushed north) and set a hat's direction by hand beside a Condition. Other programs and the program's own tests do the same through the control API (application programming interface), which names a control by its device and its control text, such as "button 3" or "hat 1". A hat's control text has no direction in it.

    What is true today: Preview is not built yet. A hat's control text is "hat 1"; the directions the profile file names are north, north-east, east, south-east, south, south-west, west, north-west and center. 16 S226 (user-approved): clicking the control box of a hat direction presses it. 16 S228 (user-approved): the hand-set drop-down gives a direction for a hat. 13 S181 (user-approved): `flowEditor.preview.press {device, control}`, `flowEditor.preview.release {device, control}` and `flowEditor.preview.set {device, control, value?, held?}`, with `value` a number for an axis; it says nothing for a hat.

    - a) (recommended) The control text carries the direction: "hat 1 north" for press and release, and the set action takes a direction word ("north", "center") as its value for a hat. Nothing changes for the person clicking. 13 S181's argument names stay as written; this adds direction words to them. Build plan: the draft is written to it. Effort: the draft's own work.
    - b) Press and release get an optional `direction` argument; the set action takes a direction word as its value for a hat, as in a) (contract F's b) names only press and release). Nothing changes for the person clicking. Changes 13 S181's arguments (user-approved). Build plan: one more argument and its pin test. Effort: 1-4 min more (timings.md: agent fix).

    How a click on a hat's control box picks the direction is the same under a) and b); it is a design choice below ("Design choices I made", group F), which you may overrule.

    Linked questions: question 38 (the set action).

    Where this comes from: contract F, question F-Q5 (section 4, the press and set rows). Spec 16 S226, S228; 13 S181. No picture shows a hat in Preview.

40. **Can a Logical Device control be pressed by hand in Preview?**

    What it's about: the Setup tree on the left of the Binding Flow Editor lists the devices, the Logical Device and its controls among them. In Preview, double-clicking a control there presses it. The question is whether that works for a Logical Device control too, for example the Logical Device's Button 1, whose bindings normally run when a Map to Logical Device box sends to it.

    What is true today: Preview is not built yet. For press-to-find (pressing a real control while the profile runs to find its path), you answered that "pressing finds joystick buttons, axes and hats only, not keys or the Logical Device" (Stage 1 answer 11 a, built in Stage 1). Keys are left out of press-to-find too, yet 16 S226 (user-approved) lets the person press a key in Preview, so 11 a does not by itself decide Preview. 16 S229 (user-approved, proposal 47: a double-click on a control in the Setup tree presses it in Preview): double-clicking "a control in the Setup tree" presses it in Preview, and the Setup tree lists the Logical Device's controls. 16 S238 and 06 S206 (user-approved, answer 67 a): a Map to Logical Device in Preview drives that control's own bindings inside Preview, with the 8-hop limit, and never changes the Run's Logical Device values.

    - a) (recommended) Yes, in Preview only: double-clicking the Logical Device control (or clicking its control box) presses it and runs its bindings inside Preview, as a Map to Logical Device does; nothing leaves the program and the program's Logical Device values stay as they were. Follows 16 S229's words. Build plan: the draft is written to it. Effort: the draft's own work.
    - b) No, as for press-to-find: a Logical Device control is reached only through a Map to Logical Device box; double-clicking it in the Setup tree only selects it and filters the chart, and clicking its control box on the chart doesn't press it either. Narrows 16 S229's "a control in the Setup tree" (user-approved). Build plan: one check in the editor. Effort: 1-4 min (timings.md: agent fix).

    Linked questions: none.

    Where this comes from: contract F, question F-Q6. Spec 16 S226, S229, S238; 06 S206; the Stage 1 answer 11 a (`claude/plans/2026-12-23-binding-flow-stage1-questions.md`, "USER 11 a" in the code). Picture 06-flow-editor-preview.png (the Setup tree lists Logical Device).

41. **Should Preview write the Run's warnings to the user log and the system log?**

    What it's about: when the profile is built to run, the program writes warnings to its log files, the user log (user.log) and the system log (system.log). Preview builds the profile the same way and builds it again after every edit (16 S253), so it would write the same lines again on every edit. Example: a profile with a loop that has no Wait box gets one user-log line naming those boxes each time it is built.

    What is true today: Preview is not built yet. When today's Run is built it writes one user-log line naming the boxes of a loop without a Wait box (06 S199, user-approved), and a system-log line for each unfinished box and each clash of box types (a box reached by inputs of two types, for example a button and an axis; it keeps working as the first type and is not left out); while it runs, it writes one user-log line when a Logical Device loop is stopped at the 8-hop limit. The Not in Preview line already names the loop's boxes and the unfinished boxes with their reasons (16 S247, user-approved); a clash and a stopped Logical Device loop are not on it. No statement says what Preview writes to the logs.

    - a) (recommended) Preview writes no log lines. The logs don't fill with a copy for every edit. The loop without a Wait box and the unfinished boxes are still told on the Not in Preview line; a clash of box types and a Logical Device loop stopped at 8 hops are told nowhere in Preview (a Run of the profile still writes them). Adds one statement. Build plan: the draft is written to it (a quiet setting on Preview's build and on its Logical Device loop line). Effort: the draft's own work.
    - b) The same lines as a Run, on every build and rebuild. Build plan: the quiet setting goes. Effort: 1-4 min less (timings.md: agent fix).
    - c) The system log only, never the user log. Build plan: about the same as a). Effort: about the same as a) (rough guess).

    Linked questions: F-Q1, under Already settled (an unreadable box is also named on the Not in Preview line).

    Where this comes from: contract F, question F-Q7 (its check of the code found that a Run's build writes the log lines above). Spec 06 S199; 16 S220, S247, S253.

    Upstream: upstream has nothing for this: neither Release 13 nor today's develop has a Preview or a dry run (no match for one in either). Both write the same two files, user.log and system.log.

42. **What should a Macro's Open Sound Control (OSC) step do in Preview?**

    What it's about: a Macro box can hold an Open Sound Control (OSC) step, which plays an OSC input as if a message had come in from outside, for example the OSC input "Gear" set to 1. In a Run, that drives the OSC input's own bindings, which can send to vJoy or keys. The question is whether Preview does the same inside Preview, or only lists the step.

    What is true today: Preview is not built yet. Today, in a Run, a Macro's OSC step plays as a synthetic event and drives that OSC input's bindings (09 S159). 16 S219 (user-approved): for the same presses, Preview gives the same sends, in the same order and at the same times, as the Run. 16 S238 (user-approved, answer 67 a) does this for a Map to Logical Device: it drives that control's bindings inside Preview and is listed. 09 S199 (user-approved): nothing Preview does leaves the program as an OSC message, and nothing shows in the OSC Monitor or on the Trace tab's OSC row. 16 S244 lists the outputs the would-send list covers (Send OSC among them) but not this step, which plays an input rather than sending an output.

    - a) (recommended) The step is listed ("would play OSC input Gear = 1") and drives that OSC input's bindings inside Preview, as a Map to Logical Device does; what those bindings would send is listed too. Nothing leaves the program, the OSC Monitor stays empty, and the program's own OSC input values stay as they were. Follows 16 S219 and S238's pattern; adds one statement beside 16 S238 and changes none. Build plan: Preview's OSC part feeds the step into Preview's own engine, with Preview's own OSC input values, instead of only recording it, plus one test. Effort: the contract gives none; rough guess 3-8 min more than the draft (timings.md: agent fix, 3-8 min per agent). (contract F-Q8 b)
    - b) The step is only listed and drives nothing. The person sees the step, but not what its OSC input's bindings would send. Build plan: as the draft is written. Changes 16 S219 (user-approved): Preview would send less than the Run for a macro with an OSC step. Effort: the draft's own work. (contract F-Q8 a, the contract's recommendation, as "the smallest reading of S244")

    Linked questions: none.

    Where this comes from: contract F, question F-Q8; the check of the first question list (2026-12-24) found that the contract's recommendation changes 16 S219, so the options are in a new order: this a) is the contract's b), this b) the contract's a). Spec 16 S219, S238, S244, S245; 09 S159, S199.

43. **What should Preview do when another profile is opened, or when Preview's mode is renamed or deleted?**

    What it's about: the Binding Flow Editor stays open when another profile is loaded, and while the profile is stopped a mode can be renamed or deleted in Manage Modes. Example: Preview is on in mode Combat, and the person loads another profile, or renames Combat to Dogfight, or deletes Combat.

    What is true today: Preview is not built yet. Today, when another profile is loaded, the Binding Flow Editor stays open and follows the new profile, and an open box-settings dialog closes (05 S30, user-approved); when a mode is renamed, the editor follows the new name; when a mode is deleted, an open box-settings dialog of that mode closes with a sentence saying so. 16 S214 (user-approved): Preview is on only while the Flow Editor is open. 16 S253 (user-approved): an edit keeps Preview's mode. 16 S224 (user-approved, answer 59 a): Preview starts in the Startup Mode (04 S52). No statement says what Preview does when the profile under it changes or its mode goes away.

    - a) (recommended) Opening another profile stops Preview, as closing the Flow Editor does (the would-send list is cleared); a renamed mode is followed (Preview stays on, now in Dogfight); a deleted mode puts Preview in the profile's Startup Mode. A rename and a delete are edits, so Preview also rebuilds then, as 16 S253 says (held controls let go). Preview never runs a profile it wasn't started on. Adds a statement. Build plan: the draft is written to it. Effort: the draft's own work.
    - b) Opening another profile rebuilds Preview on the new profile, in its Startup Mode; rename and delete as in a). Preview carries on with a profile it wasn't started on. Adds a statement. Build plan: about the same. Effort: about the same as a) (rough guess).

    Linked questions: question 37 (what else rebuilds Preview).

    Where this comes from: contract F, question F-Q9. Spec 16 S214, S224, S253; 05 S30; 04 S44, S46, S52.

44. **How many lines should the would-send list keep?**

    What it's about: while Preview is on, the list under the canvas headed "WOULD SEND (nothing was sent)" shows what Preview would have sent, newest first, each line with its time, what and where from, for example "13:58:12.418 Key F5 press · Wait, round 3". A Wait loop set to repeat adds a line each round for as long as Preview is on.

    What is true today: Preview is not built yet. 16 S242-S248 (user-approved) say what the list shows and that it is cleared when Preview stops and when the Flow Editor closes; they set no limit.

    - a) (recommended) The newest 1,000 lines; the oldest drop off. Plenty to read back, and the memory Preview uses stays bounded. Adds a limit; changes no statement. Effort: the draft's own work.
    - b) The newest 200 lines. Effort: the same (one number).
    - c) No limit: every line is kept until Preview stops, so a long loop keeps growing the memory Preview uses. Effort: the same.

    Linked questions: none.

    Where this comes from: contract F, question F-Q10 (risk 12). Spec 16 S242-S248. Picture 06-flow-editor-preview.png, note 5 (the list).

45. **Which of picture 06's own words should Preview show on the boxes and lanes?**

    What it's about: the approved picture of Preview (06-flow-editor-preview) shows some words the spec doesn't state. Under the control boxes it shows three different lines: Button 3 "held (click to release)", Button 2 "pressed (click)" and Button 4 "click to press". The Combat lane's title reads "Mode Combat · picked for Preview · inherits from Default", while that lane's Mode gate says "active in Preview". The Default lane's title reads "Mode Default · inherited by Combat", and its Mode gates say "inherited by Combat". The action boxes show what they would send: Map to Keyboard "would press F5", Map to vJoy "would set Button 7 = on".

    What is true today: Preview is not built yet. 16 S226 (user-approved): a "held" line under a control box says whether it is held. 16 S232 (user-approved): Preview's mode says "active in Preview" and another mode "not active" (16 S73's words for an inherited path: a parent's gate that the current child inherits says "active (inherited by <child>)"). 16 S69 (user-approved): a lane is titled "Mode <name>" or "Mode <name> · inherits from <parent>"; Stage 1 built that title without the running picture's (05) "(current)" and "(not current)", and no title says "inherited by". 16 S246 (user-approved): an output this PC can't send to shows in red on its box. The approved pictures set the scope, not each word. Contract F builds the action boxes' "would ..." lines, because the picture shows them and they fit S246's "on its box", and leaves "pressed (click)" and "picked for Preview" open; the picture doesn't say how "pressed (click)" differs from "held".

    - a) (recommended) Two control-box lines only: "held (click to release)" while held and "click to press" while not (the picture's "pressed (click)" read as the same held state, since one click presses and holds, 16 S226). Lane titles as 16 S69, with no "picked for Preview" and no "inherited by Combat"; the Mode gate says "active in Preview" or "not active" as 16 S232 says, and a Default gate that Combat inherits says "active (inherited by Combat)" as 16 S73 says. The action boxes' "would ..." lines as the picture shows them. No change to a statement; a new spec statement recording the boxes' "would" words is added. Build plan: the draft is written to it. Effort: the draft's own work.
    - b) Every word as picture 06 draws it, "pressed (click)", "picked for Preview" and "inherited by Combat" included; "pressed (click)" needs a meaning apart from "held", which you would give. Adds statements beside 16 S226 and S232, and changes 16 S69's lane titles and S73's gate words while Preview is on (user-approved). Build plan: one more state for a control box and more lane and gate words. Effort: 1-4 min more (timings.md: agent fix).
    - c) Only what the spec states: no "would ..." line on an action box except S246's red one; the person reads what would be sent only in the list under the canvas. Build plan: a little less. Effort: 1-4 min less (timings.md: agent fix).

    Linked questions: question 55 (every new sentence).

    Where this comes from: contract F, risk 10 (not in its QUESTIONS list; finding 5 of the check of the first question list asked for it). Spec 16 S69, S73, S226, S232, S246. Pictures 06-flow-editor-preview.png and 05-flow-editor-running.png.

## G. The logic checker and its hints (stage 3)

Contract G: `s2-contract-G-logic-checker.md`. Nine questions; G's two new sentences are in question 55. Picture: 08 (the hints).

46. **Hint 3 and Health's Used twice disagree about keys, mouse buttons and OSC (Open Sound Control) messages: which should give way?**

    What it's about: hint 3 is the amber ! the Flow Editor puts on an output box when two different controls in the same mode set the same output. Picture 08's example: mode Combat inherits from Default; Combat's own T.16000M Button 4 goes to a Map to vJoy box for vJoy 1 Button 5, and Default's T.16000M Button 3 reaches vJoy 1 Button 5 too (through its Tempo and Smart Toggle). So Button 4's Map to vJoy box gets the note "In Combat, vJoy 1 Button 5 is also set by Button 3 (inherited from Default): two controls may fight over it." Health's Used twice is the same idea in the Health window (the toolbar's Health button): it tags each binding line whose output another input also sends in the same mode. The spec says the two are one finding, but today they would count different outputs.

    What is true today: Health's Used twice is built. On pf-trial2 it counts every output an action sends: vJoy, Xbox and Logical Device outputs, and also keys (Map to Keyboard), mouse buttons and mouse motion (Map to Mouse), Send OSC messages and a Macro's key, mouse, joystick and OSC steps. Two controls that both press F5 are tagged Used twice today. The Search window shows no Used twice tag since 01 S196 (built 2026-11-22: "Search has no health part"); the rule written in 01 S161 shows its result in the Health window (the Used twice checkbox, its count, the tagged lines and their Why text), in the answer of health.list (a call of the control API, the application programming interface other programs use to drive this one) and in the profile part of the doctor, the program's one checklist of read-only checks (01 S236, S237). The toolbar's red Health number does not count Used twice (01 S197), so it is not touched. Every released version counts keys, mouse and OSC as Used twice too: the last Python release (1.1.3, 2026-12-06) and the Rust releases up to 2.0.7 (2026-12-21) (checked with git in their Health code). The editor's hints are not built yet. The spec: 16 S263 counts "the same vJoy button, axis or hat, Logical Device control or Xbox button or axis" and says "Keys, mouse buttons and OSC messages are not counted." 16 S264 and 01 S275 say hint 3 and Used twice are the same finding, "so the editor and the Health window never disagree". Your answer 63 says hint 3 "counts last-write-wins outputs, as Health's Used twice", which took for granted that Health already counts only those; it doesn't. 16 S263, S264 and 01 S275 carry the tag "user: the BINDING-FLOW design and its answers" (user-approved); 01 S161 is user-approved and built (D-01-SEARCH-FINISH, 2026-10-12), changed by the same design on 2026-12-23.

    Flag: the recommendation changes 01 S161 and 01 S275 (user-approved; S161 built 2026-10-12), and the glossary row "Health's checks".

    - a) (recommended) Health's Used twice also stops counting keys, mouse buttons and motion, and OSC messages, so Health and hint 3 both count only vJoy, Logical Device and Xbox outputs. A Macro's joystick step (it sends a made-up event for a device's control, not a vJoy, Logical Device or Xbox output) stops counting with them. What you would see: the Health window no longer tags two controls that press the same key, click the same mouse button or send the same OSC message, and its Used twice count drops by those lines; the editor and the Health window agree about which outputs count, as 16 S263, S264 and your answers 42 and 63 say (question 52 has one case where they still differ: two controls feeding one shared box). This version then counts differently from every released version. In the build plan: the one filter goes into Health's rule; Health's own tests and saved expected results that tag key, mouse or OSC lines change with it; Help's Health table ("Two or more inputs send to the same output ...") and the glossary row "Health's checks" get the narrower words. Effort: the filter and the tests contract G marks "question 1" are the same small piece in every option (contract G); a) adds Health's test results and the Help line: no timing data yet; rough guess 5 min more. (contract G-Q1 b, its recommendation)
    - b) The editor asks Health's rule and keeps only vJoy, Logical Device and Xbox outputs; Health keeps tagging keys, mouse and OSC. What you would see: two controls pressing F5 are Used twice in the Health window but get no hint in the editor. In the build plan: the filter sits on the editor's side only. Effort: the smallest. Changes 16 S264 and 01 S275 (user-approved): the two would disagree for keys, mouse and OSC. (contract G-Q1 a)
    - c) Hint 3 counts what Health counts, keys, mouse and OSC included. What you would see: hint 3 also marks a Map to Keyboard box when another control in that mode presses the same key. Effort: the same as b). Changes 16 S263 (user-approved): its last sentence goes. (contract G-Q1 c)

    Linked questions: question 52 (which box of the group gets the mark) is asked the same way whatever is chosen here; the test that compares Health's Used twice lines with hint 3's boxes is written to the answer here.

    Where this comes from: contract G question G-Q1 (its risks 1 and 14); the plan study's group G question 1 (merged). Spec: 16 S263, S264; 01 S161, S196, S197, S275; answers 42 and 63 (page 16 section 12). Picture 08-flow-editor-hints.png (mark 3).

    Upstream: Joystick Gremlin R13 and today's develop have no Health window and no Used twice check (checked with git). R13 only lists the vJoy inputs no binding uses, to offer a free one when a Remap action is added; develop's automatic mapper likewise skips vJoy inputs already used in the same mode. Neither looks at keys, mouse or OSC, and neither tells the person that two inputs set one output.

47. **Where in the profile file is an ignored hint kept?**

    What it's about: each hint's mark has a right-click menu with Ignore This Hint (16 S269). An ignored hint loses its mark, stops counting in "Hints: n", and stays ignored after the profile is saved and opened again. Example: you ignore "Two controls feed this Tempo ..." on the Tempo box fed by T.16000M Button 3 and TWCS Button 6; the next time you open the profile, that Tempo has no mark. The person never sees where this is written unless they open the profile file in a text editor.

    What is true today: not built yet. The profile file is version 17 (16 S3; 04 S25: the program reads only version 17). On pf-trial2 a box in the file holds its settings plus three kinds of line the program writes itself, apart from the settings: its place on the chart, its connections and its mode lane. It has no place for an ignored hint. The program already keeps a box in the file whole, so a line it doesn't know passes through a save unchanged. The spec: 16 S269 keeps the ignore "in the profile on that box and that kind of hint, as a saved change that makes no History entry and marks the profile as changed"; 16 S259: hints are not saved, with this one exception. Both user-approved, not built yet.

    - a) (recommended) On the box itself: one short line per ignored kind of hint, after the box's lane line (after its connections when it has no lane), as an addition to the version 17 layout (reported as an addition). What you would see: nothing new; the ignore stays with the box when you move it or change its settings, and a copy of the box (Duplicate, Save as Flow, inserting a flow, the built-in flows, a Device Pack export) starts with no ignored hints. In the build plan: the part that reads and writes a box's own lines learns the new line; a box's settings window never sees it; History and the "same configuration" checks skip it the way they skip a place. Effort: contract G's file group as drafted (1 new and 4 changed program files, about 12 tests). (contract G-Q2 a)
    - b) One list for the whole profile, naming each box and kind. What you would see: the same as a). In the build plan: every import and copy gives the copied boxes new ids, so the one part that renumbers ids must also renumber this list, or an ignore would point at the wrong box. Effort: a) plus one more kind of id to renumber and its tests; no timing data yet; rough guess 3-5 min more. (contract G-Q2 b)
    - c) Raise the profile file to version 18, with a)'s line. What you would see: every version 17 file saved so far (Stage 1's test profiles) would be "old" to the reader. In the build plan: the reader's and writer's version and the converter's version checks change. Effort: the largest of the three; no timing data yet; rough guess 5-10 min more than a) (the reader's, writer's and converter's version checks and their tests). Changes 04 S25 and 16 S3 (user-approved: the program writes and reads version 17). (contract G-Q2 c)

    Linked questions: question 24 c) keeps each open end in the profile file as a new part of the box; if both that and a) here are chosen, the box gets two new kinds of line in version 17, both reported as additions. Question 51: under any answer here the ignore is saved in the profile file, which is what 04 S49's lock covers.

    Where this comes from: contract G question G-Q2 (section 3.2); the plan study's group G question 2 (merged); the cross-check sections 1.4 (copies of the box) and 7.2 (the link with D-Q7). Spec: 16 S3, S259, S269; 04 S25.

    Upstream: R13's profile file (version 9) and develop's (version 17 of develop's own layout, a different file from this program's version 17) keep no hints and nothing ignored on an action. develop works out each action's own warnings about its settings each time it draws the action, and never saves them (checked with git).

48. **How is the short pause before the "Nothing reaches this box" mark made?**

    What it's about: hint 4 marks a box that no connection from any control reaches ("Nothing reaches this box: no connection comes in."). A box you have just dropped on the chart is unreached until you connect it, so 16 S266 says its mark appears only after the box has stayed unreached for a short pause after the last edit; otherwise every new Response Curve would flash a mark while you wire it. Something must count that pause, and the program's tests must never wait on a real timer.

    What is true today: not built yet. 16 S266 (user-approved, proposal 43) asks for the pause, and the glossary row "hint" says the same. Boxes left behind by a Delete are meant to show this hint after the pause too (16 S9, S82).

    - a) (recommended) One timer in the chart restarts on every edit; when it runs out it tells the editor the hints have settled, and the mark appears. Tests tell the editor "settled" directly and never wait. What you would see: the mark appears the pause after your last edit. In the build plan: one timer in the chart and one "settled" flag in the editor. Effort: the smallest (contract G). (contract G-Q3 a)
    - b) The editor stamps each edit with the program's clock and shows the mark once the pause has passed; tests move the test clock. The chart still needs a one-shot timer to look again at the due time. What you would see: the same as a). Effort: a little more than a) (a time stamp and a timer). (contract G-Q3 b)
    - c) No pause: the mark shows at once. What you would see: a new box shows the amber ! until you connect it. Changes 16 S266 (user-approved). Effort: less than a), no timer to write; no timing data yet; rough guess under 1 min less. (contract G-Q3 c)

    Note: a) and b) look the same to you; they differ only in how the build counts the pause. The cross-check did not list this among the lead's own choices, so it is asked here.

    Linked questions: question 49 (how long the pause is; it applies under a) and b)).

    Where this comes from: contract G question G-Q3; the plan study's group G question 3 (merged). Spec: 16 S9, S82, S265, S266; proposal 43. Picture 08-flow-editor-hints.png (mark 4: the Response Curve in mode Combat).

49. **How long is that pause?**

    What it's about: the same mark as question 48: how long a box must stay unreached after your last edit before "Nothing reaches this box" shows on it.

    What is true today: not built yet. 16 S266 and proposal 43 say "a short pause" and "a moment", with no number. The Flow Editor's lights already fade 2 seconds after a press, with no setting for the time (16 S107, user-approved; Stage 1, on pf-trial2).

    - a) (recommended) 2 seconds, the same as the lights' fade after a press. What you would see: the mark appears 2 seconds after your last edit: one timing you already know from the editor. Effort: one number, the same in every option. (contract G-Q4 b, its recommendation)
    - b) 1 second. The mark shows sooner, but may appear while you are still reaching for the next connection. (contract G-Q4 a)
    - c) 3 seconds. (contract G-Q4 c)

    This adds a number; no statement changes under any option.

    Linked questions: question 48 (under its c) there is no pause, and this question falls away).

    Where this comes from: contract G question G-Q4. Spec: 16 S107, S266; proposal 43.

50. **Which boxes count as "a timing box" for hint 2?**

    What it's about: hint 2 marks a Tempo, a Double Tap or a Macro that repeats while held when two or more different controls feed it, because their presses mix in its one memory; a Smart Toggle fed by two controls never gets it, because a shared toggle is a normal use (16 S262). Picture 08's example: the Tempo fed by T.16000M Button 3 and TWCS Button 6 gets "Two controls feed this Tempo: their presses mix (they share one memory). Fine if you meant it." The checker needs to know which kinds of box are on that list.

    What is true today: the hint is not built yet. The action registry (Stage 1, on pf-trial2) declares facts for each of the 27 kinds of action, among them "is a timing box"; that fact is true for 4 kinds: Tempo, Double Tap, Macro and Wait. So it also covers Wait, which 16 S262 does not name, and every Macro whatever its Repeat setting (Hold, Count, Toggle, or played once), where S262 names only a Macro that repeats while held (Repeat: Hold). A Macro's Repeat setting is read by the Macro's own code, which the part of the program where the checker lives cannot reach. Nothing in the program reads "is a timing box" yet (only the registry's tests, two of which say Wait is one, and the golden table, a saved copy of every kind's facts that core's own tests read in place of the real registry). The spec: 16 S14 already defines the words: "a timing box (Tempo, Double Tap, a Macro that repeats while held)", so today's fact differs from the spec (a gap to fix, by the change-control rule, not a reason to change the spec). 16 S262 (user-approved, answer 62) and 16 S49 ("the logic checker's hints should know which boxes keep a memory and which are timing boxes", from facts the registry declares; answer 12).

    - a) (recommended) The registry's own "is a timing box" fact is corrected to 16 S14's list: true for Tempo and Double Tap, true for a Macro only while its Repeat is Hold (the Macro's own file answers that from its settings), false for every other kind, Wait included. The checker reads that one fact, as 16 S49 says. The registry's guard test pins the list and fails when a new kind leaves it out, so the list never has to be kept by hand. What you would see: exactly 16 S262's list gets hint 2. In the build plan: one more small writer group changes the fact's line in each of the 27 kind files and in the registry (the Macro's becomes a check on its settings; the two tests that say Wait is a timing box, and the golden table, change with it), merged after Preview's first batch (which edits two of the same kind files). Effort: one Sonnet writer without cargo, 1-4 min (timings.md: agent fix, "Rust fixes without cargo"), plus its own merge step. No statement changes. (contract G-Q5 b, its recommendation, changed by the check of this list: contract G adds a second fact, "two controls feeding it mix their presses", beside "is a timing box"; correcting the one fact keeps 16 S14 and S49's words and leaves no fact that nothing reads.)
    - b) The checker uses "is a timing box" as it is today, leaves Wait out by name, and reads a Macro's Repeat setting from the saved file by the setting's name. What you would see: the same as a). In the build plan: no new writer group, but the checker names a kind and is a second reader of a Macro setting, so a new timing kind would have to be added to the checker by hand, and the registry's fact keeps differing from 16 S14. Effort: the smallest. (contract G-Q5 a)
    - c) "Is a timing box" as it is. What you would see: a Wait box and every Macro fed by two controls also get hint 2. Changes 16 S262 and 16 S14 (user-approved). Effort: the smallest, as b) without its two rules; no timing data yet; rough guess under 1 min. (contract G-Q5 c)

    Linked questions: question 54 (its a) also adds a declared fact to every kind; if both a)'s are chosen, one registry writer group does both).

    Where this comes from: contract G question G-Q5 (its risk 6); the plan study's group G question 5 (merged); the cross-check section 4 (the registry group after Preview's first batch). Spec: 16 S14, S49, S262; answers 12 and 62. Picture 08-flow-editor-hints.png (mark 2).

    Upstream: R13 and develop declare no such facts. develop's actions each report warnings about their own settings (for example Dual Axis Deadzone's "Both axes must be assigned."), never about what feeds them (checked with git).

51. **Is Ignore This Hint an Undo step, and can it be used while the profile is running?**

    What it's about: you right-click a hint's mark and pick Ignore This Hint, or, with View › Show Ignored Hints selected, Stop Ignoring This Hint (16 S269, S270). Two things are open: whether Edit › Undo takes an ignore back, and whether the menu item works while the profile is running, for example while you watch your presses light the chart.

    What is true today: not built yet. 16 S269 says an ignore is saved in the profile, marks it as changed and makes no History entry; it says nothing about Undo or the running profile; 16 S270 gives Stop Ignoring This Hint as the way back. 04 S49 holds your words "you must stop a running profile to edit anything in the profile" (2026-12-13) and your boundary answer 1a: what is saved in the profile file is locked while the profile runs. It names two places the lock lets through: a box's place in the Flow Editor (moving boxes and tidying, because a place is saved in the profile but is not part of what runs) and the OSC page's feedback steps. The lock is built (2026-12-17); its Flow Editor part is Stage 1 code on pf-trial2, where a move of boxes is allowed while running and is an Undo step. An ignore is saved in the profile file (16 S269), so answer 1a locks it; 16 S92 says the same for the Flow Editor ("Nothing saved in the profile should change, except moving boxes and tidying"). 16 S89 lists what one Undo step is (a wiring change, an OK in a box's settings, a Delete, a move, Tidy, Align or Distribute, and the binding pages' own changes); an ignore is not on the list. All user-approved. So the spec already gives a) below for both halves; the question is asked because contract G recommended b), which changes 04 S49.

    - a) (recommended) Not an Undo step, and greyed out while the profile is running, like every other change saved in the profile. What you would see: while the profile runs, the mark's menu shows Ignore This Hint greyed; stop the profile to use it. Edit › Undo never takes an ignore back; Stop Ignoring This Hint does. View › Show Ignored Hints still works while running (it is the window's own view, kept in the window memory, not in the profile). In the build plan: the ignore step refuses while the profile runs. Effort: the same in every option (contract G: the ignore step and its two tests). No statement changes. (contract G-Q6 c; contract G recommended its a), which is b) here)
    - b) Not an Undo step, and allowed while the profile is running, because an ignore changes nothing that runs, like a box's place. What you would see: Ignore This Hint works while you watch presses. Changes 04 S49 and 16 S92 (user-approved): a third place the lock lets through, against your words and your boundary answer 1a. (contract G-Q6 a, its recommendation)
    - c) An Undo step named "Ignore hint", greyed while the profile is running. What you would see: Edit › Undo takes back the last ignore, like an edit. Effort: as a) plus the step's name. Changes 16 S89 (user-approved): a new kind of step on its list. (contract G-Q6 b)

    Why this list recommends contract G's c) rather than its a): it keeps 04 S49, 16 S89, S92 and your answer 1a as they are; the cost is stopping the profile before ignoring a hint.

    Linked questions: question 47 (where the ignore is saved: in the profile file under every answer there).

    Where this comes from: contract G question G-Q6; finding 2 of the check of the first question list (a third exception, and the boundary answer 1a). Spec: 16 S89, S92, S269, S270; 04 S49.

    Upstream: R13 and develop have no Undo and no hints to ignore (checked with git: no Undo code in either). R13 does not lock editing while a profile runs: the one running check found in its main window turns off picking an input by pressing it, and the running code is built from the profile when it starts. No such lock was found in develop either.

52. **Which box gets hint 3's mark, and what does the note say when three or more controls set one output?**

    What it's about: when two controls set one output in a mode, 16 S263 marks "the output box of the control the mode runs second", with a note naming the other control. In picture 08 the mark is on Combat's own T.16000M Button 4 box (Map to vJoy, vJoy 1 Button 5), and the note names Button 3, inherited from Default; Button 3's own Map to vJoy box, drawn in the Default lane, has no mark.

    What is true today: not built yet. A mode has no order in which it runs its controls, so "the control the mode runs second" has nothing to follow. 16 S273 already gives the chart's order for going through the hints: mode lanes top to bottom, then the controls, then left to right. 16 S263 is user-approved.

    One case contract G does not name: two controls that reach one output through one shared box. In picture 08's Default lane, Button 3 and TWCS Button 6 both feed the Tempo, whose short side goes through the Smart Toggle to the one Map to vJoy box for vJoy 1 Button 5. Health's Used twice groups by output and mode, not by box, so it tags both lines in Default today (checked in its code). Contract G takes the group's boxes from Health's lines, so a shared box makes a group of one box. Picture 08 draws no hint 3 in Default (the Tempo's hint 2 tells of the mix). The same holds for two controls connected straight to one Map to vJoy box, where no hint 2 applies: holding one and releasing the other turns the button off. Also, Combat inherits TWCS Button 6 as well as Button 3 (it binds neither), so the Combat note names both under a) and b); picture 08's note and its inherited box name only T.16000M's controls.

    Flag: every option, the recommended one included, changes 16 S263 (user-approved). Under a) its words "the control the mode runs second" become "each control after the first in the chart's order"; under b) "the last control in the chart's order"; under c) "each control"; under d) as a), plus "and a box that two controls reach together". Under a) the shared-box case also goes against 16 S264 and 01 S275 (user-approved: the editor and the Health window never disagree): Health tags two lines that the editor gives no hint 3.

    - a) (recommended) The chart's order (16 S273's): the first box of the group has no mark; every box after it gets one, its note naming each earlier control ("In Combat, vJoy 1 Button 5 is also set by Button 3 and Button 6 ..."). What you would see: picture 08 as drawn, since Default's lane comes first, except that the Combat note also names TWCS Button 6. A shared box is the only box of its group, so it gets no hint 3 mark: in picture 08's Default lane and with two controls straight into one Map to vJoy box, the editor shows no hint 3 while Health tags both lines. Effort: as drafted (contract G). (contract G-Q7 a)
    - b) Only the last box of the group in the chart's order gets the mark, naming all the others. What you would see: with three controls on one output, one mark. A shared box is also the last box of its group, so it gets the mark (in picture 08 the Default lane's Map to vJoy for vJoy 1 Button 5 is marked too, naming TWCS Button 6). Effort: the same. (contract G-Q7 b)
    - c) Every box of the group gets a mark naming the others. What you would see: Button 3's Map to vJoy box in the Default lane is marked too, with a note about Combat, and a shared box is marked as in b). Effort: the same. (contract G-Q7 c)
    - d) As a), and a shared box is marked too: when two or more controls reach one output through one box, that box gets hint 3's mark, its note naming the controls ("In Default, vJoy 1 Button 5 is set by Button 3 and Button 6 through this box: two controls may fight over it."). What you would see: picture 08 as drawn, plus a hint 3 mark on the Default lane's Map to vJoy for vJoy 1 Button 5 (beside the Tempo's hint 2, which tells of the same mix); the editor and the Health window then agree in this case too, so 16 S264 and 01 S275 hold. In the build plan: one more rule in the checker (a group whose boxes are one shared box) and its test, and the note's new sentence goes to question 55. Effort: no timing data yet; rough guess 1-4 min more than a). (new: the check of this list found the shared-box case after contract G was written)

    Linked questions: question 46 (which outputs count).

    Where this comes from: contract G question G-Q7 (its risk 7; the note with three or more controls was folded into it from risk 11); the shared-box case from this list's check. Spec: 16 S263, S264, S273; 01 S275. Picture 08-flow-editor-hints.png (mark 3).

53. **When a click on "Hints: n" goes to a hint that the filter hides, how far is the filter widened?**

    What it's about: each click on "Hints: n" in the status bar selects the next hint's box, brings it into view and shows its note (16 S273). If you have picked one control in the Setup tree, the status bar says, for example, "Showing: T.16000M · Button 3" (on pf-trial2; a whole device picked reads "Showing: T.16000M (4 controls)", the spec's example in 16 S63), and the next hint's box may be hidden. 16 S274 says the filter is widened "to show it", as a view change only that is not an Undo step.

    What is true today: hints are not built yet. The filter is Stage 1 code on pf-trial2: picking a control shows only its paths; View › Show Everything shows every path again; View › Show Only the Picked Control does what picking does (16 S63). 16 S274 is user-approved (answer 65).

    - a) (recommended) Switch to Show Everything. What you would see: the status bar says "Showing: everything (...)", and the hint's box is selected and in view; pick a control again to narrow it. Effort: one branch (contract G). (contract G-Q8 a)
    - b) Switch to the hint's own control, as if you had picked it; a box nothing reaches has no control, so Show Everything for those. What you would see: the view stays narrow but jumps from control to control. Effort: one branch, a little more. (contract G-Q8 b)
    - c) Keep the filter and say "This hint is hidden by the filter." What you would see: the click does not show the box. Changes 16 S274 (user-approved). Effort: one branch, as a), plus the new sentence (question 55); no timing data yet; rough guess under 1 min. (contract G-Q8 c)

    Linked questions: none.

    Where this comes from: contract G question G-Q8. Spec: 16 S63, S273, S274; answer 65. Picture 08-flow-editor-hints.png (the status bar).

54. **For hint 5, do two ways out of one box that never fire on the same press count as "two paths"?**

    What it's about: hint 5 marks a box that keeps a memory or sends an output when one press reaches it by two paths: "One press reaches this box by two paths, so it runs twice. Fine if you meant it." (16 S267). Some boxes send a press on by only one of their points at a time: a Condition's true or false, a Tempo's short or long, a Double Tap's single or double, a Chain's steps. Example: a Condition whose true and false both lead, through different boxes, to the same Map to vJoy for vJoy 1 Button 7. One press takes only one side, so the box runs once, but a plain count of paths would say "runs twice".

    What is true today: not built yet. The registry (Stage 1, on pf-trial2) declares each kind's points, but not whether one press leaves by only one of them. Other kinds send on by several points at once: Dual Axis Deadzone sends its first and second points on every event (checked in its code), and contract G names Hat as Buttons too. 16 S267 is user-approved (answer 2, proposal 9).

    Flag: the recommendation changes 16 S267 (user-approved): "through different paths" would leave out paths that split only where a box sends a press one way or the other.

    - a) (recommended) Each kind declares a new fact, "one press leaves by one point", and the checker leaves out pairs of paths that split only at such a box. What you would see: no "runs twice" note where a box cannot run twice. In the build plan: the same registry writer group as question 50 a) (one more line in each of the 27 kind files). Effort: shared with question 50 a); alone, one Sonnet writer without cargo, 1-4 min (timings.md: "Rust fixes without cargo"). (contract G-Q9 b, its recommendation)
    - b) Count every pair of paths. What you would see: the Condition example gets the hint, which ends "Fine if you meant it", and Ignore This Hint hides it. Effort: the smallest; no registry change. No statement changes. (contract G-Q9 a)
    - c) Leave out pairs that split at any box with two or more points, with no registry change. What you would see: a real "runs twice" after a Dual Axis Deadzone or a Hat as Buttons gets no hint. Effort: small. Changes 16 S267 (user-approved) the same way as a), with a wider rule. (contract G-Q9 c)

    Linked questions: question 50 (its a) shares the registry writer group).

    Where this comes from: contract G question G-Q9 (its risk 5). Spec: 16 S267; answer 2; proposal 9.

    Upstream: as in question 50: R13 and develop declare no such facts and have no check across boxes.

## All groups: the new words (one question)

55. **Are the drafts' new sentences right?**

    What it's about: the sentences the person reads that the spec doesn't word: messages in the Action Library window and the docked panel, the Save as Flow box's note, the Import message, the Before you insert box, red reasons on boxes, Preview's lines and the control API's answers (the control API, application programming interface, is how other programs and the program's own tests drive it). Example: you drop three files onto the Action Library window and one was made by a newer version of the program; the message says "Short toggles.gflow can't be imported: it was made by a newer version of the program." The cross-check put every group's "are these words right" question into this one.

    What is true today: none of these sentences is in the program yet (not built yet: BINDING-FLOW stages 2 and 3). The spec gives forms for some of them (named in the last column) and no words for the rest. The statements named are user-approved (the BINDING-FLOW design and its answers), most with details decided by the lead.

    | Group | Where you see it | The new words | What the spec gives |
    |---|---|---|---|
    | A | the Import message, reason 1 (16 S186) | "it isn't a flow file" | the form "<file> can't be imported: <reason>." and four reasons, no words |
    | A | the Import message, reason 2 | "it is damaged" | as above |
    | A | the Import message, reason 3 | "it was made by a newer version of the program" | as above |
    | A | the Import message, reason 4 | "it uses an action this program doesn't have (<action>)" | as above |
    | A | an item whose file was deleted by hand since the list was read | "That's no longer in the Action Library." | nothing |
    | A | Save or Rename with no name, through the control API (the Save box itself needs a name, 16 S178) | "A flow needs a name." | nothing |
    | A | the log line for an unreadable folder file (16 S176) | "Action Library: <file> can't be read: <reason>; it is left out of the list." | one log line, no words |
    | A | Rename to a name Imported already holds (only under question 6 a) | "A flow called <name> is already in Imported." | the Mine sentence is 16 S183's |
    | B | the control API's reason for duplicate on a Plain action (its menu has no such row) | "A Plain action can't be duplicated." | 16 S173 has the phrase; the sentence is new |
    | B | the control API's reason for rename and describe on a Plain action | "A Plain action can't be renamed." | nothing |
    | B | the control API's reason for export on a Plain action | "Only a flow can be exported." | nothing |
    | B | the control API's reason for show in folder on a built-in (only under question 8 a) | "A built-in has no file." | nothing |
    | B | why Use in Flow Editor is greyed with nothing selected | "Select a row first." | 13 S121's own example sentence |
    | B | Delete... on a Mine or Imported item | title "Delete <name>?", text "<name> is removed from Mine." (or "from Imported."), last line "This can't be undone.", a red Delete button and Cancel (Cancel has the focus) | the form is 01 S140; the last line is 16 S174; the title and text are new |
    | B | the facts line under the name in the details | the pieces "fits a button or an axis", "fits any control", "a flow of 1 box with no open end" | the form is 16 S162 and glossary row 290; these pieces are new |
    | B | a Plain action's details (16 S166) | "Fits a button, an axis or a hat" and "Connection points: short, long" | the content is 16 S166; the words are new |
    | C | the Save as Flow note, several open ends | "2 open ends: where the connections into Tempo (Button 3's Claim) and into Wait (Map to Keyboard) came from." | 16 S181 gives one form: "n open end(s): where the connection into <box> came from (<where>)." |
    | C | the note, no open end | "No open ends: nothing comes into these boxes from outside." | nothing |
    | C | the note, what "(<where>)" names | for a control's path its Claim gate, "(Button 3's Claim)", or its Mode gate, "(Button 3's Mode gate)", when the path has no Claim gate (every output on it is an Xbox output, 16 S71); never the Pause gate (16 S75); for a box you didn't select, its name, with the point when it has several: "Tempo (long)" | picture 10 draws "(Button 3's Claim)" |
    | C | the note, the counts | "1 open end" and "2 open ends"; "1 connection to boxes you didn't select isn't kept." and "2 connections to boxes you didn't select aren't kept." | 16 S181: "n open end(s)" and "n connection(s) to boxes you didn't select aren't kept." |
    | C | the note, controls selected with the boxes (only under question 14 b) | "1 control you selected isn't part of a flow." and "2 controls you selected aren't part of a flow." | nothing |
    | C | the Import message, a file of another kind among the files | "x.zip: Only .gflow files can be added here.", one line per file, in the same message as the "can't be imported" lines | 16 S186 and S187 give the two sentences, not one message holding both |
    | C | the Windows Open and Save boxes | titles "Import Flow" and "Export Flow"; file type "Flow files (*.gflow)" | nothing |
    | D | the Before box, under Create the mode that is missing here | "It will be made under Default." | 16 S196 says the box should say so; picture 09 shows no such line |
    | D | the same, when the profile has no mode called Default | "It will be made at the top." | nothing (the Device Pack import says "... was added at the top level.") |
    | D | the Before box's closing line when nothing is connected | "Inserting only adds: copies of the flow's n boxes, where you dropped it. Nothing in your profile is replaced. One Undo takes the whole insert back." | the connected form is in picture 09 |
    | D | the control API, a name several items share | "<n> items are called <item>: <keys>." | 13 S124 and 16 S210: bad arguments listing the keys |
    | D | the control API, a name no item has (only under question 26 a) | "Nothing in the Action Library is called <name>." | 13 S124: not_found, no words |
    | D | the Setup panel's foot line (only under question 24 a) | "Drag a control onto an open end or a box's input." | picture 09: "Drag a control onto the chart or onto an open end." |
    | D | the same line (only under question 24 b) | "Drag a control onto an open end." | as above |
    | D | red reasons on a box (only under question 29 a) | "The mode Landing isn't in this profile.", "The Logical Device has no Button 3.", "OSC has no input /fader/1.", "OSC has no target Mixer.", "The sound <file> isn't on this PC." | 16 S196 and S197 ask for red, no words |
    | E | a Change Mode box's warning in its settings, for a mode it names that the profile doesn't have (questions 4 a and 31 a: a flow can bring such a mode) | "Mode 'Shift' isn't in this profile. Make it in Manage Modes or pick another mode." (one sentence for a deleted mode and for one the profile never had, since the box can't tell them apart) | the program's existing words, "Mode 'Shift' no longer exists. Pick another mode.", written for a deleted mode; no statement holds them |
    | F | the control API's answer to a press, set or mode change while Preview is off | "Preview isn't on." | nothing |
    | F | starting Preview with no profile open | "No profile is open, so there is nothing to preview." | nothing |
    | F | the status bar when Preview can't be built at all (16 S221) | "Preview didn't start: <the build's error>. Fix what it names, then select View › Preview again." (contract F's draft said "Fix that box's settings", written before F-Q1 was settled: an unreadable box no longer stops Preview, 16 S5, S220, so the sentence no longer names a box) | 16 S221: what happened, why and what to do, no words |
    | F | the would-send list's host outputs (16 S245) | "would play <file>" (the spec's example), "would say "<text>"", "would send OSC <address> <values>", "would run <program>", "would load <profile file>" | only "would play" |
    | F | under a control box (16 S226) | "held (click to release)", "click to press" | picture 06 (question 45) |
    | F | the hand-set drop-down beside a Toggled on test (only under question 38 a or c) | "on", "off" | 16 S228: "held or not held" for a button |
    | F | the Not in Preview rows (16 S247) | "Script binding: T.16000M · Button 9 · Mode Default"; "Tempo, Smart Toggle: they loop without a Wait box"; under question 36 a) "Script: rig.py · its bindings aren't in Preview"; for an unreadable box (F-Q1) a reason such as "its settings can't be read" | what each row names, no words |
    | F | the Preview bar's count (16 S247; group F reading e) | "2 script bindings aren't in Preview" (the spec's example), "3 boxes aren't in Preview"; before a Run under question 36 a), when only the script files are known, "2 scripts' bindings aren't in Preview" ("1 script's bindings ..." for one) | the first only |
    | F | a Macro's OSC step on the list (only under question 42 a) | "would play OSC input <name> = <value>" | nothing |
    | G | the control API's flowEditor.hints.next and previous when there are no hints | "There are no hints." | nothing ("Hints: n" isn't shown then, 16 S271) |
    | G | the control API's flowEditor.hints.ignore with a hint the profile doesn't have | "No hint is <hint>." (code not_found) | nothing |
    | G | hint 3's note on a box that two controls reach together (only under question 52 d) | "In Default, vJoy 1 Button 5 is set by Button 3 and Button 6 through this box: two controls may fight over it." | 16 S263's note form, for two boxes |
    | G | only under question 53 c, or 51 c | "This hint is hidden by the filter."; the Undo step's name "Ignore hint" | nothing |

    Existing words the drafts reuse, so not new: "Built-in items are read-only." (13 S179), "A flow called <name> is already in Mine." (16 S183), "Only .gflow files can be added here." (16 S187), the Device Library's Move... failure sentence ("The Device Library couldn't be moved to <folder>: <reason>.") and its sentence for a file that can't be written, the program's existing plain reason for a file that can't be opened, "The profile is running." (16 S164), the panel's foot line "Drag a row onto the chart or onto a control's box. (i): more in the Library." (16 S157), "<name> (copy)" (16 S173) and the group heading's "Only folds or unfolds the group." (built in Stage 1).

    Three rows were left unworded in the contracts and are worded by this list: the Preview bar's count before a Run (question 36 a), the drop-down beside a Toggled on test (question 38 a) and the failed-build sentence (16 S221). Under a) below they are approved as the table words them, and the contracts take these words; to word them yourself, use d).

    - a) (recommended) All as in the table, the three rows worded by this list included. Changes 16 S181 (user-approved: the BINDING-FLOW design, design answer 46 a): its one-open-end sentence gets forms for several open ends and for none, and "isn't" or "aren't" follows the count. It also changes the program's existing Change Mode warning (group E's row), which no statement holds. Effort: none extra; the contracts are written to these words.
    - b) As a), but several open ends in the Save as Flow note get one line each: "Open end 1: where the connection into Tempo came from (Button 3's Claim)." (contract C-Q4 b). Can be taken together with c). Changes 16 S181 (user-approved) more: one line per open end instead of its one sentence. Effort: rough guess, a few minutes (group C's note words and one test).
    - c) As a), but the note names a control's path by the control only, "(Button 3)", and a box you didn't select by its name only, "(Tempo)" (contract C-Q5 b). Can be taken together with b). Changes picture 10 (user-approved): its "(Button 3's Claim)" becomes "(Button 3)". Effort: rough guess, a few minutes.
    - d) You word some or all of them: name the rows and give the words (contracts A-Q12 b, B-Q9 b, C-Q4 c, D-Q12 c, F-Q11 b). Each is one line of program text, changed in one place. Effort: 1-4 min once the words are given (timings.md: agent fix, Rust fixes without cargo), plus the picture compare for words on screen.

    Linked questions: 4 and 31 (the Change Mode warning); 6, 8, 14, 24, 26, 29, 36, 38, 42 and 45 (rows that exist only under their a or b); 51 and 53 (rows only under their c); 52 (a row only under its d).

    Where this comes from: merged duplicates, one question for all of them: contract A-Q12 (sections 3.2, 3.5, 3.8), contract B-Q9, contract C-Q4 and C-Q5 (sections 3.2, 3.5, 3.6, 3.8 f), the words part of contract D-Q12 and D's sections 2.2, 3.6 and 3.10 c and e, contract F-Q11 (section 3.6) and contract G section 4; cross-check section 7.2 ("one words question"). Spec 16 S157, S162, S166, S173, S174, S176, S178, S181, S186, S187, S196, S197, S221, S226, S228, S245, S247, S263, S271; 13 S121, S124, S179; 01 S140. Pictures 06, 09 and 10.

    Upstream: none; upstream has no Action Library, flows, Preview or hints (R13 and develop, checked with git).

---

## Design choices I made (you may overrule any)

These are the contracts' "For the lead" items, plus two that the merge of this list left for the lead (the hat click and two marks on one box, which you would see). For each I took the contract's recommendation or reading (the spec says nothing against any of them), with one line why. To overrule one, name its id and the letter you want, for example "A-Q3 b".

**Group A (contract A).**

- **A-Q2, the flow file's version number.** Taken: a) the flow file's own format number, starting at 1, raised only when an older reader would read a file wrongly (group A reading d). Why: with b), the profile's version (17), every profile layout change would make an older program refuse every new flow file (16 S176, S186) even when nothing in a flow changed.
- **A-Q3, where the nine built-in flows are kept.** Taken: a) compiled into the program (contract E's nine .gflow files read in when the program is built). Why: nothing can lose or change a built-in and nothing is installed beside the program (16 S169: no file in the Action Library folder). Other options: b) read-only files in the program's folder; c) a Qt resource.
- **A-Q7, which part of the program numbers a flow's open ends (16 S180).** Taken: a) the Library's flow type sorts them, and the editor's Save as Flow passes in where each open end is drawn (question 13 a). Why: three parts read the numbers (Save as Flow, Insert, which connects open end 1, and Fits), so one owner sorts them; contract A's risk 4 holds the editor to passing drawn places. Other option: b) the editor numbers them alone.

**Group B (contract B).**

- **B-Q1, one list builder for the window and the panel.** Taken: a) one shared row builder in the window's rules, with the panel's list made from it. Why: the two can't drift (16 S157: "the same items"). Other option: b) two builders sharing one row function.
- **B-Q2, how How it flows is drawn.** Taken: a) a small read-only drawing that reuses the editor's box and connection pieces and its one layout rule. Why: the editor's whole chart also changes with Preview and the hints in stage 3; both ways meet 16 S163's look. Other option: b) the editor's whole chart with a read-only switch (the first draft of this list recommended that).

**Group C (contract C).**

- **Where Import and Export do their file work** (the plan study's group C question 4). Taken: in the Action Library store, called by every way in (contract A section 3.5). Why: one owner for flow files; contract A's draft already builds it there (cross-check 7.3).
- **Keep Both's answer in the control API.** Keep Both is the middle button of the program's shared three-button question, whose control-API answer is `message.discard`, a word that doesn't match the button. Taken: keep the shared question as it is (one question pattern, 01 S140). Why: no second pattern for one button word. Other option: rename the answer.
- **The control API imports one file per call.** Taken: as the contract has it; several files at once are tested without the window. Why: 13 S122's argument types have no list (adding one is a spec change, as gap BF-W2-7 says).
- **Which action a .gflow dropped on the docked panel runs.** Taken: `flowEditor.flow.import` on the docked panel (16 S210: the panel's actions belong to the Binding Flow Editor's key) and `actionLibrary.importFlow` on the Action Library window. Why: the same behaviour either way, and it keeps each window's actions under its own key. This needs 13 S180's words ("a .gflow dropped onto the Library is actionLibrary.importFlow") made to match: a wording change to a statement you approved, with no change in behaviour, listed so you see it.
- **The drag of selected boxes off the chart (the source of 16 S205).** Contract D builds it, as the lead decided in contract D's revision 1. Why: the cross-check found that neither contract C nor contract D claimed it; D owns the other drags.
- **`flowEditor.flow.save {name}` after a name clash and Cancel.** Under question 17 a), a save given its name through the control API opens no box (13 S178), so after the clash question's Cancel there is no Save as Flow box to go back to. Taken: the call just ends and opens nothing. Why: the smaller reading; only scripts and tests meet it.

**Group D (contract D).**

- **D-Q1, how the check of what a flow needs is built.** Taken: a) a new check for flows that reuses the Device Pack check's own pieces (missing Logical Device and OSC inputs, OSC targets, other devices, outputs), moved into a shared file first, in a commit of its own with no change in behaviour. Why: one plan, as 08 S149 and 10 S69 say. Other options: b) dress the flow as a Device Pack (its "where" texts would then be worded by a pack's per-input places); c) a second plan beside the Device Pack's, against 08 S149 and 10 S69.
- **Two marks on one box (question 29 a and group G reading g).** Taken: contract D's order for the box's one mark: an output that can't be sent first (as today), then question 29's missing-thing reason, then the amber loop warning (as today); contract G's hint marks (the amber !) are drawn as marks of their own beside it (contract G's reading g), so a red mark and a hint's ! can show at once. Why: the two contracts already agree once the box's one red-or-loop mark and the hint marks are told apart, and the one mark keeps Stage 1's order; the picture compare with picture 08 checks that the corner doesn't crowd.

**Group E (contract E).**

- **E-Q1, who drafts the nine starter flows and how each picture is made.** Taken: a) the lead drafts each flow as a flow file, and a script draws its picture from that same file, so what you approve is byte for byte what ships (the shipped files are checked against the approved drafts). Why: it follows your answer 43 ("the lead drafts each", gap BF-G39), and you see a picture of each flow under every option. Other options: b) a helper drafts and the lead checks (this departs from answer 43's words, so only with your word); c) the lead drafts as text and the pictures are drawn by hand.
- **E-Q9, merging the starter set in one piece or two.** Taken: a) one merge, last in stage 2, after group D's insert and group B's rows. Why: its behaviour tests need D's insert; one merge is one check. Other option: b) the data and its checks right after group A, the behaviour tests after group D.

**Group F (contract F's "DESIGN CHOICES FOR THE LEAD").**

- **F-L1, which thread runs Preview.** Taken: a) the input thread. Why: timers already run on it, and a Run's start on the same thread stops Preview in order (06 S205: one program thread, never the window's). Other option: b) Preview's own input thread through the program's thread module.
- **F-L2, how Preview is kept out of the program's list of action states (09 S157, S158; 16 S251).** Taken: b) a Preview flag on the build, so Smart Toggle and Tempo don't register their states. Why: two lines, and it holds whatever order things run in. Other options: a) a list per wiring (every reader changes); c) rely on the order only.
- **F-L3, the count of playing macros.** Taken: a) no change, with a pin test that a Preview macro never holds up a Run's Stop. Why: only the test mode's input sender waits on that count; the Run's Stop does not (this also answers gap BF-G24). Other options: b) a count per wiring; c) Preview's macros don't count.
- **F-L4, where "stop Preview before a Run starts" lives (13 S183).** Taken: a) once, in the engine's start of a Run, after its "already running" check. Why: every way of starting a Run reaches that one function. Other option: b) in each caller.
- **F-L5, where the would-send lines come from.** Taken: c) a stamping sink that records each send with its time and where it came from. Why: the existing recorders keep no time or source, and the path record names targets but not values. Other options: a) the recorder joined with the path record afterwards; b) the path record only.
- **F-L6, the rate a hand-moved axis is sent at (16 S241).** Taken: a) the same observer and rate code the live view already uses (06 S203). Why: nothing new to write. Other option: b) Preview's own rate code.
- **How a click on a hat's control box picks a direction in Preview (question 39).** Taken: contract F's reading of 16 S226 ("the control box of a hat direction") with its question 39 a): a click on a hat's control box opens a short list of the hat's eight directions, the one picked is pressed (as "hat 1 north" is through the control API), and a second click on the box releases it to center. Why: the chart draws one control box per hat, not one per direction (checked in the trial build's code), so the click has to name a direction, and the list uses the control API's own eight direction words. No approved picture shows a hat in Preview.

**Group G (contract G).**

- **Who writes the shared editor files.** Taken: contract F's form (its section 2.4): F writes the editor's status bar and box files, and G gives F the lines to merge into them. Why: one writer per file, and Preview's first batch lands before the hints.
- **When the registry writer merges** (only if 50 a or 54 a is chosen). Taken: after Preview's first batch, before G's second. Why: it edits every kind file's declaration, two of which Preview's first batch also changes.

## Left with the contracts (no choice for you)

- **Fixes that need no choice** (ids, file owners, counts and line numbers the cross-check found) stay with the contracts and the cross-check (`s2-crosscheck.md`).
- **Contract B is updated under question 12 a).** Its revision 1 keeps the Plain actions group open; if you take a), the lead changes its one start value and its two tests of the open state.

---

## Readings the contracts take where the spec is silent (say if one is wrong)

Each contract picks the smallest reading where the spec says nothing. Each can be overturned: name it, for example "group A reading j".

**Group A (contract A section 3.9).**

- a. Ids inside a flow file are the file's own (b1, b2, ... for boxes, c1, c2, ... for connections); inserting gives new ids (16 S191).
- b. Saved places are moved so the flow's top left is at 0, 0; nothing of where the boxes sat in the source is kept.
- c. When a connection to a box outside the flow is dropped (16 S181), the numbers of the connections kept on that point close up, as 16 S20 says for a removed connection.
- d. A mode lane found in a read file is dropped, parts of the file the reader doesn't know are ignored, and the flow format's number rises only when an older reader would read a file wrongly.
- e. A folder file that names an action this program doesn't have is left out of the list like 16 S176's three cases (damaged, not a flow file, newer), with one log line, and kept on disk.
- f. A folder file with no Mine or Imported field counts as Imported (it came from outside, for example a file put in the folder by hand).
- g. Export writes a built-in's description but never its other three texts (Where to use it, How it flows, Settings you'll want to change), so an exported and re-imported built-in shows only What it does (16 S165).
- h. A Device Library folder at a drive's root (no parent folder) puts the Action Library folder in the data folder.
- i. Move... into a folder whose parent already holds an "action library" folder adds the files to it and replaces nothing; a file name already there gets " (2)".
- j. Delete... removes the file outright, not to the Recycle Bin, as 16 S174 says ("This can't be undone.").
- k. The 16 S176 log line is written once for each state of a file (its size and time), not on every focus.
- l. A file put in the folder by hand has no saved time; it takes its date on disk once, when it is first read, and keeps that time for the session. The store writes the time into the file the next time it writes that file (Rename, Edit Description, Replace); a file never written again is dated from its date on disk again at the next start.

**Group B (contract B).** Show in Folder opens the Action Library folder without picking out the file in it (contract B reading h, as the Device Library's folder button and the Elite Dangerous plugin's Show in Folder do), and the docked panel follows the program's notice that the Action Library changed (contract B reading 3.8 d).

**Group C (contract C).**

- a. The places a flow keeps: a box you moved keeps the place it is drawn at now; a box you never moved keeps no place and is laid out when the flow is inserted (16 S191).
- b. A box whose settings are open with changes not yet applied is saved as the profile holds it.
- c. A name longer than 40 characters given through the control API is cut to 40, as Rename does, not refused.
- d. An import that refuses a file shows the one message for the control API too, and a test closes it.
- e. A dropped file of another kind is taken and named in the message ("Only .gflow files can be added here.", 16 S187), rather than showing the no-drop cursor as the Device Library does for a dropped .zip (10 S39).
- f. Export Flow... to a file that exists replaces it: the Windows Save box asks first; the control API doesn't.
- g. While the Save as Flow box is open, the rest of the editor can't be used.
- h. Save as Flow is not one of the actions that ask before they destroy something, so the control API refuses a "confirm" argument on it (13 S123); a name clash answers with the question instead. 13 S123 names Replace among the questions that make an action destructive, so the other reading (declared destructive, confirm answering Replace) also fits the spec.

**Group D (contract D section 3.10).**

- a. Insert › Flow... is a submenu of the Built-in, Mine and Imported names in the panel's order; a row does what Use in Flow Editor does, and the rows are greyed while the profile is running.
- b. A library row dropped on a box's left-hand point counts as a drop on empty chart there: nothing is connected (16 S192: "onto an open end of another flow, nothing should be connected").
- c. The Before box is a box on the editor's chart (picture 09). While it is open, another insert answers with the open box again.
- d. If the profile starts running while the box is open, the box closes as Cancel.
- e. The plan is made again whenever an output choice changes, as Copy's box does.
- f. A Plain action keeps Stage 1's insert in every way and never opens the box (16 S194).

**Group F (contract F section 8.3).**

- a. Release all lets go of the controls pressed in Preview only; the states set by hand beside a Condition stay (16 S233; S253 keeps the two apart).
- b. Preview's own Toggled on states flip with the presses made in Preview, as in a Run (02 S41a; 16 S219).
- c. A real controller's presses don't drive Preview: you drive inputs by hand (page 16 decision H); press-to-find keeps working as today.
- d. Preview's mode changes are never saved as the profile's last active mode (16 S223, S255).
- e. The Preview bar gives one count per kind: "2 script bindings aren't in Preview", "3 boxes aren't in Preview".
- f. Times on the would-send list are the PC's local time to the millisecond, as picture 06 shows ("13:58:12.418").

**Group G (contract G sections 3.1 and 4, risk 11).**

- a. Hint 2 compares controls in any mode: a Tempo fed by Button 3 in Default and by Button 6 in Combat gets the hint (16 S262 does not say "same mode"). One control bound in two modes counts as one control.
- b. Hint 4's walk goes on past a box of a kind this program doesn't know: such a box has a connection coming in, so "no connection comes in" would be wrong for the boxes after it.
- c. A box that sits in a mode's lane with no connection from a control, and every box after it, count as unreached and get hint 4.
- d. A Wait box's way back is not a second path for hint 5: picture 08 shows no hint on the Map to Keyboard (F5) that the Wait box loops back to.
- e. The "Hints: n" count leaves out a "Nothing reaches this box" hint still inside its pause (questions 48 and 49).
- f. Hint 3's note names the other control the way the chart's control box labels it; 16 S263's example and picture 08 show "Button 3".
- g. A box can show the red ⚠ (its output can't be sent) and an amber ! at once, and two hint marks side by side (for example hints 2 and 5); the picture compare with picture 08 checks that the box's corner doesn't crowd.
- h. The control API's flowEditor.hints.ignore takes an optional on (true: Ignore This Hint; false: Stop Ignoring This Hint; left out, it flips), though 13 S182 names only hint.
- i. 13 S182's "None changes the profile's boxes" is read as "no setting or connection changes", since 16 S269 keeps the ignore on the box.
- j. Copies of a box (Duplicate, Save as Flow, an insert, the built-in flows, a Device Pack export) leave its ignored hints behind.
- k. A recovery copy of the profile is not refreshed after a change that only ignores a hint, as today after a change that only moves boxes.

---

## Already settled by your spec or answers (not asked)

- **A-Q8 and B-Q10 (one question, merged; also the plan study's group C question 2): in what order Mine and Imported list their items.** Settled by 16 S154 (a detail decided by the lead, 2026-12-23, under the BINDING-FLOW design): "the newest first (last saved, duplicated or imported on top)". Contract A had recommended "by name", which would have changed S154; S154 is kept. The order comes from a saved time kept in each folder file (never in an exported file, 16 S184). Rename and Edit Description keep the time; Replace keeps the old time too, because 16 S183 says the new flow takes "its place in Mine's order"; so "last saved" is read as the time the item first came into Mine or Imported. Duplicate to Mine and Import set a new time; a file put in by hand uses its date on disk (group A reading l).
- **A-Q6: how the window notices a file put in the folder by hand.** Settled by 16 S170 and 10 S84 (your design answer 45 a): the window reads the folder again whenever it gets focus. A folder watcher would be an addition the spec doesn't ask for.
- **B-Q4: where the window remembers Show and Level.** Settled by 01 S262: "in the program's settings ... (as Search remembers its filters, S171)". The window keeps Show and Level in Search's one setting under its own name, so no new setting; Find starts empty and Fits is not remembered (16 S155).
- **The plan study's group B question 5: what Find matches for a Plain action.** Settled by 16 S153: the name and the one-line "what it does". The Stage 1 panel's Find already does this.
- **D-Q10: whether Logical Device and OSC files made by an insert are saved at once.** Settled by 09 S200: OSC's file "shows as changed (*)", so the files are changed in memory, marked * and saved with your next save. Contract D's b) (saved at once, as the Device Pack import does) would go against it.
- **E-Q4: where a built-in flow's four texts live.** Answered by question 1 a)'s file layout, which holds them in a part written only in built-in files and never by Export Flow... (group A reading g). It comes back only if question 1 gets b) or c).
- **F-Q1 (also the plan study's group F design question 7): a box whose settings can't be read.** Settled by 16 S5 (changed 2026-12-24 05:04, your "approved as recommended": such a box is kept as written, not run, marked and listed in Health), 16 S220 (answer 58 a: Preview leaves out what the Run leaves out), 16 S247 and gap BF-G23. So Preview turns on, leaves that box out and names it on the Not in Preview line; 16 S221's status-bar message stays for a profile that can't be built at all. What is left is words (question 55). Build work over the draft: about 1-4 min (timings.md: agent fix), after Stage 1's S5 build.
- **Picture 06's "Not running · Preview" against 16 S212's "Stopped · Preview".** Settled by answer 81 a (Running / Stopped), 16 S57 and S212, and glossary row 291. The spec's words are built; the picture compare notes the difference.
- **Gap BF-G24: whether playing macros hold up a Run's Stop.** Answered by reading the code (only the test mode's input sender waits on the count), so it is design choice F-L3, not a question.
- **The plan study's group G question 4: where the logic checker runs.** Settled by page 16 section 3: "Layout and the logic checker run when the connections change, not on every press", moving off the window's thread only if slow on a large setup; contract G times it on its largest test profile.
