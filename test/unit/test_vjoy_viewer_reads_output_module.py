# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The vJoy Viewer cards show what the vJoy output module sent: claimed
outputs only, and nothing while Gremlin is not running."""

from __future__ import annotations

from types import SimpleNamespace
from unittest import mock

import pytest
import rust_viewer  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import device_initialization
from gremlin.modules import output
from gremlin.ui import rust_install


class _Backend(rust_install._ViewerBackend):
    """The real backend with the vJoy device the card watches given."""

    @staticmethod
    def hardware_key(guid: str) -> str | None:
        return None

    @staticmethod
    def watched_vjoy(guid: str) -> list[tuple[str, int]]:
        return [("vjoy3", 3)]


@pytest.fixture
def card() -> rust_viewer.PairLiveThrottle:
    live = rust_viewer.PairLiveThrottle(_Backend())
    live.guid = "{11111111-2222-3333-4444-555555555555}"
    yield live
    live.delete()


def test_values_come_from_the_output_module(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    state = {("axis", 1): 0.5, ("button", 7): 1.0}
    bumps: list[str] = []
    card.axisStampChanged.connect(lambda: bumps.append("axis"))
    card.buttonStampChanged.connect(lambda: bumps.append("button"))
    with (
        mock.patch.object(rust_install, "_gremlin_running", return_value=True),
        mock.patch.object(output, "vjoy_state", return_value=state) as read,
    ):
        card._poll_vjoy()
    # The card's own 50 ms poll may run too while the event loop turns: the same read.
    read.assert_called_with(3)
    assert card.vjoyAxisValue("vjoy3", 1) == 0.5
    assert card.vjoyButtonValue("vjoy3", 7) == 1.0
    assert bumps == ["axis", "button"]


def test_nothing_shown_while_gremlin_is_off(
    card: rust_viewer.PairLiveThrottle,
) -> None:
    with (
        mock.patch.object(rust_install, "_gremlin_running", return_value=True),
        mock.patch.object(output, "vjoy_state", return_value={("button", 7): 1.0}),
    ):
        card._poll_vjoy()
    assert card.vjoyButtonValue("vjoy3", 7) == 1.0
    with (
        mock.patch.object(rust_install, "_gremlin_running", return_value=False),
        mock.patch.object(output, "vjoy_state") as read,
    ):
        card._poll_vjoy()
    read.assert_not_called()
    assert card.vjoyButtonValue("vjoy3", 7) == 0.0


def test_a_device_without_a_guid_is_skipped() -> None:
    """Like one without a vJoy number: no card fails on a partial device
    (CI 38277644763 had stand-ins with only a vJoy number)."""
    guid = "{11111111-2222-3333-4444-555555555555}"
    devices = [
        SimpleNamespace(vjoy_id=1),
        SimpleNamespace(vjoy_id=2, device_guid=guid),
        SimpleNamespace(device_guid=guid),
    ]
    with mock.patch.object(device_initialization, "vjoy_devices", return_value=devices):
        assert list(rust_install._vjoy_ids_by_guid().values()) == [2]
