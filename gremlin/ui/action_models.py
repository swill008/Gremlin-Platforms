# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Each action's editor model, by the action's tag, and its QML type.

The actions load in gremlin.plugin_manager, which imports no UI. The UI
registers their editors here at start (register_all, after the actions
loaded): an action's editor is `model = <ActionModel class>` in
action_plugins/<name>/model.py, found from the action's own package, so a new
action needs no entry here. An editor that is missing or can't be registered
stops start-up, as an action that can't load does (05 S1)."""

from __future__ import annotations

import importlib
import logging
import sys
from collections.abc import Iterable
from typing import TYPE_CHECKING

from PySide6 import QtQml

from gremlin import error
from gremlin.plugin_manager import PluginManager
from gremlin.ui.action_model import ActionModel
from gremlin.ui.rust_action_editors import RustModel
from gremlin.ui.unknown_action_model import UnknownActionModel
from gremlin.unknown_action import UnknownActionData

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData

# The QML module every action editor and its helper elements live in.
QML_MODULE = "Gremlin.ActionPlugins"

# An editor: a Python ActionModel class, or a Rust model (its QML type is in
# the Rust module, Gremlin.Backend).
Editor = type[ActionModel] | RustModel

_models: dict[str, Editor] = {}


def model_for(action: AbstractActionData) -> Editor:
    """The editor model class of an action. Looked up by its class's tag: an
    unknown action keeps the file's type as its own tag."""
    if not _models:
        register_all()
    tag = type(action).tag
    model = _models.get(tag)
    if model is None:
        raise error.GremlinError(f"The action '{tag}' has no editor")
    return model


def register_all(actions: Iterable[type[AbstractActionData]] | None = None) -> None:
    """Finds the editor of every loaded action (or of those given) and
    registers it with QML. Nothing is kept unless all of them register."""
    loaded = PluginManager().repository.values() if actions is None else actions
    found: dict[str, Editor] = {}
    for action in loaded:
        model = _find_model(action)
        if action.tag in _models and _models[action.tag] is model:
            continue
        found[action.tag] = _check(action, model, found)
    for model in found.values():
        if isinstance(model, RustModel):
            continue
        # The stubs say bytes; PySide6 6.11 accepts only str here.
        type_id = QtQml.qmlRegisterType(  # pyright: ignore[reportCallIssue]
            model, QML_MODULE, 1, 0, model.__name__  # pyright: ignore[reportArgumentType]
        )
        if type_id < 0:
            raise error.GremlinError(
                f"QML type '{model.__name__}' could not be registered"
            )
    _models.update(found)
    # Not a loaded action and no QML type: its editor is qml/UnknownAction.qml.
    _models.setdefault(UnknownActionData.tag, UnknownActionModel)
    for tag in found:
        logging.getLogger("system").debug(f"Editor registered: {tag}")


def _find_model(action: type[AbstractActionData]) -> object:
    """The `model` of model.py in the action's package. A package without
    one stops start-up."""
    module = sys.modules.get(action.__module__)
    package = getattr(module, "__package__", None) or action.__module__
    name = f"{package}.model"
    try:
        editor = importlib.import_module(name)
    except ModuleNotFoundError as e:
        if e.name != name:
            raise
        raise error.GremlinError(
            f"Action '{getattr(action, 'name', action)}' has no editor ({name})"
        ) from e
    return getattr(editor, "model", None)


def _check(
    action: type[AbstractActionData],
    model: object,
    found: dict[str, Editor],
) -> Editor:
    """Refuses an editor that isn't one, or whose QML type another uses."""
    name = getattr(action, "name", action)
    editor: Editor
    if isinstance(model, RustModel):
        editor = model
    elif isinstance(model, type) and issubclass(model, ActionModel):
        editor = model
    else:
        raise error.GremlinError(f"Action '{name}': its editor model is not a class")
    for tag, other in (*_models.items(), *found.items()):
        if tag != action.tag and other.__name__ == editor.__name__:
            raise error.GremlinError(
                f"Action '{name}': QML type '{editor.__name__}' is already used"
                f" by '{tag}'"
            )
    return editor
