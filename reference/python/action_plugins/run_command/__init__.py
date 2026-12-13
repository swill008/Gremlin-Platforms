# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from collections.abc import Callable, Iterable
from typing import (
    TYPE_CHECKING,
    List,
    override,
)
from xml.etree import ElementTree

from PySide6 import QtCore

from gremlin import (
    references,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.error import GremlinError
from gremlin.log_once import log_once
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)

if TYPE_CHECKING:
    pass


# Test mode (gremlin/test_api.py, 13 S32): a launcher that records the request
# in place of starting the program.
_launcher: Callable[[str, list[str]], bool] | None = None


def set_launcher(launcher: Callable[[str, list[str]], bool] | None) -> None:
    global _launcher
    _launcher = launcher


def start_detached(executable: str, arguments: list[str]) -> bool:
    """Starts a program detached; True if it started."""
    if _launcher is not None:
        return _launcher(executable, arguments)
    return bool(QtCore.QProcess.startDetached(executable, arguments)[0])


class RunCommandFunctor(AbstractFunctor):
    """Launches an external program in a fire-and-forget manner."""

    def __init__(self, action: RunCommandData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        if not self._should_execute(value):
            return

        if not self.data.executable:
            return

        arguments = QtCore.QProcess.splitCommand(self.data.arguments)
        executable = self.data.executable
        try:
            started = start_detached(executable, arguments)
        except Exception:
            started = False
        if not started:
            # 05 S97: reported once in the user log; nothing else happens.
            log_once(
                "user",
                ("run-command-failed", executable),
                logging.WARNING,
                f"Run Command: could not start '{executable}'",
            )


class RunCommandData(AbstractActionData):
    """Model for the run command action."""

    version = 1
    name = "Run Command"
    tag = "run-command"
    icon = ""

    functor = RunCommandFunctor

    properties = (ActionProperty.ActivateOnPress,)
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.executable: str = ""
        self.arguments: str = ""

    @override
    def search_texts(self) -> list[str]:
        # The command line the user typed.
        return [
            t
            for t in (
                self.executable,
                self.arguments,
            )
            if t
        ]

    @override
    def references(self) -> Iterable[references.Reference]:
        # Runs a program: it points at no input, output or mode.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.executable = util.read_property(node, "executable", PropertyType.String)
        self.arguments = util.read_property(node, "arguments", PropertyType.String)

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(RunCommandData.tag, self._id)
        util.append_property_nodes(
            node,
            [
                ["executable", self.executable, PropertyType.String],
                ["arguments", self.arguments, PropertyType.String],
            ],
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        messages = []
        if not self.executable.strip():
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Error,
                    "No executable specified.",
                )
            )
        return messages

    @override
    def _valid_selectors(self) -> list[str]:
        return []

    @override
    def _get_container(self, selector: str) -> list[AbstractActionData]:
        raise GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = RunCommandData
