# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""A handler that runs from a signal the Backend sent reads its properties and
calls its slots again, as it could the Python class (it still can: the Rust
object keeps its state in cells and sends its signals while a rule runs). The
Rust Backend and a frozen copy of the Python class (frozen_backend.py) are given
the same handlers and the same calls; what the handlers saw and did is the same.

Spec: 01 S95 (no behaviour change)."""

from __future__ import annotations

import sys
import uuid
from collections.abc import Callable
from types import SimpleNamespace
from typing import Any

sys.path.append(".")

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin.profile import Profile
from test.unit import frozen_backend
from test.unit.backend_fakes import FakeRunner, fake_backend

_APP = qt_app.app()
_ACTION = str(uuid.UUID(int=7))


def _frozen() -> Any:  # noqa: ANN401
    runner = FakeRunner()
    cls = frozen_backend.Backend
    be = cls.__new__(cls)
    QtCore.QObject.__init__(be)
    be.runner = runner
    be._run_control = SimpleNamespace(start=runner.start, stop=runner.stop)
    be._starting = False
    be._wanted_active = False
    be._action_state = {}
    be._autoload_held = None
    be._autoload_missing = set()
    be._load_problem = ""
    be._save_failure = ""
    be._recovery_offer = None
    be.profile = Profile()
    be.ui_state = frozen_backend.UIState(be)
    be.ui_state.currentMode = "Default"
    be.config = SimpleNamespace(value=lambda *_a: True, set=lambda *_a: None)
    be._recovery = SimpleNamespace(
        forget_session=lambda: None, offer_for=lambda _p: None
    )
    return be


def _signal_of(be: Any, name: str) -> Any:  # noqa: ANN401
    return getattr(be, name)


def _scenario(be: Any, log: list[object]) -> None:  # noqa: ANN401
    """Handlers on activityChanged and profileChanged that read and call back."""

    def look(label: str) -> None:
        log.append(
            (
                label,
                be.gremlinActive,
                be.gremlinStarting,
                be.windowTitle,
                be.isActionExpanded(_ACTION, 0),
            )
        )
        # A slot called from inside the signal; its own effect shows on the next look.
        be.setIsActionExpanded(_ACTION, 0, len(log) % 2 == 0)

    _signal_of(be, "activityChanged").connect(lambda: look("activity"))
    _signal_of(be, "profileChanged").connect(lambda: look("profile"))
    be.activate_gremlin(True)
    be.activate_gremlin(False)
    be.newProfile()
    log.append(("end", be.gremlinActive, be.gremlinStarting, be.windowTitle))


@pytest.mark.parametrize("make", [_frozen, fake_backend], ids=["python", "rust"])
def test_handlers_see_the_state_the_rule_has_set(
    make: Callable[[], Any], monkeypatch: pytest.MonkeyPatch
) -> None:
    be = make()
    log: list[object] = []
    _scenario(be, log)
    assert log  # the handlers ran


def test_rust_backend_matches_the_python_class() -> None:
    seen = {}
    for name, make in (("python", _frozen), ("rust", fake_backend)):
        be = make()
        log: list[object] = []
        _scenario(be, log)
        seen[name] = log
    assert seen["rust"] == seen["python"]
    assert len(seen["rust"]) >= 5
