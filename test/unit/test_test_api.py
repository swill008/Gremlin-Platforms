# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test mode's control calls (gremlin/test_api.py, spec 13): refused in
normal mode, and the parts that need no running program (the fake clock,
the fake vJoy driver, the input values). The real path, end to end, is
test_test_api_e2e.py."""

from __future__ import annotations

import ctypes
import pathlib
import threading
import time
from collections.abc import Iterator

import pytest

from gremlin import control_api, test_api
from gremlin.macro import Macro, MacroManager

_CALLS = ("test.send_input", "test.read_outputs", "test.step_clock", "test.reset")


@pytest.fixture
def switch_on(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(control_api, "allowed", lambda: True)


def test_normal_mode_is_not_test_mode(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv(test_api.ENV, raising=False)
    assert not test_api.enabled()
    assert not test_api.requested(["joystick_gremlin.py", "--profile", "x.xml"])
    assert test_api.requested(["joystick_gremlin.py", "--test-api"])
    monkeypatch.setenv(test_api.ENV, "1")
    assert test_api.requested(["joystick_gremlin.py"])


@pytest.mark.parametrize("call", _CALLS)
def test_normal_mode_refuses_the_test_calls(switch_on: None, call: str) -> None:
    control_api.register_test_calls()  # what attach_ui does; nothing joins
    args = {"device": "x", "kind": "axis", "id": 1, "value": 0.5}
    reply = control_api.dispatch(call, args if call == "test.send_input" else {})
    assert reply["ok"] is False
    assert reply["code"] == "unknown_call"


def test_test_mode_counts_the_switch_as_on_without_saving_it(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S32: in test mode "Allow control from other programs" counts as on
    for that session; the saved setting stays off."""
    from gremlin.config import Configuration

    saved = {"value": False}
    monkeypatch.setattr(Configuration, "value", lambda self, *key: saved["value"])
    assert not control_api.allowed()
    monkeypatch.setattr(test_api, "_enabled", True)
    assert control_api.allowed()
    assert control_api.dispatch("hello", {})["ok"] is True
    assert saved["value"] is False


def test_normal_mode_does_not_list_the_test_calls() -> None:
    control_api.register_test_calls()
    names = {c["name"] for c in control_api.calls()}
    assert not names & set(_CALLS)


# --- the fake clock --------------------------------------------------------------


def test_the_fake_clock_moves_only_when_stepped() -> None:
    clock = test_api.FakeClock(1000.0, 50.0)
    woke = threading.Event()

    def loop() -> None:
        clock.sleep(0.5)
        woke.set()

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()
    deadline = time.monotonic() + 5
    while clock.sleeping() == 0 and time.monotonic() < deadline:
        time.sleep(0.01)
    assert clock.sleeping() == 1
    assert clock.step(0.4) == 0
    assert not woke.is_set()
    assert clock.monotonic() == pytest.approx(50.4)
    assert clock.now() == pytest.approx(1000.4)
    assert clock.step(0.1) == 1
    thread.join(5)
    assert woke.is_set()
    assert clock.monotonic() == pytest.approx(50.5)


def test_a_step_wakes_a_loop_once_per_due_sleep() -> None:
    clock = test_api.FakeClock(0.0, 0.0)
    ticks: list[float] = []
    stop = threading.Event()

    def loop() -> None:
        while not stop.is_set() and len(ticks) < 10:
            clock.sleep(0.1)
            ticks.append(round(clock.monotonic(), 3))

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()
    deadline = time.monotonic() + 5
    while clock.sleeping() == 0 and time.monotonic() < deadline:
        time.sleep(0.01)
    assert clock.step(0.35) == 3
    assert ticks == [0.1, 0.2, 0.3]
    stop.set()
    clock.step(1.0)
    thread.join(5)


def test_a_sleep_timed_from_two_monotonic_readings_wakes_on_its_step() -> None:
    # The mouse motion loop sleeps (next tick - now), two readings of a clock
    # that started at the PC's uptime; their float error must not put the
    # wake after a step of exactly that length (13 S35; parity with the Rust
    # app's exact clock).
    clock = test_api.FakeClock(0.0, 1_070_813.6779956)
    clock.step(0.37)
    woke = threading.Event()

    def tick() -> None:
        now = clock.monotonic()
        clock.sleep((now + 0.01) - now)
        woke.set()

    thread = threading.Thread(target=tick, daemon=True)
    thread.start()
    deadline = time.monotonic() + 5
    while clock.sleeping() == 0 and time.monotonic() < deadline:
        time.sleep(0.01)
    assert clock.step(0.01) == 1
    assert woke.wait(5)
    thread.join(5)


# --- the Run's timers on the fake clock (S35) ---------------------------------


@pytest.fixture
def fake_timers() -> Iterator[test_api.FakeClock]:
    """threads.thread_timer / main_timer wait on a fake clock meanwhile."""
    from gremlin import threads

    clock = test_api.FakeClock(0.0, 0.0)
    threads.use_clock(clock)
    try:
        yield clock
    finally:
        threads.use_clock(None)


def test_run_timers_fire_only_when_stepped_past_their_time_in_order(
    fake_timers: test_api.FakeClock,
) -> None:
    from gremlin import run_scope, threads

    fired: list[tuple[str, float]] = []

    def note(name: str) -> None:
        fired.append((name, round(fake_timers.monotonic(), 3)))

    def chain() -> None:
        note("chain")
        threads.thread_timer("test made in a step", 0.04, note, "made-in-step")

    late = run_scope.timer("test late", 0.3, note, "late")
    first = threads.thread_timer("test first", 0.1, note, "first")
    threads.thread_timer("test tie", 0.1, note, "tie")
    threads.main_timer("test chain", 0.2, chain)
    assert fake_timers.timers() == 4
    fake_timers.step(0.05)
    assert fired == []
    assert late.is_alive() and first.is_alive()
    fake_timers.step(0.2)
    # The timer the chain made at 0.2 is due at 0.24, inside this step.
    assert fired == [
        ("first", 0.1),
        ("tie", 0.1),
        ("chain", 0.2),
        ("made-in-step", 0.24),
    ]
    assert fake_timers.fired == 4
    assert not first.is_alive()
    fake_timers.step(0.1)
    assert fired[4:] == [("late", 0.3)]
    assert not late.is_alive()
    assert fake_timers.timers() == 0


def test_a_timer_made_in_a_step_and_due_within_it_fires_in_that_step(
    fake_timers: test_api.FakeClock,
) -> None:
    from gremlin import threads

    fired: list[float] = []

    def again() -> None:
        fired.append(round(fake_timers.monotonic(), 3))
        if len(fired) < 3:
            threads.thread_timer("test again", 0.1, again)

    threads.thread_timer("test again", 0.1, again)
    fake_timers.step(0.35)
    assert fired == [0.1, 0.2, 0.3]
    assert fake_timers.timers() == 0


def test_a_cancelled_fake_clock_timer_never_fires(
    fake_timers: test_api.FakeClock,
) -> None:
    from gremlin import run_scope, threads

    fired: list[str] = []
    plain = threads.thread_timer("test cancelled", 0.1, fired.append, "plain")
    run = run_scope.timer("test cancelled run", 0.1, fired.append, "run")
    assert "Gremlin-Platforms: test cancelled" in threads.running()
    plain.cancel()
    run.cancel()
    assert not plain.is_alive() and not run.is_alive()
    assert "Gremlin-Platforms: test cancelled" not in threads.running()
    fake_timers.step(1.0)
    assert fired == []
    assert fake_timers.fired == 0


def test_a_fake_clock_timer_runs_on_the_thread_that_would_have_run_it(
    fake_timers: test_api.FakeClock, input_thread_running: None
) -> None:
    """A timer made on the input thread runs there; one made on a plain
    thread (no event loop) runs on a named timer thread, as timer() would."""
    from gremlin import input_thread, run_scope, threads

    seen: dict[str, str | bool] = {}

    def on_input() -> None:
        seen["input"] = input_thread.is_input_thread()

    def on_plain() -> None:
        seen["plain"] = threading.current_thread().name

    input_thread.call_wait(
        lambda: run_scope.timer("test input timer", 0.1, on_input), timeout=2.0
    )
    maker = threading.Thread(
        target=lambda: threads.thread_timer("test plain timer", 0.1, on_plain)
    )
    maker.start()
    maker.join(2.0)
    assert seen == {}
    # Stepped from another thread (as the control API's listener does).
    stepper = threading.Thread(target=fake_timers.step, args=(0.1,))
    stepper.start()
    stepper.join(5.0)
    assert seen == {
        "input": True,
        "plain": "Gremlin-Platforms: test plain timer",
    }


def test_without_the_fake_clock_timers_wait_on_real_time() -> None:
    from gremlin import threads

    assert threads._timer_clock is None  # noqa: SLF001
    t = threads.thread_timer("test real", 60.0, lambda: None)
    try:
        assert not isinstance(t, threads.ClockTimer)
    finally:
        t.cancel()


def test_no_run_timer_waits_on_real_time_in_test_mode() -> None:
    assert test_api.REAL_TIME_TIMERS == ()


# --- the fake vJoy driver ---------------------------------------------------------


def test_the_fake_vjoy_driver_keeps_what_was_set() -> None:
    driver = test_api.FakeVJoyDriver((1, 2))
    fns = driver.functions()
    assert fns["GetVJDStatus"](1) == 1  # free
    assert fns["GetVJDStatus"](3) == 3  # missing
    assert fns["SetAxis"](32767, 1, 0x30) is False  # not acquired
    assert fns["AcquireVJD"](1)
    assert fns["GetVJDStatus"](1) == 0  # owned
    out = ctypes.c_ulong()
    fns["GetVJDAxisMax"](1, 0x30, ctypes.byref(out))
    assert out.value == 32767
    assert fns["SetAxis"](32767, 1, 0x30)
    assert fns["SetBtn"](True, 1, 5)
    assert fns["SetContPov"](9000, 1, 1)
    state = driver.read()["1"]
    assert state["axes"]["1"] == 1.0
    assert state["buttons"] == [5]
    assert state["hats"]["1"] == [1, 0]
    assert driver.button_count(2) == 56
    driver.reset()
    state = driver.read()["1"]
    assert state["axes"]["1"] == pytest.approx(0.0, abs=1e-4)
    assert state["buttons"] == []
    assert state["hats"]["1"] == [0, 0]


def test_the_fake_vjoy_keeps_its_changes_in_order_until_reset() -> None:
    driver = test_api.FakeVJoyDriver((1, 2))
    fns = driver.functions()
    fns["AcquireVJD"](1)
    assert driver.read()["1"]["changes"] == []
    fns["SetBtn"](True, 1, 5)
    fns["SetAxis"](32767, 1, 0x30)
    fns["SetBtn"](True, 1, 5)  # a repeat press of a button already down
    fns["SetContPov"](9000, 1, 1)
    fns["SetBtn"](False, 1, 5)
    assert driver.read()["1"]["changes"] == [
        {"kind": "button", "id": 5, "value": True},
        {"kind": "axis", "id": 1, "value": 1.0},
        {"kind": "button", "id": 5, "value": True},
        {"kind": "hat", "id": 1, "value": [1, 0]},
        {"kind": "button", "id": 5, "value": False},
    ]
    assert driver.read()["2"]["changes"] == []
    driver.reset()
    assert driver.read()["1"]["changes"] == []


def test_a_new_xbox_pad_takes_the_lowest_free_slot() -> None:
    fake = test_api.FakeViGEm()
    lib = fake.dll()
    bus = lib.vigem_alloc()
    targets = [lib.vigem_target_x360_alloc() for _ in range(3)]
    for t in targets:
        lib.vigem_target_add(bus, t)
    assert [fake.slots[t] for t in targets] == [1, 2, 3]
    lib.vigem_target_remove(bus, targets[0])
    extra = lib.vigem_target_x360_alloc()
    lib.vigem_target_add(bus, extra)
    assert fake.slots[extra] == 1  # not 3, which pad 3 still holds
    assert sorted(fake.slots.values()) == [1, 2, 3]


@pytest.mark.parametrize(
    ("kind", "value", "expected"),
    [
        ("axis", 1.0, (1, 32767)),
        ("axis", -1.0, (1, -32768)),
        ("axis", 0.5, (1, 16384)),
        ("button", True, (2, 1)),
        ("button", False, (2, 0)),
        ("hat", [0, 1], (3, 0)),
        ("hat", [-1, -1], (3, 22500)),
        ("hat", [0, 0], (3, -1)),
    ],
)
def test_input_values_become_the_drivers_numbers(
    kind: str, value: object, expected: tuple[int, int]
) -> None:
    assert test_api._raw_value(kind, value) == expected  # noqa: SLF001


@pytest.mark.parametrize(
    ("kind", "value"), [("axis", True), ("button", 0.5), ("hat", [2, 0]), ("hat", 1)]
)
def test_wrong_input_values_are_bad_args(kind: str, value: object) -> None:
    with pytest.raises(control_api.CallError) as error:
        test_api._raw_value(kind, value)  # noqa: SLF001
    assert error.value.code == "bad_args"


def test_stopping_the_audio_player_does_not_wait_on_the_fake_clock(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    # The playback thread paces itself in real time (an Event wait a stop
    # wakes), so a stop returns at once with the fake clock installed.
    from gremlin import audio_player, clock

    fake = test_api.FakeClock(0.0, 0.0)
    monkeypatch.setattr(clock, "now", fake.now)
    monkeypatch.setattr(clock, "monotonic", fake.monotonic)
    monkeypatch.setattr(clock, "sleep", fake.sleep)
    player = object.__new__(audio_player.AudioPlayer)
    player._play_list = []
    player._currently_playing = []
    player._playback_mode = "Overlap"
    player._is_ready = False
    player._lock = threading.Lock()
    player._playback_thread = None
    player._wake = threading.Event()
    player.start()
    time.sleep(0.2)  # the thread is in its pacing wait
    began = time.monotonic()
    player.stop()
    took = time.monotonic() - began
    assert took < 1.0
    assert player._playback_thread is not None
    assert not player._playback_thread.is_alive()


# --- macros on the fake clock (S35) -------------------------------------------


@pytest.fixture
def fake_macros(
    monkeypatch: pytest.MonkeyPatch,
) -> Iterator[tuple[test_api.FakeClock, MacroManager]]:
    """The macro manager on a fake clock (as test mode installs it)."""
    from gremlin import clock

    fake = test_api.FakeClock(0.0, 0.0)
    for name in ("now", "monotonic", "sleep", "wait"):
        monkeypatch.setattr(clock, name, getattr(fake, name))
    fake.settle_hook = lambda: test_api.settle_macros(fake)
    manager = MacroManager()
    old_delay = manager.default_delay
    manager.default_delay = 0.0
    manager.start()
    try:
        yield fake, manager
    finally:
        manager.stop()
        manager.default_delay = old_delay


def _noting_macro(ran: list[str], *steps: str | float) -> Macro:
    from gremlin.macro import PauseAction

    macro = Macro()
    for step in steps:
        if isinstance(step, str):
            macro.add_action(lambda s=step: ran.append(s))
        else:
            macro.add_action(PauseAction(step))
    return macro


def test_a_macro_pause_follows_the_fake_clock(
    fake_macros: tuple[test_api.FakeClock, MacroManager],
) -> None:
    # The Pause waited on real time (an Event wait), so stepping the clock
    # past it did nothing and the macro ran on after its real seconds.
    fake, manager = fake_macros
    ran: list[str] = []
    macro = _noting_macro(ran, "a", 30.0, "b", 0.5, "c")
    manager.run_macro(macro)
    # Played up to its first Pause, and waiting there on the clock.
    assert test_api.settle_macros(fake)
    assert ran == ["a"]
    assert fake.sleeping() == 1
    fake.step(29.9)
    assert ran == ["a"]
    # Each step answers once the macro waits again or has ended.
    fake.step(0.1)
    assert ran == ["a", "b"]
    fake.step(0.5)
    assert ran == ["a", "b", "c"]
    assert test_api.settle_macros(fake)
    assert manager.playing_threads() == []


def test_a_macro_repeat_delay_follows_the_fake_clock(
    fake_macros: tuple[test_api.FakeClock, MacroManager],
) -> None:
    from gremlin.macro import CountRepeat

    fake, manager = fake_macros
    ran: list[str] = []
    macro = _noting_macro(ran, "a")
    macro.repeat = CountRepeat(count=3, delay=10.0)
    manager.run_macro(macro)
    assert test_api.settle_macros(fake)
    assert ran == ["a"]
    fake.step(9.9)
    assert ran == ["a"]
    fake.step(20.1)  # both delays, in one step
    assert ran == ["a", "a", "a"]


def test_stop_ends_a_macro_pause_at_once_on_the_fake_clock(
    fake_macros: tuple[test_api.FakeClock, MacroManager],
) -> None:
    fake, manager = fake_macros
    ran: list[str] = []
    manager.run_macro(_noting_macro(ran, "a", 30.0, "b"))
    assert test_api.settle_macros(fake)
    threads_now = manager.playing_threads()
    assert len(threads_now) == 1
    began = time.monotonic()
    manager.stop()
    threads_now[0].join(2.0)
    assert not threads_now[0].is_alive()
    assert time.monotonic() - began < 1.0
    assert ran == ["a"]


# --- test.reset rests the sticks' inputs (13 S36) ----------------------------------


def test_the_fake_vjoy_has_all_eight_axes() -> None:
    driver = test_api.FakeVJoyDriver((1,))
    fns = driver.functions()
    assert fns["AcquireVJD"](1)
    for usage in range(0x30, 0x38):
        assert fns["GetVJDAxisExist"](1, usage)
        assert fns["SetAxis"](32767, 1, usage)
    assert sorted(driver.read()["1"]["axes"]) == [str(n) for n in range(1, 9)]


def test_reset_sends_the_moved_inputs_back_at_rest_through_the_callback(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    import dill

    seen: list[tuple[int, int, int]] = []
    monkeypatch.setattr(
        dill.DILL,
        "input_event_callback_fn",
        lambda data: seen.append((data.input_type, data.input_index, data.value)),
        raising=False,
    )
    monkeypatch.setattr(test_api, "_enabled", True)
    monkeypatch.setattr(test_api, "_vjoy", test_api.FakeVJoyDriver((1,)))
    monkeypatch.setattr(test_api, "_vigem", test_api.FakeViGEm())
    monkeypatch.setattr(test_api, "_sent", test_api.SentInput())
    monkeypatch.setattr(test_api, "_moved", {})
    guid = test_api._guid(1, False)  # noqa: SLF001
    test_api._deliver(guid, 1, 2, 12000)  # noqa: SLF001  axis 2 moved
    test_api._deliver(guid, 2, 7, 1)  # noqa: SLF001  button 7 down
    test_api._deliver(guid, 3, 1, 9000)  # noqa: SLF001  hat 1 right
    test_api._deliver(guid, 1, 3, 0)  # noqa: SLF001  at rest: not remembered
    seen.clear()
    assert test_api._reset({}) == {"reset": True}  # noqa: SLF001
    assert sorted(seen) == [(1, 2, 0), (2, 7, 0), (3, 1, -1)]
    seen.clear()
    test_api._reset({})  # noqa: SLF001
    assert seen == []  # already at rest


def test_the_fake_vigem_answers_with_the_programs_success_code() -> None:
    from vigem import xbox

    fake = test_api.FakeViGEm()
    lib = fake.dll()
    bus = lib.vigem_alloc()
    assert lib.vigem_connect(bus) == xbox.VIGEM_OK
    target = lib.vigem_target_x360_alloc()
    assert lib.vigem_target_add(bus, target) == xbox.VIGEM_OK
    index = ctypes.c_ulong(9)
    assert (
        lib.vigem_target_x360_get_user_index(bus, target, ctypes.byref(index))
        == xbox.VIGEM_OK
    )
    assert index.value == 0
    report = xbox.XUSB_REPORT(0x1000, 0, 0, 0, 0, 0, 0)
    assert lib.vigem_target_x360_update(bus, target, report) == xbox.VIGEM_OK
    assert fake.read()["1"]["wButtons"] == 0x1000
    assert lib.vigem_target_remove(bus, target) == xbox.VIGEM_OK


# --- sound, speech, OSC and commands are recorded, not performed (13 S32) ----


@pytest.fixture
def host_fakes(monkeypatch: pytest.MonkeyPatch) -> Iterator[tuple]:
    """The recording fakes in place (as test_api.enable installs them) and
    every real backend rigged to note that it ran; (fake, performed)."""
    from PySide6 import QtCore

    from action_plugins import run_command
    from gremlin import audio_player, osc_output, run_scope, tts

    performed: list[str] = []
    monkeypatch.setattr(
        audio_player, "AudioSample",
        lambda *a, **k: performed.append("sound"),
    )
    monkeypatch.setattr(
        QtCore.QProcess, "startDetached",
        lambda *a, **k: performed.append("command") or (True, 1),
    )
    monkeypatch.setattr(
        tts, "QTextToSpeech", lambda *a, **k: performed.append("speech")
    )
    monkeypatch.setattr(
        tts.threads, "main_call", lambda *a, **k: performed.append("speech")
    )

    def network(*a: object, **k: object) -> None:
        performed.append("osc")
        raise AssertionError("OSC went to the network")

    monkeypatch.setattr(osc_output, "_client_factory", None)
    monkeypatch.setattr("pythonosc.udp_client.SimpleUDPClient", network)
    monkeypatch.setattr(run_scope, "running", lambda: True)
    monkeypatch.setattr(run_scope, "on_stop", lambda *a: None)
    monkeypatch.setattr(
        osc_output, "_settings",
        lambda: ({"output_enabled": True},
                 [{"id": "t1", "name": "Desk", "host": "127.0.0.1", "port": 9}]),
    )
    fake = test_api.FakeHostServices()
    test_api._install_host_services(fake)
    osc_output.reset()
    yield fake, performed
    audio_player.set_recorder(None)
    tts.set_recorder(None)
    osc_output.set_client_factory(None)
    run_command.set_launcher(None)
    osc_output.reset()


def test_test_mode_records_a_play_sound_and_plays_nothing(
    host_fakes: tuple, monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    from unittest import mock

    from action_plugins.play_sound import PlaySoundData, PlaySoundFunctor
    from gremlin.audio_player import AudioPlayer
    from gremlin.base_classes import Value
    from gremlin.types import InputType

    fake, performed = host_fakes
    sound = tmp_path / "beep.wav"
    sound.write_bytes(b"x")
    data = PlaySoundData(InputType.JoystickButton)
    data.sound_filename = str(sound)
    data.sound_volume = 70
    player = AudioPlayer()
    # No Run on: dropped (06 Q8).
    monkeypatch.setattr(player, "_is_ready", False)
    PlaySoundFunctor(data)(mock.MagicMock(), Value(True))
    assert fake.sounds == []
    monkeypatch.setattr(player, "_is_ready", True)
    PlaySoundFunctor(data)(mock.MagicMock(), Value(True))
    assert fake.sounds == [(str(sound), 70)]
    assert performed == []
    assert player._play_list == []  # noqa: SLF001


def test_test_mode_records_speech_and_speaks_nothing(
    host_fakes: tuple, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import tts

    fake, performed = host_fakes
    manager = tts.TTSManager()
    request = tts.TTSRequest(text="hello", rate=0, volume=50, pitch=0)
    monkeypatch.setattr(manager, "_running", False)
    manager.enqueue(request, tts.TTSQueueMode.QueueBack)
    assert fake.speech == []  # no Run on: dropped (06 Q8)
    monkeypatch.setattr(manager, "_running", True)
    manager.enqueue(request, tts.TTSQueueMode.QueueBack)
    assert fake.speech == [(request, tts.TTSQueueMode.QueueBack)]
    assert performed == []


def test_test_mode_records_an_osc_send_and_sends_nothing(host_fakes: tuple) -> None:
    from gremlin import osc_output

    fake, performed = host_fakes
    assert osc_output.send("t1", "/fader/1", ["0.5"], ["float"])
    assert fake.osc == [("127.0.0.1", 9, "/fader/1", [0.5])]
    assert performed == []


def test_test_mode_records_a_run_command_and_starts_nothing(host_fakes: tuple) -> None:
    from unittest import mock

    from action_plugins.run_command import RunCommandData, RunCommandFunctor
    from gremlin.base_classes import Value
    from gremlin.types import InputType

    fake, performed = host_fakes
    data = RunCommandData(InputType.JoystickButton)
    data.executable = r"C:\Windows\System32\notepad.exe"
    data.arguments = r'"C:\my notes\todo.txt" --readonly'
    RunCommandFunctor(data)(mock.MagicMock(), Value(True))
    assert fake.commands == [
        (data.executable, [r"C:\my notes\todo.txt", "--readonly"])
    ]
    assert performed == []


def test_enable_installs_the_recorders_only_in_test_mode() -> None:
    """Normal mode keeps the real backends: no recorder is set."""
    from action_plugins import run_command
    from gremlin import audio_player, osc_output, tts

    assert audio_player._recorder is None  # noqa: SLF001
    assert tts._recorder is None  # noqa: SLF001
    assert osc_output._client_factory is None  # noqa: SLF001
    assert run_command._launcher is None  # noqa: SLF001


def test_read_outputs_waits_for_the_keys_still_being_sent(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The keys an input sends go out on the keyboard sender thread, after
    test.send_input has answered: a read must not return before they are in
    what it reads (test_key_combination failed about 1 run in 9)."""
    from unittest import mock

    from gremlin import keyboard

    sent = mock.Mock()
    sent.read.side_effect = lambda: {"keyboard": [], "mouse": []}
    monkeypatch.setattr(test_api, "_sent", sent)
    monkeypatch.setattr(test_api, "_vjoy", mock.Mock(read=lambda: {}))
    monkeypatch.setattr(test_api, "_vigem", mock.Mock(read=lambda: {}))
    with keyboard._sender_cond:
        monkeypatch.setattr(keyboard, "_sender_busy", 1)

    def finish() -> None:
        time.sleep(0.15)
        with keyboard._sender_cond:
            keyboard._sender_busy = 0

    worker = threading.Thread(target=finish)
    worker.start()
    started = time.monotonic()
    test_api._read_outputs({})  # noqa: SLF001
    waited = time.monotonic() - started
    worker.join(2)
    assert waited >= 0.1, waited

