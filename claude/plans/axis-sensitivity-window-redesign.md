# Sensitivity window — redesign ideas (2026-12-06, planning only)

User, 2026-12-06: "give me ideas for a better gui here. this is difficult to understand.
also use image generation with what the program can actually build."

Mock-ups (built from crops of the real window and Screen Saver Mode's tabs, so every
control is one the program already has): `axis-sensitivity-mockups/redesign/`
A1-tabs-normal.png, A2-tabs-precision.png (design A), B-side-by-side.png (design B).

What makes today's window hard (stage 2 build, `f33e4ddb`):
1. Normal and Precision repeat the same block stacked, so the window is long and alike.
2. Curvature numbers mean nothing alone; the one half-way sentence wraps under the graph.
3. The graph is small and far right, away from the controls it shows.
4. "Saving writes these actions" is red code text, so it reads as an error.
5. The problem message is red, bottom left, far from the greyed Save.
6. Precision button: "None" far from Press…; "Works:" not lined up.
7. Quick picks sit under the sliders, though most people would start with them.

Ideas (in both designs): graph left and bigger with the live dot; a Stick-at
25/50/75/100 % table under it; Quick picks first ("Start from"), the picked one lit;
sliders under "Fine-tune" with one help line each; Precision button, Press… and Works
together; "Save writes" as one grey sentence; Also use for at the bottom.
Design A: Normal / Precision tabs (TabBar as Screen Saver Mode). Design B: Normal and
Precision as two columns side by side.

Status: questions to the user; nothing approved.

## User, 2026-12-06 (follow-up)

- Likes the redesign. Precision tab label: just "Precision mode" (no button in the tab).
- Live dot should follow the Precision line when precision is on. Checked in code:
  `qml/SensitivityWindow.qml:490` `dotOnPrecision: _model.precisionLive === "on"`;
  `precisionLive` is set only while Run is on (`sensitivity_window.py` `_sync_poll`:
  `want = running and precision_on and button`). So while stopped (when the window is used
  for editing) the dot never switches; while running it should, but no test checks the dot
  itself and it has not been tried live. Spec S155/S160 say the live Precision state shows
  only while running. Open question to the user: switch the dot while stopped too.

## User, 2026-12-06 (preview)

- Preview inside the window, no Test button: on whenever the window is open (answer to
  "how does the preview start": a, always on).
- Asked whether the dot moves slower/faster to show the curve. Checked
  `qml/SensitivityWindowGraph.qml:132-146`: dot x = stick position, y = curve value at that
  x (`valueAt`), redrawn about 30 times a second (`_live_timer` 33 ms), no animation. The dot
  rides the curve in step with the stick; the sensitivity shows in how far the dot moves up
  and down, not in time (the action changes how far, never how fast). Offered: Stick and
  Output bars beside the graph.
- Mock-up A3-preview-bars.png: Precision mode tab, preview on, Stick and Output bars beside the graph, "Output now" line.
- Mock-up A4-advanced-curve.png: Normal tab, Curve Basic / Advanced (Response Curve) with the Response Curve editor inside (user asked 2026-12-06; recommendation, not approved).

## Approved to build (user, 2026-12-06)

"ok, that looks like it would work. build it" (redesign, preview, bars, all open questions at a)
and "ok, build that. save the plan and start the build." (Advanced curve, questions 1-5 at a).
Build contract: `axis-sensitivity-redesign-contract.md`.
- User 2026-12-06 "a": a hand-added Response Curve alone at the start of an axis binding is read
  by the window as its Advanced Normal curve (kept in place on Save). Row summary wording
  "(Advanced)" still pending.
- Mock-ups A5-live-dot-in-editor.png and A6-editor-dot-not-in-use.png (user asked 2026-12-06): live dot in the Response Curve editor (recommended 1a, 2a, 3a) and the Deadzone halves on two rows (4a). Not approved yet.
- Mock-ups A7-one-chart-basic.png and A8-one-chart-advanced.png (user asked 2026-12-06): one chart area for Basic and Advanced, both curves on it, filled/hollow dot, bars left, readouts right, Start from / curve-type row above, Fine-tune / Deadzone below. Not approved yet.
- Approved 2026-12-06, user: "approved, and build it." Round 3 answers 1-7 all a) (A5-A8: one chart area, the other curve faint, hollow grey dot on the curve not in use, the live dot in the Response Curve action editor, Deadzone on two rows, the window gives the editor its colour, row summary approved). Decision D-05-SENSITIVITY-ONE-CHART; spec 05 S155 changed, S163-S165 new; contract §J-§O.

## Gripe list from testing the one-chart build (user, 2026-12-06, collecting; don't start until told)

1. Bars, dot and Output now are hidden until the stick moves after the window opens. Answer "a":
   always show the bar frames and fill bars, dot and Output now at once from the axis's last known
   value (input cache); empty frames only if the program never had a value from that axis.
2. Advanced → Basic asks "Replace your custom curve?" even when nothing was changed. It should
   only ask when the Advanced curve was edited (differs from what it started as).
- Mock-up A9-no-tabs.png (user asked 2026-12-06): tabs replaced by a Precision mode row and "Edit Normal / Precision" above the chart. Design item on the gripe list; not approved.
3. (approved, user "ok, that looks good" on A9) Replace the tabs: Precision mode row at the top
   (switch, Precision button + Press…, Works) and "Edit ● Normal ○ Precision" above the chart,
   with "Or click a curve on the chart." (clicking the faint curve switches, Basic only).
4. Before the commit: test_leaks.py::test_reading_control_points_does_not_make_new_objects must
   allow the Response Curve model's one live-feed QTimer.
5. User: call "Press on, press off" "Toggle on/off". Open: glossary currently lists "Toggle" as a
   word to avoid there (Smart Toggle confusion); whether Condition's "Switched on" and the row's
   "(switched)" follow.
   Mock-ups A10-toggle-window.png, A11-toggle-condition.png, A12-toggle-binding-row.png.
   Approved (user "ok, on this:" on A10-A12): Works "Toggle on/off" with a Help line "Not the same
   as the Smart Toggle action"; Condition's test "Toggled on" (was Switched on); row "(toggle)".
6. User: "the notes in the display need to be tool tips" — the grey explanatory lines become
   tooltips on the control they describe (program's own tooltip delay, S136). Which lines: open.
   Program words checked (Macro Repeat Single/Count/Toggle/Hold, Pause/Resume Toggle, Smart Toggle "toggle or hold", Condition Press/Release): recommended Works "Hold / Toggle", Condition "Toggled on", row "(hold)/(toggle)". Mock-up A13-hold-toggle-tooltips.png. Open.
   Approved (user "ok, I agree to this except: 5"): the Hold / Toggle choice has no label (like
   Pause/Resume) with a tooltip "Hold: precision while the button is down. Toggle: one press on,
   the next press off."; Condition's third test "Toggled on"; row "(hold)" / "(toggle)"; all seven
   grey notes become tooltips.
   Item 5 of that set changed by the user: "Apply to other Axis's on this Device?" and "the save
   rights should be a tool tip" — proposal in chat (rename the Also use for row, Save writes as the
   Save button's tooltip, fold Also on this axis into it). Open.
   Mock-up A14-apply-row-save-tooltip.png.
   User 2026-12-06: "lets remove the save writes tool tip. I dont want to explain the save at all.
   so dont put it back in the display." -> no "Save writes" anywhere (no line, no tooltip); the
   model's writesSentence goes. Still open: rename "Also use for"; "Also on this axis".
7. User: align the Advanced radio button under the Precision one above it (Edit row / Curve row
   option columns line up).
   Mock-up A15-aligned-choices.png (Shape around / Edit / Curve on shared columns; no Save writes; Also on this axis dropped).
   User: "too much spacing between them. too far apart" -> columns tightened: second column starts just past the widest first choice (Center (sticks)) plus a small gap; A15 redrawn.
8. User: "Shape around" should say "Control style"; "Edit" should say "Normal/Precision" (proposal in chat, open).
   Mock-up A16-control-style.png.
   Approved (user "lets say 1a, 2, b"): "Control style" replaces "Shape around"; the Normal / Precision row is labelled "Normal/Precision". Mock-up A17-normal-precision-label.png.
   Approved (user "agree to this"): rows lined up with the tighter spacing (all three); "Also use
   for" -> "Apply to other axes on this device"; "Also on this axis" dropped.
9. User: Curvature should run -100 % to +100 %, same range both ends; asked why ours is -50..+90.
   Open (proposal in chat).
   Diagrams A18-curvature-range.png (mirrored) and A18b-curvature-today.png. Affects every Basic curve (Normal and Precision) and the Axis Sensitivity action; not Advanced (Response Curve).
   Approved (user "ok approved"): Curvature -100..+100, mirrored (negative = inverse of the
   positive curve), positive = gentler in the centre (as DCS). Affects every Basic curve and the
   Axis Sensitivity action; Start from values unchanged (Gentle +40, Very gentle +80).
   Final combined mock-ups: A19-final-basic.png, A20-final-advanced.png.
10. User: the Output now line reads "Output now: 31 %  ·  Precision: off" only; the button and how
    it works ("Button 5 toggle") is a tooltip on that line, not in the text.
    Mock-up A21-final-basic-output-tooltip.png.
11. User: put the colour key (Normal / Precision / Unchanged) below the Stick at table.
12. User: the default window size matches its contents (no empty space right or below).
    Mock-up A22-key-below-table-fitted.png.
13. User: accentuate the headings in "Output now: 31 %  ·  Precision: off" (the labels vs the values). Options in chat.
    Mock-up A23-output-now-headings.png.
    Approved (user "I like a"): Output now line in Screen Saver Mode Status style: grey headings, bold values, "on" in the Precision colour; no colons or dot.
14. Approved (user "lets call it Delete and keep it red"): the Remove sensitivity button becomes "Delete" (red danger button). Its question: "Delete sensitivity from X Axis?" / "The sensitivity settings go; the axis's other actions stay."; History "Delete sensitivity of X Axis". Acts at once (after the question), Undo brings it back.
    Final mock-ups A24-final-all.png and A25-delete-question.png.
    User: question reads "Delete Sensitivity setting from the X Axis?" and no other text ("its understood"). Proposed in sentence case (glossary D15, messages): "Delete sensitivity settings from the X Axis?", no body text.
    User: "lets try remove instead of delete in the window" -> question "Remove sensitivity settings from the X Axis?" [Remove][Cancel] (A27). Open: does the main window button stay Delete or become Remove.
    Approved (user "ok"): main window button "Remove" (red), question "Remove sensitivity settings from the X Axis?" [Remove][Cancel], History "Remove sensitivity of X Axis". Final mock-up A28-final-remove.png.
    User 2026-12-06 "1a, we will keep it": the Remove question keeps the shared ConfirmDialog line "You can restore it from Tools › History." (S140 unchanged).

## Next: Undo/Redo and a right-click menu (user 2026-12-06, planning)
User: "we need to add a redo/undo. I think a right click context menu as well."
Proposal: window-level Undo/Redo of unsaved edits (Ctrl+Z, Ctrl+Y / Ctrl+Shift+Z, one step per change,
cleared on Save and open); right-click menu: Undo, Redo, Copy Normal to Precision / Precision to Normal,
Reset to Linear, Revert to Saved; on the Advanced chart also Add Point Here / Delete Point (in the
Response Curve editor, so the action editor gets them). Mock-ups A29-right-click-basic.png,
A30-right-click-advanced.png. Open questions 1-4.
Approved (user "approved. build it. and lets hold on tests for now as we are just wasting time. lets get the features in first."):
questions 1-4 a. Quick-test runs held until the user says the features are in; agents still test their own new code.
User correction: "we can do all others tests, just not the final tests." -> agents and e2e tests as usual; only the final quick-test run (run_tests.py --changed) is held until the features are in.
User: "that is an exception, not the rule." -> holding the final quick-test run applies to this stretch only; the standing rule (quick tests before a batch commit) is unchanged. Not saved as a memory rule.

## Gripe list 2 (user 2026-12-06, collecting; don't start until told)
1. Move the Stick and Output bars to the right of the chart.
2. The amber "Press… to set the precision button." beside Save: what is it? (It is the save problem
   from round 1, item 9: Save is off because Precision mode is on with no button; Press… is lit.) Options in chat.
   Mock-up B1-bars-right-save-tooltip.png (from the user screenshot).
   Approved (user "ok to that"): 1 Save's reason as a tooltip on the greyed Save (no amber text), Press… lit;
   2 bars between the chart and the readouts.
3. User: move "Output now" to below the chart and move the rest (Fine-tune, Apply, buttons) down. Mock-up B2-output-now-below-chart.png.
4. User: the Stick at table and the colour key go below the chart too (under Output now); the window becomes narrower (width = Precision mode row) and taller. Mock-up B3-readouts-below-chart.png.
5. User: centre the chart block (Start from row, chart, bars) in the window. Mock-up B4-chart-centred.png.
6. User: centre the Stick at table and colour key under the chart, and remove the Output now line. Mock-up B5-table-centred-no-output-now.png.
7. User: "Apply to other axes on this device" on two lines: top line names the actual device ("Apply to other axes on this <device>:"), the axis ticks on the line below. Mock-up B6-apply-two-lines.png.
   User: remove the word "this": top line reads "Apply to other axes on <device>:".
   Approved (user "approved, build it"): open questions 1a (Precision on/off and "before …" into the Output
   bar's tooltip), 2a (Fine-tune and Apply rows stay left, full width), 3a (taller, narrower window OK).
   4b: "I would like the window to start to fit the contents. I did not widen it when I opened it." -> the
   window must open at its content's size every time (gripe 2 item 7).

## Gripe list 3 (user 2026-12-06, collecting; don't start until told)
1. "lets put all ui elements on the screen, grey them out or use a method to show they are not toggeled etc.
   I dont want the screen to move when toggels are turned or switched." Today's show/hide (qml/SensitivityWindow.qml):
   Gentle at (One end only, l.759), Precision button/Press…/Hold/Toggle (Precision on, l.815), Normal/Precision row
   (l.893), table Precision row + key (l.1165), Apply block (other axes exist, l.1195), Remove (axis has sensitivity,
   l.1275), the running note line (Run on, l.706). Proposal in chat.
   Mock-up C1-all-on-screen-greyed.png (from the user screenshot: Center + Precision mode off, all parts greyed not hidden).
2. Gentle at gets a third choice "None" (user answer "b"); for Center it is selected and greyed. Open: is None selectable for One end, and what it means then.
   User clarification: "None" is a real choice for any control style ("maybe someone doesnt want a gental applied to a throttle"), so the row shows whether gentleness applies, not a leftover choice. Proposal in chat: Gentle at None / Center / Start / End.
   Mock-ups C2-gentle-at-center.png, C3-gentle-at-start.png, C4-gentle-at-none.png, C5-none-curvature-greyed.png.
   Full window mock-up C6-full-window-gripes-3.png.
   Approved (user "ok, build that approved."): 1a Gentle at None / Center / Start / End (Curvature greyed at 0 for
   None), 2a grey out instead of hide everywhere, 3a drop the "Profile running" line (Save's tooltip says it),
   4a keep the X / Y room (chart never moves; window 964 px).
   Round 7 built and installed 10:12. Open (WINQML): bars move right ~190 px and the Stick at table moves down ~68 px between Basic and Advanced (room for the editor X / Y boxes and Deadzone rows); ask the user.
   Mock-ups C7-reserved-room-basic.png / C8-reserved-room-advanced.png: option a (Advanced room reserved in both; Fine-tune greyed in Advanced instead of hidden).
3. User idea: put the editor X / Y boxes on the LEFT of the chart so the bars never move. Mock-ups C9-xy-left-basic.png, C10-xy-left-advanced.png (Deadzone room reserved under the chart, Fine-tune greyed in Advanced). Open.
4. Proposal: relabel the point boxes "Chosen point" with Stick / Output in % (both editors); grey-not-hide applies to Advanced parts in Basic (Chosen point and Deadzone greyed) and Fine-tune greyed in Advanced. Mock-ups C11-chosen-point-basic.png, C12-chosen-point-advanced.png. Open.
5. User: centre the Stick at table and key on the chart itself, not the window. Mock-ups C13-table-on-chart-basic.png, C14-table-on-chart-advanced.png.
   User (showing C10): "this is what we started as" was a question about how the boxes changed, NOT a decision
   (user: "I never made a decision. Im asking you qeustions."). Point-box labels: still open.
   User 2026-12-06: "do 3, with Chosen Point" -> point boxes on the left of the chart, labels X and Y, values -1..+1 (0.5000), heading "Chosen Point". Full window mock-up C16-full-window-chosen-point.png.
   Basic full-window mock-up C17-full-window-basic.png (Chosen Point and Deadzone greyed).
   User: centre the "Chosen Point" heading above the X / Y input boxes (C16, C17 updated).
   Approved (user "approved. build that."): 1a both rows above the chart always shown (Start from and the curve-type
   row), the unused one greyed; 2a the action editor keeps X / Y on the right, unlabelled. With: X / Y left of the chart
   under a centred "Chosen Point" heading (labels X, Y; -1..+1), the Deadzone room always kept under the chart, Advanced
   parts (Chosen Point, Deadzone, curve-type row) greyed in Basic, Fine-tune greyed in Advanced, the Stick at table and
   key centred on the chart, bars right next to the chart in both modes. Mock-ups C16 (Advanced), C17 (Basic).
