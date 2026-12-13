# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/control_answers.json: requests and the answers
(and API log lines) of today's control_api.dispatch / handle_request /
handle_bytes, for a few test calls with the same Arg declarations the Rust
call layer (native/crates/core/src/control.rs) registers.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_control_answers.py

Run it with a temporary USERPROFILE; it never opens the pipe.
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="control_answers_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import control_api, util  # noqa: E402
from gremlin.control_api import Arg, CallError  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "control_answers.json"
PROGRAM_VERSION = "golden-1.2.3"


def _echo(args: dict) -> dict:
    return {"args": args}


def _fail(args: dict) -> dict:
    raise CallError("it broke", args.get("code", "failed"))


def _declare() -> list[dict]:
    """Registers the test calls (and the two own ones) in the real registry."""
    control_api._calls.clear()
    control_api.register(
        "hello", control_api._hello, summary="The API and program versions."
    )
    control_api.register(
        "help", control_api._help, summary="Every call with its arguments."
    )
    control_api.register(
        "t.echo",
        _echo,
        summary="Echoes its checked arguments.",
        args={
            "s": Arg("str", required=True, help="Some text."),
            "e": Arg("str", help="Text that may be empty.", allow_empty=True),
            "n": Arg("int", help="A count.", min=1, max=10),
            "f": Arg("float", help="A ratio.", min=0.5, max=2.5),
            "lo": Arg("int", help="At least.", min=3),
            "hi": Arg("float", help="At most.", max=7.5),
            "b": Arg("bool", help="A flag."),
            "o": Arg("object", help="An object."),
            "l": Arg("list", help="A list."),
            "a": Arg("any", help="Anything."),
            "c": Arg("str", help="A choice.", choices=("x", "y")),
        },
    )
    control_api.register(
        "t.noargs", lambda _a: [1, 2, "three"], summary="Takes nothing."
    )
    control_api.register(
        "t.fail",
        _fail,
        summary="Always fails with {code}.",
        args={"code": Arg("str", help="The error code.")},
    )
    control_api.register("t.text", lambda _a: "plain", summary="Plain text.")
    control_api.register(
        "t.req",
        _echo,
        summary="Two required arguments.",
        args={"a": Arg("int", required=True), "b": Arg("str", required=True)},
    )
    return control_api.calls()


# (switch, request) for handle_request
REQUESTS: list[tuple[bool, object]] = [
    (True, {"call": "hello"}),
    (True, {"call": "hello", "args": None}),
    (True, {"call": "help"}),
    (True, {"call": "t.noargs"}),
    (True, {"call": "t.noargs", "args": {}}),
    (True, {"call": "t.noargs", "args": {"x": 1}}),
    (True, {"call": "t.text"}),
    (True, {"call": "nope"}),
    (True, {"call": "nope", "args": {"a": 1}}),
    (False, {"call": "hello"}),
    (False, {"call": "nope"}),
    (False, {"call": "t.echo", "args": {"s": "a"}}),
    (True, {"call": "t.echo", "args": []}),
    (True, {"call": "t.echo", "args": "text"}),
    (True, ["call"]),
    (True, "call"),
    (True, None),
    (True, {"call": 5}),
    (True, {"args": {}}),
    (True, {"call": "t.echo"}),
    (True, {"call": "t.echo", "args": {"s": None}}),
    (True, {"call": "t.echo", "args": {"s": ""}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "e": ""}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "zz": 1}}),
    (True, {"call": "t.echo", "args": {"s": 5}}),
    (True, {"call": "t.echo", "args": {"s": True}}),
    (True, {"call": "t.echo", "args": {"s": "ok"}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 5}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 5.0}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 5.5}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": "5"}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": True}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 0}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 11}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 1}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "n": 10}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "f": 1}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "f": 1.25}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "f": 0.25}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "f": 2.75}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "f": [1]}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "lo": 2}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "lo": 3}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "hi": 7.6}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "hi": 7.5}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "b": True}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "b": 1}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "b": "true"}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "o": {"k": [1, 2.5, None]}}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "o": []}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "l": [1, "two"]}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "l": {}}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "a": {"deep": [True, None]}}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "a": 0}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "c": "x"}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "c": "z"}}),
    (True, {"call": "t.echo", "args": {"s": "ok", "c": 1}}),
    (True, {"call": "t.echo", "args": {"s": "café ☃", "a": "ü"}}),
    (True, {"call": "t.req", "args": {"a": 1}}),
    (True, {"call": "t.req", "args": {"b": "x"}}),
    (True, {"call": "t.req", "args": {"a": 1, "b": "x"}}),
    (True, {"call": "t.fail"}),
    (True, {"call": "t.fail", "args": {"code": "not_found"}}),
    (True, {"call": "t.fail", "args": {"code": "refused"}}),
    (True, {"call": "t.fail", "args": {"code": "not_ready"}}),
    (True, {"call": "t.fail", "args": {"code": "busy"}}),
    (True, {"call": "t.fail", "args": {"code": "timeout"}}),
    (True, {"call": "t.fail", "args": {"code": "bogus"}}),
]

# (switch, raw text) for handle_bytes; None text with "size" means oversize
BYTES: list[tuple[bool, str]] = [
    (True, '{"call": "t.text"}'),
    (True, '{"call":"t.echo","args":{"s":"a","n":3}}'),
    (True, "not json"),
    (True, ""),
    (True, "[1, 2]"),
    (True, '{"call": "t.text", "args": NaN}'),
    (True, '{"call": "t.text", "args": {"x": Infinity}}'),
    (True, '{"call": "t.text", "args": {"x": -Infinity}}'),
    (False, '{"call": "t.text"}'),
]


class _Catch(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.DEBUG)
        self.lines: list[str] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.lines.append(record.getMessage())


def _json_plain(value: object) -> object:
    return json.loads(json.dumps(value))


def main() -> None:
    declared = _declare()
    catch = _Catch()
    log = logging.getLogger("system")
    log.addHandler(catch)
    log.setLevel(logging.DEBUG)
    log.propagate = False
    switch = {"on": True}
    control_api.allowed = lambda: switch["on"]

    cases = []
    for on, request in REQUESTS:
        switch["on"] = on
        catch.lines.clear()
        answer = control_api.handle_request(request)
        cases.append(
            {
                "kind": "request",
                "switch": on,
                "request": request,
                "answer": _json_plain(answer),
                "log": list(catch.lines),
            }
        )
    for on, text in BYTES:
        switch["on"] = on
        catch.lines.clear()
        answer = json.loads(control_api.handle_bytes(text.encode("utf-8")))
        cases.append(
            {
                "kind": "bytes",
                "switch": on,
                "text": text,
                "answer": answer,
                "log": list(catch.lines),
            }
        )
    for on, size in (
        (True, control_api.MAX_REQUEST_BYTES),
        (True, control_api.MAX_REQUEST_BYTES + 1),
    ):
        switch["on"] = on
        catch.lines.clear()
        data = b" " * (size - 20) + b'{"call": "t.text"}  '
        data = data[:size]
        answer = json.loads(control_api.handle_bytes(data))
        cases.append(
            {
                "kind": "bytes_size",
                "switch": on,
                "size": size,
                "answer": answer,
                "log": list(catch.lines),
            }
        )
    bad = b"\xff\xfe{"
    switch["on"] = True
    catch.lines.clear()
    cases.append(
        {
            "kind": "bytes_hex",
            "switch": True,
            "hex": bad.hex(),
            "answer": json.loads(control_api.handle_bytes(bad)),
            "log": list(catch.lines),
        }
    )

    doc = {
        "protocol_version": control_api.PROTOCOL_VERSION,
        "program_version": PROGRAM_VERSION,
        "max_request_bytes": control_api.MAX_REQUEST_BYTES,
        "off_text": control_api.OFF_TEXT,
        "calls": declared,
        "cases": cases,
    }
    OUT.write_text(
        json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    sys.stdout.write(f"wrote {OUT} ({len(cases)} cases)\n")


if __name__ == "__main__":
    # hello reports the program version; the golden fixes it.
    util.get_code_version = lambda: PROGRAM_VERSION  # type: ignore[assignment]
    main()
