# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The argument types the MCP tool files share, the log line limit and the
kind tokens of their decorators (moved from server.py, job 65; no change).

In the tool files `_READ`, `_CHANGE`, `_CHANGE_SAME` and `_DESTRUCTIVE` are these
tokens; tool_kit.register_ordered gives each tool the server's ToolAnnotations of
its kind, as the decorators in server.py did."""

from __future__ import annotations

from typing import Annotated

from pydantic import Field

# The most log lines a tool reads at once (gremlin_log, gremlin_log_since).
LOG_LINES_MAX = 500

# The decorators' kinds (server.py holds the ToolAnnotations of each).
_READ = "read"
_CHANGE = "change"
_CHANGE_SAME = "change_same"
_DESTRUCTIVE = "destructive"


_Wait = Annotated[
    bool | None,
    Field(
        description="true: after the call, wait until the program has settled "
        "(as gremlin_wait_idle does) and add settled to the answer: true once "
        "settled, false when the wait ran out (the change itself was still "
        "made). Leave out to answer at once."
    ),
]


_Limit = Annotated[
    int | None, Field(ge=1, le=1000, description="Most entries to return.")
]
_After = Annotated[
    int | None,
    Field(
        ge=0,
        description="The marker an earlier answer gave as 'next'; only newer "
        "entries come back.",
    ),
]
_Confirm = Annotated[
    bool | None,
    Field(description="Must be true to go ahead; without it the call is refused."),
]
_WithoutUnfinished = Annotated[
    bool | None,
    Field(
        description="Leave the unfinished boxes out of the save or export, as "
        "the window's \"Save without them\" does (the answer's left_out names "
        "them). For the exits and the QML debug restart only together with "
        "save true; otherwise bad_args."
    ),
]


_Device = Annotated[str, Field(description="A device id or shown name.")]
_DeviceOpt = Annotated[
    str | None, Field(description="A device id or shown name; leave out for all.")
]


_WithoutUnfinished = Annotated[
    bool | None,
    Field(
        description="Leave the unfinished boxes out of the save or export, as "
        "the window's \"Save without them\" does (the answer's left_out names "
        "them). For the exits and the QML debug restart only together with "
        "save true; otherwise bad_args."
    ),
]
