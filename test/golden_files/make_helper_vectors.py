# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/helper_vectors.json: what Gremlin Device Helper
does today (Rust port), read by native/crates/helper tests.

Three parts, every expected value taken from the Python code while generating:
`protocol` (device id checks and `check_request`), `handle` (the helper's
answer to one request with a scripted pnputil), `jobs` (driver jobs run with a
scripted command runner: the commands it issues and the result it returns).

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_helper_vectors.py

Run it with a temporary USERPROFILE; it never runs a real command (the runner
is scripted) and never loads real vJoy.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TEMP = tempfile.mkdtemp(prefix="helper_vectors_")
os.environ["USERPROFILE"] = TEMP
os.environ["ProgramFiles"] = r"C:\PF"
os.environ["SystemRoot"] = r"C:\WIN"
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin_device_helper as helper  # noqa: E402
from gremlin import device_helper_protocol as protocol  # noqa: E402
from gremlin import driver_jobs, drivers  # noqa: E402

OUT = ROOT / "test" / "golden_files" / "helper_vectors.json"
LOG_DIR = r"C:\logs"


def protocol_cases() -> dict:
    ids = [
        "HID\\VID_1&PID_2\\7&1",
        "HID\\",
        "HID",
        "USB\\VID_1&PID_2\\5",
        "USB\\",
        'HID\\a"b',
        "HID\\a\x7fb",
        "HID\\a\x01b",
        "HID\\" + "a" * 256,
        "HID\\" + "a" * 257,
        "HID\\" + "é" * 256,
        "hid\\lower",
        "",
        'USB\\x"y',
    ]
    valid = [
        {
            "id": i,
            "device": protocol.valid_device_id(i),
            "enable": protocol.valid_enable_id(i),
        }
        for i in ids
    ]
    journal = {
        "HID\\a": {"name": "A", "state": "to be disabled"},
        "HID\\b": {"name": "B", "state": "disabled"},
        "HID\\c": "not a dict",
        "HID\\e": {"name": "E", "state": "to be enabled"},
        "USB\\u": {"name": "U", "state": "to be enabled"},
        "HID\\n": {"name": "N"},
    }
    requests = [
        {
            "op": "disable",
            "ids": [
                "HID\\a",
                "HID\\b",
                "HID\\c",
                "HID\\d",
                5,
                None,
                "HID\\a",
                True,
                ["x"],
                {"k": "v'"},
                2.5,
            ],
        },
        {"op": "enable", "ids": ["HID\\e", "USB\\u", "HID\\a", "USB\\zz", "HID\\n"]},
        {"op": "ping", "ids": ["HID\\a"]},
        {"op": "quit"},
        {"op": "format", "ids": ["HID\\a", "HID\\a"]},
        {"op": ["x"], "ids": []},
        {"ids": ["HID\\a"]},
        {"op": "disable"},
        {"op": "disable", "ids": "HID\\a"},
    ]
    checks = []
    for req in requests:
        allowed, refused = protocol.check_request(req, journal)
        checks.append(
            {
                "request": req,
                "journal": journal,
                "allowed": allowed,
                "refused": [[k, v] for k, v in refused.items()],
            }
        )
    return {"valid": valid, "check": checks}


def handle_cases() -> list[dict]:
    journal_path = Path(TEMP) / "devices.json"
    journals = {
        "plain": {
            "HID\\a": {"state": "to be disabled"},
            "HID\\b": {"state": "to be disabled"},
            "HID\\e": {"state": "to be enabled"},
        },
        "wrapped": {"devices": {"HID\\a": {"state": "to be disabled"}}},
        "entries": {"entries": {"HID\\a": {"state": "to be disabled"}}},
    }
    cases = [
        ("plain", {"op": "ping"}, {}),
        ("plain", {"op": "quit"}, {}),
        ("plain", {"op": "disable", "ids": ["HID\\a", "HID\\b", "HID\\zz"]}, {}),
        (
            "plain",
            {"op": "disable", "ids": ["HID\\a", "HID\\b"]},
            {"HID\\b": "error: pnputil exit 5: Access denied"},
        ),
        ("plain", {"op": "disable", "ids": ["HID\\a"]}, {"HID\\a": "weird"}),
        ("plain", {"op": "enable", "ids": ["HID\\e"]}, {}),
        ("plain", {"op": "enable", "ids": ["HID\\a"]}, {}),
        ("plain", {"op": "disable", "ids": []}, {}),
        ("plain", {"op": "nope", "ids": ["HID\\a"]}, {}),
        ("plain", {"op": 5, "ids": []}, {}),
        ("plain", {"op": "disable", "ids": "x"}, {}),
        ("plain", {"op": "disable", "ids": None}, {}),
        ("plain", None, {}),
        ("wrapped", {"op": "disable", "ids": ["HID\\a"]}, {}),
        ("entries", {"op": "disable", "ids": ["HID\\a"]}, {}),
        ("missing", {"op": "disable", "ids": ["HID\\a"]}, {}),
    ]
    out = []
    for name, req, answers in cases:
        if name == "missing":
            journal_path.unlink(missing_ok=True)
        else:
            journal_path.write_text(json.dumps(journals[name]), encoding="utf-8")
        calls: list[list[str]] = []

        def runner(op: str, device_id: str) -> str:
            calls.append([op, device_id])
            return answers.get(device_id, "done")

        response = helper.handle(req, journal_path, runner)
        out.append(
            {
                "journal": journals.get(name),
                "request": req,
                "answers": answers,
                "response": response,
                "calls": calls,
            }
        )
    return out


class Script:
    """A scripted command runner: answers in order, (0, "") when out."""

    def __init__(self, answers: list[list]) -> None:
        self.answers = [tuple(a) for a in answers]
        self.commands: list[list[str]] = []

    def __call__(self, command: list[str], timeout: float) -> tuple[int, str]:
        self.commands.append(list(command))
        return self.answers.pop(0) if self.answers else (0, "")


def device(
    i: int, axes: list[str] | None = None, buttons: int = 128, hats: int = 4
) -> dict:
    return {
        "id": i,
        "axes": list(drivers.VJOY_AXES) if axes is None else axes,
        "buttons": buttons,
        "hats": hats,
    }


def report(d: dict) -> str:
    tokens = " ".join(a if a in d["axes"] else "-" for a in drivers.VJOY_AXES)
    return (
        f"Device:\t\t\t{d['id']}\nState:\t\t\tFREE\nButtons:\t\t{d['buttons']}\n"
        f"Descrete POVs:\t\t0\nContinous POVs:\t\t{d['hats']}\nAxes:\t\t\t{tokens} \n"
        "FFB Effects:\t\t0\n"
    )


def status(ids: list[int], missing: list[int] = ()) -> str:
    lines = [f"Device {i}:\tStatus: FREE" for i in ids]
    lines += [f"Device {i}:\tStatus: MISSING" for i in missing]
    return "\n".join(lines) + "\n"


def make_registry(values: dict) -> drivers.MemoryRegistry:
    return drivers.MemoryRegistry(values, {})


def run_scenario(
    name: str, jobs: list[dict], answers: list[list], registry: dict, bad_files: dict
) -> dict:
    """Runs the jobs one after the other as the helper does; `bad_files` maps
    a path to the reason the check refuses it (any check)."""
    path = Path(TEMP) / "jobs.json"
    path.write_text(json.dumps({"version": 1, "jobs": jobs}), encoding="utf-8")
    parsed = drivers.read_jobs(path)
    script = Script(answers)
    vjoy_run = driver_jobs.VJoyRun(parsed)
    lost = Path(TEMP) / "Gremlin Platforms" / "vjoy_lost.json"
    lost.unlink(missing_ok=True)

    def check(p: object, info: object) -> str:
        return bad_files.get(p, "")

    results = []
    for job in parsed:
        result = driver_jobs.run_job(
            job,
            script,
            check_bundled=check,
            check_download=check,
            reg=make_registry(registry),
            log_dir=LOG_DIR,
            vjoy_run=vjoy_run,
        )
        results.append(
            {
                "state": result.state,
                "message": result.message,
                "restart": result.restart,
                "used": result.used,
                "lost": [
                    {
                        "id": d.id,
                        "axes": list(d.axes),
                        "buttons": d.buttons,
                        "hats": d.hats,
                    }
                    for d in result.lost
                ],
                "added": list(result.added),
            }
        )
    lost_file = json.loads(lost.read_text(encoding="utf-8")) if lost.exists() else None
    return {
        "name": name,
        "jobs": jobs,
        "answers": answers,
        "registry": registry,
        "bad_files": bad_files,
        "commands": script.commands,
        "results": results,
        "lost_file": lost_file,
    }


def job_cases() -> list[dict]:
    files = [
        {"path": r"C:\d\vjoy.exe", "kind": "download"},
        {"path": r"C:\b\vjoy.exe", "kind": "bundled"},
    ]
    vig = [{"path": r"C:\b\vigem.exe", "kind": "bundled"}]
    hid = [{"path": r"C:\b\hid.exe", "kind": "bundled"}]
    d1, d2, d3 = device(1), device(2, ["x", "y"], 32, 1), device(3, [], 0, 0)
    uninstall = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"
    hid_reg = {
        f"{uninstall}\\{{11111111-2222-3333-4444-555555555555}}": {
            "DisplayName": "HidHide",
            "DisplayVersion": "1.5",
            "UninstallString": "MsiExec.exe /X{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}",
        }
    }
    hid_reg_key_only = {
        f"{uninstall}\\{{11111111-2222-3333-4444-555555555555}}": {
            "DisplayName": "HidHide 1.5",
            "UninstallString": "uninst.exe",
        }
    }
    s = []
    s.append(
        run_scenario(
            "install vjoy, download first",
            [{"op": "install", "driver": "vjoy", "files": files}],
            [[0, ""]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "install vjoy, download refused, bundled used",
            [{"op": "update", "driver": "vjoy", "files": files}],
            [[0, ""]],
            {},
            {r"C:\d\vjoy.exe": "no valid digital signature"},
        )
    )
    s.append(
        run_scenario(
            "install vjoy, no copy passes",
            [{"op": "install", "driver": "vjoy", "files": files}],
            [],
            {},
            {r"C:\d\vjoy.exe": "bad sig", r"C:\b\vjoy.exe": "bad sha"},
        )
    )
    s.append(
        run_scenario(
            "install restart code",
            [{"op": "install", "driver": "hidhide", "files": hid}],
            [[3010, ""]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "install failed with output",
            [{"op": "install", "driver": "hidhide", "files": hid}],
            [[5, "line one\r\n\r\nlast line here  \r\n"]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "install failed without output",
            [{"op": "install", "driver": "hidhide", "files": hid}],
            [[7, "   \n"]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vigembus second run works",
            [{"op": "update", "driver": "vigembus", "files": vig}],
            [[1604, "removed old"], [0, ""]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vigembus second run fails",
            [{"op": "install", "driver": "vigembus", "files": vig}],
            [[1604, "x"], [9, "boom"]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vigembus fails but stays installed: no second run",
            [{"op": "install", "driver": "vigembus", "files": vig}],
            [[9, "boom"]],
            {
                f"{uninstall}\\Nefarius": {
                    "DisplayName": "ViGEm Bus Driver",
                    "DisplayVersion": "1.22.0",
                }
            },
            {},
        )
    )
    s.append(
        run_scenario(
            "remove hidhide",
            [{"op": "remove", "driver": "hidhide"}],
            [[0, ""]],
            hid_reg,
            {},
        )
    )
    s.append(
        run_scenario(
            "remove hidhide failing",
            [{"op": "remove", "driver": "hidhide"}],
            [[1603, "bad\nmsi"]],
            hid_reg,
            {},
        )
    )
    s.append(
        run_scenario(
            "remove hidhide key is the code",
            [{"op": "remove", "driver": "hidhide"}],
            [[0, ""]],
            hid_reg_key_only,
            {},
        )
    )
    s.append(
        run_scenario(
            "remove hidhide not found",
            [{"op": "remove", "driver": "hidhide"}],
            [],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vjoy_setup two devices, one stale",
            [{"op": "vjoy_setup", "driver": "vjoy", "devices": [d1, d2]}],
            [
                [0, status([1, 2, 5], [3])],
                [0, ""],
                [0, ""],
                [0, ""],
                [0, report(d1)],
                [0, report(d2)],
                [0, ""],
            ],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vjoy_setup nothing stale, zero axes",
            [{"op": "vjoy_setup", "driver": "vjoy", "devices": [d3]}],
            [[0, status([3])], [0, ""], [0, report(d3)]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vjoy_setup reads back another layout",
            [{"op": "vjoy_setup", "driver": "vjoy", "devices": [d2]}],
            [[0, status([2])], [0, ""], [0, report(device(2, ["x"], 32, 1))]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vjoy_setup device not found, then exit code failure",
            [
                {"op": "vjoy_setup", "driver": "vjoy", "devices": [d1]},
                {"op": "vjoy_setup", "driver": "vjoy", "devices": [d2]},
            ],
            [[0, status([1])], [0, ""], [0, ""], [0, status([2])], [4, "cannot"]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "vjoy_restore",
            [{"op": "vjoy_restore", "driver": "vjoy", "devices": [d2]}],
            [[0, ""], [0, report(d2)]],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "update vjoy loses a device and adds one",
            [{"op": "update", "driver": "vjoy", "files": files, "devices": [d1, d2]}],
            [
                [0, status([1, 2])],
                [0, report(d1)],
                [0, report(d2)],  # before, now
                [0, ""],  # install
                [0, status([1, 4])],
                [0, report(device(1, ["x"], 8, 0))],
                [0, report(device(4))],  # after
            ],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "update vjoy then set up: the check waits",
            [
                {"op": "update", "driver": "vjoy", "files": files, "devices": [d1, d2]},
                {"op": "vjoy_setup", "driver": "vjoy", "devices": [d2]},
            ],
            [
                [0, status([1, 2])],
                [0, report(d1)],
                [0, report(d2)],
                [0, ""],
                [0, status([1])],
                [0, report(d1)],
                [0, status([1, 2])],
                [0, ""],
                [0, ""],
                [0, report(d2)],
                [0, ""],
                [0, ""],
            ],
            {},
            {},
        )
    )
    s.append(
        run_scenario(
            "update vjoy, devices couldn't be read before",
            [{"op": "update", "driver": "vjoy", "files": files}],
            [[0, ""], [0, ""], [0, ""], [0, status([1])], [0, report(d1)]],
            {},
            {},
        )
    )
    return s


def parse_cases() -> dict:
    texts = [
        report(device(1)) + report(device(2, ["x", "sl1"], 7, 2)),
        "Device:\t\t\tx\nButtons:\t\t5\n",
        "Buttons: 4\nDevice: 3\nButtons: 9\nAxes: X - Z\nContinuous POVs: 2\n",
        "garbage\nDevice 1:\tStatus: OWNED\n  device   2 : status : busy extra\n"
        "Device 3: Status: unknown\nDevice 4:\tStatus:\n",
        "",
        # A repeated id is one entry (a dict): its first place, its last word (J2-W4A).
        "Device 1:\tStatus: FREE\nDevice 2:\tStatus: BUSY\nDevice 1:\tStatus: OWNED\n"
        "Device 2:\tStatus: MISSING\nDevice 3:\tStatus: FREE\n",
    ]
    return {
        "texts": texts,
        "reports": [
            [
                {"id": d.id, "axes": list(d.axes), "buttons": d.buttons, "hats": d.hats}
                for d in driver_jobs.parse_report(t)
            ]
            for t in texts
        ],
        "status": [
            [[i, w] for i, w in driver_jobs.parse_status(t).items()] for t in texts
        ],
        "status_list": [driver_jobs.parse_status_list(t) for t in texts],
        "describe": [
            [driver_jobs.describe_device(drivers.VJoyDevice(**d)), d]
            for d in (
                device(1),
                device(2, ["x", "sl1"], 1, 1),
                device(3, [], 0, 0),
                device(4, ["rz"], 128, 4),
            )
        ],
    }


def signer_cases() -> dict:
    subjects = [
        'CN="Brunner Elektronik AG", O=Brunner, S=Zürich, C=CH',
        "CN=Nefarius Software Solutions e.U., O=Nefarius, C=AT",
        "O=No Name, CN=Late Name , C=US",
        'CN="Quote ""inside"" it", O=x',
        "",
        "no common name here",
        "CN=",
    ]
    outputs = [
        "Valid" + chr(10) + "CN=Foo, O=Bar" + chr(10),
        "  Valid  "
        + chr(13)
        + chr(10)
        + chr(13)
        + chr(10)
        + "  CN=Foo  "
        + chr(13)
        + chr(10),
        "NotSigned" + chr(10),
        "",
        "Valid" + chr(10),
        chr(10) * 2 + "HashMismatch" + chr(10) + "CN=X" + chr(10) + "extra" + chr(10),
    ]
    return {
        "subjects": [[s, drivers.subject_cn(s)] for s in subjects],
        "outputs": [
            [o, list(drivers.signer_output(o.encode("utf-8")))] for o in outputs
        ],
    }


def bad_job_files() -> list[dict]:
    good = {
        "op": "install",
        "driver": "vjoy",
        "files": [{"path": "a", "kind": "bundled"}],
    }
    cases = [
        ("not json", "{"),
        ("list", "[]"),
        ("no version", json.dumps({"jobs": []})),
        ("version 2", json.dumps({"version": 2, "jobs": []})),
        ("no jobs", json.dumps({"version": 1})),
        ("job not object", json.dumps({"version": 1, "jobs": [1]})),
        (
            "unknown op",
            json.dumps({"version": 1, "jobs": [{"op": "x", "driver": "vjoy"}]}),
        ),
        (
            "unknown driver",
            json.dumps({"version": 1, "jobs": [{"op": "install", "driver": "x"}]}),
        ),
        (
            "install without file",
            json.dumps({"version": 1, "jobs": [{"op": "install", "driver": "vjoy"}]}),
        ),
        (
            "bad file kind",
            json.dumps(
                {
                    "version": 1,
                    "jobs": [{**good, "files": [{"path": "a", "kind": "web"}]}],
                }
            ),
        ),
        (
            "devices not list",
            json.dumps({"version": 1, "jobs": [{**good, "devices": 3}]}),
        ),
        (
            "bad axis",
            json.dumps(
                {
                    "version": 1,
                    "jobs": [
                        {
                            "op": "vjoy_setup",
                            "driver": "vjoy",
                            "devices": [{"id": 1, "axes": ["q"]}],
                        }
                    ],
                }
            ),
        ),
        (
            "bad id",
            json.dumps(
                {
                    "version": 1,
                    "jobs": [
                        {"op": "vjoy_setup", "driver": "vjoy", "devices": [{"id": 17}]}
                    ],
                }
            ),
        ),
        (
            "float buttons",
            json.dumps(
                {
                    "version": 1,
                    "jobs": [
                        {
                            "op": "vjoy_setup",
                            "driver": "vjoy",
                            "devices": [{"id": 1, "buttons": 1.5}],
                        }
                    ],
                }
            ),
        ),
        (
            "setup without devices",
            json.dumps(
                {"version": 1, "jobs": [{"op": "vjoy_setup", "driver": "vjoy"}]}
            ),
        ),
        (
            "remove vjoy",
            json.dumps({"version": 1, "jobs": [{"op": "remove", "driver": "vjoy"}]}),
        ),
        ("fine", json.dumps({"version": 1, "jobs": [good]})),
    ]
    out = []
    for name, text in cases:
        path = Path(TEMP) / "bad.json"
        path.write_text(text, encoding="utf-8")
        try:
            drivers.read_jobs(path)
            ok = True
        except ValueError:
            ok = False
        out.append({"name": name, "text": text, "ok": ok})
    return out


def main() -> None:
    data = {
        "protocol": protocol_cases(),
        "handle": handle_cases(),
        "jobs": job_cases(),
        "parse": parse_cases(),
        "signer": signer_cases(),
        "job_files": bad_job_files(),
    }
    OUT.write_text(
        json.dumps(data, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
