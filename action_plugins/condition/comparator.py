# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Condition's comparators: what a test compares its inputs' states with
(run time; their editors are in model.py)."""

from __future__ import annotations

from abc import (
    ABCMeta,
    abstractmethod,
)
from typing import (
    Any,
    List,
)
from xml.etree import ElementTree

from gremlin import util
from gremlin.base_classes import Value
from gremlin.edits import EditNoted
from gremlin.types import (
    HatDirection,
    PropertyType,
)


class AbstractComparator(EditNoted, metaclass=ABCMeta):
    """Base class of all comparators, provides logic and data."""

    @abstractmethod
    def from_xml(self, node: ElementTree.Element) -> None:
        pass

    @abstractmethod
    def to_xml(self) -> ElementTree.Element:
        pass

    @abstractmethod
    def __call__(self, value: Value, states: List[Any]) -> bool:
        pass


class RangeComparator(AbstractComparator):
    """Compares the state of an axis to a specific range."""

    def __init__(self, lower: float = -1.0, upper: float = 1.0) -> None:
        """Creates a new axis range comparison object.

        Args:
            lower: lower value of the axis range
            high: upper value of the axis range
        """
        super().__init__()

        if lower > upper:
            lower, upper = upper, lower
        self.lower = lower
        self.upper = upper

    def __call__(self, value: Value, states: List[Any]) -> bool:
        """Returns whether or not the provided values is within the range.

        Args:
            value: axis value to be compared
            events: events to check for validity

        Returns:
            True if the value is between the lower and upper value,
            False otherwise
        """
        return self.lower <= states[0] <= self.upper

    def from_xml(self, node: ElementTree.Element) -> None:
        self.lower = util.read_property(node, "lower-limit", PropertyType.Float)
        self.upper = util.read_property(node, "upper-limit", PropertyType.Float)

    def to_xml(self) -> ElementTree.Element:
        entries = [
            ("comparator-type", "range", PropertyType.String),
            ("lower-limit", self.lower, PropertyType.Float),
            ("upper-limit", self.upper, PropertyType.Float),
        ]
        return util.create_node_from_data("comparator", entries)


# What a button or key test reads (05 S161): "pressed" is Press / Release,
# "switched" is the program's on/off for it (02 S41a, "Switched on").
PRESSED_TESTS = ("pressed", "switched")


class PressedComparator(AbstractComparator):
    """Compares the state of a button to a specific state."""

    def __init__(self, is_pressed: bool = True, test: str = "pressed") -> None:
        """Creates a new comparator instance; a new one checks Pressed
        (05 S116), a loaded one reads its own state.

        Args:
            is_pressed: state in which the button should be in
            test: "pressed" or "switched" (Switched on, 05 S161)
        """
        super().__init__()

        self.is_pressed = is_pressed
        self.test = test if test in PRESSED_TESTS else "pressed"

    def __call__(self, value: Value, states: List[Any]) -> bool:
        """Returns True if the button states match, False otherwise.

        With Switched on the states are the on/offs and every one must be
        on; is_pressed is not used then.

        Args:
            value: button state to be compared with
            states: states to check for validity

        Returns:
            True if all buttons have matching state, False otherwise
        """
        if self.test == "switched":
            return all(bool(state) for state in states)
        return all([state == self.is_pressed for state in states])

    def from_xml(self, node: ElementTree.Element) -> None:
        self.is_pressed = util.read_property(node, "is-pressed", PropertyType.Bool)
        # Saved before Switched on (05 S161): no test, so Pressed.
        test = util.read_property(node, "test", PropertyType.String, "pressed")
        self.test = test if test in PRESSED_TESTS else "pressed"

    def to_xml(self) -> ElementTree.Element:
        entries = [
            ("comparator-type", "pressed", PropertyType.String),
            ("is-pressed", self.is_pressed, PropertyType.Bool),
            ("test", self.test, PropertyType.String),
        ]
        return util.create_node_from_data("comparator", entries)


class DirectionComparator(AbstractComparator):
    """Compares the state of a hat to the specified states."""

    def __init__(self, directions: List[HatDirection] | None = None) -> None:
        """Creates a new comparator instance.

        Args:
            directions: list of valid directions
        """
        super().__init__()

        # Its own list: a shared default was changed by every hat condition.
        self.directions = list(directions or [])

    def __call__(self, value: Value, states: List[Any]) -> bool:
        return states[0] in self.directions

    def from_xml(self, node: ElementTree.Element) -> None:
        self.directions = util.read_properties(
            node, "direction", PropertyType.HatDirection
        )

    def to_xml(self) -> ElementTree.Element:
        entries = [("comparator-type", "direction", PropertyType.String)]
        for direction in self.directions:
            entries.append(("direction", direction, PropertyType.HatDirection))
        return util.create_node_from_data("comparator", entries)
