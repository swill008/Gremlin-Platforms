# GC-ACTIONS-2: what GC-ACTIONS did not reach (page 05)

Started 08:37, ended about 08:50 (test PC clock). Released 2.0.2 off-screen copy "GC-ACTIONS-2". Screenshots: `E:\GuiCheck\GC-ACTIONS-2\shots\`; profiles and scripts in `E:\GuiCheck\GC-ACTIONS-2\` (`cond.xml`, `nest.xml`, `t*.py`); crash log copy `crash1.log`.

Counts: PASS 21, FAIL 4, NOT TESTABLE 4, NOT REACHED 14 (see table). Gripes: 9.

## Settled first: the 2026-12-14 "empty Condition" fix
The fix holds, but GC-ACTIONS saw only the zero-row case. What the code does (`actions/src/validity.rs:48-77`): a Condition with NO condition rows has no problem by design (it is allowed, `errors("condition","")` is empty). A condition row is "unfinished" when Joystick/Keyboard has no input/key, or when Joystick/Keyboard/vJoy/Logical Device has no comparator; Current Input is never checked.
Tested in 2.0.2 (real screen for Joystick, Keyboard, Current Input; a hand-built profile for the rest):

| Condition type | Icon on the Condition's header | Save asks "Unfinished Actions" | Profile runs after "Save without them" |
|---|---|---|---|
| no rows at all | none (by design) | no | yes |
| Joystick, no input | red "!" after OK (not before) | yes: "Joystick condition has no input chosen." | yes |
| Joystick, input but no test | red "!" | yes: "...has no test set." | yes |
| Keyboard, no key | red "!" | yes: "Keyboard condition has no key chosen." | yes |
| vJoy, no test | not looked at: opening it crashes (GC-ACTIONS-2-1) | yes: "vJoy condition has no test set." | yes |
| Logical Device, no test | red "!" | yes: "Logical Device condition has no test set." | yes |
| Current Input made in the editor | none | no (it gets a Press comparator, 1 comparator saved) | yes |
| Current Input with no comparator (hand-edited file) | none | NO | NO: "ConditionAction: Missing comparator node in condition XML." (GC-ACTIONS-2-2) |

Five unfinished Conditions in one profile gave one dialog listing all five; saved, the profile left them out. So GC-ACTIONS's "shows no warning icon" is true only for a Condition with no rows, and while the draft is open (the icon appears after OK, see GC-ACTIONS-3). Not a failure of the fix. When ONE Condition holds two unfinished rows (Joystick and Keyboard) the Save box names only the first problem.

## Gripes, worst first

**GC-ACTIONS-2-1 (Bug, high) A vJoy condition with no saved device or input crashes the program when its action is opened.**
Screen: action pane. A profile whose Condition holds `<condition-type>vjoy</condition-type>` with no `<input>`/state (a damaged or hand-edited file; the editor itself refuses to add one without a claimed vJoy output) loads fine and lists, but selecting that input's row closes the program. Crash log: `Panic ... crates\ui\src\action_editors\condition.rs:805:36: index out of bounds: the len is 0 but the index is 0` (`vjoy()` reads `states[0]`; `vjoy_state` at line 813 does the same). Spec 05 S107: a damaged profile opens. Steps: load `E:\GuiCheck\GC-ACTIONS-2\cond.xml`, open the Button 44 row. Certainty: high (once, log kept; not tried a second time because it ends the program). Fix: treat a missing state as an unfinished vJoy condition (empty pickers) instead of indexing; check `logical_device` the same way (it opened fine).

**GC-ACTIONS-2-2 (Bug, medium) A Current Input condition without a comparator saves silently and then refuses to run.**
Save does not ask (the rule skips Current Input, `validity.rs:53`) but Run stops with "Could not run the profile. ConditionAction: Missing comparator node in condition XML." This is the same symptom as full-check issue 2, only for a hand-edited or damaged file (the editor always writes a comparator). Steps: load `only_current_input.xml`, Run. Certainty: high (twice). Fix: let the rule report "Current Input condition has no test set" when there is no comparator, or have the runtime read it as the default Press.

**GC-ACTIONS-2-3 (Bug, medium) Choosing an existing Merge Axis from the instance list does not share it.**
Screen: Merge Axis editor on Slider 2, after "+" made "Merge Axis 2" (unfinished). Picking "Merge Axis 1" from the "Merge axis instance" list changes the name but the editor keeps "No input / No input", shows no "Shared with ..." note and keeps the red icon; after OK the pane shows "Merge Axis 2" again (first try) or "Merge Axis 1" with No input (second try), and Slider 1's Merge Axis 1 is unchanged (a "Maximum" chosen meanwhile was lost). Spec S59/S63: choosing an existing one shares it. Steps: Slider 1: Merge Axis, press both Rec, OK; Slider 2: Add Action > Merge Axis (it first joins Merge Axis 1, note shown), press "+", then pick Merge Axis 1 in the list. Screenshots: `shots/mg7.png`, `mg9.png`, `mg10.png`, `mi1.png`, `mi2.png`. Certainty: high (twice). Fix: when another instance is picked, reload every field of that instance and the share note.

**GC-ACTIONS-2-4 (Awkward, medium) A new Merge Axis on a second input silently joins the first one's instance.**
Add Action > Merge Axis on Slider 2 shows "Merge Axis 1" with "Shared with Test Stick Slider 1 (Default). OK changes it for every input that uses it." Spec S58 only says "+" makes a new one, so this is allowed, but the user did not ask to share and a later edit changes Slider 1 too. Certainty: high. Fix: new Merge Axis (and Deadzone) starts as its own new instance; sharing is a choice in the list.

**GC-ACTIONS-2-5 (Awkward, low) Copy to other axes gives no confirmation.**
In the Sensitivity window, ticking axes and pressing Copy just closes the list. Nothing says "Copied to Slider 1, Slider 2; Save writes them" (the window opened from a row has no axis list or edited mark). Save did write both (`Last change: Sensitivity of Slider 2`). Certainty: high. Fix: a short line under the button or in the bottom bar.

**GC-ACTIONS-2-6 (Awkward, low) The row chip after a Sensitivity save reads only "Normal".**
Slider 1 and Slider 2 rows show a chip "Normal" with no word "Sensitivity". Spec S160 says the row detail shows "Sensitivity" (or "Sensitivity (Advanced) ..."). Screenshot `shots/sn4c.png`. Certainty: medium (the Y Axis row showed "Axis Sensitivity" before; I did not re-check S160's exact text mode). Fix: show the summary text of S160.

**GC-ACTIONS-2-7 (Awkward, low) Unplugging the stick while its pane is open drops the pane and the page silently.**
The Device Bindings page switches to the empty "Logical Device" page and the pane with its draft edits disappears without a message; the status bar still says "Saved the profile to ...gui1.xml" (an old profile). The profile stays marked unsaved. No crash, the unplugged Test Stick stays listed as "not plugged in". Certainty: high. Fix: keep the page on the unplugged device (rows stay, S105) or say "The stick was unplugged, so its editor closed."

**GC-ACTIONS-2-8 (Wording, low) "Claim an output on a vJoy output module first." for a vJoy condition.**
Adding a vJoy or Logical Device condition without a claimed output opens a small box titled "Condition" with that sentence and no way to go to Module Setup; the Add Condition button looks unresponsive until the box is found. Certainty: high. Fix: say which module and offer a link.

**GC-ACTIONS-2-9 (Looks, low) Drag onto a nested action leaves two actions drawn on top of each other.**
Dragging MV2 (Chain three, Sequence 2) onto MV1 left both drawn at the same position (x=1701, y=792 for both) until the pane was reopened, after which the order was unchanged. Could be an artefact of the control tool's instant drag; could not prove. Screenshot `shots/ns2c.png`. Certainty: low.

## Needs a visible check
- The Chosen Point X/Y boxes in the Response Curve editor stayed at the old value after a drag made by the control tool (dot moved to -0.62, boxes still -0.3125; second try -0.5 against -0.7456); the trace line wrote the right value. Probably the single instant mouse move of the tool: check with a real mouse.
- Shift+drag and hover timing: the control tool has no modifier on drag, so Shift+drag (S179) could not be tried.
- Esc/Enter on dialogs (per the coordinator's note, not tested).

## Coverage table
| S | Result | Note |
|---|---|---|
| S6, S11 | NOT REACHED | Options > Actions > Add Action Menu and Help topics not opened (out of time) |
| S28, S29 | NOT REACHED | no second mode made |
| S31 | PASS | Delete is absent from the right-click menu while the pane is open; with it closed, Row > "Delete actions..." is there (`shots/cm1.png`, `cm2c.png`) |
| S37, S38, S39, S40, S41 | NOT REACHED | undo-step survival across device switch, mode rename, damaged undo not tried |
| S47 | NOT REACHED | nested/shared delete not tried |
| S48 | PASS | "Delete the actions of Button 41?" with Delete Actions / Cancel (`shots/cm3c.png`) |
| S57 | PASS | list offers Merge Axis 1 (used) and Merge Axis 2 (the one edited), nothing else (`mg6c.png`) |
| S58 | PASS | "+" made Merge Axis 2, unfinished, no share note |
| S59 | FAIL | GC-ACTIONS-2-3 |
| S60 | PASS | Reference to Button 41's Chain with Duplicate gave a full copy of the three-deep chain with both leaf actions (`mont10.png`); independence by edit not tried |
| S61, S62 | PARTLY | S62 (OK on shared changes both) not completed because of GC-ACTIONS-2-3; Reference Cancel not tried: NOT REACHED |
| S63 | FAIL | same as S59: the pane copy did not take the picked instance |
| S45 (Condition) | PASS | see the table at the top; GC-ACTIONS-2-1, -2 |
| S102-S106 | PARTLY | unplug with pane open: PASS no crash, GC-ACTIONS-2-7; actions of the unplugged stick stay, S105 centred reading at Run NOT REACHED; replug gets a new id in test mode so recovery of the same stick is NOT TESTABLE |
| S107 | FAIL | damaged vJoy condition: GC-ACTIONS-2-1 |
| S108 | PASS | after the copy was stopped with unsaved edits, the next start offered "Unsaved Edits Found ... Restore / Discard / Not now" (`shots/rc_gate.png`) |
| S112-S120 | NOT REACHED | Keyboard page and Add Action defaults not retried |
| S121-S127 | NOT REACHED | right-click menu seen (Add Action, Rename, History, Find uses, Module Setup, Sensitivity, Appearance, Row, Group, Groups, Order); rename, order, groups not tried |
| S163 | PASS | live dot earlier seen by GC-ACTIONS; trace lines confirmed here |
| S164 | NOT TESTABLE | needs Run with a real axis move |
| S165-S168 | NOT REACHED / PARTLY | Deadzone rows seen; Sensitivity chart colours not re-checked |
| S167 | PASS | right-click on the grid: Add Point Here, Delete Point (greyed with no chosen point), Reset to Default (`rd4`) |
| S169, S170, S181 | PASS | three kinds listed: Piecewise Linear, Cubic Spline, Cubic Bezier Spline; each loads its own default shape/dots (`mont2.png`), the profile's inverted Bezier kept |
| S171 | NOT REACHED | Bezier end-point limits not tried |
| S172, S176 | PASS | Reset to Default restores the type's default and keeps Symmetric (`mont4.png`) |
| S173 | PASS | Trace (Window row): "point 1 moved to (-0.500, -0.507)", "Symmetric on", "Invert Curve", "reset to default", "point added at ..." |
| S174 | PASS | a press 4 px off a point still picked it |
| S175 | PASS | "press missed at (0.189, 0.772); nearest point 3 ..., 100 px" |
| S178 | PASS | with Symmetric on a dragged point and its mirror moved together; off: only the dragged one (`mont3.png`, `rs1c.png`) |
| S179 | NOT TESTABLE | tool has no Shift on drag |
| S180 | PASS | hints seen: point "Drag to move . Shift+drag to scale the whole curve . Delete removes the chosen point"; grid "Double-click to add a point . Right-click for more" |
| S155 | PASS | Sensitivity window from a row, title "Sensitivity - Test Stick . Y Axis" |
| S156 | PASS | Copy to other axes + Save wrote Slider 1 and Slider 2 (GC-ACTIONS-2-5 for feedback) |
| S159 | PASS | "Remove from Slider 1" asks "Remove sensitivity settings from the Slider 1?" with Remove (red)/Cancel and the restore line; History/bar "Remove sensitivity of Slider 1" |
| S160 | FAIL (low) | GC-ACTIONS-2-6 |
| Nested containers three deep | PASS | Chain in Chain in Chain with leaves displays, indents, saves (`ns1c.png`); drag reorder: GC-ACTIONS-2-9 |
| Very long label and note | PASS | 300-character action name clips in its box; a 250-character note ends with an ellipsis in the row (`lg2c.png`) |
| Same action to another input | PASS | via Reference > Duplicate (no copy/paste in the menu) |

## Already known
- Icon red until OK (GC-ACTIONS-3); binding-loop warnings in Merge Axis/Dual Axis Deadzone (GC-ACTIONS-6; seen again, `qt.log`: `MergeAxisAction.qml:181,202`).
- "Open Profile" notice "12 binding outputs not found" every load (GC-ACTIONS-11).
- The "Saved to the profile." box (GC-ACTIONS-10) appeared again and blocks the next click.

## What works especially well
- The Save question lists every unfinished Condition by type in plain words.
- Remove from axis, Delete actions and the recovery offer all ask clearly with a restore hint.
- Response Curve: mirror, reset, invert and trace lines behave exactly as the spec says; hover hints are helpful.
- Three-deep Chains stay readable.
