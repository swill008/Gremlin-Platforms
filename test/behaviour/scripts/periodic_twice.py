# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: two periodic functions with the same name. The
registry keys on the name, so the later one (5 s) replaces the earlier one (0.5 s):
only the later runs (vJoy 1 button 16); the earlier one (button 15) never does."""

from gremlin import user_script


@user_script.periodic(0.5)
def tick(vjoy: object) -> None:
    """Replaced by the later function of the same name."""
    vjoy[1].button(15).is_pressed = True


@user_script.periodic(5.0)
def tick(vjoy: object) -> None:  # noqa: F811
    """The one that stays."""
    vjoy[1].button(16).is_pressed = True
