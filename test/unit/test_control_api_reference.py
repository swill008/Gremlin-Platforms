# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Guard for the control API reference (claude/control-api-reference.md,
page 13): every call the program registers is in the saved `help` list
(claude/control-api-help.json) and nothing stale is; the argument names the
sources declare match the saved list; and the reference is exactly what
tools/control_api_reference.py makes from the list, the MCP server and the
spec page. Reads files only: no program start. When it fails, run
`python tools/control_api_reference.py --refresh` (or without --refresh when
only the MCP server or the spec page changed)."""

from __future__ import annotations

import importlib.util
import json
import pathlib
import re
import sys
from types import ModuleType

ROOT = pathlib.Path(__file__).resolve().parents[2]
APP_SRC = ROOT / "native" / "crates" / "app" / "src"
CORE_CONTROL = ROOT / "native" / "crates" / "core" / "src" / "control.rs"
FIX = "run `python tools/control_api_reference.py --refresh`"

# Registered by the API itself (core control.rs), not by the program's shell.
API_OWN_CALLS = {"hello", "help"}


def _load() -> ModuleType:
    path = ROOT / "tools" / "control_api_reference.py"
    spec = importlib.util.spec_from_file_location("control_api_reference", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def _code(text: str) -> str:
    """The source without its comment lines and its inline test module."""
    text = re.split(r"#\[cfg\(test\)\]\s*mod \w+\s*\{", text)[0]
    return "\n".join(
        line for line in text.splitlines() if not line.lstrip().startswith("//")
    )


def _registered_in(source: str) -> set[str]:
    """The same rule as native/crates/app/tests/control_api_guard.rs: a call
    name in quotes after `.register(`, `add(` or `reg(`, followed by a comma
    and not by another string. The facts registry's `global().register(` is not the
    API's."""
    if "ControlApi" not in source:
        return set()
    found = set()
    pattern = re.compile(
        r'((?<!global\(\))\.register\(|(?<![\w.])add\(|(?<![\w.])reg\()\s*"([a-z][a-z0-9_.]*)"\s*,(?!\s*")'
    )
    for match in pattern.finditer(_code(source)):
        found.add(match.group(2))
    return found


def _program_sources() -> list[pathlib.Path]:
    files = []
    for path in APP_SRC.rglob("*.rs"):
        parts = {p.stem for p in path.relative_to(APP_SRC).parents} | {path.stem}
        if any(p == "tests" or p.endswith("_tests") for p in parts):
            continue
        files.append(path)
    return files


def _registered_calls() -> set[str]:
    calls: set[str] = set()
    for path in _program_sources():
        calls |= _registered_in(path.read_text(encoding="utf-8"))
    return calls


def _declared_args() -> set[str]:
    names: set[str] = set()
    for path in [*_program_sources(), CORE_CONTROL]:
        text = _code(path.read_text(encoding="utf-8"))
        names |= set(re.findall(r'\.arg\(\s*"([a-z_][a-z0-9_]*)"', text))
    return names


def _help() -> list[dict]:
    path = ROOT / "claude" / "control-api-help.json"
    return json.loads(path.read_text(encoding="utf-8"))


def test_the_scanner_sees_both_kinds_of_call() -> None:
    calls = _registered_calls()
    assert {"state", "wait.until", "test.snapshot", "window.screenshot"} <= calls
    assert _registered_in('ControlApi; config.register("a", "b", x)') == set()


def test_every_registered_call_is_in_the_saved_help_list() -> None:
    saved = {c["name"] for c in _help()}
    missing = sorted(_registered_calls() - saved)
    assert not missing, f"calls not in claude/control-api-help.json: {missing}; {FIX}"


def test_the_saved_help_list_has_no_stale_call() -> None:
    saved = {c["name"] for c in _help()}
    stale = sorted(saved - _registered_calls() - API_OWN_CALLS)
    assert not stale, f"calls no longer registered: {stale}; {FIX}"


def test_the_saved_arguments_match_the_declared_ones() -> None:
    """A new `.arg("name", ...)` must be in the saved list; a saved argument
    must still be named in the sources (some come from shared helpers, so
    any quoted use counts)."""
    saved = {arg for c in _help() for arg in c["args"]}
    declared = _declared_args()
    quoted: set[str] = set()
    for path in [*_program_sources(), CORE_CONTROL]:
        text = _code(path.read_text(encoding="utf-8"))
        quoted |= set(re.findall(r'"([a-z_][a-z0-9_]*)"', text))
    new = sorted(declared - saved)
    gone = sorted(saved - quoted)
    assert not new, f"arguments not in the saved list: {new}; {FIX}"
    assert not gone, f"arguments no longer in the sources: {gone}; {FIX}"


def test_the_reference_is_the_generated_one() -> None:
    module = _load()
    expected = module.render(
        _help(),
        module.server_source(),
        module.SPEC.read_text(encoding="utf-8"),
    )
    actual = module.REFERENCE.read_text(encoding="utf-8")
    assert actual == expected, (
        "claude/control-api-reference.md is stale or was edited by hand; "
        "run `python tools/control_api_reference.py`"
    )


def test_every_call_has_its_own_entry() -> None:
    text = (ROOT / "claude" / "control-api-reference.md").read_text(encoding="utf-8")
    headings = set(re.findall(r"^### (\S+)$", text, flags=re.M))
    assert headings == {c["name"] for c in _help()}


def test_health_list_choices_are_the_cores_health_checks() -> None:
    """`health.list`'s `check` choices are `core::health::CHECKS` (04 S46 added
    `modeNotInProfile`): the saved list and the reference must carry each one."""
    core = ROOT / "native" / "crates" / "core" / "src" / "health"
    consts: dict[str, str] = {}
    for path in [core / "loops.rs", core / "boxes.rs"]:
        for name, value in re.findall(
            r'pub const (\w+): &str = "([^"]+)";', path.read_text(encoding="utf-8")
        ):
            consts[f"{path.stem}::{name}"] = value
    body = re.search(
        r"pub const CHECKS: \[&str; \d+\] = \[(.*?)\];",
        (ROOT / "native" / "crates" / "core" / "src" / "health.rs").read_text(encoding="utf-8"),
        flags=re.S,
    )
    assert body, "CHECKS not found in core/src/health.rs"
    checks = [
        t.strip().strip('"') if t.strip().startswith('"') else consts[t.strip()]
        for t in body.group(1).replace("\n", " ").split(",")
        if t.strip()
    ]
    call = next(c for c in _help() if c["name"] == "health.list")
    assert call["args"]["check"]["choices"] == checks, FIX
    text = (ROOT / "claude" / "control-api-reference.md").read_text(encoding="utf-8")
    assert ", ".join(f"`{c}`" for c in checks) in text, FIX
