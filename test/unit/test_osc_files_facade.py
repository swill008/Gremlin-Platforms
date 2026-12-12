# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-E: `gremlin.osc_device_file` is a facade over the Rust owner of OSC's
file (core::osc_files::OscFiles). The same fixed run as before the move (results,
errors, the cleaners over their corpora, the file bytes, trace lines with their
keywords, notices, History records, error-dialog calls, in order) gives the same
record; two writers at once lose no change; a layout held while the file changes;
the owner is the one writer."""

from __future__ import annotations

import json
import sys
import threading
from pathlib import Path

import pytest

sys.path.append(".")

from gremlin import history_modules
from gremlin import osc_device_file as odf
from gremlin.modules import store

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_osc_files_facade_expected as golden  # noqa: E402


def test_the_file_is_held_by_the_rust_owner() -> None:
    assert type(odf._files()).__name__ == "RustOscFiles"


def test_the_run_gives_the_record_made_before_the_move(tmp_path: Path) -> None:
    folder = tmp_path / "golden"
    folder.mkdir()
    record = golden.run(odf, folder)
    record += [["reload"], *golden.reload_run(odf, folder)]
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    got = json.loads(json.dumps(record))
    for index, (want, have) in enumerate(zip(expected, got, strict=False)):
        assert have == want, f"record {index}: {have!r} != {want!r}"
    assert len(got) == len(expected)


@pytest.fixture
def modules(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setenv("USERPROFILE", str(tmp_path / "home"))
    monkeypatch.setattr(store, "folder", lambda: folder)
    monkeypatch.setattr(store, "_saved", lambda: None)
    monkeypatch.setattr(history_modules, "note_write", lambda *a: None)
    return folder


def test_two_writers_at_once_leave_a_whole_file_and_never_hang(modules: Path) -> None:
    """The module's own rule is "main thread only": two writers each read the
    file fresh and write it back, so one list's write can be lost to the other's
    (as before the move). What must hold: no hang, no error, never a torn file,
    and each list ends as one of the values written."""
    errors: list[BaseException] = []
    seen_torn: list[str] = []
    stop = threading.Event()

    def feedback() -> None:
        try:
            for n in range(25):
                odf.write_feedback([{"id": f"f{n}", "address": f"/a{n}"}], "A")
        except BaseException as e:  # noqa: BLE001
            errors.append(e)

    def targets() -> None:
        try:
            for n in range(25):
                odf.write_targets([{"id": f"t{n}", "name": f"N{n}"}], "B")
        except BaseException as e:  # noqa: BLE001
            errors.append(e)

    def reader() -> None:
        while not stop.is_set():
            try:
                json.loads(odf.path().read_text(encoding="utf-8"))
            except FileNotFoundError:
                continue
            except ValueError as e:
                seen_torn.append(str(e))

    watcher = threading.Thread(target=reader)
    watcher.start()
    threads = [threading.Thread(target=feedback), threading.Thread(target=targets)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(60)
    stop.set()
    watcher.join(10)
    assert not any(thread.is_alive() for thread in threads)
    assert not errors
    assert not seen_torn
    assert [r["id"] for r in odf.read_feedback()] in [[f"f{n}"] for n in range(25)] + [
        []
    ]
    assert [t["id"] for t in odf.read_targets()] in [[f"t{n}"] for n in range(25)] + [
        [odf.default_target()["id"]]
    ]


def test_the_store_callback_runs_with_no_rust_lock_held(
    modules: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A write made from inside the store's own callback (Python calls back into
    the owner while the owner is inside update_path) does not hang."""
    seen: list[bool] = []
    real = store.update_path

    def wrapped(path: Path, change: object, who: str, **kwargs: object) -> bool:
        seen.append(odf.read_server()["port"] == 8001)
        return real(path, change, who, **kwargs)  # type: ignore[arg-type]

    monkeypatch.setattr(store, "update_path", wrapped)
    assert odf.write_server({"port": 9100}, "T") is True
    assert seen == [True]
    assert odf.read_server()["port"] == 9100


def test_a_held_layout_is_kept_while_the_file_changes(modules: Path) -> None:
    """A page that read the file earlier (names_loaded) and a Module Setup write
    in between: the save writes only the names the page changed."""
    rows = golden.FakeRows(
        [{"uid": "a" * 32, "type": "button", "id": 1, "label": "/a"}]
    )
    odf.save(rows)
    held = dict(rows.names_loaded)
    doc = json.loads(odf.path().read_text(encoding="utf-8"))
    doc["claim"] = {"friendly": {"osc:" + "b" * 32: "Other"}}
    odf.path().write_text(json.dumps(doc), encoding="utf-8")
    rows.names = {"osc:" + "a" * 32: "Mine"}
    rows.names_loaded = held
    assert odf.save(rows) is True
    friendly = json.loads(odf.path().read_text(encoding="utf-8"))["claim"]["friendly"]
    assert friendly == {"osc:" + "b" * 32: "Other", "osc:" + "a" * 32: "Mine"}


def test_a_raising_trace_stops_the_write_where_python_stopped(
    modules: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The trace line follows the write and comes before the notice: a trace that
    raises leaves the file written, raises its own error out of write_server and says
    nothing (as before the move)."""
    import gremlin.signal as signal_module

    said: list[str] = []

    class Sig:
        def emit(self) -> None:
            said.append("emit")

    class Boom:
        def osc(self, *_a: object, **_k: object) -> None:
            raise KeyError("trace broke")

        def osc_on(self, _area: str) -> bool:
            return True

    real = signal_module.signal
    monkeypatch.setattr(
        signal_module,
        "signal",
        type(
            "S",
            (),
            {
                "oscServerSettingsChanged": Sig(),
                "__getattr__": lambda s, n: getattr(real, n),
            },
        )(),
    )
    monkeypatch.setattr(odf, "trace", Boom())
    with pytest.raises(KeyError, match="trace broke"):
        odf.write_server({"port": 9100}, "T")
    assert said == []
    assert json.loads(odf.path().read_text(encoding="utf-8"))["server"]["port"] == 9100
