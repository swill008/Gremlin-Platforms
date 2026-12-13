# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/ssm_scan.json: what today's Python gives for the
Screen Saver Mode checks that need no hardware (Rust port, RUST-SSM-REST):
`gremlin/power_requests.py` (parsing powercfg output, merge, split, name checks,
the elevated command line, list_requests / set_ignored with a scripted runner,
their trace lines and log lines) and the decisions of `gremlin/hid_report_scan.py`
(scan with a scripted device set and a scripted clock).

Read by native/crates/os_win/src/power_requests/tests.rs and
native/crates/os_win/src/hid_report_scan/tests.rs.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_ssm_scan_expected.py

Run it with a temporary USERPROFILE; it never elevates, runs powercfg or opens a
device (the real runner and the real HID calls refuse under pytest, and this
script passes fakes).
"""

from __future__ import annotations

import json
import logging
import ntpath
import os
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="ssm_scan_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock, hid_report_scan, power_requests, trace  # noqa: E402
from gremlin.power_requests import ProgramRequest  # noqa: E402

USB_AUDIO = r"USB Audio 2.0 (USB\VID_0DB0&PID_CD0E&MI_00\9&9c4d365&0&0000)"

REQUESTS_SAMPLE = r"""
DISPLAY:
[PROCESS] \Device\HarddiskVolume3\Program Files\RustDesk\RustDesk.exe
Video Wake Lock

SYSTEM:
[DRIVER] USB Audio 2.0 (USB\VID_0DB0&PID_CD0E&MI_00\9&9c4d365&0&0000)
An audio stream is currently in use.
[PROCESS] \Device\HarddiskVolume3\Program Files\RustDesk\RustDesk.exe
Video Wake Lock

AWAYMODE:
None.

EXECUTION:
[PROCESS] \Device\HarddiskVolume3\Users\me\AppData\Local\AnthropicClaude\claude.exe
Electron

PERFBOOST:
[PROCESS] \Device\HarddiskVolume3\Windows\perfonly.exe
Boost

ACTIVELOCKSCREEN:
None.

"""

NONE_SAMPLE = """\
DISPLAY:
None.

SYSTEM:
None.

AWAYMODE:
None.

EXECUTION:
None.

PERFBOOST:
None.

ACTIVELOCKSCREEN:
None.
"""

OVERRIDES_SAMPLE = """\
[SERVICE]

[PROCESS]
RustDesk.exe DISPLAY SYSTEM AWAYMODE

[DRIVER]
FxSound Audio Enhancer SYSTEM

"""

EMPTY_OVERRIDES = "[SERVICE]\n\n[PROCESS]\n\n[DRIVER]\n"

# Odd inputs: CRLF, other line breaks, other white space, repeated and merged
# details, two callers with one name in different case, UNC and drive paths.
ODD_REQUESTS = (
    "DISPLAY:\r\n"
    "[PROCESS] C:\\Games\\Game.exe\r\n"
    "Playing\r\n"
    "Playing\r\n"
    "Other thing\r\n"
    "None.\r\n"
    "\r\n"
    "system:\r\n"
    "[process] c:\\lower\\x.exe\r\n"
    "[PROCESS]\u00a0C:\\GAMES\\game.EXE\r\n"
    "[SERVICE]   Some Service  \r\n"
    "[PROCESS]\n"
    "[PROCESS] \\\\host\\share\\dir\\net.exe\n"
    "[PROCESS] \\\\host\\share\n"
    "[PROCESS] D:rel.exe\n"
    "[PROCESS] /unix/style/p.exe\n"
    "\x0cEXECUTION:\x0b[DRIVER] drv\x1cdetail\x85more\u2028end\n"
    "PERFBOOST:\n[PROCESS] C:\\skip.exe\nDetail\n"
    "[PROCESS] after skip\n"
    "DISPLAY:\n\u00a0\u00a0[DRIVER] \u3000padded driver\u3000\n"
)
ODD_OVERRIDES = (
    '[process]\r\n"Quoted Name.exe" DISPLAY\r\nplain.exe SYSTEM EXECUTION PERFBOOST\r\n'
    "PLAIN.EXE DISPLAY\r\n"
    "[DRIVER]\r\nx\r\n[SERVICE]\r\n[ ]\r\n[\r\n]\r\nsvc one DISPLAY SYSTEM\r\n"
    "svc one SYSTEM\r\n\x1cweird\x1fname AWAYMODE\r\nDISPLAY\r\n"
    "[PROCESS]\n   spaced   name.exe   SYSTEM   \n"
)

VALID_NAMES = [
    "RustDesk.exe", "My Player.exe", "steam.EXE", "app-2_x.exe", ".exe", "a.exe",
    "a.exe ", " a.exe", "a/b.exe", "a\\b.exe", 'a"b.exe', "a%b.exe", "a&b.exe",
    "a.com", "a.exe.exe", "", "x" * 251 + ".exe", "x" * 252 + ".exe",
    "x" * 255, "caf\u00e9.exe", "\u0131.exe", "\u017f.exe", "\u212a.exe",
    "\u0130.exe", "a\u017f.EXE", "a.\u0435xe", "a.exe\n", "a\tb.exe",
    "weird[1]{2}'s,~@#$+.exe", "a;b.exe", "a|b.exe", "a^b.exe", "a(b).exe",
    "\u00a0a.exe", "a.exe\u00a0", "a.exe\x1c", "\x1ca.exe", "a.ex\u0435",
]
VALID_CALLERS = [
    USB_AUDIO, "FxSound Audio Enhancer", "", " x", "x ", 'a"b', "a%b", "a\nb",
    "a\x7fb", "a\x1fb", "a\x20b", "a\u2028b", "x" * 260, "x" * 261,
    "\u00a0x", "x\u3000", "back\\slash & amp", "a\x1cb",
]
PATHS = [
    r"\Device\HarddiskVolume3\Program Files\RustDesk\RustDesk.exe",
    r"C:\a\b.exe", r"C:b.exe", r"C:\b.exe", "C:", "C:\\", "b.exe", "", "\\", "/",
    r"\\host\share", r"\\host\share\x.exe", r"\\host\share\d\x.exe",
    r"\\host", r"\\?\UNC\host\share\y.exe", r"\\?\unc\host\share",
    r"//host/share/z.exe",
    r"\\?\C:\w\p.exe", "a/b\\c/d.exe", "dir\\", "dir/", "\\\\", "\\\\\\a",
    "x:\u00e9\\\u00f1.exe",
]
COMMAND_LINES = [
    (
        ["powercfg /requests", "powercfg /requestsoverride"],
        ["C:\\t\\a.txt", "C:\\t\\b.txt"],
    ),
    (['powercfg /requestsoverride PROCESS "a.exe" DISPLAY SYSTEM AWAYMODE'], ["O.txt"]),
    ([], []),
]


def row(p: ProgramRequest) -> dict:
    return {
        "name": p.name,
        "path": p.path,
        "kinds": list(p.kinds),
        "ignored": p.ignored,
        "kind": p.kind,
        "detail": p.detail,
        "also_awake": p.also_awake,
        "override_types": list(p.override_types),
    }


class Collect:
    """The trace lines and the warnings logged for one call."""

    def __init__(self) -> None:
        self.lines: list[str] = []
        self.logs: list[str] = []

    def __enter__(self) -> "Collect":
        trace.screen_saver = self.lines.append  # type: ignore[attr-defined]
        outer = self

        class Handler(logging.Handler):
            def emit(self, record: logging.LogRecord) -> None:
                outer.logs.append(f"{record.levelname}: {record.getMessage()}")

        self.handler = Handler(level=logging.DEBUG)
        self.logger = logging.getLogger("system")
        self.old_level = self.logger.level
        self.logger.setLevel(logging.DEBUG)
        self.logger.addHandler(self.handler)
        return self

    def __exit__(self, *exc: object) -> None:
        self.logger.removeHandler(self.handler)
        self.logger.setLevel(self.old_level)


def make_runner(spec: dict) -> Callable[[list[str]], Any]:
    def runner(commands: list[str]) -> list[str]:
        assert commands == spec["commands"], (commands, spec["commands"])
        error = spec.get("error")
        if error == "refused":
            raise power_requests.Refused()
        if error == "timeout":
            raise TimeoutError()
        if error == "os":
            raise OSError(spec["error_text"])
        if "exit_code" in spec or "line" in spec:
            return power_requests.Outputs(
                spec["texts"], spec.get("line", ""), spec.get("exit_code")
            )
        return list(spec["texts"])

    return runner


def run_case(call: Callable[[Any], Any], spec: dict) -> dict:
    with Collect() as seen:
        result = call(make_runner(spec))
    return {"spec": spec, "trace": seen.lines, "log": seen.logs, "result": result}


LIST_COMMANDS = ["powercfg /requests", "powercfg /requestsoverride"]


def list_cases() -> list[dict]:
    specs = [
        {
            "texts": [REQUESTS_SAMPLE, OVERRIDES_SAMPLE],
            "line": '/d /c "..."',
            "exit_code": 0,
        },
        {"texts": [NONE_SAMPLE, EMPTY_OVERRIDES]},
        {"texts": [ODD_REQUESTS, ODD_OVERRIDES], "exit_code": 5},
        {"texts": ["x" * 10000, ""], "exit_code": 0},
        {"texts": ["only one"]},
        {"texts": []},
        {"error": "refused"},
        {"error": "timeout"},
        {"error": "os", "error_text": "[Errno 5] ShellExecuteExW failed"},
        {"texts": ["\u00e9" * 5000 + "\n", ""], "exit_code": 4294967295},
    ]
    out = []
    for spec in specs:
        spec = {"commands": LIST_COMMANDS, **spec}

        def call(runner: Callable[[list[str]], Any], spec: dict = spec) -> dict:
            res = power_requests.list_requests(runner)
            data = {
                "ok": res.ok,
                "error": res.error,
                "programs": [row(p) for p in res.programs],
            }
            if res.ok:
                display, system = power_requests.split(res.programs)
                data["display"] = [row(p) for p in display]
                data["system"] = [row(p) for p in system]
            return data

        out.append(run_case(call, spec))
    return out


def set_cases() -> list[dict]:
    cases: list[tuple[str, bool, str, dict]] = []

    def on_cmd(kind: str, name: str, ignored: bool) -> str:
        cmd = f'powercfg /requestsoverride {kind} "{name}"'
        return cmd + (" DISPLAY SYSTEM AWAYMODE" if ignored else "")

    def add(name: str, ignored: bool, kind: str, **spec: object) -> None:
        commands = [on_cmd(kind, name, ignored), "powercfg /requestsoverride"]
        spec = {"commands": commands, **spec}
        cases.append((name, ignored, kind, spec))

    add("RustDesk.exe", True, "PROCESS", texts=["", OVERRIDES_SAMPLE], exit_code=0)
    add("rustdesk.EXE", True, "PROCESS", texts=["", OVERRIDES_SAMPLE])
    add("RustDesk.exe", False, "PROCESS", texts=["", EMPTY_OVERRIDES], exit_code=0)
    add("RustDesk.exe", False, "PROCESS", texts=["", OVERRIDES_SAMPLE])
    add("Other.exe", True, "PROCESS", texts=["", OVERRIDES_SAMPLE])
    add(USB_AUDIO, True, "DRIVER", texts=["", f"[DRIVER]\n{USB_AUDIO} SYSTEM\n"])
    add(USB_AUDIO, False, "DRIVER", texts=["", f"[DRIVER]\n{USB_AUDIO} SYSTEM\n"])
    add("FxSound Audio Enhancer", True, "SERVICE", texts=["", OVERRIDES_SAMPLE])
    add(
        "FxSound Audio Enhancer", True, "DRIVER",
        texts=["", OVERRIDES_SAMPLE], exit_code=1,
    )
    add("x.exe", True, "PROCESS", error="timeout")
    add("x.exe", True, "PROCESS", error="refused")
    add("x.exe", False, "PROCESS", error="os", error_text="nope")
    add("x.exe", True, "PROCESS", texts=["only"])
    add("x.exe", True, "PROCESS", texts=[])
    # Refused before any run (the runner is never called: commands is None).
    refused = [
        ('bad"name', True, "DRIVER"),
        ("a%b", True, "SERVICE"),
        ("not a program", True, "PROCESS"),
        ("..\\evil.exe", True, "PROCESS"),
        ("x.exe", True, "KERNEL"),
        ("x.exe", False, "process"),
        ("", True, "DRIVER"),
    ]
    out = []
    for name, ignored, kind, spec in cases:
        def call(
            runner: Callable[[list[str]], Any],
            name: str = name,
            ignored: bool = ignored,
            kind: str = kind,
        ) -> dict:
            ok, error = power_requests.set_ignored(name, ignored, kind, runner)
            return {"ok": ok, "error": error}

        out.append(
            {"name": name, "ignored": ignored, "kind": kind, **run_case(call, spec)}
        )
    for name, ignored, kind in refused:
        spec = {"commands": None, "texts": []}

        def call(
            runner: Callable[[list[str]], Any],
            name: str = name,
            ignored: bool = ignored,
            kind: str = kind,
        ) -> dict:
            ok, error = power_requests.set_ignored(
                name, ignored, kind, lambda c: 1 / 0
            )
            return {"ok": ok, "error": error}

        with Collect() as seen:
            result = call(None)
        out.append(
            {"name": name, "ignored": ignored, "kind": kind, "spec": None,
             "trace": seen.lines, "log": seen.logs, "result": result}
        )
    return out


# --------------------------------------------------------------- hid_report_scan


class FakeTime:
    def __init__(self) -> None:
        self.t = 100.0
        self.sleeps: list[float] = []

    def monotonic(self) -> float:
        return self.t

    def sleep(self, s: float) -> None:
        self.sleeps.append(s)
        self.t += s


class FakeDev:
    def __init__(
        self,
        path: str,
        rate: float,
        info: tuple[int, int, int] | None = (0x01, 0x04, 9),
        product: str = "",
        openable: bool = True,
        fail_after: int | None = None,
    ) -> None:
        self.path, self.rate, self.info = path, rate, info
        self.product, self.openable, self.fail_after = product, openable, fail_after
        self.delivered = 0


class FakeOp:
    def __init__(self, dev: FakeDev) -> None:
        self.dev = dev


class FakeHid:
    """The Python test's fake: rate * elapsed reports ready; wait() moves the
    clock on; `calls` records the order of every call."""

    def __init__(
        self, devices: list[FakeDev], time_: FakeTime, raise_in: str | None = None
    ) -> None:
        self.devices = {d.path: d for d in devices}
        self.time = time_
        self.start = time_.t
        self.raise_in = raise_in
        self.calls: list[str] = []
        self.waits: list[int] = []

    def interfaces(self) -> list[tuple[str, str, str]]:
        self.calls.append("interfaces")
        return [(p, f"HID\\{p}", f"desc {p}") for p in self.devices]

    def open(self, path: str) -> str | None:
        self.calls.append(f"open {path}")
        return path if self.devices[path].openable else None

    def info(self, handle: str) -> tuple[int, int, int] | None:
        self.calls.append(f"info {handle}")
        return self.devices[handle].info

    def product(self, handle: str) -> str:
        self.calls.append(f"product {handle}")
        return self.devices[handle].product

    def new_read(self, handle: str, length: int) -> FakeOp:
        self.calls.append(f"new_read {handle} {length}")
        return FakeOp(self.devices[handle])

    def _state(self, op: FakeOp) -> int:
        dev = op.dev
        if self.raise_in == "read":
            raise OSError("boom")
        if dev.fail_after is not None and dev.delivered >= dev.fail_after:
            return hid_report_scan.ERROR
        ready = int(dev.rate * (self.time.t - self.start))
        if dev.delivered < ready:
            dev.delivered += 1
            return hid_report_scan.DONE
        return hid_report_scan.PENDING

    def submit(self, op: FakeOp) -> int:
        self.calls.append(f"submit {op.dev.path}")
        return self._state(op)

    def check(self, op: FakeOp) -> int:
        self.calls.append(f"check {op.dev.path}")
        return self._state(op)

    def wait(self, ops: list[FakeOp], timeout_ms: int) -> None:
        self.calls.append(f"wait {len(ops)}")
        self.waits.append(timeout_ms)
        self.time.t += timeout_ms / 1000.0

    def cancel(self, op: FakeOp) -> None:
        self.calls.append(f"cancel {op.dev.path}")

    def free(self, op: FakeOp) -> None:
        self.calls.append(f"free {op.dev.path}")

    def close(self, handle: str) -> None:
        self.calls.append(f"close {handle}")


def scan_cases() -> list[dict]:
    cases = []

    def case(
        name: str,
        devices: list[dict],
        seconds: float = 4.0,
        raise_in: str | None = None,
        stop_at: float | None = None,
    ) -> None:
        t = FakeTime()
        clock.monotonic = t.monotonic  # type: ignore[assignment]
        clock.sleep = t.sleep  # type: ignore[assignment]
        built = [FakeDev(**d) for d in devices]
        api = FakeHid(built, t, raise_in)
        stop = (lambda: t.t >= stop_at) if stop_at is not None else None
        error = None
        rates: list = []
        with Collect() as seen:
            try:
                rates = hid_report_scan.scan(seconds, should_stop=stop, api=api)
            except Exception as exc:  # noqa: BLE001
                error = repr(exc)
        cases.append(
            {
                "name": name,
                "devices": devices,
                "seconds": seconds,
                "raise_in": raise_in,
                "stop_at": stop_at,
                "rates": [
                    [r.name, r.instance_id, r.usage_page, r.usage, r.reports_per_s]
                    for r in rates
                ],
                "error": error,
                "trace": seen.lines,
                "log": seen.logs,
                "calls": api.calls,
                "waits": api.waits,
                "sleeps": t.sleeps,
                "end": t.t - 100.0,
            }
        )

    case(
        "rates",
        [
            dict(path="mic", rate=18, info=(0x0C, 0x01, 4), product="Maono PD200X"),
            dict(path="quiet", rate=0),
            dict(path="slow", rate=1),
            dict(path="throttle", rate=12.5, product="VKBsim NXT"),
            dict(path="nameless", rate=5, product=""),
        ],
    )
    case(
        "skips",
        [
            dict(path="keyboard", rate=50, openable=False),
            dict(path="nocaps", rate=50, info=None),
            dict(path="noinput", rate=50, info=(0x01, 0x02, 0)),
            dict(path="pad", rate=10),
        ],
        seconds=2.0,
    )
    case(
        "unplugged",
        [dict(path="gone", rate=30, fail_after=3), dict(path="pad", rate=10)],
    )
    case(
        "raises", [dict(path="a", rate=10), dict(path="b", rate=10)], raise_in="read"
    )
    case("cancels", [dict(path="pad", rate=10)], seconds=1.0)
    case("stops", [dict(path="pad", rate=10)], stop_at=101.0)
    case("stops_at_once", [dict(path="pad", rate=10)], stop_at=0.0)
    case(
        "traces",
        [
            dict(path="keyboard", rate=50, openable=False),
            dict(path="mouse", rate=50, openable=False),
            dict(path="quiet", rate=0, product="Quiet Pad"),
            dict(path="throttle", rate=12.5, product="VKBsim NXT"),
        ],
    )
    case("no_devices", [], seconds=0.2)
    case("only_unreadable", [dict(path="k", rate=5, openable=False)], seconds=0.2)
    case("none_ready", [dict(path="idle", rate=0)], seconds=0.3)
    case("tiny_time", [dict(path="pad", rate=1000)], seconds=0.01)
    case("drain", [dict(path="fast", rate=5000)], seconds=0.5)
    case("zero_seconds", [dict(path="pad", rate=10)], seconds=0.0)
    return cases


def main() -> None:
    data = {
        "parse_requests": [
            {"text": t, "programs": [row(p) for p in power_requests.parse_requests(t)]}
            for t in (REQUESTS_SAMPLE, NONE_SAMPLE, ODD_REQUESTS, "", "\n\n")
        ],
        "parse_overrides": [
            {
                "text": t,
                "pairs": [list(x) for x in power_requests.parse_overrides(t)],
                "types": [
                    [k, n, v]
                    for (k, n), v in power_requests.parse_override_types(t).items()
                ],
            }
            for t in (OVERRIDES_SAMPLE, EMPTY_OVERRIDES, ODD_OVERRIDES, "", "[PROCESS]")
        ],
        "valid_name": [[s, power_requests.valid_name(s)] for s in VALID_NAMES],
        "valid_caller_name": [
            [s, power_requests.valid_caller_name(s)] for s in VALID_CALLERS
        ],
        "basename": [[p, ntpath.basename(p)] for p in PATHS],
        "command_line": [
            {"commands": c, "outputs": o, "line": power_requests.command_line(c, o)}
            for c, o in COMMAND_LINES
        ],
        "list_requests": list_cases(),
        "set_ignored": set_cases(),
        "scan": scan_cases(),
    }
    out = Path(__file__).with_name("ssm_scan.json")
    out.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    print(f"wrote {out} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
