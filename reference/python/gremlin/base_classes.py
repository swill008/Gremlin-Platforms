# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import contextlib
import contextvars
import copy
import logging
import uuid
from abc import (
    ABC,
    abstractmethod,
)
from enum import Enum
from typing import (
    TYPE_CHECKING,
    Generic,
    Self,
    TypeVar,
)
from xml.etree import ElementTree

from gremlin import (
    clock,
    run_scope,
    threads,
    util,
)
from gremlin.edits import EditNoted, note_edit
from gremlin.error import (
    GremlinError,
    MissingImplementationError,
)
from gremlin.profile import Library
from gremlin.types import (
    ActionActivationMode,
    ActionProperty,
    DataCreationMode,
    DataInsertionMode,
    Event,
    HatDirection,
    InputType,
    ModeType,
    PropertyType,
)

if TYPE_CHECKING:
    from collections.abc import Iterable, Iterator

    from gremlin.references import Reference


class UserFeedback:
    class FeedbackType(Enum):
        Info = 1
        Warning = 2
        Error = 3

    def __init__(self, feedback_type: FeedbackType, message: str) -> None:
        self.feedback_type = feedback_type
        self.message = message

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, UserFeedback):
            return False
        return self.message == other.message

    def __hash__(self) -> int:
        return hash(self.message)


class Value:
    """Represents an input value, keeping track of raw and "seen" value."""

    def __init__(
        self,
        raw: bool | float | HatDirection,
        mode_type: ModeType = ModeType.Native,
    ) -> None:
        """Creates a new value and initializes it.

        Args:
            raw: the initial raw data
            mode_type: how the binding getting the value was reached (06 S38)
        """
        self._raw = raw
        self._current = raw
        self._mode_type = mode_type

    def clone(self) -> Value:
        """Returns a copy with the same raw, current value and mode type."""
        value = Value(self._raw, self._mode_type)
        value.current = self._current
        return value

    @property
    def mode_type(self) -> ModeType:
        """How the binding getting the value was reached."""
        return self._mode_type

    @property
    def raw(self) -> bool | float | HatDirection:
        """Returns the raw unmodified value.

        Returns:
            raw unmodified value
        """
        return self._raw

    @property
    def current(self) -> bool | float | HatDirection:
        """Returns the current, potentially, modified value.

        Returns:
            current and potentially modified value
        """
        return self._current

    @current.setter
    def current(self, current: bool | float | HatDirection) -> None:
        """Sets the current value which may differ from the raw one.

        Args:
            current: the new current value
        """
        self._current = current


class AbstractActionData(EditNoted, ABC):
    """Base class holding the data of all action related data classes.

    Setting one of its attributes to another value notes an edit of the
    profile (EditNoted, 04 Q19); a plugin that changes a list or dict in
    place calls note_edit() itself.
    """

    # Fields expected to be present in every action plugin. These define
    # information required by the plugin manager as well as UI and behavior
    # logic. The editor is the UI's (gremlin.ui.action_models).
    version: int
    name: str
    tag: str
    icon: str
    functor: type[AbstractFunctor]
    properties: tuple[ActionProperty, ...] = ()
    input_types: tuple[InputType, ...] = ()

    def __init__(self, behavior_type: InputType = InputType.JoystickButton) -> None:
        """Creates a new action data instance.

        Args:
            behavior_type: type of behavior of this action
        """
        self._id = uuid.uuid4()
        self._behavior_type = behavior_type
        self._action_label = ""

        self._activation_mode = ActionActivationMode.Deactivated
        for prop in self.properties:
            match prop:
                case ActionProperty.ActivateOnPress:
                    self._activation_mode = ActionActivationMode.Press
                case ActionProperty.ActivateOnRelease:
                    self._activation_mode = ActionActivationMode.Release
                case ActionProperty.ActivateOnBoth:
                    self._activation_mode = ActionActivationMode.Both
                case ActionProperty.ActivateDisabled:
                    self._activation_mode = ActionActivationMode.Disallowed

    @classmethod
    def create(
        cls, mode: DataCreationMode, behavior_type: InputType = InputType.JoystickButton
    ) -> AbstractActionData:
        """Creates a new instance with the given creation mode.

        Args:
            mode: defines how to create the new instance
            behavior_type: type of behavior of this action

        Returns:
            The newly created instance
        """
        if mode == DataCreationMode.Create:
            obj = cls(behavior_type)
            obj.action_label = cls.name
            return obj
        else:
            obj = cls._do_create(mode, behavior_type)
            if obj is None:
                raise GremlinError("Unable to create an object")
            # Reuse hands back an existing action: it keeps the name the
            # user gave it; only a new one gets the default.
            if not obj.action_label:
                obj.action_label = cls.name
            return obj

    @classmethod
    def can_create(cls) -> bool:
        """Returns if requirements to create his action are met.

        By default this always returns True, however, subclasses can override
        this method to implement logic that checks specific requirements.
        """
        return True

    @property
    def id(self) -> uuid.UUID:
        """Returns the identifier of this action.

        Returns:
            Unique identifier of this action
        """
        return self._id

    @property
    def behavior_type(self) -> InputType:
        """Returns the behavior type this action is configured for.

        Returns:
            InputType corresponding to the action's behavior
        """
        return self._behavior_type

    def set_behavior_type(self, new_behavior: InputType) -> None:
        """Sets the behavior type of the action.

        Args:
            new_behavior: new InputType corresponding to the behavior type
        """
        old_behavior = self._behavior_type
        self._behavior_type = new_behavior
        if old_behavior != new_behavior:
            self._handle_behavior_change(old_behavior, new_behavior)

    def load_behavior_type(self, behavior: InputType) -> None:
        """Takes the input type of the binding a profile read this action
        under (05 S164), without _handle_behavior_change: the read data
        already matches that binding."""
        self._behavior_type = behavior

    def child_behavior(self, behavior: InputType) -> InputType:
        """The input type the actions inside this one work as while this one
        works as behavior: the same, unless the action turns its input into
        another kind (Axis Delta, Hat Buttons: buttons)."""
        return behavior

    @property
    def action_label(self) -> str:
        return self._action_label

    @action_label.setter
    def action_label(self, value: str) -> None:
        self._action_label = value

    @property
    def activation_mode(self) -> ActionActivationMode:
        return self._activation_mode

    @activation_mode.setter
    def activation_mode(self, value: ActionActivationMode) -> None:
        self._activation_mode = value

    def from_xml(self, node: ElementTree.Element, library: Library) -> None:
        """Populates the instance's values with the content of the XML node.

        Calls the implementation specific serialization routine.

        Args:
            node: the XML node to parse for content
            library: Library instance containing all actions
        """
        self.action_label = util.read_property(
            node, "action-label", PropertyType.String
        )
        self.activation_mode = util.read_property(
            node, "activation-mode", PropertyType.ActionActivationMode
        )
        self._from_xml(node, library)

    def to_xml(self, keep_invalid: bool = False) -> ElementTree.Element | None:
        """Returns an XML node representing the instance's contents.

        Calls the implementation specific serialization routine.

        Args:
            keep_invalid: also an unfinished action (an Undo step keeps the
                input exactly as it was; a save leaves them out)

        Returns:
            XML node containing the instance's contents, or None if invalid
        """
        if not keep_invalid and not self.is_valid():
            logging.getLogger("system").debug(
                f"Disacarding invalid node with id: {self.id}"
            )
            return None

        if keep_invalid:
            # An unfinished action may not be writable yet (Merge Axis with
            # no axes, a Reference placeholder): it is left out, as a save
            # leaves it out.
            try:
                node = self._to_xml()
            except Exception:
                return None
            if node is None or not node.tag:
                return None
        else:
            node = self._to_xml()
        if node is not None:
            node.append(
                util.create_property_node(
                    "action-label", self.action_label, PropertyType.String
                )
            )
            node.append(
                util.create_property_node(
                    "activation-mode",
                    self.activation_mode,
                    PropertyType.ActionActivationMode,
                )
            )
        else:
            logging.getLogger("system").warning(
                f"Action {self.id} gave no node to save"
            )
        return node

    def changes_axis_value(self) -> bool:
        """True when, on an axis, this action changes the value it passes
        on or sends (a curve, a deadzone, a relative output): the
        Sensitivity window names these as coming after its Output now
        (05 S160). Child actions are walked by the caller, not here."""
        return False

    def is_valid(self) -> bool:
        """Returns whether the instance is in a valid state.

        Returns:
            True if the instance is in a valid state, False otherwise
        """
        return not any(
            [
                uf.feedback_type == UserFeedback.FeedbackType.Error
                for uf in self.user_feedback()
            ]
        )

    def _empty_feedback(self) -> list[UserFeedback]:
        """A warning (never an error, so a save keeps the action) for a
        container with nothing in any of its slots: it would do nothing."""
        if all(not self.get_actions(sel)[0] for sel in self._valid_selectors()):
            return [
                UserFeedback(
                    UserFeedback.FeedbackType.Warning,
                    "Nothing inside yet: add an action, or this does nothing.",
                )
            ]
        return []

    # Interface that all actions have to support, even if only an empty noop
    # implementation is provided.

    @abstractmethod
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        """Populates the instance's values with the content of the XML node.

        Args:
            node: the XML node to parse for content
            library: Library instance containing all actions
        """
        pass

    @abstractmethod
    def _to_xml(self) -> ElementTree.Element:
        """Returns an XML node representing the instance's contents.

        Returns:
            XML node containing the instance's contents
        """
        pass

    @abstractmethod
    def user_feedback(self) -> list[UserFeedback]:
        """Returns a list of user feedback instances.

        The user feedback provides information to the user about actual or
        potential issues with the configuration of an action.

        Returns:
            List of user feedback instances.
        """
        pass

    @abstractmethod
    def references(self) -> Iterable[Reference]:
        """What this action itself points at (outputs, inputs, modes,
        profiles), for gremlin.usages. Child actions are walked by the
        finder, not declared here; return () when it points at nothing."""

    def search_texts(self) -> list[str]:
        """User-entered text Search should find (a note, spoken text, a
        command line); targets declared by references() are not repeated."""
        return []

    def get_actions(
        self, selector: str | None = None
    ) -> tuple[list[AbstractActionData], list[str]]:
        """Returns all actions matching the given selector.

        The selector indicates the container from which to return actions. If
        no selector, or None, is provided all child actions are returned.

        Args:
            selector: name of the container to return actions from
        Returns:
            Tuple containing a list of action instances and their
            corresponding selector.
        """
        self._validate_selector(selector)

        actions = []
        selectors = []
        if selector is None:
            for entry in self._valid_selectors():
                new_actions = self._get_container(entry)
                actions.extend(new_actions)
                selectors.extend([entry] * len(new_actions))
        else:
            actions = self._get_container(selector)
            selectors = [selector] * len(actions)
        return (actions, selectors)

    def insert_action(
        self,
        action: AbstractActionData,
        selector: str,
        mode: DataInsertionMode = DataInsertionMode.Append,
        anchor: int | None = None,
    ) -> None:
        """Inserts an action as a child of the current object.

        Inserts the given action into the container specified by the selector
        parameter. When no anchor is provided, appending inserts the action
        at the end of the container while prepending inserts it as the first
        element. If an anchor action is provided, appending inserts it after
        the anchor while prepending inserts it before.

        Args:
            action: the action to insert as a child
            selector: name of the container into which to insert the action
            mode: insertion mode to use when adding the action
            anchor: offset into the container that specifies where to perform
                the insertion
        """
        self._validate_selector(selector, False)

        container = self._get_container(selector)
        if anchor is None:
            anchor = 0 if mode == DataInsertionMode.Prepend else len(container)
        else:
            if not (0 <= anchor <= len(container)):
                raise GremlinError(
                    f"{self.name}: specified anchor index '{anchor}' is "
                    + f"not present in container '{selector}'"
                )
            if mode == DataInsertionMode.Append:
                anchor += 1

        container.insert(anchor, action)
        note_edit()

    def remove_action(self, index: int, selector: str) -> None:
        """Removes the provided action from this action's children.

        Args:
            index: index of the action in the container to remove
            selector: the container in which the action is located
        """
        self._validate_selector(selector)

        container = self._get_container(selector)
        if 0 <= index < len(container):
            del container[index]
            note_edit()
        else:
            raise GremlinError(
                f"{self.name}: attempting to remove action with invalid "
                + f"index ({index}) from container '{selector}'"
            )

    def clone(self) -> AbstractActionData:
        """Returns a copy of this action with a novel unique id.

        Returns:
            Copy of the action with a new unique id
        """
        clone = copy.deepcopy(self)
        clone._id = uuid.uuid4()
        return clone

    def copy_unfinished(self) -> AbstractActionData | None:
        """A copy under a new id, without children, of an action to_xml
        can't write yet (Library.clone_action uses it for editor drafts).

        Returns:
            The copy, or None when the action can't be copied (it is then
            shared, not copied)
        """
        return None

    def swap_uuid(self, old_uuid: uuid.UUID, new_uuid: uuid.UUID) -> bool:
        """Swaps occurrences of the old UUID with the new one for this action.

        This enables actions to swap device UUIDs when desired. The swap is
        only concerned with the device UUID and not any possible change
        of input identifiers.

        Args:
            old_uuid: The old UUID to replace
            new_uuid: The new UUID to use as replacement.

        Returns:
            True if a replacement was made, False otherwise.
        """
        return False

    @classmethod
    def _do_create(cls, mode: DataCreationMode, behavior_type: InputType) -> Self:
        """Allows customization of instance creation in derived classes.

        Args:
            mode: mode to use when creating the new instance
            behavior_type: type of behavior of this action

        Returns:
            Newly created instance
        """
        raise MissingImplementationError(
            f"{cls._do_create.__name__} not implemented by derived class {cls.__name__}"
        )

    @abstractmethod
    def _valid_selectors(self) -> list[str]:
        """Returns the list of valid selectors.

        Returns:
            List of valid selectors
        """
        pass

    @abstractmethod
    def _get_container(self, selector: str) -> list[AbstractActionData]:
        """Returns the list corresponding to the selector.

        Args:
            selector: string representing the container to return

        Returns:
            List container with actions referenced by the selector
        """
        pass

    @abstractmethod
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        """Handles changing of the behavior type of the action.

        This function will only be called when the two behaviors are different.

        Args:
            old_behavior: type describing the old behavior
            new_behavior: type describing the new behavior
        """
        pass

    # General utility functions, supporting the implementation of actions.

    def _validate_selector(
        self, selector: str | None, none_is_valid: bool = True
    ) -> None:
        """Verifies that a provided selector is valid.

        If the provided selector is not supported by the action then an
        exception is raised. A selector of None is valid as it implies that
        all valid selectors should be used.

        Args:
            selector: string representing the selector
            none_is_valid: if True, None selector values are accepted
        """
        valid_selector = selector in self._valid_selectors()
        valid_none = selector is None if none_is_valid else False
        if not (valid_selector or valid_none):
            raise GremlinError(
                f"{self.name}: provided selector '{selector}' is invalid"
            )


T = TypeVar("T", bound="AbstractActionData")


# The input whose actions are being built for a Run (named in the log line
# about an unfinished action left out).
_building_for: contextvars.ContextVar[str] = contextvars.ContextVar(
    "building_for", default=""
)


@contextlib.contextmanager
def building_for(where: str) -> Iterator[None]:
    """Functors built meanwhile belong to the input described by where (the
    Run names it when it leaves an unfinished action out)."""
    token = _building_for.set(where)
    try:
        yield
    finally:
        _building_for.reset(token)


def is_unfinished(action: AbstractActionData) -> bool:
    """What a save leaves out (an error in its feedback), or a placeholder
    with nothing to run (a Reference): Run leaves it out (05 S99, Q3)."""
    if getattr(action, "functor", None) is None:
        return True
    try:
        return not action.is_valid()
    except Exception:
        return True


def note_left_out(action: AbstractActionData) -> None:
    """The one log line for an unfinished action Run leaves out."""
    where = _building_for.get()
    logging.getLogger("system").warning(
        f"not finished: {getattr(action, 'name', type(action).__name__)}"
        + (f" on {where}" if where else "")
        + " (left out of the Run)"
    )


# Pulse releases waiting for their timer (run_scope timers that Stop fires
# at once; read by gremlin.validate).
_pending_pulses: list = []


def flush_pulses() -> None:
    """Sends the pulse releases still waiting now. Stop does this itself
    (run_scope fires at_stop="fire" timers); kept for callers not moved yet."""
    while _pending_pulses:
        pulse = _pending_pulses.pop(0)
        try:
            pulse.fire_now()
        except Exception:
            logging.getLogger("system").exception("A pulse release failed")


class AbstractFunctor(Generic[T], ABC):
    """Abstract base class defining the interface for functor like classes."""

    def __init__(self, instance: T) -> None:
        """Creates a new instance, extracting needed information.

        Args:
            instance the object which contains the information needed to
            execute it later on
        """
        self.data: T = instance
        self.functors = {}
        # Set by _should_execute: a Native run started a press and release
        # pair whose end hasn't come yet (06 S38, waits_for_end).
        self._awaiting_end = False

        # Recursively generate all functors
        for selector in instance._valid_selectors():
            self.functors[selector] = []
        for action, selector in zip(*instance.get_actions()):
            # Run leaves out unfinished actions, one log line each (05 Q3).
            if is_unfinished(action):
                note_left_out(action)
                continue
            self.functors[selector].append(action.functor(action))
        # Actions with an on/off state report it for Feedback (09 S157).
        if hasattr(self, "feedback_state"):
            from gremlin import action_state

            action_state.register(self)

    @abstractmethod
    def __call__(
        self, event: Event, value: Value, properties: list[ActionProperty] = []
    ) -> None:
        """Processes the functor using the provided event and value data.

        Args:
            event: the raw event that caused the functor to be executed
            value: the possibly modified value
            properties: additional property information to pass to child
                functors
        """
        pass

    def _process_event(
        self,
        functors: list[AbstractFunctor],
        event: Event,
        value: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        """Processes the provided event data with every provided functor.

        Args:
            functors: List of functors to process the event with
            event: event to process
            value: value of the event
            properties: additional property information to pass to child
                functors
        """
        # Every child runs, none skipped (upstream e30732f8).
        for functor in functors:
            functor(event, value, properties)

    def _pulse_event(
        self,
        functors: list[AbstractFunctor],
        event_press: Event,
        value_press: Value,
        properties: list[ActionProperty] = [],
    ) -> None:
        """Processes the provided event as a pulse with every provided functor.

        This assumes that the provided event and value correspond to an input
        "press" event as the event data will then be modified to a release one
        in order to emit the pulse.

        Args:
            functors: List of functors to process the event with
            event: press event to use
            value: press value to use
            properties: additional property information to pass to child
                functors
        """
        self._process_event(functors, event_press, value_press, properties)
        value_release = Value(False, value_press.mode_type)
        event_release = event_press.clone()
        event_release.is_pressed = False
        event_release.raw_value = None

        def release() -> None:
            self._process_event(functors, event_release, value_release, properties)

        # On a thread with an event loop (the input thread, where events are
        # handled, or the main thread) the release comes 50 ms later from a
        # timer the Run owns, so that thread doesn't stop for it. Stop fires
        # any still waiting before the drivers go (a release after Stop
        # reopened vJoy). A macro or loop thread has no loop: it waits.
        if threads.has_event_loop():
            _pending_pulses[:] = [t for t in _pending_pulses if t.is_alive()]
            _pending_pulses.append(
                run_scope.timer("pulse release", 0.05, release, at_stop="fire")
            )
            return
        clock.sleep(0.05)
        release()

    def _should_execute(self, value: Value, inverted: bool = False) -> bool:
        """Checks if the action should execute based on the value and
        internal activation behavior.

        A Foreign value (the press happened in another mode, 06 S38a) runs
        only the ending part: activation Both, the end value (a release, a
        press when inverted, a hat centre), never an axis. A Native run that
        starts a press and release pair marks the action as waiting for the
        end (waits_for_end).

        Args:
            value: the current input value to consider
            inverted: True if a release starts the pair and a press ends it

        Returns:
            True if the action should execute, False otherwise
        """
        if value.mode_type == ModeType.Foreign:
            run = (
                self.data.activation_mode == ActionActivationMode.Both
                and _is_end_value(value.current, inverted)
            )
            if run:
                self._awaiting_end = False
            return run

        match self.data.activation_mode:
            case ActionActivationMode.Both:
                run = True
            case ActionActivationMode.Deactivated:
                run = False
            case ActionActivationMode.Press:
                run = bool(value.current)
            case ActionActivationMode.Release:
                run = not value.current
            case _:
                raise GremlinError(
                    "Invalid activation mode encountered when executing "
                    + f"action '{self.data.id}'"
                )
        if run:
            self._awaiting_end = self._starts_pair(value, inverted)
        return run

    def _starts_pair(self, value: Value, inverted: bool = False) -> bool:
        """True if running with this value starts a press and release pair
        (activation Both, not the end value, not an axis)."""
        current = value.current
        return (
            self.data.activation_mode == ActionActivationMode.Both
            and not isinstance(current, float)
            and not _is_end_value(current, inverted)
        )

    def waits_for_end(self) -> bool:
        """True while this functor or a child still needs the event that ends
        the activation (06 S38): the event handler keeps the binding pending
        across a mode change while this is True. Containers with their own
        state override it."""
        if getattr(self, "_awaiting_end", False):
            return True
        return any(
            child.waits_for_end()
            for children in getattr(self, "functors", {}).values()
            for child in children
        )

    @staticmethod
    def _sequence_value(value: Value, value_press: Value) -> Value:
        """The value as part of the sequence its press started: a sequence
        belongs to the press's mode, so it carries the press's mode type."""
        sequence_value = Value(value.raw, value_press.mode_type)
        sequence_value.current = value.current
        return sequence_value

    def reset(self) -> None:
        """Stops outputs that go on without further input events (relative
        axis motion); nothing by default (05 S145, upstream d1cd7e1b)."""


def _is_end_value(current: object, inverted: bool = False) -> bool:
    """True for the value that ends an activation: a release (a press when
    inverted) or a hat centre; never an axis float."""
    if isinstance(current, HatDirection):
        return current == HatDirection.Center
    if isinstance(current, float):
        return False
    return current == inverted


def reset_functor_tree(functor: AbstractFunctor) -> None:
    """Resets the functor and every functor below it."""
    functor.reset()
    for children in functor.functors.values():
        for child in children:
            reset_functor_tree(child)
