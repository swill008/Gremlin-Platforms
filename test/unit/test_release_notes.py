# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Release notes files (D-REL-NOTES-FILES) and the release text built from them."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
from functools import cache
from pathlib import Path
from types import ModuleType

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = Path(__file__).resolve().parents[2]
_HELPER = _ROOT / "tools" / "release_body.py"
_WORKFLOW = _ROOT / ".github" / "workflows" / "release-exe.yml"
_NOTES = _ROOT / "release-notes"


@cache
def _helper() -> ModuleType:
    spec = importlib.util.spec_from_file_location("release_body", _HELPER)
    assert spec is not None and spec.loader is not None, f"missing {_HELPER}"
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _run(*args: str) -> subprocess.CompletedProcess[str]:
    return proc_tree.run(
        [sys.executable, str(_HELPER), *args],
        text=True,
        timeout=30,
    )


def _expected_install(version: str) -> str:
    name = f"Gremlin-Platforms-R2-{version}"
    return (
        "## How to install\n"
        "\n"
        f"- Installer: run {name}-Setup.exe. It installs for your Windows user"
        " only (no administrator rights) and installed copies update themselves"
        " from Help -> Check for Updates.\n"
        f"- Portable: unzip {name}.zip anywhere (Documents, Desktop, etc), not"
        " in Program Files, and run gremlin_platforms.exe. A portable copy"
        " tells you about new versions but does not update itself.\n"
        "- Needs vJoy: setup can install it; for the portable copy, install it first.\n"
        "- Unsigned build: SmartScreen may warn on first run"
        " (More info -> Run anyway).\n"
    )


def test_body_for_1_0_27_is_notes_then_install() -> None:
    notes = (_NOTES / "1.0.27.md").read_text(encoding="utf-8").replace("\r\n", "\n")
    body = _helper().build_body("1.0.27", _NOTES)
    assert body.startswith("## What's new in 1.0.27\n")
    # The file's date line stays out of the GitHub text (01 S203f).
    without_date = notes.replace("Released 2026-10-08\n", "", 1)
    assert without_date != notes
    assert body == without_date.rstrip() + "\n\n" + _expected_install("1.0.27")


def test_body_leaves_out_the_released_line(tmp_path: Path) -> None:
    """01 S203f: GitHub shows the release's own date, so the line is not in its text."""
    (tmp_path / "9.9.9.md").write_text(
        "## What's new in 9.9.9\nReleased 2026-12-20\n\nA summary.\n\n"
        "### ✨ New Features\n\n- **A**: b.\n",
        encoding="utf-8",
    )
    body = _helper().build_body("9.9.9", tmp_path)
    assert "Released" not in body
    assert body.startswith("## What's new in 9.9.9\n\nA summary.\n\n### ✨ New Features")


def test_a_released_line_elsewhere_is_kept(tmp_path: Path) -> None:
    (tmp_path / "9.9.9.md").write_text(
        "## What's new in 9.9.9\n\n### New\n\nReleased 2026-12-20\n", encoding="utf-8"
    )
    assert "Released 2026-12-20" in _helper().build_body("9.9.9", tmp_path)


# The release tag dates, read once from git when the lines were added (01 S203f).
_RELEASED = {
    "1.0.26": "2026-10-07", "1.0.27": "2026-10-08", "1.0.28": "2026-10-08",
    "1.0.29": "2026-10-08", "1.0.30": "2026-10-09", "1.0.31": "2026-10-10",
    "1.0.32": "2026-10-11", "1.0.33": "2026-10-12", "1.0.34": "2026-10-12",
    "1.0.35": "2026-10-12", "1.0.36": "2026-10-13", "1.0.37": "2026-10-26",
    "1.0.38": "2026-11-15", "1.0.39": "2026-11-16", "1.1.0": "2026-11-20",
    "1.1.1": "2026-11-22", "1.1.2": "2026-11-25", "1.1.3": "2026-12-06",
}  # fmt: skip


@pytest.mark.parametrize("version", sorted(_RELEASED))
def test_released_versions_carry_their_date(version: str) -> None:
    """01 S203f: the line right after the heading is the release tag's date."""
    lines = (_NOTES / f"{version}.md").read_text(encoding="utf-8").splitlines()
    assert lines[0] == f"## What's new in {version}"
    assert lines[1] == f"Released {_RELEASED[version]}"


def test_every_dated_file_has_the_line_after_its_heading() -> None:
    for path in _NOTES.glob("*.md"):
        lines = path.read_text(encoding="utf-8").splitlines()
        for at, line in enumerate(lines):
            if line.startswith("Released 20"):
                assert at == 1, f"{path.name}: date line {at + 1} is not right after the heading"


def test_cli_writes_body_file(tmp_path: Path) -> None:
    out = tmp_path / "body.md"
    result = _run("1.0.27", "--out", str(out))
    assert result.returncode == 0, result.stderr
    assert out.read_text(encoding="utf-8") == _helper().build_body("1.0.27", _NOTES)


def test_missing_notes_file_fails_clearly(tmp_path: Path) -> None:
    result = _run("9.9.9", "--notes-dir", str(tmp_path))
    assert result.returncode != 0
    assert "release-notes" in result.stderr or "9.9.9.md" in result.stderr
    assert "9.9.9" in result.stderr
    with pytest.raises(_helper().ReleaseNotesError, match="9.9.9.md"):
        _helper().build_body("9.9.9", tmp_path)


@pytest.mark.parametrize(
    "text",
    [
        "",
        "Some notes\n",
        "## What's new in 1.0.0\n\n### New\n- x\n",  # wrong version
        "# What's new in 9.9.9\n",
    ],
)
def test_malformed_notes_file_fails_clearly(tmp_path: Path, text: str) -> None:
    (tmp_path / "9.9.9.md").write_text(text, encoding="utf-8")
    result = _run("9.9.9", "--notes-dir", str(tmp_path))
    assert result.returncode != 0
    assert "## What's new in 9.9.9" in result.stderr
    with pytest.raises(_helper().ReleaseNotesError):
        _helper().build_body("9.9.9", tmp_path)


def test_current_version_has_notes_file() -> None:
    """A version bump without its notes file fails here, before any release."""
    version = json.loads((_ROOT / "version.json").read_text(encoding="utf-8"))[
        "version"
    ]
    assert (_NOTES / f"{version}.md").is_file(), (
        f"version.json is {version} but release-notes/{version}.md is missing"
    )
    _helper().build_body(version, _NOTES)


def _workflow_steps() -> list[dict]:
    yaml = pytest.importorskip("yaml")
    doc = yaml.safe_load(_WORKFLOW.read_text(encoding="utf-8"))
    return doc["jobs"]["build"]["steps"]


def test_workflow_checks_notes_before_building_and_uses_body_path() -> None:
    steps = _workflow_steps()
    names = [s.get("name", "") for s in steps]
    helper_steps = [
        i for i, s in enumerate(steps) if "tools/release_body.py" in s.get("run", "")
    ]
    assert helper_steps, "no step runs tools/release_body.py"
    first = helper_steps[0]
    assert first < names.index("Build the program folder"), (
        "notes check must come first"
    )
    assert "steps.version.outputs.version" in steps[first]["run"]

    release = next(s for s in steps if s.get("name") == "Create GitHub Release")
    with_ = release["with"]
    assert "body" not in with_
    assert with_["body_path"]
    assert any(with_["body_path"] in steps[i].get("run", "") for i in helper_steps), (
        "body_path is not the file the helper writes"
    )
    # Unchanged parts of the release step.
    tag = "Gremlin-Platforms-R2-${{ steps.version.outputs.version }}"
    assert with_["tag_name"] == tag
    assert with_["overwrite_files"] is True
    assert "-Setup.exe" in with_["files"] and ".zip" in with_["files"]
    assert release["if"] == "${{ inputs.publish }}"
