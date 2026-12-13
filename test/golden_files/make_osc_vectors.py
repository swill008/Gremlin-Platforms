# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/osc_vectors.json: OSC packets, address patterns
and value helpers as today's Python program handles them (Rust port), read by
native/crates/core/src/osc.rs tests.

Packets go through python-osc exactly as the program does (OscMessageBuilder
for sending, OscPacket for receiving, with the clock fixed). Patterns go
through gremlin.osc_pattern; value helpers through gremlin.osc. Every case's
expected values are asserted against the Python result while generating, so
the file cannot drift from the code.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_osc_vectors.py

Run it with a temporary USERPROFILE; it never loads real vJoy.
"""

from __future__ import annotations

import datetime
import json
import math
import os
import struct
import sys
import tempfile
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="osc_vectors_")
sys.path.insert(0, str(ROOT))

from pythonosc import osc_bundle_builder, osc_message_builder, osc_packet  # noqa: E402
from pythonosc.osc_message import OscMessage  # noqa: E402
from pythonosc.parsing import ntp  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc, osc_pattern  # noqa: E402

NOW = 1_700_000_000.25
osc_packet.time = types.SimpleNamespace(time=lambda: NOW)

NTP_EPOCH = datetime.datetime(1900, 1, 1)


def f32(x: float) -> float:
    return struct.unpack(">f", struct.pack(">f", x))[0]


# A value spec is {"t": tag, "v": value}; to_py gives the Python value the
# program's callback receives.
def to_py(spec: dict) -> object:
    tag = spec["t"]
    if tag == "T":
        return True
    if tag == "F":
        return False
    if tag == "N":
        return None
    value = spec["v"]
    if tag in "ihr":
        return int(value)
    if tag == "f":
        return f32(value)
    if tag == "d":
        return float(value)
    if tag == "s":
        return value
    if tag == "b":
        return bytes.fromhex(value)
    if tag == "m":
        return tuple(value)
    if tag == "t":
        sec, frac = value
        return (NTP_EPOCH + datetime.timedelta(seconds=sec), frac)
    if tag == "[":
        return [to_py(v) for v in value]
    raise ValueError(tag)


def type_of(spec: dict) -> object:
    if spec["t"] == "[":
        return [type_of(v) for v in spec["v"]]
    return spec["t"]


def add(builder: object, spec: dict) -> None:
    tag = spec["t"]
    if tag == "[":
        builder.add_arg(to_py(spec), type_of(spec))
    elif tag in "TFN":
        builder.add_arg(to_py(spec), tag)
    elif tag == "m":
        builder.add_arg(tuple(spec["v"]), "m")
    else:
        builder.add_arg(to_py(spec), tag)


def build(address: str, args: list[dict]) -> bytes:
    builder = osc_message_builder.OscMessageBuilder(address=address)
    for spec in args:
        add(builder, spec)
    return builder.build().dgram


def i(v: object) -> object:
    return {"t": "i", "v": v}  # noqa: E704


def h(v: object) -> object:
    return {"t": "h", "v": v}  # noqa: E704


def f(v: object) -> object:
    return {"t": "f", "v": f32(v)}  # noqa: E704


def d(v: object) -> object:
    return {"t": "d", "v": v}  # noqa: E704


def s(v: object) -> object:
    return {"t": "s", "v": v}  # noqa: E704


def b(hexa: object) -> object:
    return {"t": "b", "v": hexa}  # noqa: E704


def r(v: object) -> object:
    return {"t": "r", "v": v}  # noqa: E704


def m(*v: object) -> object:
    return {"t": "m", "v": list(v)}  # noqa: E704


def arr(*v: object) -> object:
    return {"t": "[", "v": list(v)}  # noqa: E704


T, F_, N = {"t": "T"}, {"t": "F"}, {"t": "N"}


def same(got: object, want: object) -> bool:
    if isinstance(got, list):
        return len(got) == len(want) and all(same(a, c) for a, c in zip(got, want))
    return got == want and type(got) is type(want)


def decode(dgram: bytes) -> object:
    return list(OscMessage(dgram))


# -- messages that the program can send, and read back ------------------------

MESSAGES = [
    ("no args", "/a", []),
    ("one int", "/1/fader", [i(3)]),
    ("negative int", "/n", [i(-2147483648)]),
    ("float", "/axis", [f(0.5)]),
    ("float third", "/axis", [f(1 / 3)]),
    ("double", "/dbl", [d(0.1)]),
    ("int64", "/big", [h(1 << 40)]),
    ("int64 negative", "/big", [h(-(1 << 62))]),
    ("string", "/s", [s("hello")]),
    ("string pad exact", "/s", [s("abc")]),
    ("string multiple of 4", "/s", [s("abcd")]),
    ("string empty", "/s", [s("")]),
    ("string utf8", "/s", [s("café €")]),
    ("blob", "/b", [b("010203")]),
    ("blob aligned", "/b", [b("01020304")]),
    ("rgba", "/c", [r(0xFF8000FF)]),
    ("midi", "/mi", [m(1, 144, 60, 127)]),
    ("true false nil", "/flags", [T, F_, N]),
    ("mixed", "/mix", [f(0.25), i(7), s("x"), T, N, b("ff")]),
    ("array", "/arr", [arr(i(1), f(2.5)), s("end")]),
    ("nested array", "/arr2", [arr(i(1), arr(s("a"), T))]),
    ("empty array", "/arr3", [arr()]),
    ("mixed case address", "/Mixed/Case/ADDRESS", [i(1)]),
    ("long address", "/a/very/long/address/with/many/parts/1/2/3", [f(1.0)]),
]

# -- datagrams written by hand (what other programs send) ---------------------


def pad(raw: bytes) -> bytes:
    return raw + b"\x00" * (4 - len(raw) % 4)


ADDR = pad(b"/x")
HAND_OK = [
    ("address only, no type tag", ADDR, "/x", []),
    ("empty type tag", ADDR + pad(b","), "/x", []),
    (
        "trailing bytes ignored",
        ADDR + pad(b",i") + struct.pack(">i", 5) + b"zz",
        "/x",
        [i(5)],
    ),
    (
        "unknown tag skipped",
        ADDR + pad(b",ixi") + struct.pack(">ii", 1, 2),
        "/x",
        [i(1), i(2)],
    ),
    (
        "float cut short is zero padded",
        ADDR + pad(b",f") + b"\x3f",
        "/x",
        [f(struct.unpack(">f", b"\x3f\x00\x00\x00")[0])],
    ),
    (
        "timetag value",
        ADDR + pad(b",t") + struct.pack(">Q", (5 << 32) | 99),
        "/x",
        [{"t": "t", "v": [5, 99]}],
    ),
    (
        "T F N take no bytes",
        ADDR + pad(b",TFNi") + struct.pack(">i", 9),
        "/x",
        [T, F_, N, i(9)],
    ),
    ("blob zero length", ADDR + pad(b",b") + struct.pack(">i", 0), "/x", [b("")]),
    (
        "address with no leading slash still parses",
        pad(b"x") + pad(b",i") + struct.pack(">i", 4),
        "x",
        [i(4)],
    ),
]
HAND_BAD = [
    ("type tag without comma", ADDR + pad(b"i") + struct.pack(">i", 1)),
    ("string never ends", b"/abc"),
    ("string padding cut", b"/abc\x00"[:5] + b""),
    ("int cut short", ADDR + pad(b",i") + b"\x00\x00"),
    ("int64 cut short", ADDR + pad(b",h") + b"\x00" * 7),
    ("double cut short", ADDR + pad(b",d") + b"\x00" * 7),
    ("rgba cut short", ADDR + pad(b",r") + b"\x00" * 3),
    ("midi cut short", ADDR + pad(b",m") + b"\x00" * 3),
    ("timetag cut short", ADDR + pad(b",t") + b"\x00" * 7),
    ("blob longer than packet", ADDR + pad(b",b") + struct.pack(">i", 50) + b"ab"),
    ("closing bracket without opening", ADDR + pad(b",]")),
    ("bracket never closed", ADDR + pad(b",[i") + struct.pack(">i", 1)),
    ("type tag string never ends", ADDR + b",i"),
    ("invalid utf-8 in address", b"/\xff\xfe\x00"),
]

# -- bundles and packets -------------------------------------------------------


def bundle_dgram(timestamp: object, contents: list[bytes]) -> bytes:
    out = b"#bundle\x00"
    out += (
        b"\x00\x00\x00\x00\x00\x00\x00\x01"
        if timestamp is None
        else (struct.pack(">Q", int((timestamp + ntp._NTP_DELTA) * 2.0**32)))
    )
    for c in contents:
        out += struct.pack(">i", len(c)) + c
    return out


def packet(dgram: bytes) -> object:
    return [
        {"time": t.time, "address": t.message.address, "args": list(t.message)}
        for t in osc_packet.OscPacket(dgram).messages
    ]


M1 = build("/one", [i(1)])
M2 = build("/two", [f(0.5), s("x")])
M3 = build("/three", [])
FUTURE = NOW + 100.5
PAST = NOW - 50.25
INNER_FUTURE = bundle_dgram(NOW + 10.0, [M3])
BUNDLES = [
    ("single message", M1),
    ("immediately", bundle_dgram(None, [M1, M2])),
    ("future time kept", bundle_dgram(FUTURE, [M1])),
    ("past time becomes now", bundle_dgram(PAST, [M1, M2])),
    (
        "messages sorted by time (nested)",
        bundle_dgram(FUTURE, [M1, bundle_dgram(None, [M2]), INNER_FUTURE]),
    ),
    ("empty bundle", bundle_dgram(None, [])),
    (
        "zero timetag is not immediately",
        b"#bundle\x00" + b"\x00" * 8 + struct.pack(">i", len(M1)) + M1,
    ),
    ("unknown element skipped", bundle_dgram(None, [b"zzzz", M1])),
]
PACKET_BAD = [
    ("element cut short at the end", bundle_dgram(None, [M1])[:-3]),
    ("empty", b""),
    ("not osc", b"hello"),
    ("bundle without time", b"#bundle\x00"),
    ("bundle time cut short", b"#bundle\x00\x00\x00\x00"),
    (
        "bundle element size cut short",
        b"#bundle\x00" + b"\x00" * 7 + b"\x01" + b"\x00\x00",
    ),
    ("bundle element bad message", bundle_dgram(None, [ADDR + pad(b"i")])),
]

ENCODE_BUNDLES = [
    ("immediately", None, [M1, M2]),
    ("future", FUTURE, [M1]),
    ("empty", None, []),
    ("nested", NOW + 3.5, [M1, bundle_dgram(None, [M2])]),
]

# -- patterns --------------------------------------------------------------------

PATTERN_CASES = [
    ("/a/b", "/a/b"),
    ("/a/b", "/A/B"),
    ("/A/B", "/a/b"),
    ("/a/b", "/a/c"),
    ("/a/*", "/a/xyz"),
    ("/a/*", "/a/"),
    ("/a/*", "/a/x/y"),
    ("/*", "/a/b"),
    ("/a*b", "/ab"),
    ("/a*b", "/axxb"),
    ("/a*b", "/axxbc"),
    ("/*/x", "/q/x"),
    ("/a?c", "/abc"),
    ("/a?c", "/ac"),
    ("/a?c", "/a/c"),
    ("/a?c", "/abbc"),
    ("/a[bc]d", "/abd"),
    ("/a[bc]d", "/acd"),
    ("/a[bc]d", "/aed"),
    ("/a[b-d]", "/ac"),
    ("/a[b-d]", "/ae"),
    ("/a[!b-d]", "/ae"),
    ("/a[!b-d]", "/ac"),
    ("/a[!b]", "/a/"),
    ("/a[-b]", "/a-"),
    ("/a[b-]", "/a-"),
    ("/a[b-]", "/ab"),
    ("/a[!-]", "/ab"),
    ("/a[!-]", "/a-"),
    ("/a[]x]", "/ax"),
    ("/a[^b]", "/a^"),
    ("/a[^b]", "/ac"),
    ("/a{x,y}", "/ax"),
    ("/a{x,y}", "/ay"),
    ("/a{x,y}", "/az"),
    ("/a{x,yy}z", "/ayyz"),
    ("/a{x,}z", "/az"),
    ("/a{x,}z", "/axz"),
    ("/{a,b}/{c,d}", "/b/c"),
    ("/{ab,a}b", "/ab"),
    ("/{ab,a}b", "/abb"),
    ("/a.b", "/a.b"),
    ("/a.b", "/axb"),
    ("/a+b", "/a+b"),
    ("/(a)", "/(a)"),
    ("/a\\b", "/a\\b"),
    ("/Ä*", "/äx"),
    ("/*", "/Ä"),
    ("/a?", "/aé"),
    ("/a*/b*", "/ax/by"),
    ("/**", "/abc"),
    ("/a*?b", "/axb"),
    ("/a*?b", "/ab"),
    ("/*[0-9]", "/fader7"),
    ("/*[0-9]", "/fadera"),
    ("/1/fader[1-4]", "/1/fader3"),
    ("/1/fader[1-4]", "/1/fader5"),
    ("/a/b", "/a/b/"),
    ("/a/b/", "/a/b"),
    ("a", "a"),
    ("/a b", "/a b"),
    # bad patterns
    ("/a[b", "/ab"),
    ("/a{b", "/ab"),
    ("/a]b", "/ab"),
    ("/a}b", "/ab"),
    ("/a[]", "/a"),
    ("/a[!]", "/a"),
    ("/a[/]", "/a"),
    ("/a[d-b]", "/ab"),
    ("/a{}", "/a"),
    ("/a{b{c}}", "/a"),
    ("/a{b/c}", "/a"),
    ("/a[b-a]", "/a"),
    ("/[", "/a"),
    ("/{", "/a"),
    ("/*[", "/a"),
    ("/}", "/a"),
    ("/]", "/a"),
    ("/a{b,{c}", "/a"),
]

CHECK_TEXTS = [
    "",
    "   ",
    "a",
    "/",
    "/a",
    "/a b",
    "/a#b",
    "/a*",
    "/a?",
    "/a[b",
    "/a[b]",
    "/a{b,c}",
    "/a{b",
    "/a]",
    "/a}",
    "/a[]",
    "/a[d-b]",
    "/a/b/c",
    "/A*",
    " /a",
    "/a ",
    "//",
    "/a{}",
    "/a{b/c}",
    "/a[b/c]",
    "/é?",
    "\t/a",
    "/a\tb",
]

# -- value helpers ---------------------------------------------------------------

VALUE_CASES = [
    [],
    [i(0)],
    [i(1)],
    [i(2)],
    [i(-1)],
    [f(0.0)],
    [f(1.0)],
    [f(0.5)],
    [f(-0.5)],
    [f(1.5)],
    [f(-1.0)],
    [d(0.0)],
    [d(0.25)],
    [d(1e-9)],
    [h(0)],
    [h(1 << 40)],
    [r(0)],
    [r(5)],
    [T],
    [F_],
    [N],
    [s("")],
    [s("0")],
    [s("1")],
    [s("0.5")],
    [s(" 2.5 ")],
    [s("abc")],
    [s("nan")],
    [s("inf")],
    [s("-inf")],
    [s("1e3")],
    [s(".5")],
    [s("1.")],
    [s("+3")],
    [s("0x1")],
    [b("")],
    [b("00")],
    [b("312e35")],
    [b("3000")],
    [m(0, 0, 0, 0)],
    [m(1, 144, 60, 127)],
    [{"t": "t", "v": [5, 99]}],
    [arr()],
    [arr(i(1))],
    [f(0.5), i(7)],
    [N, i(1)],
    [s("abc"), f(0.5)],
]


def value_case(args: list[dict]) -> dict:
    py = tuple(to_py(a) for a in args)
    pressed = osc.is_pressed(py)
    guess = osc.guess_input_type(py).name
    number = osc._number(py[0]) if py else None
    if number is not None and not math.isfinite(number):
        number = None
    return {
        "args": args,
        "is_pressed": pressed,
        "guess": "button" if guess == "JoystickButton" else "axis",
        "number_first": number,
    }


def pattern_case(pattern: str, address: str) -> dict:
    case: dict = {"pattern": pattern, "address": address}
    try:
        case["matches"] = osc_pattern.matches(pattern, address)
    except Exception:  # GremlinError; its reason is what _parse gives
        case["error"] = osc_pattern._parse(pattern.lower())[1]
        assert case["error"]
    return case


def main() -> None:
    out: dict = {
        "about": "made by test/golden_files/make_osc_vectors.py from python-osc, "
        "gremlin.osc_pattern and gremlin.osc",
        "now": NOW,
    }

    messages = []
    for name, address, args in MESSAGES:
        dgram = build(address, args)
        got = decode(dgram)
        want = [to_py(a) for a in args]
        assert same(got, want), (name, got, want)
        assert OscMessage(dgram).address == address
        messages.append(
            {"name": name, "address": address, "args": args, "hex": dgram.hex()}
        )
    out["messages"] = messages

    decode_only = []
    for name, dgram, address, args in HAND_OK:
        msg = OscMessage(dgram)
        want = [to_py(a) for a in args]
        assert msg.address == address and same(list(msg), want), (name, list(msg))
        decode_only.append(
            {"name": name, "address": address, "args": args, "hex": dgram.hex()}
        )
    out["decode_only"] = decode_only

    bad = []
    for name, dgram in HAND_BAD:
        try:
            OscMessage(dgram)
        except Exception:
            bad.append({"name": name, "hex": dgram.hex()})
        else:
            raise AssertionError(f"python accepted bad message {name}")
    out["decode_errors"] = bad

    bundles = []
    for name, dgram in BUNDLES:
        msgs = packet(dgram)
        enc = [
            {"time": x["time"], "address": x["address"], "args": x["args"]}
            for x in msgs
        ]
        bundles.append({"name": name, "hex": dgram.hex(), "now": NOW, "raw": enc})
    # Convert decoded Python args to value specs through the known inputs.
    out["packets"] = packets_out(bundles)

    errors = []
    for name, dgram in PACKET_BAD:
        try:
            osc_packet.OscPacket(dgram)
        except osc_packet.ParseError:
            errors.append({"name": name, "hex": dgram.hex()})
        else:
            raise AssertionError(f"python accepted bad packet {name}")
    out["packet_errors"] = errors

    enc_bundles = []
    for name, ts, contents in ENCODE_BUNDLES:
        builder = osc_bundle_builder.OscBundleBuilder(0 if ts is None else ts)
        want = bundle_dgram(ts, contents)
        # The builder takes parsed objects; compare with the real builder.
        for c in contents:
            from pythonosc import osc_bundle

            if osc_bundle.OscBundle.dgram_is_bundle(c):
                builder.add_content(osc_bundle.OscBundle(c))
            else:
                builder.add_content(OscMessage(c))
        got = builder.build().dgram
        assert got == want, name
        enc_bundles.append(
            {
                "name": name,
                "timestamp": ts,
                "elements": [c.hex() for c in contents],
                "hex": got.hex(),
            }
        )
    out["bundle_encode"] = enc_bundles

    out["patterns"] = [pattern_case(p, a) for p, a in PATTERN_CASES]
    checks = []
    for text in CHECK_TEXTS:
        for allow in (True, False):
            checks.append(
                {
                    "text": text,
                    "allow_pattern": allow,
                    "result": osc_pattern.check(text, allow_pattern=allow),
                }
            )
    out["checks"] = checks
    out["is_pattern"] = [
        {"text": t, "result": osc_pattern.is_pattern(t)} for t in CHECK_TEXTS
    ]
    out["values"] = [value_case(a) for a in VALUE_CASES]

    path = ROOT / "test" / "golden_files" / "osc_vectors.json"
    path.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", "utf-8")
    print(f"wrote {path}")


def packets_out(bundles: list[dict]) -> list[dict]:
    """Packet cases with message args as value specs: every message here is
    one of M1..M3, whose specs are known."""
    spec_of = {
        "/one": [i(1)],
        "/two": [f(0.5), s("x")],
        "/three": [],
    }
    result = []
    for case in bundles:
        msgs = []
        for x in case.pop("raw"):
            specs = spec_of[x["address"]]
            assert same(x["args"], [to_py(a) for a in specs])
            msgs.append({"time": x["time"], "address": x["address"], "args": specs})
        case["messages"] = msgs
        result.append(case)
    return result


if __name__ == "__main__":
    main()
