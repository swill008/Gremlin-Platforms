# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Iterable
from string import Template
from typing import (
    TYPE_CHECKING,
    override,
)
from xml.etree import ElementTree

from gremlin import (
    mode_manager,
    references,
    tts,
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
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    PropertyType,
)

if TYPE_CHECKING:
    pass


class TextToSpeechFunctor(AbstractFunctor):
    def __init__(self, action: TextToSpeechData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        if not self._should_execute(value):
            return

        substitutions = {"current_mode": mode_manager.ModeManager().current.name}
        tts.TTSManager().enqueue(
            tts.TTSRequest(
                text=Template(self.data.text).safe_substitute(substitutions),
                rate=self.data.playback_rate,
                volume=self.data.playback_volume,
                pitch=self.data.playback_pitch,
            ),
            tts.TTSQueueMode(self.data.queue_mode),
        )


class TextToSpeechData(AbstractActionData):
    version = 1
    name = "Text to Speech"
    tag = "text-to-speech"
    icon = "\uf484"

    functor = TextToSpeechFunctor

    properties = (ActionProperty.ActivateOnPress,)
    # Keyboard keys too, like Play Sound (D-09-Q11, D-05-Q7).
    input_types = (
        InputType.JoystickButton,
        InputType.Keyboard,
    )

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        super().__init__(behavior_type)

        self.text: str = ""
        self.queue_mode: str = tts.TTSQueueMode.QueueBack
        self.playback_rate: float = 0.0
        self.playback_volume: float = 1.0
        self.playback_pitch: float = 0.0

    @override
    def search_texts(self) -> list[str]:
        # The text it speaks.
        return [t for t in (self.text,) if t]

    @override
    def references(self) -> Iterable[references.Reference]:
        # Speaks text: it points at no input, output or mode.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        self._id = util.read_action_id(node)
        self.text = util.read_property(node, "text", PropertyType.String)
        self.queue_mode = util.read_property(node, "queue-mode", PropertyType.String)
        self.playback_rate = util.read_property(
            node, "playback-rate", PropertyType.Float
        )
        self.playback_volume = util.read_property(
            node, "playback-volume", PropertyType.Float
        )
        self.playback_pitch = util.read_property(
            node, "playback-pitch", PropertyType.Float
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        node = util.create_action_node(TextToSpeechData.tag, self._id)
        util.append_property_nodes(
            node,
            [
                ["text", self.text, PropertyType.String],
                ["queue-mode", self.queue_mode, PropertyType.String],
                ["playback-rate", self.playback_rate, PropertyType.Float],
                ["playback-volume", self.playback_volume, PropertyType.Float],
                ["playback-pitch", self.playback_pitch, PropertyType.Float],
            ],
        )
        return node

    @override
    def user_feedback(self) -> list[UserFeedback]:
        if not self.text.strip():
            return [
                UserFeedback(
                    UserFeedback.FeedbackType.Error, "Text field must not be empty."
                )
            ]
        if not tts.TTSManager().speech_available():
            # A warning, so a save keeps the action (09 Q13).
            return [
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "Windows speech is not available, so nothing is said.",
                )
            ]
        return []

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


create = TextToSpeechData
