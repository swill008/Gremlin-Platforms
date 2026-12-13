# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import logging
from collections.abc import Iterable
from typing import (
    List,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    references,
    util,
)
from gremlin.audio_player import AudioPlayer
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


class PlaySoundFunctor(AbstractFunctor):
    """Executes a Play Sound action callback."""

    def __init__(self, action: PlaySoundData) -> None:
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

        filename = self.data.sound_filename
        if not util.file_exists_and_is_accessible(filename):
            log_once(
                "user", ("play-sound-missing", filename), logging.WARNING,
                f"Play Sound: '{filename}' not found, nothing played",
            )
            return
        try:
            AudioPlayer().enqueue(filename, self.data.sound_volume)
        except Exception as e:
            # A file that can't be decoded (damaged, unsupported format).
            log_once(
                "user", ("play-sound-unreadable", filename), logging.WARNING,
                f"Play Sound: could not play '{filename}': {e}",
            )




class PlaySoundData(AbstractActionData):
    """Model for the play sound action."""

    version = 1
    name = "Play Sound"
    tag = "play-sound"
    icon = "\uf49e"

    functor = PlaySoundFunctor

    properties = (ActionProperty.ActivateOnPress,)
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.sound_filename: str = ""
        self.sound_volume: int = 50

    @override
    def search_texts(self) -> list[str]:
        # The sound file the user picked.
        return [t for t in (self.sound_filename,) if t]

    @override
    def references(self) -> Iterable[references.Reference]:
        # Plays a sound file: it points at no input, output or mode.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)

        self.sound_filename = util.read_property(node, "filename", PropertyType.String)
        self.sound_volume = util.read_property(node, "volume", PropertyType.Int)
        # A missing file does not stop the profile from loading: the action is
        # kept as it is, and its card says the file isn't found.

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(PlaySoundData.tag, self._id)
        util.append_property_nodes(
            node,
            [
                ["filename", self.sound_filename, PropertyType.String],
                ["volume", self.sound_volume, PropertyType.Int],
            ],
        )
        return node

    @override
    def user_feedback(self) -> List[UserFeedback]:
        messages = []
        if not str(self.sound_filename or "").strip():
            # Not finished: no file chosen yet.
            messages.append(
                UserFeedback(UserFeedback.FeedbackType.Error, "Choose a sound file.")
            )
        elif not util.file_exists_and_is_accessible(self.sound_filename):
            # A warning, not an error, so a save keeps the action: the file
            # may be put back or another one chosen.
            messages.append(
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    f"File '{self.sound_filename}' not found. Pressing it plays "
                    "nothing until the file is back or another is chosen.",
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


create = PlaySoundData
