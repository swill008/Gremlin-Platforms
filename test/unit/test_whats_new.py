# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The What's New model (01 S183), the Rust WhatsNewModel made the way the app
makes it (gremlin.ui.rust_install.new_whats_new_model). The version choice and the
notes renderer have their own tests in native/crates/ui (whats_new.rs,
notes.rs)."""

from __future__ import annotations

import sys

sys.path.append(".")

import pathlib

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
import shiboken6
from PySide6 import QtCore

from gremlin import (
    rust_ui,
    util,
)
from gremlin.config import Configuration
from gremlin.types import PropertyType
from gremlin.ui import rust_install

_app = qt_app.app()


@pytest.fixture
def notes(monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path) -> pathlib.Path:
    for version in ("1.0.9", "1.0.10", "1.0.11", "1.0.12"):
        (tmp_path / f"{version}.md").write_text(
            f"## What's new in {version}\n\n### New\n- thing {version}\n",
            encoding="utf-8",
        )
    (tmp_path / "README.md").write_text("readme", encoding="utf-8")
    real = util.resource_path
    monkeypatch.setattr(
        util, "resource_path",
        lambda name: str(tmp_path) if name == "release-notes" else real(name),
    )
    monkeypatch.setattr(util, "get_code_version", lambda: "1.0.12")
    cfg = Configuration()
    cfg.register(
        "global", "internal", "last-run-version", PropertyType.String, "", "x", {}
    )
    return tmp_path


_owner = QtCore.QObject()


@pytest.fixture(autouse=True)
def _free_models() -> object:
    """Each test's Rust objects are owned by one QObject, deleted after it."""
    global _owner
    _owner = QtCore.QObject()
    yield
    shiboken6.delete(_owner)


def _model(last: str) -> QtCore.QObject:
    Configuration().set("global", "internal", "last-run-version", last)
    return rust_install.new_whats_new_model(_owner)


def test_shipped_notes_include_running_version() -> None:
    shipped = rust_ui.load().available_versions(util.resource_path("release-notes"))
    assert util.get_code_version() in shipped


def test_model(notes: pathlib.Path) -> None:
    model = _model("1.0.10")
    assert model.metaObject().className() == "WhatsNewModel"
    assert model.property("bannerVisible")
    assert model.property("bannerTitle") == "Updated to 1.0.12"
    assert model.property("bannerMessage") == "See what changed in this version."
    assert model.property("notesHtml") == ""
    model.showBannerNotes()
    html = model.property("notesHtml")
    assert "thing 1.0.11" in html and "thing 1.0.12" in html
    assert html.index("1.0.12") < html.index("1.0.11")
    assert "thing 1.0.10" not in html
    model.showCurrentNotes()
    html = model.property("notesHtml")
    assert "thing 1.0.12" in html and "thing 1.0.11" not in html
    model.dismissBanner()
    assert not model.property("bannerVisible")
    assert not _model("").property("bannerVisible")
    assert not _model("1.0.12").property("bannerVisible")
    assert not _model("1.0.13").property("bannerVisible")


def test_signals_and_a_missing_notes_file(notes: pathlib.Path) -> None:
    model = _model("1.0.11")
    banner: list[int] = []
    shown: list[int] = []
    model.bannerChanged.connect(lambda: banner.append(1))
    model.notesChanged.connect(lambda: shown.append(1))
    (notes / "1.0.12.md").unlink()
    model.showBannerNotes()
    assert "Release notes unavailable." in model.property("notesHtml")
    assert shown == [1]
    model.dismissBanner()
    model.dismissBanner()
    assert banner == [1]


def test_a_python_signal_reaches_a_rust_slot(notes: pathlib.Path) -> None:
    """A Python Signal (as on the signal hub) connected to a Rust slot by name
    (plan rust-port-screen-order.md risk 3)."""

    class Hub(QtCore.QObject):
        dismiss = QtCore.Signal()

    hub = Hub()
    model = _model("1.0.11")
    hub.dismiss.connect(model.dismissBanner)
    hub.dismiss.emit()
    assert not model.property("bannerVisible")


def test_unreadable_setting_gives_no_banner(
    notes: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def broken(*_args: object) -> str:
        raise RuntimeError("broken")

    monkeypatch.setattr(Configuration, "value", broken)
    assert not rust_install.new_whats_new_model(_owner).property("bannerVisible")
