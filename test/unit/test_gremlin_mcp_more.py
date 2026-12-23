# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP server's Future-row tools (tools/gremlin_mcp/more_tools.py, the
MCP self-check, the "mcp" caller name): one tool per new non-test call, the
generic gremlin_call, --selftest, and the "client" field of each request
(13 S138; 01 spec "MCP self-check"). Runs on fakes: no program start."""

from __future__ import annotations

import asyncio
import importlib.util
import json
import pathlib
import sys
from types import ModuleType
from typing import Any

import pytest

pytest.importorskip("mcp.server.mcpserver")

from mcp.server.mcpserver.exceptions import ToolError  # noqa: E402

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_FOLDER = _ROOT / "tools" / "gremlin_mcp"


def _load() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "gremlin_mcp_server_more", _FOLDER / "server.py"
    )
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


server = _load()

import mcp_ctl_client  # noqa: E402  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)
import selftest  # noqa: E402  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)


class _Fake:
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


# tool -> (arguments, API call, arguments the client gets)
_CASES: dict[str, tuple[dict[str, Any], str, dict[str, Any]]] = {
    "gremlin_qt_log": ({"after": 3}, "qt.log", {"after": 3}),
    "gremlin_hello": ({}, "hello", {}),
    "gremlin_help": ({}, "help", {}),
    "gremlin_doctor_run": ({"area": "logs"}, "doctor.run", {"area": "logs"}),
    "gremlin_crash_list": ({"limit": 5}, "crash.list", {"limit": 5}),
    "gremlin_devices_history": (
        {"since": "2026-12-22T09:00:00", "device": "Stick", "limit": 10},
        "devices.history",
        {"since": "2026-12-22T09:00:00", "device": "Stick", "limit": 10},
    ),
    "gremlin_env_changes": ({"a": 2, "b": 0}, "env.changes", {"a": 2, "b": 0}),
    "gremlin_env_events": ({"limit": 50}, "env.events", {"limit": 50}),
    "gremlin_window_move": (
        {"window": "Main", "x": 10, "y": 20, "confirm": True},
        "window.move",
        {"window": "Main", "x": 10, "y": 20, "confirm": True},
    ),
    "gremlin_window_state": (
        {"window": "Main", "state": "minimized"},
        "window.state",
        {"window": "Main", "state": "minimized"},
    ),
    "gremlin_screens_list": ({}, "screens.list", {}),
    "gremlin_tray_set": ({"state": "in"}, "tray.set", {"state": "in"}),
    "gremlin_tray_state": ({}, "tray.state", {}),
    "gremlin_perf_cpu": ({"seconds": 2.5}, "perf.cpu", {"seconds": 2.5}),
    "gremlin_perf_frames": (
        {"window": "Main", "after": 4},
        "perf.frames",
        {"window": "Main", "after": 4},
    ),
    "gremlin_binding_explain": (
        {"device": "Stick", "control": "button 3", "value": 1},
        "binding.explain",
        {"device": "Stick", "control": "button 3", "value": 1},
    ),
    "gremlin_session_record": ({"start": True}, "session.record", {"start": True}),
    "gremlin_session_replay": (
        {"path": "C:/s.jsonl", "confirm": True},
        "session.replay",
        {"path": "C:/s.jsonl", "confirm": True},
    ),
    "gremlin_bindings_stats": ({"read": True}, "bindings.stats", {"read": True}),
    "gremlin_profile_diff": (
        {"a": "open", "b": "C:/p.xml"},
        "profile.diff",
        {"a": "open", "b": "C:/p.xml"},
    ),
    "gremlin_history_diff": ({"a": 1, "b": 2}, "history.diff", {"a": 1, "b": 2}),
    "gremlin_osc_diagnose": ({}, "osc.diagnose", {}),
    "gremlin_program_stacks": ({}, "program.stacks", {}),
    "gremlin_program_dump": ({"confirm": True}, "program.dump", {"confirm": True}),
}


def _tools() -> dict[str, Any]:
    return {t.name: t for t in asyncio.run(server.mcp.list_tools())}


def test_every_future_call_has_a_tool_here() -> None:
    # Fails on the old code: more_tools.py does not exist, so none of these
    # tools is registered.
    names = {fn.__name__ for fn, _ in server.more_tools._TOOLS}
    assert names == set(_CASES) | {"gremlin_call"}
    assert names <= set(_tools())


@pytest.mark.parametrize("tool", sorted(_CASES))
def test_tool_maps_to_client_call(tool: str, monkeypatch: pytest.MonkeyPatch) -> None:
    # Fails on the old code: no such tool.
    arguments, call, expected = _CASES[tool]
    fake = _Fake(result={"ok": tool})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    result = asyncio.run(server.mcp.call_tool(tool, arguments))
    assert fake.calls == [(call, expected)]
    assert fake.closed
    assert json.loads(result.content[0].text) == {"ok": tool}


def test_gremlin_call_makes_any_call_by_name(monkeypatch: pytest.MonkeyPatch) -> None:
    # Fails on the old code: no gremlin_call tool.
    fake = _Fake(result={"a": 1})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool("gremlin_call", {"name": "options.list", "args": {"x": 1}})
    )
    asyncio.run(server.mcp.call_tool("gremlin_call", {"name": "state"}))
    assert fake.calls == [("options.list", {"x": 1}), ("state", {})]


class _Coded(Exception):
    code = "unknown_call"


def test_gremlin_call_error_carries_the_programs_code(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    fake = _Fake(error=_Coded("No such call."))
    monkeypatch.setattr(server, "_connect", lambda: fake)
    with pytest.raises(ToolError, match=r"No such call\. \(code: unknown_call\)"):
        asyncio.run(server.mcp.call_tool("gremlin_call", {"name": "nope"}))


def test_new_tools_are_strict_and_hinted() -> None:
    tools = _tools()
    for name in [*_CASES, "gremlin_call"]:
        tool = tools[name]
        assert tool.input_schema.get("additionalProperties") is False, name
        assert (
            tool.annotations is not None and tool.annotations.open_world_hint is False
        )
        for arg, prop in tool.input_schema.get("properties", {}).items():
            assert prop.get("description"), f"{name}.{arg}"
    read_only = {n for n in _CASES if tools[n].annotations.read_only_hint}
    assert {"gremlin_doctor_run", "gremlin_screens_list", "gremlin_hello"} <= read_only
    assert "gremlin_window_move" not in read_only
    assert tools["gremlin_program_dump"].annotations.destructive_hint is True


def test_log_since_and_qml_start_take_the_new_arguments(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    # Fails on the old code: `after` was required and there was no pattern or now.
    fake = _Fake(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_log_since", {"pattern": "panic", "context": 2, "which": "all"}
        )
    )
    asyncio.run(server.mcp.call_tool("gremlin_qml_debug_start", {"now": True}))
    assert fake.calls[0] == (
        "log.since",
        {"which": "all", "pattern": "panic", "context": 2},
    )
    assert fake.calls[1] == ("qml.debug.start", {"now": True})


# The "mcp" caller name (13 S138) ----------------------------------------------


class _Conn:
    def __init__(self) -> None:
        self.sent: list[dict[str, Any]] = []

    def send(self, frame: dict[str, Any]) -> None:
        self.sent.append(frame)

    def recv(self, timeout: float | None = None) -> dict[str, Any]:  # noqa: ARG002
        return {"ok": True, "result": {}}

    def close(self) -> None:
        pass


def test_the_client_sends_its_name_with_each_request() -> None:
    # Fails on the old code: a request was only {"call", "args"}.
    conn = _Conn()
    client = mcp_ctl_client.Client(conn, client_name="mcp")  # type: ignore[arg-type]
    client.call("state")
    assert conn.sent == [{"call": "state", "args": {}, "client": "mcp"}]


def test_no_name_sends_no_client_field() -> None:
    conn = _Conn()
    mcp_ctl_client.Client(conn).call("state")  # type: ignore[arg-type]
    assert conn.sent == [{"call": "state", "args": {}}]


def test_the_server_connects_as_mcp(monkeypatch: pytest.MonkeyPatch) -> None:
    # Fails on the old code: connect() took no client_name and the server sent none.
    seen: list[Any] = []
    monkeypatch.setattr(
        mcp_ctl_client, "connect", lambda **kw: seen.append(kw) or _Fake()
    )
    server._connect()
    assert seen == [{"client_name": "mcp"}]


# --selftest -------------------------------------------------------------------


def test_selftest_prints_python_path_and_the_programs_answer() -> None:
    # Fails on the old code: no selftest module.
    lines: list[str] = []
    code = selftest.run(lambda: _Fake({"program_version": "2.0.7"}), lines.append)
    text = "\n".join(lines)
    assert code == 0
    assert sys.executable in text
    assert "import path:" in text
    assert str(_FOLDER) in text or any(str(p) in text for p in sys.path[:1])
    assert "program: answers (version 2.0.7)" in text


def test_selftest_says_when_the_program_does_not_answer() -> None:
    lines: list[str] = []
    error = mcp_ctl_client.Off("control is off")
    code = selftest.run(lambda: _Fake(error=error), lines.append)
    assert code == 1
    assert any("no answer" in line and "control_off" in line for line in lines)


class _Timed(_Fake):
    call_timeout_s = 40.0


def test_long_calls_get_a_longer_wait(monkeypatch: pytest.MonkeyPatch) -> None:
    # Fails on the old code: the client's fixed 40 s wait cut perf.cpu with
    # 60 s short.
    fake = _Timed(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(server.mcp.call_tool("gremlin_perf_cpu", {"seconds": 60}))
    assert fake.call_timeout_s >= 60
    assert fake.calls == [("perf.cpu", {"seconds": 60})]


def test_a_replay_answers_at_once_and_its_status_is_read(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    # 13 S148, answer 8 a: a replay outside test mode runs in the background,
    # so the tool keeps the usual wait and reads the replay with status. Fails
    # on the old code: the tool waited 31 min and had no status.
    fake = _Timed(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool("gremlin_session_replay", {"path": "a", "confirm": True})
    )
    asyncio.run(server.mcp.call_tool("gremlin_session_replay", {"status": True}))
    assert fake.call_timeout_s == 40.0
    assert fake.calls == [
        ("session.replay", {"path": "a", "confirm": True}),
        ("session.replay", {"status": True}),
    ]


def test_window_open_takes_args(monkeypatch: pytest.MonkeyPatch) -> None:
    # Fails on the old code: the schema refused args.
    fake = _Fake(result={})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_window_open", {"id": "editor", "args": {"device": "d"}}
        )
    )
    assert fake.calls == [("window.open", {"id": "editor", "args": {"device": "d"}})]


def test_selftest_runs_before_the_mcp_import() -> None:
    # Fails on the old code: the mcp import came first.
    text = (_FOLDER / "server.py").read_text(encoding="utf-8")
    assert text.index("--selftest") < text.index("from mcp.server")
