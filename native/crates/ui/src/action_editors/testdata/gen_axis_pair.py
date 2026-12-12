# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes axis_pair_golden.json: scripted runs of the real Python MergeAxisModel's axis
properties and axis_pair_view.switch_instance over a real MergeAxisData and a fake binding
and library.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_axis_pair.py
"""

from __future__ import annotations

import importlib.util
import json
import logging
import random
import sys
import uuid
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import action_plugins.merge_axis as ma_mod  # noqa: E402
from action_plugins.axis_pair import AxisRef  # noqa: E402
from gremlin import edits  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402
from test.unit.frozen_input_identifier import InputIdentifier  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def _frozen_model() -> Any:  # noqa: ANN401
    """The Python model, frozen when the editor moved to Rust."""
    folder = Path(__file__).with_name("frozen_models")
    sys.path.insert(0, str(folder))
    spec = importlib.util.spec_from_file_location(
        "frozen_model_merge_axis", folder / "merge_axis.py"
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ma_model = _frozen_model()
GUIDS = [uuid.UUID(int=1), uuid.UUID(int=2), None]
TYPES = [InputType.JoystickAxis, InputType.JoystickButton, None]
IDS = [1, 2, None]


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class Library:
    def __init__(self, rec: list[str], flags: dict) -> None:
        self.rec = rec
        self.flags = flags

    def used_elsewhere(self, data: Any, item: Any) -> bool:
        self.rec.append("backend:library.used_elsewhere:")
        return self.flags["used"]

    def get_action(self, action_id: Any) -> Any:
        self.rec.append(f"backend:library.get_action:{action_id}")
        return SimpleNamespace(id=action_id)

    def adopt(self, item: Any, action: Any) -> Any:
        self.rec.append("backend:library.adopt:")
        return action


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()
    rootActionChanged = QtCore.Signal()

    def __init__(self, rec: list[str], flags: dict, here: Any) -> None:
        super().__init__()
        self.rec = rec
        self.behavior_type = InputType.JoystickAxis
        self.input_item_binding = SimpleNamespace(
            input_item=here, library=Library(rec, flags)
        )
        self.rootActionChanged.connect(
            lambda: rec.append("backend:binding.rootActionChanged:")
        )

    def append_action(self, action: Any, seq: Any) -> None:
        self.rec.append(f"backend:binding.append_action:{seq.index}")

    def remove_action(self, seq: Any) -> None:
        self.rec.append(f"backend:binding.remove_action:{seq.index}")


def t(guid: Any, kind: Any, ident: Any) -> list:
    return [
        None if guid is None else str(guid),
        None if kind is None else kind.name,
        ident,
    ]


def run(variant: int) -> dict:
    rng = random.Random(f"ap-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    edits.note_edit = lambda: rec.append("edit_noted")
    here = SimpleNamespace(
        device_id=GUIDS[0], input_type=InputType.JoystickAxis, input_id=1
    )
    flags = {"used": False}
    data = ma_mod.create(InputType.JoystickAxis)
    data.axis_in1 = (
        AxisRef(GUIDS[0], InputType.JoystickAxis, 1) if variant % 2 else AxisRef()
    )
    data.axis_in2 = AxisRef(GUIDS[1], InputType.JoystickAxis, 2)
    parent = QtCore.QObject()
    binding = Binding(rec, flags, here)
    index = SequenceIndex(None, None, 0)
    model = ma_model.model(data, binding, index, index, parent)
    meta = model.metaObject()
    for i in range(QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            sig = bytes(m.name().data()).decode()
            getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    for idx, view in model._axis_views.items():
        view._view.changed.connect(lambda i=idx: rec.append(f"sig:axis{i}View.changed"))

    def ax(r: Any) -> list:
        return t(r.device_guid, r.input_type, r.input_id)

    def state() -> dict:
        return {
            "axis1": ax(data.axis_in1),
            "axis2": ax(data.axis_in2),
            "view1": ax(model._axis_views[1]._view),
            "view2": ax(model._axis_views[2]._view),
        }

    first = [ax(data.axis_in1), ax(data.axis_in2)]
    steps: list[list[Any]] = []
    results: list[dict] = []
    for _ in range(40):
        op = rng.choice(["show", "set", "switch"])
        rec.clear()
        if op == "show":
            idx = rng.choice([1, 2])
            steps.append(["show", idx])
            _ = model.firstAxis if idx == 1 else model.secondAxis
        elif op == "set":
            idx = rng.choice([1, 2])
            g, k, i = rng.choice(GUIDS), rng.choice(TYPES), rng.choice(IDS)
            if rng.random() < 0.4:
                g, k, i = GUIDS[0], InputType.JoystickAxis, 1
            steps.append(["set", idx, t(g, k, i)])
            ident = InputIdentifier(g, k, i)
            if idx == 1:
                model.firstAxis = ident
            else:
                model.secondAxis = ident
        else:
            same = rng.random() < 0.3
            used = rng.random() < 0.5
            flags["used"] = used
            other = str(uuid.UUID(int=rng.getrandbits(128)))
            steps.append(["switch", "SAME" if same else other, same, used])
            model.mergeAction = str(data.id) if same else other
        results.append({"effects": list(rec), "state": state()})
    return {
        "name": f"ap-{variant}",
        "axis1": first[0],
        "axis2": first[1],
        "here": t(GUIDS[0], InputType.JoystickAxis, 1),
        "steps": steps,
        "results": results,
    }


def main() -> None:
    out = [run(v) for v in range(4)]
    path = Path(__file__).with_name("axis_pair_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
