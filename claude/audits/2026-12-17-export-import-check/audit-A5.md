# A5: the actions inside the .gmap, and how the import reads them back (2.0.3, rust-port)
Code audit only (no program run, no builds). Started 10:51, ended about 11:00.

How it works, in one paragraph: Export (`device_zip::collect_wires`, device_zip.rs:1183) writes every action the device's inputs reach through the action's own write hook (`actions/src/gmap_write/*.rs`, a port of Python's `to_xml()`), puts the input blocks, the actions, the "lines" text and the output list into `bindings/wires.json`. Import (`PackImport::plan_wires` device_pack.rs:1878, `apply_wires` :2101) does NOT read the actions again with the action's reader: it keeps the action XML as text and only changes (a) the input's device id (`add_inputs`, profile_model/mod.rs:2221), (b) the action ids that clash (`swap_ids`, `remap_action_ids`), (c) the number in `map-to-vjoy` (`retarget_vjoy` :1547), (d) OSC input blocks (`resolve_osc_inputs`), (e) mode names of the input blocks (`match_modes`), (f) Logical Device inputs of `map-to-logical-device` only (`missing_logical` :1746). Everything else in an action goes through unchanged. So the question for each property is only "does it name something that exists on the other PC / on the other device". The writers themselves are right (see "Checked and right"); the faults are all about references that leave the action.

What the import window tells the user before and after (the complete list, from `preview_import` describe.rs:1217 and `apply_wires`): controls the target doesn't have ("left out"), Logical Device inputs missing for Map to Logical Device actions (with the Create switch), vJoy numbers moved, vJoy / Xbox driver problems for Map to vJoy / Map to Xbox, "import would change nothing", the wire counts per mode, and after the import the notes of `apply_wires`. It says nothing else. Nothing is said about any other action type, path, device, mode or OSC target.

## Faults (worst first)

### A5-1 FAILURE, CONFIRMED: actions that name a stick by its id keep the exporting stick's id
Files: gmap_write/merge_axis.rs:60-63 (`axis1-guid`, `axis2-guid`), dual_axis_deadzone.rs:26-29, condition.rs (Joystick condition `device-guid`), macro_action.rs (Joystick step `device-guid`); import side device_pack.rs `apply_wires` :2101-2300 (no rewrite). A grep of core and app for `axis1-guid` / `device-guid` finds no import code that touches them (only readers: health.rs, usages, binding_summary).
User does: exports a stick that has a Merge Axis of its own two axes (the typical use), or a Condition "button 5 of this stick is pressed", or a Macro that waits on an input of the stick; imports the file (a) as a new device, or (b) onto another stick (the point of "Put it on"). What goes wrong: the action still points at the id of the stick it was exported from. (a) on the same PC the copy reads the ORIGINAL stick's axes/buttons, not its own; on another PC the id is unknown. (b) the same: the action reads a device that is not the target. Merge Axis then merges nothing, the Condition is never true (or never false), the Macro step reads a stick that isn't there. Nothing is said in the preview or the report. The same holds for a second stick named in an action (throttle in a condition on the stick): its id is the exporting PC's.
Why: the pack carries `exportedGuid` (device_pack.rs:1033, `pack.exportedGuid`) and the import knows the target id (`uid`), but `apply_wires` never swaps one for the other, and never lists "this action uses another device: X".
Spec: 08 (S49-S116) says the wires are "carried"; nothing says references to the stick itself are handled, so this is a gap to decide with the user (own id -> target id looks plainly right; another stick -> a note).
Smallest fix: in `apply_wires`, replace the exported id with the target id inside the `uuid` properties of those four actions (when `exportedGuid` is known); for any other stick id in those properties, add a line to the report and to the preview ("Uses another stick: <name or id>, which isn't set up here").
Why tests miss it: gmap_write golden tests compare the writer to Python's text, the import tests count wires and ids; no test imports onto a different device id with a Merge Axis or a Condition in the file.

### A5-2 FAILURE, CONFIRMED: vJoy used anywhere except in Map to vJoy is not carried, not retargeted, not announced
Files: device_zip.rs:1257 (labels, and so the output list, come only from `map-to-vjoy` / `map-to-xbox`), device_pack.rs:1557 (`retarget_vjoy` only matches `type == map-to-vjoy`), describe.rs:840-851 (`needs`: only `map-to-vjoy`). Not looked at: `vjoy-id` of the Macro "vjoy" step (macro_action.rs `vjoy` arm) and of the vJoy Condition (condition.rs `"vjoy"` arm).
User does: a Macro that presses vJoy 3 button 7, or a Condition "vJoy 2 button 4 pressed"; exports; imports onto a PC (or choosing "Put it on vJoy 4"). What goes wrong: (1) the output list for the file is built from the Map to vJoy labels only, so if no Map to vJoy action uses vJoy 3 its module is not in the file at all; (2) the preview's driver note ("vJoy 3 isn't set up in the vJoy driver") is built from Map to vJoy only, so it stays silent; (3) when the user moves the output to another vJoy, Map to vJoy follows, the Macro step and the Condition keep the old number, so one wire now sends to two different vJoys.
Fix: let `retarget_vjoy` and `needs` read the Macro vJoy step and the vJoy Condition as well, and take their numbers into the output list (`collect_wires` labels loop).
Tests miss it: the retarget tests use only map-to-vjoy.

### A5-3 FAILURE, CONFIRMED (effect at run PLAUSIBLE): Logical Device inputs used by other actions are never created or announced
Files: device_pack.rs:1746-1771 `missing_logical` (looks only at `type == map-to-logical-device`); device_zip.rs:1071 `with_logical_uids` the same. Other users of a Logical Device input: Condition kind `logical_device` (gmap_write/condition.rs, `uid` property), Macro step `logical-device` (macro_action.rs, attribute `uid`), Merge Axis / Dual Axis Deadzone with an axis on the Logical Device (`axis*-axis` of type uuid, `actions/src/merge_axis.rs:288-306`).
User does: imports a file with such an action while "Create missing Logical Device inputs" is ticked. What goes wrong: the switch only covers Map to Logical Device. The other three keep a uid (or a number) that doesn't exist; there's no note. A Condition then reads an input that isn't there; a Merge Axis reads nothing. (What the run does with a missing uid I did not trace to the end: it is by uid, never by number (osc_resolve doc comment library_wiring.rs:154 says the same for OSC), so a missing uid is "missing".)
Fix: `missing_logical` walks Condition, Macro and Merge/Dual Axis uids too; one function that lists "Logical Device references" of an action, used by export, preview and apply.

### A5-4 FAILURE, CONFIRMED: OSC inputs named by Conditions and Macros are not carried
Files: device_zip.rs:1105-1153 `with_osc_uids` (walks only the input blocks, `bucket.inputs`); device_pack.rs:1790 `missing_osc` (only the input blocks too). The writers do put the permanent `osc-uid` into a Joystick Condition on the OSC device (condition.rs, `guid == OSC` branch) and into a Macro `osc` step (`uid` attribute), but the matching OSC row is never added to `wires.osc`.
Result: on a PC whose OSC file lacks that address the Condition's test errors with MissingOscInput, which the run turns into "Neither" branch (actions/src/condition.rs:552): neither the true nor the false actions run, silently. The Macro osc step does nothing. The preview has no OSC line at all (`missingOsc` is never put into the preview doc; grep of qml and ui: no use), so even the OSC rows that ARE created for input blocks are created without being listed before the import (only "Added to OSC: ..." after).
Fix: collect OSC references from Condition states and Macro steps in `with_osc_uids`/`missing_osc`; add "Will be added to OSC: ..." to the preview.

### A5-5 FAILURE, CONFIRMED: Send OSC to a target of the exporting PC is silently refused on the other PC
Files: gmap_write/send_osc.rs (`target` carried as the id, `target-name` refreshed from OSC's file by `osc_target_name`); os_win/src/osc_net.rs:1471-1472 (the sender looks the id up in OSC's own `targets`, else "no target named <id>"; only the Default target has a fixed id, `DEFAULT_TARGET_ID` :1174).
User does: exports a stick with a Send OSC action aimed at a custom target (e.g. "Lighting PC"); imports on another PC. What goes wrong: the target does not exist there (the file carries no OSC targets, only OSC input rows), the id is a random hex string, so each press is refused and logged; the editor shows the stored `target-name`, so the action looks fine. Nothing is said when importing.
Fix: on import, match `target` to a target of the same name in OSC's file (the name is in the file), else say "Send OSC aims at 'Lighting PC', which isn't set up here"; or carry the target row (name, host, port) like the OSC input rows.

### A5-6 FAILURE (silent loss), CONFIRMED: unfinished actions are dropped from the file with no word, and still counted
Files: device_zip.rs:1213-1226 and :1318-1322 (`dropped`: an action whose write hook says no or whose `is_valid` is false is left out of `actions`), but its input is still exported: `buckets[at].lines.push(line)` and `inputs.push(...)` at :1281-1282 whatever the actions came to.
User does: has Play Sound with no file, Run Command with no program, Merge Axis with the axes unset, Map to Keyboard with no keys, a Condition with an unfinished test, an Axis with a Send OSC address that isn't valid, in the open profile; exports. What goes wrong: those actions are not in the file; Export says "Wrote". The import list shows the wire ("Button 3") and counts it ("Combat: 3 wires from the file"), and Import then REPLACES the target's working wires of that control with an input whose actions are missing (the root keeps a dangling `<action-id>`; the profile tolerates it until Save prunes it, `prune_for_save`). The user loses the wire on the target and nothing says why. Also the wire's line can name a destination of a dropped action ("-> vJoy 1 B1") because the labels walk keeps dropped actions (the code comment says this is Python's behaviour).
Fix: when export drops an action say so ("2 unfinished actions were left out: Play Sound on Button 3, ..."); leave the input out of `modes` when none of its actions is written (or mark the line "(unfinished, not exported)").
Tests miss: collect_wires tests (core/src/device_zip/tests.rs) compare to Python's JSON, which has the same behaviour.

### A5-7 GRIPE (with a safety side), CONFIRMED: paths and programs are carried as typed; the window never mentions them, and does not list action kinds
Files: gmap_write/play_sound.rs (`filename`), run_command.rs (`executable`, `arguments`), load_profile.rs (`load-profile`), all passed through as text. No validity rule checks that the file exists (validity.rs:128 "a file not found is a warning", only in the editor).
What happens: a Play Sound from `C:\Users\Anna\Sounds\gong.wav`, a Load Profile `D:\Profiles\combat.xml`, a Run Command `C:\Tools\light.exe -on` arrive exactly so; on the other PC they do nothing (sound, profile: logged at run) or fail. The window's wire list per mode shows only "Button 3", never "Run Command", "Play Sound" or "Load Profile", so the importer can't see what the file adds. A Run Command from a file someone else made starts any program the first time its button is pressed in a Run; the only check is the user's own eye on the profile afterwards. Text-to-Speech has no voice property (the voice is the service's option, text_to_speech.rs:4) so it carries fully.
Fix idea: in the preview list "Runs a program: <path>", "Plays a sound: <file> (not on this PC)", "Loads a profile: <file> (not found)", per mode, from the action blocks.

### A5-8 GRIPE (PLAUSIBLE), CONFIRMED in code: Change Mode targets are not created or checked, and not renamed by `match_modes`
Files: gmap_write/change_mode.rs (`target-mode` names carried as text); device_pack.rs:1419-1478 `match_modes` (renames the mode in the input blocks and the tree only, not `target-mode` inside `plan.actions`); `ensure_modes` :2034 (creates only the ticked wire modes).
User does: imports one mode ("Takeoff") whose button has Change Mode -> "Landing"; the profile has "landing" or no "Landing". What goes wrong: with "landing" the input is renamed to the profile's own look-alike mode but the action still says "Landing"; with no such mode nothing is created and nothing is said (the editor only warns when the action is opened). What the run does with an unknown mode name was not traced: PLAUSIBLE that the button does nothing; trace `change_mode.rs` `ChangeMode::process` to settle it.
Fix: take the target names into `match_modes`; list "Change Mode goes to Landing, which isn't in this profile" in the report.

### A5-9 GRIPE, CONFIRMED: the sentence describing a wire is written on the exporting PC and read as if it were true on the importing PC
Files: device_zip.rs:679-705 `vjoy_label` ("vJoy 2 X (no output module)", "(not claimed)" come from `env.vjoy_module_name` / `vjoy_allows` of the EXPORTING program), :1264 joins them, describe.rs:328 shows them unchanged.
What happens: "Axis 1 -> vJoy 2 X (no output module)" says the exporter had no vJoy 2 module. The same file brings the vJoy 2 module only if the exporter HAD one, so "(no output module)" is a fact about a PC the importer isn't on, next to a driver note from the importer's PC; the two can contradict. After the user moves vJoy 2 to vJoy 4 the line still says vJoy 2 (already known as a small point; the cause is that the text is stored, not computed from the actions on import). Only Map to vJoy and Map to Xbox appear in the text; every other action (merge axis, macro, key mapping, OSC, curve, ...) gives only "Axis 1" / "Button 3". A line is also built for a wire whose only actions were dropped (A5-6).
Fix: compute the sentence on import from `plan.actions` after `retarget_vjoy` and the importer's environment; add the action kinds ("+ Macro", "+ Send OSC").

### A5-10 FAILURE (PLAUSIBLE): an Xbox output put on another pad does not retarget the wires
Files: device_pack.rs:1585-1611 `vjoy_moves` (`vjoy_number` returns 0 for "Xbox 360 2", so no move), :1557 `retarget_vjoy` has no `xbox-device-id` case. If the importing user can choose another name in "Put it on" for an Xbox output (the output section has a `target` for every output, describe.rs:1099-1111), the Map to Xbox actions still send to the exported pad number. Unverified because the UI's rule for Xbox targets was not read; what would settle it: import the file with an Xbox 2 output and type "Xbox 360 1" as the target, then read `xbox-device-id` in the new wires.

### A5-11 GRIPE, CONFIRMED: report lines of the modes come in reverse order
device_pack.rs:2260-2264: `for mode in &plan.modes { notes.insert(0, "<mode>: n wires from the file.") }` puts the last ticked mode first and the first mode last, under the "Replaced the wires ..." line which lists the modes in the right order. Fix: insert at a running index or collect and reverse.

## Not faults, answers to the brief's list (what each reference does)

| Reference | Carried? | Flagged to the user? | On the other PC |
|---|---|---|---|
| Play Sound file | the path text only | no | silent: sound doesn't play (logged at run) |
| Text to Speech | all properties; there is no voice property | n/a | works |
| Send OSC target | id + name only, no target | no | refused at run, "no target named <hex id>" (A5-5); Default target works |
| Run Command program / folder | path text only | no | fails or runs a different program (A5-7) |
| Load Profile path | path text only | no | silent at press (A5-7) |
| Reference | never written (Python: always invalid) | n/a | n/a |
| Condition keyboard | key as scan code via the key table, exporter's layout normalised | no need | works |
| Condition joystick on a stick | the stick's id | no | wrong or dead device (A5-1) |
| Condition joystick on OSC input | uid, no row | no | "Neither" branch (A5-4) |
| Condition vJoy | vJoy number | no | not retargeted, module not carried (A5-2) |
| Condition Logical Device | uid + type/number | no | not created, never true (A5-3) |
| Condition Current Input | no reference | n/a | works |
| Merge Axis, Dual Axis Deadzone | two stick ids + axes (or Logical uid) | no | A5-1 / A5-3 |
| Macro: key, mouse, pause | self-contained | n/a | work |
| Macro: joystick step | stick id; all-zero id steps are dropped (as Python) | no | A5-1 |
| Macro: vJoy step | number | no | A5-2 |
| Macro: Logical Device / OSC step | uid | no | A5-3 / A5-4 |
| Change Mode | mode names | no | A5-8 |
| Map to vJoy | number retargeted | yes (moves, driver note) | works |
| Map to Xbox | pad + target | driver note only | A5-10 |
| Map to Logical Device | uid, can be created | yes (list + switch) | works |
| Wires on an input with several actions | all bindings of the input in one block, one line `A + B` | n/a | right |
| Own id when imported onto another device | not rewritten | no | A5-1 |

## Checked and right
- The registry has all 27 action plugins plus `root` (`gmap_write::TAGS` = 28; lib.rs `register_all` and plugin_table.rs list the same), each with a hook marked `DONE`; no type falls back to the XML-only `generic_action` in practice.
- Property sets of the writers equal what the run's readers take (play-sound `filename`/`volume`; run-command `executable`/`arguments`; load-profile; text-to-speech five properties; send-osc six; map-to-keyboard scan code + extended; macro eight step kinds, a step type it doesn't know is copied as is).
- Unfinished rules match the save (a bad action is dropped in both); Reference is never written; Map to Xbox is rebuilt as `_to_xml` does (bad pad/target become 1/A, as Python).
- Container lists are written in `get_actions()` order, children walked once per input, shared children not duplicated; ids that clash with the profile are swapped before and after (`action_id_moves`, `remap_action_ids`), including OSC feedback rows (`feedback_moved`).
- A root or leaf with a child id missing from the library is tolerated at load and removed at Save (`prune_for_save`), so a dangling id from A5-6 does not corrupt the profile. A root whose child is missing from the library would be dropped and make `parse_input` fail ("links to an invalid library item", profile_model/mod.rs:731), i.e. no wires written at all; I found no way to reach that state from the open profile (the library holds every action an input uses), so I list it only as a thing to test with a hand-made profile.
- OSC input blocks are resolved by permanent id and left out with a named note when OSC's file lacks them; Logical Device creation for Map to Logical Device undoes on failure; vJoy moves for Map to vJoy are applied before the swap of ids.

## Not checked
Run behaviour for the PLAUSIBLE points (A5-3 effect, A5-8, A5-10) was not traced; no program was started.
