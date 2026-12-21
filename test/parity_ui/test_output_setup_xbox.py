"""Tools > Device Setup > Output Module Setup with the Xbox card selected.

The Xbox 360 Controller has no Module Setup (03 S39); with its card selected,
the menu item opens Xbox Setup, the card's own setup (03 S38b,
D-03-OUTPUT-SETUP-XBOX). Before 2026-12-21 it opened nothing and said nothing.
"""

from __future__ import annotations

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from .harness import Ui
from .test_edit_unplugged import base  # noqa: F401  (base is a fixture)
from .test_every_window_opens import open_by_command, shown


def test_output_module_setup_on_the_xbox_card_opens_xbox_setup(
    program: Program, ui: Ui
) -> None:
    main = ch.main_title(program)
    ui.call("action.list", window=main, page="home")
    ui.act(main, "home.card.select", row="Xbox 360 Controller")
    title = open_by_command(program, ui, "tools.configureOutput", shown(ui))
    assert title == "Xbox Setup", f"opened {title!r}, expected 'Xbox Setup'"
