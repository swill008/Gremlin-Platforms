# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes send_osc_golden.json: scripted runs of the real Python SendOscModel over a real
SendOscData, a fake binding and a fake target list.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_send_osc.py
"""

from __future__ import annotations

import importlib.util
import json
import logging
import random
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import action_plugins.send_osc as osc_mod  # noqa: E402
from gremlin import edits  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def _frozen_model() -> Any:  # noqa: ANN401
    """The Python model, frozen when the editor moved to Rust."""
    path = Path(__file__).with_name("frozen_models") / "send_osc.py"
    spec = importlib.util.spec_from_file_location("frozen_model_send_osc", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


osc_model = _frozen_model()

TARGETS = [
    [],
    [{"id": "t1", "name": "Mixer", "host": "127.0.0.1", "port": 9000}],
    [
        {"id": "t1", "name": "Mixer", "host": "127.0.0.1", "port": 9000},
        {"id": "t2", "name": "", "host": "localhost", "port": 9001},
    ],
]
ADDRESSES = ["", "/a/b", "/a/*", "bad", "/x y", " /ok ", "/a//b", "/{a,b}", "/ok/path"]
TEXTS = [
    "",
    "1",
    "0.5",
    "input",
    "fixed",
    "float",
    "int",
    "bool",
    "text",
    "auto",
    "bogus",
    "x",
]


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


def run(variant: int) -> dict:
    rng = random.Random(f"osc-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    edits.note_edit = lambda: rec.append("edit_noted")
    targets = list(TARGETS[variant % 3])
    osc_model._targets = lambda: targets
    osc_mod._targets = lambda: targets
    data = osc_mod.create(InputType.JoystickButton)
    data.target = rng.choice(["reply", "t1", "t2", "gone"])
    data.target_name = rng.choice(["", "Old name"])
    data.address = rng.choice(ADDRESSES)
    data.values = osc_mod.clean_values(
        [{"source": "input", "value": "2", "type": "int"}] if variant % 2 else []
    )
    parent = QtCore.QObject()
    binding = Binding()
    index = SequenceIndex(None, None, 0)
    model = osc_model.model(data, binding, index, index, parent)
    meta = model.metaObject()
    for i in range(QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            sig = bytes(m.name().data()).decode()
            getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )

    def row(r: dict) -> dict:
        return {"source": r["source"], "value": r["value"], "type": r["type"]}

    def state() -> dict:
        return {
            "target": data.target,
            "target_name": data.target_name,
            "address": data.address,
            "addressError": model.addressError,
            "values": [row(r) for r in data.values],
            "inputMin": repr(data.input_min),
            "inputMax": repr(data.input_max),
        }

    def first() -> dict:
        return {
            "target": data.target,
            "target_name": data.target_name,
            "address": data.address,
            "values": [row(r) for r in data.values],
            "inputMin": repr(data.input_min),
            "inputMax": repr(data.input_max),
        }

    initial = first()
    state0 = state()
    steps: list[list[Any]] = []
    results: list[dict] = []
    for _ in range(45):
        op = rng.choice(
            [
                "target",
                "address",
                "min",
                "max",
                "add",
                "remove",
                "field",
                "choices",
                "changed",
            ]
        )
        rec.clear()
        ret: Any = None
        if op == "target":
            v = rng.choice(["reply", "t1", "t2", "gone", ""])
            steps.append(["target", v])
            model.target = v
        elif op == "address":
            v = rng.choice(ADDRESSES)
            steps.append(["address", v])
            model.address = v
        elif op in ("min", "max"):
            v = rng.choice([0.0, 1.0, -1.0, 0.5, 100.0])
            steps.append([op, repr(v)])
            setattr(model, "inputMin" if op == "min" else "inputMax", v)
        elif op == "add":
            steps.append(["add"])
            model.addValue()
        elif op == "remove":
            i = rng.choice([-1, 0, 1, 2, 5])
            steps.append(["remove", i])
            model.removeValue(i)
        elif op == "field":
            i = rng.choice([-1, 0, 1, 2, 5])
            fld = rng.choice(["source", "value", "type", "other"])
            t = rng.choice(TEXTS)
            steps.append(["field", i, fld, t])
            model.setValueField(i, fld, t)
        elif op == "choices":
            steps.append(["choices"])
            ret = model.targetChoices
        else:
            steps.append(["changed"])
            model._targets_changed()
        results.append({"effects": list(rec), "ret": ret, "state": state()})
    return {
        "name": f"osc-{variant}",
        "targets": targets,
        "initial": initial,
        "state0": state0,
        "steps": steps,
        "results": results,
    }


def main() -> None:
    out = [run(v) for v in range(6)]
    path = Path(__file__).with_name("send_osc_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
