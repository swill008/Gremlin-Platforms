# 02 — Action plugins, storage, Reference and what enumerates plugins

Read-only code study for plan 2 (`claude/plans/axis-sensitivity-plan-2.md`),
2026-12-05, agent ACTIONS. Branch `feature/steam-controller`. Labels:
**VERIFIED** = read in the code at the line given; **UNVERIFIED** = inferred,
not read or not run. Nothing was run; no program, test or spec file changed.

## 1. How an action plugin is defined and registered

### Discovery and registration (gremlin/plugin_manager.py)

- VERIFIED. `PluginManager.__init__` (46-70) scans `action_plugins/` (core)
  then the user plugin folder; `_discover_plugins` (156-236) imports every
  `action_plugins/<folder>/__init__.py` (171), and registers the module's
  module-level `create` (199-202). A new plugin needs only a folder with an
  `__init__.py` ending in `create = <DataClass>`: no central list to edit.
- VERIFIED. A core plugin that fails to import stops start-up (189-192, 235;
  spec 05 S1). `_check_plugin` (238-289) refuses an empty `tag`/`name`, a
  non-class `model`, `input_types` outside `ACTION_INPUT_TYPES` (38-43: axis,
  button, hat, key), and a clash of tag, name or model class name with an
  earlier plugin.
- VERIFIED. The model class is registered as a QML type in module
  `Gremlin.ActionPlugins` under its own class name (`qmlRegisterType`,
  209-221; `QML_MODULE` 34). The editor QML imports it
  (`AxisDeltaAction.qml:10`, `property AxisDeltaModel action` :19).
- VERIFIED. Lookup tables: `_type_to_action_map` from each plugin's
  `input_types` (140-148), `_name_to_type_map`/`_tag_to_type_map` (150-154).
  `type_action_map` filters by `can_create()` (92-95); `tag_map` (98-104) is
  what loading uses; `get_class(name)` (106-117) is what `Library.create` uses.

### The three classes (example: Response Curve, the closest model for a value-shaping axis action)

`action_plugins/response_curve/__init__.py` (VERIFIED):

- **Data** `ResponseCurveData(AbstractActionData)` (542-683): class fields
  `version = 1`, `name = "Response Curve"`, `tag = "response-curve"`,
  `icon = ""` (Bootstrap Icons code point), `functor`, `model`,
  `properties = (ActionProperty.ActivateDisabled,)`,
  `input_types = (InputType.JoystickAxis,)` (545-554). Implements
  `references()` returning `()` (564-566, "it points at nothing"),
  `_from_xml` (569-600), `_to_xml` (602-663), `user_feedback` (`[]`),
  `_valid_selectors` (`[]`, no containers), `_get_container` (raises),
  `_handle_behavior_change` (no-op). Module ends `create = ResponseCurveData` (683).
- **Functor** `ResponseCurveFunctor(AbstractFunctor)` (70-91): `__call__`
  reads `value.current`, applies deadzone then curve, and **writes
  `value.current` in place** (90). It does not call children.
- **Model** `ResponseCurveModel(ActionModel)` (245-540): `_qml_path_impl`
  returns `file:///` + `QtCore.QFile("core_plugins:response_curve/ResponseCurveAction.qml").fileName()`
  (277-283); `_action_behavior` returns the parent's behaviour (285-288).
  Values are exposed as `QtCore.Property` with a notify signal.

Smaller example, `action_plugins/axis_delta/__init__.py` (VERIFIED): Data
125-209 (same fields, 126-135), Model 90-122 with one property
`changeThreshold` (`QtCore.Property(float, fget, fset, notify=changed)`,
120-122; the setter writes `self._data.change_threshold` and emits). Its
default comes from an Options entry registered at import (214-223,
`Configuration().register("action", "axis-delta", "threshold", ...)`).
Editor `AxisDeltaAction.qml` (130 lines): `FloatSpinBox` bound to
`_root.action.changeThreshold`, writing back in `onValueModified` (36-46).

### Base classes (gremlin/base_classes.py, VERIFIED)

- `Value` (74-128): `raw` and `current`; `current` is settable. One `Value`
  object travels down the tree.
- `AbstractActionData` (131-560): required class fields 142-149;
  `__init__` sets `_id = uuid4()`, `_action_label = ""` and the activation
  mode from `properties` (151-172, `ActivateDisabled` → `Disallowed`).
  `create(DataCreationMode.Create)` sets `action_label = cls.name` (174-198).
  `from_xml` reads `action-label` and `activation-mode` then calls
  `_from_xml` (254-269); `to_xml` calls `_to_xml` then appends those two
  properties (271-318). Abstract methods: `_from_xml`, `_to_xml`,
  `user_feedback`, `references` (348-383). Optional `search_texts()` (385-388).
  It is `EditNoted`: setting an attribute notes a profile edit (133-136).
- `AbstractFunctor` (643-): `__init__` builds child functors for every
  selector, skipping unfinished actions (646-670); `_process_event` passes the
  **same** `value` object to every child (688-706).
- Plugin-writing guidance: `action_plugins/AGENTS.md` (51 lines).

### Run path of a shaped value (VERIFIED by reading, not run)

`RootFunctor.__call__` calls each child with the same `value`
(`action_plugins/root/__init__.py:45-52`). Condition's axis path passes the
same `value` to the chosen list (`action_plugins/condition/__init__.py:87,
117`). So an action that sets `value.current` changes what later siblings
see, including siblings after a Condition whose list set it. Map to vJoy
absolute axis writes `value.current` (`map_to_vjoy/__init__.py:104-105`);
**relative** mode passes both `event.value` and `value.current` (107-109) —
worth checking for a sensitivity action (UNVERIFIED which one it scales).

### Add Action menu (VERIFIED)

- `ActionModel.compatibleActions` (`gremlin/ui/action_model.py:236-273`)
  lists `type_action_map[behaviour]` minus Root, ordered by option
  `action/general/action-priorities`.
- `update_action_priorities` (`joystick_gremlin.py:1026-1050`) adds any new
  plugin to that list at start (shown, sorted by name after Map to vJoy,
  Macro, Response Curve) — automatic, spec 05 S7.
- Right-click headings come from `qml/action_kinds.js:10-17`; a name not
  listed falls under "Other" (`kindOf`, 27-29). **Must add** the new name as
  `"axis"` to appear under "Axis and Hat" (spec 05 S8).

## 2. Saving and loading in the profile XML

- VERIFIED. File layout (`Profile._xml_text`, `gremlin/profile.py:1762-1782`):
  `<profile version="16">`, `<inputs>`, settings, `<library>` (only actions
  an input uses: `library.to_xml(self.actions_in_use())`, 1781), modes.
- VERIFIED. Each action is one flat `<action id="<uuid>" type="<tag>">`
  (`util.create_action_node`, `gremlin/util.py:391-404`); children are
  listed by id under a named element of `<action-id>` entries
  (`util.create_action_ids` 605-619, `read_action_ids` 590-602; Axis Delta
  `positive-actions`/`negative-actions`, `axis_delta/__init__.py:156-182`).
  `action-label` and `activation-mode` properties are appended by the base
  class (`base_classes.py:300-313`).
- VERIFIED. Binding → root: `InputItemBinding.to_xml` writes
  `<action-configuration><root-action>uuid</root-action><behavior>…`
  (`profile.py:2205-2213`); `from_xml` looks the root up in the library
  (2194-2203). Every binding gets a hidden **Root** action
  (`InputItem.add_item_binding`, 2165-2172; `action_plugins/root/`).
- VERIFIED. Load: `Library.from_xml` (`profile.py:1270-1343`) reads
  `./library/action`, requires `id` and `type`, parses an action only when
  all its child ids are parsed (multi-pass, 1284-1322), via
  `_parse_xml_action` (1423-1442): `tag_map[type]()` then `from_xml`; an
  unknown tag becomes `UnknownActionData` and is kept (spec 05 S69).
- VERIFIED. Registration for XML: **nothing to register** beyond the
  plugin's `tag`; `tag_map` is built from discovered plugins.
- VERIFIED. Versions: profile `current_version = 16`, `readable_versions =
  (14, 15, 16)` (`profile.py:1546-1549`, check 1595-1607). The per-action
  `version = 1` class field is **not written or read anywhere** (no
  `.version` use on actions in `gremlin/` or `action_plugins/`); AGENTS.md
  says "currently always 1". A new action needs no profile version bump
  (UNVERIFIED as policy; follows from the code: an unknown tag is kept).
- VERIFIED. Save drops invalid actions (`Library.to_xml` writes only
  `is_valid()` ones, 1417-1420); `is_valid` = no Error in `user_feedback()`
  (`base_classes.py:320-331`).
- VERIFIED. Creation: `Library.create(name, behavior, item)` is the only way
  an action is added (`profile.py:631-662`), via `get_class(name)` and
  `cls.create(DataCreationMode.Create, behavior)`. A Sensitivity window would
  create actions through it (and through a Draft/commit, below, to keep Undo
  and "shared" rules) — UNVERIFIED design note.

## 3. Reference: sharing one action between bindings

- VERIFIED. `ReferenceData` (`action_plugins/reference/__init__.py:203-269`)
  is only a placeholder: always invalid (Error feedback, 238-245), writes an
  empty node (234-236), its functor does nothing (46-54).
- VERIFIED. Picking an action (`referenceAction`, 175-181) adopts the
  existing library action (same UUID, same object) and replaces the
  placeholder with it (`_replace_reference`, 192-196). **Duplicate**
  (183-190) uses `library.duplicate` → new ids for it and everything inside.
- VERIFIED. The pick list offers actions of the same behaviour, never
  Reference or Root, never an ancestor (no loops) (107-117), only those an
  input uses (`library.pick_list`, 123).
- VERIFIED. "One edit changes all": the two bindings' trees hold the same
  object, so in the profile file it is one `<action>` listed by id in both
  parents. In the editor pane each input is edited on a Draft copy;
  `Library.commit` (`profile.py:806-893`) copies the draft copy's state
  onto the original object (`vars(original).update(state)`, 849-852),
  keeping its id, so every input using it gets the edit (decision A1, spec
  05 S62/S63). `shared_with` (593-606) names the other inputs; the editor
  shows "Shared with …" (`ActionModel.sharedWith`, `action_model.py:450`;
  glossary line 94).
- VERIFIED. Merge Axis / Dual Axis Deadzone share by default through
  `ActionProperty.ReuseByDefault` in `Library.create` (`profile.py:653-658`).
  An Axis Sensitivity action should **not** set it (UNVERIFIED recommendation).

## 4. Checklist: everything that enumerates plugins

Fails automatically on a new plugin (guard tests) — VERIFIED:

- [ ] `test/unit/action_matrix/test_harness_smoke.py:36-38`
      `test_every_plugin_is_listed`: hard-coded `len(tags) == 27` ("26
      actions and Root") — **will fail; change to 28**.
- [ ] `test/unit/test_spec_hidden_imports.py:28-36`: every plugin folder
      must be in `hidden_imports` in `joystick_gremlin.spec` (list at ~36-64,
      e.g. `"action_plugins.axis_delta"` :36) — **add
      `action_plugins.<new_folder>`**.
- [ ] `test/unit/test_help_guide.py:304-314`
      `test_every_action_plugin_has_a_topic`: every plugin `name` must be a
      topic title in chapter `device-bindings-actions` — **add a topic** in
      `qml/help/device_bindings_actions.js` (pattern: Response Curve topic
      581-598; also add it to neighbours' `related`). Spec 05 S11.
- [ ] `test/unit/test_program_map_covers_files.py:91-100`: every
      `action_plugins/<folder>/` must be on the map — **add the folder to
      05 §2 "Plugin folders"** (pattern line 73).
- [ ] `test/unit/test_action_xml_round_trip.py:56-74`: every plugin folder
      is covered and the default action of every input type survives
      `_to_xml`/`_from_xml` byte-for-byte — passes automatically if
      `_to_xml` is deterministic.
- [ ] `test/unit/test_stage1_app_profile.py:243-246`: every folder is
      registered (automatic).
- [ ] `test/unit/test_core_plugins_paths.py:31`: every
      `core_plugins:<path>` string must exist with exact case.
- [ ] `test/unit/test_no_dead_qml.py:16`: every QML file must be referenced.
- [ ] `test/unit/test_glossary_words.py:78, 97`: plugin QML and
      `__init__.py` on-screen text must use glossary words.
- [ ] `test/unit/test_audit3_startup.py:300` (`core_qml_names`) and
      `test_qt_property_getters.py`, `test_qml_duplicate_properties.py`,
      `test_one_tooltip.py`, `test_colour_tokens.py`, `test_ui_scale.py`,
      `test_menus.py`, `test_run_scope_only.py`,
      `test_qml_factory_guard.py`, `test_model_close_slots.py`: scan all
      plugin files for style/structure rules (automatic, may flag the new
      code).
- [ ] `test/unit/test_batch3_c4.py:121-129`: names in `action_kinds.js`
      must be real plugin names (only fails if a name is added there without
      a plugin).
- [ ] `test/unit/test_final_05.py:155-166`: Add Action list after
      `update_action_priorities` equals all plugin names (automatic).

Hand-kept lists that do **not** fail but should get the new action — VERIFIED:

- [ ] `qml/action_kinds.js:13` — add `"Axis Sensitivity": "axis"`.
- [ ] `test/unit/test_catalog_actions.py:11-35` `_PLUGIN_TAGS` (feeds
      `test_summarize_covers_every_plugin_tag`, 104).
- [ ] `test/unit/action_matrix/test_matrix_axis.py:36-75, 171-247, 422-426`:
      axis-action matrix (`TAGS`, `FIELDS` per model property, setup and
      `_run_*` per tag; `test_the_six_actions_and_their_kinds` 439, which
      only checks its own subset).
- [ ] `test/unit/test_editor_widths.py:44` table (tag, name, QML stem,
      kind) — editor fits the pane at each UI scale.
- [ ] `gremlin/ui/binding_catalog.py`: `_WRAPPERS` (21-) not needed (not a
      container); `summarize_action` (82-125) falls to the default
      (`action_label`) — fine. `_TYPE_FILTERS` (36-44) need not change.
- [ ] `gremlin/action_analysis.py:19-34` — Health/feedback checks per tag
      (only Dual Axis Deadzone + Response Curve, Map to Mouse, vJoy). A
      possible new check ("two shaping actions on one axis") is optional;
      none required (UNVERIFIED need).
- [ ] `gremlin/ui/option.py:116-125` Options › Actions sections: add an
      entry only if the action registers a default option (Axis Delta does,
      122). `option.py:917` and `joystick_gremlin.py:1034` list the first
      three actions only.
- [ ] Search: driven by `references()` and `search_texts()`
      (`gremlin/usages.py:121-145`, `gremlin/search_index.py:53-60`). A
      shaping action returns `()` and no texts, so nothing to add;
      `test_search_plugins.py:551` checks a new action type shows in the
      index generically.
- [ ] Export / Library / Device Pack / History / Undo: all carry actions as
      XML through `to_xml`/`from_xml` generically (`Library.snapshot`
      `profile.py:1033-1059`; `restore` 1061-; Device Pack and import via
      `remap_action_ids` 364 and `library.from_xml` 1893-1903; History names
      an action by `tag_map[tag].name`, `gremlin/ui/history_model.py:226-232`).
      Nothing per-plugin to register (VERIFIED for the code read; a
      carry-through test is still worth adding).
- [ ] Spec page `claude/program-map/05-actions-editors.md`: §2 Plugin
      folders (60-92, e.g. line 73), §3 Options defaults table (123) if it
      has an option, the "Axis and hat tools" table (146-153: Action,
      Inputs, At Run, Options, Editor QML, Saves), §8 statements (new
      S-numbers, and S8 headings), §10 gaps, §11 tests (655), README counts.
      Also 01 S53 if Add Action defaults change. **Change control: spec
      edits need the user's approval first.**
- [ ] `claude/glossary.md`: no entry for Response Curve or Axis Delta
      exists; new on-screen words (Axis Sensitivity, Curvature, Output
      range, Shape around, Centre/One end, Sensitivity…, Precision mode,
      Precision button, Press…) need rows (UI text follows the glossary).
      Note the glossary uses US "center" in places (e.g. Help Response Curve
      "center"); "Centre" vs "Center" needs a decision.

## 5. Existing tests that cover action plugins

| Test | What it checks |
|---|---|
| `test/unit/test_action_axis_delta.py` | constructor defaults, `from_xml` (fixture `test/unit/xml/action_axis_delta_simple.xml`), `to_xml`, action methods |
| `test/integration/action_plugins/test_response_curve.py` | curve maths per type, symmetric/asymmetric, deadzones, control point changes (118-449) |
| `test/integration/action_plugins/test_merge_axis.py` | Merge Axis run |
| `test/unit/test_action_{chain_sequences,condition,description,dual_axis_deadzone,macro,map_to_vjoy,merge,root,run_command,tempo,tts,warnings}.py` | per-action data, XML and behaviour |
| `test/unit/test_action_xml_round_trip.py` | every plugin × input type survives save/load; blank label stays blank |
| `test/unit/action_matrix/` (`test_matrix_axis`, `_flow`, `_misc`, `_outputs`, `harness.py`) | each action on each surface: add, fields, save/reload, undo/redo, run, editor QML off-screen |
| `test/action_interaction/` (`test_axis_delta.py`, `test_merge_axis.py`, `test_split_axis.py`, `test_condition.py` …, profiles in `profiles/`) | real event flow through a loaded profile |
| `test/unit/test_action_analysis.py` | Health/feedback checks in `action_analysis.py` |
| `test/unit/test_action_editor_fixes.py`, `test_action_fixes.py`, `test_action_move_guard.py`, `test_action_pane_leave.py`, `test_action_state.py` | editor fixes, moves, pane leave, action state for Feedback |
| `test/unit/test_audit3_actions_undo.py`, `test_shared_action_keeps_name.py` | Reference share/duplicate, OK on a shared action changes both (S60-S63) |
| `test/unit/test_catalog_actions.py`, `test_editor_widths.py`, `test_glossary_words.py`, `test_help_guide.py`, `test_spec_hidden_imports.py`, `test_program_map_covers_files.py` | the guards in section 4 |

## Notes for the plan

- A shaping action fits the Response Curve pattern exactly: no containers,
  `references()` `()`, functor rewrites `value.current`. VERIFIED.
- The plan's claim that the shaped value carries out of a Condition is
  consistent with the code read (same `Value` object through Root and
  Condition) — VERIFIED by reading, **not run**; a test should prove it.
- Map to vJoy relative axis mode takes `event.value` as well as
  `value.current` — check how sensitivity applies there (UNVERIFIED).
