# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes base_golden.json: scripted runs of the real Python ActionModel base class
(gremlin/ui/action_model.py, through RootModel) over a fake action, binding and library.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_base.py
"""

from __future__ import annotations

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

import gremlin.ui.action_model as am  # noqa: E402
from action_plugins.root import model as root_model  # noqa: E402
from gremlin import edits  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import ActionActivationMode, InputType  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

MODES = ["Deactivated", "Press", "Release", "Both", "Disallowed"]
NAMES = ["Alpha", "Beta", "Gamma", "Delta", "Epsilon"]


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class Library:
    def __init__(self, rec: list[str]) -> None:
        self.rec = rec

    def create(self, name: str, behavior: Any, item: Any = None) -> Any:
        self.rec.append(f"backend:library.create:{name},{behavior.name}")
        if name == "bad":
            return None
        action = SimpleNamespace(id=name)
        if name == "pick":
            action.start_new = lambda profile, item: self.rec.append(
                "backend:action.start_new:"
            )
        return action


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self, rec: list[str], root: Any) -> None:
        super().__init__()
        self.rec = rec
        self.root_action = root
        self.behavior = "button"
        self.behavior_type = InputType.JoystickButton
        self.can_move = True
        self.input_item_binding = SimpleNamespace(input_item=None, library=Library(rec))
        self._parent = SimpleNamespace(enumeration_index=7)

    def parent(self) -> Any:
        return self._parent

    def sync_data(self) -> None:
        self.rec.append("backend:binding.sync_data:")

    def can_move_action(self, source: int, target: int, container: Any) -> bool:
        self.rec.append(
            f"backend:binding.can_move_action:{source},{target},{container}"
        )
        return self.can_move

    def move_action(self, source: int, target: int, container: Any) -> None:
        self.rec.append(f"backend:binding.move_action:{source},{target},{container}")

    def remove_action(self, index: int) -> None:
        self.rec.append(f"backend:binding.remove_action:{index}")


def run(variant: int, seed: int) -> dict:
    rng = random.Random(f"base-{seed}-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    edits.note_edit = lambda: rec.append("edit_noted")
    data = SimpleNamespace(
        name="Root",
        icon="x",
        id="d1",
        action_label=rng.choice(["", "My label"]),
        activation_mode=getattr(ActionActivationMode, MODES[variant % 5]),
        insert_action=lambda action, selector: rec.append(
            f"backend:data.insert_action:{action.id},{selector}"
        ),
    )
    root = data if variant % 2 == 0 else SimpleNamespace(id="other")
    binding = Binding(rec, root)
    parent = QtCore.QObject()
    index = am.SequenceIndex(None, None, 0)
    model = root_model.model(data, binding, index, index, parent)
    meta = model.metaObject()
    for i in range(QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            sig = bytes(m.name().data()).decode()
            getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    program_signal.reloadCurrentInputItem.connect(
        lambda *a: rec.append("program:reloadCurrentInputItem")
    )
    program_signal.inputItemChanged.connect(
        lambda i: rec.append(f"later:inputItemChanged:{i}")
    )

    def state() -> dict:
        return {
            "actionLabel": model.actionLabel,
            "activateOnPress": model.activateOnPress,
            "activateOnRelease": model.activateOnRelease,
            "mode": data.activation_mode.name,
            "canChangeActivation": model.canChangeActivation,
        }

    state0 = state()
    initial_label = data.action_label
    initial_mode = data.activation_mode.name
    steps: list[list[Any]] = []
    results: list[dict] = []
    for _ in range(40):
        op = rng.choice(
            [
                "press",
                "release",
                "label",
                "behavior",
                "append",
                "drop",
                "remove",
                "compat",
            ]
        )
        rec.clear()
        err = None
        ret: Any = None
        if op == "press":
            v = rng.random() < 0.5
            steps.append(["press", v])
            model.activateOnPress = v
        elif op == "release":
            v = rng.random() < 0.5
            steps.append(["release", v])
            model.activateOnRelease = v
        elif op == "label":
            v = rng.choice(["", "My label", "Other"])
            steps.append(["label", v])
            model.actionLabel = v
        elif op == "behavior":
            steps.append(["behavior"])
            binding.behaviorChanged.emit()
        elif op == "append":
            name = rng.choice(["ok", "pick", "bad"])
            sel = rng.choice(["children", "container"])
            steps.append(["append", name, sel])
            model.appendAction(name, sel)
        elif op == "drop":
            s, t = rng.choice([(1, 1), (1, 2), (2, 0), (3, 0), (0, 4)])
            method = rng.choice(["append", "children", "container"])
            binding.can_move = rng.random() < 0.6
            steps.append(["drop", s, t, method, binding.can_move])
            model.dropAction(s, t, method)
        elif op == "remove":
            i = rng.choice([0, 1, 5])
            steps.append(["remove", i])
            model.removeAction(i)
        else:
            lst = rng.choice(
                [
                    [["Beta", True], ["Alpha", True], ["Gamma", False]],
                    [["Delta", True]],
                    [],
                    "broken",
                    [["Beta", True, 1], 5, ["Alpha", 0], ["Epsilon", 1], ["Beta", 1]],
                    [["Gamma", ""], ["Alpha", "x"], ["Zeta", True]],
                ]
            )
            avail = [[n, "root" if n == "Alpha" else "t"] for n in rng.sample(NAMES, 5)]
            steps.append(["compat", json.dumps(lst), avail])

            class Cfg:
                def value(self, *key: Any) -> Any:
                    return lst

            class PM:
                type_action_map = {  # noqa: RUF012
                    InputType.JoystickButton: [
                        SimpleNamespace(name=n, tag=t) for n, t in avail
                    ]
                }

            am.Configuration = Cfg
            am.PluginManager = PM
            try:
                ret = model.compatibleActions
            except Exception as e:  # noqa: BLE001
                err = f"{type(e).__name__}: {e}"
        QtCore.QCoreApplication.processEvents()
        results.append(
            {"effects": list(rec), "error": err, "ret": ret, "state": state()}
        )
    return {
        "name": f"base-{variant}",
        "action_label": initial_label,
        "mode": initial_mode,
        "is_root": variant % 2 == 0,
        "enumeration_index": 7,
        "state0": state0,
        "steps": steps,
        "results": results,
    }


def main() -> None:
    out = [run(v, 24) for v in range(10)]
    path = Path(__file__).with_name("base_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
