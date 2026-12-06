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
