# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""A refused Search edit or undo is logged as the Python SearchModel did:
one warning on the "system" logger, text "Search: <why>", with the traceback."""

from __future__ import annotations

import logging

import pytest

from gremlin import binding_edit
from gremlin.ui import rust_install


def _backend() -> rust_install._SearchBackend:
    return rust_install._SearchBackend(index=object())


def _check(caplog: pytest.LogCaptureFixture, text: str, err: Exception) -> None:
    records = [r for r in caplog.records if r.name == "system"]
    assert [(r.levelno, r.getMessage()) for r in records] == [
        (logging.WARNING, f"Search: {text}")
    ]
    assert records[0].exc_info is not None
    assert records[0].exc_info[1] is err


def test_refused_edit_warns_with_the_reason_and_traceback(
    caplog: pytest.LogCaptureFixture,
) -> None:
    err = binding_edit.EditError("The profile is running.")

    def edit() -> object:
        raise err

    with caplog.at_level(logging.DEBUG, logger="system"):
        assert _backend()._edited(edit) == "The profile is running."
    _check(caplog, "The profile is running.", err)


def test_refused_edit_without_reason_warns_with_the_generic_text(
    caplog: pytest.LogCaptureFixture,
) -> None:
    err = KeyError("gone")

    def edit() -> object:
        raise err

    with caplog.at_level(logging.DEBUG, logger="system"):
        assert _backend()._edited(edit) == ""
    _check(caplog, "The binding could not be changed. The log has the details.", err)


def test_refused_undo_warns_like_an_edit(
    caplog: pytest.LogCaptureFixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    err = binding_edit.EditError("Stop the profile first.")

    def undo(_record: object) -> None:
        raise err

    monkeypatch.setattr(binding_edit, "undo", undo)
    backend = _backend()
    monkeypatch.setattr(backend, "_undo_live", lambda: True)
    backend._undo = [object()]
    with caplog.at_level(logging.DEBUG, logger="system"):
        assert backend.undo() == ("refused", "Stop the profile first.")
    _check(caplog, "Stop the profile first.", err)
