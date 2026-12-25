"""To-do 226 pictures: Home with the Xbox card selected, and the Xbox Setup window."""

import time
from pathlib import Path

from parity_ui import wtools
from parity_ui import card_helpers as ch
from parity_ui.conftest import program, ui  # noqa: F401
from parity_ui.test_plugins_window import wait_until

OUT = Path("E:/RustBuild/tmp/piccmp-run")


def test_xbox_selected_then_xbox_setup(program, ui):  # noqa: F811
    main = ch.main_title(program)
    program.call("command.run", id="view.home")
    ch.wait_card(ui, program, "Xbox 360 Controller")
    ui.act(main, "home.card.select", row="Xbox 360 Controller")
    wtools.resize(ui, main, 1600, 900)
    time.sleep(1.0)
    OUT.mkdir(parents=True, exist_ok=True)
    ui.screenshot(main, str(OUT / "X226-1-home-xbox-selected.png"))
    before = set(ui.shown_titles())
    program.call("window.open", id="tools.xboxSetup")
    wait_until("the Xbox Setup window", lambda: bool(set(ui.shown_titles()) - before))
    title = sorted(set(ui.shown_titles()) - before)[0]
    time.sleep(1.0)
    ui.screenshot(title, str(OUT / "X226-2-xbox-setup.png"))
