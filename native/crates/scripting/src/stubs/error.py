# SPDX-License-Identifier: GPL-3.0-only
"""`gremlin.error` for user scripts: the exception classes of gremlin/error.py.

Python's `GremlinError` also logs the exception to the "system" log when it is
made; here the Rust side that raises it has logged the problem already."""


class GremlinError(Exception):
    """Generic exception raised for gremlin related errors; the base of the others."""

    def __init__(self, value: object) -> None:
        super().__init__(value)
        self.value = value

    def __str__(self) -> str:
        return repr(self.value)


class ProfileError(GremlinError):
    """Raised when an error occurs with a profile related operation."""


class KeyboardError(GremlinError):
    """Raised when an error occurs related to keyboard inputs."""


class MouseError(GremlinError):
    """Raised when an error occurs related to mouse inputs."""


class MissingImplementationError(GremlinError):
    """Raised when a method is not implemented."""


class PluginError(GremlinError):
    """Raised when a script variable is declared wrongly."""
