# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""OSC end to end through the real program (D-OSC-TEST-LOOPBACK; spec
09-osc-sound-misc, behaviour walk C).

Test mode keeps OSC off; `test.osc_loopback {on: true}` makes the program's
real listener bind 127.0.0.1 on an OS-picked port, and the target in OSC's
module file (written before the start) points at this test's own UDP socket.
Messages go in over UDP, the result is read from vJoy 1, the trace and the
test's socket. Only loopback with OS-picked ports; every wait is bounded.

Each test's docstring names the statements of page 09 it covers. What
loopback cannot reach is at the end, as skipped tests with the reason."""

from __future__ import annotations

from collections.abc import Iterator

import pytest

from .osc_support import (
    TARGET,
    OscRig,
    make_rig,
    wait_until,
)


@pytest.fixture(scope="module")
def main_rig(tmp_path_factory: pytest.TempPathFactory) -> Iterator[OscRig]:
    rig = make_rig(tmp_path_factory, "main", {"allow_senders": ["127.0.0.0/8"]})
    try:
        yield rig
    finally:
        rig.stop()


@pytest.fixture
def rig(main_rig: OscRig) -> OscRig:
    main_rig.restart_run()
    return main_rig


def _approx(value: float, want: float) -> bool:
    return abs(value - want) < 0.02


# -- receiving: inputs fire their actions (S36-S41) ------------------------------


def test_a_message_on_a_button_input_presses_and_releases_it(rig: OscRig) -> None:
    """09 S36, S38: the value at the source (P1) not 0 presses, 0 releases;
    a text value counts as pressed unless it reads as a number 0."""
    v = rig.view
    rig.udp.send("/btn/plain", 1)
    assert wait_until(lambda: v.button(1))
    rig.udp.send("/btn/plain", 0)
    assert wait_until(lambda: not v.button(1))
    rig.udp.send("/btn/plain", "yes")
    assert wait_until(lambda: v.button(1))
    rig.udp.send("/btn/plain", "0")
    assert wait_until(lambda: not v.button(1))
    rig.udp.send("/btn/plain", 0.5)
    assert wait_until(lambda: v.button(1))
    rig.udp.send("/btn/plain", 0.0)
    assert wait_until(lambda: not v.button(1))


def test_an_address_matching_nothing_is_ignored(rig: OscRig) -> None:
    """09 S37: an unknown address and /noop change nothing (the sentinel
    behind them was handled, so they were too); the Receive trace still
    shows the packet."""
    rig.udp.send("/nothing/here", 1)
    rig.udp.send("/noop", 1)
    rig.settle()
    new = rig.new_changes()
    assert new == [c for c in new if c["id"] == 64 and c["kind"] == "button"]
    assert rig.trace_has("/nothing/here")


def test_addresses_match_without_regard_to_case(rig: OscRig) -> None:
    """09 S15 (as it works at run time): /BTN/Plain reaches /btn/plain."""
    rig.udp.send("/BTN/Plain", 1)
    assert wait_until(lambda: rig.view.button(1))


def test_a_button_message_without_a_value_presses_then_releases_after_the_delay(
    rig: OscRig,
) -> None:
    """09 S39 (server auto-release, 250 ms), S39b (a new message restarts the
    timer), S40a is not read here: see the Stop test."""
    v = rig.view
    rig.udp.send("/btn/noarg")
    assert wait_until(lambda: v.button(2))
    rig.view.step(200)
    assert v.button(2)
    rig.udp.send("/btn/noarg")  # restarts the 250 ms timer
    rig.settle()
    rig.view.step(200)
    assert v.button(2), "the first press's timer must not release the second"
    rig.view.step(100)
    assert wait_until(lambda: not v.button(2))


def test_change_mode_presses_when_the_value_differs_from_the_last(rig: OscRig) -> None:
    """09 S39a: the first message counts, the same value again does not, a new
    value does."""
    v = rig.view
    rig.udp.send("/chg/x", 5)
    assert wait_until(lambda: v.presses(3) == 1)
    rig.view.step(300)
    rig.udp.send("/chg/x", 5)
    rig.settle()
    rig.view.step(300)
    assert v.presses(3) == 1
    rig.udp.send("/chg/x", 6)
    assert wait_until(lambda: v.presses(3) == 2)


def test_message_plus_data_presses_only_for_the_input_s_values(rig: OscRig) -> None:
    """09 S39c, S39d, S14: the address and values must equal the input's data
    (here "go", 1: text and numbers compared as the spec says)."""
    v = rig.view
    rig.udp.send("/data/x", "stop", 1)
    rig.settle()
    assert v.presses(4) == 0
    rig.udp.send("/data/x", "go", 1)
    assert wait_until(lambda: v.presses(4) == 1)


def test_an_axis_input_scales_its_range_to_minus_one_to_one(rig: OscRig) -> None:
    """09 S41: 0..1 becomes -1..1, limited to it; text is ignored."""
    v = rig.view
    rig.udp.send("/ax/main", 0.75)
    assert wait_until(lambda: _approx(v.axis(3), 0.5))
    rig.udp.send("/ax/main", 3.0)
    assert wait_until(lambda: _approx(v.axis(3), 1.0))
    rig.udp.send("/ax/main", 0.0)
    assert wait_until(lambda: _approx(v.axis(3), -1.0))
    rig.udp.send("/ax/main", "text")
    rig.settle()
    assert _approx(v.axis(3), -1.0)


def test_an_axis_input_inverts_and_has_a_deadzone(rig: OscRig) -> None:
    """09 S161: Invert and a centre deadzone are applied before the action;
    outside the band the rest is stretched back to the full range."""
    v = rig.view
    rig.udp.send("/ax/inv", 0.75)  # 0.5; past the band (0.5-0.1)/0.9; inverted
    assert wait_until(lambda: _approx(v.axis(5), -0.4 / 0.9))
    rig.udp.send("/ax/inv", 0.52)  # shaped 0.04: inside the band, gives 0
    assert wait_until(lambda: _approx(v.axis(5), 0.0))


def test_an_encoder_axis_moves_by_its_step_per_tick(rig: OscRig) -> None:
    """09 S108 (Auto: only 0 and 1 seen is the direction format), S109: each
    1 moves the axis +0.05, each 0 moves it back."""
    v = rig.view
    for _ in range(3):
        rig.udp.send("/enc/ax", 1)
    assert wait_until(lambda: _approx(v.axis(4), 0.15))
    rig.udp.send("/enc/ax", 0)
    assert wait_until(lambda: _approx(v.axis(4), 0.10))


def test_a_pulsing_encoder_presses_and_releases_per_tick(rig: OscRig) -> None:
    """09 S110: a clockwise tick presses the button and releases it after
    Release after ... ms (100 ms, on the program's clock)."""
    v = rig.view
    rig.udp.send("/enc/pulse", 1)
    assert wait_until(lambda: v.button(9))
    rig.view.step(150)
    assert wait_until(lambda: not v.button(9))


def test_a_pattern_input_answers_every_matching_address(rig: OscRig) -> None:
    """09 S147: /pat/* is pressed while any of its addresses is pressed (OR),
    each address keeping its own state."""
    v = rig.view
    rig.udp.send("/pat/a", 1)
    rig.udp.send("/pat/b", 1)
    assert wait_until(lambda: v.button(5))
    rig.udp.send("/pat/a", 0)
    rig.settle()
    assert v.button(5), "still pressed: /pat/b is down"
    rig.udp.send("/pat/b", 0)
    assert wait_until(lambda: not v.button(5))


def test_an_exact_input_beats_a_pattern_input(rig: OscRig) -> None:
    """09 S148: when an exact input and a pattern input both match, the exact
    one gets the message and the pattern does not (/pat/exact is vJoy 8,
    /pat/* is vJoy 5)."""
    v = rig.view
    rig.udp.send("/pat/exact", 1)
    assert wait_until(lambda: v.button(8))
    assert not v.button(5)


# -- the stopped program, the trace, closing the port (S1, S93, S166, S172a) -----


def test_a_message_while_stopped_is_seen_but_runs_no_action(rig: OscRig) -> None:
    """09 S172a (the port is open with no Run: live values, Monitor and Listen
    work; a stopped profile runs no actions), S1, S166 (Receive trace)."""
    v = rig.view
    rig.program.call("run.stop")
    rig.udp.send("/btn/plain", 1)
    assert rig.trace_has("/btn/plain")
    assert not v.button(1)
    rig.program.call("run.start")
    rig.udp.send("/btn/plain", 1)
    assert wait_until(lambda: v.button(1)), "after Run the same message fires"


def test_incoming_and_outgoing_messages_are_traced(rig: OscRig) -> None:
    """09 S166 (Receive and Output areas), S90 (the Monitor's In and Out rows
    come from the same traffic log; the Monitor window is not reachable in
    this build, see the skipped test)."""
    rig.udp.send("/btn/plain", 1)
    assert rig.trace_has("/btn/plain")
    rig.view.tap(1)  # Send OSC /out/a
    assert rig.udp.wait_for("/out/a") is not None
    assert rig.trace_has("/out/a")


def test_closing_the_loopback_port_stops_listening(rig: OscRig) -> None:
    """09 S4 (off stops the listener), S172a, S93 (the port closes when
    nothing needs it): no message reaches the program once it is off, and
    on opens it again."""
    old = rig.port
    answer = rig.program.call("test.osc_loopback", on=False)
    assert answer is not None
    rig.udp.target_port = old
    rig.udp.send("/btn/plain", 1)
    assert not wait_until(lambda: rig.view.button(1), timeout=1.0)
    rig.open_port()
    rig.program.call("run.stop")
    rig.program.call("test.reset")
    rig.program.call("run.start")
    rig.udp.send("/btn/plain", 1)
    assert wait_until(lambda: rig.view.button(1))


# -- sending (S94-S101, S149, S172) ------------------------------------------------


def test_send_osc_arrives_with_its_values_and_types(rig: OscRig) -> None:
    """09 S98, S99, S96 (the target by id), S101: Float, Int, Text and Bool
    values arrive as ,fisT."""
    rig.view.press(1)
    got = rig.udp.wait_for("/out/a")
    assert got == [0.5, 7, "hi", True]


def test_send_osc_sends_on_press_on_release_or_both(rig: OscRig) -> None:
    """09 S100: button 1 (press only) sends once; button 2 (release only)
    sends on release only; button 3 (both) sends the input's value on each."""
    u = rig.udp
    rig.view.press(2)
    assert u.wait_for("/out/b", timeout=1.0) is None
    rig.view.release(2)
    assert u.wait_for("/out/b") == [2]
    rig.view.press(3)
    assert u.wait_for("/out/in") is not None
    rig.view.release(3)
    assert u.wait_for("/out/in") is not None
    rig.view.press(1)
    rig.view.release(1)
    assert u.wait_for("/out/a") is not None
    assert u.wait_for("/out/a", timeout=0.5) is None


def test_reply_to_sender_goes_to_the_last_sender(rig: OscRig) -> None:
    """09 S95 (and S96): the target Reply to sender is the host and port the
    last message came from: this test's own socket."""
    rig.udp.send("/btn/plain", 1)
    assert wait_until(lambda: rig.view.button(1))
    rig.view.press(4)
    assert rig.udp.wait_for("/out/reply") == [3]


def test_a_send_to_an_unknown_target_or_a_pattern_is_refused(rig: OscRig) -> None:
    """09 S172 ("send refused: no target named <x>"): nothing is sent and the
    refusal is traced. S149: a Send OSC whose address is a pattern is refused
    where it is edited (its error line) and so is left out of the Run (05 Q3):
    it sends nothing and never reaches the sender to be traced."""
    rig.view.press(5)
    assert rig.trace_has("send refused", "no target named")
    rig.view.press(6)
    assert rig.udp.wait_for("/out/missing", timeout=0.5) is None
    assert rig.udp.wait_for("/out/*", timeout=0.5) is None


# -- feedback (S102-S106) -----------------------------------------------------------


def test_feedback_is_sent_again_at_run_start(rig: OscRig) -> None:
    """09 S105 (Run start resend), S102, S103 (a mode name source): the mode's
    name arrives at the target when the Run starts (restart_run emptied the
    socket first)."""
    assert rig.udp.wait_for("/fb/mode") == ["Default"]


def test_feedback_follows_its_source_within_the_rate_limit(rig: OscRig) -> None:
    """09 S104, S103 (a vJoy button source, Min 0 to Max 1): a change sends,
    a second change inside 1/50 s waits, and the program's clock letting 100 ms
    pass lets the newest value out. The sources are read every 10 ms of the
    program's clock, which test mode moves only with test.step_clock."""
    u, v = rig.udp, rig.view
    u.wait_for("/fb/b1")  # the Run-start resend, if it came
    u.drain()
    rig.view.step(100)
    u.send("/btn/plain", 1)
    assert wait_until(lambda: v.button(1))
    rig.view.step(10)
    assert u.wait_for("/fb/b1", where=lambda x: x == [1.0]) == [1.0]
    u.send("/btn/plain", 0)
    assert wait_until(lambda: not v.button(1))
    rig.view.step(10)
    assert u.wait_for("/fb/b1", timeout=0.5, where=lambda x: x == [0.0]) is None
    rig.view.step(100)
    assert u.wait_for("/fb/b1", where=lambda x: x == [0.0]) == [0.0]


def test_the_sync_address_sends_every_row_again_to_the_sender(rig: OscRig) -> None:
    """09 S106: a message on the sync address sends every row again (a row
    whose target is Reply to sender goes to the sender) and never reaches an
    input."""
    u = rig.udp
    u.drain()
    u.send("/gremlin/sync")
    assert u.wait_for("/fb/reply") == ["Default"]
    assert u.wait_for("/fb/mode") == ["Default"]
    rig.settle()
    assert [c for c in rig.new_changes()
            if not (c["kind"] == "button" and c["id"] == 64)] == []


# -- server settings that change what is accepted or sent ---------------------------


def test_loopback_pauses_the_saved_allow_list(
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    """13 S55, 09 S178: loopback OSC listens whatever the saved settings say,
    Allowed senders included, so with only 10.0.0.0/8 saved a message from
    127.0.0.1 still works. (S160 itself, a sender not on the list ignored,
    can't be reached through loopback: see the skipped test below.)"""
    rig = make_rig(tmp_path_factory, "deny", {"allow_senders": ["10.0.0.0/8"]})
    try:
        rig.udp.send("/btn/plain", 1)
        assert wait_until(lambda: rig.view.button(1))
    finally:
        rig.stop()


def test_osc_output_off_sends_nothing(
    tmp_path_factory: pytest.TempPathFactory,
) -> None:
    """09 S94 (the master switch), S172 ("send refused: OSC output is Off"):
    Send OSC and Feedback send nothing."""
    rig = make_rig(tmp_path_factory, "nooutput", {"output_enabled": False})
    try:
        rig.view.press(1)
        assert rig.trace_has("send refused", "OSC output is Off")
        assert rig.udp.wait_for("/out/a", timeout=0.5) is None
        assert rig.udp.wait_for("/fb/mode", timeout=0.5) is None
    finally:
        rig.stop()


# -- not reachable through loopback ---------------------------------------------------


@pytest.mark.skip(reason=(
    "09 S7, S18, S142, S143: a bind failure needs the port to be in use. "
    "test.osc_loopback binds an OS-picked port itself, so a test cannot make "
    "it fail; the Rust unit tests cover the error text and the port holder."))
def test_a_port_in_use_shows_the_bind_error() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S2, S3, S4, S5, S6, S8, S43: the server's own host, port and Enabled "
    "setting are not reachable in test mode (the loopback call replaces the "
    "real bind); the Rust unit tests cover them."))
def test_server_settings_choose_what_is_bound() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S172a start-up opening: in test mode the port opens only when "
    "test.osc_loopback asks (the stopped-program and close tests cover what "
    "an open port does with no Run)."))
def test_the_port_opens_at_start_up_when_listen_is_on() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S90-S92, S141: the OSC Monitor panel and the page's live values are "
    "windows; the Rust program has no OSC page window to read yet "
    "(13 RUST-WINDOW-TOOLS). The trace tests cover the same traffic."))
def test_the_monitor_lists_messages_in_and_out() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S17-S21 (Listen, Bulk capture): dialogs; no window tool reaches them "
    "in the Rust program yet."))
def test_listen_and_bulk_capture() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S160 (a sender not on Allowed senders is ignored): loopback OSC "
    "pauses the saved allow list (13 S55, 09 S178) and every test sender is "
    "127.0.0.1; rs:os_win::osc_net::tests::"
    "listener_drops_blocked_senders_and_counts_them covers it."))
def test_senders_not_on_the_allow_list_are_ignored() -> None:
    raise AssertionError


@pytest.mark.skip(reason=(
    "09 S112-S114 (zeroconf Announce / Find): multicast DNS, not loopback."))
def test_discovery() -> None:
    raise AssertionError


def test_the_target_id_in_the_module_file_is_the_one_the_actions_use() -> None:
    """Guard for these tests' own contract: the profile's Send OSC rows refer
    to the target by the id the module file gives it (09 S96)."""
    from .osc_support import SENDS

    assert SENDS[1][0] == TARGET
