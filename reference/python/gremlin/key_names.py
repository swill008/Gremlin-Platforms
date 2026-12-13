# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""A key's name and its profile code, from a key id (scan code, extended in
bit 16). Pure functions, shared by the Keyboard page and Device Pack."""

from __future__ import annotations

from gremlin import keyboard


def key_name(code: tuple) -> str:
    """The key's name ("A", "Left Shift"); its scan code when unknown."""
    try:
        return str(keyboard.key_from_code(*code).name)
    except Exception:  # noqa: BLE001 - an unknown code still lists
        return f"Key {code[0]}"


def key_code(ident: int) -> tuple:
    """The profile's key ((scan code, extended)) of a key id."""
    return (ident & 0xFFFF, bool(ident & 0x10000))
