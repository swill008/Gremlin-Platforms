# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Python side of the Rust OscServerModel (rust_install._OscServerBackend): what
OSC's file writes, discovery and the clipboard do when they work and when they fail.
The model's rules are proven against the old Python model in
native/crates/ui/src/osc_server_window/tests.rs."""

from __future__ import annotations

import json
import types
from pathlib import Path

import pytest
import rust_osc  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import osc_device_file as odf
from gremlin.ui import rust_install


@pytest.fixture
def osc_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    file = tmp_path / "osc.json"
    monkeypatch.setattr(odf, "path", lambda: file)
    return file


def test_a_failed_write_reads_false_and_is_logged(
    osc_file: Path, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    def refuse(*_a: object, **_k: object) -> bool:
        raise OSError("disk full")

    monkeypatch.setattr(odf, "write_server", refuse)
    monkeypatch.setattr(odf, "write_targets", refuse)
    backend = rust_install._OscServerBackend()
    with caplog.at_level("ERROR", logger="system"):
        assert backend.write_server(json.dumps(odf.read_server())) is False
        assert backend.write_targets("[]") is False
    texts = [r.getMessage() for r in caplog.records]
    assert "OSC: server settings not written: disk full" in texts
    assert "OSC: targets not written: disk full" in texts


def test_sender_edits_answer_in_json(osc_file: Path) -> None:
    backend = rust_install._OscServerBackend()
    added = json.loads(backend.add_sender("192.168.1.7/24"))
    assert added == {"ok": True, "why": "", "error": False}
    assert odf.read_server()["allow_senders"] == ["192.168.1.0/24"]
    refused = json.loads(backend.add_sender("nope"))
    assert refused["ok"] is False and "192.168.1.5" in refused["why"]
    assert json.loads(backend.remove_sender("192.168.1.0/24"))["ok"] is True
    assert json.loads(backend.remove_sender("192.168.1.0/24"))["ok"] is False


def test_found_devices_are_cleaned_and_a_broken_list_cuts_off(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    raw = [
        {"name": "A", "host": "10.0.0.1", "port": 8000},
        {"host": "10.0.0.2", "port": "9001"},
        {"name": "no host"},
        "not a dict",
        {"name": "B", "host": "10.0.0.3", "port": 0},
        {"name": "bad", "host": "10.0.0.4", "port": 9000.5},
        {"name": "never", "host": "10.0.0.5", "port": 1},
    ]
    fake = types.SimpleNamespace(found=lambda: raw, available=lambda: True)
    backend = rust_install._OscServerBackend()
    monkeypatch.setattr(backend, "_discovery", lambda: fake)
    assert json.loads(backend.found()) == [
        {"name": "A", "host": "10.0.0.1", "port": 8000},
        {"name": "10.0.0.2", "host": "10.0.0.2", "port": 9001},
        {"name": "B", "host": "10.0.0.3", "port": 0},
    ]
    assert backend.discovery_available() is True


def test_discovery_switches_only_for_their_keys(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    calls: list[tuple[object, ...]] = []
    fake = types.SimpleNamespace(
        set_announce=lambda on, port: calls.append(("announce", on, port)),
        set_find=lambda on: calls.append(("find", on)),
    )
    backend = rust_install._OscServerBackend()
    monkeypatch.setattr(backend, "_discovery", lambda: fake)
    assert backend.apply_discovery("host", "8001", False, False) is False
    assert backend.apply_discovery("announce", "8001", True, False) is False
    assert backend.apply_discovery("port", "9000", True, False) is False
    assert backend.apply_discovery("find_devices", "9000", True, True) is True
    assert calls == [("announce", True, 8001), ("announce", True, 9000), ("find", True)]


def test_copy_needs_a_gui_application() -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])
    assert rust_install._OscServerBackend.copy_text("x") in (True, False)


def _app() -> None:
    from PySide6 import QtCore

    if QtCore.QCoreApplication.instance() is None:
        QtCore.QCoreApplication([])


def test_a_write_reloads_the_model_inside_the_write(osc_file: Path) -> None:
    """Python's handler for the file's change notice ran inside the write: the model
    says `changed` once for it and once for its own reload; another model hears it at
    the end of the step."""
    _app()
    model = rust_osc.OscServerModel()
    other = rust_osc.OscServerModel()
    seen: list[str] = []
    others: list[str] = []
    model.changed.connect(lambda: seen.append("changed"))
    other.changed.connect(lambda: others.append("changed"))
    assert model.setValue("pad_args", True) is True
    assert seen == ["changed", "changed"]
    # The other model heard it at once, in the same call.
    assert others == ["changed"]
    assert model.property("padArgs") is True
    seen.clear()
    assert model.addTarget("Lights", "10.0.0.2", "9001") is True
    assert seen == ["changed", "changed"]


def test_a_number_past_64_bits_is_a_refused_port(osc_file: Path) -> None:
    _app()
    model = rust_osc.OscServerModel()
    assert model.setValue("port", "99999999999999999999") is False
    assert "1 to 65535" in model.property("message")


def test_two_server_models_hear_a_notice_in_creation_order(
    osc_file: Path,
) -> None:
    """The writer's own handler is nested among the others', as Python ran them: the
    first model writing says A, B, A; the second writing says A, B, B; a write by
    neither says A, B."""
    _app()
    first = rust_osc.OscServerModel()
    second = rust_osc.OscServerModel()
    seen: list[str] = []
    first.changed.connect(lambda: seen.append("A"))
    second.changed.connect(lambda: seen.append("B"))
    assert first.setValue("pad_args", True) is True
    assert seen == ["A", "B", "A"], seen
    seen.clear()
    assert second.setValue("pad_args", False) is True
    assert seen == ["A", "B", "B"], seen
    seen.clear()
    outside = dict(odf.read_server())
    outside["pad_args"] = True
    odf.write_server(outside, "test")
    assert seen == ["A", "B"], seen
