# Trial build 9: what changed and what to check (DRAFT, written 2026-12-24 by CHECKLIST9, brought up to date by CHECK9B at 17:45 and to the final scope by CHECKLIST at about 19:45)

Trial 9 is trial 8b plus: the rest of the Stage 1 fix round, the editor's Stage 1 line (movable gates, lights, wheel zoom), the
world plane with no bands, the grid, snap and guides, Show Only a Mode, labelled frames, and Stage 2. The lead builds it only
when every piece is merged, compiled and tested (your word: "wait until its all done before we build it").

How to read it. "In trial 9?" says yes, or "pending: <piece>" where the piece was not merged into pf9/trial9 or pf9/int9 when
this was written (the lead re-checks each line against the built program before sending). "Result" is filled in after the
install: Works / Doesn't work / Not checked yet. A line marked "lead" is checked by the lead through the control API (the
program driven from outside); a line marked "lead (e2e)" is also covered by a new end-to-end test in the box's branch box/e2e
(test_flow_frames.py, test_flow_grid.py, test_flow_no_bands.py, test_flow_mode_filter.py), which the lead runs on the built
program, so the API part needs no work from you; what the line says about how it LOOKS or FEELS still needs your eyes. The rest need your eyes or your hands. "Hands" lines say what to click.

Where the pieces stood at 17:45: the final line pf9/t9 22d5692b0; part C pf9/t9c (merging the no-bands QML pf9/nbqml b135cea7a and the
labelled frames pf9/frames 918c1ba89); the central-box fixes pf9/t9d; the grid (box/grid a4a400880); the box's central opt-in and
its Pause/Resume-at-once fix (s2/central-optin b50d7af6d); the gate-move fix (box/ctl-gatemove 2a33f8177); the fix jobs 59/61/66
(box/f8b abed3671b); the end-to-end tests (box/e2e 536fa0735); still being written: Show Only a Mode in QML (pf9/modeqml) and the
Help topics (pf9/helpt9). A "pending" line below is not yet in the build and moves to trial 10 if it still is at build time.

## A. Stage 1 fixes (the trial 8b list's "Doesn't work" and "next build" lines, FIX-LIST 56-67)

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| A1 (8b 6, FL 56) | Help > Keyboard Shortcuts: every key reads on one line in the key column ("Ctrl+Z", "Delete", "F6" are not broken across lines). Hands: open the window and scan the column. | yes (pf9/keysfix, int9); FIX-LIST 6/56 again: box-redshortcut def51b6b7, "Ctrl+W" stays on one line | |
| A2 (8b 16, FL 58) | With the Setup panel and the Action Library unpinned (floating over the chart), a lit path is never hidden under them: the chart brings it clear of the open panels. Hands: unpin both, press a control, watch its lit path. | yes (pf9/fchart, int9) | |
| A3 (8b 17, FL 57, 57B) | A Tempo or a Double Tap shared by two controls never leaves a vJoy button held after overlapping presses; a press that reaches an on-press Tempo twice lets go of its long button at that control's next release. lead: the saved r17 scripts on a test copy, then the vJoy read. | yes (pf9/f57, f57b) | |
| A4 (8b 20, FL 64) | With a box's settings open, the page's Undo bar greyed: the tool tip reads "Close the box's settings to undo." too, not "Undo Insert ...". Hands: open a box's settings on a binding page, hover Undo. | yes (int9) | |
| A5 (8b 24, FL 59) | A control box's Move Earlier and Move Later at the ends: greyed, with the tip "It is already the first binding." / "It is already the last binding."; the connection rows read the same way (answer 18 a: they stay in the menu, greyed). Hands: right-click the first and the last control box. lead: connection.moveEarlier at the end answers not-run with the reason. | pending: merge of box/f8b (a0da759b7, done on the box; spec 16 S21) | |
| A6 (8b 25, FL 62) | A Tempo's connection lines no longer run through its "short" and "long" words. Hands: look at a Tempo box at 100%. | yes (int9, 3dc025d71) | |
| A7 (8b 26, FL 60) | A box of an unknown kind shows a "can't run" mark (its gate sits on its line as before). Hands: open the "unknown" test profile's chart. | yes (int9) | |
| A8 (8b 34, FL 63) | A Change Mode naming a missing mode: its settings say so in words instead of a blank "Switch to mode" box. Hands: open the saved flowtest Tempo's Change Mode, or one pointing at a deleted mode. | yes (int9, e5f6541b5) | |
| A9 (8b 35, FL 61) | Health's loop fix and the control API's health.list read the same two sentences; "vJoy 9 is not Found." keeps its capital F (answer 5 a: the glossary's wording; not a fault). lead: health.list text against the Why panel. | pending: merge of box/f8b (3b8f5ad0d; spec 13 S74, 01 S271) | |
| A10 (8b 50) | Double-clicking a Claim gate brings Module Setup up on its own: the main window stays behind. Hands: double-click a Claim gate. | yes (earlier fix) | |
| A11 (FL 66) | outputs.held lists the vJoy buttons the Run holds as well as keys and mouse. lead: hold a vJoy output, read outputs.held. | pending: merge of box/f8b (6ea580ff2; done on the box, spec 13 S77; the vJoy buttons come back as "vjoy": {device: [buttons]}) | |
| A12 (FL 67) | A right-click on the chart near a connection opens the connection's menu, never a stray empty Insert popup. Hands: right-click on a connection line. | yes (checked on trial 9's canvas; 3dc025d71) | |
| A13 (8b 6 rows 2-4, 10-13, 18, 19, 22, 23, 29-31, 37, 45) | The lines that worked in 8b still work (Works in the trial 8 list). lead: the same API checks again on trial 9 as a regression run. | yes | |
| A14 (FL 68) | A Library change meant for one profile lands on that profile even when another profile is being loaded at the same moment (before: it could land in memory on the wrong, just-loaded profile). Hands: none, it is a rare race; if you ever load a profile while a Library change is applying, the other profile is unchanged. lead: the fixed check inside the lock, by the unit test on the box's branch box/libflake (the race itself cannot be driven from outside). | pending: box/libflake | |
| A15 (Pause/Resume at once) | During a Run, choosing Pause or Resume (or switching mode) shows on the open chart AT ONCE: the Pause gates (and the Pause central box after a joined Claim) appear on Pause and go on Resume, with no control pressed first. Run while paused tells the window too. Hands: open a profile's chart, start the Run, Pause, then Resume, and watch the chart. lead (e2e): test_flow_central_gates.py's pause cases without the old press workaround (7/7 on the box). | pending: merge of s2/central-optin d530e523d + b50d7af6d | |

## B. The editor's Stage 1 line (movable gates, free control box, lights, one Significance rule, wheel, menu)

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| B1 (43) | Every item on the chart can be selected and moved, gates included, and its place is kept after closing and reopening; Tidy Everything and Align include gates. Hands: drag a Mode gate and a Claim gate, close the editor, reopen. | yes (pf9/gatesfix) | |
| B2 (43) | Nothing moves by itself: a new binding or an edit leaves every other box where it is; Tidy happens only when you choose Tidy Everything or Tidy Selection. Hands: add a box, watch the others. | yes | |
| B3 (47) | Dragging a control from the Setup list onto empty chart places a free control box there; it can be moved and is kept in the profile; it becomes a binding when its first connection is made. Hands: drag a control from Setup to empty space. lead: the API drop, then profile.save and reload. | yes | |
| B4 (53) | Dragging a row of the Action Library onto a control's box, or onto empty chart, inserts it (before: right-click the out point > Insert). Hands: drag "Map to Keyboard" onto a control box. | yes (pf9/libdrag) | |
| B5 (46) | Lit input and output boxes are solid bright green with dark text; each active control's path lights and fades on its own, 2 s after that control's last event; the status bar names the newest press or release. Hands: press two controls in turn. | yes (pf9/lightsa) | |
| B6 (51, 52) | Pressing any control (button, axis or hat) lights its Setup row, scrolls the list to it, and keeps it lit while it is held; the fade starts at release. Hands: press a button far down the list, then hold a hat. | yes | |
| B7 (55) | One Significance rule for an axis: it counts as pressed when it has moved more than a third of its travel from where it was last seen, stays lit while it moves and fades after it stops (same rule as Listen and Device Bindings). Hands: move an axis a little (nothing), then a lot. | yes (pf9/lightsa, 4982b43a9) | |
| B8 | View > Fade Highlights turns the fading off and on. Hands: toggle it, press a control. lead: the view option reads back. | yes | |
| B9 (48) | The plain wheel zooms at the pointer; Shift+wheel moves across; Ctrl+wheel moves up and down. Hands: wheel over the chart. | yes (pf9/canvasb) | |
| B10 (49) | A right-click in the empty space beside the chart opens the chart menu where it works, and never an empty menu. Hands: right-click right of the last box. | yes (pf9/canvasb) | |
| B11 | Text on the chart stays sharp at every zoom (kept from 8b item 1). Hands: zoom 50%, 100%, 200%. | yes | |
| B12 (box-sharpgate 61870d0ba) | The text on a central box (title, state, count, words) stays sharp at every zoom, like the other boxes (B11). Hands: zoom 50%, 100%, 200% on a central box. | pending: box/sharpgate | |

## C. The world plane (answers 2a, 3a, 6-9, 13-17) and no bands

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| C1 (54, S338) | The chart is one blank world plane, as in the Device Mapping Editor: middle-drag, or Space plus left-drag, pans with the hand pointer; the whole visible area takes clicks, menus and box selection; the canvas reaches a margin past the outermost item. Hands: pan, then click empty space far from any box. | yes (pf9/worldview, merged; pf9/t9world being fixed) | |
| C2 (6 b, 8 a) | There are no mode bands or lane titles; the map starts at the top left. A first layout puts bindings in straight rows going down from the top left; a new binding goes on the next free row below the lowest item, from the left edge. Hands: open a profile with 2-3 bindings, then connect a new control. | pending: no-bands change (contract NOBANDS-CONTRACT.md; QML in pf9/nbqml b135cea7a). lead (e2e): test_flow_no_bands.py (no band in the chart JSON, starts top left, a new binding on the next free row from the left edge; how the rows LOOK is for you) | |
| C3 (9 a) | When the profile has more than one mode, each control box shows a small tag with its mode's name; a one-mode profile shows no tag. Hands: open the editor on a profile with two modes, then one with one. lead (e2e): chart JSON carries the mode tag only when 2+ modes (test_flow_no_bands.py, with two modes and with one); how the tag LOOKS is for you. | pending: no-bands change | |
| C4 (2a, 3a) | Items brought in from a Device Pack or the Device Library keep their shape and land as one block on the first free rows below everything; Restore and a whole-profile import keep their own places. Hands: import a Device Pack into a profile that already has bindings. lead (e2e): the import lands as one block below everything, places read back (test_flow_no_bands.py). | pending: pf9/world2 + no-bands restatement | |
| C5 (3a) | Every place in the chart's data is a world point; moving an item stores the drawn point (a gate's is measured from its control box). lead: boxes.move then chart read-back. | yes (pf9/world2) | |
| C6 (S105 follow-up, "a") | Pressing a control whose paths lie far apart zooms out just enough to show every path, then stays; if they already fit, nothing zooms. Hands: spread two paths of one control apart, press it. | yes (9fcebd70d) | |
| C7 (13 a) | A box dropped on empty map belongs to the status bar's current mode and has no binding until it is connected. Hands: drop an Action Library row on empty space, read the status bar's mode. lead (e2e): the drop joins the status bar's mode (test_flow_no_bands.py). | pending: no-bands change | |
| C8 (14 a) | An inherited chip (the dashed chip reading "<controls> · inherited from <mode>", with the second line "they run <parent>'s paths": 43 a, the user: "approved as recommended") is one movable item with its mode tag, first among that mode's rows. Hands: open a child mode's chart. | pending: no-bands change | |
| C9 (15, 17 a) | Tidy Selection lays the selected items in rows from the selection's current top left; Tidy Everything leaves one empty row between modes. Hands: select three boxes, Tidy Selection; then Tidy Everything. lead (e2e): Tidy Everything leaves one empty row between modes (test_flow_no_bands.py). | pending: no-bands change | |
| C10 (S104 removed) | A binding is never cut off by a scrolling lane: the canvas grows to its items and scrolls as one plane. Hands: a profile with many bindings. | yes | |
| C11 (36) | A configuration from this same profile (the Swap's automatic backup, Make Active) puts its boxes back where they were, as a Restore does; a configuration from another profile still lands as one block below everything (C4); a Restore Import keeps places either way. Hands: move two boxes, Swap a configuration in and Make Active the automatic backup, open the chart. lead: the swap through the control API, places read back from window.read's flowEditor chart. | pending: world2 follow-up (answer 36 a, FINAL-A) | |
| C12 (51 a) | Show one control, add a binding to it, save: the hidden items keep the places they had; an item gets its first place when any view first lays it out, shown or not. The user: "lets match the current program". Hands: show one control, add a binding, save, show everything and compare. | pending: box/nobands-core (first places) | |
| C13 (WORLD-ABOVE-ORIGIN) | A box moved above or left of the origin (negative world point) is drawn there, can be clicked, and can be moved back. Hands: drag a box up and left past the top left corner, click it, drag it back. | pending: box/gaps aea679ede | |

## D. Grid, snap and guides (answers 20-22, 16)

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| D1 (20-22 a, 16 S59) | The View menu has Show Guides (Ctrl+;) and Clear Guides, and a Grid submenu holding Show Grid (Ctrl+') and Size (1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 200, 400; default 8, no key on the Size picks); Snap to Grid (Ctrl+Shift+' , also Ctrl+") and Snap to Entities (Ctrl+Shift+; , also Ctrl+:) are their own View rows, as in the Device Mapping Editor. Show Grid, Snap to Grid, Snap to Entities and Show Guides start on. Hands: open the View menu, try each key. lead (e2e): the defaults, the ids with their arguments, each row flipping and Size as a pick (test_flow_grid.py: the ten flowEditor grid, snap and guide ids, plus flowEditor.grid.snap {on, size}). | pending: box/grid a4a400880 | |
| D2 | Dragging a box snaps its top left to the grid, and green guide lines show against other boxes' edges and middles within 8 screen pixels; a move snaps only after 4 pixels (a click stays a click); holding Ctrl during the drag turns snapping and guide lines off (Help > Keyboard Shortcuts: "Skip snapping / Ctrl while dragging"). Hands: drag a box slowly, then again with Ctrl. lead (e2e): a dragged box ends on the nearest grid line (test_flow_grid.py); the guide lines and the Ctrl feel are yours. | pending: box/grid | |
| D3 | New items land on the grid: a dropped Action Library row and a dropped Setup control put their top left on it when Snap to Grid is on, and so does a new binding on the next free row and an import's block (16 S340). Hands: drop one near a grid line. lead (e2e): the drop and the new row's place (test_flow_no_bands.py: a new binding rounds up to the grid, not to the nearest line). | pending: box/grid + no-bands change | |
| D4 (21, 16) | The grid settings (Show Grid, Size, both snaps, Show Guides) are program-wide, like Follow Presses and Fade Highlights, and change nothing in the profile: set them, close the editor, open another device's editor, they stay. Hands: change the size, reopen. lead (e2e): program-wide and the profile left unchanged (test_flow_grid.py). | pending: box/grid | |
| D5 (20, 22 a) | Ruler guides: drag a guide out of the top ruler (a horizontal guide) or the left ruler (a vertical one), move it by dragging, drop it back on its ruler to delete it; boxes snap to a guide before anything else. Show Guides (Ctrl+;) hides and shows them; Clear Guides removes all in one Undo step. Undo reads "Add Guide", "Move Guide", "Delete Guide" and "Clear Guides". Hands: pull a guide, move a box near it, Ctrl+Z each step. lead (e2e): add, move and delete guide as named Undo steps; Show Guides off; Clear Guides as one step (test_flow_grid.py); dragging out of a real ruler is yours. | pending: box/grid | |
| D6 (16) | Guides are saved with the profile's layout like box places; moving one is an Undo step, works while the Run is going, and writes no History line. Hands: add a guide, save, reopen; open Tools > History. lead: layout read-back; History list unchanged. | pending: box/grid | |
| D7 (ORIGINFIX, box/originfix 99bf86099) | The rulers and guides work above and left of the origin: a guide can be pulled to a negative world point, is drawn there and moves; the rulers' numbers read negative there. Hands: pan up and left past the origin, pull a guide out of each ruler. | pending: box/originfix | |

## E. Show Only a Mode (answers 24 a, 25-30, 32)

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| E1 (24 a, 32) | View > Show Only a Mode is a submenu whose first row is "All Modes" (answer 32; not "Show All Modes" or "Show Everything") followed by one row per mode: the other modes' items stay visible but faint and cannot be clicked, area-selected, Select All'd or Ctrl+clicked; the chosen mode's items stay normal. Hands: pick a mode on a 2+ mode profile, try to click a faint box. lead (e2e): the dim set, All Modes clearing it (test_flow_mode_filter.py). | pending: Show Only a Mode (QML pf9/modeqml, being written) | |
| E2 (28 a) | A labelled frame is never dimmed, and dragging a frame carries only the normal (not dimmed) boxes inside it. Hands: draw a frame over two modes' boxes, pick a mode, drag the frame. lead (e2e): the carried boxes (test_flow_mode_filter.py). | pending: Show Only a Mode + frames. AS BUILT: a frame drag carries every box inside it, dimmed or not; 28 a's "normal boxes only" is on to-do 270, so the e2e test of 28 a stays red until then | |
| E3 (25 a, 26 a, 27 a) | The choice is kept program-wide like Follow Presses (a mode the profile lacks means All Modes; picking a mode that does not exist through the API answers not found and changes nothing) and writes nothing into the profile or History; the control API still acts on a dimmed box; Tidy Everything tidies dimmed items too. As built, the choice also clears (back to All Modes) when the chosen mode is deleted or renamed. lead (e2e): all of this (test_flow_mode_filter.py). | pending: Show Only a Mode | |
| E4 (44 b) | The user's own look ("ill check the zoom issue in the program ... when its all finished and built"): in a small Binding Flow Editor window, press a control whose paths are wide. The view zooms out just enough to fit them (16 S105) and stays; below 60% every box, gate and central box draws as a chip with its title only (S102), so a central box's state, count and words are hidden until you zoom in. Question 44 kept this as is for now (to-do 269 holds the 60% floor). Trial 8b does not have this zoom-out (built from e4b1c5eb3, before 9fcebd70d). | user | |

## F. Labelled frames (picture claude/audits/2026-12-24-no-bands-pictures/mock-2-labelled-frame.png; answers 10-12, 13)

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| F1 | Insert > Frame lets you draw a labelled frame on the map, looking as in the approved picture; nothing is forced into a frame; a label already taken is numbered. Hands: Insert > Frame, drag a rectangle. lead (e2e): the frame is drawn, labelled and numbered (test_flow_frames.py); its LOOK against the picture is yours. | pending: pf9/frames | |
| F2 | A selected frame shows resize handles; dragging a handle resizes it. Hands: click a frame, drag a corner. | pending: pf9/frames | |
| F3 (12 a) | Dragging a frame carries every box fully inside it at drag start; Ctrl+drag moves the frame alone. Hands: drag, then Ctrl+drag. lead (e2e): exactly the boxes fully inside move, as one Undo step; Ctrl+drag moves the frame only (test_flow_frames.py). | pending: pf9/frames | |
| F4 | Double-clicking the label renames it (Enter saves, Esc cancels). Hands: double-click the label. lead (e2e): the rename shows, a blank label is refused, Delete takes the frame and keeps every box (test_flow_frames.py). | pending: pf9/frames | |
| F5 | Frames are kept with the profile's layout, Undo takes back a draw, move, resize or rename, and History does not list them. Hands: draw, save, reopen, Ctrl+Z. lead (e2e): a saved frame comes back on load; no History entry and no profile difference (test_flow_frames.py). | pending: pf9/frames | |
| F6 (31 a) | Insert > Frame works while the Run is going (draw a frame with the profile running); frames count as layout, like box places. Hands: start the Run, Insert > Frame, drag. lead (e2e): test_flow_frames.py, insert while running. | pending: pf9/frames | |
| F7 (ORIGINFIX, box/originfix 99bf86099) | A labelled frame can be drawn, moved and resized above and left of the origin, and still carries its boxes. Hands: draw a frame past the top left corner, drag it. | pending: box/originfix | |

## G. Stage 2 (all 56 questions answered as recommended; plan review/spec-s2-0829/2026-12-24-binding-flow-stage2-questions-answered.md on the box share)

Only the editing, Action Library, Save/Import/Export and insert parts are in trial 9. Preview and the logic checker's hints
(questions 38-56) are Stage 3 and are NOT in this build: do not look for them.

| # | What you should see | In trial 9? | Result |
|---|---|---|---|
| G1 (44, "make a central box only when I choose it") | No central box appears on its own: gates stay one per path, selectable and movable. Right-click a Mode or Claim gate > Make a Central Box joins that lane's paths through that gate into one dashed central box with numbered points; right-click it > Split into Gates puts them back; the choice is saved with the layout. Hands: do both on a profile with two bindings on the same mode. lead: central.make / central.split through the API, layout read-back. | pending: box s2/central-optin | | (lead: the ids are flowEditor.gate.joinCentral "Make a Central Box" and flowEditor.central.split "Split into Gates")
| G2 | While the Run is paused, a joined Claim central box gets a Pause central box right after it for the same paths; paths outside a central box keep their own Pause gate. Hands: Pause the Run on a profile with a central Claim box. lead: Run pause through the API, chart read. | pending: box s2/central-optin | |
| G3 | A central box has a world place of its own and is drawn at the same spot however you view the chart (everything, or one control). Hands: move it, switch the view. | yes (central-optin is in the base); the gate-move fix (box/ctl-gatemove 2a33f8177: box.move of a joined gate is refused with its reason) is pending: merge | |
| G4 | Edit on the chart: a box's value lines (a Tempo's time, a key, a vJoy button) are edited in place by double-click or F2; Enter keeps, Esc cancels; "Edit Settings of N Boxes..." edits several selected boxes at once; boxes read the program's words ("one memory · 0.50 s", "any of 2 tests"). Hands: double-click the Tempo's 500 ms on the flowtest profile. lead: box.value.set with numbers, on/off and objects (answer 23). | yes (s2/batch EDIT-VALUES, EDIT-RULES, EDIT-SHARED) | |
| G5 | A box shared by two bindings says "Shared with ..." in its settings and a shared edit changes both. Hands: open a shared box's settings. lead: the shared edit through the API. | yes (s2/batch) | |
| G6 (8-10, 13) | Tools > Mapping > Action Library opens the Action Library window with four folding groups (Plain actions, Built-in flows, Mine, Imported), Find, Show, Level, Fits, Import Flow...; Plain actions start closed. Hands: open it from the menu. | yes (s2/batch LIBWIN) | |
| G7 | Nine built-in flows are listed and read-only: Toggle on press, Short / long press, Double tap for a second button, Hold to repeat a key, Mode shift, Cycle through modes, Axis curve (gentle center), Throttle detents, Two-stage trigger. Their details show facts line, What it does, Where to use it, How it flows, Settings you'll want to change. Hands: click each. lead: all nine read and insert on a test copy. | yes (s2/batch STARTER) | |
| G8 | The Action Library window: a built-in flow's menu offers Duplicate to Mine and Export Flow...; a flow in Mine or Imported offers six rows (Duplicate to Mine, Rename..., Edit Description..., Export Flow..., Show in Folder, Delete...); rows that cannot apply are left out, not greyed. Use in Flow Editor is on the docked Action Library panel's menu, not the window's (47 and 49 b: the user, "lets match the current program": the window has no Use in Flow Editor, neither as a button nor in its menu). Asking for a built-in's file or editing it is refused: "Built-in items are read-only." / "A built-in flow is part of the program, so it has no file." | yes | |
| G9 (6, 7) | Rename to a name Mine already holds refuses with "A flow called <name> is already in Mine." Hands: rename a copy to an existing name. | yes (s2/batch) | |
| G10 (14-19) | File > Save as Flow... (or the box's right-click) saves the selected boxes as a flow: asks for a name (starts with the first selected box's name), says what is left out, and on a clash asks Replace, Keep Both or Cancel (Cancel returns to the box with your text). Hands: select two boxes, Save as Flow. | yes (s2/batch) | |
| G11 (1, 2, 3, 18) | Export Flow... writes a .gflow file (XML, named from the item); Import Flow... and dropping a .gflow from File Explorer read one, taking "(2)" on a name clash and giving the reason sentence for a bad file ("... can't be imported: it was made by a newer version of the program."). Hands: export a flow to the desktop, delete the Mine copy, import it back; drop a text file. lead: export and import round trip on a test copy. | yes (s2/batch C-UI) | |
| G12 (20-31) | Inserting a flow (Use in Flow Editor on the docked panel's menu, or a drag onto a control's box): its boxes land at the control, connected in order; one Undo takes back the whole insert including modes it made; "Before you insert" lists what is missing (a vJoy output already in use, a mode, an OSC target) and missing things show red on the chart. Hands: insert "Mode shift" into a profile that lacks its modes, then Ctrl+Z. lead: the insert plan and Undo through the API. | yes (s2/batch D-DRAG, insert) | |
| G13 (22, 23, D-DRAG) | An Action Library row can be dragged onto a binding page's row, and a Setup control onto a box's way in; several selected boxes can be dragged as one. Hands: drag a library row onto a row of the Device Bindings page. | yes (s2/batch D-DRAG) | |
| G14 | The Action Library's docked panel shows the same groups, an (i) button on each row, the foot line "Drag a row onto the chart or onto a control's box.", and Open Library. Hands: dock the panel in the editor. | yes (s2/batch) | |
| G15 | Help has an "Action Library" chapter and the Binding Flow Editor topics read with the new words. Hands: Help > Action Library. | yes (qml/help/action_library.js) | |
| G16 (37 a) | A central box is selectable like any box: a click selects it, area select and Align include it, and Delete splits it back into gates (the same as Split into Gates). Hands: click a central box, press Delete; select it with others and Align. lead: central.split and Delete through the API, layout read-back. | pending: pf9/central-select (the PC's CSEL; 37 a, the user: "approved as recommended"); 16 S72 changed | |
| G17 (33 a) | The control API's profile.save refuses to save a profile with unfinished boxes and names them; with without_unfinished it saves without them. program.exit {save:true} asks first, and takes without_unfinished or discard. Nothing a person clicks changes. lead: both calls on a test copy with an unfinished box (13 S20, S61). | pending: box applies 13 S20/S61 (post-C 8) | |
| G18 (35 a) | window.read on the Binding Flow Editor answers a top-level flowEditor key with the chart's data (read-only), which the end-to-end tests read. Nothing to see in the window. lead: window.read of the editor (13 S42, D-13-FLOW-READ). | pending: box/flowread | |
| G19 (45 a) | A press on a box's value that turns into a drag only moves the box; the value's editor opens only on a click (press and release without moving past the drag threshold); F2, Tab and Esc are unchanged. The user: "approved as recommended". Hands: drag a box by its value line, then click the value. | pending: box/valuedrag | |

## H. What the lead checks without you ("lead")

Regression run of the control API on trial 9 (A3, A5, A9, A11, A13, A14), world and place read-backs (C3-C5, C11), the new end-to-end
tests from box/e2e on the built program ("lead (e2e)": no bands C2, C3, C4, C7, C9; grid D1-D5; Show Only a Mode E1-E3; frames
F1, F3-F6), grid ids (D1, D4, D6), central-box ids (G1, G2, G16), the control API's refusals and the chart read (G17, G18), the
Pause/Resume-at-once check (A15), edit and insert round trips (G4, G5, G7-G12), and the post-build program checks (open every
window, picture compare, unit and parity suites). Failures come back to you as a short list, each with the picture. The e2e tests
were written but not yet built when this was written ("NOT YET BUILT"); a red one is first checked as a test fault.

## I. Not in trial 9 (so don't look for it)

Preview and the hints (Stage 3). Any "pending" line above that is still pending at build time moves to trial 10 and is marked so
before this list reaches you.


Accuracy pass by the box (2026-12-24, review/trial9-check-list-review.md): 18 OK, 6 WRONG fixed above (G1-G3 status and ids, G7 name, G8 menu rows, D1 menu shape and sizes, C8 chip words, the plan path); 14 lines wait for their branch (f8b 59/61: A5, A9; grid D2-D6; no bands C2, C3, C4 part, C7, C9; Show Only a Mode E1-E3).

Updated by CHECK9B (17:45): the user's answers 31-37, the Pause/Resume-at-once fix, FIX-LIST 68, 59/61/66 (box f8b), the grid's real menu and keys (findings/box-grid.md) and the e2e coverage were added; "pending" marks follow the branch list at the top.


## J. Which test covers each line, and the order for one pass

Test names are file::test. E1 = box/e2e (test_flow_frames.py, test_flow_grid.py, test_flow_mode_filter.py, test_flow_no_bands.py); E2 = box/e2e2 (test_flow_central_select.py, test_library_swap_backup_places.py); E3 = box/e2e3 (test_trial9_stage1_fixes.py = S1, test_trial9_editor_line.py = ED, test_trial9_stage2_lines.py = S2, test_flow_words_round2.py = W2); E4c = test_trial9_matched.py; E4w = test_flow_world_places.py; E4a3 = test_trial9_shared_tempo.py. "eyes" = only you can check it (how it looks or feels, a mouse gesture). A line with a test still needs your eyes for what it looks like.

| Line | Covered by | 
|---|---|
| A1 | eyes (QML test tst_shortcut_list_bar) |
| A2 | eyes |
| A3 | E4a3::test_overlapping_presses_of_a_shared_tempo_leave_nothing_held, ::test_a_long_press_then_the_other_control_leaves_nothing_held, ::test_a_press_reaching_an_on_press_tempo_twice_lets_go_at_the_release, ::test_overlapping_presses_of_a_shared_combined_double_tap_leave_nothing_held, ::test_overlapping_presses_of_a_shared_exclusive_double_tap_leave_nothing_held |
| A4 | S1::test_a4_undo_waits_with_the_close_the_settings_words_while_a_boxs_settings_are_open (the page's tool tip: eyes) |
| A5 | S1::test_a5_a_control_box_at_the_end_of_its_controls_bindings_refuses_with_the_reason, ::test_a5_a_connection_at_the_end_of_its_point_refuses_with_the_connection_words |
| A6 | eyes |
| A7 | S1::test_a7_a_box_of_an_unknown_kind_carries_the_error_mark_in_the_programs_words |
| A8 | S1::test_a8_a_change_mode_naming_a_missing_mode_says_so_in_words |
| A9 | S1::test_a9_health_lists_the_loop_with_the_why_panels_two_sentences, ::test_a9_a_vjoy_that_is_not_there_keeps_the_capital_f_of_the_glossary |
| A10 | test_flow_central_gates.py::test_double_click_gesture_opens_the_sticks_module_setup (the double-click itself: eyes) |
| A11 | S1::test_a11_outputs_held_lists_the_vjoy_buttons_the_run_holds |
| A12 | eyes |
| A13 | the existing behaviour suite (test_binding_flow.py and the rest) |
| A14 | unit test on box/libflake (lead only) |
| A15 | S1::test_pause_and_resume_show_on_the_open_chart_without_a_press, ::test_a_mode_switch_shows_on_the_open_chart_without_a_press |
| B1 | ED::test_b1_a_gate_moves_like_any_item_and_keeps_its_place_after_reopening, ::test_b1_tidy_everything_brings_a_moved_gate_home_and_align_takes_gates_in |
| B2 | ED::test_b2_a_new_binding_or_an_edit_leaves_every_other_item_where_it_is |
| B3 | ED::test_b3_a_control_dropped_on_empty_chart_is_a_free_box_that_is_kept_and_then_bound |
| B4 | ED::test_b4_a_library_row_dropped_on_a_control_box_is_inserted_and_connected, ::test_b4_a_library_row_dropped_on_empty_chart_lands_there_unconnected |
| B5 | ED::test_b5_the_status_bar_names_the_newest_press_and_release (the green and the fade: eyes) |
| B6, B7, B9, B10, B11, B12 | eyes |
| B8 | ED::test_b8_fade_highlights_is_an_on_off_row_that_reads_back |
| C1 | eyes |
| C2 | E1 test_flow_no_bands.py::test_the_chart_has_no_band_and_starts_at_the_top_left, ::test_a_new_binding_goes_on_the_next_free_row_at_the_left_edge |
| C3 | E1 test_flow_no_bands.py::test_every_control_box_has_its_modes_tag_with_two_modes, ::test_there_is_no_mode_tag_with_one_mode |
| C4 | E1 test_flow_no_bands.py::test_items_from_another_profile_land_as_one_block_below_everything |
| C5 | ED::test_c5_a_move_stores_the_drawn_point_of_a_box_and_of_a_control_box |
| C6 | ED::test_c6_a_press_whose_paths_lie_far_apart_zooms_out_and_stays |
| C7 | E1 test_flow_no_bands.py::test_a_drop_on_empty_map_joins_the_status_bars_mode |
| C8 | ED::test_c8_the_inherited_chip_reads_inherited_from_and_moves_as_one_item; W2::test_the_inherited_chip_says_they_run_the_parents_paths (43 a) |
| C9 | E1 test_flow_no_bands.py::test_tidy_leaves_one_empty_row_between_modes |
| C10 | ED::test_c10_the_canvas_reaches_every_item_however_many_bindings |
| C11 | E2 test_library_swap_backup_places.py::test_make_active_of_the_swap_backup_puts_the_boxes_back_at_their_places |
| C12 | E4w::test_a_binding_added_in_a_one_control_view_moves_none_of_the_hidden_items |
| C13 | E4w::test_a_box_moved_above_and_left_of_the_origin_is_drawn_and_can_be_hit |
| D1 | E1 test_flow_grid.py::test_the_defaults_are_all_on_with_size_8, ::test_the_grid_ids_are_declared_with_their_arguments, ::test_each_row_sets_and_flips_and_size_is_a_pick; W2::test_the_grid_actions_have_the_approved_names |
| D2 | E1 test_flow_grid.py::test_a_dragged_box_ends_on_the_nearest_grid_line (guide lines, Ctrl: eyes) |
| D3 | E1 test_flow_no_bands.py::test_a_new_binding_rounds_up_to_the_grid_not_to_the_nearest_line |
| D4 | E1 test_flow_grid.py::test_the_settings_are_program_wide_and_leave_the_profile_unchanged |
| D5 | E1 test_flow_grid.py::test_add_move_and_delete_guide_are_named_undo_steps, ::test_show_guides_hides_and_clear_guides_is_one_undo_step (dragging out of a ruler: eyes) |
| D6 | E1 test_flow_grid.py::test_add_move_and_delete_guide_are_named_undo_steps; ED::test_d6_a_guide_moves_while_the_run_is_going_and_writes_no_history_line |
| D7, F7 | eyes (no e2e test yet; box/originfix 99bf86099) |
| E1 | E1 test_flow_mode_filter.py::test_show_only_a_mode_dims_the_other_modes, ::test_all_modes_clears_the_dim; W2::test_one_mode_greys_show_only_a_mode, ::test_status_bar_adds_the_mode_only_clause |
| E2 | E1 test_flow_mode_filter.py::test_a_frame_drag_carries_only_the_normal_boxes (28 a; red against the build until to-do 270) |
| E3 | E1 test_flow_mode_filter.py::test_the_choice_is_kept_program_wide, ::test_the_api_can_still_act_on_a_dimmed_box, ::test_tidy_everything_includes_dimmed_items, ::test_the_choice_writes_nothing, ::test_a_mode_the_profile_lacks_is_not_found_and_changes_nothing (clearing on delete or rename: no test yet) |
| E4 | eyes |
| F1 | E1 test_flow_frames.py::test_a_frame_is_drawn_labelled_and_numbered_when_the_label_is_taken |
| F2, F3 | E1 test_flow_frames.py::test_a_carried_drag_moves_exactly_the_boxes_fully_inside_as_one_undo_step, ::test_move_alone_is_ctrl_drag_and_moves_the_frame_and_nothing_else |
| F4 | E1 test_flow_frames.py::test_rename_shows_the_new_label_and_a_blank_one_is_refused, ::test_delete_takes_the_frame_and_keeps_every_box |
| F5 | E1 test_flow_frames.py::test_a_saved_frame_comes_back_when_the_profile_is_loaded, ::test_a_frame_makes_no_history_entry_and_no_difference |
| F6 | E1 test_flow_frames.py::test_insert_frame_works_while_the_profile_runs |
| G1 | test_flow_central_gates.py::test_split_into_gates_and_make_a_central_box_again |
| G2 | test_flow_central_gates.py::test_pause_draws_one_pause_gate_after_the_claim_gate |
| G3 | S2::test_g3_a_central_box_keeps_its_own_world_place_in_every_view, ::test_a_gate_joined_into_a_central_box_cannot_be_moved |
| G4 | test_flow_edit_in_place.py (11 tests, e.g. ::test_a_set_is_one_undo_step_and_redo_puts_it_back, ::test_f2_tab_and_escape_drive_the_editor, ::test_edit_settings_of_three_boxes_is_one_undo_step) |
| G5 | S2::test_g5_a_box_shared_by_two_bindings_says_shared_with_in_its_settings |
| G6 | test_action_library.py::test_find_show_level_and_fits_narrow_the_list; test_library_panel.py::test_the_panel_has_four_groups_and_the_new_rows |
| G7 | S2::test_g7_the_nine_built_in_flows_are_listed_read_only_with_four_sections, ::test_g7_each_built_in_flow_inserts_and_one_undo_takes_it_back |
| G8 | S2::test_g8_a_built_in_cannot_be_renamed_described_deleted_or_shown_in_a_folder; E4c::test_the_action_library_window_offers_no_use_in_flow_editor (the menu rows' look: eyes) |
| G9 | test_library_panel.py::test_rename_changes_a_mine_flow_and_refuses_a_name_in_use |
| G10 | test_binding_flow_make_flows.py::test_save_as_flow_puts_the_selected_boxes_in_mine_and_changes_nothing, ::test_a_taken_name_asks_and_keep_both_and_replace_answer_it |
| G11 | test_binding_flow_make_flows.py::test_export_then_import_brings_the_flow_into_imported, ::test_a_damaged_file_and_a_zip_are_named_and_nothing_is_added (the drop from File Explorer: eyes) |
| G12 | S2::test_g12_an_output_in_use_asks_before_inserting_and_cancel_adds_nothing; E4c::test_a_flow_sending_to_a_vjoy_control_the_profile_already_sends_to_asks, ::test_a_flow_sending_to_other_controls_of_the_same_vjoy_does_not_ask (the red marks: eyes) |
| G13 | test_binding_flow.py::test_insert_from_a_row_adds_one_box_without_the_editor (the drag: eyes) |
| G14 | test_library_panel.py::test_the_panel_has_four_groups_and_the_new_rows, ::test_open_library_and_the_i_button_open_the_window_on_a_row |
| G15 | eyes |
| G16 | E2 test_flow_central_select.py (8 tests: ::test_a_click_selects_the_central_box, ::test_area_select_takes_the_central_box, ::test_select_all_holds_both_central_boxes, ::test_align_lines_the_central_box_up_with_a_box, ::test_a_move_of_the_central_box_carries_the_selection, ::test_delete_splits_the_central_box_as_split_into_gates_does, ::test_delete_with_a_box_splits_and_deletes_in_one_undo_step, ::test_undo_brings_the_central_box_back_and_redo_splits_again) |
| G17 | S2::test_g17_profile_save_refuses_unfinished_boxes_and_names_them, ::test_g17_program_exit_with_save_asks_first_and_the_program_stays (lead only) |
| G18 | every e2e file reads the chart through it (lead only) |
| G19 | eyes (a mouse gesture; QML test on box/valuedrag) |

### The order for one pass (estimates, kept conservative: plan on about 3 hours in all)

Open the program once and go down this list; each group names the lines to check in it. Lines the lead checks alone (A3, A9, A11, A13, A14, C5, G17, G18) are not in it.

| # | Where | Lines | Rough time (estimate) |
|---|---|---|---|
| 1 | Help > Keyboard Shortcuts | A1 | 3 min |
| 2 | Main window, Device Bindings page | A4, G13 (the row drop) | 7 min |
| 3 | Tools > Mapping > Action Library window, then Help > Action Library | G6, G7, G8, G9, G11, G15 | 18 min |
| 4 | Binding Flow Editor, View menu, on a profile with 2+ modes | D1, B8, E1, E3, B9, B10, B11, A12 | 15 min |
| 5 | The chart as laid out (open, pan, import, swap, one-control view) | C1, C2, C3, C4, C8, C10, C11, C12, C13 | 25 min |
| 6 | Moving things: gates, drops, grid, rulers and guides (Tools > History after) | B1, B2, B3, B4, C7, C9, D2, D3, D4, D5, D6, D7 | 30 min |
| 7 | Boxes and their values (flowtest profile) | A5, A6, A7, A8, G4, G5, G19, G10, G12, G14 | 25 min |
| 8 | Frames and Show Only a Mode | F1, F2, F3, F4, F5, F6, F7, E2 | 15 min |
| 9 | Central boxes | G1, G3, G16, B12 | 15 min |
| 10 | Start the Run (lit paths, Pause and Resume, zoom, the Claim gate) | A2, A10, A15, G2, B5, B6, B7, C6, E4 | 25 min |
| | Total | | about 180 min (the groups add to about 178 min) |
