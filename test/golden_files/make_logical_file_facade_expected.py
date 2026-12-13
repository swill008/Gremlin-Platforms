# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.logical_device_file` for stage J1-E (the Logical
Device file's owner moves to Rust, D-RUST-J-HANDOVER): one fixed run of the
public API, recording results and errors, the file's exact bytes after each
write, the notices, the History records, the error-dialog calls, the system
log lines and the store's reload, in order.

`logical_file_facade_expected.json` was made by the Python of commit b2e021e2
(before the facade). Run it from a checkout of that commit (`git worktree add
--detach <dir> b2e021e2`, then from <dir>):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_logical_file_facade_expected.py --old

and copy the file back. Without `--old` the run uses the current module;
test/unit/test_logical_file_facade.py compares that run with the golden file.
Never run with the real data folder.
"""

from __future__ import annotations

import json
import logging
import sys
import tempfile
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "logical_file_facade_expected.json"


class FakeRows:
    """LogicalRows' API as the file module uses it."""

    def __init__(
        self, controls: list | None = None, groups: list | None = None
    ) -> None:
        self.controls = controls or []
        self.groups = groups or []
        self.unreadable: list = []
        self.load_warnings: list = []
        self.dirty = False
        self.saved = 0

    def to_dict(self) -> dict:
        return json.loads(
            json.dumps({"controls": self.controls, "groups": self.groups})
        )

    def load_dict(self, d: dict, *, keep_unreadable: bool = False) -> None:
        data = json.loads(json.dumps(d.get("controls", [])))
        self.controls = [c for c in data if isinstance(c, dict)]
        self.groups = list(d.get("groups", []))
        self.unreadable = [
            (i, c) for i, c in enumerate(data) if not isinstance(c, dict)
        ]
        self.load_warnings = [
            f"Logical control {i + 1} skipped" for i, _ in self.unreadable
        ]

    def mark_saved(self) -> None:
        self.dirty = False
        self.saved += 1


class _Lines(logging.Handler):
    def __init__(self, sink: list, clean: Any) -> None:  # noqa: ANN401
        super().__init__(logging.DEBUG)
        self.sink = sink
        self.clean = clean

    def emit(self, record: logging.LogRecord) -> None:
        self.sink.append(["log", record.levelname, self.clean(record.getMessage())])


_clean_text: Any = str


def shown(value: Any) -> Any:  # noqa: ANN401
    if isinstance(value, bool):
        return value
    if isinstance(value, str):
        return _clean_text(value)
    if isinstance(value, float):
        return ["float", repr(value)]
    if isinstance(value, dict):
        return {"dict": [[str(k), shown(v)] for k, v in value.items()]}
    if isinstance(value, (list, tuple)):
        return [shown(v) for v in value]
    return value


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

    real = {
        "folder": store.folder,
        "saved": store._saved,
        "note_write": history_modules.note_write,
        "refused": module_file.report_refused,
        "signal": signal_module.signal,
    }

    class Sig:
        def __init__(self, name: str) -> None:
            self.name = name

        def emit(self, *args: object) -> None:
            out.append(["notice", self.name, [str(a) for a in args]])

    real_signal = real["signal"]

    class Fake(SimpleNamespace):
        def __getattr__(self, name: str) -> object:
            return getattr(real_signal, name)

    fake = Fake(
        **{
            n: Sig(n)
            for n in (
                "logicalDeviceReloaded",
                "logicalDeviceModified",
                "showNotification",
            )
        }
    )
    store.folder = lambda: modules  # type: ignore[assignment]
    store._saved = lambda: out.append(["saved"])  # type: ignore[assignment]
    history_modules.note_write = lambda path, text, old: out.append(  # type: ignore[assignment]
        ["history", clean(str(path)), text.replace("\r\n", "\n"), old]
    )
    module_file.report_refused = lambda damaged: out.append(  # type: ignore[assignment]
        ["refused", clean(str(damaged))]
    )
    signal_module.signal = fake  # type: ignore[assignment]
    handler = _Lines(out, clean)
    system = logging.getLogger("system")
    old_level = system.level
    system.setLevel(logging.DEBUG)
    system.addHandler(handler)

    global _clean_text
    _clean_text = clean
    ld_dir = modules / "Logical Device"

    def files(label: str) -> None:
        item: dict[str, Any] = {}
        for name in ("module.json", "device.json"):
            p = ld_dir / name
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

    old_rows = m._rows
    try:
        call("path", lambda: clean(str(m.path())))
        call("read_layout[missing]", m.read_layout)
        rows0 = FakeRows([{"uid": "z"}], ["Old"])
        call("load[missing]", m.load, rows0)
        out.append(["rows", rows0.controls, rows0.groups, rows0.saved])
        files("start")

        rows = FakeRows(
            [{"uid": "a" * 32, "type": "axis", "id": 1, "v": 1.5}, {"uid": "b" * 32}],
            ["G1", " ", "", 0, 7, True],
        )
        rows.controls.append("not a dict")  # to_dict keeps only the objects
        rows.unreadable = [(0, "junk"), (9, {"odd": [1]}), (2, 5)]
        rows.dirty = True
        call("save", m.save, rows, "S")
        out.append(["rows", rows.dirty, rows.saved])
        files("saved")
        call("save[same]", m.save, rows)
        files("saved again")
        call("read_layout", m.read_layout)

        m._rows = lambda r: rows if r is None else r  # type: ignore[assignment]
        rows.dirty = False
        call("save_if_dirty[clean]", m.save_if_dirty)
        rows.dirty = True
        call("save_if_dirty[dirty]", m.save_if_dirty, "D")

        # load: reads rows, keeps the controls it can't read, says warnings
        put = ld_dir / "module.json"
        doc = json.loads(put.read_text(encoding="utf-8"))
        doc["notes"] = ["kept"]
        put.write_text(json.dumps(doc), encoding="utf-8")
        rows2 = FakeRows()
        call("load", m.load, rows2)
        out.append(
            ["rows", rows2.controls, rows2.groups, rows2.unreadable, rows2.saved]
        )
        call("save[after load]", m.save, rows2, "L")
        files("after load")

        # odd shapes
        put.write_text(json.dumps({"logical-device": "text"}), encoding="utf-8")
        call("read_layout[text]", m.read_layout)
        put.write_text(
            json.dumps({"logical-device": {"controls": [1, {"a": 1}], "groups": "x"}}),
            encoding="utf-8",
        )
        call("read_layout[odd]", m.read_layout)

        # damaged: not JSON
        put.write_text("{ not json", encoding="utf-8")
        call("read_layout[damaged]", m.read_layout)
        call("load[damaged]", m.load, FakeRows([{"u": 1}]))
        rows.dirty = True
        call("save[damaged]", m.save, rows)
        out.append(["rows", rows.dirty])
        files("damaged")

        # nested too deeply
        put.write_text(
            '{"logical-device": ' + "[" * 4000 + "]" * 4000 + "}", encoding="utf-8"
        )
        call("read_layout[deep]", m.read_layout)
        call("load[deep]", m.load, FakeRows())
        call("save[deep]", m.save, rows)

        # a write that fails raises its own error
        put.write_text("{}", encoding="utf-8")
        real_update = store.update_path

        def boom(*_a: object, **_k: object) -> bool:
            raise PermissionError(13, "Permission denied")

        store.update_path = boom  # type: ignore[assignment]
        try:
            call("save[oserror]", m.save, rows)
        finally:
            store.update_path = real_update  # type: ignore[assignment]

        def too_deep(*_a: object, **_k: object) -> bool:
            raise RecursionError("maximum recursion depth exceeded")

        store.update_path = too_deep  # type: ignore[assignment]
        try:
            call("save[recursion]", m.save, rows)
        finally:
            store.update_path = real_update  # type: ignore[assignment]
        files("end")

        # store._reload_logical_device after the file was replaced
        out.append(["reload"])
        rows3 = FakeRows()
        m._rows = lambda r: rows3 if r is None else r  # type: ignore[assignment]
        replaced = {"logical-device": {"controls": [{"uid": "q"}, 3], "groups": ["A"]}}
        store.replace(m.path(), json.dumps(replaced).encode("utf-8"), "Library")
        out.append(["rows", rows3.controls, rows3.groups])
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
        store.folder = real["folder"]  # type: ignore[assignment]
        store._saved = real["saved"]  # type: ignore[assignment]
        history_modules.note_write = real["note_write"]  # type: ignore[assignment]
        module_file.report_refused = real["refused"]  # type: ignore[assignment]
        signal_module.signal = real["signal"]  # type: ignore[assignment]
        m._rows = old_rows  # type: ignore[assignment]
        system.removeHandler(handler)
        system.setLevel(old_level)
    return out


def main() -> None:
    sys.path.insert(0, str(Path.cwd() if "--old" in sys.argv else ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    from gremlin import logical_device_file as module

    with tempfile.TemporaryDirectory() as folder:
        record = run(module, Path(folder))
    EXPECTED.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} records to {EXPECTED}")


if __name__ == "__main__":
    main()
