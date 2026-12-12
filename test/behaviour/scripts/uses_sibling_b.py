# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: a periodic callback imports a module that sits in
another script's folder (on sys.path for the Run) and shows it on vJoy 1 button 17
(button 18 shows that the callback ran at all)."""

from gremlin import user_script


@user_script.periodic(0.5)
def tick(vjoy: object) -> None:
    """Imports the sibling module of the other script's folder."""
    vjoy[1].button(18).is_pressed = True  # shows the callback ran
    import helper_mod_b  # noqa: PLC0415

    vjoy[1].button(17).is_pressed = helper_mod_b.VALUE == 1
