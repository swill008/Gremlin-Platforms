# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""An action read from a saved profile works as its binding's input type, as
one made in the editor does (05 S164): a Condition on an axis or a hat takes
the axis or hat path, not the button one, after a load."""

from __future__ import annotations

import logging
import pathlib
import uuid
from collections.abc import Iterator

import pytest

from gremlin import shared_state
from gremlin.profile import Profile
from gremlin.types import InputType

pytestmark = pytest.mark.validate_off

_PROFILES = pathlib.Path(__file__).resolve().parents[1] / "behaviour" / "profiles"


def _uid(n: int) -> uuid.UUID:
    return uuid.UUID(f"00000000-0000-0000-0000-0000000c{n:04x}")


@pytest.fixture
def profile() -> Iterator[Profile]:
    old = shared_state.current_profile
    made = Profile(bind=False)
    shared_state.current_profile = made
    yield made
    shared_state.current_profile = old


def _load(profile: Profile, path: pathlib.Path) -> Profile:
    profile.from_xml(path)
    return profile


def test_condition_on_an_axis_and_a_hat_takes_their_type(profile: Profile) -> None:
    _load(profile, _PROFILES / "condition_axis_hat.xml")
    library = profile.library

    # Axis 1: root, Condition and both Map to vJoy are axis actions.
    for n in (1, 2, 3, 4):
        assert library.get_action(_uid(n)).behavior_type == InputType.JoystickAxis
    # Hat 1: root, Condition and its Map to vJoy are hat actions.
    for n in (5, 6, 7):
        assert library.get_action(_uid(n)).behavior_type == InputType.JoystickHat


def test_hat_buttons_holds_button_actions(profile: Profile) -> None:
    """Hat Buttons (like Axis Delta) holds button actions, as the editor makes
    them."""
    _load(profile, _PROFILES / "hat_to_buttons.xml")
    hat_buttons = [
        a for a in profile.library._actions.values() if a.tag == "hat-buttons"
    ]
    assert hat_buttons
    for action in hat_buttons:
        assert action.behavior_type == InputType.JoystickHat
        children = action.get_actions()[0]
        assert children
        assert all(c.behavior_type == InputType.JoystickButton for c in children)


def test_axis_delta_holds_button_actions(profile: Profile) -> None:
    _load(profile, _PROFILES / "axis_delta.xml")
    deltas = [a for a in profile.library._actions.values() if a.tag == "axis-delta"]
    assert deltas
    for action in deltas:
        assert action.behavior_type == InputType.JoystickAxis
        for child in action.get_actions()[0]:
            assert child.behavior_type == InputType.JoystickButton


def test_an_action_shared_by_two_input_types_keeps_the_first(
    profile: Profile, tmp_path: pathlib.Path, caplog: pytest.LogCaptureFixture
) -> None:
    """Only a hand-edited file shares one action between an axis and a hat
    (the editor's Reference offers only actions of the same type): it keeps
    the first binding's type and says so once."""
    text = (_PROFILES / "condition_axis_hat.xml").read_text(encoding="utf-8")
    # The hat's root now holds the axis Condition too.
    text = text.replace(
        f"<action-id>{_uid(6)}</action-id>",
        f"<action-id>{_uid(6)}</action-id>\n"
        f"                <action-id>{_uid(2)}</action-id>",
    )
    path = tmp_path / "shared.xml"
    path.write_text(text, encoding="utf-8")
    with caplog.at_level(logging.WARNING, logger="system"):
        _load(profile, path)
    assert profile.library.get_action(_uid(2)).behavior_type == InputType.JoystickAxis
    assert profile.library.get_action(_uid(3)).behavior_type == InputType.JoystickAxis
    clashes = [r for r in caplog.records if "inputs of different types" in r.message]
    assert len(clashes) == 1


def test_load_does_not_change_the_saved_file(
    profile: Profile, tmp_path: pathlib.Path
) -> None:
    """Taking the type is quiet: nothing the action saves changes."""
    source = _PROFILES / "condition_axis_hat.xml"
    _load(profile, source)
    out = tmp_path / "again.xml"
    profile.to_xml(out)
    again = Profile(bind=False)
    shared_state.current_profile = again
    again.from_xml(out)
    out2 = tmp_path / "again2.xml"
    again.to_xml(out2)
    assert out.read_bytes() == out2.read_bytes()
