# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from gremlin.config import Configuration
from gremlin.types import PropertyType

SECTION = "ui"
GROUP = "general"
NAME = "input-highlight-speed"
SPEEDS = ("Slow", "Medium", "Fast")
DEFAULT = "Slow"


def normalize_speed(value: object) -> str:
    text = str(value or DEFAULT).strip().title()
    if text not in SPEEDS:
        return DEFAULT
    return text


def ensure_registered() -> None:
    cfg = Configuration()
    if not cfg.exists(SECTION, GROUP, NAME):
        cfg.register(
            SECTION,
            GROUP,
            NAME,
            PropertyType.String,
            DEFAULT,
            "How quickly the UI jumps to an input that was used.",
            {},
            False,
        )
    else:
        cfg.register(
            SECTION,
            GROUP,
            NAME,
            PropertyType.String,
            cfg.value(SECTION, GROUP, NAME),
            "How quickly the UI jumps to an input that was used.",
            {},
            False,
        )


def saved_speed() -> str:
    cfg = Configuration()
    if cfg.exists(SECTION, GROUP, NAME):
        return normalize_speed(cfg.value(SECTION, GROUP, NAME))
    return DEFAULT


def set_speed(value: object) -> None:
    """Saves the speed. The Rust HighlightSpeedModel (native/crates/ui) calls
    this through rust_install."""
    ensure_registered()
    speed = normalize_speed(value)
    if speed != saved_speed():
        Configuration().set(SECTION, GROUP, NAME, speed)


ensure_registered()
