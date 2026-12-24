# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""MCP server for the Gremlin-Platforms control API (development only).

One tool per API call (spec page 13, S10; more_tools.py adds the generic
gremlin_call and the Future rows' tools). Every call
goes through mcp_ctl_client (this folder's pipe client, shared with the tests),
the only code that knows the pipe's protocol; this file knows nothing about
pipes. Started by Claude Code from the project's .mcp.json over stdio:

    python tools/gremlin_mcp/server.py

The program must be running with Options > General > "Allow control from
other programs" switched on.
"""

from __future__ import annotations

import json
import pathlib
import sys
from collections.abc import Callable
from typing import Any, Protocol

if __name__ == "__main__" and "--selftest" in sys.argv[1:]:
    # Before the mcp imports: the check must report a missing mcp package.
    import selftest

    sys.exit(selftest.run())

from mcp.server.mcpserver import MCPServer
from mcp.server.mcpserver.exceptions import ToolError
from mcp.types import ToolAnnotations
from pydantic import ConfigDict, model_validator

# The server may be started from anywhere: its own folder (mcp_ctl_client,
# pipe_wire) goes on the path.
_HERE = str(pathlib.Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)


_INSTRUCTIONS = (
    "Reads and controls a running Gremlin-Platforms (joystick remapper) on "
    "this PC through its control API. Use these tools to read the program's "
    "state, devices, settings and logs, to look at, screenshot and drive its "
    "windows, and to start and stop the profile while testing the program. The "
    "program must be running with Options > General > 'Allow control from "
    "other programs' switched on; otherwise every tool returns an error "
    "saying so. Windows are named by their shown title (case-insensitive). "
    "Menu command ids come from gremlin_commands. Errors end with the "
    "program's error code, e.g. '(code: not_found)'."
)

mcp = MCPServer("gremlin", instructions=_INSTRUCTIONS)

# The log line limit lives with the tools that use it; kept here by name too.
from tool_types import LOG_LINES_MAX  # noqa: E402, F401

# S31: the program is local (never open-world); read-only tools only read.
_READ = ToolAnnotations(
    read_only_hint=True, idempotent_hint=True, open_world_hint=False
)
_CHANGE = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=False,
    idempotent_hint=False,
    open_world_hint=False,
)
_CHANGE_SAME = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=False,
    idempotent_hint=True,
    open_world_hint=False,
)
_DESTRUCTIVE = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=True,
    idempotent_hint=False,
    open_world_hint=False,
)


def _strict(name: str) -> None:
    """Make a registered tool refuse unknown arguments and publish
    additionalProperties: false. The SDK drops unknown keys silently, so a
    misspelled optional argument (trace_on's category) would run the call
    without it."""
    tool = mcp._tool_manager.get_tool(name)  # the SDK has no public getter
    assert tool is not None, name
    base = tool.fn_metadata.arg_model
    allowed = sorted(f.alias or n for n, f in base.model_fields.items())
    takes = ", ".join(f"'{a}'" for a in allowed) or "no arguments"

    class Strict(base):  # type: ignore[valid-type,misc]
        model_config = ConfigDict(extra="forbid", hide_input_in_errors=True)

        @model_validator(mode="before")
        @classmethod
        def _known_arguments(cls, data: Any) -> Any:  # noqa: ANN401
            if isinstance(data, dict):
                unknown = sorted(set(data) - set(allowed))
                if unknown:
                    names = ", ".join(f"'{u}'" for u in unknown)
                    raise ValueError(
                        f"{name} has no argument {names}; it takes {takes}."
                    )
            return data

    Strict.__name__ = base.__name__
    tool.fn_metadata.arg_model = Strict
    tool.parameters = Strict.model_json_schema(by_alias=True)


def _tool(
    annotations: ToolAnnotations,
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Register a text tool with its hints and a strict input schema."""

    def register(fn: Callable[..., Any]) -> Callable[..., Any]:
        mcp.add_tool(fn, annotations=annotations, structured_output=False)
        _strict(fn.__name__)
        return fn

    return register


class _Client(Protocol):
    call_timeout_s: float

    def call(self, name: str, /, **args: object) -> object: ...


def _connect() -> _Client:
    """A connected control-pipe client (a fresh one per call: the program
    may have restarted since the last call)."""
    import mcp_ctl_client

    # "mcp" is the API row's caller name (13 S138).
    return mcp_ctl_client.connect(client_name="mcp")


def _error_text(exc: Exception) -> str:
    """The client's message with its error code (S25)."""
    text = str(exc) or type(exc).__name__
    code = getattr(exc, "code", None)
    return f"{text} (code: {code})" if code else text


def _call_raw(name: str, /, _wait_s: float | None = None, **args: object) -> object:
    """Make one API call; errors become tool errors (isError results)
    carrying the program's text and code. _wait_s: how long this call may
    take (a longer wait than the client's default, for a call that runs that
    long by design)."""
    args = {k: v for k, v in args.items() if v is not None}
    try:
        conn = _connect()
        try:
            if _wait_s is not None and hasattr(conn, "call_timeout_s"):
                conn.call_timeout_s = max(float(conn.call_timeout_s), _wait_s)
            return conn.call(name, **args)
        finally:
            close = getattr(conn, "close", None)
            if callable(close):
                close()
    except ToolError:
        raise
    except Exception as exc:
        raise ToolError(_error_text(exc)) from exc


def _json(result: object) -> str:
    return json.dumps(result, indent=1, ensure_ascii=False, default=str)


def _call(name: str, /, _wait_s: float | None = None, **args: object) -> str:
    """One API call; the result as JSON text."""
    return _json(_call_raw(name, _wait_s=_wait_s, **args))


# State ---------------------------------------------------------------------


# Run -----------------------------------------------------------------------


# Profile -------------------------------------------------------------------


# Menu commands -------------------------------------------------------------


# Options -------------------------------------------------------------------


# Tracing and logs ----------------------------------------------------------


# Windows -------------------------------------------------------------------


# Batch 1 (2026-12-19): program, waits, profile data, plugins, information, live
# input and output, and more window tools. Every one is a plain call with the
# program's own safety (13 S60 onwards); test.* calls have no tool.


# Program -------------------------------------------------------------------


# Events, waits and the batch ----------------------------------------------


# Plugins -------------------------------------------------------------------


# Profile data --------------------------------------------------------------


# Information ---------------------------------------------------------------


# Live input and output -----------------------------------------------------


# More window tools ---------------------------------------------------------


# Batch 2 (2026-12-19, Tier 2; spec 13 S85 onwards, D-CONTROL-API-2): trace and
# performance, support, options and Help, devices and modules, device packs and
# the Library, profile parts, Logical Device and Xbox. Argument names follow the
# batch 2 studies (claude/plans/2026-12-19-control-api/study2-*.md) and are
# rechecked against the calls' CallSpecs when the batch is merged.


# Trace and performance -----------------------------------------------------


# Support, options and Help ---------------------------------------------------


# Devices, modules and calibration -------------------------------------------


# Device packs and the Library -----------------------------------------------


# Profile parts: settings, scripts, modes -------------------------------------


# Logical Device and Xbox -----------------------------------------------------


# The tools, by subject in the *_tools.py files (job 65), register in this order:
# the order clients see in tools/list, as it was before the split.
_ORDER = (
    "gremlin_state",
    "gremlin_devices",
    "gremlin_run_start",
    "gremlin_run_stop",
    "gremlin_profile_load",
    "gremlin_profile_save",
    "gremlin_commands",
    "gremlin_run_command",
    "gremlin_actions",
    "gremlin_action_run",
    "gremlin_option_get",
    "gremlin_option_set",
    "gremlin_options_list",
    "gremlin_trace_on",
    "gremlin_trace_off",
    "gremlin_trace_status",
    "gremlin_log",
    "gremlin_windows",
    "gremlin_window_open",
    "gremlin_window_close",
    "gremlin_window_read",
    "gremlin_window_screenshot",
    "gremlin_window_press",
    "gremlin_window_type",
    "gremlin_window_key",
    "gremlin_window_click",
    "gremlin_window_drag",
    "gremlin_window_resize",
    "gremlin_window_set",
    "gremlin_program_exit",
    "gremlin_program_restart",
    "gremlin_program_version",
    "gremlin_program_paths",
    "gremlin_events_tail",
    "gremlin_wait_until",
    "gremlin_wait_idle",
    "gremlin_api_batch",
    "gremlin_log_mark",
    "gremlin_log_since",
    "gremlin_plugins_list",
    "gremlin_plugins_enable",
    "gremlin_plugins_disable",
    "gremlin_plugins_call",
    "gremlin_plugins_notices",
    "gremlin_plugins_dismiss",
    "gremlin_plugins_snapshots",
    "gremlin_plugins_events",
    "gremlin_profile_state",
    "gremlin_profile_get",
    "gremlin_profile_export",
    "gremlin_profile_import",
    "gremlin_undo",
    "gremlin_redo",
    "gremlin_undo_list",
    "gremlin_bindings_list",
    "gremlin_bindings_get",
    "gremlin_bindings_add",
    "gremlin_bindings_set",
    "gremlin_bindings_remove",
    "gremlin_bindings_move",
    "gremlin_actions_types",
    "gremlin_modes_list",
    "gremlin_modes_switch",
    "gremlin_health_list",
    "gremlin_history_list",
    "gremlin_history_restore",
    "gremlin_search_query",
    "gremlin_library_list",
    "gremlin_library_get",
    "gremlin_library_apply",
    "gremlin_modules_get",
    "gremlin_settings_get",
    "gremlin_settings_flush",
    "gremlin_drivers_status",
    "gremlin_osc_send",
    "gremlin_osc_recent",
    "gremlin_vjoy_read",
    "gremlin_inputs_read",
    "gremlin_outputs_recent",
    "gremlin_outputs_held",
    "gremlin_outputs_release_all",
    "gremlin_input_simulate",
    "gremlin_run_pause",
    "gremlin_run_resume",
    "gremlin_window_popups",
    "gremlin_menu_read",
    "gremlin_window_errors",
    "gremlin_window_wait",
    "gremlin_window_find",
    "gremlin_window_scroll",
    "gremlin_window_close_all",
    "gremlin_trace_read",
    "gremlin_trace_set",
    "gremlin_trace_controls",
    "gremlin_perf_response",
    "gremlin_perf_memory",
    "gremlin_facts_read",
    "gremlin_facts_keep",
    "gremlin_facts_compare",
    "gremlin_qml_objects",
    "gremlin_qml_objects_now",
    "gremlin_qml_debug_status",
    "gremlin_qml_debug_start",
    "gremlin_perf_latency",
    "gremlin_threads_list",
    "gremlin_program_ping",
    "gremlin_support_bundle",
    "gremlin_updates_status",
    "gremlin_whatsnew_list",
    "gremlin_whatsnew_get",
    "gremlin_options_changed",
    "gremlin_help_get",
    "gremlin_help_search",
    "gremlin_claims_list",
    "gremlin_module_set",
    "gremlin_calibration_get",
    "gremlin_calibration_set",
    "gremlin_calibration_save",
    "gremlin_hidhide_state",
    "gremlin_devices_info",
    "gremlin_devices_rescan",
    "gremlin_ssm_status",
    "gremlin_ssm_test",
    "gremlin_device_export",
    "gremlin_device_import",
    "gremlin_library_save",
    "gremlin_library_copy",
    "gremlin_library_swap",
    "gremlin_profile_settings",
    "gremlin_scripts_list",
    "gremlin_scripts_set",
    "gremlin_modes_add",
    "gremlin_modes_rename",
    "gremlin_modes_remove",
    "gremlin_logical_read",
    "gremlin_xbox_pads",
    "gremlin_xbox_read",
)


# The tool files, then the tools of the Future rows (more_tools.py) and the binding
# connection tools (bindings_tools.py) go last: they use this module's helpers and
# register through them.
import bindings_tools  # noqa: E402
import device_tools  # noqa: E402
import diag_tools  # noqa: E402
import io_tools  # noqa: E402
import library_tools  # noqa: E402
import more_tools  # noqa: E402
import plugin_tools  # noqa: E402
import profile_tools  # noqa: E402
import program_tools  # noqa: E402
import run_trace_tools  # noqa: E402
import tool_kit  # noqa: E402
import window_tools  # noqa: E402

tool_kit.register_ordered(
    sys.modules[__name__],
    (
        device_tools,
        diag_tools,
        io_tools,
        library_tools,
        plugin_tools,
        profile_tools,
        program_tools,
        run_trace_tools,
        window_tools,
    ),
    _ORDER,
)
bindings_tools.register(sys.modules[__name__])
more_tools.register(sys.modules[__name__])


if __name__ == "__main__":
    mcp.run("stdio")
