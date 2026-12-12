# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's control calls end to end (gremlin/test_api.py, spec 13): the
real program, built off-screen in its own process with a temporary
USERPROFILE (the journey harness), goes into test mode as --test-api does
(test_api.enable()), opens the control API as main() does, and a client
on the pipe (gremlin_ctl.client) then

- sees the test.* calls in help;
- runs a profile that maps the stick's axis 1 to vJoy 1 axis 1;
- moves the axis with test.send_input (through the joystick driver's
  callback, the input thread, the action and the output module) and reads
  vJoy 1's axis back with test.read_outputs, from the fake vJoy driver;
- puts the fake devices at rest with test.reset;
- steps the program's clock with test.step_clock: a thread in
  clock.sleep(0.5) wakes on the step that reaches its time, not before;
  a Tempo on button 1 (long press over 0.6 s: vJoy button 6) holds vJoy
  button 6 only once the clock is stepped past 0.6 s, however long the
  button is held in real time (its timer waits on the clock, S35).

The harness's own vJoy stand-in (FakeVJoy above the output module) is taken
out, so the real output module and vjoy/ write to test mode's fake driver.
"""

from __future__ import annotations

import pathlib
import sys
import threading
from typing import Any

import pytest

_JOURNEYS = pathlib.Path(__file__).resolve().parents[1] / "journeys"
sys.path.insert(0, str(_JOURNEYS))
from _harness import Journey, run_journey, step  # noqa: E402

_SWITCH = ("global", "control", "allow-other-programs")


def _in_worker(j: Journey, fn: Any, what: str, timeout: float = 60.0) -> Any:  # noqa: ANN401
    """fn on a worker thread (another program's view) while the program's
    main thread runs its events."""
    box: dict[str, Any] = {}

    def work() -> None:
        try:
            box["value"] = fn()
        except BaseException as e:  # noqa: BLE001
            box["error"] = f"{type(e).__name__}: {e}"

    thread = threading.Thread(target=work, name="e2e-client", daemon=True)
    thread.start()
    j.wait_until(lambda: not thread.is_alive(), what, timeout=timeout)
    if "error" in box:
        return {"error": box["error"]}
    return box.get("value")


def _map_axis(j: Journey) -> None:
    """Map to vJoy on the stick's axis 1: vJoy 1 axis 1."""
    from gremlin import plugin_manager
    from gremlin.types import InputType

    uid = j.stick("pJoy Pro").device_guid.uuid
    action = plugin_manager.PluginManager().create_instance(
        "Map to vJoy", InputType.JoystickAxis
    )
    action.vjoy_device_id = 1
    action.vjoy_input_id = 1
    action.vjoy_input_type = InputType.JoystickAxis
    item = j.profile.get_input_item(uid, InputType.JoystickAxis, 1, "Default", True)
    item.add_item_binding().root_action.insert_action(action, "children")


_TEMPO_S = 0.6


def _tempo(j: Journey) -> None:
    """A Tempo on the stick's button 1: short vJoy button 5, long 6."""
    catalog = j.open_device_bindings("pjoy_pro")
    j.open_input(catalog, "button", 1)
    root = j.pane_actions(catalog)[0]
    root.appendAction("Tempo", "children")
    tempo = root.getActions("children")[0]
    tempo.threshold = _TEMPO_S
    for container, target in (("short", 5), ("long", 6)):
        tempo.appendAction("Map to vJoy", container)
        editor = tempo.getActions(container)[0]
        editor.vjoyDeviceId = 1
        editor.vjoyInputId = target
    catalog.commitPane()
    catalog.endPane()


def story(j: Journey) -> None:
    from gremlin import clock, control_api, settings_layout, test_api
    from gremlin.modules import output
    from gremlin_ctl import client as ctl
    from vjoy.vjoy import VJoyProxy

    out = j.out
    test_api.enable()
    out["enabled"] = test_api.enabled()
    output._vjoy_proxy = lambda: VJoyProxy  # noqa: SLF001  (the real output path)
    _map_axis(j)
    _tempo(j)
    j.save_and_reopen("test-api")

    control_api._under_test = lambda: False  # noqa: SLF001
    from gremlin.ui import backend, rust_install

    control_api.attach_ui(
        lambda api: backend.Backend.instance.register_api_calls(api),
        lambda api: rust_install.register_window_api_calls(
            api, backend=backend.Backend.instance
        ),
        lambda: backend.Backend.instance,
    )
    control_api.start()
    settings_layout.change_setting(_SWITCH, True)
    endpoint = control_api.endpoint_path()

    woke = threading.Event()

    def sleeper() -> None:
        clock.sleep(0.5)
        woke.set()

    def client_calls() -> dict:
        found: dict[str, Any] = {}
        with ctl.connect(endpoint=endpoint) as client:
            found["help"] = sorted(
                c["name"] for c in client.call("help") if c["name"].startswith("test.")
            )
            found["run.start"] = client.call("run.start")
            found["before"] = client.read_outputs()
            found["send"] = client.send_input("pJoy Pro", "axis", 1, 0.5)
            found["after"] = client.read_outputs()
            found["send-full"] = client.send_input("pJoy Pro", "axis", 1, -1.0)
            found["after-full"] = client.read_outputs()
            found["changes"] = client.read_outputs()["vjoy"]["1"]["changes"]
            try:
                client.send_input("No Such Stick", "axis", 1, 0.5)
            except ctl.CallError as e:
                found["no-device"] = e.code
            try:
                client.send_input("pJoy Pro", "hat", 1, [3, 0])
            except ctl.CallError as e:
                found["bad-hat"] = e.code
            thread = threading.Thread(target=sleeper, daemon=True)
            thread.start()
            j.wait_until(lambda: test_api._clock.sleeping() > 0, "the sleeper")  # noqa: SLF001
            found["step-400"] = client.step_clock(400)
            found["woke-at-400"] = woke.is_set()
            found["step-100"] = client.step_clock(100)
            thread.join(5)
            found["woke-at-500"] = woke.is_set()
            # The Tempo's timer waits on the clock, not on real time.
            client.send_input("pJoy Pro", "button", 1, True)
            found["tempo-pressed"] = client.read_outputs()["vjoy"]["1"]["buttons"]
            found["tempo-step-500"] = client.step_clock(500)
            found["tempo-at-500"] = client.read_outputs()["vjoy"]["1"]["buttons"]
            found["tempo-step-200"] = client.step_clock(200)
            found["tempo-at-700"] = client.read_outputs()["vjoy"]["1"]["buttons"]
            client.send_input("pJoy Pro", "button", 1, False)
            found["tempo-released"] = client.read_outputs()["vjoy"]["1"]["buttons"]
            found["reset"] = client.reset_test()
            found["after-reset"] = client.read_outputs()
            found["run.stop"] = client.call("run.stop")
        return found

    out["client"] = _in_worker(j, client_calls, "the client's test calls")
    control_api.stop()


def main() -> None:
    def before(j: Journey) -> None:
        j.input_module("pJoy Pro")
        j.vjoy_module()

    Journey(before).run(story)


@pytest.fixture(scope="module")
def run(tmp_path_factory: pytest.TempPathFactory) -> dict:
    return run_journey(__file__, tmp_path_factory.mktemp("test-api-e2e"))


def _client(run: dict) -> dict:
    found = step(run, "client")
    assert "error" not in found, found
    return found


def test_test_mode_lists_the_test_calls(run: dict) -> None:
    assert step(run, "enabled") is True
    assert _client(run)["help"] == [
        # 13 S45-S49, D-RUST-J-WINDOW-TOOLS
        "test.answer_dialog",
        "test.clipboard",
        "test.fire_timers",
        "test.plug",
        "test.read_outputs",
        "test.read_tray",
        "test.reset",
        "test.send_input",
        "test.set_driver",
        "test.step_clock",
        "test.unplug",
    ]


def test_an_axis_sent_as_hardware_input_reaches_vjoy(run: dict) -> None:
    found = _client(run)
    assert found["run.start"] == {"run": "running"}, found
    assert found["send"]["handled"] is True, found
    assert found["send"]["raw"] == 16384
    assert found["after"]["vjoy"]["1"]["owned"] is True, found
    assert found["after"]["vjoy"]["1"]["axes"]["1"] == pytest.approx(0.5, abs=0.001)
    full = found["after-full"]["vjoy"]["1"]["axes"]["1"]
    assert full == pytest.approx(-1.0, abs=0.001)
    # The history lists each write in order (S34): axis 1 at 0.5, then -1.
    axis_values = [c["value"] for c in found["changes"] if c["kind"] == "axis"]
    assert 0.5 in [round(v, 3) for v in axis_values], found
    assert axis_values.index(0.5) < len(axis_values) - 1, found
    assert axis_values[-1] == pytest.approx(-1.0, abs=0.001), found


def test_outputs_have_every_kind(run: dict) -> None:
    after = _client(run)["after"]
    assert set(after) == {"vjoy", "xbox", "keyboard", "mouse"}
    assert set(after["vjoy"]["1"]) == {"owned", "axes", "buttons", "hats", "changes"}


def test_unknown_devices_and_bad_values_are_refused(run: dict) -> None:
    found = _client(run)
    assert found["no-device"] == "not_found"
    assert found["bad-hat"] == "bad_args"


def test_step_clock_wakes_a_sleep_when_its_time_comes(run: dict) -> None:
    found = _client(run)
    assert found["woke-at-400"] is False, found
    # Other loops of the program sleep on the clock too: they wake as well.
    assert found["step-400"]["elapsed_ms"] == 400
    assert found["step-100"]["elapsed_ms"] == 500
    assert found["step-100"]["woken"] >= 1
    assert found["woke-at-500"] is True
    assert found["step-100"]["real_time_kinds"] == []
    assert found["step-100"]["real_time_timers"] == []


def test_a_tempo_long_press_comes_only_when_the_clock_is_stepped(
    run: dict,
) -> None:
    """13 S35: the Run's timers wait on the fake clock."""
    found = _client(run)
    assert found["tempo-pressed"] == [], found
    assert found["tempo-at-500"] == [], found
    assert found["tempo-step-500"]["timers"] >= 1, found
    assert found["tempo-step-200"]["fired"] >= 1, found
    assert found["tempo-at-700"] == [6], found
    assert found["tempo-released"] == [], found


def test_reset_puts_the_fake_devices_at_rest(run: dict) -> None:
    found = _client(run)
    assert found["reset"] == {"reset": True}
    after = found["after-reset"]
    assert after["vjoy"]["1"]["axes"]["1"] == pytest.approx(0.0, abs=0.001)
    assert after["keyboard"] == [] and after["mouse"] == []
    assert after["vjoy"]["1"]["changes"] == []


if __name__ == "__main__":
    main()
