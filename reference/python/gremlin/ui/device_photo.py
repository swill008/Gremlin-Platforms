# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The device's background picture (07 S157, D-07-BG-COMPOSITE): a picture
of the whole visible background plane, kept in the device's folder as
pictures/device-photo.png and shown as "the device's photo" everywhere
(07 S127).

DevicePhotoMaker decides which folders need it made again and asks the
hidden QML host (DevicePhotoHost.qml, the editor's own renderer) to draw
one job at a time; the store owns the file (store.background_key,
device_photo_key, write_device_photo, remove_device_photo). It follows
signal.moduleFilesChanged, so every write path that changes a background
(editor Save, Import Device, Restore Import, History restore, Device
Library restore, Module Setup's Import Image, the Logical Device card's
pictures) makes it again; a save that leaves the background as it was
makes nothing (the key is the same).

Main thread only; no thread of its own (program-thread-rules). Its two
timers (the start-up check, a job's time limit) are single-shot QTimers the
maker owns: they belong to the window, not to a Run, so a Run's Stop
(run_scope) neither cancels nor fires them, and they end with the maker.
Both are made once and connected to the maker's own slots: no lambda holds
the maker, and no timer is deleted later (a lambda on a deleteLater'd child
timer was the maker's last reference, so the timer's deletion deleted the
maker, which deleted the timer again: a Fatal Python error, Aborted).
"""

from __future__ import annotations

import logging
from pathlib import Path

from PySide6 import QtCore, QtGui

from gremlin.modules import store
from gremlin.signal import signal  # noqa: F401 - the notice the maker follows

syslog = logging.getLogger("system")

# A job the host never answers is dropped after this (the renderer gives up
# on a picture that never loads after about 8 s).
JOB_TIMEOUT = 10.0
# A start-up check after the host is ready, for files made stale while the
# program was closed.
START_DELAY = 2.0
# Tries per folder and background key before it waits for the next change
# (a failed job is retried once, at the next check).
TRIES = 2

def want(device_name: str, guid: str) -> None:
    """The running maker's request(); nothing without one. profilePhotoUrl
    calls it when the file is missing or stale (07 S127 fallback). The maker
    is Rust (device_photo_model.rs, H23)."""
    # TEMP (TMP-6): removed at J3 (the switch); Python call into the Rust photo maker
    from gremlin import rust_ui

    rust_ui.load().device_photo_want(device_name, guid)


def _temp_dir() -> Path:
    return store.folder() / "cache" / "device-photo"


# DevicePhotoMaker, which decides which folder's picture to make and asks the
# hidden QML host for it, is Rust (Gremlin.Backend, device_photo_model.rs,
# H23; rust_install.new_device_photo_maker); its frozen copy is
# native/crates/ui/src/device_map/testdata/frozen_device_photo.py. What stays
# here is the picture work it calls: white_path, matte, _with_key.


def white_path(out: Path) -> Path:
    """Where the host saves the picture drawn on white: beside the one on
    black, "<name>.white.png" (an off-screen grab keeps no transparency)."""
    out = Path(out)
    return out.with_name(out.stem + ".white.png")


def matte(on_black: QtGui.QImage, on_white: QtGui.QImage) -> QtGui.QImage:
    """One transparent picture from the same drawing on black and on white:
    alpha is 255 minus the difference between the two, the colour the one
    on black (already premultiplied by that alpha)."""
    black = on_black.convertToFormat(QtGui.QImage.Format.Format_RGB32)
    diff = on_white.convertToFormat(QtGui.QImage.Format.Format_RGB32)
    painter = QtGui.QPainter(diff)
    painter.setCompositionMode(
        QtGui.QPainter.CompositionMode.CompositionMode_Difference
    )
    painter.drawImage(0, 0, black)
    painter.end()
    diff.invertPixels()
    out = bytearray(bytes(black.constBits()))
    # Green of the inverted difference (all three channels match for a
    # drawing on black and on white) as alpha.
    out[3::4] = bytes(diff.constBits())[1::4]
    image = QtGui.QImage(
        bytes(out),
        black.width(),
        black.height(),
        black.bytesPerLine(),
        QtGui.QImage.Format.Format_ARGB32_Premultiplied,
    )
    return image.convertToFormat(QtGui.QImage.Format.Format_ARGB32)


def _with_key(on_black: Path, on_white: Path, key: str) -> bytes | None:
    """The transparent PNG made from the two pictures, with the background
    key in its text chunk; None when either is unreadable or they differ
    in size."""
    black = QtGui.QImage(str(on_black))
    white = QtGui.QImage(str(on_white))
    if black.isNull() or white.isNull() or black.size() != white.size():
        return None
    image = matte(black, white)
    image.setText(store.DEVICE_PHOTO_KEY, key)
    data = QtCore.QByteArray()
    buffer = QtCore.QBuffer(data)
    buffer.open(QtCore.QIODevice.OpenModeFlag.WriteOnly)
    saved = image.save(buffer, "PNG")  # pyright: ignore[reportCallIssue, reportArgumentType]
    buffer.close()
    return bytes(data.data()) if saved else None
