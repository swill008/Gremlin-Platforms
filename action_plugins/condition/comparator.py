# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from abc import (
    ABCMeta,
    abstractmethod,
)
from typing import (
    TYPE_CHECKING,
    Any,
    List,
)
from xml.etree import ElementTree

from PySide6 import (
    QtCore,
    QtQml,
)

from gremlin import util
from gremlin.base_classes import Value
from gremlin.edits import EditNoted
from gremlin.types import (
    HatDirection,
    PropertyType,
)
from gremlin.ui.profile import HatDirectionModel

if TYPE_CHECKING:
    import gremlin.ui.type_aliases as ta


QML_IMPORT_NAME = "Gremlin.ActionPlugins"
QML_IMPORT_MAJOR_VERSION = 1


class AbstractComparatorModel(QtCore.QObject):
    """Base class for comparator QML models.

    Provides information needed for UI presentation.
    """

    name: str = ""

    typeChanged = QtCore.Signal(str)

    def __init__(self, parent: ta.OQO = None) -> None:
        """Creates a new instance.

        Args:
            parent: parent instance of this object
        """
        super().__init__(parent)

    @QtCore.Property(str, notify=typeChanged)
    def typeName(self) -> str:
        """Returns the comparator's type name.

        Returns:
            Name of the comparator
        """
        return self.name


@QtQml.QmlElement
class RangeComparatorModel(AbstractComparatorModel):
    """Compares the state of an axis to a specific range."""

    name = "range"

    lowerLimitChanged = QtCore.Signal()
    upperLimitChanged = QtCore.Signal()

    def __init__(self, data: RangeComparator) -> None:
        """Creates a new axis range comparison object.

        Args:
            lower: lower value of the axis range
            high: upper value of the axis range
        """
        super().__init__()

        self.data = data

    def _set_lower_limit(self, value: float) -> None:
        if self.data.lower != value:
            self.data.lower = value
            self.lowerLimitChanged.emit()

    def _set_upper_limit(self, value: float) -> None:
        if self.data.upper != value:
            self.data.upper = value
            self.upperLimitChanged.emit()

    @QtCore.Property(float, fset=_set_lower_limit, notify=lowerLimitChanged)
    def lowerLimit(self) -> float:
        return self.data.lower

    @QtCore.Property(float, fset=_set_upper_limit, notify=upperLimitChanged)
    def upperLimit(self) -> float:
        return self.data.upper


@QtQml.QmlElement
class PressedComparatorModel(AbstractComparatorModel):
    """Compares the state of a button to a specific state."""

    name = "pressed"

    isPressedChanged = QtCore.Signal()
    testChanged = QtCore.Signal()

    def __init__(self, data: PressedComparator) -> None:
        """Creates a new comparator instance.

        Args:
            is_pressed: state in which the button should be in
        """
        super().__init__()

        self.data = data

    def _set_is_pressed(self, is_pressed: bool) -> None:
        if self.data.is_pressed != is_pressed:
            self.data.is_pressed = is_pressed
            self.isPressedChanged.emit()

    @QtCore.Property(bool, fset=_set_is_pressed, notify=isPressedChanged)
    def isPressed(self) -> bool:
        return self.data.is_pressed

    def _set_test(self, test: str) -> None:
        if test not in PRESSED_TESTS:
            return
        if self.data.test != test:
            self.data.test = test
            self.testChanged.emit()

    @QtCore.Property(str, fset=_set_test, notify=testChanged)
    def test(self) -> str:
        """The test: "pressed" (Press / Release) or "switched" (05 S161)."""
        return self.data.test


@QtQml.QmlElement
class DirectionComparatorModel(AbstractComparatorModel):
    """Compares the state of a hat to the specified states."""

    name = "direction"

    directionsChanged = QtCore.Signal()

    def __init__(self, data: DirectionComparator) -> None:
        """Creates a new comparator instance.

        Args:
            directions: list of valid directions
        """
        super().__init__()

        self.data = data
        self._model = HatDirectionModel(self.data.directions)

    @QtCore.Property(HatDirectionModel, notify=directionsChanged)
    def model(self) -> HatDirectionModel:
        return self._model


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

    model = RangeComparatorModel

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

    model = PressedComparatorModel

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

    model = DirectionComparatorModel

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
