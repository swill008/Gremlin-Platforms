# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Condition editor drives the real QML (ConditionAction.qml with its
Comparator.qml and the hat selector), loaded off-screen in the program's engine:
no QML error or warning, every condition's row and comparator shown, and a
hat toggle written through the Rust hat list into the condition's data."""

from __future__ import annotations

import json
import os
import pathlib
import sys
from typing import Any

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]

_CODE = """
import json, os, sys
sys.path.insert(0, '.')
sys.path.insert(0, 'test')
import importlib.util
spec = importlib.util.spec_from_file_location('fake_hardware', 'test/fake_hardware.py')
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()
import gremlin.ui.update_model as um
um.startup = lambda *a, **k: None
import joystick_gremlin
from PySide6 import QtCore, QtQml, QtQuick, QtTest
messages = []
def handler(kind, ctx, text):
    if 'qml' in text.lower() or 'Unable to assign' in text or 'Error' in text:
        messages.append(text)
QtCore.qInstallMessageHandler(handler)
app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
engine = app.engine
import uuid
import action_plugins.condition as cond_mod
from action_plugins.condition import condition as ca
from action_plugins.condition import model as cm
from gremlin.types import InputType
from gremlin.ui.action_model import SequenceIndex

class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()
    def __init__(self):
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.root_action = None
        self.input_item_binding = type('N', (), {'input_item': None, 'library': None})()
    def get_child_actions(self, index, selector):
        return []

data = cond_mod.create(InputType.JoystickHat)
current = ca.CurrentInputCondition()
current.set_input_type(InputType.JoystickHat)
vjoy = ca.VJoyCondition()
stick = ca.JoystickCondition()
stick.set_inputs([])
data.conditions = [current, vjoy, stick]
owner = QtCore.QObject()
index = SequenceIndex(None, None, 0)
model = cm.model(data, Binding(), index, index, owner)
url = QtCore.QUrl.fromLocalFile(
    os.path.join(sys.argv[1], 'action_plugins', 'condition', 'ConditionAction.qml'))
component = QtQml.QQmlComponent(engine, url)
obj = component.createWithInitialProperties({'action': model.qobject})
out = {'errors': [e.toString() for e in component.errors()]}
if obj is not None:
    QtTest.QTest.qWait(200)
    comparators = model.conditions
    out['types'] = [m.conditionType for m in comparators]
    out['comparators'] = [
        m.comparator.typeName if m.comparator else None for m in comparators]
    hat = comparators[0].comparator.model
    hat.hatNorth = True
    QtTest.QTest.qWait(50)
    out['hat'] = [d.name for d in current.comparator.directions]
out['messages'] = messages
print('RESULT ' + json.dumps(out), flush=True)
os._exit(0)
"""


@pytest.fixture(scope="module")
def loaded(tmp_path_factory: pytest.TempPathFactory) -> dict[str, Any]:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
    import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

    home = tmp_path_factory.mktemp("home")
    (home / "Gremlin Platforms").mkdir()
    script = home / "condition_qml.py"
    script.write_text(_CODE, encoding="utf-8")
    env = dict(os.environ, USERPROFILE=str(home), QT_QPA_PLATFORM="offscreen")
    result = proc_tree.run(
        [sys.executable, str(script), str(_ROOT)],
        cwd=_ROOT,
        env=env,
        text=True,
        timeout=120,
    )
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[0][len("RESULT ") :])


# What a bare engine says whatever the model (the program's `bsi` icons object is not
# there; a binding is read once before its Loader is active).
_NOISE = ("bsi is not defined", "Cannot read property", "[undefined]", "[null]")


def test_the_condition_qml_loads_without_errors(loaded: dict[str, Any]) -> None:
    assert loaded["errors"] == []
    real = [m for m in loaded["messages"] if not any(n in m for n in _NOISE)]
    assert real == []
    # The model's own members all reached QML: no missing method, no wrong type.
    assert not [m for m in loaded["messages"] if "is not a function" in m]


def test_every_condition_and_comparator_is_shown(loaded: dict[str, Any]) -> None:
    assert loaded["types"] == ["current_input", "vjoy", "joystick"]
    assert loaded["comparators"] == ["direction", "pressed", None]


def test_a_hat_toggle_reaches_the_condition(loaded: dict[str, Any]) -> None:
    assert loaded["hat"] == ["North"]
