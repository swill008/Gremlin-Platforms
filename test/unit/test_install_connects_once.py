# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Every install_* connects its notices once per process, however often it is
called (the app installs explicitly and the defaults/imports install too): a
second call replaces the backend and adds no connection, so one signal makes
one call, not two."""

from __future__ import annotations

import sys

sys.path.append(".")

import pytest
from PySide6 import QtCore

from gremlin.ui import rust_install


@pytest.fixture(scope="module", autouse=True)
def _installed_first() -> None:
    # The first call connects (outside the tests that count); the tests below
    # call each install again.
    for name in rust_install._DEFAULT_ORDER:
        getattr(rust_install, name)()


def _signals_of(obj: QtCore.QObject) -> list[tuple[QtCore.QObject, str]]:
    meta = obj.metaObject()
    found = []
    for index in range(meta.methodCount()):
        method = meta.method(index)
        if method.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            found.append((obj, bytes(method.methodSignature()).decode()))
    return found


def _watched() -> list[tuple[QtCore.QObject, str]]:
    """The program's notice sources the installs follow."""
    from gremlin import code_runner, event_handler
    from gremlin.modules.runtime import InputModuleRuntime
    from gremlin.signal import signal

    objects = [
        signal,
        event_handler.EventListener(),
        InputModuleRuntime(),
        code_runner.run_control(),
    ]
    return [pair for obj in objects for pair in _signals_of(obj)]


def _counts() -> dict[tuple[int, str], int]:
    return {
        (id(obj), sig): obj.receivers(QtCore.SIGNAL(sig))  # type: ignore[attr-defined]
        for obj, sig in _watched()
    }


def test_the_viewer_connects_its_notices_once() -> None:
    rust_install.install_viewer()
    before = _counts()
    rust_install.install_viewer()
    rust_install.install_viewer()
    assert _counts() == before


@pytest.mark.parametrize("name", rust_install._DEFAULT_ORDER)
def test_every_install_connects_once(name: str) -> None:
    install = getattr(rust_install, name)
    before = _counts()
    install()
    after = _counts()
    added = {k: after[k] - before[k] for k in after if after[k] != before[k]}
    assert not added, f"{name} connected again on its second call: {added}"
