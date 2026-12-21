# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""tools/gremlin_mcp/pipe_wire.py: gremlin-pipe 1 (page 13 S1, S9, S12; page 12 S25).

Two parts:

- golden: the MACs and encoded frames for a fixed key and fixed nonces,
  pinned here and in test/golden_files/pipe_wire_handshake.json so the Rust
  twin can be held to the same bytes. Refresh on purpose (a spec change):

      python test/unit/test_pipe_wire.py --update

- loopback: a real named pipe in this process (listener thread + connect),
  each test bounded to a few seconds.
"""

from __future__ import annotations

import ctypes
import json
import os
import re
import secrets
import struct
import sys
import threading
import time
from collections.abc import Callable, Iterator
from ctypes import wintypes
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "gremlin_mcp"))

import pipe_wire as w  # noqa: E402  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp)

GOLDEN = (Path(__file__).resolve().parents[1] / "golden_files"
          / "pipe_wire_handshake.json")

KEY = bytes(range(32))
SERVER_NONCE = bytes(range(32, 64)).hex()
CLIENT_NONCE = bytes(range(64, 96)).hex()

# Pinned by hand (cross-checked with .NET HMACSHA256 on 2026-12-11).
EXPECTED_MACS = {
    "control": (
        "7e1d6b7c6309b1d40e568dfbbe3595c256e6db92be909d5b37234be12c71a663",
        "723fdb9cd2039be5cda1545029e397d1acc44656d387b84bab95d5e4060d84b8",
    ),
    "helper": (
        "7577006c2e370e3fc7440d385eb1cb943d0d28a043925becd951dcc4e65938c3",
        "9a5789f09ea8e2c5d4740897df7d007020ebcab98bf4e458637907e60667b79e",
    ),
}


def _golden_vectors() -> dict:
    links = {}
    for link in ("control", "helper"):
        client = w.client_mac(KEY, link, SERVER_NONCE, CLIENT_NONCE)
        server = w.server_mac(KEY, link, SERVER_NONCE, CLIENT_NONCE)
        frames = {
            "1_server_hello": {"proto": "gremlin-pipe", "v": 1, "link": link,
                               "nonce": SERVER_NONCE},
            "2_client_answer": {"v": 1, "nonce": CLIENT_NONCE, "mac": client},
            "3_server_ok": {"ok": True, "mac": server},
            "3_server_refuse_auth": {"ok": False, "code": "auth_failed",
                                     "error": "the key check failed", "v": 1},
            "3_server_refuse_version": {
                "ok": False, "code": "version_mismatch",
                "error": "pipe protocol 1 expected, got 2", "v": 1},
        }
        links[link] = {
            "client_mac_text": (f"gremlin-pipe 1 client|{link}|"
                                f"{SERVER_NONCE}|{CLIENT_NONCE}"),
            "server_mac_text": (f"gremlin-pipe 1 server|{link}|"
                                f"{SERVER_NONCE}|{CLIENT_NONCE}"),
            "client_mac": client,
            "server_mac": server,
            "frames": {name: {"object": obj, "bytes_hex": w.encode_frame(obj).hex()}
                       for name, obj in frames.items()},
        }
    unicode_obj = {"t": "é€", "n": [1, 2.5, None, False]}
    return {
        "about": "gremlin-pipe 1 handshake vectors (native/crates/core/src/wire.rs); "
                 "HMAC-SHA256, frames are 4-byte big-endian length + UTF-8 JSON "
                 "with separators (',', ':') and no ASCII escaping",
        "wire_version": w.WIRE_VERSION,
        "handshake_frame_max": w.HANDSHAKE_FRAME_MAX,
        "frame_hard_cap": w.FRAME_HARD_CAP,
        "key_hex": KEY.hex(),
        "server_nonce": SERVER_NONCE,
        "client_nonce": CLIENT_NONCE,
        "links": links,
        "unicode_frame": {"object": unicode_obj,
                          "bytes_hex": w.encode_frame(unicode_obj).hex()},
    }


def _dump(data: dict) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


# ---------------------------------------------------------------------------
# Golden

@pytest.mark.parametrize("link", ["control", "helper"])
def test_golden_macs(link: str) -> None:
    client, server = EXPECTED_MACS[link]
    assert w.client_mac(KEY, link, SERVER_NONCE, CLIENT_NONCE) == client
    assert w.server_mac(KEY, link, SERVER_NONCE, CLIENT_NONCE) == server


def test_golden_frame_bytes() -> None:
    hello = w.encode_frame({"proto": "gremlin-pipe", "v": 1, "link": "control",
                            "nonce": SERVER_NONCE})
    body = ('{"proto":"gremlin-pipe","v":1,"link":"control","nonce":"'
            + SERVER_NONCE + '"}').encode()
    assert hello == struct.pack(">I", len(body)) + body
    assert w.encode_frame({"ok": False, "code": "auth_failed",
                           "error": "the key check failed", "v": 1}).hex() == (
        "000000467b226f6b223a66616c73652c22636f6465223a22617574685f6661696c6564"
        "222c226572726f72223a22746865206b657920636865636b206661696c6564222c2276"
        "223a317d")
    assert w.encode_frame({"t": "é€"}).hex() == "0000000d7b2274223a22c3a9e282ac227d"


def test_golden_file_matches() -> None:
    assert GOLDEN.exists(), "run: python test/unit/test_pipe_wire.py --update"
    saved = json.loads(GOLDEN.read_text(encoding="utf-8"))
    assert saved == json.loads(_dump(_golden_vectors()))
    for link, (client, server) in EXPECTED_MACS.items():
        assert saved["links"][link]["client_mac"] == client
        assert saved["links"][link]["server_mac"] == server


# ---------------------------------------------------------------------------
# Loopback helpers

# Longest wait for a step that should succeed at once. A shared CI runner can
# stall a thread for seconds (run 49170649859: a 3 s handshake timed out); a
# generous bound costs nothing when nothing is wrong. Tests that expect a
# timeout use their own short ones.
WAIT_S = 20.0

Pipe = tuple[str, Callable[..., w.Listener], list[w.Connection]]

def _name() -> str:
    return f"gremlin-pipe-test-{os.getpid()}-{secrets.token_hex(4)}"


class _Server:

    """Runs one accept (or raw accept) on a thread and keeps the outcome."""

    def __init__(self, listener: w.Listener, *, raw: bool = False,
                 timeout: float | None = WAIT_S,
                 expect_pid: int | None = None) -> None:
        self.stop = threading.Event()
        self.conn: w.Connection | None = None
        self.error: BaseException | None = None
        self.returned = False

        def run() -> None:
            try:
                fn = listener._accept_raw if raw else listener.accept
                self.conn = fn(self.stop, timeout, expect_pid)
            except BaseException as e:  # noqa: BLE001
                self.error = e
            self.returned = True

        self.thread = threading.Thread(target=run, daemon=True)
        self.thread.start()

    def join(self) -> None:
        self.thread.join(WAIT_S + 5.0)
        assert not self.thread.is_alive(), "accept did not return"


@pytest.fixture
def pipe() -> Iterator[Pipe]:
    name = _name()
    listeners: list[w.Listener] = []
    conns: list[w.Connection] = []

    def make(**kw: object) -> w.Listener:
        link = str(kw.pop("link", "control"))
        lst = w.Listener(name, KEY, link, allow_admins=bool(kw.get("allow_admins")))
        listeners.append(lst)
        return lst

    yield name, make, conns
    for c in conns:
        c.close()
    for lst in listeners:
        lst.close()


def _pair(name: str, make: Callable[..., w.Listener],
          conns: list[w.Connection], expect_pid: int | None = None,
          ) -> tuple[w.Listener, w.Connection, w.Connection]:
    listener = make()
    server = _Server(listener)
    client = w.connect(name, KEY, "control", timeout=WAIT_S, expect_pid=expect_pid)
    server.join()
    assert server.error is None, server.error
    assert server.conn is not None
    conns += [client, server.conn]
    return listener, server.conn, client


# ---------------------------------------------------------------------------
# Loopback tests

def test_round_trip(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    assert srv.peer_pid == os.getpid()
    assert cli.peer_pid == os.getpid()
    cli.send({"cmd": "hello", "x": "é", "n": [1, 2]})
    assert srv.recv(WAIT_S) == {"cmd": "hello", "x": "é", "n": [1, 2]}
    srv.send({"ok": True})
    assert cli.recv(WAIT_S) == {"ok": True}


def test_full_name_accepted(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    server = _Server(listener)
    cli = w.connect(w.PIPE_PREFIX + name, KEY, "control", timeout=WAIT_S)
    server.join()
    conns += [cli, server.conn]
    assert server.error is None


def test_listener_serves_several_clients(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener, _, _ = _pair(name, make, conns)
    server = _Server(listener)
    cli = w.connect(name, KEY, "control", timeout=WAIT_S)
    server.join()
    conns += [cli, server.conn]
    assert server.error is None and server.conn is not None


def test_wrong_key_auth_failed(pipe: Pipe) -> None:
    name, make, conns = pipe
    server = _Server(make())
    with pytest.raises(w.PipeError) as e:
        w.connect(name, b"x" * 32, "control", timeout=WAIT_S)
    assert e.value.code == "auth_failed"
    server.join()
    assert isinstance(server.error, w.PipeError) and server.error.code == "auth_failed"


def test_wrong_link_auth_failed(pipe: Pipe) -> None:
    name, make, conns = pipe
    server = _Server(make())
    with pytest.raises(w.PipeError) as e:
        w.connect(name, KEY, "helper", timeout=WAIT_S)
    assert e.value.code == "auth_failed"
    server.join()
    assert isinstance(server.error, w.PipeError) and server.error.code == "auth_failed"


def test_listener_usable_after_failed_handshake(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    server = _Server(listener)
    with pytest.raises(w.PipeError):
        w.connect(name, b"y" * 32, "control", timeout=WAIT_S)
    server.join()
    server = _Server(listener)
    cli = w.connect(name, KEY, "control", timeout=WAIT_S)
    server.join()
    conns += [cli, server.conn]
    assert server.error is None


def test_version_mismatch_client_newer(pipe: Pipe) -> None:
    """A client speaking v2: the server answers version_mismatch with its v."""
    name, make, conns = pipe
    server = _Server(make())
    raw = w._open_client(name, time.monotonic() + WAIT_S)
    conns.append(raw)
    hello = raw.recv(WAIT_S)
    assert hello["proto"] == "gremlin-pipe" and hello["v"] == 1
    raw.send({"v": 2, "nonce": CLIENT_NONCE, "mac": "00"})
    answer = raw.recv(WAIT_S)
    assert answer == {"ok": False, "code": "version_mismatch",
                      "error": "pipe protocol 1 expected, got 2", "v": 1}
    server.join()
    assert isinstance(server.error, w.PipeError)
    assert server.error.code == "version_mismatch"


def test_version_mismatch_server_newer(pipe: Pipe) -> None:
    """A server speaking v2: connect() reports version_mismatch."""
    name, make, conns = pipe
    server = _Server(make(), raw=True)
    holder: dict = {}

    def fake_server() -> None:
        server.join()
        conn = server.conn
        assert conn is not None
        holder["conn"] = conn
        conn.send({"proto": "gremlin-pipe", "v": 2, "link": "control",
                   "nonce": SERVER_NONCE})

    t = threading.Thread(target=fake_server, daemon=True)
    t.start()
    with pytest.raises(w.PipeError) as e:
        w.connect(name, KEY, "control", timeout=WAIT_S)
    t.join(WAIT_S)
    conns.append(holder["conn"])
    assert e.value.code == "version_mismatch"


def test_too_large_within_cap_keeps_connection(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    big = {"blob": "a" * (2 * 1024 * 1024)}
    sender = threading.Thread(target=cli.send, args=(big,), daemon=True)
    sender.start()
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S, max_size=1024 * 1024)
    assert e.value.code == "too_large"
    sender.join(WAIT_S)
    assert not sender.is_alive()
    cli.send({"after": 1})
    assert srv.recv(WAIT_S) == {"after": 1}
    assert not srv.closed


def test_over_hard_cap_closes(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    cli._write_raw(struct.pack(">I", w.FRAME_HARD_CAP + 1))
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S)
    assert e.value.code == "too_large"
    assert srv.closed
    with pytest.raises(w.PipeError) as e:
        srv.recv(0.5)
    assert e.value.code == "closed"


def test_send_over_hard_cap_refused(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    with pytest.raises(w.PipeError) as e:
        cli.send({"blob": "a" * w.FRAME_HARD_CAP})
    assert e.value.code == "too_large"
    cli.send({"still": "open"})
    assert srv.recv(WAIT_S) == {"still": "open"}


@pytest.mark.parametrize("body", [b"not json", b"[1,2]", b"\xff\xfe", b""])
def test_bad_frame_keeps_connection(pipe: Pipe, body: bytes) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    cli._write_raw(struct.pack(">I", len(body)) + body)
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S)
    assert e.value.code == "bad_frame"
    cli.send({"next": True})
    assert srv.recv(WAIT_S) == {"next": True}


def test_recv_timeout_keeps_connection(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    t0 = time.monotonic()
    with pytest.raises(w.PipeError) as e:
        srv.recv(0.3)
    assert e.value.code == "timeout"
    assert 0.25 <= time.monotonic() - t0 < WAIT_S
    cli.send({"late": 1})
    assert srv.recv(WAIT_S) == {"late": 1}


def test_partial_frame_times_out_and_closes(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch,
) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    monkeypatch.setattr(w, "IO_TIMEOUT_S", 0.3)
    cli._write_raw(struct.pack(">I", 100) + b'{"a":')
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S)
    assert e.value.code == "timeout"
    assert srv.closed


class _Interrupt(BaseException):
    """What the test stall watch (TestStalled) or Ctrl-C raises mid-wait."""


def test_interrupted_recv_closes_and_leaves_no_read_posted(
    pipe: Pipe, monkeypatch: pytest.MonkeyPatch,
) -> None:
    """H4: an exception in the wait for an answer used to leave the
    overlapped read posted and the connection open. The next call's read
    queued behind it: the stray read took the late answer's length, the
    next read took body bytes as a length, and the client gave up
    (StoppedAnswering at the test's teardown)."""
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    real_wait = cli._wait

    def interrupted(event: int, deadline: float | None) -> str:
        monkeypatch.setattr(cli, "_wait", real_wait)
        raise _Interrupt

    monkeypatch.setattr(cli, "_wait", interrupted)
    with pytest.raises(_Interrupt):
        cli.recv(WAIT_S)
    # The read was cancelled and the connection closed: nothing posted is
    # left to swallow the bytes of a later answer.
    assert cli.closed
    with pytest.raises(w.PipeError) as e:
        cli.send({"next": 1})
    assert e.value.code == "closed"
    # The server sees the client gone (not a half-read stream).
    with pytest.raises(w.PipeError):
        srv.send({"late": "answer"})
        srv.recv(WAIT_S)


def test_close_from_other_thread_wakes_recv(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, _ = _pair(name, make, conns)
    result: dict = {}

    def reader() -> None:
        try:
            srv.recv(None)
        except w.PipeError as e:
            result["code"] = e.code

    t = threading.Thread(target=reader, daemon=True)
    t.start()
    time.sleep(0.2)
    srv.close()
    t.join(WAIT_S)
    assert not t.is_alive()
    assert result.get("code") == "closed"


def test_peer_close_seen_as_closed(pipe: Pipe) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    cli.close()
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S)
    assert e.value.code == "closed"


def test_accept_returns_none_when_stop_set(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    server = _Server(listener, timeout=None)
    time.sleep(0.2)
    assert not server.returned
    t0 = time.monotonic()
    server.stop.set()
    server.join()
    assert time.monotonic() - t0 < 1.0
    assert server.error is None and server.conn is None
    # Still usable afterwards.
    server = _Server(listener)
    cli = w.connect(name, KEY, "control", timeout=WAIT_S)
    server.join()
    conns += [cli, server.conn]
    assert server.error is None


def test_accept_timeout_returns_none(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    stop = threading.Event()
    t0 = time.monotonic()
    assert listener.accept(stop, timeout=0.3) is None
    assert time.monotonic() - t0 < 1.5


def test_listener_close_wakes_accept(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    server = _Server(listener, timeout=None)
    time.sleep(0.2)
    listener.close()
    server.join()
    assert server.conn is None


def test_second_listener_same_name_fails(pipe: Pipe) -> None:
    name, make, conns = pipe
    make()
    with pytest.raises(w.PipeError) as e:
        w.Listener(name, KEY, "control")
    assert e.value.code == "os_error"
    assert e.value.winerror == 5    # ERROR_ACCESS_DENIED (first instance)


def test_connect_without_server(pipe: Pipe) -> None:
    name, _, _ = pipe
    with pytest.raises(w.PipeError) as e:
        w.connect(name, KEY, "control", timeout=1.0)
    assert e.value.code == "os_error" and e.value.winerror == 2


def test_accept_expect_pid_mismatch(pipe: Pipe) -> None:
    name, make, conns = pipe
    listener = make()
    server = _Server(listener, expect_pid=os.getpid() + 4)
    with pytest.raises(w.PipeError):
        w.connect(name, KEY, "control", timeout=WAIT_S)
    server.join()
    assert isinstance(server.error, w.PipeError)
    assert server.error.code == "wrong_process"
    # The listener still works, and the right pid passes.
    server = _Server(listener, expect_pid=os.getpid())
    cli = w.connect(name, KEY, "control", timeout=WAIT_S)
    server.join()
    conns += [cli, server.conn]
    assert server.error is None


def test_connect_expect_pid_mismatch(pipe: Pipe) -> None:
    name, make, conns = pipe
    server = _Server(make())
    with pytest.raises(w.PipeError) as e:
        w.connect(name, KEY, "control", timeout=WAIT_S, expect_pid=os.getpid() + 4)
    assert e.value.code == "wrong_process"
    server.join()
    if server.conn is not None:
        conns.append(server.conn)


def test_connect_expect_pid_match(pipe: Pipe) -> None:
    name, make, conns = pipe
    _pair(name, make, conns, expect_pid=os.getpid())


# ---------------------------------------------------------------------------
# Access lists

_adv = ctypes.WinDLL("advapi32", use_last_error=True)
_k32 = ctypes.WinDLL("kernel32", use_last_error=True)
_GetSecurityInfo = _adv.GetSecurityInfo
_GetSecurityInfo.restype = wintypes.DWORD
_GetSecurityInfo.argtypes = [wintypes.HANDLE, ctypes.c_int, wintypes.DWORD,
                             ctypes.c_void_p, ctypes.c_void_p,
                             ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p,
                             ctypes.POINTER(ctypes.c_void_p)]
_GetNamedSecurityInfoW = _adv.GetNamedSecurityInfoW
_GetNamedSecurityInfoW.restype = wintypes.DWORD
_GetNamedSecurityInfoW.argtypes = [wintypes.LPCWSTR, ctypes.c_int, wintypes.DWORD,
                                   ctypes.c_void_p, ctypes.c_void_p,
                                   ctypes.POINTER(ctypes.c_void_p), ctypes.c_void_p,
                                   ctypes.POINTER(ctypes.c_void_p)]
_ToSddl = _adv.ConvertSecurityDescriptorToStringSecurityDescriptorW
_ToSddl.restype = wintypes.BOOL
_ToSddl.argtypes = [ctypes.c_void_p, wintypes.DWORD, wintypes.DWORD,
                    ctypes.POINTER(wintypes.LPWSTR), ctypes.c_void_p]
_LocalFree = _k32.LocalFree
_LocalFree.restype = ctypes.c_void_p
_LocalFree.argtypes = [ctypes.c_void_p]
_DACL = 4
_StrToSid = _adv.ConvertStringSidToSidW
_StrToSid.restype = wintypes.BOOL
_StrToSid.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(ctypes.c_void_p)]
_SidToStr = _adv.ConvertSidToStringSidW
_SidToStr.restype = wintypes.BOOL
_SidToStr.argtypes = [ctypes.c_void_p, ctypes.POINTER(wintypes.LPWSTR)]


def _canon_sid(text: str) -> str:
    """Canonical S-1-... form of a SID given as an SDDL alias or string.

    SDDL writes well-known SIDs as aliases ("LA" for the built-in
    Administrator, RID 500; "BA" for Administrators), so SDDL text must not
    be compared as text: both sides go through the real SID.
    """
    psid = ctypes.c_void_p()
    assert _StrToSid(text, ctypes.byref(psid)), text
    out = wintypes.LPWSTR()
    assert _SidToStr(psid, ctypes.byref(out))
    value = out.value or ""
    _LocalFree(ctypes.cast(out, ctypes.c_void_p))
    _LocalFree(psid)
    return value


def _sddl_from_sd(psd: ctypes.c_void_p) -> str:
    text = wintypes.LPWSTR()
    assert _ToSddl(psd, 1, _DACL, ctypes.byref(text), None)
    value = text.value or ""
    _LocalFree(ctypes.cast(text, ctypes.c_void_p))
    _LocalFree(psd)
    return value


def _handle_dacl(handle: int) -> str:
    psd = ctypes.c_void_p()
    rc = _GetSecurityInfo(handle, 6, _DACL, None, None, None, None, ctypes.byref(psd))
    assert rc == 0, rc
    return _sddl_from_sd(psd)


def _file_dacl(path: str) -> str:
    psd = ctypes.c_void_p()
    rc = _GetNamedSecurityInfoW(path, 1, _DACL, None, None, None, None,
                                ctypes.byref(psd))
    assert rc == 0, rc
    return _sddl_from_sd(psd)


def _aces(sddl: str) -> list[tuple[str, str, str]]:
    """(type, rights, sid) for each ACE of a D: part."""
    assert sddl.startswith("D:P"), sddl     # protected: nothing inherited
    return [(m.group(1), m.group(2), _canon_sid(m.group(3)))
            for m in re.finditer(r"\((\w+);[^;]*;([^;]*);[^;]*;[^;]*;([^)]*)\)", sddl)]


def test_canon_sid_alias_equals_full_sid() -> None:
    # An SDDL alias must canonicalise to the same text as its full SID.
    assert _canon_sid("BA") == "S-1-5-32-544"
    assert _canon_sid("SY") == "S-1-5-18"
    me = w._current_user_sid()
    assert _canon_sid(me) == me
    # "LA" (built-in Administrator, RID 500) is the machine's -500 SID.
    la = _canon_sid("LA")
    assert la.startswith("S-1-5-21-") and la.endswith("-500")
    assert _canon_sid(la) == la


def test_pipe_dacl_current_user_only(pipe: Pipe) -> None:
    _, make, _ = pipe
    listener = make()
    assert listener._pending is not None
    aces = _aces(_handle_dacl(listener._pending))
    assert len(aces) == 1
    kind, rights, sid = aces[0]
    assert kind == "A" and rights in ("GA", "FA")
    assert sid == _canon_sid(w._current_user_sid())


def test_pipe_dacl_allow_admins(pipe: Pipe) -> None:
    _, make, _ = pipe
    listener = make(allow_admins=True, link="helper")
    assert listener._pending is not None
    aces = _aces(_handle_dacl(listener._pending))
    assert sorted(a[2] for a in aces) == sorted([_canon_sid(w._current_user_sid()),
                                              _canon_sid("BA")])
    assert all(a[0] == "A" and a[1] in ("GA", "FA") for a in aces)


def test_write_private_file(tmp_path: Path) -> None:
    target = tmp_path / "endpoint.json"
    target.write_text("old", encoding="utf-8")
    w.write_private_file(target, b'{"pid": 1}')
    assert target.read_bytes() == b'{"pid": 1}'
    aces = _aces(_file_dacl(str(target)))
    assert aces == [("A", "FA", _canon_sid(w._current_user_sid()))]
    assert [p.name for p in tmp_path.iterdir()] == ["endpoint.json"]
    w.write_private_file(str(tmp_path / "new.key"), b"\x00" * 32)
    assert (tmp_path / "new.key").read_bytes() == b"\x00" * 32
    assert _aces(_file_dacl(str(tmp_path / "new.key"))) == [
        ("A", "FA", _canon_sid(w._current_user_sid()))]


if __name__ == "__main__":
    if "--update" in sys.argv:
        GOLDEN.write_text(_dump(_golden_vectors()), encoding="utf-8", newline="\n")
        print(f"wrote {GOLDEN}")  # noqa: T201
    else:
        print("usage: python test/unit/test_pipe_wire.py --update")  # noqa: T201


@pytest.mark.parametrize("value", [float("nan"), float("inf"), float("-inf")])
def test_send_nan_or_infinity_refused_and_connection_stays_usable(
    pipe: Pipe, value: float
) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    with pytest.raises(w.PipeError) as e:
        cli.send({"axis": value})
    assert e.value.code == "bad_frame"
    cli.send({"still": "open"})
    assert srv.recv(WAIT_S) == {"still": "open"}


@pytest.mark.parametrize("text", [b'{"a":NaN}', b'{"a":Infinity}', b'{"a":-Infinity}'])
def test_received_nan_or_infinity_text_refused_as_bad_frame(
    pipe: Pipe, text: bytes
) -> None:
    name, make, conns = pipe
    _, srv, cli = _pair(name, make, conns)
    cli._write_raw(struct.pack(">I", len(text)) + text)
    with pytest.raises(w.PipeError) as e:
        srv.recv(WAIT_S)
    assert e.value.code == "bad_frame"
    cli.send({"next": True})
    assert srv.recv(WAIT_S) == {"next": True}
