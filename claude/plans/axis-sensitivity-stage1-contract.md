# Axis Sensitivity — stage 1 build contract, 2026-12-05

Approved: user 2026-12-05 "1a, 2a, 3a, 4a, 5, … build stage 1" (plan
`axis-sensitivity-plan-2.md`, analysis `claude/audits/2026-12-05-axis-sensitivity-analysis/`).
Spec: `claude/program-map/05-actions-editors.md` S80a, S151-S155 (section L).
Stage 2 (the Sensitivity… window, incl. press on / press off) is NOT in this batch.
Release held: commit locally only.

## Names (fixed)

- Folder `action_plugins/axis_sensitivity/`, editor `AxisSensitivityAction.qml`.
- Plugin `name = "Axis Sensitivity"`, `tag = "axis-sensitivity"`, `input_types = (InputType.JoystickAxis,)`,
  `properties = (ActionProperty.ActivateDisabled,)` like Response Curve; no child lists; `references()` empty.
- Saved properties (XML, `<property>` like other actions): `shape` ("center" | "one-end", default "center"),
  `gentle-end` ("start" | "end", default "start"; used only for one-end), `curvature` (int −50..90, default 0),
  `output-range` (int 10..100, default 100). Out-of-range values clamp on load and on edit.

## Maths (owner: `gremlin/axis_shaping.py`, new function)

```python
CURVATURE_MIN, CURVATURE_MAX = -50, 90
OUTPUT_MIN, OUTPUT_MAX = 10, 100

def sensitivity(value: float, *, curvature: int, output_range: int,
                shape: str = "center", gentle_end: str = "start") -> float:
    k = clamp(curvature)/100; s = clamp(output_range)/100
    f = lambda t: (1 - k) * t + k * t ** 3
    center:  s * f(x)
    one-end, start: t = (x + 1) / 2;  -1 + 2 * s * f(t)
    one-end, end:   t = (1 - x) / 2;   1 - 2 * s * f(t)
    # input clamped to [-1, 1]; NaN -> 0 (as Response Curve's NaN fix)
```

Rising over the whole travel for every allowed value (test it). Functor sets `value.current` in place.

## Editor (QML, owner PLUGIN)

Rows: **Shape around** radio **Center** / **One end**; **Gentle at** radio **Start** / **End** (shown only for One end);
**Curvature** slider + box (−50..90) with help "0 is unchanged. Above 0: gentler near the center (or the gentle end); below 0: quicker.";
**Output range** slider + box (10..100 %) with help "Full deflection gives this much output.";
a small read-only graph (new component inside the plugin folder; may reuse `action_plugins/response_curve/grid.svg`/`grid_dark.svg`)
drawing the result against a dashed unchanged line. If the binding's output is Map to vJoy in relative mode and sensitivity
does not apply there (agent FLOWTEST's finding), the editor shows the S153 note — lead routes the wording.

## Agents and files

| Agent | Files |
|---|---|
| PLUGIN | `action_plugins/axis_sensitivity/*`, `gremlin/axis_shaping.py`, `test/unit/test_axis_sensitivity.py` |
| REGISTRY | `joystick_gremlin.spec`, `qml/action_kinds.js`, `test/unit/test_harness_smoke.py`, `test/unit/test_catalog_actions.py`, the axis action matrix test, `test/unit/test_editor_widths.py`, any other hand-kept plugin list found by grep |
| FLOWTEST | `test/unit/test_condition_value_carries.py` (S80a) + a read/test of Map to vJoy relative mode (report only) |
| E2E | `test/unit/test_axis_sensitivity_e2e.py`: XML save/load round trip, Run path event → binding → Axis Sensitivity → Map to vJoy (fake vJoy), with and without a Condition (held button) in front, Reference sharing |
| DOCS | spec page 05 sections 2-5, 10, 11, README counts, `claude/glossary.md`, `qml/help/device_bindings_actions.js` (topic + the held-button Precision recipe with Condition, applies at next movement, button must be claimed) |
