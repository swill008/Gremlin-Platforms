# Proposal D: the Mode and Claim gates drawn once for a lane

The user asked (2026-12-24): "does the current design allow me to have all of the controls on the left side, draw individual lines to one mode box, then have individual lines going to the outputs? since they are all using the same mode? Im fine with the current build, Im asking if I can do both."

The lead's answer: the Mode and Claim gates are drawn by the editor on every path. They are read-only, never saved and take no connections (16 S70-S72). A real shared box would send every press out along all of its lines, so it couldn't keep Button 1's line apart from Button 2's. But because the gates are only drawn, the editor could draw them once for a lane instead.

The user then asked (round 2): "can we have the mode box automatically change to become a shared mode box? multiple lines come to it, and then come out of it, that way its not misleading? its a diffrent design box."

All four pictures are drawn with Python PIL on the real snapshot `today-1-editor.png` by `draw_proposal_d.py`. The script runs only the helper part of `draw_proposal_c_4_to_8.py`, so no C picture is redrawn. The control boxes, output boxes, lanes, panels and menu bar are the snapshot's own pixels, and the six Default rows stay where they are. Only the gates and the lines between them are painted over, using the lane's own background (#111113). Colours are sampled from the snapshot: gate fill #09090B, the gates' 1 px dashed outline #52525B (4 px on, 3 px off), lines #A4A4A8 (2 px), connection points #A1A1AA. Gate text is Segoe UI Bold 13 #F4F4F5, and the state after it is Segoe UI 11 #D4D4D8, both measured on the snapshot's gates. As in `draw_proposals.py`, the Change Mode box's line reads "Combat" (today-1 was taken before it was set). Each picture has the grey "Proposal D" tag in the bottom-right corner of the chart, as in the C pictures.

## D-1 and D-2: a View choice, gates once per lane

- `proposal-D-1-gates-once-per-lane.png`: the six per-row Mode gates and Claim gates are gone. One tall Mode bar (28 px wide, with the gates' dashed outline and fill) stands where the Mode gates were (centre x 590), across all six rows. Above it is the label "Mode: Default · active". One tall Claim bar stands where the Claim gates were (centre x 790), labelled "Claim · claimed: T.16000M". Each row's line runs straight from its control's out point to its own output's in point, at its own height. A small connection point marks where the line crosses each bar. Button 1's line still goes only to Button 1's Send OSC. The caption, in the program's note style, says "View › Gates: once per lane. Each row's line passes through; the bars are drawn, not boxes."
- `proposal-D-2-gates-per-path.png`: the same chart with the View menu open, drawn in the program's menu style (`theme/Gremlin/Menus`). The surface is menuBg #27272A with a 1 px #52525B border and radius 6. The padding is 4 px, the rows are 24 px with 13 px text, shortcuts are 12 px #A1A1AA, the accent tick sits in an 18 px column at the right, and rows under the pointer are lit in menuHover #2F4B6B with the 3 px accent bar. The View title is lit with the accent bar along its bottom (`ThemedMenuBarItem.qml`). View's rows are the ones in 16 S59 (Zoom In Ctrl+=, Zoom Out Ctrl+-, Reset View Ctrl+0, Show Everything, Show Only the Picked Control, Follow Presses, Setup F6, Action Library F7, Reset Panels). The new row **Gates ›** comes after Follow Presses, and its submenu has **On every path** (today's look) and **Once per lane** (ticked, under the pointer). The caption adds that On every path is today's look.

**What D-1 gains.** There is less on the chart: two bars in place of twelve gate boxes. The fact that all six rows share one mode and one claim can be seen at a glance.

**What D-1 costs, and the open design points for the user.**
1. A binding with an extra box between its control and its gates. A bar can't stand at one x for every row. Either the bar stands where the row that needs it furthest right puts it, and the other rows' lines run longer, or that row keeps its own gates. (16 S70 puts the gates straight after the control on every path today, so the rule is needed only if a box can ever come before them.)
2. Rows from two devices in one lane. One Mode bar still serves every row, because they share one mode. The Claim bar can't name two devices, so there would be one Claim bar per device, each spanning its device's rows (rows grouped by device), or the rows would be sorted by device. D-4 shows the same question for the shared boxes.
3. A path that ends only at an Xbox pad has no Claim gate (16 S71). Its line could pass the Claim bar with no point, or the bar could break at that row.
4. Rows whose gates say different things. A "not claimed" row among claimed ones (16 S71), and Default rows while Combat is current (16 S73: an inherited path reads "active (inherited by Combat)", and a path Combat has its own binding for reads "not active"). One label can't say both, so the bar would split by state, or the row's crossing point would carry its own state.
5. Live lighting and stop reasons. A press lights its path's gates in green (16 S107), and a binding that didn't run shows its reason on its Mode or Claim gate ("not run: another mode", 16 S109). On a bar, only that row's crossing point and its stretch of line could light up or carry the reason.
6. Where the choice is kept. As a view choice it would be remembered with the window, like the panels (16 S55), and never saved in the profile.

## D-3 and D-4: the shared Mode and Claim boxes, automatic

These pictures replace the View choice. Nothing has to be set: when two or more rows in a lane share a mode, the editor draws one shared Mode box for them, and the rows of one device draw one shared Claim box. The boxes are only drawn. They are not saved, they are read-only and they take no connections of their own, as 16 S72 says of the gates today.

- `proposal-D-3-shared-mode-box.png`: one tall Mode box stands where the Mode gates were (x 510-670), and one tall Claim box stands where the Claim gates were (x 710-870). Each spans the six rows. They have the gates' dashed outline, fill and corner radius, so they are a kind of their own and can't be mistaken for an action box (action boxes are fully rounded with a solid outline). The header reads "Mode: Default · active" or "Claim · claimed: T.16000M", with "shared by 6" under it and a thin line below. Inside, each row has its own band: the row's line comes in at a port on the left edge and leaves from a port on the right edge at the same height. The band is numbered at both ends (1 … 1, 2 … 2 and so on), so each control's line visibly keeps to its own output, with no crossing and no fan-out. The pointer is on Button 3's band in the Mode box. Button 3's whole path lights up: the control's out point, the line, both bands, their ports and Send OSC 3's in point. The tooltip, in the program's tooltip look, says "Button 3's path: only Button 3's output". Send OSC 1 is shown unselected here, so the only blue on the chart is the hover.
- `proposal-D-4-shared-box-split.png`: the same lane, but Button 6's row belongs to another device and its control box reads "Test Stick · Button 6". The Mode box still spans all six rows ("shared by 6"), because they share one mode. The Claim box splits by device: one shared Claim box for rows 1-5 ("Claim · claimed: T.16000M", "shared by 5"), and for row 6 the snapshot's own Claim gate with its second line changed to "claimed: Test Stick". The status bar counts "2 devices", and the items after it move right as the program's would.

**Details decided for the pictures (to check with the user).**
- A claim that only one row uses keeps today's single Claim gate (D-4 row 6), because the rule is "two or more rows". The other way would be a one-row box with "shared by 1", which keeps every row's look the same.
- Hover lights the path in the selection blue (#3E65FF), not green, because green is for live presses (16 S68, S107).
- The bands are numbered by row from the top (1-6). In D-4 the five-row Claim box numbers its rows 1-5 to match.

**Open design points for the user.**
1. Rows in different modes never share a box. Each lane is one mode (16 S69), so a shared Mode box never spans two lanes. A box reached from two modes' bindings (S69's "shared" mark) still gets a Mode box in each lane.
2. A mode that is not active, or is inherited. While Combat is current, Default's rows can differ (16 S73): an inherited row reads "active (inherited by Combat)" and a row Combat has its own binding for reads "not active". The shared box could split by state, as the Claim box splits by device in D-4, or each band could carry its row's state and the header would say "mixed".
3. The Pause gate while paused (16 S75: drawn on each path after Claim). It could become a third shared box of the same kind, again split where rows differ (a path to a box that keeps running while paused does run).
4. What a double-click on a shared Claim box opens. 16 S72 says Module Setup for that device. Because D-4 splits the Claim box by device, each box still names one device, so this stays clear.
5. Live lighting and stop reasons (16 S107, S109). They would go on the row's band, which lights green or carries "not run: …". The other bands stay grey.

## D-5 and D-6: one central box per shared gate, nothing inside it

The user asked (round 3, 09:30): "i was thinking all paths would go to one central box and they would be a single box and no line passing though it. can you draw that?" Both pictures are drawn with `mockkit.py` by `draw_proposal_d_central.py`. They show today-1's six T.16000M rows, with Send OSC 1 unselected so that the only blue is the hovered path. Each box is about two rows tall (144 x 136 px), centred on the six rows in today's gate columns, with a solid 1 px outline (#52525B), the gates' fill and radius 12. The boxes are empty inside. The pointer is on Button 3 with the tooltip "Button 3 → Send OSC 3 (through Mode: Default and Claim)". The tooltip is drawn to the left of the pointer, in the gap under Button 3, so that it hides no line.

- `proposal-D-5-central-mode-box.png`: one Mode box ("Mode: Default", "active · 6 paths") and one Claim box ("Claim", "claimed: T.16000M", "6 paths"). All six control lines curve in to one point on the Mode box's left edge. One line runs from Mode to Claim, and six lines fan out from one point on the Claim box's right edge, one to each output. Button 3's line in, the Mode → Claim line and its line out to Send OSC 3 are lit in the selection blue. Trade-off: this is the cleanest picture, but which control goes to which output shows only on hover.
- `proposal-D-6-central-box-ports.png`: the same boxes, but each path meets each box at its own port: 1-6 down the left edge and 1-6 down the right edge, with the number beside each port inside the box. Mode → Claim is one short line per path, from port n to port n. Port 3 and its lines are lit. Trade-off: which control reaches which output can be read without hovering, at the cost of twelve ports and six short lines between the boxes.
- The solid outline (the lead's "solid box") gives up the dashed look that marks a gate as drawn only (16 S72), so the box is told apart from an action box by its square corners and dark fill alone. The open points listed for D-3 and D-4 (a mode that differs between rows, the Pause gate, rows from two devices, live lights) apply to these boxes too.

## D-7 and D-8: D-6 with the answers of 09:26

The user chose D-6 at 09:26 ("lets try that. approves as recommendedd"). The record is `claude/plans/2026-12-24-questions-0926-central-gate-box.md`. Both pictures are drawn with `mockkit.py` by `draw_proposal_d_answers.py`.

- `proposal-D-7-central-box-all-answers.png`: D-6 with answers 2, 3 and 5 applied.
  - (2) The central boxes have today's dashed gate outline.
  - (3) Combat is current and binds Button 4 itself. The Mode box's header reads "Mode: Default", "active (inherited by Combat)", "5 paths", and its left port 4 reads "4 · not active", with its line out still grey.
  - (5) Row 6 is "Test Stick · Button 6". The Mode box serves all six rows, the T.16000M Claim box serves rows 1-5 ("claimed: T.16000M", "5 paths"), and row 6 keeps an ordinary dashed Claim gate, "claimed: Test Stick".
  - The status bar reads "2 devices, 2 modes, 7 bindings" and "Mode Combat (current)". The caption explains each answer.
- `proposal-D-8-central-box-paused-live.png`: the D-7 chart while paused.
  - (4) A central dashed Pause box ("Pause", "paused", "5 paths") with ports 1-5 comes after the T.16000M Claim box. Test Stick's row and Combat's row each get their own Pause gate.
  - Button 3 was just pressed, so its line and ports are green (16 S107) up to the Pause box's port 3. There the red reason reads "3 · not run: paused", and its line out to Send OSC 3 stays grey.
  - The status bar reads "Last press: T.16000M · Button 3", and the menu bar's run state reads "Paused".

**Choices made for these pictures (to check):**
- The central boxes are 160 px wide, today's gate width, so that "active (inherited by Combat)" fits without being cut. They stand in today's gate columns (x 510, 710 and 910).
- The header sits on top and the ports below it. D-6 had its text in the middle, but D-7's longer header needs the full width.
- The lead's single-line headers are split into two lines ("active (inherited by Combat)" / "5 paths").
- Combat binding Button 4 itself is drawn as a Button 4 row in the Combat lane (Mode: Combat · active, Claim, Map to vJoy · vJoy 1 · Button 4, an example output), and the Combat lane's inherited chip leaves Button 4 out. That is why there are 7 bindings.
- In D-8 the output column moves 200 px to the right to make room for the Pause column. The status bar's mode is written "Mode Combat (current)", as the lead worded it.

## Spec statements Proposal D would change

D-1/D-2 or D-3/D-4 would change 16 S70 ("every path should start with its control, then two gates"), S72 (the gates' look), S75 (the Pause gate on each path) and the places S107 and S109 put lights and reasons, and D-1/D-2 would add a row to S59's View menu. Under the change control in `.claude/CLAUDE.md`, this needs the user's answer before any spec edit or code.
