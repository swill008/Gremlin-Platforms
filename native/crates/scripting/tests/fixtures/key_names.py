# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: key names are resolved when the decorator is applied."""

from gremlin.user_script import keyboard


@keyboard("F 1", "Default")
def on_f1(event: object) -> None:
    """A built-in key, named with a space."""


@keyboard("a", "Combat")
def on_a(event: object) -> None:
    """A key found through the layout."""
