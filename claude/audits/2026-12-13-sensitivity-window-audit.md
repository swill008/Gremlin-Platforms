# Sensitivity window: usability walk-through and code audit (2026-12-13)

Why: the user found the Sensitivity window "not very userfriendly" and reported that the live ball does not
follow the precision curve. The lead walked through the window in the installed 2.0.1 build through the
control API (gremlin-ctl window calls; nothing saved), took pictures with the user driving the precision
button, made cut-and-paste mock-ups of a cleaned-up layout (user asked), and ran four read-only study agents
(QML, window rules, backend, spec/Help). Planning only: no code or spec changed.

Mock-ups (cut from the live screenshots, Pillow, user asked "edit the image you snapped and do a mock up"):
`2026-12-13-sensitivity-window-audit/mock_1_basic.png`, `mock_2_advanced.png`, `mock_3_unfinished.png`.
User on the plan: "this looks like a good plan" (not yet a go to build).

## How the window works (short)

- Opened by `qml/sensitivity_open.js`: `forAxis` from a Device Bindings axis row (one axis) or `forDevice`
  from a Home card's Sensitivity… (whole device, axis list on the left). A second open of an open window
  asks "Discard your changes…?" (`qml/SensitivityWindow.qml` reopen, ~199-218).
- Window rules: `native/crates/ui/src/sensitivity_window.rs` (`Rules`: shape, gentle, Normal/Precision
  curves, Basic/Advanced kind per curve, precision on/button/works, dirty, Undo, `problem()`, preview poll,
  `curve_value`). Qt model: `native/crates/ui/src/sensitivity_model.rs` (open/read/save/remove/copy, kept
  edits of other axes in `parked`, feeds). Profile read/write: `native/crates/ui/src/backends/sensitivity/`
  (`read.rs`, `write.rs`, `button.rs`). Live feed: `sensitivity_world/side.rs` (axis repaint at most every
  33 ms, precision poll every 100 ms), `app/src/sensitivity_wiring.rs`.
- Save writes, per edited axis, one Undo step: Precision off → Axis Sensitivity (Basic) or Response Curve
  (Advanced) as the binding's first action; Precision on → a Condition "Precision" (Pressed for Hold,
  Switched for Toggle) with Precision in TRUE and Normal in FALSE. Other actions on the binding are kept.
- The Output bar is computed in the window from the unsaved edits; nothing is sent to vJoy until Run.
- One end (throttles): stored as the Basic piece's `shape`; Basic maths matches the Python reference
  (`reference/python/gremlin/axis_shaping.py`). An Advanced (Response Curve) piece stores no shape: your own
  points are used as drawn; One end only changes the table's labels (0-100 %). By design, not a bug.

## Where each walk-through problem comes from

| Problem seen | Cause (file:line) |
|---|---|
| Advanced: ball not on the curve in use | Only the "Curve shown" curve's editor is loaded (`SensitivityWindow.qml` ~1050, `_which` from `editing`); its single ball (`ResponseCurveAction.qml` ~656-680) is filled/hollow by `setLiveInUse`, but the in-use curve's editor is not shown, so its ball is not drawn. The Basic chart's two dots are hidden in Advanced (`SensitivityWindowGraph.qml` ~233 `chartShown`) although `graphNormal/graphPrecision` already hold Advanced values (`sensitivity_window.rs` 915 `graph` → `curve_value`). |
| Chart shrinks, table jumps | `_chartSize` (`SensitivityWindow.qml` ~494-497) is 200-470 dp from the height left after every section; open folds take height; a wider table (Precision row) drops under the chart (`_tableBeside` ~481). |
| Window grew 852 → 1056 by itself | With no saved size, `load()` refits for ~300 ms (`_fitting`, ~161-194); after that the window keeps the user's size. |
| Save greyed with no visible reason | Reason only as the Save tooltip (`_saveTip` ~412); spec D-SENS-GRIPES-2 says "no amber text". |
| Save enabled on another axis while one axis is unfinished | `canSave`/`problem()` check the shown axis only (`sensitivity_window.rs` 1003-1049; model 1192-1198). |
| NEW: a save can be partly written | `save()` (model 1457-1486) writes kept axes one by one and stops at the first unfinished one; earlier axes are already written (from the code; not run). |
| Cancel drops edits with no question | `sensitivityCancel` (~1463-1471) closes; S155/S156 say Cancel drops every edit. The title-bar X has no question either. |
| Gentle picks change "Gentle at" | On purpose: any Basic curvature above 0 turns "None" off (`edit()`, `sensitivity_window.rs` 783-790; spec S155). Confusing because the two controls are in different steps. |
| Summary said "Advanced curve" with Basic selected | `_summary` (~417-426) reads `normalKind` only, never the Precision curve's kind. |
| One end + Advanced shows a centred curve | By design (above). |

## What the agreed plan changes in the spec (it reverses earlier decisions)

S155 holds nearly all of it. Earlier decisions the plan replaces: D-SENS-FLOW and D-SENS-FLOW-DETAILS (the
two folds; Basic/Advanced inside the Advanced curve fold; Normal/Precision inside the Precision fold),
D-SENS-SPACE (chart fits the window's height, 200 dp minimum), D-SENS-GRIPES-2 ("no amber text", reason as
tooltip), S155/S156 Cancel without a question. Not covered by any spec text: Save refusing for another
unfinished axis; "Needed to save"; a gold ball in Advanced; Cancel asking first.

Spec already stale (to tidy with the change): "Curve shown" and "Use Precision mode" exist only in the
glossary (GLO 80-81), the window and Help, not S155; S155 has two contradicting window-size sentences (fit
every time vs D-SENS-SPACE remembered size); S155/S162 cite S163 for the editor's dot (S163 is now another
statement); `write.rs` ~378 doc comment still describes "Also use for" ticks; glossary row 75 says Basic
asks "Replace your custom curve?" (S155: no question).

Help (`qml/help/device_bindings_actions.js`) sentences to reword: about 645-649, 653, 656, 659-663, 667,
673-675. Glossary rows: 59-60, 69, 74-75, 79-81, 85, 89-90, 95; new rows for "Editing", "Needed to save" and
the Cancel question.

## Files the cleanup touches

- `qml/SensitivityWindow.qml`: remove both folds; [Basic][Advanced] and Editing [Normal][Precision] in step
  2; Gentle at under the presets; Precision switch on the step-3 line; fixed chart size; Save reason label in
  the bottom bar and beside Press…; Cancel/close confirm; summary from both curves.
- `qml/SensitivityWindowGraph.qml` (+ editor dot): Basic's two dots shown over the Advanced editor; the
  editor's own dot hidden in this window.
- `native/crates/ui/src/sensitivity_window.rs` + `sensitivity_model.rs`: Save problem over all edited axes
  with the axis name; check every axis before writing any (no partial save); count of unsaved axes for the
  Cancel question.
- Spec 05 S155/S156/S162, glossary, Help, decisions.md; tests (window rules + QML checks).

## Open point to revisit (user, 2026-12-13)

Basic and Advanced rows are built hidden when the other kind is chosen (as the mock-ups show). User: "we may
have to revist 1 as greyed might be better option. users may not know there are options otherwise. but we can
come back to it." Option: show the other kind's rows greyed in place instead of hidden.
