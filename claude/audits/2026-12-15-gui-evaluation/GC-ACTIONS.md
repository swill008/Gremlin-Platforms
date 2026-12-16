# GC-ACTIONS: Device Bindings page, action pane and every action's editor (page 05, groups A-H, J, M, N)

Started 08:13, ended 08:35 (clock of the test PC). Program: released 2.0.2 off-screen test copy (fake Test Stick, vJoy 1), own user folder.
Screenshots: `E:\GuiCheck\GC-ACTIONS\shots\` (cropped pane pictures end in `c.png`). Test profiles: `E:\GuiCheck\GC-ACTIONS\p1.xml`...`p8.xml`.

Counts (statements in my area that I could reach): PASS 38, FAIL 2, NOT TESTABLE 7, NOT REACHED 20 (list in the coverage table). Gripes: 14.

Method note: the Test Stick and vJoy 1 modules were set up first (vJoy 1 claims Axis 1-8, Buttons 1-6, 53-64, Hats 1-2). I added one action of every type the program offers for buttons (20 types), axes (14 types) and hats (8 types), set the fields I could reach, saved, reloaded, saved again and compared the two files (identical apart from ids). Fields were also read back in the editor after reload (Chain, Condition, Smart Toggle, Macro, Axis Sensitivity in the Sensitivity window).

## Gripes, worst first

**GC-ACTIONS-1 (Bug, medium) Profile with a missing child action refuses to open.**
Screen: File > Open / profile load. Spec 05 S67 says a profile naming a missing child action should open (no hang) and the missing child be dropped on save. What happens: I added one unknown action id to a Chain's sequence (`<chain-0>`) and, separately, to a root's action list in a copy of my saved profile. Both times the load fails with an error dialog: "button 3 links to an invalid library item df4495f3-f5a7-4983-b70d-d357b4332f06" and "A new, empty profile is open instead." The dialog speaks of an internal id and names the wrong item (the whole input, not the missing child). Steps: save any profile with a Chain, edit the file to add `<action-id>deadbeef-0000-4000-8000-000000000000</action-id>` under `<chain-0>`, load it. Expected: opens, the damaged child is left out. Evidence: `native/crates/core/src/wiring.rs:3577` has a test `a_missing_child_action_fails_the_build` that asserts the opposite of S67. Certainty: high (reproduced three times). Fix: either make the build skip a missing child with a warning (as an unknown action type already is) or change S67; and say which action is damaged in plain words.

**GC-ACTIONS-2 (Awkward, medium) The "Rec" buttons in Merge Axis and the circular-arrows buttons in Dual Axis Deadzone do not record anything.**
Screen: Merge Axis and Dual Axis Deadzone editors. A button labelled "Rec" (Merge Axis, "First axis" and "Second axis") or an unlabelled circular-arrows icon (Dual Axis Deadzone) looks like "record the axis I move". Pressing it, then moving Y, Slider 2 or X on the stick, always sets the axis to the input the pane is open on ("Test Stick - Z Rotation" for both axes in my test). Steps: open Z Rotation, Add Action, Merge Axis, press Rec twice, move other axes: both read "Z Rotation". To use two different axes the user must share the instance with another input and press the button there. Evidence: `action_plugins/merge_axis/MergeAxisAction.qml:191,214` and `action_plugins/dual_axis_deadzone/DualAxisDeadzoneAction.qml:205,222` set `uiState.currentInput`. Help (`qml/help/device_bindings_actions.js:725`) only says "Pick the First axis and Second axis". Screenshots: `shots/mg2c.png`, `shots/dd2c.png`. Certainty: high. Fix: label the button "Use this input" (same control in both editors) and say in the editor how to pick another axis.

**GC-ACTIONS-3 (Bug, medium) The red error icon stays after the field is fixed, until OK.**
Screen: action pane, Text to Speech and Send OSC (also seen after Play Sound). The red octagon "!" means Save will leave the action out. After typing text into Text to Speech (real key presses, focus moved on with Tab) the icon is still red; only after OK does it disappear. Reproduced twice (Text to Speech, Send OSC address and value). The user cannot tell whether the entry was accepted. Screenshots: `shots/u5c.png`, `shots/q6c.png`. Certainty: high for Text to Speech, medium for Send OSC (value set partly through the test tool). Fix: refresh the icon on every edit of the draft.

**GC-ACTIONS-4 (Awkward, medium) Macro editor: the Record Inputs row is cut off at the pane's default width.**
Screen: Macro editor at the default pane width (560 units, also in a 2400 px window). "Hat", "Timings" and the "Start Recording" button lie beyond the right edge of the pane and cannot be reached; widening the pane (drag its left edge) shows them. Already noted on 2026-12-14 as D3 ("not seen at the user's pane width"), but a fresh install has the default width. Screenshots: `shots/b5c.png` (clipped), `shots/b6c.png` (wide). Certainty: high. Fix: let the row wrap onto a second line (the Dual Axis Deadzone editor already does).

**GC-ACTIONS-5 (Awkward, medium) With the pane open at the smallest window size or at 150 % scale, the list loses its filters.**
Screen: Device Bindings with the pane open, window 1300 px wide, or 150 % UI scale in a 1950 px window. The Find box shrinks to "System name, cus...", the "All types" and "All devices" boxes disappear, "Binding output not found" is cut to "B". No way to reach the Type and Output filters until the pane is closed. Screenshots: `shots/sz1.png`, `shots/sc2.png`. Certainty: high (my pane was widened to about 890 px, which the program remembers; at the default 560 px it is milder). Fix: wrap the filter row onto two lines when the list is narrow.

**GC-ACTIONS-6 (Bug, low) Qt warnings and binding loops while editing.**
`qt.log` after my session: Dual Axis Deadzone `DualAxisDeadzoneAction.qml:199` and `:216` "Binding loop detected for property text" (every time an axis is set); Merge Axis `MergeAxisAction.qml:180` and `:202` the same; `qml/ControlFindBar.qml:78` "Overwriting binding on CheckBox::checked" (first click on "Binding output not found"); `action_plugins/condition/ConditionAction.qml:206:25` "Unable to assign [undefined] to QString" (adding a Joystick condition, pressing Rec); `action_plugins/load_profile/LoadProfileAction.qml:57` binding overwritten (after Select File). No visible effect. Certainty: high. Fix: break the loops (read the label once, use `Binding` objects).

**GC-ACTIONS-7 (Bug, low) A macro key step left unrecorded writes an ERROR into the system log on every load.**
Add a Macro, Add Step Keyboard, do not record, save, reload. The system log gets "ERROR A property named 'scan-code' is missing." and a warning "This key step can't be read ... kept as it was, does nothing". The user did nothing wrong, the program itself wrote the unfinished step. Certainty: high (system log 08:31:07). Fix: read the program's own `unfinished="true"` steps without an error.

**GC-ACTIONS-8 (Awkward, low) The recording popup has no Cancel button.**
Screen: the "Waiting for user input. Hold ESC to abort." popup (Map to Keyboard Rec, Mouse button Rec, Macro Rec, Keyboard page Add Key). It is modal and has no button; only holding Esc ends it. In this test copy (no keyboard hook) it could not be closed at all and I had to restart the copy. On a real PC a mouse-only user, or a keyboard whose hook fails, is stuck. Evidence: `qml/InputListener.qml:97-140` (`closePolicy: Popup.NoAutoClose`, no button). Certainty: high for the missing button; the stuck case may be a test-mode artefact. Fix: add a Cancel button.

**GC-ACTIONS-9 (Awkward, low) Undo and Redo are greyed right after OK, with no reason.**
After OK the pane stays open on a fresh copy and the bar says "Last change: Edit actions of Button 1", but Undo is greyed (spec S36: it waits while the pane is open). Nothing says "close the pane to undo". Certainty: high. Fix: tooltip or the bar text "Close the action editor to undo".

**GC-ACTIONS-10 (Awkward, low) Every File > Save shows a modal "Saved - Saved to the profile." box.**
The status bar already says "Saved the profile to ...". The box must be dismissed before anything else works (it also blocked my next load). Certainty: high. Fix: drop the box.

**GC-ACTIONS-11 (Wording, low) Load notice "Test Stick: 2 binding outputs not found." does not say which.**
Shown in a small window every time a profile with unclaimed vJoy buttons is opened. Fix: name the inputs or point to "Binding output not found" in the Find bar.

**GC-ACTIONS-12 (Wording, low) Inconsistent units and capitals.**
Play Sound "Volume" (50, no unit) against Text to Speech "Volume (%)" (100); Text to Speech "Rate" and "Pitch" show no range; Hat 8 way to 4 way box: title "Switch to 4 Way", button "Switch to 4 way"; "Treat as Button?" box says "removes its action" although a hat may hold several. Send OSC shows "Min:" and "Max:" next to "Add Value" while the only value is Fixed (they apply only to Input value). Fix: one wording.

**GC-ACTIONS-13 (Looks, low) New binding's Note field is pre-filled with "Root".**
Every input's pane opens with the Note box holding the text "Root" (the placeholder "Note" never shows), so the user must clear it; the list hides it. S43 says the Note is the binding's free text. Certainty: high. Fix: show the placeholder for the default.

**GC-ACTIONS-14 (Looks, low) Small things.**
A row that holds only an unfinished action (Slider 1, Button 8) shows the expand arrow but no Bindings text; empty-pane blue line under the action list is always visible and looks like a stray drop marker; Joystick condition icon is black on the dark row (`shots/e3c.png`); the red error octagon is dark and low contrast against the pane (`shots/g1c.png`); in Change Mode Cycle the label "Cycle through these modes" sits higher than its box; the Add Action combo and the unlabelled share/duplicate icons of Reference rely on hover text (tooltips could not be read through the control tool).

## Not testable here (reason)
- Recording a key, mouse button or macro step (Map to Keyboard, Map to Mouse button, Macro Keyboard step, Keyboard page Add Key, S73, S85 recorded combination, S119): the program does not hook the PC keyboard or mouse in test mode, so the popup never finishes (see GC-ACTIONS-8).
- Run-time behaviour of the actions (S80-S101): belongs to GC-RUN.
- Hover texts (warning icon reason, icon tooltips, S45 reason on hover): the control tool cannot hover.

## Coverage table (S numbers of page 05, groups A-H, J, M, N)
PASS means seen working in the running copy; evidence is a screenshot name or a file.

| S | Result | Note |
|---|---|---|
| S1, S2, S3 | PASS | program started; no user plugins; 20 button, 14 axis, 8 hat actions offered |
| S4, S5 | PASS | offered lists differ by input (`shots/ax2c.png`, `z2c.png`) |
| S6 | NOT REACHED | Options > Actions > Add Action Menu order not checked |
| S7 | NOT REACHED | needs a plugin change |
| S8 | NOT REACHED | right-click menu quick adds on an action node not opened |
| S9 | PASS | Map to vJoy offered after vJoy 1 claimed |
| S10, S182 | NOT REACHED | Text to Speech offered for buttons; Voice Settings scaling not tested |
| S11 | NOT REACHED | Help topics not opened |
| S12 | PASS | list shows claimed inputs with actions in the mode |
| S13 | PASS | "Nothing matches the Find filters." with Clear Filters (wording differs from the spec text) |
| S14, S15 | PASS / NOT REACHED | "No actions" shown by empty rows; heading removed by S123 |
| S16 | PASS | rows name vJoy output, file name, "Motion", mode, Xbox target |
| S17 | PASS | Chain, Condition, Double Tap, Smart Toggle, Tempo rows show their contents |
| S18 | PASS | Type filter lists All, Map to vJoy, Map to Keyboard, Map to Mouse, Map to Xbox, Macro, Change Mode, Other (`shots/f1c.png`) |
| S19 | PASS | live bars, dot in Response Curve |
| S20, S21 | PASS | pane opens for a row; edits did not change the list until OK |
| S22 | PASS | OK keeps the pane open; profile unsaved until Save |
| S23 | PASS | pane width remembered across the restart |
| S24, S25 | PASS | OK with no change: no step; remove all then OK: cleared, one step |
| S26 | PASS | Cancel kept the edit, Discard dropped it, row click and Load asked (`shots/b9.png`) |
| S27 | NOT REACHED | exact byte equality not compared |
| S28, S29 | NOT REACHED | no second mode created |
| S30 | PASS | loading another profile closed the pane |
| S31 | NOT REACHED | |
| S32 | PASS | running: pane greyed, "Profile running: stop it to edit", Undo off |
| S33, S34 | PASS | draft did not mark the profile unsaved; save with pane open kept the draft |
| S35 | PASS | Undo and Redo of an OK and of a Move |
| S36 | PASS (see GC-ACTIONS-9) | Undo waits while pane open |
| S37-S41 | NOT REACHED | |
| S42 | PASS | blank label stays blank (Unknown action) |
| S43 | PASS (see GC-ACTIONS-13) | Note "x" shown under the row name |
| S44 | PASS | Press/Release switches; Macro default Release off |
| S45 | PASS | red/orange icons; "Save without them" box lists the problem (`shots/sv1.png`, `sv2.png`) |
| S46 | PASS | Treat as Button asks first (`shots/ta1c.png`) |
| S47, S48 | NOT REACHED | delete of nested/shared, remove binding |
| S49 | PASS | 8 way to 4 way asks (`shots/z5.png`) |
| S50, S70 | PASS | Response Curve type change kept the curve; Symmetric saved (p2.xml `symmetric=True`) |
| S163-S181 | PARTLY | live dot PASS, right-click menu PASS (Add Point Here, Delete Point, Reset to Default), Invert, Symmetric, Reset to Default PASS; drag, shift-drag, hover hints, grab areas, trace lines NOT REACHED |
| S51 | PASS with gripe | units shown for sec, px/s, %, Times; Play Sound and TTS inconsistent |
| S52 | NOT REACHED | |
| S53, S137 | NOT REACHED | red "⚠ <Control>" not checked; warning triangle on rows seen |
| S54 | PASS | no claim texts on Map to Xbox |
| S55 | PASS | empty Description reloads empty |
| S56 | PASS | Chain with an empty sequence 2 reloaded |
| S57-S63 | PARTLY | Reference share and its note PASS (`shots/y2c.png`); instance lists, Duplicate, Cancel not tested |
| S64 | PASS | round trip of 25 action types, identical files |
| S65, S66 | PASS | unfinished left out only after the question |
| S67 | FAIL | GC-ACTIONS-1 |
| S68 | PASS | missing Play Sound and Load Profile files: opens, warning icon |
| S69 | PASS | unknown type kept, note shown, warning in system log |
| S71 | NOT REACHED | |
| S72 | PASS | Keyboard page lists key K with its binding |
| S73-S79 | NOT TESTABLE / NOT REACHED | key add needs recording |
| S102-S108 | NOT REACHED | unplug and recovery not tried |
| S109-S111 | PARTLY | Send OSC editor fields set and saved (target, address, fixed value); Run not tested |
| S112-S120 | NOT REACHED | except S115 PASS (new Map to vJoy starts on the first free claimed output), S116 not seen |
| S121-S127 | PARTLY | Find bar, groups, rename menu, Appearance panel, Undo of a group move PASS; rename, order, layout save not tested |
| S151 | PASS | Axis Sensitivity offered on axes only |
| S154 | PASS | fields saved (shape, gentle-end, curvature, output-range) |
| S155, S156, S157 | PASS | Sensitivity window opens from the axis menu, reads Y Axis back, Save wrote the Precision pieces, one Undo step |
| S158 | PASS | Bind Button took stick button 20 (`shots/sm10.png`) |
| S159-S162 | NOT REACHED | Remove, summary, Toggled on, preview not checked in detail (summary "Precision / Normal" seen in the row) |

## Already known
- Empty Condition shows no unfinished icon (full-check issue 2, decision 2a, not built).
- Error dialog does not close with Esc (full-check issue 9, 12a, not built); it is also very plain about ids (see GC-ACTIONS-1).
- Macro editor record row clipped (D3): see GC-ACTIONS-4 for the default-width case.

## What works especially well
- Round trip: 25 action types saved, reloaded and saved again gave identical files.
- The typed search in the Add Action list and the Type filter.
- The Sensitivity window reads a saved axis back exactly and explains why Save is greyed ("bind a precision button to save").
- Unfinished-actions and Treat-as questions are clear and offer a safe choice.
- Reference's "Shared with Test Stick Button 1 (Default). OK changes it for every input that uses it."
