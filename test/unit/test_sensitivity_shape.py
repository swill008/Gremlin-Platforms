# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's pieces are recognised on an axis binding, and the
Device Bindings binding row shows their summary (05 S157, S160), with real
action data objects."""

from __future__ import annotations

import uuid
from types import SimpleNamespace

from action_plugins.axis_sensitivity import AxisSensitivityData
from action_plugins.condition import ConditionData
from action_plugins.condition.comparator import PressedComparator, RangeComparator
from action_plugins.condition.condition import JoystickCondition, KeyboardCondition
from action_plugins.description import DescriptionData
from action_plugins.map_to_vjoy import MapToVjoyData
from action_plugins.response_curve import ResponseCurveData
from action_plugins.root import RootData
from gremlin import sensitivity_shape
from gremlin.modules import ids
from gremlin.types import InputType
from gremlin.ui.binding_catalog import sequences_for_item

_STICK = uuid.UUID("5e1f0c2a-0b0b-4c4c-9d9d-777788889999")
_AXIS = InputType.JoystickAxis


def _sens(curvature: int = 0, output: int = 100) -> AxisSensitivityData:
    data = AxisSensitivityData(_AXIS)
    data.curvature = curvature
    data.output_range = output
    return data


def _vjoy() -> MapToVjoyData:
    data = MapToVjoyData(_AXIS)
    data.vjoy_device_id = 2
    data.vjoy_input_id = 1
    data.vjoy_input_type = _AXIS
    return data


def _button_check(
    button: int = 5,
    test: str | None = None,
    pressed: bool = True,
    device: uuid.UUID = _STICK,
    input_type: InputType = InputType.JoystickButton,
) -> JoystickCondition:
    cond = JoystickCondition()
    cond._states = [JoystickCondition.State(device, input_type, button)]
    comparator = PressedComparator(is_pressed=pressed)
    if test is not None:
        comparator.test = test  # type: ignore[attr-defined]
    cond._comparator = comparator
    return cond


def _key_check(test: str | None = None) -> KeyboardCondition:
    cond = KeyboardCondition()
    cond._states = [KeyboardCondition.State(0x2A, False)]  # Left Shift
    comparator = PressedComparator()
    if test is not None:
        comparator.test = test  # type: ignore[attr-defined]
    cond._comparator = comparator
    return cond


def _precision(
    check: object, true: list | None = None, false: list | None = None
) -> ConditionData:
    data = ConditionData(_AXIS)
    data.conditions = [check]
    data.true_actions = true if true is not None else [_sens(80, 40)]
    data.false_actions = false if false is not None else [_sens(40, 100)]
    return data


def _root(*children: object) -> RootData:
    root = RootData(_AXIS)
    root.children = list(children)
    return root


def test_normal_only_is_recognised_with_others_kept_in_order() -> None:
    normal, out, note = _sens(40), _vjoy(), DescriptionData(_AXIS)
    found = sensitivity_shape.recognise(_root(normal, out, note))
    assert found is not None
    assert found["normal"] is normal
    assert found["precision"] is None
    assert found["condition"] is None
    assert found["condition_input"] is None
    assert found["test"] is None
    assert found["others"] == [out, note]
    assert sensitivity_shape.summary(_root(normal, out)) == "Sensitivity"


def test_held_precision_on_a_stick_button() -> None:
    cond = _precision(_button_check(5))
    out = _vjoy()
    found = sensitivity_shape.recognise(_root(cond, out))
    assert found is not None
    assert found["condition"] is cond
    assert found["precision"] is cond.true_actions[0]
    assert found["normal"] is cond.false_actions[0]
    assert found["test"] == "pressed"
    assert found["condition_input"]["kind"] == "button"
    assert found["condition_input"]["device_uuid"] == _STICK
    assert found["condition_input"]["input_id"] == 5
    assert found["others"] == [out]
    assert (
        sensitivity_shape.summary(_root(cond, out))
        == "Sensitivity · Precision: Button 5 (held)"
    )


def test_switched_precision_on_a_key() -> None:
    cond = _precision(_key_check("switched"))
    found = sensitivity_shape.recognise(_root(cond))
    assert found is not None
    assert found["test"] == "switched"
    assert found["condition_input"]["kind"] == "key"
    name = found["condition_input"]["name"]
    assert name
    assert (
        sensitivity_shape.summary(_root(cond))
        == f"Sensitivity · Precision: {name} (switched)"
    )


def test_explicit_pressed_test_reads_held() -> None:
    cond = _precision(_button_check(3, test="pressed"))
    assert sensitivity_shape.summary(_root(cond)).endswith("Button 3 (held)")


def test_other_shapes_are_not_the_windows() -> None:
    def none(*children: object) -> None:
        assert sensitivity_shape.recognise(_root(*children)) is None
        assert sensitivity_shape.summary(_root(*children)) == ""

    none()
    none(_vjoy())
    # Pieces come first (S157): an Axis Sensitivity after an output isn't.
    none(_vjoy(), _sens())
    # Released, an axis or hat test, OSC, two tests, a range comparator.
    none(_precision(_button_check(pressed=False)))
    none(_precision(_button_check(input_type=InputType.JoystickHat)))
    none(_precision(_button_check(device=ids.OSC)))
    two = _precision(_button_check(1))
    two.conditions = [_button_check(1), _button_check(2)]
    none(two)
    ranged = _button_check(1)
    ranged._comparator = RangeComparator()
    none(_precision(ranged))
    # Each branch holds exactly one Axis Sensitivity.
    none(_precision(_button_check(), true=[_sens(), _sens()]))
    none(_precision(_button_check(), false=[]))
    none(_precision(_button_check(), true=[_vjoy()]))
    assert sensitivity_shape.recognise(None) is None


def test_binding_row_shows_the_summary_and_the_outputs() -> None:
    plain = SimpleNamespace(root_action=_root(_vjoy()))
    normal = SimpleNamespace(root_action=_root(_sens(40), _vjoy()))
    held = SimpleNamespace(root_action=_root(_precision(_button_check(5)), _vjoy()))
    alone = SimpleNamespace(root_action=_root(_sens()))
    item = SimpleNamespace(action_sequences=[plain, normal, held, alone])
    rows = sequences_for_item(item)
    assert [index for index, _l, _d in rows] == [0, 1, 2, 3]
    assert rows[0][1] == "Map to vJoy"
    out = rows[0][2]
    assert "vJoy 2" in out
    # The title counts the actions as before; the detail gives the summary
    # and then where the other actions go.
    assert rows[1] == (1, "2 actions", f"Sensitivity · {out}")
    assert rows[2] == (
        2,
        "3 actions",
        f"Sensitivity · Precision: Button 5 (held) · {out}",
    )
    assert rows[3] == (3, "Axis Sensitivity", "Sensitivity")


# --- Advanced slots: a Response Curve in a curve slot (05 S155, S157) -------


def _curve() -> ResponseCurveData:
    return ResponseCurveData(_AXIS)


def test_basic_slots_are_named_basic() -> None:
    found = sensitivity_shape.recognise(_root(_sens(), _vjoy()))
    assert found is not None
    assert found["normal_kind"] == "basic"
    assert found["precision_kind"] is None
    found = sensitivity_shape.recognise(_root(_precision(_button_check(5))))
    assert found is not None
    assert found["normal_kind"] == "basic"
    assert found["precision_kind"] == "basic"


def test_lone_response_curve_is_an_advanced_normal() -> None:
    curve, out = _curve(), _vjoy()
    found = sensitivity_shape.recognise(_root(curve, out))
    assert found is not None
    assert found["normal"] is curve
    assert found["normal_kind"] == "advanced"
    assert found["precision"] is None
    assert found["precision_kind"] is None
    assert found["others"] == [out]
    assert sensitivity_shape.summary(_root(curve, out)) == "Sensitivity (Advanced)"


def test_response_curve_in_either_branch() -> None:
    adv_false = _precision(_button_check(5), false=[_curve()])
    found = sensitivity_shape.recognise(_root(adv_false))
    assert found is not None
    assert found["normal"] is adv_false.false_actions[0]
    assert (found["normal_kind"], found["precision_kind"]) == ("advanced", "basic")
    assert (
        sensitivity_shape.summary(_root(adv_false))
        == "Sensitivity (Advanced) · Precision: Button 5 (held)"
    )

    adv_true = _precision(_key_check("switched"), true=[_curve()])
    found = sensitivity_shape.recognise(_root(adv_true))
    assert found is not None
    assert found["precision"] is adv_true.true_actions[0]
    assert (found["normal_kind"], found["precision_kind"]) == ("basic", "advanced")
    name = found["condition_input"]["name"]
    assert (
        sensitivity_shape.summary(_root(adv_true))
        == f"Sensitivity · Precision (Advanced): {name} (switched)"
    )

    both = _precision(_button_check(2), true=[_curve()], false=[_curve()])
    found = sensitivity_shape.recognise(_root(both))
    assert found is not None
    assert (found["normal_kind"], found["precision_kind"]) == ("advanced", "advanced")
    assert (
        sensitivity_shape.summary(_root(both))
        == "Sensitivity (Advanced) · Precision (Advanced): Button 2 (held)"
    )


def test_response_curve_outside_a_slot_stays_other() -> None:
    curve = _curve()
    found = sensitivity_shape.recognise(_root(_sens(), curve))
    assert found is not None
    assert found["normal_kind"] == "basic"
    assert found["others"] == [curve]
    # Not first: not the window's.
    assert sensitivity_shape.recognise(_root(_vjoy(), _curve())) is None
    # A slot holds exactly one curve action.
    assert (
        sensitivity_shape.recognise(
            _root(_precision(_button_check(), false=[_curve(), _sens()]))
        )
        is None
    )


def test_binding_row_shows_advanced_summary() -> None:
    adv = SimpleNamespace(root_action=_root(_curve(), _vjoy()))
    rows = sequences_for_item(SimpleNamespace(action_sequences=[adv]))
    out = rows[0][2].split(" · ", 1)[1]
    assert "vJoy 2" in out
    assert rows[0] == (0, "2 actions", f"Sensitivity (Advanced) · {out}")
