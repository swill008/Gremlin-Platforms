# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: an unknown key name fails when the decorator is applied."""

from gremlin.user_script import keyboard


@keyboard("no such key", "Default")
def never(event: object) -> None:
    """Never registered."""
