# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust OSC rows owner tests (J2 wave 3, OSC-ROWS).

python test/golden_files/make_osc_rows_expected.py <repo root> test/golden_files/osc_rows_expected.json
(run with a temporary USERPROFILE; it sets one itself; only OSC's file in that profile is
used, and stand-ins for the profile, the OSC Monitor's traffic and this PC's addresses).

Four parts, each replayed by native/crates/core/src/osc_rows/tests.rs,
osc_device_model/tests.rs and osc_device/tests.rs:

  rows      OscRows (gremlin/osc_rows.py) sequences: create, update, set_label, delete,
            set_layout, mark_dirty, reset, load_dict; after each call the rows, dirty,
            layout, names, unreadable and load_warnings, and the error lines logged.
  settings  the model's pure functions over corpora (normalize_settings, deadzone_error,
            row_fields, parse_import_line, companion_actions, fmt_g).
  model     the OSC page model's edits over the shared rows (add_input, import_text,
            update_settings, createConfiguredInput, createMappedInput, importInputs,
            companion_text, seen_addresses, seen_matching): the answers, the notices in
            order, the edit note, the Setup trace lines and the log lines.
  files     osc_device_file.load / save / save_if_dirty and the store's reload over OSC's
            module file: the file after each step, the trace and log lines, the notices.
"""

import json
import logging
import os
import pathlib
import sys
import tempfile
import types
import uuid
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-rows-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as odf  # noqa: E402
from gremlin import osc_rows as osc_rows_mod  # noqa: E402
from gremlin import shared_state, trace  # noqa: E402
from gremlin.error import GremlinError  # noqa: E402
from gremlin.modules import store  # noqa: E402
from gremlin.osc import OSC_DEVICE_UUID, OscDevice  # noqa: E402
from gremlin.osc_rows import OscRows  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import osc_device_model as odm  # noqa: E402

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


def U(n):
    return f"{n:032x}"


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append(f"{record.levelname}: {record.getMessage()}")


cap = Capture()
logging.getLogger("system").addHandler(cap)
logging.getLogger("system").setLevel(logging.DEBUG)


def take_logs():
    # The store reads History's settings when it writes; this profile has none: not ours.
    out = [t for t in cap.lines if "No parameter with key" not in t]
    cap.lines.clear()
    return out


def kind(text):
    return InputType.to_enum(text)


def row_json(row):
    return {
        "uid": row.uid,
        "type": InputType.to_string(row.input_type),
        "id": row.input_id,
        "label": row.label,
        "mode": row.mode,
        "cmd_mode": row.cmd_mode,
        "data": list(row.data),
        "source": row.source,
        "range_min": row.range_min,
        "range_max": row.range_max,
        "trigger": row.trigger,
        "delay_ms": row.delay_ms,
        "enc_format": row.enc_format,
        "enc_step": row.enc_step,
        "enc_output": row.enc_output,
        "invert": row.invert,
        "deadzone": list(row.deadzone),
        "enc_accel": row.enc_accel,
    }


def rows_state(rows):
    return {
        "inputs": rows.to_dict()["inputs"],
        "dirty": rows.dirty,
        "layout": rows.layout,
        "names": rows.names,
        "unreadable": [[i, e] for i, e in rows.unreadable],
        "warnings": list(rows.load_warnings),
    }


def result_of(call):
    try:
        out = call()
    except GremlinError as err:
        return {"error": str(err), "value": err.value}
    except OverflowError as err:
        return {"raised": str(err)}
    return {"ok": out}


# -- the rows ------------------------------------------------------------------------------

BUTTON = {"type": "button"}


def create_op(type_text, label, uid=None, input_id=None, **settings):
    return ["create", type_text, label, uid, input_id, settings]


ROW_SCENARIOS = {
    "create_basics": [
        create_op("button", "/fire"),
        create_op("button", "  /fire2  "),
        create_op("axis", "/throttle"),
        create_op("axis", "/slider", input_id=1),
        create_op("button", "/b5", input_id=5),
        create_op("button", "/b5b", input_id=5),
        create_op("button", "/fixed", uid="given"),
        create_op("button", "/fixed2", uid="given"),
        create_op("button", "/FIRE"),
        create_op("button", "/Ünï"),
        create_op("button", "/ünï"),
        create_op("button", "/straße"),
        create_op("button", "/STRASSE"),
        create_op("button", "/cmd", cmd_mode="data", data=["1", "2"]),
        create_op("button", "/cmd", cmd_mode="data", data=["1.0", "2"]),
        create_op("button", "/cmd", cmd_mode="data", data=["a"]),
        create_op("button", "/cmd", cmd_mode="data", data=["a"], source=1),
        create_op("button", "/cmd", cmd_mode="data", data=["nan"]),
        create_op("button", "/cmd", cmd_mode="data", data=["NaN"]),
        create_op("button", "/cmd", cmd_mode="data", data=[" 7 "]),
        create_op("button", "/cmd", cmd_mode="data", data=["7"]),
        create_op("button", "/pat/*"),
        create_op("button", "/pat/{a,b}"),
        ["by_number", "button", 1],
        ["by_number", "axis", 2],
        ["by_number", "button", 99],
        ["identifier_of_uid", "given"],
        ["identifier_of_uid", "nope"],
        ["by_uid", "given"],
    ],
    "create_refused": [
        create_op("hat", "/h"),
        create_op("key", "/k"),
        create_op("mouse", "/m"),
        create_op("button", ""),
        create_op("button", "   "),
        create_op("button", "no-slash"),
        create_op("button", "/has space"),
        create_op("button", "/has#hash"),
        create_op("button", "/bad[pattern"),
        create_op("button", "/bad{pattern"),
        create_op("button", "/x", bogus=1),
        create_op("button", "/x", bogus=1, other=2),
        create_op("button", "/x", mode="bogus"),
        create_op("button", "/x", mode=5),
        create_op("button", "/x", mode=["axis"]),
        create_op("button", "/x", mode="axis"),
        create_op("axis", "/x", mode="button"),
        create_op("axis", "/x", mode="encoder", enc_output="pulse_cw"),
        create_op("button", "/x", mode="encoder", enc_output="axis"),
        create_op("button", "/x", cmd_mode="bogus"),
        create_op("button", "/x", cmd_mode=None),
        create_op("button", "/x", data="abc"),
        create_op("button", "/x", data=5),
        create_op("button", "/x", data={"a": 1}),
        create_op("button", "/x", data=None),
        create_op("button", "/x2", data=[1, 2.5, None, True, [1], {"k": "v"}]),
        create_op("button", "/x", source=-1),
        create_op("button", "/x", source=1.0),
        create_op("button", "/x", source="1"),
        create_op("button", "/x", source=True),
        create_op("button", "/x", range_min=True),
        create_op("button", "/x", range_min="abc"),
        create_op("button", "/x", range_min="nan"),
        create_op("button", "/x", range_min="inf"),
        create_op("button", "/x", range_min="-Infinity"),
        create_op("button", "/x", range_min=None),
        create_op("button", "/x", range_min=[1]),
        create_op("button", "/x", range_max="1_0"),
        create_op("button", "/x", range_min=" 0.5 ", range_max="2"),
        create_op("button", "/x", range_min=2, range_max=2.0),
        create_op("button", "/x", range_min=1e300, range_max=-1e300),
        create_op("button", "/x", trigger=1),
        create_op("button", "/x", trigger="yes"),
        create_op("button", "/x", trigger=False),
        create_op("button", "/x", delay_ms=-1),
        create_op("button", "/x", delay_ms=10001),
        create_op("button", "/x", delay_ms=10000),
        create_op("button", "/x", delay_ms=1.5),
        create_op("button", "/x", delay_ms="5"),
        create_op("button", "/x", delay_ms=True),
        create_op("button", "/x", enc_format="bogus"),
        create_op("button", "/x", enc_format=None),
        create_op("button", "/x", enc_output="bogus"),
        create_op("button", "/x", enc_accel="bogus"),
        create_op("button", "/x", enc_accel="HIGH"),
        create_op("button", "/x", enc_step=0),
        create_op("button", "/x", enc_step=2.5),
        create_op("button", "/x", enc_step="abc"),
        create_op("button", "/x", enc_step="3"),
        create_op("button", "/x", enc_step="nan"),
        create_op("button", "/x", enc_step=True),
        create_op("button", "/x", enc_step=None),
        create_op("button", "/x", enc_step=2),
        create_op("button", "/x", invert=1),
        create_op("button", "/x", invert="no"),
        create_op("button", "/x", deadzone=0.1),
        create_op("button", "/x", deadzone="ab"),
        create_op("button", "/x", deadzone=[0.1]),
        create_op("button", "/x", deadzone=[0.1, 0.2, 0.3]),
        create_op("button", "/x", deadzone=[True, 0.2]),
        create_op("button", "/x", deadzone=["a", 0.2]),
        create_op("button", "/x", deadzone=["nan", 0.2]),
        create_op("button", "/x", deadzone=[0.1, 0.2]),
        create_op("button", "/x", deadzone=[-0.1, 0.2]),
        create_op("button", "/x", deadzone=[-1.0, 0.2]),
        create_op("button", "/x", deadzone=[-0.5, 1.0]),
        create_op("button", "/x", deadzone=["-0.5", "0.5"]),
        create_op("button", "/x", deadzone=None),
        create_op("axis", "/y", invert=True, deadzone=[-0.25, 0.25], mode="axis"),
        create_op("button", "/ok-all", mode="change", cmd_mode="data", data=["x"],
                  source=3, range_min=-1, range_max=1, trigger=True, delay_ms=100,
                  enc_format="signed", enc_step=0.5, enc_output="pulse_ccw",
                  enc_accel="high"),
        create_op("axis", "/enc-axis", mode="encoder", enc_output="axis"),
        create_op("button", "/enc-pulse", mode="encoder", enc_output="pulse_cw"),
    ],
    "update_and_delete": [
        create_op("button", "/a"),
        create_op("button", "/b"),
        create_op("axis", "/c"),
        create_op("axis", "/d"),
        ["mark_saved"],
        ["update", U(1), {}],
        ["update", U(1), {"mode": "button"}],
        ["update", U(1), {"mode": "axis"}],
        ["update", U(1), {"mode": "button"}],
        ["update", U(2), {"mode": "encoder", "enc_output": "axis"}],
        ["update", U(2), {"enc_output": "pulse_cw"}],
        ["update", U(3), {"mode": "change"}],
        ["update", U(3), {"mode": "encoder", "enc_output": "pulse_ccw"}],
        ["update", U(4), {"range_min": 1, "range_max": 1}],
        ["update", U(4), {"range_min": 0.25}],
        ["update", U(4), {"unknown": 1}],
        ["update", U(4), {"mode": "bogus"}],
        ["update", U(4), {"cmd_mode": "data", "data": ["1"]}],
        ["update", U(1), {"cmd_mode": "data", "data": ["1"]}],
        ["update", "nope", {"mode": "button"}],
        ["mark_saved"],
        ["set_label", U(1), "/a"],
        ["set_label", U(1), " /a "],
        ["set_label", U(1), "/b"],
        ["set_label", U(1), "/A2"],
        ["set_label", U(1), ""],
        ["set_label", U(1), "nope"],
        ["set_label", "nope", "/z"],
        ["delete", U(3)],
        ["delete", U(3)],
        ["delete", "nope"],
        create_op("axis", "/e"),
        create_op("button", "/f"),
        ["delete", U(1)],
        ["delete", U(2)],
        ["delete", U(4)],
        create_op("button", "/again"),
        ["reset"],
        ["reset"],
    ],
    "layout_and_dirty": [
        ["mark_saved"],
        ["set_layout", {}, {}],
        ["set_layout", {"groups": ["G"], "order": ["osc:x"], "group_of": {}}, {}],
        ["mark_saved"],
        ["set_layout", {"groups": ["G"], "order": ["osc:x"], "group_of": {}}, {}],
        ["set_layout", {"groups": ["G"], "order": ["osc:x"], "group_of": {}}, {"osc:x": "Name"}],
        ["mark_saved"],
        ["set_layout", {"order": ["osc:x"], "groups": ["G"], "group_of": {}}, {"osc:x": "Name"}],
        ["mark_dirty"],
        ["mark_saved"],
        ["reset"],
        ["mark_saved"],
        create_op("button", "/a"),
        ["reset"],
    ],
}

LONG = "/" + "x" * 90
LOAD_SCENARIOS = {
    "load_types_and_ids": [
        ["load", [
            {"uid": "a", "type": "axis", "id": 2, "label": "/a"},
            {"uid": "b", "type": "AXIS", "label": "/b"},
            {"uid": "c", "type": " button ", "label": "/c"},
            {"uid": "d", "type": "nope", "label": "/d"},
            {"uid": "e", "type": 5, "label": "/e"},
            {"uid": "f", "type": None, "label": "/f"},
            {"uid": "g", "type": True, "label": "/g"},
            {"uid": "h", "type": ["button"], "label": "/h"},
            {"uid": "i", "type": "hat", "label": "/i"},
            {"uid": "j", "type": "key", "label": "/j"},
            {"uid": "k", "type": 5, "mode": "axis", "label": "/k"},
            {"uid": "l", "type": "hat", "mode": "button", "label": "/l"},
            {"uid": "m", "label": "/m", "id": "7"},
            {"uid": "n", "label": "/n", "id": " 8 "},
            {"uid": "o", "label": "/o", "id": "x"},
            {"uid": "p", "label": "/p", "id": 1.9},
            {"uid": "q", "label": "/q", "id": [1]},
            {"uid": "r", "label": "/r", "id": {}},
            {"uid": "s", "label": "/s", "id": True},
            {"uid": "t", "label": "/t", "id": None},
            {"uid": "u", "label": "/u", "id": "7_0"},
            {"uid": "v", "label": "/v", "id": -3},
            {"uid": "w", "label": "/w", "id": 0},
            {"uid": "x", "label": "/x", "id": "1e3"},
            {"uid": "y", "label": "/y", "id": float("nan")},
            {"uid": "z", "label": "/z", "id": "٣"},
        ], False],
        ["load", [{"label": "/inf", "id": float("inf")}, {"label": "/after"}], False],
    ],
    "load_entries_and_labels": [
        ["load", [
            "text", 5, 5.5, None, True, [1], [],
            {}, {"label": "/empty-ok"},
            {"label": 5}, {"label": None}, {"label": ["/a"]}, {"label": {"a": 1}},
            {"label": True}, {"label": 1.5},
            {"label": ""}, {"label": "  "}, {"label": "nope"}, {"label": "/has space"},
            {"label": " /trimmed "},
            {"uid": 5, "label": "/n5"}, {"uid": 5.0, "label": "/n5b"},
            {"uid": 0, "label": "/zero"}, {"uid": "", "label": "/emptyuid"},
            {"uid": True, "label": "/true"}, {"uid": 1, "label": "/one"},
            {"uid": [1], "label": "/listuid"}, {"uid": [1], "label": "/listuid2"},
            {"uid": {"a": 1}, "label": "/dictuid"}, {"uid": None, "label": "/nulluid"},
            {"uid": "dup", "label": "/dup1"}, {"uid": "dup", "label": "/dup2"},
            {"label": LONG}, {"label": LONG, "mode": "bogus"},
            {"label": "/short", "mode": "bogus"},
            {"label": "/nested", "data": [[1, [2, {"a": "it's"}]]], "cmd_mode": "data"},
            {"label": "/x"}, {"label": "/X"}, {"label": "/x", "cmd_mode": "data"},
        ], False],
        ["load", [{"label": "/again"}], True],
        ["load", [{"label": "/again2"}, {"label": "bad"}], True],
        ["load", [{"label": "/again3"}, {"label": "bad2"}], False],
        ["load", [], False],
    ],
    "load_settings": [
        ["load", [
            {"label": "/a", "mode": "bogus"},
            {"label": "/b", "mode": "axis", "range_min": 1, "range_max": 1},
            {"label": "/c", "mode": "encoder", "enc_output": "axis"},
            {"label": "/d", "mode": "encoder", "enc_output": "pulse_cw", "enc_accel": "low"},
            {"label": "/e", "mode": "encoder", "enc_output": "bogus"},
            {"label": "/f", "enc_output": "pulse_cw"},
            {"label": "/g", "cmd_mode": "data", "data": [1, 2.0, "3", None, True]},
            {"label": "/h", "data": "abc"},
            {"label": "/i", "deadzone": [-0.2, 0.2], "invert": True},
            {"label": "/j", "deadzone": [0.2, 0.2]},
            {"label": "/k", "delay_ms": 20000},
            {"label": "/l", "delay_ms": None, "trigger": None},
            {"label": "/m", "range_min": "0.5", "range_max": "1e1"},
            {"label": "/n", "source": 2, "enc_step": "0.5"},
            {"label": "/o", "source": -2},
            {"label": "/p", "extra": 1, "unknown": 2},
            {"label": "/q", "type": "axis", "mode": "button"},
            {"label": "/r", "type": "axis"},
            {"label": "/s", "type": "axis", "range_min": 2, "range_max": 1},
        ], False],
    ],
    "load_not_a_list": [
        ["load_raw", {"inputs": {"a": 1}}, False],
        ["load_raw", {"inputs": "text"}, False],
        ["load_raw", {"inputs": 5}, False],
        ["load_raw", {"inputs": None}, False],
        ["load_raw", {}, False],
        ["load_raw", None, False],
        ["load_raw", {"inputs": [{"label": "/a"}]}, False],
    ],
}


def run_row_scenario(name, ops):
    counter[0] = 0
    rows = OscRows()
    out = []
    for op in ops:
        take_logs()
        name_ = op[0]
        res = None
        if name_ == "create":
            _, t, label, uid, input_id, settings = op
            res = result_of(
                lambda: row_json(
                    rows.create(kind(t), label, uid=uid, input_id=input_id, **settings)
                )
            )
        elif name_ == "update":
            res = result_of(lambda: row_json(rows.update(op[1], **op[2])))
        elif name_ == "set_label":
            res = result_of(lambda: rows.set_label(op[1], op[2]))
        elif name_ == "delete":
            res = result_of(lambda: rows.delete(op[1]))
        elif name_ == "set_layout":
            rows.set_layout(op[1], op[2])
        elif name_ == "mark_dirty":
            rows.mark_dirty()
        elif name_ == "mark_saved":
            rows.mark_saved()
        elif name_ == "reset":
            rows.reset()
        elif name_ == "load":
            res = result_of(lambda: rows.load_dict({"inputs": op[1]}, keep_unreadable=op[2]))
        elif name_ == "load_raw":
            res = result_of(lambda: rows.load_dict(op[1], keep_unreadable=op[2]))
        elif name_ == "by_number":
            row = rows.by_number(kind(op[1]), op[2])
            res = {"ok": row.uid if row else None}
        elif name_ == "identifier_of_uid":
            ident = rows.identifier_of_uid(op[1])
            res = {"ok": None if ident is None else [InputType.to_string(ident.type), ident.id]}
        elif name_ == "by_uid":
            row = rows.by_uid(op[1])
            res = {"ok": row.label if row else None}
        else:
            raise SystemExit(f"unknown op {name_}")
        out.append({"op": op, "result": res, "state": rows_state(rows), "logs": take_logs()})
    return out


# -- the model's pure functions ---------------------------------------------------------------

NORMALIZE_CASES = [
    {},
    {"mode": "Axis"}, {"mode": " AXIS "}, {"mode": ""}, {"mode": None}, {"mode": 5},
    {"mode": "bogus"}, {"mode": "Encoder"}, {"mode": ["axis"]},
    {"cmd_mode": "data"}, {"cmd_mode": "DATA"}, {"cmd_mode": " data"}, {"cmd_mode": None},
    {"cmd_mode": ""}, {"cmd_mode": 5},
    {"data": None}, {"data": "1, 2,,3 , "}, {"data": ""}, {"data": [1, 2.5, "x", None, True]},
    {"data": ["a", "b"]}, {"data": []},
    {"source": 3}, {"source": -3}, {"source": "4"}, {"source": "x"}, {"source": None},
    {"source": 2.9}, {"source": True}, {"source": [1]}, {"source": ""},
    {"range_min": 0.5}, {"range_min": "0.5"}, {"range_min": "x"}, {"range_min": None},
    {"range_min": True}, {"range_min": "nan"}, {"range_min": "inf"}, {"range_min": ""},
    {"range_max": 2}, {"range_max": "x"}, {"range_max": None}, {"range_max": False},
    {"trigger": None}, {"trigger": ""}, {"trigger": True}, {"trigger": False},
    {"trigger": 0}, {"trigger": 1}, {"trigger": "no"}, {"trigger": "0"},
    {"delay_ms": None}, {"delay_ms": ""}, {"delay_ms": 50}, {"delay_ms": -5},
    {"delay_ms": "75"}, {"delay_ms": "x"}, {"delay_ms": 2.7}, {"delay_ms": True},
    {"delay_ms": [1]},
    {"enc_format": "Signed"}, {"enc_format": " direction "}, {"enc_format": "x"},
    {"enc_format": None}, {"enc_format": 5},
    {"enc_step": 0.1}, {"enc_step": 0}, {"enc_step": -1}, {"enc_step": "x"},
    {"enc_step": "0.2"}, {"enc_step": None}, {"enc_step": "nan"}, {"enc_step": 50},
    {"enc_output": "Pulse_CW"}, {"enc_output": "x"}, {"enc_output": None},
    {"enc_accel": "HIGH"}, {"enc_accel": " low "}, {"enc_accel": "x"}, {"enc_accel": None},
    {"invert": True}, {"invert": 0}, {"invert": "x"}, {"invert": None}, {"invert": ""},
    {"deadzone_low": -0.2}, {"deadzone_high": "0.3"}, {"deadzone_low": "x"},
    {"deadzone_low": None, "deadzone_high": True},
    {"mode": "axis", "deadzone_low": -0.1, "deadzone_high": 0.1, "invert": True},
    {"unknown": 1, "address": "/a"},
]
ROW_FIELDS_CASES = [
    [{}, [0.0, 0.0]],
    [{"mode": "axis"}, [-0.1, 0.1]],
    [{"deadzone_low": -0.3}, [-0.1, 0.1]],
    [{"deadzone_high": 0.3}, [-0.1, 0.1]],
    [{"deadzone_low": -0.3, "deadzone_high": 0.4, "invert": True}, [0.0, 0.0]],
    [{"invert": True, "deadzone_high": 0.4, "mode": "axis"}, [-0.5, 0.5]],
]
DEADZONE_CASES = [
    [0, 0], [-0.5, 0.5], [-0.99, 0.99], [-1, 0], [0, 1], [0.1, 0.5], [-0.5, -0.1],
    [-0.99, 1], [-1.5, 0.5], [float("nan"), 0], [0, float("nan")], [-0.2, 0.995],
    [-0.9900001, 0], [0, 0.9900001],
]
IMPORT_LINES = [
    "/a", "/a A", "/a, A", "/a,A", "/a ,A", " /a   ,  A  ", "/a\tA", "/a b", "/a BNP",
    "/a bnp", "/a B", "/a C", "/a E", "/a e", "/a X", "/a x y", "/a ,, A", "/a , ,A",
    "/a,", "/a ,", "/a , ", "/a,,", "/a,,,B", "/ab,cd", "/", "/ ", "/,", "a", "",
    "   ", "# comment", "/a;b", "/Ünï E", "/a A", "/a , C",
    "/pat/* A", "/a/b/c, A", "/a  ,  ,  ,  C  ,  ", "/a,A,B",
]
FMT_CASES = [
    0, 0.0, -0.0, 1, 1.0, -1.0, 0.5, 0.25, 0.1, 0.05, 123456, 1234567, 12345678.9,
    999999.5, 999999, 100000, 0.0001, 0.00001, 0.000123456789, 1e-5, 1.5e-7, 1e16,
    1e300, 123.456789, 3.14159265, -2.5, -1234567.0, 0.3, 1 / 3, 2 / 3, 100.0, 1e6, 1e5,
    5e-5, 0.00012345, 9.999995, 9.9999995, 99999.95, 0.1 + 0.2,
]


def make_row(**kw):
    rows = OscRows()
    base = {"mode": "button"}
    base.update(kw)
    return rows.create(
        osc_rows_mod.type_of_mode(base["mode"], base.get("enc_output", "axis")),
        "/addr",
        **base,
    )


ACTION_ROWS = [
    {"mode": "button"},
    {"mode": "button", "trigger": True},
    {"mode": "button", "trigger": False},
    {"mode": "change"},
    {"mode": "change", "trigger": True},
    {"mode": "axis"},
    {"mode": "axis", "range_min": -1, "range_max": 1},
    {"mode": "axis", "range_min": 0.25, "range_max": 1234567},
    {"mode": "axis", "range_min": 1e-5, "range_max": 100000},
    {"mode": "encoder", "enc_format": "auto"},
    {"mode": "encoder", "enc_format": "signed"},
    {"mode": "encoder", "enc_format": "direction", "enc_output": "pulse_cw"},
    {"mode": "button", "cmd_mode": "data", "data": ["1", "x"]},
    {"mode": "button", "cmd_mode": "data", "data": []},
    {"mode": "axis", "cmd_mode": "data", "data": ["7"]},
]


def settings_part():
    out = {}
    out["normalize"] = [[c, odm.normalize_settings(c)] for c in NORMALIZE_CASES]
    out["deadzone_error"] = [[c, odm.deadzone_error(*c)] for c in DEADZONE_CASES]
    out["row_fields"] = [
        [fields, current, {k: (list(v) if isinstance(v, tuple) else v)
                           for k, v in odm.row_fields(fields, tuple(current)).items()}]
        for fields, current in ROW_FIELDS_CASES
    ]
    parsed = []
    for line in IMPORT_LINES:
        got = odm.parse_import_line(line)
        parsed.append([line, None if got is None else [got[0], got[1], got[2]]])
    out["parse_import_line"] = parsed
    out["fmt_g"] = [[v, odm._fmt(v)] for v in FMT_CASES]
    actions = []
    for spec in ACTION_ROWS:
        row = make_row(**spec)
        actions.append(
            [
                spec,
                odm.companion_actions(row),
                odm.companion_actions(row, "/other"),
                odm.companion_actions(row, ""),
            ]
        )
    out["companion_actions"] = actions
    return out


# -- the model over the shared rows -----------------------------------------------------------


class Notices:
    """The signals the model's edits make, in the order they came."""

    def __init__(self, model):
        self.seen = []
        signal.oscDeviceModified.connect(lambda: self.seen.append(["oscDeviceModified"]))
        signal.oscDeviceReloaded.connect(lambda: self.seen.append(["oscDeviceReloaded"]))
        signal.oscServerSettingsChanged.connect(
            lambda: self.seen.append(["oscServerSettingsChanged"])
        )
        signal.oscFeedbackChanged.connect(lambda: self.seen.append(["oscFeedbackChanged"]))
        signal.showError.connect(lambda a, b: self.seen.append(["showError", a, b]))
        signal.showNotification.connect(lambda a, b: self.seen.append(["showNotification", a, b]))
        if model is not None:
            model.inputAdded.connect(lambda uid: self.seen.append(["inputAdded", uid]))

    def take(self):
        out = list(self.seen)
        self.seen.clear()
        return out


def fresh_rows(entries=None):
    counter[0] = 0
    OscDevice().rows = OscRows()
    if entries:
        OscDevice().rows.load_dict({"inputs": entries})
    return OscDevice().rows


class FakeProfile:
    def __init__(self, actions_on):
        self.inputs = {
            OSC_DEVICE_UUID: [
                types.SimpleNamespace(
                    input_type=kind(t), input_id=i, action_sequences=[object()]
                )
                for t, i in actions_on
            ]
        }


MODEL_SCENARIOS = {
    "adds": {
        "rows": [],
        "ops": [
            ["add_input", {"address": "/a"}],
            ["add_input", {"address": "/a"}],
            ["add_input", {"address": " /A "}],
            ["add_input", {"address": "/axis", "mode": "axis", "invert": True,
                           "deadzone_low": -0.2, "deadzone_high": 0.3}],
            ["add_input", {"address": "/axis2", "mode": "axis", "deadzone_low": -1.5}],
            ["add_input", {"address": "/axis3", "mode": "axis", "deadzone_high": 1.5}],
            ["add_input", {"address": "/btn", "invert": True, "deadzone_low": -0.2}],
            ["add_input", {"address": "/enc", "mode": "encoder"}],
            ["add_input", {"address": "/enc2", "mode": "encoder", "enc_output": "pulse_cw",
                           "invert": True, "deadzone_low": -0.5}],
            ["add_input", {"address": "/enc3", "mode": "Encoder", "enc_output": "Axis",
                           "enc_step": 0.2, "enc_accel": "HIGH", "enc_format": "signed"}],
            ["add_input", {"address": ""}],
            ["add_input", {}],
            ["add_input", {"address": None}],
            ["add_input", {"address": "nope"}],
            ["add_input", {"address": "/has space"}],
            ["add_input", {"address": "/x*"}],
            ["add_input", {"address": "/x*y", "cmd_mode": "data", "data": "1,2"}],
            ["add_input", {"address": "/x*y", "cmd_mode": "data", "data": ["1", "2"]}],
            ["add_input", {"address": "/x*y", "cmd_mode": "data", "data": ["1.0", "2"]}],
            ["add_input", {"address": "/delay", "delay_ms": 20000}],
            ["add_input", {"address": "/delay2", "delay_ms": 500, "trigger": True}],
            ["add_input", {"address": "/range", "mode": "axis", "range_min": 1, "range_max": 1}],
            ["add_input", {"address": "/range2", "mode": "axis", "range_min": "x",
                           "range_max": "y"}],
            ["add_input", {"address": "/nanrange", "mode": "axis", "range_min": "nan"}],
            ["add_input", {"address": "/step", "mode": "encoder", "enc_step": 5}],
            ["add_input", {"address": "/step2", "mode": "encoder", "enc_step": -5}],
            ["add_input", {"address": "/step3", "mode": "encoder", "enc_step": "nan"}],
        ],
    },
    "import": {
        "rows": [{"label": "/exists"}],
        "ops": [
            ["import_text", "/a\n/b A\n/c, C\n/d BNP\n/e E\n/f X\nnope\n\n   \n/exists\n/a\n"],
            ["import_text", ""],
            ["import_text", "nothing here"],
            ["import_text", "/x\r\n/y\r/z /w\x0b/v\x0c/u\x85/t"],
            ["import_text", "/e1 E\n/e2 e\n/e3 ,E"],
            ["import_text", "/p*\n/p*\n/q{a,b} A\n/r[ A"],
            ["import_text", "/ä B\n/Ä B"],
            ["import_text", "\n\n/z1\n\n/z2\n"],
        ],
    },
    "update_settings": {
        "rows": [
            {"uid": "r1", "label": "/one"},
            {"uid": "r2", "label": "/two", "type": "axis"},
            {"uid": "r3", "label": "/three", "cmd_mode": "data", "data": ["1"]},
            {"uid": "r4", "label": "/four", "mode": "axis", "deadzone": [-0.1, 0.1],
             "invert": True},
        ],
        "actions_on": [["button", 1]],
        "ops": [
            ["update_settings", "r1", {}],
            ["update_settings", "r1", {"address": "/one2"}],
            ["update_settings", "r1", {"address": "/two"}],
            ["update_settings", "r1", {"address": ""}],
            ["update_settings", "r1", {"address": None}],
            ["update_settings", "r1", {"address": "bad"}],
            ["update_settings", "r1", {"mode": "axis"}],
            ["update_settings", "r3", {"mode": "axis"}],
            ["update_settings", "r3", {"mode": "encoder", "enc_output": "pulse_cw"}],
            ["update_settings", "r2", {"mode": "button"}],
            ["update_settings", "r2", {"mode": "encoder", "enc_output": "axis"}],
            ["update_settings", "r2", {"invert": True, "deadzone_low": -0.3}],
            ["update_settings", "r2", {"deadzone_low": -2.0}],
            ["update_settings", "r2", {"deadzone_high": 2.0}],
            ["update_settings", "r4", {"deadzone_high": 0.4}],
            ["update_settings", "r4", {"invert": False}],
            ["update_settings", "r4", {"mode": "encoder", "enc_output": "pulse_cw",
                                       "invert": True, "deadzone_low": -5}],
            ["update_settings", "r1", {"range_min": 1, "range_max": 1}],
            ["update_settings", "r1", {"delay_ms": 20000}],
            ["update_settings", "r1", {"delay_ms": 20}],
            ["update_settings", "r1", {"cmd_mode": "data", "data": "1"}],
            ["update_settings", "r3", {"data": "1,2"}],
            ["update_settings", "r3", {"cmd_mode": "message"}],
            ["update_settings", "r1", {"cmd_mode": "data", "data": ["1"]}],
            ["update_settings", "nope", {"mode": "axis"}],
            ["update_settings", "r2", {"source": 3, "enc_accel": "low", "trigger": True}],
            ["update_settings", "r2", {"source": 3}],
        ],
    },
    "slots": {
        "rows": [{"uid": "r1", "label": "/one"}],
        "ops": [
            ["createConfiguredInput", {"address": "/a", "mode": "axis"}],
            ["createConfiguredInput", {"address": "/a", "mode": "axis"}],
            ["createConfiguredInput", {"address": ""}],
            ["createConfiguredInput", {"address": "bad"}],
            ["createConfiguredInput", {"address": "/one"}],
            ["createConfiguredInput", {"address": "/b", "mode": "axis", "range_min": 1,
                                       "range_max": 1}],
            ["createMappedInput", "button", ""],
            ["createMappedInput", "button", ""],
            ["createMappedInput", "axis", ""],
            ["createMappedInput", "axis", "  "],
            ["createMappedInput", "button", "/named"],
            ["createMappedInput", "button", "/named"],
            ["createMappedInput", "AXIS", "/named2"],
            ["createMappedInput", "hat", ""],
            ["createMappedInput", "nope", ""],
            ["importInputs", "/i1\n/i2 A"],
            ["importInputs", "/i3"],
            ["importInputs", "/i3"],
            ["importInputs", ""],
            ["importInputs", "junk\n/i4 Z"],
        ],
    },
    "companion": {
        "rows": [
            {"uid": "c1", "label": "/btn"},
            {"uid": "c2", "label": "/ax", "mode": "axis", "range_min": -1, "range_max": 1},
            {"uid": "c3", "label": "/pat/*"},
            {"uid": "c4", "label": "/enc", "mode": "encoder", "enc_format": "signed"},
            {"uid": "c5", "label": "/dat", "cmd_mode": "data", "data": ["a", "2"]},
        ],
        "traffic": [
            {"direction": "in", "address": "/pat/one"},
            {"direction": "out", "address": "/pat/out"},
            {"direction": "in", "address": "/PAT/ONE"},
            {"direction": "in", "address": "/pat/two"},
            {"direction": "in", "address": "/btn"},
            {"direction": "in", "address": ""},
            {"direction": "in"},
            {"direction": "in", "address": "/BTN"},
        ],
        "pc": ["127.0.0.1", "0.0.0.0", "192.168.1.7", "10.0.0.2"],
        "servers": [
            {"host": "", "port": 8001},
            {"host": "10.1.1.1", "port": 9000},
            {"host": "0.0.0.0", "port": 8001},
            {"host": "localhost", "port": 7},
            {"host": None},
        ],
        "ops": [
            ["companion_text", "c1"], ["companion_text", "c2"], ["companion_text", "c3"],
            ["companion_text", "c4"], ["companion_text", "c5"],
            ["seen_addresses"],
            ["seen_matching", "/pat/*"], ["seen_matching", "/btn"], ["seen_matching", "/BTN"],
            ["seen_matching", "/pat/{one,two}"], ["seen_matching", "/nothing"],
            ["seen_matching", ""], ["seen_matching", "bad"], ["seen_matching", "/pat/?ne"],
            ["seen_matching", "/pat/[ot]*"],
        ],
    },
}


def run_model_scenario(name, sc):
    rows = fresh_rows(sc.get("rows"))
    odm._EDIT["serial"] = 0
    odm._EDIT["label"] = ""
    model = odm.OscDeviceManagementModel()
    notices = Notices(model)
    shared_state.current_profile = FakeProfile(sc.get("actions_on", []))
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        traces.append([area, text, bool(kw.get("blocked")), bool(kw.get("warning"))])
        return real_trace(area, text, *a, **kw)

    out = {"input": sc, "before": rows_state(rows), "ops": []}
    traffic = sc.get("traffic", [])
    servers = sc.get("servers") or [{"host": "", "port": 8001}]
    server = [servers[0]]

    def record(op, result):
        out["ops"].append(
            {
                "op": op,
                "result": result,
                "state": rows_state(OscDevice().rows),
                "notices": notices.take(),
                "edit": list(odm.last_edit()),
                "traces": list(traces),
                "logs": take_logs(),
            }
        )
        traces.clear()

    def view(row):
        return None if row is None else row_json(row)

    with (
        mock.patch.object(osc_rows_mod.uuid, "uuid4", fake_uuid4),
        mock.patch.object(trace, "osc", spy),
        mock.patch("gremlin.osc_traffic.recent", lambda: traffic),
        mock.patch("gremlin.osc.local_ipv4_addresses", lambda: sc.get("pc", [])),
        mock.patch.object(odf, "read_server", lambda: server[0]),
    ):
        take_logs()
        notices.take()
        trace_start = list(traces)
        traces.clear()
        # The edit note starts at 0 for each scenario's first op in the Rust replay.
        out["edit_start"] = list(odm.last_edit())
        for op in sc["ops"]:
            kind_ = op[0]
            if kind_ == "add_input":
                row, error = odm.add_input(op[1])
                record(op, {"row": view(row), "error": error})
            elif kind_ == "import_text":
                added, text = odm.import_text(op[1])
                record(op, {"added": [view(r) for r in added], "text": text})
            elif kind_ == "update_settings":
                record(op, {"error": odm.update_settings(op[1], op[2])})
            elif kind_ == "createConfiguredInput":
                record(op, {"ok": model.createConfiguredInput(op[1])})
            elif kind_ == "createMappedInput":
                try:
                    model.createMappedInput(op[1], op[2])
                    record(op, {"ok": True})
                except GremlinError as err:
                    record(op, {"error": str(err), "value": err.value})
            elif kind_ == "importInputs":
                record(op, {"text": model.importInputs(op[1])})
            elif kind_ == "companion_text":
                outs = []
                for srv in servers:
                    server[0] = srv
                    outs.append(odm.companion_text(OscDevice().rows.by_uid(op[1])))
                server[0] = servers[0]
                record(op, {"texts": outs})
            elif kind_ == "seen_addresses":
                record(op, {"list": odm.seen_addresses()})
            elif kind_ == "seen_matching":
                record(op, {"list": odm.seen_matching(op[1])})
            else:
                raise SystemExit(f"unknown model op {kind_}")
    shared_state.current_profile = None
    return out


# -- the file ------------------------------------------------------------------------------

def write_file_doc(doc):
    path = odf.path()
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def read_file_doc():
    path = odf.path()
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


FILE_SCENARIOS = {
    "missing_then_save": {
        "file": None,
        "ops": [
            ["load"],
            ["create", "button", "/a", {}],
            ["create", "axis", "/b", {"range_min": -1, "range_max": 1}],
            ["set_layout", {"groups": ["G"], "order": ["osc:x"], "group_of": {}},
             {"osc:x": "My name"}],
            ["save", "t"],
            ["save_if_dirty", "t"],
            ["load"],
            ["save_if_dirty", "t"],
            ["create", "button", "/c", {}],
            ["save_if_dirty", "t"],
        ],
    },
    "unreadable_kept": {
        "file": {
            "device": "OSC",
            "server": {"port": "abc", "allow_senders": ["1.2.3.4", "nope"]},
            "inputs": [
                {"uid": "a", "type": "button", "label": "/a"},
                {"uid": "b", "label": "bad address"},
                {"uid": "c", "type": "axis", "label": "/c", "range_min": 1, "range_max": 1},
                "junk",
                {"uid": "d", "label": "/d"},
            ],
            "layout": {"groups": [" G ", "G", ""], "order": ["osc:a", "osc:a"],
                       "group_of": {"osc:a": "G", "osc:b": "Z"}},
            "claim": {"friendly": {"osc:a": "Alpha"}},
        },
        "ops": [
            ["load"],
            ["create", "button", "/e", {}],
            ["delete", "a"],
            ["save", "t"],
            ["load"],
            ["load"],
        ],
    },
    "reload_after_replace": {
        "file": {"inputs": [{"uid": "a", "label": "/a"}]},
        "ops": [
            ["load"],
            ["create", "button", "/local", {}],
            ["replace", {"inputs": [{"uid": "n1", "label": "/n1"}, {"label": "no"}],
                         "server": {"port": 9100}}],
            ["replace", {"inputs": []}],
            ["replace_other_file"],
            ["save_if_dirty", "t"],
        ],
    },
}


def run_file_scenario(name, sc):
    rows = fresh_rows()
    notices = Notices(None)
    odf_path = odf.path()
    if odf_path.exists():
        odf_path.unlink()
    if sc["file"] is not None:
        write_file_doc(sc["file"])
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        traces.append([area, text, bool(kw.get("warning"))])
        return real_trace(area, text, *a, **kw)

    out = {"input": sc, "ops": []}

    def record(op, result):
        out["ops"].append(
            {
                "op": op,
                "result": result,
                "state": rows_state(OscDevice().rows),
                "file": read_file_doc(),
                "notices": notices.take(),
                "traces": list(traces),
                "logs": take_logs(),
            }
        )
        traces.clear()

    with (
        mock.patch.object(osc_rows_mod.uuid, "uuid4", fake_uuid4),
        mock.patch.object(trace, "osc", spy),
    ):
        take_logs()
        notices.take()
        traces.clear()
        for op in sc["ops"]:
            kind_ = op[0]
            rows = OscDevice().rows
            if kind_ == "load":
                record(op, {"server": odf.load()})
            elif kind_ == "create":
                row = rows.create(kind(op[1]), op[2], uid="u" + op[2], **op[3])
                record(op, {"uid": row.uid})
            elif kind_ == "delete":
                rows.delete(op[1])
                record(op, {})
            elif kind_ == "set_layout":
                rows.set_layout(op[1], op[2])
                record(op, {})
            elif kind_ == "save":
                record(op, {"ok": odf.save(who=op[1])})
            elif kind_ == "save_if_dirty":
                record(op, {"ok": odf.save_if_dirty(who=op[1])})
            elif kind_ == "replace":
                write_file_doc(op[1])
                store._reload_osc(odf.path())
                record(op, {})
            elif kind_ == "replace_other_file":
                other = tmp / "other" / "module.json"
                other.parent.mkdir(parents=True, exist_ok=True)
                other.write_text("{}", encoding="utf-8")
                store._reload_osc(other)
                record(op, {})
            else:
                raise SystemExit(f"unknown file op {kind_}")
    return out


def main():
    result = {"rows": {}, "settings": {}, "model": {}, "files": {}}
    with mock.patch.object(osc_rows_mod.uuid, "uuid4", fake_uuid4):
        for name, ops in {**ROW_SCENARIOS, **LOAD_SCENARIOS}.items():
            result["rows"][name] = run_row_scenario(name, ops)
        result["settings"] = settings_part()
        for name, sc in MODEL_SCENARIOS.items():
            result["model"][name] = run_model_scenario(name, sc)
        for name, sc in FILE_SCENARIOS.items():
            result["files"][name] = run_file_scenario(name, sc)
    OUT.write_text(
        json.dumps(result, indent=1, ensure_ascii=False, sort_keys=False) + "\n",
        encoding="utf-8",
    )
    print("wrote", OUT)


main()

sys.stdout.flush()
os._exit(0)
