# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Client for the Gremlin-Platforms control pipe, for the MCP server
(claude/plans/control-api-contract.md).

The one Python pipe client: the MCP server, the behaviour and parity-UI
suites and test_ctl_client.py all use this file (tests import tools; tools
never import test code). test/conftest.py puts this folder on sys.path.

While "Allow control from other programs" is on, the program writes
%USERPROFILE%/Gremlin Platforms/api/endpoint.json with the pipe address and
key. The pipe speaks the gremlin-pipe protocol (pipe_wire.py in this
folder, standard library only): a key handshake both ways, then
one JSON object per frame. A request is {"call", "args"}, plus "client" when
the connection has a client name (so the API row can say who called; the MCP
server sends "mcp"); the answer is
{"ok": true, "result"} or {"ok": false, "error", "code"}. One call at a time
per connection.

    with connect() as client:
        print(client.call("state"))
"""

from __future__ import annotations

import ctypes
import json
import os
import threading
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pipe_wire

PROTOCOL_VERSION = 2
LINK = "control"
USER_DATA_FOLDER = "Gremlin Platforms"
# Points the client at another endpoint.json (tests, a second user folder).
ENDPOINT_ENV = "GREMLIN_CTL_ENDPOINT"

# The program answers within 10 s (30 s for long calls) or replies with an
# error; this only covers a program that stopped answering altogether.
DEFAULT_CALL_TIMEOUT_S = 40.0

NOT_RUNNING_TEXT = "Gremlin-Platforms isn't running"
START_TEXT = "Start Gremlin-Platforms and try again."
OFF_TEXT = "Gremlin-Platforms isn't running, or control from other programs is off"
TURN_ON_TEXT = (
    "Start Gremlin-Platforms and turn on Options › General › Control › "
    "Allow control from other programs."
)
STOPPED_TEXT = "The program stopped answering; the call may have run."


def _not_running(reason: str = "") -> str:
    """'Gremlin-Platforms isn't running (reason). Start ... again.'"""
    head = f"{NOT_RUNNING_TEXT} ({reason})" if reason else NOT_RUNNING_TEXT
    return f"{head}. {START_TEXT}"


def _off(reason: str = "") -> str:
    head = f"{OFF_TEXT} ({reason})" if reason else OFF_TEXT
    return f"{head}. {TURN_ON_TEXT}"


class ClientError(Exception):
    """Base of every error this module raises; `code` is the error code
    (the program's S25 code for CallError, the client's own otherwise)."""

    code = "failed"


class NotRunning(ClientError):
    """The program couldn't be reached at the start: not running, its pipe
    gone or silent, or the endpoint file out of date."""

    code = "not_running"


class Off(NotRunning):
    """No endpoint file: the program isn't running or the switch is off."""

    code = "control_off"


class VersionMismatch(ClientError):
    """The program speaks another protocol version."""

    code = "version_mismatch"


class StoppedAnswering(ClientError):
    """The program was reached but stopped answering or closed during the
    call; the call may have run."""

    code = "stopped_answering"

    def __init__(self, text: str = STOPPED_TEXT) -> None:
        super().__init__(text)


class CallError(ClientError):
    """The program refused or failed the call; the text is its error and
    `code` its error code (S25)."""

    def __init__(self, text: str, code: str = "failed") -> None:
        super().__init__(text)
        self.code = code


def endpoint_path() -> Path:
    """Where the program writes endpoint.json."""
    override = os.environ.get(ENDPOINT_ENV)
    if override:
        return Path(override)
    home = os.environ.get("USERPROFILE") or str(Path.home())
    return Path(home) / USER_DATA_FOLDER / "api" / "endpoint.json"


def read_endpoint(path: Path | None = None) -> dict[str, Any]:
    """The endpoint file's contents; Off when it is missing or unreadable."""
    path = path or endpoint_path()
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        raise Off(_off()) from None
    except (OSError, ValueError) as e:
        raise Off(_off(f"endpoint file unreadable: {e}")) from None
    if not isinstance(data, dict) or not data.get("address") or not data.get("key"):
        raise Off(_off("endpoint file incomplete"))
    return data


def _process_alive(pid: int) -> bool:
    """False only when the process is known to be gone (Windows)."""
    if os.name != "nt" or pid <= 0:
        return True
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    query_limited = 0x1000
    still_active = 259
    handle = kernel32.OpenProcess(query_limited, False, pid)
    if not handle:
        # 5 = access denied: the process exists.
        return ctypes.get_last_error() == 5
    try:
        code = ctypes.c_ulong()
        if not kernel32.GetExitCodeProcess(handle, ctypes.byref(code)):
            return True
        return code.value == still_active
    finally:
        kernel32.CloseHandle(handle)


OUT_OF_DATE_TEXT = (
    "The endpoint file is out of date (the pipe refused the key). "
    "Turn Options › General › Control › Allow control from other "
    "programs off and on again, or restart Gremlin-Platforms."
)


def _open_pipe(
    address: str, key: bytes, timeout_s: float, expect_pid: int | None = None
) -> pipe_wire.Connection:
    """Connects and runs the key handshake both ways within timeout_s; the
    pipe must belong to expect_pid (endpoint.json's pid) when given."""
    try:
        return pipe_wire.connect(
            address, key, LINK, timeout=timeout_s, expect_pid=expect_pid
        )
    except pipe_wire.PipeError as error:
        code = error.code
        if code == "auth_failed":
            raise NotRunning(OUT_OF_DATE_TEXT) from None
        if code == "version_mismatch":
            raise VersionMismatch(
                f"Gremlin-Platforms speaks another pipe protocol ({error}); "
                f"this client speaks {pipe_wire.WIRE_VERSION}. Use a client from "
                "the same Gremlin-Platforms version."
            ) from None
        if code == "timeout":
            reason = f"no answer within {timeout_s:g} s"
            raise NotRunning(_not_running(reason)) from None
        if code == "wrong_process":
            raise NotRunning(
                _not_running(
                    "the pipe doesn't belong to the program its endpoint file names"
                )
            ) from None
        # 2: no pipe of that name (the program is gone).
        if code == "closed" or getattr(error, "winerror", 0) == 2:
            raise NotRunning(_not_running()) from None
        raise NotRunning(_not_running(str(error))) from None


class Client:
    """One connection to the program. Use connect() to make one."""

    def __init__(
        self,
        conn: pipe_wire.Connection,
        *,
        call_timeout_s: float = DEFAULT_CALL_TIMEOUT_S,
        client_name: str | None = None,
        reopen: Callable[[], pipe_wire.Connection] | None = None,
    ) -> None:
        self._conn: pipe_wire.Connection | None = conn
        # Opens a new connection to the same program; None never reconnects.
        self._reopen = reopen
        # Sent as "client" with every request (13 S138); None sends none.
        self.client_name = client_name
        self._lock = threading.Lock()
        self.call_timeout_s = call_timeout_s
        self.program_version = ""

    def call(self, name: str, /, **args: Any) -> Any:  # noqa: ANN401
        """Makes one call; returns its result or raises CallError or
        StoppedAnswering (no answer within call_timeout_s, or the program
        closed the pipe during the call). When the program had already
        closed an idle connection, the send fails at once with "closed" and
        the request never left: the call reconnects once and sends again."""
        with self._lock:
            conn = self._conn
            if conn is None:
                raise StoppedAnswering()
            try:
                request: dict[str, Any] = {"call": name, "args": args}
                if self.client_name:
                    request["client"] = self.client_name
                try:
                    conn.send(request)
                except pipe_wire.PipeError as error:
                    if error.code != "closed" or self._reopen is None:
                        raise
                    # Only a send that failed as closed: nothing was sent, so
                    # sending again cannot run the call twice. Once, no loop.
                    self._drop()
                    try:
                        conn = self._conn = self._reopen()
                    except ClientError:
                        raise StoppedAnswering() from None
                    conn.send(request)
                reply = conn.recv(timeout=self.call_timeout_s)
            except pipe_wire.PipeError as error:
                if error.code == "bad_frame":  # read whole; the pipe is fine
                    text = f"Unreadable answer to '{name}': {error}."
                    raise CallError(text) from None
                # No answer in time, the pipe closed, or a write that
                # couldn't finish: the call may have run.
                self._drop()
                raise StoppedAnswering() from None
            except BaseException:
                # Interrupted between the request and its whole answer
                # (Ctrl-C, a test's stall watch): that answer may still come
                # and would be read as the next call's, so the connection goes.
                self._drop()
                raise
        if not isinstance(reply, dict) or "ok" not in reply:
            raise CallError(f"Unreadable answer to '{name}'.")
        if not reply["ok"]:
            raise CallError(
                str(reply.get("error") or "Unknown error."),
                str(reply.get("code") or "failed"),
            )
        return reply.get("result")

    # Test mode only (the program started with --test-api); otherwise these
    # raise CallError with code "unknown_call".

    def send_input(self, device: str, kind: str, id: int, value: Any) -> Any:  # noqa: A002, ANN401
        """A stick input as the joystick driver reports it (test.send_input):
        kind "axis" (value -1 to 1), "button" (true/false) or "hat" ([x, y])."""
        return self.call(
            "test.send_input", device=device, kind=kind, id=id, value=value
        )

    def read_outputs(self) -> dict:
        """{"vjoy", "xbox", "keyboard", "mouse"} (test.read_outputs)."""
        return self.call("test.read_outputs")

    def step_clock(self, ms: int) -> dict:
        """Moves the program's clock on by ms (test.step_clock)."""
        return self.call("test.step_clock", ms=ms)

    def reset_test(self) -> dict:
        """Forgets sent keys and mouse input; fake devices at rest (test.reset)."""
        return self.call("test.reset")

    def _drop(self) -> None:
        conn, self._conn = self._conn, None
        if conn is not None:
            try:
                conn.close()
            except (OSError, pipe_wire.PipeError):
                pass

    def close(self) -> None:
        with self._lock:
            self._drop()

    def __enter__(self) -> Client:
        return self

    def __exit__(self, *exc: object) -> None:
        self.close()


def connect(
    timeout_s: float = 5.0,
    *,
    endpoint: Path | str | None = None,
    client_name: str | None = None,
) -> Client:
    """Connects to the running program and checks its protocol version.
    client_name (for example "mcp") goes with every request as "client".

    Raises Off (no endpoint file), NotRunning (pipe gone, silent, or the
    file left over or out of date) or VersionMismatch.
    """
    path = Path(endpoint) if endpoint is not None else endpoint_path()
    info = read_endpoint(path)
    # Alive first: a file left over by any version means not running.
    pid = info.get("pid")
    if isinstance(pid, int) and not _process_alive(pid):
        raise NotRunning(_not_running("its endpoint file is left over"))
    file_version = info.get("version")
    if file_version is not None and file_version != PROTOCOL_VERSION:
        raise VersionMismatch(_mismatch_text(file_version))
    try:
        key = bytes.fromhex(str(info["key"]))
    except ValueError:
        raise Off(_off("endpoint key unreadable")) from None
    # The pipe must belong to the program that wrote the file (S12).
    expect_pid = pid if isinstance(pid, int) and pid > 0 else None
    address = str(info["address"])
    client = Client(
        _open_pipe(address, key, timeout_s, expect_pid),
        client_name=client_name,
        reopen=lambda: _open_pipe(address, key, timeout_s, expect_pid),
    )
    try:
        hello = client.call("hello")
    except StoppedAnswering:
        # Reached the pipe but no handshake: couldn't be reached at the start.
        client.close()
        raise NotRunning(_not_running("it didn't answer the handshake")) from None
    except BaseException:
        client.close()
        raise
    version = hello.get("version") if isinstance(hello, dict) else None
    if version != PROTOCOL_VERSION:
        client.close()
        raise VersionMismatch(_mismatch_text(version))
    client.program_version = str(hello.get("program_version", ""))
    return client


def _mismatch_text(version: object) -> str:
    return (
        f"Gremlin-Platforms speaks control protocol {version}; this client "
        f"speaks {PROTOCOL_VERSION}. Use a client from the same "
        "Gremlin-Platforms version."
    )
