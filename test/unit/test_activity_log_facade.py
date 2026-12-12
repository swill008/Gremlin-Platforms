# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Stage J1-F: `gremlin.activity_log` is a facade over the Rust owner
(core::activity_log). The same fixed run as before the move gives the same
bytes in logs.txt (CRLF line ends included) and the same results; many threads
tracing at once lose no line."""

from __future__ import annotations

import json
import sys
import threading
from pathlib import Path

import pytest

sys.path.append(".")

from gremlin import activity_log, deferred_write

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "golden_files"))
import make_activity_log_expected as golden  # noqa: E402


def test_the_lines_are_held_by_the_rust_owner() -> None:
    assert type(activity_log._owner()).__name__ == "RustActivityLog"


def test_the_run_gives_the_bytes_made_before_the_move(tmp_path: Path) -> None:
    record = golden.run(activity_log, tmp_path)
    expected = json.loads(golden.EXPECTED.read_text(encoding="utf-8"))
    got = json.loads(json.dumps(record))
    for index, (want, have) in enumerate(zip(expected, got, strict=False)):
        assert have == want, f"record {index}: {have!r} != {want!r}"
    assert len(got) == len(expected)


def test_threads_tracing_while_the_file_is_written_lose_no_line(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    dest = tmp_path / "logs.txt"
    monkeypatch.setattr(activity_log, "log_path", lambda: dest)
    monkeypatch.setattr(deferred_write, "_scheduler", lambda: None)
    deferred_write._pending.pop("activity-log", None)
    activity_log._buffer.clear()

    def work(number: int) -> None:
        for step in range(100):
            activity_log.trace("READ", "T", f"w{number}", tmp_path / f"{step}.json")
            if step % 10 == 0:
                activity_log.flush()

    workers = [threading.Thread(target=work, args=(n,)) for n in range(6)]
    for worker in workers:
        worker.start()
    for worker in workers:
        worker.join(30)
    activity_log.flush()
    deferred_write._pending.pop("activity-log", None)
    lines = dest.read_bytes().decode("utf-8").split("\r\n")
    assert len([line for line in lines if line]) == 600
