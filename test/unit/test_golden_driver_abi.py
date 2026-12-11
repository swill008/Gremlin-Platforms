# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden file for the driver binary interface (Rust port,
RP-WINAPI.md item 9). test/golden_files/driver_abi.json holds the structures,
functions and callbacks the Python code declares for dill.dll, vJoyInterface.dll,
ViGEmClient.dll and the user32 calls (SendInput, keyboard). The Rust
declarations are checked against the same file.

A change to a size, offset, field type, argument type, return type, calling
convention or callback signature fails here, naming the item. Update the file
only when the change is on purpose:

    poetry run python test/golden_files/make_driver_abi.py

Nothing here loads a real driver DLL.
"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from test.golden_files import make_driver_abi as gen  # noqa: E402

pytestmark = pytest.mark.skipif(
    os.name != "nt" or sys.maxsize <= 2**32, reason="64-bit Windows interface"
)


@pytest.fixture(scope="module")
def golden() -> dict:
    return json.loads(gen.OUT.read_text(encoding="utf-8"))


@pytest.fixture(scope="module")
def today() -> dict:
    # round trip through JSON so tuples/lists compare like the file
    return json.loads(gen.render(gen.build()))


def _diffs(a: object, b: object, path: str = "") -> list[str]:
    """Every difference, each naming its place (e.g. dill.structures._GUID.size)."""
    if isinstance(a, dict) and isinstance(b, dict):
        out: list[str] = []
        for key in sorted(set(a) | set(b)):
            where = f"{path}.{key}" if path else key
            if key not in b:
                out.append(f"{where}: in golden file, gone today ({a[key]!r})")
            elif key not in a:
                out.append(f"{where}: new today, not in golden file")
            else:
                out += _diffs(a[key], b[key], where)
        return out
    if a != b:
        return [f"{path}: golden {a!r}, today {b!r}"]
    return []


SECTIONS = ("dill", "vjoy", "vigem", "windows")


@pytest.mark.parametrize("section", SECTIONS)
@pytest.mark.parametrize("kind", ["structures", "functions", "callbacks"])
def test_driver_abi_matches_golden_file(
    golden: dict, today: dict, section: str, kind: str
) -> None:
    changes = _diffs(golden[section][kind], today[section][kind], f"{section}.{kind}")
    assert not changes, (
        "The binary interface of the drivers changed:\n  "
        + "\n  ".join(changes)
        + "\nIf on purpose, update the Rust declarations and run "
        "`poetry run python test/golden_files/make_driver_abi.py`."
    )


def test_driver_abi_dll_names_and_pointer_size(golden: dict, today: dict) -> None:
    assert golden["pointer_size"] == today["pointer_size"] == 8
    assert golden["wintypes"] == today["wintypes"]
    for section in SECTIONS:
        assert golden[section]["dll"] == today[section]["dll"]


def test_driver_abi_64_bit_sizes(today: dict) -> None:
    """The sizes Rust's #[repr(C)] must reproduce on x86_64 Windows."""
    sizes = {
        ("dill", "_GUID"): (16, 4),
        ("dill", "_JoystickInputData"): (24, 4),
        ("dill", "_AxisMap"): (8, 4),
        ("dill", "_DeviceSummary"): (364, 4),
        ("vigem", "XUSB_REPORT"): (12, 2),
        ("windows", "_MOUSEINPUT"): (32, 8),
        ("windows", "_KEYBDINPUT"): (24, 8),
        ("windows", "_INPUTunion"): (32, 8),
        ("windows", "_INPUT"): (40, 8),  # SendInput's cbSize
    }
    for (section, name), (size, align) in sizes.items():
        s = today[section]["structures"][name]
        assert (s["size"], s["alignment"]) == (size, align), f"{section}.{name}"


def test_driver_abi_dill_callbacks_pass_structures_by_value(today: dict) -> None:
    """dill.dll calls these on its own thread with the structure BY VALUE
    (not a pointer): the Rust callback must take the same by-value struct."""
    cbs = today["dill"]["callbacks"]
    assert cbs["C_EVENT_CALLBACK"]["argtypes"] == ["_JoystickInputData"]
    assert cbs["C_DEVICE_CHANGE_CALLBACK"]["argtypes"] == ["_DeviceSummary", "c_ubyte"]
    assert all(c["convention"] == "cdecl" for c in cbs.values())


def test_driver_abi_counts_are_as_noted(today: dict) -> None:
    assert len(today["dill"]["functions"]) == 10
    assert len(today["vjoy"]["functions"]) == 24
    assert len(today["vigem"]["functions"]) == 14
    assert len(today["windows"]["functions"]) == 5
