# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Update window's model (01 S115-S118, S183): the Rust UpdateModel made
the way the app makes it, over a stand-in for Python's side (test/rust_update.py).
The decisions have their own tests in native/crates/core (updater.rs) and
native/crates/ui (update.rs)."""

from __future__ import annotations

import sys

sys.path.append(".")

import hashlib
import pathlib

import pytest
import rust_update  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import updater
from gremlin.ui import update_model

_SETUP = b"the installer"


@pytest.fixture
def backend(tmp_path: pathlib.Path) -> rust_update.FakeBackend:
    fake = rust_update.FakeBackend(tmp_path)
    fake.payload = _SETUP
    return fake


def _ready(backend: rust_update.FakeBackend) -> rust_update.Update:
    """A model with a verified download waiting."""
    update = rust_update.Update(backend)
    update.tell(rust_update.release_doc(
        "9.9.9", "## What's new in 9.9.9\n\n- x\n", setup=True,
        size=len(_SETUP), sha=hashlib.sha256(_SETUP).hexdigest(),
    ))
    update.check()
    assert update.state == "available"
    update.run("updater.download()")
    update.wait(lambda: update.state == "ready")
    return update


def test_nothing_installs_without_a_verified_download(
    backend: rust_update.FakeBackend,
) -> None:
    update = rust_update.Update(backend)
    update.run("updater.setInstallOnExit(true)")
    assert update_model.start_pending_install() is False
    assert backend.started == []


def test_cancelled_quit_clears_the_install(backend: rust_update.FakeBackend) -> None:
    update = _ready(backend)
    assert update.installs == 1
    setup = pathlib.Path(backend.folder) / updater.setup_name("9.9.9")
    assert setup.read_bytes() == _SETUP
    update.run("updater.setInstallOnExit(true)")
    update.run("updater.setInstallOnExit(false)")
    assert update_model.start_pending_install() is False
    update.run("updater.setInstallOnExit(true)")
    assert update_model.start_pending_install() is True
    program, args, cwd = backend.started[0]
    assert program == str(setup) and cwd == str(setup.parent)
    assert "/LAUNCH=1" in args
    # Each update leaves its setup log beside the installer.
    assert f"/LOG={setup.with_suffix('.log')}" in args
    # The marks are written and saved before the installer starts.
    assert backend.pending_marks == ("9.9.9", str(setup))
    assert backend.saves >= 1
    # Ask again after a cancelled quit.
    update.run("updater.install()")
    update.wait(lambda: update.installs == 2)


def test_an_installer_that_does_not_start_clears_the_marks(
    backend: rust_update.FakeBackend,
) -> None:
    backend.can_start = False
    update = _ready(backend)
    update.run("updater.setInstallOnExit(true)")
    assert update_model.start_pending_install() is False
    assert backend.pending_marks == ("", "")


def test_a_bad_download_is_deleted_and_never_installed(
    backend: rust_update.FakeBackend,
) -> None:
    backend.payload = b"not the installer"
    update = rust_update.Update(backend)
    update.tell(rust_update.release_doc(
        "9.9.9", "", setup=True, size=len(_SETUP),
        sha=hashlib.sha256(_SETUP).hexdigest(),
    ))
    update.check()
    update.run("updater.download()")
    update.wait(lambda: update.state == "error")
    assert "does not match the checksum" in str(update.prop("errorText"))
    assert list(pathlib.Path(backend.folder).glob("*")) == []
    update.run("updater.setInstallOnExit(true)")
    assert update_model.start_pending_install() is False


def test_cancel_goes_back_to_available(backend: rust_update.FakeBackend) -> None:
    update = rust_update.Update(backend)
    update.tell(rust_update.release_doc("9.9.9", "", setup=True))
    update.check()
    backend.hold = True
    update.run("updater.download()")
    assert update.state == "downloading"
    update.run("updater.cancel()")
    update.wait(lambda: update.state == "available")
    assert list(pathlib.Path(backend.folder).glob("*")) == []


def test_an_update_cleans_up_once_without_a_notice(
    backend: rust_update.FakeBackend,
) -> None:
    folder = pathlib.Path(backend.folder)
    (folder / "old-Setup.exe").write_bytes(b"x")
    (folder / "old-Setup.log").write_text("log")
    backend.last_run = "0.0.1"
    update = rust_update.Update(backend)
    update.run("updater.startup()")
    update.run("updater.startup()")
    assert update.offers == 0
    assert not (folder / "old-Setup.exe").exists()
    assert (folder / "old-Setup.log").exists()
    assert backend.last_run == "1.0.0"


def test_first_run_is_not_an_update(backend: rust_update.FakeBackend) -> None:
    (pathlib.Path(backend.folder) / "keep-Setup.exe").write_bytes(b"x")
    update = rust_update.Update(backend)
    update.run("updater.startup()")
    assert update.offers == 0
    assert (pathlib.Path(backend.folder) / "keep-Setup.exe").exists()
    assert backend.last_run == "1.0.0"


def test_startup_checks_only_when_wanted(backend: rust_update.FakeBackend) -> None:
    update = rust_update.Update(backend)
    update.tell(rust_update.release_doc("1.0.0"))
    update.run("updater.startup()")
    rust_update.settle(100)
    assert backend.fetched == []
    backend.at_start = True
    update.run("updater.startup()")
    update.wait(lambda: update.state == "upToDate")
    assert update.prop("currentVersion") == "1.0.0"


def test_a_failed_update_is_told_once_with_try_again(
    backend: rust_update.FakeBackend,
) -> None:
    setup = pathlib.Path(backend.folder) / updater.setup_name("1.0.5")
    backend.pending_marks = ("1.0.5", str(setup))
    update = rust_update.Update(backend)
    update.run("updater.startup()")
    assert update.state == "failed" and update.offers == 1
    assert update.prop("failedVersion") == "1.0.5"
    assert update.prop("failedLog") == str(setup.with_suffix(".log"))
    assert backend.pending_marks == ("", "")
    # Try Again: check, find that version, download it (verified) and install.
    update.tell(rust_update.release_doc(
        "1.0.5", "", setup=True, size=len(_SETUP),
        sha=hashlib.sha256(_SETUP).hexdigest(),
    ))
    backend.payload = _SETUP
    update.run("updater.retryUpdate()")
    update.wait(lambda: update.state == "ready")
    assert update.installs == 1
    assert update.offers == 1, "Try Again installs without asking again"
    # Nothing is told again on the next start.
    update2 = rust_update.Update(backend)
    update2.run("updater.startup()")
    assert update2.offers == 0


def test_isolation_a_leaves_install_on_exit_set(
    backend: rust_update.FakeBackend,
) -> None:
    """First of a pair: turns install on exit on and leaves it (RACE-F01)."""
    update = _ready(backend)
    update.run("updater.setInstallOnExit(true)")


def test_isolation_b_finds_no_install_pending() -> None:
    """Second of the pair: the Rust update state is process-wide, so a test
    ending with install on exit set must not leave an installer for the next
    test that calls main() (test/conftest.py resets it after each test)."""
    assert update_model.start_pending_install() is False
