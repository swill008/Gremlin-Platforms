# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of plugins (moved from server.py by subject, job 65; no
change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Any

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import _CHANGE_SAME, _DESTRUCTIVE, _READ, _Confirm, _Wait

_TOOLS = Tools()
_tool = _TOOLS.tool


_PluginId = Annotated[
    str, Field(description="The plugin's id, from gremlin_plugins_list.")
]
_PluginOpt = Annotated[
    str | None, Field(description="Only this plugin (an id from gremlin_plugins_list).")
]


@_tool(_READ)
def gremlin_plugins_list() -> str:
    """The plugins: id, name, maker, whether each is on and why not."""
    return _call("plugins.list")


@_tool(_DESTRUCTIVE)
def gremlin_plugins_enable(
    plugin: _PluginId, confirm: _Confirm = None, wait: _Wait = None
) -> str:
    """Turn a plugin on. This loads the plugin's program file and runs its
    code, so it is refused unless confirm is true. With wait true the answer
    also has settled."""
    return _call("plugins.enable", plugin=plugin, confirm=confirm, wait=wait)


@_tool(_CHANGE_SAME)
def gremlin_plugins_disable(plugin: _PluginId, wait: _Wait = None) -> str:
    """Turn a plugin off: its worker stops and its calls are refused until it is
    turned on again. With wait true the answer also has settled."""
    return _call("plugins.disable", plugin=plugin, wait=wait)


@_tool(_DESTRUCTIVE)
def gremlin_plugins_call(
    plugin: _PluginId,
    method: Annotated[str, Field(description="The plugin method to call.")],
    args: Annotated[
        dict[str, Any] | None, Field(description="The method's arguments.")
    ] = None,
) -> str:
    """Call a method of a plugin that is on, with the same worker and time
    limit as its window. A plan that writes files is returned, not applied:
    applying it needs the Plugins window's own confirmation. A plugin that
    is off is not_ready."""
    return _call("plugins.call", plugin=plugin, method=method, args=args)


@_tool(_READ)
def gremlin_plugins_notices(plugin: _PluginOpt = None) -> str:
    """The notices plugins have raised and not been dismissed."""
    return _call("plugins.notices", plugin=plugin)


@_tool(_CHANGE_SAME)
def gremlin_plugins_dismiss(
    id: Annotated[
        int,
        Field(ge=0, description="The notice's id, from gremlin_plugins_notices."),
    ],
) -> str:
    """Dismiss one plugin notice."""
    return _call("plugins.dismiss", id=id)


@_tool(_READ)
def gremlin_plugins_snapshots(plugin: _PluginOpt = None) -> str:
    """The plugin's keybind snapshots (its snapshots method); the Elite
    Dangerous plugin when none is named."""
    return _call("plugins.snapshots", plugin=plugin)


@_tool(_READ)
def gremlin_plugins_events(
    plugin: _PluginOpt = None,
    limit: Annotated[
        int | None,
        Field(ge=1, le=100, description="How many steps (default 20)."),
    ] = None,
) -> str:
    """The last steps plugins ran with their times: window and API calls and
    the program's pushed calls (event, files_changed, tick)."""
    return _call("plugins.events", plugin=plugin, limit=limit)
