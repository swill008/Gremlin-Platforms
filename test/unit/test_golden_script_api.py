# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden list of what user scripts can use (Rust port, scripts stay Python).

User scripts stay Python and run in an embedded Python inside the Rust host
(claude/audits/2026-12-11-rust-port-study/RP-SCRIPTS.md). The host must offer
a `gremlin` package that looks the same to a script as today's. This test
pins today's script-facing surface in test/golden_files/script_api.json:

- the module gremlin.user_script: every public name (a script may write
  `from gremlin.user_script import *`; the module has no __all__, so every
  name without a leading underscore is importable): the 11 variable classes,
  the decorators, switch_mode and its kin, the osc object, the plugin
  classes, and the names it re-exports (Event, InputType, ...);
- the other modules scripts import: gremlin.types (Event, InputType,
  HatDirection), gremlin.macro (Macro, MacroManager, the step classes),
  gremlin.clock, gremlin.keyboard (Key, key_from_name);
- the objects handed to callbacks by parameter name: vjoy, joy, keyboard, osc
  (their classes and the axis/button/hat proxies they return).

For every name: kind, signature text, parameters with defaults; for classes
the public members (methods, properties, attributes set in __init__, enum
members, constants). Fails, naming the change, when a name disappears, is
added, or a signature changes, until the golden file is refreshed on purpose
(a spec change):

    python test/unit/test_golden_script_api.py --update

The scripts in test/fixtures/scripts are checked against the list too.
"""

from __future__ import annotations

import ast
import enum
import importlib
import inspect
import json
import re
import sys
import textwrap
from pathlib import Path
from typing import Any

import pytest

GOLDEN = Path(__file__).resolve().parent.parent / "golden_files" / "script_api.json"
SCRIPTS = Path(__file__).resolve().parent.parent / "fixtures" / "scripts"

# Modules whose listed names (or all public names when None) a script can use.
MODULES: dict[str, list[str] | None] = {
    "gremlin.user_script": None,
    "gremlin.types": ["Event", "InputType", "HatDirection", "MouseButton", "AxisMode"],
    "gremlin.macro": [
        "Macro",
        "MacroManager",
        "PauseAction",
        "VJoyAction",
        "JoystickAction",
        "KeyAction",
        "LogicalDeviceAction",
        "OscAction",
        "MouseButtonAction",
        "MouseMotionAction",
        "CountRepeat",
        "ToggleRepeat",
        "HoldRepeat",
    ],
    "gremlin.clock": ["now", "monotonic", "sleep"],
    "gremlin.keyboard": ["Key", "key_from_name", "key_from_code"],
}

# Objects a callback receives by parameter name ("vjoy", "joy", "keyboard",
# "osc"): the classes behind them and the proxies those hand out.
PROXY_CLASSES: dict[str, list[str]] = {
    "gremlin.modules.output": [
        "ScriptVJoy",
        "_ScriptDevice",
        "_ScriptAxis",
        "_ScriptButton",
        "_ScriptHat",
    ],
    "gremlin.modules.inputs": [
        "ScriptJoystick",
        "ScriptKeyboard",
        "_ScriptDevice",
        "_ScriptAxis",
        "_ScriptButton",
        "_ScriptHat",
    ],
}


def _sig(obj: Any) -> str | None:  # noqa: ANN401
    try:
        return str(inspect.signature(obj))
    except (TypeError, ValueError):
        return None


def _params(obj: Any) -> dict[str, str] | None:  # noqa: ANN401
    """Parameter name -> 'kind annotation = default' text, or None."""
    try:
        sig = inspect.signature(obj)
    except (TypeError, ValueError):
        return None
    out: dict[str, str] = {}
    for name, p in sig.parameters.items():
        text = p.kind.name.lower()
        if p.annotation is not inspect.Parameter.empty:
            text += f" {p.annotation}"
        if p.default is not inspect.Parameter.empty:
            text += f" = {p.default!r}"
        out[name] = text
    return out


def _init_attributes(cls: type) -> list[str]:
    """Public `self.x = ...` names set in __init__ of the class and its bases
    (what a script can read or write on an instance)."""
    names: set[str] = set()
    for klass in cls.__mro__:
        if klass is object or klass.__module__.startswith("abc"):
            continue
        init = klass.__dict__.get("__init__")
        if init is None:
            continue
        try:
            tree = ast.parse(textwrap.dedent(inspect.getsource(init)))
        except (OSError, TypeError, SyntaxError):
            continue
        for node in ast.walk(tree):
            targets = []
            if isinstance(node, ast.Assign):
                targets = node.targets
            elif isinstance(node, (ast.AnnAssign, ast.AugAssign)):
                targets = [node.target]
            for t in targets:
                if (
                    isinstance(t, ast.Attribute)
                    and isinstance(t.value, ast.Name)
                    and t.value.id == "self"
                    and not t.attr.startswith("_")
                ):
                    names.add(t.attr)
    return sorted(names)


def _describe_member(name: str, raw: Any, cls: type) -> dict[str, Any]:  # noqa: ANN401
    if isinstance(raw, property):
        return {"kind": "property", "settable": raw.fset is not None}
    if isinstance(raw, staticmethod):
        fn = raw.__func__
        return {
            "kind": "staticmethod",
            "signature": _sig(fn),
            "parameters": _params(fn),
        }
    if isinstance(raw, classmethod):
        fn = raw.__func__
        return {"kind": "classmethod", "signature": _sig(fn), "parameters": _params(fn)}
    if inspect.isfunction(raw):
        return {"kind": "method", "signature": _sig(raw), "parameters": _params(raw)}
    if isinstance(raw, type):
        return {"kind": "class"}
    return {"kind": "attribute", "type": type(raw).__name__}


def _describe_class(cls: type) -> dict[str, Any]:
    out: dict[str, Any] = {
        "kind": "enum" if issubclass(cls, enum.Enum) else "class",
        "module": cls.__module__,
        "bases": [b.__name__ for b in cls.__bases__ if b is not object],
    }
    init = cls.__dict__.get("__init__")
    if inspect.isfunction(init):
        out["signature"] = _sig(init)
        out["parameters"] = _params(init)
    elif "__init__" not in cls.__dict__:
        for base in cls.__mro__[1:]:
            if inspect.isfunction(base.__dict__.get("__init__")):
                out["signature"] = _sig(base.__dict__["__init__"])
                out["parameters"] = _params(base.__dict__["__init__"])
                break
    if issubclass(cls, enum.Enum):
        out["enum_members"] = {
            m.name: (
                m.value if isinstance(m.value, (int, str, float)) else repr(m.value)
            )
            for m in cls
        }
    members: dict[str, Any] = {}
    for klass in reversed(cls.__mro__):
        if klass is object:
            continue
        for name, raw in vars(klass).items():
            if name.startswith("_"):
                continue
            if issubclass(cls, enum.Enum) and name in out.get("enum_members", {}):
                continue
            members[name] = _describe_member(name, raw, cls)
    for name in _init_attributes(cls):
        members.setdefault(name, {"kind": "instance attribute"})
    out["members"] = dict(sorted(members.items()))
    return out


def _is_incidental(obj: Any) -> bool:  # noqa: ANN401
    """Names a star import drags in only because user_script imports them:
    modules, and classes/functions/objects defined outside gremlin (stdlib,
    Qt). The Rust host need not offer these."""
    if inspect.ismodule(obj):
        return True
    if isinstance(obj, (int, float, str)):  # constants such as NO_MODE
        return False
    owner = getattr(obj, "__module__", None)
    if owner is None:
        owner = type(obj).__module__
    return not str(owner).startswith("gremlin")


def _describe(name: str, obj: Any) -> dict[str, Any]:  # noqa: ANN401
    if inspect.ismodule(obj):
        return {"kind": "module", "module": obj.__name__}
    if inspect.isclass(obj):
        return _describe_class(obj)
    if inspect.isroutine(obj):
        return {
            "kind": "function",
            "module": getattr(obj, "__module__", None),
            "signature": _sig(obj),
            "parameters": _params(obj),
        }
    if isinstance(obj, (int, float, str, bool, tuple, frozenset)) or obj is None:
        value = (
            obj
            if isinstance(obj, (int, float, str, bool)) or obj is None
            else repr(obj)
        )
        return {"kind": "constant", "value": value}
    cls = type(obj)
    described = _describe_class(cls)
    described["kind"] = "object"
    return described


def describe_script_api() -> dict[str, Any]:
    """The whole script-facing surface as a sorted JSON-able dict."""
    api: dict[str, Any] = {}
    for modname, wanted in MODULES.items():
        module = importlib.import_module(modname)
        names = (
            wanted
            if wanted is not None
            else [n for n in vars(module) if not n.startswith("_")]
        )
        entries: dict[str, Any] = {}
        incidental: list[str] = []
        for n in sorted(names):
            obj = getattr(module, n)
            if wanted is None and _is_incidental(obj):
                incidental.append(n)
                continue
            entries[n] = _describe(n, obj)
        api[modname] = entries
        if incidental:
            api[f"{modname} (incidental star-import names, not interface)"] = incidental
    proxies: dict[str, Any] = {}
    for modname, names in PROXY_CLASSES.items():
        module = importlib.import_module(modname)
        for n in names:
            proxies[f"{modname}.{n}"] = _describe_class(getattr(module, n))
    api["callback_parameter_objects"] = dict(sorted(proxies.items()))
    # Parameter names a callback may declare, from the plugin classes.
    us = importlib.import_module("gremlin.user_script")
    api["callback_parameter_names"] = sorted(
        cls().keyword
        for cls in (us.VJoyPlugin, us.JoystickPlugin, us.KeyboardPlugin, us.OscPlugin)
    )
    return api


def _dump(api: dict[str, Any]) -> str:
    return json.dumps(api, indent=2, sort_keys=True, ensure_ascii=True) + "\n"


def _flatten(value: Any, path: str = "") -> dict[str, Any]:  # noqa: ANN401
    if isinstance(value, dict):
        out: dict[str, Any] = {}
        for k, v in value.items():
            out.update(_flatten(v, f"{path}.{k}" if path else k))
        return out
    return {path: value}


def _differences(golden: dict[str, Any], now: dict[str, Any]) -> list[str]:
    a, b = _flatten(golden), _flatten(now)
    out: list[str] = []
    for key in sorted(set(a) | set(b)):
        if key not in b:
            out.append(f"REMOVED {key} (was {a[key]!r})")
        elif key not in a:
            out.append(f"ADDED   {key} = {b[key]!r}")
        elif a[key] != b[key]:
            out.append(f"CHANGED {key}: {a[key]!r} -> {b[key]!r}")
    return out


def _names_used_by_fixtures() -> dict[str, set[str]]:
    """File -> dotted names a fixture script takes from our modules."""
    aliases = {
        "user_script": "gremlin.user_script",
        "types": "gremlin.types",
        "macro": "gremlin.macro",
        "clock": "gremlin.clock",
    }
    used: dict[str, set[str]] = {}
    for path in sorted(SCRIPTS.glob("*.py")):
        text = path.read_text(encoding="utf-8")
        found: set[str] = set()
        for alias, mod in aliases.items():
            for m in re.finditer(rf"(?<![\w.]){alias}\.([A-Za-z_]\w*)", text):
                found.add(f"{mod}.{m.group(1)}")
        if "from gremlin.user_script import *" in text:
            found.add("gremlin.user_script.*")
        used[path.name] = found
    return used


@pytest.fixture(scope="module")
def current() -> dict[str, Any]:
    return describe_script_api()


def test_golden_file_exists() -> None:
    assert GOLDEN.exists(), (
        f"{GOLDEN} is missing; make it with: "
        "python test/unit/test_golden_script_api.py --update"
    )


def test_script_api_matches_golden(current: dict[str, Any]) -> None:
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    diffs = _differences(golden, current)
    assert not diffs, (
        "The script-facing interface changed. The Rust host's `gremlin` package "
        "must match the golden list. If the change is on purpose (spec change), "
        "refresh with: python test/unit/test_golden_script_api.py --update\n"
        + "\n".join(diffs[:60])
        + (f"\n... and {len(diffs) - 60} more" if len(diffs) > 60 else "")
    )


def test_golden_file_is_the_stable_dump(current: dict[str, Any]) -> None:
    assert GOLDEN.read_text(encoding="utf-8") == _dump(current)


def test_the_eleven_variable_types_are_listed() -> None:
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    us = golden["gremlin.user_script"]
    variable_classes = {
        "BoolVariable",
        "FloatVariable",
        "IntegerVariable",
        "KeyboardVariable",
        "LogicalDeviceVariable",
        "OscInputVariable",
        "ModeVariable",
        "SelectionVariable",
        "StringVariable",
        "PhysicalInputVariable",
        "VirtualInputVariable",
    }
    assert variable_classes <= set(us)
    for name in variable_classes:
        assert us[name]["kind"] == "class"
        assert "value" in us[name]["members"] or "AbstractVariable" in us[name]["bases"]


def test_fixture_scripts_only_use_listed_names() -> None:
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    missing: list[str] = []
    for file, names in _names_used_by_fixtures().items():
        for dotted in sorted(names):
            if dotted.endswith(".*"):
                continue
            mod, _, name = dotted.rpartition(".")
            if name not in golden.get(mod, {}):
                missing.append(f"{file}: {dotted}")
    assert not missing, (
        "fixture scripts use names missing from the golden list:\n" + "\n".join(missing)
    )


def test_fixture_member_use_is_listed() -> None:
    """Members the fixtures read off the variables, event and proxies."""
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    us = golden["gremlin.user_script"]
    expected = {
        "PhysicalInputVariable": ["decorator", "create_decorator", "input_id", "value"],
        "VirtualInputVariable": ["remap", "vjoy_id", "input_id"],
        "KeyboardVariable": ["decorator", "value"],
        "OscInputVariable": ["decorator"],
    }
    problems = []
    for cls, members in expected.items():
        have = us[cls]["members"]
        problems += [f"{cls}.{m}" for m in members if m not in have]
    ev = golden["gremlin.types"]["Event"]["members"]
    problems += [f"Event.{m}" for m in ("is_pressed", "value") if m not in ev]
    assert not problems, f"members scripts use are not in the golden list: {problems}"


if __name__ == "__main__":
    if "--update" in sys.argv:
        GOLDEN.write_text(_dump(describe_script_api()), encoding="utf-8", newline="\n")
        print(f"wrote {GOLDEN}")  # noqa: T201
    else:
        print("usage: python test/unit/test_golden_script_api.py --update")  # noqa: T201
