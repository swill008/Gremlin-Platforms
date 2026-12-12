# ruff: noqa: ANN401, ANN001, ANN201, ANN202, ANN003, ANN206, E501, E402, ANN204
"""Generate golden.json for screen_saver_window.rs (from the frozen copy of the Python model,
frozen_screen_saver_mode_model.py in this folder: the model moved to Rust).

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
  USERPROFILE=<tmp> python
    native/crates/ui/src/screen_saver_window/testdata/gen_golden.py
Writes golden.json next to this script: a list of cases {"fn", "in", "out"} and scenarios
{"fn", "in", "steps"}. The real model runs over fakes: the settings store, the core manager,
the trace, the clock and the HID/power calls are patched; nothing touches a device, vJoy,
the registry or the real Gremlin Platforms folder.
"""

from __future__ import annotations

import json
import sys
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace as NS
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[5]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(HERE))

import frozen_screen_saver_mode_model as m  # noqa: E402
from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import hid_report_scan  # noqa: E402

_app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

NOW = datetime(2026, 12, 11, 16, 27, 5)


class FixedDT(datetime):
    @classmethod
    def now(cls, tz=None):
        return NOW


m.datetime = FixedDT
m._clock_text = lambda: "16:27"
m._second_of_day = lambda t: int(t) % 86400

CASES: list[dict] = []
STORE: dict[str, Any] = {}
TRACES: list[str] = []
SAVED: list[tuple[str, Any]] = []


def _value(name):
    return STORE.get(name)


def _set(name, value):
    SAVED.append((name, value))
    STORE[name] = value


m._value = _value
m._set = _set
m._ensure_options = lambda: None
m._trace = TRACES.append
m.register_snapshot = lambda: None
m.snapshot_changed = lambda: None
m._settings_changed = lambda: None


def case(fn: str, args: list, out: Any) -> None:
    CASES.append({"fn": fn, "in": args, "out": out})


def jsonable(x):
    if isinstance(x, tuple):
        return [jsonable(i) for i in x]
    if isinstance(x, list):
        return [jsonable(i) for i in x]
    if isinstance(x, dict):
        return {k: jsonable(v) for k, v in x.items()}
    return x


def now_dict(d: datetime) -> dict:
    return dict(
        year=d.year,
        month=d.month,
        day=d.day,
        hour=d.hour,
        minute=d.minute,
        second=d.second,
    )


# ---- texts of time, typed values ----------------------------------------------------------
for s in (
    0,
    0.5,
    1,
    59.9,
    60,
    61,
    119,
    120,
    3599,
    3600,
    3661,
    7200,
    7260,
    86399,
    -5,
    123456.7,
):
    case("duration_text", [s], m.duration_text(s))
for s in (0, 60, 90, 600, 150, 1, 7, 61, 3600, 86400, 45, 30, 59, 3601, 86399, 100, 18):
    case("minutes_text", [s], m._minutes_text(s))
for t in (
    "",
    " ",
    "10",
    "10 min",
    "10min",
    " 10 MIN ",
    "2.5",
    "2,5",
    "0",
    "0.01",
    "1000",
    "999",
    "999.1",
    "abc",
    "-3",
    "1e1",
    "nan",
    "inf",
    "min",
    "  min",
    "0.0083",
    "0.0084",
    "1.5min",
    "0.5",
    "5.",
    ".5",
    "+4",
    "12 minutes",
    "0.025",
    "0.0125",
    "7.77",
    "3 mi",
):
    case("parse_minutes", [t], m._parse_minutes(t))
# ---- saved values -------------------------------------------------------------------------
values = [
    None,
    0,
    1,
    5,
    "7",
    " 8 ",
    "x",
    3.9,
    True,
    False,
    [],
    {},
    -4,
    70,
    1000,
    99999,
    "5.5",
    "",
]
for v in values:
    STORE["w"] = v
    case("saved_wait_s", [v], m.saved_wait_s("w"))
for v in values:
    STORE[m.DEVICES_WAIT] = v
    case("saved_devices_wait_s", [v], m.saved_devices_wait_s())
    STORE[m.CONTROLLER_MOVEMENT] = v
    case("saved_controller_movement_pct", [v], m.saved_controller_movement_pct())
    STORE[m.CONTROLLER_HOLD] = v
    case("saved_controller_hold_min", [v], m.saved_controller_hold_min())

# ---- device key ----------------------------------------------------------------------------
IDS = [
    "HID\\VID_231D&PID_0136&MI_00\\8&2F4B1A&0&0000",
    "HID\\VID_231D&PID_0136&MI_00&Col01\\9&1&0&0000",
    "HID\\VID&0002057E_PID&0306\\9&1D2C&0&0000",
    "HID\\VID_1234&PID_BEAD\\6&1&0&0",
    "USB\\VID_046D&PID_C52B&MI_01\\7&1",
    "HID_DEVICE_SYSTEM_VHF\\1",
    "ROOT\\SYSTEM\\0001",
    "  hid\\vid_28de&pid_1142\\x  ",
    "",
    "plain",
    "HID\\VID_28DE\\nothing",
    "HID\\XVID_28DE&PID_1142&COL0A\\1",
    "HID\\VID_VID_28DE&PID_1142\\1",
    "HID\\VID_12345678&PID_ABCDEF12&MI_0A&COL0B\\1",
]
for i in IDS:
    n = m.device_numbers(i)
    case("device_numbers", [i], list(n))
    for name in ("", "Stick", "  Stick  ", i, i.upper()):
        case("device_key", [name, i], m.device_key(name, i))
for name, i in (
    ("vJoy Device", "HID\\VID_1234&PID_BEAD\\6"),
    ("Virtual Joystick", ""),
    ("Stick", "HID\\ROOT\\1"),
    ("ViGEm pad", "x"),
    ("Stick", "HID\\vigem\\1"),
    ("Gamepad virtual gamepad", ""),
    ("Stick", "HID_DEVICE_SYSTEM_VHF\\1"),
    ("Stick", "HID\\VID_231D&PID_0136\\1"),
):
    case("is_virtual_device", [name, i], m.is_virtual_device(name, i))

# ---- fromisoformat, python float --------------------------------------------------------
import random  # noqa: E402

_DATES = [
    "2026-12-11",
    "20261211",
    "2026-W50-5",
    "2026W505",
    "2026-W50",
    "2026W50",
    "0001-01-01",
    "9999-12-31",
    "0000-01-01",
    "2026-02-30",
    "2024-02-29",
    "2026-W53-1",
    "2020-W53-7",
    "2026-W00-1",
    "2026-W01-0",
    "2026-W01-8",
    "2026-12-1",
    "2026-1211",
    "202612-11",
    "0001-W01-1",
    "9999-W52-7",
    "9999-W52-5",
    "2026-W01-1",
    "2026W011",
    "2026-W01-12",
    "2026W01-1",
    "2026-W011",
    "2026-W01-",
    "2026-12-11-",
    "2026-12",
    "202612",
    "2026123",
    "20261231",
    "2026-12-31",
    "2025-W01-1",
    "2024-W01-1",
    "２０２６-12-11",
    "+026-12-11",
]
_SEPS = ["T", " ", "t", "_", "é", ",", "Z", ""]
_TIMES = [
    "",
    "14",
    "14:20",
    "1420",
    "14:20:05",
    "142005",
    "14:20:05.5",
    "14:20:05,123456789",
    "14:20:05.",
    "14:20:05.12x",
    "24:00",
    "14:60",
    "14:20:60",
    "14:2",
    "14:20:",
    "14-20",
    "14:20+01:00",
    "14:20-0530",
    "14:20Z",
    "14:20z",
    "14:20Z05",
    "14:20+",
    "14:20+1",
    "14:20+123",
    "14:20+24:00",
    "14:20+23:59:59.999999",
    "14:20+23:59:59.9999999",
    "14:20-00:00",
    "14:20+00",
    "14:20+00:00:00",
    "14:20+01:00Z",
    "14:20+01-02",
    "１４:20",
    "14:20:05.1234567",
    "14:20:05.123456+0100",
    "14:20:05.1+01:00:30.25",
    "14:20 ",
    "1",
    "T",
    "14:20:05.123456789012",
    "1420:05",
    "14:2005",
    "14:20+0",
    "14:20+01:0",
    "14:20+01:00:",
    "14:20+0100",
    "14:20+010000",
    "14:20+01:00:00.5",
    "14:20+23:99",
    "14:20+00:99",
    "14:20-23:59",
    "99",
    "23",
    "00:00:00",
    "23:59:59.999999",
    "12:30:15,5",
    "12:30:15.5Z",
    "12:30:15.5+",
    "14:20:05Z+01",
    "14:20é",
]
_cases = []
_seen = set()


def _iso(text):
    try:
        d = datetime.fromisoformat(text)
    except ValueError:
        return None
    off = d.utcoffset()
    tz = (
        None
        if off is None
        else (off.days * 86400 + off.seconds) * 1000000 + off.microseconds
    )
    return [d.year, d.month, d.day, d.hour, d.minute, d.second, d.microsecond, tz]


def _add(text):
    if text not in _seen:
        _seen.add(text)
        _cases.append([text, _iso(text)])


for date in _DATES:
    for sep in _SEPS:
        for tm in _TIMES if sep == "T" and len(date) in (8, 10) else _TIMES[:12]:
            _add(date + sep + tm)
_rng = random.Random(777)
_ALPHA = "0123456789-:+.,TZW _é"
for _ in range(2500):
    base = _rng.choice(_DATES) + _rng.choice(["T", " "]) + _rng.choice(_TIMES)
    chars = list(base)
    for _i in range(_rng.randint(0, 3)):
        at = _rng.randrange(len(chars) + 1)
        op = _rng.choice("ird")
        if op == "i":
            chars.insert(at, _rng.choice(_ALPHA))
        elif at < len(chars) and op == "r":
            chars[at] = _rng.choice(_ALPHA)
        elif at < len(chars):
            del chars[at]
    _add("".join(chars))
for _ in range(1500):
    _add("".join(_rng.choice("0123456789-:TW+.Z ") for _ in range(_rng.randint(0, 26))))
CASES.append({"fn": "fromisoformat", "in": _cases, "out": None})

_FLOATS = [
    "1",
    "1_0",
    "1__0",
    "_1",
    "1_",
    "1.5",
    "1e3",
    "1e",
    "+1",
    "-.5",
    "5.",
    "  5  ",
    "\x095\x0a",
    "\u0663",
    "\uff11\uff12",
    "1 2",
    "inf",
    "-Infinity",
    "nan",
    "NaN",
    "infinit",
    "0x10",
    "1_000.5_5",
    "1e1_0",
    "\u0661\u0662.\u0665",
    "\xa05\xa0",
    "\u20035\u2003",
    "",
    " ",
    "1,5",
    "e5",
    ".",
    "+",
    "+-1",
    "1e+5",
    "1E-5",
    "1_e5",
    "1e_5",
    "0_0",
    "00",
    "1.e2",
    ".e2",
    "\u0663_\u0664",
    "+inf",
    "-nan",
    "+ 1",
    "1\x00",
    "1e400",
    "-1e400",
    "\U0001d7ce",
    "1\u200b",
]
_out = []
for text in _FLOATS:
    try:
        v = float(text)
        _out.append(
            [
                text,
                "nan"
                if v != v
                else "inf"
                if v == float("inf")
                else "-inf"
                if v == float("-inf")
                else v,
            ]
        )
    except ValueError:
        _out.append([text, None])
CASES.append({"fn": "python_float", "in": _out, "out": None})

_INTS = [
    "0",
    "7",
    "-7",
    "+7",
    "007",
    "0_7",
    "1_000",
    "1__0",
    "_1",
    "1_",
    "-_1",
    "+-1",
    "1.0",
    "1e3",
    " 12 ",
    "\x0912\x0a",
    "\x1c12",
    "12\x1f",
    "\u0663\u0664",
    "\uff11\uff12",
    "\u20031\u2003",
    "1 2",
    "",
    " ",
    "-",
    "+",
    "0x10",
    "1_2_3",
    "\u0661_\u0662",
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "-9223372036854775809",
    "99999999999999999999999999999999999999999999",
    "-99999999999999999999999999999999999999999999",
    "1\u200b",
    "\xbd",
    "\xb2",
    "5\x00",
]
_iout = []
for _t in _INTS:
    try:
        _v = int(_t)
        _iout.append([_t, max(-(2**63), min(2**63 - 1, _v))])
    except ValueError:
        _iout.append([_t, None])
CASES.append({"fn": "python_int", "in": _iout, "out": None})

# ---- the Devices list --------------------------------------------------------------------
RAWS = [
    {
        "key": "a",
        "name": "A",
        "instance_ids": ["x", "", "y"],
        "rate": 12.5,
        "choice": "manual",
        "virtual": False,
        "last_seen": "2026-12-11T09:05:00",
    },
    {"key": "", "name": "no key"},
    {"name": "no key at all"},
    "not a dict",
    {"key": 5, "name": None, "instance_ids": "x", "rate": "3", "choice": "automatic"},
    {
        "key": "v",
        "name": "vJoy Device",
        "instance_ids": ["HID\\VID_1234&PID_BEAD\\6"],
        "rate": 0,
        "choice": "automatic",
    },
    {
        "key": "b",
        "name": "B",
        "instance_ids": [],
        "rate": "bad",
        "virtual": 1,
        "last_seen": 5,
    },
    {"key": "a", "name": "dup of a"},
    {"key": "c", "name": "C", "choice": "other", "rate": True},
    {"key": "d", "name": "D", "instance_ids": ["VIGEM\\1"], "rate": 1.5},
    {"key": "e", "name": 0, "rate": [1], "last_seen": "2026-12-10T23:59:59"},
    {"key": "f", "name": "F", "last_seen": "garbage"},
    {"key": 1.5, "name": 1e22, "last_seen": 0.1},
    {"key": True, "name": [1.5, "a"], "rate": "1_0.5"},
    {"key": 5.0, "name": {"a": 1.0}, "last_seen": 1e-7, "rate": "٣"},
    {"key": "g", "name": 123456789012345680.0, "rate": " 7 "},
]
for r in RAWS:
    case("device_row", [r], m._device_row(r))
STORE[m.DEVICES] = RAWS
case("saved_devices", [RAWS], m.saved_devices())
STORE[m.DEVICES] = "nope"
case("saved_devices", ["nope"], m.saved_devices())

STORE[m.DEVICES] = RAWS
rows0 = m.saved_devices()
FOUND = [
    ("Stick", "HID\\VID_231D&PID_0136&MI_00\\1", 120.0),
    ("Stick", "HID\\VID_231D&PID_0136&MI_00\\2", 200.0),
    ("Throttle", "HID\\VID_231D&PID_0137\\1", 50.0),
    ("Nothing", "", 5.0),
    ("vJoy Device", "HID\\VID_1234&PID_BEAD\\6", 10.0),
    ("A", "x", 7.0),
    ("Same name", "plainid", 3.0),
    ("Blank", "   ", 3.0),
]
for saved, found in (
    ([], []),
    ([], FOUND),
    (rows0, []),
    (rows0, FOUND),
    (rows0, FOUND[:2]),
    (m.merge_devices([], FOUND, NOW), FOUND[1:3]),
):
    case(
        "merge_devices",
        [saved, [list(f) for f in found], now_dict(NOW)],
        m.merge_devices(saved, found, NOW),
    )
merged = m.merge_devices(rows0, FOUND, NOW)
case("stored_devices", [merged], [m._device_row(r) for r in merged])
for row in rows0 + merged:
    case("found_text", [row, now_dict(NOW)], m.found_text(row, NOW))
    case("device_view", [row, now_dict(NOW)], m._device_view(row))
for last_seen in (
    "",
    "2026-12-11",
    "2026-12-11 08:01:00",
    "2026-12-11T08:01:00.123456",
    "2026-12-11T08:01:00+00:00",
    "2026-02-30T00:00:00",
    "2025-12-11T23:00:00",
    "2026-12-11T25:00:00",
    "12/11/2026",
):
    row = {
        "key": "k",
        "name": "n",
        "instance_ids": [],
        "rate": 0.0,
        "choice": "automatic",
        "virtual": False,
        "last_seen": last_seen,
    }
    case("found_text", [row, now_dict(NOW)], m.found_text(row, NOW))
for rows in ([], rows0, merged, [r for r in merged if r["virtual"]]):
    case("devices_summary", [rows], m.devices_summary(rows))
    case("checked_text", [rows], m.checked_text(rows))

# row_of / saved_pairs over fake present devices
PRESENT = [
    "HID\\VID_231D&PID_0136&MI_00\\1",
    "HID\\VID_231D&PID_0136&MI_00\\2",
    "hid\\vid_231d&pid_0137\\1",
    "HID\\VID_1234&PID_BEAD\\6",
    "plainid",
    "",
    "HID\\VID_231D&PID_0136&MI_00\\1",
    "HID\\VID_28DE&PID_9999\\1",
]
twin_a = {
    "key": "231D|0136|00||Stick A",
    "name": "Stick A",
    "instance_ids": ["HID\\VID_231D&PID_0136&MI_00\\1"],
    "rate": 5.0,
}
twin_b = {
    "key": "231D|0136|00||Stick B",
    "name": "Stick B",
    "instance_ids": ["HID\\VID_231D&PID_0136&MI_00\\2"],
    "rate": 5.0,
    "choice": "manual",
}
single = {
    "key": "231D|0137||| Throttle".replace("| ", "|"),
    "name": "Throttle",
    "instance_ids": ["HID\\VID_231D&PID_0137\\1"],
    "rate": 5.0,
}
plain = {"key": "PLAINID", "name": "Plain", "instance_ids": ["plainid"], "rate": 5.0}
virt = {
    "key": "1234|BEAD||",
    "name": "vJoy",
    "instance_ids": ["HID\\VID_1234&PID_BEAD\\6"],
    "rate": 5.0,
}
NAMES = {
    PRESENT[0]: "Stick A",
    PRESENT[1]: "Stick B",
}
for rows_raw, names in (
    ([twin_a, twin_b, single, plain, virt], NAMES),
    ([twin_a, twin_b, single, plain, virt], {}),
    ([twin_a, single, plain], NAMES),
    ([twin_b, virt], NAMES),
    ([], NAMES),
):
    rows = [m._device_row(r) for r in rows_raw]
    STORE[m.DEVICES] = rows
    hid_report_scan.present = lambda: [NS(instance_id=i) for i in PRESENT]
    hid_report_scan.device_name = lambda d, names=names: names.get(
        str(d.instance_id), ""
    )
    case("saved_pairs", [rows, PRESENT, names], m._saved_pairs())
    for i in PRESENT:
        hit = m._row_of(NS(instance_id=i), rows, hid_report_scan.device_name)
        case("row_of", [rows, i, names], hit["key"] if hit else None)
STORE[m.DEVICES] = []

# ---- the Wake PC list --------------------------------------------------------------------
WRAW = [
    {
        "id": "KB1",
        "name": "Keyboard",
        "kinds": ["mouse", "keyboard", "pad"],
        "ticked": True,
        "how": "key",
    },
    {"id": "  M1  ", "name": 5, "kinds": ("mouse",), "ticked": 0, "how": "click"},
    {"id": "", "name": "no id"},
    {"id": "KB1", "name": "dup"},
    "nope",
    {"id": "X", "how": "weird", "kinds": "keyboard"},
    {"id": "Y", "ticked": 1, "kinds": None, "how": "you"},
    {"id": "Z", "how": "untick"},
]
for r in WRAW:
    case("wake_row", [r], m._wake_row(r))
STORE[m.WAKE_PC] = WRAW
saved_wake = m.saved_wake_rows()
case("saved_wake_rows", [WRAW], saved_wake)
case("ticked_wake_ids", [saved_wake], m.ticked_wake_ids())
STORE[m.WAKE_PC] = 5
case("saved_wake_rows", [5], m.saved_wake_rows())
STORE[m.WAKE_PC] = []
INPUT = [
    NS(physical_id="KB1", name="Keyboard (new)", kinds=("keyboard",)),
    NS(physical_id="NEW1", name="Gamepad Mouse", kinds=("mouse", "keyboard")),
    NS(physical_id=" NEW2 ", name="", kinds=()),
    NS(physical_id="", name="blank", kinds=("mouse",)),
    NS(physical_id="Y", name="Zeta", kinds=("pad",)),
]
for saved, found in (
    (saved_wake, None),
    (saved_wake, INPUT),
    ([], INPUT),
    (saved_wake, []),
):
    case(
        "merge_wake_rows",
        [
            saved,
            None
            if found is None
            else [
                {"physical_id": d.physical_id, "name": d.name, "kinds": list(d.kinds)}
                for d in found
            ],
        ],
        m.merge_wake_rows(saved, found),
    )
mw = m.merge_wake_rows(saved_wake, INPUT)
for row in mw:
    case("wake_view", [row, False], m._wake_view(row, False))
    case("wake_view", [row, True], m._wake_view(row, True))
case(
    "stored_wake_rows",
    [mw],
    (
        lambda: (
            STORE.__setitem__(m.WAKE_PC, None),
            m.save_wake_rows(mw),
            STORE[m.WAKE_PC],
        )[2]
    )(),
)
STORE[m.WAKE_PC] = []

# ---- hold, reset, away texts -------------------------------------------------------------
STATUS_FIELDS = dict(
    listening=True,
    idle_s=0.0,
    windows_idle_s=0.0,
    saver_windows_wait_s=0,
    off_windows_wait_s=0,
    saver_fired=False,
    off_fired=False,
    saver_remaining_s=0.0,
    off_remaining_s=0.0,
    saver_problem="",
    off_problem="",
    wakes=0,
    waiting_for_devices=False,
    last_away=None,
    hold="",
    hold_program="",
    hold_device="",
    problem="",
    last_reset_by="",
    last_reset_kind="",
    last_reset_age_s=0.0,
    program_input_per_min=0,
)


def status(**kw):
    return NS(**{**STATUS_FIELDS, **kw})


def status_dict(s):
    return dict(vars(s))


HOLDS = [
    dict(hold="display_request", hold_program="vlc.exe"),
    dict(hold="display_request"),
    dict(hold="fullscreen", hold_program="game.exe"),
    dict(hold="fullscreen"),
    dict(hold="controller", hold_device="Stick"),
    dict(hold="controller"),
    dict(hold="locked"),
    dict(hold="no_wake_device"),
    dict(hold="other"),
    dict(),
]
for h in HOLDS:
    s = status(**h)
    case("hold_text", [status_dict(s)], m._hold_text(s))
RESETS = [
    dict(last_reset_kind="program", program_input_per_min=1),
    dict(last_reset_kind="program", program_input_per_min=30),
    dict(last_reset_kind="program", last_reset_age_s=1.0),
    dict(last_reset_kind="program", last_reset_age_s=75.0),
    dict(
        last_reset_kind="keyboard",
        last_reset_by="  Logitech K120 ",
        last_reset_age_s=0.5,
    ),
    dict(last_reset_kind="mouse", last_reset_by="", last_reset_age_s=4000.0),
    dict(last_reset_kind="touch"),
    dict(),
]
for r in RESETS:
    s = status(**r)
    case("last_reset_text", [status_dict(s)], m._last_reset_text(s))
for p in ("not_listening", "other", ""):
    case("problem_text", [p], m._problem_text(p))
    case("saver_problem_text", [p], m._saver_problem_text(p))
    case("off_problem_text", [p], m._off_problem_text(p))
case(
    "saver_problem_text", ["no_screen_saver"], m._saver_problem_text("no_screen_saver")
)
case("saver_problem_text", ["windows_never"], m._saver_problem_text("windows_never"))
case("off_problem_text", ["windows_never"], m._off_problem_text("windows_never"))

TRACE_LINES = [
    "10:00:00.123 something",
    "10:00:05.001 stall began (window)",
    "10:00:09.500 stall ended after 4 s",
    "10:00:10.000 stall ended after 12 s",
    "10:30:00.000 stall ended after 99 s",
    "bad line",
    "23:59:59.9 stall began",
    "00:00:01.2 stall ended after 3 s",
]
import gremlin.trace as _trace_module  # noqa: E402

for start, end in (
    (36000.0, 36020.0),
    (36001.0, 36002.0),
    (50000.0, 50010.0),
    (86395.0, 86402.0),
    (86399.0, 86400.0 + 5),
    (36003.0, 36004.0),
):
    for lines in (TRACE_LINES, [], None):
        if lines is None:
            _trace_module.recent_lines = lambda: (_ for _ in ()).throw(
                RuntimeError("no")
            )
        else:
            _trace_module.recent_lines = lambda lines=lines: lines
        case("freeze_text", [start, end, lines], m._freeze_text(start, end))
        for away in (
            dict(
                off_s=125.4,
                wakes=0,
                start=start,
                end=end,
                devices_off=0,
                devices_back=0,
            ),
            dict(
                off_s=3700.0,
                wakes=1,
                start=start,
                end=end,
                devices_off=1,
                devices_back=1,
            ),
            dict(
                off_s=30.0, wakes=4, start=start, end=end, devices_off=3, devices_back=1
            ),
            dict(
                off_s=30.0, wakes=2, start=start, end=end, devices_off=2, devices_back=2
            ),
        ):
            case("last_away_text", [away, lines], list(m._last_away_text(away)))

# ---- program rows, snapshot, helper ----------------------------------------------------------
PROGS = [
    dict(
        name="chrome.exe",
        path="C:\\a\\chrome.exe",
        kinds=["DISPLAY", "SYSTEM"],
        ignored=True,
        kind="process",
        detail="  Electron  ",
        also_awake=True,
    ),
    dict(
        name="drv",
        path="",
        kinds=[],
        ignored=False,
        kind="DRIVER",
        detail="",
        also_awake=False,
    ),
    dict(
        name="svc",
        path="",
        kinds=["EXECUTION"],
        ignored=False,
        kind="Service",
        detail="x",
        also_awake=False,
    ),
    dict(
        name="plain",
        path="p",
        kinds=["DISPLAY"],
        ignored=False,
        kind="",
        detail="",
        also_awake=False,
    ),
    dict(
        name="odd",
        path="p",
        kinds=["DISPLAY"],
        ignored=False,
        kind="other",
        detail=" ",
        also_awake=True,
    ),
]
for p in PROGS:
    case("program_row", [p], m._program_row(NS(**p)))

for starting, wanted_rows, status_text, running in (
    (True, True, "", False),
    (False, False, "", False),
    (False, True, "", False),
    (False, True, "", True),
    (False, True, "Some text", True),
    (False, True, "Some text", False),
):
    rows = [m._device_row({"key": "a", "name": "A"})] if wanted_rows else []
    m._helper_starting = starting
    STORE[m.ENABLED] = True
    STORE[m.OFF_ON] = True
    STORE[m.DEVICES] = rows
    fake = NS(status_text=lambda t=status_text: t, helper_running=lambda r=running: r)
    m._disabler = lambda fake=fake: fake
    case(
        "helper_message",
        [starting, True, wanted_rows, status_text, running],
        m.helper_message(),
    )
for ok, err in ((True, ""), (False, ""), (False, "refused")):
    TRACES.clear()
    import logging  # noqa: E402

    records: list[tuple[str, str]] = []

    class _H(logging.Handler):
        def emit(self, rec):
            records.append((rec.levelname.lower(), rec.getMessage()))

    h = _H()
    m._log.addHandler(h)
    m._log.setLevel(logging.INFO)
    m._helper_done(ok, err)
    m._log.removeHandler(h)
    case("helper_done_texts", [ok, err], [records[0][0], records[0][1], TRACES[0]])
m._helper_starting = False
for en, off, rows in (
    (True, True, True),
    (False, True, True),
    (True, False, True),
    (True, True, False),
):
    STORE[m.ENABLED], STORE[m.OFF_ON] = en, off
    STORE[m.DEVICES] = [m._device_row({"key": "a", "name": "A"})] if rows else []
    case("helper_wanted", [en, off, rows], m.helper_wanted())
STORE[m.DEVICES] = []

# snapshot_lines over fake settings
for hold in (("", ""), ("fullscreen", "game.exe"), ("locked", "")):
    STORE.update(
        {
            m.ENABLED: True,
            m.SAVER_ON: False,
            m.SAVER_WAIT: 90,
            m.OFF_ON: True,
            m.OFF_WAIT: 0,
            m.HOLD_FULLSCREEN: True,
            m.HOLD_CONTROLLER: False,
            m.CONTROLLER_MOVEMENT: 7,
            m.CONTROLLER_HOLD: 9,
            m.DEVICES_WAIT: 20,
            m.DEVICES: [m._device_row(r) for r in (RAWS[0], RAWS[5], RAWS[8])],
            m.WAKE_PC: [m._wake_row(r) for r in WRAW if m._wake_row(r)],
        }
    )
    m._ignored["programs"] = ["a.exe", "b.exe"]
    m._ignored["system"] = []
    m._core = lambda hold=hold: NS(hold_now=lambda: hold)
    case(
        "snapshot_lines",
        [
            dict(
                hold_now=list(hold),
                ignored_programs=m._ignored["programs"],
                ignored_system=m._ignored["system"],
            ),
            m.saved_devices(),
            m.saved_wake_rows(),
        ],
        m.snapshot_lines(),
    )
STORE.clear()

# ---- the registered options ------------------------------------------------------------------
registered: list[list] = []


class _Cfg:
    def register(self, section, group, name, kind, default, description, extra, flag):
        registered.append(
            [section, group, name, kind.name, default, description, extra, flag]
        )


_orig_cfg = m.config.Configuration
m.config.Configuration = _Cfg
m.register_options()
m.config.Configuration = _orig_cfg
CASES.append({"fn": "option_rows", "in": [], "out": registered})

# ---- model scenarios ----------------------------------------------------------------------------
SCENARIOS: list[dict] = []


def fresh_model(**store):
    STORE.clear()
    STORE.update(store)
    TRACES.clear()
    SAVED.clear()
    return m.ScreenSaverModeModel()


ROWS_FIELDS = (
    "listeningText idleText lastResetText windowsIdleText holdText onHold saverCountdownText "
    "offCountdownText wakeText problemText saverProblemText offProblemText saverWindowsWaitText "
    "saverWindowsWaitLabel offWindowsWaitText offWindowsWaitLabel orderWarning statusRows "
    "devicesBackRetry listening canTest saverWaitText offWaitText"
).split()


def read_all(model) -> dict:
    return {f: jsonable(model.property(f)) for f in ROWS_FIELDS}


AWAY = dict(
    off_s=125.4, wakes=2, start=36000.0, end=36020.0, devices_off=2, devices_back=1
)
STATUS_SETS = [
    None,
    status(),
    status(listening=False, problem="not_listening"),
    status(
        idle_s=15.0, windows_idle_s=1.0, saver_remaining_s=61.0, off_remaining_s=3700.0
    ),
    status(saver_fired=True, off_fired=False, off_remaining_s=5.0, wakes=1),
    status(saver_problem="no_screen_saver", off_problem="windows_never", wakes=3),
    status(hold="fullscreen", hold_program="game.exe", saver_remaining_s=10.0),
    status(saver_windows_wait_s=600, off_windows_wait_s=300, last_away=AWAY),
    status(saver_windows_wait_s=0, off_windows_wait_s=0, waiting_for_devices=True),
    status(saver_windows_wait_s=300, off_windows_wait_s=600),
    status(
        hold="no_wake_device",
        wakes=5,
        last_reset_kind="keyboard",
        last_reset_by="K1",
        last_reset_age_s=70.0,
    ),
]
for enabled in (False, True):
    for saver_on, off_on in (
        (True, True),
        (True, False),
        (False, True),
        (False, False),
    ):
        for saver_wait, off_wait in ((0, 0), (600, 300), (300, 300), (0, 120)):
            for pending in ([], ["Stick"], ["A", "B"]):
                for si, st in enumerate(STATUS_SETS):
                    if pending and si > 1:
                        continue
                    model = fresh_model(
                        **{
                            m.ENABLED: enabled,
                            m.SAVER_ON: saver_on,
                            m.OFF_ON: off_on,
                            m.SAVER_WAIT: saver_wait,
                            m.OFF_WAIT: off_wait,
                        }
                    )
                    model._status = st
                    model._pending_devices = pending
                    _trace_module.recent_lines = lambda: TRACE_LINES
                    SCENARIOS.append(
                        {
                            "fn": "view",
                            "in": {
                                "enabled": enabled,
                                "saver_on": saver_on,
                                "off_on": off_on,
                                "saver_wait_s": saver_wait,
                                "off_wait_s": off_wait,
                                "status": None if st is None else status_dict(st),
                                "pending": pending,
                            },
                            "out": read_all(model),
                        }
                    )

# new problem traces (refreshStatus)
seq = [
    (dict(enabled=True, status=status(problem="not_listening")), ""),
    (dict(enabled=True, status=status(problem="not_listening")), ""),
    (dict(enabled=True, status=status(problem="not_listening", wakes=2)), "helper off"),
    (dict(enabled=False, status=status()), "helper off"),
    (
        dict(
            enabled=True,
            status=status(saver_windows_wait_s=600, off_windows_wait_s=300),
        ),
        "",
    ),
]
model = fresh_model(**{m.ENABLED: True, m.SAVER_ON: True, m.OFF_ON: True})
steps = []
prev: list = []
for cfg, helper in seq:
    STORE[m.ENABLED] = cfg["enabled"]
    model._status = cfg["status"]
    TRACES.clear()
    problems = tuple(
        str(t)
        for t in (
            model.problemText,
            model.saverProblemText,
            model.offProblemText,
            model.orderWarning,
            model.wakeText,
            helper,
        )
        if t
    )
    for text in problems:
        if text not in prev:
            m._trace(f"Message shown: {text}")
    prev = problems
    steps.append(
        {
            "in": {
                "enabled": cfg["enabled"],
                "status": status_dict(cfg["status"]),
                "helper": helper,
            },
            "out": {"traces": list(TRACES), "shown": list(problems)},
        }
    )
SCENARIOS.append({"fn": "problem_traces", "in": {}, "steps": steps})

# typed settings: the model's own setters against fakes
steps = []
model = fresh_model(
    **{
        m.CONTROLLER_MOVEMENT: 5,
        m.CONTROLLER_HOLD: 5,
        m.DEVICES_WAIT: 10,
        m.SAVER_WAIT: 0,
        m.OFF_WAIT: 600,
    }
)
changed = []
model._changed = lambda: changed.append(1)
model.settingsChanged.connect(lambda: changed.append("signal"))
for setter, arg in (
    ("setControllerMovementPct", 7),
    ("setControllerMovementPct", 7),
    ("setControllerMovementPct", 0),
    ("setControllerMovementPct", 99),
    ("setControllerHoldMin", 5),
    ("setControllerHoldMin", 61),
    ("setControllerHoldMin", 2),
    ("setDevicesWaitS", 10),
    ("setDevicesWaitS", 0),
    ("setDevicesWaitS", 500),
    ("setDevicesWaitS", 30),
    ("setSaverWaitText", "10"),
    ("setSaverWaitText", "abc"),
    ("setSaverWaitText", ""),
    ("setSaverWaitText", "2.5 min"),
    ("setOffWaitText", "10"),
    ("setOffWaitText", "9"),
    ("setOffWaitText", "0"),
    ("setOffWaitText", "1000"),
    ("clearOffWait", None),
    ("setHoldController", True),
    ("setHoldController", False),
):
    TRACES.clear()
    SAVED.clear()
    changed.clear()
    result = getattr(model, setter)() if arg is None else getattr(model, setter)(arg)
    steps.append(
        {
            "in": {"setter": setter, "arg": arg},
            "out": {
                "result": result,
                "saved": jsonable(list(SAVED)),
                "traces": list(TRACES),
                "changed": changed.count(1),
                "reshown": changed.count("signal"),
            },
        }
    )
SCENARIOS.append(
    {
        "fn": "typed",
        "in": {
            "movement": 5,
            "hold": 5,
            "devices_wait": 10,
            "saver_wait": 0,
            "off_wait": 600,
        },
        "steps": steps,
    }
)

# Devices tab: choice, remove, take_devices
steps = []
rows_raw = [
    {
        "key": "a",
        "name": "A",
        "instance_ids": ["x"],
        "rate": 5.0,
        "choice": "automatic",
    },
    {"key": "v", "name": "vJoy Device", "instance_ids": [], "rate": 0.0},
    {
        "key": "b",
        "name": "B",
        "instance_ids": ["y"],
        "rate": 0.0,
        "choice": "manual",
        "last_seen": "2026-12-10T08:00:00",
    },
]
model = fresh_model(**{m.DEVICES: rows_raw})
m._send_controller_ignored = lambda manager: None
m._core = lambda: NS(manager=lambda: NS())
m.ensure_helper = lambda: None
for op, args in (
    ("setDeviceChoice", ("a", "manual")),
    ("setDeviceChoice", ("a", "manual")),
    ("setDeviceChoice", ("v", "automatic")),
    ("setDeviceChoice", ("zz", "automatic")),
    ("setDeviceChoice", ("b", "weird")),
    ("setDeviceChoice", ("b", "automatic")),
    ("removeDevice", ("zz",)),
    ("removeDevice", ("a",)),
    ("removeDevice", ("v",)),
):
    TRACES.clear()
    SAVED.clear()
    getattr(model, op)(*args)
    steps.append(
        {
            "in": {"op": op, "args": list(args)},
            "out": {
                "devices": jsonable(model.devices),
                "summary": model.devicesSummary,
                "saved": jsonable(list(SAVED)),
                "traces": list(TRACES),
            },
        }
    )
SCENARIOS.append({"fn": "devices_tab", "in": {"devices": rows_raw}, "steps": steps})

steps = []
model = fresh_model(**{m.DEVICES: rows_raw})
for result in (
    "The devices couldn't be checked: boom",
    "The devices check couldn't start.",
    None,
    [],
    [("Stick", "HID\\VID_231D&PID_0136\\1", 100.0), ("A", "x", 20.0)],
    [("Stick", "HID\\VID_231D&PID_0136\\1", 100.0)],
):
    TRACES.clear()
    SAVED.clear()
    model._take_devices(result)
    steps.append(
        {
            "in": {
                "result": result
                if not isinstance(result, list)
                else [list(r) for r in result]
            },
            "out": {
                "devices": jsonable(model.devices),
                "message": model.devicesMessage,
                "saved": jsonable(list(SAVED)),
                "traces": list(TRACES),
            },
        }
    )
SCENARIOS.append({"fn": "take_devices", "in": {"devices": rows_raw}, "steps": steps})

# Refresh Programs / System and Ignore
steps = []
m._ignored.update(programs=[], system=[])
model = fresh_model()
RES_PROGS = [NS(**p) for p in PROGS[:3]]
for op, args in (
    ("req", ("programs", ("rows", PROGS[:3]))),
    ("req", ("programs", ("rows", []))),
    ("req", ("system", ("rows", PROGS[1:4]))),
    ("req", ("system", ("msg", "The system couldn't be listed: boom"))),
    ("req", ("programs", ("refused", "Needs administrator"))),
    ("req", ("programs", ("refused", ""))),
    ("ign", ("chrome.exe", "PROCESS", True, True, "")),
    ("ign", ("chrome.exe", "", False, True, "")),
    ("ign", ("drv", "DRIVER", True, True, "")),
    ("ign", ("svc", "SERVICE", True, False, "denied")),
    ("ign", ("svc", "SERVICE", True, False, "")),
    ("ign", ("nobody", "", True, True, "")),
):
    TRACES.clear()
    records.clear()
    h = _H()
    m._log.addHandler(h)
    m._log.setLevel(logging.INFO)
    if op == "req":
        which, (kind, payload) = args
        if kind == "rows":
            result: Any = (NS(ok=True), [NS(**p) for p in payload])
        elif kind == "msg":
            result = payload
        else:
            result = NS(ok=False, error=payload)
        model._take_requests(which, result)
        sin = {"op": op, "which": which, "kind": kind, "payload": payload}
    else:
        model._take_ignore(*args)
        sin = {"op": op, "args": list(args)}
    m._log.removeHandler(h)
    steps.append(
        {
            "in": sin,
            "out": {
                "programs": jsonable(model.programs),
                "system": jsonable(model.system),
                "programsMessage": model.programsMessage,
                "systemMessage": model.systemMessage,
                "traces": list(TRACES),
                "logs": [list(r) for r in records],
                "isIgnored": [
                    model.isIgnored("chrome.exe"),
                    model.isIgnored("drv", "DRIVER"),
                    model.isIgnored("svc", "SERVICE"),
                    model.isIgnored("chrome.exe", "X"),
                ],
                "ignored": jsonable(m._ignored),
            },
        }
    )
SCENARIOS.append({"fn": "lists", "in": {}, "steps": steps})

# Wake PC tab
steps = []
T = [100.0]
m.clock = NS(monotonic=lambda: T[0])
model = fresh_model(
    **{
        m.WAKE_PC: [
            {
                "id": "KB1",
                "name": "Keyboard",
                "kinds": ["keyboard"],
                "ticked": True,
                "how": "key",
            },
            {
                "id": "M1",
                "name": "",
                "kinds": ["mouse"],
                "ticked": False,
                "how": "untick",
            },
        ]
    }
)
reads = []
model._read_input_devices = lambda: reads.append(1)
model._save_wake = lambda: (
    m.save_wake_rows(model._wake_rows),
    model.wakeRowsChanged.emit(),
)
model._wake_open = True
model._input_devices = None
OPS = [
    ("tick", ("M1", True)),
    ("tick", ("M1", False)),
    ("tick", ("nope", True)),
    ("press", ("KB1", "keyboard", 0.0)),
    ("press", ("M1", "mouse", 0.1)),
    ("press", ("NEW", "mouse", 0.2)),
    ("press", ("  NEW2 ", "keyboard", 0.2)),
    ("press", ("", "mouse", 0.0)),
    ("activity", ("KB1", 0.0)),
    ("activity", ("KB1", 0.5)),
    ("activity", ("ghost", 0.0)),
    ("expire", (1.0,)),
    ("expire", (3.0,)),
    ("expire", (9.0,)),
    ("clear", ()),
    ("press_closed", ("KB1", "keyboard", 0.0)),
]
for op, args in OPS:
    TRACES.clear()
    SAVED.clear()
    reads.clear()
    model._wake_open = op != "press_closed"
    timer_before = model._in_use_timer.isActive()
    if op == "tick":
        model.setWakeTicked(*args)
    elif op == "press":
        T[0] = 100.0 + args[2]
        model._on_press(args[0], args[1])
    elif op == "press_closed":
        T[0] = 100.0
        model._on_press(args[0], args[1])
    elif op == "activity":
        T[0] = 100.0 + args[1]
        model._on_activity(args[0])
    elif op == "expire":
        T[0] = 100.0 + args[0]
        model._expire_in_use()
    elif op == "clear":
        model._clear_in_use()
    steps.append(
        {
            "in": {
                "op": op,
                "args": list(args),
                "timer_active": timer_before,
                "now": T[0],
            },
            "out": {
                "rows": jsonable(model.wakeRows),
                "traces": list(TRACES),
                "saved": jsonable(list(SAVED)),
                "reads": len(reads),
                "in_use": sorted(model._in_use),
                "timer_active": model._in_use_timer.isActive(),
                "timer_ms": model._in_use_timer.interval()
                if model._in_use_timer.isActive()
                else None,
            },
        }
    )
SCENARIOS.append(
    {
        "fn": "wake_tab",
        "in": {
            "rows": [
                {
                    "id": "KB1",
                    "name": "Keyboard",
                    "kinds": ["keyboard"],
                    "ticked": True,
                    "how": "key",
                },
                {
                    "id": "M1",
                    "name": "",
                    "kinds": ["mouse"],
                    "ticked": False,
                    "how": "untick",
                },
            ]
        },
        "steps": steps,
    }
)

out = {"cases": CASES, "scenarios": SCENARIOS}
(HERE / "golden.json").write_text(
    json.dumps(out, separators=(",", ":"), default=str), encoding="utf-8"
)
print(len(CASES), "cases,", len(SCENARIOS), "scenarios")
