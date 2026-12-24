# What's New draft lines for trial 9 (WHATSNEW, PC clock 15:59 to ~16:10)

Draft only, for release-notes/DRAFT-next.md on pf9/trial9. The version stays 2.0.7 (the heading stays "What's new in (next version)"). Style and sections follow the existing DRAFT-next.md (New Features, Improvements, Changed, Removed, Fixes). Sources read: the user's answers in claude/plans/2026-12-24-questions-*.md (1325, 1340, 1350, 1425, 1540, 1615, 1525-world-core), handover section 26 and addenda, NOBANDS-CONTRACT.md, the frames branch's spec rows, the Stage 2 questions file. Lines marked [CHECK] describe work still being merged or built; the lead drops or rewords them if it is not in the trial 9 build. Lines marked [REPLACES] change a line already in DRAFT-next.md.

## What's new in (next version)

### ✨ New Features

- **One blank map for the Binding Flow Editor.** The chart is now one map that you can move around freely, like the Device Mapping Editor's. There are no mode bands any more. Boxes, gates, chips and frames can sit anywhere, and the program remembers each place. The first layout puts items in straight rows from the top left. A new item with no place goes on the next free row below the lowest item, from the left edge. [CHECK: no-bands change]

- **See each box's mode.** When a profile has more than one mode, each control box shows a small tag with its mode's name. [CHECK: no-bands change]

- **Grid, snap and guides.** The Binding Flow Editor has a copy of the Device Mapping Editor's alignment tools. **View › Grid › Show Grid** (Ctrl+') with a **Size** list (1 to 400, 8 at first), **Snap to Grid** (Ctrl+Shift+') and **Snap to Entities** (Ctrl+Shift+;) are on at first. Hold Ctrl while dragging to turn snapping off for that drag (listed in Help › Keyboard Shortcuts…). Drag a ruler guide out of a ruler to line boxes up. **Show Guides** (Ctrl+;) and **Clear Guides** are in the View menu. The grid settings are program-wide. Guides are saved with the profile's layout, and each add, move or delete of a guide is one Undo step ("Add Guide", "Move Guide", "Delete Guide"); **Clear Guides** is one step. New items land on the grid, and a guide edit works while the profile is running. [CHECK: grid, snap, guides]

- **Labelled frames.** **Insert › Frame** lets you draw a labelled rectangle on the map to group boxes, for example "Throttle". Select a frame to see its resize handles. Dragging a frame carries every box fully inside it. Ctrl+drag moves the frame alone. Double-click the label to rename it. Nothing is forced into a frame, and Tidy never moves a frame. Each add, move, resize, rename and delete is one Undo step, and **Insert › Frame** works while the profile is running. Frames are saved with the profile's layout. [CHECK: frames]

- **Show Only a Mode.** **View › Show Only a Mode** dims every other mode: those boxes stay visible but faint and can't be clicked or selected. The first row, **All Modes**, shows everything again. Frames always stay normal, and a frame drag carries only the normal boxes. The choice is kept for every profile and is not saved in the profile. [CHECK: Show Only a Mode, answer 24 a]

- **Gates and chips are boxes too.** Mode gates, Claim gates, Pause gates and inherited chips can be selected and moved like boxes, each move is one Undo step, and the place is saved. They can't be deleted or given connections. Double-clicking a Claim gate opens Module Setup for that device.

- **Make a Central Box.** Right-click a Mode or Claim gate and choose **Make a Central Box** to join every path that passes the same gate into one dashed box with numbered points. Right-click the central box and choose **Split into Gates** to put them back. A central box can be selected and moved like any box, and Delete splits it back into gates. Nothing combines on its own. While the profile is paused, a joined Claim box gets a Pause central box right after it. [CHECK: central box opt-in] [REPLACES the line "Gates show who may run" only where it speaks of one gate for each path]

- **Free control boxes.** Drop a control from the Setup tree on an empty part of the map and it becomes a control box where you dropped it, with no connection. It is saved in the layout and becomes a binding when you make its first connection, in one Undo step.

- **Move any box and keep it.** Everything on the map can be moved and the place is stored. **Arrange › Tidy Everything** and **Tidy Selection** lay items in rows only when you choose them. Adding, connecting or deleting other boxes never moves an item. Tidy Selection starts from the selection's own top left, and Tidy leaves one empty row between modes. [REPLACES "Tidy and arrange" where it says a box keeps its place only in some cases]

- **Items from another profile keep their shape.** A Device Pack or Device Library configuration brought in lands as one block on the first free rows below everything. Restore and a whole-profile import keep their places, and so does a Swap's automatic backup of the same profile when you Make it Active. [CHECK: world2 reworded for no bands; the backup line needs the answer 36 change]

- **The Action Library.** Ready-made actions and saved **flows** (groups of boxes with open ends) are listed in a window and docked beside the chart, in four groups: **Built-in**, **Mine**, **Imported** and **Plain actions**. A flow is one `.gflow` file in the Action Library folder, named from the flow's name. **Save as Flow…** keeps the selected boxes. **Export Flow…** and **Import Flow…** share a flow as a file, and you can drop a `.gflow` file from File Explorer. **Rename…**, **Edit Description…** and **Show in Folder** are on a flow's menu. Nine starter flows come with the program. [CHECK: Stage 2 merge; confirm the starter flows' names against the built program]

- **Insert a flow.** Drag a row from the Action Library onto the chart, onto a binding page's row, or between windows, or use Insert. A **Before you insert** box lists what the flow needs (modes, outputs and other devices) and what is already in use, and one Undo takes back everything an insert made, including modes and Logical Device or OSC inputs it added. Missing things show red on the chart after an insert. [CHECK: Stage 2 merge]

### 🔧 Improvements

- **Each control lights on its own.** Press two buttons and both paths and both Setup rows light, and each fades 2 seconds after that control's last event. The control box and the output boxes get a solid bright green fill with dark text so they stand out. A lit Setup row stays lit while its control is held, and fades after the release. The status bar names the newest press or release. [REPLACES "See a press travel" where it says a new event replaces the earlier lights]

- **Fade Highlights.** **View › Fade Highlights** is on at first. Cleared, a lit path stays lit until that control's next event. It is remembered with the editor's settings.

- **The Setup tree follows your press.** Press a control and the tree scrolls its row into view.

- **One rule for "this axis moved".** The Binding Flow Editor, Listen and the Device Bindings page use the same rule, Significance (moved more than a third of its travel). Module Setup's own press setting is not changed.

- **The wheel zooms.** In the Binding Flow Editor the plain mouse wheel zooms at the pointer, as in the Device Mapping Editor. Shift+wheel scrolls across and Ctrl+wheel scrolls up and down. Help › Keyboard Shortcuts… and Help say so. The Flow Editor's chart pans with middle-drag or Space + left-drag, and the whole visible area takes clicks, menus and box select. [REPLACES "The canvas zooms from 10% to 400%" if the zoom range changed]

- **A press far away zooms to show it.** When the pressed control's paths are far apart, the chart zooms out just enough to show them all and stays there. If they already fit, nothing zooms.

- **The Update your files window fits its content.** Its height follows what it shows.

- **Saving a profile with replaced characters asks first.** If a file was opened with characters that couldn't be read, Save says so and asks "Save anyway?". `profile.save` and `profile.export` answer refused unless the call passes `confirm: true`. After one confirmed save it stops asking.

- **The keys list reads in one line.** Short keys such as Ctrl+Z no longer wrap in Help › Keyboard Shortcuts…. [CHECK: needs a look on the real window]

- **Pause and Resume show at once.** While the profile runs, choosing Pause or Resume (or changing mode) shows on an open Binding Flow Editor straight away, with no control pressed first. [CHECK: box s2/central-optin d530e523d, b50d7af6d]

- **Move Earlier and Move Later at the ends.** On a control box and on a connection the rows stay in the menu, grayed, with the reason as a tip: "It is already the first binding." or "It is already the last binding." [CHECK: box f8b]

- **Control calls take more values.** A new argument type, `value`, lets `box.value.set` and `boxes.set` take numbers, on/off values and objects. `outputs.held` also answers vJoy buttons held, by device. `window.read` on the Binding Flow Editor answers a `flowEditor` key with the chart's data. `profile.save` refuses a profile with unfinished boxes and names them (`without_unfinished` saves without them), and `program.exit` with `save: true` asks first (`without_unfinished` or `discard`). [CHECK: box s2beh, f8b, flowread; the save and exit calls apply at post-C 8]

- **Loop warning text.** A loop without a Wait box is explained in Health, the control call and the Why panel with the same two sentences. [CHECK: question 4 a, box f8b]

### 🔄 Changed

- **A mode band is no longer a thing.** There is no mode band, title strip or lane scroll. A binding's items sit on the map, and its mode shows on its control box. The Flow Editor's `chart` data now lists `modes` instead of `lanes`. [REPLACES every line that says "one lane for each mode"]

- **A box's place is a point on the map.** Control calls that take a place now take a map point, including negative ones. A gate's place is still measured from its control box. [CHECK: 13 S125 wording]

- **A Smart Toggle holds its own output.** When two controls feed one Smart Toggle, either control's release lets go of the output.

- **A Tempo reached twice by one press.** Every resetting press now holds until its own release, so the long press can't be left set. [CHECK: F57B, reasoned only, confirm at the build]

- **Tempo, Double Tap and Axis Delta send lights.** A later send made by a timer (a Tempo's pulse release or long press, a single tap, an Axis Delta pulse release) now lights as part of the tap's path.

### 🗑️ Removed

- **The mode bands** and the lane scroll of a tall band. See Changed.

- **"That point isn't on the chart."** Any point on the map is a place.

### 🐛 Fixes

- **A Library change reaches the right profile.** A change meant for one profile no longer lands on another profile that is being loaded at the same moment. [CHECK: box/libflake]

- **A found path stays in view.** The chart now scrolls left of the start when needed, and shows a found path again when a side panel opens.

- **Unknown boxes are marked with their kind.** A box whose kind the program doesn't know shows a note naming the kind.

- **Point names sit above the line,** so they no longer cross it.

- **A Change Mode box names a missing mode.** Its settings say which mode no longer exists, instead of showing nothing.

- **The Undo bar says why it is off** while a box's settings window is held open.

- **A free control box's new binding keeps its place** when boxes with several value lines come before it.

- **Parity and picture checks for the Save Diagnostics tour** no longer fail from a left-over 13 MB crash.log. (Test only; leave out of the user's list if you prefer.)
