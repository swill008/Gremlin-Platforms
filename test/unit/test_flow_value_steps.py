# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Each declared Number's step, range and decimals equal its field in the action's own form
(16 S324, the edit-on-the-chart contract 3.2 and 5.7).

A Rust test dumps every declared `ValueEditor::Number` of the registry to
`native/crates/app/tests/data/box_values.json` (the `action_ids.txt` pattern):

    {"values": [{"kind": "tempo", "key": "threshold", "step": 0.05, "min": 0, "max": 100,
                 "decimals": 0, "scale": 1000}, ...]}

`step`, `min` and `max` are in the form's units (Tempo's seconds, not the shown ms: `scale` does
not enter), `decimals` the places the box shows in its shown units (0 for a whole-number box) and
`scale` the shown units per form unit: the form's places are compared in the box's units, less
log10(scale) and never below 0 (Tempo's 2 places in seconds are whole ms). This pin reads each
one's field in `action_plugins/<dir>/<Name>Action.qml` and compares. The forms name a number
two ways, and both are read: `stepSize` with `from` / `to` (a whole-number spin box, Qt's own
defaults 1 and 0 to 99 when a property is absent), or `stepSize` with `minValue` / `maxValue`
and `decimals` (`FloatSpinBox`, its defaults 0.1, -10 to 10 and 2 places, `theme/Gremlin/Base`).
Map to Mouse sets `item.from`, `item.to` and `item.stepSize` in its `onLoaded` JS
(`MapToMouseAction.qml`), read from those assignments.

Fails today: the dump does not exist, and `ActionDeclaration` has no `box_values`.
"""

from __future__ import annotations

import json
import math
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
DUMP = ROOT / "native" / "crates" / "app" / "tests" / "data" / "box_values.json"
PLUGINS = ROOT / "action_plugins"
STYLE = ROOT / "qml" / "Style.qml"

# (kind tag, value key) -> (plugin folder, the form field's objectName). Contract 3.2's Numbers.
FIELDS: dict[tuple[str, str], tuple[str, str]] = {
    ("axis-delta", "threshold"): ("axis_delta", "axisDeltaThreshold"),
    ("axis-sensitivity", "curvature"): ("axis_sensitivity", "axisSensitivityCurvature"),
    ("chain", "steps"): ("chain", "chainSteps"),
    ("chain", "timeout"): ("chain", "chainTimeout"),
    ("double-tap", "threshold"): ("double_tap", "doubleTapThreshold"),
    ("dual-axis-deadzone", "inner_deadzone"): ("dual_axis_deadzone", "dualAxisDeadzoneInner"),
    ("dual-axis-deadzone", "outer_deadzone"): ("dual_axis_deadzone", "dualAxisDeadzoneOuter"),
    ("map-to-mouse", "direction"): ("map_to_mouse", "mapToMouseButtonDirection"),
    ("play-sound", "volume"): ("play_sound", "playSoundVolume"),
    ("send-osc", "min"): ("send_osc", "sendOscInputMin"),
    ("send-osc", "max"): ("send_osc", "sendOscInputMax"),
    ("smart-toggle", "delay"): ("smart_toggle", "smartToggleDelay"),
    ("split-axis", "split_value"): ("split_axis", "splitAxisValue"),
    ("tempo", "threshold"): ("tempo", "tempoThreshold"),
    ("wait", "wait_ms"): ("wait", "waitTime"),
    ("wait", "repeat_count"): ("wait", "waitRounds"),
}

# Defaults of the two box kinds when the form leaves a property out.
FLOAT_DEFAULT = {"step": 0.1, "min": -10.0, "max": 10.0, "decimals": 2}
WHOLE_DEFAULT = {"step": 1.0, "min": 0.0, "max": 99.0, "decimals": 0}


def _style_number(name: str) -> int:
    m = re.search(rf"property\s+int\s+{name}:\s*(\d+)", STYLE.read_text(encoding="utf-8"))
    assert m, f"qml/Style.qml has no int {name}"
    return int(m.group(1))


def _number(text: str) -> float:
    text = text.strip()
    if text.startswith("Style."):
        return float(_style_number(text.removeprefix("Style.")))
    return float(text)


def _form_of(folder: str) -> str:
    forms = sorted((PLUGINS / folder).glob("*Action.qml"))
    assert len(forms) == 1, f"{folder}: expected one *Action.qml form, found {forms}"
    return "\n".join(
        line.split("//")[0] for line in forms[0].read_text(encoding="utf-8").splitlines()
    )


def _block_around(src: str, at: int) -> str:
    """The `{ ... }` block that holds position `at`, braces matched."""
    depth, i = 0, at
    while i > 0:
        i -= 1
        if src[i] == "}":
            depth += 1
        elif src[i] == "{":
            if depth == 0:
                break
            depth -= 1
    start, depth = i, 0
    for j in range(start, len(src)):
        if src[j] == "{":
            depth += 1
        elif src[j] == "}":
            depth -= 1
            if depth == 0:
                return src[start : j + 1]
    raise AssertionError("unbalanced braces")


def _own_lines(block: str) -> str:
    """The block's own property lines: what sits at depth 1 (nested items are not its)."""
    out, depth = [], 0
    for line in block.splitlines():
        if depth == 1:
            out.append(line)
        depth += line.count("{") - line.count("}")
    return "\n".join(out)


def _prop(own: str, name: str) -> str | None:
    m = re.search(rf"(?m)^\s*{name}:\s*([^\n]+?)\s*$", own)
    return m.group(1) if m else None


def field_of(folder: str, object_name: str) -> dict[str, float]:
    """The form field `object_name`'s step, min, max and decimals, as the form states them."""
    src = _form_of(folder)
    assigned = re.search(rf'item\.objectName\s*=\s*"{object_name}"', src)
    if assigned:  # Map to Mouse: set in the Loader's onLoaded JS
        rest = src[assigned.end() :]
        end = rest.find("item.objectName")
        scope = rest if end < 0 else rest[:end]
        got = {}
        for key, name in (("min", "from"), ("max", "to"), ("step", "stepSize")):
            m = re.search(rf"item\.{name}\s*=\s*([-0-9.]+)\s*$", scope, re.M)
            assert m, f"{folder}: no `item.{name} = <number>` after {object_name}"
            got[key] = float(m.group(1))
        return {**got, "decimals": 0.0}
    declared = re.search(rf'objectName:\s*"{object_name}"', src)
    assert declared, f"{folder}: no field with objectName {object_name}"
    own = _own_lines(_block_around(src, declared.start()))
    if _prop(own, "minValue") is not None or _prop(own, "maxValue") is not None:
        base, names = FLOAT_DEFAULT, {"min": "minValue", "max": "maxValue"}
    else:
        base, names = WHOLE_DEFAULT, {"min": "from", "max": "to"}
    got = dict(base)
    for key, name in {**names, "step": "stepSize", "decimals": "decimals"}.items():
        raw = _prop(own, name)
        if raw is not None:
            got[key] = _number(raw)
    return got


def _dump() -> dict[tuple[str, str], dict[str, float]]:
    assert DUMP.exists(), (
        f"{DUMP.name} is missing: the registry's Number values are dumped by a Rust test "
        "(EDIT-VALUES / the batch build writes it, like action_ids.txt)"
    )
    rows = json.loads(DUMP.read_text(encoding="utf-8"))["values"]
    return {(r["kind"], r["key"]): r for r in rows}


def test_every_declared_number_is_pinned_to_a_form_field() -> None:
    dumped = _dump()
    extra = sorted(set(dumped) - set(FIELDS))
    missing = sorted(set(FIELDS) - set(dumped))
    assert not extra, f"a Number is declared with no form field named here: {extra}"
    assert not missing, f"a form's number is not declared as a Number value: {missing}"


def test_each_number_equals_its_form_field() -> None:
    dumped = _dump()
    for (kind, key), (folder, object_name) in sorted(FIELDS.items()):
        want = field_of(folder, object_name)
        row = dumped.get((kind, key))
        assert row is not None, f"{kind}.{key} is not in the dump"
        got = {k: float(row[k]) for k in ("step", "min", "max", "decimals")}
        scale = float(row.get("scale", 1))
        if scale != 1:
            want = {**want, "decimals": max(0.0, want["decimals"] - round(math.log10(scale)))}
        assert got == want, f"{kind}.{key} ({object_name}): declared {got}, the form has {want}"


def test_the_field_reader_reads_both_forms_of_naming() -> None:
    """The reader itself, on the forms as they are today (no dump needed)."""
    wait = field_of("wait", "waitTime")
    assert wait == {"step": 10.0, "min": 10.0, "max": 3600000.0, "decimals": 0.0}, wait
    tempo = field_of("tempo", "tempoThreshold")
    assert (tempo["step"], tempo["min"], tempo["max"], tempo["decimals"]) == (0.05, 0.0, 100.0, 2.0)
    split = field_of("split_axis", "splitAxisValue")
    assert split == {"step": 0.05, "min": -1.0, "max": 1.0, "decimals": 4.0}, split
    mouse = field_of("map_to_mouse", "mapToMouseButtonDirection")
    assert mouse == {"step": 15.0, "min": 0.0, "max": 360.0, "decimals": 0.0}, mouse
