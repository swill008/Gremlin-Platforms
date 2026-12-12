# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""User script of test_scripts.py: a periodic callback writes vJoy 1's third axis by its
place in the axis list (linear_index), and tries a place the device doesn't have."""

from gremlin import user_script


@user_script.periodic(0.5)
def tick(vjoy: object) -> None:
    """Axis 3 of vJoy 1 to 0.5; place 99 has no axis, so nothing moves."""
    vjoy[1].axis(linear_index=3).value = 0.5
    vjoy[1].axis(linear_index=99).value = -1.0
