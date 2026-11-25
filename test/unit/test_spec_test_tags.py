# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every [test: ...] tag on the spec pages (claude/program-map) names tests
that exist: the file, and the test in that file."""

from __future__ import annotations

import fnmatch
import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_PAGES = _ROOT / "claude" / "program-map"
_TAG = re.compile(r"\[test: ([^\]]*)\]")
# "file.py::name", "file::name", "::name", "file.py" or a name on its own,
# which is in the last file named before it in the tag.
_REF = re.compile(
    r"(?:(?P<file>\w+(?:\*\w*)*)(?:\.(?P<ext>py|qml))?)?"
    r"(?:::(?P<name>\w+(?:\*\w*)*))?"
)


def _tests() -> dict[str, set[str]]:
    found: dict[str, set[str]] = {}
    for path in [*(_ROOT / "test").rglob("*.py"), *(_ROOT / "tools").glob("*.py")]:
        text = path.read_text(encoding="utf-8")
        names = re.findall(r"^\s*(?:async )?def (\w+)|^class (\w+)", text, re.M)
        found.setdefault(path.stem, set()).update(a or b for a, b in names)
    return found


def _bad_refs(tag: str, tests: dict[str, set[str]]) -> list[str]:
    bad = []
    current = ""
    for part in re.split(r"[,;]\s*", tag):
        text = re.sub(r"\[.*$", "", part).strip().strip("`")
        text = text.rpartition("/")[2]
        m = _REF.match(text)
        if m is None:
            continue
        file, ext, name = m.group("file"), m.group("ext"), m.group("name")
        if file and not ext and not name and file not in tests:
            # A test's name on its own; anything else is prose.
            if not file.startswith("test_"):
                continue
            file, name = None, file
        if file:
            stems = fnmatch.filter(tests, file)
            if not stems:
                bad.append(f"no file {file}")
                continue
            current = file
        if name:
            known = {n for s in fnmatch.filter(tests, current) for n in tests[s]}
            if not fnmatch.filter(known, name):
                bad.append(f"no {name} in {current or 'any file named in the tag'}")
    return bad


def test_every_test_tag_names_a_test_that_exists() -> None:
    tests = _tests()
    bad, tags = [], 0
    for page in sorted(_PAGES.glob("*.md")):
        lines = page.read_text(encoding="utf-8").splitlines()
        for number, line in enumerate(lines, 1):
            for tag in _TAG.findall(line):
                tags += 1
                bad += [f"{page.name}:{number}: {b}" for b in _bad_refs(tag, tests)]
    assert tags > 1000  # the pages were read
    assert not bad, "Point these at a test that exists:\n" + "\n".join(bad)


def test_a_bad_tag_is_found() -> None:
    tests = {"test_a": {"test_one", "test_two"}}
    assert _bad_refs("test_a.py::test_one, ::test_two, test_two", tests) == []
    assert _bad_refs("test_a::test_one; test_a.py", tests) == []
    assert _bad_refs("test/unit/test_a.py::test_one[x-1]", tests) == []
    assert _bad_refs("test_a.py::test_gone", tests) == ["no test_gone in test_a"]
    assert _bad_refs("test_a::test_one, test_gone", tests) == ["no test_gone in test_a"]
    assert _bad_refs("test_b.py", tests) == ["no file test_b"]
    assert _bad_refs("test_b::test_one", tests) == ["no file test_b"]
