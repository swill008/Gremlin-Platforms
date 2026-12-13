# SPDX-License-Identifier: GPL-3.0-only
"""`gremlin.macro.PlayingMacro`: the thread `MacroManager.playing_threads()` lists for a
macro run.

Python's list holds `threading.Thread` objects. The app plays macros on its own
scheduler, so no Python thread exists: this is a `threading.Thread` the host marks as
started and never starts. `is_alive` and `join` ask the app's run; `name` and `daemon`
are what `gremlin.threads.start("macro", ...)` gave (a non-daemon thread called
"Gremlin-Platforms: macro"). `ident` and `native_id` are None: they belong to a real
thread. The names `_run_alive` and `_run_join` are put in this module by the host
(Rust). The class is kept as `_PlayingMacro`: scripts have no `PlayingMacro` name in
Python's `gremlin.macro`."""

import threading as _threading


class PlayingMacro(_threading.Thread):
    def __init__(self, run: int) -> None:
        super().__init__(name="Gremlin-Platforms: macro", daemon=False)
        self._run_number = run
        # Started, as a listed thread is: `start()` raises Python's "once" error and
        # `daemon` can no longer be set.
        self._started.set()

    def run(self) -> None:
        raise RuntimeError(
            "the app plays this macro run; it cannot be run from a script"
        )

    def is_alive(self) -> bool:
        return _run_alive(self._run_number)  # noqa: F821

    def join(self, timeout: float | None = None) -> None:
        # Waits until the run ends, at most `timeout` seconds (30 without one).
        _run_join(self._run_number, timeout)  # noqa: F821

    def __repr__(self) -> str:
        state = "started" if self.is_alive() else "stopped"
        return f"<{type(self).__name__}({self.name}, {state})>"


_PlayingMacro = PlayingMacro
del PlayingMacro
