# Moving an action's editor model out of its run-time code (S16, 2026-12-11)

Split S16 of `claude/plans/rust-port-core-ui-split.md` (user answer 3a: done in
stage F). Proven on Description, Load Profile and the unknown action by agent
A-MODELS; this page is the recipe for the other 25 actions. Every commit:
`Spec: none (no behaviour change)` (05 S1 and 06 S16/S105 state behaviour, not
the registration path; lead's spec re-read, 2026-12-11).

## The contract (already in place)

- **`gremlin/ui/action_models.py`** is the UI's registry of editors.
  - `register_all(actions=None)`: for every loaded action (default
    `PluginManager().repository.values()`) imports `<action package>.model`,
    reads its module-level `model`, checks it is an `ActionModel` subclass
    whose QML type name no other editor uses, then registers it with
    `QtQml.qmlRegisterType(model, "Gremlin.ActionPlugins", 1, 0,
    model.__name__)`. Nothing is kept unless all pass; a failure raises and
    stops start-up (05 S1). The shell calls it right after
    `PluginManager()` (`joystick_gremlin.py`), before Main.qml loads.
  - `model_for(action)`: the editor class, by `type(action).tag` (the class's
    tag, so an unknown action whose instance tag is the file's type still
    finds `UnknownActionModel`). Registers everything on first use if the
    shell hasn't yet (tests).
  - `QML_MODULE = "Gremlin.ActionPlugins"` lives here now, not in
    `plugin_manager`.
- **`gremlin/plugin_manager.py`** loads and checks actions only (tag, name,
  input types, properties, clashes of tag/name). It imports no Qt QML and
  doesn't read `model`.
- **`gremlin/ui/profile.py`** builds editors with
  `action_models.model_for(action)(action, self, index, parent_index, self)`.
- **`gremlin/profile_switch.py`** is Load Profile's hook: `use(has_unsaved_changes,
  run_profile)` called by the shell after `Backend` is made;
  `has_unsaved_changes()` and `run_profile(path)` raise `GremlinError` if
  nothing was handed in.
- **`gremlin/ui/unknown_action_model.py`** holds `UnknownActionModel`
  (no QML type, as before); `register_all` always adds it under `"unknown"`.
- `AbstractActionData` no longer has a `model` attribute.
- Transition: `action_models._find_model` falls back to the action class's
  own `model` attribute when its package has no `model.py` (marked
  `S16 TRANSITION`). The last agent removes that fallback (final step below).

## Per action: the steps

For action `<name>` (folder `action_plugins/<name>/`), editor class `XModel`:

1. **Create `action_plugins/<name>/model.py`.** Module docstring in the
   repo's style: `"""<Action>'s editor (UI side; registered by
   gremlin.ui.action_models)."""`. Move into it, unchanged: the
   `XModel(ActionModel)` class and every helper used only by it (QML helper
   objects, `QmlElement` classes the editor's QML uses, UI-only functions).
   Its imports: `PySide6.QtCore`, `gremlin.ui.action_model`
   (`ActionModel`, `SequenceIndex`), any other `gremlin.ui.*` the model uses,
   and the action's own data/functor names from `action_plugins.<name>`
   (`from action_plugins.<name> import XData` is fine: model imports data,
   never the reverse). Type-only names (`AbstractActionData`,
   `InputItemBindingModel`) under `if TYPE_CHECKING:`. End with
   `model = XModel`.
2. **Edit `action_plugins/<name>/__init__.py`.** Delete the moved classes and
   the `model = XModel` line in the data class. Remove every `gremlin.ui`
   import, including `TYPE_CHECKING` ones that are now unused, and
   `PySide6.QtCore` if nothing left uses it. The data class and functor must
   not need anything from the model. If the data or functor code calls into
   the UI at run time, stop: it needs a hook like `profile_switch` (ask the
   lead; see Load Profile's `_load_on_main`).
3. **Spec file.** Add `"action_plugins.<name>.model"` after
   `"action_plugins.<name>"` in `hidden_imports` of `joystick_gremlin.spec`
   (`test_spec_hidden_imports.py` fails otherwise). The spec is shared: one
   agent (or the lead) adds the lines for a group at once.
4. **Guard test.** In `test/unit/test_core_imports_no_ui.py`, delete the
   `ALLOWED` entries for `action_plugins/<name>/__init__.py` (the test fails
   on an entry that no longer exists). `model.py` files are exempt already.
   Re-read the file first; others edit it too. Regenerate with
   `poetry run python test/unit/test_core_imports_no_ui.py` to check.
5. **Re-point tests and code.** `Grep` for `XModel` and every other moved
   class name in `test/`, `tools/`, `gremlin/` and `action_plugins/`, and
   change `from action_plugins.<name> import XModel` to
   `from action_plugins.<name>.model import XModel`. Same for
   `monkeypatch.setattr(<module>, "...")` targets on moved names. No
   re-export from `__init__.py`.
6. **`action_plugins/AGENTS.md`**: nothing per action (it already describes
   `model.py`).
7. **Check.**
   - `PYTHONUNBUFFERED=1 poetry run python test/run_tests.py
     test/unit/test_action_models.py test/unit/test_core_imports_no_ui.py
     test/unit/test_spec_hidden_imports.py <the action's own tests> <the
     files from step 5> 2>&1 | python tools/agent_log.py <AGENT>`.
   - The action's behaviour test if it has one:
     `test/behaviour/test_<name>.py` with `GREMLIN_BEHAVIOUR_PROGRAM`
     set as the lead's brief says.
   - `poetry run python tools/pyright_baseline.py`: no new errors in your
     files.
   - `test_action_models.py::test_every_loaded_action_has_its_editor_registered`
     proves the editor is found and registered; extend its tuple of moved
     tags with yours.

## Hard ones: Qt data objects

These hold run-time data in `QObject`s; moving only the `ActionModel` isn't
enough, because the data class (core) would still import Qt UI types.

- **Condition**: `condition/condition.py` `AbstractCondition(EditNoted,
  QtCore.QObject)` and its subclasses are QML elements (`:103`, `:345`,
  `:503`, `:609`, `:910`, `:946`); `comparator.py` holds both the
  plain `*Comparator` data and the `*ComparatorModel` QObjects, and imports
  `gremlin.ui.profile.HatDirectionModel`; `condition.py` uses
  `gremlin.ui.device.InputIdentifier` and `gremlin.ui.type_aliases`.
  Split each condition into plain data (core) plus a QML wrapper in
  `condition/model.py` (or `condition/condition_model.py`), and move the
  `*ComparatorModel` classes beside it. The comparators' `.model` attribute
  (`condition.py:284`, `:325`) is the same pattern one level down: replace
  with a lookup in the UI file.
- **Response Curve**: `Deadzone` (`:119`) and `ControlPoint` (`:179`) are
  QObjects used by the data class; `_DetachedBinding` (`:355`) and
  `ResponseCurveModel.detached` are used by the Sensitivity window
  (`gremlin/ui/sensitivity_window.py`) and 11 files name
  `ResponseCurveModel` (smoke and e2e tests register it by hand with
  `qmlRegisterType`).
- **Macro**: one QObject per step kind (`AbstractActionModel` and 9
  subclasses, `:68-675`), `ActionListModel` (`:779`), `MacroRecorder` from
  `gremlin.ui.util`, `InputIdentifier` from `gremlin.ui.device`. The step
  models are editor-only and can move whole to `macro/model.py`; check the
  data/functor code never builds one.
- **Map to Logical Device**: `ControlPicker` (`:343`) is editor-only (moves
  with the model); the model uses `gremlin.ui.device.InputIdentifier`.

Other UI imports outside the editor (must go with the editor or be
inverted):
- `action_plugins/axis_pair.py` imports `gremlin.ui.device.InputIdentifier`
  and `gremlin.ui.profile` at run time; it is the shared editor helper of
  Dual Axis Deadzone and Merge Axis. Move it to `gremlin/ui/` (or make it
  `action_plugins/axis_pair_model.py`, exempted like `model.py`) when those
  two move; one agent owns both actions and the helper.
- Dual Axis Deadzone, Merge Axis and Reference use
  `gremlin.ui.profile.LabelValueSelectionModel` in the editor only.

## Final step (last agent, after all 28)

- Delete the `S16 TRANSITION` fallback in `action_models._find_model`: a
  package without `model.py` must stop start-up.
- Check `ALLOWED` in `test_core_imports_no_ui.py` has no `action_plugins`
  entries left.
- Remove the "Moving:" sentence in `action_plugins/AGENTS.md`.
