# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window end to end (spec 05 S155-S161, S127; 02 S41a).

The window's model is opened on an axis of a fake stick, set as a user
would, and saved through the Device Bindings page's model (one Undo step
per axis). The saved binding then runs: RunControl on the input thread,
dill events through EventListener -> claim gate -> EventHandler -> the
bindings' action functors, vJoy writes recorded (output._write_vjoy), as in
test_axis_sensitivity_e2e.py. Expected values come from the spec's formula
(05 S152) written out here, not from the program's own function.

Everything waits with a limit.
"""

from __future__ import annotations

import threading
import time
import uuid
from collections.abc import Callable, Iterator
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
from PySide6 import QtCore

import dill
from gremlin import (
    clock,
    code_runner,
    config,
    event_handler,
    history_modules,
    input_cache,
    input_thread,
    profile,
    run_scope,
    shared_state,
)
from gremlin.macro import MacroManager
from gremlin.modules import output, runtime, store
from gremlin.types import InputType
from test import fake_hardware
from test.unit._device_folders import put_module

fake_hardware.install(vjoy_ids=(1,))

_STICK = dill.GUID(fake_hardware.raw_guid(is_virtual=False)).uuid
_GUID = str(dill.GUID(fake_hardware.raw_guid(is_virtual=False)))
_NAME = "pJoy Pro"
_LIMIT = 3.0

# The fake stick's axes 1, 2, 3; each starts with Map to vJoy to the same axis.
A_X = 1
A_Y = 2
A_Z = 3  # also has a second, hand-added Map to vJoy (vJoy axis 5) after it
Z_EXTRA = 5
B_PREC = 20  # the precision button: read (claimed), no binding of its own
B_UNREAD = 30  # not ticked in Module Setup (S158)
KEY_SCAN = 0x1E  # the A key: the only key read

NORMAL = (40, 100)  # Quick pick "Gentle"
PRECISION = (0, 50)  # Quick pick "Half speed"
RAW = 16384  # about half-way

_CLAIMED = {("axis", A_X), ("axis", A_Y), ("axis", A_Z), ("button", B_PREC)}


# +-------------------------------------------------------------------------
# | The spec's formula (05 S152), written out independently


def expected(x: float, curvature: int, output_range: int) -> float:
    x = min(1.0, max(-1.0, x))
    k = curvature / 100.0
    s = output_range / 100.0
    return s * ((1 - k) * x + k * x**3)


# +-------------------------------------------------------------------------
# | Profile XML (the format the program saves): outputs only


def _prop(kind: str, name: str, value: object) -> str:
    return (
        f'<property type="{kind}"><name>{name}</name><value>{value}</value></property>'
    )


def _action(kind: str, body: str, mode: str = "both") -> tuple[str, str]:
    ident = str(uuid.uuid4())
    text = (
        f'<action id="{ident}" type="{kind}">{body}'
        + _prop("string", "action-label", "")
        + _prop("activation-mode", "activation-mode", mode)
        + "</action>"
    )
    return ident, text


def _vjoy_axis(number: int) -> tuple[str, str]:
    body = (
        _prop("int", "vjoy-device-id", 1)
        + _prop("int", "vjoy-input-id", number)
        + _prop("input_type", "vjoy-input-type", "axis")
        + _prop("axis_mode", "axis-mode", "absolute")
        + _prop("float", "axis-scaling", 1.0)
    )
    return _action("map-to-vjoy", body)


def profile_xml() -> str:
    library: list[str] = []
    inputs: list[str] = []
    for axis, outs in ((A_X, [A_X]), (A_Y, [A_Y]), (A_Z, [A_Z, Z_EXTRA])):
        acts = [_vjoy_axis(n) for n in outs]
        library += [text for _, text in acts]
        ids = "".join(f"<action-id>{i}</action-id>" for i, _ in acts)
        rid, rtext = _action("root", f"<actions>{ids}</actions>", mode="disallowed")
        library.append(rtext)
        inputs.append(
            f"<input><device-id>{_STICK}</device-id><input-type>axis</input-type>"
            f"<mode>Default</mode><input-id>{axis}</input-id>"
            f"<action-configuration><root-action>{rid}</root-action>"
            f"<behavior>axis</behavior></action-configuration></input>"
        )
    return (
        '<?xml version="1.0" ?><profile version="16"><inputs>'
        + "".join(inputs)
        + "</inputs><settings><startup-mode>Default</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay></settings><library>"
        + "".join(library)
        + "</library><modes><mode>Default</mode></modes>"
        "<scripts/><devices/></profile>"
    )


# +-------------------------------------------------------------------------
# | Reading the profile back


def _item(axis: int) -> Any:  # noqa: ANN401
    opened = shared_state.current_profile
    assert opened is not None
    return opened.get_input_item(_STICK, InputType.JoystickAxis, axis, "Default")


def children(axis: int) -> list[Any]:
    item = _item(axis)
    assert item is not None and item.action_sequences, f"axis {axis} has no binding"
    assert len(item.action_sequences) == 1, "the window writes one binding"
    return list(item.action_sequences[0].root_action.get_actions()[0])


def tags(axis: int) -> list[str]:
    return [a.tag for a in children(axis)]


def out_ids(axis: int) -> list[int]:
    return [a.vjoy_input_id for a in children(axis) if a.tag == "map-to-vjoy"]


def curve(data: Any) -> tuple[int, int]:  # noqa: ANN401
    assert data.tag == "axis-sensitivity", data.tag
    return int(data.curvature), int(data.output_range)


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


def key(down: bool) -> None:
    from gremlin.windows_event_hook import KeyEvent

    event_handler.EventListener()._keyboard_handler(
        KeyEvent(KEY_SCAN, False, down, False)
    )


def click(number: int) -> None:
    """A press and its release, each handled before the next."""
    press(number, True)
    _pump(lambda: False, 0.2)
    press(number, False)
    _pump(lambda: False, 0.2)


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


def stick_value(axis: int) -> float:
    return float(input_cache.Joystick()[_STICK].axis(axis).value)


def _gate(guid: object, event_type: object, hid: object, **_: object) -> bool:
    """The claim gate with Module Setup's ticks below (_CLAIMED); of the
    keyboard only KEY_SCAN is read."""
    if event_type == InputType.Keyboard:
        return isinstance(hid, tuple) and tuple(hid) == (KEY_SCAN, False)
    kind = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
    }.get(event_type, str(event_type))  # type: ignore[call-overload]
    try:
        return (kind, int(hid)) in _CLAIMED  # type: ignore[call-overload]
    except (TypeError, ValueError):
        return False


# +-------------------------------------------------------------------------
# | The window, written to contract B (agent WINMODEL)


def _set(win: Any, name: str, value: object) -> None:  # noqa: ANN401
    setter = getattr(win, "set" + name[0].upper() + name[1:], None)
    if callable(setter):
        setter(value)
    else:
        setattr(win, name, value)
    QtCore.QCoreApplication.processEvents()
    assert getattr(win, name) == value, f"{name} did not take {value!r}"


def capture(win: Any, down: Callable[[], None], up: Callable[[], None]) -> bool:  # noqa: ANN401
    """Press…: a real press through the driver side and the claim gate
    (05 S158); True when the window took it."""
    taken: list[bool] = []
    win.captureDone.connect(taken.append)
    try:
        win.startCapture()
        assert win.capturing
        down()
        _pump(lambda: bool(taken), 0.5)
        up()
        _pump(lambda: False, 0.1)
    finally:
        win.captureDone.disconnect(taken.append)
    return taken == [True]


def capture_button(win: Any, number: int) -> bool:  # noqa: ANN401
    return capture(win, lambda: press(number, True), lambda: press(number, False))


def capture_key(win: Any) -> bool:  # noqa: ANN401
    return capture(win, lambda: key(True), lambda: key(False))


class Rig:
    def __init__(self, tmp_path: Path, writes: Writes, page: Any) -> None:  # noqa: ANN401
        self.tmp_path = tmp_path
        self.writes = writes
        self.page = page
        self.control = code_runner.run_control()
        self.running = False
        self.window: Any = None

    # The profile and the Run.

    def run(self) -> None:
        opened = shared_state.current_profile
        assert opened is not None
        snap = code_runner.profile_snapshot(opened)
        input_thread.call_wait(self.control.start, snap, "Default", timeout=10.0)
        assert input_thread.call_wait(self.control.runner.is_running, timeout=_LIMIT)
        self.running = True
        _pump(lambda: run_scope.running(), 1.0)

    def stop(self) -> None:
        input_thread.call_wait(self.control.stop, timeout=10.0)
        self.running = False
        _pump(lambda: not run_scope.running(), 1.0)

    def move(self, axis: int, raw: int, vjoy_axis: int) -> float:
        before = len(self.writes.axis(vjoy_axis))
        event_handler.EventListener()._joystick_event_handler(_dill(1, axis, raw))
        assert _pump(lambda: len(self.writes.axis(vjoy_axis)) > before), (
            f"stick axis {axis} wrote nothing to vJoy axis {vjoy_axis}"
        )
        return self.writes.axis(vjoy_axis)[-1]

    # The window.

    def open(self, axis: int) -> Any:  # noqa: ANN401
        from gremlin.ui.sensitivity_window import SensitivityWindowModel

        if self.window is None:
            self.window = SensitivityWindowModel()
            for name in ("layout", "layoutModel", "pageModel"):
                if hasattr(self.window, name):
                    setattr(self.window, name, self.page)
                    break
        self.window.open(f"parent:axis:{axis}")
        QtCore.QCoreApplication.processEvents()
        return self.window

    def set_precision(self, win: Any, works: str, button: int = B_PREC) -> None:  # noqa: ANN401
        _set(win, "precisionOn", True)
        win.quickPick("precision", "Half speed")
        assert capture_button(win, button), f"Press… did not take button {button}"
        _set(win, "works", works)

    def save_axis(self, axis: int, precision: str | None = None) -> Any:  # noqa: ANN401
        win = self.open(axis)
        win.quickPick("normal", "Gentle")
        assert (win.normalCurvature, win.normalOutput) == NORMAL
        if precision:
            self.set_precision(win, precision)
            assert (win.precisionCurvature, win.precisionOutput) == PRECISION
        assert win.canSave, win.saveProblem
        assert win.save()
        QtCore.QCoreApplication.processEvents()
        return win


@pytest.fixture
def rig(
    input_thread_running: None,
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
) -> Iterator[Rig]:
    from gremlin.ui import hardware_layout
    from gremlin.ui.hardware_layout import HardwareLayoutModel

    writes = Writes()
    monkeypatch.setattr(runtime, "should_forward", _gate)
    monkeypatch.setattr(
        output,
        "_write_vjoy",
        lambda vid, kind, number, value: writes.add(kind, number, value) or "ok",
    )
    cfg = config.Configuration()
    cfg.set("global", "general", "refresh-axis-on-mode-change", False)
    cfg.set("global", "general", "refresh-axis-on-activation", False)

    # Module Setup's ticks for the stick (what the page and S158 read).
    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setattr(store, "folder", lambda: folder)
    put_module(
        folder,
        _NAME,
        {
            "kind": "control.hardware",
            "device": _NAME,
            "direction": "source",
            "claim": {"buttons": [B_PREC], "axes": [A_X, A_Y, A_Z]},
            "nodes": [],
        },
        _GUID,
    )
    device = SimpleNamespace(
        name=_NAME,
        axis_count=6,
        button_count=64,
        hat_count=0,
        axis_map=[SimpleNamespace(axis_index=n) for n in (1, 2, 3, 6, 7, 8)],
        device_guid=SimpleNamespace(uuid=_STICK),
    )
    monkeypatch.setattr(hardware_layout.hardware, "device_info", lambda guid: device)
    monkeypatch.setattr(hardware_layout, "_mapping_for", lambda device: None)
    monkeypatch.setattr(
        history_modules, "note_write", lambda path, text, old=None: None
    )
    store.discard_pending()

    code_runner.adopt_runtime_objects()
    saved = shared_state.current_profile
    path = tmp_path / "start.xml"
    path.write_text(profile_xml(), encoding="utf-8")
    opened = profile.Profile()
    opened.from_xml(path)
    shared_state.current_profile = opened

    page = HardwareLayoutModel()
    page.setDevice(_GUID, _NAME)
    made = Rig(tmp_path, writes, page)
    try:
        yield made
    finally:
        try:
            if made.running:
                made.stop()
            else:
                input_thread.call_wait(made.control.stop, timeout=10.0)
        finally:
            press(B_PREC, False)
            key(False)
            page.endPane()
            store.discard_pending()
            shared_state.current_profile = saved
            run_scope._reset_for_tests()
            MacroManager().stop()
            code_runner.release_runtime_objects()


# 1 -- Precision off ------------------------------------------------------------


def test_precision_off_writes_sensitivity_then_outputs(rig: Rig) -> None:
    """05 S156: Precision off: Axis Sensitivity (Normal), then the outputs."""
    assert tags(A_X) == ["map-to-vjoy"]
    rig.save_axis(A_X)
    assert tags(A_X) == ["axis-sensitivity", "map-to-vjoy"]
    assert curve(children(A_X)[0]) == NORMAL

    rig.run()
    got = rig.move(A_X, RAW, A_X)
    assert got == pytest.approx(expected(stick_value(A_X), *NORMAL), abs=1e-6)
    assert got < stick_value(A_X) - 0.05  # shaped, not passed through


# 2 -- While held ---------------------------------------------------------------


def test_while_held_precision_at_the_next_axis_move(rig: Rig) -> None:
    """05 S156, S154: a Condition on Pressed; TRUE Precision, FALSE Normal,
    the output once; the change applies at the next axis event."""
    rig.save_axis(A_X, precision="held")
    kids = children(A_X)
    assert [a.tag for a in kids] == ["condition", "map-to-vjoy"]
    cond = kids[0]
    assert [curve(a) for a in cond.true_actions] == [PRECISION]
    assert [curve(a) for a in cond.false_actions] == [NORMAL]

    rig.run()
    normal = rig.move(A_X, RAW, A_X)
    x = stick_value(A_X)
    assert normal == pytest.approx(expected(x, *NORMAL), abs=1e-6)

    press(B_PREC, True)
    _pump(lambda: False, 0.3)
    precise = rig.move(A_X, RAW, A_X)
    assert precise == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)

    press(B_PREC, False)
    _pump(lambda: False, 0.3)
    back = rig.move(A_X, RAW, A_X)
    assert back == pytest.approx(normal, abs=1e-6)


# 3 -- Press on, press off --------------------------------------------------------


def test_press_on_press_off_uses_switched_on(rig: Rig) -> None:
    """05 S156, S161; 02 S41a: press and release switches Precision on and
    it stays on; the next press and release switches it off."""
    rig.save_axis(A_X, precision="switched")
    assert tags(A_X) == ["condition", "map-to-vjoy"]

    rig.run()
    normal = rig.move(A_X, RAW, A_X)
    assert normal == pytest.approx(expected(stick_value(A_X), *NORMAL), abs=1e-6)

    click(B_PREC)  # on; the axis didn't move meanwhile
    precise = rig.move(A_X, RAW, A_X)
    assert precise == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)
    precise_again = rig.move(A_X, RAW + 1, A_X)
    assert precise_again == pytest.approx(
        expected(stick_value(A_X), *PRECISION), abs=1e-6
    )

    click(B_PREC)  # off
    back = rig.move(A_X, RAW, A_X)
    assert back == pytest.approx(normal, abs=1e-6)


def test_key_as_precision_button_while_held(rig: Rig) -> None:
    """05 S155, S156: a keyboard key works as the precision button."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    _set(win, "precisionOn", True)
    win.quickPick("precision", "Half speed")
    assert capture_key(win), "Press… did not take the read key"
    _set(win, "works", "held")
    assert win.canSave, win.saveProblem
    assert win.save()
    assert tags(A_X) == ["condition", "map-to-vjoy"]

    rig.run()
    normal = rig.move(A_X, RAW, A_X)
    assert normal == pytest.approx(expected(stick_value(A_X), *NORMAL), abs=1e-6)
    key(True)
    _pump(lambda: False, 0.3)
    precise = rig.move(A_X, RAW, A_X)
    assert precise == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)
    key(False)
    _pump(lambda: False, 0.3)
    assert rig.move(A_X, RAW, A_X) == pytest.approx(normal, abs=1e-6)


def test_switched_on_starts_off_at_each_run(rig: Rig) -> None:
    """02 S41a: off when Run starts."""
    rig.save_axis(A_X, precision="switched")
    rig.run()
    click(B_PREC)
    assert rig.move(A_X, RAW, A_X) == pytest.approx(
        expected(stick_value(A_X), *PRECISION), abs=1e-6
    )
    rig.stop()
    rig.run()
    assert rig.move(A_X, RAW, A_X) == pytest.approx(
        expected(stick_value(A_X), *NORMAL), abs=1e-6
    )


# 4 -- Read back ----------------------------------------------------------------


def test_reopen_reads_back_the_same_values(rig: Rig) -> None:
    """05 S157."""
    rig.save_axis(A_X, precision="switched")
    rig.window.open(f"parent:axis:{A_Y}")  # look elsewhere first
    win = rig.open(A_X)
    assert win.hasSensitivity
    assert (win.normalCurvature, win.normalOutput) == NORMAL
    assert win.precisionOn
    assert (win.precisionCurvature, win.precisionOutput) == PRECISION
    assert win.works == "switched"
    assert str(B_PREC) in win.buttonText
    assert win.canSave

    plain = rig.open(A_Y)
    assert not plain.hasSensitivity
    assert not plain.precisionOn


# 5 -- Remove -------------------------------------------------------------------


def test_remove_leaves_only_the_outputs(rig: Rig) -> None:
    """05 S159: its Condition and Axis Sensitivity go; outputs stay, in order."""
    rig.save_axis(A_Z, precision="held")
    assert tags(A_Z) == ["condition", "map-to-vjoy", "map-to-vjoy"]
    win = rig.open(A_Z)
    assert win.remove()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_Z) == ["map-to-vjoy", "map-to-vjoy"]
    assert out_ids(A_Z) == [A_Z, Z_EXTRA]

    rig.run()
    got = rig.move(A_Z, RAW, A_Z)
    assert got == pytest.approx(stick_value(A_Z), abs=1e-6)


# 6 -- Also use for -------------------------------------------------------------


def _also_key(win: Any, axis: int) -> str:  # noqa: ANN401
    for entry in win.alsoAxes:
        key = str(entry["key"])
        if key.endswith(f":{axis}") or key == str(axis):
            return key
    raise AssertionError(f"axis {axis} not offered in Also use for: {win.alsoAxes}")


def test_also_use_for_shares_one_sensitivity(rig: Rig) -> None:
    """05 S156: Also use for writes the same shared Axis Sensitivity
    actions; one edit then changes both axes."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    win.setAlsoAxis(_also_key(win, A_Y), True)
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    x_sens, y_sens = children(A_X)[0], children(A_Y)[0]
    assert x_sens is y_sens, "the two axes do not share one Axis Sensitivity"
    assert out_ids(A_X) == [A_X] and out_ids(A_Y) == [A_Y]  # own outputs

    win = rig.open(A_X)
    win.quickPick("normal", "Very gentle")
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert curve(children(A_Y)[0]) == (80, 100)

    rig.run()
    for axis in (A_X, A_Y):
        got = rig.move(axis, RAW, axis)
        assert got == pytest.approx(expected(stick_value(axis), 80, 100), abs=1e-6)


# 7 -- A hand-added action is kept -------------------------------------------------


def test_hand_added_action_is_kept_in_order(rig: Rig) -> None:
    """05 S156, S157: the axis's other actions stay, in their order."""
    rig.save_axis(A_Z, precision="held")
    assert out_ids(A_Z) == [A_Z, Z_EXTRA]
    assert not hasattr(rig.open(A_Z), "otherActions")  # round 4: gone from the window

    rig.run()
    a = rig.move(A_Z, RAW, A_Z)
    b = rig.writes.axis(Z_EXTRA)
    assert b, "the hand-added Map to vJoy wrote nothing"
    assert a == pytest.approx(expected(stick_value(A_Z), *NORMAL), abs=1e-6)
    assert b[-1] == pytest.approx(a, abs=1e-6)


# 8 -- Refusals ---------------------------------------------------------------------


def test_save_refused_while_run_is_on(rig: Rig) -> None:
    """05 S155: while the profile runs it can be looked at but not saved."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    rig.run()
    win.refresh()
    assert win.running
    assert not win.canSave
    assert not win.save()
    assert not win.remove()
    assert tags(A_X) == ["map-to-vjoy"]


def test_unread_button_refused(rig: Rig) -> None:
    """05 S158: Press… hears only claimed inputs; a button not ticked in
    Module Setup is not taken, so no button is set and Save stays off
    (S156); a claimed one is taken."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    _set(win, "precisionOn", True)
    assert not win.canSave
    assert win.saveProblem == "Press… to set the precision button."

    assert not capture_button(win, B_UNREAD)
    assert win.capturing, "an unclaimed press ended the capture"
    assert not win.canSave
    assert win.saveProblem == "Press… to set the precision button."
    assert not win.save()
    assert tags(A_X) == ["map-to-vjoy"]

    # Still listening: the claimed button is taken.
    taken: list[bool] = []
    win.captureDone.connect(taken.append)
    press(B_PREC, True)
    _pump(lambda: bool(taken), 0.5)
    press(B_PREC, False)
    win.captureDone.disconnect(taken.append)
    assert taken == [True]
    assert not win.capturing
    assert str(B_PREC) in win.buttonText
    assert win.canSave, win.saveProblem
    assert win.save()
    assert tags(A_X) == ["condition", "map-to-vjoy"]

    # Cancel ends a capture without setting a button.
    win = rig.open(A_Y)
    _set(win, "precisionOn", True)
    win.startCapture()
    win.cancelCapture()
    assert not win.capturing
    assert not win.canSave
    assert not win.save()


# 9 -- Undo -------------------------------------------------------------------------


def test_one_undo_step_per_axis(rig: Rig) -> None:
    """05 S127: Save is one Undo step per axis written; Undo puts back the
    binding as it was."""
    page = rig.page
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    win.setAlsoAxis(_also_key(win, A_Y), True)
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X)[0] == "axis-sensitivity"
    assert tags(A_Y)[0] == "axis-sensitivity"
    assert page.canUndo

    page.undo()
    changed = [axis for axis in (A_X, A_Y) if tags(axis) == ["map-to-vjoy"]]
    assert len(changed) == 1, "one Undo should put back exactly one axis"
    page.undo()
    assert tags(A_X) == ["map-to-vjoy"] and tags(A_Y) == ["map-to-vjoy"]
    page.redo()
    page.redo()
    assert tags(A_X)[0] == "axis-sensitivity"

    # Remove is one step too.
    rig.save_axis(A_Z, precision="held")
    win = rig.open(A_Z)
    assert win.remove()
    assert tags(A_Z) == ["map-to-vjoy", "map-to-vjoy"]
    page.undo()
    assert tags(A_Z) == ["condition", "map-to-vjoy", "map-to-vjoy"]
    page.undo()
    assert tags(A_Z) == ["map-to-vjoy", "map-to-vjoy"]


# 10 -- The preview: Run off (05 S160) ----------------------------------------------
#
# The window's own model on the real feed: dill events -> EventListener ->
# input cache and the input modules' claimed feed -> the window. Nothing
# runs, so nothing reaches vJoy.


def feed(win: Any, axis: int, raw: int) -> float:  # noqa: ANN401
    """Moves a stick axis (driver side) and waits for the window's live
    value; returns the value the input cache holds."""
    event_handler.EventListener()._joystick_event_handler(_dill(1, axis, raw))
    _pump(lambda: False, 0.05)
    want = stick_value(axis)
    assert _pump(lambda: win.liveValue == pytest.approx(want, abs=1e-9)), (
        f"live value {win.liveValue} did not follow the stick ({want})"
    )
    return want


def live_is(win: Any, state: str) -> bool:  # noqa: ANN401
    return _pump(lambda: win.precisionLive == state, 1.0)


def graph_at(x: float) -> int:
    """Index of the graph sample at x (101 samples over -1..1)."""
    return round((x + 1.0) / 2.0 * 100)


def check_graph(samples: list[float], fn: Callable[[float], float]) -> None:
    assert len(samples) == 101
    for i, y in enumerate(samples):
        x = -1.0 + 2.0 * i / 100
        assert y == pytest.approx(fn(x), abs=1e-6), f"graph at x={x}"


def preview_window(rig: Rig, works: str, axis: int = A_X) -> Any:  # noqa: ANN401
    """Normal Gentle, Precision Half speed on B_PREC, not saved."""
    win = rig.open(axis)
    win.quickPick("normal", "Gentle")
    rig.set_precision(win, works)
    return win


def test_preview_while_held_run_off(rig: Rig) -> None:
    """S160: Run off, While held: the claimed button held shows Precision
    on and Output now follows the Precision curve; released, off and
    Normal. Nothing is sent to vJoy."""
    win = preview_window(rig, "held")
    assert not win.running
    assert live_is(win, "off"), f"precisionLive {win.precisionLive!r} with Run off"
    assert win.previewing
    x = feed(win, A_X, RAW)
    assert win.outputNow == pytest.approx(expected(x, *NORMAL), abs=1e-6)

    press(B_PREC, True)
    assert live_is(win, "on"), "holding the precision button did not show on"
    assert win.outputNow == pytest.approx(expected(x, *PRECISION), abs=1e-6)
    x2 = feed(win, A_X, RAW // 2)
    assert win.outputNow == pytest.approx(expected(x2, *PRECISION), abs=1e-6)

    press(B_PREC, False)
    assert live_is(win, "off"), "releasing the precision button did not show off"
    assert win.outputNow == pytest.approx(expected(x2, *NORMAL), abs=1e-6)

    # The graph lines are the two curves (unsaved values).
    check_graph(win.graphNormal, lambda v: expected(v, *NORMAL))
    check_graph(win.graphPrecision, lambda v: expected(v, *PRECISION))
    assert win.dirty
    assert rig.writes.items == [], "the preview wrote to vJoy"
    assert tags(A_X) == ["map-to-vjoy"], "the preview changed the profile"


def test_preview_press_on_press_off_run_off(rig: Rig) -> None:
    """S160, 02 S41a: Run off, Press on, press off: the window's own on/off,
    flipped by each press; the input cache's switched-on stays off."""
    from gremlin.modules import inputs

    win = preview_window(rig, "switched")
    assert live_is(win, "off")
    x = feed(win, A_X, RAW)

    press(B_PREC, True)
    assert live_is(win, "on"), "the press did not switch the preview on"
    assert win.outputNow == pytest.approx(expected(x, *PRECISION), abs=1e-6)
    press(B_PREC, False)
    _pump(lambda: False, 0.3)
    assert win.precisionLive == "on", "the release switched the preview off"
    assert not inputs.button_switched_on(_STICK, B_PREC), "input cache touched"

    click(B_PREC)
    assert live_is(win, "off"), "the second press did not switch it off"
    assert win.outputNow == pytest.approx(expected(x, *NORMAL), abs=1e-6)
    assert not inputs.button_switched_on(_STICK, B_PREC)

    # Off again when Works changes, and when the window opens again.
    click(B_PREC)
    assert live_is(win, "on")
    _set(win, "works", "held")
    _set(win, "works", "switched")
    assert live_is(win, "off"), "changing Works kept the preview on"
    click(B_PREC)
    assert live_is(win, "on")
    rig.open(A_X)
    assert win.precisionLive == "", "a fresh open (nothing saved) shows a state"
    assert rig.writes.items == []


def test_preview_from_a_key_run_off(rig: Rig) -> None:
    """S160: a key as the precision button previews too (the claimed key
    feed, outside Press…)."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    _set(win, "precisionOn", True)
    win.quickPick("precision", "Half speed")
    assert capture_key(win)
    _set(win, "works", "held")
    assert live_is(win, "off")
    key(True)
    assert live_is(win, "on"), "holding the key did not show on"
    key(False)
    assert live_is(win, "off")

    _set(win, "works", "switched")
    key(True)
    assert live_is(win, "on"), "pressing the key did not switch the preview on"
    key(False)
    _pump(lambda: False, 0.3)
    assert win.precisionLive == "on"
    key(True)
    assert live_is(win, "off")
    key(False)


@pytest.mark.parametrize("works", ["held", "switched"])
def test_unclaimed_button_never_previews(
    rig: Rig, monkeypatch: pytest.MonkeyPatch, works: str
) -> None:
    """S160, 02 S43: a button not ticked in Module Setup is not heard: the
    preview stays off however it is pressed."""
    win = preview_window(rig, works)
    assert live_is(win, "off")
    claimed = _CLAIMED - {("button", B_PREC)}

    def gate(guid: object, event_type: object, hid: object, **_: object) -> bool:
        if event_type == InputType.JoystickButton:
            return ("button", int(hid)) in claimed  # type: ignore[call-overload]
        return _gate(guid, event_type, hid)

    monkeypatch.setattr(runtime, "should_forward", gate)
    press(B_PREC, True)
    _pump(lambda: False, 0.4)
    assert win.precisionLive == "off", "an unclaimed press showed Precision on"
    press(B_PREC, False)
    press(B_PREC, True)
    _pump(lambda: False, 0.4)
    assert win.precisionLive == "off"
    press(B_PREC, False)
    _pump(lambda: False, 0.2)
    assert win.precisionLive == "off"


# 11 -- The dot with Run on: the real state (05 S160) ------------------------------


def test_run_on_shows_the_real_state_held(rig: Rig) -> None:
    """Run on, While held: the dot and Output now follow the real button;
    Output now is what vJoy gets."""
    rig.save_axis(A_X, precision="held")
    rig.run()
    win = rig.open(A_X)
    assert win.running
    assert live_is(win, "off")
    assert not win.previewing
    check_graph(win.graphNormal, lambda v: expected(v, *NORMAL))
    check_graph(win.graphPrecision, lambda v: expected(v, *PRECISION))
    sent = rig.move(A_X, RAW, A_X)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)

    press(B_PREC, True)
    assert live_is(win, "on")
    sent = rig.move(A_X, RAW, A_X)
    assert sent == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)
    press(B_PREC, False)
    assert live_is(win, "off")
    sent = rig.move(A_X, RAW + 1, A_X)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)


def test_run_on_shows_the_real_state_switched(rig: Rig) -> None:
    """Run on, Press on, press off: the dot is the real switched-on state
    (02 S41a), not the window's preview."""
    from gremlin.modules import inputs

    rig.save_axis(A_X, precision="switched")
    rig.run()
    win = rig.open(A_X)
    assert live_is(win, "off")
    click(B_PREC)
    assert _pump(lambda: inputs.button_switched_on(_STICK, B_PREC), 1.0)
    assert live_is(win, "on"), "the dot did not follow the real switched-on"
    sent = rig.move(A_X, RAW, A_X)
    assert sent == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)
    click(B_PREC)
    assert live_is(win, "off")
    assert not inputs.button_switched_on(_STICK, B_PREC)


# 12 -- Advanced (Response Curve) (05 S155-S157, round 2) ----------------------------
#
# Basic -> Advanced starts from the Basic curve as 9 evenly spaced points
# (Linear: y = x). The test then moves the point at x = 0.5 down to 0.1,
# so the curve is known here without asking the program.

BENT = 0.1
BENT_INDEX = 6  # x = -1 + 2 * 6 / 8 = 0.5


def bent_points() -> list[tuple[float, float]]:
    pts = [(-1.0 + 2.0 * i / 8, -1.0 + 2.0 * i / 8) for i in range(9)]
    pts[BENT_INDEX] = (0.5, BENT)
    return pts


def piecewise(points: list[tuple[float, float]], x: float) -> float:
    """Piecewise linear through the points, flat beyond the ends."""
    if x <= points[0][0]:
        return points[0][1]
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return points[-1][1]


def bent(x: float) -> float:
    return piecewise(bent_points(), x)


def make_advanced(win: Any, which: str) -> Any:  # noqa: ANN401
    """Switches a Linear Basic curve to Advanced and bends it; returns
    the window's curve editor."""
    win.quickPick(which, "Linear")
    assert win.setKind(which, "advanced")
    QtCore.QCoreApplication.processEvents()
    assert getattr(win, f"{which}Kind") == "advanced"
    editor = getattr(win, f"{which}CurveEditor")
    assert editor is not None, f"no {which} curve editor"
    assert len(editor.controlPoints) == 9
    editor.setControlPoint(0.5, BENT, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    return editor


def rc_points(data: Any) -> list[tuple[float, float]]:  # noqa: ANN401
    assert data.tag == "response-curve", data.tag
    return [(float(p.x), float(p.y)) for p in data.curve.control_points()]


def test_advanced_preview_run_off_held(rig: Rig) -> None:
    """Run off, While held: Output now and the graph follow the Advanced
    Normal curve, and the Basic Precision curve while the button is held."""
    win = rig.open(A_X)
    make_advanced(win, "normal")
    assert win.normalPick == ""
    _set(win, "precisionOn", True)
    win.quickPick("precision", "Half speed")
    assert capture_button(win, B_PREC)
    _set(win, "works", "held")
    check_graph(win.graphNormal, bent)
    check_graph(win.graphPrecision, lambda v: expected(v, *PRECISION))

    assert live_is(win, "off")
    x = feed(win, A_X, int(0.5 * 32767))
    assert win.outputNow == pytest.approx(bent(x), abs=1e-6)
    assert win.outputNow < x - 0.3  # the bend, not the Basic line
    press(B_PREC, True)
    assert live_is(win, "on")
    assert win.outputNow == pytest.approx(expected(x, *PRECISION), abs=1e-6)
    press(B_PREC, False)
    assert live_is(win, "off")
    assert win.outputNow == pytest.approx(bent(x), abs=1e-6)
    assert win.stickTable[0]["values"][1] == round(BENT * 100)
    assert rig.writes.items == []
    assert tags(A_X) == ["map-to-vjoy"], "editing the Advanced curve wrote"


def test_advanced_saved_runs_the_response_curve(rig: Rig) -> None:
    """S156: Advanced Normal saves a Response Curve in the Condition's FALSE
    list; Run sends its value to vJoy; with Run on the window's Output now
    and graph follow the curve in use."""
    win = rig.open(A_X)
    make_advanced(win, "normal")
    rig.set_precision(win, "held")
    assert not hasattr(win, "writesSentence")  # round 4: "Save writes" is gone
    assert win.canSave, win.saveProblem
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    kids = children(A_X)
    assert [a.tag for a in kids] == ["condition", "map-to-vjoy"]
    cond = kids[0]
    assert [curve(a) for a in cond.true_actions] == [PRECISION]
    assert len(cond.false_actions) == 1
    assert rc_points(cond.false_actions[0]) == pytest.approx(bent_points())

    rig.run()
    win = rig.open(A_X)
    assert win.normalKind == "advanced"
    sent = rig.move(A_X, int(0.5 * 32767), A_X)
    x = stick_value(A_X)
    assert sent == pytest.approx(bent(x), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(x, abs=1e-9))
    assert live_is(win, "off")
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)
    check_graph(win.graphNormal, bent)

    press(B_PREC, True)
    assert live_is(win, "on")
    sent = rig.move(A_X, int(0.5 * 32767) + 1, A_X)
    assert sent == pytest.approx(expected(stick_value(A_X), *PRECISION), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)
    press(B_PREC, False)


def test_advanced_precision_run_on(rig: Rig) -> None:
    """Advanced in the Precision slot: TRUE list holds the Response Curve;
    with Run on and the button held vJoy and Output now follow it."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    _set(win, "precisionOn", True)
    make_advanced(win, "precision")
    assert win.precisionPick == ""
    assert capture_button(win, B_PREC)
    _set(win, "works", "held")
    check_graph(win.graphPrecision, bent)
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    cond = children(A_X)[0]
    assert rc_points(cond.true_actions[0]) == pytest.approx(bent_points())
    assert [curve(a) for a in cond.false_actions] == [NORMAL]

    rig.run()
    win = rig.open(A_X)
    assert win.precisionKind == "advanced"
    press(B_PREC, True)
    assert live_is(win, "on")
    sent = rig.move(A_X, int(0.5 * 32767), A_X)
    x = stick_value(A_X)
    assert sent == pytest.approx(bent(x), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(x, abs=1e-9))
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)
    press(B_PREC, False)
    assert live_is(win, "off")
    sent = rig.move(A_X, int(0.5 * 32767) + 1, A_X)
    assert sent == pytest.approx(expected(stick_value(A_X), *NORMAL), abs=1e-6)
    assert _pump(lambda: win.liveValue == pytest.approx(stick_value(A_X), abs=1e-9))
    assert win.outputNow == pytest.approx(sent, abs=1e-6)


def test_advanced_cancel_leaves_the_profile(rig: Rig) -> None:
    """S127: editing an Advanced curve and closing without Save changes
    nothing; a saved one stays as saved."""
    win = rig.open(A_X)
    make_advanced(win, "normal")
    assert win.dirty
    rig.open(A_Y)  # the window moves on: Cancel
    assert tags(A_X) == ["map-to-vjoy"]
    assert not rig.page.canUndo

    win = rig.open(A_X)
    make_advanced(win, "normal")
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    saved = rc_points(children(A_X)[0])
    win = rig.open(A_X)
    win.normalCurveEditor.setControlPoint(0.5, 0.9, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert win.dirty
    rig.open(A_Y)
    assert rc_points(children(A_X)[0]) == pytest.approx(saved), (
        "editing the window's copy changed the saved Response Curve"
    )


def test_advanced_reopen_reads_back(rig: Rig) -> None:
    """S157: a Response Curve in the slot reads back as Advanced, with its
    points; Save again is one Undo step."""
    win = rig.open(A_X)
    make_advanced(win, "normal")
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]
    rig.open(A_Y)
    win = rig.open(A_X)
    assert win.hasSensitivity
    assert win.normalKind == "advanced"
    assert win.normalCurveEditor is not None
    assert len(win.normalCurveEditor.controlPoints) == 9
    check_graph(win.graphNormal, bent)
    assert not win.dirty

    rig.page.undo()
    assert tags(A_X) == ["map-to-vjoy"]
    rig.page.redo()
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]


def test_basic_to_advanced_keeps_the_output(rig: Rig) -> None:
    """Question 4: Basic -> Advanced starts as the Basic curve in points;
    saved and run, vJoy gets the Basic curve's value within the point
    spacing (|f''| h^2 / 8 = 2.4 * 0.25^2 / 8 < 0.02 for Gentle)."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]

    rig.run()
    for part in (-0.9, -0.4, 0.1, 0.3, 0.5, 0.8, 1.0):
        raw = int(part * 32767)
        sent = rig.move(A_X, raw, A_X)
        x = stick_value(A_X)
        assert sent == pytest.approx(expected(x, *NORMAL), abs=0.02), f"at {x}"


# 13 -- Round 3: the Advanced editors' live dot (05 S155, S160; contract N) --------
#
# The window feeds each Advanced editor (normalCurveEditor /
# precisionCurveEditor): the stick's live value, its value through that
# editor's curve, filled (in use) or hollow, its colour, the other curve
# drawn faint and the Unchanged line. Normal is bent (bent()), Precision is
# Linear (y = x), so the two outputs differ and are known here.

NORMAL_COLOR = "#3e65ff"  # Style.accent
PRECISION_COLOR = "#ff7f0e"  # Style.series[3]


def two_advanced(win: Any, works: str) -> tuple[Any, Any]:  # noqa: ANN401
    """Normal Advanced and bent, Precision Advanced Linear on B_PREC."""
    normal = make_advanced(win, "normal")
    _set(win, "precisionOn", True)
    win.quickPick("precision", "Linear")
    assert win.setKind("precision", "advanced")
    QtCore.QCoreApplication.processEvents()
    precision = win.precisionCurveEditor
    assert precision is not None, "no precision curve editor"
    assert capture_button(win, B_PREC)
    _set(win, "works", works)
    return normal, precision


def editor_follows(editor: Any, x: float, out: float, in_use: bool) -> bool:  # noqa: ANN401
    """The editor's dot is at (x, out) and filled when in_use."""

    def ok() -> bool:
        return (
            editor.liveValue == pytest.approx(x, abs=1e-9)
            and editor.liveOutput == pytest.approx(out, abs=1e-6)
            and bool(editor.liveInUse) == in_use
        )

    return _pump(ok, 1.0)


def _state(editor: Any) -> str:  # noqa: ANN401
    return (
        f"liveValue={editor.liveValue} liveOutput={editor.liveOutput} "
        f"liveInUse={editor.liveInUse}"
    )


def _color(text: str) -> str:
    return str(text).lower()


def _points(curve: Any) -> list[tuple[float, float]]:  # noqa: ANN401
    points = curve["points"] if isinstance(curve, dict) else curve.points
    return [(float(p[0]), float(p[1])) for p in points]


def test_advanced_editors_live_dot_run_off(rig: Rig) -> None:
    """Run off, While held: both editors show the stick and their own
    curve's value; the one in use is filled, the other hollow, and they
    swap while the precision button is held. Colours, the faint other
    curve and the Unchanged line are set by the window."""
    win = rig.open(A_X)
    normal, precision = two_advanced(win, "held")
    assert live_is(win, "off")

    assert _color(normal.curveColor) == NORMAL_COLOR
    assert _color(precision.curveColor) == PRECISION_COLOR
    assert normal.showUnchanged and precision.showUnchanged
    # Precision on: each editor draws the other curve faint, in its colour.
    (other,) = normal.extraCurves
    assert _color(other["color"]) == PRECISION_COLOR
    pts = _points(other)
    assert len(pts) == 101
    for px, py in pts:
        assert py == pytest.approx(px, abs=1e-6), "Precision is Linear"
    (other,) = precision.extraCurves
    assert _color(other["color"]) == NORMAL_COLOR
    for px, py in _points(other):
        assert py == pytest.approx(bent(px), abs=1e-6), "Normal is the bent curve"

    x = feed(win, A_X, int(0.5 * 32767))
    assert editor_follows(normal, x, bent(x), True), _state(normal)
    assert editor_follows(precision, x, x, False), _state(precision)
    assert win.outputNow == pytest.approx(normal.liveOutput, abs=1e-6)

    press(B_PREC, True)
    assert live_is(win, "on")
    assert editor_follows(normal, x, bent(x), False), _state(normal)
    assert editor_follows(precision, x, x, True), _state(precision)
    x2 = feed(win, A_X, int(-0.3 * 32767))
    assert editor_follows(precision, x2, x2, True), _state(precision)
    assert editor_follows(normal, x2, bent(x2), False), _state(normal)
    assert win.outputNow == pytest.approx(precision.liveOutput, abs=1e-6)

    press(B_PREC, False)
    assert live_is(win, "off")
    assert editor_follows(normal, x2, bent(x2), True), _state(normal)
    assert editor_follows(precision, x2, x2, False), _state(precision)
    assert rig.writes.items == []
    assert tags(A_X) == ["map-to-vjoy"], "the live dot changed the profile"


def test_advanced_editor_live_dot_without_precision(rig: Rig) -> None:
    """Precision off: the one editor is in use (filled), follows the stick,
    and draws no other curve."""
    win = rig.open(A_X)
    normal = make_advanced(win, "normal")
    assert not win.precisionOn
    assert win.precisionCurveEditor is None
    x = feed(win, A_X, int(0.5 * 32767))
    assert editor_follows(normal, x, bent(x), True), _state(normal)
    assert list(normal.extraCurves) == []
    assert normal.showUnchanged


def test_advanced_editors_live_dot_run_on(rig: Rig) -> None:
    """Run on, saved: the reopened editors follow the stick; the dot's
    output on the curve in use is what vJoy gets, and it moves to the
    other editor while the precision button is held."""
    win = rig.open(A_X)
    two_advanced(win, "held")
    assert win.canSave, win.saveProblem
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["condition", "map-to-vjoy"]

    rig.run()
    win = rig.open(A_X)
    assert win.running
    normal, precision = win.normalCurveEditor, win.precisionCurveEditor
    assert normal is not None and precision is not None
    sent = rig.move(A_X, int(0.5 * 32767), A_X)
    x = stick_value(A_X)
    assert sent == pytest.approx(bent(x), abs=1e-6)
    assert editor_follows(normal, x, sent, True), _state(normal)
    assert editor_follows(precision, x, x, False), _state(precision)

    press(B_PREC, True)
    assert live_is(win, "on")
    sent = rig.move(A_X, int(0.5 * 32767) + 1, A_X)
    x = stick_value(A_X)
    assert sent == pytest.approx(x, abs=1e-6)
    assert editor_follows(precision, x, sent, True), _state(precision)
    assert editor_follows(normal, x, bent(x), False), _state(normal)
    press(B_PREC, False)
    assert live_is(win, "off")
    sent = rig.move(A_X, int(0.5 * 32767) + 2, A_X)
    assert editor_follows(normal, stick_value(A_X), sent, True), _state(normal)


# 14 -- Round 4 (05 S155-S161, contract T) ------------------------------------------


def mirror(x: float, curvature: int, output_range: int) -> float:
    """Curvature -c is the inverse of +c (05 S152, round 4), written out
    here by bisection: the g with f_c(g) = |x| (odd-symmetric for Center)."""
    k = abs(curvature) / 100.0
    s = output_range / 100.0
    target = min(1.0, abs(x))
    low, high = 0.0, 1.0
    for _ in range(80):
        mid = (low + high) / 2.0
        if (1 - k) * mid + k * mid**3 < target:
            low = mid
        else:
            high = mid
    return s * (low if x >= 0 else -low)


def test_live_value_is_seeded_at_open_when_the_axis_was_seen(rig: Rig) -> None:
    """Q1: the last known value of a claimed axis shows at once, with no
    new stick movement and Run off."""
    event_handler.EventListener()._joystick_event_handler(_dill(1, A_X, RAW))
    _pump(lambda: False, 0.1)
    want = stick_value(A_X)
    assert want != 0.0
    win = rig.open(A_X)
    assert win.liveValue == pytest.approx(want, abs=1e-9)
    assert not rig.running


def test_live_value_not_seeded_for_an_unclaimed_axis(
    rig: Rig, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Q1, 02 S43: the claim gate applies; an axis not ticked in Module
    Setup shows no value however often it moved."""
    event_handler.EventListener()._joystick_event_handler(_dill(1, A_Y, RAW))
    _pump(lambda: False, 0.1)
    claimed = _CLAIMED - {("axis", A_Y)}

    def gate(guid: object, event_type: object, hid: object, **_: object) -> bool:
        if event_type == InputType.JoystickAxis:
            return ("axis", int(hid)) in claimed  # type: ignore[call-overload]
        return _gate(guid, event_type, hid)

    monkeypatch.setattr(runtime, "should_forward", gate)
    win = rig.open(A_Y)
    assert win.liveValue != win.liveValue  # NaN


def test_advanced_edited_only_after_a_change(rig: Rig) -> None:
    """Q2: Advanced -> Basic asks only when the Advanced curve was edited."""
    win = rig.open(A_X)
    win.quickPick("normal", "Linear")
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    assert not win.advancedEdited("normal"), "unedited Advanced asked"
    win.normalCurveEditor.setControlPoint(0.5, BENT, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert win.advancedEdited("normal")
    assert not win.advancedEdited("precision")

    assert win.save()
    QtCore.QCoreApplication.processEvents()
    win = rig.open(A_X)  # read back from the profile: starts as it was
    assert win.normalKind == "advanced"
    assert not win.advancedEdited("normal")
    win.normalCurveEditor.setControlPoint(0.5, 0.9, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert win.advancedEdited("normal")
    # Putting the point back is no edit.
    win.normalCurveEditor.setControlPoint(0.5, BENT, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert not win.advancedEdited("normal")


def test_remove_is_one_undo_step_and_keeps_the_rest(rig: Rig) -> None:
    """S159, S127: Remove takes the Condition and Axis Sensitivity off, keeps
    the hand-added output, and one Undo puts both back."""
    rig.save_axis(A_Z, precision="held")
    win = rig.open(A_Z)
    assert win.remove()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_Z) == ["map-to-vjoy", "map-to-vjoy"]
    assert out_ids(A_Z) == [A_Z, Z_EXTRA]
    assert not rig.open(A_Z).hasSensitivity
    rig.page.undo()  # one step
    assert tags(A_Z) == ["condition", "map-to-vjoy", "map-to-vjoy"]
    assert out_ids(A_Z) == [A_Z, Z_EXTRA]
    rig.page.redo()
    assert tags(A_Z) == ["map-to-vjoy", "map-to-vjoy"]


@pytest.mark.parametrize("curvature", [-80, -25, -100])
def test_negative_curvature_saved_and_run_mirrors_the_positive(
    rig: Rig, curvature: int
) -> None:
    """D2 (round 4): Curvature below 0 is the inverse of the matching
    positive curve; saved, read back and run, vJoy gets it."""
    win = rig.open(A_X)
    win.setNormalCurvature(curvature)
    QtCore.QCoreApplication.processEvents()
    assert win.normalCurvature == curvature
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert curve(children(A_X)[0]) == (curvature, 100)
    assert rig.open(A_X).normalCurvature == curvature

    rig.run()
    for raw in (RAW, 8000, 30000, 1000):
        got = rig.move(A_X, raw, A_X)
        x = stick_value(A_X)
        assert got == pytest.approx(mirror(x, curvature, 100), abs=1e-6), (raw, x)
        # The mirror identity: the matching positive curve undoes it.
        assert expected(got, -curvature, 100) == pytest.approx(x, abs=1e-6)
        assert abs(got) >= abs(x) - 1e-9, "a negative curvature is quicker"
