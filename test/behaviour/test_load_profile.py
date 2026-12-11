# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Load Profile: a press switches the Run to another profile file (05 Load
Profile; the hand-off runs on the main thread in a 0 s timer, which runs at
once in test mode, 13 S35). The other profile's file is copied into the
test's own temporary folder and the action points at it."""

from __future__ import annotations

import shutil

from .harness import PROFILES, Gremlin


def _action_id() -> str:
    import uuid

    return str(uuid.uuid5(uuid.NAMESPACE_DNS, "amore.a.load"))


def _other(gremlin: Gremlin) -> str:
    target = gremlin.folder / "amore_load_profile_b.xml"
    shutil.copyfile(PROFILES / "amore_load_profile_b.xml", target)
    return str(target)


def _wait_for_profile(gremlin: Gremlin, name: str) -> None:
    for _ in range(100):
        state = gremlin.state()
        if str(state["profile"]).endswith(name) and state["run"] == "running":
            return
        gremlin.step(10)
    raise AssertionError(gremlin.state())


def test_the_profile_before_the_switch_maps_its_own_buttons(gremlin: Gremlin) -> None:
    gremlin.load("amore_load_profile.xml",
                 {_action_id(): {"load-profile": _other(gremlin)}})
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.release(1)
    assert gremlin.buttons() == []


def test_a_press_loads_the_other_profile_and_it_runs(gremlin: Gremlin) -> None:
    gremlin.load("amore_load_profile.xml",
                 {_action_id(): {"load-profile": _other(gremlin)}})
    gremlin.press(2)
    _wait_for_profile(gremlin, "amore_load_profile_b.xml")
    gremlin.release(2)
    gremlin.program.call("test.reset")

    # The other profile maps button 1 to vJoy 7 (the first one to vJoy 1).
    gremlin.press(1)
    assert gremlin.buttons() == [7]
    gremlin.release(1)
    gremlin.press(2)
    assert gremlin.buttons() == [8]
    gremlin.release(2)
    assert gremlin.buttons() == []


def test_a_missing_file_leaves_the_profile_running(gremlin: Gremlin) -> None:
    missing = str(gremlin.folder / "no_such_profile.xml")
    gremlin.load("amore_load_profile.xml", {_action_id(): {"load-profile": missing}})
    gremlin.press(2)
    gremlin.release(2)
    gremlin.step(100)
    state = gremlin.state()
    assert str(state["profile"]).endswith("amore_load_profile.xml"), state
    assert state["run"] == "running", state
    gremlin.press(1)
    assert gremlin.buttons() == [1]
    gremlin.release(1)
