# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test mode starts beside the user's own copy and opens no network port
(spec 13 S32, D-13-TEST-MODE-GAPS).

The real program module is imported in a child process with
GREMLIN_TEST_API=1 and a temporary USERPROFILE (nothing reaches the user's
own folder). The child holds the instance lock itself, as another copy
would, and then runs the start-up's second-copy check: in test mode it must
return at once with no lock, no scan and no question. Then OSC's start-up
listen runs with OSC on: no listener may open, and the port stays free.
"""

from __future__ import annotations

import json
import os
import pathlib
import sys
from collections.abc import Iterator

import pytest

ROOT = pathlib.Path(__file__).resolve().parents[2]


@pytest.fixture(autouse=True)
def _osc_runtime_left_as_found() -> Iterator[None]:
    """OscRuntime is a singleton: a test here that opens it must close it.
    Left "always listening", the next settings change opened a real port in
    a later test (CI seed 228194: OSC listener left running, OSC encoder
    hold/release tests failed)."""
    from gremlin import osc

    runtime = osc.OscRuntime()
    before = runtime._needs_port()  # noqa: SLF001
    yield
    after = runtime._needs_port()  # noqa: SLF001
    assert after == before, "the shared OSC runtime was left needing the port"

CHILD = r"""
import json, socket, sys
import joystick_gremlin as jg
from gremlin import osc, test_api

out = {"enabled": test_api.enabled()}
other = jg.acquire_instance_lock()          # the other copy's lock
second = jg.acquire_instance_lock()
out["other_copy_holds_lock"] = other is not None and second is None
asked = []
jg._confirm_second_instance = lambda *a, **k: asked.append(a) or "quit"
lock, start = jg._check_second_copy()
out["lock"] = lock
out["start"] = start
out["asked"] = len(asked)

runtime = osc.OscRuntime()
runtime.open_always()
out["listener"] = runtime._listener is not None
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
try:
    s.bind(("127.0.0.1", 8001))
    out["port_free"] = True
except OSError:
    out["port_free"] = False
finally:
    s.close()
print("RESULT " + json.dumps(out))
"""


def _run_child(tmp_path: pathlib.Path, test_mode: bool) -> dict:
    (tmp_path / "Gremlin Platforms").mkdir(parents=True, exist_ok=True)
    env = dict(
        os.environ,
        USERPROFILE=str(tmp_path),
        QT_QPA_PLATFORM="offscreen",
        GREMLIN_OFFLINE="1",
        PYTHONIOENCODING="utf-8",
        QT_QPA_FONTDIR=os.environ.get(
            "QT_QPA_FONTDIR",
            os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"),
        ),
    )
    env.pop("GREMLIN_TEST_API", None)
    if test_mode:
        env["GREMLIN_TEST_API"] = "1"
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    done = proc_tree.run(
        [sys.executable, "-c", CHILD], timeout=120, cwd=ROOT, env=env, text=True
    )
    lines = [x for x in done.stdout.splitlines() if x.startswith("RESULT ")]
    assert lines, f"child failed:\n{done.stdout[-1500:]}\n{done.stderr[-3000:]}"
    return json.loads(lines[-1][7:])


def test_test_mode_skips_second_copy_check_and_opens_no_osc(
    tmp_path: pathlib.Path,
) -> None:
    got = _run_child(tmp_path, test_mode=True)
    assert got["enabled"] is True
    assert got["other_copy_holds_lock"] is True
    assert got["start"] is True
    assert got["lock"] is None
    assert got["asked"] == 0
    assert got["listener"] is False
    assert got["port_free"] is True


def test_osc_bind_does_nothing_in_test_mode(monkeypatch) -> None:  # noqa: ANN001
    from gremlin import osc, test_api

    monkeypatch.setattr(test_api, "_enabled", True)
    started: list[object] = []

    def opened(*a: object, **k: object) -> None:
        started.append(a)
        raise AssertionError("opened")

    monkeypatch.setattr(osc, "OscListener", opened)
    runtime = osc.OscRuntime()  # the shared one: close it again below
    try:
        runtime.open_always()
        assert started == []
        assert runtime._listener is None  # noqa: SLF001
    finally:
        runtime.close_always()


def test_osc_discovery_stays_off_in_test_mode(monkeypatch) -> None:  # noqa: ANN001
    from gremlin import osc_discovery, test_api

    monkeypatch.setattr(test_api, "_enabled", True)

    def started() -> None:
        raise AssertionError("started")

    monkeypatch.setattr(osc_discovery, "_make_relay", started)
    osc_discovery.start()
