# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import rust_modules  # pyright: ignore[reportMissingImports]  (test/)

from gremlin.signal import signal
from gremlin.ui import module_model


def test_home_cards_follow_sizes_reset_elsewhere() -> None:
    # Options > Reset all card sizes runs on its own model copy; the Home model
    # must notice the saved sizes changed and refresh its cards.
    module_model._set_sizes({"vjoy_1": (300, 400)})
    home = rust_modules.ModuleListModel()
    told: list[int] = []
    home.panesChanged.connect(lambda: told.append(1))
    module_model._set_sizes({})
    signal.configChanged.emit()
    assert told == [1]


def test_unrelated_config_changes_do_not_refresh_cards() -> None:
    module_model._set_sizes({"vjoy_1": (300, 400)})
    home = rust_modules.ModuleListModel()
    told: list[int] = []
    home.panesChanged.connect(lambda: told.append(1))
    signal.configChanged.emit()
    assert told == []
    module_model._set_sizes({})
