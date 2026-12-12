# -*- coding: utf-8; -*-
# ruff: noqa: E501

# SPDX-License-Identifier: GPL-3.0-only

"""Guard: a golden generator never runs a real keyboard or mouse hook.

Incident 2026-12-12: a golden generator imported program modules before it
switched the hooks off, and a real low-level keyboard hook ran for about five
minutes on the user's PC. Every generator (`test/golden_files/*.py` and the
`gen_*.py` / `make_*.py` files under `native/crates/*/src/**/testdata/`) that
imports a program module must first set `<windows_event_hook>.enabled = False`
(as `test/conftest.py` does), and none may import `joystick_gremlin`.

The check reads each file with `ast` and never runs it. Only imports that run
when the file runs (module level, including `if`/`try`/`with` blocks, not
function bodies) are ordered against the hook-off line; a program import inside
a function still needs a hook-off statement somewhere in the file. Importing
`gremlin.windows_event_hook` itself is the way to switch it off, so it is not
counted. `frozen_*.py` copies and `compare.py` are libraries the generators load
after their own hook-off line, so they are not generators.
"""

from __future__ import annotations

import ast
from collections.abc import Iterator
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]
_PROGRAM = (
    "joystick_gremlin",
    "action_plugins",
    "dill",
    "vigem",
    "vjoy",
    "input_tester",
    "theme",
)
_PROGRAM_PREFIX = "gremlin"  # gremlin, gremlin_ctl, gremlin_device_helper, ...
_HOOK_MODULE = "gremlin.windows_event_hook"
# Generators that really drive `joystick_gremlin` itself (its functions or its
# start-up registration); they still need the hook-off line first. Adding a name
# here needs a reason.
_MAY_IMPORT_JOYSTICK_GREMLIN = {
    "make_runtime_order_expected.py",  # replays joystick_gremlin.main()
    "make_shell_expected.py",  # records joystick_gremlin's start-up helpers
    "make_options_backend.py",  # calls joystick_gremlin.register_config_options()
    "make_binding_edit_expected.py",  # start-up registration
    "make_profile_model_edits.py",  # same
}


def generator_files() -> list[Path]:
    """Every generator file the guard covers (named folders only)."""
    files = [
        p
        for p in sorted((_ROOT / "test" / "golden_files").glob("*.py"))
        if not p.name.startswith("frozen_") and p.name != "compare.py"
    ]
    crates = _ROOT / "native" / "crates"
    for crate in sorted(crates.iterdir()):
        src = crate / "src"
        if not src.is_dir():
            continue
        for data in sorted(src.glob("**/testdata")):
            for p in sorted(data.glob("*.py")):
                if p.name.startswith(("gen_", "make_")):
                    files.append(p)
    return files


def _program_imports(node: ast.AST) -> list[tuple[int, str]]:
    """(line, module) of each program module an Import/ImportFrom pulls in."""
    found: list[tuple[int, str]] = []
    if isinstance(node, ast.Import):
        names = [a.name for a in node.names]
    elif isinstance(node, ast.ImportFrom) and node.level == 0 and node.module:
        base = node.module
        names = [base] + [f"{base}.{a.name}" for a in node.names]
        # `from gremlin import windows_event_hook` is the hook module itself
        if base == "gremlin" and all(
            a.name == "windows_event_hook" for a in node.names
        ):
            return []
    else:
        return []
    for name in names:
        if name == _HOOK_MODULE:
            continue
        root = name.split(".")[0]
        if root in _PROGRAM or root.startswith(_PROGRAM_PREFIX):
            found.append((node.lineno, name))
            break
    return found


def _is_hook_off(node: ast.AST) -> bool:
    """`<anything>.enabled = False`."""
    if not isinstance(node, ast.Assign):
        return False
    if not (isinstance(node.value, ast.Constant) and node.value.value is False):
        return False
    return any(
        isinstance(t, ast.Attribute) and t.attr == "enabled" for t in node.targets
    )


def _run_time_statements(body: list[ast.stmt]) -> Iterator[ast.stmt]:
    """Statements that run when the file runs, in source order (descending
    into if/try/with/for/while blocks, not into def or class bodies)."""
    for stmt in body:
        yield stmt
        if isinstance(stmt, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            continue
        for field in ("body", "orelse", "finalbody"):
            inner = getattr(stmt, field, None)
            if isinstance(inner, list):
                yield from _run_time_statements(inner)
        for handler in getattr(stmt, "handlers", []):
            yield from _run_time_statements(handler.body)


def hook_problems(source: str, file_name: str = "") -> list[str]:
    """What is wrong with a generator's source, as text lines (empty = fine)."""
    tree = ast.parse(source)
    problems: list[str] = []
    everywhere = [hit for n in ast.walk(tree) for hit in _program_imports(n)]
    for line, name in everywhere:
        if (
            name.split(".")[0] == "joystick_gremlin"
            and file_name not in _MAY_IMPORT_JOYSTICK_GREMLIN
        ):
            problems.append(
                f"line {line}: imports {name}; a generator never imports joystick_gremlin"
            )
    if not everywhere:
        return problems
    run_time = [s for s in _run_time_statements(tree.body)]
    anywhere = [n.lineno for n in ast.walk(tree) if _is_hook_off(n)]
    if not anywhere:
        problems.append(
            f"line {everywhere[0][0]}: imports {everywhere[0][1]} but never sets "
            "`gremlin.windows_event_hook.enabled = False`"
        )
        return problems
    # a hook-off inside a function only counts for imports inside functions
    at_run_time = [s.lineno for s in run_time if _is_hook_off(s)]
    first_off = min(at_run_time) if at_run_time else 10**9
    for stmt in run_time:
        for line, name in _program_imports(stmt):
            if line < first_off:
                problems.append(
                    f"line {line}: imports {name} before the hook-off line {first_off}"
                )
    return problems


_OLD_PATTERN = """
import json
import gremlin.windows_event_hook as _hooks
from gremlin.ui import backend
_hooks.enabled = False
"""

_NEW_PATTERN = """
import json
import gremlin.windows_event_hook as _hooks
_hooks.enabled = False
from gremlin.ui import backend
"""


def test_guard_fails_on_the_old_pattern_and_passes_the_fixed_one() -> None:
    assert hook_problems(_OLD_PATTERN), "program import before hook-off must fail"
    assert hook_problems(_NEW_PATTERN) == []
    assert hook_problems("import json\n") == []
    assert hook_problems("import gremlin.util\n"), "no hook-off at all must fail"
    assert hook_problems(
        "import gremlin.windows_event_hook as h\nh.enabled = False\nimport joystick_gremlin\n"
    ), "joystick_gremlin must fail even after hook-off"
    # an import inside a function still needs a hook-off statement in the file
    assert hook_problems("def f():\n    import gremlin.util\n")
    assert (
        hook_problems(
            "import gremlin.windows_event_hook as h\nh.enabled = False\n"
            "def f():\n    import gremlin.util\n"
        )
        == []
    )


def test_generator_list_is_not_empty() -> None:
    names = {p.name for p in generator_files()}
    assert "make_shell_expected.py" in names
    assert len(names) > 60


@pytest.mark.parametrize(
    "path", generator_files(), ids=lambda p: p.relative_to(_ROOT).as_posix()
)
def test_generator_disables_hooks_before_program_imports(path: Path) -> None:
    problems = hook_problems(path.read_text(encoding="utf-8"), path.name)
    assert not problems, "\n".join(problems)
