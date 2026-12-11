# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import importlib
import logging
from pathlib import Path
from typing import TYPE_CHECKING

from PySide6 import QtQml

from gremlin import (
    error,
    shared_state,
    util,
)
from gremlin.common import SingletonMetaclass
from gremlin.types import InputType

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData

    Plugin = type[AbstractActionData]
    PluginList = list[Plugin]
    PluginDict = dict[str, Plugin]


# The QML module every action model and its helper elements live in.
QML_MODULE = "Gremlin.ActionPlugins"

# The input types an action can be offered for. The type-to-action map has
# one list for each, so an action naming any other type is refused.
ACTION_INPUT_TYPES: tuple[InputType, ...] = (
    InputType.JoystickAxis,
    InputType.JoystickButton,
    InputType.JoystickHat,
    InputType.Keyboard,
)


class PluginManager(metaclass=SingletonMetaclass):
    """Loads the built-in actions in action_plugins/.

    These are the only actions: nothing is loaded from a user folder
    (Rust port decision 1a, 2026-12-11).
    """

    def __init__(self) -> None:
        """Initializes the action plugin manager."""
        self._plugins: PluginDict = {}
        self._type_to_action_map: dict[InputType, PluginList] = {}
        self._name_to_type_map: PluginDict = {}
        self._tag_to_type_map: PluginDict = {}
        self._parameter_requirements: dict[str, PluginList] = {}
        self._discover_plugins(Path(util.resource_path("action_plugins")))

        self._create_type_action_map()
        self._create_action_name_map()

    @property
    def repository(self) -> PluginDict:
        """Returns the dictionary of all found plugins.

        Returns:
            Dictionary containing all plugins found.
        """
        return self._plugins

    @property
    def type_action_map(self) -> dict[InputType, PluginList]:
        """Returns a mapping from input types to the actions Add Action offers.

        Every built-in action is registered (a profile using one always
        opens), but only those whose can_create() holds now are offered:
        Map to vJoy needs a vJoy device that can be an output.

        Returns:
            Mapping from input types to associated actions.
        """
        return {
            input_type: [entry for entry in entries if entry.can_create()]
            for input_type, entries in self._type_to_action_map.items()
        }

    @property
    def tag_map(self) -> PluginDict:
        """Returns the mapping from an action tag to the action plugin.

        Returns:
            Mapping from action name to action plugin.
        """
        return self._tag_to_type_map

    def get_class(self, name: str) -> Plugin:
        """Returns the class object corresponding to the given name.

        Args:
            name: Name of the action class to return.

        Returns:
            Action class object corresponding to the provided name.
        """
        if name not in self._name_to_type_map:
            raise error.GremlinError(f"No action with name '{name}' exists")
        return self._name_to_type_map[name]

    def create_instance(
        self, name: str, input_type: InputType
    ) -> AbstractActionData | None:
        """Creates an action in the open profile's library.

        The library is the one owner that adds actions (Library.create);
        an editor creates through the library of the input it edits. This
        is kept for callers without an input at hand (scripts, tools).

        Args:
            name: Name of the action to create an instance of.
            input_type: Input type associated with the new instance.

        Returns:
            Newly created action instance, None when it can't be created.
        """
        profile = shared_state.current_profile
        if profile is None:
            raise error.GremlinError("No profile is open to add the action to.")
        return profile.library.create(name, input_type)

    def _create_type_action_map(self) -> None:
        """Creates a lookup table from input types to available actions."""
        self._type_to_action_map: dict[InputType, PluginList] = {
            input_type: [] for input_type in ACTION_INPUT_TYPES
        }

        for entry in self._plugins.values():
            for input_type in entry.input_types:
                self._type_to_action_map[input_type].append(entry)

    def _create_action_name_map(self) -> None:
        """Creates lookup tables from action name and tag to actions."""
        for entry in self._plugins.values():
            self._name_to_type_map[entry.name] = entry
            self._tag_to_type_map[entry.tag] = entry

    def _discover_plugins(self, path: Path) -> None:
        """Loads every built-in action in the action_plugins folder.

        An action that can't be imported or registered is a bug and stops
        start-up (05 S1).

        Args:
            path: The action_plugins folder.
        """
        logging.getLogger("system").info(f"Discovering plugins in {path}.")
        for fpath in path.glob("**/__init__.py"):
            # Ignore root folder of the action plugins.
            if fpath.parent == path:
                continue
            plugin_module_name = f"{path.name}.{fpath.parts[-2]}"
            try:
                plugin = importlib.import_module(plugin_module_name)
                # Every built-in action is registered, so profiles using it
                # open on a PC that can't create it now (Map to vJoy without
                # vJoy); type_action_map leaves it out of Add Action.
                if "create" not in plugin.__dict__:
                    continue
                action = plugin.create
                # Checked before anything is kept, so a bad action is not
                # left half registered.
                self._check_plugin(action)
                type_id = QtQml.qmlRegisterType(
                    action.model,
                    QML_MODULE,
                    1,
                    0,
                    action.model.__name__,
                )
                if type_id < 0:
                    raise error.GremlinError(
                        f"QML type '{action.model.__name__}' could not "
                        "be registered"
                    )
                self._plugins[action.tag] = action
                logging.getLogger("system").debug(f"Loaded: {action.tag}")
            except Exception as e:
                logging.getLogger("system").error(
                    f"Loading action_plugins '{fpath.parent}' failed due to: {e}."
                )
                raise

    def _check_plugin(self, action: Plugin) -> None:
        """Checks a built-in action class before it is registered.

        Args:
            action: The action class.

        Raises:
            GremlinError: If the action is unusable or clashes with one
                already loaded.
        """
        if not isinstance(action, type):
            raise error.GremlinError("'create' is not a class")
        for field in ("tag", "name"):
            value = getattr(action, field, None)
            if not isinstance(value, str) or not value:
                raise error.GremlinError(f"its {field} is empty or not text")
        model = getattr(action, "model", None)
        if not isinstance(model, type):
            raise error.GremlinError("its model is not a class")
        input_types = getattr(action, "input_types", None)
        if not isinstance(input_types, (tuple, list, set, frozenset)):
            raise error.GremlinError("its input types are not a list")
        for input_type in input_types:
            if input_type not in ACTION_INPUT_TYPES:
                raise error.GremlinError(
                    f"input type '{input_type}' is not one actions can use"
                )
        if not isinstance(
            getattr(action, "properties", None), (tuple, list, set, frozenset)
        ):
            raise error.GremlinError("its properties are not a list")

        # Two actions with one tag, name or QML type would replace each other.
        for other in self._plugins.values():
            if other.tag == action.tag:
                raise error.GremlinError(
                    f"tag '{action.tag}' is already used by '{other.name}'"
                )
            if other.name == action.name:
                raise error.GremlinError(f"name '{action.name}' is already used")
            if getattr(other.model, "__name__", None) == model.__name__:
                raise error.GremlinError(
                    f"QML type '{model.__name__}' is already used by '{other.name}'"
                )

