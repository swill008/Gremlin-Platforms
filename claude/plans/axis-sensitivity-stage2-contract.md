# Sensitivity window (stage 2) — build contract, 2026-12-05

Approved: user 2026-12-05 stage 2 answers (1-7a, 8b, 9-18a, 19c) and "build it".
Plan: `axis-sensitivity-stage2-plan.md`. Spec: 05 S126, S127, S155-S161; 02 S41a.
Analysis with code refs: `claude/audits/2026-12-05-axis-sensitivity-analysis/` (03 UI, 04 builders/undo/capture are key).
Release held: commit locally only.

## A. Switched on (agent SWITCH)

Files: `gremlin/input_cache.py`, the Run-start hook (where Run starts; reset there), `action_plugins/condition/comparator.py`,
`action_plugins/condition/condition.py`, `action_plugins/condition/Comparator.qml` (and ConditionAction.qml only if needed),
`action_plugins/condition/__init__.py` (trace line), new `test/unit/test_switched_on.py`.

- Input cache: each stick `Button` and each keyboard key keeps `switched_on: bool`; flips on a press (not release)
  only while Run is on; `reset_switched()` sets all off at Run start. Public read helpers next to the existing ones:
  `input_cache.Joystick()...button(n).is_switched_on` (or a function) and `input_cache.Keyboard().is_switched_on(key)`;
  plus `inputs.button_switched_on(...)` / `inputs.key_switched_on(...)` mirroring `button_pressed` / `key_pressed`
  (claim gate: unclaimed reads False, as S43).
- Comparator: `PressedComparator` gains `test: "pressed" | "switched"` (default "pressed"), saved in XML as an attribute
  or property next to is-pressed; old XML without it reads "pressed". The QML comparator offers **Pressed** / **Switched on**
  for stick-button and key conditions only (not hats, not axes).
- Trace (05 S160): when a Condition's chosen branch changes on an axis binding, write one trace line
  "<action label> on" (TRUE) / "<action label> off" (FALSE) with the axis and the tested button, e.g.
  "Precision on (X Axis, Button 5)", under the existing trace category used by actions; one line per change, never
  per event. The window writes its Condition with action label "Precision".

## B. Window model (agent WINMODEL)

File: new `gremlin/ui/sensitivity_window.py` (QML element `SensitivityWindowModel`, registered like other ui models),
new `test/unit/test_sensitivity_window_model.py`.

Properties (notify on change): `title`, `running`, `shape`, `gentleEnd`, `normalCurvature`, `normalOutput`,
`precisionOn`, `precisionCurvature`, `precisionOutput`, `buttonText`, `buttonRead`, `works` ("held"|"switched"),
`alsoAxes` (list of {key, name, ticked}), `writesLines` (list of str), `otherActions` (list of str),
`graphNormal`, `graphPrecision` (101 floats each, from `gremlin.axis_shaping.sensitivity`), `halfwayText`,
`liveValue` (float, NaN when unknown), `precisionLive` ("on"|"off"|""), `canSave`, `saveProblem`, `hasSensitivity`.
Slots: `open(inputKey)`; setters for each editable property; `quickPick(curve: "normal"|"precision", name)`
(Linear 0/100, Gentle 40/100, Very gentle 80/100, Half speed 0/50); `setButtonFromCapture(...)` taking what
`InputListenerModel` gives (stick button or key) and checking it is read (claimed) → `buttonRead`;
`setAlsoAxis(key, ticked)`; `save() -> bool`; `remove() -> bool`.
Read-back and write: recognise only its own shapes (S157); write through the Device Bindings page model as one
Undo step per axis (`HardwareLayoutModel._set_sequences`, see audit 04 §2), refuse while running, close an open action
pane first (`Helpers.closeActionPanes` equivalent), and emit what the page needs to refresh (`inputItemChanged`).
Live dot: the same live value source as the binding row's green bar (audit 05 §2); check it updates while stopped.
Precision live: read the Condition's last branch (or the button test) while Run is on.

## C. Window QML and menu (agent WINQML)

Files: new `qml/SensitivityWindow.qml` (+ small pieces if needed, e.g. reuse `action_plugins/axis_sensitivity/SensitivityGraph.qml`
if it fits, else a copy-free wrapper), `qml/DeviceBindingsPage.qml` (menu item in `quickEnd` slot, axis rows only, hidden while running, opens the window
via `Helpers.createComponent` like History), `joystick_gremlin.spec` only if a new Python module needs a hidden import,
any hand-kept window/QML list tests (grep), new `test/unit/test_sensitivity_window_ui.py` (offscreen: opens, controls exist with
objectNames, Precision section shows/hides, Save disabled rules, menu item axis-only).
Layout per mock-ups `claude/plans/axis-sensitivity-mockups/2-*.png`, `3-*.png` plus: Quick picks row under each curve,
live dot and half-way readout on the graph, Also use for ticks, Remove sensitivity, otherActions note, the S158 message.
Words exactly as spec S155-S160 and the glossary.

## D. Row summary (agent ROWS)

Files: `gremlin/binding_catalog.py` (or wherever the row detail "has a condition" is built — find it) + its tests.
S160 summary: "Sensitivity" / "Sensitivity · Precision: <button> (held)" / "(switched)" for an axis whose binding holds
the window's shape. Recognition helper shared with WINMODEL: put `recognise(root_action) -> dict | None` in
`gremlin/sensitivity_shape.py` (new, owned by ROWS) returning {normal, precision, condition_input, test, others};
WINMODEL imports it (WINMODEL may stub it until ROWS lands).

## E. End-to-end (agent E2E)

File: new `test/unit/test_sensitivity_window_e2e.py`. Model save → profile → Run → vJoy (fake) for: precision off;
held; switched (press, release, move: Precision stays; press again: Normal); read-back after reopen; Remove; Also use for
shared; a hand-added action kept; save refused while running; unclaimed button refused.

## F. Docs (agent DOCS)

Spec pages 05 and 02 sections 2-5, 10, 11 (do not change S-statement meaning), README counts, glossary
(Sensitivity window, Precision mode, Precision button, Works, While held, Press on press off, Switched on, Quick picks
and their names, Also use for, Remove sensitivity), Help: a topic for the window in `qml/help/device_bindings_actions.js`
and Switched on in the Condition topic (incl. the Smart Toggle note). No sound recipe (answer 8b).
