# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/runtime_order_expected.json: the order in which
today's Python program starts the runtime after the window (start-up steps
83-87) and stops it at quit (shutdown_cleanup S3-S13, then S14-S19), recorded
from `joystick_gremlin.main()` with every piece faked (Rust port, stage J1
group C: `native/crates/app/src/runtime/mod.rs`).

Also records what a failing step does: each shutdown step that raises is
logged ("Shutdown: <step>") and the next one still runs.

Read by native/crates/app/src/runtime/tests.rs.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_runtime_order_expected.py

Run it with a temporary USERPROFILE (it sets one itself). Nothing starts: no
window, driver, pipe, thread or network.
"""
# NOTE (J3 gate): this generator needs the removed joystick_gremlin.py (it runs its main() with every piece faked), which is gone with the Python
# program (reference/python/ has no shell). It cannot run any more; the golden it
# wrote stays a fixed file.

from __future__ import annotations

import contextlib
import json
import logging
import os
import sys
import tempfile
import types
from pathlib import Path
from typing import Any
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="runtime_order_")
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import joystick_gremlin as jg  # noqa: E402

OUT = Path(__file__).with_name("runtime_order_expected.json")


class Exit(Exception):
    pass


def record_main(fail: set[str]) -> dict[str, Any]:
    steps: list[str] = []
    logged: list[str] = []

    def step(name: str) -> Any:  # noqa: ANN401
        def call(*_a: object, **_k: object) -> None:
            steps.append(name)
            if name in fail:
                raise RuntimeError(f"{name} failed")

        return call

    class Capture(logging.Handler):
        def emit(self, record: logging.LogRecord) -> None:
            logged.append(f"{record.levelname}: {record.getMessage()}")

    syslog = logging.getLogger("system")
    handler = Capture()
    syslog.addHandler(handler)
    syslog.setLevel(logging.INFO)

    app = types.SimpleNamespace(exec=step("event loop"), backend=None, updater=None)
    fake_modules = {
        "gremlin.osc_discovery": types.SimpleNamespace(
            start=step("OSC discovery start"), shutdown=step("OSC discovery")
        ),
        "gremlin.osc": types.SimpleNamespace(
            OscRuntime=types.SimpleNamespace(
                instance=types.SimpleNamespace(
                    close_always=step("OSC always-listen close")
                )
            )
        ),
        "gremlin.control_api": types.SimpleNamespace(
            attach_ui=step("control API attach"),
            start=step("control API start"),
            stop=step("control API stop"),
        ),
        "gremlin.device_disable": types.SimpleNamespace(
            manager=lambda: types.SimpleNamespace(
                stop_helper=step("device helper stop")
            )
        ),
    }
    tts_manager = types.SimpleNamespace(close=step("text to speech close"))
    from gremlin import common, event_handler, tts
    from gremlin.modules import output
    from gremlin.ui import backend

    patches = [
        mock.patch.dict(sys.modules, fake_modules),
        mock.patch.object(jg, "_startup_failure", None),
        mock.patch.object(jg, "_shutdown_done", False),
        mock.patch.object(jg, "_no_hooks_offscreen", step("no hooks off-screen")),
        mock.patch.object(jg, "_check_second_copy", lambda: (None, True)),
        mock.patch.object(jg.gremlin.qt_log, "install", step("qt.log")),
        mock.patch.object(jg, "JoystickGremlinApp", lambda argv: app),
        mock.patch.object(jg, "_osc_open_always", step("OSC always-listen open")),
        mock.patch.object(
            jg.gremlin.ui.screen_saver_mode_model,
            "start",
            step("Screen Saver Mode start"),
        ),
        mock.patch.object(
            jg.gremlin.ui.screen_saver_mode_model, "shutdown", step("Screen Saver Mode")
        ),
        mock.patch.object(
            event_handler.EventListener,
            "instance",
            types.SimpleNamespace(terminate=step("event listener terminate")),
        ),
        mock.patch.object(jg, "_stop_run_for_quit", step("Run stop (5 s)")),
        mock.patch.object(
            backend.Backend,
            "instance",
            types.SimpleNamespace(
                process_monitor=types.SimpleNamespace(stop=step("process monitor stop"))
            ),
        ),
        mock.patch.dict(
            common.SingletonMetaclass._instances, {tts.TTSManager: tts_manager}
        ),
        mock.patch.object(output, "reset_drivers", step("vJoy and Xbox released")),
        mock.patch.object(jg.gremlin.signal, "close_hub", step("notice hub close")),
        mock.patch.object(jg.gremlin.threads, "shutdown", step("threads shutdown")),
        mock.patch.object(
            jg.gremlin.deferred_write, "flush_all", step("deferred writes flush")
        ),
        mock.patch.object(jg.gremlin.history, "close", step("history close")),
        mock.patch.object(jg, "release_qt", step("Qt released")),
        mock.patch.object(jg.os, "_exit", lambda code: (_ for _ in ()).throw(Exit())),
    ]
    with contextlib.ExitStack() as stack:
        for patch in patches:
            stack.enter_context(patch)
        try:
            jg.main()
        except Exit:
            steps.append("exit")
    syslog.removeHandler(handler)
    return {"steps": steps, "log": logged}


def main() -> None:
    result = {
        "normal": record_main(set()),
        # A raising step is logged and the next one runs (each step has its own try).
        "failing": record_main(
            {
                "event listener terminate",
                "OSC discovery",
                "Screen Saver Mode",
                "vJoy and Xbox released",
            }
        ),
    }
    OUT.write_text(json.dumps(result, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
