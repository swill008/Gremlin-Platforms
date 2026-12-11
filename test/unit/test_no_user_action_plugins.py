# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The plugin manager loads exactly the built-in actions in action_plugins/
and nothing from a user plugin folder (Rust port decision 1a, 2026-12-11:
user action plugins dropped)."""

from __future__ import annotations

import importlib
import pathlib
import sys
import uuid

sys.path.append(".")

import pytest

from gremlin import config, plugin_manager, util

_PLUGIN = """
from PySide6 import QtCore
from gremlin.types import InputType


class {cls}Model(QtCore.QObject):
    pass


class {cls}Data:
    name = {name!r}
    tag = {name!r}
    model = {cls}Model
    properties = ()
    input_types = (InputType.JoystickButton,)

    @classmethod
    def can_create(cls):
        return True


create = {cls}Data
"""


def _built_in_tags() -> set[str]:
    root = pathlib.Path(util.resource_path("action_plugins"))
    tags: set[str] = set()
    for init in root.glob("*/__init__.py"):
        module = importlib.import_module(f"action_plugins.{init.parent.name}")
        if "create" in module.__dict__:
            tags.add(module.create.tag)
    return tags


def test_only_the_built_in_actions_load_and_a_user_folder_is_ignored(
    tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    registered: list[tuple[str, str]] = []

    def register(cls: type, uri: str, major: int, minor: int, name: str) -> int:
        registered.append((cls.__module__, name))
        return len(registered)

    monkeypatch.setattr(plugin_manager.QtQml, "qmlRegisterType", register)
    monkeypatch.setattr(sys, "path", list(sys.path))

    # A valid plugin, in the folder the old plugin-directory setting named.
    module = f"user_action_{uuid.uuid4().hex[:8]}"
    (tmp_path / module).mkdir()
    (tmp_path / module / "__init__.py").write_text(
        _PLUGIN.format(cls="UserAction", name=module), encoding="utf-8"
    )
    settings = type(config.Configuration())
    real_value = settings.value

    def value(self: object, *key: str) -> object:
        if key == ("global", "files", "plugin-directory"):
            return str(tmp_path)
        return real_value(self, *key)

    monkeypatch.setattr(settings, "value", value)

    # Not the shared manager: a fresh one through the real start-up path.
    manager = object.__new__(plugin_manager.PluginManager)
    plugin_manager.PluginManager.__init__(manager)

    built_in = _built_in_tags()
    assert set(manager.repository) == built_in
    assert all(
        action.__module__.startswith("action_plugins.")
        for action in manager.repository.values()
    )
    assert module not in sys.modules
    assert str(tmp_path) not in sys.path
    assert "UserActionModel" not in {name for _, name in registered}
    assert all(module not in mod for mod, _ in registered)
