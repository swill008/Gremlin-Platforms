# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A HardwareProfile is freed where it goes, with nothing left to reach it:
its labels timer ticking after the object was deleted does nothing. (The
Python object was once freed later by Python's cycle collector, on any
thread, with its labels timer still registered: an access violation at the
next tick. The Rust object (H23) holds no Python cycle; what is checked here
is the tick after the object went, and Save's picture walk on the way.)"""

from __future__ import annotations

import json
import pathlib

import pytest
import rust_device_map  # pyright: ignore[reportMissingImports]  (test/)
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6

from gremlin.modules import store
from gremlin.signal import signal


def test_save_then_delete_with_the_labels_timer_running(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    modules = tmp_path / "modules"
    modules.mkdir()
    monkeypatch.setattr(store, "folder", lambda: modules)
    store._dirs_changed()
    hw = rust_device_map.HardwareProfile()
    payload = {
        "nodes": [
            {
                "id": "bg",
                "kind": "draw",
                "shape": "image",
                "plane": "background",
                "src": "pictures/photo.png",
                "children": [{"shape": "image", "src": ""}],
            },
        ]
    }
    assert hw.save("Test Stick", json.dumps(payload))
    saved = json.loads(store.module_file("Test Stick").read_text(encoding="utf-8"))
    assert saved["nodes"][0]["src"] == "pictures/photo.png"
    signal.bindingsChanged.emit()  # the labels timer starts
    shiboken6.delete(hw.m)
    valid = shiboken6.isValid(hw.m)
    assert valid is False
    rust_models.settle(300)  # its tick comes and finds nothing
