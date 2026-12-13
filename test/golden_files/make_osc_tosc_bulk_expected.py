# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust TouchOSC import and Bulk capture tests (OSC-GAPS).

python test/golden_files/make_osc_tosc_bulk_expected.py <repo root> test/golden_files/osc_tosc_bulk_expected.json
(run with a temporary USERPROFILE; it sets one itself; never the program, only the frozen
modules' own functions, with the keyboard and mouse hooks off).

Three parts, replayed by native/crates/core/src/osc_tosc/tests.rs,
osc_device_model/tests.rs and osc_bulk/tests.rs:

  tosc     gremlin/osc_tosc.py `parse` over generated .tosc files (zlib-compressed XML): the
           file's bytes (base64), then the rows and skipped notes, or the refusal.
  import   osc_device_model `touchosc_preview` / `import_touchosc` / the slots over the shared
           rows: the answers, the rows after, the notices, the edit note, the Setup trace
           lines and the log lines.
  bulk     gremlin/ui/osc_bulk.py `start_bulk` / `on_bulk_learned` over the shared rows with a
           clock the script moves: after each message the rows, the skipped count, what
           commandCaptured said, the notices, the Setup trace lines and the log lines.
"""

import base64
import json
import logging
import os
import pathlib
import sys
import tempfile
import types
import zlib
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-tosc-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

_hooks.enabled = False

from gremlin import clock, osc_rows as osc_rows_mod, osc_tosc, shared_state, trace  # noqa: E402
from gremlin.error import GremlinError  # noqa: E402
from gremlin.osc import OscDevice  # noqa: E402
from gremlin.osc_rows import OscRows  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
try:
    from gremlin.ui import osc_bulk  # noqa: E402
except ImportError:  # the frozen tree (23a1a322) has it as gremlin/osc_bulk.py
    from gremlin import osc_bulk  # noqa: E402
from gremlin.ui import osc_device_model as odm  # noqa: E402

DIR = tmp / "files"
DIR.mkdir()

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


def scrub(text):
    """The temporary folder as <DIR> (also as a quoted path, whose backslashes are doubled)."""
    return text.replace(str(DIR).replace("\\", "\\\\"), "<DIR>").replace(str(DIR), "<DIR>").replace(DIR.as_posix(), "<DIR>")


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
    out = [scrub(t) for t in cap.lines if "No parameter with key" not in t]
    cap.lines.clear()
    return out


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


class Notices:
    def __init__(self, model):
        self.seen = []
        signal.oscDeviceModified.connect(lambda: self.seen.append(["oscDeviceModified"]))
        signal.showError.connect(lambda a, b: self.seen.append(["showError", a, b]))
        signal.showNotification.connect(lambda a, b: self.seen.append(["showNotification", a, b]))
        model.inputAdded.connect(lambda uid: self.seen.append(["inputAdded", uid]))
        model.commandCaptured.connect(lambda a, b: self.seen.append(["commandCaptured", a, b]))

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


# ---- .tosc builders ------------------------------------------------------------------------


def prop(key, value):
    return f"<property><key>{key}</key><value>{value}</value></property>"


def partial(kind, value="", **extra):
    more = "".join(f"<{k}>{v}</{k}>" for k, v in extra.items())
    return f"<partial><type>{kind}</type><value>{value}</value>{more}</partial>"


def const(text):
    return partial("CONSTANT", text)


def val(name, low=None, high=None):
    extra = {}
    if low is not None:
        extra["scaleMin"] = low
    if high is not None:
        extra["scaleMax"] = high
    return partial("VALUE", name, **extra)


def osc(path, args=(), enabled="1", send="1"):
    return (
        f"<osc><enabled>{enabled}</enabled><send>{send}</send>"
        f"<path>{''.join(path)}</path><arguments>{''.join(args)}</arguments></osc>"
    )


def node(kind, name=None, messages=(), children=(), props=()):
    plist = ([prop("name", name)] if name is not None else []) + list(props)
    return (
        f'<node type="{kind}"><properties>{"".join(plist)}</properties>'
        f'<messages>{"".join(messages)}</messages>'
        f'<children>{"".join(children)}</children></node>'
    )


def layout(*nodes, head='<?xml version="1.0" encoding="UTF-8"?>'):
    return f"{head}<lexml version=\"3\">{''.join(nodes)}</lexml>"


def packed(text):
    return zlib.compress(text.encode("utf-8"))


def nested(depth):
    inner = node("FADER", "deep", [osc([const("/deep")], [val("x")])])
    for i in range(depth):
        inner = node("GROUP", f"g{i}", children=[inner])
    return layout(inner)


FADER_MSG = osc([const("/fader1")], [val("x", "0", "1")])

CASES = {
    # The editor-made sample the Python tests use (from tosclib).
    "fixture_controls": (ROOT / "test" / "fixtures" / "tosc" / "controls.tosc").read_bytes(),
    "fader": packed(layout(node("FADER", "Vol", [FADER_MSG]))),
    "fader_scaled": packed(layout(node("FADER", "Pan", [osc([const("/pan")], [val("x", "-1", "5")])]))),
    "fader_arg_after_constant": packed(
        layout(node("FADER", "Gain", [osc([const("/gain")], [partial("CONSTANT", "7"), val("x", "0", "100")])]))
    ),
    "fader_no_x_uses_first": packed(layout(node("FADER", "First", [osc([const("/first")], [val("z", "2", "3")])]))),
    "fader_no_value": packed(layout(node("FADER", "None", [osc([const("/none")], [partial("CONSTANT", "1")])]))),
    "fader_no_messages": packed(layout(node("FADER", "Silent"))),
    "disabled_and_nosend": packed(
        layout(
            node(
                "BUTTON",
                "B",
                [
                    osc([const("/off")], [val("x")], enabled="0"),
                    osc([const("/nosend")], [val("x")], send="0"),
                    osc([const("/on")], [val("x")]),
                ],
            )
        )
    ),
    "button_no_value": packed(layout(node("BUTTON", "Plain", [osc([const("/plain")])]))),
    "radio_and_pager": packed(
        layout(
            node("RADIO", "Mode", [osc([const("/mode")], [val("x")])]),
            node("PAGER", "Pages", [osc([const("/page")], [val("x"), val("page")])]),
            node("PAGER", "Pages2", [osc([const("/page2")], [val("x")])]),
        )
    ),
    "xy": packed(
        layout(
            node("XY", "Pad", [osc([const("/pad")], [val("x", "0", "1"), val("y", "-1", "1")])]),
            node("RADAR", "Rad", [osc([const("/rad")], [val("y", "0", "4")])]),
            node("XY", "NoXY", [osc([const("/noxy")], [val("z")])]),
        )
    ),
    "encoder_radial": packed(
        layout(
            node("ENCODER", "Enc", [osc([const("/enc")], [val("x", "0", "2")])]),
            node("RADIAL", "Rad", [osc([const("/radial")], [val("x")])]),
        )
    ),
    "not_inputs_and_unknown": packed(
        layout(
            node("LABEL", "Title"),
            node("TEXT", "Words"),
            node("BOX", "Frame"),
            node("MYSTERY", "What"),
            node("", "Blank"),
            node("GRID", "Cells"),
        )
    ),
    "unnamed_uses_kind": packed(layout(node("FADER", None, [osc([const("/u")], [val("x")])]))),
    "lowercase_type": packed(layout(node("fader", "Low", [osc([const("/low")], [val("x")])]))),
    "nested_parent_property": packed(
        layout(
            node(
                "GROUP",
                "Deck",
                [osc([const("/ignored")], [])],
                [
                    node(
                        "FADER",
                        "Level",
                        [osc([const("/"), partial("PROPERTY", "parent.name"), const("/"), partial("PROPERTY", "name")], [val("x")])],
                    ),
                    node(
                        "BUTTON",
                        "Go",
                        [osc([const("/btn/"), partial("INDEX")], [val("x")])],
                    ),
                    node(
                        "BUTTON",
                        "Bad",
                        [osc([const("/"), partial("PROPERTY", "parent.parent.name")], [val("x")])],
                    ),
                    node("BUTTON", "Unknown", [osc([partial("OTHER", "/x")], [val("x")])]),
                ],
            )
        )
    ),
    "paths_refused": packed(
        layout(
            node("BUTTON", "NoSlash", [osc([const("nope")], [val("x")])]),
            node("BUTTON", "JustSlash", [osc([const("/")], [val("x")])]),
            node("BUTTON", "NoPath", ["<osc><enabled>1</enabled><send>1</send><arguments></arguments></osc>"]),
            node("BUTTON", "Missing", [osc([partial("PROPERTY", "nothing")], [val("x")])]),
        )
    ),
    "two_messages": packed(
        layout(
            node(
                "FADER",
                "Twin",
                [osc([const("/a")], [val("x", "0", "1")]), osc([const("/b")], [val("x", "0", "10")])],
            )
        )
    ),
    "float_text": packed(
        layout(
            node("FADER", "F1", [osc([const("/f1")], [val("x", "abc", " 2_0 ")])]),
            node("FADER", "F3", [osc([const("/f3")], [val("x", "1e2", "\u0663")])]),
        )
    ),
    "duplicate_property_last_wins": packed(
        layout(
            node(
                "FADER",
                "First",
                [osc([const("/dup")], [val("x")])],
                props=[prop("name", "Second"), prop("", "empty key")],
            )
        )
    ),
    "unicode_names": packed(layout(node("FADER", "Fader \u00e4\u00f6 \u4e2d", [osc([const("/\u00e4")], [val("x")])]))),
    "comment_in_text": packed(
        layout(
            '<node type="FADER"><properties><property><key>name</key><value>A<!-- c -->B</value></property></properties>'
            "<messages>" + osc([const("/c")], [val("x")]) + "</messages></node>"
        )
    ),
    "cdata_and_entities": packed(
        layout(
            '<node type="FADER"><properties><property><key>name</key><value><![CDATA[x<y]]> &amp; z</value></property></properties>'
            "<messages>" + osc([const("/e")], [val("x")]) + "</messages></node>"
        )
    ),
    "two_top_nodes": packed(layout(node("FADER", "A", [osc([const("/a")], [val("x")])]), node("FADER", "B", [osc([const("/b")], [val("x")])]))),
    "no_xml_declaration": packed(layout(node("FADER", "N", [osc([const("/n")], [val("x")])]), head="")),
    "bom": zlib.compress(b"\xef\xbb\xbf" + layout(node("FADER", "Bom", [osc([const("/bom")], [val("x")])])).encode("utf-8")),
    "depth_100_ok": packed(nested(100)),
    "depth_101_refused": packed(nested(101)),
    "trailing_garbage": zlib.compress(layout(node("FADER", "T", [osc([const("/t")], [val("x")])])).encode("utf-8")) + b"garbage",
    "root_not_lexml": packed("<other/>"),
    "doctype": packed('<!DOCTYPE lexml []><lexml/>'),
    "doctype_spaced": packed('<! doctype lexml><lexml/>'),
    "entity": packed('<lexml><!ENTITY x "y"></lexml>'),
    "not_xml": packed("this is not xml"),
    "empty_xml": packed(""),
    "empty_file": b"",
    "not_zlib": b"plain text, not compressed",
    "truncated_zlib": zlib.compress(layout(node("FADER", "T", [osc([const("/t")], [val("x")])])).encode("utf-8"))[:40],
    "too_big_unpacked": zlib.compress(b"<lexml>" + b" " * (10 * 1024 * 1024) + b"</lexml>"),
    "exactly_limit_unpacked": zlib.compress(b"<lexml>" + b" " * (10 * 1024 * 1024 - 7 - 8) + b"</lexml>"),
}


def tosc_part():
    out = {}
    for name, data in CASES.items():
        path = DIR / f"{name}.tosc"
        path.write_bytes(data)
        try:
            rows, skipped = osc_tosc.parse(path)
            result = {"rows": rows, "skipped": skipped}
        except GremlinError as err:
            text = str(err)
            if text.startswith("The TouchOSC layout is not valid XML: "):
                text = "The TouchOSC layout is not valid XML: *"
            result = {"refused": text}
        out[name] = {"data": base64.b64encode(data).decode("ascii"), "result": result}
    return out


# ---- import --------------------------------------------------------------------------------

IMPORT_CASES = {
    "xy": packed(layout(
        node("XY", "Pad", [osc([const("/pad")], [val("x", "0", "1"), val("y", "-1", "1")])]),
        node("FADER", "Vol", [FADER_MSG]),
        node("BUTTON", "Go", [osc([const("/go")], [val("x")])]),
        node("LABEL", "Title"),
    )),
    "twins": packed(layout(node("BUTTON", "A", [osc([const("/dup")], [val("x")])]), node("BUTTON", "B", [osc([const("/dup")], [val("x")])]))),
    "bad_address": packed(layout(node("BUTTON", "Sp", [osc([const("/has space")], [val("x")])]), node("BUTTON", "Ok", [osc([const("/ok")], [val("x")])]))),
    "one": packed(layout(node("BUTTON", "Solo", [osc([const("/solo")], [val("x")])]))),
    "broken": b"nope",
}

IMPORT_SCENARIOS = {
    "empty_rows": {
        "rows": [],
        "ops": [
            ["preview", "xy"],
            ["import", "xy", [0, 1, 2]],
            ["preview", "xy"],
            ["import", "xy", [0, 1, 2]],
            ["import", "xy", [2, 2, 99, -1, 1]],
        ],
    },
    "existing_rows": {
        "rows": [
            {"uid": "r1", "type": "button", "id": 1, "label": "/go", "mode": "button"},
            {"uid": "r2", "type": "axis", "id": 1, "label": "/fader1", "mode": "axis", "range_min": 0.0, "range_max": 1.0},
        ],
        "ops": [["preview", "xy"], ["import", "xy", [0, 1, 2, 3]], ["preview", "xy"]],
    },
    "twins_and_bad": {
        "rows": [],
        "ops": [
            ["preview", "twins"],
            ["import", "twins", [0, 1]],
            ["preview", "bad_address"],
            ["import", "bad_address", [0, 1]],
            ["slot", "one", [0]],
            ["slot", "one", [0]],
            ["slot", "xy", [0, 1]],
            ["slot", "xy", []],
        ],
    },
    "refused": {
        "rows": [],
        "ops": [
            ["preview", "broken"],
            ["import", "broken", [0]],
            ["slot", "broken", [0]],
            ["preview", "missing"],
            ["import", "missing", [0]],
            ["preview_url", "xy"],
        ],
    },
}


def run_import_scenario(name, sc):
    rows = fresh_rows(sc.get("rows"))
    odm._EDIT["serial"] = 0
    odm._EDIT["label"] = ""
    model = odm.OscDeviceManagementModel()
    notices = Notices(model)
    shared_state.current_profile = None
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        traces.append([area, scrub(text), bool(kw.get("blocked")), bool(kw.get("warning"))])
        return real_trace(area, text, *a, **kw)

    out = {"input": sc, "before": rows_state(rows), "ops": []}

    def path_of(key):
        return str(DIR / ("missing.tosc" if key == "missing" else f"import_{key}.tosc"))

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

    clean = scrub

    with mock.patch.object(osc_rows_mod.uuid, "uuid4", fake_uuid4), mock.patch.object(trace, "osc", spy):
        take_logs()
        notices.take()
        traces.clear()
        out["edit_start"] = list(odm.last_edit())
        for op in sc["ops"]:
            kind_ = op[0]
            path = path_of(op[1])
            if kind_ == "preview":
                result = odm.touchosc_preview(path)
                result["error"] = clean(result["error"])
                if result["error"].startswith("The TouchOSC layout is not valid XML: "):
                    result["error"] = "The TouchOSC layout is not valid XML: *"
                record(op, result)
            elif kind_ == "preview_url":
                url = "file:///" + pathlib.PurePath(path_of(op[1])).as_posix()
                result = odm.touchosc_preview(url)
                record(op, {"count": result["count"], "error": result["error"], "rows": result["rows"]})
            elif kind_ == "import":
                added, text = odm.import_touchosc(path, op[2])
                record(op, {"added": [row_json(r) for r in added], "text": clean(text)})
            elif kind_ == "slot":
                text = model.importTouchOsc(path, op[2])
                record(op, {"text": clean(text)})
            else:
                raise SystemExit(f"unknown op {kind_}")
    return out


def import_part():
    for key, data in IMPORT_CASES.items():
        (DIR / f"import_{key}.tosc").write_bytes(data)
    result = {"files": {k: base64.b64encode(v).decode("ascii") for k, v in IMPORT_CASES.items()}, "scenarios": {}}
    for name, sc in IMPORT_SCENARIOS.items():
        result["scenarios"][name] = run_import_scenario(name, sc)
    return result


# ---- bulk ----------------------------------------------------------------------------------

BULK_SCENARIOS = {
    "buttons": {
        "rows": [{"uid": "r3", "type": "button", "id": 1, "label": "/known", "mode": "button"}],
        "ops": [
            ["start", {"mode": "button"}, ""],
            ["learn", "/a", [1], 0.0],
            ["learn", "/a", [1], 0.1],
            ["learn", "/A", [1], 0.2],
            ["learn", "/a", [1], 0.35],
            ["learn", "/a", [0], 0.36],
            ["learn", "/known", [1], 1.0],
            ["learn", "/KNOWN", [1], 1.5],
            ["learn", "/b", [], 2.0],
            ["learn", "/b", [], 2.25],
            ["learn", "/b", [], 2.4],
            ["learn", "/c", [0.5], 3.0],
        ],
    },
    "axes": {
        "rows": [],
        "ops": [
            ["start", {"mode": "axis", "range_min": 0, "range_max": 100, "invert": True}, ""],
            ["learn", "/fader", [0.5], 10.0],
            ["learn", "/fader", [0.6], 10.1],
            ["learn", "/fader", [0.6], 10.2],
            ["learn", "/other", [3], 10.3],
        ],
    },
    "patterns_answer": {
        "rows": [
            {"uid": "r4", "type": "button", "id": 1, "label": "/pat/*", "mode": "button"},
            {"uid": "r5", "type": "button", "id": 2, "label": "/exact", "mode": "button"},
        ],
        "ops": [
            ["start", {"mode": "button"}, ""],
            ["learn", "/pat/one", [1], 0.0],
            ["learn", "/pat/two", [1], 1.0],
            ["learn", "/other", [1], 2.0],
            ["learn", "/exact", [1], 3.0],
            ["learn", "/{a,b}", [1], 4.0],
        ],
    },
    "data_mode": {
        "rows": [
            {"uid": "r6", "type": "button", "id": 1, "label": "/d", "mode": "button", "cmd_mode": "data", "data": ["1", "2"]},
        ],
        "ops": [
            ["start", {"mode": "button", "cmd_mode": "data"}, ""],
            ["learn", "/d", [1, 2], 0.0],
            ["learn", "/d", [1.0, 2.0], 1.0],
            ["learn", "/d", [3], 2.0],
            ["learn", "/d", [3], 2.1],
            ["learn", "/d", [3], 3.0],
            ["learn", "/d", ["x", True, 2.5], 4.0],
            ["learn", "/d", [1, 2], 5.0],
        ],
    },
    "restart_resets": {
        "rows": [],
        "ops": [
            ["start", {"mode": "button"}, ""],
            ["learn", "/x", [1], 0.0],
            ["learn", "/x", [1], 1.0],
            ["start", {"mode": "button"}, ""],
            ["learn", "/y", [1], 1.05],
            ["learn", "/y", [1], 1.1],
        ],
    },
    "legacy_string": {
        "rows": [],
        "ops": [
            ["start", None, "Axis"],
            ["learn", "/ax", [0.2], 0.0],
            ["start", None, ""],
            ["learn", "/bt", [1], 1.0],
            ["start", None, "Nonsense"],
            ["learn", "/bad", [1], 2.0],
        ],
    },
    "bad_address": {
        "rows": [],
        "ops": [
            ["start", {"mode": "button"}, ""],
            ["learn", "has space", [1], 0.0],
            ["learn", "/ok", [1], 1.0],
            ["learn", "", [1], 2.0],
        ],
    },
}


def run_bulk_scenario(name, sc):
    rows = fresh_rows(sc.get("rows"))
    odm._EDIT["serial"] = 0
    odm._EDIT["label"] = ""
    model = odm.OscDeviceManagementModel()
    notices = Notices(model)
    shared_state.current_profile = None
    traces = []
    real_trace = trace.osc

    def spy(area, text, *a, **kw):
        traces.append([area, text, bool(kw.get("blocked")), bool(kw.get("warning"))])
        return real_trace(area, text, *a, **kw)

    now = [1000.0]
    runtime = mock.MagicMock()
    out = {"input": sc, "before": rows_state(rows), "ops": []}

    def record(op, result):
        out["ops"].append(
            {
                "op": op,
                "result": result,
                "skipped": osc_bulk.bulk_skipped(model),
                "state": rows_state(OscDevice().rows),
                "notices": notices.take(),
                "edit": list(odm.last_edit()),
                "traces": list(traces),
                "logs": take_logs(),
            }
        )
        traces.clear()

    with (
        mock.patch.object(osc_rows_mod.uuid, "uuid4", fake_uuid4),
        mock.patch.object(trace, "osc", spy),
        mock.patch.object(clock, "monotonic", lambda: now[0]),
        mock.patch.object(osc_bulk, "OscRuntime", runtime),
    ):
        take_logs()
        notices.take()
        traces.clear()
        out["edit_start"] = list(odm.last_edit())
        for op in sc["ops"]:
            if op[0] == "start":
                settings = op[1] if op[1] is not None else op[2]
                osc_bulk.start_bulk(model, settings)
                record(op, {"capture": model.capture_settings(), "listen_called": runtime.return_value.listen_bulk.called})
            elif op[0] == "learn":
                now[0] = 1000.0 + op[3]
                try:
                    osc_bulk.on_bulk_learned(model, op[1], tuple(op[2]))
                    record(op, {})
                except GremlinError as err:
                    record(op, {"error": str(err), "value": err.value})
            else:
                raise SystemExit(f"unknown op {op[0]}")
    return out


def bulk_part():
    return {name: run_bulk_scenario(name, sc) for name, sc in BULK_SCENARIOS.items()}


def main():
    result = {"tosc": tosc_part(), "import": import_part(), "bulk": bulk_part()}
    OUT.write_text(json.dumps(result, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print("wrote", OUT)


main()

sys.stdout.flush()
os._exit(0)
