# 04 — Builders, Undo/History, tool markers, press-to-capture, Condition data

Agent BUILD, 2026-12-05, 19:27–19:29. Read-only code study for plan 2
(`claude/plans/axis-sensitivity-plan-2.md`): a Sensitivity window that writes
Condition + Axis Sensitivity actions into an axis binding (keeping the
existing outputs), reads them back, and has a "Press…" box for a stick
button or a key.

**VERIFIED** = read in the code at the line given. **UNVERIFIED** = an
inference not run or tested.

---

## 1. How the Auto Mapping Tool makes actions

| Step | Where | What |
|---|---|---|
| Find or make the input | `gremlin/auto_mapping_tool.py:152-158` | `profile.get_input_item(guid, input_type, id, mode, create_if_missing=True)` (`gremlin/profile.py:1790`) |
| Make the action | `gremlin/auto_mapping_tool.py:296-300` | `physical_input.library.create(MapToVjoyData.name, input_type, item=physical_input)` — `Library.create` (`gremlin/profile.py:631-663`) is documented as "the only way one is added"; it calls `note_edit()`, builds via `cls.create(DataCreationMode.Create, behavior)` and `add_action`. Returns None when the plugin's `can_create()` is false. |
| Set its fields | `auto_mapping_tool.py:303-305` | plain attribute sets on the data object (`AbstractActionData` is `EditNoted`, so each change notes an edit: `gremlin/base_classes.py:129-136`, `gremlin/edits.py:31-52`) |
| New binding | `auto_mapping_tool.py:306` | `InputItem.add_item_binding()` (`profile.py:2164-2172`): creates a Root action through the library, appends an `InputItemBinding`, `note_edit()` |
| Put the action in | `auto_mapping_tool.py:307` | `binding.root_action.insert_action(vjoy_action, "children")` (`base_classes.py:418-455`, calls `note_edit()`) |
| Overwrite | `auto_mapping_tool.py:160-168` | `item.action_sequences.clear()` then `profile.library.release(roots)` (`profile.py:943`) |
| Tell the UI | `gremlin/ui/tools.py:51-53` | after the run: `signal.profileChanged`, `signal.reloadCurrentInputItem`, `signal.configChanged` |

"Mark the profile changed": there is no separate dirty flag. The title's
"*" follows `gremlin/edits.py` (`note_edit()` / `edit_count()`), and every
library/binding call above already calls `note_edit()` (VERIFIED). Save
then compares exactly (`edits.py:7-11`).

**Taking back what the Auto Mapping Tool made** (VERIFIED): there is no
Undo for it. Spec 08 **S97** (`claude/program-map/08-history-pack-automap.md:325`):
"The new actions should be in memory only; to undo, load the profile again
without saving." The result text says the same
(`auto_mapping_tool.py:62-65`, `NOT_SAVED_NOTE`), and Help
(`qml/help/tools.js:109`): "To take them back, load the profile again
without saving." It does not make a Device Bindings Undo step, and it keeps
no list of what it made beyond `_created_mappings` for its report
(`auto_mapping_tool.py:75, 308, 313-316`).

For the Sensitivity window this pattern (library.create → add or reuse a
binding → insert_action) is the building API to reuse; the Auto Mapping
Tool's "no undo" approach is **not** a good model for a window the user
edits repeatedly (see 2).

## 2. Undo/Redo and History for profile edits

### 2a. `gremlin/edits.py` is not Undo (VERIFIED)

`note_edit()` (`edits.py:21-24`) only counts edits so the title's "*" knows
something may have changed. It records nothing to put back.

### 2b. The Device Bindings page's Undo (VERIFIED)

- Owner: `ControlLayoutModel` (`gremlin/ui/control_layout.py`), subclass
  `HardwareLayoutModel` (`gremlin/ui/hardware_layout.py`), QML
  `qml/DeviceBindingsPage.qml:57-70` (Ctrl+Z / Ctrl+Y) and the `UndoBar` in
  `qml/ControlFindBar.qml:176-191`. Spec map: 05 row at
  `claude/program-map/05-actions-editors.md:103` (S36, S127).
- One step = `_apply(fn, label)` (`control_layout.py:637-659`): runs
  `fn()`, which returns "links"; 50 steps kept; Redo cleared; `_changed()`
  rebuilds rows. Refused while the profile runs (`_refused`,
  `control_layout.py:629-635` → `binding_catalog.editing_locked()`,
  `gremlin/ui/binding_catalog.py:232-236`).
- An action edit is a link `{"op": "input", "key": (device_id,
  input_type, input_id, mode), "before": snapshot, "after": snapshot}`,
  where a snapshot is `profile.library.snapshot(item)` — the input and its
  whole action tree as XML (`profile.py:1033-1059`). Undo/Redo call
  `profile.library.restore(key, side)` (`control_layout.py:672-701`,
  `profile.py:1061+`), which **replaces that input's actions** with the
  snapshot (checked first with `check_only`, so a bad copy changes nothing).
- Ready-made helper: `_set_sequences(real, change, label)`
  (`control_layout.py:1428-1451`) — snapshot before, run `change()`,
  snapshot after, one `_apply` step. `commitPane` uses it with the label
  "Edit actions of <input>" (`control_layout.py:1491-1496`);
  `deleteActions` builds the same link by hand
  (`hardware_layout.py:799-824`). `HardwareLayoutModel.commitPane` then
  emits `signal.inputItemChanged` (`hardware_layout.py:841-851`), and the
  base emits `signal.actionsChanged` (`control_layout.py:1517`).
- Undo waits while an action pane is open (`_undo_waits`,
  `hardware_layout.py:696-698`); changing device clears all steps (S127,
  `hardware_layout.py:727-731`).

**What a programmatic multi-action write must do to be one Undo step**
(VERIFIED from the above): run every change (create Condition, create the
Axis Sensitivity actions, move the existing outputs, insert) inside **one**
`change()` passed to `HardwareLayoutModel._set_sequences(real, change,
label)` (or one `_apply` with one `"op": "input"` link for that input), on
the model the Device Bindings page shows. Then emit
`signal.inputItemChanged` / `signal.actionsChanged` as `commitPane` does.
Each individual library/binding call still calls `note_edit()` itself; no
extra call is needed for the "*".

Risk (UNVERIFIED, inferred from `restore()` replacing the whole input): if
the window wrote to the profile **outside** that model's `_apply`, an
older Undo step on the same axis would put back its own snapshot and wipe
the window's actions without notice. So the window's Save should go
through the page model, not straight to the profile like
`gremlin/binding_edit.py` (Search's fixes keep their own `Undo` record
instead: `binding_edit.py:47-66, 336-415`).

A blocking point to check before building (UNVERIFIED): Save while the same
input's pane is open — `_pane_on(parent_key)` refuses Delete
(`hardware_layout.py:793-797`), and `commitPane` reports `DraftOutdated` if
the input changed under an open pane (`control_layout.py:1497-1505`). The
window should refuse or close the pane first.

### 2c. History (Tools › History) for profile edits (VERIFIED)

Profile History is written **on save only**, not per edit:
`history_profile.record_save` (`gremlin/history_profile.py:226-258`) is
called from `profile.py:1729` and `library_profiles.py:336`. It compares
the saved XML with the last load/save and writes one entry per changed
input plus a "Saved <file> (N inputs)" entry. Inputs are compared by what
their actions are, not by ids (`history_profile.py:5-16`).

So a window write needs **no** History call: after File › Save, the axis
shows up as one changed-input entry. `history.made_by(who)`
(`gremlin/history.py:76-100`) marks entries "(by API)" etc., but it marks
entries recorded on that thread; it is not used for UI tools and would not
apply at save time (UNVERIFIED whether a "(by Sensitivity)" mark would
survive to the save; the mark is per thread inside the context manager).

## 3. Code that tags actions made by a tool (VERIFIED)

- **None exists.** No action, binding or library entry carries a "made by
  tool X" marker. Searched `gremlin/profile.py`, `gremlin/base_classes.py`,
  `action_plugins/` for made-by / marker / generated: only comments
  (`action_plugins/map_to_logical_device/__init__.py:157`).
- What a window can read back with today's data:
  - `action.tag` — the plugin's fixed type, e.g. `"condition"`
    (`action_plugins/condition/__init__.py:316`), `"response-curve"`
    (`action_plugins/response_curve/__init__.py:547`). Axis Sensitivity
    would get its own tag.
  - `action.action_label` — every action has one, default the plugin name
    (`base_classes.py:159, 186-197, 239-244`), saved as `action-label`
    (`base_classes.py:263-264, 304`), shown and **editable by the user**
    in the action header (`qml/ActionNode.qml:193-197`). Usable as a soft
    marker ("Normal", "Precision") but the user can rename it.
  - Shape: Root → children; Condition has `conditions`, `true_actions`,
    `false_actions` (`condition/__init__.py:330-336`, selectors
    `"true"`/`"false"` at 412-425).
- So "its own pieces" can only be recognised by **shape** (Root children =
  [Axis Sensitivity, outputs…] or [Condition{true:[Axis Sensitivity],
  false:[Axis Sensitivity]}, outputs…]) plus optionally the labels. A
  dedicated marker would be a new field (a spec decision; not proposed
  here).

## 4. Existing "press to capture" UIs

| UI | Where | Captures | Reusable for button-or-key? |
|---|---|---|---|
| `InputListener` (Condition's Record) | `qml/InputListener.qml` (popup "Waiting for user input. Hold ESC to abort.", `:136`); used in `action_plugins/condition/ConditionAction.qml:206-214` (`eventTypes: ["axis","button","hat"]`) and `:251-260` (`["key"]`), `multipleInputs: true` | events → `callback(inputs)` | Yes (VERIFIED by reading): it is generic; the model accepts any mix of event types |
| Map to Keyboard | `action_plugins/map_to_keyboard/MapToKeyboardAction.qml:38-44` | same `InputListener`, `["key"]`, multiple | same component |
| Keyboard page Add Key… | `qml/KeyboardPage.qml:492-519`: its own `Popup` ("Press the key to add. Hold Esc to stop.") driving an `InputListenerModel` made with `{eventTypes: ["key"], multipleInputs: false}` | one key | Yes — the same model, own popup text |
| Wake PC (Screen Saver Mode) | `gremlin/ui/screen_saver_mode_model.py:2142-2167` → `manager.set_press_listener` / `start_detection` | which **device** was pressed (ticks a device) | No: device level, not a single input |

The shared engine is `InputListenerModel` (`gremlin/ui/util.py:59-275`,
VERIFIED):
- `eventTypes` takes the strings `"axis"`, `"button"`, `"hat"`, `"key"`,
  `"mouse"` (`util.py:277-287`; names in `gremlin/types.py:51-63`).
  `["button", "key"]` listens to both.
- `multipleInputs: false`: a joystick button and any key other than Esc
  end listening on their **press** (`_kb_event_cb` sends non-Esc keys to
  `_process_button`, `util.py:259-260, 160-174`); Esc itself is only taken
  on release, and only when keys are listened for (`util.py:247-258`).
- Esc held 1 s cancels and emits `[]` (`util.py:228-241`).
- Ignores synthetic events, the Logical Device, virtual devices and the
  program's own vJoy/Xbox outputs (`util.py:195-210`); holds input
  highlighting off while listening (`util.py:212-214`).
- It accepts a press from **any** physical device, not only the stick whose
  axis is being edited (VERIFIED: no device filter in `_joy_event_cb`).
  Plan 2 says "any stick button", which matches.
- Result: a list of `gremlin.types.Event` (`event_type`, `identifier`,
  `device_guid`, …; `gremlin/types.py:759-798`); for a key, `identifier`
  is `(scan_code, is_extended)`.

Recommendation for the Press… box (UNVERIFIED, design only): an
`InputListenerModel` with `eventTypes: ["button", "key"]`,
`multipleInputs: false`, in a popup like the Keyboard page's, then hand the
one `Event` to the Condition (section 5).

## 5. Building Condition data in code (VERIFIED)

`ConditionData` (`action_plugins/condition/__init__.py:313-336`): fields
`logical_operator` (default `LogicalOperator.All`), `conditions` (list),
`true_actions`, `false_actions`; `input_types` include `JoystickAxis`
(`:322-327`); `ActivateOnBoth`. Make it with
`library.create("Condition", InputType.JoystickAxis, item=...)`.

Conditions are QObjects (`AbstractCondition(EditNoted, QtCore.QObject)`,
`condition/condition.py:94-113`), parent optional. Adding one in the editor:
`ConditionModel.addCondition` (`condition/__init__.py:217-261`) constructs
`ca.JoystickCondition(self)` / `ca.KeyboardCondition(self)`, appends to
`data.conditions`, `note_edit()`.

**JoystickCondition** (`condition/condition.py:569-845`):
- `State(device_uuid, input_type, input_id, osc_uid=None)` (`:576-598`).
- Set from a capture: `updateFromUserInput([Event])` (`:776-801`) — creates
  the comparator for the event's type (`_create_comparator`, `:276-291`:
  button → `PressedComparator`) and the states from `evt.device_guid`,
  `evt.event_type`, `evt.identifier`.
- `PressedComparator(is_pressed=True)` (`condition/comparator.py:220-234`):
  a new one checks Pressed (05 S116) — i.e. "while held".
- Saved as `<condition><condition-type>…<comparator>…<input>
  device-guid, input-type, input-id[, osc-uid]` (`:755-774`).
- An unplugged stick makes the check false (`:719-727`, 05 S146), so the
  FALSE list (Normal) runs.

**KeyboardCondition** (`condition/condition.py:469-556`):
- `State(scan_code, is_extended)` (`:477-484`); reads `inputs.key_pressed`.
- `updateFromUserInput([Event])` (`:526-551`) requires `InputType.Keyboard`
  events, makes a `PressedComparator` if none, states from
  `evt.identifier[0], evt.identifier[1]`.
- Saved as `<input> scan-code, is-extended` (`:513-524`).

So a window can build the whole Condition from one captured `Event`:
choose `JoystickCondition()` or `KeyboardCondition()` by
`event.event_type`, call `updateFromUserInput([event])`, append to
`condition_data.conditions`; then
`condition_data.insert_action(normal, "false")`,
`insert_action(precision, "true")`. Only `is_valid()` conditions are
written to XML (`condition/__init__.py:390-391`), so a condition without a
captured input is silently dropped on save (VERIFIED) — the window must not
Save Precision on without a button.

Reading back: `condition_data.conditions[0]` is a `JoystickCondition` /
`KeyboardCondition`; its `_states[0]` holds `device_uuid, input_type,
input_id` or `key`; the QML property `states` gives display names
(`condition.py:189-196`). There is no public getter for the raw state
beyond `_states` (VERIFIED) — a small read helper would be needed.

## Summary for the planner

1. Build with `Library.create` + `add_item_binding` / `insert_action`, as
   the Auto Mapping Tool does; the "*" follows automatically.
2. One Undo step: do the whole write inside one
   `HardwareLayoutModel._set_sequences(real, change, label)` on the page's
   model; History needs nothing (it records at File › Save).
3. No tool marker exists; recognise the window's pieces by shape, labels as
   a soft hint.
4. Reuse `InputListenerModel` with `["button", "key"]`, single input; Wake
   PC's detection is device-level and not reusable.
5. Condition from one `Event` via `JoystickCondition` /
   `KeyboardCondition.updateFromUserInput`; a new `PressedComparator`
   already means "while held".
