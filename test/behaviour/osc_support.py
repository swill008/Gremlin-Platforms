# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Helpers for the OSC behaviour tests (D-OSC-TEST-LOOPBACK): OSC encoded and
decoded here with struct (no new dependency), a loopback UDP socket on an
OS-picked port, OSC's module file written before the program starts, and one
program per module file.

Only 127.0.0.1 with OS-picked ports; every wait is bounded; nothing here
loads a real vJoy (the program is in test mode)."""

from __future__ import annotations

import json
import pathlib
import socket
import struct
import time
from collections.abc import Callable
from typing import Any

import pytest

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]  (tools/gremlin_mcp/)

from .harness import AnotherCopyOpen, Gremlin, Program

OSC_ID = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"
OSC_DEVICE = OSC_ID
TARGET = "t-main"  # the id of the target pointing at the test's socket
WAIT_S = 5.0


# -- OSC on the wire ---------------------------------------------------------


def _pad(data: bytes) -> bytes:
    return data + b"\0" * (4 - len(data) % 4)


def encode(address: str, *args: Any) -> bytes:  # noqa: ANN401
    """One OSC message: int -> i, float -> f, str -> s, bool -> T / F."""
    tags = ","
    body = b""
    for a in args:
        if isinstance(a, bool):
            tags += "T" if a else "F"
        elif isinstance(a, int):
            tags += "i"
            body += struct.pack(">i", a)
        elif isinstance(a, float):
            tags += "f"
            body += struct.pack(">f", a)
        else:
            tags += "s"
            body += _pad(str(a).encode())
    return _pad(address.encode()) + _pad(tags.encode()) + body


def decode(packet: bytes) -> tuple[str, list[Any]]:
    """(address, values) of one OSC message."""

    def string(at: int) -> tuple[str, int]:
        end = packet.index(b"\0", at)
        return packet[at:end].decode(), (end + 4) & ~3

    address, at = string(0)
    tags, at = string(at)
    values: list[Any] = []
    for tag in tags[1:]:
        if tag == "i":
            values.append(struct.unpack_from(">i", packet, at)[0])
            at += 4
        elif tag == "f":
            values.append(round(struct.unpack_from(">f", packet, at)[0], 5))
            at += 4
        elif tag == "s":
            text, at = string(at)
            values.append(text)
        elif tag in "TF":
            values.append(tag == "T")
    return address, values


class Udp:
    """The test's own UDP socket on 127.0.0.1 (OS-picked port): sends to the
    program's OSC port and receives what the program sends."""

    def __init__(self) -> None:
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        # Windows: a send to a closed port (the close-port test) makes the next
        # receive fail with WSAECONNRESET (an ICMP port-unreachable). Off.
        if hasattr(socket, "SIO_UDP_CONNRESET"):
            self.sock.ioctl(socket.SIO_UDP_CONNRESET, False)  # pyright: ignore[reportAttributeAccessIssue]
        self.sock.bind(("127.0.0.1", 0))
        self.port: int = self.sock.getsockname()[1]
        self.target_port = 0
        self.got: list[tuple[str, list[Any]]] = []

    def send(self, address: str, *args: Any) -> None:  # noqa: ANN401
        self.sock.sendto(encode(address, *args), ("127.0.0.1", self.target_port))

    def _pull(self, timeout: float) -> bool:
        self.sock.settimeout(timeout)
        try:
            data, _ = self.sock.recvfrom(65535)
        except (TimeoutError, socket.timeout):
            return False
        except ConnectionResetError:
            return True  # a port-unreachable note, not a message: keep reading
        self.got.append(decode(data))
        return True

    def drain(self) -> None:
        while self._pull(0.05):
            pass
        self.got.clear()

    def wait_for(self, address: str, timeout: float = WAIT_S,
                 where: Callable[[list[Any]], bool] | None = None
                 ) -> list[Any] | None:
        """The values of the first message on `address` (matching `where`),
        taking what was already received first; None after the timeout. Only
        that message is taken: the others stay for a later wait."""
        deadline = time.monotonic() + timeout
        seen = 0
        while True:
            while seen < len(self.got):
                a, v = self.got[seen]
                seen += 1
                if a == address and (where is None or where(v)):
                    del self.got[seen - 1]
                    return v
            left = deadline - time.monotonic()
            if left <= 0 or not self._pull(min(left, 0.2)):
                if time.monotonic() >= deadline:
                    return None

    def addresses(self, quiet_s: float = 0.4) -> list[str]:
        """Every address received until the line has been quiet for quiet_s."""
        while self._pull(quiet_s):
            pass
        return [a for a, _ in self.got]

    def close(self) -> None:
        self.sock.close()


def wait_until(check: Callable[[], bool], timeout: float = WAIT_S) -> bool:
    deadline = time.monotonic() + timeout
    while True:
        if check():
            return True
        if time.monotonic() >= deadline:
            return False
        time.sleep(0.05)


# -- OSC's module file and the profile ------------------------------------------


def _uid(n: int) -> str:
    return f"{n:032x}"


# (label, type, number, extra row settings, vJoy output). Every input here is
# bound to a vJoy 1 button or axis in the profile `profile_xml` writes.
INPUTS: list[tuple[str, str, int, dict[str, Any], tuple[str, int]]] = [
    ("/btn/plain", "button", 1, {}, ("button", 1)),
    ("/btn/noarg", "button", 2, {}, ("button", 2)),
    ("/chg/x", "button", 3, {"mode": "change"}, ("button", 3)),
    ("/data/x", "button", 4, {"mode": "button", "cmd_mode": "data",
                              "data": ["go", "1"]}, ("button", 4)),
    ("/pat/*", "button", 5, {}, ("button", 5)),
    ("/pat/exact", "button", 6, {}, ("button", 8)),
    ("/enc/pulse", "button", 7, {"mode": "encoder", "enc_output": "pulse_cw",
                                 "enc_format": "auto", "delay_ms": 100},
     ("button", 9)),
    ("/sentinel", "button", 8, {}, ("button", 64)),
    ("/ax/main", "axis", 1, {"mode": "axis"}, ("axis", 3)),
    ("/enc/ax", "axis", 2, {"mode": "encoder", "enc_output": "axis",
                            "enc_format": "auto", "enc_step": 0.05},
     ("axis", 4)),
    ("/ax/inv", "axis", 3, {"mode": "axis", "invert": True,
                            "deadzone": [-0.1, 0.1]}, ("axis", 5)),
]


def input_rows() -> list[dict[str, Any]]:
    rows = []
    for n, (label, kind, number, extra, _) in enumerate(INPUTS, start=1):
        rows.append({"uid": _uid(n), "type": kind, "id": number,
                     "label": label, **extra})
    return rows


def module_doc(udp_port: int, server: dict[str, Any] | None = None,
               feedback: list[dict[str, Any]] | None = None) -> dict[str, Any]:
    return {
        "device": "OSC",
        "direction": "source",
        "inputs": input_rows(),
        "server": {"enabled": True, **(server or {})},
        "targets": [{"id": TARGET, "name": "Test", "host": "127.0.0.1",
                     "port": udp_port}],
        "feedback": FEEDBACK if feedback is None else feedback,
    }


# Feedback rows (S102-S106): the mode name at Run start, a vJoy button's
# state, and a row to the last sender (the sync address answers it).
FEEDBACK: list[dict[str, Any]] = [
    {"id": "fb-mode", "enabled": True, "source": {"kind": "mode"},
     "target": TARGET, "address": "/fb/mode", "min": 0, "max": 1,
     "type": "text"},
    {"id": "fb-b1", "enabled": True,
     "source": {"kind": "vjoy_button", "device": 1, "input": 1},
     "target": TARGET, "address": "/fb/b1", "min": 0, "max": 1,
     "type": "float"},
    {"id": "fb-reply", "enabled": True, "source": {"kind": "mode"},
     "target": "reply", "address": "/fb/reply", "min": 0, "max": 1,
     "type": "text"},
]


def _action_root(root_id: str, child_id: str) -> str:
    return (
        f'<action id="{root_id}" type="root"><actions><action-id>{child_id}'
        "</action-id></actions>"
        '<property type="string"><name>action-label</name><value>Root</value>'
        '</property><property type="activation-mode"><name>activation-mode'
        "</name><value>disallowed</value></property></action>"
    )


def _map_to_vjoy(action_id: str, kind: str, number: int) -> str:
    if kind == "axis":
        extra = (
            '<property type="axis_mode"><name>axis-mode</name><value>absolute'
            "</value></property>"
            '<property type="float"><name>axis-scaling</name><value>1.0'
            "</value></property>"
        )
    else:
        extra = (
            '<property type="bool"><name>button-inverted</name><value>False'
            "</value></property>"
        )
    return (
        f'<action id="{action_id}" type="map-to-vjoy">'
        '<property type="int"><name>vjoy-device-id</name><value>1</value>'
        f'</property><property type="int"><name>vjoy-input-id</name><value>{number}'
        '</value></property><property type="input_type"><name>vjoy-input-type'
        f"</name><value>{kind}</value></property>{extra}"
        '<property type="string"><name>action-label</name><value>Map to vJoy'
        '</value></property><property type="activation-mode"><name>'
        "activation-mode</name><value>both</value></property></action>"
    )


def _send_osc(action_id: str, target: str, address: str, values: list[dict],
              activation: str) -> str:
    def prop(kind: str, name: str, value: str) -> str:
        return (f'<property type="{kind}"><name>{name}</name><value>{value}'
                "</value></property>")

    text = json.dumps(values).replace("&", "&amp;").replace("<", "&lt;")
    return (
        f'<action id="{action_id}" type="send-osc">'
        + prop("string", "target", target)
        + prop("string", "address", address)
        + prop("string", "values", text)
        + prop("string", "action-label", "Send OSC")
        + prop("activation-mode", "activation-mode", activation)
        + "</action>"
    )


STICK_ID = "7e570001-0001-7e57-7e57-000000000001"


def _input(device: str, kind: str, number: int, root_id: str,
           uid: str | None = None) -> str:
    uid_xml = f"<osc-uid>{uid}</osc-uid>" if uid else ""
    return (
        f"<input><device-id>{device}</device-id><input-type>{kind}</input-type>"
        f"<mode>Default</mode><input-id>{number}</input-id>{uid_xml}"
        f"<action-configuration><root-action>{root_id}</root-action>"
        f"<behavior>{kind}</behavior></action-configuration></input>"
    )


# Stick buttons that send OSC: number -> (target, address, values, activation).
FIXED = [{"source": "fixed", "value": "0.5", "type": "float"},
         {"source": "fixed", "value": "7", "type": "int"},
         {"source": "fixed", "value": "hi", "type": "text"},
         {"source": "fixed", "value": "1", "type": "bool"}]
SENDS: dict[int, tuple[str, str, list[dict], str]] = {
    1: (TARGET, "/out/a", FIXED, "press"),
    2: (TARGET, "/out/b", [{"source": "fixed", "value": "2", "type": "int"}],
        "release"),
    3: (TARGET, "/out/in", [{"source": "input", "value": "", "type": "auto"}],
        "both"),
    4: ("reply", "/out/reply", [{"source": "fixed", "value": "3",
                                 "type": "int"}], "press"),
    5: ("t-missing", "/out/missing", [], "press"),
    6: (TARGET, "/out/*", [], "press"),
}


def profile_xml() -> str:
    inputs, actions = [], []
    n = 0

    def next_id() -> tuple[str, str]:
        nonlocal n
        n += 1
        return (f"00000000-0000-0000-0000-0000000b{n:04x}0",
                f"00000000-0000-0000-0000-0000000b{n:04x}1")

    for index, (_, kind, number, _extra, (out_kind, out_number)) in enumerate(
            INPUTS, start=1):
        root, child = next_id()
        inputs.append(_input(OSC_DEVICE, kind, number, root, _uid(index)))
        actions.append(_action_root(root, child))
        actions.append(_map_to_vjoy(child, out_kind, out_number))
    for number, (target, address, values, activation) in SENDS.items():
        root, child = next_id()
        inputs.append(_input(STICK_ID, "button", number, root))
        actions.append(_action_root(root, child))
        actions.append(_send_osc(child, target, address, values, activation))
    return (
        '<?xml version="1.0" ?><profile version="16"><inputs>'
        + "".join(inputs)
        + '</inputs><settings><startup-mode>Default</startup-mode>'
        "<macro-default-delay>0.05</macro-default-delay></settings><library>"
        + "".join(actions)
        + "</library><modes><mode>Default</mode></modes><scripts/>"
        "<devices/></profile>"
    )


# -- one program with OSC's file ----------------------------------------------


class OscRig:
    """A program in test mode with OSC's module file written first, its
    loopback listener open, the profile loaded and running."""

    def __init__(self, home: pathlib.Path, work: pathlib.Path,
                 server: dict[str, Any] | None = None,
                 feedback: list[dict[str, Any]] | None = None) -> None:
        self.udp = Udp()
        folder = home / ctl.USER_DATA_FOLDER / "modules" / "OSC"
        folder.mkdir(parents=True)
        (folder / "device.json").write_text(
            json.dumps({"format": 1, "id": OSC_ID, "name": "OSC"}),
            encoding="utf-8")
        (folder / "module.json").write_text(
            json.dumps(module_doc(self.udp.port, server, feedback), indent=2),
            encoding="utf-8")
        self.program = Program(home)
        self.view = Gremlin(self.program, work)
        self.profile = work / "osc_profile.xml"
        self.profile.write_text(profile_xml(), encoding="utf-8")
        self.port = 0
        self._base = ""
        self._changes = 0

    def start(self) -> None:
        try:
            self.program.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        try:
            self.open_port()
        except ctl.CallError as e:
            if e.code == "unknown_call":
                pytest.skip("this program build has no test.osc_loopback")
            raise
        self.program.call("profile.load", path=str(self.profile))
        self.trace(True)
        self.restart_run()

    def open_port(self) -> int:
        answer = self.program.call("test.osc_loopback", on=True)
        self.port = int(answer["port"])
        self.udp.target_port = self.port
        return self.port

    def restart_run(self) -> None:
        """A clean start: Run stopped, outputs at rest, our socket empty, Run
        started (the feedback sent at Run start is then in our socket)."""
        self.program.call("run.stop")
        self.program.call("test.reset")
        self.udp.drain()
        self._base = self.trace_text()
        answer = self.program.call("run.start")
        assert answer == {"run": "running"}, answer
        # The Run's start writes every vJoy 1 output once (at rest); a test
        # reads only the writes after it (`new_changes`).
        self._changes = len(self.view.changes())

    def new_changes(self) -> list[dict[str, Any]]:
        """vJoy 1's writes since this test's Run started."""
        return self.view.changes()[self._changes:]

    def trace(self, on: bool) -> None:
        """Tracing and the OSC row's five areas (01 S146: the areas are
        their own ticks, off until ticked)."""
        call = "trace.on" if on else "trace.off"
        self.program.call(call)
        self.program.call(call, category="osc")

    def trace_text(self) -> str:
        lines = self.program.call("log", which="trace", lines=500)
        if isinstance(lines, dict):
            lines = lines.get("lines", [])
        return "\n".join(str(x) for x in lines)

    def trace_has(self, *words: str, timeout: float = WAIT_S) -> bool:
        """Each word is in the trace more often than it was when this test's
        Run started (earlier tests' lines don't count)."""
        def new() -> bool:
            now = self.trace_text()
            return all(now.count(w) > self._base.count(w) for w in words)

        return wait_until(new, timeout)

    def settle(self) -> None:
        """Every message sent before this has been handled: the sentinel input
        is bound to vJoy button 64 and messages are handled in order."""
        v = self.view
        self.udp.send("/sentinel", 1)
        assert wait_until(lambda: v.button(64)), "sentinel press never arrived"
        self.udp.send("/sentinel", 0)
        assert wait_until(lambda: not v.button(64)), "sentinel release never arrived"

    def stop(self) -> None:
        self.program.stop()
        self.udp.close()


def make_rig(tmp_path_factory: pytest.TempPathFactory, name: str,
             server: dict[str, Any] | None = None,
             feedback: list[dict[str, Any]] | None = None) -> OscRig:
    rig = OscRig(tmp_path_factory.mktemp(f"osc-home-{name}"),
                 tmp_path_factory.mktemp(f"osc-work-{name}"), server, feedback)
    try:
        rig.start()
    except BaseException:
        rig.stop()
        raise
    return rig
