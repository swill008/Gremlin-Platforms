# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of the binding connection calls (13 S83, S187, S188):
`gremlin_bindings_connect` and `gremlin_bindings_disconnect`.

server.py is over 2,500 lines, so these live here (addendum 2.5). server.py
imports this module last, as it imports more_tools, and calls
register(<server module>); the tools then use that module's _tool, _call and
annotations, so they go through the same client (and the same test fakes) as
every other tool.
"""

from __future__ import annotations

import sys
import types
from collections.abc import Callable
from typing import Annotated, Any

from pydantic import Field

# (function, annotation kind): the kinds are the server's _READ, _CHANGE,
# _CHANGE_SAME and _DESTRUCTIVE.
_TOOLS: list[tuple[Callable[..., Any], str]] = []


def _tool(kind: str) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    def collect(fn: Callable[..., Any]) -> Callable[..., Any]:
        _TOOLS.append((fn, kind))
        return fn

    return collect


def _bound(fn: Callable[..., Any], host: Any) -> Callable[..., Any]:  # noqa: ANN401
    """A copy of `fn` whose `_call` is `host`'s (the server module may be loaded
    more than once, each with its own MCP object and fake client)."""
    names = dict(vars(sys.modules[__name__]))
    names["_call"] = lambda name, /, **args: host._call(name, **args)
    copy = types.FunctionType(
        fn.__code__, names, fn.__name__, fn.__defaults__, fn.__closure__
    )
    copy.__kwdefaults__ = fn.__kwdefaults__
    copy.__annotations__ = dict(fn.__annotations__)
    copy.__doc__ = fn.__doc__
    return copy


def register(host: Any) -> None:  # noqa: ANN401
    """Registers every tool here on the server module `host`."""
    kinds = {
        "read": host._READ,
        "change": host._CHANGE,
        "change_same": host._CHANGE_SAME,
        "destructive": host._DESTRUCTIVE,
    }
    for fn, kind in _TOOLS:
        host._tool(kinds[kind])(_bound(fn, host))


def _call(name: str, /, **args: object) -> str:
    """Replaced by _bound with the host's _call."""
    raise RuntimeError("register() first")


# The server's `wait` argument, in the same words (server.py `_Wait`).
_Wait = Annotated[
    bool | None,
    Field(
        description="true: after the call, wait until the program has settled "
        "(as gremlin_wait_idle does) and add settled to the answer: true once "
        "settled, false when the wait ran out (the change itself was still "
        "made). Leave out to answer at once."
    ),
]


@_tool("destructive")
def gremlin_bindings_connect(
    from_: Annotated[
        str,
        Field(
            alias="from",
            description="A box's id, or a binding's id for its start.",
        ),
    ],
    point: Annotated[
        str | None,
        Field(description="The out point's name (left out for a box with one)."),
    ] = None,
    to: Annotated[str | None, Field(description="The box it goes to.")] = None,
    action: Annotated[
        dict[str, Any] | None,
        Field(
            description='A new box at the end instead of to: {"type": a tag from '
            'gremlin_actions_types, "settings": {..}}.'
        ),
    ] = None,
    order: Annotated[
        int | None,
        Field(ge=1, description="Its place among the point's connections, from 1."),
    ] = None,
    wait: _Wait = None,
) -> str:
    """Draw one connection as the Binding Flow Editor does: from a box (or a
    binding's start) to a box (to), or to a new box (action) made in the same
    step. A loop with no Wait box, or a box that doesn't take what arrives, is
    refused with the reason. Undoable with gremlin_undo. With wait true the
    answer also has settled."""
    return _call(
        "bindings.connect",
        **{"from": from_},
        point=point,
        to=to,
        action=action,
        order=order,
        wait=wait,
    )


@_tool("destructive")
def gremlin_bindings_disconnect(
    id: Annotated[
        str, Field(description="The connection's id, from gremlin_bindings_get.")
    ],
    wait: _Wait = None,
) -> str:
    """Remove one connection; the boxes it joined stay, also one nothing
    reaches any more. Undoable with gremlin_undo. With wait true the answer
    also has settled."""
    return _call("bindings.disconnect", id=id, wait=wait)
