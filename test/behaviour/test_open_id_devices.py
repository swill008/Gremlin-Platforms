# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""How `window.open` finds a device by its id (13 S124, S143), on a home that holds a
second device card beside the harness's Test Stick, with the Test Stick's card stacked
under it. The test fails on the open_ids.js of e25368f3e (the lookup before f25cb7d02):
the stacked card answered not_ready because `pileLeaders` missed it.

The shared-name case (a shown name two devices share is refused, not the first match
taken) has no test here: the harness's devices cannot be given one shown name (a card's
name is its module folder's name, folders are unique, and a user's alias is not applied
to a card of the test devices); see BEH-FIX-3-GAP in the pf8-beh fragment.

A file of its own: test_future_calls.py is at the 1,500-line limit."""

from __future__ import annotations

import json
import pathlib
from collections.abc import Iterator
from typing import Any

import pytest

from .harness import STICK, STICK_ID, USER_SEED, AnotherCopyOpen, Program

MODULES = "Gremlin Platforms/modules"
SECOND_ID = "7E57000100027E577E57000000000002"


def _setting(kind: str, value: str) -> dict[str, Any]:
    return {"data_type": kind, "expose": False, "properties": {}, "value": value}


def _home_with_second_card(home: pathlib.Path, stacks: str) -> None:
    """Writes the second card's module folder (a copy of the Test Stick's, bound to
    another device) into `home` before the start, and the card stacks setting."""
    source = USER_SEED / MODULES / STICK
    folder = home / MODULES / "Second Stick"
    folder.mkdir(parents=True)
    module = json.loads((source / "module.json").read_text(encoding="utf-8"))
    module["device"] = "Second Stick"
    module["boundGuidLocal"] = SECOND_ID
    (folder / "module.json").write_text(json.dumps(module, indent=2), encoding="utf-8")
    (folder / "device.json").write_text(
        json.dumps({"format": 1, "id": SECOND_ID, "name": "Second Stick"}),
        encoding="utf-8",
    )
    config = {"display": {"status": {"card-stacks": _setting("string", stacks)}}}
    (home / "Gremlin Platforms" / "configuration.json").write_text(
        json.dumps(config, indent=1), encoding="utf-8"
    )


@pytest.fixture(scope="module")
def stacked(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Program]:
    """The Test Stick's card stacked under the second card ("Second Stick"); a stack
    lists the cards by slug."""
    home = tmp_path_factory.mktemp("open-ids-stacked")
    _home_with_second_card(home, "second_stick+test_stick")
    program = Program(home)
    try:
        try:
            program.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        yield program
    finally:
        program.stop()


def test_a_device_card_stacked_under_another_is_opened_by_its_id(
    stacked: Program,
) -> None:
    # The stacked card is no pile leader, so the old lookup over the leaders
    # did not see it and answered not_ready "isn't showing".
    try:
        answer = stacked.call(
            "window.open", id="page.deviceBindings", args={"device": STICK_ID}
        )
        assert answer == {"opened": "page.deviceBindings", "kind": "page"}
    finally:
        stacked.call("window.close_all")
