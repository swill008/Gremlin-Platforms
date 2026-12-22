# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The flaky-test and load tools: tools/flake_hunt.py, tools/load_guard.py and
test/run_tests.py's part count and full-run guard (future spec, flaky-test and
load tools)."""

from __future__ import annotations

import importlib.util
import pathlib
import sys

import pytest

_ROOT = pathlib.Path(__file__).parents[2]


def _module(name: str, path: pathlib.Path):  # noqa: ANN202
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def load_guard():  # noqa: ANN201
    sys.path.insert(0, str(_ROOT / "tools"))
    return _module("load_guard", _ROOT / "tools" / "load_guard.py")


@pytest.fixture
def flake_hunt(load_guard):  # noqa: ANN001, ANN201
    return _module("flake_hunt_under_test", _ROOT / "tools" / "flake_hunt.py")


@pytest.fixture
def run_tests():  # noqa: ANN201
    return _module("run_tests_flake", _ROOT / "test" / "run_tests.py")


def test_low_free_memory_is_refused(load_guard) -> None:  # noqa: ANN001
    reasons = load_guard.refusals("x", 4000, free=lambda: 1000, copies=lambda: [])
    assert len(reasons) == 1
    assert "1000 MiB" in reasons[0]
    assert load_guard.refusals("x", 4000, free=lambda: 9000, copies=lambda: []) == []


def test_a_running_test_copy_is_refused(load_guard) -> None:  # noqa: ANN001
    copy = r"E:\deploy\gremlin.exe --test-home E:\RustBuild\mem\home1"
    reasons = load_guard.refusals("x", 1, free=lambda: 9000, copies=lambda: [copy])
    assert len(reasons) == 1
    assert "test copy" in reasons[0]
    with pytest.raises(load_guard.LoadRefused):
        load_guard.require("x", 1, free=lambda: 9000, copies=lambda: [copy])


def test_only_a_program_started_with_test_home_is_a_test_copy(load_guard) -> None:  # noqa: ANN001
    lines = [
        r"E:\deploy\gremlin.exe --test-home E:\home",
        r"C:\Python\python.exe tools/test_copy.py --test-home E:\home",
        r"pwsh -Command pytest --test-home",
        r"E:\deploy\gremlin.exe",
    ]
    assert load_guard.test_copies(lines) == [lines[0]]


def test_the_memory_floor_can_be_set_by_environment(load_guard, monkeypatch) -> None:  # noqa: ANN001
    monkeypatch.setenv(load_guard.MIN_FREE_ENV, "123")
    assert load_guard.min_free_mb() == 123
    monkeypatch.setenv(load_guard.MIN_FREE_ENV, "bad")
    assert load_guard.min_free_mb() == load_guard.DEFAULT_MIN_FREE_MB


def test_limits_scale_with_the_part_count(load_guard, monkeypatch) -> None:  # noqa: ANN001
    monkeypatch.setenv(load_guard.PARTS_ENV, "16")
    assert load_guard.scale_limit(10, cores=8) == 20
    monkeypatch.setenv(load_guard.PARTS_ENV, "4")
    assert load_guard.scale_limit(10, cores=8) == 10
    monkeypatch.setenv(load_guard.PARTS_ENV, "junk")
    assert load_guard.scale_limit(10, cores=8) == 10


def test_a_part_gets_the_part_count(run_tests) -> None:  # noqa: ANN001
    part = run_tests.Part("unit-1", "test/unit", [])
    part.of = 9
    assert run_tests._child_env(part)["GREMLIN_TEST_PARTS"] == "9"


def test_a_full_run_is_refused_when_the_guard_refuses(run_tests, monkeypatch, capsys) -> None:  # noqa: ANN001
    sys.path.insert(0, str(_ROOT / "tools"))
    guard = _module("load_guard", _ROOT / "tools" / "load_guard.py")
    monkeypatch.setattr(guard, "refusals", lambda *a, **k: ["only 5 MiB of memory is free"])
    monkeypatch.setattr(sys, "argv", ["run_tests.py"])
    assert run_tests.main() == 3
    assert "REFUSED" in capsys.readouterr().out


def test_the_hunt_reports_pass_rate_and_slowest_run(flake_hunt) -> None:  # noqa: ANN001
    results = iter([(True, 1.0), (False, 4.5), (True, 2.0), (True, 0.5)])
    phase = flake_hunt.hunt("t", 4, lambda _t: next(results), "alone")
    assert phase.passed == 3
    assert phase.rate == 0.75
    assert phase.slowest == 4.5
    assert "3/4" in phase.line()
    assert "4.50 s" in phase.line()


def test_the_loaded_phase_is_skipped_when_refused(flake_hunt, monkeypatch, capsys) -> None:  # noqa: ANN001
    monkeypatch.setattr(flake_hunt, "pytest_runner", lambda _limit: (lambda _t: (True, 0.1)))
    monkeypatch.setattr(flake_hunt.load_guard, "refusals", lambda *a, **k: ["a test copy runs"])
    assert flake_hunt.main(["t", "2"]) == 0
    out = capsys.readouterr().out
    assert "alone: 2/2" in out
    assert "skipped" in out
    assert "under load" not in out


def test_a_failing_run_gives_exit_code_one(flake_hunt, monkeypatch) -> None:  # noqa: ANN001
    monkeypatch.setattr(flake_hunt, "pytest_runner", lambda _limit: (lambda _t: (False, 0.1)))
    assert flake_hunt.main(["t", "1", "--no-load"]) == 1
