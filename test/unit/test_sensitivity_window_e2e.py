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

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
from PySide6 import QtCore
from rust_response_curve import editor as _ed  # pyright: ignore[reportMissingImports]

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


def _has(win: Any, name: str) -> bool:  # noqa: ANN401
    """The Rust model has a property or method of that name (the helper
    answers every name, so hasattr cannot say)."""
    meta = win.m.metaObject()
    if meta.indexOfProperty(name) >= 0:
        return True
    return any(
        bytes(meta.method(i).name().data()).decode() == name
        for i in range(meta.methodCount())
    )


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
        from rust_sensitivity import (  # pyright: ignore[reportMissingImports]  (test/)
            SensitivityWindowModel,
        )

        if self.window is None:
            self.window = SensitivityWindowModel()
            for name in ("layout", "layoutModel", "pageModel"):
                if hasattr(self.window, name):
                    setattr(self.window, name, getattr(self.page, "model", self.page))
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
    from gremlin.modules import hardware
    from gremlin.ui import rust_install
    from test.unit.hardware_page_helper import HardwarePage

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
    monkeypatch.setattr(hardware, "device_info", lambda guid: device)
    monkeypatch.setattr(
        rust_install._HardwareBackend, "mapping_name", lambda self, g, k, h: None
    )
    monkeypatch.setattr(
        history_modules, "note_write", lambda path, text, old=None: None
    )
    store.discard_pending()
    # A test before this one may have left a button switched on in the
    # process-wide input cache; only a Run start clears it (02 S41a).
    input_cache.reset_switched()

    code_runner.adopt_runtime_objects()
    saved = shared_state.current_profile
    path = tmp_path / "start.xml"
    path.write_text(profile_xml(), encoding="utf-8")
    opened = profile.Profile()
    opened.from_xml(path)
    shared_state.current_profile = opened

    page = HardwarePage()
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
            if made.window is not None:
                made.window.layout = None  # before the page's model goes
            page.endPane()
            store.discard_pending()
            shared_state.current_profile = saved
            run_scope._reset_for_tests()
            input_cache.reset_switched()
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
    assert not _has(rig.open(A_Z), "otherActions")  # round 4: gone from the window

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
BENT_INDEX = 2  # x = 0.5, the point added to the 3-point Piecewise Linear line


def bent_points() -> list[tuple[float, float]]:
    # Advanced now starts as a 3-point smooth Bezier (x = -1, 0, 1); the
    # tests switch it to Piecewise Linear (same points) and add (0.5, BENT).
    return [(-1.0, -1.0), (0.0, 0.0), (0.5, BENT), (1.0, 1.0)]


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
    editor = _ed(getattr(win, f"{which}CurveEditor"))
    assert editor is not None, f"no {which} curve editor"
    assert len(editor.controlPoints) == 3
    # Picking a type loads its default S (05 S169): (-1,-1), (-0.5,..),
    # (0,0), (0.5,..), (1,1). Drop (-0.5,..) and bend (0.5,..).
    editor.curveType = "Piecewise Linear"
    assert len(editor.controlPoints) == 5
    editor.removeControlPoint(1)
    editor.setControlPoint(0.0, 0.0, 1, False)
    editor.setControlPoint(0.5, BENT, 2, False)
    assert len(editor.controlPoints) == 4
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
    assert not _has(win, "writesSentence")  # round 4: "Save writes" is gone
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
    _ed(win.normalCurveEditor).setControlPoint(0.5, 0.9, BENT_INDEX, False)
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
    assert _ed(win.normalCurveEditor) is not None
    assert len(_ed(win.normalCurveEditor).controlPoints) == len(bent_points())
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
    precision = _ed(win.precisionCurveEditor)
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
    assert _ed(win.precisionCurveEditor) is None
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
    normal, precision = _ed(win.normalCurveEditor), _ed(win.precisionCurveEditor)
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


def test_advanced_edit_is_kept_across_basic_and_reopen_reads_saved(rig: Rig) -> None:
    """Round 5: Advanced -> Basic never asks and keeps the edit; a reopen
    reads the saved curve."""
    win = rig.open(A_X)
    win.quickPick("normal", "Linear")
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    _ed(win.normalCurveEditor).setControlPoint(0.5, BENT, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert win.setKind("normal", "basic")
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor))[BENT_INDEX][1] == pytest.approx(BENT)

    assert win.save()
    QtCore.QCoreApplication.processEvents()
    win = rig.open(A_X)  # read back from the profile: starts as it was
    assert win.normalKind == "advanced"
    _ed(win.normalCurveEditor).setControlPoint(0.5, 0.9, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    assert win.setKind("normal", "basic")  # no question; the edit is kept
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor))[BENT_INDEX][1] == pytest.approx(0.9)
    rig.open(A_Y)  # Cancel drops it
    win = rig.open(A_X)
    assert ed_points(_ed(win.normalCurveEditor))[BENT_INDEX][1] == pytest.approx(BENT)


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


# 14 -- Round 5: the window's own Undo / Redo and menu (05 S155; contract V, Y) ------
#
# Edits are unsaved until Save: undo, redo, copy, reset and revert only move
# the window's own copy. Each test checks the profile where it matters.

VERY_GENTLE = (80, 100)


def ed_points(editor: Any) -> list[tuple[float, float]]:  # noqa: ANN401
    return [(float(p.center.x()), float(p.center.y())) for p in editor.controlPoints]


def step(win: Any) -> None:  # noqa: ANN401
    """A change ended (the QML calls this on release)."""
    win.commitStep()
    QtCore.QCoreApplication.processEvents()


def undo_all(win: Any) -> int:  # noqa: ANN401
    count = 0
    while win.canUndo:
        win.undo()
        QtCore.QCoreApplication.processEvents()
        count += 1
        assert count < 60, "undo never ran out of steps"
    return count


def redo_all(win: Any) -> int:  # noqa: ANN401
    count = 0
    while win.canRedo:
        win.redo()
        QtCore.QCoreApplication.processEvents()
        count += 1
        assert count < 60, "redo never ran out of steps"
    return count


def basics(win: Any) -> tuple[Any, ...]:  # noqa: ANN401
    return (
        win.normalCurvature,
        win.normalOutput,
        win.precisionOn,
        win.precisionCurvature,
        win.precisionOutput,
    )


def test_undo_all_then_save_writes_what_was_there(rig: Rig) -> None:
    """Several edits, undo them all: the window is as opened and Save
    writes what the axis already had; redo brings them back."""
    rig.save_axis(A_X)
    before = list(tags(A_X))
    page_undo = rig.page.canUndo
    win = rig.open(A_X)
    assert not win.canUndo and not win.canRedo
    start = basics(win)
    assert start[:2] == NORMAL

    win.quickPick("normal", "Very gentle")
    step(win)
    _set(win, "precisionOn", True)
    step(win)
    win.quickPick("precision", "Half speed")
    step(win)
    edited = basics(win)
    assert edited[:2] == VERY_GENTLE and edited[2] is True
    assert win.dirty and win.canUndo and not win.canRedo
    assert tags(A_X) == before and rig.page.canUndo == page_undo, (
        "nothing may reach the profile"
    )

    assert undo_all(win) >= 1
    assert basics(win) == start
    assert not win.dirty and not win.canUndo and win.canRedo
    assert tags(A_X) == before

    assert redo_all(win) >= 1
    assert basics(win) == edited
    assert win.dirty and win.canUndo and not win.canRedo

    undo_all(win)
    assert win.canSave, win.saveProblem
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == before
    assert curve(children(A_X)[0]) == NORMAL
    assert not win.canUndo and not win.canRedo, "Save clears the window's undo"


def test_a_drag_is_one_step(rig: Rig) -> None:
    """Many setter calls and one commitStep are one undo step."""
    win = rig.open(A_X)
    assert not win.canUndo
    for value in range(5, 70, 5):
        win.setNormalCurvature(value)
    QtCore.QCoreApplication.processEvents()
    assert win.normalCurvature == 65
    step(win)
    assert win.canUndo
    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert win.normalCurvature == 0, "one undo should undo the whole drag"
    assert not win.canUndo and win.canRedo
    win.redo()
    QtCore.QCoreApplication.processEvents()
    assert win.normalCurvature == 65
    assert not win.canRedo


def test_a_new_step_clears_redo(rig: Rig) -> None:
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    step(win)
    win.undo()
    assert win.canRedo
    win.quickPick("normal", "Very gentle")
    step(win)
    assert not win.canRedo
    assert (win.normalCurvature, win.normalOutput) == VERY_GENTLE


def test_open_clears_undo(rig: Rig) -> None:
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    step(win)
    assert win.canUndo
    win = rig.open(A_Y)
    assert not win.canUndo and not win.canRedo


def test_undo_of_an_advanced_point_edit(rig: Rig) -> None:
    """The Advanced copy comes back with the step, the editor shows it and
    Save writes it."""
    rig.save_axis(A_X)
    win = rig.open(A_X)
    editor = make_advanced(win, "normal")
    step(win)
    bent_pts = ed_points(_ed(win.normalCurveEditor))
    assert bent_pts == pytest.approx(bent_points())

    _ed(win.normalCurveEditor).setControlPoint(0.5, 0.9, BENT_INDEX, False)
    QtCore.QCoreApplication.processEvents()
    step(win)
    moved = ed_points(_ed(win.normalCurveEditor))
    assert moved[BENT_INDEX][1] == pytest.approx(0.9)

    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "advanced"
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(bent_pts)
    check_graph(win.graphNormal, bent)
    assert win.dirty

    win.redo()
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor))[BENT_INDEX][1] == pytest.approx(0.9)
    assert tags(A_X) == ["axis-sensitivity", "map-to-vjoy"], "nothing saved yet"

    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]
    assert rc_points(children(A_X)[0]) == pytest.approx(bent_points())

    # Undo back past the switch to Advanced: Basic again.
    win = rig.open(A_X)
    assert win.normalKind == "advanced"
    del editor


def test_undo_past_switch_to_advanced_restores_basic(rig: Rig) -> None:
    rig.save_axis(A_X)
    win = rig.open(A_X)
    assert win.normalKind == "basic"
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    step(win)
    assert win.normalKind == "advanced"
    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "basic"
    assert (win.normalCurvature, win.normalOutput) == NORMAL
    assert not win.dirty
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert curve(children(A_X)[0]) == NORMAL


def test_revert_to_saved_is_undoable(rig: Rig) -> None:
    rig.save_axis(A_X, precision="held")
    win = rig.open(A_X)
    saved = basics(win)
    win.quickPick("normal", "Very gentle")
    step(win)
    _set(win, "precisionOn", False)
    step(win)
    changed = basics(win)
    assert changed != saved and win.dirty

    win.revertToSaved()
    QtCore.QCoreApplication.processEvents()
    assert basics(win) == saved
    assert win.works == "held" and str(B_PREC) in win.buttonText
    assert not win.dirty
    assert win.canUndo, "Revert to Saved is one undoable step"

    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert basics(win) == changed
    assert win.dirty
    win.redo()
    QtCore.QCoreApplication.processEvents()
    assert basics(win) == saved
    assert not win.dirty
    assert children(A_X)[0].tag == "condition", "profile untouched by Revert"


def test_reset_to_linear_is_one_step(rig: Rig) -> None:
    rig.save_axis(A_X)
    win = rig.open(A_X)
    win.resetToLinear("normal")
    QtCore.QCoreApplication.processEvents()
    assert (win.normalCurvature, win.normalOutput) == (0, 100)
    assert win.dirty and win.canUndo
    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert (win.normalCurvature, win.normalOutput) == NORMAL
    assert not win.dirty


def test_reset_advanced_to_straight_line(rig: Rig) -> None:
    win = rig.open(A_X)
    make_advanced(win, "normal")
    step(win)
    win.resetToLinear("normal")
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "advanced"
    pts = ed_points(_ed(win.normalCurveEditor))
    assert all(abs(x - y) < 1e-6 for x, y in pts), pts
    win.undo()
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(bent_points())


def test_copy_normal_to_precision_then_save(rig: Rig) -> None:
    """Both slots equal in the profile, and at vJoy with the button held
    or not."""
    win = rig.open(A_X)
    win.quickPick("normal", "Gentle")
    _set(win, "precisionOn", True)
    win.quickPick("precision", "Half speed")
    assert capture_button(win, B_PREC)
    _set(win, "works", "held")
    step(win)
    assert (win.precisionCurvature, win.precisionOutput) == PRECISION

    win.copyCurve("normal", "precision")
    QtCore.QCoreApplication.processEvents()
    assert (win.precisionCurvature, win.precisionOutput) == NORMAL
    assert win.precisionKind == win.normalKind
    assert win.canUndo
    assert tags(A_X) == ["map-to-vjoy"], "nothing saved yet"

    assert win.save()
    QtCore.QCoreApplication.processEvents()
    cond = children(A_X)[0]
    assert cond.tag == "condition"
    assert [curve(a) for a in cond.true_actions] == [NORMAL]
    assert [curve(a) for a in cond.false_actions] == [NORMAL]

    rig.run()
    idle = rig.move(A_X, RAW, A_X)
    assert idle == pytest.approx(expected(stick_value(A_X), *NORMAL), abs=1e-6)
    press(B_PREC, True)
    _pump(lambda: False, 0.3)
    held = rig.move(A_X, RAW, A_X)
    assert held == pytest.approx(idle, abs=1e-6)
    press(B_PREC, False)


def test_copy_advanced_normal_to_precision(rig: Rig) -> None:
    win = rig.open(A_X)
    make_advanced(win, "normal")
    _set(win, "precisionOn", True)
    assert capture_button(win, B_PREC)
    _set(win, "works", "held")
    win.copyCurve("normal", "precision")
    QtCore.QCoreApplication.processEvents()
    assert win.precisionKind == "advanced"
    assert ed_points(_ed(win.precisionCurveEditor)) == pytest.approx(bent_points())
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    cond = children(A_X)[0]
    assert [rc_points(a) for a in cond.true_actions] == [pytest.approx(bent_points())]
    assert [rc_points(a) for a in cond.false_actions] == [pytest.approx(bent_points())]


# +-------------------------------------------------------------------------
# | Curve type changes, end points and live values through the real window
# | (contract claude/plans/curve-smooth-and-tracing-contract.md, issues 1-4).
# | One subprocess drives the real SensitivityWindow.qml, the real model and
# | the real Response Curve editor with real mouse events (QTest) and
# | sys.excepthook / Qt message recording; the tests read its RESULT.

_CURVE_SCRIPT = r'''# Scratch repro 2: real mouse clicks; where do clicks stop
# reaching buttons?
from __future__ import annotations

import importlib.util
import json
import os
import sys
import time
from pathlib import Path

ROOT = Path(sys.argv[1])
os.environ["QT_QUICK_CONTROLS_STYLE"] = "GremlinStyle"
sys.path.insert(0, str(ROOT))

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml, QtQuick, QtTest  # noqa: E402

import gremlin.ui.model_factory  # noqa: E402, F401
import gremlin.ui.window_placement  # noqa: E402, F401
import gremlin.ui.device  # noqa: E402, F401  (Gremlin.Device, the QML imports it)
from gremlin.ui import rust_action_editors, rust_install  # noqa: E402
import shiboken6  # noqa: E402
import action_plugins.response_curve.model as rc  # noqa: E402, F401
from gremlin import rust_ui  # noqa: E402

warnings: list[str] = []
QtCore.qInstallMessageHandler(lambda m, c, msg: warnings.append(msg))


class FakeBackend(QtCore.QObject):
    changed = QtCore.Signal()
    uiScale = QtCore.Property(int, fget=lambda self: 100, notify=changed)


app = QtGui.QGuiApplication([sys.argv[0]])
engine = QtQml.QQmlEngine()
_backend = FakeBackend()
engine.rootContext().setContextProperty("backend", _backend)
engine.addImportPath(str(ROOT / "theme"))
engine.addImportPath(str(ROOT / "qml"))
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style", 1, 0, "Style",
)
QtCore.QDir.addSearchPath("core_plugins", str(ROOT / "action_plugins"))
# The editor's QML types (ResponseCurveModel, Deadzone) are the Rust module's.
rust_ui.load()
# The window's Python backend (the model made by the QML needs it).
rust_install.install_defaults()


def settle(ms: int = 200) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


component = QtQml.QQmlComponent(
    engine,
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "SensitivityWindow.qml")),
)
win = component.createWithInitialProperties(
    {"deviceGuid": "{guid}", "deviceName": "Test Stick", "inputTitle": "X Axis",
     "mode": "Default", "inputKey": "parent:axis:1"}
)
assert win is not None, [e.toString() for e in component.errors()]
win.setProperty("minimumWidth", 1)
win.setProperty("minimumHeight", 1)
win.resize(1400, 1100)
win.show()
settle(600)
ctx = QtQml.QQmlEngine.contextForObject(win)


def ev(code):
    v = QtQml.QQmlExpression(ctx, win, code).evaluate()
    return v[0] if isinstance(v, tuple) else v


class _RustModel:
    """The Rust SensitivityWindowModel the QML made, read as the old Python
    model was: properties by name, slots through the Rust module, and the
    few private reaches the script had (undo depth, editors, live value)."""

    def __init__(self, raw):
        self.__dict__["raw"] = raw

    def _record(self):
        address = int(shiboken6.getCppPointer(self.raw)[0])
        return rust_install.sensitivity_records[address]

    def __getattr__(self, name):
        raw = self.__dict__["raw"]
        if name == "_undo":
            return _Depth(raw, "_undoDepth")
        if name == "_editors":
            return self._record().editors
        if name == "_also":
            return list(raw.property("alsoAxes") or [])
        if raw.metaObject().indexOfProperty(name) >= 0:
            return raw.property(name)
        found = rust_action_editors._meta_method(raw, name)
        if found is None:
            raise AttributeError(name)
        return found

    def __setattr__(self, name, value):
        raw = self.__dict__["raw"]
        if name == "_also":
            rust_action_editors.invoke(raw, "_setAlsoRowsForTest", json.dumps(value))
        elif name == "_live_pending":
            rust_action_editors.invoke(raw, "heardAxis", float(value))
        else:
            raw.setProperty(name, value)

    def _flush_live(self):
        rust_action_editors.invoke(self.raw, "flushLive")


class _Depth:
    def __init__(self, raw, name):
        self.raw, self.name = raw, name

    def __len__(self):
        return int(rust_action_editors.invoke(self.raw, self.name))


model = _RustModel(ev("_model"))


def walk(item, out):
    out.append(item)
    for c in item.childItems():
        walk(c, out)
    return out


def all_items():
    return walk(win.contentItem().parentItem() or win.contentItem(), [])


def find(name):
    for it in all_items():
        if it.objectName() == name:
            return it
    return None


def cls(o):
    return o.metaObject().className()


def visible_on_screen(it):
    return bool(it.isVisible()) and it.width() > 0 and it.height() > 0


def center(it):
    p = it.mapToScene(QtCore.QPointF(it.width() / 2, it.height() / 2))
    return QtCore.QPoint(int(p.x()), int(p.y()))


def click_at(pt, button=QtCore.Qt.MouseButton.LeftButton):
    QtTest.QTest.mouseClick(win, button, QtCore.Qt.KeyboardModifier.NoModifier, pt)
    settle(150)


def click(it, button=QtCore.Qt.MouseButton.LeftButton):
    click_at(center(it), button)


def editor_item():
    ld = find("sensitivity_normalCurveEditor")
    return ld.property("item") if ld is not None else None


def editor_combo():
    root = editor_item()
    for it in walk(root, []):
        if "ComboBox" in cls(it) and it.property("count") == 3:
            return it
    return None



import traceback
errs = []
def _hook(t, v, tb):
    errs.append("".join(traceback.format_exception(t, v, tb)))
sys.excepthook = _hook
L = QtCore.Qt.MouseButton.LeftButton; NM = QtCore.Qt.KeyboardModifier.NoModifier
R = {}

def controls():
    root = editor_item()
    if not root:
        return []
    return [it for it in walk(root, [])
            if cls(it).startswith(("PointControl", "HandleControl"))]

def kinds():
    return sorted({cls(c).split("_QML")[0] for c in controls()})

def drag(it, dx, dy):
    c = center(it)
    QtTest.QTest.mousePress(win, L, NM, c); settle(30)
    for i in range(1, 9):
        p = QtCore.QPointF(c.x() + dx * i / 8, c.y() + dy * i / 8)
        QtGui.QGuiApplication.sendEvent(win, QtGui.QMouseEvent(
            QtCore.QEvent.Type.MouseMove, p, p, win.mapToGlobal(p),
            QtCore.Qt.MouseButton.NoButton, L, NM))
        settle(20)
    QtTest.QTest.mouseRelease(
        win, L, NM, QtCore.QPoint(int(c.x() + dx), int(c.y() + dy)))
    settle(300)

def live(v):
    model._live_pending = v; model._flush_live(); settle(40)

def safe(fn):
    try:
        return fn()
    except Exception as exc:  # noqa: BLE001
        return "RAISES " + type(exc).__name__ + ": " + str(exc)

XS = [-1.0, -0.8, -0.45, -0.1, 0.0, 0.25, 0.5, 0.9, 1.0]
def curve():
    return model._editors["normal"].action_data.curve
def values():
    c = curve()
    return [safe(lambda x=x: float(c(x))) for x in XS]

click(find("sensitivityKindAdvanced")); settle(300)
ed = model._editors["normal"]
R["xs"] = XS
R["basic_to_advanced"] = {"type": type(curve()).__name__, "ys": values(),
                          "controls": kinds()}

combo = [it for it in walk(editor_item(), [])
         if "ComboBox" in cls(it) and it.property("count") == 3][0]
# Each type keeps its own curve now: reset the Basic-derived Bezier to its
# default S first, so coming back to it checks the default S.
ed.resetToDefault(); settle(200)
R["types"] = {}
for name in ["Cubic Spline", "Piecewise Linear", "Cubic Bezier Spline"]:
    click(combo)
    item = [it for it in all_items()
            if it.property("text") == name and it.isVisible()][0]
    click(item); settle(300)
    R["types"][name] = {"type": type(curve()).__name__, "ys": values(),
                         "controls": kinds()}

# 3: drag the point at the grid centre (0, 0)
vc = center(find("responseCurveVis"))
mid = min(controls(), key=lambda it: (center(it).x() - vc.x()) ** 2
          + (center(it).y() - vc.y()) ** 2)
before = values()
drag(mid, 20, -30)
R["drag"] = {"before": before, "after": values(), "ctl": cls(mid).split("_QML")[0]}

# 4: choose point 0 (an end point), change it as the Chosen Point boxes do
ed.selectedPoint = 0; settle(100)
R["end_point"] = {}
R["end_point"]["call"] = safe(lambda: ed.updateSelectedPoint(0.1, 0.2) or "ok")
settle(200)
R["end_point"]["x0"] = safe(lambda: float(curve().control_points()[0].center.x))
R["end_point"]["ys"] = values()
live_out = {}
for v in (-0.45, 0.25):
    live(v)
    live_out[str(v)] = {"liveValue": model.liveValue,
                         "outputNow": safe(lambda: model.outputNow),
                        "table": safe(lambda: [r["values"] for r in model.stickTable]),
                        "graph": safe(lambda: len(model.graphNormal))}
R["end_point"]["live"] = live_out

# 5: Basic (no question, the curve is kept), live values, Precision switch
click(find("sensitivityKindBasic")); settle(200)
R["basic"] = {"normalKind": model.normalKind,
            "asked": find("confirmAction") is not None}
live(0.2); live(-0.4)
R["basic"]["liveValue"] = model.liveValue
sw_ = find("sensitivityPrecisionSwitch")
R["precision"] = []
for i in range(2):
    click(sw_)
    R["precision"].append({"on": model.precisionOn,
                           "checked": bool(sw_.property("checked"))})
R["errors"] = [e.strip().splitlines()[-1] for e in errs]
R["warnings"] = [w[:200] for w in dict.fromkeys(warnings) if "font" not in w.lower()]
print("RESULT " + json.dumps(R, default=str), flush=True)
os._exit(0)
'''


@pytest.fixture(scope="module")
def curve_run(tmp_path_factory: pytest.TempPathFactory) -> dict[str, Any]:
    import json
    import os
    import sys

    root = Path(__file__).resolve().parents[2]
    home = tmp_path_factory.mktemp("curve_home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "curve_drive.py"
    script.write_text(_CURVE_SCRIPT, encoding="utf-8")
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(script), str(root)],
        cwd=str(root),
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=150,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.stdout[-2000:], done.stderr[-2000:])
    return json.loads(lines[-1][len("RESULT ") :])


def _is_straight(run: dict[str, Any], ys: list[Any]) -> None:
    for x, y in zip(run["xs"], ys, strict=True):
        assert isinstance(y, float), y
        assert y == pytest.approx(x, abs=1e-6)


def test_basic_to_advanced_is_a_smooth_bezier_matching_basic(
    curve_run: dict[str, Any],
) -> None:
    step = curve_run["basic_to_advanced"]
    assert step["type"] == "CubicBezierSpline"
    _is_straight(curve_run, step["ys"])
    assert step["controls"] == ["HandleControl"]


def _s_curve(x: float) -> float:
    """The default shape each Curve type loads (05 S169)."""
    return 0.5 * x + 0.5 * x**3


def _s_piecewise(x: float) -> float:
    """The default S drawn as Piecewise Linear: straight between the five
    points at x = -1, -0.5, 0, 0.5, 1."""
    knots = [-1.0, -0.5, 0.0, 0.5, 1.0]
    for a, b in zip(knots, knots[1:], strict=False):
        if a <= x <= b:
            ya, yb = _s_curve(a), _s_curve(b)
            return ya + (yb - ya) * (x - a) / (b - a)
    return _s_curve(x)


@pytest.mark.parametrize(
    ("name", "kind", "control"),
    [
        ("Cubic Spline", "CubicSpline", "PointControl"),
        ("Piecewise Linear", "PiecewiseLinear", "PointControl"),
        ("Cubic Bezier Spline", "CubicBezierSpline", "HandleControl"),
    ],
)
def test_picking_a_curve_type_loads_its_default_s_with_the_right_dots(
    curve_run: dict[str, Any], name: str, kind: str, control: str
) -> None:
    step = curve_run["types"][name]
    assert step["type"] == kind
    expect = _s_piecewise if kind == "PiecewiseLinear" else _s_curve
    for x, y in zip(curve_run["xs"], step["ys"], strict=True):
        assert isinstance(y, float), y
        # A Cubic Spline passes through the five points and stays close to,
        # not on, the S between them (natural spline: within 0.04).
        on_knot = x in (-1.0, -0.5, 0.0, 0.5, 1.0)
        tol = 0.05 if kind == "CubicSpline" and not on_knot else 1e-3
        assert y == pytest.approx(expect(x), abs=tol), (name, x)
    assert step["controls"] == [control]


def test_dragging_a_bezier_point_moves_the_curve(curve_run: dict[str, Any]) -> None:
    drag = curve_run["drag"]
    assert drag["ctl"] == "HandleControl"
    assert all(isinstance(y, float) for y in drag["after"]), drag["after"]
    assert any(
        abs(a - b) > 1e-3 for a, b in zip(drag["after"], drag["before"], strict=True)
    )


def test_chosen_point_on_an_end_point_keeps_the_curve_and_live_values_working(
    curve_run: dict[str, Any],
) -> None:
    end = curve_run["end_point"]
    assert end["call"] == "ok"
    assert end["x0"] == pytest.approx(-1.0)
    assert all(isinstance(y, float) for y in end["ys"]), end["ys"]
    for live_state in end["live"].values():
        assert isinstance(live_state["outputNow"], float), live_state
        assert live_state["outputNow"] == live_state["outputNow"]  # not NaN
        assert isinstance(live_state["table"], list), live_state
        assert live_state["graph"] > 0, live_state
    assert end["live"]["0.25"]["liveValue"] == pytest.approx(0.25)


def test_back_to_basic_then_precision_switch_follows(
    curve_run: dict[str, Any],
) -> None:
    assert curve_run["basic"]["normalKind"] == "basic"
    assert curve_run["basic"]["asked"] is False
    assert curve_run["basic"]["liveValue"] == pytest.approx(-0.4)
    on_then_off = [(p["on"], p["checked"]) for p in curve_run["precision"]]
    assert on_then_off == [(True, True), (False, False)]


def test_the_whole_drive_raised_no_python_errors_or_qml_warnings(
    curve_run: dict[str, Any],
) -> None:
    assert curve_run["errors"] == []
    assert curve_run["warnings"] == []


# +-------------------------------------------------------------------------
# | Stuck mouse input after using the Response Curve editor in the window.
# | A real-mouse drive (press / moves / release / click through the
# | QQuickWindow, mouse moves between steps so hover is exercised): after a
# | point drag the Curve type ComboBox must pick an item, the Symmetric and
# | "Y Axis" tick boxes must toggle, a drag is one Undo step, and no item
# | keeps the mouse grab once the button is up. Run twice: the drag released
# | on the chart, and released outside the editor.

_MOUSE_BODY = r'''
import traceback
errs = []
def _hook(t, v, tb):
    errs.append("".join(traceback.format_exception(t, v, tb)))
    print("ERROR " + errs[-1], file=sys.stderr, flush=True)
sys.excepthook = _hook
L = QtCore.Qt.MouseButton.LeftButton; NM = QtCore.Qt.KeyboardModifier.NoModifier
NB = QtCore.Qt.MouseButton.NoButton
MODE = sys.argv[2]
R = {"mode": MODE}

def editor_item():
    ld = find("sensitivity_normalCurveEditor")
    return ld.property("item") if ld is not None else None

def controls():
    root = editor_item()
    if not root:
        return []
    return [it for it in walk(root, [])
            if cls(it).startswith(("PointControl", "HandleControl"))]

def ed_():
    return model._editors["normal"]

def curve():
    return model._editors["normal"].action_data.curve

def pts():
    return [(round(p.center.x, 6), round(p.center.y, 6))
            for p in curve().control_points()]

def send_move(p, buttons):
    q = QtCore.QPointF(p)
    QtGui.QGuiApplication.sendEvent(win, QtGui.QMouseEvent(
        QtCore.QEvent.Type.MouseMove, q, q, win.mapToGlobal(q), NB, buttons, NM))

def move_to(p):
    send_move(p, NB); settle(40)

def grabber():
    g = win.mouseGrabberItem()
    return None if g is None else cls(g)

def gesture(it, dx, dy, outside=False):
    c = center(it)
    move_to(QtCore.QPoint(c.x() - 6, c.y() - 6)); move_to(c)
    QtTest.QTest.mousePress(win, L, NM, c); settle(30)
    end = QtCore.QPoint(c.x() + dx, c.y() + dy)
    if outside:
        end = QtCore.QPoint(8, 8)
    for i in range(1, 9):
        p = QtCore.QPoint(int(c.x() + (end.x() - c.x()) * i / 8),
                           int(c.y() + (end.y() - c.y()) * i / 8))
        send_move(p, L); settle(20)
    QtTest.QTest.mouseRelease(win, L, NM, end); settle(300)
    return grabber()

def click_pt(pt):
    c0 = QtCore.QPoint(pt.x() - 5, pt.y() - 5)
    move_to(c0); move_to(pt)
    QtTest.QTest.mouseClick(win, L, NM, pt); settle(200)
    return grabber()

def mid_control():
    vc = center(find("responseCurveVis"))
    return min(controls(), key=lambda it: (center(it).x() - vc.x()) ** 2
               + (center(it).y() - vc.y()) ** 2)

def sym_box():
    for it in walk(editor_item(), []):
        if "CheckBox" in cls(it) and it.property("text") == "Symmetric":
            return it
    return None

click_pt(center(find("sensitivityKindAdvanced"))); settle(300)
outside = MODE == "outside"
model._also = [{"key": "parent:axis:2", "name": "Y Axis", "ticked": False}]
settle(300)

# Undo steps: a click without a move gives none; a drag gives exactly one.
n0 = len(model._undo)
c = mid_control()
R["click_grab"] = click_pt(center(c))
R["click_steps"] = len(model._undo) - n0
before = pts()
n1 = len(model._undo)
R["undo_grab"] = gesture(mid_control(), 20, -30, outside)
R["drag_steps"] = len(model._undo) - n1
R["drag_moved"] = pts() != before
R["can_undo"] = bool(model.canUndo)
model.undo(); settle(100)
R["undo_restores"] = pts() == before
model.redo(); settle(100)

# Step 1: drag, then the Curve type ComboBox.
R["combo_before"] = ed_().curveType
R["step1_grab"] = gesture(mid_control(), 15, -20, outside)
combo = [it for it in walk(editor_item(), [])
         if "ComboBox" in cls(it) and it.property("count") == 3][0]
R["combo_grab_open"] = click_pt(center(combo))
def popup_visible():
    return bool(QtQml.QQmlProperty(combo, "popup.visible").read())
R["popup_open"] = popup_visible()
item = [it for it in all_items()
        if it.property("text") == "Cubic Spline" and it.isVisible()
        and "ComboBox" not in cls(it)][0]
# (offscreen has no hover effects: 'hovered' stays false there, so the
# move over the item is sent but hover itself is not asserted)
move_to(QtCore.QPoint(center(item).x(), center(item).y() - 30))
move_to(center(item))
settle(100)
R["combo_pick_grab"] = click_pt(center(item)); settle(200)
R["curve_type"] = ed_().curveType
R["popup_closed"] = not popup_visible()

# Step 2: drag, then the Symmetric tick box.
R["step2_grab"] = gesture(mid_control(), -15, 20, outside)
sb = sym_box()
b0, m0 = bool(sb.property("checked")), bool(ed_().isSymmetric)
R["sym_click_grab"] = click_pt(center(sb))
R["sym"] = [b0, bool(sb.property("checked")), m0, bool(ed_().isSymmetric)]

# Step 3: drag, then the Y Axis "apply to other axes" tick box.
R["step3_grab"] = gesture(mid_control(), 10, 10, outside)
yb = find("sensitivityAlso_parent:axis:2")
R["also_found"] = yb is not None
R["also_names"] = [it.objectName() for it in all_items()
                   if it.objectName().startswith("sensitivityAlso_")]
if yb is not None:
    y0 = bool(yb.property("checked"))
    R["also_enabled"] = bool(yb.isEnabled())
    R["also_click_grab"] = click_pt(center(yb))
    yb = find("sensitivityAlso_parent:axis:2")  # the tick list is rebuilt on a change
    R["also"] = [y0, bool(yb.property("checked")), bool(model._also[0]["ticked"])]
R["errors"] = [e.strip().splitlines()[-1] for e in errs]
R["warnings"] = [w[:200] for w in dict.fromkeys(warnings) if "font" not in w.lower()]
print("RESULT " + json.dumps(R, default=str), flush=True)
os._exit(0)
'''

_MOUSE_SCRIPT = (
    _CURVE_SCRIPT[: _CURVE_SCRIPT.index("\nimport traceback\nerrs = []")] + _MOUSE_BODY
)


@pytest.fixture(scope="module", params=["inside", "outside"])
def mouse_run(
    request: pytest.FixtureRequest, tmp_path_factory: pytest.TempPathFactory
) -> dict[str, Any]:
    import json
    import os
    import sys

    root = Path(__file__).resolve().parents[2]
    home = tmp_path_factory.mktemp("mouse_home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "mouse_drive.py"
    script.write_text(_MOUSE_SCRIPT, encoding="utf-8")
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(script), str(root), request.param],
        cwd=str(root),
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=150,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.stdout[-2000:], done.stderr[-2000:])
    return json.loads(lines[-1][len("RESULT ") :])


def test_curve_type_picks_with_the_mouse_after_a_point_drag(
    mouse_run: dict[str, Any],
) -> None:
    run = mouse_run
    assert run["popup_open"], run
    assert run["curve_type"] == "Cubic Spline", run
    assert run["popup_closed"], run
    assert run["step1_grab"] is None, run
    assert run["combo_grab_open"] is None, run
    assert run["combo_pick_grab"] is None, run


def test_symmetric_box_toggles_after_a_point_drag(mouse_run: dict[str, Any]) -> None:
    run = mouse_run
    before_box, after_box, before_model, after_model = run["sym"]
    assert after_box != before_box, run
    assert after_model != before_model, run
    assert after_box == after_model, run
    assert run["step2_grab"] is None, run
    assert run["sym_click_grab"] is None, run


def test_apply_to_other_axes_box_toggles_after_a_point_drag(
    mouse_run: dict[str, Any],
) -> None:
    run = mouse_run
    assert run["also_found"], run["also_names"]
    before, after, in_model = run["also"]
    assert after != before, run
    assert in_model == after, run
    assert run["step3_grab"] is None, run
    assert run["also_click_grab"] is None, run


def test_a_point_drag_is_one_undo_step_and_a_click_is_none(
    mouse_run: dict[str, Any],
) -> None:
    run = mouse_run
    assert run["click_steps"] == 0, run
    assert run["drag_steps"] == 1, run
    assert run["drag_moved"], run
    assert run["can_undo"], run
    assert run["undo_restores"], run
    assert run["click_grab"] is None, run
    assert run["undo_grab"] is None, run


def test_the_mouse_drive_raised_no_python_errors_or_qml_warnings(
    mouse_run: dict[str, Any],
) -> None:
    assert mouse_run["errors"] == []
    assert mouse_run["warnings"] == []


# +-------------------------------------------------------------------------
# | Round 3 (contract claude/plans/curve-smooth-and-tracing-contract.md):
# | grab areas around the dots (Style.dp(24) square, the drawn one is
# | Style.dp(10)) and "Reset to Default" in the right-click menus (the
# | editor's own, and the Basic chart's). One subprocess drives the real
# | SensitivityWindow.qml, the real model and the real editor with real
# | mouse events through the QQuickWindow.

_RESET_BODY = r'''
import traceback
errs = []
def _hook(t, v, tb):
    errs.append("".join(traceback.format_exception(t, v, tb)))
    print("ERROR " + errs[-1], file=sys.stderr, flush=True)
sys.excepthook = _hook
L = QtCore.Qt.MouseButton.LeftButton; RB = QtCore.Qt.MouseButton.RightButton
NM = QtCore.Qt.KeyboardModifier.NoModifier; NB = QtCore.Qt.MouseButton.NoButton
R = {}

def editor_item():
    ld = find("sensitivity_normalCurveEditor")
    return ld.property("item") if ld is not None else None

def controls():
    root = editor_item()
    if not root:
        return []
    return [it for it in walk(root, [])
            if cls(it).startswith(("PointControl", "HandleControl"))]

def curve():
    return model._editors["normal"].action_data.curve

XS = [-1.0, -0.8, -0.45, -0.1, 0.0, 0.25, 0.5, 0.9, 1.0]
def safe(fn):
    try:
        return fn()
    except Exception as exc:  # noqa: BLE001
        return "RAISES " + type(exc).__name__ + ": " + str(exc)
def values():
    c = curve()
    return [safe(lambda x=x: float(c(x))) for x in XS]
def changed(a, b):
    return any((not isinstance(p, float)) or (not isinstance(q, float))
               or abs(p - q) > 1e-3 for p, q in zip(a, b))

def send_move(p, buttons):
    q = QtCore.QPointF(p)
    QtGui.QGuiApplication.sendEvent(win, QtGui.QMouseEvent(
        QtCore.QEvent.Type.MouseMove, q, q, win.mapToGlobal(q), NB, buttons, NM))

def drag_from(pt, dx, dy):
    send_move(QtCore.QPoint(pt.x() - 4, pt.y()), NB); settle(30)
    send_move(pt, NB); settle(30)
    QtTest.QTest.mousePress(win, L, NM, pt); settle(30)
    end = QtCore.QPoint(pt.x() + dx, pt.y() + dy)
    for i in range(1, 9):
        p = QtCore.QPoint(int(pt.x() + dx * i / 8), int(pt.y() + dy * i / 8))
        send_move(p, L); settle(20)
    QtTest.QTest.mouseRelease(win, L, NM, end); settle(400)

def targets():
    """(kind, scene point) of every drawn point and visible handle."""
    out = []
    for c in controls():
        out.append(("point", center(c), c))
        for h in walk(c, [])[1:]:
            if (cls(h).startswith("QQuickRectangle") and h.isVisible()
                    and 0 < h.width() <= 14):
                out.append(("handle", center(h), c))
    return out

def dist(a, b):
    return ((a.x() - b.x()) ** 2 + (a.y() - b.y()) ** 2) ** 0.5

def grid_rect():
    g = find("responseCurveGridArea")
    p = g.mapToScene(QtCore.QPointF(0, 0))
    return p.x(), p.y(), g.width(), g.height()

def inward(pt):
    gx, gy, gw, gh = grid_rect()
    cx, cy = gx + gw / 2, gy + gh / 2
    return (20 if pt.x() <= cx else -20), (20 if pt.y() <= cy else -20)

def far_spot(min_d=40):
    """The grid spot farthest from every point and handle."""
    gx, gy, gw, gh = grid_rect()
    ts = [t[1] for t in targets()]
    best = (-1, None)
    for i in range(1, 12):
        for j in range(1, 12):
            p = QtCore.QPoint(int(gx + gw * i / 12), int(gy + gh * j / 12))
            d = min(dist(p, t) for t in ts) if ts else 999
            if d > best[0]:
                best = (d, p)
    return best

def aside(kind_i, off):
    """A press point `off` px beside target kind_i along the axis that stays
    farthest from all the other points and handles."""
    ts = targets()
    kind, pt, _ = ts[kind_i]
    others = [t[1] for k, t in enumerate(ts) if k != kind_i]
    best = (-1, None)
    for dx, dy in ((off, 0), (-off, 0), (0, off), (0, -off)):
        p = QtCore.QPoint(pt.x() + dx, pt.y() + dy)
        d = min(dist(p, o) for o in others) if others else 999
        if d > best[0]:
            best = (d, p)
    return best

def menu_item(text):
    return [it for it in all_items()
            if it.property("text") == text and it.isVisible()
            and "ComboBox" not in cls(it) and it.width() > 0]

def pick_type(name):
    combo = [it for it in walk(editor_item(), [])
             if "ComboBox" in cls(it) and it.property("count") == 3][0]
    click(combo)
    item = [it for it in all_items()
            if it.property("text") == name and it.isVisible()
            and "ComboBox" not in cls(it)][0]
    click(item); settle(400)

def mid_control():
    vc = center(find("responseCurveVis"))
    return min(controls(), key=lambda it: (center(it).x() - vc.x()) ** 2
               + (center(it).y() - vc.y()) ** 2)

DP10 = 10  # Style.dp(10) at the 100 percent scale the test backend gives
R["dp10"] = DP10

# ---- Basic: Reset to Default from the Basic chart's right-click menu.
model.setShape("one-end"); model.setGentle("start")
model.setNormalCurvature(40); model.commitStep()
model.setNormalOutput(50); model.commitStep(); settle(200)
R["basic_before"] = {"curv": model.normalCurvature, "out": model.normalOutput,
                   "shape": model.shape, "gentle": model.gentle}
n0 = len(model._undo)
graph = find("sensitivityGraphPart")
click(graph, QtCore.Qt.MouseButton.RightButton); settle(300)
rows = menu_item("Reset to Default")
R["basic_menu_rows"] = len(rows)
if rows:
    click(rows[0]); settle(500)
R["basic_after"] = {"curv": model.normalCurvature, "out": model.normalOutput,
                  "shape": model.shape, "gentle": model.gentle}
R["basic_steps"] = len(model._undo) - n0
model.undo(); settle(200)
R["basic_undone"] = {"curv": model.normalCurvature, "out": model.normalOutput,
                   "shape": model.shape, "gentle": model.gentle}

# ---- Advanced
click(find("sensitivityKindAdvanced")); settle(400)
ed = model._editors["normal"]
R["types_start"] = type(curve()).__name__
pick_type("Cubic Bezier Spline")
R["grab"] = {"type": type(curve()).__name__,
           "kinds": sorted({k for k, _, _ in targets()})}
before = values()

# 40 px from every point and handle: a press and drag changes nothing.
d, spot = far_spot()
R["grab"]["far_dist"] = d
dx, dy = inward(spot)
drag_from(spot, dx, dy)
R["grab"]["far_changed"] = changed(before, values())

# A point: press 6 px outside its drawn square (inside the 24 px grab area).
ts = targets()
pi = [i for i, t in enumerate(ts) if t[0] == "point" and t[2] is mid_control()][0]
half = DP10 // 2
off = half + 6
dd, p = aside(pi, off)
R["grab"]["point_off"] = off
R["grab"]["point_others_dist"] = dd
dx, dy = inward(p)
b = values()
drag_from(p, dx, dy)
R["grab"]["point_changed"] = changed(b, values())
model.undo(); settle(200)

# A handle: the same.
ts = targets()
hi = [i for i, t in enumerate(ts) if t[0] == "handle"]
hi = max(hi, key=lambda i: dist(ts[i][1], center(ts[i][2])))
dd, p = aside(hi, off)
R["grab"]["handle_others_dist"] = dd
dx, dy = inward(p)
b = values()
drag_from(p, dx, dy)
R["grab"]["handle_changed"] = changed(b, values())
model.undo(); settle(200)

# 40 px beside a point (not inside any grab area): no change either.
ts = targets()
mp = center(mid_control())
others = [t[1] for t in ts if t[1] != mp]
best = (-1, None)
for ddx, ddy in ((40, 0), (-40, 0), (0, 40), (0, -40)):
    q = QtCore.QPoint(mp.x() + ddx, mp.y() + ddy)
    dm = min([dist(q, o) for o in others + [mp]])
    if dm > best[0]:
        best = (dm, q)
R["grab"]["near40_dist"] = best[0]
b = values()
dx, dy = inward(best[1])
drag_from(best[1], dx, dy)
R["grab"]["near40_changed"] = changed(b, values())

# ---- Reset to Default in the editor's menu, each curve type.
R["reset"] = {}
for name in ["Piecewise Linear", "Cubic Spline", "Cubic Bezier Spline"]:
    pick_type(name)
    drag_from(center(mid_control()), 20, -30)
    shaped = values()
    d, spot = far_spot()
    n0 = len(model._undo)
    QtTest.QTest.mouseClick(win, RB, NM, spot); settle(300)
    rows = menu_item("Reset to Default")
    entry = {"type": type(curve()).__name__, "rows": len(rows),
             "shaped": shaped, "far_dist": d}
    if rows:
        click(rows[0]); settle(800)
    entry["after"] = values()
    entry["steps"] = len(model._undo) - n0
    model.undo(); settle(400)
    entry["undone"] = values()
    entry["types"] = type(curve()).__name__
    R["reset"][name] = entry
R["xs"] = XS

R["errors"] = [e.strip().splitlines()[-1] for e in errs]
R["warnings"] = [w[:200] for w in dict.fromkeys(warnings) if "font" not in w.lower()]
print("RESULT " + json.dumps(R, default=str), flush=True)
os._exit(0)
'''

_RESET_SCRIPT = (
    _CURVE_SCRIPT[: _CURVE_SCRIPT.index("\nimport traceback\nerrs = []")] + _RESET_BODY
)


@pytest.fixture(scope="module")
def reset_run(tmp_path_factory: pytest.TempPathFactory) -> dict[str, Any]:
    import json
    import os
    import sys

    root = Path(__file__).resolve().parents[2]
    home = tmp_path_factory.mktemp("reset_home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "reset_drive.py"
    script.write_text(_RESET_SCRIPT, encoding="utf-8")
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(script), str(root)],
        cwd=str(root),
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=170,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.stdout[-2000:], done.stderr[-2000:])
    return json.loads(lines[-1][len("RESULT ") :])


def test_grab_area_reaches_a_little_outside_the_drawn_point_and_handle(
    reset_run: dict[str, Any],
) -> None:
    grab = reset_run["grab"]
    assert grab["type"] == "CubicBezierSpline", grab
    assert grab["point_changed"], grab
    assert grab["handle_changed"], grab


def test_a_press_well_away_from_every_dot_changes_nothing(
    reset_run: dict[str, Any],
) -> None:
    grab = reset_run["grab"]
    assert grab["far_dist"] >= 40, grab
    assert not grab["far_changed"], grab
    assert grab["near40_dist"] >= 24, grab
    assert not grab["near40_changed"], grab


def _default_for(kind: str, x: float) -> float:
    return _s_piecewise(x) if kind == "PiecewiseLinear" else _s_curve(x)


@pytest.mark.parametrize(
    ("name", "kind"),
    [
        ("Piecewise Linear", "PiecewiseLinear"),
        ("Cubic Spline", "CubicSpline"),
        ("Cubic Bezier Spline", "CubicBezierSpline"),
    ],
)
def test_editor_menu_reset_to_default_restores_the_s_and_one_undo_brings_back(
    reset_run: dict[str, Any], name: str, kind: str
) -> None:
    entry = reset_run["reset"][name]
    xs = reset_run["xs"]
    assert entry["type"] == kind, entry
    assert entry["rows"] >= 1, entry
    assert all(isinstance(y, float) for y in entry["after"]), entry
    assert any(
        abs(y - _default_for(kind, x)) > 1e-2
        for x, y in zip(xs, entry["shaped"], strict=True)
    ), entry
    for x, y in zip(xs, entry["after"], strict=True):
        on_knot = x in (-1.0, -0.5, 0.0, 0.5, 1.0)
        tol = 0.05 if kind == "CubicSpline" and not on_knot else 1e-3
        assert y == pytest.approx(_default_for(kind, x), abs=tol), (name, x)
    half = xs.index(0.5)
    assert entry["after"][half] == pytest.approx(0.3125, abs=1e-3), entry
    assert entry["steps"] == 1, entry
    assert entry["undone"] == pytest.approx(entry["shaped"], abs=1e-6), entry
    assert entry["types"] == kind, entry


def test_basic_chart_menu_reset_to_default_is_one_undo_step(
    reset_run: dict[str, Any],
) -> None:
    assert reset_run["basic_before"] == {
        "curv": 40,
        "out": 50,
        "shape": "one-end",
        "gentle": "start",
    }
    assert reset_run["basic_menu_rows"] >= 1, reset_run
    assert reset_run["basic_after"] == {
        "curv": 0,
        "out": 100,
        "shape": "one-end",
        "gentle": "none",
    }, reset_run["basic_after"]
    assert reset_run["basic_steps"] == 1, reset_run
    assert reset_run["basic_undone"] == reset_run["basic_before"], reset_run


def test_the_reset_and_grab_drive_raised_no_python_errors_or_qml_warnings(
    reset_run: dict[str, Any],
) -> None:
    assert reset_run["errors"] == []
    assert reset_run["warnings"] == []


# +-------------------------------------------------------------------------
# | Round 4 (contract claude/plans/curve-smooth-and-tracing-contract.md):
# | end points drag the full -1..1 with Symmetric off and on (the mirror
# | follows either side), and Shift + drag scales the whole curve toward
# | y = 0 in one Undo step. Real mouse events through the QQuickWindow on the
# | real SensitivityWindow.qml and editor, once per Curve type.

_ROUND4_BODY = r'''
import traceback
errs = []
def _hook(t, v, tb):
    errs.append("".join(traceback.format_exception(t, v, tb)))
    print("ERROR " + errs[-1], file=sys.stderr, flush=True)
sys.excepthook = _hook
L = QtCore.Qt.MouseButton.LeftButton
NM = QtCore.Qt.KeyboardModifier.NoModifier
SH = QtCore.Qt.KeyboardModifier.ShiftModifier
NB = QtCore.Qt.MouseButton.NoButton
KIND = sys.argv[2]
R = {"kind": KIND}

def editor_item():
    ld = find("sensitivity_normalCurveEditor")
    return ld.property("item") if ld is not None else None

def controls():
    root = editor_item()
    its = [it for it in walk(root, [])
           if cls(it).startswith(("PointControl", "HandleControl"))] if root else []
    return sorted(its, key=lambda it: center(it).x())

def ed_():
    return model._editors["normal"]

def curve():
    return ed_().action_data.curve

def snap():
    """Per point: [x, y, handle-left y or None, handle-right y or None]."""
    out = []
    for p in curve().control_points():
        if hasattr(p, "center"):
            hl = None if p.handle_left is None else round(p.handle_left.y, 6)
            hr = None if p.handle_right is None else round(p.handle_right.y, 6)
            out.append([round(p.center.x, 6), round(p.center.y, 6), hl, hr])
        else:
            out.append([round(p.x, 6), round(p.y, 6), None, None])
    return out

def send_move(p, buttons, mods=NM):
    q = QtCore.QPointF(p)
    QtGui.QGuiApplication.sendEvent(win, QtGui.QMouseEvent(
        QtCore.QEvent.Type.MouseMove, q, q, win.mapToGlobal(q), NB, buttons, mods))

def grid_h():
    return find("responseCurveGridArea").height()

def drag_to_y(i, target_y, mods=NM):
    """Press control i (by x order), move to model y target_y, release."""
    its = controls()
    it = its[i]
    y0 = snap()[i][1]
    c = center(it)
    send_move(QtCore.QPoint(c.x() - 6, c.y() - 6), NB, mods); settle(30)
    send_move(c, NB, mods); settle(30)
    QtTest.QTest.mousePress(win, L, mods, c); settle(30)
    ty = int(round(c.y() - (target_y - y0) * grid_h() / 2))
    for k in range(1, 11):
        p = QtCore.QPoint(c.x(), int(c.y() + (ty - c.y()) * k / 10))
        send_move(p, L, mods); settle(20)
    QtTest.QTest.mouseRelease(win, L, mods, QtCore.QPoint(c.x(), ty)); settle(400)

def pick_type(name):
    combo = [it for it in walk(editor_item(), [])
             if "ComboBox" in cls(it) and it.property("count") == 3][0]
    click(combo)
    item = [it for it in all_items()
            if it.property("text") == name and it.isVisible()
            and "ComboBox" not in cls(it)][0]
    click(item); settle(400)

def fresh():
    other = "Cubic Spline" if KIND != "Cubic Spline" else "Piecewise Linear"
    pick_type(other); pick_type(KIND)

def set_symmetric(on):
    sb = [it for it in walk(editor_item(), [])
          if "CheckBox" in cls(it) and it.property("text") == "Symmetric"][0]
    if bool(sb.property("checked")) != on:
        click(sb); settle(300)
    return bool(ed_().isSymmetric)

click(find("sensitivityKindAdvanced")); settle(400)
pick_type(KIND)
R["type"] = type(curve()).__name__

# 1. Symmetric off: end points follow to +1 / -1.
R["sym_off"] = set_symmetric(False)
fresh()
R["start"] = snap()
n = len(snap())
R["n"] = n
R["ends"] = {}
for label, idx in (("right", n - 1), ("left", 0)):
    for ty in (1.0, -1.0):
        drag_to_y(idx, ty)
        s = snap()
        R["ends"][label + str(ty)] = {"x": s[idx][0], "y": s[idx][1], "all": s}

# 2. Symmetric on: right end to 0.4 -> left end -0.4; then a right-half middle point.
fresh()
R["sym_on"] = set_symmetric(True)
drag_to_y(n - 1, 0.4)
R["sym_end"] = snap()
mid = n - 2
before = snap()
R["sym_mid_idx"] = mid if before[mid][0] > 0.05 else None
tgt = max(-0.9, min(0.9, before[mid][1] + 0.3))
if R["sym_mid_idx"] is not None:
    drag_to_y(mid, tgt)
R["sym_mid_target"] = tgt
R["sym_mid_before"] = before
R["sym_mid"] = snap()

# 3. Shift + drag scales the whole curve toward y = 0.
R["sym_off2"] = set_symmetric(False)
fresh()
s0 = snap()
big = max(range(n), key=lambda i: abs(s0[i][1]))
R["shift_idx"] = big
R["shift0"] = s0
steps0 = len(model._undo)
drag_to_y(big, s0[big][1] * 0.1, SH)
s1 = snap()
R["shift1"] = s1
R["shift1_steps"] = len(model._undo) - steps0
steps1 = len(model._undo)
drag_to_y(big, s0[big][1] * 0.01, SH)
s2 = snap()
R["shift2"] = s2
R["shift2_steps"] = len(model._undo) - steps1
model.undo(); settle(300)
R["shift_undone"] = snap()
R["errors"] = [e.strip().splitlines()[-1] for e in errs]
R["warnings"] = [w[:200] for w in dict.fromkeys(warnings) if "font" not in w.lower()]
print("RESULT " + json.dumps(R, default=str), flush=True)
os._exit(0)
'''

_ROUND4_SCRIPT = (
    _CURVE_SCRIPT[: _CURVE_SCRIPT.index("\nimport traceback\nerrs = []")] + _ROUND4_BODY
)


@pytest.fixture(
    scope="module", params=["Piecewise Linear", "Cubic Bezier Spline"]
)
def round4_run(
    request: pytest.FixtureRequest, tmp_path_factory: pytest.TempPathFactory
) -> dict[str, Any]:
    import json
    import os
    import sys

    root = Path(__file__).resolve().parents[2]
    home = tmp_path_factory.mktemp("round4_home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "round4_drive.py"
    script.write_text(_ROUND4_SCRIPT, encoding="utf-8")
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(script), str(root), request.param],
        cwd=str(root),
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=170,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.stdout[-2000:], done.stderr[-2000:])
    return json.loads(lines[-1][len("RESULT ") :])


def test_round4_end_points_drag_the_full_range_with_symmetric_off(
    round4_run: dict[str, Any],
) -> None:
    run = round4_run
    assert run["sym_off"] is False, run
    for label, ty in (("right1.0", 1.0), ("right-1.0", -1.0),
                      ("left1.0", 1.0), ("left-1.0", -1.0)):
        got = run["ends"][label]
        assert got["y"] == pytest.approx(ty, abs=0.02), (label, got)
        assert abs(got["x"]) == pytest.approx(1.0, abs=1e-6), (label, got)


def test_round4_symmetric_on_the_mirror_follows_the_right_side(
    round4_run: dict[str, Any],
) -> None:
    run = round4_run
    assert run["sym_on"] is True, run
    s = run["sym_end"]
    assert s[-1][1] == pytest.approx(0.4, abs=0.02), s
    assert s[0][1] == pytest.approx(-0.4, abs=0.02), s
    assert s[-1][0] == pytest.approx(1.0) and s[0][0] == pytest.approx(-1.0), s
    n = run["n"]
    mid = n - 2
    if run["sym_mid_idx"] is None:
        return  # three-point default: the only right-half point is the end
    before, after = run["sym_mid_before"], run["sym_mid"]
    assert after[mid][1] == pytest.approx(run["sym_mid_target"], abs=0.03), after
    assert abs(after[mid][1] - before[mid][1]) > 0.05, (before, after)
    assert after[n - 1 - mid][1] == pytest.approx(-after[mid][1], abs=0.02), after


def test_round4_shift_drag_scales_the_whole_curve_in_one_undo_step(
    round4_run: dict[str, Any],
) -> None:
    run = round4_run
    s0, s1, s2 = run["shift0"], run["shift1"], run["shift2"]

    def check(a: list[list[Any]], b: list[list[Any]], factor: float) -> None:
        assert len(a) == len(b)
        for pa, pb in zip(a, b, strict=True):
            for ya, yb in zip(pa[1:], pb[1:], strict=True):
                if ya is None:
                    assert yb is None
                else:
                    assert yb == pytest.approx(ya * factor, abs=0.01), (pa, pb, factor)

    check(s0, s1, 0.1)
    assert run["shift1_steps"] == 1, run
    check(s1, s2, 0.1)
    assert run["shift2_steps"] == 1, run
    assert run["shift_undone"] == s1, run


def test_round4_drive_raised_no_python_errors_or_qml_warnings(
    round4_run: dict[str, Any],
) -> None:
    assert round4_run["errors"] == []
    assert round4_run["warnings"] == []


# +-------------------------------------------------------------------------
# | Round 5 (contract "Round 5"): hover hints (RCHINT), each Curve type keeps
# | its own curve in the editor (KEEPRC), the window keeps Advanced and Basic
# | per curve with no "Replace your custom curve?" question (KEEPWIN).
# | Part A: one subprocess drives the real SensitivityWindow.qml with real
# | mouse events. Part B: the real model (the slots the QML calls) on a real
# | profile: Save writes what is selected, Cancel drops, Undo covers it.

_KEPT_BODY = r'''
import traceback
errs = []
def _hook(t, v, tb):
    errs.append("".join(traceback.format_exception(t, v, tb)))
    print("ERROR " + errs[-1], file=sys.stderr, flush=True)
sys.excepthook = _hook
L = QtCore.Qt.MouseButton.LeftButton
NM = QtCore.Qt.KeyboardModifier.NoModifier
NB = QtCore.Qt.MouseButton.NoButton
HINT = ("Drag to move \u00b7 Shift+drag to scale the whole curve"
        " \u00b7 Delete removes the chosen point")
ASK = "Replace your custom curve?"
R = {}

def editor_item():
    ld = find("sensitivity_normalCurveEditor")
    return ld.property("item") if ld is not None else None

def controls():
    root = editor_item()
    if not root:
        return []
    return [it for it in walk(root, [])
            if cls(it).startswith(("PointControl", "HandleControl"))]

def curve():
    return model._editors["normal"].action_data.curve

def pts():
    cs = [getattr(p, "center", p) for p in curve().control_points()]
    return [(round(c.x, 6), round(c.y, 6)) for c in cs]

def send_move(p, buttons):
    q = QtCore.QPointF(p)
    QtGui.QGuiApplication.sendEvent(win, QtGui.QMouseEvent(
        QtCore.QEvent.Type.MouseMove, q, q, win.mapToGlobal(q), NB, buttons, NM))

def move_to(p, wait=40):
    send_move(p, NB)
    settle(wait)

def click_pt(pt):
    move_to(QtCore.QPoint(pt.x() - 5, pt.y() - 5))
    move_to(pt)
    QtTest.QTest.mouseClick(win, L, NM, pt)
    settle(200)

def gesture(it, dx, dy):
    c = center(it)
    move_to(QtCore.QPoint(c.x() - 6, c.y() - 6))
    move_to(c)
    QtTest.QTest.mousePress(win, L, NM, c)
    settle(30)
    for i in range(1, 9):
        send_move(QtCore.QPoint(int(c.x() + dx * i / 8), int(c.y() + dy * i / 8)), L)
        settle(20)
    QtTest.QTest.mouseRelease(win, L, NM, QtCore.QPoint(c.x() + dx, c.y() + dy))
    settle(300)

def mid_control():
    vc = center(find("responseCurveVis"))
    return min(controls(), key=lambda it: (center(it).x() - vc.x()) ** 2
               + (center(it).y() - vc.y()) ** 2)

def combo():
    return [it for it in walk(editor_item(), [])
            if "ComboBox" in cls(it) and it.property("count") == 3][0]

def pick(name):
    click_pt(center(combo()))
    item = [it for it in all_items() if it.property("text") == name
            and it.isVisible() and "ComboBox" not in cls(it)][0]
    click_pt(center(item))
    settle(300)

def shown(text):
    return [it for it in all_items() if it.isVisible()
            and it.property("text") == text]

def asked():
    return bool(shown(ASK)) or any(
        it.property("title") == ASK for it in all_items() if it.isVisible()
    ) or find("confirmAction") is not None

click_pt(center(find("sensitivityKindAdvanced")))
settle(300)
R["start"] = {"kind": model.normalKind, "type": model._editors["normal"].curveType,
              "n": len(pts())}

# 1: shape the Bezier, pick Cubic Spline (default S), pick Bezier again.
ctl = mid_control()
R["ctl"] = cls(ctl).split("_QML")[0]
base = pts()
gesture(ctl, 20, -30)
shaped = pts()
R["shaped_moved"] = shaped != base
pick("Cubic Spline")
R["spline"] = {"type": model._editors["normal"].curveType, "same": pts() == shaped}
pick("Cubic Bezier Spline")
R["bezier_back"] = {"type": model._editors["normal"].curveType,
                    "same": pts() == shaped}

# 2: Advanced -> Basic (no question) -> Advanced: the shaped curve is back.
click_pt(center(find("sensitivityKindBasic")))
settle(300)
R["basic"] = {"kind": model.normalKind, "asked": asked()}
click_pt(center(find("sensitivityKindAdvanced")))
settle(300)
R["advanced_again"] = {"kind": model.normalKind, "asked": asked(),
                       "type": model._editors["normal"].curveType,
                       "same": pts() == shaped}

# 6: hover a point: the hint appears after the hover delay; a press hides it.
pick("Piecewise Linear")  # plain points (a Bezier has anchors and handles)
vc = center(find("responseCurveVis"))
ctl = min((it for it in controls() if cls(it).startswith("PointControl")),
          key=lambda it: (center(it).x() - vc.x()) ** 2
          + (center(it).y() - vc.y()) ** 2)
c = center(ctl)
R["hint_ctl"] = cls(ctl).split("_QML")[0]
move_to(QtCore.QPoint(c.x() + 90, c.y() + 90), 200)
R["hint_before"] = len(shown(HINT))
move_to(QtCore.QPoint(c.x() - 3, c.y() - 3), 100)
move_to(c, 100)
settle(1800)
R["hint_hover"] = len(shown(HINT))
QtTest.QTest.mousePress(win, L, NM, c)
settle(300)
R["hint_pressed"] = len(shown(HINT))
QtTest.QTest.mouseRelease(win, L, NM, c)
settle(200)
move_to(QtCore.QPoint(c.x() + 90, c.y() + 90), 400)
R["hint_left"] = len(shown(HINT))

R["errors"] = [e.strip().splitlines()[-1] for e in errs]
R["warnings"] = [w[:200] for w in dict.fromkeys(warnings) if "font" not in w.lower()]
print("RESULT " + json.dumps(R, default=str), flush=True)
os._exit(0)
'''

_KEPT_SCRIPT = (
    _CURVE_SCRIPT[: _CURVE_SCRIPT.index("\nimport traceback\nerrs = []")] + _KEPT_BODY
)


@pytest.fixture(scope="module")
def kept_run(tmp_path_factory: pytest.TempPathFactory) -> dict[str, Any]:
    import json
    import os
    import sys

    root = Path(__file__).resolve().parents[2]
    home = tmp_path_factory.mktemp("kept_home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "kept_drive.py"
    script.write_text(_KEPT_SCRIPT, encoding="utf-8")
    env = dict(
        os.environ,
        USERPROFILE=str(home),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        HTTPS_PROXY="http://127.0.0.1:9",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    done = proc_tree.run(
        [sys.executable, str(script), str(root)],
        cwd=str(root),
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=170,
    )
    lines = [ln for ln in done.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, (done.stdout[-2000:], done.stderr[-2000:])
    return json.loads(lines[-1][len("RESULT ") :])


def test_round5_each_curve_type_keeps_its_own_shaped_curve(
    kept_run: dict[str, Any],
) -> None:
    run = kept_run
    assert run["start"]["kind"] == "advanced", run
    assert run["start"]["type"] == "Cubic Bezier Spline", run
    assert run["shaped_moved"], run
    assert run["spline"]["type"] == "Cubic Spline", run
    assert not run["spline"]["same"], "Cubic Spline opens with its own default S"
    assert run["bezier_back"]["type"] == "Cubic Bezier Spline", run
    assert run["bezier_back"]["same"], "the shaped Bezier did not come back"


def test_round5_basic_and_back_keeps_the_shaped_advanced_curve(
    kept_run: dict[str, Any],
) -> None:
    run = kept_run
    assert run["basic"] == {"kind": "basic", "asked": False}, run
    assert run["advanced_again"]["asked"] is False, run
    assert run["advanced_again"]["kind"] == "advanced", run
    assert run["advanced_again"]["type"] == "Cubic Bezier Spline", run
    assert run["advanced_again"]["same"], "the shaped curve was dropped"


def test_round5_hover_hint_shows_on_a_point_and_a_press_hides_it(
    kept_run: dict[str, Any],
) -> None:
    run = kept_run
    assert run["hint_ctl"].startswith("PointControl"), run
    assert run["hint_before"] == 0, run
    assert run["hint_hover"] >= 1, run
    assert run["hint_pressed"] == 0, run
    assert run["hint_left"] == 0, run


def test_round5_kept_drive_raised_no_python_errors_or_qml_warnings(
    kept_run: dict[str, Any],
) -> None:
    assert kept_run["errors"] == []
    assert kept_run["warnings"] == []


# Part B: the real model on a real profile.


def test_round5_save_while_basic_writes_basic_and_while_advanced_the_curve(
    rig: Rig,
) -> None:
    """Both sides are kept in the open window; Save writes only the selected
    kind: Basic -> Axis Sensitivity, Advanced -> Response Curve."""
    win = rig.open(A_X)
    make_advanced(win, "normal")
    assert win.setKind("normal", "basic")
    QtCore.QCoreApplication.processEvents()
    win.quickPick("normal", "Gentle")
    assert win.normalKind == "basic"
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["axis-sensitivity", "map-to-vjoy"]
    assert curve(children(A_X)[0]) == NORMAL

    rig.open(A_Y)
    win = rig.open(A_X)
    assert win.normalKind == "basic"
    make_advanced(win, "normal")
    assert win.setKind("normal", "basic")
    QtCore.QCoreApplication.processEvents()
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "advanced"
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(bent_points())
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]
    assert rc_points(children(A_X)[0]) == pytest.approx(bent_points())


def test_round5_cancel_after_edits_reopens_the_saved_state(rig: Rig) -> None:
    rig.save_axis(A_X)
    win = rig.open(A_X)
    make_advanced(win, "normal")
    win.quickPick("normal", "Very gentle")
    assert win.dirty
    rig.open(A_Y)  # the window moves on: Cancel drops every unsaved edit
    assert tags(A_X) == ["axis-sensitivity", "map-to-vjoy"]
    assert curve(children(A_X)[0]) == NORMAL

    win = rig.open(A_X)
    assert win.normalKind == "basic"
    assert (win.normalCurvature, win.normalOutput) == NORMAL
    assert not win.dirty
    assert win.setKind("normal", "advanced")
    QtCore.QCoreApplication.processEvents()
    pts5 = ed_points(_ed(win.normalCurveEditor))
    assert len(pts5) == 3, f"the dropped Advanced edits came back: {pts5}"


def test_round5_undo_steps_back_through_switch_and_type_change(rig: Rig) -> None:
    win = rig.open(A_X)
    win.quickPick("normal", "Linear")
    step(win)
    assert win.setKind("normal", "advanced")  # a
    step(win)
    editor = _ed(win.normalCurveEditor)
    editor.setControlPoint(0.0, 0.2, 1, False)  # b: shape
    step(win)
    shaped = ed_points(_ed(win.normalCurveEditor))
    assert editor.curveType == "Cubic Bezier Spline"
    assert win.setKind("normal", "basic")  # c
    step(win)
    assert win.setKind("normal", "advanced")  # d
    step(win)
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(shaped)
    _ed(win.normalCurveEditor).curveType = "Cubic Spline"  # e
    step(win)
    assert _ed(win.normalCurveEditor).curveType == "Cubic Spline"

    win.undo()  # e
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "advanced"
    assert _ed(win.normalCurveEditor).curveType == "Cubic Bezier Spline"
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(shaped)
    win.undo()  # d
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "basic"
    win.undo()  # c
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "advanced"
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(shaped)
    win.undo()  # b
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor)) != pytest.approx(shaped)
    win.undo()  # a
    QtCore.QCoreApplication.processEvents()
    assert win.normalKind == "basic"
    win.redo()
    win.redo()
    QtCore.QCoreApplication.processEvents()
    assert ed_points(_ed(win.normalCurveEditor)) == pytest.approx(shaped)
    assert redo_all(win) == 3
    assert _ed(win.normalCurveEditor).curveType == "Cubic Spline"
