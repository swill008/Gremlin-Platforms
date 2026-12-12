# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Rust UpdateModel (`updater` in QML, native/crates/ui) with a
stand-in for Python's side (gremlin.ui.update_model.UpdateBackend): its settings
are plain attributes, `fetch` answers from a table and `download` writes bytes
it is given, so nothing goes out and no installer starts. The model is driven
through QML expressions, as the pages do; the worker threads' answers arrive
through the event loop (`wait`)."""

from __future__ import annotations

import json
import pathlib
import time
from collections.abc import Callable

import shiboken6
from PySide6 import QtCore, QtGui, QtQml

from gremlin import rust_ui, updater

_app: QtCore.QCoreApplication | None = None
_QML = b"""
import QtQml
QtObject {
    property int offers: 0
    property int installs: 0
    property var states: []
    property Connections c: Connections {
        target: updater
        function onOfferUpdate() { offers++ }
        function onInstallRequested() { installs++ }
        function onChanged() { states = states.concat([updater.state]) }
    }
}
"""


def app() -> QtCore.QCoreApplication:
    global _app
    _app = QtCore.QCoreApplication.instance() or QtGui.QGuiApplication(["rust_update"])
    return _app


def settle(ms: int = 50) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app().processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 10)


class FakeBackend:
    """What UpdateBackend gives the model, from attributes."""

    def __init__(
        self,
        folder: pathlib.Path,
        running: str = "1.0.0",
        kind: str = "installed",
    ) -> None:
        self.running = running
        self.kind = kind
        self.folder = folder
        self.is_offline = False
        self.at_start = False
        self.feed = ""
        self.skipped = ""
        self.last_run = ""
        self.pending_marks = ("", "")
        self.saves = 0
        # url -> bytes | Exception | callable(timeout_ms) -> bytes
        self.answers: dict[str, object] = {}
        self.fetched: list[tuple[str, int]] = []
        # What download() writes and how it ends.
        self.payload = b""
        self.outcome = ("finished", "")
        # download() waits for a cancel instead of finishing.
        self.hold = False
        self.downloads: list[tuple[str, str, int]] = []
        self.can_start = True
        self.started: list[tuple[str, list[str], str]] = []
        self.opened: list[str] = []

    def answer(self, url: str, doc: object) -> None:
        self.answers[url] = json.dumps(doc).encode("utf-8")

    # --- UpdateBackend ---------------------------------------------------------

    def running_version(self) -> str:
        return self.running

    def install_kind(self) -> str:
        return self.kind

    def updates_dir(self) -> str:
        return str(self.folder)

    def offline(self) -> bool:
        return self.is_offline

    def check_for_updates(self) -> bool:
        return self.at_start

    def feed_url(self) -> str:
        return self.feed

    def skipped_version(self) -> str:
        return self.skipped

    def set_skipped_version(self, version: str) -> None:
        self.skipped = version

    def last_run_version(self) -> str:
        return self.last_run

    def set_last_run_version(self, version: str) -> None:
        self.last_run = version

    def pending(self) -> tuple[str, str]:
        return self.pending_marks

    def set_pending(self, version: str, setup: str) -> None:
        self.pending_marks = (version, setup)

    def save_now(self) -> None:
        self.saves += 1

    def fetch(self, url: str, timeout_ms: int) -> bytes:
        self.fetched.append((url, timeout_ms))
        reply = self.answers.get(url)
        if reply is None:
            raise OSError("no reply")
        if isinstance(reply, Exception):
            raise reply
        if callable(reply):
            return bytes(reply(timeout_ms))
        assert isinstance(reply, bytes)
        return reply

    def download(
        self,
        url: str,
        part: str,
        stall_ms: int,
        progress: Callable[[int], None],
        cancelled: Callable[[], bool],
    ) -> tuple[str, str]:
        self.downloads.append((url, part, stall_ms))
        pathlib.Path(part).write_bytes(self.payload)
        progress(len(self.payload))
        end = time.monotonic() + 5
        while self.hold and not cancelled() and time.monotonic() < end:
            time.sleep(0.01)
        if cancelled():
            return ("cancelled", "")
        return self.outcome

    def start_detached(self, program: str, args: list[str], cwd: str) -> bool:
        self.started.append((program, list(args), cwd))
        return self.can_start

    def open_url(self, url: str) -> None:
        self.opened.append(url)


_engine: QtQml.QQmlEngine | None = None
_owner: QtCore.QObject | None = None


class Update:
    """The Rust UpdateModel made the way the app makes it, over a FakeBackend."""

    def __init__(self, backend: FakeBackend) -> None:
        global _engine, _owner
        app()
        module = rust_ui.load()
        module.set_update_backend(backend)
        self.backend = backend
        _owner = QtCore.QObject()
        self.model = rust_ui.wrap(module.new_update_model(), _owner)
        # A fresh engine each time: the context property is the new model.
        _engine = QtQml.QQmlEngine()
        self.engine = _engine
        assert module.set_context_property(
            shiboken6.getCppPointer(_engine)[0],
            "updater",
            shiboken6.getCppPointer(self.model)[0],
        )
        self._component = QtQml.QQmlComponent(_engine)
        self._component.setData(_QML, QtCore.QUrl())
        self.root = self._component.create()
        assert self.root is not None, [e.toString() for e in self._component.errors()]

    def run(self, code: str) -> object:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(self.root), self.root, code
        ).evaluate()
        return value

    def prop(self, name: str) -> object:
        return self.model.property(name)

    @property
    def state(self) -> str:
        return str(self.prop("state"))

    @property
    def offers(self) -> int:
        return int(self.root.property("offers"))

    @property
    def installs(self) -> int:
        return int(self.root.property("installs"))

    def wait(self, done: Callable[[], bool], ms: int = 5000) -> None:
        """Runs the event loop until `done()` (a worker's answer arrives)."""
        end = time.monotonic() + ms / 1000
        while not done() and time.monotonic() < end:
            settle(10)
        assert done(), f"timed out; state {self.state!r}, {self.prop('errorText')!r}"

    def check(self, manual: bool = True) -> None:
        """Starts a check and waits until it has an answer."""
        self.run(f"updater.check({'true' if manual else 'false'})")
        self.wait(lambda: self.state != "checking")

    def tell(self, doc: object) -> None:
        """What the check's feed answers."""
        self.backend.answer(updater.feed_url(self.backend.feed), doc)

    def tell_list(self, docs: object) -> None:
        """What the releases list answers."""
        url = updater.notes_url(updater.feed_url(self.backend.feed))
        self.backend.answer(url, docs)


def release_doc(version: str, body: str | None = "", setup: bool = False,
                size: int = 10, sha: str = "a" * 64) -> dict[str, object]:
    """A GitHub release as the feed gives it."""
    doc: dict[str, object] = {
        "tag_name": f"Gremlin-Platforms-R2-{version}",
        "html_url": f"https://github.com/x/y/releases/tag/{version}",
        "assets": [],
        "body": body,
    }
    if setup:
        doc["assets"] = [{
            "name": updater.setup_name(version),
            "browser_download_url": "https://github.com/x/y/s.exe",
            "size": size,
            "digest": "sha256:" + sha,
        }]
    return doc


def real_backend(
    folder: pathlib.Path, version: str = "99.0.0", data: bytes = b"setup"
) -> object:
    """The program's own UpdateBackend (real settings) with the network and the
    installer replaced: `fetch` offers `version`, `download` goes nowhere,
    `start_detached` records. The verified installer is put in `folder`, so a
    download is not needed (the model reuses it)."""
    import hashlib

    from gremlin.ui import update_model

    doc = release_doc(
        version, "", setup=True, size=len(data), sha=hashlib.sha256(data).hexdigest()
    )

    class Backend(update_model.UpdateBackend):
        started: list[tuple[str, list[str], str]] = []
        data_bytes = data

        @staticmethod
        def offline() -> bool:
            return False  # the network below is a stand-in

        @staticmethod
        def install_kind() -> str:
            return "installed"  # not "source": this copy may update itself

        def check_for_updates(self) -> bool:
            return False  # startup() does not check

        def fetch(self, url: str, timeout_ms: int) -> bytes:
            return json.dumps(doc).encode("utf-8")

        def download(self, *args: object) -> tuple[str, str]:
            return ("network", "no network in tests")

        def start_detached(self, program: str, args: list[str], cwd: str) -> bool:
            self.started.append((program, list(args), cwd))
            return True

    (folder / updater.setup_name(version)).write_bytes(data)
    backend = Backend()
    backend.started = []
    return backend


def ready_with_real_settings(
    folder: pathlib.Path, version: str = "99.0.0"
) -> tuple[Update, object]:
    """A model with a verified download ready, over `real_backend`."""
    backend = real_backend(folder, version)
    update = Update(backend)  # type: ignore[arg-type]
    update.check()
    update.run("updater.download()")
    assert update.state == "ready"
    return update, backend
