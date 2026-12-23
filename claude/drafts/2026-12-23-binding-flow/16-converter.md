# DRAFT page 16, section 8, part 6: the one-time converter (BINDING-FLOW, to-do 249)

Draft by the 16-converter agent, 2026-12-23. Started 14:56. Nothing in the repo was changed.
Sources read: the design (R23, C11, section 7, decision L, corrections 2, 3, 10), its notes (L.1, L.2, the user's
refinement ~14:55 and approval ~15:00), the code map (findings 4, 5, 11; table L), pictures 12 and 13, program-map
pages 01, 04, 08, 09, 10 (the statements cited below), `claude/glossary.md`, `claude/writing-guide.md`, and CLAUDE.md's
one-time code rule.

Tag used on every statement (written "[tag, L]" below to save space): `[new 2026-12-23, user: the BINDING-FLOW design,
D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 1)`. Where a statement also rests on decision A.2 (one box, one
memory) or C (the registry) that letter is added: "[tag, L (A.2)]". The whole converter is stage 1 (design section 10:
Stage 1 is R1-R16 and R23).

Words: "Binding Flow Editor", "Not Now", "Save Zip and Convert", "Choose…", "Delete Old Files…", "Keep Them" are the words
of the approved pictures 12 and 13. "Old layout", "Update your files" and "converted" are the pictures' words but not yet
in the glossary (Proposal P1).

---

## A. Statements (new)

### The window and when it comes

- **N1** It should open a window titled **Update your files for the Binding Flow Editor** at the first start of the new
  version, before the last profile is opened (01 S9) and before any profile can start, when the data folder holds at
  least one file in the old layout. It lists them under headings with a count each: **Profiles (n)**,
  **Device Library configurations (n)** (each shown as device name · configuration name; an autosaved one says
  "autosaved") and **Recovery copies (n)** (04 S94). A heading with no files is left out. With no old-layout file the
  window doesn't open. [tag, L] Touches: 01 S9 (what opens at start), 04 S94, 10 S72-S74, picture 12.

- **N2** It should say in two sentences at the top that bindings are now saved as connections, that these files use
  the old layout and must be converted before they can be opened, and that nothing is changed until **Save Zip and
  Convert** is chosen. [tag, L] Picture 12.

- **N3** It should recognise an old-layout file by its shape (the old list tags), not by a format number, so that
  profiles of version 14, 15 and 16, Device Library configurations and recovery copies are all found; configurations
  and Device Packs carry no profile version (design section 12, correction 3). [tag, L] Touches: 04 S25 (versions),
  08 S55 (a `.gmap` carries its own format number, which is the program's, not the profile's), 10 S60 (a configuration's
  device part is the same zip as Export).

- **N4** It should come back at every start while at least one old-layout file is left in the data folder (after
  **Not Now**, or when a file failed, N17), and it should not list the files that **Keep Them** left in the **Old layout
  (before Binding Flow)** folder (N10). [tag, L] Section 7 "Not Now"; picture 12.

- **N5** It should not open on its own when the program is started minimized to the tray or by Windows start-up; it
  waits, the tray tooltip says "Your files need updating.", and it opens when the user opens the main window. [tag, L]
  Waiting for Question 3: the design is silent here.

### Step 1: the zip

- **N6** The window should show, under "Save the original files as a zip, in case you want to go back to an older
  version:", a path box with a suggested name `Gremlin Platforms old layout <date>.zip` in the user's Documents folder
  and a **Choose…** button (a normal Save dialog). The user may type or choose any other place. [tag, L] Picture 12.

- **N7** It should not start converting until the user chooses **Save Zip and Convert**. The zip is required: the button
  is greyed out while the path box is empty or the place can't be written to, and one short line says why. [tag, L]
  Picture 12 legend 2 ("converting can't start without it").

- **N8** It should put every original into the zip, each with its place under the data folder, so that unzipping the zip
  over the data folder puts the old files back exactly as they were. [tag, L] Notes L, user ~14:55: "in case they want
  to go back to an older version".

- **N9** If the zip can't be written (no space, no access), it should say so in the window, change nothing, and leave
  the buttons as they were. [tag, L] Section 7 (a failure never leaves a half state).

- **N10** It should gather the originals into one folder, **Old layout (before Binding Flow)**, in the data folder,
  zip them from there, and write each converted file under its old name in its old place. [tag, L] Notes L: "moves the
  originals into one folder ... zips them, converts each file". Touches: 08 S45 (a whole profile is written as a copy,
  never over another file; here the old file has been moved away first, so nothing is written over another file).
  Question 6 asks about moving versus copying.

### Step 2: convert and check

- **N11** It should convert the files one after the other: lists become numbered connections, and each file is written
  in the new layout (profile format version 17). [tag, L (A)] Touches: 04 S25 (changed below, C1); design C1 and C11.

- **N12** It should write each converted file in one step (a temporary file, then a swap, as every module file is
  written), so that a crash or a power cut leaves each file either whole in the new layout or still in the old one,
  never half written; the next start finds what is left (N4) and goes on. [tag, L]

- **N13** It should check each converted file by reading it again and comparing it with the original: the same
  controls, the same actions (the same kinds with the same settings) and the same outputs. A file counts as converted
  only when the check passes. [tag, L] Picture 12 legend 3; section 7.

- **N14** Opening a converted profile should not mark it changed, and converting should add no History entry; History
  keeps what it has (N23). [tag, L] Touches: 04 S25 (opening doesn't mark the profile changed), 08 S1.

- **N15** The window should show progress while it converts (the file being done and "n of m"), and should not accept
  **Not Now**, closing or a second click until it is done. [tag, L]

### Step 3: the report

- **N16** When every file passed the check, it should show **All n files were converted and checked.** in green, then
  "The originals are saved in <zip path> (<size>).", and a button that shows the zip in File Explorer (P2: picture 13
  says **Show in Folder**, the glossary's word is **Show Zip File**). Each file is listed with a green check mark and
  "same controls, actions and outputs". [tag, L] Picture 13.

- **N17** When a file fails (it can't be read, or the check doesn't pass), the program should leave that file in the old
  layout in its old place, list it with the reason in plain words, and say how many were converted ("7 of 9 files were
  converted and checked."). The failed file's original is also in the zip. [tag, L] Picture 13 legend 1; section 7
  "A file that fails conversion".

- **N18** Where the program kept the behaviour by hand, the line for that file should say so, in amber, after "same
  controls, actions and outputs", for example "1 shared Tempo kept as 2 boxes (each keeps its own memory, as before)".
  A file with no such case shows no extra words. [tag, L (A.2)] Picture 13 legend 2; touches N29-N32.

### Step 4: Delete Old Files or Keep Them

- **N19** After the report, the window should ask "The old files are no longer needed by this version. Delete them to
  clean up?", with the small line "They are in the zip above. Keeping them does no harm: this version never reads them
  again.", a box naming the folder **Old layout (before Binding Flow)\** with "n files · size · in your Gremlin Platforms
  data folder", and two buttons: a red **Delete Old Files…** and the main button **Keep Them**. [tag, L] Picture 13,
  part 3. It comes only after the conversion and its checks are done (N13, N16, N17).

- **N20** **Delete Old Files…** should ask once more, naming what goes (how many files, how big, which folder) and that
  the zip stays, and then remove that folder and nothing else. Choosing Cancel at that question leaves the window as it
  was. [tag, L] Picture 13 legend 3 ("asks once more, then removes that folder"). Touches 08 S12b (the Clear History…
  question names exactly what goes). The wording is Question 4.

- **N21** **Keep Them** should close the window and leave the folder where it is. The program never reads anything in it
  again (N4) and the zip is untouched. It is the main (default) button. [tag, L] Picture 13.

- **N22** If a file failed (N17), **Delete Old Files…** should remove only the originals of the files that were
  converted and checked, and leave the failed file's original in place. [tag, L] Question 5 asks whether the question is
  offered at all in that case.

### Where old-layout files turn up later

- **N23** A History entry should be kept as it is (its saved before and after texts are not rewritten) and should be
  converted when it is restored: restoring an old whole profile writes a copy in the new layout, and restoring an old
  input puts the input back in the new layout. [tag, L] Touches: 08 S38, S39 (restore), S45 and S45a (a whole profile
  as a copy), S5 (the kept whole profiles). Picture 12: "History keeps its entries as they are; an old entry is
  converted when you restore it." Question 7 asks about Compare.

- **N24** A file outside the data folder (a Device Pack on the desktop, a profile on another drive, a configuration
  someone sent) should go through the same four steps when the user opens it: the window opens with that one file
  listed, the user picks the zip, and the file is converted in its own place and checked. [tag, L] Picture 12: "A file
  elsewhere ... is converted when you open it, the same way." Touches 08 S64 and S137 (what an import asks), 10 S76
  (Import Device…), 01 File › Load Profile. Proposal P3 asks whether a Device Pack should be rewritten in place.

- **N25** **Not Now** (or closing the window), for a file opened later, should open nothing and change nothing: the file
  stays in the old layout, and the program says once, where the user was working, "This file uses the old layout. Update
  it to open it.", with a button that opens the window again. [tag, L] Picture 12 ("the files stay in the old layout and
  can't be opened until converted"). The wording is Question 2.

- **N26** A profile opened by the program on its own (auto-load for a game or program, the Load Profile action, the
  command line, the control API) should never open the window; it gives the unreadable-file error as today (04 S38: once
  per profile and program for auto-load, always for a start by the user) and the error names the old layout. Only a
  person opening a file in a window (File › Load Profile, Import, Make Active, Restore) opens the converter. [tag, L]
  Touches 04 S38 and page 13 (control API load). The design doesn't name this; a window must not appear in the middle
  of a game.

- **N27** A recovery copy in the old layout that the program would offer after a crash (04 S94) is converted with the
  others at the first start; one found later outside the data folder goes through N24. [tag, L]

- **N28** The converter should be the only reader of the old layout: the normal open reads profile format version 17
  only (04 S25 below), and nothing else in the program reads a list tag. [tag, L (A)] Design section 11 ("A second reader
  of the old layout kept for good" is out of scope).

### Shared actions with memory: one box per place

- **N29** When an old file holds one action used in several places (04 S71: a shared action stays while an input uses
  it) and that action keeps a memory of its own, the converter should make one box for each place, each with the action's
  settings, so each place behaves as it did before. [tag, L (A.2)] Design section 3 (the run built a fresh object per
  reference) and section 7 ("A shared action with memory ... becomes one box per place"). Touches 04 S71 and page 05.

- **N30** "A place" should mean one path from a control: when a shared action that keeps a memory holds other actions
  that keep a memory below it (a Chain step that is a Tempo), the copy made for each place carries its own copies of
  those too, so no memory is shared between places that didn't share it before. [tag, L (A.2)] The design says "one box
  per place" and doesn't say what is below it: Question 8.

- **N31** When an old file holds one shared action that keeps no memory (a plain output such as Map to vJoy or a key),
  the converter should make one box with several connections coming in. [tag, L (A.2)] Design C11.

- **N32** The report should say which actions were split, per file (N18), and count the copies. Which kinds keep a
  memory should come from the action registry (R6), not from a list in the converter. [tag, L (C)] Question 9: the
  registry's declared fields (design C2) don't yet include "keeps a memory".

### OSC Feedback rows (design correction 10)

- **N33** When the converter splits a shared Tempo or Smart Toggle (N29), an OSC Feedback row that named it should cover
  all the copies and be on when any copy is on, as today. [tag, L (A.2)] Touches 09 S157, S158 (changed below, C2) and
  09 S48 (the Feedback rows live in OSC's own module file, outside the profile).

- **N34** OSC's module file should be converted in the same run (its Feedback rows updated); its original goes into the
  zip and the **Old layout** folder with the others. [tag, L] Touches 09 S48, S72a, S72b. The window's list in the design
  doesn't show the OSC file: Question 10.

### What the converter must not do

- **N35** It should not change what a binding does in any way other than the ones N18 says; the same controls, actions
  and outputs, and the same result for every press. [tag, L] The user chose "behaviour kept exactly" (notes L.1).

- **N36** It should not convert a file that is already in the new layout (N3), and it should not convert while a profile
  is running: at start nothing runs yet (N1), and an open from a window needs the profile stopped (04 S49). [tag, L]

---

## B. Changes to existing statements

### C1. 04 S25 (the profile file)

Current text: "It should read profile versions 14, 15 and 16 and refuse others with a message; it writes version 16, which
has no Logical Device rows and no `<osc-device>` (S2). A version 14 profile's `<logical-device>` section is not read
(D-04-LD-NOLEGACY), nor is a version 14 or 15 profile's `<osc-device>` (09 S48, AD7). Their references are matched to
the module files by permanent id, else by type and number. No backup copy, no note, and opening doesn't mark the profile
changed."

New text: "It should read profile version 17 and refuse others: a profile of version 14, 15 or 16 with "This profile uses the
old layout. Update it to open it.", any other with "This profile is of version N; only version 17 can be read."; it writes
version 17, which has connections instead of lists (page 16), no Logical Device rows and no `<osc-device>` (S2). Only the
one-time converter (page 16, N11) reads versions 14, 15 and 16; it handles a version 14 profile's `<logical-device>` and a
version 14 or 15 profile's `<osc-device>` as before (D-04-LD-NOLEGACY, AD7: not read), matching references to the module
files by permanent id, else by type and number. Opening a profile writes no backup copy and doesn't mark it changed; the
converter's zip is the backup (N8)."

Why: the program stops reading the old layout (N28; design section 11) and the converter takes versions 14-16 (design
correction 2). Also fix the map line 04:71 ("version 15 ... reads 14 and 15"), which no longer matches the code (correction
2).

### C2. 09 S158 (an action used in several places)

Current text: "When an action is used in several places, the state is on if any of them is on. A row whose action isn't in the
current profile sends nothing and says "not in the current profile". When a Device Pack import gives a wired action a new
id (its id is taken in the target profile), the pack's action-state rows follow the new id."

New text: "A Feedback row on a Smart Toggle or Tempo is on when that box is on; a box has one memory however many connections
come into it (page 16). When the converter split an old shared Smart Toggle or Tempo into one box per place (page 16,
N29), the row covers all those boxes and is on when any of them is on. A row whose box isn't in the current profile sends
nothing and says "not in the current profile". When a Device Pack import or inserting a flow gives a box a new id, the
pack's action-state rows follow the new id."

Why: after the change "used in several places" no longer means several memories; it means one box (A.2), except where the
converter made copies (correction 10). How a row remembers its copies is Question 11. 09 S157 stays as it is.

### C3. 04 S71 (a deleted action and its children)

Current text: "It should remove a deleted action and its children from the library unless another input uses them; a shared
action stays."

No change needed from this part. The page 16 statement for deleting a box (another agent's part) replaces "children" and
"library" with connections and boxes. Listed so the lead sees where it meets N29: after conversion an old "shared action
with memory" is no longer shared.

### C4. 08 S5, S38, S39 (History) and 10 S72-S74 (configurations)

No text change from this part beyond a pointer sentence: 08 S5's saved whole profiles keep their old-layout text until
restored (N23), and the Device Library lists and plays configurations as before after N1 converted them.

---

## C. Proposals for the user (better design; not written into the statements)

- **P1 Add glossary rows for the converter's words.** "Old layout", "Update your files", the **Old layout (before Binding
  Flow)** folder, **Save Zip and Convert**, **Delete Old Files…**, **Keep Them** are in no glossary row (no row says
  "convert"). Why: the next Help page or picture would otherwise invent "migrate" or "upgrade".
- **P2 Use the glossary's "Show Zip File" for the button.** Picture 13 says **Show in Folder**; the glossary already names the same
  action **Show Zip File** (the Save Diagnostics row). Why: one word for one action.
- **P3 For a Device Pack (or any file someone else sent), convert in memory when importing and leave the user's file
  alone.** N24 follows the design (same steps, converted in place). But a Device Pack on the desktop is an input to
  Import, which already reads it and writes into the profile; rewriting the file changes something the user may have sent
  to others and may still use in an older copy of the program. Why: nothing changes, no zip is needed for a file that
  isn't changed. This would change N24 and the line in picture 12.
- **P4 Read the zip back before converting anything.** N8-N10 say "zip, then convert"; reading the zip back (every file there,
  sizes right) takes seconds and is the only protection if the zip sits on a failing drive. Why: **Delete Old Files…** is
  offered afterwards and the zip is then the only copy.
- **P5 Don't allow the zip inside the Old layout folder.** The folder is removed by **Delete Old Files…**; a zip written
  inside it would go with it. A zip anywhere else in the data folder is safe. N7's reason line would say so.
- **P6 Send the deleted folder to the Recycle Bin instead of removing it for good.** Picture 13 says it removes the folder.
  The zip already holds the files, so the design is fine; the Recycle Bin is a second safety for free. It would change
  N20.
- **P7 A per-file "what changed" list in the report** (for example "Button 3: Tempo with 2 branches became 5 boxes and
  6 connections"). The design shows only "same controls, actions and outputs". Not needed for the first build; useful
  when a user doubts a result.
- **P8 A guard test for ONE-TIME comments**, like `test/unit/test_temporary_code.py` does for TMP comments: fail on a
  `ONE-TIME (OT-n)` comment with no `claude/todo.md` entry. CLAUDE.md asks for the pair in the same commit, but nothing
  checks it, and the program code has no ONE-TIME comment today to copy the form from.

---

## D. Questions for the user

1. **What does Not Now do to the profile the program would open at start (01 S9: the last profile used)?** Facts: the last
   profile is in the old layout and can't be opened. Options:
   - a) (recommended) The program starts with a new empty profile and shows the line of N25 ("This file uses the old layout.
     Update it to open it." with a button). The profile isn't forgotten (no Forget It / Keep question), because it isn't
     damaged; it opens again once converted. Why: nothing is lost and the user isn't pushed.
   - b) Treat it as a failed load (01 S9's Forget It / Keep). Why not: Forget It would take a good profile off the start-up list.
   - c) Quit the program. Why not: the user can't reach settings or devices.
2. **What does the program say, and where, when a file in the old layout is opened without converting (N25, N26)?**
   Options: a) (recommended) one line with a button: "This file uses the old layout. Update it to open it." and **Update
   Files…**, which opens the window for that file; b) only the error text, with no button; the user finds the window at
   the next start.
3. **Does the window open when the program is started minimized or at Windows start-up (N5)?** Facts: the design says
   "the first start" and Not Now makes it return at every start; the user keeps Minimize to tray on. Options: a)
   (recommended) no window when started minimized or by Windows; the tray tooltip says "Your files need updating." and the
   window opens with the main window; b) always open it, also when minimized.
4. **What does the second question of Delete Old Files… say (N20)?** Proposed text, to approve: "Delete the old files? 9
   files (2.4 MB) in Old layout (before Binding Flow) are deleted from your Gremlin Platforms folder. They stay in the zip
   at <zip path>." with **Delete** and **Cancel**. Options: a) (recommended) this text; b) the same plus "You can't undo
   this."
5. **After a failed file (N17, N22), is "Delete them to clean up?" offered?** Options: a) (recommended) yes, for the files
   that were converted; the failed file's original stays and the window says so; b) no, not until every file is converted
   (the window returns at the next start for the failed ones).
6. **Are the originals moved or copied into the Old layout folder (N10)?** Facts: picture 13 says "moved to one folder and
   zipped". Moving means the old files can't be opened by mistake and Delete Old Files… is one folder; copying would
   leave old and new files side by side under the same names. Options: a) (recommended) moved, as drawn; the converted
   file is written at the old name; b) copied, then the converted file replaces the original.
7. **How do History's Compare and change list show an old entry next to a new one?** Facts: History keeps old entries as
   they are (design section 11) and compares saves item by item (design section 3). Options: a) (recommended) an old entry
   is shown as it was; comparing an old and a new entry says "These two were saved in different layouts" and shows no
   difference list; b) the old entry is converted in memory for the comparison (the converter then also runs inside
   History, more one-time code to keep).
8. **A shared action with a memory that holds other actions with a memory (N30): copy the whole branch for each place?**
   Options: a) (recommended) every action with a memory on each path is copied per place; an action with no memory below
   it is one box with several connections in (this is what "behaves as before" requires); b) copy only the top box and
   share what is below (changes behaviour).
9. **Where does "keeps a memory" come from (N32)?** The design's registry fields (C2) don't list it. Options: a)
   (recommended) a declared field of each action kind in its own file (Tempo, Smart Toggle, Double Tap, Chain, Macro, Axis
   Delta and so on), covered by the registry's guard test; b) a list inside the converter. Why a: decision C (no more
   partial lists), and Preview and the checker can use the field too.
10. **Is OSC's module file one of the files the window lists and converts (N34)?** Facts: Feedback rows live in OSC's module
    file, outside the profile (09 S48); correction 10 says a row follows all copies; picture 12 lists only profiles,
    configurations and recovery copies. Options: a) (recommended) the window lists **OSC (1)** when a Feedback row must
    change, and its original goes into the zip with the rest; b) the converter changes the OSC file without listing it
    (then the zip wouldn't hold every original).
11. **How does a Feedback row cover the copies (N33, C2)?** Options: a) (recommended) the converter writes every copy's id
    into the row (the row's source becomes a list of boxes); copies the user makes later aren't covered; b) each copy is
    saved with "split from <old id>" and the row keeps the old id (later copies are also covered, harder to explain).

---

## E. Tests the statements need

Each must fail on today's code, which has no converter and reads versions 14-16 as lists.

- N1, N3: a data folder with profiles of versions 14, 15 and 16, a configuration and a recovery copy lists them; a folder of
  new-layout files lists nothing (the shape detector, also on Device Pack blocks and configurations with no version).
- N4: after Not Now, and after a failed file, the next start lists the old files again; files in the Old layout folder
  aren't listed.
- N5, N26: a minimized start, an auto-load, the Load Profile action, the command line and the control API on an old file
  never open the window and give the error that names the old layout.
- N6, N7, N9: no zip path, an unwritable place or a full disk keeps Save Zip and Convert off or reports and changes nothing.
- N8, N10: the zip holds every original with its place; unzipped over the data folder it gives byte-equal files.
- N11, N12: every old fixture converts; a crash injected after each file leaves every file whole (old or new) and the next
  start finishes the rest.
- N13, N35: the read-back check passes on every fixture and fails on a converted copy with one connection removed; every
  fixture gives the same outputs for the same presses before and after (the engine run on both).
- N14: a converted profile opens unchanged (not marked changed) and converting adds no History entry.
- N16-N18: the report lists converted, failed (with the reason) and split files; a failed file stays old and its original
  is in the zip.
- N19-N22: Keep Them leaves the folder; Delete Old Files… asks again and Cancel removes nothing; after Delete only the Old
  layout folder is gone and the zip remains; with a failed file its original stays.
- N23: restoring an old whole-profile entry and an old input entry gives new-layout results; the entry itself isn't rewritten.
- N24, N25: an old `.gmap`, a profile on another drive and a configuration file each go through the window when the user
  opens them; Not Now opens nothing.
- N28: a guard test that no reader of a list tag exists outside the converter (the tree editor and list readers are gone).
- N29-N32: a shared Tempo and a shared Smart Toggle become one box per place and flip independently as before; a shared
  Chain with a Tempo step copies the Tempo per place; a shared Map to vJoy becomes one box with two connections in; the
  split kinds come from the registry (an undeclared kind fails the guard).
- N33, N34: an OSC Feedback row on a split Tempo is on when any copy is on; the OSC file is in the zip.
- N36: an open from a window with a profile running is refused (04 S49); a new-layout file isn't converted again.
- Old-shape fixtures: kept only for the converter's tests (design section 9) and named in the OT entry.

---

## F. One-time code tracking

CLAUDE.md asks, in the same commit as the code, for one entry in `claude/todo.md` under "One-time code" (ref OT-n, what it
does, files and functions, when it can go, status) and a `# ONE-TIME (OT-n): ...` comment at the code, and for the open
entries to be listed to the user before each release. The highest ref found in the repo's notes is OT-7 (their tracker is
archived), so this one is proposed as **OT-8**; the lead confirms the number. `claude/todo.md` today has no "One-time code"
section (it only mentions OT-2 and OT-2b in an item), so the first commit adds the section.

Proposed entry:

> **OT-8** (BINDING-FLOW, to-do 249; user, 2026-12-23: the converter approved with its zip and its clean-up).
> What: the one-time converter from the old layout (profile format versions 14, 15 and 16; Device Pack blocks and Device
> Library configurations by shape; recovery copies; History entries on restore; OSC Feedback rows) to connections (version
> 17); the window "Update your files for the Binding Flow Editor"; the zip of the originals; the read-back check; Delete Old
> Files / Keep Them; the per-place split of shared actions with a memory.
> Files (proposed names; the build confirms them): `native/crates/core/src/converter/` (shape detector, old-layout reader,
> splitter, check, zip and folder; it can't live in `profile_xml.rs`, which is 1352 lines); the start step in
> `native/crates/app/src/shell/start_steps.rs`; the hooks at the entry points of code map table L (`profile_xml.rs` read,
> `library_profiles.rs`, `library_copy/disk.rs`, `device_pack/files.rs`, `device_zip/actions.rs` read_back,
> `device_zip/wires.rs`, `history/restore.rs`, `recovery.rs`, `app/library_store/*`); the window
> `qml/ConvertFilesWindow.qml`; the old-shape test fixtures (about 150 text files and 29 packs, kept only for its tests);
> the version 14-16 readers in `profile_xml.rs`' `READABLE_VERSIONS`.
> When it can go: only when the user says to remove it (a second person uses the program, user 2026-11-20). Then delete the
> converter, its window, the hooks and the old-shape fixtures, and mark page 16 N1-N36 and 04 S25's last clause as history.
> Status: planned, not built; built in BINDING-FLOW stage 1.

Comments: one `ONE-TIME (OT-8): <what this piece does and that it goes with the converter>` at every hook and piece. CLAUDE.md
names the `#` form (Python); in Rust the comment is `//` and in QML `//` as well (the lead confirms the form). Each of the
about ten entry-point hooks gets its own comment so that a search for `ONE-TIME (OT-8)` lists every place that goes.
Before each release OT-8 is on the list of open one-time code given to the user.

---

Spec lines the lead should also update in the same pass (read here, not changed): 04 S25 (C1) and 04:71 (correction 2);
08 section 8 (a History restore sentence, N23); 09 S158 (C2); 10 section 8 (configurations listed by N1); 01 S9 (start-up
order, N1, N5) and 01 section 4 (the start step); 13 (control-API load, N26); README counts.

Finished: see the clock in the return message.
