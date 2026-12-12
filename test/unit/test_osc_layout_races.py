# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The OSC page's Rust model when the program's notices come in at awkward
moments: an OSC message while the page is writing (its own edit), the same
message from another thread, and a change of OSC's feedback file while the
pane commits a feedback edit. Python ran each handler at once, nested in the
page's step; the Rust model keeps the notice that arrives during its step and
runs it at the same point.

Spec: 09 S141, S146, S153-S156.
"""

from __future__ import annotations

import threading
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
import rust_models  # pyright: ignore[reportMissingImports]  (test/)
from rust_osc_layout import OscPage  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import osc_device_file, shared_state
from gremlin.osc import OscDevice, OscRuntime
from gremlin.profile import Profile
from gremlin.signal import signal
from gremlin.ui import osc_device_model
from test.unit._osc_page import close_osc_page


@pytest.fixture
def page(
    qapp: object, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[OscPage]:
    from gremlin.modules import store

    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setattr(store, "folder", lambda: folder)
    OscDevice().rows.reset()
    OscRuntime().reset_live()
    saved = shared_state.current_profile
    shared_state.current_profile = Profile()
    model = OscPage()
    yield model
    model.endFeedback()
    close_osc_page(model)
    OscDevice().rows.reset()
    OscRuntime().reset_live()
    shared_state.current_profile = saved


def _add(address: str, **settings: Any) -> str:  # noqa: ANN401
    row, error = osc_device_model.add_input({"address": address, **settings})
    assert row is not None and not error, error
    osc_device_model._emit_modified()
    return row.uid


def _row(model: OscPage, uid: str) -> dict:
    [found] = [r for r in model._rows if r.get("uid") == uid]
    return found  # type: ignore[no-any-return]


def test_an_osc_message_during_a_write_updates_the_row_and_keeps_the_edit(
    page: OscPage, monkeypatch: pytest.MonkeyPatch
) -> None:
    uid = _add("/deck/1")
    real = osc_device_model.update_settings

    def update_while_a_message_arrives(uid_: str, src: dict) -> str:
        # The runtime's liveChanged fires while the page's own write runs.
        OscRuntime().liveChanged.emit(uid_)
        return real(uid_, src)

    monkeypatch.setattr(
        osc_device_model, "update_settings", update_while_a_message_arrives
    )
    stamp = page.stamp
    assert (
        page.changeAddress(
            f"parent:button:{OscDevice().rows.by_uid(uid).input_id}", "/deck/9"
        )
        == ""
    )
    rust_models.settle(50)
    row = _row(page, uid)
    assert row["address"] == "/deck/9"
    assert page.stamp > stamp
    assert page.canUndo
    page.undo()
    assert _row(page, uid)["address"] == "/deck/1"


def test_an_osc_message_from_another_thread_arrives_after_the_step(
    page: OscPage,
) -> None:
    uid = _add("/deck/1")
    stamp = page.stamp
    sender = threading.Thread(target=OscRuntime().liveChanged.emit, args=(uid,))
    sender.start()
    sender.join(5)
    assert not sender.is_alive()
    rust_models.settle(200)
    assert page.stamp > stamp
    assert _row(page, uid)["uid"] == uid


def test_a_feedback_file_change_during_a_pane_commit_is_one_clean_step(
    page: OscPage, monkeypatch: pytest.MonkeyPatch
) -> None:
    uid = _add("/deck/1")
    key = page.addFeedback(f"parent:button:{OscDevice().rows.by_uid(uid).input_id}")
    assert key
    page.beginFeedback(key)
    assert page.setFeedbackField("address", "/changed") == ""
    real = osc_device_file.write_feedback

    def write_then_another_window_changes_the_file(rows: list, who: str = "") -> bool:
        done = real(rows, who)
        # Another window writes OSC's file at the same time: the page hears it
        # inside its own write, and again once the write is done.
        signal.oscFeedbackChanged.emit()
        return done

    monkeypatch.setattr(
        osc_device_file, "write_feedback", write_then_another_window_changes_the_file
    )
    assert page.commitFeedback() is True
    rust_models.settle(50)
    stored = [r for r in osc_device_file.read_feedback() if r["address"] == "/changed"]
    assert len(stored) == 1
    assert page.feedbackEditor["address"] == "/changed"
    assert page.feedbackMessage == ""
    assert page.canUndo
    page.undo()
    assert [r["address"] for r in osc_device_file.read_feedback()] != ["/changed"]
