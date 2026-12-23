# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/soak.py: the soak runner (spec 13 soak runner, 02 test tools). No program is
started: a fake copy answers the control calls and the clock and sleep are fakes."""

import argparse
import pathlib
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Self

import pytest

TOOLS = pathlib.Path(__file__).resolve().parents[2] / "tools"
sys.path.insert(0, str(TOOLS))
sys.path.insert(0, str(TOOLS / "gremlin_mcp"))

import soak  # noqa: E402  # pyright: ignore[reportMissingImports]

MIB = soak.MIB


class FakeCopy:
    """Answers the calls the runner makes; each round adds `leak` bytes and a thread."""

    def __init__(self, leak_bytes: object = 0, leak_threads: object = False) -> None:
        self.calls: list[tuple[str, dict]] = []
        self.private = 100 * MIB
        self.leak_bytes, self.leak_threads = leak_bytes, leak_threads
        self.extra = 0
        self.shown: list[str] = []
        self.closed = ["History"]  # closed tool windows stay listed, hidden
        self.pending = ["Options", "History"] * 50

    def call(self, name: object, args: dict | None = None) -> object:
        self.calls.append((name, args or {}))
        if name == "perf.memory":
            self.private += self.leak_bytes
            return {"process": {"private_bytes": self.private}}
        if name == "threads.list":
            if self.leak_threads:
                self.extra += 1
            threads = [{"name": "input", "alive": True}] + [
                {"name": "worker", "alive": True}
            ] * self.extra
            return {"threads": threads}
        if name == "qml.objects.now":
            return {"total": 500}
        if name == "window.open":
            self.shown.append(self.pending.pop(0))
            return {"ran": True}
        if name == "window.close":
            self.shown.remove(args["window"])
            return {}
        if name == "window.list":
            hidden = [{"title": t, "visible": False} for t in self.closed]
            return hidden + [{"title": t, "visible": True} for t in self.shown]
        return {}


def _args(**kw: object) -> argparse.Namespace:
    base = dict(
        window=["tools.options"],
        hours=0.0,
        rounds=6,
        run=False,
        device=None,
        button=1,
        step_wait=0,
        round_wait=0,
    )
    base.update(kw)
    return SimpleNamespace(**base)


def test_slope_is_the_change_per_round() -> None:
    assert soak.slope([1, 3, 5, 7]) == pytest.approx(2.0)
    assert soak.slope([4, 4, 4]) == 0.0
    assert soak.slope([9]) == 0.0


def test_flat_series_is_not_a_leak_and_growing_series_is() -> None:
    flat = soak.analyse([200, 100, 100, 100, 100], 0.5)
    assert flat["verdict"].startswith("flat")
    grows = soak.analyse([100, 101, 102, 103, 104], 0.5)
    assert "leak" in grows["verdict"]


def test_too_few_rounds_say_so() -> None:
    assert "too few" in soak.analyse([1, 2], 0.5)["verdict"]
    assert soak.analyse([], 0.5)["verdict"] == "no rounds"


def test_soak_reads_memory_threads_and_objects_each_round() -> None:
    copy = FakeCopy(leak_bytes=2 * MIB, leak_threads=True)
    samples = soak.soak(copy, _args(rounds=5), sleep=lambda _s: None)
    assert len(samples) == 5
    names = [n for n, _ in copy.calls]
    for call in ("perf.memory", "threads.list", "qml.objects.now"):
        assert names.count(call) == 5
    result = soak.summarise(samples)
    assert "leak" in result["memory"]["verdict"]
    assert "leak" in result["threads"]["verdict"]
    assert result["objects"]["verdict"].startswith("flat")
    assert result["grown_threads"][0]["name"] == "worker"


def test_every_window_is_opened_and_closed_each_round_and_a_run_only_when_asked() -> (
    None
):
    copy = FakeCopy()
    soak.soak(copy, _args(rounds=2, window=["a", "b"]), sleep=lambda _s: None)
    names = [n for n, _ in copy.calls]
    assert names.count("window.open") == 4 and names.count("window.close") == 4
    assert "run.start" not in names
    copy2 = FakeCopy()
    soak.soak(copy2, _args(rounds=1, run=True, device="Stick"), sleep=lambda _s: None)
    seq = [
        (n, a.get("value")) for n, a in copy2.calls if n.startswith(("run.", "input."))
    ]
    assert seq == [
        ("run.start", None),
        ("input.simulate", True),
        ("input.simulate", False),
        ("run.stop", None),
    ]


def test_hours_stop_the_rounds_on_the_clock() -> None:
    now = [0.0]
    copy = FakeCopy()

    def sleep(s: object) -> None:
        now[0] += 600.0

    samples = soak.soak(
        copy, _args(rounds=0, hours=1.0), sleep=sleep, clock=lambda: now[0]
    )
    assert 1 <= len(samples) < 50


def test_ctrl_c_keeps_the_rounds_read() -> None:
    copy = FakeCopy()
    count = [0]

    def sleep(_s: object) -> None:
        count[0] += 1
        if count[0] > 12:
            raise KeyboardInterrupt

    samples = soak.soak(copy, _args(rounds=100), sleep=sleep)
    assert samples


def test_main_refuses_a_device_without_a_run_and_no_stop_condition() -> None:
    with pytest.raises(SystemExit):
        soak.main(["--home", "E:/x"])
    with pytest.raises(SystemExit):
        soak.main(["--home", "E:/x", "--rounds", "3", "--device", "Stick"])


def test_banner_is_printed_three_times_and_the_copy_starts_through_test_copy(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    started = {}

    class Ctx(FakeCopy):
        def __enter__(self) -> Self:
            return self

        def __exit__(self, *_: object) -> None:
            return None

    def fake_start(home: Path, **kw: object) -> Ctx:
        started.update(home=home, **kw)
        return Ctx()

    monkeypatch.setattr(soak.test_copy, "start", fake_start)
    assert (
        soak.main(
            [
                "--home",
                "E:/x/soak",
                "--rounds",
                "4",
                "--step-wait",
                "0",
                "--round-wait",
                "0",
            ]
        )
        == 0
    )
    out = capsys.readouterr().out
    assert out.count("LOAD TEST STARTING") == 3
    assert started["home"] == "E:/x/soak" and "args" not in started


def test_each_round_closes_the_windows_it_opened_not_a_hidden_one() -> None:
    copy = FakeCopy()
    soak.run_round(
        copy, _args(window=["tools.options", "tools.history"]), sleep=lambda _s: None
    )
    soak.run_round(
        copy, _args(window=["tools.options", "tools.history"]), sleep=lambda _s: None
    )
    closed = [a["window"] for n, a in copy.calls if n == "window.close"]
    assert closed == ["Options", "History", "Options", "History"]
    assert copy.shown == []
