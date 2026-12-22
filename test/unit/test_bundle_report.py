# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/bundle_report.py: summary, search and compare over a built zip. Pure text, no Qt."""

# ruff: noqa: E501
from __future__ import annotations

import importlib.util
import json
import sys
import zipfile
from pathlib import Path

import pytest

_PATH = Path(__file__).resolve().parents[2] / "tools" / "bundle_report.py"
_spec = importlib.util.spec_from_file_location("bundle_report", _PATH)
br = importlib.util.module_from_spec(_spec)
sys.modules["bundle_report"] = br
_spec.loader.exec_module(br)

README = """\
Gremlin-Platforms diagnostics
Made: 2026-12-22 10:00:00

Doctor: 1 ok, 1 warning, 1 problem
  problem  logs: system.log holds an error
  warning  folders: data folder is large

Contents:
  README.txt (1 KB)
"""
SYSTEM = """\
2026-12-22 09:00:00    WARNING The last run did not end cleanly (started 2026-12-21 20:00:00, newest dump crash-1.dmp)
2026-12-22 09:00:05       INFO Started
2026-12-22 09:30:00      ERROR Something broke in the helper
"""
TRACE = """\
10:00:00.000  -  EVENT  Tracing on
10:00:01.000  Process  MEMORY  private 100 MiB · working set 90 MiB
10:00:02.000  Process  MEMORY  private 140 MiB · working set 120 MiB
"""
ENV_OLD = {"driver": {"vjoy": "2.1.9"}, "screens": 1}
ENV_NEW = {"driver": {"vjoy": "2.2.0"}, "screens": 2}


def make_zip(path: Path) -> Path:
    files = {
        "README.txt": README,
        "versions.json": json.dumps({"version": "2.0.7", "windows": "11"}),
        "logs/system.log": SYSTEM,
        "logs/trace.log": TRACE,
        "logs/start-environments.jsonl": json.dumps(ENV_OLD) + "\n" + json.dumps(ENV_NEW) + "\n",
    }
    with zipfile.ZipFile(path, "w") as zf:
        for name, text in files.items():
            zf.writestr(name, text)
    return path


def test_summary_has_every_section(tmp_path: Path) -> None:
    text = br.summary(br.load(make_zip(tmp_path / "a.zip")))
    assert "Made: 2026-12-22 10:00:00" in text
    assert "Doctor: 1 ok, 1 warning, 1 problem" in text
    assert "problem  logs: system.log holds an error" in text
    assert "did not end cleanly" in text and "crash-1.dmp" in text
    assert "version: 2.0.7" in text
    # the newest start's environment, not the first
    assert "driver.vjoy: 2.2.0" in text and "2.1.9" not in text
    assert "ERROR 1" in text and "Something broke in the helper" in text
    assert "2 MEMORY lines" in text and "private 140 MiB" in text


def test_summary_says_what_is_missing(tmp_path: Path) -> None:
    path = tmp_path / "bare.zip"
    with zipfile.ZipFile(path, "w") as zf:
        zf.writestr("README.txt", "Gremlin-Platforms diagnostics\n")
    text = br.summary(br.load(path))
    assert "none in README.txt" in text
    assert "no line about a run that did not end cleanly" in text
    assert "versions.json not read" in text
    assert "none recorded" in text
    assert "no MEMORY lines in trace.log" in text


def test_rotated_logs_are_read_oldest_first(tmp_path: Path) -> None:
    older = "2026-12-20 08:00:00      ERROR Old failure\n"
    bundle = br.load(make_zip(tmp_path / "r.zip"))
    bundle["logs/system.log.1"] = older
    _, errors = br.log_problems(bundle)
    assert errors[0].endswith("Old failure") and errors[-1].endswith("Something broke in the helper")


def test_search_gives_file_and_line_and_survives_a_bad_pattern(tmp_path: Path) -> None:
    bundle = br.load(make_zip(tmp_path / "s.zip"))
    hits = br.search(bundle, "something BROKE")
    assert hits == [("logs/system.log", 3, "2026-12-22 09:30:00      ERROR Something broke in the helper")]
    assert br.search(bundle, "(unclosed", ignore_case=True) == []
    assert br.search(bundle, "private 1", ignore_case=False)[0][0] == "logs/trace.log"


def test_compare_names_the_differences(tmp_path: Path) -> None:
    a = br.load(make_zip(tmp_path / "a.zip"))
    b = br.load(make_zip(tmp_path / "b.zip"))
    b["logs/extra.log"] = "x"
    b["versions.json"] = json.dumps({"version": "2.0.8", "windows": "11"})
    b["logs/start-environments.jsonl"] = json.dumps(ENV_OLD) + "\n"
    text = br.compare(a, b)
    assert "only in B: logs/extra.log" in text
    assert "version: 2.0.7 -> 2.0.8" in text
    assert "driver.vjoy: 2.2.0 -> 2.1.9" in text
    assert "windows" not in text.split("Versions", 1)[1].split("Environment", 1)[0]


def test_command_line(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    path = make_zip(tmp_path / "c.zip")
    assert br.main([str(path)]) == 0
    assert "Support report" in capsys.readouterr().out
    assert br.main([str(path), "--search", "nomatchanywhere"]) == 1
    assert br.main([str(path), "--compare", str(path)]) == 0
    assert "Compare (A -> B)" in capsys.readouterr().out
    bad = tmp_path / "bad.zip"
    bad.write_text("not a zip")
    assert br.main([str(bad)]) == 2
