# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/gremlin_mcp/mcp_ctl_client.py errors against a small fake pipe (S11, S25,
D-13-RESEARCH): a program that stops answering or closes during a call, the
answer's error code, alive checked before version, next-step texts."""

from __future__ import annotations

import json
import os
import secrets
import threading
from collections.abc import Iterator
from pathlib import Path

import mcp_ctl_client as client  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)
import pytest
import pipe_wire  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp)

pytestmark = pytest.mark.skipif(os.name != "nt", reason="AF_PIPE is Windows only")


class Pipe:
    """Answers hello, then behaves as `mode` says for every other call:
    "close" closes the pipe, "silent" never answers, "error" answers a coded
    error, "echo" answers {"call": <the call's name>}. A call named in `slow` is
    answered only after 0.5 s, so the client's read of it is sure to wait."""

    def __init__(self, mode: str) -> None:
        self.mode = mode
        self.key = secrets.token_bytes(32)
        self.address = r"\\.\pipe\gremlin-ctl-client-test-" + secrets.token_hex(8)
        self.listener = pipe_wire.Listener(self.address, self.key, "control")
        self.done = threading.Event()
        # The calls that reached the fake program, in order.
        self.calls: list[str] = []
        self.slow: set[str] = set()
        threading.Thread(target=self._serve, daemon=True).start()

    def _serve(self) -> None:
        # Every connection (a client may reconnect) is served on its own thread.
        while not self.done.is_set():
            try:
                conn = self.listener.accept(self.done)
            except Exception:  # noqa: BLE001 - closed, or a client with the wrong key
                return
            if conn is None:
                return
            threading.Thread(target=self._serve_one, args=(conn,), daemon=True).start()

    def _serve_one(self, conn: pipe_wire.Connection) -> None:
        try:
            while True:
                try:
                    request = conn.recv(timeout=30)
                except pipe_wire.PipeError:
                    return
                self.calls.append(request["call"])
                if request["call"] == "hello":
                    reply = {
                        "ok": True,
                        "result": {"version": client.PROTOCOL_VERSION},
                    }
                elif self.mode == "close":
                    return
                elif self.mode == "echo":
                    if request["call"] in self.slow:
                        self.done.wait(0.5)
                    reply = {"ok": True, "result": {"call": request["call"]}}
                elif self.mode == "silent":
                    self.done.wait(10)
                    return
                else:
                    reply = {
                        "ok": False,
                        "error": "No such thing.",
                        "code": "not_found",
                    }
                try:
                    conn.send(reply)
                except pipe_wire.PipeError:  # the client left (H4 tests)
                    return
        finally:
            conn.close()

    def write(self, path: Path, **extra: object) -> None:
        data = {
            "address": self.address,
            "key": self.key.hex(),
            "version": client.PROTOCOL_VERSION,
        }
        data.update(extra)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(data), encoding="utf-8")

    def close(self) -> None:
        self.done.set()
        self.listener.close()


@pytest.fixture
def endpoint(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    path = tmp_path / "api" / "endpoint.json"
    monkeypatch.setenv(client.ENDPOINT_ENV, str(path))
    return path


@pytest.fixture
def pipe(request: pytest.FixtureRequest, endpoint: Path) -> Iterator[Pipe]:
    fake = Pipe(request.param)
    fake.write(endpoint)
    yield fake
    fake.close()


@pytest.mark.parametrize("pipe", ["close"], indirect=True)
def test_a_program_that_closes_during_a_call_stopped_answering(pipe: Pipe) -> None:
    with client.connect() as conn, pytest.raises(client.StoppedAnswering) as e:
        conn.call("run.start")
    assert str(e.value) == "The program stopped answering; the call may have run."
    assert not isinstance(e.value, client.NotRunning)


@pytest.mark.parametrize("pipe", ["silent"], indirect=True)
def test_a_silent_program_stopped_answering(pipe: Pipe) -> None:
    with client.connect() as conn:
        conn.call_timeout_s = 0.3
        with pytest.raises(client.StoppedAnswering):
            conn.call("state")


@pytest.mark.parametrize("pipe", ["error"], indirect=True)
def test_a_call_error_carries_the_answers_code(pipe: Pipe) -> None:
    with client.connect() as conn, pytest.raises(client.CallError) as e:
        conn.call("window.read", window="X")
    assert e.value.code == "not_found"
    assert str(e.value) == "No such thing."


class _Interrupt(BaseException):
    """What the test stall watch (TestStalled) or Ctrl-C raises mid-call."""


@pytest.mark.parametrize("pipe", ["echo"], indirect=True)
def test_an_interrupted_call_never_hands_its_answer_to_the_next(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch
) -> None:
    """H4: an interruption between the request and its answer used to keep
    the connection, so the next call read the interrupted call's answer as
    its own ("the next call went through at once") and every call after
    was one answer behind. Now the connection goes with the interruption."""
    with client.connect() as conn:
        wire = conn._conn  # noqa: SLF001 - this client's pipe only, not the fake's
        assert wire is not None
        real_recv = wire.recv

        def interrupted(*args: object, **kw: object) -> dict:
            monkeypatch.setattr(wire, "recv", real_recv)
            raise _Interrupt

        monkeypatch.setattr(wire, "recv", interrupted)
        with pytest.raises(_Interrupt):
            conn.call("program.ping")
        try:
            answer = conn.call("state")
        except client.StoppedAnswering:
            answer = None
        assert answer != {"call": "program.ping"}, "read the earlier call's answer"
        assert answer is None


@pytest.mark.parametrize("pipe", ["echo"], indirect=True)
def test_a_call_interrupted_while_waiting_drops_the_connection(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch
) -> None:
    """H4: interrupted inside the wait for the answer (where the stall
    watch found the client), the call drops its connection; the next call
    is not sent on a pipe with a stray read still posted. The fake holds the
    answer back: an answer already in the pipe when the read was posted needed
    no wait, so the interruption never came (flaky "DID NOT RAISE")."""
    pipe.slow.add("window.resize")
    with client.connect() as conn:
        assert conn.call("program.ping") == {"call": "program.ping"}
        wire = conn._conn  # noqa: SLF001 - this client's pipe only, not the fake's
        assert wire is not None
        real_wait = wire._wait  # noqa: SLF001

        def interrupted(event: int, deadline: object) -> str:
            monkeypatch.setattr(wire, "_wait", real_wait)
            raise _Interrupt

        monkeypatch.setattr(wire, "_wait", interrupted)
        with pytest.raises(_Interrupt):
            conn.call("window.resize")
        with pytest.raises(client.StoppedAnswering):
            conn.call("state")
    # Not sent at all: on a kept connection it ran, and its answer was lost
    # behind the stray read.
    pipe.done.wait(0.5)
    assert "state" not in pipe.calls


def test_a_left_over_file_of_another_version_is_not_running(endpoint: Path) -> None:
    """Alive is checked before the version, so a stale file means 4, not 3."""
    endpoint.parent.mkdir(parents=True)
    endpoint.write_text(
        json.dumps(
            {"address": r"\\.\pipe\none", "key": "00", "version": 1, "pid": 0x7FFFFFF0}
        ),
        encoding="utf-8",
    )
    with pytest.raises(client.NotRunning, match="left over") as e:
        client.connect()
    assert not isinstance(e.value, client.VersionMismatch)


def test_messages_say_what_to_do_next(endpoint: Path) -> None:
    with pytest.raises(client.Off) as e:
        client.connect()
    assert e.value.code == "control_off"
    assert str(e.value).endswith(
        "Start Gremlin-Platforms and turn on Options › General › Control › "
        "Allow control from other programs."
    )
    fake = Pipe("error")
    try:
        fake.write(endpoint, key=secrets.token_bytes(32).hex())
        with pytest.raises(client.NotRunning) as e:
            client.connect()
        assert "off and on again, or restart Gremlin-Platforms." in str(e.value)
    finally:
        fake.close()


def test_version_text_suits_any_client(endpoint: Path) -> None:
    """The MCP server shows it too: no 'use the gremlin-ctl that came with'."""
    fake = Pipe("error")
    try:
        fake.write(endpoint, version=1)
        with pytest.raises(client.VersionMismatch) as e:
            client.connect()
    finally:
        fake.close()
    assert "speaks control protocol 1; this client speaks 2" in str(e.value)
    assert "gremlin-ctl" not in str(e.value)
    assert "Use a client from the same Gremlin-Platforms version." in str(e.value)


def test_a_pipe_owned_by_another_process_is_refused(endpoint: Path) -> None:
    """S12: the pipe must belong to the process endpoint.json names; a live
    process that isn't the pipe's owner (here this test's parent) is
    refused before the key is used."""
    fake = Pipe("error")
    try:
        fake.write(endpoint, pid=os.getppid())
        with pytest.raises(client.NotRunning, match="doesn't belong") as e:
            client.connect()
        assert not isinstance(e.value, client.VersionMismatch)
    finally:
        fake.close()


def test_a_wire_version_refusal_is_a_version_mismatch(
    endpoint: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The handshake's own version (pipe_wire's version_mismatch) is exit 3
    with the version text, not "not running"."""

    def refuse(*_args: object, **_kwargs: object) -> None:
        raise pipe_wire.PipeError("version_mismatch", "the server speaks 9")

    monkeypatch.setattr(pipe_wire, "connect", refuse)
    endpoint.parent.mkdir(parents=True, exist_ok=True)
    endpoint.write_text(
        json.dumps(
            {
                "address": r"\\.\pipe\none",
                "key": "00" * 32,
                "version": client.PROTOCOL_VERSION,
            }
        ),
        encoding="utf-8",
    )
    with pytest.raises(client.VersionMismatch, match="the server speaks 9"):
        client.connect()


def _count_opens(monkeypatch: pytest.MonkeyPatch) -> list[int]:
    opened: list[int] = []
    real_connect = pipe_wire.connect

    def counting(*args: object, **kw: object) -> pipe_wire.Connection:
        opened.append(1)
        return real_connect(*args, **kw)

    monkeypatch.setattr(pipe_wire, "connect", counting)
    return opened


@pytest.mark.parametrize("pipe", ["echo"], indirect=True)
def test_a_send_that_fails_closed_reconnects_once_and_answers(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The program closed an idle connection: the next send fails as closed
    and the request never left, so the call opens one new connection and
    returns the answer. On the old code the call raised StoppedAnswering."""
    with client.connect() as conn:
        opened = _count_opens(monkeypatch)
        wire = conn._conn  # noqa: SLF001
        assert wire is not None

        def closed(*_a: object, **_k: object) -> None:
            raise pipe_wire.PipeError("closed", "the pipe is closed")

        monkeypatch.setattr(wire, "send", closed)
        assert conn.call("state") == {"call": "state"}
        assert len(opened) == 1
        assert conn.call("state") == {"call": "state"}  # the new one is kept
        assert len(opened) == 1


@pytest.mark.parametrize("pipe", ["echo"], indirect=True)
def test_a_send_that_fails_closed_again_does_not_reconnect_twice(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch
) -> None:
    """Reconnects once, never in a loop: the second failure is the error."""
    with client.connect() as conn:
        opened = _count_opens(monkeypatch)

        def closed(*_a: object, **_k: object) -> None:
            raise pipe_wire.PipeError("closed", "the pipe is closed")

        monkeypatch.setattr(pipe_wire.Connection, "send", closed)
        with pytest.raises(client.StoppedAnswering):
            conn.call("state")
        assert len(opened) == 1


@pytest.mark.parametrize("pipe", ["silent"], indirect=True)
def test_a_timeout_after_the_send_never_reconnects(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The request left, so sending again could run the call twice."""
    with client.connect() as conn:
        opened = _count_opens(monkeypatch)
        conn.call_timeout_s = 0.3
        with pytest.raises(client.StoppedAnswering):
            conn.call("state")
        assert opened == []
        assert pipe.calls.count("state") == 1
