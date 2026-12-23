# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Screen Saver Mode's window (12 S1-S35) through the program's own window
calls (D-RUST-J-WINDOW-TESTS, family F). The same checks as the window cases
of test/unit/test_ssm_ui.py (read from a PySide6 window in a fake-model
process) and the window-facing cases of test/unit/test_ssm_e2e.py (a Python
journey); these see only what a person sees (`window.read` with details) and
do what a person does through the action list (`action.run`) and
`window.key`, plus the mode's `state`, and run against the Rust program in test mode.

Test mode's Windows side is the fakes of `ssm.rs` (no screen saver file,
Windows waits of "never", a listener that never listens, no Device Helper)
and its Refresh buttons would reach the real HID reads and an elevated
powercfg: a test never presses one. Cases that need other readings or scan
results from the fake Windows side (`test.set_windows`, `test.set_scans`,
tool W7: not in test mode yet) are written to their final form and marked
`xfail(strict=True)`: they fail at the first call that sets the fake. What
moved, what is xfail and what stays is in
claude/plans/rust-port-window-tests.md, section 5e.
"""

from __future__ import annotations

import pathlib
from collections.abc import Iterator

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import ssm_helpers as ss
from . import wtools
from .harness import Ui, need


@pytest.fixture
def program(tmp_path: pathlib.Path) -> Iterator[Program]:
    """One program per test: these tests change the mode's saved settings."""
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
    # No close_all: `window.close` is not built in the Rust program (TMP-81),
    # and the program is stopped at the end of each test.
    yield Ui(program)


def _fakes_only(ui: Ui) -> None:
    """Safety: the program in test mode, off-screen, with no real Windows
    layer behind the mode (the mode's own state says it does not listen)."""
    assert ss.mode(ui)["listening"] is False


# The Tools item (S1) --------------------------------------------------------


def test_tools_item_sits_in_the_bottom_group_and_opens_the_window(ui: Ui) -> None:
    main = ss.main_title(ui)
    # real click: the Tools menu's order and the item's position are what is tested
    wtools.click(ui, main, "Tools")
    ui.wait_for(main, text=ss.MENU_ITEM)
    popup = ui.popup_texts()
    assert popup[-5:] == [
        "OSC Monitor",
        ss.MENU_ITEM,
        "Drivers…",  # 06 S185
        "History",
        "Options",
    ]
    wtools.click(ui, main, ss.MENU_ITEM)  # real click: the menu item opens it
    items = ui.wait(ss.TITLE, lambda r: True, "the Screen Saver Mode window")
    assert any(i.get("name") == "ssmEnabled" for i in wtools.read(ui, ss.TITLE))
    assert items


# The window at start (S2, S4, S5) ------------------------------------------


def test_window_opens_off_with_both_timers_on_and_windows_time(ui: Ui) -> None:
    _fakes_only(ui)
    items = ss.open_window(ui)
    assert not ss.checked(items, "ssmEnabled")
    assert ss.checked(items, "ssmHoldFullscreen")
    assert (ss.checked(items, "ssmSaverOn"), ss.checked(items, "ssmOffOn")) == (
        True,
        True,
    )
    # Both waits empty (Windows' time is used and named beside the box).
    assert ss.text_of(items, "ssmSaverWaitBox") == ""
    assert ss.text_of(items, "ssmOffWaitBox") == ""
    assert not ss.has(items, "ssmSaverWaitClear")
    assert not ss.has(items, "ssmOffWaitClear")
    assert ss.text_of(items, "ssmSaverWindowsWait").startswith(
        "Windows' screen saver wait ("
    )
    assert ss.text_of(items, "ssmOffWindowsWait").startswith(
        "Windows' display-off time ("
    )
    # The one Action choice and its single wait box are gone.
    shown = [str(i.get("text", "")) for i in items]
    assert "Action" not in shown
    assert not any(t.startswith("Wait before") for t in shown)
    assert not ss.has(items, "ssmOrderWarning")
    assert not ss.has(items, "ssmProblemText")
    state = ss.mode(ui)
    assert state["enabled"] is False and state["listening"] is False


def test_window_shows_windows_time_greyed_and_the_order_warning(ui: Ui) -> None:
    ss.fake_windows(
        ui,
        screen_saver_path="C:\\Windows\\System32\\Mystify.scr",
        screen_saver_wait_s=600,
        display_off_wait_s=300,
    )
    items = ss.open_window(ui)
    assert get_placeholder(items, "ssmSaverWaitBox") == "10 min"
    assert get_placeholder(items, "ssmOffWaitBox") == "5 min"
    assert ss.text_of(items, "ssmSaverWindowsWait") == (
        "Windows' screen saver wait (10 min)"
    )
    assert ss.text_of(items, "ssmOffWindowsWait") == "Windows' display-off time (5 min)"
    assert ss.text_of(items, "ssmOrderWarning") == ss.ORDER_WARNING


def get_placeholder(items: list, name: str) -> str:
    """The grey placeholder of a box (a box shows it when its text is empty)."""
    return str(ss.get(items, name).get("placeholder", ""))


def test_window_controls_write_the_settings(ui: Ui) -> None:
    ss.open_window(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    state = ss.settle(ui, lambda s: s["enabled"], "the switch on")
    items = ss.rows(ui)
    assert ss.checked(items, "ssmEnabled")
    # Test mode's listener never listens (the real one is refused): the
    # Listener row says so, and the problem line names it.
    assert ss.text_of(items, "ssmStatusValue_0").startswith("not listening")
    problem = ss.text_of(items, "ssmProblemText")
    assert "can't listen to the keyboard and mouse" in problem
    assert state["problem"] == "not_listening"
    # The saver switch off: saved (kept after reopening), the other stays on.
    ss.act(ui, "screenSaver.saver.enable", on=False)
    items = ss.rows(ui)
    assert not ss.checked(items, "ssmSaverOn") and ss.checked(items, "ssmOffOn")
    assert not ss.has(items, "ssmOrderWarning")
    ss.act(ui, "screenSaver.holdFullscreen", on=False)
    items = ss.reopen(ui)
    assert ss.checked(items, "ssmEnabled")
    assert not ss.checked(items, "ssmSaverOn") and ss.checked(items, "ssmOffOn")
    assert not ss.checked(items, "ssmHoldFullscreen")
    # And off again (S2): the mode is off.
    ss.act(ui, "screenSaver.enable", on=False)
    ss.settle(ui, lambda s: not s["enabled"], "the switch off")
    assert not ss.checked(ss.rows(ui), "ssmEnabled")


def test_window_controller_hold_rows(ui: Ui) -> None:
    """S7b: the switch and its two boxes under S7, saved and greyed while the
    switch is off."""
    items = ss.open_window(ui)
    assert ss.checked(items, "ssmHoldController")
    assert ss.text_of(items, "ssmHoldController") == (
        "Hold off while a game controller is in use"
    )
    assert (
        ss.text_of(items, "ssmControllerMovement"),
        ss.text_of(items, "ssmControllerHold"),
    ) == ("5", "5")
    assert ss.get(items, "ssmControllerMovement")["enabled"]
    assert ss.get(items, "ssmControllerHold")["enabled"]
    ss.type_keys(ui, "ssmControllerMovement", "12")
    ss.type_keys(ui, "ssmControllerHold", "60")
    items = ss.reopen(ui)
    assert (
        ss.text_of(items, "ssmControllerMovement"),
        ss.text_of(items, "ssmControllerHold"),
    ) == ("12", "60")
    ss.act(ui, "screenSaver.holdController", on=False)
    items = ss.reopen(ui)
    assert not ss.checked(items, "ssmHoldController")
    assert not ss.get(items, "ssmControllerMovement")["enabled"]
    assert not ss.get(items, "ssmControllerHold")["enabled"]
    # Kept values show greyed.
    assert ss.text_of(items, "ssmControllerMovement") == "12"


def test_controller_hold_boxes_clamp_to_their_ranges(ui: Ui) -> None:
    """S7b: Movement needed 1-50 %, Hold for 1-60 min."""
    ss.open_window(ui)
    ss.type_keys(ui, "ssmControllerMovement", "80")
    ss.type_keys(ui, "ssmControllerHold", "99")
    items = ss.reopen(ui)
    assert ss.text_of(items, "ssmControllerMovement") == "50"
    assert ss.text_of(items, "ssmControllerHold") == "60"
    ss.type_keys(ui, "ssmControllerMovement", "0")
    ss.type_keys(ui, "ssmControllerHold", "0")
    items = ss.reopen(ui)
    assert ss.text_of(items, "ssmControllerMovement") == "1"
    assert ss.text_of(items, "ssmControllerHold") == "1"


def test_window_wait_boxes_type_and_clear_per_row(ui: Ui) -> None:
    ss.open_window(ui)
    # 15 min power off: saved, shown with its clear button; no warning while
    # the screen saver row uses Windows' (never) time.
    ss.type_into(ui, "ssmOffWaitBox", "15")
    state = ss.settle(ui, lambda s: s["off_wait_s"] == 900, "the typed power-off wait")
    items = ss.rows(ui)
    assert ss.text_of(items, "ssmOffWaitBox") == "15" and ss.has(
        items, "ssmOffWaitClear"
    )
    assert state["saver_wait_s"] == 0 and not ss.has(items, "ssmOrderWarning")
    # 20 min screen saver after 15 min power off: the warning.
    ss.type_into(ui, "ssmSaverWaitBox", "20")
    state = ss.settle(ui, lambda s: s["saver_wait_s"] == 1200, "the typed saver wait")
    items = ss.rows(ui)
    assert ss.text_of(items, "ssmOrderWarning") == ss.ORDER_WARNING
    assert state["off_wait_s"] == 900
    # Letters can't be typed in the box (it takes only a time).
    wtools.click(ui, ss.TITLE, "ssmSaverWaitBox")  # real click: focuses the box
    wtools.key(ui, ss.TITLE, "ctrl+a", item="ssmSaverWaitBox")
    wtools.key(ui, ss.TITLE, "x y", item="ssmSaverWaitBox")
    wtools.key(ui, ss.TITLE, "Return", item="ssmSaverWaitBox")
    assert ss.mode(ui)["saver_wait_s"] == 1200
    # Clearing the saver row goes back to Windows' time; the other row stays.
    ss.type_into(ui, "ssmSaverWaitBox", "20", enter=False)
    # real click: the click moves focus out of the box holding unsaved text; the
    # action leaves that box showing "20" (reported)
    ss.click(ui, "ssmSaverWaitClear")
    state = ss.settle(ui, lambda s: s["saver_wait_s"] == 0, "the cleared saver wait")
    items = ss.rows(ui)
    assert ss.text_of(items, "ssmSaverWaitBox") == ""
    assert not ss.has(items, "ssmSaverWaitClear") and not ss.has(
        items, "ssmOrderWarning"
    )
    assert state["off_wait_s"] == 900
    ss.act(ui, "screenSaver.off.clearWait")
    ss.settle(ui, lambda s: s["off_wait_s"] == 0, "the cleared power-off wait")
    assert ss.text_of(ss.rows(ui), "ssmOffWaitBox") == ""


def test_the_typed_waits_and_switches_carry_over_a_restart(
    program: Program, ui: Ui
) -> None:
    ss.open_window(ui)
    ss.type_into(ui, "ssmOffWaitBox", "7")
    ss.act(ui, "screenSaver.off.enable", on=False)
    ss.act(ui, "screenSaver.enable", on=True)
    ss.settle(ui, lambda s: s["enabled"] and s["off_wait_s"] == 420, "the settings")
    # The settings file is written a second after the last change; flush
    # writes it now (the program is ended without a quit here, as a crash
    # would end it).
    need(program, "settings.flush")
    ss.restart(program)
    ui2 = Ui(program)
    assert ss.mode(ui2)["enabled"] is True and ss.mode(ui2)["off_wait_s"] == 420
    items = ss.open_window(ui2)
    assert ss.checked(items, "ssmEnabled") and not ss.checked(items, "ssmOffOn")
    assert ss.text_of(items, "ssmOffWaitBox") == "7"


# Status, Test now (S9, S18-S20) --------------------------------------------


def test_window_status_grid_has_the_nine_rows_in_order(ui: Ui) -> None:
    items = ss.open_window(ui)
    labels = [ss.text_of(items, f"ssmStatusLabel_{n}") for n in range(9)]
    assert labels == ss.STATUS_LABELS
    assert not ss.has(items, "ssmStatusLabel_9")
    # Off at first: nothing listens and no timer counts.
    assert ss.text_of(items, "ssmStatusValue_0") == "off"
    assert ss.text_of(items, "ssmStatusValue_3") == "off"
    assert ss.text_of(items, "ssmStatusValue_4") == "off"


def test_window_test_now_button_and_countdown(ui: Ui) -> None:
    ss.open_window(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    ss.settle(ui, lambda s: s["enabled"], "the switch on")
    items = ss.rows(ui)
    assert ss.text_of(items, "ssmTestNow") == "Test now"
    ss.act(ui, "screenSaver.test")
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: ss.text_of(r, "ssmTestNow").startswith("Cancel test ("),
        "the Cancel test countdown",
    )
    count = int(ss.text_of(items, "ssmTestNow").split("(")[1].rstrip(")"))
    assert 0 < count <= 5
    # Cancelled at once: the fake Windows side never starts anything.
    ss.act(ui, "screenSaver.test")
    wtools.wait(
        ui,
        ss.TITLE,
        lambda r: ss.text_of(r, "ssmTestNow") == "Test now",
        "Test now again",
    )


def test_window_wait_for_devices_box(ui: Ui) -> None:
    items = ss.open_window(ui)
    assert ss.text_of(items, "ssmDevicesWait") == "10 s"
    ss.type_keys(ui, "ssmDevicesWait", "25")
    assert ss.text_of(ss.rows(ui), "ssmDevicesWait") == "25 s"
    items = ss.reopen(ui)
    assert ss.text_of(items, "ssmDevicesWait") == "25 s"


def _wake_on_a_keyboard(ui: Ui) -> None:
    """Python's mode holds "no wake device" until one keyboard or mouse is
    ticked on the Wake PC tab (`_hold`: `_wake` empty), before any other
    hold but a locked PC: plug one fake keyboard (`test.plug_keyboard`) and
    tick it."""
    ui.program.call("test.plug_keyboard", name="Logitech G815", kinds="keyboard")
    ss.open_window(ui)
    ss.open_tab(ui, "ssmTabWake")
    wtools.wait(ui, ss.TITLE, lambda r: ss.has(r, "ssmWakeSelect"), "the keyboard row")
    ss.act(ui, "screenSaver.wake.select", row="Logitech G815", on=True)
    ss.open_tab(ui, "ssmTabSettings")


@pytest.mark.xfail(
    reason="J3 (LISTEN-TRAY): the countdown rows and the two problem lines "
    "need a mode that listens (test mode's listener never does: the rows "
    "read 'Screen Saver Mode can't listen to the keyboard and mouse'); "
    "the hold row part "
    "is test_a_hold_waits_and_the_hold_row_names_it. A display request names no program "
    "for a display request, so test.set_windows has no "
    "display_request_program (SSM-LIST 2026-12-12)",
    strict=True,
)
def test_window_status_texts(ui: Ui) -> None:
    ss.fake_windows(
        ui,
        screen_saver_path="C:\\Windows\\System32\\Mystify.scr",
        screen_saver_wait_s=120,
        display_off_wait_s=300,
    )
    _wake_on_a_keyboard(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    ui.program.call("test.step_clock", ms=161_000)
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: "2 min 41 s" in ss.text_of(r, "ssmStatusValue_1"),
        "the idle time",
    )
    assert "1 min 20 s" in ss.text_of(items, "ssmStatusValue_3")
    assert "3 min 20 s" in ss.text_of(items, "ssmStatusValue_4")
    # No screen saver chosen, Windows never turns the display off.
    ss.fake_windows(ui, screen_saver_path="", display_off_wait_s=0)
    items = ss.rows(ui)
    assert (
        ss.text_of(items, "ssmSaverProblem") == "No screen saver is chosen in Windows."
    )
    assert ss.text_of(items, "ssmOffProblem") == (
        "Windows never turns the display off. Type a time to use this timer."
    )


@pytest.mark.parametrize(
    ("reading", "words"),
    [
        (
            {"fullscreen_busy": True, "foreground_program": "StarCitizen.exe"},
            "full-screen program is in front (StarCitizen.exe)",
        ),
        ({"display_required": True}, "On hold: a program is keeping the display on"),
        ({"locked": True}, "the PC is locked"),
    ],
    ids=["s7_full_screen", "s15_display_flag", "s11_locked"],
)
def test_a_hold_waits_and_the_hold_row_names_it(
    ui: Ui, reading: dict, words: str
) -> None:
    ss.fake_windows(ui, **reading)
    _wake_on_a_keyboard(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    # The mode ticks once a second of real time (the test clock only moves
    # the idle time): wait for the first tick that sees the hold.
    ss.settle(ui, lambda s: s["hold"] != "", "the hold")
    wtools.wait(
        ui,
        ss.TITLE,
        lambda r: words.lower() in ss.text_of(r, "ssmStatusValue_6").lower(),
        f"the hold row to say '{words}'",
    )
    assert ss.mode(ui)["hold"] != ""


@pytest.mark.xfail(
    reason="J3: the timers firing once per idle period, in order, and the "
    "wake count while the displays are kept off need a listening mode, test "
    "idle input and test.set_windows (W7, W12)",
    strict=True,
)
def test_the_two_timers_fire_in_order_each_once_and_wakes_are_counted(ui: Ui) -> None:
    ss.fake_windows(
        ui,
        screen_saver_path="C:\\Windows\\System32\\Mystify.scr",
        screen_saver_wait_s=120,
        display_off_wait_s=300,
    )
    ss.open_window(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    ui.program.call("test.step_clock", ms=125_000)
    assert ss.mode(ui)["saver_fired"] is True
    assert ss.mode(ui)["off_fired"] is False
    ui.program.call("test.step_clock", ms=180_000)
    assert ss.mode(ui)["off_fired"] is True
    ui.program.call("test.display_on_report")
    assert "Windows turned the displays back on" in ss.text_of(
        ss.rows(ui), "ssmStatusValue_5"
    )


def test_the_window_logs_no_qml_warnings(program: Program, ui: Ui) -> None:
    ss.open_window(ui)
    for tab in ("ssmTabDevices", "ssmTabWake", "ssmTabSettings"):
        ss.open_tab(ui, tab)
    ss.close_window(ui)
    log = program.output(200_000)
    assert [
        ln for ln in log.splitlines() if ".qml" in ln and "WindowScreenSaver" in ln
    ] == []


# Tabs and sections (S12, S13, S17, S28) ------------------------------------


def test_window_s28_header_and_tab_bar_on_every_tab(ui: Ui) -> None:
    """The switch, Test now and the description stay on top; the bar below
    them is full width in three equal parts, the open tab filled."""
    ss.open_window(ui)
    headers = []
    bars = []
    for tab in ("ssmTabSettings", "ssmTabDevices", "ssmTabWake"):
        items = ss.open_tab(ui, tab)
        width = wtools.geometry(ui, ss.TITLE)["width"]
        bar = ss.get(items, "ssmTabs")
        assert bar["x"] == 0 and bar["width"] == width
        header = {
            n: ss.get(items, n) for n in ("ssmEnabled", "ssmTestNow", "ssmDescription")
        }
        for name, row in header.items():
            assert row["y"] + row["height"] <= bar["y"], (tab, name)
        tabs = [
            ss.get(items, n) for n in ("ssmTabSettings", "ssmTabDevices", "ssmTabWake")
        ]
        widths = [t["width"] for t in tabs]
        xs = [t["x"] for t in tabs]
        assert max(widths) - min(widths) <= 1 and sum(widths) >= width - 2
        assert xs == sorted(xs) and xs[0] == 0
        assert [bool(t.get("checked")) for t in tabs].count(True) == 1
        headers.append(
            {n: (r["x"], r["y"], r["width"], r["height"]) for n, r in header.items()}
        )
        bars.append((bar["x"], bar["y"], bar["width"], bar["height"]))
    # Nothing above the pages moves from tab to tab.
    assert headers[0] == headers[1] == headers[2]
    assert bars[0] == bars[1] == bars[2]


def test_window_settings_devices_is_one_line_and_opens_the_tab(ui: Ui) -> None:
    """S12: the counts and Open Devices; the list is on the Devices tab."""
    items = ss.open_window(ui)
    assert ss.text_of(items, "ssmDevicesSummary") == "No devices yet"
    assert ss.has(items, "ssmOpenDevices")
    ss.act(ui, "screenSaver.devices.show")
    wtools.wait(
        ui,
        ss.TITLE,
        lambda r: ss.checked(r, "ssmTabDevices"),
        "the Devices tab after Open Devices",
    )


def test_window_devices_tab_texts(ui: Ui) -> None:
    ss.open_window(ui)
    items = ss.open_tab(ui, "ssmTabDevices")
    assert ss.text_of(items, "ssmDevicesHeading") == "Devices that never go quiet"
    assert ss.text_of(items, "ssmDevicesDescription") == (
        "The program switches off Automatic devices while the displays are off. "
        "Manual devices stay on the list and it leaves them alone."
    )
    assert ss.text_of(items, "ssmRefreshDevices") == "Refresh Devices"
    # The Refresh button is on this page, not on the Settings tab.
    assert not ss.has(ss.open_tab(ui, "ssmTabSettings"), "ssmRefreshDevices")


def test_window_devices_tab_columns_rows_choices_and_remove(ui: Ui) -> None:
    ss.fake_scans(
        ui,
        devices=[
            {"name": "PD200X Microphone (buttons)", "rate": 18},
            {"name": "VKBSim NXT SEM THQ FSM.GA", "rate": 13},
            {"name": "vJoy Device", "rate": 0, "virtual": True},
            {"name": "A very long device name " * 4, "rate": 2},
        ],
    )
    ss.open_window(ui)
    items = ss.open_tab(ui, "ssmTabDevices")
    ss.act(ui, "screenSaver.devices.refresh")
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: len([i for i in r if i.get("name") == "ssmDeviceRow"]) == 4,
        "four device rows",
    )
    # The header row's labels have no names: the texts inside its box, left
    # to right.
    box = ss.get(items, "ssmDeviceHeader")
    header = [
        str(i.get("text"))
        for i in sorted(items, key=lambda i: i.get("x", 0))
        if i.get("text")
        and i.get("name") != "ssmDeviceHeader"
        and box["y"] <= i["y"]
        and i["y"] + i["height"] <= box["y"] + box["height"]
        and box["x"] <= i["x"]
        and i["x"] + i["width"] <= box["x"] + box["width"]
    ]
    assert ["Device", "Reports per second", "Automatic", "Manual", "Remove"] == header
    names = [t for t in wtools.named_all(items, "ssmDeviceName")]
    assert len(names) == 4
    assert len(wtools.named_all(items, "ssmDeviceVirtual")) == 1
    # One choice per row: Manual on the first row clears its Automatic.
    ss.act(
        ui,
        "screenSaver.device.choose",
        row="PD200X Microphone (buttons)",
        choice="manual",
    )
    # The summary line is on the Settings tab (virtual devices don't count).
    settings = ss.open_tab(ui, "ssmTabSettings")
    assert ss.text_of(settings, "ssmDevicesSummary") == "2 automatic · 1 manual"
    ss.open_tab(ui, "ssmTabDevices")
    # Remove forgets the row.
    ss.act(ui, "screenSaver.device.remove", row="PD200X Microphone (buttons)")
    rows_now = [i for i in ss.rows(ui) if i.get("name") == "ssmDeviceRow"]
    assert len(rows_now) == 3


@pytest.mark.xfail(
    reason="the fake scan answers at once, so the 'Checking… (4 s)' text of "
    "4 s scan is never seen (test.set_scans has no scan duration; "
    "the rows after the scan are right)",
    strict=False,
)
def test_window_refresh_devices(ui: Ui) -> None:
    ss.fake_scans(
        ui,
        devices=[
            {"name": "PD200X Microphone (buttons)", "rate": 18},
            {"name": "VKBSim NXT SEM THQ FSM.GA", "rate": 13},
        ],
    )
    ss.open_window(ui)
    ss.open_tab(ui, "ssmTabDevices")
    ss.act(ui, "screenSaver.devices.refresh")
    busy = ss.rows(ui)
    assert ss.text_of(busy, "ssmRefreshDevices") == "Checking… (4 s)"
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: ss.text_of(r, "ssmRefreshDevices") == "Refresh Devices",
        "the scan to finish",
    )
    assert [
        ss.text_of([i], "ssmDeviceName")
        for i in items
        if i.get("name") == "ssmDeviceName"
    ] == [
        "PD200X Microphone (buttons)",
        "VKBSim NXT SEM THQ FSM.GA",
    ]


def test_window_three_sections_stacked_each_with_its_button(ui: Ui) -> None:
    """Contract-3: Devices, Programs, System, stacked; each section holds its
    own button and texts; Devices' list is on its own tab (S12)."""
    items = ss.open_window(ui)
    sections = [
        ss.get(items, n)
        for n in ("ssmSectionDevices", "ssmSectionPrograms", "ssmSectionSystem")
    ]
    assert [s["y"] for s in sections] == sorted(s["y"] for s in sections)
    assert all(
        a["y"] + a["height"] <= b["y"]
        for a, b in zip(sections, sections[1:], strict=False)
    )

    def inside(name: str, section: dict) -> bool:
        item = ss.get(items, name)
        return (
            section["x"] <= item["x"]
            and item["x"] + item["width"] <= section["x"] + section["width"]
            and section["y"] <= item["y"]
            and item["y"] + item["height"] <= section["y"] + section["height"] + 1
        )

    devices, programs, system = sections
    assert inside("ssmOpenDevices", devices) and inside("ssmDevicesSummary", devices)
    assert inside("ssmRefreshPrograms", programs) and inside("ssmRefreshSystem", system)
    texts = [str(i.get("text", "")) for i in items]
    assert ss.text_of(items, "ssmRefreshPrograms") == "🛡 Refresh Programs"
    assert ss.text_of(items, "ssmRefreshSystem") == "🛡 Refresh System"
    assert (
        "These programs keep the display on, which holds Screen Saver Mode off "
        "until they stop. This needs administrator rights."
    ) in texts
    assert (
        "These programs, drivers and services keep the PC awake. They stop "
        "sleep, not the screens. This needs administrator rights."
    ) in texts
    # Devices' own list and its Refresh button are on the Devices tab.
    assert not ss.has(items, "ssmRefreshDevices") and not ss.has(items, "ssmDeviceList")


def test_window_refresh_programs_and_system_and_the_ignore_switch(ui: Ui) -> None:
    ss.fake_scans(
        ui,
        requests=[
            {
                "name": "RustDesk.exe",
                "kind": "PROCESS",
                "display": True,
                "system": True,
            },
            {
                "name": "chrome.exe",
                "kind": "PROCESS",
                "display": True,
                "detail": "a video is playing",
                "ignored": True,
            },
            {
                "name": "claude.exe",
                "kind": "PROCESS",
                "system": True,
                "detail": "Electron",
            },
            {
                "name": "USB Audio 2.0",
                "kind": "DRIVER",
                "system": True,
                "detail": "An audio stream is currently in use.",
            },
        ],
        set_ignored="refused",
    )
    ss.open_window(ui)
    ss.act(ui, "screenSaver.programs.refresh")
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: len(wtools.named_all(r, "ssmProgramName")) == 2,
        "the two Programs rows",
    )
    names = [str(i.get("text")) for i in items if i.get("name") == "ssmProgramName"]
    assert names == ["RustDesk.exe", "chrome.exe"]
    assert not any(
        i.get("name") == "ssmProgramName" and i.get("text") == "claude.exe"
        for i in items
    )
    # Every row has the switch: the first row's (RustDesk.exe).
    ss.act(ui, "screenSaver.ignore", row="RustDesk.exe", on=True)
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: (
            ss.text_of(r, "ssmProgramsMessage")
            == "Windows didn't get administrator permission. "
            "Try again and choose Yes when Windows asks."
        ),
        "the refusal message",
    )
    ss.fake_scans(ui, set_ignored="accepted")
    ss.act(ui, "screenSaver.ignore", row="RustDesk.exe", on=True)
    wtools.wait(
        ui,
        ss.TITLE,
        lambda r: (
            ss.text_of(r, "ssmProgramsMessage")
            == "RustDesk.exe is ignored: it no longer keeps the display on."
        ),
        "the accepted message",
    )
    ss.act(ui, "screenSaver.system.refresh")
    items = wtools.wait(
        ui,
        ss.TITLE,
        lambda r: (
            "(driver)"
            in [str(i.get("text")) for i in r if i.get("name") == "ssmProgramKind"]
        ),
        "the System list's driver row",
    )
    assert "(driver)" in [
        str(i.get("text")) for i in items if i.get("name") == "ssmProgramKind"
    ]


def test_window_helper_message_and_try_again_in_devices(ui: Ui) -> None:
    ss.fake_scans(
        ui,
        helper="refused",
        remembered=[{"id": "HID\\VID_1&PID_2\\1", "mode": "automatic"}],
    )
    ss.open_window(ui)
    ss.act(ui, "screenSaver.enable", on=True)
    ss.open_tab(ui, "ssmTabDevices")
    # The helper's start is asked on a thread (refused at once in test mode).
    items = wtools.wait(
        ui, ss.TITLE, lambda r: ss.has(r, "ssmHelperMessage"), "the helper message"
    )
    # The reason follows the first sentence (here test mode's own).
    assert ss.text_of(items, "ssmHelperMessage").startswith(
        "Devices can't be disabled: the helper isn't running"
    )
    assert ss.text_of(items, "ssmHelperTryAgain") == "Try again"
    ss.act(ui, "screenSaver.helper.tryAgain")
    assert not ss.has(ss.rows(ui), "ssmHelperMessage")


# Wake PC (S28-S31, S33) ----------------------------------------------------


def test_window_s28_three_tabs_and_the_wake_pc_list(ui: Ui) -> None:
    items = ss.open_window(ui)
    assert [
        ss.text_of(items, n) for n in ("ssmTabSettings", "ssmTabDevices", "ssmTabWake")
    ] == [
        "Settings",
        "Devices",
        "Wake PC",
    ]
    assert ss.checked(items, "ssmTabSettings") and not ss.has(items, "ssmWakeHeading")
    # Settings holds what it always did.
    assert ss.has(items, "ssmStatusGrid") and ss.has(items, "ssmSectionDevices")
    items = ss.open_tab(ui, "ssmTabWake")
    assert ss.text_of(items, "ssmWakeHeading") == "Allow this device to wake the PC"
    assert ss.text_of(items, "ssmWakeProgramsNote") == (
        "Input sent by programs, such as RustDesk or remote desktop, always counts."
    )
    # Nothing of Settings shows on this tab, the header stays.
    assert not ss.has(items, "ssmStatusGrid") and ss.has(items, "ssmEnabled")
    items = ss.open_tab(ui, "ssmTabSettings")
    assert ss.has(items, "ssmStatusGrid")


@pytest.mark.xfail(
    reason="SSM-LIST 2026-12-12: test.plug_keyboard exists now; still needs "
    "test.send_wake_press (a press or movement from a fake keyboard) and the "
    "stepped QML timer for the 2 s highlight (W7, W12)",
    strict=True,
)
def test_window_s30_s33_a_press_ticks_movement_lights_and_the_highlight_fades(
    ui: Ui,
) -> None:
    ui.program.call("test.plug_keyboard", name="Logitech G815", kinds="keyboard")
    ui.program.call(
        "test.plug_keyboard", name="Steam Controller", kinds="keyboard, mouse"
    )
    ss.open_window(ui)
    items = ss.open_tab(ui, "ssmTabWake")
    names = [str(i.get("text")) for i in items if i.get("name") == "ssmWakeName"]
    assert names == ["Logitech G815", "Steam Controller"]
    assert not any(i.get("checked") for i in items if i.get("name") == "ssmWakeSelect")
    ui.program.call("test.send_wake_press", device="Logitech G815")
    items = ss.rows(ui)
    notes = [str(i.get("text")) for i in items if i.get("name") == "ssmWakeNote"]
    assert notes[0] == "selected when you pressed a key · in use now"
    ui.program.call("test.step_clock", ms=2100)
    notes = [str(i.get("text")) for i in ss.rows(ui) if i.get("name") == "ssmWakeNote"]
    assert notes[0] == "selected when you pressed a key"


def test_window_settings_stay_after_closing_with_escape(ui: Ui) -> None:
    """Escape closes the window (the window's own EscapeCloses) and its
    switch and boxes come back as they were left."""
    ss.open_window(ui)
    ss.act(ui, "screenSaver.off.enable", on=False)
    ss.close_window(ui)
    items = ss.open_window(ui)
    assert not ss.checked(items, "ssmOffOn")
