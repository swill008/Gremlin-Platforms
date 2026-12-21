# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every [test: ...] tag on the spec pages (claude/program-map) names tests
that exist: the file, and the test in that file."""

from __future__ import annotations

import bisect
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
    for path in (_ROOT / "test" / "qml").rglob("tst_*.qml"):  # Qt Quick tests
        text = path.read_text(encoding="utf-8")
        found.setdefault(path.stem, set()).update(
            re.findall(r"^\s*function (test_\w+)", text, re.M)
        )
    return found


_RS_TEST = re.compile(
    r"#\[(?:tokio::)?test[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*(?:async\s+)?fn (\w+)"
)
_RS_MOD = re.compile(r"^\s*(?:pub(?:\([\w:]+\))?\s+)?mod\s+(\w+)\s*\{", re.M)


def _rust_tests() -> set[str]:
    """Full cargo test paths, `crate::module::test_name`, found by a text
    scan of native/ (no Rust parser). The crate is the folder name under
    native/crates/; the module path comes from the file path (lib.rs,
    main.rs and mod.rs add nothing) and inline `mod x {` blocks; a file in a
    crate's tests/ folder is its own test crate with no module path."""
    found: set[str] = set()
    native = _ROOT / "native" / "crates"
    for path in sorted(native.rglob("*.rs")) if native.exists() else []:
        rel = path.relative_to(native).parts
        crate, inner = rel[0], list(rel[1:])
        text = path.read_text(encoding="utf-8")
        if inner[0] == "tests":
            mods = [] if len(inner) == 1 else [Path(inner[-1]).stem]
        else:
            mods = [Path(p).stem for p in inner[1:]]
            if mods and mods[-1] in ("lib", "main", "mod"):
                mods.pop()
        lines = _Lines(text)
        for m in _RS_TEST.finditer(text):
            inline = [n for n, _ in lines.enclosing(m.start())]
            found.add("::".join([crate, *mods, *inline, m.group(1)]))
    return found


def _step(
    stack: list[tuple[str, int]], depth: int, line: str
) -> tuple[list[tuple[str, int]], int]:
    """The open `mod x {` blocks and brace depth after one more line."""
    opened = _RS_MOD.match(line)
    if opened:
        stack = [*stack, (opened.group(1), depth)]
    depth += line.count("{") - line.count("}")
    while stack and depth <= stack[-1][1]:
        stack = stack[:-1]
    return stack, depth


class _Lines:
    """One pass over a file's lines, keeping the open blocks after each, so
    finding the blocks around a test doesn't re-read the file from the top
    for every test (that made the scan quadratic: over 2 minutes for the
    spec pages' Rust tags on CI, run 49182064994)."""

    def __init__(self, text: str) -> None:
        self._text = text
        self._starts: list[int] = []  # where each line begins
        self._before: list[tuple[list[tuple[str, int]], int]] = []  # open as it begins
        stack: list[tuple[str, int]] = []
        depth = 0
        offset = 0
        for line in text.splitlines(keepends=True):
            self._starts.append(offset)
            self._before.append((stack, depth))
            stack, depth = _step(stack, depth, line)
            offset += len(line)

    def enclosing(self, pos: int) -> list[tuple[str, int]]:
        """The inline `mod x {` blocks that contain the character at pos."""
        index = bisect.bisect_right(self._starts, pos) - 1
        if index < 0:
            return []
        stack, depth = self._before[index]
        start = self._starts[index]
        if pos > start:  # the part of pos's own line before it
            stack, depth = _step(stack, depth, self._text[start:pos])
        return stack


def _bad_rust_ref(ref: str, tests: set[str]) -> list[str]:
    """A `rs:crate::module::test_name` part; `*` is a wildcard."""
    path = ref[len("rs:"):].strip().strip("`")
    if not path or not fnmatch.filter(tests, path):
        return [f"no Rust test {path or '(empty)'}"]
    return []


def _bad_refs(
    tag: str, tests: dict[str, set[str]], rust: set[str] | None = None
) -> list[str]:
    bad = []
    current = ""
    for part in re.split(r"[,;]\s*", tag):
        if part.strip().strip("`").startswith("rs:"):
            ref = part.strip().strip("`")
            bad += _bad_rust_ref(ref, _rust_tests() if rust is None else rust)
            continue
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
    rust = _rust_tests()  # once: each Rust tag rescanning native/ took minutes
    bad, tags = [], 0
    for page in sorted(_PAGES.glob("*.md")):
        lines = page.read_text(encoding="utf-8").splitlines()
        for number, line in enumerate(lines, 1):
            for tag in _TAG.findall(line):
                tags += 1
                found = _bad_refs(tag, tests, rust)
                bad += [f"{page.name}:{number}: {b}" for b in found]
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


def test_a_rust_tag_is_checked() -> None:
    rust = {"core::wiring::merge_two_axes", "core::tests::crate_name"}
    assert _bad_refs("rs:core::wiring::merge_two_axes", {}, rust) == []
    assert _bad_refs("rs:core::wiring::*", {}, rust) == []
    assert _bad_refs("rs:core::wiring::gone", {}, rust) == [
        "no Rust test core::wiring::gone"
    ]
    both = "test_a.py::x, rs:core::tests::crate_name"
    assert _bad_refs(both, {"test_a": {"x"}}, rust) == []
    assert _bad_refs("`rs:core::wiring::merge_two_axes`", {}, rust) == []


def test_the_rust_scan_finds_cargo_test_paths() -> None:
    assert "core::tests::crate_name" in _rust_tests()
