# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""A Rust model's call into its Python backend can reach another Rust model at
once: the Python code emits a Qt signal whose QML handler calls the other
model's slot (History's Restore sends configChanged and profileChanged inside
its backend call). PySide lets the GIL go inside that C++ call while pyo3
still counts the thread as attached, so the second model's backend call must
take the GIL back itself (gremlin_ui python.rs `with_gil`); before, it called
Python without the GIL and the process crashed (access violation). Run in a
child process so a crash fails the test instead of ending the run."""

from __future__ import annotations

import os
import sys
from pathlib import Path

_REPO = Path(__file__).resolve().parents[2]

_CHILD = r"""
import sys
from pathlib import Path

REPO, TMP = sys.argv[1], sys.argv[2]
sys.path[:0] = [REPO, REPO + "/test"]

import rust_history
import rust_models
from PySide6 import QtCore, QtQml

from gremlin import history, shared_state
from gremlin.profile import Profile
from gremlin.ui import rust_install

history.folder = lambda: Path(TMP) / "history"
history._pruned = True
shared_state.current_profile = Profile()


class Relay(QtCore.QObject):
    poke = QtCore.Signal()


relay = Relay()
pokes = []


class Backend(rust_install._HistoryBackend):
    armed = False

    def read(self, replace):
        super().read(replace)
        if Backend.armed:
            Backend.armed = False
            pokes.append(1)
            relay.poke.emit()


backend = Backend()
first = rust_history.HistoryModel(backend)
# The second model, made by QML with a handler on a Python signal, as the
# windows listen to `signal` and `backend`.
engine = QtQml.QQmlEngine()
engine.rootContext().setContextProperty("relay", relay)
component = QtQml.QQmlComponent(engine)
component.setData(
    b"import QtQml\nimport Gremlin.Backend\n"
    b"QtObject { property int seen: 0\n"
    b"  property QtObject m: HistoryModel {}\n"
    b"  property Connections c: Connections { target: relay\n"
    b"    function onPoke() { m.reload(); seen = seen + 1 } } }",
    QtCore.QUrl(),
)
root = component.create()
assert root is not None, [e.toString() for e in component.errors()]

Backend.armed = True
first.reload()
rust_models.settle(50)
assert pokes == [1], pokes
assert root.property("seen") == 1, root.property("seen")
print("CHILD-OK", flush=True)
"""


def test_a_backend_call_that_reaches_another_rust_model_keeps_the_gil(
    tmp_path: Path,
) -> None:
    script = tmp_path / "child.py"
    script.write_text(_CHILD, encoding="utf-8")
    home = tmp_path / "home"
    home.mkdir()
    env = {
        **os.environ,
        "QT_QPA_PLATFORM": "offscreen",
        "USERPROFILE": str(home),
        "PYTHONUNBUFFERED": "1",
    }
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    done = proc_tree.run(
        [sys.executable, str(script), _REPO.as_posix(), tmp_path.as_posix()],
        cwd=_REPO,
        env=env,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=60,
    )
    output = done.stdout + done.stderr
    assert done.returncode == 0, f"child exited {done.returncode:#x}\n{output}"
    assert "CHILD-OK" in done.stdout, output
