# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-E: `gremlin.logical_device_file` is a facade over the Rust owner of the
Logical Device's file (core::logical_store::LogicalFile). The same fixed run as
before the move (results, errors, file bytes, notices, History records, error
dialog calls, log lines, the store's reload, in order) gives the same record; a
write made while another thread reads the file never shows a torn file."""

from __future__ import annotations

import json
import sys
import threading
from pathlib import Path

import pytest

sys.path.append(".")

from gremlin import history_modules
from gremlin import logical_device_file as ldf
from gremlin.modules import store

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_logical_file_facade_expected as golden  # noqa: E402


def test_the_file_is_held_by_the_rust_owner() -> None:
    assert type(ldf._files()).__name__ == "RustLogicalFile"


def test_the_run_gives_the_record_made_before_the_move(tmp_path: Path) -> None:
    folder = tmp_path / "golden"
    folder.mkdir()
    record = golden.run(ldf, folder)
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    got = json.loads(json.dumps(record))
    for index, (want, have) in enumerate(zip(expected, got, strict=False)):
        assert have == want, f"record {index}: {have!r} != {want!r}"
    assert len(got) == len(expected)


def test_saves_while_another_thread_reads_never_show_a_torn_file(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    folder = tmp_path / "modules"
    folder.mkdir()
    monkeypatch.setenv("USERPROFILE", str(tmp_path / "home"))
    monkeypatch.setattr(store, "folder", lambda: folder)
    monkeypatch.setattr(store, "_saved", lambda: None)
    monkeypatch.setattr(history_modules, "note_write", lambda *a: None)
    rows = golden.FakeRows([{"uid": "a"}], ["G"])
    ldf.save(rows)
    stop = threading.Event()
    torn: list[str] = []

    def reader() -> None:
        while not stop.is_set():
            try:
                json.loads(ldf.path().read_text(encoding="utf-8"))
            except ValueError as e:
                torn.append(str(e))

    watcher = threading.Thread(target=reader)
    watcher.start()
    try:
        for n in range(40):
            rows.controls = [{"uid": f"u{n}"}]
            assert ldf.save(rows) is True
    finally:
        stop.set()
        watcher.join(10)
    assert not torn
    assert ldf.read_layout()["controls"] == [{"uid": "u39"}]
