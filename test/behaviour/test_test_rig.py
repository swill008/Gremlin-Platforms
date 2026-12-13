# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's rig calls (13 S47, D-RUST-J-WINDOW-TOOLS), through the control
API only, so they run against either program: test.plug adds a fake stick
as a hot plug does and it takes input; test.unplug takes it away again;
test.set_driver answers the state it set; bad values are refused. The Test
Stick stays plugged in (the session's other tests use it)."""

from __future__ import annotations

import pytest

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)

from .harness import Program

_NAME = "Rig Test Stick"


def test_a_plugged_stick_is_listed_and_takes_input(program: Program) -> None:
    plugged = program.call("test.plug", name=_NAME, axes=3, buttons=12, hats=1)
    try:
        assert plugged["listed"] is True, plugged
        device = plugged["device"]
        assert device == device.lower() and "{" not in device
        sent = program.call(
            "test.send_input", device=_NAME, kind="button", id=12, value=True
        )
        assert sent["handled"] is True, sent
        axis = program.call(
            "test.send_input", device=device, kind="axis", id=3, value=0.5
        )
        assert axis["handled"] is True, axis
        program.call("test.send_input", device=device, kind="axis", id=3, value=0.0)
    finally:
        program.call("test.send_input", device=_NAME, kind="button", id=12, value=False)
        gone = program.call("test.unplug", device=plugged["device"])
    assert gone == {"device": plugged["device"], "listed": False}
    with pytest.raises(ctl.CallError) as info:
        program.call("test.send_input", device=_NAME, kind="button", id=1, value=True)
    assert info.value.code == "not_found"
    with pytest.raises(ctl.CallError) as info:
        program.call("test.unplug", device=_NAME)
    assert info.value.code == "not_found"


def test_plug_refuses_counts_out_of_range(program: Program) -> None:
    for counts in ({"axes": 9, "buttons": 1, "hats": 0},
                   {"axes": 1, "buttons": 129, "hats": 0},
                   {"axes": 1, "buttons": 1, "hats": 5}):  # fmt: skip
        with pytest.raises(ctl.CallError) as info:
            program.call("test.plug", name="Too Big", **counts)
        assert info.value.code == "bad_args", counts


def test_set_driver_answers_the_state_and_refuses_others(program: Program) -> None:
    answer = program.call("test.set_driver", driver="vigem", state="installed")
    assert answer == {"driver": "vigem", "state": "installed"}
    for bad in ({"driver": "dill", "state": "old"},
                {"driver": "vjoy", "state": "broken"}):  # fmt: skip
        with pytest.raises(ctl.CallError) as info:
            program.call("test.set_driver", **bad)
        assert info.value.code == "bad_args", bad
