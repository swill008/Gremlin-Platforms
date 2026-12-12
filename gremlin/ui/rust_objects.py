# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-257): wrap/adopt for Rust objects made in the Python hybrid: removed at J3
#   (no Python wrappers then).

"""Python's handle on a QObject the Rust UI module made (identifiers, list
models, the UI state).

shiboken's `wrapInstance` gives a plain wrapper that nothing invalidates when Qt
deletes the object (a `deleteLater`, a parent going): a later call through the
wrapper would use freed memory. `wrap` makes the wrapper behave as PySide's own
classes do: it is invalidated when the C++ object is destroyed (a later call
raises RuntimeError "Internal C++ object already deleted"). An object made
without a parent belongs to the Python reference: it hangs under a pool object
and is deleted (`deleteLater`) when the wrapper is freed. A holder QObject per
object is not used: a collection of the wrapper's reference cycle inside the
destructor of the object (Python runs there, on `destroyed`) would delete the
holder, and with it the object a second time.
"""

from __future__ import annotations

import weakref
from typing import Any

import shiboken6
from PySide6 import QtCore

from gremlin import rust_ui

_pool: QtCore.QObject | None = None


def _the_pool() -> QtCore.QObject:
    """The parent of the objects Python owns (made once, lives to the end)."""
    global _pool
    if _pool is None:
        _pool = QtCore.QObject()
    return _pool


def _release(address: int, alive: list[bool]) -> None:
    """The Python reference to an object went: Qt deletes it (when it is still
    there). Not through a new wrapper: the dying one is still the wrapper of that
    address, and `wrapInstance` would hand it out again."""
    if alive[0]:
        rust_ui.load().delete_later(address)


def wrap(
    make: Any,  # noqa: ANN401
    parent: QtCore.QObject | None = None,
    kind: type[QtCore.QObject] = QtCore.QObject,
) -> Any:  # noqa: ANN401
    """The Rust object `make(parent_address)` creates, wrapped as `kind`."""
    owner = parent if parent is not None else _the_pool()
    address = make(int(shiboken6.getCppPointer(owner)[0]))
    obj: Any = shiboken6.wrapInstance(address, kind)
    alive = [True]
    ref = weakref.ref(obj)

    def destroyed(*_: object) -> None:
        # Qt deleted the object: the wrapper must not be used again.
        alive[0] = False
        wrapper = ref()
        if wrapper is not None:
            shiboken6.invalidate(wrapper)

    obj.destroyed.connect(destroyed)
    if parent is None:
        weakref.finalize(obj, _release, address, alive)
    return obj


def adopt(address: int, kind: type[QtCore.QObject] = QtCore.QObject) -> Any:  # noqa: ANN401
    """The Python wrapper of a Rust object that is already there and owned by Qt
    (an identifier a model made): the same wrapper while one is alive, invalidated
    when Qt deletes the object. Nothing deletes it when the wrapper goes."""
    if not address:
        return None
    obj: Any = shiboken6.wrapInstance(address, kind)
    if not getattr(obj, "_rust_hooked", False):
        obj._rust_hooked = True
        ref = weakref.ref(obj)

        def destroyed(*_: object) -> None:
            wrapper = ref()
            if wrapper is not None:
                shiboken6.invalidate(wrapper)

        obj.destroyed.connect(destroyed)
    return obj
