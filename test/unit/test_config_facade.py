# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-F: `gremlin.config.Configuration` is a facade over the Rust settings
owner (core::config::Config). The same fixed run as before the move (results,
errors, file bytes, trace calls, History records, log lines, notices) gives
the same record; two threads can write at once; the owner is the one writer."""

from __future__ import annotations

import json
import sys
import threading
from collections.abc import Iterator
from pathlib import Path

import pytest

sys.path.append(".")

import gremlin.config
from gremlin.common import SingletonMetaclass
from gremlin.types import PropertyType

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_config_facade_expected as golden  # noqa: E402


@pytest.fixture
def fresh(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> Iterator[gremlin.config.Configuration]:
    SingletonMetaclass._instances.pop(gremlin.config.Configuration, None)
    monkeypatch.setattr(gremlin.config, "_config_file_path", str(tmp_path / "c.json"))
    monkeypatch.setattr(gremlin.config, "_damaged_copy", "")
    yield gremlin.config.Configuration()
    SingletonMetaclass._instances.pop(gremlin.config.Configuration, None)


def test_the_settings_are_held_by_the_rust_owner(
    fresh: gremlin.config.Configuration,
) -> None:
    assert type(fresh._owner).__name__ == "RustConfig"
    assert fresh._owner.path() == gremlin.config._config_file_path


def test_the_run_gives_the_record_made_before_the_move(tmp_path: Path) -> None:
    folder = tmp_path / "golden"
    folder.mkdir()
    record = golden.run(gremlin.config, folder)
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    got = json.loads(json.dumps(record))
    for index, (want, have) in enumerate(zip(expected, got, strict=False)):
        assert have == want, f"record {index}: {have!r} != {want!r}"
    assert len(got) == len(expected)


def test_two_threads_changing_settings_lose_no_change(
    fresh: gremlin.config.Configuration,
) -> None:
    for number in range(8):
        fresh.register(
            "t", "g", f"n{number}", PropertyType.Int, 0, "", {"min": 0, "max": 9999}
        )
    errors: list[BaseException] = []

    def work(number: int) -> None:
        try:
            for value in range(1, 200):
                fresh.set("t", "g", f"n{number}", value)
                assert fresh.value("t", "g", f"n{number}") == value
        except BaseException as e:  # noqa: BLE001
            errors.append(e)

    threads = [threading.Thread(target=work, args=(n,)) for n in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join(30)
    assert not errors
    fresh.save_now()
    saved = json.loads(
        Path(gremlin.config._config_file_path).read_text(encoding="utf-8")
    )
    assert {name: entry["value"] for name, entry in saved["t"]["g"].items()} == {
        f"n{n}": "199" for n in range(8)
    }


def test_a_save_while_other_threads_change_writes_a_whole_file(
    fresh: gremlin.config.Configuration,
) -> None:
    fresh.register("t", "g", "n", PropertyType.Int, 0, "", {"min": 0, "max": 99999})
    stop = threading.Event()
    # Only this thread writes the file (two writers of one temporary file
    # raced before the move as well); the other thread changes the settings.
    fresh.save = lambda: None  # type: ignore[method-assign]

    def change() -> None:
        value = 0
        while not stop.is_set():
            value += 1
            fresh.set("t", "g", "n", value)

    worker = threading.Thread(target=change)
    worker.start()
    try:
        for _ in range(50):
            fresh.save_now()
            saved = json.loads(
                Path(gremlin.config._config_file_path).read_text(encoding="utf-8")
            )
            assert int(saved["t"]["g"]["n"]["value"]) >= 0
    finally:
        stop.set()
        worker.join(10)
