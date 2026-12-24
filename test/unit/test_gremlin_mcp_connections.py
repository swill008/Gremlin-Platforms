# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""BINDING-FLOW stage 1: the MCP tools carry boxes, connections (with their
order) and places (page 13 S72, S187, S188; page 16 S97). One profile with a
fork, a join, a Wait loop, a shared box and placed boxes is what
``bindings.get`` answers; ``gremlin_bindings_get`` hands that answer on whole
and in order, ``gremlin_bindings_move`` takes only ``id``, ``to`` and ``wait``
(a ``parent`` or ``selector`` is refused before the call), the two new tools
``gremlin_bindings_connect`` and ``gremlin_bindings_disconnect`` map to
``bindings.connect`` and ``bindings.disconnect``, and ``gremlin_profile_save``
saves the profile with its places. Runs on fakes: no program start.

Which tests fail today: the move tool takes ``parent`` and ``selector``, and the
connect and disconnect tools don't exist. The ``get`` and ``save`` tests pin
that the tools hand the program's answer on unchanged (they pass today too: the
answer's new shape is the program's, proved by the Rust tests of the API)."""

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

_SERVER = (
    pathlib.Path(__file__).resolve().parents[2] / "tools" / "gremlin_mcp" / "server.py"
)


def _load() -> ModuleType:
    spec = importlib.util.spec_from_file_location("gremlin_mcp_server_flow", _SERVER)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


server = _load()


class _FakeClient:
    def __init__(self, result: Any = None) -> None:  # noqa: ANN401
        self.calls: list[tuple[str, dict[str, Any]]] = []
        self.closed = False
        self._result = result

    def call(self, name: str, /, **args: Any) -> Any:  # noqa: ANN401
        self.calls.append((name, args))
        return self._result

    def close(self) -> None:
        self.closed = True


def _text(result: Any) -> str:  # noqa: ANN401
    return result.content[0].text


def _tools() -> dict[str, Any]:
    return {t.name: t for t in asyncio.run(server.mcp.list_tools())}


# The ids of the fixture of the Rust tests (one profile for every path): Button 1's
# start leads to a Tempo and a Map to vJoy; the Tempo's short point to a Wait that
# leads back to the Tempo, its long point to the shared Map to vJoy and then to a
# second one; Button 2's start leads to the shared Map to vJoy.
S1, S2 = "a0000000-0000-4000-8000-000000000001", "a0000000-0000-4000-8000-000000000002"
TEMPO, WAIT = "a0000000-0000-4000-8000-000000000011", "a0000000-0000-4000-8000-000000000012"
SHARED, SECOND = (
    "a0000000-0000-4000-8000-000000000013",
    "a0000000-0000-4000-8000-000000000014",
)


def _connection(n: int, source: str, point: str, target: str, order: int) -> dict[str, Any]:
    return {
        "id": f"a1111111-0000-4000-8000-{n:012d}",
        "from": {"box": source, "point": point},
        "to": {"box": target},
        "order": order,
    }


def _box(box: str, kind: str, x: int, y: int) -> dict[str, Any]:
    return {
        "id": box,
        "kind": kind,
        "name": kind,
        "properties": {},
        "place": {"x": x, "y": y},
    }


_FLOW_ANSWER: dict[str, Any] = {
    "id": S1,
    "boxes": [
        _box(TEMPO, "tempo", 40, 120),
        _box(WAIT, "wait", 220, 120),
        _box(SHARED, "map-to-vjoy", 400, 60),
        _box(SECOND, "map-to-vjoy", 400, 180),
    ],
    "connections": [
        _connection(1, S1, "out", TEMPO, 1),
        _connection(2, S1, "out", SHARED, 2),
        _connection(4, TEMPO, "short", WAIT, 1),
        _connection(5, TEMPO, "long", SHARED, 1),
        _connection(6, TEMPO, "long", SECOND, 2),
        _connection(7, WAIT, "out", TEMPO, 1),
    ],
}


def test_get_hands_on_the_boxes_connections_order_and_places(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Pins that the answer reaches the caller whole: every box with its place,
    every connection with its order, the order of the list as the program gave it."""
    fake = _FakeClient(result=_FLOW_ANSWER)
    monkeypatch.setattr(server, "_connect", lambda: fake)
    result = asyncio.run(server.mcp.call_tool("gremlin_bindings_get", {"id": S1}))
    assert fake.calls == [("bindings.get", {"id": S1})]
    assert fake.closed
    answer = json.loads(_text(result))
    assert answer == _FLOW_ANSWER
    long_point = [
        (c["order"], c["to"]["box"])
        for c in answer["connections"]
        if c["from"] == {"box": TEMPO, "point": "long"}
    ]
    assert long_point == [(1, SHARED), (2, SECOND)]
    assert [b["place"] for b in answer["boxes"]][0] == {"x": 40, "y": 120}


def test_move_takes_the_id_the_place_and_wait_only(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S72: ``bindings.move`` orders a control's starts only, so the tool has no
    ``parent`` or ``selector``; asking for one is refused before the call."""
    tool = _tools()["gremlin_bindings_move"]
    assert set(tool.input_schema["properties"]) == {"id", "to", "wait"}
    fake = _FakeClient(result={"ok": True})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool("gremlin_bindings_move", {"id": S1, "to": 2, "wait": True})
    )
    assert fake.calls == [("bindings.move", {"id": S1, "to": 2, "wait": True})]
    fake.calls.clear()
    with pytest.raises(ToolError, match="no argument 'parent'"):
        asyncio.run(
            server.mcp.call_tool(
                "gremlin_bindings_move", {"id": S1, "to": 0, "parent": TEMPO}
            )
        )
    assert fake.calls == []


def test_disconnect_maps_to_its_call(monkeypatch: pytest.MonkeyPatch) -> None:
    """13 S188: one tool, one call; the answer is the program's."""
    assert "gremlin_bindings_disconnect" in _tools()
    fake = _FakeClient(result={"ok": True})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    connection = _FLOW_ANSWER["connections"][3]["id"]
    asyncio.run(
        server.mcp.call_tool("gremlin_bindings_disconnect", {"id": connection})
    )
    assert fake.calls == [("bindings.disconnect", {"id": connection})]


def test_connect_maps_to_its_call_with_the_order(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """13 S187: ``bindings.connect {from, point?, to?, action?, order?}``. The
    tool's argument for ``from`` may be spelled ``from_`` (a Python keyword); the
    call gets ``from``."""
    tool = _tools()["gremlin_bindings_connect"]
    properties = set(tool.input_schema["properties"])
    source = "from" if "from" in properties else "from_"
    assert {source, "point", "to", "order"} <= properties, properties
    fake = _FakeClient(result={"id": "new"})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    asyncio.run(
        server.mcp.call_tool(
            "gremlin_bindings_connect",
            {source: TEMPO, "point": "long", "to": SHARED, "order": 1},
        )
    )
    assert fake.calls == [
        (
            "bindings.connect",
            {"from": TEMPO, "point": "long", "to": SHARED, "order": 1},
        )
    ]


def test_the_wiring_tools_change_the_profile_and_say_so() -> None:
    """The MCP hints (13 S31): connect, disconnect and move change the profile and are
    destructive; get only reads."""
    tools = _tools()
    for name in (
        "gremlin_bindings_connect",
        "gremlin_bindings_disconnect",
        "gremlin_bindings_move",
    ):
        hints = tools[name].annotations
        assert hints is not None, name
        assert hints.read_only_hint is False, name
        assert hints.destructive_hint is True, name
        assert hints.open_world_hint is False, name
    assert tools["gremlin_bindings_get"].annotations.read_only_hint is True


def test_save_is_the_one_call_and_answers_what_the_program_says(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Pins that ``gremlin_profile_save`` makes the one ``profile.save`` call with no
    argument: the places go with the profile text (16 S97), the tool adds nothing."""
    fake = _FakeClient(result={"saved": True, "path": "C:/profiles/flow.xml"})
    monkeypatch.setattr(server, "_connect", lambda: fake)
    result = asyncio.run(server.mcp.call_tool("gremlin_profile_save", {}))
    assert fake.calls == [("profile.save", {})]
    assert json.loads(_text(result)) == {"saved": True, "path": "C:/profiles/flow.xml"}
