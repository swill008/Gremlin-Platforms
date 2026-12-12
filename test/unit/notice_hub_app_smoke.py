# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Off-screen run for test_notice_hub_app.py: the real program starts with
the Rust notice hub joined to `gremlin.signal` (J1-B), notices flow both
ways, and quit closes the hub cleanly. Prints RESULT {json}."""

from __future__ import annotations

import json
import sys
import threading

from smoke_exit import smoke_exit

sys.path.insert(0, ".")
sys.path.insert(0, "test")
import importlib.util

spec = importlib.util.spec_from_file_location("fake_hardware", "test/fake_hardware.py")
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

from PySide6 import QtCore  # noqa: E402

import joystick_gremlin  # noqa: E402

out: dict[str, object] = {}
try:
    app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])

    from gremlin import rust_ui  # noqa: E402
    from gremlin import signal as signal_module  # noqa: E402

    hub = signal_module.signal
    ui = rust_ui.load()
    out["attached"] = signal_module._hub_send is not None

    def settle() -> None:
        for _ in range(5):
            app.processEvents()

    # Python (and the program's own code) to Rust.
    sub = ui.notice_test_subscribe("oscDevicesFound", "direct", "rust")
    ui.notice_test_take()
    hub.oscDevicesFound.emit()
    out["python_to_rust"] = ui.notice_test_take()
    ui.notice_test_unsubscribe(sub)

    # Rust to Python's slots, from the main thread and from another one.
    heard: list[list[str]] = []
    hub.showNotification.connect(
        lambda title, text: heard.append([title, text, threading.current_thread().name])
    )
    ui.notice_test_send("showNotification", ("T", "main"))
    thread = threading.Thread(
        target=lambda: ui.notice_test_send("showNotification", ("T", "worker")),
        name="worker",
    )
    thread.start()
    thread.join(10)
    settle()
    out["rust_to_python"] = list(heard)
    heard.clear()

    # Quit: a queued notice posted before quit is made; joystick_gremlin's
    # shutdown closes the hub; one still waiting then is dropped.
    queued = ui.notice_test_subscribe("uiScaleChanged", "queued", "queued")
    ui.notice_test_take()
    ui.notice_test_send("uiScaleChanged", ())
    QtCore.QTimer.singleShot(0, app.quit)
    out["exec"] = app.exec()
    out["before_quit"] = ui.notice_test_take()
    ui.notice_test_send("uiScaleChanged", ())  # posted, still waiting
    # As joystick_gremlin.main after exec.
    joystick_gremlin.shutdown_cleanup()
    import gremlin.threads

    gremlin.threads.shutdown()
    out["detached"] = signal_module._hub_send is None
    settle()
    out["after_close_queued"] = ui.notice_test_take()
    ui.notice_test_send("showNotification", ("T", "after"))
    hub.showNotification.emit("P", "after")
    settle()
    out["after_close_python"] = list(heard)
except Exception as e:  # noqa: BLE001
    out["error"] = f"{type(e).__name__}: {e}"

from gremlin import input_thread  # noqa: E402

input_thread.stop()
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
