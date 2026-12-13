# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501

"""Makes control_picker_golden.json: the answers of the real Python `ControlPicker` (frozen
(frozen copy in frozen_models/map_to_logical_device.py, run over the frozen program)) for a Logical Device with mixed controls,
for an action driving each control, sitting on another control or none, and one whose
control is gone.

Run with the Poetry venv Python, a checkout of commit 23a1a322 as GREMLIN_PYTHON_ROOT and a
temporary USERPROFILE:
    GREMLIN_PYTHON_ROOT=<checkout> USERPROFILE=<temp dir> python gen_control_picker.py > control_picker_golden.json
"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

# The frozen Python program (commit 23a1a322): a checkout of it, as GREMLIN_PYTHON_ROOT.
ROOT = Path(os.environ["GREMLIN_PYTHON_ROOT"])
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.logical_device import LogicalDevice  # noqa: E402
from gremlin.types import InputType  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def frozen_module():
    """The frozen model file; its `InputIdentifier` import is a stub (the picker never uses
    one)."""
    import importlib.util
    import types

    for name in ("test", "test.unit"):
        sys.modules[name] = types.ModuleType(name)
    stub = types.ModuleType("test.unit.frozen_input_identifier")
    stub.InputIdentifier = object  # type: ignore[attr-defined]
    sys.modules[stub.__name__] = stub
    path = Path(__file__).with_name("frozen_models") / "map_to_logical_device.py"
    spec = importlib.util.spec_from_file_location("frozen_model_map_to_logical_device", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


class Owner(QtCore.QObject):
    """What `ControlPicker` asks of the model: its data, its own control, `set_target`."""

    def __init__(self, data, own) -> None:
        super().__init__()
        self._data = data
        self._own = own
        self.picked: list = []

    def own_control(self):
        return self._own

    def map_data(self):
        return self._data

    def set_target(self, input_type, input_id) -> None:
        self.picked.append((InputType.to_string(input_type), input_id))


def main() -> None:
    module = frozen_module()
    from action_plugins import map_to_logical_device as mld

    logical = LogicalDevice()
    for _ in range(3):
        logical.create(InputType.JoystickAxis)
    for _ in range(4):
        logical.create(InputType.JoystickButton)
    for _ in range(2):
        logical.create(InputType.JoystickHat)
    logical.set_user_label(logical.Input.Identifier(InputType.JoystickButton, 2), "Fire")
    logical.set_user_label(logical.Input.Identifier(InputType.JoystickAxis, 3), "Throttle")
    # Button 4 goes after the actions that name it were made: those actions are missing it.
    cases = []

    def case(kind, own, target, delete_after=None) -> None:
        data = mld.create(kind)
        data.logical_input_type = kind
        data.logical_input_id = target
        if delete_after is not None:
            logical.delete(logical.Input.Identifier(*delete_after))
        owner = Owner(data, own)
        picker = module.ControlPicker(owner)
        entry = {
            "kind": InputType.to_string(kind),
            "own": None if own is None else [InputType.to_string(own[0]), own[1]],
            "target": target,
            "missing": bool(data.logical_missing),
            # The Logical Device's controls of that type when the picker answered.
            "controls": [
                [e.id, e.choice_label] for e in logical.inputs_of_type([kind])
            ],
            "choices": picker.choices,
            "index": picker.index,
            "cantSendText": picker.cantSendText,
            "missingLabel": picker.missingLabel,
            "picks": [],
        }
        count = len(picker.choices)
        for row in range(-1, count + 1):
            owner.picked.clear()
            picker.pick(row)
            entry["picks"].append(owner.picked[0] if owner.picked else None)
        cases.append(entry)

    B, A, H = InputType.JoystickButton, InputType.JoystickAxis, InputType.JoystickHat
    case(B, None, 1)
    case(B, (B, 2), 1)
    case(B, (B, 2), 2)
    case(B, (A, 1), 1)
    case(A, None, 2)
    case(A, (A, 3), 3)
    case(H, (H, 1), 2)
    case(B, None, 99)
    case(B, (B, 4), 4, delete_after=(B, 4))
    # After a control is gone, the list is the rest.
    case(B, None, 1)
    json.dump({"cases": cases}, sys.stdout, indent=1, ensure_ascii=True)
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
