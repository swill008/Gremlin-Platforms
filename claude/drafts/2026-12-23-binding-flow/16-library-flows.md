# DRAFT: page 16, section 8, part 4: the Action Library and flows (R17-R20, C9)

Drafter: part "16-library-flows". Started 14:56, finished 15:01 (clock times in `date +%H:%M`, see the end).
Sources read: the design (all sections), its notes, the code map (E.2 and neighbours), pictures 03, 09, 10 and 11, the
spec README, page 07 (model), the writing guide, the glossary, and the spec statements cited below (read on their
pages: 01 S53, S65, S140, S144; 04 S49, S71; 05 S60, S184; 06 S38; 07 S128-S131; 08 S15, S64, S116, S137, S139; 09 S90-S93,
S137-S139; 10 S39, S51, S69, S72-S77; 13 S119-S127).

Tag used on every statement (written out in full each time, as asked): `[new 2026-12-23, user: the BINDING-FLOW design,
D-BINDING-FLOW (<letter>)] (not built yet: BINDING-FLOW stage <n>)`. Decision letters: E.2 (flows, Before box, the
library, drag and drop: notes E.2.1-E.2.3), K (the words), L (the starter set, stages). "(drafter's detail)" marks a
small point the design doesn't state and I chose so the statement can be checked; it is not a user decision.

Words used: Binding Flow Editor / Flow Editor, connection, flow, Preview, Wait, open end, Action Library, Tidy,
"current mode is ...". Select / clear / checkbox. "The profile is running."

Numbering: N1, N2, ... are inside this draft only.

---

## 8 (part 4). The Action Library and flows

### A. The Action Library window and the docked panel

- **N1** It should have one **Action Library** window, opened from Tools › Mapping › Action Library (the Command Palette
  finds it), from the **Open Library** button of the Binding Flow Editor's docked panel, and from the (i) on a row of that
  panel; opening it again raises the same window (one window, as 07 S1), and opening it from (i) selects that row's item.
  It remembers its size and place like the other tool windows. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Touches: 01 S65 (Tools menu, see change C1), 07 S1 (one
  window per tool), 13 S119 (a window declares its actions). See Proposal P1 (toolbar button) and Question 7.

- **N2** It should have a list on the left and a details pane on the right. Above the list: a **Find an action or a
  flow...** box, **Show** (**All**, **Actions**, **Flows**), **Level** (**Any**, **Simple**, **Advanced**) and **Fits**
  (**any control**, **a button**, **an axis**, **a hat**); at the top right the button **Import Flow...** (N30). Find, Show,
  Level and Fits all narrow the same list, and the counts in the group headings follow them. [new 2026-12-23, user: the
  BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Picture 11.

- **N3** The list should have four groups, each a folding heading with its count: **Plain actions (n)**, **Built-in flows
  (n)**, **Mine (n)** and **Imported (n)**. Plain actions is closed at first and the others open. A row shows a drag handle,
  the name and its **Simple** or **Advanced** tag; a name too long for the row is cut with ... and shows in full on hover (as
  09 S91). Built-in flows are in the order the program ships them (N40); Mine and Imported are newest first (as 10 S74)
  (drafter's detail). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW
  stage 2) Picture 11.

- **N4** **Plain actions** should list one row for every kind of action the program has (the action registry, 05 new
  statements of part 1), by the name the Add Action menu shows today, grouped by that kind's heading (Map to, Axis and Hat,
  Logic and Timing, Other); a new kind appears with no change to the Library. It is the Flow Editor's palette: dragging a row
  onto the chart places that action (N37a), and the rows have no **Mine** / **Imported** version. Plain actions are not flows
  and have no Level tag; they fit the inputs their declaration accepts. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1: the editor needs this group to add any box; the rest of the
  Library is stage 2, see Question 1) Touches: 05 S53 (the Add Action Menu list; Question 5), 01 S53.

- **N5** The Binding Flow Editor should dock the same items in its right-hand panel titled **Action Library**, built like the
  Device Mapping Editor's side panels (pin, fold, a drawer left ajar, a width the user sets; 07 S128-S131), with: **Open
  Library**, the Find box, **Show** and **Level** as in N2, one line **Fits: <control> (a button / an axis / a hat)**, the
  four groups of N3 (Plain actions closed), and at the foot the line "Drag a row onto the chart or onto a control's box.
  (i): more in the Library." The panel's fold, pin and width are remembered like the Mapping Editor's (07 S128); its
  Find, Show and Level are not remembered. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 2; in stage 1 the panel holds the Plain actions group only, Question 1) Pictures 03, 09, 10.

- **N6** In the docked panel, **Fits** should follow the control picked in the Setup tree or filtered to in the chart: a
  button, an axis or a hat control shows only the items that fit it; with several controls shown, or none picked, it reads
  "Fits: any control" and filters nothing. Picking another control changes the list at once. [new 2026-12-23, user: the
  BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Picture 03, 09.

- **N7** A row in the docked panel should have an (i) button that opens the Action Library window with that item selected
  (N1); a single click only selects the row; hovering it shows a one-line card, the first sentence of the item's
  "What it does" (N12). Enter on the selected row inserts it as N31 describes for **Use in Flow Editor**. [new 2026-12-23,
  user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Picture 03, 09; (drafter's
  detail: the single click and Enter; the design says "clicking an item, or Open Library, opens it in the Library", notes
  E.2.3, which I read as the (i) of picture 09; Question 7).

### B. What the Library shows about an item

- **N8** Selecting a row in the Library window should show, on the right: the item's name; one line of facts (its origin
  **Built-in**, **Mine** or **Imported**; **Simple** or **Advanced**; what it fits; for a flow "a flow of n boxes with n
  open ends"; "read-only" for a built-in); then four sections **What it does**, **Where to use it**, **How it flows** and
  **Settings you'll want to change**; then the buttons of N10. A section with no text is left out; **How it flows** is
  always there for a flow. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet:
  BINDING-FLOW stage 2) Picture 11.

- **N9** **How it flows** should draw the flow's boxes and connections in the Binding Flow Editor's look (picture 11), for
  looking only: nothing in it can be moved, selected or connected. Every open end is drawn as a hollow circle with the
  words "open end" and a number badge; a box with a note has a number badge; the badges are explained in a numbered list
  beside the chart ("1 your control connects here", "2 presses the key (change it)", "3 waits, then goes round again while
  held"). A loop through a Wait box is drawn as the editor draws it. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Touches: the editor's drawing (part 1 of page 16).

- **N10** The buttons under the details should be **Use in Flow Editor**, **Duplicate to Mine** and **Export Flow...** (on a
  flow); on a Plain action only **Use in Flow Editor**. Each is greyed with its reason (13 S121) when it can't be used:
  Use in Flow Editor while the profile is running ("The profile is running.", N35). [new 2026-12-23, user: the
  BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Picture 11 draws the third button as
  "Export..."; see Proposal P2 (one word).

- **N11** Each built-in flow should come with its own written explanation: What it does, Where to use it, How it flows (the
  numbered notes of N9: what to connect, what to change, what loops) and Settings you'll want to change, written with the
  item, in the program's words (writing guide, glossary). For a flow of the user's own (Mine or Imported) the texts are the
  description given when it was saved: it shows under **What it does**, and the other text sections are left out (N8); the
  chart still shows its open ends, numbered (N9). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2)

- **N12** A Plain action's details should show its name, its heading, what it does (one line), the inputs it fits (button,
  axis, hat) and its connection points, all read from its declaration; no How it flows chart, only the box with its points.
  [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 1 for the text,
  stage 2 for the details pane) Needs a "what it does" line in each declaration: Question 4.

- **N13** **Fits** should be worked out from the declarations, never typed in per item: a Plain action fits the inputs its
  declaration accepts; a flow fits an input when every box its open ends lead into accepts it (a flow of boxes that take
  only an axis fits an axis; one that takes both a button and an axis fits either). A flow with no open end fits any
  control. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  Touches: the registry's "accepted inputs" (05 new statements, part 1).

- **N14** **Simple** and **Advanced** should be a tag on each flow, set by the writer of a built-in and chosen by the user
  when saving their own (N22); they only filter the list and carry no rule. [new 2026-12-23, user: the BINDING-FLOW
  design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Note: the Sensitivity window's **Basic / Advanced**
  (05 S155) is a different switch; Question 8.

### C. Built-in, Mine and Imported

- **N15** **Built-in** flows should ship with the program, read-only: they can't be renamed, edited, deleted or moved; they
  have no file in the Action Library folder; **Duplicate to Mine** makes an editable copy. [new 2026-12-23, user: the
  BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N16** **Mine** and **Imported** should be kept as one file per item, each a `.gflow` file, in the **Action Library
  folder**, a folder of its own in the data folder next to the Device Library's (default `<data folder>\action library`
  beside `device library`; 10 files table). An item is in Mine when the user saved or duplicated it, and in Imported when
  it came in through Import Flow...; the same item is never in both. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Question 6 (a setting for the folder and the Library
  window finding files put there by hand).

- **N17** A **Mine** or **Imported** item's menu (right-click on its row, here and in the docked panel) should hold:
  **Use in Flow Editor**, **Duplicate to Mine**, **Rename...**, **Edit Description...**, **Export Flow...**, **Show in
  Folder** and **Delete...**; a built-in's menu holds only the first two and **Export Flow...**. Rename takes one line up to
  40 characters (as a configuration's name, 10 S73); Edit Description takes any length; both can be changed on Mine and
  Imported (drafter's detail: Imported is editable like Mine so the user can fix a name). **Delete...** asks first, naming the
  item, in the program's shared question (01 S140): "This can't be undone." Plain actions have a menu of **Use in Flow
  Editor** only. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage
  2) Question 3 (History or not).

- **N18** **Duplicate to Mine** should add a copy to Mine under the name "<name> (copy)" ("(copy 2)" and so on when taken)
  with the same description, Level and boxes, and select it; duplicating a built-in, an imported item or one of Mine all
  work the same. A Plain action can't be duplicated. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2) (drafter's detail: the name.)

- **N19** The Library's own files should not be locked while the profile is running: browsing, Find, Duplicate to Mine,
  Rename, Edit Description, Delete, Export Flow, Import Flow and Save as Flow all work, because they change no saved
  profile (as the Device Library, 04 S49). Only putting an item into the profile is locked (N35). [new 2026-12-23, user:
  the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Touches: 04 S49 (change C3).

- **N20** An item's file that can't be read (damaged, not a flow file, or from a newer version of the program) should be
  left out of the list with one log warning and kept on disk, as an unreadable `library.json` row is (10 S57); the Library
  window says nothing more. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet:
  BINDING-FLOW stage 2) (drafter's detail.)

### D. Making, importing and exporting flows

- **N21** **Save as Flow...** should be on the chart's right-click menu when boxes are selected, in the editor's Edit or
  Insert menu with the same enabled rule, and in the docked panel's heading menu for Mine (picture 10 shows the first two
  ways). It is disabled with the reason "Select boxes first." when nothing but controls and drawn gates is selected, because
  controls, and the drawn Mode, Claim and Pause gates, are never part of a flow. It works while the profile is running
  (selecting is allowed, N19). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet:
  BINDING-FLOW stage 2) Touches: 07 S135-style disabled rows (01 S66: the editor greys its Edit items with a reason).

- **N22** **Save as Flow...** should open a box titled **Save as Flow** with **Name** (one line up to 40 characters,
  required), **Description** (any length; it becomes the flow's "What it does", N11), **Level** (**Simple**, **Advanced**;
  **Advanced** at first, drafter's detail) and the line "Saved to Action Library > Mine (export it from there to share
  it)", then a note box (N23), **Cancel** and **Save**. Save adds the flow to Mine at once, in the docked panel too, and
  selects it. It changes nothing in the profile: no Undo step, no History entry, the profile isn't marked as changed.
  [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Picture 10.

- **N23** A flow should hold: the selected boxes with their settings and, when they were moved, their places; the
  connections between selected boxes with their numbers (R3); and one **open end** for every connection that came into a
  selected box from outside the selection (from a control, a drawn gate or an unselected box). The note box in Save as Flow
  says so: "n open end(s): where the connection into <box> came from (<where>). Whoever inserts the flow connects their own
  control there. Nothing in the profile changes." A connection that leaves the selection to an unselected box isn't kept;
  the note adds "n connection(s) to boxes you didn't select aren't kept." [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Questions 2 (outgoing connections, several connections into
  one box) and 9 (programs). Picture 10 draws the first sentence only.

- **N24** A flow should never hold a link to a program or profile: a Run Command or Load Profile box in it keeps only the
  path as written, and when the flow is inserted that box shows the path with **Link...** and "Not linked" until the user
  links it, as a device file's do (08 S137, 05 S184), whoever made the flow. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Question 9.

- **N25** Saving with the name of a flow already in Mine should ask "A flow called <name> is already in Mine." with
  **Replace**, **Keep Both** and **Cancel**; Keep Both saves the new one as "<name> (2)"; Replace puts the new flow in the old
  one's place (its Mine order stays) and says "This can't be undone." (01 S140). Names are never unique across groups (a
  built-in and an imported flow may share a name). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2) (drafter's detail: the design says nothing about a name already used.)

- **N26** **Export Flow...** should write one flow to a file the user names, `<name>.gflow`, in the Windows Save box starting
  in the last folder used, holding what N23 and N24 say (name, description, Level, boxes, settings, places, connections, open
  ends), the program's version and the flow format's version, and nothing of the profile it came from (no controls, device
  names, mode names other than those a Condition tests, vJoy numbers other than those the boxes name). It also works on a
  built-in. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)

- **N27** **Import Flow...** (the button at the top right of the Library window and the Library panel's menu) should open
  the Windows Open box for `.gflow` files, read each chosen file, and add one item per file to **Imported**, selected. It
  only stores: no profile changes, no Before box (that comes at insertion, N31), and it works while the profile is
  running. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  Touches: 10 S39, S76 (the Device Library's import page is the model; this one needs no page).

- **N28** A `.gflow` file that can't be imported (not a flow file, damaged, a newer format than this program reads, or one
  naming an action this program doesn't have) should add nothing and say why in one message naming the file: "<file> can't
  be imported: <reason>." Several files: the readable ones are added and each unreadable one is named. A name already used
  in Imported or Mine takes the next free "(2)", "(3)" and is not asked about. [new 2026-12-23, user: the BINDING-FLOW
  design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) (drafter's detail: the wording and the rule for taken
  names.)

- **N29** Flows should not stay linked to their source: inserting copies the boxes in (N32); later changes to the library
  item, or its deletion, never reach a profile; an edit in the profile never reaches the library item. To change a flow
  the user inserts it, edits the boxes and uses Save as Flow... (N25). [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Design section 11 (linked flows out of scope).

### E. Putting a flow or an action into the profile

- **N30** The file part of N27 is also reached by dropping `.gflow` files on the Action Library window or on its docked
  panel (N38). A dropped file of any other kind (`.gmap`, `.zip`, ...) isn't read and says "Only .gflow files can be added
  here." [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  Touches: 10 S39 (a dropped `.zip` is not read; the same rule). (drafter's detail: the message.)

- **N31** **Use in Flow Editor** (the button of N10, a menu item of N17, Enter on a row in the panel, or a double-click on a
  row in the window, Proposal P3) should open the Binding Flow Editor if it is closed (or raise it) and insert the item
  there: connected to the control the editor is showing when it shows one control, placed in the current mode's lane with
  its open ends left open when it shows everything. It does what dropping the row onto that control's box would (N37b). A
  flow that doesn't fit the control (N13) is refused: nothing changes and the status bar says "<name> doesn't fit
  <control>: it takes <a button / an axis / a hat>." [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2) Touches: 05 (the registry's accepted inputs). (drafter's detail: the lane, the
  refusal's wording.)

- **N32** Inserting a flow should add copies of its boxes with new ids to the profile, in the lane of the mode where it
  is dropped; the boxes keep the places they have in the flow, relative to each other, so it lands in the shape it was
  saved in with its top left where it was dropped (boxes with no saved place are laid out automatically); the connections
  between them come with their numbers; every open end is drawn on the chart as a hollow circle until a connection ends
  there. Inserting the same flow twice gives two sets of boxes with their own memories. It replaces nothing and removes
  nothing. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2)
  Touches: 06 (one box one memory), 08 S15 (places are not recorded in History).

- **N33** Dropped onto a control's box, or inserted with Use in Flow Editor while one control is shown, the flow's open end
  number 1 should get a connection from that control, numbered after the control's other connections (R3); any other open
  ends stay open. Dropped onto empty chart or an open end of another flow, nothing is connected. A control dragged from the
  Setup tree onto an open end connects it (N37). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not
  built yet: BINDING-FLOW stage 2) Question 2 (open ends: saved in the profile?).

- **N34** Before the profile changes, inserting a flow should show the Device Library's warning box, made from the same plan
  (10 S69, 08 S64, S137, S139) and titled **Before you insert "<name>"**, with these parts as they apply: an output this PC
  doesn't have ("vJoy 4 isn't on this PC, and 1 action sends to it.") with **Send them to** (this PC's vJoys, those the
  profile doesn't use first, a vJoy it uses too shown with "Other actions of this profile use vJoy 1 too, so two inputs
  may press the same button."; the last choice, the original vJoy shown "(not on this PC)", leaves the actions as they are
  and they show red until fixed, counted by Health); a mode the flow tests that the profile lacks ("It tests the mode
  Landing, which this profile doesn't have.") with a checkbox **Create the mode that is missing here**, selected at first
  (clear it and the test stays, red); missing Logical Device inputs, OSC inputs and targets, keys it types, network
  addresses it sends to, sounds it brings and programs with **Link...** as in 10 S69; and always the line "Inserting only
  adds: copies of the flow's n boxes, connected to <control> where you dropped it. Nothing in your profile is replaced. One
  Undo takes the whole insert back." **Cancel** changes nothing; **Insert** inserts. A flow with red items can still be
  used in Preview. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage
  2) Question 10 (whether the box shows when there is nothing to ask). Picture 09. Touches: 10 S69 (change C2), glossary
  row 259, 08 S64 (the list), 13 S123 (N41).

- **N35** Insert, and any drop that would insert, should be refused while the profile is running, with no new text (04 S49):
  the docked panel's rows are greyed and can't be dragged in, the Library window's **Use in Flow Editor** is greyed with
  "The profile is running.", and Enter does nothing. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2) Touches: 04 S49 (change C3); the editor's running rule is R11.

- **N36** One insert should be one named Undo step in the profile model's one Undo list (R10): "Insert <name>". Undo takes
  back every box and connection it added and every mode, Logical Device input, OSC input and target and vJoy choice the Before
  box made; Redo puts them back. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet:
  BINDING-FLOW stage 2) Touches: 10 S41 (Copy's Undo is its model), 08 (Undo of an import).

### F. Drag and drop

- **N37** Every drag should have the same effect as the button or menu item that does the same, and be the same declared
  action (13 S125): the list below is the whole set. Each shows a drop target (a highlight) while it is over a place it
  can land and the no-drop cursor elsewhere; a drop anywhere else does nothing. [new 2026-12-23, user: the BINDING-FLOW
  design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW stage 2) Touches: 13 S125 (change C4).
  - **N37a** A library row (docked panel or Library window; the drag starts at its drag handle) onto **empty chart**:
    inserted there (N32), nothing connected. Between windows the drag is a system drag, as the action rows of Device
    Bindings are today (`ActionNode.qml`).
  - **N37b** A library row onto a **control's box**: inserted and connected in one move (N33), through the Before box when
    it has something to ask (N34). A Plain action is placed and connected the same way, and refused the same way when it
    doesn't fit (N31).
  - **N37c** A control from the **Setup tree** onto an **open end**: the connection is made (a control that doesn't fit the
    box the open end leads into is refused as N31). (Setup tree onto empty chart is part 1.)
  - **N37d** **Selected boxes** onto **Mine** (the panel's Mine heading or the Library window's Mine): opens **Save as
    Flow** (N22) with the Name filled with the first selected box's name; the flow is saved when the user chooses Save.
  - **N37e** A **`.gflow` file** from File Explorer onto the Library window or its panel: imported (N30).
  - **N37f** A library row onto a **control's row on a binding page**: opens the Binding Flow Editor at that control with
    the item inserted and connected (R16; the ways in are drafted in part 1 of page 16), through the same Before box.

- **N38** The buttons stay as a second way and are reachable without a mouse: the list and the panel move with the arrow
  keys, Enter uses the row (N31), the Menu key and Shift+F10 open its menu (as 10 S43), Delete asks to delete a Mine or
  Imported item (N17). [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built yet: BINDING-FLOW
  stage 2) (drafter's detail: the keys.)

### G. The starter set

- **N39** The program should ship exactly these ten built-in flows, in this order, with these tags (should; the design
  says "editable later"): **Toggle on press** (Simple, fits a button), **Short / long press** (Simple, button), **Double tap
  for a second button** (Simple, button), **Hold to repeat a key** (Simple, button), **Mode shift** (Advanced, button),
  **Cycle through modes** (Advanced, button), **Axis curve (gentle center)** (Simple, axis), **Axis with a precision button**
  (Advanced, axis), **Throttle detents** (Advanced, axis), **Two-stage trigger** (Advanced, button). [new 2026-12-23, user:
  the BINDING-FLOW design, D-BINDING-FLOW (L)] (not built yet: BINDING-FLOW stage 2) Levels and order are from picture 11
  and the section 10 list; "Fits" from section 10 of the design (seven fit a button, notes: final screens). Question 11
  (what each holds) and Proposal P4.

- **N40** Each starter flow should be made only of actions the program already has (and Wait), have one open end for the
  user's control, have all four texts of N11, and do what its name and its "What it does" say when inserted on a fitting
  control and the profile runs, with the output boxes naming vJoy 1 and a button the text tells the user to change under
  "Settings you'll want to change". [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (L)] (not built yet:
  BINDING-FLOW stage 2) Picture 11 ("Hold to repeat a key": Map to Keyboard F5, then Wait 200 ms while held, back to the
  key). Question 11.

### H. Control API

- **N41** Every control of the Library window, of its docked panel and every drag of N37 should be a declared action (13
  S119-S127): the window's key is `actionLibrary`; the panel's actions belong to the Binding Flow Editor's key. Rows are
  named by the name shown (13 S124); a name matching several rows (the same name in Mine and Imported) is `bad_args`
  listing them. The actions: select a row; use in the Flow Editor; duplicate; rename; edit description; export (the file as an
  argument); import (the file as an argument); delete (destructive, asks as 13 S123); save as flow (name, description,
  level as arguments, with the selected boxes); insert (the item and, when wanted, the control, the mode and the
  output choices); connect a control to an open end. An insert opens the same Before box a drag would; a test answers it with
  the box's own actions as for Copy and Restore. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not
  built yet: BINDING-FLOW stage 2) Touches: 13 S119-S127, `tests/data/action_ids.txt`. The exact ids are the lead's.

---

## Changes to existing statements (quote, new text, why)

- **C1, 01 S65** (the Tools menu; text read: "Tools: Viewers (vJoy Viewer, Input Tester...), Device Setup (...), Mapping
  (with **Search...**, S157 ...), **Screen Saver Mode...**, History, Options, **Profile Settings...**, **Scripts...**")
  New text: Mapping also holds **Action Library** (and **Binding Flow Editor**, drafted in part 1; the two drafts both
  touch this row, so the lead should merge them). Why: R16, J. [new 2026-12-23, user: the BINDING-FLOW design,
  D-BINDING-FLOW (J)] (not built yet: BINDING-FLOW stage 2 for Action Library; stage 1 for Binding Flow Editor)

- **C2, 10 S69** (read in full above) First words: "Copy to Another Stick and Restore to This Stick should warn and ask
  like an import does (08 S64, S137, S139), from the same plan: ...". New text: "Copy to Another Stick, Restore to This
  Stick and Insert a flow into the Binding Flow Editor (16 N34) should warn and ask like an import does ..., from the same
  plan: ..." and the box's title is **Before you copy** / **Before you restore** / **Before you insert "<name>"**. Why: R19:
  one plan, one box, three users. The plan's "what isn't per profile is made once" sentence doesn't apply to an insert (one
  profile). Glossary row 259 gains the third title. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2)

- **C3, 04 S49** (read in full above) In the sentence "Not locked, because they are not saved in the profile: Module Setup
  (...), Logical Device controls and OSC device setup, Options, the Device Library and the Device Pack window itself."
  New text: adds "the Action Library's own files (browsing, saving a flow, importing, exporting, renaming, deleting); only
  inserting an item into the profile is locked". The part-1 draft adds the moving-boxes line (already approved): the
  lead should merge the two. Why: R11, N19, N35. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)]
  (not built yet: BINDING-FLOW stage 2)

- **C4, 13 S125** Current text: "A drag that sets a value (a curve handle, a slider-like handle, a deadzone, a chip's size
  or place in the Device Mapping Editor) has an action that takes the value as an argument (for example
  `deviceMap.chip.move {row, x, y}`)." New text adds: "and a drag that puts one thing on another (a library row onto a
  control's box, selected boxes onto the Library's Mine, a file onto a list) has an action that takes the thing and the
  place as arguments." Why: R20 says "every drag the same action as its button (13 S125)", but S125 names only value drags,
  so these would otherwise have no rule. [new 2026-12-23, user: the BINDING-FLOW design, D-BINDING-FLOW (E.2)] (not built
  yet: BINDING-FLOW stage 2)

- **C5, 01 S53** (the Add Action Menu list in Options; text read) "Add Action Menu: tick to offer an action, drag by its
  handle to reorder within its kind ..., 'X of Y offered', and Reset to Default ..." Depends on Question 5: either it stays and
  the Library's **Plain actions** group honours it, or it goes with the row menu's **Add Action** (R16, J). No new text until
  the user answers.

Not changed on purpose: 04 S71 (a deleted action stays while another input uses it) belongs to part 1 (boxes and
connections); 08 S15 already says places aren't recorded; 10 S39 and S76 (the Device Library's own drop and import)
stay as they are.

---

## Proposals for the user (better designs; not written into the statements)

- **P1, a toolbar button for the Action Library?** J decided a Flow Editor button only, and the notes (E.2.3) said the
  Library is "opened also from the toolbar". I followed J: Tools menu, the panel's Open Library, and (i). Why raise it: a
  user who only wants to browse examples has to know the Tools menu. Effort: tiny, no timing data (a button like
  MainToolbar's others); but the toolbar's width rule (Main.qml:87-105) makes every button cost width.

- **P2, one word for export.** Picture 11 says **Export...**, the design says **Export Flow...** (R18), and the import button
  says **Import Flow...**. I wrote Export Flow... everywhere; one word on both ends (also matches the Device Library's
  Export / Import Device).

- **P3, double-click on a row in the Library window inserts it** (as double-clicking a saved setup opens Copy in the Device
  Library, 10 S40). Not in the design; I put it into N31 only as an option. Say if you want it, or drop it.

- **P4, "Axis with a precision button" overlaps the Sensitivity window** (05 S155-S168: Precision button, Normal and
  Precision curves, "Sensitivity - Precision: <button>"). A built-in flow that builds the same thing in boxes may confuse
  ("which one do I edit?"). Better: keep it only if the box version does something the Sensitivity window can't (for
  example precision that also changes a second box), or replace it with a different Advanced axis flow.

- **P5, "Made by" on flows**, as a configuration has (10 S73): an imported flow would say who wrote it and when it came in,
  so Imported isn't a mystery pile. Cheap: one more field in the file, a line under the name. Not in the design.

- **P6, a name for the Library's top group.** "Plain actions" reads well in the picture, but "Plain" competes with "Simple".
  Option: **Single actions**. Only a wording point; the glossary decides.

- **P7, search inside flows.** Find matches names only in the design. Better: Find also matches the text of What it does and
  Where to use it, so "repeat" finds "Hold to repeat a key". N2 says only "Find". Proposal: names and
  the four texts; one rule, no cost beyond the index. (Memory: search means typing, instant.)

---

## Questions for the user (real gaps)

1. **Stage 1 needs the docked panel's Plain actions group, but the Library is stage 2.** Without a palette the editor can't
   add a box. Options: a) stage 1 ships the docked panel with the Plain actions group, Find and Fits only; stage 2 adds
   flows, the window, Save/Import/Export (recommended: the editor is usable at stage 1 and nothing is thrown away); b) stage
   1 adds boxes only by the row menu, no panel (nothing to build twice, but the editor is awkward until stage 2); c) move
   the whole Library to stage 1 (bigger stage 1, which is already about 45-55 agents).
2. **Open ends and what a flow holds.** Three small gaps in N23, N33: (i) a connection that leaves the selection to an
   unselected box: a) not kept, with a line in the Save box saying so (recommended: simple, flows have inputs only, as the
   design says); b) refuse to save until the selection is closed; (ii) two outside connections into one box (for example
   Button 3 and Button 4 both into a Tempo): a) one open end per outside connection, so two, each connected separately
   (recommended; what the user saw in picture 10); b) one open end per box that accepts several; (iii) are open ends saved in
   the profile (version 17) when the user leaves a flow unconnected and saves? a) yes, an open end is part of the profile
   (recommended: otherwise the boxes lose their entry at the next save and the logic checker hint "a box nothing reaches"
   is the only trace); b) no, they vanish on save.
3. **Is the Library's content in History and is a delete undoable?** The Device Library records its own file changes in
   Tools › History (10 S51). a) No History; Delete... says "This can't be undone." and Export is the backup (recommended:
   smaller, the files are the user's own); b) like the Device Library: every save, import, rename and delete is a History
   entry and Delete can be restored (bigger: a new History area).
4. **Each action needs a one-line "what it does"** for the Plain actions details (N12), and the registry's declaration (R6)
   doesn't list one. a) add a `what it does` text to every declaration, checked by the guard test (recommended: one owner,
   Help can reuse it); b) the Library reads it from Help's action pages (a second list of texts).
5. **The Add Action Menu list in Options (01 S53)** chooses and orders the actions the row menu's Add Action offered; R16
   removes Add Action from the row menu. a) Plain actions shows exactly the ticked actions in that order, and the Options list
   stays (recommended: the user's choices keep their meaning and the count may differ from 27); b) Plain actions shows every
   kind and the Options list goes; c) it stays for the row menu only if some page keeps an Add Action.
6. **The Library's folder and files added by hand.** a) a setting in the Library window ("Action Library folder", default
   beside the Device Library's) and the list re-reads when the window gets focus (recommended: like the Device Library,
   10 S72's Settings; a person can drop a file in and see it); b) fixed folder, read only when the program starts.
7. **How does an item open the Library from the panel?** The design says "clicking an item, or Open Library, opens it in the
   Library" (notes E.2.3); picture 09 draws an (i) button. a) (i) opens it, a click only selects (what N7 says,
   recommended: a click must stay free for selecting and dragging); b) a click opens the window.
8. **Does Simple / Advanced say anything?** Today it only filters. a) only a filter tag (as N14, recommended); b) Simple
   hides boxes in "How it flows" notes that only an Advanced reader needs; c) a Simple/Advanced switch for the whole editor
   (not in the design; a separate feature).
9. **Links and the user's own flows.** 08 S137 says a program or profile is never carried, only its path, and imports come in
   unlinked; but a setup the user saved themself keeps its links. For a flow: a) never any link in a flow, so Mine and
   Imported both insert "Not linked" (recommended: the file can be copied anywhere, one rule); b) Mine keeps links (needs a
   second storage for the link, and the Mine file can then not be exported as is).
10. **Does the Before box open every time?** The design (R19) shows it on insert. a) only when the plan has something to
    ask or warn about; a flow with nothing missing inserts at once, so a plain drag is one gesture (recommended: the
    point of drag and drop is fewer clicks); b) always, because the box also says "Inserting only adds..." (picture 09).
11. **What does each starter flow contain?** The design gives names, levels and Fits and the picture of "Hold to repeat a
    key"; the other nine are named only (for example what "Mode shift" changes, or what the second stage of "Two-stage
    trigger" is). a) the lead writes each from existing actions and the user sees one picture of each in the editor's look
    before they are built (recommended: image first, and the texts of N11 are written then); b) the builder decides.
12. **Which lane when a flow is inserted from the Library window while everything is shown?** N31 uses the status bar's
    current mode. a) as written (recommended); b) always the Default mode; c) ask.

---

## Tests the statements need (one line each)

- Store: `.gflow` round trip (save, close, reopen: same boxes, settings, places, connections with numbers, open ends, name,
  description, Level); a damaged, a newer-format and an unknown-action file are refused or left out (N20, N28); the folder
  holds one file per Mine and Imported item and none for built-ins.
- Built-ins: a guard test fails when a built-in flow lacks any of the four texts, a Level, or a fitting open end, or the
  shipped list differs from N39; each builds in the real engine with no unfinished box (N40); each, inserted on a fitting
  control, does what its text says (one behaviour test each, on the real path, failing today because Wait and flows don't
  exist).
- Fits: from declarations only (a Plain action, a flow with one, two and no open ends; a button flow refused on an axis,
  N13, N31); the panel's Fits follows the picked control (N6).
- Save as Flow: the selection's rules (controls and gates left out; open ends for outside connections; outgoing
  connections not kept; Question 2 answers); no Undo step, no History entry, profile not marked changed (N22); the name
  question (N25).
- Insert: new ids; places kept relative; connected to open end 1 of a control; refused on a misfit; refused while running
  with the one note; one Undo step takes back every box, connection and what the Before box created (N32-N36); the same
  flow twice gives two memories (06).
- Before box: the same plan as Copy and Restore (one source of the lines), the Send them to choices, Create, "leave as it
  is" shows red and Health counts it, Cancel changes nothing, a missing vJoy doesn't stop Preview; programs always arrive
  not linked (N24).
- Import / Export: a file made by Export imports to the same flow; several files; a dropped non-flow file is refused;
  import changes no profile and works while running (N19, N27, N30).
- Windows: the Library window and the panel show the same items; filters and counts (N2, N3); selecting shows the four
  sections and the chart with numbered badges; (i) selects in the window (N7); size and place remembered (N1); the picture
  compare of the window and panel against pictures 09, 10, 11 before any install.
- Drag and drop: each drag of N37 equals its button's action (the same function, 13 S125); targets highlight; a drop on
  nothing does nothing; a drag between the Library window and the editor works as a system drag; the guard test of 13 S127
  finds no control without an action in the new files.
- Control API: ids follow 13 S120, rows by shown name (a name in two groups is `bad_args` listing them), `delete` asks as
  13 S123, an insert's Before box is answered by the box's own actions; the pinned id list (`tests/data/action_ids.txt`).
- Map and Help: every new file is on the program map (the guard test); glossary rows for Action Library, Plain actions,
  Built-in, Mine, Imported, Fits, flow, open end, Save as Flow, Import Flow, Export Flow, Use in Flow Editor, Duplicate to
  Mine.

---

Start 14:56, end 15:01.
