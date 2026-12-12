# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/launcher_expected.json: the command line Qt's
`QProcess.startDetached(program, arguments)` hands to Windows for each
argument list, read by native/crates/os_win/src/launcher.rs tests (Rust port
stage J1 group C).

How: for each case this starts the venv's own Python (a tiny `-c` script that
writes its raw command line to a temp file and exits), then keeps the part of
that line after the program and the fixed `-I -c <code>` arguments. It is a
manual generator: it starts one short-lived python.exe per case (the Rust tests
never start anything; they read the JSON). Update the file ONLY when the
behaviour changes on purpose:

    poetry run python test/golden_files/make_launcher_expected.py

Run it with a temporary USERPROFILE.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="launcher_expected_")

from PySide6 import QtCore  # noqa: E402

CODE = (
    "import ctypes,os;"
    "ctypes.windll.kernel32.GetCommandLineW.restype=ctypes.c_wchar_p;"
    "open(os.environ['PROBE_OUT'],'w',encoding='utf-8')"
    ".write(ctypes.windll.kernel32.GetCommandLineW())"
)
CASES: list[tuple[str, list[str]]] = [
    ("plain", ["a", "b"]),
    ("space", ["a b"]),
    ("empty", [""]),
    ("quote", ['say "hi"']),
    ("trailing_backslash", ["x\\"]),
    ("trailing_backslash_space", ["x y\\"]),
    ("backslash_quote", ['a\\"b']),
    ("two_backslashes_quote", ['a\\\\"b']),
    ("tab", ["a\tb"]),
    ("unicode", ["caf\u00e9 \u4e2d"]),
    ("path_equals", [r"--x=C:\Program Files\y" + "\\"]),
    ("only_quote", ['"']),
    ("shell_characters", ["%PATH%", "^&|"]),
]


def command_line(program: str, arguments: list[str], out: Path) -> str | None:
    """The raw command line the started program saw; None if it never ran."""
    out.unlink(missing_ok=True)
    os.environ["PROBE_OUT"] = str(out)
    started = QtCore.QProcess.startDetached(program, ["-I", "-c", CODE, *arguments])
    if not started[0]:
        return None
    for _ in range(100):
        if out.exists() and out.stat().st_size > 0:
            break
        time.sleep(0.1)
    time.sleep(0.1)
    return out.read_text(encoding="utf-8") if out.exists() else None


def main() -> None:
    program = sys.executable
    work = Path(tempfile.mkdtemp(prefix="launcher_expected_out_"))
    marker = f'"{CODE}"'
    cases = []
    for name, arguments in CASES:
        line = command_line(program, arguments, work / f"{name}.txt")
        assert line is not None and marker in line, name
        cases.append(
            {"name": name, "arguments": arguments, "tail": line.split(marker, 1)[1]}
        )
    # Qt writes the program with / turned into \ (the child sees a backslash path).
    slash = program.replace("\\", "/")
    line = command_line(slash, ["z"], work / "slash.txt")
    assert line is not None
    head = line.split(" -I", 1)[0]
    missing = QtCore.QProcess.startDetached("zz-no-such-program-9f3a.exe", ["a"])
    out = {
        "note": (
            "Qt 6 QProcess.startDetached command line: program, a space, then "
            "each argument preceded by a space."
        ),
        "arguments": cases,
        "forward_slash_program_head_has_no_slash": "/" not in head,
        "forward_slash_program_head_ends_with_two_spaces": head.endswith("python.exe "),
        "missing_program_started": bool(missing[0]),
    }
    target = ROOT / "test" / "golden_files" / "launcher_expected.json"
    target.write_text(
        json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {target}")


if __name__ == "__main__":
    main()
