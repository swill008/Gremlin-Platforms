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


def _module(  # noqa: ANN202
    monkeypatch: pytest.MonkeyPatch,
    name: str,
    path: pathlib.Path,
):
    """Loads the file as module `name`; sys.modules is restored after the test."""
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    monkeypatch.setitem(sys.modules, name, module)
    spec.loader.exec_module(module)
    return module


@pytest.fixture(autouse=True)
def _not_ci(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.delenv("GITHUB_ACTIONS", raising=False)


@pytest.fixture
def load_guard(monkeypatch):  # noqa: ANN001, ANN201
    monkeypatch.syspath_prepend(str(_ROOT / "tools"))
    return _module(monkeypatch, "load_guard", _ROOT / "tools" / "load_guard.py")


@pytest.fixture
def flake_hunt(load_guard, monkeypatch):  # noqa: ANN001, ANN201
    monkeypatch.syspath_prepend(str(_ROOT / "test"))
    return _module(
        monkeypatch, "flake_hunt_under_test", _ROOT / "tools" / "flake_hunt.py"
    )


@pytest.fixture
def run_tests(monkeypatch):  # noqa: ANN001, ANN201
    return _module(monkeypatch, "run_tests_flake", _ROOT / "test" / "run_tests.py")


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


def test_only_a_test_home_program_is_a_test_copy(load_guard) -> None:  # noqa: ANN001
    lines = [
        r"E:\deploy\gremlin.exe --test-home E:\home",
        r"C:\Python\python.exe tools/test_copy.py --test-home E:\home",
        r"pwsh -Command pytest --test-home",
        r"E:\deploy\gremlin.exe",
    ]
    assert load_guard.test_copies(lines) == [lines[0]]


def test_the_memory_floor_can_be_set_by_environment(  # noqa: ANN001
    load_guard: object,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.setenv(load_guard.MIN_FREE_ENV, "123")
    assert load_guard.min_free_mb() == 123
    monkeypatch.setenv(load_guard.MIN_FREE_ENV, "bad")
    assert load_guard.min_free_mb() == load_guard.DEFAULT_MIN_FREE_MB


def test_limits_scale_with_the_part_count(  # noqa: ANN001
    load_guard: object,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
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


def test_a_full_run_is_refused_when_the_guard_refuses(  # noqa: ANN001
    run_tests: object,
    load_guard: object,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    def must_not_run(*_a: object, **_k: object) -> None:
        raise AssertionError("a refused full run must not wait or start")

    monkeypatch.setattr(
        load_guard, "refusals", lambda *a, **k: ["only 5 MiB of memory is free"]
    )
    monkeypatch.setattr(run_tests, "_wait_for_other_run", must_not_run)
    monkeypatch.setattr(run_tests, "_run_and_report", must_not_run)
    monkeypatch.setattr(sys, "argv", ["run_tests.py"])
    assert run_tests.main() == 3
    assert "REFUSED" in capsys.readouterr().out


def test_an_unreadable_process_list_refuses_not_crashes(  # noqa: ANN001
    load_guard: object,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    def timed_out(*_a: object, **_k: object) -> None:
        raise load_guard.subprocess.TimeoutExpired("powershell", 20)

    monkeypatch.setattr(load_guard.subprocess, "run", timed_out)
    reasons = load_guard.refusals("x", 1, free=lambda: 9000)
    assert len(reasons) == 1
    assert "process list" in reasons[0]


def test_the_guard_goes_ahead_on_a_ci_runner(load_guard, monkeypatch) -> None:  # noqa: ANN001
    monkeypatch.setenv("GITHUB_ACTIONS", "true")
    assert load_guard.refusals("x", 99999, free=lambda: 1) == []


def test_the_hunt_reports_pass_rate_and_slowest_run(flake_hunt) -> None:  # noqa: ANN001
    results = iter([(True, 1.0), (False, 4.5), (True, 2.0), (True, 0.5)])
    phase = flake_hunt.hunt("t", 4, lambda _t: next(results), "alone")
    assert phase.passed == 3
    assert phase.rate == 0.75
    assert phase.slowest == 4.5
    assert "3/4" in phase.line()
    assert "4.50 s" in phase.line()


def test_the_loaded_phase_is_skipped_when_refused(  # noqa: ANN001
    flake_hunt: object,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(
        flake_hunt, "pytest_runner", lambda _limit: lambda _t: (True, 0.1)
    )
    monkeypatch.setattr(
        flake_hunt.load_guard, "refusals", lambda *a, **k: ["a test copy runs"]
    )
    assert flake_hunt.main(["t", "2"]) == 0
    out = capsys.readouterr().out
    assert "alone: 2/2" in out
    assert "skipped" in out
    assert "under load" not in out


def test_a_failing_run_gives_exit_code_one(flake_hunt, monkeypatch) -> None:  # noqa: ANN001
    monkeypatch.setattr(
        flake_hunt, "pytest_runner", lambda _limit: lambda _t: (False, 0.1)
    )
    assert flake_hunt.main(["t", "1", "--no-load"]) == 1
