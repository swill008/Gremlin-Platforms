# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Test helper: the Rust WindowPlacement (Gremlin.Backend, native/crates/ui source
window_placement_model.rs) made the way a QML page makes it. `Placement()` has the
slots by their QML names (`listAppearance(page)`, `setClosePaneAfterOk(True)`...);
each call goes through QML like a page's, with the arguments as JSON literals."""

from __future__ import annotations

import json
from collections.abc import Callable

import rust_models  # pyright: ignore[reportMissingImports]  (test/)


class Placement:
    def __init__(self) -> None:
        self.made = rust_models.Made("WindowPlacement")

    def __getattr__(self, name: str) -> Callable[..., object]:
        def call(*args: object) -> object:
            code = f"m.{name}(" + ", ".join(json.dumps(a) for a in args) + ")"
            value = self.made.run(code)
            rust_models.settle(0)
            return value

        return call

    def deleteLater(self) -> None:  # noqa: N802 (a Qt name)
        self.made.m.deleteLater()
