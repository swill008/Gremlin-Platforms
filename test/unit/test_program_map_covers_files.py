# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Change control: the program map stays whole. Every program file is
named in the "## 2. Files" section of at least one page in
claude/program-map/, so each file has a page (and a spec) that owns it.
See the change control section of .claude/CLAUDE.md.

A file counts as named when a page's Files section has its repo path, or
a backticked name that ends the path (`ActionNode.qml`, `ui/util.py`), or
a backticked pattern that matches it (`qml/rig_*.js`). A folder named
there (`qml/help/`, `action_plugins/play_sound/`, `dill/`) covers the
files in it. The "Leftovers" list on page 09 names files that have no
page yet, so it does not count. Pure file reading; no Qt."""

from __future__ import annotations

import ast
import fnmatch
import re
from collections import defaultdict
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_MAP = _ROOT / "claude" / "program-map"
_FILES_HEADING = re.compile(r"^## 2\. Files\b.*$", re.MULTILINE)
_NEXT_HEADING = re.compile(r"^## ", re.MULTILINE)
_LEFTOVERS = re.compile(r"^\*\*Leftovers\b.*?(?=^\*\*|\Z)", re.MULTILINE | re.DOTALL)
_TICKED = re.compile(r"`([^`\n]+)`")
# A backticked name that looks like a path: a file with an extension or a
# folder ending in "/" (so `*` or `osc/connection/*` cover nothing).
_PATHLIKE = re.compile(r"^[\w.*-]+(/[\w.*-]+)*(\.\w+|/)$")


def _files_sections() -> str:
    parts = []
    for page in sorted(_MAP.glob("*.md")):
        text = page.read_text(encoding="utf-8")
        found = _FILES_HEADING.search(text)
        if not found:
            continue
        rest = text[found.end():]
        end = _NEXT_HEADING.search(rest)
        parts.append(_LEFTOVERS.sub("", rest[:end.start()] if end else rest))
    return "\n".join(parts)


def _is_trivial_init(path: Path) -> bool:
    """An __init__.py with nothing but a docstring and imports."""
    try:
        tree = ast.parse(path.read_text(encoding="utf-8"))
    except (SyntaxError, UnicodeDecodeError):
        return False
    for node in tree.body:
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            continue
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant) \
                and isinstance(node.value.value, str):
            continue
        return False
    return True


_TRIVIAL_RS_LINE = re.compile(
    r"^\s*(?://.*|(?:pub(?:\([\w:]+\))?\s+)?mod\s+\w+\s*;|pub\s+use\s+[^;]+;|#!?\[[^\]]*\])?\s*$"
)


def _is_trivial_mod(path: Path) -> bool:
    """A lib.rs or mod.rs with nothing but comments, `mod x;`, `pub use`
    lines and attributes."""
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return False
    return all(_TRIVIAL_RS_LINE.match(line) for line in text.splitlines())


def _rel(path: Path) -> str:
    return path.relative_to(_ROOT).as_posix()


def _program_units() -> list[tuple[str, list[str]]]:
    """(unit, names that cover it). A unit is a file or a folder."""
    units: list[tuple[str, list[str]]] = []

    def file_unit(path: Path, *folders: str) -> None:
        units.append((_rel(path), [_rel(path), *folders]))

    # Every QML / JS file under qml/, subfolders included (qml/help, the
    # Input Tester's qml/tester, Search's qml/search): each file, or the
    # folder it sits in (and any folder above it inside qml/).
    qml = _ROOT / "qml"
    for path in sorted([*qml.rglob("*.qml"), *qml.rglob("*.js")]):
        folders = [_rel(p) + "/" for p in path.parents if qml in p.parents]
        file_unit(path, *folders)

    for path in sorted((_ROOT / "gremlin").rglob("*.py")):
        if "__pycache__" in path.parts:
            continue
        if path.name == "__init__.py" and _is_trivial_init(path):
            continue
        file_unit(path)

    plugins = _ROOT / "action_plugins"
    for path in sorted(plugins.glob("*.py")):
        if path.name == "__init__.py" and _is_trivial_init(path):
            continue
        file_unit(path)
    for folder in sorted(p for p in plugins.iterdir() if p.is_dir()):
        if folder.name == "__pycache__":
            continue
        name = _rel(folder) + "/"
        units.append((name, [name, name + "__init__.py"]))

    # The vJoy driver wrapper: each Python file, like gremlin/.
    for path in sorted((_ROOT / "vjoy").glob("*.py")):
        if path.name == "__init__.py" and _is_trivial_init(path):
            continue
        file_unit(path, "vjoy/")
    # The command-line client shipped as gremlin-ctl.exe (13 S1; 01 S156).
    for path in sorted((_ROOT / "gremlin_ctl").glob("*.py")):
        if path.name == "__init__.py" and _is_trivial_init(path):
            continue
        file_unit(path, "gremlin_ctl/")
    # The program's QML style and shared controls: each QML/JS file, or
    # the folder it sits in.
    for path in sorted((_ROOT / "theme").rglob("*")):
        if path.suffix in (".qml", ".js"):
            file_unit(path, _rel(path.parent) + "/")

    # The Rust workspace (page 14): each .rs file, Cargo.toml, build.rs and
    # the tool configs, or a folder above it inside native/.
    native = _ROOT / "native"
    for path in sorted(native.rglob("*")):
        if "target" in path.relative_to(native).parts or not path.is_file():
            continue
        if path.suffix == ".rs" or path.name in (
                "Cargo.toml", "build.rs", "rustfmt.toml", "clippy.toml",
                "deny.toml", "rust-toolchain.toml"):
            if path.name in ("lib.rs", "mod.rs") and _is_trivial_mod(path):
                continue
            file_unit(path, *(_rel(p) + "/" for p in path.parents
                              if native in p.parents))

    units.append(("joystick_gremlin.py", ["joystick_gremlin.py"]))
    units.append(("input_tester.py", ["input_tester.py"]))
    units.append(("dill/", ["dill/"]))
    units.append(("vigem/", ["vigem/"]))
    return units


def _covered(names: list[str], text: str, ticked: list[str]) -> bool:
    for name in names:
        if name in text:
            return True
        is_folder = name.endswith("/")
        parts = name.rstrip("/").split("/")
        for token in ticked:
            if token.endswith("/") != is_folder:
                continue
            want = token.rstrip("/").split("/")
            if len(want) > len(parts):
                continue
            tail = parts[-len(want):]
            if all(fnmatch.fnmatchcase(p, w) for p, w in zip(tail, want)):
                return True
    return False


def test_every_program_file_is_on_a_map_page() -> None:
    text = _files_sections()
    ticked = [t for t in (m.strip() for m in _TICKED.findall(text))
              if _PATHLIKE.match(t)]
    missing: dict[str, list[str]] = defaultdict(list)
    for unit, names in _program_units():
        if not _covered(names, text, ticked):
            folder = unit.rstrip("/").rpartition("/")[0] or "(top level)"
            missing[folder].append(unit)
    if missing:
        count = sum(len(v) for v in missing.values())
        lines = [
            f"{count} program files are not named in the '## 2. Files' "
            "section of any claude/program-map page. Add each to the page "
            "that owns it:"
        ]
        for folder in sorted(missing):
            lines.append(f"\n{folder}/ ({len(missing[folder])})")
            lines.extend(f"  - {unit}" for unit in missing[folder])
        raise AssertionError("\n".join(lines))


_MAP_FILE_NAME = re.compile(r"\.(?:py|rs|qml|js)$")


def test_every_path_a_files_section_names_exists() -> None:
    """The other direction: a line for a deleted or moved file is stale."""
    text = _files_sections()
    gone = []
    # The file entries: lines that start with a backticked path. A line that
    # says the file was removed names it on purpose.
    for line in text.splitlines():
        lead = re.match(r"^- `([^`\n]+)`", line)
        if lead is None or "removed" in line:
            continue
        token = lead.group(1).strip()
        if "/" not in token or "*" in token or " " in token:
            continue
        if not _PATHLIKE.match(token) or not _MAP_FILE_NAME.search(token):
            continue
        if not (_ROOT / token).exists():
            gone.append(token)
    # Only full repo paths are checked: a name with a folder that is not a
    # repo top-level folder is a short form (`ui/util.py`) and is skipped.
    tops = {p.name for p in _ROOT.iterdir() if p.is_dir()}
    gone = [g for g in gone if g.split("/")[0] in tops]
    assert not gone, "Named in a Files section but not on disk:\n" + "\n".join(gone)


def test_a_trivial_module_file_is_recognised(tmp_path: Path) -> None:
    trivial = tmp_path / "mod.rs"
    trivial.write_text(
        "// SPDX\n//! doc\npub mod a;\nmod b;\npub use a::X;\n", encoding="utf-8")
    real = tmp_path / "lib.rs"
    real.write_text("pub mod a;\nfn f() {}\n", encoding="utf-8")
    assert _is_trivial_mod(trivial)
    assert not _is_trivial_mod(real)
