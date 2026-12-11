# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity end to end (spec 05 S80a, S151-S154).

The profile comes from XML in the format the program saves; Run goes
through RunControl on the input thread. The driver side is faked as in
test_input_thread_real_profile.py: dill axis/button events go through
EventListener -> claim gate -> EventHandler -> the bindings' real action
functors, and vJoy writes are recorded (output._write_vjoy). Expected values
come from the spec's formula written out here, not from the program's own
function.

Everything waits with a limit.
"""

from __future__ import annotations

import threading
import time
import uuid
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import Any
from xml.etree import ElementTree

import pytest
from PySide6 import QtCore

import dill
from gremlin import (
    clock,
    code_runner,
    config,
    event_handler,
    input_cache,
    input_thread,
    profile,
    run_scope,
    shared_state,
)
from gremlin.axis_shaping import (
    CURVATURE_MAX,
    CURVATURE_MIN,
    OUTPUT_MAX,
    OUTPUT_MIN,
)
from gremlin.macro import MacroManager
from gremlin.modules import output, runtime
from gremlin.types import InputType
from test import fake_hardware

fake_hardware.install(vjoy_ids=(1,))

_STICK = dill.GUID(fake_hardware.raw_guid(is_virtual=False)).uuid
_LIMIT = 3.0

# Stick axis -> vJoy axis, one binding each.
A_CENTER = 1  # [Axis Sensitivity Center 40/60, Map to vJoy axis 1]
A_START = 2  # [One end, Start, 40/60, Map to vJoy axis 2]
A_END = 3  # [One end, End, 40/60, Map to vJoy axis 3]
# The fake stick's axes are 1, 2, 3, 6, 7, 8.
A_COND = 6  # [Condition(held B_HOLD: Precision | Normal), Map to vJoy axis 6]
A_SHARED_1 = 7  # [shared Axis Sensitivity, Map to vJoy axis 7]
A_SHARED_2 = 8  # [the same shared Axis Sensitivity, Map to vJoy axis 8]
B_HOLD = 20  # the precision button (no binding of its own)

PRECISION = (60, 30)  # curvature, output range
NORMAL = (0, 100)
SHARED = (20, 80)


# +-------------------------------------------------------------------------
# | The spec's formula (05 S152), written out independently


def expected(
    x: float,
    curvature: int,
    output_range: int,
    shape: str = "center",
    gentle_end: str = "start",
) -> float:
    x = min(1.0, max(-1.0, x))
    k = curvature / 100.0
    s = output_range / 100.0

    def f(t: float) -> float:
        return (1 - k) * t + k * t**3

    if shape == "one-end":
        if gentle_end == "end":
            return 1 - 2 * s * f((1 - x) / 2)
        return -1 + 2 * s * f((x + 1) / 2)
    return s * f(x)


# +-------------------------------------------------------------------------
# | Profile XML (the format the program saves)


def _prop(kind: str, name: str, value: object) -> str:
    return (
        f'<property type="{kind}"><name>{name}</name><value>{value}</value></property>'
    )


def _action(
    kind: str, body: str, mode: str = "both", ident: str | None = None
) -> tuple[str, str]:
    ident = ident or str(uuid.uuid4())
    text = (
        f'<action id="{ident}" type="{kind}">{body}'
        + _prop("string", "action-label", "")
        + _prop("activation-mode", "activation-mode", mode)
        + "</action>"
    )
    return ident, text


def _sensitivity(
    curvature: object,
    output_range: object,
    shape: str = "center",
    gentle_end: str = "start",
) -> tuple[str, str]:
    body = (
        _prop("string", "shape", shape)
        + _prop("string", "gentle-end", gentle_end)
        + _prop("int", "curvature", curvature)
        + _prop("int", "output-range", output_range)
    )
    return _action("axis-sensitivity", body, mode="disallowed")


def _vjoy_axis(number: int) -> tuple[str, str]:
    body = (
        _prop("int", "vjoy-device-id", 1)
        + _prop("int", "vjoy-input-id", number)
        + _prop("input_type", "vjoy-input-type", "axis")
        + _prop("axis_mode", "axis-mode", "absolute")
        + _prop("float", "axis-scaling", 1.0)
    )
    return _action("map-to-vjoy", body)


def _condition(
    true_ids: list[str], false_ids: list[str], button: int
) -> tuple[str, str]:
    body = (
        "<true-actions>"
        + "".join(f"<action-id>{i}</action-id>" for i in true_ids)
        + "</true-actions><false-actions>"
        + "".join(f"<action-id>{i}</action-id>" for i in false_ids)
        + "</false-actions>"
        + _prop("string", "logical-operator", "all")
        + "<condition>"
        + _prop("string", "condition-type", "joystick")
        + "<input>"
        + _prop("uuid", "device-guid", str(_STICK).upper())
        + _prop("string", "device-name", "pJoy Pro")
        + _prop("input_type", "input-type", "button")
        + _prop("int", "input-id", button)
        + "</input>"
        + "<comparator>"
        + _prop("string", "comparator-type", "pressed")
        + _prop("bool", "is-pressed", "true")
        + "</comparator></condition>"
    )
    return _action("condition", body)


def _root(children: list[str]) -> tuple[str, str]:
    ids = "".join(f"<action-id>{c}</action-id>" for c in children)
    return _action("root", f"<actions>{ids}</actions>", mode="disallowed")


def _binding(number: int, root: str) -> str:
    return (
        f"<input><device-id>{_STICK}</device-id><input-type>axis</input-type>"
        f"<mode>Default</mode><input-id>{number}</input-id>"
        f"<action-configuration><root-action>{root}</root-action>"
        f"<behavior>axis</behavior></action-configuration></input>"
    )


def _profile(library: list[str], inputs: list[str]) -> str:
    return (
        '<?xml version="1.0" ?><profile version="16"><inputs>'
        + "".join(inputs)
        + "</inputs><settings><startup-mode>Default</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay></settings><library>"
        + "".join(library)
        + "</library><modes><mode>Default</mode></modes>"
        "<scripts/><devices/></profile>"
    )


def profile_xml(case1: tuple[object, object] = (40, 60)) -> str:
    library: list[str] = []
    inputs: list[str] = []

    def bind(number: int, *acts: tuple[str, str]) -> None:
        library.extend(text for _, text in acts)
        rid, rtext = _root([ident for ident, _ in acts])
        library.append(rtext)
        inputs.append(_binding(number, rid))

    bind(A_CENTER, _sensitivity(*case1), _vjoy_axis(1))
    bind(A_START, _sensitivity(40, 60, "one-end", "start"), _vjoy_axis(2))
    bind(A_END, _sensitivity(40, 60, "one-end", "end"), _vjoy_axis(3))

    precise = _sensitivity(*PRECISION)
    normal = _sensitivity(*NORMAL)
    library += [precise[1], normal[1]]
    cond = _condition([precise[0]], [normal[0]], B_HOLD)
    bind(A_COND, cond, _vjoy_axis(6))

    # One Axis Sensitivity listed by id in two bindings (a Reference pick).
    shared_id, shared_text = _sensitivity(*SHARED)
    library.append(shared_text)
    for number, vjoy_axis in ((A_SHARED_1, 7), (A_SHARED_2, 8)):
        vid, vtext = _vjoy_axis(vjoy_axis)
        library.append(vtext)
        rid, rtext = _root([shared_id, vid])
        library.append(rtext)
        inputs.append(_binding(number, rid))
    return _profile(library, inputs)


def _sensitivity_props(path: Path) -> list[dict[str, str]]:
    """Every saved Axis Sensitivity action's properties, by name."""
    root = ElementTree.parse(path).getroot()
    found = []
    for node in root.iter("action"):
        if node.get("type") != "axis-sensitivity":
            continue
        found.append(
            {
                (p.findtext("name") or ""): (p.findtext("value") or "")
                for p in node.findall("property")
            }
        )
    return found


# +-------------------------------------------------------------------------
# | Driver side and recorded vJoy writes


def _dill(kind: int, index: int, value: int) -> dill._JoystickInputData:
    return dill._JoystickInputData(
        device_guid=fake_hardware.raw_guid(is_virtual=False),
        input_type=kind,
        input_index=index,
        value=value,
    )


def press(number: int, down: bool = True) -> None:
    event_handler.EventListener()._joystick_event_handler(_dill(2, number, int(down)))


class Writes:
    def __init__(self) -> None:
        self.items: list[tuple[str, int, Any]] = []
        self.lock = threading.Lock()

    def add(self, kind: str, number: int, value: Any) -> None:  # noqa: ANN401
        with self.lock:
            self.items.append((kind, number, value))

    def axis(self, number: int) -> list[float]:
        with self.lock:
            return [
                float(w[2]) for w in self.items if w[0] == "axis" and w[1] == number
            ]


def _pump(until: Callable[[], bool], limit: float = _LIMIT) -> bool:
    end = clock.monotonic() + limit
    while clock.monotonic() < end:
        QtCore.QCoreApplication.processEvents()
        if until():
            return True
        time.sleep(0.005)
    QtCore.QCoreApplication.processEvents()
    return until()


class Rig:
    def __init__(self, tmp_path: Path, writes: Writes) -> None:
        self.tmp_path = tmp_path
        self.writes = writes
        self.control = code_runner.run_control()
        self.running = False

    def load(
        self, text: str | None = None, path: Path | None = None
    ) -> profile.Profile:
        if path is None:
            path = self.tmp_path / f"p{uuid.uuid4().hex[:6]}.xml"
            path.write_text(text or profile_xml(), encoding="utf-8")
        opened = profile.Profile()
        shared_state.current_profile = opened
        opened.from_xml(path)
        return opened

    def run(self, opened: profile.Profile) -> None:
        shared_state.current_profile = opened
        snap = code_runner.profile_snapshot(opened)
        input_thread.call_wait(self.control.start, snap, "Default", timeout=10.0)
        assert input_thread.call_wait(self.control.runner.is_running, timeout=_LIMIT)
        self.running = True

    def stop(self) -> None:
        input_thread.call_wait(self.control.stop, timeout=10.0)
        self.running = False

    def move(self, axis: int, raw: int, vjoy_axis: int) -> float:
        """Moves a stick axis; returns the value vJoy got (the next write)."""
        before = len(self.writes.axis(vjoy_axis))
        event_handler.EventListener()._joystick_event_handler(_dill(1, axis, raw))
        assert _pump(lambda: len(self.writes.axis(vjoy_axis)) > before), (
            f"stick axis {axis} wrote nothing to vJoy axis {vjoy_axis}"
        )
        return self.writes.axis(vjoy_axis)[-1]


def stick_value(axis: int) -> float:
    """The calibrated value the Run saw for that stick axis."""
    return float(input_cache.Joystick()[_STICK].axis(axis).value)


@pytest.fixture
def rig(
    input_thread_running: None,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> Iterator[Rig]:
    writes = Writes()
    # Every input claimed (the precision button too, 05 S154).
    monkeypatch.setattr(runtime, "should_forward", lambda *a, **k: True)
    monkeypatch.setattr(
        output,
        "_write_vjoy",
        lambda vid, kind, number, value: writes.add(kind, number, value) or "ok",
    )
    cfg = config.Configuration()
    cfg.set("global", "general", "refresh-axis-on-mode-change", False)
    cfg.set("global", "general", "refresh-axis-on-activation", False)
    code_runner.adopt_runtime_objects()
    saved = shared_state.current_profile
    made = Rig(tmp_path, writes)
    try:
        yield made
    finally:
        try:
            if made.running:
                made.stop()
            else:
                input_thread.call_wait(made.control.stop, timeout=10.0)
        finally:
            press(B_HOLD, False)
            shared_state.current_profile = saved
            run_scope._reset_for_tests()
            MacroManager().stop()
            code_runner.release_runtime_objects()
            # The Run's presses switch inputs on in the process-wide cache (02 S41a).
            input_cache.reset_switched()


# 1 -- save and load ---------------------------------------------------------


def test_saves_and_loads_the_same_values(rig: Rig) -> None:
    """05 S154: Shape around, Gentle at, Curvature and Output range are saved."""
    opened = rig.load()
    path = rig.tmp_path / "saved.xml"
    opened.to_xml(path)
    first = _sensitivity_props(path)
    center = [
        p for p in first if p.get("curvature") == "40" and p.get("shape") == "center"
    ]
    assert center, f"the Center 40/60 action was not saved: {first}"
    assert center[0]["output-range"] == "60"
    assert center[0]["gentle-end"] == "start"
    ends = {(p["shape"], p["gentle-end"]) for p in first if p["curvature"] == "40"}
    assert ends == {("center", "start"), ("one-end", "start"), ("one-end", "end")}
    # The shared action is one <action> in the file, not two.
    assert len([p for p in first if p["curvature"] == str(SHARED[0])]) == 1

    again = rig.load(path=path)
    item = again.get_input_item(_STICK, InputType.JoystickAxis, A_CENTER, "Default")
    assert item is not None
    data = item.action_sequences[0].root_action.get_actions()[0][0]
    assert (data.shape, data.gentle_end, data.curvature, data.output_range) == (
        "center",
        "start",
        40,
        60,
    )
    path2 = rig.tmp_path / "saved2.xml"
    again.to_xml(path2)
    key = lambda p: sorted(p.items())  # noqa: E731
    assert sorted(map(key, _sensitivity_props(path2))) == sorted(map(key, first))


def test_out_of_range_values_clamp_on_load(rig: Rig) -> None:
    """05 S151: a value outside its range is set to its nearest end."""
    opened = rig.load(profile_xml(case1=(CURVATURE_MAX + 100, OUTPUT_MIN - 5)))
    item = opened.get_input_item(_STICK, InputType.JoystickAxis, A_CENTER, "Default")
    assert item is not None
    data = item.action_sequences[0].root_action.get_actions()[0][0]
    assert (data.curvature, data.output_range) == (CURVATURE_MAX, OUTPUT_MIN)
    path = rig.tmp_path / "clamped.xml"
    opened.to_xml(path)
    saved = [
        p for p in _sensitivity_props(path) if p["curvature"] == str(CURVATURE_MAX)
    ]
    assert saved and saved[0]["output-range"] == str(OUTPUT_MIN)

    low = rig.load(profile_xml(case1=(CURVATURE_MIN - 50, OUTPUT_MAX + 50)))
    item = low.get_input_item(_STICK, InputType.JoystickAxis, A_CENTER, "Default")
    assert item is not None
    data = item.action_sequences[0].root_action.get_actions()[0][0]
    assert (data.curvature, data.output_range) == (CURVATURE_MIN, OUTPUT_MAX)


# 2 -- the Run path -----------------------------------------------------------


@pytest.mark.parametrize("raw", [16384, -16384, 32767, -32768, 0, 6000])
def test_run_path_gives_the_shaped_value(rig: Rig, raw: int) -> None:
    """05 S152: the event -> binding -> Axis Sensitivity -> Map to vJoy."""
    rig.run(rig.load())
    got = rig.move(A_CENTER, raw, 1)
    x = stick_value(A_CENTER)
    assert got == pytest.approx(expected(x, 40, 60), abs=1e-6)
    if raw == 16384:
        # 0.5 in: 0.6 * (0.6 * 0.5 + 0.4 * 0.125) = 0.21 (and not 0.5).
        assert got == pytest.approx(0.21, abs=0.01)


# 3 -- One end -----------------------------------------------------------------


@pytest.mark.parametrize(
    ("axis", "vjoy_axis", "gentle_end", "values"),
    [
        # -1 -> -1; 0 -> -1 + 2 * 0.6 * 0.35 = -0.58; +1 -> -1 + 1.2 = 0.2
        (A_START, 2, "start", (-1.0, -0.58, 0.2)),
        # -1 -> 1 - 1.2 = -0.2; 0 -> 0.58; +1 -> 1
        (A_END, 3, "end", (-0.2, 0.58, 1.0)),
    ],
)
def test_one_end_start_and_end(
    rig: Rig,
    axis: int,
    vjoy_axis: int,
    gentle_end: str,
    values: tuple[float, float, float],
) -> None:
    rig.run(rig.load())
    for raw, want in zip((-32768, 0, 32767), values):
        got = rig.move(axis, raw, vjoy_axis)
        x = stick_value(axis)
        assert got == pytest.approx(
            expected(x, 40, 60, "one-end", gentle_end), abs=1e-6
        )
        assert got == pytest.approx(want, abs=0.01), (raw, gentle_end)


# 4 -- Condition chooses Precision or Normal, one Map to vJoy -------------------


def test_held_button_condition_chooses_the_sensitivity(rig: Rig) -> None:
    """05 S80a, S154: a value shaped inside the Condition's list is what the
    Map to vJoy after it sends; the change applies at the next axis event."""
    rig.run(rig.load())
    raw = 16384

    normal = rig.move(A_COND, raw, 6)
    x = stick_value(A_COND)
    assert normal == pytest.approx(expected(x, *NORMAL), abs=1e-6)

    count = len(rig.writes.axis(6))
    press(B_HOLD, True)
    _pump(lambda: False, 0.3)
    # A button press does not re-run the axis binding (S154).
    assert len(rig.writes.axis(6)) == count

    precise = rig.move(A_COND, raw, 6)
    assert precise == pytest.approx(expected(stick_value(A_COND), *PRECISION), abs=1e-6)
    assert precise < normal - 0.2

    press(B_HOLD, False)
    _pump(lambda: False, 0.3)
    back = rig.move(A_COND, raw, 6)
    assert back == pytest.approx(normal, abs=1e-6)
    # Exactly one Map to vJoy wrote per axis event.
    assert len(rig.writes.axis(6)) == count + 2


# 5 -- one shared Axis Sensitivity on two axes -----------------------------------


def test_shared_sensitivity_changes_both_axes(rig: Rig) -> None:
    """05 S62/S63 with Axis Sensitivity: one action listed in two bindings;
    changing it changes both axes' output (at the next Run)."""
    opened = rig.load()
    datas = []
    for axis in (A_SHARED_1, A_SHARED_2):
        item = opened.get_input_item(_STICK, InputType.JoystickAxis, axis, "Default")
        assert item is not None
        datas.append(item.action_sequences[0].root_action.get_actions()[0][0])
    assert datas[0] is datas[1], "the two axes do not share one action"

    raw = 16384
    rig.run(opened)
    for axis, vjoy_axis in ((A_SHARED_1, 7), (A_SHARED_2, 8)):
        got = rig.move(axis, raw, vjoy_axis)
        assert got == pytest.approx(expected(stick_value(axis), *SHARED), abs=1e-6)
    rig.stop()

    datas[0].curvature = 90
    datas[0].output_range = 40
    rig.run(opened)
    for axis, vjoy_axis in ((A_SHARED_1, 7), (A_SHARED_2, 8)):
        got = rig.move(axis, raw, vjoy_axis)
        assert got == pytest.approx(expected(stick_value(axis), 90, 40), abs=1e-6)
    rig.stop()

    # And through a save and load: still one action, both axes follow it.
    path = rig.tmp_path / "shared.xml"
    opened.to_xml(path)
    shared = [p for p in _sensitivity_props(path) if p["curvature"] == "90"]
    assert len(shared) == 1 and shared[0]["output-range"] == "40"
