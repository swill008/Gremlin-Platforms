"""Xbox output switch: the real windows of the new build, to compare with the approved pictures."""

import time
from pathlib import Path

from parity_ui import card_helpers as ch
from parity_ui import wtools
from parity_ui.conftest import program, ui  # noqa: F401
from parity_ui.test_plugins_window import wait_until

OUT = Path("E:/RustBuild/tmp/piccmp-run")
TITLE = "Xbox Setup"


def _open_setup(program, ui):
    before = set(ui.shown_titles())
    program.call("window.open", id="tools.xboxSetup")
    wait_until("Xbox Setup", lambda: TITLE in ui.shown_titles() or bool(set(ui.shown_titles()) - before))
    time.sleep(0.8)


def test_xbox_output_switch_pictures(program, ui):  # noqa: F811
    OUT.mkdir(parents=True, exist_ok=True)
    main = ch.main_title(program)
    _open_setup(program, ui)
    ui.screenshot(TITLE, str(OUT / "XNEW-1-setup-on.png"))
    ui.act(TITLE, "xboxSetup.output", on=False)
    time.sleep(0.8)
    ui.screenshot(TITLE, str(OUT / "XNEW-2-setup-off.png"))
    ui.act(TITLE, "xboxSetup.ok", output=False)
    wait_until("Xbox Setup closed", lambda: TITLE not in ui.shown_titles())
    pads = program.call("xbox.pads")
    print("xbox.pads after OK:", pads)
    program.call("command.run", id="view.home")
    ch.wait_card(ui, program, "Xbox 360 Controller")
    wtools.resize(ui, main, 1600, 900)
    time.sleep(1.5)
    ui.screenshot(main, str(OUT / "XNEW-3-home-card-off.png"))
    ui.act(main, "home.card.outputView", row="Xbox 360 Controller")
    time.sleep(1.5)
    ui.screenshot(main, str(OUT / "XNEW-4-output-view-off.png"))
    # back on, so the next run starts the same way
    program.call("command.run", id="view.home")
    _open_setup(program, ui)
    ui.act(TITLE, "xboxSetup.ok", output=True)
