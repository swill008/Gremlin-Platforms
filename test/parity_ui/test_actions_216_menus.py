# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""To-do 216 (13 S119-S123, 12 S119-S123 click and action do the same): the
Screen Saver Mode clear-wait actions drop wait text that was typed but never
entered, exactly as the clear button's click does (it moves focus out of the
box first)."""

from __future__ import annotations

import pathlib
from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import ssm_helpers as ss
from .harness import Ui


@pytest.fixture
def program(tmp_path: pathlib.Path) -> Iterator[Program]:
    started = Program(tmp_path / "home")
    try:
        try:
            started.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield started
    finally:
        started.stop()


@pytest.fixture
def ui(program: Program) -> Iterator[Ui]:
    yield Ui(program)


@pytest.mark.parametrize(
    ("action", "box", "wait_key"),
    [
        ("screenSaver.saver.clearWait", "ssmSaverWaitBox", "saver_wait_s"),
        ("screenSaver.off.clearWait", "ssmOffWaitBox", "off_wait_s"),
    ],
)
def test_clear_wait_action_drops_text_typed_but_not_entered(
    ui: Ui, action: str, box: str, wait_key: str
) -> None:
    ss.open_window(ui)
    ss.type_into(ui, box, "20")
    ss.settle(ui, lambda s: s[wait_key] > 0, "the typed wait")
    ss.type_into(ui, box, "30", enter=False)  # typed, no Enter: the box holds "30"
    assert ss.text_of(ss.rows(ui), box) == "30"
    answer = ui.call("action.run", window=ss.TITLE, action=action)
    assert answer, answer
    ss.settle(ui, lambda s: s[wait_key] == 0, "the cleared wait")
    # The same as the click: the box is empty, not left showing the typed text.
    assert ss.text_of(ss.rows(ui), box) == ""
