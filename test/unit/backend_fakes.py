# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-258): test shim: the real Backend with stand-ins for the program's start-
#   up: removed at J3 with the Python face.

"""A real Backend (the Python face of the Rust object) with stand-ins for what the
program's start-up would make: the Run, the profile, the configuration, the recovery
copies and the process monitor. For tests of the Run and Stop, highlight pause and
the profile calls without drivers, the input thread or the event listener."""

from __future__ import annotations

from types import SimpleNamespace
from typing import Any

from gremlin.profile import Profile
from gremlin.ui import backend


class FakeRunner:
    """Stands in for the Run's runner."""

    def __init__(self) -> None:
        self.running = False

    def start(self, _profile: object, _mode: str) -> None:
        self.running = True

    def stop(self) -> None:
        self.running = False

    def is_running(self) -> bool:
        return self.running


class FakeRecovery:
    """Stands in for ProfileRecovery: nothing kept, nothing offered."""

    def __init__(self) -> None:
        self.saved_paths: list[object] = []

    def saved(self, path: object) -> None:
        self.saved_paths.append(path)

    def forget_session(self) -> None:
        pass

    def offer_for(self, _path: object) -> None:
        return None

    def discard(self, _path: object) -> None:
        pass

    def tick(self, _profile: object) -> None:
        pass


_made: list[Any] = []


def release_all() -> None:
    """Every Backend `fake_backend` made lets go (the Run's hold on input highlighting
    and its answers to global signals)."""
    while _made:
        _made.pop().release()


def fake_backend(
    *,
    runner: Any = None,  # noqa: ANN401
    run_control: Any = None,  # noqa: ANN401
    profile: Profile | None = None,
    config: Any = None,  # noqa: ANN401
    mode: str = "Default",
    process_monitor: Any = None,  # noqa: ANN401
    change_monitor: Any = None,  # noqa: ANN401
) -> Any:  # noqa: ANN401
    """A Backend with no start-up: `runner`, `run_control`, `profile` and `config`
    are what the test gives, the rest is quiet."""
    cls = backend.Backend.klass
    be = cls.__new__(cls)
    be.engine = None
    be.config = config or SimpleNamespace(
        value=lambda *_a: True, set=lambda *_a: None
    )
    be.profile = profile or Profile()
    be.restart_on_exit = False
    be.runner = runner or FakeRunner()
    be._run_control = run_control or SimpleNamespace(
        start=be.runner.start, stop=be.runner.stop
    )
    be.process_monitor = process_monitor or SimpleNamespace(
        start=lambda: None, stop=lambda: None
    )
    be.joystick_change_monitor = change_monitor or SimpleNamespace(
        should_process=lambda _e: True
    )
    be._recovery = FakeRecovery()
    be._attach()
    be.ui_state.setCurrentMode(mode)
    _made.append(be)
    return be


# ---- a test's own stand-in object, run through the real Backend ----------------------

_STATE = ("_wanted_active", "_starting", "_autoload_held", "_autoload_missing")


def real(stub: Any) -> Any:  # noqa: ANN401
    """The real Backend behind a test's stand-in object `stub` (a SimpleNamespace
    with the parts of a Backend the test gives: `config`, `profile`, `runner`,
    `_run_control`, `ui_state.currentMode`, and recorders such as `activate_gremlin`,
    `loadProfile` and `activityChanged`). Made once per stub; the Backend's own state
    is copied from and back to the stub around every `call`."""
    made = getattr(stub, "_real_backend", None)
    if made is not None:
        return made
    runner = getattr(stub, "runner", None) or FakeRunner()
    record = getattr(stub, "activate_gremlin", None)
    run_control = getattr(stub, "_run_control", None)
    if run_control is None:

        def start(*_a: object) -> None:
            runner.start(None, "")
            if record:
                record(True)

        def stop() -> None:
            runner.stop()
            if record:
                record(False)

        run_control = SimpleNamespace(start=start, stop=stop)
    mode = getattr(getattr(stub, "ui_state", None), "currentMode", "Default")
    be = fake_backend(
        runner=runner,
        run_control=run_control,
        profile=getattr(stub, "profile", None),
        config=getattr(stub, "config", None),
        mode=mode,
    )
    be._host.profile_snapshot = lambda: "snapshot"  # type: ignore[method-assign]
    if hasattr(stub, "loadProfile"):
        be.loadProfile = stub.loadProfile
    changed = getattr(stub, "activityChanged", None)
    if changed is not None:
        be.activityChanged.connect(lambda: changed.emit())
    stub._real_backend = be
    return be


def _sync_in(be: Any, stub: Any) -> None:  # noqa: ANN401
    if hasattr(stub, "profile"):
        be.profile = stub.profile
    state: dict[str, Any] = {}
    if hasattr(stub, "_wanted_active"):
        state["wanted_active"] = bool(stub._wanted_active)
        if isinstance(be.runner, FakeRunner):
            be.runner.running = state["wanted_active"]
    if hasattr(stub, "_starting"):
        state["starting"] = bool(stub._starting)
    if hasattr(stub, "_autoload_missing") or hasattr(stub, "_autoload_held"):
        state["autoload_held"] = getattr(stub, "_autoload_held", None)
        state["autoload_missing"] = sorted(getattr(stub, "_autoload_missing", set()))
    if state:
        be._call("set_state", state)


def _sync_out(be: Any, stub: Any) -> None:  # noqa: ANN401
    state = be._state()
    if hasattr(stub, "_wanted_active"):
        stub._wanted_active = state["wanted_active"]
    if hasattr(stub, "_starting"):
        stub._starting = state["starting"]
    if hasattr(stub, "_autoload_held"):
        stub._autoload_held = state["autoload_held"]
    if hasattr(stub, "_autoload_missing"):
        stub._autoload_missing = set(state["autoload_missing"])
    if hasattr(stub, "profile"):
        stub.profile = be.profile


def call(stub: Any, method: str, *args: object, **kwargs: object) -> Any:  # noqa: ANN401
    """`Backend.<method>(stub, *args)`, run by the real Backend."""
    be = real(stub)
    _sync_in(be, stub)
    try:
        return getattr(be, method)(*args, **kwargs)
    finally:
        _sync_out(be, stub)


def prop(stub: Any, name: str) -> Any:  # noqa: ANN401
    """`Backend.<name>` (a property) as the real Backend gives it for `stub`."""
    be = real(stub)
    _sync_in(be, stub)
    return getattr(be, name)


def cant_send_notice(loaded: object) -> str:
    """The load notice for bindings that can't be sent, for the profile `loaded`
    (what the Backend shows when it opens one; the rules own the text)."""
    be = fake_backend(profile=loaded)  # type: ignore[arg-type]
    return str(be._call("cant_send_notice"))
