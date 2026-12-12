# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The OSC Add window's Listening text reads OSC's file through its Rust backend
(native/crates/ui backends/osc_info.rs, J2-W2A), over the same Rust owner as
gremlin.osc_device_file (09 S96). Spec: none (no behaviour change)."""

from __future__ import annotations

from pathlib import Path

import pytest
import rust_osc  # pyright: ignore[reportMissingImports]  (test/)
from qt_app import app  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import osc_device_file as odf
from gremlin import rust_ui
from gremlin.ui import rust_install


@pytest.fixture
def osc_file(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    file = tmp_path / "osc.json"
    monkeypatch.setattr(odf, "path", lambda: file)
    return file


def test_the_python_backend_is_gone_and_the_rust_one_is_installed() -> None:
    assert not hasattr(rust_install, "_OscInfoBackend")
    assert not hasattr(rust_ui.load(), "set_osc_info_backend")
    assert callable(rust_ui.load().use_rust_osc_info_backend)


def test_a_file_edited_after_the_install_shows_at_once(osc_file: Path) -> None:
    app()
    info = rust_osc.OscSettingsInfo()
    assert "Input port: 8001" in info.summary()
    server = odf.read_server()
    server["port"] = 9123
    server["host"] = " 10.0.0.9 "
    assert odf.write_server(server)
    text = info.summary()
    assert "Input port: 9123" in text
    assert "Input host: 10.0.0.9\n" in text


def test_an_unreadable_file_reads_as_nothing_and_leaves_no_exception_behind(
    osc_file: Path,
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
) -> None:
    app()
    info = rust_osc.OscSettingsInfo()
    good = odf.path

    def broken() -> Path:
        raise OSError("disk went away")

    monkeypatch.setattr(odf, "path", broken)
    with caplog.at_level("ERROR"):
        text = info.summary()
    assert "Input port: None" in text
    assert "Targets: none" in text
    messages = [r.getMessage() for r in caplog.records]
    assert any(
        "OscSettingsInfo.summary raised: OSError: disk went away" in m for m in messages
    ), messages
    # The exception the file's hook raised was taken: the next Python call to the
    # same owner does not raise it again.
    monkeypatch.setattr(odf, "path", good)
    assert odf.read_server()["port"] == 8001
    assert "Input port: 8001" in info.summary()
