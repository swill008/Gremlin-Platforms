# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP server (tools/gremlin_mcp/server.py): one tool per API call, each
mapped to the right control-pipe client call; errors come back as tool errors
carrying the client's message and code; hints, strict schemas, the log limit
and the screenshot picture (page 13, S10, S25, S30, S31)."""

from __future__ import annotations

import asyncio
import base64
import importlib.util
import json
import pathlib
import sys
from types import ModuleType
from typing import Any

import pytest

pytest.importorskip("mcp.server.mcpserver")

from mcp.server.mcpserver.exceptions import ToolError  # noqa: E402

_SERVER = (
    pathlib.Path(__file__).resolve().parents[2] / "tools" / "gremlin_mcp" / "server.py"
)


def _load() -> ModuleType:
    spec = importlib.util.spec_from_file_location("gremlin_mcp_server", _SERVER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


server = _load()


# tool -> (arguments, API call, arguments the client gets)
_CASES: dict[str, tuple[dict[str, Any], str, dict[str, Any]]] = {
    "gremlin_state": ({}, "state", {}),
    "gremlin_devices": ({}, "devices", {}),
    "gremlin_run_start": ({}, "run.start", {}),
    "gremlin_run_stop": ({}, "run.stop", {}),
    "gremlin_profile_load": (
        {"path": "C:/p/x.xml"},
        "profile.load",
        {"path": "C:/p/x.xml"},
    ),
    "gremlin_profile_save": (
        {"without_unfinished": True, "confirm": True},
        "profile.save",
        {"without_unfinished": True, "confirm": True},
    ),
    "gremlin_commands": ({}, "commands", {}),
    "gremlin_run_command": (
        {"id": "tools.history"},
        "command.run",
        {"id": "tools.history"},
    ),
    "gremlin_option_get": ({"key": "a/b/c"}, "option.get", {"key": "a/b/c"}),
    "gremlin_option_set": (
        {"key": "a/b/c", "value": True},
        "option.set",
        {"key": "a/b/c", "value": True},
    ),
    "gremlin_options_list": ({}, "options.list", {}),
    "gremlin_trace_on": ({"category": "output"}, "trace.on", {"category": "output"}),
    "gremlin_trace_off": ({}, "trace.off", {}),
    "gremlin_trace_status": ({}, "trace.status", {}),
    "gremlin_log": (
        {"which": "trace", "lines": 5},
        "log",
        {"which": "trace", "lines": 5},
    ),
    "gremlin_windows": ({}, "window.list", {}),
    # The action list (13 S118, S128).
    "gremlin_actions": (
        {"window": "Main", "page": "bindings"},
        "action.list",
        {"window": "Main", "page": "bindings"},
    ),
    "gremlin_action_run": (
        {
            "window": "Main",
            "action": "bindings.select",
            "args": {"row": 2},
            "confirm": True,
        },
        "action.run",
        {
            "window": "Main",
            "action": "bindings.select",
            "args": {"row": 2},
            "confirm": True,
        },
    ),
    "gremlin_window_open": (
        {"id": "tools.health"},
        "window.open",
        {"id": "tools.health"},
    ),
    "gremlin_window_close": (
        {"window": "Health"},
        "window.close",
        {"window": "Health"},
    ),
    "gremlin_window_read": ({"window": "Health"}, "window.read", {"window": "Health"}),
    # The window tools (13 S39-S44).
    "gremlin_window_key": (
        {"window": "History", "keys": "Ctrl+F", "item": "searchBox"},
        "window.key",
        {"window": "History", "keys": "Ctrl+F", "item": "searchBox"},
    ),
    "gremlin_window_click": (
        {"window": "History", "at": [10, 20], "button": "right", "count": 2},
        "window.click",
        {"window": "History", "at": [10, 20], "button": "right", "count": 2},
    ),
    "gremlin_window_drag": (
        {"window": "Curve", "start": "handle", "end": [50, 60]},
        "window.drag",
        {"window": "Curve", "from": "handle", "to": [50, 60]},
    ),
    "gremlin_window_resize": (
        {"window": "Options", "width": 800, "height": 600},
        "window.resize",
        {"window": "Options", "width": 800, "height": 600},
    ),
    "gremlin_window_set": (
        {"window": "Options", "item": "modeBox", "value": "Flying"},
        "window.set",
        {"window": "Options", "item": "modeBox", "value": "Flying"},
    ),
    "gremlin_window_screenshot": (
        {"window": "Health", "path": "C:/shots/h.png"},
        "window.screenshot",
        {"window": "Health", "path": "C:/shots/h.png"},
    ),
    "gremlin_window_press": (
        {"window": "Health", "button": "Close"},
        "window.press",
        {"window": "Health", "button": "Close"},
    ),
    "gremlin_window_type": (
        {"window": "Search", "field": "query", "text": "vJoy"},
        "window.type",
        {"window": "Search", "field": "query", "text": "vJoy"},
    ),
}


def _same(
    name: str, args: dict[str, Any]
) -> tuple[dict[str, Any], str, dict[str, Any]]:
    """A tool whose arguments reach the call unchanged."""
    return (args, name, args)


# Control API batch 1 (13 S60 onwards): tool -> (arguments, call, arguments sent).
# A tool's default (log_since's "system", profile_get's "summary") is sent too.
_CASES.update(
    {
        "gremlin_program_exit": _same(
            "program.exit", {"save": True, "without_unfinished": True}
        ),
        "gremlin_program_restart": _same(
            "program.restart", {"save": True, "without_unfinished": True}
        ),
        "gremlin_program_version": ({}, "program.version", {}),
        "gremlin_program_paths": ({}, "program.paths", {}),
        "gremlin_events_tail": _same(
            "events.tail", {"after": 5, "kinds": ["run"], "limit": 10}
        ),
        "gremlin_wait_until": _same(
            "wait.until",
            {
                "what": "state",
                "field": "run",
                "equals": "running",
                "args": {},
                "timeout_s": 5.0,
                "interval_ms": 100,
            },
        ),
        "gremlin_wait_idle": _same("wait.idle", {"timeout_s": 2.0}),
        "gremlin_api_batch": _same(
            "api.batch",
            {"calls": [{"call": "state", "args": {}}], "stop_on_error": True},
        ),
        "gremlin_log_mark": _same("log.mark", {"text": "step 1"}),
        "gremlin_log_since": (
            {"after": 7, "contains": "API:", "lines": 20},
            "log.since",
            {"after": 7, "which": "system", "contains": "API:", "lines": 20},
        ),
        "gremlin_plugins_list": ({}, "plugins.list", {}),
        "gremlin_plugins_enable": _same(
            "plugins.enable", {"plugin": "elite", "confirm": True}
        ),
        "gremlin_plugins_disable": _same("plugins.disable", {"plugin": "elite"}),
        "gremlin_plugins_call": _same(
            "plugins.call", {"plugin": "elite", "method": "plan", "args": {"a": 1}}
        ),
        "gremlin_plugins_notices": _same("plugins.notices", {"plugin": "elite"}),
        "gremlin_plugins_dismiss": _same("plugins.dismiss", {"id": 4}),
        "gremlin_plugins_snapshots": _same("plugins.snapshots", {"plugin": "elite"}),
        "gremlin_plugins_events": _same(
            "plugins.events", {"plugin": "elite", "limit": 3}
        ),
        "gremlin_profile_state": ({}, "profile.state", {}),
        "gremlin_profile_get": ({}, "profile.get", {"part": "summary"}),
        "gremlin_profile_export": _same(
            "profile.export",
            {
                "path": "C:/p/copy.xml",
                "overwrite": True,
                "without_unfinished": True,
                "confirm": True,
            },
        ),
        "gremlin_profile_import": (
            {"path": "C:/p/o.xml"},
            "profile.import",
            {"path": "C:/p/o.xml", "mode": "merge"},
        ),
        "gremlin_undo": _same("undo", {"scope": "plugin", "plugin": "elite"}),
        "gremlin_redo": ({}, "redo", {}),
        "gremlin_undo_list": ({}, "undo.list", {}),
        "gremlin_bindings_list": _same(
            "bindings.list",
            {"device": "Stick", "input": {"type": "button", "id": 3}, "limit": 20},
        ),
        "gremlin_bindings_get": _same("bindings.get", {"id": "abc"}),
        "gremlin_bindings_add": _same(
            "bindings.add",
            {
                "device": "Stick",
                "input": {"type": "button", "id": 3},
                "action": {"type": "map-to-vjoy", "settings": {"vjoy-input-id": 5}},
                "behavior": "button",
            },
        ),
        "gremlin_bindings_set": _same(
            "bindings.set", {"id": "abc", "settings": {"vjoy-input-id": 6}}
        ),
        "gremlin_bindings_remove": _same("bindings.remove", {"id": "abc"}),
        "gremlin_bindings_move": _same("bindings.move", {"id": "abc", "to": 0}),
        "gremlin_bindings_connect": _same(
            "bindings.connect",
            {
                "from": "abc",
                "point": "long",
                "action": {"type": "map-to-vjoy", "settings": {}},
                "order": 1,
            },
        ),
        "gremlin_bindings_disconnect": _same("bindings.disconnect", {"id": "c1"}),
        "gremlin_actions_types": _same(
            "actions.types", {"input": "axis", "details": True}
        ),
        "gremlin_modes_list": ({}, "modes.list", {}),
        "gremlin_modes_switch": _same("modes.switch", {"mode": "Flight"}),
        "gremlin_health_list": _same("health.list", {"check": "notFound"}),
        "gremlin_history_list": _same("history.list", {"area": "profile", "limit": 5}),
        "gremlin_history_restore": (
            {"id": "h1", "discard": True},
            "history.restore",
            {"id": "h1", "which": "before", "discard": True},
        ),
        "gremlin_search_query": _same(
            "search.query", {"query": "vjoy", "source": "all", "regex": True}
        ),
        "gremlin_library_list": _same("library.list", {"search": "stick"}),
        "gremlin_library_get": _same("library.get", {"key": "k", "part": "plan"}),
        "gremlin_library_apply": _same(
            "library.apply", {"key": "k", "edits": "drop", "confirm": True}
        ),
        "gremlin_modules_get": _same("modules.get", {"device": "Stick"}),
        "gremlin_settings_get": _same("settings.get", {"prefix": "global/control"}),
        "gremlin_settings_flush": ({}, "settings.flush", {}),
        "gremlin_drivers_status": _same("drivers.status", {"devices": False}),
        "gremlin_osc_send": _same(
            "osc.send",
            {"target": "t1", "address": "/x/y", "args": [{"type": "f", "value": 0.5}]},
        ),
        "gremlin_osc_recent": _same("osc.recent", {"after": 2, "direction": "in"}),
        "gremlin_vjoy_read": _same("vjoy.read", {"vjoy": 1}),
        "gremlin_inputs_read": _same("inputs.read", {"device": "Stick"}),
        "gremlin_outputs_recent": _same(
            "outputs.recent", {"after": 4, "kinds": ["vjoy", "xbox", "keyboard"]}
        ),
        "gremlin_outputs_held": ({}, "outputs.held", {}),
        "gremlin_outputs_release_all": _same("outputs.release_all", {"confirm": True}),
        "gremlin_input_simulate": _same(
            "input.simulate",
            {"device": "Stick", "kind": "hat", "id": 3, "value": [0, 1]},
        ),
        "gremlin_run_pause": ({}, "run.pause", {}),
        "gremlin_run_resume": ({}, "run.resume", {}),
        "gremlin_window_popups": ({}, "window.popups", {}),
        "gremlin_menu_read": _same("menu.read", {"window": "Health", "menu": "m"}),
        "gremlin_window_errors": _same(
            "window.errors",
            {"since": 3, "clear": True, "all": True, "component": "X", "allow": ["a"]},
        ),
        "gremlin_window_wait": _same(
            "window.wait",
            {"window": "Health", "item": "closeButton", "timeout_ms": 2000},
        ),
        "gremlin_window_find": _same(
            "window.find", {"window": "Health", "item": "ok", "by": "text", "limit": 5}
        ),
        "gremlin_window_scroll": _same(
            "window.scroll", {"window": "Health", "to": "bottom"}
        ),
        "gremlin_window_close_all": ({}, "window.close_all", {}),
    }
)

# Control API batch 2 (13 S85 onwards): argument names from the batch 2 studies;
# recheck against the CallSpecs at the merge.
_CASES.update(
    {
        "gremlin_trace_read": _same(
            "trace.read",
            {
                "after": 3,
                "points": ["RESPONSE"],
                "find": "x",
                "warnings": True,
                "limit": 9,
            },
        ),
        "gremlin_trace_set": _same(
            "trace.set",
            {
                "devices": {"abc": True},
                "controls": [{"device": "abc", "kind": "axis", "id": 1, "on": True}],
                "oos": {"abc": False},
                "rows": {"hidhide": True},
                "axis_rate": 5.0,
                "keep_on": True,
            },
        ),
        "gremlin_trace_controls": _same("trace.controls", {"device": "Stick"}),
        "gremlin_perf_response": ({}, "perf.response", {}),
        "gremlin_perf_latency": _same(
            "perf.latency",
            {
                "device": "Stick",
                "kind": "button",
                "id": 1,
                "value": True,
                "count": 5,
                "confirm": True,
            },
        ),
        "gremlin_threads_list": ({}, "threads.list", {}),
        "gremlin_program_ping": _same("program.ping", {"timeout_s": 3.0}),
        "gremlin_support_bundle": _same(
            "support.bundle",
            {"path": "C:/d/x.zip", "include_profile": True, "confirm": True},
        ),
        "gremlin_updates_status": ({}, "updates.status", {}),
        "gremlin_whatsnew_list": _same("whatsnew.list", {"limit": 5, "offset": 1}),
        "gremlin_whatsnew_get": _same(
            "whatsnew.get", {"version": "2.0.6", "html": True}
        ),
        "gremlin_options_changed": _same(
            "options.changed", {"section": "global", "include_hidden": True}
        ),
        "gremlin_help_get": _same("help.get", {"topic": "plugins", "html": True}),
        "gremlin_help_search": _same(
            "help.search", {"text": "vjoy", "chapter": "devices", "limit": 5}
        ),
        "gremlin_claims_list": _same(
            "claims.list",
            {
                "device": "Stick",
                "kind": "input",
                "check": {"device": "Stick", "type": "axis", "id": 1},
            },
        ),
        "gremlin_module_set": _same(
            "module.set",
            {
                "device": "Stick",
                "claims": {"axes": [1]},
                "mode": "add",
                "names": {"1": ""},
            },
        ),
        "gremlin_calibration_get": _same(
            "calibration.get", {"device": "Stick", "axis": 1}
        ),
        "gremlin_calibration_set": _same(
            "calibration.set",
            {"device": "Stick", "axis": 1, "low": -100, "high": 100, "save": True},
        ),
        "gremlin_calibration_save": _same("calibration.save", {"device": "Stick"}),
        "gremlin_hidhide_state": _same("hidhide.state", {"devices": True}),
        "gremlin_devices_info": _same("devices.info", {"device": "Stick"}),
        "gremlin_devices_rescan": _same("devices.rescan", {"settle": True}),
        "gremlin_ssm_status": ({}, "ssm.status", {}),
        "gremlin_ssm_test": _same("ssm.test", {"action": "start", "seconds": 5}),
        "gremlin_device_export": _same(
            "device.export", {"device": "Stick", "path": "C:/p/x.gmap", "peek": True}
        ),
        "gremlin_device_import": _same(
            "device.import", {"path": "C:/p/x.gmap", "target": "new", "confirm": True}
        ),
        "gremlin_library_save": _same(
            "library.save", {"device": "k", "name": "n", "profile": "none"}
        ),
        "gremlin_library_copy": _same(
            "library.copy",
            {
                "source": "a",
                "target": "b",
                "parts": ["setup", "bindings"],
                "confirm": True,
            },
        ),
        "gremlin_library_swap": _same(
            "library.swap", {"first": "a", "second": "b", "confirm": True}
        ),
        "gremlin_profile_settings": _same(
            "profile.settings", {"set": {"startup_mode": "Default"}}
        ),
        "gremlin_scripts_list": ({}, "scripts.list", {}),
        "gremlin_scripts_set": _same("scripts.set", {"script": 0, "set": {"speed": 3}}),
        "gremlin_modes_add": _same(
            "modes.add", {"name": "Flight", "parent": "Default"}
        ),
        "gremlin_modes_rename": _same(
            "modes.rename", {"mode": "Flight", "name": "Fly"}
        ),
        "gremlin_modes_remove": _same("modes.remove", {"mode": "Fly", "confirm": True}),
        "gremlin_logical_read": _same("logical.read", {"control": "x", "kind": "axis"}),
        "gremlin_xbox_pads": ({}, "xbox.pads", {}),
        "gremlin_xbox_read": _same("xbox.read", {"pad": 1}),
        # Build now (13 S131-S135).
        "gremlin_perf_memory": _same(
            "perf.memory", {"windows": True, "breakdown": True, "release": True}
        ),
        "gremlin_facts_read": _same("facts.read", {"section": "memory"}),
        "gremlin_facts_keep": _same("facts.keep", {"name": "before tray"}),
        "gremlin_facts_compare": _same("facts.compare", {"a": "before", "b": "now"}),
        "gremlin_qml_objects": _same(
            "qml.objects", {"mark": True, "since": False, "top": 30}
        ),
        "gremlin_qml_objects_now": _same("qml.objects.now", {"top": 50}),
        "gremlin_qml_debug_status": ({}, "qml.debug.status", {}),
        "gremlin_qml_debug_start": _same(
            "qml.debug.start",
            {
                "services": "profiler",
                "transport": "tcp",
                "save": True,
                "without_unfinished": True,
                "confirm": True,
            },
        ),
    }
)


class _FakeClient:
    def __init__(self, result: Any = None, error: Exception | None = None) -> None:  # noqa: ANN401
        self.calls: list[tuple[str, dict[str, Any]]] = []
        self.closed = False
        self._result = result
        self._error = error

    def call(self, name: str, /, **args: Any) -> Any:  # noqa: ANN401
        self.calls.append((name, args))
        if self._error is not None:
            raise self._error
        return self._result

    def close(self) -> None:
        self.closed = True


def _text(result: Any) -> str:  # noqa: ANN401
    return result.content[0].text


# The Future rows' tools live in more_tools.py; test_gremlin_mcp_more.py checks them.
_MORE = {fn.__name__ for fn, _ in server.more_tools._TOOLS}


def test_lists_one_tool_per_call() -> None:
    tools = asyncio.run(server.mcp.list_tools())
    assert sorted(t.name for t in tools if t.name not in _MORE) == sorted(_CASES)
    for tool in tools:
        assert tool.description and len(tool.description) > 20, tool.name


def test_every_tool_that_takes_without_unfinished_has_a_case_sending_it() -> None:
    """13 S20, S61, S69: the save, the exits, the QML debug restart and the export."""
    tools = asyncio.run(server.mcp.list_tools())
    takes = sorted(
        t.name
        for t in tools
        if "without_unfinished" in (t.input_schema.get("properties") or {})
    )
    assert takes == [
        "gremlin_profile_export",
        "gremlin_profile_save",
        "gremlin_program_exit",
        "gremlin_program_restart",
        "gremlin_qml_debug_start",
    ]
    for tool in takes:
        arguments, _, expected = _CASES[tool]
        assert arguments.get("without_unfinished") is True, tool
        assert expected.get("without_unfinished") is True, tool


@pytest.mark.parametrize("tool", sorted(_CASES))
def test_tool_maps_to_client_call(tool: str, monkeypatch: pytest.MonkeyPatch) -> None:
    arguments, call, expected = _CASES[tool]
    fake = _FakeClient(result={"ok": tool})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    result = asyncio.run(server.mcp.call_tool(tool, arguments))
    assert fake.calls == [(call, expected)]
    assert fake.closed
    assert json.loads(_text(result)) == {"ok": tool}


def test_client_error_is_a_tool_error_with_its_message(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake = _FakeClient(error=RuntimeError("Gremlin-Platforms isn't running"))
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(ToolError, match="isn't running"):
        asyncio.run(server.mcp.call_tool("gremlin_state", {}))
    assert fake.closed


def test_connect_error_is_a_tool_error(monkeypatch: pytest.MonkeyPatch) -> None:
    def refuse() -> Any:  # noqa: ANN401
        raise RuntimeError("Control from other programs is off in Options")

    monkeypatch.setattr(server, "_connect", refuse)
    with pytest.raises(ToolError, match="is off in Options"):
        asyncio.run(server.mcp.call_tool("gremlin_run_start", {}))


def test_default_connect_uses_the_pipe_client(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    """With no program (no endpoint file) the real client's message comes
    back as the tool error."""
    import mcp_ctl_client as client  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)

    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    monkeypatch.setenv(client.ENDPOINT_ENV, str(tmp_path / "missing.json"))
    with pytest.raises(ToolError) as info:
        asyncio.run(server.mcp.call_tool("gremlin_state", {}))
    assert client.NOT_RUNNING_TEXT in str(info.value)


# S31 hints ------------------------------------------------------------------

_READ_ONLY = {
    "gremlin_state",
    "gremlin_devices",
    "gremlin_commands",
    "gremlin_option_get",
    "gremlin_options_list",
    "gremlin_trace_status",
    "gremlin_log",
    "gremlin_windows",
    "gremlin_window_read",
    "gremlin_actions",
    # batch 1
    "gremlin_program_version",
    "gremlin_program_paths",
    "gremlin_events_tail",
    "gremlin_wait_until",
    "gremlin_wait_idle",
    "gremlin_log_since",
    "gremlin_plugins_list",
    "gremlin_plugins_notices",
    "gremlin_plugins_snapshots",
    "gremlin_plugins_events",
    "gremlin_profile_state",
    "gremlin_profile_get",
    "gremlin_undo_list",
    "gremlin_bindings_list",
    "gremlin_bindings_get",
    "gremlin_actions_types",
    "gremlin_modes_list",
    "gremlin_health_list",
    "gremlin_history_list",
    "gremlin_search_query",
    "gremlin_library_list",
    "gremlin_library_get",
    "gremlin_modules_get",
    "gremlin_settings_get",
    "gremlin_drivers_status",
    "gremlin_osc_recent",
    "gremlin_vjoy_read",
    "gremlin_inputs_read",
    "gremlin_outputs_held",
    "gremlin_window_popups",
    "gremlin_menu_read",
    "gremlin_window_errors",
    "gremlin_window_wait",
    "gremlin_window_find",
    # batch 2
    "gremlin_trace_read",
    "gremlin_trace_controls",
    "gremlin_perf_response",
    "gremlin_threads_list",
    "gremlin_program_ping",
    "gremlin_updates_status",
    "gremlin_whatsnew_list",
    "gremlin_whatsnew_get",
    "gremlin_options_changed",
    "gremlin_help_get",
    "gremlin_help_search",
    "gremlin_claims_list",
    "gremlin_calibration_get",
    "gremlin_hidhide_state",
    "gremlin_devices_info",
    "gremlin_ssm_status",
    "gremlin_scripts_list",
    "gremlin_logical_read",
    "gremlin_xbox_pads",
    "gremlin_xbox_read",
    # build now
    "gremlin_perf_memory",
    "gremlin_facts_read",
    "gremlin_facts_compare",
    "gremlin_qml_objects",
    "gremlin_qml_objects_now",
    "gremlin_qml_debug_status",
}
_DESTRUCTIVE = {
    "gremlin_profile_load",
    "gremlin_profile_save",
    "gremlin_run_command",
    "gremlin_action_run",
    "gremlin_window_press",
    "gremlin_window_type",
    "gremlin_window_key",
    "gremlin_window_click",
    "gremlin_window_drag",
    "gremlin_window_set",
    # batch 1
    "gremlin_program_exit",
    "gremlin_program_restart",
    "gremlin_api_batch",
    "gremlin_plugins_enable",
    "gremlin_plugins_call",
    "gremlin_profile_export",
    "gremlin_profile_import",
    "gremlin_undo",
    "gremlin_redo",
    "gremlin_bindings_add",
    "gremlin_bindings_set",
    "gremlin_bindings_remove",
    "gremlin_bindings_move",
    "gremlin_bindings_connect",
    "gremlin_bindings_disconnect",
    "gremlin_history_restore",
    "gremlin_library_apply",
    "gremlin_outputs_release_all",
    "gremlin_input_simulate",
    "gremlin_window_close_all",
    # batch 2
    "gremlin_perf_latency",
    "gremlin_support_bundle",
    "gremlin_module_set",
    "gremlin_calibration_set",
    "gremlin_calibration_save",
    "gremlin_ssm_test",
    "gremlin_device_export",
    "gremlin_device_import",
    "gremlin_library_save",
    "gremlin_library_copy",
    "gremlin_library_swap",
    "gremlin_profile_settings",
    "gremlin_scripts_set",
    "gremlin_modes_add",
    "gremlin_modes_rename",
    "gremlin_modes_remove",
    # build now
    "gremlin_qml_debug_start",
}


def _tools() -> dict[str, Any]:
    return {t.name: t for t in asyncio.run(server.mcp.list_tools())}


def test_every_tool_carries_the_mcp_hints() -> None:
    for name, tool in _tools().items():
        if name in _MORE:
            continue
        hints = tool.annotations
        assert hints is not None, name
        assert hints.open_world_hint is False, name
        assert hints.read_only_hint is (name in _READ_ONLY), name
        if name not in _READ_ONLY:
            assert hints.destructive_hint is (name in _DESTRUCTIVE), name


def test_schemas_refuse_unknown_arguments_and_describe_each_one() -> None:
    for name, tool in _tools().items():
        schema = tool.input_schema
        assert schema.get("additionalProperties") is False, name
        for arg, prop in schema.get("properties", {}).items():
            assert prop.get("description"), f"{name}.{arg}"


def test_a_misspelled_argument_is_refused_before_the_call(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """trace_on(categroy=...) used to run as trace_on() and switch on all
    tracing."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(ToolError, match="no argument 'categroy'; it takes 'category'"):
        asyncio.run(server.mcp.call_tool("gremlin_trace_on", {"categroy": "hidhide"}))
    with pytest.raises(ToolError, match="no argument 'force'; it takes no arguments"):
        asyncio.run(server.mcp.call_tool("gremlin_run_stop", {"force": True}))
    assert fake.calls == []


@pytest.mark.parametrize("lines", [0, 501])
def test_log_takes_1_to_500_lines(lines: int, monkeypatch: pytest.MonkeyPatch) -> None:
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(ToolError):
        asyncio.run(server.mcp.call_tool("gremlin_log", {"lines": lines}))
    assert fake.calls == []
    prop = _tools()["gremlin_log"].input_schema["properties"]["lines"]
    assert (prop["minimum"], prop["maximum"]) == (1, 500)


def test_screenshot_returns_the_picture_and_the_saved_file(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    png = tmp_path / "h.png"
    data = bytes([0x89]) + b"PNG fake"
    png.write_bytes(data)
    answer = {"path": str(png), "width": 10, "height": 20}
    fake = _FakeClient(result=answer)
    monkeypatch.setattr(server, "_connect", lambda: fake)
    result = asyncio.run(
        server.mcp.call_tool(
            "gremlin_window_screenshot", {"window": "Health", "path": str(png)}
        )
    )
    text, image = result.content
    assert json.loads(text.text) == answer
    assert image.type == "image" and image.mime_type == "image/png"
    assert base64.b64decode(image.data) == data


def test_screenshot_passes_an_item_only_when_given(
    monkeypatch: pytest.MonkeyPatch, tmp_path: pathlib.Path
) -> None:
    png = tmp_path / "i.png"
    png.write_bytes(bytes([0x89]) + b"PNG fake")
    fake = _FakeClient(result={"path": str(png)})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    base = {"window": "Health", "path": str(png)}
    asyncio.run(server.mcp.call_tool("gremlin_window_screenshot", base))
    asyncio.run(
        server.mcp.call_tool("gremlin_window_screenshot", {**base, "item": "okButton"})
    )
    assert fake.calls == [
        ("window.screenshot", base),
        ("window.screenshot", {**base, "item": "okButton"}),
    ]


class _CodedError(Exception):
    code = "not_found"


def test_program_exit_tells_the_model_about_busy_and_discard() -> None:
    # Fails on the old text: it said unsaved changes were "not_ready" and said
    # nothing of windows (user 2a, 2026-12-19: busy, naming the windows, unless
    # discard).
    tool = {t.name: t for t in asyncio.run(server.mcp.list_tools())}[
        "gremlin_program_exit"
    ]
    assert "busy" in tool.description
    assert "discard" in tool.description
    assert "window" in tool.description


def test_an_error_carries_the_programs_text_and_code(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake = _FakeClient(error=_CodedError("No window called 'Nope'."))
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(
        ToolError, match=r"No window called 'Nope'\. \(code: not_found\)"
    ):
        asyncio.run(server.mcp.call_tool("gremlin_window_read", {"window": "Nope"}))


def test_an_error_reaches_the_model_as_an_is_error_result(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Through the protocol handler (what Claude Code gets), not a crash."""
    from mcp.types import CallToolRequestParams

    fake = _FakeClient(error=_CodedError("No window called 'Nope'."))
    monkeypatch.setattr(server, "_connect", lambda: fake)
    params = CallToolRequestParams(
        name="gremlin_window_read", arguments={"window": "Nope"}
    )
    result = asyncio.run(server.mcp._handle_call_tool(None, params))
    assert result.is_error
    assert "(code: not_found)" in result.content[0].text


def test_program_restart_passes_qt_env_for_the_next_start(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S135: the restart tool takes the Qt settings for the next start and
    sends them as the call's qt_env. Fails on the old server: the strict
    schema refused qt_env."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_program_restart",
            {"discard": True, "qt_env": {"QSG_RENDER_LOOP": "basic"}},
        )
    )
    assert fake.calls == [
        ("program.restart", {"discard": True, "qt_env": {"QSG_RENDER_LOOP": "basic"}})
    ]


def test_facts_keep_refuses_a_name_over_40_characters_before_the_call(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S132: kept names are 1-40 characters; the tool's schema says so."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(ToolError):
        asyncio.run(server.mcp.call_tool("gremlin_facts_keep", {"name": "x" * 41}))
    assert fake.calls == []


def test_help_and_call_tools_are_only_the_future_rows_ones() -> None:
    """S10 said MCP's own tool list is the help; the Future rows (01 spec,
    "MCP self-check") add gremlin_call and gremlin_help, in more_tools.py."""
    assert {"gremlin_help", "gremlin_call"} <= _MORE


def test_arguments_the_calls_do_not_take_are_refused_before_the_call(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Batch 1's tools were written before the calls; the real CallSpecs have no
    program.exit force, no profile.import discard, no bindings.add preview and
    no plugin id (it is `plugin`). The program answers bad_args for those, so
    the tools must not offer them."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    for tool, args in [
        ("gremlin_program_exit", {"force": True}),
        ("gremlin_profile_import", {"path": "C:/p.xml", "discard": True}),
        ("gremlin_bindings_remove", {"id": "a", "confirm": True}),
        ("gremlin_bindings_move", {"id": "a", "to": 0, "parent": "p"}),
        ("gremlin_bindings_move", {"id": "a", "to": 0, "selector": "actions"}),
        ("gremlin_window_read", {"window": "H", "wait": True}),
        ("gremlin_plugins_enable", {"id": "elite"}),
        ("gremlin_window_wait", {"window": "H", "visible": True}),
    ]:
        with pytest.raises(ToolError):
            asyncio.run(server.mcp.call_tool(tool, args))
    assert fake.calls == []


# Tool -> (arguments without wait, call): the calls S64 lists as taking `wait`.
_WAIT_TOOLS: dict[str, tuple[dict[str, Any], str]] = {
    "gremlin_window_open": ({"id": "tools.health"}, "window.open"),
    "gremlin_window_close": ({"window": "Health"}, "window.close"),
    "gremlin_run_command": ({"id": "tools.history"}, "command.run"),
    "gremlin_action_run": (
        {"window": "Main", "action": "main.profile.save"},
        "action.run",
    ),
    "gremlin_option_set": ({"key": "a/b/c", "value": True}, "option.set"),
    "gremlin_plugins_enable": (
        {"plugin": "elite", "confirm": True},
        "plugins.enable",
    ),
    "gremlin_plugins_disable": ({"plugin": "elite"}, "plugins.disable"),
    "gremlin_bindings_add": (
        {
            "device": "Stick",
            "input": {"type": "button", "id": 3},
            "action": {"type": "map-to-vjoy", "settings": {}},
        },
        "bindings.add",
    ),
    "gremlin_bindings_set": ({"id": "abc", "settings": {}}, "bindings.set"),
    "gremlin_bindings_remove": ({"id": "abc"}, "bindings.remove"),
    "gremlin_bindings_move": ({"id": "abc", "to": 0}, "bindings.move"),
    "gremlin_bindings_connect": ({"from": "abc", "to": "def"}, "bindings.connect"),
    "gremlin_bindings_disconnect": ({"id": "c1"}, "bindings.disconnect"),
    "gremlin_modes_switch": ({"mode": "Flight"}, "modes.switch"),
}


@pytest.mark.parametrize("tool", sorted(_WAIT_TOOLS))
def test_the_wait_argument_reaches_the_call(
    tool: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """S64: every call that takes `wait: true` has it as a tool argument, and
    the answer's `settled` is described. Fails on the old server: the tools had
    no `wait` (the strict schema refused it)."""
    arguments, call = _WAIT_TOOLS[tool]
    fake = _FakeClient(result={"settled": True})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(server.mcp.call_tool(tool, {**arguments, "wait": True}))
    assert len(fake.calls) == 1
    name, sent = fake.calls[0]
    assert name == call
    assert sent["wait"] is True
    # Left out, it is not sent (the call answers at once).
    fake.calls.clear()
    asyncio.run(server.mcp.call_tool(tool, arguments))
    assert "wait" not in fake.calls[0][1]
    assert "settled" in _tools()[tool].description


def test_only_the_listed_tools_take_wait() -> None:
    """A tool offers `wait` exactly when S64 lists its call."""
    with_wait = {
        name
        for name, tool in _tools().items()
        if "wait" in tool.input_schema.get("properties", {})
    }
    assert with_wait == set(_WAIT_TOOLS)


def test_bindings_set_takes_treat_as_with_confirm(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """S72: bindings.set changes `treat_as` (it removes the input's actions, so
    it needs confirm). Fails on the old server: no treat_as, no confirm."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_bindings_set",
            {"id": "abc", "treat_as": "button", "confirm": True},
        )
    )
    assert fake.calls == [
        ("bindings.set", {"id": "abc", "treat_as": "button", "confirm": True})
    ]
    props = _tools()["gremlin_bindings_set"].input_schema["properties"]
    assert {"treat_as", "confirm"} <= set(props)


def test_bindings_connect_takes_from_through_the_registered_tool(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S187: a client calls gremlin_bindings_connect with the call's own
    argument name `from` (a Python keyword) through the server's registered
    tool, and the call gets `from`. Fails on the old server under the pinned
    mcp 2.3.0: the SDK passes the field by its alias, so the tool function got
    an unexpected keyword `from`."""
    fake = _FakeClient(result={"id": "c1"})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_bindings_connect", {"from": "abc", "to": "def", "order": 2}
        )
    )
    assert fake.calls == [
        ("bindings.connect", {"from": "abc", "to": "def", "order": 2})
    ]
    listed = {t.name: t for t in asyncio.run(server.mcp.list_tools())}
    schema = listed["gremlin_bindings_connect"].input_schema
    assert "from" in schema["properties"] and "from_" not in schema["properties"]


def test_bindings_connect_and_move_take_the_calls_own_arguments() -> None:
    """13 S83, S187, S188: gremlin_bindings_connect takes the call's own names
    (`from`, not a Python stand-in), gremlin_bindings_disconnect takes `id`, and
    gremlin_bindings_move takes only `id`, `to` and `wait` (no `parent` or
    `selector`). Fails on the old server: no connect or disconnect tool, and
    move offered parent and selector."""
    tools = _tools()
    connect = tools["gremlin_bindings_connect"].input_schema
    assert set(connect["properties"]) == {
        "from",
        "point",
        "to",
        "action",
        "order",
        "wait",
    }
    assert connect["required"] == ["from"]
    assert set(tools["gremlin_bindings_disconnect"].input_schema["properties"]) == {
        "id",
        "wait",
    }
    assert set(tools["gremlin_bindings_move"].input_schema["properties"]) == {
        "id",
        "to",
        "wait",
    }


def test_data_names_scripts_rename_profile_parts_treat_as_values(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """DATA's final names: scripts.set rename is a string, profile.get takes
    settings and scripts, treat_as is button, axis or hat."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    for tool, args in [
        ("gremlin_scripts_set", {"script": 0, "rename": "Fly"}),
        ("gremlin_profile_get", {"part": "settings"}),
        ("gremlin_profile_get", {"part": "scripts"}),
        ("gremlin_bindings_set", {"id": "a", "treat_as": "hat"}),
    ]:
        asyncio.run(server.mcp.call_tool(tool, args))
    with pytest.raises(ToolError):
        asyncio.run(
            server.mcp.call_tool("gremlin_bindings_set", {"id": "a", "treat_as": "key"})
        )
    with pytest.raises(ToolError):
        asyncio.run(
            server.mcp.call_tool(
                "gremlin_scripts_set", {"script": 0, "rename": {"name": "x"}}
            )
        )
    assert [c[0] for c in fake.calls] == [
        "scripts.set",
        "profile.get",
        "profile.get",
        "bindings.set",
    ]
    assert fake.calls[0][1]["rename"] == "Fly"
    assert fake.calls[1][1]["part"] == "settings"
    assert fake.calls[3][1]["treat_as"] == "hat"


def test_log_takes_errors_and_a_call_argument_may_be_called_name(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """`log` has which=errors; modes.add has an argument `name`, which must not
    collide with the call's own name in the client call."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(server.mcp.call_tool("gremlin_log", {"which": "errors"}))
    asyncio.run(server.mcp.call_tool("gremlin_modes_add", {"name": "Fly"}))
    assert fake.calls == [
        ("log", {"which": "errors", "lines": 50}),
        ("modes.add", {"name": "Fly"}),
    ]


def test_the_server_starts_the_way_claude_code_starts_it(
    tmp_path: pathlib.Path,
) -> None:
    """`.mcp.json` runs `python tools/gremlin_mcp/server.py` with no test
    paths: the server must find its own folder's modules (mcp_ctl_client,
    pipe_wire) by itself, whatever the working folder."""
    import proc_tree  # noqa: PLC0415  # pyright: ignore[reportMissingImports]  (test/)

    code = (
        "import runpy, sys; "
        f"runpy.run_path({str(_SERVER)!r}, run_name='gremlin_mcp_check'); "
        "import mcp_ctl_client; print('ok')"
    )
    done = proc_tree.run(
        [sys.executable, "-I", "-c", code], timeout=60, cwd=tmp_path, text=True
    )
    assert done.returncode == 0, done.stderr
    assert done.stdout.strip() == "ok"


def test_the_action_tools_leave_out_the_arguments_not_given(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """S128: `page`, `args` and `confirm` are sent only when given (a left-out
    `confirm` must reach the program as absent, so the click's question is
    asked). Fails on the old server: there were no such tools."""
    fake = _FakeClient(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(server.mcp.call_tool("gremlin_actions", {"window": "Health"}))
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_action_run", {"window": "Health", "action": "health.close"}
        )
    )
    assert fake.calls == [
        ("action.list", {"window": "Health"}),
        ("action.run", {"window": "Health", "action": "health.close"}),
    ]


def test_trace_set_takes_exactly_the_arguments_trace_set_declares() -> None:
    """13 S87: devices, controls (a list), oos, rows, axis_rate, keep_on;
    no osc, no max_mb."""
    tools = {t.name: t for t in asyncio.run(server.mcp.list_tools())}
    props = tools["gremlin_trace_set"].input_schema["properties"]
    assert sorted(props) == [
        "axis_rate",
        "controls",
        "devices",
        "keep_on",
        "oos",
        "rows",
    ]
    assert props["controls"]["anyOf"][0]["type"] == "array"


def test_trace_controls_docstring_names_unplugged_devices() -> None:
    """13 S88 (CA-2): the MCP text says an unplugged device is listed when it still has
    selected controls, the rule the answer follows."""
    doc = " ".join((server.gremlin_trace_controls.__doc__ or "").split())
    assert "Each unplugged device that still has selected controls" in doc, doc


def test_log_since_help_says_older_copies() -> None:
    """13 S155 (CA-2): the saved help of log.since's `which` says the search reads every
    log and its older copies. The saved list is regenerated after the build (CA-1)."""
    root = pathlib.Path(__file__).resolve().parents[2]
    calls = json.loads(
        (root / "claude" / "control-api-help.json").read_text(encoding="utf-8")
    )
    since = next(c for c in calls if c["name"] == "log.since")
    assert "every log and its older copies" in since["args"]["which"]["help"]
