# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# The Sensitivity window's pieces on an axis binding (05 S156, S157, S160):
# recognised here for the window's read-back and the Device Bindings row
# summary, so both read the same shapes.

from __future__ import annotations

from typing import Any

from gremlin.types import InputType

SENSITIVITY_TAG = "axis-sensitivity"
CONDITION_TAG = "condition"


def _tag(action: object) -> str:
    return str(getattr(action, "tag", "") or "")


def _single_sensitivity(actions: object) -> Any | None:  # noqa: ANN401
    """The one Axis Sensitivity in a list holding only that, else None."""
    acts = list(actions or [])  # type: ignore[call-overload]
    if len(acts) == 1 and _tag(acts[0]) == SENSITIVITY_TAG:
        return acts[0]
    return None


def _button_test(condition: object) -> dict | None:
    """The tested stick button or key of a condition that tests exactly one
    of them for Pressed / Switched on (S157), else None. OSC inputs, hats,
    axes, Released tests and several inputs are not the window's."""
    from action_plugins.condition.comparator import PressedComparator
    from action_plugins.condition.condition import (
        JoystickCondition,
        KeyboardCondition,
    )
    from gremlin import common
    from gremlin.modules import ids

    comparator = getattr(condition, "_comparator", None)
    states = list(getattr(condition, "_states", None) or [])
    if not isinstance(comparator, PressedComparator) or len(states) != 1:
        return None
    if not bool(getattr(comparator, "is_pressed", False)):
        return None
    test = str(getattr(comparator, "test", "pressed") or "pressed")
    if test not in ("pressed", "switched"):
        return None
    state = states[0]
    if isinstance(condition, JoystickCondition):
        if state.input_type != InputType.JoystickButton:
            return None
        if state.device_uuid == ids.OSC:
            return None
        name = common.input_to_ui_string(state.input_type, state.input_id)
        lookup = getattr(state, "device_lookup", None)
        if lookup is not None:
            try:
                name = lookup.input_name((state.input_type, state.input_id))
            except Exception:
                pass
        return {
            "kind": "button",
            "device_uuid": state.device_uuid,
            "input_id": int(state.input_id),
            "key": None,
            "name": name,
            "test": test,
        }
    if isinstance(condition, KeyboardCondition):
        key = getattr(state, "key", None)
        if key is None:
            return None
        return {
            "kind": "key",
            "device_uuid": None,
            "input_id": None,
            "key": key,
            "name": str(getattr(key, "name", "") or key),
            "test": test,
        }
    return None


def recognise(root_action: object) -> dict | None:
    """The window's pieces on an axis binding's root action (05 S157).

    Shapes, the window's pieces first: [Axis Sensitivity, others...] or
    [Condition (one stick-button or key test; TRUE = one Axis Sensitivity,
    FALSE = one Axis Sensitivity), others...]. Returns {"normal",
    "precision", "condition", "condition_input", "test", "others"}:
    "precision", "condition", "condition_input" and "test" are None without
    Precision; "condition_input" is the dict of the tested input (kind
    "button" or "key", device_uuid, input_id, key, name); "test" is
    "pressed" or "switched"; "others" are the binding's other actions in
    order. None when the binding doesn't start with either shape."""
    if root_action is None:
        return None
    children = list(getattr(root_action, "children", None) or [])
    if not children:
        return None
    first, others = children[0], children[1:]
    if _tag(first) == SENSITIVITY_TAG:
        return {
            "normal": first,
            "precision": None,
            "condition": None,
            "condition_input": None,
            "test": None,
            "others": others,
        }
    if _tag(first) != CONDITION_TAG:
        return None
    conditions = list(getattr(first, "conditions", None) or [])
    if len(conditions) != 1:
        return None
    tested = _button_test(conditions[0])
    precision = _single_sensitivity(getattr(first, "true_actions", None))
    normal = _single_sensitivity(getattr(first, "false_actions", None))
    if tested is None or precision is None or normal is None:
        return None
    return {
        "normal": normal,
        "precision": precision,
        "condition": first,
        "condition_input": tested,
        "test": tested["test"],
        "others": others,
    }


def summary(root_action: object) -> str:
    """The row summary of a binding holding the window's pieces (05 S160):
    "Sensitivity", "Sensitivity · Precision: <button> (held)" or
    "... (switched)"; "" for any other binding."""
    found = recognise(root_action)
    if found is None:
        return ""
    if found["precision"] is None:
        return "Sensitivity"
    works = "switched" if found["test"] == "switched" else "held"
    return f"Sensitivity · Precision: {found['condition_input']['name']} ({works})"
