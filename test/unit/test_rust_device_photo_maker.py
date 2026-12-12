# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust DevicePhotoMaker (H23 slice b, device_photo_model.rs over the
photo.rs rules) does what the Python maker of gremlin/ui/device_photo.py did,
with the same fake host (test_device_photo_maker._Host): the same jobs, the
same picture written with the same key. And the races: a render finishing
after the maker closed, after its job timed out, and after the background
changed while it was drawn; the module-files notice its own write sends,
arriving while it is still working; want() reaching the running maker."""

from __future__ import annotations

import json
from collections.abc import Iterator
from pathlib import Path

import pytest
import rust_device_map as rdm  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin.modules import store
from test.unit import test_device_photo_maker as base

# The Python DevicePhotoMaker moved to Rust (H23): its frozen copy is the reference.
python_dp = rdm.frozen("frozen_device_photo")

modules = base.modules
notices = base.notices
_ = (modules, notices)


@pytest.fixture
def maker(
    modules: Path, notices: list[int], qapp: QtCore.QCoreApplication
) -> Iterator[rdm.PhotoMaker]:
    made = rdm.PhotoMaker()
    yield made
    made.close()


def _photo(path: Path) -> tuple[bytes, str]:
    return store.device_photo_path(path).read_bytes(), store.device_photo_key(path)


def test_the_picture_and_its_key_match_the_python_maker(
    modules: Path, notices: list[int], qapp: QtCore.QCoreApplication
) -> None:
    results = []
    for make in (python_dp.DevicePhotoMaker, rdm.PhotoMaker):
        path = base._device("Stick One", [base._bg(), dict(base._CHIP)])
        made = make()
        try:
            host = base._Host(made)  # type: ignore[arg-type]
            made.setProperty("hostReady", True)
            made.request("Stick One", "")
            assert len(host.jobs) == 1
            _token, nodes, pictures, side, out = host.jobs[0]
            results.append(
                (
                    json.loads(nodes),
                    pictures,
                    side,
                    Path(out).parent.name,
                    _photo(path),
                    sorted(p.name for p in base._temp_files()),
                    len(notices),
                )
            )
        finally:
            made.close()
        store.device_photo_path(path).unlink()
        notices.clear()
    assert results[1] == results[0]


def test_a_render_finishing_after_the_maker_closed_leaves_nothing(
    maker: rdm.PhotoMaker,
) -> None:
    path = base._device("Stick One", [base._bg()])
    host = base._Host(maker)  # type: ignore[arg-type]
    host.auto = False
    maker.setProperty("hostReady", True)
    maker.request("Stick One", "")
    assert len(host.jobs) == 1
    maker.close()
    host.answer(0)  # the window's renderer finishes after the window closed
    assert not store.device_photo_path(path).exists()
    assert base._temp_files() == [], "its late files go"


def test_a_render_finishing_after_its_job_timed_out_is_dropped_then_retried(
    maker: rdm.PhotoMaker,
) -> None:
    path = base._device("Stick One", [base._bg()])
    host = base._Host(maker)  # type: ignore[arg-type]
    host.auto = False
    maker.setProperty("hostReady", True)
    maker.request("Stick One", "")
    maker._timed_out()
    host.answer(0)
    assert not store.device_photo_path(path).exists()
    assert base._temp_files() == []
    # Retried once at the next check.
    host.auto = True
    maker.check_all()
    assert len(host.jobs) == 2
    assert store.device_photo_current(path)


def test_a_background_changed_while_it_was_drawn_is_drawn_again(
    maker: rdm.PhotoMaker,
) -> None:
    path = base._device("Stick One", [base._bg()])
    host = base._Host(maker)  # type: ignore[arg-type]
    host.auto = False
    maker.setProperty("hostReady", True)
    maker.request("Stick One", "")
    base._write(path, [base._bg(fx=0.4)])
    host.auto = True
    host.answer(0)
    assert len(host.jobs) == 2
    assert store.device_photo_key(path) == base._key_now(path)


def test_the_notice_its_own_write_sends_waits_for_the_write(
    maker: rdm.PhotoMaker, monkeypatch: pytest.MonkeyPatch
) -> None:
    """store.notify_module_files inside rendered reaches check_all at once in
    Python (a nested call); here it is taken when rendered ends: the file is
    current, nothing is drawn twice."""
    path = base._device("Stick One", [base._bg()])
    other = base._device("Stick Two", [base._bg(fx=0.1)])
    host = base._Host(maker)  # type: ignore[arg-type]
    checks: list[int] = []

    def notify() -> None:
        checks.append(1)
        maker.check_all()

    monkeypatch.setattr(store, "notify_module_files", notify)
    maker.setProperty("hostReady", True)
    maker.request("Stick One", "")
    assert store.device_photo_current(path)
    assert store.device_photo_current(other), (
        "the check after the write found Stick Two"
    )
    assert len(host.jobs) == 2
    assert len(checks) == 2


def test_want_reaches_the_running_rust_maker(maker: rdm.PhotoMaker) -> None:
    from gremlin import rust_ui

    path = base._device("Stick One", [base._bg()])
    host = base._Host(maker)  # type: ignore[arg-type]
    maker.setProperty("hostReady", True)
    assert rust_ui.load().device_photo_want("Stick One", "") is True
    assert len(host.jobs) == 1
    assert store.device_photo_current(path)
    maker.close()
    store.device_photo_path(path).unlink()
    rust_ui.load().device_photo_want("Stick One", "")
    assert len(host.jobs) == 1, "a closed maker takes no request"
