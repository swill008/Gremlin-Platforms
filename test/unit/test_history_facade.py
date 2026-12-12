# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""J1-F2: gremlin.history over core::history (D-RUST-J-HANDOVER).

The golden run (test/golden_files/make_history_facade_expected.py) was made
by the Python module before the move; the facade must give the same entries,
the same file bytes after the clean-up and Clear History, the same results,
errors and titles. The races drive the real writer thread: two threads
recording at once, a record while a Restore's group is open, and quit with
an entry still queued.
"""

from __future__ import annotations

import importlib.util
import json
import logging
import os
import sys
import threading
import time
from collections.abc import Iterator
from pathlib import Path
from types import ModuleType

import pytest

from gremlin import history, rust_ui

ROOT = Path(__file__).resolve().parents[2]
GOLDEN = ROOT / "test" / "golden_files"
# What the golden run replaces on the module; put back after it.
_SEAMS = ("folder", "clock", "_pruned", "_limits", "_profile_running", "_closing")


def _generator() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "make_history_facade_expected", GOLDEN / "make_history_facade_expected.py"
    )
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["make_history_facade_expected"] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def seams() -> Iterator[None]:
    saved = {name: getattr(history, name) for name in _SEAMS}
    listeners = list(history._cleared_listeners)
    yield
    for name, value in saved.items():
        setattr(history, name, value)
    history._cleared_listeners[:] = listeners


def test_the_facade_matches_the_python_module(seams: None, tmp_path: Path) -> None:
    make = _generator()
    result = make.run(history, tmp_path)
    got = json.dumps(result, indent=1, ensure_ascii=True, allow_nan=True) + "\n"
    expected = make.EXPECTED.read_text(encoding="utf-8")
    if got != expected:
        want = json.loads(expected)
        mine = json.loads(got)
        for key in want:
            assert json.dumps(mine.get(key), allow_nan=True) == json.dumps(
                want[key], allow_nan=True
            ), key
    assert got == expected


def test_the_rules_are_the_rust_owners(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """The writer, the clean-up and the reads are core::history's (the old
    module wrote on a Python thread and never asked gremlin_ui)."""
    folder = tmp_path / "history"
    folder.mkdir()
    monkeypatch.setattr(history, "folder", lambda: folder)
    monkeypatch.setattr(history, "_limits", lambda: (90, 20))
    line = json.dumps({"id": "a", "at": 1.0, "area": "settings"}) + "\n"
    (folder / "settings.jsonl").write_text(line, encoding="utf-8")
    real = rust_ui.load()
    asked: list[str] = []

    class Spy:
        def __getattr__(self, name: str) -> object:
            asked.append(name)
            return getattr(real, name)

    monkeypatch.setattr(rust_ui, "load", Spy)
    history.prune()
    assert "history_prune" in asked
    # An entry from 1970 is past 90 days: the Rust rule dropped it.
    assert (folder / "settings.jsonl").read_text(encoding="utf-8") == ""
    asked.clear()
    assert history._parse(line + "{damaged\n") == [json.loads(line)]
    assert asked == ["history_parse"]
    monkeypatch.setattr(history, "_pruned", True)
    history.record("settings", "Changed X", {}, 1, 2)
    assert "history_record" in asked
    history.flush()
    assert not hasattr(history, "later") and not hasattr(history, "_queue")


# --- races on the real writer -------------------------------------------------


@pytest.fixture
def store(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Iterator[Path]:
    folder = tmp_path / "history"
    monkeypatch.setattr(history, "folder", lambda: folder)
    monkeypatch.setattr(history, "_pruned", True)
    yield folder
    history.flush()


def _wait_for_writer() -> None:
    deadline = time.monotonic() + 5
    while history.writer_running() and time.monotonic() < deadline:
        time.sleep(0.02)


def _lines(path: Path) -> list[dict]:
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]


def test_two_threads_recording_lose_nothing(store: Path) -> None:
    ids: dict[str, list[str]] = {"a": [], "b": []}
    start = threading.Barrier(2)

    def record(name: str) -> None:
        start.wait(5)
        for i in range(150):
            ids[name].append(history.record("settings", f"{name}{i}", {}, i, i + 1))

    threads = [threading.Thread(target=record, args=(n,)) for n in ids]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(10)
    _wait_for_writer()
    written = _lines(store / "settings.jsonl")
    assert len(written) == 300
    # Each thread's entries are written in the order it recorded them.
    for name, recorded in ids.items():
        assert [e["id"] for e in written if e["title"].startswith(name)] == recorded
    assert len(history.entries("settings")) == 300


def test_a_record_while_a_restore_is_open_stays_its_own(store: Path) -> None:
    original = history.record("settings", "Changed X", {}, 1, 2)
    _wait_for_writer()
    opened = threading.Event()
    other_done = threading.Event()
    other: list[str] = []

    def other_thread() -> None:
        opened.wait(5)
        other.append(history.record("settings", "Changed Y", {}, 3, 4))
        other_done.set()

    thread = threading.Thread(target=other_thread)
    thread.start()
    token = history.begin_group(
        "Restored: Changed X",
        "settings",
        extra={"of": original, "restore": "before"},
    )
    opened.set()
    history.record("settings", "Changed X", {}, 2, 1)
    assert other_done.wait(5)
    history.end_group(token)
    thread.join(5)
    _wait_for_writer()
    by_id = {e["id"]: e for e in history.entries("settings")}
    assert by_id[other[0]]["title"] == "Changed Y" and "of" not in by_id[other[0]]
    restores = [e for e in by_id.values() if e.get("of") == original]
    assert len(restores) == 1
    assert restores[0]["title"] == "Restored: Changed X"
    assert len(by_id) == 3


def test_quit_writes_a_queued_entry_and_later_ones_at_once(
    store: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(history, "_closing", False)
    first = history.record("profile", "Saved a", {}, None, None)
    # close() right away: the writer may not have taken it yet.
    history.close()
    assert [e["id"] for e in _lines(store / "profile.jsonl")] == [first]
    after = history.record("profile", "Saved b", {}, None, None)
    # Written at once, no writer started.
    assert [e["id"] for e in _lines(store / "profile.jsonl")] == [first, after]
    assert not history.writer_running()


def test_clear_while_writing_waits_and_keeps_nothing_old(store: Path) -> None:
    """Clear History while the writer writes: it waits for the entry in
    hand (Python's lock, no give-up), deletes everything before, then its
    own "History cleared" entry; what comes after is written after it."""
    for i in range(50):
        history.record("settings", f"Before {i}", {}, i, i + 1)
    result = history.clear_all()
    assert result["ok"], result
    after = history.record("settings", "After", {}, 1, 2)
    _wait_for_writer()
    history.flush()
    found = history.entries()
    titles = [e["title"] for e in found]
    assert "History cleared" in titles and after in [e["id"] for e in found]
    # Each earlier entry is either deleted or written before the clearing:
    # none lands after it in its file.
    lines = (
        _lines(store / "settings.jsonl") if (store / "settings.jsonl").is_file() else []
    )
    assert all(not e["title"].startswith("Before") for e in lines[: len(lines)])


def test_prune_while_writing_loses_no_new_entry(
    store: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The clean-up beside the writer: it holds the files while it rewrites
    them, so an entry written meanwhile is never cut or lost."""
    old = json.dumps({"id": "old", "at": 1.0, "area": "settings"}) + "\n"
    store.mkdir(parents=True, exist_ok=True)
    (store / "settings.jsonl").write_text(old, encoding="utf-8")
    monkeypatch.setattr(history, "_limits", lambda: (90, 20))
    done = threading.Event()

    def recorder() -> None:
        for i in range(100):
            history.record("settings", f"New {i}", {}, i, None)
        done.set()

    thread = threading.Thread(target=recorder)
    thread.start()
    for _ in range(5):
        history.prune()
    assert done.wait(10)
    thread.join(5)
    _wait_for_writer()
    history.flush()
    history.prune()
    written = _lines(store / "settings.jsonl")
    assert [e["title"] for e in written] == [f"New {i}" for i in range(100)]


def test_an_edit_after_recording_never_reaches_the_entry(store: Path) -> None:
    """Page 08 section 10 (J1-F2): an entry keeps what was recorded. The
    Python writer of 4cb9187a wrote the objects as they were at write time,
    so an edit made after record() (here inside a group, written when it
    ends) leaked into the earlier entry."""
    after = {"value": 1}
    token = history.begin_group("Changed it", "settings")
    history.record("settings", "Changed it", {}, None, after)
    after["value"] = 2
    history.end_group(token)
    _wait_for_writer()
    history.flush()
    found = [e for e in history.entries("settings") if e["title"] == "Changed it"]
    assert [e["after"] for e in found] == [{"value": 1}]


def test_a_file_replaced_under_its_name_is_read_again(store: Path) -> None:
    """The read cache tells a file replaced under its name by its file id,
    as Python's st_ino: same size or more and the same last lines, but
    another file, is read from its start."""
    pad = "x" * 100

    def line(eid: str, at: float) -> str:
        return json.dumps({"id": eid, "at": at, "area": "settings", "pad": pad}) + "\n"

    store.mkdir(parents=True, exist_ok=True)
    path = store / "settings.jsonl"
    path.write_text(line("a", 1.0) + line("b", 2.0), encoding="utf-8")
    assert [e["id"] for e in history.entries("settings")] == ["b", "a"]
    other = store / "settings.jsonl.new"
    other.write_text(line("z", 1.0) + line("b", 2.0) + line("c", 3.0), encoding="utf-8")
    other.replace(path)
    assert [e["id"] for e in history.entries("settings")] == ["c", "b", "z"]


def test_a_folder_that_cant_be_made_is_a_warning_when_written(
    store: Path, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """As Python's writer: the folder is asked for when the entry is
    written; one that can't be made is a warning naming the area file, and
    an "error" line in the activity log, never an error out of record()."""
    from gremlin import activity_log

    def no_folder() -> Path:
        raise PermissionError("can't make the history folder")

    monkeypatch.setattr(history, "folder", no_folder)
    activity_log._buffer.clear()
    with caplog.at_level(logging.WARNING, logger="system"):
        history.record("settings", "Changed X", {}, 1, 2)
        _wait_for_writer()
        deadline = time.monotonic() + 5
        wanted = (
            "History: could not write settings.jsonl: can't make the history folder"
        )
        while time.monotonic() < deadline and wanted not in caplog.text:
            time.sleep(0.02)
    assert wanted in caplog.text
    log = store.parent / "activity.txt"
    activity_log._owner().write_to(str(log))
    shown = os.path.normcase(os.path.abspath("settings.jsonl"))
    assert log.read_text(encoding="utf-8").splitlines() == [
        f"SAVE | History | record | {shown} | error"
    ]
