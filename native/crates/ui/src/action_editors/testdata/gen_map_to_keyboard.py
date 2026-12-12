# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes map_to_keyboard_golden.json: scripted runs of the real Python MapToKeyboardModel.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_map_to_keyboard.py

A step is the list of recorded keys as "scan,extended" texts; the file also holds the key
each text resolves to (its name, and whether it is a modifier), as Python's key table says.
"""

from __future__ import annotations

import importlib.util
import json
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

import action_plugins.map_to_keyboard as kb_mod  # noqa: E402
from gremlin import edits, keyboard  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def _frozen_model() -> Any:  # noqa: ANN401
    """The Python model, frozen when the editor moved to Rust."""
    path = Path(__file__).with_name("frozen_models") / "map_to_keyboard.py"
    spec = importlib.util.spec_from_file_location("frozen_model_map_to_keyboard", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


kb_model = _frozen_model()
CODES = [
    (0x2A, False),
    (0x1D, False),
    (0x38, False),
    (0x1E, False),
    (0x30, False),
    (0x48, True),
    (0x36, False),
]


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


def run_variant(variant: int, table: dict) -> dict:
    if True:
        rng = random.Random(f"kb-{variant}")
        rec: list[str] = []
        edits.note_edit = lambda: rec.append("edit_noted")
        data = kb_mod.create(InputType.JoystickButton)
        if variant % 2:
            data.keys = [keyboard.key_from_code(0x1E, False)]
        parent = QtCore.QObject()
        binding = Binding()
        index = SequenceIndex(None, None, 0)
        model = kb_model.model(data, binding, index, index, parent)
        meta = model.metaObject()
        for i in range(
            QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()
        ):
            m = meta.method(i)
            if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
                sig = bytes(m.name().data()).decode()
                getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
        program_signal.actionsChanged.connect(
            lambda *a: rec.append("program:actionsChanged")
        )
        initial = [k.name for k in data.keys]
        steps, results = [], []
        for _ in range(20):
            picked = [rng.choice(CODES) for _ in range(rng.choice([0, 1, 2, 3]))]
            steps.append([f"{s},{e}" for s, e in picked])
            rec.clear()
            model.updateInputs([SimpleNamespace(identifier=c) for c in picked])
            results.append(
                {
                    "effects": list(rec),
                    "keyCombination": model.keyCombination,
                    "keys": [k.name for k in data.keys],
                }
            )
        return {
            "name": f"kb-{variant}",
            "initial": initial,
            "table": table,
            "steps": steps,
            "results": results,
        }


def main() -> None:
    table: dict[str, list[Any]] = {}
    for scan, ext in CODES:
        key = keyboard.key_from_code(scan, ext)
        table[f"{scan},{ext}"] = [key.name, key in keyboard.modifier_keys()]
    out = [run_variant(v, table) for v in range(4)]
    path = Path(__file__).with_name("map_to_keyboard_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
