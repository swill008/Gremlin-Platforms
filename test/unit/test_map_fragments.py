# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""tools/apply_map_fragments.py and tools/count_s_q.py, run on a temporary
copy of two small fake map pages (never the real map). Pure file work; no Qt."""

from __future__ import annotations

import importlib.util
from pathlib import Path

import pytest

_TOOLS = Path(__file__).resolve().parents[2] / "tools"


def _load(name: str):
    spec = importlib.util.spec_from_file_location(name, _TOOLS / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


apply_tool = _load("apply_map_fragments")
counter = _load("count_s_q")

_PAGE = (
    "# Page {n}\n\n## 1. Purpose\nText.\n\n## 2. Files\n- `a.rs` old\n\n"
    "## 3. What it owns\n- own\n\n## 8. Behaviour spec\n- S1 one\n- **S2** two\n- S2 again\n\n"
    "## 9. Questions for the user\n- Q1 q\n\n## 10. Known gaps\n- gap one\n\n"
    "## 12. Review\nend\n"
)


def _repo(tmp_path: Path, crlf_second: bool = False) -> Path:
    pages = tmp_path / "claude" / "program-map"
    (pages / "fragments").mkdir(parents=True)
    (pages / "01-first.md").write_bytes(_PAGE.format(n=1).encode())
    second = _PAGE.format(n=2)
    if crlf_second:
        second = second.replace("\n", "\r\n")
    (pages / "02-second.md").write_bytes(second.encode())
    (pages / "fragments" / "README.md").write_text("# Map fragments\n", encoding="utf-8")
    return tmp_path


def _fragment(repo: Path, name: str, text: str) -> None:
    (repo / "claude" / "program-map" / "fragments" / name).write_text(text, encoding="utf-8")


def _page(repo: Path, name: str) -> bytes:
    return (repo / "claude" / "program-map" / name).read_bytes()


def test_entry_lands_at_the_end_of_its_section(tmp_path: Path) -> None:
    repo = _repo(tmp_path)
    _fragment(repo, "br-a.md", "page: 01\nsection: 2\n- `b.rs` new\n\npage: 1\nsection: 10\n- gap two\n")
    assert apply_tool.main([str(repo)]) == 0
    text = _page(repo, "01-first.md").decode()
    assert "- `a.rs` old\n- `b.rs` new\n\n## 3." in text
    assert "- gap one\n- gap two\n\n## 12." in text
    assert not (repo / "claude/program-map/fragments/br-a.md").exists()
    assert (repo / "claude/program-map/fragments/README.md").exists()
    assert _page(repo, "02-second.md") == _PAGE.format(n=2).encode()


def test_unknown_page_or_section_is_refused_and_nothing_written(tmp_path: Path, capsys) -> None:
    repo = _repo(tmp_path)
    before = _page(repo, "01-first.md")
    for block in ("page: 09\nsection: 2\n- x\n", "page: 01\nsection: 4\n- x\n", "page: 01\nsection: 8\n- x\n"):
        _fragment(repo, "br-a.md", "page: 01\nsection: 3\n- fine\n\n" + block)
        assert apply_tool.main([str(repo)]) == 1
        assert _page(repo, "01-first.md") == before
        assert (repo / "claude/program-map/fragments/br-a.md").exists()
    assert "refused" in capsys.readouterr().err


def test_check_writes_nothing(tmp_path: Path, capsys) -> None:
    repo = _repo(tmp_path)
    _fragment(repo, "br-a.md", "page: 02\nsection: 3\n- more\n")
    before = _page(repo, "02-second.md")
    assert apply_tool.main(["--check", str(repo)]) == 0
    assert "would apply" in capsys.readouterr().out
    assert _page(repo, "02-second.md") == before
    assert (repo / "claude/program-map/fragments/br-a.md").exists()


def test_line_endings_are_kept(tmp_path: Path) -> None:
    repo = _repo(tmp_path, crlf_second=True)
    _fragment(repo, "br-a.md", "page: 02\nsection: 2\n- `c.rs` crlf\n")
    assert apply_tool.main([str(repo)]) == 0
    data = _page(repo, "02-second.md")
    assert b"- `c.rs` crlf\r\n\r\n## 3." in data
    assert data.count(b"\n") == data.count(b"\r\n")


def test_duplicate_entry_is_refused(tmp_path: Path) -> None:
    repo = _repo(tmp_path)
    _fragment(repo, "br-a.md", "page: 01\nsection: 2\n- same\n")
    _fragment(repo, "br-b.md", "page: 01\nsection: 2\n- same\n")
    assert apply_tool.main([str(repo)]) == 1
    (repo / "claude/program-map/fragments/br-b.md").unlink()
    _fragment(repo, "br-a.md", "page: 01\nsection: 2\n- `a.rs` old\n")  # already on the page
    assert apply_tool.main([str(repo)]) == 1
    assert _page(repo, "01-first.md") == _PAGE.format(n=1).encode()


def test_counts_unique_ids(tmp_path: Path) -> None:
    repo = _repo(tmp_path)
    assert counter.count(repo) == {"01": (2, 1), "02": (2, 1)}


def test_readme_table_update_keeps_endings_and_other_cells(tmp_path: Path) -> None:
    repo = _repo(tmp_path)
    readme = repo / "claude/program-map/README.md"
    rows = [
        "| Page | Subsystem | S | Q | Gaps | Review |",
        "|---|---|---|---|---|---|",
        "| [01-first](01-first.md) | one | 9 | 1 | 4 | ok |",
        "| [02-second](02-second.md) | two | 2 | 7 | 5 open | ok |",
        "| **Total** | | **11** | **8** | **9 open** | |",
    ]
    readme.write_bytes(("\r\n".join(rows) + "\r\n").encode())
    assert counter.main(["--update-readme", str(repo)]) == 0
    out = readme.read_bytes().decode().split("\r\n")
    assert out[2] == "| [01-first](01-first.md) | one | 2 | 1 | 4 | ok |"
    assert out[3] == "| [02-second](02-second.md) | two | 2 | 1 | 5 open | ok |"
    assert out[4] == "| **Total** | | **4** | **2** | **9 open** | |"
    assert counter.readme_differences(repo, counter.count(repo)) == []


def test_fragments_folder_is_not_a_page() -> None:
    pages = Path(__file__).resolve().parents[2] / "claude" / "program-map"
    assert (pages / "fragments" / "README.md").is_file()
    assert not list((pages / "fragments").glob("[0-9][0-9]-*.md"))


def test_help_prints_usage(capsys: pytest.CaptureFixture[str]) -> None:
    assert apply_tool.main(["--help"]) == 0
    assert "fragment" in capsys.readouterr().out
