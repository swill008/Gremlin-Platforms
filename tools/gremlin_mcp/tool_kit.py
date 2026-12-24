# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The shared parts of the MCP tool files (job 65): the collector each file
gathers its tools in, the bound copy that runs a tool with the server's _call,
and the registration in the server's order.

The pattern is bindings_tools.py's and more_tools.py's: the server module may
be loaded more than once (the tests do), each with its own MCP object and its
own fake client, so a tool file never keeps a host; register_ordered binds a
fresh copy of every tool to the host it registers on."""

from __future__ import annotations

import types
from collections.abc import Callable, Sequence
from typing import Any


class Tools:
    """The tools of one file: (function, kind), in the order they are written."""

    def __init__(self) -> None:
        self.collected: list[tuple[Callable[..., Any], str]] = []

    def tool(self, kind: str) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
        def collect(fn: Callable[..., Any]) -> Callable[..., Any]:
            self.collected.append((fn, kind))
            return fn

        return collect


def bound(fn: Callable[..., Any], host: Any) -> Callable[..., Any]:  # noqa: ANN401
    """A copy of `fn` whose `_call`, `_call_raw` and `_json` are `host`'s."""
    names = dict(fn.__globals__)
    names["_call"] = lambda name, /, **args: host._call(name, **args)
    names["_call_raw"] = lambda name, /, **args: host._call_raw(name, **args)
    names["_json"] = lambda result: host._json(result)
    copy = types.FunctionType(
        fn.__code__, names, fn.__name__, fn.__defaults__, fn.__closure__
    )
    copy.__kwdefaults__ = fn.__kwdefaults__
    copy.__annotations__ = dict(fn.__annotations__)
    copy.__doc__ = fn.__doc__
    return copy


def register_ordered(
    host: Any,  # noqa: ANN401
    modules: Sequence[Any],
    order: Sequence[str],
) -> None:
    """Registers the tools of `modules` on the server module `host`, in
    `order`, each with the server's annotations of its kind, and keeps each as
    `host.<name>` (as the decorators in server.py did). Every tool must be in
    `order` once, and `order` may name no other: a missing or doubled tool
    fails at import."""
    found: dict[str, tuple[Callable[..., Any], str]] = {}
    for module in modules:
        for fn, kind in module._TOOLS.collected:
            assert fn.__name__ not in found, f"{fn.__name__} is in two tool files"
            found[fn.__name__] = (fn, kind)
    assert len(set(order)) == len(order), "a tool is twice in the order"
    assert set(found) == set(order), (
        sorted(set(found) - set(order)),
        sorted(set(order) - set(found)),
    )
    kinds = {
        "read": host._READ,
        "change": host._CHANGE,
        "change_same": host._CHANGE_SAME,
        "destructive": host._DESTRUCTIVE,
    }
    for name in order:
        fn, kind = found[name]
        tool = bound(fn, host)
        host._tool(kinds[kind])(tool)
        setattr(host, name, tool)


def _call(name: str, /, **args: object) -> str:
    """Replaced by bound with the host's _call."""
    raise RuntimeError("register_ordered() first")


def _call_raw(name: str, /, **args: object) -> object:
    """Replaced by bound with the host's _call_raw."""
    raise RuntimeError("register_ordered() first")


def _json(result: object) -> str:
    """Replaced by bound with the host's _json."""
    raise RuntimeError("register_ordered() first")
