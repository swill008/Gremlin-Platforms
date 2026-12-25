# Picture-compare shots. NOT RUN YET. Run with run_picture_compare.sh (see README.md).
# Outside the repo; imports the repo's own parity_ui rig. Test mode, off-screen, temp USERPROFILE
# (Program makes it), no real devices. Elite part: one rig (fake Elite folder + real keybinds fixture).
# Generic part: one program, each default-state window opened by its menu command id.
import os
import shutil
import time
from pathlib import Path

import pytest
from parity_ui import wtools
from parity_ui.conftest import program, ui  # noqa: F401  (fixtures for the generic part)
from parity_ui.harness import has_text, named, texts
from parity_ui.test_elite_accepted_unbound import (  # noqa: F401
    ACCEPT, accepted_section, filter_on, forget_all, ready, unbound_rows,
)
from parity_ui.test_elite_keep_both import tab_count
from parity_ui.test_elite_keybinds_menu import (
    IMPORT, close_menus, combo, ensure_imported, imported_row, right_click_row,
)
from parity_ui.test_elite_keybinds_properties import close_box, open_box, reopen
from parity_ui.test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW, click_tab, open_real_general, rig,
)
from parity_ui.test_elite_report_banner import fresh, grey, yellow
from parity_ui import pack_helpers as ph
from parity_ui.test_plugins_window import FIXTURES, press_popup_open, press_stick_button, wait_until

OUT = Path(os.environ.get("PICCMP_OUT", "E:/RustBuild/tmp/piccmp-run"))
W, H = int(os.environ.get("PICCMP_W", "2000")), int(os.environ.get("PICCMP_H", "1200"))


def shot(rig, name, resize=True):
    OUT.mkdir(parents=True, exist_ok=True)
    if resize:
        wtools.resize(rig.ui, ELITE_WINDOW, W, H)
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    rig.ui.screenshot(ELITE_WINDOW, str(OUT / name))


# ---- Elite window: the nine shots of 2026-12-20 (picture = audits/2026-12-20-missing-devices/mockups) ----

def test_01_top_missing_hardware(rig):
    open_real_general(rig)
    shot(rig, "PICCMP-01-top-missing-hardware.png")


def test_02_missing_details(rig):
    open_real_general(rig)
    rig.wait(ELITE_WINDOW, lambda i: any("vJoy 2" in str(x.get("text", "")) for x in i), "the missing vJoy 2 line")
    rig.ui.press(ELITE_WINDOW, "eliteMissingDetails")
    rig.wait(ELITE_WINDOW, lambda i: wtools.named_all(i, "eliteShowInHardware_0"), "Show in Hardware")
    shot(rig, "PICCMP-02-missing-details.png")
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")


def close_missing(rig):
    """The Missing devices box (a modal dialog) can be left open by an earlier test: close it."""
    if named(rig.read(ELITE_WINDOW), "eliteMissingClose") is not None:
        rig.ui.press(ELITE_WINDOW, "eliteMissingClose")
        rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteMissingClose") is None, "the Missing devices box closed")


def to_top(rig):
    """Close a left-over Missing devices box and scroll the page back to its top (the banners)."""
    close_missing(rig)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=-20000)
    time.sleep(0.5)


def test_03_hardware_vjoy_order(rig):
    open_real_general(rig)
    close_missing(rig)
    # The open profile sends Test Stick button 8 to vJoy device 1 and button 7 to vJoy device 2; Check on
    # each vJoy row with its button confirms both, and the last reply is "...sends to vJoy device 2, as the order says."
    xml = ph.profile_xml([(8, "Default", "vjoy", 1), (7, "Default", "vjoy", 1)])
    # button 7's map-to-vjoy action is the last one: give it device 2
    head, tail = xml.rsplit("<name>vjoy-device-id</name><value>1</value>", 1)
    xml = head + "<name>vjoy-device-id</name><value>2</value>" + tail
    prof = rig.base / "piccmp-vjoy2.xml"
    prof.write_text(xml, encoding="utf-8")
    rig.program.call("profile.load", path=str(prof))
    try:
        rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteCheck_1") is not None, "the vJoy rows with Check")
        for row, button in ((0, 8), (1, 7)):
            rig.ui.press(ELITE_WINDOW, f"eliteCheck_{row}")
            rig.wait(ELITE_WINDOW, lambda i: press_popup_open(i), "the Press a control popup")
            press_stick_button(rig, button)
            time.sleep(1.5)
        shot(rig, "PICCMP-03-hardware-vjoy-order.png")
    finally:
        rig.program.call("profile.load", path=str(rig.profile))


def test_04_keybinds_properties(rig):
    ensure_imported(rig)          # one import only: the menu module's, shared with 05
    open_box(rig)
    shot(rig, "PICCMP-04-keybinds-properties.png")
    close_box(rig)


def test_05_keybinds_menu(rig):
    ensure_imported(rig)
    reopen(rig)
    right_click_row(rig, imported_row(rig))
    shot(rig, "PICCMP-05-keybinds-menu.png")
    close_menus(rig)


def test_06_conflicts(rig):
    open_real_general(rig)
    click_tab(rig, "Conflicts")
    shot(rig, "PICCMP-06-conflicts.png")


def test_07_accepted_two_sections(rig):
    # steps of test_an_accepted_unbound_tab_screenshot, at our size
    ready(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, W, H)
    filter_on(rig)
    wait_until("rows", lambda: bool(unbound_rows(rig)))
    names = [n for _, n in unbound_rows(rig)][:3]
    filter_on(rig, False)
    for n in names:
        rig.program.call("action.run", window=ELITE_WINDOW, action=ACCEPT, args={"row": n})
    wait_until("accepted", lambda: tab_count(rig, "Accepted") == len(names))
    accepted_section(rig)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=420)
    shot(rig, "PICCMP-07-accepted-two-sections.png", resize=False)
    forget_all(rig)


def test_08_report_yellow(rig):
    fresh(rig, "231D0191")
    rig.wait(ELITE_WINDOW, yellow, "the yellow report line")
    to_top(rig)
    shot(rig, "PICCMP-08-report-yellow.png")


def test_09_report_grey(rig):
    fresh(rig, "231D0192")
    rig.wait(ELITE_WINDOW, yellow, "the yellow report line")
    rig.ui.press(ELITE_WINDOW, "eliteReportDismiss")
    rig.wait(ELITE_WINDOW, grey, "the grey report line")
    to_top(rig)
    shot(rig, "PICCMP-09-report-grey.png")


def test_11_command_list_columns(rig):
    # picture PG2-1 (g2-1-columns): the command list with Keyboard / Controller columns
    open_real_general(rig)
    wtools.resize(rig.ui, ELITE_WINDOW, W, H)
    rig.ui.call("window.scroll", window=ELITE_WINDOW, item="elitePage", by=500)
    shot(rig, "PICCMP-11-command-list-columns.png", resize=False)


def test_10_imported_their_hardware(rig):
    # Last of the Elite shots (it adds one more imported keybinds). Pictures P6 theirs-vs-mine and P6c
    # swap-in-main-window: imported keybinds whose file has a stick (a Warthog), so the Hardware section
    # (HardwareSection.qml, "Their hardware") shows the device -> my device drop-down.
    open_real_general(rig)
    folder = rig.base / "Downloads"
    folder.mkdir(exist_ok=True)
    path = folder / "Theirs.binds"
    shutil.copyfile(FIXTURES / "Custom.4.2.binds", path)
    rig.ui.act(ELITE_WINDOW, IMPORT, path=str(path))
    rig.wait(ELITE_WINDOW, lambda i: "(imported)" in combo(i), "the imported keybinds chosen")
    rig.wait(ELITE_WINDOW, lambda i: any(str(x.get("name", "")).startswith("eliteHardwareSwap_") for x in i),
             "a Hardware drop-down for their stick")
    to_top(rig)
    shot(rig, "PICCMP-10-imported-their-hardware.png")


# ---- Other windows in their default state (command ids = test_every_window_opens.WINDOW_COMMANDS) ----
# Shot file name: WIN-<command id>.png. Pictures for these are listed in picture_map.py (status "ready").

DEFAULT_WINDOWS = [
    "tools.deviceLibrary", "tools.history", "tools.hidhide", "tools.deviceInfo", "tools.calibration",
    "tools.manageModes", "tools.search", "tools.devicePack", "debug.liveLog", "plugins.window",
    "tools.vjoyViewer", "tools.options", "tools.configureInput",
    "tools.configureOutput", "help.diagnostics",
]


@pytest.mark.parametrize("command", DEFAULT_WINDOWS)
def test_default_window(program, ui, command):  # noqa: F811
    before = set(ui.shown_titles())
    program.call("window.open", id=command)
    wait_until("a new window for " + command, lambda: bool(set(ui.shown_titles()) - before))
    title = sorted(set(ui.shown_titles()) - before)[0]
    try:
        wtools.resize(ui, title, W, H)
    except Exception:  # a fixed-size dialog: shot at its own size
        pass
    time.sleep(1.0)
    OUT.mkdir(parents=True, exist_ok=True)
    ui.screenshot(title, str(OUT / f"WIN-{command}.png"))
