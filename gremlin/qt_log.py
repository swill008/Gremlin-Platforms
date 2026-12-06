# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Qt's own messages in logs/qt.log.

Qt reports QML warnings, binding notices (the program turns on
qt.qml.binding.removal) and plugin errors itself, outside Python's logging.
Started from a console they showed there; started any other way they went
to the Windows debugger, where nobody saw them, and none reached the logs.

Not qInstallMessageHandler: a Python handler deadlocks while QML compiles
on Qt's loader thread. Instead Qt always writes to the error stream
(QT_FORCE_STDERR_LOGGING), and the error stream goes into a pipe; a thread
copies each line to qt.log with the time, and to the console when there is
one. No Python code runs inside Qt's call. Anything else written to the
error stream (a Python traceback) is kept the same way.

Qt writes with the C library's stderr. In the installed program (no
console) that stream starts with no file at all (number -2), so moving the
error stream alone left every Qt message lost (QML errors and warnings,
PySide's notes); only Python's own writes arrived. The stream is reopened
onto the same pipe then. It must be the C library already loaded (the one
Qt and Python use), never a second copy: the frozen program's ctypes looks
for a named library in its own folder first, found nothing loadable there,
and the stream was never reopened (verified with a windowed PyInstaller
build, 2026-12-06).

Each start writes MARKER through Qt's own message path, so a qt.log with
no marker after a start means the capture is broken.

qt.log is moved to qt.log.1 at start-up once it is over MAX_BYTES, and one
session writes at most CAP_BYTES to it (the console still gets the rest).
"""

from __future__ import annotations

import ctypes
import os
import sys
import time
from pathlib import Path

from gremlin import threads

MAX_BYTES = 1_000_000
CAP_BYTES = 5_000_000
NAME = "qt.log"

# The error stream as it was (the console, or None), while installed.
_saved_fd: int | None = None
# The C library stderr's own copy of the pipe, when it had no file (no console).
_crt_fd: int | None = None
_installed = False
_IONBF = 0x0004  # Windows C library value
# The C library Qt and Python share. Kept in a name, not written in the
# CDLL call: PyInstaller copies a library named there into the program
# folder (as "ucrtbase", which can't be loaded).
_CRT = "ucrtbase.dll"
MARKER = "qt.log: capturing Qt messages"


def _loaded_crt() -> ctypes.CDLL | None:
    """The C library already in the process, or None."""
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.GetModuleHandleW.restype = ctypes.c_void_p
    kernel32.GetModuleHandleW.argtypes = [ctypes.c_wchar_p]
    handle = kernel32.GetModuleHandleW(_CRT)
    if not handle:
        return None
    return ctypes.CDLL(_CRT, handle=handle)


def _attach_c_stderr() -> int | None:
    """Points the C library's stderr (what Qt writes to) at the error
    stream (fd 2) when it has no file of its own, as in a program without a
    console. Returns the file number it now uses; None when nothing was
    needed or it couldn't be done."""
    if sys.platform != "win32":
        return None
    try:
        crt = _loaded_crt()
        if crt is None:
            return None
        crt.__acrt_iob_func.restype = ctypes.c_void_p
        crt.__acrt_iob_func.argtypes = [ctypes.c_uint]
        crt._fileno.argtypes = [ctypes.c_void_p]
        crt._wfreopen.restype = ctypes.c_void_p
        crt._wfreopen.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p, ctypes.c_void_p]
        crt.setvbuf.argtypes = [
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_size_t
        ]
        stream = crt.__acrt_iob_func(2)
        if crt._fileno(stream) == 2:
            return None
        # Gives the stream a file (the lowest free number), then makes that
        # file the pipe too. fd 2 is taken, so it can't be 2.
        if not crt._wfreopen("NUL", "w", stream):
            return None
        fd = crt._fileno(stream)
        if fd < 0:
            return None
        os.dup2(2, fd)
        crt.setvbuf(stream, None, _IONBF, 0)
        return fd
    except (OSError, AttributeError, ValueError):
        return None


def _rotate(path: Path, limit: int) -> None:
    try:
        if path.stat().st_size > limit:
            os.replace(path, path.with_name(path.name + ".1"))
    except OSError:
        pass


def _copy(read_fd: int, path: Path, console: int | None, cap: int) -> None:
    """Copies the pipe to the file (each line with the time) and the console
    until the pipe closes."""
    first_console = console
    written = 0
    partial = b""
    full = False
    try:
        out = open(path, "ab", buffering=0)
    except OSError:
        out = None
    try:
        while True:
            try:
                chunk = os.read(read_fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            if console is not None:
                try:
                    os.write(console, chunk)
                except OSError:
                    console = None
            if out is None or full:
                continue
            lines = (partial + chunk).split(b"\n")
            partial = lines.pop()
            stamp = time.strftime("%Y-%m-%d %H:%M:%S ").encode()
            text = b"".join(stamp + line.rstrip(b"\r") + b"\n" for line in lines)
            if written + len(text) > cap:
                text = stamp + b"[qt.log is full for this session]\n"
                full = True
            try:
                out.write(text)
                written += len(text)
            except OSError:
                out = None
        if out is not None and partial and not full:
            stamp = time.strftime("%Y-%m-%d %H:%M:%S ").encode()
            out.write(stamp + partial.rstrip(b"\r") + b"\n")
    finally:
        if out is not None:
            out.close()
        os.close(read_fd)
        if first_console is not None:
            os.close(first_console)


def _stop() -> None:
    """Gives the error stream back (the pipe closes, the copying ends)."""
    global _installed, _saved_fd, _crt_fd
    if not _installed:
        return
    _installed = False
    try:
        sys.stderr.flush()
    except Exception:
        pass
    if _crt_fd is not None:
        # The C stream's copy of the pipe goes too, or the copying never ends.
        null = os.open(os.devnull, os.O_WRONLY)
        os.dup2(null, _crt_fd)
        os.close(null)
        _crt_fd = None
    if _saved_fd is not None:
        os.dup2(_saved_fd, 2)
        os.close(_saved_fd)
        _saved_fd = None
    else:
        null = os.open(os.devnull, os.O_WRONLY)
        os.dup2(null, 2)
        os.close(null)


def install(folder: Path, cap: int = CAP_BYTES, limit: int = MAX_BYTES) -> bool:
    """Sends Qt's messages (and the error stream) to folder/qt.log as well
    as the console; call before the Qt application is made. False when the
    error stream can't be redirected (nothing changes then)."""
    global _installed, _saved_fd, _crt_fd
    if _installed:
        return True
    os.environ["QT_FORCE_STDERR_LOGGING"] = "1"
    path = Path(folder) / NAME
    _rotate(path, limit)
    try:
        console: int | None = os.dup(2)
    except OSError:
        console = None
    try:
        read_fd, write_fd = os.pipe()
        os.dup2(write_fd, 2)
        os.close(write_fd)
    except OSError:
        if console is not None:
            os.close(console)
        return False
    # A program without a console has no sys.stderr: give it the pipe.
    if sys.stderr is None:
        sys.stderr = open(
            2,
            "w",
            buffering=1,
            closefd=False,
            encoding="utf-8",
            errors="backslashreplace",
        )
    _crt_fd = _attach_c_stderr()
    _saved_fd = os.dup(console) if console is not None else None
    _installed = True
    threads.start("Qt log", _copy, read_fd, path, console, cap, stop=_stop)
    _mark()
    return True


def _mark() -> None:
    """Writes MARKER the way Qt writes its own messages."""
    try:
        from PySide6 import QtCore

        QtCore.qInfo(MARKER)
    except Exception:
        pass
