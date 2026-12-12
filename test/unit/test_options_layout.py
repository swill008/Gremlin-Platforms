# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The main Options window shows every registered setting exactly once, in
its sidebar sections (stored keys unchanged); the Device Mapping Editor's settings are
only in its own window. The Add Action Menu list reorders an action among
its own kind and leaves every other action in its place."""

from __future__ import annotations

import sys

sys.path.append(".")

from unittest import mock

import rust_models  # pyright: ignore[reportMissingImports]  (test/)

from gremlin import config, settings_layout


def test_every_setting_shows_once_and_device_mapping_editor_is_apart() -> None:
    layout = settings_layout.main_layout()
    titles = [title for title, _groups in layout]
    assert titles[:3] == ["General", "Interface", "Actions"]
    assert "Device Map" not in titles
    shown = [key for _t, groups in layout for _g, keys in groups for key in keys]
    assert len(shown) == len(set(shown))  # nothing twice
    assert not any(key[0] in settings_layout.OWN_WINDOW for key in shown)
    assert not any(key in settings_layout.HIDDEN for key in shown)
    expected = {
        key
        for key in settings_layout._shown_keys()
        if key[0] not in settings_layout.OWN_WINDOW
    }
    assert set(shown) == expected  # nothing left out
    # Every folder shows on the Folders page (History folder was in Other).
    for title, groups in layout:
        for _g, keys in groups:
            assert title == "Folders" or not [k for k in keys if k[1] == "files"]


def _rows(names: list[str]) -> list[list]:
    return [[name, True] for name in names]


def test_move_among_keeps_other_kinds_in_place() -> None:
    cfg = config.Configuration()
    key = ("action", "general", "action-priorities")
    old = [list(entry) for entry in cfg.value(*key)]
    start = ["Map to vJoy", "Macro", "Map to Mouse", "Tempo", "Map to Keyboard"]
    cfg.set(*key, _rows(start))
    model = rust_models.ordering_model()
    try:
        with mock.patch.object(cfg, "save"):
            # The "map" rows are 0, 2 and 4: move Map to Keyboard first.
            rust_models.run(model, "m.moveAmong([0, 2, 4], 4, 0)")
            names = [name for name, _ in cfg.value(*key)]
            assert names == [
                "Map to Keyboard", "Macro", "Map to vJoy", "Tempo", "Map to Mouse"
            ]
            rust_models.run(model, "m.setShown(1, false)")
            assert cfg.value(*key)[1] == ["Macro", False]
            rust_models.run(model, "m.resetDefaults()")
            names = [name for name, _ in cfg.value(*key)]
            assert names[:2] == ["Map to vJoy", "Macro"]
            assert all(shown for _n, shown in cfg.value(*key))
    finally:
        cfg.set(*key, old)


def test_history_settings_have_their_own_group() -> None:
    # Help says Options -> General -> History (they were under "Other").
    general = dict(dict(settings_layout.main_layout())["General"])
    keys = general.get("History", [])
    assert ("global", "history", "keep-days") in keys
    assert ("global", "history", "max-megabytes") in keys
    assert "Other" not in general or not [
        k for k in general["Other"] if k[1] == "history"
    ]
    assert settings_layout.entry_title("keep-days") == "Days to keep changes"
    assert settings_layout.entry_title("max-megabytes") == "Largest history file (MB)"
