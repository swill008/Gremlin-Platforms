# GC-ACTIONS-4: the last statements of page 05 (S29, S37-S41, S47, S61, S113, S115-S118, S122, S124, S125, S171)

Started about 09:00, ended 09:22 (test PC clock; it ran past the 12 min estimate because the Macro/Reference editors needed a lot of screen steps). Released 2.0.2 off-screen copy "GC-ACTIONS-4". Screenshots: `E:\GuiCheck\GC-ACTIONS-4\shots\`. Scripts: `E:\GuiCheck\GC-ACTIONS-4\py\`. Profiles and saved files: `E:\GuiCheck\GC-ACTIONS-4\*.xml`.

Counts: PASS 15, FAIL 1 (S38), NOT TESTABLE 1 (S39), NOT REACHED 0. Gripes: 8.

Setup used: vJoy 1 module claimed Button 1, Button 2, Axis 2, Axis 3 (Output Module Setup, Save Module). For the "id the device does not have" and "nothing claimed" cases I edited my own copy's `modules\vJoy 1\module.json` (claim lists) while the copy was stopped.

## Gripes, worst first

**GC-ACTIONS-4-1 (Bug, medium-high) Redo after renaming a mode writes the binding into the OLD mode name, a mode that no longer exists.**
Screen: Device Bindings plus Manage Modes. A user adds a mode ("New mode"), switches the toolbar to it, adds a Description action to a button and presses OK, then renames the mode in Manage Modes (to "Gamma" or "Zeta"), then presses Undo and Redo on the Device Bindings bar. Undo works (the step goes), but Redo puts the binding back under the mode name "New mode". Saved file: the input has `<mode>New mode</mode>` while the profile's mode list is Default and Gamma only, so the binding is orphaned and invisible to the user. Reproduced twice (Button 13 with Gamma; Button 4 with Zeta; saved files `h3a.xml`, `h6b.xml`). Expected: S38, a step whose mode was renamed follows the rename. Screenshot: none needed (file evidence). Certainty: high. Fix: rewrite the mode name inside stored Redo steps on a mode rename, as is already done for Undo.

**GC-ACTIONS-4-2 (Looks, medium) The action pane at its normal width clips the Macro editor: "Hat", "Timings", "Start Recording" and each step's Press box and delete button are cut off.**
Screen: Device Bindings, action pane, Macro. At a 2400 px wide window (same at 2560) the pane is about 560 px wide, the Record Inputs row ends at "Button" and the step rows end after their text; the Press/Release choice and the delete cross of every macro step are off the right edge and unreachable until the user finds and drags the divider between list and pane to the left (I did that; then everything fits, `shots/a7.png`). Compare `shots/a5.png` (clipped) with `shots/a7.png`. Steps: Button 9, Add Action, Macro, Add Step. Expected: controls reachable without widening the pane. Certainty: high. Fix: wrap the Record Inputs row and put the Press box and cross of a step inside the pane width (or add a horizontal scroll).

**GC-ACTIONS-4-3 (Awkward, medium) Undo and Redo on the Device Bindings bar are turned off while an action pane is open, with no reason shown.**
After an edit with OK and "Close pane after OK" off, the pane stays open and Undo stays grey ("Undo is turned off" from the API) even though "Last change: Edit actions of ..." is shown next to it. Closing the pane (x) turns Undo on. Seen five times. Expected: S127-type undo available, or a hint like "Close the editor to undo". Certainty: high that it behaves so; could be by design. Fix: show a tooltip or enable it.

**GC-ACTIONS-4-4 (Awkward, low-medium) Reference: after picking a target the red error icon stays, and the only way forward is two unlabeled icons.**
Screen: action pane, Add Action, Reference. The box already shows "[Default] Test Stick - Slider 1 > Merge Axis", but the editor is flagged red and the save check says "Reference: Always invalid, use to insert an existing action into the profile." The pick plus OK leaves an invalid Reference that Save drops (Unfinished Actions box). The real step is the small share icon (insert shared) or copy icon (insert copy) to the right of the box; they have no text, and the message does not name them. Screenshots `shots/f1.png`, `shots/f5a.png`. Certainty: high. Fix: show the sentence "Use the share or copy button to insert it" under the box and label the icons.

**GC-ACTIONS-4-5 (Awkward, low) Response Curve, Cubic Bezier: after setting an end point's X in Chosen Point, the box keeps showing the refused value.**
Select the first end point (-1,-1), type 0.5 in X: the box shows 0.5000 although the point stays at x = -1 (correct per S171). Reselecting the point shows -1.0000. Same for the last end (0.2 shown, point stays at 1). Steps in `py/j3.py`, `j4.py`. Expected: the box snaps back to the real value. Certainty: high. Fix: write the clamped value back to the box.

**GC-ACTIONS-4-6 (Awkward, low) A macro Logical Device step (and a key condition) can be added although nothing exists to choose: a modal notice appears AND the empty step is added.**
Macro, Add Step, Logical Device: a modal box "Add a Logical Device control first." opens (it blocks the window until OK) and the step is added anyway with an empty control box. The Condition editor, in the same situation, refuses cleanly (no row added). Two different behaviours for the same case. Spec S113 only covers vJoy, so not a spec fail. Same for the OSC step ("Add an OSC input first."). Certainty: high. Fix: pick one behaviour; the condition one (refuse) is cleaner.

**GC-ACTIONS-4-7 (Awkward, low) After a mode rename in Manage Modes the rows re-sort alphabetically, so the row you were on moves and a click on its delete can hit another mode.**
Renaming "New mode" to "Beta" moved it above Default; my next click on the second row's bin opened "Delete mode Default?" (the confirm box saved it; I cancelled). Certainty: high. Fix: keep the order (Default first, then in creation order) or move focus with the row.

**GC-ACTIONS-4-8 (Wording/Missing, low) The unreadable-macro-step messages appear in the macro editor, but the Health window does not list them.**
S117 says the macro editor "and the rule checks" say so. With an unknown step type and an unreadable mouse step, Health shows "9 problems" for other things (Used twice) and its checks are Binding output not found / Used twice / No bindings / Not plugged in only. The orange triangle on the Macro in the pane may be the rule check (its hover text could not be read through the control API). Certainty: could not prove.

## Needs a visible check
- Key recording ("Waiting for user input. Hold ESC to abort"): after pressing Rec on a key step or a keyboard condition the whole window stays dimmed and no key can be sent in test mode; Esc did not end it off-screen. I had to stop the copy. Please check on a real screen that holding Esc aborts.
- Hover text of the orange triangle on the Macro (the "rule check" text of S117).
- Dragging an action to move it (S47 "moving it keeps it"): not tried.

## Coverage table
| S | Result | Evidence |
|---|---|---|
| S29 | PASS | Mode renamed with the pane open (draft edit kept); OK wrote the binding to the renamed mode (`g5a.xml` has the input under "Beta"). Deleting the mode with a pane open closed the pane and opened "Action Editor Closed": "The mode Beta was deleted, so its action editor closed." (`shots/g6b.png`) |
| S37 | PASS | Device switch (> arrow) and loading another profile both gave Undo/Redo off and an empty bar (`py/i1.py`). One exception: after a Rename of an input (module edit) the bar text "Last change: Rename Button 1" survived a profile load (low, probably by design, 4-9 below) |
| S38 | FAIL | Undo follows a rename (the step is removed from the renamed mode) but Redo writes to the old name: gripe 4-1. Deleted-mode half: deleting a mode turned Undo and Redo off (history cleared), so no step for a deleted mode can be replayed: PASS for that half |
| S39 | NOT TESTABLE | A step that cannot be played could not be provoked: deleting the mode empties the history, so there is no stale step left to Undo. Needs a code-level test |
| S40 | PASS | Dual Axis Deadzone and Reference placeholders added then Undo ran; saved file (`d9a.xml`, `f3a.xml`) reloaded cleanly with no dialog (the placeholder is not written; Save asks "Unfinished Actions ... Save without them" while one exists) |
| S41 | PASS | Merge Axis shared by Slider 1 and 2; delete from Slider 2, then Undo: one Merge Axis in the saved library, referenced twice, pane says "Shared with Test Stick Slider 1..." (`d9a.xml`, `shots/d9.png`) |
| S47 | PASS (delete); move NOT TRIED | Condition with its vJoy condition deleted with the cross + OK left no condition in the saved file (`d1b.xml`). Deleting the shared Merge Axis from Slider 2 kept it on Slider 1 (library count stayed 1, `d4a.xml`) |
| S61 | PASS | Reference: pick then close pane and Discard: profile saved and reloaded fine (`f3a.xml`). The share icon beside the picker replaced the placeholder with the shared Merge Axis ("Shared with Slider 1, Slider 2") (`shots/f6.png`). Pick + OK alone does not (gripe 4-4) |
| S113 | PASS | Claimed: macro vJoy step starts on "vJoy 1" / Button 1 (first claimed); vJoy condition starts on vJoy 1 / Button 1. Nothing claimed: macro adds the step with "Claim an output on a vJoy output module first." (step shows a warning mark on Button 1); condition editor refuses with the same notice and adds no row (`shots/c2.png`, `c7.png`) |
| S115 | PASS | Button 5 got Button 1; Button 6 (Button 1 used) got Button 2; Button 7 and 8 (both used) got Button 1 (`shots/a2.png`). A second Map to vJoy added in the same unsaved pane also got Button 1 (the draft is not counted as "used": fine by the wording) |
| S116 | PASS (macro and button condition); key condition NOT TESTABLE | New macro Joystick, vJoy, Keyboard, Logical Device and Mouse Button steps all show "Press"; a Joystick condition recorded from Button 3 shows "Press"; a vJoy condition shows "True when Press" (`shots/b4.png`, `c8.png`). The keyboard condition shows no state until a key is recorded and key recording cannot be driven off-screen. "Existing step changed to a button input" not reachable by the API |
| S117 | PASS (with one note) | An unknown step type "bogus-thing" and a mouse step with an invalid button loaded without stopping the profile; the editor shows "Unknown step type 'bogus-thing': kept as it was, does nothing." and "This mouse-button step can't be read ('Invalid type in lookup'): kept as it was, does nothing."; Save wrote both back unchanged (`p3.xml`). Logical Device step with no control was kept. Note: never-filled Joystick/Key/Logical steps were saved as `unfinished="true"` and came back as empty steps rather than being dropped (spec says only never-filled-in steps are dropped, so it may be as intended). Health does not list them: gripe 4-8 |
| S118 | PASS | With claims Button 1, 2, 100 and Axis 2, 3, 9 in the module file, the macro vJoy Button picker offered only Y Axis, Z Axis, Button 1, Button 2: the ids the device does not have (Button 100 of 64, Axis 9 of 8) were left out (`shots/c1b.png`) |
| S122 | PASS | Renaming Button 1 to "Fire" via the row menu wrote `"friendly": {"button:1": "Fire"}` into `modules\Test Stick\module.json` after Save, and a second profile (p2.xml) shows "Fire" |
| S124 | PASS | Type and Output filters are boxes in the Find bar; with text "zzz", "No bindings" ticked, Type "Map to vJoy" and Output "vJoy 1 · Button 1" set, Clear reset text, tick, type and output (`py/k3.py`, `shots/k3.png`) |
| S125 | PASS (Device Bindings); other pages not exercised | Save Appearance after changing Show written by gave "Saved for this device." and `configuration.json` `list-appearance` holds the key `device-bindings/<device id>` only (no key for the other pages) |
| S171 | PASS | Cubic Bezier Spline: dragging the first end point only moved it up (x stays -1); typing X 0.5 / 0.2 for the end points left them at x -1 / +1 (box display issue: 4-5); the middle point typed 5 became 0.999 and -5 became -0.999 (neighbour clamp); Y of an end point can be changed (`py/j3.py`) |

## Already known
- Merge Axis binding loops in `qt.log` (`MergeAxisAction.qml:180,202`), Merge Axis Rec fields both showing the last axis ("Test Stick - Slider 2" twice).
- Esc not ending popups off-screen.

## What works especially well
- The unreadable-step messages quote the reason and say "kept as it was, does nothing".
- "Unfinished Actions" lists exactly what Save will leave out and offers Cancel.
- Mode delete asks first, says how many bindings go with it and where to restore from.
- Sharing note and undo keep a shared Merge Axis shared; Undo bar names the step ("Undone: Edit actions of Slider 2").
