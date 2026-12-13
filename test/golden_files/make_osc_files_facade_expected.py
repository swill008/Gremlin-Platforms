# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.osc_device_file` for stage J1-E (OSC's file owner
moves to Rust, D-RUST-J-HANDOVER): one fixed run of the public API, recording
what a caller can see: results and errors, the cleaners' output over a corpus
(key order and number types included), the file's exact bytes after each
write, the activity-trace lines (with their `warning` keyword), the notices,
the History records, the error-dialog calls and the store calls, in order.

`osc_files_facade_expected.json` was made by the Python
`gremlin/osc_device_file.py` of commit b2e021e2 (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_osc_files_facade_expected.py --old

`--old` loads that commit's file with `git show`. Without it the run uses the
current `gremlin.osc_device_file`; test/unit/test_osc_files_facade.py compares
that run with the golden file. `--rust` also writes the cleaners' corpus for
the Rust tests (native/crates/core/src/osc_files/testdata/cleaners.json).
Never run with the real data folder.
"""

from __future__ import annotations

import json
import sys
import tempfile
import uuid
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "osc_files_facade_expected.json"
RUST_CORPUS = (
    ROOT
    / "native"
    / "crates"
    / "core"
    / "src"
    / "osc_files"
    / "testdata"
    / "cleaners.json"
)
OLD_COMMIT = "b2e021e2"

NAN = float("nan")
INF = float("inf")


def shown(value: Any) -> Any:  # noqa: ANN401
    """A value as JSON-safe data that keeps its Python type (an int is not a
    float, a bool is not an int, NaN and infinity are named)."""
    if isinstance(value, bool):
        return value
    if isinstance(value, float):
        return ["float", repr(value)]
    if isinstance(value, dict):
        return {"dict": [[str(k), shown(v)] for k, v in value.items()]}
    if isinstance(value, (list, tuple)):
        return [shown(v) for v in value]
    return value


# -- the corpora ----------------------------------------------------------------

SERVER_RAW: list[Any] = [
    None,
    "text",
    [],
    {},
    {"enabled": "yes", "port": "8,001", "host": " 10.0.0.5 "},
    {"enabled": " FALSE ", "port": "0x10"},
    {"enabled": 0, "port": "1_0"},
    {"enabled": 2.5, "port": " 9000 "},
    {"enabled": None, "port": 70000},
    {"enabled": [], "port": 0},
    {"enabled": "maybe", "port": -5},
    {"enabled": True, "port": "abc"},
    {"enabled": "off", "port": 8001.5},
    {"enabled": "on", "port": True},
    {"enabled": "", "port": 65535},
    {"enabled": "1", "port": 1},
    {"enabled": "0", "port": [8001]},
    {"host": None},
    {"host": 5},
    {"host": 0},
    {"host": ["x"]},
    {"autorelease_delay_ms": "nan"},
    {"autorelease_delay_ms": "1e3"},
    {"autorelease_delay_ms": -50},
    {"autorelease_delay_ms": 99999},
    {"autorelease_delay_ms": "250.9"},
    {"autorelease_delay_ms": None},
    {"autorelease_delay_ms": True},
    {"autorelease_delay_ms": " 1,5 "},
    {"autorelease_delay_ms": "-0.5"},
    {"autorelease_delay_ms": "1_0"},
    {"autorelease_delay_ms": 1e300},
    {"autorelease_delay_ms": "٣٠"},
    {"autorelease_no_arg": "no", "pad_args": "yes"},
    {"output_enabled": "off", "reply_to_sender": 0, "announce": "on"},
    {"find_devices": 1, "feedback_enabled": "false", "resend_run": "x"},
    {"resend_mode": None, "resend_profile": [], "sync_enabled": {}},
    {"sync_address": "x"},
    {"sync_address": "/a"},
    {"sync_address": "  /b "},
    {"sync_address": None},
    {"sync_address": 5},
    {"feedback_rate": 0},
    {"feedback_rate": -1},
    {"feedback_rate": 0.5},
    {"feedback_rate": "60"},
    {"feedback_rate": "1e3"},
    {"feedback_rate": 1e20},
    {"feedback_rate": None},
    {"feedback_rate": 12.9},
    {"allow_senders": "1.2.3.4"},
    {"allow_senders": ["1.2.3.4", "1.2.3.4", " 10.0.0.0/8 ", "nope", 5, None]},
    {"allow_senders": ("::1", "::1")},
    {"allow_senders": {"a": 1}},
    {"extra": 1, "output_host": "x", "output_port": 9, "port": 8002},
    {"port": 8002, "extra": [1, 2], "enabled": False, "zzz": None},
    {"autorelease_delay_ms": INF},
    {"autorelease_delay_ms": -INF},
    {"autorelease_delay_ms": "inf"},
    {"feedback_rate": "inf"},
    {"feedback_rate": NAN},
]

SENDERS: list[Any] = [
    "192.168.1.5",
    "192.168.1.7/24",
    " 10.0.0.0/8 ",
    "::1",
    "::ffff:1.2.3.4",
    "fe80::1%eth0",
    "fe80::1%",
    "2001:DB8::1",
    "2001:db8::/32",
    "2001:db8::1/32",
    "1.2.3.4/32",
    "1.2.3.4/255.255.255.0",
    "1.2.3.4/0.0.0.255",
    "1.2.3.4/255.0.255.0",
    "1.2.3.4/33",
    "1.2.3/24",
    "256.1.1.1",
    "01.2.3.4",
    "abc",
    "",
    None,
    5,
    "1.2.3.4/",
    "/24",
    "::/0",
    "::1/128",
    "::1/129",
    "1.2.3.4/-1",
    "1.2.3.4/ 8",
    "1.2.3.4/+8",
    "1.2.3.4/08",
    "1.2.3.4/٨",
    "1.2.3.4/8/8",
    "0.0.0.0/0",
    "10.1.2.3 /8",
    "1.2.3.4%x",
    "::ffff:0:0/96",
    "1:2:3:4:5:6:7:8",
    "1::2::3",
    "::1.2.3.4",
    "1.2.3.4.5",
    True,
    1.5,
]

TARGETS_RAW: list[Any] = [
    None,
    "x",
    [],
    [1, "a", None, {"id": "t1", "name": " A ", "host": " h ", "port": "9000"}],
    [
        {"id": "t1", "name": "A"},
        {"id": "t1", "name": "B", "port": 0},
        {"id": "reply", "name": "R", "port": 70000},
        {"name": None, "host": 5, "port": "8,000"},
        {"id": 7, "extra": [1], "port": 8000.5},
        {"id": "  ", "port": "x", "zeta": 1, "name": "N"},
    ],
]

FEEDBACK_RAW: list[Any] = [
    None,
    {},
    [],
    [1, None, "x"],
    [{}],
    [
        {
            "id": "f1",
            "enabled": "no",
            "source": {"kind": "vjoy_button", "device": 1, "input": 3},
            "target": " Companion ",
            "address": " /a ",
            "min": "0,5",
            "max": "x",
            "type": " FLOAT ",
            "off_value": " #2a7a46 ",
            "on_value": 7,
            "template": "companion_text",
            "input": " abc ",
            "extra": [1],
        },
        {"id": "f1", "source": "bad", "target": "", "type": "weird"},
        {
            "source": {
                "kind": "action_state",
                "device": "",
                "input": None,
                "action": " x ",
            },
            "off_value": True,
            "on_value": "",
            "template": "nope",
            "input": "",
            "min": None,
            "max": INF,
        },
        {
            "id": 5,
            "source": {"kind": "bogus", "device": 2.5, "input": True},
            "off_value": 1.5,
            "on_value": NAN,
            "template": ["x"],
            "min": True,
            "max": "1e999",
            "type": None,
        },
        {
            "id": "f9",
            "source": {"kind": "logical", "device": "d", "input": [1]},
            "min": 3,
        },
    ],
]


class FakeRows:
    """OscRows' API as the file module uses it."""

    def __init__(self, inputs: list | None = None) -> None:
        self.inputs = inputs or []
        self.unreadable: list = []
        self.load_warnings: list = []
        self.layout: dict = {}
        self.names: dict = {}
        self.names_loaded: dict = {}
        self.dirty = False
        self.saved = 0

    def to_dict(self) -> dict:
        return json.loads(json.dumps({"inputs": self.inputs}))

    def load_dict(self, d: dict, *, keep_unreadable: bool = False) -> None:
        data = json.loads(json.dumps(d.get("inputs", [])))
        self.inputs = [r for r in data if isinstance(r, dict)]
        self.unreadable = [
            (i, r) for i, r in enumerate(data) if not isinstance(r, dict)
        ]
        self.load_warnings = [
            f"OSC input {i + 1} (x): a bad row. It is kept in the file"
            for i, _ in self.unreadable
        ]

    def mark_saved(self) -> None:
        self.dirty = False
        self.saved += 1


class _Trace:
    """gremlin.trace as the file module calls it (osc, osc_on)."""

    def __init__(self, out: list) -> None:
        self.out = out
        self.on = True

    def osc(self, area: str, text: str, **kwargs: object) -> None:
        self.out.append(["trace", area, text, sorted(kwargs.items())])

    def osc_on(self, area: str) -> bool:
        self.out.append(["trace_on", area])
        return self.on


def run(m: ModuleType, folder: Path) -> list:
    """The fixed run; every observable thing as one list, in order."""
    import gremlin.signal as signal_module
    from gremlin import history_modules
    from gremlin.modules import module_file, store

    out: list[Any] = []
    modules = folder / "modules"
    modules.mkdir()
    here = str(folder)

    def clean(text: str) -> str:
        flat = text.replace("\\\\", "/").replace("\\", "/")
        return flat.replace(here.replace("\\", "/"), "<dir>")

    saved_attrs = {
        "store.folder": store.folder,
        "store._saved": store._saved,
        "note_write": history_modules.note_write,
        "report_refused": module_file.report_refused,
        "signal": signal_module.signal,
        "trace": m.trace,
        "new_id": m.new_id,
    }
    counter = [0]

    def fake_id() -> str:
        counter[0] += 1
        return f"id{counter[0]:030d}"

    class Sig:
        def __init__(self, name: str) -> None:
            self.name = name

        def emit(self, *args: object) -> None:
            out.append(["notice", self.name, [str(a) for a in args]])

    real_signal = saved_attrs["signal"]

    class Fake(SimpleNamespace):
        def __getattr__(self, name: str) -> object:
            if name in ("showNotification",):
                return Sig(name)
            return getattr(real_signal, name)

    names = (
        "oscDeviceReloaded",
        "oscDeviceModified",
        "oscServerSettingsChanged",
        "oscFeedbackChanged",
        "showNotification",
    )
    fake = Fake(**{n: Sig(n) for n in names})
    trace = _Trace(out)
    store.folder = lambda: modules  # type: ignore[assignment]
    store._saved = lambda: out.append(["saved"])  # type: ignore[assignment]
    history_modules.note_write = lambda path, text, old: out.append(  # type: ignore[assignment]
        ["history", clean(str(path)), text.replace("\r\n", "\n"), old]
    )
    module_file.report_refused = lambda damaged: out.append(  # type: ignore[assignment]
        ["refused", clean(str(damaged))]
    )
    signal_module.signal = fake  # type: ignore[assignment]
    m.trace = trace  # type: ignore[assignment]
    m.new_id = fake_id  # type: ignore[assignment]

    osc_dir = modules / "OSC"

    def files(label: str) -> None:
        item: dict[str, Any] = {}
        for name in ("module.json", "device.json"):
            p = osc_dir / name
            item[name] = p.read_bytes().decode("latin-1") if p.exists() else None
        out.append(["files", label, item])

    def call(name: str, function: Any, *args: Any, **kwargs: Any) -> Any:  # noqa: ANN401
        try:
            result = function(*args, **kwargs)
        except BaseException as e:  # noqa: BLE001
            out.append(["raised", name, type(e).__name__, clean(str(e))])
            return None
        out.append(["result", name, shown(result)])
        return result

    try:
        # the cleaners, over their corpora
        for index, raw in enumerate(SERVER_RAW):
            call(f"clean_server[{index}]", m.clean_server, raw)
        for text in SENDERS:
            call(f"sender_entry[{text!r}]", m.sender_entry, text)
        for index, raw in enumerate(SERVER_RAW):
            if isinstance(raw, dict) and "allow_senders" in raw:
                call(f"clean_senders[{index}]", m.clean_senders, raw["allow_senders"])
        for index, raw in enumerate(TARGETS_RAW):
            call(f"clean_targets[{index}]", m.clean_targets, raw)
        for index, raw in enumerate(FEEDBACK_RAW):
            call(f"clean_feedback[{index}]", m.clean_feedback, raw)
        call("default_target", m.default_target)
        call("find_companion_target[none]", m.find_companion_target, [])
        call(
            "find_companion_target[name]",
            m.find_companion_target,
            [{"name": "x"}, {"name": "COMPANION", "host": "h", "port": 1}],
        )
        call(
            "find_companion_target[host]",
            m.find_companion_target,
            [{"name": "x", "host": "127.0.0.1", "port": 12321.0}, {"name": "y"}],
        )
        call(
            "find_companion_target[bool port]",
            m.find_companion_target,
            [{"host": "127.0.0.1", "port": 12321}],
        )
        counter[0] = 0

        # no file yet
        call("path", lambda: clean(str(m.path())))
        call("read_inputs", m.read_inputs)
        call("read_server", m.read_server)
        call("read_targets", m.read_targets)
        call("read_feedback", m.read_feedback)
        files("start")
        rows0 = FakeRows([{"uid": "z" * 32, "type": "button", "id": 1, "label": "/z"}])
        call("load[missing]", m.load, rows0)
        out.append(["rows", rows0.inputs, rows0.saved, rows0.names, rows0.layout])

        # writes: the first makes the folder and device.json
        call("write_server[defaults]", m.write_server, {})
        files("server defaults")
        call("write_server[same]", m.write_server, {})
        call(
            "write_server[change]",
            m.write_server,
            {"port": "9001", "allow_senders": ["10.0.0.1"], "x": 1},
            "Tester",
        )
        files("server change")
        call(
            "write_targets[1]", m.write_targets, [{"name": " A ", "port": "8100"}], "T"
        )
        files("targets")
        call(
            "write_targets[same]",
            m.write_targets,
            [{"name": "A", "port": 8100, "id": "id" + "0" * 29 + "1"}],
        )
        call("read_targets", m.read_targets)
        call("write_feedback[1]", m.write_feedback, FEEDBACK_RAW[5], "F")
        files("feedback")
        call("write_feedback[same]", m.write_feedback, FEEDBACK_RAW[5])
        call("write_feedback[empty]", m.write_feedback, [])
        call("read_feedback", m.read_feedback)
        call("ensure_companion_target", m.ensure_companion_target, "E")
        call("ensure_companion_target[again]", m.ensure_companion_target)
        files("companion")
        call("read_server", m.read_server)
        call("read_inputs", m.read_inputs)

        # rows: save keeps other keys, the unreadable entries, layout and names
        rows = FakeRows(
            [
                {"uid": "a" * 32, "type": "button", "id": 1, "label": "/a"},
                {"uid": "b" * 32, "type": "axis", "id": 2, "label": "/b", "v": 1.5},
            ]
        )
        rows.unreadable = [(0, "junk"), (5, {"odd": 1})]
        rows.layout = {
            "groups": [" G1 ", "G1", "", None],
            "order": ["osc:" + "a" * 32, "x"],
            "group_of": {"osc:" + "a" * 32: "G1", "k": "nope"},
        }
        rows.names = {"osc:" + "a" * 32: "Fire", "osc:" + "b" * 32: ""}
        rows.dirty = True
        call("save", m.save, rows, "S")
        out.append(["rows", rows.dirty, rows.saved, rows.names_loaded])
        files("saved rows")
        call("save[same]", m.save, rows)
        files("saved rows again")
        rows.names = {}
        rows.layout = {}
        call("save[no names]", m.save, rows, "S2")
        files("names removed")
        rows.dirty = False
        orig_rows = m._rows
        m._rows = lambda r: rows if r is None else r  # type: ignore[assignment]
        call("save_if_dirty[clean]", m.save_if_dirty)
        rows.dirty = True
        rows.layout = {"groups": ["G"], "order": [], "group_of": {}}
        call("save_if_dirty[dirty]", m.save_if_dirty, "D")
        files("save_if_dirty")

        # load: reads rows, names, layout, server, traces what it cleaned
        put = osc_dir / "module.json"
        doc = json.loads(put.read_text(encoding="utf-8"))
        doc["server"] = {
            "port": "abc",
            "enabled": "maybe",
            "allow_senders": ["bad", "1.1.1.1"],
            "host": " h ",
        }
        doc["inputs"] = [
            {"uid": "c" * 32, "type": "axis", "id": 1, "label": "/c"},
            5,
            {"uid": "d" * 32},
        ]
        doc["claim"] = {
            "friendly": {
                "osc:" + "c" * 32: " Name ",
                "osc:": "x",
                "axis:1": "old",
                "osc:e": "",
            }
        }
        doc["layout"] = {"groups": ["A", "A"], "order": ["q"], "group_of": {"q": "A"}}
        put.write_text(json.dumps(doc), encoding="utf-8")
        rows2 = FakeRows()
        call("load", m.load, rows2)
        out.append(
            [
                "rows",
                rows2.inputs,
                rows2.unreadable,
                rows2.names,
                rows2.names_loaded,
                rows2.layout,
                rows2.saved,
            ]
        )
        trace.on = False
        call("load[trace off]", m.load, FakeRows())
        trace.on = True
        doc.pop("targets", None)
        put.write_text(json.dumps(doc), encoding="utf-8")
        call("read_targets[no key]", m.read_targets)
        call("load[no targets]", m.load, FakeRows())

        # odd shapes in the file
        put.write_text(
            json.dumps(
                {
                    "inputs": {"inputs": [{"a": 1}, 3]},
                    "server": [1],
                    "targets": "x",
                    "feedback": {"a": 1},
                }
            ),
            encoding="utf-8",
        )
        call("read_inputs[dict]", m.read_inputs)
        call("read_server[list]", m.read_server)
        call("read_targets[text]", m.read_targets)
        call("read_feedback[dict]", m.read_feedback)
        put.write_text(
            json.dumps({"server": {"autorelease_delay_ms": "inf"}}), encoding="utf-8"
        )
        call("read_server[overflow]", m.read_server)
        call("load[overflow]", m.load, FakeRows())
        put.write_text(
            json.dumps({"port": 1, "server": {"port": 8001.0, "enabled": 1}}),
            encoding="utf-8",
        )
        call(
            "write_server[equal numbers]",
            m.write_server,
            {"port": 8001, "enabled": True, "extra": 1},
        )
        call("write_server[defaults over 1.0]", m.write_server, {})
        files("odd")

        # a damaged file is refused and left as it is
        put.write_text("{ not json", encoding="utf-8")
        call("write_server[damaged]", m.write_server, {"port": 9000})
        call("write_targets[damaged]", m.write_targets, [])
        call("write_feedback[damaged]", m.write_feedback, [])
        rows.dirty = True
        call("save[damaged]", m.save, rows)
        call("read_server[damaged]", m.read_server)
        call("load[damaged]", m.load, FakeRows())
        files("damaged")

        # a write that fails raises its own error
        put.write_text("{}", encoding="utf-8")
        real_update = store.update_path

        def boom(*_a: object, **_k: object) -> bool:
            raise PermissionError(13, "Permission denied")

        store.update_path = boom  # type: ignore[assignment]
        try:
            call("write_server[oserror]", m.write_server, {"port": 9100})
            call("write_feedback[oserror]", m.write_feedback, [{"id": "q"}])
            call("save[oserror]", m.save, rows)
        finally:
            store.update_path = real_update  # type: ignore[assignment]
        files("after errors")

        # a patched path (tests point the file elsewhere)
        elsewhere = folder / "elsewhere.json"
        real_path = m.path
        m.path = lambda: elsewhere  # type: ignore[assignment]
        try:
            call("read_server[elsewhere]", m.read_server)
        finally:
            m.path = real_path  # type: ignore[assignment]
        files("end")
    finally:
        store.folder = saved_attrs["store.folder"]  # type: ignore[assignment]
        store._saved = saved_attrs["store._saved"]  # type: ignore[assignment]
        history_modules.note_write = saved_attrs["note_write"]  # type: ignore[assignment]
        module_file.report_refused = saved_attrs["report_refused"]  # type: ignore[assignment]
        signal_module.signal = saved_attrs["signal"]  # type: ignore[assignment]
        m.trace = saved_attrs["trace"]  # type: ignore[assignment]
        m.new_id = saved_attrs["new_id"]  # type: ignore[assignment]
        if "orig_rows" in locals():
            m._rows = orig_rows  # type: ignore[assignment]
    return out


def reload_run(m: ModuleType, folder: Path) -> list:
    """store._reload_osc after the file was replaced: what is said, in order."""
    import gremlin.signal as signal_module
    from gremlin import history_modules
    from gremlin.modules import store

    out: list[Any] = []
    modules = folder / "modules2"
    modules.mkdir()
    real = (
        store.folder,
        store._saved,
        history_modules.note_write,
        signal_module.signal,
    )

    class Sig:
        def __init__(self, name: str) -> None:
            self.name = name

        def emit(self, *args: object) -> None:
            out.append(["notice", self.name, [str(a) for a in args]])

    real_signal = real[3]

    class Fake(SimpleNamespace):
        def __getattr__(self, name: str) -> object:
            return getattr(real_signal, name)

    fake = Fake(
        **{
            n: Sig(n)
            for n in (
                "oscDeviceReloaded",
                "oscDeviceModified",
                "oscServerSettingsChanged",
                "oscFeedbackChanged",
                "showNotification",
            )
        }
    )
    store.folder = lambda: modules  # type: ignore[assignment]
    store._saved = lambda: None  # type: ignore[assignment]
    history_modules.note_write = lambda *a: None  # type: ignore[assignment]
    signal_module.signal = fake  # type: ignore[assignment]
    rows = FakeRows()
    old_rows = m._rows
    m._rows = lambda r: rows if r is None else r  # type: ignore[assignment]
    old_trace = m.trace
    m.trace = _Trace(out)  # type: ignore[assignment]
    try:
        doc = {
            "inputs": [{"uid": "a" * 32, "type": "button", "id": 1}, 4],
            "server": {"port": 9001},
        }
        store.replace(m.path(), json.dumps(doc).encode("utf-8"), "Library")
        out.append(["rows", rows.inputs, rows.saved])
        other = modules / "Keyboard"
        other.mkdir()
        (other / "module.json").write_text("{}", encoding="utf-8")
        out.append(["mark", "other file"])
        store.replace(other / "module.json", b"{}", "Library")
        out.append(["mark", "load fails"])

        def broken(*_a: object, **_k: object) -> None:
            raise ValueError("no")

        real_load = m.load
        m.load = broken  # type: ignore[assignment]
        try:
            store.replace(m.path(), b"{}", "Library")
        finally:
            m.load = real_load  # type: ignore[assignment]
    finally:
        store.folder, store._saved, history_modules.note_write, signal_module.signal = (
            real  # type: ignore[assignment]
        )
        m._rows = old_rows  # type: ignore[assignment]
        m.trace = old_trace  # type: ignore[assignment]
    return out


def main() -> None:
    sys.path.insert(0, str(Path.cwd() if "--old" in sys.argv else ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    from gremlin import osc_device_file as module

    with tempfile.TemporaryDirectory() as folder:
        record = run(module, Path(folder))
        record += [["reload"], *reload_run(module, Path(folder))]
    EXPECTED.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} records to {EXPECTED}")
    if "--rust" in sys.argv:
        RUST_CORPUS.parent.mkdir(parents=True, exist_ok=True)
        counter = [0]

        def fake_id() -> str:
            counter[0] += 1
            return f"id{counter[0]:030d}"

        module.new_id = fake_id  # type: ignore[assignment]
        cases = []
        for name, items in (
            ("clean_server", SERVER_RAW),
            ("sender_entry", SENDERS),
            (
                "clean_senders",
                [
                    r["allow_senders"]
                    for r in SERVER_RAW
                    if isinstance(r, dict) and "allow_senders" in r
                ],
            ),
            ("clean_targets", TARGETS_RAW),
            ("clean_feedback", FEEDBACK_RAW),
        ):
            for raw in items:
                counter[0] = 0
                case: dict[str, Any] = {"fn": name, "input": json.dumps(raw)}
                try:
                    case["output"] = json.dumps(getattr(module, name)(raw))
                except BaseException as e:  # noqa: BLE001
                    case["error"] = [type(e).__name__, str(e)]
                cases.append(case)
        RUST_CORPUS.write_text(
            json.dumps(cases, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
        )
        print(f"wrote {len(cases)} cleaner cases to {RUST_CORPUS}")


if __name__ == "__main__":
    uuid.uuid4  # noqa: B018 - the module under test is the only user of uuid
    main()
