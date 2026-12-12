# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Python's side of the Update window (01 S115-S118). The model itself, `updater`
in QML, is the Rust UpdateModel (native/crates/ui, update.rs and
update_model.rs); the decisions are gremlin_core's updater.rs. This file keeps
what Rust cannot reach yet: the settings (Configuration), the HTTP calls (no
HTTP client is in the Rust workspace, so urllib fetches and downloads), starting
the installer and opening the release page.

The installer only runs after Gremlin has shut down (see main()).
"""

from __future__ import annotations

import http.client
import logging
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Callable
from pathlib import Path

from PySide6 import (
    QtCore,
    QtGui,
)

from gremlin import (
    rust_ui,
    updater,
    util,
)
from gremlin.config import Configuration

_CHUNK = 64 * 1024

# The update being installed: set just before setup starts, read and cleared
# on the next start. Still on an older version then means setup failed and
# put the previous version back.
_PENDING = ("global", "internal", "update-pending-version")
_PENDING_SETUP = ("global", "internal", "update-pending-setup")


def _register(config: Configuration) -> None:
    """The settings the update keeps between runs (registering again
    changes nothing)."""
    from gremlin.types import PropertyType

    config.register(
        *_PENDING, PropertyType.String, "",
        "Version the in-app update was installing (checked on the next start).", {},
    )
    config.register(
        *_PENDING_SETUP, PropertyType.String, "",
        "Installer the in-app update ran (its log is beside it).", {},
    )


def _request(url: str, accept: bool) -> urllib.request.Request:
    """A GitHub request; only http(s) is ever opened (urllib also opens files)."""
    if urllib.parse.urlsplit(url).scheme not in ("http", "https"):
        raise ValueError(f"Not a web address: {url}")
    headers = {"User-Agent": "Gremlin-Platforms", "Connection": "close"}
    if accept:
        headers["Accept"] = "application/vnd.github+json"
    return urllib.request.Request(url, headers=headers)


def _why(exc: BaseException) -> str:
    """The transport's words for a failed request."""
    if isinstance(exc, urllib.error.URLError) and not isinstance(
        exc, urllib.error.HTTPError
    ):
        return str(exc.reason)
    return str(exc) or exc.__class__.__name__


class UpdateBackend:
    """What the Rust UpdateModel asks of Python (gremlin_ui.pyi UpdateBackend,
    native/crates/ui/src/update.rs). Tests and off-screen checks set
    GREMLIN_OFFLINE: nothing goes out."""

    def __init__(self) -> None:
        self._config = Configuration()
        _register(self._config)

    # --- facts ----------------------------------------------------------------

    @staticmethod
    def running_version() -> str:
        return util.get_code_version()

    @staticmethod
    def install_kind() -> str:
        return updater.install_kind(
            bool(getattr(sys, "frozen", False)), Path(sys.executable).parent
        )

    @staticmethod
    def updates_dir() -> str:
        return str(updater.updates_dir())

    @staticmethod
    def offline() -> bool:
        return bool(os.environ.get("GREMLIN_OFFLINE"))

    # --- settings -------------------------------------------------------------

    def check_for_updates(self) -> bool:
        return bool(self._config.value("global", "general", "check-for-updates"))

    def feed_url(self) -> str:
        return str(self._config.value("global", "internal", "update-feed-url") or "")

    def skipped_version(self) -> str:
        return str(
            self._config.value("global", "internal", "skipped-update-version") or ""
        )

    def set_skipped_version(self, version: str) -> None:
        self._config.set("global", "internal", "skipped-update-version", version)

    def last_run_version(self) -> str:
        return str(self._config.value("global", "internal", "last-run-version") or "")

    def set_last_run_version(self, version: str) -> None:
        self._config.set("global", "internal", "last-run-version", version)

    def pending(self) -> tuple[str, str]:
        return (
            str(self._config.value(*_PENDING) or ""),
            str(self._config.value(*_PENDING_SETUP) or ""),
        )

    def set_pending(self, version: str, setup: str) -> None:
        self._config.set(*_PENDING, version)
        self._config.set(*_PENDING_SETUP, setup)

    def save_now(self) -> None:
        """Saves the settings now; a settings file that can't be written
        (locked, read-only) is logged and the install carries on (the error
        stopped the quit: the installer never started)."""
        try:
            self._config.save_now()
        except Exception:
            logging.getLogger("system").exception("Update: could not save settings")

    # --- the outside world ----------------------------------------------------

    def fetch(self, url: str, timeout_ms: int) -> bytes:
        """The reply's bytes; raises with the transport's words."""
        if self.offline():
            raise OSError("offline")
        with urllib.request.urlopen(
            _request(url, True), timeout=timeout_ms / 1000
        ) as reply:
            return bytes(reply.read())

    def download(
        self,
        url: str,
        part: str,
        stall_ms: int,
        progress: Callable[[int], None],
        cancelled: Callable[[], bool],
    ) -> tuple[str, str]:
        """Downloads into the file `part`; returns ("finished" | "cancelled" |
        "write" | "network", text). A stall of stall_ms ends it."""
        if self.offline():
            return ("network", "offline")
        try:
            handle = open(part, "wb")
        except OSError as exc:
            return ("write", _why(exc))
        with handle:
            try:
                with urllib.request.urlopen(
                    _request(url, False), timeout=stall_ms / 1000
                ) as reply:
                    received = 0
                    while not cancelled():
                        chunk = reply.read(_CHUNK)
                        if not chunk:
                            return ("finished", "")
                        try:
                            handle.write(chunk)
                        except OSError as exc:
                            return ("write", _why(exc) or "the disk may be full")
                        received += len(chunk)
                        progress(received)
                    return ("cancelled", "")
            except (OSError, ValueError, http.client.HTTPException) as exc:
                return ("network", _why(exc))

    @staticmethod
    def start_detached(program: str, args: list[str], cwd: str) -> bool:
        return bool(QtCore.QProcess.startDetached(program, args, cwd))

    @staticmethod
    def open_url(url: str) -> None:
        QtGui.QDesktopServices.openUrl(QtCore.QUrl(url))


def startup(model: QtCore.QObject) -> None:
    """Run once the main window is up: the Rust model says so after a failed
    update, then checks if the user wants start-up checks. Called at once, as
    the Python model's startup() was."""
    QtCore.QMetaObject.invokeMethod(
        model, "startup", QtCore.Qt.ConnectionType.DirectConnection
    )


def start_pending_install() -> bool:
    """Start the verified installer; called by main() after Gremlin shut down.
    The installer waits for nothing: Gremlin is already gone, and setup closes
    any copy still holding its files."""
    # TEMP (TMP-6): removed at J3 (the switch); Python call into the Rust update model
    module = rust_ui.loaded()
    return module is not None and bool(module.update_start_pending_install())
