# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from collections.abc import Iterable
from pathlib import Path
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    profile_switch,
    references,
    run_scope,
    threads,
    util,
)
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.error import GremlinError
from gremlin.profile import Library
from gremlin.signal import signal
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)
from gremlin.util import file_exists_and_is_accessible


class LoadProfileFunctor(AbstractFunctor):
    """Executes a load profile action callback."""

    def __init__(self, action: LoadProfileData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self, event: Event, value: Value, properties: list[ActionProperty]
    ) -> None:
        if not self._should_execute(value):
            return

        # The whole hand-off runs on the main thread (the open profile, the
        # unsaved check and the notifications are UI state); this may be the input
        # thread. The Run number goes along: a Stop before then drops it.
        threads.main_call(
            _load_on_main, run_scope.number(), str(self.data.profile_filename)
        )


def _load_on_main(run: int, path: str) -> None:
    """Main thread: checks, notifies, then Runs the profile after the event."""
    threads.assert_main("Load Profile hand-off")
    if not run_scope.alive(run):
        return
    name = Path(path).name
    # As auto-load does: never over unsaved edits.
    if profile_switch.has_unsaved_changes():
        signal.showNotification.emit(
            "Load Profile Waited",
            f"{name} was not loaded because the open profile has unsaved "
            "changes. Save or discard them first.",
        )
        return
    if not file_exists_and_is_accessible(path):
        signal.showNotification.emit(
            "Load Profile", f"{name} was not loaded: the file is missing."
        )
        return
    logging.getLogger("system").debug(f"Loading profile ... {path}")
    # Not from inside the event (inline mode runs this at once): the Run is
    # stopped, the profile opened and run again when Qt gets to it, and only
    # when it opened. A Stop before then drops the request.
    run_scope.timer("load profile", 0, _run_profile, run, path)


def _run_profile(run: int, path: str) -> None:
    if run_scope.alive(run):
        profile_switch.run_profile(path)


class LoadProfileData(AbstractActionData):
    """Model of a load profile action."""

    version = 1
    name = "Load Profile"
    tag = "load-profile"
    icon = "\uf37b"

    functor = LoadProfileFunctor

    properties = [ActionProperty.ActivateOnPress, ActionProperty.AlwaysExecute]
    input_types = [InputType.JoystickButton, InputType.Keyboard]

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.profile_filename = ""

    @override
    def references(self) -> Iterable[references.Reference]:
        if not self.profile_filename:
            return ()  # no file chosen yet
        missing = not file_exists_and_is_accessible(self.profile_filename)
        target = references.profile(self.profile_filename)
        return (references.Reference("loads-profile", target, not_found=missing),)

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        # A file that is missing now doesn't stop the profile loading: the
        # action says so (user_feedback) and keeps its file name.
        self.profile_filename = util.read_property(
            node, "load-profile", PropertyType.String
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(LoadProfileData.tag, self._id)
        node.append(
            util.create_property_node(
                "load-profile", self.profile_filename, PropertyType.String
            )
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        messages = []
        if not self.profile_filename:
            messages.append(
                UserFeedback(UserFeedback.FeedbackType.Error, "Choose a profile file.")
            )
        elif not file_exists_and_is_accessible(self.profile_filename):
            # A warning: the action (and its file name) is kept when saved.
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    f"Profile file '{self.profile_filename}' does not exist or "
                    f"is not accessible.",
                )
            )
        return messages

    @override
    def _valid_selectors(self) -> List[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = LoadProfileData
