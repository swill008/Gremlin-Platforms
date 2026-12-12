# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes reference_golden.json: scripted runs of the real Python ReferenceModel
(action_plugins/reference/model.py) over a fake library (actions, inputs, pick list), a fake
binding and fake place names.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_reference.py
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

from gremlin import edits, references  # noqa: E402
from gremlin.error import GremlinError  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def _frozen_model(name: str) -> Any:  # noqa: ANN401
    """The Python editor the Rust one replaced (testdata/frozen_models/<name>.py)."""
    module_name = f"frozen_model_{name}"
    if module_name in sys.modules:
        return sys.modules[module_name]
    path = Path(__file__).with_name("frozen_models") / f"{name}.py"
    spec = importlib.util.spec_from_file_location(module_name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[module_name] = module
    spec.loader.exec_module(module)
    return module


rm = _frozen_model("reference")

BEHAVIORS = {
    "button": InputType.JoystickButton,
    "axis": InputType.JoystickAxis,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
}
LABELS = ["Map to vJoy", "Macro", "Condition", "Button 2", "Button 10", "Ärger", "x"]
MODES = ["Default", "Combat", "default", "Mode 10", "Mode 2"]
DEVICES = ["Stick", "Throttle", "stick", "Pedals 2", "Pedals 10"]
INPUT_NAMES = ["Button 2", "Button 10", "Axis 1", "Hat 1", "Button 02", "button 3"]
HEXDIGITS = "0123456789abcdefABCDEF"
BAD = ["", "xyz", "1234", "g" * 32, "{12345678-1234-1234-1234-123456789abc}"]


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class A:
    def __init__(
        self, n: int, tag: str, behavior: str, label: str, children: list[Any]
    ) -> None:
        self.id = uuid.UUID(int=n)
        self.tag = tag
        self.behavior_type = BEHAVIORS[behavior]
        self.behavior = behavior
        self.action_label = label
        self.icon = f"i{n}"
        self.children = children

    def get_actions(self) -> tuple[list[Any], None]:
        return (self.children, None)


class Input:
    def __init__(
        self, mode: str, device: str, name: str, uid: str, roots: list[A]
    ) -> None:
        self.mode = mode
        self.device = device
        self.name = name
        self.device_id = uid
        self.roots = roots


def run(variant: int, seed: int) -> dict:
    rng = random.Random(f"ref-{seed}-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    edits.note_edit = lambda: rec.append("edit_noted")
    references.place_parts = lambda e: (e.mode, e.device, e.name)
    references.place_label = lambda e: f"[{e.mode}] {e.device} - {e.name}"
    rm.Profile = SimpleNamespace(
        roots_of=lambda entries: [r for e in entries for r in e.roots]
    )

    count = rng.choice([5, 8, 12])
    behaviors = ["button", "button", "axis", "hat", "button"]
    acts: list[A] = [
        A(
            i + 2,
            rng.choice(["map", "macro", "condition", "root", "reference", "map"]),
            rng.choice(behaviors),
            rng.choice(LABELS),
            [],
        )
        for i in range(count)
    ]
    # Nest some actions inside others (parents earlier than children, no loops).
    for i, a in enumerate(acts):
        for _ in range(rng.choice([0, 0, 1, 2])):
            j = rng.randrange(i + 1, count + 1) if i + 1 < count else None
            if j is not None and j < count and acts[j] not in a.children:
                a.children.append(acts[j])
    me = A(1, "reference", "button", "Reference", [])
    # Some action holds the reference (so its holders are ancestors).
    holder = rng.choice(acts)
    holder.children.append(me)
    acts_all = [me, *acts]
    inputs: list[Input] = []
    for _ in range(rng.choice([2, 3, 4])):
        roots = rng.sample(acts_all, rng.choice([1, 2]))
        inputs.append(
            Input(
                rng.choice(MODES),
                rng.choice(DEVICES),
                rng.choice(INPUT_NAMES),
                rng.choice(["a1", "b2", "A1"]),
                roots,
            )
        )
    state = SimpleNamespace(
        item=None, behavior=rng.choice(["button", "axis", "hat", "key", "bogus"])
    )
    pool = list(acts_all)
    rng.shuffle(pool)

    class Library:
        def actions_by_predicate(self, predicate: Any) -> list[A]:
            return [a for a in acts_all if predicate(a)]

        def pick_list(self, predicate: Any, current: Any, item: Any) -> list[A]:
            found: list[A] = []
            seen: set[uuid.UUID] = set()
            for a in pool:
                if a.id in seen or not predicate(a):
                    continue
                seen.add(a.id)
                found.append(a)
            return found

        def _inputs(self) -> list[Input]:
            return inputs

        def get_action(self, key: uuid.UUID) -> A:
            rec.append(f"backend:library.get_action:{key}")
            for a in acts_all:
                if a.id == key:
                    return a
            raise GremlinError(f"Invalid key for library action: {key}")

        def adopt(self, item: Any, action: A) -> A:
            rec.append(f"backend:library.adopt:{action.id}")
            return A(action.id.int + 100, action.tag, action.behavior, "copy", [])

        def duplicate(self, action: A) -> Any:
            rec.append(f"backend:library.duplicate:{action.id}")
            if action.action_label == "x":
                return None
            return A(action.id.int + 200, action.tag, action.behavior, "dup", [])

    library = Library()

    class Binding(QtCore.QObject):
        behaviorChanged = QtCore.Signal()

        def __init__(self) -> None:
            super().__init__()
            self.behavior_type = InputType.JoystickButton
            self.input_item_binding = SimpleNamespace(input_item=None, library=library)

        def get_action_model_by_sidx(self, i: Any) -> Any:
            return SimpleNamespace(actionBehavior=state.behavior)

        def append_action(self, action: A, index: Any) -> None:
            rec.append(f"backend:binding.append_action:{action.id}")

        def remove_action(self, index: Any) -> None:
            rec.append("backend:binding.remove_action:")

    binding = Binding()
    parent = QtCore.QObject()
    index = SequenceIndex(None, None, 0)
    model = rm.model(me, binding, index, index, parent)
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )

    first_item = inputs[0] if variant % 2 else None
    binding.input_item_binding.input_item = first_item

    def inputs_json() -> list[dict]:
        return [
            {
                "mode": e.mode,
                "device": e.device,
                "name": e.name,
                "uid": e.device_id,
                "roots": [str(r.id) for r in e.roots],
                "is_item": e is first_item,
            }
            for e in inputs
        ]

    def acts_json() -> list[dict]:
        return [
            {
                "id": str(a.id),
                "tag": a.tag,
                "behavior": a.behavior,
                "label": a.action_label,
                "icon": a.icon,
                "children": [str(c.id) for c in a.children],
            }
            for a in acts_all
        ]

    initial = {
        "me": str(me.id),
        "acts": acts_json(),
        "inputs": inputs_json(),
        "item": 0 if first_item is not None else None,
        "pool": [str(a.id) for a in pool],
        "behavior": state.behavior,
    }
    steps: list[list[Any]] = []
    results: list[dict] = []
    prev: Any = None
    for _ in range(40):
        op = rng.choice(
            [
                "list",
                "list",
                "list",
                "behavior",
                "select",
                "rename",
                "item",
                "ref",
                "dup",
                "ref",
                "dup",
            ]
        )
        rec.clear()
        err = None
        ret: Any = None
        if op == "list":
            steps.append(["list"])
            try:
                cur = model.actions
                ret = {
                    "labels": cur._labels,
                    "values": cur._values,
                    "bootstrap": cur._bootstrap,
                    "reused": cur is prev,
                    "selected": cur._current_index,
                }
                prev = cur
            except Exception as e:  # noqa: BLE001
                err = f"{type(e).__name__}: {e}"
        elif op == "behavior":
            v = rng.choice(["button", "axis", "hat", "key", "bogus"])
            steps.append(["behavior", v])
            state.behavior = v
        elif op == "select":
            k = rng.choice([0, 1, 2, 5])
            steps.append(["select", k])
            if prev is not None:
                prev._current_index = k
        elif op == "rename":
            i = rng.randrange(len(acts_all))
            v = rng.choice(LABELS)
            steps.append(["rename", i, v])
            acts_all[i].action_label = v
        elif op == "item":
            v = rng.choice([None, *range(len(inputs))])
            steps.append(["item", v])
            first_item = None if v is None else inputs[v]
            binding.input_item_binding.input_item = first_item
        else:
            if rng.random() < 0.7:
                target = str(rng.choice(acts_all).id)
                if rng.random() < 0.3:
                    target = target.upper().replace("-", "")
                if rng.random() < 0.15:
                    target = str(uuid.UUID(int=999))
            else:
                target = rng.choice(BAD)
            plain = target.replace("-", "")
            if (
                rng.random() < 0.35
                and len(plain) == 32
                and set(plain) <= set(HEXDIGITS)
            ):
                h = plain
                if h:
                    target = rng.choice(
                        [
                            "0x" + h[2:],
                            "+" + h[1:],
                            "-" + h[1:],
                            " " + h[1:],
                            h[:-1] + "\t",
                            h[:10] + "_" + h[11:],
                            "_" + h[1:],
                            h[:-1] + "_",
                            "0x_" + h[3:],
                            "\u0663" + h[1:],
                            h[:5] + "__" + h[7:],
                            "0X" + h[2:],
                        ]
                    )
            steps.append(["ref" if op == "ref" else "dup", target])
            try:
                if op == "ref":
                    model.referenceAction(target)
                else:
                    model.duplicateAction(target)
            except Exception as e:  # noqa: BLE001
                err = f"{type(e).__name__}: {e}"
        QtCore.QCoreApplication.processEvents()
        results.append({"effects": list(rec), "error": err, "ret": ret})
        # The inputs' item flag follows the step "item".
        results[-1]["inputs"] = inputs_json() if op == "item" else None
        results[-1]["acts"] = acts_json() if op == "rename" else None
    return {
        "name": f"ref-{variant}",
        "initial": initial,
        "steps": steps,
        "results": results,
    }


def main() -> None:
    out = [run(v, 24) for v in range(10)]
    path = Path(__file__).with_name("reference_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
