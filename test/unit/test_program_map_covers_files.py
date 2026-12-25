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


def fragment_files_entries(folder: Path = _MAP / "fragments") -> list[str]:
    """The section 2 entries of the fragment files (README.md excluded): a
    branch that puts its new file's line in its fragment is covered until the
    map owner applies the fragments (see claude/program-map/fragments/)."""
    out = []
    for path in sorted(folder.glob("*.md")):
        if path.name.lower() == "readme.md":
            continue
        text = path.read_text(encoding="utf-8-sig").replace("\r\n", "\n")
        for block in re.split(r"\n\s*\n", text.strip("\n")):
            lines = block.split("\n")
            if len(lines) >= 3 and re.fullmatch(r"section:\s*2", lines[1].strip()):
                out.append("\n".join(lines[2:]))
    return out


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
    parts.extend(fragment_files_entries())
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

    # Program plugins (page 15): every file under plugins/, or a folder above it
    # inside plugins/ (not plugins/ itself: its name is in every page).
    plugins_dir = _ROOT / "plugins"
    if plugins_dir.is_dir():
        for path in sorted(plugins_dir.rglob("*")):
            if path.is_file():
                file_unit(path, *(_rel(p) + "/" for p in path.parents
                                  if plugins_dir in p.parents))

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


# The program's own folders and top-level files. A path in a Files section
# that starts with one of these must exist, even when the folder is gone
# (`gremlin/`, `joystick_gremlin.py`, `input_tester.py` went at the J3 gate).
_PROGRAM_TOPS = {
    "gremlin", "gremlin_ctl", "qml", "theme", "action_plugins", "dill",
    "vigem", "vjoy", "native", "plugins", "joystick_gremlin.py", "input_tester.py",
}
# How the pages mark a path as history: one of these words in the same
# table cell or bullet lead as the path, or within 120 characters after it
# (`gremlin/ui/hidhide.py` (removed 2026-12-11, H9)), or the path struck
# through (~~`path`~~).
_HISTORY_WORD = re.compile(
    r"\b(?:deleted|removed|gone|no longer exists?)\b", re.IGNORECASE)
_HISTORY_REACH = 120
# A real file name or a folder; `gremlin/osc_output.send` is a code name.
_FILE_OR_FOLDER = re.compile(r"(?:\.(?:py|pyi|rs|qml|js|toml|md|json|dll|spec)|/)$")


def _path_is_history(text: str, start: int, end: int) -> bool:
    """True when the page marks the path at text[start:end] as history."""
    if text[max(0, start - 3):start].endswith("~~") or text[end + 1:end + 3] == "~~":
        return True
    line_start = text.rfind("\n", 0, start) + 1
    line_end = text.find("\n", end)
    line_end = len(text) if line_end < 0 else line_end
    # The cell the path sits in (table row) or the whole bullet line.
    cell_start = max(line_start, text.rfind("|", 0, start) + 1)
    cell_end = text.find("|", end, line_end)
    cell_end = line_end if cell_end < 0 else cell_end
    if _HISTORY_WORD.search(text[cell_start:cell_end]):
        return True
    return bool(_HISTORY_WORD.search(text[end:end + _HISTORY_REACH]))


def test_every_path_a_files_section_names_exists() -> None:
    """The other direction: a path for a deleted or moved file is stale.

    Every backticked repo path in a Files section (bullet lines, table
    cells, and paths inside descriptions) whose top folder is a program
    folder (`_PROGRAM_TOPS`, which includes folders that no longer exist)
    must exist on disk, unless the page marks it as history: the words
    deleted / removed / gone in the same cell or within `_HISTORY_REACH`
    characters after it, or the path struck through. Patterns (`*`),
    placeholders (`<name>`), names with spaces and short forms such as
    `ui/util.py` (first folder not a program folder) are skipped."""
    text = _files_sections()
    gone: dict[str, int] = {}
    for found in _TICKED.finditer(text):
        token = found.group(1).strip()
        if "*" in token or "<" in token or " " in token:
            continue
        if not _PATHLIKE.match(token) or not _FILE_OR_FOLDER.search(token):
            continue
        if token.split("/")[0] not in _PROGRAM_TOPS:
            continue
        if (_ROOT / token).exists():
            continue
        if _path_is_history(text, found.start(), found.end()):
            continue
        gone[token] = gone.get(token, 0) + 1
    assert not gone, (
        f"{len(gone)} paths named in a Files section are not on disk and not "
        "marked deleted/removed/gone:\n"
        + "\n".join(f"{p} ({n}x)" for p, n in sorted(gone.items())))


def test_a_trivial_module_file_is_recognised(tmp_path: Path) -> None:
    trivial = tmp_path / "mod.rs"
    trivial.write_text(
        "// SPDX\n//! doc\npub mod a;\nmod b;\npub use a::X;\n", encoding="utf-8")
    real = tmp_path / "lib.rs"
    real.write_text("pub mod a;\nfn f() {}\n", encoding="utf-8")
    assert _is_trivial_mod(trivial)
    assert not _is_trivial_mod(real)


def test_section_2_entries_in_fragments_count(tmp_path: Path) -> None:
    (tmp_path / "README.md").write_text(
        "page: 01\nsection: 2\n- `readme_only.rs` x\n", encoding="utf-8")
    (tmp_path / "br-a.md").write_bytes(
        b"\xef\xbb\xbfpage: 01\r\nsection: 2\r\n- `new_file.rs` a\r\n\r\n"
        b"page: 01\r\nsection: 10\r\n- `gap_only.rs` g\r\n")
    found = "\n".join(fragment_files_entries(tmp_path))
    assert "`new_file.rs`" in found
    assert "readme_only" not in found and "gap_only" not in found
