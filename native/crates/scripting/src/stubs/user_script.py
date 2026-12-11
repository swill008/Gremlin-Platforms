# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# gremlin.user_script for scripts (stage G first step): the variable class
# names as stubs and the input decorator. Run by the host inside a module it
# creates; the host puts `_register` (Rust) in the module first. The variable
# classes become Rust classes later (RP-SCRIPTS finding 4).

import collections.abc as _abc
import typing as _t

from gremlin.types import Event, HatDirection, InputType  # noqa: F401


class AbstractVariable:
    def __init__(
        self,
        name: str,
        description: str,
        is_optional: bool,
        *args: _t.Any,  # noqa: ANN401
        **kwargs: _t.Any,  # noqa: ANN401
    ) -> None:
        self.name = name
        self.description = description
        self.is_optional = is_optional
        self.is_set = False
        self._value = kwargs.get("initial_value", args[0] if args else None)

    @property
    def value(self) -> _t.Any:  # noqa: ANN401
        return self._value

    @value.setter
    def value(self, value: _t.Any) -> None:  # noqa: ANN401
        self._value = value
        self.is_set = True


class BoolVariable(AbstractVariable):
    pass


class FloatVariable(AbstractVariable):
    pass


class IntegerVariable(AbstractVariable):
    pass


class StringVariable(AbstractVariable):
    pass


class SelectionVariable(AbstractVariable):
    pass


class ModeVariable(AbstractVariable):
    def __init__(self, name: str, description: str, is_optional: bool = True) -> None:
        super().__init__(name, description, is_optional)
        self._value = "Default"


class KeyboardVariable(AbstractVariable):
    pass


class LogicalDeviceVariable(AbstractVariable):
    pass


class OscInputVariable(AbstractVariable):
    pass


class VirtualInputVariable(AbstractVariable):
    pass


class PhysicalInputVariable(AbstractVariable):
    def __init__(
        self,
        name: str,
        description: str,
        is_optional: bool,
        valid_types: list[InputType],
    ) -> None:
        super().__init__(name, description, is_optional)
        self._value = (None, valid_types[0], 1)

    @property
    def device_guid(self) -> _t.Any:  # noqa: ANN401
        return self._value[0]

    @property
    def input_type(self) -> InputType:
        return self._value[1]

    @property
    def input_id(self) -> int:
        return self._value[2]

    def decorator(self, mode: ModeVariable) -> _abc.Callable:
        def wrap(callback: _abc.Callable) -> _abc.Callable:
            _register(  # noqa: F821 (the host puts it in the module)
                callback,
                self.name,
                self.input_type.name,
                self.input_id,
                mode.value,
            )
            return callback

        return wrap
