# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/backends/sensitivity/testdata/expected.json: what today's
Python `gremlin.ui.rust_install._SensitivityBackend` answers the Sensitivity window's
Rust model (05 S155-S160), call by call, over a REAL profile and a fake Device Bindings
page. The Rust backend (`backends::sensitivity`, pieces B-F of J3 PACK-SENS) replays
the same calls and must answer, ask the page and leave the profile the same.

The fake page (`FakeLayout`) answers what `layout_call` asks of the Rust page model
(`deviceUuid`, `layoutState`, `itemInfo`, `orderedItems`, `canDelete`, `paneDirty`,
`endPane`, `applyEdit`, the `deviceName` property); every ask is recorded in the step's
`layout` list, in order, as `name(args)`. `applyEdit(key, label)` runs the backend's
`pending_edit` the way the page's one-Undo-step `_apply` does and answers True.

Recorded per step: `name`, `args`, `answer` (or `error`: "<class>: <str>"), `layout`
(what the backend asked the page), `log` (Python log lines the backend wrote), and for
the writes `xml`: the profile as saved after the call. Calls that need a running Qt
program or the input module (`created`, `set_layout`, `connect_feed`, `timer`,
`cached_live`) are not in the golden: they are the world's (piece E).

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_sensitivity_backend_expected.py

Hooks are off before any program import (editor_backend_common); a temporary
USERPROFILE; it never loads real vJoy.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import json
import logging
import tempfile
import uuid
from pathlib import Path
from typing import Any

from PySide6 import QtCore

import gremlin.windows_event_hook as _hooks

# No keyboard or mouse hook, whatever the modules start on import.
_hooks.enabled = False

from gremlin.types import InputType
from gremlin.ui import rust_install as ri

OUT = (
    c.ROOT
    / "native"
    / "crates"
    / "ui"
    / "src"
    / "backends"
    / "sensitivity"
    / "testdata"
    / "expected.json"
)

GUID = uuid.UUID("11111111-1111-4111-8111-111111111111")
MODE = "Default"
STICK = "Test Stick"
AXES = {1: "X Axis", 2: "Y Axis", 3: "Z Axis"}
BUTTON_GUID = GUID


def key_of(axis: int) -> str:
    return f"parent:axis:{axis}"


ITEMS = [
    {"kind": "axis", "id": n, "choiceLabel": label} for n, label in AXES.items()
] + [{"kind": "button", "id": 1, "choiceLabel": "Button 1"}]

LAYOUT_LOG: list[str] = []
PY_LOG: list[str] = []


class _Capture(logging.Handler):
    def emit(self, record: logging.LogRecord) -> None:
        PY_LOG.append(f"{record.levelname}: {record.getMessage()}")


logging.getLogger("system").addHandler(_Capture())
logging.getLogger("system").setLevel(logging.DEBUG)


class FakeLayout(QtCore.QObject):
    """The Device Bindings page's model as the window asks it."""

    def __init__(self) -> None:
        super().__init__()
        self.setProperty("deviceName", STICK)
        self.can_delete: dict[str, bool] = {}
        self.pane_dirty = False
        self.hardware: Any = None

    def ask(self, name: str, args: tuple) -> Any:  # noqa: ANN401
        LAYOUT_LOG.append(f"{name}({json.dumps(list(args), separators=(',', ':'))})")
        if name == "deviceUuid":
            return str(GUID)
        if name == "layoutState":
            return json.dumps({"mode": MODE})
        if name == "itemInfo":
            for item in ITEMS:
                if args[0] == f"parent:{item['kind']}:{item['id']}":
                    return json.dumps(item)
            return ""
        if name == "orderedItems":
            return json.dumps(ITEMS)
        if name == "canDelete":
            return self.can_delete.get(args[0], True)
        if name == "paneDirty":
            return self.pane_dirty
        if name == "endPane":
            return None
        if name == "applyEdit":
            edit = self.hardware.pending_edit
            if edit is not None:
                edit()
            return True
        raise KeyError(name)


class FakeHardware:
    """`_HardwareBackend` as far as the window reaches it."""

    def __init__(self, profile: Any) -> None:  # noqa: ANN401
        self.profile = profile
        self.pending_edit: Any = None

    def _profile(self) -> Any:  # noqa: ANN401
        return self.profile


class FakeEditor:
    """`ResponseCurveModel.detached(...)`'s editor: only what the backend touches."""

    _handles = iter(range(100, 1000))

    def __init__(self) -> None:
        self.handle = next(self._handles)
        self.edited = _Signal()

    def setCurveColor(self, color: str) -> None:  # noqa: N802
        LAYOUT_LOG.append(f"editor.setCurveColor({color})")

    def setShowUnchanged(self, value: bool) -> None:  # noqa: N802
        LAYOUT_LOG.append(f"editor.setShowUnchanged({value})")

    @property
    def deadzone(self) -> int:
        return 0

    def dispose(self) -> None:
        LAYOUT_LOG.append(f"editor.dispose({self.handle})")

    def deleteLater(self) -> None:  # noqa: N802
        pass


class _Signal:
    def connect(self, fn: Any) -> None:  # noqa: ANN401
        pass


class FakeRelay:
    def edited(self, slot: str) -> None:
        LAYOUT_LOG.append(f"relay.edited({slot})")


def setup() -> tuple[Any, Any, Any, Any]:
    c._n[0] = 0  # noqa: SLF001
    profile = c.load("empty.xml")
    layout = FakeLayout()
    hardware = FakeHardware(profile)
    layout.hardware = hardware
    ri.layout_call = lambda model, name, *args: model.ask(name, args)  # type: ignore[assignment]
    ri.hardware_backend_of = lambda model: model.hardware  # type: ignore[assignment]
    backend = ri._SensitivityBackend()  # noqa: SLF001
    rec = ri._SensitivityRecord(1)  # noqa: SLF001
    rec.layout = layout
    rec.model = QtCore.QObject()
    rec.relay = FakeRelay()  # type: ignore[assignment]
    backend._records[1] = rec  # noqa: SLF001
    return backend, rec, layout, profile


def profile_xml(profile: Any) -> str:  # noqa: ANN401
    """The profile as a Save writes it (to a scratch file), unpruned."""
    path = Path(tempfile.mkdtemp(prefix="sens_")) / "p.xml"
    profile.to_xml(path, prune=False)
    return path.read_text(encoding="utf-8")


def record(
    steps: list[dict[str, Any]],
    backend: Any,  # noqa: ANN401
    profile: Any,  # noqa: ANN401
    name: str,
    *args: Any,  # noqa: ANN401
    xml: bool = False,
) -> Any:  # noqa: ANN401
    step: dict[str, Any] = {"name": name, "args": c.plain(list(args))}
    answer = None
    try:
        answer = backend.call(1, name, *args)
        step["answer"] = scrub(c.plain(answer))
    except Exception as e:  # noqa: BLE001 - recorded as Python raised it
        step["error"] = f"{type(e).__name__}: {e}"
    step["layout"] = list(LAYOUT_LOG)
    step["log"] = list(PY_LOG)
    LAYOUT_LOG.clear()
    PY_LOG.clear()
    if xml:
        step["xml"] = profile_xml(profile)
    steps.append(step)
    return answer


def scrub(value: Any) -> Any:  # noqa: ANN401
    """An editor's Qt address is not repeatable."""
    if isinstance(value, dict):
        return {k: (0 if k == "address" else scrub(v)) for k, v in value.items()}
    if isinstance(value, list):
        return [scrub(v) for v in value]
    return value


def with_editors() -> None:
    from action_plugins.response_curve.model import ResponseCurveModel

    ResponseCurveModel.detached = lambda data, parent: FakeEditor()  # type: ignore[assignment,method-assign]
    ri._SensitivityBackend  # noqa: B018
    import gremlin.ui.rust_action_editors as ed

    ed.qml_object = lambda editor: QtCore.QObject()  # type: ignore[assignment]


ADV_SPLINE = {
    "id": "adv-1",
    "deadzone": [-0.9, -0.05, 0.05, 0.9],
    "kind": "CubicSpline",
    "points": [[-1.0, -1.0], [0.0, 0.0], [0.5, 0.7], [1.0, 1.0]],
    "symmetric": True,
}
ADV_BEZIER = {
    "id": "adv-2",
    "deadzone": [-1.0, 0.0, 0.0, 1.0],
    "kind": "CubicBezierSpline",
    "points": [[-1.0, -1.0], [-0.5, -0.8], [-0.2, -0.1], [0.0, 0.0], [0.2, 0.1], [0.6, 0.9], [1.0, 1.0]],
    "symmetric": False,
}


def state(**changes: Any) -> dict[str, Any]:  # noqa: ANN401
    base: dict[str, Any] = {
        "precision_on": False,
        "button": None,
        "works": "held",
        "shape": "center",
        "gentle_end": "start",
        "normal": [0, 100],
        "precision": [0, 50],
        "kind": {"normal": "basic", "precision": "basic"},
    }
    base.update(changes)
    return base


def scenario_axis() -> dict[str, Any]:
    backend, rec, layout, profile = setup()
    steps: list[dict[str, Any]] = []

    def call(name: str, *args: Any, xml: bool = False) -> Any:  # noqa: ANN401
        return record(steps, backend, profile, name, *args, xml=xml)

    with_editors()
    # Small reads: the page's items, the Run lock, the open pane.
    call("running")
    for key in (key_of(1), key_of(9), "parent:button:1", "nonsense"):
        call("item_present", key)
    call("pane_holds", [key_of(1)])
    call("pane_holds", [])
    layout.can_delete[key_of(1)] = False
    call("pane_holds", [key_of(1)])
    layout.pane_dirty = True
    call("pane_holds", [key_of(1)])
    call("pane_block", [key_of(1), key_of(2)])
    layout.pane_dirty = False
    call("pane_block", [key_of(1), key_of(2)])
    layout.can_delete.clear()
    call("pane_block", [key_of(1)])
    # Another action on the axis, which the window must keep (S157).
    real = profile.get_input_item(GUID, InputType.JoystickAxis, 1, MODE, create_if_missing=True)
    binding = real.add_item_binding()
    for name in ("Description", "Axis Delta", "Dual Axis Deadzone", "Split Axis"):
        action = profile.library.create(name, InputType.JoystickAxis, item=real)
        binding.root_action.insert_action(action, "children")
    call("read", key_of(1), xml=True)
    call("read", key_of(2))
    call("read", key_of(9))
    call("read", "nonsense")
    # Basic write on the axis, and on Y as an "Also use for" axis.
    call("save_write", [key_of(1)], state(shape="one-end", normal=[30, 80]), xml=True)
    call("read", key_of(1))
    call("read", key_of(2))
    call("save_write", [key_of(1), key_of(2)], state(shape="one-end", normal=[30, 80]), xml=True)
    call("read", key_of(1))
    call("read", key_of(2))
    call("read", key_of(3))
    # A precision button on a stick button, held and switched.
    spec = {"kind": "button", "device_uuid": str(BUTTON_GUID), "input_id": 1, "key": None}
    made = call("make_button", spec)
    ident = made["ident"]
    call("button_name", ident)
    call("button_name", "unknown")
    call("button_test", ident, "held")
    call("button_test", ident, "switched")
    call("button_test", "unknown", "held")
    call(
        "save_write",
        [key_of(1)],
        state(precision_on=True, button=ident, works="held", precision=[10, 40]),
        xml=True,
    )
    call("read", key_of(1))
    call(
        "save_write",
        [key_of(1), key_of(2)],
        state(precision_on=True, button=ident, works="switched", precision=[10, 40]),
        xml=True,
    )
    call("read", key_of(1))
    call("read", key_of(2))
    # A keyboard key as the button.
    key_spec = {"kind": "key", "device_uuid": None, "input_id": None, "key": [30, False]}
    key_made = call("make_button", key_spec)
    call("button_name", key_made["ident"])
    call("button_test", key_made["ident"], "held")
    call(
        "save_write",
        [key_of(1)],
        state(precision_on=True, button=key_made["ident"], works="held"),
        xml=True,
    )
    call("read", key_of(1))
    # Advanced curves: the window's private data and editors.
    new = call("editor_new", "normal", ADV_SPLINE)
    call("data_state", "normal")
    call("data_state", "precision")
    call("editor_new", "precision", ADV_BEZIER)
    call("data_state", "precision")
    call(
        "save_write",
        [key_of(1)],
        state(
            precision_on=True,
            button=ident,
            kind={"normal": "advanced", "precision": "advanced"},
        ),
        xml=True,
    )
    call("read", key_of(1))
    call("editor_new", "normal", ADV_SPLINE)
    call("editor_drop", "normal")
    call("editor_drop", "normal")
    call("data_state", "normal")
    call(
        "save_write",
        [key_of(1)],
        state(kind={"normal": "advanced", "precision": "basic"}),
        xml=True,
    )
    call("read", key_of(1))
    # The pane holds an unsaved change: the write waits.
    layout.can_delete[key_of(1)] = False
    layout.pane_dirty = True
    call("pane_block", [key_of(1)])
    layout.can_delete.clear()
    layout.pane_dirty = False
    # Trace lines.
    call("trace", ["one", "two"])
    call("trace_opened", "Sensitivity — Test Stick · X Axis")
    # Remove: the window's pieces go, the rest stays (S159).
    call("remove_write", key_of(2), None, xml=True)
    call("remove_write", key_of(1), "Remove sensitivity of X Axis", xml=True)
    call("read", key_of(1))
    call("remove_write", key_of(9), None)
    del new
    return {"name": "axis", "steps": steps}


result = {
    "guid": str(GUID),
    "mode": MODE,
    "stick": STICK,
    "items": ITEMS,
    "scenarios": [scenario_axis()],
}
c.write(OUT, result)
