# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only
# TEMP (TMP-2): removed at J3 (the switch); hybrid-only, whole file

"""Loads the Rust UI module (`gremlin.gremlin_ui`, native/crates/ui) into this
PySide6 process and makes its objects (Rust port stage H).

`load()` adds PySide6's folder to the DLL search path first, so the module
binds to PySide6's Qt DLLs, then runs the start-up guard (both sides on one
Qt build, one Qt6Core.dll) and registers the QML module `Gremlin.Backend`.
This is the core half (the updater renders notes through it); what feeds the
UI's models is gremlin/ui/rust_install.py.
It must run before any QML engine loads; the app does it at start-up and
refuses to start when it fails. Build the module with
`python tools/build_ui.py`.
"""

from __future__ import annotations

import ctypes
import ctypes.wintypes
import os
import types
from typing import cast

import PySide6
from PySide6 import QtCore

_module: types.ModuleType | None = None
_dll_folder: object | None = None  # keeps PySide6's folder on the search path


class RustUiError(RuntimeError):
    """The Rust UI module is missing or does not run on PySide6's Qt."""


def pyside_qtcore_path() -> str:
    """Full path of the Qt6Core.dll PySide6 runs on."""
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.GetModuleHandleW.restype = ctypes.wintypes.HMODULE
    kernel32.GetModuleHandleW.argtypes = [ctypes.wintypes.LPCWSTR]
    kernel32.GetModuleFileNameW.restype = ctypes.wintypes.DWORD
    kernel32.GetModuleFileNameW.argtypes = [
        ctypes.wintypes.HMODULE, ctypes.wintypes.LPWSTR, ctypes.wintypes.DWORD,
    ]
    handle = kernel32.GetModuleHandleW("Qt6Core.dll")
    if not handle:
        return ""
    buffer = ctypes.create_unicode_buffer(32768)
    length = kernel32.GetModuleFileNameW(handle, buffer, len(buffer))
    return buffer.value[:length]


def load() -> types.ModuleType:
    """The loaded, checked module (loaded once); its interface is
    gremlin/gremlin_ui.pyi."""
    global _module, _dll_folder
    if _module is not None:
        return _module
    if _dll_folder is None:
        _dll_folder = os.add_dll_directory(os.path.dirname(PySide6.__file__))
    try:
        from gremlin import gremlin_ui
    except ImportError as e:
        raise RustUiError(
            "The program's Rust UI module (gremlin_ui) is missing or does not "
            f"load: {e}. Build it with `python tools/build_ui.py`."
        ) from e
    try:
        gremlin_ui.check_qt(QtCore.qVersion(), pyside_qtcore_path())
    except RuntimeError as e:
        raise RustUiError(f"The program's Rust UI module cannot run: {e}.") from e
    gremlin_ui.init_qml()
    _module = gremlin_ui
    return gremlin_ui


def wrap(address: int, parent: QtCore.QObject | None = None) -> QtCore.QObject:
    """A Rust-made QObject as a Python QObject, owned by `parent` when given."""
    import shiboken6

    obj = cast(QtCore.QObject, shiboken6.wrapInstance(address, QtCore.QObject))
    if parent is not None:
        obj.setParent(parent)
    return obj


def loaded() -> types.ModuleType | None:
    """The module when `load()` has run, else None."""
    return _module
