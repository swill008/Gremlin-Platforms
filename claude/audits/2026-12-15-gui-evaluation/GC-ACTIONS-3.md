# GC-ACTIONS-3: what GC-ACTIONS and GC-ACTIONS-2 did not reach (page 05), plus a second reproduction of GC-ACTIONS-2-3 and GC-ACTIONS-2-4

Started 08:49, ended 09:00 (test PC clock). Released 2.0.2 off-screen copy "GC-ACTIONS-3". Screenshots: `E:\GuiCheck\GC-ACTIONS-3\shots\`. Scripts: `E:\GuiCheck\GC-ACTIONS-3\py\` (`t*.py`, `u*.py`, `lib.py`, `lib2.py`). All of my scripts were in my own folder from the start (never in the shared `E:\GuiCheck` root; the only shared file I import is `drv.py`, dated 08:25, before I started). So no result needed a re-run because of replaced scripts. I did re-run the Merge Axis flow three times on purpose (see below).

Counts: PASS 11, FAIL 4, NOT TESTABLE 6, NOT REACHED 14 (see the table). Gripes: 5. I ran out of the time budget (about 11 minutes) before the vJoy defaults, macro, curve and layout statements.

## The two claims from GC-ACTIONS-2

### GC-ACTIONS-2-3 (instance list does not share): PARTLY CONFIRMED, narrower than reported
It depends on HOW the instance is chosen.
- **Chosen with the mouse (click on "Merge Axis 1" in the opened list): works, three times** (Slider 2 after Slider 1; Z Axis after Slider 1 and 2; fresh profile). The editor loads First/Second axis and the operation of Merge Axis 1, shows "Shared with Test Stick Slider 1 (Default)...", the red icon goes, and after OK the pane still shows Merge Axis 1 with the share note (`shots/f1c.png`, `f2c.png`, `d3c.png`, `d4c.png`).
- **Chosen with the keyboard (open the list, Home, Return): FAILS, reproduced** (`shots/g2c.png`, `g3c.png`). The box shows "Merge Axis 1", but the editor keeps "No input / No input", no share note, red icon still there, and after OK the pane shows "Merge Axis 2" again: the pick is lost. This is exactly what GC-ACTIONS-2 saw (its `t27.py` used Home/Return).
- Cause (code, cited): `qml/LabelValueComboBox.qml:33-39` has a `ComboBox` with no `onActivated` handler; `selectionChanged()` is emitted only in `OptionDelegate.onClicked` (`qml/LabelValueComboBox.qml:67-71`). A keyboard pick changes the combo's own index but never sets `model.currentValue` or tells `MergeAxisAction.qml:93-95` (`onSelectionChanged` sets `mergeAction`). The same component is used by exactly three editors: `action_plugins/merge_axis/MergeAxisAction.qml`, `dual_axis_deadzone/DualAxisDeadzoneAction.qml`, `reference/ReferenceAction.qml`. So Dual Axis Deadzone and Reference have the same keyboard hole (not run).
- Spec: S59/S63 (choosing an existing one shares it, edited as a copy until OK). Severity medium, because it is the only keyboard way to choose and the box lies about the result.

### GC-ACTIONS-2-4 (new Merge Axis on a second input joins the first one's instance): CONFIRMED as behaviour; the spec contradicts itself
- Reproduced three times: Add Action > Merge Axis on Slider 2 (and on Z Axis) shows "Merge Axis 1" with "Shared with Test Stick Slider 1 (Default). OK changes it for every input that uses it." (`shots/b6c.png`, `e2`).
- What the code does on purpose: `actions/src/validity.rs:619-620` registers Merge Axis as `ReuseByDefault`, so creating one hands back an in-use one; `app/src/editor_world.rs:213-225` (`start_axis_pair`) only names an action that has no label, so a handed-back one keeps its name. Program map page 05 section 4 (line 245) and section 2 (line 202: "Merge Axis (Reuse by default)") describe exactly this.
- What the spec says the other way: S120 (decision AX1, 2026-10-10, section 12 line 905): "A new Merge Axis ... added with Add Action should start with an instance chosen: a new one, named as '+' would name it (for example 'Merge Axis 1')." That reads as "a new one every time". With one existing Merge Axis the user sees the name "Merge Axis 1" (the example name in S120), so the two statements fit only when no input uses a Merge Axis yet. Rule 2 of change control applies: this needs the user's answer; I did not decide. Result for S120: FAIL against its wording; PASS against the "Reuse by default" description. Needs a decision.
- **Is the user's first Merge Axis changed?** Joining alone changes nothing (Slider 1's instance is unchanged, it only gains a "Shared with Slider 2" note). But the first one is then changed by any edit made through the second input: I set the operation to Maximum on Slider 2 and pressed OK; Slider 1 now shows Maximum and "Shared with Test Stick Slider 2" (`shots/c3c.png`). That is S62 (OK changes it for both), so it is by design, but the user did not ask to share. A third input (Z Axis) picking Merge Axis 1 showed "Shared with Slider 1, Slider 2" and Maximum. Nothing is lost for Slider 1.

## Gripes, worst first

**GC-ACTIONS-3-1 (Bug, medium) Choosing an instance with the keyboard in Merge Axis (and Dual Axis Deadzone, Reference) does nothing but change the box text.**
See above. Steps: Slider 2 > Add Action > Merge Axis > "+" > click the instance list > Home > Return > OK. Expected: S59/S63 (shared, fields loaded). Screenshots `shots/g2c.png`, `g3c.png`. Certainty: high (twice, once with the same keys GC-ACTIONS-2 used). Fix: handle `onActivated` in `LabelValueComboBox.qml` the same way as `OptionDelegate.onClicked`.

**GC-ACTIONS-3-2 (Bug, low) "+" and picking an instance write ERROR lines into the system log.**
Every press of "+" in Merge Axis logs `ERROR newMergeAxis raised: KeyError: '<n>'`, and every mouse pick of another instance logs `ERROR mergeAction raised: KeyError: '<n>'` (the editor handle of the replaced draft is read once more). Nothing visible breaks. Same family as the already-fixed `inputItemChanged` case in `ui/src/action_editor_backend.rs:962-972`, which only the notice calls cover. Certainty: high (five times). Fix: treat a call on a closed handle for these slots as a no-op, as notice calls do.

**GC-ACTIONS-3-3 (Awkward, medium) Mode change with the pane open: a pane with no edits does not close, and a pane with edits is not labelled "(in <mode>)".**
Spec S28: a pane with no changes closes when the toolbar Mode changes; a pane with changes stays and OK writes to its own input and mode, named "(in <mode>)". Seen: (a) Button 3 pane opened in Alt, Mode switched to Default: the pane stays open (still "Button 3", empty, Map to vJoy) and is now on the new mode (`shots/p1.png`); (b) Button 4 pane with a new Description action opened in Default, Mode switched to Alt: the pane title stays "Button 4" with no "(in Default)" (`shots/p2c.png`). OK did write to the pane's own mode (Default, not Alt, checked by switching the toolbar: Button 4 got its binding in Default only), and the Undo label is plain "Edit actions of Button 4". So the data is right; the label and the close rule are not as written. Could be that the spec text is outdated; certainty medium. Fix: show "(in Default)" in the pane title and the Undo label when the pane's mode differs from the toolbar, or update S28.

**GC-ACTIONS-3-4 (Awkward, low) Reordering "Actions offered" in Options by dragging the handle could not be shown to work.**
A drag from a handle (Split Axis up to Response Curve) changed nothing visible; it also left a different box ticked than before (Merge Axis ticked again, Split Axis unticked). This may be the control tool's single-step drag (as GC-ACTIONS-2 noted), so "could not prove". Needs a visible check with a real mouse. The hide checkbox works but only takes effect the next time a pane is opened (a pane already open keeps the old list).

**GC-ACTIONS-3-5 (Looks, low) The Add Action list in the pane is not in the order of the Options page.**
Options shows Map to vJoy, Keyboard, Logical Device, Mouse, Xbox, Response Curve... (grouped). The pane's list for an axis reads: Map to vJoy, Response Curve, Axis Delta, Axis Sensitivity, Condition, Description, Dual Axis Deadzone, Map to Logical Device, Map to Mouse, Map to Xbox, Reference, Send OSC, Split Axis (mixed alphabetical and default order). S6 says the menu follows the Options order. Certainty: medium (one profile, Reset to Default used first; items for an axis only). Fix: sort by the Options order.

## Needs a visible check
- Drag-reorder of the Options list (3-4) with a real mouse.
- Esc on any popup (coordinator note); a stale invisible popup stayed in the window list after some popups here, harmless.

## Coverage table
| S | Result | Evidence |
|---|---|---|
| S6 | PARTLY: hide PASS (Merge Axis unticked, gone from the pane list after reopening; count "26 of 27 offered"; Root never listed). Order FAIL (3-5), drag NOT TESTABLE (3-4) | `shots/o3.png` |
| S11 | PASS | searching Help for each of the 27 action names found a topic of that name (weak check: counted from the search results list; the pane's own help link was not opened) |
| S28 | FAIL (label and close rule, 3-3); the OK-writes-own-mode half PASS | `p1.png`, `p2c.png` |
| S29 | NOT REACHED (rename and delete of the pane's mode not tried; Manage Modes opened, mode "Alt" added with Add Mode, `shots/m2.png`) | |
| S37, S38, S39, S40, S41 | NOT REACHED (only plain Undo/Redo of one step tried: S127 below) | |
| S47 | NOT REACHED | |
| S61 | NOT REACHED | |
| S62 | PASS | Maximum set on Slider 2 appears on Slider 1 after OK (`c3c.png`) |
| S112 | NOT TESTABLE here (needs the curve drawn against known points; Cubic Spline default shape seen by GC-ACTIONS-2) | |
| S113, S115, S118 | NOT REACHED (vJoy claims not set up in this copy) | |
| S114 | PASS (list offers "Maximum" and "Maximum Deflection", both worked to select) | `shots/c1.png` |
| S116, S117 | NOT REACHED | |
| S119 | NOT TESTABLE (key recording is not available in test mode, per GC-ACTIONS) | |
| S120 | FAIL against its wording (new one each time), see 2-4 above; decision needed | `b6c.png` |
| S121 | PASS (page has Find bar, Undo/Redo bar under the toolbar, one pane) | `v1.png` |
| S122, S125 | NOT REACHED (no second profile to compare) | |
| S123 | PARTLY: "No bindings in this mode" tick present; result list not checked reliably (list is virtualised); the Order menu is in the right-click menu | `v1.png` |
| S124 | NOT REACHED | |
| S126 | PASS: right-click menu has Add Action, Rename, History, Find uses..., Module Setup..., Appearance..., and submenus Row, Group, Groups, Order (Delete not looked for inside Row; axis rows' Sensitivity... seen by GC-ACTIONS-2) | `v1.png` |
| S127 | PASS: Undo then Redo of "Edit actions of Button 4" worked ("Undone: ..." and back); device switch clearing NOT REACHED | `u2c.png` |
| S171 | NOT REACHED | |

Also seen, not a statement of this list: the "Unsaved Edits Found" box after the copy was stopped with edits (already PASS in GC-ACTIONS-2, S108); GC-ACTIONS-2's claim that the Rec buttons record nothing does not hold for axes: pressing Rec and sending `test.send_input` axis values recorded "Test Stick - Slider 1" for both Merge Axis fields (`shots/b2c.png`, `b3c.png`). So GC-ACTIONS-2 (gripe 2, "Rec does nothing") applies to buttons and keys, not axis recording; the field showed "Slider 1" for axis id 1 and 2 alike, which I did not look into (could be the test stick's naming; could not prove).

## Already known
- Red icon stays until OK (GC-ACTIONS-3 of the first report), binding-loop warnings in Merge Axis (`MergeAxisAction.qml:181,202`, seen again in `qt.log`).
- Error dialog and stale popups not closing with Esc (full-check 9, 12a).

## What works especially well
- Joining a shared Merge Axis says clearly "Shared with ... OK changes it for every input that uses it" and lists every sharer.
- Undo and Redo of an editor step name the step in the bar ("Undone: Edit actions of Button 4").
- Options > Actions shows a clear grouped list with a running "N of 27 offered" count and a Reset to Default.
- The row right-click menu is compact and consistent with the Logical Device page.
