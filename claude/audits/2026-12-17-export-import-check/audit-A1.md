# Audit A1: the import core (2.0.3), 2026-12-17
Area: native/crates/core/src/device_pack.rs (merge_module, apply_wires, write_module, write_pictures, changes_nothing, action_id_moves, vjoy_moves, retarget_vjoy, apply_zip_steps), device_pack/new_device.rs, device_pack/undo.rs. Read only; nothing run. Times: start 10:51, end about 11:05.
Paths below are under native/crates/ unless noted. "Spec" = claude/program-map/08-history-pack-automap.md.

## Findings, worst first

### A1-1 FAILURE, CONFIRMED: vJoy moves leave vJoy numbers in Macro steps and vJoy Conditions
core/src/device_pack.rs:1547-1581 (`retarget_vjoy`). It rewrites only `property vjoy-device-id` of actions of type `map-to-vjoy`.
- User: imports a file with an output put on another vJoy (S70: "An output put on another vJoy should take its wires with it"), for example vJoy 1 to vJoy 2.
- Wrong: an action that sends to vJoy from inside a Macro (a `vjoy` step with `vjoy-id`, actions/src/macro_action.rs:310-316) or tests a vJoy input (Condition of type vJoy with `vjoy-id`, actions/src/condition.rs:462) keeps the old number. The Map to vJoy actions go to vJoy 2 while the macro still presses vJoy 1 and the condition still reads vJoy 1. Nothing is said.
- Same blind spot in two more places: `needs()` (device_pack/describe.rs:834-855, used for the driver notes) and Export's list of outputs (device_zip.rs:1257, `map-to-vjoy` only). So a vJoy used only by a macro step or a condition never becomes an output module in the file, and its numbers are not offered for moving.
- Spec: S70. Fix idea: one helper that lists every place an action names a vJoy (map-to-vjoy property, macro `vjoy` step attribute, vJoy condition `vjoy-id`); use it in retarget, needs and Export. Tests miss it: every vJoy-move test builds Map to vJoy actions only (device_pack/tests.rs).

### A1-2 FAILURE, CONFIRMED: actions that name a device by id do not follow the target
core/src/device_pack.rs:2101-2300 (`apply_wires`); no code rewrites `<device-id>` inside action XML (only `add_inputs` sets the input's own device id, profile_model/mod.rs:2221).
- User: imports a file onto a twin, a different stick or onto a new PC (the file's `exportedGuid` differs from the target).
- Wrong: a Condition with a joystick state (`<input><device-id>` of the exporting stick, condition.rs:425-450), the typical "hold button 1 of this same stick" shift condition, keeps the old stick's id. It never becomes true on the target. A Macro joystick step has the same shape.
- Not verified: how the profile's Joystick condition is shown in the window (could show "device not found"). What would settle it: import a file with a self-referencing condition onto a twin and open the action.
- Fix idea: in `apply_wires` replace `exportedGuid` with the target's id inside the action text (a swap like `swap_ids`), and say it in the notes. Tests miss it: all wire tests import onto the same guid as the file.

### A1-3 FAILURE, CONFIRMED: Output module merge error after earlier writes leaves everything half done, not restorable
core/src/device_pack.rs:3473-3484 (`Err(e) => return ApplyOutcome::fail(e)` in the outputs loop). By then the main module, its pictures and earlier outputs were written (3371-3410) and are in `files`, but the early return throws `files` away and does not call `put_back`.
- Trigger: `merge_module` returns Err only from `copy_names_onto_nodes` (2366-2412, 2725), when a chip's `hwId` is not a number (`py_int_strict`), in the output's own nodes or in the existing output file's. Rare, but the result is a "failed" import with files changed and no Restore Import. In `import_as_new` (new_device.rs:358-363) the cleanup then only puts back `made.written` (empty) and `remove_made_dir` keeps the folder because module.json is in it: an orphan device folder.
- For the main module the same Err happens before any write (3359-3370), so it is safe there. Fix idea: collect the merges of all outputs first (like the main one), write after; or `put_back(&files)` before returning.

### A1-4 FAILURE, CONFIRMED: failed wires step leaves Created OSC rows and partly created modes
core/src/device_pack.rs:2179-2196 (osc rows created), 2206-2217 (`ensure_modes` Err), 2239-2250 (`add_inputs` Err).
- Both failure branches undo Logical inputs (`logical_remove`) and, for add_inputs, the created modes, but never delete `created_osc` rows (no `osc_delete`), and the Err of `ensure_modes` loses its local `created` list, so modes made before the error stay in the profile. The comment says "All or nothing; ... put back as they were".
- Trigger is rare (a bad input block that passes `wires_problem`, a duplicate action id after swap). Effect: OSC rows exist in memory (and are saved by the next OSC save), no Restore Import entry for them. Spec S79 ("undo everything it did").
- Fix idea: one `created_osc` and `created_modes` shared by all failure branches (a small guard struct that undoes in `Drop`/one function).

### A1-5 FAILURE, CONFIRMED (cause of known fault 10): Restore Import compares the profile by file path
app/src/pack_owners.rs:115-120 gives the token `profile_path().display()`; undo.rs:245 compares `token == record.profile_token`.
- Save As changes the path, so the wires are not put back ("Another profile is open now", undo.rs:304). Wider reach: (a) a profile never saved has token "" and so does any other unsaved profile, so Restore Import then puts the old inputs into a different profile; (b) the same file reloaded from disk (a new model, changes discarded) matches, so `put_inputs_back` writes into a profile that has none of the import. (c) Open the same file by another spelling (case, short path) gives a mismatch.
- Fix idea: a profile identity number made at load/new (kept over Save As), not the path. `refuse_edit` check at undo.rs:200 uses the same token.

### A1-6 FAILURE, CONFIRMED: Restore Import is silently partial when putting inputs back fails
core/src/device_pack.rs:2333 (`let _ = profile.put_input(...)` in `put_inputs_back`), undo.rs:261 (`let _ = profile.delete_mode`), undo.rs:226-237 only reports files. `put_input` can refuse (the mode is gone: handled; the kept copy can't be read: profile_model/mod.rs:2121 `check_snapshot`). The result still says "Restored the device as it was before the import." and the record is already taken (`self.last.take()`, 219), so it can't be tried again.
- Fix idea: return and report the failed keys; keep the record when the profile part failed.

### A1-7 FAILURE, CONFIRMED: Restore Import after a device folder rename restores into the old path
undo.rs:22-31, 226-237: `files` and `written` hold absolute paths of the time of the import. After a device rename (03 S131 renames the folder) the old path no longer exists: `changed_since_import` sees "changed" (bytes None vs Some) and asks; "Restore anyway" then writes the old bytes at the old path (`store.replace(.., force)`), which can create a stray folder with module.json, and a delete does nothing; the renamed folder keeps the imported file. PLAUSIBLE only in what `write_file` does for a missing parent (not read); the stale paths are confirmed. Spec S84a only asks about changed files.
- Fix idea: record by device key and file name, resolve the folder at Restore time; or end Restore Import on a rename (as opening another file does, S82).

### A1-8 FAILURE, CONFIRMED: folder made by "Onto an existing device" stays after Restore Import
device_pack.rs:3371-3375 and 3487-3490 call `ensure_device_dir` (module_folders.rs:107-150 makes the folder and device.json); only `import_as_new` puts the made folder in the undo record (new_device.rs:366, `dirs`). For a stick with no folder yet (and for output modules such as vJoy 2 with no folder), Restore deletes module.json and pictures but leaves folder + device.json, so the device now "has a folder" and the next import offers Onto an existing instead of As a new device (S59a). Fix idea: have `ensure_device_dir` report "made" and add it to `dirs` in every path.

### A1-9 FAILURE, CONFIRMED: Calibration is dropped silently when its axis is not claimed
device_pack.rs:2580-2605: `if !axes.contains(&number) { continue; }` with no note, where `axes` is the target's own claim plus the checked ones. Ticking Calibration without Checked controls (or on a target that lacks the axis, left out by `limits`) writes `"calibration": {}` and reports "Saved ..." with no mention. Names and View do give a note (2573-2577, 2630-2643). Spec S66/S67 want left-out controls "said". Fix idea: count the skipped axes and note them like the names.

### A1-10 FAILURE, PLAUSIBLE: Map chips of controls the device doesn't have are imported
device_pack.rs:2656-2728. `limits` thin out checks (2483-2523) and wires (plan_wires 1909-1927) but not `incoming_nodes` or the `groups`/`layout` object (2647-2651). On a smaller stick the map gets chips for Button 40 that has no claim. May be intended (the picture is the point). Settle: ask the user; S66 names "checks and wires" only.

### A1-11 FAILURE, CONFIRMED (wider reach of known fault 4): claim.keys AND claim.keysChosen are never merged
merge_module 2466-2531 sets buttons/axes/hats only. `keys` keeps the target's list and `claim.keysChosen` (modules.rs:186, set by driver_input_window.rs:893-895) is not carried either. Names of keys ARE written (2567-2572, KEY_NAME) whenever Names is ticked, so a file with key names and no key claim leaves names of keys the target does not claim, and `in.names` is offered for a keyboard file with only key names (1175-1177) while `in.checks` is not (1156). Fix idea: `in.checks` covers keys and keysChosen with the same union rule.

### A1-12 FAILURE, PLAUSIBLE: Names and Map chips can disagree
device_pack.rs:2725: `copy_names_onto_nodes` runs only when both Names and Map are ticked. Map ticked, Names not: the file's own `friendly` labels on the incoming chips (still inside `incoming_nodes`) arrive anyway. Names ticked, Map not: existing chips keep their old labels. Settle: import a file with named chips with Names unticked.

### A1-13 FAILURE, PLAUSIBLE (exact cause of known fault 8): "Import Ignored" is false on the first import because the merge normalizes the file
`module_matches` (3039-3091) compares bytes. `merge_module` on an unchanged module still adds `boundName`/`boundGuidLocal` (2457-2460, whenever the guid is known; the spec's device folders have no bound keys, 03 D-03-DEVICE-FOLDERS), empty `claim.keys`/`friendly` (2466-2470), `calibration: {}` (2603), and rewrites the claim lists sorted (2529-2531) and the key order. Any module file the program did not write in this form differs once; after the import it is in that form and the second comparison is equal. Settle: diff module.json before and after the first import of an unchanged file. Fix idea: compare the parsed documents after removing keys the import adds, or do not add them when absent.
- Also S116 stays false when the wires need Logical or OSC inputs, even with "Create missing" off (2914): `plan.missing_logical`/`missing_osc` make it "would change", though nothing would be created. GRIPE.

### A1-14 FAILURE, PLAUSIBLE: Two outputs onto the same vJoy are not refused
`vjoy_moves` (1585-1612) only ignores old == new. Move vJoy 1 to vJoy 2 while vJoy 2's own output stays on 2 (or two outputs onto vJoy 3): both sets of wires land on the same vJoy buttons and the module claims merge. No note. I found no guard in the window code of this area; settle by trying it in the window. Swaps (1 to 2 and 2 to 1) and chains (1 to 2, 2 to 3) are right: `retarget_vjoy` changes each number once per property, and each output file is merged and written separately.

### A1-15 FAILURE, PLAUSIBLE: output that could not be written still gets wires moved onto it
device_pack.rs:3507-3515 notes the failure and goes on; 3519-3531 applies `moves` anyway. The wires then point at a vJoy whose module was not written (no claims). Fix idea: drop that move, or refuse the wires.

### A1-16 GRIPE, CONFIRMED: shared actions are copied when the file is imported in parts
`action_id_moves` (1982-2030): an id already in the profile and still used by a kept input gets a new id. Importing mode A and then mode B of a file whose inputs share one action leaves two independent actions. Within one import sharing stays (same swap for all blocks). Spec S69 says shared actions stay; ambiguous here.

### A1-17 GRIPE, PLAUSIBLE: same picture name replaces the target's picture for every chip that uses it
`picture_targets` (3161-3205) writes `pictures/<name>`; two different pictures with one file name: the target's copy is archived (S73) but every other chip using the name now shows the new picture. Settle by importing a file with a picture named like one the target already uses.

### A1-18 GRIPE, PLAUSIBLE: an OSC file without a "targets" or "feedback" key leaves the target's rows
2752-2757: only keys the file has are copied (OSC_KEYS). A file made after the user removed all feedback rows may have no key. Settle: look at what `osc_files` writes for empty lists (osc_files.rs:34-37).

### A1-19 GRIPE, CONFIRMED: after a partly failed import the message says OK with wires missing
device_pack.rs:3542-3553: when files were written but the wires step failed, the outcome is `ok: true`, report holds "The wires were not written". The window may show success styling. Not a data loss (Restore covers the files). Spec S79 is about the wires only.

### A1-20 PLAUSIBLE (twin): name-only target picks one twin
`guid_by_name(name, "")` (1735-1743) takes `match_known_device(name, "")`. changes_nothing's own comment (2912) says the window names a device by name alone when not opened from a card. With two sticks of one name the file may land on either. Settle: check what the window sends as `targetGuid` for the picked row (ui/src/device_pack_window.rs:728, target_guid_of).

## Checked and right
- merge_module: checked controls are added to the target's (Q3); limits cut checks, names and view notes; Output View meters/pads noted; groups, view, ui mapview/print keys replaced as a unit; Logical/OSC keys only for those module kinds; unknown keys of the target are kept; `pack` removed.
- Writes: pictures first, then module, `put_back` of earlier writes on failure for the main module and per output; backups go in `imported/` and are not part of Restore by design; backup of the module made before the write; `store.replace` with force on put-back.
- action_id_moves: ids the profile holds that stay in use get a new id everywhere in actions, inputs and feedback rows (`swap_ids`, `feedback_moved`); ids only in the replaced inputs are reused; `add_inputs(remap=true)` finds nothing more to do after that.
- vJoy moves: swap and chain are right for Map to vJoy actions (single pass).
- Logical Device inputs: created with the file's uid, renumbered when taken (wires follow by uid); removed again on a later failure; Restore keeps ones that got actions.
- Restore: restores replaced inputs in the renamed mode, deletes created empty modes, files in reverse order, asks about changed files; the Run check (S49) comes before any change.
- Page size keys (`space`, `pageW`, `pageH`, `photoWell`) are not merged, but the editor stamps constants (hardware.rs:43), so nothing is lost.
- `import_as_new` refuses a device that already has a module file, and removes the folder it made when the apply fails.
