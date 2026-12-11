# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Core/UI split guard (plan claude/plans/rust-port-core-ui-split.md, section 3).

Core code must not import gremlin.ui. Core is every .py file under gremlin/
outside gremlin/ui/, and every .py file under action_plugins/ except an
action's editor (action_plugins/<name>/model.py, the UI's half; registered by
gremlin.ui.action_models). The shell files joystick_gremlin.py and
input_tester.py are exempt.

Each file is parsed with ast (no regex), so every import form is seen: import
and from-import, relative imports, and imports inside functions. Imports under
`if TYPE_CHECKING:` are allowed; they are counted and not listed.

ALLOWED lists today's (file, module) sites. The test fails on a site that is
not listed (a new import) and on a listed site that no longer exists (so the
list shrinks as the splits land). Regenerate it with:

    poetry run python test/unit/test_core_imports_no_ui.py
"""

from __future__ import annotations

import ast
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_UI = "gremlin.ui"
_SCAN_DIRS = ("gremlin", "action_plugins")
_EXEMPT_NAMES = {"joystick_gremlin.py", "input_tester.py"}

ALLOWED: set[tuple[str, str]] = set()  # every split landed 2026-12-11 (S1-S16)


def _in_scope(path: Path) -> bool:
    """True when the file is core code the guard checks."""
    parts = path.relative_to(_ROOT).parts
    if path.name in _EXEMPT_NAMES or "__pycache__" in parts:
        return False
    if parts[0] == "gremlin":
        return len(parts) < 3 or parts[1] != "ui"
    # An action's editor is UI (S16).
    if parts[0] == "action_plugins" and len(parts) == 3 and path.name == "model.py":
        return False
    return parts[0] == "action_plugins"


def _is_ui(module: str) -> bool:
    return module == _UI or module.startswith(_UI + ".")


def _is_type_checking(test: ast.expr) -> bool:
    if isinstance(test, ast.Name):
        return test.id == "TYPE_CHECKING"
    return isinstance(test, ast.Attribute) and test.attr == "TYPE_CHECKING"


class _ImportFinder(ast.NodeVisitor):
    """Collects (line, module, where) for every import that reaches gremlin.ui.

    where is "module", "function", or "type_checking" (TYPE_CHECKING wins).
    """

    def __init__(self, pkg_parts: tuple[str, ...]) -> None:
        self._pkg = pkg_parts
        self._func = 0
        self._tc = 0
        self.sites: list[tuple[int, str, str]] = []

    def _where(self) -> str:
        if self._tc:
            return "type_checking"
        return "function" if self._func else "module"

    def _targets(self, node: ast.Import | ast.ImportFrom) -> list[str]:
        if isinstance(node, ast.Import):
            return [a.name for a in node.names if _is_ui(a.name)]
        base: tuple[str, ...] = ()
        if node.level:
            # Level 1 is the file's own package; each extra dot goes up one.
            base = self._pkg[: len(self._pkg) - (node.level - 1)]
        parts = base + tuple(node.module.split(".")) if node.module else base
        full = ".".join(parts)
        if _is_ui(full):
            return [full]
        if full == "gremlin":
            # from gremlin import ui
            return [_UI for a in node.names if a.name == "ui"]
        return []

    def _record(self, node: ast.Import | ast.ImportFrom) -> None:
        for module in self._targets(node):
            self.sites.append((node.lineno, module, self._where()))

    def visit_Import(self, node: ast.Import) -> None:
        self._record(node)

    def visit_ImportFrom(self, node: ast.ImportFrom) -> None:
        self._record(node)

    def visit_FunctionDef(self, node: ast.FunctionDef) -> None:
        self._func += 1
        self.generic_visit(node)
        self._func -= 1

    visit_AsyncFunctionDef = visit_FunctionDef

    def visit_If(self, node: ast.If) -> None:
        if not _is_type_checking(node.test):
            self.generic_visit(node)
            return
        self._tc += 1
        for stmt in node.body:
            self.visit(stmt)
        self._tc -= 1
        for stmt in node.orelse:
            self.visit(stmt)


_Live = dict[tuple[str, str], list[tuple[int, str]]]
_Typing = list[tuple[str, int, str]]


def _scan() -> tuple[_Live, _Typing]:
    """Return (live sites by (file, module), TYPE_CHECKING sites)."""
    live: _Live = {}
    typing_only: _Typing = []
    for folder in _SCAN_DIRS:
        for path in sorted((_ROOT / folder).rglob("*.py")):
            if not _in_scope(path):
                continue
            rel = path.relative_to(_ROOT).as_posix()
            tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
            finder = _ImportFinder(path.relative_to(_ROOT).parent.parts)
            finder.visit(tree)
            for line, module, where in finder.sites:
                if where == "type_checking":
                    typing_only.append((rel, line, module))
                else:
                    live.setdefault((rel, module), []).append((line, where))
    return live, typing_only


def test_core_does_not_import_gremlin_ui() -> None:
    live, _ = _scan()
    problems = []
    for key in sorted(live):
        if key in ALLOWED:
            continue
        rel, module = key
        for line, where in live[key]:
            problems.append(
                f"{rel}:{line} imports {module} ({where} level); "
                "core code must not import gremlin.ui "
                "(add to ALLOWED only after review)"
            )
    for key in sorted(ALLOWED - set(live)):
        rel, module = key
        problems.append(
            f"ALLOWED entry ({rel!r}, {module!r}) no longer exists "
            "in the code; remove it"
        )
    assert not problems, "\n".join(problems)


def _print_allowed() -> None:
    """Print the current allow-list as Python source."""
    live, typing_only = _scan()
    module_sites = sum(1 for v in live.values() for _, w in v if w == "module")
    function_sites = sum(1 for v in live.values() for _, w in v if w == "function")
    print(f"# module-level sites: {module_sites}, in-function sites: {function_sites}")
    print(f"# TYPE_CHECKING sites (allowed, not listed): {len(typing_only)}")
    print("ALLOWED = {")
    for rel, module in sorted(live):
        print(f'    ("{rel}", "{module}"),')
    print("}")


if __name__ == "__main__":
    _print_allowed()
